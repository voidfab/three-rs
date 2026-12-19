//! Ports of `three.js/src/textures/VideoTexture.js` and
//! `VideoFrameTexture.js`.
//!
//! In three.js a `VideoTexture` is a `Texture` whose image is a `<video>`
//! element: `generateMipmaps = false`, both filters `LinearFilter`, every
//! other default a `Texture`'s (`flipY` true), and each new frame the element
//! presents (`requestVideoFrameCallback`) sets `needsUpdate`, so the renderer
//! copies the frame into the GPU texture it already has. Here the element is
//! a [`Video`] and the frame its decoder's RGBA; [`VideoTexture::update`]
//! is the frame callback, and [`Texture::set_data`] the copy into the
//! texture already uploaded (one `write_texture`, no reallocation).
//!
//! A `VideoFrameTexture` takes WebCodecs `VideoFrame`s one at a time
//! (`setFrame( frame )`); here a [`VideoFrame`] from any
//! [`VideoDecoder`](crate::video::VideoDecoder).

use crate::textures::{MinFilter, Texture, TextureFilter};
use crate::video::{PixelLayout, Video, VideoFrame};
use crate::Error;

/// A texture with three's `VideoTexture` defaults over `width` x `height`
/// RGBA bytes.
fn video_texture(width: u32, height: u32, data: Vec<u8>) -> Texture {
    let texture = Texture::new(width, height, Some(data));
    texture.set_generate_mipmaps(false);
    texture.set_mag_filter(TextureFilter::Linear);
    texture.set_min_filter(MinFilter::Linear);
    texture
}

/// `new THREE.VideoTexture( video )`.
#[derive(Debug)]
pub struct VideoTexture {
    texture: Texture,
    video: Video,
}

impl VideoTexture {
    /// The texture over `video`, holding the frame showing at its current
    /// time (decoded now: a texture needs its size before it is sampled).
    pub fn new(mut video: Video) -> Result<Self, Error> {
        video.update()?;
        video.take_changed();
        let frame = video
            .frame()
            .ok_or_else(|| Error::video("", "the video has no frame at its current time"))?;
        assert_eq!(
            frame.layout,
            PixelLayout::Rgba8,
            "three-rs: a VideoTexture samples RGBA frames (Video::open)"
        );
        let texture = video_texture(frame.width, frame.height, frame.data.clone());
        Ok(Self { texture, video })
    }

    /// The `Texture` a material's `map` takes (a handle: the same texture).
    pub fn texture(&self) -> Texture {
        self.texture.clone()
    }

    /// The element, for `play()`, `currentTime` and the rest.
    pub fn video(&mut self) -> &mut Video {
        &mut self.video
    }

    /// Once a frame, before the render: the element's tick, and the new
    /// frame copied into the texture when it presented one
    /// (`requestVideoFrameCallback` setting `needsUpdate`). Returns whether
    /// it did.
    pub fn update(&mut self) -> Result<bool, Error> {
        self.video.update()?;
        if !self.video.take_changed() {
            return Ok(false);
        }
        let Some(frame) = self.video.frame() else {
            return Ok(false);
        };
        self.texture.set_data(frame.data.clone());
        Ok(true)
    }
}

/// `new THREE.VideoFrameTexture()`: a video texture fed one decoded frame at
/// a time (`setFrame( frame )`).
///
/// three's texture starts with no image and takes its size from the first
/// frame; a texture here needs its size up front, so it is made at the size
/// the decoder's configuration gives (WebCodecs' `codedWidth` /
/// `codedHeight`, [`crate::video::VideoInfo`]) and transparent black until a
/// frame arrives, which is what three's renderer samples from a texture with
/// no image.
#[derive(Debug)]
pub struct VideoFrameTexture {
    texture: Texture,
    time: Option<f64>,
}

impl VideoFrameTexture {
    /// The texture, `width` x `height`, before its first frame.
    pub fn new(width: u32, height: u32) -> Self {
        let data = vec![0; (width * height * 4) as usize];
        Self {
            texture: video_texture(width, height, data),
            time: None,
        }
    }

    /// The `Texture` a material's `map` takes (a handle: the same texture).
    pub fn texture(&self) -> Texture {
        self.texture.clone()
    }

    /// `videoTexture.setFrame( frame )`: `image = frame`, `needsUpdate =
    /// true`.
    pub fn set_frame(&mut self, frame: &VideoFrame) {
        assert_eq!(
            frame.layout,
            PixelLayout::Rgba8,
            "three-rs: a VideoFrameTexture samples RGBA frames"
        );
        assert_eq!(
            (frame.width, frame.height),
            self.texture.size(),
            "three-rs: a VideoFrameTexture's frames keep the size it was made at"
        );
        self.texture.set_data(frame.data.clone());
        self.time = Some(frame.time);
    }

    /// The presentation time of the frame it holds, s (`VideoFrame.timestamp`).
    pub fn frame_time(&self) -> Option<f64> {
        self.time
    }
}
