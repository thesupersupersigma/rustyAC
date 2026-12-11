// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C6c part 3: a car physics script (`<car>/data/script.lua`) run as CSP runs it (dwrite.dll
//! build 4305, sub_18085AD10 and the runner +0x84c500). Its host is the state the script reads and
//! writes each step: the `state_cphys_car` view (`ac.accessCarPhysics`, host+1336), the car and sim
//! states (`ac.getCar` / `ac.getSim`), the engine's rpm limit, the script set-up values and the
//! `ac.overrideCarState` map. The load: the car physics state (csp::lua_env), CSP's car_cphys chunk
//! (decoded out of dwrite.dll at run time: it binds `__util.__ex` to the natives table),
//! `__script.__initbase__`, `__script.__init__`, then script.lua; each step `script.update(dt)` (else the
//! global `update`). No script defines `reset`, and nothing in CSP's car step calls one.
//! docs/csp/lua_host.md "C6c part 3".

use std::cell::Cell;
use std::collections::BTreeMap;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::path::Path;

use rustyac_lua::sys::*;

/// CSP's sim state (`lj_getSim`): dll+0x288C0B0.
pub const SIM_RVA: usize = 0x288_C0B0;
/// The car state list (`lj_getCar_inner`): its array at [dll+0x2803FB0].
pub const CARS_RVA: usize = 0x280_3FB0;

pub fn xxh3(bytes: &[u8]) -> u64 {
    twox_hash::XxHash3_64::oneshot(bytes)
}

/// One native call of a script, as the tape records it (csp_oracle's script_tape): the native's
/// RVA, the arguments and result that matter (pointers as null / not null, names as XXH3-64).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Call {
    pub rva: u32,
    pub a0: u64,
    pub a1: u64,
    pub f0: u32,
    pub f1: u32,
    pub extra: u64,
    pub ret: u64,
    pub retf: u32,
}

impl Call {
    pub fn write(&self, t: &mut Vec<u8>) {
        t.extend_from_slice(&self.rva.to_le_bytes());
        [self.a0, self.a1].iter().for_each(|v| t.extend_from_slice(&v.to_le_bytes()));
        [self.f0, self.f1].iter().for_each(|v| t.extend_from_slice(&v.to_le_bytes()));
        [self.extra, self.ret].iter().for_each(|v| t.extend_from_slice(&v.to_le_bytes()));
        t.extend_from_slice(&self.retf.to_le_bytes());
    }
}

/// The tape's layout: records `I` (step u32, dt f32, view, sim, car, written, limiter hook u8,
/// set-up map), `S` (a Call) and `O` (step u32, view, written); written = rpm limit i32, host+1468
/// f32, override map, car+15796 & 0x80; a map = count u32, then (u64, u32) pairs sorted.
pub mod tape {
    pub const VIEW: usize = 2536;
    pub const SIM: usize = 832;
    pub const CAR: usize = 3280;

    pub fn map(t: &mut Vec<u8>, pairs: &[(u64, u32)]) {
        t.extend_from_slice(&(pairs.len() as u32).to_le_bytes());
        for (k, v) in pairs {
            t.extend_from_slice(&k.to_le_bytes());
            t.extend_from_slice(&v.to_le_bytes());
        }
    }

    pub struct Reader<'a>(pub &'a [u8]);

    impl<'a> Reader<'a> {
        pub fn bytes(&mut self, n: usize) -> &'a [u8] {
            let (a, b) = self.0.split_at(n);
            self.0 = b;
            a
        }
        pub fn u8(&mut self) -> u8 {
            self.bytes(1)[0]
        }
        pub fn u32(&mut self) -> u32 {
            u32::from_le_bytes(self.bytes(4).try_into().unwrap())
        }
        pub fn u64(&mut self) -> u64 {
            u64::from_le_bytes(self.bytes(8).try_into().unwrap())
        }
        pub fn map(&mut self) -> Vec<(u64, u32)> {
            (0..self.u32()).map(|_| (self.u64(), self.u32())).collect()
        }
        pub fn call(&mut self) -> super::Call {
            super::Call { rva: self.u32(), a0: self.u64(), a1: self.u64(), f0: self.u32(), f1: self.u32(), extra: self.u64(), ret: self.u64(), retf: self.u32() }
        }
    }
}

/// What the script reads and writes (CSP's `cphys_script_limp` host and its car).
pub struct ScriptHost {
    pub view: Vec<u8>,
    pub sim: Vec<u8>,
    pub car: Vec<u8>,
    pub car_index: i32,
    /// The engine's rpm limit (CSP's car+1292, an int).
    pub rpm_limit: i32,
    /// cphys66's copy of the limit (host+1468).
    pub limit_f: f32,
    /// The limit before the script's first cphys66 (sub_18085EA40), kept for the script's end.
    pub original: Option<f32>,
    /// `ac.overrideCarState`'s values (host+4368) by key.
    pub overrides: BTreeMap<u64, f32>,
    /// car+15796's 0x80: an override was set.
    pub overridden: bool,
    /// *(*(host+1328)+88) != 0: cphys66's limiter hook would run (not ported).
    pub limiter_hook: bool,
    /// The script set-up values (host+4544) by XXH3-64 of the name, sorted.
    pub setup: Vec<(u64, f32)>,
    /// The native calls of the step, when traced.
    pub trace: Option<Vec<Call>>,
    natives: Box<[usize; 82]>,
}

thread_local!(static HOST: Cell<*mut ScriptHost> = const { Cell::new(std::ptr::null_mut()) });

unsafe fn host<'a>() -> &'a mut ScriptHost {
    let h = HOST.with(Cell::get);
    assert!(!h.is_null(), "a car physics native ran with no script host");
    &mut *h
}

/// Records a native call when a traced script step runs (no host: a plain car physics state).
fn trace(call: Call) {
    let h = HOST.with(Cell::get);
    if let Some(t) = unsafe { h.as_mut() }.and_then(|h| h.trace.as_mut()) {
        t.push(call);
    }
}

/// C's (int) of a float (cvttss2si: out of range and NaN give i32::MIN).
fn cvtt(x: f32) -> i32 {
    if x > -2_147_483_904.0 && x < 2_147_483_648.0 {
        x as i32
    } else {
        i32::MIN
    }
}

// ---- the `__ex` natives (sub_18085AD10's table) -------------------------------------------------

unsafe extern "C" fn unported_slot<const I: usize>() {
    eprintln!("CSP Lua: car physics native __ex[{I}] is not ported yet (docs/csp/lua_host.md)");
    std::process::abort();
}

macro_rules! slots {
    ($($i:literal)*) => { [$(unported_slot::<$i> as *const () as usize),*] };
}

/// cphys0 (+0x84f980): `ac.accessCarPhysics`, the view.
unsafe extern "C" fn cphys0() -> *mut u8 {
    trace(Call { rva: 0x84_f980, ret: 1, ..Default::default() });
    host().view.as_mut_ptr()
}

/// cphys62 (+0x857c00): `ac.getScriptSetupValue`, a binary search by XXH3-64 (0 counts as 1).
unsafe extern "C" fn cphys62(name: *const c_char) -> *mut f32 {
    let name = if name.is_null() { &[][..] } else { CStr::from_ptr(name).to_bytes() };
    let h = host();
    let key = xxh3(name).max(1);
    // CSP keeps the set-up entries sorted as signed keys
    let p = match h.setup.binary_search_by_key(&(key as i64), |e| e.0 as i64) {
        Ok(i) => &mut h.setup[i].1 as *mut f32,
        Err(_) => std::ptr::null_mut(),
    };
    trace(Call { rva: 0x85_7c00, extra: xxh3(name), ret: !p.is_null() as u64, retf: if p.is_null() { 0 } else { (*p).to_bits() }, ..Default::default() });
    p
}

/// cphys66 (+0x859620): `ac.setEngineRPMLimit(rpm, b)`.
unsafe extern "C" fn cphys66(rpm: f32, b: bool) {
    trace(Call { rva: 0x85_9620, f0: rpm.to_bits(), a0: b as u64, ..Default::default() });
    let h = host();
    h.original.get_or_insert(h.rpm_limit as f32);
    if h.rpm_limit != cvtt(rpm) {
        h.rpm_limit = cvtt(rpm);
        h.limit_f = rpm;
        // host+1468 is the view's own rpmLimit (view = host+1336): a script reads it back (Task C7, tc_all)
        h.view[132..136].copy_from_slice(&rpm.to_le_bytes());
    }
    if b && rpm > 0.0 && h.limiter_hook {
        eprintln!("CSP Lua: setEngineRPMLimit's limiter hook (sub_18059CAE0) is not ported yet (docs/csp/lua_host.md)");
        std::process::abort();
    }
}

// ---- the `ffi.C` natives a script host answers --------------------------------------------------

/// lj_getCar_inner (+0x10aed20): the car's state.
// shortcut: the script's own car only (null for others), upgrade when a script reads another car
unsafe extern "C" fn lj_get_car_inner(index: i32) -> *mut u8 {
    let h = host();
    let p = if index == h.car_index { h.car.as_mut_ptr() } else { std::ptr::null_mut() };
    trace(Call { rva: 0x10a_ed20, a0: index as u32 as u64, ret: !p.is_null() as u64, ..Default::default() });
    p
}

/// lj_getSim / lj_getSimState (+0x10ae6e0).
unsafe extern "C" fn lj_get_sim() -> *mut u8 {
    trace(Call { rva: 0x10a_e6e0, ret: 1, ..Default::default() });
    host().sim.as_mut_ptr()
}

/// lj_binaryinput_new (+0x489f40): CSP's null button (csp::lua_natives).
unsafe extern "C" fn lj_binaryinput_new(section: *const c_char, key: i32, modifiers: i32, repeat: f32) -> usize {
    let name = if section.is_null() { &[][..] } else { CStr::from_ptr(section).to_bytes() };
    trace(Call { rva: 0x48_9f40, extra: xxh3(name), a0: key as u32 as u64, a1: modifiers as u32 as u64, f0: repeat.to_bits(), ..Default::default() });
    0
}

/// lj_binaryinput_pressedphysics (+0x48a250).
unsafe extern "C" fn lj_binaryinput_pressedphysics(_button: usize) -> bool {
    trace(Call { rva: 0x48_a250, ..Default::default() });
    false
}

unsafe extern "C" fn lj_lut2d_loadcardata(car_index: i32, name: *const c_char) -> *mut super::lua_natives::LuaLut2d {
    let p = super::lua_natives::lj_lut2d_loadcardata(car_index, name);
    let hash = if name.is_null() { xxh3(b"") } else { xxh3(CStr::from_ptr(name).to_bytes()) };
    trace(Call { rva: 0xfe_e8b0, a0: car_index as u32 as u64, extra: hash, ret: !p.is_null() as u64, ..Default::default() });
    p
}

unsafe extern "C" fn lj_lut2d_get(lut: *mut super::lua_natives::LuaLut2d, key: *const [f32; 2]) -> f32 {
    let r = super::lua_natives::lj_lut2d_get(lut, key);
    trace(Call { rva: 0xfe_eb10, f0: (*key)[0].to_bits(), f1: (*key)[1].to_bits(), retf: r.to_bits(), ..Default::default() });
    r
}

/// The natives a car physics script host answers, by `ffi.C` name (before csp::lua_natives).
pub fn native(name: &[u8]) -> Option<*mut c_void> {
    Some(match name {
        b"lj_getCar_inner" => lj_get_car_inner as *mut c_void,
        b"lj_getSim" | b"lj_getSimState" => lj_get_sim as *mut c_void,
        b"lj_binaryinput_new" => lj_binaryinput_new as *mut c_void,
        b"lj_binaryinput_pressedphysics" => lj_binaryinput_pressedphysics as *mut c_void,
        b"lj_lut2d_loadcardata" => lj_lut2d_loadcardata as *mut c_void,
        b"lj_lut2d_get" => lj_lut2d_get as *mut c_void,
        _ => return None,
    })
}

// ---- ac.overrideCarState: __util.nativf(0x196e70f4, id, value, wheels) (sub_1808559F0) ----------

const OVERRIDE_KEYS: [u64; 13] = [604, 608, 612, 616, 2924, 620, 580, 132_976, 262_728, 1848, 1844, 1940, 1864];
const WHEEL_KEYS: [u64; 11] = [66124, 66212, 66228, 66244, 66260, 66276, 67324, 67592, 67508, 67524, 67404];

unsafe fn override_leaf(l: *mut lua_State, key: u64) {
    let h = host();
    match lua_type(l, 3) {
        -1 | LUA_TNIL => {
            h.overrides.remove(&key);
            return;
        }
        LUA_TBOOLEAN | LUA_TNUMBER => {}
        t => {
            eprintln!("CSP Lua: ac.overrideCarState with a value of Lua type {t} is not ported yet (docs/csp/lua_host.md)");
            std::process::abort();
        }
    }
    h.overridden = true;
    let v = if key & 0x4_0000 != 0 {
        if lua_toboolean(l, 3) != 0 { 1.0 } else { 0.0 }
    } else if key & 0x2_0000 != 0 {
        lua_tointeger(l, 3) as i32 as f32
    } else {
        let n = lua_tonumber(l, 3);
        if n > 1e30 || n.is_nan() { f32::MAX } else { n as f32 }
    };
    h.overrides.insert(key, v);
}

pub(super) unsafe extern "C-unwind" fn override_car_state(l: *mut lua_State) -> c_int {
    match lua_tointeger(l, 2) {
        id @ 1..=13 => override_leaf(l, OVERRIDE_KEYS[id as usize - 1]),
        id @ 14..=24 => {
            let base = WHEEL_KEYS[id as usize - 14];
            let w = luaL_optinteger(l, 4, 0) as u32;
            if w < 4 {
                override_leaf(l, base + 4 * w as u64);
            } else if w.wrapping_sub(12) <= 0x30 {
                (0..4).filter(|i| (w >> 2) & (1 << i) != 0).for_each(|i| override_leaf(l, base + 4 * i as u64));
            }
        }
        id @ (1000..=1004 | 2000) => {
            eprintln!("CSP Lua: ac.overrideCarState id {id} is not ported yet (docs/csp/lua_host.md)");
            std::process::abort();
        }
        _ => {}
    }
    0
}

// ---- the load and the step ---------------------------------------------------------------------

/// CSP's car_cphys chunk, decoded from dwrite.dll (+0x238DDD0, 3,527 bytes reversed and XORed
/// with the key in sub_18085AD10's `mov r10, imm64` at +0x85AD93 and the dword at +0x26C2188).
pub fn chunk(dwrite: &[u8]) -> Result<Vec<u8>, String> {
    let u16at = |i: usize| u16::from_le_bytes([dwrite[i], dwrite[i + 1]]) as usize;
    let u32at = |i: usize| u32::from_le_bytes(dwrite[i..i + 4].try_into().unwrap()) as usize;
    let pe = u32at(0x3c);
    let first = pe + 24 + u16at(pe + 20);
    let file = |rva: usize| {
        (0..u16at(pe + 6)).map(|s| first + s * 40).find_map(|s| {
            let va = u32at(s + 12);
            (rva >= va && rva < va + u32at(s + 16)).then(|| u32at(s + 20) + rva - va)
        })
    };
    let at = |rva: usize| file(rva).ok_or(format!("dwrite.dll has no +{rva:#x}"));
    let k = at(0x85_AD93)?;
    if dwrite[k..k + 2] != [0x49, 0xba] {
        return Err("dwrite.dll is not build 4305 (no key at +0x85AD93)".into());
    }
    let key = u64::from_le_bytes(dwrite[k + 2..k + 10].try_into().unwrap());
    let r9 = u32at(at(0x26C_2188)?);
    let src = &dwrite[at(0x238_DDD0)?..][..0xdc7];
    let mut out = vec![0u8; 0xdc7];
    for (i, &b) in src.iter().enumerate() {
        out[0xdc6 - i] = b ^ ((i as u64).wrapping_add(key >> (8 * ((r9 ^ i) & 7))) as u8);
    }
    out.truncate(out.iter().position(|&b| b == 0).unwrap_or(out.len()));
    if !out.starts_with(b"ffi.cdef") {
        return Err("dwrite.dll's car_cphys chunk did not decode".into());
    }
    Ok(out)
}

/// A car's physics script, loaded.
pub struct Script {
    l: *mut lua_State,
    pub host: Box<ScriptHost>,
}

/// Loads `code` and calls it with `arg` (a light userdata) if given; the stack is left empty.
unsafe fn exec(l: *mut lua_State, code: &[u8], name: &CStr, arg: Option<*mut c_void>) -> Result<(), String> {
    if luaL_loadbufferx(l, code.as_ptr().cast(), code.len(), name.as_ptr(), c"t".as_ptr()) != 0 {
        return error(l);
    }
    if let Some(p) = arg {
        lua_pushlightuserdata(l, p);
    }
    call(l, arg.is_some() as c_int)
}

/// `lua_pcall` of the function below `nargs` arguments; the stack is left empty.
unsafe fn call(l: *mut lua_State, nargs: c_int) -> Result<(), String> {
    if lua_pcall(l, nargs, 0, 0) != 0 {
        return error(l);
    }
    lua_settop(l, 0);
    Ok(())
}

unsafe fn error(l: *mut lua_State) -> Result<(), String> {
    let p = lua_tolstring(l, -1, std::ptr::null_mut());
    let e = if p.is_null() { "error".into() } else { CStr::from_ptr(p).to_string_lossy().into_owned() };
    lua_settop(l, 0);
    Err(e)
}

/// Pushes the global table `t` and its `name`; true if that is a function.
unsafe fn field(l: *mut lua_State, t: &CStr, name: &CStr) -> bool {
    lua_getfield(l, LUA_GLOBALSINDEX, t.as_ptr());
    lua_getfield(l, -1, name.as_ptr());
    lua_type(l, -1) == LUA_TFUNCTION
}

/// Calls `t.name()` if it is a function.
unsafe fn call_field(l: *mut lua_State, t: &CStr, name: &CStr) -> Result<(), String> {
    if field(l, t, name) {
        return call(l, 0);
    }
    lua_settop(l, 0);
    Ok(())
}

impl Script {
    /// The script of the car whose data folder is `data` (its script.lua there or in data.acd).
    pub fn load(dwrite: &Path, data: &Path, mut host: Box<ScriptHost>) -> Result<Script, String> {
        let code = crate::data::read(&data.join("script.lua"))?.ok_or("the car has no script.lua")?;
        let chunk = chunk(&std::fs::read(dwrite).map_err(|e| e.to_string())?)?;
        host.natives[0] = cphys0 as *const () as usize;
        host.natives[62] = cphys62 as *const () as usize;
        host.natives[66] = cphys66 as *const () as usize;
        let dir = data.to_string_lossy();
        unsafe {
            let l = super::lua_env::car_physics(dwrite, &super::lua_env::Host { dir: &dir, car_index: host.car_index, allow_io: false })?;
            let mut s = Script { l, host };
            HOST.with(|h| h.set(&mut *s.host));
            let r = (|| {
                // the chunk first: __initbase__ runs __secure__, which takes ffi.cdef away
                exec(l, &chunk, c"=car_cphys", Some(s.host.natives.as_mut_ptr().cast()))?;
                call_field(l, c"__script", c"__initbase__")?;
                call_field(l, c"__script", c"__init__")?;
                exec(l, &code, c"=script.lua", None)
            })();
            HOST.with(|h| h.set(std::ptr::null_mut()));
            r.map(|()| s)
        }
    }

    /// One step: `script.update(dt)`, else the global `update(dt)` (CSP's kind 1, sub_1813DD730).
    pub fn step(&mut self, dt: f32) -> Result<(), String> {
        let l = self.l;
        unsafe {
            HOST.with(|h| h.set(&mut *self.host));
            let mut f = field(l, c"script", c"update");
            if !f {
                lua_settop(l, 0);
                lua_getfield(l, LUA_GLOBALSINDEX, c"update".as_ptr());
                f = lua_type(l, -1) == LUA_TFUNCTION;
            }
            let r = if f {
                lua_pushnumber(l, dt as f64);
                call(l, 1)
            } else {
                lua_settop(l, 0);
                Ok(())
            };
            HOST.with(|h| h.set(std::ptr::null_mut()));
            r
        }
    }
}

impl Drop for Script {
    fn drop(&mut self) {
        unsafe { lua_close(self.l) }
    }
}

impl ScriptHost {
    pub fn new(car_index: i32) -> Box<ScriptHost> {
        Box::new(ScriptHost {
            view: vec![0; tape::VIEW],
            sim: vec![0; tape::SIM],
            car: vec![0; tape::CAR],
            car_index,
            rpm_limit: 0,
            limit_f: 0.0,
            original: None,
            overrides: BTreeMap::new(),
            overridden: false,
            limiter_hook: false,
            setup: Vec::new(),
            trace: None,
            natives: Box::new(slots!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39 40
                41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63 64 65 66 67 68 69 70 71 72 73 74 75 76 77 78 79 80 81)),
        })
    }

    /// The sim and car states as rustyAC fills them (Resume 3 item 2): zero but for the [`PORTED`]
    /// fields, in CSP's layout. An unported field a script reads shows in `script reads` (csp.sh).
    // shortcut: the fields RSS 3 and VRC lithium 2023 read only, port the others' (docs/csp/lua_host.md) with the C5l rows
    pub fn fill(&mut self, ai: bool, rpm_limiter: f32, in_menu: bool, session_started: bool) {
        self.sim.fill(0);
        self.car.fill(0);
        self.sim[325] = in_menu as u8;
        self.sim[436] = session_started as u8;
        self.car[232..236].copy_from_slice(&self.car_index.to_le_bytes());
        self.car[768..772].copy_from_slice(&rpm_limiter.to_le_bytes());
        self.car[2828] = ai as u8;
    }

    fn written(&self) -> (i32, u32, Vec<(u64, u32)>, bool) {
        (self.rpm_limit, self.limit_f.to_bits(), self.overrides.iter().map(|(&k, v)| (k, v.to_bits())).collect(), self.overridden)
    }
}

/// The state fields [`ScriptHost::fill`] ports: (state, name, offset, bytes).
pub const PORTED: [(&str, &str, usize, usize); 5] =
    [("sim", "isInMainMenu", 325, 1), ("sim", "isSessionStarted", 436, 1), ("car", "index", 232, 4), ("car", "rpmLimiter", 768, 4), ("car", "isAIControlled", 2828, 1)];

/// Task C6c Resume 3's proof: csp_oracle's script tape replayed on this host, CSP's state fed in
/// before each step (its sim and car states as rustyAC fills them, the ported fields checked against
/// CSP's), every write and native call compared after it. The steps, or the first difference.
pub fn replay(tape: &[u8], dwrite: &Path, data: &Path, car_index: i32) -> Result<usize, String> {
    let mut r = tape::Reader(tape);
    let mut script: Option<Script> = None;
    let mut host = Some(ScriptHost::new(car_index));
    let mut steps = 0;
    let written = |r: &mut tape::Reader| (r.u32() as i32, r.u32(), r.map(), r.u8() != 0);
    while !r.0.is_empty() {
        let kind = r.u8();
        if kind != b'I' {
            return Err(format!("record {:?} where a step starts", kind as char));
        }
        let (step, dt) = (r.u32(), f32::from_bits(r.u32()));
        let (view, sim, car) = (r.bytes(tape::VIEW), r.bytes(tape::SIM), r.bytes(tape::CAR));
        let (rpm, limit, map, flag) = written(&mut r);
        let hook = r.u8() != 0;
        let setup: Vec<(u64, f32)> = r.map().into_iter().map(|(k, v)| (k, f32::from_bits(v))).collect();
        let h: &mut ScriptHost = match (&mut script, &mut host) {
            (Some(s), _) => &mut s.host,
            (None, Some(h)) => h,
            _ => unreachable!(),
        };
        h.view.copy_from_slice(view);
        // the player's car, on an oracle drive: no menu, no session start (CSP's isSessionStarted stays 0)
        // car.rpmLimiter is the engine's limit now (car+1292 as f32), which the script's cphys66 moves (Task C7)
        h.fill(false, rpm as f32, false, false);
        for (state, name, o, n) in PORTED {
            let (ours, csp) = if state == "sim" { (&h.sim, sim) } else { (&h.car, car) };
            if ours[o..o + n] != csp[o..o + n] {
                return Err(format!("step {step}: {state}.{name}: rustyAC {:02x?}, CSP {:02x?}", &ours[o..o + n], &csp[o..o + n]));
            }
        }
        (h.rpm_limit, h.limit_f, h.overridden, h.limiter_hook) = (rpm, f32::from_bits(limit), flag, hook);
        h.overrides = map.into_iter().map(|(k, v)| (k, f32::from_bits(v))).collect();
        if h.setup.len() == setup.len() && h.setup.iter().zip(&setup).all(|(a, b)| a.0 == b.0) {
            h.setup.iter_mut().zip(&setup).for_each(|(a, b)| a.1 = b.1);
        } else {
            h.setup = setup;
        }
        h.trace = Some(Vec::new());
        let s = match &mut script {
            Some(s) => s,
            None => script.insert(Script::load(dwrite, data, host.take().unwrap()).map_err(|e| format!("step {step}: load: {e}"))?),
        };
        s.step(dt).map_err(|e| format!("step {step}: update: {e}"))?;
        let mut calls = Vec::new();
        while r.0.first() == Some(&b'S') {
            r.u8();
            calls.push(r.call());
        }
        if r.u8() != b'O' || r.u32() != step {
            return Err(format!("step {step}: the tape has no end record"));
        }
        let got = s.host.trace.take().unwrap();
        if got != calls {
            let i = got.iter().zip(&calls).position(|(a, b)| a != b).unwrap_or(got.len().min(calls.len()));
            return Err(format!("step {step}: native call {i}: rustyAC {:x?}, CSP {:x?} ({} calls against {})", got.get(i), calls.get(i), got.len(), calls.len()));
        }
        let view = r.bytes(tape::VIEW);
        if let Some(o) = (0..tape::VIEW).find(|&o| view[o] != s.host.view[o]) {
            return Err(format!("step {step}: view +{o}: rustyAC {:#04x}, CSP {:#04x}", s.host.view[o], view[o]));
        }
        let want = written(&mut r);
        if s.host.written() != want {
            return Err(format!("step {step}: written: rustyAC {:?}, CSP {want:?}", s.host.written()));
        }
        steps += 1;
    }
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The chunk decodes from the stand-in AC folder's dwrite.dll, when there is one.
    #[test]
    fn chunk_decodes() {
        let dwrite = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../re/csp/fakeac/dwrite.dll");
        let Ok(d) = std::fs::read(dwrite) else { return };
        let c = chunk(&d).unwrap();
        assert_eq!(c.len(), 3527);
        assert!(c.windows(9).any(|w| w == b"__util.__"));
    }

    #[test]
    fn int_of_float() {
        assert_eq!((cvtt(8300.9), cvtt(-1.5), cvtt(f32::NAN), cvtt(3e9)), (8300, -1, i32::MIN, i32::MIN));
    }
}
