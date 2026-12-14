// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 2: break kind `T` at +0x6a0893 and +0x6a0cd7, the start and end of the tyre step's
//! radial-rate block. At the start the oracle reads the block's inputs (the Tyre in r15, the car
//! extension in r12, dt at rsp+0x60); at the end the port's `tyre_rate::rate` runs on them with the
//! compound and object the loaders' port made (csp_oracle's ext_compare), and the Tyre's and the
//! object's outputs are compared bit for bit.

use crate::{read, Process};
use rustyac_physics::csp::record;
use rustyac_physics::csp::tyre_compound::Compound;
use rustyac_physics::csp::tyre_ext::Extended;
use rustyac_physics::csp::tyre_rate::{rate, read_in, writes, RateIn};
use std::sync::Mutex;

pub(crate) static PORT: Mutex<Option<(Extended, Vec<Compound>)>> = Mutex::new(None);
/// the port's record e (csp::record::image) and the line its comparison gave, once
pub(crate) static RECORD: Mutex<(Option<Vec<u8>>, Option<String>)> = Mutex::new((None, None));
static OPEN: Mutex<Vec<(usize, RateIn, usize)>> = Mutex::new(Vec::new());
struct Tally {
    checks: usize,
    wrong: usize,
    steps: usize,
    lines: Vec<String>,
}
static TALLY: Mutex<Tally> = Mutex::new(Tally { checks: 0, wrong: 0, steps: 0, lines: Vec::new() });

pub fn set(extended: Extended, compounds: Vec<Compound>, record: Vec<u8>) {
    *PORT.lock().unwrap() = Some((extended, compounds));
    RECORD.lock().unwrap().0 = Some(record);
}

/// Record e at the first block against `csp::record::image` over the bytes it fills.
unsafe fn record_compare(e: usize) {
    let mut r = RECORD.lock().unwrap();
    let (None, Some(port)) = (&r.1, r.0.clone()) else { return };
    let game = std::slice::from_raw_parts(e as *const u8, record::SIZE);
    let (mut n, mut bad) = (0, Vec::new());
    for (at, len) in record::SET {
        n += len;
        if let Some(i) = (at..at + len).find(|&i| game[i] != port[i]) {
            bad.push(format!("{i:#x}"));
        }
    }
    r.1 = Some(format!("record e (+0x7eb2a0 / +0x7edca0): {n} bytes in {} ranges, differ {}\n", record::SET.len(), if bad.is_empty() { "none".into() } else { bad.join(" ") }));
}

pub unsafe fn start(context: usize) {
    let (tyre, car, rsp) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xd8), read::<usize>(context + 0x98));
    record_compare(car);
    let (input, index) = read_in(&Process, tyre, car, read::<f32>(rsp + 0x60));
    let mut open = OPEN.lock().unwrap();
    open.retain(|(t, ..)| *t != tyre);
    open.push((tyre, input, index));
}

pub unsafe fn end(context: usize, step: usize) {
    let (tyre, car) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xd8));
    let Some((_, input, index)) = OPEN.lock().unwrap().iter().find(|(t, ..)| *t == tyre).copied() else { return };
    let port = PORT.lock().unwrap();
    let Some((extended, compounds)) = port.as_ref() else { return };
    let out = rate(&compounds[index], extended, &input);
    let (obj, w) = (read::<usize>(car + 0x210), input.wheel);
    let pairs = writes(tyre, obj, w, &out).map(|(n, at, p)| (n, read::<u32>(at), p));
    let mut t = TALLY.lock().unwrap();
    t.checks += 1;
    t.steps = t.steps.max(step + 1);
    let bad: Vec<String> = pairs.iter().filter(|(_, g, p)| *g != p.to_bits()).map(|(n, g, p)| format!("{n} {g:#x}/{:#x}", p.to_bits())).collect();
    if !bad.is_empty() {
        t.wrong += 1;
        if t.lines.len() < 8 {
            t.lines.push(format!("  step {step} wheel {w} compound {index}: {} (CSP/port)", bad.join(" ")));
        }
    }
}

pub fn finish() -> String {
    let t = TALLY.lock().unwrap();
    let record = RECORD.lock().unwrap().1.clone().unwrap_or_default();
    if t.checks == 0 {
        return if crate::never_ran('T') {
            "tyre_rate (+0x6a0893..+0x6a0cd7): FAILED, armed and never ran (CSP_ORACLE_RECORD=0, a car without a record, or no CSP_ORACLE_LOADER=use)
".to_string()
        } else {
            String::new()
        };
    }
    let mut s = format!("{record}tyre_rate (+0x6a0893..+0x6a0cd7): {} wheel steps over {} steps, {} differ from the port's tyre_rate\n", t.checks, t.steps, t.wrong);
    t.lines.iter().for_each(|l| s.push_str(&format!("{l}\n")));
    s
}
