// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 20: break kind `E` on the record tyre step's ray processing (G1, +0x6a27f7 to the
//! exits +0x6a3972 / +0x6a3974, `csp::tyre_proc`). At +0x6a27f7 the oracle reads the rays, the hits,
//! the grid, the Tyre's and the extension's fields, the step's locals and +0x8cae10's entries and rates
//! (Resume 21: ported, `tyre_proc::relax`); at +0x6a2c40 it keeps +0x925570's answer; at an exit the
//! port runs on those inputs and answers (getDY / getDX and the meshes' surfaces are CSP's own
//! functions, which only read) and every write is compared bit for bit: the contact, the locals, the
//! profile, the mix slot, o+0x20f0, +0x8cae10's entries, the patch value, the layered copy and o+0x2160. CSP_ORACLE_RAYS=1 forces, step by step in turn,
//! what a lap does not reach (see `force`).

use crate::read;
use rustyac_physics::csp::tyre_cast::{Hit, Ray};
use rustyac_physics::csp::tyre_proc::{process, Extra, Mix, ProcIn, ProcLocals, Relax, RelaxEntry};
use std::sync::Mutex;

struct Open {
    thread: u32,
    tyre: usize,
    rbp: usize,
    rays: Vec<Ray>,
    hits: Vec<Hit>,
    meshes: Vec<usize>,
    table: Vec<[f64; 3]>,
    held: Option<Vec<u8>>,
    input: ProcIn<'static>,
    locals: ProcLocals,
    slot_at: usize,
    slot: Option<Mix>,
    slip_at: usize,
    slip_sum: f32,
    entries_at: usize,
    entries: Vec<RelaxEntry>,
    rates: Vec<f32>,
    scale: f32,
    dt: f32,
    extra: Option<Extra>,
    extra_v_at: usize,
    extra_v_old: [u32; 3],
    force: u32,
    saved: Vec<(usize, Vec<u8>)>,
}
static OPEN: Mutex<Vec<Open>> = Mutex::new(Vec::new());
/// +0x8cae10's rates length, scale and the step's argument at the first call that runs it
static RELAX: Mutex<Option<(usize, f32, f32)>> = Mutex::new(None);
/// the collider hook's three switches as CSP holds them at the first call: ENABLE_MESH_COLLIDER_SOONER
/// (+0x280320a), SMOOTH_COLLISIONS (+0x2803207) and its copy at the core's making (+0x27f91a5)
static SWITCHES: Mutex<Option<[u8; 3]>> = Mutex::new(None);
/// o+0x2160 slots G1 changed: (address, before G1); checked at the slot's next G1
static WROTE: Mutex<Vec<(usize, [u32; 3])>> = Mutex::new(Vec::new());
/// the closure +0x6ab860 builds: slots found put back by the next step / not put back
static RESTORED: Mutex<[usize; 2]> = Mutex::new([0; 2]);

const BRANCHES: [&str; 29] = [
    "contact", "no contact", "ray 0 mesh", "slot made", "weighting", "held raised", "+0x8cae10", "extra taken", "extra first mesh", "missed ray (normal −dir)",
    "unloaded ray", "x clamped", "slot reused", "lanes (8+)", "blend", "fallback", "layered", "promoted", "mix add", "single ray", "forced", "no mesh at all",
    "relax hit", "relax miss", "relax assigned", "relax n > 15", "relax rest ≥ 4", "relax rest < 4", "relax kept 15",
];
struct Tally {
    checks: usize,
    wrong: usize,
    hits: [usize; 29],
    lines: Vec<String>,
}
static TALLY: Mutex<Tally> = Mutex::new(Tally { checks: 0, wrong: 0, hits: [0; 29], lines: Vec::new() });

unsafe fn v3(at: usize) -> [f32; 3] {
    [read(at), read(at + 4), read(at + 8)]
}
fn bits(v: [f32; 3]) -> [u32; 3] {
    v.map(f32::to_bits)
}
unsafe fn put(saved: &mut Vec<(usize, Vec<u8>)>, at: usize, v: &[u8]) {
    saved.push((at, std::slice::from_raw_parts(at as *const u8, v.len()).to_vec()));
    std::ptr::copy_nonoverlapping(v.as_ptr(), at as *mut u8, v.len());
}
/// +0x5f4420 on Tyre+0x3a0: the frame object's slot
unsafe fn frame(t: usize) -> usize {
    let o = read::<usize>(t + 0x3a0);
    let at = match read::<u8>(o + 54) {
        1 | 2 | 5 => o + 64,
        3 => o + 96,
        4 => o + 56,
        _ => return 0,
    };
    read(at)
}
/// a mesh's surface: its vtable slot +16
unsafe fn surface(mesh: usize) -> usize {
    let f: extern "C" fn(usize) -> usize = std::mem::transmute(read::<usize>(read::<usize>(mesh) + 16));
    f(mesh)
}
unsafe fn bytes200(at: usize) -> Mix {
    std::slice::from_raw_parts(at as *const u8, 200).try_into().unwrap()
}
static HELD: [u8; 1024] = {
    let mut b = [0u8; 1024];
    let mut k = 0;
    while k < 1024 {
        b[k] = (k % 3 == 0) as u8;
        k += 1;
    }
    b
};
/// the wheel and the extension's per-wheel slots
unsafe fn wheel(t: usize) -> usize {
    read::<i32>(t + 0x628) as usize
}

/// CSP_ORACLE_RAYS=1, by step % 8: 1 ENABLE_RAY_FORCE_WEIGHTING flipped, 2 a held list (every third
/// ray, scale 1.5), 3 the extra source on (its answer replaced at +0x6a2c40 by a weight 0.3 on the
/// first hit mesh), 4 the same with ray 0's mesh dropped, 5 a single ray (n = m = 0), 6 no ray loaded
/// (every distance past its ray; on every other such step no mesh either), 7 a profile of 9, the
/// promotion flipped and +0x8cae10 off. +0x8cae10 is also switched on at 1, 3 and 6 (rates of
/// CSP's own when it has enough, else 32 made-up ones), and at 3 ray 0's values are 17, 20 or 24.
unsafe fn force(context: usize, dll: usize, step: usize, saved: &mut Vec<(usize, Vec<u8>)>) -> u32 {
    if std::env::var_os("CSP_ORACLE_RAYS").is_none() {
        return 0;
    }
    let (t, rbp) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xa0));
    let o = read::<usize>(read::<usize>(rbp - 0x60) + 0x210);
    let k = (step % 8) as u32;
    let (rays, hits) = (read::<usize>(read::<usize>(context + 0xe8)), read::<usize>(read::<usize>(context + 0xb0)));
    let count = read::<u32>(read::<usize>(context + 0xe8) + 8) as usize;
    match k {
        1 => *((rbp - 0x70) as *mut u8) ^= 1,
        2 => {
            put(saved, rbp + 0x310, &(HELD.as_ptr() as usize).to_le_bytes());
            put(saved, rbp + 0x228, &1.5f32.to_le_bytes());
        }
        3 | 4 => {
            let car = read::<i32>(read::<usize>(t + 0x640) + 0x3238) as usize;
            put(saved, dll + 0x280_3226, &[1]);
            put(saved, dll + 0x281_7480 + car, &[1]);
            if k == 4 {
                *(hits as *mut usize) = 0;
            }
        }
        5 => {
            *((rbp - 0x10) as *mut i32) = 0;
            *((rbp + 0x1c8) as *mut i64) = 0;
            *((rbp - 0x6c) as *mut i32) = 0;
        }
        6 => {
            for j in 0..count {
                let len = read::<f32>(rays + 28 * j + 24);
                ((hits + 24 * j + 20) as *mut f32).write(len + 1.0);
                if step % 16 == 6 {
                    ((hits + 24 * j) as *mut usize).write(0);
                }
            }
        }
        7 => {
            *((rbp + 0x110) as *mut i32) = 9;
            put(saved, o + 0x7aa, &[read::<u8>(o + 0x7aa) ^ 1]);
            *((rbp - 0x6f) as *mut u8) = 0;
        }
        _ => {}
    }
    if matches!(k, 1 | 3 | 6) {
        *((rbp - 0x6f) as *mut u8) = 1;
        let y = read::<usize>(o + 0x20) + 0x5d8;
        if (read::<usize>(y + 8) - read::<usize>(y)) / 4 < 24 {
            let r: &'static mut [f32] = Vec::leak((0..32).map(|j| [0.0, 0.25, 1.5, 7.0][j % 4] + j as f32 * 0.03).collect());
            let (b, e) = (r.as_ptr() as usize, r.as_ptr() as usize + 128);
            put(saved, y, &[b.to_le_bytes(), e.to_le_bytes(), e.to_le_bytes()].concat());
        }
    }
    if k == 3 {
        let n = [17, 20, 24][step / 8 % 3];
        let v: &'static mut [f32] = Vec::leak((0..n).map(|j| j as f32 * 0.01).collect());
        let (b, e) = (v.as_ptr() as usize, v.as_ptr() as usize + 4 * n);
        let at = read::<usize>(o + 0x2080 + 24 * wheel(t)) + 8;
        put(saved, at, &[b.to_le_bytes(), e.to_le_bytes(), e.to_le_bytes()].concat());
    }
    k
}

/// +0x8cae10's entries for the wheel (o+0x2080 + 24·wheel, 32 bytes each: +4 the last answer, +8 a vector)
unsafe fn entries(at: usize) -> Vec<RelaxEntry> {
    let (b, e) = (read::<usize>(at), read::<usize>(at + 8));
    (0..(e - b) / 32)
        .map(|j| {
            let v = b + 32 * j + 8;
            let (vb, ve) = (read::<usize>(v), read::<usize>(v + 8));
            RelaxEntry { last: read(b + 32 * j + 4), v: (0..(ve - vb) / 4).map(|k| read(vb + 4 * k)).collect() }
        })
        .collect()
}

pub unsafe fn start(context: usize, dll: usize, step: usize, thread: u32) {
    SWITCHES.lock().unwrap().get_or_insert([0x280_320a, 0x280_3207, 0x27f_91a5].map(|at| read::<u8>(dll + at)));
    let mut saved = Vec::new();
    let forced = force(context, dll, step, &mut saved);
    let (t, rbp) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xa0));
    let ext = read::<usize>(rbp - 0x60);
    let o = read::<usize>(ext + 0x210);
    let w = wheel(t);
    let car = read::<i32>(read::<usize>(t + 0x640) + 0x3238) as usize;
    let (rv, hv) = (read::<usize>(context + 0xe8), read::<usize>(context + 0xb0));
    let count = read::<u32>(rv + 8) as usize;
    assert_eq!(count, read::<u32>(hv + 8) as usize, "rays and hits");
    let rays: Vec<Ray> = (0..count).map(|j| std::array::from_fn(|k| read(read::<usize>(rv) + 28 * j + 4 * k))).collect();
    let mut meshes = Vec::new();
    let hits: Vec<Hit> = (0..count)
        .map(|j| {
            let at = read::<usize>(hv) + 24 * j;
            let m = read::<usize>(at);
            let mesh = (m != 0).then(|| meshes.iter().position(|&x| x == m).unwrap_or_else(|| { meshes.push(m); meshes.len() - 1 }) as u32);
            Hit { mesh, normal: v3(at + 8), distance: read(at + 20) }
        })
        .collect();
    let n = read::<i32>(rbp - 0x10);
    assert_eq!(n as i64, read::<i64>(rbp + 0x1c8), "the grid's n");
    let table: Vec<[f64; 3]> = (0..=n as usize).map(|j| std::array::from_fn(|k| read(read::<usize>(read::<usize>(rbp + 0x1e0)) + 24 * j + 8 * k))).collect();
    let held_at = read::<usize>(rbp + 0x310);
    let held = (held_at != 0).then(|| std::slice::from_raw_parts(held_at as *const u8, count).to_vec());
    assert_eq!(read::<usize>(context + 0xe0), 0, "r13 (the mix slot local) at the entry");
    let slot_at = ext + 0x338 + 8 * w;
    let slot = (read::<usize>(slot_at) != 0).then(|| bytes200(read(slot_at)));
    let input = ProcIn {
        rays: &[],
        hits: &[],
        n,
        m: read(rbp - 0x6c),
        table: &[],
        profile_len: read(rbp + 0x110),
        weighting: read::<u8>(rbp - 0x70) != 0,
        rate: read(rbp + 0x10),
        held: None,
        held_scale: read(rbp + 0x228),
        slip: read::<u8>(rbp - 0x6f) != 0,
        extra: frame(t) != 0 && read::<u8>(dll + 0x280_3226) != 0 && read::<u8>(dll + 0x281_7480 + car) != 0,
        width: read(t + 0xc),
        blend: read(t + 0x4ec),
        fallback_len: read(t + 0x424),
        layered: read::<i32>(o + 0x238) >= 4,
        reach: read(rbp + 0x190),
        angle: read(rbp + 0x1a0),
        grid_rays: read(rbp + 0x294),
        patch_mix: read(o + 0x2250 + 4 * w),
        promoted: read::<u8>(o + 0x7aa) != 0,
        wheel: v3(rbp + 0x40),
        axis: v3(rbp + 0x5e0),
    };
    let locals = ProcLocals { count: read(rbp + 0xa8), normal_sum: v3(rbp + 0x270), point_sum: v3(rbp - 0x20) };
    let slip_at = o + 0x20f0 + 4 * w;
    let entries_at = o + 0x2080 + 24 * w;
    let y = read::<usize>(o + 0x20);
    let need = entries(entries_at).iter().map(|e| e.v.len().max(15)).max().unwrap_or(15);
    // CSP reads as many rates as a ray has values, past the vector's end if it is shorter: the port can't
    let mut rates = Vec::new();
    if input.slip {
        let rates_len = (read::<usize>(y + 0x5e0) - read::<usize>(y + 0x5d8)) / 4;
        assert!(rates_len >= need, "+0x8cae10: {rates_len} rates for {need} values");
        assert!(entries(entries_at).len() >= count, "+0x8cae10: fewer entries than rays");
        rates = (0..need).map(|k| read(read::<usize>(y + 0x5d8) + 4 * k)).collect();
        RELAX.lock().unwrap().get_or_insert((rates_len, read(y + 0x5f0), read(read::<usize>(context + 0x98) + 0x60)));
    }
    let open = Open {
        thread,
        tyre: t,
        rbp,
        rays,
        hits,
        meshes,
        table,
        held,
        input,
        locals,
        slot_at,
        slot,
        slip_at,
        slip_sum: read(slip_at),
        entries: entries(entries_at),
        entries_at,
        rates,
        scale: read(y + 0x5f0),
        dt: read(read::<usize>(context + 0x98) + 0x60),
        extra: None,
        extra_v_at: o + 0x2160 + 12 * w,
        extra_v_old: {
            let now = bits(v3(o + 0x2160 + 12 * w));
            let mut wrote = WROTE.lock().unwrap();
            if let Some(k) = wrote.iter().position(|e| e.0 == o + 0x2160 + 12 * w) {
                let (_, before) = wrote.remove(k);
                RESTORED.lock().unwrap()[(now != before) as usize] += 1;
            }
            now
        },
        force: forced,
        saved,
    };
    OPEN.lock().unwrap().push(open);
}

/// +0x6a2c40: +0x925570's answer (replaced when forced).
pub unsafe fn answer(context: usize, thread: u32) {
    let mut v = OPEN.lock().unwrap();
    let Some(o) = v.iter_mut().rev().find(|o| o.thread == thread) else { return };
    let xmm0 = context + 0x1a0;
    let rbp = o.rbp;
    if matches!(o.force, 3 | 4) {
        if let Some(j) = o.hits.iter().position(|h| h.mesh.is_some()) {
            let mesh = o.meshes[o.hits[j].mesh.unwrap() as usize];
            *(xmm0 as *mut f32) = 0.3;
            *((rbp + 0x198) as *mut usize) = mesh;
            for (at, v) in [(0x170, o.input.wheel), (0x180, [0.0, 1.0, 0.0]), (0x200, [1.0, 2.0, 3.0])] {
                (0..3).for_each(|k| ((rbp + at + 4 * k) as *mut f32).write(v[k]));
            }
        }
    }
    let m = read::<usize>(rbp + 0x198);
    let mesh = (m != 0).then(|| o.meshes.iter().position(|&x| x == m).unwrap_or_else(|| { o.meshes.push(m); o.meshes.len() - 1 }) as u32);
    o.extra = Some(Extra { weight: read(xmm0), mesh, point: v3(rbp + 0x170), normal: v3(rbp + 0x180), v: v3(rbp + 0x200) });
}

pub unsafe fn end(context: usize, dll: usize, at: usize, step: usize, thread: u32) {
    let o = {
        let mut v = OPEN.lock().unwrap();
        let Some(k) = v.iter().rposition(|o| o.thread == thread) else { return };
        v.remove(k)
    };
    let (t, rbp) = (o.tyre, o.rbp);
    let i = ProcIn { rays: &o.rays, hits: &o.hits, table: &o.table, held: o.held.as_deref(), ..o.input.clone() };
    let mut l = o.locals;
    let mut slot = o.slot;
    let mut profile = Vec::new();
    let mut slip_sum = o.slip_sum;
    let get_dy: extern "C" fn(usize, f32) -> f32 = std::mem::transmute(dll + 0x6a_abf0);
    let get_dx: extern "C" fn(usize, f32) -> f32 = std::mem::transmute(dll + 0x6a_ad30);
    let mut ents = o.entries.clone();
    let mut relax = Relax { entries: &mut ents, rates: &o.rates, scale: o.scale, dt: o.dt };
    let mut extras = 0;
    let out = process(
        &i,
        &mut l,
        &mut slot,
        &mut profile,
        &mut slip_sum,
        &|load| (get_dy(t, load), get_dx(t, load)),
        &mut relax,
        &mut || {
            extras += 1;
            o.extra.unwrap_or(Extra { weight: f32::NAN, mesh: None, point: [0.0; 3], normal: [0.0; 3], v: [0.0; 3] })
        },
        &|m| bytes200(surface(o.meshes[m as usize])),
    );
    let w = wheel(t);
    let ext = read::<usize>(rbp - 0x60);
    let obj = read::<usize>(ext + 0x210);
    let pv = ext + 0x3d8 + 16 * w;
    let got_profile: Vec<u32> = (0..read::<u32>(pv + 8) as usize).map(|k| read(read::<usize>(pv) + 4 * k)).collect();
    let want_profile: Vec<u32> = profile.iter().map(|v| v.to_bits()).collect();
    let layered_ok = !out.layered_copy || {
        let tv = read::<usize>(read::<usize>(rbp + 0x18) + 0xe8 + 8 * w) + 0xe8;
        (0..read::<u32>(tv + 8) as usize).map(|k| read::<u32>(read::<usize>(tv) + 4 * k)).collect::<Vec<_>>() == want_profile
    };
    let debug: extern "C" fn() -> usize = std::mem::transmute(dll + 0x72_d200);
    let found = at == 0x6a_3972;
    let first = read::<usize>(rbp + 0x60);
    let slot_ptr = read::<usize>(o.slot_at);
    let surface_got = if found { read::<usize>(context + 0xe8) } else { 0 };
    let want = (
        (out.found, out.mesh.map(|m| o.meshes[m as usize]), if out.found { surface(o.meshes[out.mesh.unwrap() as usize]) } else { 0 }),
        if out.found { (bits(out.point), bits(out.normal)) } else { ([0; 3], [0; 3]) },
        (l.count, bits(l.normal_sum), bits(l.point_sum)),
        want_profile.clone(),
        (out.mixing.then_some(slot_ptr), slot.map(|s| s.to_vec())),
        (slip_sum.to_bits(), out.patch.to_bits(), out.patch.to_bits()),
        out.t2160.map(bits),
        ents.iter().map(|e| (e.last.to_bits(), e.v.iter().map(|v| v.to_bits()).collect::<Vec<_>>())).collect::<Vec<_>>(),
    );
    let got = (
        (found, (first != 0).then_some(first), surface_got),
        if found { (bits(v3(rbp + 0x88)), bits([read(rbp - 8), read(rbp - 4), read(rbp)])) } else { ([0; 3], [0; 3]) },
        (read::<i32>(rbp + 0xa8), bits(v3(rbp + 0x270)), bits(v3(rbp - 0x20))),
        got_profile,
        ((read::<usize>(rbp + 0xb8) != 0).then(|| read::<usize>(rbp + 0xb8)), (slot_ptr != 0).then(|| bytes200(slot_ptr).to_vec())),
        (read::<u32>(o.slip_at), read::<u32>(obj + 0x590 + 4 * w), read::<u32>(debug() + 0x22b0 + 4 * w)),
        out.t2160.map(|_| bits(v3(o.extra_v_at))),
        entries(o.entries_at).iter().map(|e| (e.last.to_bits(), e.v.iter().map(|v| v.to_bits()).collect::<Vec<_>>())).collect::<Vec<_>>(),
    );
    for (at, v) in o.saved.iter().rev() {
        std::ptr::copy_nonoverlapping(v.as_ptr(), *at as *mut u8, v.len());
    }
    if out.t2160.is_some_and(|v| bits(v) != o.extra_v_old) {
        WROTE.lock().unwrap().push((o.extra_v_at, o.extra_v_old));
    }
    let lateral = |c: usize| ((o.table[c][0]) as f32 * -2.0) / o.input.width;
    let mut t = TALLY.lock().unwrap();
    t.checks += 1;
    let b = [
        out.found,
        !out.found,
        o.hits[0].mesh.is_some(),
        o.slot.is_none() && slot.is_some(),
        i.weighting,
        i.held.is_some_and(|h| o.hits.iter().zip(&o.rays).enumerate().any(|(k, (hit, r))| h[k] != 0 && hit.mesh.is_some() && r[6] - hit.distance > 0.0)),
        i.slip,
        out.t2160.is_some(),
        out.t2160.is_some() && o.hits[0].mesh.is_none(),
        o.hits.iter().any(|h| h.mesh.is_none()),
        o.hits.iter().zip(&o.rays).any(|(h, r)| { let p = r[6] - h.distance; p <= 0.0 || p.is_nan() }),
        (0..o.table.len()).any(|c| lateral(c).abs() > 1.0),
        o.slot.is_some(),
        profile.len() >= 8 || i.profile_len >= 8,
        i.blend != 0.0,
        profile.len() as i32 == i.fallback_len && i.profile_len as i32 != i.fallback_len,
        out.layered_copy,
        i.promoted && out.found,
        o.hits.iter().filter(|h| h.mesh.is_some()).count() > 1,
        i.n == 0 && i.m == 0,
        o.force != 0,
        out.mesh.is_none(),
        i.slip && o.hits.iter().any(|h| h.mesh.is_some()),
        i.slip && o.hits.iter().any(|h| h.mesh.is_none()),
        i.slip && o.entries[..o.rays.len()].iter().any(|e| e.v.len() < 15),
        i.slip && o.entries[..o.rays.len()].iter().any(|e| e.v.len() > 15),
        i.slip && o.entries[..o.rays.len()].iter().any(|e| e.v.len().max(15) % 8 >= 4),
        i.slip && o.entries[..o.rays.len()].iter().any(|e| (1..4).contains(&(e.v.len().max(15) % 8))),
        i.slip && o.entries[..o.rays.len()].iter().any(|e| e.v.len() == 15),
    ];
    b.iter().enumerate().for_each(|(k, &h)| t.hits[k] += h as usize);
    if want != got || extras > 1 || !layered_ok {
        t.wrong += 1;
        if t.lines.len() < 12 {
            t.lines.push(format!("  step {step} wheel {w} force {}: layered {layered_ok} extras {extras}\n    csp  {got:?}\n    port {want:?}", o.force));
        }
    }
}

pub fn finish() -> String {
    let t = TALLY.lock().unwrap();
    if t.checks == 0 {
        return if crate::never_ran('E') { "ray processing (+0x6a27f7): FAILED, armed and never ran\n".to_string() } else { String::new() };
    }
    let mut s = format!("ray processing (+0x6a27f7): {} calls, {} differ from the port's csp::tyre_proc::process\n", t.checks, t.wrong);
    s.push_str(&format!("  +0x8cae10 (rates, scale, step argument): {:?}\n", RELAX.lock().unwrap()));
    let r = *RESTORED.lock().unwrap();
    s.push_str(&format!("  o+0x2160 written by G1, at the slot's next G1: put back {}, not {}\n", r[0], r[1]));
    s.push_str(&format!("  switches (sooner +0x280320a, smooth +0x2803207, body hint +0x27f91a5): {:?}\n", SWITCHES.lock().unwrap()));
    let ran: Vec<String> = BRANCHES.iter().zip(t.hits).map(|(n, h)| format!("{n} {h}")).collect();
    s.push_str(&format!("  branches: {}\n", ran.join(", ")));
    t.lines.iter().for_each(|l| s.push_str(&format!("{l}\n")));
    s
}
