// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 24, the record tyre step's end, G7 part 1: dwrite.dll 4305's tyre step +0x6a0570
//! from +0x6a511d (G5 and G6 both arrive here) to +0x6a57a3, then the common end's debug write
//! (+0x6a5808..+0x6a582b). It is acs's `Tyre::step` tail with CSP's changes: the record's extra
//! torque, a brake that cannot turn the wheel backwards (`SLIDING_FIX` / `BRAKES_LIMIT`), no sign
//! lock on driven wheels but the t+0x53c torque, a gas-law pressure. Part 2 (`torque`, Resume 25,
//! +0x6a582b..+0x6a5bda): the wheel's gyroscopic torque given to the suspension (cosmic ones split it).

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
    /// G7 part 2's held object (r13)
    pub t3a0: usize,
}

macro_rules! wheel_at {
    ($($f:ident: $t:ty = $o:literal),*) => {
        impl Wheel {
            /// The fields of the Tyre at `t` (piece 10's join: its calls work on the heap)
            pub fn load(m: &impl super::heap::Mem, t: usize) -> Wheel {
                Wheel { $($f: { let mut b = [0; std::mem::size_of::<$t>()]; m.bytes(t + $o, &mut b); <$t>::from_le_bytes(b) }),* }
            }
            pub fn store(&self, h: &mut super::heap::Heap, t: usize) {
                $(h.write(t + $o, &self.$f.to_le_bytes());)*
            }
        }
    };
}
wheel_at!(t0: f32 = 0x0, t4: f32 = 0x4, t8: f32 = 0x8, t10: f32 = 0x10, t1c: f32 = 0x1c, t20: f32 = 0x20, t44: f32 = 0x44, t58: i32 = 0x58, t7c: f32 = 0x7c, t2f4: f32 = 0x2f4, t2fc: f32 = 0x2fc, t304: f32 = 0x304, t30c: u8 = 0x30c, t310: f32 = 0x310, t32c: f32 = 0x32c, t334: f32 = 0x334, t338: f32 = 0x338, t33c: f32 = 0x33c, t340: f32 = 0x340, t344: f32 = 0x344, t348: f32 = 0x348, t41c: f32 = 0x41c, t448: f32 = 0x448, t45c: f32 = 0x45c, t53c: f32 = 0x53c, t564: f32 = 0x564, t5a1: u8 = 0x5a1, t5b0: f32 = 0x5b0, t60c: f32 = 0x60c, t614: f32 = 0x614, t628: i32 = 0x628, t67c: f32 = 0x67c, t680: f32 = 0x680, t684: f32 = 0x684, t854: f32 = 0x854, t3a0: usize = 0x3a0);

/// The extension's +0x308 object, CSP's tyre tester (+0x45f0f0: a car with data/tyre_tester.ini, offline
/// races only; on while its +8 is set, which no ini does). It overrides wheel 0's speed and every wheel's
/// pressure from its curves at its +0x10.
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

/// The pressure's volume curve holder (the record's +0x20 object's +0x190 + 8·axle: the current compound's
/// PRESSURE_GAIN_MAP, csp::tyre_compound): none, a constant
/// (+8, when its curve is null), or a curve.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Holder {
    #[default]
    None,
    Const(f32),
    Curve,
}

/// G7's inputs besides the Tyre.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FinishIn {
    /// the record's +0x2270 + 4·wheel (set to 0 here)
    pub torque: f32,
    /// the wheel's suspension is a cosmic one whose +0x78 object's first byte is set (bl): suspensions.ini
    /// [COSMIC] ENABLE_WHEEL_BODIES=1 (+0x8752b2)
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

/// `i` (the step's locals, dt, cosmic, brakes_limit) with what G7 reads of the Tyre `tyre`, its car
/// (t+0x640), the record `e` and its extension object (e+0x210).
pub fn with_mem(m: &impl super::heap::Mem, tyre: usize, e: usize, i: FinishIn) -> FinishIn {
    let o = m.ptr(e + 0x210);
    let w = m.i32(tyre + 0x628) as usize;
    let car = m.ptr(tyre + 0x640);
    let obj = m.ptr(o + 0x20);
    let holder = m.ptr(obj + 0x190 + 8 * (w / 2));
    let e308 = m.ptr(e + 0x308);
    FinishIn {
        torque: m.f32(o + 0x2270 + 4 * w),
        car_3d94: m.i32(car + 0x3d94),
        car_3e28: m.i32(car + 0x3e28),
        over: (e308 != 0 && m.u8(e308 + 8) != 0).then(|| Override { x: m.f64(e308 + 0x10), b398: m.u8(e308 + 0x398) != 0, b39a: m.u8(e308 + 0x39a) != 0, b39c: m.u8(e308 + 0x39c) != 0 }),
        air_temp: m.f32(m.ptr(car + 0x138) + 0x100),
        curve_at: [m.f32(o + 0x6b0 + 4 * w), m.f32(o + 0x2b0 + 4 * w)],
        r238: m.i32(o + 0x238),
        k: m.f32(obj + 0x188 + 4 * (w / 2)),
        holder: if holder == 0 {
            Holder::None
        } else if m.ptr(holder) == 0 {
            Holder::Const(m.f32(holder + 8))
        } else {
            Holder::Curve
        },
        debug: m.i32(e + 0xb0) == 0,
        ..i
    }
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
            // the cosmic suspension's own wheel speed is not ported (a cosmic car's suspension, C7): taken as given
            static LOGGED: std::sync::Once = std::sync::Once::new();
            LOGGED.call_once(|| eprintln!("CSP tyres: a cosmic suspension's wheel speed (+0x69e640) is not ported (taken as given)"));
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
        Holder::Curve => (c.volume)([i.curve_at[0].abs(), i.curve_at[1]]),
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

/// G7 part 2's inputs.
pub struct TorqueIn {
    /// t+0x640 and the extension (r12) both set
    pub has_car: bool,
    /// r13: rbp+0x258 at G7 (+0x6a4ec6 / +0x6a504a reload it), the hub the prologue swapped out of +0x3a0 (or 0)
    pub held: usize,
    /// the suspension's type (+0x36): 1 and 3 have no torque, 5 is cosmic
    pub kind: u8,
    /// a cosmic suspension's +0x78 flag (suspensions.ini [COSMIC] ENABLE_WHEEL_BODIES)
    pub wheel_bodies: bool,
    /// the extension's +0x1c0 object's +0x70 and +0x74, when it is set
    pub split: Option<[f32; 2]>,
    pub car_3e34: f32,
    /// the extension's +0xb0 is 0
    pub debug: bool,
}

/// What part 2 takes as given: the suspension's vtable and the cosmic suspension's calls.
pub struct TorqueCalls<'a> {
    /// vtable +0xa8's second vector (rbp-0x30, the debug dot's)
    pub axis: &'a mut dyn FnMut() -> [f32; 3],
    /// vtable +8's matrix, its first row
    pub matrix: &'a mut dyn FnMut() -> [f32; 3],
    /// vtable +0x38
    pub angular: &'a mut dyn FnMut() -> [f32; 3],
    /// vtable +0x20
    pub apply: &'a mut dyn FnMut([f32; 3]),
    /// +0x887da0 on the cosmic suspension
    pub split: &'a mut dyn FnMut([f32; 3]),
    /// +0x886be0's first float, +0x887030's two (wheel 0 of a cosmic suspension)
    pub hub: &'a mut dyn FnMut() -> f32,
    pub angles: &'a mut dyn FnMut() -> [f32; 2],
    /// vtable +0x48's float
    pub travel: &'a mut dyn FnMut() -> f32,
}

#[derive(Debug, Default, PartialEq)]
pub struct TorqueOut {
    /// the extension's +0x498 + 12·wheel
    pub torque: Option<[f32; 3]>,
    /// the extension's +0x320 object's +0xe48, +0xf44 (radians), +0xf48
    pub cosmic: Option<[f32; 3]>,
    /// the debug data's +0x184 and +0x22d0 (+ 4·wheel)
    pub debug_dot: Option<f32>,
    pub debug_travel: Option<f32>,
}

/// x86's SSE result: of NaNs the first operand's (quieted), else the second's, else the default NaN (sign
/// set). Spelled out: LLVM swaps a product's operands and folds -(k·-x), and ARM's rule differs.
pub(crate) fn x86(a: f32, b: f32, r: f32) -> f32 {
    if !r.is_nan() {
        r
    } else if a.is_nan() {
        f32::from_bits(a.to_bits() | 0x40_0000)
    } else if b.is_nan() {
        f32::from_bits(b.to_bits() | 0x40_0000)
    } else {
        f32::from_bits(0xffc0_0000)
    }
}
pub(crate) fn mul(a: f32, b: f32) -> f32 {
    x86(a, b, a * b)
}
fn sub(a: f32, b: f32) -> f32 {
    x86(a, b, a - b)
}
fn add(a: f32, b: f32) -> f32 {
    x86(a, b, a + b)
}

/// +0x2bbaf0; the scalar is the first operand
fn scale(v: [f32; 3], k: f32) -> [f32; 3] {
    v.map(|x| mul(k, x))
}

/// G7 part 2 (+0x6a582b to +0x6a5bda).
pub fn torque(t: &mut Wheel, i: &TorqueIn, c: TorqueCalls) -> TorqueOut {
    let mut out = TorqueOut::default();
    if !i.has_car || i.held != 0 {
        if i.held != 0 {
            t.t3a0 = i.held;
        }
        return out;
    }
    let w = t.t628;
    if !matches!(i.kind, 1 | 3) {
        let axis = (c.axis)();
        let m = (c.matrix)();
        let ang = (c.angular)();
        // +0x2be110: the row normalised, (y² + x²) + z²
        let sum = add(add(mul(m[1], m[1]), mul(m[0], m[0])), mul(m[2], m[2]));
        let root = x86(sum, sum, sum.sqrt());
        let inv = x86(1.0, root, 1.0 / root);
        let neg = |v: [f32; 3]| v.map(|x| -x);
        let v = scale(neg(scale(neg(scale(m, inv)), t.t2fc)), t.t1c);
        // +0x2be0a0: v × ang
        let tq = [sub(mul(ang[2], v[1]), mul(v[2], ang[1])), sub(mul(v[2], ang[0]), mul(ang[2], v[0])), sub(mul(v[0], ang[1]), mul(ang[0], v[1]))];
        out.torque = Some(tq);
        if i.kind != 5 {
            (c.apply)(if w < 2 { scale(tq, 1.0) } else { tq });
        } else if !i.wheel_bodies {
            match i.split.filter(|_| w < 2) {
                Some([k70, k74]) => {
                    // +0x35fe80: [0, 1], NaN 0
                    let x = x86(i.car_3e34, k74, i.car_3e34 / k74).abs();
                    let x = if x >= 0.0 { x.min(1.0) } else { 0.0 };
                    let part = mul(sub(1.0, x), k70);
                    (c.apply)(scale(tq, sub(1.0, part)));
                    (c.split)(scale(tq, part));
                }
                None => (c.apply)(tq),
            }
        }
        if i.kind == 5 && w == 0 {
            let e48 = (c.hub)();
            let a = (c.angles)();
            out.cosmic = Some([e48, mul(mul(a[0], std::f32::consts::PI), f32::from_bits(0x3bb6_0b61)), a[1]]);
        }
        if !i.debug {
            return out;
        }
        out.debug_dot = Some(add(add(mul(axis[1], tq[1]), mul(axis[0], tq[0])), mul(axis[2], tq[2])));
    }
    if i.debug {
        out.debug_travel = Some((c.travel)());
    }
    out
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

    #[test]
    fn torque_nans_as_csp() {
        // CSP's answers to two NaN calls on tc_cosmic, forced (CSP_ORACLE_NAN=1, Task C5l Resume 26): x86's NaN
        // signs from the operand order, held on every target
        let f = f32::from_bits;
        let (n, p) = (0xffc0_0000, 0x7fc0_0000);
        let i = TorqueIn { has_car: true, held: 0, kind: 5, wheel_bodies: true, split: Some([f(0x3f00_0000), f(0x4117_3333)]), car_3e34: 0.0, debug: false };
        for (w, want, cosmic) in [(0, [n, p, p], Some([n, n, p])), (1, [n, p, p], None)] {
            let mut t = Wheel { t2fc: f(n), t1c: f(0x3faf_5c29), t628: w, ..Wheel::default() };
            let out = torque(
                &mut t,
                &i,
                TorqueCalls { axis: &mut || [f(n); 3], matrix: &mut || [1.0, 0.0, 0.0], angular: &mut || [f(n); 3], apply: &mut |_| {}, split: &mut |_| {}, hub: &mut || f(n), angles: &mut || [f(n), f(p)], travel: &mut || f(n) },
            );
            assert_eq!(out.torque.map(|v| v.map(f32::to_bits)), Some(want), "wheel {w}");
            assert_eq!(out.cosmic.map(|v| v.map(f32::to_bits)), cosmic, "wheel {w}");
        }
    }

    #[test]
    fn torque_spin_axis_cross_body_rate_with_x86_nans() {
        let mut t = Wheel { t2fc: 10.0, t1c: 2.0, t628: 2, ..Wheel::default() };
        let i = TorqueIn { has_car: true, held: 0, kind: 0, wheel_bodies: false, split: None, car_3e34: 0.0, debug: true };
        let applied = std::cell::Cell::new([0.0; 3]);
        let out = torque(
            &mut t,
            &i,
            TorqueCalls { axis: &mut || [0.0, 0.0, 1.0], matrix: &mut || [2.0, 0.0, 0.0], angular: &mut || [0.0, 1.0, 0.0], apply: &mut |v| applied.set(v), split: &mut |_| {}, hub: &mut || 0.0, angles: &mut || [0.0; 2], travel: &mut || 7.0 },
        );
        // axis (1,0,0)·20 × (0,1,0) = (0,0,20)
        assert_eq!(out.torque, Some([0.0, 0.0, 20.0]));
        assert_eq!(applied.get(), [0.0, 0.0, 20.0]);
        assert_eq!((out.debug_dot, out.debug_travel), (Some(20.0), Some(7.0)));
        // of two NaNs the first operand's; a NaN made from numbers is the default NaN, sign set
        let (p, q) = (f32::from_bits(0x7fc0_0000), f32::from_bits(0xffc0_0000));
        assert_eq!([mul(p, q), mul(q, p), mul(0.0, f32::INFINITY)].map(f32::to_bits), [0x7fc0_0000, 0xffc0_0000, 0xffc0_0000]);
    }
}
