// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 16: CSP 0.3.2-preview2 (build 4305)'s `Car::updateColliderStatus` detour
//! +0x58dc00, the part after acs's original: mesh 0's collide bits 0xc, `ENABLE_MESH_COLLIDER_SOONER`
//! (the body mesh also collides with the track, softly, while the car is lifted off its wheels or
//! tipping) and the body's grip bit (docs/csp/core.md, "C5l Resume 16").

/// What the detour reads.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct In {
    /// Car+0x3db4, CSP's car flags: 0x2 drops 0xc from mesh 0's collide bits; 0x200 (the mesh clamp
    /// failed) skips the mesh's track contact
    pub flags: u32,
    /// Car+0x3e68, and byte 1 of the object at `+0x28176b0` (false when there is none): with both, 0xc
    /// is added to mesh 0's collide bits
    pub flag_3e68: bool,
    pub rules: bool,
    /// the four tyres' loads (Car+0xea0 + 0x858 * wheel, TyreStatus load)
    pub loads: [f32; 4],
    /// the four tyres' height off the ground in cm (Tyre+0x5a2: 0..254, 255 nothing below), written
    /// by the record tyre step +0x6a0570 (+0x6a4468)
    pub gaps: [u8; 4],
    /// Car+0x3e2d, how long the car has been off its wheels
    pub counter: u8,
    /// the car record's +0x4dc: the body's up axis y (row 1 of the world matrix the record step
    /// +0x5897d0 keeps at +0x4c8); `None` without a record
    pub up: Option<f32>,
    /// `ENABLE_MESH_COLLIDER_SOONER` (qword 0x2803208 byte 2)
    pub sooner: bool,
    /// mesh 0's collide bits (slot +320, +0x9336b0; 0 without a mesh)
    pub collide: u32,
}

/// What the detour does, in its order.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Out {
    /// slot +304 (+0x933750): mesh 0's collide bits
    pub collide: Option<u32>,
    /// slot +296 (+0x933730): mesh 0 collides with the track (bit 1) with its contacts scaled by d²
    pub soft: Option<f32>,
    /// Car+0x3e2d
    pub counter: Option<u8>,
    /// slot +304 of the second interface (+0x933710): the body's grip bit (user byte +159 bit 0)
    pub unloaded: bool,
}

/// +0x58dc00 after the original.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub fn status(i: &In) -> Out {
    let mut out = Out::default();
    if i.flags & 2 != 0 {
        out.collide = Some(i.collide & !0xc);
    } else if i.flag_3e68 && i.rules {
        out.collide = Some(i.collide | 0xc);
    }
    // comiss 1e-4, load; ja: a NaN load is not unloaded
    let min = f32::from_bits(0x38d1_b717);
    out.unloaded = i.loads.iter().any(|&l| min > l);
    if !i.sooner || i.flags & 0x200 != 0 {
        return out;
    }
    let Some(up) = i.up else { return out };
    if out.unloaded {
        out.soft = Some(1.0);
        return out;
    }
    let [a, b, c, d] = i.gaps;
    let n = |k: u8| i.gaps.iter().filter(|&&g| g < k).count();
    let counter = i.counter as i32;
    let v = if n(3) >= 3 || ((a <= 10 || b <= 10) && (c <= 10 || d <= 10)) {
        if counter < 30 {
            0
        } else if n(3) >= 3 {
            counter - 3
        } else if n(5) >= 3 {
            counter - 1
        } else {
            counter
        }
    } else {
        counter + if i.gaps.iter().filter(|&&g| g > 30).count() >= 2 { 10 } else { 1 }
    };
    if v > 30 {
        let one = 1.0f32;
        let x1 = (up - f32::from_bits(0x3f33_3333)) * f32::from_bits(0xc055_5556);
        // comiss against 0 (a NaN takes the 0), then minss with 1
        let clamp = |x: f32| if x >= 0.0 { if x < one { x } else { one } } else { 0.0 };
        let x1 = clamp(x1);
        let x0 = clamp((v as f32 - 30.0) * f32::from_bits(0x3c36_0b61));
        out.soft = Some(if x1 > x0 { x1 } else { x0 }); // maxss
    }
    out.counter = Some(if v < 0 { 0 } else if v < 255 { v as u8 } else { 255 });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> In {
        In { loads: [3000.0; 4], gaps: [0; 4], up: Some(1.0), sooner: true, collide: 0x1e, ..Default::default() }
    }

    #[test]
    fn branches() {
        // upright and on the ground: the counter drops to 0, nothing else
        assert_eq!(status(&base()), Out { counter: Some(0), ..Default::default() });
        // a wheel without load: d = 1, the grip bit
        let i = In { loads: [3000.0, 0.0, 3000.0, 3000.0], ..base() };
        assert_eq!(status(&i), Out { soft: Some(1.0), unloaded: true, ..Default::default() });
        // all four wheels 2 m up: +10 a step; past 30, d = (c - 30) / 90
        let i = In { gaps: [200; 4], counter: 40, ..base() };
        assert_eq!(status(&i), Out { soft: Some((50.0 - 30.0) * f32::from_bits(0x3c36_0b61)), counter: Some(50), ..Default::default() });
        // tipped (up 0.4): the up term wins
        let i = In { gaps: [200; 4], counter: 30, up: Some(0.4), ..base() };
        assert_eq!(status(&i).soft, Some(((0.4f32 - f32::from_bits(0x3f33_3333)) * f32::from_bits(0xc055_5556)).min(1.0)));
        // three wheels back down: -3; clamped at 255
        assert_eq!(status(&In { counter: 40, ..base() }).counter, Some(37));
        assert_eq!(status(&In { gaps: [200; 4], counter: 250, ..base() }).counter, Some(255));
        // the flags: 0xc off, no track contact past the clamp failure
        let i = In { flags: 0x202, flag_3e68: true, rules: true, ..base() };
        assert_eq!(status(&i), Out { collide: Some(0x12), ..Default::default() });
        assert_eq!(status(&In { flag_3e68: true, rules: true, up: None, ..base() }), Out { collide: Some(0x1e), ..Default::default() });
    }
}
