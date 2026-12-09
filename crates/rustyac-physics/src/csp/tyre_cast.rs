// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 5: dwrite.dll 4305's tyre raycast +0x6a5c50 (the tyre step's lambda, called at
//! +0x6a27f2, +0x6a3ad5 and +0x6a407f) around the batch +0x91aac0 (`csp_ray::Scene::tyre_rays`).
//! In order: (A) a hysteresis that lengthens the rays that hit last time (a 1024-byte table per
//! wheel and car, +0x2856a60); (B) the batch, or with a surface offset the shifted casts +0x6ab100
//! / +0x6ab370 and the depth of surfaces whose table byte 18 is set; (C) in mode 2 the "precise sine
//! noise" +0x69f060 on surfaces with a sine height or granularity, which moves each hit and turns
//! its normal (+0x69ef00). The surface lookup (row 6) and the batch come from the caller.
#![allow(clippy::neg_cmp_op_on_partial_ord)] // a NaN takes CSP's branch, as `!(a > b)` does

/// One ray as +0x6a5c50 takes it: origin, direction, length.
pub type Ray = [f32; 7];

/// One answer (24 B: mesh, normal, distance); a miss has no mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub mesh: Option<u32>,
    pub normal: [f32; 3],
    pub distance: f32,
}

/// What +0x6a5c50 reads of a hit's surface (row 6's lookup): the surface's sine height (+168),
/// length (+172) and granularity (+184), and its CSP table entry (+0x28173a0, 48 B by index +124).
#[derive(Debug, Clone, Copy, Default)]
pub struct Surface {
    pub sin_height: f32,
    pub sin_length: f32,
    pub granularity: f32,
    /// entry byte 14: the noise kind (> 0 noise, -1 noise when enabled, else the plain sine)
    pub kind: i8,
    /// entry byte 17: kind -1 takes the noise when CSP's global +0x2803216 is set too
    pub noise_ok: bool,
    /// entry byte 18: the hit sinks by the depth
    pub sinks: bool,
    /// entry byte 15 and f32 +8: the noise kinds' octaves and persistence
    pub octaves: i8,
    pub persistence: f32,
}

/// The lambda's captures, read and written.
#[derive(Debug)]
pub struct CastIn<'a> {
    /// *cap[0]: the hysteresis length
    pub hysteresis: f32,
    /// the (wheel, car) table at +0x2856a60, zeroed when CSP allocates it: bytes 0..512 the rays that hit, 512.. the ones before
    pub held: &'a mut [u8; 1024],
    /// *cap[32]: the depth byte-18 surfaces sink by
    pub depth: f32,
    /// *cap[40]: the height the shifted casts move the rays by
    pub height: f32,
    /// cap[48]: the ground plane's normal; its y is set to 1 after a shifted cast
    pub plane: &'a mut [f32; 3],
    /// cap[56] +48 / +56: the point the plane goes through (x, z)
    pub origin: [f32; 2],
    /// *cap[64]
    pub mode: u8,
    /// the Tyre's +0xc (the noise normal's width) and +0x10 (the noise point's longest distance)
    pub width: f32,
    pub reach: f32,
    /// *cap[80]: the first noisy hit's point, set while it is f32::MAX
    pub first_point: &'a mut [f32; 3],
    /// *cap[88]: the first kept noisy hit's noise, set while it is f32::MAX
    pub first_noise: &'a mut f32,
    /// CSP's global bytes +0x2803215 (the sine writes its normal) and +0x2803216 (kind -1 noise on)
    pub sine_normal: bool,
    pub noise_on: bool,
}

/// +0x6a5c50: the rays (lengths and heights restored as CSP leaves them) and the answers. Returns
/// whether the hysteresis ran (CSP then points cap[16] at `held[512..]` and sets *cap[24] = 0.5).
pub fn cast(
    rays: &mut [Ray],
    i: &mut CastIn,
    batch: &mut dyn FnMut(&[Ray]) -> Vec<Hit>,
    surface: &dyn Fn(u32) -> Option<Surface>,
) -> (Vec<Hit>, bool) {
    let n = rays.len();
    let held = (n as u32).wrapping_sub(2) <= 0x1fe && i.hysteresis > 0.0;
    if held {
        for (ray, _) in rays.iter_mut().zip(i.held.iter()).skip(1).filter(|(_, &h)| h != 0) {
            ray[6] += i.hysteresis;
        }
    }
    let (depth, height) = (i.depth, i.height);
    let mut hits;
    if depth == 0.0 && height == 0.0 {
        hits = batch(rays);
    } else if height == 0.0 && i.plane[1] == 1.0 {
        hits = batch(rays);
        sink(rays, &mut hits, depth, surface);
    } else {
        hits = shifted(rays, i, batch);
        if depth != 0.0 {
            sink(rays, &mut hits, depth, surface);
        }
        i.plane[1] = 1.0;
    }
    if i.mode == 2 {
        for (ray, hit) in rays.iter().zip(hits.iter_mut()) {
            let Some(mesh) = hit.mesh else { continue };
            if !(-0.01f32 > ray[4]) {
                continue;
            }
            let Some(s) = surface(mesh).filter(|s| s.sin_height != 0.0 || s.granularity != 0.0)
            else {
                continue;
            };
            let d = if ray[6] < i.reach { ray[6] } else { i.reach };
            let point = [
                ray[0] + ray[3] * d,
                ray[1] + ray[4] * d,
                ray[2] + ray[5] * d,
            ];
            let mut normal = [0.0, 1.0, 0.0];
            let noise = sine_noise(i.width, i.noise_on, i.sine_normal, &s, point, &mut normal);
            if i.first_point[0] == f32::MAX {
                let t = hit.distance;
                *i.first_point = [
                    ray[0] + ray[3] * t,
                    ray[1] + ray[4] * t,
                    ray[2] + ray[5] * t,
                ];
            }
            hit.distance -= (-1.0 / ray[4]) * noise;
            if hit.distance < 0.0 || hit.distance > ray[6] {
                hit.mesh = None;
                continue;
            }
            if normal[1] != 1.0 {
                hit.normal = turn(hit.normal, normal);
            }
            if *i.first_noise == f32::MAX {
                *i.first_noise = noise;
            }
        }
    }
    if held && n > 1 {
        for k in 1..n {
            let old = i.held[k];
            i.held[k] = hits[k].mesh.is_some() as u8;
            i.held[512 + k] = old;
            if old != 0 {
                rays[k][6] -= i.hysteresis;
            }
        }
    }
    (hits, held)
}

/// +0x6a5c50's and +0x6ab370's sink: hits on byte-18 surfaces move by the depth over the ray's
/// steepness and are dropped past the ray's length.
fn sink(rays: &[Ray], hits: &mut [Hit], depth: f32, surface: &dyn Fn(u32) -> Option<Surface>) {
    for (ray, hit) in rays.iter().zip(hits.iter_mut()) {
        let Some(mesh) = hit.mesh else { continue };
        if surface(mesh).is_some_and(|s| s.sinks) {
            let steep = ray[4].abs();
            hit.distance -= depth / if steep > 0.01 { steep } else { 0.01 };
            if ray[6] < hit.distance {
                hit.mesh = None;
            }
        }
    }
}

/// +0x6ab100 (+0x6ab370 adds the sink after it): each ray's origin moved up to the plane through
/// `origin` at its end point, the batch, the heights put back and every normal turned by the plane.
fn shifted(rays: &mut [Ray], i: &CastIn, batch: &mut dyn FnMut(&[Ray]) -> Vec<Hit>) -> Vec<Hit> {
    let p = *i.plane;
    let inv = 1.0 / p[1];
    let (kz, kx) = (inv * p[2], inv * p[0]);
    let saved: Vec<f32> = rays.iter().map(|r| r[1]).collect();
    for r in rays.iter_mut() {
        let z = (r[2] + r[5] * r[6]) - i.origin[1];
        let x = (r[0] + r[3] * r[6]) - i.origin[0];
        r[1] -= (i.height - x * kx) - z * kz;
    }
    let mut hits = batch(rays);
    for ((r, y), hit) in rays.iter_mut().zip(saved).zip(hits.iter_mut()) {
        r[1] = y;
        // a miss's normal is whatever the answer held: turned too, never read
        if hit.mesh.is_some() {
            hit.normal = turn(hit.normal, p);
        }
    }
    hits
}

/// +0x69ef00: `n` turned by the rotation taking up (0, 1, 0) to `p`, kept when it points (nearly) down.
pub fn turn(n: [f32; 3], p: [f32; 3]) -> [f32; 3] {
    // comiss/jbe: a NaN y goes on to the turn
    if n[1] < -0.9999f32 {
        return n;
    }
    let (px, pz) = (-p[0], -p[2]);
    let up = n[1] + 1.0;
    let side = up * p[1];
    let t = ((px * n[0]) + side) + pz * n[2];
    let o = [
        (t * n[0]) - (px * up),
        (t * up) - side,
        (t * n[2]) - (up * pz),
    ];
    let inv = 1.0 / ((o[1] * o[1] + o[0] * o[0]) + o[2] * o[2]).sqrt();
    [inv * o[0], inv * o[1], inv * o[2]]
}

// CSP's static UCRT maths (+0x1dc7c90 / +0x1dc75f0 / +0x1db8350 / +0x1dc7810), ported
use rustyac_math::csp::{cosf as cos, expf as exp, log2f as log2, sinf as sin};

/// +0x69f060: the noise height at `point` (moved down by it), and in `normal` the noise's normal.
/// `width` is its xmm0 (the cast's Tyre+0xc), `noise_on` / `sine_normal` CSP's global bytes +0x2803216 /
/// +0x2803215. The height does not depend on `width`.
pub fn sine_noise(width: f32, noise_on: bool, sine_normal: bool, s: &Surface, point: [f32; 3], normal: &mut [f32; 3]) -> f32 {
    let mut out = 0.0f32;
    if s.sin_height.abs() > f32::from_bits(0x3400_0000)
        && (s.kind > 0 || (s.kind == -1 && noise_on && s.noise_ok))
    {
        // +0x69f440 (kind 1, Perlin) / +0x69f2f0 (simplex); kind -1 at 0.8 of the height
        let simplex = s.kind != 1;
        let amp = if s.kind == -1 {
            s.sin_height * f32::from_bits(0x3f4c_cccd)
        } else {
            s.sin_height
        };
        let (px, pz) = (point[0] * s.sin_length, point[2] * s.sin_length);
        let n = fractal(
            simplex,
            [px as f64 * 0.5, pz as f64 * 0.5],
            s.octaves as i32,
            s.persistence,
        );
        out -= (n as f32 + 1.0) * amp;
        let m = noise_normal(simplex, width, s, amp, px, pz);
        *normal = [-m[0], m[1], -m[2]];
    } else if s.sin_height.abs() > f32::from_bits(0x3400_0000) {
        let (h, l) = (s.sin_height, s.sin_length);
        let (a, b) = (l * point[0], l * point[2]);
        let (sa, cb) = (sin(a), cos(b));
        out -= (cb * sa + 1.0) * h;
        if sine_normal {
            let g = exp((l * l) * f32::from_bits(0xbe69_71a9) * (width * width));
            let lh = l * h;
            let nx = -((cos(a) * lh) * (g * cb));
            let nz = (sin(b) * lh) * (g * sa);
            let inv = 1.0 / ((nz * nz + nx * nx) + 1.0).sqrt();
            *normal = [-(nx * inv), inv, -(inv * nz)];
        }
    }
    if s.granularity != 0.0 {
        let [x, y, z] = point;
        let (k, k2) = (f32::from_bits(0x3b44_9ba6), f32::from_bits(0x3bc4_9ba6));
        let (f1, f2) = (f32::from_bits(0x40b9_999a), f32::from_bits(0x4136_6666));
        let mut t = y - (cos(z) * sin(x) * k + k);
        t -= cos(z * f1) * sin(x * f1) * k + k;
        t -= cos(z * f2) * sin(x * f2) * k2 + k2;
        out += t - y;
    }
    out
}

/// Ken Perlin's permutation, CSP's +0x2253ac0 (simplex) and doubled at +0x2298d30 (Perlin).
const PERM: [u8; 256] = [
    0x97, 0xa0, 0x89, 0x5b, 0x5a, 0x0f, 0x83, 0x0d, 0xc9, 0x5f, 0x60, 0x35, 0xc2, 0xe9, 0x07, 0xe1,
    0x8c, 0x24, 0x67, 0x1e, 0x45, 0x8e, 0x08, 0x63, 0x25, 0xf0, 0x15, 0x0a, 0x17, 0xbe, 0x06, 0x94,
    0xf7, 0x78, 0xea, 0x4b, 0x00, 0x1a, 0xc5, 0x3e, 0x5e, 0xfc, 0xdb, 0xcb, 0x75, 0x23, 0x0b, 0x20,
    0x39, 0xb1, 0x21, 0x58, 0xed, 0x95, 0x38, 0x57, 0xae, 0x14, 0x7d, 0x88, 0xab, 0xa8, 0x44, 0xaf,
    0x4a, 0xa5, 0x47, 0x86, 0x8b, 0x30, 0x1b, 0xa6, 0x4d, 0x92, 0x9e, 0xe7, 0x53, 0x6f, 0xe5, 0x7a,
    0x3c, 0xd3, 0x85, 0xe6, 0xdc, 0x69, 0x5c, 0x29, 0x37, 0x2e, 0xf5, 0x28, 0xf4, 0x66, 0x8f, 0x36,
    0x41, 0x19, 0x3f, 0xa1, 0x01, 0xd8, 0x50, 0x49, 0xd1, 0x4c, 0x84, 0xbb, 0xd0, 0x59, 0x12, 0xa9,
    0xc8, 0xc4, 0x87, 0x82, 0x74, 0xbc, 0x9f, 0x56, 0xa4, 0x64, 0x6d, 0xc6, 0xad, 0xba, 0x03, 0x40,
    0x34, 0xd9, 0xe2, 0xfa, 0x7c, 0x7b, 0x05, 0xca, 0x26, 0x93, 0x76, 0x7e, 0xff, 0x52, 0x55, 0xd4,
    0xcf, 0xce, 0x3b, 0xe3, 0x2f, 0x10, 0x3a, 0x11, 0xb6, 0xbd, 0x1c, 0x2a, 0xdf, 0xb7, 0xaa, 0xd5,
    0x77, 0xf8, 0x98, 0x02, 0x2c, 0x9a, 0xa3, 0x46, 0xdd, 0x99, 0x65, 0x9b, 0xa7, 0x2b, 0xac, 0x09,
    0x81, 0x16, 0x27, 0xfd, 0x13, 0x62, 0x6c, 0x6e, 0x4f, 0x71, 0xe0, 0xe8, 0xb2, 0xb9, 0x70, 0x68,
    0xda, 0xf6, 0x61, 0xe4, 0xfb, 0x22, 0xf2, 0xc1, 0xee, 0xd2, 0x90, 0x0c, 0xbf, 0xb3, 0xa2, 0xf1,
    0x51, 0x33, 0x91, 0xeb, 0xf9, 0x0e, 0xef, 0x6b, 0x31, 0xc0, 0xd6, 0x1f, 0xb5, 0xc7, 0x6a, 0x9d,
    0xb8, 0x54, 0xcc, 0xb0, 0x73, 0x79, 0x32, 0x2d, 0x7f, 0x04, 0x96, 0xfe, 0x8a, 0xec, 0xcd, 0x5d,
    0xde, 0x72, 0x43, 0x1d, 0x18, 0x48, 0xf3, 0x8d, 0x80, 0xc3, 0x4e, 0x42, 0xd7, 0x3d, 0x9c, 0xb4,
];

fn perm(i: usize) -> usize {
    PERM[i & 255] as usize
}

/// cvttsd2si/cvttss2si: out of range and NaN give the lowest value.
fn trunc32(x: f64) -> i32 {
    if !(-2147483648.0..2147483648.0).contains(&x) {
        i32::MIN
    } else {
        x as i32
    }
}
fn trunc64(x: f64) -> i64 {
    if !(-9.223372036854776e18..9.223372036854776e18).contains(&x) {
        i64::MIN
    } else {
        x as i64
    }
}

/// The octaves' turn between them (CSP's +0x238b210 / +0x238b130).
const R1: f64 = f64::from_bits(0x3ffb_3888_06ca_1e9d);
const R2: f64 = f64::from_bits(0x3ff0_d2ca_071f_aef2);

/// +0x6ac210 (Perlin, octave 1 at 1.0) / +0x6ac4b0 (simplex, octave 1 at 0.5).
fn fractal(simplex: bool, p: [f64; 2], octaves: i32, persistence: f32) -> f64 {
    let (mut x, mut y) = (p[0], p[1]);
    let (mut sum, mut a) = (0.0f64, if simplex { 0.5 } else { 1.0 });
    for _ in 0..octaves.max(0) {
        sum += (if simplex {
            simplex2(x, y) as f64
        } else {
            perlin(x, y)
        }) * a;
        a *= persistence as f64;
        (x, y) = (x * R1 - y * R2, x * R2 + y * R1);
    }
    sum
}

/// +0x1813d52d0
fn grad(h: usize, x: f64, y: f64) -> f64 {
    match h & 7 {
        0 => x + y,
        1 => x,
        2 => x - y,
        3 => -y,
        4 => -x - y,
        5 => -x,
        6 => y - x,
        _ => y,
    }
}

/// One octave of +0x6ac210.
fn perlin(x: f64, y: f64) -> f64 {
    let floor = |v: f64| {
        let t = trunc32(v);
        if t as f64 <= v || v.is_nan() {
            t
        } else {
            t.wrapping_sub(1)
        }
    };
    let (xi, yi) = (floor(x), floor(y));
    let (xf, yf) = (x - xi as f64, y - yi as f64);
    let fade = |t: f64| (((t * 6.0) - 15.0) * t + 10.0) * t * (t * t);
    let u = fade(xf);
    let (xb, yb) = (xi as u8 as usize, yi as u8 as usize);
    let (a, b) = (perm(xb) + yb, perm(xb + 1) + yb);
    let g00 = grad(perm(a), xf, yf);
    let g10 = grad(perm(b), xf - 1.0, yf);
    let l1 = (g10 - g00) * u + g00;
    let g01 = grad(perm(a + 1), xf, yf - 1.0);
    let g11 = grad(perm(b + 1), xf - 1.0, yf - 1.0);
    let l2 = (g11 - g01) * u + g01;
    ((l2 - l1) * (((yf * 6.0) - 15.0) * yf + 10.0)) * ((yf * yf) * yf) + l1
}

/// +0x1803e82a0: 2D simplex noise.
fn simplex2(x: f64, y: f64) -> f32 {
    let s = (x + y) * f64::from_bits(0x3fd7_6cf5_d0b0_9954);
    let floor = |v: f64| {
        let t = trunc64(v);
        if t as f64 <= v || v.is_nan() {
            t
        } else {
            t.wrapping_sub(1)
        }
    };
    let (i, j) = (floor(s + x), floor(s + y));
    let t = (i.wrapping_add(j) as f64) * f64::from_bits(0x3fcb_0cb1_74df_99c8);
    let x0 = (x - (i as f64 - t)) as f32;
    let y0 = (y - (j as f64 - t)) as f32;
    let i1 = (x0 > y0) as u8;
    let j1 = 1 - i1;
    let g = f32::from_bits(0x3e58_658c);
    let c = f32::from_bits(0x3f13_cd3a);
    let (x1, y1) = ((x0 - i1 as f32) + g, (y0 - j1 as f32) + g);
    let (x2, y2) = (x0 - c, y0 - c);
    let (ib, jb) = (i as u8, j as u8);
    let p = |v: u8| PERM[v as usize];
    let h0 = p(ib.wrapping_add(p(jb)));
    let h1 = p(i1.wrapping_add(p(jb.wrapping_add(j1))).wrapping_add(ib));
    let h2 = p(ib.wrapping_add(1).wrapping_add(p(jb.wrapping_add(1))));
    let corner = |x: f32, y: f32, h: u8| {
        let t = 0.5 - x * x - y * y;
        if !(t >= 0.0) {
            return 0.0;
        }
        let t = t * t;
        let h = h & 0x3f;
        let (mut a, mut b) = if h < 4 { (y, x) } else { (x, y) };
        if h & 1 != 0 {
            b = -b;
        }
        a = if h & 2 != 0 { a * -2.0 } else { a + a };
        (a + b) * (t * t)
    };
    let (n0, n1, n2) = (corner(x0, y0, h0), corner(x1, y1, h1), corner(x2, y2, h2));
    ((n1 + n0) + n2) * f32::from_bits(0x4234_ec30)
}

/// +0x6ab910 (Perlin) / +0x6abb80 (simplex): the noise's normal from four samples around the point,
/// the octaves capped by the tyre's width.
fn noise_normal(simplex: bool, w: f32, s: &Surface, amp: f32, px: f32, pz: f32) -> [f32; 3] {
    let l = s.sin_length;
    let two_l = 2.0 / l;
    let k = trunc32(log2(((1.0f32 / 3.0) / w) * two_l) as f64).wrapping_add(1);
    let octaves = if k < 1 { 1 } else { (s.octaves as i32).min(k) };
    let h = (l * 0.01) as f64 * 0.5;
    let p = [px as f64 * 0.5, pz as f64 * 0.5];
    let n = |q: [f64; 2]| fractal(simplex, q, octaves, s.persistence);
    let n1 = n([p[0] + -h, p[1] + 0.0]);
    let n2 = n([p[0] + h, p[1] + 0.0]);
    let n3 = n([p[0] + 0.0, p[1] + -h]);
    let q = 1.0 / two_l;
    let g = exp(((q * q) * -9.0) * (w * w));
    let n4 = n([p[0] + 0.0, p[1] + h]);
    let s = g * amp;
    let a = ((n1 - n2) as f32) * s;
    let b = ((n3 - n4) as f32) * s;
    let inv = 1.0 / ((b * b + a * a) + f32::from_bits(0x39d1_b717)).sqrt();
    [inv * a, inv * f32::from_bits(0x3ca3_d70a), inv * b]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_keeps_down_and_up_stays_on_flat() {
        assert_eq!(turn([0.0, -1.0, 0.0], [0.3, 0.9, 0.1]), [0.0, -1.0, 0.0]);
        let up = turn([0.0, 1.0, 0.0], [0.0, 1.0, 0.0]);
        assert_eq!(up, [0.0, 1.0, 0.0]);
    }

    #[test]
    fn hysteresis_lengthens_then_restores() {
        let mut held = [0u8; 1024];
        held[1] = 1;
        let (mut plane, mut first, mut noise) = ([0.0, 1.0, 0.0], [f32::MAX; 3], f32::MAX);
        let mut i = CastIn {
            hysteresis: 0.25,
            held: &mut held,
            depth: 0.0,
            height: 0.0,
            plane: &mut plane,
            origin: [0.0; 2],
            mode: 0,
            width: 0.0,
            reach: 0.0,
            first_point: &mut first,
            first_noise: &mut noise,
            sine_normal: false,
            noise_on: false,
        };
        let mut rays = [[0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 1.0]; 3];
        let mut seen = Vec::new();
        let (hits, ran) = cast(
            &mut rays,
            &mut i,
            &mut |r| {
                seen = r.iter().map(|r| r[6]).collect();
                r.iter()
                    .map(|r| Hit {
                        mesh: Some(0),
                        normal: [0.0, 1.0, 0.0],
                        distance: r[6],
                    })
                    .collect()
            },
            &|_| None,
        );
        assert!(ran && hits.len() == 3);
        assert_eq!(seen, vec![1.0, 1.25, 1.0]);
        assert_eq!(rays.map(|r| r[6]), [1.0; 3]);
        assert_eq!((held[1], held[2], held[513], held[514]), (1, 1, 1, 0));
    }
}
