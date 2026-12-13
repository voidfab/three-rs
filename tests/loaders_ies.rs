//! Grades [`three_rs::loaders::IesLoader`] against three.js'
//! `examples/jsm/loaders/IESLoader.js` itself.
//!
//! `tools/ies_reference.mjs` runs three's loader under node over every IES
//! profile the three.js checkout ships (`examples/ies/`, the four
//! `webgpu_lights_ies_spotlight` loads) and over small synthetic profiles that
//! reach the branches those do not (one horizontal angle, a quadrant and a
//! half mirrored round the cycle, an asymmetric range short of 360, a range
//! not starting at 0, `TILT=INCLUDE`, commas and blank runs, arrays broken
//! over lines, factors other than 1), and writes, for each of the loader's
//! three types, the texture's size and its data's length, sum and samples to
//! `tests/fixtures/ies_loader.json`. This file parses the same inputs through
//! the port and asserts every number matches exactly: the half floats and
//! bytes are integers, and the floats are the same `f32`s summed in the same
//! order.
//!
//! The synthetic profiles' text is in the fixture, so that half runs
//! everywhere; the checkout's profiles are three's assets, not the
//! repository's, so that half runs where a checkout is named
//! (`THREE_JS_DIR`). Where there is also node, the script is run again into a
//! scratch file and the port is held to that too.

use std::path::{Path, PathBuf};
use std::process::Command;

use three_rs::loaders::{IesData, IesLoader, IesType};
use three_rs::textures::{MinFilter, TextureFilter, Wrapping};

const SCRIPT: &str = "tools/ies_reference.mjs";
const FIXTURE: &str = "tests/fixtures/ies_loader.json";

fn parse(text: &str, origin: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{origin} is not JSON: {e}"))
}

fn skip(reason: &str) -> Option<serde_json::Value> {
    if std::env::var_os("CI").is_some() {
        panic!("the three.js re-run cannot run: {reason}");
    }
    eprintln!("not re-running three.js: {reason}");
    None
}

fn ies_dir() -> PathBuf {
    three_rs::testing::three_js_dir().join("examples/ies")
}

fn live_reference() -> Option<serde_json::Value> {
    let three = three_rs::testing::three_js_dir();
    if !three.join("examples/jsm/loaders/IESLoader.js").exists() {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ies_loader.json");
    let output = match Command::new("node")
        .arg(root.join(SCRIPT))
        .arg(&three)
        .arg(&out)
        .output()
    {
        Ok(output) => output,
        Err(error) => return skip(&format!("cannot run node ({error})")),
    };
    assert!(
        output.status.success(),
        "the reference script failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = std::fs::read_to_string(&out).expect("the reference script's output");
    Some(parse(&text, "the reference script's output"))
}

fn types() -> [(&'static str, IesType); 3] {
    [
        ("HalfFloat", IesType::HalfFloat),
        ("Float", IesType::Float),
        ("UnsignedByte", IesType::UnsignedByte),
    ]
}

/// The port's data as JS numbers: the half floats' bits and the bytes as
/// integers, the floats widened from `f32` exactly as a `Float32Array` reads.
fn numbers(data: &IesData) -> Vec<f64> {
    match data {
        IesData::HalfFloat(d) => d.iter().map(|&v| f64::from(v)).collect(),
        IesData::Float(d) => d.iter().map(|&v| f64::from(v)).collect(),
        IesData::UnsignedByte(d) => d.iter().map(|&v| f64::from(v)).collect(),
    }
}

fn check(label: &str, text: &str, want: &serde_json::Value, head: usize, stride: usize) {
    for (name, ty) in types() {
        let want = &want[name];
        let mut loader = IesLoader::new();
        loader.texture_type = ty;
        let data = loader
            .parse_data(text)
            .unwrap_or_else(|e| panic!("{label} {name}: {e}"));
        let got = numbers(&data);
        assert_eq!(
            got.len() as u64,
            want["length"].as_u64().unwrap(),
            "{label} {name}: length"
        );

        let texture = loader.parse(text).unwrap();
        let (width, height) = texture.size();
        assert_eq!(
            u64::from(width),
            want["width"].as_u64().unwrap(),
            "{label} {name}: width"
        );
        assert_eq!(
            u64::from(height),
            want["height"].as_u64().unwrap(),
            "{label} {name}: height"
        );
        assert_eq!(want["minFilter"], "Linear");
        assert_eq!(
            texture.borrow().min_filter,
            MinFilter::Linear,
            "{label} {name}: minFilter"
        );
        assert_eq!(
            texture.borrow().mag_filter,
            TextureFilter::Linear,
            "{label} {name}: magFilter"
        );
        assert_eq!(want["wrapT"], "Repeat");
        assert_eq!(
            texture.wrapping().1,
            Wrapping::Repeat,
            "{label} {name}: wrapT"
        );

        for pair in want["samples"].as_array().unwrap() {
            let i = pair[0].as_u64().unwrap() as usize;
            let w = pair[1].as_f64().unwrap();
            assert_eq!(got[i], w, "{label} {name}: data[{i}]");
        }
        let sum: f64 = got.iter().sum();
        assert_eq!(sum, want["sum"].as_f64().unwrap(), "{label} {name}: sum");
        let count = want["samples"].as_array().unwrap().len();
        let expected = head.min(got.len()) + got.len().saturating_sub(head).div_ceil(stride);
        assert_eq!(
            count, expected,
            "{label} {name}: the fixture's sample count"
        );
    }
}

fn replay(reference: &serde_json::Value, origin: &str) -> usize {
    assert_eq!(reference["three"], "187dev", "{origin}");
    let head = reference["head"].as_u64().unwrap() as usize;
    let stride = reference["stride"].as_u64().unwrap() as usize;
    let mut checked = 0;
    for (name, entry) in reference["synthetic"].as_object().unwrap() {
        check(
            &format!("{origin} synthetic {name}"),
            entry["text"].as_str().unwrap(),
            &entry["textures"],
            head,
            stride,
        );
        checked += 1;
    }
    let dir = ies_dir();
    for (name, want) in reference["files"].as_object().unwrap() {
        let path = dir.join(name);
        let Ok(text) = std::fs::read_to_string(&path) else {
            eprintln!("{origin} {name}: no {} (set THREE_JS_DIR)", path.display());
            continue;
        };
        check(&format!("{origin} {name}"), &text, want, head, stride);
        checked += 1;
    }
    checked
}

#[test]
fn the_port_parses_every_profile_as_three_does() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join(FIXTURE)).expect("the committed fixture");
    let fixture = parse(&text, FIXTURE);
    assert_eq!(fixture["synthetic"].as_object().unwrap().len(), 10);
    assert_eq!(fixture["files"].as_object().unwrap().len(), 4);
    assert!(replay(&fixture, "fixture") >= 10);

    if let Some(live) = live_reference() {
        assert_eq!(
            live, fixture,
            "the committed fixture is not what three.js parses now"
        );
        assert_eq!(replay(&live, "three.js"), 14);
    }
}

/// `loader.load( url )` reads through `setPath()`, as the page's
/// `new IESLoader().setPath( './ies/' ).loadAsync( name )` does.
#[test]
fn load_reads_through_the_path() {
    let dir = ies_dir();
    let name = "007cfb11e343e2f42e3b476be4ab684e.ies";
    if !dir.join(name).is_file() {
        eprintln!("skipped: no {}", dir.join(name).display());
        return;
    }
    let texture = IesLoader::new()
        .set_path(&dir)
        .load(name)
        .expect("the profile");
    assert_eq!(texture.size(), (180, 1));
    assert!(IesLoader::new()
        .set_path(&dir)
        .load("not-a-profile.ies")
        .is_err());
}
