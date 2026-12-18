//! `trackTimestamp`: GPU time per render and compute pass, from timestamp
//! queries (three.js/src/renderers/common/TimestampQueryPool.js,
//! renderers/webgpu/utils/WebGPUTimestampQueryPool.js and
//! `WebGPUBackend.initTimestampQuery()` / `resolveTimestampsAsync()`).
//!
//! Three asks for a pair of queries for every render context and every
//! compute call: the pass's `timestampWrites` write the GPU clock at its
//! beginning and at its end. `renderer.resolveTimestampsAsync( type )` copies
//! the pool's queries out, groups the pairs by the frame they were written in
//! (the uid's `:f<frame>`) and returns the summed duration of the *last* frame
//! in milliseconds, which it also stores as `renderer.info[ type ].timestamp`.
//!
//! Here the same: [`Renderer::resolve_timestamps`] is that call, the frame is
//! the `NodeFrame`'s `frameId`, and the durations come back as
//! [`Duration`]s ([`Info::timestamp`](super::Info::timestamp)).
//!
//! **Unsupported is not zero.** WebGPU only has timestamp queries behind the
//! `timestamp-query` feature, and wgpu behind [`wgpu::Features::TIMESTAMP_QUERY`],
//! which an adapter may lack (Metal grants it on Apple GPUs that sample the
//! clock at stage boundaries). Three then turns `trackTimestamp` off and
//! `resolveTimestampsAsync()` warns and returns `undefined`; this port returns
//! `None` and never a made-up number, so a perf column can print
//! "unsupported".
//!
//! **Divergence**: three resolves asynchronously, always. Natively the copy
//! is mapped and waited for at once, so the value returned is the frames just
//! submitted. On wasm32 a map cannot be waited for: the call starts it and
//! returns the last value, and the next call reads what it mapped — three's
//! own `lastValue` behaviour while a resolve is pending.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// `THREE.TimestampQuery`: which pool a pass's pair of queries comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimestampQuery {
    /// `TimestampQuery.COMPUTE`: one pair per `renderer.compute()`.
    Compute,
    /// `TimestampQuery.RENDER`: one pair per render context, which here is
    /// one per scene pass (shadow maps, render targets, the canvas).
    Render,
}

impl TimestampQuery {
    fn label(self) -> &'static str {
        match self {
            Self::Compute => "compute",
            Self::Render => "render",
        }
    }
}

/// `new WebGPUTimestampQueryPool( device, type, 2048 )`.
const MAX_QUERIES: u32 = 2048;

/// One resolve: three's return value and the sum over every pair resolved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Resolved {
    /// `framesDuration[ frames[ frames.length - 1 ] ]`: the last frame's
    /// passes, summed.
    pub last_frame: Duration,
    /// Every pair since the previous resolve, whatever frame wrote it.
    pub all: Duration,
}

/// A resolve whose copy is mapped and not read yet: the frames and query
/// bases it covers, and the flag the map callback sets.
type Pending = (Vec<(u64, u32)>, Arc<AtomicBool>);

/// `WebGPUTimestampQueryPool`.
pub(crate) struct TimestampPool {
    query_set: wgpu::QuerySet,
    resolve_buffer: wgpu::Buffer,
    result_buffer: wgpu::Buffer,
    /// `currentQueryIndex`.
    current_query_index: u32,
    /// `queryOffsets`, in allocation order: the frame each pair was written
    /// in and its base offset.
    query_offsets: Vec<(u64, u32)>,
    /// `lastValue`, `None` until a resolve has read one.
    last_value: Option<Resolved>,
    /// A copy mapped but not read yet (wasm32): its pairs and the flag the
    /// map callback sets.
    pending: Option<Pending>,
    /// Nanoseconds per tick, `Queue::get_timestamp_period()`.
    period: f32,
}

impl TimestampPool {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue, kind: TimestampQuery) -> Self {
        let size = u64::from(MAX_QUERIES) * 8;
        Self {
            query_set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some(match kind {
                    TimestampQuery::Compute => "queryset_global_timestamp_compute",
                    TimestampQuery::Render => "queryset_global_timestamp_render",
                }),
                ty: wgpu::QueryType::Timestamp,
                count: MAX_QUERIES,
            }),
            resolve_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("buffer_timestamp_resolve"),
                size,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            result_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("buffer_timestamp_result"),
                size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
            current_query_index: 0,
            query_offsets: Vec::new(),
            last_value: None,
            pending: None,
            period: queue.get_timestamp_period(),
        }
    }

    /// `allocateQueriesForContext( uid )`: the base of a fresh pair, written
    /// in `frame`. `None` when the pool is full and a resolve is still
    /// pending, so nothing can be recycled yet.
    pub(crate) fn allocate(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: u64,
    ) -> Option<u32> {
        if self.current_query_index + 2 > MAX_QUERIES {
            // `this.resolveQueriesAsync(); this.currentQueryIndex = 0;`
            self.resolve(device, queue);
            if self.current_query_index + 2 > MAX_QUERIES {
                return None;
            }
        }
        let base = self.current_query_index;
        self.current_query_index += 2;
        self.query_offsets.push((frame, base));
        Some(base)
    }

    pub(crate) fn query_set(&self) -> &wgpu::QuerySet {
        &self.query_set
    }

    /// `resolveQueriesAsync()` / `_resolveQueries()`. A call that reads
    /// nothing new returns `lastValue` with [`Resolved::all`] zero: no pass
    /// ran since the last one.
    pub(crate) fn resolve(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Option<Resolved> {
        // A copy an earlier call mapped (wasm32), read first.
        let mut fresh = self.read_pending();

        if self.current_query_index == 0 || self.pending.is_some() {
            return self.value(fresh);
        }

        let offsets = std::mem::take(&mut self.query_offsets);
        let count = self.current_query_index;
        self.current_query_index = 0;

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("three-rs timestamp resolve"),
        });
        encoder.resolve_query_set(&self.query_set, 0..count, &self.resolve_buffer, 0);
        let bytes = u64::from(count) * 8;
        encoder.copy_buffer_to_buffer(&self.resolve_buffer, 0, &self.result_buffer, 0, bytes);
        queue.submit(Some(encoder.finish()));

        let done = Arc::new(AtomicBool::new(false));
        let flag = done.clone();
        self.result_buffer
            .slice(..bytes)
            // Set on failure too: a failed map then reads as an unmappable
            // range below and is dropped, rather than pending forever.
            .map_async(wgpu::MapMode::Read, move |_| {
                flag.store(true, Ordering::Release)
            });
        self.pending = Some((offsets, done));

        #[cfg(not(target_arch = "wasm32"))]
        let _ = device.poll(wgpu::PollType::wait_indefinitely());

        fresh |= self.read_pending();
        self.value(fresh)
    }

    fn value(&self, fresh: bool) -> Option<Resolved> {
        self.last_value.map(|resolved| Resolved {
            all: if fresh { resolved.all } else { Duration::ZERO },
            ..resolved
        })
    }

    /// The pending copy's durations, once its map has completed; whether it
    /// read one.
    fn read_pending(&mut self) -> bool {
        let Some((offsets, done)) = &self.pending else {
            return false;
        };
        if !done.load(Ordering::Acquire) {
            return false;
        }
        let bytes = offsets
            .iter()
            .map(|&(_, base)| u64::from(base) * 8 + 16)
            .max()
            .unwrap_or(0);
        let times: Vec<u64> = {
            let Ok(view) = self.result_buffer.slice(..bytes).get_mapped_range() else {
                self.pending = None;
                return false;
            };
            bytemuck::cast_slice(&view).to_vec()
        };
        self.result_buffer.unmap();

        let resolved = sum_frames(offsets, &times, self.period);
        self.pending = None;
        match resolved {
            Some(resolved) => {
                self.last_value = Some(resolved);
                true
            }
            None => false,
        }
    }
}

/// The durations of every pair in `offsets`, read from `times` (ticks of
/// `period` ns): the last frame's sum and the sum of all. A pair whose end is
/// before its beginning (a clock that wrapped or a write the pass never made)
/// counts zero, as an unsigned subtraction never could in three.
fn sum_frames(offsets: &[(u64, u32)], times: &[u64], period: f32) -> Option<Resolved> {
    let last = offsets.last()?.0;
    let mut resolved = Resolved::default();
    for &(frame, base) in offsets {
        let (Some(&start), Some(&end)) = (times.get(base as usize), times.get(base as usize + 1))
        else {
            continue;
        };
        let ns = end.saturating_sub(start) as f64 * f64::from(period);
        let duration = Duration::from_nanos(ns.round() as u64);
        resolved.all += duration;
        if frame == last {
            resolved.last_frame += duration;
        }
    }
    Some(resolved)
}

/// The renderer's two pools and whether it tracks at all.
#[derive(Default)]
pub(crate) struct Timestamps {
    /// `parameters.trackTimestamp`, before the feature check.
    pub requested: bool,
    /// The device has [`wgpu::Features::TIMESTAMP_QUERY`].
    pub supported: bool,
    compute: Option<TimestampPool>,
    render: Option<TimestampPool>,
    warned: bool,
}

impl Timestamps {
    /// No pools yet: they are made at the first pass that writes a timestamp.
    pub(crate) fn new(requested: bool, supported: bool) -> Self {
        Self {
            requested,
            supported,
            ..Self::default()
        }
    }

    /// `backend.trackTimestamp`: asked for and possible.
    pub(crate) fn tracking(&self) -> bool {
        self.requested && self.supported
    }

    fn pool(&mut self, kind: TimestampQuery) -> &mut Option<TimestampPool> {
        match kind {
            TimestampQuery::Compute => &mut self.compute,
            TimestampQuery::Render => &mut self.render,
        }
    }

    /// `initTimestampQuery( type, uid, descriptor )`: a pair for one pass, or
    /// `None` when not tracking.
    pub(crate) fn allocate(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        kind: TimestampQuery,
        frame: u64,
    ) -> Option<u32> {
        if !self.tracking() {
            return None;
        }
        self.pool(kind)
            .get_or_insert_with(|| TimestampPool::new(device, queue, kind))
            .allocate(device, queue, frame)
    }

    pub(crate) fn query_set(&self, kind: TimestampQuery) -> Option<&wgpu::QuerySet> {
        match kind {
            TimestampQuery::Compute => self.compute.as_ref(),
            TimestampQuery::Render => self.render.as_ref(),
        }
        .map(TimestampPool::query_set)
    }

    /// `backend.resolveTimestampsAsync( type )`.
    pub(crate) fn resolve(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        kind: TimestampQuery,
    ) -> Option<Resolved> {
        if !self.tracking() {
            if !self.warned {
                self.warned = true;
                eprintln!(
                    "THREE.WebGPURenderer: Timestamp tracking is disabled ({} queries {}).",
                    kind.label(),
                    if self.requested {
                        "unsupported by the device: no TIMESTAMP_QUERY"
                    } else {
                        "not requested: trackTimestamp is false"
                    }
                );
            }
            return None;
        }
        self.pool(kind).as_mut()?.resolve(device, queue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_frame_is_summed_and_every_pair_counted() {
        // Frame 7 wrote two pairs, frame 8 one; 1 tick = 1 ns.
        let offsets = [(7, 0), (7, 2), (8, 4)];
        let times = [100, 1_100, 2_000, 2_500, 3_000, 3_250];
        let resolved = sum_frames(&offsets, &times, 1.0).unwrap();
        assert_eq!(resolved.last_frame, Duration::from_nanos(250));
        assert_eq!(resolved.all, Duration::from_nanos(1_750));
    }

    #[test]
    fn the_period_scales_ticks_and_a_backwards_pair_is_zero() {
        let offsets = [(1, 0), (1, 2)];
        let times = [10, 20, 50, 40];
        let resolved = sum_frames(&offsets, &times, 41.666_668).unwrap();
        assert_eq!(resolved.last_frame, Duration::from_nanos(417));
        assert_eq!(resolved.all, Duration::from_nanos(417));
        assert_eq!(sum_frames(&[], &[], 1.0), None);
    }
}
