// SPDX-License-Identifier: GPL-3.0-or-later

//! Task Q3 (C4b-3, `brakes.ini`): the cooling of CSP's brake discs, surface and core (dwrite.dll 4305
//! +0x811200, called by its BrakeSystem step), written by address (csp::ram).

use super::air::{air_density, plane_height};
use super::ram::{unproven, virtual_call, Port, Ram, Regs, Ret, Unported};
use crate::vecmath::Vec3f;
use rustyac_math::csp::{expf, powf};
use std::sync::Once;

pub const PORTS: &[Port] = &[
    Port { rva: 0x81_1200, name: "brake cooling", ends: &[], run: cool },
    // CSP's body (slot +0x78): the ODE body's velocity (+0x48, its +0x1d8) as floats
    Port { rva: 0x93_4e80, name: "body velocity", ends: &[], run: |m, g| {
        let (body, out) = (m.ptr(g.arg(m, 0) + 0x48), g.arg(m, 1));
        (0..3).for_each(|k| m.put_f32(out + 4 * k, m.f64(body + 0x1d8 + 8 * k) as f32));
        Ok(Ret::ptr(out))
    } },
    // the COSMIC hub's (vtables +0x22d4370, +0x22d4450): its upright's (+0x40) own
    Port { rva: 0x88_b710, name: "COSMIC hub velocity", ends: &[], run: |m, g| {
        let (upright, out) = (m.ptr(g.arg(m, 0) + 0x40), g.arg(m, 1));
        virtual_call(m, g, upright, 0x78, &[out])
    } },
];

/// The size of acs's Tyre, four of them in the Car from +0x5b0.
const TYRE: usize = 0x858;
const K: f32 = f32::from_bits(0x4388_9333); // 273.15
const PERCENT: f32 = f32::from_bits(0x3c23_d70a); // 0.01
const KMH: f32 = f32::from_bits(0x4066_6666); // 3.6
const POWER: f32 = f32::from_bits(0x3f45_1eb8); // 0.77

/// +0x11514f0: CSP's record of a car, by its index; 0 when it has none.
fn record_of(m: &dyn Ram, dll: usize, car: usize) -> usize {
    let index = if car == 0 { u32::MAX } else { m.u32(car + 0x3e9c) } as usize;
    let app = m.ptr(dll + 0x281_7d90);
    if app != 0 && m.u8(dll + 0x26b_ad10) != 0 {
        return m.ptr(app + 0xe0);
    }
    let cars = m.ptr(dll + 0x282_13f0);
    if index < (m.ptr(dll + 0x282_13f8) - cars) / 8 { m.ptr(cars + 8 * index) } else { 0 }
}

/// +0xb10410 with the physics' flag: the air density at a car record's position (+0x418).
fn density(m: &dyn Ram, dll: usize, e: usize) -> Result<f32, Unported> {
    let at = [0, 4, 8].map(|k| m.f32(e + 0x418 + k));
    let engine = m.ptr(dll + 0x281_4e40);
    let [ambient, road, wind] = if engine == 0 { [20.0, 20.0, 0.0] } else { [0x100, 0x104, 0x164].map(|o| m.f32(engine + o)) };
    // +0x1150ae0: the height above the plane through the tyres' contacts, in the car's record
    let car = m.ptr(m.ptr(m.ptr(e + 0x320) + 0xf80) + 8);
    let record = record_of(m, dll, car);
    if record == 0 {
        // a callback of acs's
        return Err(Unported(m.ptr(dll + 0x27f_a178).wrapping_sub(dll)));
    }
    let plane = [0x424, 0x428, 0x42c, 0x430].map(|k| m.f32(record + k));
    Ok(air_density(m.f32(dll + 0x27f_a4e0), at[1], ambient, road, wind, plane_height(&plane, &Vec3f::new(at[0], at[1], at[2]))))
}

/// +0x811200 (CSP's brakes, acs's BrakeSystem, dt).
fn cool(m: &mut dyn Ram, g: &Regs) -> Result<Ret, Unported> {
    let (b, discs, dt) = (g.arg(m, 0), g.arg(m, 1), g.f(2));
    let car = m.ptr(discs + 0x268);
    let engine = m.ptr(car + 0x138);
    let air = (m.f32(engine + 0x104) + m.f32(engine + 0x100)) * 0.5;
    let c = m.ptr(b + 0x10);
    if m.u8(c + 0xc8) != 0 {
        (0..4).for_each(|w| m.put_f32(b + 0x18 + 4 * w, air));
        m.put_u8(c + 0xc8, 0);
    }
    // CSP also asks the body for its speed here (+0x933eb0, +0x936db0) and turns it, the wind added, to the body's
    // axes (+0x934ec0); both only read, and nothing uses the answer: only another kind of body matters
    let methods = m.ptr(m.ptr(car + 0x118));
    for (slot, known) in [(0x100, [0x93_3eb0, 0x93_6db0]), (0x68, [0x93_4ec0; 2])] {
        let rva = g.rva(m.ptr(methods + slot));
        if !known.contains(&rva) {
            return Err(Unported(rva));
        }
    }
    let e = m.ptr(b);
    let cars = m.ptr(e + 0x318);
    let mut speed = [0f32; 4];
    for (w, speed) in speed.iter_mut().enumerate() {
        // the hub's velocity
        let hub = m.ptr(cars + TYRE * w + 0xec8);
        let out = m.new_block(12);
        virtual_call(m, g, hub, 0xa0, &[out])?;
        let mut v: [f32; 3] = std::array::from_fn(|k| m.f32(out + 4 * k) + m.f32(e + 0x434 + 4 * k));
        m.delete_block(out, 12);
        let duct = m.ptr(e + 0x308);
        if w == 0 && duct != 0 && m.u8(duct + 8) != 0 && m.u8(duct + 0x399) != 0 {
            let (s, t) = (m.f32(duct + 0x35c), m.f32(duct + 0x358));
            (0..3).for_each(|k| v[k] += m.f32(cars + 0x10b0 + 4 * k) * s - t * m.f32(cars + 0x10bc + 4 * k));
        }
        *speed = ((v[1] * v[1] + v[0] * v[0]) + v[2] * v[2]).sqrt();
    }
    let index = m.u32(car + 0x3e9c) as usize;
    // what the car ahead leaves of the air, by car
    let share = if index < 0x100 {
        m.f32(g.dll + 0x26b_9f90 + 4 * index)
    } else {
        static ONCE: Once = Once::new();
        unproven(&ONCE, "brake cooling of car 256 on");
        1.0
    };
    let record = m.ptr(e + 0x228);
    let density = if record != 0 {
        density(m, g.dll, m.ptr(record))?
    } else {
        let engine = m.ptr(g.dll + 0x281_4e40);
        let t = if engine != 0 { m.f32(engine + 0x100) } else { 20.0 };
        f32::from_bits(0x3fa5_66cf) - t * f32::from_bits(0x3b86_594b)
    };
    let flow = (share * density) * f32::from_bits(0x3f55_5555);
    let weather = m.ptr(g.dll + 0x282_1100);
    // +0x1334a30: the rain
    let wet = if weather == 0 { 1.0 } else { m.f32(m.ptr(weather + 0x138) + 0x30).sqrt() * f32::from_bits(0x3f33_3333) + 1.0 };
    for (w, &speed) in speed.iter().enumerate() {
        let (p, rear, axle) = (discs + 0x24 + 0x90 * w, w >= 2, 4 * (w / 2));
        let c = m.ptr(b + 0x10);
        let f = |o: usize| m.f32(c + o);
        // the disc, its core, and the pad's grip share at each
        let (disc, core) = (m.f32(p - 0xc), m.f32(b + 0x18 + 4 * w));
        let k = f(0x124 + axle) * f32::from_bits(0xb68a_ea54);
        let fade = expf((disc * disc) * k);
        let soak = expf((core * core) * k) * f32::from_bits(0x3f70_a3d7) + f32::from_bits(0x3d75_c28f);
        let simple = m.u32(c + 0xcc) == 1;
        let (to_air, to_disc) = (core - air, core - disc);
        // the duct's opening (p), closed by the tape (+0x280 / +0x284, percent), over a base (+0x10c / +0x110)
        let open = |tape: usize| (1.0 - f(tape) * PERCENT) * m.f32(p);
        let [air_k, disc_k, back_k] = if rear { [0x148, 0x140, 0x144] } else { [0x13c, 0x134, 0x138] }.map(f);
        let (lost, back) = if simple {
            let duct = if rear { open(0x284) + f(0x110) } else { open(0x280) + f(0x10c) };
            (((((duct * speed) * KMH + 1.0) * (to_air * air_k)) + to_disc * disc_k) * dt, (to_disc * back_k) * dt)
        } else {
            // the rear too takes the front's base (+0x10c) here
            let duct = open(if rear { 0x284 } else { 0x280 }) + f(0x10c);
            let lost = ((powf(speed, POWER) * duct + 1.0) * (to_air * air_k) + to_disc * disc_k) * dt * (soak * flow);
            (lost, (dt * soak) * (to_disc * back_k))
        };
        let duct = if rear { open(0x284) + f(0x110) } else { open(0x280) + f(0x10c) };
        let cooling = m.f32(p - 8);
        let cooled = if simple {
            ((duct * (speed * KMH) + 1.0) * cooling) * ((air - disc) * dt) + disc
        } else {
            let fourth = |t: f32| (t * t) * (t * t);
            let radiated = ((fourth(disc + K) - fourth(air + K)) * f(0x11c + axle)) * (dt * f32::from_bits(0x3373_899c));
            ((((duct * powf(speed, POWER) + cooling) * (air - disc)) * dt * wet) * flow + disc) - radiated
        };
        // the heat of this step's braking: the wheel's speed and brake torque
        let t = car + TYRE * w;
        let work = (m.f32(t + 0xe24).abs() * m.f32(t + 0xb28)) * (m.f32(t + 0xf44) * m.f32(p - 4));
        let heat = ((work * fade) * f32::from_bits(0x3b4b_4aec) + work * f32::from_bits(0x394f_9e38)) * dt;
        m.put_f32(b + 0x18 + 4 * w, core - lost);
        m.put_f32(p - 0xc, back + (heat + cooled));
    }
    Ok(Ret::default())
}
