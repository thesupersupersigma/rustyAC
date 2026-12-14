// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 41: piece 10's thermal functions against `csp::tyre_therm` and `csp::air::pressure`,
//! break kind `+` (shared with heat.rs): stepThermalModel's body +0x6a69a0, the blankets +0x6a6fe0,
//! the sectors' heat +0x8c9f50, its weight +0x8c9d00 and the air's pressure +0xb102a0. The weight and
//! the pressure are worked out on the game's memory (they write none); the others run on a heap copied
//! at the entry, and at the return every byte of it is compared, with the answers and the debug page's.
//! In the body each call out is caught at its call site (its arguments, the Tyre before) and, for acs's
//! own, the hooks and the layered thermals, at its return (the Tyre after): the port's calls are checked
//! against CSP's in order and the Tyre after put in; the blankets and the sectors are the port's, the
//! sectors with CSP's weight.
//! CSP_ORACLE_THERM=key,... forces at the body's entry, put back at its return: scale (o+0x2210 of the
//! wheel 1.3, 0.0005, NaN, 1 by the step), back (acs's own changes t+0x20: +0.5 at the vanilla return),
//! warm (the blankets on every 7th step, the compound's +0xe0 temperature FLT_MAX every other time),
//! shrink (the sectors' vector emptied every 50th step), version (t+0x58 4, 5, 6 by the step),
//! pressure (t+0x348 negative every 5th step), infinite (o+0x4d0 infinite every 9th step), weight
//! (the compound's +0x1a0 factor 1, 0.25, 3 by the step: 0 on the BDC cars), plain (o+0x74c 0 every other step:
//! the model's own add-input hook, not the layered thermals).

use crate::dload::{force, force_f32};
use crate::read;
use rustyac_physics::csp::heap::{Heap, Mem};
use rustyac_physics::csp::tyre_therm::{blankets, body, sector_heat, weight, Call, SectorsDebug};
use std::cell::RefCell;
use std::sync::Mutex;

const TYRE: usize = 0x858;

/// A call the body made: CSP's arguments, the Tyre before and after (the hub's matrix for the hub)
struct Rec {
    call: Call,
    ret: usize,
    before: Vec<u8>,
    after: Option<Vec<u8>>,
    /// a layered call's thermal object after it (0x330 bytes at its rcx)
    th_after: Option<(usize, Vec<u8>)>,
    buffer: usize,
}

enum What {
    Body { e: usize, dt: f32, calls: Vec<Rec>, weights: Vec<f64> },
    Blankets { e: usize, set: Option<f32> },
    Sectors { dt: f32, weight: Option<f64> },
    Weight,
    Air(f32),
}

struct Open {
    ret: usize,
    t: usize,
    o: usize,
    heap: Heap,
    blocks: Vec<(usize, usize)>,
    saved: Vec<(usize, u64)>,
    /// the wheel's sectors' vector data at the entry (0 when not copied)
    vec0: usize,
    what: What,
}
thread_local!(static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) });

const NAMES: [&str; 5] = ["body", "blankets", "sectors' heat", "weight", "air pressure"];
const SEEN: [&[&str]; 5] = [
    &["no extended thermals", "count 1", "count 2+", "scaled", "scaled back", "infinite", "version < 5", "version 6+", "count 3+", "layered", "blankets", "add input"],
    &["on", "came off", "acs's temperature", "no record"],
    &["grown", "average", "no car"],
    &["zero", "layered"],
    &["flag", "height hook", "no conditions", "NaN altitude"],
];

#[derive(Default)]
struct Tally {
    calls: [usize; 5],
    wrong: [usize; 5],
    seen: [[usize; 12]; 5],
    lines: Vec<String>,
}
static TALLY: Mutex<Option<Tally>> = Mutex::new(None);

fn tally(f: impl FnOnce(&mut Tally)) {
    f(TALLY.lock().unwrap().get_or_insert_with(Tally::default));
}

fn xmm(context: usize, k: usize) -> f32 {
    unsafe { read(context + 0x1a0 + 16 * k) }
}

unsafe fn bytes(at: usize, n: usize) -> Vec<u8> {
    std::slice::from_raw_parts(at as *const u8, n).to_vec()
}

/// The game's block copied into the heap, unless it overlaps one copied already
unsafe fn add(heap: &mut Heap, blocks: &mut Vec<(usize, usize)>, at: usize, n: usize) {
    if at != 0 && n != 0 && !blocks.iter().any(|&(a, m)| at < a + m && a < at + n) {
        heap.copy(at, &bytes(at, n));
        blocks.push((at, n));
    }
}

/// A std::vector's data, to its capacity
unsafe fn add_vector(heap: &mut Heap, blocks: &mut Vec<(usize, usize)>, v: usize) {
    add(heap, blocks, read(v), read::<usize>(v + 16).wrapping_sub(read(v)));
}

/// The wheel's sectors' vector emptied (end = begin; not put back: CSP moves it to a new block)
unsafe fn shrink(o: usize, w: usize) {
    *((o + 0x40 + 24 * w) as *mut usize) = read(o + 0x38 + 24 * w);
}

/// The car's two fields read (the Tyres live inside the car): its data +0x138 and speed +0x3e90
unsafe fn add_car(heap: &mut Heap, blocks: &mut Vec<(usize, usize)>, car: usize) {
    if car != 0 {
        add(heap, blocks, car + 0x138, 8);
        add(heap, blocks, car + 0x3e90, 4);
    }
}

/// CSP's record for the Tyre `t` (+0x6a6fe0's lookup), 0 for none
unsafe fn record(dll: usize, t: usize) -> usize {
    let g = read::<usize>(dll + 0x281_7d90);
    if g != 0 && read::<u8>(dll + 0x26b_ad10) != 0 {
        return read(g + 0xe0);
    }
    let (b, end) = (read::<usize>(dll + 0x282_13f0), read::<usize>(dll + 0x282_13f8));
    let i = read::<u32>(t + 0x654) as usize;
    if i < (end - b) / 8 { read(b + 8 * i) } else { 0 }
}

unsafe fn keys() -> String {
    std::env::var("CSP_ORACLE_THERM").unwrap_or_default()
}

/// At an entry: the body +0x6a69a0, the blankets +0x6a6fe0, the sectors' heat +0x8c9f50, the weight +0x8c9d00, the pressure +0xb102a0.
pub unsafe fn enter(dll: usize, context: usize, rva: usize, step: usize) {
    let (rcx, rdx, rsp) = (read::<usize>(context + 0x80), read::<usize>(context + 0x88), read::<usize>(context + 0x98));
    let ret = read::<usize>(rsp);
    let (mut heap, mut blocks, mut saved) = (Heap::default(), Vec::new(), Vec::new());
    let open = match rva {
        0x6a_69a0 => {
            let (t, e) = (rcx, rdx);
            let o = read::<usize>(e + 0x210);
            let w = read::<i32>(t + 0x628) as usize;
            for key in keys().split(',') {
                match key {
                    "scale" => force_f32(&mut saved, o + 0x2210 + 4 * w, [1.3, 0.0005, f32::NAN, 1.0][step % 4]),
                    "warm" if step % 7 == 3 => force(&mut saved, t + 0x648, read::<u64>(t + 0x648) | 1 << 32),
                    "version" => force(&mut saved, t + 0x58, (read::<u64>(t + 0x58) & !0xffff_ffff) | [4, 5, 6][step % 3]),
                    "pressure" if step % 5 == 2 => force_f32(&mut saved, t + 0x348, -read::<f32>(t + 0x348).abs() - 1.0),
                    "shrink" if step % 50 == 7 => shrink(o, w),
                    "plain" if step % 2 == 1 => force(&mut saved, o + 0x748, read::<u64>(o + 0x748) & 0xffff_ffff),
                    "infinite" if step % 9 == 4 => force_f32(&mut saved, o + 0x4d0 + 4 * w, f32::INFINITY),
                    _ => {}
                }
            }
            let car = read::<usize>(t + 0x640);
            let entry = read::<usize>(o + 0x20);
            for (at, n) in [(t, TYRE), (e, 0x6f0), (o, 0x22a8), (entry, 0x200)] {
                add(&mut heap, &mut blocks, at, n);
            }
            add_car(&mut heap, &mut blocks, car);
            if car != 0 {
                add(&mut heap, &mut blocks, read(car + 0x138), 0x100);
            }
            if entry != 0 {
                add(&mut heap, &mut blocks, read(entry + 0xe8 + 8 * w), 0x330);
            }
            add_vector(&mut heap, &mut blocks, o + 0x38 + 24 * w);
            add_vector(&mut heap, &mut blocks, o + 0x98 + 24 * w);
            Open { ret, t, o, heap, blocks, saved, vec0: read(o + 0x38 + 24 * w), what: What::Body { e, dt: xmm(context, 2), calls: Vec::new(), weights: Vec::new() } }
        }
        0x6a_6fe0 => {
            let t = rcx;
            let e = record(dll, t);
            let o = if e == 0 { 0 } else { read::<usize>(e + 0x210) };
            if e != 0 && keys().split(',').any(|k| k == "warm") && read::<u8>(t + 0x64c) != 0 {
                let at = read::<usize>(o + 0x20) + 0xe0 + 4 * (read::<i32>(t + 0x628) / 2) as usize;
                force_f32(&mut saved, at, if step.is_multiple_of(2) { f32::MAX } else { read(at) });
            }
            for (at, n) in [(t, TYRE), (e, 0x6f0), (o, 0x22a8)] {
                add(&mut heap, &mut blocks, at, n);
            }
            add_car(&mut heap, &mut blocks, read(t + 0x640));
            if o != 0 {
                add(&mut heap, &mut blocks, read(o + 0x20), 0x200);
            }
            Open { ret, t, o, heap, blocks, saved, vec0: 0, what: What::Blankets { e, set: None } }
        }
        0x8c_9f50 => {
            let (o, t) = (rcx, rdx);
            let w = read::<i32>(t + 0x628) as usize;
            if keys().split(',').any(|k| k == "shrink") && step % 50 == 7 && !OPEN.with(|x| x.borrow().iter().any(|x| matches!(x.what, What::Body { .. }))) {
                shrink(o, w);
            }
            for (at, n) in [(t, TYRE), (o, 0x22a8)] {
                add(&mut heap, &mut blocks, at, n);
            }
            add_car(&mut heap, &mut blocks, read(t + 0x640));
            add_vector(&mut heap, &mut blocks, o + 0x38 + 24 * w);
            add_vector(&mut heap, &mut blocks, o + 0x98 + 24 * w);
            Open { ret, t, o, heap, blocks, saved, vec0: read(o + 0x38 + 24 * w), what: What::Sectors { dt: xmm(context, 2), weight: None } }
        }
        0x8c_9d00 => {
            let (o, t) = (rcx, rdx);
            if keys().split(',').any(|k| k == "weight") {
                force_f32(&mut saved, read::<usize>(o + 0x20) + 0x1a0 + 4 * (read::<i32>(t + 0x628) / 2) as usize, [1.0, 0.25, 3.0][step % 3]);
            }
            Open { ret, t, o, heap, blocks, saved, vec0: 0, what: What::Weight }
        }
        _ => {
            let flag = read::<u8>(context + 0xb8) != 0;
            let pos = read::<[f32; 3]>(rcx);
            let altitude = read::<f32>(dll + if flag { 0x27f_a4e0 } else { 0x27f_a488 });
            let conds = read::<usize>(dll + 0x281_4e40);
            let (ambient, road, wind) = if conds == 0 { (20.0, 20.0, 0.0) } else { (read(conds + 0x100), read(conds + 0x104), read::<f32>(conds + 0x164)) };
            let height = if flag && rdx != 0 {
                let hook: extern "C" fn(usize, *const [f32; 3]) -> f32 = std::mem::transmute(dll + 0x115_0ae0);
                hook(read(read::<usize>(rdx + 0x320) + 0xf80), &pos)
            } else {
                0.5
            };
            tally(|g| [flag, flag && rdx != 0, conds == 0, altitude.is_nan()].iter().zip(&mut g.seen[4]).for_each(|(s, n)| *n += *s as usize));
            let port = rustyac_physics::csp::air::pressure(altitude, pos[1], ambient, road, wind, height);
            Open { ret, t: 0, o: 0, heap, blocks, saved, vec0: 0, what: What::Air(port) }
        }
    };
    OPEN.with(|o| o.borrow_mut().push(open));
    crate::arm_return(ret, '+');
}

/// The body's call sites: (rva, length, what CSP passes)
const SITES: [(usize, usize); 13] = [
    (0x6a_6e60, 6),
    (0x6a_6e80, 6),
    (0x6a_6f37, 6),
    (0x6a_6f57, 6),
    (0x6a_6d7c, 5),
    (0x6a_6da5, 6),
    (0x6a_6dc2, 5),
    (0x6a_6c5c, 3),
    (0x6a_6d21, 5),
    (0x6a_6d55, 5),
    (0x6a_6e9c, 5),
    (0x6a_6e25, 5),
    (0x6a_6eaf, 5),
];
const SECTORS_LOW: usize = 0x6a_6f70;

/// At one of the body's call sites; false: not one.
pub unsafe fn site(context: usize, rva: usize) -> bool {
    let Some(&(_, len)) = SITES.iter().find(|s| s.0 == rva).or(if rva == SECTORS_LOW { Some(&(0, 5)) } else { None }) else {
        return false;
    };
    let (rcx, rdx) = (read::<usize>(context + 0x80), read::<usize>(context + 0x88));
    let x = |k| xmm(context, k);
    let call = match rva {
        0x6a_6d7c => Call::AddInput(x(1), x(2), x(3)),
        0x6a_6da5 => Call::CoreInput(x(1)),
        0x6a_6dc2 => Call::Step(x(1), x(2), x(3)),
        0x6a_6d21 => Call::LayeredInputs(rcx, x(1), x(2), x(3)),
        0x6a_6d55 => Call::LayeredAdd(rcx, x(2), x(3)),
        0x6a_6e9c => Call::LayeredStep(rcx, x(2)),
        0x6a_6e25 => Call::Blankets,
        0x6a_6eaf | SECTORS_LOW => Call::Sectors,
        // the hub's matrix (vtable +8) into rdx: kept as a Vanilla-free marker, read at the return
        0x6a_6c5c => Call::LayeredStep(usize::MAX, 0.0),
        _ => Call::Vanilla,
    };
    let at = read::<usize>(context + 0xf8);
    OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let Some(open) = o.iter_mut().rev().find(|o| matches!(o.what, What::Body { .. })) else { return };
        let What::Body { calls, .. } = &mut open.what else { return };
        let ret = at + len;
        let back = call != Call::Sectors;
        calls.push(Rec { call, ret: if back { ret } else { 0 }, before: bytes(open.t, TYRE), after: None, th_after: None, buffer: rdx });
        if back {
            crate::arm_return(ret, '+');
        }
    });
    true
}

/// At +0x6adcc0 (setTemperature's hook): its temperature for an open blankets call.
pub unsafe fn set_temperature(context: usize) {
    OPEN.with(|o| {
        if let Some(Open { what: What::Blankets { set, .. }, .. }) = o.borrow_mut().last_mut() {
            if read::<u8>(context + 0xb8) == 0xf {
                *set = Some(xmm(context, 1));
            }
        }
    });
}

/// The heap's blocks against the game's; a moved vector of the wheel (the sectors') compared by its contents
unsafe fn compare(open: &Open, w: usize, bad: &mut Vec<String>) {
    let v = open.o + 0x38 + 24 * w;
    let moved = open.o != 0 && open.heap.ptr(v) != open.vec0;
    for &(at, n) in &open.blocks {
        if moved && open.vec0 != 0 && at == open.vec0 {
            continue;
        }
        let (g, p) = (std::slice::from_raw_parts(at as *const u8, n), &open.heap.image(at)[..n]);
        let header = |i: usize| moved && at == open.o && (0x38 + 24 * w..0x50 + 24 * w).contains(&i);
        (0..n).step_by(4).filter(|&i| g[i..i + 4] != p[i..i + 4] && !header(i)).take(4).for_each(|i| bad.push(format!("{at:#x}+{i:#x} csp {:#x} port {:#x}", u32::from_le_bytes(g[i..i + 4].try_into().unwrap()), u32::from_le_bytes(p[i..i + 4].try_into().unwrap()))));
    }
    if moved {
        let (csp, port) = (read::<usize>(v), open.heap.ptr(v));
        let (nc, np) = (read::<usize>(v + 8) - csp, open.heap.ptr(v + 8) - port);
        let mut b = vec![0; np];
        open.heap.bytes(port, &mut b);
        if nc != np || bytes(csp, nc) != b || read::<usize>(v + 16) - csp != open.heap.ptr(v + 16) - port {
            bad.push(format!("the moved sectors' vector: csp {nc} bytes, port {np}, contents or capacity differ"));
        }
    }
}

/// The port's sectors' heat on `h`, CSP's weight `wt`
fn sectors(h: &mut Heap, o: usize, t: usize, dt: f32, wt: f64) -> Option<SectorsDebug> {
    sector_heat(h, o, t, dt, |_| wt)
}

/// At a return: true when it was one of this file's.
pub unsafe fn leave(dll: usize, context: usize, step: usize, at: usize) -> bool {
    // a body's call returning: the Tyre after (the hub's matrix)
    let rec = OPEN.with(|o| {
        let mut o = o.borrow_mut();
        for open in o.iter_mut().rev() {
            if let What::Body { calls, .. } = &mut open.what {
                if let Some(r) = calls.iter_mut().rev().find(|r| r.ret == at && r.after.is_none()) {
                    r.after = Some(if r.call == Call::LayeredStep(usize::MAX, 0.0) { bytes(r.buffer, 64) } else { bytes(open.t, TYRE) });
                    if let Call::LayeredInputs(th, ..) | Call::LayeredAdd(th, ..) | Call::LayeredStep(th, _) = r.call {
                        if th != usize::MAX && th != 0 {
                            r.th_after = Some((th, bytes(th, 0x330)));
                        }
                    }
                    if r.call == Call::Vanilla && keys().split(',').any(|k| k == "back") {
                        *((open.t + 0x20) as *mut f32) += 0.5;
                        r.after = Some(bytes(open.t, TYRE));
                    }
                    return true;
                }
                return false;
            }
        }
        false
    });
    // the blankets' own return is the body's call's too
    let Some(mut open) = OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let k = o.iter().rposition(|x| x.ret == at && !matches!(x.what, What::Body { .. }) || x.ret == at && !rec)?;
        Some(o.remove(k))
    }) else {
        return rec;
    };
    let mut bad = Vec::new();
    let (t, o) = (open.t, open.o);
    let w = if t == 0 { 0 } else { read::<i32>(t + 0x628) as usize };
    let page = || std::mem::transmute::<usize, extern "C" fn() -> usize>(dll + 0x72_d200)();
    let mut seen = [false; 12];
    let mut what = std::mem::replace(&mut open.what, What::Weight);
    let kind = match &mut what {
        What::Weight => {
            let csp = read::<f64>(context + 0x1a0);
            let port = weight(&crate::Process, o, t, crate::heat::last_cp);
            seen[0] = csp == 0.0;
            seen[1] = read::<i32>(o + 0x238) >= 4;
            if port.to_bits() != csp.to_bits() {
                bad.push(format!("weight csp {csp:e} port {port:e}"));
            }
            OPEN.with(|x| {
                if let Some(Open { what: What::Sectors { weight, .. }, .. }) = x.borrow_mut().last_mut() {
                    *weight = Some(csp);
                }
            });
            3
        }
        What::Air(port) => {
            let csp = xmm(context, 0);
            if port.to_bits() != csp.to_bits() {
                bad.push(format!("pressure csp {csp} port {port}"));
            }
            4
        }
        What::Blankets { e, set } => {
            if *e == 0 {
                seen[3] = true;
            } else {
                let on = open.heap.u8(t + 0x64c) != 0;
                let port = blankets(&mut open.heap, t, *e);
                seen[0] = on;
                seen[1] = on && open.heap.u8(t + 0x64c) == 0;
                seen[2] = on && set.is_some_and(|v| v != read::<f32>(t + 0x84c).min(read::<f32>(t + 0x48)));
                if port.map(f32::to_bits) != set.map(f32::to_bits) {
                    bad.push(format!("setTemperature csp {set:?} port {port:?}"));
                }
                // the rest of the Tyre is setTemperature's (+0x6adcc0, heat.rs's)
                if open.heap.u8(t + 0x64c) != read::<u8>(t + 0x64c) {
                    bad.push("the blankets' byte t+0x64c".into());
                }
            }
            1
        }
        What::Sectors { dt, weight } => {
            let grown = open.heap.ptr(o + 0x40 + 24 * w).wrapping_sub(open.heap.ptr(o + 0x38 + 24 * w)) / 4 < read::<i32>(t + 0x420) as usize;
            let count = open.heap.i32(o + 0x248);
            let port = sectors(&mut open.heap, o, t, *dt, weight.unwrap_or(f64::NAN));
            seen = [grown, count > 150, port.is_none(), false, false, false, false, false, false, false, false, false];
            if let Some(d) = port {
                let p = page();
                let mut pairs = vec![("sum", read::<u32>(p + 0xf8 + 4 * w), d.sum), ("weight", read::<u32>(p + 0x118 + 4 * w), d.weight)];
                if let Some(a) = d.average {
                    pairs.push(("average", read::<u32>(p + 0x108 + 4 * w), a));
                }
                bad.extend(pairs.into_iter().filter(|x| x.1 != x.2.to_bits()).map(|x| format!("debug {} csp {:#x} port {:#x}", x.0, x.1, x.2.to_bits())));
            }
            compare(&open, w, &mut bad);
            OPEN.with(|x| {
                if let Some(Open { what: What::Body { weights, .. }, .. }) = x.borrow_mut().last_mut() {
                    weights.push(weight.unwrap_or(f64::NAN));
                }
            });
            2
        }
        What::Body { e, dt, calls, weights } => {
            let n = read::<i32>(o + 0x238);
            let changed = calls.iter().any(|r| r.call == Call::Vanilla && r.after.as_ref().is_some_and(|a| a[0x20..0x24] != r.before[0x20..0x24]));
            let mut queue = std::collections::VecDeque::from(std::mem::take(calls));
            let mut weights = std::collections::VecDeque::from(std::mem::take(weights));
            let mut made = Vec::new();
            let (e, dt) = (*e, *dt);
            let hub_rec = queue.iter().position(|r| r.call == Call::LayeredStep(usize::MAX, 0.0)).map(|k| queue.remove(k).unwrap());
            let bad = std::cell::RefCell::new(&mut bad);
            let mut hub = || hub_rec.as_ref().and_then(|r| r.after.as_ref()).map_or([f32::NAN; 16], |b| std::array::from_fn(|i| f32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap())));
            body(&mut open.heap, t, e, dt, &mut hub, &mut |h, call| {
                made.push(call);
                let Some(r) = queue.pop_front() else {
                    bad.borrow_mut().push(format!("the port made a call CSP did not: {call:?}"));
                    return;
                };
                if r.call.bits() != call.bits() {
                    bad.borrow_mut().push(format!("call csp {:?} port {call:?}", r.call));
                }
                let mut now = vec![0; TYRE];
                h.bytes(t, &mut now);
                if let Some(i) = (0..TYRE).step_by(4).find(|&i| now[i..i + 4] != r.before[i..i + 4]) {
                    let u = |b: &[u8]| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
                    bad.borrow_mut().push(format!("Tyre before {:?}: +{i:#x} csp {:#x} port {:#x}", r.call, u(&r.before), u(&now)));
                }
                match call {
                    Call::Sectors => {
                        sectors(h, o, t, dt, weights.pop_front().unwrap_or(f64::NAN));
                    }
                    _ => {
                        h.write(t, r.after.as_deref().unwrap_or(&r.before));
                        // the layered thermals are not ported: their object as CSP left it
                        if let Some((th, b)) = &r.th_after {
                            h.write(*th, b);
                        }
                    }
                }
            });
            let bad = bad.into_inner();
            if let Some(r) = queue.front() {
                bad.push(format!("CSP made a call the port did not: {:?}", r.call));
            }
            let has = |f: fn(&Call) -> bool| made.iter().any(f);
            seen = [
                n < 1,
                n == 1,
                n >= 2,
                read::<f32>(o + 0x2210 + 4 * w) != 1.0 && n < 2,
                read::<f32>(o + 0x2210 + 4 * w) != 1.0 && n < 2 && changed,
                n >= 2 && !has(|c| matches!(c, Call::Step(..))),
                n >= 2 && read::<i32>(t + 0x58) < 5,
                n >= 2 && read::<i32>(t + 0x58) >= 6,
                n >= 3,
                has(|c| matches!(c, Call::LayeredInputs(..))),
                has(|c| *c == Call::Blankets),
                has(|c| matches!(c, Call::AddInput(..))),
            ];
            compare(&open, w, bad);
            0
        }
    };
    open.saved.iter().rev().for_each(|&(at, v)| *(at as *mut u64) = v);
    tally(|g| {
        g.calls[kind] += 1;
        seen.iter().zip(&mut g.seen[kind]).for_each(|(s, n)| *n += *s as usize);
        if !bad.is_empty() {
            g.wrong[kind] += 1;
            if g.lines.len() < 12 {
                g.lines.push(format!("  step {step} {} wheel {w}: {}", NAMES[kind], bad.join("; ")));
            }
        }
    });
    true
}

pub fn finish() -> String {
    let Some(t) = TALLY.lock().unwrap().take() else {
        return if crate::never_ran_at('+', &[0x6a_69a0, 0x6a_6fe0, 0x8c_9f50, 0x8c_9d00, 0xb1_02a0]) { "piece 10's thermal functions: armed and never ran\n".into() } else { String::new() };
    };
    let forced = std::env::var("CSP_ORACLE_THERM").ok().filter(|k| !k.is_empty()).map_or(String::new(), |k| format!(" (forced {k})"));
    let mut s = String::new();
    for k in 0..5 {
        if t.calls[k] > 0 {
            let seen = SEEN[k].iter().zip(t.seen[k]).map(|(n, c)| format!("{n} {c}")).collect::<Vec<_>>().join(", ");
            s.push_str(&format!("{} (+{:#x}): {} calls, {} differ{forced}; {seen}\n", NAMES[k], [0x6a_69a0, 0x6a_6fe0, 0x8c_9f50, 0x8c_9d00, 0xb1_02a0][k], t.calls[k], t.wrong[k]));
        }
    }
    s + &t.lines.iter().map(|l| format!("{l}\n")).collect::<String>()
}
