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
        let pairs: Vec<(f32, f32)> = i.references.iter().copied().zip(i.values.iter().copied()).collect();
        if i.spline {
            match i.references.last() {
                None => 0.0,
                Some(&last) => {
                    let x = if i.load >= i.references[0] { minss(last, i.load) } else { i.references[0] };
                    Curve::from_pairs(&pairs).get_cubic_spline_value(x)
                }
            }
        } else if i.references.is_empty() {
            0.0
        } else {
            let v = Curve::from_pairs(&pairs).get_value(i.load);
            i.tagged.map_or(v, |s| v * s)
        }
    } else if i.ls_exp == 0.0 || i.ls_exp.is_nan() {
        (i.load * 0.0005) * i.d1 + i.d0
    } else if i.load == 0.0 || i.load.is_nan() {
        0.0
    } else {
        (powf(i.load, i.ls_exp) * i.ls_mult) / i.load
    };
    d / (share * 0.2 + 1.0)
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
}
