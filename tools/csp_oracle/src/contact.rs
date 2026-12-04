// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 7: break kind `A` at +0x6a7190 (addGroundContact's body, rcx the Tyre, rdx the car,
//! r8 the point, r9 the normal) reads the inputs and arms `W` at the return; kind `H` at +0x6a7280,
//! +0x6a7750 and +0x6a7c15 keeps what the hub's frame, getCorrectedD and the hub's point velocity
//! answered, and at +0x6a8006 / +0x6a8123 / +0x6a814a the force CSP hands on. At the return the
//! port's `tyre_contact::contact` runs on the same inputs (the compound and extension from the
//! loaders' port, as `T`) and the Tyre's, the extension's and the force are compared bit for bit.
//! Only tyres of VERSION 10 or more (Tyre+0x58) take this path; the others are counted.

use crate::read;
use rustyac_physics::csp::tyre_contact::{contact, ContactIn, LoadCurve, Route, Wheel};
use std::cell::RefCell;
use std::sync::Mutex;

struct Open {
    tyre: usize,
    car: usize,
    ext: usize,
    input: ContactIn,
    state: Wheel,
    force: Option<([u32; 3], Route, [u32; 3])>,
}
thread_local!(static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) });

#[derive(Default)]
struct Tally {
    checks: usize,
    wrong: usize,
    old: usize,
    steps: usize,
    /// no extension, contact, cleared, SLIP flag (+0x22f), stretch on, damper RK4, power-law curve,
    /// curve table, external load, new roll radius, object, plain / torque / cosmic
    seen: [usize; 14],
    slots: String,
    lines: Vec<String>,
}
static TALLY: Mutex<Option<Tally>> = Mutex::new(None);

fn tally<R>(f: impl FnOnce(&mut Tally) -> R) -> R {
    f(TALLY.lock().unwrap().get_or_insert_with(Tally::default))
}

unsafe fn vec_f32(begin: usize) -> Vec<f32> {
    let (a, b) = (read::<usize>(begin), read::<usize>(begin + 8));
    (0..(b - a) / 4).map(|k| read::<f32>(a + 4 * k)).collect()
}

/// Car-wide words a forcing changes for one call only, put back at the return
static RESTORE: Mutex<Vec<(usize, usize, bool)>> = Mutex::new(Vec::new());

unsafe fn put<T>(at: usize, v: T) {
    *(at as *mut T) = v;
}

/// CSP_ORACLE_CONTACT=key,...: branches no installed car reaches, forced in CSP's memory and the
/// loaders' port alike before the call. slip / roll: the extension's flags +0x22f / +0x228; power:
/// the load curve without values (scale 1, exponent 0.85); damper: the compound's RK4 damper pairs;
/// external: Tyre+0x578 with 4321.5 N; object / plain / noext: car+0x308 a made-up object (wheel 0),
/// the car's +0x3d10 cleared, car+0x210 cleared, for this call
unsafe fn force(car: usize, tyre: usize, w: usize) {
    let Ok(keys) = std::env::var("CSP_ORACLE_CONTACT") else { return };
    let on = |k: &str| keys.split(',').any(|x| x == k);
    let ext = read::<usize>(car + 0x210);
    let mut restore = RESTORE.lock().unwrap();
    if ext != 0 {
        let mut port = crate::rate::PORT.lock().unwrap();
        if let Some((extended, compounds)) = port.as_mut() {
            for (key, at, flag) in [("slip", 0x22f, 7), ("roll", 0x228, 0)] {
                if on(key) {
                    put(ext + at, 1u8);
                    extended.flags[flag] = true;
                }
            }
            if on("damper") {
                let (compound, index) = (read::<usize>(ext + 0x20), (read::<usize>(ext + 0x20) - read::<usize>(ext + 0x8)) / 0x5f8);
                let axle = 4 * (w / 2);
                for (at, v) in [(0x4b0, 2.0f32), (0x5a0, 2000.0), (0x5a8, 50.0), (0x5b0, 1.5), (0x5b8, 100.0), (0x5c0, 0.001), (0x5c8, 0.02)] {
                    put(compound + at + axle, v);
                    compounds[index].bytes[at + axle..at + axle + 4].copy_from_slice(&v.to_le_bytes());
                }
            }
        }
        if on("noext") {
            restore.push((car + 0x210, ext, true));
            put(car + 0x210, 0usize);
        }
    }
    if on("power") {
        let l = tyre + 0x660;
        put(l + 0x68, read::<usize>(l + 0x60));
        put(l + 8, 1.0f32);
        put(l + 0xc, 0.85f32);
    }
    if on("external") {
        put(tyre + 0x578, 1u8);
        put(tyre + 0x57c, 4321.5f32);
    }
    if on("object") && w == 0 {
        let fake = Box::leak(vec![0u8; 0x400].into_boxed_slice()).as_mut_ptr() as usize;
        put(fake + 8, 1u8);
        put(fake + 0x358, 0.3f32);
        put(fake + 0x35c, -0.2f32);
        restore.push((car + 0x308, read::<usize>(car + 0x308), true));
        put(car + 0x308, fake);
    }
    if on("plain") {
        let flag = read::<usize>(tyre + 0x640) + 0x3d10;
        restore.push((flag, read::<u32>(flag) as usize, false));
        put(flag, 0u32);
    }
}

/// `A`: +0x6a7190 entered
pub unsafe fn enter(dll: usize, context: usize) {
    let [tyre, car, pos, normal] = [0x80, 0x88, 0xb8, 0xc0].map(|o| read::<usize>(context + o));
    if read::<i32>(tyre + 0x58) < 10 {
        tally(|t| t.old += 1);
        return;
    }
    let w = read::<i32>(tyre + 0x628) as usize;
    force(car, tyre, w);
    let t = |o: usize| read::<f32>(tyre + o);
    let ext = read::<usize>(car + 0x210);
    let e = |o: usize| if ext == 0 { 0.0 } else { read::<f32>(ext + o + 4 * w) };
    let object = read::<usize>(car + 0x308);
    let susp = read::<usize>(read::<usize>(read::<usize>(tyre + 0x640) + 0x2c88) + 8 * w);
    // a cphys_suspension_cosmic (type 5) whose +0x78 flag is set, else the car's +0x3d10
    let route = if read::<u8>(susp + 0x36) == 5 && read::<u8>(read::<usize>(susp + 0x78)) != 0 {
        Route::Cosmic
    } else if read::<u32>(read::<usize>(tyre + 0x640) + 0x3d10) != 0 {
        Route::Torque
    } else {
        Route::Plain
    };
    let l = tyre + 0x660;
    let input = ContactIn {
        wheel: w,
        dt: read::<f32>(car + 0x6ec),
        pos: read(pos),
        normal: read(normal),
        frame: [0.0; 16],
        velocity: [0.0; 3],
        object: (object != 0 && read::<u8>(object + 8) != 0 && w == 0).then(|| [read::<f32>(object + 0x358), read::<f32>(object + 0x35c)]),
        corrected_d: 0.0,
        grip_scale: if ext == 0 { 0.0 } else { read::<f32>(read::<usize>(read::<usize>(dll + 0x281_4e40) + 0x198) + 0x128) },
        t10: t(0x10),
        t14: t(0x14),
        t18: t(0x18),
        t44: t(0x44),
        t78: t(0x78),
        t94: t(0x94),
        ta8: t(0xa8),
        t2fc: t(0x2fc),
        t348: t(0x348),
        t378: t(0x378),
        t614: t(0x614),
        t678: t(0x678),
        t588: read(tyre + 0x588),
        external: (read::<u8>(tyre + 0x578) != 0).then(|| t(0x57c)),
        car: read::<usize>(tyre + 0x640) != 0,
        route,
        curve: LoadCurve {
            scale: read(l + 8),
            exponent: read(l + 0xc),
            reference: read(l + 0x18),
            references: vec_f32(l + 0x48),
            values: vec_f32(l + 0x60),
        },
        e28: e(0x28),
        e4d0: e(0x4d0),
        e4e0: e(0x4e0),
        e20f0: e(0x20f0),
        e_velocity: if ext == 0 { [0.0; 3] } else { read(ext + 12 * (0x2c8 + w)) },
    };
    let state = Wheel {
        t50: t(0x50),
        t2e8: t(0x2e8),
        t2ec: t(0x2ec),
        t318: t(0x318),
        t338: t(0x338),
        t33c: t(0x33c),
        t340: t(0x340),
        t5a4: read(tyre + 0x5a4),
        e158: e(0x158),
        e290: e(0x290),
        e2a0: e(0x2a0),
        e2b0: e(0x2b0),
        e5b0: e(0x5b0),
        e5c0: e(0x5c0),
        e660: e(0x660),
        e690: e(0x690),
        e6b0: e(0x6b0),
        e200c: e(0x200c),
    };
    tally(|t| {
        if t.slots.is_empty() {
            let acs = |slot: usize| read::<usize>(dll + slot).wrapping_sub(crate::ACS_BASE.load(std::sync::atomic::Ordering::Relaxed)) + 0x1_4000_0000;
            // CSP's trampolines: the hooked function's first instruction(s), then `jmp [rip]` to the rest
            let code = |slot: usize| {
                let at = read::<usize>(dll + slot);
                let jmp = (0..16).find(|&k| read::<[u8; 6]>(at + k) == [0xff, 0x25, 0, 0, 0, 0]).unwrap_or(0);
                format!("acs {:#x}", read::<usize>(at + jmp + 6).wrapping_sub(jmp).wrapping_sub(crate::ACS_BASE.load(std::sync::atomic::Ordering::Relaxed)) + 0x1_4000_0000)
            };
            t.slots = format!("curve slots +0x27f8cc8 -> {:#x} ({}), +0x27f8cb0 -> {:#x} ({})", acs(0x27f_8cc8), code(0x27f_8cc8), acs(0x27f_8cb0), code(0x27f_8cb0));
        }
    });
    OPEN.with(|o| *o.borrow_mut() = Some(Open { tyre, car, ext, input, state, force: None }));
    crate::arm_return(read::<usize>(read::<usize>(context + 0x98)), 'W');
}

/// `H`: the hub's and getCorrectedD's answers, the force call
pub unsafe fn inside(context: usize, rva: usize) {
    let (rsp, rbp) = (read::<usize>(context + 0x98), read::<usize>(context + 0xa0));
    let [rdx, r8] = [0x88, 0xb8].map(|o| read::<usize>(context + o));
    OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let Some(open) = o.as_mut() else { return };
        let bits = |a: usize| read::<[u32; 3]>(a);
        match rva {
            0x6a_7280 => open.input.frame = read(rbp + 0xd0 - 0x130),
            0x6a_7750 => open.input.corrected_d = read(context + 0x1a0),
            0x6a_7c15 => open.input.velocity = read(rsp + 0x1d0 - 0x170),
            0x6a_8006 => open.force = Some((bits(rdx), Route::Cosmic, [0; 3])),
            0x6a_8123 => open.force = Some((bits(rdx), Route::Torque, bits(r8))),
            _ => open.force = Some((bits(rdx), Route::Plain, [0; 3])),
        }
    });
}

/// `W`: the return; the port on the same inputs
pub unsafe fn leave(step: usize) {
    let Some(open) = OPEN.with(|o| o.borrow_mut().take()) else { return };
    for (at, v, wide) in RESTORE.lock().unwrap().drain(..).rev() {
        if wide {
            put(at, v);
        } else {
            put(at, v as u32);
        }
    }
    let port = crate::rate::PORT.lock().unwrap();
    let pair = if open.ext == 0 {
        None
    } else {
        let Some((extended, compounds)) = port.as_ref() else {
            tally(|t| {
                t.wrong += 1;
                if t.lines.is_empty() {
                    t.lines.push("  FAILED: no loaders' port to compare with: set CSP_ORACLE_EXT=<absolute path>".into());
                }
            });
            return;
        };
        let index = (read::<usize>(open.ext + 0x20) - read::<usize>(open.ext + 0x8)) / 0x5f8;
        Some((extended, &compounds[index]))
    };
    let (i, w) = (&open.input, open.input.wheel);
    let mut s = open.state;
    let out = contact(pair, i, &mut s);
    let (tyre, ext) = (open.tyre, open.ext);
    let mut pairs: Vec<(&str, u32, u32)> = vec![
        ("t+0x50", read(tyre + 0x50), s.t50.to_bits()),
        ("t+0x2e8", read(tyre + 0x2e8), s.t2e8.to_bits()),
        ("t+0x2ec", read(tyre + 0x2ec), s.t2ec.to_bits()),
        ("t+0x318", read(tyre + 0x318), s.t318.to_bits()),
        ("t+0x338", read(tyre + 0x338), s.t338.to_bits()),
        ("t+0x33c", read(tyre + 0x33c), s.t33c.to_bits()),
        ("t+0x340", read(tyre + 0x340), s.t340.to_bits()),
        ("t+0x5a4", read(tyre + 0x5a4), s.t5a4),
    ];
    if ext != 0 {
        let e = |o: usize| read::<u32>(ext + o + 4 * w);
        pairs.extend([
            ("e+0x158", e(0x158), s.e158.to_bits()),
            ("e+0x290", e(0x290), s.e290.to_bits()),
            ("e+0x2a0", e(0x2a0), s.e2a0.to_bits()),
            ("e+0x2b0", e(0x2b0), s.e2b0.to_bits()),
            ("e+0x5b0", e(0x5b0), s.e5b0.to_bits()),
            ("e+0x5c0", e(0x5c0), s.e5c0.to_bits()),
            ("e+0x660", e(0x660), s.e660.to_bits()),
            ("e+0x690", e(0x690), s.e690.to_bits()),
            ("e+0x6b0", e(0x6b0), s.e6b0.to_bits()),
            ("e+0x200c", e(0x200c), s.e200c.to_bits()),
        ]);
        if let Some(ring) = out.ring {
            let at = ext + 0x80c + 4 * ((w << 7) + (read::<u32>(ext + 0x2040) & 0x7f) as usize);
            pairs.push(("e+0x80c ring", read(at), ring.to_bits()));
        }
    }
    let mut bad: Vec<String> = pairs.iter().filter(|(_, g, p)| g != p).map(|(n, g, p)| format!("{n} {g:#x}/{p:#x}")).collect();
    let mine = out.force.map(|(f, r, t)| (f.map(f32::to_bits), r, t.map(f32::to_bits)));
    if mine != open.force {
        bad.push(format!("force {:?}/{mine:?}", open.force));
    }
    if out.cleared {
        let zero = [0x618usize, 0x61c, 0x604, 0x608, 0x5b4, 0x308, 0x300, 0x304, 0x314, 0x2f4, 0x2f8].iter().all(|&o| read::<u32>(tyre + o) == 0);
        if !zero {
            bad.push("cleared slip fields not zero".into());
        }
    }
    tally(|t| {
        t.checks += 1;
        t.steps = t.steps.max(step + 1);
        let c = pair.map(|(e, c)| (e.flags, f32::from_le_bytes(c.bytes[0x5c0 + 4 * (w / 2)..][..4].try_into().unwrap())));
        let seen = [
            ext == 0,
            out.force.is_some(),
            out.cleared,
            c.is_some_and(|(f, _)| f[7]),
            ext != 0 && i.curve.values.is_empty(),
            c.is_some_and(|(_, g)| g > 0.0) && out.force.is_some(),
            ext != 0 && i.curve.values.is_empty(),
            ext != 0 && !i.curve.values.is_empty(),
            i.external.is_some(),
            c.is_some_and(|(f, _)| f[0]) && out.ring.is_some(),
            i.object.is_some(),
            open.force.is_some_and(|f| f.1 == Route::Plain),
            open.force.is_some_and(|f| f.1 == Route::Torque),
            open.force.is_some_and(|f| f.1 == Route::Cosmic),
        ];
        seen.iter().enumerate().for_each(|(k, &s)| t.seen[k] += s as usize);
        if !bad.is_empty() {
            t.wrong += 1;
            if t.lines.len() < 8 {
                t.lines.push(format!("  step {step} wheel {w} car {:#x}: {} (CSP/port)", open.car, bad.join(" ")));
            }
        }
    });
}

pub fn finish() -> String {
    let guard = TALLY.lock().unwrap();
    let Some(t) = guard.as_ref() else {
        return if crate::never_ran('A') {
            "tyre_contact (+0x6a7190): FAILED, armed and never ran\n".to_string()
        } else {
            String::new()
        };
    };
    let s = t.seen;
    let mut out = format!(
        "tyre_contact (+0x6a7190): {} wheel steps over {} steps, {} differ from the port's tyre_contact; {} below VERSION 10\n  without extension {}, contact {}, cleared {}, slip flag {}, power-law curve {}, damper rk4 {}, curve table {}, external {}, new roll radius {}, object {}, plain {}, torque {}, cosmic {}; {}\n",
        t.checks, t.steps, t.wrong, t.old, s[0], s[1], s[2], s[3], s[6], s[5], s[7], s[8], s[9], s[10], s[11], s[12], s[13], t.slots
    );
    t.lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    out
}
