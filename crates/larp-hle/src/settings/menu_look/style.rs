//! Whether the settings menu wears the fork's own look or this painted
//! one, plus the persisted choices (`menu_look`, `menu_theme`) — one
//! small ini file the fork picks (larp uses `menu_style.ini` beside
//! `settings.ini`).
//!
//! Wiring (see glue-example.rs):
//!   - add ONE row to the fork's existing settings menu, e.g.
//!     "Menu style" with values [<fork's name>, "Larpcity"] — the fork's
//!     own settings system stores nothing new; the row's apply calls
//!     [`set_active`]. Theme switching needs no row of the fork's own:
//!     `view::ensure_look_rows` adds the built-in rows to the painted
//!     spec — "Background transparency" always, "Theme" whenever more
//!     than one theme exists — and `view::row_activated` consumes their
//!     changes (persisted here as `menu_see` / `menu_theme`).
//!   - in the fork's menu show path: `menu_look::show_if_active(&view)`
//!     tries the painted look and returns true; on false (painting
//!     failed) show the fork's classic panel, unchanged.
//!   - call [`load`] once at startup and [`save`] after a change (or on exit).
//!
//! Nothing here touches the fork's menu layout — the choices are just
//! values the fork's own rows read and write.

use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};

/// 0 = the fork's own look, 1 = the Larpcity painted look.
static ACTIVE: AtomicU8 = AtomicU8::new(0);

/// `u8::MAX` = the fork's own `see`; otherwise the see-through percent
/// the built-in "Background transparency" row picked (50 or 100).
static SEE: AtomicU8 = AtomicU8::new(u8::MAX);

/// Whether the painted look is selected.
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed) != 0
}

/// Selects the look: `true` = painted menu, `false` = the fork's own.
pub fn set_active(on: bool) {
    ACTIVE.store(u8::from(on), Ordering::Relaxed);
}

/// Flips the look (e.g. bound to a key while the menu is open).
pub fn toggle() {
    set_active(!active());
}

/// The background see-through override: `None` = the fork's own `see`
/// (the row's "Default"); `Some(n)` = n percent see-through (the row's
/// "50%" / "Clear"). [`view::build`] applies it to `View.see`
/// itself, so forks need no extra wiring.
pub fn see_override() -> Option<u8> {
    match SEE.load(Ordering::Relaxed) {
        u8::MAX => None,
        n => Some(n),
    }
}

/// The override's place in the row's values: 0 "Default", 1 "50%",
/// 2 "Clear".
pub fn see_index() -> usize {
    match see_override() {
        None => 0,
        Some(50) => 1,
        Some(_) => 2,
    }
}

/// Steps the override Default → 50% → Clear → Default.
pub fn cycle_see() {
    const CHOICES: [u8; 3] = [u8::MAX, 50, 100];
    SEE.store(CHOICES[(see_index() + 1) % 3], Ordering::Relaxed);
}

/// Reads `menu_look = larpcity|classic`, `menu_theme = <name>` and
/// `menu_see = default|<percent>` from `path`. Missing file or keys keep
/// the current values (defaults: the fork's look, the first theme, the
/// fork's own see-through).
pub fn load(path: &Path) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    for line in text.lines() {
        let line = line.trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "menu_look" | "menu_style" => set_active(value.trim().eq_ignore_ascii_case("larpcity")),
            "menu_theme" => {
                super::theme::set_theme(value.trim());
            }
            "menu_see" => {
                SEE.store(
                    value.trim().parse::<u8>().unwrap_or(u8::MAX),
                    Ordering::Relaxed,
                );
            }
            _ => {}
        }
    }
}

/// Writes the current choices to `path` as `menu_look = ...`,
/// `menu_theme = ...` and `menu_see = ...` (the see-through percent, or
/// `default` when the fork's own `see` is in charge).
pub fn save(path: &Path) -> std::io::Result<()> {
    let text = format!(
        "menu_look = {}\nmenu_theme = {}\nmenu_see = {}\n",
        if active() { "larpcity" } else { "classic" },
        super::theme::theme_name(),
        see_override()
            .map(|n| n.to_string())
            .unwrap_or_else(|| "default".into()),
    );
    std::fs::write(path, text)
}
