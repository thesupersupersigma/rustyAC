// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 30: break kind `+` on +0x6ae3f0 (addThermalInput's body, `csp::tyre_heat`): at
//! the entry the port runs on a copy of the model's patch inputs (+0x1c of each 40-byte patch); at
//! the return CSP's inputs are compared bit for bit.

use crate::read;
use rustyac_physics::tyre::{TyreThermalPatch, VanillaTyreThermalModel};
use rustyac_physics::csp::tyre_heat::{add_thermal_input, cp_temp, fill_layers, practical, set_patches, step_grip, step_plan, HeatIn, ThermalExt, ThermalObj};
use std::cell::Cell;
use std::cell::RefCell;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

/// return address, the model, the port's inputs (addThermalInput) or its temperature (getCurrentCPTemp:
/// CSP's branch, else acs's original on the same model, the hook's tail call)
type Open = (usize, usize, Result<Vec<f32>, Result<f32, f32>>);
/// setTemperature: return address, every float the port wrote or kept (address, value)
type OpenSet = (usize, Vec<(usize, f32)>);
/// +0x6ad790: return address and what it read
type OpenPrac = (usize, Box<Prac>);
thread_local!(static OPEN_PRAC: RefCell<Vec<OpenPrac>> = const { RefCell::new(Vec::new()) });
// the last getCurrentCPTemp hook answer (CSP's), the cp input +0x6ad790's short branches take
thread_local!(static LAST_CP: Cell<f32> = const { Cell::new(f32::NAN) });

/// The cp hook's last answer (+0x6ad300), for therm.rs's weight
pub(crate) fn last_cp() -> f32 {
    LAST_CP.get()
}

#[derive(Default)]
struct Prac {
    /// a forced count's address and the count to put back
    saved: Option<(usize, i32)>,
    has_ext: bool,
    wheel: u8,
    core: f32,
    elements: i32,
    stripes: i32,
    phase: f64,
    t: Vec<f32>,
    scale: f32,
    count: i32,
    triples: Vec<[i32; 3]>,
    weights: Vec<f32>,
    o_core: f32,
    c: [f32; 3],
    w: [f32; 3],
    enabled: bool,
    active: bool,
    layers: Vec<f32>,
    blend: f32,
    surface: Vec<f32>,
    depth: Vec<f32>,
    rows: i32,
    grids: Vec<Vec<f32>>,
}
/// +0x6adb60: return address, the model, the offset, the curve (references, values)
type OpenStep = (usize, usize, f32, Vec<f32>, Vec<f32>);
thread_local!(static OPEN_STEP: RefCell<Vec<OpenStep>> = const { RefCell::new(Vec::new()) });
thread_local!(static OPEN_SET: RefCell<Vec<OpenSet>> = const { RefCell::new(Vec::new()) });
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
    /// setTemperature: CSP objects with the grid-fill byte (+0x258) set
    fill: usize,
    /// setTemperature: calls, differ, floats compared, CSP objects reached
    set: [usize; 4],
    /// +0x6ad790: calls, differ, acs's original, no block / count 1 / 2-3 / 4+ (blended)
    prac: [usize; 8],
    /// +0x6adb60: calls with the extension, differ, acs's step kept
    step: [usize; 3],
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
    let port = port.ok_or_else(|| thermal_model(model).get_current_cp_temp(read(context + 0x1b0)));
    let ret = read::<usize>(rsp);
    OPEN.with(|o| o.borrow_mut().push((ret, model, Err(port))));
    crate::arm_return(ret, '+');
}

/// acs's TyreThermalModel as its getCurrentCPTemp reads it (the patches' T, the phase, +0xcc).
pub(crate) unsafe fn thermal_model(model: usize) -> VanillaTyreThermalModel {
    let patches = vec::<[f32; 10]>(model + 8, 40).iter().map(|p| TyreThermalPatch { t: p[6], ..Default::default() }).collect();
    VanillaTyreThermalModel { elements: read(model), stripes: read(model + 4), patches, phase: read(model + 0x20), camber_spread_k: read(model + 0xcc), ..Default::default() }
}

/// +0x6adcc0 (setTemperature's hook) at its entry: t (xmm1), the mask (r8b).
pub unsafe fn enter_set(context: usize) {
    let (model, rsp) = (read::<usize>(context + 0x80), read::<usize>(context + 0x98));
    let (t, mask) = (read::<f32>(context + 0x1b0), read::<u8>(context + 0xb8));
    let patches = read::<usize>(model + 8);
    let mut pt: Vec<f32> = vec::<[f32; 10]>(model + 8, 40).iter().map(|p| p[6]).collect();
    let rest = set_patches(mask, t, &mut pt);
    let mut out: Vec<(usize, f32)> = pt.iter().enumerate().map(|(k, &x)| (patches + 40 * k + 0x18, x)).collect();
    out.push((model + 0x3c, if rest { t } else { read(model + 0x3c) }));
    let mut objects = 0;
    let e = ext(crate::DLL_BASE.load(Ordering::Relaxed), model);
    let o = if e == 0 { 0 } else { read::<usize>(e + 0x210) };
    if rest && o != 0 && read::<i32>(o + 0x238) >= 1 {
        let w = read::<u8>(model + 0xc1) as usize;
        for k in 0..read::<i32>(o + 0x240).max(0) as usize {
            let obj = read::<usize>(read::<usize>(o + 8) + 1528 * k + 0xe8 + 8 * w);
            objects += 1;
            if read::<u8>(obj + 0x258) != 0 {
                TALLY.lock().unwrap().get_or_insert_with(Tally::default).fill += 1;
            }
            out.extend((0..7).map(|f| (obj + 0x28 + 4 * f, t)));
            let grids: Vec<usize> = vec::<[usize; 3]>(obj + 0x1f8, 24).iter().map(|g| g[0]).collect();
            let sizes: Vec<usize> = vec::<[usize; 3]>(obj + 0x1f8, 24).iter().map(|g| g[1].saturating_sub(g[0]) / 40).collect();
            let mut g: Vec<Vec<f32>> = grids.iter().zip(&sizes).map(|(&a, &n)| (0..n).map(|i| read::<f32>(a + 40 * i + 0x18)).collect()).collect();
            fill_layers(read::<u8>(obj + 0x258) != 0, read(obj + 0x1b4), read(obj + 0x1bc), read(obj + 0x1c0), &[t; 3], &mut g);
            for (gi, v) in g.iter().enumerate() {
                out.extend(v.iter().enumerate().map(|(i, &x)| (grids[gi] + 40 * i + 0x18, x)));
            }
        }
    }
    TALLY.lock().unwrap().get_or_insert_with(Tally::default).set[3] += objects;
    let ret = read::<usize>(rsp);
    OPEN_SET.with(|o| o.borrow_mut().push((ret, out)));
    crate::arm_return(ret, '+');
}

/// +0x6ad790 (CSP's practical temperature) at its entry: the model (rcx), the extension (rdx).
pub unsafe fn enter_prac(context: usize) {
    let (model, e, rsp) = (read::<usize>(context + 0x80), read::<usize>(context + 0x88), read::<usize>(context + 0x98));
    let o = read::<usize>(e + 0x210);
    // CSP_ORACLE_HEAT_COUNT=n: the block's count for this call only (restored at the return), the
    // short branches no installed car takes
    let forced = std::env::var("CSP_ORACLE_HEAT_COUNT").ok().and_then(|c| c.parse::<i32>().ok());
    let saved = if let (Some(n), true) = (forced, o != 0) {
        let old = read::<i32>(o + 0x238);
        ((o + 0x238) as *mut i32).write_unaligned(n);
        Some((o + 0x238, old))
    } else {
        None
    };
    let mut p = Prac {
        saved,
        has_ext: o != 0,
        wheel: read(model + 0xc1),
        core: read(model + 0x3c),
        elements: read(model),
        stripes: read(model + 4),
        phase: read(model + 0x20),
        t: vec::<[f32; 10]>(model + 8, 40).iter().map(|p| p[6]).collect(),
        ..Prac::default()
    };
    if o != 0 && p.wheel < 4 {
        let w = p.wheel as usize;
        p.scale = read(o + 0x234);
        p.count = read(o + 0x238);
        p.triples = vec::<[i32; 3]>(o + 0x98 + 24 * w, 12);
        p.weights = vec::<f32>(o + 0xf8 + 24 * w, 4);
        let obj = read::<usize>(read::<usize>(o + 0x20) + 8 * w + 0xe8);
        if p.count >= 1 && obj != 0 {
            p.o_core = read(obj + 0x28);
            p.c = read(obj + 0x2c);
            p.w = read(obj + 0xd8);
            p.enabled = read::<u8>(obj + 0xcd) != 0;
            p.active = read::<u8>(obj + 0x258) != 0;
            p.blend = read(obj + 0xa8);
            p.rows = read(obj + 0x1b4);
            if p.count >= 4 && p.enabled {
                p.layers = (0..read::<u32>(obj + 0xf0) as usize).map(|k| read::<f32>(read::<usize>(obj + 0xe8) + 4 * k)).collect();
                if p.active {
                    p.surface = (0..p.t.len()).map(|k| read::<f32>(read::<usize>(obj + 0x210) + 4 * k)).collect();
                    p.depth = (0..p.rows.max(1) as usize).map(|k| read::<f32>(read::<usize>(obj + 0x2c0) + 4 * k)).collect();
                    p.grids = vec::<[usize; 3]>(obj + 0x1f8, 24).iter().map(|g| (0..g[1].saturating_sub(g[0]) / 40).map(|i| read::<f32>(g[0] + 40 * i + 0x18)).collect()).collect();
                }
            }
        }
    } else if o != 0 {
        p.scale = read(o + 0x234);
    }
    let ret = read::<usize>(rsp);
    OPEN_PRAC.with(|o| o.borrow_mut().push((ret, Box::new(p))));
    crate::arm_return(ret, '+');
}

/// +0x6adb60 (the step hook) at its entry; without the extension it only hands over to acs.
pub unsafe fn enter_step(context: usize) {
    let (model, rsp) = (read::<usize>(context + 0x80), read::<usize>(context + 0x98));
    let dll = crate::DLL_BASE.load(Ordering::Relaxed);
    let e = ext(dll, model);
    if e == 0 {
        return;
    }
    let o = read::<usize>(e + 0x210);
    let (count, offset) = if o == 0 {
        (0, 0.0)
    } else {
        let count = read::<i32>(o + 0x238);
        let obj = if count != 0 { read::<usize>(read::<usize>(o + 0x20) + 8 * read::<u8>(model + 0xc1) as usize + 0xe8) } else { 0 };
        (count, if obj != 0 { read::<f32>(obj + 0x358) } else { 0.0 })
    };
    let (acs, offset) = step_plan(o != 0, count, offset);
    if acs {
        TALLY.lock().unwrap().get_or_insert_with(Tally::default).step[2] += 1;
    }
    let ret = read::<usize>(rsp);
    let c = model + 0x40;
    OPEN_STEP.with(|o| o.borrow_mut().push((ret, model, offset, crate::dload::vec_f32(c + 8), crate::dload::vec_f32(c + 0x20))));
    crate::arm_return(ret, '+');
}

pub unsafe fn leave(context: usize, step: usize, at: usize) {
    if let Some((_, model, offset, r, v)) = OPEN_STEP.with(|o| {
        let mut o = o.borrow_mut();
        let k = o.iter().rposition(|e| e.0 == at)?;
        Some(o.remove(k))
    }) {
        // the tag is the thread's word while the curve runs: read again at the return as +0x5ad680 did
        let tg = crate::dload::tagged(crate::DLL_BASE.load(Ordering::Relaxed), model + 0x40);
        let port = step_grip(read(model + 0xc8), offset, &r, &v, tg);
        let csp = read::<f32>(model + 0xc4);
        let mut g = TALLY.lock().unwrap();
        let g = g.get_or_insert_with(Tally::default);
        g.steps = g.steps.max(step + 1);
        g.step[0] += 1;
        if port.to_bits() != csp.to_bits() {
            g.step[1] += 1;
            if g.lines.len() < 8 {
                g.lines.push(format!("  step {step} step grip: CSP {csp}, port {port} (offset {offset})"));
            }
        }
        return;
    }
    if let Some((_, p)) = OPEN_PRAC.with(|o| {
        let mut o = o.borrow_mut();
        let k = o.iter().rposition(|e| e.0 == at)?;
        Some(o.remove(k))
    }) {
        let obj = ThermalObj { core: p.o_core, c: p.c, w: p.w, enabled: p.enabled, active: p.active, layers: &p.layers, blend: p.blend, surface: &p.surface, depth: &p.depth, rows: p.rows, grids: &p.grids };
        let ext = ThermalExt { scale: p.scale, count: p.count, triples: &p.triples, weights: &p.weights, obj };
        let port = practical(p.has_ext.then_some(&ext), p.wheel, p.core, p.elements, p.stripes, p.phase, &p.t, || LAST_CP.get());
        let csp = read::<f32>(context + 0x1a0);
        if let Some((at, old)) = p.saved {
            (at as *mut i32).write_unaligned(old);
        }
        let mut g = TALLY.lock().unwrap();
        let g = g.get_or_insert_with(Tally::default);
        g.steps = g.steps.max(step + 1);
        g.prac[0] += 1;
        let branch = match (p.has_ext, p.count) {
            (false, _) => 3,
            (true, ..=0) => 0,
            (true, 1) => 4,
            (true, 2..=3) => 5,
            _ if p.active => 7,
            _ => 6,
        };
        if branch > 0 {
            g.prac[branch] += 1;
        }
        // None: CSP's tail call into acs's getPracticalTemp, whose getCurrentCPTemp is the hook's (LAST_CP)
        let port = port.or_else(|| {
            g.prac[2] += 1;
            Some((LAST_CP.get() - p.core) * 0.25 + p.core)
        });
        match port {
            None => {}
            Some(x) if x.to_bits() != csp.to_bits() => {
                g.prac[1] += 1;
                if g.lines.len() < 8 {
                    g.lines.push(format!("  step {step} practical: CSP {csp}, port {x} (branch {branch}, count {}, cp {})", p.count, LAST_CP.get()));
                }
            }
            _ => {}
        }
        return;
    }
    if let Some((_, out)) = OPEN_SET.with(|o| {
        let mut o = o.borrow_mut();
        let k = o.iter().rposition(|e| e.0 == at)?;
        Some(o.remove(k))
    }) {
        let bad: Vec<_> = out.iter().filter(|&&(a, x)| read::<f32>(a).to_bits() != x.to_bits()).collect();
        let mut g = TALLY.lock().unwrap();
        let g = g.get_or_insert_with(Tally::default);
        g.steps = g.steps.max(step + 1);
        g.set[0] += 1;
        g.set[2] += out.len();
        if !bad.is_empty() {
            g.set[1] += 1;
            if g.lines.len() < 8 {
                g.lines.push(format!("  step {step} set temperature: {} of {} floats differ, first at {:#x} port {}", bad.len(), out.len(), bad[0].0, bad[0].1));
            }
        }
        return;
    }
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
            LAST_CP.set(csp);
            g.cp[0] += 1;
            if port.is_ok() {
                g.cp[2] += 1;
            }
            let p = port.unwrap_or_else(|a| a);
            {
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
        return if crate::never_ran_at('+', &[0x6a_e3f0, 0x6a_d300, 0x6a_dcc0, 0x6a_d790, 0x6a_db60]) { "heat (+0x6ae3f0): FAILED, armed and never ran\n".to_string() } else { String::new() };
    };
    let mut out = format!("heat (+0x6ae3f0) over {} steps: {} calls {} differ; road code set {}\n", t.steps, t.checks, t.wrong, t.coded);
    out.push_str(&format!("set temperature (+0x6adcc0): {} calls {} differ; {} floats compared, CSP thermal objects {} (grid fill set {})\n", t.set[0], t.set[1], t.set[2], t.set[3], t.fill));
    out.push_str(&format!("step hook (+0x6adb60): {} calls {} differ; acs's step kept {}\n", t.step[0], t.step[1], t.step[2]));
    let p = t.prac;
    out.push_str(&format!("practical (+0x6ad790): {} calls {} differ (acs's included); acs's {}, no block {} / count 1 {} / 2-3 {} / 4+ {} (blended {})\n", p[0], p[1], p[2], p[3], p[4], p[5], p[6] + p[7], p[7]));
    out.push_str(&format!("cp temp (+0x6ad300): {} calls {} differ (acs's included); CSP's branch {}, acs's {}\n", t.cp[0], t.cp[1], t.cp[2], t.cp[0] - t.cp[2]));
    t.lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    out
}
