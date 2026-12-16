// SPDX-License-Identifier: MIT OR Apache-2.0

//! Where Assetto Corsa is installed. Everything here only looks; nothing is written.
//!
//! [`ac_root`] is the one place that decides:
//! 1. the environment variable `AC_ROOT`, when it is set (and nothing else then: a wrong
//!    path there is not silently replaced by another install);
//! 2. Steam's usual place, `C:\Program Files (x86)\Steam\steamapps\common\assettocorsa`;
//! 3. every Steam library: Steam's own folder (from the registry, else the usual places) and
//!    the folders its `steamapps\libraryfolders.vdf` lists (a game installed on another
//!    drive is in one of those), each with `steamapps\common\assettocorsa`.
//!
//! On macOS there is no Steam AC: Mac players keep a Windows Steam in a Wine bottle of
//! CrossOver or Whisky, so step 3 looks for Steam in each bottle's `drive_c` and reads the
//! Windows paths of its `libraryfolders.vdf` through the bottle's `dosdevices` (Task P3e).

use std::path::{Path, PathBuf};

use crate::vfs::PathExt;

const USUAL_PLACE: &str = r"C:\Program Files (x86)\Steam\steamapps\common\assettocorsa";

/// Is this Assetto Corsa's folder? (It has `content` and `system`.)
pub fn is_ac_root(folder: &Path) -> bool {
    folder.join("content").vfs_is_dir() && folder.join("system").vfs_is_dir()
}

static GIVEN_ROOT: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);

/// Says where the game's folder is, instead of looking for it (`None`: look again). For a
/// program whose files do not come from a Steam library: the browser build names the folder
/// its mounted files sit under ([`crate::vfs::mount`]).
pub fn set_ac_root(root: Option<PathBuf>) {
    *GIVEN_ROOT.write().unwrap() = root;
}

static GIVEN_DOCUMENTS: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);

/// Says which folder stands for `Documents\Assetto Corsa` (`None`: the user's own again).
/// rustyac.exe `--documents`: the launcher's folder, so a drive it starts reads the files it
/// wrote.
pub fn set_documents(folder: Option<PathBuf>) {
    *GIVEN_DOCUMENTS.write().unwrap() = folder;
}

/// `Documents\Assetto Corsa` of the current user, where the game keeps the player's `cfg`,
/// `setups`, `replay` and `out`, or the folder [`set_documents`] named. Read only.
pub fn documents() -> Option<PathBuf> {
    if let Some(folder) = GIVEN_DOCUMENTS.read().unwrap().clone() {
        return Some(folder);
    }
    user_documents()
}

/// The user's own `Documents\Assetto Corsa`, whatever [`set_documents`] says. Off Windows: the
/// one in Proton's prefix beside the Steam library AC is in, else `~/Documents/Assetto Corsa`.
/// macOS: the one of the Wine bottle AC is in (the first user of its `drive_c/users` that has
/// one), else `~/Documents/Assetto Corsa`.
pub fn user_documents() -> Option<PathBuf> {
    #[cfg(windows)]
    return Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join("Documents").join("Assetto Corsa"));
    #[cfg(target_os = "macos")]
    {
        let in_bottle = ac_root().and_then(|root| wine_prefix_of(&root)).and_then(|prefix| {
            let mut users: Vec<PathBuf> = std::fs::read_dir(prefix.join("drive_c/users")).ok()?.flatten().map(|e| e.path()).collect();
            users.sort();
            users.into_iter().map(|user| user.join("Documents/Assetto Corsa")).find(|folder| folder.is_dir())
        });
        in_bottle.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join("Documents/Assetto Corsa")))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        // ac_root is <library>/steamapps/common/assettocorsa; 244210 is AC's Steam app id
        let proton = ac_root().and_then(|root| Some(root.parent()?.parent()?.join("compatdata/244210/pfx/drive_c/users/steamuser/Documents/Assetto Corsa")));
        proton.filter(|folder| folder.is_dir()).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join("Documents/Assetto Corsa")))
    }
}

/// Assetto Corsa's own folder, or `None` when it is not found. Read only.
pub fn ac_root() -> Option<PathBuf> {
    if let Some(root) = GIVEN_ROOT.read().unwrap().clone() {
        return Some(root);
    }
    if let Some(root) = std::env::var_os("AC_ROOT") {
        let root = PathBuf::from(root);
        return is_ac_root(&root).then_some(root);
    }
    let usual = PathBuf::from(USUAL_PLACE);
    if is_ac_root(&usual) {
        return Some(usual);
    }
    for steam in steam_folders() {
        for library in std::iter::once(steam.clone()).chain(libraries_of(&steam).into_iter().map(|library| library_folder(&steam, library))) {
            // one part at a time: a backslash is no separator off Windows
            let root = library.join("steamapps").join("common").join("assettocorsa");
            if is_ac_root(&root) {
                return Some(root);
            }
        }
    }
    None
}

/// What to tell the user when [`ac_root`] found nothing.
pub fn not_found_hint() -> String {
    match std::env::var_os("AC_ROOT") {
        Some(root) => format!("AC_ROOT is set to {}, which is not Assetto Corsa's folder (no content and system folders in it)", PathBuf::from(root).display()),
        None if cfg!(target_os = "macos") => "Assetto Corsa was not found in the Steam of a CrossOver or Whisky bottle; set the environment variable AC_ROOT to its folder (the one with content and system in it)".to_string(),
        None => "Assetto Corsa was not found in Steam's usual place or in any Steam library; set the environment variable AC_ROOT to its folder (the one with content and system in it)".to_string(),
    }
}

/// Steam's own folder: what the registry says, then the usual places.
fn steam_folders() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = Vec::new();
    let mut add = |folder: PathBuf| {
        if folder.join("steamapps").is_dir() && !folders.contains(&folder) {
            folders.push(folder);
        }
    };
    for folder in registry::steam_paths() {
        add(folder);
    }
    for variable in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(base) = std::env::var_os(variable) {
            add(PathBuf::from(base).join("Steam"));
        }
    }
    folders
}

/// A library as `libraryfolders.vdf` names it, as a path of this system: on macOS a bottle's
/// Steam names Windows paths (`D:\\Games`), read through the bottle ([`wine_path`]); elsewhere
/// it is one already.
fn library_folder(steam: &Path, library: PathBuf) -> PathBuf {
    #[cfg(target_os = "macos")]
    if let Some(path) = wine_prefix_of(steam).and_then(|prefix| wine_path(&prefix, &library.to_string_lossy())) {
        return path;
    }
    let _ = steam;
    library
}

/// The Wine prefix (a CrossOver or Whisky bottle) a path is in: the folder above its `drive_c`.
pub fn wine_prefix_of(path: &Path) -> Option<PathBuf> {
    path.ancestors().find(|a| a.file_name().is_some_and(|n| n == "drive_c")).and_then(Path::parent).map(Path::to_path_buf)
}

/// A Windows path (`C:\\Program Files (x86)\\Steam`) inside the Wine prefix `prefix`: the drive
/// letter through `dosdevices/<letter>:` (Wine's own link from each letter to its folder; `c:`
/// is `../drive_c`), the rest one part at a time. `None`: not a drive-letter path.
/// Unix only: a bottle exists only on a Unix host, and on Windows `join("c:")` is a drive prefix
/// that replaces the whole path.
#[cfg(unix)]
pub fn wine_path(prefix: &Path, windows: &str) -> Option<PathBuf> {
    let bytes = windows.as_bytes();
    if bytes.len() < 2 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' {
        return None;
    }
    let mut path = prefix.join("dosdevices").join(format!("{}:", (bytes[0] as char).to_ascii_lowercase()));
    for part in windows[2..].split(['\\', '/']).filter(|p| !p.is_empty()) {
        path.push(part);
    }
    Some(path)
}

/// The library folders a Steam install lists in `steamapps\libraryfolders.vdf` (or the older
/// `config\libraryfolders.vdf`).
fn libraries_of(steam: &Path) -> Vec<PathBuf> {
    [steam.join("steamapps").join("libraryfolders.vdf"), steam.join("config").join("libraryfolders.vdf")]
        .iter()
        .filter_map(|file| std::fs::read(file).ok())
        .flat_map(|bytes| library_paths(&String::from_utf8_lossy(&bytes)))
        .collect()
}

/// The folders named in the text of a `libraryfolders.vdf`. Two forms exist:
/// `"path"  "D:\\Games\\Steam"` inside a numbered block (today's), and
/// `"1"  "D:\\Games\\Steam"` directly (before 2021).
pub fn library_paths(vdf: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for line in vdf.lines() {
        let strings = quoted(line);
        let [key, value] = strings.as_slice() else { continue };
        let numbered = !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit());
        if (key.eq_ignore_ascii_case("path") || numbered) && value.contains(['\\', '/']) {
            paths.push(PathBuf::from(value));
        }
    }
    paths
}

/// The quoted strings of one line, with `\\` and `\"` unescaped.
fn quoted(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c != '"' {
            continue;
        }
        let mut text = String::new();
        while let Some(c) = chars.next() {
            match c {
                '\\' => text.extend(chars.next()),
                '"' => break,
                c => text.push(c),
            }
        }
        out.push(text);
    }
    out
}

#[cfg(windows)]
mod registry {
    use std::ffi::c_void;
    use std::path::PathBuf;

    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
    /// A string, and nothing else, is accepted.
    const RRF_RT_REG_SZ: u32 = 0x0000_0002;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(key: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn string_value(root: isize, key: &str, value: &str) -> Option<String> {
        let (key, value) = (wide(key), wide(value));
        let mut buffer = [0u16; 1024];
        let mut size = std::mem::size_of_val(&buffer) as u32;
        // SAFETY: a read of one registry string into a buffer whose size in bytes is passed;
        // the two names are NUL-terminated and live through the call.
        let status = unsafe { RegGetValueW(root, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buffer.as_mut_ptr().cast(), &mut size) };
        if status != 0 {
            return None;
        }
        let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..len]))
    }

    /// Where Steam says it is installed (read only).
    pub fn steam_paths() -> Vec<PathBuf> {
        [
            (HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"),
        ]
        .into_iter()
        .filter_map(|(root, key, value)| string_value(root, key, value))
        .map(|path| PathBuf::from(path.replace('/', "\\")))
        .collect()
    }
}

/// macOS (Task P3e): Steam's folder in every CrossOver or Whisky bottle. Where the bottles
/// are, from each project's own documentation (read 2026-12-06):
/// - CrossOver: "The default user bottle directory is `~/Library/Application
///   Support/CrossOver/Bottles`", and "the default location to make the bottle available to all
///   users is `/Library/Application Support/CrossOver/Bottles`"
///   (support.codeweavers.com/advanced-crossover-mac-configuration). A `BottleDir` changed with
///   `defaults write` is not read: the chooser finds such a bottle.
/// - Whisky: "Bottles: `~/Library/Containers/com.isaacmarovitz.Whisky/Bottles`"
///   (docs.getwhisky.app/paths.html). A bottle made outside that folder: the chooser.
#[cfg(target_os = "macos")]
mod registry {
    use std::path::PathBuf;

    pub fn steam_paths() -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = std::env::var_os("HOME").map(PathBuf::from).into_iter()
            .flat_map(|home| ["Library/Application Support/CrossOver/Bottles", "Library/Containers/com.isaacmarovitz.Whisky/Bottles"].map(|p| home.join(p)))
            .collect();
        folders.push(PathBuf::from("/Library/Application Support/CrossOver/Bottles"));
        let mut bottles: Vec<PathBuf> = folders.iter().filter_map(|folder| std::fs::read_dir(folder).ok()).flat_map(|dir| dir.flatten().map(|e| e.path())).collect();
        bottles.sort();
        // Steam's two Windows defaults in each bottle's C: drive
        bottles.iter().flat_map(|bottle| ["Program Files (x86)", "Program Files"].map(|p| bottle.join("drive_c").join(p).join("Steam"))).collect()
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod registry {
    /// No registry: Steam's usual folders (native, the old `~/.steam` link, Flatpak).
    pub fn steam_paths() -> Vec<std::path::PathBuf> {
        let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else { return Vec::new() };
        [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam"].iter().map(|path| home.join(path)).collect()
    }
}

/// The macOS app bundle a program in `folder` runs in, when `folder` is a bundle's
/// `<name>.app/Contents/MacOS` (Task P3e).
pub fn app_bundle_of(folder: &Path) -> Option<&Path> {
    let contents = folder.parent().filter(|_| folder.file_name().is_some_and(|n| n == "MacOS"))?;
    let bundle = contents.parent().filter(|_| contents.file_name().is_some_and(|n| n == "Contents"))?;
    bundle.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")).then_some(bundle)
}

/// The running program's folder.
fn program_folder() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_path_buf())
}

/// rustyAC's own folder when no option names one: its `cfg`, setups, replays, the player's id.
/// The program's folder, except in a macOS app (`rustyAC.app/Contents/MacOS`): the app is
/// signed, and a downloaded one runs from a read-only copy until it is moved, so there it is
/// `~/Library/Application Support/rustyAC`, beside the remembered choice (Task P3e).
pub fn own_folder() -> Option<PathBuf> {
    let folder = program_folder()?;
    if cfg!(target_os = "macos") && app_bundle_of(&folder).is_some() {
        return Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/rustyAC"));
    }
    Some(folder)
}

/// Where the files shipped with the program are (the required-files lists): its folder, or the
/// app's `Contents/Resources` on macOS.
pub fn shipped_folder() -> Option<PathBuf> {
    let folder = program_folder()?;
    match app_bundle_of(&folder) {
        Some(bundle) => Some(bundle.join("Contents/Resources")),
        None => Some(folder),
    }
}

/// The folder the player put the program in: its folder, or the one holding the macOS app (a
/// tester's pack sits beside the app).
pub fn program_place() -> Option<PathBuf> {
    let folder = program_folder()?;
    match app_bundle_of(&folder) {
        Some(bundle) => Some(bundle.parent()?.to_path_buf()),
        None => Some(folder),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_program_in_an_app_bundle() {
        assert_eq!(app_bundle_of(Path::new("/Applications/rustyAC.app/Contents/MacOS")), Some(Path::new("/Applications/rustyAC.app")));
        assert_eq!(app_bundle_of(Path::new("/x/rustyAC.APP/Contents/MacOS")), Some(Path::new("/x/rustyAC.APP")));
        assert_eq!(app_bundle_of(Path::new("/x/target/release")), None);
        assert_eq!(app_bundle_of(Path::new("/x/rustyAC/Contents/MacOS")), None);
        assert_eq!(app_bundle_of(Path::new("/x/rustyAC.app/MacOS")), None);
        assert_eq!(app_bundle_of(Path::new("MacOS")), None);
    }

    #[test]
    fn outside_an_app_bundle_every_folder_is_the_programs() {
        // cfg, the shipped lists and a tester's pack stay beside a plain program (Windows, Linux, a bare macOS build)
        let folder = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
        assert_eq!(own_folder(), Some(folder.clone()));
        assert_eq!(shipped_folder(), Some(folder.clone()));
        assert_eq!(program_place(), Some(folder));
    }

    use super::*;

    #[test]
    fn library_folders_of_both_file_forms() {
        let new = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"label\"\t\t\"\"\n\t\t\"apps\"\n\t\t{\n\t\t\t\"244210\"\t\t\"30415652446\"\n\t\t}\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Steam Library\"\n\t}\n}\n";
        assert_eq!(library_paths(new), [PathBuf::from(r"C:\Program Files (x86)\Steam"), PathBuf::from(r"D:\Steam Library")]);
        let old = "\"LibraryFolders\"\n{\n\t\"TimeNextStatsReport\"\t\t\"1600000000\"\n\t\"ContentStatsID\"\t\t\"-123\"\n\t\"1\"\t\t\"E:\\\\Games\"\n}\n";
        assert_eq!(library_paths(old), [PathBuf::from(r"E:\Games")]);
        let linux = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"/home/me/.local/share/Steam\"\n\t}\n}\n";
        assert_eq!(library_paths(linux), [PathBuf::from("/home/me/.local/share/Steam")]);
    }

    #[test]
    #[cfg(unix)]
    fn a_bottles_windows_paths_through_its_drive_letters() {
        let prefix = Path::new("/Users/me/Library/Application Support/CrossOver/Bottles/Steam");
        assert_eq!(wine_path(prefix, r"C:\Program Files (x86)\Steam"), Some(prefix.join("dosdevices/c:/Program Files (x86)/Steam")));
        assert_eq!(wine_path(prefix, "d:/Games"), Some(prefix.join("dosdevices/d:/Games")));
        assert_eq!(wine_path(prefix, r"\\server\share"), None);
        assert_eq!(wine_path(prefix, "/Volumes/Games"), None);
        let root = prefix.join("drive_c/Program Files (x86)/Steam/steamapps/common/assettocorsa");
        assert_eq!(wine_prefix_of(&root).as_deref(), Some(prefix));
        assert_eq!(wine_prefix_of(Path::new("/Volumes/BOOTCAMP/Program Files (x86)")), None);
    }

    #[test]
    fn the_steam_registry_can_be_asked() {
        // whatever it says (nothing on a machine without Steam), asking must not fail
        let _ = registry::steam_paths();
        let _ = not_found_hint();
    }
}
