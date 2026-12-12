// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 20, the record tyre step's glue, piece G1 "ray processing": dwrite.dll 4305's tyre
//! step +0x6a0570 from +0x6a27f7 (after the main cast +0x6a5c50) to its exits +0x6a3972 (a contact,
//! on to +0x6a3997) and +0x6a3993 (none). Per ray of the grid, in the grid's order: the penetration
//! `max(length − distance, 0)` (× getDY·getDX of `rate·penetration` when ENABLE_RAY_FORCE_WEIGHTING),
//! the weighted sums of the hit points and normals, the lateral load profile (the extension's vector
//! +0x3d8 + 16·wheel), the surface mix (+0x6f06d0 / +0x6f07e0 / +0x6f08d0 / +0x6f0990, a 200-byte copy
//! of the first hit surface at the extension's +0x338 + 8·wheel), +0x8cae10's sum into o+0x20f0; then
//! the profile's normalisation, the contact-patch value o+0x590 and the contact (the mean point, moved
//! into the wheel plane when the lateral rays were promoted, and the normalised normal). Offsets:
//! `t*` the acs Tyre's, `o*` the Extended object's (`ext+0x210`). CSP's debug line drawer (rbp+0x108,
//! +0xf4ccb0) draws only and is not ported.
#![allow(clippy::neg_cmp_op_on_partial_ord)] // a NaN takes CSP's branch, as `!(a > b)` does

use super::tyre_cast::{Hit, Ray};

/// +0x6f06d0's object: a copy of an acs surface (200 bytes), its grip and friction fields mixed by
/// the rays' weights.
pub type Mix = [u8; 200];
/// The fields +0x6f07e0 scales by the weight, +0x6f08d0 adds and +0x6f0990 scales back.
const SUMMED: [usize; 5] = [144, 168, 180, 152, 188];
/// Copied as they are by +0x6f07e0 (dwords; bytes at 160 and 176).
const COPIED: [usize; 7] = [128, 148, 156, 164, 184, 172, 192];

pub(super) fn f(b: &Mix, at: usize) -> f32 {
    f32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}
pub(super) fn put(b: &mut Mix, at: usize, v: f32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// +0x6f07e0 on `dst` (a slot +0x6f06d0 made zeroed when it was empty): the surface's name
/// (wcscpy_s, 62 wide chars), fields and index, the five mixed fields × `w`.
pub fn mix_begin(dst: &mut Mix, src: &Mix, w: f32) {
    for at in COPIED {
        dst[at..at + 4].copy_from_slice(&src[at..at + 4]);
    }
    dst[136..144].copy_from_slice(&src[136..144]);
    dst[160] = src[160];
    dst[176] = src[176];
    for at in SUMMED {
        put(dst, at, w * f(src, at));
    }
    dst[124..128].copy_from_slice(&src[124..128]);
    name(dst, src);
}

/// wcscpy_s of the surface's name: up to and with the terminator; the rest of the old name stays.
fn name(dst: &mut Mix, src: &Mix) {
    // shortcut: a name of 62+ chars is CSP's invalid-parameter abort, not modelled; surface names are short
    let end = (0..62).find(|&k| src[2 * k] == 0 && src[2 * k + 1] == 0).map_or(0, |k| 2 * k + 2);
    dst[..end].copy_from_slice(&src[..end]);
}

/// +0x6f06d0: a new mix object (200 bytes, zeroed) with `src`'s fields, flags, index and name.
pub fn mix_new(src: &Mix) -> Mix {
    let mut m = [0; 200];
    for at in [164, 156, 180, 152, 184, 144, 148, 168, 172, 124, 188, 192, 128] {
        m[at..at + 4].copy_from_slice(&src[at..at + 4]);
    }
    m[176] = src[176];
    m[160] = src[160];
    // shortcut: CSP also stores one of its own stack addresses at +136 (left 0 here); nothing in the
    // tyre step reads it and mix_begin copies it over, upgrade if a reader turns up
    name(&mut m, src);
    m
}

/// +0x6f08d0: the larger of +172 and +192 (`maxss`: the new one only when greater), the five sums.
pub fn mix_add(dst: &mut Mix, src: &Mix, w: f32) {
    for at in [172, 192] {
        if f(src, at) > f(dst, at) {
            put(dst, at, f(src, at));
        }
    }
    for at in SUMMED {
        put(dst, at, w * f(src, at) + f(dst, at));
    }
}

/// +0x6f0990: the five sums × `k` (1 / the weights' sum).
pub fn mix_end(dst: &mut Mix, k: f32) {
    for at in SUMMED {
        put(dst, at, k * f(dst, at));
    }
}

/// +0x925570's answer (the extra contact source; called when Tyre+0x3a0's frame slot is set, CSP's
/// byte +0x2803226 is set and the car's byte +0x2817480 is set): its weight (xmm0) and the mesh,
/// point, normal and the vector at rbp+0x198 / +0x170 / +0x180 / +0x200.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extra {
    pub weight: f32,
    pub mesh: Option<u32>,
    pub point: [f32; 3],
    pub normal: [f32; 3],
    pub v: [f32; 3],
}

/// One ray's entry for +0x8cae10 (the vector at o+0x2080 + 24·wheel, 32 bytes each): +4 the last
/// answer, +8 the relaxed values.
#[derive(Debug, Clone, PartialEq)]
pub struct RelaxEntry {
    pub last: f32,
    pub v: Vec<f32>,
}

/// +0x8cae10's inputs besides the ray: the entries by ray, the rates (the vector at +0x5d8 of the
/// object at o+0x20), their scale (that object's +0x5f0) and the step's second argument (rsp+0x60).
pub struct Relax<'a> {
    pub entries: &'a mut [RelaxEntry],
    pub rates: &'a [f32],
    pub scale: f32,
    pub dt: f32,
}

impl Relax<'_> {
    fn run(&mut self, k: usize, pen: f32, hit: bool) -> f32 {
        relax(pen, hit, &mut self.entries[k], self.rates, self.scale, self.dt)
    }
}

/// +0x8cae10 → +0x8ca8f0 on ray `k`'s entry. Under 15 values the vector is assigned 15 zeros. A hit
/// relaxes each value toward the penetration, `(dt·rate·pen + v) / (dt·rate + 1)`, and sums
/// `pen − v`; a miss relaxes it toward 0, `v / (dt·rate + 1)`. Groups of 8 go through `rcpps` and
/// one Newton step (`(2q − q·q·c)·x`, its bits the processor's), the rest a true division, as CSP's
/// loops do. Answer `sum·scale / n`, also kept in the entry. CSP's other loop, taken when the two
/// vectors overlap in memory, cannot run: they are two live vectors.
pub fn relax(pen: f32, hit: bool, e: &mut RelaxEntry, rates: &[f32], scale: f32, dt: f32) -> f32 {
    use rustyac_ode::matrix::rcpps;
    if (e.v.len() as i32) < 15 {
        e.v = vec![0.0; 15];
    }
    let (n, v) = (e.v.len(), &mut e.v);
    let lanes = n & !7;
    let mut s = 0.0f32;
    // the lanes' sums: groups 0..4 and 4..8 of every 8 apart
    let (mut a, mut b) = ([0f32; 4], [0f32; 4]);
    for g in (0..lanes).step_by(4) {
        let x: [f32; 4] = std::array::from_fn(|j| rates[g + j] * dt);
        let c: [f32; 4] = std::array::from_fn(|j| x[j] + 1.0);
        let q = rcpps(&c);
        let acc = if g % 8 == 0 { &mut a } else { &mut b };
        for j in 0..4 {
            let r = (q[j] + q[j]) - (q[j] * q[j]) * c[j];
            if hit {
                v[g + j] = r * (x[j] * pen + v[g + j]);
                acc[j] += pen - v[g + j];
            } else {
                v[g + j] *= r;
            }
        }
    }
    if hit && lanes > 0 {
        let l: [f32; 4] = std::array::from_fn(|j| b[j] + a[j]);
        s = (l[2] + l[0]) + (l[3] + l[1]);
    }
    for j in lanes..n {
        let k = dt * rates[j];
        if hit {
            v[j] = (k * pen + v[j]) / (k + 1.0);
            s += pen - v[j];
        } else {
            v[j] /= k + 1.0;
        }
    }
    e.last = (s * scale) / n as i32 as f32;
    e.last
}

/// The piece's inputs (the step's locals and what it reads of the Tyre and the extension).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProcIn<'a> {
    pub rays: &'a [Ray],
    pub hits: &'a [Hit],
    /// the grid's half counts (rbp−0x10 = rbp+0x1c8, rbp−0x6c) and its table (rbp+0x1e0), field 0 by n − column
    pub n: i32,
    pub m: i32,
    pub table: &'a [[f64; 3]],
    /// rbp+0x110: the profile's length (Tyre+0x424 as CSP's step read it)
    pub profile_len: u32,
    /// ENABLE_RAY_FORCE_WEIGHTING (rbp−0x70) and the rate getDY / getDX take × penetration (rbp+0x10)
    pub weighting: bool,
    pub rate: f32,
    /// the cast's held list (rbp+0x310, a byte per ray) and its scale (rbp+0x228)
    pub held: Option<&'a [u8]>,
    pub held_scale: f32,
    /// rbp−0x6f: +0x8cae10 runs per ray
    pub slip: bool,
    /// +0x925570 is called (see [`Extra`])
    pub extra: bool,
    /// t+0xc, t+0x4ec, t+0x424
    pub width: f32,
    pub blend: f32,
    pub fallback_len: i32,
    /// o+0x238 ≥ 4: the profile is copied to the layered model's vector
    pub layered: bool,
    /// rbp+0x190, rbp+0x1a0 (MAX_RAY_ANGLE), rbp+0x294 (the grid's ray count), o+0x2250 + 4·wheel
    pub reach: f32,
    pub angle: f32,
    pub grid_rays: i32,
    pub patch_mix: f32,
    /// o+0x7aa, the wheel (rbp+0x40) and the hub's axis (rbp+0x5e0)
    pub promoted: bool,
    pub wheel: [f32; 3],
    pub axis: [f32; 3],
}

/// `i` (the step's locals) with what the piece reads of the Tyre `tyre` and the extension object `o`
/// (wheel `w`): width, blend, fallback_len, layered, patch_mix, promoted.
pub fn with_mem<'a>(m: &impl super::heap::Mem, tyre: usize, o: usize, w: usize, i: ProcIn<'a>) -> ProcIn<'a> {
    ProcIn {
        width: m.f32(tyre + 0xc),
        blend: m.f32(tyre + 0x4ec),
        fallback_len: m.i32(tyre + 0x424),
        layered: m.i32(o + 0x238) >= 4,
        patch_mix: m.f32(o + 0x2250 + 4 * w),
        promoted: m.u8(o + 0x7aa) != 0,
        ..i
    }
}

/// The step's locals the piece reads and writes: the loaded-ray count (rbp+0xa8), the sums of
/// normals (rbp+0x270) and points (rbp−0x20).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProcLocals {
    pub count: i32,
    pub normal_sum: [f32; 3],
    pub point_sum: [f32; 3],
}

/// What the piece gives the rest of the step.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcOut {
    /// r12b, the contact's point (rbp+0x88), normal (rbp−0x8) and mesh (its surface goes to r14)
    pub found: bool,
    pub point: [f32; 3],
    pub normal: [f32; 3],
    /// the first mesh any ray (or the extra source) hit (rbp+0x60)
    pub mesh: Option<u32>,
    /// rbp+0xb8: the mix slot is in use (some ray hit a mesh)
    pub mixing: bool,
    /// o+0x590 + 4·wheel and the car debug data's +0x22b0 + 4·wheel
    pub patch: f32,
    /// the profile, also copied to the layered model's vector when `layered`
    pub layered_copy: bool,
    /// the extra source's vector stored at o+0x2160 + 12·wheel (CSP puts the old one back at the step's end)
    pub t2160: Option<[f32; 3]>,
}

fn add3(a: &mut [f32; 3], v: [f32; 3], w: f32) {
    // the scaled vector first (+0x308b10 adds it to the sum)
    *a = [v[0] * w + a[0], v[1] * w + a[1], v[2] * w + a[2]];
}

/// The profile's sum as CSP's vectorised loop takes it: two 4-lane sums over the first `len & !7`
/// entries, folded, then the rest one by one.
fn sum(p: &[f32]) -> f32 {
    // below 8 entries nothing is summed in lanes
    let k = p.len() & !7;
    let mut s = 0.0;
    if k > 0 {
        let (mut a, mut b) = ([0f32; 4], [0f32; 4]);
        for c in (0..k).step_by(8) {
            for j in 0..4 {
                a[j] += p[c + j];
                b[j] += p[c + 4 + j];
            }
        }
        let l: [f32; 4] = std::array::from_fn(|j| a[j] + b[j]);
        s = (l[2] + l[0]) + (l[3] + l[1]);
    }
    p[k..].iter().fold(s, |s, v| s + v)
}

/// The piece. `dd(load)`: getDY / getDX (+0x6aabf0 / +0x6aad30). `relax`: +0x8cae10's state ([`relax`]).
/// `extra()`: +0x925570's. `surface(mesh)`: the 200 bytes of the mesh's surface (its slot +16).
/// `slot`: the extension's mix slot for the wheel; `profile`: its profile vector; `slip_sum`:
/// o+0x20f0 + 4·wheel.
#[allow(clippy::too_many_arguments)]
pub fn process(
    i: &ProcIn,
    l: &mut ProcLocals,
    slot: &mut Option<Mix>,
    profile: &mut Vec<f32>,
    slip_sum: &mut f32,
    dd: &dyn Fn(f32) -> (f32, f32),
    relax: &mut Relax,
    extra: &mut dyn FnMut() -> Extra,
    surface: &dyn Fn(u32) -> Mix,
) -> ProcOut {
    let weigh = |pen: f32| {
        if i.weighting {
            let (dy, dx) = dd(pen * i.rate);
            dx * dy * pen
        } else {
            pen
        }
    };
    let point_of = |r: &Ray, h: &Hit| [r[3] * h.distance + r[0], r[4] * h.distance + r[1], r[5] * h.distance + r[2]];
    let normal_of = |r: &Ray, h: &Hit| if h.mesh.is_some() { h.normal } else { [-r[3], -r[4], -r[5]] };
    let pen_of = |r: &Ray, h: &Hit| {
        let p = r[6] - h.distance;
        if p > 0.0 { p } else { 0.0 }
    };
    let mut out = ProcOut { found: false, point: [0.0; 3], normal: [0.0; 3], mesh: None, mixing: false, patch: 0.0, layered_copy: false, t2160: None };
    let take = |out: &mut ProcOut, slot: &mut Option<Mix>, mesh: u32, w: f32| {
        let s = surface(mesh);
        if out.mesh.is_none() {
            out.mesh = Some(mesh);
            mix_begin(slot.get_or_insert([0; 200]), &s, w);
            out.mixing = true;
        } else {
            mix_add(slot.as_mut().expect("the slot is set with the first mesh"), &s, w);
        }
    };
    *profile = vec![0.0; i.profile_len as usize];

    // ray 0, the centre one
    let (r, h) = (&i.rays[0], &i.hits[0]);
    let mut w_sum = weigh(pen_of(r, h));
    add3(&mut l.normal_sum, normal_of(r, h), w_sum);
    add3(&mut l.point_sum, point_of(r, h), w_sum);
    profile.iter_mut().for_each(|p| *p += w_sum * 0.5);
    if let Some(mesh) = h.mesh {
        take(&mut out, slot, mesh, w_sum);
        if w_sum > 1e-5 {
            l.count = 1;
        }
    }
    if i.slip {
        *slip_sum += relax.run(0, pen_of(r, h), h.mesh.is_some()) * w_sum;
    }
    if i.extra {
        let e = extra();
        if e.weight > 0.0 {
            if let Some(mesh) = e.mesh {
                add3(&mut l.normal_sum, e.normal, e.weight);
                add3(&mut l.point_sum, e.point, e.weight);
                w_sum += e.weight;
                take(&mut out, slot, mesh, e.weight);
                out.t2160 = Some(e.v);
            }
        }
    }

    // the rest in the grid's order: two passes, rows, both sides, columns
    let mut k = 1;
    for pass in 0..=1 {
        if pass > i.m {
            continue;
        }
        for row in pass..=i.m {
            for side in [1i32, -1] {
                let mut col = 0;
                loop {
                    let limit = i32::from(i.m > 0 && row > 0);
                    if col >= limit.max(i.n + 1) {
                        break;
                    }
                    if col == i.n && (row == 0 || side == -1) {
                        col += 1;
                        continue;
                    }
                    let (r, h) = (&i.rays[k], &i.hits[k]);
                    let point = point_of(r, h);
                    let pen = pen_of(r, h);
                    let mut w = weigh(pen);
                    if i.held.is_some_and(|b| b[k] != 0) && h.mesh.is_some() {
                        let x = pen * i.held_scale;
                        w = if x > w { x } else { w };
                    }
                    let pen = weigh(pen);
                    if w > 1e-5 {
                        l.count += 1;
                    }
                    if i.slip {
                        *slip_sum += relax.run(k, pen_of(r, h), h.mesh.is_some()) * w;
                    }
                    if w > 0.0 {
                        add3(&mut l.normal_sum, normal_of(r, h), w);
                        add3(&mut l.point_sum, point, w);
                        w_sum += w;
                    }
                    let x = ((side as f64 * i.table[(i.n - col) as usize][0]) as f32 * -2.0) / i.width;
                    let x = if x >= -1.0 { if x < 1.0 { x } else { 1.0 } } else { -1.0 };
                    let (len, c) = (profile.len(), x * 0.5);
                    for (j, p) in profile.iter_mut().enumerate() {
                        let a = j as f32;
                        *p += (((a + a) / len as f32 - 1.0) * c + 0.5) * pen;
                    }
                    if let Some(mesh) = h.mesh {
                        take(&mut out, slot, mesh, w);
                    }
                    k += 1;
                    col += 1;
                }
            }
        }
    }

    let s = sum(profile);
    if s > f32::EPSILON {
        let (a, b) = (1.0 / i.profile_len as i32 as f32, 1.0 / s);
        profile.iter_mut().for_each(|p| *p = a - (a - b * *p) * i.blend);
    }
    let s = sum(profile);
    if s > f32::EPSILON {
        let b = 1.0 / s;
        profile.iter_mut().for_each(|p| *p *= b);
    } else {
        *profile = vec![1.0 / i.fallback_len as f32; i.fallback_len as usize];
    }
    out.layered_copy = i.layered;
    // 2π and 0.8 / 180 as CSP's constants (+0x238bbe4, +0x23892b0)
    let a = i.reach * f32::from_bits(0x40c9_0fdb) * i.width;
    let r = (l.count as f32 / i.grid_rays as f32) * (i.angle * f32::from_bits(0x3b91_a2b4) * a);
    out.patch = (a - r) * i.patch_mix + r;

    if out.mesh.is_some() && w_sum > 0.0 {
        let k = 1.0 / w_sum;
        let mut p = l.point_sum.map(|v| k * v);
        if i.promoted {
            let d = [p[0] - i.wheel[0], p[1] - i.wheel[1], p[2] - i.wheel[2]];
            let d = (d[1] * i.axis[1] + d[0] * i.axis[0]) + d[2] * i.axis[2];
            p = [p[0] - d * i.axis[0], p[1] - d * i.axis[1], p[2] - d * i.axis[2]];
        }
        l.point_sum = p;
        *slip_sum /= w_sum;
        let n = l.normal_sum;
        let q = 1.0 / ((n[1] * n[1] + n[0] * n[0]) + n[2] * n[2]).sqrt();
        l.normal_sum = n.map(|v| q * v);
        if out.mixing {
            mix_end(slot.as_mut().unwrap(), 1.0 / w_sum);
        }
        (out.found, out.point, out.normal) = (true, p, l.normal_sum);
    }
    out
}

/// G2's inputs (+0x6a3a30, taken when +0x91aaa0 says no or the grid is empty): the wheel's position
/// (rbp+0x1a8) and the cast's direction (rbp+0x160), the rays' and hits' lengths, the Tyre's +0x10,
/// whether +0x930fc0 runs (Tyre+0x3a0's frame slot and `WHEEL_CAR_CONTACTS`, +0x6a0560) and the
/// step's near point (rbp+0xd8) as the cast leaves it (the cast writes it through its captures).
#[derive(Debug, Clone, Copy)]
pub struct SingleIn {
    pub origin: [f32; 3],
    pub dir: [f32; 3],
    pub lens: [usize; 2],
    pub radius: f32,
    pub car_contacts: bool,
    pub near: [f32; 3],
}

/// +0x930fc0's answer (the wheel against the other cars): depth, point, normal, the vector for
/// o+0x2160 and the geom hit (its surface is the contact's).
#[derive(Debug, Clone, Copy)]
pub struct CarContact {
    pub depth: f32,
    pub point: [f32; 3],
    pub normal: [f32; 3],
    pub v: [f32; 3],
    pub geom: Option<u32>,
}

/// What G2 leaves: the ray it cast, the lengths, a contact (the surface's owner: the hit mesh or
/// the car geom), the near point, o+0x2160's new vector, and whether it joins at +0x6a39a0 (the
/// car contact) rather than +0x6a3993.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SingleOut {
    pub ray: Ray,
    pub lens: [usize; 2],
    pub contact: Option<(u32, [f32; 3], [f32; 3])>,
    pub near: [f32; 3],
    pub t2160: Option<[f32; 3]>,
    pub car: bool,
}

fn along(o: [f32; 3], d: [f32; 3], s: f32) -> [f32; 3] {
    [o[0] + d[0] * s, d[1] * s + o[1], d[2] * s + o[2]]
}

/// G2 (+0x6a3a30..+0x6a3e38): one ray 3 m along `dir` from the wheel, cast alone (`cast`:
/// +0x6a5c50 with one ray). Past the Tyre's +0x10 (1000 on a miss), with the car contacts on, a
/// positive depth closer than the ray's distance (`!(|p − o|² ≥ d²)`, so NaN passes) on a geom is
/// the contact: its point and normal, the near point set from the ray when still FLT_MAX (or NaN),
/// o+0x2160 given the answer's vector (put back at the step's end). Otherwise the ray's own hit.
pub fn single(i: &SingleIn, cast: &mut dyn FnMut(&Ray) -> Hit, car: &mut dyn FnMut() -> CarContact) -> SingleOut {
    let lens = if i.lens.contains(&0) { [1, 1] } else { i.lens };
    let ray: Ray = [i.origin[0], i.origin[1], i.origin[2], i.dir[0], i.dir[1], i.dir[2], 3.0];
    let hit = cast(&ray);
    let d = if hit.mesh.is_some() { hit.distance } else { 1000.0 };
    let mut out = SingleOut { ray, lens, contact: None, near: i.near, t2160: None, car: false };
    if d > i.radius && i.car_contacts {
        let c = car();
        let p = [c.point[0] - i.origin[0], c.point[1] - i.origin[1], c.point[2] - i.origin[2]];
        if c.depth > 0.0 && !((p[1] * p[1] + p[0] * p[0]) + p[2] * p[2] >= d * d) {
            if let Some(g) = c.geom {
                if (i.near[0] == f32::MAX || i.near[0].is_nan()) && hit.mesh.is_some() {
                    out.near = along(i.origin, i.dir, hit.distance);
                }
                out.contact = Some((g, c.point, c.normal));
                out.t2160 = Some(c.v);
                out.car = true;
                return out;
            }
        }
    }
    if let Some(m) = hit.mesh {
        out.contact = Some((m, along(i.origin, i.dir, hit.distance), hit.normal));
    }
    out
}

/// The track caster's answer on a hit: its surface, point and normal.
pub type TrackHit<S> = Option<(S, [f32; 3], [f32; 3])>;

/// G3 (+0x6a3e3d..+0x6a3f17), taken when the Tyre has no +0x620: the track's own caster (Tyre+0x5a8,
/// slot +8) from 2 m above the wheel straight down, 2 m long. `cast(origin, dir, length)` answers
/// (surface, point, normal) on a hit.
pub fn track_ray<S>(wheel: [f32; 3], cast: &mut dyn FnMut([f32; 3], [f32; 3], f32) -> TrackHit<S>) -> TrackHit<S> {
    cast([wheel[0], wheel[1] + 2.0, wheel[2]], [0.0, -1.0, 0.0], 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mix() {
        let mut s = [0u8; 200];
        s[..4].copy_from_slice(&[b'a', 0, 0, 0]);
        put(&mut s, 144, 2.0);
        put(&mut s, 172, 3.0);
        let mut d = [7u8; 200];
        mix_begin(&mut d, &s, 0.5);
        assert_eq!((&d[..4], d[4], f(&d, 144), f(&d, 172)), (&[b'a', 0, 0, 0][..], 7, 1.0, 3.0));
        put(&mut s, 172, 1.0);
        mix_add(&mut d, &s, 0.25);
        mix_end(&mut d, 2.0);
        assert_eq!((f(&d, 144), f(&d, 172)), (3.0, 3.0));
    }

    #[test]
    fn single_ray() {
        let i = SingleIn { origin: [1.0, 2.0, 3.0], dir: [0.0, -1.0, 0.0], lens: [0, 4], radius: 0.3, car_contacts: true, near: [f32::MAX; 3] };
        let hit = Hit { mesh: Some(7), normal: [0.0, 1.0, 0.0], distance: 0.5 };
        let far = |p: [f32; 3]| CarContact { depth: 0.1, point: p, normal: [1.0, 0.0, 0.0], v: [4.0; 3], geom: Some(9) };
        // the car contact closer than the ray: taken, the near point set from the ray
        let o = single(&i, &mut |r| { assert_eq!(*r, [1.0, 2.0, 3.0, 0.0, -1.0, 0.0, 3.0]); hit }, &mut || far([1.0, 1.8, 3.0]));
        assert_eq!((o.lens, o.contact, o.near, o.t2160, o.car), ([1, 1], Some((9, [1.0, 1.8, 3.0], [1.0, 0.0, 0.0])), [1.0, 1.5, 3.0], Some([4.0; 3]), true));
        // farther than the ray: the ray's own hit
        let o = single(&i, &mut |_| hit, &mut || far([1.0, 0.0, 3.0]));
        assert_eq!((o.contact, o.near, o.car), (Some((7, [1.0, 1.5, 3.0], [0.0, 1.0, 0.0])), [f32::MAX; 3], false));
        // a miss, car contacts off: nothing
        let i = SingleIn { car_contacts: false, lens: [2, 3], ..i };
        let o = single(&i, &mut |_| Hit { mesh: None, ..hit }, &mut || unreachable!());
        assert_eq!((o.lens, o.contact), ([2, 3], None));
        assert_eq!(track_ray([1.0, 2.0, 3.0], &mut |o, d, l| Some(((o, d, l), o, d))).unwrap().0, ([1.0, 4.0, 3.0], [0.0, -1.0, 0.0], 2.0));
    }

    #[test]
    fn relax_branches() {
        // rate 0: nothing moves on a hit (the sum is 15·pen); c = 1 on a miss, whose rcpps is not exactly 1
        let rates = [0.0f32; 20];
        let mut e = RelaxEntry { last: 9.0, v: vec![] };
        assert_eq!(relax(0.5, true, &mut e, &rates, 2.0, 1.0), (0.5 * 15.0 * 2.0) / 15.0);
        assert_eq!(e.v, vec![0.0; 15]);
        let mut e = RelaxEntry { last: 0.0, v: vec![4.0; 17] };
        relax(0.0, false, &mut e, &rates, 1.0, 1.0);
        let q = rustyac_ode::matrix::rcpps(&[1.0; 4])[0];
        assert_eq!((e.v[0], e.v[16], e.last), ((q + q - q * q) * 4.0, 4.0, 0.0));
    }

    #[test]
    fn sums() {
        let p: Vec<f32> = (1..=11).map(|v| v as f32).collect();
        assert_eq!((sum(&p), sum(&p[..3])), (66.0, 6.0));
    }

    #[test]
    fn one_row() {
        // n = 1, m = 0: ray 0, then column 0 on side 1 and on side −1 (column 1 = n is the centre, skipped)
        let ray = [0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.4];
        let hit = |d: f32| Hit { mesh: Some(0), normal: [0.0, 1.0, 0.0], distance: d };
        let i = ProcIn {
            rays: &[ray; 3],
            hits: &[hit(0.3), hit(0.2), hit(0.5)],
            n: 1,
            m: 0,
            table: &[[0.1, 0.0, 0.0], [0.0; 3]],
            profile_len: 2,
            weighting: false,
            rate: 0.0,
            held: None,
            held_scale: 0.0,
            slip: false,
            extra: false,
            width: 0.2,
            blend: 1.0,
            fallback_len: 3,
            layered: false,
            reach: 0.0,
            angle: 0.0,
            grid_rays: 3,
            patch_mix: 0.0,
            promoted: false,
            wheel: [0.0; 3],
            axis: [1.0, 0.0, 0.0],
        };
        let mut l = ProcLocals { count: 0, normal_sum: [0.0; 3], point_sum: [0.0; 3] };
        let (mut slot, mut profile, mut slip) = (None, Vec::new(), 0.0);
        let mut relax = Relax { entries: &mut [], rates: &[], scale: 0.0, dt: 0.0 };
        let o = process(&i, &mut l, &mut slot, &mut profile, &mut slip, &|_| (1.0, 1.0), &mut relax, &mut || unreachable!(), &|_| [0; 200]);
        // weights 0.1 and 0.2 (the third ray misses past its length): the mean point 1/3·(−0.03) + 2/3·(−0.04)
        assert!(o.found && o.mixing && o.mesh == Some(0));
        assert_eq!(l.count, 2);
        assert!((o.point[1] + (0.1 * 0.3 + 0.2 * 0.2) / 0.3).abs() < 1e-6);
        assert_eq!(o.normal, [0.0, 1.0, 0.0]);
        assert!((profile.iter().sum::<f32>() - 1.0).abs() < 1e-6);
    }
}
