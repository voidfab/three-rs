//! The macOS decoder: AVFoundation's `AVAssetReader` over an
//! `AVAssetReaderTrackOutput` with decompression settings, which decodes
//! through VideoToolbox.
//!
//! Bound by hand on `objc2`'s message sending and the C entry points of
//! CoreMedia and CoreVideo (the `objc2-av-foundation` family is not in the
//! tree, and five selectors and a dozen functions do not need it). Each frame
//! is a `CMSampleBuffer` whose image buffer is a `CVPixelBuffer`; its rows are
//! copied out tightly packed (the pixel buffer pads them), so a frame costs
//! one copy on the CPU and the texture's own upload. An IOSurface-backed
//! `CVMetalTextureCache` path that skips both is the obvious next step and
//! needs nothing of this module's shape to change.

use std::ffi::{c_char, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::ptr;

use objc2::encode::{Encode, Encoding, RefEncode};
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};

use super::{PixelLayout, Presenter, VideoDecoder, VideoFrame, VideoInfo};
use crate::Error;

/// CoreMedia's `CMTime`: `value / timescale` seconds.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct CMTime {
    value: i64,
    timescale: i32,
    flags: u32,
    epoch: i64,
}

// SAFETY: `{?=qiIq}`, CoreMedia's own encoding of the struct above.
unsafe impl Encode for CMTime {
    const ENCODING: Encoding = Encoding::Struct(
        "?",
        &[i64::ENCODING, i32::ENCODING, u32::ENCODING, i64::ENCODING],
    );
}

/// `kCMTimeFlags_Valid`.
const TIME_VALID: u32 = 1;
/// `kCMTimeFlags_PositiveInfinity`.
const TIME_POSITIVE_INFINITY: u32 = 4;

impl CMTime {
    fn seconds(time: f64, timescale: i32) -> CMTime {
        CMTime {
            value: (time * f64::from(timescale)).round() as i64,
            timescale,
            flags: TIME_VALID,
            epoch: 0,
        }
    }

    /// `kCMTimePositiveInfinity`.
    fn positive_infinity() -> CMTime {
        CMTime {
            value: 0,
            timescale: 0,
            flags: TIME_VALID | TIME_POSITIVE_INFINITY,
            epoch: 0,
        }
    }

    fn is_valid(self) -> bool {
        self.flags & TIME_VALID != 0 && self.timescale != 0
    }

    fn as_seconds(self) -> f64 {
        self.value as f64 / f64::from(self.timescale)
    }
}

/// `CMTimeRange`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct CMTimeRange {
    start: CMTime,
    duration: CMTime,
}

// SAFETY: two `CMTime`s, `{?={?=qiIq}{?=qiIq}}`.
unsafe impl Encode for CMTimeRange {
    const ENCODING: Encoding = Encoding::Struct("?", &[CMTime::ENCODING, CMTime::ENCODING]);
}

/// CoreGraphics' `CGSize`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct CGSize {
    width: f64,
    height: f64,
}

// SAFETY: `{CGSize=dd}` on 64-bit Apple targets.
unsafe impl Encode for CGSize {
    const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}

/// The opaque struct behind a `CMSampleBufferRef`.
#[repr(C)]
struct OpaqueSampleBuffer {
    _private: [u8; 0],
}

// SAFETY: `^{opaqueCMSampleBuffer=}`, what `copyNextSampleBuffer` returns.
unsafe impl RefEncode for OpaqueSampleBuffer {
    const ENCODING_REF: Encoding =
        Encoding::Pointer(&Encoding::Struct("opaqueCMSampleBuffer", &[]));
}

/// `kCVPixelFormatType_32BGRA`, `'BGRA'`.
const PIXEL_FORMAT_BGRA: u32 = u32::from_be_bytes(*b"BGRA");
/// `kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange`, `'420v'`.
const PIXEL_FORMAT_NV12_VIDEO_RANGE: u32 = u32::from_be_bytes(*b"420v");
/// `kCVPixelBufferLock_ReadOnly`.
const LOCK_READ_ONLY: u64 = 1;
/// `AVAssetReaderStatusFailed`.
const READER_FAILED: isize = 3;

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {}

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(cf: *const c_void);
}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMSampleBufferGetPresentationTimeStamp(sbuf: *mut OpaqueSampleBuffer) -> CMTime;
    fn CMSampleBufferGetImageBuffer(sbuf: *mut OpaqueSampleBuffer) -> *mut c_void;
}

#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    static kCVPixelBufferPixelFormatTypeKey: *const AnyObject;
    fn CVPixelBufferLockBaseAddress(pixel_buffer: *mut c_void, flags: u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(pixel_buffer: *mut c_void, flags: u64) -> i32;
    fn CVPixelBufferGetPixelFormatType(pixel_buffer: *mut c_void) -> u32;
    fn CVPixelBufferGetWidth(pixel_buffer: *mut c_void) -> usize;
    fn CVPixelBufferGetHeight(pixel_buffer: *mut c_void) -> usize;
    fn CVPixelBufferGetBaseAddress(pixel_buffer: *mut c_void) -> *mut c_void;
    fn CVPixelBufferGetBytesPerRow(pixel_buffer: *mut c_void) -> usize;
    fn CVPixelBufferGetBaseAddressOfPlane(pixel_buffer: *mut c_void, plane: usize) -> *mut c_void;
    fn CVPixelBufferGetBytesPerRowOfPlane(pixel_buffer: *mut c_void, plane: usize) -> usize;
}

/// An `NSString` from Rust text.
fn ns_string(text: &str) -> Retained<AnyObject> {
    let text = CString::new(text).expect("three-rs: a path holds no NUL");
    // SAFETY: `+[NSString stringWithUTF8String:]` copies the NUL-terminated
    // UTF-8 it is handed and returns an autoreleased string, which objc2
    // retains; it returns nil only for invalid UTF-8, which `&str` is not.
    let string: Option<Retained<AnyObject>> =
        unsafe { msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()] };
    string.expect("three-rs: NSString from UTF-8")
}

/// An `NSError`'s `localizedDescription`, or `what` when there is none.
fn describe(error: Option<&AnyObject>, what: &str) -> String {
    let Some(error) = error else {
        return what.to_string();
    };
    // SAFETY: `localizedDescription` is an `NSString` (never nil for an
    // `NSError`) and `UTF8String` its bytes, alive while the string is.
    unsafe {
        let text: Option<Retained<AnyObject>> = msg_send![error, localizedDescription];
        let Some(text) = text else {
            return what.to_string();
        };
        let utf8: *const c_char = msg_send![&*text, UTF8String];
        if utf8.is_null() {
            return what.to_string();
        }
        format!("{what}: {}", CStr::from_ptr(utf8).to_string_lossy())
    }
}

/// An `AVAsset`'s first video track and the reader over it.
pub(super) struct AssetDecoder {
    path: PathBuf,
    asset: Retained<AnyObject>,
    track: Retained<AnyObject>,
    layout: PixelLayout,
    info: VideoInfo,
    timescale: i32,
    reader: Option<(Retained<AnyObject>, Retained<AnyObject>)>,
    presenter: Presenter,
    drained: bool,
}

impl AssetDecoder {
    pub(super) fn open(path: &Path, layout: PixelLayout) -> Result<Self, Error> {
        // a missing file is `Error::Io`, as every loader's is
        let absolute = std::fs::canonicalize(path).map_err(|e| Error::io(path, e))?;
        let text = absolute
            .to_str()
            .ok_or_else(|| Error::video(path, "the path is not UTF-8"))?;
        autoreleasepool(|_| {
            // SAFETY: each message below is sent to the class or object it is
            // documented on, with arguments of the documented types (objects
            // as `&AnyObject`, `NSUInteger` as `usize`, structs as their
            // CoreMedia/CoreGraphics layouts); returned objects are retained
            // by objc2 and nil-checked.
            unsafe {
                let url: Option<Retained<AnyObject>> =
                    msg_send![class!(NSURL), fileURLWithPath: &*ns_string(text)];
                let url = url.ok_or_else(|| Error::video(path, "NSURL fileURLWithPath: failed"))?;
                let asset: Option<Retained<AnyObject>> = msg_send![
                    class!(AVURLAsset),
                    URLAssetWithURL: &*url,
                    options: ptr::null::<AnyObject>()
                ];
                let asset =
                    asset.ok_or_else(|| Error::video(path, "AVURLAsset could not open it"))?;
                // `AVMediaTypeVideo` is the string `vide`.
                let tracks: Option<Retained<AnyObject>> =
                    msg_send![&*asset, tracksWithMediaType: &*ns_string("vide")];
                let tracks = tracks.ok_or_else(|| Error::video(path, "no track list"))?;
                let count: usize = msg_send![&*tracks, count];
                if count == 0 {
                    return Err(Error::video(path, "no video track AVFoundation can read"));
                }
                let track: Retained<AnyObject> = msg_send![&*tracks, objectAtIndex: 0usize];
                let size: CGSize = msg_send![&*track, naturalSize];
                let frame_rate: f32 = msg_send![&*track, nominalFrameRate];
                let timescale: i32 = msg_send![&*track, naturalTimeScale];
                let range: CMTimeRange = msg_send![&*track, timeRange];
                let duration = if range.duration.is_valid() {
                    range.duration.as_seconds()
                } else {
                    let duration: CMTime = msg_send![&*asset, duration];
                    if duration.is_valid() {
                        duration.as_seconds()
                    } else {
                        0.0
                    }
                };
                let mut decoder = AssetDecoder {
                    path: path.to_path_buf(),
                    asset,
                    track,
                    layout,
                    info: VideoInfo {
                        width: size.width.round() as u32,
                        height: size.height.round() as u32,
                        duration,
                        frame_rate: f64::from(frame_rate),
                    },
                    timescale: if timescale > 0 { timescale } else { 600 },
                    reader: None,
                    presenter: Presenter::default(),
                    drained: false,
                };
                decoder.start(0.0)?;
                Ok(decoder)
            }
        })
    }

    /// A fresh reader whose range starts two frames before `time` (the frame
    /// showing at `time` may start up to a frame before it, and a reader
    /// hands out the frames its range overlaps), to the end.
    fn start(&mut self, time: f64) -> Result<(), Error> {
        let path = self.path.clone();
        let lead = if self.info.frame_rate > 0.0 {
            2.0 / self.info.frame_rate
        } else {
            0.1
        };
        // a time past the end shows the last frame: start the reader before it
        let from = (time.min(self.info.duration) - lead).max(0.0);
        let format = match self.layout {
            PixelLayout::Rgba8 => PIXEL_FORMAT_BGRA,
            PixelLayout::Nv12 => PIXEL_FORMAT_NV12_VIDEO_RANGE,
        };
        let pair = autoreleasepool(|_| {
            // SAFETY: as in `open`; `kCVPixelBufferPixelFormatTypeKey` is a
            // `CFStringRef`, toll-free bridged to `NSString`, alive for the
            // process.
            unsafe {
                let mut error: Option<Retained<AnyObject>> = None;
                let reader: Option<Retained<AnyObject>> = msg_send![
                    class!(AVAssetReader),
                    assetReaderWithAsset: &*self.asset,
                    error: &mut error
                ];
                let reader = reader.ok_or_else(|| {
                    Error::video(&path, describe(error.as_deref(), "AVAssetReader"))
                })?;
                let format: Retained<AnyObject> =
                    msg_send![class!(NSNumber), numberWithUnsignedInt: format];
                let key = &*kCVPixelBufferPixelFormatTypeKey;
                let settings: Retained<AnyObject> =
                    msg_send![class!(NSDictionary), dictionaryWithObject: &*format, forKey: key];
                let output: Retained<AnyObject> = msg_send![
                    class!(AVAssetReaderTrackOutput),
                    assetReaderTrackOutputWithTrack: &*self.track,
                    outputSettings: &*settings
                ];
                let _: () = msg_send![&*output, setAlwaysCopiesSampleData: Bool::NO];
                let can: Bool = msg_send![&*reader, canAddOutput: &*output];
                if !can.as_bool() {
                    return Err(Error::video(
                        &path,
                        "AVAssetReader refused the track output",
                    ));
                }
                let _: () = msg_send![&*reader, addOutput: &*output];
                let range = CMTimeRange {
                    start: CMTime::seconds(from, self.timescale),
                    duration: CMTime::positive_infinity(),
                };
                let _: () = msg_send![&*reader, setTimeRange: range];
                let started: Bool = msg_send![&*reader, startReading];
                if !started.as_bool() {
                    let error: Option<Retained<AnyObject>> = msg_send![&*reader, error];
                    return Err(Error::video(
                        &path,
                        describe(error.as_deref(), "startReading"),
                    ));
                }
                Ok((reader, output))
            }
        })?;
        self.reader = Some(pair);
        self.drained = false;
        Ok(())
    }

    /// The next decoded frame in the reader's own order, `None` at its end.
    fn read(&mut self) -> Result<Option<VideoFrame>, Error> {
        let Some((reader, output)) = &self.reader else {
            return Ok(None);
        };
        let layout = self.layout;
        autoreleasepool(|_| loop {
            // SAFETY: `copyNextSampleBuffer` returns a +1 `CMSampleBufferRef`
            // or NULL; it is released below on every path. Its image buffer
            // is borrowed from it, locked read-only while its bytes are
            // copied, and unlocked before the release.
            unsafe {
                let sample: *mut OpaqueSampleBuffer = msg_send![&**output, copyNextSampleBuffer];
                if sample.is_null() {
                    let status: isize = msg_send![&**reader, status];
                    if status == READER_FAILED {
                        let error: Option<Retained<AnyObject>> = msg_send![&**reader, error];
                        return Err(Error::video(
                            &self.path,
                            describe(error.as_deref(), "decoding"),
                        ));
                    }
                    return Ok(None);
                }
                let time = CMSampleBufferGetPresentationTimeStamp(sample);
                let image = CMSampleBufferGetImageBuffer(sample);
                if image.is_null() || !time.is_valid() {
                    // a marker buffer (no picture): skip it
                    CFRelease(sample as *const c_void);
                    continue;
                }
                let frame = copy_pixels(image, layout, time.as_seconds());
                CFRelease(sample as *const c_void);
                return frame.map(Some).ok_or_else(|| {
                    Error::video(
                        &self.path,
                        "the decoder handed back an unexpected pixel format",
                    )
                });
            }
        })
    }
}

/// The pixel buffer's rows, tightly packed, in `layout`.
///
/// # Safety
///
/// `image` is a live `CVPixelBufferRef`.
unsafe fn copy_pixels(image: *mut c_void, layout: PixelLayout, time: f64) -> Option<VideoFrame> {
    // SAFETY: the caller's; every address read is inside a plane of the
    // locked buffer (rows below its height, bytes below its row stride).
    unsafe {
        if CVPixelBufferLockBaseAddress(image, LOCK_READ_ONLY) != 0 {
            return None;
        }
        let width = CVPixelBufferGetWidth(image);
        let height = CVPixelBufferGetHeight(image);
        let format = CVPixelBufferGetPixelFormatType(image);
        let data = match (layout, format) {
            (PixelLayout::Rgba8, PIXEL_FORMAT_BGRA) => {
                let base = CVPixelBufferGetBaseAddress(image) as *const u8;
                let stride = CVPixelBufferGetBytesPerRow(image);
                let mut data = Vec::with_capacity(width * height * 4);
                for row in 0..height {
                    let line = std::slice::from_raw_parts(base.add(row * stride), width * 4);
                    for bgra in line.chunks_exact(4) {
                        data.extend_from_slice(&[bgra[2], bgra[1], bgra[0], 255]);
                    }
                }
                Some(data)
            }
            (PixelLayout::Nv12, PIXEL_FORMAT_NV12_VIDEO_RANGE) => {
                let mut data = Vec::with_capacity(width * height * 3 / 2);
                for (plane, rows, bytes) in [
                    (0, height, width),
                    (1, height.div_ceil(2), width.div_ceil(2) * 2),
                ] {
                    let base = CVPixelBufferGetBaseAddressOfPlane(image, plane) as *const u8;
                    let stride = CVPixelBufferGetBytesPerRowOfPlane(image, plane);
                    for row in 0..rows {
                        data.extend_from_slice(std::slice::from_raw_parts(
                            base.add(row * stride),
                            bytes,
                        ));
                    }
                }
                Some(data)
            }
            _ => None,
        };
        CVPixelBufferUnlockBaseAddress(image, LOCK_READ_ONLY);
        Some(VideoFrame {
            width: width as u32,
            height: height as u32,
            time,
            layout,
            data: data?,
        })
    }
}

impl VideoDecoder for AssetDecoder {
    fn info(&self) -> VideoInfo {
        self.info
    }

    fn seek(&mut self, time: f64) -> Result<(), Error> {
        self.presenter.seek(time);
        self.start(time)
    }

    fn next_frame(&mut self) -> Result<Option<VideoFrame>, Error> {
        loop {
            if self.drained {
                return Ok(self.presenter.push(None));
            }
            let frame = self.read()?;
            self.drained = frame.is_none();
            if let Some(frame) = self.presenter.push(frame) {
                return Ok(Some(frame));
            }
        }
    }
}
