// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 19, the record tyre step's glue, piece "Post RC": dwrite.dll 4305's tyre step
//! +0x6a0570 from +0x6a3f27 to +0x6a449b. With no contact from the ray processing it clears the
//! tyre's contact fields and casts one ray of 10 m along the wheel's down axis (the tyre cast
//! +0x6a5c50, or the acs track caster at Tyre+0x5a8 when CSP's byte +0x28031fc is set and its byte
//! +0x28031ff is 2). Then, contact or not, the wheel's height byte Tyre+0x5a2 that CSP's collider
//! hook (csp::collider) reads: 0 with a contact, the gap in cm after a probe hit, 255 without one,
//! and 255 again when a straight-down probe (taken when the contact is far, the wheel's up axis is
//! tipped or no ray found a point yet) finds nothing. Offsets `t*` are the acs Tyre's.
#![allow(clippy::neg_cmp_op_on_partial_ord)] // a NaN takes CSP's branch, as `!(a >= b)` does

/// What a cast finds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found<S> {
    /// the surface (r14 / the caster's +0); `None` for a null pointer
    pub surface: Option<S>,
    pub point: [f32; 3],
    pub normal: [f32; 3],
}

/// +0x6a5c50's answer for one ray: the surface, the normal, the distance.
pub type CastHit<S> = (Option<S>, [f32; 3], f32);
/// +0x6a5c50 as the block calls it: origin, direction, and the captures cap[80] / cap[88].
pub type TyreCast<'a, S> = dyn FnMut([f32; 3], [f32; 3], &mut [f32; 3], &mut f32) -> Option<CastHit<S>> + 'a;

/// The block's inputs.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PostIn {
    /// the wheel's position and its up axis (the step's locals at rbp+0x40, rbp+0x5f0)
    pub wheel: [f32; 3],
    pub up: [f32; 3],
    /// t+0x338 and t+0x10
    pub t338: f32,
    pub t10: f32,
    /// CSP's byte +0x28031fc set and byte +0x28031ff == 2: the first cast is the track caster's
    pub mode2: bool,
    /// the depth a surface whose table byte 18 is set sinks the point by (rbp+0x218)
    pub sink: f32,
}

/// `i` (the step's locals) with the Tyre's t338 and t10.
pub fn with_mem(m: &impl super::heap::Mem, tyre: usize, i: PostIn) -> PostIn {
    PostIn { t338: m.f32(tyre + 0x338), t10: m.f32(tyre + 0x10), ..i }
}

/// The step's locals the block reads and writes: whether there is a contact (r12b), its point
/// (rbp+0x88), normal (rbp-0x8) and surface (r14), and the tyre cast's captures: the first noisy point
/// (rbp+0xd8, cap[80]) and the first kept noise (rbp+0x194, cap[88]), f32::MAX while unset, which the
/// block's own cast may set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Post<S> {
    pub found: bool,
    pub contact: [f32; 3],
    pub normal: [f32; 3],
    pub surface: Option<S>,
    pub first_point: [f32; 3],
    pub first_noise: f32,
}

/// What the block writes besides the locals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PostOut {
    /// t+0x5a2
    pub height: u8,
    /// t+0x3f4 (the contact point), when written
    pub t3f4: Option<[f32; 3]>,
    /// t+0x3e8, when written (the first point once there is one)
    pub t3e8: Option<[f32; 3]>,
    /// no contact at entry: t+0x410, +0x300, +0x31c, +0x2e8, +0x604 (8 bytes each) and +0x314 (4) are zeroed
    pub reset: bool,
    /// added to the record's +0x210 → +0x2240 + 4·wheel (the global +0x28155f0[wheel + 4·car] takes
    /// `first_noise` either way)
    pub noise: Option<f32>,
}

fn unset(v: f32) -> bool {
    // ucomiss against f32::MAX: equal or unordered
    v == f32::MAX || v.is_nan()
}

/// The block. `tyre_cast(origin, dir, first_point, first_noise)`: +0x6a5c50 on one ray of 10 m with
/// the captures, the hit's surface (the mesh's slot +16), normal and distance. `track_cast(origin, dir)`: the caster's slot +8, 10 m. `sinks`: the
/// surface's table byte 18 (+0x6f06a0). `to_local`: the car body's slot +0x68 (worldToLocalNormal).
pub fn post<S: Copy>(
    i: &PostIn,
    l: &mut Post<S>,
    tyre_cast: &mut TyreCast<S>,
    track_cast: &mut dyn FnMut([f32; 3], [f32; 3]) -> Option<Found<S>>,
    sinks: &dyn Fn(S) -> bool,
    to_local: &dyn Fn([f32; 3]) -> [f32; 3],
) -> PostOut {
    let mut out = PostOut { height: 0, t3f4: None, t3e8: None, reset: !l.found, noise: None };
    if !l.found {
        let d = [-i.up[0], -i.up[1], -i.up[2]];
        let hit = if i.mode2 {
            track_cast(i.wheel, d)
        } else {
            tyre_cast(i.wheel, d, &mut l.first_point, &mut l.first_noise).map(|(surface, normal, dist)| Found {
                surface,
                point: [i.wheel[0] + d[0] * dist, i.wheel[1] + d[1] * dist, i.wheel[2] + d[2] * dist],
                normal,
            })
        };
        match hit {
            Some(f) => {
                let a = [f.point[0] - i.wheel[0], f.point[1] - i.wheel[1], f.point[2] - i.wheel[2]];
                let x = ((a[1] * d[1] + a[0] * d[0]) + a[2] * d[2]).abs() - i.t338;
                let x = x * 100.0;
                // comiss/jnb: below 0 or NaN takes 0; minss then cvttss2si
                out.height = if x >= 0.0 { x.min(254.0) } else { 0.0 } as i32 as u8;
                let sink = if f.surface.is_some_and(sinks) { i.sink } else { 0.0 };
                let p = [f.point[0], f.point[1] + sink, f.point[2]];
                *l = Post { found: true, contact: p, normal: f.normal, surface: f.surface, ..*l };
                out.t3f4 = Some(p);
                if unset(l.first_point[0]) {
                    l.first_point = p;
                }
            }
            None => {
                let r = i.t338;
                out.t3f4 = Some([i.wheel[0] + d[0] * r, i.wheel[1] + d[1] * r, i.wheel[2] + d[2] * r]);
                out.height = 255;
            }
        }
    }
    if !unset(l.first_noise) {
        out.noise = Some(l.first_noise);
    }
    let r2 = i.t10 + i.t10;
    let (dx, dz) = (l.contact[0] - i.wheel[0], l.contact[2] - i.wheel[2]);
    // the 2D dot (+0x2be3c0) and the body's slot +0x68 only when the distance test fails
    if dz * dz + dx * dx >= r2 * r2 || !(to_local(i.up)[1] >= 0.2) || unset(l.first_point[0]) {
        match track_cast(i.wheel, [0.0, -1.0, 0.0]) {
            Some(f) => l.first_point = f.point,
            None => out.height = 255,
        }
    }
    if !unset(l.first_point[0]) {
        out.t3e8 = Some(l.first_point);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: [f32; 3] = [0.0, 1.0, 0.0];

    fn run(found: bool, cast: Option<(Option<u8>, [f32; 3], f32)>, probe: Option<[f32; 3]>, first: f32, tilt: f32) -> (Post<u8>, PostOut, usize) {
        let i = PostIn { wheel: [1.0, 2.0, 3.0], up: UP, t338: 0.25, t10: 0.35, mode2: false, sink: 0.05 };
        let mut l = Post { found, contact: [1.0, 1.7, 3.0], normal: UP, surface: None, first_point: [first, 0.0, 0.0], first_noise: f32::MAX };
        let mut probes = 0;
        let out = post(
            &i,
            &mut l,
            &mut |_, _, _, noise| {
                // a cast that keeps a noise: the block adds it to the record's sum
                if cast.is_some() {
                    *noise = 0.5;
                }
                cast
            },
            &mut |_, d| {
                assert_eq!(d, [0.0, -1.0, 0.0]);
                probes += 1;
                probe.map(|point| Found { surface: None, point, normal: UP })
            },
            &|s| s == 7,
            &|_| [0.0, tilt, 0.0],
        );
        (l, out, probes)
    }

    #[test]
    fn branches() {
        // a contact at entry: height 0, no reset, no probe while the first point is known and the body upright
        let (l, o, n) = run(true, None, None, 0.5, 1.0);
        assert_eq!((o.height, o.reset, n, o.t3e8), (0, false, 0, Some(l.first_point)));
        // the down cast hits 0.5 m below: 25 cm gap; the sinking surface moves the point down by its depth
        let (l, o, n) = run(false, Some((Some(7), UP, 0.5)), None, f32::MAX, 1.0);
        assert_eq!((o.height, o.reset, n, l.found, l.contact), (25, true, 0, true, [1.0, 1.55, 3.0]));
        assert_eq!((l.first_point, o.t3f4, o.noise), (l.contact, Some(l.contact), Some(0.5)));
        // nothing below: 255, the point at t+0x338 down, a probe (the first point is unset) that finds nothing
        let (l, o, n) = run(false, None, None, f32::MAX, 1.0);
        assert_eq!((o.height, n, l.found, o.t3f4, o.t3e8), (255, 1, false, Some([1.0, 1.75, 3.0]), None));
        // a tipped body probes; the probe's point becomes the first point, the height stays 0
        let (l, o, n) = run(true, None, Some([9.0, 0.0, 9.0]), 0.5, 0.1);
        assert_eq!((o.height, n, l.first_point, o.t3e8), (0, 1, [9.0, 0.0, 9.0], Some([9.0, 0.0, 9.0])));
        // a gap above 254 cm clamps; a NaN body axis probes
        let (_, o, n) = run(false, Some((None, UP, 9.0)), Some([0.0; 3]), 0.5, f32::NAN);
        assert_eq!((o.height, n), (254, 1));
    }
}
