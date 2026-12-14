// SPDX-License-Identifier: GPL-3.0-or-later

//! Task Q3 (C4b-2, suspensions.ini `[ARB] EXTEND`): the stiffness of CSP's anti-roll bars, front and rear
//! (dwrite.dll 4305 +0x8473b0), written by address (csp::ram).

use super::lut::lut_value;
use super::lut2d::{build2d, get2d};
use super::ram::{pairs, unproven, virtual_call, Port, Ram, Regs, Ret, Unported, ACS};

pub const PORTS: &[Port] = &[
    Port { rva: 0x84_73b0, name: "anti-roll bars", ends: &[], run: bars },
    // acs's Suspension, a COSMIC hub
    Port { rva: ACS | 0x2c_1bf0, name: "suspension status", ends: &[], run: |m, g| Ok(Ret::ptr(g.arg(m, 0) + 0x1c0)) },
    Port { rva: 0x88_8d30, name: "COSMIC hub status", ends: &[], run: |m, g| Ok(Ret::ptr(g.arg(m, 0) + 0x50)) },
];

/// +0x14a6100 and its holder: a 2D table's value at `key`, the holder's constant without a table.
fn map(m: &dyn Ram, holder: usize, key: [f32; 2]) -> f32 {
    let table = m.ptr(holder);
    if table == 0 {
        return m.f32(holder + 8);
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    unproven(&ONCE, "an anti-roll bar's stiffness from a 2D table");
    let values = m.ptr(table + 0x38);
    let values: Vec<f32> = (values..m.ptr(table + 0x40)).step_by(4).map(|p| m.f32(p)).collect();
    get2d(&build2d(&pairs(m, table + 0x20), &values), [0x50, 0x54].map(|o| m.f32(table + o)), key)
}

/// An axle's motion ratio from its wheels' travels, and the mean of the ratio curve at both.
fn ratio(curve: &[[f32; 2]], a: f32, b: f32) -> (f32, f32) {
    const THIRD: f32 = f32::from_bits(0x3eaa_aaab);
    const TWO_THIRDS: f32 = f32::from_bits(0x3f2a_aaab);
    let at = |x: f32| lut_value(curve, x, false, true);
    let moved = |x: f32| (((at(0.0) + at(x * THIRD)) + (at(x * TWO_THIRDS) + at(x))) * 0.25) * x;
    let apart = (a - b).abs();
    let r = if apart > 0.0 { (moved(a) - moved(b)).abs() / apart } else { 1.0 };
    (r, (at(a) + at(b)) * 0.5)
}

/// +0x8473b0 (CSP's bars, acs's Car): each bar in series with its mounts, into the Car's two
/// AntirollBars (+0x34a0, +0x34e8). The four numbers it gives CSP's car debug app (+0x72d200) are left out.
fn bars(m: &mut dyn Ram, g: &Regs) -> Result<Ret, Unported> {
    let (o, car) = (g.arg(m, 0), g.arg(m, 1));
    let mut k = [0f32; 2];
    if m.u8(o + 0xf0) == 0 {
        let wheels = m.ptr(car + 0x2c88);
        let mut travel = [0f32; 4];
        for (w, travel) in travel.iter_mut().enumerate() {
            // unproven: CSP throws with fewer than four suspensions
            let wheel = m.ptr(wheels + 8 * w);
            let status = virtual_call(m, g, wheel, 0x48, &[])?.rax.0;
            *travel = m.f32(status as usize);
        }
        let f = |at: usize| m.f32(o + at);
        let half = if m.u8(o + 8) != 0 { 0.5 } else { 1.0 };
        // the mounts' side: the front axle's, for both bars
        let side = 4 * (travel[0] > travel[1]) as usize;
        for (a, k) in k.iter_mut().enumerate() {
            let (r, mean) = ratio(&pairs(m, o + 0x20 + 0x18 * a), travel[2 * a], travel[2 * a + 1]);
            let line = |at: usize, x: f32| lut_value(&pairs(m, o + at + 0x30 * a), x, false, false);
            let (size, length, blade) = (f(0x50 + 4 * a), f(0x58 + 8 * a), f(0x5c + 8 * a));
            let holder = m.ptr(o + 0x10 + 8 * a);
            let bar = if holder != 0 {
                ((r * line(0xa8, blade)) * map(m, holder, [size, length])) * mean
            } else {
                ((r * r) * size) * (line(0x90, length) * line(0xa8, blade))
            };
            let mount = f(0x68 + 4 * a);
            let (add, fixed) = (f(0x80 + 4 * a), f(0x88 + 4 * a));
            // CSP's ucomiss takes NaN as equal to 0
            let none = |x: f32| x == 0.0 || x.is_nan();
            *k = if none(bar) || none(mount) {
                fixed + add
            } else {
                let mount = (mount * f(0x70 + 8 * a + side)) * (r * r);
                (half / (1.0 / mount + 1.0 / bar) + add) + fixed
            };
        }
    }
    m.put_f32(car + 0x34a0, k[0]);
    m.put_f32(car + 0x34e8, k[1]);
    Ok(Ret::default())
}
