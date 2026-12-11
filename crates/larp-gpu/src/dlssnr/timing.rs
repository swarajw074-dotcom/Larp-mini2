//! Non-blocking GPU timestamp + pixel-delta ring for measuring real DLSS 5
//! (`DLSS-NR`) execution time and mean-absolute pixel difference without
//! stalling the CPU.

use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Graphics::Direct3D12::*;

use crate::host::transition;

const SLOTS: usize = 4;
/// 4 timestamps per slot: [total_start, eval_start, eval_end, total_end].
const QUERIES_PER_SLOT: u32 = 4;
const TOTAL_QUERIES: u32 = SLOTS as u32 * QUERIES_PER_SLOT;
const DELTA_BYTES: u64 = 8; // [sum_abs_diff_q12, sample_count]

/// Smoothed GPU time in ms and mean pixel delta in % (`NaN` before first sample).
static EVAL_MS: AtomicU32 = AtomicU32::new(u32::MAX);
static TOTAL_MS: AtomicU32 = AtomicU32::new(u32::MAX);
static DELTA_PCT: AtomicU32 = AtomicU32::new(u32::MAX);

pub(crate) fn eval_ms() -> Option<f32> {
    let v = f32::from_bits(EVAL_MS.load(Ordering::Relaxed));
    v.is_finite().then_some(v)
}

pub(crate) fn total_ms() -> Option<f32> {
    let v = f32::from_bits(TOTAL_MS.load(Ordering::Relaxed));
    v.is_finite().then_some(v)
}

pub(crate) fn delta_pct() -> Option<f32> {
    let v = f32::from_bits(DELTA_PCT.load(Ordering::Relaxed));
    v.is_finite().then_some(v)
}

pub(crate) fn clear() {
    EVAL_MS.store(u32::MAX, Ordering::Relaxed);
    TOTAL_MS.store(u32::MAX, Ordering::Relaxed);
    DELTA_PCT.store(u32::MAX, Ordering::Relaxed);
}

pub(crate) struct GpuTimer {
    heap: ID3D12QueryHeap,
    readback: ID3D12Resource,
    delta_uav: ID3D12Resource,
    delta_readback: ID3D12Resource,
    freq: f64,
    next: usize,
    ready: [bool; SLOTS],
    ema_eval: Option<f32>,
    ema_total: Option<f32>,
    ema_delta: Option<f32>,
}

// SAFETY: D3D12 query heap & buffers accessed exclusively under `dlssnr` session mutex.
unsafe impl Send for GpuTimer {}

fn make_buffer(
    device: &ID3D12Device,
    heap_type: D3D12_HEAP_TYPE,
    width: u64,
    flags: D3D12_RESOURCE_FLAGS,
    state: D3D12_RESOURCE_STATES,
) -> Option<ID3D12Resource> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: width,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: flags,
        ..Default::default()
    };
    let props = D3D12_HEAP_PROPERTIES {
        Type: heap_type,
        ..Default::default()
    };
    let mut res: Option<ID3D12Resource> = None;
    // SAFETY: plain buffer creation.
    unsafe {
        device.CreateCommittedResource(&props, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut res)
    }
    .ok()?;
    res
}

impl GpuTimer {
    pub(crate) fn new(device: &ID3D12Device, freq: u64) -> Option<Self> {
        if freq == 0 {
            return None;
        }
        let heap_desc = D3D12_QUERY_HEAP_DESC {
            Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP,
            Count: TOTAL_QUERIES,
            NodeMask: 0,
        };
        let mut heap: Option<ID3D12QueryHeap> = None;
        // SAFETY: plain query heap creation.
        unsafe { device.CreateQueryHeap(&heap_desc, &mut heap) }.ok()?;
        let heap = heap?;
        let readback = make_buffer(
            device,
            D3D12_HEAP_TYPE_READBACK,
            u64::from(TOTAL_QUERIES) * 8,
            D3D12_RESOURCE_FLAG_NONE,
            D3D12_RESOURCE_STATE_COPY_DEST,
        )?;
        let delta_uav = make_buffer(
            device,
            D3D12_HEAP_TYPE_DEFAULT,
            DELTA_BYTES,
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
        )?;
        let delta_readback = make_buffer(
            device,
            D3D12_HEAP_TYPE_READBACK,
            DELTA_BYTES * SLOTS as u64,
            D3D12_RESOURCE_FLAG_NONE,
            D3D12_RESOURCE_STATE_COPY_DEST,
        )?;
        Some(Self {
            heap,
            readback,
            delta_uav,
            delta_readback,
            freq: freq as f64,
            next: 0,
            ready: [false; SLOTS],
            ema_eval: None,
            ema_total: None,
            ema_delta: None,
        })
    }

    pub(crate) fn delta_uav(&self) -> &ID3D12Resource {
        &self.delta_uav
    }

    /// Reads the oldest slot (`SLOTS` frames behind — already finished on GPU)
    /// and returns the slot index to write for the current frame.
    pub(crate) fn begin(&mut self, list: &ID3D12GraphicsCommandList) -> usize {
        let slot = self.next % SLOTS;
        self.next = self.next.wrapping_add(1);
        if self.ready[slot] {
            self.harvest(slot);
        }
        let base = slot as u32 * QUERIES_PER_SLOT;
        // SAFETY: open direct command list and valid query index.
        unsafe { list.EndQuery(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, base) };
        slot
    }

    pub(crate) fn mark_eval_start(&self, list: &ID3D12GraphicsCommandList, slot: usize) {
        let base = slot as u32 * QUERIES_PER_SLOT;
        // SAFETY: open direct command list and valid query index.
        unsafe { list.EndQuery(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, base + 1) };
    }

    pub(crate) fn mark_eval_end(&self, list: &ID3D12GraphicsCommandList, slot: usize) {
        let base = slot as u32 * QUERIES_PER_SLOT;
        // SAFETY: open direct command list and valid query index.
        unsafe { list.EndQuery(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, base + 2) };
    }

    pub(crate) fn end(&mut self, list: &ID3D12GraphicsCommandList, slot: usize) {
        let base = slot as u32 * QUERIES_PER_SLOT;
        // SAFETY: open direct command list, valid query indices, and valid buffer offsets.
        unsafe {
            list.ResourceBarrier(&[transition(
                &self.delta_uav,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            )]);
            list.CopyBufferRegion(
                &self.delta_readback,
                slot as u64 * DELTA_BYTES,
                &self.delta_uav,
                0,
                DELTA_BYTES,
            );
            list.ResourceBarrier(&[transition(
                &self.delta_uav,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            )]);
            list.EndQuery(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, base + 3);
            list.ResolveQueryData(
                &self.heap,
                D3D12_QUERY_TYPE_TIMESTAMP,
                base,
                QUERIES_PER_SLOT,
                &self.readback,
                u64::from(base) * 8,
            );
        }
        self.ready[slot] = true;
    }

    fn harvest(&mut self, slot: usize) {
        let smooth = |prev: &mut Option<f32>, sample: f32| -> f32 {
            let next = match *prev {
                Some(p) => p * 0.85 + sample * 0.15,
                None => sample,
            };
            *prev = Some(next);
            next
        };

        let byte_start = slot * QUERIES_PER_SLOT as usize * 8;
        let byte_end = byte_start + QUERIES_PER_SLOT as usize * 8;
        let range = D3D12_RANGE {
            Begin: byte_start,
            End: byte_end,
        };
        let mut ptr = std::ptr::null_mut();
        // SAFETY: readback buffer is readable for `[byte_start, byte_end)`.
        if unsafe { self.readback.Map(0, Some(&range), Some(&mut ptr)) }.is_ok() && !ptr.is_null() {
            let ticks = unsafe {
                let base = ptr.cast::<u8>().add(byte_start).cast::<u64>();
                [
                    base.read(),
                    base.add(1).read(),
                    base.add(2).read(),
                    base.add(3).read(),
                ]
            };
            let empty = D3D12_RANGE { Begin: 0, End: 0 };
            // SAFETY: matched Map/Unmap pair.
            unsafe { self.readback.Unmap(0, Some(&empty)) };
            if ticks[2] >= ticks[1] && ticks[3] >= ticks[0] {
                let eval = ((ticks[2] - ticks[1]) as f64 / self.freq * 1000.0) as f32;
                let total = ((ticks[3] - ticks[0]) as f64 / self.freq * 1000.0) as f32;
                if eval.is_finite() && total.is_finite() && total < 200.0 {
                    let e = smooth(&mut self.ema_eval, eval);
                    let t = smooth(&mut self.ema_total, total);
                    EVAL_MS.store(e.to_bits(), Ordering::Relaxed);
                    TOTAL_MS.store(t.to_bits(), Ordering::Relaxed);
                }
            }
        }

        let d_start = slot * DELTA_BYTES as usize;
        let d_end = d_start + DELTA_BYTES as usize;
        let d_range = D3D12_RANGE {
            Begin: d_start,
            End: d_end,
        };
        let mut d_ptr = std::ptr::null_mut();
        // SAFETY: readback buffer is readable for `[d_start, d_end)`.
        if unsafe { self.delta_readback.Map(0, Some(&d_range), Some(&mut d_ptr)) }.is_ok()
            && !d_ptr.is_null()
        {
            let (sum_q12, count) = unsafe {
                let base = d_ptr.cast::<u8>().add(d_start).cast::<u32>();
                (base.read(), base.add(1).read())
            };
            let empty = D3D12_RANGE { Begin: 0, End: 0 };
            // SAFETY: matched Map/Unmap pair.
            unsafe { self.delta_readback.Unmap(0, Some(&empty)) };
            if count > 0 {
                let pct = (sum_q12 as f64 / (f64::from(count) * 4096.0) * 100.0) as f32;
                if pct.is_finite() {
                    let d = smooth(&mut self.ema_delta, pct);
                    DELTA_PCT.store(d.to_bits(), Ordering::Relaxed);
                }
            }
        }
    }
}
