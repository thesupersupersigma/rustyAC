// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 41, piece 10's thermal functions on the heap: `Tyre::stepThermalModel`'s body
//! (+0x6a69a0, from its hook +0x6a6940), `stepTyreBlankets` (+0x6a6fe0), the heat per contact sector
//! (+0x8c9f50) and its weight (+0x8c9d00). Without extended thermals (o+0x238 below 1, the BDC cars)
//! the body runs acs's own with t+0x20 scaled by o+0x2210; from 2 on CSP works out the inputs and
//! calls the model's hooks itself. Every call out is the caller's ([`Call`]): acs's own, the hooks,
//! the layered thermals (+0x8ed220, +0x8ed450, +0x8ef660: not ported) and the two functions here.

use super::heap::{Heap, Mem};
use super::tyre_driver::unproven;
use super::tyre_finish::{mul, x86};
use rustyac_math::csp::{exp, pow};

/// A call the body makes, in its order; `th` is the wheel's layered thermal object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    /// acs's stepThermalModel (slot +0x27f9768) on the Tyre, CSP's hooks inside
    Vanilla,
    /// +0x6ae380 on the model t+0x420: camber, the pressure's ratio less 1, the input
    AddInput(f32, f32, f32),
    /// acs's addThermalCoreInput (slot +0x27f9840)
    CoreInput(f32),
    /// +0x6adb60 (the step's hook): dt, angular speed, camber
    Step(f32, f32, f32),
    /// +0x6a6fe0 ([`blankets`])
    Blankets,
    /// +0x8ed220 (th): load over t+0x678, camber in degrees, the depth
    LayeredInputs(usize, f32, f32, f32),
    /// +0x8ed450 (th, the model): the pressure's ratio less 1, the input
    LayeredAdd(usize, f32, f32),
    /// +0x8ef660 (th, the Tyre): dt
    LayeredStep(usize, f32),
    /// +0x8c9f50 ([`sector_heat`])
    Sectors,
}

impl Call {
    /// The call's arguments as bits, for a comparison.
    pub fn bits(&self) -> (u8, [u64; 4]) {
        let b = |v: f32| v.to_bits() as u64;
        match *self {
            Call::Vanilla => (0, [0; 4]),
            Call::AddInput(a, c, d) => (1, [b(a), b(c), b(d), 0]),
            Call::CoreInput(a) => (2, [b(a), 0, 0, 0]),
            Call::Step(a, c, d) => (3, [b(a), b(c), b(d), 0]),
            Call::Blankets => (4, [0; 4]),
            Call::LayeredInputs(th, a, c, d) => (5, [th as u64, b(a), b(c), b(d)]),
            Call::LayeredAdd(th, a, c) => (6, [th as u64, b(a), b(c), 0]),
            Call::LayeredStep(th, a) => (7, [th as u64, b(a), 0, 0]),
            Call::Sectors => (8, [0; 4]),
        }
    }
}

/// Acs's own on the Tyre at `t` with t+0x20 scaled by `k` (1 or NaN: as it is); a changed t+0x20 is scaled back.
fn scaled(h: &mut Heap, t: usize, k: f32, call: &mut dyn FnMut(&mut Heap, Call)) {
    if k == 1.0 || k.is_nan() {
        return call(h, Call::Vanilla);
    }
    let x = h.f32(t + 0x20);
    let k = if k > 0.001 { k } else { 0.001 };
    let kx = k * x;
    h.set_f32(t + 0x20, kx);
    call(h, Call::Vanilla);
    let now = h.f32(t + 0x20);
    // ucomiss / jz: an unordered pair counts as unchanged
    h.set_f32(t + 0x20, if kx == now || kx.is_nan() || now.is_nan() { x } else { now / k });
}

/// +0x6a69a0: stepThermalModel's body for the Tyre `t` of record `e`, `hub` the hub's matrix (vtable +8).
pub fn body(h: &mut Heap, t: usize, e: usize, dt: f32, hub: &mut dyn FnMut() -> [f32; 16], call: &mut dyn FnMut(&mut Heap, Call)) {
    let o = h.ptr(e + 0x210);
    let w = h.i32(t + 0x628) as usize;
    if h.i32(o + 0x238) < 1 {
        scaled(h, t, h.f32(o + 0x2210 + 4 * w), call);
        return call(h, Call::Sectors);
    }
    let entry = h.ptr(o + 0x20);
    let th = |h: &Heap| h.ptr(entry + 0xe8 + 8 * w);
    h.set_u32(t + 0x450, 0);
    if h.i32(o + 0x238) < 2 {
        scaled(h, t, h.f32(o + 0x2210 + 4 * w), call);
    } else {
        let (a, b) = (h.f32(o + 0x4d0 + 4 * w), h.f32(o + 0x4e0 + 4 * w));
        // stored before the finite test: a NaN's bits as SSE leaves them (the first operand's)
        let (a, b) = (a * a, b * b);
        let s = mul(mul(x86(a, b, a + b).sqrt(), h.f32(o + 0x2d0 + 4 * w)), mul(h.f32(o + 0x2210 + 4 * w), h.f32(t + 0x20)));
        h.set_f32(t + 0x330, s);
        // an infinite or NaN input: CSP logs "INFINITE TIRE THERMAL INPUT" (with its log on) and skips
        if s.to_bits() & 0x7f80_0000 != 0x7f80_0000 {
            let (p, ideal) = (h.f32(t + 0x348), h.f32(t + 0xa4));
            let m = ((ideal / p) - 1.0) * h.f32(t + 0x9c) + 1.0;
            let mut rolling = h.f32(t + 0x24);
            if p >= 0.0 {
                rolling *= m;
            }
            let version = h.i32(t + 0x58);
            let mut input = s;
            if version < 5 {
                input = ((rolling * h.f32(t + 0x2fc)) * h.f32(t + 0x2ec)) * 0.001 + s;
                h.set_f32(t + 0x330, input);
            }
            let (surface, speed) = (h.f32(t + 0x28), h.f32(t + 0x2fc));
            let mut extra = ((h.f32(t + 0x2ec) * 0.001) * speed) * (m * surface);
            if h.i32(o + 0x238) >= 3 {
                extra = (speed * h.f32(t + 0x32c)).abs() * surface;
            }
            if version >= 6 {
                input += extra;
                h.set_f32(t + 0x330, input);
            }
            if h.i32(o + 0x74c) >= 1 {
                let m = hub();
                let k = 1.0 / h.f32(t + 0xc);
                let wear = k * h.f32(o + 0x6b0 + 4 * w);
                let d = (((h.f32(t + 0x3f4) - m[12]) * m[0] + (h.f32(t + 0x3f8) - m[13]) * m[1]) + (h.f32(t + 0x3fc) - m[14]) * m[2]) * k;
                let left = 0.5 - d;
                let depth = if left >= 0.0 { if left < 1.0 { left } else { 1.0 } } else { 0.0 } + wear;
                let camber = h.f32(t + 0x2f0) * f32::from_bits(0x4265_2ee0);
                call(h, Call::LayeredInputs(th(h), h.f32(t + 0x2ec) / h.f32(t + 0x678), camber, depth));
                call(h, Call::LayeredAdd(th(h), p / ideal - 1.0, h.f32(t + 0x330)));
            } else {
                call(h, Call::AddInput(h.f32(t + 0x2f0), p / ideal - 1.0, input));
            }
            if h.i32(t + 0x58) >= 5 {
                call(h, Call::CoreInput(((rolling * h.f32(t + 0x2fc)) * h.f32(t + 0x2ec)) * 0.001));
            }
            call(h, Call::Step(dt, h.f32(t + 0x2fc), h.f32(t + 0x2f0)));
        }
        let car = h.ptr(t + 0x640);
        if car != 0 && h.u8(h.ptr(car + 0x138) + 0xb8) != 0 {
            call(h, Call::Blankets);
        }
    }
    call(h, Call::LayeredStep(th(h), dt));
    call(h, Call::Sectors);
    if h.i32(o + 0x238) > 0 {
        let th = th(h);
        if h.ptr(th + 0x320) != 0 || h.u8(th + 0xac) != 0 {
            h.set_u32(t + 0x4e4, h.u32(th + 0xfc));
        }
    }
}

/// +0x6a6fe0, stepTyreBlankets for the Tyre `t` of record `e`: while they are on, the temperature
/// setTemperature's hook (+0x6adcc0, mask 15) gets; above 10 km/h they come off.
pub fn blankets(h: &mut Heap, t: usize, e: usize) -> Option<f32> {
    if h.u8(t + 0x64c) == 0 {
        return None;
    }
    let speed = h.f32(h.ptr(t + 0x640) + 0x3e90);
    if speed > f32::from_bits(0x4031_c71d) || speed.is_nan() {
        h.write(t + 0x64c, &[0]);
    }
    let o = h.ptr(e + 0x210);
    let v = if o == 0 { f32::MAX } else { h.f32(h.ptr(o + 0x20) + 0xe0 + 4 * (h.i32(t + 0x628) / 2) as usize) };
    // FLT_MAX (or NaN: ucomiss) leaves acs's: the blankets' temperature, at most the optimum
    if v != f32::MAX && !v.is_nan() {
        return Some(v);
    }
    let (a, b) = (h.f32(t + 0x84c), h.f32(t + 0x48));
    Some(if a < b { a } else { b })
}

/// +0x8c9d00: the weight of a sector's heat by the contact patch's temperature, `cp` the
/// getCurrentCPTemp hook's answer on the model (t+0x420, camber t+0x2f0).
pub fn weight(h: &impl Mem, o: usize, t: usize, cp: impl FnOnce() -> f32) -> f64 {
    let (car, w) = (h.ptr(t + 0x640), h.i32(t + 0x628));
    if car == 0 || !(0..4).contains(&w) {
        return 0.0;
    }
    let w = w as usize;
    if h.f32(o + 0x2d0 + 4 * w) <= 0.05 && h.f32(car + 0x3e90) <= 1.0 {
        return 0.0;
    }
    let entry = h.ptr(o + 0x20);
    let th = h.ptr(entry + 0xe8 + 8 * w);
    let layered = h.i32(o + 0x238) >= 4;
    let x = if layered {
        static ONCE: std::sync::Once = std::sync::Once::new();
        unproven(&ONCE, "the layered thermals' temperature +0x8edec0 is not ported: the contact patch's taken");
        let b = h.f32(th + 0xa8);
        let cp = cp();
        cp * (1.0 - b) + b * cp
    } else {
        cp()
    } as f64;
    let k = if layered { h.f32(th + 0x110) } else { -30.0 } as f64;
    let d = |b: u64| f64::from_bits(b);
    let k19 = k * d(0x3faa_f286_bca1_af28);
    let a = exp((if x < 10.0 { x } else { 10.0 }) * 0.055 - (k19 + 0.9));
    let v = ((a / (a + 1.0)) * d(0x3fe5_70a3_d70a_3d70) + 0.33) + ((x - 0.9) - k19) * 0.00025;
    let c = exp(pow((x - k).abs(), 3.2) * d(0xbe7e_8108_0ced_afe9)) * 0.94 + 0.06;
    h.f32(entry + 0x1a0 + 4 * (w / 2)) as f64 * (v / c)
}

/// What +0x8c9f50 leaves on the debug page (+0x72d200) for the wheel: +0xf8 the sum, +0x118 the
/// weight and, at every 151st call, +0x108 the sectors' average.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectorsDebug {
    pub sum: f32,
    pub weight: f32,
    pub average: Option<f32>,
}

/// +0x8c9f50: this step's heat into the contact's sectors (o+0x38's vector of the wheel, grown to
/// the model's t+0x420 elements), `weight` [`weight`]'s answer; none without a car.
pub fn sector_heat(h: &mut Heap, o: usize, t: usize, dt: f32, weight: impl FnOnce(&Heap) -> f64) -> Option<SectorsDebug> {
    if h.ptr(t + 0x640) == 0 {
        return None;
    }
    let n = h.i32(t + 0x420);
    h.set_u32(o + 0x244, n as u32);
    let w = h.i32(t + 0x628) as usize;
    let (v, tri) = (o + 0x38 + 24 * w, o + 0x98 + 24 * w);
    let len = |h: &Heap| (h.ptr(v + 8).wrapping_sub(h.ptr(v)) as i64 >> 2) as u64;
    if len(h) < n as i64 as u64 {
        // a new vector of n zeros moved in, the old block freed
        let size = 4 * n as usize;
        let new = super::tyre_driver::moved(h, h.ptr(v), size, 0);
        h.write(new, &vec![0; size]);
        h.set_ptr(v, new);
        h.set_ptr(v + 8, new + size);
        h.set_ptr(v + 16, new + size);
    }
    let count = |h: &Heap| (h.ptr(tri + 8).wrapping_sub(h.ptr(tri)) as i64 / 12) as u64;
    let per = count(h) / h.i32(t + 0x424) as i64 as u64;
    let sq = |h: &Heap, a: usize, b: usize| h.f32(a) * h.f32(a) + h.f32(b) * h.f32(b);
    let s = ((sq(h, t + 0x304, t + 0x300) * sq(h, t + 0x608, t + 0x604)).sqrt() * dt) as f64 * f64::from_bits(0x3eb0_c6f7_a0b5_ed8d);
    let each = s / ((per as f32 * h.f32(t + 0xc)) * ((f32::from_bits(0x40c9_0fdb) / n as f32) * h.f32(t + 0x10))) as f64;
    let weight = weight(h);
    let sum = o + 0x28 + 4 * w;
    h.set_f32(sum, 0.0);
    let at = |h: &Heap, s: u64| {
        // CSP's bounds check (_Xlen)
        assert!(s < len(h), "+0x8c9f50: sector {s} past the vector's {}", len(h));
        h.ptr(v) + 4 * s as usize
    };
    let mut k = 0;
    while k < count(h) {
        let a = at(h, h.i32(h.ptr(tri) + 12 * k as usize + 4) as i64 as u64);
        h.set_f32(a, (weight * each) as f32 + h.f32(a));
        h.set_f32(sum, h.f32(a) / count(h) as f32 + h.f32(sum));
        k += 1;
    }
    let calls = o + 0x248;
    let average = (h.i32(calls) > 150).then(|| {
        let m = h.i32(o + 0x244);
        let mut total = 0.0f32;
        for i in 0..m.max(0) as u64 {
            total += h.f32(at(h, i));
        }
        h.set_u32(calls, 0);
        total / m as f32
    });
    h.set_u32(calls, h.u32(calls).wrapping_add(1));
    Some(SectorsDebug { sum: h.f32(sum), weight: weight as f32, average })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Tyre, record, object and compound entry for wheel 1 with the BDC path (o+0x238 = 0).
    fn world() -> (Heap, usize, usize, usize) {
        let mut h = Heap::default();
        let (t, e, o, entry, car, data) = (h.alloc(0x858), h.alloc(0x6f0), h.alloc(0x22a8), h.alloc(0x200), h.alloc(0x3ea0), h.alloc(0x100));
        for (at, n) in [(t, 0x858), (e, 0x6f0), (o, 0x22a8), (entry, 0x200), (car, 0x3ea0), (data, 0x100)] {
            h.write(at, &vec![0; n]);
        }
        h.set_ptr(e + 0x210, o);
        h.set_ptr(o + 0x20, entry);
        h.set_ptr(t + 0x640, car);
        h.set_ptr(car + 0x138, data);
        h.set_u32(t + 0x628, 1);
        (h, t, e, o)
    }

    #[test]
    fn scaled_body_puts_the_factor_back() {
        let (mut h, t, e, o) = world();
        h.set_f32(t + 0x20, 2.0);
        h.set_f32(o + 0x2210 + 4, 1.5);
        let mut seen = Vec::new();
        body(&mut h, t, e, 0.003, &mut || unreachable!(), &mut |h, c| {
            if c == Call::Vanilla {
                seen.push(h.f32(t + 0x20));
            } else {
                seen.push(-1.0);
            }
        });
        assert_eq!(seen, [3.0, -1.0]);
        assert_eq!(h.f32(t + 0x20), 2.0);
    }

    #[test]
    fn blankets_come_off_above_10_kmh() {
        let (mut h, t, e, o) = world();
        let car = h.ptr(t + 0x640);
        h.write(t + 0x64c, &[1]);
        h.set_f32(car + 0x3e90, 3.0);
        h.set_f32(t + 0x84c, 80.0);
        h.set_f32(t + 0x48, 85.0);
        h.set_f32(h.ptr(o + 0x20) + 0xe0, f32::MAX);
        assert_eq!((blankets(&mut h, t, e), h.u8(t + 0x64c)), (Some(80.0), 0));
        assert_eq!(blankets(&mut h, t, e), None);
    }

    #[test]
    fn sectors_grow_and_take_the_heat() {
        let (mut h, t, _, o) = world();
        let tri = h.alloc(24);
        h.write(tri, &[0u8; 24]);
        h.set_u32(tri + 4, 2);
        h.set_u32(tri + 16, 2);
        h.set_ptr(o + 0x98 + 24, tri);
        h.set_ptr(o + 0x98 + 24 + 8, tri + 24);
        h.set_u32(t + 0x420, 4);
        h.set_u32(t + 0x424, 1);
        for (at, v) in [(0x300, 1.0), (0x604, 2.0), (0xc, 0.3), (0x10, 0.2)] {
            h.set_f32(t + at, v);
        }
        let d = sector_heat(&mut h, o, t, 0.01, |_| 2.0).unwrap();
        let v = h.ptr(o + 0x38 + 24);
        assert_eq!(h.ptr(o + 0x40 + 24) - v, 16);
        let heat = h.f32(v + 8);
        assert!(heat > 0.0 && h.f32(v) == 0.0);
        assert_eq!((d.sum, d.average, h.u32(o + 0x248)), (heat / 2.0 + heat / 4.0, None, 1));
    }
}
