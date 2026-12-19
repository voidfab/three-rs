//! The video decoder (`three_rs::video`, TRS50) held to ffmpeg's decode of a
//! clip of our own (`tests/fixtures/video`, made by `tools/video_fixture.sh`:
//! ffmpeg's `testsrc2`, 320x192, 24 fps, 3 s, H.264 High with two B-frames,
//! tagged BT.709 limited range).
//!
//! H.264 decoding is bit-exact by the standard: every conforming decoder
//! produces the same luma and chroma planes from the same stream. So the
//! planes (`PixelLayout::Nv12`) are held to ffmpeg's with no tolerance at
//! all, every frame, in presentation order, and through seeks. The RGBA
//! layout is the platform's own YCbCr to RGB conversion, which no standard
//! pins (the chroma upsampling filter and the rounding are each converter's
//! own); it is held to BT.709 limited range of those planes, computed here
//! with AVFoundation's chroma upsampling, within rounding.
//!
//! macOS only: AVFoundation is the decoder (`video::open` has none
//! elsewhere, which the last test checks off macOS).

use std::path::PathBuf;

use three_rs::video::{self, PixelLayout, Video, VideoDecoder};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 192;
const FPS: f64 = 24.0;
const FRAMES: usize = 72;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/video")
        .join(name)
}

fn clip() -> PathBuf {
    fixture("testsrc2_320x192.mp4")
}

/// An 8-bit PNG's samples and size.
fn png(name: &str) -> (u32, u32, png::ColorType, Vec<u8>) {
    let decoder = png::Decoder::new(std::io::BufReader::new(
        std::fs::File::open(fixture(name)).expect("fixture PNG"),
    ));
    let mut reader = decoder.read_info().expect("PNG header");
    let mut data = vec![0; reader.output_buffer_size().expect("PNG size")];
    let info = reader.next_frame(&mut data).expect("PNG data");
    data.truncate(info.buffer_size());
    assert_eq!(info.bit_depth, png::BitDepth::Eight, "{name}");
    (info.width, info.height, info.color_type, data)
}

fn fnv1a64(bytes: impl IntoIterator<Item = u8>) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// An NV12 frame's planes in I420 order (Y, then all of U, then all of V),
/// the order ffmpeg's `yuv420p` and `frames.txt` hash.
fn i420(frame: &video::VideoFrame) -> Vec<u8> {
    let uv = frame.uv_plane();
    let mut out = frame.y_plane().to_vec();
    out.extend(uv.iter().step_by(2));
    out.extend(uv.iter().skip(1).step_by(2));
    out
}

fn open(layout: PixelLayout) -> Box<dyn VideoDecoder> {
    video::open(clip(), layout).expect("AVFoundation opens the fixture")
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "AVFoundation is the only decoder")]
fn the_clip_is_described_as_ffmpeg_made_it() {
    let info = open(PixelLayout::Nv12).info();
    assert_eq!((info.width, info.height), (WIDTH, HEIGHT));
    assert!((info.frame_rate - FPS).abs() < 1e-3, "{info:?}");
    assert!(
        (info.duration - FRAMES as f64 / FPS).abs() < 1e-3,
        "{info:?}"
    );
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "AVFoundation is the only decoder")]
fn every_frame_in_presentation_order_is_ffmpegs_to_the_byte() {
    let expected: Vec<(usize, u64)> = std::fs::read_to_string(fixture("frames.txt"))
        .unwrap()
        .lines()
        .map(|line| {
            let (n, hash) = line.split_once(' ').unwrap();
            (n.parse().unwrap(), u64::from_str_radix(hash, 16).unwrap())
        })
        .collect();
    assert_eq!(expected.len(), FRAMES);
    let mut decoder = open(PixelLayout::Nv12);
    let mut n = 0;
    while let Some(frame) = decoder.next_frame().unwrap() {
        assert!(n < FRAMES, "more frames than ffmpeg decodes");
        assert_eq!((frame.width, frame.height), (WIDTH, HEIGHT));
        assert!(
            (frame.time - n as f64 / FPS).abs() < 1e-6,
            "frame {n} presents at {} s, not {} s",
            frame.time,
            n as f64 / FPS
        );
        assert_eq!(
            fnv1a64(i420(&frame)),
            expected[n].1,
            "frame {n}'s planes differ from ffmpeg's"
        );
        n += 1;
    }
    assert_eq!(n, FRAMES);
}

/// Frame 31 (a B-frame, 31/24 s) through a seek, plane by plane against
/// ffmpeg's PNGs: what a test that hashed would not show, where it differs.
#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "AVFoundation is the only decoder")]
fn a_seek_lands_on_the_frame_showing_and_its_planes_are_ffmpegs() {
    let (_, _, _, y) = png("frame31_y.png");
    let (cw, ch, _, u) = png("frame31_u.png");
    let (_, _, _, v) = png("frame31_v.png");
    assert_eq!((cw, ch), (WIDTH / 2, HEIGHT / 2));
    let mut decoder = open(PixelLayout::Nv12);
    // at its start and part way through its span
    for time in [31.0 / FPS, 31.4 / FPS, 31.99 / FPS] {
        let frame = video::frame_at(&mut *decoder, time).unwrap().unwrap();
        assert!(
            (frame.time - 31.0 / FPS).abs() < 1e-6,
            "at {time} s: frame at {} s",
            frame.time
        );
        let differ = frame
            .y_plane()
            .iter()
            .zip(&y)
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(
            differ, 0,
            "at {time} s: {differ} luma samples differ from ffmpeg's"
        );
        let uv = frame.uv_plane();
        let cb: Vec<u8> = uv.iter().step_by(2).copied().collect();
        let cr: Vec<u8> = uv.iter().skip(1).step_by(2).copied().collect();
        assert_eq!(cb, u, "at {time} s: Cb differs from ffmpeg's");
        assert_eq!(cr, v, "at {time} s: Cr differs from ffmpeg's");
    }
    // back, forward, before the start and past the end
    for (time, n) in [
        (2.5, 60),
        (0.0, 0),
        (1.0, 24),
        (-1.0, 0),
        (10.0, FRAMES - 1),
        (0.5, 12),
    ] {
        let frame = video::frame_at(&mut *decoder, time).unwrap().unwrap();
        assert!(
            (frame.time - n as f64 / FPS).abs() < 1e-6,
            "at {time} s: frame at {} s, not frame {n}",
            frame.time
        );
    }
}

/// BT.709 limited-range YCbCr to RGB of a 4:2:0 frame, its chroma
/// upsampled bilinearly from samples sited on the even luma pixels (the
/// top-left of each 2x2 block), the edges clamped: what AVFoundation's
/// `32BGRA` output computes from the planes, measured to within rounding
/// on this fixture (TRS50: mean 0.32 of 255, worst 3; the same planes with
/// the chroma sited between the luma rows, H.264's default, are mean 1.51
/// and worst 105 off it). `(kr, kb)` picks the matrix.
fn ycbcr_to_rgb(y: &[u8], u: &[u8], v: &[u8], (kr, kb): (f64, f64)) -> Vec<u8> {
    let (w, h) = (WIDTH as usize, HEIGHT as usize);
    let (cw, ch) = (w / 2, h / 2);
    let chroma = |plane: &[u8], x: usize, y: usize| {
        let (fx, fy) = (x as f64 / 2.0, y as f64 / 2.0);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (ax, ay) = (fx - x0 as f64, fy - y0 as f64);
        let at = |i: usize, j: usize| f64::from(plane[j.min(ch - 1) * cw + i.min(cw - 1)]);
        at(x0, y0) * (1.0 - ax) * (1.0 - ay)
            + at(x0 + 1, y0) * ax * (1.0 - ay)
            + at(x0, y0 + 1) * (1.0 - ax) * ay
            + at(x0 + 1, y0 + 1) * ax * ay
    };
    let kg = 1.0 - kr - kb;
    let mut out = Vec::with_capacity(w * h * 3);
    for row in 0..h {
        for col in 0..w {
            let luma = (f64::from(y[row * w + col]) - 16.0) * 255.0 / 219.0;
            let cb = (chroma(u, col, row) - 128.0) * 255.0 / 224.0;
            let cr = (chroma(v, col, row) - 128.0) * 255.0 / 224.0;
            let r = luma + 2.0 * (1.0 - kr) * cr;
            let b = luma + 2.0 * (1.0 - kb) * cb;
            let g = (luma - kr * r - kb * b) / kg;
            out.extend([r, g, b].map(|c| c.round().clamp(0.0, 255.0) as u8));
        }
    }
    out
}

/// Mean channel difference, pixels off by more than 12 in a channel, and
/// the worst channel difference, of RGBA `ours` against RGB `theirs`.
fn rgb_difference(ours: &[u8], theirs: &[u8]) -> (f64, usize, u8) {
    let (mut total, mut far, mut worst) = (0u64, 0usize, 0u8);
    for (ours, theirs) in ours.chunks_exact(4).zip(theirs.chunks_exact(3)) {
        assert_eq!(ours[3], 255, "opaque");
        let d = [0, 1, 2].map(|c| ours[c].abs_diff(theirs[c]));
        total += d.iter().map(|&d| u64::from(d)).sum::<u64>();
        let max = d.into_iter().max().unwrap();
        far += usize::from(max > 12);
        worst = worst.max(max);
    }
    let pixels = theirs.len() / 3;
    (total as f64 / (pixels * 3) as f64, far, worst)
}

/// The RGBA layout is AVFoundation's own YCbCr to RGB conversion. It is held
/// to BT.709 limited range computed here from ffmpeg's planes of the frame
/// (which the decoder's own planes equal to the byte, above), with the
/// chroma upsampling AVFoundation uses ([`ycbcr_to_rgb`]): every channel of
/// every pixel within 3 of 255, the rounding of two converters, and the mean
/// under 0.5. The fixture is tagged BT.709, and the same planes through
/// BT.601 miss by far more (mean 6.3, over half the frame off by more than
/// 12), so a decoder that ignored the tag would fail here.
#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "AVFoundation is the only decoder")]
fn rgba_frames_are_bt709_limited_range_of_the_planes() {
    let planes: Vec<Vec<u8>> = ["y", "u", "v"]
        .into_iter()
        .map(|p| png(&format!("frame31_{p}.png")).3)
        .collect();
    let bt709 = ycbcr_to_rgb(&planes[0], &planes[1], &planes[2], (0.2126, 0.0722));
    let bt601 = ycbcr_to_rgb(&planes[0], &planes[1], &planes[2], (0.299, 0.114));
    let mut decoder = open(PixelLayout::Rgba8);
    let frame = video::frame_at(&mut *decoder, 31.0 / FPS).unwrap().unwrap();
    assert_eq!(frame.layout, PixelLayout::Rgba8);
    assert_eq!(frame.data.len(), (WIDTH * HEIGHT * 4) as usize);
    let pixels = (WIDTH * HEIGHT) as usize;
    let (mean, far, worst) = rgb_difference(&frame.data, &bt709);
    println!("RGBA against BT.709 of the planes: mean {mean:.3}, over 12 in {far} of {pixels} pixels, worst {worst}");
    assert!(worst <= 3, "worst channel difference {worst}");
    assert!(mean < 0.5, "mean channel difference {mean:.3}");
    let (mean, far, worst) = rgb_difference(&frame.data, &bt601);
    println!("RGBA against BT.601 of the planes: mean {mean:.3}, over 12 in {far} of {pixels} pixels, worst {worst}");
    // measured: mean 6.3, 56% of the pixels over 12
    assert!(
        mean > 3.0 && far * 4 > pixels,
        "BT.601 should miss a quarter of the frame and more: mean {mean:.3}, {far} of {pixels}"
    );
}

/// The element: paused, it holds the frame at its current time whatever the
/// clock does; playing, it moves on by the page clock (`performance.now()`,
/// pinned here as three's injection pins it) and wraps when it loops.
#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "AVFoundation is the only decoder")]
fn the_element_shows_the_frame_at_its_time_and_plays_by_the_page_clock() {
    let shown = |video: &Video| (video.frame().unwrap().time * FPS).round() as usize;
    three_rs::testing::pin_time(Some(0.0));
    let mut video = Video::open(clip()).unwrap();
    video.set_current_time(1.25);
    video.update().unwrap();
    assert_eq!(shown(&video), 30);
    assert!(video.take_changed());
    three_rs::testing::pin_time(Some(4000.0));
    video.update().unwrap();
    assert_eq!(shown(&video), 30, "paused: the clock moves nothing");
    assert!(!video.take_changed());

    video.play();
    video.update().unwrap(); // the first tick only reads the clock
    three_rs::testing::pin_time(Some(4500.0));
    video.update().unwrap();
    assert!((video.current_time() - 1.75).abs() < 1e-9);
    assert_eq!(shown(&video), 42);
    assert!(video.take_changed());

    video.looping = true;
    video.set_current_time(2.9);
    video.update().unwrap();
    three_rs::testing::pin_time(Some(5000.0));
    video.update().unwrap();
    assert!(
        (video.current_time() - 0.4).abs() < 1e-9,
        "{}",
        video.current_time()
    );
    assert_eq!(shown(&video), 9);
    three_rs::testing::pin_time(None);
}

#[test]
#[cfg_attr(target_os = "macos", ignore = "macOS has AVFoundation")]
fn there_is_no_decoder_elsewhere() {
    assert!(video::open(clip(), PixelLayout::Rgba8).is_err());
}
