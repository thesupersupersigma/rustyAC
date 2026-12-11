// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 30: dwrite.dll 4305's hook on acs Suspension::getHubWorldMatrix (+0x118a080,
//! installed by +0x288ea0 over slot +0x2820248). With the suspension's byte +0x36 at 1 and the car
//! (+0x58, its index +0x3e9c) found in the extension table with a +0x1b8 block, acs's original runs
//! with the static camber (+0x18) moved by the block's degrees at +0x1734 + 4·index (+0x1c8); the
//! camber is put back after.

/// The static camber acs's getHubWorldMatrix sees: `offset_deg` the block's value, None without one.
pub fn hub_camber(flag: u8, offset_deg: Option<f32>, static_camber: f32) -> f32 {
    match offset_deg {
        Some(d) if flag == 1 => d * f32::from_bits(0x3c8e_fa36) + static_camber,
        _ => static_camber,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_with_flag_and_block() {
        assert_eq!(hub_camber(1, Some(0.0), -0.02), -0.02);
        assert_eq!(hub_camber(0, Some(2.0), -0.02), -0.02);
        assert_eq!(hub_camber(1, None, -0.02), -0.02);
        assert!((hub_camber(1, Some(-1.0), 0.0) + 0.017_453).abs() < 1e-6);
    }
}
