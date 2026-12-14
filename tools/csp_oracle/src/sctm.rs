// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 28: break kind `Z` on the callees of CSP's own SCTM::solve body (+0x68fd60): at the
//! entry the port's `csp::sctm` answer is worked out from the registers and memory, at the return
//! CSP's answer (xmm0, or +0x68fc60's two-float out) is compared with it bit for bit.
//! +0x68fc60 lut_pair, +0x8cdbe0 d_blend, +0x8cd610 falloff, +0x68f390 shape, +0x68f640 map_or_shape.

use crate::read;
use rustyac_physics::csp::sctm::{camber_grip, d_blend, falloff, lut_pair, map_or_shape, relax, shape, solve, detour, CamberIn, Map, MapIn, RelaxIn, ShapeIn, SolveIn};
use rustyac_physics::csp::tyre_contact::LoadCurve;
use std::cell::RefCell;
use std::sync::Mutex;

const NAMES: [(usize, &str); 7] = [(0x68_fc60, "lut_pair"), (0x8c_dbe0, "d_blend"), (0x8c_d610, "falloff"), (0x68_f390, "shape"), (0x68_f640, "map_or_shape"), (0x8c_d7a0, "relax"), (0x68_f820, "camber_grip")];

/// return address, which function, the port's answer, where +0x68fc60 writes (0: xmm0), the words forced
type Open = (usize, usize, [f32; 2], usize, Vec<(usize, u64)>);
thread_local!(static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) });
thread_local!(static CALLING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

#[derive(Default)]
struct Tally {
    checks: [usize; 7],
    wrong: [usize; 7],
    steps: usize,
    /// shape below the peak, past it, at 0; map none, constant, table, table signed; relax off, on, on second;
    /// camber_grip curve, closed form
    seen: [usize; 12],
    lines: Vec<String>,
}
static TALLY: Mutex<Option<Tally>> = Mutex::new(None);

fn tally<R>(f: impl FnOnce(&mut Tally) -> R) -> R {
    f(TALLY.lock().unwrap().get_or_insert_with(Tally::default))
}

fn forced() -> Vec<String> {
    std::env::var("CSP_ORACLE_SCTM").unwrap_or_default().split(',').filter(|k| !k.is_empty()).map(str::to_string).collect()
}

/// A 2D map holder with no table and the constant -1.75 (map_const)
fn constant_holder() -> usize {
    static HOLDER: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *HOLDER.get_or_init(|| Box::leak(Box::new([0u64, (-1.75f32).to_bits() as u64])).as_ptr() as usize)
}

/// falloff: CSP's +0x8cd610 on a made-up object (row 0, two records per table, k) against the port
unsafe fn call_falloff(dll: usize, tyre: usize, step: usize) {
    let n = tally(|t| t.checks[2]) as f32;
    // one row of the vector = 36 bytes: three 12-byte records (front, rear, unused); CSP checks the row count
    let rec = |a: f32, b: f32, c: f32| [a, b, c, 1.0 - a * 0.5, b * 0.7, c * 1.3, 0.0, 0.0, 0.0];
    let (r1, r2) = (rec(0.1 + (n % 7.0) * 0.12, 0.5 + (n % 5.0) * 0.3, 0.02 + (n % 11.0) * 0.07), rec(0.35 + (n % 3.0) * 0.2, 1.7 - (n % 4.0) * 0.25, 0.9 - (n % 9.0) * 0.08));
    let k = 0.2 + (n % 6.0) * 0.15;
    let mut obj = vec![0u64; 0x2080 / 8];
    let at = |o: usize| o / 8;
    obj[at(0x2048)] = k.to_bits() as u64; // +0x23c (row) stays 0
    for (base, r) in [(0x2050, &r1), (0x2068, &r2)] {
        let p = r.as_ptr() as u64;
        obj[at(base)] = p;
        obj[at(base) + 1] = p + 36;
        obj[at(base) + 2] = p + 36;
    }
    let wheel = read::<i32>(tyre + 0x628);
    let x = read::<f32>(tyre + 0x2ec) * 0.37 + n * 0.01;
    let csp: extern "C" fn(usize, f32, i32) -> f32 = std::mem::transmute(dll + 0x8c_d610);
    // our own call: a kind Z break at +0x8cd610 must not arm a return inside the oracle's code
    CALLING.with(|c| c.set(true));
    let game = csp(obj.as_ptr() as usize, x, wheel);
    CALLING.with(|c| c.set(false));
    let a = (wheel / 2) as usize * 3;
    let port = falloff([r1[a], r1[a + 1], r1[a + 2]], [r2[a], r2[a + 1], r2[a + 2]], x, k);
    tally(|t| {
        t.checks[2] += 1;
        if game.to_bits() != port.to_bits() {
            t.wrong[2] += 1;
            if t.lines.len() < 8 {
                t.lines.push(format!("  step {step} falloff (forced): CSP {game:?} port {port:?}"));
            }
        }
    });
}

unsafe fn cfg(ext: usize) -> usize {
    read::<usize>(read::<usize>(ext + 0x210) + 0x20)
}

unsafe fn axle(tyre: usize) -> usize {
    (read::<i32>(tyre + 0x628) / 2) as usize
}

/// The Tyre+0x660 object's load curves: DY at +0x40 (scale +8, exponent +0xc), DX at +0xc0 (+0x10, +0x14)
unsafe fn curve(h: usize, dx: bool) -> LoadCurve {
    let (c, p) = if dx { (0xc0, 0x10) } else { (0x40, 8) };
    LoadCurve { scale: read(h + p), exponent: read(h + p + 4), reference: read(h + 0x18), references: crate::dload::vec_f32(h + c + 8), values: crate::dload::vec_f32(h + c + 0x20) }
}

unsafe fn pairs(begin: usize) -> Vec<[f32; 2]> {
    let (a, b) = (read::<usize>(begin), read::<usize>(begin + 8));
    (0..b.saturating_sub(a) / 8).map(|k| [read::<f32>(a + 8 * k), read::<f32>(a + 8 * k + 4)]).collect()
}

unsafe fn shape_in(ext: usize, tyre: usize, input: usize, rsp: usize) -> ShapeIn {
    let (c, a) = (cfg(ext), axle(tyre));
    ShapeIn {
        x5: read(rsp + 0x28),
        s: read(rsp + 0x30),
        k8: read(rsp + 0x40),
        second: read::<u8>(rsp + 0x48) != 0,
        in24: read(input + 0x24),
        c: [0x1d0, 0x1d8, 0x1e0, 0x1e8, 0x1f0, 0x1f8, 0x200].map(|o| read::<f32>(c + o + 4 * a)),
    }
}

#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn shape_seen(i: &ShapeIn) -> usize {
    let p = 3.0 / (i.x5 * 0.012_8);
    if !(p >= i.s) { 0 } else if p == 0.0 { 2 } else { 1 }
}

pub unsafe fn enter(dll: usize, context: usize, at: usize, step: usize) {
    let [rcx, rdx, r8] = [0x80, 0x88, 0xb8].map(|o| read::<usize>(context + o));
    let rsp = read::<usize>(context + 0x98);
    if CALLING.with(|c| c.get()) {
        return;
    }
    let keys = forced();
    let on = |k: &str| keys.iter().any(|x| x == k);
    let mut saved = Vec::new();
    use crate::dload::{force, force_f32};
    match at {
        // +0x22b is byte 3 and +0x22c byte 4 of the word at +0x228
        0x8c_d7a0 if on("relax_on") => force(&mut saved, rcx + 0x228, (read::<u64>(rcx + 0x228) & !0xff_ff00_0000) | 1 << 24),
        // only the body's own shape calls (4 = map_or_shape open): forced inside +0x68f640 the port's answer for it would be stale
        0x68_f390 if on("shape_zero") && OPEN.with(|o| o.borrow().last().is_none_or(|e| e.1 != 4)) => {
            force_f32(&mut saved, rsp + 0x28, f32::INFINITY);
            force_f32(&mut saved, rsp + 0x30, 0.0);
        }
        0x68_f640 if on("map_const") => force(&mut saved, cfg(rcx) + 0x218 + 8 * axle(rdx), constant_holder() as u64),
        0x68_f820 if on("map_const") => {
            force(&mut saved, cfg(rcx) + 0x278 + 8 * axle(rdx), constant_holder() as u64);
            force(&mut saved, cfg(rcx) + 0x268 + 8 * axle(rdx), constant_holder() as u64);
        }
        0x8c_dbe0 if on("d_power") => force(&mut saved, r8 + 0xe8, read::<u64>(r8 + 0xe0)),
        0x68_fc60 if on("falloff") => call_falloff(dll, r8, step),
        _ => {}
    }
    let xmm = |n: usize| read::<f32>(context + 0x1a0 + 0x10 * n);
    let (out, at_out) = match at {
        0x68_fc60 => {
            let (c, a) = (cfg(rdx), axle(r8));
            (lut_pair(&pairs(c + 24 * (0x23 + a)), read(r8 + 0x2ec), read(rsp + 0x30), read(rsp + 0x38), read(r8 + 0x348), read(r8 + 0xa4)), rcx)
        }
        0x8c_dbe0 => {
            let blend = read::<f32>(cfg(read::<usize>(rcx)) + 0x10 + 4 * axle(rdx));
            ([d_blend(&curve(r8, true), xmm(3), blend), 0.0], 0)
        }
        0x8c_d7a0 => {
            let (c, a, b) = (cfg(read::<usize>(rcx)), axle(rdx), read::<usize>(rcx + 0x20));
            let t = |o: usize| read::<f32>(rdx + o);
            let i = RelaxIn {
                on: read::<u8>(rcx + 0x22b) != 0 && read::<u8>(rcx + 0x22c) == 0,
                angle: xmm(2),
                v: xmm(3),
                w5: read(rsp + 0x28),
                w6: read(rsp + 0x30),
                w8: read(rsp + 0x40),
                second: read::<u8>(rsp + 0x38) != 0,
                t78: t(0x78),
                t2ec: t(0x2ec),
                t678: t(0x678),
                t254: t(0x254),
                t614: t(0x614),
                b: [0x108, 0x120, 0x128].map(|o| read::<f32>(b + o + 4 * a)),
                blend_dy: read(c + 0x18 + 4 * a),
                blend_dx: read(c + 0x10 + 4 * a),
            };
            tally(|t| t.seen[7 + i.on as usize + (i.on && i.second) as usize] += 1);
            ([relax(&i, &curve(rdx + 0x660, false), &curve(rdx + 0x660, true)), 0.0], 0)
        }
        0x8c_d610 => {
            let row = read::<i32>(rcx + 0x23c) as usize;
            let idx = row * 3 + (read::<u32>(context + 0xb8) as i32 / 2) as usize;
            let rec = |base: usize| {
                let (a, b) = (read::<usize>(rcx + base), read::<usize>(rcx + base + 8));
                // CSP throws past its row count; not compared then
                (row < (b - a) / 12).then(|| [0, 4, 8].map(|o| read::<f32>(a + 12 * idx + o)))
            };
            let (Some(r1), Some(r2)) = (rec(0x2050), rec(0x2068)) else { return };
            ([falloff(r1, r2, xmm(1), read(rcx + 0x2048)), 0.0], 0)
        }
        0x68_f820 => {
            let (c, a) = (cfg(rcx), axle(rdx));
            let i = CamberIn {
                x: xmm(3),
                a5: read(rsp + 0x28),
                t348: read(rdx + 0x348),
                g1: pairs(c + 0x2b8 + 24 * a),
                g2: pairs(c + 0x288 + 24 * a),
                g3: pairs(c + 0x238 + 24 * a),
                spline: read::<u8>(r8 + 0x1c8) != 0,
                references: crate::dload::vec_f32(r8 + 0x150),
                values: crate::dload::vec_f32(r8 + 0x168),
                tagged: crate::dload::tagged(dll, r8 + 0x148),
                o34: read(r8 + 0x34),
                o38: read(r8 + 0x38),
                o1cc: read(r8 + 0x1cc),
            };
            let value: extern "C" fn(usize, *const [f32; 2]) -> f32 = std::mem::transmute(dll + 0x14a_6100);
            let map = |at: usize| match read::<usize>(c + at + 8 * a) {
                0 => None,
                h if read::<usize>(h) == 0 => Some((h, 0)),
                h => Some((h, read::<usize>(h))),
            };
            let (m2, m3) = (map(0x278), map(0x268));
            tally(|t| t.seen[10 + i.values.is_empty() as usize] += 1);
            let (e2, e3) = (|x, y| value(m2.map_or(0, |m| m.1), &[x, y]), |x, y| value(m3.map_or(0, |m| m.1), &[x, y]));
            let m2 = m2.map(|(h, t)| if t == 0 { Map::Constant(read(h + 8)) } else { Map::Table { y0: 0.0, eval: &e2 } });
            let m3 = m3.map(|(h, t)| if t == 0 { Map::Constant(read(h + 8)) } else { Map::Table { y0: 0.0, eval: &e3 } });
            ([camber_grip(&i, m2, m3), 0.0], 0)
        }
        0x68_f390 => {
            let i = shape_in(rcx, rdx, r8, rsp);
            tally(|t| t.seen[shape_seen(&i)] += 1);
            ([shape(&i), 0.0], 0)
        }
        _ => {
            let (c, a) = (cfg(rcx), axle(rdx));
            let holder = read::<usize>(c + 0x218 + 8 * a);
            let i = MapIn {
                wheel: read(rdx + 0x628),
                x: read(rdx + 0x2ec),
                t2f4: read(rdx + 0x2f4),
                in18: read(r8 + 0x18),
                in28: read(r8 + 0x28),
                c4f0: read(c + 0x4f0 + 4 * a),
                c4f8: read(c + 0x4f8 + 4 * a),
                c1b0: read(c + 0x1b0 + 4 * a),
                shape: ShapeIn { k8: 0.0, second: true, ..shape_in(rcx, rdx, r8, rsp) },
            };
            let map = if holder == 0 { 0 } else { read::<usize>(holder) };
            let v = if holder == 0 {
                tally(|t| t.seen[3] += 1);
                map_or_shape(None, &i)
            } else if map == 0 {
                tally(|t| t.seen[4] += 1);
                map_or_shape(Some(Map::Constant(read(holder + 8))), &i)
            } else {
                if read::<usize>(map + 0x78) == 0 {
                    // CSP builds the table on first use (+0x14a55e0); built here first, CSP then skips it
                    std::mem::transmute::<usize, extern "C" fn(usize)>(dll + 0x14a_55e0)(map);
                }
                let value: extern "C" fn(usize, *const [f32; 2]) -> f32 = std::mem::transmute(dll + 0x14a_6100);
                let y0 = read::<f32>(map + 4);
                tally(|t| t.seen[if y0 >= 0.0 { 5 } else { 6 }] += 1);
                map_or_shape(Some(Map::Table { y0, eval: &|x, y| value(map, &[x, y]) }), &i)
            };
            ([v, 0.0], 0)
        }
    };
    let which = NAMES.iter().position(|&(rva, _)| rva == at).unwrap();
    let ret = read::<usize>(rsp);
    OPEN.with(|o| o.borrow_mut().push((ret, which, out, at_out, saved)));
    crate::arm_return(ret, 'Z');
}

pub unsafe fn leave(context: usize, step: usize, at: usize) {
    let Some((_, which, port, out, saved)) = OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let k = o.iter().rposition(|e| e.0 == at)?;
        Some(o.remove(k))
    }) else {
        return;
    };
    saved.iter().rev().for_each(|&(at, v)| *(at as *mut u64) = v);
    let game = if out == 0 { [read::<f32>(context + 0x1a0), 0.0] } else { [read::<f32>(out), read::<f32>(out + 4)] };
    tally(|t| {
        t.checks[which] += 1;
        t.steps = t.steps.max(step + 1);
        if game.map(f32::to_bits) != port.map(f32::to_bits) {
            t.wrong[which] += 1;
            if t.lines.len() < 8 {
                t.lines.push(format!("  step {step} {}: CSP {game:?} port {port:?}", NAMES[which].1));
            }
        }
    });
}

pub fn finish() -> String {
    let Some(t) = TALLY.lock().unwrap().take() else {
        return if crate::never_ran('Z') { "sctm (+0x68fd60's callees): FAILED, armed and never ran\n".to_string() } else { String::new() };
    };
    let mut out = format!("sctm (+0x68fd60's callees) over {} steps:", t.steps);
    for (k, (rva, name)) in NAMES.iter().enumerate() {
        out.push_str(&format!(" {name} (+{rva:#x}) {} calls {} differ;", t.checks[k], t.wrong[k]));
    }
    let s = t.seen;
    forced().iter().for_each(|k| out.push_str(&format!(" (forced {k})")));
    out.push_str(&format!(" shape below the peak {}, past it {}, at 0 {}; map none {}, constant {}, table {}, table signed {}; relax off {}, on {}, second {}; camber_grip curve {}, closed form {}\n", s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[8], s[9], s[10], s[11]));
    t.lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    out
}

// Task C5l Resume 29: break kind `^` on the body itself (+0x68fd60, from the detour +0x690f70). At the entry
// the fields the body writes before it reads them are kept (+0x210 object +0x510/+0x520/+0x550/+0x560, the
// SCTM's +0x1c/+0x20) and CSP_ORACLE_SOLVE's words forced; +0x8cae80's arguments and pair are taken at its
// call (+0x69061d) and return (+0x690622); at the body's return the rest of `csp::sctm::solve`'s inputs are
// read (nothing the body or its callees write) and every output and state word compared bit for bit.
// Keys: debug (ext+0xb0 flipped), flag_a (o+0x22a), relax_on, power (SCTM combined factor 2.5), map_const
// (cfg+0x208/+0x218), zero (ext+0x300's byte), airborne (load 0), count (o+0x238 = 1, e's +0xac; crashes
// +0x8cae80 on a car without the count's data, tc_thermal), falloff
// (o+0x2048 = 0.5 when its records hold the row), unset_log / unset_zero / unset_other (the six inputs acs's
// Tyre::addTyreForces leaves unset).

// The detour's return address, the port's choice, whether the body ran
thread_local!(static DETOUR: std::cell::Cell<Option<(usize, bool, bool)>> = const { std::cell::Cell::new(None) });

struct Body {
    ret: usize,
    args: [usize; 5],
    kept: [f32; 6],
    saved: Vec<(usize, u64)>,
    slip: Option<([f32; 3], [f32; 2])>,
}
thread_local!(static BODY: RefCell<Option<Body>> = const { RefCell::new(None) });

#[derive(Default)]
struct TallyB {
    checks: usize,
    wrong: usize,
    steps: usize,
    /// debug, e, zeroed early, flag_a, flag_a h > 1, slip ratio < 0, powf, falloff, count, map208 none,
    /// constant, table, zero byte, relax on
    seen: [usize; 14],
    /// detour: body, acs's, differ
    detour: [usize; 3],
    lines: Vec<String>,
}
static TALLY_B: Mutex<Option<TallyB>> = Mutex::new(None);

fn solve_keys() -> Vec<String> {
    std::env::var("CSP_ORACLE_SOLVE").unwrap_or_default().split(',').filter(|k| !k.is_empty()).map(str::to_string).collect()
}

unsafe fn force_byte(saved: &mut Vec<(usize, u64)>, at: usize, v: u8) {
    crate::dload::force(saved, at, (read::<u64>(at) & !0xff) | v as u64);
}

/// At +0x690f70: the port's choice from the thread's +0x4e0 object and CSP's car list
pub unsafe fn detour_enter(dll: usize, context: usize) {
    let teb: usize;
    std::arch::asm!("mov {}, gs:[0x30]", out(reg) teb);
    let block = read::<usize>(read::<usize>(teb + 0x58) + 8 * read::<u32>(dll + 0x27a_68d0) as usize);
    let tyre = read::<usize>(block + 0x4e0);
    let ext = if tyre == 0 {
        0
    } else if read::<usize>(dll + 0x281_7d90) != 0 && read::<u8>(dll + 0x26b_ad10) != 0 {
        read::<usize>(read::<usize>(dll + 0x281_7d90) + 0xe0)
    } else {
        let (b, e) = (read::<usize>(dll + 0x282_13f0), read::<usize>(dll + 0x282_13f8));
        let k = read::<u32>(tyre + 0x654) as usize;
        if k < (e - b) / 8 { read::<usize>(b + 8 * k) } else { 0 }
    };
    let choice = detour((ext != 0).then(|| [read::<usize>(ext + 0x318) != 0, read::<usize>(ext + 0x210) != 0]));
    let ret = read::<usize>(read::<usize>(context + 0x98));
    DETOUR.with(|d| d.set(Some((ret, choice, false))));
    crate::arm_return(ret, '^');
}

pub unsafe fn solve_enter(context: usize) {
    DETOUR.with(|d| d.set(d.get().map(|(r, c, _)| (r, c, true))));
    let [model, ext, tyre] = [0x80, 0x88, 0xb8].map(|o| read::<usize>(context + o));
    let rsp = read::<usize>(context + 0x98);
    let (out, input) = (read::<usize>(rsp + 0x28), read::<usize>(rsp + 0x30));
    let o = read::<usize>(ext + 0x210);
    let (c, a, w) = (cfg(ext), axle(tyre), read::<i32>(tyre + 0x628) as usize);
    let mut saved = Vec::new();
    use crate::dload::{force, force_f32};
    for key in solve_keys() {
        match key.as_str() {
            "debug" => force(&mut saved, ext + 0xb0, (read::<u64>(ext + 0xb0) & !0xffff_ffff) | (read::<u32>(ext + 0xb0) == 0) as u64),
            "flag_a" => force_byte(&mut saved, o + 0x22a, 1),
            "relax_on" => force(&mut saved, o + 0x228, (read::<u64>(o + 0x228) & !0xff_ff00_0000) | 1 << 24),
            "power" => force_f32(&mut saved, model + 0x1d0, 2.5),
            "map_const" => {
                force(&mut saved, c + 0x208 + 8 * a, constant_holder() as u64);
                force(&mut saved, c + 0x218 + 8 * a, constant_holder() as u64);
            }
            "zero" => {
                static MADE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
                force(&mut saved, ext + 0x300, *MADE.get_or_init(|| Box::leak(Box::new([0u64, 1])).as_ptr() as usize) as u64);
            }
            "airborne" => force_f32(&mut saved, input, 0.0),
            // Task C5l Resume 40: the six words acs's addTyreForces never sets (tyre index, contact length, grain,
            // blister, pressure ratio, the simple-model byte): logged to unset.txt, or replaced by one of two sets
            "unset_log" => {
                use std::io::Write;
                static FILE: Mutex<Option<std::io::BufWriter<std::fs::File>>> = Mutex::new(None);
                let mut file = FILE.lock().unwrap();
                let file = file.get_or_insert_with(|| std::io::BufWriter::new(std::fs::File::create("unset.txt").expect("unset.txt can be created")));
                let words: Vec<String> = (6..12).map(|k| format!("{:08x}", read::<u32>(input + 4 * k))).collect();
                writeln!(file, "{w} {}", words.join(" ")).and_then(|()| file.flush()).expect("unset.txt can be written");
            }
            "unset_zero" | "unset_other" => {
                let other: [f32; 6] = [f32::from_bits(3), 0.27, 40.0, 60.0, 0.6, f32::from_bits(1)];
                (0..6).for_each(|k| force_f32(&mut saved, input + 0x18 + 4 * k, if key == "unset_zero" { 0.0 } else { other[k] }));
            }
            "count" if read::<usize>(c + 0xe8 + 8 * w) != 0 => {
                force_f32(&mut saved, o + 0x238, f32::from_bits(1));
                force_byte(&mut saved, read::<usize>(c + 0xe8 + 8 * w) + 0xac, 1);
            }
            "falloff" if records(o, a).is_some() => force_f32(&mut saved, o + 0x2048, 0.5),
            _ => {}
        }
    }
    let kept = [read(o + 0x510 + 4 * w), read(o + 0x520 + 4 * w), read(o + 0x550 + 4 * w), read(o + 0x560 + 4 * w), read(model + 0x1c), read(model + 0x20)];
    let ret = read::<usize>(rsp);
    BODY.with(|b| *b.borrow_mut() = Some(Body { ret, args: [model, ext, tyre, out, input], kept, saved, slip: None }));
    crate::arm_return(ret, '^');
}

/// +0x8cd610's two records at the +0x210 object's row (+0x23c), or none past its row count (CSP throws)
unsafe fn records(o: usize, a: usize) -> Option<([f32; 3], [f32; 3])> {
    let row = read::<i32>(o + 0x23c) as usize;
    let rec = |base: usize| {
        let (b, e) = (read::<usize>(o + base), read::<usize>(o + base + 8));
        (row < (e - b) / 12).then(|| [0, 4, 8].map(|k| read::<f32>(b + 12 * (row * 3 + a) + k)))
    };
    Some((rec(0x2050)?, rec(0x2068)?))
}

/// At +0x69061d (the call to +0x8cae80): xmm2, xmm3 and the exponent on the stack
pub unsafe fn slip_args(context: usize) {
    let rsp = read::<usize>(context + 0x98);
    let args = [read::<f32>(context + 0x1c0), read::<f32>(context + 0x1d0), read::<f32>(rsp + 0x28)];
    BODY.with(|b| b.borrow_mut().as_mut().map(|b| b.slip = Some((args, [0.0; 2]))));
}

/// At +0x690622 (its return): the pair at the body's rsp+0x68
pub unsafe fn slip_out(context: usize) {
    let rsp = read::<usize>(context + 0x98);
    let pair = [read::<f32>(rsp + 0x68), read::<f32>(rsp + 0x6c)];
    BODY.with(|b| b.borrow_mut().as_mut().and_then(|b| b.slip.as_mut()).map(|s| s.1 = pair));
}

/// A cfg 2D map holder as `Map` (the table's value by CSP's +0x14a6100)
unsafe fn holder(h: usize, eval: &dyn Fn(f32, f32) -> f32) -> Option<Map<'_>> {
    match h {
        0 => None,
        h if read::<usize>(h) == 0 => Some(Map::Constant(read(h + 8))),
        h => Some(Map::Table { y0: read(read::<usize>(h) + 4), eval }),
    }
}

pub unsafe fn solve_leave(dll: usize, step: usize, at: usize) {
    if let Some((_, choice, ran)) = DETOUR.with(|d| d.get()).filter(|d| d.0 == at) {
        DETOUR.with(|d| d.set(None));
        let mut tb = TALLY_B.lock().unwrap();
        let tb = tb.get_or_insert_with(TallyB::default);
        tb.detour[if choice != ran { 2 } else if ran { 0 } else { 1 }] += 1;
        if choice != ran && tb.lines.len() < 8 {
            tb.lines.push(format!("  step {step}: detour port {choice} CSP ran the body {ran}"));
        }
        return;
    }
    let Some(body) = BODY.with(|b| b.borrow_mut().take_if(|b| b.ret == at)) else { return };
    let [model, ext, tyre, out, input] = body.args;
    let o = read::<usize>(ext + 0x210);
    let (c, a, w) = (cfg(ext), axle(tyre), read::<i32>(tyre + 0x628) as usize);
    let t = |off: usize| read::<f32>(tyre + off);
    let m = |off: usize| read::<f32>(model + off);
    let ow = |off: usize| read::<f32>(o + off + 4 * w);
    let cw = |off: usize| read::<f32>(c + off + 4 * a);
    let words: Vec<f32> = (0..0x550 / 4).map(|k| read::<f32>(c + 4 * k)).collect();
    let v = |n: usize| pairs(c + 24 * n);
    let (v23, v29, v2b, v1f, v20, v568) = (v(0x23 + a), v(0x29 + a), v(0x2b + a), v(0x1f + 2 * a), v(0x20 + 2 * a), pairs(c + 0x568 + 24 * a));
    let e = match read::<usize>(c + 0xe8 + 8 * w) {
        0 => None,
        e => Some((read(e + 0xd0), read(e + 0x28), read::<usize>(e + 0x320) != 0 || read::<u8>(e + 0xac) != 0)),
    };
    let count = read::<i32>(o + 0x238);
    let surface = if count > 0 && e.is_some_and(|e| e.2) {
        read::<f32>(read::<usize>(tyre + 0x410) + 0x90) * read::<f32>(read::<usize>(read::<usize>(dll + 0x281_4e40) + 0x198) + 0x128)
    } else {
        0.0
    };
    let i = |off: usize| read::<f32>(input + off);
    let tin = rustyac_physics::tyre::TyreModelInput {
        load: i(0),
        slip_angle_rad: i(4),
        slip_ratio: i(8),
        camber_rad: i(0xc),
        speed: i(0x10),
        u: i(0x14),
        tyre_index: read(input + 0x18),
        cp_length: i(0x1c),
        grain: i(0x20),
        blister: i(0x24),
        pressure_ratio: i(0x28),
        use_simple_model: read::<u8>(input + 0x2c) != 0,
    };
    let (dy, dx, rdy, rdx) = (curve(model, false), curve(model, true), curve(tyre + 0x660, false), curve(tyre + 0x660, true));
    let value: extern "C" fn(usize, *const [f32; 2]) -> f32 = std::mem::transmute(dll + 0x14a_6100);
    let hs = [0x278, 0x268, 0x218, 0x208].map(|off| read::<usize>(c + off + 8 * a));
    let evals = hs.map(|h| move |x: f32, y: f32| value(if h == 0 { 0 } else { read::<usize>(h) }, &[x, y]));
    let maps: Vec<Option<Map>> = (0..4).map(|k| holder(hs[k], &evals[k])).collect();
    let camber = CamberIn {
        x: 0.0,
        a5: 0.0,
        t348: t(0x348),
        g1: pairs(c + 0x2b8 + 24 * a),
        g2: pairs(c + 0x288 + 24 * a),
        g3: pairs(c + 0x238 + 24 * a),
        spline: read::<u8>(model + 0x1c8) != 0,
        references: crate::dload::vec_f32(model + 0x150),
        values: crate::dload::vec_f32(model + 0x168),
        tagged: crate::dload::tagged(dll, model + 0x148),
        o34: m(0x34),
        o38: m(0x38),
        o1cc: m(0x1cc),
    };
    let relax_on = read::<u8>(o + 0x22b) != 0 && read::<u8>(o + 0x22c) == 0;
    let relax = RelaxIn {
        on: relax_on,
        angle: 0.0,
        v: 0.0,
        w5: 0.0,
        w6: 0.0,
        w8: 0.0,
        second: false,
        t78: t(0x78),
        t2ec: t(0x2ec),
        t678: t(0x678),
        t254: t(0x254),
        t614: t(0x614),
        b: [0x108, 0x120, 0x128].map(cw),
        blend_dy: cw(0x18),
        blend_dx: cw(0x10),
    };
    let shape0 = ShapeIn { x5: 0.0, s: 0.0, k8: 0.0, second: false, in24: m(0x24), c: [0x1d0, 0x1d8, 0x1e0, 0x1e8, 0x1f0, 0x1f8, 0x200].map(cw) };
    let map = MapIn { wheel: w as i32, x: t(0x2ec), t2f4: t(0x2f4), in18: m(0x18), in28: m(0x28), c4f0: cw(0x4f0), c4f8: cw(0x4f8), c1b0: cw(0x1b0), shape: shape0 };
    let captured = body.slip;
    let slip_wrong = std::cell::Cell::new(None);
    let slip = |sr: f32, hyp: f32, ex: f32| match captured {
        Some((args, pair)) => {
            if args.map(f32::to_bits) != [sr, hyp, ex].map(f32::to_bits) {
                slip_wrong.set(Some(format!("+0x8cae80's arguments CSP {args:?} port {:?}", [sr, hyp, ex])));
            }
            pair
        }
        None => {
            slip_wrong.set(Some("+0x8cae80 not called by CSP".into()));
            [0.0; 2]
        }
    };
    let [o510, o520, o550, o560, ms0, ms1] = body.kept;
    let ext300 = read::<usize>(ext + 0x300);
    let si = SolveIn {
        wheel: w as i32,
        input: tin,
        fz0: m(0x18),
        max_slip: [ms0, ms1],
        falloff_speed: m(0x28),
        speed_sensitivity: m(0x2c),
        camber_gain: m(0x30),
        pressure_cf_gain: m(0x140),
        brake_dx_mod: m(0x144),
        combined_factor: m(0x1d0),
        t2ec: t(0x2ec),
        t45c: t(0x45c),
        t60c: t(0x60c),
        t610: t(0x610),
        t4e4: t(0x4e4),
        t39c: t(0x39c),
        t2f8: t(0x2f8),
        ta0: t(0xa0),
        t348: t(0x348),
        ta4: t(0xa4),
        surface,
        debug: read::<i32>(ext + 0xb0) == 0,
        e6ec: read(ext + 0x6ec),
        zero: ext300 != 0 && read::<u8>(ext300 + 8) != 0,
        flag_a: read::<u8>(o + 0x22a) != 0,
        count,
        o2048: read(o + 0x2048),
        o204c: read(o + 0x204c),
        o730: read(o + 0x730),
        o734: read(o + 0x734),
        o738: read(o + 0x738),
        o2e0: ow(0x2e0),
        o2f0: ow(0x2f0),
        o5a0: ow(0x5a0),
        o73c: ow(0x73c),
        o510,
        o520,
        o550,
        o560,
        cfg: &words,
        v23: &v23,
        v29: &v29,
        v2b: &v2b,
        v1f: &v1f,
        v20: &v20,
        v568: &v568,
        e,
        dy: &dy,
        dx: &dx,
        camber,
        camber_maps: [maps[0], maps[1]],
        falloff: records(o, a).unwrap_or_default(),
        relax,
        relax_dy: &rdy,
        relax_dx: &rdx,
        map,
        map218: maps[2],
        map208: maps[3],
        slip: &slip,
    };
    let hyp = (si.t610 * si.t610 + si.t60c * si.t60c).sqrt();
    let seen = [si.debug, e.is_some(), captured.is_none(), si.flag_a, si.flag_a && hyp > 1.0, 0.0 > tin.slip_ratio, si.combined_factor > 0.0 && si.combined_factor != 2.0, si.o2048 > 0.0, count > 0 && e.is_some_and(|e| e.2), hs[3] == 0, matches!(maps[3], Some(Map::Constant(_))), matches!(maps[3], Some(Map::Table { .. })), si.zero, relax_on];
    let port = solve(si);
    // CSP's words after the body against the port's
    let f = |at: usize| read::<u32>(at);
    let mut bad = Vec::new();
    let game_out: Vec<u32> = (0..7).map(|k| f(out + 4 * k)).collect();
    let o_ = port.out;
    let want_out = [o_.fy, o_.fx, o_.mz, o_.trail, o_.nd_slip, o_.dy, o_.dx].map(f32::to_bits);
    if game_out != want_out {
        let d: Vec<String> = (0..7).filter(|&k| game_out[k] != want_out[k]).map(|k| format!("out[{k}] CSP {:#x} port {:#x}", game_out[k], want_out[k])).collect();
        bad.push(format!("{} (in {:?}, flags {:?})", d.join(", "), [tin.load, tin.slip_angle_rad, tin.slip_ratio, tin.camber_rad, tin.speed, tin.u], seen));
    }
    if [f(model + 0x1c), f(model + 0x20)] != port.max_slip.map(f32::to_bits) {
        bad.push(format!("max slip CSP {:?} port {:?}", [m(0x1c), m(0x20)], port.max_slip));
    }
    if let Some(s) = port.state {
        let mut words = vec![(0x2d0, s.o2d0), (0x3d0, s.o3d0), (0x4a0, s.o4a0), (0x630, s.o630)];
        words.extend((0..6).map(|k| (0x510 + 0x10 * k, s.relax[k])));
        for (off, want) in words {
            if f(o + off + 4 * w) != want.to_bits() {
                bad.push(format!("o+{off:#x} CSP {:#x} port {:#x}", f(o + off + 4 * w), want.to_bits()));
            }
        }
        for (off, want) in [(0x3e0, s.o3e0), (0x3e4, s.o3e4)] {
            if f(o + off + 8 * w) != want.to_bits() {
                bad.push(format!("o+{off:#x} CSP {:#x} port {:#x}", f(o + off + 8 * w), want.to_bits()));
            }
        }
    }
    if let Some(l) = slip_wrong.take() {
        bad.push(l);
    }
    body.saved.iter().rev().for_each(|&(at, v)| *(at as *mut u64) = v);
    let mut tb = TALLY_B.lock().unwrap();
    let tb = tb.get_or_insert_with(TallyB::default);
    tb.checks += 1;
    tb.steps = tb.steps.max(step + 1);
    seen.iter().enumerate().filter(|(_, s)| **s).for_each(|(k, _)| tb.seen[k] += 1);
    if !bad.is_empty() {
        tb.wrong += 1;
        if tb.lines.len() < 8 {
            tb.lines.push(format!("  step {step} wheel {w}: {}", bad.join("; ")));
        }
    }
}

pub fn solve_finish() -> String {
    let Some(t) = TALLY_B.lock().unwrap().take() else {
        return if crate::never_ran('^') { "solve (+0x68fd60): FAILED, armed and never ran\n".to_string() } else { String::new() };
    };
    let s = t.seen;
    let d = t.detour;
    let mut out = format!("solve (+0x68fd60) over {} steps: {} calls {} differ; detour (+0x690f70) body {}, acs {}, differ {};", t.steps, t.checks, t.wrong, d[0], d[1], d[2]);
    solve_keys().iter().for_each(|k| out.push_str(&format!(" (forced {k})")));
    out.push_str(&format!(
        " debug {}, e {}, zeroed early {}, flag_a {}, flag_a h > 1 {}, slip ratio < 0 {}, powf {}, falloff {}, count {}, map208 none {}, constant {}, table {}, zero byte {}, relax on {}\n",
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[8], s[9], s[10], s[11], s[12], s[13]
    ));
    t.lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    out
}
