//! `new GLTFLoader( manager ).load( url, onLoad, onProgress, onError )`
//! (`GltfLoader::load_async`): the model's file reported chunk by chunk, every
//! file the parser reads started and ended on the `LoadingManager`, then the
//! model, then the manager's `onLoad` — three's order, so a host can draw a
//! loading state from it (EP1's gap list, TRS41).
//!
//! The fixture is written here: a `.gltf` padded past two 64 KiB chunks, one
//! external `.bin` and one external PNG, so the test needs no three.js
//! checkout and no GPU.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use three_rs::loaders::{GltfEvent, GltfLoader, LoadingManager, ProgressEvent};

fn fixture(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    // One triangle.
    let positions: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let bin: Vec<u8> = positions.iter().flat_map(|v| v.to_le_bytes()).collect();
    std::fs::write(dir.join("tri.bin"), &bin).unwrap();
    three_rs::testing::write_png(dir.join("tex.png").to_str().unwrap(), 2, 2, &[255; 16]);
    let json = serde_json::json!({
        "asset": { "version": "2.0", "extras": { "padding": "x".repeat(150_000) } },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0, "name": "tri" }],
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 }, "material": 0 }] }],
        "materials": [{ "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } }],
        "textures": [{ "source": 0 }],
        "images": [{ "uri": "tex.png" }],
        "buffers": [{ "uri": "tri.bin", "byteLength": bin.len() }],
        "bufferViews": [{ "buffer": 0, "byteLength": bin.len() }],
        "accessors": [{
            "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
            "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0]
        }]
    });
    let path = dir.join("tri.gltf");
    std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
    path
}

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("three-rs-{name}-{}", std::process::id()))
}

fn logging_manager() -> (LoadingManager, Rc<RefCell<Vec<String>>>) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let manager = LoadingManager::new();
    let name = |url: &str| {
        Path::new(url)
            .file_name()
            .map_or(url.to_string(), |n| n.to_string_lossy().into_owned())
    };
    let l = log.clone();
    manager.set_on_start(move |url, loaded, total| {
        l.borrow_mut()
            .push(format!("start {} {loaded}/{total}", name(url)))
    });
    let l = log.clone();
    manager.set_on_progress(move |url, loaded, total| {
        l.borrow_mut()
            .push(format!("progress {} {loaded}/{total}", name(url)))
    });
    let l = log.clone();
    manager.set_on_error(move |url| l.borrow_mut().push(format!("error {}", name(url))));
    let l = log.clone();
    manager.set_on_load(move || l.borrow_mut().push("load".to_string()));
    (manager, log)
}

#[test]
fn progress_events_in_order_then_the_load() {
    let dir = scratch("gltf-progress");
    let path = fixture(&dir);
    let size = std::fs::metadata(&path).unwrap().len();
    let (manager, log) = logging_manager();

    let mut request = GltfLoader::load_async(&path, &manager);
    // `GLTFLoader.load()`'s own `itemStart( url )`, before anything is read.
    assert_eq!(*log.borrow(), ["start tri.gltf 0/1"]);
    assert!(manager.is_loading());

    // Poll as a frame loop would, then wait out the rest.
    let mut events = Vec::new();
    for _ in 0..3 {
        events.extend(request.poll());
    }
    events.extend(request.wait());
    assert!(request.is_finished());
    assert!(request.poll().is_empty(), "nothing after the load");

    let progress: Vec<ProgressEvent> = events
        .iter()
        .filter_map(|e| match e {
            GltfEvent::Progress(p) => Some(*p),
            _ => None,
        })
        .collect();
    assert_eq!(
        progress.len(),
        size.div_ceil(65536) as usize,
        "{progress:?}"
    );
    assert!(progress.windows(2).all(|w| w[0].loaded < w[1].loaded));
    assert!(progress
        .iter()
        .all(|p| p.total == size && p.length_computable));
    assert_eq!(progress.last().unwrap().loaded, size);

    // The model is the last event, after every progress report.
    let Some(GltfEvent::Load(gltf)) = events.last() else {
        panic!("the last event is the load: {events:?}");
    };
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, GltfEvent::Load(_)))
            .count(),
        1
    );
    let mut meshes = 0;
    gltf.scene
        .traverse(&mut |node| meshes += usize::from(node.borrow().name == "tri"));
    assert_eq!(meshes, 1);

    // The manager: the model's two items (the loader's and its file's), the
    // buffer and the image, and `onLoad` last, once the loader's own item
    // ends after the parse.
    assert_eq!(
        *log.borrow(),
        [
            "start tri.gltf 0/1",
            "progress tri.gltf 1/2",
            "progress tri.bin 2/4",
            "progress tex.png 3/4",
            "progress tri.gltf 4/4",
            "load",
        ]
    );
    assert!(!manager.is_loading());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_model_errors_and_still_ends_the_run() {
    let dir = scratch("gltf-missing");
    let (manager, log) = logging_manager();
    let mut request = GltfLoader::load_async(dir.join("nope.gltf"), &manager);
    let events = request.wait();
    assert!(
        matches!(events.as_slice(), [GltfEvent::Error(_)]),
        "{events:?}"
    );
    // `FileLoader`'s `itemError` / `itemEnd`, then `GLTFLoader`'s `_onError`.
    assert_eq!(
        *log.borrow(),
        [
            "start nope.gltf 0/1",
            "error nope.gltf",
            "progress nope.gltf 1/2",
            "error nope.gltf",
            "progress nope.gltf 2/2",
            "load",
        ]
    );
}

/// A host's frame loop never blocks: a poll before the worker has anything
/// returns at once, and the model arrives in a later poll.
#[test]
fn polling_never_blocks_and_the_model_arrives() {
    let dir = scratch("gltf-poll");
    let path = fixture(&dir);
    let manager = LoadingManager::new();
    let mut request = GltfLoader::load_async(&path, &manager);
    let mut loaded = false;
    for _ in 0..10_000 {
        let start = std::time::Instant::now();
        let events = request.poll();
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
        if events.iter().any(|e| matches!(e, GltfEvent::Load(_))) {
            loaded = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(loaded, "the model never arrived");
    let _ = std::fs::remove_dir_all(&dir);
}
