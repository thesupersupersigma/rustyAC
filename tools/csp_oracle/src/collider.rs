// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 16: break kind `M` on CSP's `Car::updateColliderStatus` detour (+0x58dc00). At
//! +0x58dc23 (acs's original has returned, rdi the Car) the oracle reads the detour's inputs and
//! mesh 0's state; at +0x58df1d (the last slot call has returned) the port's `csp::collider::status`
//! runs on them and the counter (Car+0x3e2d), mesh 0's collide bits (geom +0x94) and d (mesh
//! object +40) and the body's grip bit (wrapper +159 bit 0) are compared with CSP's, bit for bit.
//! CSP_ORACLE_COLLIDER=1 forces, step by step in turn, the inputs no lap reaches (a wheel without
//! load, the wheels' heights and the counter around 30, a tipped body, the flags, no mesh contact);
//! the forced loads, heights, record value and flags are put back at the second break.

use crate::read;
use rustyac_physics::csp::collider::{status, In};
use std::sync::Mutex;

struct Open {
    car: usize,
    input: In,
    /// mesh 0's object (0 without a mesh) and its d before
    mesh: usize,
    d: f32,
    user: usize,
    saved: Vec<(usize, u64)>,
}
static OPEN: Mutex<Vec<(u32, Open)>> = Mutex::new(Vec::new());
const BRANCHES: [&str; 12] = ["no record", "unloaded", "rising", "rising 10", "falling 0", "falling 3", "falling 1", "soft", "up term wins", "clamp 255", "0xc off", "0xc on"];
struct Tally {
    checks: usize,
    wrong: usize,
    hits: [usize; 12],
    lines: Vec<String>,
}
static TALLY: Mutex<Tally> = Mutex::new(Tally { checks: 0, wrong: 0, hits: [0; 12], lines: Vec::new() });
/// a stand-in rules object (byte 1 set) while the 0x3e68 path is forced
static mut RULES: [u8; 16] = [0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// The car record the detour finds: the loading context's +0xe0 while cars load, else the list
/// +0x28213f0 at Car+0x3e9c.
unsafe fn record(dll: usize, car: usize) -> usize {
    let g = read::<usize>(dll + 0x281_7d90);
    if g != 0 && read::<u8>(dll + 0x26b_ad10) != 0 {
        return read::<usize>(g + 0xe0);
    }
    let (begin, end) = (read::<usize>(dll + 0x282_13f0), read::<usize>(dll + 0x282_13f8));
    let index = read::<u32>(car + 0x3e9c) as usize;
    if index < (end - begin) / 8 { read::<usize>(begin + 8 * index) } else { 0 }
}

/// Mesh 0's object of the body wrapper's list (+48, 16 bytes an entry), 0 without one.
unsafe fn mesh0(wrapper: usize) -> usize {
    let (begin, end) = (read::<usize>(wrapper + 48), read::<usize>(wrapper + 56));
    if end > begin { read::<usize>(begin) } else { 0 }
}

unsafe fn force(car: usize, rec: usize, dll: usize, step: usize, saved: &mut Vec<(usize, u64)>) {
    let mut put = |at: usize, v: u64, n: usize| {
        saved.push((at, read::<u64>(at)));
        std::ptr::copy_nonoverlapping(v.to_le_bytes().as_ptr(), at as *mut u8, n);
    };
    let gaps = |put: &mut dyn FnMut(usize, u64, usize), g: [u8; 4]| (0..4).for_each(|w| put(car + 0x10ca + 0x858 * w, g[w] as u64, 1));
    let counter = car + 0x3e2d;
    match step % 10 {
        1 => put(car + 0xea0 + 0x858 * 2, 0, 4),
        2 => {
            gaps(&mut put, [200; 4]);
            *(counter as *mut u8) = 25;
        }
        3 => {
            gaps(&mut put, [50, 50, 0, 0]);
            *(counter as *mut u8) = if step % 20 == 3 { 250 } else { 100 };
        }
        4 => {
            gaps(&mut put, [0; 4]);
            *(counter as *mut u8) = 40;
        }
        5 => {
            gaps(&mut put, [4, 4, 4, 20]);
            *(counter as *mut u8) = 31;
        }
        6 => {
            gaps(&mut put, [0, 20, 0, 20]);
            *(counter as *mut u8) = 29;
        }
        7 if rec != 0 => {
            gaps(&mut put, [200; 4]);
            put(rec + 0x4dc, 0.5f32.to_bits() as u64, 4);
            *(counter as *mut u8) = 30;
        }
        8 => {
            put(car + 0x3db4, (read::<u32>(car + 0x3db4) | 2) as u64, 4);
            gaps(&mut put, [200; 4]);
        }
        9 => {
            put(car + 0x3e68, 1, 1);
            put(dll + 0x281_76b0, (&raw const RULES) as usize as u64, 8);
            if step % 20 == 19 {
                put(car + 0x3db4, (read::<u32>(car + 0x3db4) | 0x200) as u64, 4);
            }
        }
        _ => {}
    }
}

pub unsafe fn start(context: usize, dll: usize, step: usize, thread: u32) {
    let car = read::<usize>(context + 0xb0);
    let rec = record(dll, car);
    let mut saved = Vec::new();
    if std::env::var_os("CSP_ORACLE_COLLIDER").is_some() {
        force(car, rec, dll, step, &mut saved);
    }
    let wrapper = read::<usize>(car + 0x118);
    let mesh = mesh0(wrapper);
    let rules = read::<usize>(dll + 0x281_76b0);
    let input = In {
        flags: read(car + 0x3db4),
        flag_3e68: read::<u8>(car + 0x3e68) != 0,
        rules: rules != 0 && read::<u8>(rules + 1) != 0,
        loads: std::array::from_fn(|w| read(car + 0xea0 + 0x858 * w)),
        gaps: std::array::from_fn(|w| read(car + 0x10ca + 0x858 * w)),
        counter: read(car + 0x3e2d),
        up: (rec != 0).then(|| read(rec + 0x4dc)),
        sooner: read::<u8>(dll + 0x280_320a) != 0,
        collide: if mesh != 0 { read(read::<usize>(mesh + 16) + 0x94) } else { 0 },
    };
    let d = if mesh != 0 { read(mesh + 40) } else { 0.0 };
    let open = Open { car, input, mesh, d, user: wrapper, saved };
    OPEN.lock().unwrap().push((thread, open));
}

pub unsafe fn end(step: usize, thread: u32) {
    let open = {
        let mut v = OPEN.lock().unwrap();
        let Some(k) = v.iter().rposition(|(t, _)| *t == thread) else { return };
        v.remove(k).1
    };
    let i = &open.input;
    let out = status(i);
    // what the port's calls leave: mesh 0's bits, its d, the counter, the grip bit
    let mut collide = out.collide.unwrap_or(i.collide);
    let mut d = open.d;
    if let Some(v) = out.soft {
        collide |= 1;
        d = v;
    }
    let want = (if open.mesh != 0 { collide } else { 0 }, if open.mesh != 0 { d.to_bits() } else { 0 }, out.counter.unwrap_or(i.counter), out.unloaded);
    let got = (
        if open.mesh != 0 { read::<u32>(read::<usize>(open.mesh + 16) + 0x94) } else { 0 },
        if open.mesh != 0 { read::<u32>(open.mesh + 40) } else { 0 },
        read::<u8>(open.car + 0x3e2d),
        read::<u8>(open.user + 159) & 1 != 0,
    );
    for &(at, v) in open.saved.iter().rev() {
        (at as *mut u64).write_unaligned(v);
    }
    let mut t = TALLY.lock().unwrap();
    t.checks += 1;
    let n = |k: u8| i.gaps.iter().filter(|&&g| g < k).count();
    let falling = n(3) >= 3 || ((i.gaps[0] <= 10 || i.gaps[1] <= 10) && (i.gaps[2] <= 10 || i.gaps[3] <= 10));
    let live = i.sooner && i.flags & 0x200 == 0 && i.up.is_some() && !out.unloaded;
    for (k, hit) in [
        i.sooner && i.flags & 0x200 == 0 && i.up.is_none(),
        out.unloaded,
        live && !falling,
        live && !falling && i.gaps.iter().filter(|&&g| g > 30).count() >= 2,
        live && falling && i.counter < 30,
        live && falling && i.counter >= 30 && n(3) >= 3,
        live && falling && i.counter >= 30 && n(3) < 3 && n(5) >= 3,
        out.soft.is_some_and(|d| d < 1.0),
        // the up term is the soft value (and not 0)
        live && out.soft.is_some_and(|s| s > 0.0 && i.up.is_some_and(|u| s == ((u - f32::from_bits(0x3f33_3333)) * f32::from_bits(0xc055_5556)).min(1.0))),
        out.counter == Some(255),
        i.flags & 2 != 0,
        i.flags & 2 == 0 && i.flag_3e68 && i.rules,
    ]
    .into_iter()
    .enumerate()
    {
        t.hits[k] += hit as usize;
    }
    if want != got {
        t.wrong += 1;
        if t.lines.len() < 20 {
            t.lines.push(format!("  step {step}: {i:?}: csp {got:x?} port {want:x?}"));
        }
    }
}

pub fn finish() -> String {
    let t = TALLY.lock().unwrap();
    if t.checks == 0 {
        return if crate::never_ran('M') { "collider (+0x58dc00): FAILED, armed and never ran\n".to_string() } else { String::new() };
    }
    let mut s = format!("collider (+0x58dc00): {} calls, {} differ from the port's csp::collider::status\n", t.checks, t.wrong);
    let ran: Vec<String> = BRANCHES.iter().zip(t.hits).map(|(n, h)| format!("{n} {h}")).collect();
    s.push_str(&format!("  branches: {}\n", ran.join(", ")));
    t.lines.iter().for_each(|l| s.push_str(&format!("{l}\n")));
    s
}
