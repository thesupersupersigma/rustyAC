// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 30: break kind `~` on row 10's +0x8c97a0 (the contact sectors, `csp::tyre_sectors`):
//! at the entry the port's answer from the record (rcx), the Tyre (rdx); at the return CSP's count
//! (eax), its weight vector ([rsp+0x28] at the entry) and its triple vector (r9) compared bit for bit.
//! Resume 31 shares the kind: the record tyre step's prologue (`csp::tyre_step::prologue`), its inputs
//! at +0x6a0711 (r15 Tyre, r12 record, dt [rsp+0x60]), its outputs at +0x6a089b.

use crate::read;
use rustyac_physics::csp::tyre_sectors::{sectors, SectorsIn};
use rustyac_physics::csp::tyre_step::{prologue, PrologueIn, PrologueOut};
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

thread_local!(static PROLOGUE: RefCell<Option<(usize, usize, PrologueOut)>> = const { RefCell::new(None) });
/// CSP_ORACLE_PROLOGUE=filter: a filter object (its +0x2c = 0.02) in e+0x1f8 for the prologue only
static FILTER: [f32; 12] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.02];
thread_local!(static SAVED: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) });
/// the prologue: calls, differ, filtered, SLIP flag cleared
static PRO: Mutex<([usize; 4], Vec<String>)> = Mutex::new(([0; 4], Vec::new()));

/// +0x6a0711: the prologue's inputs, the port's answer kept for +0x6a089b.
pub unsafe fn enter_prologue(context: usize) {
    let [t, e, rsp] = [0xf0, 0xd8, 0x98].map(|o| read::<usize>(context + o));
    let w = read::<i32>(t + 0x628) as usize;
    // CSP_ORACLE_PROLOGUE=filter,slip: the branches no installed car reaches (restored at +0x6a089b)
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
    let o = prologue(&i);
    let mut g = PRO.lock().unwrap();
    g.0[2] += i.filter.is_some() as usize;
    g.0[3] += (i.slip && !o.slip) as usize;
    PROLOGUE.with(|p| *p.borrow_mut() = Some((e, w, o)));
}

/// +0x6a089b: CSP's outputs against the port's.
pub unsafe fn leave_prologue(context: usize, step: usize) {
    let Some((e, w, port)) = PROLOGUE.with(|p| p.borrow_mut().take()) else { return };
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
    if bits(&csp) != bits(&port) || csp.slip != port.slip || read::<usize>(context + 0xd8) != e {
        g.0[1] += 1;
        if g.1.len() < 8 {
            g.1.push(format!("  step {step} wheel {w} prologue: CSP {csp:?}, port {port:?}"));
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
            let mut s = format!("tyre step prologue (+0x6a0711..+0x6a089b): {} calls {} differ; filtered {}, SLIP flag cleared {}\n", g.0[0], g.0[1], g.0[2], g.0[3]);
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
