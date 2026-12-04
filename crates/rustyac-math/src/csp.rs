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

#[cfg(test)]
mod tests {
    #[test]
    fn log2f_exact_powers() {
        for e in -149..128 {
            assert_eq!(super::log2f(2f32.powi(e)), e as f32);
        }
        assert_eq!(super::log2f(0.0), f32::NEG_INFINITY);
        assert!(super::log2f(-1.0).is_nan());
        assert_eq!(super::expf(f32::NEG_INFINITY), 0.0);
    }
}
