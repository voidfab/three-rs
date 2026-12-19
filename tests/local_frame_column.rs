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
/// The canvas-only variant's section in `docs/grader.md`, and the words that
/// open its rows' third cell in both tables.
const CANVAS_HEADING: &str = "Locally graded on Metal, canvas only";
const CANVAS_LABEL: &str = "**canvas only**";
/// `docs/grader.md`'s section on the held-timers variant (TRS44).
const HELD_HEADING: &str = "Locally graded on Metal, timers held";

fn read(path: &str) -> String {
    let full = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()))
}

/// The arguments of every `local_rung!` call in `tests/e2e/main.rs`, one
/// string each, as written up to the closing parenthesis: rustfmt breaks a
/// call too long for a line over several, so those lines are joined first
/// (TRS44).
fn rung_calls() -> Vec<String> {
    let e2e = read("tests/e2e/main.rs");
    let mut calls = Vec::new();
    let mut open: Option<String> = None;
    for line in e2e.lines().map(str::trim) {
        if let Some(call) = open.as_mut() {
            call.push_str(line);
            if line.starts_with(')') {
                calls.extend(open.take());
            }
        } else if let Some(rest) = line.strip_prefix("local_rung!(") {
            if rest.is_empty() {
                open = Some(String::new());
            } else {
                calls.push(rest.to_string());
            }
        }
    }
    calls
}

/// The pages `local_rung!( page )` (or `local_rung!( page, … )`) grades, in
/// `tests/e2e/main.rs`. A page whose three.js name has a hyphen, which a Rust
/// module name cannot, names it as a string first (`local_rung!(
/// "webgpu_…-…", module, … )`).
fn local_rungs() -> BTreeSet<String> {
    rung_calls()
        .iter()
        .filter_map(|rest| rest.split([')', ',']).next())
        .map(|page| page.trim().trim_matches('"').to_string())
        .collect()
}

/// The pages `local_rung!( page, canvas_only )` grades on three's canvas
/// alone (`docs/grader.md`, "Locally graded on Metal, canvas only").
fn canvas_only_rungs() -> BTreeSet<String> {
    rung_calls()
        .iter()
        .filter_map(|rest| rest.split(')').next())
        .filter(|args| {
            args.split(',')
                .skip(1)
                .any(|arg| arg.trim() == "canvas_only")
        })
        .filter_map(|args| args.split(',').next())
        .map(|page| page.trim().trim_matches('"').to_string())
        .collect()
}

/// The first cell of every row of the table under `HEADER`, which must sit
/// after a heading that names the column.
fn column(doc: &str, path: &str) -> BTreeSet<String> {
    rows(doc, path).into_iter().map(|(page, _)| page).collect()
}

/// Every row of the column's table: its page and its third cell (the port
/// against three's frame).
fn rows(doc: &str, path: &str) -> Vec<(String, String)> {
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
            let cells: Vec<&str> = row.split('|').collect();
            assert!(
                cells.len() >= 4,
                "{path}: a column row has three cells: {row}"
            );
            (
                cells[1].trim().trim_matches('`').to_string(),
                cells[3].trim().to_string(),
            )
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
    let calls = rung_calls();
    for page in local_rungs() {
        let example = read(&format!("examples/{page}.rs"));
        if !example.contains("pub const PAGE_BACKGROUND") {
            continue;
        }
        let rung = calls
            .iter()
            .find(|call| {
                call.split([')', ','])
                    .next()
                    .is_some_and(|name| name.trim().trim_matches('"') == page)
            })
            .expect("the rung local_rungs() found");
        assert!(
            rung.contains("over_page_background"),
            "{page} declares PAGE_BACKGROUND, so its rung composites over it: \
             `local_rung!({page}, over_page_background)`, got `{rung}`"
        );
    }
}

/// The canvas-only variant is labelled where it is listed: a canvas-only
/// rung's row in both tables opens its third cell with `**canvas only**`,
/// and no other row does, so no reader takes a canvas grade for a full-frame
/// one (TRS39, dk 2026-12-17).
#[test]
fn every_canvas_only_rung_is_labelled_in_both_tables() {
    let rungs = canvas_only_rungs();
    assert!(
        !rungs.is_empty(),
        "tests/e2e/main.rs has no `local_rung!( page, canvas_only )`"
    );
    for path in ["README.md", "docs/parity.md"] {
        let labelled: BTreeSet<String> = rows(&read(path), path)
            .into_iter()
            .filter(|(_, port)| port.starts_with(CANVAS_LABEL))
            .map(|(page, _)| page)
            .collect();
        assert_eq!(
            labelled, rungs,
            "{path}: the rows labelled `{CANVAS_LABEL}` and the canvas-only rungs differ"
        );
    }
}

#[test]
fn the_grader_doc_states_the_canvas_only_rule() {
    let grader = read("docs/grader.md");
    let section = grader
        .split("\n## ")
        .find(|section| section.starts_with(CANVAS_HEADING))
        .unwrap_or_else(|| panic!("docs/grader.md: no \"## {CANVAS_HEADING}\" section"));
    for needle in [
        "local_rung!( page, canvas_only )",
        "tools/dump-webgpu.mjs --canvas-only",
        "visibility",
        "rustVsCanvas",
        "jsVsReference",
        "0.1",
        "100 of 100000",
        "never counted",
        "never loosens",
        "tools/metal-parity.mjs --local",
    ] {
        assert!(
            section.contains(needle),
            "docs/grader.md's \"{CANVAS_HEADING}\" section does not say `{needle}`"
        );
    }
}

/// The pages `local_rung!( page, …, held_timers )` grades against three's
/// frame taken with the page's timers held (`docs/grader.md`, "Locally graded
/// on Metal, timers held").
fn held_timers_rungs() -> BTreeSet<String> {
    rung_calls()
        .iter()
        .filter_map(|rest| rest.split(')').next())
        .filter(|args| {
            args.split(',')
                .skip(1)
                .any(|arg| arg.trim() == "held_timers")
        })
        .filter_map(|args| args.split(',').next())
        .map(|page| page.trim().trim_matches('"').to_string())
        .collect()
}

/// A held-timers rung's row says so in both tables (its third cell names
/// `held_timers`), and the grader doc states the rule (TRS44).
#[test]
fn every_held_timers_rung_is_labelled_and_the_rule_stated() {
    let rungs = held_timers_rungs();
    assert!(
        !rungs.is_empty(),
        "tests/e2e/main.rs has no `local_rung!( page, held_timers )`"
    );
    for path in ["README.md", "docs/parity.md"] {
        let labelled: BTreeSet<String> = rows(&read(path), path)
            .into_iter()
            .filter(|(_, port)| port.contains("`held_timers`"))
            .map(|(page, _)| page)
            .collect();
        assert_eq!(
            labelled, rungs,
            "{path}: the rows naming `held_timers` and the held-timers rungs differ"
        );
    }
    let grader = read("docs/grader.md");
    let section = grader
        .split("\n## ")
        .find(|section| section.starts_with(HELD_HEADING))
        .unwrap_or_else(|| panic!("docs/grader.md: no \"## {HELD_HEADING}\" section"));
    for needle in [
        "local_rung!( page, held_timers )",
        "tools/dump-webgpu.mjs --hold-timers",
        "holdTimers",
        "Timing issues?",
        "0.1",
        "never counted",
        "never loosens",
        "tools/metal-parity.mjs --local",
    ] {
        assert!(
            section.contains(needle),
            "docs/grader.md's \"{HELD_HEADING}\" section does not say `{needle}`"
        );
    }
}

const VIDEO_HEADING: &str = "Locally graded on Metal, video frame held";

/// The pages `local_rung!( page, video_frame_held )` grades against three's
/// frame taken with the page's WebCodecs decoder held (`docs/grader.md`,
/// "Locally graded on Metal, video frame held"; TRS50).
fn video_frame_held_rungs() -> BTreeSet<String> {
    rung_calls()
        .iter()
        .filter_map(|rest| rest.split(')').next())
        .filter(|args| {
            args.split(',')
                .skip(1)
                .any(|arg| arg.trim() == "video_frame_held")
        })
        .filter_map(|args| args.split(',').next())
        .map(|page| page.trim().trim_matches('"').to_string())
        .collect()
}

/// A video-frame-held rung's row says so in both tables (its third cell
/// names `video_frame_held`), and the grader doc states the rule (TRS50).
#[test]
fn every_video_frame_held_rung_is_labelled_and_the_rule_stated() {
    let rungs = video_frame_held_rungs();
    assert!(
        !rungs.is_empty(),
        "tests/e2e/main.rs has no `local_rung!( page, video_frame_held )`"
    );
    for path in ["README.md", "docs/parity.md"] {
        let labelled: BTreeSet<String> = rows(&read(path), path)
            .into_iter()
            .filter(|(_, port)| port.contains("`video_frame_held`"))
            .map(|(page, _)| page)
            .collect();
        assert_eq!(
            labelled, rungs,
            "{path}: the rows naming `video_frame_held` and the video-frame-held rungs differ"
        );
    }
    let grader = read("docs/grader.md");
    let section = grader
        .split("\n## ")
        .find(|section| section.starts_with(VIDEO_HEADING))
        .unwrap_or_else(|| panic!("docs/grader.md: no \"## {VIDEO_HEADING}\" section"));
    for needle in [
        "local_rung!( page, video_frame_held )",
        "tools/dump-webgpu.mjs --video-frame-at",
        "videoFrameAt",
        "0.1",
        "never counted",
        "never loosens",
        "tools/metal-parity.mjs --local",
    ] {
        assert!(
            section.contains(needle),
            "docs/grader.md's \"{VIDEO_HEADING}\" section does not say `{needle}`"
        );
    }
}
