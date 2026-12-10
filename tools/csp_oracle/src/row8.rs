// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 26, row 8's callees (+0x6a84a0, CSP's addTyreForcesV10): break kind `%` (not `W`: row 7's return kind, which swallowed it until C5l Resume 28) at the entry of
//! the camber (+0x6a8380, against `tyre_forces::camber`) and of SCTM's getStaticDY / getStaticDX
//! (+0x69ed60 / +0x69ec90, against `tyre_d::static_d`); the port runs on the entry's registers and CSP's
//! xmm0 is compared bit for bit at the return.
//! CSP_ORACLE_ROW8=key,...: branches the cars do not reach, forced for that call and put back at the return:
//! cam_one (both vectors (0, 1, 0): a dot of 1), cam_nan (the first vector's x NaN), s_zero / s_nan (the
//! load 0 / NaN), s_power (no curve: its values emptied), s_curve / s_spline (a made-up 3-point curve,
//! linear or with +0x1c9 set), s_tagged (that curve with the thread-local scale 0.5).
//! The same kind at +0x6a65e0 (CSP's stepDirtyLevel hook, against `tyre_forces::step_dirty_level`): the Tyre
//! after acs's own step (+0x6a65fa) and after the wet grip (+0x6a66d7) are the port's calls; at the return
//! the forces and the debug value are compared. Keys: d_wet (the extension's +0xb4 set), d_2280 (the +0x210
//! object's +0x2280 + wheel set), d_flag (t+0x5a4 bit 2), d_41a (t+0x41a = 51); put back at the return.

use crate::dload::{extension, force, force_f32, tagged, vec_f32};
use crate::read;
use rustyac_physics::csp::tyre_d::{static_d, StaticIn};
use rustyac_physics::csp::tyre_forces::{camber, step_dirty_level, Dirty, DirtyCalls, DirtyIn};
use std::cell::RefCell;
use std::sync::Mutex;

/// the port's answer, which (0 camber, 1 DY, 2 DX), the words forced for this call
type Open = (f32, usize, Vec<(usize, u64)>);
thread_local!(static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) });

#[derive(Default)]
struct Tally {
    checks: [usize; 3],
    wrong: usize,
    steps: usize,
    /// camber: in range, ±1 or NaN; static: power, load 0 or NaN, curve linear, spline, tagged
    seen: [usize; 7],
    lines: Vec<String>,
}
static TALLY: Mutex<Option<Tally>> = Mutex::new(None);

fn tally<R>(f: impl FnOnce(&mut Tally) -> R) -> R {
    f(TALLY.lock().unwrap().get_or_insert_with(Tally::default))
}

fn forced() -> Vec<String> {
    std::env::var("CSP_ORACLE_ROW8").unwrap_or_default().split(',').filter(|k| !k.is_empty()).map(str::to_string).collect()
}

/// This thread's TLS block (slot TlsIndex, +0x27a68d0)
unsafe fn tls(dll: usize) -> usize {
    let teb: usize;
    std::arch::asm!("mov {}, gs:[0x30]", out(reg) teb);
    read::<usize>(read::<usize>(teb + 0x58) + 8 * read::<u32>(dll + 0x27a_68d0) as usize)
}

pub unsafe fn enter(dll: usize, context: usize, at: usize) {
    let (rcx, rdx, rsp) = (read::<usize>(context + 0x80), read::<usize>(context + 0x88), read::<usize>(context + 0x98));
    let mut saved = Vec::new();
    let keys = forced();
    let (out, which) = if at == 0x6a_8380 {
        // without the record CSP hands over to acs's ks_calc_camber_rad
        if read::<usize>(tls(dll) + 0x188) == 0 {
            return;
        }
        for key in &keys {
            match key.as_str() {
                "cam_one" => {
                    for v in [rcx, rdx] {
                        force(&mut saved, v, (1.0f32.to_bits() as u64) << 32);
                        force_f32(&mut saved, v + 8, 0.0);
                    }
                }
                "cam_nan" => force_f32(&mut saved, rcx, f32::NAN),
                _ => {}
            }
        }
        let v = |p: usize| [read::<f32>(p), read::<f32>(p + 4), read::<f32>(p + 8)];
        let (a, b) = (v(rcx), v(rdx));
        let dot = (a[1] * b[1] + a[0] * b[0]) + a[2] * b[2];
        tally(|t| t.seen[if dot > -1.0 && dot < 1.0 { 0 } else { 1 }] += 1);
        (camber(a, b), 0)
    } else {
        let dx = at == 0x69_ec90;
        let (curve, mult) = if dx { (rcx + 0xc0, 0x10) } else { (rcx + 0x40, 8) };
        let mut load = read::<f32>(context + 0x1b0);
        for key in &keys {
            match key.as_str() {
                "s_zero" => load = 0.0,
                "s_nan" => load = f32::NAN,
                "s_power" => force(&mut saved, curve + 0x28, read::<u64>(curve + 0x20)),
                "s_curve" | "s_spline" | "s_tagged" => {
                    let refs: &'static [f32] = Box::leak(Box::new([1500.0f32, 3500.0, 6000.0]));
                    let vals: &'static [f32] = Box::leak(Box::new([1.62f32, 1.48, 1.31]));
                    force(&mut saved, curve + 8, refs.as_ptr() as u64);
                    force(&mut saved, curve + 0x10, refs.as_ptr().add(3) as u64);
                    force(&mut saved, curve + 0x20, vals.as_ptr() as u64);
                    force(&mut saved, curve + 0x28, vals.as_ptr().add(3) as u64);
                    // +0x1c9 is byte 1 of the word at +0x1c8
                    let word = read::<u64>(rcx + 0x1c8) & !0xff00;
                    force(&mut saved, rcx + 0x1c8, word | ((key == "s_spline") as u64) << 8);
                    if key == "s_tagged" {
                        let block = tls(dll);
                        force(&mut saved, block + 0x198, curve as u64);
                        force_f32(&mut saved, block + 0x1a0, 0.5);
                        force(&mut saved, curve + 0x38, (read::<u64>(curve + 0x38) & !(0xff << 40)) | 0xd5 << 40);
                    }
                }
                _ => {}
            }
        }
        *((context + 0x1b0) as *mut f32) = load;
        let input = StaticIn {
            load,
            spline: read::<u8>(rcx + 0x1c9) != 0,
            references: vec_f32(curve + 8),
            values: vec_f32(curve + 0x20),
            tagged: tagged(dll, curve),
            mult: read::<f32>(rcx + mult),
            exp: read::<f32>(rcx + mult + 4),
        };
        let curve = !input.values.is_empty();
        tally(|t| {
            let seen = [!curve && !(load == 0.0 || load.is_nan()), !curve && (load == 0.0 || load.is_nan()), curve && !input.spline, curve && input.spline, curve && input.tagged.is_some()];
            seen.iter().enumerate().filter(|(_, s)| **s).for_each(|(k, _)| t.seen[2 + k] += 1);
        });
        (static_d(&input), if dx { 2 } else { 1 })
    };
    OPEN.with(|o| *o.borrow_mut() = Some((out, which, saved)));
    crate::arm_return(read::<usize>(rsp), '%');
}

/// The dirt hook's open call: the Tyre, its fields at the start, the inputs, the snapshots after acs's step and
/// the wet grip, the words forced
struct DOpen {
    ret: usize,
    tyre: usize,
    dll: usize,
    t0: Dirty,
    i: DirtyIn,
    snaps: Vec<(char, Dirty)>,
    saved: Vec<(usize, u64)>,
}
thread_local!(static DOPEN: RefCell<Option<DOpen>> = const { RefCell::new(None) });
#[derive(Default)]
struct DTally {
    checks: usize,
    wrong: usize,
    /// extension, divided, wet, flag 2, +0x41a
    seen: [usize; 5],
    lines: Vec<String>,
}
static DTALLY: Mutex<Option<DTally>> = Mutex::new(None);

unsafe fn dirty(tyre: usize) -> Dirty {
    let f = |o: usize| read::<f32>(tyre + o);
    Dirty {
        t300: f(0x300),
        t304: f(0x304),
        t308: f(0x308),
        t31c: f(0x31c),
        t320: f(0x320),
        t58: read(tyre + 0x58),
        t628: read(tyre + 0x628),
        t62c: f(0x62c),
        car: read::<usize>(tyre + 0x640) != 0,
        t41a: read(tyre + 0x41a),
        t5a4: read(tyre + 0x5a4),
    }
}

/// The byte at `at` set to `v` (its word saved)
unsafe fn force_u8(saved: &mut Vec<(usize, u64)>, at: usize, v: u8) {
    let old = read::<u64>(at);
    force(saved, at, (old & !0xff) | v as u64);
}

pub unsafe fn dirty_enter(dll: usize, context: usize) {
    let (tyre, rsp) = (read::<usize>(context + 0x80), read::<usize>(context + 0x98));
    let ext = extension(dll, read::<u32>(tyre + 0x654) as usize);
    let obj = if ext != 0 { read::<usize>(ext + 0x210) } else { 0 };
    let w = read::<i32>(tyre + 0x628) as usize;
    let mut saved = Vec::new();
    for key in forced() {
        match key.as_str() {
            "d_wet" if ext != 0 => force_u8(&mut saved, ext + 0xb4, 1),
            "d_2280" if obj != 0 => force_u8(&mut saved, obj + 0x2280 + w, 1),
            "d_flag" => force_u8(&mut saved, tyre + 0x5a4, read::<u8>(tyre + 0x5a4) | 2),
            "d_41a" => force_u8(&mut saved, tyre + 0x41a, 51),
            _ => {}
        }
    }
    let g = read::<usize>(dll + 0x281_4e40);
    let i = DirtyIn {
        ext: obj != 0,
        b2280: obj != 0 && read::<u8>(obj + 0x2280 + w) != 0,
        wet: ext != 0 && read::<u8>(ext + 0xb4) != 0,
        grip: read::<f32>(read::<usize>(g + 0x198) + 0x128),
        g104: read::<f32>(g + 0x104),
        m: if obj != 0 { [read(obj + 0x21c0 + 4 * w), read(obj + 0x21d0 + 8 * w), read(obj + 0x21d4 + 8 * w)] } else { [0.0; 3] },
    };
    DOPEN.with(|o| *o.borrow_mut() = Some(DOpen { ret: read::<usize>(rsp), tyre, dll, t0: dirty(tyre), i, snaps: Vec::new(), saved }));
    crate::arm_return(read::<usize>(rsp), '%');
}

/// After acs's step ('a') or the wet grip ('w')
pub unsafe fn dirty_snap(id: char) {
    DOPEN.with(|o| {
        if let Some(o) = o.borrow_mut().as_mut() {
            o.snaps.push((id, dirty(o.tyre)));
        }
    });
}

unsafe fn dirty_leave(at: usize, step: usize) -> bool {
    let Some(o) = DOPEN.with(|o| if o.borrow().as_ref().is_some_and(|o| o.ret == at) { o.borrow_mut().take() } else { None }) else { return false };
    let bad = RefCell::new(Vec::<String>::new());
    let snaps = RefCell::new(o.snaps.iter().copied().collect::<std::collections::VecDeque<_>>());
    let take = |id: char, t: &mut Dirty| match snaps.borrow_mut().pop_front() {
        Some((e, v)) if e == id => *t = v,
        e => bad.borrow_mut().push(format!("call {id}: csp's next is {:?}", e.map(|e| e.0))),
    };
    let mut t = o.t0;
    let debug = step_dirty_level(&mut t, &o.i, DirtyCalls { acs: &mut |t| take('a', t), wet: &mut |t| take('w', t) });
    let csp = dirty(o.tyre);
    let w = o.t0.t628 as usize;
    let mut want: Vec<u32> = [t.t300, t.t304, t.t308, t.t31c, t.t320].map(f32::to_bits).to_vec();
    let mut got: Vec<u32> = [csp.t300, csp.t304, csp.t308, csp.t31c, csp.t320].map(f32::to_bits).to_vec();
    if let Some(k) = debug {
        let data = std::mem::transmute::<usize, extern "C" fn() -> usize>(o.dll + 0x72_d200)();
        want.push(k.to_bits());
        got.push(read::<u32>(data + 0x264 + 4 * w));
    }
    o.saved.iter().rev().for_each(|&(at, v)| *(at as *mut u64) = v);
    let i = o.i;
    let seen = [i.ext, i.ext && o.t0.t58 < 10 && o.t0.car && i.b2280, debug.is_some(), o.t0.t5a4 & 2 != 0, o.t0.t5a4 & 2 == 0 && o.t0.t41a != 0];
    let bad = bad.into_inner();
    let mut g = DTALLY.lock().unwrap();
    let d = g.get_or_insert_with(DTally::default);
    d.checks += 1;
    seen.iter().enumerate().filter(|(_, s)| **s).for_each(|(k, _)| d.seen[k] += 1);
    if want != got || !bad.is_empty() {
        d.wrong += 1;
        if d.lines.len() < 8 {
            d.lines.push(format!("  step {step} wheel {w}: csp {got:x?} port {want:x?} {bad:?}"));
        }
    }
    true
}

pub unsafe fn leave(context: usize, step: usize, at: usize) {
    if dirty_leave(at, step) {
        return;
    }
    let Some((out, which, saved)) = OPEN.with(|o| o.borrow_mut().take()) else { return };
    saved.iter().rev().for_each(|&(at, v)| *(at as *mut u64) = v);
    let game = read::<u32>(context + 0x1a0);
    tally(|t| {
        t.checks[which] += 1;
        t.steps = t.steps.max(step + 1);
        if game != out.to_bits() {
            t.wrong += 1;
            if t.lines.len() < 8 {
                t.lines.push(format!("  step {step} {}: CSP {game:#x} port {:#x}", ["camber", "static DY", "static DX"][which], out.to_bits()));
            }
        }
    });
}

pub fn finish() -> String {
    let mut out = String::new();
    if let Some(d) = DTALLY.lock().unwrap().take() {
        let s = d.seen;
        out.push_str(&format!("row8 dirt (+0x6a65e0): {} calls, {} differ from the port's step_dirty_level; extension {}, divided {}, wet {}, flag 2 {}, +0x41a {}\n", d.checks, d.wrong, s[0], s[1], s[2], s[3], s[4]));
        d.lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    }
    let Some(t) = TALLY.lock().unwrap().take() else {
        return if !out.is_empty() { out } else if crate::never_ran('%') { "row8 callees (+0x6a8380/+0x69ed60/+0x69ec90): FAILED, armed and never ran\n".to_string() } else { String::new() };
    };
    let (c, s) = (t.checks, t.seen);
    out += &format!(
        "row8 callees: camber {}, static DY {}, static DX {} calls over {} steps, {} differ from the port; camber in range {}, ±1 or NaN {}; static power {}, load 0 or NaN {}, curve {}, spline {}, tagged {}{}\n",
        c[0], c[1], c[2], t.steps, t.wrong, s[0], s[1], s[2], s[3], s[4], s[5], s[6],
        forced().iter().map(|k| format!(" (forced {k})")).collect::<String>()
    );
    t.lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    out
}
