//! The settings menu over the game: toggled with F10, driven by a pad's
//! d-pad or left stick, A and B and the shoulders, or by the keyboard's
//! arrows, Enter, Escape, Tab and the page keys (`crate::modules::gameinput`
//! gives the buttons held at each of its polls). While it is open, and
//! until everything is let go after it closes, the title is given no pad
//! or keyboard input. Drawn by `larp_gpu::overlay`.

use std::time::{Duration, Instant};

use larp_game::settings::{Page, Target, When};
use larp_gpu::overlay::{self, Band, Panel, Row, Span, Tone};

use crate::modules::gameinput::mnk;
use crate::vehicle::AutoCenterMode;

use super::menu_look::{self, Row as SpecRow, Section as SpecSection, Tab as SpecTab};
use super::{Pick, QUEUED, State, file, save, state};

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
/// M switches the menu's look (classic panel / painted) while it is open.
pub const LOOK: u32 = 0x400;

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

const PAGES: [Page; 2] = [Page::Picture, Page::Untested];
const CONTROLS_PAGE: usize = 2;
const PAGE_COUNT: usize = 3;

/// The look's own rows at the bottom of the Display tab's Menu section:
/// "Background transparency" then "Menu style" (`ensure_look_rows` puts
/// the built-in rows on top; the fork's "Menu style" row is the section's
/// last). With a single theme there is no "Theme" row between them.
const LOOK_ROWS: usize = 2;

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
            .or_else(|| {
                raw_vks
                    .iter()
                    .copied()
                    .find(|&vk| vk != 0 && !is_modifier(vk))
            })
            .or_else(|| raw_vks.iter().copied().find(|&vk| vk != 0));
        if let Some(vk) = key_vk {
            mnk::set_capturing_rebind(false);
            if vk == 0x79
            /* VK_F10 */
            {
                close(s);
                s.menu.held = held;
                return true;
            }
            s.menu.rebind = None;
            s.menu.rebind_swallow = true;
            let meta = mnk::CONTROLS[rb.control_idx];
            if vk == 0x1B
            /* Esc */
            {
                s.menu.note = Some("Rebind cancelled.".to_owned());
            } else if vk == 0x2E
            /* Delete */
            {
                s.menu.note = Some(match mnk::set_binding(meta.key, None) {
                    Ok(path) => format!(
                        "Cleared {} (saved {}).",
                        meta.label,
                        path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Cleared {}, could not save ({e}).", meta.label),
                });
            } else {
                let name = mnk::vk_name(vk);
                s.menu.note = Some(match mnk::set_binding(meta.key, Some(vk)) {
                    Ok(path) => format!(
                        "Bound {} -> {name} ({}).",
                        meta.label,
                        path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Could not bind {} -> {name} ({e}).", meta.label),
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
        && let Some(o) = s
            .opts
            .iter()
            .position(|o| o.def.target == Target::FirstPerson)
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
    if pressed & LOOK != 0 {
        menu_look::toggle();
        let _ = menu_look::save(&s.path.with_file_name("menu_style.ini"));
        show(s);
    }
    let now = Instant::now();
    let mut act = pressed & !LOOK;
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
        if menu_look::active() {
            act_on_look(s, act);
        } else {
            act_on(s, act);
        }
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
    let _ = menu_look::save(&s.path.with_file_name("menu_style.ini"));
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
            format!(
                "{:.3}",
                STICK_SENS_STEPS[idx.min(STICK_SENS_STEPS.len() - 1)]
            )
        }
        ControlRow::InvertY
        | ControlRow::KeyboardDriving
        | ControlRow::NativeActions
        | ControlRow::WheelWeaponSwitch => if idx != 0 { "on" } else { "off" }.to_owned(),
        ControlRow::SprintMode => mnk::SprintMode::ALL
            .get(idx)
            .copied()
            .unwrap_or_default()
            .as_str()
            .to_owned(),
        ControlRow::VehicleAutoCenter => match idx {
            0 => "off",
            1 => "auto (1.5s)",
            _ => "on",
        }
        .to_owned(),
        ControlRow::PromptStyle => mnk::PromptMode::ALL
            .get(idx)
            .copied()
            .unwrap_or_default()
            .as_str()
            .to_owned(),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => String::new(),
    }
}

fn apply_control_choice(s: &mut State, row: ControlRow, idx: usize) {
    let file_label = |p: &std::path::Path| {
        p.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("bindings.ini")
            .to_owned()
    };
    let res = match row {
        ControlRow::AimSensitivity => {
            let v = AIM_SENS_STEPS[idx.min(AIM_SENS_STEPS.len() - 1)];
            mnk::set_aim_sensitivity(v)
                .map(|p| format!("AimSensitivity -> {v:.4} ({})", file_label(&p)))
        }
        ControlRow::StickSensitivity => {
            let v = STICK_SENS_STEPS[idx.min(STICK_SENS_STEPS.len() - 1)];
            mnk::set_stick_sensitivity(v)
                .map(|p| format!("Sensitivity -> {v:.3} ({})", file_label(&p)))
        }
        ControlRow::InvertY => {
            let on = idx != 0;
            mnk::set_invert_y(on).map(|p| {
                format!(
                    "InvertY -> {} ({})",
                    if on { "on" } else { "off" },
                    file_label(&p)
                )
            })
        }
        ControlRow::SprintMode => {
            let mode = mnk::SprintMode::ALL.get(idx).copied().unwrap_or_default();
            mnk::set_sprint_mode(mode)
                .map(|p| format!("SprintMode -> {} ({})", mode.as_str(), file_label(&p)))
        }
        ControlRow::KeyboardDriving => {
            let on = idx != 0;
            mnk::set_keyboard_driving(on).map(|p| {
                format!(
                    "KeyboardDriving -> {} ({})",
                    if on { "on" } else { "off" },
                    file_label(&p)
                )
            })
        }
        ControlRow::VehicleAutoCenter => {
            let mode = match idx {
                0 => AutoCenterMode::Off,
                1 => AutoCenterMode::Auto,
                _ => AutoCenterMode::On,
            };
            mnk::set_vehicle_auto_center_mode(mode).map(|p| {
                format!(
                    "VehicleAutoCenter -> {} ({})",
                    mode.as_str(),
                    file_label(&p)
                )
            })
        }
        ControlRow::NativeActions => {
            let on = idx != 0;
            mnk::set_native_actions_enabled(on).map(|p| {
                format!(
                    "NativeActions -> {} ({})",
                    if on { "on" } else { "off" },
                    file_label(&p)
                )
            })
        }
        ControlRow::WheelWeaponSwitch => {
            let on = idx != 0;
            mnk::set_wheel_weapon_switch_enabled(on).map(|p| {
                format!(
                    "WheelWeaponSwitch -> {} ({})",
                    if on { "on" } else { "off" },
                    file_label(&p)
                )
            })
        }
        ControlRow::PromptStyle => {
            let mode = mnk::PromptMode::ALL.get(idx).copied().unwrap_or_default();
            mnk::set_prompt_mode(mode).map(|p| {
                format!(
                    "Prompts -> {} (next start, {})",
                    mode.as_str(),
                    file_label(&p)
                )
            })
        }
        ControlRow::Bind(_) | ControlRow::ResetDefaults => return,
    };
    s.menu.note = Some(match res {
        Ok(msg) => msg,
        Err(e) => format!("Could not save bindings.ini ({e})."),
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
                "Mouse & Keyboard inactive (check Enabled=1 or bindings.ini syntax).".to_owned(),
            );
            return;
        }
        match row {
            ControlRow::Bind(i) => {
                s.menu.rebind = Some(Rebind {
                    control_idx: i,
                    wait_release: true,
                });
                return;
            }
            ControlRow::ResetDefaults => {
                s.menu.note = Some(match mnk::reset_defaults() {
                    Ok(p) => format!(
                        "Reset controls to defaults ({}).",
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Could not reset bindings.ini ({e})."),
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
    // The Picture page's last row is the menu's own "Menu style" switch
    // (index `list.len()`); the other pages have none.
    let total = list.len() + usize::from(page == 0);
    let at = s.menu.cursor[page].min(total.saturating_sub(1));
    s.menu.note = None;
    if at >= list.len() {
        if act & UP != 0 {
            s.menu.cursor[page] = (at + total - 1) % total;
        } else if act & DOWN != 0 {
            s.menu.cursor[page] = (at + 1) % total;
        } else if act & (LEFT | PREV_PAGE) != 0 {
            s.menu.page = (page + PAGE_COUNT - 1) % PAGE_COUNT;
        } else if act & (RIGHT | NEXT_PAGE) != 0 {
            s.menu.page = (page + 1) % PAGE_COUNT;
        } else if act & CONFIRM != 0 {
            menu_look::set_active(!menu_look::active());
            let _ = menu_look::save(&look_ini(s));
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
        return;
    }
    let Some(&o) = list.get(at) else { return };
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
        s.menu.cursor[page] = (at + total - 1) % total;
    } else if act & DOWN != 0 {
        s.menu.cursor[page] = (at + 1) % total;
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (page + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (page + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        match s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
            Some(var) => {
                s.menu.note = Some(format!(
                    "Fixed by {var} in the environment: not changed here."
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

// ------------------------------------------------------------- painted look
//
// `menu_look` (the fork-agnostic Larpcity painted menu) draws the same
// menu state as spec data: the pages become tabs, the options and
// controls become rows, and the look's own rows ("Background
// transparency", "Menu style") sit at the bottom of the Display tab.
// While it is active `act_on_look` handles input with the painted
// look's semantics: LEFT/RIGHT step the row's value, the shoulders
// alone switch tabs.

/// The ini the look's choices persist to, beside `settings.ini`.
fn look_ini(s: &State) -> std::path::PathBuf {
    s.path.with_file_name("menu_style.ini")
}

/// A settings option as a spec row. `edit` is the chooser index while
/// this row is being edited (its value shows the tentative pick).
fn spec_opt(s: &State, o: usize, edit: Option<usize>) -> SpecRow {
    let opt = &s.opts[o];
    if let Some((text, _)) = &opt.env {
        let var = opt.def.env.unwrap_or("the environment");
        return SpecRow::choice(&opt.def.label, vec![text.clone()], 0)
            .help(
                &opt.def.label,
                &format!(
                    "{} Fixed by {var} in the environment; the file's value is not used.",
                    opt.def.about
                ),
            )
            .flags(true, false);
    }
    let n = opt.def.choices.len() + 1;
    let at = edit.unwrap_or_else(|| index(opt.wanted)).min(n - 1);
    let scale = matches!(opt.def.target, Target::UpscalerScale);
    let values = (0..n)
        .map(|i| {
            let p = pick(i);
            let text = opt.text(p);
            match (scale, scale_pick(opt, p)) {
                (true, Some(v)) => format!("{text} — {}", scale_detail(v)),
                _ => text,
            }
        })
        .collect();
    let pending = matches!(opt.when(s.live), When::Start(_));
    SpecRow::choice(&opt.def.label, values, at)
        .help(&opt.def.label, opt.def.about)
        .flags(false, pending)
}

/// A controls-page row as a spec row. Two-value switches draw as
/// switches; while a chooser is open on the row it is a plain choice so
/// the tentative pick shows. Bind rows explain the rebind flow and show
/// "[ Press key... ]" while listening.
fn spec_ctrl(s: &State, r: ControlRow, edit: Option<usize>) -> SpecRow {
    match r {
        ControlRow::Bind(i) => {
            let m = mnk::CONTROLS[i];
            let listening = s.menu.rebind.is_some_and(|rb| rb.control_idx == i);
            let value = if listening {
                "[ Press key... ]".to_owned()
            } else {
                mnk::format_binding(m.key)
            };
            let help = if listening {
                format!(
                    "{} Listening: press a key or Mouse1-5 to bind it — the same key keeps it, Esc cancels, Delete clears.",
                    m.about
                )
            } else {
                format!(
                    "{} Enter starts a rebind, then press a key or Mouse1-5 to set it — the same key keeps it, Esc cancels, Delete clears. Applies immediately to bindings.ini.",
                    m.about
                )
            };
            SpecRow::choice(m.label, vec![value], 0).help(m.label, &help)
        }
        ControlRow::ResetDefaults => SpecRow::choice(
            "Reset controls to defaults",
            vec!["press Enter".to_owned()],
            0,
        )
        .help(
            "Reset controls to defaults",
            "Restore all default Mouse & Keyboard settings and bindings in bindings.ini.",
        ),
        _ => {
            let (label, _, when, about) = control_row_view(r);
            let n = control_choice_count(r).max(1);
            let pending = when == "next start";
            let help = about;
            if edit.is_none() && n == 2 {
                return SpecRow::switch(label, control_current_idx(r) != 0)
                    .help(label, help)
                    .flags(false, pending);
            }
            let at = edit.unwrap_or_else(|| control_current_idx(r)).min(n - 1);
            let values = (0..n).map(|i| control_choice_text(r, i)).collect();
            SpecRow::choice(label, values, at)
                .help(label, help)
                .flags(false, pending)
        }
    }
}

/// The Untested page's section of a setting within its catch-all tab
/// (`menu_look::layout::untested_tab`'s groups: 0 Quality, 1 Shadows,
/// 2 Textures, 3 Water).
fn untested_sub(group: usize, key: &str) -> &'static str {
    match group {
        // Shadows: the ray-traced ones get their own section.
        1 if key.starts_with("rt_") || key == "bvh_quality" => "Ray tracing",
        1 => "Shadows",
        // Textures: the distance scales get their own section.
        2 if key.contains("lod") || key.contains("cull") => "Detail distance",
        2 => "Textures",
        // Water: volumetrics are their own section.
        3 if key.starts_with("volumetrics") => "Volumetrics",
        3 => "Water",
        // Quality: the rest, by flavour.
        _ if key.starts_with("tree")
            || key == "imposter_quality"
            || key == "vehicle_hd_count"
            || key == "deepsurface_quality"
            || key == "damage_models_enabled" =>
        {
            "World"
        }
        _ if key.starts_with("async_compute")
            || key.starts_with("transfer_queues")
            || key == "vrs_enabled"
            || key == "map_msaa" =>
        {
            "Features"
        }
        _ if key == "desired_fps" => "Frame rate",
        _ if key.contains("sharpen")
            || key.contains("ssro")
            || key == "alpha_transmission"
            || key.starts_with("lens_flares")
            || key == "pom_quality"
            || key == "tessellation" =>
        {
            "Image"
        }
        _ => "Quality",
    }
}

/// The catch-all tabs (`menu_look::layout::UNTESTED_TABS` order) that
/// have at least one of the Untested page's options, in tab order.
fn untested_groups(s: &State, list: &[usize]) -> Vec<usize> {
    (0..menu_look::layout::UNTESTED_TABS.len())
        .filter(|&g| {
            list.iter()
                .any(|&o| menu_look::layout::untested_tab(s.opts[o].def.key) == g)
        })
        .collect()
}

/// The painted tab the menu state is on: the Picture and Untested
/// pages show the tab holding the cursor's option (the look's own rows
/// count as the Display tab's), Controls is last.
fn painted_tab(s: &State) -> usize {
    let pic = picture_groups(s, &on_page(s, 0)).len();
    match s.menu.page {
        CONTROLS_PAGE => pic + untested_groups(s, &on_page(s, 1)).len(),
        0 => {
            let list = on_page(s, 0);
            let at = s.menu.cursor[0].min(list.len() + LOOK_ROWS - 1);
            if at >= list.len() {
                // The look's own rows live on the Display tab.
                return picture_groups(s, &list)
                    .iter()
                    .position(|&g| g == 0)
                    .unwrap_or(0);
            }
            let g = picture_tab(s.opts[list[at]].def.key);
            picture_groups(s, &list)
                .iter()
                .position(|&x| x == g)
                .unwrap_or(0)
        }
        _ => {
            let list = on_page(s, 1);
            let at = s.menu.cursor[1].min(list.len().saturating_sub(1));
            let g = list
                .get(at)
                .map(|&o| menu_look::layout::untested_tab(s.opts[o].def.key));
            pic + untested_groups(s, &list)
                .iter()
                .position(|&x| Some(x) == g)
                .unwrap_or(0)
        }
    }
}

/// The cursor's row index inside the painted tab (headings excluded):
/// only the rows of the cursor's own tab count.
fn look_cursor(s: &State) -> usize {
    match s.menu.page {
        CONTROLS_PAGE => s.menu.cursor[CONTROLS_PAGE],
        0 => {
            let list = on_page(s, 0);
            let at = s.menu.cursor[0].min(list.len() + LOOK_ROWS - 1);
            if at >= list.len() {
                // The look's rows sit after the Display tab's options.
                let own = list
                    .iter()
                    .filter(|&&o| picture_tab(s.opts[o].def.key) == 0)
                    .count();
                own + (at - list.len())
            } else {
                let g = picture_tab(s.opts[list[at]].def.key);
                list.iter()
                    .take(at)
                    .filter(|&&o| picture_tab(s.opts[o].def.key) == g)
                    .count()
            }
        }
        _ => {
            let list = on_page(s, 1);
            let at = s.menu.cursor[1].min(list.len().saturating_sub(1));
            let Some(&o) = list.get(at) else { return 0 };
            let g = menu_look::layout::untested_tab(s.opts[o].def.key);
            list.iter()
                .take(at)
                .filter(|&&oo| menu_look::layout::untested_tab(s.opts[oo].def.key) == g)
                .count()
        }
    }
}

/// Switches the painted tab by `delta` (-1/+1, wrapping): the Picture
/// and Untested tabs put the cursor on their first row, Controls maps
/// to its page.
fn look_page(s: &mut State, delta: isize) {
    let pic = picture_groups(s, &on_page(s, 0));
    let unt = untested_groups(s, &on_page(s, 1));
    let n = pic.len() + unt.len() + 1;
    let next = (painted_tab(s) as isize + delta).rem_euclid(n as isize) as usize;
    if next < pic.len() {
        s.menu.page = 0;
        let g = pic[next];
        let list = on_page(s, 0);
        if let Some(pos) = list
            .iter()
            .position(|&o| picture_tab(s.opts[o].def.key) == g)
        {
            s.menu.cursor[0] = pos;
        }
    } else if next < pic.len() + unt.len() {
        s.menu.page = 1;
        let g = unt[next - pic.len()];
        let list = on_page(s, 1);
        if let Some(pos) = list
            .iter()
            .position(|&o| menu_look::layout::untested_tab(s.opts[o].def.key) == g)
        {
            s.menu.cursor[1] = pos;
        }
    } else {
        s.menu.page = CONTROLS_PAGE;
    }
}

/// The Picture page's catch-all tabs, in order — larpcity's tested
/// settings split the same way (Display keeps the output rows and the
/// look's own Menu section).
const PICTURE_TABS: [&str; 5] = ["Display", "Upscaling", "Frames", "Effects", "World"];

/// Which Picture-page tab a setting key belongs to.
fn picture_tab(key: &str) -> usize {
    if key.starts_with("upscaler")
        || matches!(
            key,
            "ray_reconstruction" | "scaling_mode" | "taa" | "texture_detail"
        )
    {
        1
    } else if key.starts_with("frame_gen")
        || matches!(key, "frame_generator" | "reflex")
        || key.starts_with("motion_blur")
    {
        2
    } else if matches!(
        key,
        "depth_of_field" | "vignette" | "aim_vignette" | "dark_edges" | "heat_haze"
    ) {
        3
    } else if matches!(key, "draw_scale" | "crowd_density" | "traffic_density") {
        4
    } else {
        0
    }
}

/// The Picture-page tabs that have at least one option, in tab order.
fn picture_groups(s: &State, list: &[usize]) -> Vec<usize> {
    (0..PICTURE_TABS.len())
        .filter(|&g| list.iter().any(|&o| picture_tab(s.opts[o].def.key) == g))
        .collect()
}

/// A setting's section inside its Picture-page tab.
fn picture_sub(group: usize, key: &str) -> &'static str {
    match group {
        1 => {
            if key.starts_with("upscaler") {
                "Upscaler"
            } else if key == "ray_reconstruction" {
                "Ray Reconstruction"
            } else {
                "Detail"
            }
        }
        2 => {
            if key.starts_with("frame_gen") || key == "frame_generator" {
                "Generation"
            } else if key == "reflex" {
                "Latency"
            } else {
                "Blur"
            }
        }
        3 => "Effects",
        4 => "World",
        _ => {
            if key == "first_person" {
                "Camera"
            } else if key == "gamma" {
                "Image"
            } else {
                "Output"
            }
        }
    }
}

/// The Picture page as spec tabs: its options split into the tabs of
/// [`PICTURE_TABS`] (only the non-empty ones), the Display tab's Menu
/// section last with the "Menu style" row (`ensure_look_rows` adds the
/// built-in rows above it).
fn picture_tabs(s: &State) -> Vec<SpecTab> {
    let list = on_page(s, 0);
    let cursor = s.menu.cursor[0];
    picture_groups(s, &list)
        .into_iter()
        .map(|g| {
            // (section title, its rows) in first-appearance order.
            let mut sections: Vec<(&'static str, Vec<SpecRow>)> = Vec::new();
            for (pos, &o) in list.iter().enumerate() {
                if picture_tab(s.opts[o].def.key) != g {
                    continue;
                }
                let name = picture_sub(g, s.opts[o].def.key);
                let edit = s.menu.edit.filter(|_| pos == cursor);
                let row = spec_opt(s, o, edit);
                match sections.iter_mut().find(|(t, _)| *t == name) {
                    Some((_, rows)) => rows.push(row),
                    None => sections.push((name, vec![row])),
                }
            }
            if g == 0 {
                sections.push((
                    "Menu",
                    vec![
                        SpecRow::choice(
                            "Menu style",
                            vec!["Classic".to_owned(), "Larpcity".to_owned()],
                            usize::from(menu_look::active()),
                        )
                        .help(
                            "Menu style",
                            "The fork's own menu, or the Larpcity painted look. Takes effect at once.",
                        ),
                    ],
                ));
            }
            SpecTab {
                name: PICTURE_TABS[g].to_owned(),
                sections: sections
                    .into_iter()
                    .map(|(title, rows)| SpecSection {
                        title: title.to_owned(),
                        rows,
                    })
                    .collect(),
            }
        })
        .collect()
}

/// The Untested page as spec tabs: its options split into larpcity's
/// four catch-all tabs by `menu_look::layout::untested_tab` (only the
/// non-empty ones), sections guessed per tab by [`untested_sub`].
fn untested_tabs(s: &State) -> Vec<SpecTab> {
    let list = on_page(s, 1);
    let cursor = s.menu.cursor[1];
    untested_groups(s, &list)
        .into_iter()
        .map(|g| {
            let mut sections: Vec<(&'static str, Vec<SpecRow>)> = Vec::new();
            for (pos, &o) in list.iter().enumerate() {
                if menu_look::layout::untested_tab(s.opts[o].def.key) != g {
                    continue;
                }
                let name = untested_sub(g, s.opts[o].def.key);
                let edit = s.menu.edit.filter(|_| pos == cursor);
                let row = spec_opt(s, o, edit);
                match sections.iter_mut().find(|(t, _)| *t == name) {
                    Some((_, rows)) => rows.push(row),
                    None => sections.push((name, vec![row])),
                }
            }
            SpecTab {
                name: menu_look::layout::UNTESTED_TABS[g].to_owned(),
                sections: sections
                    .into_iter()
                    .map(|(title, rows)| SpecSection {
                        title: title.to_owned(),
                        rows,
                    })
                    .collect(),
            }
        })
        .collect()
}

/// The Controls page as a spec tab: the nine options, the binds, then
/// "Reset controls to defaults" — the same order `control_rows` has, so
/// the cursor maps one to one.
fn controls_tab(s: &State) -> SpecTab {
    let cursor = s.menu.cursor[CONTROLS_PAGE];
    let list = control_rows();
    let mut sections: Vec<(&'static str, Vec<SpecRow>)> = vec![
        ("Controls", Vec::new()),
        ("Bindings", Vec::new()),
        ("Defaults", Vec::new()),
    ];
    for (i, &r) in list.iter().enumerate() {
        let edit = s.menu.edit.filter(|_| i == cursor);
        let row = spec_ctrl(s, r, edit);
        let at = match r {
            ControlRow::Bind(_) => 1,
            ControlRow::ResetDefaults => 2,
            _ => 0,
        };
        sections[at].1.push(row);
    }
    SpecTab {
        name: "Controls".to_owned(),
        sections: sections
            .into_iter()
            .map(|(title, rows)| SpecSection {
                title: title.to_owned(),
                rows,
            })
            .collect(),
    }
}

/// The spec's tabs for the menu as it stands: the Picture page's tabs,
/// the Untested page's catch-all tabs, Controls.
fn spec_tabs(s: &State) -> Vec<SpecTab> {
    let mut tabs = picture_tabs(s);
    tabs.extend(untested_tabs(s));
    tabs.push(controls_tab(s));
    tabs
}

/// Rows the cursor can be on for settings page `page` (options, plus the
/// look's own rows on the Display tab) or the Controls page.
fn rows_on(s: &State, page: usize) -> usize {
    if page == CONTROLS_PAGE {
        control_rows().len()
    } else {
        on_page(s, page).len() + usize::from(page == 0) * LOOK_ROWS
    }
}

/// Keeps the classic panel's scroll window on the cursor (the painted
/// look scrolls on its own; this is for the fallback).
fn scroll_top(s: &mut State, page: usize) {
    let total = rows_on(s, page);
    if total == 0 {
        return;
    }
    let at = s.menu.cursor[page].min(total - 1);
    let top = &mut s.menu.top[page];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
}

/// The value list under the help pane for the picked row — always on,
/// not only while a chooser is open; `choosing` marks the tentative
/// pick while `edit` is open.
fn look_choices(s: &State) -> (Vec<(String, bool)>, Option<usize>) {
    let page = s.menu.page;
    if page == CONTROLS_PAGE {
        let list = control_rows();
        let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
        let Some(&r) = list.get(at) else {
            return (Vec::new(), None);
        };
        let n = control_choice_count(r).max(1);
        let cur = control_current_idx(r);
        let options = (0..n)
            .map(|i| (control_choice_text(r, i), i == cur))
            .collect();
        return (options, s.menu.edit.map(|e| e.min(n - 1)));
    }
    let list = on_page(s, page);
    let total = rows_on(s, page);
    let at = s.menu.cursor[page].min(total.saturating_sub(1));
    if at >= list.len() {
        // The look's own rows at the Display tab's end.
        return if at == list.len() {
            let cur = menu_look::style::see_index();
            (
                menu_look::BACKGROUND_VALUES
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (v.to_string(), i == cur))
                    .collect(),
                None,
            )
        } else {
            let cur = usize::from(menu_look::active());
            (
                vec![
                    ("Classic".to_owned(), cur == 0),
                    ("Larpcity".to_owned(), cur == 1),
                ],
                None,
            )
        };
    }
    let Some(&o) = list.get(at) else {
        return (Vec::new(), None);
    };
    let opt = &s.opts[o];
    if let Some((text, _)) = &opt.env {
        return (vec![(text.clone(), true)], None);
    }
    let n = opt.def.choices.len() + 1;
    let cur = index(opt.wanted);
    let scale = matches!(opt.def.target, Target::UpscalerScale);
    let options = (0..n)
        .map(|i| {
            let p = pick(i);
            let mut text = opt.text(p);
            if scale && let Some(v) = scale_pick(opt, p) {
                text = format!("{text} — {}", scale_detail(v));
            }
            (text, i == cur)
        })
        .collect();
    (options, s.menu.edit.map(|e| e.min(n - 1)))
}

/// The render-scale fraction a pick of an upscaler-mode row stands for:
/// the choice's value, or the title's own for the `None` ("title") pick.
fn scale_pick(opt: &super::Opt, p: Pick) -> Option<f64> {
    match p {
        Some(i) => Some(opt.def.choices[i].value),
        None => opt.title,
    }
}

/// "66.7% (1280x720)" for an upscaler-mode render-scale fraction at the
/// run's output size, snapped to the title's 16-pixel granularity.
fn scale_detail(v: f64) -> String {
    let pct = v * 100.0;
    let pct = if (pct - pct.round()).abs() < 0.05 {
        format!("{}%", pct.round() as i64)
    } else {
        format!("{pct:.1}%")
    };
    let (w, h) = super::run_output();
    if w == 0 || h == 0 {
        return pct;
    }
    let snap = |x: f64| ((x / 16.0).round() * 16.0) as u32;
    format!(
        "{pct} ({}x{})",
        snap(v * f64::from(w)),
        snap(v * f64::from(h))
    )
}

/// The notes under the picked row's value list — larpcity's layout:
/// the accent when-word on the left, the running state on the right.
fn look_notes(s: &State) -> Vec<String> {
    let page = s.menu.page;
    if page == CONTROLS_PAGE {
        let list = control_rows();
        let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
        let Some(&r) = list.get(at) else {
            return Vec::new();
        };
        let (_, _, when, _) = control_row_view(r);
        return match when {
            "rebind" => vec![
                "On confirm\tPress a key or Mouse1-5 to bind; applies immediately to bindings.ini."
                    .to_owned(),
            ],
            "now" => vec![
                "Takes effect at once.\tApplies immediately and saves to bindings.ini.".to_owned(),
            ],
            _ => vec!["Takes effect at the next start.\tSaved to bindings.ini.".to_owned()],
        };
    }
    let list = on_page(s, page);
    let total = rows_on(s, page);
    if total == 0 {
        return Vec::new();
    }
    let at = s.menu.cursor[page].min(total - 1);
    if at >= list.len() {
        // The look's own rows apply at once.
        return vec!["\tTakes effect at once.".to_owned()];
    }
    let opt = &s.opts[list[at]];
    if let Some((text, _)) = &opt.env {
        let var = opt.def.env.unwrap_or("the environment");
        return vec![format!(
            "Fixed by {var}={text} in the environment; the file's value is not used."
        )];
    }
    let mut notes = Vec::new();
    if matches!(opt.def.target, Target::UpscalerScale) {
        let (w, h) = super::run_output();
        if w > 0 && h > 0 {
            notes.push(format!("Output: {w}x{h}"));
        }
    }
    let when = opt.when(s.live);
    let soon = matches!(when, When::Now | When::Reset);
    let running = if opt.wanted != opt.running && !soon {
        format!("This run: {}.", opt.text(opt.running))
    } else {
        String::new()
    };
    let label = match when {
        When::Now => "Takes effect at once.".to_owned(),
        When::Reset => "Takes effect at the title's frame reset.".to_owned(),
        When::Start(why) => format!("Takes effect at the next start ({why})."),
    };
    notes.push(format!("{label}\t{running}"));
    notes
}

/// The foot's note: the menu's own note, else the Controls page's file
/// status (as the classic panel's last line shows).
fn foot_status(s: &State) -> Option<String> {
    if s.menu.page == CONTROLS_PAGE {
        return Some(match mnk::bindings_path() {
            Some(p) => format!("File: {}", p.display()),
            None => {
                "Inactive: Mouse & Keyboard disabled (LARP_MNK=0, Enabled=0, or invalid bindings.ini)."
                    .to_owned()
            }
        });
    }
    None
}

/// The painted look's `View` for the menu as it stands.
fn look_view(s: &State) -> menu_look::View {
    let mut tabs = spec_tabs(s);
    menu_look::ensure_look_rows(&mut tabs);
    let (options, choosing) = look_choices(s);
    let foot = s.menu.note.clone().or_else(|| foot_status(s));
    // Foot-button glyphs follow the device of the last input.
    let pad = matches!(
        crate::modules::gameinput::last_input(),
        Some(crate::modules::gameinput::LastInput::Pad)
            | Some(crate::modules::gameinput::LastInput::PlayStationPad)
    );
    let mut view = menu_look::build(
        "Vodka",
        &tabs,
        painted_tab(s),
        look_cursor(s),
        &options,
        choosing,
        look_notes(s),
        foot,
        pad,
        false,
        0,
        1.0,
    );
    // Vodka's foot: no reset-all/reset bindings — TAB, SELECT, BACK only
    // (empty words are skipped by the painter).
    view.words.buttons = [
        (String::new(), 'Y'),
        (String::new(), 'X'),
        ("TAB".into(), 'T'),
        ("SELECT".into(), 'A'),
        ("BACK".into(), 'B'),
    ];
    view
}

/// A look row on the Display tab was activated: 0 "Background
/// transparency" (the built-in row), 1 "Menu style".
fn look_row_activated(s: &mut State, which: usize) {
    if which == 0 {
        menu_look::row_activated(menu_look::BACKGROUND_ROW_LABEL);
    } else {
        menu_look::set_active(!menu_look::active());
    }
    let _ = menu_look::save(&look_ini(s));
}

/// The painted look's share of `act_on` on the settings pages:
/// LEFT/RIGHT step the row's value, the shoulders alone switch tabs, and
/// the look's own rows at the list's end answer too.
fn act_on_look(s: &mut State, act: u32) {
    let page = s.menu.page;
    if page == CONTROLS_PAGE {
        act_on_controls_look(s, act);
        return;
    }
    let list = on_page(s, page);
    let total = rows_on(s, page);
    if total == 0 {
        return;
    }
    let at = s.menu.cursor[page].min(total - 1);
    // The painted tab shows only the cursor's own tab's rows: UP/DOWN
    // step within them (the Display tab's two look rows count too).
    let members: Vec<usize> = match page {
        0 => {
            let g = if at >= list.len() {
                0
            } else {
                picture_tab(s.opts[list[at]].def.key)
            };
            let mut m: Vec<usize> = list
                .iter()
                .enumerate()
                .filter(|&(_, o)| picture_tab(s.opts[*o].def.key) == g)
                .map(|(i, _)| i)
                .collect();
            if g == 0 {
                m.push(list.len());
                m.push(list.len() + 1);
            }
            m
        }
        1 => {
            let g = list
                .get(at)
                .map(|&o| menu_look::layout::untested_tab(s.opts[o].def.key));
            list.iter()
                .enumerate()
                .filter(|&(_, o)| Some(menu_look::layout::untested_tab(s.opts[*o].def.key)) == g)
                .map(|(i, _)| i)
                .collect()
        }
        _ => Vec::new(),
    };
    s.menu.note = None;

    if let Some(e) = s.menu.edit {
        if at < list.len() {
            let o = list[at];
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
        } else {
            s.menu.edit = None;
        }
        scroll_top(s, page);
        return;
    }

    if act & (UP | DOWN) != 0 {
        if !members.is_empty() {
            let rank = members.iter().position(|&p| p == at).unwrap_or(0);
            let next = if act & UP != 0 {
                (rank + members.len() - 1) % members.len()
            } else {
                (rank + 1) % members.len()
            };
            s.menu.cursor[page] = members[next];
        } else {
            s.menu.cursor[page] = if act & UP != 0 {
                (at + total - 1) % total
            } else {
                (at + 1) % total
            };
        }
    } else if act & PREV_PAGE != 0 {
        look_page(s, -1);
    } else if act & NEXT_PAGE != 0 {
        look_page(s, 1);
    } else if at >= list.len() {
        if act & (LEFT | RIGHT | CONFIRM) != 0 {
            look_row_activated(s, at - list.len());
        } else if act & BACK != 0 {
            close(s);
            return;
        }
    } else {
        let o = list[at];
        let opt = &s.opts[o];
        let locked = opt.env.is_some();
        if act & CONFIRM != 0 {
            if locked {
                s.menu.note = Some(format!(
                    "Fixed by {} in the environment: not changed here.",
                    opt.def.env.unwrap_or_default()
                ));
            } else {
                s.menu.edit = Some(index(opt.wanted));
            }
        } else if act & (LEFT | RIGHT) != 0 {
            if locked {
                s.menu.note = Some(format!(
                    "Fixed by {} in the environment: not changed here.",
                    opt.def.env.unwrap_or_default()
                ));
            } else {
                let def = opt.def;
                let n = def.choices.len() + 1;
                let cur = index(opt.wanted);
                let step = if act & LEFT != 0 { n - 1 } else { 1 };
                let next = step_choice(def, cur, step, n);
                if next != cur {
                    change(s, o, pick(next));
                }
            }
        } else if act & BACK != 0 {
            close(s);
            return;
        }
    }
    scroll_top(s, s.menu.page);
}

/// The painted look's share of `act_on_controls`: as the classic one,
/// but LEFT/RIGHT step the row's value and only the shoulders switch
/// tabs.
fn act_on_controls_look(s: &mut State, act: u32) {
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
        scroll_top(s, CONTROLS_PAGE);
        return;
    }

    if act & UP != 0 {
        s.menu.cursor[CONTROLS_PAGE] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[CONTROLS_PAGE] = (at + 1) % list.len();
    } else if act & PREV_PAGE != 0 {
        s.menu.page = (s.menu.page + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & NEXT_PAGE != 0 {
        s.menu.page = (s.menu.page + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        if !mnk::enabled() {
            s.menu.note = Some(
                "Mouse & Keyboard inactive (check Enabled=1 or bindings.ini syntax).".to_owned(),
            );
            scroll_top(s, CONTROLS_PAGE);
            return;
        }
        match row {
            ControlRow::Bind(i) => {
                s.menu.rebind = Some(Rebind {
                    control_idx: i,
                    wait_release: true,
                });
                return;
            }
            ControlRow::ResetDefaults => {
                s.menu.note = Some(match mnk::reset_defaults() {
                    Ok(p) => format!(
                        "Reset controls to defaults ({}).",
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Could not reset bindings.ini ({e})."),
                });
            }
            _ => s.menu.edit = Some(control_current_idx(row)),
        }
    } else if act & (LEFT | RIGHT) != 0 {
        let n = control_choice_count(row);
        if n > 1 {
            let cur = control_current_idx(row);
            let step = if act & LEFT != 0 { n - 1 } else { 1 };
            apply_control_choice(s, row, (cur + step) % n);
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }
    scroll_top(s, CONTROLS_PAGE);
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
            if w == When::Now {
                "at once, by the layer"
            } else {
                "at the title's frame reset, which the layer asks for"
            }
            .to_owned()
        }
        w @ (When::Now | When::Reset) => {
            opt.queued = Some(to);
            QUEUED.store(true, std::sync::atomic::Ordering::Release);
            if w == When::Now {
                "at once"
            } else {
                "at once, by the title's frame reset"
            }
            .to_owned()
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

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("one line at least");
        if !line.is_empty() && line.len() + 1 + word.len() > width {
            lines.push(word.to_owned());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span {
        column,
        text: text.into(),
        tone,
    }
}

fn row(band: Band, spans: Vec<Span>) -> Row {
    Row { band, spans }
}

fn rule() -> Row {
    row(Band::Rule, Vec::new())
}

fn when_text(when: When) -> (&'static str, Tone) {
    match when {
        When::Now => ("now", Tone::Now),
        When::Reset => ("now, resets", Tone::Now),
        When::Start(_) => ("next start", Tone::Later),
    }
}

fn title_bar(page: usize) -> Row {
    let mut title = vec![span(1, "Settings", Tone::Heading)];
    let mut column = 42;
    for (i, name) in ["Picture", "Untested", "Controls"].iter().enumerate() {
        let tone = if i == page { Tone::Value } else { Tone::Dim };
        let text = if i == page {
            format!("[{name}]")
        } else {
            format!(" {name} ")
        };
        let width = text.len() as u16 + 1;
        title.push(span(column, text, tone));
        column += width;
    }
    row(Band::Title, title)
}

fn control_row_view(r: ControlRow) -> (&'static str, String, &'static str, &'static str) {
    match r {
        ControlRow::AimSensitivity => (
            "Aim sensitivity",
            format!("{:.4}", mnk::aim_sensitivity()),
            "now",
            "1:1 native mouse sensitivity (rad/count). Hotkeys: [ / ] adjust live.",
        ),
        ControlRow::StickSensitivity => (
            "Stick sensitivity",
            format!("{:.3}", mnk::stick_sensitivity()),
            "now",
            "Mouse-to-right-stick speed (used on weapon wheel and Alt RightStickMouse).",
        ),
        ControlRow::InvertY => (
            "Invert Y",
            if mnk::invert_y() { "on" } else { "off" }.to_owned(),
            "now",
            "Invert vertical 1:1 mouse aiming.",
        ),
        ControlRow::SprintMode => (
            "Sprint mode",
            mnk::sprint_mode().as_str().to_owned(),
            "now",
            "Optional Auto-Sprint mode: tap (auto-tap A), holda (hold A), click/hold (LS for Standard FPS).",
        ),
        ControlRow::KeyboardDriving => (
            "Keyboard driving",
            if mnk::keyboard_driving_setting() {
                "on"
            } else {
                "off"
            }
            .to_owned(),
            "now",
            "W/S gas/brake, Shift/Ctrl lean, Space handbrake (boats keep jump), Q/E aircraft yaw. F5 toggles.",
        ),
        ControlRow::VehicleAutoCenter => (
            "Vehicle auto-center",
            match mnk::vehicle_auto_center_mode() {
                AutoCenterMode::Off => "off",
                AutoCenterMode::Auto => "auto (1.5s)",
                AutoCenterMode::On => "on",
            }
            .to_owned(),
            if crate::vehicle::auto_center_hook_active() {
                "now"
            } else {
                "next start"
            },
            "Vehicle follow camera: auto (1.5s mouse hold), off (never), or on (stock). F8 cycles live.",
        ),
        ControlRow::NativeActions => (
            "Native PC actions",
            if mnk::native_actions_enabled() {
                "on"
            } else {
                "off"
            }
            .to_owned(),
            "now",
            "Surgical GTA VI native controls: wheel weapon switch, H headlights, G quick-throw, X shoulder, Ctrl dive, RMB car aim.",
        ),
        ControlRow::WheelWeaponSwitch => (
            "Wheel weapon switch",
            if mnk::wheel_weapon_switch_enabled() {
                "on"
            } else {
                "off"
            }
            .to_owned(),
            "now",
            "Scroll wheel cycles weapons on foot and items inside Weapon Wheel (Map zoom and Menus unaffected).",
        ),
        ControlRow::PromptStyle => (
            "Button prompts",
            mnk::prompt_mode().as_str().to_owned(),
            "next start",
            "On-screen icon style: auto (PC key caps with bindings.ini), keys, xbox, or playstation.",
        ),
        ControlRow::Bind(i) => {
            let m = mnk::CONTROLS[i];
            (m.label, mnk::format_binding(m.key), "rebind", m.about)
        }
        ControlRow::ResetDefaults => (
            "Reset controls to defaults",
            "press Enter".to_owned(),
            "now",
            "Restore all default Mouse & Keyboard settings and bindings in bindings.ini.",
        ),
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
                "Live Mouse & Keyboard (set in-game Controls preset to Classic).",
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
        let (label, value, when, _) = control_row_view(item);
        let label_tone = if selected { Tone::Heading } else { Tone::Text };
        let when_tone = match when {
            "next start" => Tone::Later,
            "rebind" => Tone::Dim,
            _ => Tone::Now,
        };
        let mut spans = vec![span(LABEL_AT, label, label_tone)];
        if selected && s.menu.rebind.is_some() {
            spans.push(span(VALUE_AT, "[ Press key... ]", Tone::Later));
            spans.push(span(WHEN_AT, "listening", Tone::Later));
        } else if let Some(e) = s.menu.edit.filter(|_| selected) {
            spans.push(span(
                VALUE_AT,
                format!("< {} >", control_choice_text(item, e)),
                Tone::Value,
            ));
            spans.push(span(WHEN_AT, when, when_tone));
        } else {
            spans.push(span(VALUE_AT, value, Tone::Value));
            spans.push(span(WHEN_AT, when, when_tone));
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
    let about_text = list.get(at).map_or("", |&item| control_row_view(item).3);
    let mut about = wrap(about_text, (COLUMNS - 2) as usize);
    about.resize(ABOUT_ROWS, String::new());
    for line in about.into_iter().take(ABOUT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }

    let effect_text = if s.menu.rebind.is_some() {
        "Press any keyboard key or Mouse1..Mouse5 to bind. Esc cancels; Delete clears.".to_owned()
    } else if let Some(ControlRow::Bind(i)) = list.get(at).copied() {
        format!(
            "Default: {}. Applies immediately and saves to bindings.ini.",
            mnk::CONTROLS[i].default_text
        )
    } else {
        "Applies immediately and saves to bindings.ini. Hotkeys: F5 on-foot, F6 cursor, F8 auto-center, [/] sens.".to_owned()
    };
    let mut effect = wrap(&effect_text, (COLUMNS - 2) as usize);
    effect.resize(EFFECT_ROWS, String::new());
    for line in effect.into_iter().take(EFFECT_ROWS) {
        rows.push(row(
            Band::Plain,
            vec![span(
                1,
                line,
                if s.menu.rebind.is_some() {
                    Tone::Later
                } else {
                    Tone::Now
                },
            )],
        ));
    }

    let status = s.menu.note.clone().unwrap_or_else(|| match mnk::bindings_path() {
        Some(p) => format!("File: {}", p.display()),
        None => "Inactive: Mouse & Keyboard disabled (LARP_MNK=0, Enabled=0, or invalid bindings.ini).".to_owned(),
    });
    let max_status = (COLUMNS - 2) as usize;
    let status = if status.chars().count() > max_status {
        let tail: String = status
            .chars()
            .rev()
            .take(max_status - 3)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("...{tail}")
    } else {
        status
    };
    rows.push(row(Band::Plain, vec![span(1, status, Tone::Later)]));
    rows.push(rule());
    let hints = if s.menu.rebind.is_some() {
        "Press key or Mouse1-5   Esc cancel   Delete clear"
    } else if s.menu.edit.is_some() {
        "Left/Right choose   A/Enter set   B/Esc cancel"
    } else {
        "Up/Down move  Left/Right tab  Enter edit/rebind  Esc close  F10 hide  M style"
    };
    rows.push(row(Band::Plain, vec![span(1, hints, Tone::Dim)]));
    overlay::show(Panel {
        columns: COLUMNS,
        rows,
    });
}

/// The panel for the menu as it stands, shown from the next present.
fn show(s: &State) {
    if menu_look::active() {
        let view = look_view(s);
        if menu_look::show(&view) {
            return;
        }
    }
    let page = s.menu.page;
    if page == CONTROLS_PAGE {
        show_controls(s);
        return;
    }
    let list = on_page(s, page);
    // The Picture page's last row is the "Menu style" switch.
    let total = list.len() + usize::from(page == 0);
    let at = s.menu.cursor[page].min(total.saturating_sub(1));
    let top = s.menu.top[page];
    let mut rows = Vec::new();
    rows.push(title_bar(page));
    let about_page = match PAGES[page] {
        Page::Picture => "Read in the title's code.",
        Page::Untested => "Read by the title; their effect on this host is not known.",
    };
    rows.push(row(
        Band::Plain,
        vec![
            span(1, about_page, Tone::Dim),
            span(WHEN_AT + 6, format!("{}/{}", at + 1, total), Tone::Dim),
        ],
    ));
    rows.push(rule());
    for slot in 0..VISIBLE {
        let idx = top + slot;
        if idx == list.len() && page == 0 {
            let selected = idx == at;
            let value = if menu_look::active() {
                "Larpcity"
            } else {
                "Classic"
            };
            rows.push(row(
                if selected {
                    Band::Selected
                } else {
                    Band::Plain
                },
                vec![
                    span(
                        LABEL_AT,
                        "Menu style",
                        if selected { Tone::Heading } else { Tone::Text },
                    ),
                    span(VALUE_AT, value, Tone::Value),
                    span(WHEN_AT, "now", Tone::Now),
                ],
            ));
            continue;
        }
        let Some(&o) = list.get(idx) else {
            rows.push(row(Band::Plain, Vec::new()));
            continue;
        };
        let opt = &s.opts[o];
        let selected = idx == at;
        let label_tone = if selected { Tone::Heading } else { Tone::Text };
        let mut spans = vec![span(LABEL_AT, opt.def.label, label_tone)];
        match (&opt.env, s.menu.edit.filter(|_| selected)) {
            (Some((text, _)), _) => {
                spans.push(span(VALUE_AT, text.clone(), Tone::Fixed));
                spans.push(span(WHEN_AT, "environment", Tone::Fixed));
            }
            (None, Some(e)) => {
                spans.push(span(
                    VALUE_AT,
                    format!("< {} >", opt.text(pick(e))),
                    Tone::Value,
                ));
                let (w, t) = when_text(opt.when(s.live));
                spans.push(span(WHEN_AT, w, t));
            }
            (None, None) => {
                spans.push(span(VALUE_AT, opt.text(opt.wanted), Tone::Value));
                let (w, t) = when_text(opt.when(s.live));
                spans.push(span(WHEN_AT, w, t));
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
    let mut about = if at >= list.len() {
        wrap(
            "The menu's look: the fork's own panel, or the Larpcity painted one (M toggles too).",
            (COLUMNS - 2) as usize,
        )
    } else {
        selected.map_or_else(Vec::new, |o| wrap(o.def.about, (COLUMNS - 2) as usize))
    };
    about.resize(ABOUT_ROWS, String::new());
    for line in about.into_iter().take(ABOUT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }
    let (effect, effect_tone, state_line) = match selected {
        Some(o) => match (&o.env, o.def.env) {
            (Some((text, _)), Some(var)) => (
                format!("Fixed by {var}={text} in the environment; the file's value is not used."),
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
                    format!("This run: {}.", o.text(o.running))
                } else {
                    super::ours_status(o.def.target)
                };
                (file::when(when), tone, running)
            }
        },
        None if at >= list.len() => ("Takes effect at once.".to_owned(), Tone::Now, String::new()),
        None => (String::new(), Tone::Dim, String::new()),
    };
    let mut effect = wrap(&effect, (COLUMNS - 2) as usize);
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
                "No hooks for this build: the title's settings are not changed.",
                Tone::Fixed,
            )],
        );
    }
    rows.push(rule());
    let hints = if s.menu.edit.is_some() {
        "Left/Right choose   A/Enter set   B/Esc cancel"
    } else {
        "Up/Down move   Left/Right page   A/Enter change   B/Esc close   F10 hide   M style"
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

    /// The screen effects' help texts carry their warnings: each is shown whole in the
    /// panel's rows for it, and each label fits before the value's column.
    #[test]
    fn the_screen_effects_help_fits_the_panel() {
        for key in [
            "depth_of_field",
            "vignette",
            "aim_vignette",
            "dark_edges",
            "heat_haze",
        ] {
            let def = larp_game::settings::SETTINGS
                .iter()
                .find(|s| s.key == key)
                .expect(key);
            let about = wrap(def.about, (COLUMNS - 2) as usize);
            assert!(about.len() <= ABOUT_ROWS, "{key}: {about:?}");
            assert!(def.about.starts_with("Experimental"), "{key}");
            assert!(
                def.label.chars().count() < usize::from(VALUE_AT - LABEL_AT),
                "{key}"
            );
        }
    }
}
