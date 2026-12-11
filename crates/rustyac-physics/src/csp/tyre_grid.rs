// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 4: the rays dwrite.dll 4305's tyre step +0x6a0570 hands its raycast (+0x6a5c50),
//! +0x6a1495 to the call at +0x6a27f2 (the grid) or +0x6a3ad5 (one ray), with +0x6ab050 (vector
//! times 3x3), +0x6aca80 (3x3 times 3x3) and CSP's static sincosf (+0x1de4670) inline. The grid
//! also moves o+0x20f0[wheel] to o+0x20e0[wheel] and zeroes it; after the raycast +0x6abef0 sets
//! the wheel's surface list (e+0x3d8 + 16 * wheel) to t+0x424 zeroes (t+0x424 as the block began).
//! Neither is data the rays need, so the caller does both. Offsets: `t*` the acs Tyre's, `o*` the extended object's.

use super::heap::Mem;
use rustyac_math::{atanf, cosf, sinf};

/// One ray as +0x6a5c50 takes it: origin, direction, length.
pub type Ray = [f32; 7];

/// The block's inputs.
#[derive(Debug, Clone, Copy)]
pub struct GridIn<'a> {
    /// the hub's matrix (row 3's input), four rows of four: side row 0, up row 1, position row 3
    pub hub: [f32; 16],
    /// row 3's hub position (rbp+0x40): the single ray's origin
    pub origin: [f32; 3],
    /// CSP's global dword +0x28031fc: the grid is off when its byte 0 is set and byte 3 is 2
    pub global: u32,
    /// row 3's grid sizes
    pub n: i32,
    pub m: i32,
    /// o+0x6b0 and o+0x690, the wheel's
    pub offset: [f32; 2],
    pub t2fc: f32,
    pub t50: f32,
    pub t10: f32,
    /// o+0x754, degrees
    pub step: f32,
    /// the axle's rows ([o+0x760][wheel / 2]), at least n + 1
    pub table: &'a [[f64; 3]],
}

const P: [u32; 4] = [0x4049_0000, 0x3a7d_a000, 0x3422_2000, 0x2cb4_611a];
const A: [u32; 4] = [0x362e_def8, 0xb94f_b7ff, 0x3c08_8766, 0xbe2a_aaa6];

fn f(bits: u32) -> f32 {
    f32::from_bits(bits)
}

/// +0x1de5240 / +0x1de4900 (the same sums on SSE4.1 and SSE2) for |x| <= 10000: N = |x| / pi
/// rounded, r = |x| - N pi in four parts, an odd polynomial in r, the sign of x and of N's parity.
fn sin_lane(x: f32) -> f32 {
    let a = x.abs();
    let k = a * f(0x3ea2_f983) + f(0x4b40_0000);
    let nn = k - f(0x4b40_0000);
    let r = (((a - f(P[0]) * nn) - f(P[1]) * nn) - f(P[2]) * nn) - f(P[3]) * nn;
    let r2 = r * r;
    let r = f(r.to_bits() ^ (k.to_bits() << 31));
    let p = ((f(A[0]) * r2 + f(A[1])) * r2 + f(A[2])) * r2 + f(A[3]);
    let y = r + (r2 * p) * r;
    f(y.to_bits() ^ (x.to_bits() & 0x8000_0000))
}

/// CSP's sincosf (+0x1de4670): x and 1 - x x / 2 below 2^-13, else the sines of x and |x| + pi/2.
/// NaN takes CSP's unordered-compare branches, hence the negated tests.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub fn sincosf(x: f32) -> (f32, f32) {
    let a = x.abs();
    if !(a >= f(0x3900_0000)) {
        return (x, 1.0 - a * a * 0.5);
    }
    let c = a + f(0x3fc9_0fdb);
    if !(c <= 10000.0) {
        // unproven: CSP reduces |x| > 10000 (and NaN) by a table (+0x1de544b); no grid angle is near
        static LOGGED: std::sync::Once = std::sync::Once::new();
        LOGGED.call_once(|| eprintln!("CSP tyres: a grid angle above 10000 (unproven: tyre_grid.rs sincosf)"));
        return (sinf(x), sinf(c));
    }
    (sin_lane(x), sin_lane(c))
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
/// +0x6ab050: row vector times 3x3
fn vm(v: [f32; 3], m: &[f32; 9]) -> [f32; 3] {
    [(v[0] * m[0] + v[1] * m[3]) + v[2] * m[6], (v[0] * m[1] + v[1] * m[4]) + v[2] * m[7], (v[0] * m[2] + v[1] * m[5]) + v[2] * m[8]]
}

/// v turned by `angle` about k: (I + S sin / |k|) + S S (1 - cos) / |k|^2, S k's cross matrix.
fn turn(v: [f32; 3], k: [f32; 3], angle: f32) -> [f32; 3] {
    let s = [0.0, k[2], -k[1], -k[2], 0.0, k[0], k[1], -k[0], 0.0];
    let k2 = (k[0] * k[0] + k[1] * k[1]) + k[2] * k[2];
    // +0x6aca80
    let s2: [f32; 9] = std::array::from_fn(|e| {
        let (i, j) = (e / 3, e % 3);
        (s[3 * i] * s[j] + s[3 * i + 1] * s[3 + j]) + s[3 * i + 2] * s[6 + j]
    });
    let (sin, cos) = sincosf(angle);
    let (cf, sf) = ((1.0 - cos) / k2, sin / k2.sqrt());
    let ident = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0f32];
    let r: [f32; 9] = std::array::from_fn(|e| (ident[e] + s[e] * sf) + s2[e] * cf);
    vm(v, &r)
}

/// The rays, in CSP's order.
pub fn rays(i: &GridIn) -> Vec<Ray> {
    let h = &i.hub;
    let (side, pos) = ([h[0], h[1], h[2]], [h[12], h[13], h[14]]);
    let down = [-h[4], -h[5], -h[6]];
    let on = i.global as u8 == 0 || (i.global >> 24) as u8 != 2;
    if !on || (i.n <= 0 && i.m <= 0) {
        let o = i.origin;
        return vec![[o[0], o[1], o[2], down[0], down[1], down[2], 3.0]];
    }
    let (n, m) = (i.n, i.m);
    let m3 = [h[0], h[1], h[2], h[4], h[5], h[6], h[8], h[9], h[10]];
    let len = i.t2fc.abs() * i.t50 + i.t10;
    let step = i.step * f(0x3c8e_fa36);
    let pos = add(pos, vm([i.offset[0], 0.0, i.offset[1]], &m3));
    let mut out = vec![[pos[0], pos[1], pos[2], down[0], down[1], down[2], len]];
    let back = [-side[0], -side[1], -side[2]];
    for (from, sign) in [(0, 1), (1, -1)] {
        for v in from..=m {
            let dir = if v == 1 && m == 1 {
                turn(down, back, (sign as f32 * step) * 0.5)
            } else if m >= 1 {
                turn(down, back, (v as f32 / m as f32) * (sign as f32 * step))
            } else {
                down
            };
            // +0x2be0a0: dir x side
            let axis = [dir[1] * side[2] - dir[2] * side[1], dir[2] * side[0] - side[2] * dir[0], dir[0] * side[1] - side[0] * dir[1]];
            for s in [1, -1] {
                for k in 0..(n + 1).max((m > 0 && v > 0) as i32) {
                    if k == n && !(v != 0 && s == 1) {
                        continue;
                    }
                    let row = i.table[(n - k) as usize];
                    let d0s = row[0] as f32 * s as f32;
                    let d2s = (s as f64 * row[2]) as f32;
                    let d1 = row[1] as f32;
                    let base = add(add(pos, scale(side, d0s)), scale(dir, d1));
                    let o2 = add(base, scale(dir, len));
                    let a = atanf(d2s);
                    let r = turn(dir, axis, -a);
                    let mut l = len;
                    if d2s != 0.0 && !d2s.is_nan() {
                        let q = (d0s / d2s).abs() as f64;
                        let (v0, v1) = (row[0] - 0.0, row[1] - (row[1] - q));
                        let dist = (v0 * v0 + v1 * v1).sqrt() as f32;
                        let c = ((d1 + len) / cosf(a)).abs();
                        l = if c < dist { c } else { dist };
                    }
                    let o = [o2[0] - r[0] * l, o2[1] - r[1] * l, o2[2] - r[2] * l];
                    out.push([o[0], o[1], o[2], r[0], r[1], r[2], l]);
                }
            }
        }
    }
    out
}

/// +0x8cd060: one axle's rows (the offset across the tread, then two profile curves), built by the
/// car's step (+0x58bace) from Tyre 0's (front) or Tyre 2's (rear) width and radius (t+0xc, t+0x10)
/// while o+0x760 holds fewer than two axles, with o+0x74c (`n`) and o+0x758 (`ratio`) as they are
/// then. x walks from 0 in 1e-6 steps; a row is kept each time the first curve's arc length since
/// the last one reaches width / 2n * ratio, until there are n + 1. The two tables it also fills
/// (o+0x778, o+0x790: x against each curve, as f32) are left out: no piece of the step reads them.
pub fn table(n: i32, ratio: f32, width: f32, radius: f32) -> Vec<[f64; 3]> {
    use rustyac_math::csp::pow;
    // CSP would loop forever on these (every curve value NaN, no row ever kept)
    assert!(width > 0.0 && radius.is_finite() && ratio > 0.0, "csp::tyre_grid::table: width {width}, radius {radius}, ratio {ratio}");
    let f = f64::from_bits;
    let spacing = f64::from(width / (2 * n.max(1)) as f32 * ratio);
    let (step, w, r) = (f(0x3eb0_c6f7_a0b5_ed8d), f64::from(width), f64::from(radius));
    let mut rows = Vec::new();
    let (mut x, mut arc, mut last) = (0.0f64, 0.0f64, 0.0f64);
    while rows.len() < (n + 1).max(0) as usize {
        if x < step {
            rows.push([0.0; 3]);
        } else if n > 0 {
            let xs = x as f32;
            let a = f64::from(xs.abs());
            let inv = 1.0 / w;
            let p = pow(a * f(0x3fee_b851_e000_0000) * inv, f(0x4016_cccc_c000_0000)) * r * (w * f(0x402c_cccc_c000_0000));
            let u = a * f(0x3ff7_5c29_0000_0000) * inv;
            let mut u12 = u * u * u;
            u12 *= u12;
            u12 *= u12;
            let y = u12 * u * u12 * (w * -127.0 * r) - p;
            let ws = if xs < 0.0 { -w } else { w };
            let q = inv * inv;
            let mut c = q * f(0x4012_2cc4_aec3_fdb0) * f(0x4001_0d84_5bf4_8800) * (q * q);
            c *= c;
            c *= c;
            let mut a24 = a * a * a;
            a24 *= a24;
            a24 *= a24;
            a24 *= a24;
            let z = a24 * (ws * r) * (c * (inv * f(0xc0b2_1b80_07f0_0000)))
                - pow(inv * f(0x3fee_b851_e000_0000), f(0x4016_cccc_c000_0000)) * f(0x4054_851e_a3ae_1480) * (pow(a, f(0x4012_cccc_c000_0000)) * ws * r);
            if arc >= spacing {
                rows.push([x, y, z]);
                arc = 0.0;
            }
            arc += ((y - last) * (y - last) + f(0x3d71_9799_812d_ea11)).sqrt();
            last = y;
        }
        x += step;
    }
    rows
}

/// The axle's rows ([o+0x760][wheel / 2], n + 1 of them) the grid reads.
pub fn read_table(m: &impl Mem, obj: usize, wheel: usize, n: i32) -> Vec<[f64; 3]> {
    let rows = m.ptr(m.ptr(obj + 0x760) + 24 * (wheel / 2));
    (0..(n + 1).max(0) as usize).map(|k| [0, 8, 16].map(|o| m.f64(rows + 24 * k + o))).collect()
}

/// The block's inputs read at the Tyre `tyre` and the object `obj`; the hub matrix, row 3's hub
/// position and grid sizes (step locals) and CSP's global +0x28031fc come from the caller.
#[allow(clippy::too_many_arguments)]
pub fn read_in<'a>(m: &impl Mem, tyre: usize, obj: usize, hub: [f32; 16], origin: [f32; 3], global: u32, n: i32, mm: i32, table: &'a [[f64; 3]]) -> GridIn<'a> {
    let w = m.i32(tyre + 0x628) as usize;
    GridIn {
        hub,
        origin,
        global,
        n,
        m: mm,
        offset: [m.f32(obj + 0x6b0 + 4 * w), m.f32(obj + 0x690 + 4 * w)],
        t2fc: m.f32(tyre + 0x2fc),
        t50: m.f32(tyre + 0x50),
        t10: m.f32(tyre + 0x10),
        step: m.f32(obj + 0x754),
        table,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_counts_and_centre_ray() {
        let mut hub = [0.0f32; 16];
        (hub[0], hub[5], hub[10], hub[13]) = (1.0, 1.0, 1.0, 0.3);
        let table = [[0.0, 0.0, 0.0], [0.05, 0.01, 0.0], [0.1, 0.02, 0.2]];
        let i = GridIn { hub, origin: [0.0; 3], global: 0, n: 2, m: 1, offset: [0.0; 2], t2fc: 0.0, t50: 0.0, t10: 0.4, step: 10.0, table: &table };
        let r = rays(&i);
        assert_eq!(r.len(), 15);
        assert_eq!(r[0], [0.0, 0.3, 0.0, 0.0, -1.0, 0.0, 0.4]);
        assert_eq!(rays(&GridIn { n: 0, m: 0, ..i }).len(), 1);
        assert_eq!(sincosf(0.0), (0.0, 1.0));
    }

    #[test]
    fn table_rows() {
        let t = table(3, 1.3, 0.2, 0.3);
        assert_eq!(t.len(), 4);
        assert_eq!(t[0], [0.0; 3]);
        assert!(t.windows(2).all(|p| p[1][0] > p[0][0]) && t[3][1] < 0.0);
        assert_eq!(table(0, 1.3, 0.2, 0.3), vec![[0.0; 3]]);
    }
}
