// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Assetto Corsa's launcher (AssettoCorsa.exe, Kunos Simulazioni).

//! The window's pieces that do not depend on its browser, for WebView2 ([`shell`](crate::shell))
//! and WebKitGTK (`shell_gtk.rs`, the module `shell` on Linux) alike: the theme, its events, the script steps
//! of the checks, and the game's command line when Drive is clicked.

use std::path::Path;
use std::process::Command;

use crate::folders::AppFolder;
use crate::ini::IniFile;
use crate::{appini, net};

/// The controls window's page (`showcontrols`).
const CONTROLS_PAGE: &str = include_str!("controls.html");

/// Shows it over the theme, which stays there underneath as it does under the launcher's window.
pub fn show_controls_js() -> String {
    let mut page = String::new();
    crate::jss::quote(CONTROLS_PAGE, &mut page);
    let hide = HIDE_CONTROLS_JS;
    let visible = js_event("ACControlsEvent", &["Visible", "true"]);
    format!(
        "{hide}(function(){{var f=document.createElement('iframe');f.id='rustyac-controls';\
         f.style.cssText='position:fixed;left:0;top:0;width:100%;height:100%;border:0;margin:0;z-index:2147483647';\
         f.onload=function(){{f.contentWindow.focus()}};f.srcdoc={page};document.body.appendChild(f)}})();{visible}"
    )
}

const HIDE_CONTROLS_JS: &str = "(function(){var f=document.getElementById('rustyac-controls');if(f)f.parentNode.removeChild(f)})();";

/// `TheControllerSetup.IsVisibleChanged`: the page goes, the theme is told.
pub fn hide_controls_js() -> String {
    format!("{HIDE_CONTROLS_JS}{}", js_event("ACControlsEvent", &["Visible", "false"]))
}

/// `TheControllerSetup.ControlsError`.
pub fn controls_error_js(text: &str) -> String {
    js_event("ACControlsEvent", &["Error", &text.replace('\n', "")])
}

/// The launcher's theme (`Theme`): the default one, or launcher.ini's `[WINDOW] THEME`.
pub struct Theme {
    pub id: String,
    /// `index.html`.
    pub path: String,
    pub load_default_libs: bool,
    pub scripts: Vec<String>,
}

impl Theme {
    pub fn url(&self) -> String {
        net::uri_path(&self.path)
    }

    pub fn folder(&self) -> &str {
        &self.path[..self.path.rfind('\\').unwrap_or(0)]
    }
}

/// `GetAvailableThemes`, then the one launcher.ini names. A theme folder without a theme.ini
/// gets one written by the launcher; here such a theme is skipped, as the game's folder is
/// never written.
pub fn current_theme(f: &AppFolder, launcher_ini: &IniFile) -> Theme {
    let mut themes = Vec::new();
    let default_ini = format!("{}default\\theme.ini", f.default_themes_dir);
    let read_theme = |id: &str, folder: &str, ini_path: &str| {
        let ini = IniFile::new(ini_path);
        Theme {
            id: id.into(),
            path: format!("{folder}\\index.html"),
            load_default_libs: ini.read(Some("theme"), Some("loaddefault")) == "true",
            scripts: ini.read(Some("THEME"), Some("scripts")).split(',').map(str::to_string).collect(),
        }
    };
    if net::file_exists(&default_ini) {
        themes.push(read_theme("default", &format!("{}default", f.default_themes_dir), &default_ini));
    }
    for dir in net::list(&f.default_themes_dir, true).unwrap_or_default() {
        let ini = format!("{dir}\\theme.ini");
        if dir != format!("{}default", f.default_themes_dir) && net::file_exists(&ini) && net::file_exists(&format!("{dir}\\index.html")) {
            themes.push(read_theme(&dir.replace(&f.default_themes_dir, ""), &dir, &ini));
        }
    }
    let selected = launcher_ini.read(Some("WINDOW"), Some("Theme"));
    let i = themes.iter().position(|t| t.id == selected).unwrap_or(0);
    themes.swap_remove(i)
}

/// `GetJSEvent`.
pub fn js_event(name: &str, args: &[&str]) -> String {
    let mut text = args.join(",");
    if !args.is_empty() {
        text = format!("\"{}\"", text.replace(',', "\",\""));
    }
    format!("if(typeof $ != 'undefined') $(document).trigger(\"{name}\", [{text}]);")
}

/// One step of a script.
#[derive(Debug)]
pub enum Step {
    /// `wait <ms>`.
    Wait(u64),
    /// `js <code>`: run it in the page.
    Js(String),
    /// `click <selector>`: jQuery's click on what the selector finds.
    Click(String),
    /// `until <ms> <expression>`: wait until the expression is true (the check fails after ms).
    Until(u64, String),
    /// `shot <file.png>`: the page as it is now.
    Shot(String),
    /// `game-exit <ms>`: wait until the game that "drive" started has ended.
    GameExit(u64),
    /// `log <text>`.
    Log(String),
}

pub fn parse_step(line: &str) -> Option<Step> {
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    let ms = |s: &str| s.parse::<u64>().ok();
    Some(match verb {
        "wait" => Step::Wait(ms(rest)?),
        "js" => Step::Js(rest.into()),
        "click" => Step::Click(rest.into()),
        "until" => {
            let (t, expr) = rest.split_once(' ')?;
            Step::Until(ms(t)?, expr.into())
        }
        "shot" => Step::Shot(rest.into()),
        "game-exit" => Step::GameExit(ms(rest)?),
        "log" => Step::Log(rest.into()),
        _ => return None,
    })
}

/// The original asks the language the first time on its own WPF screen (English, Italiano) and
/// writes launcher.ini [WINDOW] LANGUAGE. The theme's own first-run wizard asks the same two and
/// writes the same key, but the default theme never loads it: loaded with the theme's modules, it
/// shows itself only while that key is empty.
// jQuery's trigger("loadModules") also calls document.onloadModules, which needs no jQuery yet
pub const WIZARD_JS: &str = "document.onloadModules=function(){__AC.loadModule('FirstRunWizard','body > .modules','en',null,true)};";

/// A launcher path (its folders are spelled with `\`) as the system spells it.
pub fn os_path(path: &str) -> String {
    if cfg!(windows) {
        path.to_string()
    } else {
        path.replace('\\', "/")
    }
}

/// rustyac's command line for the race the theme set up (`acs.exe` reads it all from race.ini).
pub fn game_command(f: &AppFolder, game: &Path, game_args: &[String]) -> Command {
    let mut cmd = Command::new(game);
    let dir = |path: &str| os_path(path.trim_end_matches('\\'));
    // (--cfg-dir: the game looks for what the controls window saved where the window saved it)
    cmd.arg("--documents").arg(dir(&f.user_data_path)).arg("--out-dir").arg(dir(&f.user_out_dir)).arg("--cfg-dir").arg(dir(&f.user_config_dir));
    // acs.exe takes car and track from race.ini; rustyac.exe from its command line
    let race = IniFile::new(appini::get(f, "race"));
    // an online join: rustyac.exe takes it from [REMOTE] when it is given no car or track
    let remote = race.read(Some("REMOTE"), Some("ACTIVE")) == "1";
    // a replay of the replays page: the file names its own track and cars
    let replay = race.read(Some("REPLAY"), Some("ACTIVE")) == "1";
    if replay {
        cmd.arg("--replay").arg(os_path(&format!("{}{}", f.user_replay_dir, race.read(Some("REPLAY"), Some("FILENAME")))));
    }
    for (flag, key) in [("--car", "MODEL"), ("--track", "TRACK"), ("--layout", "CONFIG_TRACK")].into_iter().filter(|_| !remote && !replay) {
        let value = race.read(Some("RACE"), Some(key));
        if !value.is_empty() {
            cmd.arg(flag).arg(value);
        }
    }
    cmd.args(game_args);
    // the extra cars and tracks laid over the install (Task W5): the game mounts the same
    if let Some(file) = crate::files::game_files() {
        cmd.env("RUSTYAC_GAME_FILES", file);
    }
    if let Some(dir) = game.parent() {
        cmd.current_dir(dir);
    }
    // NOT AC: the launcher has no console, so what the game prints is kept for a report, in a
    // file of its own beside the game's log (each start writes it anew)
    if let Ok(log) = rustyac_content::guard::create(os_path(&format!("{}rustyac_log.txt", f.user_logs_dir))) {
        if let Ok(twin) = log.try_clone() {
            cmd.stdout(log).stderr(twin);
        }
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drive_takes_the_bindings_as_the_game_alone_does() {
        // (rustyac-game's the_newer_of_the_two_controls_files_counts takes this line on from here)
        let docs = std::path::absolute(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/game_command_test")).unwrap();
        std::fs::create_dir_all(docs.join("cfg/controllers/savedsetups")).unwrap();
        let text = |name: &str| docs.join(name).to_string_lossy().into_owned();
        std::fs::write(text("cfg/race.ini"), "[RACE]\nMODEL=c\nTRACK=t\n").unwrap();
        let f = AppFolder::new(&text("no_game"), &docs.to_string_lossy());
        let command = game_command(&f, Path::new("rustyac"), &["--windowed".into()]);
        let line: Vec<_> = command.get_args().map(|a| a.to_string_lossy().replace('\\', "/")).collect();
        let [documents, out, cfg] = [docs.to_string_lossy().into_owned(), text("out"), text("cfg")].map(|p| p.replace('\\', "/"));
        assert_eq!(line, ["--documents", &documents, "--out-dir", &out, "--cfg-dir", &cfg, "--car", "c", "--track", "t", "--windowed"]);
        std::fs::remove_dir_all(&docs).unwrap();
    }
}
