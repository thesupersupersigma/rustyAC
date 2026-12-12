// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 36: break kind `&`, the tyre step's driver (`csp::tyre_driver`) joined piece by
//! piece. At +0x6a05f0 (r15 the Tyre, dt at rsp+0x60) the oracle copies the game's car (its four
//! Tyres inside), record e, its object, the compound entries and their THERMAL_MODEL objects, the
//! filter and the PhysicsEngine onto a `Heap` at their own addresses; at the end break (`END`) of
//! piece `CSP_ORACLE_JOIN` (default 2) it runs the driver's pieces 1..= that one on the copy (with the
//! hub matrix acs gave the frame, rbp+0x5e0) and compares the driver's locals with the game's stack
//! and every copied byte with the game's memory, bit for bit.
//!
//! Resume 37: the car, its PhysicsEngine and the avatar are not the game's bytes but the builder's
//! (`record::link_car` / `put_car` from the car's fields and state, at the game's addresses, only the
//! four Tyres copied in), compared once with the game's (`BUILT`); the strict guard proves they hold
//! every byte the pieces read. `CSP_ORACLE_JOIN_SKIP=1` leaves piece `CSP_ORACLE_JOIN` out (the
//! driver stops one piece short) for the negative check: the steps the comparison then catches.

use crate::read;
use rustyac_physics::car_physics_state::{CarPhysicsState, GAME_SIZE};
use rustyac_physics::csp::heap::{Heap, Mem};
use rustyac_physics::csp::record::{self, CarFields, CarImages};
use rustyac_physics::csp::tyre_driver::{self, Env};
use std::sync::atomic::Ordering;
use std::sync::Mutex;

/// The end break of pieces 1, 2, ... (docs/csp/core.md "C5l Resume 36")
pub const END: [usize; 4] = [0x6a_0893, 0x6a_0cd7, 0x6a_1438, 0x6a_14c0];

/// the Tyre, the copy, the copied blocks, record e, dt, the road temperature and CSP's three switches
type Open = (usize, Heap, Vec<(usize, usize)>, usize, f32, f32, [bool; 3]);
static OPEN: Mutex<Vec<Open>> = Mutex::new(Vec::new());
#[derive(Default)]
struct Tally {
    checks: usize,
    wrong: usize,
    steps: usize,
    /// checks whose Tyre's angular velocity (t+0x2fc) at the entry changed since its last step
    moving: usize,
    last: Vec<(usize, u32)>,
    lines: Vec<String>,
    /// checks where a copied block differs; the first and last step with any difference
    memory: usize,
    caught: Option<(usize, usize)>,
}
static TALLY: Mutex<Option<Tally>> = Mutex::new(None);
/// the builder's comparison with the game's car blocks, once
static BUILT: Mutex<Option<String>> = Mutex::new(None);

fn skip() -> bool {
    std::env::var("CSP_ORACLE_JOIN_SKIP").is_ok_and(|v| v == "1")
}

/// The builder's car blocks over the game's copies, compared with them (the bytes it writes and
/// record e's four links), then the game's four Tyres put in.
unsafe fn build(h: &mut Heap, e: usize, c: &CarImages) {
    let sizes = [(c.car, 0x3ea0), (c.physics, 0x108), (c.avatar, 0x12a8)];
    for (at, n) in sizes {
        h.forget(at, n);
    }
    record::link_car(h, e, c);
    let f = CarFields {
        torque_mode_ex: read(c.car + 0x3d10),
        sleeping_frames: read(c.car + 0x3d94),
        frames_to_sleep: read(c.car + 0x3e28),
        last_steer_position: read(c.car + 0x3e34),
        speed: read(c.car + 0x3e90),
        index: read(c.car + 0x3e9c),
        allow_tyre_blankets: read::<u8>(c.physics + 0xb8) != 0,
        air_temperature: read(c.physics + 0x100),
    };
    let state = CarPhysicsState::from_game_bytes(std::slice::from_raw_parts((c.avatar + 0x268) as *const u8, GAME_SIZE)).expect("a state");
    record::put_car(h, c, &f, &state.to_game_bytes());
    let mut built = BUILT.lock().unwrap();
    if built.is_none() {
        let (mut counts, mut bad) = (Vec::new(), Vec::new());
        for (name, (at, n)) in ["car", "physics", "avatar"].into_iter().zip(sizes) {
            let (w, p, g) = (h.written(at), h.image(at), std::slice::from_raw_parts(at as *const u8, n));
            counts.push(format!("{name} {}", w[..n].iter().filter(|&&x| x).count()));
            bad.extend((0..n).filter(|&i| w[i] && p[i] != g[i]).take(6).map(|i| format!("{name}+{i:#x}")));
        }
        bad.extend((0x308..0x328).step_by(8).filter(|&at| h.ptr(e + at) != read::<usize>(e + at)).map(|at| format!("e+{at:#x}")));
        *built = Some(format!("car images (record::link_car / put_car at the game's addresses): bytes written {}, e links 4, differ {}\n", counts.join(", "), if bad.is_empty() { "none".into() } else { bad.join(" ") }));
    }
    for w in 0..4 {
        h.write(c.tyre(w), std::slice::from_raw_parts(c.tyre(w) as *const u8, 0x858));
    }
}

fn upto() -> usize {
    std::env::var("CSP_ORACLE_JOIN").ok().and_then(|v| v.parse().ok()).unwrap_or(2).clamp(1, END.len())
}

pub unsafe fn enter(context: usize) {
    let (t, rsp) = (read::<usize>(context + 0xf0), read::<usize>(context + 0x98));
    let dll = crate::DLL_BASE.load(Ordering::Relaxed);
    let car = read::<usize>(t + 0x640);
    let index = if car == 0 { -1 } else { read::<i32>(car + 0x3e9c) };
    let e = std::mem::transmute::<usize, extern "C" fn(i32) -> usize>(dll + 0xf2_f660)(index);
    let port = crate::rate::PORT.lock().unwrap();
    let (Some((_, compounds)), true, true) = (port.as_ref(), e != 0, car != 0) else { return };
    let mut h = Heap::default();
    let mut blocks = Vec::new();
    let mut copy = |h: &mut Heap, at: usize, n: usize| {
        if at != 0 && !blocks.iter().any(|&(a, _)| a == at) {
            h.copy(at, std::slice::from_raw_parts(at as *const u8, n));
            blocks.push((at, n));
        }
    };
    copy(&mut h, car, 0x3ea0);
    copy(&mut h, e, 0x6f0);
    let obj = read::<usize>(e + 0x210);
    copy(&mut h, obj, 0x22a8);
    let (base, end) = (read::<usize>(obj + 8), read::<usize>(obj + 0x10));
    copy(&mut h, base, end - base);
    for (k, c) in compounds.iter().enumerate().take((end - base) / 0x5f8) {
        for (w, th) in c.thermal.iter().enumerate() {
            copy(&mut h, read::<usize>(base + 0x5f8 * k + 0xe8 + 8 * w), th.bytes.len());
        }
    }
    copy(&mut h, read::<usize>(e + 0x1f8), 0x30);
    copy(&mut h, read::<usize>(car + 0x138), 0x108);
    // the frame's: CSP's CarAvatar (its CarPhysicsState at +0x268) and the two objects at e+0x308 / +0x310
    copy(&mut h, read::<usize>(e + 0x320), 0x12a8);
    copy(&mut h, read::<usize>(e + 0x308), 0x10);
    copy(&mut h, read::<usize>(e + 0x310), 0x548);
    let (physics, avatar) = (read::<usize>(car + 0x138), read::<usize>(e + 0x320));
    if physics != 0 && avatar != 0 {
        build(&mut h, e, &CarImages { car, physics, avatar });
    }
    let road = read::<f32>(read::<usize>(dll + 0x281_4e40) + 0x104);
    let rays = read::<u32>(dll + 0x280_31fc);
    let bytes = [read::<u8>(dll + 0x274_6f90) != 0, read::<u8>(dll + 0x280_3214) != 0, rays & 0xff == 0 || rays >> 24 != 2];
    let mut open = OPEN.lock().unwrap();
    open.retain(|o| o.0 != t);
    open.push((t, h, blocks, e, read::<f32>(rsp + 0x60), road, bytes));
}

pub unsafe fn end(context: usize, step: usize) {
    let t = read::<usize>(context + 0xf0);
    let Some((_, mut h, blocks, e, dt, road, [global, shift, grid])) = ({
        let mut open = OPEN.lock().unwrap();
        open.iter().position(|o| o.0 == t).map(|k| open.remove(k))
    }) else {
        return;
    };
    let rbp = read::<usize>(context + 0xa0);
    let k = upto();
    let port = crate::rate::PORT.lock().unwrap();
    let Some((extended, compounds)) = port.as_ref() else { return };
    let hub = std::array::from_fn(|i| read::<f32>(rbp + 0x5e0 + 4 * i));
    let spin = h.u32(t + 0x2fc);
    let l = tyre_driver::step(&mut h, &Env { extended, compounds, road, global, shift, hub, grid }, t, e, dt, k - skip() as usize);
    let mut bad = Vec::new();
    let stack: Vec<String> = l
        .stack(k)
        .into_iter()
        .filter(|&(at, width, v)| {
            let g = (rbp as isize + at) as usize;
            (if width == 1 { read::<u8>(g) as u32 } else { read::<u32>(g) }) != v
        })
        .map(|(at, _, v)| format!("rbp{at:+#x} {:#x}/{v:#x}", read::<u32>((rbp as isize + at) as usize)))
        .collect();
    // the grid's start is the only end break piece 4 has
    if k == 4 && l.path != tyre_driver::Path::Grid {
        bad.push(format!("path {:?}", l.path));
    }
    if !stack.is_empty() {
        bad.push(format!("locals (CSP/port) {}", stack.join(" ")));
    }
    let locals = bad.len();
    for (at, n) in blocks {
        let g = std::slice::from_raw_parts(at as *const u8, n);
        // the raw image: the builder's blocks hold bytes it never wrote (the guard is for the driver's reads)
        let p = &h.image(at)[..n];
        let diff: Vec<String> = (0..n).step_by(4).filter(|&i| g[i..(i + 4).min(n)] != p[i..(i + 4).min(n)]).take(6).map(|i| format!("+{i:#x}")).collect();
        if !diff.is_empty() {
            bad.push(format!("block {at:#x}: {}", diff.join(" ")));
        }
    }
    let mut g = TALLY.lock().unwrap();
    let tally = g.get_or_insert_with(Tally::default);
    tally.checks += 1;
    match tally.last.iter_mut().find(|l| l.0 == t) {
        Some(l) => {
            tally.moving += (l.1 != spin) as usize;
            l.1 = spin;
        }
        None => tally.last.push((t, spin)),
    }
    tally.steps = tally.steps.max(step + 1);
    tally.memory += (bad.len() > locals) as usize;
    if !bad.is_empty() {
        tally.caught = Some(tally.caught.map_or((step, step), |(a, _)| (a, step)));
        tally.wrong += 1;
        if tally.lines.len() < 8 {
            tally.lines.push(format!("  step {step} wheel {}: {}", read::<i32>(t + 0x628), bad.join("; ")));
        }
    }
}

pub fn finish() -> String {
    let g = TALLY.lock().unwrap();
    let built = BUILT.lock().unwrap().clone().unwrap_or_default();
    let Some(t) = g.as_ref() else {
        return if crate::never_ran('&') { "tyre step join: armed but never ran\n".into() } else { built };
    };
    let what = if skip() { format!("piece {} left out", upto()) } else { format!("pieces 1..={}", upto()) };
    let caught = t.caught.map_or(String::new(), |(a, b)| format!(" (memory in {}, steps {a}..={b})", t.memory));
    format!("{built}tyre step join ({what}): {} checks over {} steps (wheel speed changed in {}), {} differ{caught}\n{}", t.checks, t.steps, t.moving, t.wrong, t.lines.iter().map(|l| format!("{l}\n")).collect::<String>())
}
