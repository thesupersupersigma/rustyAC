// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l: CSP's per-compound tyre entries, as dwrite.dll 4305's +0x8c0e40 reads them from the
//! (generated) tyres.ini into the extended physics object (csp::tyre_ext): one 0x5f8-byte entry per
//! compound in the vector at +0x8, the count at +0x240, and two 36-byte FREQUENCY records per
//! compound in the vectors at +0x2050 and +0x2068 (docs/csp/core.md, "C5l"). Every value is a
//! FRONT/REAR pair stored as {front, rear}; offsets in comments are the entry's.
//!

use super::inipp::Sections;
use super::lut2d::{config_map, Table};
use super::lut::{lut_value, parse_file, parse_lut};
use super::tyre_ext::{float, text, values};

/// CSP's degrees -> radians (one bit over the f32 nearest pi/180).
const DEG: f32 = f32::from_bits(0x3c8e_fa36);

/// One compound's entry: its bytes with every `std::vector` and pointer slot left zero, and the
/// vectors' elements by slot offset.
#[derive(Debug, Clone, PartialEq)]
pub struct Compound {
    pub bytes: Vec<u8>,
    pub vectors: Vec<(usize, Vec<u8>)>,
    /// the two FREQUENCY records (36 bytes each: S, EXP, STRETCH of FRONT, twice, then 12 bytes
    /// the record does not set) +0x8c0e40 pushes onto the object's +0x2050 and +0x2068
    pub frequency: [[f32; 6]; 2],
    /// +0xe8: the four wheels' THERMAL_MODEL objects (csp::tyre_thermal), none for thermal version 0
    pub thermal: Vec<super::tyre_thermal::Thermal>,
    /// the `<key>_MAP` holders (+0x8bbce0) by pointer slot, front then rear (+8); a slot not
    /// listed is null; None: a holder without a table
    pub maps: Vec<(usize, Option<Table>)>,
}

/// +0x8bbce0's keys (with `_MAP`) and their front slots, in CSP's order
const MAPS: [(usize, &str); 6] = [(0x190, "PRESSURE_GAIN"), (0x208, "SLIP_CURVE_X"), (0x218, "SLIP_CURVE_Y"), (0x228, "CAMBER_SPRING_MULT"), (0x268, "CAMBER_PRESSURE_LOAD_GAIN_LAT"), (0x278, "CAMBER_PRESSURE_LOAD_STRETCH_LAT")];

pub(super) type Lut = Vec<[f32; 2]>;

/// sub_18158B330: a lookup table key: `(x=y|...)` inline (its values joined by `,`), else the name
/// of a `.lut` file; None when the key or the file is missing.
pub(super) fn lut(s: &Sections, sec: &str, key: &str, file: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<Lut> {
    let v = values(s, sec, key)?;
    if text(v).starts_with('(') {
        return Some(parse_lut(&v.join(&b","[..])));
    }
    // shortcut: CSP resolves the name (+0x1587610) beside tyres.ini, then in its search folders;
    // only the car's data is read here. Upgrade when a car names a file outside its data.
    file(text(v)).map(|b| parse_file(&b))
}

/// sub_1808BB910 (and +0x8c8820 for FALLOFF_*): `<key>_CURVE`, else `[(0, <key>)]` for a
/// value of 0 or more, else `[(0, default)]`.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn curve(s: &Sections, sec: &str, key: &str, default: f32, file: &dyn Fn(&str) -> Option<Vec<u8>>) -> Lut {
    lut(s, sec, &format!("{key}_CURVE"), file).unwrap_or_else(|| {
        let v = float(s, sec, key, -1.0);
        vec![[0.0, if v >= 0.0 { v } else { default }]]
    })
}

/// +0x8c0e40 for every compound: [FRONT]/[REAR], then [FRONT_n]/[REAR_n] while [FRONT_n] has a
/// NAME. `header_version`: tyres [HEADER] VERSION; `legal`: AC's `PhysicsEngine::isTyreLegal`
/// (the session's allowed compounds) for the compound's SHORT_NAME (empty under version 4). When it
/// drops every compound, CSP loads them all again without asking (+0x8bc070's second call).
/// `thermal_version`: [THERMAL_MODEL] VERSION (csp::tyre_ext +0x238).
pub fn load(tyres: &Sections, header_version: i32, thermal_version: i32, legal: &dyn Fn(&str) -> bool, file: &dyn Fn(&str) -> Option<Vec<u8>>) -> Vec<Compound> {
    let mut out = Vec::new();
    for all in [false, true] {
        let mut n = 0;
        loop {
            let (front, rear) = if n == 0 { ("FRONT".to_string(), "REAR".to_string()) } else { (format!("FRONT_{n}"), format!("REAR_{n}")) };
            n += 1;
            let short = if header_version >= 4 { values(tyres, &front, "SHORT_NAME").map_or("", text) } else { "" };
            if all || legal(short) {
                let mut c = compound(tyres, &front, &rear, file);
                // the entry's place in the vector, not n, names the THERMAL_* sections
                if thermal_version > 0 {
                    c.thermal = (0..4).map(|w| super::tyre_thermal::load(tyres, out.len(), w, thermal_version, file)).collect();
                }
                out.push(c);
            }
            if values(tyres, &format!("FRONT_{n}"), "NAME").is_none() {
                break;
            }
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}

fn pair(b: &mut [u8], at: usize, v: [f32; 2]) {
    b[at..at + 4].copy_from_slice(&v[0].to_le_bytes());
    b[at + 4..at + 8].copy_from_slice(&v[1].to_le_bytes());
}

#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn compound(t: &Sections, front: &str, rear: &str, file: &dyn Fn(&str) -> Option<Vec<u8>>) -> Compound {
    let mut b = vec![0u8; 0x5f8];
    let mut vectors = Vec::new();
    let sides = [front, rear];
    let f = |sec: &str, key: &str, def: f32| float(t, sec, key, def);
    let both = |key: &str, def: [f32; 2]| [f(front, key, def[0]), f(rear, key, def[1])];
    let get = |b: &[u8], at: usize| [f32::from_le_bytes(b[at..at + 4].try_into().unwrap()), f32::from_le_bytes(b[at + 4..at + 8].try_into().unwrap())];
    let vec2 = |vectors: &mut Vec<(usize, Vec<u8>)>, at: usize, l: &Lut| vectors.push((at, l.iter().flat_map(|p| [p[0], p[1]]).flat_map(f32::to_le_bytes).collect()));

    // +0xe0: OVERRIDE_BLANKETS_TEMP, else [ADDITIONAL1] BLANKETS_TEMP, else the constructor's FLT_MAX
    let blankets = values(t, "ADDITIONAL1", "BLANKETS_TEMP").map(|_| f("ADDITIONAL1", "BLANKETS_TEMP", 0.0));
    for (i, sec) in sides.iter().enumerate() {
        let v = values(t, sec, "OVERRIDE_BLANKETS_TEMP").map(|_| f(sec, "OVERRIDE_BLANKETS_TEMP", 0.0)).or(blankets).unwrap_or(f32::MAX);
        b[0xe0 + 4 * i..0xe4 + 4 * i].copy_from_slice(&v.to_le_bytes());
    }
    // +0x20 / +0x38 (+0x8c8640): CAMBER_SPRING_MULT, else [(0, 1)]
    for (i, sec) in sides.iter().enumerate() {
        vec2(&mut vectors, 0x20 + 0x18 * i, &lut(t, sec, "CAMBER_SPRING_MULT", file).unwrap_or_else(|| vec![[0.0, 1.0]]));
    }
    let angle = both("FRICTION_LIMIT_ANGLE", [6.0; 2]);
    pair(&mut b, 0x0, angle.map(|a| rustyac_math::sinf(a * DEG)));
    let flex = both("FLEX_GAIN", [0.0; 2]);
    pair(&mut b, 0x8, [0, 1].map(|i| rustyac_math::sinf(angle[i] * (flex[i] + 1.0) * DEG)));
    let plain: &[(usize, &str, f32)] = &[
        (0x10, "LOAD_SENS_MULT_X", 1.0),
        (0x18, "LOAD_SENS_MULT_Y", 1.0),
        (0x118, "RELAXATION_LENGTH_MULT_X", 1.0),
    ];
    for &(at, key, def) in plain {
        pair(&mut b, at, both(key, [def; 2]));
    }
    let relax = both("RELAXATION_LENGTH", [0.0; 2]);
    pair(&mut b, 0x108, both("RELAXATION_LENGTH_MIN", relax));
    let d = get(&b, 0x0);
    pair(&mut b, 0x120, both("RELAXATION_LENGTH_SLIP_PEAK", d));
    let plain: &[(usize, &str, f32)] = &[
        (0x128, "RELAXATION_LENGTH_SLIP_EXP", 2.0),
        (0x110, "RELAXATION_LENGTH_VERT", 0.0),
        (0x1a0, "WEAR_RATE", 0.0),
        (0x1a8, "WEAR_MU_K", 0.0),
        (0x1b0, "FALLOFF_YSPEED_MULT", 1.0),
        (0x1d0, "DROPOFF_FACTOR_0", 60.0),
    ];
    for &(at, key, def) in plain {
        pair(&mut b, at, both(key, [def; 2]));
    }
    let d = get(&b, 0x1d0);
    pair(&mut b, 0x1d8, both("DROPOFF_FACTOR_0_Y", d));
    let plain: &[(usize, &str, f32)] = &[
        (0x1e0, "DROPOFF_FACTOR_1", 1.0),
        (0x1b8, "COMBINED_FACTOR_1", 0.0),
        (0x1c8, "COMBINED_FACTOR_LOAD_K", 0.0),
        (0x1c0, "COMBINED_FACTOR_BRAKE_MULT", 1.0),
        (0x4a8, "RATE", 200000.0),
        (0x4b0, "DAMP_MAX_VEL", 10000.0),
        (0x4b8, "DAMP_MIN", 0.0),
        (0x4c0, "DAMP_BELL_M", 0.0),
        (0x5a0, "HYST_ALPHA", 1.0),
        (0x5a8, "HYST_BETA", 1800.0),
    ];
    for &(at, key, def) in plain {
        pair(&mut b, at, both(key, [def; 2]));
    }
    let d = get(&b, 0x5a8);
    pair(&mut b, 0x5b8, both("HYST_GAMMA", d));
    let plain: &[(usize, &str, f32)] = &[
        (0x5b0, "HYST_SHAPE", 1.0),
        (0x5c8, "HYST_TIME_CONST", 3.0),
        (0x5c0, "HYST_RATIO", 0.0),
        (0x5d0, "HYST_MAX_VEL", 10.0),
        (0x4c8, "ROLLING_RADIUS_MULT", 0.0),
        (0x4d8, "RADIUS_ANGULAR_K_2", 0.0),
        (0x4d0, "RADIUS_ANGULAR_K", 0.0),
        (0x4e0, "SPRING_ANGULAR_K", 0.0),
        (0x4e8, "SPRING_ANGULAR_K_2", 0.0),
        (0x4f0, "FALLOFF_LOAD_K1", 0.0),
        (0x4f8, "FALLOFF_LOAD_K2", 0.0),
        (0x1e8, "SLIP_CS_FACTOR_0", 0.0),
        (0x1f0, "SLIP_CS_FACTOR_1", 0.0),
        (0x1f8, "SLIP_CS_FACTOR_2", 0.0),
        (0x200, "SLIP_CS_FACTOR_3", 0.0),
        (0x500, "SAT_PEAK_K", 0.7),
        (0x508, "SAT_MULT", 0.2),
        (0x518, "SAT_MIN_REF", -0.03),
        (0x520, "SAT_LOAD_K", -0.000015),
        (0x510, "SAT_MULT_K", 0.9),
        (0x528, "SAT_SPEED", 2.0),
        (0x530, "SAT_CAMBER_GAIN", 0.0),
    ];
    for &(at, key, def) in plain {
        pair(&mut b, at, both(key, [def; 2]));
    }
    let radius = both("RADIUS", [0.3; 2]);
    pair(&mut b, 0x598, both("ECU_CIRCUMFERENCE", radius.map(|r| r * f32::from_bits(0x40c9_0fd0))));
    let (radius, rim) = (both("RADIUS", [0.01; 2]), both("RIM_RADIUS", [0.0; 2]));
    pair(&mut b, 0x130, [radius[0] - rim[0], radius[1] - rim[1]]);
    pair(&mut b, 0x138, both("SIDEWALL_K_MULT", [f32::INFINITY; 2]));
    pair(&mut b, 0x140, both("SIDEWALL_K_MULT_X", [f32::INFINITY; 2]));
    pair(&mut b, 0x180, both("SIDEWALL_K_EXP", [2.0; 2]));
    pair(&mut b, 0x148, both("SIDEWALL_TREAD_MASS", [4.0, 5.0]));
    for (at, key) in [(0x160, "SIDEWALL_LOSS_FACTOR_Y"), (0x168, "SIDEWALL_LOSS_FACTOR_X"), (0x170, "SIDEWALL_LOSS_FACTOR_Z")] {
        pair(&mut b, at, both(key, [0.0; 2]));
    }
    // a damping only where its loss factor is not positive (NaN: none)
    let d = get(&b, 0x160).map(|l| if 0.0 >= l { 500.0 } else { 0.0 });
    pair(&mut b, 0x150, both("SIDEWALL_DAMP_Y", d));
    let d = get(&b, 0x168).map(|l| if 0.0 >= l { 1000.0 } else { 0.0 });
    pair(&mut b, 0x158, both("SIDEWALL_DAMP_X", d));
    pair(&mut b, 0x178, both("SIDEWALL_MAX_DEFLECTION", [0.15; 2]));
    pair(&mut b, 0x188, both("PRESSURE_GROWTH_GAIN", [0.0; 2]));
    pair(&mut b, 0x558, both("TREAD_COVER", [0.0; 2]));
    pair(&mut b, 0x550, both("TREAD_DEPTH", [0.007; 2]));
    pair(&mut b, 0x560, both("TREAD_CLEAR_K", [2.0; 2]));
    pair(&mut b, 0x538, both("GRIP_MULT", [1.0; 2]));
    pair(&mut b, 0x540, both("GRIP_MULT_X", [1.0; 2]));
    pair(&mut b, 0x548, both("GRIP_MULT_Y", [1.0; 2]));
    // the lookup tables, {front, rear} vectors 0x18 apart
    let two = |vectors: &mut Vec<(usize, Vec<u8>)>, at: usize, key: &str, def: [f32; 2]| {
        for (i, sec) in sides.iter().enumerate() {
            vec2(vectors, at + 0x18 * i, &curve(t, sec, key, def[i], file));
        }
    };
    two(&mut vectors, 0x80, "FALLOFF_LEVEL", [1.0; 2]);
    two(&mut vectors, 0xb0, "FALLOFF_SPEED", [1.0; 2]);
    two(&mut vectors, 0x568, "TEMPERATURE_SLIP_MULT", [1.0; 2]);
    two(&mut vectors, 0x238, "CAMBER_LOAD_GAIN", [1.0; 2]);
    two(&mut vectors, 0x288, "CAMBER_LOAD_STRETCH", [1.0; 2]);
    two(&mut vectors, 0x2b8, "CAMBER_LOAD_SHIFT", [0.0; 2]);
    // +0x2e8: front REF, front MULT, rear REF, rear MULT
    for (i, sec) in sides.iter().enumerate() {
        vec2(&mut vectors, 0x2e8 + 0x30 * i, &curve(t, sec, "DX_CAMBER_REF", 3.0, file));
        vec2(&mut vectors, 0x300 + 0x30 * i, &curve(t, sec, "DX_CAMBER_MULT", 1.0, file));
    }
    two(&mut vectors, 0x348, "PRESSURE_IDEAL", both("PRESSURE_IDEAL", [30.0; 2]));
    // +0x378 SLIP_VEL_MULT; +0x468: where it is 1, from the table flipped and reversed
    let mut inverse = [0.0; 2];
    for (i, sec) in sides.iter().enumerate() {
        let l = curve(t, sec, "SLIP_VEL_MULT", 1.0, file);
        let flipped: Lut = l.iter().rev().map(|p| [p[1], p[0]]).collect();
        inverse[i] = lut_value(&flipped, 1.0, false, false);
        vec2(&mut vectors, 0x378 + 0x18 * i, &l);
    }
    pair(&mut b, 0x468, inverse);
    two(&mut vectors, 0x3a8, "SLIP_VEL_SURFACE_CORR", [1.0; 2]);
    two(&mut vectors, 0x3d8, "FRICTION_LIMIT_LOAD", [1.0; 2]);
    let plain: &[(usize, &str, f32)] = &[
        (0x478, "SLIP_VEL_MULT_SCALE", 1.0),
        (0x488, "SLIP_VEL_SENS_ACCEL_MULT", 1.0),
        (0x470, "SLIP_FREQUENCY_SCALE", 1.0),
        (0x480, "SLIP_FREQUENCY_SCALE_ACCEL_MULT", 1.0),
        (0x490, "SLIP_VEL_OFFSET", 0.0),
    ];
    for &(at, key, def) in plain {
        pair(&mut b, at, both(key, [def; 2]));
    }
    two(&mut vectors, 0x408, "CX_MULT", both("CX_MULT", [1.0; 2]));
    pair(&mut b, 0x4a0, both("PRESSURE_IDEAL_X_MULT", [1.0; 2]));
    pair(&mut b, 0x498, both("PRESSURE_D_GAIN_X", both("PRESSURE_D_GAIN", [0.0; 2])));
    two(&mut vectors, 0x50, "ROLLING_RESISTANCE_0", [1.0; 2]);
    two(&mut vectors, 0x438, "RATE_TEMP", [1.0; 2]);
    // +0x5d8: fifteen exp(i * k / 14) * pi / 5 with k = +0x5f0
    let k = f32::from_bits(0x40ed_6504);
    b[0x5f0..0x5f4].copy_from_slice(&k.to_le_bytes());
    let table: Vec<u8> = (0..15).flat_map(|i| (rustyac_math::expf(i as f32 * k * f32::from_bits(0x3d92_4925)) * f32::from_bits(0x3f20_d97c)).to_le_bytes()).collect();
    vectors.push((0x5d8, table));
    // FREQUENCY_*_1 and _2 of [FRONT(_n)] (both halves of each record: CSP reads FRONT twice)
    let frequency = [(1, [0.946, 2.18, 0.225]), (2, [0.85, 1.42, 0.012])].map(|(v, d)| {
        let r = ["S", "EXP", "STRETCH"].iter().zip(d).map(|(k, d)| f(front, &format!("FREQUENCY_{k}_{v}"), d)).collect::<Vec<_>>();
        [r[0], r[1], r[2], r[0], r[1], r[2]]
    });
    vectors.sort_by_key(|v| v.0);
    let maps = MAPS.iter().flat_map(|&(at, key)| sides.iter().enumerate().filter_map(move |(i, sec)| Some((at + 8 * i, config_map(t, sec, &format!("{key}_MAP"), file)?.map(|m| m.0))))).collect();
    Compound { bytes: b, vectors, frequency, thermal: Vec::new(), maps }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compounds_legal_and_defaults() {
        let t = super::super::inipp::parse(b"[HEADER]\nVERSION=10\n[FRONT]\nSHORT_NAME=S\n[FRONT_1]\nNAME=M\nSHORT_NAME=M\nOVERRIDE_BLANKETS_TEMP=80\n[ADDITIONAL1]\nBLANKETS_TEMP=70\n");
        let f = |c: &Compound, at: usize| f32::from_le_bytes(c.bytes[at..at + 4].try_into().unwrap());
        let c = load(&t, 10, 0, &|s| s == "M", &|_| None);
        assert_eq!((c.len(), f(&c[0], 0xe0), f(&c[0], 0xe4), f(&c[0], 0x5a8), f(&c[0], 0x148), f(&c[0], 0x14c)), (1, 80.0, 70.0, 1800.0, 4.0, 5.0));
        // nothing legal: all of them, as CSP's second call
        assert_eq!(load(&t, 10, 0, &|_| false, &|_| None).len(), 2);
        assert_eq!(c[0].frequency[1], [0.85, 1.42, 0.012, 0.85, 1.42, 0.012]);
    }
}
