// SPDX-License-Identifier: GPL-3.0-or-later

//! Task NH-3: what CSP's online messages do to the cars, its own functions against
//! `rustyac_net::csp` (`--net-cars`). The cars, their nodes and the D3D context are made up (only
//! the fields these functions read); the code that runs is `dwrite.dll`'s:
//!
//! * the event hash (+0x1647cd0) on every length up to 3000;
//! * `AB 02` (+0xf432e0) and the client messages of type 15000 (+0xf3f020) in random order;
//! * the detours of the four overlays: what `isActive` (`CarAvatar::isConnected`) the game's own
//!   function sees inside them, and that it is back afterwards;
//! * the painted texel (+0xb223d0).

use crate::game::{rd, wr};
use rustyac_net::csp::{decode_tcp, event_hash, paint_texel, CarLooks};
use std::sync::Mutex;

const CARS: usize = 6;
/// The detours and the cells of what they call (DriverNameDisplayer's: [`names_cell`]).
const DETOURS: [(&str, usize, usize); 4] = [("OverlayLeaderboard::renderHUD", 0x50_62a0, 0x281_0b08), ("ProximityIndicator::renderHUD", 0x54_f480, 0x281_0c48), ("DriverNameDisplayer::renderHUD", 0x5a_ca40, 0), ("TrackMap::render", 0x69_bf10, 0x281_55a8)];

static NODES: Mutex<Vec<usize>> = Mutex::new(Vec::new());
static SEEN: Mutex<Option<Vec<u8>>> = Mutex::new(None);
static TEXEL: Mutex<usize> = Mutex::new(0);

extern "C" fn original(_this: *mut u8, _dt: f32) {
    *SEEN.lock().unwrap() = Some(NODES.lock().unwrap().iter().map(|&n| unsafe { rd::<u8>(n as *const u8, 216) }).collect());
}

extern "C" fn map(_context: usize, _texture: usize, _sub: u32, _kind: u32, _flags: u32, mapped: *mut usize) -> i32 {
    unsafe { *mapped = *TEXEL.lock().unwrap() };
    0
}

extern "C" fn unmap(_context: usize, _texture: usize, _sub: u32) {}

fn leak(size: usize) -> *mut u8 {
    Box::leak(vec![0u64; size.div_ceil(8)].into_boxed_slice()).as_mut_ptr().cast()
}

fn verdict(what: &str, cases: u32, different: u32) -> bool {
    let good = different == 0 && cases > 0;
    println!("net-cars: {what}: {cases} cases, {different} different ({})", if good { "IDENTICAL" } else { "DIFFERENT" });
    good
}

/// The cell of DriverNameDisplayer::renderHUD's original: the one indirect call of the detour's
/// way without CSP's own tags (+0x5acbf4).
unsafe fn names_cell(dll: usize) -> *mut u8 {
    let mut p = (dll + 0x5a_cbf4) as *const u8;
    while rd::<[u8; 2]>(p, 0) != [0xff, 0x15] {
        p = p.add(1);
    }
    p.add(6).offset(rd::<i32>(p, 2) as isize).cast_mut()
}

pub unsafe fn run(dll: usize) {
    let at = |rva: usize| (dll + rva) as *mut u8;
    let mut seed = 0x1234_5678_9abc_def1u64;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut good = true;

    let hash: extern "C" fn(*const u8, usize) -> u64 = std::mem::transmute(at(0x164_7cd0));
    let bytes: Vec<u8> = (0..3008).map(|_| random() as u8).collect();
    let different = (0..=3000usize).filter(|&n| hash(bytes.as_ptr(), n) != event_hash(&bytes[..n])).count();
    good &= verdict("event hash (+0x1647cd0)", 3001, different as u32);

    // CSP's cars: number (+224), avatar (+0), state (+1352); the avatar's net car (+4104, its slot
    // at +120) and body node (+528); the state's flags (+1296), car (+1104) and paint block
    // (+2264, the colours at +744, "its materials are known" at +744+384: no material here)
    let slots: [u8; CARS] = [0, 2, 3, 5, 9, 200];
    let (list, client) = (leak(8 * CARS), leak(0x1000));
    wr(client, 1088, slots[0]);
    let (mut states, mut nodes) = (Vec::new(), Vec::new());
    for (i, &slot) in slots.iter().enumerate() {
        let (car, avatar, net, node, state, block) = (leak(0x1000), leak(0x2000), leak(0x200), leak(0x200), leak(0x1000), leak(0x1000));
        wr(list, 8 * i, car);
        wr(car, 0, avatar);
        wr(car, 224, i as i32);
        wr(car, 1352, state);
        wr(avatar, 4104, net);
        wr(avatar, 528, node);
        wr(net, 120, slot);
        wr(state, 1104, car);
        wr(state, 2264, block);
        wr(block, 744, [-1.0f32; 3]);
        wr(block, 744 + 384, 1u8);
        states.push(state);
        nodes.push(node as usize);
    }
    *NODES.lock().unwrap() = nodes.clone();
    wr(at(0x282_13d8), 0, list);
    wr(at(0x282_13e0), 0, list.add(8 * CARS));
    wr(at(0x281_0c70), 0, client);
    wr(at(0x282_0c98), 0, 0usize); // no replay

    // the detours: no listeners, not CSP's own tags, none of the overlays off
    wr(at(0x27f_ec28), 0, leak(16));
    wr(at(0x281_2942), 0, 0u8);
    wr(at(0x281_0af8), 0, 0u16);
    wr(at(0x281_0c40), 0, 0u32);
    wr(at(0x280_327f), 0, 0u8);
    for (_, _, cell) in DETOURS {
        wr(if cell == 0 { names_cell(dll) } else { at(cell) }, 0, original as *const () as usize);
    }

    let visibility: extern "C" fn(*const [*const u8; 2]) = std::mem::transmute(at(0xf4_32e0));
    let client_message: extern "C" fn(*mut u8) = std::mem::transmute(at(0xf3_f020));
    let mut looks = CarLooks::default();
    let (mut flag_cases, mut flag_bad, mut color_cases, mut color_bad) = (0, 0, 0, 0);
    let (mut seen_cases, mut seen_bad) = ([0u32; 4], [0u32; 4]);
    for _ in 0..2000 {
        let slot = if random() % 8 == 0 { 1 } else { slots[random() as usize % CARS] };
        if random() % 2 == 0 {
            let message = [0xab, 2, slot, [0, 1, 2, 255][random() as usize % 4]];
            let data = message[2..].as_ptr();
            visibility(&[data, data.add(2)]);
            looks.apply(&decode_tcp(&message), slots[0]);
            for (i, state) in states.iter().enumerate() {
                flag_cases += 1;
                flag_bad += ((rd::<u8>(*state, 1296) & 1 != 0) != looks.labels_hidden.contains(&slots[i])) as u32;
            }
            // the four overlays, with random cars not there
            let active: Vec<u8> = (0..CARS).map(|_| (random() % 4 != 0) as u8).collect();
            for (k, (_, detour, _)) in DETOURS.iter().enumerate() {
                for (node, a) in nodes.iter().zip(&active) {
                    wr(*node as *mut u8, 216, *a);
                }
                let run: extern "C" fn(*mut u8, f32) = std::mem::transmute(at(*detour));
                *SEEN.lock().unwrap() = None;
                run(client, 0.01);
                let port: Vec<u8> = (0..CARS).map(|i| (active[i] != 0 && !looks.labels_hidden.contains(&slots[i])) as u8).collect();
                let after: Vec<u8> = nodes.iter().map(|&n| rd(n as *const u8, 216)).collect();
                seen_cases[k] += 1;
                seen_bad[k] += (SEEN.lock().unwrap().as_ref() != Some(&port) || after != active) as u32;
            }
        } else {
            let mut rgba = (random() as u32).to_le_bytes();
            match random() % 6 {
                0 => rgba = [0; 4],
                1 => rgba = [0, 0, 0, 255],
                2 => rgba = [255; 4],
                _ => {}
            }
            let size = [4, 4, 4, 3, 5][random() as usize % 5];
            let from = if random() % 16 == 0 { 255 } else { slot };
            let mut message = vec![0xab, 3, from, 0x98, 0x3a];
            message.extend(rgba);
            message.push(7);
            message.truncate(5 + size);
            // +0x564760: the sender's car number, the server -1, a slot without a car 0
            let number = if from == 255 { -1 } else { slots.iter().position(|s| *s == from).unwrap_or(0) as i32 };
            let packet = leak(40);
            wr(packet, 0, 15000u16);
            wr(packet, 4, number);
            wr(packet, 8, message[5..].as_ptr());
            wr(packet, 16, size);
            client_message(packet);
            looks.apply(&decode_tcp(&message), slots[0]);
            for (i, state) in states.iter().enumerate() {
                let csp: [f32; 3] = rd(rd::<*const u8>(*state, 2264), 744);
                color_cases += 1;
                color_bad += match looks.paint.get(&slots[i]) {
                    Some(color) => color.map(f32::to_bits) != csp.map(f32::to_bits),
                    // (only the red is put back to -1)
                    None => csp[0].to_bits() != (-1.0f32).to_bits(),
                } as u32;
            }
        }
    }
    good &= verdict("AB 02 (+0xf432e0)", flag_cases, flag_bad);
    for (k, (name, _, _)) in DETOURS.iter().enumerate() {
        good &= verdict(&format!("the cars {name} sees"), seen_cases[k], seen_bad[k]);
    }
    good &= verdict("type 15000 (+0xf3f020)", color_cases, color_bad);

    // the painted texel: a context whose Map hands out our four bytes
    let (context, table, texel, paint) = (leak(8), leak(0x400), leak(8), leak(64));
    wr(context, 0, table);
    wr(table, 112, map as *const () as usize);
    wr(table, 120, unmap as *const () as usize);
    *TEXEL.lock().unwrap() = texel as usize;
    wr(at(0x281_88d8), 0, context);
    wr(paint, 0, 1usize);
    wr(paint, 32, 1usize);
    let apply: extern "C" fn(*mut u8, *const f32) -> u8 = std::mem::transmute(at(0xb2_23d0));
    let mut different = 0;
    for k in 0..1000u32 {
        let byte = |v: u64| v as u8 as f32 * f32::from_bits(0x3b80_8081);
        let color = if k < 256 { [byte(k as u64); 3] } else { [byte(random()), byte(random()), byte(random())] };
        wr(paint, 40, [-2.0f32; 3]);
        wr(texel, 0, 0u32);
        apply(paint, color.as_ptr());
        different += (rd::<[u8; 4]>(texel, 0) != paint_texel(color)) as u32;
    }
    good &= verdict("painted texel (+0xb223d0)", 1000, different);
    println!("net-cars: {}", if good { "IDENTICAL" } else { "DIFFERENT" });
}
