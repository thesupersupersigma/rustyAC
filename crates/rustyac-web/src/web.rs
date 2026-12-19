// SPDX-License-Identifier: GPL-3.0-or-later

//! What the page calls (`web/app.js`).
//!
//! The page owns everything a browser makes asynchronous: picking a folder, fetching and
//! caching files, the frame callback, the keys and the pad. It hands the files in here
//! ([`FileWriter`], [`fs_list`]), where they are mounted in place of a disk, asks what is
//! there ([`index`]) and which files a drive needs ([`files_wanted`]), and then makes a
//! [`Game`] and calls [`Game::frame`] from `requestAnimationFrame`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use rustyac_content::imports;
use rustyac_content::vfs::{self, MemFs};
use rustyac_content::zip::{Need, Parts, Zip};
use rustyac_game::input::bindings::key_name;
use rustyac_game::input::ini::ControlsIni;
use rustyac_game::input::pad::PadState;
use rustyac_game::input::{device_name, DEVICE_PAD};
use rustyac_game::audio::GameAudio;
use rustyac_game::view::CarView;
use wasm_bindgen::prelude::*;

use crate::content;
use crate::controls;

thread_local! {
    /// Task 28: the session list the next offline drive runs with the referee (`?sessions=`).
    static SESSIONS: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    /// Task 41b: the next drive's sound keeps a sound tape and its call log (`?soundtape=`).
    static SOUND_TAPE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Task 41b: the next drive's sound keeps a sound tape and its FMOD call log, for
/// [`Game::sound_tape`] and [`Game::sound_end`] (a test hook).
#[wasm_bindgen]
pub fn set_sound_tape(on: bool) {
    SOUND_TAPE.with(|t| t.set(on));
}

/// Task 42b: the next drive begins in AC's ESC menu, as `rustyac.exe`'s at the wheel does
/// (`Sim::Sim`: unless `system/cfg/options.ini [OPTIONS] DISABLE_SHOW_MODE` is set).
#[wasm_bindgen]
pub fn set_esc_start(on: bool) {
    let disabled = rustyac_physics::data::ini::IniReader::load(&Path::new(ROOT).join("system/cfg/options.ini")).is_ok_and(|ini| ini.get_float("OPTIONS", "DISABLE_SHOW_MODE").unwrap_or(0.0) != 0.0);
    crate::session::ESC_START.with(|start| start.set(on && !disabled));
}

/// Task 45c: `?dragdrive=1`, the desktop's `--drag-drive` test mode for the launcher's drives.
#[wasm_bindgen]
pub fn set_drag_drive(on: bool) {
    crate::session::DRAG_DRIVE.with(|drive| drive.set(on));
}

/// Task 28: the session list of the next [`Game::create`] (`p10,q5,r3`; empty: no referee).
#[wasm_bindgen]
pub fn set_sessions(list: String) {
    SESSIONS.with(|s| *s.borrow_mut() = Some(list));
}
use crate::gpu::{Gpu, OtherCar};
use rustyac_game::render::ac::AcRenderer;
use crate::session::Session;

/// The folder the page's files sit under (a name only: nothing is on a disk).
pub(crate) const ROOT: &str = "ac";
/// The page's own `Documents/Assetto Corsa/cfg/video.ini` (its graphics settings) under the root.
const VIDEO_INI: &str = "docs/cfg/video.ini";

pub(crate) fn files() -> &'static Arc<MemFs> {
    static FILES: OnceLock<Arc<MemFs>> = OnceLock::new();
    FILES.get_or_init(|| {
        let files = Arc::new(MemFs::new());
        vfs::mount(Some(files.clone()));
        rustyac_content::install::set_ac_root(Some(PathBuf::from(ROOT)));
        files
    })
}

pub(crate) fn mounted(path: &str) -> String {
    format!("{ROOT}/{}", path.trim_start_matches('/'))
}

fn relative(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    text.strip_prefix(&format!("{ROOT}/")).unwrap_or(&text).to_string()
}

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    files();
}

/// Task 37c's proof in the page (`window.rustyac.raceProof`): a drive of the launcher's files
/// with the inputs of a drive the desktop recorded, as `examples/race_proof` runs it. JSON:
/// the chained state hash, the hash of the list of every step's hash, the steps, the cars,
/// whether the page's setup is the recording's, and race_out.json.
#[wasm_bindgen]
pub fn race_proof(race: &str, assists: Option<String>, seed: u32, tape: &[u8]) -> Result<String, JsError> {
    files();
    let proof = crate::race::replay_race(race, assists.as_deref(), seed, tape).map_err(|e| JsError::new(&e))?;
    let steps: Vec<u8> = proof.step_hashes.iter().flat_map(|h| h.to_le_bytes()).collect();
    let fnv = |bytes: &[u8]| bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3));
    let json = |text: &str| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t"));
    Ok(format!(
        "{{\"chain\":\"{:016x}\",\"steps_hash\":\"{:016x}\",\"steps\":{},\"cars\":{},\"same_setup\":{},\"race_out\":{}}}",
        proof.chain,
        fnv(&steps),
        proof.step_hashes.len(),
        proof.cars,
        proof.header == proof.tape_header,
        proof.race_out.map_or("null".to_string(), |bytes| json(&String::from_utf8_lossy(&bytes)))
    ))
}

/// Task 37c's speed test (`window.rustyac.raceSpeed`): the physics of a race.ini drive, the
/// player on the autodriver: `skip` steps (the grid's countdown), then `steps` steps timed, as
/// fast as they go, without drawing. JSON: the cars and the timed milliseconds.
#[wasm_bindgen]
pub fn race_speed(race: &str, assists: Option<String>, seed: u32, skip: u32, steps: u32) -> Result<String, JsError> {
    files();
    let mut session = crate::session::Session::from_race(race, assists.as_deref(), seed, false).map_err(|e| JsError::new(&e))?;
    session.input.lock().unwrap().autodrive = true;
    let mut run = |n: u32| -> Result<(), JsError> {
        let mut done = 0;
        while done < n {
            done += session.advance(0.09).map_err(|e| JsError::new(&e))?.steps;
        }
        Ok(())
    };
    run(skip)?;
    let started = now_ms();
    run(steps)?;
    let ms = now_ms() - started;
    Ok(format!("{{\"cars\":{},\"ms\":{ms:.1}}}", 1 + session.sim.opponents.len()))
}

/// The version of the build, for the page's footer.
#[wasm_bindgen]
pub fn version() -> String {
    format!("rustyAC {} (browser preview), maths: {:?}", env!("CARGO_PKG_VERSION"), rustyac_math::backend())
}

/// Says which files exist (paths relative to the game's folder, one per line) without
/// handing over their bytes.
#[wasm_bindgen]
pub fn fs_list(paths: &str) {
    for path in paths.lines().filter(|line| !line.is_empty()) {
        files().list(&mounted(path));
    }
}

/// Does the file have its bytes here already?
#[wasm_bindgen]
pub fn fs_has(path: &str) -> bool {
    files().has_bytes(&mounted(path))
}

/// Megabytes of file held in memory right now.
#[wasm_bindgen]
pub fn fs_megabytes() -> f64 {
    files().bytes_held() as f64 / 1e6
}

/// A small file in one piece.
#[wasm_bindgen]
pub fn fs_put(path: &str, bytes: &[u8]) {
    files().insert(&mounted(path), Arc::from(bytes));
}

/// A file that arrives in pieces (a 441 MB track model is streamed, never held twice).
#[wasm_bindgen]
pub struct FileWriter {
    bytes: Arc<[u8]>,
    filled: usize,
    hash: Option<crate::pack::Sha256>,
}

#[wasm_bindgen]
impl FileWriter {
    /// Room for a file of `size` bytes. `hashed`: work out the SHA-256 as the pieces arrive
    /// (a pack's manifest says what it has to be).
    #[wasm_bindgen(constructor)]
    pub fn new(size: f64, hashed: bool) -> Result<FileWriter, JsValue> {
        // (a wasm memory is 4 GB at most; the game's largest files are under half a gigabyte)
        if !(0.0..=3.0e9).contains(&size) {
            return Err(JsValue::from_str(&format!("a file of {size} bytes cannot be held in memory")));
        }
        Ok(FileWriter { bytes: std::iter::repeat_n(0u8, size as usize).collect(), filled: 0, hash: hashed.then(crate::pack::Sha256::new) })
    }

    /// The next piece. Returns the bytes received so far.
    pub fn write(&mut self, chunk: &[u8]) -> Result<f64, JsValue> {
        let bytes = Arc::get_mut(&mut self.bytes).ok_or("the file is already mounted")?;
        let end = self.filled + chunk.len();
        if end > bytes.len() {
            return Err(JsValue::from_str("more bytes than the file was said to have"));
        }
        bytes[self.filled..end].copy_from_slice(chunk);
        self.filled = end;
        if let Some(hash) = &mut self.hash {
            hash.update(chunk);
        }
        Ok(end as f64)
    }

    /// Mounts the file and returns its SHA-256 (empty when it was not asked for). An error
    /// when pieces are missing, or when `sha256` is given and is not the file's.
    pub fn commit(self, path: &str, sha256: &str) -> Result<String, JsValue> {
        if self.filled != self.bytes.len() {
            return Err(JsValue::from_str(&format!("{path}: {} of {} bytes arrived", self.filled, self.bytes.len())));
        }
        let hash = self.hash.map(crate::pack::Sha256::finish).unwrap_or_default();
        if !sha256.is_empty() && !hash.is_empty() && !hash.eq_ignore_ascii_case(sha256) {
            return Err(JsValue::from_str(&format!("{path}: the file is not the one the pack's manifest lists (SHA-256 {hash}, expected {sha256})")));
        }
        files().insert(&mounted(path), self.bytes);
        Ok(hash)
    }
}

pub(crate) fn json_text(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_refusal(refused: &Option<String>) -> String {
    match refused {
        // (without the mount's own folder name in front of a path)
        Some(why) => json_text(&why.replace(&format!("{ROOT}/"), "").replace(&format!("{ROOT}\\"), "")),
        None => "null".to_string(),
    }
}

/// The cars and tracks that are listed, as JSON: `{"cars": [{"id", "name", "refused"}],
/// "tracks": [{"track", "layout", "name", "refused"}]}`. `refused` is the loader's reason or
/// null. `check_cars`: build every car whose data is here to see whether it loads (a car
/// whose data has not been handed in yet is not refused, only unknown).
#[wasm_bindgen]
pub fn index(check_cars: bool) -> String {
    let root = Path::new(ROOT);
    let cars: Vec<String> = content::car_ids(root)
        .into_iter()
        .map(|id| {
            let data = format!("content/cars/{id}/data.acd");
            let here = fs_has(&data) || !files().is_listed(&mounted(&data));
            let refused = if check_cars && here { content::check_car(&id).err() } else { None };
            format!("{{\"id\": {}, \"name\": {}, \"refused\": {}}}", json_text(&id), json_text(&content::car_name(root, &id)), json_refusal(&refused))
        })
        .collect();
    let tracks: Vec<String> = content::tracks(root)
        .into_iter()
        .map(|t| format!("{{\"track\": {}, \"layout\": {}, \"name\": {}, \"refused\": {}}}", json_text(&t.track), json_text(&t.layout), json_text(&t.name), json_refusal(&t.refused)))
        .collect();
    format!("{{\"cars\": [{}], \"tracks\": [{}]}}", cars.join(", "), tracks.join(", "))
}

/// Does this car load? Empty, or the loader's refusal.
#[wasm_bindgen]
pub fn check_car(car: &str) -> String {
    let result = content::check_car(car).err().map(|why| why.replace(&format!("{ROOT}/"), "")).unwrap_or_default();
    // (the check asked for the car's collider model, which a list does not need: not wanted)
    files().take_wanted();
    result
}

/// What a folder the player picked holds (Task W5): its paths (relative, a folder's ending in `/`)
/// through `rustyac_content::imports::detect`, as [`import_json`].
#[wasm_bindgen]
pub fn detect_listing(name: &str, paths: &str) -> String {
    let listing = Zip::listing(Path::new(name), paths.lines().filter(|l| !l.is_empty()));
    import_json(imports::detect(imports::Source::Zip(Arc::new(listing)), name))
}

/// `{"kind": "full" | "content" | "car" | "track" | null, "cars": [[id, folder inside], ...], "tracks": [...]}`
fn import_json(found: Option<imports::Import>) -> String {
    let Some(found) = found else { return "{\"kind\": null, \"cars\": [], \"tracks\": []}".into() };
    let kind = match found.kind {
        imports::Kind::Full => "full",
        imports::Kind::Content => "content",
        imports::Kind::Car(_) => "car",
        imports::Kind::Track(_) => "track",
    };
    let items = |k| found.items(k).iter().map(|(id, at)| format!("[{}, {}]", json_text(id), json_text(at))).collect::<Vec<_>>().join(", ");
    format!("{{\"kind\": \"{kind}\", \"cars\": [{}], \"tracks\": [{}]}}", items("cars"), items("tracks"))
}

/// A zip the player picked (Task W5), read in place. The page reads the file asynchronously: a
/// call that lacks a part of it fails, [`PickedZip::need`] names the part, the page hands it over
/// with [`PickedZip::give`] and makes the call again.
#[wasm_bindgen]
pub struct PickedZip {
    name: String,
    parts: Arc<Parts>,
    zip: Option<Arc<Zip>>,
    need: Vec<f64>,
}

#[wasm_bindgen]
impl PickedZip {
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, len: f64) -> PickedZip {
        PickedZip { name: name.to_string(), parts: Arc::new(Parts::new(len as u64)), zip: None, need: Vec::new() }
    }

    pub fn give(&self, at: f64, bytes: Vec<u8>) {
        self.parts.give(at as u64, bytes);
    }

    /// `[at, length]` of the part the last failed call lacked; empty: it failed for another reason.
    pub fn need(&self) -> Vec<f64> {
        self.need.clone()
    }

    fn failed(&mut self, e: std::io::Error) -> JsError {
        self.need = Need::of(&e).map_or(Vec::new(), |n| vec![n.at as f64, n.len as f64]);
        JsError::new(&format!("{}: {e}", self.name))
    }

    fn zip(&mut self) -> Result<Arc<Zip>, JsError> {
        if self.zip.is_none() {
            let zip = Zip::from_bytes(Path::new(&self.name), self.parts.clone()).map_err(|e| self.failed(e))?;
            self.parts.forget();
            self.zip = Some(Arc::new(zip));
        }
        Ok(self.zip.clone().unwrap())
    }

    /// What the zip holds, as [`detect_listing`] says it of a folder.
    pub fn detect(&mut self) -> Result<String, JsError> {
        let zip = self.zip()?;
        let stem = self.name.rsplit_once('.').map_or(self.name.as_str(), |(stem, _)| stem);
        Ok(import_json(imports::detect(imports::Source::Zip(zip), stem)))
    }

    /// Every file's path in the zip, one per line.
    pub fn files(&mut self) -> Result<String, JsError> {
        Ok(self.zip()?.files().collect::<Vec<_>>().join("\n"))
    }

    /// One file, unpacked and checked against its CRC.
    pub fn read(&mut self, path: &str) -> Result<Vec<u8>, JsError> {
        // shortcut: the packed file and the unpacked one are both in memory for a moment (a big track model in a zip: twice its size); stream it if that ever runs out of memory
        let read = self.zip()?.read(path).map_err(|e| self.failed(e))?;
        // (only once it is read: the parts of a call made again are still wanted)
        self.parts.forget();
        Ok(read)
    }
}

/// Does a car (`cars`) or track (`tracks`) the player added load? The desktop launcher's Drive
/// check (`rustyac_content::required::loads`): `{"why": "" or the message, "wanted": [files to
/// fetch first, then ask again]}`. The page has no DLC lists: `dlcs_here` (the player's own folder,
/// which may hold any DLC) lets a DLC's model through, else (the preview pack, no DLC) it says
/// which DLC the model needs.
#[wasm_bindgen]
pub fn check_pick(kind: &str, id: &str, layout: &str, dlcs_here: bool) -> String {
    use rustyac_content::required::{loads, List, Lists, DLCS};
    let lists = Lists { base: List::default(), dlcs: if dlcs_here { DLCS.iter().map(|d| (d.1, List::default())).collect() } else { Vec::new() } };
    let why = loads(Path::new(ROOT), kind, id, layout, &lists, &|_| false).err().map(|why| why.replace(&format!("{ROOT}/"), "")).unwrap_or_default();
    let wanted: Vec<String> = files().take_wanted().iter().map(|path| json_text(&relative(Path::new(path)))).collect();
    format!("{{\"why\": {}, \"wanted\": [{}]}}", json_text(&why), wanted.join(", "))
}

/// The files a drive needs that are listed but not here yet, one per line. Call it again
/// after fetching them: with the first files in hand more can be named (the model a
/// `lods.ini` points to). Empty: everything is here.
#[wasm_bindgen]
pub fn files_wanted(car: &str, track: &str, layout: &str) -> String {
    let mut wanted: Vec<String> = content::files_of_drive(Path::new(ROOT), car, track, layout).iter().map(|path| relative(path)).filter(|path| !fs_has(path)).collect();
    // and what a load of this car or track stumbled over last time
    let mine = [format!("content/cars/{car}/").to_ascii_lowercase(), format!("content/tracks/{track}/").to_ascii_lowercase(), "system/".to_string()];
    wanted.extend(files().take_wanted().iter().map(|path| relative(Path::new(path))).filter(|path| !fs_has(path) && mine.iter().any(|prefix| path.to_ascii_lowercase().starts_with(prefix))));
    wanted.sort();
    wanted.dedup();
    wanted.join("\n")
}

/// [`files_wanted`] for Full mode: also what AC's renderer reads
/// ([`content::files_of_picture`]), and what its last load asked for. After a Full
/// [`Game::create`] a list that is not empty: those files, and the game made again.
#[wasm_bindgen]
pub fn files_wanted_full(car: &str, track: &str, layout: &str) -> String {
    let mut wanted: Vec<String> = content::files_of_drive(Path::new(ROOT), car, track, layout).into_iter().chain(content::files_of_picture(Path::new(ROOT), car, track, layout)).map(|path| relative(&path)).filter(|path| !fs_has(path)).collect();
    wanted.extend(files().take_wanted().iter().map(|path| relative(Path::new(path))).filter(|path| !fs_has(path) && ["content/", "system/"].iter().any(|prefix| path.to_ascii_lowercase().starts_with(prefix))));
    wanted.sort();
    wanted.dedup();
    wanted.join("\n")
}

/// Gives the memory of the big model files back once a drive is loaded. The car's collider
/// stays: it is a few kilobytes, and a new car (N) reads it again.
#[wasm_bindgen]
pub fn fs_forget_models() {
    for path in files().paths() {
        let lower = path.to_ascii_lowercase();
        if lower.ends_with(".kn5") && !lower.ends_with("/collider.kn5") {
            files().forget(&path);
        }
    }
}

/// The next Full drive ([`Game::create`] and the others) is Full mode's proof
/// ([`crate::full::fixed_frame`]): the drive as it starts, drawn `frames` times 1/60 s apart,
/// that stays on the screen ([`Game::full_proof`]). 0: drives as usual again. `gui`: AC's GUI
/// on in it, with this `--gui-do` script run first (none: the GUI off, as before Task 40).
#[wasm_bindgen]
pub fn full_proof_next(frames: u32, gui: Option<String>) {
    *full_proof_frames().lock().unwrap() = (frames > 0).then_some((frames, gui));
}

/// The next drive's proof: its frames and its GUI script.
type ProofNext = Option<(u32, Option<String>)>;

fn full_proof_frames() -> &'static Mutex<ProofNext> {
    static FRAMES: Mutex<ProofNext> = Mutex::new(None);
    &FRAMES
}

/// The Controls panel's settings and where they came from; `None`: the built-in layout.
fn panel() -> &'static Mutex<Option<(ControlsIni, String)>> {
    static PANEL: OnceLock<Mutex<Option<(ControlsIni, String)>>> = OnceLock::new();
    PANEL.get_or_init(|| Mutex::new(None))
}

const BUILT_IN: &str = "the built-in layout";

fn panel_now() -> (ControlsIni, String) {
    panel().lock().unwrap().clone().unwrap_or_else(|| (controls::defaults(), BUILT_IN.to_string()))
}

/// Keeps the settings; ones that are the built-in layout's again are kept as "none".
fn panel_keep(ini: ControlsIni, origin: &str) -> String {
    let json = controls::to_json(&ini, origin);
    *panel().lock().unwrap() = (ini != controls::defaults()).then(|| (ini, origin.to_string()));
    json
}

/// The Controls panel as JSON (`crate::controls::to_json`): every value AC's pad and keyboard
/// classes read, with its range, its value now and the built-in one.
#[wasm_bindgen]
pub fn controls_json() -> String {
    let (ini, origin) = panel_now();
    controls::to_json(&ini, &origin)
}

/// The settings as the text of a `controls.ini`, for the page to keep; empty for the
/// built-in layout (nothing to keep).
#[wasm_bindgen]
pub fn controls_text() -> String {
    panel().lock().unwrap().as_ref().map(|(ini, _)| ini.to_text()).unwrap_or_default()
}

/// Takes a whole `controls.ini` (the player's own file, or what the page kept), read by the
/// desktop's parser. Returns the panel's JSON. A running [`Game`] takes the settings with
/// [`Game::controls_changed`].
#[wasm_bindgen]
pub fn controls_load(bytes: &[u8], origin: &str) -> Result<String, JsValue> {
    let ini = controls::from_file(bytes)?;
    Ok(panel_keep(ini, origin))
}

/// Changes one value of the panel. Returns the panel's JSON.
#[wasm_bindgen]
pub fn controls_set(section: &str, key: &str, value: &str) -> Result<String, JsValue> {
    let (mut ini, origin) = panel_now();
    controls::set(&mut ini, section, key, value)?;
    let origin = if origin.ends_with(", changed here") { origin } else { format!("{origin}, changed here") };
    Ok(panel_keep(ini, &origin))
}

/// Back to the built-in layout. Returns the panel's JSON.
#[wasm_bindgen]
pub fn controls_reset() -> String {
    panel_keep(controls::defaults(), BUILT_IN)
}

/// One drive: the simulation and its picture.
#[wasm_bindgen]
pub struct Game {
    session: Session,
    gpu: Gpu,
    last_ms: Option<f64>,
    view: CarView,
    notes: Vec<String>,
    /// Frames, steps and milliseconds since the page last asked.
    frames: u32,
    steps: u32,
    work_ms: f64,
    /// The same milliseconds split: physics, the picture's draw calls, sound, encode and submit.
    split_ms: [f64; 4],
    /// Submit to the GPU's "done" in milliseconds, summed, and how many frames.
    gpu_wait: Arc<Mutex<(f64, u32)>>,
    dropped_seconds: f64,
    drawn: crate::gpu::DrawStats,
    /// Full mode: AC's own renderer draws the picture (the debug view's models are not loaded).
    full: Option<Box<AcRenderer>>,
    /// Full mode's fixed frame is on the screen, and this its proof ([`Game::full_proof`]): the
    /// frame loop only shows it again.
    proof: Option<String>,
    /// Full mode could not start for want of these files (paths in the game's folder).
    missing: Vec<String>,
    /// Online: the model on the card of every other player's car (the session's order).
    remote_models: Vec<Option<usize>>,
    /// Online: the WebSocket's end in here.
    link: Option<std::rc::Rc<crate::net::Link>>,
    /// Full mode: AC's GUI's pause, TAB and the setup editor's car between frames.
    gui: crate::full::GuiLoop,
    /// Full mode with AC's GUI: the graphics page's render scale (the 3D picture's share of the
    /// canvas; the GUI keeps the canvas's size)
    render_scale: f32,
    /// AC's sound (FMOD Studio 2.03 HTML5 from the pack, see `web/sound.js`), when it started.
    sound: Option<GameAudio>,
    /// Online, the live drive: how many of the other cars get full work, and the work of the
    /// frame before, ms.
    budget: crate::budget::Budget,
    last_work_ms: f64,
}

/// AC's sound for the session's cars and track, as the desktop's `start_audio`: `None` (and a
/// note) when the pack has no FMOD or the sound did not start.
fn start_sound(session: &mut Session, notes: &mut Vec<String>) -> Option<GameAudio> {
    // sound.js puts the bridge up once FMOD from the pack has loaded
    if js_sys::Reflect::get(&js_sys::global(), &"rustyacSound".into()).map_or(true, |v| v.is_undefined()) {
        notes.push("sound: none (FMOD is not in the pack, or the page has not loaded it)".to_string());
        return None;
    }
    let feed = Arc::new(Mutex::new(rustyac_game::audio::Feed::default()));
    let tape = SOUND_TAPE.with(|t| t.get());
    // (a drive that keeps a sound tape is a proof: it does all the game does)
    let options = rustyac_game::audio::AudioOptions { tape, log: tape.then(|| PathBuf::from("kept")), live_page: !tape, ..Default::default() };
    let sound = GameAudio::start_for(&options, Arc::clone(&feed), &session.sim.car_info(), &session.sim.opponent_infos());
    notes.push(if sound.is_some() { "sound: AC's own, through FMOD Studio 2.03 (HTML5)".to_string() } else { "sound: none (no FMOD in the pack, or it did not start: see the console)".to_string() });
    session.sound = sound.is_some().then_some(feed);
    sound
}

pub(crate) fn now_ms() -> f64 {
    web_sys::window().and_then(|w| w.performance()).map_or(0.0, |p| p.now())
}

#[wasm_bindgen]
impl Game {
    /// Builds the car on the track and the picture on the canvas. The files have to be
    /// here ([`files_wanted`] empty). `spawn`: `pit`, `hotlap` or `start`. `backend`:
    /// `webgl` forces WebGL2. `texture_size`: 0 = what suits the device. `samples`: 4 or 1.
    #[allow(clippy::too_many_arguments)]
    pub async fn create(canvas: web_sys::HtmlCanvasElement, car: String, track: String, layout: String, spawn: String, auto_shifter: bool, backend: String, texture_size: u32, samples: u32) -> Result<Game, JsValue> {
        let gpu = Gpu::new(canvas, backend == "webgl", samples, backend == "full").await?;
        let sessions = SESSIONS.with(|s| s.borrow_mut().take());
        let session = Session::with_sessions(&car, &track, &layout, auto_shifter, &spawn, sessions.as_deref())?;
        Ok(Game::finish(gpu, session, texture_size, None))
    }

    /// Task 37b: the drive AC's launcher asked for: `race_ini` and `assists_ini` are the
    /// player's `cfg/race.ini` and `cfg/assists.ini` as the launcher wrote them; the car and
    /// the track are race.ini's (their files have to be here). `seed`: the game's `rand()`
    /// seed (the page gives the clock's milliseconds, as the game takes them).
    #[allow(clippy::too_many_arguments)]
    pub async fn create_race(canvas: web_sys::HtmlCanvasElement, race_ini: String, assists_ini: Option<String>, seed: u32, backend: String, texture_size: u32, samples: u32) -> Result<Game, JsValue> {
        let gpu = Gpu::new(canvas, backend == "webgl", samples, backend == "full").await?;
        // Sim::Sim 0x140192070: a keyboard driver (controls.ini INPUT_METHOD) gets the mouse pit menu
        let keyboard = backend == "full" && rustyac_game::input::bindings::Bindings::from_ini(&panel_now().0, String::new()).input_method == "KEYBOARD";
        let session = Session::from_race(&race_ini, assists_ini.as_deref(), seed, keyboard)?;
        Ok(Game::finish(gpu, session, texture_size, None))
    }

    /// The drive of [`Game::create_race`] as `key=value` lines (car, skin, track, layout,
    /// spawn, session_type, sessions); empty for another drive.
    pub fn drive(&self) -> String {
        self.session.drive.clone()
    }

    /// The end of a drive with a session list: the referee's `race_out.json` (what the game
    /// writes to `out/` when it closes, and AC's launcher shows on its results page), or
    /// nothing without a referee.
    pub fn finish_race(&mut self) -> Option<Vec<u8>> {
        self.session.sim.finish_referee().map(|(json, _, _)| json).or_else(|| self.session.sim.online.as_mut().and_then(|online| online.finish()))
    }

    /// The same on a server: `join` is a join that is done ([`crate::net::NetJoin`]); the
    /// car, the track and the other cars are the server's. The files have to be here
    /// (`NetJoin::status` lists what the server runs; [`files_wanted`] per car).
    /// `other_car_distance`: how far other cars are drawn with their model, metres (0: the
    /// default).
    #[allow(clippy::too_many_arguments)]
    pub async fn create_online(canvas: web_sys::HtmlCanvasElement, join: crate::net::NetJoin, spawn: String, auto_shifter: bool, backend: String, texture_size: u32, samples: u32, other_car_distance: f32) -> Result<Game, JsValue> {
        let mut gpu = Gpu::new(canvas, backend == "webgl", samples, backend == "full").await?;
        if other_car_distance > 0.0 {
            gpu.other_cars.model_m = other_car_distance;
        }
        // a device that has to unpack its textures is a small one: fewer car models at once
        if !gpu.compressed_textures {
            gpu.other_cars.models = 3;
            gpu.other_cars.model_m = gpu.other_cars.model_m.min(80.0);
        }
        let (online, link) = join.finish(Path::new(ROOT))?;
        let session = Session::new_online(online, auto_shifter, &spawn)?;
        Ok(Game::finish(gpu, session, texture_size, Some(link)))
    }

    fn finish(mut gpu: Gpu, mut session: Session, texture_size: u32, link: Option<std::rc::Rc<crate::net::Link>>) -> Game {
        // the Controls panel's settings, when they are not the built-in layout's
        if let Some((ini, origin)) = panel().lock().unwrap().as_ref() {
            session.set_controls(ini, origin);
        }
        let mut notes = vec![format!("picture: {}{}", gpu.backend, if gpu.compressed_textures { "" } else { ", no compressed textures (they are unpacked, at half the size)" })];
        // (without the loader's timing line: a browser's wasm has no clock of its own)
        notes.extend(session.race_notes.iter().cloned());
        notes.push(session.sim.track_summary.lines().filter(|line| !line.starts_with("loaded in")).collect::<Vec<_>>().join("\n"));
        let (width, height) = gpu.size();
        let mut proof = None;
        let proof_frames = full_proof_frames().lock().unwrap().clone();
        // AC's GUI reads the player's cfg (the language, gameplay.ini) where the page keeps it, and
        // writes its forms into a folder of rustyAC's own (the page's memory)
        if gpu.full {
            rustyac_content::install::set_documents(Some(PathBuf::from(mounted("docs"))));
        }
        // Task 46: the camera files of the page's Documents (Full mode) and the game's folder
        let shake_mul = session.remote_shapes.last().unwrap_or(&session.shape).shake_mul;
        session.camera.load_settings(None, shake_mul);
        session.shape.read_documents_fov();
        session.remote_shapes.iter_mut().for_each(rustyac_game::render::scene::CarShape::read_documents_fov);
        let gui_setup = || crate::full::gui_setup(Path::new(ROOT), &PathBuf::from(mounted("rustyac/cfg")), &session);
        // the graphics page's video.ini, which the page puts here before a drive
        let video = PathBuf::from(mounted(VIDEO_INI));
        let video = vfs::is_file(&video).then_some(video.as_path());
        let made = match (gpu.full, proof_frames) {
            (false, _) => None,
            (true, None) => {
                let gui = Some(gui_setup());
                Some(crate::full::renderer(Path::new(ROOT), width, height, &session, false, false, video, gui, &mut notes))
            }
            (true, Some((frames, script))) => {
                let gui = script.as_deref().map(|script| (gui_setup(), script));
                Some(crate::full::fixed_frame(Path::new(ROOT), &mut session, width, height, frames, false, video, gui, &mut notes).map(|(renderer, log)| {
                    proof = Some(format!("{width} {height}\n{log}"));
                    renderer
                }))
            }
        };
        let full = match made {
            Some(Ok(renderer)) => Some(renderer),
            Some(Err(why)) => {
                notes.push(format!("Full mode could not start, the debug view draws instead: {why}"));
                None
            }
            None => None,
        };
        if full.is_some() {
            notes[0] = format!("picture: Full mode, AC's own renderer on {}", gpu.backend);
        }
        // nobody could click the mouse pit menu without AC's GUI: the quick menu then
        if full.as_ref().and_then(|full| full.gui.as_ref()).is_none() {
            if let Some(pit) = session.sim.referee.as_mut().and_then(|referee| referee.pit.as_mut()) {
                pit.mouse = None;
            }
        }
        // Task 42b: a session that begins in the ESC menu shows AC's start camera until "Drive";
        // without AC's GUI nobody could press "Drive", so it is pressed here (as rustyac.exe)
        let mut gui = crate::full::GuiLoop::default();
        if full.is_some() {
            let setup = &session.sim.setup;
            gui.track_cameras = rustyac_game::render::track_camera::of_track(&Path::new(ROOT).join("content/tracks").join(&setup.track), &setup.layout).unwrap_or_default();
            gui.random_camera = Some(rustyac_game::render::track_camera::RandomCamera::of_install(&mut session.camera.cockpit.rand));
            session.camera.track_sets = gui.track_cameras.sets.len();
            // Task 46b: F5's camera and F7's cinematic one, from the page's Documents and the game's folder
            let (f5, cinematic) = rustyac_game::render::onboard_free::load(None, Some(&session.sim.car_info().data_path));
            (gui.onboard_free, gui.cinematic) = (Some(f5), cinematic);
        }
        if session.sim.setup.esc_start {
            if full.as_ref().and_then(|full| full.gui.as_ref()).is_some_and(|gui| gui.has_esc_menu()) {
                use rustyac_game::render::scene::StartCamera;
                let setup = &session.sim.setup;
                gui.start_camera = Some(StartCamera::new(StartCamera::crew_side(&Path::new(ROOT).join("content/tracks").join(&setup.track), &setup.layout)));
            } else {
                session.request(rustyac_game::input_file::event::PITS_DRIVE);
            }
        }
        // Sim::Sim: setIntroMode(false) unless the session begins in the ESC menu
        if let Some(f5) = gui.onboard_free.as_mut() {
            f5.esc_mode = gui.start_camera.is_some();
        }
        // (what the renderer asked for and did not find: the page fetches it and starts again)
        // (and what it drew without: a texture of the skin, a font)
        let missing: Vec<String> = if gpu.full { files().take_wanted().iter().map(|path| relative(Path::new(path))).filter(|path| !fs_has(path)).collect() } else { Vec::new() };
        if full.is_some() {
            let view = session.view();
            let sound = start_sound(&mut session, &mut notes);
            return Game { session, gpu, last_ms: None, view, notes, frames: 0, steps: 0, work_ms: 0.0, split_ms: [0.0; 4], gpu_wait: Default::default(), dropped_seconds: 0.0, drawn: Default::default(), full, proof, missing, remote_models: Vec::new(), link, gui, render_scale: 1.0, sound, budget: Default::default(), last_work_ms: 0.0 };
        }
        let setup = &session.sim.setup;
        let (car_model, track_models) = content::model_files(Path::new(ROOT), &setup.car, &setup.track, &setup.layout);
        let options = gpu.model_options(texture_size);
        // a model that cannot be drawn is a line for the page, not the end of the drive
        match gpu.load_track(&track_models, &options) {
            Ok(summary) => notes.push(summary),
            Err(why) => notes.push(format!("the track's models are not drawn: {why}")),
        }
        match &car_model {
            Some(file) => match gpu.load_car(file, &options) {
                Ok(summary) => notes.push(summary),
                Err(why) => notes.push(format!("the car's model is not drawn (boxes instead): {why}")),
            },
            None => notes.push("the car has no model file here: boxes instead".to_string()),
        }
        // the other cars (race.ini's AI cars, then the other players'): one model per kind of
        // car (the driver's own kind is on the card already), with smaller textures: they are
        // seen from outside and afar
        let mut remote_models = Vec::new();
        let infos = session.sim.opponent_infos();
        if !infos.is_empty() {
            let mut loaded: Vec<(PathBuf, Option<usize>)> = car_model.iter().map(|file| (file.clone(), gpu.car_model())).collect();
            // (one budget for all of them: a server with ten kinds of car must not take ten
            // times the memory)
            let mut kinds: Vec<&str> = infos.iter().map(|info| info.name.as_str()).filter(|name| *name != setup.car).collect();
            kinds.sort_unstable();
            kinds.dedup();
            let other_options = crate::model::ModelOptions { texture_size: options.texture_size.min(512), texture_budget_mb: (192 / kinds.len().max(1) as u32).clamp(16, 96), ..options };
            for info in &infos {
                let model = match rustyac_game::sim::find_car_model(&info.name, &info.data_path) {
                    Some(file) => match loaded.iter().find(|(known, _)| *known == file) {
                        Some((_, model)) => *model,
                        None => {
                            let model = match gpu.load_car_model(&file, &other_options) {
                                Ok((model, summary)) => {
                                    notes.push(format!("{}: another {summary}", info.name));
                                    Some(model)
                                }
                                Err(why) => {
                                    notes.push(format!("the model of {} is not drawn (boxes instead): {why}", info.name));
                                    None
                                }
                            };
                            loaded.push((file, model));
                            model
                        }
                    },
                    None => None,
                };
                remote_models.push(model);
            }
            let limits = gpu.other_cars;
            notes.push(format!("other cars: {} ({} AI, {} on the server); drawn with their model up to {:.0} m ({} at once), as boxes up to {:.0} m", remote_models.len(), session.sim.opponents.len(), remote_models.len() - session.sim.opponents.len(), limits.model_m, limits.models, limits.box_m));
        }
        if let Some(wanted) = Some(files().take_wanted()).filter(|w| !w.is_empty()) {
            notes.push(format!("files that were asked for and are not here: {}", wanted.join(", ")));
        }
        let view = session.view();
        let sound = start_sound(&mut session, &mut notes);
        Game { session, gpu, last_ms: None, view, notes, frames: 0, steps: 0, work_ms: 0.0, split_ms: [0.0; 4], gpu_wait: Default::default(), dropped_seconds: 0.0, drawn: Default::default(), full: None, proof: None, missing, remote_models, link, gui, render_scale: 1.0, sound, budget: Default::default(), last_work_ms: 0.0 }
    }

    /// Full mode did not start for want of these files, one per line: fetch them and make the
    /// game again.
    pub fn files_missing(&self) -> String {
        self.missing.join("\n")
    }

    /// What loading found, one line each.
    pub fn notes(&self) -> String {
        self.notes.join("\n")
    }

    /// One frame: `now` is `requestAnimationFrame`'s time stamp, milliseconds.
    pub fn frame(&mut self, now: f64) -> Result<(), JsValue> {
        if let (Some(_), Some(full)) = (&self.proof, &mut self.full) {
            return Ok(self.gpu.present_full(|target, format| full.present_to(target, format))?);
        }
        let seconds = self.last_ms.map_or(0.0, |last| (now - last) / 1000.0);
        self.last_ms = Some(now);
        let started = now_ms();
        // the frame budget for the other cars (the live drive only: a tape's does all the game does)
        if let (true, Some(online)) = (self.session.live(), &mut self.session.sim.online) {
            let me = self.view.body[3];
            self.budget.frame(self.last_work_ms, seconds, &mut online.net.cars, [me[0], me[1], me[2]]);
        }
        // (the pause menu's pause: no physics steps, the picture and the GUI go on)
        let stats = if self.gui.paused { Default::default() } else { self.session.advance(seconds)? };
        if !self.gui.paused {
            self.session.drawn_frame(seconds);
        }
        let physics_done = now_ms();
        self.view = self.session.view();
        let camera = self.session.camera_frame(&self.view, seconds);
        let remote = self.session.remote_views();
        let others: Vec<OtherCar> = remote.iter().zip(&self.session.remote_shapes).zip(&self.remote_models).map(|((view, shape), model)| OtherCar { view, shape, model: *model }).collect();
        match &mut self.full {
            Some(full) => {
                let hud = crate::full::hud_info(&self.session, self.gui.paused);
                // the pit crew's wheel guns and the Audio app, as rustyac.exe's window loop
                // (the page's camera is always on the player's car)
                let guns = full.crew_guns_wanted();
                if let Some(sound) = &mut self.sound {
                    for (wheel, screw) in guns.iter().enumerate().filter_map(|(wheel, wanted)| wanted.map(|screw| (wheel, screw))) {
                        full.crew.playing[wheel][screw as usize] = sound.crew_is_playing(wheel, screw);
                    }
                }
                crate::full::draw(full, &mut self.session, &self.view, seconds as f32, &hud, &mut self.gui);
                let calls = std::mem::take(&mut full.crew.sound);
                // the crew's camera: F5 turned on the car, held still, and back at the stop's end
                for asked in std::mem::take(&mut full.crew.camera) {
                    use rustyac_game::render::ac::CrewCamera;
                    match asked {
                        CrewCamera::SetMode(mode) => self.gui.set_mode(&mut self.session, mode),
                        CrewCamera::ForceThetaPhi(theta, phi, radius) => self.gui.onboard_free.iter_mut().for_each(|f5| f5.force_theta_phi(theta, phi, radius)),
                        CrewCamera::Lock(locked) => self.gui.onboard_free.iter_mut().for_each(|f5| f5.locked = locked),
                    }
                }
                full.crew.camera_mode = if self.gui.free_camera.is_some() { 6 } else { self.session.camera.manager_mode() };
                if let Some(sound) = &mut self.sound {
                    use rustyac_game::render::ac::CrewSound;
                    for call in calls {
                        match call {
                            CrewSound::Start { wheel, screw, matrix } => sound.crew_start(wheel, screw, &matrix.m),
                            CrewSound::Stop { wheel, screw } => sound.crew_stop(wheel, screw),
                        }
                    }
                    if let Some(gui) = full.gui.as_mut() {
                        gui.apps.sound = sound.app_sound();
                        for action in std::mem::take(&mut gui.apps.sound_actions) {
                            sound.app_action(&action);
                        }
                    }
                    sound.set_picture_backfires(&full.backfires_triggered());
                }
                // the Triple screen app's screens, into the camera
                for action in full.gui.as_mut().map(|gui| std::mem::take(&mut gui.apps.vr_actions)).unwrap_or_default() {
                    full.open_vr_action(&action);
                }
                self.gui.exchange(full, &mut self.session);
            }
            None => self.drawn = self.gpu.draw(&self.view, &self.session.shape, &camera, &others)?,
        }
        let draw_done = now_ms();
        // Game::renderAudio: after the cameras and the picture, before it is shown
        if let Some(sound) = &mut self.sound {
            sound.frame(&self.session.camera, &camera.matrix, seconds, self.gui.paused);
        }
        let sound_done = now_ms();
        if let Some(full) = &mut self.full {
            self.gpu.present_full(|target, format| full.present_to(target, format))?;
        }
        let submitted = now_ms();
        let wait = Arc::clone(&self.gpu_wait);
        self.gpu.after_submitted(move || {
            let mut w = wait.lock().unwrap();
            *w = (w.0 + now_ms() - submitted, w.1 + 1);
        });
        for (sum, ms) in self.split_ms.iter_mut().zip([physics_done - started, draw_done - physics_done, sound_done - draw_done, submitted - sound_done]) {
            *sum += ms;
        }
        self.frames += 1;
        self.steps += stats.steps;
        self.dropped_seconds += stats.dropped_seconds;
        self.last_work_ms = now_ms() - started;
        self.work_ms += self.last_work_ms;
        Ok(())
    }

    /// Full mode's proof after [`full_proof_next`]: "width height", then the kgl call log of
    /// the fixed frame on the screen. `None`: this drive was not one.
    pub fn full_proof(&self) -> Option<String> {
        self.proof.clone()
    }

    /// Runs physics steps without drawing or waiting (a check: the same number of steps
    /// gives the same state on every machine).
    pub fn run_steps(&mut self, steps: u32) -> Result<(), JsValue> {
        for _ in 0..steps {
            self.session.advance(rustyac_game::sim::DT as f64 * 1.000_001)?;
        }
        self.view = self.session.view();
        Ok(())
    }

    /// Task 38's frame-rate check: the frame loop plays a recorded drive of this race.ini
    /// (a `.ryin`'s bytes) from the session's first step and stops at its end.
    pub fn play_tape(&mut self, race_ini: &str, assists_ini: Option<String>, seed: u32, tape: &[u8]) -> Result<(), JsError> {
        self.session.play_tape(race_ini, assists_ini.as_deref(), seed, tape).map_err(|e| JsError::new(&e))?;
        self.view = self.session.view();
        Ok(())
    }

    /// The same check without a tape (the page opened with ?autodrive=1): the frame loop stops
    /// when the session reaches `step`.
    pub fn stop_at_step(&mut self, step: u32) {
        self.session.stop_at = Some(step as u64);
        self.session.chain = crate::session::CHAIN_START;
    }

    /// Where the check is, as JSON: the session's step, whether the loop stopped there, the
    /// state hash of every car chained over every step since the stop was set, and the
    /// player's car's state hash now.
    pub fn check_state(&self) -> String {
        format!("{{\"step\":{},\"stopped\":{},\"chain\":\"{:016x}\",\"car\":\"{}\"}}", self.session.sim.steps, self.session.stopped(), self.session.chain, self.state_hash())
    }

    /// The car's whole state as one number (FNV-1a 64 of `save_state`), hex.
    pub fn state_hash(&self) -> String {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for word in self.session.sim.car.car.save_state() {
            for byte in word.to_le_bytes() {
                hash = (hash ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        format!("{hash:016x}")
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.gpu.resize(width, height);
        self.resize_full();
    }

    /// Full mode with AC's GUI: the 3D picture at this share of the canvas (0.5 to 1), the GUI
    /// at the canvas's size. (Without the GUI the page makes the canvas itself smaller.)
    /// Online: how many of the other cars get full work (the step, the model, the sound), the
    /// nearest first and every one within 150 m: 0 the page chooses by its frame time, a count,
    /// or 4294967295 for all (docs/platform_differences.md). The others are left out as cars
    /// past the page's draw distance.
    pub fn set_cars_shown(&mut self, shown: u32) {
        self.budget.setting = shown;
    }

    pub fn set_render_scale(&mut self, scale: f32) {
        let scale = scale.clamp(0.5, 1.0);
        if scale != self.render_scale {
            self.render_scale = scale;
            self.resize_full();
        }
    }

    fn resize_full(&mut self) {
        let Some(full) = &mut self.full else { return };
        let window = self.gpu.size();
        let size = match full.gui.is_some() && self.render_scale < 1.0 {
            true => ((window.0 as f32 * self.render_scale).round().max(16.0) as u32, (window.1 as f32 * self.render_scale).round().max(16.0) as u32),
            false => window,
        };
        if full.size() != size {
            if let Err(why) = full.resize(size.0, size.1) {
                web_sys::console::warn_1(&format!("Full mode: the new size failed: {why}").into());
            }
        }
        full.gui_size = (size != window).then_some((window.0 as i32, window.1 as i32));
    }

    /// A key went down or up: a Windows virtual-key code.
    pub fn key(&mut self, code: i32, down: bool) {
        let mut input = self.session.input.lock().unwrap();
        if down {
            input.keys.insert(code);
        } else {
            input.keys.remove(&code);
        }
    }

    /// The page lost the keyboard: nothing is held.
    pub fn release_keys(&mut self) {
        self.session.input.lock().unwrap().keys.clear();
        self.gui.tab_held = false;
    }

    /// Full mode draws AC's GUI: the page sends it the mouse and the keys below.
    pub fn has_gui(&self) -> bool {
        self.full.as_ref().is_some_and(|full| full.gui.is_some())
    }

    /// A key went down for AC's GUI (a Windows virtual-key code; `ctrl`: controls.ini's command
    /// modifier is held). True: it was one of the GUI's own (Home, TAB, ESC, Ctrl+H …), the page
    /// does nothing more with it.
    pub fn gui_key(&mut self, code: u32, ctrl: bool, shift: bool) -> bool {
        match &mut self.full {
            Some(full) => self.gui.key(full, &mut self.session, code, ctrl, shift),
            None => false,
        }
    }

    /// The ESC menu's Exit or the console's `exit` was chosen since the last call: the page
    /// leaves the drive.
    pub fn gui_exit(&mut self) -> bool {
        std::mem::take(&mut self.gui.exit)
    }

    /// A test hook (`?guido=`): rustyac.exe's `--gui-do` script on AC's GUI (apps opened for
    /// the frame-rate runs, for one).
    pub fn gui_script(&mut self, script: &str) -> Result<(), String> {
        match self.full.as_mut().and_then(|full| full.gui.as_mut()) {
            Some(gui) => gui.script(script),
            None => Err("no GUI (Full mode only)".to_string()),
        }
    }

    /// A key went up for AC's GUI (TAB's table goes).
    pub fn gui_key_up(&mut self, code: u32) {
        if code == 0x09 {
            self.gui.tab_held = false;
        }
    }

    /// A character typed (a UTF-16 unit, as WM_CHAR gives it): the console's line, the chat.
    pub fn gui_char(&mut self, unit: u16) {
        if let Some(gui) = self.full.as_mut().and_then(|full| full.gui.as_mut()) {
            gui.key_char(unit as u32);
        }
    }

    /// The mouse over the picture, in its pixels: `action` 0 move, 1 down, 2 up (`button` 0 left,
    /// 1 right, 2 middle), 3 the wheel (`delta` in notches, up positive).
    pub fn gui_mouse(&mut self, x: i32, y: i32, action: u32, button: u32, delta: f32) {
        // (the free camera's right button: AC's 1; F5's left and middle ones)
        let right = match (action, button) {
            (1, 1) => true,
            (2, 1) => false,
            _ => self.gui.mouse.2,
        };
        self.gui.mouse = (x, y, right);
        match (action, button) {
            (1 | 2, 0) => self.gui.buttons[0] = action == 1,
            (1 | 2, 2) => self.gui.buttons[1] = action == 1,
            // CameraOnBoardFree's wheel handler (a notch is 120)
            (3, _) => self.gui.onboard_free.iter_mut().for_each(|f5| f5.wheel((delta * 120.0) as i32)),
            _ => {}
        }
        if let Some(gui) = self.full.as_mut().and_then(|full| full.gui.as_mut()) {
            match action {
                0 => gui.mouse_move(x, y),
                1 => gui.mouse_down(x, y, button as i32),
                2 => gui.mouse_up(x, y, button as i32),
                _ => gui.mouse_wheel(x, y, delta),
            }
        }
    }

    /// The pad as XInput would give it: its buttons as `wButtons` bits, the triggers 0..255,
    /// the sticks -32768..32767 (up and right positive).
    #[allow(clippy::too_many_arguments)]
    pub fn pad(&mut self, connected: bool, buttons: u16, left_trigger: u8, right_trigger: u8, lx: i16, ly: i16, rx: i16, ry: i16) {
        self.session.input.lock().unwrap().pad = connected.then_some(PadState { buttons, left_trigger, right_trigger, thumb_lx: lx, thumb_ly: ly, thumb_rx: rx, thumb_ry: ry });
    }

    /// The pad's two motors, 0..1 (low frequency, high frequency).
    pub fn rumble(&self) -> Vec<f32> {
        let input = self.session.input.lock().unwrap();
        if input.pad.is_some() && self.view.device == DEVICE_PAD {
            input.rumble.to_vec()
        } else {
            vec![0.0, 0.0]
        }
    }

    /// One-off commands: bit 0 back to the pits (R), bit 8 back onto the track where the
    /// car is (Shift+R), bit 1 a new car (N), bit 6 the automatic gearbox on / off (G),
    /// bits 2 / 3 the traction control one level up / down (T, Shift+T), bits 4 / 5 the
    /// ABS (Y, Shift+Y). They run before the next physics step, as on the desktop.
    pub fn request(&mut self, events: u32) {
        self.session.request(events);
    }

    /// Clicks of the cockpit's brake-bias control: positive forward (]), negative rearward ([).
    pub fn bias(&mut self, clicks: i32) {
        self.session.request_bias(clicks);
    }

    /// F1: the next view (chase, chase 2, bonnet, bumper, dash, cockpit).
    pub fn next_camera(&mut self) {
        // (F1 from AC's start camera: back to the driving view, as rustyac.exe)
        rustyac_game::render::onboard_free::f1(&mut self.session.camera, &mut self.gui.start_camera, &mut self.gui.free_camera);
    }

    /// F6: the car's own cameras (`cameras.ini`), as rustyac.exe's camera_f6.
    pub fn car_camera(&mut self) {
        rustyac_game::render::onboard_free::f6(&mut self.session.camera, &mut self.gui.start_camera, &mut self.gui.free_camera, self.session.shape.car_cameras.len());
    }

    /// Task 42c, Full mode: F7, AC's free camera (`setMode(eFree)`), where the last frame's
    /// camera was; the arrows move it, the right mouse button turns it. False: not Full mode, or
    /// the game's `assetto_corsa.ini` does not allow it (the page's F7 then skips the session).
    pub fn free_camera(&mut self) -> bool {
        if self.full.is_none() || !crate::full::free_camera_allowed(Path::new(ROOT)) {
            return false;
        }
        // (setMode(eFree): the random camera ends; the cinematic camera when video_editing.ini has it)
        self.gui.set_mode(&mut self.session, 6);
        true
    }

    /// Task 46c, Full mode: the F5 camera, F7's free or cinematic camera shows. Their keys (the
    /// look, the moves, the fov, Backspace, Delete, Insert) are then the game's, as the desktop's
    /// GetAsyncKeyState reads them.
    pub fn camera_keys(&self) -> bool {
        self.full.is_some() && (self.session.camera.shown == Some(5) || self.session.camera.shown == Some(6) || self.gui.free_camera.is_some())
    }

    /// Task 46c, Full mode: F5's keyboard way (`SPHERICAL_COORDS=0`) or F7's cinematic camera
    /// shows: their left-button look takes the pointer.
    pub fn look_camera_on(&self) -> bool {
        self.look_camera().is_some()
    }

    fn look_camera(&self) -> Option<&rustyac_game::render::onboard_free::CinematicCamera> {
        match (self.full.is_some(), self.session.camera.shown, &self.gui.onboard_free, &self.gui.cinematic) {
            (true, Some(5), Some(f5), _) if !f5.spherical => Some(&f5.cinematic),
            (true, Some(6), _, Some(c)) => Some(c),
            _ => None,
        }
    }

    /// Task 46, Full mode: F3, the track's TV cameras (through the camera's fade; again: their
    /// next set), as rustyac.exe.
    pub fn track_camera(&mut self) {
        if self.full.is_none() {
            return;
        }
        let world: Vec<CarView> = std::iter::once(self.view).chain(self.session.remote_views()).collect();
        self.gui.focus.get_or_insert_with(|| rustyac_game::focus::Focus::new(0)).command(rustyac_game::focus::FocusCommand::TrackCamera, &world, &[]);
    }

    /// Task 46b, Full mode: F5, the on-board free camera (through the camera's fade; not again
    /// while it shows), as rustyac.exe.
    pub fn onboard_camera(&mut self) {
        if self.full.is_none() || self.session.camera.shown == Some(5) {
            return;
        }
        let world: Vec<CarView> = std::iter::once(self.view).chain(self.session.remote_views()).collect();
        self.gui.focus.get_or_insert_with(|| rustyac_game::focus::Focus::new(0)).command(rustyac_game::focus::FocusCommand::OnboardFreeCamera, &world, &[]);
    }

    /// Task 46, Full mode: F2, the random camera (from the track's cameras, through the same
    /// fade), as rustyac.exe.
    pub fn random_camera(&mut self) {
        if self.full.is_none() {
            return;
        }
        let world: Vec<CarView> = std::iter::once(self.view).chain(self.session.remote_views()).collect();
        self.gui.focus.get_or_insert_with(|| rustyac_game::focus::Focus::new(0)).command(rustyac_game::focus::FocusCommand::RandomCamera, &world, &[]);
    }

    /// Task 42c, Full mode: F4, back to the player's car (`Sim::onKeyDown`: only with two cars
    /// or more, through the camera's fade). The page's focus never leaves it, so only the fade
    /// shows.
    pub fn player_car(&mut self) {
        if self.full.is_none() {
            return;
        }
        let world: Vec<CarView> = std::iter::once(self.view).chain(self.session.remote_views()).collect();
        self.gui.focus.get_or_insert_with(|| rustyac_game::focus::Focus::new(0)).command(rustyac_game::focus::FocusCommand::Player, &world, &[]);
    }

    /// F11: AC's virtual mirror (Full mode, a `video.ini` with mirrors); false: there is none.
    pub fn virtual_mirror(&mut self) -> bool {
        self.full.as_mut().and_then(|full| full.toggle_virtual_mirror(false)).is_some()
    }

    pub fn set_autodrive(&mut self, on: bool) {
        self.session.input.lock().unwrap().autodrive = on;
    }

    /// Task 47d: the files every app writes when the game shuts down (`GameScreen::shutdown`:
    /// telemetry_user.ini, triple_screen.ini, the post-processing filter, the chat export, ...),
    /// at the paths the desktop writes them under rustyAC's own folder (`rustyac/cfg/x.ini`), as
    /// [path, bytes] pairs; the page keeps them in its Documents. Once: the apps are shut down.
    pub fn shutdown_files(&mut self) -> js_sys::Array {
        let files = js_sys::Array::new();
        let Some(gui) = self.full.as_mut().and_then(|full| full.gui.as_mut()) else { return files };
        for (path, bytes) in crate::full::shutdown_files(gui) {
            files.push(&js_sys::Array::of2(&relative(&path).into(), &js_sys::Uint8Array::from(&bytes[..])));
        }
        files
    }

    /// Task 41b: the sound tape so far (`set_sound_tape`), for `rustyac.exe --sound-tape`.
    pub fn sound_tape(&self) -> Option<Vec<u8>> {
        self.sound.as_ref().and_then(|sound| sound.take_tape())
    }

    /// Task 41b: ends the sound and gives its FMOD call log (`set_sound_tape`); the drive goes
    /// on without sound.
    pub fn sound_end(&mut self) -> Option<String> {
        self.session.sound = None;
        let log = self.sound.take()?.finish_kept()?;
        Some(String::from_utf8_lossy(&log).into_owned())
    }

    /// What the display shows, as JSON.
    pub fn hud(&self) -> String {
        let v = &self.view;
        let lap = &v.lap;
        // (JSON has no NaN: a car with broken numbers shows zeros until it is rebuilt)
        let n = |x: f32| if x.is_finite() { x } else { 0.0 };
        format!(
            "{{\"kmh\": {:.1}, \"gear\": {}, \"rpm\": {:.0}, \"rpm_limit\": {:.0}, \"gas\": {:.3}, \"brake\": {:.3}, \"clutch\": {:.3}, \"steer\": {:.3}, \
             \"lap_ms\": {}, \"last_ms\": {}, \"best_ms\": {}, \"laps\": {}, \"valid\": {}, \"position\": {:.4}, \"in_pit_lane\": {}, \
             \"tc\": {}, \"abs\": {}, \"drs\": {}, \"auto_shifter\": {}, \"device\": {}, \"camera\": {}, \"seconds\": {:.2}, \"fuel\": {:.1}, \
             \"tc_text\": {}, \"abs_text\": {}, \"bias_text\": {}, \"tc_level\": {}, \"tc_levels\": {}, \"tc_fitted\": {}, \
             \"abs_level\": {}, \"abs_levels\": {}, \"abs_fitted\": {}, \"brake_bias\": {:.6}, \"note\": {}, \"online\": {}, \"referee\": {}, \"camera_settings\": {}, \"look\": {}, \"onboard_fov\": {:?}, \"head\": {:?}, \"track_camera\": {}, \"cinematic\": {}}}",
            n(v.speed_kmh),
            v.gear,
            n(v.rpm),
            n(v.rpm_limit),
            n(v.gas),
            n(v.brake),
            n(v.clutch),
            n(v.steer),
            lap.current_ms,
            lap.last_ms,
            lap.best_ms,
            lap.laps,
            lap.valid,
            n(lap.position),
            lap.in_pit_lane,
            v.tc_in_action,
            v.abs_in_action,
            v.drs,
            v.auto_shifter,
            json_text(device_name(v.device)),
            json_text(&self.session.camera.name()),
            if v.drive_seconds.is_finite() { v.drive_seconds } else { 0.0 },
            n(v.fuel),
            // the aids' levels and the brake bias, worded by the code the desktop's display uses
            json_text(&v.tc_text()),
            json_text(&v.abs_text()),
            json_text(&v.bias_text()),
            v.tc_mode.0,
            v.tc_mode.1,
            v.tc_present,
            v.abs_mode.0,
            v.abs_mode.1,
            v.abs_present,
            n(v.brake_bias),
            json_text(v.aid_note().unwrap_or("")),
            self.online_json(),
            self.referee_json(),
            // Task 46: the camera's settings, the look keys and the cockpit's field of view
            json_text(&self.session.camera.settings_line()),
            self.session.camera.actions,
            self.session.shape.onboard_fov,
            self.session.camera.cockpit.head_animation,
            json_text(&self.gui.track_camera),
            // Task 46c: F5's keyboard way or F7's cinematic camera (the fov, Backspace's look,
            // Delete's blur, the scene camera's place and heading), else null
            match (self.look_camera(), self.gui.shot.as_ref(), &self.full) {
                (Some(c), Some(shot), Some(full)) => format!(
                    "{{\"fov\": {:.3}, \"look\": {}, \"blur\": {}, \"place\": {:?}, \"heading\": {:?}}}",
                    c.fov, c.use_cinematic_features, full.motion_blur_enabled(), &shot.matrix[3][..3], &shot.matrix[2][..3]
                ),
                _ => "null".to_string(),
            }
        )
    }

    /// Task 28: what the referee says, as JSON (`null` without one): the lines at the top
    /// (session, banner, position and laps, flags), the messages in the middle, the results.
    fn referee_json(&self) -> String {
        let list = |lines: &[String]| lines.iter().map(|line| json_text(line)).collect::<Vec<_>>().join(", ");
        if let Some(session) = &self.session.sim.online {
            return format!("{{\"top\": [{}], \"centre\": [], \"results\": [], \"fade\": 0}}", list(&session.referee_lines()));
        }
        let Some(hud) = self.session.sim.referee_hud() else {
            return "null".to_string();
        };
        let mut top = vec![if hud.banner.is_empty() { hud.session.clone() } else { format!("{}   {}", hud.session, hud.banner) }];
        top.extend(hud.lines.iter().cloned());
        top.extend(hud.flags.iter().cloned());
        if !hud.caption.is_empty() {
            top.push(hud.caption.clone());
        }
        // Task 28b: the pit menu while it is up, under the referee's lines
        top.extend(hud.pit.iter().cloned());
        format!("{{\"top\": [{}], \"centre\": [{}], \"results\": [{}], \"fade\": {:.3}}}", list(&top), list(&hud.centre), list(&hud.results), hud.fade)
    }

    /// Online: the server, the session, the drivers and the chat, as JSON (`null` offline).
    fn online_json(&self) -> String {
        let Some(session) = &self.session.sim.online else {
            return "null".to_string();
        };
        let client = &session.net.client;
        let drivers: Vec<String> = session
            .roster
            .iter()
            .filter(|entry| entry.connected)
            .map(|entry| {
                format!(
                    "{{\"slot\": {}, \"name\": {}, \"car\": {}, \"me\": {}, \"laps\": {}, \"best_ms\": {}, \"last_ms\": {}, \"ping\": {}}}",
                    entry.slot,
                    json_text(&entry.driver),
                    json_text(&entry.model),
                    entry.me,
                    entry.laps,
                    entry.best_lap_ms,
                    entry.last_lap_ms,
                    entry.ping
                )
            })
            .collect();
        let chat: Vec<String> = session.chat.iter().map(|line| json_text(line)).collect();
        let there = session.net.cars.iter().filter(|car| !car.is_disconnected).count();
        // Full mode: the names AC's name tags hold, car by car (W8)
        let tags: Vec<String> = self.full.as_ref().and_then(|full| full.gui.as_ref()).map(|gui| gui.input.cars.iter().map(|car| json_text(&car.driver_name)).collect()).unwrap_or_default();
        format!(
            "{{\"server\": {}, \"session\": {}, \"ping\": {}, \"slot\": {}, \"associated\": {}, \"lost\": {}, \"drivers\": [{}], \"name_tags\": [{}], \"chat\": [{}], \"cars_there\": {}, \"cars_shown\": {}, \"cars_drawn\": {}, \"cars_as_boxes\": {},              \"datagrams_in\": {}, \"datagrams_out\": {}, \"messages_in\": {}, \"datagrams_dropped\": {}}}",
            json_text(&client.accepted.server_name),
            json_text(&client.current_session.name),
            client.ping,
            client.session_id,
            client.is_associated,
            client.is_lost(),
            drivers.join(", "),
            tags.join(", "),
            chat.join(", "),
            there,
            session.net.cars.iter().filter(|car| !car.absent()).count(),
            self.drawn.other_models,
            self.drawn.other_boxes,
            client.datagrams_in,
            client.datagrams_out,
            client.messages_in,
            self.link.as_ref().map_or(0, |link| link.dropped())
        )
    }

    /// Online: says `text` in the chat. False when it did not go out (the game sends one
    /// line a second at most; nothing offline).
    pub fn chat(&mut self, text: &str) -> bool {
        let now = self.session.sim.sim_seconds() * 1000.0;
        match &mut self.session.sim.online {
            // (the game's own command: the list is shown here, nothing is sent)
            Some(session) if text.trim() == "/client_list" => {
                let lines = session.hud_lines();
                self.session.console.extend(lines.iter().cloned());
                session.chat.extend(lines.into_iter().skip(1).take(4));
                while session.chat.len() > 6 {
                    session.chat.pop_front();
                }
                true
            }
            Some(session) => session.net.client.send_chat(text, now),
            None => false,
        }
    }

    /// Online: tells the server the player is leaving (`ACClient::shutdown`). The page
    /// closes the WebSocket after it.
    pub fn leave(&mut self) {
        if let Some(session) = &mut self.session.sim.online {
            if !session.net.client.is_lost() {
                session.net.client.shutdown();
            }
        }
    }

    /// Online: what the session printed since the last call (who joined, laps, chat ...),
    /// one line each.
    pub fn take_console(&mut self) -> String {
        std::mem::take(&mut self.session.console).join("\n")
    }

    /// Online: where the other cars are, as JSON (a check reads it): per car its slot,
    /// whether it is there, its position and speed, and the distance from the driver's car.
    pub fn other_cars(&self) -> String {
        let Some(session) = &self.session.sim.online else {
            return "[]".to_string();
        };
        let me = self.view.body[3];
        let cars: Vec<String> = session
            .net
            .cars
            .iter()
            // (the views list race.ini's AI cars first)
            .zip(self.session.remote_views().into_iter().skip(self.session.sim.opponents.len()))
            .zip(&session.remote)
            .map(|((car, view), remote)| {
                // (a car the frame budget left out: where its newest state has it)
                let p = if car.hidden { car.net_states[0].pos } else { [view.body[3][0], view.body[3][1], view.body[3][2]] };
                let d = [p[0] - me[0], p[1] - me[1], p[2] - me[2]];
                let n = |x: f32| if x.is_finite() { x } else { 0.0 };
                format!(
                    "{{\"slot\": {}, \"model\": {}, \"there\": {}, \"shown\": {}, \"x\": {:.2}, \"y\": {:.2}, \"z\": {:.2}, \"kmh\": {:.1}, \"distance\": {:.1}}}",
                    car.session_id,
                    json_text(&remote.entry.model),
                    !car.is_disconnected,
                    !car.absent(),
                    n(p[0]),
                    n(p[1]),
                    n(p[2]),
                    n(car.state.speed * 3.6),
                    n((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt())
                )
            })
            .collect();
        format!("[{}]", cars.join(", "))
    }

    /// The counters since the last call, as JSON: frames, physics steps, the milliseconds a
    /// frame's physics and drawing took, the seconds slow frames dropped, what the last frame
    /// drew.
    pub fn take_stats(&mut self) -> String {
        let frames = self.frames.max(1) as f64;
        let gpu_wait = std::mem::take(&mut *self.gpu_wait.lock().unwrap());
        let gpu_wait = if gpu_wait.1 > 0 { gpu_wait.0 / gpu_wait.1 as f64 } else { 0.0 };
        let out = format!(
            "{{\"frames\": {}, \"steps\": {}, \"work_ms_per_frame\": {:.3}, \"split_ms_per_frame\": [{:.3}, {:.3}, {:.3}, {:.3}], \"gpu_wait_ms\": {:.3}, \"meshes\": {}, \"triangles\": {}, \"total_steps\": {}, \"dropped_seconds\": {:.3}, \"file_megabytes\": {:.1}, \"backend\": {}, \"other_cars_drawn\": {}, \"other_cars_as_boxes\": {}}}",
            self.frames,
            self.steps,
            if self.frames > 0 { self.work_ms / self.frames as f64 } else { 0.0 },
            self.split_ms[0] / frames,
            self.split_ms[1] / frames,
            self.split_ms[2] / frames,
            self.split_ms[3] / frames,
            gpu_wait,
            self.drawn.meshes,
            self.drawn.triangles,
            self.session.total_steps,
            self.dropped_seconds,
            fs_megabytes(),
            json_text(&self.gpu.backend),
            self.drawn.other_models,
            self.drawn.other_boxes
        );
        self.frames = 0;
        self.steps = 0;
        self.work_ms = 0.0;
        self.split_ms = [0.0; 4];
        self.dropped_seconds = 0.0;
        out
    }

    /// The Controls panel changed: AC's keyboard and pad classes are built again from its
    /// settings before the next physics step. Nothing else about the drive changes.
    pub fn controls_changed(&mut self) {
        let (ini, origin) = panel_now();
        self.session.set_controls(&ini, &origin);
    }

    /// The keys the layout uses, as Windows virtual-key codes: with the page's own keys they
    /// are the only ones the page keeps from the browser.
    pub fn keys_used(&self) -> Vec<i32> {
        self.session.keys_used.clone()
    }

    /// The keys and pad buttons of the built-in layout, for the page's key list.
    pub fn bindings(&self) -> String {
        self.session.keys.clone()
    }
}

/// A key's name as the desktop game prints it.
#[wasm_bindgen]
pub fn name_of_key(code: i32) -> String {
    key_name(code)
}
