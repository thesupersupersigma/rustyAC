// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 36: the driver of CSP's record tyre step (+0x6a0570). It calls the proven pieces
//! in the step's order on a [`Heap`] (the Tyre, record e, its object and the car as CSP holds them),
//! applies their writes and carries the step's locals from one piece to the next. The join list is
//! docs/csp/core.md "C5l Resume 36"; [`step`] runs pieces 1..=`upto` of it, and csp_oracle's break
//! kind `&` runs it on the game's own state at the step's entry and compares at piece `upto`'s end.

use super::heap::{Heap, Mem};
use super::tyre_cast::{cast, CastIn, Hit, Ray, Surface};
use super::tyre_compound::Compound;
use super::tyre_ext::Extended;
use super::tyre_force::{self, EndEnv};
use super::tyre_post::{self, post, Found, Post, PostIn};
use super::tyre_proc::{process, single, track_ray, with_mem, Extra, Mix, ProcIn, ProcLocals, Relax, RelaxEntry, SingleIn, TrackHit};
use super::{tyre_frame, tyre_grid, tyre_rate};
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
    /// the ray grid, else the single cast G2, and the post's first cast is the track caster's
    pub grid: bool,
    /// +0x91aac0, the ray batch, and a hit mesh's surface as the cast reads it. The answers' buffer
    /// (e+0x398) holds CSP's mesh pointer; here the mesh's index + 1, 0 a miss.
    pub batch: &'a dyn Fn(&[Ray]) -> Vec<Hit>,
    pub surface: &'a dyn Fn(u32) -> Option<Surface>,
    /// CSP's global bytes +0x2803215 and +0x2803216 (the sine's normal, the noise)
    pub sine_normal: bool,
    pub noise_on: bool,
    /// the car's four pointers of CSP's global +0x2856a60 (+ 32 · car+0x3238) on the heap: the
    /// 1024-byte lists of the rays that hit, null until the cast's hysteresis runs
    pub held: usize,
    /// rbp+0x290: the hysteresis, which the step sets to 0 and nothing changes (csp_oracle forces it)
    pub hysteresis: f32,
    /// the Tyre's getDY / getDX at a load (`tyre_d::d`: its load curves are not on the heap)
    pub friction: &'a dyn Fn(f32) -> (f32, f32),
    /// the 200 bytes of a hit mesh's surface
    pub ground: &'a dyn Fn(u32) -> Mix,
    /// +0x925570's answer when WHEEL_CAR_CONTACTS (off by default), the car's byte +0x2817480 and the
    /// hub's frame are set; not ported, so None
    pub extra: Option<&'a dyn Fn() -> Extra>,
    /// WHEEL_CAR_CONTACTS (CSP's byte +0x2803226): its contacts are not ported, the step says so once
    pub contacts: bool,
    /// a hit mesh's surface (its vtable slot +16), and the surface's CSP table byte 18 (+0x6f06a0)
    pub surface_at: &'a dyn Fn(u32) -> u64,
    pub sinks: &'a dyn Fn(u64) -> bool,
    /// acs's track caster (t+0x5a8's slot +8): origin, direction, length
    pub track: &'a dyn Fn([f32; 3], [f32; 3], f32) -> TrackHit<u64>,
    /// the car body's worldToLocalNormal (car+0x118's slot +0x68)
    pub to_local: &'a dyn Fn([f32; 3]) -> [f32; 3],
    /// piece 9's
    pub end: EndEnv<'a>,
}

/// Where the dispatch (piece 4) sends the step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Path {
    /// not reached yet
    #[default]
    None,
    /// no track caster (t+0x5a8): no ray before the post's, +0x6a39a0
    NoCaster,
    /// no t+0x620: the track caster's ray, G3, +0x6a3e3d
    Track,
    /// +0x91aaa0 false or an empty grid: G2, +0x6a3a30
    Single,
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
    /// rbp+0xd8: the near point, rbp+0x194: the first noise (both FLT_MAX until the cast sets them)
    pub near: [f32; 3],
    pub noise: f32,
    /// rbp+0x310: the rays that hit the time before (the held table's second half, or null) and
    /// rbp+0x228 their scale
    pub held_list: u64,
    pub held_scale: f32,
    /// rbp+0x18: o+0x20's entry, rbp+0x1e0: the axle's rows (o+0x760), rbp+0x288: the wheel's relax
    /// entries (o+0x2080)
    pub entry: u64,
    pub table: u64,
    pub relax: u64,
    /// rbp−0x6f, −0x70 (bytes), +0x110 (t+0x424), +0x294 (the grid's ray count), +0x190, +0x1a0
    pub slip: bool,
    pub weighting: bool,
    pub profile_len: u32,
    pub grid_rays: i32,
    pub reach: f32,
    pub angle: f32,
    /// rbp+0xa8, −0x20, +0x270: the loaded rays, the sums of points and normals
    pub count: i32,
    pub point_sum: [f32; 3],
    pub normal_sum: [f32; 3],
    /// r12b: a contact, r14 its surface, rbp+0x88 its point, rbp−8 its normal, rbp+0x60 the grid's
    /// first mesh hit, rbp+0xb8 and r13 the mix slot's object in use (or null)
    pub found: bool,
    pub surface: u64,
    pub point: [f32; 3],
    pub normal: [f32; 3],
    pub mesh: Option<u32>,
    pub mix: u64,
    /// o+0x2160's old vector, put back at the step's end (+0x6ab860's closure)
    pub put_back: Option<[f32; 3]>,
    /// piece 9 stopped at the force call of VERSION 10 and above (not ported)
    pub row8: bool,
    /// piece 9 tilted the normal (the solve input's pressure ratio is its x then)
    pub tilted: bool,
    /// piece 10's outputs off the heap
    pub finished: Option<tyre_force::Finished>,
    /// piece 11's torque (also on the heap; CSP leaves it at rbp-0x20) and debug page values
    pub torque: Option<[f32; 3]>,
    pub debug_dot: Option<f32>,
    pub debug_travel: Option<f32>,
}

/// The two halves of a pointer local for [`Locals::stack`].
fn pointer(at: isize, p: u64) -> [(isize, usize, u32); 2] {
    [(at, 4, p as u32), (at + 4, 4, (p >> 32) as u32)]
}

impl Locals {
    /// (rbp offset, width in bytes, bits) of the locals pieces 1..=`upto` leave, for csp_oracle's
    /// comparison with the game's stack (the first mesh and the registers are csp_oracle's to compare).
    /// Piece 6 reuses the slots of the rate and the profile's length (+0x6a2f20, +0x6a375c), piece 8
    /// the table's (+0x6a4355), piece 9 the entry's and the angle's (its debug drawing), and no later piece
    /// reads them.
    pub fn stack(&self, upto: usize) -> Vec<(isize, usize, u32)> {
        let mut v = [pointer(-0x60, self.e as u64), pointer(0x258, self.hub_set as u64)].concat();
        if (2..6).contains(&upto) {
            v.push((0x10, 4, self.rate.to_bits()));
        }
        if upto >= 3 {
            for (k, at) in [0x298, 0x29c, 0x2b0, 0x2c8, 0x280, 0x284, 0x100].into_iter().enumerate() {
                v.push((at, 4, self.saved[k].to_bits()));
            }
            for k in 0..3 {
                v.push((0x40 + 4 * k as isize, 4, self.hub[12 + k].to_bits()));
                v.push((0x98 + 4 * k as isize, 4, self.dir[k].to_bits()));
                v.push((0xd8 + 4 * k as isize, 4, self.near[k].to_bits()));
            }
            v.extend([(-0x10, 4, self.n as u32), (-0x6c, 4, self.m as u32), (-0x6e, 1, self.mode as u32), (0x38, 4, self.load.to_bits()), (0x218, 4, self.held.to_bits())]);
            for k in 0..3 {
                v.push((0x88 + 4 * k as isize, 4, self.point[k].to_bits()));
                v.push((-8 + 4 * k as isize, 4, self.normal[k].to_bits()));
            }
            v.extend([(0x194, 4, self.noise.to_bits()), (0x228, 4, self.held_scale.to_bits())]);
            v.extend([pointer(0xb8, self.mix), pointer(0x310, self.held_list)].concat());
        }
        if upto >= 4 && self.path != Path::NoCaster {
            for k in 0..3 {
                v.push((0x1a8 + 4 * k as isize, 4, self.origin[k].to_bits()));
                v.push((0x160 + 4 * k as isize, 4, self.down[k].to_bits()));
            }
        }
        if upto >= 4 && matches!(self.path, Path::Single | Path::Grid) {
            for (k, p) in self.slots.into_iter().enumerate() {
                v.extend(pointer(0x78 + 8 * k as isize, p as u64));
            }
        }
        if self.path != Path::Grid {
            return v;
        }
        if upto == 5 {
            v.push((0x110, 4, self.profile_len));
        }
        if upto >= 5 {
            v.extend([pointer(0x288, self.relax), pointer(0x1c8, self.n as i64 as u64)].concat());
            if upto < 9 {
                v.extend(pointer(0x18, self.entry));
                v.push((0x1a0, 4, self.angle.to_bits()));
            }
            if upto < 8 {
                v.extend(pointer(0x1e0, self.table));
            }
            v.extend([(-0x6f, 1, self.slip as u32), (-0x70, 1, self.weighting as u32), (0x294, 4, self.grid_rays as u32)]);
            v.extend([(0x190, 4, self.reach.to_bits()), (0xa8, 4, self.count as u32)]);
            for k in 0..3 {
                v.push((-0x20 + 4 * k as isize, 4, self.torque.map_or(self.point_sum[k], |q| q[k]).to_bits()));
                v.push((0x270 + 4 * k as isize, 4, self.normal_sum[k].to_bits()));
            }
        }
        v
    }
}

pub(super) fn unproven(once: &std::sync::Once, what: &str) {
    once.call_once(|| eprintln!("CSP tyre step: {what} (unproven: tyre_driver.rs)"));
}

/// A block of `size` bytes in place of the one at `old` (null: none), its first `keep` bytes kept.
pub(super) fn moved(h: &mut Heap, old: usize, size: usize, keep: usize) -> usize {
    let new = h.alloc(size);
    if old != 0 {
        let mut b = vec![0; keep];
        h.bytes(old, &mut b);
        h.write(new, &b);
        h.free(old);
    }
    new
}

/// +0x6ab6a0 / +0x6ab7a0 on CSP's {data, u32 length, u32 capacity} at `v`, elements of `size`
/// bytes: the length set to `n`, new elements zero.
fn resize(h: &mut Heap, v: usize, n: u32, size: usize) {
    let (len, cap) = (h.u32(v + 8), h.u32(v + 12));
    if n > len {
        if n > cap {
            let old = h.ptr(v);
            let new = moved(h, old, n as usize * size, len as usize * size);
            h.set_ptr(v, new);
            h.set_u32(v + 12, n);
        }
        let at = h.ptr(v) + len as usize * size;
        h.write(at, &vec![0; (n - len) as usize * size]);
    }
    h.set_u32(v + 8, n);
}

/// +0x6abdf0 on the `std::vector` at `v` of +0x8cae10's entries (32 bytes, a `std::vector` at +8):
/// dropped ones free theirs, new ones are zero, a new block holds half as many again.
fn resize_relax(h: &mut Heap, v: usize, n: usize) {
    let (mut begin, end, cap) = (h.ptr(v), h.ptr(v + 8), h.ptr(v + 16));
    let (len, cap) = ((end - begin) / 32, (cap - begin) / 32);
    for k in n..len {
        let values = h.ptr(begin + 32 * k + 8);
        if values != 0 {
            h.free(values);
        }
    }
    if n > cap {
        let size = 32 * (cap + cap / 2).max(n);
        begin = moved(h, begin, size, 32 * len);
        h.set_ptr(v, begin);
        h.set_ptr(v + 16, begin + size);
    }
    if n > len {
        h.write(begin + 32 * len, &vec![0; 32 * (n - len)]);
    }
    h.set_ptr(v + 8, begin + 32 * n);
}

/// +0x6abef0 (and its copy +0x6ac0c0) on CSP's {data, u32 length, u32 capacity} of f32 at `v`.
fn assign(h: &mut Heap, v: usize, data: &[f32]) {
    if data.len() > h.u32(v + 12) as usize {
        let old = h.ptr(v);
        let new = moved(h, old, 4 * data.len(), 0);
        h.set_ptr(v, new);
        h.set_u32(v + 12, data.len() as u32);
    }
    h.set_u32(v + 8, data.len() as u32);
    if !data.is_empty() {
        let at = h.ptr(v);
        h.write(at, &data.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>());
    }
}

/// +0x8cae10's entry at `at`: +4 the last answer, +8 a `std::vector` of values.
fn read_relax(h: &Heap, at: usize) -> RelaxEntry {
    let (b, e) = (h.ptr(at + 8), h.ptr(at + 16));
    RelaxEntry { last: h.f32(at + 4), v: (b..e).step_by(4).map(|p| h.f32(p)).collect() }
}

/// The entry written back; +0x8ca8f0 assigns a vector of fewer than 15 values 15 zeros (+0x83f440),
/// in a new block half as large again when the old one is too small.
fn write_relax(h: &mut Heap, at: usize, entry: &RelaxEntry) {
    h.set_f32(at + 4, entry.last);
    let (mut b, c) = (h.ptr(at + 8), h.ptr(at + 24));
    let (n, cap) = (entry.v.len(), (c - b) / 4);
    if n > cap {
        let size = 4 * (cap + cap / 2).max(n);
        b = moved(h, b, size, 0);
        h.set_ptr(at + 8, b);
        h.set_ptr(at + 24, b + size);
    }
    h.set_ptr(at + 16, b + 4 * n);
    for (k, v) in entry.v.iter().enumerate() {
        h.set_f32(b + 4 * k, *v);
    }
}

/// What piece 5 hands to piece 6 beside the heap: the rays and answers it wrote there, the axle's rows.
type Grid = (Vec<Ray>, Vec<Hit>, Vec<[f64; 3]>);

/// Piece 6, +0x6a27f7..+0x6a3997: `tyre_proc::process` on the heap; `index` the compound in use.
#[allow(clippy::too_many_arguments)]
fn rays_process(h: &mut Heap, env: &Env, t: usize, e: usize, w: usize, index: usize, dt: f32, (rays, hits, table): &Grid, l: &mut Locals) {
    let obj = h.ptr(e + 0x210);
    let held: Option<Vec<u8>> = (l.held_list != 0).then(|| (0..rays.len()).map(|k| h.u8(l.held_list as usize + k)).collect());
    let i = with_mem(h, t, obj, w, ProcIn {
        rays,
        hits,
        n: l.n,
        m: l.m,
        table,
        profile_len: l.profile_len,
        weighting: l.weighting,
        rate: l.rate,
        held: held.as_deref(),
        held_scale: l.held_scale,
        slip: l.slip,
        extra: env.extra.is_some(),
        reach: l.reach,
        angle: l.angle,
        grid_rays: l.grid_rays,
        wheel: [l.hub[12], l.hub[13], l.hub[14]],
        axis: [l.hub[0], l.hub[1], l.hub[2]],
        ..ProcIn::default()
    });
    let mut sums = ProcLocals { count: l.count, normal_sum: l.normal_sum, point_sum: l.point_sum };
    let slot_at = e + 0x338 + 8 * w;
    let slot_old = h.ptr(slot_at);
    let mut slot: Option<Mix> = (slot_old != 0).then(|| {
        let mut b = [0; 200];
        h.bytes(slot_old, &mut b);
        b
    });
    let mut slip_sum = h.f32(obj + 0x20f0 + 4 * w);
    let mut profile = Vec::new();
    let relax_at = h.ptr(l.relax as usize);
    let mut entries: Vec<RelaxEntry> = if l.slip { (0..rays.len()).map(|k| read_relax(h, relax_at + 32 * k)).collect() } else { Vec::new() };
    // the compound's +0x5d8: fifteen rates
    let rates: Vec<f32> = env.compounds[index].vectors.iter().find(|(s, _)| *s == 0x5d8).map_or(vec![], |(_, b)| b.chunks_exact(4).map(|q| f32::from_le_bytes(q.try_into().unwrap())).collect());
    let mut relax = Relax { entries: &mut entries, rates: &rates, scale: h.f32(l.entry as usize + 0x5f0), dt };
    let out = process(&i, &mut sums, &mut slot, &mut profile, &mut slip_sum, env.friction, &mut relax, &mut || env.extra.expect("asked for only with it")(), env.ground);

    for (k, entry) in entries.iter().enumerate() {
        write_relax(h, relax_at + 32 * k, entry);
    }
    if let Some(b) = slot {
        if slot_old == 0 {
            let at = h.alloc(b.len());
            h.set_ptr(slot_at, at);
        }
        let at = h.ptr(slot_at);
        h.write(at, &b);
        l.mix = if out.mixing { at as u64 } else { 0 };
    }
    // the surface list: zeroes first (+0x6a2833), then the profile, or the fallback when its sum is 0
    let list = e + 0x3d8 + 16 * w;
    assign(h, list, &vec![0.0; l.profile_len as usize]);
    assign(h, list, &profile);
    if out.layered_copy {
        let thermal = h.ptr(l.entry as usize + 0xe8 + 8 * w);
        assign(h, thermal + 0xe8, &profile);
    }
    h.set_f32(obj + 0x20f0 + 4 * w, slip_sum);
    h.set_f32(obj + 0x590 + 4 * w, out.patch);
    if let Some(v) = out.t2160 {
        let at = obj + 0x2160 + 12 * w;
        l.put_back = Some([0, 4, 8].map(|k| h.f32(at + k)));
        (0..3).for_each(|k| h.set_f32(at + 4 * k, v[k]));
    }
    (l.count, l.normal_sum, l.point_sum) = (sums.count, sums.normal_sum, sums.point_sum);
    (l.found, l.point, l.normal, l.mesh) = (out.found, out.point, out.normal, out.mesh);
    l.surface = out.mesh.map_or(0, env.surface_at);
}

/// +0x6a5c50 with the step's captures (rbp+0x370): `rays` at the start of e+0x358's vector, their
/// answers at the start of e+0x398's.
fn cast_rays(h: &mut Heap, env: &Env, t: usize, w: usize, l: &mut Locals, rays: &mut [Ray]) -> Vec<Hit> {
    let slot = env.held + 8 * w;
    let mut list = [0; 1024];
    if h.ptr(slot) != 0 {
        h.bytes(h.ptr(slot), &mut list);
    }
    let answers = h.ptr(l.e + 0x398 + 16 * w);
    let mut c = CastIn {
        hysteresis: env.hysteresis,
        held: &mut list,
        depth: l.held,
        height: l.load,
        plane: &mut l.dir,
        origin: [l.hub[12], l.hub[14]],
        mode: l.mode,
        width: h.f32(t + 0xc),
        reach: h.f32(t + 0x10),
        first_point: &mut l.near,
        first_noise: &mut l.noise,
        sine_normal: env.sine_normal,
        noise_on: env.noise_on,
    };
    // a miss leaves the normal its answer held
    let mut batch = |rays: &[Ray]| {
        let mut hits = (env.batch)(rays);
        for (k, hit) in hits.iter_mut().enumerate().filter(|(_, hit)| hit.mesh.is_none()) {
            hit.normal = [8, 12, 16].map(|at| h.f32(answers + 24 * k + at));
        }
        hits
    };
    let (hits, ran) = cast(rays, &mut c, &mut batch, env.surface);
    if ran {
        if h.ptr(slot) == 0 {
            let at = h.alloc(1024);
            h.set_ptr(slot, at);
        }
        let at = h.ptr(slot);
        h.write(at, &list);
        (l.held_list, l.held_scale) = (at as u64 + 512, 0.5);
    }
    let at = h.ptr(l.e + 0x358 + 16 * w);
    for (k, v) in rays.iter().flatten().enumerate() {
        h.set_f32(at + 4 * k, *v);
    }
    for (k, hit) in hits.iter().enumerate() {
        let at = answers + 24 * k;
        h.set_ptr(at, hit.mesh.map_or(0, |m| m as usize + 1));
        for (j, v) in hit.normal.into_iter().chain([hit.distance]).enumerate() {
            h.set_f32(at + 8 + 4 * j, v);
        }
    }
    hits
}

/// Piece 7, the paths without a grid: G3 (+0x6a3e3d, the track caster's ray) or G2 (+0x6a3a30, one
/// ray of 3 m).
fn one_ray(h: &mut Heap, env: &Env, t: usize, w: usize, l: &mut Locals) {
    let hit = if l.path == Path::Track {
        track_ray([l.hub[12], l.hub[13], l.hub[14]], &mut |o, d, len| (env.track)(o, d, len))
    } else {
        let lens = l.slots.map(|v| h.u32(v + 8) as usize);
        if lens.contains(&0) {
            resize(h, l.slots[0], 1, 28);
            resize(h, l.slots[1], 1, 24);
        }
        let i = SingleIn { origin: l.origin, dir: l.down, lens, radius: h.f32(t + 0x10), car_contacts: false, near: l.near };
        let out = single(&i, &mut |ray| cast_rays(h, env, t, w, l, &mut [*ray])[0], &mut || unreachable!("car_contacts is false"));
        out.contact.map(|(mesh, point, normal)| ((env.surface_at)(mesh), point, normal))
    };
    if let Some((surface, point, normal)) = hit {
        (l.found, l.surface, l.point, l.normal) = (true, surface, point, normal);
    }
}

/// Piece 8, +0x6a3f27..+0x6a449b: `tyre_post::post` on the heap. CSP also puts the noise in its
/// global +0x28155f0 (read at +0x596250, outside the step): the caller's, from [`Locals::noise`].
fn after_rays(h: &mut Heap, env: &Env, t: usize, w: usize, l: &mut Locals) {
    let i = tyre_post::with_mem(h, t, PostIn {
        wheel: [l.hub[12], l.hub[13], l.hub[14]],
        up: [l.hub[4], l.hub[5], l.hub[6]],
        mode2: !env.grid,
        sink: l.held,
        ..PostIn::default()
    });
    let pointer = |s: u64| (s != 0).then_some(s);
    let mut p = Post { found: l.found, contact: l.point, normal: l.normal, surface: pointer(l.surface), first_point: l.near, first_noise: l.noise };
    let mut tyre_cast = |o: [f32; 3], d: [f32; 3], near: &mut [f32; 3], noise: &mut f32| {
        for (v, size) in [(l.e + 0x358 + 16 * w, 28), (l.e + 0x398 + 16 * w, 24)] {
            if h.u32(v + 8) == 0 {
                resize(h, v, 1, size);
            }
        }
        let hit = cast_rays(h, env, t, w, l, &mut [[o[0], o[1], o[2], d[0], d[1], d[2], 10.0]])[0];
        (*near, *noise) = (l.near, l.noise);
        hit.mesh.map(|m| (pointer((env.surface_at)(m)), hit.normal, hit.distance))
    };
    let mut track = |o: [f32; 3], d: [f32; 3]| (env.track)(o, d, 10.0).map(|(s, point, normal)| Found { surface: pointer(s), point, normal });
    let out = post(&i, &mut p, &mut tyre_cast, &mut track, env.sinks, env.to_local);
    (l.found, l.point, l.normal, l.surface, l.near, l.noise) = (p.found, p.contact, p.normal, p.surface.unwrap_or(0), p.first_point, p.first_noise);
    if out.reset {
        for (at, n) in [(0x410, 8), (0x314, 4), (0x300, 8), (0x31c, 8), (0x2e8, 8), (0x604, 8)] {
            h.write(t + at, &[0; 8][..n]);
        }
    }
    for (at, v) in [(0x3f4, out.t3f4), (0x3e8, out.t3e8)] {
        if let Some(v) = v {
            (0..3).for_each(|k| h.set_f32(t + at + 4 * k, v[k]));
        }
    }
    h.write(t + 0x5a2, &[out.height]);
    if let Some(noise) = out.noise {
        let at = h.ptr(l.e + 0x210) + 0x2240 + 4 * w;
        let sum = h.f32(at);
        h.set_f32(at, noise + sum);
    }
}

/// Piece 5, +0x6a14c0..+0x6a27f7: the head, the grid's rays into e+0x358's vector and the cast, its
/// answers into e+0x398's. CSP times it for car 0 ("Car #1/Tyre/Raycasts", +0x2858a68): no physics.
fn grid_cast(h: &mut Heap, env: &Env, t: usize, obj: usize, w: usize, l: &mut Locals) -> Grid {
    l.relax = (obj + 0x2080 + 24 * w) as u64;
    l.entry = h.u64(obj + 0x20);
    l.table = (h.ptr(obj + 0x760) + 24 * (w / 2)) as u64;
    // comiss / setb: a NaN sets it too
    let edge = h.f32(l.entry as usize + 0x170 + 4 * (w / 2));
    l.slip = edge > 0.0 || edge.is_nan();
    l.weighting = h.u8(obj + 0x7a9) != 0;
    l.profile_len = h.u32(t + 0x424);
    l.grid_rays = (2 * l.m + 1).wrapping_mul(2 * l.n + 1);
    let size = (8 * (l.grid_rays / 8) + 8) as u32;
    if size > h.u32(l.slots[0] + 8) {
        resize(h, l.slots[0], size, 28);
        resize(h, l.slots[1], size, 24);
        resize_relax(h, l.relax as usize, size as usize);
    }
    let held = h.u32(obj + 0x20f0 + 4 * w);
    h.set_u32(obj + 0x20e0 + 4 * w, held);
    h.set_u32(obj + 0x20f0 + 4 * w, 0);

    let table = tyre_grid::read_table(h, obj, w, l.n);
    let i = tyre_grid::read_in(h, t, obj, l.hub, l.origin, 0, l.n, l.m, &table);
    (l.reach, l.angle) = (i.t2fc.abs() * i.t50 + i.t10, i.step);
    let mut rays = tyre_grid::rays(&i);
    l.origin = [rays[0][0], rays[0][1], rays[0][2]];
    let hits = cast_rays(h, env, t, w, l, &mut rays);
    (rays, hits, table)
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
    (l.near, l.noise) = ([f32::MAX; 3], f32::MAX);
    if upto < 4 {
        return l;
    }
    // 4: the dispatch
    if h.ptr(t + 0x5a8) == 0 {
        l.path = Path::NoCaster;
    } else {
        l.origin = [l.hub[12], l.hub[13], l.hub[14]];
        l.down = [-l.hub[4], -l.hub[5], -l.hub[6]];
        if h.ptr(t + 0x620) == 0 {
            l.path = Path::Track;
        } else {
            l.slots = [e + 0x358 + 16 * w, e + 0x398 + 16 * w];
            // +0x91aaa0's answer, then piece 5's first test (+0x6a14c0): an empty grid is the single ray
            l.path = if env.grid && (l.n > 0 || l.m > 0) { Path::Grid } else { Path::Single };
        }
    }
    if upto < 5 {
        return l;
    }
    if env.contacts {
        static ONCE: std::sync::Once = std::sync::Once::new();
        unproven(&ONCE, "WHEEL_CAR_CONTACTS is on: its wheel against car contacts (+0x925570, +0x930fc0) are not ported");
    }
    if l.path == Path::Grid {
        // 5: the grid and its cast
        let grid = grid_cast(h, env, t, obj, w, &mut l);
        if upto < 6 {
            return l;
        }
        // 6: the rays' processing
        rays_process(h, env, t, e, w, index, dt, &grid, &mut l);
    }
    if upto < 7 {
        return l;
    }
    // 7: the single or the track ray
    if matches!(l.path, Path::Track | Path::Single) {
        one_ray(h, env, t, w, &mut l);
    }
    if upto < 8 {
        return l;
    }
    // 8: the post
    after_rays(h, env, t, w, &mut l);
    if upto < 9 {
        return l;
    }
    // 9: the contact and its forces, or none
    l.row8 = !tyre_force::end(h, env, t, w, index, dt, &mut l);
    if upto < 10 || l.row8 {
        return l;
    }
    // 10: G7 part 1, the thermal step and the rest
    l.finished = Some(tyre_force::finish(h, env, t, e, dt, &l));
    if upto < 11 {
        return l;
    }
    // 11: G7 part 2, the spin torque
    let out = tyre_force::torque(h, env, t, e, &l);
    (l.torque, l.debug_dot, l.debug_travel) = (out.torque, out.debug_dot, out.debug_travel);
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vectors_grow_and_shrink_as_csps() {
        let mut h = Heap::default();
        let v = h.alloc(16);
        h.write(v, &[0; 16]);
        resize(&mut h, v, 8, 28);
        let first = h.ptr(v);
        h.set_f32(first + 28, 2.5);
        resize(&mut h, v, 4, 28);
        assert_eq!((h.ptr(v), h.u32(v + 8), h.u32(v + 12)), (first, 4, 8));
        // within the capacity: the elements past the length are zeroed, the first kept
        h.set_f32(first + 28 * 5, 1.0);
        resize(&mut h, v, 8, 28);
        assert_eq!((h.ptr(v), h.f32(first + 28), h.f32(first + 28 * 5)), (first, 2.5, 0.0));
        // past it: moved, the old block gone
        resize(&mut h, v, 16, 28);
        let second = h.ptr(v);
        assert_eq!((h.f32(second + 28), h.u32(second + 28 * 15), h.u32(v + 12)), (2.5, 0, 16));
        assert!(second != first && std::panic::catch_unwind(|| h.u8(first)).is_err());
    }

    #[test]
    fn relax_entries_grow_by_half_and_free_their_values() {
        let mut h = Heap::default();
        let v = h.alloc(24);
        h.write(v, &[0; 24]);
        resize_relax(&mut h, v, 8);
        let values = h.alloc(60);
        let at = h.ptr(v) + 32 * 7 + 8;
        h.set_ptr(at, values);
        resize_relax(&mut h, v, 9);
        let b = h.ptr(v);
        assert_eq!(((h.ptr(v + 8) - b) / 32, (h.ptr(v + 16) - b) / 32, h.ptr(b + 32 * 7 + 8), h.ptr(b + 32 * 8 + 8)), (9, 12, values, 0));
        resize_relax(&mut h, v, 7);
        assert_eq!((h.ptr(v), (h.ptr(v + 8) - b) / 32), (b, 7));
        assert!(std::panic::catch_unwind(|| h.image(values).len()).is_err());
    }
}
