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

/// +0x69dde0, the prologue's compound select (+0x6a0866): the Tyre's compound index (t+0x648) against
/// the one the extension holds (+0x23c). `None` when they are the same; else the new held index and
/// the entry +0x20 points at (of the `count` 1528-byte entries from +8): the first for a negative index,
/// else the index clamped to the last (-1 with no entries: CSP points before the vector).
pub fn select_compound(held: i32, idx: i32, count: usize) -> Option<(i32, i64)> {
    (held != idx).then(|| (idx, if idx < 0 { 0 } else { (idx as i64).min(count as i64 - 1) }))
}

/// What +0x8c9260 (run when the select changed the compound and the car's blanket byte,
/// car+0x138 → +0xb8, is clear) writes for each wheel. Per wheel it is CSP's TyreThermalModel::reset
/// hook (+0x6ae230) inlined: acs's reset of the wheel's thermal model first, then the record's
/// +0xc4 = 1, the extension's +0x460 / +0x470 + 4w = the Tyre's radius (t+0x10), its +0x158 + 4w = 0,
/// and with a thermal version (+0x238) above 0 the model's core (+0x3c) = CSP's road temperature
/// (+0x2814e40 → +0x104) and +0x6adcc0 with mask 15 (tyre_heat::set_patches / fill_layers).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompoundReset {
    pub ec4: f32,
    pub o460: f32,
    pub o470: f32,
    pub o158: f32,
    /// the temperature +0x6adcc0 gets, `None`: acs's reset only
    pub road: Option<f32>,
}

pub fn compound_reset(radius: f32, thermal_version: i32, road: f32) -> CompoundReset {
    CompoundReset { ec4: 1.0, o460: radius, o470: radius, o158: 0.0, road: (thermal_version > 0).then_some(road) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compound_select() {
        assert_eq!(select_compound(2, 2, 4), None);
        assert_eq!(select_compound(-2, 1, 4), Some((1, 1)));
        assert_eq!(select_compound(0, 9, 4), Some((9, 3)));
        assert_eq!(select_compound(0, -1, 4), Some((-1, 0)));
        assert_eq!(select_compound(0, 1, 0), Some((1, -1)));
    }

    #[test]
    fn filter_and_slip() {
        let i = PrologueIn { dt: 0.25, t2f8: 1.0, t2fc: 10.0, t33c: 0.5, t5b0: 8.0, filter: Some(0.75), e478: 3.0, slip: true, car_index: 1 };
        assert_eq!(prologue(&i), PrologueOut { e458: 4.0, e468: -8.0, e478: 2.5, o2c0: 5.0, slip: false });
        let o = prologue(&PrologueIn { filter: None, car_index: 0, ..i });
        assert_eq!((o.e478, o.slip), (1.0, true));
    }
}
