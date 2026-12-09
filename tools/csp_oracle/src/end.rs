// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 22: break kind `X` on the record tyre step's glue after Post RC (+0x6a449e to
//! +0x6a511d, `csp::tyre_end`). At +0x6a449e (the contact test's `je`) the oracle reads the inputs;
//! G6's call is caught at +0x6a5045 (arm `8cae80D` too for the call itself); at +0x6a511d every write
//! is compared bit for bit with the port's. CSP_ORACLE_END=1 forces G6 every 16th step (see `force`).

use crate::read;
use rustyac_physics::csp::tyre_end::{debug_point, no_contact, CLEARED};
use rustyac_physics::csp::tyre_slip::SlipIn;
use std::sync::Mutex;

const POISON: u8 = 0xa5;

struct Open {
    tyre: usize,
    rbp: usize,
    g6: bool,
    forced: usize,
    debug: usize,
    /// the debug data's four points before
    points: [u32; 12],
    args: bool,
}
static OPEN: Mutex<Vec<(u32, Open)>> = Mutex::new(Vec::new());
const BRANCHES: [&str; 5] = ["G5", "G6", "G6 forced", "debug point", "no debug point"];
struct Tally {
    checks: usize,
    wrong: usize,
    hits: [usize; 5],
    lines: Vec<String>,
}
static TALLY: Mutex<Tally> = Mutex::new(Tally { checks: 0, wrong: 0, hits: [0; 5], lines: Vec::new() });

unsafe fn v3(at: usize) -> [f32; 3] {
    [read(at), read(at + 4), read(at + 8)]
}
fn bits(v: [f32; 3]) -> [u32; 3] {
    v.map(f32::to_bits)
}
unsafe fn points(debug: usize) -> [u32; 12] {
    std::array::from_fn(|k| read(debug + 0x2400 + 4 * k))
}

/// CSP_ORACLE_END=1: step % 16 = 1 forces G6 (ZF at the je)
fn force(step: usize) -> usize {
    if std::env::var_os("CSP_ORACLE_END").is_some() { step % 16 } else { 0 }
}

pub unsafe fn start(context: usize, dll: usize, step: usize, thread: u32) {
    let (tyre, rbp) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xa0));
    let flags = (context + 0x44) as *mut u32;
    let mut forced = force(step);
    if forced == 1 && *flags & 0x40 == 0 {
        *flags |= 0x40;
    } else {
        forced = 0;
    }
    // the je is taken with ZF: r12b (the contact) was 0
    let g6 = *flags & 0x40 != 0;
    if g6 {
        for (at, n) in CLEARED {
            std::ptr::write_bytes((tyre + at) as *mut u8, POISON, n);
        }
    }
    let debug = std::mem::transmute::<usize, extern "C" fn() -> usize>(dll + 0x72_d200)();
    OPEN.lock().unwrap().push((thread, Open { tyre, rbp, g6, forced, debug, points: points(debug), args: false }));
}

/// +0x6a5045: G6's call to +0x8cae80, its arguments against the port's
pub unsafe fn slip_call(context: usize, step: usize, thread: u32) {
    let mut v = OPEN.lock().unwrap();
    let Some((_, o)) = v.iter_mut().rev().find(|(t, _)| *t == thread) else { return };
    let (rsp, rbp, tyre) = (read::<usize>(context + 0x98), o.rbp, o.tyre);
    let nan = f32::from_bits(0x7fc0_1234);
    let wheel = read::<i32>(tyre + 0x628);
    let s = no_contact(SlipIn {
        wheel: wheel as usize,
        a3: nan,
        speed: nan,
        exponent: nan,
        slip: [0.0; 3],
        surface_off: false,
        count: 0,
        map_x: 0.0,
        layered: None,
        smooth: None,
    });
    let ext = read::<usize>(rbp - 0x60);
    let want = (read::<usize>(ext + 0x210), rbp + 0x18, s.a3.to_bits(), s.speed.to_bits(), s.exponent.to_bits(), wheel, read::<u32>(tyre + 0x4e8));
    let got = (read::<usize>(context + 0x80), read::<usize>(context + 0x88), read::<u32>(context + 0x1c0), read::<u32>(context + 0x1d0), read::<u32>(rsp + 0x28), read::<i32>(rsp + 0x30), read::<u32>(rsp + 0x20));
    o.args = true;
    if want != got {
        let mut t = TALLY.lock().unwrap();
        t.wrong += 1;
        if t.lines.len() < 20 {
            t.lines.push(format!("  step {step}: +0x8cae80's arguments: csp {got:x?} port {want:x?}"));
        }
    }
}

pub unsafe fn end(step: usize, thread: u32) {
    let o = {
        let mut v = OPEN.lock().unwrap();
        let Some(k) = v.iter().rposition(|(t, _)| *t == thread) else { return };
        v.remove(k).1
    };
    let tyre = o.tyre;
    let wheel = read::<i32>(tyre + 0x628);
    let point = debug_point(read::<i32>(tyre + 0x654), wheel);
    let mut want_points = o.points;
    if let Some(at) = point {
        let body = read::<usize>(read::<usize>(tyre + 0x640) + 0x118);
        let f: extern "C" fn(usize, *mut f32, *const f32) -> *mut f32 = std::mem::transmute(read::<usize>(read::<usize>(body) + 0x58));
        let mut r = [0f32; 3];
        let p = v3(tyre + 0x3f4);
        f(body, r.as_mut_ptr(), p.as_ptr());
        let k = (at - 0x2400) / 4;
        want_points[k..k + 3].copy_from_slice(&bits(r));
    }
    let cleared: Vec<u64> = CLEARED.iter().map(|&(at, n)| if n == 8 { read::<u64>(tyre + at) } else { read::<u32>(tyre + at) as u64 }).collect();
    let want = (want_points, if o.g6 { vec![0; 7] } else { cleared.clone() }, o.g6);
    let got = (points(o.debug), cleared, o.args);
    let mut t = TALLY.lock().unwrap();
    t.checks += 1;
    for (k, h) in [!o.g6, o.g6 && o.forced != 1, o.forced == 1, point.is_some(), point.is_none()].into_iter().enumerate() {
        t.hits[k] += h as usize;
    }
    if want != got {
        t.wrong += 1;
        if t.lines.len() < 20 {
            t.lines.push(format!("  step {step}: wheel {wheel} g6 {} forced {}: csp {got:x?} port {want:x?}", o.g6, o.forced));
        }
    }
}

pub fn finish() -> String {
    let t = TALLY.lock().unwrap();
    if t.checks == 0 {
        return if crate::never_ran('X') { "tyre end (+0x6a449e): FAILED, armed and never ran\n".to_string() } else { String::new() };
    }
    let mut s = format!("tyre end (+0x6a449e): {} calls, {} differ from the port's csp::tyre_end\n", t.checks, t.wrong);
    let ran: Vec<String> = BRANCHES.iter().zip(t.hits).map(|(n, h)| format!("{n} {h}")).collect();
    s.push_str(&format!("  branches: {}\n", ran.join(", ")));
    t.lines.iter().for_each(|l| s.push_str(&format!("{l}\n")));
    s
}
