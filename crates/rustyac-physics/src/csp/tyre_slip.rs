// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 6 (rest): dwrite.dll 4305's +0x8cae80, the extended tyre's grip factors from the
//! slip speed (SLIP_VEL_MULT at +0x378, SLIP_VEL_SURFACE_CORR at +0x3a8, the scales at
//! +0x468..+0x490), the THERMAL_MODEL's PERFORMANCE_MAP and the factors' smoothing over the +0x5d8
//! rates. Called by the tyre step (+0x6a5045) and +0x69061d with the extended object (`o`: its
//! first word the car extension `e`). Offsets: `o*` the object's (per wheel), `e*` the extension's.

use super::heap::{Heap, Mem};
use super::lut::lut_value;
use super::lut2d::{build2d, get2d};
use super::tyre_compound::Compound;
use rustyac_math::csp::powf;

/// The call's inputs: xmm2, xmm3, the 6th and 7th arguments (the 5th, Tyre+0x4e8, is not read)
/// and what it reads from the object and the extension.
#[derive(Debug, Clone, PartialEq)]
pub struct SlipIn {
    pub wheel: usize,
    /// xmm2: above 0 the +0x480 / +0x488 scales apply
    pub a3: f32,
    /// xmm3: the slip speed unless `exponent` is above 0
    pub speed: f32,
    /// above 0: the speed is the `exponent`-norm of the scaled o+0x2e0 / o+0x2f0
    pub exponent: f32,
    /// o+0x2d0, o+0x2e0, o+0x2f0
    pub slip: [f32; 3],
    /// e+0x308 set with its byte +8: SLIP_VEL_SURFACE_CORR skipped
    pub surface_off: bool,
    /// o+0x238: the extended thermal model's count
    pub count: i32,
    /// e+0x318 + 0x858 * wheel + 0x1010: the PERFORMANCE_MAP's x
    pub map_x: f32,
    /// count above 3: +0x8eed90's answer, taken as input (not ported)
    pub layered: Option<f32>,
    /// o byte +0x22f: e+0x6ec and the o+0x330 vector of the wheel
    pub smooth: Option<(f32, Vec<[f32; 2]>)>,
}

/// What it writes: the two factors (o+0x390 / o+0x3a0 and the caller's pair), before the smoothing
/// (o+0x3b0 / o+0x3c0), the map's mix (e+0x318 + 0x858 * wheel + 0x100c) and the smoothing vector.
#[derive(Debug, Clone, PartialEq)]
pub struct SlipOut {
    pub out: [f32; 2],
    pub raw: [f32; 2],
    pub mix: Option<f32>,
    pub smooth: Option<Vec<[f32; 2]>>,
}

fn f(c: &Compound, at: usize) -> f32 {
    f32::from_le_bytes(c.bytes[at..at + 4].try_into().unwrap())
}

/// The compound's lookup table at `slot` (empty without one)
pub(crate) fn lut(c: &Compound, slot: usize) -> Vec<[f32; 2]> {
    let bytes = c.vectors.iter().find(|(s, _)| *s == slot).map_or(&[][..], |(_, v)| v);
    bytes.chunks_exact(8).map(|p| [f32::from_le_bytes(p[..4].try_into().unwrap()), f32::from_le_bytes(p[4..].try_into().unwrap())]).collect()
}

// spelled as CSP's branches so NaN takes the same path
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub fn slip_vel(c: &Compound, i: &SlipIn) -> SlipOut {
    let s = i.wheel / 2;
    let p = |at: usize| f(c, at + 4 * s);
    let (mult, surface) = (lut(c, 0x378 + 0x18 * s), lut(c, 0x3a8 + 0x18 * s));
    let (mut k, mut scale) = (p(0x478), p(0x470));
    if i.a3 > 0.0 {
        k *= p(0x488);
        scale *= p(0x480);
    }
    let base = lut_value(&mult, p(0x468), false, false);
    let speed = if i.exponent > 0.0 {
        let a = powf(i.slip[2].abs() * scale, i.exponent);
        powf(a + powf(i.slip[1].abs() * scale, i.exponent), 1.0 / i.exponent)
    } else {
        i.speed
    };
    let inv = 1.0 / base;
    let v = lut_value(&mult, speed + p(0x490), false, false);
    let mut x = 1.0 - (1.0 - v * inv) * k;
    let mut y = 1.0 - (1.0 - v * inv) * p(0x478);
    if !i.surface_off {
        let corr = lut_value(&surface, speed, false, false);
        x *= corr;
        y *= corr;
    }
    let mut mix = None;
    if i.count > 0 {
        let thermal = &c.thermal[i.wheel];
        // +0x320: the PERFORMANCE_MAP holder (null: None), or byte +0xac
        if thermal.map.is_some() || thermal.bytes[0xac] != 0 {
            let (gy, gx) = match i.count > 3 {
                true => {
                    let g = i.layered.expect("+0x8eed90's answer for a count above 3");
                    mix = Some(g);
                    (g, g)
                }
                false => {
                    // a null holder with +0xac set crashes CSP here (it reads the holder's table)
                    let holder = thermal.map.as_ref().expect("CSP reads a null PERFORMANCE_MAP holder");
                    let get = |key: f32| match holder {
                        None => 0.0,
                        Some(t) => {
                            let offset = [0x50, 0x54].map(|a| f32::from_le_bytes(t.head[a..a + 4].try_into().unwrap()));
                            get2d(&build2d(&t.keys, &t.values), offset, [i.map_x, key])
                        }
                    };
                    let gy = get(i.slip[0] * p(0x470) + p(0x490));
                    let gx = get(i.slip[0] * p(0x470) * p(0x480) + p(0x490));
                    let gx = if !(i.slip[1] >= 0.0) { gy } else { gx };
                    let (a, b) = (i.slip[1].abs(), i.slip[2].abs());
                    let sum = a + b;
                    mix = Some(if sum > 0.0 {
                        let r = 1.0 / sum;
                        (a * r) * gx + (b * r) * gy
                    } else {
                        gy
                    });
                    (gy, gx)
                }
            };
            x *= gx;
            y *= gy;
        }
    }
    let raw = [x, y];
    let mut out = raw;
    let smooth = i.smooth.as_ref().map(|(rate, v)| {
        let rates: Vec<f32> = c.vectors.iter().find(|(s, _)| *s == 0x5d8).map_or(vec![], |(_, b)| b.chunks_exact(4).map(|q| f32::from_le_bytes(q.try_into().unwrap())).collect());
        let mut v = v.clone();
        v.resize(rates.len(), [1.0, 1.0]);
        let share = 1.0 / rates.len() as i32 as f32;
        for (k, o) in out.iter_mut().enumerate() {
            let mut sum = 0.0;
            for (j, r) in rates.iter().enumerate() {
                let w = r * rate;
                v[j][k] = (w * *o + v[j][k]) / (w + 1.0);
                sum += v[j][k];
            }
            *o = share * sum;
        }
        v
    });
    SlipOut { out, raw, mix, smooth }
}

/// The call's inputs on the object `o` (its record e at +0) for `wheel`; the layered answer is not there.
pub fn read_in(m: &impl Mem, o: usize, wheel: usize, a3: f32, speed: f32, exponent: f32) -> SlipIn {
    let e = m.ptr(o);
    let surface = m.ptr(e + 0x308);
    SlipIn {
        wheel,
        a3,
        speed,
        exponent,
        slip: [0x2d0, 0x2e0, 0x2f0].map(|a| m.f32(o + a + 4 * wheel)),
        surface_off: surface != 0 && m.u8(surface + 8) != 0,
        count: m.i32(o + 0x238),
        map_x: m.f32(m.ptr(e + 0x318) + 0x858 * wheel + 0x1010),
        layered: None,
        smooth: (m.u8(o + 0x22f) != 0).then(|| {
            let v = o + 0x330 + 24 * wheel;
            (m.f32(e + 0x6ec), (m.ptr(v)..m.ptr(v + 8)).step_by(8).map(|at| [m.f32(at), m.f32(at + 4)]).collect())
        }),
    }
}

/// Its answer into the object and the car (+0x8cae80's writes, but the smoothing vector when its length
/// changes: CSP grows it, the caller's to do; true then).
pub fn write(h: &mut Heap, o: usize, wheel: usize, out: &SlipOut) -> bool {
    for (at, v) in [(0x390, out.out), (0x3b0, out.raw)] {
        h.set_f32(o + at + 4 * wheel, v[0]);
        h.set_f32(o + at + 0x10 + 4 * wheel, v[1]);
    }
    if let Some(mix) = out.mix {
        let car = h.ptr(h.ptr(o) + 0x318);
        h.set_f32(car + 0x858 * wheel + 0x100c, mix);
    }
    let Some(v) = &out.smooth else { return false };
    let at = o + 0x330 + 24 * wheel;
    let (b, e) = (h.ptr(at), h.ptr(at + 8));
    if e - b != 8 * v.len() {
        return true;
    }
    v.iter().flatten().enumerate().for_each(|(k, x)| h.set_f32(b + 4 * k, *x));
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothing_averages_the_rates() {
        let mut c = Compound { bytes: vec![0; 0x5f8], vectors: vec![(0x378, [[0.0f32, 1.0], [10.0, 0.5]].iter().flatten().flat_map(|v| v.to_le_bytes()).collect())], frequency: [[0.0; 6]; 2], thermal: vec![], maps: vec![] };
        c.bytes[0x478..0x47c].copy_from_slice(&1.0f32.to_le_bytes());
        c.bytes[0x470..0x474].copy_from_slice(&1.0f32.to_le_bytes());
        c.vectors.push((0x5d8, [1.0f32, 3.0].iter().flat_map(|v| v.to_le_bytes()).collect()));
        let i = SlipIn { wheel: 0, a3: 0.0, speed: 5.0, exponent: 0.0, slip: [0.0; 3], surface_off: true, count: 0, map_x: 0.0, layered: None, smooth: Some((1.0, vec![])) };
        let o = slip_vel(&c, &i);
        // 0.75 at 5 m/s: each rate's (w * 0.75 + 1) / (w + 1), averaged
        assert_eq!(o.raw, [0.75, 0.75]);
        let want = ((1.0f32 * 0.75 + 1.0) / 2.0 + (3.0f32 * 0.75 + 1.0) / 4.0) * 0.5;
        assert_eq!(o.out, [want, want]);
        assert_eq!(o.smooth.unwrap().len(), 2);
        assert_eq!(slip_vel(&c, &SlipIn { exponent: 2.0, slip: [0.0, 3.0, 4.0], smooth: None, ..i }).raw, [0.75, 0.75]);
    }
}
