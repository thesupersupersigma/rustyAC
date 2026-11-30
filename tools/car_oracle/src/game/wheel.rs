// SPDX-License-Identifier: GPL-3.0-or-later

//! Task I1: the wheel's car control. The game's own `DICarControl` constructor 0x14007ddd0 (it
//! reads `cfg/controls.ini`, `[SHIFTER]` among it), `acquireControls` 0x14007fe70 and
//! `onAutoShifterChanged` 0x140080e20 on three made-up DirectInput devices (a wheel, pedals, an
//! H-pattern shifter), written to a tape: the settings, what went in and what came out. The port
//! lives in `rustyac-game`, which this crate does not build; its example `wheel_check` plays the
//! tape through the port.

use std::fmt::Write as _;

use super::*;

const VA_DI_CAR_CONTROL: usize = 0x1_4007_ddd0; // DICarControl()
const VA_ACQUIRE_CONTROLS: usize = 0x1_4007_fe70; // acquireControls(CarControls*, float, CarControlsInput*)
const VA_ON_AUTO_SHIFTER_CHANGED: usize = 0x1_4008_0e20;
const VA_DIRECT_INPUT_SINGLETON: usize = 0x1_4155_a5f8; // DirectInput::m_singleton

// DICarControl
const D_SIZE: usize = 0xb50;
const D_SHIFTER: usize = 0xa20;
const D_CURRENT_LOCK: usize = 0xb2c;
const D_UP_ACCUMULATOR: usize = 0xb34;
const D_DN_ACCUMULATOR: usize = 0xb40;

// CarControls (52 bytes), as in `pad`
const C_SIZE: usize = 0x34;
const C_GEAR: usize = 0x8;
const C_SUPPORTED: usize = 0xc;
const C_HAND_BRAKE: usize = 0x10;
const C_GAS: usize = 0x24;
const C_BRAKE: usize = 0x28;
const C_STEER: usize = 0x2c;
const C_CLUTCH: usize = 0x30;
/// The flags the wheel writes whatever the gearbox (gearUp, gearDn come before them): drs, kers,
/// brakeBalanceUp, brakeBalanceDn, absUp, absDn, tcUp, tcDn, engineBrakeUp, engineBrakeDn,
/// MGUKDeliveryUp, MGUKDeliveryDn, MGUKRecoveryUp, MGUKRecoveryDn, MGUHMode.
const C_FLAGS: [usize; 15] = [0x2, 0x3, 0x4, 0x5, 0x14, 0x15, 0x16, 0x17, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e, 0x1f, 0x20];

/// `InputDevice`: 8 axes, 128 buttons, 4 hats, then its pointers.
const DEVICE_SIZE: usize = 0x100;
const DEVICE_BUTTONS: usize = 0x20;
const DEVICE_POVS: usize = 0xa0;
const DEVICE_DI: usize = 0xb8;
const DEVICE_NAME: usize = 0xe0;

const BUTTONS: [&str; 19] = [
    "GEARUP",
    "GEARDN",
    "BALANCEUP",
    "BALANCEDN",
    "KERS",
    "DRS",
    "ABSUP",
    "ABSDN",
    "TCUP",
    "TCDN",
    "TURBOUP",
    "TURBODN",
    "ENGINE_BRAKE_UP",
    "ENGINE_BRAKE_DN",
    "MGUK_DELIVERY_UP",
    "MGUK_DELIVERY_DN",
    "MGUK_RECOVERY_UP",
    "MGUK_RECOVERY_DN",
    "MGUH_MODE",
];

pub use super::pad::overrides;
use super::pad::{Rng, KEYS};

/// `IDirectInputDevice8W`'s `SetProperty` and `CreateEffect`: refused (no force feedback here).
extern "system" fn refuse() -> i32 {
    0x8000_4001_u32 as i32
}

/// One group's controls.ini (`|` for a line break). The shifter: on in three groups of four, its
/// gears mostly on buttons 8 to 15, some unbound, missing, twice on one button or outside the
/// buttons (the axes before them, the hats behind them).
fn group(rng: &mut Rng, index: usize) -> String {
    let mut ini = String::new();
    let joy = |rng: &mut Rng, usual: i32| if rng.next().is_multiple_of(10) { (rng.next() % 5) as i32 - 1 } else { usual };
    write!(
        ini,
        "[STEER]|JOY={}|AXLE=0|SCALE={}|LOCK={}|STEER_GAMMA={}|STEER_FILTER={}|SPEED_SENSITIVITY={}|DEBOUNCING_MS={}",
        joy(rng, 0),
        rng.pick(&["1", "-1", "0", "0.5"]),
        rng.pick(&["900", "360", "0", "540"]),
        rng.pick(&["1", "2", "0", "0.7"]),
        rng.pick(&["0", "0.5", "1"]),
        rng.pick(&["0", "0.1"]),
        rng.pick(&["0", "20", "50"]),
    )
    .unwrap();
    for (section, axle) in [("THROTTLE", 1), ("BRAKES", 2), ("CLUTCH", 3), ("HANDBRAKE", 4)] {
        if section == "HANDBRAKE" && rng.next().is_multiple_of(4) {
            continue;
        }
        let (min, max) = *rng.pick(&[("-1", "1"), ("1", "-1"), ("-0.5", "0.5"), ("0", "0")]);
        let axle = if rng.next().is_multiple_of(8) { -1 } else { axle };
        write!(ini, "|[{section}]|JOY={}|AXLE={axle}|MIN={min}|MAX={max}", joy(rng, 1)).unwrap();
        match section {
            "BRAKES" => write!(ini, "|GAMMA={}", rng.pick(&["1", "2.4", "0"])).unwrap(),
            "HANDBRAKE" => write!(ini, "|BUTTON=20|KEY=0x58").unwrap(),
            _ => {}
        }
    }
    if rng.next() % 3 > 0 {
        write!(ini, "|[ADVANCED]|COMBINE_WITH_KEYBOARD_CONTROL={}", rng.next() % 2).unwrap();
    }
    for (n, section) in BUTTONS.into_iter().enumerate() {
        if rng.next().is_multiple_of(9) {
            continue; // a section missing
        }
        let button = if rng.next().is_multiple_of(8) { -1 } else { n as i32 % 8 };
        let key = if rng.next().is_multiple_of(4) { "-1".to_string() } else { format!("0x{:X}", 0x41 + n) };
        write!(ini, "|[{section}]|JOY={}|BUTTON={button}|KEY={key}", joy(rng, 0)).unwrap();
    }
    match index % 8 {
        6 => {} // no section
        active => {
            write!(ini, "|[SHIFTER]|ACTIVE={}|JOY={}", (active != 7) as u8, joy(rng, 2)).unwrap();
            for gear in ["GEAR_1", "GEAR_2", "GEAR_3", "GEAR_4", "GEAR_5", "GEAR_6", "GEAR_7", "GEAR_R"].into_iter().enumerate() {
                let usual = 8 + gear.0 as i32;
                let button = match rng.next() % 24 {
                    0 => continue,
                    1 | 2 => -1,
                    3 => 8,
                    4 => -32 + (rng.next() % 31) as i32,
                    5 => 128 + (rng.next() % 16) as i32,
                    _ => usual,
                };
                write!(ini, "|{}={button}", gear.1).unwrap();
            }
        }
    }
    ini.push('|');
    ini
}

/// `car_oracle wheel-micro`: the tape. One `wheel` line per group of 500 calls (its settings
/// and what `initShifter` made of them), one `step` line per call; floats as hex bits.
pub unsafe fn micro(acs: &Acs, seed: u32, steps: usize) -> Result<String, String> {
    let mut tape = String::new();
    let cfg = std::path::Path::new("oracle_no_documents/Assetto Corsa/cfg");
    std::fs::create_dir_all(cfg).map_err(|e| e.to_string())?;
    std::fs::create_dir_all("system/cfg").map_err(|e| e.to_string())?;
    std::fs::write("system/cfg/inireaderdocuments.ini", "[FOLDER]\r\nPROGRAM_NAME=Assetto Corsa\r\n").map_err(|e| e.to_string())?;
    std::fs::write("system/cfg/assetto_corsa.ini", "[FORCE_FEEDBACK]\r\nFF_SKIP_STEPS=0\r\n").map_err(|e| e.to_string())?;
    let ctor: extern "C" fn(*mut u8) -> *mut u8 = std::mem::transmute(acs.va(VA_DI_CAR_CONTROL));
    let acquire: extern "C" fn(*mut u8, *mut u8, f32, *const u8) = std::mem::transmute(acs.va(VA_ACQUIRE_CONTROLS));
    let auto_shifter: extern "C" fn(*mut u8, u8) = std::mem::transmute(acs.va(VA_ON_AUTO_SHIFTER_CHANGED));
    // the devices, and the DirectInput that lists them (its vector at +0x28)
    let di_vtable = Box::leak(vec![refuse as *const () as usize; 40].into_boxed_slice()).as_ptr() as usize;
    let devices: Vec<*mut u8> = (0..3)
        .map(|_| {
            let device = acs.alloc(DEVICE_SIZE);
            let com = acs.alloc(8);
            wr(com, 0, di_vtable);
            wr(device, DEVICE_DI, com as usize);
            wr(device, DEVICE_NAME + 0x18, 7usize); // an empty std::wstring
            device
        })
        .collect();
    let list = acs.alloc(8 * devices.len());
    for (n, device) in devices.iter().enumerate() {
        wr(list, 8 * n, *device as usize);
    }
    let direct_input = acs.alloc(0x40);
    wr(direct_input, 0x28, list as usize);
    wr(direct_input, 0x30, list as usize + 8 * devices.len());
    wr(direct_input, 0x38, list as usize + 8 * devices.len());
    wr(acs.va(VA_DIRECT_INPUT_SINGLETON) as *mut u8, 0, direct_input as usize);
    let mut rng = Rng(seed as u64 ^ 0x4931_4831);
    let controls = acs.alloc(C_SIZE);
    let input = acs.alloc(8);
    let mut wheel = std::ptr::null_mut();
    let mut states = [[0u8; DEVICE_DI - 8]; 3];
    for step in 0..steps {
        if step % 500 == 0 {
            let ini = group(&mut rng, step / 500);
            std::fs::write(cfg.join("controls.ini"), ini.replace('|', "\r\n")).map_err(|e| e.to_string())?;
            wheel = acs.alloc(D_SIZE);
            ctor(wheel);
            let shifter = wheel.add(D_SHIFTER);
            write!(tape, "wheel {ini} -> {} {} {}", rd::<u8>(shifter, 0), rd::<u8>(shifter, 1), rd::<i32>(shifter, 4)).unwrap();
            for gear in 0..8 {
                write!(tape, " {}", rd::<i32>(shifter, 8 + 4 * gear)).unwrap();
            }
            tape.push('\n');
            wr(controls, C_SUPPORTED, (step / 500 % 3 != 2) as u8);
            // the axes before they have moved
            states = [[0; DEVICE_DI - 8]; 3];
        }
        // the aid, switched now and then (and always set at the start, as the game's session does)
        let aid = if step % 500 == 0 || rng.next().is_multiple_of(40) { (rng.next().is_multiple_of(4)) as i32 } else { -1 };
        if aid >= 0 {
            auto_shifter(wheel, aid as u8);
        }
        // the devices: axes that move now and then, the buttons, one hat
        for (n, state) in states.iter_mut().enumerate() {
            for axis in 0..8 {
                if step % 500 > 20 && rng.next().is_multiple_of(3) {
                    let value = match rng.next() % 6 {
                        0 => -1.0,
                        1 => 1.0,
                        2 => 0.0,
                        _ => ((rng.next() % 20001) as i32 - 10000) as f32 * 0.0001,
                    };
                    state[4 * axis..4 * axis + 4].copy_from_slice(&value.to_le_bytes());
                }
            }
            state[DEVICE_BUTTONS..DEVICE_POVS].fill(0);
            if n == 2 {
                // the lever: neutral, one gear, rarely two
                match rng.next() % 8 {
                    0 | 1 => {}
                    2 => (0..2).for_each(|_| state[DEVICE_BUTTONS + 8 + (rng.next() % 8) as usize] = 0x80),
                    _ => state[DEVICE_BUTTONS + 8 + (rng.next() % 8) as usize] = 0x80,
                }
            }
            if rng.next().is_multiple_of(4) {
                state[DEVICE_BUTTONS + (rng.next() % 8) as usize] = 0x80;
                state[DEVICE_BUTTONS + 20] = (rng.next() % 2) as u8 * 0x80;
            }
            let hat = *rng.pick(&[u32::MAX, 0, 4500, 27000]);
            state[DEVICE_POVS..DEVICE_POVS + 4].copy_from_slice(&hat.to_le_bytes());
            state[DEVICE_POVS + 4..DEVICE_POVS + 16].fill(if hat == 0 { 0 } else { 0xff });
            devices[n].copy_from_nonoverlapping(state.as_ptr(), state.len());
        }
        let keys = if rng.next().is_multiple_of(2) { 0 } else { (rng.next() & rng.next() & 0xff_ffff) as u32 };
        KEYS.store(keys, std::sync::atomic::Ordering::Relaxed);
        let lock = *rng.pick(&[180.0f32, 360.0, 450.0, 900.0]);
        let speed = if rng.next().is_multiple_of(4) { 0.0 } else { rng.float(0.0, 90.0) };
        wr(input, 0, lock);
        wr(input, 4, speed);
        // a flag the call does not write keeps what is there: the paddles' 0 or 1, 5a elsewhere
        wr(controls, 0, (rng.next() % 2) as u8);
        wr(controls, 1, (rng.next() % 2) as u8);
        wr(controls, C_GEAR, 77i32);
        for at in C_FLAGS {
            wr(controls, at, 0x5au8);
        }
        let paddles_in = [rd::<u8>(controls, 0), rd::<u8>(controls, 1)];
        let steer_in: f32 = rd(controls, C_STEER);
        acquire(wheel, controls, 0.003, input);
        write!(tape, "step {aid} {} {keys:x} {:08x} {:08x} {:08x} {}{}", rd::<u8>(controls, C_SUPPORTED), lock.to_bits(), speed.to_bits(), steer_in.to_bits(), paddles_in[0], paddles_in[1]).unwrap();
        for state in &states {
            tape.push(' ');
            state.iter().for_each(|b| write!(tape, "{b:02x}").unwrap());
        }
        write!(tape, " -> {} {}{}", rd::<i32>(controls, C_GEAR), rd::<u8>(controls, 0), rd::<u8>(controls, 1)).unwrap();
        for at in [C_STEER, C_GAS, C_BRAKE, C_CLUTCH, C_HAND_BRAKE] {
            write!(tape, " {:08x}", rd::<u32>(controls, at)).unwrap();
        }
        let flags: String = C_FLAGS.iter().map(|at| format!("{:02x}", rd::<u8>(controls, *at))).collect();
        writeln!(
            tape,
            " {flags} {} {:08x} {:08x} {:08x}",
            rd::<u8>(wheel, D_SHIFTER),
            rd::<u32>(wheel, D_CURRENT_LOCK),
            rd::<u32>(wheel, D_UP_ACCUMULATOR),
            rd::<u32>(wheel, D_DN_ACCUMULATOR),
        )
        .unwrap();
    }
    Ok(tape)
}
