// SPDX-License-Identifier: GPL-3.0-or-later

//! Custom Shaders Patch 0.3.2-preview2 (build 4305) online: what CSP adds to Kunos'
//! protocol, as `docs/csp/assettoserver.md` §NH-2.1 recorded it from real AC + CSP joining
//! AssettoServer. Only `--csp` uses it; without it the protocol stays Kunos' own.
//!
//! * the handshake's tail ([`FEATURES`]), the server's `csp/<build>/../<track>` name
//!   ([`split_track`]) and the `CSPFACE` checksum rule ([`surfaces_fix`]);
//! * the welcome text's `$CSP0:` settings ([`split_welcome`], [`parse_ini`]);
//! * the `0xAB` envelope ([`decode_tcp`]) and the handshake reply ([`handshake_out`]).

use std::collections::{BTreeMap, BTreeSet};

use crate::packet::{Reader, Writer};

/// The CSP build rustyAC's `--csp` stands for.
pub const BUILD: u32 = 4305;

/// CSP 4305's `Features` field of the join request (0x3d), as it sent it: a fixed list
/// (not the server's), the build last. rustyAC claims the same; what it does not handle yet
/// arrives as `0xAB` messages that are logged and skipped.
pub const FEATURES: &str = "STEAM_TICKET,CLIENT_MESSAGES,SPECTATING_AWARE,WEATHERFX_V1,WEATHERFX_V2,WEATHERFX_V3,BATCH_FIX_V2,CUSTOM_UPDATE,CUSTOM_UPDATE_V2,CLIENT_UDP_MESSAGES,BATCH_MESSAGES,EXPLICIT_ADMIN_STATE,4305";

/// The id of CSP's messages, on both channels.
pub const EXTENDED: u8 = 0xab;

/// A track name with CSP's options: `csp/<build>/../[<flags>/../]<track>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CspTrack<'a> {
    /// The lowest CSP build the server lets in.
    pub build: u32,
    /// The letter's offset from 'A': 1 custom car physics, 2 custom track physics, 4 no pit crew.
    pub flags: u8,
    pub track: &'a str,
}

/// The parts of a server's track name, if it has CSP's prefix.
pub fn split_track(name: &str) -> Option<CspTrack<'_>> {
    let (digits, rest) = name.strip_prefix("csp/")?.split_once("/../")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let build = digits.parse().ok()?;
    let (flags, track) = match rest.split_once("/../") {
        Some((flags, track)) if !flags.is_empty() && flags.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') => (flags.as_bytes()[0].wrapping_sub(b'A'), track),
        _ => (0, rest),
    };
    (!track.is_empty()).then_some(CspTrack { build, flags, track })
}

/// A slot's skin without the driver options a server packs behind its first `/` (dwrite+0x110dc50;
/// `00_classic_red/ABAH`: the car may change its colour).
/// shortcut: the options are not read, until something of rustyAC's asks for one.
pub fn split_skin(skin: &str) -> &str {
    skin.split('/').next().unwrap_or("")
}

/// A track's `data/surfaces.ini` as a CSP client hashes it: the first `SURFACE_0` reads
/// `CSPFACE_0` (so Kunos' AC finds no surfaces). Not at the file's very first byte
/// (AssettoServer's rule, which CSP has to meet).
pub fn surfaces_fix(mut bytes: Vec<u8>) -> Vec<u8> {
    if let Some(at) = bytes.windows(9).position(|w| w == b"SURFACE_0") {
        if at > 0 {
            bytes[at..at + 3].copy_from_slice(b"CSP");
        }
    }
    bytes
}

/// Whether a checksum path (after [`split_track`]'s prefix is taken out) gets
/// [`surfaces_fix`]: a track's `data/surfaces.ini`, never `system/data/surfaces.ini`.
pub fn is_track_surfaces(path: &str) -> bool {
    path.starts_with("content/tracks/") && path.ends_with("/data/surfaces.ini")
}

/// The welcome text (0x51) split into what is shown and the server's CSP settings: tabs,
/// `$CSP0:`, base64 without padding of the zlib-compressed INI text. `None`: no settings
/// (or settings that do not decode: the whole text is shown).
pub fn split_welcome(text: &str) -> Option<(String, String)> {
    let marker = text.find("$CSP0:")?;
    let shown = text[..marker].trim_end_matches('\t');
    if shown.len() == marker {
        return None;
    }
    let encoded = text[marker + 6..].split(char::is_whitespace).next().unwrap_or("");
    let packed = base64(encoded)?;
    let ini = miniz_oxide::inflate::decompress_to_vec_zlib(&packed).ok()?;
    Some((shown.to_string(), String::from_utf8_lossy(&ini).into_owned()))
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in text.bytes().take_while(|&c| c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6 | v as u32) & 0xffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// One section of the server's settings and its keys, in the text's order.
pub type IniSection = (String, Vec<(String, String)>);

/// The server's settings: a repeated section adds its keys to the first one (a repeated
/// key: the later value), `'...'` values may run over several lines.
/// shortcut: no INIpp (no includes, variables, expressions or comments after a value), enough
/// for what AssettoServer writes; the full reader comes with CSP's own INI work.
pub fn parse_ini(text: &str) -> Vec<IniSection> {
    let mut out: Vec<IniSection> = Vec::new();
    let mut current = None;
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let line = line.trim();
        if line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let (true, Some(end)) = (line.starts_with('['), line.find(']')) {
            let name = &line[1..end];
            current = Some(out.iter().position(|(known, _)| known == name).unwrap_or_else(|| {
                out.push((name.to_string(), Vec::new()));
                out.len() - 1
            }));
            continue;
        }
        let (Some(section), Some((key, value))) = (current, line.split_once('=')) else {
            continue;
        };
        let mut value = value.trim().to_string();
        if value.starts_with('\'') {
            while value.len() < 2 || !value.ends_with('\'') {
                let Some(more) = lines.next() else {
                    break;
                };
                value.push('\n');
                value.push_str(more);
            }
            value = value.trim_start_matches('\'').trim_end_matches('\'').to_string();
        }
        let keys = &mut out[section].1;
        let key = key.trim().to_string();
        match keys.iter_mut().find(|(known, _)| *known == key) {
            Some(known) => known.1 = value,
            None => keys.push((key, value)),
        }
    }
    out
}

/// Client-message types (the `u16` after `AB 03`).
pub mod message_type {
    pub const HANDSHAKE_IN: u16 = 0;
    pub const HANDSHAKE_OUT: u16 = 1;
    pub const CAR_COLOR_CHANGE: u16 = 15000;
    /// A script's event (`ac.OnlineEvent`): a `u32` key ([`event`]), then its fields.
    pub const LUA_MESSAGE: u16 = 60000;
}

/// Keys of AssettoServer's script events ([`event_key`] of their layouts).
pub mod event {
    /// `bool enabled; //AS_CollisionUpdate`
    pub const COLLISION_UPDATE: u32 = 0x6386_e4dd;
}

/// The key of an online script's event (`ac.OnlineEvent`): [`event_hash`] of `server_script` and
/// the layout without white space, its halves xor'ed (the server's generator follows the same rule).
pub fn event_key(layout: &str) -> u32 {
    let text: Vec<u8> = ["server_script", layout].concat().bytes().filter(|c| !matches!(c, b' ' | 9..=13)).collect();
    let hash = event_hash(&text);
    hash as u32 ^ (hash >> 32) as u32
}

/// CSP's hash of an event's layout (dwrite+0x1647cd0): XXH3-64 as it was before its final form
/// (xxHash 0.7.0), not the XXH3-64 CSP names its cached configs with.
pub fn event_hash(d: &[u8]) -> u64 {
    const P: [u64; 5] = [0x9e37_79b1_85eb_ca87, 0xc2b2_ae3d_27d4_eb4f, 0x1656_67b1_9e37_79f9, 0x85eb_ca77_c2b2_ae63, 0x27d4_eb2f_1656_67c5];
    #[rustfmt::skip]
    const KEY: [u32; 48] = [
    0xb8fe6c39, 0x23a44bbe, 0x7c01812c, 0xf721ad1c, 0xded46de9, 0x839097db, 0x7240a4a4, 0xb7b3671f, 0xcb79e64e, 0xccc0e578, 0x825ad07d, 0xccff7221,
    0xb8084674, 0xf743248e, 0xe03590e6, 0x813a264c, 0x3c2852bb, 0x91c300cb, 0x88d0658b, 0x1b532ea3, 0x71644897, 0xa20df94e, 0x3819ef46, 0xa9deacd8,
    0xa8fa763f, 0xe39c343f, 0xf9dcbbc7, 0xc70b4f1d, 0x8a51e04b, 0xcdb45931, 0xc89f7ec9, 0xd9787364, 0xeac5ac83, 0x34d3ebc3, 0xc581a0ff, 0xfa1363eb,
    0x170ddd51, 0xb7f0da49, 0xd3165526, 0x29d4689e, 0x2b16be58, 0x7d47a1fc, 0x8ff8b8d1, 0x7ad031ce, 0x45cb3a8f, 0x95160428, 0xafd7fbca, 0xbb4b407e,
    ];
    let n = d.len();
    let r32 = |i: usize| u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]);
    let r64 = |i: usize| r32(i) as u64 | (r32(i + 4) as u64) << 32;
    let k64 = |i: usize| KEY[i] as u64 | (KEY[i + 1] as u64) << 32;
    let fold = |a: u64, b: u64| {
        let m = a as u128 * b as u128;
        (m as u64).wrapping_add((m >> 64) as u64)
    };
    let mix16 = |i: usize, k: usize| fold(r64(i) ^ k64(k), r64(i + 8) ^ k64(k + 2));
    let finish = |h: u64| {
        let h = (h ^ h >> 29).wrapping_mul(P[2]);
        h ^ h >> 32
    };
    let base = P[0].wrapping_mul(n as u64);
    match n {
        0 => 0,
        1..=3 => {
            let first = (d[0] as u32 + ((d[n >> 1] as u32) << 8)).wrapping_add(KEY[0]);
            let last = (n as u32 + ((d[n - 1] as u32) << 2)).wrapping_add(KEY[1]);
            finish((first as u64).wrapping_mul(last as u64))
        }
        4..=8 => finish(base.wrapping_add((r32(0).wrapping_add(KEY[0]) as u64).wrapping_mul(r32(n - 4).wrapping_add(KEY[1]) as u64))),
        9..=16 => finish(base.wrapping_add(fold(r64(0).wrapping_add(k64(0)), r64(n - 8).wrapping_add(k64(2))))),
        17..=128 => {
            let mut acc = base;
            for part in 0..(n - 1) / 32 + 1 {
                acc = acc.wrapping_add(mix16(16 * part, 8 * part)).wrapping_add(mix16(n - 16 * (part + 1), 8 * part + 4));
            }
            finish(acc)
        }
        _ => {
            let mut acc = [0, P[0], P[1], P[2], P[3], P[4], 0, 0];
            let stripe = |acc: &mut [u64; 8], at: usize, k: usize| {
                for (i, a) in acc.iter_mut().enumerate() {
                    let (l, h) = (r32(at + 8 * i), r32(at + 8 * i + 4));
                    let m = l.wrapping_add(KEY[k + 2 * i]) as u64 * h.wrapping_add(KEY[k + 2 * i + 1]) as u64;
                    *a = a.wrapping_add(m).wrapping_add(r64(at + 8 * i));
                }
            };
            for s in 0..n / 64 {
                stripe(&mut acc, 64 * s, 2 * (s % 16));
                if s % 16 == 15 {
                    for (i, a) in acc.iter_mut().enumerate() {
                        let x = *a ^ *a >> 47;
                        *a = (x as u32 as u64 * KEY[32 + 2 * i] as u64) ^ ((x >> 32) * KEY[33 + 2 * i] as u64);
                    }
                }
            }
            if !n.is_multiple_of(64) {
                stripe(&mut acc, n - 64, 2 * (n / 64 % 16));
            }
            finish((0..4).fold(base, |h, i| h.wrapping_add(fold(acc[2 * i] ^ k64(4 * i), acc[2 * i + 1] ^ k64(4 * i + 2)))))
        }
    }
}

/// A CSP message of the reliable channel, taken apart as far as rustyAC uses it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CspMessage {
    /// `AB 03 FF 0000`: the server's welcome to CSP; [`handshake_out`] answers it.
    HandshakeIn { min_version: u32, weatherfx: bool },
    /// `AB 02`: hide or show a car's name tag, its dot on the track map, its proximity arrow and
    /// its place on the overlay leaderboard (the car itself stays drawn).
    Visibility { slot: u8, hidden: bool },
    /// Type 15000: the colour of a car's paint, red first; four zeros: the skin's own again.
    CarColor { from: u8, rgba: [u8; 4] },
    /// The script event `AS_CollisionUpdate` of a car.
    CollisionUpdate { slot: u8, enabled: bool },
    /// `AB 05`: the reason of a kick.
    KickReason(String),
    /// Any other client message: whose (255: the server's), its type and the size of its data.
    ClientMessage { from: u8, kind: u16, size: usize },
    /// Any other sub-id and its size.
    Other { sub: u8, size: usize },
}

/// What the server's CSP messages change about the cars, by slot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CarLooks {
    /// The slots whose labels are hidden (`AB 02`, dwrite+0xf432e0). Only the server shows them
    /// again: not a disconnect, not a new driver.
    pub labels_hidden: BTreeSet<u8>,
    /// The paints' colours (type 15000, dwrite+0xf3fdea); none: the skin's own.
    /// shortcut: kept, not painted yet (docs/csp/assettoserver.md NH-3.2), until the paint pass is ported.
    pub paint: BTreeMap<u8, [f32; 3]>,
}

impl CarLooks {
    /// `own`: the player's slot (no server colours it).
    pub fn apply(&mut self, message: &CspMessage, own: u8) {
        match *message {
            CspMessage::Visibility { slot, hidden: true } => {
                self.labels_hidden.insert(slot);
            }
            CspMessage::Visibility { slot, hidden: false } => {
                self.labels_hidden.remove(&slot);
            }
            // the alpha counts only in telling "no colour" from black
            CspMessage::CarColor { from, rgba: [0, 0, 0, 0] } => {
                self.paint.remove(&from);
            }
            CspMessage::CarColor { from, rgba: [r, g, b, _] } if from != own && from != 255 => {
                self.paint.insert(from, [r, g, b].map(|c| c as f32 * f32::from_bits(0x3b80_8081)));
            }
            _ => {}
        }
    }
}

/// The colour CSP paints with (dwrite+0xb223d0): 0.05 to 0.95 of the one asked for.
pub fn paint_tone(color: [f32; 3]) -> [f32; 3] {
    color.map(|c| if c >= 0.0 { c.min(1.0) * 0.9 + 0.05 } else { 0.05 })
}

/// The one texel that stands in for a detail texture of 16 pixels or less (dwrite+0xb223d0).
pub fn paint_texel(color: [f32; 3]) -> [u8; 4] {
    let [r, g, b] = paint_tone(color).map(|c| (c * 255.0) as i32 as u8);
    [r, g, b, 255]
}

/// A message of the reliable channel that starts with [`EXTENDED`].
pub fn decode_tcp(message: &[u8]) -> CspMessage {
    let mut r = Reader::new(message);
    r.u8();
    let sub = r.u8();
    let other = CspMessage::Other { sub, size: message.len() };
    let decoded = match sub {
        2 => CspMessage::Visibility { slot: r.u8(), hidden: r.u8() != 0 },
        3 => {
            let (from, kind) = (r.u8(), r.u16());
            match kind {
                message_type::HANDSHAKE_IN => CspMessage::HandshakeIn { min_version: r.u32(), weatherfx: r.u8() != 0 },
                // (any other size: CSP logs it and reads nothing)
                message_type::CAR_COLOR_CHANGE if r.remaining() == 4 => CspMessage::CarColor { from, rgba: [r.u8(), r.u8(), r.u8(), r.u8()] },
                message_type::LUA_MESSAGE if message.get(5..9) == Some(&event::COLLISION_UPDATE.to_le_bytes()[..]) && r.remaining() == 5 => {
                    r.u32();
                    CspMessage::CollisionUpdate { slot: from, enabled: r.u8() != 0 }
                }
                _ => CspMessage::ClientMessage { from, kind, size: r.remaining() },
            }
        }
        5 => {
            let count = r.u32() as usize;
            CspMessage::KickReason(String::from_utf8_lossy(&r.bytes(count.min(r.remaining()))).into_owned())
        }
        _ => other.clone(),
    };
    if r.overrun {
        other
    } else {
        decoded
    }
}

/// CSP's answer to [`CspMessage::HandshakeIn`]: `AB 03`, type 1 (a client's message has no
/// sender byte), the build, WeatherFX on, input 3, RainFX on, a zero byte, then the 8-byte
/// key AssettoServer logs as the player's "HWID".
pub fn handshake_out(key: u64) -> Vec<u8> {
    let mut w = Writer::with_id(EXTENDED);
    w.u8(3).u16(message_type::HANDSHAKE_OUT).u32(BUILD).u8(1).u8(3).u8(1).u8(0).u64(key);
    w.finish()
}

/// rustyAC's own 8-byte key for a player id: the same for the same player, nobody's hardware.
pub fn handshake_key(guid: &str) -> u64 {
    let digest = crate::md5::digest(format!("rustyAC CSP key {guid}").as_bytes());
    u64::from_le_bytes([digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_names() {
        assert_eq!(split_track("csp/2651/../spa"), Some(CspTrack { build: 2651, flags: 0, track: "spa" }));
        assert_eq!(split_track("csp/3000/../C/../ks_nordschleife"), Some(CspTrack { build: 3000, flags: 2, track: "ks_nordschleife" }));
        assert_eq!(split_track("spa"), None);
        assert_eq!(split_track("csp/x/../spa"), None);
        assert_eq!(split_track("csp/2651/../"), None);
        assert_eq!(split_skin("00_classic_red/ABAH"), "00_classic_red");
        assert_eq!(split_skin("red"), "red");
    }

    #[test]
    fn surfaces() {
        assert_eq!(surfaces_fix(b"[SURFACE_0]\nKEY=SURFACE_0".to_vec()), b"[CSPFACE_0]\nKEY=SURFACE_0".to_vec());
        assert_eq!(surfaces_fix(b"SURFACE_0".to_vec()), b"SURFACE_0".to_vec());
        assert!(is_track_surfaces("content/tracks/spa/data/surfaces.ini"));
        assert!(!is_track_surfaces("system/data/surfaces.ini"));
    }

    #[test]
    fn welcome_and_settings() {
        // "[A]\r\nX = 1\r\n[B]\r\nF = 'a\r\n  b'\r\n[A]\r\nY = 2", zlib-packed, base64 with its padding cut
        let text = "Hello\t\t\t$CSP0:eNqLdozl5YpQsFUw5OWKdgKy3YBs9UReLgWFJHWgEEg6EihkBACkCAeZ";
        let (shown, ini) = split_welcome(text).unwrap();
        assert_eq!(shown, "Hello");
        let ini = parse_ini(&ini);
        assert_eq!(ini.len(), 2);
        assert_eq!(ini[0], ("A".to_string(), vec![("X".to_string(), "1".to_string()), ("Y".to_string(), "2".to_string())]));
        assert_eq!(ini[1].1[0].1, "a\n  b");
        assert_eq!(split_welcome("no settings"), None);
    }

    #[test]
    fn event_keys() {
        // the two keys real AC + CSP and the server sent each other (docs/csp/assettoserver.md NH-2.1)
        assert_eq!(event_key("uint8_t dummy;//AS_LuaReady"), 0x46a6_f13c);
        assert_eq!(event_key("char key[32];
 //AS_ApiKey"), 0x2761_2fab);
        assert_eq!(event_key("bool enabled; //AS_CollisionUpdate"), event::COLLISION_UPDATE);
    }

    #[test]
    fn messages() {
        // the capture's HandshakeIn and the reply's layout
        assert_eq!(decode_tcp(&[0xab, 3, 0xff, 0, 0, 0x5b, 0x0a, 0, 0, 1]), CspMessage::HandshakeIn { min_version: 2651, weatherfx: true });
        assert_eq!(decode_tcp(&[0xab, 2, 3, 1]), CspMessage::Visibility { slot: 3, hidden: true });
        assert_eq!(decode_tcp(&[0xab, 2]), CspMessage::Other { sub: 2, size: 2 });
        // type 15000 (0x3a98) from slot 4; three and five bytes are no colour
        assert_eq!(decode_tcp(&[0xab, 3, 4, 0x98, 0x3a, 10, 20, 30, 255]), CspMessage::CarColor { from: 4, rgba: [10, 20, 30, 255] });
        assert_eq!(decode_tcp(&[0xab, 3, 4, 0x98, 0x3a, 1, 2, 3]), CspMessage::ClientMessage { from: 4, kind: 15000, size: 3 });
        assert_eq!(decode_tcp(&[0xab, 3, 4, 0x98, 0x3a, 1, 2, 3, 4, 5]), CspMessage::ClientMessage { from: 4, kind: 15000, size: 5 });
        let mut collision = vec![0xab, 3, 0, 0x60, 0xea];
        collision.extend(event::COLLISION_UPDATE.to_le_bytes());
        assert_eq!(decode_tcp(&collision), CspMessage::ClientMessage { from: 0, kind: 60000, size: 4 });
        collision.push(0);
        assert_eq!(decode_tcp(&collision), CspMessage::CollisionUpdate { slot: 0, enabled: false });
        let out = handshake_out(0x0807_0605_0403_0201);
        assert_eq!(out, [0xab, 3, 1, 0, 0xd1, 0x10, 0, 0, 1, 3, 1, 0, 1, 2, 3, 4, 5, 6, 7, 8]);
    }
}
