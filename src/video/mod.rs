//! Video frames: the decoder seam behind [`VideoTexture`] and
//! [`VideoFrameTexture`].
//!
//! three.js never decodes video itself. A `VideoTexture` samples whatever
//! frame the browser's `<video>` element is showing, and a
//! `VideoFrameTexture` takes the `VideoFrame`s a WebCodecs `VideoDecoder`
//! hands back. The port has no browser, so it asks the platform's own
//! decoder through one small trait, [`VideoDecoder`]: on macOS that is
//! AVFoundation's `AVAssetReader`, which decodes through VideoToolbox (the
//! Mac's hardware H.264 and HEVC decoders), the same media stack Safari's
//! `<video>` stands on. There is no decoder on any other target yet:
//! [`open`] returns an error there, and a page that needs a video says so.
//!
//! A decoder hands back frames in presentation order, each with its
//! presentation time, in one of two layouts ([`PixelLayout`]): the planes as
//! the codec stored them (`Nv12`, 4:2:0 luma then interleaved chroma), which
//! H.264's bit-exact decoding makes identical across conforming decoders
//! (`tests/video_decoder.rs` holds AVFoundation to ffmpeg's decode, byte for
//! byte), or 8-bit RGBA converted by the platform with the stream's own
//! matrix and range (`Rgba8`), which is what a browser uploads for a video
//! texture.
//!
//! [`Video`] is the `<video>` element: a decoder, a current time, and
//! playback by the page's clock ([`crate::utils::now_ms`], so the e2e
//! harness's pinned clock holds it still where three's injection pauses the
//! element). [`VideoTexture`] is the texture over it.
//!
//! [`VideoTexture`]: crate::textures::VideoTexture
//! [`VideoFrameTexture`]: crate::textures::VideoFrameTexture

use std::path::Path;

use crate::Error;

#[cfg(target_os = "macos")]
mod avfoundation;
mod element;

pub use element::Video;

/// How a decoded frame's pixels are laid out in [`VideoFrame::data`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelLayout {
    /// 8-bit RGBA, rows top first, alpha 255: the decoder's own YCbCr to RGB
    /// conversion by the stream's matrix and range.
    Rgba8,
    /// The decoded 4:2:0 planes as stored: `width * height` bytes of luma,
    /// then `width / 2 * height / 2` pairs of Cb, Cr (NV12), tightly packed.
    Nv12,
}

/// One decoded frame.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoFrame {
    /// Its width in pixels.
    pub width: u32,
    /// Its height in pixels.
    pub height: u32,
    /// Its presentation time, s (a WebCodecs `VideoFrame.timestamp` is µs).
    pub time: f64,
    /// The layout of [`VideoFrame::data`].
    pub layout: PixelLayout,
    /// The pixels, tightly packed in [`VideoFrame::layout`].
    pub data: Vec<u8>,
}

impl VideoFrame {
    /// The luma plane of an [`PixelLayout::Nv12`] frame.
    pub fn y_plane(&self) -> &[u8] {
        assert_eq!(
            self.layout,
            PixelLayout::Nv12,
            "three-rs: y_plane of an RGBA frame"
        );
        &self.data[..(self.width * self.height) as usize]
    }

    /// The interleaved Cb, Cr plane of an [`PixelLayout::Nv12`] frame, half
    /// the width and half the height of the luma plane.
    pub fn uv_plane(&self) -> &[u8] {
        assert_eq!(
            self.layout,
            PixelLayout::Nv12,
            "three-rs: uv_plane of an RGBA frame"
        );
        &self.data[(self.width * self.height) as usize..]
    }
}

/// What a decoder knows of its video before it decodes a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoInfo {
    /// The frames' width in pixels (the track's display size).
    pub width: u32,
    /// The frames' height in pixels.
    pub height: u32,
    /// The track's duration, s.
    pub duration: f64,
    /// Its nominal frame rate, frames a second.
    pub frame_rate: f64,
}

/// A video decoder: the seam a platform's media stack plugs into.
pub trait VideoDecoder {
    /// The video's size, duration and frame rate.
    fn info(&self) -> VideoInfo;
    /// Restarts decoding so that the next frame is the one showing at
    /// `time` s: the last frame whose presentation time is at or before it
    /// (the first frame for a time before the first).
    fn seek(&mut self, time: f64) -> Result<(), Error>;
    /// The next frame in presentation order, `None` past the last.
    fn next_frame(&mut self) -> Result<Option<VideoFrame>, Error>;
}

/// Opens `path` with the platform's decoder, its frames in `layout`.
///
/// AVFoundation on macOS reads what QuickTime reads (MP4 and QuickTime
/// containers of H.264, HEVC, ProRes); Ogg Theora and WebM are not among
/// them, so a three.js page that offers a `.ogv` or `.webm` source beside an
/// `.mp4` is ported on its `.mp4`. Elsewhere there is no decoder and this
/// returns [`Error::Video`].
pub fn open(path: impl AsRef<Path>, layout: PixelLayout) -> Result<Box<dyn VideoDecoder>, Error> {
    let path = path.as_ref();
    // The platform reads the file itself; the read is recorded all the same,
    // so a page's asset manifest names its video (`crate::io`).
    crate::io::record(path);
    #[cfg(target_os = "macos")]
    {
        Ok(Box::new(avfoundation::AssetDecoder::open(path, layout)?))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = layout;
        Err(Error::video(
            path,
            "no video decoder on this target (AVFoundation is macOS only)",
        ))
    }
}

/// The frame showing at `time` s: [`VideoDecoder::seek`], then the next
/// frame.
pub fn frame_at(decoder: &mut dyn VideoDecoder, time: f64) -> Result<Option<VideoFrame>, Error> {
    decoder.seek(time)?;
    decoder.next_frame()
}

/// How far apart two presentation times may be and still be one: far below
/// a frame at any rate a video has, far above the rounding of a rational
/// time scale to seconds in `f64`.
pub(crate) const TIME_EPSILON: f64 = 1e-6;

/// Puts frames that may arrive out of presentation order back in it, and
/// drops those before a seek's time but the one showing at it. Shared by
/// every decoder so the ordering and the seek rule are one piece of code
/// (`tests/video_decoder.rs` checks them on a clip with B-frames).
#[derive(Debug, Default)]
pub(crate) struct Presenter {
    /// Frames read but not yet handed out, in no order.
    held: Vec<VideoFrame>,
    /// After a seek, the time whose showing frame comes first.
    seek: Option<f64>,
}

/// How many frames a decoder may hand out of order: H.264 allows up to 16
/// reference frames reordered, more than any clip here uses; holding this
/// many costs only memory and latency.
const REORDER_DEPTH: usize = 4;

impl Presenter {
    /// Starts over at `time` s (dropping what is held).
    pub(crate) fn seek(&mut self, time: f64) {
        self.held.clear();
        self.seek = Some(time);
    }

    /// One frame from the decoder; `None` when the decoder has none left.
    /// Returns the next frame to hand out once enough are held to know it.
    pub(crate) fn push(&mut self, frame: Option<VideoFrame>) -> Option<VideoFrame> {
        let ended = frame.is_none();
        if let Some(frame) = frame {
            self.held.push(frame);
        }
        loop {
            if self.held.is_empty() || (!ended && self.held.len() < REORDER_DEPTH) {
                return None;
            }
            let first = self.take_first();
            let Some(time) = self.seek else {
                return Some(first);
            };
            // The frame showing at `time` is the last one at or before it,
            // which is known once the next one (in order) starts after it.
            let next_after = self
                .held
                .iter()
                .map(|f| f.time)
                .fold(f64::INFINITY, f64::min);
            if first.time + TIME_EPSILON >= time || next_after > time + TIME_EPSILON {
                self.seek = None;
                return Some(first);
            }
            // `first` ends before `time`: drop it and look at the next.
        }
    }

    fn take_first(&mut self) -> VideoFrame {
        let index = self
            .held
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.time.total_cmp(&b.1.time))
            .map(|(i, _)| i)
            .expect("three-rs: take_first on an empty presenter");
        self.held.swap_remove(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(time: f64) -> VideoFrame {
        VideoFrame {
            width: 1,
            height: 1,
            time,
            layout: PixelLayout::Rgba8,
            data: vec![0, 0, 0, 255],
        }
    }

    fn drain(presenter: &mut Presenter, times: &[f64]) -> Vec<f64> {
        let mut out = Vec::new();
        for &t in times {
            out.extend(presenter.push(Some(frame(t))).map(|f| f.time));
        }
        while let Some(f) = presenter.push(None) {
            out.push(f.time);
        }
        out
    }

    #[test]
    fn decode_order_comes_out_in_presentation_order() {
        let mut presenter = Presenter::default();
        // I P B B P B B, the order an H.264 stream with two B-frames decodes in
        let out = drain(&mut presenter, &[0.0, 3.0, 1.0, 2.0, 6.0, 4.0, 5.0]);
        assert_eq!(out, [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    }

    #[test]
    fn a_seek_starts_at_the_frame_showing_then() {
        let mut presenter = Presenter::default();
        presenter.seek(2.5);
        assert_eq!(
            drain(&mut presenter, &[0.0, 1.0, 2.0, 3.0, 4.0]),
            [2.0, 3.0, 4.0]
        );
        presenter.seek(3.0);
        assert_eq!(drain(&mut presenter, &[2.0, 3.0, 4.0]), [3.0, 4.0]);
        presenter.seek(-1.0);
        assert_eq!(drain(&mut presenter, &[0.0, 1.0]), [0.0, 1.0]);
        presenter.seek(9.0);
        assert_eq!(drain(&mut presenter, &[0.0, 1.0]), [1.0]);
    }
}
