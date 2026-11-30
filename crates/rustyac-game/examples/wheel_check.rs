// SPDX-License-Identifier: GPL-3.0-or-later

//! Task I1: plays a tape of the game's own wheel car control (`car_oracle wheel-micro`:
//! `DICarControl`'s constructor on made-up controls.ini files, `acquireControls` and
//! `onAutoShifterChanged` on made-up DirectInput devices and keys) through the port's
//! `DiCarControl`, and says whether every value is the same, bit for bit: what `initShifter` read,
//! and every call's gear request, steering, pedals, buttons and the class's own fields.
//!
//! `cargo run --release -p rustyac-game --example wheel_check -- <tape> [--fault]`
//! - `--fault`: the gears in `[SHIFTER]`'s order in the file (reverse last), which must be caught

#[cfg(any(windows, all(target_os = "linux", feature = "wgpu")))]
fn main() {
    use rustyac_game::input::dinput::DiState;
    use rustyac_game::input::ini::ControlsIni;
    use rustyac_game::input::wheel::DiCarControl;
    use rustyac_game::input::Extra;
    use rustyac_physics::car::feed::CarControls;
    use rustyac_physics::car::CarControlsInput;

    let path = std::env::args().nth(1).expect("usage: wheel_check <tape> [--fault]");
    let fault = std::env::args().any(|a| a == "--fault");
    let tape = std::fs::read_to_string(&path).expect("the tape");
    let hex = |s: &str| f32::from_bits(u32::from_str_radix(s, 16).expect("hex"));
    let state = |text: &str| {
        let bytes: Vec<u8> = (0..text.len() / 2).map(|k| u8::from_str_radix(&text[2 * k..2 * k + 2], 16).expect("hex")).collect();
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        DiState {
            axes: std::array::from_fn(|k| f32::from_bits(word(4 * k))),
            povs: std::array::from_fn(|k| word(160 + 4 * k)),
            buttons: bytes[32..160].try_into().unwrap(),
        }
    };
    let mut wheel: Option<DiCarControl> = None;
    let (mut calls, mut groups) = (0, 0);
    // what the tape reached: the gear requests -1 (the paddles), 0 (reverse) ... 8, with the aid's
    // switch either way and the clutch up and down
    let mut reached = [[0u32; 2]; 10];
    let mut aid = [0u32; 2];
    for (n, text) in tape.lines().enumerate() {
        let (given, want) = text.split_once(" -> ").expect("a line of the tape");
        let (kind, rest) = given.split_once(' ').expect("a kind");
        let got = if kind == "wheel" {
            groups += 1;
            let mut w = DiCarControl::from_ini(&ControlsIni::parse(&rest.replace('|', "\r\n")));
            if fault {
                w.shifter.buttons.rotate_left(1);
            }
            let s = w.shifter;
            wheel = Some(w);
            let buttons: Vec<String> = s.buttons.iter().map(i32::to_string).collect();
            format!("{} {} {} {}", s.is_active as u8, s.is_preferred as u8, s.joy, buttons.join(" "))
        } else {
            calls += 1;
            let w = wheel.as_mut().expect("a wheel line first");
            let v: Vec<&str> = rest.split(' ').collect();
            if v[0] != "-1" {
                aid[(v[0] == "1") as usize] += 1;
                w.on_auto_shifter_changed(v[0] == "1");
            }
            let keys = u32::from_str_radix(v[2], 16).expect("keys");
            let input = CarControlsInput { steer_lock: hex(v[3]), speed: hex(v[4]) };
            let states = [state(v[7]), state(v[8]), state(v[9])];
            let mut c = CarControls { steer: hex(v[5]), gear_up: v[6].starts_with('1'), gear_dn: v[6].ends_with('1'), requested_gear_index: 77, ..CarControls::default() };
            let mut e = Extra::default();
            let key_down = |key: i32| (0x41..=0x58).contains(&key) && keys & (1 << (key - 0x41)) != 0;
            w.acquire_controls(&|joy| states.get(usize::try_from(joy).ok()?).copied(), &mut c, &mut e, 0.003, &input, v[1] == "1", &key_down);
            reached[(c.requested_gear_index + 1) as usize][(c.clutch < 0.5) as usize] += 1;
            let flags = [
                c.drs,
                c.kers,
                e.brake_balance_up,
                e.brake_balance_dn,
                e.abs_up,
                e.abs_dn,
                e.tc_up,
                e.tc_dn,
                e.engine_brake_up,
                e.engine_brake_dn,
                e.mguk_delivery_up,
                e.mguk_delivery_dn,
                e.mguk_recovery_up,
                e.mguk_recovery_dn,
                e.mguh_mode,
            ];
            let mut out = format!("{} {}{}", c.requested_gear_index, c.gear_up as u8, c.gear_dn as u8);
            for x in [c.steer, c.gas, c.brake, c.clutch, c.hand_brake] {
                out.push_str(&format!(" {:08x}", x.to_bits()));
            }
            out.push(' ');
            flags.iter().for_each(|f| out.push_str(if *f { "01" } else { "00" }));
            out.push_str(&format!(" {} {:08x} {:08x} {:08x}", w.shifter.is_active as u8, w.current_lock.to_bits(), w.shift_up_trigger.accumulator.to_bits(), w.shift_dn_trigger.accumulator.to_bits()));
            out
        };
        if got != want {
            println!("wheel: DIFFERENT at line {} (call {calls}, settings {groups})\n  game {want}\n  ours {got}\n  {}", n + 1, &given[..given.len().min(400)]);
            std::process::exit(1);
        }
    }
    println!("wheel: IDENTICAL ({calls} calls of the game in {groups} settings)");
    println!("  gear requests (clutch up / down): {}", (0..10).map(|k| format!("{}: {} / {}", k as i32 - 1, reached[k][0], reached[k][1])).collect::<Vec<_>>().join(", "));
    println!("  automatic gearbox switched on {} and off {} times", aid[1], aid[0]);
}

#[cfg(not(any(windows, all(target_os = "linux", feature = "wgpu"))))]
fn main() {
    println!("wheel_check: no wheel class in this build");
}
