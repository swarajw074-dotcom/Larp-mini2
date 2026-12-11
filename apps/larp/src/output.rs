//! Tile-aligned scaled render targets for the hosted output presets.

use anyhow::{Context, Result, ensure};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

// Mode 6's two size methods (vtable +0x50 and +0x58). The first
// instruction of each loads the scale from the TAA2 object.
const TAA2_SIZES: [(usize, [u8; 8]); 2] = [
    (0x7E_9440, [0xC5, 0xFA, 0x10, 0x81, 0x90, 0, 0, 0]),
    (0x7E_9380, [0xC5, 0xFA, 0x10, 0x89, 0x94, 0, 0, 0]),
];
static STOCK_SIZES: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
static OUTPUT: OnceLock<(u32, u32)> = OnceLock::new();

/// TAA2 truncates two thirds of 5120 to 3413. The title allocates its
/// sixteenth-resolution targets rounding down and counts 16-pixel tiles
/// rounding up. Snap the dimensions the title actually computed in both
/// size queries; its allocations and its TAA2 constants consume these.
fn align_taa2_size(selected: (u32, u32), output: (i32, i32), size: (i32, i32)) -> (i32, i32) {
    let (w, h) = output;
    if (w as u32, h as u32) != selected || !(1..=w).contains(&size.0) || !(1..=h).contains(&size.1) {
        return size;
    }
    // Preserve native dimensions, including 1080 lines; keep each scaled
    // side within the selected output when rounding to the nearest tile.
    let nearest_tile = |side: i32, limit: i32| {
        if side == limit { side } else { ((side + 8) / 16).clamp(1, limit / 16) * 16 }
    };
    (nearest_tile(size.0, w), nearest_tile(size.1, h))
}

extern "system" fn taa2_size<const QUERY: usize>(object: usize, width: *mut i32, height: *mut i32, w: i32, h: i32) -> i32 {
    type SizeMethod = extern "system" fn(usize, *mut i32, *mut i32, i32, i32) -> i32;
    // SAFETY: the detour publishes the trampoline of this exact method
    // before the title runs. Both methods return the height they write.
    let stock: SizeMethod = unsafe { std::mem::transmute(STOCK_SIZES[QUERY].load(Ordering::Acquire)) };
    let result = stock(object, width, height, w, h);
    // SAFETY: the original method just wrote both of these output slots.
    let before = unsafe { (width.read(), height.read()) };
    let Some(&selected) = OUTPUT.get() else { return result };
    let after = align_taa2_size(selected, (w, h), before);
    if before == after {
        return result;
    }
    unsafe {
        width.write(after.0);
        height.write(after.1);
    }
    if QUERY == 0 {
        static LOGGED: AtomicBool = AtomicBool::new(false);
        if !LOGGED.swap(true, Ordering::Relaxed) {
            tracing::info!(
                "resolution: TAA2 render size {}x{} aligned to {}x{} for {w}x{h} output",
                before.0, before.1, after.0, after.1
            );
        }
    }
    after.1
}

/// Align both stock TAA2 size queries after the built-in resolution patcher has
/// been requested. Screen setup, mode tables and UI remain owned by that patcher.
pub fn install_tile_alignment(hash: &str, base: usize, output: (u32, u32)) -> Result<()> {
    ensure!(
        hash == "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93",
        "the selected resolution requires the supported Xbox Series master executable ({hash} is unsupported)"
    );
    ensure!(OUTPUT.set(output).is_ok(), "an output was already selected");
    let size_hooks = [taa2_size::<0> as *const (), taa2_size::<1> as *const ()];
    for (i, (rva, prefix)) in TAA2_SIZES.iter().enumerate() {
        // SAFETY: this exact title is mapped and has not started. The loader
        // checks the original instruction bytes before installing each hook.
        unsafe { larp_loader::detour(base + rva, prefix, &[], size_hooks[i] as usize, &STOCK_SIZES[i]) }
            .context("could not align the game's TAA2 render targets")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taa2_aligns_scaled_targets_at_the_selected_output_only() {
        for ((w, h), render, aligned) in [
            ((5120, 2880), (3413, 1920), (3408, 1920)),
            ((2560, 1080), (1706, 720), (1712, 720)),
            ((3440, 1440), (2293, 960), (2288, 960)),
            ((3840, 1600), (2560, 1066), (2560, 1072)),
            ((3840, 1080), (2560, 720), (2560, 720)),
            ((5120, 1440), (3413, 960), (3408, 960)),
            ((5120, 2160), (3413, 1440), (3408, 1440)),
        ] {
            let selected = (w as u32, h as u32);
            assert_eq!(align_taa2_size(selected, (w, h), render), aligned);
            assert_eq!(align_taa2_size(selected, (w, h), (w, h)), (w, h));
            assert_eq!(align_taa2_size(selected, (2560, 1440), (1706, 960)), (1706, 960));
        }
    }
}
