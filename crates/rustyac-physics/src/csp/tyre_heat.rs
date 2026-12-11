// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 30: dwrite.dll 4305's TyreThermalModel::addThermalInput hook (+0x6ae380, its
//! body +0x6ae3f0), run for every car with an extension entry. Against acs's original
//! (tyre::thermal::add_thermal_input) it takes the road temperature from the model's own u16 at
//! +0xde when set (0..300 °C over 16 bits, -100 °C based) and else CSP's conditions (+0x2814e40,
//! +0x104), finds the sector on the ground with an int (not u64) cast and CSP's own 1/2π, and
//! falls back to the first patch where acs asserts.

use crate::car::performance_meter::cvttsd2si32;

/// The model's fields (+0 elements, +4 stripes, +0x20 phase, +0xcc the camber spread, +0xd0 the
/// car, +0xde the road code) and the three arguments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeatIn {
    pub elements: i32,
    pub stripes: i32,
    pub phase: f64,
    pub spread_k: f32,
    pub car: bool,
    pub road_code: u16,
    /// CSP's conditions road temperature (+0x2814e40 → +0x104)
    pub road: f32,
    pub xpos: f32,
    pub pressure: f32,
    pub temp: f32,
}

/// +0x6ae3f0: adds to the patches' input (patch +0x1c, `inputs[k]` for patch k).
pub fn add_thermal_input(i: &HeatIn, inputs: &mut [f32]) {
    let road = match (i.car, i.road_code) {
        (false, _) => 26.0,
        (true, 0) => i.road,
        (true, c) => c as i32 as f32 * f32::from_bits(0x3b96_012c) - 100.0,
    };
    let n = i.elements;
    let at = cvttsd2si32(i.phase * f64::from_bits(0x3fc4_5f30_6446_f9b4) * n as f64);
    let rem = at.wrapping_rem(n);
    let at = if rem < 0 { rem + n } else { rem };
    let spread = i.xpos * i.spread_k;
    let spread = if spread >= -1.0 { if spread < 1.0 { spread } else { 1.0 } } else { -1.0 };
    let edge = i.pressure * 0.1;
    let half = edge * 0.5;
    let gain = (1.0 - i.pressure * 0.5) * (road + i.temp);
    let patch = |row: i32| if i.stripes > row && at >= 0 && at < n { (at + row * n) as usize } else { 0 };
    inputs[patch(0)] += ((spread + 1.0) - half) * gain;
    inputs[patch(1)] += (edge + 1.0) * gain;
    inputs[patch(2)] += ((1.0 - spread) - half) * gain;
}

/// +0x6ad300, the TyreThermalModel::getCurrentCPTemp hook: with more than three CSP thermal
/// layers (extension +0x210, its +0x238) and the wheel's sector triples (csp::tyre_sectors, its
/// +0x98 + 24·wheel) the patch temperatures (+0x18) weighted by sector share (+0xf8 + 24·wheel)
/// times layer (the wheel's csp::tyre_thermal object, +0xe8); None: acs's original.
pub fn cp_temp(layer_count: i32, triples: &[[i32; 3]], weights: &[f32], layers: &[f32], t: &[f32]) -> Option<f32> {
    if layer_count <= 3 || triples.is_empty() {
        return None;
    }
    let (mut sum, mut total) = (0.0f32, 0.0f32);
    for &[layer, sector, patch] in triples {
        let w = weights[sector as usize] * layers[layer as u32 as usize];
        total += w;
        sum += w * t[patch as usize];
    }
    Some(sum / total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_and_fallback() {
        let mut i = HeatIn { elements: 4, stripes: 3, phase: 7.0, spread_k: 2.0, car: true, road_code: 0, road: 30.0, xpos: 0.1, pressure: 0.2, temp: 5.0 };
        let mut v = vec![0.0; 12];
        add_thermal_input(&i, &mut v);
        // 7·1/2π·4 = 4.456 → 4 % 4 = 0; each row's patch 0
        assert!(v[0] > 0.0 && v[4] > 0.0 && v[8] > 0.0 && v.iter().filter(|&&x| x != 0.0).count() == 3);
        i.stripes = 1;
        let mut v = vec![0.0; 4];
        add_thermal_input(&i, &mut v);
        assert_eq!(v.iter().filter(|&&x| x != 0.0).count(), 1); // rows 1 and 2 fall back to patch 0
        i.car = false;
        let mut w = vec![0.0; 4];
        add_thermal_input(&i, &mut w);
        assert!(w[0] < v[0]); // 26 °C without a car, not 30
    }

    #[test]
    fn cp_temp_weights() {
        let tr = [[0, 1, 1], [1, 1, 3]];
        assert_eq!(cp_temp(3, &tr, &[0.0, 1.0], &[1.0, 1.0], &[0.0; 4]), None);
        assert_eq!(cp_temp(4, &tr, &[0.0, 1.0], &[1.0, 3.0], &[0.0, 10.0, 0.0, 30.0]), Some(25.0));
    }
}
