// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l: tyres.ini's extra-tyre generation, as dwrite.dll 4305's car-file loader (+0x1507a10)
//! runs it on a car's `tyres.ini` once (+0x914710) before anything reads the file
//! (docs/csp/core.md, "C5l").

use super::inipp::{Sections, Vars};

fn value<'a>(ini: &'a Sections, section: &[u8], key: &[u8]) -> Option<&'a [Vec<u8>]> {
    let (_, vars) = ini.iter().find(|(name, _)| name == section)?;
    vars.iter().find(|(name, _)| name == key).map(|(_, v)| v.as_slice())
}

fn get<'a>(vars: &'a Vars, key: &[u8]) -> Option<&'a Vec<Vec<u8>>> {
    vars.iter().find(|(n, _)| n == key).map(|(_, v)| v)
}

fn first<'a>(vars: &'a Vars, key: &[u8]) -> Option<&'a [u8]> {
    get(vars, key).map(|v| v.first().map_or(&[][..], |s| s.as_slice()))
}

/// Find-or-create (+0x919740): a key CSP only reads still ends up in the file, empty.
fn touch<'a>(vars: &'a mut Vars, key: &[u8]) -> &'a mut Vec<Vec<u8>> {
    let i = match vars.iter().position(|(n, _)| n == key) {
        Some(i) => i,
        None => {
            vars.push((key.to_vec(), Vec::new()));
            vars.len() - 1
        }
    };
    &mut vars[i].1
}

/// A float as +0x15fac90 prints it.
/// shortcut: Rust's shortest round-trip `f32` text, checked on plain values only; tiny or huge
/// values (CSP may switch to exponent form) are untested, check them when a car has one.
fn put(vars: &mut Vars, key: &[u8], v: f32) {
    *touch(vars, key) = vec![format!("{v}").into_bytes()];
}

fn put_new(vars: &mut Vars, key: &[u8], v: f32) {
    if get(vars, key).is_none() {
        put(vars, key, v);
    }
}

fn f32_of(vars: &Vars, key: &[u8], default: f32) -> f32 {
    // shortcut: plain decimal parse; CSP's number reader takes more forms, upgrade if a car differs.
    first(vars, key).and_then(|s| std::str::from_utf8(s).ok()?.trim().parse::<f64>().ok()).map_or(default, |v| v as f32)
}

fn low(vars: &Vars, key: &[u8]) -> Vec<u8> {
    first(vars, key).unwrap_or(&[]).to_ascii_lowercase()
}

fn has(t: &[u8], p: &str) -> bool {
    t.windows(p.len()).any(|w| w == p.as_bytes())
}

/// Find-or-create a section (+0x7243e0): sections CSP only reads still end up in the file, empty.
fn section<'a>(ini: &'a mut Sections, name: &[u8]) -> &'a mut Vars {
    let i = match ini.iter().position(|(n, _)| n == name) {
        Some(i) => i,
        None => {
            ini.push((name.to_vec(), Vec::new()));
            ini.len() - 1
        }
    };
    &mut ini[i].1
}

/// +0x90c9a0: the tyre type, from TYPE_HINT or else the compound's names.
/// 1 treaded, 2 vintage performance, 3 racing treaded, 4 semislick, 5 slick, 6 rain, 7 gravel, 8 ice.
pub fn classify(vars: &Vars) -> u8 {
    match first(vars, b"TYPE_HINT") {
        Some(b"TREADED") => return 1,
        Some(b"VINTAGE_PERFORMANCE") => return 2,
        Some(b"RACING_TREADED") => return 3,
        Some(b"SEMISLICK") => return 4,
        Some(b"SLICK") => return 5,
        Some(b"RAIN" | b"WET") => return 6,
        Some(b"GRAVEL") => return 7,
        Some(b"ICE") => return 8,
        _ => {}
    }
    let (n, s) = (low(vars, b"NAME"), low(vars, b"SHORT_NAME"));
    if ["rain", "wet"].iter().any(|p| has(&n, p) || has(&s, p)) {
        return 6;
    }
    if ["street", "road", "oem", "wdt enjoy"].iter().any(|p| has(&n, p)) || ["st", "sv", "oem", "hr"].iter().any(|p| has(&s, p)) {
        return 1;
    }
    if has(&n, "pilot sport") && has(&s, "cup 2") {
        return 1;
    }
    if has(&n, "semi") || n.starts_with(b"int") || has(&n, "intermediate") || has(&s, "sm") || has(&s, "int") || s == b"i" {
        return 4;
    }
    if s == b"v" || (s.len() >= 4 && has(&s, "gp67")) {
        return if has(&n, "gp70") { 5 } else { 2 };
    }
    5
}

/// One compound's section as the per-compound passes see it (+0x911b00).
struct Tyre {
    kind: u8,
    width: f32,
    radius: f32,
}

/// shortcut: for a gravel compound CSP also loads surfaces_fx.ini (+0x439f90 on byte +0x27f8858),
/// surface effects outside tyres.ini; port it with the surface effects.
fn tyre(vars: &Vars) -> Tyre {
    let width = f32_of(vars, b"WIDTH", 0.0);
    Tyre { kind: classify(vars), width: if width <= 0.0 { 0.15 } else { width }, radius: f32_of(vars, b"RADIUS", 0.0) }
}

/// +0x911d50: TREAD_* for tyres without them (a tyre with TREAD_COVER is left alone).
fn tread(vars: &mut Vars, t: &Tyre) {
    if get(vars, b"TREAD_COVER").is_some() {
        return;
    }
    let (cover, clear, depth) = match t.kind {
        1 => (0.35, 2.0, 0.008),
        2 | 3 => (0.25, 1.0, 0.008),
        4 => (0.15, 1.0, 0.006),
        6 => (0.35, 3.0, 0.007),
        7 | 8 => (0.35, 3.0, 0.02),
        _ => return,
    };
    put(vars, b"TREAD_COVER", cover);
    put(vars, b"TREAD_CLEAR_K", clear);
    put(vars, b"TREAD_DEPTH", depth);
}

/// +0x913490: the sound keys `_SFX_*` (only those not set), from width, radius and type.
fn sfx(vars: &mut Vars, t: &Tyre) {
    let (w, r) = (t.width, t.radius);
    let mut base = 1.0f32;
    let mut load = (0.265 - w) * 0.7 + (0.35 - r) * 0.35;
    let a = ((r * 0.5 + w + 0.6).sqrt() - 0.6) * 0.8;
    let b = ((w * 0.5 + r + 0.55).sqrt() - 0.55) * 1.6;
    let (mut tm, mut tl, mut sm, mut sl) = (a, a * 2.5, b, b * 1.8);
    match t.kind {
        1 | 8 => base = 0.98,
        2 => (tm, tl, sm, sl) = (tm * 1.2, tl * 1.2, sm * 1.3, b * 2.34),
        3 | 4 | 6 => (base, tm, tl, sm, sl) = (0.94, tm * 0.3, tl * 0.3, sm * 0.6, b * 1.08),
        // 0.71999997, one ulp under 0.72f32, as the dll has it
        5 => (base, tm, tl, sm, sl) = (0.88, tm * 0.1, tl * 0.1, sm * 0.4, b * f32::from_bits(0x3f38_51eb)),
        7 => {
            // shortcut: gravel's _SFX_THREAD_LUT (+0x915250) is not ported, needed once a car has TYPE_HINT=GRAVEL.
            let rally1 = touch(vars, b"TYPE_HINT_MODIFIER").first().is_some_and(|m| m == b"RALLY1");
            if rally1 {
                load += load.abs() * -0.5;
                (tm, tl, sm, sl) = (tm * 3.0, a * 5.0, sm * 3.0, b * 3.96);
            } else {
                load += load.abs() * -0.4;
                (tm, tl, sm, sl) = (tl, tl * 1.6, sm * 2.6, b * 3.6);
            }
        }
        _ => {}
    }
    put_new(vars, b"_SFX_BASE_FORCE_MULT_K", base);
    put_new(vars, b"_SFX_LOAD_MULT_K", load);
    put_new(vars, b"_SFX_TREAD_MULT_K", tm);
    put_new(vars, b"_SFX_TREAD_LIMIT_K", tl);
    put_new(vars, b"_SFX_SIDE_MULT_K", sm);
    put_new(vars, b"_SFX_SIDE_LIMIT_K", sl);
}

/// +0x913fa0: the ice sound keys `_SFX_ICE_*` (only those not set); reads TYPE_HINT_MODIFIER.
fn ice(vars: &mut Vars, t: &Tyre) {
    let (w, r) = (t.width, t.radius);
    let mut stiff = 0.001f32;
    let mut size = r * 1750.0 + w * 3500.0;
    let damp = (r + r) + (w + w);
    let mut force = if t.kind == 8 { r * 0.32258067 + w * 0.645_161_33 } else { 0.0 };
    if touch(vars, b"TYPE_HINT_MODIFIER").first().is_some_and(|m| m == b"RALLY") {
        stiff = 0.0005;
        size = r * 2150.0 + w * 4300.0;
        force = r * 0.45454544 + w * 0.9090909;
    }
    put_new(vars, b"_SFX_ICE_BASE_MULT_K", 0.3);
    put_new(vars, b"_SFX_ICE_BASE_STIFF", stiff);
    put_new(vars, b"_SFX_ICE_BASE_SIZE", size);
    put_new(vars, b"_SFX_ICE_FORCE_MULT_K", force);
    put_new(vars, b"_SFX_ICE_DAMP_MULT_K", damp);
}

/// +0x90ff30: compound `i`'s section, `FRONT`, `FRONT_1`, ...
fn compound(front: bool, i: usize) -> Vec<u8> {
    let side = if front { "FRONT" } else { "REAR" };
    if i == 0 { side.into() } else { format!("{side}_{i}").into_bytes() }
}

/// +0x910180 / +0x9103d0: `THERMAL_FRONT`, `THERMAL_FRONT_1`, ... (`prefix` THERMAL or THERMAL2).
fn thermal(prefix: &str, front: bool, i: usize) -> Vec<u8> {
    [prefix.as_bytes(), b"_", &compound(front, i)].concat()
}

/// +0x90e690: the cars that get generated rain tyres although they have their own.
const RAIN_ANYWAY: [&str; 17] = [
    "drm_1001", "drm_1001_2", "drm_120", "drm_120_2", "drm_1n", "drm_carma", "drm_carma_2", "drm_aero", "drm_scream", "drm_monastir",
    "drm_monastir_2", "drm_1h", "drm_1h_2", "drm_3h", "drm_3h_2", "drm_delikata", "drm_delikata_2",
];

/// +0x90dfd0: (the compound rain tyres are made from, the car's own rain compound), or None when the
/// car gets none: it has rain tyres, or neither slicks nor semislicks (or semislicks and treaded tyres).
fn rain_source(tyres: &Sections, count: usize, car_id: &str) -> Option<(usize, Option<usize>)> {
    let empty = Vars::new();
    let (mut best, mut src, mut dst) = (-1, 0, None);
    let (mut slick, mut semi, mut treaded) = (false, false, false);
    for i in 0..count {
        let vars = tyres.iter().find(|(n, _)| *n == compound(true, i)).map_or(&empty, |(_, v)| v);
        let kind = classify(vars);
        if kind == 6 {
            if !RAIN_ANYWAY.contains(&car_id) {
                return None;
            }
            dst = Some(i); // CSP parses it back out of the section name, FRONT_i
        }
        let (n, s) = (low(vars, b"NAME"), low(vars, b"SHORT_NAME"));
        let score = match kind {
            _ if has(&n, "soft") || has(&s, "ss") => 3 + has(&n, "super") as i32,
            5 => 2,
            4 => 1,
            _ => 0,
        };
        if score >= best {
            (best, src) = (score, i);
        }
        slick |= kind == 5;
        semi |= kind == 4;
        treaded |= kind == 1;
    }
    (slick || (semi && !treaded)).then_some((src, dst))
}

/// +0x90ea70: a compound turned into its rain version (`src`: the compound's index).
fn rain_tyre(vars: &mut Vars, src: usize) {
    *touch(vars, b"NAME") = vec![b"Rain".to_vec()];
    *touch(vars, b"SHORT_NAME") = vec![b"WET".to_vec()];
    *touch(vars, b"TYPE_HINT") = vec![b"RAIN".to_vec()];
    put(vars, b"TREAD_DEPTH", 0.007);
    put(vars, b"TREAD_COVER", 0.35);
    put(vars, b"TREAD_CLEAR_K", 3.0);
    let grip = if get(vars, b"GRIP_MULT").is_some() { f32_of(vars, b"GRIP_MULT", 1.0) * 0.96 } else { 0.96 };
    put(vars, b"GRIP_MULT", grip);
    let v = f32_of(vars, b"FRICTION_LIMIT_ANGLE", 0.0) * 1.2;
    put(vars, b"FRICTION_LIMIT_ANGLE", v);
    let v = f32_of(vars, b"RELAXATION_LENGTH", 0.0) * 1.5;
    put(vars, b"RELAXATION_LENGTH", v);
    *touch(vars, b"_VIRTUAL_ORIGIN") = vec![src.to_string().into_bytes()];
}

/// +0x90fb30: a compound's thermal section for its rain version.
/// A missing FRICTION_K/ROLLING_K reads as 0, as CSP wrote on test car tc_nofk (tools/csp_oracle/testcars.py).
fn rain_thermal(vars: &mut Vars) {
    let v = f32_of(vars, b"FRICTION_K", 0.0) * 1.6;
    put(vars, b"FRICTION_K", v);
    let v = f32_of(vars, b"ROLLING_K", 0.0) * 1.15;
    put(vars, b"ROLLING_K", v);
}

/// +0x9153f0: the rain compound and its thermal sections, at index `count` or over the car's own.
fn rain(tyres: &mut Sections, count: &mut usize, names: &mut Vec<Vec<u8>>, car_id: &str) {
    let Some((src, dst)) = rain_source(tyres, *count, car_id) else { return };
    let dst = dst.unwrap_or_else(|| {
        *count += 1;
        *count - 1
    });
    for part in 0..3 {
        for front in [true, false] {
            let name = |i| match part {
                0 => compound(front, i),
                1 => thermal("THERMAL", front, i),
                _ => thermal("THERMAL2", front, i),
            };
            let mut vars = section(tyres, &name(src)).clone();
            match part {
                0 => rain_tyre(&mut vars, src),
                1 => rain_thermal(&mut vars),
                _ => {}
            }
            *section(tyres, &name(dst)) = vars;
        }
    }
    names.extend([compound(true, dst), compound(false, dst)]);
}

/// +0x9184b0: the compound ice tyres are made from: the last with the best score (semislick 0,
/// vintage 1, racing treaded 2, treaded 3, slick -1); None when the car already has an ice rally tyre
/// (type 7, SHORT_NAME `IR`), Some(None) when no compound scores.
fn ice_source(tyres: &Sections, count: usize) -> Option<Option<usize>> {
    let empty = Vars::new();
    let (mut best, mut src) = (-1, None);
    for i in 0..count {
        let vars = tyres.iter().find(|(n, _)| *n == compound(true, i)).map_or(&empty, |(_, v)| v);
        let kind = classify(vars);
        if kind == 7 && first(vars, b"SHORT_NAME") == Some(b"IR") {
            // unproven: a gravel compound makes CSP load surfaces_fx.ini (+0x439f90, from +0x911b00),
            // which crashes in csp_oracle (its listeners need the game's car context)
            static LOGGED: std::sync::Once = std::sync::Once::new();
            LOGGED.call_once(|| eprintln!("CSP tyres: no ice tyres, the car has an IR gravel compound (unproven: tyre_gen.rs ice_source)"));
            return None;
        }
        let score = match kind {
            4 => 0,
            2 => 1,
            3 => 2,
            1 => 3,
            5 => -1,
            _ => -2,
        };
        if score >= best {
            (best, src) = (score, Some(i));
        }
    }
    Some(src)
}

/// +0x9187b0 (street) / +0x917900 (rally): a compound turned into its ice version.
fn ice_tyre(vars: &mut Vars, src: usize, rally: bool) {
    *touch(vars, b"TYPE_HINT") = vec![b"ICE".to_vec()];
    if rally {
        *touch(vars, b"TYPE_HINT_MODIFIER") = vec![b"RALLY".to_vec()];
    } else {
        vars.retain(|(n, _)| n != b"TYPE_HINT_MODIFIER");
    }
    *touch(vars, b"NAME") = vec![if rally { b"Ice Rally".to_vec() } else { b"Ice Street".to_vec() }];
    *touch(vars, b"SHORT_NAME") = vec![if rally { b"ICE-R".to_vec() } else { b"ICE-S".to_vec() }];
    let k = if rally { 0.93 } else { 0.96 };
    let grip = if get(vars, b"GRIP_MULT").is_some() { f32_of(vars, b"GRIP_MULT", 1.0) * k } else { k };
    put(vars, b"GRIP_MULT", grip);
    *touch(vars, b"_VIRTUAL_ORIGIN") = vec![src.to_string().into_bytes()];
}

/// +0x9174f0: a compound's thermal section for its ice version.
fn ice_thermal(vars: &mut Vars) {
    *touch(vars, b"PERFORMANCE_CURVE") = vec![b"__INLINED:(|20=1|40=1.0|80=0.97|160=0.9|250=0.83|)".to_vec()];
    let v = f32_of(vars, b"FRICTION_K", 0.0) * 1.5;
    put(vars, b"FRICTION_K", v);
}

/// +0x915d00 (street) / +0x916600 (rally): an ice compound and its thermal sections at index `count`.
/// unproven: no installed track sets CSP's ice gate; the oracle forces it (CSP_ORACLE_ICE=1).
fn ice_compound(tyres: &mut Sections, count: &mut usize, names: &mut Vec<Vec<u8>>, rally: bool) {
    let Some(Some(src)) = ice_source(tyres, *count) else { return };
    let dst = *count;
    *count += 1;
    for part in 0..3 {
        for front in [true, false] {
            let name = |i| match part {
                0 => compound(front, i),
                1 => thermal("THERMAL", front, i),
                _ => thermal("THERMAL2", front, i),
            };
            let mut vars = section(tyres, &name(src)).clone();
            match part {
                0 => ice_tyre(&mut vars, src, rally),
                1 => ice_thermal(&mut vars),
                _ => {}
            }
            *section(tyres, &name(dst)) = vars;
        }
    }
    names.extend([compound(true, dst), compound(false, dst)]);
}

/// +0x90d9f0: the car is extended (`car.ini [HEADER] VERSION=extended-...|extendedV2-...`), or CSP
/// was told every car is (`force`, the byte +0x280f31e).
pub fn extended(car: &Sections, force: bool) -> bool {
    let version = value(car, b"HEADER", b"VERSION").and_then(|v| v.first()).map_or(&[][..], |v| v.as_slice());
    force || version.starts_with(b"extended-") || version.starts_with(b"extendedV2-")
}

/// +0x914710 on `tyres` (`car`: the car's car.ini); true when the car is extended.
/// `car_id`: the car's folder name. `ice_gate`: CSP's ice gate (byte +0x2812945, set by the surface
/// loader +0x6edd00 when the track has ice surfaces, or +0x26b9958 while +0x2821078's +22 is clear).
pub fn generate(tyres: &mut Sections, car: &Sections, car_id: &str, force_extended: bool, ice_gate: bool) -> bool {
    // +0x90c6c0: sections an earlier generation saved into the file go first (CSP also saves the file
    // back; the port never writes car files). The port's file is always fresh, so +0x914710's
    // "a compound has _VIRTUAL_ORIGIN: post passes only" never happens here.
    tyres.retain(|(_, v)| get(v, b"_VIRTUAL_ORIGIN").is_none());
    if !extended(car, force_extended) {
        return false;
    }
    // [_EXTENSION] GENERATE_EXTRA_TYRES: missing or true (+0x2c5520), as config.rs's has_rain_tyres reads it
    if let Some(v) = value(tyres, b"_EXTENSION", b"GENERATE_EXTRA_TYRES") {
        let v = std::str::from_utf8(v.first().map_or(&[][..], |s| s.as_slice())).unwrap_or("");
        if !(v.starts_with("true") || v.trim().parse::<f64>().is_ok_and(|x| x != 0.0)) {
            return true;
        }
    }
    let mut count = (0..).take_while(|&i| tyres.iter().any(|(n, _)| *n == compound(true, i))).count();
    let mut names: Vec<Vec<u8>> = (0..count).flat_map(|i| [compound(true, i), compound(false, i)]).collect();
    rain(tyres, &mut count, &mut names, car_id);
    if ice_gate {
        static LOGGED: std::sync::Once = std::sync::Once::new();
        LOGGED.call_once(|| eprintln!("CSP tyres: ice tyres generated (unproven on a real ice track: tyre_gen.rs ice_compound)"));
        ice_compound(tyres, &mut count, &mut names, false);
        ice_compound(tyres, &mut count, &mut names, true);
    }
    for name in &names {
        let vars = section(tyres, name); // find-or-create, as +0x911b00 does
        let t = tyre(vars);
        tread(vars, &t);
        sfx(vars, &t);
        ice(vars, &t);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::super::inipp::{parse, text};

    #[test]
    fn rain_from_the_softest_slick() {
        let car = parse(b"[HEADER]\nVERSION=extended-2\n");
        let mut t = parse(b"[FRONT]\nNAME=Hard\nFRICTION_LIMIT_ANGLE=10\n[FRONT_1]\nNAME=Soft\nFRICTION_LIMIT_ANGLE=10\nGRIP_MULT=0.5\n[REAR]\nNAME=Hard\n[REAR_1]\nNAME=Soft\n[OLD]\n_VIRTUAL_ORIGIN=0\n");
        assert!(super::generate(&mut t, &car, "x", false, false));
        let out = text(&t);
        assert!(!out.contains("[OLD]") && out.contains("[FRONT_2]") && out.contains("[REAR_2]") && out.contains("[THERMAL2_FRONT_2]"));
        let f2 = &t.iter().find(|(n, _)| n == b"FRONT_2").unwrap().1;
        assert_eq!(super::first(f2, b"_VIRTUAL_ORIGIN"), Some(&b"1"[..]));
        assert_eq!(super::first(f2, b"GRIP_MULT"), Some(&b"0.48"[..]));
        assert_eq!(super::first(f2, b"FRICTION_LIMIT_ANGLE"), Some(&b"12"[..]));
        // a car with its own rain tyres gets none, unless it is on CSP's list
        let wet = b"[FRONT]\nNAME=Soft\n[FRONT_1]\nTYPE_HINT=RAIN\n[REAR]\n[REAR_1]\n";
        let mut t = parse(wet);
        super::generate(&mut t, &car, "x", false, false);
        assert!(!text(&t).contains("FRONT_2"));
        let mut t = parse(wet);
        super::generate(&mut t, &car, "drm_aero", false, false);
        assert_eq!(super::first(&t.iter().find(|(n, _)| n == b"FRONT_1").unwrap().1, b"_VIRTUAL_ORIGIN"), Some(&b"0"[..]));
    }
}
