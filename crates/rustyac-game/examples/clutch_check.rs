// SPDX-License-Identifier: GPL-3.0-or-later

//! Task K1: the automatic clutch aid through a whole session of `GameSim`, against the game's:
//! - a server's "auto clutch off": every line of `car_oracle clutch-micro`'s tape (the game's own
//!   `DrivingAssistManager` on a wheel, a pad, the keyboard and, Task F1, the AI driver of
//!   `INPUT_METHOD=AI`) as a session, the clutch held by
//!   hand, a reset and a new session among its steps;
//! - the AI driver after Ctrl+C: `car_oracle multi --scenario ai_handover_manual`'s recording (the
//!   aid's two flags in the game after each step).
//!
//! `cargo run --release -p rustyac-game --example clutch_check -- <clutch.tape> <ai_handover_manual.mcrec> [--fault]`
//! - `--fault`: the aid set to the player's choice again in each step, as before I1 Resume 1,
//!   which must be caught

use std::path::Path;

use rustyac_game::cli::Options;
use rustyac_game::input_file::{event, AiSetup, SimSetup};
use rustyac_game::online::ServerRules;
use rustyac_game::sim::{DriverSource, GameSim};
use rustyac_physics::car::feed::CarControls;
use rustyac_physics::car::CarControlsInput;
use rustyac_physics::engine::record::Recording;

/// Full throttle; the events asked for.
struct Driver {
    pending: u32,
}

impl DriverSource for Driver {
    fn take_events(&mut self) -> (u32, i32) {
        (std::mem::take(&mut self.pending), 0)
    }

    fn request(&mut self, events: u32) {
        self.pending |= events;
    }

    fn acquire(&mut self, controls: &mut CarControls, _dt: f32, _input: &CarControlsInput) {
        controls.gas = 1.0;
    }
}

/// `useAutoOnStart`, `useAutoOnChange`.
fn flags(sim: &GameSim) -> (bool, bool) {
    let clutch = &sim.car.car.autoclutch;
    (clutch.use_auto_on_start, clutch.use_auto_on_change)
}

fn step(sim: &mut GameSim, fault: bool) {
    if fault {
        sim.car.car.autoclutch.use_auto_on_start = sim.setup.auto_clutch;
    }
    sim.step().expect("a step");
}

/// `cfg`: a folder for the race.ini and assists.ini that `conditions::apply` reads.
fn server(tape: &str, cfg: &Path, fault: bool) -> Result<String, String> {
    let write = |name: &str, text: String| std::fs::write(cfg.join(name), text).map_err(|e| format!("{name}: {e}"));
    write("race.ini", "[RACE]\r\nTRACK=magione\r\nMODEL=ks_ferrari_f2004\r\n".to_string())?;
    let (mut lines, mut steps) = (0, 0);
    for line in tape.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [method, option, server, "->", start, change] = words[..] else { return Err(format!("the tape's line {line:?}")) };
        write("assists.ini", format!("[ASSISTS]\r\nABS=1\r\nTRACTION_CONTROL=1\r\nAUTO_CLUTCH={option}\r\n"))?;
        let options = Options { race_ini_file: Some(cfg.join("race.ini")), ..Options::default() };
        let mut setup = SimSetup::default();
        rustyac_game::conditions::apply(&options, &mut setup, method)?;
        if method == "AI" {
            // (the AI driver needs a track; the other sessions drive on the flat road)
            setup.track = "magione".to_string();
            setup.track_objects = true;
        }
        let mut sim = GameSim::new(setup, Box::new(Driver { pending: 0 }))?;
        if server != "none" {
            sim.rules = Some(ServerRules {
                allowed_tyres_out: 2,
                tyre_blankets: true,
                tc: 1,
                abs: 1,
                stability: true,
                auto_clutch: server == "on",
                jump_start_mode: 0,
                damage_rate: 1.0,
                fuel_rate: 1.0,
                tyre_wear_rate: 1.0,
                session_type: 1,
                grip: 1.0,
                gas_penalty_disabled: false,
            });
        }
        // the car made under the rules; "on gear change" stays as its file has it when the aid is off
        sim.car.device.source.request(event::REBUILD);
        step(&mut sim, false);
        let file = rustyac_physics::car::Autoclutch::new(&sim.car.car.data_path)?;
        let want = (start == "1", change == "1" || file.use_auto_on_change);
        for n in 0..600 {
            let asked = match n {
                100..150 => event::MANUAL_CLUTCH,
                300 => event::RESET,
                400 => event::REBUILD,
                _ => 0,
            };
            sim.car.device.source.request(asked);
            step(&mut sim, fault);
            // (a step with the clutch held by hand, not AC's, has the aid off until its end)
            if asked != event::MANUAL_CLUTCH && flags(&sim) != want {
                return Err(format!("{method}, AUTO_CLUTCH={option}, server {server}: step {n} has {:?}, the game {want:?}", flags(&sim)));
            }
            steps += 1;
        }
        lines += 1;
    }
    if lines != 24 {
        return Err(format!("{lines} lines in the tape, 24 expected"));
    }
    Ok(format!("{lines} sessions, {steps} steps"))
}

fn ai(recording: &Recording, fault: bool) -> Result<String, String> {
    // "<first step>:<useAutoOnStart><useAutoOnChange>" at every change
    let aid = recording.get("clutch_aid").ok_or("a recording without clutch_aid")?;
    let change = |part: &str| part.split_once(':').and_then(|(step, f)| Some((step.parse::<usize>().ok()?, (f.starts_with('1'), f.ends_with('1')))));
    let changes = aid.split(' ').map(change).collect::<Option<Vec<_>>>().ok_or("clutch_aid is not a list of changes")?;
    let at: i64 = recording.get("ai_handover").and_then(|text| text.parse().ok()).ok_or("no ai_handover")?;
    // the game's flags must say something: off at first, on from the AI driver on
    if changes.len() != 2 || changes[0].1 .0 || changes[1] != (at as usize, (true, true)) {
        return Err(format!("the game's flags {aid:?}, the hand-over at {at}"));
    }
    let setup = SimSetup {
        car: recording.cars[0].name.clone(),
        track: "magione".to_string(),
        track_objects: true,
        auto_clutch: false,
        auto_shifter: true,
        ai: AiSetup { hand_over_step: at, ..AiSetup::default() },
        ..SimSetup::default()
    };
    let mut sim = GameSim::new(setup, Box::new(Driver { pending: 0 }))?;
    for n in 0..recording.rows.len() {
        step(&mut sim, fault);
        let want = changes.iter().rev().find(|(step, _)| *step <= n).map(|(_, f)| *f);
        if Some(flags(&sim)) != want {
            return Err(format!("step {n} has {:?}, the game {want:?}", flags(&sim)));
        }
    }
    if sim.car.device.ai.is_none() || sim.car.car.speed < 5.0 {
        return Err(format!("the AI driver does not drive ({} m/s)", sim.car.car.speed));
    }
    Ok(format!("{} steps, the game's flags {aid}", recording.rows.len()))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let fault = args.iter().any(|a| a == "--fault");
    let [tape, recording] = &args[..2] else { panic!("usage: clutch_check <clutch.tape> <ai_handover_manual.mcrec> [--fault]") };
    let cfg = Path::new(tape).parent().expect("the tape's folder");
    let lines = std::fs::read_to_string(tape).expect("the tape");
    let recording = Recording::load(Path::new(recording)).expect("the recording");
    let mut bad = false;
    for (what, result) in [("clutch server", server(&lines, cfg, fault)), ("clutch ai", ai(&recording, fault))] {
        match result {
            Ok(text) => println!("{what}: IDENTICAL {text}"),
            Err(text) => {
                bad = true;
                println!("{what}: DIFFERENT {text}");
            }
        }
    }
    std::process::exit(bad as i32);
}
