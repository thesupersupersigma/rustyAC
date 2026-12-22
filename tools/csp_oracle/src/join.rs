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
use rustyac_physics::csp::tyre_compound::Compound;
use rustyac_physics::csp::tyre_ext::Extended;
use rustyac_physics::csp::tyre_image;
use rustyac_physics::csp::tyre_grid;
use rustyac_physics::csp::tyre_force::{EndEnv, FinishEnv};
use rustyac_physics::csp::tyre_wet::Trails;
use rustyac_physics::tyre::{Suspension, TorqueModeEx, TyreCar, VanillaTyre};
use rustyac_physics::{curve::Curve, vecmath::{Mat44f, Vec3f}};
use std::cell::RefCell;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

/// The end break of pieces 1, 2, ... (docs/csp/core.md "C5l Resume 36")
pub const END: [usize; 11] = [0x6a_0893, 0x6a_0cd7, 0x6a_1438, 0x6a_14c0, 0x6a_27f7, 0x6a_3972, 0x6a_39a8, 0x6a_449b, 0x6a_511d, 0x6a_582b, 0x6a_5bda];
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
    /// piece 10: G7's debug page written, the sectors' heat ran, its average, blankets on, the air forced;
    /// piece 11: a torque (G7's r13, the swapped hub, is 0 on 4305: no CSP code sets t+0x5a4 bit 2)
    finish: [usize; 6],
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
            0x20 => a.truncate(3),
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
    fn add_torque(&mut self, torque: &Vec3f) {
        self.1.borrow_mut().push((0x20, words(torque).to_vec()));
    }
    fn get_hub_angular_velocity(&mut self) -> Vec3f {
        let mut r = [0f32; 3];
        unsafe {
            let f: extern "C" fn(usize, *mut f32) -> usize = std::mem::transmute(read::<usize>(read::<usize>(self.0) + 0x38));
            f(self.0, r.as_mut_ptr());
        }
        Vec3f::new(r[0], r[1], r[2])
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
        unsafe { read::<i32>(self.0 + 0x3d94) > read::<i32>(self.0 + 0x3e28) }
    }
    fn get_speed(&self) -> f32 {
        unsafe { read(self.0 + 0x3e90) }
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
    // piece 10's thermal step
    fn ambient_temperature(&self) -> f32 {
        self.engine(0x100)
    }
    fn road_temperature(&self) -> f32 {
        self.engine(0x104)
    }
    fn allow_tyre_blankets(&self) -> bool {
        self.engine::<u8>(0xb8) != 0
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
    // piece 10 runs acs's thermal step: buildTyre's links and the performance curve
    let m = &mut tyre.thermal_model;
    m.patches.clear();
    m.build_tyre(None);
    m.performance_curve = curve(t + 0x460);
    tyre
}
/// the builder's comparison with the game's car blocks, once
static BUILT: Mutex<Option<String>> = Mutex::new(None);
/// what [`force_path`] changed in the game: (address, old bytes), put back at the end break
static SAVED: Mutex<Vec<(usize, Vec<u8>)>> = Mutex::new(Vec::new());

/// `CSP_ORACLE_JOIN_OWN=1` (C5l Resume 43, B1): the blocks the driver reads are the builders', only
/// the Tyres' members (what the loop puts in from rustyAC's own tyre) are the game's
fn own() -> bool {
    std::env::var("CSP_ORACLE_JOIN_OWN").is_ok_and(|v| v == "1")
}

/// The Tyre's bytes `tyre_image::put` writes
fn members() -> Vec<bool> {
    let (mut a, mut b, mut t) = ([0u8; tyre_image::SIZE], [0xffu8; tyre_image::SIZE], VanillaTyre::new());
    tyre_image::put(&mut t, &mut a);
    tyre_image::put(&mut t, &mut b);
    a.iter().zip(b).map(|(x, y)| *x == y).collect()
}

/// B1's comparisons: the first step's lines, the last step's, and that step
static OWN_LINES: Mutex<(Vec<String>, Vec<String>, usize)> = Mutex::new((Vec::new(), Vec::new(), 0));

/// B1 (C5l Resume 43): the builders' images (`record::build` on a heap of their own, from the loaders'
/// port) put over the game's forgotten copies at the game's addresses, their pointers moved with
/// them, and compared with the game's bytes each step (the first and the last step's lines kept).
unsafe fn own_place(h: &mut Heap, e: usize, extended: &Extended, compounds: &[Compound]) {
    let Some(rec) = crate::rate::RECORD.lock().unwrap().0.clone() else { return };
    let mut b = Heap::default();
    let i = record::build(&mut b, &rec, extended, compounds);
    let obj = read::<usize>(e + 0x210);
    let base = read::<usize>(obj + 8);
    // (name, builder's address, game's, bytes, the game's bytes)
    let mut pairs = vec![("e".to_string(), i.e, e, record::SIZE, record::SIZE), ("obj".into(), i.obj, obj, b.image(i.obj).len(), 0x22a8)];
    let n = 0x5f8 * compounds.len();
    pairs.push(("entries".into(), i.entries, base, n, read::<usize>(obj + 0x10) - base));
    for (k, c) in compounds.iter().enumerate() {
        let (be, ge) = (i.entries + 0x5f8 * k, base + 0x5f8 * k);
        for (slot, data) in &c.vectors {
            pairs.push((format!("entry {k} +{slot:#x}"), b.ptr(be + slot), read(ge + slot), data.len(), span(ge + slot)));
        }
        for (w, t) in c.thermal.iter().enumerate() {
            let (bt, gt) = (b.ptr(be + 0xe8 + 8 * w), read::<usize>(ge + 0xe8 + 8 * w));
            pairs.push((format!("entry {k} thermal {w}"), bt, gt, t.bytes.len(), t.bytes.len()));
            pairs.push((format!("entry {k} thermal {w} layers"), b.ptr(bt + 0xe8), read(gt + 0xe8), 4 * t.layers.len(), 4 * read::<u32>(gt + 0xe8 + 12) as usize));
            for (slot, data) in &t.vectors {
                pairs.push((format!("entry {k} thermal {w} +{slot:#x}"), b.ptr(bt + slot), read(gt + slot), data.len(), span(gt + slot)));
            }
        }
    }
    // a builder's pointer into one of its blocks (or one past a vector's end) is the game's block's
    let moved = |v: usize| pairs.iter().find(|p| p.1 != 0 && p.2 != 0 && (p.1..=p.1 + p.3).contains(&v)).map(|p| p.2 + v - p.1);
    let mut lines = Vec::new();
    for (name, ba, ga, n, gn) in &pairs {
        if *ba == 0 || *ga == 0 || n != gn {
            lines.push(format!("  {name}: builder {n} bytes, game {gn} (at {ga:#x})"));
            continue;
        }
        let (img, w) = (&b.image(*ba)[..*n], &b.written(*ba)[..*n]);
        let mut out = img.to_vec();
        for o in (0..n.saturating_sub(7)).step_by(8).filter(|&o| w[o..o + 8].iter().all(|&x| x)) {
            if let Some(g) = moved(u64::from_le_bytes(img[o..o + 8].try_into().unwrap()) as usize) {
                out[o..o + 8].copy_from_slice(&(g as u64).to_le_bytes());
            }
        }
        let game = std::slice::from_raw_parts(*ga as *const u8, *n);
        let differ: Vec<usize> = (0..*n).filter(|&k| w[k] && out[k] != game[k]).collect();
        // every offset up to 64 (csp.sh checks each against +0x8cd060's two tables), else the first 8 and "..."
        let mut at: Vec<String> = differ.iter().take(if differ.len() <= 64 { 64 } else { 8 }).map(|k| format!("+{k:#x}")).collect();
        if differ.len() > 64 { at.push("...".into()); }
        lines.push(format!("  {name}: {n} bytes, built {}, differ {} {}", w.iter().filter(|&&x| x).count(), differ.len(), at.join(" ")));
        if h.holds(*ga, *n) {
            for k in (0..*n).filter(|&k| w[k]) {
                h.write(ga + k, &out[k..k + 1]);
            }
        }
    }
    // the axle tables (o+0x760, +0x8cd060 on the car's first step): tyre_grid::table from Tyres 0 and 2,
    // in the game's blocks (their pointers the game's: the builder's allocation)
    // +0x8cd060's two other tables (o+0x778, o+0x790): not ported, no piece reads them
    h.forget(obj + 0x778, 0x30);
    let rows = read::<usize>(obj + 0x760);
    if rows != 0 && h.holds(rows, 48) {
        let car = read::<usize>(e + 0x318);
        h.write(obj + 0x760, std::slice::from_raw_parts((obj + 0x760) as *const u8, 24));
        h.write(rows, std::slice::from_raw_parts(rows as *const u8, 48));
        for axle in 0..2 {
            let t = car + 0xb28 + 0x858 * 2 * axle;
            let table = tyre_grid::table(h.i32(obj + 0x74c), h.f32(obj + 0x758), read(t + 0xc), read(t + 0x10));
            let bytes: Vec<u8> = table.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
            let at = read::<usize>(rows + 24 * axle);
            let game = std::slice::from_raw_parts(at as *const u8, bytes.len());
            lines.push(format!("  axle {axle} rows: {} bytes, built {}, differ {}", bytes.len(), bytes.len(), (0..bytes.len()).filter(|&k| bytes[k] != game[k]).count()));
            if !h.holds(at, bytes.len()) {
                h.copy(at, game);
            }
            h.write(at, &bytes);
        }
    }
    let mut l = OWN_LINES.lock().unwrap();
    if l.0.is_empty() {
        l.0 = lines;
    }
    *OWN_PAIRS.lock().unwrap() = pairs.into_iter().filter(|p| p.1 != 0 && p.2 != 0 && p.3 == p.4).map(|p| (p.0, p.2, p.3)).collect();
}

/// The builders' blocks (name, the game's address, bytes) placed on the car's first step
static OWN_PAIRS: Mutex<Vec<(String, usize, usize)>> = Mutex::new(Vec::new());

/// The bytes the heap holds written in each of the builders' blocks against the game's now.
unsafe fn own_compare(h: &Heap, step: usize) {
    let mut lines = Vec::new();
    for (name, at, n) in OWN_PAIRS.lock().unwrap().iter() {
        if !h.holds(*at, *n) {
            lines.push(format!("  {name}: not on the heap"));
            continue;
        }
        let (img, w, game) = (&h.image(*at)[..*n], &h.written(*at)[..*n], std::slice::from_raw_parts(*at as *const u8, *n));
        let differ: Vec<usize> = (0..*n).filter(|&k| w[k] && img[k] != game[k]).collect();
        let mut first: Vec<String> = differ.iter().map(|k| format!("+{:#x}", k & !3)).collect();
        first.dedup();
        lines.push(format!("  {name}: {n} bytes, written {}, differ {} {}", w.iter().filter(|&&x| x).count(), differ.len(), first.join(" ")));
    }
    let mut l = OWN_LINES.lock().unwrap();
    (l.1, l.2) = (lines, step);
}

/// The driver's step, nanoseconds each, and of that the game's ray batch and track caster
static TIME: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());
static CALLED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// `f`, its time added to [`CALLED`]
fn timed<T>(f: impl FnOnce() -> T) -> T {
    let clock = std::time::Instant::now();
    let r = f();
    CALLED.fetch_add(clock.elapsed().as_nanos() as u64, Ordering::Relaxed);
    r
}

/// OWN's heap of the car (record e, the heap), from one wheel's step to the next
static OWN_HEAP: Mutex<Option<(usize, Heap)>> = Mutex::new(None);

/// A copy of the game's block at `at` on the heap; OWN after the car's first step: only a block the
/// heap does not hold yet (one the game made since), and that one unwritten (no builder made it)
unsafe fn fresh(h: &mut Heap, at: usize, n: usize, first: bool) {
    if !own() || first || !h.holds(at, n) {
        h.copy(at, std::slice::from_raw_parts(at as *const u8, n));
        if own() && !first {
            h.forget(at, n);
        }
    }
}

fn skip() -> bool {
    std::env::var("CSP_ORACLE_JOIN_SKIP").is_ok_and(|v| v == "1")
}

/// The builder's car blocks over the game's copies, compared with them (the bytes it writes and
/// record e's four links), then the game's four Tyres put in.
unsafe fn build(h: &mut Heap, e: usize, c: &CarImages, first: bool) {
    let sizes = [(c.car, 0x3ea0), (c.physics, 0x108), (c.avatar, 0x12a8)];
    // OWN: after the first step the car's blocks hold what the driver wrote (the Tyres' own bytes)
    for (at, n) in sizes.into_iter().filter(|_| first || !own()) {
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
    if own() && first {
        record::tyre_init(h, c);
        // acs's ray providers: the caller's (rustyAC's track), here the game's
        for at in (0..4).flat_map(|w| [c.tyre(w) + 0x5a8, c.tyre(w) + 0x620]) {
            h.write(at, std::slice::from_raw_parts(at as *const u8, 8));
        }
    }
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
    let mask = members();
    for w in 0..4 {
        let tyre = std::slice::from_raw_parts(c.tyre(w) as *const u8, 0x858);
        if !own() {
            h.write(c.tyre(w), tyre);
        }
        for i in (0..0x858).filter(|&i| own() && mask[i]) {
            h.write(c.tyre(w) + i, &tyre[i..i + 1]);
        }
    }
}

pub fn upto() -> usize {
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
/// piece 11's debug page values before the step (no float CSP writes there has these bits)
const UNSET: u32 = 0xffff_dead;

/// `CSP_ORACLE_JOIN_FORCE` at +0x6a582b (G7 part 2): a strut's or a multilink's kind (1, 3: no torque) made 0 on odd
/// steps, so the torque, its debug dot and the hub's torque call run.
pub unsafe fn force_kind(context: usize, step: usize) {
    let t = read::<usize>(context + 0xf0);
    if std::env::var_os("CSP_ORACLE_JOIN_FORCE").is_none() || step.is_multiple_of(2) || read::<usize>(t + 0x640) == 0 {
        return;
    }
    let susp = read::<usize>(read::<usize>(read::<usize>(t + 0x640) + 0x2c88) + 8 * read::<i32>(t + 0x628) as usize);
    if matches!(read::<u8>(susp + 0x36), 1 | 3) {
        *KIND.lock().unwrap() = Some((susp + 0x36, read::<u8>(susp + 0x36)));
        ((susp + 0x36) as *mut u8).write(0);
    }
}
/// `force_kind`'s byte and its kind, put back as the end break starts: the port's pieces before 11 run then
static KIND: Mutex<Option<(usize, u8)>> = Mutex::new(None);

/// What `force_air` put in for this step's G7 call: the altitude it read, whether the conditions were taken away
static AIR: Mutex<Option<(f32, bool)>> = Mutex::new(None);
/// `CSP_ORACLE_JOIN_AIR=1` (breaks +0x6a5483 and +0x6a549d, around G7's call of +0xb102a0): by step % 4 the
/// altitude global (+0x27fa4e0) NaN or 1500 m, or no conditions (+0x2814e40 null); put back at its return.
pub unsafe fn force_air(step: usize, before: bool) {
    let dll = crate::DLL_BASE.load(Ordering::Relaxed);
    let (alt, conds) = (dll + 0x27f_a4e0, dll + 0x281_4e40);
    let mut saved = AIR_SAVED.lock().unwrap();
    if !before {
        for (at, v) in saved.drain(..).rev() {
            std::ptr::copy_nonoverlapping(v.as_ptr(), at as *mut u8, v.len());
        }
        return;
    }
    let mut put = |at: usize, v: &[u8]| {
        saved.push((at, std::slice::from_raw_parts(at as *const u8, v.len()).to_vec()));
        std::ptr::copy_nonoverlapping(v.as_ptr(), at as *mut u8, v.len());
    };
    match step % 4 {
        1 => put(alt, &f32::NAN.to_le_bytes()),
        2 => put(alt, &1500f32.to_le_bytes()),
        3 => put(conds, &0usize.to_le_bytes()),
        _ => return,
    }
    *AIR.lock().unwrap() = Some((read(alt), read::<usize>(conds) == 0));
    AIR_FORCED.store(true, Ordering::Relaxed);
}
static AIR_FORCED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static AIR_SAVED: Mutex<Vec<(usize, Vec<u8>)>> = Mutex::new(Vec::new());

pub unsafe fn force_hysteresis(context: usize) {
    if let Ok(v) = std::env::var("CSP_ORACLE_JOIN_HYST") {
        ((read::<usize>(context + 0xa0) + 0x290) as *mut f32).write(v.parse().expect("CSP_ORACLE_JOIN_HYST"));
    }
}

/// The blocks the driver may have made (the vectors, the held list, the mix slot's object): what the
/// port's pointer holds against the game's, then the game's pointers on the heap, so the blocks that
/// hold them compare as they are. Returns the differences and how many moved.
unsafe fn follow(h: &mut Heap, e: usize, t: usize, w: usize, held: usize, meshes: &[usize], l: &mut tyre_driver::Locals) -> (Vec<String>, usize) {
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
    if upto() >= 10 {
        // (the tread's sectors: made by the sectors' heat on a car's first step)
        for (at, name) in [(t + 0x428, "thermal patches"), (obj + 0xf8 + 24 * w, "row 10 weights"), (obj + 0x98 + 24 * w, "row 10 triples"), (obj + 0x38 + 24 * w, "tread sectors")] {
            all.push((at, at, h.ptr(at + 8) - h.ptr(at), 3, name));
        }
    }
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
        if own() && p != g {
            // OWN: the driver's block goes where the game's is, so the next step reads it there
            let mine = h.image(p)[..n].to_vec();
            fresh(h, g, n, false);
            h.write(g, &mine);
        }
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
    let (Some((extended, compounds)), true, true) = (port.as_mut(), e != 0, car != 0) else { return };
    if upto() >= 5 && !crate::rays::ready(dll) {
        TALLY.lock().unwrap().get_or_insert_with(Tally::default).early += 1;
        return;
    }
    let w = read::<i32>(t + 0x628) as usize;
    if upto() >= 11 {
        let page = std::mem::transmute::<usize, extern "C" fn() -> usize>(dll + 0x72_d200)();
        for at in [0x184, 0x22d0] {
            ((page + at + 4 * w) as *mut u32).write(UNSET);
        }
    }
    force(e, read::<usize>(e + 0x210), w, step, compounds);
    force_path(dll, t, e, step);
    if std::env::var_os("CSP_ORACLE_JOIN_WET").is_some() {
        // 0.1 to 10 mm of water on the tyre
        ((t + 0x54) as *mut f32).write([0.0001, 0.0004, 0.0015, 0.01][step / 8 % 4]);
    }
    // OWN: the car's heap goes on from the step before (its blocks at the game's addresses)
    let kept = OWN_HEAP.lock().unwrap().take().filter(|k| own() && k.0 == e);
    let first = kept.is_none();
    let mut h = kept.map_or_else(Heap::default, |k| k.1);
    let mut blocks = Vec::new();
    let mut copy = |h: &mut Heap, at: usize, n: usize| {
        if at != 0 && !blocks.iter().any(|&(a, _)| a == at) {
            fresh(h, at, n, first);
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
    if own() && first {
        let at = |o: usize| read::<usize>(e + o);
        println!("OWN blocks: car {car:#x} e {e:#x} obj {obj:#x} entries {base:#x} filter {:#x} physics {physics:#x} avatar {avatar:#x} e+0x308 {:#x} e+0x310 {:#x} rows {:#x}", at(0x1f8), at(0x308), at(0x310), read::<usize>(obj + 0x760));
    }
    if physics != 0 && avatar != 0 {
        build(&mut h, e, &CarImages { car, physics, avatar }, first);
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
    // piece 10's: G7's volume holder of the axle (a curve, or none and a constant at +8)
    if upto() >= 10 {
        copy(&mut h, read::<usize>(read::<usize>(obj + 0x20) + 0x190 + 8 * (w / 2)), 0x10);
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
    // piece 10's: the thermal patches, row 10's weights and triples
    if upto() >= 10 {
        vectors.extend([t + 0x428, obj + 0xf8 + 24 * w, obj + 0x98 + 24 * w].map(|v| (read::<usize>(v), span(v))));
    }
    for &(at, n) in &vectors {
        if at != 0 {
            fresh(&mut h, at, n, first);
        }
    }
    if own() && first {
        // what the builders must make: every copy but the car's blocks
        for &(at, n) in blocks.iter().chain(&vectors).filter(|&&(at, n)| at != 0 && n != 0 && ![car, physics, avatar].contains(&at)) {
            h.forget(at, n);
        }
        own_place(&mut h, e, extended, compounds);
        if physics != 0 && avatar != 0 {
            record::link_car(&mut h, e, &CarImages { car, physics, avatar });
        }
        // the car's held lists (CSP's global): null until the cast's hysteresis makes them
        let game: Vec<u8> = std::slice::from_raw_parts(held as *const u8, 32).to_vec();
        h.write(held, &[0; 32]);
        OWN_LINES.lock().unwrap().0.push(format!("  held table: 32 bytes, built 32 (null), differ {}", game.iter().filter(|&&x| x != 0).count()));
    }
    if own() && w == 0 && !first {
        // CSP's hooks outside the joined pieces, after the step before's tyres: the step count and the
        // drivetrain's copy of the feedback torques
        record::count_step(&mut h, obj);
        record::drivetrain_copy(&mut h, obj, &CarImages { car, physics, avatar });
    }
    if own() && upto() >= 10 {
        // acs's thermal patches' temperature and input (+0x18, +0x1c of each 40 bytes at t+0x428): the
        // port's model's, as the Tyre's members, here the game's
        let p = read::<usize>(t + 0x428);
        for at in (p..read::<usize>(t + 0x430)).step_by(40).map(|a| a + 0x18) {
            h.write(at, std::slice::from_raw_parts(at as *const u8, 8));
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
        if upto() >= 11 {
            fns.push(slot(hub, 0x20));
        }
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
    let forced_kind = KIND.lock().unwrap().take().map(|(at, kind)| ((at as *mut u8).write(kind), 0).1);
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
    let trails = std::sync::Mutex::new(Trails(trails));
    let (rain, cars, feel, avatar) = crate::wet::world(dll, e);
    let (rain, cars, feel, avatar) = if crate::rays::own_track() { own_wet(car_of(t), (rain, cars, feel, avatar)) } else { (rain, cars, feel, avatar) };
    let (tyre, hub_, car_) = (RefCell::new(port_tyre(t)), RefCell::new(GameHub(read(t + 0x3a0), &mine)), RefCell::new(GameCar(read(t + 0x640), &mine)));
    let mut hub_body = 0usize;
    std::mem::transmute::<usize, extern "C" fn(usize, *mut usize) -> *mut usize>(dll + 0x5f_4420)(read::<usize>(t + 0x3a0), &mut hub_body);
    if own() {
        frame_tally(read::<usize>(rayproc_frame_slot(read::<usize>(t + 0x3a0)).unwrap_or(0)) != hub_body && hub_body != 0);
    }
    let turn = |at: usize| move |v: [f32; 3]| frame_turn(dll, hub_body, at, v);
    let (to_local, to_world) = (turn(0x68), turn(0x60));
    let cosmic = |f: [f32; 3], at: [f32; 3]| mine.borrow_mut().push((0x110, [f, at].concat().into_iter().map(f32::to_bits).collect()));
    let susp = read::<usize>(read::<usize>(read::<usize>(t + 0x640) + 0x2c88) + 8 * read::<i32>(t + 0x628) as usize);
    // piece 10's air: [[e+0x228]] (its +0x418 the place), the conditions, what CSP_ORACLE_JOIN_AIR forced
    let (place, conds, air) = (read::<usize>(read::<usize>(e + 0x228)), read::<usize>(dll + 0x281_4e40), AIR.lock().unwrap().take());
    let (car, caster, casts) = (read::<usize>(t + 0x640), read::<usize>(t + 0x5a8), std::cell::Cell::new(0));
    let env = Env {
        extended,
        compounds,
        road,
        global,
        shift,
        hub,
        grid,
        batch: &|rays| timed(|| if crate::rays::own_track() { crate::rays::own_batch(dll, rays) } else { crate::rays::port_batch(dll, rays) }),
        surface: &|mesh| if crate::rays::own_track() { crate::rays::own_surface(dll, mesh as usize, meshes[mesh as usize]) } else { crate::rays::surface(dll, meshes[mesh as usize]) },
        sine_normal,
        noise_on,
        held,
        hysteresis: if k >= 5 { read(rbp + 0x290) } else { 0.0 },
        friction: &|load| (d(&crate::dload::din(dll, t, false, load)), d(&crate::dload::din(dll, t, true, load))),
        ground: &|mesh| if crate::rays::own_track() { crate::rays::own_bytes(dll, crate::rays::own_surface_at(dll, mesh as usize)) } else { crate::rayproc::bytes200(crate::rayproc::surface(meshes[mesh as usize])) },
        extra: None,
        contacts: read::<u8>(dll + 0x280_3226) != 0,
        surface_at: &|mesh| if crate::rays::own_track() { crate::rays::own_surface_at(dll, mesh as usize) } else { crate::rayproc::surface(meshes[mesh as usize]) as u64 },
        sinks: &|s| if crate::rays::own_track() { crate::rays::own_sinks(dll, s) } else { read::<u8>(crate::post::entry(dll, s as usize) + 18) != 0 },
        track: &|o, d, len| timed(|| {
            casts.set(casts.get() + 1);
            // acs's own caster: surface, point, normal, hit
            let mut r = [0u32; 12];
            let f: extern "C" fn(usize, *const f32, *const f32, *mut u32, f32) = std::mem::transmute(read::<usize>(read::<usize>(caster) + 8));
            f(caster, o.as_ptr(), d.as_ptr(), r.as_mut_ptr(), len);
            let v = |k: usize| [r[k], r[k + 1], r[k + 2]].map(f32::from_bits);
            let game = (r[8] as u8 != 0).then(|| (r[0] as u64 | (r[1] as u64) << 32, v(2), v(5)));
            if crate::rays::own_track() { crate::rays::own_track_ray(dll, o, d, len, game) } else { game }
        }),
        to_local: &|v| frame_turn(dll, read::<usize>(car + 0x118), 0x68, v),
        end: EndEnv {
            tyre: &tyre,
            hub: &hub_,
            car: &car_,
            hub_body: (hub_body != 0).then_some((&to_local, &to_world)),
            bytes: &|s| if crate::rays::own_track() { crate::rays::own_bytes(dll, s) } else { crate::rayproc::bytes200(s as usize) },
            entry: &|index| if crate::rays::own_track() { crate::rays::own_entry(dll, index) } else {
                let at = if index < read::<u32>(dll + 0x281_7398) { read::<usize>(dll + 0x281_73a0) + 48 * index as usize } else { dll + 0x274_6210 };
                std::ptr::read_unaligned(at as *const [u8; 48])
            },
            cosmic: (read::<u8>(susp + 0x36) == 5 && read::<u8>(read::<usize>(susp + 0x78)) != 0).then_some(&cosmic),
            rain,
            cars: &cars,
            trails: &trails,
            feel,
            avatar,
            finish: FinishEnv {
                brakes_limit: read::<u8>(dll + 0x280_3206) != 0,
                altitude: air.map_or_else(|| if crate::rays::own_track() { crate::rays::own_altitude(dll, read(dll + 0x27f_a4e0)) } else { read(dll + 0x27f_a4e0) }, |a| a.0),
                conditions: (conds != 0 && !air.is_some_and(|a| a.1)).then(|| [read(conds + 0x100), read(conds + 0x104), read(conds + 0x164)]),
                y: read(place + 0x41c),
                height: &|| {
                    let hook: extern "C" fn(usize, *const [f32; 3]) -> f32 = std::mem::transmute(dll + 0x115_0ae0);
                    hook(read(read::<usize>(place + 0x320) + 0xf80), (place + 0x418) as *const [f32; 3])
                },
                volume: &|p| {
                    let o = read::<usize>(e + 0x210);
                    let holder = read::<usize>(read::<usize>(o + 0x20) + 0x190 + 8 * (read::<i32>(t + 0x628) / 2) as usize);
                    let value: extern "C" fn(usize, *const [f32; 2]) -> f32 = std::mem::transmute(dll + 0x14a_6100);
                    value(read(holder), &p)
                },
                tagged: &|c| crate::dload::tagged(dll, c),
                kind: forced_kind.unwrap_or(read(susp + 0x36)),
                axis: &|| {
                    let f: extern "C" fn(usize, *mut f32, *mut f32) -> usize = std::mem::transmute(read::<usize>(read::<usize>(susp) + 0xa8));
                    let (mut a, mut b) = ([0f32; 3], [0f32; 3]);
                    f(susp, a.as_mut_ptr(), b.as_mut_ptr());
                    b
                },
                travel: &|| {
                    let f: extern "C" fn(usize) -> *const f32 = std::mem::transmute(read::<usize>(read::<usize>(susp) + 0x48));
                    *f(susp)
                },
            },
        },
    };
    let mix_before = h.ptr(e + 0x338 + 8 * h.i32(t + 0x628) as usize);
    let clock = std::time::Instant::now();
    let mut l = tyre_driver::step(&mut h, &env, t, e, dt, k - skip() as usize);
    let took = clock.elapsed().as_nanos() as u64;
    TIME.lock().unwrap().push((took, CALLED.swap(0, Ordering::Relaxed)));
    let (vectors, moves) = follow(&mut h, e, t, read::<i32>(t + 0x628) as usize, held, &meshes, &mut l);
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
        let (game, port) = (crate::wet::trail_words(dll), &trails.lock().unwrap().0);
        bad.extend((0..game.len()).filter(|&i| game[i] != port[i]).take(4).map(|i| format!("trail word {i:#x} {:#x}/{:#x}", game[i], port[i])));
    }
    if k >= 10 && !l.row8 {
        match l.finished {
            Some(f) => {
                let page = std::mem::transmute::<usize, extern "C" fn() -> usize>(dll + 0x72_d200)();
                let w = read::<i32>(t + 0x628) as usize;
                let mut want = vec![("slip", page + 0x194 + 4 * w, f.out.slip_deg)];
                if let Some(d) = f.out.debug {
                    want.extend([("+0x174", page + 0x174 + 4 * (w / 2), d[0]), ("+0x17c", page + 0x17c + 4 * (w / 2), d[1]), ("+0x2460", page + 0x2460 + 4 * w, d[2])]);
                }
                if let Some(s) = f.sectors {
                    want.extend([("sum", page + 0xf8 + 4 * w, s.sum), ("weight", page + 0x118 + 4 * w, s.weight)]);
                    want.extend(s.average.map(|a| ("average", page + 0x108 + 4 * w, a)));
                }
                bad.extend(want.iter().filter(|(_, at, v)| read::<u32>(*at) != v.to_bits()).map(|(n, at, v)| format!("debug page {n} (CSP/port) {:#x}/{:#x}", read::<u32>(*at), v.to_bits())));
            }
            None => bad.push("piece 10 did not run".into()),
        }
    }
    if k >= 11 && !l.row8 {
        let page = std::mem::transmute::<usize, extern "C" fn() -> usize>(dll + 0x72_d200)();
        let w = read::<i32>(t + 0x628) as usize;
        // (`enter` put UNSET there: a value the port does not write shows)
        for (v, at, n) in [(l.debug_dot, 0x184, "dot"), (l.debug_travel, 0x22d0, "travel")] {
            let csp = read::<u32>(page + at + 4 * w);
            if csp != v.map_or(UNSET, f32::to_bits) {
                bad.push(format!("debug page {n} (CSP/port) {csp:#x}/{:#x}", v.map_or(UNSET, f32::to_bits)));
            }
        }
    }
    let locals = bad.len();
    bad.extend(vectors);
    for (at, n) in blocks {
        let g = std::slice::from_raw_parts(at as *const u8, n);
        // the raw image: the builder's blocks hold bytes it never wrote (the guard is for the driver's reads)
        let (p, w) = (&h.image(at)[..n], &h.written(at)[..n]);
        // OWN: only the bytes on the heap (the driver's, the builders' and rustyAC's), not the game's own
        let diff: Vec<String> = (0..n).step_by(4).filter(|&i| g[i..(i + 4).min(n)] != p[i..(i + 4).min(n)] && (!own() || w[i..(i + 4).min(n)].contains(&true))).take(6).map(|i| if i + 4 > n { format!("+{i:#x}") } else { format!("+{i:#x} {:x}/{:x}", u32::from_le_bytes(g[i..i + 4].try_into().unwrap()), u32::from_le_bytes(p[i..i + 4].try_into().unwrap())) }).collect();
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
    if let (true, Some(f)) = (k >= 10, l.finished) {
        let blanket = h.u8(t + 0x64c) != 0;
        [f.out.debug.is_some(), f.sectors.is_some(), f.sectors.is_some_and(|s| s.average.is_some()), blanket, AIR_FORCED.swap(false, Ordering::Relaxed), k >= 11 && l.debug_dot.is_some()].iter().enumerate().for_each(|(k, &r)| tally.finish[k] += r as usize);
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
    if own() {
        own_compare(&h, step);
        *OWN_HEAP.lock().unwrap() = Some((e, h));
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
        let caught = if upto() < 10 { caught } else { format!("{caught}; G7 debug page {}, sectors' heat {}, its average {}, blankets on {}, air forced {}", t.finish[0], t.finish[1], t.finish[2], t.finish[3], t.finish[4]) };
        let caught = if upto() < 11 { caught } else { format!("{caught}; torque {}", t.finish[5]) };
        format!("{caught}; WHEEL_CAR_CONTACTS (off) is the open part: its contact source is not ported; load-curve splines built {}; {}", t.splines, names.iter().zip(t.process).map(|(n, c)| format!("{n} {c}")).collect::<Vec<_>>().join(", "))
    };
    let o = OWN_LINES.lock().unwrap();
    let own = if o.0.is_empty() { String::new() } else { format!("B1 builders (record::build) against the game, first step:\n{}\nB1 builders at step {}:\n{}\n", o.0.join("\n"), o.2, o.1.join("\n")) };
    let time = TIME.lock().unwrap();
    let mut line = format!("driver step time a wheel over {}:", time.len());
    for (name, mut ns) in [("whole", time.iter().map(|t| t.0).collect::<Vec<_>>()), ("the game's ray batch and track caster", time.iter().map(|t| t.1).collect()), ("the port alone", time.iter().map(|t| t.0 - t.1).collect())] {
        ns.sort_unstable();
        let at = |q: usize| ns.get(ns.len() * q / 100).map_or(0.0, |&v| v as f64 / 1e3);
        line += &format!(" {name} median {:.1} us, 90% {:.1} us, 99% {:.1} us, longest {:.1} us;", at(50), at(90), at(99), ns.last().map_or(0.0, |&v| v as f64 / 1e3));
    }
    let f = FRAMES.lock().unwrap();
    let ww = WET_WORLD.lock().unwrap();
    let frames = if f[0] + f[2] + f[4] == 0 { String::new() } else { format!("B2 frames: hub bodies {} ({} differ), turns {} ({} differ), other slots {}\n", f[0], f[1], f[2], f[3], f[4]) };
    let frames = if ww.0[0] == 0 { frames } else { format!("{frames}B2 wet world: {} ({} differ)\n{}", ww.0[0], ww.0[1], ww.1) };
    let own = format!("{own}{line}\n{frames}{}", crate::rays::own_line());
    format!("{built}{own}tyre step join ({what}): {} checks over {} steps (wheel speed changed in {}), {} differ{caught}\n{}", t.checks, t.steps, t.moving, t.wrong, t.lines.iter().map(|l| format!("{l}\n")).collect::<String>())
}

/// B2's frames: how many hub bodies +0x5f4420's port picked (and how many differently), the
/// turns done with rustyAC's transforms on the body's R, how many differed, how many slots were not
/// the two known (left to the game)
static FRAMES: Mutex<[usize; 5]> = Mutex::new([0; 5]);
fn frame_tally(wrong: bool) {
    let mut f = FRAMES.lock().unwrap();
    f[0] += 1;
    f[1] += wrong as usize;
}
/// +0x5f4420's port: the hub body's slot in the suspension by its type byte (+54)
unsafe fn rayproc_frame_slot(s: usize) -> Option<usize> {
    match read::<u8>(s + 54) {
        1 | 2 | 5 => Some(s + 64),
        3 => Some(s + 96),
        4 => Some(s + 56),
        _ => None,
    }
}
/// a body's vector turn (vtable +0x68 world to local, +0x60 local to world): the game's call; under
/// OWN rustyAC's (core_body's) on the body's R (its +0x48, +0x158), counted against the game's
unsafe fn frame_turn(dll: usize, body: usize, at: usize, v: [f32; 3]) -> [f32; 3] {
    let slot = read::<usize>(read::<usize>(body) + at);
    let f: extern "C" fn(usize, *mut f32, *const f32) -> *mut f32 = std::mem::transmute(slot);
    let mut game = [0f32; 3];
    f(body, game.as_mut_ptr(), v.as_ptr());
    if !own() {
        return game;
    }
    use rustyac_physics::csp::core_body::{vector_from_world, vector_to_world};
    let r: [f64; 12] = read(read::<usize>(body + 0x48) + 0x158);
    let x = rustyac_physics::vecmath::Vec3f::new(v[0], v[1], v[2]);
    let mine = match slot - dll {
        0x93_4ec0 => vector_from_world(&r, &x),
        0x93_4f90 => vector_to_world(&r, &x),
        _ => {
            FRAMES.lock().unwrap()[4] += 1;
            return game;
        }
    };
    let mine = [mine.x, mine.y, mine.z];
    let mut f = FRAMES.lock().unwrap();
    f[2] += 1;
    f[3] += (mine.map(f32::to_bits) != game.map(f32::to_bits)) as usize;
    mine
}

unsafe fn car_of(t: usize) -> usize {
    read::<usize>(t + 0x640)
}

/// B2's wet world from rustyAC's side, counted against the game's (`wet::world`): no rain (rustyAC
/// has no CSP weather), the exponent's three debug-page globals at their image values (+0x27462a8:
/// 0, 0.001, 0.0005), no water source. The cars' places stay the game's: CSP takes them from its car
/// avatars (+0x28213d8, each [[a]+0x1168]+0x1120), which csp_oracle's game has none of (empty list),
/// so what rustyAC would give there cannot be compared here.
/// shortcut: the places are the game's (empty), upgrade with a game side that has car avatars
static WET_WORLD: Mutex<([usize; 2], String)> = Mutex::new(([0; 2], String::new()));
unsafe fn own_wet(_car: usize, game: crate::wet::World) -> crate::wet::World {
    let mine: crate::wet::World = (0.0, game.1.clone(), [0.0, 0.001, 0.0005], None);
    let mut w = WET_WORLD.lock().unwrap();
    w.0[0] += 1;
    if format!("{mine:?}") != format!("{game:?}") {
        w.0[1] += 1;
        if w.0[1] <= 2 {
            w.1 += &format!("  wet world: mine {mine:?}, game {game:?}\n");
        }
    }
    mine
}
