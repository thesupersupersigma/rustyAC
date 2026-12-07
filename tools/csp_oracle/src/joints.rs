// SPDX-License-Identifier: GPL-3.0-or-later

//! Break kind `j` on CSP's contact joint maker (+0x92c9f0, (world, contacts, n, g1, g2)): at the
//! entry the oracle keeps the contacts, both geoms' sides, the switches, the bodies and the head of
//! the world's joint list, and puts a break (kind `k`) on the return site. There it walks the
//! joints CSP added and compares them with `rustyac_ode::csp_collide::contact_joints` on the same
//! inputs: count, kind, contact (surface, geometry, fdir1) bit for bit, bodies, reverse flag.
//! Each entry also runs CSP's deep-contact softening (+0x91c520) and the port's on made-up
//! inputs under both MXCSR settings. The port's normal smoothing starts from CSP's world state at
//! the entry (+12880..+12920) and is compared with it at the return (C5l Resume 17).
//! CSP_ORACLE_JOINTS=1 turns the joint maker's smoothing on (`SMOOTH_COLLISIONS` set, its copy from
//! the core's creation +0x27f91a5 clear) and forces, on every tenth call for a car mesh against the
//! track, in turn what no lap reaches: a tagged track surface (every other time with the normals
//! turned towards z), the track geom's category 2, `ENABLE_MESH_COLLIDER_SOONER` off, the world's
//! last normal reversed, the mesh's d at 0.5 or NaN (that call's joints get the plain surface after
//! the compare, so the drive goes on), the copy +0x27f91a5 set; and now and then (one of them a
//! tagged call) hands the pair over the other way round ([`swap`]).

use crate::read;
use rustyac_ode::csp_btl::ContactGeom;
use rustyac_ode::csp_collide::{contact_joints, soften, NewJoint, Side, Smooth, Switches};
use std::collections::HashMap;
use std::sync::Mutex;

struct Call {
    hit: u64,
    world: usize,
    dll: usize,
    pair: (usize, usize),
    smooth: Smooth,
    /// what the forcing changed for this call only: (address, old value, bytes)
    saved: Vec<(usize, u64, usize)>,
    head: usize,
    contacts: Vec<ContactGeom>,
    sides: [Side; 2],
    bodies: Vec<usize>,
    words: Vec<Vec<u64>>,
    switches: Switches,
    batched: bool,
}

#[derive(Default)]
struct State {
    hits: u64,
    compared: u64,
    joints: u64,
    contacts: u64,
    skipped: u64,
    differ: u64,
    unhandled: HashMap<&'static str, u64>,
    paths: HashMap<String, u64>,
    notes: Vec<String>,
    rng: u64,
    soft: [(u64, u64); 2],
    open: HashMap<u32, Vec<Call>>,
    mesh_calls: u64,
    /// the mesh calls [`swap`] saw
    swap_calls: u64,
    /// the forced call with d NaN (its joints get the plain surface after the compare)
    nan_call: bool,
}

/// A stand-in tagged surface object: floats +48..+56 its motion.
static mut FAKE_TAG: [f32; 16] = [0.0; 16];

/// CSP's hash of a geom pair (+0x92d01e: +0x1647300 of each pointer, then a boost-style combine).
pub(crate) unsafe fn pair_hash(dll: usize, g1: usize, g2: usize) -> u32 {
    let h: extern "C" fn(*const usize, usize) -> u64 = std::mem::transmute(dll + 0x164_7300);
    let (a, b) = (h(&g1, 8), h(&g2, 8));
    let x = ((a >> 2).wrapping_add(0x9e37_79b9).wrapping_add((a << 6).wrapping_add(b))) ^ a;
    (x >> 32) as u32 ^ x as u32
}

/// The world's smoothing state (+12880..+12920) as the port keeps it: the pair is the first of
/// `pairs` whose hash CSP holds.
pub(crate) unsafe fn smooth_state(world: usize, dll: usize, mut pairs: impl Iterator<Item = (usize, usize)>) -> Smooth {
    let v = |o: usize| [read::<f32>(world + o), read(world + o + 4), read(world + o + 8)];
    let h = read::<u32>(world + 12916);
    Smooth { pos: v(12880), last: v(12892), stored: v(12904), pair: pairs.find(|&(a, b)| pair_hash(dll, a, b) == h), on: read::<u8>(world + 12920) != 0 }
}

fn smooth_bits(s: &Smooth) -> ([u32; 9], Option<(usize, usize)>, bool) {
    let mut b = [0; 9];
    for (i, v) in s.pos.iter().chain(&s.last).chain(&s.stored).enumerate() {
        b[i] = v.to_bits();
    }
    (b, s.pair, s.on)
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

unsafe fn words(at: usize, n: usize) -> Vec<u64> {
    (0..n).map(|i| read::<u64>(at + 8 * i)).collect()
}

pub(crate) unsafe fn side(geom: usize) -> (Side, usize) {
    let data = read::<usize>(geom + 0x10);
    let body = read::<usize>(geom + 0x18);
    let user = if body != 0 { read::<usize>(body + 0x28) } else { 0 };
    let special = user != 0 && read::<u8>(user + 152) != 0 && read::<u8>(user + 153) == 0;
    let grip = user != 0 && read::<u8>(user + 159) & 1 != 0;
    let bits = if user != 0 { read::<u8>(user + 159) } else { 0 };
    let weight = if bits & 2 != 0 {
        1.0
    } else if bits & 4 != 0 {
        f32::from_bits(0x3e99_999a)
    } else {
        0.0
    };
    let class = read::<i32>(geom + 8);
    // a car mesh collider's object +40 (d); the joint maker reads it only on the side with the body
    // (a track geom's data has something else there: 0 there and on boxes, as the port keeps it)
    let d = if class == 8 && body != 0 && data != 0 && data & 1 == 0 { read::<f32>(data + 40) } else { 0.0 };
    let tag = (class == 8 && data & 1 != 0).then(|| {
        let t = data & !1;
        [read(t + 48), read(t + 52), read(t + 56)]
    });
    (Side { class, no_data: data == 0 || data & 1 != 0, body: None, grip, special, weight, d, tag, category: read(geom + 0x90) }, body)
}

/// The maker's entry: `rsp` is the stack pointer at the break (the fifth argument at +0x28).
pub(crate) unsafe fn enter(world: usize, buf: usize, n: i32, g1: usize, rsp: usize, dll: usize, thread: u32) {
    let g2 = read::<usize>(rsp + 0x28);
    let mut guard = STATE.lock().unwrap();
    let st = guard.get_or_insert_with(Default::default);
    st.hits += 1;
    let saved = if std::env::var_os("CSP_ORACLE_JOINTS").is_some() { force(st, world, buf, n, g1, g2, dll) } else { Vec::new() };
    let contacts = (0..n.max(0) as usize)
        .map(|i| {
            let c = buf + i * 96;
            ContactGeom { pos: read(c), normal: read(c + 32), depth: read(c + 64), g1: read(c + 72), g2: read(c + 80), side1: read(c + 88), side2: read(c + 92) }
        })
        .collect();
    let (mut s1, p1) = side(g1);
    let (mut s2, p2) = side(g2);
    let mut bodies = Vec::new();
    for (s, p) in [(&mut s1, p1), (&mut s2, p2)] {
        if p != 0 {
            s.body = Some(bodies.len());
            bodies.push(p);
        }
    }
    let switches = switches(dll, &bodies);
    let path = format!("classes {} {} bodies {} {} data {} {} tag {} {} cat {} {} sw {:?} smooth now {} copy {}", s1.class, s2.class, p1 != 0, p2 != 0, !s1.no_data, !s2.no_data, s1.tag.is_some(), s2.tag.is_some(), s1.category, s2.category, switches, read::<u8>(dll + 0x280_3207), read::<u8>(dll + 0x27f_91a5));
    *st.paths.entry(path).or_default() += 1;
    let call = Call {
        hit: st.hits,
        world,
        dll,
        pair: (g1, g2),
        smooth: smooth_state(world, dll, std::iter::once((g1, g2))),
        saved,
        head: read::<usize>(read::<usize>(world + 0x10) + 0x30),
        contacts,
        sides: [s1, s2],
        words: bodies.iter().map(|&b| words(b, 0x60)).collect(),
        bodies,
        switches,
        batched: read::<u8>(world + 0x3279) != 0,
    };
    st.open.entry(thread).or_default().push(call);
    soft_check(st, dll);
}

/// CSP_ORACLE_JOINTS, at the maker's entry before [`enter`]: on some calls for a car mesh against
/// the track the pair the other way round, as `dCollide` hands a reversed pair (the geoms swapped
/// in `context`'s r9 and the stack, each contact's normal reversed and its geoms and sides
/// swapped). Returns the first geom.
pub(crate) unsafe fn swap(context: usize, buf: usize, n: i32, g1: usize, rsp: usize) -> usize {
    if std::env::var_os("CSP_ORACLE_JOINTS").is_none() {
        return g1;
    }
    let g2 = read::<usize>(rsp + 0x28);
    let (b1, b2) = (read::<usize>(g1 + 0x18), read::<usize>(g2 + 0x18));
    if read::<i32>(g1 + 8) != 8 || read::<i32>(g2 + 8) != 8 || (b1 != 0) == (b2 != 0) {
        return g1;
    }
    let count = {
        let mut guard = STATE.lock().unwrap();
        let st = guard.get_or_insert_with(Default::default);
        st.swap_calls += 1;
        st.swap_calls
    };
    // 80 + 140j: the same call as force's tagged k = 8, 22, ..
    if count % 140 != 80 && count % 25 != 3 {
        return g1;
    }
    *((context + 0xc0) as *mut usize) = g2;
    *((rsp + 0x28) as *mut usize) = g1;
    for i in 0..n.max(0) as usize {
        let c = buf + i * 96;
        for o in [32, 40, 48] {
            *((c + o) as *mut f64) = -read::<f64>(c + o);
        }
        let (a, b) = (read::<usize>(c + 72), read::<usize>(c + 80));
        (*((c + 72) as *mut usize), *((c + 80) as *mut usize)) = (b, a);
        let (a, b) = (read::<i32>(c + 88), read::<i32>(c + 92));
        (*((c + 88) as *mut i32), *((c + 92) as *mut i32)) = (b, a);
    }
    g2
}

/// CSP_ORACLE_JOINTS: for a car mesh against the track, the next forced input (see the top).
unsafe fn force(st: &mut State, world: usize, buf: usize, n: i32, g1: usize, g2: usize, dll: usize) -> Vec<(usize, u64, usize)> {
    let mut saved = Vec::new();
    let mut put = |at: usize, v: u64, size: usize| {
        saved.push((at, read::<u64>(at), size));
        std::ptr::copy_nonoverlapping(&v as *const u64 as *const u8, at as *mut u8, size);
    };
    *((dll + 0x280_3207) as *mut u8) = 1;
    *((dll + 0x27f_91a5) as *mut u8) = 0;
    let (b1, b2) = (read::<usize>(g1 + 0x18), read::<usize>(g2 + 0x18));
    if read::<i32>(g1 + 8) != 8 || read::<i32>(g2 + 8) != 8 || (b1 != 0) == (b2 != 0) {
        return saved;
    }
    st.mesh_calls += 1;
    if !st.mesh_calls.is_multiple_of(10) {
        return saved;
    }
    let k = st.mesh_calls / 10;
    let (car, track) = if b1 != 0 { (g1, g2) } else { (g2, g1) };
    match k % 7 {
        1 => {
            let r = st.rng.wrapping_mul(0x2545_f491_4f6c_dd1d) ^ k;
            st.rng = r | 1;
            let t = &raw mut FAKE_TAG;
            for i in 0..3 {
                (*t)[12 + i] = if k % 21 == 1 { 0.0 } else { ((r >> (16 * i)) & 0xffff) as f32 / 65535.0 - 0.5 };
            }
            put(track + 0x10, t as usize as u64 | 1, 8);
            if k % 14 == 8 {
                // the contacts' normals turned towards z: the plane space's other branch
                for i in 0..n.max(0) as usize {
                    let c = buf + i * 96;
                    // the largest component swapped into z
                    let m = (0..3).max_by(|&a, &b| read::<f64>(c + 32 + 8 * a).abs().total_cmp(&read::<f64>(c + 32 + 8 * b).abs())).unwrap();
                    let (v, z) = (read::<u64>(c + 32 + 8 * m), read::<u64>(c + 48));
                    *((c + 32 + 8 * m) as *mut u64) = z;
                    *((c + 48) as *mut u64) = v;
                }
                st.notes.push(format!("forced call {k}: {n} contacts, normals turned towards z, first {:?}", [read::<f64>(buf + 32), read::<f64>(buf + 40), read::<f64>(buf + 48)]));
            }
        }
        2 => put(track + 0x90, 2, 4),
        3 => put(dll + 0x280_320a, 0, 1),
        4 => {
            for o in [12892, 12896, 12900] {
                *((world + o) as *mut f32) = -read::<f32>(world + o);
            }
        }
        5 => {
            let data = read::<usize>(car + 0x10);
            if data != 0 && data & 1 == 0 {
                put(data + 40, if k % 14 == 5 { f32::NAN } else { 0.5f32 }.to_bits() as u64, 4);
                st.nan_call = k % 14 == 5;
            }
        }
        6 => put(dll + 0x27f_91a5, 1, 1),
        _ => {}
    }
    saved
}

/// CSP's softening (+0x91c520) and the port's on made-up inputs, both MXCSR settings.
unsafe fn soft_check(st: &mut State, dll: usize) {
    type Soft = extern "C" fn(*mut f64, *mut f64, f32, f32);
    let csp: Soft = std::mem::transmute(dll + 0x91_c520);
    if st.rng == 0 {
        st.rng = 0x9e37_79b9_7f4a_7c15;
    }
    let mut next = || {
        st.rng ^= st.rng << 13;
        st.rng ^= st.rng >> 7;
        st.rng ^= st.rng << 17;
        st.rng
    };
    let u = |r: u64| (r >> 11) as f64 / (1u64 << 53) as f64;
    let mut cases = Vec::new();
    for i in 0..24 {
        let limit = [0.1f32, 0.07, 0.3, u(next()) as f32, 1e-40, 0.0][i % 6];
        let depth = match i % 4 {
            0 => limit + (u(next()) * 0.5) as f32,
            1 => (u(next()) * 2.0) as f32,
            2 => [f32::NAN, f32::INFINITY, 1e-40, limit, limit * 2.0, -0.0][(next() % 6) as usize],
            _ => f32::from_bits(next() as u32),
        };
        let erp = match i % 3 {
            0 => 0.3,
            1 => u(next()),
            _ => [0.0, 1.0, f64::NAN, 1e-310, f64::from_bits(next())][(next() % 5) as usize],
        };
        let cfm = match i % 5 {
            0 => 0.0001,
            1 => u(next()) * 1e-2,
            _ => [0.0, 1e-310, f64::INFINITY, f64::from_bits(next()), 0.0009523809523809524][(next() % 5) as usize],
        };
        cases.push((erp, cfm, depth, limit));
    }
    let mut csr_old = 0u32;
    std::arch::asm!("stmxcsr [{}]", in(reg) &mut csr_old, options(nostack, preserves_flags));
    for (k, csr) in [0x1f80u32, 0x9fc0].into_iter().enumerate() {
        std::arch::asm!("ldmxcsr [{}]", in(reg) &csr, options(nostack, preserves_flags, readonly));
        for &(erp, cfm, depth, limit) in &cases {
            let (mut e, mut c) = (erp, cfm);
            csp(&mut e, &mut c, depth, limit);
            let (pe, pc) = soften(erp, cfm, depth, limit);
            st.soft[k].0 += 1;
            if (e.to_bits(), c.to_bits()) != (pe.to_bits(), pc.to_bits()) {
                st.soft[k].1 += 1;
                if st.notes.len() < 20 {
                    st.notes.push(format!("soften mxcsr {csr:#x} ({erp:e}, {cfm:e}, {depth:e}, {limit:e}): csp ({e:e}, {c:e}) port ({pe:e}, {pc:e})"));
                }
            }
        }
    }
    std::arch::asm!("ldmxcsr [{}]", in(reg) &csr_old, options(nostack, preserves_flags, readonly));
}

/// The maker's return site.
pub(crate) unsafe fn leave(thread: u32) {
    let mut guard = STATE.lock().unwrap();
    let Some(st) = guard.as_mut() else { return };
    let Some(call) = st.open.get_mut(&thread).and_then(|v| v.pop()) else { return };
    let nan = std::mem::take(&mut st.nan_call);
    for &(at, v, size) in call.saved.iter().rev() {
        std::ptr::copy_nonoverlapping(&v as *const u64 as *const u8, at as *mut u8, size);
    }
    // the joints CSP added, oldest first
    let mut added = Vec::new();
    let mut j = read::<usize>(read::<usize>(call.world + 0x10) + 0x30);
    while j != 0 && j != call.head {
        added.push(j);
        j = read::<usize>(j + 0x10);
    }
    added.reverse();
    if call.batched {
        st.skipped += 1;
        *st.unhandled.entry("batched").or_default() += 1;
        return;
    }
    let bodies: Vec<_> = call.words.iter().map(|w| crate::island::body(w)).collect();
    let mut smooth = call.smooth;
    let port = match contact_joints(&call.contacts, &call.sides[0], &call.sides[1], &bodies, &call.switches, &mut smooth) {
        Ok(p) => p,
        Err(e) => {
            st.skipped += 1;
            *st.unhandled.entry(e.0).or_default() += 1;
            return;
        }
    };
    st.compared += 1;
    st.joints += added.len() as u64;
    st.contacts += call.contacts.len() as u64;
    let mut bad = Vec::new();
    if port.len() != added.len() {
        bad.push(format!("{} joints, port {}", added.len(), port.len()));
    }
    for (k, (&j, p)) in added.iter().zip(&port).enumerate() {
        if let Some(d) = differs(k, j, p, &call.bodies) {
            bad.push(d);
        }
    }
    if nan {
        for &j in &added {
            for (o, v) in [(0xa8, 0x701c), (0xb0, 0.25f64.to_bits()), (0xd8, 0.01f64.to_bits()), (0xe8, 0.3f64.to_bits()), (0xf0, 0.0001f64.to_bits())] {
                *((j + o) as *mut u64) = v;
            }
        }
    }
    let csp = smooth_state(call.world, call.dll, std::iter::once(call.pair));
    if smooth_bits(&csp) != smooth_bits(&smooth) {
        bad.push(format!("smoothing state csp {csp:?} port {smooth:?}"));
    }
    // what the mesh-on-track paths reached
    let [a, b] = &call.sides;
    if a.class == 8 && b.class == 8 && a.body.is_some() != b.body.is_some() {
        let mut reached = |k: &str, n: usize| *st.paths.entry(format!("mesh on track: {k}")).or_default() += n as u64;
        reached("calls", 1);
        reached("reversed joints", port.iter().filter(|p| p.reverse).count());
        reached("reversed tagged joints", port.iter().filter(|p| p.reverse && p.contact.mode == 0x70e6).count());
        reached("tagged joints", port.iter().filter(|p| p.contact.mode == 0x70e6).count());
        reached("tagged joints, |n.z| > sqrt 1/2", port.iter().filter(|p| p.contact.mode == 0x70e6 && p.geom.normal[2].abs() > std::f64::consts::FRAC_1_SQRT_2).count());
        reached("soft joints", port.iter().filter(|p| p.scale != 1.0).count());
        reached("smoothed normals", port.iter().filter(|p| p.contact.normal[..3] != p.geom.normal[..]).count());
        reached("smoothing turned on", (!call.smooth.on && smooth.on) as usize);
        reached("smoothing turned off", (call.smooth.on && !smooth.on) as usize);
    }
    if !bad.is_empty() {
        st.differ += 1;
        if st.notes.len() < 20 {
            st.notes.push(format!("hit {}: {} contacts: {}", call.hit, call.contacts.len(), bad.join("; ")));
        }
    }
}

/// A port joint's words from +0xa8 as CSP lays a contact joint out (mode .. fdir1).
pub(crate) fn contact_words(p: &NewJoint) -> Vec<u64> {
    let c = &p.contact;
    let g = &p.geom;
    let mut want: Vec<u64> = vec![c.mode as u64];
    want.extend([c.mu, c.mu2, c.rho, c.rho2, c.rho_n, c.bounce, c.bounce_vel, c.soft_erp, c.soft_cfm, c.motion1, c.motion2, c.motion_n, c.slip1, c.slip2].map(f64::to_bits));
    want.extend(c.pos.map(f64::to_bits));
    want.extend(c.normal.map(f64::to_bits));
    want.extend([c.depth.to_bits(), g.g1 as u64, g.g2 as u64, (g.side1 as u32 as u64) | ((g.side2 as u32 as u64) << 32)]);
    want.extend(c.fdir1.map(f64::to_bits));
    want
}

/// CSP's contact joint `j` against the port's `p` (`bodies` maps the port's body indices to
/// pointers): the first difference.
pub(crate) unsafe fn differs(k: usize, j: usize, p: &NewJoint, bodies: &[usize]) -> Option<String> {
    if read::<u64>(j) & 0xffff != 0x3170 {
        return Some(format!("#{k} not a contact joint"));
    }
    let want = contact_words(p);
    let got = words(j + 0xa8, want.len());
    // the mode word's high half and the vector pads are what CSP left there
    let mask = |i: usize| if i == 0 { 0xffff_ffff } else if i == 18 || i == 22 || i == 30 { 0 } else { u64::MAX };
    if let Some(i) = (0..want.len()).find(|&i| (got[i] ^ want[i]) & mask(i) != 0) {
        return Some(format!("#{k} word {i} csp {:#x} port {:#x}", got[i], want[i]));
    }
    let b0 = read::<usize>(j + 0x40);
    let b1 = read::<usize>(j + 0x58);
    let pb0 = bodies[p.b0];
    let pb1 = p.b1.map_or(0, |b| bodies[b]);
    let reverse = read::<u32>(j + 0x30) & 2 != 0;
    if (b0, b1, reverse) != (pb0, pb1, p.reverse) {
        return Some(format!("#{k} bodies {b0:#x} {b1:#x} rev {reverse}, port {pb0:#x} {pb1:#x} rev {}", p.reverse));
    }
    None
}

/// The joint maker's switches as CSP has them now; `bodies` the pair's body pointers.
pub(crate) unsafe fn switches(dll: usize, bodies: &[usize]) -> Switches {
    let flag200 = bodies.iter().any(|&b| read::<u32>(b + 0x38) & 0x200 != 0);
    Switches {
        depth_from_speed: read::<u8>(dll + 0x27f_9197) != 0,
        surface_mix: read::<u32>(dll + 0x26b_9e88) != 0,
        soft_deep: read::<u8>(dll + 0x280_3208 + 6) != 0,
        car_pairs: read::<u8>(dll + 0x280_3220 + 1) != 0 || flag200,
        sooner: read::<u8>(dll + 0x280_320a) != 0,
        smooth: read::<u8>(dll + 0x280_3207) != 0 && read::<u8>(dll + 0x27f_91a5) == 0,
    }
}

pub(crate) fn finish() -> String {
    let guard = STATE.lock().unwrap();
    let Some(st) = guard.as_ref() else { return String::new() };
    let mut s = format!(
        "joints: {} calls, {} compared ({} contacts, {} joints), {} differ, {} not ported; soften mxcsr 0x1f80 {} calls {} differ, 0x9fc0 {} calls {} differ\n",
        st.hits, st.compared, st.contacts, st.joints, st.differ, st.skipped, st.soft[0].0, st.soft[0].1, st.soft[1].0, st.soft[1].1
    );
    st.paths.iter().for_each(|(p, n)| s.push_str(&format!("  path {n}: {p}\n")));
    st.unhandled.iter().for_each(|(p, n)| s.push_str(&format!("  not ported {n}: {p}\n")));
    st.notes.iter().for_each(|n| s.push_str(&format!("  {n}\n")));
    s
}
