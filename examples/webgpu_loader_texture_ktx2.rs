//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_loader_texture_ktx2.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so the canvas is 800 x 500 at a device pixel ratio of
//! 1, `window.scrollY` is 0 and `performance.now()` is pinned to 0.
//!
//! # What this page is
//!
//! Sixteen of the eighteen `textures/ktx2/` samples, in three sections:
//! uncompressed (`rgba8`, `rgba16`, `rgba32`, `rgb9e5`, `r11g11b10`, loaded
//! as `DataTexture`s), compressed (ASTC 4x4, ETC1, ETC2, BC1, BC3, BC4, BC5,
//! BC7, handed to the GPU as stored) and universal (Basis ETC1S and UASTC,
//! transcoded to whatever `KTX2Loader.detectSupport( renderer )` found the
//! device samples). Each texture is a `MeshBasicMaterial` map on a unit plane
//! whose UVs `flipY()` turned over, in a scene of its own with its own
//! `PerspectiveCamera( 50, 1, 1, 10 )` at `z = 2`.
//!
//! One page-sized renderer draws every scene into a 200 x 200 `<div>` of the
//! page's DOM: `animate()` clears the canvas white with the scissor test off,
//! then for each scene whose `<div>` lies wholly inside the canvas sets the
//! viewport and the scissor to that `<div>`'s `getBoundingClientRect()` and
//! renders it, the scene's empty background clearing it to `0xe0e0e0`.
//!
//! # The DOM
//!
//! The headings, the descriptions, the file and colour-space labels and the
//! cards' box shadows are DOM, drawn by Chrome over the canvas; three's
//! `clean-page.js` hides only `#info`, so they are in three's screenshot. Not
//! one of them is drawn here: the port's frame is the canvas alone. That is
//! why this page is not graded: three misses its own reference on Metal (651
//! of 100000), and the port's canvas against three's full frame differs by
//! the DOM's text (see `docs/parity.md`).
//!
//! The `<div>` rectangles are the one thing of the DOM the canvas depends on.
//! [`layout`] computes them from the page's CSS (`main.css` and the page's
//! own `<style>`) the way Chrome lays the page out, and the e2e test
//! `webgpu_loader_texture_ktx2_layout_is_chromes` checks the result against
//! the rectangles three's page itself measured in Chrome on the grading Mac.
//!
//! `KTX2Loader.loadAsync()` is asynchronous on the page, but the harness only
//! fires its RAF once the network is idle, so every texture is in its scene
//! for the graded frame; here the files are read and transcoded
//! synchronously.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::{
    plane_geometry, BufferGeometry, Color, Ktx2Loader, Mesh, MeshBasicNodeMaterial,
    PerspectiveCamera, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The page's `sections`: each section's title and its textures' paths, in
/// `textures/ktx2/`.
pub const SECTIONS: [(&str, &[&str]); 3] = [
    (
        "Uncompressed",
        &[
            "2d_rgba8.ktx2",
            "2d_rgba8_linear.ktx2",
            "2d_rgba16_linear.ktx2",
            "2d_rgba32_linear.ktx2",
            "2d_rgb9e5_linear.ktx2",
            "2d_r11g11b10_linear.ktx2",
        ],
    ),
    (
        "Compressed",
        &[
            "2d_astc4x4.ktx2",
            "2d_etc1.ktx2",
            "2d_etc2.ktx2",
            "2d_bc1.ktx2",
            "2d_bc3.ktx2",
            "2d_bc4.ktx2",
            "2d_bc5.ktx2",
            "2d_bc7.ktx2",
        ],
    ),
    ("Universal", &["2d_etc1s.ktx2", "2d_uastc.ktx2"]),
];

/// One `<div>`'s `getBoundingClientRect()` at `scrollY = 0`, in CSS pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

/// One list item's scene: the page's `scene` with its `userData.element`
/// (the `<div>`'s rectangle) and `userData.camera`.
pub struct Item {
    pub path: &'static str,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub rect: Rect,
}

pub struct App {
    pub renderer: Renderer,
    /// `scenes`: the items whose texture loaded, in the page's order.
    pub scenes: Vec<Item>,
    /// `canvas.clientWidth` / `clientHeight`.
    pub inner_width: f64,
    pub inner_height: f64,
    /// `window.scrollY`: 0 for the graded frame; the film scrolls it.
    pub scroll_y: f64,
    /// The film's scroll direction, +1 down or -1 up.
    pub scroll_direction: f64,
}

/// The page's CSS, in CSS pixels. `main.css` sets `body { font-size: 13px;
/// line-height: 24px }`; every `em` below is of 13 px but the `<h2>`'s.
mod css {
    /// `#content { padding: 3em 0 0 0 }`.
    pub const CONTENT_PADDING_TOP: f64 = 3.0 * 13.0;
    /// `section { padding: 1em }`.
    pub const SECTION_PADDING: f64 = 13.0;
    /// The `<h2>`'s user-agent `font-size: 1.5em`.
    pub const H2_FONT: f64 = 1.5 * 13.0;
    /// The `<h2>`'s user-agent `margin-block: 0.83em`.
    pub const H2_MARGIN_EM: f64 = 0.83;
    /// `line-height: 24px`, inherited as a length by the `<h2>` and the
    /// `<p>`, so a line box is 24 px whatever the font.
    pub const LINE_HEIGHT: f64 = 24.0;
    /// The `<p>`'s user-agent `margin-block: 1em`.
    pub const P_MARGIN: f64 = 13.0;
    /// `section .description { max-width: 50em }`.
    pub const DESCRIPTION_MAX_WIDTH: f64 = 50.0 * 13.0;
    /// One column of the 13 px monospace font the descriptions are set in
    /// (`main.css`'s `font-family: Monospace`): 0.602 em.
    pub const MONOSPACE_ADVANCE: f64 = 0.602 * 13.0;
    /// `.list-item { margin: 1em; padding: 1em }`.
    pub const ITEM_MARGIN: f64 = 13.0;
    pub const ITEM_PADDING: f64 = 13.0;
    /// `.list-item > div:nth-child(1) { width: 200px; height: 200px }`.
    pub const SCENE_SIZE: f64 = 200.0;
    /// `.list-item > div:nth-child(2) { margin-top: 0.5em }`.
    pub const LABEL_MARGIN_TOP: f64 = 6.5;
    /// The label's two lines: `'file: ' + path` and, once the texture has
    /// loaded, `'\ncolorSpace: ' + texture.colorSpace`.
    pub const LABEL_LINES: f64 = 2.0;
}

/// The page's descriptions, for their line count.
const DESCRIPTIONS: [&str; 3] = [
    "Uncompressed formats (rgba8, rgba16, rgba32) load as THREE.DataTexture objects. Lossless, easy to read/write, uncompressed on GPU, optionally compressed over the network.",
    "Compressed formats (ASTC, BCn, ...) load as THREE.CompressedTexture objects, reducing memory cost. Requires native support on the device GPU: no single compressed format is supported on every device.",
    "Basis Universal textures are specialized intermediate formats supporting fast runtime transcoding into other GPU texture compression formats. After transcoding, universal textures can be used on any device at reduced memory cost.",
];

/// Chrome lays a page out in `LayoutUnit`s of 1/64 px, truncating: the
/// `<h2>`'s `0.83em` of 19.5 px is 16.171875, not 16.185.
fn layout_unit(px: f64) -> f64 {
    (px * 64.0).floor() / 64.0
}

/// The lines `text` takes at `columns` monospace columns, broken at spaces.
/// (The page's `text-wrap: pretty` moves where a line breaks, not how many
/// lines a paragraph this short takes.)
fn wrapped_lines(text: &str, columns: usize) -> usize {
    let mut lines = 1;
    let mut used = 0;
    for word in text.split(' ') {
        let len = word.chars().count();
        if used == 0 {
            used = len;
        } else if used + 1 + len <= columns {
            used += 1 + len;
        } else {
            lines += 1;
            used = len;
        }
    }
    lines
}

/// Every scene `<div>`'s rectangle at `scrollY = 0`, for a viewport
/// `width` CSS pixels wide, in the page's order: each section's padding, its
/// `<h2>` (whose bottom margin collapses with the description's top one),
/// its description, then its list items as `inline-block`s, as many to a
/// line as fit, each line as tall as an item (the scene, the label's margin
/// and its two lines, the padding and the margins).
pub fn layout(width: f64) -> Vec<Rect> {
    use css::*;

    let h2_margin = layout_unit(H2_MARGIN_EM * H2_FONT);
    let item_outer = SCENE_SIZE + 2.0 * (ITEM_PADDING + ITEM_MARGIN);
    let item_height = item_outer + LABEL_MARGIN_TOP + LABEL_LINES * LINE_HEIGHT;
    let line_width = width - 2.0 * SECTION_PADDING;
    let per_line = ((line_width / item_outer).floor() as usize).max(1);
    let measure = DESCRIPTION_MAX_WIDTH.min(line_width);
    let columns = ((measure / MONOSPACE_ADVANCE).floor() as usize).max(1);

    let mut rects = Vec::new();
    let mut y = CONTENT_PADDING_TOP;
    for ((_, paths), description) in SECTIONS.iter().zip(DESCRIPTIONS) {
        y += SECTION_PADDING + h2_margin + LINE_HEIGHT;
        y += h2_margin.max(P_MARGIN);
        y += wrapped_lines(description, columns) as f64 * LINE_HEIGHT + P_MARGIN;
        for (index, _) in paths.iter().enumerate() {
            let column = (index % per_line) as f64;
            let line = (index / per_line) as f64;
            rects.push(Rect {
                left: SECTION_PADDING + column * item_outer + ITEM_MARGIN + ITEM_PADDING,
                top: y + line * item_height + ITEM_MARGIN + ITEM_PADDING,
                width: SCENE_SIZE,
                height: SCENE_SIZE,
            });
        }
        y += paths.len().div_ceil(per_line) as f64 * item_height + SECTION_PADDING;
    }
    rects
}

/// The page's height at `width`, for the film's scroll: the last section's
/// bottom.
pub fn page_height(width: f64) -> f64 {
    let rects = layout(width);
    let last = rects.last().expect("the page has items");
    last.top
        + last.height
        + css::LABEL_MARGIN_TOP
        + css::LABEL_LINES * css::LINE_HEIGHT
        + css::ITEM_PADDING
        + css::ITEM_MARGIN
        + css::SECTION_PADDING
}

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// `flipY( geometry )`: rewrite UVs for `flipY = false` textures.
fn flip_y(mut geometry: BufferGeometry) -> BufferGeometry {
    {
        let uv = geometry
            .get_attribute_mut("uv")
            .expect("a PlaneGeometry has uvs");
        for i in 0..uv.count() {
            let y = uv.get_y(i);
            uv.set_y(i, 1.0 - y);
        }
    }
    geometry
}

pub fn init() -> App {
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_clear_color(Color::from_hex(0xffffff), 1.0);
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // `new KTX2Loader().setPath( 'textures/ktx2/' ).detectSupport( renderer )`.
    let loader = Ktx2Loader::new().detect_support(&renderer);
    let features = renderer.features();

    let geometry = Rc::new(flip_y(plane_geometry(1.0, 1.0, 1, 1)));

    let rects = layout(INNER_WIDTH);
    let mut scenes = Vec::new();

    let paths = SECTIONS.iter().flat_map(|(_, paths)| paths.iter());
    for (path, rect) in paths.zip(rects) {
        let scene = Scene::new();

        let camera = PerspectiveCamera::new(50.0, 1.0, 1.0, 10.0);
        camera.node.borrow_mut().position.z = 2.0;

        // `await loader.loadAsync( path )`, in the page's `try`: a texture
        // that fails to load is logged and its scene left out of `scenes`.
        // A compressed format the device cannot sample fails at the upload
        // upstream; here it fails before, with the same outcome.
        let loaded = loader
            .load(examples_dir().join("textures/ktx2").join(path))
            .and_then(|texture| texture.into_texture())
            .and_then(|texture| {
                let missing = texture.format().required_features() - features;
                if missing.is_empty() {
                    Ok(texture)
                } else {
                    Err(three_rs::Error::UnsupportedFormat {
                        what: "texture format on this device",
                        value: format!("{:?} needs {missing:?}", texture.format()),
                    })
                }
            });
        let texture = match loaded {
            Ok(texture) => texture,
            Err(error) => {
                eprintln!("Failed to load {path}: {error}");
                continue;
            }
        };

        let mut material = MeshBasicNodeMaterial::new();
        material.map = Some(texture);
        let mesh = Mesh::new(geometry.clone(), material);

        scene.add(&mesh);
        scenes.push(Item {
            path,
            scene,
            camera,
            rect,
        });
    }

    App {
        renderer,
        scenes,
        inner_width: INNER_WIDTH,
        inner_height: INNER_HEIGHT,
        scroll_y: 0.0,
        scroll_direction: 1.0,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    // `updateSize()` is the resize below; `canvas.style.transform` keeps the
    // canvas over the viewport whatever the scroll.

    app.renderer.set_clear_color(Color::from_hex(0xffffff), 1.0);
    app.renderer.set_scissor_test(false);
    // The browser hands the page a fresh, transparent canvas texture every
    // frame, over the page's white `<body>`, and three's clear lands its
    // output blit in the viewport the last card set. The port's canvas lasts
    // from frame to frame, so its clear covers all of it, or a scrolled frame
    // would keep a trail of the cards' last places. The first frame, the
    // graded one, already has the whole canvas as its viewport.
    app.renderer
        .set_viewport(0.0, 0.0, app.inner_width, app.inner_height);
    app.renderer.clear(true, true);

    app.renderer.set_clear_color(Color::from_hex(0xe0e0e0), 1.0);
    app.renderer.set_scissor_test(true);

    for item in &mut app.scenes {
        // `element.getBoundingClientRect()`, relative to the viewport.
        let rect = item.rect;
        let top = rect.top - app.scroll_y;
        let bottom = top + rect.height;
        let left = rect.left;
        let right = left + rect.width;

        // Off screen, wholly or in part: skipped.
        if top < 0.0 || bottom > app.inner_height || left < 0.0 || right > app.inner_width {
            continue;
        }

        app.renderer
            .set_viewport(left, top, rect.width, rect.height);
        app.renderer.set_scissor(left, top, rect.width, rect.height);

        app.renderer.render(&item.scene, &mut item.camera);
    }
}

/// `updateSize()`: the canvas follows its client size. The page's layout is
/// the DOM's, so a new width lays the list items out again.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.inner_width = width;
    app.inner_height = height;
    let rects = layout(width);
    let paths: Vec<&str> = SECTIONS
        .iter()
        .flat_map(|(_, paths)| paths.iter().copied())
        .collect();
    for item in &mut app.scenes {
        let index = paths
            .iter()
            .position(|path| *path == item.path)
            .expect("every scene is one of the page's paths");
        item.rect = rects[index];
    }
    app.renderer.set_size(width, height);
}

/// The film's step, never the graded frame: the page moves only when the
/// user scrolls it, so the film scrolls `window.scrollY` down the page at
/// [`FILM_SCROLL_SPEED`] and back up, the scenes entering as their `<div>`s
/// come wholly into view, as they do on the page.
pub fn film(app: &mut App, delta: f64) -> bool {
    let max = (page_height(app.inner_width) - app.inner_height).max(0.0);
    app.scroll_y += app.scroll_direction * FILM_SCROLL_SPEED * delta;
    if app.scroll_y >= max {
        app.scroll_y = max;
        app.scroll_direction = -1.0;
    } else if app.scroll_y <= 0.0 {
        app.scroll_y = 0.0;
        app.scroll_direction = 1.0;
    }
    true
}

/// The film's scroll speed, CSS pixels a second: the whole page in about six
/// seconds.
pub const FILM_SCROLL_SPEED: f64 = 320.0;

/// The example's controls, for a host that has a pointer. `None` here:
/// the page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once, for a host delivering pointer events.
/// `None` here: the page creates no controls.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so that the frame this writes is the frame the rung
    // grades no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_loader_texture_ktx2.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
