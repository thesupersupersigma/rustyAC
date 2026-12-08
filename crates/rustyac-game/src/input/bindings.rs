// SPDX-License-Identifier: GPL-3.0-or-later

//! Which button does what. The file format is AC's `controls.ini`, read with AC's rules
//! ([`super::ini`]); a few sections that start with `RUSTYAC` hold what AC has no name for.
//!
//! Where the bindings come from, in this order: `--controls <file>`; the newer of the two files
//! in rustyAC's own folder (beside the exe or `--cfg-dir`'s parent): `rustyac_controls.ini` (yours
//! to edit) and, once the launcher's controls window has been opened, its `cfg\controls.ini`; AC's
//! own `Documents\Assetto Corsa\cfg\controls.ini` (only ever read); the built-in layout. What the
//! last two give is written to `rustyac_controls.ini` if that file does not exist yet.

use std::path::{Path, PathBuf};

use super::ini::ControlsIni;
use super::keyboard::Keys;
use super::pad::{button, button_from_name, button_label, PadButton, PAD_ACTIONS};
#[cfg(not(target_arch = "wasm32"))]
use crate::cli::Options;

/// The sections of AC's file that rustyAC reads (whole sections are carried over).
const AC_SECTIONS: [&str; 14] = [
    "HEADER",
    "X360",
    "KEYBOARD",
    "ADVANCED",
    "STEER",
    "THROTTLE",
    "BRAKES",
    "CLUTCH",
    "SHIFTER",
    "FF_TWEAKS",
    "FF_ENHANCEMENT",
    "FF_ENHANCEMENT_2",
    "FF_SKIP_STEPS",
    "__EXT_KEYBOARD_CLUTCH",
];
/// rustyAC's own sections.
const OWN_SECTIONS: [&str; 4] = ["RUSTYAC", "RUSTYAC_RESET", "RUSTYAC_PAUSE", "RUSTYAC_KEYS_2"];
/// AC's command keys (with Ctrl) that rustyAC knows.
const COMMAND_SECTIONS: [&str; 3] = ["ABS", "TRACTION_CONTROL", "AUTO_SHIFTER"];
/// AC's sections of the engine-brake and hybrid cockpit buttons, in the order used here:
/// engine brake up / down, MGU-K delivery up / down, MGU-K recovery up / down, MGU-H mode.
pub const HYBRID_SECTIONS: [&str; 7] =
    ["ENGINE_BRAKE_UP", "ENGINE_BRAKE_DN", "MGUK_DELIVERY_UP", "MGUK_DELIVERY_DN", "MGUK_RECOVERY_UP", "MGUK_RECOVERY_DN", "MGUH_MODE"];
/// The keys of AC's fixed commands (with the command modifier; Shift for "down"): MGU-K
/// recovery '1', MGU-K delivery '2', MGU-H mode '3', engine brake '4'
/// (`CommandManager::CommandManager` @ 0x1400e8b70).
pub const KEY_MGUK_RECOVERY: i32 = 0x31;
pub const KEY_MGUK_DELIVERY: i32 = 0x32;
pub const KEY_MGUH_MODE: i32 = 0x33;
pub const KEY_ENGINE_BRAKE: i32 = 0x34;
/// rustyAC's own plain keys (no modifier), the same as in the browser: T traction control,
/// Y ABS (Shift for "down"), ] brake bias forward, [ rearward. A key that the bindings file
/// uses for something else keeps that use and is not a plain key.
pub const KEY_PLAIN_TC: i32 = 0x54;
pub const KEY_PLAIN_ABS: i32 = 0x59;
pub const KEY_PLAIN_BIAS_UP: i32 = 0xdd;
pub const KEY_PLAIN_BIAS_DN: i32 = 0xdb;

/// `[RUSTYAC] COMMAND_MODIFIER`: the key held for AC's Ctrl+letter commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandModifier {
    /// A Ctrl key that is not a driving key, or Alt (always).
    Auto,
    Alt,
    LeftCtrl,
    RightCtrl,
}

impl CommandModifier {
    /// Anything but `ALT`, `LCTRL` and `RCTRL` (any case) is `AUTO`.
    pub fn from_name(name: &str) -> CommandModifier {
        match name.trim().to_ascii_uppercase().as_str() {
            "ALT" => CommandModifier::Alt,
            "LCTRL" => CommandModifier::LeftCtrl,
            "RCTRL" => CommandModifier::RightCtrl,
            _ => CommandModifier::Auto,
        }
    }

    /// Is the modifier held? `ctrl_drives`: the left / right Ctrl key is bound as a driving key.
    pub fn held(self, left_ctrl: bool, right_ctrl: bool, alt: bool, ctrl_drives: [bool; 2]) -> bool {
        match self {
            CommandModifier::Auto => alt || (left_ctrl && !ctrl_drives[0]) || (right_ctrl && !ctrl_drives[1]),
            CommandModifier::Alt => alt,
            CommandModifier::LeftCtrl => left_ctrl,
            CommandModifier::RightCtrl => right_ctrl,
        }
    }

    /// How the modifier is typed, for the console.
    pub fn label(self, ctrl_drives: [bool; 2]) -> &'static str {
        match (self, ctrl_drives) {
            (CommandModifier::Auto, [false, false]) => "Alt or Ctrl",
            (CommandModifier::Auto, [true, false]) => "Alt or Right Ctrl",
            (CommandModifier::Auto, [false, true]) => "Alt or Left Ctrl",
            (CommandModifier::Auto, [true, true]) | (CommandModifier::Alt, _) => "Alt",
            (CommandModifier::LeftCtrl, _) => "Left Ctrl",
            (CommandModifier::RightCtrl, _) => "Right Ctrl",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bindings {
    /// The bindings in use, as `rustyac_controls.ini` holds them.
    pub ini: ControlsIni,
    /// Where they came from (for the console).
    pub origin: String,
    /// `[HEADER] INPUT_METHOD`: `X360`, `KEYBOARD` or `WHEEL` (the device that drives at the
    /// start; any device takes over when touched).
    pub input_method: String,
    /// AC's `system/cfg/assetto_corsa.ini [GAMEPAD] USE_LEGACY_CODE`.
    pub use_legacy_gamepad_code: bool,
    /// `[RUSTYAC] CLUTCH_OVERRIDE` or `--clutch-override`. Not AC's: there the automatic clutch
    /// overwrites the pedal, whatever device it is.
    pub clutch_override: bool,
    /// `[RUSTYAC] FFB`, off with `--no-ffb`: force feedback to a wheel that drives (on, as in AC).
    pub ffb: bool,
    /// `[RUSTYAC] FFB_CAP` or `--ffb-cap`, as a share (1 = none, as in AC): no force stronger than
    /// this share of the wheel's own maximum.
    pub ffb_cap: f32,
    /// rustyAC's own pad buttons.
    pub pad_reset: PadButton,
    pub pad_pause: PadButton,
    /// These bindings may be written to `rustyac_controls.ini` (they are AC's or the built-in
    /// ones found the normal way, not a file or layout asked for on the command line).
    pub keep: bool,
    /// Keys of AC's commands, pressed with Ctrl (Shift for "down"): ABS, traction control,
    /// automatic gearbox.
    pub key_abs: i32,
    pub key_traction_control: i32,
    pub key_auto_shifter: i32,
    /// `[IDEAL_LINE] KEY`: with Ctrl, the ideal line on / off (`CommandManager`: I when the
    /// section is missing)
    pub key_ideal_line: i32,
    /// `[ACTIVATE_AI] KEY`: with Ctrl, an AI driver takes the car (`CommandManager`: C when
    /// the key is missing)
    pub key_activate_ai: i32,
    /// `[MOUSE_STEERING] KEY`: with Ctrl, the keyboard steers with the mouse
    /// (`CommandManager`: M when the section is missing)
    pub key_mouse_steering: i32,
    /// `[NEXT_CAR]`, `[PREVIOUS_CAR]`, `[PLAYER_CAR]` `KEY`: with Ctrl, the camera goes to the
    /// car ahead on the track, to the one behind, back to yours (`CommandManager`: numpad 3, 1
    /// and 2 when the section is missing)
    pub key_next_car: i32,
    pub key_previous_car: i32,
    pub key_player_car: i32,
    /// The replay's keys (with Ctrl): `[FFWD]` F, `[REV]` D, `[SLOWMO]` S, `[PAUSE_REPLAY]`
    /// Space, `[NEXT_LAP]` N, `[PREVIOUS_LAP]` P, `[START_REPLAY]` R when the section is missing
    pub key_ffwd: i32,
    pub key_rev: i32,
    pub key_slowmo: i32,
    pub key_pause_replay: i32,
    pub key_next_lap: i32,
    pub key_previous_lap: i32,
    pub key_start_replay: i32,
    /// "Reset Race" `[RESET_RACE]` O, and the GUI's commands: `[HIDE_APPS]` H,
    /// `[CYCLE_DESKTOP]` U, `[DRIVER_NAMES]` L, `[SHOW_DAMAGE]` J, `[HIDE_DAMAGE]` Q (with Ctrl)
    pub key_reset_race: i32,
    pub key_hide_apps: i32,
    pub key_cycle_desktop: i32,
    pub key_driver_names: i32,
    pub key_show_damage: i32,
    pub key_hide_damage: i32,
    /// `[RUSTYAC] COMMAND_MODIFIER`.
    pub command_modifier: CommandModifier,
    /// The keys of the seven cockpit buttons of [`HYBRID_SECTIONS`]: AC's `KEY` of the section
    /// (used while the keyboard drives, as in AC) and rustyAC's second key
    /// (`[RUSTYAC_KEYS_2]`, used whichever device drives); -1 or 0: none.
    pub hybrid_keys: [[i32; 2]; 7],
}

/// The built-in layout: the Xbox pad as asked for in Task 11 (left stick, RT gas, LT brake,
/// Y up-shift, X down-shift, A clutch, LB DRS, B KERS), the keyboard on the arrows.
pub fn default_ini() -> ControlsIni {
    let mut ini = ControlsIni::default();
    ini.set("HEADER", "INPUT_METHOD", "X360");
    // the stick's shaping: the numbers of AC's stock gamepad preset as far as remembered
    // (not checked against an untouched install)
    for (key, value) in [
        ("STEER_THUMB", "LEFT"),
        ("RUMBLE_INTENSITY", "0.8"),
        ("STEER_SPEED", "0.2"),
        ("STEER_GAMMA", "2"),
        ("STEER_FILTER", "0.7"),
        ("STEER_DEADZONE", "0.05"),
        ("SPEED_SENSITIVITY", "0.5"),
    ] {
        ini.set("X360", key, value);
    }
    for (key, value) in [
        ("STEERING_SPEED", "1.75"),
        ("STEERING_OPPOSITE_DIRECTION_SPEED", "2.5"),
        ("STEER_GAIN", "0.18"),
        ("STEER_RESET_SPEED", "1.8"),
        ("LOOKAHEAD_POINTS", "6"),
        ("GAS", "0x26"),
        ("BRAKE", "0x28"),
        ("LEFT", "0x25"),
        ("RIGHT", "0x27"),
    ] {
        ini.set("KEYBOARD", key, value);
    }
    ini.set("ADVANCED", "COMBINE_WITH_KEYBOARD_CONTROL", "0");
    for action in PAD_ACTIONS {
        ini.set(action, "XBOXBUTTON", "-1");
        ini.set(action, "KEY", "-1");
        // no DirectInput button (a missing key would mean button 0 of device 0)
        ini.set(action, "JOY", "-1");
        ini.set(action, "BUTTON", "-1");
    }
    // no DirectInput axis either
    for section in ["STEER", "THROTTLE", "BRAKES", "CLUTCH", "HANDBRAKE"] {
        ini.set(section, "JOY", "-1");
        ini.set(section, "AXLE", "-1");
    }
    for (key, value) in [("LOCK", "900"), ("SCALE", "1"), ("STEER_GAMMA", "1"), ("FF_GAIN", "1"), ("DEBOUNCING_MS", "50")] {
        ini.set("STEER", key, value);
    }
    for (action, pad, key) in [
        ("GEARUP", "Y", "0x20"),
        ("GEARDN", "X", "0xA2"),
        ("DRS", "LSHOULDER", "-1"),
        ("KERS", "B", "-1"),
        ("HANDBRAKE", "RSHOULDER", "-1"),
        ("ACTION_HEADLIGHTS", "LTHUMB_PRESS", "0x4C"),
        ("ACTION_CHANGE_CAMERA", "RTHUMB_PRESS", "-1"),
        ("BALANCEUP", "DPAD_RIGHT", "-1"),
        ("BALANCEDN", "DPAD_LEFT", "-1"),
        ("TCUP", "DPAD_UP", "-1"),
        ("TCDN", "DPAD_DOWN", "-1"),
    ] {
        ini.set(action, "XBOXBUTTON", pad);
        ini.set(action, "KEY", key);
    }
    ini.set("__EXT_KEYBOARD_CLUTCH", "XBOXBUTTON", "A");
    ini.set("__EXT_KEYBOARD_CLUTCH", "KEY", "-1");
    ini.set("ABS", "KEY", "0x41");
    ini.set("TRACTION_CONTROL", "KEY", "0x54");
    ini.set("AUTO_SHIFTER", "KEY", "0x47");
    ini
}

/// rustyAC's own sections, where the file does not have them yet.
fn add_own_sections(ini: &mut ControlsIni) {
    let mut default = |section: &str, key: &str, value: &str| {
        if !ini.has_key(section, key) {
            ini.set(section, key, value);
        }
    };
    default("RUSTYAC", "USE_LEGACY_GAMEPAD_CODE", "0");
    default("RUSTYAC", "COMMAND_MODIFIER", "AUTO");
    default("RUSTYAC", "CLUTCH_OVERRIDE", "0");
    default("RUSTYAC", "FFB", "1");
    default("RUSTYAC", "FFB_CAP", "100");
    default("RUSTYAC_RESET", "XBOXBUTTON", "BACK");
    default("RUSTYAC_PAUSE", "XBOXBUTTON", "START");
    // a second key for each action: WASD beside the arrows, E / Q for the gears
    for (key, value) in [
        ("GAS", "0x57"),
        ("BRAKE", "0x53"),
        ("LEFT", "0x41"),
        ("RIGHT", "0x44"),
        ("GEARUP", "0x45"),
        ("GEARDN", "0x51"),
        ("HANDBRAKE", "0x42"),
        ("DRS", "0x46"),
        ("KERS", "0x4B"),
        ("CLUTCH", "0xA0"),
        ("ACTION_HEADLIGHTS", "-1"),
        ("BALANCEUP", "-1"),
        ("BALANCEDN", "-1"),
        ("ABSUP", "-1"),
        ("ABSDN", "-1"),
        ("TCUP", "-1"),
        ("TCDN", "-1"),
        // the hybrid system's cockpit: Insert / Delete, Home / End, PageUp / PageDown as three
        // up / down pairs, M for the MGU-H
        ("ENGINE_BRAKE_UP", "0x2D"),
        ("ENGINE_BRAKE_DN", "0x2E"),
        ("MGUK_RECOVERY_UP", "0x24"),
        ("MGUK_RECOVERY_DN", "0x23"),
        ("MGUK_DELIVERY_UP", "0x21"),
        ("MGUK_DELIVERY_DN", "0x22"),
        ("MGUH_MODE", "0x4D"),
    ] {
        default("RUSTYAC_KEYS_2", key, value);
    }
}

/// The part of a `controls.ini` that rustyAC uses, with its own sections added.
pub fn effective(source: &ControlsIni) -> ControlsIni {
    let mut ini = ControlsIni::default();
    for section in AC_SECTIONS.iter().chain(&PAD_ACTIONS).chain(&COMMAND_SECTIONS).chain(&OWN_SECTIONS) {
        for key in source.keys(section) {
            ini.set(section, &key, source.get_string(section, &key));
        }
    }
    // Linux and macOS find `JOY` n's device by `[CONTROLLERS] PGUIDn` (input/dinput_sdl.rs)
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    for key in source.keys("CONTROLLERS") {
        ini.set("CONTROLLERS", &key, source.get_string("CONTROLLERS", &key));
    }
    if !ini.has_section("KEYBOARD") {
        // AC's keyboard class without a file: its constructor's numbers, no driving keys.
        // The arrows are given here so that the keyboard works.
        let defaults = default_ini();
        for key in defaults.keys("KEYBOARD") {
            ini.set("KEYBOARD", &key, defaults.get_string("KEYBOARD", &key));
        }
    }
    add_own_sections(&mut ini);
    ini
}

/// Can a `controls.ini` be used: does it say how to drive with a pad or a keyboard?
#[cfg(not(target_arch = "wasm32"))]
fn usable(ini: &ControlsIni) -> bool {
    ini.has_section("X360") || ini.has_section("KEYBOARD") || ini.has_section("STEER")
}

/// AC's own bindings file of the current user.
pub fn ac_controls_path() -> Option<PathBuf> {
    Some(rustyac_content::install::documents()?.join("cfg").join("controls.ini"))
}

/// `rustyac_controls.ini` in rustyAC's own folder.
pub fn own_controls_path(own: &Path) -> PathBuf {
    own.join("rustyac_controls.ini")
}

impl Bindings {
    pub fn from_ini(source: &ControlsIni, origin: String) -> Bindings {
        let ini = effective(source);
        let button = |section: &str| PadButton {
            button: button_from_name(ini.get_string(section, "XBOXBUTTON")),
            key: -1,
            allow_keyboard_input: false,
        };
        let method = ini.get_string("HEADER", "INPUT_METHOD").to_string();
        Bindings {
            origin,
            input_method: if method.is_empty() { "X360".to_string() } else { method },
            use_legacy_gamepad_code: ini.get_int("RUSTYAC", "USE_LEGACY_GAMEPAD_CODE") != 0,
            clutch_override: ini.get_int("RUSTYAC", "CLUTCH_OVERRIDE") != 0,
            ffb: ini.get_int("RUSTYAC", "FFB") != 0,
            ffb_cap: ini.get_float("RUSTYAC", "FFB_CAP").clamp(0.0, 100.0) / 100.0,
            pad_reset: button("RUSTYAC_RESET"),
            pad_pause: button("RUSTYAC_PAUSE"),
            keep: true,
            key_abs: ini.get_hex("ABS", "KEY"),
            key_traction_control: ini.get_hex("TRACTION_CONTROL", "KEY"),
            key_auto_shifter: ini.get_hex("AUTO_SHIFTER", "KEY"),
            key_ideal_line: if ini.has_section("IDEAL_LINE") { ini.get_hex("IDEAL_LINE", "KEY") } else { 0x49 },
            // (AC's own default for "Activate AI" is Ctrl+C)
            key_activate_ai: if ini.has_key("ACTIVATE_AI", "KEY") { ini.get_hex("ACTIVATE_AI", "KEY") } else { 0x43 },
            key_mouse_steering: if ini.has_section("MOUSE_STEERING") { ini.get_hex("MOUSE_STEERING", "KEY") } else { 0x4d },
            key_next_car: if ini.has_section("NEXT_CAR") { ini.get_hex("NEXT_CAR", "KEY") } else { 0x63 },
            key_previous_car: if ini.has_section("PREVIOUS_CAR") { ini.get_hex("PREVIOUS_CAR", "KEY") } else { 0x61 },
            key_player_car: if ini.has_section("PLAYER_CAR") { ini.get_hex("PLAYER_CAR", "KEY") } else { 0x62 },
            key_ffwd: if ini.has_section("FFWD") { ini.get_hex("FFWD", "KEY") } else { 0x46 },
            key_rev: if ini.has_section("REV") { ini.get_hex("REV", "KEY") } else { 0x44 },
            key_slowmo: if ini.has_section("SLOWMO") { ini.get_hex("SLOWMO", "KEY") } else { 0x53 },
            key_pause_replay: if ini.has_section("PAUSE_REPLAY") { ini.get_hex("PAUSE_REPLAY", "KEY") } else { 0x20 },
            key_next_lap: if ini.has_section("NEXT_LAP") { ini.get_hex("NEXT_LAP", "KEY") } else { 0x4e },
            key_previous_lap: if ini.has_section("PREVIOUS_LAP") { ini.get_hex("PREVIOUS_LAP", "KEY") } else { 0x50 },
            key_start_replay: if ini.has_section("START_REPLAY") { ini.get_hex("START_REPLAY", "KEY") } else { 0x52 },
            key_reset_race: if ini.has_section("RESET_RACE") { ini.get_hex("RESET_RACE", "KEY") } else { 0x4f },
            key_hide_apps: if ini.has_section("HIDE_APPS") { ini.get_hex("HIDE_APPS", "KEY") } else { 0x48 },
            key_cycle_desktop: if ini.has_section("CYCLE_DESKTOP") { ini.get_hex("CYCLE_DESKTOP", "KEY") } else { 0x55 },
            key_driver_names: if ini.has_section("DRIVER_NAMES") { ini.get_hex("DRIVER_NAMES", "KEY") } else { 0x4c },
            key_show_damage: if ini.has_section("SHOW_DAMAGE") { ini.get_hex("SHOW_DAMAGE", "KEY") } else { 0x4a },
            key_hide_damage: if ini.has_section("HIDE_DAMAGE") { ini.get_hex("HIDE_DAMAGE", "KEY") } else { 0x51 },
            command_modifier: CommandModifier::from_name(ini.get_string("RUSTYAC", "COMMAND_MODIFIER")),
            hybrid_keys: HYBRID_SECTIONS.map(|section| [ini.get_hex(section, "KEY"), ini.get_hex("RUSTYAC_KEYS_2", section)]),
            ini,
        }
    }

    /// Finds the bindings as the module's head describes; `notes` gets what happened on the way.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(options: &Options, notes: &mut Vec<String>) -> Bindings {
        let mut bindings = Bindings::load_from(options, ac_controls_path(), notes);
        bindings.clutch_override |= options.clutch_override;
        bindings.ffb &= !options.no_ffb;
        if let Some(cap) = options.ffb_cap {
            bindings.ffb_cap = cap / 100.0;
        }
        bindings
    }

    /// The event of a step with the clutch held (only with the switch, see `clutch_override`).
    pub fn clutch_event(&self, extra: &super::Extra) -> u32 {
        if extra.clutch_pressed && self.clutch_override {
            crate::input_file::event::MANUAL_CLUTCH
        } else {
            0
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn load_from(options: &Options, ac: Option<PathBuf>, notes: &mut Vec<String>) -> Bindings {
        let try_file = |path: &Path, notes: &mut Vec<String>| -> Option<ControlsIni> {
            match ControlsIni::load(path) {
                Ok(ini) if usable(&ini) => Some(ini),
                Ok(_) => {
                    notes.push(format!("{}: no [X360], [KEYBOARD] or [STEER] section, not used", path.display()));
                    None
                }
                Err(message) => {
                    notes.push(format!("not read: {message}"));
                    None
                }
            }
        };
        if let Some(path) = &options.controls {
            if let Some(ini) = try_file(path, notes) {
                return Bindings { keep: false, ..Bindings::from_ini(&ini, format!("{} (--controls)", path.display())) };
            }
        }
        if options.default_controls {
            return Bindings { keep: false, ..Bindings::from_ini(&default_ini(), "the built-in layout (--default-controls)".to_string()) };
        }
        let own = own_controls_path(&crate::conditions::own_dir(options));
        let window = crate::conditions::cfg_dir(options).join("controls.ini");
        // until the launcher's controls window has been opened (it makes this folder), its file is
        // a copy of AC's that nobody has touched
        let opened = window.with_file_name("controllers").join("savedsetups").is_dir();
        let modified = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
        let mut found: Vec<_> = [(&own, true), (&window, opened)]
            .into_iter()
            .filter(|(path, counts)| *counts && path.is_file())
            .filter_map(|(path, _)| Some((path, try_file(path, notes)?, modified(path))))
            .collect();
        // a stable sort: of two equally old files, yours
        found.sort_by_key(|file| std::cmp::Reverse(file.2));
        if let Some((path, ini, _)) = found.first() {
            let why = match found.get(1) {
                Some((other, ..)) => format!("not older than {}", other.display()),
                None => "the only one of the two".to_string(),
            };
            if *path == &own {
                return Bindings::from_ini(ini, format!("{} ({why}; yours to edit; delete it to read the other bindings again)", own.display()));
            }
            // what only rustyAC's own file can say stays in force
            let mut ini = ini.clone();
            if let Some((_, mine, _)) = found.get(1) {
                for section in OWN_SECTIONS {
                    for key in mine.keys(section) {
                        if !ini.has_key(section, &key) {
                            ini.set(section, &key, mine.get_string(section, &key));
                        }
                    }
                }
            }
            return Bindings { keep: false, ..Bindings::from_ini(&ini, format!("{} ({why}; the launcher's controls window writes it)", window.display())) };
        }
        if let Some(path) = ac {
            if path.is_file() {
                if let Some(ini) = try_file(&path, notes) {
                    return Bindings::from_ini(&ini, format!("{} (AC's own, read only)", path.display()));
                }
            } else {
                notes.push(format!("{}: not there", path.display()));
            }
        }
        Bindings::from_ini(&default_ini(), "the built-in layout".to_string())
    }

    /// The text of `rustyac_controls.ini`.
    pub fn file_text(&self) -> String {
        format!(
            "; rustyAC's bindings. The format is Assetto Corsa's controls.ini; the sections whose names start\n\
             ; with RUSTYAC are rustyAC's own. First written from: {}\n\
             ; XBOXBUTTON: A B X Y LSHOULDER RSHOULDER DPAD_LEFT DPAD_RIGHT DPAD_UP DPAD_DOWN LTHUMB_PRESS\n\
             ;             RTHUMB_PRESS START BACK, or -1 for none. KEY: a Windows virtual-key code (0x20 = Space), -1 = none.\n\
             ; [RUSTYAC_KEYS_2] gives every action a second key (also the hybrid cockpit: ENGINE_BRAKE_UP / _DN,\n\
             ;             MGUK_DELIVERY_UP / _DN, MGUK_RECOVERY_UP / _DN, MGUH_MODE). Delete this file to start again\n\
             ;             from AC's bindings.\n\
             ; [RUSTYAC] COMMAND_MODIFIER: the key held for the commands (T: traction control, A: ABS, G: automatic\n\
             ;             gearbox). AUTO = Alt, or a Ctrl key that is not a driving key; or ALT, LCTRL, RCTRL.\n\
             ; [RUSTYAC] CLUTCH_OVERRIDE: 1 = the automatic clutch stands back while you hold the clutch (in Assetto\n\
             ;             Corsa, and with 0, it overwrites the pedal, the button and the key).\n\
             ; [RUSTYAC] FFB: 0 = no force feedback (1, as in Assetto Corsa: a wheel gets the car's force while it\n\
             ;             drives; its strength is [STEER] FF_GAIN, the car's own gain and yours).\n\
             ; [RUSTYAC] FFB_CAP: not Assetto Corsa's: no force stronger than this percentage of the wheel's\n\
             ;             maximum (100 = none, as in Assetto Corsa).\n\n{}",
            self.origin,
            self.ini.to_text()
        )
    }

    /// Writes `rustyac_controls.ini` into `own` (rustyAC's own folder) unless it is there already (or the
    /// bindings were only asked for on the command line).
    pub fn write_if_missing(&self, own: &Path) -> Result<Option<PathBuf>, String> {
        let path = own_controls_path(own);
        if path.exists() || !self.keep {
            return Ok(None);
        }
        rustyac_content::guard::write(&path, self.file_text()).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Some(path))
    }

    /// The active mapping, for the console.
    /// Is the plain key (`KEY_PLAIN_*`) free: does the bindings file use it for nothing else?
    pub fn plain_key_free(&self, key: i32) -> bool {
        let named = |keys: Keys| keys.named().iter().any(|(_, code)| *code == key);
        !named(Keys::from_ini(&self.ini)) && !named(Keys::second_from_ini(&self.ini)) && !self.hybrid_keys.iter().flatten().any(|code| *code == key)
    }

    pub fn describe(&self) -> String {
        let ini = &self.ini;
        let keys = Keys::from_ini(ini);
        let keys2 = Keys::second_from_ini(ini);
        let key_pair = |name: &str| -> String {
            let find = |keys: &Keys| keys.named().into_iter().find(|(n, _)| *n == name).map(|(_, code)| code).unwrap_or(0);
            let names: Vec<String> = [find(&keys), find(&keys2)].into_iter().filter(|code| *code > 0).map(key_name).collect();
            if names.is_empty() {
                "-".to_string()
            } else {
                names.join(" or ")
            }
        };
        let pad = |section: &str| button_label(button_from_name(ini.get_string(section, "XBOXBUTTON")));
        let thumb = if ini.get_string("X360", "STEER_THUMB") == "LEFT" { "left stick" } else { "right stick" };
        let mut out = format!("bindings from {}\n", self.origin);
        out.push_str(&format!("  {:<24} {:<28} {}\n", "", "Xbox pad", "keyboard"));
        let mut row = |what: &str, pad: &str, keys: String| out.push_str(&format!("  {what:<24} {pad:<28} {keys}\n"));
        row("steer", thumb, format!("{} / {}", key_pair("LEFT"), key_pair("RIGHT")));
        row("gas", "RT", key_pair("GAS"));
        row("brake", "LT", key_pair("BRAKE"));
        row("gear up", pad("GEARUP"), key_pair("GEARUP"));
        row("gear down", pad("GEARDN"), key_pair("GEARDN"));
        row(if self.clutch_override { "clutch (to the floor)" } else { "clutch (aid off only)" }, pad("__EXT_KEYBOARD_CLUTCH"), key_pair("CLUTCH"));
        row("handbrake", pad("HANDBRAKE"), key_pair("HANDBRAKE"));
        row("DRS", pad("DRS"), key_pair("DRS"));
        row("KERS / ERS boost (hold)", pad("KERS"), key_pair("KERS"));
        row("headlights", pad("ACTION_HEADLIGHTS"), key_pair("ACTION_HEADLIGHTS"));
        // rustyAC's plain keys, where the file leaves them free
        let plain = |key: i32, text: &str| if self.plain_key_free(key) { text.to_string() } else { String::new() };
        let bias_keys = {
            let own = format!("{} / {}", key_pair("BALANCEUP"), key_pair("BALANCEDN"));
            match (own.as_str(), self.plain_key_free(KEY_PLAIN_BIAS_UP) && self.plain_key_free(KEY_PLAIN_BIAS_DN)) {
                ("- / -", true) => "] / [".to_string(),
                (_, true) => format!("{own}, or ] / ["),
                _ => own,
            }
        };
        row("brake bias + / -", &format!("{} / {}", pad("BALANCEUP"), pad("BALANCEDN")), bias_keys);
        // a Ctrl key that is bound as a driving key does not make a command (unless the file names it)
        let drives = |key: i32| [&keys, &keys2].iter().any(|k| k.named().iter().any(|(_, code)| *code == key));
        let ctrl = self.command_modifier.label([drives(0xa2) || drives(0x11), drives(0xa3) || drives(0x11)]);
        row(
            "traction control + / -",
            &format!("{} / {}", pad("TCUP"), pad("TCDN")),
            format!("{}{ctrl}+{} (with Shift: down)", plain(KEY_PLAIN_TC, "T, or "), key_name(self.key_traction_control)),
        );
        // the pad's second layer: the reset button held makes the traction-control buttons ABS's
        let abs_pad = |section: &str, tc: &str| {
            let (own, reset, tc) = (button_from_name(ini.get_string(section, "XBOXBUTTON")), self.pad_reset.button, button_from_name(ini.get_string(tc, "XBOXBUTTON")));
            if own != button::NONE {
                button_label(own).to_string()
            } else if reset != button::NONE && tc != button::NONE {
                format!("{} + {}", button_label(reset), button_label(tc))
            } else {
                "-".to_string()
            }
        };
        row(
            "ABS + / -",
            &format!("{} / {}", abs_pad("ABSUP", "TCUP"), abs_pad("ABSDN", "TCDN")),
            format!("{}{ctrl}+{} (with Shift: down)", plain(KEY_PLAIN_ABS, "Y, or "), key_name(self.key_abs)),
        );
        row("automatic gearbox", "-", format!("{ctrl}+{}", key_name(self.key_auto_shifter)));
        row("ideal line", "-", format!("{ctrl}+{}", key_name(self.key_ideal_line)));
        row("mouse steering (keyboard)", "-", format!("{ctrl}+{}", key_name(self.key_mouse_steering)));
        row("camera to the car ahead / behind / yours", "-", format!("{ctrl}+{} / {} / {}", key_name(self.key_next_car), key_name(self.key_previous_car), key_name(self.key_player_car)));
        row("replay: play / pause", "-", format!("{ctrl}+{} (or P)", key_name(self.key_pause_replay)));
        row("replay: slow motion", "-", format!("{ctrl}+{}", key_name(self.key_slowmo)));
        row("replay: faster", "-", format!("{ctrl}+{}", key_name(self.key_ffwd)));
        row("replay: stop (to the start)", "-", "Home".to_string());
        // the hybrid system's cockpit: AC's sections for the pad, rustyAC's second keys, and
        // AC's fixed commands on the digits
        let keys_of = |index: usize| {
            let names: Vec<String> = self.hybrid_keys[index].iter().filter(|code| **code > 0).map(|code| key_name(*code)).collect();
            if names.is_empty() {
                "-".to_string()
            } else {
                names.join(" or ")
            }
        };
        for (what, up, command) in [("MGU-K delivery + / -", 2, KEY_MGUK_DELIVERY), ("MGU-K recovery + / -", 4, KEY_MGUK_RECOVERY), ("engine brake + / -", 0, KEY_ENGINE_BRAKE)] {
            row(
                what,
                &format!("{} / {}", pad(HYBRID_SECTIONS[up]), pad(HYBRID_SECTIONS[up + 1])),
                format!("{} / {}, or {ctrl}+{} (with Shift: down)", keys_of(up), keys_of(up + 1), key_name(command)),
            );
        }
        row("MGU-H mode", pad(HYBRID_SECTIONS[6]), format!("{}, or {ctrl}+{}", keys_of(6), key_name(KEY_MGUH_MODE)));
        row("next view", pad("ACTION_CHANGE_CAMERA"), "F1 or C (F6: the car's own cameras)".to_string());
        row("reset to spawn", &format!("{}, a tap", button_label(self.pad_reset.button)), "R (N: a new car)".to_string());
        row("back on track", &format!("{}, held 0.6 s", button_label(self.pad_reset.button)), "Shift+R".to_string());
        row("pause", button_label(self.pad_pause.button), "P".to_string());
        row("quit", "-", "Esc".to_string());
        out.push_str(&format!(
            "  pad steering: dead zone {}, gamma {}, speed {}, filter {}, speed sensitivity {}, rumble {}{}\n",
            ini.get_float("X360", "STEER_DEADZONE"),
            ini.get_float("X360", "STEER_GAMMA"),
            ini.get_float("X360", "STEER_SPEED"),
            ini.get_float("X360", "STEER_FILTER"),
            ini.get_float("X360", "SPEED_SENSITIVITY"),
            ini.get_float("X360", "RUMBLE_INTENSITY"),
            if self.use_legacy_gamepad_code { ", legacy code" } else { "" }
        ));
        out.push_str(&format!(
            "  keyboard steering: speed {}, opposite {}, reset {}\n",
            ini.get_float("KEYBOARD", "STEERING_SPEED"),
            ini.get_float("KEYBOARD", "STEERING_OPPOSITE_DIRECTION_SPEED"),
            ini.get_float("KEYBOARD", "STEER_RESET_SPEED")
        ));
        if button_from_name(ini.get_string("__EXT_KEYBOARD_CLUTCH", "XBOXBUTTON")) == button::NONE {
            out.push_str("  (no clutch button on the pad: the automatic clutch does it all, as in AC)\n");
        }
        out
    }
}

/// A virtual-key code as a person reads it.
pub fn key_name(code: i32) -> String {
    match code {
        0x08 => "Backspace".to_string(),
        0x09 => "Tab".to_string(),
        0x0d => "Enter".to_string(),
        0x10 => "Shift".to_string(),
        0x11 => "Ctrl".to_string(),
        0x12 => "Alt".to_string(),
        0x20 => "Space".to_string(),
        0x21 => "PageUp".to_string(),
        0x22 => "PageDown".to_string(),
        0x23 => "End".to_string(),
        0x24 => "Home".to_string(),
        0x2d => "Insert".to_string(),
        0x2e => "Delete".to_string(),
        0x25 => "Left".to_string(),
        0x26 => "Up".to_string(),
        0x27 => "Right".to_string(),
        0x28 => "Down".to_string(),
        0x30..=0x39 | 0x41..=0x5a => (code as u8 as char).to_string(),
        0x60..=0x69 => format!("Num{}", code - 0x60),
        0x70..=0x87 => format!("F{}", code - 0x6f),
        0xa0 => "Left Shift".to_string(),
        0xa1 => "Right Shift".to_string(),
        0xa2 => "Left Ctrl".to_string(),
        0xa3 => "Right Ctrl".to_string(),
        0xa4 => "Left Alt".to_string(),
        0xdb => "[".to_string(),
        0xdd => "]".to_string(),
        code if code <= 0 => "-".to_string(),
        other => format!("key {other:#04x}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::keyboard::KeyboardCarControl;
    use crate::input::pad::JoypadCarControl;

    #[test]
    fn the_built_in_layout_is_the_one_asked_for() {
        let b = Bindings::from_ini(&default_ini(), "test".to_string());
        let pad = JoypadCarControl::from_ini(&b.ini, false);
        let at = |action: &str| pad.buttons[PAD_ACTIONS.iter().position(|a| *a == action).unwrap()].button;
        assert!(!pad.is_steer_with_right, "left stick");
        assert_eq!((at("GEARUP"), at("GEARDN"), at("DRS"), at("KERS")), (button::Y, button::X, button::LEFT_SHOULDER, button::B));
        assert_eq!(pad.clutch.button, button::A);
        assert_eq!((b.pad_reset.button, b.pad_pause.button), (button::BACK, button::START));
        let keyboard = KeyboardCarControl::from_ini(&b.ini);
        assert_eq!((keyboard.keys.gas, keyboard.keys.brake, keyboard.keys.left, keyboard.keys.right), (0x26, 0x28, 0x25, 0x27));
        assert_eq!((keyboard.keys2.gas, keyboard.keys2.brake, keyboard.keys2.left, keyboard.keys2.right), (0x57, 0x53, 0x41, 0x44));
        assert_eq!(keyboard.steer_speed, 1.75);
        let text = b.describe();
        assert!(text.contains("gear up") && text.contains("Space or E"), "{text}");
        // the built-in layout binds no DirectInput device: no axis, no button
        #[cfg(windows)]
        {
            let wheel = crate::input::wheel::DiCarControl::from_ini(&b.ini);
            assert_eq!((wheel.steer.joy, wheel.steer.index, wheel.gas.joy, wheel.brake.index), (-1, -1, -1, -1));
            assert_eq!((wheel.gear_up.joy, wheel.gear_up.index, wheel.drs.index, wheel.hand_brake.index), (-1, -1, -1, -1));
        }
        assert!(b.keep);
    }

    #[test]
    fn the_file_reads_back_as_written() {
        let b = Bindings::from_ini(&default_ini(), "test".to_string());
        let again = Bindings::from_ini(&ControlsIni::parse(&b.file_text()), "test".to_string());
        assert_eq!(b, again);
        // an AC file without a [KEYBOARD] section still gives a keyboard that steers
        let pad_only = Bindings::from_ini(&ControlsIni::parse("[HEADER]\nINPUT_METHOD=X360\n[X360]\nSTEER_THUMB=LEFT\n"), "test".to_string());
        assert_eq!(KeyboardCarControl::from_ini(&pad_only.ini).keys.left, 0x25);
        #[cfg(not(target_arch = "wasm32"))]
        assert!(!usable(&ControlsIni::parse("[VIDEO]\nX=1\n")));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_newer_of_the_two_controls_files_counts() {
        use std::time::{Duration, SystemTime};
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/controls_test");
        let (own, window, ac) = (dir.join("rustyac_controls.ini"), dir.join("cfg/controls.ini"), dir.join("ac.ini"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("cfg")).unwrap();
        let mut options = Options { cfg_dir: Some(dir.join("cfg")), ..Options::default() };
        let load = |options: &Options| {
            let b = Bindings::load_from(options, Some(ac.clone()), &mut Vec::new());
            (b.input_method, b.keep, b.command_modifier, b.origin)
        };
        let write = |path: &Path, text: &str, at: u64| {
            std::fs::write(path, text).unwrap();
            std::fs::File::options().write(true).open(path).unwrap().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(at)).unwrap();
        };
        let mine = "[HEADER]\nINPUT_METHOD=KEYBOARD\n[KEYBOARD]\nGAS=0x26\n[RUSTYAC]\nCOMMAND_MODIFIER=RCTRL\n";
        write(&ac, "[HEADER]\nINPUT_METHOD=X360\n[X360]\nSTEER_THUMB=LEFT\n", 900);
        write(&window, "[HEADER]\nINPUT_METHOD=WHEEL\n[STEER]\nJOY=0\n", 300);
        // the window was never opened: its file does not count, whatever its time
        assert_eq!(load(&options).0, "X360");
        write(&own, mine, 200);
        assert_eq!(load(&options).0, "KEYBOARD");
        std::fs::create_dir_all(dir.join("cfg/controllers/savedsetups")).unwrap();
        // the window's file is newer: it drives, with rustyAC's own keys from the other
        let (method, keep, modifier, origin) = load(&options);
        assert_eq!((method.as_str(), keep, modifier), ("WHEEL", false, CommandModifier::RightCtrl));
        assert!(origin.contains("controls.ini (not older than ") && origin.contains("rustyac_controls.ini;"), "{origin}");
        // yours is newer, or of the same time
        for at in [400, 300] {
            write(&own, mine, at);
            let (method, keep, _, origin) = load(&options);
            assert_eq!((method.as_str(), keep), ("KEYBOARD", true));
            assert!(origin.contains("rustyac_controls.ini (not older than "), "{origin}");
        }
        // a newer file that cannot be used; the only one; --controls before both
        write(&own, "[VIDEO]\nX=1\n", 500);
        assert_eq!(load(&options).0, "WHEEL");
        std::fs::remove_file(&own).unwrap();
        assert_eq!(load(&options).0, "WHEEL");
        options.controls = Some(ac.clone());
        assert_eq!(load(&options).0, "X360");
        // a drive from the launcher (`game_command` in rustyac-launcher's page.rs, whose own test holds the line)
        let text = |path: PathBuf| path.to_string_lossy().into_owned();
        let line = ["--documents".into(), text(dir.clone()), "--out-dir".into(), text(dir.join("out")), "--cfg-dir".into(), text(dir.join("cfg"))];
        let options = Options::parse(line.into_iter()).unwrap();
        for (at, method) in [(200, "WHEEL"), (400, "KEYBOARD")] {
            write(&own, mine, at);
            let (used, _, _, origin) = load(&options);
            assert_eq!(used, method);
            assert!(origin.contains(" (not older than "), "{origin}");
        }
        std::fs::remove_dir_all(dir.join("cfg/controllers")).unwrap();
        write(&own, mine, 200);
        assert_eq!(load(&options).0, "KEYBOARD", "the window was never opened");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn force_feedback_is_on_with_no_cap_unless_asked() {
        let b = Bindings::from_ini(&default_ini(), "test".to_string());
        assert_eq!((b.ffb, b.ffb_cap), (true, 1.0));
        let b = Bindings::from_ini(&ControlsIni::parse("[STEER]\nJOY=0\n[RUSTYAC]\nFFB=0\nFFB_CAP=30\n"), "test".to_string());
        assert_eq!((b.ffb, b.ffb_cap), (false, 0.3));
        let parse = |line: &[&str]| Options::parse(line.iter().map(|s| s.to_string()));
        let o = parse(&["--ffb", "--no-ffb", "--ffb-cap", "25"]).unwrap();
        assert_eq!((o.no_ffb, o.ffb_cap), (true, Some(25.0)));
        assert!(parse(&["--ffb-cap", "150"]).is_err());
    }

    #[test]
    fn alt_always_makes_a_command_and_a_driving_ctrl_key_never_does() {
        let b = Bindings::from_ini(&default_ini(), "test".to_string());
        assert_eq!(b.command_modifier, CommandModifier::Auto, "the default, written into the file");
        assert_eq!(b.ini.get_string("RUSTYAC", "COMMAND_MODIFIER"), "AUTO");
        let auto = CommandModifier::Auto;
        // (left Ctrl, right Ctrl, Alt), the user's file: Left Ctrl is gear down
        let user = [true, false];
        assert!(auto.held(false, false, true, user), "Alt");
        assert!(auto.held(false, true, false, user), "Right Ctrl");
        assert!(!auto.held(true, false, false, user), "Left Ctrl drives");
        assert!(auto.held(true, false, false, [false, false]), "Left Ctrl when it does not drive");
        assert!(!auto.held(false, false, false, user));
        assert_eq!(auto.label(user), "Alt or Right Ctrl");
        let named = |name: &str| CommandModifier::from_name(name);
        assert_eq!((named("alt"), named(" LCTRL "), named("RCTRL"), named("nonsense"), named("")), (CommandModifier::Alt, CommandModifier::LeftCtrl, CommandModifier::RightCtrl, auto, auto));
        assert!(named("ALT").held(false, false, true, user) && !named("ALT").held(false, true, false, user));
        assert!(named("LCTRL").held(true, false, false, user) && !named("LCTRL").held(false, false, true, user));
        assert!(named("RCTRL").held(false, true, false, user) && !named("RCTRL").held(true, false, true, user));
    }
}
