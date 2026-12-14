// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 22, the record tyre step's glue after Post RC: dwrite.dll 4305's tyre step
//! +0x6a0570 from +0x6a449e (Post RC's contact test) to +0x6a511d, where the step's common end
//! starts. G5 (+0x6a44a4) runs with a contact, G6 (+0x6a4fd9) without; both end in the same few
//! lines (+0x6a4f69). Offsets `t*` are the acs Tyre's.

// CSP's compares: a NaN takes the branch the negated form says
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use super::tyre_slip::SlipIn;

/// G6's zeroed Tyre fields (offset, bytes): the surface pointer +0x410, then +0x314, +0x300, +0x31c,
/// +0x2e8, +0x604 and +0x2f4.
pub const CLEARED: [(usize, usize); 7] = [(0x410, 8), (0x314, 4), (0x300, 8), (0x31c, 8), (0x2e8, 8), (0x604, 8), (0x2f4, 8)];

/// G6 (+0x6a4fd9 to +0x6a5051): no contact. [`CLEARED`] goes to zero and +0x8cae80
/// (`tyre_slip::slip_vel`) runs with no slip: xmm2 = xmm3 = 0 and the norm's exponent 2 (its answer
/// pair at rbp+0x18 is not read again). The rest of `s` is the object's, as for any call.
pub fn no_contact(s: SlipIn) -> SlipIn {
    SlipIn { a3: 0.0, speed: 0.0, exponent: 2.0, ..s }
}

/// The shared end (+0x6a4f69 to +0x6a511d): unless t+0x654 is set, wheels 0 to 3 put the contact
/// point t+0x3f4 in world space (the car body's slot +0x58) into the car debug data (+0x72d200's
/// thread object) at the offset returned.
pub fn debug_point(t654: i32, wheel: i32) -> Option<usize> {
    (t654 == 0 && (0..4).contains(&wheel)).then(|| 0x2400 + 12 * wheel as usize)
}

use super::tyre_cast::turn;
use super::tyre_proc::{f, mix_begin, mix_new, put, Mix};
use rustyac_math::csp::{acosf, cosf, sinf};

// CSP's vector helpers (+0x2be1b0 dot, +0x2be1e0 length, +0x2be0a0 cross, +0x2be110 normalise), in their order
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[1] * b[1] + a[0] * b[0]) + a[2] * b[2]
}
fn len(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [b[2] * a[1] - a[2] * b[1], a[2] * b[0] - b[2] * a[0], a[0] * b[1] - b[0] * a[1]]
}
fn scale(k: f32, a: [f32; 3]) -> [f32; 3] {
    a.map(|v| k * v)
}
fn unit(a: [f32; 3]) -> [f32; 3] {
    scale(1.0 / len(a), a)
}

/// acos(0.96) and 15°, CSP's constants +0x2389a4c / +0x23899e8
const CONE: f32 = f32::from_bits(0x3e91_4d79);
const FIFTEEN: f32 = f32::from_bits(0x3e86_0a92);

/// +0x6a44ed..+0x6a47a6: `n` turned about `u × n` by acos(u·n) − acos(0.96), through CSP's 3×3
/// matrices (Rodrigues: a·aᵀ + cos·(I − a·aᵀ) + sin·[a]×) and its 4×4 (whose last row adds +0).
fn tilt(n: [f32; 3], u: [f32; 3], d: f32) -> [f32; 3] {
    let angle = if d > -1.0 { acosf(d) } else { 0.0 } - CONE;
    let c = cross(u, n);
    let l = len(c);
    // ucomiss/jne: 0 and NaN both take 1
    let a = scale(1.0 / if l == 0.0 || l.is_nan() { 1.0 } else { l }, c);
    let k = [0.0, -a[2], a[1], a[2], 0.0, -a[0], -a[1], a[0], 0.0];
    let s = sinf(angle);
    let co = cosf(angle);
    let r: [f32; 9] = std::array::from_fn(|i| {
        let o = a[i / 3] * a[i % 3];
        let id = if i % 4 == 0 { 1.0 } else { 0.0 };
        (o + co * (id - o)) + s * k[i]
    });
    std::array::from_fn(|j| ((n[1] * r[3 + j] + n[0] * r[j]) + n[2] * r[6 + j]) + 0.0)
}

/// +0x6a47af..+0x6a49e1: in the hub body's frame (+0x5f4420's body: `to_local` its slot +0x68,
/// `to_world` +0x60), the normal's angle to the hub-to-contact direction about x is kept within 15°.
fn hub_turn(n: [f32; 3], point: [f32; 3], hub: [f32; 3], to_local: &dyn Fn([f32; 3]) -> [f32; 3], to_world: &dyn Fn([f32; 3]) -> [f32; 3]) -> [f32; 3] {
    let d = unit([point[0] - hub[0], point[1] - hub[1], point[2] - hub[2]]);
    let l = to_local(d.map(|v| -v));
    let nl = to_local(n);
    let (a, b) = ([0.0, l[1], l[2]], [0.0, nl[1], nl[2]]);
    let ang = acosf(dot(a, b) / (len(b) * len(a)));
    // +0x319150: 1 when x ≥ 0, else (NaN too) −1
    let sign = if cross(a, b)[0] >= 0.0 { 1.0 } else { -1.0 };
    let x = sign * (FIFTEEN - ang);
    if !(ang > FIFTEEN) {
        return n;
    }
    let (c, s) = (cosf(x), sinf(x));
    to_world([nl[0], c * b[1] - s * b[2], s * b[1] + c * b[2]])
}

/// What G5 has under the tyre at the end: the surface (r14, an acs surface; `None` for null) or
/// the wheel's mix object (the extension's slot +0x338 + 8·wheel).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ground<S> {
    Surface(Option<S>),
    Mix,
}

/// G5's inputs: the step's locals and what it reads of the Tyre and the extension.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ContactIn<S> {
    /// the contact (rbp+0x88), the hub's up axis (rbp+0x318) and position (rbp+0x610)
    pub point: [f32; 3],
    pub up: [f32; 3],
    pub hub: [f32; 3],
    /// the grid has rays (rbp−0x10 or rbp−0x6c above 0) and the extension's +0xb0 is 0: the hub
    /// frame's limit instead of the tilt
    pub grid: bool,
    pub ext_b0: bool,
    /// rbp+0x98: the vector +0x69ef00 turns the normal to, when its y is not 1
    pub p: [f32; 3],
    /// t+0x5a2 (Post RC's height byte), the record's +0x2260 + 4·wheel, t+0x400 before
    pub height: u8,
    pub smooth: f32,
    pub t400: [f32; 3],
    /// the extension's +0x268 is set (Surfaces FX, made by +0x43add0 when surfaces_fx.ini [BASIC] ENABLED and
    /// tyres.ini VERSION ≥ 10): +0x43acd0 runs
    pub map: bool,
    /// r13: the mix slot is in use (G1's rbp+0xb8)
    pub mixing: bool,
    /// r14
    pub surface: Option<S>,
    /// rbp−0x6e: the cast's noise is in (no noise added here)
    pub noise_done: bool,
    /// the record's +0x460 + 4·wheel, the step's dt (rsp+0x60)
    pub last338: f32,
    pub dt: f32,
    /// t+0x58 ≥ 10 (VERSION): +0x6a8410 (addTyreForcesV10's hook), else acs's own (import +0x27f9790)
    pub v10: bool,
    /// rbp+0x258 (Tyre+0x3a0 when the step's flag bit 2 was set): no surface damping force
    pub hub_set: bool,
}

/// `i` (the step's locals) with what G5 reads of the Tyre `tyre`, the record `e` and its extension
/// object (e+0x210), wheel `w`: ext_b0, height, smooth, t400, map, last338, v10.
pub fn with_mem<S>(m: &impl super::heap::Mem, tyre: usize, e: usize, w: usize, i: ContactIn<S>) -> ContactIn<S> {
    let o = m.ptr(e + 0x210);
    ContactIn {
        ext_b0: m.i32(e + 0xb0) != 0,
        height: m.u8(tyre + 0x5a2),
        smooth: m.f32(o + 0x2260 + 4 * w),
        t400: [0, 4, 8].map(|k| m.f32(tyre + 0x400 + k)),
        map: m.ptr(e + 0x268) != 0,
        last338: m.f32(o + 0x460 + 4 * w),
        v10: m.i32(tyre + 0x58) >= 10,
        ..i
    }
}

/// What G5 writes besides the closures' work.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactOut<S> {
    /// the step's normal (rbp−8) after the tilt or the hub frame's limit and +0x69ef00
    pub normal: [f32; 3],
    /// t+0x410: the surface or the mix
    pub t410: Ground<S>,
    /// t+0x3f4 (the contact, its y raised by the noise) and t+0x400 (the smoothed normal)
    pub t3f4: [f32; 3],
    pub t400: [f32; 3],
    /// added to the record's +0x2240 + 4·wheel
    pub noise: Option<f32>,
    /// the record's +0x480, +0x470, +0x460 (+ 4·wheel)
    pub rate: [f32; 3],
    /// the car body's slot +0xf8 (a force at its origin): the surface's damping (+0xb4) on its velocity
    pub damping: Option<[f32; 3]>,
}

/// G5's addTyreForces call (+0x6a4d88) and what the step holds then.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForceCall<S> {
    pub v10: bool,
    /// t+0x3f4, t+0x400
    pub point: [f32; 3],
    pub normal: [f32; 3],
    /// the ground handed on (r14 or the mix) and t+0x410's, which the wet mix takes only from a grip of 0.3
    pub ground: Ground<S>,
    pub t410: Ground<S>,
    /// the wheel's mix object as it is then
    pub mix: Option<Mix>,
    pub dt: f32,
    /// xmm11: the tilted normal's x after [`tilt`], else CSP's abs mask (acs's function leaves a stack word
    /// row 7 saved it in as the solve input's pressure ratio: docs/csp/core.md "C5l Resume 40")
    pub tilted: Option<f32>,
}

/// A hub body frame change (`to_local` or `to_world`).
pub type Frame<'a> = &'a dyn Fn([f32; 3]) -> [f32; 3];

/// The closures G5 calls, in its order.
pub struct ContactCalls<'a, S> {
    /// +0x5f4420's body, `to_local` / `to_world`
    pub hub_body: Option<(Frame<'a>, Frame<'a>)>,
    /// a surface's 200 bytes
    pub bytes: &'a dyn Fn(S) -> Mix,
    /// +0x43acd0 (the extension's +0x268 Surfaces FX object, not ported) on the ground when `map`; either
    /// way the record's byte +0x2280 + wheel after it
    pub map: &'a mut dyn FnMut(Option<Ground<S>>) -> bool,
    /// a surface table entry (+0x28173a0 + 48·index, or the default +0x2746210)
    pub entry: &'a dyn Fn(u32) -> [u8; 48],
    /// +0x69f060 on the ground's bytes at the point (`tyre_cast::sine_noise`'s height)
    pub noise: &'a dyn Fn(&Mix, [f32; 3]) -> f32,
    /// row 7 (+0x6a70c0, `tyre_contact`) on t+0x3f4 and t+0x400; t+0x338 after it
    pub contact: &'a mut dyn FnMut([f32; 3], [f32; 3]) -> f32,
    /// addTyreForces
    pub forces: &'a mut dyn FnMut(&ForceCall<S>),
    /// the car body's velocity (slot +0x78) and mass (slot +0x28)
    pub body: (&'a dyn Fn() -> [f32; 3], &'a dyn Fn() -> f32),
}

/// G5 (+0x6a44a4 to +0x6a4f66): a contact. `n` is the step's normal; `slot` the wheel's mix object.
pub fn contact<S: Copy>(i: &ContactIn<S>, n: [f32; 3], slot: &mut Option<Mix>, c: ContactCalls<S>) -> ContactOut<S> {
    let mut t410 = Ground::Surface(i.surface);
    let d = dot(n, i.up);
    let tilts = !(d > f32::from_bits(0x3f75_c28f)) && !(i.grid && !i.ext_b0);
    let mut n = if tilts {
        tilt(n, i.up, d)
    } else if let Some((to_local, to_world)) = c.hub_body {
        hub_turn(n, i.point, i.hub, to_local, to_world)
    } else {
        n
    };
    let tilted = tilts.then_some(n[0]);
    let mut t3f4 = i.point;
    // ucomiss/je: 1 and NaN keep it
    if !(i.p[1] == 1.0 || i.p[1].is_nan()) {
        n = turn(n, i.p);
    }
    let t400 = if i.height == 0 && !(i.smooth == 0.0 || i.smooth.is_nan()) {
        // +0x4a1d70(new, old, k): new + (old − new)·k
        unit(std::array::from_fn(|k| (i.t400[k] - n[k]) * i.smooth + n[k]))
    } else {
        n
    };
    let mut mixing = i.mixing;
    let ground = |mixing: bool| if mixing { Ground::Mix } else { Ground::Surface(i.surface) };
    if i.map {
        // unproven: +0x43acd0 → +0x439130 (Surfaces FX, ~12 KB with its loader and gravel/ice paths) is not ported
        static LOGGED: std::sync::Once = std::sync::Once::new();
        LOGGED.call_once(|| eprintln!("CSP tyres: Surfaces FX is on (surfaces_fx.ini [BASIC] ENABLED); +0x43acd0 is not ported (unproven: wet/mix result taken as given)"));
    }
    let wet = (c.map)(i.map.then_some(ground(mixing)));
    if wet {
        let bytes = || (c.bytes)(i.surface.expect("CSP reads the surface here"));
        if !mixing {
            match slot {
                None => *slot = Some(mix_new(&bytes())),
                Some(m) => mix_begin(m, &bytes(), 1.0),
            }
            mixing = true;
        }
        let m = slot.as_mut().expect("the slot is set");
        if f(m, 0x98) >= 0.3 {
            let g = f(m, 0x98);
            // maxss
            put(m, 0x98, if g > 0.7 { g } else { 0.7 });
            let e = (c.entry)(u32::from_le_bytes(m[0x7c..0x80].try_into().unwrap()));
            if e[14] as i8 == -1 && e[16].wrapping_sub(3) & 0xfa == 0 && e[16] != 4 {
                put(m, 0xa8, 0.0);
            }
            m[0xb4..0xc0].fill(0);
            put(m, 0x90, 1.0);
            t410 = Ground::Mix;
        }
    }
    let g = ground(mixing);
    let bytes = match g {
        Ground::Mix => slot.as_ref().copied(),
        Ground::Surface(s) => s.map(c.bytes),
    };
    let mut noise = None;
    if !i.noise_done {
        // +0x69f060 answers 0 for a null surface
        let h = bytes.as_ref().map_or(0.0, |b| (c.noise)(b, t3f4));
        t3f4[1] += h;
        noise = Some(h);
    }
    let t338 = (c.contact)(t3f4, t400);
    let rate = [((t338 - i.last338) / i.dt).abs(), i.last338, t338];
    (c.forces)(&ForceCall { v10: i.v10, point: t3f4, normal: t400, ground: g, t410, mix: *slot, dt: i.dt, tilted });
    let damp = f(&bytes.expect("CSP reads the surface's damping"), 0xb4);
    let damping = (!(0.0 >= damp) && !i.hub_set).then(|| {
        let k = -((c.body.1)() * damp);
        scale(k, (c.body.0)())
    });
    ContactOut { normal: n, t410, t3f4, t400, noise, rate, damping }
}
