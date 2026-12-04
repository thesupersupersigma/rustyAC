// SPDX-License-Identifier: GPL-3.0-or-later

//! Tasks F1 and F2: plays a tape of the game's own wheel force chain (`car_oracle ff-micro`: a
//! drive's `sendFF` calls through `DICarControl`'s constructor, `acquireControls`,
//! `setVibrations` and `sendFF` down to the constant-force and damper effects' `SetParameters`)
//! through the port: the car's damper (`device_damper` with the drive's `[FF_EXPERIMENTAL]`
//! keys, against the damper the game's car handed `sendFF`), `DiCarControl` with its
//! post-processor, DirectInput's magnitude and the damper's `DICONDITION`, gain and flags as
//! `WheelDevice::send_ff` sends them with no cap. Every group's settings and every call's
//! parameters must be the same; the first group is the drive itself with a wheel as AC's controls
//! window leaves it, and its largest force and damper are printed.
//!
//! Task F3: the tape's `led` lines (the drive's `setEngineRPM` calls through the game's
//! `InputDevice::setG27Leds`) and `off` (its destructor) against `G27Leds` and `g27_wheel_data`
//! as `dinput.rs` sends them; the lights Linux's `lg4ff_leds` makes of each escape are counted.
//!
//! `cargo run --release -p rustyac-game --example ffb_check -- <tape> [--fault [post|damper|leds]]`
//! - `--fault`: the old 30 % cap put back; `--fault post`: no post-processor; `--fault damper`:
//!   the damper's gain read as 1 whatever the keys say; `--fault leds`: the lights' counter one
//!   call ahead. Each must be caught.

#[cfg(any(windows, all(target_os = "linux", feature = "wgpu")))]
fn main() {
    use rustyac_game::input::dinput::{magnitude, DiState};
    use rustyac_game::input::ini::ControlsIni;
    use rustyac_game::input::wheel::{damper_condition, damper_keys, g27_wheel_data, lg4ff_leds, DamperState, DiCarControl, FfPostProcessor, G27Leds};
    use rustyac_game::input::Extra;
    use rustyac_physics::car::chassis::device_damper;
    use rustyac_physics::car::feed::CarControls;
    use rustyac_physics::car::{CarControlsInput, VibrationDef};
    use rustyac_physics::data::ini::IniReader;
    use std::path::Path;

    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("usage: ffb_check <tape> [--fault [post|damper|leds]]");
    let fault = args.iter().position(|a| a == "--fault").map(|k| args.get(k + 1).map_or("cap", |s| s.as_str()));
    let cap = if fault == Some("cap") { 0.3 } else { 1.0 };
    let tape = std::fs::read_to_string(path).expect("the tape");
    let ini = |text: &str| ControlsIni::parse(&text.replace('|', "\r\n"));
    let hex = |xs: &[f32]| xs.iter().map(|x| format!("{:08x}", x.to_bits())).collect::<Vec<_>>().join(",");
    let mut keys: Option<(f32, f32)> = None;
    let mut wheel: Option<(DiCarControl, bool, DamperState)> = None;
    let (mut groups, mut calls, mut sent, mut soft, mut post, mut dampers) = (0, 0, 0, 0, 0, 0);
    // the drive's (first group's) largest magnitude, how many were past the old 30 % cap, its
    // damper updates and largest coefficient
    let (mut largest, mut past_cap, mut drive_dampers, mut largest_damper) = (0, 0, 0, 0);
    // the rev lights: a new device's counter, the escapes sent, how often Linux lights 0..5
    let mut leds = G27Leds { counter: (fault == Some("leds")) as i32 };
    let (mut led_calls, mut escapes, mut linux) = (0, 0, [0u32; 6]);
    // what dinput.rs hands Escape: DIEFFESCAPE size 40, command 0, 20 bytes in, nothing out
    let escape = |(rpm, first, red): (f32, f32, f32)| format!("esc 40 0 20 0 0 {}", g27_wheel_data(rpm, first, red).iter().map(|b| format!("{b:02x}")).collect::<String>());
    for (n, text) in tape.lines().enumerate() {
        let (given, want) = text.split_once(" -> ").expect("a line of the tape");
        let got = if let Some(rest) = given.strip_prefix("led ") {
            let x: Vec<f32> = rest.split(' ').map(|h| f32::from_bits(u32::from_str_radix(h, 16).expect("hex"))).collect();
            led_calls += 1;
            if leds.due(true) {
                escapes += 1;
                linux[lg4ff_leds(x[0], x[1], x[2]).count_ones() as usize] += 1;
                escape((x[0], x[1], x[2]))
            } else {
                "-".to_string()
            }
        } else if given == "off" {
            let mut end = G27Leds { counter: 100 };
            assert!(end.due(true));
            escape(G27Leds::OFF)
        } else if let Some(rest) = given.strip_prefix("drive ") {
            // PhysicsEngine's reading of the drive's system file
            let (min, gain) = rest.split_once(' ').expect("drive <min> <gain>");
            let system = IniReader::from_text(Path::new("system/cfg/assetto_corsa.ini"), &format!("[FF_EXPERIMENTAL]\r\nDAMPER_MIN_LEVEL={min}\r\nDAMPER_GAIN={gain}\r\n"));
            keys = Some(damper_keys(&system).expect("the damper keys")).map(|(min, gain)| (min, if fault == Some("damper") { 1.0 } else { gain }));
            "-".to_string()
        } else if let Some(rest) = given.strip_prefix("group ") {
            groups += 1;
            let f: Vec<&str> = rest.split(" # ").collect();
            let controls = ini(f[0]);
            let mut w = DiCarControl::from_ini(&controls);
            w.read_system((f[1] != "-").then(|| ini(f[1])).as_ref(), &controls);
            if f[2] != "-" {
                w.check_device(f[2]);
            }
            w.ff_enabled = f[3] == "1";
            let file = (f[4] != "-").then(|| IniReader::from_text(Path::new("oracle_no_documents/Assetto Corsa/cfg/ff_post_process.ini"), &f[4].replace('~', "\r\n")));
            if fault != Some("post") {
                w.post_processor = FfPostProcessor::from_ini(file.as_ref()).expect("ff_post_process.ini");
            }
            soft += w.use_soft_lock as u32;
            let p = &w.post_processor;
            post += p.enabled as u32;
            let got = format!("{} {} {} {:08x} {} {} {}", w.ff_interval, w.use_soft_lock as u8, p.enabled as u8, p.gamma.to_bits(), p.kind, hex(p.lut.references()), hex(p.lut.values()));
            wheel = Some((w, false, DamperState::default()));
            got
        } else {
            let (w, started, damper_state) = wheel.as_mut().expect("a group line first");
            let x: Vec<f32> = given["ff ".len()..].split(' ').map(|h| f32::from_bits(u32::from_str_radix(h, 16).expect("hex"))).collect();
            let (ff, damper, user_gain, lock, speed, steer) = (x[0], x[1], x[2], x[3], x[4], x[5]);
            // the car's damper: what the game's physics handed sendFF, from the speed and the keys
            let (min, gain) = keys.expect("a drive line first");
            if device_damper(speed, min, gain).to_bits() != damper.to_bits() {
                println!("ffb: DIFFERENT at line {} (the car's damper at speed {speed}: the game {damper}, ours {})", n + 1, device_damper(speed, min, gain));
                std::process::exit(1);
            }
            let state = DiState { axes: [steer, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], ..DiState::default() };
            let mut c = CarControls::default();
            let mut e = Extra::default();
            w.acquire_controls(&|joy| (joy == 0).then_some(state), &mut c, &mut e, 0.003, &CarControlsInput { steer_lock: lock, speed }, true, &|_| false);
            w.set_vibrations(&VibrationDef { curbs: x[6], gforce: x[7], slips: x[8], engine: x[9], abs: x[10] });
            calls += 1;
            // what WheelDevice::send_ff hands DirectInput (the cap only with --ffb-cap), as it reads the axis
            match w.send_ff(ff, damper, state.axes[0], user_gain) {
                None => "-".to_string(),
                Some((out, to_device)) => {
                    sent += 1;
                    let m = magnitude(if cap < 1.0 { out.clamp(-1.0, 1.0) * cap } else { out });
                    if groups == 1 {
                        largest = largest.max(m.abs());
                        past_cap += (m.abs() > 3000) as u32;
                    }
                    // (the game sends every due magnitude, dinput.rs only a changed one: the same force)
                    let mut line = format!("{m}:{:x}", if *started { 0x100 } else { 0x2000_0140 });
                    *started = true;
                    if let Some(flags) = damper_state.update(to_device) {
                        let c = damper_condition(to_device);
                        line += &format!(" d{},10000:{flags:x}", c.map(|v| v.to_string()).join(","));
                        dampers += 1;
                        if groups == 1 {
                            drive_dampers += 1;
                            largest_damper = largest_damper.max(c[1]);
                        }
                    }
                    line
                }
            }
        };
        if got != want {
            println!("ffb: DIFFERENT at line {} (call {calls}, settings {groups})\n  game {want}\n  ours {got}\n  {}", n + 1, &given[..given.len().min(300)]);
            std::process::exit(1);
        }
    }
    let (min, gain) = keys.unwrap_or_default();
    println!("ffb: IDENTICAL ({calls} calls of the game in {groups} settings, {sent} forces sent, {dampers} damper updates, {soft} settings with the soft lock, {post} with the post-processor on; DAMPER_MIN_LEVEL {min}, DAMPER_GAIN {gain})");
    println!("  the drive: largest magnitude {largest} ({} % of the wheel's strength), {past_cap} forces past the old 30 % cap, {drive_dampers} damper updates, largest coefficient {largest_damper}", largest as f32 / 100.0);
    println!("leds: IDENTICAL ({led_calls} setEngineRPM calls of the drive, {escapes} escapes and the destructor's)");
    println!("  Linux (hid-lg4ff RPM1..5) at those escapes: {}", (0..6).map(|n| format!("{n} lit {}", linux[n])).collect::<Vec<_>>().join(", "));
}

#[cfg(not(any(windows, all(target_os = "linux", feature = "wgpu"))))]
fn main() {
    println!("ffb_check: no wheel class in this build");
}
