// SPDX-License-Identifier: GPL-3.0-or-later

//! Task F1: the wheel's force out of the game's own chain. A drive (`car_oracle run` with
//! `CAR_ORACLE_FF=<file>`) records what the game's car hands its controls device each time it
//! sends a force (`Car::pollControls` -> `sendFF(force, damper, userGain)`, with the device's
//! last `CarControlsInput` and `setVibrations`); `ff-micro` then feeds those calls to the game's
//! own `DICarControl` (constructor 0x14007ddd0 on made-up `cfg/controls.ini` and
//! `system/cfg/assetto_corsa.ini` files, `acquireControls` 0x14007fe70, `setVibrations`
//! 0x140081010, `sendFF` 0x140080e40 -> `InputDevice::sendFF` 0x14023f9b0) on a made-up
//! DirectInput wheel whose constant-force effect is a stand-in: what reaches its
//! `SetParameters` (the magnitude and the flags) goes on the tape. The port lives in
//! `rustyac-game`, which this crate does not build; its example `ffb_check` plays the tape.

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

// DICarControl
const D_SIZE: usize = 0xb50;
const D_FF_ENABLED: usize = 0x8; // ICarControlsProvider::ffEnabled
const D_USE_SOFT_LOCK: usize = 0xa84;
const D_VALIDATED: usize = 0xb18;
const D_FF_INTERVAL: usize = 0xb24;
const D_STEER_DEVICE: usize = 0x48; // steer.device

// InputDevice
const DEVICE_SIZE: usize = 0x100;
const DEVICE_DI: usize = 0xb8;
const DEVICE_CONSTANT_FORCE: usize = 0xb0; // lpFFConstantForce (lpFFDamp +0xc0 stays null)
const DEVICE_NAME: usize = 0xe0; // std::wstring

const C_SIZE: usize = 0x34;
const SIDEWINDER: &str = "SideWinder Force Feedback Wheel (USB)";

/// The drive's recording: the file, and the device's last input and vibrations.
static RECORD: Mutex<Option<(std::fs::File, [f32; 3], [f32; 5])>> = Mutex::new(None);
/// What the stand-in effect was given: (magnitude, flags).
static SENT: Mutex<Vec<(i32, u32)>> = Mutex::new(Vec::new());

/// `CAR_ORACLE_FF=<file>`: the drive's force calls go there.
pub fn start_recording() -> Result<(), String> {
    if let Ok(path) = std::env::var("CAR_ORACLE_FF") {
        let file = std::fs::File::create(&path).map_err(|e| format!("{path}: {e}"))?;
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

/// `IDirectInputEffect::SetParameters(DIEFFECT*, flags)`: the constant force's magnitude
/// (`DICONSTANTFORCE` behind `lpvTypeSpecificParams`, +0x40).
extern "system" fn set_parameters(_this: *mut u8, effect: *const u8, flags: u32) -> i32 {
    let magnitude = unsafe { *rd::<*const i32>(effect, 0x40) };
    SENT.lock().unwrap().push((magnitude, flags));
    0
}

extern "system" fn refuse() -> i32 {
    0x8000_4001_u32 as i32
}

/// A group's settings: `cfg/controls.ini` and `system/cfg/assetto_corsa.ini` (`-`: none), `|`
/// for a line break.
fn group(rng: &mut Rng, index: usize) -> (String, String, bool, bool, f32) {
    if index == 0 {
        // the drive as Assetto Corsa's controls window leaves a wheel, the install's own system file
        let controls = "[STEER]|JOY=0|AXLE=0|LOCK=900|FF_GAIN=1|FILTER_FF=0|[FF_TWEAKS]|MIN_FF=0.05|CENTER_BOOST_GAIN=0|CENTER_BOOST_RANGE=0.1|";
        return (controls.to_string(), "[FORCE_FEEDBACK]|FF_SKIP_STEPS=0|[SOFT_LOCK]|ENABLED=0|".to_string(), false, true, -1.0);
    }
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
    (c, system, index % 8 == 5, index % 10 != 7, gain)
}

/// `car_oracle ff-micro`: the tape. One `group` line per settings (what the constructor made of
/// them: `ffInterval`, `useSoftLock`), one `ff` line per `sendFF` (`-`: nothing reached the
/// effect; else `<magnitude>:<flags>`); floats as hex bits.
pub unsafe fn micro(acs: &Acs, seed: u32, forces: &str, groups: usize, per_group: usize) -> Result<String, String> {
    let calls: Vec<Vec<f32>> = forces
        .lines()
        .filter_map(|l| l.strip_prefix("car "))
        .map(|l| l.split(' ').map(|h| f32::from_bits(u32::from_str_radix(h, 16).expect("hex"))).collect())
        .collect();
    if calls.is_empty() {
        return Err("the force recording has no car lines".to_string());
    }
    let cfg = std::path::Path::new("oracle_no_documents/Assetto Corsa/cfg");
    std::fs::create_dir_all(cfg).map_err(|e| e.to_string())?;
    std::fs::create_dir_all("system/cfg").map_err(|e| e.to_string())?;
    std::fs::write("system/cfg/inireaderdocuments.ini", "[FOLDER]\r\nPROGRAM_NAME=Assetto Corsa\r\n").map_err(|e| e.to_string())?;
    let ctor: extern "C" fn(*mut u8) -> *mut u8 = std::mem::transmute(acs.va(VA_DI_CAR_CONTROL));
    let acquire: extern "C" fn(*mut u8, *mut u8, f32, *const u8) = std::mem::transmute(acs.va(VA_ACQUIRE_CONTROLS));
    let set_vibrations: extern "C" fn(*mut u8, *const u8) = std::mem::transmute(acs.va(VA_SET_VIBRATIONS));
    let send_ff: extern "C" fn(*mut u8, f32, f32, f32) = std::mem::transmute(acs.va(VA_SEND_FF));
    // one wheel, listed by the DirectInput singleton (its vector at +0x28)
    let di_vtable = Box::leak(vec![refuse as *const () as usize; 40].into_boxed_slice()).as_ptr() as usize;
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
    let sidewinder: Vec<u16> = SIDEWINDER.encode_utf16().chain([0]).collect();
    let sidewinder_text = acs.alloc(2 * sidewinder.len());
    sidewinder_text.copy_from_nonoverlapping(sidewinder.as_ptr().cast(), 2 * sidewinder.len());
    let mut rng = Rng(seed as u64 ^ 0x4631_4642);
    let controls = acs.alloc(C_SIZE);
    let input = acs.alloc(8);
    let vibrations = acs.alloc(0x14);
    KEYS.store(0, std::sync::atomic::Ordering::Relaxed);
    let mut tape = String::new();
    let mut at = 0usize;
    for index in 0..groups {
        let (c, system, named, enabled, gain) = group(&mut rng, index);
        std::fs::write(cfg.join("controls.ini"), c.replace('|', "\r\n")).map_err(|e| e.to_string())?;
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
        if rd::<*mut u8>(wheel, D_STEER_DEVICE) != device {
            return Err(format!("group {index}: the steering is not bound to the wheel"));
        }
        // (the licence check) and the force effect the constructor's initFF could not make
        wr(wheel, D_VALIDATED, 1u8);
        wr(wheel, D_FF_ENABLED, enabled as u8);
        wr(device, DEVICE_CONSTANT_FORCE, effect as usize);
        wr(device, 0xc8, 0u8); // isFFStarted
        writeln!(
            tape,
            "group {c} # {system} # {} # {} -> {} {}",
            if named { SIDEWINDER } else { "-" },
            enabled as u8,
            rd::<i32>(wheel, D_FF_INTERVAL),
            rd::<u8>(wheel, D_USE_SOFT_LOCK)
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
            let out: Vec<String> = sent.iter().map(|(m, f)| format!("{m}:{f:x}")).collect();
            writeln!(tape, " -> {}", if out.is_empty() { "-".to_string() } else { out.join(",") }).unwrap();
        }
    }
    Ok(tape)
}
