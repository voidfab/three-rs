//! The WGSL gate for `examples/jsm/tsl/math/curlNoise.js` (TRS48), against
//! three.js' own dump at 5f610f5 of a page of the port's own,
//! `tools/dump-pages/curl_noise.html` (verbatim `tools/dump-webgpu.mjs`
//! output in `tests/fixtures/curl_noise/`): three quads coloured by
//! `snoise`, `snoiseVec3` and `curlNoise` of `positionWorld.mul( 4 )`
//! (`m01`, `m02`, `m03`).
//!
//! Each of the module's `Fn()`s has a layout object, so each is a WGSL `fn`
//! of its own, found here by its parameter list and return type; three
//! numbers it `fn<N>` from its global counter, the port from its builder's.
//! A function's body is compared line by line, in order, after
//! [`canonical`]: every declaration read as `decl x = value;` (three's `let
//! x =` and `var x : T =`, and the port's hoisted `var x : T;` folded into
//! the first assignment, where three declares it), then the locals
//! (`nodeVarN`, `nodeConstN`) and the `fnN`s renamed by first appearance. The
//! order matters here: TSL turns `i.assign( mod( i, 289. ) )` into the first
//! statement of `snoise`, ahead of every value built from `i`, so three's
//! `x0` is taken from the wrapped `i`, and the port must do the same.

use std::collections::HashMap;

use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::tsl::{curl_noise, float, snoise, snoise_vec3, uv, vec3_join, vec4_join};
use three_rs::nodes::{NodeBuilder, NodeRef};

const SNOISE: &str = include_str!("fixtures/curl_noise/m01_snoise.wgsl");
const SNOISE_VEC3: &str = include_str!("fixtures/curl_noise/m02_snoise_vec3.wgsl");
const CURL_NOISE: &str = include_str!("fixtures/curl_noise/m03_curl_noise.wgsl");

const PERMUTE_SIG: &str = "( x : vec4<f32> ) -> vec4<f32>";
const SNOISE_SIG: &str = "( v : vec3<f32> ) -> f32";
const SNOISE_VEC3_SIG: &str = "( x : vec3<f32> ) -> vec3<f32>";
const CURL_NOISE_SIG: &str = "( p : vec3<f32> ) -> vec3<f32>";

/// The fragment WGSL of a quad coloured by `color`.
fn fragment(color: NodeRef) -> String {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(color);
    let flow = setup(&material, &SetupContext::default(), None);
    NodeBuilder::new().build(&flow).fragment_wgsl
}

/// A coordinate that varies over the quad, as the page's `positionWorld.mul( 4 )` does.
fn coordinate() -> NodeRef {
    vec3_join(vec![uv(), float(0.0)]).mul(4.0)
}

/// The body of the one `fn` whose parameter list and return type are `signature`.
fn function<'a>(wgsl: &'a str, signature: &str) -> &'a str {
    let found: Vec<usize> = wgsl
        .match_indices(signature)
        .map(|(i, _)| i)
        .filter(|i| {
            wgsl[..*i]
                .trim_end()
                .rsplit('\n')
                .next()
                .is_some_and(|l| l.trim_start().starts_with("fn "))
        })
        .collect();
    assert_eq!(
        found.len(),
        1,
        "one fn {signature}, found {}:\n{wgsl}",
        found.len()
    );
    let body = &wgsl[found[0]..];
    let body = &body[body.find('{').expect("a body")..];
    let mut depth = 0i32;
    for (i, c) in body.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &body[..=i];
                }
            }
            _ => {}
        }
    }
    panic!("fn {signature}: not closed");
}

/// Is `name` one of the names the two builders choose for a local: `nodeVarN` or `nodeConstN`?
fn is_local(name: &str) -> bool {
    ["nodeVar", "nodeConst"].iter().any(|prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
    })
}

/// Every local renamed `L<k>` and every `fn<N>` `F<k>`, by order of first appearance.
fn rename(lines: &[String]) -> Vec<String> {
    let mut locals: HashMap<String, usize> = HashMap::new();
    let mut fns: HashMap<String, usize> = HashMap::new();
    lines
        .iter()
        .map(|line| {
            let mut out = String::with_capacity(line.len());
            let chars: Vec<char> = line.chars().collect();
            let mut i = 0;
            while i < chars.len() {
                if chars[i].is_ascii_alphabetic() || chars[i] == '_' {
                    let start = i;
                    while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                        i += 1;
                    }
                    let name: String = chars[start..i].iter().collect();
                    if is_local(&name) {
                        let next = locals.len();
                        out.push_str(&format!("L{}", *locals.entry(name).or_insert(next)));
                    } else if name.strip_prefix("fn").is_some_and(|rest| {
                        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
                    }) {
                        let next = fns.len();
                        out.push_str(&format!("F{}", *fns.entry(name).or_insert(next)));
                    } else {
                        out.push_str(&name);
                    }
                } else {
                    out.push(chars[i]);
                    i += 1;
                }
            }
            out
        })
        .collect()
}

/// The rules in the module comment, one statement per line: a declaration the port hoists (`var x : T;`, then
/// `x = value;` where three first needs it) is folded into one `decl x = value;`, as is three's `let x =` and
/// `var x : T =`; then the names are renamed by [`rename`].
fn canonical(body: &str) -> Vec<String> {
    let mut hoisted: HashMap<String, bool> = HashMap::new();
    let mut lines = Vec::new();
    for line in body.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if let Some(rest) = line.strip_prefix("var ") {
            if !rest.contains(" = ") {
                // `var x : T;`, a hoisted declaration: folded into its first assignment.
                let name = rest.split([' ', ':']).next().unwrap_or("").to_string();
                hoisted.insert(name, false);
                continue;
            }
            // `var x : T = value;` -> `decl x = value;`
            let colon = rest.find(" : ");
            let eq = rest.find(" = ").expect("an initialiser");
            let name_end = colon.filter(|c| *c < eq).unwrap_or(eq);
            lines.push(format!("decl {}{}", &rest[..name_end], &rest[eq..]));
            continue;
        }
        if let Some(rest) = line.strip_prefix("let ") {
            lines.push(format!("decl {rest}"));
            continue;
        }
        let target = line.split(" = ").next().unwrap_or("");
        if let Some(assigned) = hoisted.get_mut(target) {
            if !*assigned {
                *assigned = true;
                lines.push(format!("decl {line}"));
                continue;
            }
        }
        lines.push(line.to_string());
    }
    rename(&lines)
}

fn check(ours: &str, three: &str, signature: &str) {
    let (a, b) = (
        canonical(function(ours, signature)),
        canonical(function(three, signature)),
    );
    assert_eq!(
        a,
        b,
        "fn {signature}: the port's body (left) differs from three's\n\nport:\n{}\n\nthree:\n{}",
        function(ours, signature),
        function(three, signature)
    );
}

#[test]
fn permute_matches_three() {
    let ours = fragment(vec4_join(vec![snoise(coordinate()), float(1.0)]));
    check(&ours, SNOISE, PERMUTE_SIG);
}

#[test]
fn snoise_wraps_its_cell_first_as_three_does() {
    let ours = fragment(vec4_join(vec![snoise(coordinate()), float(1.0)]));
    check(&ours, SNOISE, SNOISE_SIG);
}

#[test]
fn snoise_vec3_matches_three() {
    let ours = fragment(vec4_join(vec![snoise_vec3(coordinate()), float(1.0)]));
    check(&ours, SNOISE_VEC3, SNOISE_VEC3_SIG);
    check(&ours, SNOISE_VEC3, SNOISE_SIG);
}

#[test]
fn curl_noise_matches_three() {
    let ours = fragment(vec4_join(vec![
        curl_noise(coordinate()).mul(0.25).add(0.5),
        float(1.0),
    ]));
    check(&ours, CURL_NOISE, CURL_NOISE_SIG);
    check(&ours, CURL_NOISE, SNOISE_VEC3_SIG);
}

/// The canonical form itself: names renamed by first appearance, three's `let` and `var x : T =` and the port's
/// hoisted `var x : T;` read alike, and a later assignment kept as one.
#[test]
fn canonical_renames_and_reads_declarations_alike() {
    let three = "{\n\tlet nodeConst0 = fn9( v );\n\tvar nodeVar0 : vec3<f32> = nodeConst0;\n\tnodeVar0 = ( nodeVar0 * 2.0 );\n}";
    let port = "{\n\tvar nodeVar0 : vec3<f32>;\n\tvar nodeVar1 : vec3<f32>;\n\tnodeVar0 = fn1( v );\n\tnodeVar1 = nodeVar0;\n\tnodeVar1 = ( nodeVar1 * 2.0 );\n}";
    assert_eq!(canonical(three), canonical(port));
    assert_ne!(
        canonical(three),
        canonical("{\n\tlet nodeConst0 = fn9( v );\n\tvar nodeVar0 : vec3<f32> = nodeConst0;\n}")
    );
}
