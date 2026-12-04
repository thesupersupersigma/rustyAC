// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 2: break kind `T` at +0x6a0893 and +0x6a0cd7, the start and end of the tyre step's
//! radial-rate block. At the start the oracle reads the block's inputs (the Tyre in r15, the car
//! extension in r12, dt at rsp+0x60); at the end the port's `tyre_rate::rate` runs on them with the
//! compound and object the loaders' port made (csp_oracle's ext_compare), and the Tyre's and the
//! object's outputs are compared bit for bit.

use crate::read;
use rustyac_physics::csp::tyre_compound::Compound;
use rustyac_physics::csp::tyre_ext::Extended;
use rustyac_physics::csp::tyre_rate::{rate, RateIn};
use std::sync::Mutex;

pub(crate) static PORT: Mutex<Option<(Extended, Vec<Compound>)>> = Mutex::new(None);
static OPEN: Mutex<Vec<(usize, RateIn, usize)>> = Mutex::new(Vec::new());
struct Tally {
    checks: usize,
    wrong: usize,
    steps: usize,
    lines: Vec<String>,
}
static TALLY: Mutex<Tally> = Mutex::new(Tally { checks: 0, wrong: 0, steps: 0, lines: Vec::new() });

pub fn set(extended: Extended, compounds: Vec<Compound>) {
    *PORT.lock().unwrap() = Some((extended, compounds));
}

pub unsafe fn start(context: usize) {
    let (tyre, car, rsp) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xd8), read::<usize>(context + 0x98));
    let obj = read::<usize>(car + 0x210);
    let wheel = read::<i32>(tyre + 0x628) as usize;
    let entry = read::<usize>(obj + 0x20);
    let thermal = read::<usize>(entry + 0xe8 + 8 * wheel);
    let t = |at: usize| read::<f32>(tyre + at);
    let input = RateIn {
        wheel,
        dt: read::<f32>(rsp + 0x60),
        t94: t(0x94),
        t2f0: t(0x2f0),
        t2fc: t(0x2fc),
        t344: t(0x344),
        t348: t(0x348),
        t45c: t(0x45c),
        t4e8: t(0x4e8),
        t60c: t(0x60c),
        t610: t(0x610),
        thermal: (thermal != 0).then(|| [read::<f32>(thermal + 0xd0), read::<f32>(thermal + 0x28)]),
        e5a0: read::<f32>(obj + 0x5a0 + 4 * wheel),
        state: [read::<f32>(obj + 0x640 + 4 * wheel), read::<f32>(obj + 0x650 + 4 * wheel)],
    };
    let index = (entry - read::<usize>(obj + 0x8)) / 0x5f8;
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
    let pairs = [
        ("t+0x14", read::<u32>(tyre + 0x14), out.t14),
        ("t+0x7c", read::<u32>(tyre + 0x7c), out.t7c),
        ("t+0x250", read::<u32>(tyre + 0x250), out.t250),
        ("t+0x684", read::<u32>(tyre + 0x684), out.t250),
        ("t+0x560", read::<u32>(tyre + 0x560), out.t560),
        ("t+0x688", read::<u32>(tyre + 0x688), out.t560),
        ("e+0x640", read::<u32>(obj + 0x640 + 4 * w), out.state[0]),
        ("e+0x650", read::<u32>(obj + 0x650 + 4 * w), out.state[1]),
    ];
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
    if t.checks == 0 {
        return if crate::never_ran('T') {
            "tyre_rate (+0x6a0893..+0x6a0cd7): FAILED, armed and never ran (CSP_ORACLE_RECORD=0, a car without a record, or no CSP_ORACLE_LOADER=use)
".to_string()
        } else {
            String::new()
        };
    }
    let mut s = format!("tyre_rate (+0x6a0893..+0x6a0cd7): {} wheel steps over {} steps, {} differ from the port's tyre_rate\n", t.checks, t.steps, t.wrong);
    t.lines.iter().for_each(|l| s.push_str(&format!("{l}\n")));
    s
}
