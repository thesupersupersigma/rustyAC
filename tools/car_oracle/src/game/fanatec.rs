// SPDX-License-Identifier: GPL-3.0-or-later

//! Task F3: the game's own `FanatecUpdater` (constructor 0x140099f70, `update` 0x14009a610,
//! destructor 0x14009a520) on a stand-in for Fanatec's SDK. `FSDeviceEnumerator::EnumerateInstance`
//! 0x1401dde00 is patched to hand out made-up devices whose interfaces (`IFSDevice`,
//! `IFSCmdLedRevs`, `IFSCmdLedSevenSegmentDisplayThreeDigits`, `IFSCmdWheel`) log every call. Each
//! case writes a `system/cfg/fanatec.ini` (or none), lists devices, sets `Speed::useMPH`, and runs
//! frames of a made-up car through `update`, then the destructor. The tape (`fanatec.tape`):
//! `case <ini> # <devices> # <caps> <answers> <led count> # <mph> -> <calls> | <fields>`, then
//! `frame <dt> <rpm> <gear> <speed> <limiter> <max gear> -> <calls> | <fields>`, then
//! `end -> <calls>`; floats as hex bits. The port's `fanatec_check` example plays it.

use std::fmt::Write as _;
use std::sync::Mutex;

use super::pad::Rng;
use super::*;

const VA_CTOR: usize = 0x1_4009_9f70;
const VA_UPDATE: usize = 0x1_4009_a610;
const VA_DTOR: usize = 0x1_4009_a520;
const VA_ENUMERATE: usize = 0x1_401d_de00; // FSDeviceEnumerator::EnumerateInstance(int)
const VA_USE_MPH: usize = 0x1_4155_a5ae; // Speed::useMPH

const U_SIZE: usize = 0xb0;
const CAR_SIZE: usize = 0xe50;

/// Every call the stand-ins were given, in order.
static CALLS: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// The case's devices: (the object, its name), and the matching device's answers.
static DEVICES: Mutex<Vec<(usize, String)>> = Mutex::new(Vec::new());
static ANSWERS: Mutex<(u32, [bool; 4], i32)> = Mutex::new((0, [false; 4], 0));
/// The interfaces' objects: rev lights, display, wheel.
static OBJECTS: Mutex<[usize; 3]> = Mutex::new([0; 3]);

fn log(text: String) {
    CALLS.lock().unwrap().push(text);
}

extern "C" fn enumerate(index: i32) -> usize {
    log(format!("enum{index}"));
    DEVICES.lock().unwrap().get(index as usize).map_or(0, |d| d.0)
}

extern "C" fn query(_this: usize, kind: u32, out: *mut usize) -> i32 {
    log(format!("q{kind}"));
    let (_, answers, _) = *ANSWERS.lock().unwrap();
    let objects = *OBJECTS.lock().unwrap();
    let object = match kind {
        5 if answers[0] => objects[0],
        6 if answers[1] => objects[0],
        4 if answers[2] => objects[1],
        8 if answers[3] => objects[2],
        _ => 0,
    };
    unsafe { *out = object };
    if object == 0 {
        0x8000_4002_u32 as i32
    } else {
        0
    }
}

extern "C" fn device_info(this: usize, info: *mut u16) -> i32 {
    log("info".to_string());
    let devices = DEVICES.lock().unwrap();
    let name = &devices.iter().find(|d| d.0 == this).expect("a listed device").1;
    for (k, c) in name.encode_utf16().chain([0]).enumerate() {
        unsafe { *info.add(k) = c };
    }
    0
}

extern "C" fn device_caps(_this: usize, caps: *mut u32) -> i32 {
    log("caps".to_string());
    unsafe { *caps = ANSWERS.lock().unwrap().0 };
    0
}

extern "C" fn release(_this: usize) -> u32 {
    log("rel".to_string());
    0
}

extern "C" fn led_count(_this: usize) -> i32 {
    log("count".to_string());
    ANSWERS.lock().unwrap().2
}
extern "C" fn led_on(_this: usize, item: i32) -> u8 {
    log(format!("on{item}"));
    1
}
extern "C" fn led_off(_this: usize, item: i32) -> u8 {
    log(format!("off{item}"));
    1
}
extern "C" fn led_submit(_this: usize) -> u8 {
    log("lsub".to_string());
    1
}
extern "C" fn led_destroy(_this: usize) {
    log("ldes".to_string());
}
extern "C" fn mirror(_this: usize, on: u8) -> u8 {
    log(format!("mirror{}", on & 1));
    1
}
extern "C" fn display_off(_this: usize, item: i32) -> u8 {
    log(format!("doff{item}"));
    1
}
extern "C" fn display_submit(_this: usize) -> u8 {
    log("dsub".to_string());
    1
}
extern "C" fn display_destroy(_this: usize) {
    log("ddes".to_string());
}
#[allow(clippy::too_many_arguments)]
extern "C" fn segments(_this: usize, digit: i32, a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8, dp: u8) -> u8 {
    let bits: String = [a, b, c, d, e, f, g, dp].iter().map(|x| if x & 1 != 0 { '1' } else { '0' }).collect();
    log(format!("seg{digit}:{bits}"));
    1
}
extern "C" fn digit(_this: usize, digit: i32, number: i32) -> u8 {
    log(format!("dig{digit}:{number}"));
    1
}
extern "C" fn number(_this: usize, number: i32) -> u8 {
    log(format!("num{number}"));
    1
}
extern "C" fn autocenter(_this: usize, on: u8) -> u8 {
    log(format!("auto{}", on & 1));
    1
}
extern "C" fn wheel_destroy(_this: usize) {
    log("wdes".to_string());
}
extern "C" fn unexpected(_this: usize) -> usize {
    panic!("the game called a stand-in SDK slot this oracle does not know");
}

/// An object whose vtable has `slots` (byte offset, function); every other slot panics.
unsafe fn object(acs: &Acs, slots: &[(usize, usize)]) -> usize {
    let mut table = vec![unexpected as *const () as usize; 24];
    for (offset, f) in slots {
        table[offset / 8] = *f;
    }
    let table = Box::leak(table.into_boxed_slice()).as_ptr() as usize;
    let o = acs.alloc(16);
    wr(o, 0, table);
    o as usize
}

/// The updater's fields after a call: connected, maxRpm, minRpm, blinkingOn, blinkingTime,
/// BLINK_MAX_TIME, MessageTime, lastGear, MESSAGE_MAX_TIME, showGearTime, GEAR_MAX_TIME, showNextGear.
unsafe fn fields(u: *mut u8) -> String {
    let f = |at: usize| format!("{:08x}", rd::<u32>(u, at));
    format!(
        "{} {} {} {} {} {} {} {} {} {} {} {}",
        rd::<u8>(u, 0x80),
        f(0x84),
        f(0x88),
        rd::<u8>(u, 0x8c),
        f(0x90),
        f(0x94),
        f(0x98),
        rd::<i32>(u, 0x9c),
        f(0xa0),
        f(0xa4),
        f(0xa8),
        rd::<u8>(u, 0xac)
    )
}

fn take() -> String {
    std::mem::take(&mut *CALLS.lock().unwrap()).join(" ")
}

/// `fanatec.ini` of a case (`~` for a line break, `-`: no file).
const INI: [&str; 9] = [
    "[SETTINGS]~ENABLED=1~BLINK_MAX_TIME=0.1~MESSAGE_MAX_TIME=1.0~GEAR_MAX_TIME=1.0~SHOW_NEXT_GEAR=0~",
    "[SETTINGS]~ENABLED=1~BLINK_MAX_TIME=0.1~MESSAGE_MAX_TIME=1.0~GEAR_MAX_TIME=1.0~SHOW_NEXT_GEAR=1~",
    "[SETTINGS]~ENABLED=0~BLINK_MAX_TIME=0.1~",
    "-",
    "[SETTINGS]~ENABLED=1~BLINK_MAX_TIME=0.05~MESSAGE_MAX_TIME=0.3~GEAR_MAX_TIME=0~SHOW_NEXT_GEAR=2~",
    "[SETTINGS]~ENABLED=1~",
    "[SETTINGS]~ENABLED=~",
    "[OTHER]~ENABLED=0~",
    "[SETTINGS]~ENABLED=-3~BLINK_MAX_TIME=1e-3~MESSAGE_MAX_TIME=-1~GEAR_MAX_TIME=4~SHOW_NEXT_GEAR=1~",
];
const NAMES: [&str; 7] = ["FSDeviceWheelCSW", "FSDeviceWheelCSL", "FSDeviceWheelCSR", "FSDeviceWheelPorsche", "FSDeviceAddOn", "FSDeviceWheelCSLE", "FSDeviceWheel"];

/// `car_oracle fanatec-micro`: `cases` cases of `frames` frames each.
pub unsafe fn micro(acs: &Acs, seed: u32, cases: usize, frames: usize) -> Result<String, String> {
    let jump = |target: usize, hook: usize| {
        let mut code = vec![0x48, 0xb8];
        code.extend((hook as u64).to_le_bytes());
        code.extend([0xff, 0xe0]);
        acs.patch(acs.va(target), &code);
    };
    jump(VA_ENUMERATE, enumerate as *const () as usize);
    let device_slots = [(0, query as *const () as usize), (8, device_info as *const () as usize), (0x10, device_caps as *const () as usize), (0x18, release as *const () as usize)];
    let leds = object(
        acs,
        &[
            (0, led_count as *const () as usize),
            (8, led_on as *const () as usize),
            (0x10, led_off as *const () as usize),
            (0x18, led_submit as *const () as usize),
            (0x20, led_destroy as *const () as usize),
            (0x30, mirror as *const () as usize),
        ],
    );
    let display = object(
        acs,
        &[
            (0x10, display_off as *const () as usize),
            (0x18, display_submit as *const () as usize),
            (0x20, display_destroy as *const () as usize),
            (0x30, segments as *const () as usize),
            (0x38, digit as *const () as usize),
            (0x48, number as *const () as usize),
        ],
    );
    let wheel = object(acs, &[(8, autocenter as *const () as usize), (0x18, wheel_destroy as *const () as usize)]);
    *OBJECTS.lock().unwrap() = [leds, display, wheel];
    let ctor: extern "C" fn(*mut u8, *mut u8) -> *mut u8 = std::mem::transmute(acs.va(VA_CTOR));
    let update: extern "C" fn(*mut u8, f32) = std::mem::transmute(acs.va(VA_UPDATE));
    let dtor: extern "C" fn(*mut u8) = std::mem::transmute(acs.va(VA_DTOR));
    std::fs::create_dir_all("system/cfg").map_err(|e| e.to_string())?;
    let mut rng = Rng(seed as u64 ^ 0x4633_4641);
    let mut tape = String::new();
    for index in 0..cases {
        // the first cases: each ini once with the commonest wheel, then everything at random
        let ini = if index < INI.len() { INI[index] } else { *rng.pick(&INI) };
        let names: Vec<String> = if index < INI.len() {
            vec![NAMES[0].to_string()]
        } else {
            (0..rng.next() % 4).map(|_| rng.pick(&NAMES).to_string()).collect()
        };
        let caps = if index < INI.len() { 0x14 } else { *rng.pick(&[0x14u32, 0x10, 0x4, 0, 0xff]) };
        let answers = if index < INI.len() { [true, false, true, true] } else { [rng.next() % 4 != 0, rng.next() % 2 == 0, rng.next() % 4 != 0, rng.next() % 4 != 0] };
        let count = if index < INI.len() { 9 } else { *rng.pick(&[9, 9, 15, 5, 1, 0, -1, 3]) };
        let mph = rng.next() % 3 == 0;
        let _ = std::fs::remove_file("system/cfg/fanatec.ini");
        if ini != "-" {
            std::fs::write("system/cfg/fanatec.ini", ini.replace('~', "\r\n")).map_err(|e| e.to_string())?;
        }
        let devices: Vec<(usize, String)> = names.iter().map(|n| (object(acs, &device_slots), n.clone())).collect();
        *DEVICES.lock().unwrap() = devices;
        *ANSWERS.lock().unwrap() = (caps, answers, count);
        acs.set_global(VA_USE_MPH, mph as u8);
        let a: String = answers.iter().map(|x| if *x { '1' } else { '0' }).collect();
        CALLS.lock().unwrap().clear();
        let u = acs.alloc(U_SIZE);
        let car = acs.alloc(CAR_SIZE);
        ctor(u, car);
        let names = if names.is_empty() { "-".to_string() } else { names.join(",") };
        writeln!(tape, "case {ini} # {names} # {caps} {a} {count} # {} -> {} | {}", mph as u8, take(), fields(u)).unwrap();
        // the car: a limiter (0: the bounds are made again every frame), revs that cross it, gears that change
        let limiter = *rng.pick(&[8000i32, 8000, 18000, 7250, 0]);
        let max_gear = *rng.pick(&[7i32, 6, 8, 1]);
        let (mut rpm, mut gear, mut speed) = (limiter as f32 * 0.6, 2i32, 20.0f32);
        for _ in 0..frames {
            let dt = *rng.pick(&[1.0f32 / 60.0, 1.0 / 60.0, 1.0 / 120.0, 0.1, 0.4, 0.0]);
            rpm = (rpm + rng.float(-900.0, 1000.0)).max(0.0);
            if rng.next() % 40 == 0 {
                rpm = limiter as f32 + rng.float(-50.0, 300.0);
            }
            if rng.next() % 12 == 0 {
                gear = (gear + *rng.pick(&[-1, 1, 1])).clamp(0, max_gear + 2);
            }
            speed = (speed + rng.float(-3.0, 3.0)).max(0.0);
            if rng.next() % 30 == 0 {
                speed = rng.float(0.0, 2.0);
            }
            let (rpm_now, speed_now) = match rng.next() % 300 {
                0 => (f32::NAN, speed),
                1 => (rpm, f32::NAN),
                _ => (rpm, speed),
            };
            wr(car, 0x4ac, rpm_now);
            wr(car, 0x4d4, gear);
            wr(car, 0x4d8, speed_now);
            wr(car, 0x9d8, limiter);
            wr(car, 0xe44, max_gear);
            // the destructor's object only when the game keeps one (IsConnected)
            if rd::<u8>(u, 0x80) == 0 {
                break;
            }
            update(u, dt);
            writeln!(
                tape,
                "frame {:08x} {:08x} {gear} {:08x} {limiter} {max_gear} -> {} | {}",
                dt.to_bits(),
                rpm_now.to_bits(),
                speed_now.to_bits(),
                take(),
                fields(u)
            )
            .unwrap();
        }
        dtor(u);
        writeln!(tape, "end -> {}", take()).unwrap();
    }
    Ok(tape)
}
