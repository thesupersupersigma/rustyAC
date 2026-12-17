// SPDX-License-Identifier: GPL-3.0-or-later

//! C5l Resume 45 (stage B2): CSP's surface table (+0x28173a0, 48 bytes an entry, count +0x2817398),
//! built where acs's `SurfacesManager::loadSurfaceDefinitions` reads a surfaces.ini (CSP's hook
//! +0x1189620): each `[SURFACE...]` section whose `KEY` is in acs's map gets the next index (its
//! `SurfaceDef` +124) and an entry from +0x6efcc0 / +0x6edd00. The tyre's cast reads entry bytes 14,
//! 15, 17, 18 and +8 (`tyre_cast::Surface`), the end the rest.

use super::inipp::Sections;
use super::tyre_ext::{float, int, values};
use crate::track::surfaces::{SurfaceType, SurfacesManager};
use std::collections::BTreeMap;
use std::path::Path;

pub type Entry = [u8; 48];

/// The table, each surface's index and CSP's registry of `KEY`s (+0x2817390, 80 bytes an item:
/// entry word 12 is a `KEY`'s place in it).
#[derive(Default)]
pub struct Table {
    pub entries: Vec<Entry>,
    /// `KEY` -> its `SurfaceDef` +124 (the last index given)
    pub index: BTreeMap<String, u32>,
    keys: Vec<String>,
}

fn put(e: &mut Entry, at: usize, v: f32) {
    e[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
fn get(e: &Entry, at: usize) -> f32 {
    f32::from_le_bytes(e[at..at + 4].try_into().unwrap())
}

/// An entry with +0x6efcc0's first stores (`type` at 16, the registry word at 12 still 0xffff).
fn blank(fx: [f32; 7]) -> Entry {
    let mut e = [0u8; 48];
    put(&mut e, 4, 1.0);
    put(&mut e, 8, 0.5);
    e[12..16].copy_from_slice(&0x05ff_ffffu32.to_le_bytes());
    for (k, v) in fx.into_iter().enumerate() {
        put(&mut e, 20 + 4 * k, v);
    }
    e
}

/// +0x6edbd0: `_EXT_SURFACE_TYPE`'s name.
fn kind(name: &[u8]) -> u8 {
    match name {
        b"EXTRATURF" => 1,
        b"GRASS" => 2,
        b"GRAVEL" => 3,
        b"KERB" => 4,
        b"OLD" => 5,
        b"SAND" => 6,
        b"ICE" => 7,
        b"SNOW" => 8,
        _ => 0,
    }
}

/// +0x6efcc0's last test: the sound's name (`_wcsnicmp` over each name's length).
fn kind_of_wav(wav: &str) -> u8 {
    let is = |n: &str| wav.len() >= n.len() && wav.as_bytes()[..n.len()].eq_ignore_ascii_case(n.as_bytes());
    match () {
        _ if is("extraturf.wav") => 1,
        _ if is("grass.wav") => 2,
        _ if is("gravel.wav") || is("dirt.wav") || is("dirt_min.wav") => 3,
        _ if is("kerb.wav") || is("bodywork.wav") => 4,
        _ if is("old.wav") => 5,
        _ if is("sand.wav") => 6,
        _ => 0,
    }
}

/// A track mesh's acs `SurfaceDef` (200 bytes) as CSP's tyre code reads it: acs's members (the
/// layout of `CarPhysicsState`'s copies, `wavString` in UTF-16) and at +124 its table index, which
/// CSP's hook writes over the name's last two characters.
pub fn def_image(s: &crate::track::TrackSurface, index: u32) -> [u8; 200] {
    let mut b = [0u8; 200];
    for (k, c) in s.wav.encode_utf16().take(64).enumerate() {
        b[2 * k..2 * k + 2].copy_from_slice(&c.to_le_bytes());
    }
    let d = &s.surface_def;
    let floats = [(0x80, d.wav_pitch_speed), (0x90, d.grip_mod), (0x98, d.dirt_additive_k), (0xa4, d.black_flag_time), (0xa8, d.sin_height), (0xac, d.sin_length), (0xb4, d.damping), (0xb8, d.granularity), (0xbc, d.vibration_gain), (0xc0, d.vibration_length)];
    for (at, v) in floats {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    // +0xc4 (`userPointer`) stays 0: the game's is the drawn mesh, which a physics-only track has not
    for (at, v) in [(0x94, d.sector_id as u32), (0x9c, d.collision_category), (124, index)] {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    (b[0xa0], b[0xb0]) = (d.is_valid_track as u8, d.is_pitlane as u8);
    b
}

impl Table {
    /// +0x1189620 around acs's read of one file: before it, a map of `WALL` alone gives `WALL` the
    /// next index and its fixed entry (type 9); after it, the file's sections as CSP reads them
    /// (`ini`). `winter`: CSP's byte +0x27f9193 (grass is snow, tarmac and turf ice).
    pub fn load(&mut self, manager: &mut SurfacesManager, path: &Path, ini: &Sections, winter: bool) -> Result<(), String> {
        if manager.surfaces.len() == 1 {
            if let Some(wall) = manager.surfaces.keys().next().filter(|k| *k == "WALL").cloned() {
                let mut e = blank([0.8, 0.15, 0.01, 0.05, 0.001, 0.6, 1.0]);
                e[12..14].copy_from_slice(&0xfffeu16.to_le_bytes());
                e[16] = 9;
                self.push(wall, e);
            }
        }
        manager.load_surface_definitions(path)?;
        // shortcut: the section list is CSP's prefix match in file order; the registry's per-track
        // patches (+0x6ee8e0, surfaces_fx.ini ALTER_SPECIAL_SURFACES) are not ported: a track that has
        // one logs "[SFX] Found surface type patch", upgrade when one is driven
        for (name, _) in ini.iter().filter(|(n, _)| n.starts_with(b"SURFACE")) {
            let section = String::from_utf8_lossy(name).into_owned();
            let key = values(ini, &section, "KEY").and_then(|v| v.first()).map(|v| String::from_utf8_lossy(v).into_owned()).unwrap_or_default();
            if let Some(surface) = manager.surfaces.get_mut(&key) {
                let e = self.entry(surface, ini, &section, &key, winter);
                self.push(key, e);
            }
        }
        Ok(())
    }

    fn push(&mut self, key: String, e: Entry) {
        self.index.insert(key, self.entries.len() as u32);
        self.entries.push(e);
    }

    /// +0x6efcc0 then +0x6edd00: one section's entry (ice and snow also set the surface's grip 1 and
    /// dirt 0).
    fn entry(&mut self, surface: &mut SurfaceType, ini: &Sections, section: &str, key: &str, winter: bool) -> Entry {
        let mut e = blank([0.8, 0.15, 0.01, 0.05, 0.001, 0.6, 1.0]);
        let place = self.keys.iter().position(|k| k == key).unwrap_or_else(|| {
            self.keys.push(key.to_string());
            self.keys.len() - 1
        });
        e[12..14].copy_from_slice(&(place as u16).to_le_bytes());
        match values(ini, section, "_EXT_SURFACE_TYPE") {
            Some(v) => {
                e[16] = kind(v.first().map_or(&[][..], |t| t.as_slice()));
                e[19] = 1;
            }
            None => e[16] = kind_of_wav(&surface.wav),
        }
        if winter {
            e[16] = match e[16] {
                0 | 1 => 7,
                2 => 8,
                t => t,
            };
        }
        let t = e[16];
        let modifier = match values(ini, section, "_EXT_SURFACE_TYPE_MODIFIER").and_then(|v| v.first()).map(|v| v.as_slice()) {
            Some(b"LOOSE") => 1,
            Some(b"FIRM") => 2,
            _ => 0,
        };
        // +0x6edd00: the force and damping defaults by type and modifier
        let fx: [f32; 6] = match (t, modifier) {
            (6, m) => [[0.7, 0.6, 0.75][m], [0.1, 0.05, 0.1][m], 0.5, 0.8, 0.003, 0.2],
            (2, m) => [[0.85, 0.8, 0.9][m], [0.2, 0.15, 0.2][m], 0.15, 0.2, 0.001, 0.6],
            (_, m) => [[0.8, 0.7, 0.9][m], [0.1, 0.05, 0.15][m], 0.01, 0.05, 0.001, 0.6],
        };
        for (k, v) in fx.into_iter().enumerate() {
            put(&mut e, 20 + 4 * k, v);
        }
        if t == 7 || t == 8 {
            surface.def.dirt_additive_k = 0.0;
            surface.def.grip_mod = 1.0;
            put(&mut e, 4, 0.005);
        }
        put(&mut e, 44, if t == 8 { 20.0 } else { 1.0 });
        let read = |e: &mut Entry, k: &str, at: usize| {
            let v = float(ini, section, k, get(e, at));
            put(e, at, v);
        };
        read(&mut e, "_EXT_ABRASION", 0);
        read(&mut e, "_EXT_WEAR_MULT", 4);
        if let Some(v) = values(ini, section, "_EXT_PERLIN_NOISE") {
            e[14] = if v.first().is_some_and(|t| t == b"SIMPLEX") { 2 } else { super::inipp::truthy(v.first()) as u8 };
            if values(ini, section, "_EXT_PERLIN_OCTAVES").is_some() {
                e[15] = int(ini, section, "_EXT_PERLIN_OCTAVES", 0).clamp(1, 10) as u8;
            }
            read(&mut e, "_EXT_PERLIN_PERSISTENCE", 8);
        }
        for (k, at) in [("_SFX_BASE_FORCE_K", 20), ("_SFX_REDUCE_FORCE_K", 24), ("_SFX_DAMPING_MIN", 28), ("_SFX_DAMPING_MAX", 32), ("_SFX_DAMPING_SPEED", 36), ("_SFX_DAMPING_ANGLE_MULT", 40), ("_SFX_DAMP_SURFACE_K", 44)] {
            read(&mut e, k, at);
        }
        // the clamps (a NaN fails each `>=` and takes the low end)
        let unit = |x: f32| if x >= 0.0 { x.min(1.0) } else { 0.0 };
        let base = unit(get(&e, 20));
        put(&mut e, 20, base);
        let reduce = get(&e, 24);
        put(&mut e, 24, if reduce >= 0.0 { base.min(reduce) } else { 0.0 });
        let min = get(&e, 28).max(0.0);
        put(&mut e, 28, min);
        let (max, speed, angle) = (min.max(get(&e, 32)), unit(get(&e, 36)), unit(get(&e, 40)));
        put(&mut e, 32, max);
        put(&mut e, 36, speed);
        put(&mut e, 40, angle);
        let k = get(&e, 44);
        put(&mut e, 44, if k >= 1.0 { k.min(20.0) } else { 1.0 });
        // bytes 17 (loose) and 18 (sinks): from the surface's dirt and grip
        let (dirt, grip) = (surface.def.dirt_additive_k, surface.def.grip_mod);
        let loose = dirt >= 0.7 || (dirt >= 0.3 && (t == 3 || t == 6 || grip < 0.9));
        e[17] = loose as u8;
        e[18] = (loose || (e[19] != 0 && (t == 3 || t == 6))) as u8;
        if e[18] != 0 && (t == 0 || t == 5) {
            e[16] = 3;
        }
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_by_kind_and_keys() {
        let mut m = SurfacesManager::with_wall();
        let mut t = Table::default();
        let dir = std::env::temp_dir().join(format!("rustyac_csp_surfaces_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("surfaces.ini");
        let text = "[SURFACE_0]\nKEY=ROAD\nFRICTION=0.98\nDIRT_ADDITIVE=0\nWAV=\n\n[SURFACE_1]\nKEY=GRASS\nFRICTION=0.6\nDIRT_ADDITIVE=1\nWAV=grass.wav\n\n[SURFACE_2]\nKEY=SNOWY\nFRICTION=0.5\nDIRT_ADDITIVE=0.5\nWAV=\n_EXT_SURFACE_TYPE=SNOW\n_EXT_PERLIN_NOISE=SIMPLEX\n_EXT_PERLIN_OCTAVES=12\n_SFX_BASE_FORCE_K=2\n";
        std::fs::write(&path, text).unwrap();
        t.load(&mut m, &path, &super::super::inipp::parse(text.as_bytes()), false).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!((t.entries.len(), t.index["WALL"], t.index["ROAD"], t.index["SNOWY"]), (4, 0, 1, 3));
        let [wall, road, grass, snow] = [0, 1, 2, 3].map(|k| t.entries[k]);
        assert_eq!((wall[12], wall[13], wall[14], wall[15], wall[16]), (0xfe, 0xff, 0xff, 5, 9));
        assert_eq!((road[12], road[16], road[17], road[18]), (0, 0, 0, 0));
        // grass: dirt 1 is loose and sinks; type 2 keeps its type
        assert_eq!((grass[12], grass[16], grass[17], grass[18], get(&grass, 20)), (1, 2, 1, 1, 0.85));
        // snow: grip 1 dirt 0 on the surface, wear 0.005, simplex noise, octaves up to 10, force clamped to 1
        assert_eq!((snow[14], snow[15], snow[16], snow[19], get(&snow, 4), get(&snow, 20), get(&snow, 44)), (2, 10, 8, 1, 0.005, 1.0, 20.0));
        assert_eq!((m.surfaces["SNOWY"].def.grip_mod, m.surfaces["SNOWY"].def.dirt_additive_k), (1.0, 0.0));
    }
}
