// SPDX-License-Identifier: GPL-3.0-or-later

//! Task Q3: break kind `@`, the checker for any port of `csp::ram::PORTS`, by address, with no code per
//! function. At the entry the port runs on an [`Overlay`] (CSP's live memory, the port's writes kept
//! aside) with CSP's registers; CSP's own code then runs to its return (or to the piece's end) and
//! - every byte the port wrote is compared with CSP's memory, the blocks the port made through the
//!   pointers that lead to them (CSP's block has another address),
//! - rax and xmm0 with the port's, in the width the port says it returns,
//! - every byte CSP changed that the port did not write, in the [`WINDOW`] bytes after each address the
//!   port got in an integer argument or read as a pointer (writable memory, up to the end of the live
//!   heap block the address is in).
//!
//! A port that reaches a function without a port is "not checkable yet", by that function's address.
//!
//! `CSP_ORACLE_FUZZ=<n>`: before each natural call, n forced ones. Some of the words the port read (and xmm0
//! to xmm3) get other values in CSP's own memory: floats and flag bytes any, integers below 4 another one,
//! null pointers a made-up object, others null or
//! their neighbours. The port runs on them first (one that cannot finish is left
//! out, so CSP never follows a pointer the port could not), CSP's function is
//! called with the same registers, both are compared, and what either wrote is put back. In every other
//! case the watched words the port never read are scrambled too, where they look like floats: a read or
//! a write the port misses then shows (a missed write of the value already there does not, otherwise).
//! Not for pieces inside a function, nor for a call that allocates or frees.
//!
//! Break kind `=`: the heads of a function's blocks (`blocks.py`); each is taken out at its first hit and
//! the ones nothing reached are listed.
//!
//! What it cannot see: a write CSP makes outside those windows that the port misses; in natural calls a
//! missed write of the value already there; a branch on an integer, a zero or a pointer the port never
//! reads (the block list shows those); an integer of 4 or more is never forced.
//!
//! `CSP_ORACLE_BROKEN=1|2|3` breaks the three reference ports on purpose: a wrong value, a missed write,
//! a wrong return.

use crate::{read, Process};
use rustyac_physics::csp::heap::Mem;
use rustyac_physics::csp::ram::{self, Port, Ram, Regs, Ret, Unported, PORTS};
use rustyac_physics::csp::sctm;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

extern "system" {
    fn VirtualQuery(address: *const c_void, buffer: *mut [usize; 6], length: usize) -> usize;
    fn GetProcessHeap() -> usize;
    fn HeapLock(heap: usize) -> i32;
    fn HeapUnlock(heap: usize) -> i32;
    fn HeapWalk(heap: usize, entry: *mut [usize; 5]) -> i32;
}

const WINDOW: usize = 0x400;

/// Committed memory a program may read (with `write`: data it may write, never code, whose pages the breaks
/// leave writable) at `at`.
fn mapped(at: usize, write: bool) -> bool {
    let (read, writable) = PAGES.with(|p| {
        *p.borrow_mut().entry(at >> 12).or_insert_with(|| {
            let mut info = [0usize; 6];
            let known = unsafe { VirtualQuery(at as *const c_void, &mut info, 48) } != 0;
            // MEMORY_BASIC_INFORMATION: State at +0x20, Protect at +0x24
            let (state, protect) = (info[4] as u32, (info[4] >> 32) as u32);
            let read = known && state == 0x1000 && protect & 0x101 == 0;
            (read, read && protect & 0x0c != 0)
        })
    });
    if write { writable } else { read }
}
// `mapped`'s answers by page, forgotten at every hit: CSP's own code may map and unmap between two
thread_local!(static PAGES: RefCell<std::collections::HashMap<usize, (bool, bool)>> = RefCell::default());

/// The live blocks of the process heap (CSP's, acs's and the oracle's own), (start, end) in order.
/// Walked, never probed: `HeapValidate` on an address that is no block faults inside ntdll, and the
/// oracle's crash handler takes that for the game's.
static BLOCKS: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

fn walk_heap() {
    let mut blocks = BLOCKS.lock().unwrap();
    blocks.clear();
    // nothing may allocate during the walk
    if blocks.capacity() == 0 {
        blocks.reserve(8 << 20);
    }
    unsafe {
        let heap = GetProcessHeap();
        HeapLock(heap);
        // PROCESS_HEAP_ENTRY: the data, its size (u32), wFlags at +0xe (4: busy)
        let mut entry = [0usize; 5];
        while blocks.len() < blocks.capacity() && HeapWalk(heap, &mut entry) != 0 {
            if entry[1] >> 48 & 4 != 0 {
                blocks.push((entry[0], entry[0] + entry[1] as u32 as usize));
            }
        }
        HeapUnlock(heap);
    }
    blocks.sort_unstable();
}

/// The live block that holds `at`; the index is made again when an address is in none, once for each.
fn heap_block(at: usize) -> Option<(usize, usize)> {
    static NOWHERE: Mutex<std::collections::BTreeSet<usize>> = Mutex::new(std::collections::BTreeSet::new());
    let find = || {
        let blocks = BLOCKS.lock().unwrap();
        let k = blocks.partition_point(|b| b.0 <= at).checked_sub(1)?;
        (at < blocks[k].1).then_some(blocks[k])
    };
    find().or_else(|| {
        // a forced case's pointers are made up: the index as it is
        // shortcut: 200 walks a run (stale registers hold a new address each call); past them a block made
        // since is not watched, raise it for a long run that allocates
        let mut nowhere = NOWHERE.lock().unwrap();
        if !FORCING.get() && nowhere.len() < 200 && nowhere.insert(at) {
            walk_heap();
        }
        find()
    })
}

/// The bytes after `at` to watch: to its heap block's end, or in the stack and the modules as they are;
/// none in freed or other private memory, which anything may change.
fn window(at: usize, stack: usize) -> std::ops::Range<usize> {
    if !(0x10000..OWN).contains(&at) || !mapped(at, true) {
        return 0..0;
    }
    let mut info = [0usize; 6];
    unsafe { VirtualQuery(at as *const c_void, &mut info, 48) };
    // MEMORY_BASIC_INFORMATION: BaseAddress, RegionSize at +0x18, Type (MEM_PRIVATE 0x20000) at +0x28
    let region = info[0]..info[0] + info[3];
    if info[5] as u32 != 0x2_0000 || region.contains(&stack) {
        return at..region.end.min(at + WINDOW);
    }
    heap_block(at).map_or(0..0, |(_, end)| at..end.min(at + WINDOW))
}

/// How the port read a word of CSP's memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    F32,
    F64,
    U32,
    U8,
    Ptr,
}

impl Kind {
    fn size(self) -> usize {
        match self {
            Kind::U8 => 1,
            Kind::F32 | Kind::U32 => 4,
            Kind::F64 | Kind::Ptr => 8,
        }
    }
}

/// CSP's memory with the port's writes kept aside: a read sees them first, CSP's is never written.
#[derive(Default)]
struct Overlay {
    /// aligned 8-byte words: the bytes and which of them were written
    words: BTreeMap<usize, ([u8; 8], u8)>,
    /// what the port read of CSP's memory, the first way it read it
    reads: RefCell<BTreeMap<usize, Kind>>,
    /// the port's own blocks, (address, size)
    blocks: Vec<(usize, usize)>,
    freed: Vec<(usize, usize)>,
}

/// Where the port's own blocks start: above every address Windows gives a program.
const OWN: usize = 0x7000_0000_0000_0000;

impl Overlay {
    fn wrote(&self, at: usize) -> bool {
        self.words.get(&(at & !7)).is_some_and(|w| w.1 >> (at & 7) & 1 != 0)
    }
    fn note(&self, at: usize, n: usize, kind: Kind) {
        if at < OWN && !(at..at + n).any(|a| self.wrote(a)) {
            self.reads.borrow_mut().entry(at).or_insert(kind);
        }
    }
    fn gone(&self, at: usize) -> bool {
        self.freed.iter().any(|&(a, n)| (a..a + n).contains(&at))
    }
    fn block_of(&self, v: usize) -> Option<usize> {
        self.blocks.iter().position(|&(a, n)| (a..=a + n).contains(&v))
    }
}

impl Mem for Overlay {
    fn bytes(&self, at: usize, out: &mut [u8]) {
        if at < OWN {
            assert!(mapped(at, false) && mapped(at + out.len() - 1, false), "the port read {at:#x}, not memory");
            Process.bytes(at, out);
        }
        for (i, b) in out.iter_mut().enumerate() {
            match self.words.get(&((at + i) & !7)) {
                Some((w, mask)) if mask >> ((at + i) & 7) & 1 != 0 => *b = w[(at + i) & 7],
                _ => assert!(at < OWN, "the port read +{:#x} of its own blocks before writing it", at + i - OWN),
            }
        }
    }
    fn u32(&self, at: usize) -> u32 {
        let mut b = [0; 4];
        self.bytes(at, &mut b);
        self.note(at, 4, Kind::U32);
        u32::from_le_bytes(b)
    }
    fn f32(&self, at: usize) -> f32 {
        let mut b = [0; 4];
        self.bytes(at, &mut b);
        self.note(at, 4, Kind::F32);
        f32::from_le_bytes(b)
    }
    fn u8(&self, at: usize) -> u8 {
        let mut b = [0; 1];
        self.bytes(at, &mut b);
        self.note(at, 1, Kind::U8);
        b[0]
    }
    fn u64(&self, at: usize) -> u64 {
        let mut b = [0; 8];
        self.bytes(at, &mut b);
        self.note(at, 8, Kind::Ptr);
        u64::from_le_bytes(b)
    }
    fn f64(&self, at: usize) -> f64 {
        let mut b = [0; 8];
        self.bytes(at, &mut b);
        self.note(at, 8, Kind::F64);
        f64::from_le_bytes(b)
    }
}

impl Ram for Overlay {
    fn put(&mut self, at: usize, data: &[u8]) {
        for (i, &b) in data.iter().enumerate() {
            let w = self.words.entry((at + i) & !7).or_default();
            w.0[(at + i) & 7] = b;
            w.1 |= 1 << ((at + i) & 7);
        }
    }
    fn new_block(&mut self, size: usize) -> usize {
        let at = self.blocks.last().map_or(OWN, |&(a, n)| (a + n + 0x1000) & !15);
        self.blocks.push((at, size));
        at
    }
    fn delete_block(&mut self, at: usize, size: usize) {
        if at != 0 {
            self.freed.push((at, size));
        }
    }
}

/// One run of a port at a call, and CSP's memory as it was then.
struct Case {
    piece: bool,
    o: Overlay,
    out: Result<Ret, String>,
    /// the windows' aligned 64-byte lines, and which of their bytes are in one
    before: BTreeMap<usize, ([u8; 64], u64)>,
}

unsafe fn run(port: &Port, g: &Regs) -> Case {
    let mut o = Overlay::default();
    let out = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (port.run)(&mut o, g))) {
        Ok(Ok(ret)) => Ok(ret),
        Ok(Err(Unported(rva))) => Err(format!("not checkable yet: {} has no port", if rva & ram::ACS != 0 { format!("acs.exe+{:#x}", rva & !ram::ACS) } else { format!("+{rva:#x}") })),
        Err(e) => Err(format!("the port panicked: {}", e.downcast_ref::<String>().cloned().unwrap_or_else(|| e.downcast_ref::<&str>().unwrap_or(&"?").to_string()))),
    };
    // a piece inside a function may get its objects in any register
    let args: &[usize] = if port.ends.is_empty() { &[1, 2, 8, 9] } else { &[0, 1, 2, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15] };
    let mut bases: Vec<usize> = args.iter().map(|&k| g.r[k]).collect();
    bases.extend(o.reads.borrow().iter().filter(|(_, k)| **k == Kind::Ptr).map(|(&at, _)| read::<usize>(at)));
    let mut before = BTreeMap::new();
    // a call that allocates or frees: the index as it is now
    if !o.blocks.is_empty() || !o.freed.is_empty() {
        walk_heap();
    }
    for b in bases {
        let w = window(b, g.r[4]);
        for line in (w.start & !63..w.end).step_by(64) {
            let (from, to) = (w.start.max(line) - line, w.end.min(line + 64) - line);
            before.entry(line).or_insert_with(|| (read::<[u8; 64]>(line), 0)).1 |= u64::MAX >> (64 - (to - from)) << from;
        }
    }
    Case { piece: !port.ends.is_empty(), o, out, before }
}

/// Both floats, both NaN.
fn nans(a: u32, b: u32) -> bool {
    f32::from_bits(a).is_nan() && f32::from_bits(b).is_nan()
}

/// CSP's result against the port's: every difference, and whether all of them are one NaN for another
/// (sign or payload).
unsafe fn differences(c: &Case, g: &Regs, rax: u64, xmm0: u64) -> (Vec<String>, bool) {
    let mut only_nan = true;
    let ret = match &c.out {
        Ok(ret) => ret,
        Err(why) => return (vec![why.clone()], false),
    };
    let mut bad = Vec::new();
    // each of the port's blocks that a pointer leads to: where CSP's is
    let bases: RefCell<Vec<(usize, usize)>> = RefCell::default();
    let follow = |v: usize, game: usize, what: String, bad: &mut Vec<String>| {
        let Some(k) = c.o.block_of(v) else { return false };
        let base = game.wrapping_sub(v - c.o.blocks[k].0);
        let mut bases = bases.borrow_mut();
        let met = bases.iter().find(|b| b.0 == k).map(|b| b.1);
        if met.is_none() && mapped(base, false) {
            bases.push((k, base));
        } else if met != Some(base) {
            bad.push(format!("{what}: a pointer into the port's block {k}, CSP {game:#x}"));
        }
        true
    };
    if ret.rax.1 > 0 && !follow(ret.rax.0 as usize, rax as usize, "rax".into(), &mut bad) {
        let mask = u64::MAX >> (64 - 8 * ret.rax.1);
        if (rax ^ ret.rax.0) & mask != 0 {
            bad.push(format!("rax (CSP/port) {:#x}/{:#x}", rax & mask, ret.rax.0 & mask));
        }
    }
    if ret.xmm0.1 > 0 {
        let mask = u64::MAX >> (64 - 8 * ret.xmm0.1);
        if (xmm0 ^ ret.xmm0.0) & mask != 0 {
            only_nan &= ret.xmm0.1 == 4 && nans(xmm0 as u32, ret.xmm0.0 as u32);
            bad.push(format!("xmm0 (CSP/port) {:#x}/{:#x}", xmm0 & mask, ret.xmm0.0 & mask));
        }
    }
    // CSP's memory first, then each block as a pointer to it is met
    let mut part = (0, OWN, 0);
    for done in 0.. {
        let (from, to, shift) = part;
        for (&at, &(b, mask)) in c.o.words.range(from..to) {
            let game = at.wrapping_sub(from).wrapping_add(shift);
            let v = u64::from_le_bytes(b) as usize;
            if !c.o.gone(at) && mapped(game, false) && !(mask == 0xff && follow(v, read(game), format!("{game:#x}"), &mut bad)) {
                let now: [u8; 8] = read(game);
                if (0..8).any(|i| mask >> i & 1 != 0 && b[i] != now[i]) {
                    only_nan &= [0, 32].iter().all(|&h| {
                        let (p, n, part) = ((v as u64 >> h) as u32, (u64::from_le_bytes(now) >> h) as u32, mask >> (h / 8) & 15);
                        part == 0 || p == n || part == 15 && nans(p, n)
                    });
                    let name = name(c, g, game);
                    bad.push(format!("{name} (CSP/port) {:x}/{:x} bytes {mask:#x}", u64::from_le_bytes(now), v));
                }
            }
        }
        let Some(&(k, base)) = bases.borrow().get(done) else { break };
        part = (c.o.blocks[k].0, c.o.blocks[k].0 + c.o.blocks[k].1, base);
    }
    // the caller's home space and what lies below it is CSP's to scribble on; a piece inside a function
    // leaves its locals anywhere in the frame (not compared: the report says so)
    let stack = g.r[4].saturating_sub(0x10000)..g.r[4] + if c.piece { 0x10000 } else { 0x28 };
    for (&line, (old, watched)) in &c.before {
        let now = if mapped(line, false) { read::<[u8; 64]>(line) } else { continue };
        for i in (0..64).step_by(4) {
            let at = line + i;
            if now[i..i + 4] != old[i..i + 4] && !stack.contains(&at) && !c.o.gone(at) && (0..4).any(|k| watched >> (i + k) & 1 != 0 && now[i + k] != old[i + k] && !c.o.wrote(at + k)) {
                only_nan = false;
                let word = |b: &[u8; 64]| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
                bad.push(format!("{} changed by CSP only, {:#x} to {:#x}", name(c, g, at), word(old), word(&now)));
            }
        }
    }
    (bad, only_nan)
}

/// An address as the nearest argument or pointer the port read, and the offset.
unsafe fn name(c: &Case, g: &Regs, at: usize) -> String {
    let args = [(1, "rcx"), (2, "rdx"), (8, "r8"), (9, "r9"), (4, "rsp"), (12, "r12"), (15, "r15")].iter().map(|&(k, n)| (g.r[k], n.to_string()));
    let ptrs: Vec<_> = c.o.reads.borrow().iter().filter(|(_, k)| **k == Kind::Ptr).map(|(&a, _)| a).collect();
    let near = args.chain(ptrs.into_iter().map(|a| (read::<usize>(a), format!("[{a:#x}]")))).filter(|&(b, _)| b <= at && at - b < 0x4000).max_by_key(|&(b, _)| b);
    near.map_or(format!("{at:#x}"), |(b, n)| format!("{n}+{:#x}", at - b))
}

#[derive(Default)]
struct Tally {
    natural: usize,
    forced: usize,
    wrong: [usize; 2],
    /// forced cases where only a NaN's sign or payload differs
    nan: usize,
    /// forced cases left out: the port allocated, freed or could not finish
    skipped: usize,
    /// the natural calls' different results (writes and returns), up to 10,000
    results: std::collections::BTreeSet<u64>,
    lines: Vec<String>,
    unported: BTreeMap<String, usize>,
}
static TALLY: Mutex<BTreeMap<usize, Tally>> = Mutex::new(BTreeMap::new());

struct Open {
    port: Port,
    ret: usize,
    g: Regs,
    case: Case,
}
thread_local!(static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) });
thread_local!(static FORCING: Cell<bool> = const { Cell::new(false) });

fn ports() -> impl Iterator<Item = &'static Port> {
    PORTS.iter().copied().flatten().chain(REFERENCE)
}

unsafe fn regs(context: usize) -> Regs {
    // CONTEXT: Rax to R15 in encoding order from +0x78, xmm0 from +0x1a0
    Regs { r: std::array::from_fn(|k| read(context + 0x78 + 8 * k)), x: std::array::from_fn(|k| read(context + 0x1a0 + 16 * k)), dll: crate::DLL_BASE.load(Ordering::Relaxed), acs: crate::ACS_BASE.load(Ordering::Relaxed) }
}

/// The floats and flags the port read, as CSP's memory holds them now.
unsafe fn inputs_of(c: &Case, g: &Regs) -> String {
    let reads = c.o.reads.borrow();
    let values = reads.iter().take(40).map(|(&at, k)| match k {
        Kind::F32 => format!("{}={:?}", name(c, g, at), read::<f32>(at)),
        Kind::F64 => format!("{}={:?}", name(c, g, at), read::<f64>(at)),
        Kind::U8 => format!("{}={}", name(c, g, at), read::<u8>(at)),
        Kind::U32 => format!("{}={:#x}", name(c, g, at), read::<u32>(at)),
        Kind::Ptr => String::new(),
    });
    values.filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" ")
}

fn record(port: &Port, step: usize, forced: bool, (bad, only_nan): (Vec<String>, bool), case: &Case) {
    let mut t = TALLY.lock().unwrap();
    let t = t.entry(port.rva).or_default();
    *(if forced { &mut t.forced } else { &mut t.natural }) += 1;
    if let (Err(why), true) = (&case.out, bad.len() == 1) {
        if why.starts_with("not checkable") {
            *t.unported.entry(why.clone()).or_default() += 1;
            return;
        }
    }
    if !forced && t.results.len() < 10_000 {
        let ret = case.out.as_ref().map_or(0, |r| r.xmm0.0 ^ r.rax.0);
        t.results.insert(case.o.words.iter().fold(ret, |h, (_, w)| (h ^ u64::from_le_bytes(w.0)).wrapping_mul(0x100_0000_01b3).rotate_left(23)));
    }
    if forced && only_nan && !bad.is_empty() {
        t.nan += 1;
    } else if !bad.is_empty() {
        t.wrong[forced as usize] += 1;
        if t.lines.len() < 12 {
            let shown = bad.iter().take(6).cloned().collect::<Vec<_>>().join("; ");
            t.lines.push(format!("  step {}{}: {shown}{}", step as isize, if forced { " forced" } else { "" }, if bad.len() > 6 { format!("; {} more", bad.len() - 6) } else { String::new() }));
        }
    }
}

pub unsafe fn hit(context: usize, at: usize, step: usize) {
    // a forced case's port may well panic: said in the report's count, not one by one
    static QUIET: std::sync::Once = std::sync::Once::new();
    QUIET.call_once(|| {
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |p| if !FORCING.try_with(Cell::get).unwrap_or(false) { hook(p) }));
    });
    if FORCING.get() {
        return;
    }
    PAGES.with(|p| p.borrow_mut().clear());
    let g = regs(context);
    // more than one at a tail call's return
    while let Some(o) = OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let k = o.iter().rposition(|o| if o.port.ends.is_empty() { o.ret == at && o.g.r[4] + 8 == g.r[4] } else { o.port.ends.contains(&at.wrapping_sub(g.dll)) && o.g.r[4] == g.r[4] })?;
        Some(o.remove(k))
    }) {
        let bad = differences(&o.case, &o.g, g.r[0] as u64, g.x[0]);
        record(&o.port, step, false, bad, &o.case);
    }
    let Some(port) = ports().find(|p| p.rva == g.rva(at)) else { return };
    // the port must run with CSP's rounding and denormal modes
    assert_eq!(read::<u32>(context + 0x34) & 0xffc0, crate::mxcsr() & 0xffc0, "CSP's MXCSR");
    let case = run(port, &g);
    force(port, &g, &case, step);
    let ret = read::<usize>(g.r[4]);
    if port.ends.is_empty() {
        crate::arm_return(ret, '@');
    } else {
        port.ends.iter().for_each(|&e| crate::arm_return(g.dll + e, '@'));
    }
    OPEN.with(|o| o.borrow_mut().push(Open { port: *port, ret, g, case }));
}

// in: the function, rcx rdx r8 r9, xmm0 to xmm3 (16 bytes each), 64 words of stack arguments from the
// home space on; out: rax, xmm0 over rcx and the first xmm
std::arch::global_asm!(
    ".globl q3_call",
    "q3_call:",
    "push rbx",
    "mov rbx, rcx",
    "sub rsp, 0x200",
    "xor eax, eax",
    "2: mov rdx, [rbx + rax + 0x70]",
    "mov [rsp + rax], rdx",
    "add rax, 8",
    "cmp rax, 0x200",
    "jb 2b",
    "mov rcx, [rbx + 8]",
    "mov rdx, [rbx + 0x10]",
    "mov r8, [rbx + 0x18]",
    "mov r9, [rbx + 0x20]",
    "movups xmm0, [rbx + 0x30]",
    "movups xmm1, [rbx + 0x40]",
    "movups xmm2, [rbx + 0x50]",
    "movups xmm3, [rbx + 0x60]",
    "call [rbx]",
    "mov [rbx + 8], rax",
    "movups [rbx + 0x30], xmm0",
    "add rsp, 0x200",
    "pop rbx",
    "ret",
);
extern "C" {
    fn q3_call(frame: *mut [u64; 78]);
}

/// The next number of a fixed sequence: the same forced cases every run.
fn random() -> u64 {
    thread_local!(static S: Cell<u64> = const { Cell::new(0x9e37_79b9_7f4a_7c15) });
    S.with(|s| {
        let mut x = s.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.set(x);
        x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16
    })
}

/// Another value for a float: the corners, its neighbours, another input's (two equal inputs).
fn other(v: f64, peer: f64) -> f64 {
    let u = (random() % 100_000) as f64 / 100_000.0;
    match random() % 20 {
        0 => 0.0,
        1 => -0.0,
        2 => 1.0,
        3 => -1.0,
        4 | 5 => -v,
        6..=8 => v * 2.0 * u,
        9 => v + u - 0.5,
        10 | 11 => u,
        12 => -u,
        13 => 100.0 * u,
        14 => 1e4 * (u - 0.5),
        15 | 16 => peer,
        17 => 1e-30,
        18 => 1e12 * (u - 0.5),
        _ => [f64::INFINITY, f64::NEG_INFINITY, f64::NAN][(random() % 3) as usize],
    }
}

/// 8 KB of floats between 0 and 2, for a pointer that was null.
fn made_up() -> usize {
    static BLOCK: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    BLOCK.get_or_init(|| (0..2048).map(|_| random() as u32 as f32 / 2_147_483_648.0).collect()).as_ptr() as usize
}

unsafe fn force(port: &Port, g: &Regs, natural: &Case, step: usize) {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let n = *N.get_or_init(|| std::env::var("CSP_ORACLE_FUZZ").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
    if n == 0 || !port.ends.is_empty() || natural.out.is_err() {
        return;
    }
    let mut inputs = natural.o.reads.borrow().clone();
    FORCING.set(true);
    for _ in 0..n {
        let targets: Vec<(usize, Kind)> = inputs.iter().filter(|(&at, k)| mapped(at, true) && match k {
            Kind::U32 => read::<u32>(at) < 4,
            Kind::Ptr => read::<usize>(at) == 0 || random().is_multiple_of(16),
            _ => true,
        }).map(|(&a, &k)| (a, k)).collect();
        let switches: Vec<(usize, Kind)> = targets.iter().copied().filter(|t| !matches!(t.1, Kind::F32 | Kind::F64)).collect();
        let mut g = *g;
        let mut saved: Vec<(usize, Vec<u8>)> = Vec::new();
        let keep = |at: usize, k: Kind| (at, std::slice::from_raw_parts(at as *const u8, k.size()).to_vec());
        let value = |(at, k): (usize, Kind)| match k {
            Kind::F32 => read::<f32>(at) as f64,
            Kind::F64 => read::<f64>(at),
            _ => read::<u8>(at) as f64,
        };
        if random().is_multiple_of(2) {
            // what the port does not read, scrambled where it looks like a float: CSP must not read it either
            let reads = |at: usize| (at - 7..at + 4).any(|a| inputs.contains_key(&a));
            for (&line, &(_, watched)) in &natural.before {
                for at in (0..64).step_by(4).filter(|i| watched >> i & 15 == 15).map(|i| line + i).filter(|&at| !(g.r[4].saturating_sub(0x10000)..g.r[4] + 0x68).contains(&at) && !reads(at)) {
                    let v = read::<f32>(at);
                    // half of a pointer may look like one
                    if (1e-4..1e6).contains(&v.abs()) && !mapped(read(at & !7), false) {
                        saved.push(keep(at, Kind::F32));
                        (at as *mut f32).write(v * 1.5 + 1.0);
                    }
                }
            }
        }
        if !targets.is_empty() {
            let some = 1 + random() as usize % [1, 3, 8, targets.len()][random() as usize % 4].min(targets.len());
            for _ in 0..some {
                // every other time no float: the curves' points would crowd out the flags, kinds and pointers
                let pick = || match switches.len() {
                    n if n > 0 && random().is_multiple_of(2) => switches[random() as usize % n],
                    _ => targets[random() as usize % targets.len()],
                };
                let (t, peer) = (pick(), value(pick()));
                // the pointer before this one (a vector's begin: an empty one), if the port read it
                let pointer = |at: usize| if inputs.get(&(at - 8)) == Some(&Kind::Ptr) { at - 8 } else { at };
                saved.push(keep(t.0, t.1));
                match t.1 {
                    Kind::F32 => (t.0 as *mut f32).write_unaligned(other(value(t), peer) as f32),
                    Kind::F64 => (t.0 as *mut f64).write_unaligned(other(value(t), peer)),
                    Kind::U32 => (t.0 as *mut u32).write_unaligned(random() as u32 % 4),
                    // none to an object of made-up floats; one to none, or a vector's end or begin 8 bytes off
                    Kind::Ptr => (t.0 as *mut usize).write_unaligned(match read::<usize>(t.0) {
                        0 => made_up() + 8 * (random() % 3) as usize,
                        v => [0, v.wrapping_sub(8), v.wrapping_add(8), read(pointer(t.0))][(random() % 4) as usize],
                    }),
                    _ => *(t.0 as *mut u8) ^= 1,
                }
            }
        }
        for k in 0..4 {
            if random().is_multiple_of(3) {
                g.x[k] = g.x[k] & !0xffff_ffff | (other(f32::from_bits(g.x[k] as u32) as f64, 0.5) as f32).to_bits() as u64;
            }
        }
        let case = run(port, &g);
        if case.out.is_ok() && case.o.reads.borrow().len() < 4096 {
            // words of live blocks only: what lies between them is the heap's own
            inputs.extend(case.o.reads.borrow().iter().map(|(&a, &k)| (a, k)).filter(|&(a, k)| window(a, g.r[4]).len() >= k.size()));
        }
        // blocks of its own the port freed again are a stand-in for CSP's stack
        if case.o.freed.iter().all(|f| f.0 >= OWN) && case.o.freed.len() == case.o.blocks.len() && case.out.is_ok() {
            let lines: Vec<(usize, [u8; 8])> = case.o.words.keys().filter(|&&at| mapped(at, true)).map(|&at| (at, read(at))).collect();
            let mut f = [0u64; 78];
            f[0] = (g.dll + port.rva) as u64;
            [1, 2, 8, 9].iter().enumerate().for_each(|(i, &k)| f[1 + i] = g.r[k] as u64);
            (0..4).for_each(|k| f[6 + 2 * k] = g.x[k]);
            (0..64).for_each(|k| f[14 + k] = read(g.r[4] + 8 + 8 * k));
            q3_call(&mut f);
            let mut bad = differences(&case, &g, f[1], f[6]);
            if !bad.0.is_empty() && !bad.1 {
                bad.0.truncate(3);
                bad.0.push(format!("inputs: xmm0 to 3 {:?} {}", [0, 1, 2, 3].map(|k| g.f(k)), inputs_of(&case, &g)));
            }
            record(port, step, true, bad, &case);
            let stack = g.r[4].saturating_sub(0x10000)..g.r[4] + 8;
            for (&line, (old, watched)) in &case.before {
                (0..64).filter(|&i| watched >> i & 1 != 0 && !stack.contains(&(line + i)) && read::<u8>(line + i) != old[i]).for_each(|i| *((line + i) as *mut u8) = old[i]);
            }
            lines.iter().for_each(|&(at, old)| (at as *mut [u8; 8]).write(old));
        } else {
            let mut t = TALLY.lock().unwrap();
            let t = t.entry(port.rva).or_default();
            t.skipped += 1;
            if let Err(why) = &case.out {
                if why.starts_with("not checkable") {
                    *t.unported.entry(format!("{why}, forced")).or_default() += 1;
                }
            }
        }
        for (at, old) in saved.iter().rev() {
            std::ptr::copy_nonoverlapping(old.as_ptr(), *at as *mut u8, old.len());
        }
    }
    FORCING.set(false);
}

pub fn finish() -> String {
    let mut out = String::new();
    let dll = crate::DLL_BASE.load(Ordering::Relaxed);
    let (armed, missed): (Vec<usize>, Vec<usize>) = {
        let b = crate::BREAKS.lock().unwrap();
        (b.iter().filter(|b| b.2 == '@').map(|b| b.0.wrapping_sub(dll)).collect(), b.iter().filter(|b| b.2 == '=').map(|b| b.0.wrapping_sub(dll)).collect())
    };
    let tally = TALLY.lock().unwrap();
    for rva in armed {
        match ports().find(|p| p.rva == rva) {
            Some(p) if !tally.contains_key(&rva) && crate::never_ran_at('@', &[rva]) => out.push_str(&format!("generic {} (+{rva:#x}): FAILED, armed and never ran\n", p.name)),
            _ => {}
        }
    }
    for (rva, t) in tally.iter() {
        let name = ports().find(|p| p.rva == *rva).map_or("?", |p| p.name);
        let locals = ports().any(|p| p.rva == *rva && !p.ends.is_empty());
        out.push_str(&format!("generic {name} (+{rva:#x}{}): {} calls, {} different results, {} differ; {} forced, {} differ ({} more in a NaN's bits), {} left out\n", if locals { ", a piece: its locals on the stack not compared" } else { "" }, t.natural, t.results.len(), t.wrong[0], t.forced, t.wrong[1], t.nan, t.skipped));
        t.unported.iter().for_each(|(why, n)| out.push_str(&format!("  {why} ({n} calls)\n")));
        t.lines.iter().for_each(|l| out.push_str(&format!("{l}\n")));
    }
    let hit = COVERED.load(Ordering::Relaxed);
    if hit + missed.len() > 0 {
        out.push_str(&format!("generic blocks: {hit} of {} reached; not reached: {}\n", hit + missed.len(), missed.iter().map(|a| format!("{a:#x}")).collect::<Vec<_>>().join(" ")));
    }
    out
}

static COVERED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A block's head, reached: its byte back, the break gone.
pub unsafe fn cover(context: usize, at: usize, original: u8) {
    COVERED.fetch_add(1, Ordering::Relaxed);
    crate::BREAKS.lock().unwrap().iter_mut().filter(|b| b.0 == at).for_each(|b| b.2 = '-');
    crate::set_byte(at, original);
    *((context + 0xf8) as *mut usize) = at;
}

// ---- three pieces csp_oracle proved by hand before (kinds T and Z), run through the checker --------

fn broken() -> u32 {
    std::env::var("CSP_ORACLE_BROKEN").ok().and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// The compound's block of an extension, and 4 times the Tyre's axle.
fn compound(m: &dyn Ram, ext: usize, tyre: usize) -> (usize, usize) {
    (m.ptr(m.ptr(ext + 0x210) + 0x20), 4 * (m.i32(tyre + 0x628) / 2) as usize)
}

const REFERENCE: &[Port] = &[
    // an output pointer and stack arguments
    Port { rva: 0x68_fc60, name: "lut_pair", ends: &[], run: |m, g| {
        let (out, ext, t) = (g.arg(m, 0), g.arg(m, 1), g.arg(m, 2));
        let (c, a) = compound(m, ext, t);
        let v = sctm::lut_pair(&ram::pairs(m, c + 24 * 0x23 + 6 * a), m.f32(t + 0x2ec), m.f32(g.stack(5)), m.f32(g.stack(6)), m.f32(t + 0x348), m.f32(t + 0xa4));
        m.put_f32(out, if broken() == 1 { v[0] * 1.000_001 } else { v[0] });
        m.put_f32(out + 4, v[1]);
        Ok(Ret::ptr(out))
    } },
    // a float result, five stack arguments
    Port { rva: 0x68_f390, name: "shape", ends: &[], run: |m, g| {
        let (c, a) = compound(m, g.arg(m, 0), g.arg(m, 1));
        let i = sctm::ShapeIn { x5: m.f32(g.stack(4)), s: m.f32(g.stack(5)), k8: m.f32(g.stack(7)), second: m.u8(g.stack(8)) != 0, in24: m.f32(g.arg(m, 2) + 0x24), c: [0x1d0, 0x1d8, 0x1e0, 0x1e8, 0x1f0, 0x1f8, 0x200].map(|o| m.f32(c + o + a)) };
        Ok(Ret::f32(if broken() == 3 { f32::from_bits(sctm::shape(&i).to_bits() + 1) } else { sctm::shape(&i) }))
    } },
    // a piece inside the tyre step that writes the Tyre and the extended object
    Port { rva: 0x6a_0893, name: "rate", ends: &[0x6a_0cd7], run: |m, g| {
        let (t, e, rsp) = (g.r[15], g.r[12], g.r[4]);
        let dt = m.f32(rsp + 0x60);
        let (input, index) = rustyac_physics::csp::tyre_rate::read_in(&Reader(m), t, e, dt);
        let port = crate::rate::PORT.lock().unwrap();
        let (extended, compounds) = port.as_ref().expect("the loader's port (CSP_ORACLE_EXT)");
        let out = rustyac_physics::csp::tyre_rate::rate(&compounds[index], extended, &input);
        let obj = m.ptr(e + 0x210);
        for (name, at, v) in rustyac_physics::csp::tyre_rate::writes(t, obj, input.wheel, &out) {
            if !(broken() == 2 && name == "t+0x250") {
                m.put_f32(at, v);
            }
        }
        Ok(Ret::default())
    } },
];

/// `&dyn Ram` for the readers written against `impl Mem`.
struct Reader<'a>(&'a dyn Ram);
impl Mem for Reader<'_> {
    fn bytes(&self, at: usize, out: &mut [u8]) {
        self.0.bytes(at, out)
    }
    fn u32(&self, at: usize) -> u32 {
        self.0.u32(at)
    }
    fn f32(&self, at: usize) -> f32 {
        self.0.f32(at)
    }
    fn u64(&self, at: usize) -> u64 {
        self.0.u64(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_and_blocks() {
        let mut live = [1u64, 2, 3, 0];
        let at = live.as_mut_ptr() as usize;
        let mut o = Overlay::default();
        // one byte of the word the port wrote, three of CSP's; nothing written through
        o.put(at + 3, &[0xff]);
        assert_eq!((o.u32(at), live[0]), (0xff00_0001, 1));
        // a word it wrote part of is no input
        o.f32(at + 8);
        assert_eq!(o.reads.borrow().iter().map(|(a, k)| (*a - at, *k)).collect::<Vec<_>>(), [(8, Kind::F32)]);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| o.u32(OWN))).is_err());
        // a block of the port's found through its pointer, its bytes against CSP's block
        let mut o = Overlay::default();
        let b = o.new_block(16);
        o.put_ptr(b, 7);
        o.put_ptr(b + 8, 9);
        o.put_ptr(at + 24, b);
        let mut csp = [7u64, 9];
        let c = Case { piece: false, o, out: Ok(Ret::default()), before: BTreeMap::new() };
        live[3] = csp.as_ptr() as u64;
        let check = || unsafe { differences(&c, &Regs::default(), 0, 0).0.len() };
        assert_eq!(std::hint::black_box(&live).len() + check(), 4);
        csp[1] = 8;
        assert_eq!(std::hint::black_box(&csp).len() + check(), 3);
    }
}
