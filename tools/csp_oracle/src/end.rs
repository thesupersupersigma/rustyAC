// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 22: break kind `X` on the record tyre step's glue after Post RC (+0x6a449e to
//! +0x6a511d, `csp::tyre_end`). At +0x6a449e (the contact test's `je`) the oracle reads the inputs;
//! G5's calls are caught at their call sites (+0x6a4b1c the map object, +0x6a4b21 its byte, +0x6a4cec
//! row 7, +0x6a4d88 addTyreForces, +0x6a4f60 the damping force), G6's at +0x6a5045 (arm `8cae80D`
//! too for the call itself); at +0x6a511d the port runs on CSP's inputs and answers and every write
//! is compared bit for bit. CSP_ORACLE_END=1 forces, step by step in turn, what a lap may not reach
//! (see `force`); what it changes outside the step's locals is put back at the end.

use crate::read;
use rustyac_physics::csp::tyre_cast::{sine_noise, Surface};
use rustyac_physics::csp::tyre_end::{contact, debug_point, no_contact, ContactCalls, ContactIn, Ground, CLEARED};
use rustyac_physics::csp::tyre_proc::Mix;
use rustyac_physics::csp::tyre_slip::SlipIn;
use std::sync::Mutex;

const POISON: u8 = 0xa5;

#[derive(Default)]
struct G5 {
    input: Option<ContactIn<usize>>,
    n: [f32; 3],
    slot_at: usize,
    slot: Option<Mix>,
    surface: Option<Mix>,
    hub_body: usize,
    sum_at: usize,
    sum: f32,
    rec: usize,
    wheel: usize,
    /// the calls as CSP made them
    map_arg: Option<usize>,
    wet: bool,
    contact: Option<[u32; 6]>,
    forces: Option<(bool, [u32; 6], usize, u32)>,
    damping: Option<[u32; 6]>,
}

struct Open {
    tyre: usize,
    rbp: usize,
    g6: bool,
    forced: usize,
    debug: usize,
    /// the debug data's four points before
    points: [u32; 12],
    args: bool,
    g5: G5,
    saved: Vec<(usize, Vec<u8>)>,
}
static OPEN: Mutex<Vec<(u32, Open)>> = Mutex::new(Vec::new());
const BRANCHES: [&str; 22] = [
    "G5", "G6", "G6 forced", "debug point", "no debug point", "tilt", "tilt d <= -1", "hub frame", "hub frame turned", "no hub body", "+0x69ef00", "smoothed", "map", "wet", "new mix", "mix begun", "mix >= 0.3", "kind -1 noise cleared", "noise", "acs forces", "damping", "damping skipped by rbp+0x258",
];
struct Tally {
    checks: usize,
    wrong: usize,
    hits: [usize; 22],
    lines: Vec<String>,
}
static TALLY: Mutex<Tally> = Mutex::new(Tally { checks: 0, wrong: 0, hits: [0; 22], lines: Vec::new() });

unsafe fn v3(at: usize) -> [f32; 3] {
    [read(at), read(at + 4), read(at + 8)]
}
fn bits(v: [f32; 3]) -> [u32; 3] {
    v.map(f32::to_bits)
}
unsafe fn points(debug: usize) -> [u32; 12] {
    std::array::from_fn(|k| read(debug + 0x2400 + 4 * k))
}
unsafe fn put(saved: &mut Vec<(usize, Vec<u8>)>, at: usize, v: &[u8]) {
    saved.push((at, std::slice::from_raw_parts(at as *const u8, v.len()).to_vec()));
    std::ptr::copy_nonoverlapping(v.as_ptr(), at as *mut u8, v.len());
}
unsafe fn f32s(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
unsafe fn mix(at: usize) -> Mix {
    std::ptr::read_unaligned(at as *const Mix)
}
unsafe fn entry(dll: usize, index: u32) -> usize {
    if index < read::<u32>(dll + 0x281_7398) { read::<usize>(dll + 0x281_73a0) + 48 * index as usize } else { dll + 0x274_6210 }
}
fn with<R>(thread: u32, f: impl FnOnce(&mut Open) -> R) -> Option<R> {
    let mut v = OPEN.lock().unwrap();
    v.iter_mut().rev().find(|(t, _)| *t == thread).map(|(_, o)| f(o))
}

/// CSP_ORACLE_END=1: step % 16 picks what is forced: 1 G6 (ZF at the je), 2 / 3 the tilt (ext+0xb0 = 1,
/// the up axis (1,0,0) / (0,-2,0)), 4 the normal (0,.8,.6), 5 +0x69ef00 (rbp+0x98 = (.1,.99,0)), 6 the
/// smoothing (t+0x5a2 = 0, k = .3), 7-10 wet (the record's byte after +0x43acd0; 8 / 9 also the ground's
/// +0x98 = .5 and its entry kind -1 with byte 16 = 3 / 4, 10 +0x98 = .8), 11 the noise (rbp-0x6e = 0),
/// 12 the noise on a sine surface (+168 = (.01, 1)), 13 / 14 the damping (+0xb4 = .5; 14 rbp+0x258 set), 15 no debug point (t+0x654 = 1) and no hub body
/// (the hub object's byte +0x36 = 0)
fn force(step: usize) -> usize {
    if std::env::var_os("CSP_ORACLE_END").is_some() { step % 16 } else { 0 }
}

pub unsafe fn start(context: usize, dll: usize, step: usize, thread: u32) {
    let (tyre, rbp) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xa0));
    let flags = (context + 0x44) as *mut u32;
    let mut forced = force(step);
    if forced == 1 && *flags & 0x40 == 0 {
        *flags |= 0x40;
    } else if forced == 1 {
        forced = 0;
    }
    // the je is taken with ZF: r12b (the contact) was 0
    let g6 = *flags & 0x40 != 0;
    if g6 {
        for (at, n) in CLEARED {
            std::ptr::write_bytes((tyre + at) as *mut u8, POISON, n);
        }
    }
    let debug = std::mem::transmute::<usize, extern "C" fn() -> usize>(dll + 0x72_d200)();
    let mut saved = Vec::new();
    let mut g5 = G5::default();
    if !g6 {
        let ext = read::<usize>(rbp - 0x60);
        let rec = read::<usize>(ext + 0x210);
        let wheel = read::<i32>(tyre + 0x628) as usize;
        let r14 = read::<usize>(context + 0xe8);
        let mixing = read::<usize>(context + 0xe0) != 0;
        let tgt = if mixing { read::<usize>(context + 0xe0) } else { r14 };
        match forced {
            2 | 3 => {
                put(&mut saved, ext + 0xb0, &1i32.to_le_bytes());
                put(&mut saved, rbp + 0x318, &f32s(if forced == 2 { &[1.0, 0.0, 0.0] } else { &[0.0, -2.0, 0.0] }));
            }
            4 => put(&mut saved, rbp - 8, &f32s(&[0.0, 0.8, 0.6])),
            5 => put(&mut saved, rbp + 0x98, &f32s(&[0.1, 0.99, 0.0])),
            6 => {
                put(&mut saved, tyre + 0x5a2, &[0]);
                put(&mut saved, rec + 0x2260 + 4 * wheel, &0.3f32.to_le_bytes());
            }
            // the ground: the wheel's mix when one is in use (r13), else the surface
            8..=10 if tgt != 0 => put(&mut saved, tgt + 0x98, &(if forced == 10 { 0.8f32 } else { 0.5 }).to_le_bytes()),
            11 => put(&mut saved, rbp - 0x6e, &[0]),
            12 if tgt != 0 => {
                put(&mut saved, rbp - 0x6e, &[0]);
                put(&mut saved, tgt + 168, &f32s(&[0.01, 1.0]));
            }
            15 => {
                put(&mut saved, tyre + 0x654, &1i32.to_le_bytes());
                put(&mut saved, read::<usize>(tyre + 0x3a0) + 0x36, &[0]);
            }
            13 | 14 if tgt != 0 => {
                put(&mut saved, tgt + 0xb4, &0.5f32.to_le_bytes());
                if forced == 14 {
                    put(&mut saved, rbp + 0x258, &1usize.to_le_bytes());
                }
            }
            _ => {}
        }
        let slot_at = ext + 0x338 + 8 * wheel;
        let s = read::<usize>(slot_at);
        let hub_obj = read::<usize>(tyre + 0x3a0);
        let mut hub_body = 0usize;
        std::mem::transmute::<usize, extern "C" fn(usize, *mut usize) -> *mut usize>(dll + 0x5f_4420)(hub_obj, &mut hub_body);
        g5 = G5 {
            input: Some(ContactIn {
                point: v3(rbp + 0x88),
                up: v3(rbp + 0x318),
                hub: v3(rbp + 0x610),
                grid: read::<i32>(rbp - 0x10) > 0 || read::<i32>(rbp - 0x6c) > 0,
                ext_b0: read::<i32>(ext + 0xb0) != 0,
                p: v3(rbp + 0x98),
                height: read(tyre + 0x5a2),
                smooth: read(rec + 0x2260 + 4 * wheel),
                t400: v3(tyre + 0x400),
                map: read::<usize>(ext + 0x268) != 0,
                mixing,
                surface: (r14 != 0).then_some(r14),
                noise_done: read::<u8>(rbp - 0x6e) != 0,
                last338: read(rec + 0x460 + 4 * wheel),
                dt: read(read::<usize>(context + 0x98) + 0x60),
                v10: read::<i32>(tyre + 0x58) >= 10,
                hub_set: read::<usize>(rbp + 0x258) != 0,
            }),
            n: [read(rbp - 8), read(rbp - 4), read(rbp)],
            slot_at,
            slot: (s != 0).then(|| mix(s)),
            surface: (r14 != 0).then(|| mix(r14)),
            hub_body,
            sum_at: rec + 0x2240 + 4 * wheel,
            sum: read(rec + 0x2240 + 4 * wheel),
            rec,
            wheel,
            ..G5::default()
        };
    }
    OPEN.lock().unwrap().push((thread, Open { tyre, rbp, g6, forced, debug, points: points(debug), args: false, g5, saved }));
}

/// G5's call sites: +0x6a4b1c (+0x43acd0), +0x6a4b21 (after it), +0x6a4cec (row 7), +0x6a4d88
/// (addTyreForces), +0x6a4f60 (the damping force)
pub unsafe fn call(context: usize, dll: usize, at: usize, thread: u32) {
    let rsp = read::<usize>(context + 0x98);
    let (rdx, r8) = (read::<usize>(context + 0x88), read::<usize>(context + 0xb8));
    with(thread, |o| {
        let g = &mut o.g5;
        match at {
            0x6a_4b1c => g.map_arg = Some(read(rsp + 0x20)),
            0x6a_4b21 => {
                let at = g.rec + 0x2280 + g.wheel;
                if matches!(o.forced, 7..=10) {
                    put(&mut o.saved, at, &[1]);
                    // the kind -1 noise kinds: the entry of the mix's (or surface's) index
                    let r = read::<usize>(context + 0xe0);
                    let s = if r != 0 { r } else { read::<usize>(context + 0xe8) };
                    if matches!(o.forced, 8 | 9) && s != 0 {
                        let e = entry(dll, read::<u32>(s + 0x7c));
                        put(&mut o.saved, e + 14, &[0xff]);
                        put(&mut o.saved, e + 16, &[if o.forced == 8 { 3 } else { 4 }]);
                    }
                }
                g.wet = read::<u8>(at) != 0;
            }
            0x6a_4cec => g.contact = Some([bits(v3(rdx)), bits(v3(r8))].concat().try_into().unwrap()),
            // rcx the Tyre, rdx t+0x3f4, r8 t+0x400, r9 the ground (r14), [rsp+0x20] dt
            0x6a_4d88 => g.forces = Some((read::<i32>(o.tyre + 0x58) >= 10, [bits(v3(rdx)), bits(v3(r8))].concat().try_into().unwrap(), read(context + 0xc0), read(rsp + 0x20))),
            _ => g.damping = Some([bits(v3(rdx)), bits(v3(r8))].concat().try_into().unwrap()),
        }
    });
}

/// +0x6a5045: G6's call to +0x8cae80, its arguments against the port's
pub unsafe fn slip_call(context: usize, step: usize, thread: u32) {
    let mut v = OPEN.lock().unwrap();
    let Some((_, o)) = v.iter_mut().rev().find(|(t, _)| *t == thread) else { return };
    let (rsp, rbp, tyre) = (read::<usize>(context + 0x98), o.rbp, o.tyre);
    let nan = f32::from_bits(0x7fc0_1234);
    let wheel = read::<i32>(tyre + 0x628);
    let s = no_contact(SlipIn {
        wheel: wheel as usize,
        a3: nan,
        speed: nan,
        exponent: nan,
        slip: [0.0; 3],
        surface_off: false,
        count: 0,
        map_x: 0.0,
        layered: None,
        smooth: None,
    });
    let ext = read::<usize>(rbp - 0x60);
    let want = (read::<usize>(ext + 0x210), rbp + 0x18, s.a3.to_bits(), s.speed.to_bits(), s.exponent.to_bits(), wheel, read::<u32>(tyre + 0x4e8));
    let got = (read::<usize>(context + 0x80), read::<usize>(context + 0x88), read::<u32>(context + 0x1c0), read::<u32>(context + 0x1d0), read::<u32>(rsp + 0x28), read::<i32>(rsp + 0x30), read::<u32>(rsp + 0x20));
    o.args = true;
    if want != got {
        let mut t = TALLY.lock().unwrap();
        t.wrong += 1;
        if t.lines.len() < 20 {
            t.lines.push(format!("  step {step}: +0x8cae80's arguments: csp {got:x?} port {want:x?}"));
        }
    }
}

/// The port's G5 on CSP's inputs and answers: what it writes, as CSP's memory holds it
unsafe fn port_g5(dll: usize, o: &Open, hits: &mut [bool; 22]) -> (Vec<u32>, Vec<u32>, String) {
    let g = &o.g5;
    let i = g.input.unwrap();
    let tyre = o.tyre;
    let body = read::<usize>(read::<usize>(tyre + 0x640) + 0x118);
    let slot = |f: usize| move |v: [f32; 3]| {
        let f: extern "C" fn(usize, *mut f32, *const f32) -> *mut f32 = std::mem::transmute(read::<usize>(read::<usize>(g.hub_body) + f));
        let mut r = [0f32; 3];
        f(g.hub_body, r.as_mut_ptr(), v.as_ptr());
        r
    };
    let (to_local, to_world) = (slot(0x68), slot(0x60));
    let turned = std::cell::Cell::new(false);
    let to_world_seen = |v: [f32; 3]| {
        turned.set(true);
        to_world(v)
    };
    let surface_bytes = g.surface;
    let mut slot_now = g.slot;
    let mut map_arg = None;
    let (mut contact_arg, mut forces_arg) = (None, None);
    let globals = (read::<u8>(dll + 0x280_3216) != 0, read::<u8>(dll + 0x280_3215) != 0);
    let noise_seen = std::cell::Cell::new(false);
    let out = contact(
        &i,
        g.n,
        &mut slot_now,
        ContactCalls {
            hub_body: (g.hub_body != 0).then_some((&to_local as &dyn Fn([f32; 3]) -> [f32; 3], &to_world_seen as &dyn Fn([f32; 3]) -> [f32; 3])),
            bytes: &|_| surface_bytes.expect("the surface was read at the start"),
            map: &mut |a| {
                map_arg = Some(a);
                g.wet
            },
            entry: &|index| std::ptr::read_unaligned(entry(dll, index) as *const [u8; 48]),
            noise: &|m, point| {
                noise_seen.set(true);
                let f = |at: usize| f32::from_le_bytes(m[at..at + 4].try_into().unwrap());
                let e = std::ptr::read_unaligned(entry(dll, u32::from_le_bytes(m[124..128].try_into().unwrap())) as *const [u8; 48]);
                let s = Surface {
                    sin_height: f(168),
                    sin_length: f(172),
                    granularity: f(184),
                    kind: e[14] as i8,
                    noise_ok: e[17] != 0,
                    sinks: e[18] != 0,
                    octaves: e[15] as i8,
                    persistence: f32::from_le_bytes(e[8..12].try_into().unwrap()),
                };
                sine_noise(read(tyre + 0x10), globals.0, globals.1, &s, point, &mut [0.0; 3])
            },
            contact: &mut |p, n| {
                contact_arg = Some([bits(p), bits(n)].concat());
                read(tyre + 0x338)
            },
            forces: &mut |v10, p, n, gr, dt| forces_arg = Some((v10, [bits(p), bits(n)].concat(), gr, dt.to_bits())),
            body: (
                &|| {
                    let f: extern "C" fn(usize, *mut f32) -> *mut f32 = std::mem::transmute(read::<usize>(read::<usize>(body) + 0x78));
                    let mut r = [0f32; 3];
                    f(body, r.as_mut_ptr());
                    r
                },
                &|| {
                    let f: extern "C" fn(usize) -> f32 = std::mem::transmute(read::<usize>(read::<usize>(body) + 0x28));
                    f(body)
                },
            ),
        },
    );
    let slot_ptr = read::<usize>(g.slot_at);
    let ptr = |gr: Ground<usize>| match gr {
        Ground::Mix => slot_ptr,
        Ground::Surface(s) => s.unwrap_or(0),
    };
    let rec = g.rec;
    let w = g.wheel;
    let dd = {
        let n = g.n;
        (n[1] * i.up[1] + n[0] * i.up[0]) + n[2] * i.up[2]
    };
    // as the port's compares: a NaN tilts
    let tilt = dd.partial_cmp(&f32::from_bits(0x3f75_c28f)) != Some(std::cmp::Ordering::Greater) && !(i.grid && !i.ext_b0);
    for (k, h) in [
        (5, tilt),
        (6, tilt && dd.partial_cmp(&-1.0) != Some(std::cmp::Ordering::Greater)),
        (7, !tilt && g.hub_body != 0),
        (8, turned.get()),
        (9, !tilt && g.hub_body == 0),
        (10, !(i.p[1] == 1.0 || i.p[1].is_nan())),
        (11, i.height == 0 && !(i.smooth == 0.0 || i.smooth.is_nan())),
        (12, i.map),
        (13, g.wet),
        (14, g.wet && !i.mixing && g.slot.is_none()),
        (15, g.wet && !i.mixing && g.slot.is_some()),
        (16, out.t410 == Ground::Mix),
        (18, noise_seen.get() && out.noise.is_some_and(|h| h != 0.0)),
        (19, !i.v10),
        (20, out.damping.is_some()),
        (21, i.hub_set && out.damping.is_none() && o.forced == 14),
    ] {
        hits[k] |= h;
    }
    // forced 8: the mix's entry is kind -1 with byte 16 = 3, so +0xa8 is cleared
    hits[17] |= o.forced == 8 && out.t410 == Ground::Mix;
    // the slot's bytes: +136..+144 hold a CSP stack address when +0x6f06d0 made it this step
    let created = g.slot.is_none() && slot_now.is_some();
    let slot_bits = |m: Option<Mix>| -> Vec<u32> {
        m.map_or(vec![0], |mut m| {
            if created {
                m[136..144].fill(0);
            }
            m.chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect()
        })
    };
    let csp_slot = (slot_ptr != 0).then(|| mix(slot_ptr));
    let mut want = Vec::new();
    want.extend(bits(out.normal));
    want.push(ptr(out.t410) as u32);
    want.extend(bits(out.t3f4));
    want.extend(bits(out.t400));
    want.push(out.noise.map_or(g.sum, |h| h + g.sum).to_bits());
    want.extend(bits(out.rate));
    want.extend(slot_bits(slot_now));
    want.push(map_arg.flatten().map_or(0, ptr) as u32);
    want.extend(contact_arg.unwrap_or_default());
    if let Some((v10, a, gr, dt)) = forces_arg {
        want.extend([v10 as u32, ptr(gr) as u32, dt]);
        want.extend(a);
    }
    want.extend(out.damping.map_or(vec![], |f| [bits(f), [0; 3]].concat()));
    let rbp = o.rbp;
    let mut got = Vec::new();
    got.extend(bits([read(rbp - 8), read(rbp - 4), read(rbp)]));
    got.push(read::<usize>(tyre + 0x410) as u32);
    got.extend(bits(v3(tyre + 0x3f4)));
    got.extend(bits(v3(tyre + 0x400)));
    got.push(read(g.sum_at));
    got.extend([read::<u32>(rec + 0x480 + 4 * w), read(rec + 0x470 + 4 * w), read(rec + 0x460 + 4 * w)]);
    got.extend(slot_bits(csp_slot));
    got.push(g.map_arg.unwrap_or(0) as u32);
    got.extend(g.contact.map_or(vec![], |c| c.to_vec()));
    if let Some((v10, a, gr, dt)) = g.forces {
        got.extend([v10 as u32, gr as u32, dt]);
        got.extend(a);
    }
    got.extend(g.damping.map_or(vec![], |c| c.to_vec()));
    (want, got, format!("{i:?} n {:?}", g.n))
}

pub unsafe fn end(context: usize, dll: usize, step: usize, thread: u32) {
    let o = {
        let mut v = OPEN.lock().unwrap();
        let Some(k) = v.iter().rposition(|(t, _)| *t == thread) else { return };
        v.remove(k).1
    };
    let tyre = o.tyre;
    let wheel = read::<i32>(tyre + 0x628);
    let point = debug_point(read::<i32>(tyre + 0x654), wheel);
    let mut want_points = o.points;
    if let Some(at) = point {
        let body = read::<usize>(read::<usize>(tyre + 0x640) + 0x118);
        let f: extern "C" fn(usize, *mut f32, *const f32) -> *mut f32 = std::mem::transmute(read::<usize>(read::<usize>(body) + 0x58));
        let mut r = [0f32; 3];
        let p = v3(tyre + 0x3f4);
        f(body, r.as_mut_ptr(), p.as_ptr());
        let k = (at - 0x2400) / 4;
        want_points[k..k + 3].copy_from_slice(&bits(r));
    }
    let mut hits = [false; 22];
    let (g5_want, g5_got, what) = if o.g6 { (vec![], vec![], String::new()) } else { port_g5(dll, &o, &mut hits) };
    for (at, v) in o.saved.iter().rev() {
        std::ptr::copy_nonoverlapping(v.as_ptr(), *at as *mut u8, v.len());
        // +0x6a4ec6 loaded rbp+0x258 into r13, which the step's end goes on using
        if *at == o.rbp + 0x258 {
            *((context + 0xe0) as *mut usize) = read(*at);
        }
    }
    let cleared: Vec<u64> = CLEARED.iter().map(|&(at, n)| if n == 8 { read::<u64>(tyre + at) } else { read::<u32>(tyre + at) as u64 }).collect();
    let want = (want_points, if o.g6 { vec![0; 7] } else { cleared.clone() }, o.g6, g5_want);
    let got = (points(o.debug), cleared, o.args, g5_got);
    for (k, h) in [!o.g6, o.g6 && o.forced != 1, o.forced == 1, point.is_some(), point.is_none()].into_iter().enumerate() {
        hits[k] = h;
    }
    let mut t = TALLY.lock().unwrap();
    t.checks += 1;
    for (k, h) in hits.into_iter().enumerate() {
        t.hits[k] += h as usize;
    }
    if want != got {
        t.wrong += 1;
        if t.lines.len() < 20 {
            t.lines.push(format!("  step {step}: wheel {wheel} g6 {} forced {} {what}: csp {got:x?} port {want:x?}", o.g6, o.forced));
        }
    }
}

pub fn finish() -> String {
    let t = TALLY.lock().unwrap();
    if t.checks == 0 {
        return if crate::never_ran('X') { "tyre end (+0x6a449e): FAILED, armed and never ran\n".to_string() } else { String::new() };
    }
    let mut s = format!("tyre end (+0x6a449e): {} calls, {} differ from the port's csp::tyre_end\n", t.checks, t.wrong);
    let ran: Vec<String> = BRANCHES.iter().zip(t.hits).map(|(n, h)| format!("{n} {h}")).collect();
    s.push_str(&format!("  branches: {}\n", ran.join(", ")));
    t.lines.iter().for_each(|l| s.push_str(&format!("{l}\n")));
    s
}
