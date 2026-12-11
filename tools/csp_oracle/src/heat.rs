// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 30: break kind `+` on +0x6ae3f0 (addThermalInput's body, `csp::tyre_heat`): at
//! the entry the port runs on a copy of the model's patch inputs (+0x1c of each 40-byte patch); at
//! the return CSP's inputs are compared bit for bit.

use crate::read;
use rustyac_physics::csp::tyre_heat::{add_thermal_input, cp_temp, HeatIn};
use std::cell::RefCell;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

/// return address, the model, the port's inputs (addThermalInput) or its temperature (getCurrentCPTemp, None: acs's)
type Open = (usize, usize, Result<Vec<f32>, Option<f32>>);
thread_local!(static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) });

#[derive(Default)]
struct Tally {
    checks: usize,
    wrong: usize,
    steps: usize,
    /// calls with the model's own road code (+0xde) set
    coded: usize,
    /// getCurrentCPTemp: calls, differ, CSP's branch
    cp: [usize; 3],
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
    OPEN.with(|o| o.borrow_mut().push((ret, model, Ok(port))));
    crate::arm_return(ret, '+');
}

unsafe fn vec<T: Copy>(at: usize, size: usize) -> Vec<T> {
    let (a, b) = (read::<usize>(at), read::<usize>(at + 8));
    (0..b.saturating_sub(a) / size).map(|k| read::<T>(a + size * k)).collect()
}

/// The car's extension entry the hooks look up (+0x2817d90's +0xe0 in a replay, else the table
/// +0x28213f0 by the model's u16 +0xdc).
unsafe fn ext(dll: usize, model: usize) -> usize {
    let g = read::<usize>(dll + 0x281_7d90);
    if g != 0 && read::<u8>(dll + 0x26b_ad10) != 0 {
        return read(g + 0xe0);
    }
    let (a, b) = (read::<usize>(dll + 0x282_13f0), read::<usize>(dll + 0x282_13f8));
    let k = read::<u16>(model + 0xdc) as usize;
    if k >= b.wrapping_sub(a) >> 3 { 0 } else { read(a + 8 * k) }
}

/// +0x6ad300 (getCurrentCPTemp's hook) at its entry.
pub unsafe fn enter_cp(context: usize) {
    let (model, rsp) = (read::<usize>(context + 0x80), read::<usize>(context + 0x98));
    let e = ext(crate::DLL_BASE.load(Ordering::Relaxed), model);
    let o = if e == 0 { 0 } else { read::<usize>(e + 0x210) };
    let port = if o == 0 {
        None
    } else {
        let w = read::<u8>(model + 0xc1) as usize;
        let triples = vec::<[i32; 3]>(o + 0x98 + 24 * w, 12);
        let weights = vec::<f32>(o + 0xf8 + 24 * w, 4);
        let thermal = read::<usize>(read::<usize>(o + 0x20) + 8 * w + 0xe8);
        let layers: Vec<f32> = if thermal == 0 { Vec::new() } else { (0..read::<u32>(thermal + 0xf0) as usize).map(|k| read::<f32>(read::<usize>(thermal + 0xe8) + 4 * k)).collect() };
        let t: Vec<f32> = vec::<[f32; 10]>(model + 8, 40).iter().map(|p| p[6]).collect();
        cp_temp(read(o + 0x238), &triples, &weights, &layers, &t)
    };
    let ret = read::<usize>(rsp);
    OPEN.with(|o| o.borrow_mut().push((ret, model, Err(port))));
    crate::arm_return(ret, '+');
}

pub unsafe fn leave(context: usize, step: usize, at: usize) {
    let Some((_, model, port)) = OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let k = o.iter().rposition(|e| e.0 == at)?;
        Some(o.remove(k))
    }) else {
        return;
    };
    let mut g = TALLY.lock().unwrap();
    let g = g.get_or_insert_with(Tally::default);
    g.steps = g.steps.max(step + 1);
    let port = match port {
        Ok(port) => port,
        Err(port) => {
            let csp = read::<f32>(context + 0x1a0);
            g.cp[0] += 1;
            if let Some(p) = port {
                g.cp[2] += 1;
                if p.to_bits() != csp.to_bits() {
                    g.cp[1] += 1;
                    if g.lines.len() < 8 {
                        g.lines.push(format!("  step {step} cp temp: CSP {csp}, port {p}"));
                    }
                }
            }
            return;
        }
    };
    let csp = inputs(model);
    g.checks += 1;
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
    out.push_str(&format!("cp temp (+0x6ad300): {} calls {} differ; CSP's branch {}, acs's {}\n", t.cp[0], t.cp[1], t.cp[2], t.cp[0] - t.cp[2]));
    t.lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    out
}
