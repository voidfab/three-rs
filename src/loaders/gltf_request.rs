//! `new GLTFLoader( manager ).load( url, onLoad, onProgress, onError )`: a
//! glTF fetched off the host's thread, with three's progress events, so a
//! host can draw a loading state instead of a frozen first frame
//! (`webgpu_loader_gltf`'s flow; EP1's gap list, TRS41).
//!
//! Three's sequence, which [`GltfRequest`] keeps:
//!
//! 1. `GLTFLoader.load()` calls `manager.itemStart( url )` for the whole
//!    model ("an extra item, which resolves after the model is fully
//!    loaded"), so the manager's `onLoad` cannot fire before the model does;
//! 2. its `FileLoader` starts the file (`itemStart( url )` again) and reports
//!    each chunk as a `ProgressEvent { loaded, total, lengthComputable }`
//!    through the load's `onProgress`, then ends it (`itemEnd( url )`);
//! 3. the parser's own loads, the external buffers and images, each start
//!    and end an item of the manager (`FileLoader` and `ImageBitmapLoader`
//!    on the same manager);
//! 4. the parse ends in `onLoad( gltf )`, then `manager.itemEnd( url )`,
//!    which brings the loaded count to the total and calls the manager's
//!    `onLoad`.
//!
//! **Divergence**: JS delivers those as callbacks on the page's event loop.
//! A `Gltf` holds the scene graph, which is single-threaded (`ObjectRef` is
//! an `Rc`), so the bytes are read on a worker thread and everything a host
//! sees happens on the host's thread, in [`GltfRequest::poll`]: the
//! manager's handlers run there and the load's own events come back as
//! [`GltfEvent`]s, `Progress` then `Load` (or `Error`), in three's order.
//! The parse itself — image decode, geometry — runs in the poll that sees
//! the last byte, as three's parse runs on the page's thread. On wasm32
//! there is no thread: the first poll reads everything from the preloaded
//! map at once, with the same events.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::gltf_loader::{Gltf, GltfLoader};
use super::loading_manager::LoadingManager;
use super::Ktx2Loader;
use crate::error::Error;

/// The bytes a `FileLoader` reports per chunk; also the read size.
const CHUNK: usize = 64 * 1024;

/// `ProgressEvent`: how much of the model's file has arrived.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgressEvent {
    /// `event.loaded`, in bytes.
    pub loaded: u64,
    /// `event.total`, in bytes (`Content-Length`, here the file's size).
    pub total: u64,
    /// `event.lengthComputable`: whether `total` is known.
    pub length_computable: bool,
}

/// What one [`GltfRequest::poll`] hands back, in order.
pub enum GltfEvent {
    /// The load's `onProgress( event )`.
    Progress(ProgressEvent),
    /// The load's `onLoad( gltf )`: the model is parsed. The manager's
    /// `itemEnd( url )` (and its `onLoad`, if this was the last item) follows
    /// in the same poll, after the host has this event.
    Load(Box<Gltf>),
    /// The load's `onError( error )`.
    Error(Error),
}

impl std::fmt::Debug for GltfEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Progress(event) => f.debug_tuple("Progress").field(event).finish(),
            Self::Load(_) => f.write_str("Load(..)"),
            Self::Error(error) => f.debug_tuple("Error").field(error).finish(),
        }
    }
}

/// What the worker sends: three's network events, by file.
enum Message {
    /// `FileLoader.load( url )` begins.
    Start(PathBuf),
    /// A chunk of the model's file.
    Progress { loaded: u64, total: u64 },
    /// One file is in.
    Done(PathBuf, Vec<u8>),
    /// One file failed.
    Failed(PathBuf, std::io::Error),
    /// Nothing more will come.
    End,
}

/// A load in flight: `GLTFLoader.load()`'s callbacks, delivered by
/// [`poll`](Self::poll).
pub struct GltfRequest {
    manager: LoadingManager,
    path: PathBuf,
    url: String,
    ktx2_loader: Option<Ktx2Loader>,
    #[cfg(not(target_arch = "wasm32"))]
    worker: Option<std::sync::mpsc::Receiver<Message>>,
    #[cfg(target_arch = "wasm32")]
    queued: bool,
    /// The model's own bytes, once in.
    model: Option<Vec<u8>>,
    /// The parser's files (buffers, images), by the path the parse reads.
    files: HashMap<PathBuf, Vec<u8>>,
    failed: Option<Error>,
    finished: bool,
}

impl std::fmt::Debug for GltfRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GltfRequest")
            .field("path", &self.path)
            .field("finished", &self.finished)
            .finish_non_exhaustive()
    }
}

impl GltfLoader {
    /// `new GLTFLoader( manager ).load( url, onLoad, onProgress, onError )`:
    /// start reading `path` and the files it names off this thread. Nothing
    /// is parsed until [`GltfRequest::poll`] (or [`GltfRequest::wait`]) sees
    /// the last byte. The manager's `itemStart( url )` runs here, as three's
    /// `load()` calls it before the request goes out.
    pub fn load_async(path: impl AsRef<Path>, manager: &LoadingManager) -> GltfRequest {
        let path = path.as_ref().to_path_buf();
        let url = manager.resolve_url(&path.to_string_lossy());
        manager.item_start(&url);
        GltfRequest {
            manager: manager.clone(),
            #[cfg(not(target_arch = "wasm32"))]
            worker: Some(spawn(path.clone())),
            #[cfg(target_arch = "wasm32")]
            queued: true,
            path,
            url,
            ktx2_loader: None,
            model: None,
            files: HashMap::new(),
            failed: None,
            finished: false,
        }
    }
}

impl GltfRequest {
    /// `loader.setKTX2Loader( ktx2Loader )` for this load's parse; see
    /// [`GltfLoader::load_with_ktx2`].
    pub fn with_ktx2_loader(mut self, ktx2_loader: &Ktx2Loader) -> Self {
        self.ktx2_loader = Some(ktx2_loader.clone());
        self
    }

    /// Whether `onLoad` or `onError` has been delivered.
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Everything that has happened since the last poll, without waiting:
    /// the manager's handlers run as their items start and end, and the
    /// load's own events come back in order. Empty once finished.
    pub fn poll(&mut self) -> Vec<GltfEvent> {
        self.pump(false)
    }

    /// [`poll`](Self::poll) until the load has finished: what three's e2e
    /// harness does when it waits for the network to go idle before the
    /// first frame.
    pub fn wait(&mut self) -> Vec<GltfEvent> {
        self.pump(true)
    }

    fn pump(&mut self, block: bool) -> Vec<GltfEvent> {
        let mut events = Vec::new();
        if self.finished {
            return events;
        }
        let mut ended = false;
        for message in self.messages(block) {
            match message {
                Message::Start(path) => {
                    let url = self.manager.resolve_url(&path.to_string_lossy());
                    self.manager.item_start(&url);
                }
                Message::Progress { loaded, total } => {
                    events.push(GltfEvent::Progress(ProgressEvent {
                        loaded,
                        total,
                        length_computable: true,
                    }));
                }
                Message::Done(path, bytes) => {
                    let url = self.manager.resolve_url(&path.to_string_lossy());
                    if path == self.path {
                        // The parse never reads the model's own file again:
                        // the seam records it here, for the browser
                        // shell's manifests.
                        crate::io::record(&path);
                        self.model = Some(bytes);
                    } else {
                        self.files.insert(path, bytes);
                    }
                    self.manager.item_end(&url);
                }
                Message::Failed(path, source) => {
                    let url = self.manager.resolve_url(&path.to_string_lossy());
                    // `FileLoader`'s own error path: `itemError`, `itemEnd`.
                    self.manager.item_error(&url);
                    self.manager.item_end(&url);
                    if path == self.path && self.failed.is_none() {
                        self.failed = Some(Error::io(path, source));
                    }
                }
                Message::End => ended = true,
            }
        }
        if !ended {
            return events;
        }

        // The parse, then `onLoad( gltf )` and the model's `itemEnd( url )`;
        // or `_onError`: `onError( e )`, `itemError( url )`, `itemEnd( url )`.
        let parsed = match (self.failed.take(), self.model.take()) {
            (Some(error), _) => Err(error),
            (None, Some(model)) => {
                let base = self.path.parent().unwrap_or(Path::new(".")).to_path_buf();
                let files = std::mem::take(&mut self.files);
                let ktx2_loader = self.ktx2_loader.take();
                crate::io::with_fetched(files, || match &ktx2_loader {
                    Some(ktx2_loader) => GltfLoader::parse_with_ktx2(&model, base, ktx2_loader),
                    None => GltfLoader::parse(&model, base),
                })
            }
            (None, None) => Err(Error::io(
                self.path.clone(),
                std::io::Error::other("the worker ended without the file"),
            )),
        };
        self.finished = true;
        match parsed {
            Ok(gltf) => {
                events.push(GltfEvent::Load(Box::new(gltf)));
                self.manager.item_end(&self.url);
            }
            Err(error) => {
                events.push(GltfEvent::Error(error));
                self.manager.item_error(&self.url);
                self.manager.item_end(&self.url);
            }
        }
        events
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn messages(&mut self, block: bool) -> Vec<Message> {
        use std::sync::mpsc::TryRecvError;
        let Some(worker) = &self.worker else {
            return Vec::new();
        };
        let mut out = Vec::new();
        loop {
            let next = if block {
                worker.recv().map_err(|_| TryRecvError::Disconnected)
            } else {
                worker.try_recv()
            };
            match next {
                Ok(Message::End) | Err(TryRecvError::Disconnected) => {
                    // A worker that hung up without `End` (it panicked) ends
                    // the load too.
                    self.worker = None;
                    out.push(Message::End);
                    break;
                }
                Ok(message) => out.push(message),
                Err(TryRecvError::Empty) => break,
            }
        }
        out
    }

    #[cfg(target_arch = "wasm32")]
    fn messages(&mut self, _block: bool) -> Vec<Message> {
        if !std::mem::take(&mut self.queued) {
            return Vec::new();
        }
        let mut out = Vec::new();
        fetch(&self.path, &mut |message| out.push(message));
        out
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn(path: PathBuf) -> std::sync::mpsc::Receiver<Message> {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("three-rs gltf load".into())
        .spawn(move || fetch(&path, &mut |message| drop(sender.send(message))))
        .expect("three-rs: a thread for the glTF load");
    receiver
}

/// The network half: the model's file in chunks, then every external buffer
/// and image it names, each as one item. Runs on the worker (natively) or in
/// the first poll (wasm32).
fn fetch(path: &Path, send: &mut dyn FnMut(Message)) {
    send(Message::Start(path.to_path_buf()));
    let model = match read_chunked(path, send) {
        Ok(model) => model,
        Err(error) => {
            send(Message::Failed(path.to_path_buf(), error));
            send(Message::End);
            return;
        }
    };
    let base = path.parent().unwrap_or(Path::new("."));
    let resources = json_of(&model)
        .map(|json| resources(&json))
        .unwrap_or_default();
    send(Message::Done(path.to_path_buf(), model));
    // `Promise.all` starts every parser load before any ends.
    let paths: Vec<PathBuf> = resources.iter().map(|uri| base.join(uri)).collect();
    for path in &paths {
        send(Message::Start(path.clone()));
    }
    for path in paths {
        match read_whole(&path) {
            Ok(bytes) => send(Message::Done(path, bytes)),
            Err(error) => send(Message::Failed(path, error)),
        }
    }
    send(Message::End);
}

/// `fetch( url )`'s body read chunk by chunk, each reported.
#[cfg(not(target_arch = "wasm32"))]
fn read_chunked(path: &Path, send: &mut dyn FnMut(Message)) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let total = file.metadata()?.len();
    let mut bytes = Vec::with_capacity(total as usize);
    let mut chunk = vec![0; CHUNK];
    loop {
        let n = file.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..n]);
        send(Message::Progress {
            loaded: bytes.len() as u64,
            total,
        });
    }
    Ok(bytes)
}

/// On wasm32 the bytes are already in memory: the same chunked reports over
/// the preloaded file.
#[cfg(target_arch = "wasm32")]
fn read_chunked(path: &Path, send: &mut dyn FnMut(Message)) -> std::io::Result<Vec<u8>> {
    let bytes = read_whole(path)?;
    let total = bytes.len() as u64;
    let mut loaded = 0u64;
    for chunk in bytes.chunks(CHUNK) {
        loaded += chunk.len() as u64;
        send(Message::Progress { loaded, total });
    }
    Ok(bytes)
}

#[cfg(not(target_arch = "wasm32"))]
fn read_whole(path: &Path) -> std::io::Result<Vec<u8>> {
    std::fs::read(path)
}

#[cfg(target_arch = "wasm32")]
fn read_whole(path: &Path) -> std::io::Result<Vec<u8>> {
    crate::io::read(path)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::NotFound, error.to_string()))
}

/// The JSON of a `.gltf` or of a `.glb`'s first chunk; `None` when it is
/// neither (the parse then reports why).
fn json_of(model: &[u8]) -> Option<Value> {
    if model.len() >= 20 && &model[0..4] == b"glTF" {
        let length = u32::from_le_bytes(model[12..16].try_into().ok()?) as usize;
        let kind = u32::from_le_bytes(model[16..20].try_into().ok()?);
        if kind != 0x4E4F_534A {
            return None;
        }
        return serde_json::from_slice(model.get(20..20 + length)?).ok();
    }
    serde_json::from_slice(model).ok()
}

/// The external files a parse reads: every buffer and image `uri` that is
/// not a data URI, in the document's order, each once.
fn resources(json: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for key in ["buffers", "images"] {
        for entry in json
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(uri) = entry.get("uri").and_then(Value::as_str) {
                if !uri.starts_with("data:") && !out.iter().any(|seen| seen == uri) {
                    out.push(uri.to_string());
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resources_are_the_external_buffers_and_images_once_each() {
        let json: Value = serde_json::json!({
            "buffers": [{ "uri": "a.bin" }, { "uri": "data:application/octet-stream;base64,AA==" }, {}],
            "images": [{ "uri": "t.png" }, { "uri": "a.bin" }, { "bufferView": 0 }]
        });
        assert_eq!(resources(&json), ["a.bin", "t.png"]);
    }

    #[test]
    fn a_glb_json_chunk_is_read() {
        let json = br#"{"asset":{"version":"2.0"},"images":[{"uri":"x.jpg"}]}"#;
        let mut glb = b"glTF".to_vec();
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&((20 + json.len()) as u32).to_le_bytes());
        glb.extend_from_slice(&(json.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
        glb.extend_from_slice(json);
        assert_eq!(resources(&json_of(&glb).unwrap()), ["x.jpg"]);
    }
}
