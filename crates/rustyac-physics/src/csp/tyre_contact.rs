// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 7: dwrite.dll 4305's addGroundContact body +0x6a7190 (the hook +0x6a70c0 at
//! acs+0x283f54) for a tyre of VERSION 10 or more (Tyre+0x58; below, acs's original runs), with the
//! load curve +0x8cdb60 / +0x8cd9f0 and the vertical damper's RK4 +0x7f71e0 / +0x7f7130. What the
//! hub answers (its frame, vtable+8; the point velocity, vtable+16), getCorrectedD (+0x69ee20) and
//! the global grip scale come in; the force goes out with the hub call CSP makes. Offsets as in
//! csp::tyre_rate: `t*` the acs Tyre's, `e*` the car extension's (per wheel), compound pairs by
//! axle. Its one other write (+0x72d200: CSP's car debug app data) and the debug drawing have no
//! physics.

// the negated comparisons keep CSP's comiss branches: NaN goes the way they send it
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use super::heap::{Heap, Mem};
use super::lut::{maxss, minss};
use super::tyre_compound::Compound;
use super::tyre_ext::Extended;
use crate::curve::Curve;
use rustyac_math::csp::{atanf, pow, powf};

/// The load curve at Tyre+0x660 (+0x8cd9f0): +8, +0xc, +0x18, and its acs Curve at +0x40
/// (references +0x48, values +0x60).
#[derive(Debug, Clone, PartialEq)]
pub struct LoadCurve {
    pub scale: f32,
    pub exponent: f32,
    pub reference: f32,
    pub references: Vec<f32>,
    pub values: Vec<f32>,
}

impl LoadCurve {
    /// +0x8cd9f0: without values `scale * x^exponent / x` (0 at x = 0 or NaN), else the curve at x
    /// held inside its references (acs `Curve::getCubicSplineValue` 0x1402068f0, through slot +0x27f8cc8).
    pub(crate) fn at(&self, x: f32) -> f32 {
        if self.values.is_empty() {
            return if x == 0.0 || x.is_nan() { 0.0 } else { (powf(x, self.exponent) * self.scale) / x };
        }
        let Some(&last) = self.references.last() else { return 0.0 };
        let v = if x >= self.references[0] { minss(last, x) } else { self.references[0] };
        let pairs: Vec<(f32, f32)> = self.references.iter().copied().zip(self.values.iter().copied()).collect();
        Curve::from_pairs(&pairs).get_cubic_spline_value(v)
    }

    /// +0x8cdb60: the curve at `x`, its share against the reference's by the compound's +0x18 pair
    fn blend(&self, c: &Compound, axle: usize, x: f32) -> f32 {
        let a = self.at(x);
        let b = self.at(self.reference);
        ((a - b) * f(c, 0x18 + 4 * axle)) + b
    }
}

/// Where CSP sends the force (Tyre+0x640's suspension and car).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Route {
    /// a cphys_suspension_cosmic with its +0x78 flag: its own vtable+0x110 (force, point)
    Cosmic,
    /// the car's +0x3d10 set: hub vtable+0xc0 (force, torque about the hub off its axle, zero)
    Torque,
    /// hub vtable+0x18: addForceAtPos(force, point, driven (Tyre+0x5a1), true)
    Plain,
}

/// The function's inputs. The car extension's are `None` for a tyre without one.
#[derive(Debug, Clone, PartialEq)]
pub struct ContactIn {
    pub wheel: usize,
    /// car+0x6ec
    pub dt: f32,
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// the hub's frame (vtable+8), row-major 4x4: row 0 the axle, row 3 the centre
    pub frame: [f32; 16],
    /// the hub's velocity at `pos` (vtable+16)
    pub velocity: [f32; 3],
    /// car+0x308's +0x358 / +0x35c when that object is on (its byte +8) and this is wheel 0
    pub object: Option<[f32; 2]>,
    /// getCorrectedD(1.0) (+0x69ee20) and *(*(+0x2814e40)+0x198)+0x128, read with the extension only
    pub corrected_d: f32,
    pub grip_scale: f32,
    pub t10: f32,
    pub t14: f32,
    pub t18: f32,
    pub t44: f32,
    pub t78: f32,
    pub t94: f32,
    pub ta8: f32,
    pub t2fc: f32,
    pub t348: f32,
    pub t378: f32,
    pub t614: f32,
    pub t678: f32,
    /// +0x588..+0x59c
    pub t588: [f32; 6],
    /// +0x578 set: +0x57c replaces the load at the end
    pub external: Option<f32>,
    /// Tyre+0x640 (the car) is set
    pub car: bool,
    pub route: Route,
    pub curve: LoadCurve,
    /// e+0x28, e+0x4d0, e+0x4e0, e+0x20f0 and e+12*(0x2c8+w)
    pub e28: f32,
    pub e4d0: f32,
    pub e4e0: f32,
    pub e20f0: f32,
    pub e_velocity: [f32; 3],
}

/// What the function reads and writes again: the Tyre's and the extension's.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Wheel {
    pub t50: f32,
    pub t2e8: f32,
    pub t2ec: f32,
    pub t318: f32,
    pub t338: f32,
    pub t33c: f32,
    pub t340: f32,
    pub t5a4: u32,
    pub e158: f32,
    pub e290: f32,
    pub e2a0: f32,
    pub e2b0: f32,
    pub e5b0: f32,
    pub e5c0: f32,
    pub e660: f32,
    pub e690: f32,
    pub e6b0: f32,
    pub e200c: f32,
}

/// What else comes out: the force and its hub call, the slip fields zeroed (+0x618, +0x604, +0x5b4,
/// +0x308, +0x300, +0x314, +0x2f4) when there is no contact, the load history entry (e+0x80c).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ContactOut {
    pub force: Option<([f32; 3], Route, [f32; 3])>,
    pub cleared: bool,
    pub ring: Option<f32>,
}

fn f(c: &Compound, at: usize) -> f32 {
    f32::from_le_bytes(c.bytes[at..at + 4].try_into().unwrap())
}

/// +0x7f7130: the damper's rate at `x`
fn rate(x: f32, v: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    let p = powf(x.abs(), d);
    let s = if x >= 0.0 { p } else { -p };
    ((v * a) - ((v.abs() * b) * s)) - ((v * c) * p)
}

/// +0x7f71e0: one RK4 step of `rate` from `x` over `h`
pub(crate) fn rk4(x: f32, v: f32, h: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    let k1 = rate(x, v, a, b, c, d);
    let hh = h * 0.5;
    let k2 = rate(hh * k1 + x, v, a, b, c, d);
    let k3 = rate(k2 * hh + x, v, a, b, c, d);
    let k4 = rate(k3 * h + x, v, a, b, c, d);
    ((k4 + (((k3 + k3) + k1) + (k2 + k2))) * h) * f32::from_bits(0x3e2a_aaab) + x
}

/// +0x6a7190 from where the hub's frame is read.
pub fn contact(ext: Option<(&Extended, &Compound)>, i: &ContactIn, s: &mut Wheel) -> ContactOut {
    let (w, axle) = (i.wheel, i.wheel / 2);
    let mut out = ContactOut::default();
    // the distance from the point to the hub's axle (a 10-unit segment through the centre)
    let (a, centre) = ([i.frame[0], i.frame[1], i.frame[2]], [i.frame[12], i.frame[13], i.frame[14]]);
    let p0: [f32; 3] = std::array::from_fn(|k| centre[k] - a[k] * 5.0);
    let p1: [f32; 3] = std::array::from_fn(|k| centre[k] + a[k] * 5.0);
    let d: [f32; 3] = std::array::from_fn(|k| p1[k] - p0[k]);
    let v: [f32; 3] = std::array::from_fn(|k| i.pos[k] - p0[k]);
    let len = (((d[1] * d[1]) + (d[0] * d[0])) + d[2] * d[2]).sqrt();
    let cz = d[1] * v[0] - v[1] * d[0];
    let cy = v[2] * d[0] - d[2] * v[0];
    let cx = d[2] * v[1] - d[1] * v[2];
    let mut dist = (((cx * cx) + (cy * cy)) + cz * cz).sqrt() * (1.0 / len);
    s.t318 = dist;
    let pressure_k = ((i.t348 - i.ta8) * i.t94) + i.t14;
    let mut radius = i.t10;
    if let Some((e, c)) = ext {
        let pair = |o: usize| f(c, o + 4 * axle);
        let p = pair(0x180) as f64;
        s.t50 = pair(0x4d0) * f32::from_bits(0x3a83_126f);
        radius += (i.t2fc.abs() * s.t50) + ((i.t2fc * i.t2fc) * (pair(0x4d8) * f32::from_bits(0x3586_37bd)));
        if s.t2e8 > 0.0 {
            dist = radius - s.t2e8;
            s.t318 = dist;
        }
        let k2 = pressure_k as f64 + pressure_k as f64;
        let mut x10 = (i.e4d0.abs() as f64 * p) / (pair(0x138) as f64 * k2);
        let mut x9 = (i.e4e0.abs() as f64 * p) / (pair(0x140) as f64 * k2);
        if e.flags[7] {
            let q = p * 0.5;
            x10 = s.e6b0.abs() as f64 * q;
            x9 = s.e690.abs() as f64 * q;
        } else {
            let (c1, c2) = (f32::from_bits(0x3d67_d95c), f32::from_bits(0x3f71_826a));
            let sq = minss(i.t614 * i.t614, 1.0);
            s.e6b0 = (((i.e4d0 * c1) / (pair(0x138) * pressure_k)) * sq) + s.e6b0 * c2;
            s.e690 = s.e690 * c2 - ((i.e4e0 * c1) / (pressure_k * pair(0x140))) * sq;
        }
        // the sidewall stretch: c - (c^p - |slip|^p)^(1/p), the carcass's p-norm
        let cmax = pair(0x130);
        let a = pow(cmax as f64, p).abs();
        let b = pow((x9 * x9 + x10 * x10).sqrt(), p);
        let m = a - b;
        let m = if m > 0.0 { m } else { 0.0 };
        let stretch = (cmax as f64 - pow(m, 1.0 / p)) as f32;
        let thr = (cmax + i.t44) - stretch;
        let on = (minss(i.t10, dist) > thr) as u32 as f32;
        let stretch = ((on * stretch) * e.sidewall_stretch_scale) + ((1.0 - e.sidewall_stretch_scale) * stretch);
        let ratio = s.t2ec / i.t678;
        let r47 = i.curve.blend(c, axle, i.t678);
        let r48 = i.curve.blend(c, axle, s.t2ec);
        let g = ((((r48 * i.t78) / r47) * ratio) * (i.corrected_d * i.grip_scale)) / maxss(i.t614.abs(), 10.0);
        let blend = i.dt / (g + i.dt);
        s.e290 = ((1.0 - blend) * s.e290) + (stretch * blend);
        radius += (i.e28 * f32::from_bits(0xba83_126f)) - s.e290;
    } else {
        radius += i.t2fc.abs() * s.t50;
        if s.t2e8 > 0.0 {
            dist = radius - s.t2e8;
            s.t318 = dist;
        }
    }
    if !(i.t378 >= 1.0) {
        radius = (radius - i.t44) * i.t378 + i.t44;
    }
    s.t340 = radius;
    s.t33c = radius;
    let contact = if dist >= radius && 0.0 >= s.t2e8 {
        s.t2e8 = 0.0;
        s.t2ec = 0.0;
        false
    } else {
        s.t2e8 = radius - dist;
        let rim = if i.t378 > 0.0 && s.t5a4 & 4 == 0 { f32::from_bits(0x3cd0_13a9) } else { 0.0 };
        s.t5a4 = if i.t44 - rim > dist { s.t5a4 | 8 } else { s.t5a4 & !8 };
        if 0.0 >= s.t2e8 {
            s.t2e8 = 0.0;
            s.t2ec = 0.0;
        }
        !(0.0 >= s.t2e8)
    };
    if !contact {
        out.cleared = true;
        s.t338 = radius;
        if ext.is_some() {
            s.e158 = 0.0;
        }
    } else {
        s.t338 = dist;
        let k = if dist > i.t44 { maxss(pressure_k, 0.0) } else { 200_000.0 };
        let mut vel = i.velocity;
        if let Some([o358, o35c]) = i.object {
            let t = &i.t588;
            vel[0] += o35c * t[0] - o358 * t[3];
            vel[1] += o35c * t[1] - o358 * t[4];
            vel[2] += o35c * t[2] - o358 * t[5];
        }
        if ext.is_some() {
            s.e660 = k;
            vel = std::array::from_fn(|n| vel[n] - i.e_velocity[n]);
        }
        let along = (vel[1] * i.normal[1] + vel[0] * i.normal[0]) + vel[2] * i.normal[2];
        let mut damping = -(along * i.t18);
        let mut depth = s.t2e8;
        if let Some((_, c)) = ext {
            let pair = |o: usize| f(c, o + 4 * axle);
            let mean = (along + s.e5b0) * 0.5;
            s.e5b0 = along;
            let v = minss(mean.abs(), pair(0x4b0)) * if mean < 0.0 || mean.is_nan() { 1.0 } else { -1.0 };
            let gain = pair(0x5c0);
            let mut extra = 0.0;
            if gain > 0.0 {
                let x = rk4(s.e158, v, i.dt, pair(0x5a0), pair(0x5a8), pair(0x5b8), pair(0x5b0)) * gain;
                extra = x * (1.0 - i.dt / (i.dt + pair(0x5c8)));
            }
            s.e158 = extra;
            depth += extra;
            damping += (pair(0x170) * i.e20f0) * k;
            s.e5c0 = damping;
            let blend = i.dt / (pair(0x110) / maxss(i.t614.abs(), 1.0) + i.dt);
            let spring = maxss(depth, 0.0) * k;
            s.e2b0 = ((spring + s.e2a0) * blend) * 0.5 + (1.0 - blend) * s.e2b0;
            s.e2a0 = spring;
        }
        if !(depth > 0.0) {
            damping = 0.0;
        }
        let load = maxss(maxss(depth, 0.0) * k + damping, 0.0);
        s.t2ec = load;
        let force: [f32; 3] = std::array::from_fn(|n| i.normal[n] * load);
        let torque = if i.route == Route::Torque {
            let d: [f32; 3] = std::array::from_fn(|n| i.pos[n] - centre[n]);
            let z = d[0] * force[1] - force[0] * d[1];
            let y = d[2] * force[0] - force[2] * d[0];
            let x = force[2] * d[1] - d[2] * force[1];
            let along = (x * a[0] + y * a[1]) + z * a[2];
            [x - along * a[0], y - a[1] * along, z - a[2] * along]
        } else {
            [0.0; 3]
        };
        if i.route == Route::Cosmic {
            // unproven: no installed car has a cphys_suspension_cosmic with its +0x78 flag; the force
            // is the proven one, only its hub call (the cosmic's vtable+0x110) is not seen
            static LOGGED: std::sync::Once = std::sync::Once::new();
            LOGGED.call_once(|| eprintln!("CSP tyres: a cosmic suspension takes the contact force (unproven: tyre_contact.rs Route::Cosmic)"));
        }
        out.force = Some((force, i.route, torque));
    }
    // the tail: the external load, its smoothing and history, the loaded radius
    if let Some(load) = i.external {
        s.t2ec = load;
    }
    if let Some((e, c)) = ext.filter(|_| i.car) {
        let blend = i.dt / (i.dt + 0.5);
        s.e200c = (1.0 - blend) * s.e200c + blend * s.t2ec;
        assert!(w < 4, "+0x6a7190: wheel {w} past the load history (CSP's _Xlen)");
        out.ring = Some(maxss(s.t2ec, 0.0));
        if s.t338 > i.t44 && !(0.0 >= s.t2ec) {
            let k = f(c, 0x4c8 + 4 * axle);
            let r = s.t33c;
            if e.flags[0] {
                // USE_NEW_ROLL_RADIUS: the arc under the chord the flat patch cuts
                let q = r - s.t2e8;
                let chord = if q > 0.0 && r > q { 2.0 * (r * r - q * q).sqrt() } else { 0.0 };
                let angle = atanf((chord * 0.5) / s.t338);
                s.t33c = ((f32::from_bits(0x4049_0fdb) - angle) * r) * f32::from_bits(0x3ea2_f98c)
                    + (chord / (k + 1.0)) * f32::from_bits(0x3e22_f98c);
            } else {
                s.t33c = r - (r - s.t338) * k;
            }
        }
    }
    out
}

/// [`contact`]'s inputs on memory: the Tyre `t`, the record `e`, its object `o` (0: none) at the point
/// `pos` with the normal `normal`. `i` holds what is not there: the hub's answers, the corrected D, the
/// track's grip, the route, and the load curve's points.
pub fn with_mem(m: &impl Mem, t: usize, e: usize, o: usize, i: ContactIn) -> (ContactIn, Wheel) {
    let w = m.i32(t + 0x628) as usize;
    let f = |at: usize| m.f32(t + at);
    let x = |at: usize| if o == 0 { 0.0 } else { m.f32(o + at + 4 * w) };
    let object = m.ptr(e + 0x308);
    let v3 = |at: usize| [m.f32(at), m.f32(at + 4), m.f32(at + 8)];
    let l = t + 0x660;
    let input = ContactIn {
        wheel: w,
        dt: m.f32(e + 0x6ec),
        object: (object != 0 && m.u8(object + 8) != 0 && w == 0).then(|| [m.f32(object + 0x358), m.f32(object + 0x35c)]),
        t10: f(0x10),
        t14: f(0x14),
        t18: f(0x18),
        t44: f(0x44),
        t78: f(0x78),
        t94: f(0x94),
        ta8: f(0xa8),
        t2fc: f(0x2fc),
        t348: f(0x348),
        t378: f(0x378),
        t614: f(0x614),
        t678: f(0x678),
        t588: std::array::from_fn(|k| f(0x588 + 4 * k)),
        external: (m.u8(t + 0x578) != 0).then(|| f(0x57c)),
        car: m.ptr(t + 0x640) != 0,
        curve: LoadCurve { scale: m.f32(l + 8), exponent: m.f32(l + 0xc), reference: m.f32(l + 0x18), ..i.curve },
        e28: x(0x28),
        e4d0: x(0x4d0),
        e4e0: x(0x4e0),
        e20f0: x(0x20f0),
        e_velocity: if o == 0 { [0.0; 3] } else { v3(o + 12 * (0x2c8 + w)) },
        ..i
    };
    let s = Wheel {
        t50: f(0x50),
        t2e8: f(0x2e8),
        t2ec: f(0x2ec),
        t318: f(0x318),
        t338: f(0x338),
        t33c: f(0x33c),
        t340: f(0x340),
        t5a4: m.u32(t + 0x5a4),
        e158: x(0x158),
        e290: x(0x290),
        e2a0: x(0x2a0),
        e2b0: x(0x2b0),
        e5b0: x(0x5b0),
        e5c0: x(0x5c0),
        e660: x(0x660),
        e690: x(0x690),
        e6b0: x(0x6b0),
        e200c: x(0x200c),
    };
    (input, s)
}

/// [`contact`]'s writes to the Tyre `t` and the object `o` (0: none)
pub fn write(h: &mut Heap, t: usize, o: usize, s: &Wheel, out: &ContactOut) {
    let w = h.i32(t + 0x628) as usize;
    if out.cleared {
        // the slip fields, zeroed inside
        for at in [0x618, 0x61c, 0x604, 0x608, 0x5b4, 0x308, 0x300, 0x304, 0x314, 0x2f4, 0x2f8] {
            h.set_f32(t + at, 0.0);
        }
    }
    for (at, v) in [(0x50, s.t50), (0x2e8, s.t2e8), (0x2ec, s.t2ec), (0x318, s.t318), (0x338, s.t338), (0x33c, s.t33c), (0x340, s.t340)] {
        h.set_f32(t + at, v);
    }
    h.set_u32(t + 0x5a4, s.t5a4);
    if o == 0 {
        return;
    }
    for (at, v) in [(0x158, s.e158), (0x290, s.e290), (0x2a0, s.e2a0), (0x2b0, s.e2b0), (0x5b0, s.e5b0), (0x5c0, s.e5c0), (0x660, s.e660), (0x690, s.e690), (0x6b0, s.e6b0), (0x200c, s.e200c)] {
        h.set_f32(o + at + 4 * w, v);
    }
    if let Some(ring) = out.ring {
        let k = (w << 7) + (h.u32(o + 0x2040) & 0x7f) as usize;
        h.set_f32(o + 0x80c + 4 * k, ring);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rk4_of_a_linear_rate_is_its_taylor_series() {
        // rate = v*a when b = c = 0: x + h*v*a exactly for representable values
        assert_eq!(rk4(1.0, 2.0, 0.5, 3.0, 0.0, 0.0, 1.0), 4.0);
    }

    #[test]
    fn a_tyre_off_the_ground_has_no_force() {
        let i = ContactIn {
            wheel: 0,
            dt: 0.003,
            pos: [0.0, -1.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            frame: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            velocity: [0.0; 3],
            object: None,
            corrected_d: 1.0,
            grip_scale: 1.0,
            t10: 0.3,
            t14: 200_000.0,
            t18: 500.0,
            t44: 0.2,
            t78: 1.0,
            t94: 0.0,
            ta8: 0.0,
            t2fc: 0.0,
            t348: 0.0,
            t378: 1.0,
            t614: 0.0,
            t678: 1.0,
            t588: [0.0; 6],
            external: None,
            car: true,
            route: Route::Plain,
            curve: LoadCurve { scale: 1.0, exponent: 1.0, reference: 1.0, references: Vec::new(), values: Vec::new() },
            e28: 0.0,
            e4d0: 0.0,
            e4e0: 0.0,
            e20f0: 0.0,
            e_velocity: [0.0; 3],
        };
        let mut s = Wheel::default();
        let o = contact(None, &i, &mut s);
        assert_eq!((o.force, o.cleared, s.t318, s.t2ec, s.t338), (None, true, 1.0, 0.0, 0.3));
        // 0.25 m from the axle with a 0.3 m tyre: 0.05 m deep, 10 kN
        let mut s = Wheel::default();
        let o = contact(None, &ContactIn { pos: [0.0, -0.25, 0.0], ..i }, &mut s);
        assert!((s.t2ec - 10_000.0).abs() < 1.0, "{}", s.t2ec);
        assert_eq!(o.force.map(|f| f.1), Some(Route::Plain));
    }
}
