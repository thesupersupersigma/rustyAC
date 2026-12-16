// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 1: CSP's extended physics object of a car (`car.ini [HEADER] VERSION=extended-2`), as
//! dwrite.dll 4305's loader +0x8bc070 makes it from `tyres.ini` and `suspensions.ini`
//! (docs/csp/core.md, "C5l"). Offsets in comments are the 0x22a8-byte object's. `tyres` is the
//! generated tyres.ini (csp::tyre_gen); the per-compound entries it holds are csp::tyre_compound.

use super::inipp::Sections;

/// What +0x8bc070 reads; everything else it writes is a constant ([`Extended::csp_bytes`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Extended {
    /// tyres [HEADER] VERSION (default 10), handed to the compound loader
    pub header_version: i32,
    /// +0x7ac: suspensions [FRONT] and [REAR] RIM_RATE (default +inf)
    pub rim_rate: [f32; 2],
    /// +0x460 and again +0x470: tyres [FRONT] RADIUS twice, [REAR] RADIUS twice (default 0)
    pub radius: [f32; 4],
    /// tyres [_EXTENSION] FREQUENCY_SENSITIVITY +0x2048, FREQUENCY_REF +0x204c (default 0)
    pub frequency: [f32; 2],
    /// +0x228..+0x22f: USE_NEW_ROLL_RADIUS, USE_NEW_RR_SLIP, SLIP_VERSION (read as a bool),
    /// USE_NEW_RELAX_LENGTH, USE_RELAX_LENGTH_ON_FORCE, USE_NEW_VKM, ENABLE_COMPONENT_SLIP_VEL,
    /// USE_CP_FLEX (not read, false, when the car extension's +0xb0 is set)
    pub flags: [bool; 8],
    /// +0x230: SIDEWALL_STRETCH_SCALE clamped to [0, 1] (default 0)
    pub sidewall_stretch_scale: f32,
    /// +0x234: PRACTICAL_TEMP_RATIO (default 0.25)
    pub practical_temp_ratio: f32,
    /// +0x238: [THERMAL_MODEL] VERSION (default 0)
    pub thermal_version: i32,
    /// +0x730..+0x738: CS_WEAR_MULT, CS_TEMP_MULT (default 1), CS_GRIP_MULT (default 0.75)
    pub cs_mult: [f32; 3],
    /// +0x74c: LATERAL_RAYS; none or negative: 3 once rays are promoted (+0x8bbf40's flag), else 0
    pub lateral_rays: i32,
    /// +0x750: LONGITUDINAL_RAYS (default 6)
    pub longitudinal_rays: i32,
    /// +0x754: MAX_RAY_ANGLE (default 60), +0x758: MAX_RAY_WIDTH_RATIO (default 1.3)
    pub max_ray: [f32; 2],
    /// +0x7a8: DISABLE_RAY_DOUBLING, +0x7a9: ENABLE_RAY_FORCE_WEIGHTING
    pub ray_flags: [bool; 2],
    /// +0x7aa: lateral rays set to 3 by the promotion
    pub promoted: bool,
}

pub(super) fn values<'a>(s: &'a Sections, sec: &str, key: &str) -> Option<&'a [Vec<u8>]> {
    let (_, vars) = s.iter().find(|(n, _)| n == sec.as_bytes())?;
    vars.iter().find(|(k, _)| k == key.as_bytes()).map(|(_, v)| v.as_slice())
}

/// The key's first value (sub_1802CCC20 index 0), empty when it has none.
pub(super) fn text(v: &[Vec<u8>]) -> &str {
    v.first().map_or("", |t| std::str::from_utf8(t).unwrap_or(""))
}

/// sub_1802E6CF0 / sub_1802E74B0: the number (an empty value is 0), else `default`.
pub(super) fn float(s: &Sections, sec: &str, key: &str, default: f32) -> f32 {
    values(s, sec, key).map_or(default, |v| super::parse_float(text(v), 0.0) as f32)
}

/// sub_1802CA740: the integer (sub_1815FBB20), else `default`.
pub(super) fn int(s: &Sections, sec: &str, key: &str, default: i32) -> i32 {
    values(s, sec, key).map_or(default, |v| super::parse_int(text(v), 0) as i32)
}

/// sub_1802C2EA0 (and the loader's inlined copies): the bool (sub_1802C5520), else false.
pub(super) fn flag(s: &Sections, sec: &str, key: &str) -> bool {
    values(s, sec, key).is_some_and(|v| super::inipp::truthy(v.first()))
}

impl Extended {
    /// +0x8bc070 over the car's `tyres.ini` and `suspensions.ini` as CSP reads them (INIpp, Lua on).
    /// `no_cp_flex`: the car extension's +0xb0; `promoted`: the global +0x2812b96 (set by +0x8bbf40).
    pub fn load(tyres: &Sections, susp: &Sections, no_cp_flex: bool, promoted: bool) -> Extended {
        let e = "_EXTENSION";
        let mut flags = ["USE_NEW_ROLL_RADIUS", "USE_NEW_RR_SLIP", "SLIP_VERSION", "USE_NEW_RELAX_LENGTH", "USE_RELAX_LENGTH_ON_FORCE", "USE_NEW_VKM", "ENABLE_COMPONENT_SLIP_VEL", "USE_CP_FLEX"]
            .map(|k| flag(tyres, e, k));
        flags[7] &= !no_cp_flex;
        let (front, rear) = (float(tyres, "FRONT", "RADIUS", 0.0), float(tyres, "REAR", "RADIUS", 0.0));
        let sidewall = float(tyres, e, "SIDEWALL_STRETCH_SCALE", 0.0);
        let lateral = int(tyres, e, "LATERAL_RAYS", -1);
        Extended {
            header_version: int(tyres, "HEADER", "VERSION", 10),
            rim_rate: [float(susp, "FRONT", "RIM_RATE", f32::INFINITY), float(susp, "REAR", "RIM_RATE", f32::INFINITY)],
            radius: [front, front, rear, rear],
            frequency: [float(tyres, e, "FREQUENCY_SENSITIVITY", 0.0), float(tyres, e, "FREQUENCY_REF", 0.0)],
            flags,
            // `v >= 0` first, so NaN gives 0
            sidewall_stretch_scale: if sidewall >= 0.0 { sidewall.min(1.0) } else { 0.0 },
            practical_temp_ratio: float(tyres, e, "PRACTICAL_TEMP_RATIO", 0.25),
            thermal_version: int(tyres, "THERMAL_MODEL", "VERSION", 0),
            cs_mult: [float(tyres, e, "CS_WEAR_MULT", 1.0), float(tyres, e, "CS_TEMP_MULT", 1.0), float(tyres, e, "CS_GRIP_MULT", 0.75)],
            lateral_rays: if lateral >= 0 { lateral } else if promoted { 3 } else { 0 },
            longitudinal_rays: int(tyres, e, "LONGITUDINAL_RAYS", 6),
            max_ray: [float(tyres, e, "MAX_RAY_ANGLE", 60.0), float(tyres, e, "MAX_RAY_WIDTH_RATIO", 1.3)],
            ray_flags: [flag(tyres, e, "DISABLE_RAY_DOUBLING"), flag(tyres, e, "ENABLE_RAY_FORCE_WEIGHTING")],
            promoted: lateral < 0 && promoted,
        }
    }

    /// The ranges of [`Extended::csp_bytes`] CSP's object does not hold as the port builds them, as
    /// (start, length): heap pointers and vectors, +0x24c, +0x75c, +0x7ab, +0x203c. The wheels' tread,
    /// triples, weights and relax vectors (+0x38, +0x98, +0xf8, +0x2080) are built: empty, as
    /// +0x8bafe0 makes them, the step grows its own (C5l Resume 45).
    pub fn unbuilt() -> impl Iterator<Item = (usize, usize)> {
        [(0x0, 0x28), (0x7ab, 1), (0x24c, 4), (0x75c, 4), (0x203c, 4), (0x2050, 0x30)]
            .into_iter()
            .chain([0x168, 0x1c8, 0x330, 0x400].map(|a| (a, 0x60)))
            .chain([0x760, 0x7d8, 0x7f0].map(|a| (a, 0x18)))
    }

    /// The object as CSP lays it out: +0x8bafe0's defaults and +0x8bc070's stores. Heap pointers,
    /// vectors and the compound entries' fields are left zero.
    pub fn csp_bytes(&self) -> Vec<u8> {
        let mut b = vec![0u8; 0x22a8];
        let mut put = |at: usize, v: &[u8]| b[at..at + v.len()].copy_from_slice(v);
        let one = 1f32.to_le_bytes();
        // +0x8bafe0's 1.0 fields; +0x73c..+0x748 is 1.0 again from +0x8bc070
        for at in (0x5f0..=0x60c).step_by(4).chain((0x730..=0x748).step_by(4)).chain((0x7b4..=0x7c0).step_by(4)).chain([0x7d4]) {
            put(at, &one);
        }
        for at in (0x21c0..=0x21ec).step_by(4).chain((0x2210..=0x221c).step_by(4)) {
            put(at, &one);
        }
        // the four wheels' "seen" bytes
        put(0x808, &[1; 4]);
        put(0x7ac, &[self.rim_rate[0].to_le_bytes(), self.rim_rate[1].to_le_bytes()].concat());
        let radius: Vec<u8> = self.radius.iter().flat_map(|r| r.to_le_bytes()).collect();
        put(0x460, &radius);
        put(0x470, &radius);
        put(0x2048, &[self.frequency[0].to_le_bytes(), self.frequency[1].to_le_bytes()].concat());
        put(0x228, &self.flags.map(u8::from));
        put(0x230, &self.sidewall_stretch_scale.to_le_bytes());
        put(0x234, &self.practical_temp_ratio.to_le_bytes());
        put(0x238, &self.thermal_version.to_le_bytes());
        for (i, m) in self.cs_mult.iter().enumerate() {
            put(0x730 + 4 * i, &m.to_le_bytes());
        }
        put(0x74c, &self.lateral_rays.to_le_bytes());
        put(0x750, &self.longitudinal_rays.to_le_bytes());
        put(0x754, &self.max_ray[0].to_le_bytes());
        put(0x758, &self.max_ray[1].to_le_bytes());
        put(0x7a8, &[u8::from(self.ray_flags[0]), u8::from(self.ray_flags[1]), u8::from(self.promoted)]);
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_clamp() {
        let t = super::super::inipp::parse(b"[_EXTENSION]\nSIDEWALL_STRETCH_SCALE=4\nLATERAL_RAYS=2\nCS_WEAR_MULT=\nUSE_CP_FLEX=1\n");
        let e = Extended::load(&t, &Vec::new(), true, true);
        assert_eq!((e.sidewall_stretch_scale, e.lateral_rays, e.cs_mult, e.flags[7], e.promoted), (1.0, 2, [0.0, 1.0, 0.75], false, false));
        let e = Extended::load(&Vec::new(), &Vec::new(), false, true);
        assert_eq!((e.header_version, e.rim_rate, e.lateral_rays, e.promoted, e.max_ray), (10, [f32::INFINITY; 2], 3, true, [60.0, 1.3]));
    }
}
