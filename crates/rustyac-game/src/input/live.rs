// SPDX-License-Identifier: GPL-3.0-or-later

//! The live devices of [`super`]: the keyboard (`GetAsyncKeyState`), the Xbox pad (XInput)
//! and DirectInput wheels, read every physics step. Windows only; the browser build has its
//! own source on the same AC classes.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use rustyac_physics::car::{CarControls, CarControlsInput, VibrationDef};
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

use super::bindings::Bindings;
use super::keyboard::{KeyboardCarControl, MouseSteeringWindow};
use super::pad::{self, JoypadCarControl, PadButton, PadState, XInput};
use super::wheel::WheelDevice;
use super::{Extra, ResetCombo, DEVICE_KEYBOARD, DEVICE_PAD, DEVICE_WHEEL};
use crate::input_file::event;
use crate::physics_thread::Shared;
use crate::sim::CarProbe;
use crate::sim::DriverSource;

/// Is the key held right now? (AC also counts "was pressed since the last look", bit 0 of
/// `GetAsyncKeyState`, which other programs can eat; only "down now" is used here.)
pub fn key_is_down(key: i32) -> bool {
    // SAFETY: a plain query of the keyboard state.
    #[cfg(windows)]
    let down = |key| unsafe { GetAsyncKeyState(key) } < 0;
    // (SDL's keys have no "pressed since" bit: held is down now)
    #[cfg(not(windows))]
    let down = crate::window::key_async;
    key > 0 && key < 256 && down(key)
}

/// The live devices as the car's driver.
pub struct LiveSource {
    pub bindings: Bindings,
    pub pad: JoypadCarControl,
    pub keyboard: KeyboardCarControl,
    pub wheel: Option<WheelDevice>,
    xinput: XInput,
    shared: Arc<Shared>,
    /// The device that drives: one of the `DEVICE_` values.
    pub active: u32,
    extra: Extra,
    pending_events: u32,
    pending_bias: i32,
    probe: CarProbe,
    rumble: bool,
    /// The pad's state of this step, `None` without a pad.
    pad_state: Option<PadState>,
    /// The pad's own buttons (reset, pause, camera) as they were in the last look.
    meta_down: [bool; 3],
    /// The reset button and its second layer (held: the traction-control buttons are ABS's).
    reset: ResetCombo,
    /// When the pad's own buttons were last looked at.
    meta_at: std::time::Instant,
    rumbling: bool,
    /// `activeWindow` of the keyboard's class: the game's window
    window: isize,
}

/// The cursor and the game's window, for the keyboard's mouse steering.
struct CursorOnWindow(isize);

impl MouseSteeringWindow for CursorOnWindow {
    fn cursor_x(&mut self) -> i32 {
        crate::window::cursor_pos().0
    }

    fn window_rect(&mut self) -> [i32; 4] {
        crate::window::window_rect(self.0)
    }

    fn set_cursor(&mut self, x: i32, y: i32) {
        crate::window::set_cursor_pos(x, y);
    }
}

impl LiveSource {
    pub fn new(bindings: Bindings, shared: Arc<Shared>, rumble: bool, wheel: Option<WheelDevice>, window: isize) -> LiveSource {
        let pad = JoypadCarControl::from_ini(&bindings.ini, bindings.use_legacy_gamepad_code);
        let keyboard = KeyboardCarControl::from_ini(&bindings.ini);
        let xinput = XInput::new();
        let active = if wheel.is_some() && bindings.input_method == "WHEEL" {
            DEVICE_WHEEL
        } else if xinput.index.is_some() && bindings.input_method != "KEYBOARD" {
            DEVICE_PAD
        } else {
            DEVICE_KEYBOARD
        };
        // the game's controls are the keyboard's class only when it picked the keyboard
        if active == DEVICE_KEYBOARD {
            shared.keyboard_tuning.lock().unwrap().0 = Some(keyboard.tuning());
        }
        if active == DEVICE_PAD {
            shared.pad_tuning.lock().unwrap().0 = Some(pad.tuning());
        }
        LiveSource {
            bindings,
            pad,
            keyboard,
            wheel,
            xinput,
            shared,
            active,
            extra: Extra::default(),
            pending_events: 0,
            pending_bias: 0,
            probe: CarProbe::default(),
            rumble,
            pad_state: None,
            meta_down: [false; 3],
            reset: ResetCombo::default(),
            meta_at: std::time::Instant::now(),
            rumbling: false,
            window,
        }
    }

    pub fn pad_connected(&self) -> bool {
        self.xinput.index.is_some()
    }

    fn focused(&self) -> bool {
        self.shared.focused.load(Ordering::Relaxed)
    }

    /// The pad buttons that are rustyAC's own: reset, pause, camera. They work on the press.
    fn meta_buttons(&mut self, state: Option<&PadState>, paused: bool) {
        let mask = state.map(PadState::button_mask).unwrap_or(0);
        let never: &dyn Fn(i32) -> bool = &|_| false;
        let down = [
            self.bindings.pad_reset.is_pressed(mask, never),
            self.bindings.pad_pause.is_pressed(mask, never),
            self.pad.get_action_on(mask, 5),
        ];
        let pressed = |k: usize| down[k] && !self.meta_down[k];
        if pressed(1) {
            self.shared.paused.fetch_xor(true, Ordering::Relaxed);
        }
        // the reset button, decided when it comes up (`ResetCombo`): a tap puts the car back at
        // its spawn point, 0.6 s or more puts it back on the track where it is, and if a
        // traction-control button was pressed meanwhile it only was the ABS's second layer
        let now = std::time::Instant::now();
        let seconds = (now - self.meta_at).as_secs_f64();
        self.meta_at = now;
        if state.is_none() {
            self.reset.cancel();
        } else {
            let released = self.reset.update(down[0], self.pad.tc_buttons_on(mask), seconds);
            if !paused {
                self.pending_events |= released;
            }
        }
        if !paused && pressed(2) {
            self.shared.camera_toggles.fetch_add(1, Ordering::Relaxed);
        }
        self.meta_down = down;
    }

    /// Which device drives this step: the one in use; the keyboard when the pad is gone.
    fn choose(&mut self, controls: &CarControls, keys_in_use: bool) {
        let pad_in_use = self.pad_state.is_some_and(|s| s.in_use());
        let wheel_in_use = self.wheel.as_ref().is_some_and(WheelDevice::in_use);
        let before = self.active;
        let idle = match self.active {
            DEVICE_PAD => !pad_in_use,
            DEVICE_WHEEL => !wheel_in_use,
            _ => !keys_in_use,
        };
        if idle {
            if pad_in_use {
                self.active = DEVICE_PAD;
            } else if wheel_in_use {
                self.active = DEVICE_WHEEL;
            } else if keys_in_use {
                self.active = DEVICE_KEYBOARD;
            }
        }
        if self.active == DEVICE_PAD && self.pad_state.is_none() {
            self.active = DEVICE_KEYBOARD;
        }
        if self.active == DEVICE_WHEEL && self.wheel.as_ref().is_none_or(|w| !w.connected()) {
            self.active = DEVICE_KEYBOARD;
        }
        if self.active != before {
            // a class that was not asked for a while starts afresh: the keyboard's steering
            // goes on from where the wheels point and its throttle ramps up from nothing,
            // a paddle's debouncing window is closed
            self.keyboard.int_steer = controls.steer;
            self.keyboard.int_gas = 0.0;
            if let Some(wheel) = &mut self.wheel {
                wheel.control.shift_up_trigger.accumulator = 0.0;
                wheel.control.shift_dn_trigger.accumulator = 0.0;
            }
        }
    }
}

impl DriverSource for LiveSource {
    fn take_events(&mut self) -> (u32, i32) {
        (std::mem::take(&mut self.pending_events), std::mem::take(&mut self.pending_bias))
    }

    fn wants_probe(&self) -> bool {
        // the keyboard's class looks at the car, the wheel's asks for its gearbox
        true
    }

    fn set_probe(&mut self, probe: &CarProbe) {
        self.probe = *probe;
    }

    fn on_auto_shifter_changed(&mut self, on: bool) {
        if let Some(wheel) = &mut self.wheel {
            wheel.control.on_auto_shifter_changed(on);
        }
    }

    fn set_track(&mut self, track: &Arc<rustyac_physics::track::Track>) {
        self.keyboard.line = super::keyboard::ai_line(track);
    }

    fn acquire(&mut self, controls: &mut CarControls, dt: f32, input: &CarControlsInput) {
        let focused = self.focused();
        let key_down: &dyn Fn(i32) -> bool = &|key| focused && key_is_down(key);
        self.pad_state = self.xinput.poll();
        if let Some(wheel) = &mut self.wheel {
            wheel.poll();
        }
        let state = self.pad_state;
        self.meta_buttons(state.as_ref(), false);
        // Ctrl+M (Sim::onKeyDown): the keyboard's mouse steering on or off
        if self.shared.mouse_steering_toggles.swap(0, Ordering::Relaxed) % 2 == 1 {
            self.keyboard.set_mouse_steering(!self.keyboard.mouse_steering);
        }
        self.shared.mouse_steering.store(self.keyboard.mouse_steering, Ordering::Relaxed);
        self.shared.keyboard_drives.store(self.active == DEVICE_KEYBOARD, Ordering::Relaxed);
        {
            let mut tuning = self.shared.keyboard_tuning.lock().unwrap();
            for (index, value) in std::mem::take(&mut tuning.1) {
                self.keyboard.set_tuning(index, value);
            }
            if tuning.0.is_some() {
                tuning.0 = Some(self.keyboard.tuning());
            }
            let mut tuning = self.shared.pad_tuning.lock().unwrap();
            for (index, value) in std::mem::take(&mut tuning.1) {
                self.pad.set_tuning(index, value);
            }
            if tuning.0.is_some() {
                tuning.0 = Some(self.pad.tuning());
            }
        }
        let before = self.active;
        self.choose(controls, self.keyboard.in_use(key_down));
        if before == DEVICE_WHEEL && self.active != before {
            // the other classes never write the lever's request: it would keep the car in its gear
            controls.requested_gear_index = -1;
        }
        let mut extra = Extra::default();
        match self.active {
            DEVICE_PAD => {
                let state = self.pad_state.unwrap_or_default();
                self.pad.acquire_controls(&state, controls, &mut extra, input, key_down);
            }
            DEVICE_WHEEL => {
                if let Some(wheel) = &mut self.wheel {
                    wheel.acquire_controls(controls, &mut extra, dt, input, self.probe.is_shifter_supported, key_down);
                }
            }
            _ => self.keyboard.acquire_controls(controls, &mut extra, dt, input, &self.probe, key_down, &mut CursorOnWindow(self.window)),
        }
        self.reset.apply(&mut extra);
        // the cockpit keys of the hybrid system work whichever device drives: rustyAC's own
        // second keys always, AC's `KEY` of each section while the keyboard is the device
        {
            let keyboard = self.active == DEVICE_KEYBOARD;
            let down = |index: usize| {
                let [ac, second] = self.bindings.hybrid_keys[index];
                key_down(second) || (keyboard && key_down(ac))
            };
            extra.engine_brake_up |= down(0);
            extra.engine_brake_dn |= down(1);
            extra.mguk_delivery_up |= down(2);
            extra.mguk_delivery_dn |= down(3);
            extra.mguk_recovery_up |= down(4);
            extra.mguk_recovery_dn |= down(5);
            extra.mguh_mode |= down(6);
        }
        // what the game's main thread does with the extra buttons, on the press
        let last = self.extra;
        // the notifiers of the three pairs look at "down" first; a press of both does "down" only
        for (up, dn, last_up, last_dn, up_bit, dn_bit) in [
            (extra.engine_brake_up, extra.engine_brake_dn, last.engine_brake_up, last.engine_brake_dn, event::ENGINE_BRAKE_UP, event::ENGINE_BRAKE_DN),
            (extra.mguk_delivery_up, extra.mguk_delivery_dn, last.mguk_delivery_up, last.mguk_delivery_dn, event::MGUK_DELIVERY_UP, event::MGUK_DELIVERY_DN),
            (extra.mguk_recovery_up, extra.mguk_recovery_dn, last.mguk_recovery_up, last.mguk_recovery_dn, event::MGUK_RECOVERY_UP, event::MGUK_RECOVERY_DN),
        ] {
            if dn && !last_dn {
                self.pending_events |= dn_bit;
            } else if up && !last_up {
                self.pending_events |= up_bit;
            }
        }
        if extra.mguh_mode && !last.mguh_mode {
            self.pending_events |= event::MGUH_MODE;
        }
        for (now, before, bit) in [
            (extra.tc_up, last.tc_up, event::TC_UP),
            (extra.tc_dn, last.tc_dn, event::TC_DN),
            (extra.abs_up, last.abs_up, event::ABS_UP),
            (extra.abs_dn, last.abs_dn, event::ABS_DN),
        ] {
            if now && !before {
                self.pending_events |= bit;
            }
        }
        if extra.brake_balance_up && !last.brake_balance_up {
            self.pending_bias += 1;
        }
        if extra.brake_balance_dn && !last.brake_balance_dn {
            self.pending_bias -= 1;
        }
        // for the next step, and every step the clutch stays pressed
        self.pending_events |= self.bindings.clutch_event(&extra);
        self.extra = extra;
    }

    fn headlights(&mut self) -> bool {
        let focused = self.focused();
        let key_down: &dyn Fn(i32) -> bool = &|key| focused && key_is_down(key);
        let action = |a: i32| match self.active {
            DEVICE_PAD => self.pad.get_action(a, key_down),
            DEVICE_WHEEL => self.wheel.as_ref().is_some_and(|w| w.get_action(a, key_down)),
            _ => self.keyboard.get_action(a, key_down),
        };
        // `Car::getPhysicsState` asks for the glances in the same step (actions 0, 1, 9)
        let look = action(0) as u32 | (action(1) as u32) << 1 | (action(9) as u32) << 9;
        self.shared.look.store(look, Ordering::Relaxed);
        action(4)
    }

    fn send_ff(&mut self, ff: f32, damper: f32, user_gain: f32) {
        // the pad's class counts its calls whoever drives
        if let Some([left, right]) = self.pad.send_ff() {
            if self.rumble && self.active == DEVICE_PAD {
                self.xinput.rumble(left, right);
                self.rumbling = left > 0.0 || right > 0.0;
            } else if self.rumbling {
                self.xinput.rumble(0.0, 0.0);
                self.rumbling = false;
            }
        }
        if let Some(wheel) = &mut self.wheel {
            wheel.send_ff(ff, damper, user_gain, self.active == DEVICE_WHEEL);
        }
    }

    fn set_vibrations(&mut self, def: &VibrationDef) {
        self.pad.set_vibrations(def);
        if let Some(wheel) = &mut self.wheel {
            wheel.set_vibrations(def);
        }
    }

    fn set_engine_rpm(&mut self, rpm: f32, first: f32, red_line: f32) {
        if let Some(wheel) = &mut self.wheel {
            wheel.set_engine_rpm(rpm, first, red_line);
        }
    }

    fn set_ff_upgrade(&mut self, which: usize, value: f32) {
        if let Some(wheel) = &mut self.wheel {
            wheel.control.set_ff_upgrade(which, value);
        }
    }

    fn device_id(&self) -> u32 {
        self.active
    }

    fn ff_report(&self) -> Option<String> {
        self.wheel.as_ref().and_then(WheelDevice::ff_report)
    }

    fn idle(&mut self) {
        // paused: the motors stop, the pad's pause button still works
        if self.rumbling {
            self.xinput.rumble(0.0, 0.0);
            self.rumbling = false;
        }
        if let Some(wheel) = &mut self.wheel {
            wheel.stop_ff();
        }
        let state = self.xinput.poll();
        self.meta_buttons(state.as_ref(), true);
    }
}

impl Drop for LiveSource {
    fn drop(&mut self) {
        if self.rumbling {
            self.xinput.rumble(0.0, 0.0);
        }
    }
}

impl JoypadCarControl {
    /// One of the pad's `getAction` buttons on a given button mask.
    fn get_action_on(&self, mask: u32, action: i32) -> bool {
        let section = match action {
            5 => "ACTION_CHANGE_CAMERA",
            _ => return false,
        };
        let index = pad::PAD_ACTIONS.iter().position(|a| *a == section).unwrap();
        let button: &PadButton = &self.buttons[index];
        button.is_pressed(mask, &|_| false)
    }
}
