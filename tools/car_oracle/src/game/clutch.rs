// SPDX-License-Identifier: GPL-3.0-or-later

//! Task K1: who switches the automatic clutch. The game's own `DrivingAssistManager` constructor
//! 0x1400fbd90 (it calls `CarAvatar::setAutoClutchEnabled` 0x1400d9ce0, whose only caller it is),
//! after the game's own constructor of the session's device (`DICarControl`, `JoypadCarControl`,
//! `KeyboardCarControl`), with `AUTO_CLUTCH` off and on, offline and on a server that forbids or
//! allows the aid: the car's `useAutoOnStart` and `useAutoOnChange` afterwards. Besides these only
//! `Autoclutch::init` and `AIDriver`'s constructor write the two flags in acs.exe. The port lives
//! in `rustyac-game`, which this crate does not build; its example `clutch_check` plays the tape.

use std::fmt::Write as _;

use super::*;

const VA_DRIVING_ASSIST_MANAGER: usize = 0x1_400f_bd90; // DrivingAssistManager(Sim*)
const VA_GAME_OBJECT: usize = 0x1_4023_fc30; // GameObject(std::wstring, Game*)
const VA_EXECUTE_ON_PHYSICS_THREAD: usize = 0x1_4012_1f20;
const VA_KEYBOARD_VALIDATE: usize = 0x1_4011_1920; // its licence check
const VA_DI_CAR_CONTROL: usize = 0x1_4007_ddd0;
const VA_JOYPAD_CAR_CONTROL: usize = 0x1_401d_9280; // JoypadCarControl(Car*, Joypad*)
const VA_KEYBOARD_CAR_CONTROL: usize = 0x1_4010_f0e0; // KeyboardCarControl(Car*)
const VA_X360_JOYPAD_VFTABLE: usize = 0x1_404f_1160;
const VA_AI_DRIVER_VFTABLE: usize = 0x1_404f_bfd0; // AIDriver::`vftable'
const VA_DIRECT_INPUT_SINGLETON: usize = 0x1_4155_a5f8;

const CAR_BYTES: usize = 0x4000;
const CAR_KS_PHYSICS: usize = 0x138;
const AVATAR_PHYSICS: usize = 0x1168;

/// `GetActiveWindow`: none. `GetCursorPos`: refused.
extern "system" fn no_window() -> usize {
    0
}

/// The imports the oracle answers itself.
pub fn overrides() -> Vec<(&'static str, &'static str, usize)> {
    pad::overrides().into_iter().chain(["GetActiveWindow", "GetCursorPos"].map(|name| ("user32.dll", name, no_window as *const () as usize))).collect()
}

/// One line per device (the wheel, the pad, the keyboard, the AI driver), option and server: `<INPUT_METHOD> <AUTO_CLUTCH> <none|off|on> ->
/// <useAutoOnStart> <useAutoOnChange>`; the car's own flags before any of it are 0 and 0.
pub unsafe fn micro(acs: &Acs) -> Result<String, String> {
    // the game objects' list, the jobs for the physics thread (the other aids) and the licence
    // check are not what is asked
    for va in [VA_EXECUTE_ON_PHYSICS_THREAD, VA_KEYBOARD_VALIDATE] {
        acs.patch(acs.va(va), &[0xc3]);
    }
    // mov rax, rcx; ret: the constructor returns its object
    acs.patch(acs.va(VA_GAME_OBJECT), &[0x48, 0x89, 0xc8, 0xc3]);
    let cfg = std::path::Path::new("oracle_no_documents/Assetto Corsa/cfg");
    let write = |path: &std::path::Path, text: String| std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()));
    std::fs::create_dir_all(cfg).map_err(|e| e.to_string())?;
    std::fs::create_dir_all("system/cfg").map_err(|e| e.to_string())?;
    write(std::path::Path::new("system/cfg/inireaderdocuments.ini"), "[FOLDER]\r\nPROGRAM_NAME=Assetto Corsa\r\n".to_string())?;
    write(std::path::Path::new("system/cfg/assetto_corsa.ini"), "[GAMEPAD]\r\nUSE_LEGACY_CODE=0\r\n".to_string())?;
    let manager: extern "C" fn(*mut u8, *mut u8) -> *mut u8 = std::mem::transmute(acs.va(VA_DRIVING_ASSIST_MANAGER));
    let wheel: extern "C" fn(*mut u8) -> *mut u8 = std::mem::transmute(acs.va(VA_DI_CAR_CONTROL));
    let pad: extern "C" fn(*mut u8, *mut u8, *mut u8) -> *mut u8 = std::mem::transmute(acs.va(VA_JOYPAD_CAR_CONTROL));
    let keyboard: extern "C" fn(*mut u8, *mut u8) -> *mut u8 = std::mem::transmute(acs.va(VA_KEYBOARD_CAR_CONTROL));
    // DirectInput without a device
    wr(acs.va(VA_DIRECT_INPUT_SINGLETON) as *mut u8, 0, acs.alloc(0x100));
    let joy = acs.alloc(0x18);
    wr(joy, 0, acs.va(VA_X360_JOYPAD_VFTABLE));
    let mut tape = String::new();
    for method in ["WHEEL", "X360", "KEYBOARD", "AI"] {
        for option in [0, 1] {
            for server in ["none", "off", "on"] {
                write(&cfg.join("controls.ini"), format!("[HEADER]\r\nINPUT_METHOD={method}\r\n"))?;
                write(&cfg.join("assists.ini"), format!("[ASSISTS]\r\nABS=1\r\nTRACTION_CONTROL=1\r\nAUTO_CLUTCH={option}\r\nSLIPSTREAM=1\r\n"))?;
                // the car and what its devices and the manager read of the session
                let (car, engine, track, avatar, sim) = (acs.alloc(CAR_BYTES), acs.alloc(0x400), acs.alloc(0x400), acs.alloc(0x2000), acs.alloc(0x1000));
                wr(car, CAR_KS_PHYSICS, engine);
                wr(engine, 0x198, track); // PhysicsEngine::track
                wr(avatar, AVATAR_PHYSICS, car);
                wr(avatar, 0x130, sim); // CarAvatar::sim
                let cars = acs.alloc(8);
                wr(cars, 0, avatar);
                wr(sim, 0x208, cars); // Sim::cars
                wr(sim, 0x210, cars.add(8));
                let visible = acs.alloc(0x400);
                wr(visible, 0x58, acs.alloc(0x200)); // TrackAvatar::idealLine
                wr(sim, 0x150, visible);
                wr(sim, 0x1b8, acs.alloc(0x2000)); // physicsAvatar
                if server != "none" {
                    let client = acs.alloc(0x4000);
                    // serverDrivingAssists: tc, abs, stability, autoClutch
                    wr(client, 0x21c, 1i32);
                    wr(client, 0x220, 1i32);
                    wr(client, 0x224, 1u8);
                    wr(client, 0x225, (server == "on") as u8);
                    wr(sim, 0x1c8, client);
                }
                // CarAvatar::initControls: the session's one device
                let device = acs.alloc(0x1000);
                match method {
                    "WHEEL" => wheel(device),
                    "X360" => pad(device, car, joy),
                    "KEYBOARD" => keyboard(device, car),
                    _ => {
                        // Task F1: `INPUT_METHOD=AI` makes `new AIDriver(car)` here. What its constructor
                        // 0x140298c60 does that the manager can see: its class, `isAutoclutchNeeded` (+0x11)
                        // 0 (0x140298ccf), `ffEnabled` and `keyboardEnabled` 1, and the car's aid on with
                        // both flags (the game's own flags at the hand-over of `ai_handover_manual`)
                        wr(device, 0, acs.va(VA_AI_DRIVER_VFTABLE));
                        wr(device, 0x8, 1u8);
                        wr(device, 0x13, 1u8);
                        wr(car, CAR_AUTOCLUTCH + 0xc, 1u8);
                        wr(car, CAR_AUTOCLUTCH + 0xd, 1u8);
                        device
                    }
                };
                wr(car, CAR_CONTROLS_PROVIDER, device);
                manager(acs.alloc(0x100), sim);
                writeln!(tape, "{method} {option} {server} -> {} {}", rd::<u8>(car, CAR_AUTOCLUTCH + 0xc), rd::<u8>(car, CAR_AUTOCLUTCH + 0xd)).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(tape)
}
