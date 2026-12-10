// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 28: CSP's own SCTM::solve (dwrite.dll 4305, body +0x68fd60), which the detour +0x690f70
//! runs in place of acs's for every wheel of a car with CSP's extension (from acs Tyre::addTyreForces).
//! Its callees first, each proven on its own against the running game (csp_oracle kind `Z`). `cfg` is
//! the extension's +0x210 object's +0x20 block; `axle` is Tyre+0x628 / 2 (C's division).

// the negated comparisons keep CSP's comiss branches: NaN goes the way they send it
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use super::lut::lut_value;
use super::lut::maxss;
use super::tyre_contact::LoadCurve;
use super::tyre_d::curve;
use rustyac_math::csp::{expf, powf, sinf};

/// +0x68fc60: the axle's curve (cfg vector 0x23 + axle) at Tyre+0x2ec times `scale`, and the ratio of
/// how far Tyre+0xa4 and Tyre+0x348 sit from it: `[v, 1 / ((|a − v|·k + 1) / (|b − v|·k + 1))]`.
pub fn lut_pair(curve: &[[f32; 2]], x: f32, scale: f32, k: f32, a: f32, b: f32) -> [f32; 2] {
    let v = lut_value(curve, x, false, false) * scale;
    [v, 1.0 / (((a - v).abs() * k + 1.0) / ((b - v).abs() * k + 1.0))]
}

/// +0x8cdbe0 (and +0x8cdb60 with the other curve): the curve (+0x8cdaa0 / +0x8cd9f0, `LoadCurve::at`)
/// at `x` and at its reference, blended by cfg +0x10 (+0x18) + 4·axle.
pub fn d_blend(curve: &LoadCurve, x: f32, blend: f32) -> f32 {
    let (a, b) = (curve.at(x), curve.at(curve.reference));
    (a - b) * blend + b
}

/// +0x8cd610: two 3-number records `[a, b, c]` (the object's +0x2050 and +0x2068 at row +0x23c, column
/// axle) each giving `(1 − a) / exp(powf(c·x, b)) + a`; returns `1 − (1 − product)·k` (k = +0x2048).
pub fn falloff(r1: [f32; 3], r2: [f32; 3], x: f32, k: f32) -> f32 {
    let f = |[a, b, c]: [f32; 3]| (1.0 - a) / expf(powf(c * x, b)) + a;
    1.0 - (1.0 - f(r1) * f(r2)) * k
}

/// +0x68f390's inputs: `x5`, `s`, `k8` its stack arguments 5, 6 and 8, `second` its byte argument 9,
/// `in24` the input's +0x24, `c` cfg +0x1d0, +0x1d8, +0x1e0, +0x1e8, +0x1f0, +0x1f8, +0x200 at the axle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeIn {
    pub x5: f32,
    pub s: f32,
    pub k8: f32,
    pub second: bool,
    pub in24: f32,
    pub c: [f32; 7],
}

/// +0x68f390: past the peak `p = 3 / (x5·0.0128)` a logistic fall towards `in24`; below it the
/// shaped rise from 0 (0 when p is 0).
pub fn shape(i: &ShapeIn) -> f32 {
    let [c1d0, c1d8, c1e0, c1e8, c1f0, c1f8, c200] = i.c;
    let x3 = i.x5 * 0.012_8;
    let p = 3.0 / x3;
    if !(p >= i.s) {
        let d = i.s - p;
        let floor = (1.0 - i.in24) / (d * i.k8 + 1.0) + i.in24;
        let e = expf(powf((d * if i.second { c1d8 } else { c1d0 }).abs(), c1e0));
        let l = e / (e + 1.0);
        let w = ((l - 0.5) + l) - 0.5;
        // +0x1da80c0 is isnan on the double
        return if w.is_nan() { floor } else { w * floor + (1.0 - w) };
    }
    if p == 0.0 {
        return 0.0;
    }
    let inv = 1.0 / p;
    let r = inv * i.s;
    let q = 1.0 - r;
    let h = (3.0 - (r + r)) * (r * r) + q * q * (i.s * x3);
    let n = c1e8 + 1.0;
    let mut v = powf(1.0 - 1.0 / n, -c1e8) * (powf(q, c1e8) * i.s);
    v = v * (n * inv * c1f0) * (1.0 - h) + h;
    powf(r, c1f8) * c200 * (1.0 - v) + v
}

/// +0x68f640's 2D map (cfg +0x218 + 8·axle, when there is one): its holder's constant (+8) when the
/// holder has no table, else the table's first key's y (+4) and the table's value (+0x14a6100).
pub enum Map<'a> {
    Constant(f32),
    Table { y0: f32, eval: &'a dyn Fn(f32, f32) -> f32 },
}

/// +0x68f640's inputs besides the map: Tyre+0x628, +0x2ec, +0x2f4; the input's +0x18, +0x28; cfg
/// +0x4f0, +0x4f8, +0x1b0 at the axle; `shape` for +0x68f390 (its `k8` and `second` set here).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapIn {
    pub wheel: i32,
    pub x: f32,
    pub t2f4: f32,
    pub in18: f32,
    pub in28: f32,
    pub c4f0: f32,
    pub c4f8: f32,
    pub c1b0: f32,
    pub shape: ShapeIn,
}

/// +0x68f640: |the 2D map at (Tyre+0x2ec, ±s)| (the sign by side and Tyre+0x2f4 when the table's first
/// key is negative), or without a map `shape` with `k8 = powf(powf(x / in18, c4f0) + 1)·0.5, c4f8)·c1b0·in28`.
pub fn map_or_shape(map: Option<Map>, i: &MapIn) -> f32 {
    match map {
        Some(Map::Constant(v)) => v.abs(),
        Some(Map::Table { y0, eval }) => {
            // unproven: no car here has the 2D map (kind Z forces only the constant holder)
            static LOGGED: std::sync::Once = std::sync::Once::new();
            LOGGED.call_once(|| eprintln!("CSP tyres: SCTM's 2D map table (+0x68f640) ran (unproven: csp/sctm.rs map_or_shape)"));
            let mut y = i.shape.s;
            if !(y0 >= 0.0) {
                let s = if 0.0 > i.t2f4 { -y } else { y };
                y = (2 * (i.wheel % 2) - 1) as f32 * s;
            }
            eval(i.x, y).abs()
        }
        None => {
            let k8 = powf((powf(i.x / i.in18, i.c4f0) + 1.0) * 0.5, i.c4f8) * i.c1b0 * i.in28;
            shape(&ShapeIn { k8, second: true, ..i.shape })
        }
    }
}

/// +0x8cd7a0's inputs: `on` = the object's byte +0x22b set and +0x22c clear; `angle`, `v` its xmm2 and
/// xmm3, `w5`, `w6`, `w8` its stack floats 5, 6, 8 and `second` its byte 7; Tyre+0x78, +0x2ec, +0x678,
/// +0x254, +0x614; the object's +0x20 block at +0x108, +0x120, +0x128 (axle); cfg +0x18 and +0x10 (axle).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelaxIn {
    pub on: bool,
    pub angle: f32,
    pub v: f32,
    pub w5: f32,
    pub w6: f32,
    pub w8: f32,
    pub second: bool,
    pub t78: f32,
    pub t2ec: f32,
    pub t678: f32,
    pub t254: f32,
    pub t614: f32,
    pub b: [f32; 3],
    pub blend_dy: f32,
    pub blend_dx: f32,
}

/// +0x8cd7a0: `v` as it is when off, else the blend of `(v + w6)/2` and `w5` by `w8 / (f / max(|Tyre+0x614|, 0.5) + w8)`,
/// `f` = v times the load ratio and the D ratio (the Tyre+0x660 object's DX over DY curve, or DY at two loads).
pub fn relax(i: &RelaxIn, dy: &LoadCurve, dx: &LoadCurve) -> f32 {
    if !i.on {
        return i.v;
    }
    let [b108, b120, b128] = i.b;
    let m = maxss(i.t78, b108);
    let r = b108 / m;
    let k = ((1.0 - r) / expf(powf(sinf(i.angle.abs()) * (2.0 / b120), b128)) + r) * m;
    let x = i.t2ec / i.t678;
    let y = |load: f32| d_blend(dy, load, i.blend_dy);
    let f = if i.second { y(i.t2ec) * k / y(i.t678) } else { d_blend(dx, i.t2ec, i.blend_dx) * (k * i.t254) / y(i.t678) } * x * i.v;
    let z = i.w8 / (f / maxss(i.t614.abs(), 0.5) + i.w8);
    (i.v + i.w6) * z * 0.5 + (1.0 - z) * i.w5
}

/// +0x68f820's inputs: `x` its xmm3, `a5` its stack float 5, Tyre+0x348; cfg's curves at +0x2b8, +0x288,
/// +0x238 (+ 24·axle); the model object's curve at +0x148 (references +0x150, values +0x168, spline byte
/// +0x1c8, the thread-local scale as `tyre_d` reads it) and its +0x34, +0x38, +0x1cc.
#[derive(Debug, Clone, PartialEq)]
pub struct CamberIn {
    pub x: f32,
    pub a5: f32,
    pub t348: f32,
    pub g1: Vec<[f32; 2]>,
    pub g2: Vec<[f32; 2]>,
    pub g3: Vec<[f32; 2]>,
    pub spline: bool,
    pub references: Vec<f32>,
    pub values: Vec<f32>,
    pub tagged: Option<f32>,
    pub o34: f32,
    pub o38: f32,
    pub o1cc: f32,
}

/// +0x68f820: the model's curve at `(a5·57.29578 − g1) / g2`, scaled between its floor (its lower value
/// at ±1000) and `g3`; g2 and g3 replaced by cfg's 2D maps (+0x278 / +0x268 + 8·axle) at (Tyre+0x348, x)
/// when there are any. Without curve values a closed form of `a5` and +0x34 / +0x38 / +0x1cc.
pub fn camber_grip(i: &CamberIn, m2: Option<Map>, m3: Option<Map>) -> f32 {
    if i.values.is_empty() {
        let p = i.a5 * i.o34 - i.a5 * i.a5 * i.o38;
        let q = if !(p >= f32::from_bits(0xbe91_4d76)) {
            f32::from_bits(0xbe91_4d76)
        } else {
            let q = super::lut::minss(p, f32::from_bits(0x3e91_4d76));
            if q > -1.0 { q } else { -0.9 }
        };
        return (i.o1cc / (q + 1.0) - i.o1cc) + 1.0;
    }
    let map = |m: Option<Map>, otherwise: f32| match m {
        None => otherwise,
        Some(Map::Constant(v)) => v,
        Some(Map::Table { eval, .. }) => {
            // unproven: no car here has the 2D maps (kind Z forces only the constant holder)
            static LOGGED: std::sync::Once = std::sync::Once::new();
            LOGGED.call_once(|| eprintln!("CSP tyres: SCTM's camber 2D maps (+0x68f820) ran (unproven: csp/sctm.rs camber_grip)"));
            eval(i.t348, i.x)
        }
    };
    let g1 = lut_value(&i.g1, i.x, false, false);
    let g2 = map(m2, lut_value(&i.g2, i.x, false, false));
    let g3 = map(m3, lut_value(&i.g3, i.x, false, false));
    let read = |x: f32| curve(i.spline, &i.references, &i.values, i.tagged, x);
    let (c1, c2) = (read(-1000.0), read(1000.0));
    let lo = super::lut::minss(c2, c1);
    let mut u = (i.a5 * f32::from_bits(0x4265_2ee0) - g1) / g2;
    if i.spline {
        // CSP throws without references
        u = super::lut::minss(maxss(u, i.references[0]), *i.references.last().unwrap());
    }
    let v = read(u);
    let s = maxss(super::lut::minss((g3 - 1.0) / (1.0 - lo) * (v - lo) + 1.0, g3), 0.0);
    maxss(s * (v - 1.0) + 1.0, lo)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces() {
        // a flat curve: v = 2·scale; equal distances give a ratio of 1
        assert_eq!(lut_pair(&[[0.0, 2.0], [1.0, 2.0]], 0.5, 1.5, 0.3, 4.0, 2.0), [3.0, 1.0]);
        // a = 1 records are 1 whatever x is; k = 0 gives 1
        assert_eq!(falloff([1.0, 2.0, 3.0], [1.0, 2.0, 3.0], 0.7, 0.4), 1.0);
        assert_eq!(falloff([0.2, 2.0, 3.0], [0.5, 1.0, 1.0], 0.7, 0.0), 1.0);
        let i = ShapeIn { x5: 100.0, s: 10.0, k8: 0.0, second: false, in24: 0.6, c: [1.0; 7] };
        // p = 3 / 1.28 < s: k8 = 0 keeps the floor at 1, the fall w·1 + (1 − w) is 1
        assert_eq!(shape(&i), 1.0);
        // p = 0 (x5 = ∞) at or under s = 0 is 0
        assert_eq!(shape(&ShapeIn { x5: f32::INFINITY, s: 0.0, ..i }), 0.0);
        let m = MapIn { wheel: 1, x: 0.1, t2f4: -1.0, in18: 1.0, in28: 1.0, c4f0: 1.0, c4f8: 1.0, c1b0: 1.0, shape: i };
        assert_eq!(map_or_shape(Some(Map::Constant(-2.5)), &m), 2.5);
        assert_eq!(map_or_shape(Some(Map::Table { y0: -1.0, eval: &|_, y| y }), &m), 10.0);
        // a power-law curve (exponent 1): D is the scale at any load, the blend keeps it
        let c = LoadCurve { scale: 1.7, exponent: 1.0, reference: 3000.0, references: Vec::new(), values: Vec::new() };
        assert_eq!(d_blend(&c, 4000.0, 0.3), 1.7);
        let r = RelaxIn { on: false, angle: 0.1, v: 0.25, w5: 0.0, w6: 0.0, w8: 1.0, second: false, t78: 1.0, t2ec: 1.0, t678: 1.0, t254: 1.0, t614: 1.0, b: [1.0; 3], blend_dy: 0.0, blend_dx: 0.0 };
        assert_eq!(relax(&r, &c, &c), 0.25);
        // w8 = 0 keeps w5
        assert_eq!(relax(&RelaxIn { on: true, w5: 0.75, w8: 0.0, ..r }, &c, &c), 0.75);
    }
}
