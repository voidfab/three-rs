//! The "Locally graded on Metal" column (`docs/grader.md`, "Locally graded on
//! Metal"): the pages whose `local_rung!` in `tests/e2e/main.rs` grades the
//! port's frame against three's own frame on the same Mac, because three's own
//! frame misses its reference there.
//!
//! The column is a second number, never the headline: these tests hold the
//! docs to the rungs, in both directions, and keep every local page out of the
//! README's graded table and its count. They read files only; the grading
//! itself is the e2e rung, run by `tools/metal-parity.mjs --local`.

use std::collections::BTreeSet;
use std::path::Path;

const HEADING: &str = "Locally graded on Metal";
const HEADER: &str = "| page | three vs its reference (Metal) | port vs three's frame (Metal) |";

fn read(path: &str) -> String {
    let full = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()))
}

/// The pages `local_rung!( page )` (or `local_rung!( page, … )`) grades, in
/// `tests/e2e/main.rs`.
fn local_rungs() -> BTreeSet<String> {
    read("tests/e2e/main.rs")
        .lines()
        .filter_map(|line| line.trim().strip_prefix("local_rung!("))
        .filter_map(|rest| rest.split([')', ',']).next())
        .map(|page| page.trim().to_string())
        .collect()
}

/// The first cell of every row of the table under `HEADER`, which must sit
/// after a heading that names the column.
fn column(doc: &str, path: &str) -> BTreeSet<String> {
    let heading = doc
        .lines()
        .position(|line| line.starts_with('#') && line.contains(HEADING))
        .unwrap_or_else(|| panic!("{path}: no heading naming \"{HEADING}\""));
    let lines: Vec<&str> = doc.lines().collect();
    let header = lines[heading..]
        .iter()
        .position(|line| line.trim() == HEADER)
        .unwrap_or_else(|| panic!("{path}: no `{HEADER}` table under \"{HEADING}\""))
        + heading;
    lines[header + 2..]
        .iter()
        .take_while(|line| line.starts_with('|'))
        .map(|row| {
            row.split('|')
                .nth(1)
                .expect("a table row has a first cell")
                .trim()
                .trim_matches('`')
                .to_string()
        })
        .collect()
}

#[test]
fn every_local_rung_is_in_the_column_and_back() {
    let rungs = local_rungs();
    assert!(
        !rungs.is_empty(),
        "tests/e2e/main.rs has no `local_rung!( page )`"
    );
    for path in ["README.md", "docs/parity.md"] {
        let rows = column(&read(path), path);
        assert_eq!(
            rows, rungs,
            "{path}'s \"{HEADING}\" table and the `local_rung!` pages differ"
        );
    }
}

#[test]
fn no_local_page_counts_as_graded() {
    let readme = read("README.md");
    let graded: BTreeSet<String> = readme
        .lines()
        .skip_while(|line| !line.starts_with("| Three example |"))
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .filter_map(|row| row.split('|').nth(1).map(|cell| cell.trim().to_string()))
        .collect();
    assert!(!graded.is_empty(), "README.md: no graded table");
    for page in local_rungs() {
        assert!(
            !graded.contains(&page),
            "{page} is locally graded and also in README.md's graded table"
        );
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("web/manifests")
            .join(format!("{page}.json"));
        assert!(
            !manifest.exists(),
            "{page} has a graded web manifest ({}); a local page is not graded",
            manifest.display()
        );
    }
}

#[test]
fn the_grader_doc_states_the_local_rule() {
    let grader = read("docs/grader.md");
    let section = grader
        .split("\n## ")
        .find(|section| section.starts_with(HEADING))
        .unwrap_or_else(|| panic!("docs/grader.md: no \"## {HEADING}\" section"));
    for needle in [
        "rustVsJs",
        "jsVsReference",
        "0.1",
        "100 of 100000",
        "never counted",
        "tools/metal-parity.mjs --local",
    ] {
        assert!(
            section.contains(needle),
            "docs/grader.md's \"{HEADING}\" section does not say `{needle}`"
        );
    }
}

/// A page whose canvas is transparent somewhere declares `PAGE_BACKGROUND`,
/// the page's own `body` colour that Chrome shows through it, and its rung
/// composites the frame over it before grading, as three's screenshot holds
/// it. Its `local_rung!` must do the same (`over_page_background`): TRS33's
/// first local run of `webgpu_textures_anisotropy` graded the bare canvas,
/// black where three's frame shows the page's `#f1f1f1`, and missed three's
/// frame by 45474 of 100000.
#[test]
fn every_local_page_with_a_page_background_composites_over_it() {
    let e2e = read("tests/e2e/main.rs");
    for page in local_rungs() {
        let example = read(&format!("examples/{page}.rs"));
        if !example.contains("pub const PAGE_BACKGROUND") {
            continue;
        }
        let rung = e2e
            .lines()
            .map(str::trim)
            .find(|line| {
                line.strip_prefix("local_rung!(")
                    .and_then(|rest| rest.split([')', ',']).next())
                    .is_some_and(|name| name.trim() == page)
            })
            .expect("the rung local_rungs() found");
        assert!(
            rung.contains("over_page_background"),
            "{page} declares PAGE_BACKGROUND, so its rung composites over it: \
             `local_rung!({page}, over_page_background)`, got `{rung}`"
        );
    }
}
