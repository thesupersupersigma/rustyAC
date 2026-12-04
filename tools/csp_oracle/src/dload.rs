// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 6: break kind `D` at +0x6aabf0 and +0x6aad30 (CSP's Tyre::getDY / getDX hooks) and
//! at their return sites. At the entry the port's `tyre_d::d` runs on the Tyre (rcx) and the load
//! (xmm1); at the return CSP's xmm0 is compared with it bit for bit.
//! CSP_ORACLE_DLOAD=key,...: branches the installed cars do not reach, forced in CSP's Tyre for that
//! call and put back at the return: blister (+0x370 = 37.5), power (no curve; +0x238/+0x23c or
//! +0x240/+0x244 = 2.5 / 0.85), linear (no curve, exponent 0), curve (a made-up 3-point curve),
//! spline (that curve with +0x829 set), zero (load 0), nan (load NaN), big (load 1e5, past the curve),
//! tagged (the thread-local scale 0.5 on the curve: its byte +0x3d 0xd5, TLS +0x198 / +0x1a0).

use crate::read;
use rustyac_physics::csp::tyre_d::{d, DIn};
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
            _ => panic!("CSP_ORACLE_DLOAD takes blister, power, linear, curve, spline, zero, nan, big, tagged"),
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
        return if crate::never_ran('D') { "tyre_d (+0x6aabf0/+0x6aad30): FAILED, armed and never ran\n".to_string() } else { String::new() };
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
