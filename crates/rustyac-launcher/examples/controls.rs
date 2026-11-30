// SPDX-License-Identifier: GPL-3.0-or-later

//! A script's steps on the controls window (`tools/launcher_oracle/Controls.cs` does the same on
//! AC's own window): the transcript of what changed after each must be the same.
//!
//!   controls <AC folder> <player folder> <script> <out> [--pure-ini]

use rustyac_launcher::controls::{ControlsWindow, Input, Notice, Reading};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn reading(line: &str) -> Reading {
    let f: Vec<&str> = line.split('|').collect();
    let mut axes = [0; 8];
    let mask: u32 = f[4].parse().unwrap();
    for (i, v) in f[7].split(',').enumerate() {
        if mask >> i & 1 != 0 {
            axes[i] = v.parse().unwrap();
        }
    }
    Reading {
        name: f[0].into(),
        instance: f[1].into(),
        product: f[2].into(),
        kind: (u32::from_str_radix(f[3], 16).unwrap() & 0xff) as u8,
        has_axes: mask != 0,
        buttons: f[5].parse().unwrap(),
        axes,
        pressed: f[8].split(',').filter_map(|b| b.parse().ok()).collect(),
    }
}

fn ini_files(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            ini_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "ini") {
            out.push(path);
        }
    }
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [ac, player, script, out] = &args[..4] else { panic!("usage: controls <AC folder> <player folder> <script> <out> [--pure-ini]") };
    if args.iter().any(|a| a == "--pure-ini") {
        rustyac_launcher::ini::use_pure(true);
    }
    let folders = rustyac_launcher::folders::AppFolder::new(ac, player);
    let cfg = Path::new(player).join("cfg");
    let mut transcript = String::new();
    let mut lines: Vec<String> = Vec::new();
    let mut pad: Option<u16> = None;
    let mut window: Option<ControlsWindow> = None;
    let mut last: Vec<String> = Vec::new();
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for line in std::fs::read_to_string(script).unwrap().lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let w: Vec<&str> = line.split(' ').collect();
        let rest = line.split_once(' ').map_or("", |x| x.1);
        transcript += &format!("== {line}\n");
        let n = |i: usize| w[i].parse::<usize>().unwrap();
        let mut fields: Vec<String> = match w[0] {
            "AXIS" | "BTN" | "HAT" => lines[n(1)].split('|').map(str::to_string).collect(),
            _ => Vec::new(),
        };
        match w[0] {
            "DEV" => lines.push(rest.into()),
            "UNPLUG" => drop(lines.remove(n(1))),
            "AXIS" => {
                let mut v: Vec<&str> = fields[7].split(',').collect();
                v[n(2)] = w[3];
                fields[7] = v.join(",");
                lines[n(1)] = fields.join("|");
            }
            "BTN" => {
                let mut v: Vec<&str> = fields[8].split(',').filter(|b| !b.is_empty() && *b != w[2]).collect();
                if w[3] == "1" {
                    v.push(w[2]);
                }
                fields[8] = v.join(",");
                lines[n(1)] = fields.join("|");
            }
            "HAT" => {
                fields[9] = w[2].into();
                lines[n(1)] = fields.join("|");
            }
            "PAD" => pad = w[1].parse().ok(),
            _ => {}
        }
        if ["DEV", "UNPLUG", "AXIS", "BTN", "HAT", "PAD"].contains(&w[0]) {
            continue;
        }
        let input = Input { devices: lines.iter().map(|l| reading(l)).collect(), pad };
        if w[0] == "OPEN" {
            window = Some(ControlsWindow::open(&folders, &input));
        }
        let window = window.as_mut().expect("OPEN comes first");
        match w[0] {
            "OPEN" => {}
            "TICK" => (0..n(1)).for_each(|_| window.tick(&input)),
            "METHOD" => window.set_method(w[1]),
            "TAB" => window.set_tab(w[1], n(2)),
            "CLICK" => window.click(w[1], w[2]),
            "DELETE" => window.delete(w[1], w[2]),
            "KEY" => window.key(w[1], false),
            "SYSKEY" => window.key(w[1], true),
            "SLIDER" => window.slide(w[1], w[2].parse().unwrap(), true),
            "STEP" => window.slide(w[1], w[2].parse().unwrap(), false),
            "RANGE" => window.range(w[1], w[2] == "upper", w[3].parse().unwrap()),
            "CHECK" => window.check(w[1], w[2] == "1"),
            "PRESET" => window.load(true, rest),
            "SAVED" => window.load(false, rest),
            "SAVE" | "SAVEOVER" => window.save(rest),
            "REMOVE" => window.remove(rest),
            "WIZARD" => window.wizard_open(),
            "WIZBACK" => window.wizard.go_back(),
            "WIZEXIT" => window.wizard.close(),
            "WIZAPPLY" => window.wizard_apply(),
            _ => panic!("unknown step {line}"),
        }
        for notice in window.notices.drain(..) {
            let Notice::Error(text) = notice;
            transcript += &format!("error {}\n", escape(&text));
        }
        if let Some(e) = window.failed.take() {
            transcript += &format!("failed {}\n", escape(&e));
        }
        let mut now = window.lines();
        let mut paths = Vec::new();
        ini_files(&cfg, &mut paths);
        let mut names: Vec<String> = paths.iter().map(|p| p.strip_prefix(&cfg).unwrap().to_string_lossy().replace('/', "\\")).collect();
        names.retain(|f| f == "controls.ini" || f.starts_with("controllers\\"));
        names.sort();
        for name in &names {
            let bytes = std::fs::read(cfg.join(name.replace('\\', "/"))).unwrap();
            if files.get(name) == Some(&bytes) {
                continue;
            }
            let latin = |b: &[u8]| b.iter().map(|c| *c as char).collect::<String>();
            let old = latin(files.get(name).map_or(&[][..], |b| b));
            let had: Vec<&str> = old.split('\n').collect();
            let text = latin(&bytes);
            now.push(format!("file {name} {}", bytes.len()));
            if name == "controls.ini" || bytes.len() < 1500 {
                now.extend(text.split('\n').filter(|l| !had.contains(l)).map(|l| format!(" + {name}: {}", escape(l))));
            }
            files.insert(name.clone(), bytes);
        }
        let gone: Vec<String> = files.keys().filter(|f| !names.contains(f)).cloned().collect();
        for name in gone {
            files.remove(&name);
            now.push(format!("gone {name}"));
        }
        for l in now.iter().filter(|l| !last.contains(l) || l.starts_with("file ")) {
            transcript += l;
            transcript.push('\n');
        }
        last = now;
    }
    std::fs::write(out, transcript).unwrap();
}
