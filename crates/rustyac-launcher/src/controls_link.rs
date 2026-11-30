// SPDX-License-Identifier: GPL-3.0-or-later

//! The controls window while it is open: [`ControlsWindow`] fed by the devices `rustyac
//! --controls-devices` shows (a process of its own: the game's device code, and on Linux SDL stays
//! out of the GTK process). Each of its readings, one every 50 ms, is one tick of the window's timer.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use crate::controls::{ControlsWindow, Input, Notice, Reading};
use crate::folders::AppFolder;
use crate::jss::{self, Value};
use crate::page::os_path;

#[derive(Default)]
struct State {
    /// `None` until the first reading.
    window: Option<ControlsWindow>,
    /// The page was closed: what still comes in is not for this window.
    closed: bool,
}

pub struct Link {
    state: Arc<Mutex<State>>,
    child: Option<Child>,
}

/// One reading of the devices (`dev` and `pad` lines up to `end`); `None` when there are no more.
fn read_input(lines: &mut impl Iterator<Item = std::io::Result<String>>) -> Option<Input> {
    let mut input = Input::default();
    loop {
        let line = lines.next()?.ok()?;
        match line.split_once(' ') {
            Some(("dev", device)) => input.devices.extend(Reading::parse(device, input.devices.len())),
            Some(("pad", buttons)) => input.pad = buttons.parse().ok(),
            _ if line == "end" => return Some(input),
            _ => {}
        }
    }
}

impl Link {
    pub fn open(game: &Path, folders: &AppFolder) -> Link {
        let mut command = Command::new(game);
        let cfg = &folders.user_config_dir;
        command.arg("--controls-devices").arg("--controls").arg(os_path(&format!("{cfg}controls.ini")));
        // (the launcher's folders, not Documents)
        command.arg("--documents").arg(os_path(&folders.user_data_path)).arg("--cfg-dir").arg(os_path(cfg));
        command.stdin(Stdio::null()).stdout(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let state = Arc::new(Mutex::new(State::default()));
        let folders = folders.clone();
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(e) => {
                let mut window = ControlsWindow::open(&folders, &Input::default());
                window.failed = Some(format!("{}: {e}", game.display()));
                state.lock().unwrap().window = Some(window);
                return Link { state, child: None };
            }
        };
        let mut lines = BufReader::new(child.stdout.take().expect("piped")).lines();
        let shared = state.clone();
        std::thread::spawn(move || loop {
            let input = read_input(&mut lines);
            let mut state = shared.lock().unwrap();
            if state.closed {
                return;
            }
            let now = input.clone().unwrap_or_default();
            match &mut state.window {
                Some(window) => window.tick(&now),
                None => state.window = Some(ControlsWindow::open(&folders, &now)),
            }
            if input.is_none() {
                if let Some(window) = &mut state.window {
                    window.failed = Some("rustyac --controls-devices ended: no devices can be read".into());
                }
                return;
            }
        });
        Link { state, child: Some(child) }
    }

    /// What the page did (none: it only looks), and how the window is now (`{}`: no reading yet).
    pub fn request(&self, action: Option<&str>) -> (String, Vec<Notice>) {
        let mut state = self.state.lock().unwrap();
        let Some(window) = &mut state.window else { return ("{}".into(), Vec::new()) };
        if let Some(action) = action {
            window.failed = None;
            window.act(action);
        }
        let mut all = Value::obj();
        all.set("window", window.view());
        (jss::serialize(&all), std::mem::take(&mut window.notices))
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.state.lock().unwrap().closed = true;
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the game writes is what the window reads.
    #[test]
    fn a_reading_comes_through() {
        let device = rustyac_game::input::RawDevice {
            joy: 2,
            name: "a|b",
            instance: "i",
            product: "p",
            kind: 0x16,
            has_axes: true,
            buttons: 19,
            axes: [1, 2, 3, 4, 5, 6, 7, 65535],
            pressed: vec![0, 18],
        };
        let line = rustyac_game::input::raw_line(device);
        let text = ["dev ", &line, "@pad 4096@end@dev ", &line, "@"].concat().replace('@', "
");
        let mut lines = text.as_bytes().lines();
        let input = read_input(&mut lines).unwrap();
        let want = Reading {
            name: "a b".into(),
            instance: "i".into(),
            product: "p".into(),
            kind: 0x16,
            has_axes: true,
            buttons: 19,
            axes: [1, 2, 3, 4, 5, 6, 7, 65535],
            pressed: vec![0, 18],
            joy: 2,
        };
        assert_eq!(input, Input { devices: vec![want], pad: Some(4096) });
        // cut off in the middle: no reading
        assert!(read_input(&mut lines).is_none());
        assert_eq!(Reading::parse("half a line|x", 0), None);
    }
}
