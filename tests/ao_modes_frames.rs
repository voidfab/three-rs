//! Exercise the AO page's render graphs on real frames. The node-level
//! contact and blur checks live in gtao_frames.rs and ssao_frames.rs.

#[path = "../examples/webgpu_postprocessing_ao.rs"]
#[allow(dead_code)]
mod example;

use example::{AoPass, AoType};

#[test]
fn ao_example_modes_render_frames() {
    three_rs::testing::pin_time(Some(0.0));
    // Resize after building the graph, as the viewer does.
    let (width, height) = (192, 120);
    for kind in [AoType::Gtao, AoType::Ssao] {
        for ao_only in [false, true] {
            let mut app = example::init_with_ao(kind, ao_only);
            example::resize(&mut app, f64::from(width), f64::from(height));
            // Exercise the cached second draw, including TRAA history for GTAO.
            example::animate(&mut app);
            example::animate(&mut app);
            let (w, h, rgba) = app.renderer.read_canvas_pixels().unwrap();
            assert_eq!((w, h), (width, height));
            assert_eq!(app.renderer.samples(), 0);
            assert!(!app.pre_pass.depth_texture().is_multisample());
            assert_eq!(app.traa_node.is_some(), kind == AoType::Gtao && !ao_only);
            if !ao_only {
                assert_eq!(
                    app.scene_pass.depth_texture().is_multisample(),
                    kind == AoType::Ssao
                );
            }
            if let AoPass::Ssao(node) = &app.ao_node {
                assert_eq!(node.texture().size(), (width, height));
            }

            // The room has coloured surfaces. The AO view writes one channel
            // to RGB and contains both open surfaces and dark contacts.
            let mut pixels = rgba.as_chunks::<4>().0.iter();
            let grey = pixels.clone().all(|p| p[0] == p[1] && p[1] == p[2]);
            assert_eq!(grey, ao_only, "{kind:?}, ao_only={ao_only}");
            if ao_only {
                assert!(
                    pixels.clone().any(|p| p[0] > 240),
                    "{kind:?}: no open surface"
                );
                assert!(pixels.any(|p| p[0] < 225), "{kind:?}: no contact shadow");
            }
        }
    }
}
