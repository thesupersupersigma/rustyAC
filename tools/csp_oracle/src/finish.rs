// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 24: break kind `J` on the record tyre step's end, G7 part 1 (+0x6a511d to +0x6a582b,
//! `csp::tyre_finish`). At +0x6a511d the oracle reads the Tyre and the early inputs; each call G7 makes to
//! code the port takes as given is caught at its call site (the Tyre before) and its return (the Tyre
//! after, or the value); at +0x6a582b the port runs on the start's Tyre with those answers, and every
//! Tyre field, the record's two values and the debug data's are compared bit for bit, and the Tyre at
//! each call too. CSP_ORACLE_FINISH=1 forces, step by step in turn, what a lap may not reach (see
//! `force`); what it changes is put back at the end. Resume 25: part 2 (+0x6a582b to +0x6a5bda,
//! `csp::tyre_finish::torque`) the same way: `torque_start`, `torque_call`, `torque_end`.

use crate::read;
use rustyac_physics::csp::tyre_finish::{finish, torque, Calls, FinishIn, Holder, TorqueCalls, TorqueIn, Wheel};
use std::collections::VecDeque;
use std::sync::Mutex;

trait Bits {
    fn b(self) -> u64;
}
impl Bits for f32 {
    fn b(self) -> u64 {
        self.to_bits() as u64
    }
}
impl Bits for i32 {
    fn b(self) -> u64 {
        self as u32 as u64
    }
}
impl Bits for usize {
    fn b(self) -> u64 {
        self as u64
    }
}
impl Bits for u8 {
    fn b(self) -> u64 {
        self as u64
    }
}
macro_rules! fields {
    ($($f:ident: $o:literal),*) => {
        unsafe fn wheel(t: usize) -> Wheel {
            Wheel { $($f: read(t + $o)),* }
        }
        fn wbits(w: &Wheel) -> Vec<u64> {
            vec![$(w.$f.b()),*]
        }
    };
}
fields!(t0: 0x0, t4: 0x4, t8: 0x8, t10: 0x10, t1c: 0x1c, t20: 0x20, t44: 0x44, t58: 0x58, t7c: 0x7c, t2f4: 0x2f4, t2fc: 0x2fc, t304: 0x304, t30c: 0x30c, t310: 0x310, t32c: 0x32c, t334: 0x334, t338: 0x338, t33c: 0x33c, t340: 0x340, t344: 0x344, t348: 0x348, t41c: 0x41c, t448: 0x448, t45c: 0x45c, t53c: 0x53c, t564: 0x564, t5a1: 0x5a1, t5b0: 0x5b0, t60c: 0x60c, t614: 0x614, t628: 0x628, t67c: 0x67c, t680: 0x680, t684: 0x684, t854: 0x854, t3a0: 0x3a0);

/// A call the port takes as given: its id, the Tyre before and after, the value returned, its point
struct Event {
    id: char,
    before: Option<Wheel>,
    after: Option<Wheel>,
    val: f32,
    arg: [u32; 2],
}

struct Open {
    tyre: usize,
    rbp: usize,
    ext: usize,
    rec: usize,
    dll: usize,
    forced: usize,
    w0: Wheel,
    /// csp::tyre_finish::with_mem at the start (the torque and the car's fields are read there)
    input: FinishIn,
    regs_ok: bool,
    events: Vec<Event>,
    saved: Vec<(usize, Vec<u8>)>,
}
static OPEN: Mutex<Vec<(u32, Open)>> = Mutex::new(Vec::new());
const BRANCHES: [&str; 26] = [
    "brakes limit", "limit stops the wheel", "plain brake", "brake sign -1", "torque not finite", "driven", "driven lock test", "+0x53c torque", "+0x53c to FLT_MIN", "+0x53c to 0", "non-driven", "locked", "unlocked by the test", "cosmic", "speed override", "slip factor scaled", "volume none", "volume const", "volume curve", "pressure override", "debug", "no debug", "+0x20 copied", "+0x20 kept", "forced", "wheel 0",
];
struct Tally {
    checks: usize,
    wrong: usize,
    hits: [usize; 26],
    lines: Vec<String>,
}
static TALLY: Mutex<Tally> = Mutex::new(Tally { checks: 0, wrong: 0, hits: [0; 26], lines: Vec::new() });
/// Resume 36: the inputs the driver reads once at a piece's start (unforced steps): checks, and per
/// name how often its value at the end differs from the start's (finish: CSP reads e+0x308,
/// [car+0x138]+0x100, o+0x2b0 / +0x6b0, o+0x238, [o+0x20]+0x188 / +0x190 and e+0xb0 late in the piece;
/// car+0x3d94 / +0x3e28 after five calls; torque: car+0x3e34 after the hub calls)
static MOVED: Mutex<(usize, Vec<(&str, usize)>)> = Mutex::new((0, Vec::new()));
fn moved(pairs: &[(&'static str, bool)]) {
    let mut m = MOVED.lock().unwrap();
    m.0 += 1;
    for &(n, same) in pairs {
        match m.1.iter_mut().find(|x| x.0 == n) {
            Some(x) => x.1 += !same as usize,
            None => m.1.push((n, !same as usize)),
        }
    }
}
/// a fake constant holder for force 10: {null curve, 1.25}
static FAKE: [u64; 2] = [0, 0x3fa0_0000];

unsafe fn put(saved: &mut Vec<(usize, Vec<u8>)>, at: usize, v: &[u8]) {
    saved.push((at, std::slice::from_raw_parts(at as *const u8, v.len()).to_vec()));
    std::ptr::copy_nonoverlapping(v.as_ptr(), at as *mut u8, v.len());
}
fn with<R>(thread: u32, f: impl FnOnce(&mut Open) -> R) -> Option<R> {
    let mut v = OPEN.lock().unwrap();
    v.iter_mut().rev().find(|(t, _)| *t == thread).map(|(_, o)| f(o))
}

/// CSP_ORACLE_FINISH=1: step % 12 picks what is forced: 1 brakes limit off (+0x2803206 = 0), 2 a big brake
/// (t+0 = 5000), 3 the torque not finite (t+0x32c = inf), 4 driven flipped (t+0x5a1), 5 t+0x53c = 5 (every other time with the car's
/// +0x3d94 above its +0x3e28), 6 its NaN,
/// 7 locked (t+0x30c = 1), 8 no debug (ext+0xb0 = 1 at +0x6a5644), 9 the record's +0x238 = 1 (8 and 9 at +0x6a5644,
/// after the thermal model, which reads them), 10 the volume holder a constant, 11 no volume holder (at +0x6a549d),
/// 12 the tyre tester (ext+0x308, a car with tyre_tester.ini) on (+8 = 1; no ini sets it), with +0x398, +0x39a,
/// +0x39c or none of them set in turn
fn force(step: usize) -> usize {
    if std::env::var_os("CSP_ORACLE_FINISH").is_some() { step % 13 } else { 0 }
}

pub unsafe fn start(context: usize, dll: usize, step: usize, thread: u32) {
    let (tyre, rbp, ext, rsp) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xa0), read::<usize>(context + 0xd8), read::<usize>(context + 0x98));
    let rec = read::<usize>(ext + 0x210);
    let w = read::<i32>(tyre + 0x628) as usize;
    let car = read::<usize>(tyre + 0x640);
    let forced = force(step);
    let mut saved = Vec::new();
    match forced {
        1 => put(&mut saved, dll + 0x280_3206, &[0]),
        2 => put(&mut saved, tyre, &5000f32.to_le_bytes()),
        3 => put(&mut saved, tyre + 0x32c, &f32::INFINITY.to_le_bytes()),
        4 => put(&mut saved, tyre + 0x5a1, &[(read::<u8>(tyre + 0x5a1) == 0) as u8]),
        5 => {
            put(&mut saved, tyre + 0x53c, &5f32.to_le_bytes());
            // every other time the car's +0x3d94 above +0x3e28: the torque's reset to 0
            if step / 12 % 2 == 1 {
                put(&mut saved, car + 0x3d94, &(read::<i32>(car + 0x3e28) + 1).to_le_bytes());
            }
        }
        6 => put(&mut saved, tyre + 0x53c, &f32::NAN.to_le_bytes()),
        7 => put(&mut saved, tyre + 0x30c, &[1]),
        12 => {
            // the extension maker makes it only when +0x27f9497 is set ("Initializing offline race", which the
            // oracle does not run): CSP's own maker, called once as +0x7ecab7 calls it; null without tyre_tester.ini
            if read::<usize>(ext + 0x308) == 0 {
                let make: extern "C" fn(usize, usize) -> usize = std::mem::transmute(dll + 0x45_f0f0);
                *((ext + 0x308) as *mut usize) = make(ext, ext + 0x28);
            }
            let e308 = read::<usize>(ext + 0x308);
            if e308 != 0 {
                put(&mut saved, e308 + 8, &[1]);
                for (k, at) in [0x398, 0x39a, 0x39c].into_iter().enumerate() {
                    put(&mut saved, e308 + at, &[(step / 13 % 4 == k) as u8]);
                }
            }
        }
        _ => {}
    }
    // bl: the wheel's suspension is a cosmic one (type 5) with its +0x78 object's first byte set
    let susp = read::<usize>(read::<usize>(car + 0x2c88) + 8 * w);
    let cosmic = read::<u8>(susp + 0x36) == 5 && {
        let cast: extern "C" fn(usize, i32, usize, usize, i32) -> usize = std::mem::transmute(dll + 0x1d9_3344);
        let c = cast(susp, 0, dll + 0x276_7270, dll + 0x276_7298, 0);
        read::<u8>(read::<usize>(c + 0x78)) != 0
    };
    // xmm11 |x| mask, xmm12 1, xmm13 -1, xmm14 0, xmm15 sign mask
    let x = |n: usize| read::<u32>(context + 0x1a0 + 16 * n);
    let regs_ok = [x(11), x(12), x(13), x(14), x(15)] == [0x7fff_ffff, 0x3f80_0000, 0xbf80_0000, 0, 0x8000_0000];
    let o = Open {
        tyre,
        rbp,
        ext,
        rec,
        dll,
        forced,
        w0: wheel(tyre),
        input: rustyac_physics::csp::tyre_finish::with_mem(&crate::Process, tyre, ext, FinishIn { cosmic, brakes_limit: read::<u8>(dll + 0x280_3206) != 0, dt: read(rsp + 0x60), ..FinishIn::default() }),
        regs_ok,
        events: Vec::new(),
        saved,
    };
    OPEN.lock().unwrap().push((thread, o));
}

/// A call site (the Tyre before) or a return (the Tyre after, xmm0)
pub unsafe fn call(context: usize, at: usize, thread: u32) {
    with(thread, |o| {
        let (id, ret) = match at {
            0x6a_5365 => ('C', false),
            0x6a_536a => ('C', true),
            0x6a_53cd | 0x6a_53f2 | 0x6a_5417 => ('O', true),
            0x6a_5429 => ('R', false),
            0x6a_542f => ('R', true),
            0x6a_5470 => ('T', false),
            0x6a_5475 => ('T', true),
            0x6a_547e => ('H', false),
            0x6a_5483 => ('H', true),
            0x6a_549d => ('A', true),
            0x6a_5568 => ('V', false),
            0x6a_556d => ('V', true),
            0x6a_55f9 => ('P', true),
            0x6a_5626 => ('G', false),
            0x6a_562c => ('G', true),
            0x6a_563e => ('F', false),
            _ => ('F', true),
        };
        // +0x69e640 is the port's own unless the wheel is cosmic
        if id == 'C' && !o.input.cosmic {
            return;
        }
        // force 8 waits for the cmp at +0x6a5644: the thermal model before it reads the debug object ext+0xb0 gates
        if at == 0x6a_5644 && o.forced == 8 {
            put(&mut o.saved, o.ext + 0xb0, &1i32.to_le_bytes());
        }
        if at == 0x6a_5644 && o.forced == 9 {
            put(&mut o.saved, o.rec + 0x238, &1i32.to_le_bytes());
        }
        // 10 and 11 after the air's pressure, before the holder is read
        if at == 0x6a_549d && matches!(o.forced, 10 | 11) {
            let slot = read::<usize>(o.rec + 0x20) + 0x190 + 8 * (o.w0.t628 / 2) as usize;
            let v = if o.forced == 10 { FAKE.as_ptr() as usize } else { 0 };
            put(&mut o.saved, slot, &v.to_le_bytes());
        }
        let now = wheel(o.tyre);
        if !ret {
            // the volume curve's point (rdx: rbp+0x210)
            let rdx = read::<usize>(context + 0x88);
            let arg = if id == 'V' { [read(rdx), read(rdx + 4)] } else { [0; 2] };
            o.events.push(Event { id, before: Some(now), after: None, val: 0.0, arg });
        } else {
            let val = read::<f32>(context + 0x1a0);
            match o.events.last_mut() {
                Some(e) if e.id == id && e.after.is_none() && e.before.is_some() => {
                    e.after = Some(now);
                    e.val = val;
                }
                // a call's return that is also a jump's target (+0x6a542f from the driven wheel, +0x6a5417 after the
                // other two curves): no call was made
                _ if matches!(id, 'C' | 'R' | 'T' | 'H' | 'V' | 'G' | 'F') => {}
                Some(e) if at == 0x6a_5417 && e.id == 'O' => {}
                _ => o.events.push(Event { id, before: None, after: Some(now), val, arg: [0; 2] }),
            }
        }
    });
}

pub unsafe fn end(context: usize, step: usize, thread: u32) {
    let _ = context;
    let o = {
        let mut v = OPEN.lock().unwrap();
        let Some(k) = v.iter().rposition(|(t, _)| *t == thread) else { return };
        v.remove(k).1
    };
    let (tyre, rbp, ext, rec, dll) = (o.tyre, o.rbp, o.ext, o.rec, o.dll);
    let w = o.w0.t628 as usize;
    let axle = (o.w0.t628 / 2) as usize;
    // the rest read at the end: forced 10 / 11 change the holder after the start
    if o.forced == 0 {
        let (a, b) = (o.input, rustyac_physics::csp::tyre_finish::with_mem(&crate::Process, tyre, ext, o.input));
        moved(&[
            ("car+0x3d94", a.car_3d94 == b.car_3d94),
            ("car+0x3e28", a.car_3e28 == b.car_3e28),
            ("e+0x308", a.over == b.over),
            ("air temperature", a.air_temp.to_bits() == b.air_temp.to_bits()),
            ("o+0x6b0/+0x2b0", a.curve_at.map(f32::to_bits) == b.curve_at.map(f32::to_bits)),
            ("o+0x238", a.r238 == b.r238),
            ("[o+0x20]+0x188", a.k.to_bits() == b.k.to_bits()),
            ("[o+0x20]+0x190", a.holder == b.holder),
            ("e+0xb0", a.debug == b.debug),
        ]);
    }
    let i = FinishIn {
        torque: o.input.torque,
        car_3d94: o.input.car_3d94,
        car_3e28: o.input.car_3e28,
        locals: [0x298, 0x29c, 0x2b0, 0x2c8, 0x280, 0x284, 0x100].map(|k| read(rbp + k)),
        ..rustyac_physics::csp::tyre_finish::with_mem(&crate::Process, tyre, ext, o.input)
    };
    // the port, each call answered from CSP's events in order
    let events = std::cell::RefCell::new(o.events.into_iter().collect::<VecDeque<_>>());
    let bad = std::cell::RefCell::new(Vec::<String>::new());
    let take = |id: char, t: Option<&mut Wheel>| -> (f32, [u32; 2]) {
        let e = events.borrow_mut().pop_front();
        match e {
            Some(e) if e.id == id => {
                if let (Some(t), Some(b)) = (t, e.before) {
                    if wbits(t) != wbits(&b) {
                        bad.borrow_mut().push(format!("before {id}: csp {b:?} port {t:?}"));
                    }
                    if let Some(a) = e.after {
                        *t = a;
                    }
                }
                (e.val, e.arg)
            }
            e => {
                bad.borrow_mut().push(format!("call {id}: csp's next is {:?}", e.map(|e| e.id)));
                (f32::NAN, [0; 2])
            }
        }
    };
    let mut t = o.w0;
    let by_tyre = |id: char| move |t: &mut Wheel| { take(id, Some(t)); };
    let (mut cs, mut ro, mut ta, mut th, mut gr, mut fl) = (by_tyre('C'), by_tyre('R'), by_tyre('T'), by_tyre('H'), by_tyre('G'), by_tyre('F'));
    let volume_seen = std::cell::Cell::new(false);
    let out = finish(
        &mut t,
        &i,
        Calls {
            cosmic_speed: &mut cs,
            override_curve: &|_, _| take('O', None).0,
            rotation: &mut ro,
            tail: &mut ta,
            thermal: &mut th,
            air: &mut || take('A', None).0,
            volume: &|p| {
                volume_seen.set(true);
                let (v, arg) = take('V', None);
                if arg != p.map(f32::to_bits) {
                    bad.borrow_mut().push(format!("volume's point: csp {arg:x?} port {p:?}"));
                }
                v
            },
            override_pressure: &|_| take('P', None).0,
            grain: &mut gr,
            flat_spot: &mut fl,
        },
    );
    if let Some(e) = events.borrow().front() {
        bad.borrow_mut().push(format!("csp made a call the port did not: {}", e.id));
    }
    let debug = std::mem::transmute::<usize, extern "C" fn() -> usize>(dll + 0x72_d200)();
    let mut want = wbits(&t);
    want.extend([0, out.brake.to_bits() as u64, out.slip_deg.to_bits() as u64, o.regs_ok as u64]);
    let mut got = wbits(&wheel(tyre));
    got.extend([read::<u32>(rec + 0x2270 + 4 * w) as u64, read::<u32>(rec + 0x2120 + 4 * w) as u64, read::<u32>(debug + 0x194 + 4 * w) as u64, 1]);
    if let Some(d) = out.debug {
        want.extend(d.map(|v| v.to_bits() as u64));
        got.extend([read::<u32>(debug + 0x174 + 4 * axle), read(debug + 0x17c + 4 * axle), read(debug + 0x2460 + 4 * w)].map(|v| v as u64));
    }
    let w0 = o.w0;
    let lock_test = w0.t30c != 0;
    let hits = [
        i.brakes_limit && !i.cosmic,
        i.brakes_limit && !i.cosmic && out.brake != (w0.t41c * w0.t0 + w0.t4).abs(),
        !(i.brakes_limit && !i.cosmic),
        !(i.brakes_limit && !i.cosmic) && 0.0 > w0.t2fc,
        o.forced == 3,
        w0.t5a1 != 0,
        w0.t5a1 != 0 && lock_test,
        w0.t5a1 != 0 && !(w0.t53c == 0.0 || w0.t53c.is_nan()),
        w0.t5a1 != 0 && !(w0.t53c == 0.0 || w0.t53c.is_nan()) && !(i.car_3d94 > i.car_3e28),
        w0.t5a1 != 0 && !(w0.t53c == 0.0 || w0.t53c.is_nan()) && i.car_3d94 > i.car_3e28,
        w0.t5a1 == 0,
        lock_test,
        lock_test && t.t30c == 0,
        i.cosmic,
        i.over.is_some(),
        t.t614 < 10.0,
        i.holder == Holder::None,
        matches!(i.holder, Holder::Const(_)),
        volume_seen.get(),
        i.over.is_some(),
        i.debug,
        !i.debug,
        i.r238 < 1,
        i.r238 >= 1,
        o.forced != 0,
        w == 0,
    ];
    for (at, v) in o.saved.iter().rev() {
        std::ptr::copy_nonoverlapping(v.as_ptr(), *at as *mut u8, v.len());
    }
    let bad = bad.into_inner();
    let mut tl = TALLY.lock().unwrap();
    tl.checks += 1;
    for (k, h) in hits.into_iter().enumerate() {
        tl.hits[k] += h as usize;
    }
    if want != got || !bad.is_empty() {
        tl.wrong += 1;
        if tl.lines.len() < 20 {
            let diff: Vec<String> = want.iter().zip(&got).enumerate().filter(|(_, (a, b))| a != b).map(|(k, (a, b))| format!("#{k} csp {b:x} port {a:x}")).collect();
            tl.lines.push(format!("  step {step}: wheel {w} forced {} {} {bad:?} start {w0:?}", o.forced, diff.join(", ")));
        }
    }
}

pub fn finish_report() -> String {
    let t = TALLY.lock().unwrap();
    if t.checks == 0 {
        return if crate::never_ran('J') { "tyre finish (+0x6a511d): FAILED, armed and never ran\n".to_string() } else { String::new() };
    }
    let mut s = format!("tyre finish (+0x6a511d): {} calls, {} differ from the port's csp::tyre_finish\n", t.checks, t.wrong);
    let ran: Vec<String> = BRANCHES.iter().zip(t.hits).map(|(n, h)| format!("{n} {h}")).collect();
    s.push_str(&format!("  branches: {}\n", ran.join(", ")));
    t.lines.iter().for_each(|l| s.push_str(&format!("{l}\n")));
    let m = MOVED.lock().unwrap();
    let names: Vec<String> = m.1.iter().map(|(n, k)| format!("{n} {k}")).collect();
    s.push_str(&format!("  inputs read at the start, changed by the end (unforced, {} pieces): {}\n", m.0, names.join(", ")));
    s
}

/// Part 2's open call: its inputs, the Tyre at the start, what each call gave (id, four words)
struct TOpen {
    tyre: usize,
    ext: usize,
    dll: usize,
    i: TorqueIn,
    w0: Wheel,
    forced: usize,
    events: Vec<(char, [u32; 4])>,
    saved: Vec<(usize, Vec<u8>)>,
}
static TOPEN: Mutex<Vec<(u32, TOpen)>> = Mutex::new(Vec::new());
const TBRANCHES: [&str; 12] = ["no car", "held", "type 1/3", "plain", "cosmic bodies", "cosmic split", "cosmic whole", "cosmic wheel 0", "debug", "no debug", "front", "forced"];
static TTALLY: Mutex<Tally> = Mutex::new(Tally { checks: 0, wrong: 0, hits: [0; 26], lines: Vec::new() });

/// CSP_ORACLE_FINISH=1 for part 2: step % 5 = 1 r13 a fake object (t+0x3a0 put back after), 2 no debug
/// (ext+0xb0 = 1), 3 the extension's +0x1c0 a fake split {+0x70 0.6, +0x74 30} (a cosmic car), 4 the
/// suspension's +0x36 type 1 or 3 made 0 (no car met another: every acs suspension has the slots used)
pub unsafe fn torque_start(context: usize, dll: usize, step: usize, thread: u32) {
    let (tyre, ext) = (read::<usize>(context + 0xf0), read::<usize>(context + 0xd8));
    let forced = if std::env::var_os("CSP_ORACLE_FINISH").is_some() { step % 5 } else { 0 };
    let mut saved = Vec::new();
    match forced {
        1 => {
            put(&mut saved, tyre + 0x3a0, &read::<usize>(tyre + 0x3a0).to_le_bytes());
            *((context + 0xe0) as *mut usize) = FAKE.as_ptr() as usize;
        }
        2 if ext != 0 => put(&mut saved, ext + 0xb0, &1i32.to_le_bytes()),
        3 if ext != 0 => put(&mut saved, ext + 0x1c0, &(SPLIT.as_ptr() as usize).to_le_bytes()),
        _ => {}
    }
    let car = read::<usize>(tyre + 0x640);
    let w = read::<i32>(tyre + 0x628) as usize;
    let has_car = car != 0 && ext != 0;
    let susp = if has_car { read::<usize>(read::<usize>(car + 0x2c88) + 8 * w) } else { 0 };
    if forced == 4 && has_car && matches!(read::<u8>(susp + 0x36), 1 | 3) {
        put(&mut saved, susp + 0x36, &[0]);
    }
    let kind = if has_car { read::<u8>(susp + 0x36) } else { 0 };
    let wheel_bodies = kind == 5 && {
        let cast: extern "C" fn(usize, i32, usize, usize, i32) -> usize = std::mem::transmute(dll + 0x1d9_3344);
        read::<u8>(read::<usize>(cast(susp, 0, dll + 0x276_7270, dll + 0x276_7298, 0) + 0x78)) != 0
    };
    let e1c0 = if ext != 0 { read::<usize>(ext + 0x1c0) } else { 0 };
    let i = TorqueIn {
        has_car,
        held: read(context + 0xe0),
        kind,
        wheel_bodies,
        split: (e1c0 != 0).then(|| [read(e1c0 + 0x70), read(e1c0 + 0x74)]),
        car_3e34: if car != 0 { read(car + 0x3e34) } else { 0.0 },
        debug: ext != 0 && read::<i32>(ext + 0xb0) == 0,
    };
    TOPEN.lock().unwrap().push((thread, TOpen { tyre, ext, dll, i, w0: wheel(tyre), forced, events: Vec::new(), saved }));
}
/// a split object for force 3: +0x70 0.6, +0x74 30 (the rest zero)
static SPLIT: [u32; 32] = {
    let mut a = [0u32; 32];
    a[0x70 / 4] = 0x3f19_999a;
    a[0x74 / 4] = 0x41f0_0000;
    a
};

/// A call's answer (at its return) or argument (at the call: rdx)
pub unsafe fn torque_call(context: usize, at: usize, thread: u32) {
    let mut v = TOPEN.lock().unwrap();
    let Some((_, o)) = v.iter_mut().rev().find(|(t, _)| *t == thread) else { return };
    let rbp = read::<usize>(context + 0xa0);
    let vec = |p: usize| [read::<u32>(p), read(p + 4), read(p + 8), 0];
    let e = match at {
        0x6a_58b8 => ('a', vec(rbp - 0x30)),
        0x6a_58c8 => ('m', vec(rbp + 0x6b0)),
        0x6a_58d5 => ('w', vec(rbp - 0x50)),
        0x6a_59a9 | 0x6a_5a4e | 0x6a_5a9a => ('p', vec(read(context + 0x88))),
        0x6a_5a89 => ('s', vec(read(context + 0x88))),
        0x6a_5ad7 => ('h', vec(rbp + 0x220)),
        0x6a_5b1f => ('g', vec(rbp + 0x210)),
        0x6a_5bab => ('t', vec(read(context + 0x78))),
        _ => return,
    };
    o.events.push(e);
}

pub unsafe fn torque_end(context: usize, step: usize, thread: u32) {
    let _ = context;
    let o = {
        let mut v = TOPEN.lock().unwrap();
        let Some(k) = v.iter().rposition(|(t, _)| *t == thread) else { return };
        v.remove(k).1
    };
    if o.forced == 0 {
        let car = read::<usize>(o.tyre + 0x640);
        moved(&[("car+0x3e34", car == 0 || read::<u32>(car + 0x3e34) == o.i.car_3e34.to_bits())]);
    }
    let events = std::cell::RefCell::new(o.events.iter().copied().collect::<VecDeque<_>>());
    let bad = std::cell::RefCell::new(Vec::<String>::new());
    let take = |id: char| -> [f32; 4] {
        match events.borrow_mut().pop_front() {
            Some((e, v)) if e == id => v.map(f32::from_bits),
            e => {
                bad.borrow_mut().push(format!("call {id}: csp's next is {:?}", e.map(|e| e.0)));
                [f32::NAN; 4]
            }
        }
    };
    let three = |v: [f32; 4]| [v[0], v[1], v[2]];
    let check = |id: char, a: [f32; 3]| {
        let c = three(take(id));
        if c.map(f32::to_bits) != a.map(f32::to_bits) {
            bad.borrow_mut().push(format!("{id}'s argument: csp {c:?} port {a:?}"));
        }
    };
    let mut t = o.w0;
    let out = torque(
        &mut t,
        &o.i,
        TorqueCalls {
            axis: &mut || three(take('a')),
            matrix: &mut || three(take('m')),
            angular: &mut || three(take('w')),
            apply: &mut |a| check('p', a),
            split: &mut |a| check('s', a),
            hub: &mut || take('h')[0],
            angles: &mut || {
                let v = take('g');
                [v[0], v[1]]
            },
            travel: &mut || take('t')[0],
        },
    );
    if let Some(e) = events.borrow().front() {
        bad.borrow_mut().push(format!("csp made a call the port did not: {}", e.0));
    }
    let (tyre, ext) = (o.tyre, o.ext);
    let w = o.w0.t628 as usize;
    let mut want = wbits(&t);
    let mut got = wbits(&wheel(tyre));
    if let Some(v) = out.torque {
        want.extend(v.map(|x| x.to_bits() as u64));
        got.extend([0, 4, 8].map(|k| read::<u32>(ext + 0x498 + 12 * w + k) as u64));
    }
    if let Some(v) = out.cosmic {
        let e320 = read::<usize>(ext + 0x320);
        want.extend(v.map(|x| x.to_bits() as u64));
        got.extend([0xe48, 0xf44, 0xf48].map(|k| read::<u32>(e320 + k) as u64));
    }
    let debug = std::mem::transmute::<usize, extern "C" fn() -> usize>(o.dll + 0x72_d200)();
    for (v, at) in [(out.debug_dot, 0x184), (out.debug_travel, 0x22d0)] {
        if let Some(v) = v {
            want.push(v.to_bits() as u64);
            got.push(read::<u32>(debug + at + 4 * w) as u64);
        }
    }
    let i = &o.i;
    let runs = i.has_car && i.held == 0;
    let hits = [
        !i.has_car,
        i.has_car && i.held != 0,
        runs && matches!(i.kind, 1 | 3),
        runs && !matches!(i.kind, 1 | 3 | 5),
        runs && i.kind == 5 && i.wheel_bodies,
        runs && i.kind == 5 && !i.wheel_bodies && w < 2 && i.split.is_some(),
        runs && i.kind == 5 && !i.wheel_bodies && !(w < 2 && i.split.is_some()),
        out.cosmic.is_some(),
        out.debug_travel.is_some(),
        runs && !i.debug,
        runs && w < 2 && !matches!(i.kind, 1 | 3 | 5),
        o.forced != 0,
    ];
    for (at, v) in o.saved.iter().rev() {
        std::ptr::copy_nonoverlapping(v.as_ptr(), *at as *mut u8, v.len());
    }
    // Task C5l Resume 26: CSP_ORACLE_NAN=1 prints the inputs of calls whose CSP answer has a NaN (the unit test's)
    if std::env::var_os("CSP_ORACLE_NAN").is_some() && got.iter().any(|&g| f32::from_bits(g as u32).is_nan()) && TTALLY.lock().unwrap().lines.len() < 20 {
        let ev: Vec<String> = o.events.iter().map(|(c, v)| format!("{c}{v:x?}")).collect();
        println!("torque nan: wheel {w} t2fc {:x} t1c {:x} {:?} split {:x?} car_3e34 {:x} calls {} csp {got:x?}", o.w0.t2fc.to_bits(), o.w0.t1c.to_bits(), (i.kind, i.wheel_bodies, i.held, i.debug), i.split.map(|v| v.map(f32::to_bits)), i.car_3e34.to_bits(), ev.join(" "));
    }
    let bad = bad.into_inner();
    let mut tl = TTALLY.lock().unwrap();
    tl.checks += 1;
    // which suspension types the lap met (bit per +0x36 value)
    tl.hits[25] |= 1 << i.kind.min(15);
    for (k, h) in hits.into_iter().enumerate() {
        tl.hits[k] += h as usize;
    }
    if want != got || !bad.is_empty() {
        tl.wrong += 1;
        if tl.lines.len() < 20 {
            let diff: Vec<String> = want.iter().zip(&got).enumerate().filter(|(_, (a, b))| a != b).map(|(k, (a, b))| format!("#{k} csp {b:x} port {a:x}")).collect();
            let ev: Vec<String> = o.events.iter().map(|(c, v)| format!("{c}{v:x?}")).collect();
            tl.lines.push(format!("  step {step}: wheel {w} forced {} type {} {} {bad:?} calls {} t2fc {:x} t1c {:x} port {:x?}", o.forced, i.kind, diff.join(", "), ev.join(" "), o.w0.t2fc.to_bits(), o.w0.t1c.to_bits(), out.torque.map(|v| v.map(f32::to_bits))));
        }
    }
}

pub fn torque_report() -> String {
    let t = TTALLY.lock().unwrap();
    if t.checks == 0 {
        return String::new();
    }
    let mut s = format!("tyre torque (+0x6a582b): {} calls, {} differ from the port's csp::tyre_finish::torque\n", t.checks, t.wrong);
    let ran: Vec<String> = TBRANCHES.iter().zip(t.hits).map(|(n, h)| format!("{n} {h}")).collect();
    s.push_str(&format!("  branches: {}; types met (bits) {:#x}\n", ran.join(", "), t.hits[25]));
    t.lines.iter().for_each(|l| s.push_str(&format!("{l}\n")));
    s
}
