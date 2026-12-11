//! A larp build's key bindings (`app\controls.ini`, the file the launcher points
//! `LARP_CONTROLS_INI` at and larp's F10 -> Controls edits live).
//!
//! The actions, their labels and built-in keys are larp's own (`CONTROLS` in
//! `crates/larp-hle/src/modules/gameinput/mouse.rs`), and so are the key names (`parse_vk`) and
//! the Classic PC preset. Which profile counts is read the way larp reads it (`infer_profile`):
//! a file naming Classic (or nothing) is Classic while its keys are the Classic layout, the
//! current one or an older stock one (larp then rewrites the older one to the current preset);
//! a file naming Modern (or nothing) is Modern while it binds only the built-in keys; anything
//! else is Custom, so an edited file says `profile = custom`, the way larp's own menu writes it.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Serialize;

use crate::install::{self, build_dir};

/// (ini key, group, label, what it does, built-in key when the file does not bind it).
const ACTIONS: &[(&str, &str, &str, &str, &str)] = &[
    ("move_up", "On foot", "Move forward / Gas", "Move forward on foot. Gas in a vehicle only with Keyboard driving on (Vehicle section; applies after a restart); otherwise LMB.", "W"),
    ("move_down", "On foot", "Move backward / Brake", "Move backward on foot. Brake/reverse in a vehicle only with Keyboard driving on (Vehicle section; applies after a restart); otherwise RMB.", "S"),
    ("move_left", "On foot", "Move left / Steer left", "Strafe left on foot, or steer left in a vehicle.", "A"),
    ("move_right", "On foot", "Move right / Steer right", "Strafe right on foot, or steer right in a vehicle.", "D"),
    ("sprint", "On foot", "Jump / Confirm (A)", "Default game layout: jump on foot, confirm in menus, handbrake in vehicles.", "Shift"),
    ("jump", "On foot", "Melee (X)", "Default game layout: melee on foot and contextual actions.", "Space"),
    ("reload", "On foot", "Crouch / Back (B)", "Default game layout: crouch on foot and go back in menus.", "R"),
    ("enter_vehicle", "On foot", "Enter / Hijack (Y)", "Xbox Y: enter, hijack, or exit vehicles.", "F"),
    ("interact", "On foot", "Interact (D-pad Right)", "Context interact action (also drives D-pad Right).", "E"),
    ("weapon_wheel", "Aim and weapons", "Weapon wheel (LB)", "Left bumper: hold to open the weapon/item wheel.", "Tab"),
    ("cover", "On foot", "Cover / Next inventory (RB)", "Take cover on foot, switch inventory panels while holding the wheel key, fire from vehicles.", "Q"),
    ("crouch", "On foot", "Sprint / Horn (LS)", "Default game layout: sprint on foot, horn in vehicles.", "Ctrl"),
    ("look_behind", "On foot", "Look behind (RS)", "Right stick click: look behind you. An unassigned middle click also sends this input.", "C"),
    ("focus", "On foot", "Focus / Special (LS+RS)", "Presses LS + RS together in one button (CapsLock, Mouse4, Mouse5, or any key).", "CapsLock"),
    ("menu", "Menus and phone", "Pause / Menu (Start)", "Open the pause menu.", "Esc"),
    ("view", "Menus and phone", "Camera / View (Back)", "Cycle camera distance or view mode.", "V"),
    ("dpad_up", "Menus and phone", "D-pad Up (Phone)", "D-pad Up: phone / menu up.", "Up"),
    ("dpad_down", "Menus and phone", "D-pad Down", "D-pad Down: character switch / menu down.", "Down"),
    ("dpad_left", "Menus and phone", "D-pad Left", "D-pad Left: context action / menu left.", "Left"),
    ("dpad_right", "Menus and phone", "D-pad Right", "D-pad Right: interact / menu right.", "Right"),
    ("shoot_key", "Aim and weapons", "Shoot fallback (RT)", "Keyboard fallback for Right Trigger (LMB always fires/accelerates).", "X"),
    ("aim_key", "Aim and weapons", "Aim fallback (LT)", "Keyboard fallback for Left Trigger (RMB always aims/brakes).", "Z"),
    ("handbrake", "Driving", "Driving handbrake (A)", "Vehicle handbrake when keyboard_driving=1 (yields to X in Cinematic Camera for Auto Drive).", "Space"),
    ("right_stick_mouse", "Camera and puzzles", "Mouse -> Right stick", "Hold under LARP_MOUSE_CAMERA=direct to steer the 360-degree Right Stick with mouse (minigames).", "Alt"),
    ("walk", "On foot", "Walk (hold)", "Hold to walk slowly: the left stick is shortened to walk_scale (LARP_WALK_SCALE, 0.4). Unbound unless set here or by LARP_WALK_KEY.", "none"),
    ("horn", "Driving", "Horn (in vehicle)", "Hold to sound the horn while driving (presses LS; needs keyboard_driving). Replaces that key's on-foot action in a vehicle. Unbound by default.", "none"),
    ("radio_wheel", "Driving", "Radio / vehicle menu (in vehicle)", "While driving (keyboard_driving): D-pad Left, which is radio on foot and the indicator / vehicle menu at the wheel. Replaces that key's on-foot action in a vehicle. Unbound by default.", "none"),
    ("headlights", "Driving", "Headlights (in vehicle)", "While driving (keyboard_driving): toggles headlights (presses X; also duck if held). Replaces that key's on-foot action in a vehicle. Unbound by default.", "none"),
    ("left_stick_drag", "Camera and puzzles", "Puzzle drag: left stick (hold)", "For left-stick puzzles, hold the binding and move the mouse. Releasing it centers the stick. Classic PC uses Mouse4.", "none"),
    ("right_stick_drag", "Camera and puzzles", "Puzzle drag: right stick (R icon)", "When a puzzle shows the R stick icon, hold R or Mouse5 and move the mouse. Releasing it centers the stick. The binding can be changed here.", "none"),
    ("flight_throttle_up", "Aircraft", "Aircraft: throttle up / climb", "Pilot seat only: plane throttle, helicopter climb (Right Trigger). Replaces the key's normal action while flying. Unbound by default (Classic PC profile: W, Num+).", "none"),
    ("flight_throttle_down", "Aircraft", "Aircraft: throttle down / descend", "Pilot seat only: plane brake / reverse, helicopter descend (Left Trigger). Unbound by default (Classic PC profile: S, Num-).", "none"),
    ("flight_yaw_left", "Aircraft", "Aircraft: yaw left (X)", "Pilot seat only: yaw / rudder left (sends X, the game's aircraft scheme). Unbound by default (Classic PC profile: A, Num7).", "none"),
    ("flight_yaw_right", "Aircraft", "Aircraft: yaw right (B)", "Pilot seat only: yaw / rudder right (sends B, the game's aircraft scheme). Unbound by default (Classic PC profile: D, Num9).", "none"),
    ("flight_pitch_down", "Aircraft", "Aircraft: pitch forward (nose down)", "Pilot seat only: left stick forward. Unbound by default (Classic PC profile: Num8, I).", "none"),
    ("flight_pitch_up", "Aircraft", "Aircraft: pitch back (nose up)", "Pilot seat only: left stick back (lift off / climb). Unbound by default (Classic PC profile: Num5, K).", "none"),
    ("flight_roll_left", "Aircraft", "Aircraft: roll left", "Pilot seat only: left stick left. Unbound by default (Classic PC profile: Num4, J).", "none"),
    ("flight_roll_right", "Aircraft", "Aircraft: roll right", "Pilot seat only: left stick right. Unbound by default (Classic PC profile: Num6, L).", "none"),
    ("flight_fire", "Aircraft", "Aircraft: fire (RB)", "Pilot seat only: fire the aircraft's weapons (sends RB, the game's aircraft scheme). Unbound by default (Classic PC profile: Space, Num0).", "none"),
    ("flight_gear", "Aircraft", "Aircraft: landing gear (L3)", "Pilot seat only: landing gear (sends Left Stick click). Unbound by default (Classic PC profile: G).", "none"),
    ("melee", "On foot", "Melee, more keys (X)", "More keys for melee (X), beside the Melee binding. None by default.", "none"),
    ("confirm", "Menus and phone", "Confirm in menus (A)", "Another key that presses A, for menus.", "Enter"),
    ("cancel", "Menus and phone", "Back in menus (B)", "Another key that presses B, for menus.", "Backspace"),
    ("pause", "Menus and phone", "Pause (Start)", "Another key that opens the pause menu.", "P"),
    ("map", "Menus and phone", "Map (Start)", "Opens the pause menu, where the map is.", "M"),
];

/// larp's Classic PC preset (`CLASSIC_PRESET`).
const CLASSIC: &[(&str, &str)] = &[
    ("move_up", "W"),
    ("move_down", "S"),
    ("move_left", "A"),
    ("move_right", "D"),
    ("walk", "G"),
    ("sprint", "SPACE"),
    ("jump", "B"),
    ("crouch", "SHIFT"),
    ("reload", "CTRL"),
    ("enter_vehicle", "F, E"),
    ("interact", "none"),
    ("weapon_wheel", "TAB"),
    ("cover", "Q, MOUSE3"),
    ("look_behind", "C"),
    ("focus", "CAPSLOCK"),
    ("confirm", "ENTER"),
    ("cancel", "BACKSPACE"),
    ("view", "V, M"),
    ("menu", "ESC"),
    ("pause", "P"),
    ("map", "none"),
    ("dpad_up", "UP, T"),
    ("dpad_down", "DOWN"),
    ("dpad_left", "LEFT"),
    ("dpad_right", "RIGHT"),
    ("aim_key", "Z"),
    ("shoot_key", "X"),
    ("handbrake", "SPACE"),
    ("right_stick_mouse", "ALT"),
    ("horn", "G"),
    ("radio_wheel", "Q"),
    ("headlights", "H"),
    ("left_stick_drag", "MOUSE4"),
    ("right_stick_drag", "R, MOUSE5"),
    ("flight_throttle_up", "W, NUMADD"),
    ("flight_throttle_down", "S, NUMSUBTRACT"),
    ("flight_yaw_left", "A, NUM7"),
    ("flight_yaw_right", "D, NUM9"),
    ("flight_pitch_down", "NUM8, I"),
    ("flight_pitch_up", "NUM5, K"),
    ("flight_roll_left", "NUM4, J"),
    ("flight_roll_right", "NUM6, L"),
    ("flight_fire", "SPACE, NUM0"),
    ("flight_gear", "G"),
];

/// Preset keys added after the first Classic files: a Classic file without them takes the preset's.
const PRESET_ADDITIONS: &[&str] = &[
    "left_stick_drag",
    "right_stick_drag",
    "flight_throttle_up",
    "flight_throttle_down",
    "flight_yaw_left",
    "flight_yaw_right",
    "flight_pitch_down",
    "flight_pitch_up",
    "flight_roll_left",
    "flight_roll_right",
    "flight_fire",
    "flight_gear",
];

/// The flight keys of the Classic layout before larp changed them (`PREVIOUS_CLASSIC_FLIGHT`).
const PREVIOUS_CLASSIC_FLIGHT: &[(&str, &str)] = &[
    ("flight_throttle_up", "NUMADD"),
    ("flight_throttle_down", "NUMSUBTRACT"),
    ("flight_yaw_left", "Q, NUM7"),
    ("flight_yaw_right", "E, NUM9"),
    ("flight_pitch_down", "W, NUM8"),
    ("flight_pitch_up", "S, NUM5"),
    ("flight_roll_left", "A, NUM4"),
    ("flight_roll_right", "D, NUM6"),
];

type Layout = HashMap<String, String>;

/// The keys each action ends up with: the layout's, else larp's built-in one. Order and case do
/// not matter, as in larp's `build_bindings`.
fn resolved(layout: &Layout) -> Vec<Vec<String>> {
    ACTIONS
        .iter()
        .map(|&(key, _, _, _, builtin)| {
            let raw = layout.get(key).map(String::as_str).unwrap_or(builtin);
            let mut keys: Vec<String> = clean_value(raw).unwrap_or_else(|_| raw.to_ascii_uppercase()).split(", ").filter(|k| *k != "none").map(str::to_owned).collect();
            keys.sort();
            keys
        })
        .collect()
}

fn layout_of(pairs: &[(&str, &str)]) -> Layout {
    pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
}

/// `entries` with each preset addition it lacks set to the Classic value.
fn with_additions(entries: &Layout) -> Layout {
    let mut filled = entries.clone();
    for &(k, v) in CLASSIC {
        if PRESET_ADDITIONS.contains(&k) && !entries.contains_key(k) {
            filled.insert(k.to_owned(), v.to_owned());
        }
    }
    filled
}

fn matches_classic(entries: &Layout) -> bool {
    resolved(&with_additions(entries)) == resolved(&layout_of(CLASSIC))
}

/// larp's `matches_classic_before_drag_update`: the layout before right_stick_drag took R, and
/// the ones before cover and jump moved.
fn before_drag_update(mut actual: Layout, mut previous: Layout, explicit_drag: bool) -> bool {
    previous.insert("right_stick_drag".into(), "MOUSE5".into());
    if !explicit_drag {
        actual.insert("right_stick_drag".into(), "MOUSE5".into());
    }
    let actual = resolved(&actual);
    if actual == resolved(&previous) {
        return true;
    }
    previous.insert("cover".into(), "Q".into());
    previous.insert("jump".into(), "MOUSE3, B".into());
    if actual == resolved(&previous) {
        return true;
    }
    previous.insert("jump".into(), "none".into());
    previous.insert("melee".into(), "MOUSE3, B".into());
    actual == resolved(&previous)
}

/// larp's `matches_previous_classic`: an older stock Classic layout.
fn matches_previous_classic(entries: &Layout) -> bool {
    let current = layout_of(CLASSIC);
    let filled = with_additions(entries);
    let explicit_drag = entries.contains_key("right_stick_drag");
    if before_drag_update(filled.clone(), current.clone(), explicit_drag) {
        return true;
    }
    let mut previous = current;
    let mut actual = filled;
    for &(k, v) in PREVIOUS_CLASSIC_FLIGHT {
        previous.insert(k.into(), v.into());
        if !entries.contains_key(k) {
            actual.insert(k.into(), v.into());
        }
    }
    resolved(&actual) == resolved(&previous) || before_drag_update(actual, previous, explicit_drag)
}

/// The profile larp will use for these entries (`infer_profile`).
fn infer_profile(entries: &Layout) -> &'static str {
    let named = entries.get("profile").map(|p| p.trim().to_ascii_lowercase());
    let named = match named.as_deref() {
        Some("classic") => Some("classic"),
        Some("modern") | Some("default") => Some("modern"),
        Some("custom") => Some("custom"),
        _ => None,
    };
    let no_bindings = !ACTIONS.iter().any(|a| entries.contains_key(a.0));
    let classic = no_bindings || matches_classic(entries) || matches_previous_classic(entries);
    let modern = resolved(entries) == resolved(&Layout::new());
    match named {
        Some("classic") | None if classic => "classic",
        Some("modern") | None if modern => "modern",
        _ => "custom",
    }
}

/// Every key name larp reads (`parse_vk`), in the spelling the launcher writes. Single letters
/// and digits are added below.
const NAMED: &[&str] = &[
    "MOUSE1", "MOUSE2", "MOUSE3", "MOUSE4", "MOUSE5", "SPACE", "SHIFT", "LSHIFT", "RSHIFT", "CTRL", "LCTRL", "RCTRL", "ALT", "LALT", "RALT",
    "TAB", "ENTER", "ESC", "BACKSPACE", "UP", "DOWN", "LEFT", "RIGHT", "CAPSLOCK", "INSERT", "DELETE", "HOME", "END", "PAGEUP", "PAGEDOWN",
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "NUM0", "NUM1", "NUM2", "NUM3", "NUM4", "NUM5", "NUM6",
    "NUM7", "NUM8", "NUM9", "NUMMULTIPLY", "NUMADD", "NUMSUBTRACT", "NUMDECIMAL", "NUMDIVIDE", "MINUS", "EQUALS", "COMMA", "PERIOD",
    "SLASH", "SEMICOLON", "LBRACKET", "RBRACKET", "BACKSLASH", "GRAVE", "QUOTE",
];

/// larp's other spellings, so a file written by hand or by larp reads the same.
const ALIASES: &[(&str, &str)] = &[
    ("LMB", "MOUSE1"), ("LEFTMOUSE", "MOUSE1"), ("RMB", "MOUSE2"), ("RIGHTMOUSE", "MOUSE2"), ("MMB", "MOUSE3"), ("XBUTTON1", "MOUSE4"),
    ("XBUTTON2", "MOUSE5"), ("SPACEBAR", "SPACE"), ("CONTROL", "CTRL"), ("LCONTROL", "LCTRL"), ("RCONTROL", "RCTRL"), ("MENU", "ALT"),
    ("LMENU", "LALT"), ("RMENU", "RALT"), ("RETURN", "ENTER"), ("ESCAPE", "ESC"), ("BACK", "BACKSPACE"), ("CAPS", "CAPSLOCK"),
    ("INS", "INSERT"), ("DEL", "DELETE"), ("PGUP", "PAGEUP"), ("PGDN", "PAGEDOWN"), ("ARROW_UP", "UP"), ("ARROW_DOWN", "DOWN"),
    ("ARROW_LEFT", "LEFT"), ("ARROW_RIGHT", "RIGHT"), ("NUMPLUS", "NUMADD"), ("NUM+", "NUMADD"), ("NUMMINUS", "NUMSUBTRACT"),
    ("NUM-", "NUMSUBTRACT"), ("NUM*", "NUMMULTIPLY"), ("NUM.", "NUMDECIMAL"), ("NUM/", "NUMDIVIDE"), ("PLUS", "EQUALS"),
    ("TILDE", "GRAVE"), ("DOT", "PERIOD"),
];

/// Options in the same file: (key, label, about, kind "bool" or "number", default, min, max).
const OPTIONS: &[(&str, &str, &str, &str, &str, f64, f64)] = &[
    ("sensitivity", "Mouse sensitivity", "How far the camera turns for the mouse's movement.", "number", "1.0", 0.05, 10.0),
    ("ads_sensitivity", "Aiming sensitivity", "The sensitivity times this while aiming a weapon (1.0 = no change).", "number", "1.0", 0.1, 2.0),
    ("invert_y", "Invert mouse up and down", "Moving the mouse up looks down.", "bool", "0", 0.0, 1.0),
    ("wheel_invert", "Invert the mouse wheel", "Turns the wheel's direction around in wheels and lists.", "bool", "0", 0.0, 1.0),
    ("keyboard_driving", "Keyboard driving", "At the wheel, forward and back are gas and brake, left and right steer, Space is the handbrake.", "bool", "1", 0.0, 1.0),
    ("vehicle_auto_center", "Vehicle camera re-centres", "The camera swings back behind the vehicle by itself. Off: it stays where you left it.", "bool", "1", 0.0, 1.0),
    ("lmb_melee", "Left mouse button punches", "Unarmed on foot, the left mouse button also throws a punch.", "bool", "0", 0.0, 1.0),
    ("flight_mouse", "Fly with the mouse", "In the pilot's seat the mouse pitches and rolls instead of turning the camera.", "bool", "0", 0.0, 1.0),
];

#[derive(Serialize)]
pub struct Binding {
    key: &'static str,
    group: &'static str,
    label: &'static str,
    about: &'static str,
    /// What the file binds, or larp's built-in key when it binds nothing (`set: false`).
    value: String,
    set: bool,
    classic: &'static str,
}

#[derive(Serialize)]
pub struct ControlOption {
    key: &'static str,
    label: &'static str,
    about: &'static str,
    kind: &'static str,
    value: String,
    default: &'static str,
    min: f64,
    max: f64,
}

#[derive(Serialize)]
pub struct Controls {
    /// The build reads `controls.ini` (a larp build).
    supported: bool,
    path: String,
    /// "classic", "modern" or "custom", as the file says (larp reads a missing one as classic).
    profile: String,
    bindings: Vec<Binding>,
    options: Vec<ControlOption>,
    /// Every key name the editor may write.
    keys: Vec<String>,
}

fn exe_stem(id: &str) -> String {
    install::load(id)
        .map(|i| PathBuf::from(i.exe).file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default())
        .unwrap_or_default()
}

/// The file this build reads for keys: `controls.ini` (larp) or `bindings.ini` (vodka and
/// forks that ship that name beside the program).
fn ini_path(id: &str) -> PathBuf {
    let app = build_dir(id).join("app");
    let stem = exe_stem(id);
    let beside = install::load(id)
        .map(|i| app.join(i.exe).parent().unwrap_or(&app).join("bindings.ini"))
        .unwrap_or_else(|| app.join("bindings.ini"));
    if beside.is_file() || stem == "vodka" {
        return beside;
    }
    if app.join("bindings.ini").is_file() {
        return app.join("bindings.ini");
    }
    app.join("controls.ini")
}

fn uses_bindings(id: &str) -> bool {
    ini_path(id).file_name().is_some_and(|n| n.eq_ignore_ascii_case("bindings.ini"))
}

fn supported(id: &str) -> bool {
    let Some(install) = install::load(id) else {
        return false;
    };
    let app = build_dir(id).join("app");
    let pkg = install::package_dir(&install);
    for root in [&app, &pkg] {
        if root.join("controls.ini").is_file()
            || root.join("bindings.ini").is_file()
            || root.join("bin").join("larp.exe").is_file()
            || root.join("bin").join("vodka.exe").is_file()
            || root.join("bin").join("bindings.ini").is_file()
        {
            return true;
        }
        // Wrapper folders from release zips (LarpNeo\, Larp\, …).
        if let Ok(rd) = std::fs::read_dir(root) {
            for entry in rd.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                if p.join("controls.ini").is_file()
                    || p.join("bindings.ini").is_file()
                    || p.join("bin").join("larp.exe").is_file()
                    || p.join("bin").join("vodka.exe").is_file()
                {
                    return true;
                }
            }
        }
    }
    let stem = exe_stem(id);
    // PortWatch-family program names when the ini is created on first save / first run.
    stem.starts_with("larp")
        || stem.contains("vodka")
        || stem.contains("victory")
        || stem.contains("darner")
        || stem.contains("longroad")
        || stem.contains("revictory")
        || stem.contains("justcity")
}

/// The key's canonical name, or `None` when larp would not read it.
fn canonical(token: &str) -> Option<String> {
    let t = token.trim().to_ascii_uppercase();
    if t == "NONE" {
        return Some("none".into());
    }
    if t.len() == 1 && t.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(t);
    }
    if let Some(&(_, to)) = ALIASES.iter().find(|(a, _)| *a == t) {
        return Some(to.into());
    }
    NAMED.contains(&t.as_str()).then_some(t)
}

/// A binding value: keys separated by commas, each one larp reads, or `none`.
fn clean_value(raw: &str) -> Result<String, String> {
    let mut keys: Vec<String> = Vec::new();
    for token in raw.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        let k = canonical(token).ok_or_else(|| format!("larp does not know the key \"{token}\""))?;
        if k != "none" && !keys.contains(&k) {
            keys.push(k);
        }
    }
    if keys.len() > 4 {
        return Err("Up to four keys an action.".into());
    }
    Ok(if keys.is_empty() { "none".into() } else { keys.join(", ") })
}

/// The `key = value` pairs of an ini text, keys lowercase (later lines win, as in larp).
fn entries(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in text.trim_start_matches('\u{FEFF}').lines() {
        let code = line.split([';', '#']).next().unwrap_or("").trim();
        if let Some((k, v)) = code.split_once('=') {
            out.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }
    out
}

/// `text` with `key = value` set: the first line that sets it is replaced, later ones go,
/// and a key the text lacks is added at the end. Comments and other lines stay.
fn upsert(text: &str, key: &str, value: Option<&str>) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut done = false;
    for line in text.trim_start_matches('\u{FEFF}').lines() {
        let code = line.split([';', '#']).next().unwrap_or("").trim();
        let sets = code.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key));
        if !sets {
            out.push(line.to_owned());
            continue;
        }
        if !done {
            if let Some(v) = value {
                out.push(format!("{key} = {v}"));
            }
            done = true;
        }
    }
    if !done {
        if let Some(v) = value {
            out.push(format!("{key} = {v}"));
        }
    }
    let mut joined = out.join("\r\n");
    joined.push_str("\r\n");
    joined
}

fn read_text(id: &str) -> String {
    std::fs::read_to_string(ini_path(id)).unwrap_or_default()
}

/// Vodka (and builds that ship `bindings.ini`): keys as the file names them.
const BINDINGS: &[(&str, &str, &str, &str, &str)] = &[
    ("MoveUp", "On foot", "Move forward", "Move forward on foot / gas when keyboard driving is on.", "W"),
    ("MoveDown", "On foot", "Move backward", "Move backward on foot / brake when keyboard driving is on.", "S"),
    ("MoveLeft", "On foot", "Move left", "Strafe left, or steer left in a vehicle.", "A"),
    ("MoveRight", "On foot", "Move right", "Strafe right, or steer right in a vehicle.", "D"),
    ("Sprint", "On foot", "Sprint", "Sprint. Unbound when SprintMode is tap (Shift on A).", "none"),
    ("A", "On foot", "A (Jump / Confirm)", "Xbox A: jump, confirm, handbrake.", "Shift, Enter"),
    ("B", "On foot", "B (Crouch / Back)", "Xbox B: crouch, back, reload.", "R, Backspace"),
    ("X", "On foot", "X (Melee)", "Xbox X: melee and context actions.", "Space, X"),
    ("Y", "On foot", "Y (Enter vehicle)", "Xbox Y: enter, hijack, exit.", "F"),
    ("LB", "Aim and weapons", "LB (Weapon wheel)", "Left bumper: weapon/item wheel.", "Tab"),
    ("RB", "On foot", "RB (Cover)", "Right bumper: cover / inventory.", "Q, Mouse5"),
    ("LT", "Aim and weapons", "LT (Aim)", "Left trigger / aim.", "Mouse2"),
    ("RT", "Aim and weapons", "RT (Shoot)", "Right trigger / shoot.", "Mouse1"),
    ("LS", "On foot", "LS (Crouch / Horn)", "Left stick click.", "Ctrl"),
    ("RS", "On foot", "RS (Look behind)", "Right stick click.", "C, Mouse3"),
    ("Focus", "On foot", "Focus", "LS+RS focus / special.", "CapsLock, Mouse4"),
    ("Menu", "Menus and phone", "Pause", "Pause / Start.", "Esc"),
    ("View", "Menus and phone", "View / Camera", "Back / camera.", "V"),
    ("DpadUp", "Menus and phone", "D-pad Up", "Phone / menu up.", "Up"),
    ("DpadDown", "Menus and phone", "D-pad Down", "Character switch / menu down.", "Down"),
    ("DpadLeft", "Menus and phone", "D-pad Left", "Context / menu left.", "Left"),
    ("DpadRight", "Menus and phone", "D-pad Right", "Interact / menu right.", "E, Right"),
    ("LookUp", "Camera and puzzles", "Look up", "Keyboard look up.", "I"),
    ("LookDown", "Camera and puzzles", "Look down", "Keyboard look down.", "K"),
    ("LookLeft", "Camera and puzzles", "Look left", "Keyboard look left.", "J"),
    ("LookRight", "Camera and puzzles", "Look right", "Keyboard look right.", "L"),
    ("Handbrake", "Driving", "Handbrake", "Vehicle handbrake.", "Space"),
    ("Headlights", "Driving", "Headlights", "Toggle headlights.", "H"),
    ("QuickThrow", "Aim and weapons", "Quick throw", "Throw / detonate.", "G"),
    ("SwitchShoulder", "Camera and puzzles", "Switch shoulder", "Swap camera shoulder.", "X"),
    ("Dive", "On foot", "Dive", "Underwater dive.", "Ctrl"),
    ("VehicleAim", "Driving", "Vehicle aim", "Drive-by aim without braking.", "Mouse2"),
    ("AircraftYawLeft", "Driving", "Aircraft yaw left", "Aircraft yaw left.", "Q"),
    ("AircraftYawRight", "Driving", "Aircraft yaw right", "Aircraft yaw right.", "E"),
    ("RightStickMouse", "Camera and puzzles", "Mouse → right stick", "Hold to steer the right stick with the mouse.", "Alt"),
];

/// Mouse / aim / sprint options in `bindings.ini` (same keys vodka-launcher writes).
/// kind: bool | float | choice. choice uses min/max unused; values listed in the UI by key.
const BINDING_OPTIONS: &[(&str, &str, &str, &str, &str, f64, f64)] = &[
    ("NativeAim", "Native 1:1 mouse aim", "Hooks the game camera for raw 1:1 mouse input without stick acceleration.", "bool", "1", 0.0, 1.0),
    ("AimSensitivity", "1:1 aim sensitivity", "Radians per mouse count when Native 1:1 Aim is enabled (default 0.0015).", "float", "0.0015", 0.0001, 0.05),
    ("Sensitivity", "Stick look sensitivity", "Fallback right-stick deflection per pixel when Native Aim is off or in the weapon wheel (default 0.135).", "float", "0.135", 0.01, 2.0),
    ("InvertY", "Invert Y-axis", "Swaps vertical up and down look direction for 1:1 mouse aim.", "bool", "0", 0.0, 1.0),
    ("MenuMouse", "Menu & map mouse cursor", "Hover selection, left/right click, wheel scroll, and map dragging with the mouse.", "bool", "1", 0.0, 1.0),
    ("Prompts", "On-screen button prompts", "PC key caps, PlayStation symbols, or Xbox icons (applies on next launch).", "choice", "auto", 0.0, 0.0),
    ("NativeActions", "Native PC actions", "H headlights, G quick-throw, X shoulder swap, Ctrl dive, RMB drive-by aim, 0 ms minigame detection.", "bool", "1", 0.0, 1.0),
    ("WheelWeaponSwitch", "Scroll-wheel weapon switch", "Scroll wheel cycles weapons on foot and items inside the Weapon Wheel.", "bool", "1", 0.0, 1.0),
    ("KeyboardDriving", "Per-seat keyboard driving & aircraft", "W/S gas & brake, Space handbrake (cars) / boat jump, Q/E aircraft yaw. F5 toggles off live.", "bool", "1", 0.0, 1.0),
    ("SprintMode", "Sprint mode", "Only used if you bind an extra Auto-Sprint key (Shift already sprints on Classic via A).", "choice", "tap", 0.0, 0.0),
    ("VehicleAutoCenter", "Vehicle auto-center", "Camera swings back behind the vehicle. auto / on / off (F8 cycles in game).", "choice", "auto", 0.0, 0.0),
];

fn view(id: &str) -> Controls {
    let ok = supported(id);
    let text = read_text(id);
    let e = entries(&text);
    let bindings_file = uses_bindings(id);
    let profile = if bindings_file { "custom".to_owned() } else { infer_profile(&e).to_owned() };
    let classic_of = |k: &str| CLASSIC.iter().find(|(c, _)| *c == k).map(|(_, v)| *v).unwrap_or("none");
    let list = if bindings_file { BINDINGS } else { ACTIONS };
    let bindings = list
        .iter()
        .map(|&(key, group, label, about, builtin)| {
            let set = e.get(&key.to_ascii_lowercase()).cloned();
            let shown = match &set {
                _ if !bindings_file && profile == "classic" => classic_of(key).to_owned(),
                Some(v) => clean_value(v).unwrap_or_else(|_| v.clone()),
                None => clean_value(builtin).unwrap_or_else(|_| "none".into()),
            };
            Binding {
                key,
                group,
                label,
                about,
                value: shown,
                set: set.is_some(),
                classic: if bindings_file { builtin } else { classic_of(key) },
            }
        })
        .collect();
    let opt_list = if bindings_file { BINDING_OPTIONS } else { OPTIONS };
    let options = opt_list
        .iter()
        .map(|&(key, label, about, kind, default, min, max)| ControlOption {
            key,
            label,
            about,
            kind,
            value: e.get(&key.to_ascii_lowercase()).cloned().unwrap_or_else(|| default.to_owned()),
            default,
            min,
            max,
        })
        .collect();
    let mut keys: Vec<String> = ('A'..='Z').chain('0'..='9').map(String::from).collect();
    keys.extend(NAMED.iter().map(|s| (*s).to_owned()));
    Controls { supported: ok, path: ini_path(id).display().to_string(), profile, bindings, options, keys }
}

#[tauri::command]
pub fn controls_get(id: String) -> Result<Controls, String> {
    if !install::valid_id(&id) {
        return Err("not a build".into());
    }
    Ok(view(&id))
}

fn writable(state: &tauri::State<crate::AppState>, id: &str) -> Result<(), String> {
    if !install::valid_id(id) || !supported(id) {
        return Err("This build does not have a controls or bindings file the launcher can edit.".into());
    }
    if crate::play::running_id(state).as_deref() == Some(id) {
        return Err("The game is running: change keys in its F10 -> Controls, or close it first.".into());
    }
    Ok(())
}

fn write(id: &str, text: &str) -> Result<(), String> {
    let path = ini_path(id);
    if path.is_file() {
        let _ = std::fs::copy(&path, path.with_extension("ini.bak"));
    }
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Saves bindings and options. Any binding that differs from the Classic preset makes the
/// profile Custom (larp would otherwise put Classic back).
#[tauri::command]
pub fn controls_save(state: tauri::State<crate::AppState>, id: String, bindings: HashMap<String, String>, options: HashMap<String, String>) -> Result<Controls, String> {
    writable(&state, &id)?;
    let bindings_file = uses_bindings(&id);
    let actions = if bindings_file { BINDINGS } else { ACTIONS };
    let opt_list = if bindings_file { BINDING_OPTIONS } else { OPTIONS };
    let mut text = read_text(&id);
    if text.trim().is_empty() {
        text = if bindings_file {
            "# Edit while the game is closed, or live via F10 -> Controls.\r\n".into()
        } else {
            "# Mouse & Keyboard controls for larp (editable live via F10 -> Controls)\r\n".into()
        };
    }
    let current = view(&id);
    let mut all: HashMap<&str, String> = current.bindings.iter().map(|b| (b.key, b.value.clone())).collect();
    for (k, v) in &bindings {
        let Some(&(key, ..)) = actions.iter().find(|a| a.0 == k) else {
            return Err(format!("\"{k}\" is not a control this build lists"));
        };
        all.insert(key, clean_value(v)?);
    }
    for &(key, ..) in actions {
        if let Some(v) = all.get(key) {
            text = upsert(&text, key, Some(v));
        }
    }
    for (k, v) in &options {
        let Some(&(key, _, _, kind, _, min, max)) = opt_list.iter().find(|o| o.0 == k) else {
            return Err(format!("\"{k}\" is not a controls option"));
        };
        let value = if kind == "bool" {
            if v == "1" || v.eq_ignore_ascii_case("true") { "1".to_owned() } else { "0".to_owned() }
        } else if kind == "text" {
            v.trim().to_owned()
        } else {
            let n: f64 = v.trim().parse().map_err(|_| format!("{key}: a number"))?;
            format!("{:.4}", n.clamp(min, max)).trim_end_matches('0').trim_end_matches('.').to_owned()
        };
        text = upsert(&text, key, Some(&value));
    }
    if !bindings_file {
        let classic = CLASSIC.iter().all(|(k, v)| all.get(k).map(String::as_str) == Some(*v))
            && ACTIONS.iter().filter(|a| !CLASSIC.iter().any(|c| c.0 == a.0)).all(|a| all.get(a.0).map(String::as_str).unwrap_or("none") == "none");
        text = upsert(&text, "profile", Some(if classic { "classic" } else { "custom" }));
    }
    write(&id, &text)?;
    Ok(view(&id))
}

/// Puts a preset in place the way larp's menu does: Classic writes every Classic binding,
/// Modern removes the bindings so larp's built-in keys count. Options stay.
#[tauri::command]
pub fn controls_preset(state: tauri::State<crate::AppState>, id: String, preset: String) -> Result<Controls, String> {
    writable(&state, &id)?;
    if uses_bindings(&id) {
        return Err("This build uses bindings.ini. Change keys here or in F10 → Controls; the Classic / Modern presets are for larp's controls.ini.".into());
    }
    let mut text = read_text(&id);
    if text.trim().is_empty() {
        text = "# Mouse & Keyboard controls for larp (editable live via F10 -> Controls)\r\n".into();
    }
    match preset.as_str() {
        "classic" => {
            for &(key, ..) in ACTIONS {
                let v = CLASSIC.iter().find(|c| c.0 == key).map(|c| c.1);
                text = upsert(&text, key, v);
            }
        }
        "modern" => {
            for &(key, ..) in ACTIONS {
                text = upsert(&text, key, None);
            }
        }
        _ => return Err("classic or modern".into()),
    }
    text = upsert(&text, "profile", Some(&preset));
    write(&id, &text)?;
    Ok(view(&id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_read_the_way_larp_reads_them() {
        assert_eq!(clean_value("w, up").unwrap(), "W, UP");
        assert_eq!(clean_value("Mouse4").unwrap(), "MOUSE4");
        assert_eq!(clean_value("none").unwrap(), "none");
        assert_eq!(clean_value("").unwrap(), "none");
        assert_eq!(clean_value("pgup, num+").unwrap(), "PAGEUP, NUMADD");
        assert!(clean_value("F13").is_err());
    }

    #[test]
    fn upsert_keeps_comments_and_drops_repeats() {
        let text = "; head\r\nmove_up = W\r\nmove_up = UP\r\nsensitivity = 1.0\r\n";
        let out = upsert(text, "move_up", Some("I"));
        assert_eq!(out, "; head\r\nmove_up = I\r\nsensitivity = 1.0\r\n");
        assert!(upsert(text, "walk", Some("G")).ends_with("walk = G\r\n"));
        assert!(!upsert(text, "move_up", None).contains("move_up"));
    }

    #[test]
    fn profiles_read_the_way_larp_reads_them() {
        let classic = layout_of(CLASSIC);
        assert_eq!(infer_profile(&classic), "classic");
        assert_eq!(infer_profile(&entries("sensitivity = 2.0\n")), "classic");
        assert_eq!(infer_profile(&entries("profile = modern\n")), "modern");
        assert_eq!(infer_profile(&entries("sprint = Ctrl\n")), "custom");
        let mut edited = classic.clone();
        edited.insert("profile".into(), "classic".into());
        edited.insert("jump".into(), "J".into());
        assert_eq!(infer_profile(&edited), "custom");
        // An older stock Classic file (the flight keys before they changed) is still Classic.
        let mut older = classic.clone();
        older.insert("profile".into(), "classic".into());
        for (k, v) in PREVIOUS_CLASSIC_FLIGHT {
            older.insert((*k).into(), (*v).into());
        }
        assert_eq!(infer_profile(&older), "classic");
    }

    #[test]
    fn every_classic_key_is_an_action() {
        for (k, v) in CLASSIC {
            assert!(ACTIONS.iter().any(|a| a.0 == *k), "{k}");
            assert_eq!(clean_value(v).unwrap(), *v, "{k}");
        }
    }
}
