// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 28: break kind `Z` on the callees of CSP's own SCTM::solve body (+0x68fd60): at the
//! entry the port's `csp::sctm` answer is worked out from the registers and memory, at the return
//! CSP's answer (xmm0, or +0x68fc60's two-float out) is compared with it bit for bit.
//! +0x68fc60 lut_pair, +0x8cdbe0 d_blend, +0x8cd610 falloff, +0x68f390 shape, +0x68f640 map_or_shape.

use crate::read;
use rustyac_physics::csp::sctm::{camber_grip, d_blend, falloff, lut_pair, map_or_shape, relax, shape, CamberIn, Map, MapIn, RelaxIn, ShapeIn};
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
