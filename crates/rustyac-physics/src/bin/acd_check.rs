// SPDX-License-Identifier: GPL-3.0-or-later

//! `acd_check`: is a car read out of `data.acd` in memory the same car as the one read from
//! its extracted files?
//!
//! For every car of the install (`<AC_ROOT>/content/cars/<car>`) that has a `data.acd`:
//! 1. every file of the archive is decrypted in memory and compared, byte for byte, with the
//!    file of the same name in `cardata/<car>` (the files `tools/acd_extract.py` wrote);
//! 2. the car is built twice, once from `content/cars/<car>/data` (which only exists inside
//!    the archive) and once from `cardata/<car>`, put on a flat road and driven for some
//!    steps with the pedal half down; every traced value of every step must have the same
//!    bits. A car the port refuses must be refused with the same words from both sources.
//!
//! Nothing is written anywhere: the decrypted bytes only ever exist in memory.
//!
//! `--csp`: Custom Shaders Patch mode (car.ini VERSION read as CSP reads it).
//! `--pressures`: one line per built car, `PRESSURES <data folder>` and each tyre's static and
//! dynamic pressure bits as the car is built (the csp proof area holds them against CSP's build).
//!
//! `--keys <list>`: for each `VERSION=extended-*` car, which keys of `<list>` (file, section, key per
//! line, any data file; FRONT/REAR mean every tyres.ini compound) it sets, names only (Tasks C5l, C7).
//!
//! `--strut`: only list the cars with a strut suspension (`STRUT <car> FRONT REAR`), which CSP mode
//! cannot build yet (Task C5i-b).
//!
//! `--data <folder>`: only that unpacked data folder (no archive), built and driven (Task C7: test cars).
//!
//!     acd_check [--cardata <folder>] [--steps N] [--only <car>] [--data <folder>] [--verbose] [--refused] [--csp] [--pressures] [--strut] [--keys <list>]

use std::path::{Path, PathBuf};

use rustyac_content::acd::Acd;
use rustyac_physics::car::replay::{snapshot, Ground};
use rustyac_physics::car::{ChassisEnvironment, ScriptedDevice, VanillaCar};
use rustyac_physics::vecmath::Vec3f;

const DT: f32 = 0.003;
const CLOCK: f64 = 60_000.0;

/// Builds the car and drives it: the traced values of every step, or the port's refusal.
fn drive(data: &Path, steps: usize) -> Result<Vec<Vec<u64>>, String> {
    // the game reads car.ini [HEADER] VERSION before the car (CarAvatar::initCommon)
    rustyac_physics::csp::CspFeatures::for_car(data)?;
    let mut car = VanillaCar::new(data, ChassisEnvironment::default(), Box::new(Ground::Flat), 1, CLOCK, ScriptedDevice::default())?;
    if std::env::args().any(|a| a == "--pressures") {
        let bits: Vec<String> = car.car.tyres.iter().map(|t| format!("{:08x} {:08x}", t.status.pressure_static.to_bits(), t.status.pressure_dynamic.to_bits())).collect();
        println!("PRESSURES {} {}", data.display(), bits.join(" "));
    }
    car.car.autoclutch.use_auto_on_start = true;
    car.car.autoclutch.use_auto_on_change = true;
    car.car.auto_shifter.is_active = true;
    car.car.force_rotation(&Vec3f::new(0.0, 0.0, -1.0));
    car.car.force_position(&Vec3f::new(0.0, 0.0, 0.0));
    car.car.session_start()?;
    car.car.trace = Some(Default::default());
    car.device.controls.gas = 0.5;
    car.device.controls.steer = 0.1;
    let mut out = Vec::with_capacity(steps);
    for step in 0..steps {
        car.step(DT, CLOCK + (step as f64 + 1.0) * 3.0);
        out.push(snapshot(&car.car));
    }
    Ok(out)
}

/// The refusal without the folder it names (the two sources are in different places).
fn without_path(message: &str, data: &Path) -> String {
    message.replace(&data.display().to_string(), "<data>")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let verbose = args.iter().any(|a| a == "--verbose");
    rustyac_physics::csp::set_enabled(args.iter().any(|a| a == "--csp"));
    let steps: usize = value("--steps").and_then(|s| s.parse().ok()).unwrap_or(300);
    // an unpacked data folder with no archive (a test car of tools/csp_oracle/testcars.py, Task C7): built and driven alone
    if let Some(data) = value("--data") {
        if let Err(e) = drive(Path::new(&data), steps) {
            println!("REFUSED {data}: {e}");
            std::process::exit(1);
        }
        return;
    }
    let only = value("--only");
    let cardata = value("--cardata").map(PathBuf::from).unwrap_or_else(|| std::env::var_os("RUSTYAC_REPO").map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."), PathBuf::from).join("cardata"));
    let Some(root) = rustyac_content::install::ac_root() else {
        eprintln!("NOT TESTED: {}", rustyac_content::install::not_found_hint());
        std::process::exit(2);
    };
    let cars_folder = root.join("content").join("cars");
    let mut names: Vec<String> = std::fs::read_dir(&cars_folder)
        .map(|dir| dir.flatten().filter(|e| e.path().join("data.acd").is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    names.sort();
    if let Some(only) = &only {
        names.retain(|n| n == only);
    }
    println!("{} cars with a data.acd under {}", names.len(), cars_folder.display());
    if args.iter().any(|a| a == "--strut") {
        // the cars whose strut suspension asserts in CSP mode (Task C5i-b): suspensions.ini read from the archive, no drive
        for name in &names {
            match rustyac_physics::data::ini::IniReader::load(&cars_folder.join(name).join("data").join("suspensions.ini")) {
                Ok(ini) => {
                    let ends: Vec<&str> = ["FRONT", "REAR"].into_iter().filter(|s| ini.get_string(s, "TYPE") == "STRUT").collect();
                    if !ends.is_empty() {
                        println!("STRUT {name} {}", ends.join(" "));
                    }
                }
                Err(message) => println!("UNREAD {name} {message}"),
            }
        }
        return;
    }
    if let Some(list) = value("--keys") {
        // CSP's extended loaders (Task C5l): which listed keys each `VERSION=extended-*` car sets.
        // Names only, never values (the data is decrypted in memory, rule 5).
        let list = std::fs::read_to_string(&list).unwrap_or_else(|e| panic!("{list}: {e}"));
        let keys: Vec<Vec<&str>> = list.lines().map(|l| l.split('\t').collect()).filter(|k: &Vec<&str>| k.len() == 3).collect();
        for name in &names {
            let data = cars_folder.join(name).join("data");
            let Ok(car) = rustyac_physics::data::ini::IniReader::load(&data.join("car.ini")) else { continue };
            let version = car.get_string("HEADER", "VERSION");
            if !version.starts_with("extended") {
                continue;
            }
            let lua = Acd::open(&cars_folder.join(name).join("data.acd")).map(|a| a.names().filter(|n| n.ends_with(".lua")).count()).unwrap_or(0);
            let mut files = std::collections::HashMap::new();
            for file in keys.iter().map(|k| k[0]) {
                if let Ok(ini) = rustyac_physics::data::ini::IniReader::load(&data.join(file)) {
                    files.insert(file, ini);
                }
            }
            // FRONT / REAR stand for every compound section (FRONT, FRONT_1, ...) of tyres.ini
            let sections = |ini: &rustyac_physics::data::ini::IniReader, file: &str, base: &str| -> Vec<String> {
                let numbered = |s: &str| s.strip_prefix(base).is_some_and(|r| r.is_empty() || r.strip_prefix('_').is_some_and(|n| n.parse::<u32>().is_ok()));
                if file == "tyres.ini" && (base == "FRONT" || base == "REAR") { ini.sections().filter(|s| numbered(s)).map(str::to_string).collect() } else { vec![base.to_string()] }
            };
            let mut set = Vec::new();
            let mut listed = std::collections::HashSet::new();
            for k in &keys {
                listed.insert((k[0], k[2]));
                let Some(ini) = files.get(k[0]) else { continue };
                let hits = sections(ini, k[0], k[1]).iter().filter(|s| ini.has_key(s, k[2])).count();
                if hits > 0 {
                    set.push(format!("{}:{}.{}x{hits}", k[0], k[1], k[2]));
                }
            }
            let tyres = files.get("tyres.ini");
            let compounds = tyres.map_or(0, |t| sections(t, "tyres.ini", "FRONT").len());
            let extra: Vec<&str> = tyres.map(|t| t.sections().filter(|s| ["THERMAL_MODEL", "_EXTENSION", "ADDITIONAL1", "__DEBUG"].iter().any(|x| s.starts_with(x))).collect()).unwrap_or_default();
            // keys in the compound sections the loaders' list does not name (Vanilla's own keys among them)
            let mut other: Vec<&str> = tyres.map(|t| t.sections().filter(|s| sections(t, "tyres.ini", "FRONT").iter().chain(&sections(t, "tyres.ini", "REAR")).any(|c| c == s)).flat_map(|s| t.keys(s)).filter(|k| !listed.contains(&("tyres.ini", k))).collect()).unwrap_or_default();
            other.sort();
            other.dedup();
            println!("KEYS {name} {version} lua={lua} compounds={compounds} extra_sections=[{}] set={} [{}]", extra.join(","), set.len(), set.join(" "));
            println!("OTHER {name} [{}]", other.join(" "));
        }
        return;
    }

    let (mut files_same, mut files_differ, mut no_extract) = (0usize, 0usize, 0usize);
    let (mut cars_same, mut cars_refused_same, mut cars_differ) = (0usize, 0usize, 0usize);
    let (mut total_files, mut total_values) = (0usize, 0usize);
    let mut failures: Vec<String> = Vec::new();
    let mut duplicates: Vec<String> = Vec::new();
    // every car the port does not drive, with the loader's words
    let mut refused: Vec<(String, String)> = Vec::new();
    let (mut archive_only_built, mut archive_only_refused) = (0usize, 0usize);
    for name in &names {
        let acd_path = cars_folder.join(name).join("data.acd");
        let archive = match Acd::open(&acd_path) {
            Ok(archive) => archive,
            Err(message) => {
                failures.push(format!("{name}: {message}"));
                continue;
            }
        };
        let extracted = cardata.join(name);
        if !extracted.join("car.ini").is_file() {
            no_extract += 1;
            // nothing to compare the bytes with: the car is still built from its archive
            let in_archive = cars_folder.join(name).join("data");
            match drive(&in_archive, steps) {
                Ok(values) => {
                    archive_only_built += 1;
                    if verbose {
                        let count: usize = values.iter().map(Vec::len).sum();
                        println!("{name}: {} files in the archive, no extracted folder to compare with; built and driven ({count} values over {steps} steps)", archive.len());
                    }
                }
                Err(message) => {
                    archive_only_refused += 1;
                    let reason = without_path(&message, &in_archive);
                    if verbose {
                        println!("{name}: {} files in the archive, no extracted folder to compare with; not a car the port drives yet ({reason})", archive.len());
                    }
                    refused.push((name.clone(), reason));
                }
            }
            continue;
        }
        // 1. the bytes
        let mut differ = Vec::new();
        let entries: Vec<(&str, &[u8])> = archive.entries().collect();
        for (i, (file, bytes)) in entries.iter().enumerate() {
            total_files += 1;
            // a name that comes twice in an archive (seen in one mod, for two Lua scripts that
            // no physics reads): the extractor wrote both to the same file, the last one stayed
            if entries[i + 1..].iter().any(|(later, _)| later == file) {
                duplicates.push(format!("{name}/{file}"));
                continue;
            }
            match std::fs::read(extracted.join(file)) {
                Ok(on_disk) if on_disk == *bytes => {}
                Ok(_) => differ.push(format!("{file} (other bytes)")),
                Err(_) => differ.push(format!("{file} (not in the extracted folder)")),
            }
        }
        if differ.is_empty() {
            files_same += 1;
        } else {
            files_differ += 1;
            failures.push(format!("{name}: files differ: {}", differ.join(", ")));
        }
        // 2. the car
        let in_archive = cars_folder.join(name).join("data");
        let (a, b) = (drive(&in_archive, steps), drive(&extracted, steps));
        match (a, b) {
            (Ok(a), Ok(b)) => {
                let values: usize = a.iter().map(Vec::len).sum();
                total_values += values;
                if a == b {
                    cars_same += 1;
                    if verbose {
                        println!("{name}: {} files the same, {values} values over {steps} steps the same", archive.len());
                    }
                } else {
                    cars_differ += 1;
                    let step = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(0);
                    failures.push(format!("{name}: the two cars differ from step {step} on"));
                }
            }
            (Err(a), Err(b)) => {
                if without_path(&a, &in_archive) == without_path(&b, &extracted) {
                    cars_refused_same += 1;
                    refused.push((name.clone(), without_path(&a, &in_archive)));
                    if verbose {
                        println!("{name}: {} files the same; not a car the port drives yet ({})", archive.len(), without_path(&a, &in_archive));
                    }
                } else {
                    cars_differ += 1;
                    failures.push(format!("{name}: refused differently: {a} / {b}"));
                }
            }
            (a, b) => {
                cars_differ += 1;
                failures.push(format!("{name}: one source builds, the other does not: {:?} / {:?}", a.err(), b.err()));
            }
        }
    }
    println!("files: {files_same} cars with every file of the archive byte-identical to the extracted one ({total_files} files), {files_differ} cars with a difference, {no_extract} cars without an extracted folder");
    println!("cars:  {cars_same} built and driven {steps} steps from both sources with the same bits in every value ({total_values} values), {cars_refused_same} refused by the port with the same words from both, {cars_differ} different");
    println!("       of the {no_extract} without an extracted folder: {archive_only_built} built and driven from the archive alone, {archive_only_refused} refused");
    if args.iter().any(|a| a == "--refused") {
        // the refused cars by the reason's last clause ("only the double-wishbone suspension (DWB) is ported")
        let mut groups: Vec<(String, Vec<&str>)> = Vec::new();
        for (name, reason) in &refused {
            let clause = reason.rsplit(": ").next().unwrap_or(reason).to_string();
            match groups.iter_mut().find(|(c, _)| *c == clause) {
                Some((_, names)) => names.push(name),
                None => groups.push((clause, vec![name])),
            }
        }
        groups.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
        println!("refused: {} cars", refused.len());
        for (clause, names) in &groups {
            println!("  {} x {clause}: {}", names.len(), names.join(", "));
        }
        for (name, reason) in &refused {
            println!("  REFUSED {name}: {reason}");
        }
    }
    if !duplicates.is_empty() {
        println!("note:  names that are twice in one archive (only the last entry was compared): {}", duplicates.join(", "));
    }
    for failure in &failures {
        println!("FAILED {failure}");
    }
    if failures.is_empty() {
        println!("RESULT: a car read out of data.acd is the car read from its extracted files");
    } else {
        std::process::exit(1);
    }
}
