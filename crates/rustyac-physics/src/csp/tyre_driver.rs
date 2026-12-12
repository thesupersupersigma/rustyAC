// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 36: the driver of CSP's record tyre step (+0x6a0570). It calls the proven pieces
//! in the step's order on a [`Heap`] (the Tyre, record e, its object and the car as CSP holds them),
//! applies their writes and carries the step's locals from one piece to the next. The join list is
//! docs/csp/core.md "C5l Resume 36"; [`step`] runs pieces 1..=`upto` of it, and csp_oracle's break
//! kind `&` runs it on the game's own state at the step's entry and compares at piece `upto`'s end.

use super::heap::{Heap, Mem};
use super::tyre_compound::Compound;
use super::tyre_ext::Extended;
use super::{tyre_frame, tyre_rate};
use super::tyre_step::{compound_reset, prologue, select_compound, PrologueIn};

/// What the step reads that is not on the heap: the loaders' compounds and extension, the road
/// temperature (CSP's global +0x2814e40 → +0x104) the compound reset hands +0x6adcc0, CSP's global
/// byte +0x2746f90 and TYRE_SHIFT_SURFACE_PROPERLY (+0x2803214), and the hub's world matrix acs's
/// suspension gives the frame (t+0x3a0's vtable, into rbp+0x5e0).
pub struct Env<'a> {
    pub extended: &'a Extended,
    pub compounds: &'a [Compound],
    pub road: f32,
    pub global: bool,
    pub shift: bool,
    pub hub: [f32; 16],
    /// +0x91aaa0's answer (CSP's global dword +0x28031fc: its low byte 0 or its high byte not 2):
    /// the ray grid, else the single cast G2
    pub grid: bool,
}

/// Where the dispatch (piece 4) sends the step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Path {
    /// not reached yet
    #[default]
    None,
    /// no ray caster (t+0x5a8): the track ray, +0x6a39a0
    Track,
    /// no t+0x620: +0x6a3e3d
    Single,
    /// +0x91aaa0 false: G2, +0x6a3a30
    Cast,
    /// the ray grid, +0x6a14c0
    Grid,
}

/// The step's locals a later piece reads (docs/csp/core.md "C5l Resume 35"), as far as the join goes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Locals {
    /// rbp−0x60: record e
    pub e: usize,
    /// rbp+0x258: Tyre+0x3a0 when the step swapped the hub (t+0x5a4 bit 2), else 0
    pub hub_set: usize,
    /// rbp+0x10: the rate (tyre_rate's `k10`)
    pub rate: f32,
    /// rbp+0x298, +0x29c, +0x2b0, +0x2c8, +0x280, +0x284, +0x100: t+0x7c, +0x564, +0x684, +0x67c,
    /// +0x680, +0x20, +0x448 as the frame found them (the finish puts them back)
    pub saved: [f32; 7],
    /// rbp+0x5e0: the hub's matrix; rbp+0x40: its position (the fourth row)
    pub hub: [f32; 16],
    /// rbp−0x10, −0x6c, −0x6e (a byte), +0x38, +0x98, +0x218: tyre_frame's n, m, mode, load, dir, held
    pub n: i32,
    pub m: i32,
    pub mode: u8,
    pub load: f32,
    pub dir: [f32; 3],
    pub held: f32,
    /// the vector the frame hands the hub's vtable +0x20 (kind `F` compares the call)
    pub nudge: Option<[f32; 3]>,
    /// rbp+0x1a8: the cast's origin (the hub's position), rbp+0x160: its direction (minus the hub's
    /// second row), rbp+0x78 / +0x80: e+0x358 / e+0x398 + 16·wheel
    pub origin: [f32; 3],
    pub down: [f32; 3],
    pub slots: [usize; 2],
    pub path: Path,
}

impl Locals {
    /// (rbp offset, width in bytes, bits) of the locals pieces 1..=`upto` leave, for csp_oracle's
    /// comparison with the game's stack; with the frame's constant ones (the near point rbp+0xd8 and
    /// +0x194 at FLT_MAX, the mix slot rbp+0xb8 and the held list rbp+0x310 / +0x228 empty).
    pub fn stack(&self, upto: usize) -> Vec<(isize, usize, u32)> {
        let mut v = vec![(-0x60, 4, self.e as u32), (-0x5c, 4, ((self.e as u64) >> 32) as u32), (0x258, 4, self.hub_set as u32), (0x25c, 4, ((self.hub_set as u64) >> 32) as u32)];
        if upto >= 2 {
            v.push((0x10, 4, self.rate.to_bits()));
        }
        if upto >= 3 {
            for (k, at) in [0x298, 0x29c, 0x2b0, 0x2c8, 0x280, 0x284, 0x100].into_iter().enumerate() {
                v.push((at, 4, self.saved[k].to_bits()));
            }
            for k in 0..3 {
                v.push((0x40 + 4 * k as isize, 4, self.hub[12 + k].to_bits()));
                v.push((0x98 + 4 * k as isize, 4, self.dir[k].to_bits()));
                v.push((0xd8 + 4 * k as isize, 4, f32::MAX.to_bits()));
            }
            v.extend([(-0x10, 4, self.n as u32), (-0x6c, 4, self.m as u32), (-0x6e, 1, self.mode as u32), (0x38, 4, self.load.to_bits()), (0x218, 4, self.held.to_bits())]);
            v.extend([(0x194, 4, f32::MAX.to_bits()), (0xb8, 4, 0), (0xbc, 4, 0), (0x310, 4, 0), (0x314, 4, 0), (0x228, 4, 0)]);
        }
        if upto >= 4 {
            for k in 0..3 {
                v.push((0x1a8 + 4 * k as isize, 4, self.origin[k].to_bits()));
                v.push((0x160 + 4 * k as isize, 4, self.down[k].to_bits()));
            }
            for (k, p) in self.slots.into_iter().enumerate() {
                v.extend([(0x78 + 8 * k as isize, 4, p as u32), (0x7c + 8 * k as isize, 4, ((p as u64) >> 32) as u32)]);
            }
        }
        v
    }
}

fn unproven(once: &std::sync::Once, what: &str) {
    once.call_once(|| eprintln!("CSP tyre step: {what} (unproven: tyre_driver.rs)"));
}

/// Pieces 1..=`upto` (0: none) of the step for the Tyre at `t` with record `e` (CSP's +0xf2f660 by the car's
/// index; a car without one runs acs's own `Tyre::step`, not this).
pub fn step(h: &mut Heap, env: &Env, t: usize, e: usize, dt: f32, upto: usize) -> Locals {
    let w = h.i32(t + 0x628) as usize;
    let obj = h.ptr(e + 0x210);
    let car = h.ptr(t + 0x640);
    let mut l = Locals { e, ..Locals::default() };
    // 0: none (csp_oracle's negative check of piece 1)
    if upto == 0 {
        return l;
    }
    // 1: the prologue
    if w == 0 && (h.ptr(e + 0x250) != 0 || h.ptr(e + 0x258) != 0) {
        static ONCE: std::sync::Once = std::sync::Once::new();
        unproven(&ONCE, "a car script's holder at e+0x250 / +0x258: its +0x84dc70 reset not run");
    }
    if h.u32(t + 0x5a4) & 4 != 0 {
        static ONCE: std::sync::Once = std::sync::Once::new();
        unproven(&ONCE, "a swapped hub (t+0x5a4 bit 2): +0x6a0490's hub_suspension_dummy not made");
        l.hub_set = h.ptr(t + 0x3a0);
    }
    let filter = h.ptr(e + 0x1f8);
    let o = prologue(&PrologueIn {
        dt,
        t2f8: h.f32(t + 0x2f8),
        t2fc: h.f32(t + 0x2fc),
        t33c: h.f32(t + 0x33c),
        t5b0: h.f32(t + 0x5b0),
        filter: (filter != 0).then(|| h.f32(filter + 0x2c)),
        e478: h.f32(e + 0x478 + 4 * w),
        slip: h.u8(obj + 0x22f) != 0,
        car_index: if car == 0 { -1 } else { h.i32(car + 0x3e9c) },
    });
    h.set_f32(e + 0x458 + 4 * w, o.e458);
    h.set_f32(e + 0x468 + 4 * w, o.e468);
    h.set_f32(e + 0x478 + 4 * w, o.e478);
    h.set_f32(obj + 0x2c0 + 4 * w, o.o2c0);
    h.write(obj + 0x22f, &[o.slip as u8]);
    let (base, end) = (h.ptr(obj + 8), h.ptr(obj + 0x10));
    if let Some((held, k)) = select_compound(h.i32(obj + 0x23c), h.i32(t + 0x648), (end - base) / 1528) {
        h.set_u32(obj + 0x23c, held as u32);
        h.set_ptr(obj + 0x20, (base as i64 + 1528 * k) as usize);
        // the reset runs with PhysicsEngine::allowTyreBlankets off
        if h.u8(h.ptr(car + 0x138) + 0xb8) == 0 {
            let tyres = h.ptr(e + 0x318) + 0xb28;
            for wheel in 0..4 {
                let r = compound_reset(h.f32(tyres + 0x858 * wheel + 0x10), h.i32(obj + 0x238), env.road);
                let model = tyres + 0x858 * wheel + 0x420;
                h.set_f32(obj + 0x460 + 4 * wheel, r.o460);
                h.set_f32(obj + 0x470 + 4 * wheel, r.o470);
                h.set_f32(obj + 0x158 + 4 * wheel, r.o158);
                h.set_f32(e + 0xc4, r.ec4);
                h.write(model + 0x20, &0f64.to_le_bytes());
                if let Some(x) = r.road {
                    static ONCE: std::sync::Once = std::sync::Once::new();
                    unproven(&ONCE, "a compound change's +0x6adcc0 patch reset (only the core set)");
                    h.set_f32(model + 0x3c, x);
                }
            }
        }
    }
    if upto < 2 {
        return l;
    }
    // 2: the rate
    let (i, index) = tyre_rate::read_in(h, t, e, dt);
    let out = tyre_rate::rate(&env.compounds[index], env.extended, &i);
    for (_, at, v) in tyre_rate::writes(t, obj, w, &out) {
        h.set_f32(at, v);
    }
    l.rate = out.k10;
    if upto < 3 {
        return l;
    }
    // 3: the frame
    l.saved = [0x7c, 0x564, 0x684, 0x67c, 0x680, 0x20, 0x448].map(|at| h.f32(t + at));
    let t378 = h.u32(t + 0x378);
    let mut i = tyre_frame::read_in(h, t, e, dt, l.hub_set != 0, env.global, env.shift);
    i.hub = env.hub;
    let out = tyre_frame::frame(&i);
    for (_, at, bits) in tyre_frame::writes(t, e, obj, w, &out, t378) {
        h.set_u32(at, bits);
    }
    (l.hub, l.n, l.m, l.mode, l.load, l.dir, l.held, l.nudge) = (env.hub, out.n, out.m, out.mode, out.load, out.dir, out.held, out.nudge);
    if upto < 4 {
        return l;
    }
    // 4: the dispatch
    if h.ptr(t + 0x5a8) == 0 {
        l.path = Path::Track;
        return l;
    }
    l.origin = [l.hub[12], l.hub[13], l.hub[14]];
    l.down = [-l.hub[4], -l.hub[5], -l.hub[6]];
    if h.ptr(t + 0x620) == 0 {
        l.path = Path::Single;
        return l;
    }
    l.slots = [e + 0x358 + 16 * w, e + 0x398 + 16 * w];
    l.path = if env.grid { Path::Grid } else { Path::Cast };
    l
}
