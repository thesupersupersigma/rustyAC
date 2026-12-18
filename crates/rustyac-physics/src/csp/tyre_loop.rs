// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 47 (B3): CSP's record tyre step (+0x6a0570, `tyre_driver::step`) in rustyAC's own
//! car loop, for a car.ini `VERSION=extended-N` car on CSP's core (`--csp --csp-core`). At car load
//! the loaders and B1's builders ([`CspTyres::load`]); on the car's first step the Tyres' images, the
//! thermal patches and the axle rows; each wheel's step the driver on that heap with B2's `Env` from
//! rustyAC's own track ([`TrackSide`]), where acs's `Tyre::step` would run. csp_oracle's OWN join
//! (`join.rs`, `rays.rs` `own_*`) proves the same calls against the game (docs/csp/core.md C5l
//! Resumes 43 to 46).
//!
//! CSP's config bytes are their defaults (general.ini `[PHYSICS_EXPERIMENTS_DONE]` keys true,
//! `ODE_BATCH_RAYCAST=0`, `INTEL_EMBREE_ROBUST=0`, `WHEEL_CAR_CONTACTS=0`, `[PHYSICS_EXPERIMENTS]
//! EXTRA_CONTACT_POINTS=1` (+0x8bbf40's promotion: a missing `LATERAL_RAYS` is 3), no winter, no ice).
//! shortcut: the user's extension/config/general.ini is not read; read it when a row needs another value.

use super::heap::{Heap, Mem};
use super::record::{self, CarFields, CarImages};
use super::surfaces::Table;
use super::tyre_cast::{Hit, Ray, Surface};
use super::tyre_compound::Compound;
use super::tyre_d::{d, DIn};
use super::tyre_driver::{self, unproven, Env};
use super::tyre_end::Frame;
use super::tyre_ext::Extended;
use super::tyre_force::{EndEnv, FinishEnv};
use super::tyre_proc::{Mix, TrackHit};
use super::tyre_wet::Trails;
use super::{inipp, inipp_lua, tyre_compound, tyre_gen, tyre_grid, tyre_image};
use crate::track::Track;
use crate::tyre::{Suspension, TyreCar, VanillaTyre};
use crate::vecmath::Vec3f;
use rustyac_ode::csp_ray::{Scene, TraceMesh};
use std::cell::RefCell;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// The track's side of the step, once a track: the Embree scene of CSP's ray meshes, CSP's surface
/// table and the air's altitude (`rays.rs` `with_own` in csp_oracle).
pub struct TrackSide {
    scene: Scene,
    table: Table,
    altitude: f32,
}

impl std::fmt::Debug for TrackSide {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("TrackSide").field("entries", &self.table.entries.len()).field("altitude", &self.altitude).finish_non_exhaustive()
    }
}

impl TrackSide {
    pub fn of(track: &Track) -> Result<&Arc<TrackSide>, String> {
        track.csp_tyres.get_or_init(|| TrackSide::new(track).map(Arc::new)).as_ref().map_err(Clone::clone)
    }

    fn new(track: &Track) -> Result<TrackSide, String> {
        let rays = super::core_track::build(track).rays;
        let trace: Vec<Option<TraceMesh>> = rays.iter().map(|r| Some(TraceMesh { vertices: &r.vertices, indices: &r.indices, two_sided: r.two_sided })).collect();
        let scene = Scene::new(c"threads=1", false, &trace)?;
        let folder = &track.data_folder;
        let ac = folder.ancestors().find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("content"))).and_then(Path::parent).unwrap_or(Path::new(""));
        let mut manager = crate::track::surfaces::SurfacesManager::with_wall();
        let mut table = Table::default();
        for path in [ac.join("system/data/surfaces.ini"), folder.join("data/surfaces.ini")] {
            table.load(&mut manager, &path, &inipp::parse(&std::fs::read(&path).unwrap_or_default()), false)?;
        }
        let ini = crate::data::ini::IniReader::load(&folder.join("data/surfaces.ini")).ok();
        let key = ini.as_ref().and_then(|i| [("_EXTENSION", "PIT_ALTITUDE"), ("ALTITUDE", "BASE")].into_iter().find(|(s, k)| i.has_key(s, k)).map(|(s, k)| i.get_string(s, k)));
        let pit_y = track.helper_nodes.iter().find(|n| n.name == "AC_PIT_0").map(|n| n.world.m[3][1]);
        let altitude = super::air::track_altitude(key.as_deref(), &track.name, &track.config, pit_y);
        Ok(TrackSide { scene, table, altitude })
    }

    /// The table entry of a mesh's surface (its SurfaceDef +124).
    fn index(&self, track: &Track, mesh: usize) -> u32 {
        self.table.index.get(&track.surfaces[mesh].key).copied().unwrap_or(0)
    }

    fn entry(&self, index: u32) -> [u8; 48] {
        // shortcut: past the table's end CSP reads its default entry (+0x2746210), here entry 0 (WALL); no own surface's index is past it
        self.table.entries.get(index as usize).copied().unwrap_or(self.table.entries[0])
    }
}

/// A surface's id for the step: the mesh's index + 1 (CSP's is the mesh's pointer; 0 is none).
fn id(mesh: usize) -> u64 {
    mesh as u64 + 1
}

/// CSP's water trails of every car (+0x8cc4c0's list): CSP writes them from its workers with no lock;
/// here a lock around a rear wheel's two calls on them only (around the whole wheel step it put every
/// car of the pool behind one another: 20 cars took 20 times one). Without rain a wheel lays no water and
/// reads none (`Trails::cleared` is 0), so the cars' order on the pool changes no bit. Their places by car
/// index (car+0x1120).
static TRAILS: Mutex<Trails> = Mutex::new(Trails(Vec::new()));
static PLACES: Mutex<Vec<[f32; 3]>> = Mutex::new(Vec::new());

/// One car's CSP tyre state: the heap the driver runs on, with record e, its object and the car's blocks.
pub struct CspTyres {
    heap: Heap,
    e: usize,
    obj: usize,
    car: CarImages,
    held: usize,
    extended: Extended,
    compounds: Vec<Compound>,
    track: Arc<TrackSide>,
    first: bool,
    /// Tyre+0x829 (the Tyre init hook +0x69de90): tyres.ini `[_EXTENSION] SMOOTH_LOAD_SENS`, default on
    smooth: bool,
    index: usize,
    /// the body's position as CSP's `Car::step` wrapper takes it at the step's start ([[e+0x228]]+0x418)
    pub place: Vec3f,
}

/// What one wheel's step reads of rustyAC's car beside its Tyre.
pub struct Wheel<'a> {
    pub index: usize,
    pub dt: f32,
    pub tyre: &'a RefCell<VanillaTyre>,
    pub hub: &'a RefCell<dyn Suspension + 'a>,
    pub car: &'a RefCell<dyn TyreCar + 'a>,
    /// the car body's worldToLocalNormal; the hub body's worldToLocalNormal / localToWorldNormal
    pub to_local: Frame<'a>,
    pub hub_body: Option<(Frame<'a>, Frame<'a>)>,
    /// the hub's world matrix, the suspension's type byte (+0x36), its steer basis' second vector and travel
    pub hub_matrix: [f32; 16],
    pub kind: u8,
    pub axis: [f32; 3],
    pub travel: f32,
    /// ambient, road, wind; the air's ground plane (`CarAir::plane`)
    pub weather: [f32; 3],
    pub plane: [f32; 4],
    pub track: &'a Track,
}

impl CspTyres {
    /// The loaders (csp_oracle's `ext_compare`) and B1's builders for the car at `data_path`
    /// (`<ac>/content/cars/<car>/data`), the `index`-th car of the session.
    /// `None` for a car CSP does not extend (+0x914710).
    pub fn load(data_path: &Path, track: &Track, index: usize) -> Result<Option<CspTyres>, String> {
        let car = data_path.parent().ok_or("a car data folder")?;
        let car_id = car.file_name().ok_or("a car folder")?.to_string_lossy().into_owned();
        let ac = car.ancestors().nth(3).ok_or("the car sits in content/cars")?;
        let std = inipp_lua::ini_std(&ac.join("dwrite.dll")).ok_or_else(|| format!("{}: CSP's dwrite.dll (INIpp's Lua library)", ac.display()))?;
        let ini = |file: &str| -> Result<inipp::Sections, String> {
            let text = crate::data::read(&data_path.join(file))?.unwrap_or_default();
            inipp::parse_lua(&text, &std).ok_or_else(|| format!("{car_id}: {file} does not parse as CSP reads it"))
        };
        let (mut tyres, susp) = (ini("tyres.ini")?, ini("suspensions.ini")?);
        if !tyre_gen::generate(&mut tyres, &ini("car.ini")?, &car_id, false, false) {
            return Ok(None);
        }
        let extended = Extended::load(&tyres, &susp, false, true);
        if extended.header_version >= 10 {
            // shortcut: row 8 (addTyreForcesV10, +0x6a84a0) is not ported and would leave the car with no tyre
            // forces; such a car keeps acs's tyre step until row 8 is in (C5l Resume 48)
            eprintln!("CSP tyre step: {car_id}'s tyres are VERSION {} (row 8, addTyreForcesV10, not ported): acs's tyre step instead", extended.header_version);
            return Ok(None);
        }
        let smooth = super::tyre_ext::values(&tyres, "_EXTENSION", "SMOOTH_LOAD_SENS").is_none_or(|v| inipp::truthy(v.first()));
        let file = |name: &str| crate::data::read(&data_path.join(name)).ok().flatten();
        // shortcut: AC's isTyreLegal answers yes (no race restricts the compounds); upgrade with the server's LEGAL_TYRES
        let compounds = tyre_compound::load(&tyres, extended.header_version, extended.thermal_version, &|_| true, &file);
        let turbo = ini("engine.ini")?.iter().any(|(name, _)| name.as_slice() == b"TURBO_0");
        let image = record::image(&tyres, &susp, 0, true, turbo);
        let mut heap = Heap::default();
        let i = record::build(&mut heap, &image, &extended, &compounds);
        let c = record::car_images(&mut heap, i.e);
        let held = heap.alloc(32);
        heap.write(held, &[0; 32]);
        let track = TrackSide::of(track)?.clone();
        Ok(Some(CspTyres { heap, e: i.e, obj: i.obj, car: c, held, extended, compounds, track, first: true, smooth, index, place: Vec3f::default() }))
    }

    /// Before the car's tyres, once a step: the car's fields (`state`: its `CarPhysicsState::to_game_bytes`)
    /// and its place; on the first step the Tyres' images, acs's ray providers, the thermal patches'
    /// arrays and the axle rows (+0x8cd060 on the car's first step: `tyre_grid::table` from Tyres 0 and 2).
    pub fn prepare(&mut self, fields: &CarFields, state: &[u8], tyres: &mut [VanillaTyre]) {
        record::put_car(&mut self.heap, &self.car, fields, state);
        {
            let mut places = PLACES.lock().unwrap();
            if places.len() <= self.index {
                places.resize(self.index + 1, [0.0; 3]);
            }
            places[self.index] = [self.place.x, self.place.y, self.place.z];
        }
        if !std::mem::take(&mut self.first) {
            return;
        }
        let h = &mut self.heap;
        for (w, tyre) in tyres.iter_mut().enumerate() {
            let t = self.car.tyre(w);
            tyre_image::put(tyre, h.view_mut(t, tyre_image::SIZE).try_into().unwrap());
            // acs's rayCollisionProvider and rayCaster: rustyAC's track answers through the Env
            h.set_ptr(t + 0x5a8, 1);
            h.set_ptr(t + 0x620, 1);
            h.write(t + 0x829, &[self.smooth as u8]);
            let n = 40 * tyre.thermal_model.patches.len();
            let p = h.alloc(n.max(1));
            h.write(p, &vec![0; n]);
            for (k, v) in [p, p + n, p + n].into_iter().enumerate() {
                h.set_ptr(t + 0x428 + 8 * k, v);
            }
        }
        let rows = h.alloc(48);
        for (k, v) in [rows, rows + 48, rows + 48].into_iter().enumerate() {
            h.set_ptr(self.obj + 0x760 + 8 * k, v);
        }
        for axle in 0..2 {
            let t = self.car.tyre(2 * axle);
            let table = tyre_grid::table(h.i32(self.obj + 0x74c), h.f32(self.obj + 0x758), h.f32(t + 0xc), h.f32(t + 0x10));
            let bytes: Vec<u8> = table.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
            let at = h.alloc(bytes.len().max(1));
            h.write(at, &bytes);
            for (k, v) in [at, at + bytes.len(), at + bytes.len()].into_iter().enumerate() {
                h.set_ptr(rows + 24 * axle + 8 * k, v);
            }
        }
    }

    /// After the car's tyres: CSP's `Car::stepComponents` hook counts the step (o+0x2040).
    pub fn after_tyres(&mut self) {
        record::count_step(&mut self.heap, self.obj);
    }

    /// After acs's drivetrain step: CSP's `Drivetrain::step` hook copies each Tyre's feedback torque.
    pub fn after_drivetrain(&mut self, tyres: &[VanillaTyre]) {
        for (w, tyre) in tyres.iter().enumerate() {
            self.heap.set_f32(self.car.tyre(w) + 0x334, tyre.status.feedback_torque);
        }
        record::drivetrain_copy(&mut self.heap, self.obj, &self.car);
    }

    /// One wheel's step: the Tyre's members onto the heap, the driver's eleven pieces, the members back.
    pub fn step(&mut self, w: &Wheel) {
        let (t, track, side) = (self.car.tyre(w.index), w.track, self.track.clone());
        {
            let mut tyre = w.tyre.borrow_mut();
            tyre_image::put(&mut tyre, self.heap.view_mut(t, tyre_image::SIZE).try_into().unwrap());
            patches(&mut self.heap, t, &mut tyre, true);
        }
        let h = &self.heap;
        // getDY / getDX's inputs (`tyre_d::d`): the Tyre's members, the port's load curves
        let din = |curve: &crate::curve::Curve, lin: usize, pw: usize| {
            RefCell::new(DIn {
                load: 0.0,
                blister: h.f64(t + 0x370),
                spline: h.u8(t + 0x829) != 0,
                references: curve.references().to_vec(),
                values: curve.values().to_vec(),
                tagged: None,
                d0: h.f32(t + lin),
                d1: h.f32(t + lin + 4),
                ls_mult: h.f32(t + pw),
                ls_exp: h.f32(t + pw + 4),
            })
        };
        let (dy, dx) = {
            let tyre = w.tyre.borrow();
            (din(&tyre.model_data.dy_load_curve, 0x5c, 0x238), din(&tyre.model_data.dx_load_curve, 0x64, 0x240))
        };
        let cars = PLACES.lock().unwrap().clone();
        {
            let mut trails = TRAILS.lock().unwrap();
            let size = Trails::new(cars.len()).0.len();
            if trails.0.len() < size {
                trails.0.resize(size, 0);
            }
        }
        let (place, plane) = (self.place, w.plane);
        let bytes = |s: u64| super::surfaces::def_image(&track.surfaces[s as usize - 1], side.index(track, s as usize - 1));
        let env = Env {
            extended: &self.extended,
            compounds: &self.compounds,
            road: w.weather[1],
            // CSP's +0x2746f90: its image value 0 (shortcut: its writers not looked for; upgrade if a row differs at the grid's gate)
            global: false,
            shift: true,
            hub: w.hub_matrix,
            grid: true,
            batch: &|rays: &[Ray]| {
                let rays: Vec<_> = rays.iter().map(|r| ([r[0], r[1], r[2]], [r[3], r[4], r[5]], r[6])).collect();
                side.scene.tyre_rays(&rays).1.into_iter().map(|h| Hit { mesh: h.mesh, normal: h.normal, distance: h.distance }).collect()
            },
            surface: &|mesh| {
                let s = &track.surfaces[mesh as usize];
                let e = side.entry(side.index(track, mesh as usize));
                let d = &s.surface_def;
                Some(Surface {
                    sin_height: d.sin_height,
                    sin_length: d.sin_length,
                    granularity: d.granularity,
                    kind: e[14] as i8,
                    noise_ok: e[17] != 0,
                    sinks: e[18] != 0,
                    octaves: e[15] as i8,
                    persistence: f32::from_le_bytes(e[8..12].try_into().unwrap()),
                })
            },
            sine_normal: true,
            noise_on: true,
            held: self.held,
            hysteresis: 0.0,
            friction: &|load| {
                dy.borrow_mut().load = load;
                dx.borrow_mut().load = load;
                (d(&dy.borrow()), d(&dx.borrow()))
            },
            ground: &|mesh| bytes(id(mesh as usize)),
            extra: None,
            contacts: false,
            surface_at: &|mesh| id(mesh as usize),
            sinks: &|s| side.entry(side.index(track, s as usize - 1))[18] != 0,
            track: &|o, d, len| -> TrackHit<u64> {
                let core = track.csp_core().expect("CSP's core of the track");
                core.tyre_ray(o, d, len).map(|h| (id(h.mesh.expect("a track mesh")), h.point, h.normal))
            },
            to_local: w.to_local,
            end: EndEnv {
                tyre: w.tyre,
                hub: w.hub,
                car: w.car,
                hub_body: w.hub_body,
                bytes: &|s| -> Mix { bytes(s) },
                entry: &|index| side.entry(index),
                cosmic: None,
                // rustyAC has no rain; the exponent's debug-page globals at their image values; no water source
                rain: 0.0,
                cars: &cars,
                trails: &TRAILS,
                feel: [0.0, 0.001, 0.0005],
                avatar: None,
                finish: FinishEnv {
                    brakes_limit: true,
                    altitude: side.altitude,
                    conditions: Some(w.weather),
                    y: place.y,
                    height: &|| super::air::plane_height(&plane, &place),
                    // G7 reads the holder's constant itself; this is only a PRESSURE_GAIN_MAP's 2D table
                    volume: &|_| {
                        static ONCE: std::sync::Once = std::sync::Once::new();
                        unproven(&ONCE, "a PRESSURE_GAIN_MAP 2D table (+0x14a6100) is not ported: 1");
                        1.0
                    },
                    tagged: &|_| None,
                    kind: w.kind,
                    axis: &|| w.axis,
                    travel: &|| w.travel,
                },
            },
        };
        tyre_driver::step(&mut self.heap, &env, t, self.e, w.dt, 11);
        let mut tyre = w.tyre.borrow_mut();
        tyre_image::take(self.heap.image(t)[..tyre_image::SIZE].try_into().unwrap(), &mut tyre);
        patches(&mut self.heap, t, &mut tyre, false);
    }
}

/// The thermal patches' temperature and input (+0x18, +0x1c of each 40 bytes at t+0x428), onto the
/// heap (`out`) or back into the port's model.
fn patches(h: &mut Heap, t: usize, tyre: &mut VanillaTyre, out: bool) {
    let p = h.ptr(t + 0x428);
    for (k, x) in tyre.thermal_model.patches.iter_mut().enumerate() {
        let at = p + 40 * k + 0x18;
        if out {
            h.set_f32(at, x.t);
            h.set_f32(at + 4, x.input_t);
        } else {
            (x.t, x.input_t) = (h.f32(at), h.f32(at + 4));
        }
    }
}
