// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l: CSP's THERMAL_MODEL object of one wheel of one compound, as dwrite.dll 4305's factory
//! +0x8e6fb0 (with +0x8e4eb0, its constructor, and +0x8ea8c0, the [THERMAL_*] reader) makes it for
//! the compound entry's +0xe8 slots when [THERMAL_MODEL] VERSION is above 0 (docs/csp/core.md,
//! "C5l"). Offsets in comments are the 864-byte object's.
//!
//! shortcut: USE_MASTER_CURVE (+0x8e5e10's curve fit) and DEBUG (+0x8e5200's 33 graphs) are not
//! ported: [`Thermal::unported`] names them; upgrade when a car sets one.

use super::inipp::Sections;
use super::lut2d::{build2d, eval2d, key2d, parse_file2d};
use super::lut::{add, maxss};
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
    /// the table's first 0x70 bytes (vector slots +0x20, +0x38 zero), its keys and its values
    pub map: Option<(Vec<u8>, Vec<u8>, Vec<u8>)>,
    pub unported: Option<&'static str>,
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
    // shortcut: the unknown wheel names after "FL" read as FR, RL, RR; the proof compares +8 whole
    b[8..10].copy_from_slice([b"FL", b"FR", b"RL", b"RR"][wheel.min(3)]);
    b[24] = 2;
    let mut unported = None;
    if flag(t, "THERMAL_MODEL", "DEBUG") {
        b[432] = 1;
        unported = Some("THERMAL_MODEL DEBUG (+0x8e5200's graphs)");
    }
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
    if master {
        unported = Some("USE_MASTER_CURVE (+0x8e5e10)");
    }
    put(&mut b, 272, float(t, s, "GLASS_TRANSITION", -30.0));
    // sub_181587E30: a file name only. shortcut: an inline `(...)` map and a missing file are taken as
    // no map; upgrade when a car has one
    let table = values(t, s, "PERFORMANCE_MAP").filter(|v| !v.first().is_some_and(|f| f.starts_with(b"(")))
        .and_then(|v| file(std::str::from_utf8(&v[0]).ok()?)).and_then(|text| parse_file2d(&text));
    let offset = float(t, s, "OPTIMAL_TEMP_OFFSET", 0.0);
    put(&mut b, 856, offset);
    let (mut curve, mut optimal) = (Vec::new(), Vec::new());
    let mut map = None;
    if master {
    } else if let Some((keys, vals)) = table {
        let g = build2d(&keys, &vals);
        let eval = |x: f32, y: f32| {
            let r = eval2d(&g, y, x);
            if r.is_finite() { r } else { 0.0 }
        };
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
        let mut head = vec![0u8; 0x70];
        for (i, v) in g.min.iter().chain(&g.max).enumerate() {
            put(&mut head, 4 * i, *v);
        }
        put(&mut head, 0x50, offset);
        for i in 0..3 {
            put(&mut head, 0x58 + 4 * i, f32::MAX);
            put(&mut head, 0x64 + 4 * i, -f32::MAX);
        }
        map = Some((head, points(&keys), vals.iter().flat_map(|f| f.to_le_bytes()).collect()));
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
    vectors.extend([(328, Vec::new()), (808, points(&curve)), (832, points(&optimal))]);
    b[240..248].copy_from_slice(&[3, 0, 0, 0, 3, 0, 0, 0]);
    Thermal { bytes: b, vectors, layers: vec![1.0 / 3.0; 3], map, unported }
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
    }
}
