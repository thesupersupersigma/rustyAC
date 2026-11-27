// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C6b: the Lua state CSP runs a car's physics script in, on rustyAC's LuaJIT (feature
//! `lua`). CSP's script host (sub_1813E5BA0) opens its libraries in mode 0 (base, package,
//! table, string, math, debug, bit; ffi preloaded; no io, os or jit, so the interpreter only),
//! sets the global `ffi` (sub_1813E2260), runs its set-up (the car physics host's
//! sub_18084A7F0 over sub_1813E25E0), then CSP's own libraries, LuaJIT bytecode read out of the
//! installed dwrite.dll at run time. rustyAC carries none of that bytecode; the set-up's C
//! functions and the libraries' `ffi.C.lj_*` natives are named here; csp::lua_natives has the ported ones.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;

use rustyac_lua::sys::*;

/// CSP's libraries of a car physics script, in its order: shared base, then the kind's own.
pub const LIBS: [&str; 2] = ["ac_common_base", "ac_car_cphys"];

/// What the set-up reads from CSP's car physics script host (`cphys_script_limp`); the running
/// game fills it (docs/csp/lua_host.md, part 3).
pub struct Host<'a> {
    /// The script's folder (host+560): `package.path`, `__dirname`; empty adds neither.
    pub dir: &'a str,
    /// The car's index (car+176), `__carindex__` is one more.
    pub car_index: i32,
    /// `__allowIO__` (host vtable+112: a flag of the car).
    pub allow_io: bool,
}

/// The set-up's `ac` functions (sub_1813E25E0, its order; kinds other than car physics add more).
const AC: [&CStr; 23] = [
    c"log", c"warn", c"error", c"debug", c"clearDebug", c"dirname", c"findFile", c"getFolder",
    c"lapTimeToString", c"getCountryName", c"readDataFile", c"parseINIppFile", c"getTrackId",
    c"getTrackID", c"getTrackLayout", c"getTrackFullID", c"getTrackName", c"getTrackDataFilename",
    c"getCarTags", c"uniqueMachineKey", c"uniqueMachineKeyAsync", c"getCarDataFiles", c"getCarColliders",
];

/// `__util`'s.
const UTIL: [&CStr; 4] = [c"result", c"native", c"nativf", c"parseDate"];

/// CSP's string extensions (sub_18101E2C0, its order).
const STRING: [&CStr; 28] = [
    c"split", c"numbers", c"findIgnoreCase", c"replace", c"codePointToUTF8", c"codePointAt",
    c"nextEmoji", c"__jsonFormat", c"pack", c"packsize", c"unpack", c"xor", c"urlEncode",
    c"urlDecode", c"startsWith", c"endsWith", c"alphanumCompare", c"versionCompare", c"urlCheck",
    c"urlNext", c"trim", c"multiply", c"pad", c"regfind", c"cspmatch", c"regmatch", c"reggsub", c"reggmatch",
];

/// The names CSP's `ffi.C` answers in a car physics state: those its libraries declare, less
/// `lj_free` (declared by an old cdef, not answered); found by asking CSP for each (part 3).
const FFI_NAMES: &str = include_str!("lua_names.txt");

/// Called through any C function of the set-up not ported yet: a script reaching one stops, naming it (upvalue 1).
unsafe extern "C-unwind" fn unported(l: *mut lua_State) -> c_int {
    let name = CStr::from_ptr(lua_tolstring(l, LUA_GLOBALSINDEX - 1, std::ptr::null_mut()));
    eprintln!("CSP Lua: {} is not ported yet (docs/csp/lua_host.md)", name.to_string_lossy());
    std::process::abort();
}

/// The same for the `ffi.C` name on line `I` of lua_names.txt: one function per name, so each names itself.
unsafe extern "C" fn unported_ffi<const I: usize>() {
    eprintln!("CSP Lua: ffi.C.{} is not ported yet (docs/csp/lua_host.md)", FFI_NAMES.lines().nth(I).unwrap_or("?"));
    std::process::abort();
}

macro_rules! row {
    ($a:literal) => {
        row!($a; 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63)
    };
    ($a:literal; $($b:literal)*) => {
        [$(unported_ffi::<{ $a * 64 + $b }> as unsafe extern "C" fn()),*]
    };
}

/// `unported_ffi` for lines 0..1792 of lua_names.txt (1788 names).
static UNPORTED_FFI: [[unsafe extern "C" fn(); 64]; 28] = [
    row!(0), row!(1), row!(2), row!(3), row!(4), row!(5), row!(6), row!(7), row!(8), row!(9), row!(10), row!(11), row!(12), row!(13),
    row!(14), row!(15), row!(16), row!(17), row!(18), row!(19), row!(20), row!(21), row!(22), row!(23), row!(24), row!(25), row!(26), row!(27),
];

/// `ffi.C` in a CSP state: CSP's own names only (Windows' are not found, as in CSP).
unsafe extern "C" fn resolve(name: *const c_char) -> *mut c_void {
    let name = CStr::from_ptr(name).to_bytes();
    let Some(line) = FFI_NAMES.lines().position(|n| n.as_bytes() == name) else {
        return std::ptr::null_mut();
    };
    super::car_script::native(name).or_else(|| super::lua_natives::native(name)).unwrap_or(UNPORTED_FFI[line / 64][line % 64] as *mut c_void)
}

unsafe fn run(l: *mut lua_State, code: &[u8], name: &CStr, mode: &CStr) -> Result<(), String> {
    if luaL_loadbufferx(l, code.as_ptr().cast(), code.len(), name.as_ptr(), mode.as_ptr()) == 0 && lua_pcall(l, 0, 0, 0) == 0 {
        return Ok(());
    }
    let p = lua_tolstring(l, -1, std::ptr::null_mut());
    Err(if p.is_null() { "error".into() } else { CStr::from_ptr(p).to_string_lossy().into_owned() })
}

/// `t[key] = value`, `idx` as seen after the value is pushed.
unsafe fn set_string(l: *mut lua_State, idx: c_int, key: &CStr, value: &str) {
    lua_pushlstring(l, value.as_ptr().cast(), value.len());
    lua_setfield(l, idx, key.as_ptr());
}

/// `unported` as `table[name]` (the table on top), named `<prefix>.<name>`.
unsafe fn set_unported(l: *mut lua_State, prefix: &CStr, name: &CStr) {
    let full = CString::new([prefix.to_bytes(), b".", name.to_bytes()].concat()).unwrap();
    lua_pushstring(l, full.as_ptr());
    lua_pushcclosure(l, unported, 1);
    lua_setfield(l, -2, name.as_ptr());
}

/// A table of `unported` under `names`, sized as CSP's (LuaJIT's hash size of `nrec`).
unsafe fn table(l: *mut lua_State, prefix: &CStr, nrec: c_int, names: &[&CStr]) {
    lua_createtable(l, 0, nrec);
    for name in names {
        set_unported(l, prefix, name);
    }
}

/// LuaJIT's `setpath` with `!` the AC folder (CSP's progdir: the folder of dwrite.dll).
fn lua_path(var: &str, default: &str, root: &str) -> String {
    let path = std::env::var(var).map_or(default.to_string(), |p| p.replace(";;", ";\u{1};").replace('\u{1}', default));
    path.replace('!', root)
}

/// CSP's set-up of a car physics state, after its opener (sub_1813E2260, sub_18084A7F0).
unsafe fn set_up(l: *mut lua_State, root: &str, host: &Host) -> Result<(), String> {
    run(l, b"ffi = require 'ffi'", c"=ffi", c"t")?;
    lua_getfield(l, LUA_GLOBALSINDEX, c"package".as_ptr());
    let mut path = lua_path("LUA_PATH", ".\\?.lua;!\\lua\\?.lua;!\\lua\\?\\init.lua;", root);
    if !host.dir.is_empty() {
        path = format!("{path};{}/?.lua;{root}\\extension/internal/lua-?.lua", host.dir);
    }
    set_string(l, -2, c"path", &path);
    set_string(l, -2, c"cpath", &lua_path("LUA_CPATH", ".\\?.dll;!\\?.dll;!\\loadall.dll", root));
    lua_settop(l, 0);
    if !host.dir.is_empty() {
        set_string(l, LUA_GLOBALSINDEX, c"__dirname", host.dir);
        set_string(l, LUA_GLOBALSINDEX, c"__dirname__", host.dir);
    }
    set_string(l, LUA_GLOBALSINDEX, c"__mode__", "car_cphys");
    lua_pushboolean(l, host.allow_io as c_int);
    lua_setfield(l, LUA_GLOBALSINDEX, c"__allowIO__".as_ptr());
    for (name, nrec, names) in [(c"ac", 0x2ed, &AC[..]), (c"__script", 9, &[]), (c"__util", 0x63, &UTIL), (c"ui", 0x257, &[])] {
        table(l, name, nrec, names);
        lua_setfield(l, LUA_GLOBALSINDEX, name.as_ptr());
    }
    lua_getfield(l, LUA_GLOBALSINDEX, c"__util".as_ptr());
    lua_pushcclosure(l, super::lua_natives::nativf, 0);
    lua_setfield(l, -2, c"nativf".as_ptr());
    lua_settop(l, 0);
    lua_getfield(l, LUA_GLOBALSINDEX, c"string".as_ptr());
    for name in STRING {
        set_unported(l, c"string", name);
    }
    lua_settop(l, 0);
    lua_pushnumber(l, (host.car_index + 1) as f64);
    lua_setfield(l, LUA_GLOBALSINDEX, c"__carindex__".as_ptr());
    Ok(())
}

/// A car physics script's state: CSP's set-up for `host`, then CSP's libraries of `dwrite`.
///
/// # Safety
/// Sets LuaJIT's process-wide `ffi.C` resolver.
pub unsafe fn car_physics(dwrite: &Path, host: &Host) -> Result<*mut lua_State, String> {
    let l = luaL_newstate();
    if l.is_null() {
        return Err("out of memory".into());
    }
    let libs: [(lua_CFunction, &CStr); 7] = [
        (luaopen_base, c""),
        (luaopen_package, c"package"),
        (luaopen_table, c"table"),
        (luaopen_string, c"string"),
        (luaopen_math, c"math"),
        (luaopen_debug, c"debug"),
        (luaopen_bit, c"bit"),
    ];
    for (f, name) in libs {
        lua_pushcclosure(l, f, 0);
        lua_pushstring(l, name.as_ptr());
        lua_call(l, 1, 0);
    }
    lua_getfield(l, LUA_GLOBALSINDEX, c"package".as_ptr());
    lua_getfield(l, -1, c"preload".as_ptr());
    lua_pushcclosure(l, luaopen_ffi, 0);
    lua_setfield(l, -2, c"ffi".as_ptr());
    lua_settop(l, 0);
    lj_clib_resolver = Some(resolve);
    // `ac.DataLUT11.carData`: the script folder of a car physics script is its car's data folder
    super::lua_natives::set_car_data(host.car_index, host.dir, dwrite);
    let root = dwrite.parent().unwrap_or(Path::new("")).to_string_lossy();
    let mut r = set_up(l, &root, host);
    for name in LIBS {
        if r.is_err() {
            break;
        }
        let Some(mut b) = super::inipp_lua::bundle_entry(dwrite, name) else {
            r = Err(format!("{name} is not in {}", dwrite.display()));
            break;
        };
        b[..4].copy_from_slice(b"\x1bLJ\x02");
        let cname = CString::new(name).unwrap();
        r = run(l, &b, &cname, c"b").map_err(|e| format!("{name}: {e}"));
    }
    match r {
        Ok(()) => Ok(l),
        Err(e) => {
            lua_close(l);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each unported `ffi.C` name has its own stub (so it names itself), the ported ones theirs.
    #[test]
    fn unported_names() {
        assert!(FFI_NAMES.lines().count() <= 28 * 64);
        let at = |n: &CStr| unsafe { resolve(n.as_ptr()) };
        let stubs = [at(c"lj_memoryBarrier"), at(c"lj_lut2d_get"), at(c"lj_lut_get"), at(c"lj_getSim")];
        assert!(stubs.iter().all(|p| !p.is_null()) && stubs.iter().collect::<std::collections::HashSet<_>>().len() == 4);
        assert!(at(c"GetCurrentProcessId").is_null());
    }

    /// The state builds from the stand-in AC folder's dwrite.dll, when there is one (csp proof area otherwise).
    #[test]
    fn car_physics_state() {
        let dwrite = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../re/csp/fakeac/dwrite.dll");
        if !dwrite.exists() {
            return;
        }
        unsafe {
            let l = car_physics(&dwrite, &Host { dir: "x", car_index: 2, allow_io: true }).unwrap();
            run(l, b"assert(__carindex__ == 3 and __allowIO__ and __dirname == 'x' and __mode__ == 'car_cphys')", c"=t", c"t").unwrap();
            lua_close(l);
            // carData reads the car's data folder with INIpp's Lua on; a missing file has no sections
            let dir = std::env::temp_dir().join(format!("rustyac_cardata_{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("car.ini"), "[X]\nA=$\" 1 + 2 \"\nB=1, 2\n").unwrap();
            let l = car_physics(&dwrite, &Host { dir: dir.to_str().unwrap(), car_index: 0, allow_io: false }).unwrap();
            let check = b"local s = ac.INIConfig.carData(0, 'Data/CAR.ini').sections
                assert(s.X.A[1] == '3' and s.X.B[2] == '2' and next(ac.INIConfig.carData(0, 'none.ini').sections) == nil)";
            let r = run(l, check, c"=t", c"t");
            lua_close(l);
            std::fs::remove_dir_all(&dir).unwrap();
            r.unwrap();
        }
    }
}
