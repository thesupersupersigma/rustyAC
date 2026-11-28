// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C6c Resume 3: the car physics script tape (break kinds I / O / S, with CSP_ORACLE_FRAMES).
//! `I` at +0x84c500 (the runner's call of sub_1813E86E0, the script step: rcx = the script host h,
//! xmm1 = dt): the state the script reads; `O` at +0x84c505 (after it, rdi = h): what it wrote; `S`
//! at a native's entry, called from Lua inside I..O on that thread ([rsp] in lj_vm's ffi call at
//! +0x196905 or in JIT code): the arguments, and through an int3 page of the oracle's at its return,
//! the result, normalised as rustyac_physics::csp::car_script records them. Written as script_tape.bin at drive end, read by
//! `--script-replay`. Layouts: docs/csp/lua_host.md "C6c".

use rustyac_physics::csp::car_script::{self, tape};
use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;

extern "system" {
    fn VirtualProtect(address: *mut c_void, size: usize, new: u32, old: *mut u32) -> i32;
    fn GetCurrentThreadId() -> u32;
}

static TAPE: Mutex<Vec<u8>> = Mutex::new(Vec::new());
thread_local!(static INSIDE: Cell<bool> = const { Cell::new(false) });
thread_local!(static PENDING: Cell<Option<(usize, car_script::Call)>> = const { Cell::new(None) });

unsafe fn read<T: Copy>(address: usize) -> T {
    (address as *const T).read_unaligned()
}

unsafe fn bytes<'a>(address: usize, n: usize) -> &'a [u8] {
    std::slice::from_raw_parts(address as *const u8, n)
}

unsafe fn cstr_hash(p: usize) -> u64 {
    car_script::xxh3(if p == 0 { b"" } else { std::ffi::CStr::from_ptr(p as *const std::ffi::c_char).to_bytes() })
}

/// The written state of host `h`: rpm limit (car+1292), h+1468, the override map (h+4368) and car+15796's 0x80.
unsafe fn written(t: &mut Vec<u8>, h: usize) {
    let car = read::<usize>(read::<usize>(h + 1320) + 792);
    t.extend_from_slice(&read::<i32>(car + 1292).to_le_bytes());
    t.extend_from_slice(&read::<u32>(h + 1468).to_le_bytes());
    let (entries, count) = (read::<usize>(h + 4368), read::<u32>(h + 4376) as usize);
    let mut map: Vec<(u64, u32)> = (0..count).map(|i| (read::<u64>(entries + i * 16), read::<u32>(entries + i * 16 + 8))).collect();
    map.sort_unstable();
    tape::map(t, &map);
    t.push(read::<u8>(car + 15796) & 0x80);
}

// CSP_ORACLE_READS=1 (Resume 3 item 2): a read watch on the sim and car states inside I..O, page
// guards re-armed after each access; per byte offset (sim, then car) its reads and the first reader.
// No heap or locks in the guard path: the guarded pages may hold any heap block.
const SPAN: usize = tape::SIM + tape::CAR;
static READS: [AtomicU32; SPAN] = [const { AtomicU32::new(0) }; SPAN];
static READER: [AtomicUsize; SPAN] = [const { AtomicUsize::new(0) }; SPAN];
static RANGES: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2]; // the sim's and the car's start, 0 = not armed
static SCRIPT_THREAD: AtomicU32 = AtomicU32::new(0);
static DLL: AtomicUsize = AtomicUsize::new(0);
thread_local!(static GUARDED: Cell<bool> = const { Cell::new(false) });

unsafe fn guard(on: bool) {
    let mut old = 0;
    for (i, n) in [tape::SIM, tape::CAR].into_iter().enumerate() {
        let start = RANGES[i].load(Ordering::Relaxed);
        if start != 0 {
            VirtualProtect(start as *mut c_void, n, if on { 0x104 } else { 0x04 }, &mut old);
        }
    }
}

/// A guard page fault at `address` by the instruction at `rip`: counted if a script read; the caller single-steps.
pub unsafe fn guard_hit(write: bool, address: usize, rip: usize) {
    GUARDED.with(|c| c.set(true));
    if write || GetCurrentThreadId() != SCRIPT_THREAD.load(Ordering::Relaxed) {
        return;
    }
    for (i, (n, base)) in [(tape::SIM, 0), (tape::CAR, tape::SIM)].into_iter().enumerate() {
        let start = RANGES[i].load(Ordering::Relaxed);
        if start != 0 && (start..start + n).contains(&address) {
            let k = base + address - start;
            READS[k].fetch_add(1, Ordering::Relaxed);
            let _ = READER[k].compare_exchange(0, rip, Ordering::Relaxed, Ordering::Relaxed);
        }
    }
}

/// The single step after a guard fault: re-arms the guards (while armed); true if this step was one.
pub unsafe fn rearm() -> bool {
    let was = GUARDED.with(|c| c.replace(false));
    if was && RANGES.iter().any(|r| r.load(Ordering::Relaxed) != 0) {
        guard(true);
    }
    was
}

pub unsafe fn enter(dll: usize, context: usize, step: usize) {
    INSIDE.with(|c| c.set(true));
    let h = read::<usize>(context + 0x80);
    let mut t = vec![b'I'];
    t.extend_from_slice(&(step as u32).to_le_bytes());
    t.extend_from_slice(&read::<u32>(context + 0x1b0).to_le_bytes());
    t.extend_from_slice(bytes(h + 1336, tape::VIEW));
    t.extend_from_slice(bytes(dll + car_script::SIM_RVA, tape::SIM));
    // shortcut: car index 0's state only (csp_oracle drives one script car), upgrade for two-car rows
    t.extend_from_slice(bytes(read::<usize>(read::<usize>(dll + car_script::CARS_RVA)), tape::CAR));
    written(&mut t, h);
    t.push((read::<usize>(read::<usize>(h + 1328) + 88) != 0) as u8);
    let (entries, count) = (read::<usize>(h + 4544), read::<u32>(h + 4552) as usize);
    let setup: Vec<(u64, u32)> = (0..count)
        .map(|i| {
            let p = read::<usize>(entries + i * 16 + 8);
            (read::<u64>(entries + i * 16), if p == 0 { 0 } else { read::<u32>(p) })
        })
        .collect();
    tape::map(&mut t, &setup);
    TAPE.lock().unwrap().extend_from_slice(&t);
    if let Some(which) = std::env::var_os("CSP_ORACLE_READS") {
        DLL.store(dll, Ordering::Relaxed);
        SCRIPT_THREAD.store(GetCurrentThreadId(), Ordering::Relaxed);
        // "sim" or "car" watches one of them only
        RANGES[0].store(if which == "car" { 0 } else { dll + car_script::SIM_RVA }, Ordering::Relaxed);
        RANGES[1].store(if which == "sim" { 0 } else { read::<usize>(read::<usize>(dll + car_script::CARS_RVA)) }, Ordering::Relaxed);
        guard(true);
    }
}

pub unsafe fn leave(context: usize, step: usize) {
    INSIDE.with(|c| c.set(false));
    guard(false);
    RANGES.iter().for_each(|r| r.store(0, Ordering::Relaxed));
    let h = read::<usize>(context + 0xb0);
    let mut t = vec![b'O'];
    t.extend_from_slice(&(step as u32).to_le_bytes());
    t.extend_from_slice(bytes(h + 1336, tape::VIEW));
    written(&mut t, h);
    TAPE.lock().unwrap().extend_from_slice(&t);
}

/// A native's entry: true if the call is the script's (its return then comes to `returned`).
pub unsafe fn native(dll: usize, context: usize, rva: usize, place: &str) -> bool {
    let rsp = read::<usize>(context + 0x98);
    let ret = read::<usize>(rsp);
    if !INSIDE.with(Cell::get) || !(ret == dll + 0x19_6905 || place == "outside every module") {
        return false;
    }
    let [rcx, rdx, r8] = [0x80, 0x88, 0xb8].map(|o| read::<u64>(context + o));
    let xmm = |n: usize| read::<f32>(context + 0x1a0 + 16 * n);
    let mut call = car_script::Call { rva: rva as u32, ..Default::default() };
    match rva {
        0x10a_ed20 => call.a0 = rcx as u32 as u64,
        0x48_9f40 => (call.extra, call.a0, call.a1, call.f0) = (cstr_hash(rcx as usize), rdx as u32 as u64, r8 as u32 as u64, xmm(3).to_bits()),
        0x85_7c00 => call.extra = cstr_hash(rcx as usize),
        0xfe_e8b0 => (call.a0, call.extra) = (rcx as u32 as u64, cstr_hash(rdx as usize)),
        0xfe_eb10 => (call.f0, call.f1) = (read::<u32>(rdx as usize), read::<u32>(rdx as usize + 4)),
        0x85_9620 => (call.f0, call.a0) = (xmm(0).to_bits(), rdx & 0xff),
        _ => {}
    }
    PENDING.with(|c| c.set(Some((ret, call))));
    true
}

/// The pending native's return: records it and gives the real return site.
pub unsafe fn returned(context: usize) -> usize {
    let (ret, mut call) = PENDING.with(Cell::take).expect("a script native's return without its call");
    let rax = read::<u64>(context + 0x78);
    match call.rva {
        0x48_a250 => call.ret = rax & 0xff,
        0xfe_eb10 => call.retf = read::<u32>(context + 0x1a0),
        0x85_9620 => {}
        0x85_7c00 => (call.ret, call.retf) = ((rax != 0) as u64, if rax == 0 { 0 } else { read::<u32>(rax as usize) }),
        _ => call.ret = (rax != 0) as u64,
    }
    let mut t = TAPE.lock().unwrap();
    t.push(b'S');
    call.write(&mut t);
    ret
}

pub fn save() {
    let t = TAPE.lock().unwrap();
    if !t.is_empty() {
        std::fs::write("script_tape.bin", &*t).expect("script_tape.bin can be written");
        println!("script tape: {} bytes", t.len());
    }
    let dll = DLL.load(Ordering::Relaxed);
    let lines: String = (0..SPAN)
        .filter(|&k| READS[k].load(Ordering::Relaxed) != 0)
        .map(|k| {
            let (kind, offset) = if k < tape::SIM { ("sim", k) } else { ("car", k - tape::SIM) };
            let rip = READER[k].load(Ordering::Relaxed);
            let by = if (dll..dll + 0x300_0000).contains(&rip) { format!("+{:#x}", rip - dll) } else { format!("{rip:#x}") };
            format!("{kind} {offset} {} reads, first by {by}
", READS[k].load(Ordering::Relaxed))
        })
        .collect();
    if dll != 0 {
        std::fs::write("script_reads.txt", &lines).expect("script_reads.txt can be written");
        println!("script reads: {} offsets", lines.lines().count());
    }
}
