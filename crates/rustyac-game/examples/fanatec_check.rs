// SPDX-License-Identifier: GPL-3.0-or-later

//! Task F3: plays a tape of the game's own `FanatecUpdater` (`car_oracle fanatec-micro`: its
//! constructor, `update` and destructor on a stand-in for Fanatec's SDK) through the port's
//! `input::fanatec`, with an SDK that answers as the tape's stand-in did and writes down every call.
//! Every call, in order, and the updater's fields after the constructor and each frame must be the same.
//!
//! `cargo run --release -p rustyac-game --example fanatec_check -- <tape> [--fault [blink|display]]`
//! - `--fault blink`: the blinking's timer never reset; `--fault display`: "n" and "r" swapped. Each
//!   must be caught.

use rustyac_game::input::fanatec::{CarState, Cmd, FanatecSdk, FanatecUpdater};
use rustyac_physics::data::ini::IniReader;
use std::path::Path;

/// The stand-in's answers and what the port called.
struct Sdk {
    names: Vec<String>,
    caps: u32,
    answers: [bool; 4],
    count: i32,
    calls: Vec<String>,
    swap: bool,
}

impl FanatecSdk for Sdk {
    fn enumerate(&mut self, index: i32) -> Option<String> {
        self.calls.push(format!("enum{index}"));
        let name = self.names.get(index as usize).cloned();
        if name.is_some() {
            self.calls.push("info".to_string());
        }
        name
    }
    fn caps(&mut self) -> u32 {
        self.calls.push("caps".to_string());
        self.caps
    }
    fn query(&mut self, kind: u32) -> bool {
        self.calls.push(format!("q{kind}"));
        match kind {
            5 => self.answers[0],
            6 => self.answers[1],
            4 => self.answers[2],
            8 => self.answers[3],
            _ => false,
        }
    }
    fn led_count(&mut self) -> i32 {
        self.calls.push("count".to_string());
        self.count
    }
    fn call(&mut self, cmd: Cmd) {
        let bit = |b: bool| if b { 1 } else { 0 };
        let text = match cmd {
            Cmd::Mirror(on) => format!("mirror{}", bit(on)),
            Cmd::LedOn(i) => format!("on{i}"),
            Cmd::LedOff(i) => format!("off{i}"),
            Cmd::LedSubmit => "lsub".to_string(),
            Cmd::LedDestroy => "ldes".to_string(),
            Cmd::Segments(d, mut s) => {
                if self.swap {
                    s[2] = !s[2];
                }
                format!("seg{d}:{}", s.iter().map(|b| bit(*b).to_string()).collect::<String>())
            }
            Cmd::Digit(d, n) => format!("dig{d}:{n}"),
            Cmd::Number(n) => format!("num{n}"),
            Cmd::DisplayOff(i) => format!("doff{i}"),
            Cmd::DisplaySubmit => "dsub".to_string(),
            Cmd::DisplayDestroy => "ddes".to_string(),
            Cmd::Autocenter(on) => format!("auto{}", bit(on)),
            Cmd::WheelDestroy => "wdes".to_string(),
            Cmd::Release => "rel".to_string(),
        };
        self.calls.push(text);
    }
}

fn fields(u: &FanatecUpdater) -> String {
    let h = |x: f32| format!("{:08x}", x.to_bits());
    format!(
        "{} {} {} {} {} {} {} {} {} {} {} {}",
        u.connected as u8,
        h(u.max_rpm),
        h(u.min_rpm),
        u.blinking_on as u8,
        h(u.blinking_time),
        h(u.blink_max_time),
        h(u.message_time),
        u.last_gear,
        h(u.message_max_time),
        h(u.show_gear_time),
        h(u.gear_max_time),
        u.show_next_gear as u8
    )
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("usage: fanatec_check <tape> [--fault [blink|display]]");
    let fault = args.iter().position(|a| a == "--fault").map(|k| args.get(k + 1).map_or("blink", |s| s.as_str()));
    let tape = std::fs::read_to_string(path).expect("the tape");
    let hex = |h: &str| f32::from_bits(u32::from_str_radix(h, 16).expect("hex"));
    let mut state: Option<(FanatecUpdater, Sdk, bool)> = None;
    let (mut cases, mut connected, mut frames, mut calls, mut blinks, mut numbers) = (0, 0, 0, 0, 0, 0);
    for (n, text) in tape.lines().enumerate() {
        let (given, want) = text.split_once(" -> ").expect("a line of the tape");
        let got = if let Some(rest) = given.strip_prefix("case ") {
            cases += 1;
            let f: Vec<&str> = rest.split(" # ").collect();
            let ini = if f[0] == "-" { IniReader::default() } else { IniReader::from_text(Path::new("system/cfg/fanatec.ini"), &f[0].replace('~', "\r\n")) };
            let names = if f[1] == "-" { Vec::new() } else { f[1].split(',').map(str::to_string).collect() };
            let d: Vec<&str> = f[2].split(' ').collect();
            let answers: Vec<bool> = d[1].chars().map(|c| c == '1').collect();
            let mut sdk = Sdk { names, caps: d[0].parse().unwrap(), answers: [answers[0], answers[1], answers[2], answers[3]], count: d[2].parse().unwrap(), calls: Vec::new(), swap: fault == Some("display") };
            let u = FanatecUpdater::new(&ini, &mut sdk).expect("fanatec.ini");
            connected += u.connected as u32;
            let line = format!("{} | {}", std::mem::take(&mut sdk.calls).join(" "), fields(&u));
            state = Some((u, sdk, f[3] == "1"));
            line
        } else if let Some(rest) = given.strip_prefix("frame ") {
            let (u, sdk, mph) = state.as_mut().expect("a case line first");
            let x: Vec<&str> = rest.split(' ').collect();
            let car = CarState { engine_rpm: hex(x[1]), gear: x[2].parse().unwrap(), speed: hex(x[3]), limiter_rpm: x[4].parse().unwrap(), max_gear: x[5].parse().unwrap() };
            u.update(hex(x[0]), &car, *mph, sdk);
            if fault == Some("blink") {
                u.blinking_time = hex(x[0]);
            }
            frames += 1;
            blinks += sdk.calls.iter().any(|c| c == "on-1") as u32;
            numbers += sdk.calls.iter().any(|c| c.starts_with("num")) as u32;
            format!("{} | {}", std::mem::take(&mut sdk.calls).join(" "), fields(u))
        } else {
            let (u, sdk, _) = state.as_mut().expect("a case line first");
            u.close(sdk);
            std::mem::take(&mut sdk.calls).join(" ")
        };
        calls += got.split(' ').take_while(|w| *w != "|").filter(|w| !w.is_empty()).count();
        if got != want {
            println!("fanatec: DIFFERENT at line {} (case {cases})\n  game {want}\n  ours {got}\n  {given}", n + 1);
            std::process::exit(1);
        }
    }
    println!("fanatec: IDENTICAL ({cases} cases, {connected} with a wheel, {frames} frames, {calls} SDK calls; {blinks} frames blinking, {numbers} showing the speed)");
}
