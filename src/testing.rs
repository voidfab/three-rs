//! The determinism the e2e harness injects into the page
//! (`three.js/test/e2e/deterministic-injection.js`), so the ported example can
//! reproduce the reference screenshot, and the harness's image comparison
//! itself ([`compare()`](crate::testing::compare)), so a gate outside this crate grades
//! the same way.

mod strip;

#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::process::Command;

pub use strip::{strip, Step, Strip, StripFrame};

/// `Math.random` as the grader replaces it:
///
/// ```js
/// let seed = Math.PI / 4;
/// window.Math.random = function () {
///     const x = Math.sin( seed ++ ) * 10000;
///     return x - Math.floor( x );
/// };
/// ```
///
/// The arithmetic is f64 throughout, matching JavaScript numbers.
#[derive(Debug, Clone)]
pub struct DeterministicRandom {
    seed: f64,
}

impl Default for DeterministicRandom {
    fn default() -> Self {
        Self::new()
    }
}

impl DeterministicRandom {
    pub fn new() -> Self {
        Self {
            seed: std::f64::consts::PI / 4.0,
        }
    }

    /// Consume `n` draws without using them — what any `Math.random()` call the
    /// page makes *before* the graded frame does to the shared sequence.
    pub fn skip(&mut self, n: usize) {
        for _ in 0..n {
            self.next();
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f64 {
        let x = self.seed.sin() * 10000.0;
        self.seed += 1.0;
        x - x.floor()
    }
}

/// The video decoder's fixture clip, a clip of the fork's own
/// (`tests/fixtures/video/testsrc2_320x192.mp4`, ffmpeg's `testsrc2`, made by
/// `tools/video_fixture.sh`): what `tests/video_decoder.rs` holds the decoder
/// to and what the `video_curved_screen` scene plays. A path in this
/// checkout, read at run time like three's assets.
pub fn video_fixture() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/video/testsrc2_320x192.mp4")
}

/// The harness' clock injection: pins [`crate::utils::now_ms`] (`performance
/// .now()`) and [`crate::utils::date_now_ms`] (`Date.now()`) to `ms`, or
/// restores the real clocks with `None`.
///
/// This is three.js' `test/e2e/deterministic-injection.js`:
///
/// ```js
/// Date.now = () => 0;
/// performance.now = () => 0;
/// ```
///
/// Every ported example's `main()` calls `pin_time( Some( 0.0 ) )`, and so
/// does each rung of `tests/e2e`, which is why an `animate()` that reads the
/// clock faithfully still produces exactly the frame the reference screenshot
/// holds. A viewer or a browser leaves it unset and the same `animate()`
/// animates.
///
/// The override is per thread: the e2e harness runs its rungs on Rust's test
/// threads and each pins its own.
pub fn pin_time(ms: Option<f64>) {
    crate::utils::time::pin(ms);
}

/// Writes RGBA8 pixels as a PNG — the same container `page.screenshot()`
/// produces, so the comparator's decode path is identical.
///
/// Not gated to native, unlike [`compare`], although a browser has nowhere to
/// write to: every ported example's `main()` calls it, and the browser shell
/// compiles those examples as modules (`#[path = "../../examples/<name>.rs"]`)
/// exactly as the viewer and the e2e harness do. `std::fs` compiles for
/// wasm32-unknown-unknown and fails at run time, which is the right shape here
/// — nothing in a page ever reaches an example's `main()`.
pub fn write_png(path: &str, width: u32, height: u32, pixels: &[u8]) {
    try_write_png(path, width, height, pixels).expect("three-rs: cannot write PNG");
}

/// Write RGBA8 pixels and return file, encoding and flush errors to the caller.
pub fn try_write_png(
    path: &str,
    width: u32,
    height: u32,
    pixels: &[u8],
) -> Result<(), png::EncodingError> {
    if let Some(parent) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::fs::File::create(path)?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(pixels)?;
    writer.finish()
}

/// What `page.screenshot()` sees where the canvas is not opaque: Chrome
/// composites the canvas — `alphaMode: 'premultiplied'`, which three.js asks
/// for whenever the renderer's `alpha` is on, the default — over the page
/// behind it, `source-over` on 8-bit sRGB values.
///
/// Every rung so far either covers the whole canvas or sits on
/// `example.css`'s black body, where the composite changes nothing. A page
/// that leaves the canvas transparent over a coloured `<body>` (its own
/// `<style>`, not the reference image, gives the colour) needs this before
/// its frame is graded: `webgpu_textures_anisotropy` clears to
/// `( 0, 0, 0, 0 )` and draws the floor only below the horizon.
pub fn composite_over_page(pixels: &mut [u8], page_background: u32) {
    let page = [
        (page_background >> 16) & 0xff,
        (page_background >> 8) & 0xff,
        page_background & 0xff,
    ];
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let transparency = 255 - u32::from(pixel[3]);
        for (channel, &behind) in pixel.iter_mut().zip(&page) {
            let over = u32::from(*channel) + (behind * transparency + 127) / 255;
            *channel = over.min(255) as u8;
        }
        pixel[3] = 255;
    }
}

/// A vendored upstream checkout the examples and tests read from: `env_var` if
/// set, else `$HOME/src/vendor/<name>`. Nothing under `src/` reads these; only
/// the examples (their textures and models come from Three's own `examples/`)
/// and the tests (Three's e2e reference screenshots) do.
#[cfg(not(target_arch = "wasm32"))]
pub fn vendor_dir(env_var: &str, name: &str) -> std::path::PathBuf {
    try_vendor_dir(env_var, name).expect("HOME")
}

#[cfg(not(target_arch = "wasm32"))]
fn try_vendor_dir(env_var: &str, name: &str) -> Option<std::path::PathBuf> {
    match std::env::var(env_var) {
        Ok(dir) => Some(dir.into()),
        Err(_) => Some(
            std::path::PathBuf::from(std::env::var("HOME").ok()?)
                .join("src/vendor")
                .join(name),
        ),
    }
}

/// Resolve the native checkout root without requiring HOME for asset-free scenes.
#[cfg(not(target_arch = "wasm32"))]
pub fn try_three_js_dir() -> Option<std::path::PathBuf> {
    try_vendor_dir("THREE_JS_DIR", "three.js")
}

/// A fixed virtual root in a browser, where there is no checkout, no `$HOME`
/// and no environment to read one out of.
///
/// The paths the examples build under it are never opened: they are the keys
/// [`crate::io::preload`] is called with, so all that matters is that the host
/// and the example agree, and they agree by both going through this function.
/// The browser shell derives each key as
/// `three_js_dir().join(<path relative to the three.js checkout>)`, exactly the
/// relative paths a native run recorded into the example's manifest (#128).
#[cfg(target_arch = "wasm32")]
pub fn vendor_dir(_env_var: &str, name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from("/vendor").join(name)
}

/// The three.js checkout (`THREE_JS_DIR`), at the commit CI pins
/// (`THREE_JS_REV` in `.github/workflows/ci.yml`). See `docs/grader.md`.
///
/// A host that runs the examples outside this repository (a gallery in
/// another program) names the checkout once with [`set_three_js_dir`], which
/// wins over the environment.
pub fn three_js_dir() -> std::path::PathBuf {
    let set = THREE_JS_DIR
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    set.unwrap_or_else(|| vendor_dir("THREE_JS_DIR", "three.js"))
}

static THREE_JS_DIR: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

/// Names the three.js checkout [`three_js_dir`] answers with, for the whole
/// process; `None` goes back to `THREE_JS_DIR` and the default. The examples
/// read their textures and models under it, so a host that ships none of
/// three's assets points it at a checkout the user has.
pub fn set_three_js_dir(dir: Option<std::path::PathBuf>) {
    *THREE_JS_DIR
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = dir;
}

/// What `test/e2e/puppeteer.js`'s `checkFile()` computes for one frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    pub width: u32,
    pub height: u32,
    pub num_different_pixels: u64,
    /// `num_different_pixels` as a percentage of the frame.
    pub different_pixels: f64,
    /// The grader's ceiling on `different_pixels`, 0.1.
    pub max_different_pixels: f64,
    pub pass: bool,
}

/// Runs three.js' own comparator over a rendered frame, unchanged: `actual`
/// is a PNG at the harness's `viewScale` of 2 (what [`write_png`] writes from
/// an 800 × 500 canvas), `expected` a reference JPEG at 1×, and `out` is where
/// `actual.jpg`, `expected.jpg` and `diff.jpg` land for a look. `image.js`'s
/// `scale()` and `compare()` come from [`three_js_dir`] by shelling out to
/// `node`, so no second implementation of the comparator exists on this side.
///
/// Native only: it shells out to `node` against a three.js checkout, and a
/// browser build has neither. Grading a browser frame is issue #128's fourth
/// item, and it runs the comparator *outside* the page.
#[cfg(not(target_arch = "wasm32"))]
pub fn compare(actual: &Path, expected: &Path, out: &Path) -> Comparison {
    assert!(
        expected.exists(),
        "reference screenshot missing: {}",
        expected.display()
    );
    std::fs::create_dir_all(out).expect("three-rs: cannot create the comparison directory");

    let script = out.join("compare.mjs");
    std::fs::write(&script, COMPARE_MJS).expect("three-rs: cannot write compare.mjs");

    let output = Command::new("node")
        .arg(&script)
        .arg(three_js_dir())
        .arg(actual)
        .arg(expected)
        .arg(out)
        .output()
        .expect("three-rs: failed to run node");

    assert!(
        output.status.success(),
        "comparator failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let json: serde_json::Value =
        serde_json::from_str(stdout.trim()).expect("three-rs: the comparator's JSON");
    let get = |key: &str| {
        json.get(key)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or_else(|| panic!("three-rs: the comparator's JSON has no numeric `{key}`"))
    };

    Comparison {
        width: get("width") as u32,
        height: get("height") as u32,
        num_different_pixels: get("numDifferentPixels") as u64,
        different_pixels: get("differentPixels"),
        max_different_pixels: get("maxDifferentPixels"),
        pass: json.get("pass").and_then(serde_json::Value::as_bool) == Some(true),
    }
}

/// The script [`compare`] runs; written next to the images it produces.
#[cfg(not(target_arch = "wasm32"))]
const COMPARE_MJS: &str = include_str!("testing/compare.mjs");

/// The local-frame grade of one page (`docs/grader.md`, "Locally graded on
/// Metal"): the port's frame and three's own frame, both captured on this
/// machine, each against three's reference, and the port's against three's.
/// The counts are `tools/metal-parity.mjs`' `rustVsReference`,
/// `jsVsReference` and `rustVsJs`, by three's `compare()` at threshold 0.1 on
/// the 400 × 250 frames.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalComparison {
    pub width: u32,
    pub height: u32,
    /// The port's frame against three's reference: the ordinary grade's count.
    pub rust_vs_reference: u64,
    /// Three's own frame against its reference.
    pub js_vs_reference: u64,
    /// The port's frame against three's own frame.
    pub rust_vs_js: u64,
    /// `rust_vs_js` at threshold 0: every pixel whose RGB differs at all.
    pub any_rgb_delta: u64,
}

impl LocalComparison {
    /// Three's pass rule on `count`: fewer than 0.1% of the frame's pixels,
    /// so at 400 × 250 99 pass and 100 fail.
    pub fn passes(&self, count: u64) -> bool {
        (count as f64) / f64::from(self.width * self.height) * 100.0 < 0.1
    }

    /// Whether the page is locally graded: three's own frame *fails* its
    /// reference here (else the page belongs in the ordinary grade, against
    /// the reference) and the port's frame passes against three's own frame,
    /// by the same rule.
    pub fn locally_graded(&self) -> bool {
        !self.passes(self.js_vs_reference) && self.passes(self.rust_vs_js)
    }
}

/// The canvas-only variant of the local grade (`docs/grader.md`, "Locally
/// graded on Metal, canvas only"), for a page whose on-screen DOM text is
/// what keeps the port's frame from three's: three's frame carries the
/// page's headings and captions, which no port of the canvas draws. `full`
/// is [`compare_local`] against three's own full frame, DOM included, as the
/// plain local grade takes it; `canvas` the same against three's frame of the
/// same page with every element but its WebGPU canvases hidden by
/// `visibility` (`tools/dump-webgpu.mjs --canvas-only`), so the layout, and
/// the canvas, are unchanged. Same comparator, same threshold 0.1, same
/// limit, 100 of 100000.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasComparison {
    /// The port against three's full frame: `rust_vs_js` is the plain local
    /// grade's count, `js_vs_reference` three's full frame against its
    /// reference.
    pub full: LocalComparison,
    /// The port against three's canvas alone: its `rust_vs_js` is
    /// `rustVsCanvas`, the count that decides the canvas-only rung.
    pub canvas: LocalComparison,
}

impl CanvasComparison {
    /// The port's frame against three's canvas alone.
    pub fn rust_vs_canvas(&self) -> u64 {
        self.canvas.rust_vs_js
    }

    /// Whether the page is graded on its canvas alone. Stricter than
    /// [`LocalComparison::locally_graded`], never looser: three's own full
    /// frame fails its reference here (else the ordinary grade), the plain
    /// local grade fails on the full frame (else the page is an ordinary
    /// `local_rung!`, and the canvas variant would only hide that it
    /// passes), and the port's frame passes against three's canvas by three's
    /// own rule.
    pub fn canvas_graded(&self) -> bool {
        !self.full.passes(self.full.js_vs_reference)
            && !self.full.passes(self.full.rust_vs_js)
            && self.canvas.passes(self.rust_vs_canvas())
    }
}

/// [`compare`] for the local frame: `actual` is the port's 800 × 500 PNG,
/// `three_frame` three's own 800 × 500 frame from this machine (the dumper's
/// `actual_full.png`), `expected` three's reference JPEG. `image.js`' own
/// `scale()` and `compare()` run under `node`, as in [`compare`]; `out` gets
/// the scaled frames and the port-against-three diff.
#[cfg(not(target_arch = "wasm32"))]
pub fn compare_local(
    actual: &Path,
    three_frame: &Path,
    expected: &Path,
    out: &Path,
) -> LocalComparison {
    for (what, path) in [
        ("three's frame", three_frame),
        ("reference screenshot", expected),
    ] {
        assert!(path.exists(), "{what} missing: {}", path.display());
    }
    std::fs::create_dir_all(out).expect("three-rs: cannot create the comparison directory");

    let script = out.join("compare_local.mjs");
    std::fs::write(&script, COMPARE_LOCAL_MJS).expect("three-rs: cannot write compare_local.mjs");

    let output = Command::new("node")
        .arg(&script)
        .arg(three_js_dir())
        .arg(actual)
        .arg(three_frame)
        .arg(expected)
        .arg(out)
        .output()
        .expect("three-rs: failed to run node");

    assert!(
        output.status.success(),
        "local comparator failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let json: serde_json::Value =
        serde_json::from_str(stdout.trim()).expect("three-rs: the local comparator's JSON");
    let get = |key: &str| {
        json.get(key)
            .and_then(serde_json::Value::as_u64)
            .unwrap_or_else(|| panic!("three-rs: the local comparator's JSON has no count `{key}`"))
    };

    LocalComparison {
        width: get("width") as u32,
        height: get("height") as u32,
        rust_vs_reference: get("rustVsReference"),
        js_vs_reference: get("jsVsReference"),
        rust_vs_js: get("rustVsJs"),
        any_rgb_delta: get("anyRgbDelta"),
    }
}

/// The script [`compare_local`] runs.
#[cfg(not(target_arch = "wasm32"))]
const COMPARE_LOCAL_MJS: &str = include_str!("testing/compare_local.mjs");

#[cfg(test)]
mod local_frame_tests {
    use super::{CanvasComparison, LocalComparison};

    fn local(js_vs_reference: u64, rust_vs_js: u64) -> LocalComparison {
        LocalComparison {
            width: 400,
            height: 250,
            rust_vs_reference: js_vs_reference,
            js_vs_reference,
            rust_vs_js,
            any_rgb_delta: rust_vs_js,
        }
    }

    /// Three's own rule, 99 of 100000 pass and 100 fail, on both counts.
    #[test]
    fn a_page_is_locally_graded_only_where_three_fails_and_the_port_matches_three() {
        assert!(local(1089, 0).locally_graded());
        assert!(local(100, 99).locally_graded());
        assert!(!local(1089, 100).locally_graded(), "100 of 100000 fails");
        assert!(
            !local(99, 0).locally_graded(),
            "three passes its reference: grade the page against the reference"
        );
    }

    fn canvas(js_vs_reference: u64, rust_vs_full: u64, rust_vs_canvas: u64) -> CanvasComparison {
        CanvasComparison {
            full: local(js_vs_reference, rust_vs_full),
            canvas: local(js_vs_reference, rust_vs_canvas),
        }
    }

    /// The canvas-only variant keeps the same threshold and limit, and adds
    /// a condition: the full-frame local grade must fail, so a page that
    /// passes it stays an ordinary local page (TRS32's
    /// `webgpu_loader_texture_ktx2`: three 651, the full frame 4040, all
    /// DOM, the canvas 0).
    #[test]
    fn a_page_is_canvas_graded_only_where_three_fails_the_frame_differs_and_the_canvas_matches() {
        let ktx2 = canvas(651, 4040, 0);
        assert!(ktx2.canvas_graded());
        assert_eq!(ktx2.rust_vs_canvas(), 0);
        assert!(canvas(100, 100, 99).canvas_graded(), "99 of 100000 pass");
        assert!(
            !canvas(651, 4040, 100).canvas_graded(),
            "100 of 100000 fails, on the canvas as on the frame"
        );
        assert!(
            !canvas(99, 4040, 0).canvas_graded(),
            "three passes its reference: grade the page against the reference"
        );
        assert!(
            !canvas(651, 99, 0).canvas_graded(),
            "the full frame passes three's: an ordinary local_rung!, not the canvas variant"
        );
    }
}
