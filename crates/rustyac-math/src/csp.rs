// SPDX-License-Identifier: MIT OR Apache-2.0
// Ported from Custom Shaders Patch's dwrite.dll 4305 (its statically linked UCRT maths).

//! CSP's own `sinf` / `cosf` / `expf` / `log2f` (dwrite.dll +0x1dc7c90 / +0x1dc75f0 / +0x1db8350 /
//! +0x1dc7810), in plain Rust, so CSP's tyre code gets the same bits on every system (Rust std's
//! are the UCRT's on Windows only; Linux's libm differs in the last bit).
//!
//! Each of the four checks the runtime's FMA3 flag (+0x27f8710) and takes its FMA3 body on any CPU
//! made since 2013; that body is what is here. `sinf` / `cosf` are the same as MSVCR120's FMA3 ones
//! (Task NH-5: all 2^32 inputs), `expf` too except at `-inf` and the NaNs. Proof: `csp_oracle`
//! `CSP_ORACLE_MATHS=csp` (CSP's own functions, all 2^32 inputs), `math_proof digest` (Linux).

use crate::pure;

/// CSP's `sinf`: MSVCR120's FMA3 body.
pub fn sinf(x: f32) -> f32 {
    pure::sinf(x)
}

/// CSP's `cosf`: MSVCR120's FMA3 body.
pub fn cosf(x: f32) -> f32 {
    pure::cosf(x)
}

/// CSP's `atanf` (+0x1dc7150): MSVCR120's FMA3 body (Task C4a, all 2^32 inputs).
pub use pure::atanf;

/// CSP's `acosf` (+0x1e2ef70, its FMA3 body +0x1e2fa60): MSVCR120's constants and steps, but the
/// rational part and the positive end's sum are fused (`vfnmadd` / `vfmsub` / `vfmadd`), so 85182
/// inputs differ from `pure::acosf` by one bit (Task C5l Resume 22; all 2^32 by `CSP_ORACLE_MATHS=csp`).
pub fn acosf(x: f32) -> f32 {
    use pure::fma32;
    let f = f32::from_bits;
    let (ux, xexp) = (x.to_bits(), ((x.to_bits() >> 23) & 0xff) as i32 - 0x7f);
    if ux & 0x7fff_ffff > 0x7f80_0000 || !(-26..0).contains(&xexp) {
        // NaN, |x| < 2^-26, |x| >= 1: as MSVCR120
        return pure::acosf(x);
    }
    let transform = xexp >= -1;
    let y = x.abs();
    let (r, s) = if transform {
        let r = (1.0 - y) * 0.5;
        (r, r.sqrt())
    } else {
        (y * y, 0.0)
    };
    let n = fma32(fma32(fma32(-r, f(0x3b81_ce6b), f(0xbc5b_3fe1)), r, -f(0x3d67_8bdd)), r, f(0x3e3c_94dc));
    let u = n * r / fma32(-r, f(0x3f56_1f0d), f(0x3f8d_6fa5));
    let tail = f64::from_bits(0x3c91_a626_3314_5c07);
    if !transform {
        (f64::from_bits(0x3ff9_21fb_5444_2d18) - (x as f64 - (tail - (u * x) as f64))) as f32
    } else if x < 0.0 {
        let t = ((u * s) as f64 - tail) + s as f64;
        (f64::from_bits(0x4009_21fb_5444_2d18) - (t + t)) as f32
    } else {
        let s1 = f(s.to_bits() & 0xffff_0000);
        let c = fma32(-s1, s1, r) / (s1 + s);
        fma32(u, s + s, c + c) + (s1 + s1)
    }
}

/// CSP's `asinf` (+0x1e2f1b0, its FMA3 body +0x1e2fc60; row 8's camber): MSVCR120's steps with `acosf`'s fused
/// rational, the transform's `c` and `p − q` fused and the small path `u·y + y` fused, so it matches the UCRT, not
/// `pure::asinf` (Task C5l Resume 26; all 2^32 by `CSP_ORACLE_MATHS=csp`).
pub fn asinf(x: f32) -> f32 {
    use pure::fma32;
    let f = f32::from_bits;
    let (ux, xexp) = (x.to_bits(), ((x.to_bits() >> 23) & 0xff) as i32 - 0x7f);
    if ux & 0x7fff_ffff > 0x7f80_0000 || !(-14..0).contains(&xexp) {
        // NaN, |x| < 2^-14, |x| >= 1: as MSVCR120
        return pure::asinf(x);
    }
    let y = x.abs();
    let transform = xexp >= -1;
    let (r, s) = if transform {
        let r = (1.0 - y) * 0.5;
        (r, r.sqrt())
    } else {
        (y * y, 0.0)
    };
    let n = fma32(fma32(fma32(-r, f(0x3b81_ce6b), f(0xbc5b_3fe1)), r, -f(0x3d67_8bdd)), r, f(0x3e3c_94dc));
    let u = n * r / fma32(-r, f(0x3f56_1f0d), f(0x3f8d_6fa5));
    let v = if transform {
        let s1 = f(s.to_bits() & 0xffff_0000);
        let c = fma32(-s1, s1, r) / (s1 + s);
        let q = f(0x33a2_2168) - (c + c);
        let piby4 = f(0x3f49_0fda);
        piby4 - (fma32(u, s + s, -q) - (piby4 - (s1 + s1)))
    } else {
        fma32(u, y, y)
    };
    if x.is_sign_negative() {
        -v
    } else {
        v
    }
}

/// CSP's `powf` (+0x1db47a0): MSVCR120's FMA3 body, but an invalid power (negative `x`, non-integer
/// `y`) is x86's default NaN, sign set, and of two NaNs `x`'s is kept, quieted (held on 2^32 random
/// pairs by `CSP_ORACLE_MATHS=pow`). A quiet NaN to the power 0 is 1 (Task Q3).
pub fn powf(x: f32, y: f32) -> f32 {
    if x.is_nan() && x.to_bits() & 0x40_0000 != 0 && y.to_bits() << 1 == 0 {
        return 1.0;
    }
    if x.is_nan() && y.is_nan() {
        return f32::from_bits(x.to_bits() | 0x40_0000);
    }
    let r = pure::powf(x, y);
    if r.is_nan() && !x.is_nan() && !y.is_nan() { f32::from_bits(0xffc0_0000) } else { r }
}

/// CSP's `expf`: MSVCR120's but for `-inf` (0) and a NaN (quietened, sign kept).
pub fn expf(x: f32) -> f32 {
    let b = x.to_bits();
    if b == 0xff80_0000 {
        0.0
    } else if b & 0x7fff_ffff > 0x7f80_0000 {
        f32::from_bits(b | 0x40_0000)
    } else {
        pure::expf(x)
    }
}

/// (1/c, log2 c) per sub-interval, then the polynomial (+0x21d4e80..+0x21d4fa0).
const T: [(u64, u64); 16] = [
    (0x3ff6_61ec_79f8_f3be, 0xbfde_fec6_5b96_3019),
    (0x3ff5_71ed_4aaf_883d, 0xbfdb_0b68_32d4_fca4),
    (0x3ff4_9539_f0f0_10b0, 0xbfd7_418b_0a1f_b77b),
    (0x3ff3_c995_b0b8_0385, 0xbfd3_9de9_1a6d_cf7b),
    (0x3ff3_0d19_0c88_64a5, 0xbfd0_1d9b_f3f2_b631),
    (0x3ff2_5e22_7b0b_8ea0, 0xbfc9_7c1d_1b3b_7af0),
    (0x3ff1_bb4a_4a1a_343f, 0xbfc2_f9e3_93af_3c9f),
    (0x3ff1_2358_f08a_e5ba, 0xbfb9_60cb_bf78_8d5c),
    (0x3ff0_953f_4199_00a7, 0xbfaa_6f9d_b647_5fce),
    (0x3ff0_0000_0000_0000, 0x0000_0000_0000_0000),
    (0x3fee_608c_fd9a_47ac, 0x3fb3_38ca_9f24_f53d),
    (0x3fec_a4b3_1f02_6aa0, 0x3fc4_76a9_5438_91ba),
    (0x3feb_2036_576a_fce6, 0x3fce_840b_4ac4_e4d2),
    (0x3fe9_c2d1_63a1_aa2d, 0x3fd4_0645_f0c6_651c),
    (0x3fe8_86e6_0378_41ed, 0x3fd8_8e9c_2c1b_9ff8),
    (0x3fe7_67dc_f553_4862, 0x3fdc_e0a4_4eb1_7bcc),
];
const A: [u64; 4] = [0xbfd7_12b6_f70a_7e4d, 0x3fde_cabf_4968_32e0, 0xbfe7_1547_9ffa_e3de, 0x3ff7_1547_5f35_c8b8];

/// CSP's `log2f`, its FMA3 body (+0x1ddbce0): 16 sub-intervals and a degree-4 polynomial in f64.
pub fn log2f(x: f32) -> f32 {
    let d = f64::from_bits;
    let mut ix = x.to_bits();
    if ix == 0x3f80_0000 {
        return 0.0;
    }
    if ix.wrapping_sub(0x80_0000) >= 0x7f00_0000 {
        if ix << 1 == 0 {
            return f32::NEG_INFINITY; // +0x1dd5a90: -1 / 0
        }
        if ix == 0x7f80_0000 {
            return x;
        }
        if ix >> 31 != 0 || ix << 1 >= 0xff00_0000 {
            // +0x1dd5af0: (x - x) / (x - x), x86's default NaN or x quietened (spelled out: ARM's differ)
            return f32::from_bits(if ix << 1 > 0xff00_0000 { ix | 0x40_0000 } else { 0xffc0_0000 });
        }
        ix = (x * f32::from_bits(0x4b00_0000)).to_bits().wrapping_sub(23 << 23);
    }
    let tmp = ix.wrapping_sub(0x3f33_0000);
    let i = ((tmp >> 19) & 15) as usize;
    let iz = ix.wrapping_sub(tmp & 0xff80_0000);
    let k = (tmp as i32 >> 23) as f64;
    let r = pure::fma(f32::from_bits(iz) as f64, d(T[i].0), -1.0);
    let y0 = pure::fma(r, d(A[3]), k + d(T[i].1));
    let r2 = r * r;
    let p = pure::fma(r2, d(A[0]), pure::fma(d(A[1]), r, d(A[2])));
    pure::fma(r2, p, y0) as f32
}

/// x + y where one is a NaN, as x86's addsd answers on every system: the first NaN, quietened.
fn nan_sum(x: f64, y: f64) -> f64 {
    f64::from_bits(if x.is_nan() { x.to_bits() } else { y.to_bits() } | 0x8_0000_0000_0000)
}

/// pow's __math_oflow / __math_uflow / __math_divzero (+0x1dd8e90 / +0x1dd8ee0 / +0x1dd8df0).
fn signed(sign: u64, v: f64) -> f64 {
    if sign != 0 {
        -v
    } else {
        v
    }
}

/// 0 when `iy` is not an integer, 1 odd, 2 even (pow's checkint).
fn checkint(iy: u64) -> u32 {
    let e = (iy >> 52 & 0x7ff) as i32;
    if e < 0x3ff {
        return 0;
    }
    if e > 0x3ff + 52 {
        return 2;
    }
    let bit = 1u64 << (0x3ff + 52 - e);
    if iy & (bit - 1) != 0 {
        0
    } else if iy & bit != 0 {
        1
    } else {
        2
    }
}

/// CSP's double `pow`, its FMA3 body (+0x1dd8630, through +0x1dc3b70): ARM optimized-routines'
/// pow, a 128-entry log in double-double then a 256-entry exp (tables in `csp_pow_table`).
pub fn pow(x: f64, y: f64) -> f64 {
    use crate::csp_pow_table::{EXP, LOG};
    let (d, fma) = (f64::from_bits, pure::fma);
    let (mut ix, iy) = (x.to_bits(), y.to_bits());
    let (mut topx, topy) = (ix >> 52, iy >> 52);
    let mut sign = 0u64; // 0x80000: the result is negative (x < 0, y odd)
    let zeroinfnan = |i: u64| (i << 1).wrapping_sub(1) >= 0xffdf_ffff_ffff_ffff;
    if topx.wrapping_sub(1) >= 0x7fe || (topy & 0x7ff).wrapping_sub(0x3be) >= 0x80 {
        if zeroinfnan(iy) {
            if iy << 1 == 0 {
                return if (ix ^ 0x8_0000_0000_0000) << 1 > 0xfff0_0000_0000_0000 { nan_sum(x, y) } else { 1.0 };
            }
            if ix == 0x3ff0_0000_0000_0000 {
                return if (iy ^ 0x8_0000_0000_0000) << 1 > 0xfff0_0000_0000_0000 { nan_sum(x, y) } else { 1.0 };
            }
            if ix << 1 > 0xffe0_0000_0000_0000 || iy << 1 > 0xffe0_0000_0000_0000 {
                return nan_sum(x, y);
            }
            if ix << 1 == 0x7fe0_0000_0000_0000 {
                return 1.0;
            }
            return if (ix << 1 < 0x7fe0_0000_0000_0000) == (iy >> 63 == 0) { 0.0 } else { y * y };
        }
        if zeroinfnan(ix) {
            let mut x2 = if x.is_nan() { nan_sum(x, x) } else { x * x };
            if ix >> 63 != 0 && checkint(iy) == 1 {
                x2 = -x2;
                sign = 1;
            }
            if iy >> 63 == 0 {
                return x2;
            }
            return if ix << 1 == 0 { signed(sign, f64::INFINITY) } else { 1.0 / x2 };
        }
        if ix >> 63 != 0 {
            match checkint(iy) {
                // +0x1dd8e50: (x - x) / (x - x), x86's default NaN (spelled out: ARM's differs)
                0 => return f64::from_bits(0xfff8_0000_0000_0000),
                1 => sign = 0x80000,
                _ => {}
            }
            ix &= 0x7fff_ffff_ffff_ffff;
            topx &= 0x7ff;
        }
        if (topy & 0x7ff).wrapping_sub(0x3be) >= 0x80 {
            if ix == 0x3ff0_0000_0000_0000 {
                return 1.0;
            }
            if topy & 0x7ff < 0x3be {
                return if ix > 0x3ff0_0000_0000_0000 { y + 1.0 } else { 1.0 - y };
            }
            return if (ix > 0x3ff0_0000_0000_0000) == (topy < 0x800) { f64::INFINITY } else { 0.0 };
        }
        if topx == 0 {
            ix = ((x * d(0x4330_0000_0000_0000)).to_bits() & 0x7fff_ffff_ffff_ffff).wrapping_sub(52 << 52);
        }
    }
    // log(x) as hi + lo
    let tmp = ix.wrapping_sub(0x3fe6_9555_0000_0000);
    let i = (tmp >> 45 & 0x7f) as usize * 4;
    let kd = ((tmp as i64) >> 52) as i32 as f64;
    let z = d(ix.wrapping_sub(tmp & 0xfff0_0000_0000_0000));
    let r = fma(d(LOG[i]), z, -1.0);
    let t1 = fma(kd, d(0x3fe6_2e42_fefa_3800), d(LOG[i + 2]));
    let ar = r * d(0xbfe0_0000_0000_0000);
    let ar2 = ar * r;
    let t2 = t1 + r;
    let hi = ar2 + t2;
    let ar3 = ar2 * r;
    let p1 = fma(r, d(0x3fe0_0000_0000_0006), d(0xbfe5_5555_5555_5560));
    let p3 = fma(r, d(0xbfe5_5555_5529_a47a), d(0x3fe9_9999_9959_554e));
    let p5 = fma(r, d(0x3ff0_002b_8b26_3fc3), d(0xbff2_495b_9b48_45e9));
    let p = fma(ar2, fma(ar2, p5, p3), p1);
    let lo3 = fma(ar, r, -ar2);
    let lo1 = fma(kd, d(0x3d2e_f357_93c7_6730), d(LOG[i + 3]));
    let lo2 = (t1 - t2) + r;
    let lo4 = (t2 - hi) + ar2;
    let lo = fma(ar3, p, (lo3 + (lo1 + lo2)) + lo4);
    let lhi = lo + hi;
    let ltail = (hi - lhi) + lo;
    // exp(y * log(x))
    let ehi = lhi * y;
    let elo = fma(y, ltail, fma(y, lhi, -ehi));
    let mut abstop = (ehi.to_bits() >> 52 & 0x7ff) as u32;
    if abstop.wrapping_sub(0x3c9) >= 0x3f {
        if abstop.wrapping_sub(0x3c9) >= 0x8000_0000 {
            let one = ehi + 1.0;
            return if sign != 0 { -one } else { one };
        }
        if abstop >= 0x409 {
            return signed(sign, if ehi.to_bits() >> 63 != 0 { 0.0 } else { f64::INFINITY });
        }
        abstop = 0;
    }
    let ki = fma(ehi, d(0x4077_1547_652b_82fe), d(0x4238_0000_0000_8000)).to_bits() >> 16;
    let kd = ki as i32 as f64;
    let r = fma(kd, d(0x3d2c_610c_a86c_3899), fma(kd, d(0xbf66_2e42_fefc_0000), ehi)) + elo;
    let r2 = r * r;
    let idx = (ki & 0xff) as usize * 2;
    let sbits = (sign + ki).wrapping_shl(44).wrapping_add(EXP[idx + 1]);
    let c2 = fma(r, d(0x3fc5_5555_5555_543c), d(0x3fdf_ffff_ffff_fdbd));
    let c4 = fma(r, d(0x3f81_1111_67a4_b553), d(0x3fa5_5555_cf16_e1ed));
    let tmp = fma(r2 * r2, c4, fma(r2, c2, r + d(EXP[idx])));
    if abstop != 0 {
        let scale = d(sbits);
        return fma(scale, tmp, scale);
    }
    if ki & 0x8000_0000 == 0 {
        // k > 0: the scale's exponent may have overflowed
        let scale = d(sbits.wrapping_add(0xc0f0_0000_0000_0000));
        return fma(scale, tmp, scale) * d(0x7f00_0000_0000_0000);
    }
    // k < 0: the subnormal range
    let sb = sbits.wrapping_add(0x3fe0_0000_0000_0000);
    let scale = d(sb);
    let st = scale * tmp;
    let mut y = scale + st;
    if 1.0 > y.abs() {
        let one = if y < 0.0 { -1.0 } else { 1.0 };
        let h = one + y;
        let l = (scale - y) + st;
        let y2 = (l + ((one - h) + y)) + h;
        y = y2 - one;
        if y == 0.0 {
            y = d(sb & 0x8000_0000_0000_0000);
        }
    }
    y * d(0x0010_0000_0000_0000)
}

/// CSP's double `exp`, its FMA3 body (+0x1dc3410): 64 steps of 2^(j/64) (T1, its high part T1 with
/// the low 28 bits cleared, and the rest T2) and a degree-6 polynomial (constants +0x21ca510..+0x21ca5e8).
pub fn exp(x: f64) -> f64 {
    let (d, fma) = (f64::from_bits, pure::fma);
    let b = x.to_bits();
    if b & 0x7fff_ffff_ffff_ffff >= 0x7ff0_0000_0000_0000 {
        return if b == 0xfff0_0000_0000_0000 { 0.0 } else if x.is_nan() { d(b | 0x8_0000_0000_0000) } else { x };
    }
    if !(x <= d(0x4086_2e42_fefa_39ef) && x >= d(0xc087_4046_dfef_d9d0)) {
        // the overflow / underflow handler (+0x1dd5ba0) returns the value it is given
        return if x > d(0x4086_2e42_fefa_39ef) { f64::INFINITY } else if x >= d(0xc087_4910_d52d_3051) { d(1) } else { 0.0 };
    }
    if b & 0x7fff_ffff_ffff_ffff <= 0x3e50_0000_0000_0000 {
        return x + 1.0;
    }
    let t = x * d(0x4057_1547_652b_82fe);
    let i = t as i32;
    let r = t.trunc();
    let y = r * d(0xbd1c_f79a_bc9e_3b39) + fma(r, d(0xbf86_2e42_fefa_0000), x);
    let (j, e) = ((i & 63) as usize, i >> 6);
    let mut p = d(0x3f56_c16c_16c1_6c17);
    for c in [0x3f81_1111_1111_1111, 0x3fa5_5555_5555_5555, 0x3fc5_5555_5555_5555, 0x3fe0_0000_0000_0000] {
        p = fma(y, p, d(c));
    }
    let z = fma(y * y, p, y);
    let res = (z * d(EXP_T1[j]) + d(EXP_T2[j])) + d(EXP_T1[j] & 0xffff_ffff_f000_0000);
    if e > -1022 || (e == -1022 && res >= 1.0) {
        d(res.to_bits().wrapping_add((e as u32 as u64) << 52))
    } else {
        res * d(1 << (e + 1074))
    }
}

const EXP_T1: [u64; 64] = [
    0x3ff0_0000_0000_0000, 0x3ff0_2c9a_3e77_8061, 0x3ff0_59b0_d315_8574, 0x3ff0_8745_1875_9bc8,
    0x3ff0_b558_6cf9_890f, 0x3ff0_e3ec_32d3_d1a2, 0x3ff1_1301_d012_5b51, 0x3ff1_429a_aea9_2de0,
    0x3ff1_72b8_3c7d_517b, 0x3ff1_a35b_eb6f_cb75, 0x3ff1_d487_3168_b9aa, 0x3ff2_063b_8862_8cd6,
    0x3ff2_387a_6e75_6238, 0x3ff2_6b45_65e2_7cdd, 0x3ff2_9e9d_f51f_dee1, 0x3ff2_d285_a6e4_030b,
    0x3ff3_06fe_0a31_b715, 0x3ff3_3c08_b264_16ff, 0x3ff3_71a7_373a_a9cb, 0x3ff3_a7db_34e5_9ff7,
    0x3ff3_dea6_4c12_3422, 0x3ff4_160a_21f7_2e2a, 0x3ff4_4e08_6061_892d, 0x3ff4_86a2_b5c1_3cd0,
    0x3ff4_bfda_d536_2a27, 0x3ff4_f9b2_769d_2ca7, 0x3ff5_342b_569d_4f82, 0x3ff5_6f47_36b5_27da,
    0x3ff5_ab07_dd48_5429, 0x3ff5_e76f_15ad_2148, 0x3ff6_247e_b03a_5585, 0x3ff6_6238_8255_2225,
    0x3ff6_a09e_667f_3bcd, 0x3ff6_dfb2_3c65_1a2f, 0x3ff7_1f75_e8ec_5f74, 0x3ff7_5feb_5642_67c9,
    0x3ff7_a114_73eb_0187, 0x3ff7_e2f3_36cf_4e62, 0x3ff8_2589_994c_ce13, 0x3ff8_68d9_9b44_92ed,
    0x3ff8_ace5_422a_a0db, 0x3ff8_f1ae_9915_7736, 0x3ff9_3737_b0cd_c5e5, 0x3ff9_7d82_9fde_4e50,
    0x3ff9_c491_82a3_f090, 0x3ffa_0c66_7b5d_e565, 0x3ffa_5503_b23e_255d, 0x3ffa_9e6b_5579_fdbf,
    0x3ffa_e89f_995a_d3ad, 0x3ffb_33a2_b84f_15fb, 0x3ffb_7f76_f2fb_5e47, 0x3ffb_cc1e_904b_c1d2,
    0x3ffc_199b_dd85_529c, 0x3ffc_67f1_2e57_d14b, 0x3ffc_b720_dcef_9069, 0x3ffd_072d_4a07_897c,
    0x3ffd_5818_dcfb_a487, 0x3ffd_a9e6_03db_3285, 0x3ffd_fc97_337b_9b5f, 0x3ffe_502e_e78b_3ff6,
    0x3ffe_a4af_a2a4_90da, 0x3ffe_fa1b_ee61_5a27, 0x3fff_5076_5b6e_4540, 0x3fff_a7c1_819e_90d8,
];
const EXP_T2: [u64; 64] = [
    0x0000_0000_0000_0000, 0x3e6c_ef00_c1dc_def9, 0x3e48_ac2b_a1d7_3e2a, 0x3e60_eb37_9011_86be,
    0x3e69_f312_1ec5_3172, 0x3e46_9e8d_1010_3a17, 0x3df2_5b50_a4eb_bf1a, 0x3e6d_525b_bf66_8203,
    0x3e68_faa2_f5b9_bef9, 0x3e66_df96_ea79_6d31, 0x3e36_8b9a_a780_5b80, 0x3e60_c519_ac77_1dd6,
    0x3e6c_eac4_70cd_83f5, 0x3e57_89f3_7495_e99c, 0x3e54_7f7b_84b0_9745, 0x3e5b_900c_2d00_2475,
    0x3e64_636e_2a5b_d1ab, 0x3e43_20b7_fa64_e430, 0x3e5c_eaa7_2a9c_5154, 0x3e53_967f_dba8_6f24,
    0x3e68_2468_446b_6824, 0x3e3f_72e2_9f84_325b, 0x3e18_624b_40c4_dbd0, 0x3e57_04f3_404f_068e,
    0x3e54_d8a8_9c75_0e5e, 0x3e5a_74b2_9ab4_cf62, 0x3e5a_753e_077c_2a0f, 0x3e5a_d49f_699b_b2c0,
    0x3e6a_90a8_52b1_9260, 0x3e56_b485_21ba_6f93, 0x3e0d_2ac2_58f8_7d03, 0x3e42_a911_2489_3ecf,
    0x3e59_fcef_3242_2cbe, 0x3e68_ca34_5de4_41c5, 0x3e61_d8be_e7ba_46e1, 0x3e59_099f_22fd_ba6a,
    0x3e4f_580c_36be_a881, 0x3e5b_3d39_8841_740a, 0x3e62_999c_2515_9f11, 0x3e66_8925_d901_c83b,
    0x3e41_5506_dadd_3e2a, 0x3e62_2aee_6c57_304e, 0x3e29_b8bc_9e8a_0387, 0x3e6f_bc9c_9f17_3d24,
    0x3e45_1f84_80e3_e235, 0x3e66_bbca_c965_35b5, 0x3e41_f12a_e45a_1224, 0x3e55_e7f6_fd0f_ac90,
    0x3e62_b5a7_5abd_0e69, 0x3e60_9e2b_f5ed_7fa1, 0x3e47_daf2_3755_3d84, 0x3e12_f074_891e_e83d,
    0x3e6b_0aa5_3844_4196, 0x3e6c_afa2_9694_426f, 0x3e69_df20_d22a_0797, 0x3e64_0f12_f71a_1e45,
    0x3e69_f749_0e4b_b40b, 0x3e4e_d994_2b84_600d, 0x3e4b_dcda_f5cb_4656, 0x3e5e_2cff_d89c_f44c,
    0x3e45_2486_cc2c_7b9d, 0x3e6c_c2b4_4eee_3fa4, 0x3e66_dc8a_80ce_9f09, 0x3e39_e90d_82e9_0a7e,
];

#[cfg(test)]
mod tests {
    #[test]
    fn pow_exact() {
        use super::pow;
        assert_eq!((pow(2.0, 10.0), pow(9.0, 0.5), pow(-2.0, 3.0), pow(0.0, -1.0), pow(1.5, 0.0)), (1024.0, 3.0, -8.0, f64::INFINITY, 1.0));
        assert_eq!((pow(10.0, -400.0), pow(10.0, 400.0), pow(2.0, -1074.0)), (0.0, f64::INFINITY, f64::from_bits(1)));
        assert!(pow(-2.0, 0.5).is_nan());
    }

    #[test]
    fn exp_exact() {
        use super::exp;
        assert_eq!((exp(0.0), exp(f64::NEG_INFINITY), exp(710.0), exp(-744.5), exp(-746.0)), (1.0, 0.0, f64::INFINITY, f64::from_bits(1), 0.0));
        assert_eq!((exp(1.0), exp(-740.0) < 1e-320), (std::f64::consts::E, true));
    }

    #[test]
    fn powf_zero_power_of_nan() {
        use super::powf;
        assert_eq!((powf(f32::NAN, 0.0), powf(-f32::NAN, -0.0)), (1.0, 1.0));
        assert!(powf(f32::NAN, 0.5).is_nan() && powf(f32::from_bits(0x7f80_0001), 0.0).is_nan());
    }

    #[test]
    fn log2f_exact_powers() {
        // 2^e from its bits: powi is not exact (on Linux 2f32.powi(-149) is 1 / inf = 0)
        for e in -149i32..128 {
            let x = f32::from_bits(if e >= -126 { ((e + 127) as u32) << 23 } else { 1 << (e + 149) });
            assert_eq!(super::log2f(x), e as f32);
        }
        assert_eq!(super::log2f(0.0), f32::NEG_INFINITY);
        assert!(super::log2f(-1.0).is_nan());
        assert_eq!(super::expf(f32::NEG_INFINITY), 0.0);
    }
}
