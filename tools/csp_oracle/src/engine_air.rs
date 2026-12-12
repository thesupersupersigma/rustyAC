// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 35: break kind `+` on CSP's Engine::step detour (+0x5bdfa0), the engine's air.
//! At +0x5be163 the branch CSP takes (no record: acs's formula; record with +0x6cf: 1.1839; else
//! the law), at +0x5be1d6 the value it stores (xmm0) and the per-car multiplier (xmm6). Against the
//! port's choice (car/engine.rs: 1.1839 when csp_air and a turbo, the law when csp_air, acs's
//! formula otherwise) and, for the constant, 1.1839 x multiplier bit for bit. The law's value is
//! C4's proof (the `air` rows).

use crate::read;
use std::sync::Mutex;

/// the port's choice: None = no csp_air (a car without the extension), Some(turbo)
static PORT: Mutex<Option<bool>> = Mutex::new(None);
/// CSP's branch at +0x5be163 (0 formula, 1 constant, 2 law), per thread until the store
static BRANCH: Mutex<Vec<(u32, u8)>> = Mutex::new(Vec::new());
/// calls, branch differs, constant differs, multiplier not 1, per branch counts, first lines
static TALLY: Mutex<([usize; 7], Vec<String>)> = Mutex::new(([0; 7], Vec::new()));

pub fn set_port(turbo: bool) {
    *PORT.lock().unwrap() = Some(turbo);
}

pub unsafe fn branch(context: usize, thread: u32) {
    let r15 = read::<usize>(context + 0xf0);
    let holder = if r15 == 0 { 0 } else { read::<usize>(r15 + 0x228) };
    let b = if holder == 0 { 0 } else if read::<u8>(read::<usize>(holder) + 0x6cf) != 0 { 1 } else { 2 };
    let mut g = BRANCH.lock().unwrap();
    g.retain(|&(t, _)| t != thread);
    g.push((thread, b));
}

pub unsafe fn store(context: usize, step: usize, thread: u32) {
    let Some(b) = BRANCH.lock().unwrap().iter().find(|&&(t, _)| t == thread).map(|&(_, b)| b) else { return };
    let (value, mult) = (read::<f32>(context + 0x1a0), read::<f32>(context + 0x200));
    let port = match *PORT.lock().unwrap() {
        None => 0,
        Some(true) => 1,
        Some(false) => 2,
    };
    let mut g = TALLY.lock().unwrap();
    let (n, lines) = &mut *g;
    n[0] += 1;
    n[4 + b as usize] += 1;
    let branch_differs = b != port;
    let const_differs = b == 1 && value.to_bits() != (1.1839f32 * mult).to_bits();
    n[1] += branch_differs as usize;
    n[2] += const_differs as usize;
    n[3] += (mult != 1.0) as usize;
    if (branch_differs || const_differs) && lines.len() < 8 {
        lines.push(format!("  step {step}: CSP branch {b} (0 formula, 1 constant, 2 law), port {port}, stored {value:e} ({:#010x}), multiplier {mult:e}", value.to_bits()));
    }
}

pub fn finish() -> String {
    let (n, lines) = std::mem::take(&mut *TALLY.lock().unwrap());
    if n[0] == 0 {
        return if crate::never_ran_at('+', &[0x5b_e163, 0x5b_e1d6]) { "engine air (+0x5bdfa0): FAILED, armed and never ran\n".to_string() } else { String::new() };
    }
    let mut out = format!(
        "engine air (+0x5bdfa0): {} calls ({} formula, {} constant, {} law), branch {} differ, constant {} differ, multiplier not 1 {}\n",
        n[0], n[4], n[5], n[6], n[1], n[2], n[3]
    );
    lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    out
}
