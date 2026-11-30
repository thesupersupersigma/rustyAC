// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Assetto Corsa's launcher (AssettoCorsa.exe, Kunos Simulazioni).

//! The controls window's calibration wizard (`AC.Launcher.Controls.WizardControl`): the wheel, the
//! pedals and the gears one after the other, each step taken by moving or pressing the real thing.
//! Nothing is written until Apply ([`crate::controls::ControlsWindow::wizard_apply`]).

/// An axis or a button as the wizard compares them: device number, axis or button, its index.
pub type Control = (i32, bool, usize);

/// What a device did.
#[derive(Clone, Copy, Debug)]
pub struct Moved {
    pub control: Control,
    pub old: i32,
    pub new: i32,
    /// How often the control has moved before, counted to 3 (this time included).
    pub ticks: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Welcome,
    SteeringMove,
    SteeringCenter,
    SteeringDegrees,
    SteeringDegreesSet,
    PedalsThrottle,
    PedalsThrottleRelease,
    PedalsBrake,
    PedalsBrakeRelease,
    PedalsClutch,
    PedalsClutchRelease,
    PedalsDone,
    GearsSequentialUp,
    GearsSequentialDown,
    GearsHShifterActive,
    Gears2,
    Gears3,
    Gears4,
    Gears5,
    Gears6,
    Gears7,
    GearsR,
    Completed,
}

use Stage::*;

/// The gears' stages in their order, for going back.
const GEARS: [Stage; 10] = [GearsSequentialUp, GearsSequentialDown, GearsHShifterActive, Gears2, Gears3, Gears4, Gears5, Gears6, Gears7, GearsR];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Back {
    None,
    Pedals,
    FirstGear,
    Gears,
}

pub struct Wizard {
    pub visible: bool,
    pub stage: Stage,
    /// The chosen page and, in each of its pages, the chosen text (-1 until it is shown).
    pub tab: &'static str,
    pub steering_text: i32,
    pub pedals_text: i32,
    pub gears_text: i32,
    pub continue_shown: bool,
    pub back_shown: bool,
    pub redo_shown: bool,
    pub degrees_text: String,
    pub degrees: i32,
    pub invert_steering: bool,
    invert: [bool; 3],
    /// Throttle, brake, clutch: released and pressed (-65535: not yet).
    pub min: [i32; 3],
    pub max: [i32; 3],
    combine: bool,
    pub assignments: Vec<(&'static str, Option<Control>)>,
    axis: Box<[[i32; 8]; 64]>,
    movement: Box<[[i32; 8]; 64]>,
    back: Back,
}

const PEDALS: [&str; 3] = ["PedalThrottle", "PedalBrake", "PedalClutch"];

impl Default for Wizard {
    fn default() -> Wizard {
        Wizard {
            visible: false,
            stage: Welcome,
            tab: "Welcome",
            steering_text: -1,
            pedals_text: -1,
            gears_text: -1,
            continue_shown: true,
            back_shown: true,
            redo_shown: false,
            degrees_text: String::new(),
            degrees: 0,
            invert_steering: false,
            invert: [false; 3],
            min: [-65535; 3],
            max: [-65535; 3],
            combine: false,
            assignments: Vec::new(),
            axis: Box::new([[0; 8]; 64]),
            movement: Box::new([[0; 8]; 64]),
            back: Back::None,
        }
    }
}

/// `RemapAxisRanges`: 0..65535 to -1..1 (nothing between 0 and 0.0001).
pub fn remap(value: i32) -> f64 {
    let v = -1.0 + (value * 2) as f64 / 65535.0;
    if v.abs() < 0.0001 && v.abs() > 0.0 { 0.0001 } else { v }
}

fn cell(c: Control) -> (usize, usize) {
    (c.0.clamp(0, 63) as usize, c.2.min(7))
}

impl Wizard {
    fn set_visible(&mut self, on: bool) {
        if self.visible != on {
            self.visible = on;
            self.back_shown = false;
            self.continue_shown = true;
        }
    }

    pub fn open(&mut self) {
        self.stage = Welcome;
        self.set_visible(true);
    }

    /// Back at the top (`WizardExitButtonClicked`), and the end of Apply: the measured numbers stay.
    pub fn close(&mut self) {
        self.set_visible(false);
        self.assignments.clear();
        self.stage = Welcome;
        self.tab = "Welcome";
        self.redo_shown = false;
    }

    /// Back at the bottom.
    pub fn go_back(&mut self) {
        if !self.back_shown {
            return;
        }
        *self.movement = [[0; 8]; 64];
        match self.back {
            Back::None => {}
            Back::Pedals => {
                self.reset("Pedal");
                self.stage = PedalsThrottle;
                self.pedals_text = 0;
                self.back_shown = false;
                self.continue_shown = false;
            }
            Back::FirstGear => {
                self.back_in_gears();
                self.back_shown = false;
            }
            Back::Gears => self.back_in_gears(),
        }
    }

    fn back_in_gears(&mut self) {
        if let Some(i) = GEARS.iter().position(|s| *s == self.stage) {
            self.stage = if i == 0 { PedalsDone } else { GEARS[i - 1] };
        }
        self.gears_text -= 1;
        self.back_shown = self.gears_text > 0;
        self.continue_shown = false;
        self.step(None);
    }

    fn reset(&mut self, prefix: &str) {
        self.assignments.retain(|a| !a.0.contains(prefix));
    }

    fn get(&self, name: &str) -> Option<Control> {
        self.assignments.iter().find(|a| a.0 == name).and_then(|a| a.1)
    }

    fn set(&mut self, name: &'static str, c: Control) {
        match self.assignments.iter_mut().find(|a| a.0 == name) {
            Some(a) => a.1 = Some(c),
            None => self.assignments.push((name, Some(c))),
        }
    }

    fn is_assigned(&self, c: Control) -> bool {
        self.assignments.iter().any(|a| a.1 == Some(c))
    }

    fn value(&self, name: &str) -> i32 {
        self.get(name).map_or(0, |c| self.axis[cell(c).0][cell(c).1])
    }

    /// `HShifterValid`: a free button, or the paddles', not used in the shifter already.
    fn shifter_valid(&self, c: Control) -> bool {
        let paddle = self.get("GearUp") == Some(c) || self.get("GearDown") == Some(c);
        // IsInHShifter looks the gears up in order and gives up at the first that is missing
        let mut in_shifter = false;
        for gear in ["Gear1", "Gear2", "Gear3", "Gear4", "Gear5", "Gear6", "Gear7"] {
            match self.get(gear) {
                None => break,
                Some(g) if g == c => {
                    in_shifter = true;
                    break;
                }
                _ => {}
            }
        }
        (!self.is_assigned(c) || paddle) && !in_shifter
    }

    /// `AxisMovement(sender, |old - new|)`: the sum so far.
    fn add(&mut self, m: &Moved) -> i32 {
        let step = (m.old - m.new).abs();
        let sum = &mut self.movement[cell(m.control).0][cell(m.control).1];
        *sum += if step > 25000 { 500 } else { step };
        *sum
    }

    /// `WizardObjectChanged`; `None`: the empty event that going back sends.
    pub fn step(&mut self, m: Option<Moved>) {
        let axis = m.filter(|m| m.control.1);
        let pressed = m.filter(|m| !m.control.1 && m.new == 128);
        if let Some(a) = axis {
            self.axis[cell(a.control).0][cell(a.control).1] = a.new;
        }
        let mut wheel = self.value("Steering");
        match self.stage {
            Welcome => {
                self.back_shown = false;
                self.continue_shown = true;
                if m.is_some_and(|m| !m.control.1) {
                    self.stage = SteeringMove;
                    self.tab = "TabSteering";
                    self.steering_text = self.steering_text.max(0);
                    self.continue_shown = false;
                }
            }
            SteeringMove => {
                self.steering_text = 0;
                if axis.is_some_and(|a| a.ticks < 3) {
                    return;
                }
                if self.get("Steering").is_none() {
                    let Some(a) = axis else { return };
                    if self.add(&a) < 15000 {
                        return;
                    }
                    self.set("Steering", a.control);
                    self.continue_shown = true;
                } else if pressed.is_some() {
                    self.stage = SteeringCenter;
                    self.steering_text = 1;
                    self.continue_shown = false;
                }
            }
            SteeringCenter => {
                self.continue_shown = false;
                if (wheel - 32767).abs() <= 1500 {
                    if let Some(s) = self.get("Steering") {
                        self.movement[cell(s).0][cell(s).1] = 0;
                    }
                    self.continue_shown = true;
                    if pressed.is_some() {
                        self.stage = SteeringDegrees;
                    }
                }
            }
            SteeringDegrees => {
                self.steering_text = 2;
                self.continue_shown = false;
                if (wheel - 32767).abs() >= 1000 {
                    self.continue_shown = true;
                    if pressed.is_some() {
                        self.stage = SteeringDegreesSet;
                        self.steering_text = 3;
                    }
                }
            }
            SteeringDegreesSet => {
                if self.degrees == 0 {
                    if wheel == 32767 {
                        wheel = 32766;
                    }
                    self.degrees = (5898150 / (wheel - 32767)).clamp(-1180, 1180);
                    self.degrees_text = format!("{}°", self.degrees.abs());
                    self.continue_shown = true;
                    if self.degrees < 0 {
                        self.invert_steering = true;
                    }
                }
                if let Some(a) = axis {
                    if self.get("Steering") != Some(a.control) && self.add(&a) > 10000 {
                        self.stage = SteeringDegrees;
                        self.steering_text = 2;
                        self.degrees = 0;
                        return;
                    }
                }
                if pressed.is_some() {
                    self.stage = PedalsThrottle;
                }
            }
            PedalsThrottle => {
                self.continue_shown = false;
                self.tab = "TabPedals";
                self.pedals_text = 0;
                if self.get(PEDALS[0]).is_none() {
                    if let Some(a) = axis.filter(|a| !self.is_assigned(a.control)) {
                        if self.add(&a) > 15000 {
                            self.set(PEDALS[0], a.control);
                            self.continue_shown = true;
                        }
                    }
                } else {
                    self.pressed_down(0, pressed.is_some(), PedalsThrottleRelease);
                }
            }
            PedalsThrottleRelease => {
                if let Some(c) = self.get(PEDALS[0]) {
                    self.movement[cell(c).0][cell(c).1] = 0;
                }
                self.released(0, pressed.is_some(), PedalsBrake);
            }
            PedalsBrake => {
                self.continue_shown = false;
                self.pedals_text = 1;
                self.combine = false;
                if self.get(PEDALS[1]).is_none() {
                    let throttle = self.get(PEDALS[0]);
                    let Some(a) = axis else { return };
                    if self.is_assigned(a.control) && throttle != Some(a.control) {
                        return;
                    }
                    if self.add(&a) > 15000 {
                        self.combine = throttle == Some(a.control);
                        if !self.combine || !self.invert[0] || a.new > self.min[0] {
                            self.set(PEDALS[1], a.control);
                            self.continue_shown = true;
                        }
                    }
                } else {
                    self.pressed_down(1, pressed.is_some(), PedalsBrakeRelease);
                }
            }
            PedalsBrakeRelease => self.released(1, pressed.is_some(), PedalsClutch),
            PedalsClutch => {
                self.continue_shown = false;
                self.pedals_text = 2;
                if self.get(PEDALS[2]).is_none() {
                    let Some(a) = axis else { return };
                    if self.get(PEDALS[0]) == Some(a.control) {
                        self.stage = PedalsDone;
                    } else if !self.is_assigned(a.control) && self.add(&a) > 15000 {
                        self.set(PEDALS[2], a.control);
                        self.continue_shown = true;
                    }
                } else {
                    self.pressed_down(2, pressed.is_some(), PedalsClutchRelease);
                }
            }
            PedalsClutchRelease => self.released(2, pressed.is_some(), PedalsDone),
            PedalsDone => {
                self.pedals_text = 3;
                self.back_shown = true;
                self.back = Back::Pedals;
                self.continue_shown = true;
                if pressed.is_some() {
                    self.stage = GearsSequentialUp;
                    self.back_shown = false;
                }
            }
            GearsSequentialUp => {
                self.reset("Gear");
                self.continue_shown = false;
                self.back_shown = false;
                self.tab = "TabGears";
                self.gears_text = 0;
                if let Some(p) = pressed.filter(|p| !self.is_assigned(p.control)) {
                    self.set("GearUp", p.control);
                    self.stage = GearsSequentialDown;
                }
            }
            GearsSequentialDown => {
                self.reset("GearDown");
                self.back_shown = true;
                self.back = Back::FirstGear;
                self.gears_text = 1;
                if let Some(p) = pressed.filter(|p| !self.is_assigned(p.control)) {
                    self.set("GearDown", p.control);
                    self.stage = GearsHShifterActive;
                }
            }
            GearsHShifterActive => {
                self.gears_text = 2;
                self.reset("Gear1");
                self.back = Back::Gears;
                if axis.is_some_and(|a| self.get(PEDALS[0]) == Some(a.control)) {
                    self.stage = Completed;
                    self.continue_shown = false;
                    self.back_shown = false;
                    return;
                }
                if let Some(p) = pressed.filter(|p| self.shifter_valid(p.control)) {
                    self.set("Gear1", p.control);
                    self.stage = Gears2;
                    self.gears_text = 4;
                }
            }
            Gears2 => self.gear("Gear2", 4, pressed, Gears3),
            Gears3 => self.gear("Gear3", 5, pressed, Gears4),
            Gears4 => self.gear("Gear4", 6, pressed, Gears5),
            Gears5 => self.gear("Gear5", 7, pressed, Gears6),
            Gears6 => {
                self.reset("GearR");
                self.redo_shown = false;
                self.continue_shown = false;
                self.gear("Gear6", 8, pressed, Gears7);
            }
            Gears7 => {
                self.reset("GearR");
                self.redo_shown = false;
                self.continue_shown = false;
                if m.is_some_and(|m| self.get(PEDALS[0]) == Some(m.control)) {
                    self.reset("Gear7");
                    self.stage = GearsR;
                    self.gears_text = 10;
                } else {
                    self.gear("Gear7", 9, pressed, GearsR);
                }
            }
            GearsR => {
                self.gears_text = 10;
                if self.assignments.iter().any(|a| a.0 == "GearR") && m.is_some_and(|m| self.get(PEDALS[0]) == Some(m.control)) {
                    // UnassignGears leaves empty ones behind; GearsSequentialUp clears them
                    self.reset("GearR");
                    for gear in ["Gear1", "Gear2", "Gear3", "Gear4", "Gear5", "Gear6", "Gear7"] {
                        match self.assignments.iter_mut().find(|a| a.0 == gear) {
                            Some(a) => a.1 = None,
                            None => self.assignments.push((gear, None)),
                        }
                    }
                    self.redo_shown = false;
                    self.stage = GearsSequentialUp;
                    self.gears_text = 0;
                    self.continue_shown = false;
                    return;
                }
                let Some(p) = pressed else { return };
                match self.get("GearR") {
                    None => {
                        if self.shifter_valid(p.control) {
                            self.set("GearR", p.control);
                        }
                        self.redo_shown = true;
                        self.continue_shown = true;
                    }
                    Some(r) if r != p.control => {
                        self.stage = Completed;
                        self.continue_shown = false;
                        self.back_shown = false;
                    }
                    Some(_) => {}
                }
            }
            Completed => self.tab = "TabDone",
        }
    }

    fn pressed_down(&mut self, pedal: usize, pressed: bool, next: Stage) {
        self.continue_shown = true;
        if pressed {
            self.max[pedal] = self.value(PEDALS[pedal]);
            self.stage = next;
        }
    }

    fn released(&mut self, pedal: usize, pressed: bool, next: Stage) {
        self.pedals_text = 4;
        if pressed {
            self.min[pedal] = self.value(PEDALS[pedal]);
            if self.min[pedal] > self.max[pedal] {
                self.invert[pedal] = true;
            }
            self.stage = next;
        }
    }

    /// Gears 2 to 7: `text` is the stage's own page of the gears' texts.
    fn gear(&mut self, name: &'static str, text: i32, pressed: Option<Moved>, next: Stage) {
        self.gears_text = text;
        self.reset(name);
        if let Some(p) = pressed.filter(|p| self.shifter_valid(p.control)) {
            self.set(name, p.control);
            self.stage = next;
            self.gears_text = text + 1;
        }
    }

    /// The state as the oracle writes it.
    pub fn line(&self) -> String {
        let yes = |on: bool| if on { "True" } else { "False" };
        let mut assigned: Vec<String> = self
            .assignments
            .iter()
            .map(|(n, c)| c.map_or(format!("{n}=-"), |c| format!("{n}={}{}@{}", if c.1 { "a" } else { "b" }, c.2, c.0)))
            .collect();
        assigned.sort();
        format!(
            "wizard {} {:?} {} {} {} {} continue {} back {} redo {} degrees {} {} {} min {:?} max {:?} {}",
            yes(self.visible),
            self.stage,
            self.tab,
            self.steering_text,
            self.pedals_text,
            self.gears_text,
            yes(self.continue_shown),
            yes(self.back_shown),
            yes(self.redo_shown),
            self.degrees,
            self.degrees_text.trim_end_matches('°'),
            yes(self.invert_steering),
            self.min,
            self.max,
            assigned.join(" ")
        )
    }
}
