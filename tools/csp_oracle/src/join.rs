// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 36: break kind `&`, the tyre step's driver (`csp::tyre_driver`) joined piece by
//! piece. At +0x6a05f0 (r15 the Tyre, dt at rsp+0x60) the oracle copies the game's car (its four
//! Tyres inside), record e, its object, the compound entries and their THERMAL_MODEL objects, the
//! filter and the PhysicsEngine onto a `Heap` at their own addresses; at the end break (`END`) of
//! piece `CSP_ORACLE_JOIN` (default 2) it runs the driver's pieces 1..= that one on the copy (with the
//! hub matrix acs gave the frame, rbp+0x5e0) and compares the driver's locals with the game's stack
//! and every copied byte with the game's memory, bit for bit.
//!
//! Resume 37: the car, its PhysicsEngine and the avatar are not the game's bytes but the builder's
//! (`record::link_car` / `put_car` from the car's fields and state, at the game's addresses, only the
//! four Tyres copied in), compared once with the game's (`BUILT`); the strict guard proves they hold
//! every byte the pieces read. `CSP_ORACLE_JOIN_SKIP=1` leaves piece `CSP_ORACLE_JOIN` out (the
//! driver stops one piece short) for the negative check: the steps the comparison then catches.
//!
//! Resume 38, piece 5: the vectors the step grows (the rays e+0x358, the answers e+0x398, the relax
//! entries o+0x2080), the axle rows and the held lists are on the heap too. A block the driver made
//! has its own address: [`follow`] compares what both pointers hold, then takes the game's. Checks
//! before CSP's Embree scene is built are left out (its rays are ODE's then).
//! `CSP_ORACLE_JOIN_FORCE=1` makes the step grow, refill, move and shrink them, and takes the process
//! piece's branches (see [`force`]);
//! `CSP_ORACLE_JOIN_HYST=<m>` with a break at +0x6a27f2 sets the cast's hysteresis.
//!
//! Resume 39, pieces 7 and 8: `CSP_ORACLE_JOIN_PATH=1` with a break at +0x6a0e78 (acs has filled the
//! hub's matrix) takes the paths no car does, see [`force_path`] and [`force_hub`]; what it changes
//! is put back at the end break. Their end breaks (+0x6a39a8, +0x6a449b) are on every path.
//!
//! Resume 40, piece 9: its end is +0x6a511d, on a tyre of VERSION 10 or more the force call +0x6a4d88
//! ([`FORCES`]). The forces the step hands to the hub (slots +0x18, +0xc0) and the car's body (+0xf8) are
//! logged at those functions and compared with the port's, in order, as are the water trails.
//! `CSP_ORACLE_JOIN_WET=1` puts water on the tyres.

use crate::read;
use rustyac_physics::car_physics_state::{CarPhysicsState, GAME_SIZE};
use rustyac_physics::csp::heap::{Heap, Mem};
use rustyac_physics::csp::record::{self, CarFields, CarImages};
use rustyac_physics::csp::tyre_d::d;
use rustyac_physics::csp::tyre_driver::{self, Env};
use rustyac_physics::csp::tyre_force::EndEnv;
use rustyac_physics::csp::tyre_wet::Trails;
use rustyac_physics::tyre::{Suspension, TorqueModeEx, TyreCar, VanillaTyre};
use rustyac_physics::{curve::Curve, vecmath::{Mat44f, Vec3f}};
use std::cell::RefCell;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

/// The end break of pieces 1, 2, ... (docs/csp/core.md "C5l Resume 36")
pub const END: [usize; 9] = [0x6a_0893, 0x6a_0cd7, 0x6a_1438, 0x6a_14c0, 0x6a_27f7, 0x6a_3972, 0x6a_39a8, 0x6a_449b, 0x6a_511d];
/// the force call, where piece 9 stops for a tyre of VERSION 10 or more (row 8 is not ported)
pub const FORCES: usize = 0x6a_4d88;

/// the Tyre, the copy, the copied blocks, record e, dt, the road temperature, CSP's five switches and
/// the car's held lists
/// and CSP's water trails
type Open = (usize, Heap, Vec<(usize, usize)>, usize, f32, f32, [bool; 5], usize, Vec<u32>);
static OPEN: Mutex<Vec<Open>> = Mutex::new(Vec::new());
#[derive(Default)]
struct Tally {
    checks: usize,
    wrong: usize,
    steps: usize,
    /// checks whose Tyre's angular velocity (t+0x2fc) at the entry changed since its last step
    moving: usize,
    last: Vec<(usize, u32)>,
    lines: Vec<String>,
    /// checks where a copied block differs; the first and last step with any difference
    memory: usize,
    caught: Option<(usize, usize)>,
    /// checks left out before CSP's Embree scene was built, vectors the driver moved, hysteresis runs
    early: usize,
    moved: usize,
    held: usize,
    /// piece 6: contact, no contact, relax values, weighting, promotion, layered, mix slot made
    process: [usize; 7],
    /// load curves whose cubic spline the step built
    splines: usize,
    /// piece 7: no caster, track ray, single ray, grid; a contact from the two rays
    paths: [usize; 5],
    /// piece 8: the height byte 0, 1 to 254, 255; the track caster's calls
    heights: [usize; 4],
    /// piece 9: contact, none, stopped at row 8, force calls, the normal tilted, water on the tyre
    ends: [usize; 6],
}
static TALLY: Mutex<Option<Tally>> = Mutex::new(None);

/// a force call: the function's slot, its vectors' bits and flags
type Force = (usize, Vec<u32>);
/// the open step's hub and body, their functions' addresses with their slots, and the calls CSP made
type Forces = (usize, usize, Vec<(usize, usize)>, Vec<Force>);
static FORCED: Mutex<Option<Forces>> = Mutex::new(None);

/// At a break of kind `&` outside CSP's DLL: one of the hub's or the body's force functions
pub unsafe fn force_call(context: usize, at: usize) -> bool {
    let mut g = FORCED.lock().unwrap();
    let Some((hub, body, fns, calls)) = g.as_mut() else { return false };
    let Some(&(slot, _)) = fns.iter().find(|f| f.1 == at) else { return false };
    let r = |o: usize| read::<usize>(context + o);
    let (this, rsp) = (r(0x80), r(0x98));
    if slot == 0x110 || this == if slot == 0xf8 { *body } else { *hub } {
        let v = |p: usize| read::<[u32; 3]>(p);
        let mut a = [v(r(0x88)), v(r(0xb8))].concat();
        match slot {
            0x18 => a.extend([(r(0xc0) as u8 != 0) as u32, (read::<u8>(rsp + 0x28) != 0) as u32]),
            0xc0 => a.extend(v(r(0xc0))),
            _ => {}
        }
        calls.push((slot, a));
    }
    true
}

fn words(v: &Vec3f) -> [u32; 3] {
    [v.x, v.y, v.z].map(f32::to_bits)
}

/// The game's hub answering the port, its forces logged instead of applied
struct GameHub<'a>(usize, &'a RefCell<Vec<Force>>);
impl Suspension for GameHub<'_> {
    fn get_hub_world_matrix(&mut self) -> Mat44f {
        let mut m = Mat44f::default();
        unsafe {
            let f: extern "C" fn(usize, *mut [[f32; 4]; 4]) -> usize = std::mem::transmute(read::<usize>(read::<usize>(self.0) + 8));
            f(self.0, &mut m.m);
        }
        m
    }
    fn get_point_velocity(&mut self, p: &Vec3f) -> Vec3f {
        let mut r = [0f32; 3];
        unsafe {
            let f: extern "C" fn(usize, *mut f32, *const f32) -> usize = std::mem::transmute(read::<usize>(read::<usize>(self.0) + 0x10));
            f(self.0, r.as_mut_ptr(), [p.x, p.y, p.z].as_ptr());
        }
        Vec3f::new(r[0], r[1], r[2])
    }
    fn add_force_at_pos(&mut self, force: &Vec3f, pos: &Vec3f, driven: bool, steer: bool) {
        self.1.borrow_mut().push((0x18, [&words(force)[..], &words(pos), &[driven as u32, steer as u32]].concat()));
    }
    fn add_torque(&mut self, _torque: &Vec3f) {
        unreachable!("no piece so far turns the hub");
    }
    fn get_hub_angular_velocity(&mut self) -> Vec3f {
        unreachable!("acs's addTyreForces does not ask");
    }
    fn add_local_force_and_torque(&mut self, force: &Vec3f, torque: &Vec3f, drive: &Vec3f) {
        self.1.borrow_mut().push((0xc0, [words(force), words(torque), words(drive)].concat()));
    }
}

/// The game's car: acs's PhysicsEngine, its track and the car's body
struct GameCar<'a>(usize, &'a RefCell<Vec<Force>>);
impl GameCar<'_> {
    fn engine<T: Copy>(&self, at: usize) -> T {
        unsafe { read(read::<usize>(self.0 + 0x138) + at) }
    }
    fn body(&self) -> usize {
        unsafe { read(self.0 + 0x118) }
    }
}
impl TyreCar for GameCar<'_> {
    fn torque_mode_ex(&self) -> TorqueModeEx {
        TorqueModeEx::from_i32(unsafe { read(self.0 + 0x3d10) })
    }
    fn is_sleeping(&self) -> bool {
        unreachable!("not in the force call")
    }
    fn get_speed(&self) -> f32 {
        unreachable!("not in the force call")
    }
    fn dynamic_grip_level(&self) -> f32 {
        unsafe { read(self.engine::<usize>(0x198) + 0x128) }
    }
    fn tyre_consumption_rate(&self) -> f32 {
        self.engine(0xcc)
    }
    fn mechanical_damage_rate(&self) -> f32 {
        self.engine(0x108)
    }
    fn ambient_temperature(&self) -> f32 {
        unreachable!("not in the force call")
    }
    fn road_temperature(&self) -> f32 {
        unreachable!("not in the force call")
    }
    fn allow_tyre_blankets(&self) -> bool {
        unreachable!("not in the force call")
    }
    fn body_get_velocity(&mut self) -> Vec3f {
        let (body, mut r) = (self.body(), [0f32; 3]);
        unsafe {
            let f: extern "C" fn(usize, *mut f32) -> usize = std::mem::transmute(read::<usize>(read::<usize>(body) + 0x78));
            f(body, r.as_mut_ptr());
        }
        Vec3f::new(r[0], r[1], r[2])
    }
    fn body_get_mass(&mut self) -> f32 {
        let body = self.body();
        unsafe {
            let f: extern "C" fn(usize) -> f32 = std::mem::transmute(read::<usize>(read::<usize>(body) + 0x28));
            f(body)
        }
    }
    fn body_add_force_at_local_pos(&mut self, f: &Vec3f, p: &Vec3f) {
        self.1.borrow_mut().push((0xf8, [words(f), words(p)].concat()));
    }
}

/// The port's tyre with the curves and thermal patches of the game's at `t` (its members come from the image).
unsafe fn port_tyre(t: usize) -> VanillaTyre {
    let curve = |at: usize| {
        let (r, v) = (crate::dload::vec_f32(at + 8), crate::dload::vec_f32(at + 0x20));
        Curve::from_pairs(&r.into_iter().zip(v).collect::<Vec<_>>())
    };
    let mut tyre = VanillaTyre::new();
    let m = &mut tyre.model_data;
    (m.wear_curve, m.dy_load_curve, m.dx_load_curve, m.d_camber_curve) = (curve(t + 0xb0), curve(t + 0x138), curve(t + 0x1b8), curve(t + 0x260));
    tyre.thermal_model = crate::heat::thermal_model(t + 0x420);
    tyre
}
/// the builder's comparison with the game's car blocks, once
static BUILT: Mutex<Option<String>> = Mutex::new(None);
/// what [`force_path`] changed in the game: (address, old bytes), put back at the end break
static SAVED: Mutex<Vec<(usize, Vec<u8>)>> = Mutex::new(Vec::new());

fn skip() -> bool {
    std::env::var("CSP_ORACLE_JOIN_SKIP").is_ok_and(|v| v == "1")
}

/// The builder's car blocks over the game's copies, compared with them (the bytes it writes and
/// record e's four links), then the game's four Tyres put in.
unsafe fn build(h: &mut Heap, e: usize, c: &CarImages) {
    let sizes = [(c.car, 0x3ea0), (c.physics, 0x108), (c.avatar, 0x12a8)];
    for (at, n) in sizes {
        h.forget(at, n);
    }
    record::link_car(h, e, c);
    let f = CarFields {
        torque_mode_ex: read(c.car + 0x3d10),
        sleeping_frames: read(c.car + 0x3d94),
        frames_to_sleep: read(c.car + 0x3e28),
        last_steer_position: read(c.car + 0x3e34),
        speed: read(c.car + 0x3e90),
        id: read(c.car + 0x3238),
        index: read(c.car + 0x3e9c),
        allow_tyre_blankets: read::<u8>(c.physics + 0xb8) != 0,
        air_temperature: read(c.physics + 0x100),
    };
    let state = CarPhysicsState::from_game_bytes(std::slice::from_raw_parts((c.avatar + 0x268) as *const u8, GAME_SIZE)).expect("a state");
    record::put_car(h, c, &f, &state.to_game_bytes());
    let mut built = BUILT.lock().unwrap();
    if built.is_none() {
        let (mut counts, mut bad) = (Vec::new(), Vec::new());
        for (name, (at, n)) in ["car", "physics", "avatar"].into_iter().zip(sizes) {
            let (w, p, g) = (h.written(at), h.image(at), std::slice::from_raw_parts(at as *const u8, n));
            counts.push(format!("{name} {}", w[..n].iter().filter(|&&x| x).count()));
            bad.extend((0..n).filter(|&i| w[i] && p[i] != g[i]).take(6).map(|i| format!("{name}+{i:#x}")));
        }
        bad.extend((0x308..0x328).step_by(8).filter(|&at| h.ptr(e + at) != read::<usize>(e + at)).map(|at| format!("e+{at:#x}")));
        *built = Some(format!("car images (record::link_car / put_car at the game's addresses): bytes written {}, e links 4, differ {}\n", counts.join(", "), if bad.is_empty() { "none".into() } else { bad.join(" ") }));
    }
    for w in 0..4 {
        h.write(c.tyre(w), std::slice::from_raw_parts(c.tyre(w) as *const u8, 0x858));
    }
}

fn upto() -> usize {
    std::env::var("CSP_ORACLE_JOIN").ok().and_then(|v| v.parse().ok()).unwrap_or(2).clamp(1, END.len())
}

/// `CSP_ORACLE_JOIN_FORCE=1`. By the step's bits 2 to 4, each on or off: SIDEWALL_LOSS_FACTOR_Z 1
/// (entry+0x170: the relax values run), ENABLE_RAY_FORCE_WEIGHTING (o+0x7a9), the promotion (o+0x7aa).
/// By step % 4: 1 the wheel's vectors, surface list and mix slot emptied (a new block), 2 the rays'
/// half as long (grown within their block), the answers and the relax entries 40 longer (cut short),
/// 3 eight elements in blocks of eight (moved). The game's old blocks leak; the new ones are the process
/// heap's, from 0x1000 bytes on with MSVC's header (the block's start 8 bytes before the data, which is
/// 32-aligned), so CSP's `free` takes them.
unsafe fn force(e: usize, obj: usize, w: usize, step: usize, compounds: &mut [rustyac_physics::csp::tyre_compound::Compound]) {
    let block = |from: usize, keep: usize, n: usize| {
        let raw = Vec::leak(vec![0u64; n.div_ceil(8) + 5]).as_mut_ptr() as usize;
        let at = if n < 0x1000 { raw } else { (raw + 39) & !31 };
        if n >= 0x1000 {
            ((at - 8) as *mut usize).write(raw);
        }
        std::ptr::copy_nonoverlapping(from as *const u8, at as *mut u8, keep);
        at
    };
    let put = |at: usize, v: [usize; 3], n: usize| std::ptr::copy_nonoverlapping(v.as_ptr(), at as *mut usize, n);
    let (rays, hits, relax) = (e + 0x358 + 16 * w, e + 0x398 + 16 * w, obj + 0x2080 + 24 * w);
    let have = read::<u32>(rays + 8) as usize;
    if std::env::var_os("CSP_ORACLE_JOIN_FORCE").is_none() || have < 8 {
        return;
    }
    let bit = |k: usize| (step >> k & 1) as u8;
    let entry = read::<usize>(obj + 0x20);
    ((entry + 0x170) as *mut [f32; 2]).write([bit(2) as f32; 2]);
    // row 7 (piece 9) reads it from the loaders' compound, not the heap
    let z = (bit(2) as f32).to_le_bytes();
    compounds[(entry - read::<usize>(obj + 8)) / 0x5f8].bytes[0x170..0x178].copy_from_slice(&[z, z].concat());
    ((obj + 0x7a9) as *mut [u8; 2]).write([bit(3), bit(4)]);
    let (r, h, x) = (read::<usize>(rays), read::<usize>(hits), read::<usize>(relax));
    match step % 4 {
        1 => {
            put(rays, [0; 3], 2);
            put(hits, [0; 3], 2);
            put(relax, [0; 3], 3);
            put(e + 0x3d8 + 16 * w, [0; 3], 2);
            put(e + 0x338 + 8 * w, [0; 3], 1);
        }
        2 => {
            ((rays + 8) as *mut u32).write(have as u32 / 2);
            let n = have + 40;
            put(hits, [block(h, 24 * have, 24 * n), n | n << 32, 0], 2);
            let b = block(x, 32 * have, 32 * n);
            // a dropped entry with values: CSP frees them
            let v = block(x, 0, 60);
            put(b + 32 * (have + 5) + 8, [v, v + 60, v + 60], 3);
            put(relax, [b, b + 32 * n, b + 32 * n], 3);
        }
        3 => {
            put(rays, [block(r, 28 * 8, 28 * 8), 8 | 8 << 32, 0], 2);
            put(hits, [block(h, 24 * 8, 24 * 8), 8 | 8 << 32, 0], 2);
            let b = block(x, 32 * 8, 32 * 8);
            put(relax, [b, b + 32 * 8, b + 32 * 8], 3);
        }
        _ => {}
    }
}

/// `CSP_ORACLE_JOIN_PATH=1`, by step % 12: 1 no track caster (the first 36 steps: once the moved
/// hubs have thrown the car about, the post's probe would call it, and CSP crashes as it would in a race), 2 and 3 no t+0x620 (3 with the hub 1 m down:
/// the track ray hits), 4 and 5 +0x28031fc / +0x28031ff as +0x91aaa0 answers no, with the hub 30 and 5 m up (the
/// post's first cast is the track caster's: a miss, a hit; on the ground the 2 also turns CSP's rays from Embree
/// to ODE's, which the port's batch here is not), 6 e+0xb0 (an empty grid), 7 and 8 the hub 5 and 30 m up (no
/// contact; the post's cast hits, then misses), 9 the hub on its side (the post's probe).
unsafe fn force_path(dll: usize, t: usize, e: usize, step: usize) {
    if std::env::var_os("CSP_ORACLE_JOIN_PATH").is_none() {
        return;
    }
    let put = |at: usize, v: &[u8]| {
        SAVED.lock().unwrap().push((at, std::slice::from_raw_parts(at as *const u8, v.len()).to_vec()));
        std::ptr::copy_nonoverlapping(v.as_ptr(), at as *mut u8, v.len());
    };
    match step % 12 {
        1 if step < 36 => put(t + 0x5a8, &[0; 8]),
        2 | 3 => put(t + 0x620, &[0; 8]),
        4 | 5 => {
            put(dll + 0x280_31fc, &[1]);
            put(dll + 0x280_31ff, &[2]);
        }
        6 => put(e + 0xb0, &[1, 0, 0, 0]),
        _ => {}
    }
}

/// +0x6a0e78: the hub's matrix (rbp+0x5e0), moved before anything reads it.
pub unsafe fn force_hub(context: usize, step: usize) {
    if std::env::var_os("CSP_ORACLE_JOIN_PATH").is_none() {
        return;
    }
    let hub = &mut *((read::<usize>(context + 0xa0) + 0x5e0) as *mut [[f32; 4]; 4]);
    match step % 12 {
        3 => hub[3][1] -= 1.0,
        5 | 7 => hub[3][1] += 5.0,
        4 | 8 => hub[3][1] += 30.0,
        9 => hub.swap(0, 1),
        _ => {}
    }
}

/// At the cast's call: rbp+0x290, which the step leaves 0.
pub unsafe fn force_hysteresis(context: usize) {
    if let Ok(v) = std::env::var("CSP_ORACLE_JOIN_HYST") {
        ((read::<usize>(context + 0xa0) + 0x290) as *mut f32).write(v.parse().expect("CSP_ORACLE_JOIN_HYST"));
    }
}

/// The blocks the driver may have made (the vectors, the held list, the mix slot's object): what the
/// port's pointer holds against the game's, then the game's pointers on the heap, so the blocks that
/// hold them compare as they are. Returns the differences and how many moved.
unsafe fn follow(h: &mut Heap, e: usize, w: usize, held: usize, meshes: &[usize], l: &mut tyre_driver::Locals) -> (Vec<String>, usize) {
    let obj = h.ptr(e + 0x210);
    let (mut bad, mut moves) = (Vec::new(), 0);
    // (the pointer's address on the heap, in the game, bytes held, its pointers, name)
    let mut all = Vec::new();
    let relax = obj + 0x2080 + 24 * w;
    let (p, g) = (h.ptr(relax), read::<usize>(relax));
    let entries = h.ptr(relax + 8) - p;
    if p != 0 && g != 0 {
        // the entries' own vectors first: the entries hold their pointers
        all.extend((0..entries / 32).map(|k| 32 * k + 8).map(|k| (p + k, g + k, h.ptr(p + k + 8) - h.ptr(p + k), 3, "relax values")));
    }
    all.push((relax, relax, entries, 3, "relax entries"));
    let thermal = h.ptr(h.ptr(obj + 0x20) + 0xe8 + 8 * w);
    let mut list = |at: usize, size: usize, name| all.push((at, at, h.u32(at + 8) as usize * size, 1, name));
    list(e + 0x358 + 16 * w, 28, "rays");
    list(e + 0x398 + 16 * w, 24, "answers");
    list(e + 0x3d8 + 16 * w, 4, "surface list");
    if thermal != 0 {
        list(thermal + 0xe8, 4, "layers");
    }
    all.push((held + 8 * w, held + 8 * w, 1024, 1, "held list"));
    all.push((e + 0x338 + 8 * w, e + 0x338 + 8 * w, 200, 1, "mix"));
    for (at, game_at, n, pointers, name) in all {
        let (p, g) = (h.ptr(at), read::<usize>(game_at));
        if p == 0 || g == 0 {
            // the pointer itself is compared with its block
            continue;
        }
        let mut b = h.image(p)[..n].to_vec();
        if name == "answers" {
            for k in b.chunks_exact_mut(24) {
                let m = u64::from_le_bytes(k[..8].try_into().unwrap()) as usize;
                if (1..=meshes.len()).contains(&m) {
                    k[..8].copy_from_slice(&meshes[m - 1].to_le_bytes());
                }
            }
        }
        let game = std::slice::from_raw_parts(g as *const u8, n);
        if let Some(i) = (0..n).find(|&i| b[i] != game[i]) {
            bad.push(format!("{name} {g:#x}: +{i:#x} of {n:#x}"));
        }
        moves += (p != g) as usize;
        for k in 0..pointers {
            let v = h.ptr(at + 8 * k);
            h.set_ptr(at + 8 * k, v - p + g);
        }
        if name == "held list" && l.held_list == p as u64 + 512 {
            l.held_list = g as u64 + 512;
        }
        if name == "mix" && l.mix == p as u64 {
            l.mix = g as u64;
        }
    }
    (bad, moves)
}

/// The length in bytes of a `std::vector`'s block.
unsafe fn span(at: usize) -> usize {
    read::<usize>(at + 16) - read::<usize>(at)
}

pub unsafe fn enter(context: usize, step: usize) {
    let (t, rsp) = (read::<usize>(context + 0xf0), read::<usize>(context + 0x98));
    let dll = crate::DLL_BASE.load(Ordering::Relaxed);
    let car = read::<usize>(t + 0x640);
    let index = if car == 0 { -1 } else { read::<i32>(car + 0x3e9c) };
    let e = std::mem::transmute::<usize, extern "C" fn(i32) -> usize>(dll + 0xf2_f660)(index);
    let mut port = crate::rate::PORT.lock().unwrap();
    let (Some((_, compounds)), true, true) = (port.as_mut(), e != 0, car != 0) else { return };
    if upto() >= 5 && !crate::rays::ready(dll) {
        TALLY.lock().unwrap().get_or_insert_with(Tally::default).early += 1;
        return;
    }
    let w = read::<i32>(t + 0x628) as usize;
    force(e, read::<usize>(e + 0x210), w, step, compounds);
    force_path(dll, t, e, step);
    if std::env::var_os("CSP_ORACLE_JOIN_WET").is_some() {
        // 0.1 to 10 mm of water on the tyre
        ((t + 0x54) as *mut f32).write([0.0001, 0.0004, 0.0015, 0.01][step / 8 % 4]);
    }
    let mut h = Heap::default();
    let mut blocks = Vec::new();
    let mut copy = |h: &mut Heap, at: usize, n: usize| {
        if at != 0 && !blocks.iter().any(|&(a, _)| a == at) {
            h.copy(at, std::slice::from_raw_parts(at as *const u8, n));
            blocks.push((at, n));
        }
    };
    copy(&mut h, car, 0x3ea0);
    copy(&mut h, e, 0x6f0);
    let obj = read::<usize>(e + 0x210);
    copy(&mut h, obj, 0x22a8);
    let (base, end) = (read::<usize>(obj + 8), read::<usize>(obj + 0x10));
    copy(&mut h, base, end - base);
    for (k, c) in compounds.iter().enumerate().take((end - base) / 0x5f8) {
        for (w, th) in c.thermal.iter().enumerate() {
            copy(&mut h, read::<usize>(base + 0x5f8 * k + 0xe8 + 8 * w), th.bytes.len());
        }
    }
    copy(&mut h, read::<usize>(e + 0x1f8), 0x30);
    copy(&mut h, read::<usize>(car + 0x138), 0x108);
    // the frame's: CSP's CarAvatar (its CarPhysicsState at +0x268) and the two objects at e+0x308 / +0x310
    copy(&mut h, read::<usize>(e + 0x320), 0x12a8);
    copy(&mut h, read::<usize>(e + 0x308), 0x10);
    copy(&mut h, read::<usize>(e + 0x310), 0x548);
    let (physics, avatar) = (read::<usize>(car + 0x138), read::<usize>(e + 0x320));
    if physics != 0 && avatar != 0 {
        build(&mut h, e, &CarImages { car, physics, avatar });
    }
    // piece 5's: the axle rows, the car's held lists, and (not in `blocks`: `follow` compares them) the
    // wheel's vectors and its held list
    let rows = read::<usize>(obj + 0x760);
    if rows != 0 {
        copy(&mut h, rows, read::<usize>(obj + 0x768) - rows);
        let axle = rows + 24 * (w / 2);
        copy(&mut h, read::<usize>(axle), read::<usize>(axle + 8) - read::<usize>(axle));
    }
    let held = dll + 0x285_6a60 + 32 * read::<u32>(car + 0x3238) as usize;
    copy(&mut h, held, 32);
    // piece 9's: the tread's sectors
    let tread = obj + 0x38 + 24 * w;
    if read::<usize>(tread) != read::<usize>(tread + 8) {
        copy(&mut h, read::<usize>(tread), span(tread));
    }
    let relax = obj + 0x2080 + 24 * w;
    let mut vectors = vec![(read::<usize>(relax), span(relax)), (read::<usize>(held + 8 * w), 1024), (read::<usize>(e + 0x338 + 8 * w), 200)];
    let mut lists = vec![(e + 0x358 + 16 * w, 28), (e + 0x398 + 16 * w, 24), (e + 0x3d8 + 16 * w, 4)];
    // the layers of every compound's thermal object: the prologue may change the compound
    lists.extend((base..end).step_by(0x5f8).map(|entry| read::<usize>(entry + 0xe8 + 8 * w)).filter(|&th| th != 0).map(|th| (th + 0xe8, 4)));
    for (at, size) in lists {
        vectors.push((read(at), size * read::<u32>(at + 12) as usize));
    }
    for at in (read::<usize>(relax)..read::<usize>(relax + 8)).step_by(32) {
        vectors.push((read(at + 8), span(at + 8)));
    }
    for (at, n) in vectors {
        if at != 0 {
            h.copy(at, std::slice::from_raw_parts(at as *const u8, n));
        }
    }
    let road = read::<f32>(read::<usize>(dll + 0x281_4e40) + 0x104);
    let rays = read::<u32>(dll + 0x280_31fc);
    let bytes = [read::<u8>(dll + 0x274_6f90) != 0, read::<u8>(dll + 0x280_3214) != 0, rays & 0xff == 0 || rays >> 24 != 2, read::<u8>(dll + 0x280_3215) != 0, read::<u8>(dll + 0x280_3216) != 0];
    let mut open = OPEN.lock().unwrap();
    open.retain(|o| o.0 != t);
    open.push((t, h, blocks, e, read::<f32>(rsp + 0x60), road, bytes, held, crate::wet::trail_words(dll)));
    drop(open);
    if upto() >= 9 {
        let (hub, body) = (read::<usize>(t + 0x3a0), read::<usize>(car + 0x118));
        let slot = |object: usize, at: usize| (at, read::<usize>(read::<usize>(object) + at));
        let mut fns = vec![slot(hub, 0x18), slot(hub, 0xc0), slot(body, 0xf8)];
        // row 7 on a cosmic suspension: [suspension+0x78]+8's slot +0x110
        let susp = read::<usize>(read::<usize>(car + 0x2c88) + 8 * w);
        if read::<u8>(susp + 0x36) == 5 && read::<u8>(read::<usize>(susp + 0x78)) != 0 {
            fns.push(slot(read(read::<usize>(susp + 0x78) + 8), 0x110));
        }
        fns.iter().for_each(|f| crate::arm_return(f.1, '&'));
        *FORCED.lock().unwrap() = Some((hub, body, fns, Vec::new()));
    }
}

pub unsafe fn end(context: usize, step: usize, at: usize) {
    let t = read::<usize>(context + 0xf0);
    // the force call ends piece 9 for a tyre of VERSION 10 or more alone
    if at == FORCES && read::<i32>(t + 0x58) < 10 {
        return;
    }
    let Some((_, mut h, blocks, e, dt, road, [global, shift, grid, sine_normal, noise_on], held, trails)) = ({
        let mut open = OPEN.lock().unwrap();
        open.iter().position(|o| o.0 == t).map(|k| open.remove(k))
    }) else {
        return;
    };
    let rbp = read::<usize>(context + 0xa0);
    let k = upto();
    let port = crate::rate::PORT.lock().unwrap();
    let Some((extended, compounds)) = port.as_ref() else { return };
    let hub = std::array::from_fn(|i| read::<f32>(rbp + 0x5e0 + 4 * i));
    let spin = h.u32(t + 0x2fc);
    let dll = crate::DLL_BASE.load(Ordering::Relaxed);
    let meshes = if k >= 5 { crate::rays::list(dll) } else { Vec::new() };
    let calls = FORCED.lock().unwrap().take().map_or(Vec::new(), |f| f.3);
    let mine = RefCell::new(Vec::new());
    let trails = RefCell::new(Trails(trails));
    let (rain, cars, feel, avatar) = crate::wet::world(dll, e);
    let (tyre, hub_, car_) = (RefCell::new(port_tyre(t)), RefCell::new(GameHub(read(t + 0x3a0), &mine)), RefCell::new(GameCar(read(t + 0x640), &mine)));
    let mut hub_body = 0usize;
    std::mem::transmute::<usize, extern "C" fn(usize, *mut usize) -> *mut usize>(dll + 0x5f_4420)(read::<usize>(t + 0x3a0), &mut hub_body);
    let turn = |at: usize| move |v: [f32; 3]| {
        let f: extern "C" fn(usize, *mut f32, *const f32) -> *mut f32 = std::mem::transmute(read::<usize>(read::<usize>(hub_body) + at));
        let mut r = [0f32; 3];
        f(hub_body, r.as_mut_ptr(), v.as_ptr());
        r
    };
    let (to_local, to_world) = (turn(0x68), turn(0x60));
    let cosmic = |f: [f32; 3], at: [f32; 3]| mine.borrow_mut().push((0x110, [f, at].concat().into_iter().map(f32::to_bits).collect()));
    let susp = read::<usize>(read::<usize>(read::<usize>(t + 0x640) + 0x2c88) + 8 * read::<i32>(t + 0x628) as usize);
    let (car, caster, casts) = (read::<usize>(t + 0x640), read::<usize>(t + 0x5a8), std::cell::Cell::new(0));
    let env = Env {
        extended,
        compounds,
        road,
        global,
        shift,
        hub,
        grid,
        batch: &|rays| crate::rays::port_batch(dll, rays),
        surface: &|mesh| crate::rays::surface(dll, meshes[mesh as usize]),
        sine_normal,
        noise_on,
        held,
        hysteresis: if k >= 5 { read(rbp + 0x290) } else { 0.0 },
        friction: &|load| (d(&crate::dload::din(dll, t, false, load)), d(&crate::dload::din(dll, t, true, load))),
        ground: &|mesh| crate::rayproc::bytes200(crate::rayproc::surface(meshes[mesh as usize])),
        extra: None,
        contacts: read::<u8>(dll + 0x280_3226) != 0,
        surface_at: &|mesh| crate::rayproc::surface(meshes[mesh as usize]) as u64,
        sinks: &|s| read::<u8>(crate::post::entry(dll, s as usize) + 18) != 0,
        track: &|o, d, len| {
            casts.set(casts.get() + 1);
            // acs's own caster: surface, point, normal, hit
            let mut r = [0u32; 12];
            let f: extern "C" fn(usize, *const f32, *const f32, *mut u32, f32) = std::mem::transmute(read::<usize>(read::<usize>(caster) + 8));
            f(caster, o.as_ptr(), d.as_ptr(), r.as_mut_ptr(), len);
            let v = |k: usize| [r[k], r[k + 1], r[k + 2]].map(f32::from_bits);
            (r[8] as u8 != 0).then(|| (r[0] as u64 | (r[1] as u64) << 32, v(2), v(5)))
        },
        to_local: &|v| {
            let body = read::<usize>(car + 0x118);
            let f: extern "C" fn(usize, *mut f32, *const f32) -> *mut f32 = std::mem::transmute(read::<usize>(read::<usize>(body) + 0x68));
            let mut r = [0f32; 3];
            f(body, r.as_mut_ptr(), v.as_ptr());
            r
        },
        end: EndEnv {
            tyre: &tyre,
            hub: &hub_,
            car: &car_,
            hub_body: (hub_body != 0).then_some((&to_local, &to_world)),
            bytes: &|s| crate::rayproc::bytes200(s as usize),
            entry: &|index| {
                let at = if index < read::<u32>(dll + 0x281_7398) { read::<usize>(dll + 0x281_73a0) + 48 * index as usize } else { dll + 0x274_6210 };
                std::ptr::read_unaligned(at as *const [u8; 48])
            },
            cosmic: (read::<u8>(susp + 0x36) == 5 && read::<u8>(read::<usize>(susp + 0x78)) != 0).then_some(&cosmic),
            rain,
            cars: &cars,
            trails: &trails,
            feel,
            avatar,
        },
    };
    let mix_before = h.ptr(e + 0x338 + 8 * h.i32(t + 0x628) as usize);
    let mut l = tyre_driver::step(&mut h, &env, t, e, dt, k - skip() as usize);
    let (vectors, moves) = follow(&mut h, e, read::<i32>(t + 0x628) as usize, held, &meshes, &mut l);
    // getDY / getDX on a Tyre with +0x829 set: acs's Curve builds its cubic spline at its first reading
    // (`cubicSplineReady` +0x3c, `cSpline` +0x40..+0x80). The port's Curve holds the same cache off the
    // heap, so only on the step that sets the flag are the game's bytes taken
    let mut splines = 0;
    // (from piece 9 on the SCTM's own too: row 7's load curve)
    for curve in [t + 0x138, t + 0x1b8, t + 0x6a0, t + 0x720] {
        if h.u8(curve + 0x3c) == 0 && read::<u8>(curve + 0x3c) == 1 {
            h.write(curve + 0x3c, &[1]);
            h.write(curve + 0x40, std::slice::from_raw_parts((curve + 0x40) as *const u8, 0x40));
            splines += 1;
        }
    }
    let mut bad = Vec::new();
    let stack: Vec<String> = l
        .stack(k)
        .into_iter()
        .filter(|&(at, width, v)| {
            let g = (rbp as isize + at) as usize;
            (if width == 1 { read::<u8>(g) as u32 } else { read::<u32>(g) }) != v
        })
        .map(|(at, _, v)| format!("rbp{at:+#x} {:#x}/{v:#x}", read::<u32>((rbp as isize + at) as usize)))
        .collect();
    // the grid is the only path the end breaks of pieces 4 to 6 are on
    if (4..7).contains(&k) && l.path != tyre_driver::Path::Grid {
        bad.push(format!("path {:?}", l.path));
    }
    if !stack.is_empty() {
        bad.push(format!("locals (CSP/port) {}", stack.join(" ")));
    }
    if k >= 6 {
        let index = read::<u32>(car + 0x3238) as usize;
        if crate::rayproc::frame(t) != 0 && env.contacts && (l.path == tyre_driver::Path::Single || read::<u8>(dll + 0x281_7480 + index) != 0) {
            bad.push("the extra contact source (+0x925570 / +0x930fc0) ran: not joined".into());
        }
        // r12b, r13 (piece 6: loaded at +0x6a398c without a contact), r14 (not read without a contact)
        let r13 = if l.found || k > 6 { l.mix } else { read(context + 0xe0) };
        let want = (l.found as u8, r13, if l.found { l.surface } else { 0 });
        let got = (read::<u8>(context + 0xd8), read::<u64>(context + 0xe0), if l.found { read::<u64>(context + 0xe8) } else { 0 });
        if k < 9 && want != got {
            bad.push(format!("r12b, r13, r14 (CSP/port) {got:x?}/{want:x?}"));
        }
        let (first, mesh) = (read::<usize>(rbp + 0x60), l.mesh.map_or(0, |m| meshes[m as usize]));
        if l.path == tyre_driver::Path::Grid && first != mesh {
            bad.push(format!("first mesh (CSP/port) {first:x}/{mesh:x}"));
        }
        // the post's copy of the noise
        let noise = read::<u32>(dll + 0x281_55f0 + 4 * (read::<i32>(t + 0x628) as usize + 4 * index));
        if k >= 8 && noise != l.noise.to_bits() {
            bad.push(format!("+0x28155f0 (CSP/port) {noise:#x}/{:#x}", l.noise.to_bits()));
        }
    }
    if k >= 9 {
        if l.row8 != (at == FORCES) {
            bad.push(format!("the driver {} at row 8", if l.row8 { "stopped" } else { "did not stop" }));
        }
        let mine = mine.borrow();
        if calls != *mine {
            let show = |c: &[Force]| c.iter().map(|(s, v)| format!("{s:#x} {:?}", v.iter().map(|&x| f32::from_bits(x)).collect::<Vec<_>>())).collect::<Vec<_>>().join(", ");
            bad.push(format!("forces (CSP/port) {} / {}", show(&calls), show(&mine)));
        }
        let (game, port) = (crate::wet::trail_words(dll), &trails.borrow().0);
        bad.extend((0..game.len()).filter(|&i| game[i] != port[i]).take(4).map(|i| format!("trail word {i:#x} {:#x}/{:#x}", game[i], port[i])));
    }
    let locals = bad.len();
    bad.extend(vectors);
    for (at, n) in blocks {
        let g = std::slice::from_raw_parts(at as *const u8, n);
        // the raw image: the builder's blocks hold bytes it never wrote (the guard is for the driver's reads)
        let p = &h.image(at)[..n];
        let diff: Vec<String> = (0..n).step_by(4).filter(|&i| g[i..(i + 4).min(n)] != p[i..(i + 4).min(n)]).take(6).map(|i| if i + 4 > n { format!("+{i:#x}") } else { format!("+{i:#x} {:x}/{:x}", u32::from_le_bytes(g[i..i + 4].try_into().unwrap()), u32::from_le_bytes(p[i..i + 4].try_into().unwrap())) }).collect();
        if !diff.is_empty() {
            bad.push(format!("block {at:#x}: {}", diff.join(" ")));
        }
    }
    for (at, v) in SAVED.lock().unwrap().drain(..).rev() {
        std::ptr::copy_nonoverlapping(v.as_ptr(), at as *mut u8, v.len());
    }
    let mut g = TALLY.lock().unwrap();
    let tally = g.get_or_insert_with(Tally::default);
    tally.checks += 1;
    if k >= 7 {
        use tyre_driver::Path::{Grid, NoCaster, Single, Track};
        tally.paths[[NoCaster, Track, Single, Grid].iter().position(|&p| p == l.path).unwrap_or(3)] += 1;
        tally.paths[4] += (k == 7 && l.found && l.path != Grid) as usize;
    }
    if k >= 8 {
        tally.heights[match h.u8(t + 0x5a2) { 0 => 0, 255 => 2, _ => 1 }] += 1;
        tally.heights[3] += casts.get();
    }
    if k >= 9 {
        [l.found, !l.found, l.row8, false, l.tilted, h.f32(t + 0x54) > 0.0].iter().enumerate().for_each(|(k, &r)| tally.ends[k] += r as usize);
        tally.ends[3] += calls.len();
    }
    tally.moved += moves;
    tally.splines += splines;
    tally.held += (l.held_list != 0) as usize;
    let o = read::<usize>(e + 0x210);
    let ran = [l.found, !l.found, l.slip, l.weighting, read::<u8>(o + 0x7aa) != 0, read::<i32>(o + 0x238) >= 4, l.mix != 0 && mix_before == 0];
    ran.iter().enumerate().for_each(|(k, &r)| tally.process[k] += r as usize);
    match tally.last.iter_mut().find(|l| l.0 == t) {
        Some(l) => {
            tally.moving += (l.1 != spin) as usize;
            l.1 = spin;
        }
        None => tally.last.push((t, spin)),
    }
    tally.steps = tally.steps.max(step + 1);
    tally.memory += (bad.len() > locals) as usize;
    if !bad.is_empty() {
        tally.caught = Some(tally.caught.map_or((step, step), |(a, _)| (a, step)));
        tally.wrong += 1;
        if tally.lines.len() < 8 {
            tally.lines.push(format!("  step {step} wheel {}: {}", read::<i32>(t + 0x628), bad.join("; ")));
        }
    }
}

pub fn finish() -> String {
    let g = TALLY.lock().unwrap();
    let built = BUILT.lock().unwrap().clone().unwrap_or_default();
    let Some(t) = g.as_ref() else {
        return if crate::never_ran('&') { "tyre step join: armed but never ran\n".into() } else { built };
    };
    let what = if skip() { format!("piece {} left out", upto()) } else { format!("pieces 1..={}", upto()) };
    let caught = t.caught.map_or(String::new(), |(a, b)| format!(" (memory in {}, steps {a}..={b})", t.memory));
    let caught = if upto() < 5 { caught } else { format!("{caught}; {} left out before CSP's scene was ready, {} vectors moved, hysteresis in {}", t.early, t.moved, t.held) };
    let caught = if upto() < 6 {
        caught
    } else {
        let names = ["contact", "no contact", "relax values", "weighting", "promotion", "layered", "mix slot made"];
        let caught = if upto() < 7 { caught } else { format!("{caught}; no caster {}, track ray {}, single ray {}, grid {}", t.paths[0], t.paths[1], t.paths[2], t.paths[3]) };
        let caught = if upto() != 7 { caught } else { format!("{caught}, hit by either ray {}", t.paths[4]) };
        let caught = if upto() < 8 { caught } else { format!("{caught}; height 0 {}, 1 to 254 {}, 255 {}, track caster calls {}", t.heights[0], t.heights[1], t.heights[2], t.heights[3]) };
        let caught = if upto() < 9 { caught } else { format!("{caught}; contact {}, none {}, stopped at row 8 {}, force calls {}, tilted {}, wet {}", t.ends[0], t.ends[1], t.ends[2], t.ends[3], t.ends[4], t.ends[5]) };
        format!("{caught}; WHEEL_CAR_CONTACTS (off) is the open part: its contact source is not ported; load-curve splines built {}; {}", t.splines, names.iter().zip(t.process).map(|(n, c)| format!("{n} {c}")).collect::<Vec<_>>().join(", "))
    };
    format!("{built}tyre step join ({what}): {} checks over {} steps (wheel speed changed in {}), {} differ{caught}\n{}", t.checks, t.steps, t.moving, t.wrong, t.lines.iter().map(|l| format!("{l}\n")).collect::<String>())
}
