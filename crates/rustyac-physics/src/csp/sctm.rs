// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 28: CSP's own SCTM::solve (dwrite.dll 4305, body +0x68fd60), which the detour +0x690f70
//! runs in place of acs's for every wheel of a car with CSP's extension (from acs Tyre::addTyreForces).
//! Its callees, each proven on its own against the running game (csp_oracle kind `Z`), then the body
//! and the detour (Resume 29, kind `^`). `cfg` is
//! the extension's +0x210 object's +0x20 block; `axle` is Tyre+0x628 / 2 (C's division).

// the negated comparisons keep CSP's comiss branches: NaN goes the way they send it
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use super::heap::Mem;
use super::lut::lut_value;
use super::lut::{maxss, minss};
use super::tyre_contact::LoadCurve;
use super::tyre_d::curve;
use super::tyre_finish::mul;
use crate::tyre::{TyreModelInput, TyreModelOutput};
use rustyac_math::csp::{expf, powf, sinf};
use rustyac_math::pure::tanf;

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
#[derive(Clone, Copy)]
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
            // proven on tc_tester's SLIP_CURVE_Y_MAP, y0 >= 0 and < 0 (C5l Resume 30, kind Z)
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
            let q = minss(p, f32::from_bits(0x3e91_4d76));
            if q > -1.0 { q } else { -0.9 }
        };
        return (i.o1cc / (q + 1.0) - i.o1cc) + 1.0;
    }
    let map = |m: Option<Map>, otherwise: f32| match m {
        None => otherwise,
        Some(Map::Constant(v)) => v,
        Some(Map::Table { eval, .. }) => {
            // proven on tc_cosmic's CAMBER_PRESSURE_LOAD_*_LAT_MAP (C5l Resume 30, kind Z)
            eval(i.t348, i.x)
        }
    };
    let g1 = lut_value(&i.g1, i.x, false, false);
    let g2 = map(m2, lut_value(&i.g2, i.x, false, false));
    let g3 = map(m3, lut_value(&i.g3, i.x, false, false));
    let read = |x: f32| curve(i.spline, &i.references, &i.values, i.tagged, x);
    let (c1, c2) = (read(-1000.0), read(1000.0));
    let lo = minss(c2, c1);
    let mut u = (i.a5 * f32::from_bits(0x4265_2ee0) - g1) / g2;
    if i.spline {
        // CSP throws without references
        u = minss(maxss(u, i.references[0]), *i.references.last().unwrap());
    }
    let v = read(u);
    let s = maxss(minss((g3 - 1.0) / (1.0 - lo) * (v - lo) + 1.0, g3), 0.0);
    maxss(s * (v - 1.0) + 1.0, lo)
}

/// +0x68fd60's inputs, read at its entry. `cfg` is the block's float words from 0 to 0x550 (its per-axle
/// arrays sit at `off + 4·axle`); `v23`.. its curves at the axle (vectors 0x23, 0x29, 0x2b, 0x1f + 2·axle,
/// 0x20 + 2·axle, and the one at +0x568 + 24·axle). The SCTM's fields by their acs names; the Tyre's, the
/// +0x210 object's (`o`, values at the wheel) and the extension's by offset. `surface` is the Tyre+0x410
/// surface's +0x90 times the sim's [[+0x2814e40]+0x198]+0x128. `e` is cfg+0xe8 + 8·wheel: its +0xd0, +0x28
/// and whether +0x320 is set or byte +0xac. The callees' inputs come built from memory; the body sets the
/// arguments it works out. `slip` is +0x8cae80 (`tyre_slip::slip_vel`) at (slip ratio, speed, exponent).
pub struct SolveIn<'a> {
    pub wheel: i32,
    pub input: TyreModelInput,
    pub fz0: f32,
    pub max_slip: [f32; 2],
    pub falloff_speed: f32,
    pub speed_sensitivity: f32,
    pub camber_gain: f32,
    pub pressure_cf_gain: f32,
    pub brake_dx_mod: f32,
    pub combined_factor: f32,
    pub t2ec: f32,
    pub t45c: f32,
    pub t60c: f32,
    pub t610: f32,
    pub t4e4: f32,
    pub t39c: f32,
    pub t2f8: f32,
    pub ta0: f32,
    pub t348: f32,
    pub ta4: f32,
    pub surface: f32,
    /// ext+0xb0 == 0; ext+0x6ec; ext+0x300's byte +8
    pub debug: bool,
    pub e6ec: f32,
    pub zero: bool,
    pub flag_a: bool,
    pub count: i32,
    pub o2048: f32,
    pub o204c: f32,
    pub o730: f32,
    pub o734: f32,
    pub o738: f32,
    pub o2e0: f32,
    pub o2f0: f32,
    pub o5a0: f32,
    pub o73c: f32,
    pub o510: f32,
    pub o520: f32,
    pub o550: f32,
    pub o560: f32,
    pub cfg: &'a [f32],
    pub v23: &'a [[f32; 2]],
    pub v29: &'a [[f32; 2]],
    pub v2b: &'a [[f32; 2]],
    pub v1f: &'a [[f32; 2]],
    pub v20: &'a [[f32; 2]],
    pub v568: &'a [[f32; 2]],
    pub e: Option<(f32, f32, bool)>,
    /// the SCTM's DY / DX load curves (+0x8cdb60 / +0x8cdbe0)
    pub dy: &'a LoadCurve,
    pub dx: &'a LoadCurve,
    pub camber: CamberIn,
    pub camber_maps: [Option<Map<'a>>; 2],
    pub falloff: ([f32; 3], [f32; 3]),
    pub relax: RelaxIn,
    pub relax_dy: &'a LoadCurve,
    pub relax_dx: &'a LoadCurve,
    pub map: MapIn,
    pub map218: Option<Map<'a>>,
    pub map208: Option<Map<'a>>,
    pub slip: &'a dyn Fn(f32, f32, f32) -> [f32; 2],
}

/// What +0x68fd60 writes: the output, the SCTM's max slips (+0x1c / +0x20, set from the curves when
/// `debug`), and the +0x210 object's fields at the wheel (none when the output is zeroed early).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solved {
    pub out: TyreModelOutput,
    pub max_slip: [f32; 2],
    pub state: Option<State>,
}

/// +0x2d0, +0x3d0, +0x3e0 / +0x3e4 (8·wheel), +0x4a0, +0x630, then +0x510 .. +0x560 (step 0x10)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State {
    pub o2d0: f32,
    pub o3d0: f32,
    pub o3e0: f32,
    pub o3e4: f32,
    pub o4a0: f32,
    pub o630: f32,
    pub relax: [f32; 6],
}

/// +0x690f70, CSP's detour on acs `SCTM::solve`: the body runs when the thread's +0x4e0 object (a Tyre,
/// its +0x654 the car index) has a car extension (CSP's car list at +0x28213f0, or +0x2817d90's +0xe0 while
/// the byte +0x26bad10 is set) with its +0x318 and +0x210 objects; `ext` is those two, none without an
/// object or an extension. Otherwise acs's own `SCTM::solve` (`tyre::sctm`) runs.
pub fn detour(ext: Option<[bool; 2]>) -> bool {
    ext.is_some_and(|[a, b]| a && b)
}

/// +0x68fd60, CSP's SCTM::solve body.
pub fn solve(mut i: SolveIn) -> Solved {
    let a = (i.wheel / 2) as usize;
    let c = |off: usize| i.cfg[off / 4 + a];
    let sign = |b: bool| if b { 1.0f32 } else { -1.0 };
    let inp = i.input;
    let mut max_slip = i.max_slip;
    if i.debug {
        let mut t = lut_value(i.v29, i.t2ec, false, false);
        if let Some((d0, x28, _)) = i.e {
            t *= lut_value(i.v568, (1.0 - d0) * i.t45c + d0 * x28, false, false);
        }
        max_slip = [t * c(0), t * c(8)];
    }
    let s = sinf(inp.camber_rad);
    let alpha = s * i.camber_gain + inp.slip_angle_rad;
    // ucomiss: a NaN counts as equal
    let zero = |x: f32| x == 0.0 || x.is_nan();
    if 0.0 >= inp.load || (zero(alpha) && zero(inp.slip_ratio)) {
        return Solved { out: TyreModelOutput::default(), max_slip, state: None };
    }
    let side = if i.flag_a { sign(-0.0 >= i.o2f0) } else { sign(alpha >= 0.0) };
    let a5 = if sign(inp.camber_rad >= 0.0) == side { -inp.camber_rad.abs() } else { inp.camber_rad.abs() };
    let (mut sy, mut sx) = (tanf(alpha), inp.slip_ratio);
    let h = (i.t610 * i.t610 + i.t60c * i.t60c).sqrt();
    if i.flag_a && h > 1.0 {
        sy = (-1.0 / h) * i.o2f0;
        sx = i.o2e0 / h;
    }
    let sum = sy * sy + sx * sx;
    let mut comb = sum.sqrt();
    // the combined slip's exponent from the load and CSP's own factors
    let l = (i.t2ec - i.fz0) * c(0x1c8) * f32::from_bits(0x38d1_b717) + 1.0;
    let k = (if inp.slip_ratio >= 0.0 { 1.0 } else { c(0x1c0) }) * (if l >= 0.01 { minss(l, 4.0) } else { 0.01 });
    let n = i.combined_factor;
    let m = maxss((n * k - 2.0) / (n - 2.0), 0.0) * c(0x1b8);
    let e = if comb > 0.0 && n > 0.0 { maxss((n - (sy * sx).abs() / sum * m) + m * 0.5, 0.01) * k } else { 2.0 };
    if n > 0.0 && n != 2.0 {
        comb = powf(powf(sy.abs(), e) + powf(sx.abs(), e), 1.0 / e);
    }
    let b = inp.blister * 0.01;
    let inv_b = 1.0 / ((if b >= 0.0 { minss(b, 1.0) } else { 0.0 }) * 0.2 + 1.0);
    let mut kx = inp.u * d_blend(i.dx, inp.load, c(0x10)) * inv_b;
    if 0.0 > inp.slip_ratio {
        kx *= i.brake_dx_mod;
    }
    let p1 = lut_pair(i.v23, i.t2ec, c(0x4a0), c(0x498), i.t348, i.ta4);
    let p2 = lut_pair(i.v23, i.t2ec, 1.0, i.ta0, i.t348, i.ta4);
    (i.camber.x, i.camber.a5) = (inp.load, a5);
    let ky = camber_grip(&i.camber, i.camber_maps[0], i.camber_maps[1]) * p2[1] * (inp.u * d_blend(i.dy, inp.load, c(0x18)) * inv_b);
    let g = lut_value(i.v1f, inp.load, false, false);
    let q = (1.0 - lut_value(i.v20, inp.load, false, false)) / (g * g) * (a5 * a5) * f32::from_bits(0x454d_2ce5) + 1.0;
    let kx = kx * ((f32::from_bits(0x3ecc_cccc) / (q * q) + 0.6) * p1[1]);
    let hyp = (i.o2e0 * i.o2e0 + i.o2f0 * i.o2f0).sqrt();
    let o2d0 = if e > 0.0 { powf(powf(i.o2f0.abs(), e) + powf(i.o2e0.abs(), e), 1.0 / e) } else { hyp };
    let inv = 1.0 / (o2d0 * i.speed_sensitivity + 1.0);
    let ratio = if 0.0 >= i.o2048 {
        1.0
    } else {
        let (r1, r2) = i.falloff;
        let x = (i.t2ec - i.o5a0).abs() / i.e6ec * f32::from_bits(0x39c9_a634);
        falloff(r1, r2, x, i.o2048) / falloff(r1, r2, i.o204c.abs(), i.o2048)
    };
    let sp = (i.slip)(inp.slip_ratio, hyp, e);
    let dx0 = c(0x540) * c(0x538) * sp[0] * ratio;
    let dy0 = c(0x548) * c(0x538) * sp[1] * ratio;
    let relaxed = |v, w5, w6, second| relax(&RelaxIn { angle: comb, v, w5, w6, w8: i.e6ec, second, ..i.relax }, i.relax_dy, i.relax_dx);
    let (dxr, dyr) = (relaxed(dx0, i.o520, i.o560, false), relaxed(dy0, i.o510, i.o550, true));
    let relax = [dyr, dxr, dy0 * ky * inv, dx0 * kx * inv, dy0, dx0];
    let (dy, dx) = (inv * ky * dyr, inv * kx * dxr);
    // the load the force curve peaks at: grip, wear, grain, pressure
    let v119 = 1.0 - (1.0 - i.o734) * (1.0 - i.t4e4);
    let v192 = 1.0 - (1.0 - i.o730) * (1.0 - i.t39c);
    let v123 = (inp.load - i.fz0) / i.fz0 * (max_slip[1] - max_slip[0]) + max_slip[0];
    let v120 = inp.grain * 0.01 + 1.0;
    let v5 = i.pressure_cf_gain * inp.pressure_ratio + 1.0;
    let x5 = if i.count > 0 && i.e.is_some_and(|e| e.2) {
        let w = 1.0 - (1.0 - i.surface * i.o73c) * (1.0 - i.o738);
        234.375 / (maxss(1.0 / (w * v192 * v119), 0.01) * v123 * v120) * v5
    } else {
        234.375 / (((maxss(inp.u / (v192 * v119), 0.01) - 1.0) * i.o738 + 1.0) * v123 * v120) * v5
    };
    // x86's NaN rule: LLVM would make the ±1 product a negation
    let o3e4 = mul(map_or_shape(i.map218, &MapIn { shape: ShapeIn { x5, s: comb, ..i.map.shape }, ..i.map }), sign(sy >= 0.0));
    let v135 = lut_value(i.v2b, inp.load, false, false);
    let mag = match i.map208 {
        Some(Map::Constant(v)) => v.abs(),
        Some(Map::Table { y0, eval }) => {
            // cfg+0x208 = SLIP_CURVE_X_MAP: proven on tc_tester, y0 >= 0 and < 0 (C5l Resume 30, kind ^)
            eval(i.t2ec, if y0 >= 0.0 { comb } else { mul(sign(!(0.0 > i.t2f8)), comb) }).abs()
        }
        None => {
            let k8 = powf((powf(i.t2ec / i.fz0, c(0x4f0)) + 1.0) * 0.5, c(0x4f8)) * i.falloff_speed;
            shape(&ShapeIn { x5: v135 * x5, s: comb, k8, second: false, ..i.map.shape })
        }
    };
    let o3d0 = map_or_shape(i.map218, &MapIn { shape: ShapeIn { x5, s: tanf(inp.slip_angle_rad).abs(), ..i.map.shape }, ..i.map });
    let (ax, ay) = (sx.abs(), sy.abs());
    let o3e0 = mul(mag, sign(sx >= 0.0));
    let inv_c = 1.0 / comb;
    let fx = o3e0 * dx * (ax * inp.load * inv_c);
    let fy = o3e4 * dy * (ay * inp.load * inv_c);
    let nd_slip = x5 * f32::from_bits(0x3b8b_cf65) * comb;
    let o630 = (p1[0] * ax + p2[0] * ay) / (ax + ay);
    // the trail
    let v167 = (i.fz0 - inp.load) * c(0x520) + c(0x518);
    let q = 1.0 - powf(nd_slip.abs() * f32::from_bits(0x3ea3_d70b) * c(0x500), c(0x528)).abs();
    let q9 = {
        let q4 = q * q * (q * q);
        q4 * q4 * q
    };
    let q19 = q9 * q9 * q;
    let f = if q19 >= 0.0 { minss(q19, 1.0) } else { 0.0 };
    let speed = if inp.speed >= 0.0 { minss(inp.speed, 1.0) } else { 0.0 };
    let trail = ((3.0 - (f + f)) * f * ((1.0 - v167) * f) + v167) * inp.cp_length * ((c(0x510) * i.t2ec * f32::from_bits(0x38fb_a883) + 0.12) * (speed * c(0x508)));
    let o4a0 = s * f * (i.t2ec * dy * c(0x530));
    let mz = o4a0 - fy * trail;
    let out = if i.zero { TyreModelOutput { mz, trail, nd_slip, ..TyreModelOutput::default() } } else { TyreModelOutput { fy, fx, mz, trail, nd_slip, dy, dx } };
    Solved { out, max_slip, state: Some(State { o2d0, o3d0, o3e0, o3e4, o4a0, o630, relax }) }
}

/// What [`solve_at`] needs that is not in memory as the images hold it.
pub struct SolveEnv<'a> {
    /// the compound's lookup table at a slot
    pub lut: &'a dyn Fn(usize) -> Vec<[f32; 2]>,
    /// an acs Curve's references and values, and CSP's thread-local scale when it names that curve, by address
    pub curve: &'a dyn Fn(usize) -> (Vec<f32>, Vec<f32>, Option<f32>),
    /// the 2D maps at cfg +0x278, +0x268, +0x218, +0x208 of the axle
    pub maps: [Option<Map<'a>>; 4],
    /// the surface's grip (+0x90) times the track's
    pub surface: f32,
    pub slip: &'a dyn Fn(f32, f32, f32) -> [f32; 2],
}

/// +0x68fd60 on memory: the SCTM at `model`, record `e`, the Tyre `t`. `seen` gets the inputs.
pub fn solve_at(m: &impl Mem, env: &SolveEnv, [model, e, t]: [usize; 3], input: TyreModelInput, seen: &mut dyn FnMut(&SolveIn)) -> Solved {
    let o = m.ptr(e + 0x210);
    let c = m.ptr(o + 0x20);
    let w = m.i32(t + 0x628) as usize;
    let a = w / 2;
    let tf = |at: usize| m.f32(t + at);
    let mf = |at: usize| m.f32(model + at);
    let ow = |at: usize| m.f32(o + at + 4 * w);
    let cw = |at: usize| m.f32(c + at + 4 * a);
    let words: Vec<f32> = (0..0x550 / 4).map(|k| m.f32(c + 4 * k)).collect();
    let v = |n: usize| (env.lut)(24 * n);
    let (v23, v29, v2b, v1f, v20, v568) = (v(0x23 + a), v(0x29 + a), v(0x2b + a), v(0x1f + 2 * a), v(0x20 + 2 * a), (env.lut)(0x568 + 24 * a));
    let thermal = match m.ptr(c + 0xe8 + 8 * w) {
        0 => None,
        at => Some((m.f32(at + 0xd0), m.f32(at + 0x28), m.ptr(at + 0x320) != 0 || m.u8(at + 0xac) != 0)),
    };
    // a load curve: DY at +0x40 (scale +8, exponent +0xc), DX at +0xc0 (+0x10, +0x14)
    let load = |h: usize, dx: bool| {
        let (at, p) = if dx { (0xc0, 0x10) } else { (0x40, 8) };
        let (references, values, _) = (env.curve)(h + at);
        LoadCurve { scale: m.f32(h + p), exponent: m.f32(h + p + 4), reference: m.f32(h + 0x18), references, values }
    };
    let (dy, dx, rdy, rdx) = (load(model, false), load(model, true), load(t + 0x660, false), load(t + 0x660, true));
    let (references, values, tagged) = (env.curve)(model + 0x148);
    let camber = CamberIn {
        x: 0.0,
        a5: 0.0,
        t348: tf(0x348),
        g1: (env.lut)(0x2b8 + 24 * a),
        g2: (env.lut)(0x288 + 24 * a),
        g3: (env.lut)(0x238 + 24 * a),
        spline: m.u8(model + 0x1c8) != 0,
        references,
        values,
        tagged,
        o34: mf(0x34),
        o38: mf(0x38),
        o1cc: mf(0x1cc),
    };
    let relax = RelaxIn {
        on: m.u8(o + 0x22b) != 0 && m.u8(o + 0x22c) == 0,
        angle: 0.0,
        v: 0.0,
        w5: 0.0,
        w6: 0.0,
        w8: 0.0,
        second: false,
        t78: tf(0x78),
        t2ec: tf(0x2ec),
        t678: tf(0x678),
        t254: tf(0x254),
        t614: tf(0x614),
        b: [0x108, 0x120, 0x128].map(cw),
        blend_dy: cw(0x18),
        blend_dx: cw(0x10),
    };
    let shape = ShapeIn { x5: 0.0, s: 0.0, k8: 0.0, second: false, in24: mf(0x24), c: [0x1d0, 0x1d8, 0x1e0, 0x1e8, 0x1f0, 0x1f8, 0x200].map(cw) };
    let o2048 = m.f32(o + 0x2048);
    // +0x8cd610's two records at the object's row, read by the falloff alone
    let record = |at: usize| {
        let b = m.ptr(o + at) + 12 * (m.i32(o + 0x23c) as usize * 3 + a);
        [0, 4, 8].map(|k| m.f32(b + k))
    };
    let zero = m.ptr(e + 0x300);
    let i = SolveIn {
        wheel: w as i32,
        input,
        fz0: mf(0x18),
        max_slip: [mf(0x1c), mf(0x20)],
        falloff_speed: mf(0x28),
        speed_sensitivity: mf(0x2c),
        camber_gain: mf(0x30),
        pressure_cf_gain: mf(0x140),
        brake_dx_mod: mf(0x144),
        combined_factor: mf(0x1d0),
        t2ec: tf(0x2ec),
        t45c: tf(0x45c),
        t60c: tf(0x60c),
        t610: tf(0x610),
        t4e4: tf(0x4e4),
        t39c: tf(0x39c),
        t2f8: tf(0x2f8),
        ta0: tf(0xa0),
        t348: tf(0x348),
        ta4: tf(0xa4),
        surface: env.surface,
        debug: m.i32(e + 0xb0) == 0,
        e6ec: m.f32(e + 0x6ec),
        zero: zero != 0 && m.u8(zero + 8) != 0,
        flag_a: m.u8(o + 0x22a) != 0,
        count: m.i32(o + 0x238),
        o2048,
        o204c: m.f32(o + 0x204c),
        o730: m.f32(o + 0x730),
        o734: m.f32(o + 0x734),
        o738: m.f32(o + 0x738),
        o2e0: ow(0x2e0),
        o2f0: ow(0x2f0),
        o5a0: ow(0x5a0),
        o73c: ow(0x73c),
        o510: ow(0x510),
        o520: ow(0x520),
        o550: ow(0x550),
        o560: ow(0x560),
        cfg: &words,
        v23: &v23,
        v29: &v29,
        v2b: &v2b,
        v1f: &v1f,
        v20: &v20,
        v568: &v568,
        e: thermal,
        dy: &dy,
        dx: &dx,
        camber,
        camber_maps: [env.maps[0], env.maps[1]],
        falloff: if 0.0 >= o2048 { ([0.0; 3], [0.0; 3]) } else { (record(0x2050), record(0x2068)) },
        relax,
        relax_dy: &rdy,
        relax_dx: &rdx,
        map: MapIn { wheel: w as i32, x: tf(0x2ec), t2f4: tf(0x2f4), in18: mf(0x18), in28: mf(0x28), c4f0: cw(0x4f0), c4f8: cw(0x4f8), c1b0: cw(0x1b0), shape },
        map218: env.maps[2],
        map208: env.maps[3],
        slip: env.slip,
    };
    seen(&i);
    solve(i)
}

/// What the body writes besides its answer: (address, value) in the SCTM at `model` and the object `o`
pub fn solve_writes(model: usize, o: usize, w: usize, s: &Solved) -> Vec<(usize, f32)> {
    let mut v = vec![(model + 0x1c, s.max_slip[0]), (model + 0x20, s.max_slip[1])];
    if let Some(s) = &s.state {
        v.extend([(0x2d0, s.o2d0), (0x3d0, s.o3d0), (0x4a0, s.o4a0), (0x630, s.o630)].map(|(at, x)| (o + at + 4 * w, x)));
        v.extend((0..6).map(|k| (o + 0x510 + 0x10 * k + 4 * w, s.relax[k])));
        v.extend([(o + 0x3e0 + 8 * w, s.o3e0), (o + 0x3e4 + 8 * w, s.o3e4)]);
    }
    v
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

    #[test]
    fn solve_airborne() {
        let c = LoadCurve { scale: 1.0, exponent: 1.0, reference: 3000.0, references: Vec::new(), values: Vec::new() };
        let shape = ShapeIn { x5: 0.0, s: 0.0, k8: 0.0, second: false, in24: 0.6, c: [1.0; 7] };
        let cfg = [0.5f32; 0x550 / 4];
        let i = SolveIn {
            wheel: 3, input: TyreModelInput { load: 0.0, slip_angle_rad: 0.1, ..Default::default() }, fz0: 3000.0, max_slip: [0.1, 0.2],
            falloff_speed: 1.0, speed_sensitivity: 0.0, camber_gain: 0.0, pressure_cf_gain: 0.0, brake_dx_mod: 1.0, combined_factor: 2.0,
            t2ec: 1000.0, t45c: 0.0, t60c: 0.0, t610: 0.0, t4e4: 0.0, t39c: 0.0, t2f8: 0.0, ta0: 0.0, t348: 0.0, ta4: 0.0, surface: 0.0,
            debug: true, e6ec: 1.0, zero: false, flag_a: false, count: 0, o2048: 0.0, o204c: 0.0, o730: 0.0, o734: 0.0, o738: 0.0,
            o2e0: 0.0, o2f0: 0.0, o5a0: 0.0, o73c: 0.0, o510: 0.0, o520: 0.0, o550: 0.0, o560: 0.0, cfg: &cfg,
            v23: &[], v29: &[[0.0, 2.0]], v2b: &[], v1f: &[], v20: &[], v568: &[], e: None, dy: &c, dx: &c,
            camber: CamberIn { x: 0.0, a5: 0.0, t348: 0.0, g1: Vec::new(), g2: Vec::new(), g3: Vec::new(), spline: false, references: Vec::new(), values: Vec::new(), tagged: None, o34: 0.0, o38: 0.0, o1cc: 0.0 },
            camber_maps: [None, None], falloff: ([1.0; 3], [1.0; 3]),
            relax: RelaxIn { on: false, angle: 0.0, v: 0.0, w5: 0.0, w6: 0.0, w8: 1.0, second: false, t78: 1.0, t2ec: 1.0, t678: 1.0, t254: 1.0, t614: 1.0, b: [1.0; 3], blend_dy: 0.0, blend_dx: 0.0 },
            relax_dy: &c, relax_dx: &c,
            map: MapIn { wheel: 3, x: 1000.0, t2f4: 0.0, in18: 3000.0, in28: 1.0, c4f0: 1.0, c4f8: 1.0, c1b0: 1.0, shape }, map218: None, map208: None,
            slip: &|_, _, _| [1.0, 1.0],
        };
        // no load: zero output and no state, the debug curve (one point, 2) still sets the max slips: 2 * 0.5
        assert_eq!(solve(i), Solved { out: TyreModelOutput::default(), max_slip: [1.0, 1.0], state: None });
    }
}
