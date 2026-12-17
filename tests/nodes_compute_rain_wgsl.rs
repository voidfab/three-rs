//! `webgpu_compute_particles_rain`'s two kernels against three's own dump of
//! the page.
//!
//! The graded frame shows where the drops are after one step and where the
//! first ripples sit, but not every line of the kernels: the `deltaTime`
//! ageing and the fresh `time`-seeded place of a drop that landed are both 0
//! on it. So the shader text is checked here, as `tests/nodes_compute_wgsl.rs`
//! checks `webgpu_compute_points`.
//!
//! The two fixtures in `tests/fixtures/webgpu_compute_particles_rain/` are
//! three's modules verbatim (three.js at 5f610f5 through `tools/dump-webgpu.mjs`
//! on Metal). [`canonical`] is the only thing between them and the port's
//! output, and each rule is a divergence in `docs/nodes.md` §8: the banner,
//! three's `enable subgroups;` / `subgroup_size` parameter, the numbers of
//! names that come from counters three has been running for the whole page,
//! and the usage-promoted temps. Three (r187dev) writes a temp read twice —
//! `hash()`'s `state` and `word`, each `hash()` itself, the collision height
//! plus the surface offset — as a `let nodeConstN` where it is assigned; the
//! port's builder still follows r186 and hoists a `var<private> nodeVarN`. So
//! the `var<private>` declarations are dropped on both sides, every
//! `nodeConstN` joins the `nodeVar` names, and all of them are numbered by
//! first use. That also covers the one ordering difference: three takes the
//! collision read's var before the `textureDimensions` var its clamp needs,
//! the port after, and neither name is used before its assignment. The blank
//! lines under `// vars` go with the declarations. And the render group's
//! struct lists `time` before `deltaTime` in three, though three numbered
//! `deltaTime` first; the port lists them in number order (§8's render-struct
//! member order), so its members are put in number order on both sides.
//!
//! The constants are the page's `Math.random()` draws after the Inspector's
//! five: `2952395u` and `11127864u` built as `uint`s (rounded), and
//! `8233502.267606809` built as a `float` beside `time` (unrounded).

use std::collections::HashMap;

use three_rs::nodes::NodeBuilder;
use three_rs::renderer::{RenderTarget, RenderTargetOptions};
use three_rs::testing::DeterministicRandom;
use three_rs::textures::{TextureFilter, TextureType};

#[path = "../examples/webgpu_compute_particles_rain.rs"]
#[allow(dead_code)]
mod example;

/// Renumber `prefix<digits>` by order of first appearance and drop three's
/// subgroup scaffolding. See the module comment.
fn canonical(wgsl: &str) -> String {
    let mut out = wgsl.replace(
        "// Three.js r187dev - Node System",
        "// three-rs - Node System",
    );
    out = out.replace("enable subgroups;\n", "");
    out = out.replace(
        ",\n\t@builtin( subgroup_size ) subgroupSize : u32 ) {",
        " ) {",
    );
    out = members_in_number_order(&out, "struct renderStruct {");
    // The usage-promoted temps (module comment): no `var<private>` lines, and
    // `let nodeConstN` becomes a `nodeVar` name of its own before numbering.
    out = out
        .lines()
        .filter(|line| !line.starts_with("var<private> nodeVar"))
        // An empty `// vars` block is one blank line longer than a full one.
        .scan(false, |after_vars, line| {
            let keep = !(*after_vars && line.is_empty());
            *after_vars = line == "// vars" || (*after_vars && line.is_empty());
            Some(keep.then_some(line))
        })
        .flatten()
        .map(|line| {
            let mut line = line.replacen("let nodeConst", "nodeConst", 1);
            while let Some(at) = line.find("nodeConst") {
                let digits: String = line[at + 9..]
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .collect();
                let n: usize = digits.parse().expect("nodeConst has a number");
                line.replace_range(at..at + 9 + digits.len(), &format!("nodeVar{}", 1000 + n));
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n");

    // Longest prefix first: `nodeVarying` must not be renumbered as `nodeVar`.
    for prefix in [
        "NodeBuffer_",
        "nodeUniform",
        "nodeVarying",
        "nodeVar",
        "nodeConst",
    ] {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut result = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(prefix) {
            result.push_str(&rest[..at]);
            let after = &rest[at + prefix.len()..];
            let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
            if digits.is_empty() {
                result.push_str(prefix);
                rest = after;
                continue;
            }
            let next = seen.len();
            let n = *seen.entry(digits.clone()).or_insert(next);
            result.push_str(&format!("{prefix}{n}"));
            rest = &after[digits.len()..];
        }
        result.push_str(rest);
        out = result;
    }
    out
}

/// The members of the struct opened by `header` (`\tnodeUniformN : T,`
/// lines up to `};`) sorted by `N`, the last without its comma.
fn members_in_number_order(wgsl: &str, header: &str) -> String {
    let lines: Vec<&str> = wgsl.lines().collect();
    let Some(start) = lines.iter().position(|l| *l == header) else {
        return wgsl.to_string();
    };
    let end = start
        + lines[start..]
            .iter()
            .position(|l| *l == "};")
            .expect("the struct closes");
    let number = |member: &str| -> usize {
        let digits: String = member
            .trim_start()
            .trim_start_matches("nodeUniform")
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().expect("a nodeUniform member")
    };
    let mut members: Vec<String> = lines[start + 1..end]
        .iter()
        .map(|l| l.trim_end_matches(',').to_string())
        .collect();
    members.sort_by_key(|m| number(m));
    let last = members.len() - 1;
    let mut out: Vec<String> = lines[..=start].iter().map(|l| l.to_string()).collect();
    for (i, member) in members.into_iter().enumerate() {
        out.push(if i == last {
            member
        } else {
            format!("{member},")
        });
    }
    out.extend(lines[end..].iter().map(|l| l.to_string()));
    let mut joined = out.join("\n");
    if wgsl.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

#[track_caller]
fn assert_same(generated: &str, three: &str, what: &str) {
    let (a, b) = (canonical(generated), canonical(three));
    if a == b {
        return;
    }
    let mut report = String::new();
    for (i, (left, right)) in a.lines().zip(b.lines()).enumerate() {
        if left != right {
            report.push_str(&format!(
                "line {}:\n  port : {left:?}\n  three: {right:?}\n",
                i + 1
            ));
        }
    }
    if a.lines().count() != b.lines().count() {
        report.push_str(&format!(
            "line counts differ: port {} three {}\n",
            a.lines().count(),
            b.lines().count()
        ));
    }
    panic!("{what}: generated WGSL differs from three.js\n{generated}\n{report}");
}

/// The page's kernels over its collision target, the draws where the page
/// has them.
fn particles() -> example::Particles {
    let mut options = RenderTargetOptions::default();
    options.texture_type = TextureType::HalfFloat;
    options.min_filter = TextureFilter::Nearest;
    options.mag_filter = TextureFilter::Nearest;
    let collision = RenderTarget::new_with_options(1024, 1024, options).unwrap();
    collision.texture().set_generate_mipmaps(false);

    let mut random = DeterministicRandom::new();
    random.skip(example::INSPECTOR_RANDOM_DRAWS);
    example::particles(&collision, &mut random)
}

/// `computeInit`: three `hash()`es, two of them over `instanceIndex` plus a
/// rounded `randUint()`, into four storage buffers.
#[test]
fn compute_init_matches_three() {
    let program = NodeBuilder::new().build_compute(&particles().init);
    assert_same(
        &program.wgsl,
        include_str!("fixtures/webgpu_compute_particles_rain/compute_init.compute.wgsl"),
        "computeInit",
    );
    // `ceil( 50000 / 64 )`.
    assert_eq!(program.dispatch, [782, 1, 1]);
}

/// `computeUpdate`: the step, the `deltaTime` ageing, the collision map read
/// twice with `textureLoad` (a compute stage has no implicit derivatives),
/// the swizzle store split into components, and the fresh place seeded by
/// `u32( time )` and `u32( time + 8233502.267606809 )`.
#[test]
fn compute_particles_matches_three() {
    let program = NodeBuilder::new().build_compute(&particles().update);
    assert_same(
        &program.wgsl,
        include_str!("fixtures/webgpu_compute_particles_rain/compute_particles.compute.wgsl"),
        "computeParticles",
    );
    assert_eq!(program.dispatch, [782, 1, 1]);
}
