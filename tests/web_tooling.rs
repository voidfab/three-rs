//! The browser build's tooling, held to what it costs and where it runs:
//! `tools/web_gate.mjs` and `web/build.sh`.
//!
//! - A page `tools/web_gate.skip` lists is never loaded. The gate cannot pass
//!   it (the browser build has no video decoder, say), so loading it only
//!   waited out the gate's timeout: 300 s for each video page on every run
//!   until TRS59. Checked against a stand-in for puppeteer that records each
//!   page the gate opens and, like a page that never settles, holds every
//!   wait for its whole timeout. `--run-skipped` still loads them, for
//!   finding a listed page that has started to pass.
//! - `web/build.sh` reads the wasm-bindgen pin with the system `sed`, which
//!   on a Mac is BSD's: a GNU-only script there stopped the build before it
//!   began (`extra characters at the end of q command`), so a host without
//!   GNU sed first on its PATH could not build the shell at all.
//!
//! Neither needs a three.js checkout, a browser, a GPU or a wasm build. Each
//! is skipped, with a note, when node or the system sed is missing.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// A fresh scratch folder for one test, under cargo's own temp root.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("web_tooling")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The names `tools/web_gate.skip` lists, read the way the gate reads them.
fn skip_listed() -> Vec<String> {
    let text = fs::read_to_string(Path::new(ROOT).join("tools/web_gate.skip")).unwrap();
    text.lines()
        .map(|line| line.split('#').next().unwrap_or("").trim())
        .filter(|line| !line.is_empty())
        .map(|line| line.split_whitespace().next().unwrap().to_owned())
        .collect()
}

/// What the gate imports from three.js' node_modules, as stand-ins: a
/// puppeteer-core whose pages log each `goto` to `$WEB_GATE_FAKE_LOG` and
/// never settle (every `waitForFunction` waits its whole timeout, then
/// throws, as puppeteer does), and an empty pngjs.
const FAKE_PUPPETEER: &str = r#"
const fs = require( 'node:fs' );
const note = ( line ) => fs.appendFileSync( process.env.WEB_GATE_FAKE_LOG, line + '\n' );
module.exports = {
	launch: async () => ( {
		version: async () => 'FakeChrome/0',
		newPage: async () => ( {
			on() {},
			setRequestInterception: async () => {},
			goto: async ( url ) => note( `goto ${url}` ),
			waitForFunction: async ( _fn, options ) => {
				await new Promise( ( resolve ) => setTimeout( resolve, options.timeout ) );
				throw new Error( `Waiting failed: ${options.timeout}ms exceeded` );
			},
			evaluate: async () => ( { error: 'no adapter in the stand-in browser' } ),
			close: async () => {},
		} ),
		close: async () => {},
	} ),
};
"#;

/// Runs `node tools/web_gate.mjs <args>` against the stand-ins, with a 2 s
/// timeout. Returns the output, the pages it opened and summary.json; `None`
/// (skip) when there is no node.
fn run_gate(name: &str, args: &[&str]) -> Option<(Output, String, serde_json::Value)> {
    let dir = scratch(name);
    let three = dir.join("three");
    let puppeteer = three.join("node_modules/puppeteer-core/lib/puppeteer");
    let pngjs = three.join("node_modules/pngjs/lib");
    fs::create_dir_all(&puppeteer).unwrap();
    fs::create_dir_all(&pngjs).unwrap();
    fs::write(puppeteer.join("puppeteer-core.js"), FAKE_PUPPETEER).unwrap();
    fs::write(
        pngjs.join("png.js"),
        "module.exports = { PNG: class PNG {} };\n",
    )
    .unwrap();
    let dist = dir.join("dist");
    fs::create_dir_all(&dist).unwrap();
    fs::write(dist.join("three_rs_web_bg.wasm"), b"").unwrap();
    fs::write(dist.join("index.html"), "<!doctype html>\n").unwrap();
    let out = dir.join("out");
    let log = dir.join("opened.log");
    fs::write(&log, "").unwrap();

    let output = match Command::new("node")
        .arg(Path::new(ROOT).join("tools/web_gate.mjs"))
        .args(args)
        .args(["--timeout", "2", "--chrome", "/nonexistent/stand-in-chrome"])
        .arg("--dist")
        .arg(&dist)
        .arg("--out")
        .arg(&out)
        .env("THREE_JS_DIR", &three)
        .env("WEB_GATE_FAKE_LOG", &log)
        .output()
    {
        Ok(output) => output,
        Err(error) => {
            eprintln!("skipping: cannot run node ({error})");
            return None;
        }
    };
    let opened = fs::read_to_string(&log).unwrap();
    let summary = fs::read_to_string(out.join("summary.json"))
        .map(|text| serde_json::from_str(&text).unwrap())
        .unwrap_or(serde_json::Value::Null);
    Some((output, opened, summary))
}

fn describe(output: &Output) -> String {
    format!(
        "status {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn web_gate_never_loads_a_skip_listed_page() {
    let skipped = skip_listed();
    if skipped.is_empty() {
        eprintln!("skipping: tools/web_gate.skip lists no page");
        return;
    }
    let names: Vec<&str> = skipped.iter().map(String::as_str).collect();
    let Some((output, opened, summary)) = run_gate("never_loads", &names) else {
        return;
    };
    let report = describe(&output);
    assert!(
        output.status.success(),
        "a skip-listed page fails nothing:\n{report}"
    );
    for name in &names {
        assert!(
            !opened.contains(&format!("example={name}&")),
            "the gate opened {name}, which tools/web_gate.skip lists:\n{opened}\n{report}"
        );
    }
    let rows = summary["rows"]
        .as_array()
        .unwrap_or_else(|| panic!("no rows in summary.json:\n{report}"));
    assert_eq!(rows.len(), names.len(), "one row per page asked for");
    for row in rows {
        let name = row["name"].as_str().unwrap();
        assert!(names.contains(&name), "unexpected row {name}");
        assert!(
            row["skipped"].is_string(),
            "{name}: the row keeps its skip reason: {row}"
        );
        assert_eq!(
            row["pass"], false,
            "{name}: a page never loaded never passes"
        );
        let ms = row["ms"].as_f64().unwrap();
        assert!(
            ms < 1000.0,
            "{name} cost {ms} ms; a page the gate skips costs under 1 s"
        );
    }
}

#[test]
fn web_gate_run_skipped_still_loads_them() {
    let skipped = skip_listed();
    if skipped.is_empty() {
        eprintln!("skipping: tools/web_gate.skip lists no page");
        return;
    }
    let name = skipped[0].as_str();
    let Some((output, opened, summary)) = run_gate("run_skipped", &[name, "--run-skipped"]) else {
        return;
    };
    let report = describe(&output);
    assert!(
        output.status.success(),
        "a skip-listed page that fails still fails nothing:\n{report}"
    );
    assert!(
        opened.contains(&format!("example={name}&")),
        "--run-skipped loads {name}:\n{opened}\n{report}"
    );
    let row = &summary["rows"][0];
    assert_eq!(row["name"], name, "{report}");
    assert!(row["skipped"].is_string(), "{row}");
    assert!(
        row["error"].is_string(),
        "the stand-in page never settles: {row}"
    );
}

/// The `version` under `name = "wasm-bindgen"` in Cargo.lock.
fn wasm_bindgen_pin() -> String {
    let lock = fs::read_to_string(Path::new(ROOT).join("Cargo.lock")).unwrap();
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line == r#"name = "wasm-bindgen""# {
            let version = lines.next().unwrap();
            return version
                .strip_prefix(r#"version = ""#)
                .and_then(|rest| rest.strip_suffix('"'))
                .unwrap()
                .to_owned();
        }
    }
    panic!("Cargo.lock has no wasm-bindgen");
}

#[test]
fn build_sh_reads_the_wasm_bindgen_pin_with_the_system_sed() {
    let sed = Path::new("/usr/bin/sed");
    let bash = Path::new("/bin/bash");
    if !sed.exists() || !bash.exists() {
        eprintln!("skipping: no /usr/bin/sed or /bin/bash");
        return;
    }
    // A wasm-bindgen of the wrong version: build.sh reads the pin, compares
    // and stops there, before cargo. Only this folder, /usr/bin and /bin are
    // on the PATH, so its `sed` is the system's (BSD's on a Mac).
    let dir = scratch("system_sed");
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let fake = bin.join("wasm-bindgen");
    fs::write(&fake, "#!/bin/sh\necho 'wasm-bindgen 0.0.0-stand-in'\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let output = Command::new(bash)
        .arg(Path::new(ROOT).join("web/build.sh"))
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("HOME", &dir)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    let pin = wasm_bindgen_pin();
    assert_eq!(output.status.code(), Some(1), "{}", describe(&output));
    assert!(
        stderr.contains(&format!(
            "wasm-bindgen-cli is 0.0.0-stand-in but Cargo.lock pins wasm-bindgen {pin}."
        )),
        "build.sh under /usr/bin/sed should read the pin {pin} and refuse the stand-in:\n{}",
        describe(&output)
    );
}
