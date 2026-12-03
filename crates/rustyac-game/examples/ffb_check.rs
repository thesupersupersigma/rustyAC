// SPDX-License-Identifier: GPL-3.0-or-later

//! Task F1: plays a tape of the game's own wheel force chain (`car_oracle ff-micro`: a drive's
//! `sendFF` calls through `DICarControl`'s constructor, `acquireControls`, `setVibrations` and
//! `sendFF` down to the constant-force effect's `SetParameters`) through the port: `DiCarControl`
//! and DirectInput's magnitude, as `WheelDevice::send_ff` sends them with no cap. Every group's
//! settings and every call's magnitude must be the same; the first group is the drive itself
//! with a wheel as AC's controls window leaves it, and its largest force is printed.
//!
//! `cargo run --release -p rustyac-game --example ffb_check -- <tape> [--fault]`
//! - `--fault`: the old 30 % cap put back, which must be caught

#[cfg(any(windows, all(target_os = "linux", feature = "wgpu")))]
fn main() {
    use rustyac_game::input::dinput::{magnitude, DiState};
    use rustyac_game::input::ini::ControlsIni;
    use rustyac_game::input::wheel::DiCarControl;
    use rustyac_game::input::Extra;
    use rustyac_physics::car::feed::CarControls;
    use rustyac_physics::car::{CarControlsInput, VibrationDef};

    let path = std::env::args().nth(1).expect("usage: ffb_check <tape> [--fault]");
    let cap = if std::env::args().any(|a| a == "--fault") { 0.3 } else { 1.0 };
    let tape = std::fs::read_to_string(&path).expect("the tape");
    let ini = |text: &str| ControlsIni::parse(&text.replace('|', "\r\n"));
    let mut wheel: Option<DiCarControl> = None;
    let (mut groups, mut calls, mut sent, mut soft) = (0, 0, 0, 0);
    // the drive's (first group's) largest magnitude, and how many were past the old 30 % cap
    let (mut largest, mut past_cap) = (0, 0);
    for (n, text) in tape.lines().enumerate() {
        let (given, want) = text.split_once(" -> ").expect("a line of the tape");
        let got = if let Some(rest) = given.strip_prefix("group ") {
            groups += 1;
            let f: Vec<&str> = rest.split(" # ").collect();
            let controls = ini(f[0]);
            let mut w = DiCarControl::from_ini(&controls);
            w.read_system((f[1] != "-").then(|| ini(f[1])).as_ref(), &controls);
            if f[2] != "-" {
                w.check_device(f[2]);
            }
            w.ff_enabled = f[3] == "1";
            soft += w.use_soft_lock as u32;
            let got = format!("{} {}", w.ff_interval, w.use_soft_lock as u8);
            wheel = Some(w);
            got
        } else {
            let w = wheel.as_mut().expect("a group line first");
            let x: Vec<f32> = given["ff ".len()..].split(' ').map(|h| f32::from_bits(u32::from_str_radix(h, 16).expect("hex"))).collect();
            let (ff, _damper, user_gain, lock, speed, steer) = (x[0], x[1], x[2], x[3], x[4], x[5]);
            let state = DiState { axes: [steer, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], ..DiState::default() };
            let mut c = CarControls::default();
            let mut e = Extra::default();
            w.acquire_controls(&|joy| (joy == 0).then_some(state), &mut c, &mut e, 0.003, &CarControlsInput { steer_lock: lock, speed }, true, &|_| false);
            w.set_vibrations(&VibrationDef { curbs: x[6], gforce: x[7], slips: x[8], engine: x[9], abs: x[10] });
            calls += 1;
            // what WheelDevice::send_ff hands DirectInput (the cap only with --ffb-cap), as it reads the axis
            match w.send_ff(ff, state.axes[0], user_gain) {
                None => "-".to_string(),
                Some(out) => {
                    sent += 1;
                    let m = magnitude(if cap < 1.0 { out.clamp(-1.0, 1.0) * cap } else { out });
                    if groups == 1 {
                        largest = largest.max(m.abs());
                        past_cap += (m.abs() > 3000) as u32;
                    }
                    m.to_string()
                }
            }
        };
        // (the magnitudes; the game's flags, DIEP_START | DIEP_DIRECTION | DIEP_TYPESPECIFICPARAMS the
        // first time and DIEP_TYPESPECIFICPARAMS after, are dinput.rs's constants)
        let want = if given.starts_with("ff ") { want.split(':').next().unwrap_or(want) } else { want };
        if got != want {
            println!("ffb: DIFFERENT at line {} (call {calls}, settings {groups})\n  game {want}\n  ours {got}\n  {}", n + 1, &given[..given.len().min(300)]);
            std::process::exit(1);
        }
    }
    println!("ffb: IDENTICAL ({calls} calls of the game in {groups} settings, {sent} forces sent, {soft} settings with the soft lock)");
    println!("  the drive: largest magnitude {largest} ({} % of the wheel's strength), {past_cap} forces past the old 30 % cap", largest as f32 / 100.0);
}

#[cfg(not(any(windows, all(target_os = "linux", feature = "wgpu"))))]
fn main() {
    println!("ffb_check: no wheel class in this build");
}
