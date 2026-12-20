//! [`Video`], the port's `<video>` element.

use std::path::{Path, PathBuf};

use super::{PixelLayout, VideoDecoder, VideoFrame, VideoInfo, TIME_EPSILON};
use crate::Error;

/// A `<video>` element: a decoder, its current time and its playback.
///
/// A page's `video.play()` starts it and `video.currentTime = t` seeks it;
/// [`Video::update`], called once a frame, moves the current time on by the
/// page's clock ([`crate::utils::now_ms`], `performance.now()`) times the
/// playback rate and decodes the frame showing then. Under the e2e harness
/// the clock is pinned, so the element holds the frame at its current time:
/// three's `deterministic-injection.js` does the same to a real element
/// (`playbackRate = 0`, then `pause()` once `play()` settles), and three's
/// grader waits for that frame (`_videosReady`).
///
/// `loop` (three's pages all set it) wraps the time at the track's end.
/// There is no audio: a page's `muted` is the only state the port has.
pub struct Video {
    path: PathBuf,
    decoder: Box<dyn VideoDecoder>,
    info: VideoInfo,
    /// The frame showing, and the one after it (decoded ahead, so the time
    /// it starts at is known).
    shown: Option<VideoFrame>,
    next: Option<VideoFrame>,
    ended: bool,
    current_time: f64,
    playing: bool,
    /// `video.loop`.
    pub looping: bool,
    /// `video.playbackRate`.
    pub playback_rate: f64,
    /// The page clock at the last [`Video::update`], ms.
    clock: Option<f64>,
    /// Whether the frame showing changed since the last
    /// [`Video::take_changed`].
    changed: bool,
}

impl std::fmt::Debug for Video {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Video")
            .field("path", &self.path)
            .field("info", &self.info)
            .field("current_time", &self.current_time)
            .field("playing", &self.playing)
            .field("looping", &self.looping)
            .finish_non_exhaustive()
    }
}

impl Video {
    /// `<video src=path>`, paused at time 0, its frames as 8-bit RGBA, the
    /// layout a texture samples.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        Self::open_as(path, PixelLayout::Rgba8)
    }

    /// [`Video::open`] with the frames in `layout`.
    pub fn open_as(path: impl AsRef<Path>, layout: PixelLayout) -> Result<Self, Error> {
        let path = path.as_ref().to_path_buf();
        let decoder = super::open(&path, layout)?;
        Ok(Self::with_decoder(path, decoder))
    }

    /// An element over a decoder of the host's own (a stream, a camera, a
    /// test pattern), paused at time 0.
    pub fn with_decoder(path: PathBuf, decoder: Box<dyn VideoDecoder>) -> Self {
        let info = decoder.info();
        Self {
            path,
            decoder,
            info,
            shown: None,
            next: None,
            ended: false,
            current_time: 0.0,
            playing: false,
            looping: false,
            playback_rate: 1.0,
            clock: None,
            changed: false,
        }
    }

    /// [`VideoDecoder::keep_surfaces`] for the element's decoder: frames
    /// decoded from now on stay in the decoder's buffers
    /// ([`VideoFrame::surface`]). Returns whether they will.
    pub fn keep_surfaces(&mut self, keep: bool) -> bool {
        self.decoder.keep_surfaces(keep)
    }

    /// The video's size, duration and frame rate.
    pub fn info(&self) -> VideoInfo {
        self.info
    }

    /// `video.currentTime`, s.
    pub fn current_time(&self) -> f64 {
        self.current_time
    }

    /// `video.currentTime = time`: seeks (the frame showing changes at the
    /// next [`Video::update`]).
    pub fn set_current_time(&mut self, time: f64) {
        self.current_time = time.clamp(0.0, self.info.duration.max(0.0));
        self.shown = None;
        self.next = None;
        self.ended = false;
    }

    /// `video.play()`.
    pub fn play(&mut self) {
        self.playing = true;
    }

    /// `video.pause()`.
    pub fn pause(&mut self) {
        self.playing = false;
        self.clock = None;
    }

    /// `!video.paused`.
    pub fn playing(&self) -> bool {
        self.playing
    }

    /// The frame showing at the current time, once [`Video::update`] has
    /// decoded it.
    pub fn frame(&self) -> Option<&VideoFrame> {
        self.shown.as_ref()
    }

    /// Whether the frame showing changed since the last call (what three's
    /// `requestVideoFrameCallback` sets `texture.needsUpdate` on).
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// One tick of the element: the current time moved on by the page clock
    /// while playing, and the frame showing at it decoded.
    pub fn update(&mut self) -> Result<(), Error> {
        let now = crate::utils::now_ms();
        if self.playing {
            if let Some(then) = self.clock {
                self.advance((now - then) / 1000.0 * self.playback_rate);
            }
            self.clock = Some(now);
        }
        self.decode_to_current()
    }

    /// Moves the current time on by `seconds`, wrapping at the end when
    /// looping and stopping there otherwise.
    fn advance(&mut self, seconds: f64) {
        if seconds <= 0.0 {
            return;
        }
        let duration = self.info.duration;
        let mut time = self.current_time + seconds;
        if time >= duration {
            if self.looping && duration > 0.0 {
                time %= duration;
                self.shown = None;
                self.next = None;
                self.ended = false;
            } else {
                time = duration;
                self.playing = false;
            }
        }
        self.current_time = time;
    }

    fn decode_to_current(&mut self) -> Result<(), Error> {
        let time = self.current_time;
        let behind = self
            .shown
            .as_ref()
            .is_none_or(|shown| shown.time > time + TIME_EPSILON);
        if behind {
            self.decoder.seek(time)?;
            self.ended = false;
            self.shown = self.decoder.next_frame()?;
            self.next = None;
            self.changed = true;
        }
        loop {
            if self.next.is_none() && !self.ended {
                self.next = self.decoder.next_frame()?;
                self.ended = self.next.is_none();
            }
            match &self.next {
                Some(next) if next.time <= time + TIME_EPSILON => {
                    self.shown = self.next.take();
                    self.changed = true;
                }
                _ => return Ok(()),
            }
        }
    }
}
