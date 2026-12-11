//! The settings menu over the game: toggled with F10, driven by a pad's
//! d-pad or left stick, A and B and the shoulders, or by the keyboard's
//! arrows, Enter, Escape, Tab and the page keys (`crate::modules::gameinput`
//! gives the buttons held at each of its polls). While it is open, and
//! until everything is let go after it closes, the title is given no pad
//! or keyboard input. Drawn by `larp_gpu::overlay`.

use std::time::{Duration, Instant};

use larp_game::settings::{Page, Target, When};
use larp_gpu::overlay::i18n::{fill, t};
use larp_gpu::overlay::{self, Band, Panel, Row, Span, Tone};

use crate::modules::gameinput::mnk;
use crate::vehicle::AutoCenterMode;

use super::{Opt, Pick, QUEUED, State, save, state};

/// The menu's actions, as bits of what is held.
pub const UP: u32 = 1;
pub const DOWN: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;
pub const CONFIRM: u32 = 0x10;
pub const BACK: u32 = 0x20;
pub const PREV_PAGE: u32 = 0x40;
pub const NEXT_PAGE: u32 = 0x80;
pub const TOGGLE: u32 = 0x100;
/// F7 switches the `first_person` option even when the menu is closed.
pub const FIRST_PERSON: u32 = 0x200;

const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
/// A direction held repeats after this, then this often.
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(90);

const COLUMNS: u16 = 76;
/// Options shown at once; the list scrolls past them.
const VISIBLE: usize = 14;
const LABEL_AT: u16 = 2;
const VALUE_AT: u16 = 34;
const WHEN_AT: u16 = 60;
/// Rows of the selected option's description.
const ABOUT_ROWS: usize = 2;
/// Rows of when its change takes effect.
const EFFECT_ROWS: usize = 2;
/// The columns of the wrapped lines under the options, which start at
/// column 1: a closing mark may hang over the edge of a line.
const TEXT_WIDTH: u16 = COLUMNS - 4;

const PAGES: [Page; 2] = [Page::Picture, Page::Untested];
const CONTROLS_PAGE: usize = 2;
const PAGE_COUNT: usize = 3;

const AIM_SENS_STEPS: &[f32] = &[
    0.0004, 0.0006, 0.0008, 0.0010, 0.0012, 0.0015, 0.0018, 0.0022, 0.0026, 0.0030, 0.0040, 0.0050,
    0.0060,
];

const STICK_SENS_STEPS: &[f32] = &[0.045, 0.075, 0.100, 0.135, 0.175, 0.220, 0.280, 0.350];

#[derive(Clone, Copy, Debug)]
enum ControlRow {
    AimSensitivity,
    StickSensitivity,
    InvertY,
    SprintMode,
    KeyboardDriving,
    VehicleAutoCenter,
    NativeActions,
    WheelWeaponSwitch,
    PromptStyle,
    Bind(usize),
    ResetDefaults,
}

fn control_rows() -> Vec<ControlRow> {
    let mut rows = vec![
        ControlRow::AimSensitivity,
        ControlRow::StickSensitivity,
        ControlRow::InvertY,
        ControlRow::SprintMode,
        ControlRow::KeyboardDriving,
        ControlRow::VehicleAutoCenter,
        ControlRow::NativeActions,
        ControlRow::WheelWeaponSwitch,
        ControlRow::PromptStyle,
    ];
    for i in 0..mnk::CONTROLS.len() {
        rows.push(ControlRow::Bind(i));
    }
    rows.push(ControlRow::ResetDefaults);
    rows
}

fn nearest_idx(steps: &[f32], cur: f32) -> usize {
    steps
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| (*a - cur).abs().total_cmp(&(*b - cur).abs()))
        .map_or(0, |(i, _)| i)
}

#[derive(Clone, Copy, Debug)]
struct Rebind {
    control_idx: usize,
    /// Wait for the Enter/A press that started rebinding to be released first.
    wait_release: bool,
}

#[derive(Default)]
pub(super) struct Menu {
    open: bool,
    page: usize,
    /// Per page: the option the cursor is on and the first one shown.
    cursor: [usize; PAGE_COUNT],
    top: [usize; PAGE_COUNT],
    /// While a value is being chosen: its index in the option's picks
    /// (0 the default on settings pages).
    edit: Option<usize>,
    /// While listening for a key or Mouse1..Mouse5 click to rebind.
    rebind: Option<Rebind>,
    /// Swallow keys until all keys are released after a rebind finishes.
    rebind_swallow: bool,
    /// What was held at the last poll.
    held: u32,
    /// The direction repeating and when it repeats next.
    repeat: Option<(u32, Instant)>,
    /// Closed, and the title gets nothing until all is let go.
    swallow: bool,
    /// A line for the next panel (status / feedback note).
    note: Option<String>,
}

/// The options of settings page `page`, by index into the state's: not one given
/// at the launch alone.
fn on_page(s: &State, page: usize) -> Vec<usize> {
    (0..s.opts.len())
        .filter(|&i| s.opts[i].def.page == PAGES[page] && !s.opts[i].def.at_launch())
        .collect()
}

fn index(pick: Pick) -> usize {
    pick.map_or(0, |i| i + 1)
}

fn pick(index: usize) -> Pick {
    index.checked_sub(1)
}

/// Whether the menu leaves out choice `index` (as [`index`] counts) of
/// `def`: Native / DLAA on a Series S, where the title asserts at a native
/// render size (`larp_gpu::dlss` answers it as Quality there anyway).
fn hidden(def: &larp_game::settings::Setting, index: usize) -> bool {
    matches!(def.target, Target::UpscalerScale)
        && pick(index).is_some_and(|i| def.choices[i].value >= 0.98)
        && larp_gpu::console::current() == larp_gpu::console::Console::SeriesS
}

/// The next choice from `from` by `step` (1 or `n - 1`) of `n`, past those
/// the menu leaves out.
fn step_choice(def: &larp_game::settings::Setting, from: usize, step: usize, n: usize) -> usize {
    let mut at = from;
    for _ in 0..n {
        at = (at + step) % n;
        if !hidden(def, at) {
            break;
        }
    }
    at
}

/// The menu's share of a poll of the input (without raw keyboard keys).
pub fn input(held: u32, anything: bool) -> bool {
    input_with_keys(held, anything, &[])
}

/// The menu's share of a poll of the input: `held` actions, `anything` pressed,
/// and `raw_vks` (currently held keyboard virtual keys for live key rebinding).
/// Returns true if the title is to get no input from this poll.
pub fn input_with_keys(held: u32, anything: bool, raw_vks: &[u8]) -> bool {
    let mut guard = state();
    let Some(s) = guard.as_mut() else {
        return false;
    };

    // While listening for a rebind, capture the next keyboard key or Mouse1..Mouse5 click.
    if s.menu.open
        && let Some(mut rb) = s.menu.rebind
    {
        if rb.wait_release {
            mnk::set_capturing_rebind(false);
            let _ = mnk::take_rebind_mouse_vk();
            if (held & CONFIRM) == 0 && raw_vks.is_empty() {
                rb.wait_release = false;
                s.menu.rebind = Some(rb);
                mnk::set_capturing_rebind(true);
            }
            s.menu.held = held;
            return true;
        }
        let is_modifier = |vk: u8| matches!(vk, 0x10..=0x12 | 0xA0..=0xA5);
        let key_vk = mnk::take_rebind_mouse_vk()
            .or_else(|| raw_vks.iter().copied().find(|&vk| vk != 0 && !is_modifier(vk)))
            .or_else(|| raw_vks.iter().copied().find(|&vk| vk != 0));
        if let Some(vk) = key_vk {
            mnk::set_capturing_rebind(false);
            if vk == 0x79 /* VK_F10 */ {
                close(s);
                s.menu.held = held;
                return true;
            }
            s.menu.rebind = None;
            s.menu.rebind_swallow = true;
            let meta = mnk::CONTROLS[rb.control_idx];
            let control = keybind_label(&meta);
            if vk == 0x1B /* Esc */ {
                s.menu.note = Some(t("note.rebindCancelled", "Rebind cancelled.").to_owned());
            } else if vk == 0x2E /* Delete */ {
                s.menu.note = Some(match mnk::set_binding(meta.key, None) {
                    Ok(path) => fill(
                        t("note.cleared", "Cleared {control} (saved {file})."),
                        &[("control", &control), ("file", &file_name(&path))],
                    ),
                    Err(e) => fill(
                        t("note.clearedNotSaved", "Cleared {control}, could not save ({error})."),
                        &[("control", &control), ("error", &e)],
                    ),
                });
            } else {
                let vk_name = mnk::vk_name(vk);
                let name = key_name(&vk_name);
                s.menu.note = Some(match mnk::set_binding(meta.key, Some(vk)) {
                    Ok(path) => fill(
                        t("note.bound", "Bound {control} -> {key} (saved {file})."),
                        &[("control", &control), ("key", &name), ("file", &file_name(&path))],
                    ),
                    Err(e) => fill(
                        t("note.boundNotSaved", "Could not bind {control} -> {key} ({error})."),
                        &[("control", &control), ("key", &name), ("error", &e)],
                    ),
                });
            }
            show(s);
        }
        s.menu.held = held;
        return true;
    }

    if s.menu.open && s.menu.rebind_swallow {
        let _ = mnk::take_rebind_mouse_vk();
        if raw_vks.is_empty() && held == 0 {
            s.menu.rebind_swallow = false;
        }
        s.menu.held = held;
        return true;
    }

    let pressed = held & !s.menu.held;
    s.menu.held = held;
    if pressed & FIRST_PERSON != 0
        && let Some(o) = s.opts.iter().position(|o| o.def.target == Target::FirstPerson)
    {
        change(s, o, Some(usize::from(!crate::firstperson::on())));
        if s.menu.open {
            show(s);
        }
    }
    if pressed & TOGGLE != 0 {
        if s.menu.open {
            close(s);
        } else {
            s.menu.open = true;
            s.menu.swallow = false;
            show(s);
        }
        return true;
    }
    if !s.menu.open {
        if s.menu.swallow && anything {
            return true;
        }
        s.menu.swallow = false;
        return false;
    }
    let now = Instant::now();
    let mut act = pressed;
    match s.menu.repeat {
        _ if pressed & DIRECTIONS != 0 => {
            let d = pressed & DIRECTIONS;
            s.menu.repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
        }
        Some((d, _)) if held & d == 0 => s.menu.repeat = None,
        Some((d, at)) if now >= at => {
            act |= d;
            s.menu.repeat = Some((d, now + REPEAT_EVERY));
        }
        _ => {}
    }
    if act != 0 {
        act_on(s, act);
        if s.menu.open {
            show(s);
        }
    }
    true
}

fn close(s: &mut State) {
    mnk::set_capturing_rebind(false);
    s.menu.open = false;
    s.menu.edit = None;
    s.menu.rebind = None;
    s.menu.rebind_swallow = false;
    s.menu.repeat = None;
    s.menu.note = None;
    s.menu.swallow = true;
    overlay::hide();
}

fn control_choice_count(row: ControlRow) -> usize {
    match row {
        ControlRow::AimSensitivity => AIM_SENS_STEPS.len(),
        ControlRow::StickSensitivity => STICK_SENS_STEPS.len(),
        ControlRow::InvertY
        | ControlRow::KeyboardDriving
        | ControlRow::NativeActions
        | ControlRow::WheelWeaponSwitch => 2,
        ControlRow::SprintMode => mnk::SprintMode::ALL.len(),
        ControlRow::VehicleAutoCenter => 3,
        ControlRow::PromptStyle => mnk::PromptMode::ALL.len(),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => 0,
    }
}

fn control_current_idx(row: ControlRow) -> usize {
    match row {
        ControlRow::AimSensitivity => nearest_idx(AIM_SENS_STEPS, mnk::aim_sensitivity()),
        ControlRow::StickSensitivity => nearest_idx(STICK_SENS_STEPS, mnk::stick_sensitivity()),
        ControlRow::InvertY => usize::from(mnk::invert_y()),
        ControlRow::SprintMode => mnk::SprintMode::ALL
            .iter()
            .position(|&m| m == mnk::sprint_mode())
            .unwrap_or(0),
        ControlRow::KeyboardDriving => usize::from(mnk::keyboard_driving_setting()),
        ControlRow::VehicleAutoCenter => match mnk::vehicle_auto_center_mode() {
            AutoCenterMode::Off => 0,
            AutoCenterMode::Auto => 1,
            AutoCenterMode::On => 2,
        },
        ControlRow::NativeActions => usize::from(mnk::native_actions_enabled()),
        ControlRow::WheelWeaponSwitch => usize::from(mnk::wheel_weapon_switch_enabled()),
        ControlRow::PromptStyle => mnk::PromptMode::ALL
            .iter()
            .position(|&m| m == mnk::prompt_mode())
            .unwrap_or(0),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => 0,
    }
}

fn control_choice_text(row: ControlRow, idx: usize) -> String {
    match row {
        ControlRow::AimSensitivity => {
            format!("{:.4}", AIM_SENS_STEPS[idx.min(AIM_SENS_STEPS.len() - 1)])
        }
        ControlRow::StickSensitivity => {
            format!("{:.3}", STICK_SENS_STEPS[idx.min(STICK_SENS_STEPS.len() - 1)])
        }
        ControlRow::InvertY
        | ControlRow::KeyboardDriving
        | ControlRow::NativeActions
        | ControlRow::WheelWeaponSwitch => on_off(idx != 0).to_owned(),
        ControlRow::SprintMode => {
            let mode = mnk::SprintMode::ALL.get(idx).copied().unwrap_or_default().as_str();
            t(&format!("choice.{mode}"), mode).to_owned()
        }
        ControlRow::VehicleAutoCenter => match idx {
            0 => t("choice.off", "off"),
            1 => t("choice.autoHold", "auto (1.5s)"),
            _ => t("choice.on", "on"),
        }
        .to_owned(),
        ControlRow::PromptStyle => {
            let mode = mnk::PromptMode::ALL.get(idx).copied().unwrap_or_default().as_str();
            t(&format!("choice.{mode}"), mode).to_owned()
        }
        ControlRow::Bind(_) | ControlRow::ResetDefaults => String::new(),
    }
}

/// A switch's value, in the menu's language.
fn on_off(on: bool) -> &'static str {
    if on { t("choice.on", "on") } else { t("choice.off", "off") }
}

/// The name of the file `path` is in, as the menu's notes give it.
fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("bindings.ini")
        .to_owned()
}

fn apply_control_choice(s: &mut State, row: ControlRow, idx: usize) {
    // A setting of bindings.ini by its key: its new value, and the file
    // it was written to.
    let saved = |name: &str, value: &dyn std::fmt::Display, p: &std::path::Path| {
        fill(
            t("note.saved", "{name} -> {value} ({file})."),
            &[("name", &name), ("value", value), ("file", &file_name(p))],
        )
    };
    let res = match row {
        ControlRow::AimSensitivity => {
            let v = AIM_SENS_STEPS[idx.min(AIM_SENS_STEPS.len() - 1)];
            mnk::set_aim_sensitivity(v).map(|p| saved("AimSensitivity", &format!("{v:.4}"), &p))
        }
        ControlRow::StickSensitivity => {
            let v = STICK_SENS_STEPS[idx.min(STICK_SENS_STEPS.len() - 1)];
            mnk::set_stick_sensitivity(v).map(|p| saved("Sensitivity", &format!("{v:.3}"), &p))
        }
        ControlRow::InvertY => {
            let on = idx != 0;
            mnk::set_invert_y(on).map(|p| saved("InvertY", &if on { "on" } else { "off" }, &p))
        }
        ControlRow::SprintMode => {
            let mode = mnk::SprintMode::ALL.get(idx).copied().unwrap_or_default();
            mnk::set_sprint_mode(mode).map(|p| saved("SprintMode", &mode.as_str(), &p))
        }
        ControlRow::KeyboardDriving => {
            let on = idx != 0;
            mnk::set_keyboard_driving(on).map(|p| saved("KeyboardDriving", &if on { "on" } else { "off" }, &p))
        }
        ControlRow::VehicleAutoCenter => {
            let mode = match idx {
                0 => AutoCenterMode::Off,
                1 => AutoCenterMode::Auto,
                _ => AutoCenterMode::On,
            };
            mnk::set_vehicle_auto_center_mode(mode).map(|p| saved("VehicleAutoCenter", &mode.as_str(), &p))
        }
        ControlRow::NativeActions => {
            let on = idx != 0;
            mnk::set_native_actions_enabled(on).map(|p| saved("NativeActions", &if on { "on" } else { "off" }, &p))
        }
        ControlRow::WheelWeaponSwitch => {
            let on = idx != 0;
            mnk::set_wheel_weapon_switch_enabled(on).map(|p| saved("WheelWeaponSwitch", &if on { "on" } else { "off" }, &p))
        }
        ControlRow::PromptStyle => {
            let mode = mnk::PromptMode::ALL.get(idx).copied().unwrap_or_default();
            mnk::set_prompt_mode(mode).map(|p| {
                fill(
                    t("note.savedNextStart", "{name} -> {value} (next start, {file})."),
                    &[("name", &"Prompts"), ("value", &mode.as_str()), ("file", &file_name(&p))],
                )
            })
        }
        ControlRow::Bind(_) | ControlRow::ResetDefaults => return,
    };
    s.menu.note = Some(match res {
        Ok(msg) => msg,
        Err(e) => fill(t("note.saveFailed", "Could not save bindings.ini ({error})."), &[("error", &e)]),
    });
}

fn act_on_controls(s: &mut State, act: u32) {
    let list = control_rows();
    let at = s.menu.cursor[CONTROLS_PAGE].min(list.len().saturating_sub(1));
    let Some(&row) = list.get(at) else { return };
    s.menu.note = None;

    if let Some(e) = s.menu.edit {
        let n = control_choice_count(row).max(1);
        if act & (UP | LEFT) != 0 {
            s.menu.edit = Some((e + n - 1) % n);
        } else if act & (DOWN | RIGHT) != 0 {
            s.menu.edit = Some((e + 1) % n);
        } else if act & CONFIRM != 0 {
            s.menu.edit = None;
            apply_control_choice(s, row, e);
        } else if act & BACK != 0 {
            s.menu.edit = None;
        }
        return;
    }

    if act & UP != 0 {
        s.menu.cursor[CONTROLS_PAGE] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[CONTROLS_PAGE] = (at + 1) % list.len();
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (s.menu.page + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (s.menu.page + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        if !mnk::enabled() {
            s.menu.note = Some(
                t(
                    "note.mnkInactive",
                    "Mouse & Keyboard inactive (check Enabled=1 or bindings.ini syntax).",
                )
                .to_owned(),
            );
            return;
        }
        match row {
            ControlRow::Bind(i) => {
                s.menu.rebind = Some(Rebind { control_idx: i, wait_release: true });
                return;
            }
            ControlRow::ResetDefaults => {
                s.menu.note = Some(match mnk::reset_defaults() {
                    Ok(p) => fill(
                        t("note.reset", "Reset controls to defaults ({file})."),
                        &[("file", &file_name(&p))],
                    ),
                    Err(e) => fill(
                        t("note.resetFailed", "Could not reset bindings.ini ({error})."),
                        &[("error", &e)],
                    ),
                });
            }
            _ => s.menu.edit = Some(control_current_idx(row)),
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }

    let page = s.menu.page;
    let at = s.menu.cursor[page];
    let top = &mut s.menu.top[page];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
}

fn act_on(s: &mut State, act: u32) {
    let page = s.menu.page;
    if page == CONTROLS_PAGE {
        act_on_controls(s, act);
        return;
    }
    let list = on_page(s, page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let Some(&o) = list.get(at) else { return };
    s.menu.note = None;
    if let Some(e) = s.menu.edit {
        let def = s.opts[o].def;
        let n = def.choices.len() + 1;
        if act & (UP | LEFT) != 0 {
            s.menu.edit = Some(step_choice(def, e, n - 1, n));
        } else if act & (DOWN | RIGHT) != 0 {
            s.menu.edit = Some(step_choice(def, e, 1, n));
        } else if act & CONFIRM != 0 {
            s.menu.edit = None;
            if !hidden(def, e) {
                change(s, o, pick(e));
            }
        } else if act & BACK != 0 {
            s.menu.edit = None;
        }
        return;
    }
    if act & UP != 0 {
        s.menu.cursor[page] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[page] = (at + 1) % list.len();
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (page + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (page + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        match s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
            Some(var) => {
                s.menu.note = Some(fill(
                    t("note.fixedByEnv", "Fixed by {var} in the environment: not changed here."),
                    &[("var", &var)],
                ))
            }
            None => s.menu.edit = Some(index(s.opts[o].wanted)),
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }
    let page = s.menu.page;
    let at = s.menu.cursor[page];
    let top = &mut s.menu.top[page];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
}

/// The file's value of option `o` becomes `to`: written to the file at
/// once, and given to the title at once or at the next start.
fn change(s: &mut State, o: usize, to: Pick) {
    let opt = &mut s.opts[o];
    if opt.wanted == to {
        return;
    }
    let (was, def) = (opt.text(opt.wanted), opt.def);
    opt.wanted = to;
    let text = to.map_or("default", |i| def.choices[i].text);
    s.file.set(def.key, text, def.page);
    let saved = match save(&s.path, &s.file.text()) {
        Ok(()) => format!("written to {}", s.path.display()),
        Err(e) => format!("not written to {} ({e})", s.path.display()),
    };
    let opt = &mut s.opts[o];
    let when = match opt.when(s.live) {
        w @ (When::Now | When::Reset) if !def.target.in_block() => {
            opt.running = to;
            super::ours(def.target, to.map(|i| def.choices[i].value));
            if w == When::Now { "at once, by the layer" } else { "at the title's frame reset, which the layer asks for" }
                .to_owned()
        }
        w @ (When::Now | When::Reset) => {
            opt.queued = Some(to);
            QUEUED.store(true, std::sync::atomic::Ordering::Release);
            if w == When::Now { "at once" } else { "at once, by the title's frame reset" }.to_owned()
        }
        When::Start(why) => format!("at the next start ({why})"),
    };
    println!(
        "settings       menu: {} {} -> {}, {when}; {saved}",
        def.key,
        was,
        opt.text(to)
    );
}

/// `text` as the status line shows it: what is too long for the line is cut
/// at its start, which a "..." marks.
fn tail(text: &str, width: u16) -> String {
    if overlay::columns(text) <= width {
        return text.to_owned();
    }
    let mut taken = 0;
    let mut start = text.len();
    for (at, c) in text.char_indices().rev() {
        let cells = overlay::columns(c.encode_utf8(&mut [0; 4]));
        if taken + cells + 3 > width {
            break;
        }
        taken += cells;
        start = at;
    }
    format!("...{}", &text[start..])
}

/// An option's value as the menu shows it, in the menu's language.
fn value_text(opt: &Opt, pick: Pick) -> String {
    let choice = |text: &str| t(&format!("choice.{text}"), text).to_owned();
    match pick {
        Some(i) => choice(opt.def.choices[i].text),
        None if let Some(ours) = opt.def.target.layer_default() => fill(
            t("choice.defaultWith", "default ({ours})"),
            &[("ours", &choice(ours))],
        ),
        None => match opt.title {
            Some(v) => {
                let value = opt.number(v);
                fill(t("choice.titleWith", "title ({value})"), &[("value", &choice(&value))])
            }
            None => choice("title"),
        },
    }
}

/// When a change takes effect, as the rows under the options say.
fn effect_text(when: When) -> String {
    match when {
        When::Now => t("effect.now", "Takes effect at once.").to_owned(),
        When::Reset => t(
            "effect.reset",
            "Takes effect at once: the title makes its renderer's resources again.",
        )
        .to_owned(),
        When::Start(why) => fill(
            t("effect.nextStart", "Takes effect at the next start ({why})."),
            &[("why", &t(&format!("why.{why}"), why))],
        ),
    }
}

/// A control's label, description and default key, in the menu's language.
fn keybind_label(m: &mnk::ControlMeta) -> &'static str {
    t(&format!("keybind.{}.label", m.key), m.label)
}

fn keybind_about(m: &mnk::ControlMeta) -> &'static str {
    t(&format!("keybind.{}.about", m.key), m.about)
}

fn keybind_default(m: &mnk::ControlMeta) -> String {
    keys_text(m.default_text)
}

/// A key's name, as the menu shows it in the menu's language.
fn key_name(name: &str) -> &str {
    t(&format!("key.{name}"), name)
}

/// The keys of a binding's text, one after the other.
fn keys_text(keys: &str) -> String {
    keys.split(", ").map(key_name).collect::<Vec<_>>().join("、")
}

/// A control's keys, or why it has none.
fn binding_text(key: &str) -> String {
    match mnk::format_binding(key).as_str() {
        "(off)" => t("bind.off", "(off)").to_owned(),
        "(unbound)" => t("bind.unbound", "(unbound)").to_owned(),
        keys => keys_text(keys),
    }
}

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span { column, text: text.into(), tone }
}

fn row(band: Band, spans: Vec<Span>) -> Row {
    Row { band, spans }
}

fn rule() -> Row {
    row(Band::Rule, Vec::new())
}

fn when_text(when: When) -> (&'static str, Tone) {
    match when {
        When::Now => (t("when.now", "now"), Tone::Now),
        When::Reset => (t("when.nowResets", "now, resets"), Tone::Now),
        When::Start(_) => (t("when.nextStart", "next start"), Tone::Later),
    }
}

fn title_bar(page: usize) -> Row {
    let mut title = vec![span(1, t("menu.title", "Settings"), Tone::Heading)];
    let mut column = 42;
    let names = [
        t("menu.page.picture", "Picture"),
        t("menu.page.untested", "Untested"),
        t("menu.page.controls", "Controls"),
    ];
    for (i, name) in names.iter().enumerate() {
        let tone = if i == page { Tone::Value } else { Tone::Dim };
        let text = if i == page {
            format!("[{name}]")
        } else {
            format!(" {name} ")
        };
        let width = overlay::columns(&text) + 1;
        title.push(span(column, text, tone));
        column += width;
    }
    row(Band::Title, title)
}

/// A row of the controls page as the menu shows it.
struct ControlView {
    label: &'static str,
    value: String,
    when: &'static str,
    tone: Tone,
    about: &'static str,
}

fn control_row_view(r: ControlRow) -> ControlView {
    let now = t("when.now", "now");
    let next_start = t("when.nextStart", "next start");
    match r {
        ControlRow::AimSensitivity => ControlView {
            label: t("control.aimSensitivity.label", "Aim sensitivity"),
            value: format!("{:.4}", mnk::aim_sensitivity()),
            when: now,
            tone: Tone::Now,
            about: t(
                "control.aimSensitivity.about",
                "1:1 native mouse sensitivity (rad/count). Hotkeys: [ / ] adjust live.",
            ),
        },
        ControlRow::StickSensitivity => ControlView {
            label: t("control.stickSensitivity.label", "Stick sensitivity"),
            value: format!("{:.3}", mnk::stick_sensitivity()),
            when: now,
            tone: Tone::Now,
            about: t(
                "control.stickSensitivity.about",
                "Mouse-to-right-stick speed (used on weapon wheel and Alt RightStickMouse).",
            ),
        },
        ControlRow::InvertY => ControlView {
            label: t("control.invertY.label", "Invert Y"),
            value: on_off(mnk::invert_y()).to_owned(),
            when: now,
            tone: Tone::Now,
            about: t("control.invertY.about", "Invert vertical 1:1 mouse aiming."),
        },
        ControlRow::SprintMode => {
            let mode = mnk::sprint_mode().as_str();
            ControlView {
                label: t("control.sprintMode.label", "Sprint mode"),
                value: t(&format!("choice.{mode}"), mode).to_owned(),
                when: now,
                tone: Tone::Now,
                about: t(
                    "control.sprintMode.about",
                    "Optional Auto-Sprint mode: tap (auto-tap A), holda (hold A), click/hold (LS for Standard FPS).",
                ),
            }
        }
        ControlRow::KeyboardDriving => ControlView {
            label: t("control.keyboardDriving.label", "Keyboard driving"),
            value: on_off(mnk::keyboard_driving_setting()).to_owned(),
            when: now,
            tone: Tone::Now,
            about: t(
                "control.keyboardDriving.about",
                "W/S gas/brake, Shift/Ctrl lean, Space handbrake (boats keep jump), Q/E aircraft yaw. F5 toggles.",
            ),
        },
        ControlRow::VehicleAutoCenter => {
            let live = crate::vehicle::auto_center_hook_active();
            ControlView {
                label: t("control.vehicleAutoCenter.label", "Vehicle auto-center"),
                value: match mnk::vehicle_auto_center_mode() {
                    AutoCenterMode::Off => t("choice.off", "off"),
                    AutoCenterMode::Auto => t("choice.autoHold", "auto (1.5s)"),
                    AutoCenterMode::On => t("choice.on", "on"),
                }
                .to_owned(),
                when: if live { now } else { next_start },
                tone: if live { Tone::Now } else { Tone::Later },
                about: t(
                    "control.vehicleAutoCenter.about",
                    "Vehicle follow camera: auto (1.5s mouse hold), off (never), or on (stock). F8 cycles live.",
                ),
            }
        }
        ControlRow::NativeActions => ControlView {
            label: t("control.nativeActions.label", "Native PC actions"),
            value: on_off(mnk::native_actions_enabled()).to_owned(),
            when: now,
            tone: Tone::Now,
            about: t(
                "control.nativeActions.about",
                "Surgical GTA VI native controls: wheel weapon switch, H headlights, G quick-throw, X shoulder, Ctrl dive, RMB car aim.",
            ),
        },
        ControlRow::WheelWeaponSwitch => ControlView {
            label: t("control.wheelWeaponSwitch.label", "Wheel weapon switch"),
            value: on_off(mnk::wheel_weapon_switch_enabled()).to_owned(),
            when: now,
            tone: Tone::Now,
            about: t(
                "control.wheelWeaponSwitch.about",
                "Scroll wheel cycles weapons on foot and items inside Weapon Wheel (Map zoom and Menus unaffected).",
            ),
        },
        ControlRow::PromptStyle => {
            let mode = mnk::prompt_mode().as_str();
            ControlView {
                label: t("control.promptStyle.label", "Button prompts"),
                value: t(&format!("choice.{mode}"), mode).to_owned(),
                when: next_start,
                tone: Tone::Later,
                about: t(
                    "control.promptStyle.about",
                    "On-screen icon style: auto (PC key caps with bindings.ini), keys, xbox, or playstation.",
                ),
            }
        }
        ControlRow::Bind(i) => {
            let m = mnk::CONTROLS[i];
            ControlView {
                label: keybind_label(&m),
                value: binding_text(m.key),
                when: t("when.rebind", "rebind"),
                tone: Tone::Dim,
                about: keybind_about(&m),
            }
        }
        ControlRow::ResetDefaults => ControlView {
            label: t("control.reset.label", "Reset controls to defaults"),
            value: t("control.reset.value", "press Enter").to_owned(),
            when: now,
            tone: Tone::Now,
            about: t(
                "control.reset.about",
                "Restore all default Mouse & Keyboard settings and bindings in bindings.ini.",
            ),
        },
    }
}

fn show_controls(s: &State) {
    let list = control_rows();
    let at = s.menu.cursor[CONTROLS_PAGE].min(list.len().saturating_sub(1));
    let top = s.menu.top[CONTROLS_PAGE];
    let mut rows = Vec::new();
    rows.push(title_bar(CONTROLS_PAGE));
    rows.push(row(
        Band::Plain,
        vec![
            span(
                1,
                t(
                    "menu.controls.about",
                    "Live Mouse & Keyboard (set in-game Controls preset to Classic).",
                ),
                Tone::Dim,
            ),
            span(WHEN_AT + 6, format!("{}/{}", at + 1, list.len()), Tone::Dim),
        ],
    ));
    rows.push(rule());

    for slot in 0..VISIBLE {
        let Some(&item) = list.get(top + slot) else {
            rows.push(row(Band::Plain, Vec::new()));
            continue;
        };
        let selected = top + slot == at;
        let view = control_row_view(item);
        let label_tone = if selected { Tone::Heading } else { Tone::Text };
        let mut spans = vec![span(LABEL_AT, view.label, label_tone)];
        if selected && s.menu.rebind.is_some() {
            spans.push(span(VALUE_AT, t("control.listening", "[ Press key... ]"), Tone::Later));
            spans.push(span(WHEN_AT, t("when.listening", "listening"), Tone::Later));
        } else if let Some(e) = s.menu.edit.filter(|_| selected) {
            spans.push(span(VALUE_AT, format!("< {} >", control_choice_text(item, e)), Tone::Value));
            spans.push(span(WHEN_AT, view.when, view.tone));
        } else {
            spans.push(span(VALUE_AT, view.value, Tone::Value));
            spans.push(span(WHEN_AT, view.when, view.tone));
        }
        rows.push(row(if selected { Band::Selected } else { Band::Plain }, spans));
    }

    rows.push(rule());
    let about_text = list.get(at).map_or("", |&item| control_row_view(item).about);
    let mut about = overlay::wrap(about_text, TEXT_WIDTH);
    about.resize(ABOUT_ROWS, String::new());
    for line in about.into_iter().take(ABOUT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }

    let effect_text = if s.menu.rebind.is_some() {
        t(
            "effect.rebind",
            "Press any keyboard key or Mouse1..Mouse5 to bind. Esc cancels; Delete clears.",
        )
        .to_owned()
    } else if let Some(ControlRow::Bind(i)) = list.get(at).copied() {
        fill(
            t("effect.bind", "Default: {default}. Applies immediately and saves to bindings.ini."),
            &[("default", &keybind_default(&mnk::CONTROLS[i]))],
        )
    } else {
        t(
            "effect.controls",
            "Applies immediately and saves to bindings.ini. Hotkeys: F5 on-foot, F6 cursor, F8 auto-center, [/] sens.",
        )
        .to_owned()
    };
    let mut effect = overlay::wrap(&effect_text, TEXT_WIDTH);
    effect.resize(EFFECT_ROWS, String::new());
    for line in effect.into_iter().take(EFFECT_ROWS) {
        rows.push(row(
            Band::Plain,
            vec![span(1, line, if s.menu.rebind.is_some() { Tone::Later } else { Tone::Now })],
        ));
    }

    let status = s.menu.note.clone().unwrap_or_else(|| match mnk::bindings_path() {
        Some(p) => fill(t("status.file", "File: {path}"), &[("path", &p.display())]),
        None => t(
            "status.inactive",
            "Inactive: Mouse & Keyboard disabled (LARP_MNK=0, Enabled=0, or invalid bindings.ini).",
        )
        .to_owned(),
    });
    rows.push(row(Band::Plain, vec![span(1, tail(&status, COLUMNS - 2), Tone::Later)]));
    rows.push(rule());
    let hints = if s.menu.rebind.is_some() {
        t("hint.rebind", "Press key or Mouse1-5   Esc cancel   Delete clear")
    } else if s.menu.edit.is_some() {
        t("hint.edit", "Left/Right choose   A/Enter set   B/Esc cancel")
    } else {
        t(
            "hint.controls",
            "Up/Down move  Left/Right tab  Enter edit/rebind  Esc close  F10 hide",
        )
    };
    rows.push(row(Band::Plain, vec![span(1, hints, Tone::Dim)]));
    overlay::show(Panel { columns: COLUMNS, rows });
}

/// The panel for the menu as it stands, shown from the next present.
fn show(s: &State) {
    let page = s.menu.page;
    if page == CONTROLS_PAGE {
        show_controls(s);
        return;
    }
    let list = on_page(s, page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let top = s.menu.top[page];
    let mut rows = Vec::new();
    rows.push(title_bar(page));
    let about_page = match PAGES[page] {
        Page::Picture => t("menu.page.picture.about", "Read in the title's code."),
        Page::Untested => t(
            "menu.page.untested.about",
            "Read by the title; their effect on this host is not known.",
        ),
    };
    rows.push(row(
        Band::Plain,
        vec![
            span(1, about_page, Tone::Dim),
            span(WHEN_AT + 6, format!("{}/{}", at + 1, list.len()), Tone::Dim),
        ],
    ));
    rows.push(rule());
    for slot in 0..VISIBLE {
        let Some(&o) = list.get(top + slot) else {
            rows.push(row(Band::Plain, Vec::new()));
            continue;
        };
        let opt = &s.opts[o];
        let selected = top + slot == at;
        let label_tone = if selected { Tone::Heading } else { Tone::Text };
        let label = t(&format!("setting.{}.label", opt.def.key), opt.def.label);
        let mut spans = vec![span(LABEL_AT, label, label_tone)];
        match (&opt.env, s.menu.edit.filter(|_| selected)) {
            (Some((text, _)), _) => {
                spans.push(span(VALUE_AT, text.clone(), Tone::Fixed));
                spans.push(span(WHEN_AT, t("when.environment", "environment"), Tone::Fixed));
            }
            (None, Some(e)) => {
                spans.push(span(VALUE_AT, format!("< {} >", value_text(opt, pick(e))), Tone::Value));
                let (w, tone) = when_text(opt.when(s.live));
                spans.push(span(WHEN_AT, w, tone));
            }
            (None, None) => {
                spans.push(span(VALUE_AT, value_text(opt, opt.wanted), Tone::Value));
                let (w, tone) = when_text(opt.when(s.live));
                spans.push(span(WHEN_AT, w, tone));
            }
        }
        rows.push(row(
            if selected {
                Band::Selected
            } else {
                Band::Plain
            },
            spans,
        ));
    }
    rows.push(rule());
    let selected = list.get(at).map(|&o| &s.opts[o]);
    let mut about = selected.map_or_else(Vec::new, |o| {
        overlay::wrap(t(&format!("setting.{}.about", o.def.key), o.def.about), TEXT_WIDTH)
    });
    about.resize(ABOUT_ROWS, String::new());
    for line in about.into_iter().take(ABOUT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }
    let (effect, effect_tone, state_line) = match selected {
        Some(o) => match (&o.env, o.def.env) {
            (Some((text, _)), Some(var)) => (
                fill(
                    t("effect.fixedByEnv", "Fixed by {var}={text} in the environment; the file's value is not used."),
                    &[("var", &var), ("text", text)],
                ),
                Tone::Fixed,
                String::new(),
            ),
            _ => {
                let when = o.when(s.live);
                let tone = if matches!(when, When::Now | When::Reset) {
                    Tone::Now
                } else {
                    Tone::Later
                };
                let running = if o.wanted != o.running && !matches!(when, When::Now | When::Reset) {
                    fill(t("effect.thisRun", "This run: {value}."), &[("value", &value_text(o, o.running))])
                } else {
                    super::ours_status(o.def.target)
                };
                (effect_text(when), tone, running)
            }
        },
        None => (String::new(), Tone::Dim, String::new()),
    };
    let mut effect = overlay::wrap(&effect, TEXT_WIDTH);
    effect.resize(EFFECT_ROWS, String::new());
    for line in effect.into_iter().take(EFFECT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, effect_tone)]));
    }
    let line = s.menu.note.clone().unwrap_or(state_line);
    rows.push(row(Band::Plain, vec![span(1, line, Tone::Later)]));
    if s.manager.is_none() && selected.is_some_and(|o| o.def.target.in_block()) {
        let last = rows.len() - 1;
        rows[last] = row(
            Band::Plain,
            vec![span(
                1,
                t("status.noHooks", "No hooks for this build: the title's settings are not changed."),
                Tone::Fixed,
            )],
        );
    }
    rows.push(rule());
    let hints = if s.menu.edit.is_some() {
        t("hint.edit", "Left/Right choose   A/Enter set   B/Esc cancel")
    } else {
        t(
            "hint.settings",
            "Up/Down move   Left/Right page   A/Enter change   B/Esc close   F10 hide",
        )
    };
    rows.push(row(Band::Plain, vec![span(1, hints, Tone::Dim)]));
    overlay::show(Panel {
        columns: COLUMNS,
        rows,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_gpu::overlay::i18n::{Lang, fill, in_lang};

    /// The screen effects' help texts carry their warnings: each is shown whole in the
    /// panel's rows for it, and each label fits before the value's column.
    #[test]
    fn the_screen_effects_help_fits_the_panel() {
        for key in ["depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze"] {
            let def = larp_game::settings::SETTINGS.iter().find(|s| s.key == key).expect(key);
            let about = overlay::wrap(def.about, TEXT_WIDTH);
            assert!(about.len() <= ABOUT_ROWS, "{key}: {about:?}");
            assert!(def.about.starts_with("Experimental"), "{key}");
            assert!(overlay::columns(def.label) < VALUE_AT - LABEL_AT, "{key}");
        }
    }

    /// In every language the settings' labels fit before the value's
    /// column, and the Chinese descriptions are shown whole.
    #[test]
    fn the_translated_settings_fit_the_panel() {
        for def in larp_game::settings::SETTINGS.iter().filter(|s| !s.at_launch()) {
            for lang in [Lang::En, Lang::ZhCn, Lang::ZhTw] {
                let label = in_lang(lang, &format!("setting.{}.label", def.key), def.label);
                assert!(overlay::columns_in(lang, label) < VALUE_AT - LABEL_AT, "{lang:?} {}: {label}", def.key);
                if lang == Lang::En {
                    continue;
                }
                for part in ["label", "about"] {
                    let key = format!("setting.{}.{part}", def.key);
                    assert!(!in_lang(lang, &key, "").is_empty(), "{lang:?}: missing {key}");
                }
                let about = in_lang(lang, &format!("setting.{}.about", def.key), def.about);
                let lines = overlay::wrap_in(lang, about, TEXT_WIDTH);
                assert!(lines.len() <= ABOUT_ROWS, "{lang:?} {}: {lines:?}", def.key);
            }
        }
    }

    /// Every translated text of the menu fits where it is shown: a
    /// setting's value in the value's column, its timing in the timing
    /// column, and a hint or a state line in the panel's width.
    #[test]
    fn the_translated_texts_fit_where_they_are_shown() {
        // The texts of the timing and value columns, and the lines that
        // are shown as they are (the others are cut or wrapped to fit).
        const TIMING: &[&str] = &[
            "when.now",
            "when.nowResets",
            "when.nextStart",
            "when.environment",
            "when.rebind",
            "when.listening",
        ];
        const VALUES: &[&str] = &["bind.off", "bind.unbound", "control.listening", "control.reset.value"];
        const LINES: &[&str] = &[
            "menu.page.picture.about",
            "menu.page.untested.about",
            "menu.controls.about",
            "hint.settings",
            "hint.edit",
            "hint.controls",
            "hint.rebind",
            "note.rebindCancelled",
            "note.mnkInactive",
            "status.noHooks",
            "status.inactive",
        ];
        for lang in [Lang::ZhCn, Lang::ZhTw] {
            // A text of a key that must be translated, in `columns`.
            let fits = |key: &str, columns: u16| {
                let text = in_lang(lang, key, "");
                assert!(!text.is_empty(), "{lang:?} {key} is not translated");
                assert!(overlay::columns_in(lang, text) <= columns, "{lang:?} {key}: {text}");
            };
            // A text in `columns`, English if it has no translation.
            let holds = |key: &str, english: &str, columns: u16| {
                let text = in_lang(lang, key, english);
                assert!(overlay::columns_in(lang, text) <= columns, "{lang:?} {key}: {text}");
            };
            // An effect line, in its two rows.
            let rows = |key: &str, text: &str| {
                let lines = overlay::wrap_in(lang, text, TEXT_WIDTH);
                assert!(lines.len() <= EFFECT_ROWS, "{lang:?} {key}: {lines:?}");
            };
            for &key in TIMING {
                fits(key, WHEN_AT - VALUE_AT);
            }
            for &key in VALUES {
                fits(key, WHEN_AT - VALUE_AT);
            }
            for &key in LINES {
                fits(key, COLUMNS - 2);
            }
            // The title bar: its title, then its three page names from
            // column 42 on, each in a bracket or a space on either side.
            fits("menu.title", 40);
            let names: u16 = ["menu.page.picture", "menu.page.untested", "menu.page.controls"]
                .iter()
                .map(|key| overlay::columns_in(lang, in_lang(lang, key, "")) + 3)
                .sum();
            assert!(names <= COLUMNS - 42, "{lang:?} title bar: {names} columns");
            for def in larp_game::settings::SETTINGS.iter().filter(|s| !s.at_launch()) {
                let longest = def.choices.iter().map(|c| c.text).max_by_key(|text| text.len()).unwrap_or("");
                for choice in def.choices {
                    holds(&format!("choice.{}", choice.text), choice.text, WHEN_AT - VALUE_AT);
                    let value = in_lang(lang, &format!("choice.{}", choice.text), choice.text);
                    rows("effect.thisRun", &fill(in_lang(lang, "effect.thisRun", ""), &[("value", &value)]));
                }
                holds("choice.autoHold", "auto (1.5s)", WHEN_AT - VALUE_AT);
                if let Some(ours) = def.target.layer_default() {
                    let value = in_lang(lang, &format!("choice.{ours}"), ours);
                    let text = fill(in_lang(lang, "choice.defaultWith", ""), &[("ours", &value)]);
                    assert!(overlay::columns_in(lang, &text) <= WHEN_AT - VALUE_AT, "{lang:?} {}: {text}", def.key);
                }
                if let larp_game::settings::When::Start(why) = def.when {
                    let why = in_lang(lang, &format!("why.{why}"), why);
                    rows("effect.nextStart", &fill(in_lang(lang, "effect.nextStart", ""), &[("why", &why)]));
                }
                if let Some(var) = def.env {
                    let text = in_lang(lang, &format!("choice.{longest}"), longest);
                    rows("effect.fixedByEnv", &fill(in_lang(lang, "effect.fixedByEnv", ""), &[("var", &var), ("text", &text)]));
                }
            }
            for mode in mnk::SprintMode::ALL {
                holds(&format!("choice.{}", mode.as_str()), mode.as_str(), WHEN_AT - VALUE_AT);
            }
            for mode in mnk::PromptMode::ALL {
                holds(&format!("choice.{}", mode.as_str()), mode.as_str(), WHEN_AT - VALUE_AT);
            }
            for key in ["effect.now", "effect.reset", "effect.rebind", "effect.controls"] {
                rows(key, in_lang(lang, key, ""));
            }
            // A control's keys are what its value column shows until it
            // is rebound.
            for m in mnk::CONTROLS {
                let keys = keybind_default(&m);
                assert!(overlay::columns_in(lang, &keys) <= WHEN_AT - VALUE_AT, "{lang:?} {}: {keys}", m.key);
                let text = fill(in_lang(lang, "effect.bind", ""), &[("default", &keys)]);
                rows("effect.bind", &text);
            }
        }
    }

    /// The same of the controls page: its labels fit, and its Chinese
    /// descriptions are shown whole.
    #[test]
    fn the_translated_controls_fit_the_panel() {
        for m in mnk::CONTROLS {
            for lang in [Lang::ZhCn, Lang::ZhTw] {
                let label = in_lang(lang, &format!("keybind.{}.label", m.key), m.label);
                assert!(overlay::columns_in(lang, label) < VALUE_AT - LABEL_AT, "{lang:?} {label}");
                let about = in_lang(lang, &format!("keybind.{}.about", m.key), m.about);
                let lines = overlay::wrap_in(lang, about, TEXT_WIDTH);
                assert!(lines.len() <= ABOUT_ROWS, "{lang:?} {label}: {lines:?}");
            }
        }
    }
}
