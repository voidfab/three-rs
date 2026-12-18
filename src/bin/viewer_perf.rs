//! `--perf PATH` and `--pace HZ`: the native half of `tools/perf-parity.mjs`,
//! which sets a page's frame cost and energy in three-rs beside the same page
//! in three.js under Chrome on the same Mac (EP1).
//!
//! Every headless frame is timed twice from the start of the example's
//! `animate()`: once when `animate()` returns (the CPU half: the example's
//! update, the render's encoding and its submit) and once when the device
//! reports the GPU done (the whole frame). Their difference is the time spent
//! waiting on the GPU. The browser half measures the same two spans (the
//! `requestAnimationFrame` callback, and that callback's start to
//! `onSubmittedWorkDone()`), so the two columns are the same quantity.
//!
//! A third, `gpu_ms` (TRS41), is the GPU's own time: the page's renderer
//! tracks timestamps (`trackTimestamp`) and after each frame the viewer
//! resolves every render and compute pass that frame wrote
//! (`Renderer::resolve_timestamps_all`) and sums them. It is the time the
//! GPU spent inside the passes, not the wait: queueing, presentation and the
//! gaps between passes are outside it. The resolve runs after the frame's
//! spans are taken, so it never lengthens them. On a device without
//! `TIMESTAMP_QUERY` the column is `null` and `gpu_timestamps` says
//! `"unsupported"`: never a number made up from the other two.
//!
//! `--pace HZ` sleeps to the next tick of a HZ clock between frames, as a
//! display's vsync paces a page's `requestAnimationFrame`, so a paced run's
//! energy is compared at the same frame rate as the browser's. Unpaced, the
//! loop renders back to back, which measures cost, not energy.

use std::time::Duration;

/// Frames dropped from the front of the record before any statistic: the
/// first frames build every program and upload every texture.
pub(super) const WARMUP: usize = 10;

/// One frame's two spans.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sample {
    /// When the frame began, since the first frame began.
    pub start: Duration,
    /// `animate()` alone: update, encode, submit.
    pub cpu: Duration,
    /// `animate()` to the GPU idle.
    pub total: Duration,
    /// The GPU's time in the frame's render and compute passes, from
    /// timestamp queries; `None` when the device has none.
    pub gpu: Option<Duration>,
}

/// The value at `p` (0 to 1) of `values` by nearest rank, or 0 when empty
/// (`tools/perf-parity.mjs` computes the browser's with the same rule).
pub(super) fn percentile(values: &[f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let rank = ((sorted.len() - 1) as f64 * p.clamp(0.0, 1.0)).round() as usize;
    sorted[rank]
}

/// How long to sleep after a frame that began at `start` (since the run
/// began) so that the next one begins on the next tick of a `hz` clock; zero
/// when the frame overran its tick, which is a dropped frame as a display
/// would drop it.
pub(super) fn pace_sleep(hz: f64, start: Duration, now: Duration) -> Duration {
    if hz <= 0.0 || !hz.is_finite() {
        return Duration::ZERO;
    }
    let tick = 1.0 / hz;
    let next = ((start.as_secs_f64() / tick).floor() + 1.0) * tick;
    Duration::from_secs_f64((next - now.as_secs_f64()).max(0.0))
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

fn stats(values: &[f64]) -> String {
    format!(
        "{{\"median\":{:.4},\"p95\":{:.4},\"max\":{:.4}}}",
        percentile(values, 0.5),
        percentile(values, 0.95),
        percentile(values, 1.0)
    )
}

/// The run as one JSON object: the page, the adapter, the size, the pace,
/// and the median, p95 and max of each span over the frames after
/// [`WARMUP`], with the frames drawn per second of wall time. The samples
/// themselves follow, so a reader can recompute anything.
pub(super) fn report(
    page: &str,
    adapter: &str,
    size: (u32, u32),
    pace: Option<f64>,
    samples: &[Sample],
) -> String {
    let steady = samples.get(WARMUP..).unwrap_or(&[]);
    let cpu: Vec<f64> = steady.iter().map(|s| ms(s.cpu)).collect();
    let total: Vec<f64> = steady.iter().map(|s| ms(s.total)).collect();
    let gpu: Vec<f64> = steady
        .iter()
        .map(|s| ms(s.total.saturating_sub(s.cpu)))
        .collect();
    // `gpu_ms` only when every steady frame has one: a column with holes
    // would be a median of some frames presented as all of them.
    let timestamps: Option<Vec<f64>> = steady.iter().map(|s| s.gpu.map(ms)).collect();
    let timestamps = timestamps.filter(|values| !values.is_empty());
    let intervals: Vec<f64> = steady
        .windows(2)
        .map(|w| ms(w[1].start.saturating_sub(w[0].start)))
        .collect();
    let span = match (steady.first(), steady.last()) {
        (Some(a), Some(b)) if b.start > a.start => (b.start - a.start).as_secs_f64(),
        _ => 0.0,
    };
    let fps = if span > 0.0 {
        (steady.len() - 1) as f64 / span
    } else {
        0.0
    };
    let escape = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let list = |values: &[f64]| {
        values
            .iter()
            .map(|v| format!("{v:.4}"))
            .collect::<Vec<_>>()
            .join(",")
    };
    format!(
        "{{\"page\":\"{}\",\"adapter\":\"{}\",\"width\":{},\"height\":{},\"pace_hz\":{},\
         \"warmup\":{WARMUP},\"frames\":{},\"fps\":{fps:.2},\"cpu_ms\":{},\"frame_ms\":{},\
         \"gpu_wait_ms\":{},\"gpu_ms\":{},\"gpu_timestamps\":\"{}\",\"interval_ms\":{},\
         \"samples\":{{\"cpu_ms\":[{}],\"frame_ms\":[{}],\"gpu_ms\":{}}}}}\n",
        escape(page),
        escape(adapter),
        size.0,
        size.1,
        pace.map_or("null".to_string(), |hz| format!("{hz}")),
        steady.len(),
        stats(&cpu),
        stats(&total),
        stats(&gpu),
        timestamps
            .as_deref()
            .map_or("null".to_string(), stats),
        match (&timestamps, steady.iter().any(|s| s.gpu.is_some())) {
            (Some(_), _) => "supported",
            (None, true) => "incomplete",
            (None, false) => "unsupported",
        },
        stats(&intervals),
        list(&cpu),
        list(&total),
        timestamps
            .as_deref()
            .map_or("null".to_string(), |values| format!("[{}]", list(values))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(start_ms: u64, cpu_ms: u64, total_ms: u64) -> Sample {
        Sample {
            start: Duration::from_millis(start_ms),
            cpu: Duration::from_millis(cpu_ms),
            total: Duration::from_millis(total_ms),
            gpu: None,
        }
    }

    #[test]
    fn percentile_is_nearest_rank_like_the_browser_half() {
        let v = [5.0, 1.0, 4.0, 2.0, 3.0];
        assert_eq!(percentile(&v, 0.5), 3.0);
        assert_eq!(percentile(&v, 0.95), 5.0);
        assert_eq!(percentile(&v, 0.0), 1.0);
        assert_eq!(percentile(&[], 0.5), 0.0);
        let hundred: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(percentile(&hundred, 0.95), 95.0);
    }

    #[test]
    fn pacing_waits_for_the_next_tick_and_never_backwards() {
        let at = Duration::from_millis;
        // a 2 ms frame at t=0 under 50 Hz waits 18 ms for t=20 ms
        assert_eq!(pace_sleep(50.0, at(0), at(2)), at(18));
        // a frame that began mid-tick still aims at the next tick
        assert_eq!(pace_sleep(50.0, at(25), at(30)), at(10));
        // an overrun does not sleep
        assert_eq!(pace_sleep(50.0, at(0), at(45)), Duration::ZERO);
        assert_eq!(pace_sleep(0.0, at(0), at(1)), Duration::ZERO);
    }

    #[test]
    fn the_report_drops_the_warmup_and_separates_the_gpu_wait() {
        let mut samples: Vec<Sample> = (0..WARMUP as u64).map(|i| sample(i, 100, 200)).collect();
        for i in 0..5u64 {
            samples.push(sample(1000 + i * 20, 2, 5));
        }
        let json = report("webgpu_x", "Apple M2 Max", (800, 500), Some(50.0), &samples);
        assert!(json.contains("\"frames\":5"), "{json}");
        assert!(json.contains("\"cpu_ms\":{\"median\":2.0000"), "{json}");
        assert!(json.contains("\"frame_ms\":{\"median\":5.0000"), "{json}");
        assert!(
            json.contains("\"gpu_wait_ms\":{\"median\":3.0000"),
            "{json}"
        );
        assert!(
            json.contains("\"interval_ms\":{\"median\":20.0000"),
            "{json}"
        );
        assert!(json.contains("\"fps\":50.00"), "{json}");
        assert!(json.contains("\"pace_hz\":50"), "{json}");
        assert!(!json.contains("100.0000"), "warm-up frames leaked: {json}");
        assert!(json.contains("\"gpu_ms\":null"), "{json}");
        assert!(
            json.contains("\"gpu_timestamps\":\"unsupported\""),
            "{json}"
        );
    }

    /// The GPU's own time, from timestamp queries, is its own column: never
    /// the wait (frame less cpu), and absent rather than zero when any steady
    /// frame lacks one.
    #[test]
    fn the_report_carries_timestamps_only_when_every_frame_has_one() {
        let mut samples: Vec<Sample> = (0..WARMUP as u64).map(|i| sample(i, 100, 200)).collect();
        for i in 0..5u64 {
            let mut s = sample(1000 + i * 20, 2, 5);
            s.gpu = Some(Duration::from_micros(1500 + i * 100));
            samples.push(s);
        }
        let json = report("webgpu_x", "Apple M2 Max", (800, 500), None, &samples);
        assert!(json.contains("\"gpu_ms\":{\"median\":1.7000"), "{json}");
        assert!(json.contains("\"gpu_timestamps\":\"supported\""), "{json}");
        assert!(
            json.contains("\"gpu_ms\":[1.5000,1.6000,1.7000,1.8000,1.9000]"),
            "{json}"
        );
        assert!(
            json.contains("\"gpu_wait_ms\":{\"median\":3.0000"),
            "{json}"
        );

        samples.last_mut().unwrap().gpu = None;
        let json = report("webgpu_x", "Apple M2 Max", (800, 500), None, &samples);
        assert!(json.contains("\"gpu_ms\":null"), "{json}");
        assert!(
            json.contains("\"gpu_timestamps\":\"incomplete\""),
            "{json}"
        );
    }
}
