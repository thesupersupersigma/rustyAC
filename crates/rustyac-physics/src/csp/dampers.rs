// SPDX-License-Identifier: GPL-3.0-or-later

//! Task Q3 (C4b-2, `dampers.ini`): CSP's damper force (dwrite.dll 4305 +0x8291b0) and its hysteresis
//! (+0x8290c0), written on CSP's own object by address (csp::ram) and proven by csp_oracle's checker.

use super::lut::{bounds, lut_value, maxss, minss};
use super::ram::{pairs, unproven, Port, Ram, Regs, Ret, Unported};
use super::tyre_contact::rk4;

pub const PORTS: &[Port] = &[Port { rva: 0x82_90c0, name: "damper hysteresis", ends: &[], run: |m, g| {
    let d = g.arg(m, 0);
    hysteresis(m, d, g.f(1), g.f(2), g.f(3));
    Ok(Ret::default())
} }, Port { rva: 0x82_91b0, name: "damper force", ends: &[], run: force }];

/// +0x8290c0: the damper's speed (+0x134) after the hysteresis (+0x138, +0x13c, +0x140 the RK4's b, c and
/// exponent, +0x144 the lag); +0x12c and +0x130 hold the last two speeds.
fn hysteresis(m: &mut dyn Ram, d: usize, speed: f32, ratio: f32, dt: f32) {
    let v = speed * ratio;
    let last = m.f32(d + 0x12c);
    let accel = ((v - m.f32(d + 0x130)) * 0.25 + (v - last) * 0.5) / dt;
    let r = rk4(m.f32(d + 0x134), accel, dt, 1.0, m.f32(d + 0x138), m.f32(d + 0x13c), m.f32(d + 0x140));
    m.put_f32(d + 0x130, last);
    m.put_f32(d + 0x12c, v);
    let blend = dt / (dt + m.f32(d + 0x144));
    m.put_f32(d + 0x134, blend * (v - r) + r);
}

/// Where a side's values are: its kind, curve, kind past the curve, curve past it, fast slope, knee, slow slope.
type Side = [usize; 7];
const BUMP: Side = [0xf4, 0x18, 0xfc, 0x48, 0x10c, 0x118, 0x108];
const REBOUND: Side = [0xf8, 0x30, 0x100, 0x60, 0x114, 0x11c, 0x110];

/// The side's force at the speed `v` (not negative): a curve and what follows its last point, or two slopes.
fn side(m: &dyn Ram, d: usize, v: f32, [kind, curve, past_kind, past, fast, knee, slow]: Side) -> f32 {
    match m.u32(d + kind) {
        1 => {
            let points = pairs(m, d + curve);
            let f = lut_value(&points, v, false, false).abs();
            let over = v - bounds(&points).1[0];
            if over > 0.0 {
                if m.u32(d + past_kind) != 1 {
                    return f + over * m.f32(d + fast);
                }
                let points = pairs(m, d + past);
                let min = bounds(&points).0;
                return f + (lut_value(&points, over + min[0], false, true) - min[1]).abs();
            }
            f
        }
        0 => {
            let knee = m.f32(d + knee);
            maxss(v - knee, 0.0) * m.f32(d + fast) + minss(knee, v) * m.f32(d + slow)
        }
        _ => 0.0,
    }
}

/// +0x8291b0 (damper, speed, motion ratio, dt, hysteresis on).
fn force(m: &mut dyn Ram, g: &Regs) -> Result<Ret, Unported> {
    let (d, ratio) = (g.arg(m, 0), g.f(2));
    if m.u8(g.stack(4)) != 0 {
        hysteresis(m, d, g.f(1), ratio, g.f(3));
    } else {
        m.put_f32(d + 0x134, g.f(1) * ratio);
    }
    let speed = m.f32(d + 0x134);
    // CSP's ucomiss takes NaN as equal to 0
    let none = |x: f32| x == 0.0 || x.is_nan();
    if none(speed) || none(ratio) {
        return Ok(Ret::f32(0.0));
    }
    let v = speed.abs();
    let mut f = if speed > 0.0 { side(m, d, v, BUMP) } else { side(m, d, v, REBOUND) };
    if speed > 0.0 && m.u32(d + 0xf4) == 1 && m.u32(d + 0x104) == 1 {
        // the blow-off: a line by the setting (+0xcc) caps the bump side's curve
        let at = m.f32(d + 0xcc);
        let lines = [0x90, 0x78].map(|o| pairs(m, d + o));
        if !lines[0].is_empty() {
            static ONCE: std::sync::Once = std::sync::Once::new();
            unproven(&ONCE, "a damper's blow-off curve");
        }
        let [k, c] = lines.map(|l| lut_value(&l, at, false, false));
        f = minss(k * v + c, f);
    }
    // no kind: CSP's plain 0, not -0
    if speed < 0.0 && m.u32(d + 0xf8) <= 1 {
        f = -f;
    }
    Ok(Ret::f32(f * ratio))
}
