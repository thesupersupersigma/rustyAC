// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 3: what dwrite.dll 4305's tyre step +0x6a0570 does between the radial-rate block
//! (row 2, csp::tyre_rate) and the ray grid (row 4), +0x6a0cd7 to +0x6a1438, with +0x8ccf90,
//! +0x61fed0 and +0x69ef00 inline: the reset timer, the speed scale on four tyre fields, the field
//! resets, the hub frame copy, the guard on an infinite wheel speed, the hub nudge, the ray grid's
//! size and the per-wheel load sums. The hub's matrix and the car's speed come from acs (inputs).
//! Offsets: `t*` the acs Tyre's, `e*` CSP's car extension's, `o*` the extended object's (e+0x210).
//! The block's mode-1 call (+0x69f060) is dead code: the mode is 0 or 2, never 1.

use super::lut::minss;

/// The block's inputs as the tyre, the extension and the object hold them when it starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameIn {
    pub wheel: usize,
    pub dt: f32,
    /// e+0xc4 (a count-down), e+0xbc, e+0xc0, e+0xc8
    pub timer: f32,
    pub ebc: f32,
    pub ec0: f32,
    pub ec8: f32,
    /// [e+0x320]+0xd94 and [e+0x320]+0xa60, the wheel's
    pub limit: f32,
    pub level: f32,
    pub t350: f64,
    pub t678: u32,
    pub t54: f32,
    pub t67c: f32,
    pub t680: f32,
    pub t20: f32,
    pub t448: f32,
    pub t2fc: f32,
    /// t+0x0, t+0x4, t+0x8
    pub t0: [f32; 3],
    /// the hub's matrix (its vtable +8), four rows of four
    pub hub: [f32; 16],
    /// the nudge's gates: t+0x30c, a swapped hub (t+0x5a4 & 4), [t+0x640]+0x3d10 (no car: None)
    pub t30c: u8,
    pub swapped: bool,
    pub car3d10: Option<i32>,
    /// the speed scale's gates: [o]+0xb6, o+0x238
    pub scale_on: bool,
    pub o238: i32,
    /// the grid's gates and sizes: e+0xb0, CSP's global +0x2746f90, o+0x74c, o+0x750, o+0x754,
    /// o+0x7a8, the car's speed ([e+0x318]+0x3e90), [e+0x308] set and its +8
    pub eb0: i32,
    pub global: bool,
    pub n: i32,
    pub m: i32,
    pub angle: f32,
    pub o7a8: u8,
    pub speed: f32,
    pub wheel_off: bool,
    /// o+0x2220, o+0x2230, the wheel's
    pub load: f32,
    pub held: f32,
    /// [e+0x310] when set with its +8: its +0x4a8 and +0x518 entries for the wheel
    pub extra: Option<(f32, [f32; 3])>,
    /// CSP's TYRE_SHIFT_SURFACE_PROPERLY
    pub shift: bool,
}

/// What the block leaves: the fields it writes and the step's locals the later rows read. It also
/// zeroes t+0x2e8, +0x300 (8 bytes), +0x308, +0x310, +0x32c, +0x334, +0x410 (8), o+0x2220, o+0x2230.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameOut {
    pub timer: f32,
    /// t+0x378 zeroed
    pub reset: bool,
    pub t6c: u32,
    pub t67c: f32,
    pub t680: f32,
    pub t20: f32,
    pub t448: f32,
    pub t2fc: f32,
    /// t+0x3a8..+0x3e8: the hub's matrix with its fourth row's first three zeroed; t+0x5f8: that row
    pub t3a8: [f32; 16],
    pub t5f8: [f32; 3],
    /// CSP logs "Should Not Reach: Wheel Angular Velocity Infinite"
    pub guard: bool,
    /// the vector handed to the hub's vtable +0x20
    pub nudge: Option<[f32; 3]>,
    pub n: i32,
    pub m: i32,
    pub mode: u8,
    pub load: f32,
    pub dir: [f32; 3],
    pub held: f32,
    /// o+0x2240
    pub sum: f32,
}

/// +0x61fed0
fn normalize(v: [f32; 3]) -> [f32; 3] {
    let k = 1.0 / ((v[1] * v[1] + v[0] * v[0]) + v[2] * v[2]).sqrt();
    [k * v[0], k * v[1], k * v[2]]
}

/// +0x69ef00 (a, b): a when a.y < -0.9999, else b turned by the rotation that takes up to a.
fn turn(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    if f32::from_bits(0xbf7ff972) > a[1] {
        return a;
    }
    let (bx, bz, y1) = (-b[0], -b[2], a[1] + 1.0);
    let by = y1 * b[1];
    let d = (bx * a[0] + by) + bz * a[2];
    let (x, y, z) = (d * a[0] - bx * y1, d * y1 - by, d * a[2] - y1 * bz);
    let k = 1.0 / ((y * y + x * x) + z * z).sqrt();
    [k * x, k * y, k * z]
}

// the negated compares are CSP's comiss/jbe: NaN takes the other branch
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub fn frame(i: &FrameIn) -> FrameOut {
    // ucomiss/je: NaN counts as zero
    let zero = |x: f32| x == 0.0 || x.is_nan();
    let (mut timer, mut reset) = (i.timer, false);
    if timer > 0.0 {
        timer -= i.dt;
    } else {
        reset = !(i.ebc > i.limit) || i.t350 as f32 >= i.ec0 || !(i.ec8 > i.level);
    }
    let (mut t67c, mut t680, mut t20, mut t448) = (i.t67c, i.t680, i.t20, i.t448);
    if i.scale_on {
        let x = i.t54 * f32::from_bits(0x44505555);
        let x = if x >= 0.0 { minss(x, 1.0) } else { 0.0 };
        let k = 1.0 - x * f32::from_bits(0x3df5c290);
        (t680, t67c) = (k * t680, k * t67c);
        if i.o238 < 1 {
            let x = 1.0 - (i.t54 - f32::from_bits(0x38d1b717)) * 2000.0;
            let k = if x >= f32::from_bits(0x3f333333) { minss(x, 1.0) } else { f32::from_bits(0x3f333333) };
            t20 *= (k - 1.0) * f32::from_bits(0x40370a3d) + 1.0;
            t448 /= k;
        }
    }
    let guard = i.t2fc.to_bits() & 0x7f80_0000 == 0x7f80_0000;
    let nudge = (i.t30c == 0 && !i.swapped && i.car3d10 == Some(1)).then(|| {
        let s = (i.t0[2] + i.t0[0]) + i.t0[1];
        [i.hub[0] * s, i.hub[1] * s, i.hub[2] * s]
    });
    let (mut n, mut m) = (0, 0);
    if i.eb0 == 0 && !i.global {
        (n, m) = (i.n, i.m);
        if !(i.speed >= 10.0) && i.angle / (m.wrapping_add(1) as f32) > 2.0 && i.o7a8 == 0 {
            m = m.wrapping_add(m);
        }
        if i.wheel != 0 && i.wheel_off {
            (n, m) = (0, 0);
        }
    }
    let (mut load, mut dir) = (i.load, [0.0, 1.0, 0.0]);
    if let Some((add, v)) = i.extra {
        load += add;
        if !zero(v[1]) {
            let v = normalize(v);
            dir = if zero(dir[1]) { v } else { turn(v, dir) };
        }
    }
    FrameOut {
        timer,
        reset,
        t6c: i.t678,
        t67c,
        t680,
        t20,
        t448,
        t2fc: if guard { 0.0 } else { i.t2fc },
        t3a8: { let mut h = i.hub; h[12..15].fill(0.0); h },
        t5f8: [i.hub[12], i.hub[13], i.hub[14]],
        guard,
        nudge,
        n,
        m,
        mode: if i.shift { 2 } else { 0 },
        load,
        dir,
        held: i.held,
        sum: i.held + load,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_keeps_up_and_normalize_scales() {
        assert_eq!(turn([0.0, 1.0, 0.0], [0.0, 1.0, 0.0]), [0.0, 1.0, 0.0]);
        assert_eq!(turn([0.0, -1.0, 0.0], [0.0, 1.0, 0.0]), [0.0, -1.0, 0.0]);
        assert_eq!(normalize([0.0, 2.0, 0.0]), [0.0, 1.0, 0.0]);
        // the grid doubles below 10 m/s when the angle per ray is over 2, unless the wheel is off
        let mut i = FrameIn { wheel: 1, dt: 0.003, timer: 0.0, ebc: 1.0, ec0: 1.0, ec8: 1.0, limit: 0.0, level: 0.0, t350: 0.0, t678: 7, t54: 0.0, t67c: 1.0, t680: 1.0, t20: 1.0, t448: 1.0, t2fc: f32::INFINITY, t0: [0.0; 3], hub: [0.0; 16], t30c: 0, swapped: false, car3d10: None, scale_on: false, o238: 0, eb0: 0, global: false, n: 2, m: 3, angle: 9.0, o7a8: 0, speed: 1.0, wheel_off: false, load: 1.0, held: 2.0, extra: None, shift: false };
        let o = frame(&i);
        assert_eq!((o.n, o.m, o.guard, o.t2fc, o.reset, o.sum), (2, 6, true, 0.0, false, 3.0));
        i.wheel_off = true;
        assert_eq!((frame(&i).n, frame(&i).m), (0, 0));
    }
}
