// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Assetto Corsa's launcher (AssettoCorsa.exe, Kunos Simulazioni).

//! The launcher's controls window (`AC.Launcher.Controls.ControllerSetupSlimDX` with its boxes,
//! sliders and preset lists) without its drawing: what a click, a key, a moved axis or a slider
//! does to the window and to `controls.ini`. The page draws [`ControlsWindow::view`]; the devices
//! come in as [`Input`], one reading every 50 ms, as the window's timer polls them.
//! Checked against the real window: docs/platforms.md 16.

// the tables are read beside the window's own lists, by number
#![allow(clippy::needless_range_loop)]

use crate::controls_wizard::{remap, Moved, Wizard};
use crate::folders::AppFolder;
use crate::ini::IniFile;
use crate::jss::{double_g15, double_r, Value};
use crate::{appini, net};

/// One game controller as DirectInput lists and reads it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub name: String,
    /// Lower case, without braces.
    pub instance: String,
    pub product: String,
    /// `DI8DEVTYPE_*` (the low byte): 0x15 is a gamepad.
    pub kind: u8,
    pub has_axes: bool,
    pub buttons: usize,
    /// x, y, z, rx, ry, rz, slider 0, slider 1 in DirectInput's own range (0..65535).
    pub axes: [i32; 8],
    pub pressed: Vec<usize>,
    /// The `JOY` number: the place in DirectInput's list (on Linux the game's number for it).
    pub joy: i32,
}

impl Reading {
    /// A device's line, as `tools/launcher_oracle/standin` and `rustyac --controls-devices` write it;
    /// `place`: its `JOY` number when the line has none.
    pub fn parse(line: &str, place: usize) -> Option<Reading> {
        let f: Vec<&str> = line.split('|').collect();
        if f.len() < 9 {
            return None;
        }
        let mask: u32 = f[4].parse().ok()?;
        let mut axes = [0; 8];
        for (i, v) in f[7].split(',').enumerate().take(8) {
            if mask >> i & 1 != 0 {
                axes[i] = v.parse().ok()?;
            }
        }
        Some(Reading {
            name: f[0].into(),
            instance: f[1].into(),
            product: f[2].into(),
            kind: (u32::from_str_radix(f[3], 16).ok()? & 0xff) as u8,
            has_axes: mask != 0,
            buttons: f[5].parse().ok()?,
            axes,
            pressed: f[8].split(',').filter_map(|b| b.parse().ok()).collect(),
            joy: f.get(10).and_then(|j| j.parse().ok()).unwrap_or(place as i32),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    pub devices: Vec<Reading>,
    /// XInput pad 0's buttons.
    pub pad: Option<u16>,
}

/// `DeviceObjectType`: what a box waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Axis,
    Button,
    Key,
    Xbox,
}

const PANEL: [(&str, &str); 25] = [
    ("BALANCEUP", "Brake Balance Front"),
    ("BALANCEDN", "Brake Balance Rear"),
    ("TURBOUP", "Turbo Pressure +"),
    ("TURBODN", "Turbo Pressure -"),
    ("TCUP", "Traction Control +"),
    ("TCDN", "Traction Control -"),
    ("ABSUP", "ABS +"),
    ("ABSDN", "ABS -"),
    ("KERS", "KERS Activation"),
    ("DRS", "DRS Activation"),
    ("ENGINE_BRAKE_UP", "Engine Brake +"),
    ("ENGINE_BRAKE_DN", "Engine Brake -"),
    ("MGUK_DELIVERY_UP", "MGU-K Delivery +"),
    ("MGUK_DELIVERY_DN", "MGU-K Delivery -"),
    ("MGUK_RECOVERY_UP", "MGU-K Recovery +"),
    ("MGUK_RECOVERY_DN", "MGU-K Recovery -"),
    ("MGUH_MODE", "MGU-H Mode"),
    ("HANDBRAKE", "Handbrake"),
    ("ACTION_HEADLIGHTS", "Headlights"),
    ("ACTION_HEADLIGHTS_FLASH", "Flash Headlights"),
    ("ACTION_HORN", "Horn"),
    ("GLANCELEFT", "Glance Left"),
    ("GLANCERIGHT", "Glance Right"),
    ("GLANCEBACK", "Glance Back"),
    ("ACTION_CHANGE_CAMERA", "Change Camera"),
];

/// Every slider: name, smallest, largest, step, section, key, shown / written (100: per cent).
const SLIDERS: [(&str, f64, f64, f64, &str, &str, f64); 24] = [
    ("WheelDegrees", 40.0, 1180.0, 1.0, "STEER", "LOCK", 1.0),
    ("SliderGearshiftDebounce", 0.0, 250.0, 5.0, "STEER", "DEBOUNCING_MS", 1.0),
    ("SliderFfbFilter", 0.0, 99.0, 1.0, "STEER", "FILTER_FF", 100.0),
    ("SliderFfbGain", 0.0, 200.0, 1.0, "STEER", "FF_GAIN", 100.0),
    ("SliderFfbDamping", 0.0, 99.0, 1.0, "STEER", "FF_DAMPER", 100.0),
    ("SliderFfbMinForce", 0.0, 30.0, 1.0, "FF_TWEAKS", "MIN_FF", 100.0),
    ("SliderFxRoad", 0.0, 150.0, 1.0, "FF_ENHANCEMENT", "ROAD", 100.0),
    ("SliderFxKerb", 0.0, 150.0, 1.0, "FF_ENHANCEMENT", "CURBS", 100.0),
    ("SliderFxSlip", 0.0, 150.0, 1.0, "FF_ENHANCEMENT", "SLIPS", 100.0),
    ("SliderFxABS", 0.0, 150.0, 1.0, "FF_ENHANCEMENT", "ABS", 100.0),
    ("SliderBrakeGamma", 1.0, 5.0, 0.01, "BRAKES", "GAMMA", 1.0),
    ("WheelSteerGamma", 1.0, 4.0, 0.01, "STEER", "STEER_GAMMA", 1.0),
    ("WheelSteerFilter", 0.0, 1.0, 0.01, "STEER", "STEER_FILTER", 1.0),
    ("WheelSteerSpeedSens", 0.0, 1.0, 0.01, "STEER", "SPEED_SENSITIVITY", 1.0),
    ("Xbox360SteerSpeedSens", 0.0, 100.0, 1.0, "X360", "SPEED_SENSITIVITY", 100.0),
    ("Xbox360RumbleIntensity", 0.0, 100.0, 1.0, "X360", "RUMBLE_INTENSITY", 100.0),
    ("Xbox360SteerSpeed", 1.0, 100.0, 1.0, "X360", "STEER_SPEED", 100.0),
    ("Xbox360SteerGamma", 1.0, 4.0, 0.1, "X360", "STEER_GAMMA", 1.0),
    ("Xbox360SteerFilter", 0.0, 1.0, 0.01, "X360", "STEER_FILTER", 1.0),
    ("Xbox360SteerDeadzone", 0.0, 0.45, 0.01, "X360", "STEER_DEADZONE", 1.0),
    ("KeyboardSteeringSpeed", 0.4, 3.0, 0.01, "KEYBOARD", "STEERING_SPEED", 1.0),
    ("KeyboardSteeringOppositeLock", 1.0, 5.0, 0.1, "KEYBOARD", "STEERING_OPPOSITE_DIRECTION_SPEED", 1.0),
    ("KeyboardSteeringReturnRate", 1.0, 5.0, 0.1, "KEYBOARD", "STEER_RESET_SPEED", 1.0),
    ("MouseSteeringSpeed", 0.1, 1.0, 0.01, "KEYBOARD", "MOUSE_SPEED", 1.0),
];
const WHEEL_DEGREES: usize = 0;
const FFB_GAIN: usize = 3;

/// The two-thumb sliders, and the axes whose `Inverted...` property comes after the steering's.
const RANGES: [(&str, &str); 4] = [("LimitsThrottle", "THROTTLE"), ("LimitsBrakes", "BRAKES"), ("LimitsClutch", "CLUTCH"), ("LimitsHandbrake", "HANDBRAKE")];
const AXES: [&str; 5] = ["STEER", "THROTTLE", "BRAKES", "CLUTCH", "HANDBRAKE"];

/// The tick boxes that write one key: name, section, key.
const TICKS: [(&str, &str, &str); 6] = [
    ("HShifterEnable", "SHIFTER", "ACTIVE"),
    ("Understeer", "FF_ENHANCEMENT_2", "UNDERSTEER"),
    ("HalfRate", "FF_SKIP_STEPS", "VALUE"),
    ("CombineKeyboardWheel", "ADVANCED", "COMBINE_WITH_KEYBOARD_CONTROL"),
    ("cbUseMouseSteer", "KEYBOARD", "MOUSE_STEER"),
    ("cbUseMouseThrottleBrakes", "KEYBOARD", "MOUSE_ACCELERATOR_BRAKE"),
];
const SHIFTER_TICK: usize = 0;

/// WPF's keys as `KeyInterop.KeyFromVirtualKey` names them: virtual key, name, and the character a
/// US keyboard gives (`MapVirtualKey`, used where there is no Windows to ask).
const KEYS: &[(u16, &str, char)] = &[
    (3, "Cancel", '\x03'), (8, "Back", '\x08'), (9, "Tab", '\t'), (12, "Clear", '\0'), (13, "Return", '\r'),
    (16, "LeftShift", '\0'), (17, "LeftCtrl", '\0'), (18, "LeftAlt", '\0'), (19, "Pause", '\0'), (20, "Capital", '\0'),
    (27, "Escape", '\x1b'), (32, "Space", ' '), (33, "PageUp", '\0'), (34, "Next", '\0'), (35, "End", '\0'), (36, "Home", '\0'),
    (37, "Left", '\0'), (38, "Up", '\0'), (39, "Right", '\0'), (40, "Down", '\0'), (41, "Select", '\0'), (42, "Print", '\0'),
    (43, "Execute", '\0'), (44, "Snapshot", '\0'), (45, "Insert", '\0'), (46, "Delete", '\0'), (47, "Help", '\0'),
    (48, "D0", '0'), (49, "D1", '1'), (50, "D2", '2'), (51, "D3", '3'), (52, "D4", '4'), (53, "D5", '5'), (54, "D6", '6'), (55, "D7", '7'),
    (56, "D8", '8'), (57, "D9", '9'),
    (65, "A", 'A'), (66, "B", 'B'), (67, "C", 'C'), (68, "D", 'D'), (69, "E", 'E'), (70, "F", 'F'), (71, "G", 'G'), (72, "H", 'H'),
    (73, "I", 'I'), (74, "J", 'J'), (75, "K", 'K'), (76, "L", 'L'), (77, "M", 'M'), (78, "N", 'N'), (79, "O", 'O'), (80, "P", 'P'),
    (81, "Q", 'Q'), (82, "R", 'R'), (83, "S", 'S'), (84, "T", 'T'), (85, "U", 'U'), (86, "V", 'V'), (87, "W", 'W'), (88, "X", 'X'),
    (89, "Y", 'Y'), (90, "Z", 'Z'),
    (91, "LWin", '\0'), (92, "RWin", '\0'), (93, "Apps", '\0'), (95, "Sleep", '\0'),
    (96, "NumPad0", '0'), (97, "NumPad1", '1'), (98, "NumPad2", '2'), (99, "NumPad3", '3'), (100, "NumPad4", '4'), (101, "NumPad5", '5'),
    (102, "NumPad6", '6'), (103, "NumPad7", '7'), (104, "NumPad8", '8'), (105, "NumPad9", '9'),
    (106, "Multiply", '*'), (107, "Add", '+'), (108, "Separator", '\0'), (109, "Subtract", '-'), (110, "Decimal", '.'), (111, "Divide", '/'),
    (112, "F1", '\0'), (113, "F2", '\0'), (114, "F3", '\0'), (115, "F4", '\0'), (116, "F5", '\0'), (117, "F6", '\0'), (118, "F7", '\0'),
    (119, "F8", '\0'), (120, "F9", '\0'), (121, "F10", '\0'), (122, "F11", '\0'), (123, "F12", '\0'), (124, "F13", '\0'), (125, "F14", '\0'),
    (126, "F15", '\0'), (127, "F16", '\0'), (128, "F17", '\0'), (129, "F18", '\0'), (130, "F19", '\0'), (131, "F20", '\0'), (132, "F21", '\0'),
    (133, "F22", '\0'), (134, "F23", '\0'), (135, "F24", '\0'), (144, "NumLock", '\0'), (145, "Scroll", '\0'),
    (160, "LeftShift", '\0'), (161, "RightShift", '\0'), (162, "LeftCtrl", '\0'), (163, "RightCtrl", '\0'), (164, "LeftAlt", '\0'), (165, "RightAlt", '\0'),
    (166, "BrowserBack", '\0'), (167, "BrowserForward", '\0'), (168, "BrowserRefresh", '\0'), (169, "BrowserStop", '\0'), (170, "BrowserSearch", '\0'),
    (171, "BrowserFavorites", '\0'), (172, "BrowserHome", '\0'), (173, "VolumeMute", '\0'), (174, "VolumeDown", '\0'), (175, "VolumeUp", '\0'),
    (176, "MediaNextTrack", '\0'), (177, "MediaPreviousTrack", '\0'), (178, "MediaStop", '\0'), (179, "MediaPlayPause", '\0'), (180, "LaunchMail", '\0'),
    (181, "SelectMedia", '\0'), (182, "LaunchApplication1", '\0'), (183, "LaunchApplication2", '\0'),
    (186, "Oem1", ';'), (187, "OemPlus", '='), (188, "OemComma", ','), (189, "OemMinus", '-'), (190, "OemPeriod", '.'), (191, "OemQuestion", '/'),
    (192, "Oem3", '`'), (193, "AbntC1", '\0'), (194, "AbntC2", '\0'), (219, "OemOpenBrackets", '['), (220, "Oem5", '\\'), (221, "Oem6", ']'),
    (222, "OemQuotes", '\''), (223, "Oem8", '\0'), (226, "OemBackslash", '\\'), (254, "OemClear", '\0'),
];

/// The keys the window does not take.
const REFUSED: [&str; 24] = [
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "Home", "End", "Insert", "Delete", "Return", "PageUp", "Next", "NumLock", "Capital",
    "Scroll", "Snapshot", "Back",
];

/// `KeyInterop.KeyFromVirtualKey(vk).ToString()` and the layout's character.
fn key_of(vk: u32) -> (&'static str, char) {
    let (name, us) = KEYS.iter().find(|k| k.0 as u32 == vk).map_or(("None", '\0'), |k| (k.1, k.2));
    #[cfg(windows)]
    {
        let _ = us;
        // SAFETY: a plain lookup in the keyboard layout (MAPVK_VK_TO_CHAR)
        let code = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::MapVirtualKeyW(vk, windows::Win32::UI::Input::KeyboardAndMouse::MAPVK_VK_TO_CHAR) };
        (name, char::from_u32(code & 0xffff).unwrap_or('\0'))
    }
    #[cfg(not(windows))]
    (name, us)
}

/// What a box shows for a key: the layout's character for an `Oem...` key, a digit without its `D`.
fn key_label(name: &str, character: char) -> String {
    if name.contains("Oem") {
        character.to_string()
    } else if name.len() == 2 && name.starts_with('D') && name.as_bytes()[1].is_ascii_digit() {
        name[1..].to_string()
    } else {
        name.to_string()
    }
}

/// XInput's buttons by `GamepadButtonFlags`' names.
const PAD: [(u16, &str); 14] = [
    (0x1, "DPADUP"), (0x2, "DPADDOWN"), (0x4, "DPADLEFT"), (0x8, "DPADRIGHT"), (0x10, "START"), (0x20, "BACK"), (0x40, "LEFTTHUMB"), (0x80, "RIGHTTHUMB"),
    (0x100, "LEFTSHOULDER"), (0x200, "RIGHTSHOULDER"), (0x1000, "A"), (0x2000, "B"), (0x4000, "X"), (0x8000, "Y"),
];

/// `GamepadState.map`: the flag, what goes into the ini, what the box shows.
const PAD_NAMES: [(&str, &str, &str); 10] = [
    ("START", "START", "Start"),
    ("BACK", "BACK", "Back"),
    ("RIGHTSHOULDER", "RSHOULDER", "Right Shoulder"),
    ("LEFTSHOULDER", "LSHOULDER", "Left Shoulder"),
    ("DPADUP", "DPAD_UP", "D-Pad Up"),
    ("DPADDOWN", "DPAD_DOWN", "D-Pad Down"),
    ("DPADLEFT", "DPAD_LEFT", "D-Pad Left"),
    ("DPADRIGHT", "DPAD_RIGHT", "D-Pad Right"),
    ("LEFTTHUMB", "LTHUMB_PRESS", "Left Thumb Press"),
    ("RIGHTTHUMB", "RTHUMB_PRESS", "Right Thumb Press"),
];

/// `VKMap`: the ini's name and the shown one.
fn pad_name(flag: &str) -> (&str, &str) {
    PAD_NAMES.iter().find(|m| m.0 == flag).map_or((flag, flag), |m| (m.1, m.2))
}

/// `Buttons.ToString()` split at its commas.
fn pad_flags(buttons: u16) -> Vec<String> {
    let known = PAD.iter().fold(0, |all, b| all | b.0);
    if buttons & !known != 0 {
        return vec![buttons.to_string()];
    }
    PAD.iter().filter(|b| buttons & b.0 != 0).map(|b| b.1.to_string()).collect()
}

/// A box: the button a player clicks to bind one control.
#[derive(Clone, Debug)]
struct Bx {
    section: &'static str,
    key: &'static str,
    kind: Kind,
    /// `AssignedLabel`, before translation.
    label: &'static str,
    device_index: i32,
    device_guid: String,
    device_object: String,
    device_name: String,
    ini_value: String,
    object: Option<Obj>,
    highlight: bool,
    marker: i32,
    activity: bool,
    click_shown: bool,
    /// `Inverted`, once the code has set it over its binding.
    inverted: Option<bool>,
}

impl Bx {
    fn is_assigned(&self) -> bool {
        match (&self.object, self.kind) {
            (None, _) => !self.device_name.is_empty(),
            (Some(_), Kind::Axis | Kind::Button) => true,
            _ => !self.ini_value.is_empty() && self.ini_value != "-1",
        }
    }

    fn assigned(&mut self) {
        self.click_shown = !self.is_assigned();
    }

    fn set_highlight(&mut self, on: bool) {
        if on {
            self.click_shown = false;
        } else {
            self.assigned();
        }
        self.highlight = on;
    }

    fn set_ini_value(&mut self, value: &str) {
        self.ini_value = value.to_string();
        self.assigned();
    }

    fn set_object(&mut self, object: Option<Obj>) {
        self.object = object;
        self.assigned();
    }

    /// `UpdateActivityMarker(newvalue)`, the part that is remembered.
    fn update_marker(&mut self, value: i32) {
        if self.object.is_none() && self.kind != Kind::Xbox {
            return;
        }
        self.marker = value;
        if matches!(self.kind, Kind::Button | Kind::Xbox) {
            self.activity = value == 128;
        }
    }
}

/// An axis or a button of a device (`ControllerObjectControl`), by the device's own number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Obj {
    device: u32,
    axis: bool,
    index: usize,
}

#[derive(Clone, Debug, Default)]
struct Part {
    current: i32,
    /// Counted to 3 and to 20, where it starts again.
    ticks: u8,
    large_ticks: i32,
    initialized: bool,
    assigned_to: Vec<usize>,
}

#[derive(Clone, Debug)]
struct Device {
    id: u32,
    reading: Reading,
    /// Its place in the list: the `JOY` number.
    index: i32,
    axes: Vec<Part>,
    buttons: Vec<Part>,
}

#[derive(Clone, Debug)]
struct Slider {
    value: f64,
    /// `Tag`: true while the thumb is dragged.
    tag: Option<bool>,
}

#[derive(Clone, Debug)]
struct Range {
    lower: f64,
    upper: f64,
    /// The two sliders inside, held to 0..100.
    lower_slider: f64,
    upper_slider: f64,
    lower_tag: Option<bool>,
    upper_tag: Option<bool>,
    enabled: bool,
}

/// What the window tells the launcher.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// `ControlsError`: the theme's `ACControlsEvent Error`.
    Error(String),
}

pub struct ControlsWindow {
    ini: IniFile,
    store: String,
    default_ini: String,
    language: Vec<(String, String)>,
    boxes: Vec<Bx>,
    devices: Vec<Device>,
    next_device: u32,
    sliders: Vec<Slider>,
    ranges: Vec<Range>,
    ticks: [bool; 6],
    inverted: [bool; 5],
    combined: bool,
    invert_ff: bool,
    method: Option<String>,
    tabs: Vec<(String, usize)>,
    wizard_enabled: bool,
    pub wizard: Wizard,
    text: String,
    detecting: bool,
    expecting: Option<usize>,
    movement: [[i32; 8]; 64],
    attempts: i32,
    previous_pad: String,
    tick_count: i32,
    pad: Option<u16>,
    loading: bool,
    reading_settings: bool,
    sliders_bound: bool,
    /// `_min...` / `_max...`: throttle, brake, clutch, handbrake.
    limits: [(f64, f64); 4],
    pub notices: Vec<Notice>,
    /// The last write that failed (the launcher's exception).
    pub failed: Option<String>,
}

/// `Double.TryParse(s)` in the en-US culture: 0 when it is not a number.
fn number(s: &str) -> f64 {
    let t: String = net::trim(s).chars().filter(|c| *c != ',').collect();
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-')) {
        return 0.0;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(0.0)
}

/// `Slider.SnapToTick`, then the slider's ends.
fn snap(value: f64, min: f64, max: f64, tick: f64) -> f64 {
    let previous = min + crate::bridge::round_even((value - min) / tick) * tick;
    let next = max.min(previous + tick);
    let middle = (previous + next) * 0.5;
    let close = {
        let eps = (value.abs() + middle.abs() + 10.0) * f64::EPSILON;
        let d = value - middle;
        -eps < d && eps > d
    };
    let snapped = if value >= middle || close { next } else { previous };
    min.max(max.min(snapped))
}

/// `AppFolder.CleanFileName`.
fn clean_file_name(name: &str) -> String {
    name.chars().filter(|c| !(*c < ' ' || "\"<>|:*?\\/".contains(*c))).collect()
}

impl ControlsWindow {
    /// The window as it is when the launcher has loaded and shown it.
    pub fn open(folders: &AppFolder, input: &Input) -> ControlsWindow {
        let cfg = &folders.user_config_dir;
        let mut boxes: Vec<Bx> = Vec::new();
        let mut add = |section, key, kind, label| {
            boxes.push(Bx {
                section,
                key,
                kind,
                label,
                device_index: 0,
                device_guid: String::new(),
                device_object: String::new(),
                device_name: String::new(),
                ini_value: String::new(),
                object: None,
                highlight: false,
                marker: 32767,
                activity: false,
                click_shown: true,
                inverted: None,
            });
        };
        for (section, label) in AXES.into_iter().zip(["Steering", "Throttle", "Brakes", "Clutch", "Handbrake"]) {
            add(section, "AXLE", Kind::Axis, label);
        }
        add("GEARUP", "BUTTON", Kind::Button, "Gearshift Up");
        add("GEARDN", "BUTTON", Kind::Button, "Gearshift Down");
        for key in ["GEAR_5", "GEAR_6", "GEAR_7", "GEAR_R", "GEAR_1", "GEAR_2", "GEAR_3", "GEAR_4"] {
            // (its label is not a translated one)
            add("SHIFTER", key, Kind::Button, "Gated Shifter");
        }
        for (section, label) in PANEL {
            add(section, "BUTTON", Kind::Button, label);
        }
        add("GEARUP", "XBOXBUTTON", Kind::Xbox, "Gearshift Up");
        add("GEARDN", "XBOXBUTTON", Kind::Xbox, "Gearshift Down");
        for (section, label) in PANEL {
            add(section, "XBOXBUTTON", Kind::Xbox, label);
        }
        // (the brake's label is bound to a name that does not exist: empty)
        for (key, label) in [("LEFT", "Steer Left"), ("RIGHT", "Steer Right"), ("GAS", "Throttle"), ("BRAKE", "")] {
            add("KEYBOARD", key, Kind::Key, label);
        }
        add("GEARUP", "KEY", Kind::Key, "Gearshift Up");
        add("GEARDN", "KEY", Kind::Key, "Gearshift Down");
        for (section, label) in PANEL {
            add(section, "KEY", Kind::Key, label);
        }
        let mut sliders: Vec<Slider> = SLIDERS.iter().map(|s| Slider { value: s.1, tag: None }).collect();
        for (i, v) in [(0, 360.0), (14, 10.0), (17, 2.0), (18, 0.95), (20, 1.15), (21, 2.5), (22, 1.8), (23, 1.0)] {
            sliders[i].value = v;
        }
        let mut language = IniFile::new(format!("{cfg}launcher.ini")).read(Some("WINDOW"), Some("LANGUAGE"));
        if language.is_empty() {
            language = "en".into();
        }
        let strings = IniFile::new(format!("{}system\\locales\\launcher\\{language}.ini", folders.app_path));
        let language = strings.keys("STRINGS").unwrap_or_default().into_iter().map(|k| (k.clone(), strings.read(Some("STRINGS"), Some(&k)))).collect();
        let mut w = ControlsWindow {
            ini: IniFile::new(format!("{cfg}controls.ini")),
            store: format!("{cfg}controllers\\"),
            default_ini: format!("{}controls.ini", folders.default_config_dir),
            language,
            boxes,
            devices: Vec::new(),
            next_device: 0,
            sliders,
            ranges: vec![Range { lower: 0.0, upper: 0.0, lower_slider: 0.0, upper_slider: 0.0, lower_tag: None, upper_tag: None, enabled: true }; 4],
            ticks: [false; 6],
            inverted: [false; 5],
            combined: false,
            invert_ff: false,
            method: None,
            tabs: Vec::new(),
            wizard_enabled: false,
            wizard: Wizard::default(),
            text: String::new(),
            detecting: false,
            expecting: None,
            movement: [[0; 8]; 64],
            attempts: 0,
            previous_pad: String::new(),
            tick_count: 0,
            pad: input.pad,
            loading: false,
            reading_settings: false,
            sliders_bound: false,
            limits: [(-1.0, 1.0); 4],
            notices: Vec::new(),
            failed: None,
        };
        for folder in [w.store.clone(), w.list_folder(true), w.list_folder(false)] {
            if !net::dir_exists(&folder) {
                let _ = net::create_dir_all(&folder);
            }
        }
        // Loaded
        w.get_devices(input);
        let method = w.read("HEADER", "INPUT_METHOD");
        w.method = ["WHEEL", "X360", "KEYBOARD"].contains(&method.as_str()).then(|| method.clone());
        w.wizard_enabled = method == "WHEEL" && !w.devices.is_empty();
        w.set_assignment_boxes(false);
        w.read_settings();
        // ContentRendered
        w.set_assignment_boxes(true);
        w
    }

    /// `l18n[key]`.
    fn tr(&self, key: &str) -> String {
        let (text, name) = match key.split_once('$') {
            Some((text, name)) => (text, name.to_string()),
            None => (key, net::to_upper(&key.replace(' ', "_")).trim().to_string()),
        };
        self.language.iter().find(|l| l.0 == name).map_or(text, |l| &l.1).replace("\\n", "\n")
    }

    fn read(&self, section: &str, key: &str) -> String {
        self.ini.read(Some(section), Some(key))
    }

    fn read_double(&self, section: &str, key: &str) -> f64 {
        number(&self.read(section, key).replace(',', "."))
    }

    fn write(&mut self, section: &str, key: &str, value: &str) {
        if let Err(e) = self.ini.write(Some(section), Some(key), Some(value)) {
            self.failed = Some(format!("{e:?}"));
        }
    }

    fn device_at(&self, id: u32) -> Option<usize> {
        self.devices.iter().position(|d| d.id == id)
    }

    fn part(&mut self, o: Obj) -> Option<&mut Part> {
        let d = self.device_at(o.device)?;
        let d = &mut self.devices[d];
        if o.axis { d.axes.get_mut(o.index) } else { d.buttons.get_mut(o.index) }
    }

    /// `ParentDeviceIndex` of an object (a removed device keeps its last one; nothing compares it).
    fn device_index(&self, o: Obj) -> i32 {
        self.device_at(o.device).map_or(-1, |d| self.devices[d].index)
    }

    // ---- devices

    /// `GetDevices`.
    fn get_devices(&mut self, input: &Input) {
        self.pad = input.pad;
        if self.devices.len() == input.devices.len() {
            return;
        }
        for reading in &input.devices {
            let number = reading.joy;
            match self.devices.iter_mut().find(|d| d.reading.instance == reading.instance) {
                Some(known) => known.index = number,
                None => {
                    let file = IniFile::new(format!("{}{}.ini", self.store, reading.instance));
                    for (key, value) in [("NAME", &reading.name), ("PRODUCT", &reading.product)] {
                        if let Err(e) = file.write(Some("CONTROLLER"), Some(key), Some(value)) {
                            self.failed = Some(format!("{e:?}"));
                        }
                    }
                    self.devices.push(Device {
                        id: self.next_device,
                        reading: reading.clone(),
                        index: number,
                        axes: vec![Part::default(); if reading.has_axes { 8 } else { 0 }],
                        buttons: vec![Part::default(); reading.buttons],
                    });
                    self.next_device += 1;
                }
            }
        }
        self.set_assignment_boxes(false);
    }

    /// `PollDevices`, the 50 ms timer.
    pub fn tick(&mut self, input: &Input) {
        self.pad = input.pad;
        if self.tick_count == 40 {
            self.tick_count = 0;
            self.get_devices(input);
        }
        if !self.poll_pad() {
            return;
        }
        let order: Vec<u32> = self.devices.iter().map(|d| d.id).collect();
        for id in order {
            let Some(at) = self.device_at(id) else { continue };
            let Some(now) = input.devices.iter().find(|r| r.instance == self.devices[at].reading.instance) else {
                self.remove_device(at);
                return;
            };
            for i in 0..self.devices[at].buttons.len() {
                let value = if now.pressed.contains(&i) { 128 } else { 0 };
                self.moved(Obj { device: id, axis: false, index: i }, value);
            }
            for i in 0..self.devices[at].axes.len() {
                self.moved(Obj { device: id, axis: true, index: i }, now.axes[i]);
            }
        }
        self.tick_count += 1;
    }

    /// `GameControllerAxisControl.Move` / `GameControllerButtonControl.Press` with
    /// `ControllerObjectControl.OnValueChanged`.
    fn moved(&mut self, o: Obj, value: i32) {
        let Some(part) = self.part(o) else { return };
        let old = part.current;
        if old == value {
            return;
        }
        let first = !part.initialized;
        part.initialized = true;
        part.ticks = 3.min(part.ticks + 1);
        part.large_ticks += 1;
        if part.large_ticks == 20 {
            part.large_ticks = 0;
        }
        self.object_changed(o, old, value, first);
        if let Some(part) = self.part(o) {
            part.current = value;
        }
    }

    fn remove_device(&mut self, at: usize) {
        let guid = self.devices[at].reading.instance.clone();
        for b in &mut self.boxes {
            if b.device_guid == guid {
                b.device_object = "Disconnected".into();
                b.set_object(None);
            }
        }
        self.devices.remove(at);
        let mut last = -1;
        for d in &mut self.devices {
            if d.index - 1 > last {
                d.index -= 1;
            }
            last = d.index;
        }
        self.set_assignment_boxes(true);
    }

    /// `ObjectChanged`.
    fn object_changed(&mut self, o: Obj, old: i32, value: i32, first: bool) {
        if self.wizard.visible {
            let ticks = self.part(o).map_or(0, |p| p.ticks);
            self.wizard.step(Some(Moved { control: (self.device_index(o), o.axis, o.index), old, new: value, ticks }));
            return;
        }
        if !self.detecting {
            self.update_assignment_boxes(o, value);
            return;
        }
        let Some(e) = self.expecting else { return };
        let kind = if o.axis { Kind::Axis } else { Kind::Button };
        let wanted = self.boxes[e].kind;
        if (wanted == Kind::Button && old == 0) || wanted != kind || (first && o.axis) {
            return;
        }
        let at = self.device_at(o.device).expect("a device that moved is listed");
        let joy = self.devices[at].index;
        let section = self.boxes[e].section;
        if o.axis {
            let cell = (joy.clamp(0, 63) as usize, o.index);
            let mut step = (old - value).abs();
            if self.devices[at].axes[o.index].large_ticks == 0 {
                self.movement[cell.0][cell.1] = 0;
            }
            if step > 25000 {
                step = 500;
            }
            let sum = (self.movement[cell.0][cell.1] + step) / 2 + step;
            self.movement[cell.0][cell.1] = sum;
            let gamepad = self.devices[at].reading.kind == 0x15;
            let needed = if gamepad { 15000 } else if section != "STEER" { 6000 } else { 3000 };
            if sum < needed {
                return;
            }
        }
        let pedals = |a: &str, b: &str| (a == "THROTTLE" && b == "BRAKES") || (a == "BRAKES" && b == "THROTTLE");
        let paddle = |s: &str| s == "GEARUP" || s == "GEARDN";
        let clash = self.boxes.iter().position(|d| {
            d.object.is_some_and(|x| x.index == o.index && self.device_index(x) == joy)
                && d.kind == kind
                && d.section != section
                && !pedals(section, d.section)
                && !(section == "SHIFTER" && paddle(d.section))
                && !(d.section == "SHIFTER" && paddle(section))
        });
        let kind_name = if o.axis { "Axis" } else { "Button" };
        if let Some(c) = clash {
            let label = self.label_of(c);
            self.text = format!("{kind_name} {} {}", o.index + 1, self.tr("is already assigned$ALREADY_ASSIGNED"));
            if !label.is_empty() {
                self.text += &format!(" to \"{label}\"");
            }
            if wanted == Kind::Button && old > 0 {
                self.attempts += 1;
                self.text += "\n\n";
                self.text += &self.tr("Press again to re-assign.");
            }
            if self.attempts <= 1 {
                return;
            }
            self.attempts = 0;
            self.reset_box(c, true);
        }
        self.reset_box(e, true);
        let key = self.boxes[e].key;
        self.text = format!("{kind_name} {} {}", o.index + 1, self.tr("assigned"));
        let (guid, name) = (self.devices[at].reading.instance.clone(), self.devices[at].reading.name.clone());
        let b = &mut self.boxes[e];
        b.device_index = joy;
        b.device_guid = guid.clone();
        b.device_name = name.clone();
        b.set_highlight(false);
        b.device_object = format!("{kind_name} {}", o.index + 1);
        b.set_object(Some(o));
        if let Some(k) = AXES.iter().position(|a| *a == section) {
            if k > 0 {
                self.reset_range(k - 1);
            }
            self.set_inverted(k, false);
            if k == 0 {
                self.write(section, "SCALE", "1");
            } else {
                self.write(section, "MAX", "1");
                self.write(section, "MIN", "-1");
            }
            if section == "HANDBRAKE" {
                let other = if wanted == Kind::Button { "AXLE" } else { "BUTTON" };
                let other = self.boxes.iter().position(|b| b.section == "HANDBRAKE" && b.key == other).expect("both handbrake boxes");
                self.reset_box(other, true);
            }
        }
        if let Some(part) = self.part(o) {
            part.assigned_to.push(e);
        }
        if let (Some(a), Some(b)) = (self.boxes[1].object, self.boxes[2].object) {
            self.set_combined(a == b);
        }
        self.set_mapping(joy, section, key, &o.index.to_string());
        self.disable_detection(true);
    }

    /// `SetMapping`.
    fn set_mapping(&mut self, joy: i32, section: &str, key: &str, value: &str) {
        let Some(d) = self.devices.iter().find(|d| d.index == joy) else { return };
        let (guid, name) = (d.reading.instance.clone(), d.reading.name.clone());
        let file = IniFile::new(format!("{}{guid}.ini", self.store));
        if let Err(e) = file.write(Some(section), Some(key), Some(value)) {
            self.failed = Some(format!("{e:?}"));
        }
        self.write("CONTROLLERS", &format!("CON{joy}"), &name);
        self.write("CONTROLLERS", &format!("PGUID{joy}"), &net::to_upper(&guid));
        self.write(section, "JOY", &joy.to_string());
        self.write(section, key, value);
    }

    /// The button that opens the wizard, its Apply (`WizardSave`) and its way out.
    pub fn wizard_open(&mut self) {
        if self.wizard_enabled {
            self.wizard.open();
        }
    }

    pub fn wizard_apply(&mut self) {
        if !self.wizard.visible {
            return;
        }
        let degrees = self.wizard.degrees.to_string();
        let scale = if self.wizard.invert_steering { "-1" } else { "1" };
        let (min, max) = (self.wizard.min, self.wizard.max);
        let pedal = |i: usize| (double_g15(remap(min[i])), double_g15(remap(max[i])));
        let none = || ("0".to_string(), "0".to_string());
        self.wizard_save("Steering", "STEER", "AXLE", None, none());
        self.wizard_save("Steering", "STEER", "LOCK", Some(&degrees), none());
        self.wizard_save("Steering", "STEER", "SCALE", Some(scale), none());
        self.wizard_save("PedalThrottle", "THROTTLE", "AXLE", None, pedal(0));
        self.wizard_save("PedalBrake", "BRAKES", "AXLE", None, pedal(1));
        self.wizard_save("PedalClutch", "CLUTCH", "AXLE", None, pedal(2));
        self.wizard_save("GearUp", "GEARUP", "BUTTON", None, none());
        self.wizard_save("GearDown", "GEARDN", "BUTTON", None, none());
        if self.wizard.assignments.iter().any(|a| a.0 == "Gear1") {
            self.wizard_save("Gear1", "SHIFTER", "ACTIVE", Some("1"), none());
            for (gear, key) in [
                ("Gear1", "GEAR_1"), ("Gear2", "GEAR_2"), ("Gear3", "GEAR_3"), ("Gear4", "GEAR_4"), ("Gear5", "GEAR_5"), ("Gear6", "GEAR_6"), ("Gear7", "GEAR_7"),
                ("GearR", "GEAR_R"),
            ] {
                self.wizard_save(gear, "SHIFTER", key, None, none());
            }
        }
        self.show_loaded();
        self.wizard.close();
    }

    /// `Wizardsavehelp`.
    fn wizard_save(&mut self, name: &str, section: &str, key: &str, value: Option<&str>, (min, max): (String, String)) {
        match self.wizard.assignments.iter().find(|a| a.0 == name).map(|a| a.1) {
            Some(Some((joy, _, index))) => {
                let value = value.map_or(index.to_string(), str::to_string);
                self.set_mapping(joy, section, key, &value);
                if key == "AXLE" {
                    self.write(section, "MIN", &min);
                    self.write(section, "MAX", &max);
                }
            }
            _ => self.write(section, key, "-1"),
        }
    }

    /// `UpdateAssignmentBoxes`.
    fn update_assignment_boxes(&mut self, o: Obj, value: i32) {
        let boxes = match self.part(o) {
            Some(part) => part.assigned_to.clone(),
            None => return,
        };
        for (i, b) in boxes.into_iter().enumerate() {
            if self.boxes[b].object != Some(o) {
                if let Some(part) = self.part(o) {
                    part.assigned_to.remove(i);
                }
                break;
            }
            self.boxes[b].update_marker(value);
        }
    }

    /// The pad's part of `PollDevices`; false: the window leaves the whole poll there.
    fn poll_pad(&mut self) -> bool {
        let Some(buttons) = self.pad else { return true };
        if self.method.as_deref() != Some("X360") {
            return true;
        }
        let any = buttons != 0;
        if self.detecting {
            let Some(e) = self.expecting.filter(|e| self.boxes[*e].kind == Kind::Xbox) else { return true };
            if !any {
                if !self.previous_pad.is_empty() {
                    self.attempts += 1;
                }
                self.previous_pad.clear();
                return true;
            }
            let flags = pad_flags(buttons);
            let (name, shown) = pad_name(&flags[0]);
            let whole = if name == shown { name.to_string() } else { format!("{name},{shown}") };
            if self.previous_pad == whole && self.attempts == 0 {
                return false;
            }
            self.previous_pad = whole;
            let section = self.boxes[e].section;
            if let Some(c) = self.boxes.iter().position(|d| d.section != section && d.ini_value == name && d.key == "XBOXBUTTON") {
                let label = self.label_of(c);
                self.text = format!("{shown} is already assigned");
                if !label.is_empty() {
                    self.text += &format!(" to \"{label}\"");
                }
                self.text += "\n\n";
                self.text += &self.tr("Press again to re-assign.");
                if self.attempts <= 2 {
                    return false;
                }
                self.attempts = 0;
                self.reset_box(c, true);
            }
            self.write(section, "XBOXBUTTON", name);
            let b = &mut self.boxes[e];
            b.set_highlight(false);
            b.device_object = shown.into();
            b.device_name = "Xbox".into();
            b.set_ini_value(name);
            self.disable_detection(true);
        }
        if !self.detecting {
            let active: Vec<String> = if any { pad_flags(buttons).iter().map(|f| pad_name(f).0.to_string()).collect() } else { Vec::new() };
            for b in self.boxes.iter_mut().filter(|b| b.key == "XBOXBUTTON") {
                let on = active.contains(&b.ini_value);
                b.update_marker(if on { 128 } else { 0 });
            }
        }
        true
    }

    // ---- boxes

    /// `FindLabelText`.
    fn label_of(&self, b: usize) -> String {
        match self.boxes[b].label {
            "" | "Gated Shifter" => self.boxes[b].label.to_string(),
            label => self.tr(label),
        }
    }

    /// `ControllerAssignmentBox.Reset`.
    fn reset_box(&mut self, b: usize, tell: bool) {
        self.boxes[b].device_index = -1;
        self.boxes[b].device_guid.clear();
        if let Some(o) = self.boxes[b].object {
            let list = self.part(o).map(|p| p.assigned_to.clone()).unwrap_or_default();
            // the window removes while it goes through the list: only the first goes
            let stale = list.iter().position(|i| !self.boxes[*i].is_assigned());
            if let Some(part) = self.part(o) {
                if let Some(i) = stale {
                    part.assigned_to.remove(i);
                }
                if let Some(i) = part.assigned_to.iter().position(|x| *x == b) {
                    part.assigned_to.remove(i);
                }
            }
            self.boxes[b].set_object(None);
        }
        let x = &mut self.boxes[b];
        x.device_name.clear();
        x.device_object.clear();
        x.set_ini_value("-1");
        x.click_shown = true;
        if tell {
            // ResetThrottleBrakes, ResetAssignment
            let (section, key, kind) = (x.section, x.key, x.kind);
            if key == "AXLE" && (section == "THROTTLE" || section == "BRAKES") {
                self.set_combined(false);
            }
            self.write(section, key, "-1");
            if section != "SHIFTER" && matches!(kind, Kind::Axis | Kind::Button) {
                self.write(section, "JOY", "-1");
            }
        }
    }

    /// A click on a box (`AssignmentMouseDown`).
    pub fn click(&mut self, section: &str, key: &str) {
        let Some(b) = self.find(section, key) else { return };
        self.detecting = true;
        if self.expecting == Some(b) {
            return;
        }
        for i in 0..self.boxes.len() {
            if i != b && self.boxes[i].highlight {
                self.boxes[i].set_highlight(false);
                if !self.boxes[i].is_assigned() {
                    self.reset_box(i, true);
                }
            }
        }
        self.boxes[b].set_highlight(true);
        self.expecting = Some(b);
        if self.boxes[b].kind == Kind::Axis {
            self.movement = [[0; 8]; 64];
        }
        self.text = self.tr(match self.boxes[b].kind {
            Kind::Axis => {
                "Please move the axis you'd like to assign to this control\\n\\nPress ESC to cancel$PLEASE_MOVE_AXIS"
            }
            Kind::Key => "Please press the key you'd like to assign to this control\\n\\nPress ESC to cancel$PLEASE_PRESS_KEY",
            Kind::Button | Kind::Xbox => "Please press the button you'd like to assign to this control\\n\\nPress ESC to cancel$PLEASE_PRESS_BUTTON",
        });
    }

    /// The cross of a bound box.
    pub fn delete(&mut self, section: &str, key: &str) {
        if let Some(b) = self.find(section, key) {
            self.reset_box(b, true);
        }
    }

    fn find(&self, section: &str, key: &str) -> Option<usize> {
        self.boxes.iter().position(|b| b.section == section && b.key == key)
    }

    fn exit_assignment(&mut self, clear: bool) {
        let Some(e) = self.expecting else { return };
        self.boxes[e].set_highlight(false);
        if !self.boxes[e].is_assigned() {
            self.reset_box(e, true);
        }
        self.disable_detection(clear);
    }

    fn disable_detection(&mut self, clear: bool) {
        self.detecting = false;
        if clear {
            self.text.clear();
        }
        self.expecting = None;
    }

    /// `ControllerSetupKeyDown`: a key by WPF's name; `system`: with Alt (or F10).
    pub fn key(&mut self, name: &str, system: bool) {
        if !self.detecting {
            return;
        }
        if name == "Escape" && !system {
            self.exit_assignment(true);
            return;
        }
        let Some(e) = self.expecting.filter(|e| self.boxes[*e].kind == Kind::Key) else { return };
        if !system && REFUSED.contains(&name) {
            return;
        }
        // VirtualKeyFromKey: the left and right keys, not the old common codes 16..18
        let Some(vk) = KEYS.iter().find(|k| k.1 == name && !(16..=18).contains(&k.0)).map(|k| k.0 as u32) else { return };
        let formatted = format!("0x{vk:X}");
        let (section, key) = (self.boxes[e].section, self.boxes[e].key);
        let label = key_label(name, key_of(vk).1);
        let clash = self
            .boxes
            .iter()
            .position(|d| d.section == "KEYBOARD" && d.ini_value == formatted && d.key != key)
            .or_else(|| self.boxes.iter().position(|d| d.section != section && d.ini_value == formatted && d.key == "KEY"));
        if let Some(c) = clash {
            let other = self.label_of(c);
            self.text = format!("The {label} key is already assigned");
            if !other.is_empty() {
                self.text += &format!(" to \"{other}\"");
            }
            self.text += "\n\n";
            self.text += &self.tr("Press again to re-assign.");
            self.attempts += 1;
            if self.attempts <= 1 {
                return;
            }
            self.attempts = 0;
            self.reset_box(c, true);
        }
        let b = &mut self.boxes[e];
        b.set_highlight(false);
        b.device_object = label;
        b.device_name = "Keyboard".into();
        b.set_ini_value(&formatted);
        self.write(section, key, &format!("{formatted}; {}", if system { "System" } else { name }));
        self.disable_detection(true);
    }

    /// `SetAssignmentBoxes`: what `controls.ini` binds.
    fn set_assignment_boxes(&mut self, display: bool) {
        for i in 0..self.boxes.len() {
            let (section, key) = (self.boxes[i].section, self.boxes[i].key);
            if !matches!(self.boxes[i].kind, Kind::Key | Kind::Xbox) {
                continue;
            }
            let text = self.read(section, key);
            if text == "-1" || text.is_empty() {
                continue;
            }
            let b = &mut self.boxes[i];
            if b.kind == Kind::Key {
                let vk = u32::from_str_radix(&text.replace("0x", ""), 16).unwrap_or(0);
                let (name, character) = key_of(vk);
                b.device_object = key_label(name, character);
                b.device_name = "Keyboard".into();
                b.set_ini_value(&text);
            } else {
                // VKMapInv
                let upper = net::to_upper(&text);
                let found = PAD_NAMES.iter().find(|m| format!("{},{}", m.1, m.2).contains(&format!("{upper},")));
                let (name, shown) = found.map_or((upper.as_str(), upper.as_str()), |m| (m.1, m.2));
                b.device_object = shown.into();
                b.device_name = "Xbox".into();
                b.set_ini_value(name);
            }
        }
        let keys = self.ini.keys("CONTROLLERS").unwrap_or_default();
        let method = self.read("HEADER", "INPUT_METHOD");
        if keys.is_empty() && method == "WHEEL" && display {
            self.notices.push(Notice::Error("Please configure your controls before proceeding.".into()));
        }
        let categories = self.ini.categories().unwrap_or_default();
        let mut used = Vec::new();
        for con in keys.iter().filter(|k| k.starts_with("CON")) {
            let joy = con.replace("CON", "");
            let name = self.read("CONTROLLERS", con);
            let mut any = false;
            for category in &categories {
                if self.read(category, "JOY") != joy {
                    continue;
                }
                any = true;
                for b in self.boxes.iter_mut().filter(|b| b.section == category) {
                    b.device_index = joy.parse().unwrap_or(-1);
                    b.device_name = name.clone();
                }
            }
            if any {
                used.push((joy, name));
            }
        }
        if used.is_empty() {
            if display {
                self.notices.push(Notice::Error(
                    match method.as_str() {
                        "KEYBOARD" => "Input method set to keyboard.",
                        "X360" => "Input method set to XBOX 360 gamepad.",
                        _ => "Please configure your controls before proceeding.",
                    }
                    .into(),
                ));
            }
            return;
        }
        let mut missing = String::new();
        for (joy, name) in used {
            let Some(at) = self.devices.iter().position(|d| d.reading.name == name && d.index.to_string() == joy) else {
                missing += &format!("{name} not connected.\n\n");
                continue;
            };
            self.loading = true;
            let free: Vec<usize> = (0..self.boxes.len()).filter(|i| self.boxes[*i].object.is_none()).collect();
            for i in free {
                let b = &self.boxes[i];
                if b.device_name != name || b.device_index.to_string() != joy {
                    continue;
                }
                let (section, key) = (b.section, b.key);
                if key != "AXLE" && key != "BUTTON" && !key.starts_with("GEAR_") {
                    continue;
                }
                let control = self.read(section, key);
                let axis = key == "AXLE";
                if section == "SHIFTER" {
                    let on = self.read("SHIFTER", "ACTIVE") == "1";
                    self.set_tick(SHIFTER_TICK, on);
                }
                let d = &self.devices[at];
                let count = if axis { d.axes.len() } else { d.buttons.len() };
                if let Some(index) = (0..count).find(|n| n.to_string() == control) {
                    let (o, guid) = (Obj { device: d.id, axis, index }, d.reading.instance.clone());
                    let b = &mut self.boxes[i];
                    b.device_object = format!("{} {}", if axis { "Axis" } else { "Button" }, index + 1);
                    b.set_object(Some(o));
                    b.device_guid = guid;
                    b.update_marker(b.marker);
                    if let Some(part) = self.part(o) {
                        part.assigned_to.push(i);
                    }
                }
                if !axis {
                    continue;
                }
                match section {
                    "STEER" => {
                        let on = self.read("STEER", "SCALE").contains('-');
                        self.set_inverted(0, on);
                    }
                    "THROTTLE" => {
                        self.limits[0] = (self.read_double("THROTTLE", "MIN"), self.read_double("THROTTLE", "MAX"));
                        self.set_inverted(1, self.limits[0].1 < self.limits[0].0);
                        let same = |k: &str| self.read("THROTTLE", k) == self.read("BRAKES", k);
                        let both = same("JOY") && same("AXLE");
                        self.set_combined(both);
                    }
                    "CLUTCH" => {
                        self.limits[2] = (self.read_double("CLUTCH", "MIN"), self.read_double("CLUTCH", "MAX"));
                        self.set_inverted(3, self.limits[2].1 < self.limits[2].0);
                    }
                    "HANDBRAKE" => {
                        self.limits[3] = (self.read_double("HANDBRAKE", "MIN"), self.read_double("HANDBRAKE", "MAX"));
                        self.set_inverted(4, self.limits[3].1 < self.limits[3].0);
                    }
                    _ => self.limits[1].1 = self.read_double("BRAKES", "MAX"),
                }
                // (outside the brakes' own braces in the launcher: every axis does it)
                self.limits[1].0 = self.read_double("BRAKES", "MIN");
                self.set_inverted(2, self.limits[1].1 < self.limits[1].0);
            }
            self.loading = false;
        }
        if !missing.is_empty() && display {
            self.notices.push(Notice::Error(missing));
        }
    }

    // ---- settings

    /// `InvertedCheckboxChanged`: the tick boxes beside the axes.
    fn set_inverted(&mut self, k: usize, on: bool) {
        if self.inverted[k] == on {
            return;
        }
        self.inverted[k] = on;
        if self.loading {
            return;
        }
        self.boxes[k].inverted = Some(on);
        if k == 0 {
            self.write("STEER", "SCALE", if on { "-1" } else { "1" });
            return;
        }
        if self.combined {
            if k == 1 && self.inverted[1] {
                self.set_inverted(2, false);
            }
            if k == 2 && self.inverted[2] {
                self.set_inverted(1, false);
            }
            if !self.inverted[2] && !self.inverted[1] {
                self.set_inverted(1, true);
            }
            self.write("THROTTLE", "MIN", "0.0001");
            self.write("BRAKES", "MIN", "0.0001");
            let max = |on: bool| if on { "-1" } else { "1" };
            self.write("THROTTLE", "MAX", max(self.inverted[1]));
            self.write("BRAKES", "MAX", max(self.inverted[2]));
            return;
        }
        let (max, min) = (self.read_double(AXES[k], "MAX"), self.read_double(AXES[k], "MIN"));
        self.write(AXES[k], "MAX", &double_g15(min));
        self.write(AXES[k], "MIN", &double_g15(max));
        self.set_control_range(k - 1);
    }

    /// `CombinedThrottleChanged`.
    fn set_combined(&mut self, on: bool) {
        if self.combined == on {
            return;
        }
        self.combined = on;
        if self.loading {
            return;
        }
        if on {
            self.set_inverted(1, true);
            self.set_inverted(2, false);
            self.write("THROTTLE", "MIN", "0.0001");
            self.write("BRAKES", "MIN", "0.0001");
            self.write("THROTTLE", "MAX", "-1");
            self.write("BRAKES", "MAX", "1");
            for r in [0, 1] {
                self.set_thumb(r, true, 100.0);
                self.set_thumb(r, false, 0.0);
            }
        } else {
            let min = |on: bool| if on { "1" } else { "-1" };
            self.write("THROTTLE", "MIN", min(self.inverted[1]));
            self.write("BRAKES", "MIN", min(self.inverted[2]));
        }
        self.ranges[0].enabled = !on;
        self.ranges[1].enabled = !on;
    }

    fn set_tick(&mut self, i: usize, on: bool) {
        if self.ticks[i] == on {
            return;
        }
        self.ticks[i] = on;
        if !self.loading {
            self.write(TICKS[i].1, TICKS[i].2, if on { "1" } else { "0" });
        }
    }

    /// `InvertFFChanged`.
    fn set_invert_ff(&mut self, on: bool) {
        if self.invert_ff == on {
            return;
        }
        self.invert_ff = on;
        let gain = self.read("STEER", "FF_GAIN").replace('-', "");
        self.write("STEER", "FF_GAIN", &if on { format!("-{gain}") } else { gain });
    }

    /// A tick box by its name.
    pub fn check(&mut self, name: &str, on: bool) {
        match name {
            "InvertSteering" => self.set_inverted(0, on),
            "InvertThrottle" => self.set_inverted(1, on),
            "InvertBrakes" => self.set_inverted(2, on),
            "InvertClutch" => self.set_inverted(3, on),
            "InvertHandbrake" => self.set_inverted(4, on),
            "InvertFFB" => self.set_invert_ff(on),
            _ => {
                let name = if name == "CombineKeyboardWheel1" { "CombineKeyboardWheel" } else { name };
                if let Some(i) = TICKS.iter().position(|t| t.0 == name) {
                    self.set_tick(i, on);
                }
            }
        }
    }

    /// A slider's `ValueChanged` handler.
    fn slider_changed(&mut self, i: usize) {
        if self.reading_settings || !self.sliders_bound {
            return;
        }
        let Slider { value, tag } = self.sliders[i].clone();
        // (the wheel's degrees go out while the thumb still moves)
        if i != WHEEL_DEGREES && tag == Some(true) {
            return;
        }
        let (_, _, _, _, section, key, scale) = SLIDERS[i];
        let mut v = if scale == 100.0 { value / 100.0 } else { value };
        if i == FFB_GAIN && self.invert_ff {
            v = 0.0 - v;
        }
        self.write(section, key, &double_g15(v));
    }

    fn set_slider(&mut self, i: usize, value: f64) {
        let value = SLIDERS[i].1.max(SLIDERS[i].2.min(value));
        if self.sliders[i].value != value {
            self.sliders[i].value = value;
            self.slider_changed(i);
        }
    }

    /// A slider moved by the player to `value`: the thumb dragged there, or (`drag` off) a click on
    /// its track or an arrow key.
    pub fn slide(&mut self, name: &str, value: f64, drag: bool) {
        let Some(i) = SLIDERS.iter().position(|s| s.0 == name) else { return };
        let (_, min, max, tick, ..) = SLIDERS[i];
        let snapped = snap(value, min, max, tick);
        if drag {
            self.sliders[i].tag = Some(true);
        }
        self.set_slider(i, snapped);
        if drag {
            self.sliders[i].tag = Some(false);
            self.slider_changed(i);
        }
    }

    /// `ResetValues`.
    fn reset_range(&mut self, r: usize) {
        self.set_thumb(r, false, 0.0);
        self.set_thumb(r, true, 100.0);
    }

    /// `LowerValue` / `UpperValue` set: the thumb moves, drags the other along, and tells the
    /// window when it has ever been dragged.
    fn set_thumb(&mut self, r: usize, upper: bool, value: f64) {
        let held = 0f64.max(100f64.min(value));
        let range = &mut self.ranges[r];
        let slider = if upper {
            range.upper = value;
            &mut range.upper_slider
        } else {
            range.lower = value;
            &mut range.lower_slider
        };
        if *slider == held {
            return;
        }
        *slider = held;
        let (low, high) = (range.lower_slider, range.upper_slider);
        let tag = if upper { range.upper_tag } else { range.lower_tag };
        if upper && high < low {
            self.set_thumb(r, false, high);
        } else if !upper && high < low {
            self.set_thumb(r, true, low);
        }
        if tag == Some(false) {
            self.limits_changed(r);
        }
    }

    /// A thumb of a two-thumb slider dragged by the player.
    pub fn range(&mut self, name: &str, upper: bool, value: f64) {
        let Some(r) = RANGES.iter().position(|x| x.0 == name) else { return };
        let tag = |w: &mut ControlsWindow, on| {
            if upper {
                w.ranges[r].upper_tag = Some(on);
            } else {
                w.ranges[r].lower_tag = Some(on);
            }
        };
        tag(self, true);
        self.set_thumb(r, upper, snap(value, 0.0, 100.0, 1.0));
        tag(self, false);
        self.limits_changed(r);
    }

    /// `extractControlRange`.
    fn limits_changed(&mut self, r: usize) {
        if self.reading_settings {
            return;
        }
        let max = 1.0 - (100.0 - self.ranges[r].upper) / 50.0;
        let min = 1.0 - self.ranges[r].lower / 50.0;
        let (max, min) = if self.inverted[r + 1] { (0.0 - max, min) } else { (max, 0.0 - min) };
        self.write(RANGES[r].1, "MAX", &double_g15(max));
        self.write(RANGES[r].1, "MIN", &double_g15(min));
    }

    /// `SetControlRange`.
    fn set_control_range(&mut self, r: usize) -> (f64, f64) {
        let (max, min) = (self.read_double(RANGES[r].1, "MAX"), self.read_double(RANGES[r].1, "MIN"));
        let (high, low) = if max > min { (1.0, -1.0) } else { (-1.0, 1.0) };
        let remap = |v: f64| 0.0 + (v - low) * (100.0 - 0.0) / (high - low);
        self.set_thumb(r, true, remap(max));
        self.set_thumb(r, false, remap(min));
        (min, max)
    }

    /// `ReadSettingsFromIniFile`.
    fn read_settings(&mut self) {
        self.reading_settings = true;
        let plain = |w: &ControlsWindow, i: usize| number(&w.read(SLIDERS[i].4, SLIDERS[i].5));
        for i in 0..SLIDERS.len() {
            let value = match i {
                // Int32.TryParse
                WHEEL_DEGREES => net::trim(&self.read("STEER", "LOCK")).parse::<i32>().unwrap_or(0) as f64,
                FFB_GAIN => (plain(self, i) * 100.0).abs(),
                // these are parsed without turning a comma into a point
                2 | 6 | 7 | 8 | 9 => plain(self, i) * 100.0,
                10 => plain(self, i),
                _ => {
                    let v = self.read_double(SLIDERS[i].4, SLIDERS[i].5);
                    if SLIDERS[i].6 == 100.0 { v * 100.0 } else { v }
                }
            };
            self.set_slider(i, value);
        }
        // (the shifter's tick is read where its gears are)
        for i in 1..TICKS.len() {
            let on = self.read(TICKS[i].1, TICKS[i].2) == "1";
            self.set_tick(i, on);
        }
        if plain(self, FFB_GAIN) < 0.0 {
            self.set_invert_ff(true);
        }
        let same = |w: &ControlsWindow, k: &str| w.read("THROTTLE", k) == w.read("BRAKES", k) && w.read("THROTTLE", k) != "-1";
        let combined = same(self, "JOY") && same(self, "AXLE");
        for r in if combined { 2 } else { 0 }..4 {
            self.limits[r] = self.set_control_range(r);
        }
        self.sliders_bound = true;
        self.reading_settings = false;
    }

    // ---- tabs, presets

    /// The input method's tab (`ControllerTypesSelectionChanged`).
    pub fn set_method(&mut self, method: &str) {
        if self.method.as_deref() != Some(method) && ["WHEEL", "X360", "KEYBOARD"].contains(&method) {
            self.method = Some(method.into());
            self.method_selected();
        }
    }

    fn method_selected(&mut self) {
        let Some(method) = self.method.clone() else { return };
        self.wizard_enabled = method == "WHEEL" && !self.devices.is_empty();
        if !self.loading {
            self.write("HEADER", "INPUT_METHOD", &method);
        }
    }

    /// A page of the tabs inside: the selection bubbles up to the method's tabs, which write again.
    pub fn set_tab(&mut self, tabs: &str, page: usize) {
        match self.tabs.iter_mut().find(|t| t.0 == tabs) {
            Some(t) if t.1 == page => return,
            Some(t) => t.1 = page,
            None if page == 0 => return,
            None => self.tabs.push((tabs.into(), page)),
        }
        self.method_selected();
    }

    fn list_folder(&self, presets: bool) -> String {
        format!("{}{}\\", self.store, if presets { "presets" } else { "savedsetups" })
    }

    /// `GetAvailableSavefiles`: names and files.
    pub fn list(&self, presets: bool) -> Vec<(String, String)> {
        let folder = self.list_folder(presets);
        net::list(&folder, false).unwrap_or_default().into_iter().map(|f| (f.replace(&folder, "").replace(".ini", ""), f)).collect()
    }

    /// `BtnLoad_MouseDown` of a list.
    pub fn load(&mut self, presets: bool, name: &str) {
        let Some((name, file)) = self.list(presets).into_iter().find(|l| l.0 == name) else { return };
        let ini = self.ini.path.clone();
        if net::file_exists(&file) {
            if let Err(e) = net::copy(&file, &ini) {
                self.failed = Some(e.to_string());
                return;
            }
        }
        if let Err(e) = appini::merge(&self.default_ini, &ini) {
            self.failed = Some(format!("{e:?}"));
        }
        self.show_loaded();
        self.text = format!("{name} {}", self.tr("loaded"));
    }

    /// `ControllerConfigList_OnSaveFileLoaded`.
    fn show_loaded(&mut self) {
        self.loading = true;
        for b in 0..self.boxes.len() {
            self.reset_box(b, false);
        }
        let method = self.read("HEADER", "INPUT_METHOD");
        if self.method.as_deref() != Some(&method) && ["WHEEL", "X360", "KEYBOARD"].contains(&method.as_str()) {
            self.method = Some(method);
            self.method_selected();
        }
        self.loading = false;
        self.set_assignment_boxes(true);
        self.read_settings();
        self.exit_assignment(false);
    }

    /// `BtnSave_MouseDown` with a name in the box.
    pub fn save(&mut self, name: &str) {
        let name = clean_file_name(net::trim(name));
        if name.is_empty() {
            return;
        }
        if net::file_exists(&self.ini.path) {
            if let Err(e) = net::copy(&self.ini.path, &format!("{}{name}.ini", self.list_folder(false))) {
                self.failed = Some(e.to_string());
                return;
            }
        }
        self.exit_assignment(false);
        self.text = format!("{name} {}", self.tr("saved"));
    }

    /// `BtnDelete_MouseDown` of the saved list.
    pub fn remove(&mut self, name: &str) {
        if let Some((_, file)) = self.list(false).into_iter().find(|l| l.0 == name) {
            if let Err(e) = net::remove_file(&file) {
                self.failed = Some(e.to_string());
            }
        }
    }

    /// One thing a player does, as the page and the checks' scripts write it (`CLICK STEER AXLE`);
    /// false: no such thing.
    pub fn act(&mut self, line: &str) -> bool {
        let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
        let mut words = rest.split(' ');
        let mut word = || words.next().unwrap_or("");
        let (a, b, c) = (word(), word(), word());
        let value = |s: &str| s.parse::<f64>().ok().filter(|v| v.is_finite());
        match verb {
            "METHOD" => self.set_method(a),
            "TAB" => self.set_tab(a, b.parse().unwrap_or(0)),
            "CLICK" => self.click(a, b),
            "DELETE" => self.delete(a, b),
            "KEY" => self.key(a, false),
            "SYSKEY" => self.key(a, true),
            // the same by the key's virtual-key code
            "VK" | "SYSVK" => self.key(key_of(a.parse().unwrap_or(0)).0, verb == "SYSVK"),
            "SLIDER" | "STEP" => {
                if let Some(v) = value(b) {
                    self.slide(a, v, verb == "SLIDER");
                }
            }
            "RANGE" => {
                if let Some(v) = value(c) {
                    self.range(a, b == "upper", v);
                }
            }
            "CHECK" => self.check(a, b == "1"),
            "PRESET" => self.load(true, rest),
            "SAVED" => self.load(false, rest),
            "SAVE" | "SAVEOVER" => self.save(rest),
            "REMOVE" => self.remove(rest),
            "WIZARD" => self.wizard_open(),
            "WIZBACK" => self.wizard.go_back(),
            "WIZEXIT" => self.wizard.close(),
            "WIZAPPLY" => self.wizard_apply(),
            _ => return false,
        }
        true
    }

    // ---- what the page and the checks see

    fn box_inverted(&self, i: usize) -> bool {
        match self.boxes[i].inverted {
            Some(on) => on,
            // (the handbrake's is bound to the clutch's)
            None if i < 5 => self.inverted[i.min(3)],
            None => false,
        }
    }

    fn check_state(&self) -> Vec<(&'static str, bool)> {
        vec![
            ("CombineThrottle", self.combined),
            ("InvertSteering", self.inverted[0]),
            ("InvertThrottle", self.inverted[1]),
            ("InvertBrakes", self.inverted[2]),
            ("InvertClutch", self.inverted[3]),
            ("InvertHandbrake", self.inverted[4]),
            ("HShifterEnable", self.ticks[0]),
            ("InvertFFB", self.invert_ff),
            ("Understeer", self.ticks[1]),
            ("HalfRate", self.ticks[2]),
            ("CombineKeyboardWheel", self.ticks[3]),
            ("CombineKeyboardWheel1", self.ticks[3]),
            ("cbUseMouseSteer", self.ticks[4]),
            ("cbUseMouseThrottleBrakes", self.ticks[5]),
        ]
    }

    /// The state as the oracle writes it (tools/launcher_oracle/Controls.cs).
    pub fn lines(&self) -> Vec<String> {
        let yes = |on: bool| if on { "True" } else { "False" };
        let mut o = vec![
            format!("text {}", self.text.replace('\\', "\\\\").replace('\n', "\\n")),
            format!("method {} wizard {}", self.method.as_deref().unwrap_or("-"), yes(self.wizard_enabled)),
        ];
        for d in &self.devices {
            o.push(format!("device {} {} {} {} 0", d.index, d.reading.name, d.axes.len(), d.buttons.len()));
        }
        for (i, b) in self.boxes.iter().enumerate() {
            o.push(format!(
                "box {} {} |{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                b.section,
                b.key,
                b.device_object,
                b.device_name,
                b.ini_value,
                yes(b.highlight),
                yes(b.object.is_some()),
                b.marker,
                yes(b.activity),
                yes((i == 1 || i == 2) && self.combined),
                yes(self.box_inverted(i)),
                if b.click_shown { "Visible" } else { "Hidden" }
            ));
        }
        for (s, d) in self.sliders.iter().zip(&SLIDERS) {
            o.push(format!("slider {} {}", d.0, double_r(s.value)));
        }
        for (name, on) in self.check_state() {
            o.push(format!("check {name} {}", yes(on)));
        }
        for (r, d) in self.ranges.iter().zip(&RANGES) {
            o.push(format!("range {} {} {} {} {} {}", d.0, double_r(r.lower), double_r(r.upper), double_r(r.lower_slider), double_r(r.upper_slider), yes(r.enabled)));
        }
        for presets in [false, true] {
            let names: Vec<String> = self.list(presets).into_iter().map(|l| l.0).collect();
            o.push(format!("list {} {}", if presets { "presets" } else { "saved" }, names.join("|")));
        }
        o.push(self.wizard.line());
        o
    }

    /// What the page draws.
    pub fn view(&self) -> Value {
        let mut v = Value::obj();
        v.set("text", Value::str(self.failed.as_ref().map_or(self.text.clone(), |f| format!("{f}\n{}", self.text))));
        v.set("method", Value::str(self.method.clone().unwrap_or_default()));
        v.set("pad", Value::Bool(self.pad.is_some()));
        v.set("waiting", Value::Bool(self.detecting));
        let array = |items: Vec<Value>| Value::Array(items);
        v.set(
            "devices",
            array(
                self.devices
                    .iter()
                    .map(|d| {
                        let mut x = Value::obj();
                        x.set("name", Value::str(d.reading.name.clone()));
                        x.set("axes", array(d.axes.iter().map(|p| Value::str(p.current.to_string())).collect()));
                        x.set("buttons", array(d.buttons.iter().map(|p| Value::Bool(p.current != 0)).collect()));
                        x
                    })
                    .collect(),
            ),
        );
        let mut boxes = Value::obj();
        for (i, b) in self.boxes.iter().enumerate() {
            let mut x = Value::obj();
            x.set("label", Value::str(if b.section == "SHIFTER" { b.key.replace("GEAR_", "") } else { self.label_of(i) }));
            x.set("object", Value::str(b.device_object.clone()));
            x.set("device", Value::str(b.device_name.clone()));
            x.set("waiting", Value::Bool(b.highlight));
            x.set("free", Value::Bool(b.click_shown));
            x.set("live", Value::Bool(b.object.is_some()));
            x.set("active", Value::Bool(b.activity));
            x.set("value", Value::str(b.marker.to_string()));
            x.set("half", Value::Bool((i == 1 || i == 2) && self.combined));
            x.set("inverted", Value::Bool(self.box_inverted(i)));
            boxes.set(&format!("{}/{}", b.section, b.key), x);
        }
        v.set("boxes", boxes);
        let mut sliders = Value::obj();
        for (s, d) in self.sliders.iter().zip(&SLIDERS) {
            // the value, and the slider's smallest, largest and step
            sliders.set(d.0, array([s.value, d.1, d.2, d.3].map(|n| Value::str(double_r(n))).to_vec()));
        }
        v.set("sliders", sliders);
        let mut checks = Value::obj();
        for (name, on) in self.check_state() {
            checks.set(name, Value::Bool(on));
        }
        v.set("checks", checks);
        let mut ranges = Value::obj();
        for (r, d) in self.ranges.iter().zip(&RANGES) {
            let mut x = Value::obj();
            x.set("lower", Value::str(double_r(r.lower_slider)));
            x.set("upper", Value::str(double_r(r.upper_slider)));
            x.set("enabled", Value::Bool(r.enabled));
            ranges.set(d.0, x);
        }
        v.set("ranges", ranges);
        v.set("can_wizard", Value::Bool(self.wizard_enabled));
        let mut wizard = Value::obj();
        wizard.set("visible", Value::Bool(self.wizard.visible));
        wizard.set("stage", Value::str(format!("{:?}", self.wizard.stage)));
        wizard.set("continue", Value::Bool(self.wizard.continue_shown));
        wizard.set("back", Value::Bool(self.wizard.back_shown));
        wizard.set("redo", Value::Bool(self.wizard.redo_shown));
        wizard.set("degrees", Value::str(self.wizard.degrees_text.clone()));
        wizard.set("assigned", array(self.wizard.assignments.iter().filter(|a| a.1.is_some()).map(|a| Value::str(a.0)).collect()));
        v.set("wizard", wizard);
        let mut labels = Value::obj();
        for (key, text) in &self.language {
            labels.set(key, Value::str(text.clone()));
        }
        v.set("labels", labels);
        for presets in [false, true] {
            v.set(if presets { "presets" } else { "saved" }, array(self.list(presets).into_iter().map(|l| Value::str(l.0)).collect()));
        }
        v
    }
}
