// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 30: break kind `~` on row 10's +0x8c97a0 (the contact sectors, `csp::tyre_sectors`):
//! at the entry the port's answer from the record (rcx), the Tyre (rdx); at the return CSP's count
//! (eax), its weight vector ([rsp+0x28] at the entry) and its triple vector (r9) compared bit for bit.

use crate::read;
use rustyac_physics::csp::tyre_sectors::{sectors, SectorsIn};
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
    let Some(t) = TALLY.lock().unwrap().take() else {
        return if crate::never_ran('~') { "sectors (+0x8c97a0): FAILED, armed and never ran\n".to_string() } else { String::new() };
    };
    let mut out = format!("sectors (+0x8c97a0) over {} steps: {} calls {} differ; arc {}, one sector {}\n", t.steps, t.checks, t.wrong, t.arc, t.fallback);
    t.lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    out
}
