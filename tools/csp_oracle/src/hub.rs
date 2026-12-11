// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 30: break kind `+` on +0x118a080 (the getHubWorldMatrix hook, csp::hub_camber):
//! at the entry the port's camber, at +0x118a13d (the call to acs's original, rcx kept) the camber
//! CSP put at suspension +0x18; calls that jump straight to acs's are counted.

use crate::read;
use rustyac_physics::csp::core_body::vector_to_world;
use rustyac_physics::csp::hub_camber::hub_camber;
use rustyac_physics::vecmath::Vec3f;
use std::cell::Cell;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

thread_local!(static PORT: Cell<Option<(usize, f32)>> = const { Cell::new(None) });
// a forced block's slot (extension +0x1b8) to clear again at the call
thread_local!(static FORCED: Cell<usize> = const { Cell::new(0) });

/// CSP_ORACLE_HUB_DEG=x: a block (zeros, x at +0x1734 for four wheels) for cars without one, put at
/// the extension's +0x1b8 for the hook's read only, the camber path no installed car takes
fn forced_block() -> Option<usize> {
    static BLOCK: Mutex<usize> = Mutex::new(0);
    let x = std::env::var("CSP_ORACLE_HUB_DEG").ok()?.parse::<f32>().ok()?;
    let mut b = BLOCK.lock().unwrap();
    if *b == 0 {
        let mut v = vec![0u8; 0x1800].into_boxed_slice();
        for k in 0..4 {
            v[0x1734 + 4 * k..0x1738 + 4 * k].copy_from_slice(&x.to_le_bytes());
        }
        *b = Box::leak(v).as_ptr() as usize;
    }
    Some(*b)
}

/// calls, reached acs's call, differ, offset not zero, the port's "through", flag 1, block found
static TALLY: Mutex<Option<([usize; 7], Vec<String>)>> = Mutex::new(None);

pub unsafe fn enter(context: usize) {
    let s = read::<usize>(context + 0x80);
    let dll = crate::DLL_BASE.load(Ordering::Relaxed);
    let car = read::<usize>(s + 0x58);
    let index = if car == 0 { u32::MAX } else { read::<u32>(car + 0x3e9c) };
    let g = read::<usize>(dll + 0x281_7d90);
    let e = if g != 0 && read::<u8>(dll + 0x26b_ad10) != 0 {
        read::<usize>(g + 0xe0)
    } else {
        let (a, b) = (read::<usize>(dll + 0x282_13f0), read::<usize>(dll + 0x282_13f8));
        if index as usize >= b.wrapping_sub(a) >> 3 { 0 } else { read(a + 8 * index as usize) }
    };
    let mut block = if e == 0 { 0 } else { read::<usize>(e + 0x1b8) };
    if let (0, true, true, Some(b)) = (block, e != 0, read::<u8>(s + 0x36) == 1, forced_block()) {
        ((e + 0x1b8) as *mut usize).write_unaligned(b);
        FORCED.set(e + 0x1b8);
        block = b;
    }
    let offset = (block != 0).then(|| read::<f32>(block + 0x1734 + 4 * read::<i32>(s + 0x1c8) as isize as usize));
    let flag = read::<u8>(s + 0x36);
    PORT.set(Some((s, hub_camber(flag, offset, read(s + 0x18)))));
    let mut t = TALLY.lock().unwrap();
    let t = t.get_or_insert_with(Default::default);
    t.0[0] += 1;
    if flag == 1 && offset.is_some_and(|o| o != 0.0) {
        t.0[3] += 1;
    }
    t.0[4] += (flag == 1 && offset.is_some()) as usize;
    t.0[5] += (flag == 1) as usize;
    t.0[6] += offset.is_some() as usize;
}

pub unsafe fn at_call(context: usize, step: usize) {
    if FORCED.get() != 0 {
        (FORCED.get() as *mut usize).write_unaligned(0);
        FORCED.set(0);
    }
    let Some((s, port)) = PORT.take() else { return };
    let rcx = read::<usize>(context + 0x80);
    let csp = read::<f32>(s + 0x18);
    let mut t = TALLY.lock().unwrap();
    let t = t.get_or_insert_with(Default::default);
    t.0[1] += 1;
    if rcx != s || csp.to_bits() != port.to_bits() {
        t.0[2] += 1;
        if t.1.len() < 8 {
            t.1.push(format!("  step {step} hub camber: CSP {csp}, port {port}"));
        }
    }
}

/// +0x934f90 (R v) at the entry: the port's answer; at the return (rax = the out pointer) CSP's
type OpenVec = (usize, usize, [f32; 3]);
static VEC: Mutex<(Vec<OpenVec>, [usize; 2], Vec<String>)> = Mutex::new((Vec::new(), [0; 2], Vec::new()));

pub unsafe fn enter_vec(context: usize) {
    let [rcx, rdx, r8, rsp] = [0x80, 0x88, 0xb8, 0x98].map(|o| read::<usize>(context + o));
    let r: [f64; 12] = read(read::<usize>(rcx + 0x48) + 0x158);
    let v: [f32; 3] = read(r8);
    let p = vector_to_world(&r, &Vec3f::new(v[0], v[1], v[2]));
    let ret = read::<usize>(rsp);
    VEC.lock().unwrap().0.push((ret, rdx, [p.x, p.y, p.z]));
    crate::arm_return(ret, '+');
}

/// a return of +0x934f90's: true when it was one
pub unsafe fn leave_vec(step: usize, at: usize) -> bool {
    let mut g = VEC.lock().unwrap();
    let Some(k) = g.0.iter().rposition(|e| e.0 == at) else { return false };
    let (_, out, p) = g.0.remove(k);
    let csp: [f32; 3] = read(out);
    g.1[0] += 1;
    if csp.map(f32::to_bits) != p.map(f32::to_bits) {
        g.1[1] += 1;
        if g.2.len() < 8 {
            g.2.push(format!("  step {step} vector to world: CSP {csp:?}, port {p:?}"));
        }
    }
    true
}

pub fn finish() -> String {
    let vec = {
        let g = VEC.lock().unwrap();
        if g.1[0] > 0 {
            let mut o = format!("vector to world (+0x934f90): {} calls {} differ\n", g.1[0], g.1[1]);
            g.2.iter().for_each(|l| o.push_str(&format!("{l}\n")));
            o
        } else if crate::never_ran_at('+', &[0x93_4f90]) {
            "vector to world (+0x934f90): FAILED, armed and never ran\n".to_string()
        } else {
            String::new()
        }
    };
    vec + &camber_finish()
}

fn camber_finish() -> String {
    let Some((n, lines)) = TALLY.lock().unwrap().take() else {
        return if crate::never_ran_at('+', &[0x118_a080]) { "hub camber (+0x118a080): FAILED, armed and never ran\n".to_string() } else { String::new() };
    };
    // the port's "through" against CSP's: every call through the camber reached +0x118a13d
    let wrong = n[2] + n[4].abs_diff(n[1]);
    let mut out = format!("hub camber (+0x118a080): {} calls, {} through the camber (port {}), {} differ; offset not zero {}, flag 1 {}, block {}\n", n[0], n[1], n[4], wrong, n[3], n[5], n[6]);
    lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    out
}
