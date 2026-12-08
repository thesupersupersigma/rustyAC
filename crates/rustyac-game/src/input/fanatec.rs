// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Assetto Corsa (acs.exe, Kunos Simulazioni).

//! `FanatecUpdater` (constructor 0x140099f70, `update` 0x14009a610, destructor 0x14009a520): the
//! Fanatec wheel's rev lights, their blinking and the three-digit display (gear or speed), through
//! Fanatec's SDK, which acs links in. `Sim`'s constructor makes one for the player's car and keeps
//! it only when it found a wheel (`IsConnected`); the game then calls `update` every frame.
//!
//! The SDK is [`FanatecSdk`]: the calls the updater makes, in its order. Which device answers is
//! the backend's business (Fanatec's SDK itself: docs/platforms.md 22.3, not ported yet).

// `dt + time` is the game's operand order (it decides which NaN wins); cvtt's bounds as written
#![allow(clippy::assign_op_pattern, clippy::manual_range_contains)]

use rustyac_physics::data::ini::IniReader;

/// `QueryInterface`'s kinds: the rim's rev lights, the base's, the display, the wheel.
pub const LED_REVS_WHEEL_RIM: u32 = 5;
pub const LED_REVS_WHEEL_BASE: u32 = 6;
pub const SEVEN_SEGMENT_DISPLAY: u32 = 4;
pub const WHEEL: u32 = 8;
/// `_FS_DEVICE_CAPS`: rev lights, a display.
const CAPS_LED_REVS: u32 = 0x10;
const CAPS_DISPLAY: u32 = 4;
/// The `_FS_DEVICE_INFO` names the updater takes (any other device is released).
pub const WHEELS: [&str; 4] = ["FSDeviceWheelPorsche", "FSDeviceWheelCSR", "FSDeviceWheelCSW", "FSDeviceWheelCSL"];

/// An SDK call that answers nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// `IFSCmdLedRevs`: `RimToBaseRevLedsMirrorEnable`, `ItemSetOn` / `ItemSetOff` (-1: all),
    /// `SubmitToDevice`, `Destroy`.
    Mirror(bool),
    LedOn(i32),
    LedOff(i32),
    LedSubmit,
    LedDestroy,
    /// `IFSCmdLedSevenSegmentDisplayThreeDigits`: `DigitSetOn(digit, eight segments)`,
    /// `DigitSetOn(digit, number)`, `SetNumber`, `ItemSetOff`, `SubmitToDevice`, `Destroy`.
    Segments(i32, [bool; 8]),
    Digit(i32, i32),
    Number(i32),
    DisplayOff(i32),
    DisplaySubmit,
    DisplayDestroy,
    /// `IFSCmdWheel`: `SetAutocenter`, `Destroy`.
    Autocenter(bool),
    WheelDestroy,
    /// `IFSDevice::Release`.
    Release,
}

/// The SDK as the updater uses it: one device at a time.
pub trait FanatecSdk {
    /// `FSDeviceEnumerator::EnumerateInstance(index)` and the device's `GetDeviceInfo` name
    /// (`None`: no such device).
    fn enumerate(&mut self, index: i32) -> Option<String>;
    /// `IFSDevice::GetDeviceCaps`.
    fn caps(&mut self) -> u32;
    /// `IFSDevice::QueryInterface(kind)`: did the device give one?
    fn query(&mut self, kind: u32) -> bool;
    /// `IFSCmdLedRevs::GetItemCount`.
    fn led_count(&mut self) -> i32;
    fn call(&mut self, cmd: Cmd);
}

/// What `update` reads of the car: `CarAvatar::physicsState` (engineRPM +0x4ac, gear +0x4d4,
/// speed +0x4d8 in m/s, limiterRPM +0x9d8) and `physicsInfo.maxGear` (+0xe44).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CarState {
    pub engine_rpm: f32,
    pub gear: i32,
    pub speed: f32,
    pub limiter_rpm: i32,
    pub max_gear: i32,
}

/// The updater's fields (FanatecUpdater +0x80 ... +0xac) and which interfaces it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct FanatecUpdater {
    pub connected: bool,
    pub device: bool,
    pub leds: bool,
    pub wheel: bool,
    pub display: bool,
    pub max_rpm: f32,
    pub min_rpm: f32,
    pub blinking_on: bool,
    pub blinking_time: f32,
    pub blink_max_time: f32,
    pub message_time: f32,
    pub last_gear: i32,
    pub message_max_time: f32,
    pub show_gear_time: f32,
    pub gear_max_time: f32,
    pub show_next_gear: bool,
}

/// The display's segments for "r" and "n", the first digit's and the third's, as the game hands them.
const SEG_R: [bool; 8] = [false, false, false, false, true, false, true, false];
const SEG_N: [bool; 8] = [false, false, true, false, true, false, true, false];
const SEG_FIRST: [bool; 8] = [true, false, false, true, true, true, false, false];
const SEG_THIRD: [bool; 8] = [true, true, true, true, false, false, false, false];
const SEG_BLANK: [bool; 8] = [false; 8];
/// 0.0001, the timers' "just started".
const JUST: f32 = f32::from_bits(0x38d1_b717);

/// `cvttss2si`: out of range or NaN is `i32::MIN`.
fn cvtt(x: f32) -> i32 {
    if x.is_nan() || x >= 2147483648.0 || x < -2147483648.0 {
        i32::MIN
    } else {
        x as i32
    }
}

impl FanatecUpdater {
    /// The constructor: `system/cfg/fanatec.ini` (`ini`: as the game's `INIReader` read it,
    /// `ready` false when there is no file), then the first device the SDK lists with one of
    /// [`WHEELS`]' names. `Err`: a value the game throws on.
    pub fn new(ini: &IniReader, sdk: &mut dyn FanatecSdk) -> Result<FanatecUpdater, String> {
        let mut u = FanatecUpdater {
            connected: false,
            device: false,
            leds: false,
            wheel: false,
            display: false,
            max_rpm: 0.0,
            min_rpm: 0.0,
            blinking_on: false,
            blinking_time: 0.0,
            blink_max_time: f32::from_bits(0x3dcc_cccd),
            message_time: 0.0,
            last_gear: -1,
            message_max_time: 1.0,
            show_gear_time: 0.0,
            gear_max_time: 1.0,
            show_next_gear: false,
        };
        if ini.ready {
            if ini.get_int("SETTINGS", "ENABLED")? == 0 {
                return Ok(u);
            }
            u.blink_max_time = ini.get_float("SETTINGS", "BLINK_MAX_TIME")?;
            u.message_max_time = ini.get_float("SETTINGS", "MESSAGE_MAX_TIME")?;
            u.gear_max_time = ini.get_float("SETTINGS", "GEAR_MAX_TIME")?;
            u.show_next_gear = ini.get_int("SETTINGS", "SHOW_NEXT_GEAR")? != 0;
        }
        let mut index = 0;
        let mut name = sdk.enumerate(0);
        while let Some(n) = &name {
            index += 1;
            if WHEELS.contains(&n.as_str()) {
                break;
            }
            sdk.call(Cmd::Release);
            name = sdk.enumerate(index);
        }
        if name.is_some() {
            u.device = true;
            u.connected = true;
            let caps = sdk.caps();
            if caps & CAPS_LED_REVS != 0 {
                u.leds = sdk.query(LED_REVS_WHEEL_RIM) || sdk.query(LED_REVS_WHEEL_BASE);
            }
            if caps & CAPS_DISPLAY != 0 {
                u.display = sdk.query(SEVEN_SEGMENT_DISPLAY);
            }
            u.wheel = sdk.query(WHEEL);
            if u.wheel {
                sdk.call(Cmd::Autocenter(false));
            }
        }
        Ok(u)
    }

    /// `update(dt)`: one frame. The comparisons are the game's, with their NaN outcomes.
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn update(&mut self, dt: f32, car: &CarState, use_mph: bool, sdk: &mut dyn FanatecSdk) {
        if self.leds {
            if self.max_rpm == 0.0 || self.max_rpm.is_nan() || self.min_rpm == 0.0 || self.min_rpm.is_nan() {
                self.max_rpm = car.limiter_rpm as f32 * 0.95;
                self.min_rpm = car.limiter_rpm as f32 * 0.75;
            }
            if self.last_gear != car.gear {
                self.message_time = 0.0;
                self.show_gear_time = JUST;
                self.last_gear = car.gear;
            }
            if self.message_time > 0.0 {
                self.message_time += dt;
                if self.message_time > self.message_max_time {
                    self.message_time = 0.0;
                }
            }
            // over the limiter: the message (the lights blink)
            if !(car.limiter_rpm as f32 >= car.engine_rpm) {
                self.message_time = JUST;
            }
            sdk.call(Cmd::Mirror(false));
            if !(0.0 >= self.message_time) {
                self.blinking_time = dt + self.blinking_time;
                if self.blinking_time > self.blink_max_time {
                    self.blinking_on = !self.blinking_on;
                    self.blinking_time = 0.0;
                }
                sdk.call(if self.blinking_on { Cmd::LedOn(-1) } else { Cmd::LedOff(-1) });
            } else {
                self.blinking_on = false;
                self.blinking_time = 0.0;
                let count = sdk.led_count();
                let step = (self.max_rpm - self.min_rpm) / count.wrapping_sub(1) as f32;
                // count + 1 lights, from `count` down to 0, as the game counts them
                for i in 0..=count.max(-1) {
                    let at = i as f32 * step + (self.min_rpm + 10.0);
                    sdk.call(if at > car.engine_rpm { Cmd::LedOff(count - i) } else { Cmd::LedOn(count - i) });
                }
            }
            sdk.call(Cmd::LedSubmit);
            sdk.call(Cmd::Mirror(true));
        }
        if !self.display {
            return;
        }
        let mut gear = self.last_gear;
        if !(0.0 >= self.message_time) {
            sdk.call(Cmd::Segments(0, SEG_FIRST));
            if !self.blinking_on {
                sdk.call(Cmd::Segments(1, SEG_BLANK));
            } else {
                if self.show_next_gear && self.last_gear <= car.max_gear {
                    gear = self.last_gear.wrapping_add(1);
                }
                Self::gear_digit(gear, sdk);
            }
        } else {
            if !(self.gear_max_time >= self.show_gear_time) {
                self.show_gear_time = 0.0;
            }
            if car.speed * 3.6 >= 5.0 && 0.0 >= self.show_gear_time {
                sdk.call(Cmd::Number(if use_mph { cvtt(car.speed * f32::from_bits(0x400f_29f7)) } else { cvtt(car.speed * 3.6) }));
                sdk.call(Cmd::DisplaySubmit);
                return;
            }
            self.show_gear_time = dt + self.show_gear_time;
            sdk.call(Cmd::Segments(0, SEG_FIRST));
            Self::gear_digit(gear, sdk);
        }
        sdk.call(Cmd::Segments(2, SEG_THIRD));
        sdk.call(Cmd::DisplaySubmit);
    }

    /// The middle digit: "r" for reverse (gear 0), "n" for neutral (1), else the gear's number.
    fn gear_digit(gear: i32, sdk: &mut dyn FanatecSdk) {
        sdk.call(match gear {
            0 => Cmd::Segments(1, SEG_R),
            1 => Cmd::Segments(1, SEG_N),
            g => Cmd::Digit(1, g.wrapping_sub(1)),
        });
    }

    /// The destructor: lights out, display 0 and off, the interfaces destroyed, the device released.
    pub fn close(&mut self, sdk: &mut dyn FanatecSdk) {
        if self.leds {
            sdk.call(Cmd::LedOff(-1));
            sdk.call(Cmd::LedSubmit);
            sdk.call(Cmd::LedDestroy);
        }
        if self.display {
            sdk.call(Cmd::Number(0));
            sdk.call(Cmd::DisplayOff(-1));
            sdk.call(Cmd::DisplaySubmit);
            sdk.call(Cmd::DisplayDestroy);
        }
        if self.wheel {
            sdk.call(Cmd::WheelDestroy);
        }
        if self.device {
            sdk.call(Cmd::Release);
        }
        (self.leds, self.display, self.wheel, self.device) = (false, false, false, false);
    }
}
