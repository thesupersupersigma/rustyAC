// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 2: the extended tyre's per-step radial rate and falloff, as dwrite.dll 4305's tyre
//! step +0x6a0570 computes them between +0x6a0893 and +0x6a0cd7 (with +0x8c8ff0 and +0x8c9150) from
//! the current compound entry (csp::tyre_compound) and the extended physics object (csp::tyre_ext).
//! Offsets: `t*` the acs Tyre's, `e*` the extended object's (per wheel unless said), entries the
//! compound's (front/rear pairs). Its last write (+0x72d200: CSP's car debug app data) has no physics.

use super::heap::Mem;
use super::lut::{lut_value, maxss};
use super::lut2d::{build2d, get2d};
use super::tyre_compound::Compound;
use super::tyre_ext::Extended;

/// The step's inputs as the tyre and the object hold them when the block starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateIn {
    pub wheel: usize,
    pub dt: f32,
    pub t94: f32,
    pub t2f0: f32,
    pub t2fc: f32,
    pub t344: f32,
    pub t348: f32,
    pub t45c: f32,
    pub t4e8: f32,
    pub t60c: f32,
    pub t610: f32,
    /// the wheel's THERMAL_MODEL object's +0xd0 and +0x28, when the compound has one
    pub thermal: Option<[f32; 2]>,
    /// e+0x5a0
    pub e5a0: f32,
    /// e+0x640, e+0x650: the smoothing state
    pub state: [f32; 2],
}

/// What the block writes: t+0x14 (the radial rate), t+0x7c, t+0x250 (also t+0x684), t+0x560
/// (also t+0x688), and the new e+0x640 / e+0x650.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateOut {
    pub t14: f32,
    pub t7c: f32,
    pub t250: f32,
    pub t560: f32,
    pub state: [f32; 2],
    /// the step's local rbp+0x10 (process's rate): the rate plus the base before the base comes off
    pub k10: f32,
}

/// The block's inputs read at the Tyre `tyre` and the record `e` (its extension object at e+0x210),
/// with the compound entry's index (from o+0x20).
pub fn read_in(m: &impl Mem, tyre: usize, e: usize, dt: f32) -> (RateIn, usize) {
    let obj = m.ptr(e + 0x210);
    let wheel = m.i32(tyre + 0x628) as usize;
    let entry = m.ptr(obj + 0x20);
    let thermal = m.ptr(entry + 0xe8 + 8 * wheel);
    let t = |at: usize| m.f32(tyre + at);
    let input = RateIn {
        wheel,
        dt,
        t94: t(0x94),
        t2f0: t(0x2f0),
        t2fc: t(0x2fc),
        t344: t(0x344),
        t348: t(0x348),
        t45c: t(0x45c),
        t4e8: t(0x4e8),
        t60c: t(0x60c),
        t610: t(0x610),
        thermal: (thermal != 0).then(|| [m.f32(thermal + 0xd0), m.f32(thermal + 0x28)]),
        e5a0: m.f32(obj + 0x5a0 + 4 * wheel),
        state: [m.f32(obj + 0x640 + 4 * wheel), m.f32(obj + 0x650 + 4 * wheel)],
    };
    (input, (entry - m.ptr(obj + 0x8)) / 0x5f8)
}

/// Where the block's outputs go: (name, address, value) for the Tyre `tyre` and the object `obj`.
pub fn writes(tyre: usize, obj: usize, wheel: usize, out: &RateOut) -> [(&'static str, usize, f32); 8] {
    [
        ("t+0x14", tyre + 0x14, out.t14),
        ("t+0x7c", tyre + 0x7c, out.t7c),
        ("t+0x250", tyre + 0x250, out.t250),
        ("t+0x684", tyre + 0x684, out.t250),
        ("t+0x560", tyre + 0x560, out.t560),
        ("t+0x688", tyre + 0x688, out.t560),
        ("e+0x640", obj + 0x640 + 4 * wheel, out.state[0]),
        ("e+0x650", obj + 0x650 + 4 * wheel, out.state[1]),
    ]
}

fn f(c: &Compound, at: usize) -> f32 {
    f32::from_le_bytes(c.bytes[at..at + 4].try_into().unwrap())
}

fn lut(c: &Compound, slot: usize) -> Vec<[f32; 2]> {
    let bytes = c.vectors.iter().find(|(s, _)| *s == slot).map_or(&[][..], |(_, v)| v);
    bytes.chunks_exact(8).map(|p| [f32::from_le_bytes(p[..4].try_into().unwrap()), f32::from_le_bytes(p[4..].try_into().unwrap())]).collect()
}

/// sub_1814A2120 / sub_1814A3780 without extrapolation: 0 for no point, the y of one, else linear
fn at(c: &Compound, slot: usize, x: f32) -> f32 {
    lut_value(&lut(c, slot), x, false, false)
}

pub fn rate(c: &Compound, e: &Extended, i: &RateIn) -> RateOut {
    let axle = i.wheel / 2;
    let rear = 0x18 * axle;
    // the temperature for +0x8c9150, the THERMAL_MODEL's mix of it; the falloffs' (+0x8c8ff0)
    let mut temp = i.t45c;
    let falloff_temp = if e.thermal_version >= 1 { i.t4e8 } else { (i.t45c + i.t4e8) * 0.5 };
    if let Some([mix, t]) = i.thermal {
        temp = (1.0 - mix) * i.t45c + mix * t;
    }
    let (t250, t560) = (at(c, 0x80 + rear, falloff_temp), at(c, 0xb0 + rear, falloff_temp));
    let t7c = at(c, 0x50 + rear, temp);
    // the rate: CAMBER_SPRING_MULT at the camber in degrees, RATE, SPRING_ANGULAR_K(_2)
    let base = (i.t348 - i.t344) * i.t94;
    let pair = |o: usize| f(c, o + 4 * axle);
    let camber = at(c, 0x20 + rear, i.t2f0 * f32::from_bits(0x4265_2ee6));
    let k = (i.t2fc * i.t2fc) * pair(0x4e8) + (camber * (base + pair(0x4a8)) - base);
    let k = i.t2fc.abs() * pair(0x4e0) + k;
    // CAMBER_SPRING_MULT_MAP (|camber| in degrees, e+0x5a0); a holder without values gives its +8 (0)
    let mult = match c.maps.iter().find(|(s, _)| *s == 0x228 + 8 * axle) {
        None => 1.0,
        Some((_, None)) => 0.0,
        Some((_, Some(t))) => {
            let offset = [0x50, 0x54].map(|a| f32::from_le_bytes(t.head[a..a + 4].try_into().unwrap()));
            get2d(&build2d(&t.keys, &t.values), offset, [i.t2f0.abs() * f32::from_bits(0x4265_2ee0), i.e5a0])
        }
    };
    let k10 = ((base + k) * mult) * at(c, 0x438 + rear, temp);
    let k = k10 - base;
    // in series with RIM_RATE, then smoothed over RELAXATION_LENGTH_VERT
    let series = 1.0 / ((1.0 / e.rim_rate[axle]) + (1.0 / k));
    let speed = maxss((i.t610 * i.t610 + i.t60c * i.t60c).sqrt(), 5.0);
    let blend = i.dt / (pair(0x110) / speed + i.dt);
    let t14 = (1.0 - blend) * i.state[0] + ((series + i.state[1]) * blend) * 0.5;
    RateOut { t14, t7c, t250, t560, state: [t14, series], k10 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_compound_smooths_toward_the_rate() {
        // no lookup tables: CAMBER_SPRING_MULT and RATE give 0, so k = -base and series = -base (rim +inf)
        let c = Compound { bytes: vec![0; 0x5f8], vectors: Vec::new(), frequency: [[0.0; 6]; 2], thermal: Vec::new(), maps: Vec::new() };
        let e = Extended::load(&Vec::new(), &Vec::new(), false, true);
        let i = RateIn { wheel: 2, dt: 0.003, t94: 2.0, t2f0: 0.0, t2fc: 0.0, t344: 0.0, t348: -100.0, t45c: 20.0, t4e8: 30.0, t60c: 0.0, t610: 0.0, thermal: None, e5a0: 0.0, state: [0.0, 0.0] };
        let o = rate(&c, &e, &i);
        assert_eq!((o.state[1], o.t7c, o.t250), (200.0, 0.0, 0.0));
        // RELAXATION_LENGTH_VERT 0: the blend is 1, half of the new and the last series rate
        assert_eq!((o.t14, o.state[0]), (100.0, 100.0));
    }
}
