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

/// +0x6adcc0, the TyreThermalModel::setTemperature hook (acs+0x284ef5, the blankets), its acs
/// half: mask 15 sets every patch's temperature (+0x18), else bits 0..2 set rows 0..2's first
/// twelve; true when the rest runs (mask 15 or bit 3): the core (+0x3c) and, with one CSP thermal
/// layer or more, every compound's thermal object of this wheel (its floats +0x28..+0x44 and
/// `fill_layers`).
pub fn set_patches(mask: u8, t: f32, patch_t: &mut [f32]) -> bool {
    if mask == 15 {
        patch_t.iter_mut().for_each(|x| *x = t);
        return true;
    }
    for row in 0..3 {
        if mask & (1 << row) != 0 {
            patch_t[12 * row..12 * row + 12].iter_mut().for_each(|x| *x = t);
        }
    }
    mask & 8 != 0
}

/// +0x8f15d0 on a CSP thermal object: when +0x258 is set, the first +0x1b4 - 1 grids of +0x1f8
/// (their entries' +0x18) get `a[stripe]` for stripe < +0x1bc, column < +0x1c0.
// shortcut: CSP reads its 3-float argument past the end with more than 3 stripes (none installed has), the port panics
pub fn fill_layers(active: bool, rows: i32, stripes: i32, columns: i32, a: &[f32; 3], grids: &mut [Vec<f32>]) {
    if !active {
        return;
    }
    for grid in grids.iter_mut().take((rows - 1).max(0) as usize) {
        for j in 0..stripes.max(0) as usize {
            for i in 0..columns.max(0) as usize {
                grid[i + j * columns as usize] = a[j];
            }
        }
    }
}

/// The wheel's CSP thermal object (csp::tyre_thermal) as +0x6ad790 reads it.
#[derive(Debug, Clone, Copy)]
pub struct ThermalObj<'a> {
    /// +0x28, +0x2c..+0x34, +0xd8..+0xe0
    pub core: f32,
    pub c: [f32; 3],
    pub w: [f32; 3],
    /// +0xcd, +0x258
    pub enabled: bool,
    pub active: bool,
    /// +0xe8 (the layers), +0xa8, +0x210 (by patch), +0x2c0 (by grid), +0x1b4
    pub layers: &'a [f32],
    pub blend: f32,
    pub surface: &'a [f32],
    pub depth: &'a [f32],
    pub rows: i32,
    /// +0x1f8: the grids' entries' +0x18
    pub grids: &'a [Vec<f32>],
}

/// The extension's thermal block (+0x210): +0x234, +0x238, the wheel's triples (+0x98) and sector
/// weights (+0xf8), and the wheel's object.
#[derive(Debug, Clone, Copy)]
pub struct ThermalExt<'a> {
    pub scale: f32,
    pub count: i32,
    pub triples: &'a [[i32; 3]],
    pub weights: &'a [f32],
    pub obj: ThermalObj<'a>,
}

/// +0x6ad790, CSP's practical temperature (the step hook's +0xc8): `ext` None without the
/// extension's thermal block; `cp` the getCurrentCPTemp hook's answer (`cp_temp` or acs's); None:
/// acs's original getPracticalTemp.
#[allow(clippy::too_many_arguments)]
pub fn practical(ext: Option<&ThermalExt>, wheel: u8, core: f32, elements: i32, stripes: i32, phase: f64, t: &[f32], cp: impl FnOnce() -> f32) -> Option<f32> {
    let Some(e) = ext else {
        return Some((cp() - core) * 0.25 + core);
    };
    if wheel >= 4 {
        return Some((cp() - core) * e.scale + core);
    }
    let o = &e.obj;
    if e.count == 1 {
        return Some((cp() - o.core) * e.scale + o.core);
    }
    if e.count < 4 {
        if e.count <= 0 {
            return None;
        }
        let [w0, w1, w2] = o.w;
        let base = (w1 * o.c[1] + w0 * o.c[0]) + w2 * o.c[2];
        let n = elements;
        let at = cvttsd2si32(phase * f64::from_bits(0x3fc4_5f30_6446_f9b4) * n as f64);
        let rem = at.wrapping_rem(n);
        let at = if rem < 0 { rem + n } else { rem };
        let patch = |row: i32| if stripes > row && at >= 0 && at < n { (at + row * n) as usize } else { 0 };
        let mix = (w1 * t[patch(1)] + w0 * t[patch(0)]) + w2 * t[patch(2)];
        return Some((mix - base) * e.scale + base);
    }
    if !o.enabled {
        return None;
    }
    let (mut sum, mut total) = (0.0f32, 0.0f32);
    for &[layer, sector, p] in e.triples {
        let w = e.weights[sector as usize] * o.layers[layer as u32 as usize];
        let mut x = t[p as usize];
        if o.active {
            x = o.blend * o.surface[p as usize] + (1.0 - o.blend) * x;
        }
        total += w;
        sum += x * w;
    }
    if o.active {
        total *= o.depth[0];
        sum *= o.depth[0];
        for r in 1..o.rows.max(1) as usize {
            for &[layer, sector, p] in e.triples {
                let w = e.weights[sector as usize] * o.layers[layer as u32 as usize] * o.depth[r];
                total += w;
                sum += w * o.grids[r - 1][p as usize];
            }
        }
    }
    Some(sum / total)
}

/// +0x6adb60, the TyreThermalModel::step hook, for a car with the extension (without one: acs's
/// step only): whether acs's step still runs (no thermal block or a count of 0) and the offset the
/// grip curve reads at (the wheel's thermal object +0x358, else 0). The hook then puts
/// `practical` at +0xc8 and `step_grip` at +0xc4.
pub fn step_plan(block: bool, count: i32, offset: f32) -> (bool, f32) {
    if block && count != 0 { (false, offset) } else { (true, 0.0) }
}

/// +0xc4: the curve at +0x40 (acs Curve::getValue through +0x5ad680) at the practical temperature
/// less the offset.
pub fn step_grip(practical: f32, offset: f32, references: &[f32], values: &[f32], tagged: Option<f32>) -> f32 {
    super::tyre_d::linear(references, values, tagged, practical - offset)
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

    #[test]
    fn set_patches_masks() {
        let mut t = vec![0.0; 36];
        assert!(!set_patches(2, 5.0, &mut t));
        assert_eq!(t.iter().filter(|&&x| x == 5.0).count(), 12);
        assert_eq!(t[12], 5.0);
        assert!(set_patches(15, 1.0, &mut t) && t.iter().all(|&x| x == 1.0));
        let mut g = vec![vec![0.0; 6], vec![0.0; 6]];
        fill_layers(true, 2, 3, 2, &[1.0, 2.0, 3.0], &mut g);
        assert_eq!((g[0].clone(), g[1][0]), (vec![1.0, 1.0, 2.0, 2.0, 3.0, 3.0], 0.0));
    }

    #[test]
    fn practical_branches() {
        assert_eq!(practical(None, 0, 20.0, 4, 3, 0.0, &[], || 40.0), Some(25.0));
        let g: Vec<Vec<f32>> = Vec::new();
        let obj = ThermalObj { core: 10.0, c: [0.0; 3], w: [1.0, 0.0, 0.0], enabled: true, active: false, layers: &[1.0], blend: 0.0, surface: &[], depth: &[], rows: 0, grids: &g };
        let mut e = ThermalExt { scale: 0.5, count: 1, triples: &[[0, 0, 1]], weights: &[2.0], obj };
        assert_eq!(practical(Some(&e), 0, 0.0, 4, 3, 0.0, &[], || 30.0), Some(20.0));
        e.count = 2; // sector 0 of row 0 is patch 0
        assert_eq!(practical(Some(&e), 0, 0.0, 4, 3, 0.0, &[8.0; 12], || 0.0), Some(4.0));
        e.count = 0;
        assert_eq!(practical(Some(&e), 0, 0.0, 4, 3, 0.0, &[], || 0.0), None);
        e.count = 4;
        assert_eq!(practical(Some(&e), 0, 0.0, 4, 3, 0.0, &[0.0, 7.0], || 0.0), Some(7.0));
    }
}
