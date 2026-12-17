// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 33: CSP's per-car record `e` (0x6f0 bytes, +0xf2f660 by the car's index; the
//! tyre step's r12) as its constructor +0x7eb2a0 and loader +0x7edca0 leave it, and the driver's
//! [`Images`]: the record, the extension object (e+0x210) and its compound entries on a
//! [`Heap`], the pointers between them stored in the images as CSP stores them.
//!
//! The record's fields the port fills: the constructor's constants, +0xb0 (its third argument,
//! the extension's no-CP-flex switch) and the tyre keys of tyres.ini [_EXTENSION] (+0xbc..+0xe4).
//! Left zero: the car-file cache (+0x28..+0xb0, strings and maps), the drivetrain / engine keys
//! (+0xb5 CLUTCH_LUT, +0xb7 FIX_STRUT_FFB, +0xb8 FIX_PROGRESSIVE_RATE, +0xb9 DEBUG_MODE, +0xbb
//! AWD2_INVERTED, +0xf0.., +0x108..+0x130, +0x154..+0x174), the pointers +0x178.. and the state
//! the step writes before it reads (+0x418..+0x478, +0x488..+0x514, +0x6d0 / +0x6d8): no piece of
//! the tyre step reads them first ([`SET`] lists what is filled). +0x6cf is the engine has a turbo (+0x7ef3a0, from the car's
//! drivetrain engine `turbos`, car+0x548): CSP's engine air (+0x67e0d0) reads it.

use super::heap::{Heap, Mem};
use super::inipp::Sections;
use super::tyre_compound::Compound;
use super::tyre_ext::{float, text, values, Extended};

pub const SIZE: usize = 0x6f0;

/// The byte ranges [`image`] fills, as (start, length). C5l Resume 45: +0xc4 and the constructor's
/// zeros the step reads: +0xb4 (the loader writes only +0xb5..+0xb7), the filter +0x1f8, +0x250 / +0x258 /
/// +0x268, +0x300, the wheels' mix slots and lists +0x338..+0x418 (empty), +0x478..+0x488.
pub const SET: [(usize, usize); 16] = [
    (0xb0, 4), (0xb4, 1), (0xb6, 1), (0xbc, 0xc), (0xc8, 0x20), (0x134, 0x20), (0x1f8, 8), (0x250, 0x10), (0x268, 8), (0x300, 8),
    (0x338, 0xe0), (0x478, 0x10), (0x674, 4), (0x6c4, 8), (0x6cf, 1), (0x6dc, 0x14),
];

/// Record e as +0x7eb2a0 makes it: `flag` its third argument (+0xb0), `rain` +0x7edca0's +0xb6
/// (false only offline with assists.ini [?] _EXT_RAIN_PHYSICS off), `susp` for [FRONT] / [REAR]
/// EXT_DAMAGE_THRESHOLD / EXT_DAMAGE_GAIN (+0x134..+0x140), `turbo` engine.ini has a [TURBO_0] (+0x6cf).
pub fn image(tyres: &Sections, susp: &Sections, flag: u32, rain: bool, turbo: bool) -> Vec<u8> {
    let mut b = vec![0u8; SIZE];
    let mut put = |at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    let max = f32::MAX.to_bits();
    put(0xb0, flag);
    put(0xb4, 0xff00_0000 | u32::from(rain) << 16);
    // the BLOW_* keys: a value 0 or below (or none) is FLT_MAX
    let blow = |key: &str| Some(float(tyres, "_EXTENSION", key, 0.0)).filter(|v| *v > 0.0).map_or(max, f32::to_bits);
    put(0xbc, blow("BLOW_WORN_TYRES"));
    put(0xc0, blow("BLOW_DRIVEN_TYRES"));
    // CSP's TyreThermalModel::reset hook (+0x6ae230), run by acs's reset of the car before its first step
    put(0xc4, 1f32.to_bits());
    put(0xc8, blow("BLOW_TYRES_WITH_SUSPENSION_DAMAGE"));
    put(0xd0, max);
    put(0xd4, max);
    for (at, key, default) in [(0xd8, "RIM_FRICTION_X", 200.0), (0xdc, "RIM_FRICTION_Z", 100.0), (0xe0, "RIM_SPRING_RATE", 8e6), (0xe4, "RIM_DAMPING_RATE", 80000.0)] {
        put(at, float(tyres, "_EXTENSION", key, default).to_bits());
    }
    for (at, section) in [(0x134, "FRONT"), (0x13c, "REAR")] {
        // no key: FLT_MAX; a key without a value: 0
        put(at, values(susp, section, "EXT_DAMAGE_THRESHOLD").map_or(max, |v| (super::parse_float(text(v), 0.0) as f32).to_bits()));
        put(at + 4, float(susp, section, "EXT_DAMAGE_GAIN", 0.0).to_bits());
    }
    for at in (0x144..=0x150).step_by(4) {
        put(at, max);
    }
    put(0x674, u32::MAX);
    put(0x6c4, 0.1f32.to_bits());
    put(0x6c8, max);
    for at in (0x6dc..=0x6e8).step_by(4) {
        put(at, 1f32.to_bits());
    }
    put(0x6ec, 0.003f32.to_bits());
    b[0x6cf] = u8::from(turbo);
    b
}

/// One car's images on the driver's heap.
#[derive(Debug, Clone, Copy)]
pub struct Images {
    /// record e
    pub e: usize,
    /// the extension object (e+0x210)
    pub obj: usize,
    /// the compound entries (o+8 .. o+0x10), 0x5f8 bytes each
    pub entries: usize,
}

/// Puts a car's images on `heap`: the record, the extension object (`Extended::csp_bytes`, the
/// compound count at +0x240) and the entries (`Compound::bytes`, vectors and their elements, each
/// wheel's THERMAL_MODEL object at +0xe8), the object's +0x20 at the first entry. The axle tables
/// (o+0x760) are the driver's: CSP builds them on the car's first step (`tyre_grid::table`).
/// Only proven bytes count as written ([`SET`], the object less [`Extended::unbuilt`], the
/// entries less their padding), so a reader of any other field fails on the heap's guard.
pub fn build(heap: &mut Heap, record: &[u8], extended: &Extended, compounds: &[Compound]) -> Images {
    let e = heap.alloc(SIZE);
    for (at, n) in SET {
        heap.write(e + at, &record[at..at + n]);
    }
    let mut obj_bytes = extended.csp_bytes();
    obj_bytes[0x240..0x244].copy_from_slice(&(compounds.len() as u32).to_le_bytes());
    let obj = heap.alloc(obj_bytes.len());
    heap.write(obj, &obj_bytes);
    for (at, n) in Extended::unbuilt() {
        heap.forget(obj + at, n);
    }
    // o+0 is the record (+0x8bc070 is called with e)
    heap.set_ptr(obj, e);
    heap.set_ptr(e + 0x210, obj);
    let entries = heap.alloc((0x5f8 * compounds.len()).max(1));
    for (k, c) in compounds.iter().enumerate() {
        let at = entries + 0x5f8 * k;
        heap.write(at, &c.bytes);
        heap.forget(at + 0x5f4, 4);
        for (slot, data) in &c.vectors {
            vector(heap, at + slot, data);
        }
        for (w, t) in c.thermal.iter().enumerate() {
            let th = heap.alloc(t.bytes.len());
            heap.write(th, &t.bytes);
            for (slot, data) in &t.vectors {
                vector(heap, th + slot, data);
            }
            // the custom array at +0xe8 (its length and capacity are in the bytes)
            let layers: Vec<u8> = t.layers.iter().flat_map(|v| v.to_le_bytes()).collect();
            let array = heap.alloc(layers.len());
            heap.write(array, &layers);
            heap.set_ptr(th + 0xe8, array);
            heap.set_ptr(at + 0xe8 + 8 * w, th);
        }
    }
    let end = entries + 0x5f8 * compounds.len();
    heap.set_ptr(obj + 8, entries);
    heap.set_ptr(obj + 0x10, end);
    heap.set_ptr(obj + 0x18, end);
    heap.set_ptr(obj + 0x20, entries);
    Images { e, obj, entries }
}

/// What the step reads of the acs `Car` (e+0x318, every Tyre's +0x640; names from acs's PDB), its
/// PhysicsEngine (car+0x138) and CSP's CarAvatar (e+0x320), from rustyAC's car each step.
#[derive(Debug, Clone, Copy, Default)]
pub struct CarFields {
    /// +0x3d10 `torqueModeEx`, +0x3d94 `sleepingFrames`, +0x3e28 `framesToSleep`
    pub torque_mode_ex: i32,
    pub sleeping_frames: i32,
    pub frames_to_sleep: i32,
    /// +0x3e34 `lastSteerPosition`, +0x3e90 `valueCache.speed`, +0x3e9c CSP's car index
    pub last_steer_position: f32,
    pub speed: f32,
    pub index: i32,
    /// +0x3238, the car's id: its place in CSP's lists of water trails and held rays
    pub id: u32,
    /// PhysicsEngine +0xb8 `allowTyreBlankets`, +0x100 the air's temperature
    pub allow_tyre_blankets: bool,
    pub air_temperature: f32,
}

/// The car's blocks: the Car (its four Tyres at +0xb28 + 0x858·wheel), the PhysicsEngine, the avatar.
#[derive(Debug, Clone, Copy)]
pub struct CarImages {
    pub car: usize,
    pub physics: usize,
    pub avatar: usize,
}

impl CarImages {
    /// The Tyre of `wheel` inside the car.
    pub fn tyre(&self, wheel: usize) -> usize {
        self.car + 0xb28 + 0x858 * wheel
    }
}

/// Puts the car's blocks on `heap` and links them to record e (+0x318, +0x320; +0x308 / +0x310 null)
/// and each Tyre (+0x640). The Tyres' own bytes are the driver's (`tyre_image::put`).
pub fn car_images(heap: &mut Heap, e: usize) -> CarImages {
    let (car, physics, avatar) = (heap.alloc(0x3ea0), heap.alloc(0x108), heap.alloc(0x12a8));
    let c = CarImages { car, physics, avatar };
    link_car(heap, e, &c);
    tyre_init(heap, &c);
    c
}

/// CSP's hook on acs's Tyre init (+0x69de90): each Tyre's +0x54 (its water), +0x419 (2 bytes),
/// +0x53c, +0x5a2 (1 byte), +0x5a4 (its flags), +0x62c zero, once when the car loads. acs's own
/// pointers there (+0x5a8 `rayCollisionProvider`, +0x620 `rayCaster`) are the caller's.
pub fn tyre_init(heap: &mut Heap, c: &CarImages) {
    for w in 0..4 {
        for (at, n) in [(0x54, 4), (0x419, 2), (0x53c, 4), (0x5a2, 1), (0x5a4, 4), (0x62c, 4)] {
            heap.write(c.tyre(w) + at, &[0; 4][..n]);
        }
    }
}

/// [`car_images`]'s links, for blocks placed elsewhere (csp_oracle's at the game's own addresses).
pub fn link_car(heap: &mut Heap, e: usize, c: &CarImages) {
    let (car, avatar) = (c.car, c.avatar);
    heap.set_ptr(car + 0x138, c.physics);
    for w in 0..4 {
        heap.set_ptr(c.tyre(w) + 0x640, car);
        // the thermal model's car (Tyre+0x420+0xd0): addThermalInput takes the road's temperature only with one
        heap.set_ptr(c.tyre(w) + 0x4f0, car);
    }
    for (at, p) in [(0x308, 0), (0x310, 0), (0x318, car), (0x320, avatar)] {
        heap.set_ptr(e + at, p);
    }
}

/// The car's fields for this step; `state` the car's `CarPhysicsState::to_game_bytes` (the avatar
/// holds it at +0x268: +0xd94 its tyre wear, +0xa60 its suspension damage, per wheel).
pub fn put_car(heap: &mut Heap, c: &CarImages, f: &CarFields, state: &[u8]) {
    for (at, v) in [(0x3d10, f.torque_mode_ex as u32), (0x3d94, f.sleeping_frames as u32), (0x3e28, f.frames_to_sleep as u32), (0x3e9c, f.index as u32), (0x3238, f.id)] {
        heap.set_u32(c.car + at, v);
    }
    heap.set_f32(c.car + 0x3e34, f.last_steer_position);
    heap.set_f32(c.car + 0x3e90, f.speed);
    heap.write(c.physics + 0xb8, &[f.allow_tyre_blankets as u8]);
    heap.set_f32(c.physics + 0x100, f.air_temperature);
    heap.write(c.avatar + 0x268, state);
}

/// CSP's car step hook (+0x58b790, 0x18058bd0c): the object's step count (+0x2040, 8 bytes) goes up
/// once a car step, after its tyres (`tyre_contact` reads its low 7 bits).
pub fn count_step(heap: &mut Heap, obj: usize) {
    let n = heap.u64(obj + 0x2040) + 1;
    heap.write(obj + 0x2040, &n.to_le_bytes());
}

/// CSP's `Drivetrain::step` hook (+0x5ade80, after acs's step): each Tyre's `status.feedback_torque`
/// (+0x334) into the object's +0x490 + 4·wheel, which the next step's tyres read.
pub fn drivetrain_copy(heap: &mut Heap, obj: usize, c: &CarImages) {
    for w in 0..4 {
        let v = heap.f32(c.tyre(w) + 0x334);
        heap.set_f32(obj + 0x490 + 4 * w, v);
    }
}

/// A `std::vector`'s three pointers at `slot` over a new block holding `data`.
fn vector(heap: &mut Heap, slot: usize, data: &[u8]) {
    let b = heap.alloc(data.len().max(1));
    heap.write(b, data);
    for (k, p) in [b, b + data.len(), b + data.len()].into_iter().enumerate() {
        heap.set_ptr(slot + 8 * k, p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csp::heap::Mem;

    #[test]
    fn record_defaults_and_links() {
        let none = Sections::default();
        let r = image(&none, &none, 1, true, true);
        let u = |at: usize| u32::from_le_bytes(r[at..at + 4].try_into().unwrap());
        assert_eq!((u(0xb0), u(0xb4), u(0xbc), u(0xd8), u(0xe4), u(0x6ec)), (1, 0xff01_0000, 0x7f7f_ffff, 200f32.to_bits(), 80000f32.to_bits(), 0x3b44_9ba6));
        assert_eq!(r[0x6cf], 1);
        let mut heap = Heap::default();
        let ext = Extended::load(&none, &none, false, false);
        let i = build(&mut heap, &r, &ext, &[]);
        // tyre_frame's [o]+0xb6 is the record's rain byte; the car pointer e+0x318 is not built
        assert_eq!((heap.ptr(i.e + 0x210), heap.u8(heap.ptr(i.obj) + 0xb6)), (i.obj, 1));
        assert!(std::panic::catch_unwind(|| heap.ptr(i.e + 0x318)).is_err());
        assert_eq!((heap.ptr(i.obj + 8), heap.ptr(i.obj + 0x10), heap.u32(i.obj + 0x240)), (i.entries, i.entries, 0));
        // the car's blocks: the step's reads of the car, the PhysicsEngine and the avatar's state
        let c = car_images(&mut heap, i.e);
        let mut state = crate::car_physics_state::CarPhysicsState::default();
        state.wear[1] = 99.5;
        state.sus_damage[3] = 0.25;
        put_car(&mut heap, &c, &CarFields { speed: 12.0, index: 3, air_temperature: 26.0, ..CarFields::default() }, &state.to_game_bytes());
        let car = heap.ptr(c.tyre(2) + 0x640);
        assert_eq!((car, heap.ptr(i.e + 0x318), heap.f32(car + 0x3e90), heap.i32(car + 0x3e9c)), (c.car, c.car, 12.0, 3));
        assert_eq!((heap.f32(heap.ptr(car + 0x138) + 0x100), heap.u8(c.physics + 0xb8), heap.ptr(i.e + 0x308)), (26.0, 0, 0));
        let avatar = heap.ptr(i.e + 0x320);
        assert_eq!((heap.f32(avatar + 0xd94 + 4), heap.f32(avatar + 0xa60 + 12)), (99.5, 0.25));
        // the Tyre's bytes are not the builder's
        assert!(std::panic::catch_unwind(|| heap.f32(c.tyre(0) + 0x10)).is_err());
        // the hooks outside the pieces: the step count and the drivetrain's copy of the feedback torques
        heap.write(i.obj + 0x2040, &[0; 8]);
        count_step(&mut heap, i.obj);
        count_step(&mut heap, i.obj);
        for w in 0..4 {
            heap.set_f32(c.tyre(w) + 0x334, w as f32 - 1.5);
        }
        drivetrain_copy(&mut heap, i.obj, &c);
        assert_eq!((heap.u64(i.obj + 0x2040), heap.f32(i.obj + 0x490), heap.f32(i.obj + 0x49c)), (2, -1.5, 1.5));
    }
}
