// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 8: dwrite.dll 4305's +0x6a84a0, CSP's version of acs `Tyre::addTyreForcesV10` for the record's
//! tyres (survey in docs/csp/core.md "C5l Resume 25"). Resume 26 ports its small callees first: the camber
//! (+0x6a8380), the force's finite test (+0x1da9df0) and the static DX/DY (`tyre_d::static_d`).
//! unproven: row 8 runs only for a Tyre whose two extension lookups disagree (never in a race, Resume 26), so
//! these are checked by unit tests only; each logs once when it first runs. Row 8's body, SCTM::solve
//! (+0x68fd60), +0x69f870 and +0x8cb850 are owed after the wiring, proven by forcing in the oracle.

// CSP's compares: a NaN takes the branch the negated form says
#![allow(clippy::neg_cmp_op_on_partial_ord)]

/// +0x6a8380 with the record set (TLS +0x188; without it CSP jumps to acs's `ks_calc_camber_rad`): the
/// camber from the Tyre's +0x400 (the road normal) and +0x3a8 (the suspension matrix's first row), CSP's own
/// `asinf` (+0x1e2f1b0); a dot of ±1 or NaN gives -π/2.
pub fn camber(a: [f32; 3], b: [f32; 3]) -> f32 {
    static LOGGED: std::sync::Once = std::sync::Once::new();
    LOGGED.call_once(|| eprintln!("CSP tyres: row 8's camber (+0x6a8380) ran (unproven: tyre_forces.rs camber)"));
    let dot = (a[1] * b[1] + a[0] * b[0]) + a[2] * b[2];
    if dot > -1.0 && dot < 1.0 {
        -rustyac_math::csp::asinf(dot)
    } else {
        -1.570_796_4
    }
}

/// +0x1da9df0 (the CRT's `_fdtest`) above 0: an infinity or a NaN. Row 8 zeroes the force when any part is.
pub fn not_finite(x: f32) -> bool {
    !x.is_finite()
}

/// The Tyre's fields CSP's stepDirtyLevel hook (+0x6a65e0) reads or writes, named by offset.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Dirty {
    /// Fx, Fy, Mz, then the two values at +0x31c / +0x320 (row 8's dy / dx)
    pub t300: f32,
    pub t304: f32,
    pub t308: f32,
    pub t31c: f32,
    pub t320: f32,
    /// the tyre data's VERSION, the wheel index
    pub t58: i32,
    pub t628: i32,
    pub t62c: f32,
    /// the car (t+0x640) is set
    pub car: bool,
    /// byte +0x41a (the force scale's 255ths taken off), flags +0x5a4 (bit 2: forces at 1e-4)
    pub t41a: u8,
    pub t5a4: u8,
}

/// The hook's inputs besides the Tyre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirtyIn {
    /// the car's extension (as row 6's lookups) and its +0x210 object are both found
    pub ext: bool,
    /// that object's byte +0x2280 + wheel (VERSION < 10 forces are divided by the grip)
    pub b2280: bool,
    /// the extension's byte +0xb4
    pub wet: bool,
    /// the global +0x2814e40's +0x198 object's +0x128 (the grip) and its +0x104
    pub grip: f32,
    pub g104: f32,
    /// the +0x210 object's +0x21c0 + 4·wheel, +0x21d0 + 8·wheel, +0x21d4 + 8·wheel
    pub m: [f32; 3],
}

/// The hook's calls, each given the Tyre as it is then
pub struct DirtyCalls<'a> {
    /// acs's own Tyre::stepDirtyLevel (slot +0x27f9778), the hook's arguments passed through
    pub acs: &'a mut dyn FnMut(&mut Dirty),
    /// +0x8cc4c0 on the +0x210 object (CSP's wet grip, not ported yet)
    pub wet: &'a mut dyn FnMut(&mut Dirty),
}

/// +0x6a65e0: acs's dirt step, then CSP's scales of the forces; returns the debug data's +0x264 + 4·wheel
/// (written when `wet`)
pub fn step_dirty_level(t: &mut Dirty, i: &DirtyIn, c: DirtyCalls) -> Option<f32> {
    static LOGGED: std::sync::Once = std::sync::Once::new();
    LOGGED.call_once(|| eprintln!("CSP tyres: the stepDirtyLevel hook (+0x6a65e0) ran (unproven: tyre_forces.rs step_dirty_level)"));
    (c.acs)(t);
    let mut debug = None;
    if i.ext {
        if t.t58 < 10 && t.car && i.b2280 {
            t.t304 /= i.grip;
            t.t300 /= i.grip;
        }
        (c.wet)(t);
        if i.wet {
            let e = rustyac_math::csp::expf((t.t62c - 1.7) * -3.3) + 1.0;
            let (dry, w2) = (1.0 - i.grip, i.g104 * i.g104);
            let r = 1.0 / e;
            let k = ((0.025 - w2 * 2.441_406_3e-5) - (dry * 0.5 - (w2 * dry) * 0.000_488_281_25)) * (1.0 - r * r) + 1.0;
            debug = Some(k);
            t.t304 *= k;
            t.t300 *= k;
            t.t31c *= k;
            t.t320 *= k;
        }
        let (a, b) = (i.m[0] * i.m[1], i.m[0] * i.m[2]);
        t.t320 *= a;
        t.t304 *= a;
        t.t300 *= b;
        t.t31c *= b;
    }
    if t.t5a4 & 2 != 0 {
        t.t304 *= 1e-4;
        t.t308 *= 1e-4;
        t.t300 *= 1e-4;
    } else if t.t41a != 0 {
        let k = 1.0 - t.t41a as f32 * 0.003_921_569;
        t.t304 *= k;
        t.t300 *= k;
        t.t308 *= k;
    }
    debug
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camber_ends() {
        assert_eq!(camber([0.0, 1.0, 0.0], [0.0, 1.0, 0.0]), -1.570_796_4);
        assert_eq!(camber([f32::NAN, 0.0, 0.0], [1.0, 0.0, 0.0]), -1.570_796_4);
        assert_eq!(camber([0.0, 0.5, 0.0], [0.0, 1.0, 0.0]), -rustyac_math::csp::asinf(0.5));
        assert_eq!(camber([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]).to_bits(), (-0.0f32).to_bits());
    }

    #[test]
    fn dirty_scales() {
        // CSP's constants
        assert_eq!([2.441_406_3e-5f32, 0.003_921_569, 1e-4].map(f32::to_bits), [0x37cc_cccd, 0x3b80_8081, 0x38d1_b717]);
        let t0 = Dirty { t300: 100.0, t304: 200.0, t308: 3.0, t31c: 10.0, t320: 20.0, t58: 5, t628: 1, t62c: 1.7, car: true, t41a: 0, t5a4: 0 };
        let i = DirtyIn { ext: true, b2280: true, wet: true, grip: 0.5, g104: 0.0, m: [1.0, 2.0, 4.0] };
        let order = std::cell::RefCell::new(Vec::new());
        let mut t = t0;
        let debug = step_dirty_level(&mut t, &i, DirtyCalls { acs: &mut |_| order.borrow_mut().push('a'), wet: &mut |_| order.borrow_mut().push('w') });
        assert_eq!(order.into_inner(), ['a', 'w']);
        // e = 2: k = (0.025 - 0.25) · 0.75 + 1
        let k = (0.025f32 - 0.25) * 0.75 + 1.0;
        assert_eq!(debug, Some(k));
        assert_eq!((t.t300, t.t304, t.t308, t.t31c, t.t320), (200.0 * k * 4.0, 400.0 * k * 2.0, 3.0, 10.0 * k * 4.0, 20.0 * k * 2.0));
        // no extension: only the end; bit 2 wins over +0x41a
        let none = DirtyIn { ext: false, ..i };
        let mut t = Dirty { t5a4: 2, t41a: 51, ..t0 };
        assert_eq!(step_dirty_level(&mut t, &none, DirtyCalls { acs: &mut |_| {}, wet: &mut |_| panic!() }), None);
        assert_eq!((t.t300, t.t304, t.t308), (100.0 * 1e-4, 200.0 * 1e-4, 3.0 * 1e-4));
        let mut t = Dirty { t41a: 51, ..t0 };
        step_dirty_level(&mut t, &none, DirtyCalls { acs: &mut |_| {}, wet: &mut |_| {} });
        assert_eq!(t.t308, 3.0 * (1.0 - 51.0 * 0.003_921_569));
    }

    #[test]
    fn fdtest() {
        assert!(not_finite(f32::INFINITY) && not_finite(f32::NEG_INFINITY) && not_finite(f32::NAN));
        assert!(!not_finite(0.0) && !not_finite(f32::from_bits(1)) && !not_finite(f32::MAX));
    }
}
