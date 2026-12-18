// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 40, piece 9 of the tyre step's driver (+0x6a449b to the step's common end
//! +0x6a511d): G5 (`tyre_end::contact`) with a contact, G6 without. Between them they call acs's own
//! addGroundContact and addTyreForces on the Tyre for a tyre of VERSION below 10 (the BDC cars), with CSP's
//! hooks inside the second ([`Hooks`]): getDY / getDX, getCorrectedD, SCTM::solve and the dirt step with
//! the wet grip (its camber hook hands over to acs's there: no record on the thread). From VERSION 10 on row 7 is CSP's (`tyre_contact`) and the force
//! call is row 8, not ported.

use super::heap::{Heap, Mem};
use super::lut2d::{build2d, get2d};
use super::sctm::{self, Map, SolveEnv};
use super::tyre_cast::{sine_noise, Surface};
use super::tyre_contact::{self, Route};
use super::tyre_d::{corrected_d, CorrectedIn};
use super::tyre_driver::{unproven, Env, Locals};
use super::tyre_end::{self, no_contact, ContactCalls, ContactIn, ForceCall, Frame, Ground, CLEARED};
use super::tyre_forces::{step_dirty_level, Dirty, DirtyCalls, DirtyIn};
use super::tyre_image;
use super::tyre_proc::{f, Mix};
use super::tyre_slip::{self, slip_vel, SlipOut};
use super::tyre_wet::{wet_grip, Trails, WetEnv};
use crate::vecmath::{Mat44f, Vec3f};
use crate::tyre::{ForceHooks, SurfaceDef, Suspension, ThermalHooks, TyreCar, TyreModelInput, VanillaTyre, VanillaTyreThermalModel};
use super::tyre_finish::{self, Calls, FinishIn, FinishOut, TorqueCalls, TorqueIn, TorqueOut, Wheel};
use super::tyre_heat::{add_thermal_input, step_grip, HeatIn};
use super::tyre_sectors::{sectors, SectorsIn};
use super::tyre_therm::{self, SectorsDebug};
use std::cell::{Cell, RefCell};

/// What piece 9 reads or calls that is not on the heap.
pub struct EndEnv<'a> {
    /// the port's tyre: its curves and thermal patches (its members are taken from the image and put back)
    pub tyre: &'a RefCell<VanillaTyre>,
    pub hub: &'a RefCell<dyn Suspension + 'a>,
    pub car: &'a RefCell<dyn TyreCar + 'a>,
    /// the hub body's worldToLocalNormal / localToWorldNormal (+0x5f4420), none without a hub body
    pub hub_body: Option<(Frame<'a>, Frame<'a>)>,
    /// a surface's 200 bytes, and CSP's table entry for a surface index (+0x28173a0 + 48·index)
    pub bytes: &'a dyn Fn(u64) -> Mix,
    pub entry: &'a dyn Fn(u32) -> [u8; 48],
    /// a cosmic suspension with its +0x78 flag: its call for the contact force (slot +0x110: force, point)
    pub cosmic: Option<&'a dyn Fn([f32; 3], [f32; 3])>,
    /// the wet grip's: see [`WetEnv`]
    pub rain: f32,
    pub cars: &'a [[f32; 3]],
    pub trails: &'a std::sync::Mutex<Trails>,
    pub feel: [f32; 3],
    pub avatar: Option<[f32; 2]>,
    /// piece 10's: see [`FinishEnv`]
    pub finish: FinishEnv<'a>,
}

/// What piece 10 (G7 part 1) reads or calls that is not on the heap.
pub struct FinishEnv<'a> {
    /// PhysicsEngine's brakes-limit byte (+0x2803206)
    pub brakes_limit: bool,
    /// +0xb102a0's inputs as G7 calls it (flag 1): the altitude global (+0x27fa4e0), the conditions'
    /// ambient, road and wind (none: 20, 20, 0), the y of [[e+0x228]]+0x418 and the plane's height there
    /// (+0x1150ae0; 0.5 without the object)
    pub altitude: f32,
    pub conditions: Option<[f32; 3]>,
    pub y: f32,
    pub height: &'a dyn Fn() -> f32,
    /// +0x14a6100 on the volume holder's table at the point (not ported)
    pub volume: &'a dyn Fn([f32; 2]) -> f32,
    /// the thread's scale for a tagged curve (+0x5ad680), by the curve's address
    pub tagged: &'a dyn Fn(usize) -> Option<f32>,
    /// piece 11's: the wheel's suspension (the car's +0x2c88): its type (+0x36), vtable +0xa8's second
    /// vector and +0x48's float (its matrix, angular velocity and torque are `hub`'s)
    pub kind: u8,
    pub axis: &'a dyn Fn() -> [f32; 3],
    pub travel: &'a dyn Fn() -> f32,
}

fn v3(v: [f32; 3]) -> Vec3f {
    Vec3f::new(v[0], v[1], v[2])
}
fn a3(v: &Vec3f) -> [f32; 3] {
    [v.x, v.y, v.z]
}

/// The Tyre's image taken into the port's tyre, or put back.
fn take(h: &Heap, t: usize, tyre: &mut VanillaTyre) {
    // unchecked: take reads only the members `put` writes, not the padding between them
    tyre_image::take(h.image(t)[..tyre_image::SIZE].try_into().unwrap(), tyre);
}
fn put(h: &mut Heap, t: usize, tyre: &mut VanillaTyre) {
    tyre_image::put(tyre, h.view_mut(t, tyre_image::SIZE).try_into().unwrap());
}

/// The acs `SurfaceDef` fields the force call reads (grip +0x90, dirt +0x98, granularity +0xb8)
fn surface_def(m: &Mix) -> SurfaceDef {
    SurfaceDef { grip_mod: f(m, 0x90), dirt_additive_k: f(m, 0x98), granularity: f(m, 0xb8), ..SurfaceDef::default() }
}

/// The compound's thermal object of the wheel answers the grip (+0x6ad250, +0x68fd60): its map or byte +0xac
fn thermal_grip(h: &Heap, o: usize, w: usize) -> bool {
    let at = h.ptr(h.ptr(o + 0x20) + 0xe8 + 8 * w);
    h.i32(o + 0x238) > 0 && at != 0 && (h.ptr(at + 0x320) != 0 || h.u8(at + 0xac) != 0)
}

/// The acs getCorrectedD hook's inputs on the Tyre for `d`
fn corrected_in(h: &Heap, o: usize, t: &VanillaTyre, d: f32, store: bool) -> CorrectedIn {
    let wear = &t.model_data.wear_curve;
    CorrectedIn {
        d,
        thermal: t.thermal_model.is_active,
        extended: thermal_grip(h, o, t.index as usize),
        grip: t.thermal_model.thermal_mult_d,
        references: wear.references().to_vec(),
        values: wear.values().to_vec(),
        tagged: None,
        virtual_km: t.status.virtual_km,
        store,
    }
}

/// +0x8cae80 on the object `o`, its answer for [`tyre_slip::write`]
fn slip(h: &Heap, env: &Env, o: usize, w: usize, index: usize, [a3, speed, exponent]: [f32; 3]) -> SlipOut {
    let mut i = tyre_slip::read_in(h, o, w, a3, speed, exponent);
    if exponent == 2.0 && a3 == 0.0 && speed == 0.0 {
        i = no_contact(i);
    }
    if i.count > 3 && thermal_grip(h, o, w) {
        static ONCE: std::sync::Once = std::sync::Once::new();
        unproven(&ONCE, "the layered thermals' grip answer +0x8eed90 is not ported: 1");
        i.layered = Some(1.0);
    }
    slip_vel(&env.compounds[index], &i)
}

fn slip_write(h: &mut Heap, o: usize, w: usize, out: &SlipOut) {
    if tyre_slip::write(h, o, w, out) {
        static ONCE: std::sync::Once = std::sync::Once::new();
        unproven(&ONCE, "+0x8cae80's smoothing vector (USE ENABLE_COMPONENT_SLIP_VEL) changed its length: not grown");
    }
}

/// CSP's hooks inside acs's addTyreForces, on the heap the step runs on.
struct Hooks<'h, 'a> {
    h: &'h mut Heap,
    env: &'h Env<'a>,
    call: &'h ForceCall<u64>,
    t: usize,
    e: usize,
    o: usize,
    w: usize,
    index: usize,
}

impl Hooks<'_, '_> {
    /// the grip (+0x90) of the surface at t+0x410
    fn surface_grip(&self) -> f32 {
        match self.call.t410 {
            Ground::Mix => f(self.call.mix.as_ref().expect("the mix is made"), 0x90),
            Ground::Surface(s) => f(&(self.env.end.bytes)(s.expect("CSP reads the surface here")), 0x90),
        }
    }
}

impl ForceHooks for Hooks<'_, '_> {
    fn d(&mut self, load: f32) -> (f32, f32) {
        (self.env.friction)(load)
    }

    fn corrected_d(&mut self, t: &mut VanillaTyre, d: f32) -> f32 {
        let (d, wear) = corrected_d(&corrected_in(self.h, self.o, t, d, true));
        if let Some(wear) = wear {
            t.status.wear_mult = wear;
        }
        d
    }

    fn solve(&mut self, t: &mut VanillaTyre) {
        // read with a thermal grip answer only
        let surface = if thermal_grip(self.h, self.o, self.w) { self.surface_grip() } else { 0.0 };
        let (h, o, w) = (&mut *self.h, self.o, self.w);
        if !sctm::detour(Some([h.ptr(self.e + 0x318) != 0, o != 0])) {
            return;
        }
        put(h, self.t, t);
        // acs sets the first six; the rest is what row 7 saved of the step's xmm12 (1.0) and xmm11 in those
        // stack words (docs/csp/core.md "C5l Resume 40")
        let s = &t.status;
        let input = TyreModelInput {
            load: s.load,
            slip_angle_rad: s.slip_angle_rad,
            slip_ratio: (s.angular_velocity * s.effective_radius + t.road_velocity_x) / t.road_velocity_x.abs(),
            camber_rad: s.camber_rad,
            speed: t.total_hub_velocity,
            u: 1.0,
            tyre_index: 1.0f32.to_bits() as i32,
            cp_length: 0.0,
            grain: 0.0,
            blister: 0.0,
            pressure_ratio: self.call.tilted.unwrap_or(f32::from_bits(0x7fff_ffff)),
            use_simple_model: self.call.tilted.is_none(),
        };
        let model = self.t + 0x660;
        let compound = &self.env.compounds[self.index];
        let holders = [0x278, 0x268, 0x218, 0x208].map(|slot| compound.maps.iter().find(|m| m.0 == slot + 8 * (w / 2)).map(|m| m.1.as_ref()));
        let tables = holders.map(|m| m.flatten().map(|t| (build2d(&t.keys, &t.values), [0x50, 0x54].map(|a| f32::from_le_bytes(t.head[a..a + 4].try_into().unwrap())))));
        let evals = tables.each_ref().map(|t| move |x: f32, y: f32| t.as_ref().map_or(0.0, |(g, offset)| get2d(g, *offset, [x, y])));
        let entry = h.ptr(o + 0x20);
        let maps = std::array::from_fn(|k| {
            holders[k].map(|table| match table {
                // a holder without a table: its constant at +8
                None => Map::Constant(h.f32(h.ptr(entry + [0x278, 0x268, 0x218, 0x208][k] + 8 * (w / 2)) + 8)),
                Some(t) => Map::Table { y0: t.keys[0][1], eval: &evals[k] },
            })
        });
        let slipped = RefCell::new(None);
        let env = self.env;
        let data = &t.model_data;
        let solved = {
            let h = &*h;
            let solve = SolveEnv {
                lut: &|slot| tyre_slip::lut(compound, slot),
                curve: &|at| {
                    let c = match at - model {
                        0x40 => &data.dy_load_curve,
                        0xc0 => &data.dx_load_curve,
                        _ => &data.d_camber_curve,
                    };
                    (c.references().to_vec(), c.values().to_vec(), None)
                },
                maps,
                surface: surface * env.end.car.borrow().dynamic_grip_level(),
                slip: &|ratio, speed, exponent| {
                    let out = slip(h, env, o, w, self.index, [ratio, speed, exponent]);
                    let pair = out.out;
                    *slipped.borrow_mut() = Some(out);
                    pair
                },
            };
            sctm::solve_at(h, &solve, [model, self.e, self.t], input, &mut |_| ())
        };
        if let Some(out) = slipped.into_inner() {
            slip_write(h, o, w, &out);
        }
        for (at, v) in sctm::solve_writes(model, o, w, &solved) {
            h.set_f32(at, v);
        }
        take(h, self.t, t);
    }

    fn dirty(&mut self, t: &mut VanillaTyre, hub: &mut dyn Suspension) {
        let grip = self.surface_grip();
        let (h, env, o, at) = (&mut *self.h, self.env, self.o, self.t);
        put(h, at, t);
        let track = env.end.car.borrow().dynamic_grip_level();
        let i = DirtyIn {
            ext: true,
            b2280: h.u8(o + 0x2280 + self.w) != 0,
            wet: h.u8(self.e + 0xb4) != 0,
            grip: track,
            g104: env.road,
            m: [h.f32(o + 0x21c0 + 4 * self.w), h.f32(o + 0x21d0 + 8 * self.w), h.f32(o + 0x21d4 + 8 * self.w)],
        };
        let words = [0x300, 0x304, 0x308, 0x31c, 0x320].map(|k| at + k);
        let mut d = Dirty {
            t300: h.f32(words[0]),
            t304: h.f32(words[1]),
            t308: h.f32(words[2]),
            t31c: h.f32(words[3]),
            t320: h.f32(words[4]),
            t58: h.i32(at + 0x58),
            t628: h.i32(at + 0x628),
            t62c: h.f32(at + 0x62c),
            car: h.ptr(at + 0x640) != 0,
            t41a: h.u8(at + 0x41a),
            t5a4: h.u8(at + 0x5a4),
        };
        let hub = RefCell::new(hub);
        let wet = WetEnv {
            dy: &|load| (env.friction)(load).0,
            surface: &|_| grip,
            grip: track,
            rain: env.end.rain,
            cars: env.end.cars,
            trails: env.end.trails,
            feel: env.end.feel,
            avatar: env.end.avatar,
            push: &|force, pos| hub.borrow_mut().add_force_at_pos(&v3(force), &v3(pos), false, true),
        };
        let forces = |d: &mut Dirty, h: &mut Heap| {
            for (at, v) in words.into_iter().zip([d.t300, d.t304, d.t308, d.t31c, d.t320]) {
                h.set_f32(at, v);
            }
        };
        let run = RefCell::new(&mut *h);
        step_dirty_level(&mut d, &i, DirtyCalls {
            // acs's own step has run
            acs: &mut |_| (),
            wet: &mut |d| {
                let h = &mut **run.borrow_mut();
                forces(d, h);
                wet_grip(h, &wet, o, at);
                [d.t300, d.t304, d.t308, d.t31c, d.t320] = words.map(|at| h.f32(at));
            },
        });
        forces(&mut d, h);
        take(h, at, t);
    }
}

/// Row 7 (+0x6a70c0) on t+0x3f4 and t+0x400
#[allow(clippy::too_many_arguments)]
fn ground_contact(h: &mut Heap, env: &Env, t: usize, e: usize, o: usize, index: usize, pos: [f32; 3], normal: [f32; 3]) {
    let mut hub = env.end.hub.borrow_mut();
    let mut tyre = env.end.tyre.borrow_mut();
    take(h, t, &mut tyre);
    if h.i32(t + 0x58) < 10 {
        tyre.add_ground_contact(&v3(pos), &v3(normal), &mut *hub);
        put(h, t, &mut tyre);
        return;
    }
    let car = h.ptr(t + 0x640);
    let Mat44f { m } = hub.get_hub_world_matrix();
    let load = &tyre.model_data.dy_load_curve;
    // getCorrectedD(1.0, &t+0x39c)
    let (corrected, wear) = corrected_d(&corrected_in(h, o, &tyre, 1.0, true));
    if let Some(wear) = wear {
        h.set_f32(t + 0x39c, wear);
    }
    let i = ContactIn7 {
        pos,
        normal,
        frame: std::array::from_fn(|k| m[k / 4][k % 4]),
        velocity: a3(&hub.get_point_velocity(&v3(pos))),
        corrected_d: corrected,
        grip_scale: env.end.car.borrow().dynamic_grip_level(),
        route: if env.end.cosmic.is_some() {
            Route::Cosmic
        } else if h.i32(car + 0x3d10) != 0 {
            Route::Torque
        } else {
            Route::Plain
        },
        curve: tyre_contact::LoadCurve { scale: 0.0, exponent: 0.0, reference: 0.0, references: load.references().to_vec(), values: load.values().to_vec() },
        ..contact_in7()
    };
    let (i, mut s) = tyre_contact::with_mem(h, t, e, o, i);
    let out = tyre_contact::contact(Some((env.extended, &env.compounds[index])), &i, &mut s);
    tyre_contact::write(h, t, o, &s, &out);
    match out.force {
        None => {}
        Some((force, Route::Torque, torque)) => hub.add_local_force_and_torque(&v3(force), &v3(torque), &Vec3f::default()),
        Some((force, Route::Cosmic, _)) => (env.end.cosmic.expect("the route says so"))(force, pos),
        Some((force, ..)) => hub.add_force_at_pos(&v3(force), &v3(pos), tyre.driven, true),
    }
}

use tyre_contact::ContactIn as ContactIn7;
fn contact_in7() -> ContactIn7 {
    ContactIn7 {
        wheel: 0, dt: 0.0, pos: [0.0; 3], normal: [0.0; 3], frame: [0.0; 16], velocity: [0.0; 3], object: None, corrected_d: 0.0, grip_scale: 0.0,
        t10: 0.0, t14: 0.0, t18: 0.0, t44: 0.0, t78: 0.0, t94: 0.0, ta8: 0.0, t2fc: 0.0, t348: 0.0, t378: 0.0, t614: 0.0, t678: 0.0, t588: [0.0; 6],
        external: None, car: true, route: Route::Plain,
        curve: tyre_contact::LoadCurve { scale: 0.0, exponent: 0.0, reference: 0.0, references: Vec::new(), values: Vec::new() },
        e28: 0.0, e4d0: 0.0, e4e0: 0.0, e20f0: 0.0, e_velocity: [0.0; 3],
    }
}

/// Piece 9. Without a contact G6, else G5. False when it stopped at the force call: row 8 (a tyre of
/// VERSION 10 or more) is not ported, the Tyre is as it was just before that call.
pub fn end(h: &mut Heap, env: &Env, t: usize, w: usize, index: usize, dt: f32, l: &mut Locals) -> bool {
    let e = l.e;
    let o = h.ptr(e + 0x210);
    if !l.found {
        for (at, n) in CLEARED {
            h.write(t + at, &[0; 8][..n]);
        }
        let out = slip(h, env, o, w, index, [0.0, 0.0, 2.0]);
        slip_write(h, o, w, &out);
        return true;
    }
    let pointer = |s: u64| (s != 0).then_some(s);
    let slot_at = e + 0x338 + 8 * w;
    let mut slot = pointer(h.u64(slot_at)).map(|at| {
        let mut m = [0; 200];
        h.bytes(at as usize, &mut m);
        m
    });
    h.set_ptr(t + 0x410, l.surface as usize);
    let i = tyre_end::with_mem(h, t, e, w, ContactIn {
        point: l.point,
        up: [l.hub[4], l.hub[5], l.hub[6]],
        hub: [l.hub[12], l.hub[13], l.hub[14]],
        grid: l.n > 0 || l.m > 0,
        p: l.dir,
        mixing: l.mix != 0,
        surface: pointer(l.surface),
        noise_done: l.mode != 0,
        dt,
        hub_set: l.hub_set != 0,
        ..ContactIn::default()
    });
    let (stopped, tilted) = (Cell::new(false), Cell::new(false));
    let heap = RefCell::new(&mut *h);
    let put3 = |h: &mut Heap, at: usize, v: [f32; 3]| (0..3).for_each(|k| h.set_f32(t + at + 4 * k, v[k]));
    let out = tyre_end::contact(&i, l.normal, &mut slot, ContactCalls {
        hub_body: env.end.hub_body,
        bytes: env.end.bytes,
        map: &mut |_| heap.borrow().u8(o + 0x2280 + w) != 0,
        entry: env.end.entry,
        noise: &|m, point| {
            let e = (env.end.entry)(u32::from_le_bytes(m[124..128].try_into().unwrap()));
            let s = Surface {
                sin_height: f(m, 168),
                sin_length: f(m, 172),
                granularity: f(m, 184),
                kind: e[14] as i8,
                noise_ok: e[17] != 0,
                sinks: e[18] != 0,
                octaves: e[15] as i8,
                persistence: f32::from_le_bytes(e[8..12].try_into().unwrap()),
            };
            sine_noise(heap.borrow().f32(t + 0x10), env.noise_on, env.sine_normal, &s, point, &mut [0.0; 3])
        },
        contact: &mut |pos, normal| {
            let h = &mut **heap.borrow_mut();
            put3(h, 0x3f4, pos);
            put3(h, 0x400, normal);
            ground_contact(h, env, t, e, o, index, pos, normal);
            h.f32(t + 0x338)
        },
        forces: &mut |call| {
            tilted.set(call.tilted.is_some());
            if call.v10 {
                static ONCE: std::sync::Once = std::sync::Once::new();
                unproven(&ONCE, "addTyreForcesV10 (row 8, +0x6a84a0) is not ported: no tyre forces");
                stopped.set(true);
                return;
            }
            let h = &mut **heap.borrow_mut();
            let surface = surface_def(&match call.ground {
                Ground::Mix => call.mix.expect("the mix is made"),
                Ground::Surface(s) => (env.end.bytes)(s.expect("acs reads the surface here")),
            });
            let mut tyre = env.end.tyre.borrow_mut();
            take(h, t, &mut tyre);
            let under = match call.t410 {
                Ground::Mix => surface,
                Ground::Surface(s) => surface_def(&(env.end.bytes)(s.expect("acs reads the surface here"))),
            };
            tyre.surface_def = Some(under);
            let car = env.end.car.borrow();
            let mut hooks = Hooks { h, env, call, t, e, o, w, index };
            tyre.add_tyre_forces(&v3(call.point), &v3(call.normal), &surface, call.dt, &mut *env.end.hub.borrow_mut(), Some(&*car), Some(&mut hooks));
            put(hooks.h, t, &mut tyre);
            if tyre.surface_def.is_some_and(|s| s.grip_mod != under.grip_mod) {
                static ONCE: std::sync::Once = std::sync::Once::new();
                unproven(&ONCE, "a granular surface (none is loaded): its grip of 1 kept for this step only");
            }
        },
        body: (&|| a3(&env.end.car.borrow_mut().body_get_velocity()), &|| env.end.car.borrow_mut().body_get_mass()),
    });
    if let Some(m) = slot {
        let mut at = h.ptr(slot_at);
        if at == 0 {
            at = h.alloc(200);
            h.set_ptr(slot_at, at);
        }
        h.write(at, &m);
        if out.t410 == Ground::Mix {
            h.set_ptr(t + 0x410, at);
        }
    }
    (l.normal, l.tilted) = (out.normal, tilted.get());
    put3(h, 0x3f4, out.t3f4);
    put3(h, 0x400, out.t400);
    if let Some(noise) = out.noise {
        let sum = h.f32(o + 0x2240 + 4 * w);
        h.set_f32(o + 0x2240 + 4 * w, noise + sum);
    }
    for (at, v) in [(0x480, out.rate[0]), (0x470, out.rate[1]), (0x460, out.rate[2])] {
        h.set_f32(o + at + 4 * w, v);
    }
    if stopped.get() {
        return false;
    }
    if let Some(force) = out.damping {
        env.end.car.borrow_mut().body_add_force_at_local_pos(&v3(force), &Vec3f::default());
    }
    true
}

/// The thermal patches' temperature and input (+0x18, +0x1c of each 40 bytes at t+0x428) between the
/// heap and the port's model (its links are the port's own: `buildTyre`'s).
fn patches(h: &mut Heap, t: usize, m: &mut VanillaTyreThermalModel, out: bool) {
    let p = h.ptr(t + 0x428);
    assert_eq!((h.ptr(t + 0x430) - p) / 40, m.patches.len(), "the thermal patches");
    for (k, x) in m.patches.iter_mut().enumerate() {
        let at = p + 40 * k + 0x18;
        if out {
            h.set_f32(at, x.t);
            h.set_f32(at + 4, x.input_t);
        } else {
            (x.t, x.input_t) = (h.f32(at), h.f32(at + 4));
        }
    }
}

/// MSVC's `_Calculate_growth`: half as much again, at least `want`
fn growth(cap: usize, want: usize) -> usize {
    (cap + cap / 2).max(want)
}

/// The `std::vector` at `v` (elements of `size` bytes) set to `data`: `assign(n, 0)` then written, or with
/// `push` `clear` and a `push_back` each; MSVC's growth either way (row 10's two vectors).
fn set_vector(h: &mut Heap, v: usize, data: &[u8], size: usize, push: bool) {
    let n = data.len() / size;
    let (mut begin, mut cap) = (h.ptr(v), (h.ptr(v + 16) - h.ptr(v)) / size);
    if push {
        for len in 0..n {
            if len == cap {
                cap = growth(cap, len + 1);
                // (the elements are written once below)
                begin = super::tyre_driver::moved(h, begin, cap * size, 0);
            }
        }
    } else if n > cap {
        cap = growth(cap, n);
        if begin != 0 {
            h.free(begin);
        }
        begin = h.alloc(cap * size);
    }
    if n > 0 {
        h.write(begin, data);
    }
    h.set_ptr(v, begin);
    h.set_ptr(v + 8, begin + n * size);
    h.set_ptr(v + 16, begin + cap * size);
}

/// CSP's hooks in acs's stepThermalModel on a record with no thermal block (its +0x238 is 0: the BDC
/// cars): addThermalInput's body (+0x6ae3f0); the step hook (+0x6adb60) runs acs's step, then puts the
/// practical temperature (+0x6ad790: acs's without a block) at +0xc8 and the grip curve there at +0xc4;
/// the blankets (+0x6a6fe0) set the temperature through setTemperature's hook (+0x6adcc0, mask 15).
struct Thermal<'h, 'a> {
    h: &'h mut Heap,
    env: &'h Env<'a>,
    car: &'h dyn TyreCar,
    t: usize,
    e: usize,
    blocks: i32,
}

impl ThermalHooks for Thermal<'_, '_> {
    fn add_input(&mut self, m: &mut VanillaTyreThermalModel, xpos: f32, pressure_rel: f32, temp: f32) {
        let model = self.t + 0x420;
        let mut code = [0; 2];
        self.h.bytes(model + 0xde, &mut code);
        let i = HeatIn { elements: m.elements, stripes: m.stripes, phase: m.phase, spread_k: m.camber_spread_k, car: self.h.ptr(model + 0xd0) != 0, road_code: u16::from_le_bytes(code), road: self.env.road, xpos, pressure: pressure_rel, temp };
        let mut inputs: Vec<f32> = m.patches.iter().map(|p| p.input_t).collect();
        add_thermal_input(&i, &mut inputs);
        m.patches.iter_mut().zip(inputs).for_each(|(p, x)| p.input_t = x);
    }
    fn step(&mut self, m: &mut VanillaTyreThermalModel, dt: f32, angular_speed: f32, camber_rad: f32) {
        if self.blocks != 0 {
            static ONCE: std::sync::Once = std::sync::Once::new();
            unproven(&ONCE, "CSP's thermal step with thermal blocks: acs's kept");
        }
        m.step(dt, angular_speed, camber_rad, Some(self.car));
        let practical = m.get_practical_temp(camber_rad);
        let c = &m.performance_curve;
        m.thermal_mult_d = step_grip(practical, 0.0, c.references(), c.values(), (self.env.end.finish.tagged)(self.t + 0x460));
        m.practical_temp = practical;
    }
    fn blankets(&mut self, t: &mut VanillaTyre) {
        put(self.h, self.t, t);
        let v = tyre_therm::blankets(self.h, self.t, self.e);
        take(self.h, self.t, t);
        if let Some(v) = v {
            if self.blocks >= 1 {
                static ONCE: std::sync::Once = std::sync::Once::new();
                unproven(&ONCE, "the blankets' temperature on CSP's thermal objects");
            }
            t.thermal_model.set_temperature(v);
        }
    }
}

/// What piece 10 leaves besides the heap: G7's own outputs (its debug page values) and the sectors' heat's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finished {
    pub out: FinishOut,
    pub sectors: Option<SectorsDebug>,
}

/// Piece 10 (+0x6a511d to +0x6a582b): G7 part 1 (`tyre_finish::finish`) on the heap's Tyre, every call the
/// port's: acs's stepRotationMatrix, stepGrainBlister and stepFlatSpot on the port's tyre, row 10 into the
/// record's vectors, the thermal step's body with acs's stepThermalModel under CSP's hooks ([`Thermal`])
/// and the sectors' heat, the air's pressure. The record's torque is used up (+0x2270 0), the brake goes to +0x2120.
pub fn finish(h: &mut Heap, env: &Env, t: usize, e: usize, dt: f32, l: &Locals) -> Finished {
    let (o, w) = (h.ptr(e + 0x210), h.i32(t + 0x628) as usize);
    let f = &env.end.finish;
    let i = tyre_finish::with_mem(h, t, e, FinishIn { cosmic: env.end.cosmic.is_some(), brakes_limit: f.brakes_limit, dt, locals: l.saved, ..FinishIn::default() });
    let blocks = h.i32(o + 0x238);
    let heap = RefCell::new(h);
    let sectors_debug = Cell::new(None);
    // a call of acs's on the port's tyre: the Tyre in and out through the image
    let acs = |wh: &mut Wheel, f: &dyn Fn(&mut VanillaTyre, &dyn TyreCar)| {
        let h = &mut **heap.borrow_mut();
        wh.store(h, t);
        let mut tyre = env.end.tyre.borrow_mut();
        take(h, t, &mut tyre);
        f(&mut tyre, &*env.end.car.borrow());
        put(h, t, &mut tyre);
        *wh = Wheel::load(h, t);
    };
    let mut wh = Wheel::load(*heap.borrow(), t);
    macro_rules! not_ported {
        ($what:expr) => {{
            static ONCE: std::sync::Once = std::sync::Once::new();
            unproven(&ONCE, $what);
        }};
    }
    let out = tyre_finish::finish(
        &mut wh,
        &i,
        Calls {
            cosmic_speed: &mut |_| not_ported!("the cosmic suspension's own wheel speed (+0x69e640's cosmic path)"),
            override_curve: &|_, x| {
                not_ported!("the tyre tester's curves (e+0x308)");
                x
            },
            rotation: &mut |wh| acs(wh, &|t, car| t.step_rotation_matrix(dt, Some(car))),
            tail: &mut |wh| {
                let h = &mut **heap.borrow_mut();
                wh.store(h, t);
                let (_, weights, triples) = sectors(&SectorsIn { length: h.f32(o + 0x270 + 4 * w), radius: h.f32(t + 0x10), angle: h.f64(t + 0x440), n: h.i32(t + 0x420), m: h.i32(t + 0x424) });
                set_vector(h, o + 0xf8 + 24 * w, &weights.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>(), 4, false);
                set_vector(h, o + 0x98 + 24 * w, &triples.iter().flatten().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>(), 12, true);
                *wh = Wheel::load(h, t);
            },
            thermal: &mut |wh| {
                let h = &mut **heap.borrow_mut();
                wh.store(h, t);
                tyre_therm::body(h, t, e, dt, &mut || env.hub, &mut |h, call| match call {
                    tyre_therm::Call::Vanilla => {
                        let mut tyre = env.end.tyre.borrow_mut();
                        take(h, t, &mut tyre);
                        patches(h, t, &mut tyre.thermal_model, false);
                        let car = env.end.car.borrow();
                        tyre.step_thermal_model(dt, Some(&*car), Some(&mut Thermal { h, env, car: &*car, t, e, blocks }));
                        put(h, t, &mut tyre);
                        patches(h, t, &mut tyre.thermal_model, true);
                    }
                    tyre_therm::Call::Sectors => {
                        // getCurrentCPTemp's hook is acs's own with three thermal blocks or fewer
                        if blocks > 3 {
                            not_ported!("the weight's cp temperature on CSP's thermal layers");
                        }
                        sectors_debug.set(tyre_therm::sector_heat(h, o, t, dt, |h| tyre_therm::weight(h, o, t, || env.end.tyre.borrow().thermal_model.get_current_cp_temp(h.f32(t + 0x2f0)))));
                    }
                    _ => not_ported!("CSP's own thermal step (a record with thermal blocks)"),
                });
                *wh = Wheel::load(h, t);
            },
            air: &mut || {
                let [ambient, road, wind] = f.conditions.unwrap_or([20.0, 20.0, 0.0]);
                super::air::pressure(f.altitude, f.y, ambient, road, wind, (f.height)())
            },
            volume: &|p| {
                not_ported!("the volume holder's table (+0x14a6100): the game's");
                (f.volume)(p)
            },
            override_pressure: &|x| {
                not_ported!("the tyre tester's pressure (e+0x308)");
                x
            },
            grain: &mut |wh| acs(wh, &|t, car| t.step_grain_blister(dt, t.total_hub_velocity, Some(car))),
            flat_spot: &mut |wh| acs(wh, &|t, car| t.step_flat_spot(dt, t.total_hub_velocity, Some(car))),
        },
    );
    let h = heap.into_inner();
    wh.store(h, t);
    h.set_f32(o + 0x2270 + 4 * w, 0.0);
    h.set_f32(o + 0x2120 + 4 * w, out.brake);
    Finished { out, sectors: sectors_debug.get() }
}

/// Piece 11 (+0x6a582b to +0x6a5bda): G7 part 2 (`tyre_finish::torque`) on the heap's Tyre: the wheel's spin
/// torque on its suspension (`hub.add_torque`, vtable +0x20) and into record e's +0x498 + 12·wheel. r13 here is
/// rbp+0x258 (reloaded at +0x6a4ec6 / +0x6a504a): the hub the prologue swapped out, put back in the Tyre's +0x3a0. A cosmic suspension's calls are not ported.
pub fn torque(h: &mut Heap, env: &Env, t: usize, e: usize, l: &Locals) -> TorqueOut {
    let (car, w) = (h.ptr(t + 0x640), h.i32(t + 0x628) as usize);
    let f = &env.end.finish;
    let has_car = car != 0 && e != 0;
    if has_car && f.kind == 5 {
        static ONCE: std::sync::Once = std::sync::Once::new();
        unproven(&ONCE, "G7 part 2 on a cosmic suspension");
    }
    let i = TorqueIn { has_car, held: l.hub_set, kind: f.kind, wheel_bodies: env.end.cosmic.is_some(), split: None, car_3e34: if car != 0 { h.f32(car + 0x3e34) } else { 0.0 }, debug: e != 0 && h.i32(e + 0xb0) == 0 };
    let mut wh = Wheel::load(h, t);
    let hub = &env.end.hub;
    let out = tyre_finish::torque(
        &mut wh,
        &i,
        TorqueCalls {
            axis: &mut || (f.axis)(),
            matrix: &mut || {
                let m = hub.borrow_mut().get_hub_world_matrix().m[0];
                [m[0], m[1], m[2]]
            },
            angular: &mut || a3(&hub.borrow_mut().get_hub_angular_velocity()),
            apply: &mut |v| hub.borrow_mut().add_torque(&v3(v)),
            split: &mut |_| {},
            hub: &mut || 0.0,
            angles: &mut || [0.0; 2],
            travel: &mut || (f.travel)(),
        },
    );
    wh.store(h, t);
    if let Some(v) = out.torque {
        h.write(e + 0x498 + 12 * w, &v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>());
    }
    out
}
