// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l: CSP's THERMAL_MODEL object of one wheel of one compound, as dwrite.dll 4305's factory
//! +0x8e6fb0 (with +0x8e4eb0, its constructor, and +0x8ea8c0, the [THERMAL_*] reader) makes it for
//! the compound entry's +0xe8 slots when [THERMAL_MODEL] VERSION is above 0 (docs/csp/core.md,
//! "C5l"). Offsets in comments are the 864-byte object's. DEBUG's graphs (+0x8e5200) only draw:
//! the flag +0x1b0 is all the physics sees (docs/platform_differences.md, CSP).

use super::inipp::Sections;
use super::lut2d::{config_map, get2d, key2d, Table};
use super::lut::{add, lut_value, maxss};
use crate::math::{expf, log10f, logf, powf};
use super::tyre_compound::lut;
use super::tyre_ext::{flag, float, int, values};

/// One wheel's object: its bytes with every pointer and `std::vector` slot left zero, the vectors'
/// elements by slot offset, and the PERFORMANCE_MAP table +0x320 points to (through a 16-byte holder).
#[derive(Debug, Clone, PartialEq)]
pub struct Thermal {
    pub bytes: Vec<u8>,
    pub vectors: Vec<(usize, Vec<u8>)>,
    /// +0xe8: the custom array (pointer, u32 count +0xf0, u32 capacity +0xf4) of +0x1bc floats
    pub layers: Vec<f32>,
    /// the PERFORMANCE_MAP holder (None: a null slot) and its table (None: no values), the
    /// table's +0x50 OPTIMAL_TEMP_OFFSET (left 0 with USE_MASTER_CURVE)
    pub map: Option<Option<Table>>,
}

fn put(b: &mut [u8], at: usize, v: f32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn points(v: &[[f32; 2]]) -> Vec<u8> {
    v.iter().flatten().flat_map(|f| f.to_le_bytes()).collect()
}

/// sub_1815FE960 over a key's values (sub_180307B50 and the factory's inlined copies), else `default`.
fn vec2(s: &Sections, sec: &str, key: &str, default: [f32; 2]) -> [f32; 2] {
    values(s, sec, key).map_or(default, |v| key2d(&v.join(&b","[..])))
}

/// +0x8e6fb0 for `wheel` (0..4) of the compound at `index` in the entry vector.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub fn load(t: &Sections, index: usize, wheel: usize, version: i32, file: &dyn Fn(&str) -> Option<Vec<u8>>) -> Thermal {
    let mut b = vec![0u8; 864];
    // +0x8e4eb0's constants
    b[32] = 15;
    b[376..384].copy_from_slice(&0xc4ce_b9fe_1a85_ec53u64.to_le_bytes());
    for (at, v) in [(424, 32u32), (428, 59), (436, 21), (444, 3), (448, 12)] {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    for (at, v) in [(212, 0x3f80_0000u32), (440, 0x3fa6_6666), (452, 0x3c23_d70a), (456, 0x3ba3_d70a), (460, 0x3eb3_3333), (464, 0x3eb3_3333), (468, 0x3eb3_3333), (472, 0x49cf_8500), (476, 0x447b_4000), (480, 0x438f_8000), (492, 0x40a0_0000), (496, 0x4461_0000)] {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    b[248..252].copy_from_slice(&version.to_le_bytes());
    let n = int(t, "THERMAL_MODEL", "EXTRA_LAYERS", 20).wrapping_add(1);
    b[436..440].copy_from_slice(&n.to_le_bytes());
    put(&mut b, 440, float(t, "THERMAL_MODEL", "LAYER_NONLINEARITY", 0.3) + 1.0);
    put(&mut b, 168, float(t, "THERMAL_MODEL", "FLASH_TEMP_WEIGHT", 0.0));
    let layers = n.max(1) as usize - 1;
    let mut vectors = vec![(504, vec![0u8; 24 * layers]), (632, vec![0u8; 4 * layers]), (656, vec![0u8; 4 * layers]), (680, vec![0u8; 4 * n.max(0) as usize])];
    // +8: the wheel's name, a std::string (FR, RL, RR from xor-hidden bytes; equal in process)
    b[8..10].copy_from_slice([b"FL", b"FR", b"RL", b"RR"][wheel.min(3)]);
    b[24] = 2;
    b[432] = flag(t, "THERMAL_MODEL", "DEBUG") as u8;
    let side = if wheel >= 2 { "REAR" } else { "FRONT" };
    let n_ = if index == 0 { String::new() } else { format!("_{index}") };
    let (sec, sec2) = (format!("THERMAL_{side}{n_}"), format!("THERMAL2_{side}{n_}"));
    b[204] = (int(t, "_EXTENSION", "USE_TREAD_COVER", 0) != 0) as u8;
    put(&mut b, 208, float(t, "_EXTENSION", "CONSTRUCTION_TEMP_RATIO", 1.0));
    reader(&mut b, t, if version <= 3 { &sec2 } else { &sec }, wheel, version >= 4);

    let s = sec.as_str();
    for (at, key) in [(120, "FRICTION_K"), (132, "FRICTION_K_LONG"), (124, "SURFACE_TRANSFER")] {
        put(&mut b, at, float(t, s, key, 0.0));
    }
    let master = flag(t, s, "USE_MASTER_CURVE");
    b[172] = master as u8;
    b[205] = values(t, s, "USE_PRACTICAL_TEMP").is_none_or(|v| super::inipp::truthy(v.first())) as u8;
    put(&mut b, 276, float(t, s, "MASTER_CURVE_GAIN", 1.0));
    put(&mut b, 280, float(t, s, "MASTER_CURVE_P", f32::from_bits(0xbf5c_28f6)));
    for (at, key, d) in [(284, "MASTER_CURVE_K_A", 0x3fc0_0000_4083_3333u64), (292, "MASTER_CURVE_K_B", 0x4100_0000_4120_0000), (300, "MASTER_CURVE_EXP", 0x4000_0000_3fd9_999a), (308, "MASTER_CURVE_M_A", 0x3f3a_e148_3e01_0625), (316, "MASTER_CURVE_M_B", 0x3f00_0000_3f80_0000)] {
        let v = vec2(t, s, key, [f32::from_bits(d as u32), f32::from_bits((d >> 32) as u32)]);
        put(&mut b, at, v[0]);
        put(&mut b, at + 4, v[1]);
    }
    let mut fit = Vec::new();
    let mut quad = None;
    if master {
        let (freq, weight) = quadrature();
        fit = master_fit(&b, &freq, &weight);
        vectors.extend([(728, points_1d(&freq)), (752, points_1d(&weight))]);
        quad = Some((freq, weight));
    }
    put(&mut b, 272, float(t, s, "GLASS_TRANSITION", -30.0));
    let holder = config_map(t, s, "PERFORMANCE_MAP", file);
    let offset = float(t, s, "OPTIMAL_TEMP_OFFSET", 0.0);
    put(&mut b, 856, offset);
    let (mut curve, mut optimal) = (Vec::new(), Vec::new());
    let mut map = None;
    if let Some((freq, weight)) = quad {
        // the factory's optimum table, then a jump past every PERFORMANCE_MAP / _CURVE use
        let mut p = 0.1f32;
        loop {
            let (mut best, mut best_t, mut temp) = (0.0f32, 0.0f32, -100.0f32);
            loop {
                let perf = master_perf(&b, &fit, &freq, &weight, temp, p);
                if perf >= best {
                    best_t = temp;
                    best = perf;
                }
                temp += 1.0;
                if !(temp <= 500.0) {
                    break;
                }
            }
            add(&mut optimal, p, best_t);
            p += f32::from_bits(0x3e4c_cccd);
            if p > 30.0 {
                break;
            }
        }
        map = holder.map(|h| h.map(|(table, _)| table));
    } else if let Some(None) = holder {
        // no table: the holder's min / max are 0 and every value its +8, 0
        for _ in 0..50 {
            add(&mut optimal, 0.0, 0.0);
        }
        map = Some(None);
    } else if let Some(Some((mut table, g))) = holder {
        // the factory sets the table's offset first, so every value is read at x - OPTIMAL_TEMP_OFFSET
        let eval = |x: f32, y: f32| get2d(&g, [offset, 0.0], [x, y]);
        let (dy, dx) = ((g.max[1] - g.min[1]) * 0.02, (g.max[0] - g.min[0]) * 0.005);
        for r in 0..50 {
            let y = r as f32 * dy + g.min[1];
            let x = |i: i32| i as f32 * dx + g.min[0];
            let m = (0..200).fold(0.0, |m, i| maxss(eval(x(i), y), m));
            let (mut first, mut last) = (-500.0f32, -500.0f32);
            for i in 0..200 {
                if !((eval(x(i), y) - m).abs() >= f32::EPSILON) {
                    if !(first >= -499.0) {
                        first = x(i);
                    }
                    last = x(i);
                }
            }
            add(&mut optimal, y, (last + first) * 0.5);
        }
        put(&mut table.head, 0x50, offset);
        map = Some(Some(table));
    } else if let Some(l) = lut(t, s, "PERFORMANCE_CURVE", file) {
        let m = l.iter().fold(0.0f32, |m, p| p[1].max(m));
        let (mut first, mut last) = (-500.0f32, -500.0f32);
        for p in &l {
            if (p[1] - m).abs() < f32::EPSILON {
                if first < -499.0 {
                    first = p[0];
                }
                last = p[0];
            }
        }
        add(&mut optimal, 0.0, (last + first) * 0.5);
        curve = l;
    } else {
        // sub_1814A2610
        curve = vec![[0.0, 1.0]];
    }
    vectors.extend([(328, points(&fit)), (808, points(&curve)), (832, points(&optimal))]);
    b[240..248].copy_from_slice(&[3, 0, 0, 0, 3, 0, 0, 0]);
    Thermal { bytes: b, vectors, layers: vec![1.0 / 3.0; 3], map }
}

fn points_1d(v: &[f32; 8]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

fn f(b: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

/// sub_1808EE150 (a 0.8, b 2e-5, c 0.0005): the +0x2d8 frequencies and +0x2f0 weights, 8-point
/// Gauss-Legendre over log frequency between 2π/c and 2π/b.
fn quadrature() -> ([f32; 8], [f32; 8]) {
    let tau = f32::from_bits(0x40c9_0fdb);
    let (a, lo, hi) = (f32::from_bits(0x3f4c_cccd), tau / f32::from_bits(0x3a03_126f), tau / f32::from_bits(0x37a7_c5ac));
    let center = logf(hi * lo) * 0.5;
    let h = logf(hi / lo);
    let e = 2.0 - (a + a);
    let node = [0x3ef5_d58e, 0x3ecb_f256, 0x3e86_894b, 0x3dbb_d64a].map(f32::from_bits);
    let wt = [0x3d4f_50e8, 0x3de3_b7db, 0x3e20_9e28, 0x3e39_b1b0].map(f32::from_bits);
    let (mut freq, mut weight) = ([0.0; 8], [0.0; 8]);
    for k in 0..8 {
        let i = if k < 4 { k } else { 7 - k };
        let arg = if k < 4 { center - h * node[i] } else { h * node[i] + center };
        weight[k] = expf(arg * e) * (h * wt[i]);
        freq[k] = expf(arg);
    }
    let w = weight;
    let sum = ((w[0] + w[1]) + (w[2] + w[3])) + ((w[4] + w[5]) + (w[6] + w[7]));
    // comiss/jbe: NaN takes the even weights too
    if sum.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        weight = [0.125; 8];
    } else {
        let r = 1.0 / sum;
        weight = weight.map(|w| w * r);
    }
    (freq, weight)
}

/// cvttss2si: i32::MIN for NaN and out of range.
fn cvtt(x: f32) -> i32 {
    if x.is_nan() || !(-2147483648.0..2147483648.0).contains(&x) { i32::MIN } else { x as i32 }
}

/// +0x8e5e10: the master curve (+0x148), 256 points over log frequency, fitted by least squares
/// with a second-difference penalty to 1024 samples of the two-sided K/EXP/M shape; empty when the
/// Cholesky solve fails.
fn master_fit(b: &[u8], freq: &[f32; 8], weight: &[f32; 8]) -> Vec<[f32; 2]> {
    let l = freq.map(|q| log10f(maxss(q * f32::from_bits(0x3e22_f983), f32::from_bits(0x1e3c_e508))));
    let lo = l[0] - 15.0;
    let step = ((l[7] + 15.0) - lo) * f32::from_bits(0x3b80_8081);
    let inv = 1.0 / step;
    let (mut a, mut rhs) = (vec![0.0f64; 65536], vec![0.0f64; 256]);
    for i in 0..1024 {
        let x = i as f32 * f32::from_bits(0x3cf0_3c0f) - 15.0;
        let p = f(b, 280);
        let d = (p - x).abs();
        let hi = x > p;
        let side = |lo: usize, hi_: usize| f(b, if hi { hi_ } else { lo });
        let m1 = side(308, 312);
        let f1 = (1.0 - m1) / expf(powf(d / side(284, 288), side(300, 304))) + m1;
        let q = d / side(292, 296);
        let m2 = side(316, 320);
        let f2 = (1.0 - m2) / expf(q * q) + m2;
        let gain = if b[205] != 0 { 1.0 } else { f(b, 276) };
        let w = ((f2 * f1) * gain) as f64;
        let (mut idx, mut val) = (Vec::with_capacity(16), Vec::with_capacity(16));
        for k in 0..8 {
            let t = ((x + l[k]) - lo) * inv;
            let c = cvtt(t);
            let fl = if c == i32::MIN || c as f32 == t { t } else { (c - t.is_sign_negative() as i32) as f32 };
            let j = cvtt(fl);
            let fr = t - j as f32;
            let wk = weight[k];
            if j < 0 {
                idx.push(0);
                val.push(wk as f64);
            } else if j < 255 {
                idx.extend([j as usize, j as usize + 1]);
                val.extend([((1.0 - fr) * wk) as f64, (wk * fr) as f64]);
            } else {
                idx.push(255);
                val.push(wk as f64);
            }
        }
        let mut jj = 0;
        while jj + 1 < idx.len() {
            let mut m = jj + 1;
            while m < idx.len() {
                if idx[jj] == idx[m] {
                    val[jj] += val[m];
                    idx.swap_remove(m);
                    val.swap_remove(m);
                } else {
                    m += 1;
                }
            }
            jj += 1;
        }
        for (&ia, &va) in idx.iter().zip(&val) {
            rhs[ia] += va * w;
            for (&ib, &vb) in idx.iter().zip(&val) {
                a[ia * 256 + ib] += va * vb;
            }
        }
    }
    let tr = (0..256).fold(0.0f64, |s, i| s + a[i * 257]);
    let lam = { let v = tr * 0.00390625; if v > 1e-12 { v } else { 1e-12 } };
    let (c1, c2, c4) = (lam * 1e-4f32 as f64, lam * 2e-4f32 as f64, lam * 4e-4f32 as f64);
    for i in 1..255 {
        for (r, row) in [(i - 1, [c1, -c2, c1]), (i, [-c2, c4, -c2]), (i + 1, [c1, -c2, c1])] {
            for (dc, c) in row.into_iter().enumerate() {
                let at = r * 256 + i - 1 + dc;
                a[at] = if c < 0.0 { a[at] - -c } else { c + a[at] };
            }
        }
    }
    let mut out = Vec::new();
    if cholesky(&mut a, &mut rhs, 256) {
        for (k, s) in rhs.iter().enumerate() {
            add(&mut out, k as f32 * step + lo, *s as f32);
        }
    }
    out
}

/// sub_1808E5720: `a x = rhs` for a symmetric positive definite n×n `a` (Cholesky in place, its
/// dot products in four lanes as the compiled loop), x into `rhs`; false on a pivot <= 1e-18.
fn cholesky(a: &mut [f64], rhs: &mut [f64], n: usize) -> bool {
    // s - Σ x[k]·y[k] for k < len: four lanes over len & !3, the rest one by one
    let dot = |s: f64, x: &dyn Fn(usize) -> f64, y: &dyn Fn(usize) -> f64, len: usize| {
        let four = len & !3;
        let mut s = s;
        if len >= 4 {
            let mut l = [0.0f64; 4];
            for k in (0..four).step_by(4) {
                for (j, lane) in l.iter_mut().enumerate() {
                    *lane -= x(k + j) * y(k + j);
                }
            }
            s = (s + (l[2] + l[0])) + (l[3] + l[1]);
        }
        for k in four..len {
            s -= y(k) * x(k);
        }
        s
    };
    for r in 0..n {
        for c in 0..=r {
            let s = dot(a[r * n + c], &|k| a[r * n + k], &|k| a[c * n + k], c);
            if r == c {
                if s <= 1e-18 {
                    return false;
                }
                a[r * (n + 1)] = s.sqrt();
            } else {
                a[r * n + c] = s / a[c * (n + 1)];
            }
        }
        a[r * n + r + 1..r * n + n].fill(0.0);
    }
    for i in 0..n {
        let s = dot(rhs[i], &|k| a[i * n + k], &|k| rhs[k], i);
        rhs[i] = s / a[i * (n + 1)];
    }
    for i in (0..n).rev() {
        let mut s = rhs[i];
        for k in i + 1..n {
            s -= rhs[k] * a[k * n + i];
        }
        rhs[i] = s / a[i * (n + 1)];
    }
    true
}

/// sub_1808E6CD0's USE_MASTER_CURVE branch: the grip at temperature `temp` and rate `p` (the
/// factory sweeps 0.1..30), the master curve read at each quadrature frequency shifted by the
/// WLF-style temperature term.
fn master_perf(b: &[u8], curve: &[[f32; 2]], freq: &[f32; 8], weight: &[f32; 8], temp: f32, p: f32) -> f32 {
    let p = maxss(p, 0.1);
    let g = (f(b, 856) + f(b, 272)) + 50.0;
    let u = maxss(g - f32::from_bits(0x42cb_3333), temp) - g;
    let shift = (u * f32::from_bits(0xc10d_c28f)) / maxss(u + f32::from_bits(0x42cb_3333), f32::EPSILON);
    let mut perf = 0.0;
    for k in 0..8 {
        let x = maxss((p * freq[k]) * f32::from_bits(0x3e22_f983), f32::from_bits(0x1e3c_e508));
        perf += lut_value(curve, log10f(x) + shift, false, false) * weight[k];
    }
    perf
}

/// +0x8ea8c0: [THERMAL_*] (THERMAL2_* up to version 3) into the object; `new`: version 4 or later.
fn reader(b: &mut [u8], t: &Sections, s: &str, wheel: usize, new: bool) {
    let d = |old: f32, now: f32| if new { now } else { old };
    let keys: &[(usize, &str, f32)] = &[
        (72, "CARCASS_ROLLING_K", d(0.0, 0.5)),
        (76, "SURFACE_TO_CARCASS", 0.0),
        (80, "CARCASS_TO_SURFACE", 0.0),
        (84, "CARCASS_TO_CORE", 0.0),
        (88, "CORE_TO_CARCASS", 0.0),
        (92, "BRAKE_TO_CORE", 0.0),
        (96, "CORE_TO_AMBIENT", 0.0),
        (100, "SURFACE_TO_AMBIENT", d(0.0, 8.0)),
        (104, "SURFACE_TO_AMBIENT_EXP", d(2.0, 0.9)),
        (108, "SURFACE_TO_AMBIENT_RATIO", d(0.4, 0.2)),
    ];
    for &(at, key, def) in keys {
        put(b, at, float(t, s, key, def));
    }
    let ambient = f32::from_le_bytes(b[100..104].try_into().unwrap());
    put(b, 176, float(t, s, "SURFACE_TO_AMBIENT_SIDEWALL", d(0.0, 4.0)) / ambient);
    let keys: &[(usize, &str, f32)] = &[
        (112, "FLEX_SPEED_COEFF", 0.0),
        (116, "FRICTION_TEMP_K", d(0.0, 1.0)),
        (192, "FRICTION_TEMP_M", d(1.0, 0.4)),
        (128, "RADIATION_CONSTANT", d(0.0, 0.95)),
        (196, "CARCASS_ROLLING_K_A", d(1.0, 0.0)),
        (200, "CARCASS_ROLLING_K_EXP", d(1.0, 0.5)),
    ];
    for &(at, key, def) in keys {
        put(b, at, float(t, s, key, def));
    }
    put(b, 472, float(t, s, "VOLUMETRIC_HEAT_CAPACITY", 1700.0) * 1000.0);
    let c = float(t, s, "CONDUCTIVITY", 0.25);
    for at in [460, 464, 468] {
        put(b, at, c);
    }
    let keys: &[(usize, &str, f32)] = &[
        (188, "FLEX_HEAT_NEUTRAL_AXIS", 0.7),
        (184, "FLEX_HEAT_DROPOFF", 5.0),
        (180, "FLEX_HEAT_SIDEWALL_RATIO", 0.6),
        (68, "RIM_EMISSIVITY", 0.9),
        (492, "RIM_HOOP_MASS", 5.0),
        (496, "RIM_SPECIFIC_HEAT_CAPACITY", 900.0),
        (136, "RIM_TO_CORE", 0.0),
        (140, "RIM_TO_CARCASS", 0.0),
        (144, "CORE_TO_RIM", 0.0),
        (148, "CARCASS_TO_RIM", 0.0),
        (152, "RIM_TO_AMBIENT", 0.0),
        (156, "BRAKE_TO_RIM", 0.0),
    ];
    for &(at, key, def) in keys {
        put(b, at, float(t, s, key, def));
    }
    put(b, 160, vec2(t, s, "ENGINE_BAY_MIX", [0.0; 2])[wheel % 2]);
    let bulk = float(t, s, "BULK_THICKNESS", f32::from_bits(0x3c44_9ba6));
    put(b, 452, bulk);
    put(b, 456, float(t, s, "SIDEWALL_THICKNESS", bulk * 0.5));
    put(b, 164, float(t, s, "EFFUSIVITY", 0.65));
    put(b, 484, float(t, s, "INTERNAL_CONVECTION_K", 0.1));
    put(b, 488, float(t, s, "WEAR_K", 0.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_curves_and_defaults() {
        let t = super::super::inipp::parse(b"[THERMAL_MODEL]\nEXTRA_LAYERS=2\n[THERMAL_FRONT_1]\nPERFORMANCE_CURVE=(0=0.5|80=1|90=1|100=0.8)\n[THERMAL2_REAR]\nFRICTION_TEMP_M=3\n");
        let f = |t: &Thermal, at: usize| f32::from_le_bytes(t.bytes[at..at + 4].try_into().unwrap());
        let v = |t: &Thermal, slot: usize| t.vectors.iter().find(|v| v.0 == slot).unwrap().1.clone();
        let pts = |p: &[[f32; 2]]| points(p);
        // the second entry's front: the curve's flat top at 80..90 gives the optimum 85
        let a = load(&t, 1, 0, 4, &|_| None);
        assert_eq!((v(&a, 832), v(&a, 680).len(), f(&a, 192), f(&a, 108)), (pts(&[[0.0, 85.0]]), 12, 0.4, 0.2));
        // no curve: one point (0, 1); version 3 reads THERMAL2_*, old defaults
        let b = load(&t, 0, 3, 3, &|_| None);
        assert_eq!((v(&b, 808), v(&b, 832), f(&b, 192), f(&b, 108), &b.bytes[8..10]), (pts(&[[0.0, 1.0]]), vec![], 3.0, 0.4, &b"RR"[..]));
        // a map without values: 50 optimum rows at 0; the master curve: 256 fitted points, 150 rows
        let t = super::super::inipp::parse(b"[THERMAL_FRONT]\nPERFORMANCE_MAP=()\n[THERMAL_REAR]\nUSE_MASTER_CURVE=1\n");
        let c = load(&t, 0, 0, 5, &|_| None);
        assert_eq!((v(&c, 832), c.map), (pts(&[[0.0, 0.0]; 50]), Some(None)));
        let d = load(&t, 0, 2, 5, &|_| None);
        assert_eq!((v(&d, 328).len(), v(&d, 832).len(), v(&d, 752).len()), (256 * 8, 150 * 8, 32));
    }

    #[test]
    fn cholesky_solves() {
        let (n, x) = (6, [1.0, -2.0, 3.0, 0.5, 4.0, -1.0]);
        let a: Vec<f64> = (0..n * n).map(|i| if i / n == i % n { 10.0 } else { 1.0 / (1 + i / n + i % n) as f64 }).collect();
        let mut b: Vec<f64> = (0..n).map(|r| (0..n).map(|c| a[r * n + c] * x[c]).sum()).collect();
        assert!(cholesky(&mut a.clone(), &mut b, n));
        assert!(b.iter().zip(x).all(|(g, w)| (g - w).abs() < 1e-12));
    }
}
