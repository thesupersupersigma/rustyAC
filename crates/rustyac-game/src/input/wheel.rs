// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Assetto Corsa (acs.exe, Kunos Simulazioni).

//! Wheels and other DirectInput controllers: AC's `DICarControl` (DICarControl.obj) with its
//! axis and button bindings, ported from the disassembly
//! (`re/scratch/task11/spec_wheel_ffb.md` sections 3 and 4), on top of [`super::dinput`].
//!
//! Not ported: the rev LEDs. The force's arithmetic (`sendFF` down to DirectInput's magnitude and
//! the damper's coefficients, with the post-processor) is held against acs.exe's by `car_oracle ff-micro`.

use rustyac_math::powf;
use rustyac_physics::car::{CarControls, CarControlsInput, VibrationDef};
use rustyac_physics::curve::Curve;
use rustyac_physics::data::ini::IniReader;

use super::bindings::Bindings;
use super::dinput::{DiState, DirectInput};
use super::ini::ControlsIni;
use super::Extra;

/// The pedals' dead zone (`0x3ca3d70a`).
const DEAD_ZONE: f32 = 0.02;

/// AC's `DIControlAxis`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    pub joy: i32,
    /// `AXLE`: 0..7, -1 = none.
    pub index: i32,
    pub minv: f32,
    pub maxv: f32,
    /// The axis has shown a value other than 0 (before that it reports 0: a pedal at rest
    /// must not read as half pressed before the device's first real sample).
    pub has_moved: bool,
}

impl Axis {
    /// `DIControlAxis::load` @ 0x140081990. A missing key is 0, not -1.
    pub fn load(ini: &ControlsIni, section: &str, min_max: bool) -> Axis {
        Axis {
            joy: ini.get_int(section, "JOY"),
            index: ini.get_int(section, "AXLE"),
            minv: if min_max { ini.get_float(section, "MIN") } else { 0.0 },
            maxv: if min_max { ini.get_float(section, "MAX") } else { 0.0 },
            has_moved: false,
        }
    }

    pub const NONE: Axis = Axis { joy: -1, index: -1, minv: 0.0, maxv: 0.0, has_moved: false };

    /// `DIControlAxis::getValue` @ 0x140081910 on the device's state (`None`: no such device).
    pub fn get_value(&mut self, state: Option<&DiState>, normalized: bool) -> f32 {
        let (Some(state), 0..=7) = (state, self.index) else { return 0.0 };
        let v = state.axes[self.index as usize];
        if !self.has_moved {
            self.has_moved = v < 0.0 || v > 0.0;
            if !self.has_moved {
                return 0.0;
            }
        }
        if !normalized {
            return v;
        }
        let range = self.maxv - self.minv;
        if !(range < 0.0 || range > 0.0) {
            return 0.0;
        }
        (v - self.minv) / range
    }
}

/// AC's `DIControlButton`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Button {
    pub joy: i32,
    /// `BUTTON`: 0..127, -1 = none.
    pub index: i32,
    pub key: i32,
    pub combine_with_keyboard: bool,
}

impl Button {
    pub const NONE: Button = Button { joy: -1, index: -1, key: -1, combine_with_keyboard: false };

    /// `DIControlButton::load` @ 0x140081cc0.
    pub fn load(ini: &ControlsIni, section: &str) -> Button {
        Button {
            joy: ini.get_int(section, "JOY"),
            index: ini.get_int(section, "BUTTON"),
            key: ini.get_hex(section, "KEY"),
            combine_with_keyboard: ini.has_section("ADVANCED") && ini.get_int("ADVANCED", "COMBINE_WITH_KEYBOARD_CONTROL") > 0,
        }
    }

    /// Only if the file has the section (the constructor's optional buttons).
    pub fn load_optional(ini: &ControlsIni, section: &str) -> Button {
        if ini.has_section(section) {
            Button::load(ini, section)
        } else {
            Button::NONE
        }
    }

    /// The button is down on its device, or its key is down (keys only count with
    /// `COMBINE_WITH_KEYBOARD_CONTROL`).
    pub fn pressed(&self, di: &dyn Fn(i32) -> Option<DiState>, key_down: &dyn Fn(i32) -> bool) -> bool {
        let device = (0..128).contains(&self.index) && di(self.joy).is_some_and(|state| state.buttons[self.index as usize] != 0);
        device || (self.combine_with_keyboard && self.key != -1 && key_down(self.key))
    }
}

/// AC's `Trigger::keepSteady` @ 0x14023b3c0: a press stays true for `limit` seconds whatever
/// the button does meanwhile (`[STEER] DEBOUNCING_MS`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Trigger {
    pub accumulator: f32,
    pub limit: f32,
}

impl Trigger {
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn keep_steady(&mut self, dt: f32, input: bool) -> bool {
        let idle = !(self.accumulator < 0.0 || self.accumulator > 0.0);
        if input && idle {
            self.accumulator = dt;
            return true;
        }
        if idle {
            return false;
        }
        self.accumulator += dt;
        if self.accumulator >= self.limit {
            self.accumulator = 0.0;
        }
        true
    }
}

/// AC's `DIShifter`: the H-pattern shifter of `[SHIFTER]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shifter {
    /// It drives now: the automatic gearbox aid switches it off and on.
    pub is_active: bool,
    /// `isShifterPrefered`: the file has `ACTIVE=1`.
    pub is_preferred: bool,
    pub joy: i32,
    /// `GEAR_R`, `GEAR_1` ... `GEAR_7`; -1 = none.
    pub buttons: [i32; 8],
}

impl Shifter {
    pub const NONE: Shifter = Shifter { is_active: false, is_preferred: false, joy: -1, buttons: [-1; 8] };

    /// `DICarControl::initShifter` @ 0x1400807f0: with `ACTIVE=0` nothing else is read; a missing
    /// `GEAR_n` is button 0.
    pub fn load(ini: &ControlsIni) -> Shifter {
        if ini.get_int("SHIFTER", "ACTIVE") == 0 {
            return Shifter::NONE;
        }
        Shifter {
            is_active: true,
            is_preferred: true,
            joy: ini.get_int("SHIFTER", "JOY"),
            buttons: ["GEAR_R", "GEAR_1", "GEAR_2", "GEAR_3", "GEAR_4", "GEAR_5", "GEAR_6", "GEAR_7"].map(|key| ini.get_int("SHIFTER", key)),
        }
    }

    /// The gear request: 0 reverse, 1 neutral (nothing held, or no such device), 2 first ...; of
    /// several held gears the last counts.
    fn requested_gear(&self, state: Option<&DiState>) -> i32 {
        let Some(state) = state else { return 1 };
        let held = |n: &i32| *n != -1 && Shifter::byte(state, *n) != 0;
        match self.buttons.iter().rposition(held) {
            None => 1,
            Some(0) => 0,
            Some(gear) => gear as i32 + 1,
        }
    }

    /// `state.buttons[n]` as the class reads it, unchecked: the axes lie before the buttons, the
    /// hats behind them.
    fn byte(state: &DiState, n: i32) -> u8 {
        match n {
            -32..0 => state.axes[(n + 32) as usize / 4].to_le_bytes()[(n + 32) as usize % 4],
            0..128 => state.buttons[n as usize],
            128..144 => state.povs[(n - 128) as usize / 4].to_le_bytes()[(n - 128) as usize % 4],
            // unproven: the game reads its own pointers and heap there, other bytes every run
            _ => 0,
        }
    }

    /// A button number outside the device's state ([`Shifter::byte`]).
    fn unproven(&self) -> bool {
        self.buttons.iter().any(|n| !(-32..144).contains(n))
    }
}

fn sat(x: f32) -> f32 {
    if x > 1.0 {
        1.0
    } else if x < 0.0 {
        0.0
    } else if x.is_nan() {
        0.0
    } else {
        x
    }
}

/// The sign `getProcessedFF` multiplies by (`comiss` with 0): above 0: 1, 0: 0, below or not a number: -1.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn post_sign(v: f32) -> f32 {
    if v > 0.0 {
        1.0
    } else if !(v < 0.0) && !v.is_nan() {
        0.0
    } else {
        -1.0
    }
}

/// `FFPostProcessor` (`DICarControl` +0xa88): Documents' `cfg/ff_post_process.ini`, read by its
/// constructor 0x140279560 (it ships `[HEADER] ENABLED=0`).
#[derive(Clone, Debug, PartialEq)]
pub struct FfPostProcessor {
    pub enabled: bool,
    /// `[GAMMA] VALUE`
    pub gamma: f32,
    /// `FFPostProcessType`: 0 gamma, 1 LUT, set by `[HEADER] TYPE`. The constructor never sets it
    /// for another `TYPE`: the game reads whatever memory held, zero here (gamma 1, the force
    /// as it was, but -0 and 0 both give 0).
    pub kind: i32,
    /// `[LUT] CURVE`
    pub lut: Curve,
}

impl Default for FfPostProcessor {
    fn default() -> FfPostProcessor {
        FfPostProcessor { enabled: false, gamma: 1.0, kind: 0, lut: Curve::new() }
    }
}

impl FfPostProcessor {
    /// The constructor's reading (`None` or a file that does not read: off). `Err`: a value the
    /// game's `INIReader` throws on.
    pub fn from_ini(ini: Option<&IniReader>) -> Result<FfPostProcessor, String> {
        let mut p = FfPostProcessor::default();
        let Some(ini) = ini.filter(|ini| ini.ready) else { return Ok(p) };
        p.enabled = ini.get_int("HEADER", "ENABLED")? != 0;
        if p.enabled {
            let kind = ini.get_string("HEADER", "TYPE");
            if kind == "GAMMA" {
                p.gamma = ini.get_float("GAMMA", "VALUE")?;
                p.kind = 0;
            }
            if kind == "LUT" {
                p.lut = ini.get_curve("LUT", "CURVE")?;
                p.kind = 1;
            }
        }
        Ok(p)
    }

    /// `FFPostProcessor::getProcessedFF` @ 0x140279a80.
    pub fn processed(&self, v: f32) -> f32 {
        if !self.enabled {
            return v;
        }
        match self.kind {
            0 => post_sign(v) * powf(v.abs(), self.gamma),
            1 => self.lut.get_value(v.abs()) * post_sign(v),
            _ => v,
        }
    }
}

/// DirectInput's damper coefficient (`InputDevice::sendFF` 0x14023fac6, `cvttss2si`, no clamp:
/// beyond an i32 or not a number it is `i32::MIN`).
pub fn damper_coefficient(damper: f32) -> i32 {
    let x = damper * 10000.0;
    if (-2147483648.0..2147483648.0).contains(&x) {
        x as i32
    } else {
        i32::MIN
    }
}

/// The `DICONDITION` the damper's `SetParameters` gets: offset, both coefficients, both
/// saturations (full), dead band.
pub fn damper_condition(damper: f32) -> [i32; 6] {
    let c = damper_coefficient(damper);
    [0, c, c, 10000, 10000, 0]
}

/// `DIEP_START | DIEP_DIRECTION | DIEP_TYPESPECIFICPARAMS | DIEP_GAIN`: the damper's first update
/// (its `DIEFFECT` gain 10000).
pub const DAMPER_START: u32 = 0x2000_0144;
/// `DIEP_TYPESPECIFICPARAMS`: every later one.
pub const DAMPER_UPDATE: u32 = 0x100;

/// A device's damper effect (`InputDevice::isDamperStarted` +0xc9, `lastDampGain` +0xd0).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DamperState {
    pub started: bool,
    pub last: f32,
}

impl DamperState {
    /// `InputDevice::sendFF`'s damper half: the `SetParameters` flags when it is called (the
    /// first time; then only when the value changed, a value that is not a number never), and
    /// the value kept either way.
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn update(&mut self, damper: f32) -> Option<u32> {
        let flags = if !self.started {
            self.started = true;
            Some(DAMPER_START)
        } else if damper < self.last || damper > self.last {
            Some(DAMPER_UPDATE)
        } else {
            None
        };
        self.last = damper;
        flags
    }
}

/// `LogitechSteeringWheel::WheelData` as `InputDevice::setG27Leds` 0x14023fb80 hands it to
/// `IDirectInputDevice8::Escape` (`DIEFFESCAPE` size 40, command 0, these 20 bytes in, nothing
/// out): size 20, version 1, the rpm, the rpm of the first light, the red line.
pub fn g27_wheel_data(rpm: f32, first: f32, red_line: f32) -> [u8; 20] {
    let mut data = [0u8; 20];
    for (k, word) in [20u32, 1, rpm.to_bits(), first.to_bits(), red_line.to_bits()].into_iter().enumerate() {
        data[4 * k..4 * k + 4].copy_from_slice(&word.to_le_bytes());
    }
    data
}

/// `InputDevice::lightCounter` (+0xd8, 0 from the constructor): `setG27Leds` sends only when
/// the device is open and more than 50 calls went by since the last send (the send itself sets it to 0 uncounted: one call in 52).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct G27Leds {
    pub counter: i32,
}

impl G27Leds {
    /// One `setG27Leds`: does this call send?
    pub fn due(&mut self, open: bool) -> bool {
        if open && self.counter > 50 {
            self.counter = 0;
            true
        } else {
            self.counter = self.counter.wrapping_add(1);
            false
        }
    }

    /// `~InputDevice` 0x14023f4a0 sets the counter to 100 and sends `setG27Leds(0, 10, 20)`:
    /// the lights go out on every open device.
    pub const OFF: (f32, f32, f32) = (0.0, 10.0, 20.0);
}

/// Linux: the five `RPM1..5` lights `hid-lg4ff` gives a G27 / G29 (bit k = `RPM<k+1>`) from
/// `setG27Leds`' values. unproven: Logitech's Windows driver turns the escape into lights in
/// its own code; this is what the SDK's names say (the first light at `first`, all five at the
/// red line, evenly between).
pub fn lg4ff_leds(rpm: f32, first: f32, red_line: f32) -> u8 {
    let step = (red_line - first) / 4.0;
    (0..5).filter(|k| rpm >= first + *k as f32 * step).fold(0, |mask, k| mask | 1 << k)
}

/// `PhysicsEngine`'s constructor 0x140262430: `system/cfg/assetto_corsa.ini [FF_EXPERIMENTAL]
/// DAMPER_MIN_LEVEL, DAMPER_GAIN` (`damperMinValue`, `damperGain`), read whether the section is
/// there or not (a missing key: 0). `Err`: a value the game throws on.
pub fn damper_keys(system: &IniReader) -> Result<(f32, f32), String> {
    Ok((system.get_float("FF_EXPERIMENTAL", "DAMPER_MIN_LEVEL")?, system.get_float("FF_EXPERIMENTAL", "DAMPER_GAIN")?))
}

/// AC's `DICarControl`.
#[derive(Clone, Debug, PartialEq)]
pub struct DiCarControl {
    pub steer: Axis,
    pub gas: Axis,
    pub brake: Axis,
    pub clutch: Axis,
    pub hand_brake_axis: Axis,
    pub gear_up: Button,
    pub gear_dn: Button,
    pub hand_brake: Button,
    pub headlights: Button,
    /// `glanceLeft`, `glanceRight`, `glanceBack`: the camera's look buttons.
    pub glance: [Button; 3],
    pub brake_balance_up: Button,
    pub brake_balance_dn: Button,
    pub kers: Button,
    pub drs: Button,
    pub abs_up: Button,
    pub abs_dn: Button,
    pub tc_up: Button,
    pub tc_dn: Button,
    /// Engine brake up / down, MGU-K delivery up / down, MGU-K recovery up / down, MGU-H mode.
    pub hybrid: [Button; 7],
    pub shift_up_trigger: Trigger,
    pub shift_dn_trigger: Trigger,
    pub shifter: Shifter,
    pub steer_scale: f32,
    /// `[STEER] STEER_GAMMA`
    pub linearity: f32,
    /// Half of `[STEER] LOCK`, degrees.
    pub steer_lock: f32,
    pub speed_sensitivity: f32,
    /// `STEER_FILTER / 0.003`: times `dt` it is the share of the way taken per step.
    pub steer_filter: f32,
    pub brake_gamma: f32,
    pub ff_gain: f32,
    /// `[STEER] FILTER_FF`, for the physics.
    pub ff_filter: f32,
    /// `[FF_ENHANCEMENT] CURBS, ROAD, SLIPS, ABS`
    pub curbs_gain: f32,
    pub gforce_gain: f32,
    pub slips_gain: f32,
    pub abs_gain: f32,
    /// `[FF_ENHANCEMENT_2] UNDERSTEER`, for the physics.
    pub use_fake_understeer_ff: bool,
    pub min_ff: f32,
    pub center_boost_gain: f32,
    pub center_boost_range: f32,
    pub ff_counter: i32,
    /// `FF_SKIP_STEPS`: the force goes out every `ff_interval + 1` steps.
    pub ff_interval: i32,
    /// `system/cfg/assetto_corsa.ini [SOFT_LOCK] ENABLED`: past the car's lock the wheel gets full
    /// force back towards it.
    pub use_soft_lock: bool,
    /// `ICarControlsProvider::ffEnabled` (+0x8): on from the constructor; off sends only the vibrations.
    pub ff_enabled: bool,
    pub current_vibration: f32,
    /// The steering before its clamp to -1..1.
    pub current_lock: f32,
    pub last_speed: f32,
    /// `ffPostProcessor` (+0xa88)
    pub post_processor: FfPostProcessor,
}

impl DiCarControl {
    /// `DICarControl::DICarControl` @ 0x14007ddd0, the `controls.ini` part.
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn from_ini(ini: &ControlsIni) -> DiCarControl {
        let zero_means = |value: f32, default: f32| if value < 0.0 || value > 0.0 { value } else { default };
        let limit = ini.get_float("STEER", "DEBOUNCING_MS") * 0.001;
        let enhancement = ini.has_section("FF_ENHANCEMENT");
        let tweaks = ini.has_section("FF_TWEAKS");
        DiCarControl {
            steer: Axis::load(ini, "STEER", false),
            gas: Axis::load(ini, "THROTTLE", true),
            brake: Axis::load(ini, "BRAKES", true),
            clutch: Axis::load(ini, "CLUTCH", true),
            hand_brake_axis: Axis::load(ini, "HANDBRAKE", true),
            gear_up: Button::load(ini, "GEARUP"),
            gear_dn: Button::load(ini, "GEARDN"),
            hand_brake: Button::load_optional(ini, "HANDBRAKE"),
            headlights: Button::load_optional(ini, "ACTION_HEADLIGHTS"),
            glance: ["GLANCELEFT", "GLANCERIGHT", "GLANCEBACK"].map(|section| Button::load_optional(ini, section)),
            brake_balance_up: Button::load_optional(ini, "BALANCEUP"),
            brake_balance_dn: Button::load_optional(ini, "BALANCEDN"),
            kers: Button::load_optional(ini, "KERS"),
            drs: Button::load_optional(ini, "DRS"),
            abs_up: Button::load_optional(ini, "ABSUP"),
            abs_dn: Button::load_optional(ini, "ABSDN"),
            tc_up: Button::load_optional(ini, "TCUP"),
            tc_dn: Button::load_optional(ini, "TCDN"),
            hybrid: crate::input::bindings::HYBRID_SECTIONS.map(|section| Button::load_optional(ini, section)),
            shift_up_trigger: Trigger { accumulator: 0.0, limit },
            shift_dn_trigger: Trigger { accumulator: 0.0, limit },
            shifter: Shifter::load(ini),
            steer_scale: zero_means(ini.get_float("STEER", "SCALE"), 1.0),
            linearity: zero_means(ini.get_float("STEER", "STEER_GAMMA"), 1.0),
            steer_lock: zero_means(ini.get_float("STEER", "LOCK") * 0.5, 200.0),
            speed_sensitivity: ini.get_float("STEER", "SPEED_SENSITIVITY"),
            steer_filter: ini.get_float("STEER", "STEER_FILTER") / 0.003,
            brake_gamma: zero_means(ini.get_float("BRAKES", "GAMMA"), 1.0),
            ff_gain: ini.get_float("STEER", "FF_GAIN"),
            ff_filter: {
                let v = ini.get_float("STEER", "FILTER_FF");
                if v > 1.0 {
                    1.0
                } else if v < 0.0 {
                    0.0
                } else {
                    v
                }
            },
            curbs_gain: if enhancement { ini.get_float("FF_ENHANCEMENT", "CURBS") } else { 0.0 },
            gforce_gain: if enhancement { ini.get_float("FF_ENHANCEMENT", "ROAD") } else { 0.0 },
            slips_gain: if enhancement { ini.get_float("FF_ENHANCEMENT", "SLIPS") } else { 0.0 },
            abs_gain: if ini.has_key("FF_ENHANCEMENT", "ABS") { ini.get_float("FF_ENHANCEMENT", "ABS") } else { 0.0 },
            use_fake_understeer_ff: ini.has_section("FF_ENHANCEMENT_2") && ini.get_int("FF_ENHANCEMENT_2", "UNDERSTEER") != 0,
            min_ff: if tweaks { ini.get_float("FF_TWEAKS", "MIN_FF") } else { 0.0 },
            center_boost_gain: if tweaks { ini.get_float("FF_TWEAKS", "CENTER_BOOST_GAIN") } else { 0.0 },
            center_boost_range: if tweaks { ini.get_float("FF_TWEAKS", "CENTER_BOOST_RANGE") } else { 0.1 },
            ff_counter: 0,
            // 1 until `read_system` reads `system/cfg/assetto_corsa.ini [FORCE_FEEDBACK] FF_SKIP_STEPS`
            // (it ships as 0)
            ff_interval: if ini.has_section("FF_SKIP_STEPS") { ini.get_int("FF_SKIP_STEPS", "VALUE") } else { 1 },
            use_soft_lock: false,
            ff_enabled: true,
            current_vibration: 0.0,
            current_lock: 0.0,
            last_speed: 0.0,
            post_processor: FfPostProcessor::default(),
        }
    }

    /// `DICarControl::onAutoShifterChanged` @ 0x140080e20.
    pub fn on_auto_shifter_changed(&mut self, on: bool) {
        self.shifter.is_active = !on && (self.shifter.is_preferred || self.shifter.is_active);
    }

    /// `DICarControl::acquireControls` @ 0x14007fe70. `di` gives the state of a `JOY`
    /// number; `shifter_supported`: `CarControls::isShifterSupported`.
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn acquire_controls(
        &mut self,
        di: &dyn Fn(i32) -> Option<DiState>,
        controls: &mut CarControls,
        extra: &mut Extra,
        dt: f32,
        input: &CarControlsInput,
        shifter_supported: bool,
        key_down: &dyn Fn(i32) -> bool,
    ) {
        self.last_speed = input.speed;
        // steering
        let mut x = self.steer.get_value(di(self.steer.joy).as_ref(), false) * self.steer_scale;
        if self.linearity < 1.0 || self.linearity > 1.0 {
            let p = powf(x.abs(), self.linearity);
            let s = if x > 0.0 {
                1.0
            } else if x >= 0.0 {
                0.0
            } else {
                -1.0
            };
            x = s * p;
        }
        if self.steer_lock > input.steer_lock {
            x *= self.steer_lock / input.steer_lock;
        }
        if self.speed_sensitivity < 0.0 || self.speed_sensitivity > 0.0 {
            x /= self.speed_sensitivity * input.speed + 1.0;
        }
        if self.steer_filter > 0.0 {
            let prev = controls.steer;
            let k = sat(self.steer_filter * dt);
            x = (x - prev) * k + prev;
        }
        self.current_lock = x;
        controls.steer = if x > 1.0 {
            1.0
        } else if !(x >= -1.0) {
            -1.0
        } else {
            x
        };
        // pedals
        let pedal = |v: f32| if !(v >= DEAD_ZONE) { 0.0 } else { sat(v) };
        controls.gas = pedal(self.gas.get_value(di(self.gas.joy).as_ref(), true));
        controls.brake = sat(powf(pedal(self.brake.get_value(di(self.brake.joy).as_ref(), true)), self.brake_gamma));
        let mut v = self.clutch.get_value(di(self.clutch.joy).as_ref(), true);
        if !(v >= DEAD_ZONE) {
            v = 0.0;
        }
        controls.clutch = sat(1.0 - v);
        // not AC's: a pressed pedal can tell the automatic clutch aid to stand back (`clutch_override`)
        extra.clutch_pressed = v > 0.0;
        let b = self.hand_brake.pressed(di, key_down) as i32 as f32;
        controls.hand_brake = sat(self.hand_brake_axis.get_value(di(self.hand_brake_axis.joy).as_ref(), true) + b);
        // gears: the H-pattern's lever (the paddles' flags and triggers then stay as they are)
        if self.shifter.is_active && shifter_supported {
            controls.requested_gear_index = self.shifter.requested_gear(di(self.shifter.joy).as_ref());
        } else {
            // the paddles, each press held for the debouncing time
            controls.requested_gear_index = -1;
            let none: &dyn Fn(i32) -> bool = &|_| false;
            let up = self.shift_up_trigger.keep_steady(dt, self.gear_up.pressed(di, none));
            controls.gear_up = up || (self.gear_up.combine_with_keyboard && self.gear_up.key != -1 && key_down(self.gear_up.key));
            let dn = self.shift_dn_trigger.keep_steady(dt, self.gear_dn.pressed(di, none));
            controls.gear_dn = dn || (self.gear_dn.combine_with_keyboard && self.gear_dn.key != -1 && key_down(self.gear_dn.key));
        }
        // level buttons
        extra.brake_balance_dn = self.brake_balance_dn.pressed(di, key_down);
        extra.brake_balance_up = self.brake_balance_up.pressed(di, key_down);
        controls.kers = self.kers.pressed(di, key_down);
        controls.drs = self.drs.pressed(di, key_down);
        extra.tc_dn = self.tc_dn.pressed(di, key_down);
        extra.tc_up = self.tc_up.pressed(di, key_down);
        extra.abs_dn = self.abs_dn.pressed(di, key_down);
        extra.abs_up = self.abs_up.pressed(di, key_down);
        let hybrid = self.hybrid.each_ref().map(|button| button.pressed(di, key_down));
        extra.engine_brake_up = hybrid[0];
        extra.engine_brake_dn = hybrid[1];
        extra.mguk_delivery_up = hybrid[2];
        extra.mguk_delivery_dn = hybrid[3];
        extra.mguk_recovery_up = hybrid[4];
        extra.mguk_recovery_dn = hybrid[5];
        extra.mguh_mode = hybrid[6];
    }

    /// The force feedback app's jobs on `ffUpgrades` (0 curbs, 1 road, 2 slips, 3 ABS).
    pub fn set_ff_upgrade(&mut self, which: usize, value: f32) {
        match which {
            0 => self.curbs_gain = value,
            1 => self.gforce_gain = value,
            2 => self.slips_gain = value,
            3 => self.abs_gain = value,
            _ => {}
        }
    }

    /// `DICarControl::setVibrations` @ 0x140081010: the mix that is added to the steering force.
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn set_vibrations(&mut self, d: &VibrationDef) {
        let mut x = self.gforce_gain * d.gforce;
        x += self.curbs_gain * d.curbs;
        x += self.slips_gain * d.slips;
        x += self.abs_gain * d.abs;
        self.current_vibration = if x > 1.0 {
            1.0
        } else if x >= -1.0 {
            x
        } else {
            -1.0
        };
    }

    /// `DICarControl::sendFF` @ 0x140080e40 up to the device: centre boost, minimum force,
    /// skipped steps, gains, the post-processor. `raw_steer` is the steering axis as the device
    /// reports it. Returns the force (-1..1 before the device's clamp) and the damper for the
    /// device when they are due.
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn send_ff(&mut self, mut ff: f32, damper: f32, raw_steer: f32, user_gain: f32) -> Option<(f32, f32)> {
        let a = raw_steer.abs();
        if self.center_boost_gain < 0.0 || self.center_boost_gain > 0.0 {
            let r = self.center_boost_range;
            if a < r {
                // inside the range the force is replaced, not raised: gain x (1 - a / range)
                ff *= (1.0 - a / r) * self.center_boost_gain;
            }
        }
        let m = sat((self.last_speed * 3.6 - 1.0) * 0.2) * self.min_ff;
        if ff.abs() < m {
            let s = if ff > 0.0 {
                1.0
            } else if ff >= 0.0 {
                0.0
            } else {
                -1.0
            };
            ff = s * m;
        }
        if self.ff_counter < self.ff_interval {
            self.ff_counter += 1;
            return None;
        }
        self.ff_counter = 0;
        if !self.ff_enabled {
            ff = 0.0;
        }
        // (0x140080f54) past the lock: full force towards the centre, the damper at 1
        if self.use_soft_lock && self.current_lock.abs() > 1.0 {
            return Some((if self.current_lock > 0.0 { 1.0 } else { -1.0 }, 1.0));
        }
        Some((self.post_processor.processed(((ff + self.current_vibration) * self.ff_gain) * user_gain), damper))
    }

    /// The constructor's `system/cfg/assetto_corsa.ini` part (`None`: the file cannot be read):
    /// `[FORCE_FEEDBACK] FF_SKIP_STEPS` unless `controls` has its own `[FF_SKIP_STEPS]`, and
    /// `[SOFT_LOCK] ENABLED` where the section is there.
    pub fn read_system(&mut self, system: Option<&ControlsIni>, controls: &ControlsIni) {
        let Some(system) = system else { return };
        if !controls.has_section("FF_SKIP_STEPS") {
            self.ff_interval = system.get_int("FORCE_FEEDBACK", "FF_SKIP_STEPS");
        }
        if system.has_section("SOFT_LOCK") {
            self.use_soft_lock = system.get_int("SOFT_LOCK", "ENABLED") != 0;
        }
    }

    /// The constructor's last word: one wheel gets fewer forces, whatever the files say.
    pub fn check_device(&mut self, steer_device_name: &str) {
        if steer_device_name == "SideWinder Force Feedback Wheel (USB)" {
            println!("WARNING: SideWinder Force Feedback Wheel (USB) detected, forcing ffInterval to 4");
            self.ff_interval = 4;
        }
    }
}

/// DirectInput's axis slots by name, as `AXLE` numbers them.
const AXIS_NAMES: [&str; 8] = ["X", "Y", "Z", "Rx", "Ry", "Rz", "slider 0", "slider 1"];

/// A wheel whose axes are known on Linux, for a wheel that has no bindings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnownWheel {
    pub name: &'static str,
    /// `AXLE` slots (the steering is X); -1: none.
    pub gas: i32,
    pub brake: i32,
    pub clutch: i32,
    /// Degrees from lock to lock, as `[STEER] LOCK`.
    pub lock: f32,
    pub source: &'static str,
}

/// The layout of a Logitech wheel that Linux's `hid-logitech` driver (lg4ff) reads in its native
/// mode, by product GUID.
#[cfg(not(windows))]
pub fn known_wheel(pguid: &str) -> Option<KnownWheel> {
    // SDL 3.4.20's HIDAPI copy of lg4ff (`SDL_hidapi_lg4ff.c`, "by Michal Malý, Simon Wood",
    // from hid-lg4ff.c) numbers each wheel's report bytes as the kernel's evdev order does; with
    // the pedals' bytes in the report as throttle, brake, clutch that is: G25 / G27 / G29
    // throttle Z, brake Rz, clutch Y; Driving Force GT and Pro throttle Y, brake Rz.
    // shortcut: which byte is which pedal is the kernel's lg4ff (combined pedals = throttle minus
    // brake) and hid-lg.c (the Pro: "throttle (Y) and brake (RZ)") as remembered, not re-read
    // (no network here); a tester's G29 confirms it (docs/platforms.md 13.11, round 2)
    // Lock: 900 degrees, lg4ff's range at start (SDL's SDL_HIDAPI_LG4FF_RANGE default).
    const LG4FF: &str = "Linux's hid-logitech lg4ff layout";
    let (name, gas, brake, clutch) = match pguid {
        "C24F046D-0000-0000-0000-504944564944" => ("Logitech G29", 2, 5, 1),
        "C29B046D-0000-0000-0000-504944564944" => ("Logitech G27", 2, 5, 1),
        "C299046D-0000-0000-0000-504944564944" => ("Logitech G25", 2, 5, 1),
        "C29A046D-0000-0000-0000-504944564944" => ("Logitech Driving Force GT", 1, 5, -1),
        "C298046D-0000-0000-0000-504944564944" => ("Logitech Driving Force Pro", 1, 5, -1),
        _ => return None,
    };
    Some(KnownWheel { name, gas, brake, clutch, lock: 900.0, source: LG4FF })
}

/// Force feedback as it went, for the log and the end report.
#[derive(Clone, Debug, Default)]
struct FfStats {
    updates: u64,
    /// The largest magnitude sent (DirectInput's ten-thousandths of the wheel's strength).
    largest: i32,
    errors: u64,
    first_error: Option<String>,
    /// The one-time lines already printed (bits of `FF_SAID_*`).
    said: u8,
}

const FF_SAID_IDLE: u8 = 1;
const FF_SAID_GAIN: u8 = 2;
const LEDS_SAID: u8 = 4;

/// The DirectInput devices with AC's wheel class on top.
pub struct WheelDevice {
    pub di: DirectInput,
    pub control: DiCarControl,
    /// Force feedback is on (`[RUSTYAC] FFB`, a wheel that has it, and it could be set up).
    pub ffb: bool,
    /// `Bindings::ffb_cap`: the share of the wheel's strength no force goes beyond (1: none).
    ff_cap: f32,
    /// What happened while the devices were set up, for the console.
    pub notes: Vec<String>,
    /// The steering axis as it was at the last look (to see whether somebody turns it).
    last_axes: [f32; 3],
    moved: bool,
    force_on: bool,
    ff_stats: FfStats,
}

// SAFETY: the DirectInput objects are created, used and dropped on the physics thread only;
// the struct is moved there inside the driver before any call is made.
unsafe impl Send for WheelDevice {}

impl WheelDevice {
    /// Opens DirectInput and binds AC's wheel class to it. `None` only if DirectInput itself
    /// cannot be opened.
    pub fn open(bindings: &Bindings, window: isize, ffb: bool) -> Option<WheelDevice> {
        let di = match DirectInput::open(window) {
            Ok(di) => di,
            Err(message) => {
                eprintln!("WARNING: {message}");
                return None;
            }
        };
        // SDL lists devices in another order than DirectInput: `JOY` numbers come from `[CONTROLLERS]`
        #[cfg(not(windows))]
        let di = di.ordered(&bindings.ini);
        let mut control = DiCarControl::from_ini(&bindings.ini);
        let system = rustyac_content::install::ac_root().and_then(|root| ControlsIni::load(&root.join("system/cfg/assetto_corsa.ini")).ok());
        control.read_system(system.as_ref(), &bindings.ini);
        let mut notes = Vec::new();
        let usable = |joy: i32| di.state(joy).is_some();
        if !usable(control.steer.joy) {
            // the bindings do not name a device that is there (and is not an Xbox pad)
            control.steer = Axis::NONE;
            if !usable(control.shifter.joy) {
                // (the lever of a device that is not there would hold the car in neutral)
                control.shifter = Shifter::NONE;
            }
            if let Some(wheel) = di.devices.iter().find(|d| d.is_wheel && !d.is_xinput) {
                let joy = wheel.index as i32;
                control.clutch = Axis::NONE;
                control.hand_brake_axis = Axis::NONE;
                // pedals pressed = -1
                let pedal = |index: i32| Axis { joy, index, minv: 1.0, maxv: -1.0, has_moved: false };
                // (Windows: Logitech's own driver gives other axes; AC's presets put a G29's
                // throttle on Y and its clutch on a slider)
                #[cfg(not(windows))]
                let known = known_wheel(&wheel.pguid);
                #[cfg(windows)]
                let known = None::<KnownWheel>;
                if let Some(known) = known {
                    control.steer = Axis { joy, index: 0, ..Axis::NONE };
                    control.gas = pedal(known.gas);
                    control.brake = pedal(known.brake);
                    if known.clutch >= 0 {
                        control.clutch = pedal(known.clutch);
                    }
                    control.steer_lock = known.lock * 0.5;
                    notes.push(format!(
                        "\"{}\" has no bindings: it is a {}, whose axes Linux gives as wheel = X, throttle = {}, brake = {}{} ({}), {} degrees of lock. Set [STEER] / [THROTTLE] / [BRAKES] JOY={joy} and AXLE in rustyac_controls.ini to bind it otherwise",
                        wheel.name,
                        known.name,
                        AXIS_NAMES[known.gas as usize],
                        AXIS_NAMES[known.brake as usize],
                        if known.clutch >= 0 { format!(", clutch = {}", AXIS_NAMES[known.clutch as usize]) } else { String::new() },
                        known.source,
                        known.lock
                    ));
                } else {
                    // a guess at a wheel nobody has bound: wheel on X, throttle on Y, brake on Rz
                    // (the commonest layout)
                    control.steer = Axis { joy, index: 0, ..Axis::NONE };
                    control.gas = pedal(1);
                    control.brake = pedal(5);
                    notes.push(format!(
                        "\"{}\" has no bindings: guessing wheel = X axis, throttle = Y, brake = Rz. Set [STEER] / [THROTTLE] / [BRAKES] JOY={joy} and AXLE in rustyac_controls.ini to bind it properly",
                        wheel.name
                    ));
                }
                if !(control.ff_gain > 0.0) {
                    control.ff_gain = 1.0;
                }
            } else if di.devices.iter().any(|d| !d.is_xinput) {
                notes.push("a DirectInput controller is attached but [STEER] JOY in the bindings does not point at it: it is not used".to_string());
            }
        }
        if control.shifter.unproven() {
            notes.push(format!("unproven: [SHIFTER] has a button number outside -32..143 ({:?}): taken as not held (the game reads whatever lies in its memory there)", control.shifter.buttons));
        }
        if let Some(steer) = usize::try_from(control.steer.joy).ok().and_then(|k| di.devices.get(k)).filter(|_| control.steer.index >= 0) {
            control.check_device(&steer.name);
        }
        let post = rustyac_content::install::documents().and_then(|folder| IniReader::load(&folder.join("cfg/ff_post_process.ini")).ok());
        match FfPostProcessor::from_ini(post.as_ref()) {
            Ok(p) => {
                if p.enabled {
                    let how = match p.kind {
                        0 => format!("gamma {}", p.gamma),
                        _ => format!("a curve of {} points", p.lut.get_count()),
                    };
                    notes.push(format!("the force post-processor is on (cfg/ff_post_process.ini): {how}"));
                }
                control.post_processor = p;
            }
            Err(message) => notes.push(format!("cfg/ff_post_process.ini: {message}; the post-processor stays off (Assetto Corsa stops at this file)")),
        }
        let mut device = WheelDevice { di, control, ffb: false, ff_cap: bindings.ffb_cap, notes, last_axes: [0.0; 3], moved: false, force_on: false, ff_stats: FfStats::default() };
        if ffb {
            match device.steer_joy() {
                Some(joy) => match device.di.enable_ff(joy) {
                    Ok(made) => {
                        device.ffb = true;
                        let cap = if device.ff_cap < 1.0 { format!(", capped at {} % of the wheel's strength", device.ff_cap * 100.0) } else { String::new() };
                        device.notes.push(format!("force feedback ON{made}{cap}"));
                    }
                    Err(message) => device.notes.push(format!("no force feedback: {message}")),
                },
                None => device.notes.push("no wheel is bound, no force feedback".to_string()),
            }
        }
        Some(device)
    }

    /// The `JOY` number that steers, if a device is bound and open.
    pub fn steer_joy(&self) -> Option<i32> {
        (self.control.steer.index >= 0 && self.di.state(self.control.steer.joy).is_some()).then_some(self.control.steer.joy)
    }

    pub fn connected(&self) -> bool {
        self.steer_joy().is_some()
    }

    pub fn poll(&mut self) {
        self.di.poll();
        let axes = [self.control.steer, self.control.gas, self.control.brake].map(|axis| {
            self.di.state(axis.joy).filter(|_| (0..8).contains(&axis.index)).map(|s| s.axes[axis.index as usize]).unwrap_or(0.0)
        });
        self.moved = (0..3).any(|k| (axes[k] - self.last_axes[k]).abs() > 0.02);
        if self.moved {
            self.last_axes = axes;
        }
    }

    /// Is somebody at the wheel (an axis moving, a paddle held)?
    pub fn in_use(&self) -> bool {
        let di = |joy: i32| self.di.state(joy).copied();
        self.connected() && (self.moved || self.control.gear_up.pressed(&di, &|_| false) || self.control.gear_dn.pressed(&di, &|_| false))
    }

    pub fn acquire_controls(&mut self, controls: &mut CarControls, extra: &mut Extra, dt: f32, input: &CarControlsInput, shifter_supported: bool, key_down: &dyn Fn(i32) -> bool) {
        let di = &self.di;
        self.control.acquire_controls(&|joy| di.state(joy).copied(), controls, extra, dt, input, shifter_supported, key_down);
    }

    pub fn get_action(&self, action: i32, key_down: &dyn Fn(i32) -> bool) -> bool {
        let button = match action {
            0 => &self.control.glance[0],
            1 => &self.control.glance[1],
            4 => &self.control.headlights,
            9 => &self.control.glance[2],
            _ => return false,
        };
        button.pressed(&|joy| self.di.state(joy).copied(), key_down)
    }

    pub fn set_vibrations(&mut self, def: &VibrationDef) {
        self.control.set_vibrations(def);
    }

    /// The steering force of this step. Only a wheel that is driving gets any.
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn send_ff(&mut self, ff: f32, damper: f32, user_gain: f32, active: bool) {
        let Some(joy) = self.steer_joy() else { return };
        let raw = self.di.state(joy).map(|s| s.axes[self.control.steer.index.clamp(0, 7) as usize]).unwrap_or(0.0);
        let Some((out, damper)) = self.control.send_ff(ff, damper, raw, user_gain) else { return };
        if self.ffb {
            if !active {
                self.say_once(FF_SAID_IDLE, "force feedback: none while the keyboard or a pad drives; the wheel gets its force once it drives (turning it or pressing its pedals takes over)".to_string());
            } else if !(self.control.ff_gain > 0.0) || !(user_gain > 0.0) {
                let line = format!("force feedback: every force is 0: the gain is 0 (the bindings' [STEER] FF_GAIN {}, the car's own gain {user_gain})", self.control.ff_gain);
                self.say_once(FF_SAID_GAIN, line);
            }
            // (the cap, if any, is a share of the wheel's strength: the force is held there first)
            let sent = self.di.send_ff(joy, if active { if self.ff_cap < 1.0 { out.clamp(-1.0, 1.0) * self.ff_cap } else { out } } else { 0.0 });
            self.count_ff(sent);
            // (the damper is no force: the cap leaves it alone; a wheel that is not driving has none)
            if let Err(message) = self.di.send_damper(joy, if active { damper } else { 0.0 }) {
                self.count_ff(Err(message));
            }
            self.force_on = active;
        }
    }

    /// `DICarControl::setEngineRPM` 0x140081000: the steering device's rev lights (Logitech's
    /// escape on Windows, `hid-lg4ff`'s lights on Linux). The game ignores what the device says;
    /// rustyAC says the first refusal once.
    pub fn set_engine_rpm(&mut self, rpm: f32, first: f32, red_line: f32) {
        let Some(joy) = self.steer_joy() else { return };
        if let Err(message) = self.di.set_g27_leds(joy, rpm, first, red_line) {
            self.say_once(LEDS_SAID, format!("rev lights: {message}"));
        }
    }

    /// No force (paused, or the wheel is not driving).
    pub fn stop_ff(&mut self) {
        if self.ffb && self.force_on {
            if let Some(joy) = self.steer_joy() {
                let sent = self.di.send_ff(joy, 0.0);
                self.count_ff(sent);
                if let Err(message) = self.di.send_damper(joy, 0.0) {
                    self.count_ff(Err(message));
                }
            }
            self.force_on = false;
        }
    }

    /// `--ffb-test`: one force straight to the steering wheel (-1..1 of its strength),
    /// counted as the car's are.
    pub fn send_test_ff(&mut self, ff: f32) -> Result<Option<i32>, String> {
        let joy = self.steer_joy().ok_or("no wheel steers")?;
        let sent = self.di.send_ff(joy, ff);
        self.count_ff(sent.clone());
        self.force_on = true;
        sent
    }

    fn say_once(&mut self, what: u8, line: String) {
        if self.ff_stats.said & what == 0 {
            self.ff_stats.said |= what;
            println!("{line}");
        }
    }

    /// One send's outcome into the counts; the first force and the first error are printed.
    fn count_ff(&mut self, sent: Result<Option<i32>, String>) {
        let stats = &mut self.ff_stats;
        match sent {
            Ok(Some(magnitude)) => {
                stats.updates += 1;
                if magnitude != 0 && stats.largest == 0 {
                    println!("force feedback: the first force sent: {} % of the wheel's strength (DirectInput magnitude {magnitude})", magnitude as f32 / 100.0);
                }
                stats.largest = stats.largest.max(magnitude.abs());
            }
            Ok(None) => {}
            Err(message) => {
                stats.errors += 1;
                if stats.first_error.is_none() {
                    println!("force feedback: sending failed: {message}");
                    stats.first_error = Some(message);
                }
            }
        }
    }

    /// The end report's line (with force feedback asked for and set up).
    pub fn ff_report(&self) -> Option<String> {
        let stats = &self.ff_stats;
        let errors = match &stats.first_error {
            None => "none".to_string(),
            Some(first) => format!("{} (the first: {first})", stats.errors),
        };
        self.ffb.then(|| format!("force feedback: {} updates sent, largest {} %, errors: {errors}", stats.updates, stats.largest as f32 / 100.0))
    }
}

impl Drop for WheelDevice {
    fn drop(&mut self) {
        self.force_on = true;
        self.stop_ff();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The force of `send_ff` (no damper).
    fn sf(w: &mut DiCarControl, ff: f32, raw_steer: f32, user_gain: f32) -> Option<f32> {
        w.send_ff(ff, 0.0, raw_steer, user_gain).map(|(force, _)| force)
    }

    fn bits(x: f32) -> u32 {
        x.to_bits()
    }

    fn state(axis0: f32) -> DiState {
        let mut s = DiState::default();
        s.axes[0] = axis0;
        s
    }

    const NO_KEYS: &dyn Fn(i32) -> bool = &|_| false;

    #[cfg(not(windows))]
    #[test]
    fn known_logitech_wheels_have_linuxs_layout() {
        let g29 = known_wheel("C24F046D-0000-0000-0000-504944564944").unwrap();
        assert_eq!((g29.gas, g29.brake, g29.clutch, g29.lock), (2, 5, 1, 900.0));
        assert_eq!(known_wheel("C299046D-0000-0000-0000-504944564944").map(|w| (w.gas, w.brake, w.clutch)), Some((2, 5, 1)));
        assert_eq!(known_wheel("C298046D-0000-0000-0000-504944564944").map(|w| (w.gas, w.brake, w.clutch)), Some((1, 5, -1)));
        // a G920 is not an lg4ff wheel (HID++): no known layout, the plain guess
        assert_eq!(known_wheel("C262046D-0000-0000-0000-504944564944"), None);
    }

    #[test]
    fn an_axis_rescales_and_waits_for_its_first_move() {
        // spec 9.B.5, 6
        let value = |minv: f32, maxv: f32, raw: f32| Axis { joy: 0, index: 0, minv, maxv, has_moved: true }.get_value(Some(&state(raw)), true);
        assert_eq!((value(-1.0, 1.0, -1.0), value(-1.0, 1.0, 1.0)), (0.0, 1.0));
        assert_eq!(bits(value(-1.0, 1.0, 0.5)), 0x3f400000);
        assert_eq!(bits(value(-1.0, 1.0, 3333.0 * 0.0001)), 0x3f2aa993);
        assert_eq!(value(1.0, -1.0, -1.0), 1.0);
        assert_eq!(bits(value(1.0, -1.0, 0.2)), 0x3ecccccd);
        assert_eq!(bits(value(1.0, -1.0, 1.0)), 0x80000000);
        // B.7: the latch
        let mut axis = Axis { joy: 0, index: 0, minv: -1.0, maxv: 1.0, has_moved: false };
        let got: Vec<f32> = [0.0, 0.0, -1.0, 0.0].iter().map(|raw| axis.get_value(Some(&state(*raw)), true)).collect();
        assert_eq!(got, [0.0, 0.0, 0.0, 0.5]);
        // B.8
        assert_eq!(value(0.3, 0.3, 0.7), 0.0);
        assert_eq!(Axis { index: -1, ..axis }.get_value(Some(&state(0.7)), true), 0.0);
        assert_eq!(axis.get_value(None, true), 0.0);
    }

    /// A wheel on JOY 0: steering on axis 0, throttle 1, brake 2, clutch 3.
    fn wheel(extra: &str) -> DiCarControl {
        DiCarControl::from_ini(&ControlsIni::parse(&format!(
            "[STEER]\nJOY=0\nAXLE=0\nLOCK=900\nSCALE=1\nSTEER_GAMMA=1\nFF_GAIN=1\nDEBOUNCING_MS=50\n[THROTTLE]\nJOY=0\nAXLE=1\nMIN=-1\nMAX=1\n\
             [BRAKES]\nJOY=0\nAXLE=2\nMIN=-1\nMAX=1\nGAMMA=2\n[CLUTCH]\nJOY=0\nAXLE=3\nMIN=-1\nMAX=1\n[HANDBRAKE]\nJOY=-1\nAXLE=-1\nBUTTON=-1\n\
             [GEARUP]\nJOY=0\nBUTTON=4\nKEY=-1\n[GEARDN]\nJOY=0\nBUTTON=5\nKEY=-1\n{extra}"
        )))
    }

    fn drive(control: &mut DiCarControl, s: DiState, from: f32, speed: f32) -> CarControls {
        let mut controls = CarControls { steer: from, ..CarControls::default() };
        let mut extra = Extra::default();
        control.acquire_controls(&|joy| (joy == 0).then_some(s), &mut controls, &mut extra, 0.003, &CarControlsInput { steer_lock: 180.0, speed }, true, NO_KEYS);
        controls
    }

    #[test]
    fn steering_is_matched_to_the_car_s_lock() {
        // spec 9.D.14: a 900 degree wheel on a 180 degree car
        let mut w = wheel("");
        assert_eq!(bits(w.steer_lock), 0x43e10000);
        assert_eq!(drive(&mut w, state(0.25), 0.0, 0.0).steer, 0.625);
        assert_eq!((drive(&mut w, state(0.5), 0.0, 0.0).steer, bits(w.current_lock)), (1.0, 0x3fa00000));
        // D.17: speed sensitivity
        w.speed_sensitivity = 0.1;
        assert_eq!(bits(drive(&mut w, state(0.25), 0.0, 50.0).steer), 0x3dd55555);
        // D.18: gamma 2
        let mut w = wheel("");
        w.linearity = 2.0;
        assert_eq!(bits(drive(&mut w, state(-0.5), 0.0, 0.0).steer), 0xbf200000);
        // D.19: STEER_FILTER 0.5 takes half the way per step
        let mut w = wheel("");
        w.steer_filter = 0.5 / 0.003;
        assert_eq!(bits(w.steer_filter), 0x4326aaab);
        let first = drive(&mut w, state(0.25), 0.0, 0.0).steer;
        assert_eq!((bits(first), bits(drive(&mut w, state(0.25), first, 0.0).steer)), (0x3ea00000, 0x3ef00000));
        // D.15, D.20: a wheel with less rotation than the car is not scaled; the defaults
        let mut narrow = wheel("");
        narrow.steer_lock = 135.0;
        assert_eq!(drive(&mut narrow, state(0.5), 0.0, 0.0).steer, 0.5);
        let bare = DiCarControl::from_ini(&ControlsIni::parse("[STEER]\nJOY=0\n"));
        assert_eq!((bare.steer_lock, bare.steer_scale, bare.linearity, bare.brake_gamma, bare.ff_gain), (200.0, 1.0, 1.0, 1.0, 0.0));
    }

    #[test]
    fn pedals() {
        let mut w = wheel("");
        // throttle half way, brake half way (gamma 2), clutch pedal up
        let mut s = DiState { axes: [0.0, 0.5, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0], ..DiState::default() };
        // the brake axis has not moved yet: it reads 0, not a half
        let c = drive(&mut w, s, 0.0, 0.0);
        assert_eq!((c.gas, c.brake, c.clutch), (0.75, 0.0, 1.0));
        s.axes[2] = 1e-4;
        let c = drive(&mut w, s, 0.0, 0.0);
        assert!((c.brake - 0.25).abs() < 1e-4, "{}", c.brake);
        // spec 9.C.9: just under the dead zone is nothing; 9.C.12: the clutch
        s.axes[1] = -1.0 + 2.0 * 0.0199;
        s.axes[3] = -1.0 + 2.0 * 0.3;
        let c = drive(&mut w, s, 0.0, 0.0);
        assert_eq!(c.gas, 0.0);
        assert!((c.clutch - 0.7).abs() < 1e-6);
        assert_eq!(c.requested_gear_index, -1);
    }

    #[test]
    fn the_h_pattern_lever() {
        let mut w = wheel("[SHIFTER]\nACTIVE=1\nJOY=0\nGEAR_1=8\nGEAR_2=9\nGEAR_3=10\nGEAR_4=11\nGEAR_5=12\nGEAR_6=13\nGEAR_7=-1\nGEAR_R=14\n");
        let gear = |w: &mut DiCarControl, held: &[usize]| {
            let mut s = DiState::default();
            held.iter().for_each(|b| s.buttons[*b] = 128);
            drive(w, s, 0.0, 0.0).requested_gear_index
        };
        // neutral, the paddles (they do nothing), reverse, first, sixth, two at once
        assert_eq!([&[][..], &[4], &[14], &[8], &[13], &[14, 9]].map(|held| gear(&mut w, held)), [1, 1, 0, 2, 7, 3]);
        w.on_auto_shifter_changed(true);
        assert_eq!(gear(&mut w, &[8]), -1);
        w.on_auto_shifter_changed(false);
        assert_eq!(gear(&mut w, &[8]), 2);
        let mut off = wheel("[SHIFTER]\nACTIVE=0\nJOY=0\nGEAR_1=8\n");
        off.on_auto_shifter_changed(false);
        assert_eq!((gear(&mut off, &[8]), off.shifter), (-1, Shifter::NONE));
    }

    #[test]
    fn a_paddle_tap_is_held_for_the_debouncing_time() {
        // spec 9.E.22 to 24
        let run = |limit: f32, presses: usize, steps: usize| {
            let mut t = Trigger { accumulator: 0.0, limit };
            (0..steps).filter(|k| t.keep_steady(0.003, *k < presses)).count()
        };
        assert_eq!(run(0.05, 1, 60), 17);
        assert_eq!(run(0.05, 5, 60), 17);
        assert_eq!(run(0.05, 20, 60), 34);
        assert_eq!(run(0.0, 1, 10), 2);
        // through the wheel: one step of the paddle gives 17 steps of gear-up
        let mut w = wheel("");
        let mut s = DiState::default();
        s.buttons[4] = 128;
        let mut count = drive(&mut w, s, 0.0, 0.0).gear_up as usize;
        for _ in 0..40 {
            count += drive(&mut w, DiState::default(), 0.0, 0.0).gear_up as usize;
        }
        assert_eq!(count, 17);
    }

    #[test]
    fn the_force_chain() {
        // spec 9.G.26
        let mut w = wheel("[FF_ENHANCEMENT]\nCURBS=0.4\nROAD=0.5\nSLIPS=0\nABS=0.21\n[FF_TWEAKS]\nMIN_FF=0.05\nCENTER_BOOST_GAIN=0\nCENTER_BOOST_RANGE=0.1\n");
        // (no system file: 1; the installed one's FF_SKIP_STEPS: 0)
        assert_eq!(w.ff_interval, 1);
        w.read_system(Some(&ControlsIni::parse("[FORCE_FEEDBACK]\nFF_SKIP_STEPS=0\n[SOFT_LOCK]\nENABLED=0\n")), &ControlsIni::parse(""));
        assert_eq!((w.ff_interval, w.use_soft_lock), (0, false));
        w.set_vibrations(&VibrationDef { curbs: 0.5, gforce: -0.2, slips: 0.9, engine: 0.3, abs: 1.0 });
        assert_eq!(bits(w.current_vibration), 0x3e9eb852);
        // H.27
        w.last_speed = 30.0;
        assert_eq!(bits(sf(&mut w, 0.3, 0.0, 1.0).unwrap()), 0x3f1c28f6);
        // H.28: the minimum force
        w.current_vibration = 0.0;
        w.last_speed = 2.0;
        assert_eq!(bits(sf(&mut w, 0.01, 0.0, 1.0).unwrap()), 0x3d4ccccd);
        assert_eq!(sf(&mut w, -0.001, 0.0, 1.0).unwrap(), -0.05);
        assert_eq!(sf(&mut w, 0.0, 0.0, 1.0).unwrap(), 0.0);
        w.last_speed = 0.2;
        assert_eq!(sf(&mut w, 0.01, 0.0, 1.0).unwrap(), 0.01);
        // H.29: the centre boost replaces the force inside its range
        w.min_ff = 0.0;
        w.center_boost_gain = 2.0;
        assert_eq!(sf(&mut w, 0.4, 0.0, 1.0).unwrap(), 0.8);
        assert_eq!(sf(&mut w, 0.4, 0.05, 1.0).unwrap(), 0.4);
        assert_eq!(sf(&mut w, 0.4, 0.1, 1.0).unwrap(), 0.4);
        // H.30: the gains
        w.center_boost_gain = 0.0;
        w.ff_gain = 0.7;
        assert_eq!(bits(sf(&mut w, 0.8, 0.0, 1.5).unwrap()), 0x3f570a3e);
        // H.31: skipped steps
        w.ff_interval = 1;
        let sent: Vec<usize> = (1..=6).filter(|_| sf(&mut w, 0.1, 0.0, 1.0).is_some()).collect();
        assert_eq!(sent.len(), 3);
        // the force off: only the vibrations; the soft lock past the car's lock: full force back
        w.ff_interval = 0;
        w.ff_gain = 1.0;
        w.current_vibration = 0.25;
        w.ff_enabled = false;
        assert_eq!(sf(&mut w, 0.8, 0.0, 1.0), Some(0.25));
        w.use_soft_lock = true;
        w.current_lock = -1.5;
        assert_eq!(sf(&mut w, 0.8, 0.0, 1.0), Some(-1.0));
        w.current_lock = 0.9;
        assert_eq!(sf(&mut w, 0.8, 0.0, 1.0), Some(0.25));
        // the damper: the car's, but 1 past the lock
        assert_eq!(w.send_ff(0.8, 0.3, 0.0, 1.0), Some((0.25, 0.3)));
        w.current_lock = 1.5;
        assert_eq!(w.send_ff(0.8, 0.3, 0.0, 1.0), Some((1.0, 1.0)));
    }

    #[test]
    fn the_damper_and_the_post_processor() {
        // InputDevice::sendFF: started once, then only a change; never a value that is not a number
        let mut d = DamperState::default();
        let sent: Vec<Option<u32>> = [0.5, 0.5, 0.4, f32::NAN, 0.4, 0.4].iter().map(|v| d.update(*v)).collect();
        assert_eq!(sent, [Some(DAMPER_START), None, Some(DAMPER_UPDATE), None, None, None]);
        assert_eq!(damper_condition(0.97125), [0, 9712, 9712, 10000, 10000, 0]);
        assert_eq!((damper_coefficient(-0.5), damper_coefficient(1e6), damper_coefficient(f32::NAN)), (-5000, i32::MIN, i32::MIN));
        // [FF_EXPERIMENTAL]: a missing key is 0
        let system = IniReader::from_text(std::path::Path::new("x.ini"), "[FF_EXPERIMENTAL]\nDAMPER_GAIN=0.5\n");
        assert_eq!(damper_keys(&system), Ok((0.0, 0.5)));
        // ff_post_process.ini
        let post = |text: &str| FfPostProcessor::from_ini(Some(&IniReader::from_text(std::path::Path::new("x.ini"), text))).unwrap();
        assert!(!post("[HEADER]\nENABLED=0\nTYPE=GAMMA\n[GAMMA]\nVALUE=2\n").enabled);
        let gamma = post("[HEADER]\nENABLED=1\nTYPE=GAMMA\n[GAMMA]\nVALUE=2\n");
        assert_eq!((gamma.processed(0.5), gamma.processed(-0.5), gamma.processed(-0.0).to_bits()), (0.25, -0.25, 0));
        let lut = post("[HEADER]\nENABLED=1\nTYPE=LUT\n[LUT]\nCURVE=(|0=0|1=0.5|)\n");
        assert_eq!((lut.kind, lut.processed(-0.5), lut.processed(3.0)), (1, -0.25, 0.5));
        // a type it does not know: the force as it was
        assert_eq!(post("[HEADER]\nENABLED=1\nTYPE=NONE\n").processed(0.3), 0.3);
    }

    #[test]
    fn rev_lights_as_set_g27_leds() {
        // the escape's 20 bytes: size, version, rpm, first light, red line (little-endian)
        let data = g27_wheel_data(7000.0, 13500.0 * 0.75, 13500.0 * 0.95);
        assert_eq!(&data[..8], &[20, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(f32::from_le_bytes(data[8..12].try_into().unwrap()), 7000.0);
        assert_eq!(f32::from_le_bytes(data[16..20].try_into().unwrap()), 12825.0);
        // the 52nd call sends (counter 51 > 50), then every 52nd; no device: only counts
        let mut leds = G27Leds::default();
        let sends: Vec<usize> = (1..=200).filter(|_| leds.due(true)).collect();
        assert_eq!(sends, [52, 104, 156]);
        let mut closed = G27Leds::default();
        assert!(!(0..100).any(|_| closed.due(false)));
        assert!(closed.due(true));
        // the destructor's call always sends, and puts every light out
        let mut end = G27Leds { counter: 100 };
        assert!(end.due(true));
        assert_eq!(lg4ff_leds(G27Leds::OFF.0, G27Leds::OFF.1, G27Leds::OFF.2), 0);
        // Linux: the first light at `first`, one more each quarter of the way, all five at the red line
        let (first, red) = (6000.0, 8000.0);
        let lit = |rpm: f32| lg4ff_leds(rpm, first, red);
        assert_eq!([lit(5999.0), lit(6000.0), lit(6499.0), lit(6500.0), lit(7000.0), lit(7500.0), lit(7999.0), lit(8000.0), lit(9000.0)], [0, 1, 1, 3, 7, 15, 15, 31, 31]);
        assert_eq!(lit(f32::NAN), 0);
        // a red line at or below the first light: all five from the first
        assert_eq!((lg4ff_leds(5000.0, 6000.0, 6000.0), lg4ff_leds(6000.0, 6000.0, 6000.0), lg4ff_leds(6000.0, 6000.0, 1000.0)), (0, 31, 31));
    }
}
