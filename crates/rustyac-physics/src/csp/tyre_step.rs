// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 31: CSP's record tyre step (+0x6a0570) before row 2, +0x6a05e3..+0x6a0893: the
//! record's per-wheel rates and the extension's per-wheel speed, from the Tyre at the step's start.
//! Proven by break kind `~` (tools/csp_oracle/src/sectors.rs) at +0x6a0711 / +0x6a089b (+0x6a0893 is kind T's).

/// What the prologue reads: dt, the Tyre (status slipRatio +0x2f8, angularVelocity +0x2fc,
/// effectiveRadius +0x33c, oldAngularVelocity +0x5b0), the record's filter object (e+0x1f8, its +0x2c;
/// `None`: none) and the record's last filtered slip ratio (e+0x478 + 4w).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrologueIn {
    pub dt: f32,
    pub t2f8: f32,
    pub t2fc: f32,
    pub t33c: f32,
    pub t5b0: f32,
    pub filter: Option<f32>,
    pub e478: f32,
    /// the extension's SLIP flag (+0x22f) and the car's index (car+0x3e9c)
    pub slip: bool,
    pub car_index: i32,
}

/// What it writes: e+0x458 / +0x468 / +0x478 + 4w, the extension's +0x2c0 + 4w and its SLIP flag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrologueOut {
    pub e458: f32,
    pub e468: f32,
    pub e478: f32,
    pub o2c0: f32,
    pub slip: bool,
}

pub fn prologue(i: &PrologueIn) -> PrologueOut {
    let e478 = match i.filter {
        Some(f) => {
            let k = i.dt / (i.dt + f);
            (1.0 - k) * i.e478 + k * i.t2f8
        }
        None => i.t2f8,
    };
    PrologueOut {
        e458: (i.t2fc - i.t5b0) * i.t33c / i.dt,
        e468: (i.t2f8 - i.e478) / i.dt,
        e478,
        o2c0: i.t33c * i.t2fc,
        // only the first car keeps the SLIP flag
        slip: i.slip && i.car_index == 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_and_slip() {
        let i = PrologueIn { dt: 0.25, t2f8: 1.0, t2fc: 10.0, t33c: 0.5, t5b0: 8.0, filter: Some(0.75), e478: 3.0, slip: true, car_index: 1 };
        assert_eq!(prologue(&i), PrologueOut { e458: 4.0, e468: -8.0, e478: 2.5, o2c0: 5.0, slip: false });
        let o = prologue(&PrologueIn { filter: None, car_index: 0, ..i });
        assert_eq!((o.e478, o.slip), (1.0, true));
    }
}
