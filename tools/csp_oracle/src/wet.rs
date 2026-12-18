// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 40: CSP's wet grip +0x8cc4c0 against `csp::tyre_wet::wet_grip`, kind `%` (with
//! row8.rs) at its entry, at its push (+0x8cce3e) and at its return (+0x6a66d7, the dirt hook's). At the
//! entry the car, record e, its object, the compound entries, the tread lists and CSP's water trails are
//! copied and the port runs on the copies; at the return every byte of them, the trails, the push and
//! the numbers for the drawn state and the debug page are compared.
//! CSP_ORACLE_WET=key,...: water (t+0x54 on all wheels, 0.1 to 10 mm by the step), rain (the weather's
//! +0x20 = 1), third (the front wheel says it is wheel 3 in every 16th step: CSP's refresh of the bounds,
//! which it never reaches), live (the trails marked in use, their bounds open), fixed (the exponent's
//! debug value 0.5), source (its source, null here, a made-up
//! one), noload (the front wheel's load 0), dust (t+0x419 = 100),
//! bare (no tread list), jump (the last place 200 m off), cars (with two cars:
//! CSP's avatar list, both this car's, each car's trail copied to the other), off (byte e+0xb6 clear).

use crate::dload::{din, force, force_f32};
use crate::read;
use rustyac_physics::csp::heap::{Heap, Mem};
use rustyac_physics::csp::tyre_d::d;
use rustyac_physics::csp::tyre_wet::{wet_grip, Trails, Wet, WetEnv};
use std::cell::RefCell;
use std::sync::Mutex;

type Push = ([f32; 3], [f32; 3]);
struct Open {
    o: usize,
    t: usize,
    heap: Heap,
    blocks: Vec<(usize, usize)>,
    trails: Trails,
    out: Option<Wet>,
    push: Option<Push>,
    csp_push: Option<Push>,
    saved: Vec<(usize, u64)>,
}
thread_local!(static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) });

#[derive(Default)]
struct Tally {
    calls: usize,
    wrong: usize,
    /// off, rear wheels, water left above 0, a trail cleared some, in use, push, exponent given, no avatar
    seen: [usize; 8],
    lines: Vec<String>,
}
static TALLY: Mutex<Option<Tally>> = Mutex::new(None);

/// CSP's car avatar for record e (+0x7f1170)
unsafe fn avatar(dll: usize, e: usize) -> usize {
    let g = read::<usize>(dll + 0x281_7d90);
    if g != 0 {
        return std::mem::transmute::<usize, extern "C" fn(usize) -> usize>(dll + 0xf3_2f00)(g);
    }
    read::<usize>(read::<usize>(dll + 0x282_13d8) + 8 * read::<i32>(e + 0xb0) as usize)
}

/// The rain, the cars' places, the exponent's globals and its source
pub(crate) type World = (f32, Vec<[f32; 3]>, [f32; 3], Option<[f32; 2]>);

/// What the wet grip reads of CSP's world for record `e`
pub(crate) unsafe fn world(dll: usize, e: usize) -> World {
    let (b, end) = (read::<usize>(dll + 0x282_13d8), read::<usize>(dll + 0x282_13e0));
    let cars = (b..end).step_by(8).map(|at| read::<[f32; 3]>(read::<usize>(read::<usize>(read::<usize>(at)) + 0x1168) + 0x1120)).collect();
    let source = read::<usize>(avatar(dll, e) + 8);
    let feel = [0x274_62a8, 0x274_62ac, 0x274_62b0].map(|at| read(dll + at));
    (read(read::<usize>(dll + 0x282_1430) + 0x20), cars, feel, (source != 0).then(|| [read(source + 0x1c), read(source + 0x28)]))
}

pub(crate) unsafe fn trail_words(dll: usize) -> Vec<u32> {
    let (b, e) = (read::<usize>(dll + 0x281_77c0), read::<usize>(dll + 0x281_77c8));
    std::slice::from_raw_parts(b as *const u32, (e - b) / 4).to_vec()
}

/// The word holding the byte at `at` with it set
unsafe fn byte(saved: &mut Vec<(usize, u64)>, at: usize, v: u8) {
    force(saved, at, (read::<u64>(at) & !0xff) | v as u64);
}

pub unsafe fn enter(dll: usize, context: usize, step: usize) {
    let (o, t) = (read::<usize>(context + 0x80), read::<usize>(context + 0x88));
    let (e, car) = (read::<usize>(o), read::<usize>(t + 0x640));
    let w = read::<i32>(t + 0x628) as usize;
    let front = car + 0xb28 + 0x858 * (w & 1);
    let trails = read::<usize>(dll + 0x281_77c0) + 0x560 * read::<u32>(car + 0x3238) as usize;
    let mut saved = Vec::new();
    for key in std::env::var("CSP_ORACLE_WET").unwrap_or_default().split(',') {
        match key {
            "water" => force_f32(&mut saved, t + 0x54, [0.0001, 0.0004, 0.0007, 0.0015, 0.004, 0.01][step / 40 % 6]),
            "rain" => force_f32(&mut saved, read::<usize>(dll + 0x282_1430) + 0x20, 1.0),
            "third" if w > 1 && step.is_multiple_of(16) => force_f32(&mut saved, front + 0x628, f32::from_bits(3)),
            "live" => {
                ((trails + 0x555) as *mut u8).write(1);
                ((trails + 0x540) as *mut [f32; 4]).write([-1e9, -1e9, 1e9, 1e9]);
            }
            "fixed" => force_f32(&mut saved, dll + 0x274_62a8, 0.5),
            "source" => {
                static MADE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
                let at = *MADE.get_or_init(|| Box::leak(Box::new([0f32; 16])).as_ptr() as usize);
                ((at + 0x1c) as *mut f32).write([0.0, 0.6, 1.0][step % 3]);
                ((at + 0x28) as *mut f32).write([0.9, 0.97, 0.98, 1.0][step % 4]);
                force(&mut saved, avatar(dll, e) + 8, at as u64);
            }
            "noload" if w > 1 => force_f32(&mut saved, front + 0x2ec, 0.0),
            "cars" => {
                // CSP's avatar list, which this host leaves empty: every car's avatar points to this car, so a
                // trail of the other one, as fresh, is near
                static MADE: std::sync::OnceLock<[usize; 3]> = std::sync::OnceLock::new();
                let [a, list, end] = *MADE.get_or_init(|| {
                    let a = Vec::leak(vec![0u64; 0x1170 / 8]).as_ptr() as usize;
                    let object = Vec::leak(vec![a as u64]).as_ptr() as u64;
                    let list = Vec::leak(vec![object; 2]).as_ptr() as usize;
                    [a, list, list + 16]
                });
                ((a + 0x1168) as *mut usize).write(car);
                force(&mut saved, dll + 0x282_13d8, list as u64);
                force(&mut saved, dll + 0x282_13e0, end as u64);
                let first = read::<usize>(dll + 0x281_77c0);
                if step % 100 == 99 && w == 3 {
                    std::ptr::copy_nonoverlapping(trails as *const u8, (2 * first + 0x560 - trails) as *mut u8, 0x554);
                }
                ((2 * first + 0x560 - trails + 0x555) as *mut u8).write((step / 64 % 2) as u8);
            }
            "dust" => byte(&mut saved, t + 0x419, 100),
            "bare" => force(&mut saved, o + 0x40 + 24 * w, read::<u64>(o + 0x38 + 24 * w)),
            "jump" if w > 1 && step.is_multiple_of(50) => ((trails + 0x150 * (w - 2) + 0x148) as *mut f32).write(1e4),
            "off" => byte(&mut saved, e + 0xb6, 0),
            _ => {}
        }
    }
    let (mut heap, mut blocks) = (Heap::default(), Vec::new());
    let (base, end) = (read::<usize>(o + 8), read::<usize>(o + 0x10));
    let (list, last) = (read::<usize>(o + 0x38 + 24 * w), read::<usize>(o + 0x40 + 24 * w));
    for (at, n) in [(car, 0x3ea0), (e, 0x6f0), (o, 0x22a8), (base, end - base), (list, last - list)] {
        if n != 0 {
            heap.copy(at, std::slice::from_raw_parts(at as *const u8, n));
            blocks.push((at, n));
        }
    }
    let (rain, cars, feel, avatar) = world(dll, e);
    let trails = std::sync::Mutex::new(Trails(trail_words(dll)));
    let push = RefCell::new(None);
    let env = WetEnv {
        dy: &|load| d(&din(dll, t, false, load)),
        surface: &|at| read::<f32>(at + 0x90),
        grip: read(read::<usize>(read::<usize>(car + 0x138) + 0x198) + 0x128),
        rain,
        cars: &cars,
        trails: &trails,
        feel,
        avatar,
        push: &|f, at| *push.borrow_mut() = Some((f, at)),
    };
    let out = wet_grip(&mut heap, &env, o, t);
    let seen = [
        out.is_none(),
        out.is_some() && w > 1,
        out.is_some_and(|x| x.water > 0.0),
        out.is_some_and(|x| x.water < heap.f32(t + 0x54)),
        trails.lock().unwrap().0.iter().skip(0x155).step_by(0x158).any(|b| b & 0xff00 != 0),
        push.borrow().is_some(),
        out.is_some() && w < 2 && env.feel[0] != 0.0,
        out.is_some() && w < 2 && env.avatar.is_none(),
    ];
    let mut tally = TALLY.lock().unwrap();
    let tally = tally.get_or_insert_with(Tally::default);
    tally.calls += 1;
    seen.iter().zip(&mut tally.seen).for_each(|(s, n)| *n += *s as usize);
    let push = push.into_inner();
    let trails = trails.into_inner().unwrap();
    OPEN.with(|x| *x.borrow_mut() = Some(Open { o, t, heap, blocks, trails, out, push, csp_push: None, saved }));
}

/// +0x8cce3e, the hub's addForceAtPos: the force rdx, the place r8
pub unsafe fn push(context: usize) {
    OPEN.with(|o| {
        if let Some(o) = o.borrow_mut().as_mut() {
            o.csp_push = Some((read(read::<usize>(context + 0x88)), read(read::<usize>(context + 0xb8))));
        }
    });
}

pub unsafe fn leave(dll: usize, step: usize) {
    let Some(x) = OPEN.with(|o| o.borrow_mut().take()) else { return };
    let mut bad = Vec::new();
    for &(at, n) in &x.blocks {
        let (g, p) = (std::slice::from_raw_parts(at as *const u8, n), &x.heap.image(at)[..n]);
        (0..n).step_by(4).filter(|&i| g[i..i + 4] != p[i..i + 4]).take(4).for_each(|i| bad.push(format!("{:#x}+{i:#x}", at)));
    }
    let trails = trail_words(dll);
    (0..trails.len()).filter(|&i| trails[i] != x.trails.0[i]).take(4).for_each(|i| bad.push(format!("trail word {i:#x} {:#x}/{:#x}", trails[i], x.trails.0[i])));
    let bits = |p: Option<Push>| p.map(|(f, at)| [f, at].map(|v| v.map(f32::to_bits)));
    if bits(x.push) != bits(x.csp_push) {
        bad.push(format!("push (CSP/port) {:?}/{:?}", x.csp_push, x.push));
    }
    if let Some(out) = x.out {
        let (e, w) = (read::<usize>(x.o), read::<i32>(x.t + 0x628) as usize);
        let mut pairs = vec![("tread", read::<u32>(read::<usize>(avatar(dll, e) + 0x548) + 232 * w + 0x5cc), out.tread)];
        if read::<i32>(e + 0xb0) == 0 {
            let page = std::mem::transmute::<usize, extern "C" fn() -> usize>(dll + 0x72_d200)();
            pairs.extend([("water", read(page + 0x254 + 4 * w), out.water), ("road", read(page + 0x244 + 4 * w), out.road)]);
        }
        bad.extend(pairs.into_iter().filter(|p| p.1 != p.2.to_bits()).map(|p| format!("{} {:#x}/{:#x}", p.0, p.1, p.2.to_bits())));
    }
    x.saved.iter().rev().for_each(|&(at, v)| *(at as *mut u64) = v);
    if !bad.is_empty() {
        let mut g = TALLY.lock().unwrap();
        let tally = g.as_mut().expect("a call is open");
        tally.wrong += 1;
        if tally.lines.len() < 8 {
            tally.lines.push(format!("  step {step} wheel {}: {}", read::<i32>(x.t + 0x628), bad.join("; ")));
        }
    }
}

pub fn finish() -> String {
    let Some(t) = TALLY.lock().unwrap().take() else {
        return if crate::never_ran_at('%', &[0x8c_c4c0]) { "wet grip (+0x8cc4c0): armed and never ran\n".into() } else { String::new() };
    };
    let names = ["off", "rear", "water left", "cleared by a trail", "trails in use", "push", "exponent given", "no source"];
    let forced = std::env::var("CSP_ORACLE_WET").map_or(String::new(), |k| format!(" (forced {k})"));
    format!(
        "wet grip (+0x8cc4c0): {} calls, {} differ{forced}; {}\n{}",
        t.calls,
        t.wrong,
        names.iter().zip(t.seen).map(|(n, c)| format!("{n} {c}")).collect::<Vec<_>>().join(", "),
        t.lines.iter().map(|l| format!("{l}\n")).collect::<String>()
    )
}
