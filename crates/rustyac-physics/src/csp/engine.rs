// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C9: CSP's engine object (the car extension's +0x200, 0x228 bytes) as dwrite.dll 4305's loader
//! +0x830c30 makes it from `engine.ini`, and the pieces of its `Engine::step` detour +0x5bdfa0 that run
//! around acs's own step: the engine map on the power curve (+0x836480) before it, the ambient
//! correction (+0x835270) and the torque chain after it (docs/csp/engine.md). Offsets in comments
//! are the object's; only what the ported pieces read is loaded.

use super::inipp::Sections;
use super::lut::lut_value;
use super::tyre_compound::{lut, Lut};
use super::tyre_ext::{float, int, values};
use crate::curve::Curve;

#[derive(Debug, Clone, PartialEq)]
pub struct Engine {
    /// +0x8: [HEADER] VERSION (default 1); 2 runs CSP's own step +0x5bd7a0 instead of acs's
    pub version: i32,
    /// +0x10: [MAP] MAP_0, MAP_1 ... while MAP_n or MAP_n_LAMBDA is there (the lambdas, +0x28, feed the fuel model only)
    pub maps: Vec<Lut>,
    /// +0x60: [HEADER] POWER_CURVE, every value times [ENGINE_DATA] TORQUE_MULT; (0, 0) when missing
    pub power_curve: Lut,
    /// +0x78: [ENGINE_DATA] RAM_EFFECT_LUT (default the one point 1)
    pub ram_effect: Lut,
    /// +0x90: [ENGINE_DATA] SPEED_TORQUE_LUT over km/h (default the one point 0x7999b00c, 9.97e34)
    pub speed_torque: Lut,
    /// +0xa8: [HEADER] POWER_CURVE_STANDARD (default 0)
    pub standard: i32,
    /// +0xac: [ENGINE_DATA] AMBIENT_EFFECT (default 1)
    pub ambient_effect: f32,
    /// +0xb0: [HEADER] HUMIDITY_REF, +0xb4 TEMPERATURE_REF, +0xb8 PRESSURE_REF (default 0, -100, -100)
    pub reference: [f32; 3],
    /// +0xe0: [ENGINE_DATA] FRICTION (default 0)
    pub friction: f32,
    /// +0xe4: [ENGINE_DATA] INTAKE_RESTRICTION (default 1)
    pub intake_restriction: f32,
    /// +0xf8: [MAP] DEFAULT (default 0), the map in use; +0xfc the map the power curve holds (-1 at load)
    pub map: [f32; 2],
    /// +0x108: [MAP] MAP_0 or MAP_0_LAMBDA is there
    pub map_on: bool,
    /// +0x118: [ENGINE_DATA] ORIENTATION normalised (+0x2be110), the crank axis in the body (default (0, 0, -1))
    pub orientation: [f32; 3],
    /// +0x220: [ENGINE_DATA] BODY_TORQUE_MULT (default 1); 0 turns the body torque off
    pub body_torque_mult: f32,
}

impl Engine {
    /// +0x830c30 over the car's `engine.ini`; `file` reads a LUT file named by a key.
    pub fn load(s: &Sections, file: &dyn Fn(&str) -> Option<Vec<u8>>) -> Engine {
        let has = |key: &str| values(s, "MAP", key).is_some();
        let mut maps = Vec::new();
        // MAP_n_LAMBDA alone keeps the list going too (its map then empty)
        while has(&format!("MAP_{}", maps.len())) || has(&format!("MAP_{}_LAMBDA", maps.len())) {
            maps.push(lut(s, "MAP", &format!("MAP_{}", maps.len()), file).unwrap_or_default());
        }
        let mut power_curve = lut(s, "HEADER", "POWER_CURVE", file).unwrap_or_else(|| vec![[0.0, 0.0]]);
        let mult = float(s, "ENGINE_DATA", "TORQUE_MULT", 1.0);
        for p in &mut power_curve {
            p[1] *= mult;
        }
        Engine {
            version: int(s, "HEADER", "VERSION", 1),
            maps,
            power_curve,
            ram_effect: lut(s, "ENGINE_DATA", "RAM_EFFECT_LUT", file).unwrap_or_else(|| vec![[0.0, 1.0]]),
            speed_torque: lut(s, "ENGINE_DATA", "SPEED_TORQUE_LUT", file).unwrap_or_else(|| vec![[0.0, f32::from_bits(0x7999_b00c)]]),
            standard: int(s, "HEADER", "POWER_CURVE_STANDARD", 0),
            ambient_effect: float(s, "ENGINE_DATA", "AMBIENT_EFFECT", 1.0),
            reference: [float(s, "HEADER", "HUMIDITY_REF", 0.0), float(s, "HEADER", "TEMPERATURE_REF", -100.0), float(s, "HEADER", "PRESSURE_REF", -100.0)],
            friction: float(s, "ENGINE_DATA", "FRICTION", 0.0),
            intake_restriction: float(s, "ENGINE_DATA", "INTAKE_RESTRICTION", 1.0),
            map: [float(s, "MAP", "DEFAULT", 0.0), -1.0],
            map_on: has("MAP_0") || has("MAP_0_LAMBDA"),
            orientation: orientation(s),
            body_torque_mult: float(s, "ENGINE_DATA", "BODY_TORQUE_MULT", 1.0),
        }
    }

    /// The detour's body torque (0x5be550..0x5be7bf, before acs's step): `last_rpm` is acs's lastInput
    /// rpm (+0x1e8), `a` the ORIENTATION in world axes (localToWorldNormal), `w` the body's angular
    /// velocity. Gives the local torque (addLocalTorque, the crank's reaction to its speed change) and
    /// the world one (addTorque, the gyroscopic term of the spinning crank).
    pub fn body_torque(&self, inertia: f32, last_rpm: f32, rpm: f32, dt: f32, a: [f32; 3], w: [f32; 3]) -> ([f32; 3], [f32; 3]) {
        let c = f32::from_bits(0x3dd6_7751); // rpm to rad/s as CSP rounds pi / 30 (one ulp under the nearest)
        let i = inertia * self.body_torque_mult;
        let d = ((rpm - last_rpm) * c) * ((1.0 / dt) * i);
        let l = [(rpm * c) * a[0], (rpm * c) * a[1], (a[2] * rpm) * c];
        let g = [l[2] * w[1] - w[2] * l[1], l[0] * w[2] - l[2] * w[0], w[0] * l[1] - l[0] * w[1]];
        let o = self.orientation;
        ([o[0] * d, o[1] * d, o[2] * d], [g[0] * i, g[1] * i, i * g[2]])
    }

    /// +0x836480 (called before acs's step when `map_on`): a new map index rebuilds acs's power curve
    /// as CSP's own curve times the map, both at each of its rpm points.
    pub fn apply_map(&mut self, curve: &mut Curve) {
        if self.map[0] == self.map[1] {
            return;
        }
        // std::vector::at: CSP throws on a map index past the list
        let map = &self.maps[crate::car::drivetrain::cvttss2si(self.map[0] + 0.1) as usize];
        let points: Vec<(f32, f32)> = curve.references().iter().map(|&x| (x, lut_value(&self.power_curve, x, false, false) * lut_value(map, x, false, false))).collect();
        *curve = Curve::from_pairs(&points);
        self.map[1] = self.map[0];
    }

    /// +0x835270: the factor on acs's torque for air of `density` at `ambient` deg C and CSP's
    /// humidity in percent (+0x26baf70, 50 until a weather sets it); `turbo`: the extension's +0x6cf.
    pub fn ambient_factor(&self, density: f32, ambient: f32, humidity: f32, turbo: bool) -> f32 {
        let mut humidity_ref = self.reference[0] * 0.01;
        let inv = 1.0 / density;
        let k = inv * 1.2102;
        let (mut t, mut p) = match self.standard {
            0 => {
                humidity_ref = 0.5;
                (18.5, 1013.3)
            }
            1 => (25.0, 990.0),
            2 => (25.0, 1000.0),
            3 => (15.56, 1013.0),
            4 => (20.0, 1013.25),
            _ => (0.0, 0.0),
        };
        if self.reference[1] > -99.0 {
            t = self.reference[1];
        }
        if self.reference[2] > -99.0 {
            p = self.reference[2];
        }
        let t = t + 273.15;
        let root = if turbo { 1.0 } else { ((ambient + 273.15) / t).sqrt() };
        let b = 1.0 - (humidity * 0.01 - humidity_ref) * 0.0374;
        let wet = b * k;
        let dry = ((inv * root) * (3.473_981_9 / p)) * ((b * density) * t);
        wet - (wet - dry) * self.ambient_effect
    }

    /// 0x5bec2d..0x5beea3, after acs's step: unless VERSION 2, `torque` (acs's `outTorque`) times the
    /// ambient `factor`, the map's ram effect, minus the friction; then capped by the speed curve and
    /// the car script's torque added. `rpm` and `gas`: the engine's `lastInput`; `speed`: the car's
    /// `valueCache.speed` m/s; `ram`: the extension's +0x488, read only through a RAM_EFFECT_LUT of two
    /// points or more.
    pub fn after_step(&self, torque: f64, factor: f32, rpm: f32, gas: f32, speed: f32, ram: f32) -> f64 {
        let mut torque = torque;
        if self.version != 2 {
            torque *= factor as f64;
            let scaled = torque as f32;
            if self.ram_effect.len() > 1 {
                static ONCE: std::sync::Once = std::sync::Once::new();
                super::ram::unproven(&ONCE, "engine RAM_EFFECT_LUT over the extension's +0x488, a body point speed from +0x7fb490 (unported; 0 in proofs)");
            }
            let effect = lut_value(&self.ram_effect, ram, true, false);
            torque = if self.map_on {
                // the map's rpm index truncated as a u64 (cvttss2si plus 2^63 above it)
                let map = &self.maps[map_index(self.map[0])];
                let value = lut_value(map, rpm, false, false);
                (((effect - 1.0) * scaled) / (value * self.intake_restriction)) as f64 + torque
            } else {
                effect as f64 * torque
            };
            let sign = if 0.0 > rpm { -1.0 } else { 1.0 };
            torque -= (((1.0 - gas) * self.friction) * sign) as f64;
        }
        let cap = lut_value(&self.speed_torque, speed * 3.6, false, false) as f64;
        // minsd: the cap only when below (a NaN torque stays)
        let torque = if cap < torque { cap } else { torque };
        // shortcut: the extension's +0x208 object (its +0x174 added when there is one) and a car script's
        // torque (+0x6d4, 0) and BOV (+0xd0) are not ported; upgrade with the car scripts' engine natives
        // (the add kept: it turns -0 into +0)
        0.0f64 + torque
    }
}

/// The map index as 0x5bec8b..0x5becbe makes it: a float truncated to u64.
fn map_index(v: f32) -> usize {
    if v >= 9.223_372e18 { (v - 9.223_372e18) as u64 as usize } else { v as i64 as usize }
}

/// +0x32b710 then +0x2be110: three numbers, scaled to length 1.
// shortcut: a key with fewer than three numbers falls back to the default, upgrade if a car's engine.ini has one
fn orientation(s: &Sections) -> [f32; 3] {
    let v = values(s, "ENGINE_DATA", "ORIENTATION").filter(|v| v.len() >= 3).map_or([0.0, 0.0, -1.0], |v| {
        let f = |i: usize| super::parse_float(std::str::from_utf8(&v[i]).unwrap_or(""), 0.0) as f32;
        [f(0), f(1), f(2)]
    });
    let k = 1.0 / ((v[1] * v[1] + v[0] * v[0]) + v[2] * v[2]).sqrt();
    [v[0] * k, v[1] * k, v[2] * k]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_defaults_and_maps() {
        let s = super::super::inipp::parse(b"[HEADER]\nPOWER_CURVE=(0=100|8000=200)\n[ENGINE_DATA]\nTORQUE_MULT=2\n[MAP]\nDEFAULT=1\nMAP_0=(0=1)\nMAP_1=(0=1.1|8000=1.2)\n");
        let e = Engine::load(&s, &|_| None);
        assert_eq!((e.version, e.maps.len(), e.map, e.map_on), (1, 2, [1.0, -1.0], true));
        assert_eq!(e.power_curve, vec![[0.0, 200.0], [8000.0, 400.0]]);
        assert_eq!((e.standard, e.ambient_effect, e.reference, e.intake_restriction), (0, 1.0, [0.0, -100.0, -100.0], 1.0));
        let mut e = e;
        let mut curve = Curve::from_pairs(&[(0.0, 1.0), (4000.0, 1.0)]);
        e.apply_map(&mut curve);
        assert_eq!((curve.values(), e.map[1]), (&[220.0f32, 300.0 * ((1.2f32 - 1.1) * 0.5 + 1.1)][..], 1.0));
        // a turbo car under the standard references: the humidity term is 0 at 50 %
        let f = e.ambient_factor(1.1839, 26.0, 50.0, true);
        assert_eq!(f, ((1.0 / 1.1839f32) * (3.473_981_9 / 1013.3)) * (1.1839 * (18.5 + 273.15)));
        assert!(e.ambient_factor(1.1839, 26.0, 50.0, false) > f);
        // friction 0, ram 1, no cap: the factor only
        assert_eq!(e.after_step(15.0, f, 0.0, 0.0, 0.0, 0.0), f as f64 * 15.0);
        // body torque about -z: 1000 rpm/s of spin-up on inertia 0.2, no gyroscopic term without rotation
        assert_eq!((e.orientation, e.body_torque_mult), ([0.0, 0.0, -1.0], 1.0));
        let (local, world) = e.body_torque(0.2, 3000.0, 3001.0, 0.001, [0.0, 0.0, -1.0], [0.0; 3]);
        assert!((local[2] + 104.719_77 * 0.2).abs() < 1e-3 && local[..2] == [0.0, 0.0] && world == [0.0; 3]);
    }
}
