// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5h: CSP's tyre rays against rustyac-ode's `csp_ray` (Embree 3.13.4 linked here).
//! Break kinds: `e` on `rtcIntersect1` (`+0x18d40f0`): the port intersects the same ray and the
//! whole `RTCRayHit` is compared at the return (`E`); `y` on the raycaster's cast `+0x932900`:
//! the port's cast against what CSP writes to the result (`Y`); `n` on `rtcNewDevice`
//! (`+0x18d4260`): with `CSP_ORACLE_ISA=sse2|avx|avx2` CSP's device gets `max_isa=` too; `x` on
//! the ODE cast `+0x926270`: rustyac-ode's `csp_raycast` against the same space, compared at the
//! return. `P` (Task C5l row 5) on `rtcIntersect8` (`+0x18d41e0`) called from the batch `+0x922c00`:
//! each active lane against the port's `rtcIntersect1` on the same ray, compared at the return;
//! `B` on `+0x91aac0` (the batch's caller): the port's `Scene::tyre_rays` against its answers.

use rustyac_ode::csp_collide::Unhandled;
use rustyac_ode::csp_collision::Collision;
use rustyac_ode::csp_core::RayMesh;
use rustyac_ode::csp_ray::{Cast, RayHit, Scene, TraceMesh, TyreHit};
use rustyac_ode::csp_raycast::{self, OdeHit, Ray};
use rustyac_physics::csp::tyre_cast;
use std::cell::RefCell;
use std::ffi::CString;
use std::sync::Mutex;

struct Rays {
    scene: Scene,
    /// CSP's mesh list when the scene was built
    meshes: Vec<usize>,
    /// intersections (compared, wrong), casts (compared, wrong, left to ODE)
    hits: [usize; 2],
    casts: [usize; 3],
    /// ODE casts (compared, wrong, the port's unhandled with why)
    odes: [usize; 2],
    /// packet lanes (compared, wrong, inputs other than a single cast's tnear/time/flags)
    lanes: [usize; 3],
    /// `+0x91aac0` rays (compared, wrong; first-index wrong; calls before CSP's scene was ready)
    batches: [usize; 4],
    unhandled: std::collections::BTreeMap<&'static str, usize>,
    /// ray flags seen, with counts
    flags: std::collections::BTreeMap<u32, usize>,
    /// the scene's state at each cast, for where CSP switched to Embree
    ready: Vec<bool>,
    log: String,
}

/// a CSP mesh's vertices, indices and two-sided flag
type MeshData = (Vec<[f32; 3]>, Vec<u16>, bool);

static RAYS: Mutex<Option<Rays>> = Mutex::new(None);
thread_local!(static OPEN: RefCell<Vec<(usize, Pending)>> = const { RefCell::new(Vec::new()) });

enum Pending {
    Hit(usize, RayHit),
    Cast(usize, Cast),
    Ode(usize, Result<Option<OdeHit>, Unhandled>),
    /// the RTCRayHit8, then each active lane with its tnear/time/mask/flags and the port's answer
    Packet(usize, Vec<(usize, [u32; 4], RayHit)>),
    /// the answers' address and the port's
    Batch(usize, (Option<usize>, Vec<TyreHit>)),
    Tyre(Box<TyreCast>),
}

/// `+0x6a5c50` entered: CSP's captures and vectors, and what the port left.
struct TyreCast {
    a1: usize,
    rays_at: usize,
    out: usize,
    table: usize,
    rays: Vec<tyre_cast::Ray>,
    hits: Vec<tyre_cast::Hit>,
    held: [u8; 1024],
    ran: bool,
    plane: [f32; 3],
    first_point: [f32; 3],
    first_noise: f32,
}

/// `+0x6a5c50` calls (compared, wrong; before CSP's scene was ready), the branches taken (hysteresis,
/// plain, sink, shifted, shifted with sink, mode 2) and the noisy surface hits.
static CASTS: Mutex<([usize; 3], [usize; 6], usize, String)> =
    Mutex::new(([0; 3], [0; 6], 0, String::new()));

/// A hit mesh's surface as +0x6a5c50 reads it (vtbl+16, then +124 into the table +0x28173a0).
unsafe fn surface_of(dll: usize, mesh: usize) -> Option<(usize, usize)> {
    let s = std::mem::transmute::<usize, extern "C" fn(usize) -> usize>(read::<usize>(
        read::<usize>(mesh) + 16,
    ))(mesh);
    if s == 0 {
        return None;
    }
    let index = read::<u32>(s + 124);
    let entry = if index >= read::<u32>(dll + 0x281_7398) {
        dll + 0x274_6210
    } else {
        read::<usize>(dll + 0x281_73a0) + 48 * index as usize
    };
    Some((s, entry))
}

/// CSP's Embree scene is built: its tyre rays are Embree's, not ODE's.
pub(crate) unsafe fn ready(dll: usize) -> bool {
    read::<u8>(dll + 0x280_31ff) == 1 && read::<i8>(dll + 0x283_8668) > 0
}

/// The port's batch on its scene as the cast's answers.
fn answers(scene: &Scene, rays: &[tyre_cast::Ray]) -> Vec<tyre_cast::Hit> {
    let rays: Vec<_> = rays.iter().map(|r| ([r[0], r[1], r[2]], [r[3], r[4], r[5]], r[6])).collect();
    scene.tyre_rays(&rays).1.into_iter().map(|h| tyre_cast::Hit { mesh: h.mesh, normal: h.normal, distance: h.distance }).collect()
}

/// [`answers`] for the driver's join (break kind `&`).
pub(crate) unsafe fn port_batch(dll: usize, at: &[tyre_cast::Ray]) -> Vec<tyre_cast::Hit> {
    answers(&rays(dll).as_ref().unwrap().scene, at)
}

pub(crate) unsafe fn surface(dll: usize, mesh: usize) -> Option<tyre_cast::Surface> {
    let (s, e) = surface_of(dll, mesh)?;
    Some(tyre_cast::Surface {
        sin_height: read(s + 168),
        sin_length: read(s + 172),
        granularity: read(s + 184),
        kind: read(e + 14),
        noise_ok: read::<u8>(e + 17) != 0,
        sinks: read::<u8>(e + 18) != 0,
        octaves: read(e + 15),
        persistence: read(e + 8),
    })
}

/// `CSP_ORACLE_CAST`: inputs no installed car gives, written into CSP before both run:
/// `hyst=<m>`, `depth=<m>`, `height=<m>`, `plane=<x>:<y>:<z>`, and on every ray mesh's surface
/// `gran=<v>` (+184), `sinh=<v>` (+168), `sink` (table byte 18), `noise=<kind>` (byte 14),
/// `oct=<n>` (byte 15), `pers=<v>` (+8), `noiseok` (byte 17), and `noiseon` (global +0x2803216).
unsafe fn force(dll: usize, a1: usize, meshes: &[usize]) {
    let Ok(spec) = std::env::var("CSP_ORACLE_CAST") else {
        return;
    };
    for part in spec.split(',').filter(|p| !p.is_empty()) {
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        let f = |v: &str| {
            v.parse::<f32>()
                .unwrap_or_else(|_| panic!("CSP_ORACLE_CAST {part}: not a number"))
        };
        match key {
            "hyst" => *(read::<usize>(a1) as *mut f32) = f(value),
            "depth" => *(read::<usize>(a1 + 32) as *mut f32) = f(value),
            "height" => *(read::<usize>(a1 + 40) as *mut f32) = f(value),
            "plane" => {
                let p: Vec<f32> = value.split(':').map(f).collect();
                std::ptr::copy_nonoverlapping(p.as_ptr(), read::<usize>(a1 + 48) as *mut f32, 3);
            }
            "noiseon" => *((dll + 0x280_3216) as *mut u8) = 1,
            "gran" | "sinh" | "sink" | "noise" | "oct" | "pers" | "noiseok" => {}
            _ => panic!("CSP_ORACLE_CAST: unknown key {key}"),
        }
    }
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    for part in spec.split(',') {
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        for &m in meshes.iter().filter(|&&m| m != 0) {
            let Some((s, e)) = surface_of(dll, m) else {
                continue;
            };
            match key {
                "gran" => *((s + 184) as *mut f32) = value.parse().unwrap(),
                "sinh" => *((s + 168) as *mut f32) = value.parse().unwrap(),
                "sink" => *((e + 18) as *mut u8) = 1,
                "noise" => *((e + 14) as *mut i8) = value.parse().unwrap(),
                "oct" => *((e + 15) as *mut i8) = value.parse().unwrap(),
                "pers" => *((e + 8) as *mut f32) = value.parse().unwrap(),
                "noiseok" => *((e + 17) as *mut u8) = 1,
                _ => {}
            }
        }
    }
    println!("CSP_ORACLE_CAST {spec} written");
}

/// `+0x6a5c50` entered (`rcx` the captures, `rdx`/`r8` the rays' and answers' vectors, `r9` the
/// count): the port's `tyre_cast::cast` on the same inputs, its batch the port's Embree.
pub(crate) unsafe fn tyre(dll: usize, a1: usize, a2: usize, a3: usize, count: usize, rsp: usize) {
    if crate::port::on() {
        return;
    }
    let mut guard = rays(dll);
    let r = guard.as_mut().unwrap();
    force(dll, a1, &r.meshes);
    if !ready(dll) {
        CASTS.lock().unwrap().0[2] += 1;
        return;
    }
    let (rays_at, out, n) = (read::<usize>(a2), read::<usize>(a3), count as u32 as usize);
    let mut rays: Vec<tyre_cast::Ray> = (0..n).map(|i| read(rays_at + 28 * i)).collect();
    let tyre = read::<usize>(a1 + 8);
    let table = dll
        + 0x285_6a60
        + 8 * (read::<u32>(tyre + 0x628) + 4 * read::<u32>(read::<usize>(tyre + 0x640) + 0x3238))
            as usize;
    let mut held = if read::<usize>(table) == 0 {
        [0; 1024]
    } else {
        read::<[u8; 1024]>(read::<usize>(table))
    };
    let mut plane: [f32; 3] = read(read::<usize>(a1 + 48));
    let mut first_point: [f32; 3] = read(read::<usize>(a1 + 80));
    let mut first_noise: f32 = read(read::<usize>(a1 + 88));
    let m = read::<usize>(a1 + 56);
    let mut i = tyre_cast::CastIn {
        hysteresis: read(read::<usize>(a1)),
        held: &mut held,
        depth: read(read::<usize>(a1 + 32)),
        height: read(read::<usize>(a1 + 40)),
        plane: &mut plane,
        origin: [read(m + 48), read(m + 56)],
        mode: read(read::<usize>(a1 + 64)),
        width: read(tyre + 0xc),
        reach: read(tyre + 0x10),
        first_point: &mut first_point,
        first_noise: &mut first_noise,
        sine_normal: read::<u8>(dll + 0x280_3215) != 0,
        noise_on: read::<u8>(dll + 0x280_3216) != 0,
    };
    {
        let mut c = CASTS.lock().unwrap();
        let shifted =
            !(i.height == 0.0 && i.plane[1] == 1.0) && !(i.depth == 0.0 && i.height == 0.0);
        let branch = match (i.depth != 0.0 || i.height != 0.0, shifted, i.depth != 0.0) {
            (false, ..) => 1,
            (true, false, _) => 2,
            (true, true, false) => 3,
            (true, true, true) => 4,
        };
        c.1[branch] += 1;
        c.1[5] += (i.mode == 2) as usize;
    }
    let (scene, meshes) = (&r.scene, &r.meshes);
    let noisy = std::cell::Cell::new(0);
    let (hits, ran) = tyre_cast::cast(
        &mut rays,
        &mut i,
        &mut |rays| answers(scene, rays),
        &|mesh| {
            let s = surface(dll, meshes[mesh as usize]);
            noisy.set(
                noisy.get()
                    + s.is_some_and(|s| s.sin_height != 0.0 || s.granularity != 0.0) as usize,
            );
            s
        },
    );
    drop(guard);
    let mut c = CASTS.lock().unwrap();
    c.1[0] += ran as usize;
    c.2 += noisy.get();
    drop(c);
    let t = TyreCast {
        a1,
        rays_at,
        out,
        table,
        rays,
        hits,
        held,
        ran,
        plane,
        first_point,
        first_noise,
    };
    OPEN.with(|o| o.borrow_mut().push((rsp, Pending::Tyre(Box::new(t)))));
}

/// "tyre casts (+0x6a5c50): ..." and the first differences.
pub(crate) fn tyre_finish() -> String {
    let c = CASTS.lock().unwrap();
    if c.0[0] + c.0[2] == 0 {
        return String::new();
    }
    format!(
        "tyre casts (+0x6a5c50): {} compared ({} wrong), {} before CSP's scene was ready; hysteresis {}, plain {}, sink {}, shifted {}, shifted with sink {}, mode 2 {}; {} noisy surface lookups\n{}",
        c.0[0], c.0[1], c.0[2], c.1[0], c.1[1], c.1[2], c.1[3], c.1[4], c.1[5], c.2, c.3
    )
}

/// The ray space as the port reads it, with CSP's pointer and child count it was read at.
static SPACE: Mutex<Option<(usize, i32, Collision)>> = Mutex::new(None);

unsafe fn read<T>(a: usize) -> T {
    std::ptr::read_unaligned(a as *const T)
}

/// `max_isa=` from `CSP_ORACLE_ISA`, after CSP's "threads=1".
pub(crate) fn config() -> CString {
    match std::env::var("CSP_ORACLE_ISA") {
        Ok(isa) if !isa.is_empty() => CString::new(format!("threads=1,max_isa={isa}")).unwrap(),
        _ => c"threads=1".into(),
    }
}

/// CSP's mesh list (`+0x2885370`: array, count) and the scene the port builds from it.
pub(crate) unsafe fn list(dll: usize) -> Vec<usize> {
    let l = read::<usize>(dll + 0x288_5370);
    if l == 0 {
        return Vec::new();
    }
    (0..read::<u32>(l + 8) as usize).map(|i| read::<usize>(read::<usize>(l) + 8 * i)).collect()
}

/// A mesh object's block (+48: f32 vertices, count, u16 indices, count) and its flag (+40).
unsafe fn mesh_data(m: usize) -> MeshData {
    let b = read::<usize>(m + 48);
    let (nv, ni) = (read::<u32>(b + 8) as usize, read::<u32>(b + 24) as usize);
    let v = (0..nv).map(|i| read::<[f32; 3]>(read::<usize>(b) + 12 * i)).collect();
    let x = (0..ni).map(|i| read::<u16>(read::<usize>(b + 16) + 2 * i)).collect();
    (v, x, read::<u32>(m + 40) == 1)
}

/// Part 3: the track's ray meshes for the port, in CSP's list order, each named by its ODE geom
/// (+16) among the port's track geoms (`ids`, CSP's pointers).
pub(crate) unsafe fn ray_meshes(dll: usize, ids: &[usize]) -> Result<Vec<RayMesh>, Unhandled> {
    list(dll)
        .into_iter()
        .map(|m| {
            let geom = ids.iter().position(|&g| m != 0 && g == read::<usize>(m + 16)).ok_or(Unhandled("a ray mesh off the track space"))?;
            let (vertices, indices, two_sided) = mesh_data(m);
            Ok(RayMesh { geom, vertices, indices, two_sided })
        })
        .collect()
}

/// Part 3, with the port on: CSP's Embree scene is built on a pool thread from its first ray
/// (+0x9229f0), so which rays find it ready is a race. CSP is pinned to the port's model
/// (`Core::embree_ready`): the state byte (+0x2838668) held at -1 (building) until the port's
/// first tyre ray, so CSP's own build never starts; then the build started and waited for.
unsafe fn pin(dll: usize) {
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let Some(ready) = crate::port::embree_ready() else { return };
    if read::<u8>(dll + 0x280_31ff) != 1 {
        return;
    }
    let state = (dll + 0x283_8668) as *mut i8;
    if !ready {
        if std::ptr::read_volatile(state) == 0 {
            std::ptr::write_volatile(state, -1);
        }
    } else if !STARTED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        std::ptr::write_volatile(state, 0);
        std::mem::transmute::<usize, extern "C" fn() -> usize>(dll + 0x92_29f0)();
        let t = std::time::Instant::now();
        while std::ptr::read_volatile(state) <= 0 {
            assert!(t.elapsed().as_secs() < 120, "CSP's Embree scene not built in 120 s");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}

unsafe fn rays(dll: usize) -> std::sync::MutexGuard<'static, Option<Rays>> {
    let mut guard = RAYS.lock().unwrap();
    let meshes = list(dll);
    if guard.as_ref().is_some_and(|r| r.meshes != meshes) {
        panic!("CSP's mesh list changed after the first ray ({} meshes, then {})", guard.as_ref().unwrap().meshes.len(), meshes.len());
    }
    if guard.is_none() {
        // each mesh object's block (+48): f32 vertices, count, u16 indices, count; +40 the flag
        let data: Vec<Option<MeshData>> = meshes.iter().map(|&m| (m != 0).then(|| mesh_data(m))).collect();
        let trace: Vec<Option<TraceMesh>> = data.iter().map(|d| d.as_ref().map(|(v, x, f)| TraceMesh { vertices: v, indices: x, two_sided: *f })).collect();
        let robust = read::<u8>(dll + 0x280_3200) != 0;
        let scene = Scene::new(&config(), robust, &trace).unwrap_or_else(|e| panic!("{e}"));
        println!("Embree scene: {} meshes, robust {robust}, {:?}", meshes.len(), config());
        *guard = Some(Rays { scene, meshes, hits: [0; 2], casts: [0; 3], odes: [0; 2], lanes: [0; 3], batches: [0; 4], unhandled: Default::default(), flags: Default::default(), ready: Vec::new(), log: String::new() });
    }
    guard
}

/// `rtcIntersect1` entered (`rdx` the context, `r8` the ray): the port's answer kept for the return.
pub(crate) unsafe fn intersect(dll: usize, r8: usize, rsp: usize) {
    // only the physics scene's: inside a cast on this thread (CSP has other Embree scenes)
    if !OPEN.with(|o| o.borrow().iter().any(|x| matches!(x.1, Pending::Cast(..)))) {
        return;
    }
    let rh = read::<RayHit>(r8);
    let mine = rays(dll).as_ref().unwrap().scene.intersect(rh.org, rh.dir, rh.tfar);
    OPEN.with(|o| o.borrow_mut().push((rsp, Pending::Hit(r8, mine))));
}

/// `+0x18d41e0` entered (`rtcIntersect8`: `rcx` valid, `r9` the SoA RTCRayHit8, 32 B a field):
/// only the batch `+0x922c00`'s packets (its return address), other scenes skipped.
pub(crate) unsafe fn packet(dll: usize, valid: usize, rh: usize, rsp: usize) {
    if !(0x92_2c00..0x92_4d06).contains(&(read::<usize>(rsp) - dll)) {
        return;
    }
    let guard = rays(dll);
    let scene = &guard.as_ref().unwrap().scene;
    let lanes = (0..8)
        .filter(|&i| read::<i32>(valid + 4 * i) == -1)
        .map(|i| {
            let f = |field: usize| read::<f32>(rh + 32 * field + 4 * i);
            let other = [f(3).to_bits(), f(7).to_bits(), f(9).to_bits(), f(11).to_bits()];
            (i, other, scene.intersect([f(0), f(1), f(2)], [f(4), f(5), f(6)], f(8)))
        })
        .collect();
    drop(guard);
    OPEN.with(|o| o.borrow_mut().push((rsp, Pending::Packet(rh, lanes))));
}

/// `+0x91aac0` entered (`rcx` the count, `rdx` the rays, 28 B: origin, direction, length; `r8`
/// the answers, 24 B): before CSP's scene is built its rays are ODE's, not compared.
pub(crate) unsafe fn batch(dll: usize, count: usize, at: usize, out: usize, rsp: usize) {
    // the batch's other paths: ODE's rays too (+0x9232e4), Embree off
    assert!(read::<usize>(read::<usize>(dll + 0x281_7690) + 24) == 0, "a dynamic ray space");
    assert!(read::<usize>(dll + 0x282_0270) == 0, "Embree off (+0x2820270)");
    if crate::port::on() {
        return;
    }
    let ready = ready(dll);
    let mut guard = rays(dll);
    let r = guard.as_mut().unwrap();
    if !ready {
        r.batches[3] += 1;
        return;
    }
    let rays: Vec<_> = (0..count as u32 as usize).map(|i| (read(at + 28 * i), read(at + 28 * i + 12), read::<f32>(at + 28 * i + 24))).collect();
    let mine = r.scene.tyre_rays(&rays);
    drop(guard);
    OPEN.with(|o| o.borrow_mut().push((rsp, Pending::Batch(out, mine))));
}

/// `+0x932900` entered: `rcx` the result, `rdx` origin, `r8` direction, xmm3 the length, the
/// stack's first argument the ODE ray geom (or null).
pub(crate) unsafe fn cast(dll: usize, rcx: usize, rdx: usize, r8: usize, length: f32, ray: usize, rsp: usize) {
    assert!(read::<usize>(dll + 0x281_7688) == 0, "a raycast hook (+0x2817688)");
    assert!(read::<usize>(read::<usize>(dll + 0x281_7690) + 24) == 0, "a dynamic ray space");
    assert!(read::<usize>(dll + 0x282_0270) == 0, "Embree off (+0x2820270)");
    pin(dll);
    // with the port on, CSP's rays are the port's to answer (port.rs)
    if crate::port::on() {
        return;
    }
    // byte +0x28031ff: Embree on, cleared by [PHYSICS_EXPERIMENTS] ODE_BATCH_RAYCAST=1 (+0x13fdd6b)
    let embree = read::<u8>(dll + 0x280_31ff) == 1;
    let below = read::<u8>(dll + 0x281_2c7f) != 0;
    // +0x9229f0's state byte (+0x2838668): -1 while the first call's job still builds the
    // scene on a pool thread, then 1; until then every cast is ODE's
    let ready = embree && read::<i8>(dll + 0x283_8668) > 0;
    let mut guard = rays(dll);
    let r = guard.as_mut().unwrap();
    r.ready.push(ready);
    let mine = if ready { r.scene.cast(read(rdx), read(r8), length, ray != 0, below) } else { Cast::Ode };
    drop(guard);
    OPEN.with(|o| o.borrow_mut().push((rsp, Pending::Cast(rcx, mine))));
}

/// `+0x926270` entered: `ray` the ODE ray geom, `out` the result, `org` and `dir` floats.
pub(crate) unsafe fn ode(dll: usize, ray: usize, out: usize, org: usize, dir: usize, rsp: usize) {
    let space = read::<usize>(read::<usize>(read::<usize>(dll + 0x281_7690) + 16));
    let count = read::<i32>(space + 0xa0);
    let mut guard = SPACE.lock().unwrap();
    if guard.as_ref().is_none_or(|s| (s.0, s.1) != (space, count)) {
        *guard = crate::collision::port_ray_space(dll, space).ok().map(|c| (space, count, c));
    }
    let r = Ray { flags: read(ray + 0xc), category: read(ray + 0x90), collide: read(ray + 0x94), length: read(ray + 0xa0) };
    // the trimeshes' ray callbacks (+0xa0, +0xb0) the port has no answer for
    let mine = match guard.as_ref() {
        None => Err(Unhandled("the ray space")),
        Some(s) if s.2.geoms.iter().any(|g| read::<usize>(g.id + 0xb0) != 0) => Err(Unhandled("a trimesh ray callback")),
        Some(s) => csp_raycast::cast(&s.2, read(org), read(dir), &r),
    };
    drop(guard);
    *rays(dll).as_mut().unwrap().flags.entry(r.flags).or_default() += 1;
    OPEN.with(|o| o.borrow_mut().push((rsp, Pending::Ode(out, mine))));
}

/// A return site (`rsp` after the return): the open call's answer checked.
pub(crate) unsafe fn leave(dll: usize, rsp: usize, rax: usize) {
    let Some(p) = OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let i = o.iter().rposition(|x| x.0 == rsp - 8)?;
        o.truncate(i + 1);
        o.pop().map(|x| x.1)
    }) else {
        return;
    };
    let mut guard = rays(dll);
    let r = guard.as_mut().unwrap();
    // the fields Embree writes: tfar, and on a hit Ng, u, v, primID, geomID
    let bits = |h: &RayHit| {
        let mut v = vec![h.tfar.to_bits(), h.geom_id];
        if h.geom_id != u32::MAX {
            v.extend(h.ng.map(f32::to_bits));
            v.extend([h.u.to_bits(), h.v.to_bits(), h.prim_id]);
        }
        v
    };
    match p {
        Pending::Tyre(t) => {
            let n = t.rays.len();
            let mut wrong = Vec::new();
            for (i, mine) in t.hits.iter().enumerate() {
                let at = t.out + 24 * i;
                let mesh = read::<usize>(at);
                let csp = tyre_cast::Hit {
                    mesh: (mesh != 0).then(|| {
                        r.meshes
                            .iter()
                            .position(|&m| m == mesh)
                            .map_or(u32::MAX, |m| m as u32)
                    }),
                    normal: if mesh != 0 { read(at + 8) } else { [0.0; 3] },
                    distance: read(at + 20),
                };
                let mine = tyre_cast::Hit {
                    normal: if mine.mesh.is_some() {
                        mine.normal
                    } else {
                        [0.0; 3]
                    },
                    ..*mine
                };
                let bits =
                    |h: &tyre_cast::Hit| (h.mesh, h.normal.map(f32::to_bits), h.distance.to_bits());
                if bits(&csp) != bits(&mine) {
                    wrong.push(format!(
                        "  answer {i}: csp {csp:?}
            port {mine:?}
"
                    ));
                }
            }
            for (i, ray) in t.rays.iter().enumerate() {
                let csp = read::<[f32; 7]>(t.rays_at + 28 * i);
                if csp.map(f32::to_bits) != ray.map(f32::to_bits) {
                    wrong.push(format!(
                        "  ray {i} after: csp {csp:?}
                port {ray:?}
"
                    ));
                }
            }
            let held = read::<usize>(t.table);
            if t.ran && (held == 0 || read::<[u8; 1024]>(held) != t.held) {
                wrong.push(format!(
                    "  hysteresis table (+0x2856a60 slot {:#x}) differs
",
                    t.table - dll
                ));
            }
            if t.ran
                && (read::<usize>(read::<usize>(t.a1 + 16)) != held + 512
                    || read::<f32>(read::<usize>(t.a1 + 24)) != 0.5)
            {
                wrong.push(
                    "  cap[16]/cap[24] not the table's second half and 0.5
"
                    .into(),
                );
            }
            let plane: [f32; 3] = read(read::<usize>(t.a1 + 48));
            let point: [f32; 3] = read(read::<usize>(t.a1 + 80));
            let noise: f32 = read(read::<usize>(t.a1 + 88));
            if (
                plane.map(f32::to_bits),
                point.map(f32::to_bits),
                noise.to_bits(),
            ) != (
                t.plane.map(f32::to_bits),
                t.first_point.map(f32::to_bits),
                t.first_noise.to_bits(),
            ) {
                wrong.push(format!(
                    "  plane, first point, first noise: csp {plane:?} {point:?} {noise:?}
                                port {:?} {:?} {:?}
",
                    t.plane, t.first_point, t.first_noise
                ));
            }
            let mut c = CASTS.lock().unwrap();
            c.0[0] += 1;
            if !wrong.is_empty() {
                c.0[1] += 1;
                if c.3.len() < 8000 {
                    let line = format!(
                        "  call {} ({n} rays):
{}",
                        c.0[0],
                        wrong.concat()
                    );
                    c.3.push_str(&line);
                }
            }
        }
        Pending::Batch(out, (first, hits)) => {
            r.batches[0] += hits.len();
            if rax as u32 != first.map_or(u32::MAX, |i| i as u32) {
                r.batches[2] += 1;
            }
            for (i, mine) in hits.into_iter().enumerate() {
                let at = out + 24 * i;
                let mesh = read::<usize>(at);
                let csp = TyreHit {
                    mesh: (mesh != 0).then(|| r.meshes.iter().position(|&m| m == mesh).map_or(u32::MAX, |m| m as u32)),
                    // a miss leaves the normal as it was
                    normal: if mesh != 0 { read(at + 8) } else { [0.0; 3] },
                    distance: read(at + 20),
                };
                let bits = |h: &TyreHit| (h.mesh, h.normal.map(f32::to_bits), h.distance.to_bits());
                if bits(&csp) != bits(&mine) {
                    r.batches[1] += 1;
                    if r.log.len() < 8000 {
                        r.log.push_str(&format!("  tyre ray {i}: csp {csp:?}\n              port {mine:?}\n"));
                    }
                }
            }
        }
        Pending::Packet(at, lanes) => {
            for (i, other, mine) in lanes {
                let f = |field: usize| read::<u32>(at + 32 * field + 4 * i);
                let fl = |field: usize| f32::from_bits(f(field));
                let csp = RayHit { tfar: fl(8), ng: [fl(12), fl(13), fl(14)], u: fl(15), v: fl(16), prim_id: f(17), geom_id: f(18), ..mine };
                r.lanes[0] += 1;
                // a single cast (+0x932900) sets tnear 0, time 0, flags 0; the mask is unread (CSP's Embree has no ray masks)
                if [other[0], other[1], other[3]] != [0, 0, 0] {
                    if r.lanes[2] == 0 {
                        r.log.push_str(&format!("  first lane with other inputs: tnear, time, mask, flags {other:x?}\n"));
                    }
                    r.lanes[2] += 1;
                }
                if bits(&csp) != bits(&mine) {
                    r.lanes[1] += 1;
                    if r.log.len() < 8000 {
                        r.log.push_str(&format!("  lane {i}: csp {csp:?}\n          port {mine:?}\n"));
                    }
                }
            }
        }
        Pending::Hit(at, mine) => {
            let csp = read::<RayHit>(at);
            r.hits[0] += 1;
            if bits(&csp) != bits(&mine) {
                r.hits[1] += 1;
                if r.log.len() < 8000 {
                    r.log.push_str(&format!("  hit: csp {csp:?}\n       port {mine:?}\n"));
                }
            }
        }
        Pending::Ode(out, mine) => {
            let mine = match mine {
                Ok(m) => m,
                Err(Unhandled(why)) => {
                    *r.unhandled.entry(why).or_default() += 1;
                    return;
                }
            };
            let f = |i: usize| read::<f32>(out + 4 * i).to_bits();
            let csp = ([0, 1, 2].map(f), [3, 4, 5].map(f), read::<usize>(out + 24), read::<u8>(out + 32));
            let port = match mine {
                // the geom's user data (+16), none when its low bit is set
                Some(h) => {
                    let data = SPACE.lock().unwrap().as_ref().map_or(0, |s| read::<usize>(s.2.geoms[h.geom].id + 16));
                    (h.point.map(f32::to_bits), h.normal.map(f32::to_bits), if data & 1 != 0 { 0 } else { data }, 1)
                }
                None => ([0; 3], [0, 1.0f32.to_bits(), 0], 0, 0),
            };
            r.odes[0] += 1;
            if csp != port {
                r.odes[1] += 1;
                if r.log.len() < 8000 {
                    r.log.push_str(&format!("  ode: csp {csp:x?}\n       port {port:x?}\n"));
                }
            }
        }
        Pending::Cast(out, mine) => {
            let (hit, mesh) = (read::<u8>(out + 32), read::<usize>(out + 24));
            let csp = if hit == 0 && mesh == 0 {
                Cast::Miss
            } else {
                let f = |i: usize| read::<f32>(out + 4 * i);
                let index = r.meshes.iter().position(|&m| m == mesh).map_or(u32::MAX, |i| i as u32);
                Cast::Hit { point: [f(0), f(1), f(2)], normal: [f(3), f(4), f(5)], mesh: index }
            };
            let same = match (csp, mine) {
                (_, Cast::Ode) => {
                    r.casts[2] += 1;
                    return;
                }
                (Cast::Hit { point: a, normal: b, mesh: c }, Cast::Hit { point: x, normal: y, mesh: z }) => a.map(f32::to_bits) == x.map(f32::to_bits) && b.map(f32::to_bits) == y.map(f32::to_bits) && c == z,
                (a, b) => a == b,
            };
            r.casts[0] += 1;
            if !same {
                r.casts[1] += 1;
                if r.log.len() < 8000 {
                    r.log.push_str(&format!("  cast: csp {csp:?}\n        port {mine:?}\n"));
                }
            }
        }
    }
}

/// "rays: <n> intersections (<w> wrong), <n> casts (<w> wrong, <o> left to ODE)", then the first
/// differences.
pub(crate) fn finish() -> String {
    let guard = RAYS.lock().unwrap();
    let Some(r) = guard.as_ref() else { return String::new() };
    let switches: Vec<usize> = (1..r.ready.len()).filter(|&i| r.ready[i] != r.ready[i - 1]).collect();
    format!(
        "rays: {} intersections ({} wrong), {} casts ({} wrong, {} left to ODE); Embree ready from cast {:?} of {}, switches at {switches:?}; {} ODE casts ({} wrong, unhandled {:?}), ray flags {:x?}\n{}",
        r.hits[0],
        r.hits[1],
        r.casts[0],
        r.casts[1],
        r.casts[2],
        r.ready.iter().position(|&x| x),
        r.ready.len(),
        r.odes[0],
        r.odes[1],
        r.unhandled,
        r.flags,
        r.log
    ) + &if r.lanes[0] > 0 { format!("packets: {} lanes ({} wrong, {} with other inputs)\n", r.lanes[0], r.lanes[1], r.lanes[2]) } else { String::new() }
        + &if r.batches[0] + r.batches[3] > 0 {
            format!("tyre rays (+0x91aac0): {} compared ({} wrong, {} first-index wrong), {} calls before CSP's scene was ready\n", r.batches[0], r.batches[1], r.batches[2], r.batches[3])
        } else {
            String::new()
        }
}

/// C5l Resume 46, B2 (`CSP_ORACLE_JOIN_TRACK=1`): the driver's track from rustyAC's own loader: the
/// tyre rays' scene over `core_track`'s ray meshes (CSP's list order), each mesh's surface from the
/// track's `SurfaceDef` and its `csp::surfaces::Table` entry; every answer compared with the game's.
pub(crate) struct OwnTrack {
    scene: Scene,
    track: rustyac_physics::track::Track,
    table: rustyac_physics::csp::surfaces::Table,
    /// the track caster's core (`core_track::core`)
    core: rustyac_physics::csp::core_track::CspCore,
    /// the game's SurfaceDef of each mesh: the surface ids the driver hands on are named by them,
    /// as the game's memory the join compares holds them
    ptrs: Vec<usize>,
    /// `csp::air::track_altitude` from the track's files
    altitude: f32,
    /// batches, surfaces, track casts, sinks, 200-byte images, entries, altitudes: asked, differ
    counts: [[usize; 2]; 7],
    /// the first differences
    log: String,
}

thread_local! {
    static OWN_TRACK: RefCell<Option<OwnTrack>> = const { RefCell::new(None) };
}

pub(crate) fn own_track() -> bool {
    std::env::var("CSP_ORACLE_JOIN_TRACK").is_ok_and(|v| v == "1")
}

unsafe fn with_own<T>(dll: usize, f: impl FnOnce(&mut OwnTrack) -> T) -> T {
    OWN_TRACK.with(|o| {
        let mut o = o.borrow_mut();
        let own = o.get_or_insert_with(|| {
            use rustyac_physics::csp::{inipp, surfaces::Table};
            let folder = std::path::PathBuf::from(std::env::args().skip_while(|a| a != "--track").nth(1).expect("--track"));
            rustyac_physics::csp::set_enabled(true);
            let (track, _) = rustyac_physics::track::load_track(&folder, "").expect("rustyAC loads the track");
            let rays = rustyac_physics::csp::core_track::build(&track).rays;
            assert_eq!(rays.len(), list(dll).len(), "rustyAC's ray meshes against CSP's list");
            let trace: Vec<Option<TraceMesh>> = rays.iter().map(|r| Some(TraceMesh { vertices: &r.vertices, indices: &r.indices, two_sided: r.two_sided })).collect();
            let scene = Scene::new(&config(), read::<u8>(dll + 0x280_3200) != 0, &trace).unwrap_or_else(|e| panic!("{e}"));
            // the table as csp_oracle's B2 line builds it (the game's surfaces.ini, then the track's)
            let ac = folder.ancestors().nth(3).expect("the track sits in content/tracks");
            let mut manager = rustyac_physics::track::surfaces::SurfacesManager::with_wall();
            let mut table = Table::default();
            for path in [ac.join("system/data/surfaces.ini"), folder.join("data/surfaces.ini")] {
                let ini = inipp::parse(&std::fs::read(&path).unwrap_or_default());
                table.load(&mut manager, &path, &ini, read::<u8>(dll + 0x27f_9193) != 0).expect("csp surfaces");
            }
            let core = rustyac_physics::csp::core_track::core(&track).expect("the track's core");
            let ptrs = list(dll).into_iter().map(|m| crate::rayproc::surface(m)).collect();
            // the air's altitude (+0x27fa4e0) from the track's own files: surfaces.ini's key and AC_PIT_0
            let ini = rustyac_physics::data::ini::IniReader::load(&folder.join("data/surfaces.ini")).ok();
            let key = ini.as_ref().and_then(|i| [("_EXTENSION", "PIT_ALTITUDE"), ("ALTITUDE", "BASE")].into_iter().find(|(s, k)| i.has_key(s, k)).map(|(s, k)| i.get_string(s, k)));
            let pit_y = track.helper_nodes.iter().find(|n| n.name == "AC_PIT_0").map(|n| n.world.m[3][1]);
            let id = folder.file_name().expect("the track folder has a name").to_string_lossy().into_owned();
            let altitude = rustyac_physics::csp::air::track_altitude(key.as_deref(), &id, "", pit_y);
            let mut own = OwnTrack { scene, track, table, core, ptrs, altitude, counts: [[0; 2]; 7], log: String::new() };
            // each mesh's +124 in the game against the table index of its KEY
            let mut seen = std::collections::BTreeMap::new();
            for m in 0..own.ptrs.len() {
                let game = read::<u32>(own.ptrs[m] + 124);
                *seen.entry((own.track.surfaces[m].key.clone(), own.table.index.get(&own.track.surfaces[m].key).copied(), game)).or_insert(0) += 1;
            }
            own.log += &format!("  +124 by KEY (key, table index, game, meshes): {seen:?}\n");
            own
        });
        f(own)
    })
}

/// [`port_batch`] on rustyAC's own track.
pub(crate) unsafe fn own_batch(dll: usize, at: &[tyre_cast::Ray]) -> Vec<tyre_cast::Hit> {
    let mine = with_own(dll, |o| answers(&o.scene, at));
    let game = port_batch(dll, at);
    with_own(dll, |o| o.tally(0, mine != game, String::new));
    mine
}

/// A hit mesh's surface from rustyAC's track: its `SurfaceDef` and the table entry of its `KEY`
/// (shortcut: a mesh whose KEY has no entry reads entry 0, as a zero +124 would; compared below).
pub(crate) unsafe fn own_surface(dll: usize, mesh: usize, game: usize) -> Option<tyre_cast::Surface> {
    let mine = with_own(dll, |o| {
        let s = &o.track.surfaces[mesh];
        let e = o.table.index.get(&s.key).map_or(o.table.entries[0], |&i| o.table.entries[i as usize]);
        let d = &s.surface_def;
        Some(tyre_cast::Surface {
            sin_height: d.sin_height,
            sin_length: d.sin_length,
            granularity: d.granularity,
            kind: e[14] as i8,
            noise_ok: e[17] != 0,
            sinks: e[18] != 0,
            octaves: e[15] as i8,
            persistence: f32::from_le_bytes(e[8..12].try_into().unwrap()),
        })
    });
    let theirs = surface(dll, game);
    with_own(dll, |o| {
        let key = o.track.surfaces[mesh].key.clone();
        o.tally(1, format!("{mine:?}") != format!("{theirs:?}"), || format!("mesh {mesh} ({key:?}) surface {mine:?}, game {theirs:?}"))
    });
    mine
}

impl OwnTrack {
    fn tally(&mut self, k: usize, differ: bool, what: impl FnOnce() -> String) {
        self.counts[k][0] += 1;
        if differ {
            self.counts[k][1] += 1;
            if self.counts[k][1] <= 2 {
                self.log += &format!("  {}\n", what());
            }
        }
    }

    /// the table entry of a mesh's surface (+124)
    fn index(&self, mesh: usize) -> u32 {
        self.table.index.get(&self.track.surfaces[mesh].key).copied().unwrap_or(0)
    }

    fn mesh_of(&self, surface: u64) -> usize {
        self.ptrs.iter().position(|&p| p as u64 == surface).unwrap_or_else(|| panic!("surface {surface:#x} is no ray mesh's"))
    }
}

/// The mesh's surface id: the game's pointer names it.
pub(crate) unsafe fn own_surface_at(dll: usize, mesh: usize) -> u64 {
    with_own(dll, |o| o.ptrs[mesh] as u64)
}

/// The surface's table byte 18 (sinks), from rustyAC's table.
pub(crate) unsafe fn own_sinks(dll: usize, s: u64) -> bool {
    let theirs = read::<u8>(crate::post::entry(dll, s as usize) + 18) != 0;
    with_own(dll, |o| {
        let i = o.index(o.mesh_of(s)) as usize;
        let mine = o.table.entries.get(i).is_some_and(|e| e[18] != 0);
        o.tally(3, mine != theirs, || format!("sinks of {s:#x}: {mine}, game {theirs}"));
        mine
    })
}

/// The surface's 200 bytes, from rustyAC's track (`csp::surfaces::def_image`).
pub(crate) unsafe fn own_bytes(dll: usize, s: u64) -> rustyac_physics::csp::tyre_proc::Mix {
    let theirs = crate::rayproc::bytes200(s as usize);
    with_own(dll, |o| {
        let m = o.mesh_of(s);
        let mine = rustyac_physics::csp::surfaces::def_image(&o.track.surfaces[m], o.index(m));
        let at: Vec<String> = (0..200).step_by(4).filter(|&k| mine[k..k + 4] != theirs[k..k + 4]).map(|k| format!("+{k:#x} {:08x}/{:08x}", u32::from_le_bytes(mine[k..k + 4].try_into().unwrap()), u32::from_le_bytes(theirs[k..k + 4].try_into().unwrap()))).collect();
        o.tally(4, !at.is_empty(), || format!("mesh {m} surface bytes (mine/game): {}", at.join(" ")));
        mine
    })
}

/// A table entry by index, from rustyAC's table (past its end the game's default entry, +0x2746210:
/// shortcut, CSP's constant read from the game, upgrade with B4 when nothing of the game is there).
pub(crate) unsafe fn own_entry(dll: usize, index: u32) -> [u8; 48] {
    let game = if index < read::<u32>(dll + 0x281_7398) { read::<usize>(dll + 0x281_73a0) + 48 * index as usize } else { dll + 0x274_6210 };
    let theirs = std::ptr::read_unaligned(game as *const [u8; 48]);
    with_own(dll, |o| {
        let mine = o.table.entries.get(index as usize).copied().unwrap_or(theirs);
        o.tally(5, mine != theirs, || format!("entry {index}: {mine:?}, game {theirs:?}"));
        mine
    })
}

/// acs's track caster (CSP's core under it) on rustyAC's track: `CspCore::tyre_ray`.
pub(crate) unsafe fn own_track_ray(dll: usize, o: [f32; 3], d: [f32; 3], len: f32, theirs: rustyac_physics::csp::tyre_proc::TrackHit<u64>) -> rustyac_physics::csp::tyre_proc::TrackHit<u64> {
    with_own(dll, |own| {
        let mine = own.core.tyre_ray(o, d, len).map(|h| (own.ptrs[h.mesh.expect("a track mesh")] as u64, h.point, h.normal));
        own.tally(2, mine != theirs, || format!("track ray {o:?} {d:?} {len}: {mine:?}, game {theirs:?}"));
        mine
    })
}

/// The summary, when [`own_track`].
pub(crate) fn own_line() -> String {
    OWN_TRACK.with(|o| {
        o.borrow().as_ref().map_or(String::new(), |o| {
            let names = ["batches", "surfaces", "track casts", "sinks", "surface bytes", "entries", "altitudes"];
            let parts: Vec<String> = names.iter().zip(o.counts).map(|(n, c)| format!("{n} {} ({} differ)", c[0], c[1])).collect();
            format!("B2 own track: {} meshes; {}\n{}", o.track.surfaces.len(), parts.join(", "), o.log)
        })
    })
}

/// the air's altitude from rustyAC's track, counted against the game's +0x27fa4e0 (`game`)
pub(crate) unsafe fn own_altitude(dll: usize, game: f32) -> f32 {
    with_own(dll, |o| {
        let mine = o.altitude;
        o.tally(6, mine.to_bits() != game.to_bits(), || format!("altitude {mine}, game {game}"));
        mine
    })
}
