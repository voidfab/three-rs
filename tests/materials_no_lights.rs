//! A lit material (`lights = true`) with no light, no environment and no
//! material lighting, against three's own dump and frame of
//! `tools/dump-pages/lit_materials_unlit.html` (TRS54).
//!
//! `NodeMaterial.setupLighting()` builds the lighting chain only `if (
//! lightsNode && ( materialLightings.length > 0 || lightsNode.getScope()
//! .hasLights ) )`. With neither, the outgoing light is
//! `setupOutgoingLight()`'s, which is `( this.lights === true ) ? vec3( 0 ) :
//! diffuseColor.rgb`: a lit material with nothing to light it is black, plus
//! its emissive. Only `MeshBasicNodeMaterial` overrides it to the diffuse
//! colour. The page draws five quads, left to right: a white Lambert, a grey
//! (0x808080) Phong with a 0x202020 emissive, a white Toon and two white
//! Standards (roughness 1, metalness 0), the second transparent. Three's frame
//! (the dump's `actual_full.png`, 800 x 500, sampled at each quad's centre)
//! is black, 32 (the emissive alone), black, black, black.
//!
//! The fixtures under `tests/fixtures/materials_no_lights/` are
//! `tools/dump-webgpu.mjs` output from the grader's three.js checkout
//! (5f610f51), copied verbatim: m01 is the Lambert's fragment (the Toon's
//! program is the same code, so three reuses its pipeline and dumps no module
//! of its own), m03 the Phong's, m05 and m06 the two Standards'. The WGSL is
//! compared as `tests/nodes_custom.rs` compares it: the fragment `main()`'s
//! statements, with `nodeVarN` / `nodeConstN` / `nodeUniformN` renamed in order
//! of first appearance and a leading `let ` dropped.
//!
//! One frame `#[test]`: each `Renderer::new` builds its own device, and cargo
//! runs test functions inside a binary concurrently.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::Color;
use three_rs::nodes::NodeBuilder;
use three_rs::{Mesh, OrthographicCamera, RenderPipeline, Renderer, RendererParameters, Scene};

fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/materials_no_lights")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The page's five materials, left to right, with the fixture each one's
/// fragment is compared against.
fn materials() -> Vec<(&'static str, MeshBasicNodeMaterial, &'static str)> {
    let white = Color::from_hex(0xffffff);
    let mut phong = MeshBasicNodeMaterial::phong(Color::from_hex(0x808080));
    phong.emissive = Color::from_hex(0x202020);
    let standard = MeshBasicNodeMaterial::standard(white, 1.0, 0.0);
    let mut transparent = standard.clone();
    transparent.transparent = true;
    vec![
        (
            "lambert",
            MeshBasicNodeMaterial::lambert(white),
            "lit_materials_unlit_m01_fragment.wgsl",
        ),
        ("phong", phong, "lit_materials_unlit_m03_fragment.wgsl"),
        (
            "toon",
            MeshBasicNodeMaterial::toon(white, None),
            "lit_materials_unlit_m01_fragment.wgsl",
        ),
        (
            "standard",
            standard,
            "lit_materials_unlit_m05_fragment.wgsl",
        ),
        (
            "transparent standard",
            transparent,
            "lit_materials_unlit_m06_fragment.wgsl",
        ),
    ]
}

/// The fragment entry point's statements, from `// code` to `return
/// output;`, one trimmed line each, blank lines dropped.
fn body(wgsl: &str) -> Vec<String> {
    let main = &wgsl[wgsl.find("@fragment").expect("a fragment entry point")..];
    let code = &main[main.find("// code").expect("a code section")..];
    let code = &code[..code.find("return output;").expect("a return")];
    code.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// Rename `nodeVarN`, `nodeConstN` and `nodeUniformN` to `vK` / `uK` in
/// order of first appearance, and drop a leading `let ` (as
/// `tests/nodes_custom.rs` does).
fn canonical(lines: &[String]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut uniforms: Vec<String> = Vec::new();
    lines
        .iter()
        .map(|line| {
            let line = line.strip_prefix("let ").unwrap_or(line);
            let mut out = String::new();
            let mut rest = line;
            loop {
                let next = ["nodeVar", "nodeConst", "nodeUniform"]
                    .iter()
                    .filter_map(|p| rest.find(p).map(|at| (at, *p)))
                    .min();
                let Some((at, prefix)) = next else {
                    out.push_str(rest);
                    break;
                };
                out.push_str(&rest[..at]);
                let after = &rest[at + prefix.len()..];
                let digits = after.chars().take_while(char::is_ascii_digit).count();
                let name = &rest[at..at + prefix.len() + digits];
                let table = if prefix == "nodeUniform" {
                    &mut uniforms
                } else {
                    &mut names
                };
                let index = match table.iter().position(|n| n == name) {
                    Some(i) => i,
                    None => {
                        table.push(name.to_string());
                        table.len() - 1
                    }
                };
                let tag = if prefix == "nodeUniform" { 'u' } else { 'v' };
                out.push_str(&format!("{tag}{index}"));
                rest = &after[digits..];
            }
            out
        })
        .collect()
}

#[test]
fn lit_materials_with_no_light_build_three_s_fragment() {
    let mut wrong = Vec::new();
    for (name, material, file) in materials() {
        let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));
        let expected = fixture(file);
        let port = canonical(&body(&program.fragment_wgsl));
        let three = canonical(&body(&expected));
        if port != three {
            wrong.push(format!(
                "--- {name}: port ---\n{}\n--- {name}: three ({file}) ---\n{}",
                port.join("\n"),
                three.join("\n")
            ));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

const W: u32 = 160;
const H: u32 = 32;

#[test]
fn lit_materials_with_no_light_draw_three_s_frame() {
    let scene = Scene::new();
    for (i, (_, material, _)) in materials().into_iter().enumerate() {
        let quad = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);
        quad.borrow_mut().position.x = i as f64 - 2.0;
        scene.add(&quad);
    }
    let mut camera = OrthographicCamera::new(-2.5, 2.5, 0.5, -0.5, 0.1, 10.0);
    camera.object.position.z = 5.0;
    camera.update_matrix_world();

    let mut renderer = Renderer::new(RendererParameters::default()).expect("a wgpu adapter");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);
    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let mut pipeline = RenderPipeline::new();
    // The pass is kept alive for the render: its texture node does not own it.
    let scene_pass = three_rs::pass(scene, camera);
    pipeline.output_node = Some(scene_pass.texture_node("output"));
    pipeline.render(&mut renderer);
    let (_, _, pixels) = renderer.read_canvas_pixels().expect("canvas readback");

    // Three's frame at each quad's centre.
    let three: [[u8; 3]; 5] = [[0; 3], [32; 3], [0; 3], [0; 3], [0; 3]];
    let port: Vec<[u8; 3]> = (0..5u32)
        .map(|i| {
            let at = ((H / 2 * W + 16 + 32 * i) * 4) as usize;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        })
        .collect();
    let off = port
        .iter()
        .zip(&three)
        .flat_map(|(a, b)| {
            a.iter()
                .zip(b)
                .map(|(x, y)| (i32::from(*x) - i32::from(*y)).abs())
        })
        .max()
        .unwrap();
    assert!(
        off <= 1,
        "port {port:?}, three {three:?}: lambert, phong (emissive), toon, standard, transparent standard"
    );
}
