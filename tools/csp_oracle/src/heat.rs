// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 30: break kind `+` on +0x6ae3f0 (addThermalInput's body, `csp::tyre_heat`): at
//! the entry the port runs on a copy of the model's patch inputs (+0x1c of each 40-byte patch); at
//! the return CSP's inputs are compared bit for bit.

use crate::read;
use rustyac_physics::csp::tyre_heat::{add_thermal_input, HeatIn};
use std::cell::RefCell;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

/// return address, the model, the port's inputs
type Open = (usize, usize, Vec<f32>);
thread_local!(static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) });

#[derive(Default)]
struct Tally {
    checks: usize,
    wrong: usize,
    steps: usize,
    /// calls with the model's own road code (+0xde) set
    coded: usize,
    lines: Vec<String>,
}
static TALLY: Mutex<Option<Tally>> = Mutex::new(None);

unsafe fn inputs(model: usize) -> Vec<f32> {
    let (a, b) = (read::<usize>(model + 8), read::<usize>(model + 0x10));
    (0..b.saturating_sub(a) / 40).map(|k| read::<f32>(a + 40 * k + 0x1c)).collect()
}

pub unsafe fn enter(context: usize) {
    let (model, rsp) = (read::<usize>(context + 0x80), read::<usize>(context + 0x98));
    let dll = crate::DLL_BASE.load(Ordering::Relaxed);
    // CSP_ORACLE_HEAT_CODE=n: the road code no installed car sets, written before both run
    if let Some(code) = std::env::var("CSP_ORACLE_HEAT_CODE").ok().and_then(|c| c.parse::<u16>().ok()) {
        ((model + 0xde) as *mut u16).write_unaligned(code);
    }
    let i = HeatIn {
        elements: read(model),
        stripes: read(model + 4),
        phase: read(model + 0x20),
        spread_k: read(model + 0xcc),
        car: read::<usize>(model + 0xd0) != 0,
        road_code: read(model + 0xde),
        road: read(read::<usize>(dll + 0x281_4e40) + 0x104),
        xpos: read(context + 0x1c0),
        pressure: read(context + 0x1d0),
        temp: read(rsp + 0x28),
    };
    let mut port = inputs(model);
    add_thermal_input(&i, &mut port);
    if i.road_code != 0 {
        TALLY.lock().unwrap().get_or_insert_with(Tally::default).coded += 1;
    }
    let ret = read::<usize>(rsp);
    OPEN.with(|o| o.borrow_mut().push((ret, model, port)));
    crate::arm_return(ret, '+');
}

pub unsafe fn leave(step: usize, at: usize) {
    let Some((_, model, port)) = OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let k = o.iter().rposition(|e| e.0 == at)?;
        Some(o.remove(k))
    }) else {
        return;
    };
    let csp = inputs(model);
    let mut g = TALLY.lock().unwrap();
    let g = g.get_or_insert_with(Tally::default);
    g.checks += 1;
    g.steps = g.steps.max(step + 1);
    if !csp.iter().map(|x| x.to_bits()).eq(port.iter().map(|x| x.to_bits())) {
        g.wrong += 1;
        if g.lines.len() < 8 {
            g.lines.push(format!("  step {step} heat: CSP {csp:?}, port {port:?}"));
        }
    }
}

pub fn finish() -> String {
    let Some(t) = TALLY.lock().unwrap().take() else {
        return if crate::never_ran('+') { "heat (+0x6ae3f0): FAILED, armed and never ran\n".to_string() } else { String::new() };
    };
    let mut out = format!("heat (+0x6ae3f0) over {} steps: {} calls {} differ; road code set {}\n", t.steps, t.checks, t.wrong, t.coded);
    t.lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    out
}
