//! `webgpu_compute_reduce`'s WGSL against three's own (TRS45): every kernel
//! and display node of the page, built by the port's example, compared with
//! the modules three r187 hands the driver.
//!
//! The fixtures in `tests/fixtures/webgpu_compute_reduce/` are three's modules
//! verbatim, dumped by `tools/dump-webgpu.mjs` under node (three.js at
//! 5f610f5, Chrome on the M2 Max). The page builds a kernel only when its
//! algorithm first runs, so its own dump holds the left side's reset and
//! Reduce 0, the right side's Reduce 4 and the Reduce 3 pass that follows it,
//! and the two display modes on screen (`reset`, `reduce0`, `reduce4`,
//! `reduce3_b`, `input_log2`, `input_element_0`). The rest come from
//! `tools/dump-pages/compute_reduce_kernels.html`, which builds every kernel
//! and display node with the page's own lines and runs each once by name
//! (`// flow -> <name>` in three's text; the port's flow takes the same name).
//!
//! [`canonical`] is the only thing between the two texts:
//!
//! - the banner;
//! - three's `enable subgroups;` and `subgroup_size` parameter in a kernel
//!   that uses neither (three emits them in every kernel on a device with
//!   `subgroups`; the port only where a kernel needs them, `docs/nodes.md`
//!   §84.2);
//! - the page's buffer names: `setName( 'Current_Left' )` on a storage node
//!   names three's binding, and the port's storage buffers are
//!   `NodeBuffer_N` (`docs/nodes.md` §97.4);
//! - the usage-promoted temps (`docs/nodes.md` §8, as
//!   `tests/nodes_compute_rain_wgsl.rs` has them): three (r187dev) writes a
//!   temp read twice as a `let nodeConstN` where it is made; the port's
//!   builder still follows r186 and declares a `var nodeVarN` that is
//!   assigned there. On both sides a `let nodeConstN` becomes a `nodeVar`
//!   name of its own, and a declaration with no initialiser whose name is
//!   assigned on exactly one line is dropped, so a hoisted single assignment
//!   and a `let` read the same;
//! - the numbers of names that come from counters three has been running for
//!   the whole page (`nodeVarN`, `nodeUniformN`, `WorkgroupArray_N`, …),
//!   renumbered by first appearance.

use std::collections::HashMap;

use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::{ComputeFlow, NodeBuilder, NodeRef};

#[path = "../examples/webgpu_compute_reduce.rs"]
#[allow(dead_code)]
mod example;

use example::{StorageArrays, NUM_ROWS, ROW_SIZE, SIZE};

/// The page's buffer names, longest first so that `CurrentVectorized_Left`
/// is not read as `Current_` + something.
const NAMED_BUFFERS: [&str; 6] = [
    "CurrentVectorized_Right",
    "CurrentVectorized_Left",
    "WorkgroupSums_Right",
    "WorkgroupSums_Left",
    "Current_Right",
    "Current_Left",
];

fn canonical(wgsl: &str, strip_subgroups: bool) -> String {
    let mut out = wgsl.replace(
        "// Three.js r187dev - Node System",
        "// three-rs - Node System",
    );
    if strip_subgroups {
        out = out.replace("enable subgroups;\n", "");
        out = out.replace(
            ",\n\t@builtin( subgroup_size ) subgroupSize : u32 ) {",
            " ) {",
        );
    }
    for (i, name) in NAMED_BUFFERS.iter().enumerate() {
        out = out.replace(name, &format!("NodeBuffer_{}", 9000 + i));
    }
    out = promoted_temps(&out);
    // Longest prefix first: `nodeVarying` must not be renumbered as `nodeVar`.
    for prefix in [
        "NodeBuffer_",
        "WorkgroupArray_",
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

/// The usage-promoted temps (module comment): `let nodeConstN = …` is
/// `nodeVar<1000 + N> = …`, and `var x : T;` goes where `x` is assigned on
/// exactly one line.
fn promoted_temps(wgsl: &str) -> String {
    let lines: Vec<String> = wgsl
        .lines()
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
        .collect();
    let assigned_once = |name: &str| {
        let head = format!("{name} = ");
        lines
            .iter()
            .filter(|line| line.trim_start_matches('\t').starts_with(&head))
            .count()
            == 1
    };
    lines
        .iter()
        .filter(|line| {
            let decl = line.trim_start_matches('\t');
            let Some(rest) = decl.strip_prefix("var ") else {
                return true;
            };
            if !line.starts_with('\t') || !rest.ends_with(';') || rest.contains('=') {
                return true;
            }
            let name = rest.split(" : ").next().unwrap_or_default();
            !assigned_once(name)
        })
        .cloned()
        .collect::<Vec<_>>()
        .join("\n")
}

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/webgpu_compute_reduce/{name}.wgsl",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The port's text and three's, line by line, every difference reported.
fn diff_report(a: &str, b: &str) -> Option<String> {
    if a == b {
        return None;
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
    Some(report)
}

/// The kernel's WGSL against `fixtures/webgpu_compute_reduce/<name>.compute.wgsl`;
/// `named` when three's text carries `// flow -> <name>` (the probe page's).
#[track_caller]
fn assert_kernel(name: &str, flow: &ComputeFlow, named: bool, subgroups: bool) {
    let mut flow = flow.clone();
    if named {
        flow.name = Some(name.to_string());
    }
    let generated = NodeBuilder::new().build_compute(&flow).wgsl;
    let three = fixture(&format!("{name}.compute"));
    let (a, b) = (canonical(&generated, false), canonical(&three, !subgroups));
    if let Some(report) = diff_report(&a, &b) {
        panic!("{name}: generated WGSL differs from three.js\n{generated}\n{report}");
    }
}

/// The fragment shader of a `MeshBasicNodeMaterial` ( `color: 0x00ff00` )
/// whose `colorNode` is `node`.
fn fragment(node: NodeRef) -> String {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = three_rs::Color::from_hex(0x00ff00);
    material.color_node = Some(node);
    let flow = setup(&material, &SetupContext::default(), None);
    NodeBuilder::new().build(&flow).fragment_wgsl
}

/// `main`'s statements, from `// flow` to `return output;`.
fn body(wgsl: &str) -> &str {
    let start = wgsl.find("// flow").expect("no // flow");
    let end = wgsl[start..].find("return output;").expect("no return") + start;
    &wgsl[start..end]
}

#[track_caller]
fn assert_display(name: &str, node: NodeRef) {
    let generated = fragment(node);
    let three = fixture(name);
    let (a, b) = (
        canonical(body(&generated), false),
        canonical(body(&three), false),
    );
    if let Some(report) = diff_report(&a, &b) {
        panic!("{name}: generated fragment body differs from three.js\n{generated}\n{report}");
    }
}

fn arrays() -> StorageArrays {
    StorageArrays::new(example::Unified::new())
}

#[test]
fn reset_matches_three() {
    let a = arrays();
    assert_kernel("reset", &a.reset_buffer(), false, false);
}

#[test]
fn reset_sums_matches_three() {
    let a = arrays();
    assert_kernel("reset_sums", &a.reset_workgroup_sums(), true, false);
}

#[test]
fn reduce0_matches_three() {
    let a = arrays();
    assert_kernel("reduce0", &a.reduce0(256)[0], false, false);
}

#[test]
fn reduce1_matches_three() {
    let a = arrays();
    let m = 256;
    assert_kernel(
        "reduce1_a",
        &example::create_reduce1(m * m, SIZE, &a.input, m),
        true,
        false,
    );
    assert_kernel(
        "reduce1_b",
        &example::create_reduce1(m, m * m, &a.input, m),
        true,
        false,
    );
    assert_kernel(
        "reduce1_c",
        &example::create_reduce1(1, m, &a.input, 1),
        true,
        false,
    );
}

#[test]
fn reduce2_matches_three() {
    let a = arrays();
    let m = 256;
    assert_kernel(
        "reduce2_a",
        &example::create_reduce2(m, m * m, SIZE, &a.input),
        true,
        false,
    );
    assert_kernel(
        "reduce2_b",
        &example::create_reduce2(m, m, m, &a.input),
        true,
        false,
    );
}

#[test]
fn reduce3_matches_three() {
    let a = arrays();
    let m = 256;
    assert_kernel(
        "reduce3_a",
        &example::create_reduce3(
            m,
            4,
            &a.input,
            &a.workgroup_sums,
            ROW_SIZE,
            (m * NUM_ROWS) as usize,
        ),
        true,
        true,
    );
    // The page's own (right side, after Reduce 4): `Current_Right` read back
    // from the workgroup sums.
    assert_kernel(
        "reduce3_b",
        &example::create_reduce3(32, 4, &a.workgroup_sums, &a.input, ROW_SIZE, 32),
        false,
        true,
    );
}

#[test]
fn reduce4_matches_three() {
    let a = arrays();
    assert_kernel(
        "reduce4",
        &example::create_reduce4(SIZE, 4, 256, 256, &a.input_vectorized, &a.workgroup_sums),
        false,
        true,
    );
}

#[test]
fn incorrect_baseline_matches_three() {
    let a = arrays();
    assert_kernel(
        "incorrect",
        &example::create_incorrect_baseline(&a.input),
        true,
        false,
    );
}

/// The two display modes the page shows (left 'Input Log2', right 'Input
/// Element 0'), from the page's own dump, and the other two from the probe.
#[test]
fn display_nodes_match_three() {
    for (mode, name) in [
        (0, "input_grid"),
        (1, "input_log2"),
        (2, "input_element_0"),
        (3, "workgroup_sum_grid"),
    ] {
        let a = arrays();
        let nodes = a.display_nodes();
        assert_display(name, nodes[mode].clone());
    }
}
