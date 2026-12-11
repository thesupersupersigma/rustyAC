// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l row 4: break kind `Y` at +0x6a1495 (the ray block's start, gates on the object
//! passed), +0x6a27f2 and +0x6a3ad5 (the raycast calls: the grid and the single ray) and +0x6a2838
//! (after the surface-list fill) of the tyre step. At the start the oracle reads the block's
//! inputs (Tyre in r15, car extension at rbp-0x60, the hub matrix at rbp+0x5e0, row 3's hub position
//! at rbp+0x40 and grid sizes at rbp-0x10 / rbp-0x6c) and runs the port's `tyre_grid::rays`; at a
//! raycast the list (rdx: its entries, r9: their number) is compared with it bit for bit, with the
//! object's o+0x20e0 / o+0x20f0 move; after the fill, the list e+0x3d8 + 16 * wheel. Branches
//! that never ran are named. CSP_ORACLE_GRID_FORCE=<step,...> turns the grid off at those steps
//! through CSP's global (+0x28031fc byte 0 set, byte 3 = 2) and puts it back at the raycast;
//! CSP_ORACLE_GRID_M=<m>@<step>,... sets row 3's m.

use crate::{read, Process};
use rustyac_physics::csp::tyre_grid::{rays, read_in, read_table, table, Ray};
use std::sync::Mutex;

struct Open {
    tyre: usize,
    rays: Vec<Ray>,
    held: u32,
    t424: u32,
    grid: bool,
    hits: [bool; 8],
}
static OPEN: Mutex<Vec<Open>> = Mutex::new(Vec::new());
static SAVED: Mutex<Option<(usize, u32)>> = Mutex::new(None);

fn forced(step: usize) -> bool {
    std::env::var("CSP_ORACLE_GRID_FORCE").is_ok_and(|v| v.split(',').any(|s| s.trim().parse() == Ok(step)))
}
/// CSP_ORACLE_GRID_M=<m>@<step>,...: row 3's m (rbp-0x6c) set to that at those steps
fn forced_m(step: usize) -> Option<i32> {
    let v = std::env::var("CSP_ORACLE_GRID_M").ok()?;
    v.split(',').find_map(|s| s.split_once('@').filter(|(_, at)| at.trim().parse() == Ok(step)).and_then(|(m, _)| m.trim().parse().ok()))
}
const BRANCHES: [&str; 8] = ["grid", "single ray", "m = 0", "half step (m = 1)", "turned rows (m > 1)", "flat row", "angled row, cos side", "angled row, distance side"];
struct Tally {
    checks: usize,
    wrong: usize,
    steps: usize,
    hits: [usize; 8],
    lines: Vec<String>,
}
static TALLY: Mutex<Tally> = Mutex::new(Tally { checks: 0, wrong: 0, steps: 0, hits: [0; 8], lines: Vec::new() });
/// the axle tables (+0x8cd060) compared: (object, axle, n) seen, rows compared, tables that differ, first difference
type Tables = (Vec<(usize, usize, i32)>, usize, usize, Vec<String>);
static TABLES: Mutex<Tables> = Mutex::new((Vec::new(), 0, 0, Vec::new()));

/// The object's axle table against the port's `tyre_grid::table`, once per object, axle and n:
/// the whole vector CSP built from the axle's first Tyre (car+0xb28 + 0x858 * 2 * axle).
unsafe fn table_compare(tyre: usize, obj: usize, w: usize) {
    let axle = w / 2;
    let n = read::<i32>(obj + 0x74c);
    let mut t = TABLES.lock().unwrap();
    if t.0.contains(&(obj, axle, n)) {
        return;
    }
    t.0.push((obj, axle, n));
    let first = tyre - 0x858 * w + 0x858 * 2 * axle;
    let rows = read::<usize>(obj + 0x760) + 24 * axle;
    let (b, e) = (read::<usize>(rows), read::<usize>(rows + 8));
    let game: Vec<[u64; 3]> = (0..(e - b) / 24).map(|k| [0, 8, 16].map(|o| read::<u64>(b + 24 * k + o))).collect();
    let port: Vec<[u64; 3]> = table(n, read::<f32>(obj + 0x758), read::<f32>(first + 0xc), read::<f32>(first + 0x10)).iter().map(|r| r.map(f64::to_bits)).collect();
    t.1 += game.len();
    if game != port {
        t.2 += 1;
        if t.3.len() < 4 {
            let k = game.iter().zip(&port).position(|(a, b)| a != b).unwrap_or(game.len().min(port.len()));
            t.3.push(format!("  axle {axle} n {n}: {} rows / port {}, first difference row {k}: {:x?} / {:x?}", game.len(), port.len(), game.get(k), port.get(k)));
        }
    }
}

pub unsafe fn start(context: usize, dll: usize, step: usize) {
    let (tyre, rbp) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xa0));
    let e = read::<usize>(rbp - 0x60);
    let obj = read::<usize>(e + 0x210);
    let w = read::<i32>(tyre + 0x628) as usize;
    table_compare(tyre, obj, w);
    if forced(step) {
        let at = dll + 0x280_31fc;
        SAVED.lock().unwrap().get_or_insert((at, read::<u32>(at)));
        (at as *mut u32).write_unaligned(0x0200_0001);
    }
    if let Some(m) = forced_m(step) {
        ((rbp - 0x6c) as *mut i32).write(m);
    }
    let (n, m) = (read::<i32>(rbp - 0x10), read::<i32>(rbp - 0x6c));
    let table = read_table(&Process, obj, w, n);
    let i = read_in(
        &Process,
        tyre,
        obj,
        std::array::from_fn(|k| read::<f32>(rbp + 0x5e0 + 4 * k)),
        [0, 4, 8].map(|k| read::<f32>(rbp + 0x40 + k)),
        read::<u32>(dll + 0x280_31fc),
        n,
        m,
        &table,
    );
    let out = rays(&i);
    let grid = out.len() > 1 || (i.global as u8 == 0 || (i.global >> 24) as u8 != 2) && (n > 0 || m > 0);
    // which side of each angled row's min won (the port's sums again, for the tally only)
    let len = i.t2fc.abs() * i.t50 + i.t10;
    let (mut cos_side, mut dist_side) = (false, false);
    for row in table.iter().filter(|r| grid && r[2] != 0.0) {
        let (d0, d1, d2) = (row[0] as f32, row[1] as f32, row[2] as f32);
        let q = (d0 / d2).abs() as f64;
        let dist = (row[0] * row[0] + (row[1] - (row[1] - q)).powi(2)).sqrt() as f32;
        let c = ((d1 + len) / rustyac_math::cosf(rustyac_math::atanf(d2))).abs();
        cos_side |= c < dist;
        dist_side |= c >= dist;
    }
    let flat = grid && table.iter().any(|r| r[2] == 0.0);
    let hits = [grid, !grid, grid && m == 0, grid && m == 1, grid && m > 1, flat, cos_side, dist_side];
    let mut open = OPEN.lock().unwrap();
    open.retain(|o| o.tyre != tyre);
    open.push(Open { tyre, rays: out, held: read::<u32>(obj + 0x20f0 + 4 * w), t424: read::<u32>(tyre + 0x424), grid, hits });
}

pub unsafe fn raycast(context: usize, step: usize) {
    let (tyre, rbp) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xa0));
    let (list, count) = (read::<usize>(context + 0x88), read::<u32>(context + 0xc0) as usize);
    if let Some((at, old)) = SAVED.lock().unwrap().take() {
        (at as *mut u32).write_unaligned(old);
    }
    let open = OPEN.lock().unwrap();
    let Some(o) = open.iter().find(|o| o.tyre == tyre) else { return };
    let (e, w) = (read::<usize>(rbp - 0x60), read::<i32>(tyre + 0x628) as usize);
    let obj = read::<usize>(e + 0x210);
    let entries = read::<usize>(list);
    let mut bad = Vec::new();
    if count != o.rays.len() {
        bad.push(format!("count {count}/{}", o.rays.len()));
    }
    for (k, ray) in o.rays.iter().enumerate().take(count) {
        let got: [u32; 7] = std::array::from_fn(|j| read::<u32>(entries + 28 * k + 4 * j));
        if got != ray.map(f32::to_bits) {
            bad.push(format!("ray {k} {got:x?}/{:x?}", ray.map(f32::to_bits)));
            break;
        }
    }
    if o.grid && (read::<u32>(obj + 0x20e0 + 4 * w), read::<u32>(obj + 0x20f0 + 4 * w)) != (o.held, 0) {
        bad.push(format!("o+0x20e0/o+0x20f0 {:#x} {:#x}/{:#x} 0", read::<u32>(obj + 0x20e0 + 4 * w), read::<u32>(obj + 0x20f0 + 4 * w), o.held));
    }
    let mut t = TALLY.lock().unwrap();
    t.checks += 1;
    t.steps = t.steps.max(step + 1);
    o.hits.iter().enumerate().for_each(|(k, &h)| t.hits[k] += h as usize);
    if !bad.is_empty() {
        t.wrong += 1;
        if t.lines.len() < 8 {
            t.lines.push(format!("  step {step} wheel {w}: {} (CSP/port)", bad.join(" ")));
        }
    }
}

/// +0x6a2838: +0x6abef0 left t+0x424 zeroes in the list r12 points at (t+0x424 read at the start)
pub unsafe fn filled(context: usize, step: usize) {
    let (tyre, list) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xd8));
    let open = OPEN.lock().unwrap();
    let Some(o) = open.iter().find(|o| o.tyre == tyre) else { return };
    let (data, size) = (read::<usize>(list), read::<u32>(list + 8));
    if size != o.t424 || (0..size as usize).any(|k| read::<u32>(data + 4 * k) != 0) {
        let mut t = TALLY.lock().unwrap();
        t.wrong += 1;
        if t.lines.len() < 8 {
            t.lines.push(format!("  step {step}: surface list {size} entries, not {} zeroes", o.t424));
        }
    }
}

pub fn finish() -> String {
    let t = TALLY.lock().unwrap();
    if t.checks == 0 {
        return if crate::never_ran('Y') {
            "tyre_grid (+0x6a1495..+0x6a27f2): FAILED, armed and never ran (CSP_ORACLE_RECORD=0, a car without a record, or no CSP_ORACLE_LOADER=use)\n".to_string()
        } else {
            String::new()
        };
    }
    let mut s = format!("tyre_grid (+0x6a1495..+0x6a27f2): {} wheel steps over {} steps, {} differ from the port's tyre_grid\n", t.checks, t.steps, t.wrong);
    let tables = TABLES.lock().unwrap();
    s.push_str(&format!("  axle tables (+0x8cd060): {} tables, {} rows, {} differ from the port's tyre_grid::table\n", tables.0.len(), tables.1, tables.2));
    tables.3.iter().for_each(|l| s.push_str(&format!("{l}\n")));
    let ran: Vec<String> = BRANCHES.iter().zip(t.hits).map(|(n, h)| format!("{n} {h}")).collect();
    s.push_str(&format!("  branches: {}\n", ran.join(", ")));
    t.lines.iter().for_each(|l| s.push_str(&format!("{l}\n")));
    s
}
