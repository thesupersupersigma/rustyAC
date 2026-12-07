// SPDX-License-Identifier: BSD-3-Clause

//! Contact joints from one pair's contacts, as Custom Shaders Patch 0.3.2 (build 4305) makes them
//! (+0x92c9f0) for a car's box against the track's trimesh: fixed surface parameters (a box without
//! user data, as a car's collider, gets its own and keeps only contacts near the body's up axis),
//! CSP's softer erp/cfm for deep contacts; two cars' meshes get the default surface and a joint
//! between both bodies. A car's mesh collider against the track (two trimeshes, one with a body)
//! takes CSP's own path first: a tagged track surface (+0x92ce37), the normal smoothing
//! (`SMOOTH_COLLISIONS`, +0x92d01e) and the soft contacts of a mesh collider whose d is below 1
//! (+0x92d376, scaled by d², C5l Resume 17). The other paths (a disabled body, surface mixing,
//! depth from contact speed, moving bodies, the deferred batches, batched car-car joints) give
//! [`Unhandled`].

use crate::csp_btl::ContactGeom;
use crate::csp_contact::Contact;
use crate::world::{Body, BODY_DISABLED};

/// One geom of the pair as the joint maker sees it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Side {
    /// `dGeomGetClass` (1 box, 8 trimesh; CSP's 10 counts as a box)
    pub class: i32,
    /// `geom->data` is null (a tagged pointer, low bit set, counts as null)
    pub no_data: bool,
    pub body: Option<usize>,
    /// the body's user data byte +159, bit 0: friction 0.4 instead of 0.1 for a car's collider
    pub grip: bool,
    /// user data bytes +152 set and +153 clear: CSP's moving-surface joint (not ported)
    pub special: bool,
    /// the reduction weight of +0x92b9d0: user data byte +159 bit 1 gives 1.0, else bit 2 0.3
    pub weight: f32,
    /// a car mesh collider's d (its object's +40: 1.0 as +0x926430 makes it, set by slot +296
    /// +0x933730); CSP's soft track contacts while below 1
    pub d: f32,
    /// a tagged data pointer's object, its floats +48..+56: the surface's motion (CSP's 28902 path)
    pub tag: Option<[f32; 3]>,
    /// the geom's `category_bits` (+0x90); every track geom has 1
    pub category: u32,
}

/// CSP's normal smoothing state, per world (+12880..+12920): the last contact's point and normal,
/// the smoothed normal, the pair (CSP keeps a hash of both geom pointers; only its equality
/// matters) and whether the smoothed normal is in use.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Smooth {
    pub pos: [f32; 3],
    pub last: [f32; 3],
    pub stored: [f32; 3],
    pub pair: Option<(usize, usize)>,
    pub on: bool,
}

/// CSP switches the joint maker reads; the port handles them all off.
#[derive(Clone, Copy, Debug, Default)]
pub struct Switches {
    /// `byte 0x27f9197`: depth from the contact speed
    pub depth_from_speed: bool,
    /// dword `0x26b9e88`: surface mixing from both geoms' materials
    pub surface_mix: bool,
    /// `qword 0x2803208` byte 6: softer erp/cfm for deep contacts
    pub soft_deep: bool,
    /// `qword 0x2803220` byte 1: car-against-car joints
    pub car_pairs: bool,
    /// `ENABLE_MESH_COLLIDER_SOONER` (`qword 0x2803208` byte 2): soft contacts for a mesh collider's d
    pub sooner: bool,
    /// `SMOOTH_COLLISIONS` (`qword 0x2803200` byte 7) set now and clear when the core was made (its
    /// copy `byte 0x27f91a5`, +0x6149d1; with it set ODE's trimesh collider smooths instead)
    pub smooth: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Unhandled(pub &'static str);

/// A contact joint as CSP adds it: surface, the contact as given, bodies (`b1` none when one
/// side has no body; `reverse` when only the second geom has one).
#[derive(Clone, Copy, Debug)]
pub struct NewJoint {
    pub contact: Contact,
    pub geom: ContactGeom,
    pub b0: usize,
    pub b1: Option<usize>,
    pub reverse: bool,
    /// what CSP multiplies the car callback's mass scale by (+0x92e18e): d² on a soft contact, else 1
    pub scale: f32,
}

fn is_box(class: i32) -> bool {
    class == 1 || class == 10
}

/// CSP's softer erp/cfm for a contact deeper than `limit` (+0x91c520): the spring and damper
/// behind erp/cfm (per unit step) scaled by stiffness factors that grow with depth past `limit`
/// and twice `limit`, all f32 but the last part.
pub fn soften(erp: f64, cfm: f64, depth: f32, limit: f32) -> (f64, f64) {
    if !(depth > limit) {
        return (erp, cfm);
    }
    let over = depth - (limit + limit);
    let over = if over > 0.0 { over } else { 0.0 }; // maxss
    let past = depth - limit;
    let past = if past < limit { past } else { limit }; // minss
    let k = over * 400.0 + past * 20.0 + limit;
    let d = (over * 20.0 + past) * 20.0 + limit;
    let inv_cfm = 1.0 / cfm;
    let inv_depth = 1.0 / depth as f64;
    let kp = k as f64 * (inv_cfm * erp) * inv_depth;
    let kd = d as f64 * ((1.0 - erp) * inv_cfm) * inv_depth;
    let cfm = 1.0 / (kd + kp);
    (cfm * kp, cfm)
}

/// A car's mesh collider against the track: two trimeshes, exactly one with a body (+0x92ce22).
fn mesh_pair(s1: &Side, s2: &Side) -> bool {
    s1.class == 8 && s2.class == 8 && s1.body.is_some() != s2.body.is_some()
}

/// The soft branch's d² (+0x92d376): a mesh pair whose track side is untagged, with the switch on,
/// the track geom's category 1 and the mesh collider's d below 1 (NaN too, `comiss`/`jnb`).
pub fn soft_d2(s1: &Side, s2: &Side, sw: &Switches) -> Option<f32> {
    let (body, track) = if s1.body.is_some() { (s1, s2) } else { (s2, s1) };
    (mesh_pair(s1, s2) && track.tag.is_none() && sw.sooner && track.category == 1 && !(body.d >= 1.0)).then_some(body.d * body.d)
}

/// The tagged surface (+0x92ce3d): CSP's own surface, fdir1 from its plane space (|n.z| over √½
/// spans y and z, with CSP's sqrt where ODE has a·k) and the tag's motion in that frame, signed by
/// which side has the body.
fn tagged(c: &ContactGeom, t: [f32; 3], sign: f64) -> Contact {
    let [nx, ny, nz] = c.normal;
    let (p, q) = if nz.abs() > std::f64::consts::FRAC_1_SQRT_2 {
        let a = (nz * nz + ny * ny).sqrt();
        let k = 1.0 / a;
        let p = [0.0, -(nz * k), ny * k];
        (p, [a, -(nx * p[2]), nx * p[1]])
    } else {
        let a = (nx * nx + ny * ny).sqrt();
        let k = 1.0 / a;
        let p = [-(ny * k), nx * k, 0.0];
        (p, [-(nz * p[1]), nz * p[0], a])
    };
    let [x, y, z] = t.map(|v| v as f64);
    Contact {
        mode: 0x70e6,
        mu: 0.05,
        bounce: 0.1,
        soft_erp: 0.5,
        soft_cfm: f64::from_bits(0x3e7a_d7f2_9abc_af48),
        motion1: (x * p[0] + p[1] * y) + p[2] * z,
        motion2: ((q[1] * y + x * q[0]) + q[2] * z) * sign,
        motion_n: ((ny * y + nx * x) + nz * z) * sign,
        pos: [c.pos[0], c.pos[1], c.pos[2], 0.0],
        normal: [nx, ny, nz, 0.0],
        depth: c.depth,
        fdir1: [p[0], p[1], p[2], 0.0],
        ..Default::default()
    }
}

/// CSP's normal smoothing (+0x92d01e..+0x92d34b) for one contact of `pair` with the body at
/// `body`: the smoothed normal when the state is in use (the contact keeps its own otherwise).
fn smooth_normal(st: &mut Smooth, pair: (usize, usize), c: &ContactGeom, body: [f64; 4]) -> Option<[f32; 3]> {
    let p = c.pos.map(|v| v as f32);
    let mut n = c.normal.map(|v| v as f32);
    let mut smoothed = None;
    let d = [p[0] - st.pos[0], p[1] - st.pos[1], p[2] - st.pos[2]];
    // +0x304e90: within 3 m of the last contact
    if st.pair == Some(pair) && 3.0f32 * 3.0 > (d[1] * d[1] + d[0] * d[0]) + d[2] * d[2] {
        let l = st.last;
        if !st.on && !((n[1] * l[1] + n[0] * l[0]) + n[2] * l[2] >= 0.1) {
            (st.stored, st.on) = (l, true);
        }
        // the smoothed normal faces away from the body
        let b = [body[0] as f32, body[1] as f32, body[2] as f32];
        let s = st.stored;
        if ((p[0] - b[0]) * s[0] + s[1] * (p[1] - b[1])) + s[2] * (p[2] - b[2]) > 0.0 {
            st.stored = s.map(|v| -v);
        }
        if st.on {
            let s = st.stored;
            if !((s[1] * n[1] + s[0] * n[0]) + s[2] * n[2] >= 0.0) {
                n = n.map(|v| -v);
            }
            let s = [n[0] * 0.95 + s[0], n[1] * 0.95 + s[1], n[2] * 0.95 + s[2]];
            st.stored = s;
            // +0x2be110
            let inv = 1.0 / ((s[1] * s[1] + s[0] * s[0]) + s[2] * s[2]).sqrt();
            n = s.map(|v| v * inv);
            smoothed = Some(n);
        }
    } else {
        st.on = false;
    }
    (st.pos, st.last, st.pair) = (p, n, Some(pair));
    smoothed
}

/// The joints for `contacts` of the pair (`s1`, `s2`), in the order CSP adds them; `smooth` is the
/// world's smoothing state.
pub fn contact_joints(contacts: &[ContactGeom], s1: &Side, s2: &Side, bodies: &[Body<f64>], sw: &Switches, smooth: &mut Smooth) -> Result<Vec<NewJoint>, Unhandled> {
    let mesh = mesh_pair(s1, s2);
    let two = s1.body.is_some() && s2.body.is_some();
    if two && sw.car_pairs {
        return Err(Unhandled("batched car-car joints"));
    }
    if s1.special || s2.special {
        return Err(Unhandled("moving surface"));
    }
    if sw.surface_mix || sw.depth_from_speed {
        return Err(Unhandled("switch on"));
    }
    // a box without user data (a car's collider) against a trimesh: CSP's own surface, and only
    // contacts whose normal is within about 25 degrees of the body's up axis
    let up = ((is_box(s1.class) && s1.no_data) || (is_box(s2.class) && s2.no_data)) && (s1.class == 8 || s2.class == 8);
    let side = if s1.body.is_some() { s1 } else { s2 };
    let Some(body) = side.body else { return Err(Unhandled("no body")) };
    // CSP wakes a body (dBodyEnable) for a deep or fast contact; a disabled car body was never
    // seen; a body flagged 0x200 takes the batched path
    for b in [s1.body, s2.body].into_iter().flatten() {
        if bodies[b].flags & BODY_DISABLED != 0 {
            return Err(Unhandled("disabled body"));
        }
        if bodies[b].flags & 0x200 != 0 {
            return Err(Unhandled("a body on the batched path"));
        }
    }
    let b1 = if two { s2.body } else { None };
    let r = &bodies[body].r;
    let reverse = s1.body.is_none();
    let track = if reverse { s1 } else { s2 };
    let mut out = Vec::new();
    for c in contacts {
        let joint = |contact, scale| NewJoint { contact, geom: *c, b0: body, b1, reverse, scale };
        if let (true, Some(t)) = (mesh, track.tag) {
            out.push(joint(tagged(c, t, if reverse { -1.0 } else { 1.0 }), 1.0));
            continue;
        }
        let mut normal = c.normal;
        if mesh && sw.smooth {
            if let Some(n) = smooth_normal(smooth, (c.g1, c.g2), c, bodies[body].pos) {
                normal = n.map(|v| v as f64);
            }
        }
        let mut contact = Contact {
            mode: 0x701c,
            mu: 0.25,
            bounce: 0.01,
            soft_erp: 0.3,
            soft_cfm: 0.0001,
            pos: [c.pos[0], c.pos[1], c.pos[2], 0.0],
            normal: [normal[0], normal[1], normal[2], 0.0],
            depth: c.depth,
            ..Default::default()
        };
        if let Some(d2) = soft_d2(s1, s2, sw) {
            // f32 stiffness and damper, as erp/cfm per unit step; no deep-contact softening
            let (k, dd) = (d2 * 3000.0, d2 * 7000.0);
            let cfm = (1.0 / (dd + k)) as f64;
            (contact.mu, contact.bounce, contact.soft_erp, contact.soft_cfm) = (d2 as f64 * 0.25, d2 as f64 * 0.01, k as f64 * cfm, cfm);
            out.push(joint(contact, d2));
            continue;
        }
        if up {
            let n = c.normal.map(|v| v as f32 as f64);
            if n[1] * r[5] + n[0] * r[1] + n[2] * r[9] < 0.9 {
                continue;
            }
            (contact.mu, contact.bounce, contact.soft_erp, contact.soft_cfm) = (if side.grip { 0.4 } else { 0.1 }, 0.0, 0.7142857142857143, 0.0009523809523809524);
        }
        let limit = if up { 0.07f32 } else { 0.1 };
        if sw.soft_deep && c.depth > limit as f64 {
            (contact.soft_erp, contact.soft_cfm) = soften(contact.soft_erp, contact.soft_cfm, c.depth as f32, limit);
        }
        out.push(joint(contact, 1.0));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_on_track() {
        let mut core = crate::csp_core::Core::new();
        let b = core.create_body(false);
        let bodies = vec![core.body(b).clone()];
        let c = |n: [f64; 3]| ContactGeom { pos: [0.0, -1.0, 0.0], normal: n, depth: 0.01, g1: 1, g2: 2, side1: 0, side2: 0 };
        let car = Side { class: 8, body: Some(0), d: 0.5, ..Default::default() };
        let track = Side { class: 8, category: 1, d: 1.0, ..Default::default() };
        let mut st = Smooth::default();
        // soft: d² = 0.25 on mu, bounce, the f32 spring and damper and the callback
        let sw = Switches { sooner: true, ..Default::default() };
        let j = contact_joints(&[c([0.0, 1.0, 0.0])], &car, &track, &bodies, &sw, &mut st).unwrap()[0];
        let cfm = (1.0f32 / 2500.0) as f64;
        assert_eq!((j.contact.mode, j.contact.mu, j.contact.bounce, j.contact.soft_cfm, j.contact.soft_erp, j.scale), (0x701c, 0.0625, 0.0025, cfm, 750.0 * cfm, 0.25));
        // switch off: the plain surface
        let j = contact_joints(&[c([0.0, 1.0, 0.0])], &car, &track, &bodies, &Switches::default(), &mut st).unwrap()[0];
        assert_eq!((j.contact.mu, j.scale), (0.25, 1.0));
        // a tagged track as the first geom: reversed, CSP's surface, the motion in the plane space
        let tagged = Side { tag: Some([1.0, 0.0, 0.0]), ..track };
        let j = contact_joints(&[c([0.0, 1.0, 0.0])], &tagged, &car, &bodies, &sw, &mut st).unwrap()[0];
        assert!(j.reverse && j.contact.mode == 0x70e6 && j.contact.fdir1[..3] == [-1.0, 0.0, 0.0] && j.contact.motion1 == -1.0);
        // smoothing: a reversed normal near the last contact turns it on, the normal faces the last one
        let sw = Switches { smooth: true, ..Default::default() };
        let mut st = Smooth::default();
        contact_joints(&[c([0.0, 1.0, 0.0])], &car, &track, &bodies, &sw, &mut st).unwrap();
        assert!(!st.on && st.pair == Some((1, 2)));
        let j = contact_joints(&[c([0.0, -1.0, 0.0])], &car, &track, &bodies, &sw, &mut st).unwrap()[0];
        assert!(st.on && st.stored[1] == 1.0f32 * 0.95 + 1.0 && (j.contact.normal[1] - 1.0).abs() < 1e-6 && j.geom.normal == [0.0, -1.0, 0.0]);
    }
}
