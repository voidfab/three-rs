//! The "WebGL pages graded on Metal" column (`docs/grader.md`, "WebGL pages
//! graded on Metal"; TRS46): the `webgl_*` pages three.js has no WebGPU
//! version of, which `webgl_rung!` in `tests/e2e/main.rs` grades against
//! three's reference on the M2 Max, where three's own WebGL frame passes it
//! (its calibration row in `rung0/METAL-WEBGL.md`).
//!
//! The column is its own, never the headline: these tests hold the docs to the
//! rungs in both directions, every rung to a passing calibration row, and
//! every WebGL page out of the README's graded table and the headline count.
//! They read files only; the grading itself is the e2e rung, run beside
//! three's WebGL frame by `tools/metal-parity.mjs --webgl`.

use std::collections::BTreeSet;
use std::path::Path;

const HEADING: &str = "WebGL pages graded on Metal";
const HEADER: &str =
    "| page | three's WebGL frame vs its reference (Metal) | port vs the reference (Metal) |";
const CALIBRATION: &str = "rung0/METAL-WEBGL.md";
const CALIBRATION_HEADER: &str =
    "| page | three's WebGL frame vs its reference | how three's frame was drawn |";

fn read(path: &str) -> String {
    let full = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()))
}

/// The pages `webgl_rung!( page )` grades, in `tests/e2e/main.rs`.
fn webgl_rungs() -> BTreeSet<String> {
    read("tests/e2e/main.rs")
        .lines()
        .filter_map(|line| line.trim().strip_prefix("webgl_rung!("))
        .filter_map(|rest| rest.split(')').next())
        .map(|page| page.trim().to_string())
        .collect()
}

/// The rows of the first table with `header` after the first heading that
/// names `heading`: each row's cells, trimmed, the first without its
/// backticks.
fn table(doc: &str, path: &str, heading: &str, header: &str) -> Vec<Vec<String>> {
    let lines: Vec<&str> = doc.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.starts_with('#') && line.contains(heading))
        .unwrap_or_else(|| panic!("{path}: no heading naming \"{heading}\""));
    let at = lines[start..]
        .iter()
        .position(|line| line.trim() == header)
        .unwrap_or_else(|| panic!("{path}: no `{header}` table under \"{heading}\""))
        + start;
    lines[at + 2..]
        .iter()
        .take_while(|line| line.starts_with('|'))
        .map(|row| {
            let cells: Vec<String> = row
                .split('|')
                .skip(1)
                .map(|cell| cell.trim().to_string())
                .collect();
            assert!(cells.len() >= 3, "{path}: a row has three cells: {row}");
            let mut cells = cells;
            cells[0] = cells[0].trim_matches('`').to_string();
            cells
        })
        .collect()
}

#[test]
fn every_webgl_rung_is_in_the_column_and_back() {
    let rungs = webgl_rungs();
    assert!(
        !rungs.is_empty(),
        "tests/e2e/main.rs has no `webgl_rung!( page )`"
    );
    for page in &rungs {
        assert!(
            page.starts_with("webgl_"),
            "{page}: a WebGL rung grades a webgl_* page"
        );
    }
    for path in ["README.md", "docs/parity.md"] {
        let rows: BTreeSet<String> = table(&read(path), path, HEADING, HEADER)
            .into_iter()
            .map(|cells| cells[0].clone())
            .collect();
        assert_eq!(
            rows, rungs,
            "{path}'s \"{HEADING}\" table and the `webgl_rung!` pages differ"
        );
    }
}

/// The `webgl_rung!` pages that are `#[ignore]`d: an `#[ignore = …]` line
/// before the rung's `fn`.
fn ignored_webgl_rungs() -> BTreeSet<String> {
    let e2e = read("tests/e2e/main.rs");
    let rungs = webgl_rungs();
    let mut ignored = BTreeSet::new();
    let mut pending = false;
    for line in e2e.lines() {
        let t = line.trim();
        if t.starts_with("#[ignore") {
            pending = true;
        } else if let (true, Some(rest)) = (pending, t.strip_prefix("fn ")) {
            let name = rest.split('(').next().unwrap().to_string();
            if rungs.contains(&name) {
                ignored.insert(name);
            }
            pending = false;
        } else if !t.starts_with("#[") && !t.starts_with("///") {
            pending = false;
        }
    }
    ignored
}

/// A rung that fails its reference is `#[ignore]`d with its count, and only
/// such a rung: each table row's port cell says `(pass)` exactly when its rung
/// runs.
#[test]
fn a_webgl_rung_is_ignored_exactly_when_its_row_fails() {
    let ignored = ignored_webgl_rungs();
    for path in ["README.md", "docs/parity.md"] {
        for row in table(&read(path), path, HEADING, HEADER) {
            let passes = row[2].contains("(pass");
            assert_eq!(
                passes,
                !ignored.contains(&row[0]),
                "{path}: {}'s port cell ({}) and its rung's #[ignore] disagree",
                row[0],
                row[2]
            );
        }
    }
}

/// A WebGL page is graded only where three's own WebGL frame passes its
/// reference: every rung has its row in the calibration, under three's limit
/// (fewer than 100 of 100000).
#[test]
fn every_webgl_rung_has_a_passing_calibration_row() {
    let rows = table(
        &read(CALIBRATION),
        CALIBRATION,
        "three's WebGL frames",
        CALIBRATION_HEADER,
    );
    for page in webgl_rungs() {
        let row = rows
            .iter()
            .find(|cells| cells[0] == page)
            .unwrap_or_else(|| panic!("{page}: no row in {CALIBRATION}"));
        let count: u64 = row[1]
            .split_whitespace()
            .next()
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("{page}: its calibration row has no count: {row:?}"));
        assert!(
            count < 100,
            "{page}: three's own WebGL frame misses its reference by {count} of 100000 on Metal"
        );
    }
}

#[test]
fn no_webgl_page_counts_in_the_headline() {
    let readme = read("README.md");
    let graded: BTreeSet<String> = readme
        .lines()
        .skip_while(|line| !line.starts_with("| Three example |"))
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .filter_map(|row| row.split('|').nth(1).map(|cell| cell.trim().to_string()))
        .collect();
    assert!(!graded.is_empty(), "README.md: no graded table");
    assert!(
        graded.iter().all(|page| !page.contains("webgl_")),
        "README.md's graded table counts a WebGL page"
    );
    assert!(
        readme.contains("gradeable three.js WebGPU pages graded"),
        "README.md's headline counts WebGPU pages only"
    );
    for page in webgl_rungs() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("web/manifests")
            .join(format!("{page}.json"));
        assert!(
            !manifest.exists(),
            "{page} has a graded web manifest ({}); a WebGL page is not in the headline",
            manifest.display()
        );
    }
}

#[test]
fn the_grader_doc_states_the_webgl_rule() {
    let grader = read("docs/grader.md");
    let section = grader
        .split("\n## ")
        .find(|section| section.starts_with(HEADING))
        .unwrap_or_else(|| panic!("docs/grader.md: no \"## {HEADING}\" section"));
    for needle in [
        "webgl_rung!",
        "tools/dump-webgpu.mjs --webgl",
        "tools/metal-parity.mjs --webgl",
        "--calibrate",
        CALIBRATION,
        "jsVsReference",
        "0.1",
        "100 of 100000",
        "never counted",
        "never loosens",
    ] {
        assert!(
            section.contains(needle),
            "docs/grader.md's \"{HEADING}\" section does not say `{needle}`"
        );
    }
}
