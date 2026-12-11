// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 30: row 10's tail, dwrite.dll 4305's +0x8c97a0 (from +0x8c9760, the tyre step's
//! G7 `tail`): which of the tyre's n sectors (t+0x420) lie in the contact patch, each weighted by
//! its share of the contact length, and the (row, sector, row·n + sector) triples for the m rows
//! (t+0x424) of every sector in contact. The sector vector is resized to n zeros first (+0x83f5a0
//! is its std fill); the triple vector is cleared.

#![allow(clippy::neg_cmp_op_on_partial_ord)]

use super::lut::{maxss, minss};
use crate::car::drivetrain::cvttss2si;
use rustyac_math::csp::{asinf, sinf};

/// The inputs: o+0x270 + 4·wheel (the contact length), t+0x10 (radius), t+0x440 (the wheel's angle,
/// a double), t+0x420 / t+0x424.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectorsIn {
    pub length: f32,
    pub radius: f32,
    pub angle: f64,
    pub n: i32,
    pub m: i32,
}

/// The UCRT's `remainderf` (+0x1db4310): IEEE's remainder, exact, so fdlibm's steps give its bits.
fn remainderf(x: f32, p: f32) -> f32 {
    let (hx, hp) = (x.to_bits() & 0x7fff_ffff, p.to_bits() & 0x7fff_ffff);
    if hp == 0 || hx >= 0x7f80_0000 || hp > 0x7f80_0000 {
        return f32::NAN;
    }
    let sx = x.to_bits() & 0x8000_0000;
    let mut x = if hp <= 0x7eff_ffff { x % (p + p) } else { x };
    if hx == hp {
        return f32::from_bits(sx);
    }
    let p = p.abs();
    x = x.abs();
    if hp < 0x0100_0000 {
        if x + x > p {
            x -= p;
            if x + x >= p {
                x -= p;
            }
        }
    } else {
        let half = 0.5 * p;
        if x > half {
            x -= p;
            if x >= half {
                x -= p;
            }
        }
    }
    f32::from_bits(x.to_bits() ^ sx)
}

/// The cvttss2si floor CSP inlines: x itself when out of range (NaN too).
fn floor(x: f32) -> f32 {
    let i = cvttss2si(x);
    if i == i32::MIN || i as f32 == x {
        return x;
    }
    (i - x.is_sign_negative() as i32) as f32
}

/// +0x8c97a0: the sectors in contact (its return), the weights (n of them) and the triples.
pub fn sectors(i: &SectorsIn) -> (u32, Vec<f32>, Vec<[i32; 3]>) {
    let n = i.n.max(0);
    let mut w = vec![0.0f32; n as usize];
    let mut triples = Vec::new();
    if n <= 0 || i.m <= 0 {
        return (0, w, triples);
    }
    let tau = f32::from_bits(0x40c9_0fdb);
    let step = tau / n as f32;
    let length = if i.length >= 0.0 { minss(i.radius + i.radius, i.length) } else { 0.0 };
    let half = length * 0.5;
    let a = (i.angle as f32) * f32::from_bits(0x3e22_f983);
    let a = (a - floor(a)) * n as f32;
    let mut at = cvttss2si(floor(a)).wrapping_rem(n);
    if at < 0 {
        at += n;
    }
    let phi = if half > 0.0 { asinf(minss(half / i.radius, 1.0)) } else { 0.0 };
    let (mut count, mut sum) = (0u32, 0.0f32);
    if length > f32::from_bits(0x3480_0000) {
        let hs = step * 0.5;
        let limit = hs + phi;
        for (k, wk) in w.iter_mut().enumerate() {
            let d = remainderf(((k as i32) as f32 + 0.5 - a) * step, tau);
            if !(d.abs() > limit) {
                let s1 = sinf(d - hs) * i.radius;
                let s2 = sinf(hs + d) * i.radius;
                let lo = maxss(minss(s2, s1), -half);
                let hi = minss(maxss(s2, s1), half);
                let share = maxss(hi - lo, 0.0);
                if share > 0.0 {
                    sum += share;
                    count += 1;
                    *wk = share;
                }
            }
        }
    }
    if !(length > f32::from_bits(0x3480_0000)) || !(sum > f32::EPSILON) {
        w[at as usize] = 1.0;
        count = 1;
        sum = 1.0;
    }
    let r = 1.0 / sum;
    w.iter_mut().for_each(|x| *x *= r);
    triples.reserve(count as usize * i.m as usize);
    for (k, &x) in w.iter().enumerate() {
        // comiss/jnb: a NaN weight gets its triples too
        if !(f32::EPSILON >= x) {
            triples.extend((0..i.m).map(|j| [j, k as i32, j * n + k as i32]));
        }
    }
    (count, w, triples)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remainder_is_ieee() {
        let tau = f32::from_bits(0x40c9_0fdb);
        assert_eq!(remainderf(7.0, tau), 7.0 - tau);
        assert_eq!(remainderf(-7.0, tau), tau - 7.0);
        assert_eq!(remainderf(1.0, 2.0), 1.0); // the even quotient: 0
        assert_eq!(remainderf(3.0, 2.0), -1.0); // 2, not 1
        assert!(remainderf(f32::NAN, tau).is_nan());
    }

    #[test]
    fn weights_sum_to_one() {
        let (c, w, t) = sectors(&SectorsIn { length: 0.2, radius: 0.33, angle: 1.0, n: 24, m: 3 });
        assert!(c >= 1 && (w.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        assert_eq!(t.len(), c as usize * 3);
        let (c, w, _) = sectors(&SectorsIn { length: 0.0, radius: 0.33, angle: -1.0, n: 24, m: 3 });
        assert_eq!((c, w.iter().filter(|&&x| x == 1.0).count()), (1, 1));
    }
}
