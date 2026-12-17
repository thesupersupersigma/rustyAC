// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 30: break kind `~` on row 10's +0x8c97a0 (the contact sectors, `csp::tyre_sectors`):
//! at the entry the port's answer from the record (rcx), the Tyre (rdx); at the return CSP's count
//! (eax), its weight vector ([rsp+0x28] at the entry) and its triple vector (r9) compared bit for bit.
//! Resume 31 shares the kind: the record tyre step's prologue (`csp::tyre_step::prologue`), its inputs
//! at +0x6a0711 (r15 Tyre, r12 record, dt [rsp+0x60]), its outputs at +0x6a089b. Resume 32: the
//! compound select +0x69dde0 and the compound-change reset +0x8c9260 between them (`select_compound`,
//! `compound_reset`); `CSP_ORACLE_PROLOGUE=compound` changes the held index (+0x23c) on wheel 0 every
//! 200 steps (from step 50); the reset runs only with PhysicsEngine::allowTyreBlankets off
//! (`noblanket` clears it; its +0x6adcc0 calls are kind `+`'s).

use crate::read;
use rustyac_physics::csp::tyre_sectors::{sectors, SectorsIn};
use rustyac_physics::csp::tyre_step::{compound_reset, prologue, select_compound, CompoundReset, PrologueIn, PrologueOut};
use std::cell::RefCell;
use std::sync::Mutex;

type Port = (u32, Vec<f32>, Vec<[i32; 3]>);
/// return address, the port's answer, the weight vector, the triple vector
type Open = (usize, Port, usize, usize);
thread_local!(static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) });

#[derive(Default)]
struct Tally {
    checks: usize,
    wrong: usize,
    steps: usize,
    /// the arc path, the fallback (one sector), NaN-free
    arc: usize,
    fallback: usize,
    lines: Vec<String>,
}
static TALLY: Mutex<Option<Tally>> = Mutex::new(None);

/// the port's select (held index, entry) and, when it resets, the four wheels' writes and models
type Compound = (Option<(i32, usize)>, Option<[(CompoundReset, usize); 4]>, [[u32; 3]; 4]);
thread_local!(static PROLOGUE: RefCell<Option<(usize, usize, PrologueOut, Compound)>> = const { RefCell::new(None) });
/// CSP_ORACLE_PROLOGUE=filter: a filter object (its +0x2c = 0.02) in e+0x1f8 for the prologue only
static FILTER: [f32; 12] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.02];
thread_local!(static SAVED: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) });
/// the prologue: calls, differ, filtered, SLIP flag cleared, compound changed, reset, forced, thermal version > 0
static PRO: Mutex<([usize; 8], Vec<String>)> = Mutex::new(([0; 8], Vec::new()));

/// +0x6a0711: the prologue's inputs, the port's answer kept for +0x6a089b.
pub unsafe fn enter_prologue(context: usize, step: usize) {
    let [t, e, rsp] = [0xf0, 0xd8, 0x98].map(|o| read::<usize>(context + o));
    let w = read::<i32>(t + 0x628) as usize;
    // CSP_ORACLE_PROLOGUE=filter,slip,compound,noblanket: the branches no installed car reaches (restored at +0x6a089b)
    let keys = std::env::var("CSP_ORACLE_PROLOGUE").unwrap_or_default();
    if keys.split(',').any(|k| k == "filter") && read::<usize>(e + 0x1f8) == 0 {
        ((e + 0x1f8) as *mut usize).write(FILTER.as_ptr() as usize);
        SAVED.with(|c| c.set(Some(e)));
    }
    if keys.split(',').any(|k| k == "slip") && read::<usize>(e + 0x210) != 0 {
        ((read::<usize>(e + 0x210) + 0x22f) as *mut u8).write(1);
    }
    let (obj, filter) = (read::<usize>(e + 0x210), read::<usize>(e + 0x1f8));
    let car = read::<usize>(t + 0x640);
    let i = PrologueIn {
        dt: read(rsp + 0x60),
        t2f8: read(t + 0x2f8),
        t2fc: read(t + 0x2fc),
        t33c: read(t + 0x33c),
        t5b0: read(t + 0x5b0),
        filter: (filter != 0).then(|| read(filter + 0x2c)),
        e478: read(e + 0x478 + 4 * w),
        slip: obj != 0 && read::<u8>(obj + 0x22f) != 0,
        car_index: if car == 0 { -1 } else { read(car + 0x3e9c) },
    };
    // CSP_ORACLE_EDUMP=<prefix>@<step>,...: the record e (0x6f0 bytes) at wheel 0 of those steps, for the driver's images
    if let Some((prefix, steps)) = std::env::var("CSP_ORACLE_EDUMP").ok().as_deref().and_then(|v| v.split_once('@')) {
        if w == 0 && steps.split(',').any(|s| s.trim().parse() == Ok(step)) {
            let bytes = std::slice::from_raw_parts(e as *const u8, 0x6f0);
            std::fs::write(format!("{prefix}_{}_{step}.bin", i.car_index), bytes).unwrap();
        }
        // and every wheel's Tyre (tyre_image::SIZE bytes), for B3's loop (C5l Resume 47)
        if steps.split(',').any(|s| s.trim().parse() == Ok(step)) {
            let bytes = std::slice::from_raw_parts(t as *const u8, rustyac_physics::csp::tyre_image::SIZE);
            std::fs::write(format!("{prefix}_t{w}_{}_{step}.bin", i.car_index), bytes).unwrap();
        }
    }
    // noblanket: PhysicsEngine::allowTyreBlankets (car+0x138 → +0xb8) off for the run, the reset's gate
    if keys.split(',').any(|k| k == "noblanket") && car != 0 {
        ((read::<usize>(car + 0x138) + 0xb8) as *mut u8).write(0);
    }
    let o = prologue(&i);
    let forced = keys.split(',').any(|k| k == "compound") && w == 0 && step % 200 == 50;
    let c = compound(e, t, car, forced);
    let mut g = PRO.lock().unwrap();
    g.0[2] += i.filter.is_some() as usize;
    g.0[3] += (i.slip && !o.slip) as usize;
    g.0[4] += c.0.is_some() as usize;
    g.0[5] += c.1.is_some() as usize;
    g.0[6] += forced as usize;
    g.0[7] += c.1.is_some_and(|r| r[0].0.road.is_some()) as usize;
    PROLOGUE.with(|p| *p.borrow_mut() = Some((e, w, o, c)));
}

/// The extension's +0x460 / +0x470 / +0x158 for wheel w, as bits.
unsafe fn ext_wheel(obj: usize, w: usize) -> [u32; 3] {
    [0x460, 0x470, 0x158].map(|f| read::<u32>(obj + f + 4 * w))
}

/// The port's +0x69dde0 / +0x8c9260 before CSP runs them; `forced`: the held index is changed first.
unsafe fn compound(e: usize, t: usize, car: usize, forced: bool) -> Compound {
    let obj = read::<usize>(e + 0x210);
    let before = std::array::from_fn(|w| ext_wheel(obj, w));
    let idx = read::<i32>(t + 0x648);
    if forced {
        ((obj + 0x23c) as *mut i32).write(!idx);
    }
    let (base, end) = (read::<usize>(obj + 8), read::<usize>(obj + 0x10));
    let Some((held, k)) = select_compound(read(obj + 0x23c), idx, (end - base) / 1528) else { return (None, None, before) };
    let entry = (base as i64 + 1528 * k) as usize;
    if read::<u8>(read::<usize>(car + 0x138) + 0xb8) != 0 {
        return (Some((held, entry)), None, before);
    }
    let dll = crate::DLL_BASE.load(std::sync::atomic::Ordering::Relaxed);
    let road = read::<f32>(read::<usize>(dll + 0x281_4e40) + 0x104);
    let tyres = read::<usize>(e + 0x318) + 0xb28;
    let r = std::array::from_fn(|w| (compound_reset(read(tyres + 0x858 * w + 0x10), read(obj + 0x238), road), tyres + 0x858 * w + 0x420));
    (Some((held, entry)), Some(r), before)
}

/// +0x6a089b: CSP's outputs against the port's.
pub unsafe fn leave_prologue(context: usize, step: usize) {
    let Some((e, w, port, c)) = PROLOGUE.with(|p| p.borrow_mut().take()) else { return };
    if let Some(e) = SAVED.with(|c| c.take()) {
        ((e + 0x1f8) as *mut usize).write(0);
    }
    let obj = read::<usize>(e + 0x210);
    let csp = PrologueOut {
        e458: read(e + 0x458 + 4 * w),
        e468: read(e + 0x468 + 4 * w),
        e478: read(e + 0x478 + 4 * w),
        o2c0: read(obj + 0x2c0 + 4 * w),
        slip: read::<u8>(obj + 0x22f) != 0,
    };
    let bits = |o: &PrologueOut| [o.e458, o.e468, o.e478, o.o2c0].map(f32::to_bits);
    let mut g = PRO.lock().unwrap();
    g.0[0] += 1;
    let mut wrong = Vec::new();
    if bits(&csp) != bits(&port) || csp.slip != port.slip || read::<usize>(context + 0xd8) != e {
        wrong.push(format!("prologue: CSP {csp:?}, port {port:?}"));
    }
    // the select's writes when it changed the compound
    if let Some((held, entry)) = c.0 {
        let got = (read::<i32>(obj + 0x23c), read::<usize>(obj + 0x20));
        if got != (held, entry) {
            wrong.push(format!("select: CSP {got:x?}, port {:x?}", (held, entry)));
        }
    }
    for wheel in 0..4 {
        let got = ext_wheel(obj, wheel);
        match c.1 {
            // acs's reset puts the phase at 0; with a road temperature +0x6adcc0 sets the core (and the patches, kind `+`)
            Some(r) => {
                let (r, model) = r[wheel];
                let want = [r.o460, r.o470, r.o158].map(f32::to_bits);
                let core = read::<f32>(model + 0x3c);
                if got != want || read::<f32>(e + 0xc4) != r.ec4 || read::<f64>(model + 0x20) != 0.0 || r.road.is_some_and(|x| x.to_bits() != core.to_bits()) {
                    wrong.push(format!("reset wheel {wheel}: CSP {got:x?} c4 {} core {core}, port {r:?}", read::<f32>(e + 0xc4)));
                }
            }
            None if got != c.2[wheel] => wrong.push(format!("no reset wheel {wheel}: {:x?} became {got:x?}", c.2[wheel])),
            None => {}
        }
    }
    if !wrong.is_empty() {
        g.0[1] += 1;
        if g.1.len() < 8 {
            g.1.push(format!("  step {step} wheel {w} {}", wrong.join("; ")));
        }
    }
}

pub unsafe fn enter(context: usize) {
    let [rcx, rdx, r9, rsp] = [0x80, 0x88, 0xc0, 0x98].map(|o| read::<usize>(context + o));
    let i = SectorsIn {
        length: read(rcx + 0x270 + 4 * read::<i32>(rdx + 0x628) as usize),
        radius: read(rdx + 0x10),
        angle: read(rdx + 0x440),
        n: read(rdx + 0x420),
        m: read(rdx + 0x424),
    };
    let port = sectors(&i);
    let ret = read::<usize>(rsp);
    OPEN.with(|o| o.borrow_mut().push((ret, port, read::<usize>(rsp + 0x28), r9)));
    crate::arm_return(ret, '~');
}

pub unsafe fn leave(context: usize, step: usize, at: usize) {
    let Some((_, port, weights, triples)) = OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let k = o.iter().rposition(|e| e.0 == at)?;
        Some(o.remove(k))
    }) else {
        return;
    };
    let count = read::<u32>(context + 0x78);
    let w = crate::dload::vec_f32(weights);
    let (a, b) = (read::<usize>(triples), read::<usize>(triples + 8));
    let t: Vec<[i32; 3]> = (0..b.saturating_sub(a) / 12).map(|k| [0, 4, 8].map(|o| read::<i32>(a + 12 * k + o))).collect();
    let same = count == port.0 && w.iter().map(|x| x.to_bits()).eq(port.1.iter().map(|x| x.to_bits())) && t == port.2;
    let mut g = TALLY.lock().unwrap();
    let g = g.get_or_insert_with(Tally::default);
    g.checks += 1;
    g.steps = g.steps.max(step + 1);
    // one sector at exactly 1 and the count 1: the fallback (or a single sector's arc, rare)
    if count == 1 && w.contains(&1.0) { g.fallback += 1 } else { g.arc += 1 }
    if !same {
        g.wrong += 1;
        if g.lines.len() < 8 {
            g.lines.push(format!("  step {step} sectors: CSP {count} {w:?} {} triples, port {} {:?} {} triples", t.len(), port.0, port.1, port.2.len()));
        }
    }
}

pub fn finish() -> String {
    let mut pro = {
        let g = PRO.lock().unwrap();
        if g.0[0] == 0 {
            String::new()
        } else {
            let mut s = format!("tyre step prologue (+0x6a0711..+0x6a089b): {} calls {} differ; filtered {}, SLIP flag cleared {}; compound changed {} (forced {}), reset {} (thermal version > 0: {})\n", g.0[0], g.0[1], g.0[2], g.0[3], g.0[4], g.0[6], g.0[5], g.0[7]);
            g.1.iter().for_each(|l| s.push_str(&format!("{l}\n")));
            s
        }
    };
    if pro.is_empty() && crate::never_ran_at('~', &[0x6a_0711, 0x6a_089b]) {
        pro = "tyre step prologue (+0x6a0711): FAILED, armed and never ran\n".to_string();
    }
    pro + &sectors_finish()
}

fn sectors_finish() -> String {
    let Some(t) = TALLY.lock().unwrap().take() else {
        return if crate::never_ran_at('~', &[0x8c_97a0]) { "sectors (+0x8c97a0): FAILED, armed and never ran\n".to_string() } else { String::new() };
    };
    let mut out = format!("sectors (+0x8c97a0) over {} steps: {} calls {} differ; arc {}, one sector {}\n", t.steps, t.checks, t.wrong, t.arc, t.fallback);
    t.lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    out
}
