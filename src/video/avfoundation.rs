//! The macOS decoder: AVFoundation's `AVAssetReader` over an
//! `AVAssetReaderTrackOutput` with decompression settings, which decodes
//! through VideoToolbox.
//!
//! Bound by hand on `objc2`'s message sending and the C entry points of
//! CoreMedia and CoreVideo (the `objc2-av-foundation` family is not in the
//! tree, and a few selectors and functions do not need it). Each frame is a
//! `CMSampleBuffer` whose image buffer is a `CVPixelBuffer`, asked for
//! IOSurface-backed and Metal-compatible. The decoder keeps that buffer
//! ([`PixelBuffer`], a [`VideoSurface`](super::VideoSurface)'s inside): the
//! copy path copies its rows out tightly packed (the buffer pads them), and
//! the shared path ([`PixelBuffer::textures`], TRS53) makes Metal textures over
//! its IOSurface with a `CVMetalTextureCache` and hands them to wgpu through
//! its Metal hal, with no copy at all.

use std::cell::RefCell;
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::ptr::{self, NonNull};

use objc2::encode::{Encode, Encoding, RefEncode};
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};

use super::{PixelLayout, Presenter, VideoDecoder, VideoFrame, VideoInfo, VideoSurface};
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
    fn CFRetain(cf: *const c_void) -> *const c_void;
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
    static kCVPixelBufferIOSurfacePropertiesKey: *const AnyObject;
    static kCVPixelBufferMetalCompatibilityKey: *const AnyObject;
    fn CVPixelBufferLockBaseAddress(pixel_buffer: *mut c_void, flags: u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(pixel_buffer: *mut c_void, flags: u64) -> i32;
    fn CVPixelBufferGetPixelFormatType(pixel_buffer: *mut c_void) -> u32;
    fn CVPixelBufferGetWidth(pixel_buffer: *mut c_void) -> usize;
    fn CVPixelBufferGetHeight(pixel_buffer: *mut c_void) -> usize;
    fn CVPixelBufferGetBaseAddress(pixel_buffer: *mut c_void) -> *mut c_void;
    fn CVPixelBufferGetBytesPerRow(pixel_buffer: *mut c_void) -> usize;
    fn CVPixelBufferGetBaseAddressOfPlane(pixel_buffer: *mut c_void, plane: usize) -> *mut c_void;
    fn CVPixelBufferGetBytesPerRowOfPlane(pixel_buffer: *mut c_void, plane: usize) -> usize;
    fn CVPixelBufferGetWidthOfPlane(pixel_buffer: *mut c_void, plane: usize) -> usize;
    fn CVPixelBufferGetHeightOfPlane(pixel_buffer: *mut c_void, plane: usize) -> usize;
    fn CVPixelBufferGetIOSurface(pixel_buffer: *mut c_void) -> *mut c_void;
    fn CVMetalTextureCacheCreate(
        allocator: *const c_void,
        cache_attributes: *const c_void,
        metal_device: *mut c_void,
        texture_attributes: *const c_void,
        cache_out: *mut *mut c_void,
    ) -> i32;
    fn CVMetalTextureCacheCreateTextureFromImage(
        allocator: *const c_void,
        texture_cache: *mut c_void,
        source_image: *mut c_void,
        texture_attributes: *const c_void,
        pixel_format: usize,
        width: usize,
        height: usize,
        plane_index: usize,
        texture_out: *mut *mut c_void,
    ) -> i32;
    fn CVMetalTextureGetTexture(image: *mut c_void) -> *mut AnyObject;
    fn CVMetalTextureCacheFlush(texture_cache: *mut c_void, options: u64);
}

/// `MTLPixelFormatR8Unorm`.
const MTL_R8_UNORM: usize = 10;
/// `MTLPixelFormatRG8Unorm`.
const MTL_RG8_UNORM: usize = 30;
/// `MTLPixelFormatBGRA8Unorm`.
const MTL_BGRA8_UNORM: usize = 80;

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
    /// [`VideoDecoder::keep_surfaces`]: hand frames out as their pixel
    /// buffers rather than copied.
    keep: bool,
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
                    keep: false,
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
                // IOSurface-backed and Metal-compatible, so a frame can be
                // sampled where it was decoded (`PixelBuffer::textures`);
                // the pixels are the same either way.
                let settings: Retained<AnyObject> =
                    msg_send![class!(NSMutableDictionary), dictionary];
                let _: () = msg_send![
                    &*settings,
                    setObject: &*format,
                    forKey: &*kCVPixelBufferPixelFormatTypeKey
                ];
                let surface_properties: Retained<AnyObject> =
                    msg_send![class!(NSDictionary), dictionary];
                let _: () = msg_send![
                    &*settings,
                    setObject: &*surface_properties,
                    forKey: &*kCVPixelBufferIOSurfacePropertiesKey
                ];
                let metal: Retained<AnyObject> =
                    msg_send![class!(NSNumber), numberWithBool: Bool::YES];
                let _: () = msg_send![
                    &*settings,
                    setObject: &*metal,
                    forKey: &*kCVPixelBufferMetalCompatibilityKey
                ];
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

    /// The next decoded frame in the reader's own order, `None` at its end:
    /// its pixel buffer, kept ([`VideoFrame::surface`], `data` empty).
    fn read(&mut self) -> Result<Option<VideoFrame>, Error> {
        let Some((reader, output)) = &self.reader else {
            return Ok(None);
        };
        let layout = self.layout;
        autoreleasepool(|_| loop {
            // SAFETY: `copyNextSampleBuffer` returns a +1 `CMSampleBufferRef`
            // or NULL; it is released below on every path. Its image buffer
            // is borrowed from it and retained (`PixelBuffer::retain`) before
            // the release.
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
                let buffer = PixelBuffer::retain(image);
                CFRelease(sample as *const c_void);
                let expected = match layout {
                    PixelLayout::Rgba8 => PIXEL_FORMAT_BGRA,
                    PixelLayout::Nv12 => PIXEL_FORMAT_NV12_VIDEO_RANGE,
                };
                if CVPixelBufferGetPixelFormatType(buffer.as_ptr()) != expected {
                    return Err(Error::video(
                        &self.path,
                        "the decoder handed back an unexpected pixel format",
                    ));
                }
                let (width, height) = (
                    CVPixelBufferGetWidth(buffer.as_ptr()) as u32,
                    CVPixelBufferGetHeight(buffer.as_ptr()) as u32,
                );
                return Ok(Some(VideoFrame {
                    width,
                    height,
                    time: time.as_seconds(),
                    layout,
                    data: Vec::new(),
                    surface: Some(VideoSurface {
                        width,
                        height,
                        layout,
                        buffer,
                    }),
                }));
            }
        })
    }

    /// A frame as the caller asked for it: the copy path copies a kept
    /// buffer's pixels out and lets the buffer go.
    fn deliver(&self, mut frame: VideoFrame) -> VideoFrame {
        if !self.keep {
            if let Some(surface) = frame.surface.take() {
                frame.data = surface.to_bytes();
            }
        }
        frame
    }
}

/// A retained `CVPixelBufferRef`: one reference, released on drop; a clone
/// is another reference to the same buffer.
pub(crate) struct PixelBuffer(NonNull<c_void>);

// SAFETY: CoreVideo's retain and release are thread-safe, and the buffer is
// only read (locked read-only, or sampled by the GPU) once decoded.
unsafe impl Send for PixelBuffer {}
// SAFETY: as above; nothing mutates a decoded buffer.
unsafe impl Sync for PixelBuffer {}

impl PixelBuffer {
    /// One more reference to `image`.
    ///
    /// # Safety
    ///
    /// `image` is a live, non-null `CVPixelBufferRef`.
    unsafe fn retain(image: *mut c_void) -> Self {
        // SAFETY: the caller's.
        unsafe { CFRetain(image) };
        Self(NonNull::new(image).expect("three-rs: a null pixel buffer"))
    }

    fn as_ptr(&self) -> *mut c_void {
        self.0.as_ptr()
    }

    /// The rows, tightly packed, in `layout` (which [`AssetDecoder::read`]
    /// checked the buffer is in).
    pub(super) fn to_bytes(&self, layout: PixelLayout) -> Vec<u8> {
        let image = self.as_ptr();
        // SAFETY: `image` is live while `self` is; every address read is
        // inside a plane of the locked buffer (rows below its height, bytes
        // below its row stride).
        unsafe {
            assert_eq!(
                CVPixelBufferLockBaseAddress(image, LOCK_READ_ONLY),
                0,
                "three-rs: the pixel buffer would not lock"
            );
            let width = CVPixelBufferGetWidth(image);
            let height = CVPixelBufferGetHeight(image);
            let data = match layout {
                PixelLayout::Rgba8 => {
                    let base = CVPixelBufferGetBaseAddress(image) as *const u8;
                    let stride = CVPixelBufferGetBytesPerRow(image);
                    let mut data = Vec::with_capacity(width * height * 4);
                    for row in 0..height {
                        let line = std::slice::from_raw_parts(base.add(row * stride), width * 4);
                        for bgra in line.chunks_exact(4) {
                            data.extend_from_slice(&[bgra[2], bgra[1], bgra[0], 255]);
                        }
                    }
                    data
                }
                PixelLayout::Nv12 => {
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
                    data
                }
            };
            CVPixelBufferUnlockBaseAddress(image, LOCK_READ_ONLY);
            data
        }
    }

    /// Metal textures over the buffer's IOSurface, wrapped as wgpu textures
    /// on `device` (see [`VideoSurface::textures`]).
    pub(super) fn textures(
        &self,
        device: &wgpu::Device,
        layout: PixelLayout,
    ) -> Option<Vec<wgpu::Texture>> {
        let image = self.as_ptr();
        // SAFETY: `image` is live while `self` is.
        if unsafe { CVPixelBufferGetIOSurface(image) }.is_null() {
            return None;
        }
        // SAFETY: the hal device is only read (its `MTLDevice`), and not
        // kept past this call.
        let hal = unsafe { device.as_hal::<wgpu::hal::api::Metal>() }?;
        let metal_device = Retained::as_ptr(hal.raw_device()) as *mut c_void;
        drop(hal);
        let planes: &[(usize, wgpu::TextureFormat)] = match layout {
            PixelLayout::Rgba8 => &[(MTL_BGRA8_UNORM, wgpu::TextureFormat::Bgra8Unorm)],
            PixelLayout::Nv12 => &[
                (MTL_R8_UNORM, wgpu::TextureFormat::R8Unorm),
                (MTL_RG8_UNORM, wgpu::TextureFormat::Rg8Unorm),
            ],
        };
        let cache = texture_cache(metal_device)?;
        let mut textures = Vec::with_capacity(planes.len());
        for (plane, &(metal_format, format)) in planes.iter().enumerate() {
            // SAFETY: a planar buffer's planes are indexed from 0 and a
            // packed one has only plane 0; the cache and the buffer are live;
            // the Metal texture is borrowed from the `CVMetalTexture`, which
            // `Held` keeps (with the buffer) until wgpu drops the texture.
            unsafe {
                let (width, height) = if layout == PixelLayout::Nv12 {
                    (
                        CVPixelBufferGetWidthOfPlane(image, plane),
                        CVPixelBufferGetHeightOfPlane(image, plane),
                    )
                } else {
                    (CVPixelBufferGetWidth(image), CVPixelBufferGetHeight(image))
                };
                let mut cv_texture: *mut c_void = ptr::null_mut();
                let status = CVMetalTextureCacheCreateTextureFromImage(
                    ptr::null(),
                    cache,
                    image,
                    ptr::null(),
                    metal_format,
                    width,
                    height,
                    plane,
                    &mut cv_texture,
                );
                if status != 0 || cv_texture.is_null() {
                    return None;
                }
                let held = Held {
                    texture: cv_texture,
                    _buffer: self.clone(),
                };
                let metal = CVMetalTextureGetTexture(cv_texture);
                if metal.is_null() {
                    return None;
                }
                // The texture's own `MTLTextureType` (2D), asked of it.
                let raw_type = msg_send![&*metal, textureType];
                let (width, height) = (width as u32, height as u32);
                let hal_texture = wgpu::hal::metal::Device::texture_from_raw(
                    Retained::retain(metal.cast())?,
                    format,
                    raw_type,
                    1,
                    1,
                    wgpu::hal::CopyExtent {
                        width,
                        height,
                        depth: 1,
                    },
                    Some(Box::new(move || drop(held))),
                );
                textures.push(device.create_texture_from_hal::<wgpu::hal::api::Metal>(
                    hal_texture,
                    &wgpu::TextureDescriptor {
                        label: Some("three-rs video surface"),
                        size: wgpu::Extent3d {
                            width,
                            height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
                        view_formats: &[],
                    },
                    wgpu::TextureUses::RESOURCE,
                ));
            }
        }
        Some(textures)
    }
}

impl Clone for PixelBuffer {
    fn clone(&self) -> Self {
        // SAFETY: `self` holds a reference, so the buffer is live.
        unsafe { Self::retain(self.as_ptr()) }
    }
}

impl Drop for PixelBuffer {
    fn drop(&mut self) {
        // SAFETY: the one reference this handle holds.
        unsafe { CFRelease(self.as_ptr()) };
    }
}

impl PartialEq for PixelBuffer {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl std::fmt::Debug for PixelBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("PixelBuffer").field(&self.0).finish()
    }
}

/// What a wgpu texture made over a pixel buffer keeps alive: the
/// `CVMetalTexture` (+1) its Metal texture is borrowed from, and the buffer.
struct Held {
    texture: *mut c_void,
    _buffer: PixelBuffer,
}

// SAFETY: a `CVMetalTexture` is a CoreFoundation object, released from any
// thread; wgpu runs the drop callback when its last use is done.
unsafe impl Send for Held {}
// SAFETY: as above; nothing reads through `Held`.
unsafe impl Sync for Held {}

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: the reference `CVMetalTextureCacheCreateTextureFromImage`
        // returned.
        unsafe { CFRelease(self.texture) };
        // `_buffer` is released after it, by its own drop.
    }
}

/// The `CVMetalTextureCache` for `metal_device` on this thread, made on
/// first use and kept (it retains the device; a process has one `MTLDevice`
/// object per GPU), flushed of textures no longer in use each time it is
/// asked for.
fn texture_cache(metal_device: *mut c_void) -> Option<*mut c_void> {
    thread_local! {
        static CACHES: RefCell<Vec<(usize, usize)>> = const { RefCell::new(Vec::new()) };
    }
    CACHES.with(|caches| {
        let mut caches = caches.borrow_mut();
        let key = metal_device as usize;
        if let Some(&(_, cache)) = caches.iter().find(|(device, _)| *device == key) {
            // SAFETY: a cache this thread made and keeps.
            unsafe { CVMetalTextureCacheFlush(cache as *mut c_void, 0) };
            return Some(cache as *mut c_void);
        }
        let mut cache: *mut c_void = ptr::null_mut();
        // SAFETY: `metal_device` is the live `MTLDevice` of a wgpu device the
        // caller holds; the cache retains it.
        let status = unsafe {
            CVMetalTextureCacheCreate(
                ptr::null(),
                ptr::null(),
                metal_device,
                ptr::null(),
                &mut cache,
            )
        };
        if status != 0 || cache.is_null() {
            return None;
        }
        caches.push((key, cache as usize));
        Some(cache)
    })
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
                return Ok(self.presenter.push(None).map(|f| self.deliver(f)));
            }
            let frame = self.read()?;
            self.drained = frame.is_none();
            if let Some(frame) = self.presenter.push(frame) {
                return Ok(Some(self.deliver(frame)));
            }
        }
    }

    fn keep_surfaces(&mut self, keep: bool) -> bool {
        self.keep = keep;
        keep
    }
}
