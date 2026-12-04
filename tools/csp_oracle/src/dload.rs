// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 6: break kind `D` at +0x6aabf0 and +0x6aad30 (CSP's Tyre::getDY / getDX hooks) and
//! at their return sites. At the entry the port's `tyre_d::d` runs on the Tyre (rcx) and the load
//! (xmm1); at the return CSP's xmm0 is compared with it bit for bit.
//! CSP_ORACLE_DLOAD=key,...: branches the installed cars do not reach, forced in CSP's Tyre for that
//! call and put back at the return: blister (+0x370 = 37.5), power (no curve; +0x238/+0x23c or
//! +0x240/+0x244 = 2.5 / 0.85), linear (no curve, exponent 0), curve (a made-up 3-point curve),
//! spline (that curve with +0x829 set), zero (load 0), nan (load NaN), big (load 1e5, past the curve),
//! tagged (the thread-local scale 0.5 on the curve: its byte +0x3d 0xd5, TLS +0x198 / +0x1a0).
//! The same kind at +0x69ee20 checks getCorrectedD against `tyre_d::corrected_d` (its xmm0 and the
//! wear factor it stores); c_off / c_on force ThermalModel+0xc0, c_wear a made-up wear curve at 1234.5 km,
//! c_nostore the caller's wear pointer (r8) cleared, c_ext the extended answer (object +0x238 = 1, entry +0xac set).

use crate::read;
use rustyac_physics::csp::tyre_d::{corrected_d, d, CorrectedIn, DIn};
use std::cell::RefCell;
use std::sync::Mutex;

/// the port's answer, the Tyre, DX, the words forced for this call
type Open = (f32, usize, bool, Vec<(usize, u64)>);
thread_local!(static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) });

#[derive(Default)]
struct Tally {
    checks: usize,
    wrong: usize,
    steps: usize,
    /// DY, DX, curve linear, curve spline, power, linear, blister > 0, tagged, load <= 0 or NaN
    seen: [usize; 9],
    lines: Vec<String>,
}
static TALLY: Mutex<Option<Tally>> = Mutex::new(None);

fn tally<R>(f: impl FnOnce(&mut Tally) -> R) -> R {
    f(TALLY.lock().unwrap().get_or_insert_with(Tally::default))
}

unsafe fn vec_f32(begin: usize) -> Vec<f32> {
    let (a, b) = (read::<usize>(begin), read::<usize>(begin + 8));
    (0..(b.saturating_sub(a)) / 4).map(|k| read::<f32>(a + 4 * k)).collect()
}

fn forced() -> Vec<String> {
    std::env::var("CSP_ORACLE_DLOAD").unwrap_or_default().split(',').filter(|k| !k.is_empty()).map(str::to_string).collect()
}

/// The 8 bytes at `at` saved for the return and replaced by `v`
unsafe fn force(saved: &mut Vec<(usize, u64)>, at: usize, v: u64) {
    saved.push((at, read::<u64>(at)));
    *(at as *mut u64) = v;
}

unsafe fn force_f32(saved: &mut Vec<(usize, u64)>, at: usize, v: f32) {
    // the word's other half kept
    let old = read::<u64>(at);
    force(saved, at, (old & !0xffff_ffff) | v.to_bits() as u64);
}

/// The thread's word CSP's +0x1805ad680 reads: TLS slot TlsIndex (+0x27a68d0), +0x198 / +0x1a0
unsafe fn tagged(dll: usize, curve: usize) -> Option<f32> {
    if read::<u8>(curve + 0x3d) != 0xd5 {
        return None;
    }
    let teb: usize;
    std::arch::asm!("mov {}, gs:[0x30]", out(reg) teb);
    let block = read::<usize>(read::<usize>(teb + 0x58) + 8 * read::<u32>(dll + 0x27a_68d0) as usize);
    (read::<usize>(block + 0x198) == curve).then(|| read::<f32>(block + 0x1a0))
}

pub unsafe fn enter(dll: usize, context: usize, at: usize) {
    let (tyre, rsp) = (read::<usize>(context + 0x80), read::<usize>(context + 0x98));
    let x = at == 0x6a_ad30;
    let (curve, lin, pw) = if x { (tyre + 0x1b8, 0x64, 0x240) } else { (tyre + 0x138, 0x5c, 0x238) };
    let mut saved = Vec::new();
    let mut load = read::<f32>(context + 0x1b0);
    for key in forced() {
        match key.as_str() {
            "blister" => force(&mut saved, tyre + 0x370, 37.5f64.to_bits()),
            "zero" | "nan" | "big" => load = [0.0, f32::NAN, 1e5][["zero", "nan", "big"].iter().position(|k| *k == key).unwrap()],
            "power" | "linear" => {
                force(&mut saved, curve + 0x28, read::<u64>(curve + 0x20));
                force_f32(&mut saved, tyre + pw, 2.5);
                force_f32(&mut saved, tyre + pw + 4, if key == "power" { 0.85 } else { 0.0 });
            }
            "curve" | "spline" => {
                let refs: &'static [f32] = Box::leak(Box::new([1500.0f32, 3500.0, 6000.0]));
                let vals: &'static [f32] = Box::leak(Box::new([1.62f32, 1.48, 1.31]));
                force(&mut saved, curve + 8, refs.as_ptr() as u64);
                force(&mut saved, curve + 0x10, refs.as_ptr().add(3) as u64);
                force(&mut saved, curve + 0x20, vals.as_ptr() as u64);
                force(&mut saved, curve + 0x28, vals.as_ptr().add(3) as u64);
                // +0x829 is byte 1 of the word at +0x828
                let word = read::<u64>(tyre + 0x828) & !0xff00;
                force(&mut saved, tyre + 0x828, word | ((key == "spline") as u64) << 8);
            }
            "tagged" => {
                // this thread's TLS word names the curve with a scale of 0.5; the curve tagged 0xd5
                let teb: usize;
                std::arch::asm!("mov {}, gs:[0x30]", out(reg) teb);
                let block = read::<usize>(read::<usize>(teb + 0x58) + 8 * read::<u32>(dll + 0x27a_68d0) as usize);
                force(&mut saved, block + 0x198, curve as u64);
                force_f32(&mut saved, block + 0x1a0, 0.5);
                force(&mut saved, curve + 0x38, (read::<u64>(curve + 0x38) & !(0xff << 40)) | 0xd5 << 40);
            }
            "c_off" | "c_on" | "c_wear" | "c_nostore" | "c_ext" => {}
            _ => panic!("CSP_ORACLE_DLOAD takes blister, power, linear, curve, spline, zero, nan, big, tagged, c_off, c_on, c_wear, c_nostore, c_ext"),
        }
    }
    if !saved.is_empty() || load.to_bits() != read::<u32>(context + 0x1b0) {
        *((context + 0x1b0) as *mut f32) = load;
    }
    let t = |o: usize| read::<f32>(tyre + o);
    let input = DIn {
        load,
        blister: read::<f64>(tyre + 0x370),
        spline: read::<u8>(tyre + 0x829) != 0,
        references: vec_f32(curve + 8),
        values: vec_f32(curve + 0x20),
        tagged: tagged(dll, curve),
        d0: t(lin),
        d1: t(lin + 4),
        ls_mult: t(pw),
        ls_exp: t(pw + 4),
    };
    let out = d(&input);
    tally(|t| {
        let curve = !input.values.is_empty();
        let seen = [!x, x, curve && !input.spline, curve && input.spline, !curve && input.ls_exp != 0.0 && !input.ls_exp.is_nan(), !curve && (input.ls_exp == 0.0 || input.ls_exp.is_nan()), input.blister > 0.0, input.tagged.is_some(), load <= 0.0 || load.is_nan()];
        seen.iter().enumerate().filter(|(_, s)| **s).for_each(|(k, _)| t.seen[k] += 1);
    });
    OPEN.with(|o| *o.borrow_mut() = Some((out, tyre, x, saved)));
    crate::arm_return(read::<usize>(rsp), 'D');
}

pub unsafe fn leave(context: usize, step: usize) {
    if leave_corrected(context, step) {
        return;
    }
    let Some((out, tyre, x, saved)) = OPEN.with(|o| o.borrow_mut().take()) else { return };
    saved.iter().rev().for_each(|&(at, v)| *(at as *mut u64) = v);
    let game = read::<u32>(context + 0x1a0);
    tally(|t| {
        t.checks += 1;
        t.steps = t.steps.max(step + 1);
        if game != out.to_bits() {
            t.wrong += 1;
            if t.lines.len() < 8 {
                t.lines.push(format!("  step {step} tyre {tyre:#x} {}: CSP {game:#x} port {:#x}", if x { "DX" } else { "DY" }, out.to_bits()));
            }
        }
    });
}

pub fn finish() -> String {
    let Some(t) = TALLY.lock().unwrap().take() else {
        return if TALLY_C.lock().unwrap().is_none() && crate::never_ran('D') { "tyre_d (+0x6aabf0/+0x6aad30): FAILED, armed and never ran\n".to_string() } else { String::new() };
    };
    let s = t.seen;
    let mut out = format!(
        "tyre_d (+0x6aabf0/+0x6aad30): {} calls over {} steps, {} differ from the port's tyre_d; DY {}, DX {}, curve {}, spline {}, power {}, linear {}, blister {}, tagged {}, load <= 0 or NaN {}{}\n",
        t.checks, t.steps, t.wrong, s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[8],
        forced().iter().map(|k| format!(" (forced {k})")).collect::<String>()
    );
    t.lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    out
}

/// getCorrectedD (+0x69ee20), also kind `D`: the expected answer and wear factor's pointer (None:
/// acs's original runs), the words forced
type OpenC = (Option<(f32, Option<f32>)>, usize, Vec<(usize, u64)>);
thread_local!(static OPEN_C: RefCell<Option<OpenC>> = const { RefCell::new(None) });
#[derive(Default)]
struct TallyC {
    checks: usize,
    wrong: usize,
    /// original (no extension), thermal original only, thermal off, extended (1), grip, wear stored, wear not asked
    seen: [usize; 7],
    lines: Vec<String>,
}
static TALLY_C: Mutex<Option<TallyC>> = Mutex::new(None);

/// The car extension CSP's lookups find: +0x2817d90's +0xe0 when byte +0x26bad10 is set, else
/// the table +0x28213f0 at `index`
unsafe fn extension(dll: usize, index: usize) -> usize {
    let g = read::<usize>(dll + 0x281_7d90);
    if g != 0 && read::<u8>(dll + 0x26b_ad10) != 0 {
        return read::<usize>(g + 0xe0);
    }
    let (begin, end) = (read::<usize>(dll + 0x282_13f0), read::<usize>(dll + 0x282_13f8));
    if index < (end - begin) / 8 { read::<usize>(begin + 8 * index) } else { 0 }
}

pub unsafe fn enter_corrected(dll: usize, context: usize) {
    let (tyre, rsp) = (read::<usize>(context + 0x80), read::<usize>(context + 0x98));
    let thermal = tyre + 0x420;
    let mut saved = Vec::new();
    for key in forced() {
        match key.as_str() {
            "c_off" | "c_on" => force(&mut saved, thermal + 0xc0, (read::<u64>(thermal + 0xc0) & !0xff) | (key == "c_on") as u64),
            "c_wear" => {
                let refs: &'static [f32] = Box::leak(Box::new([0.0f32, 1000.0, 3000.0]));
                let vals: &'static [f32] = Box::leak(Box::new([1.0f32, 0.97, 0.9]));
                force(&mut saved, tyre + 0xb8, refs.as_ptr() as u64);
                force(&mut saved, tyre + 0xc0, refs.as_ptr().add(3) as u64);
                force(&mut saved, tyre + 0xd0, vals.as_ptr() as u64);
                force(&mut saved, tyre + 0xd8, vals.as_ptr().add(3) as u64);
                force(&mut saved, tyre + 0x350, 1234.5f64.to_bits());
            }
            "c_nostore" => *((context + 0xb8) as *mut usize) = 0,
            "c_ext" => {
                // the extension's object count above 0 and the thermal entry's byte +0xac set
                let obj = read::<usize>(extension(dll, read::<u16>(thermal + 0xdc) as usize) + 0x210);
                force(&mut saved, obj + 0x238, (read::<u64>(obj + 0x238) & !0xffff_ffff) | 1);
                let slot = read::<usize>(obj + 0x20) + 0xe8 + 8 * read::<u8>(thermal + 0xc1) as usize;
                if read::<usize>(slot) == 0 {
                    // a car without the extended thermal entry (BDC S14): a made-up one, only +0xac set
                    let mut made = vec![0u8; 0x330];
                    made[0xac] = 1;
                    force(&mut saved, slot, Box::leak(made.into_boxed_slice()).as_ptr() as u64);
                } else {
                    let entry = read::<usize>(slot);
                    force(&mut saved, entry + 0xa8, read::<u64>(entry + 0xa8) | 0xff << 32);
                }
            }
            _ => {}
        }
    }
    let store = read::<usize>(context + 0xb8);
    let ext = extension(dll, read::<u32>(tyre + 0x654) as usize);
    let ext_t = extension(dll, read::<u16>(thermal + 0xdc) as usize);
    let port = (ext != 0 && ext_t != 0).then(|| {
        let obj = read::<usize>(ext_t + 0x210);
        let extended = read::<i32>(obj + 0x238) > 0 && {
            let entry = read::<usize>(read::<usize>(obj + 0x20) + 0xe8 + 8 * read::<u8>(thermal + 0xc1) as usize);
            read::<u64>(entry + 0x320) != 0 || read::<u8>(entry + 0xac) != 0
        };
        let input = CorrectedIn {
            d: read::<f32>(context + 0x1b0),
            thermal: read::<u8>(thermal + 0xc0) != 0,
            extended,
            grip: read::<f32>(thermal + 0xc4),
            references: vec_f32(tyre + 0xb8),
            values: vec_f32(tyre + 0xd0),
            tagged: tagged(dll, tyre + 0xb0),
            virtual_km: read::<f64>(tyre + 0x350),
            store: store != 0,
        };
        let s = [false, false, !input.thermal, input.thermal && extended, input.thermal && !extended, !input.values.is_empty() && input.store, !input.store];
        tally_c(|t| s.iter().enumerate().filter(|(_, s)| **s).for_each(|(k, _)| t.seen[k] += 1));
        corrected_d(&input)
    });
    if port.is_none() {
        tally_c(|t| t.seen[if ext == 0 { 0 } else { 1 }] += 1);
    }
    OPEN_C.with(|o| *o.borrow_mut() = Some((port, store, saved)));
    crate::arm_return(read::<usize>(rsp), 'D');
}

fn tally_c<R>(f: impl FnOnce(&mut TallyC) -> R) -> R {
    f(TALLY_C.lock().unwrap().get_or_insert_with(TallyC::default))
}

/// The return of a getCorrectedD call; false when none is open on this thread
unsafe fn leave_corrected(context: usize, step: usize) -> bool {
    let Some((port, store, saved)) = OPEN_C.with(|o| o.borrow_mut().take()) else { return false };
    saved.iter().rev().for_each(|&(at, v)| *(at as *mut u64) = v);
    let Some((d, wear)) = port else { return true };
    let game = read::<u32>(context + 0x1a0);
    let game_wear = wear.map(|_| read::<u32>(store));
    tally_c(|t| {
        t.checks += 1;
        if game != d.to_bits() || game_wear != wear.map(f32::to_bits) {
            t.wrong += 1;
            if t.lines.len() < 8 {
                t.lines.push(format!("  step {step}: CSP {game:#x} {game_wear:x?}, port {:#x} {:x?}", d.to_bits(), wear.map(f32::to_bits)));
            }
        }
    });
    true
}

pub fn finish_corrected() -> String {
    let Some(t) = TALLY_C.lock().unwrap().take() else { return String::new() };
    let s = t.seen;
    let mut out = format!(
        "tyre_d::corrected_d (+0x69ee20): {} calls, {} differ; acs original {}, thermal original only {}, thermal off {}, extended {}, grip {}, wear stored {}, wear not asked {}\n",
        t.checks, t.wrong, s[0], s[1], s[2], s[3], s[4], s[5], s[6]
    );
    t.lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    out
}
