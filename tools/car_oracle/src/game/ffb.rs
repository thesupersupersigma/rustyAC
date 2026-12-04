// SPDX-License-Identifier: GPL-3.0-or-later

//! Task F1: the wheel's force out of the game's own chain. A drive (`car_oracle run` with
//! `CAR_ORACLE_FF=<file>`) records what the game's car hands its controls device each time it
//! sends a force (`Car::pollControls` -> `sendFF(force, damper, userGain)`, with the device's
//! last `CarControlsInput` and `setVibrations`); `ff-micro` then feeds those calls to the game's
//! own `DICarControl` (constructor 0x14007ddd0 on made-up `cfg/controls.ini` and
//! `system/cfg/assetto_corsa.ini` files, `acquireControls` 0x14007fe70, `setVibrations`
//! 0x140081010, `sendFF` 0x140080e40 -> `InputDevice::sendFF` 0x14023f9b0) on a made-up
//! DirectInput wheel whose constant-force and damper effects are stand-ins: what reaches their
//! `SetParameters` (the magnitude, the damper's `DICONDITION` and gain, the flags) goes on the
//! tape. Task F2: each settings also gets a `cfg/ff_post_process.ini` (the constructor's
//! `FFPostProcessor`), and the tape starts with the drive's damper keys
//! (`CAR_ORACLE_DAMPER="<min> <gain>"`, `system/cfg/assetto_corsa.ini [FF_EXPERIMENTAL]`). The
//! port lives in `rustyac-game`, which this crate does not build; its example `ffb_check` plays the tape.
//! Task F3: the drive also records every `setEngineRPM(rpm, first light, red line)` the car makes
//! (`rpm` lines); `ff-micro` then hands them to the last settings' `DICarControl::setEngineRPM`
//! 0x140081000 (`InputDevice::setG27Leds` 0x14023fb80) and calls `~InputDevice` 0x14023f4a0: what
//! reaches the device's `Escape` (slot 24) goes on the tape.

use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::Mutex;

use super::pad::{Rng, KEYS};
use super::*;

const VA_DI_CAR_CONTROL: usize = 0x1_4007_ddd0; // DICarControl()
const VA_ACQUIRE_CONTROLS: usize = 0x1_4007_fe70; // acquireControls(CarControls*, float, CarControlsInput*)
const VA_SET_VIBRATIONS: usize = 0x1_4008_1010; // setVibrations(VibrationDef*)
const VA_SEND_FF: usize = 0x1_4008_0e40; // sendFF(float ff, float damper, float userGain)
const VA_DIRECT_INPUT_SINGLETON: usize = 0x1_4155_a5f8; // DirectInput::m_singleton
const VA_SET_ENGINE_RPM: usize = 0x1_4008_1000; // setEngineRPM(float rpm, float first, float redLine)
const VA_INPUT_DEVICE_DTOR: usize = 0x1_4023_f4a0; // ~InputDevice()

// DICarControl
const D_SIZE: usize = 0xb50;
const D_FF_ENABLED: usize = 0x8; // ICarControlsProvider::ffEnabled
const D_USE_SOFT_LOCK: usize = 0xa84;
const D_VALIDATED: usize = 0xb18;
const D_FF_INTERVAL: usize = 0xb24;
const D_STEER_DEVICE: usize = 0x48; // steer.device
const D_POST_PROCESSOR: usize = 0xa88; // ffPostProcessor: enabled, gamma +0x4, type +0x8, lut +0x10

// InputDevice
const DEVICE_SIZE: usize = 0x100;
const DEVICE_DI: usize = 0xb8;
const DEVICE_CONSTANT_FORCE: usize = 0xb0; // lpFFConstantForce
const DEVICE_DAMPER: usize = 0xc0; // lpFFDamp
const DEVICE_FF_STARTED: usize = 0xc8; // isFFStarted, isDamperStarted +0xc9
const DEVICE_LAST_DAMP_GAIN: usize = 0xd0;
const DEVICE_LIGHT_COUNTER: usize = 0xd8;
const DEVICE_NAME: usize = 0xe0; // std::wstring

const C_SIZE: usize = 0x34;
const SIDEWINDER: &str = "SideWinder Force Feedback Wheel (USB)";

/// The drive's recording: the file, and the device's last input and vibrations.
static RECORD: Mutex<Option<(std::fs::File, [f32; 3], [f32; 5])>> = Mutex::new(None);
/// What the stand-in effects were given, in order: `<magnitude>:<flags>` for the constant force,
/// `d<DICONDITION's six>,<gain>:<flags>` for the damper.
static SENT: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// The damper's stand-in (the constant force's is any other `this`).
static DAMPER: Mutex<usize> = Mutex::new(0);

/// `CAR_ORACLE_DAMPER="<min> <gain>"`: `DAMPER_MIN_LEVEL` and `DAMPER_GAIN` as written to the
/// drive's `system/cfg/assetto_corsa.ini` (default: the game's own, 0 and 1).
pub fn damper_keys() -> (String, String) {
    let v = std::env::var("CAR_ORACLE_DAMPER").unwrap_or_default();
    let mut f = v.split_whitespace();
    match (f.next(), f.next()) {
        (Some(min), Some(gain)) => (min.to_string(), gain.to_string()),
        _ => ("0".to_string(), "1".to_string()),
    }
}

/// Task R3: `CAR_ORACLE_FF_KEYS="<gyro> <speed> <min>"`: `[FF_EXPERIMENTAL] ENABLE_GYRO` and
/// `[LOW_SPEED_FF] SPEED_KMH, MIN_VALUE` as written to the drive's `system/cfg/assetto_corsa.ini`
/// (default: the game's own file, 0, 3 and 0.01).
pub fn ff_keys() -> (String, String, String) {
    let v = std::env::var("CAR_ORACLE_FF_KEYS").unwrap_or_default();
    let mut f = v.split_whitespace();
    match (f.next(), f.next(), f.next()) {
        (Some(g), Some(s), Some(m)) => (g.to_string(), s.to_string(), m.to_string()),
        _ => ("0".to_string(), "3".to_string(), "0.01".to_string()),
    }
}

/// Task R3: `car_oracle ff-keys-micro`: the game's own `PhysicsEngine` constructor (with its
/// `initLowSpeedFF`) on many `system/cfg/assetto_corsa.ini` files, its `gyroWheelGain` (+0x148)
/// and `mzLowSpeedReduction` (+0x13c, +0x140) against the port's `ff_physics_keys` on the same file.
/// Only values the game takes (a value it throws on stops the game, as the port's `Err` says).
pub unsafe fn keys_micro(acs: &Acs) -> Result<String, String> {
    use rustyac_physics::car::chassis::ff_physics_keys;
    use rustyac_physics::data::ini::IniReader;
    let path = std::path::Path::new("system/cfg/assetto_corsa.ini");
    std::fs::create_dir_all("system/cfg").map_err(|e| e.to_string())?;
    // THREADS=0 keeps the constructor from making a thread pool for every file
    let t = "[PHYSICS_THREADING]\nTHREADS=0\n";
    let mut files: Vec<Option<String>> = vec![
        Some(format!("{t}[FF_EXPERIMENTAL]\nENABLE_GYRO=0\nDAMPER_MIN_LEVEL=0.0\nDAMPER_GAIN=1.0\n[LOW_SPEED_FF]\nSPEED_KMH=3\nMIN_VALUE=0.01\n")),
        Some(format!("{t}[FF_EXPERIMENTAL]\nENABLE_GYRO=1\n[LOW_SPEED_FF]\nSPEED_KMH=3\nMIN_VALUE=0.01\n")),
        Some(format!("{t}[FF_EXPERIMENTAL]\nENABLE_GYRO=2\n")),
        Some(format!("{t}[FF_EXPERIMENTAL]\nENABLE_GYRO=-1\n")),
        Some(format!("{t}[FF_EXPERIMENTAL]\nENABLE_GYRO=0.9\n")),
        Some(format!("{t}[FF_EXPERIMENTAL]\nENABLE_GYRO=1.7\n")),
        Some(format!("{t}[FF_EXPERIMENTAL]\nENABLE_GYRO=\n")),
        Some(format!("{t}[FF_EXPERIMENTAL]\nDAMPER_GAIN=1.0\n")),
        Some(format!("{t}[FF_EXPERIMENTAL_X]\nENABLE_GYRO=1\n[ff_experimental]\nENABLE_GYRO=1\n")),
        Some(format!("{t}[LOW_SPEED_FF]\nSPEED_KMH=12.5\nMIN_VALUE=0.3\n")),
        Some(format!("{t}[LOW_SPEED_FF]\nSPEED_KMH=7\n")),
        Some(format!("{t}[LOW_SPEED_FF]\nMIN_VALUE=0.7\n")),
        Some(format!("{t}[LOW_SPEED_FF]\n")),
        Some(format!("{t}[LOW_SPEED_FF]\nSPEED_KMH=0\nMIN_VALUE=0.2\n")),
        Some(format!("{t}[LOW_SPEED_FF]\nSPEED_KMH=-5\nMIN_VALUE=-0.5\n")),
        Some(format!("{t}[LOW_SPEED_FF]\nSPEED_KMH= 1e2 \nMIN_VALUE=.25 ; a comment\n")),
        Some(format!("{t}[LOW_SPEED_FF]\nSPEED_KMH=3\nSPEED_KMH=9\nMIN_VALUE=0.01\n")),
        Some(t.to_string()),
        Some(String::new()),
        None,
    ];
    let mut rng = Rng(0x7233);
    for _ in 0..40 {
        let mut text = t.to_string();
        if rng.next() % 4 != 0 {
            let _ = write!(text, "[FF_EXPERIMENTAL]\nENABLE_GYRO={}\n", rng.next() % 5);
        }
        if rng.next() % 4 != 0 {
            let _ = write!(text, "[LOW_SPEED_FF]\nSPEED_KMH={}\nMIN_VALUE={}\n", rng.float(-10.0, 400.0), rng.float(-1.0, 2.0));
        }
        files.push(Some(text));
    }
    let mut out = String::new();
    for (n, file) in files.iter().enumerate() {
        match file {
            Some(text) => std::fs::write(path, text).map_err(|e| e.to_string())?,
            None => {
                let _ = std::fs::remove_file(path);
            }
        }
        let engine = new_engine(acs, 0);
        let game = (rd::<f32>(engine, 0x148), rd::<f32>(engine, 0x13c), rd::<f32>(engine, 0x140));
        let ours = ff_physics_keys(&IniReader::load(path)?)?;
        let bits = |v: (f32, f32, f32)| [v.0.to_bits(), v.1.to_bits(), v.2.to_bits()];
        if bits(game) != bits(ours) {
            return Err(format!("ff-keys: DIFFERENT in file {n} ({file:?}): the game {game:?}, ours {ours:?}"));
        }
        let _ = writeln!(out, "{n} {:08x} {:08x} {:08x}", game.0.to_bits(), game.1.to_bits(), game.2.to_bits());
    }
    let gyro_on = out.lines().filter(|l| l.split(' ').nth(1) != Some("00000000")).count();
    let _ = writeln!(out, "ff-keys: IDENTICAL ({} files through the game's PhysicsEngine constructor, {gyro_on} with the gyro on)", files.len());
    Ok(out)
}

/// `CAR_ORACLE_FF=<file>`: the drive's force calls go there.
pub fn start_recording() -> Result<(), String> {
    if let Ok(path) = std::env::var("CAR_ORACLE_FF") {
        let mut file = std::fs::File::create(&path).map_err(|e| format!("{path}: {e}"))?;
        let (min, gain) = damper_keys();
        writeln!(file, "system {min} {gain}").map_err(|e| format!("{path}: {e}"))?;
        *RECORD.lock().unwrap() = Some((file, [0.0; 3], [0.0; 5]));
    }
    Ok(())
}

pub fn recording() -> bool {
    RECORD.lock().unwrap().is_some()
}

/// The car's lock, its speed (`CarControlsInput`) and the steering the device gave back.
pub fn note_input(input: [f32; 3]) {
    if let Some(r) = RECORD.lock().unwrap().as_mut() {
        r.1 = input;
    }
}

pub fn note_vibrations(v: [f32; 5]) {
    if let Some(r) = RECORD.lock().unwrap().as_mut() {
        r.2 = v;
    }
}

/// One `sendFF` of the car: `car <force> <damper> <gain> <lock> <speed> <steer> <5 vibrations>`.
pub fn record(force: f32, damper: f32, gain: f32) {
    if let Some((file, input, v)) = RECORD.lock().unwrap().as_mut() {
        let mut line = format!("car {:08x} {:08x} {:08x}", force.to_bits(), damper.to_bits(), gain.to_bits());
        input.iter().chain(v.iter()).for_each(|x| write!(line, " {:08x}", x.to_bits()).unwrap());
        writeln!(file, "{line}").expect("the force recording");
    }
}

/// Task F3: one `setEngineRPM` of the car: `rpm <rpm> <first light> <red line>`.
pub fn record_rpm(rpm: f32, first: f32, red_line: f32) {
    if let Some((file, _, _)) = RECORD.lock().unwrap().as_mut() {
        writeln!(file, "rpm {:08x} {:08x} {:08x}", rpm.to_bits(), first.to_bits(), red_line.to_bits()).expect("the force recording");
    }
}

/// `IDirectInputDevice8::Escape(DIEFFESCAPE*)`: `esc <dwSize> <dwCommand> <cbInBuffer>
/// <lpvOutBuffer> <cbOutBuffer> <the in-buffer's bytes>`.
extern "system" fn escape(_this: *mut u8, e: *const u8) -> i32 {
    let line = unsafe {
        let (input, n) = (rd::<*const u8>(e, 8), rd::<u32>(e, 0x10));
        let bytes: String = (0..n as usize).map(|k| format!("{:02x}", *input.add(k))).collect();
        format!("esc {} {} {n} {} {} {bytes}", rd::<u32>(e, 0), rd::<u32>(e, 4), rd::<usize>(e, 0x18), rd::<u32>(e, 0x20))
    };
    SENT.lock().unwrap().push(line);
    0
}

/// `IDirectInputEffect::SetParameters(DIEFFECT*, flags)`: the constant force's magnitude
/// (`DICONSTANTFORCE` behind `lpvTypeSpecificParams`, +0x40), or the damper's `DICONDITION` and
/// `dwGain` (+0x10). The rest of the damper's `DIEFFECT` must be what `dinput.rs` sends.
extern "system" fn set_parameters(this: *mut u8, effect: *const u8, flags: u32) -> i32 {
    let line = unsafe {
        if this as usize == *DAMPER.lock().unwrap() {
            // dwSize, dwFlags (DIEFF_CARTESIAN | DIEFF_OBJECTOFFSETS), cAxes, rglDirection, lpEnvelope, cbTypeSpecificParams
            let direction = rd::<*const [i32; 2]>(effect, 0x28);
            let shape = (rd::<u32>(effect, 0), rd::<u32>(effect, 4), rd::<u32>(effect, 0x1c), *direction, rd::<usize>(effect, 0x30), rd::<u32>(effect, 0x38));
            assert_eq!(shape, (0x50, 0x12, 1, [1, 1], 0, 24), "the damper's DIEFFECT");
            let c = rd::<*const [i32; 6]>(effect, 0x40);
            let c: Vec<String> = (*c).iter().map(|x| x.to_string()).collect();
            format!("d{},{}:{flags:x}", c.join(","), rd::<u32>(effect, 0x10))
        } else {
            format!("{}:{flags:x}", *rd::<*const i32>(effect, 0x40))
        }
    };
    SENT.lock().unwrap().push(line);
    0
}

extern "system" fn refuse() -> i32 {
    0x8000_4001_u32 as i32
}

/// `cfg/ff_post_process.ini` of a group (`-`: none), `~` for a line break: every branch of
/// `FFPostProcessor`'s constructor and `getProcessedFF`.
const POST: [&str; 10] = [
    "[HEADER]~ENABLED=0~TYPE=GAMMA~[GAMMA]~VALUE=2~",
    "[HEADER]~ENABLED=1~TYPE=GAMMA~[GAMMA]~VALUE=0.5~",
    "[HEADER]~ENABLED=1~TYPE=GAMMA~[GAMMA]~VALUE=1.7~",
    "[HEADER]~ENABLED=1~TYPE=LUT~[LUT]~CURVE=(|0=0|0.1=0.3|0.5=0.7|1=1|2=1.2|)~",
    "[HEADER]~ENABLED=1~TYPE=LUT~[LUT]~CURVE=(|0=0.2|1=0.9|)~",
    // a curve file that is not there: an empty curve, every force 0
    "[HEADER]~ENABLED=1~TYPE=LUT~[LUT]~CURVE=no_such_file.lut~",
    // no value: gamma 0, every force full strength (or 0)
    "[HEADER]~ENABLED=1~TYPE=GAMMA~",
    // a type it does not know (or in lower case): the type is whatever memory held, zero here
    "[HEADER]~ENABLED=1~TYPE=NONE~",
    "[HEADER]~ENABLED=1~TYPE=gamma~[GAMMA]~VALUE=3~",
    "-",
];

/// A group's settings: `cfg/controls.ini` and `system/cfg/assetto_corsa.ini` (`-`: none), `|`
/// for a line break, and `cfg/ff_post_process.ini` (`POST`).
fn group(rng: &mut Rng, index: usize) -> (String, String, bool, bool, f32, &'static str) {
    if index == 0 {
        // the drive as Assetto Corsa's controls window leaves a wheel, the install's own system
        // file and post-processor file (off)
        let controls = "[STEER]|JOY=0|AXLE=0|LOCK=900|FF_GAIN=1|FILTER_FF=0|[FF_TWEAKS]|MIN_FF=0.05|CENTER_BOOST_GAIN=0|CENTER_BOOST_RANGE=0.1|";
        return (controls.to_string(), "[FORCE_FEEDBACK]|FF_SKIP_STEPS=0|[SOFT_LOCK]|ENABLED=0|".to_string(), false, true, -1.0, "[HEADER]~ENABLED=0~");
    }
    // the first ten settings after the drive take each file once
    let post = if index <= POST.len() { POST[index - 1] } else { *rng.pick(&POST) };
    let mut c = format!(
        "[STEER]|JOY=0|AXLE=0|LOCK={}|FF_GAIN={}|FILTER_FF={}|",
        rng.pick(&["900", "540", "360", "180"]),
        rng.pick(&["1", "0.5", "1.5", "2", "0", "-1", "1000000"]),
        rng.pick(&["0", "0.5"])
    );
    if !rng.next().is_multiple_of(3) {
        write!(
            c,
            "[FF_TWEAKS]|MIN_FF={}|CENTER_BOOST_GAIN={}|CENTER_BOOST_RANGE={}|",
            rng.pick(&["0", "0.05", "0.2"]),
            rng.pick(&["0", "0.5", "-0.3", "2"]),
            rng.pick(&["0.1", "0.3", "0"])
        )
        .unwrap();
    }
    if rng.next().is_multiple_of(2) {
        let g = ["0", "0.3", "1", "-0.5"];
        write!(c, "[FF_ENHANCEMENT]|CURBS={}|ROAD={}|SLIPS={}|ABS={}|", rng.pick(&g), rng.pick(&g), rng.pick(&g), rng.pick(&g)).unwrap();
    }
    if rng.next().is_multiple_of(3) {
        write!(c, "[FF_SKIP_STEPS]|VALUE={}|", rng.pick(&["0", "1", "3"])).unwrap();
    }
    let system = if rng.next().is_multiple_of(8) {
        "-".to_string()
    } else {
        let mut s = format!("[FORCE_FEEDBACK]|FF_SKIP_STEPS={}|", rng.pick(&["0", "2"]));
        match rng.next() % 4 {
            0 => {}
            k => write!(s, "[SOFT_LOCK]|ENABLED={}|", k - 1).unwrap(),
        }
        s
    };
    let gain = *rng.pick(&[-1.0, -1.0, 0.5, 1.3, 0.0]);
    (c, system, index % 8 == 5, index % 10 != 7, gain, post)
}

/// `car_oracle ff-micro`: the tape. A `drive <min> <gain>` line (the drive's damper keys), one
/// `group` line per settings (what the constructor made of them: `ffInterval`, `useSoftLock`, the
/// post-processor's `enabled`, `gamma`, `type`, the curve's points), one `ff` line per `sendFF`
/// (`-`: nothing reached the effects; else what `SENT` lists); floats as hex bits. Task F3: one
/// `led` line per `setEngineRPM` of the drive (`-`, or the escape), and `off` for the destructor's.
pub unsafe fn micro(acs: &Acs, seed: u32, forces: &str, groups: usize, per_group: usize) -> Result<String, String> {
    let calls: Vec<Vec<f32>> = forces
        .lines()
        .filter_map(|l| l.strip_prefix("car "))
        .map(|l| l.split(' ').map(|h| f32::from_bits(u32::from_str_radix(h, 16).expect("hex"))).collect())
        .collect();
    if calls.is_empty() {
        return Err("the force recording has no car lines".to_string());
    }
    let keys = forces.lines().find_map(|l| l.strip_prefix("system ")).ok_or("the force recording has no system line (made before Task F2)")?;
    let cfg = std::path::Path::new("oracle_no_documents/Assetto Corsa/cfg");
    std::fs::create_dir_all(cfg).map_err(|e| e.to_string())?;
    std::fs::create_dir_all("system/cfg").map_err(|e| e.to_string())?;
    std::fs::write("system/cfg/inireaderdocuments.ini", "[FOLDER]\r\nPROGRAM_NAME=Assetto Corsa\r\n").map_err(|e| e.to_string())?;
    let ctor: extern "C" fn(*mut u8) -> *mut u8 = std::mem::transmute(acs.va(VA_DI_CAR_CONTROL));
    let acquire: extern "C" fn(*mut u8, *mut u8, f32, *const u8) = std::mem::transmute(acs.va(VA_ACQUIRE_CONTROLS));
    let set_vibrations: extern "C" fn(*mut u8, *const u8) = std::mem::transmute(acs.va(VA_SET_VIBRATIONS));
    let send_ff: extern "C" fn(*mut u8, f32, f32, f32) = std::mem::transmute(acs.va(VA_SEND_FF));
    // one wheel, listed by the DirectInput singleton (its vector at +0x28)
    let mut di_vtable = vec![refuse as *const () as usize; 40];
    di_vtable[24] = escape as *const () as usize;
    let di_vtable = Box::leak(di_vtable.into_boxed_slice()).as_ptr() as usize;
    let device = acs.alloc(DEVICE_SIZE);
    let com = acs.alloc(8);
    wr(com, 0, di_vtable);
    wr(device, DEVICE_DI, com as usize);
    let list = acs.alloc(8);
    wr(list, 0, device as usize);
    let direct_input = acs.alloc(0x40);
    wr(direct_input, 0x28, list as usize);
    wr(direct_input, 0x30, list as usize + 8);
    wr(direct_input, 0x38, list as usize + 8);
    wr(acs.va(VA_DIRECT_INPUT_SINGLETON) as *mut u8, 0, direct_input as usize);
    // the stand-in effect: SetParameters is slot 6
    let mut effect_vtable = vec![refuse as *const () as usize; 12];
    effect_vtable[6] = set_parameters as *const () as usize;
    let effect_vtable = Box::leak(effect_vtable.into_boxed_slice()).as_ptr() as usize;
    let effect = acs.alloc(8);
    wr(effect, 0, effect_vtable);
    let damper = acs.alloc(8);
    wr(damper, 0, effect_vtable);
    *DAMPER.lock().unwrap() = damper as usize;
    let sidewinder: Vec<u16> = SIDEWINDER.encode_utf16().chain([0]).collect();
    let sidewinder_text = acs.alloc(2 * sidewinder.len());
    sidewinder_text.copy_from_nonoverlapping(sidewinder.as_ptr().cast(), 2 * sidewinder.len());
    let mut rng = Rng(seed as u64 ^ 0x4631_4642);
    let controls = acs.alloc(C_SIZE);
    let input = acs.alloc(8);
    let vibrations = acs.alloc(0x14);
    KEYS.store(0, std::sync::atomic::Ordering::Relaxed);
    let mut tape = format!("drive {keys} -> -\n");
    let mut at = 0usize;
    let mut last_wheel = std::ptr::null_mut();
    for index in 0..groups {
        let (c, system, named, enabled, gain, post) = group(&mut rng, index);
        std::fs::write(cfg.join("controls.ini"), c.replace('|', "\r\n")).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(cfg.join("ff_post_process.ini"));
        if post != "-" {
            std::fs::write(cfg.join("ff_post_process.ini"), post.replace('~', "\r\n")).map_err(|e| e.to_string())?;
        }
        let _ = std::fs::remove_file("system/cfg/assetto_corsa.ini");
        if system != "-" {
            std::fs::write("system/cfg/assetto_corsa.ini", system.replace('|', "\r\n")).map_err(|e| e.to_string())?;
        }
        // the device's name (an empty std::wstring, or the SideWinder's)
        if named {
            wr(device, DEVICE_NAME, sidewinder_text as usize);
            wr(device, DEVICE_NAME + 0x10, SIDEWINDER.len());
            wr(device, DEVICE_NAME + 0x18, SIDEWINDER.len());
        } else {
            device.add(DEVICE_NAME).write_bytes(0, 0x20);
            wr(device, DEVICE_NAME + 0x18, 7usize);
        }
        device.write_bytes(0, DEVICE_DI - 8);
        let wheel = acs.alloc(D_SIZE);
        ctor(wheel);
        last_wheel = wheel;
        if rd::<*mut u8>(wheel, D_STEER_DEVICE) != device {
            return Err(format!("group {index}: the steering is not bound to the wheel"));
        }
        // (the licence check) and the force effect the constructor's initFF could not make
        wr(wheel, D_VALIDATED, 1u8);
        wr(wheel, D_FF_ENABLED, enabled as u8);
        wr(device, DEVICE_CONSTANT_FORCE, effect as usize);
        wr(device, DEVICE_DAMPER, damper as usize);
        // as a new device: neither started, the last damper 0
        wr(device, DEVICE_FF_STARTED, 0u16);
        wr(device, DEVICE_LAST_DAMP_GAIN, 0f32);
        // FFPostProcessor: enabled, gamma, type, the curve (its points: two std::vector<float> at +0x8, +0x20)
        let p = wheel.add(D_POST_PROCESSOR);
        let floats = |at: usize| {
            let (first, last) = (rd::<*const f32>(p, at), rd::<*const f32>(p, at + 8));
            (0..(last as usize - first as usize) / 4).map(|k| format!("{:08x}", (*first.add(k)).to_bits())).collect::<Vec<_>>().join(",")
        };
        writeln!(
            tape,
            "group {c} # {system} # {} # {} # {post} -> {} {} {} {:08x} {} {} {}",
            if named { SIDEWINDER } else { "-" },
            enabled as u8,
            rd::<i32>(wheel, D_FF_INTERVAL),
            rd::<u8>(wheel, D_USE_SOFT_LOCK),
            rd::<u8>(p, 0),
            rd::<f32>(p, 4).to_bits(),
            rd::<i32>(p, 8),
            floats(0x10 + 0x8),
            floats(0x10 + 0x20)
        )
        .unwrap();
        let n = if index == 0 { calls.len() } else { per_group };
        if index > 0 {
            at = (rng.next() % calls.len() as u64) as usize;
        }
        for k in 0..n {
            let call = &calls[(at + k) % calls.len()];
            let (mut force, damper, mut user_gain, lock, speed, mut steer) = (call[0], call[1], call[2], call[3], call[4], call[5]);
            let v: [f32; 5] = std::array::from_fn(|j| call[6 + j]);
            if index > 0 {
                if gain >= 0.0 {
                    user_gain = gain;
                }
                // the wheel turned anywhere (past the car's lock too), now and then a much stronger force
                if rng.next().is_multiple_of(5) {
                    steer = rng.float(-1.0, 1.0);
                }
                if rng.next().is_multiple_of(50) {
                    force *= rng.float(-5.0, 5.0);
                }
            }
            // the axis as DirectInput gives it, and the call's controls
            wr(device, 0, steer);
            wr(input, 0, lock);
            wr(input, 4, speed);
            controls.write_bytes(0, C_SIZE);
            acquire(wheel, controls, 0.003, input);
            for (j, x) in v.iter().enumerate() {
                wr(vibrations, 4 * j, *x);
            }
            set_vibrations(wheel, vibrations);
            SENT.lock().unwrap().clear();
            send_ff(wheel, force, damper, user_gain);
            let sent = std::mem::take(&mut *SENT.lock().unwrap());
            write!(tape, "ff").unwrap();
            for x in [force, damper, user_gain, lock, speed, steer].iter().chain(v.iter()) {
                write!(tape, " {:08x}", x.to_bits()).unwrap();
            }
            writeln!(tape, " -> {}", if sent.is_empty() { "-".to_string() } else { sent.join(" ") }).unwrap();
        }
    }
    // Task F3: the rev lights (the settings do not touch them), from a new device's counter
    let rpms: Vec<Vec<f32>> = forces
        .lines()
        .filter_map(|l| l.strip_prefix("rpm "))
        .map(|l| l.split(' ').map(|h| f32::from_bits(u32::from_str_radix(h, 16).expect("hex"))).collect())
        .collect();
    if rpms.is_empty() {
        return Err("the force recording has no rpm lines (made before Task F3)".to_string());
    }
    let set_engine_rpm: extern "C" fn(*mut u8, f32, f32, f32) = std::mem::transmute(acs.va(VA_SET_ENGINE_RPM));
    let dtor: extern "C" fn(*mut u8) = std::mem::transmute(acs.va(VA_INPUT_DEVICE_DTOR));
    wr(device, DEVICE_LIGHT_COUNTER, 0i32);
    let lit = |tape: &mut String, given: String, call: &dyn Fn()| {
        SENT.lock().unwrap().clear();
        call();
        let sent = std::mem::take(&mut *SENT.lock().unwrap());
        writeln!(tape, "{given} -> {}", if sent.is_empty() { "-".to_string() } else { sent.join(" ") }).unwrap();
    };
    for r in &rpms {
        let given = format!("led {:08x} {:08x} {:08x}", r[0].to_bits(), r[1].to_bits(), r[2].to_bits());
        lit(&mut tape, given, &|| set_engine_rpm(last_wheel, r[0], r[1], r[2]));
    }
    // the destructor frees the name: an empty one (the effects' Stop and Release are refused)
    device.add(DEVICE_NAME).write_bytes(0, 0x20);
    wr(device, DEVICE_NAME + 0x18, 7usize);
    lit(&mut tape, "off".to_string(), &|| dtor(device));
    Ok(tape)
}
