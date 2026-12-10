// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 6: dwrite.dll 4305's hooks "Tyre::getDY" (+0x6aabf0) and its lengthwise twin
//! (+0x6aad30): the friction D by load in place of acs's Tyre::getDY / getDX (0x1402803d0 /
//! 0x140280240). Against acs: no load test at the top, the load curve read linearly (acs
//! `Curve::getValue` through +0x1805ad680 and slot +0x27f8cb0) unless Tyre+0x829 is set (then the
//! cubic spline through slot +0x27f8cc8, the load held inside the references), and the blister
//! share divided in f32.

// the negated comparisons keep CSP's comiss branches: NaN goes the way they send it
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use super::lut::minss;
use crate::curve::Curve;
use rustyac_math::csp::powf;

/// One direction's inputs: DY reads the Tyre's +0x5c/+0x60, +0x238/+0x23c and the curve at +0x138;
/// DX +0x64/+0x68, +0x240/+0x244 and the curve at +0x1b8.
#[derive(Debug, Clone, PartialEq)]
pub struct DIn {
    pub load: f32,
    /// Tyre+0x370 (the blister, a double)
    pub blister: f64,
    /// +0x829: the curve read as a cubic spline
    pub spline: bool,
    pub references: Vec<f32>,
    pub values: Vec<f32>,
    /// +0x1805ad680's thread-local scale: the curve's byte +0x3d is 0xd5 and this thread's TLS
    /// +0x198 names it (the scale at TLS +0x1a0); linear reads only
    pub tagged: Option<f32>,
    pub d0: f32,
    pub d1: f32,
    pub ls_mult: f32,
    pub ls_exp: f32,
}

pub fn d(i: &DIn) -> f32 {
    let share = ((i.blister * 0.009_999_999_776_482_582) as f32, 1.0f32);
    let share = if share.0 >= 0.0 { minss(share.0, share.1) } else { 0.0 };
    let d = if !i.values.is_empty() {
        curve(i.spline, &i.references, &i.values, i.tagged, i.load)
    } else if i.ls_exp == 0.0 || i.ls_exp.is_nan() {
        (i.load * 0.0005) * i.d1 + i.d0
    } else if i.load == 0.0 || i.load.is_nan() {
        0.0
    } else {
        (powf(i.load, i.ls_exp) * i.ls_mult) / i.load
    };
    d / (share * 0.2 + 1.0)
}

/// The load curve: the cubic spline through slot +0x27f8cc8 (the load held inside the references) or
/// `linear`
pub(crate) fn curve(spline: bool, references: &[f32], values: &[f32], tagged: Option<f32>, load: f32) -> f32 {
    if !spline {
        return linear(references, values, tagged, load);
    }
    match references.last() {
        None => 0.0,
        Some(&last) => {
            let x = if load >= references[0] { minss(last, load) } else { references[0] };
            let pairs: Vec<(f32, f32)> = references.iter().copied().zip(values.iter().copied()).collect();
            Curve::from_pairs(&pairs).get_cubic_spline_value(x)
        }
    }
}

/// Row 8's SCTM getStaticDY (+0x69ed60) and getStaticDX (+0x69ec90) on CSP's tyre model object: DY reads its
/// curve at +0x40 (values at +0x60), +8 and +0xc; DX the curve at +0xc0 (values at +0xe0), +0x10 and +0x14.
/// The spline flag is the object's +0x1c9.
#[derive(Debug, Clone, PartialEq)]
pub struct StaticIn {
    pub load: f32,
    pub spline: bool,
    pub references: Vec<f32>,
    pub values: Vec<f32>,
    pub tagged: Option<f32>,
    pub mult: f32,
    pub exp: f32,
}

/// The static D: the curve when it has values, else `powf(load, exp) · mult / load` (0 at a load of 0 or NaN).
/// unproven: only row 8 calls it, which a race never reaches (Resume 26); unit tests only.
pub fn static_d(i: &StaticIn) -> f32 {
    static LOGGED: std::sync::Once = std::sync::Once::new();
    LOGGED.call_once(|| eprintln!("CSP tyres: SCTM's static DX/DY (+0x69ed60 / +0x69ec90) ran (unproven: tyre_d.rs static_d)"));
    if !i.values.is_empty() {
        curve(i.spline, &i.references, &i.values, i.tagged, i.load)
    } else if i.load == 0.0 || i.load.is_nan() {
        0.0
    } else {
        (powf(i.load, i.exp) * i.mult) / i.load
    }
}

/// +0x1805ad680: acs `Curve::getValue` (slot +0x27f8cb0), 0 without references, times the
/// thread-local scale when tagged
fn linear(references: &[f32], values: &[f32], tagged: Option<f32>, x: f32) -> f32 {
    if references.is_empty() {
        return 0.0;
    }
    let pairs: Vec<(f32, f32)> = references.iter().copied().zip(values.iter().copied()).collect();
    let v = Curve::from_pairs(&pairs).get_value(x);
    tagged.map_or(v, |s| v * s)
}

/// getCorrectedD's inputs (the hook +0x69ee20 on acs Tyre::getCorrectedD, its thermal half
/// +0x6ad250 on the ThermalModel at Tyre+0x420), for a car with CSP's extension; without one both
/// hand over to acs's originals (slots +0x27f9788 / +0x27f9830). Both look the car up by index
/// (Tyre+0x654, ThermalModel+0xdc); unproven: one found and not the other (acs's thermal half under
/// CSP's wear), no car does it.
#[derive(Debug, Clone, PartialEq)]
pub struct CorrectedIn {
    pub d: f32,
    /// ThermalModel+0xc0: CSP's grip on; without it `d` comes back as it is
    pub thermal: bool,
    /// the extension's +0x210 object has its +0x238 count above 0 and its entry for the
    /// ThermalModel's +0xc1 index has +0x320 set or byte +0xac: the grip is 1
    pub extended: bool,
    /// ThermalModel+0xc4: the grip otherwise
    pub grip: f32,
    /// the wear curve at Tyre+0xb0, read at the virtual km (Tyre+0x350, a double) when the caller
    /// asks for the wear factor (its pointer, r8, set)
    pub references: Vec<f32>,
    pub values: Vec<f32>,
    pub tagged: Option<f32>,
    pub virtual_km: f64,
    pub store: bool,
}

/// +0x69ee20: the corrected D and the wear factor it stores (no pressure term, unlike acs's)
pub fn corrected_d(i: &CorrectedIn) -> (f32, Option<f32>) {
    let d = if !i.thermal {
        i.d
    } else if i.extended {
        1.0
    } else {
        i.d * i.grip
    };
    if i.values.is_empty() || !i.store {
        return (d * 1.0, None);
    }
    let wear = linear(&i.references, &i.values, i.tagged, i.virtual_km as f32);
    (d * wear, Some(wear))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> DIn {
        DIn { load: 3000.0, blister: 0.0, spline: false, references: vec![], values: vec![], tagged: None, d0: 1.3, d1: -0.1, ls_mult: 0.0, ls_exp: 0.0 }
    }

    #[test]
    fn branches() {
        // linear, with a blister share held at 1 (divided by 1.2 in f32)
        let mut i = base();
        assert_eq!(d(&i), (3000.0f32 * 0.0005) * -0.1 + 1.3);
        i.blister = 500.0;
        assert_eq!(d(&i), ((3000.0f32 * 0.0005) * -0.1 + 1.3) / 1.2f32);
        i.blister = f64::NAN;
        assert_eq!(d(&i), (3000.0f32 * 0.0005) * -0.1 + 1.3);
        // power law: 0 at load 0, no load test otherwise (a negative load goes through powf)
        i = DIn { ls_exp: 0.8, ls_mult: 2.0, ..base() };
        assert_eq!(d(&DIn { load: 0.0, ..i.clone() }), 0.0);
        assert_eq!(d(&i), powf(3000.0, 0.8) * 2.0 / 3000.0);
        // the curve: linear (and scaled when tagged), or the spline held inside its references
        i = DIn { references: vec![1000.0, 5000.0], values: vec![1.4, 1.2], ..base() };
        assert_eq!(d(&i), 1.3);
        assert_eq!(d(&DIn { tagged: Some(0.5), ..i.clone() }), 0.65);
        let spline = DIn { spline: true, load: 9000.0, ..i.clone() };
        assert_eq!(d(&spline), Curve::from_pairs(&[(1000.0, 1.4), (5000.0, 1.2)]).get_cubic_spline_value(5000.0));
        assert_eq!(d(&DIn { references: vec![], ..i }), 0.0);
    }

    #[test]
    fn static_branches() {
        // the power law (0 at a load of 0 or NaN), then the curve when it has values
        let i = StaticIn { load: 3000.0, spline: false, references: vec![], values: vec![], tagged: None, mult: 2.0, exp: 0.8 };
        assert_eq!(static_d(&i), powf(3000.0, 0.8) * 2.0 / 3000.0);
        assert_eq!(static_d(&StaticIn { load: 0.0, ..i.clone() }), 0.0);
        assert_eq!(static_d(&StaticIn { load: f32::NAN, ..i.clone() }), 0.0);
        let c = StaticIn { references: vec![1000.0, 5000.0], values: vec![1.4, 1.2], ..i };
        assert_eq!(static_d(&c), 1.3);
        assert_eq!(static_d(&StaticIn { spline: true, load: 9000.0, ..c }), Curve::from_pairs(&[(1000.0, 1.4), (5000.0, 1.2)]).get_cubic_spline_value(5000.0));
    }

    #[test]
    fn corrected() {
        let i = CorrectedIn { d: 1.5, thermal: true, extended: false, grip: 0.9, references: vec![0.0, 100.0], values: vec![1.0, 0.8], tagged: None, virtual_km: 50.0, store: true };
        assert_eq!(corrected_d(&i), (1.5f32 * 0.9 * 0.9, Some(0.9)));
        assert_eq!(corrected_d(&CorrectedIn { store: false, ..i.clone() }), (1.5f32 * 0.9, None));
        assert_eq!(corrected_d(&CorrectedIn { extended: true, ..i.clone() }), (0.9, Some(0.9)));
        assert_eq!(corrected_d(&CorrectedIn { thermal: false, values: vec![], ..i }), (1.5, None));
    }
}
