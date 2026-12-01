// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 3: break kind `F` at +0x6a0cda, +0x6a0fba and +0x6a1438 of the tyre step: the
//! start of the block after the radial-rate block (row 2), the hub nudge's call and the start of
//! the ray grid. At the start the oracle reads the block's inputs (Tyre in r15, car extension in
//! r12, dt at rsp+0x60, a swapped hub in r13); at the call it keeps the nudge; at the end the port's
//! `tyre_frame::frame` runs on them (with the hub matrix acs wrote at rbp+0x5e0) and the Tyre's,
//! the object's and the step's locals are compared bit for bit. Branches that never ran are named.
//! CSP_ORACLE_FRAME_FORCE=<step,...> forces the gates no car opened at those steps (infinite wheel
//! speed, the reset, the nudge's car flag, stand-in objects at e+0x308 / e+0x310) and puts the
//! extension's back at the end break.

use crate::read;
use rustyac_physics::csp::tyre_frame::{frame, FrameIn};
use std::sync::Mutex;

#[derive(Clone, Copy)]
struct Open {
    tyre: usize,
    input: FrameIn,
    t378: u32,
    nudge: Option<[f32; 3]>,
}
static OPEN: Mutex<Vec<Open>> = Mutex::new(Vec::new());
/// (address, old value) to put back at the end break
static SAVED: Mutex<Vec<(usize, u64)>> = Mutex::new(Vec::new());
/// the stand-ins for e+0x308 (byte +8 set) and e+0x310 (+8 set, +0x4a8 loads, +0x518 vectors)
static mut STAND_IN: [[u8; 0x600]; 2] = [[0; 0x600]; 2];

unsafe fn force(tyre: usize, e: usize, w: usize) {
    let mut saved = SAVED.lock().unwrap();
    let mut put = |at: usize, v: u64| {
        saved.push((at, read::<u64>(at)));
        (at as *mut u64).write_unaligned(v);
    };
    let [off, extra] = (&raw mut STAND_IN).as_mut().unwrap().each_mut().map(|b| b.as_mut_ptr() as usize);
    *((off + 8) as *mut u8) = 1;
    *((extra + 8) as *mut u8) = 1;
    *((extra + 0x4a8 + 4 * w) as *mut f32) = 0.25 * (w + 1) as f32;
    for (k, v) in [0.1 * w as f32, 0.95, -0.2].into_iter().enumerate() {
        *((extra + 0x518 + 12 * w + 4 * k) as *mut f32) = v;
    }
    put(e + 0x308, off as u64);
    put(e + 0x310, extra as u64);
    // e+0xc0 -inf and the timer (e+0xc4) 0: the reset runs
    put(e + 0xc0, f32::NEG_INFINITY.to_bits() as u64);
    let car = read::<usize>(tyre + 0x640);
    if car != 0 {
        let old = read::<u64>(car + 0x3d10);
        put(car + 0x3d10, (old & !0xffff_ffff) | 1);
    }
    *((tyre + 0x2fc) as *mut f32) = f32::INFINITY;
    *((tyre + 0x30c) as *mut u8) = 0;
}

fn forced(step: usize) -> bool {
    std::env::var("CSP_ORACLE_FRAME_FORCE").is_ok_and(|v| v.split(',').any(|s| s.trim().parse() == Ok(step)))
}
const BRANCHES: [&str; 11] = ["timer", "reset", "scale", "scale o+0x238", "guard", "nudge", "grid", "grid doubled", "wheel off", "extra", "extra dir"];
struct Tally {
    checks: usize,
    wrong: usize,
    steps: usize,
    hits: [usize; 11],
    lines: Vec<String>,
}
static TALLY: Mutex<Tally> = Mutex::new(Tally { checks: 0, wrong: 0, steps: 0, hits: [0; 11], lines: Vec::new() });

pub unsafe fn start(context: usize, dll: usize, step: usize) {
    let (tyre, e, rsp, r13) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xd8), read::<usize>(context + 0x98), read::<usize>(context + 0xe0));
    let obj = read::<usize>(e + 0x210);
    if obj == 0 {
        return;
    }
    let w = read::<i32>(tyre + 0x628) as usize;
    if forced(step) {
        force(tyre, e, w);
    }
    let t = |at: usize| read::<f32>(tyre + at);
    let (timer, limits) = (read::<f32>(e + 0xc4), read::<usize>(e + 0x320));
    let (eb0, global) = (read::<i32>(e + 0xb0), read::<u8>(dll + 0x274_6f90) != 0);
    let car = read::<usize>(tyre + 0x640);
    let (off, extra) = (read::<usize>(e + 0x308), read::<usize>(e + 0x310));
    let input = FrameIn {
        wheel: w,
        dt: read::<f32>(rsp + 0x60),
        timer,
        ebc: read::<f32>(e + 0xbc),
        ec0: read::<f32>(e + 0xc0),
        ec8: read::<f32>(e + 0xc8),
        // read only on the path that reads them
        limit: if timer > 0.0 { 0.0 } else { read::<f32>(limits + 0xd94 + 4 * w) },
        level: if timer > 0.0 { 0.0 } else { read::<f32>(limits + 0xa60 + 4 * w) },
        t350: read::<f64>(tyre + 0x350),
        t678: read::<u32>(tyre + 0x678),
        t54: t(0x54),
        t67c: t(0x67c),
        t680: t(0x680),
        t20: t(0x20),
        t448: t(0x448),
        t2fc: t(0x2fc),
        t0: [t(0), t(4), t(8)],
        hub: [0.0; 16],
        t30c: read::<u8>(tyre + 0x30c),
        swapped: r13 != 0,
        car3d10: (car != 0).then(|| read::<i32>(car + 0x3d10)),
        scale_on: read::<u8>(read::<usize>(obj) + 0xb6) != 0,
        o238: read::<i32>(obj + 0x238),
        eb0,
        global,
        n: read::<i32>(obj + 0x74c),
        m: read::<i32>(obj + 0x750),
        angle: read::<f32>(obj + 0x754),
        o7a8: read::<u8>(obj + 0x7a8),
        speed: if eb0 == 0 && !global { read::<f32>(read::<usize>(e + 0x318) + 0x3e90) } else { 0.0 },
        wheel_off: off != 0 && read::<u8>(off + 8) != 0,
        load: read::<f32>(obj + 0x2220 + 4 * w),
        held: read::<f32>(obj + 0x2230 + 4 * w),
        extra: (extra != 0 && read::<u8>(extra + 8) != 0).then(|| {
            (read::<f32>(extra + 0x4a8 + 4 * w), [0, 4, 8].map(|k| read::<f32>(extra + 0x518 + 12 * w + k)))
        }),
        shift: read::<u8>(dll + 0x280_3214) != 0,
    };
    let mut open = OPEN.lock().unwrap();
    open.retain(|o| o.tyre != tyre);
    open.push(Open { tyre, input, t378: read::<u32>(tyre + 0x378), nudge: None });
}

pub unsafe fn nudge(context: usize) {
    let (tyre, rdx) = (read::<usize>(context + 0xf0), read::<usize>(context + 0x88));
    if let Some(o) = OPEN.lock().unwrap().iter_mut().find(|o| o.tyre == tyre) {
        o.nudge = Some([0, 4, 8].map(|k| read::<f32>(rdx + k)));
    }
}

pub unsafe fn end(context: usize, step: usize) {
    let (tyre, rbp, e) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xa0), read::<usize>(rbp_ext(context)));
    let Some(mut o) = OPEN.lock().unwrap().iter().find(|o| o.tyre == tyre).copied() else { return };
    o.input.hub = std::array::from_fn(|k| read::<f32>(rbp + 0x5e0 + 4 * k));
    let (i, out) = (o.input, frame(&o.input));
    let (obj, w) = (read::<usize>(e + 0x210), i.wheel);
    let f = |a: usize| read::<u32>(a);
    let bits = |x: f32| x.to_bits();
    let mut pairs: Vec<(String, u32, u32)> = vec![
        ("e+0xc4".into(), f(e + 0xc4), bits(out.timer)),
        ("t+0x378".into(), f(tyre + 0x378), if out.reset { 0 } else { o.t378 }),
        ("t+0x6c".into(), f(tyre + 0x6c), out.t6c),
        ("t+0x67c".into(), f(tyre + 0x67c), bits(out.t67c)),
        ("t+0x680".into(), f(tyre + 0x680), bits(out.t680)),
        ("t+0x20".into(), f(tyre + 0x20), bits(out.t20)),
        ("t+0x448".into(), f(tyre + 0x448), bits(out.t448)),
        ("t+0x2fc".into(), f(tyre + 0x2fc), bits(out.t2fc)),
        ("n".into(), f(rbp - 0x10), out.n as u32),
        ("m".into(), f(rbp - 0x6c), out.m as u32),
        ("mode".into(), read::<u8>(rbp - 0x6e) as u32, out.mode as u32),
        ("load".into(), f(rbp + 0x38), bits(out.load)),
        ("held".into(), f(rbp + 0x218), bits(out.held)),
        ("o+0x2240".into(), f(obj + 0x2240 + 4 * w), bits(out.sum)),
    ];
    for (k, at) in [0x2e8, 0x300, 0x304, 0x308, 0x310, 0x32c, 0x334, 0x410, 0x414].into_iter().enumerate() {
        pairs.push((format!("t+{at:#x}#{k}"), f(tyre + at), 0));
    }
    pairs.push(("o+0x2220".into(), f(obj + 0x2220 + 4 * w), 0));
    pairs.push(("o+0x2230".into(), f(obj + 0x2230 + 4 * w), 0));
    for k in 0..16 {
        pairs.push((format!("t+{:#x}", 0x3a8 + 4 * k), f(tyre + 0x3a8 + 4 * k), bits(out.t3a8[k])));
    }
    for k in 0..3 {
        pairs.push((format!("t+{:#x}", 0x5f8 + 4 * k), f(tyre + 0x5f8 + 4 * k), bits(out.t5f8[k])));
        pairs.push((format!("dir{k}"), f(rbp + 0x98 + 4 * k), bits(out.dir[k])));
    }
    let nudge_ok = o.nudge.map(|v| v.map(bits)) == out.nudge.map(|v| v.map(bits));
    let hit = [
        i.timer > 0.0,
        out.reset,
        i.scale_on,
        i.scale_on && i.o238 < 1,
        out.guard,
        out.nudge.is_some(),
        i.eb0 == 0 && !i.global,
        out.m != i.m && out.m != 0,
        i.eb0 == 0 && !i.global && w != 0 && i.wheel_off,
        i.extra.is_some(),
        i.extra.is_some_and(|(_, v)| !(v[1] == 0.0 || v[1].is_nan())),
    ];
    let mut t = TALLY.lock().unwrap();
    t.checks += 1;
    t.steps = t.steps.max(step + 1);
    hit.iter().enumerate().for_each(|(k, &h)| t.hits[k] += h as usize);
    let mut bad: Vec<String> = pairs.iter().filter(|(_, g, p)| g != p).map(|(n, g, p)| format!("{n} {g:#x}/{p:#x}")).collect();
    if !nudge_ok {
        bad.push(format!("nudge {:?}/{:?}", o.nudge, out.nudge));
    }
    if !bad.is_empty() {
        t.wrong += 1;
        if t.lines.len() < 8 {
            t.lines.push(format!("  step {step} wheel {w}: {} (CSP/port)", bad.join(" ")));
        }
    }
    for (at, old) in SAVED.lock().unwrap().drain(..).rev() {
        (at as *mut u64).write_unaligned(old);
    }
}

/// The car extension: r12 is reused by then, the step keeps it at rbp-0x60.
unsafe fn rbp_ext(context: usize) -> usize {
    read::<usize>(context + 0xa0) - 0x60
}

pub fn finish() -> String {
    let t = TALLY.lock().unwrap();
    if t.checks == 0 {
        return if crate::never_ran('F') {
            "tyre_frame (+0x6a0cda..+0x6a1438): FAILED, armed and never ran (CSP_ORACLE_RECORD=0, a car without a record, or no CSP_ORACLE_LOADER=use)\n".to_string()
        } else {
            String::new()
        };
    }
    let mut s = format!("tyre_frame (+0x6a0cda..+0x6a1438): {} wheel steps over {} steps, {} differ from the port's tyre_frame\n", t.checks, t.steps, t.wrong);
    let ran: Vec<String> = BRANCHES.iter().zip(t.hits).map(|(n, h)| format!("{n} {h}")).collect();
    s.push_str(&format!("  branches: {}\n", ran.join(", ")));
    t.lines.iter().for_each(|l| s.push_str(&format!("{l}\n")));
    s
}
