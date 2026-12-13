// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 19: break kind `Q` on the record tyre step's "Post RC" block (+0x6a3f27 to
//! +0x6a449b, `csp::tyre_post`). At +0x6a3f27 the oracle reads the block's inputs (the Tyre in r15,
//! the contact flag in r12b, the surface in r14, the step's locals off rbp) and marks the straight-down
//! probe's answer; at +0x6a4109 it keeps the first cast's answer (the hit vector in rbx or the track
//! caster's record at rbp+0x2d0); at +0x6a449b the port runs on CSP's inputs with CSP's cast answers
//! and every write (the height byte, the Tyre's fields, the locals, the record's sum and the global)
//! is compared bit for bit. CSP_ORACLE_POST=1 forces, step by step in turn, what a lap may not reach:
//! no contact at entry, the track caster's first cast, a far contact, a tipped up axis, no first
//! point, a noise to add, sinking surfaces; each put back at the third break.

use crate::read;
use rustyac_physics::csp::tyre_post::{post, Found, Post, PostIn};
use std::sync::Mutex;

/// The reset fields: offset and size.
const RESET: [(usize, usize); 6] = [(0x410, 8), (0x314, 4), (0x300, 8), (0x31c, 8), (0x2e8, 8), (0x604, 8)];
const POISON: u8 = 0xa5;

struct Open {
    tyre: usize,
    rbp: usize,
    input: PostIn,
    locals: Post<usize>,
    /// the Tyre's +0x3f4 and +0x3e8 (12 bytes each), the reset fields, the record's sum
    t3f4: [u32; 3],
    t3e8: [u32; 3],
    reset: [u64; 6],
    sum_at: usize,
    sum: f32,
    global_at: usize,
    probe_byte: u8,
    /// the first cast's answer (+0x6a4109)
    first: Option<Found<usize>>,
    first_dist: f32,
    /// the cast's captures after it (cap[80], cap[88])
    after: ([f32; 3], f32),
    mid: bool,
    saved: Vec<(usize, Vec<u8>)>,
}
static OPEN: Mutex<Vec<(u32, Open)>> = Mutex::new(Vec::new());
const BRANCHES: [&str; 14] =
    ["contact at entry", "track caster first", "cast hit", "cast miss", "sinks", "first point from hit", "far", "tipped", "no first point", "probe hit", "probe miss", "t+0x3e8", "noise", "254"];
struct Tally {
    checks: usize,
    wrong: usize,
    hits: [usize; 14],
    lines: Vec<String>,
}
static TALLY: Mutex<Tally> = Mutex::new(Tally { checks: 0, wrong: 0, hits: [0; 14], lines: Vec::new() });

unsafe fn v3(at: usize) -> [f32; 3] {
    [read(at), read(at + 4), read(at + 8)]
}
fn bits(v: [f32; 3]) -> [u32; 3] {
    v.map(f32::to_bits)
}
unsafe fn put(saved: &mut Vec<(usize, Vec<u8>)>, at: usize, v: &[u8]) {
    saved.push((at, std::slice::from_raw_parts(at as *const u8, v.len()).to_vec()));
    std::ptr::copy_nonoverlapping(v.as_ptr(), at as *mut u8, v.len());
}
/// +0x6f06a0: the surface's CSP table entry
pub(crate) unsafe fn entry(dll: usize, s: usize) -> usize {
    let i = read::<u32>(s + 124);
    if i < read::<u32>(dll + 0x281_7398) { read::<usize>(dll + 0x281_73a0) + 48 * i as usize } else { dll + 0x274_6210 }
}

pub unsafe fn start(context: usize, dll: usize, step: usize, thread: u32) {
    let (tyre, rbp) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xa0));
    let mut saved = Vec::new();
    if std::env::var_os("CSP_ORACLE_POST").is_some() {
        let k = step % 8;
        if matches!(k, 1 | 2 | 7) {
            // no contact at entry (r12b)
            *((context + 0xd8) as *mut u8) = 0;
        }
        if k == 2 {
            put(&mut saved, dll + 0x280_31fc, &[1]);
            put(&mut saved, dll + 0x280_31ff, &[2]);
        }
        if k == 3 {
            put(&mut saved, tyre + 0x10, &0.001f32.to_le_bytes());
        }
        if k == 4 {
            put(&mut saved, rbp + 0x5f0, &[1f32.to_le_bytes(), 0f32.to_le_bytes(), 0f32.to_le_bytes()].concat());
        }
        if k == 5 {
            ((rbp + 0xd8) as *mut f32).write_unaligned(f32::MAX);
        }
        if k == 6 || k == 7 {
            ((rbp + 0x194) as *mut f32).write_unaligned(0.001);
        }
        if k == 7 {
            // every surface sinks, by 3 cm
            let n = read::<u32>(dll + 0x281_7398) as usize;
            let table = read::<usize>(dll + 0x281_73a0);
            (0..n).for_each(|i| put(&mut saved, table + 48 * i + 18, &[1]));
            put(&mut saved, dll + 0x274_6210 + 18, &[1]);
            put(&mut saved, rbp + 0x218, &0.03f32.to_le_bytes());
        }
    }
    let ext = read::<usize>(rbp - 0x60);
    let wheel = read::<i32>(tyre + 0x628) as usize;
    let car = read::<i32>(read::<usize>(tyre + 0x640) + 0x3238) as usize;
    let input = rustyac_physics::csp::tyre_post::with_mem(&crate::Process, tyre, PostIn {
        wheel: v3(rbp + 0x40),
        up: v3(rbp + 0x5f0),
        mode2: read::<u8>(dll + 0x280_31fc) != 0 && read::<u8>(dll + 0x280_31ff) == 2,
        sink: read(rbp + 0x218),
        ..PostIn::default()
    });
    let r14 = read::<usize>(context + 0xe8);
    let locals = Post {
        found: read::<u8>(context + 0xd8) != 0,
        contact: v3(rbp + 0x88),
        normal: [read(rbp - 8), read(rbp - 4), read(rbp)],
        surface: (r14 != 0).then_some(r14),
        first_point: v3(rbp + 0xd8),
        first_noise: read(rbp + 0x194),
    };
    let sum_at = read::<usize>(ext + 0x210) + 0x2240 + 4 * wheel;
    let probe_byte = read::<u8>(rbp + 0x5d0);
    *((rbp + 0x5d0) as *mut u8) = POISON;
    let open = Open {
        tyre,
        rbp,
        input,
        locals,
        t3f4: bits(v3(tyre + 0x3f4)),
        t3e8: bits(v3(tyre + 0x3e8)),
        reset: RESET.map(|(at, n)| if n == 8 { read::<u64>(tyre + at) } else { read::<u32>(tyre + at) as u64 }),
        sum_at,
        sum: read(sum_at),
        global_at: dll + 0x281_55f0 + 4 * (wheel + 4 * car),
        probe_byte,
        first: None,
        first_dist: 0.0,
        after: ([0.0; 3], 0.0),
        mid: false,
        saved,
    };
    OPEN.lock().unwrap().push((thread, open));
}

/// +0x6a4109: the first cast has answered (found, or the track caster's record either way).
pub unsafe fn mid(context: usize, thread: u32) {
    let mut v = OPEN.lock().unwrap();
    let Some((_, o)) = v.iter_mut().rev().find(|(t, _)| *t == thread) else { return };
    let rbp = o.rbp;
    let s = read::<usize>(rbp + 0x2d0);
    o.mid = true;
    o.after = (v3(rbp + 0xd8), read(rbp + 0x194));
    if o.input.mode2 {
        o.first = (read::<u8>(rbp + 0x2f0) != 0).then(|| Found { surface: (s != 0).then_some(s), point: v3(rbp + 0x2d8), normal: v3(rbp + 0x2e4) });
    } else {
        // the hit vector (rbx) entry 0: mesh, normal, distance; the surface the mesh gave
        let hit = read::<usize>(read::<usize>(context + 0x90));
        o.first = Some(Found { surface: (s != 0).then_some(s), point: [0.0; 3], normal: v3(hit + 8) });
        o.first_dist = read(hit + 0x14);
    }
}

pub unsafe fn end(context: usize, dll: usize, step: usize, thread: u32) {
    let o = {
        let mut v = OPEN.lock().unwrap();
        let Some(k) = v.iter().rposition(|(t, _)| *t == thread) else { return };
        v.remove(k).1
    };
    let (tyre, rbp) = (o.tyre, o.rbp);
    let probed = read::<u8>(rbp + 0x5d0) != POISON;
    let second = (read::<u8>(rbp + 0x5d0) == 1).then(|| v3(rbp + 0x5b8));
    let mut l = o.locals;
    let (mut casts, mut probes) = (0, 0);
    let (sank, tipped) = (std::cell::Cell::new(false), std::cell::Cell::new(false));
    let body = read::<usize>(read::<usize>(tyre + 0x640) + 0x118);
    let out = post(
        &o.input,
        &mut l,
        &mut |_, _, point, noise| {
            casts += 1;
            // a miss jumps past +0x6a4109: the captures are then as the block found them
            if o.mid {
                (*point, *noise) = o.after;
            }
            o.first.map(|f| (f.surface, f.normal, o.first_dist))
        },
        &mut |_, _| {
            probes += 1;
            if o.input.mode2 && probes == 1 {
                o.first
            } else {
                second.map(|point| Found { surface: None, point, normal: [0.0; 3] })
            }
        },
        &|s| {
            let r = read::<u8>(entry(dll, s) + 18) != 0;
            sank.set(r && o.input.sink != 0.0);
            r
        },
        &|v| {
            let f: extern "C" fn(usize, *mut f32, *const f32) -> *mut f32 = std::mem::transmute(read::<usize>(read::<usize>(body) + 0x68));
            let mut r = [0f32; 3];
            f(body, r.as_mut_ptr(), v.as_ptr());
            tipped.set(r[1] < 0.2 || r[1].is_nan());
            r
        },
    );
    // the port asked for the down probe exactly when CSP made it
    let port_probed = probes > usize::from(o.input.mode2 && !o.locals.found);
    let want_reset = RESET.map(|(at, n)| if out.reset { 0 } else { o.reset[RESET.iter().position(|r| r.0 == at).unwrap()] & if n == 8 { u64::MAX } else { u32::MAX as u64 } });
    let want = (
        out.height,
        out.t3f4.map_or(o.t3f4, bits),
        out.t3e8.map_or(o.t3e8, bits),
        want_reset,
        (l.found, l.surface.unwrap_or(0), bits(l.contact), bits(l.normal), bits(l.first_point)),
        (out.noise.map_or(o.sum, |n| n + o.sum).to_bits(), l.first_noise.to_bits(), port_probed),
    );
    let got = (
        read::<u8>(tyre + 0x5a2),
        bits(v3(tyre + 0x3f4)),
        bits(v3(tyre + 0x3e8)),
        RESET.map(|(at, n)| if n == 8 { read::<u64>(tyre + at) } else { read::<u32>(tyre + at) as u64 }),
        (read::<u8>(context + 0xd8) != 0, read::<usize>(context + 0xe8), bits(v3(rbp + 0x88)), bits([read(rbp - 8), read(rbp - 4), read(rbp)]), bits(v3(rbp + 0xd8))),
        (read::<u32>(o.sum_at), read::<u32>(o.global_at), probed),
    );
    if !probed {
        *((rbp + 0x5d0) as *mut u8) = o.probe_byte;
    }
    for (at, v) in o.saved.iter().rev() {
        std::ptr::copy_nonoverlapping(v.as_ptr(), *at as *mut u8, v.len());
    }
    let i = &o.input;
    let first_unset = |v: f32| v == f32::MAX || v.is_nan();
    let (dx, dz) = (l.contact[0] - i.wheel[0], l.contact[2] - i.wheel[2]);
    let far = dz * dz + dx * dx >= (i.t10 + i.t10) * (i.t10 + i.t10);
    let mut t = TALLY.lock().unwrap();
    t.checks += 1;
    for (k, hit) in [
        o.locals.found,
        !o.locals.found && i.mode2,
        !o.locals.found && !i.mode2 && o.first.is_some(),
        !o.locals.found && !i.mode2 && o.first.is_none(),
        sank.get(),
        !o.locals.found && l.found && first_unset(o.locals.first_point[0]),
        far,
        !far && tipped.get(),
        !far && !tipped.get() && port_probed,
        port_probed && second.is_some(),
        port_probed && second.is_none(),
        out.t3e8.is_some(),
        out.noise.is_some(),
        out.height == 254,
    ]
    .into_iter()
    .enumerate()
    {
        t.hits[k] += hit as usize;
    }
    if want != got || casts > 1 {
        t.wrong += 1;
        if t.lines.len() < 20 {
            t.lines.push(format!("  step {step}: {i:?} {:?}: csp {got:?} port {want:?} casts {casts} mid {}", o.locals, o.mid));
        }
    }
}

pub fn finish() -> String {
    let t = TALLY.lock().unwrap();
    if t.checks == 0 {
        return if crate::never_ran('Q') { "tyre post (+0x6a3f27): FAILED, armed and never ran\n".to_string() } else { String::new() };
    }
    let mut s = format!("tyre post (+0x6a3f27): {} calls, {} differ from the port's csp::tyre_post::post\n", t.checks, t.wrong);
    let ran: Vec<String> = BRANCHES.iter().zip(t.hits).map(|(n, h)| format!("{n} {h}")).collect();
    s.push_str(&format!("  branches: {}\n", ran.join(", ")));
    t.lines.iter().for_each(|l| s.push_str(&format!("{l}\n")));
    s
}
