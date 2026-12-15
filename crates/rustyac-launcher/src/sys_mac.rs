// SPDX-License-Identifier: GPL-3.0-or-later

//! What the launcher asks the system for on macOS (AppKit for the screens, the C library for the
//! local time, Foundation for the month names), as the bridge's [`Host`]. The screens are read on
//! the main thread (AppKit's rule); asked from another thread, the last ones read answer.

use std::sync::Mutex;

use objc2::runtime::NSObjectProtocol;
use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use objc2_foundation::{NSDateFormatter, NSUUID};

use crate::bridge::Host;

pub struct Unix {
    /// `GetPersonaName`.
    pub player_name: String,
}

/// A screen: its size in points, and in pixels with its refresh rate.
type Screen = ((f64, f64), (i32, i32, f32));

/// The screens as last read, the main one first.
static SCREENS: Mutex<Vec<Screen>> = Mutex::new(Vec::new());

/// Each screen: its size in points, and in pixels with its refresh rate (the main screen, the one
/// with the menu bar, first, as `NSScreen.screens` lists them).
fn screens() -> Vec<Screen> {
    let Some(mtm) = MainThreadMarker::new() else { return SCREENS.lock().unwrap().clone() };
    let list: Vec<_> = NSScreen::screens(mtm)
        .iter()
        .map(|s| {
            let (size, scale) = (s.frame().size, s.backingScaleFactor());
            // (0 for a screen that does not say, and before macOS 12, which has no such call: the
            // app runs from 10.13, Info.plist's LSMinimumSystemVersion)
            let hz = if s.respondsToSelector(objc2::sel!(maximumFramesPerSecond)) { s.maximumFramesPerSecond() as f32 } else { 0.0 };
            ((size.width, size.height), ((size.width * scale).round() as i32, (size.height * scale).round() as i32, hz))
        })
        .collect();
    *SCREENS.lock().unwrap() = list.clone();
    list
}

impl Host for Unix {
    fn primary_resolution(&self) -> (f64, f64) {
        // device independent pixels: points
        screens().first().map_or((1920.0, 1080.0), |s| s.0)
    }

    fn display_modes(&self) -> Vec<(u32, u32)> {
        // the proofs' fixed list, as on Windows (tools/proofs/launcher.sh)
        if let Ok(list) = std::env::var("RUSTYAC_DISPLAY_MODES") {
            return list.split(',').filter_map(|m| m.split_once('x')).map(|(w, h)| (w.parse().unwrap_or(0), h.parse().unwrap_or(0))).collect();
        }
        // shortcut: each screen's current size in pixels only, not every mode; when the game's own list is needed, ask SDL as the game does
        screens().into_iter().map(|(_, (w, h, _))| (w as u32, h as u32)).collect()
    }

    fn video_modes(&self) -> Option<Vec<(i32, i32, f32)>> {
        Some(screens().into_iter().map(|s| s.1).collect::<Vec<_>>()).filter(|m| !m.is_empty())
    }

    fn local_time(&self, file: Option<&str>) -> [i64; 7] {
        let modified = file.and_then(|f| std::fs::metadata(f.replace('\\', "/")).and_then(|m| m.modified()).ok());
        let at = modified.unwrap_or_else(std::time::SystemTime::now);
        let since = at.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let secs = since.as_secs() as libc::time_t;
        // SAFETY: localtime_r writes the fields into `tm`, which lives on this stack
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        unsafe { libc::localtime_r(&secs, &mut tm) };
        [tm.tm_year as i64 + 1900, tm.tm_mon as i64 + 1, tm.tm_mday as i64, tm.tm_hour as i64, tm.tm_min as i64, tm.tm_sec as i64, i64::from(since.subsec_millis())]
    }

    fn month_abbrev(&self, month: u32) -> String {
        // the user's locale, as the launcher's culture
        let names = NSDateFormatter::new().shortMonthSymbols();
        if (1..=names.count()).contains(&(month as usize)) {
            names.objectAtIndex(month as usize - 1).to_string()
        } else {
            String::new()
        }
    }

    fn player_name(&self) -> String {
        self.player_name.clone()
    }

    fn player_id(&self) -> String {
        // rustyac's own rule, in rustyAC's own folder (the game's too, so rustyac_net.ini is the same file)
        match rustyac_game::identity::resolve(None, true, rustyac_content::install::ac_root().as_deref(), None, &rustyac_content::install::own_folder().unwrap_or_default()) {
            Ok(id) => id.guid,
            // what the launcher answers without Steam: a new GUID each time
            Err(_) => NSUUID::UUID().UUIDString().to_string().to_lowercase(),
        }
    }
}
