// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 24, the record tyre step's end, G7 part 1: dwrite.dll 4305's tyre step +0x6a0570
//! from +0x6a511d (G5 and G6 both arrive here) to +0x6a57a3, then the common end's debug write
//! (+0x6a5808..+0x6a582b). It is acs's `Tyre::step` tail with CSP's changes: the record's extra
//! torque, a brake that cannot turn the wheel backwards (`SLIDING_FIX` / `BRAKES_LIMIT`), no sign
//! lock on driven wheels but the t+0x53c torque, a gas-law pressure. Part 2 (+0x6a582b on, the
//! wheel's gyroscopic torque and the cosmic suspension) is not here.

// CSP's compares: a NaN takes the branch the negated form says
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::tyre::{angular_speed_tail, stays_locked};

/// The acs Tyre's fields G7 reads or writes, named by offset.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Wheel {
    /// brake, hand brake, electric torque
    pub t0: f32,
    pub t4: f32,
    pub t8: f32,
    /// the radius, the inertia
    pub t10: f32,
    pub t1c: f32,
    pub t20: f32,
    pub t44: f32,
    pub t58: i32,
    pub t7c: f32,
    /// the slip angle (radians, the debug data gets degrees)
    pub t2f4: f32,
    /// angular speed, Fx, locked, slip factor
    pub t2fc: f32,
    pub t304: f32,
    pub t30c: u8,
    pub t310: f32,
    /// rolling resistance, feedback torque, loaded radius
    pub t32c: f32,
    pub t334: f32,
    pub t338: f32,
    pub t33c: f32,
    pub t340: f32,
    /// static and dynamic pressure
    pub t344: f32,
    pub t348: f32,
    /// ABS's brake scale
    pub t41c: f32,
    pub t448: f32,
    /// the core temperature
    pub t45c: f32,
    pub t53c: f32,
    pub t564: f32,
    /// driven
    pub t5a1: u8,
    /// the old angular speed
    pub t5b0: f32,
    pub t60c: f32,
    /// the hub's total speed
    pub t614: f32,
    /// the wheel index
    pub t628: i32,
    pub t67c: f32,
    pub t680: f32,
    pub t684: f32,
    /// the tyre's own moment about the axle (VERSION ≥ 10)
    pub t854: f32,
}

/// The extension's +0x308 object (null unless set; it overrides wheel 0's speed and every wheel's
/// pressure from its curves at its +0x10).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Override {
    /// +0x10 (a double)
    pub x: f64,
    /// +0x398 (no speed override), +0x39a (the curve +0x4f0 as the speed), +0x39c (+0x3e8 over t+0x33c, else
    /// +0x3d0 over t+0x338)
    pub b398: bool,
    pub b39a: bool,
    pub b39c: bool,
}

/// The pressure's volume curve holder (the record's +0x20 object's +0x190 + 8·axle): none, a constant
/// (+8, when its curve is null), or a curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Holder {
    None,
    Const(f32),
    Curve,
}

/// G7's inputs besides the Tyre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FinishIn {
    /// the record's +0x2270 + 4·wheel (set to 0 here)
    pub torque: f32,
    /// the wheel's suspension is a cosmic one whose +0x78 object's first byte is set (bl)
    pub cosmic: bool,
    /// +0x2803206: `[PHYSICS_EXPERIMENTS_DONE] SLIDING_FIX` or `BRAKES_LIMIT`
    pub brakes_limit: bool,
    /// rsp+0x60
    pub dt: f32,
    /// the car's +0x3d94 and +0x3e28
    pub car_3d94: i32,
    pub car_3e28: i32,
    /// the extension's +0x308 when set and its byte +8 is
    pub over: Option<Override>,
    /// the car's +0x138 object's +0x100 (the air's temperature)
    pub air_temp: f32,
    /// the record's +0x6b0 and +0x2b0 (+ 4·wheel): the volume curve's point (rbp+0x210: the first's abs, the second)
    pub curve_at: [f32; 2],
    /// the record's +0x238
    pub r238: i32,
    /// the record's +0x20 object's +0x188 + 4·axle and its holder
    pub k: f32,
    pub holder: Holder,
    /// the extension's +0xb0 is 0: the debug data's tyre values
    pub debug: bool,
    /// the step's locals rbp+0x298, +0x29c, +0x2b0, +0x2c8, +0x280, +0x284, +0x100, copied to t+0x7c,
    /// +0x564, +0x684, +0x67c, +0x680, +0x20 (when r238 < 1) and +0x448
    pub locals: [f32; 7],
}

/// What G7 part 1 writes besides the Tyre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FinishOut {
    /// the record's +0x2120 + 4·wheel: the brake torque used
    pub brake: f32,
    /// the debug data's +0x174 / +0x17c + 4·axle and +0x2460 + 4·wheel (when `debug`)
    pub debug: Option<[f32; 3]>,
    /// the debug data's +0x194 + 4·wheel
    pub slip_deg: f32,
}

/// The calls G7 part 1 makes, in its order (each with the Tyre as it is then).
pub struct Calls<'a> {
    /// +0x69e640's cosmic path (the cosmic suspension's own wheel speed; the suspension is not ported)
    pub cosmic_speed: &'a mut dyn FnMut(&mut Wheel),
    /// +0x4023d0 on the extension's +0x308 curve at the offset given
    pub override_curve: &'a dyn Fn(usize, f32) -> f32,
    /// acs's `Tyre::stepRotationMatrix` (slot +0x27f97e8)
    pub rotation: &'a mut dyn FnMut(&mut Wheel),
    /// +0x8c9760 (row 10) on the record, the Tyre and dt
    pub tail: &'a mut dyn FnMut(&mut Wheel),
    /// +0x6a6940 (`Tyre::stepThermalModel`'s hook)
    pub thermal: &'a mut dyn FnMut(&mut Wheel),
    /// +0xb102a0 (the extension's +0x228 object's first +0x418, 1): the air's pressure (kPa)
    pub air: &'a mut dyn FnMut() -> f32,
    /// +0x14a6100: the holder's curve at `curve_at`
    pub volume: &'a dyn Fn([f32; 2]) -> f32,
    /// +0x14a2120 (the extension's +0x308 +0x400, x, 0)
    pub override_pressure: &'a dyn Fn(f32) -> f32,
    /// acs's `Tyre::stepGrainBlister` and `Tyre::stepFlatSpot` (slots +0x27f97b8 / +0x27f97c0) with t+0x614
    pub grain: &'a mut dyn FnMut(&mut Wheel),
    pub flat_spot: &'a mut dyn FnMut(&mut Wheel),
}

/// +0x319150: 1 when x ≥ 0, else (NaN too) −1
fn sign(x: f32) -> f32 {
    if x >= 0.0 {
        1.0
    } else {
        -1.0
    }
}

/// +0x6a0290 with the extension: acs's test, done in place
fn update_locked(t: &mut Wheel) {
    if t.t30c != 0 {
        t.t30c = stays_locked(t.t41c, t.t0, t.t4, t.t338, t.t304, t.t2fc, t.t5a1 != 0) as u8;
    }
}

/// G7 part 1 (+0x6a511d to +0x6a57a3, then +0x6a5808).
pub fn finish(t: &mut Wheel, i: &FinishIn, c: Calls) -> FinishOut {
    let dt = i.dt;
    if i.over.is_some() {
        // unproven: no car or config found that makes the extension's +0x308
        static LOGGED: std::sync::Once = std::sync::Once::new();
        LOGGED.call_once(|| eprintln!("CSP tyres: the extension's +0x308 speed and pressure override is not proven"));
    }
    let mut x7 = i.torque + (t.t32c + t.t8);
    if t.t58 < 10 {
        x7 += t.t338 * t.t304;
    } else {
        x7 -= t.t854;
    }
    let bl = i.cosmic;
    let x6 = t.t41c * t.t0 + t.t4;
    let brake;
    if i.brakes_limit && !bl {
        // the brake stops the wheel, never turns it the other way
        let x9 = dt / t.t1c;
        let x8 = x7 * x9 + t.t2fc;
        let mut x1 = -(sign(x8) * x6);
        if !((x1 * x9 + x8) * x8 >= 0.0) {
            x1 = -(x8 / x9);
        }
        x7 += x1;
        brake = x1.abs();
    } else {
        let s = if 0.0 > t.t2fc { -1.0 } else { 1.0 };
        x7 -= x6 * s;
        brake = x6.abs();
    }
    if !x7.is_finite() {
        x7 = 0.0;
    }
    if !bl {
        t.t334 = x7;
    }
    if t.t5a1 != 0 {
        if !bl {
            update_locked(t);
        }
        t.t5b0 = t.t2fc;
        // ucomiss/je: 0 and NaN skip
        if !(t.t53c == 0.0 || t.t53c.is_nan()) {
            t.t30c = 0;
            t.t334 += t.t53c;
            t.t53c = if i.car_3d94 > i.car_3e28 { 0.0 } else { f32::MIN_POSITIVE };
        }
    } else {
        // +0x69e640
        if bl {
            // unproven: the cosmic suspension is not ported, no installed car has one
            static LOGGED: std::sync::Once = std::sync::Once::new();
            LOGGED.call_once(|| eprintln!("CSP tyres: a cosmic suspension's wheel speed (+0x69e640) is not ported (unproven: taken as given)"));
            (c.cosmic_speed)(t);
        } else {
            update_locked(t);
            let (speed, old, locked) = angular_speed_tail(t.t334, t.t1c, dt, [t.t2fc, t.t5b0], t.t30c != 0, true);
            (t.t2fc, t.t5b0, t.t30c) = (speed, old, locked as u8);
        }
        if let Some(o) = i.over.filter(|o| t.t628 == 0 && !o.b398) {
            let x = o.x as f32;
            t.t2fc = if o.b39a {
                (c.override_curve)(0x4f0, x)
            } else if o.b39c {
                ((c.override_curve)(0x3e8, x) + 1.0) * t.t60c / t.t33c
            } else {
                ((c.override_curve)(0x3d0, x) + 1.0) * t.t60c / t.t338
            };
        }
        (c.rotation)(t);
    }
    if !(t.t614 >= 10.0) {
        t.t310 *= (t.t614 * 0.1).abs();
    }
    (c.tail)(t);
    (c.thermal)(t);
    // kPa to psi
    let air = (c.air)() * f32::from_bits(0x3e14_84d7);
    // the record is never null here (the step already used it); CSP tests it anyway
    let k0 = t.t44 * t.t44 * f32::from_bits(0x3f50_837a);
    let x2 = ((t.t340 * t.t340 - k0) / (t.t10 * t.t10 - k0) - 1.0) * i.k + 1.0;
    let x6 = 1.0 / x2;
    let x3 = match i.holder {
        Holder::None => 1.0,
        Holder::Const(v) => v,
        Holder::Curve => {
            // unproven: no car found whose volume holder has a curve
            static LOGGED: std::sync::Once = std::sync::Once::new();
            LOGGED.call_once(|| eprintln!("CSP tyres: the pressure's volume curve (+0x14a6100) is not proven"));
            (c.volume)([i.curve_at[0].abs(), i.curve_at[1]])
        }
    };
    let kelvin = f32::from_bits(0x4388_9333);
    let x2 = (t.t45c + kelvin) / (i.air_temp + kelvin);
    t.t348 = x2 * (air + t.t344) * (x3 * x6) - air;
    if let Some(o) = i.over {
        let p = (c.override_pressure)(o.x as f32);
        if p > -0.5 {
            t.t348 = p;
        }
    }
    (c.grain)(t);
    (c.flat_spot)(t);
    let debug = i.debug.then_some([t.t338 * 1000.0, (t.t10 - t.t338) * 1000.0, t.t348]);
    let l = i.locals;
    (t.t7c, t.t564, t.t684, t.t67c, t.t680) = (l[0], l[1], l[2], l[3], l[4]);
    if i.r238 < 1 {
        t.t20 = l[5];
    }
    t.t448 = l[6];
    FinishOut { brake, debug, slip_deg: t.t2f4 * f32::from_bits(0x4265_2ee0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brake_stops_the_wheel_without_reversing_it() {
        let mut t = Wheel { t0: 10.0, t41c: 1.0, t1c: 1.0, t2fc: 1.0, t58: 10, t614: 20.0, t10: 0.3, t340: 0.3, t44: 0.2, ..Wheel::default() };
        let i = FinishIn { torque: 0.0, cosmic: false, brakes_limit: true, dt: 0.25, car_3d94: 0, car_3e28: 0, over: None, air_temp: 20.0, curve_at: [0.0; 2], r238: 1, k: 0.0, holder: Holder::None, debug: false, locals: [0.0; 7] };
        let mut nothing = |_: &mut Wheel| {};
        let (mut a, mut b, mut c2, mut d, mut e) = (nothing, nothing, nothing, nothing, nothing);
        let out = finish(&mut t, &i, Calls { cosmic_speed: &mut nothing, override_curve: &|_, _| 0.0, rotation: &mut a, tail: &mut b, thermal: &mut c2, air: &mut || 100.0, volume: &|_| 1.0, override_pressure: &|_| 0.0, grain: &mut d, flat_spot: &mut e });
        // 10 N·m for 0.25 s would turn 1 rad/s into −1.5: the brake used is only what stops it
        assert_eq!(out.brake, 4.0);
        assert_eq!(t.t2fc, 0.0);
    }
}
