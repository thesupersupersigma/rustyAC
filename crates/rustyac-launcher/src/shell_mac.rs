// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Assetto Corsa's launcher (AssettoCorsa.exe, Kunos Simulazioni).

//! `MainWindow` on macOS (Task P3e): an AppKit window with WKWebView through `wry`, doing what the
//! Linux one (`shell_gtk.rs`) does, with the same pieces ([`crate::shell_web`]): the theme's page as
//! `acfile://`, `ac://` answered by the [`Bridge`] (its synchronous requests through the bridge's
//! server on this computer), the default libraries and the theme's scripts once the page has
//! loaded, the game watched as `acping_Tick` watches acs.exe, the same script steps and log for
//! the checks, and the game-files chooser.
//!
//! Plain AppKit through `objc2` rather than `tao`: wry already brings `objc2-app-kit`, and the
//! launcher needs one window, a menu, two kinds of dialog and the main thread's queue (GCD), where
//! tao (with `muda` for a menu and `rfd` for the dialogs) would be three crates more.
//!
//! macOS manners: an app menu with Quit (Cmd-Q), Edit (copy and paste in the theme's text boxes)
//! and Window with Close (Cmd-W); closing the window ends the launcher, as on Windows.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::Retained;
use objc2::{sel, MainThreadMarker};
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSAlertStyle, NSApplication, NSApplicationActivationPolicy, NSAutoresizingMaskOptions, NSBackingStoreType, NSBitmapImageFileType, NSBitmapImageRep, NSColor, NSEvent,
    NSEventModifierFlags, NSEventType, NSImage, NSMenu, NSMenuItem, NSModalResponseOK, NSOpenPanel, NSScreen, NSTextField, NSWindow, NSWindowStyleMask, NSWindowWillCloseNotification,
};
use objc2_foundation::{ns_string, NSObjectProtocol, NSArray, NSDictionary, NSError, NSNotification, NSNotificationCenter, NSPoint, NSRect, NSSize, NSString};
use objc2_web_kit::{WKContentRuleList, WKContentRuleListStore};
use wry::http::{Request, Response};
use wry::raw_window_handle::{AppKitWindowHandle, HandleError, HasWindowHandle, RawWindowHandle, WindowHandle};
use wry::{BackgroundThrottlingPolicy, NewWindowResponse, PageLoadEvent, RequestAsyncResponder, WebContext, WebViewBuilder, WebViewExtMacOS};

use rustyac_content::imports::{Layers, Remembered};
use rustyac_content::required::Lists;

use crate::bridge::{split_url, Answer, Bridge, Event};
use crate::folders::AppFolder;
use crate::ini::IniFile;
use crate::page::{current_theme, js_event, parse_step, Step, Theme, WIZARD_JS};
pub use crate::shell_web::{shipped_lists, Options};
use crate::shell_web::{chooser_page, theme_url, xhr_js, Checked, Reply, REPORT_JS};
use crate::{appini, net, setup, sys};

/// Runs `f` on the main thread, from any thread (GCD's main queue, which AppKit's loop serves).
fn on_main(f: impl FnOnce() + Send + 'static) {
    DispatchQueue::main().exec_async(f);
}

/// Runs `f` on the main thread every `ms` milliseconds, for as long as the process lives.
fn every(ms: u64, f: fn()) {
    let when = DispatchTime::try_from(Duration::from_millis(ms)).unwrap_or(DispatchTime::NOW);
    let _ = DispatchQueue::main().after(when, move || {
        f();
        every(ms, f);
    });
}

/// The main thread's marker: AppKit's calls are made there only.
fn mtm() -> MainThreadMarker {
    MainThreadMarker::new().expect("the launcher's window runs on the main thread")
}

/// The application, set up once: a regular app (in the Dock, with its menu bar) unless a check
/// runs it off screen, and the menu.
fn application(offscreen: bool) -> Retained<NSApplication> {
    let mtm = mtm();
    let app = NSApplication::sharedApplication(mtm);
    thread_local! {
        static DONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if !DONE.replace(true) {
        // a check's run: no Dock icon, never the active app (Super may be using the Mac)
        app.setActivationPolicy(if offscreen { NSApplicationActivationPolicy::Accessory } else { NSApplicationActivationPolicy::Regular });
        app.setMainMenu(Some(&menu(mtm)));
        app.finishLaunching();
    }
    app
}

fn item(mtm: MainThreadMarker, title: &NSString, action: Option<objc2::runtime::Sel>, key: &NSString) -> Retained<NSMenuItem> {
    // SAFETY: the actions are AppKit's own, sent along the responder chain
    unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(mtm.alloc(), title, action, key) }
}

/// The menu bar: rustyAC (Quit, Cmd-Q, which ends the launcher as closing its window does), Edit
/// (the text boxes' copy and paste) and Window (Close, Cmd-W; Minimize, Cmd-M).
fn menu(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let bar = NSMenu::new(mtm);
    let submenu = |title: &NSString, items: &[(&NSString, objc2::runtime::Sel, &NSString)]| {
        let top = item(mtm, title, None, ns_string!(""));
        let menu = NSMenu::initWithTitle(mtm.alloc(), title);
        for (name, action, key) in items {
            menu.addItem(&item(mtm, name, Some(*action), key));
        }
        top.setSubmenu(Some(&menu));
        bar.addItem(&top);
    };
    submenu(ns_string!("rustyAC"), &[(ns_string!("Quit rustyAC"), sel!(stop:), ns_string!("q"))]);
    submenu(
        ns_string!("Edit"),
        &[
            (ns_string!("Undo"), sel!(undo:), ns_string!("z")),
            (ns_string!("Redo"), sel!(redo:), ns_string!("Z")),
            (ns_string!("Cut"), sel!(cut:), ns_string!("x")),
            (ns_string!("Copy"), sel!(copy:), ns_string!("c")),
            (ns_string!("Paste"), sel!(paste:), ns_string!("v")),
            (ns_string!("Select All"), sel!(selectAll:), ns_string!("a")),
        ],
    );
    submenu(ns_string!("Window"), &[(ns_string!("Minimize"), sel!(performMiniaturize:), ns_string!("m")), (ns_string!("Close"), sel!(performClose:), ns_string!("w"))]);
    bar
}

/// Ends [`run_loop`]: `stop:` takes effect after the next event, so one is posted.
fn stop_loop() {
    let app = NSApplication::sharedApplication(mtm());
    app.stop(None);
    let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
        NSEventType::ApplicationDefined,
        NSPoint::ZERO,
        NSEventModifierFlags::empty(),
        0.0,
        0,
        None,
        0,
        0,
        0,
    );
    if let Some(event) = event {
        app.postEvent_atStart(&event, true);
    }
}

/// AppKit's loop until the window closes (or Quit).
fn run_loop(window: &NSWindow) {
    let app = NSApplication::sharedApplication(mtm());
    let block = RcBlock::new(|_: NonNull<NSNotification>| stop_loop());
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: the observer is removed below, before the block and the window go
    let observer = unsafe { center.addObserverForName_object_queue_usingBlock(Some(NSWindowWillCloseNotification), Some(window), None, &block) };
    app.run();
    // SAFETY: the observer added above
    let observer: &AnyObject = (*observer).as_ref();
    unsafe { center.removeObserver(observer) };
}

/// A window with nothing in it yet: on the screen (centred), or off it for a check (borderless, never key).
fn new_window(title: &str, size: (f64, f64), offscreen: bool) -> Retained<NSWindow> {
    let mtm = mtm();
    let style = if offscreen {
        NSWindowStyleMask::Borderless
    } else {
        NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable | NSWindowStyleMask::Resizable
    };
    // off every screen: far to the left of them
    let origin = if offscreen { NSPoint::new(-30000.0, 0.0) } else { NSPoint::ZERO };
    let rect = NSRect::new(origin, NSSize::new(size.0, size.1));
    // SAFETY: a new window, its contents set by the caller
    let window = unsafe { NSWindow::initWithContentRect_styleMask_backing_defer(mtm.alloc(), rect, style, NSBackingStoreType::Buffered, false) };
    // SAFETY: the window is kept by its Retained (and closed once)
    unsafe { window.setReleasedWhenClosed(false) };
    window.setTitle(&NSString::from_str(title));
    if !offscreen {
        window.center();
    }
    window
}

/// The window shown: in front and the app active, or (a check) off the screen without the focus.
fn show(window: &NSWindow, offscreen: bool) {
    if offscreen {
        window.orderFrontRegardless();
    } else {
        window.makeKeyAndOrderFront(None);
        #[allow(deprecated)]
        NSApplication::sharedApplication(mtm()).activateIgnoringOtherApps(true);
    }
}

/// The window's content view as `raw-window-handle` gives it to wry.
struct ViewHandle(NonNull<std::ffi::c_void>);

impl HasWindowHandle for ViewHandle {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: the view is the window's content view, alive while the window is
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::AppKit(AppKitWindowHandle::new(self.0))) })
    }
}

fn view_handle(window: &NSWindow) -> ViewHandle {
    let view = window.contentView().expect("a window's content view");
    ViewHandle(NonNull::from(&*view).cast())
}

/// An `acfile://game/<path>` request: the file through the launcher's files (the layers), as
/// `file://` reads the disk. (WKWebView loads the theme's sounds this way too: no `file://`
/// detour as on Linux's GStreamer.)
fn file_request(request: Request<Vec<u8>>, responder: RequestAsyncResponder) {
    // (`+` is a name's own: url_decode would make it a space)
    let path = crate::query::url_decode(&request.uri().path().replace('+', "%2B"));
    let ext = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    let mime = match ext.as_str() {
        "wav" => "audio/wav",
        ext => crate::shell_web::mime(ext),
    };
    let response = match crate::files::with(|f| f.read(&path)) {
        Ok(bytes) => Response::builder().status(200).header("Content-Type", mime).header("Content-Length", bytes.len().to_string()).body(bytes),
        Err(_) => {
            // a page or a script of the theme (a missing picture is the theme's own business)
            if matches!(ext.as_str(), "html" | "htm" | "js") {
                on_main(move || {
                    with_app(|app| app.page_error(&format!("{path} was not found")));
                });
            }
            Response::builder().status(404).body(Vec::new())
        }
    };
    responder.respond(response.expect("a response"));
}

/// Where a script is.
enum Running {
    Idle,
    WaitUntil(Instant),
    /// `asked`: when the page was last asked (an answer may be dropped while a page loads, so a
    /// question unanswered for a second is asked again)
    Checking { deadline: Instant, asked: Instant, expr: String, answer: Arc<Mutex<Option<bool>>> },
    Busy(Rc<RefCell<bool>>),
    GameExit(Instant, bool),
}

struct App {
    window: Retained<NSWindow>,
    webview: wry::WebView,
    bridge: Bridge,
    theme: Theme,
    options: Options,
    game: Option<Child>,
    ac_active: bool,
    acticks: u32,
    pinging: bool,
    queue: VecDeque<String>,
    steps: VecDeque<Step>,
    running: Running,
    log: Option<std::fs::File>,
    exit_code: i32,
    /// The shipped lists (`required/` beside the program), for Drive's checks; `None`: not there.
    lists: Option<Lists>,
    /// The line over the page's foot that says a page error happened ([`App::page_error`]).
    note: Retained<NSTextField>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

/// An alert; `window`: as a sheet on it, which does not hold up the page (a script's run only logs it).
fn tell(window: Option<&NSWindow>, text: &str) {
    let alert = NSAlert::new(mtm());
    alert.setMessageText(&NSString::from_str(text));
    match window {
        Some(window) => alert.beginSheetModalForWindow_completionHandler(window, None),
        None => {
            alert.runModal();
        }
    }
}

impl App {
    fn log(&mut self, line: &str) {
        if let Some(file) = &mut self.log {
            let _ = writeln!(file, "{line}");
        }
    }

    /// A page that threw or failed to load: never silent (issue #5's Start did nothing and said
    /// so only on the terminal). One line over the page's foot, the whole of it on stderr and the log.
    fn page_error(&mut self, what: &str) {
        eprintln!("rustyac-launcher: page error: {what}");
        self.log(&format!("page error: {what}"));
        let first = what.lines().next().unwrap_or_default();
        self.note.setStringValue(&NSString::from_str(&format!("The launcher's page failed: {first}. The terminal (or the launcher's log) has the rest.")));
        self.note.setHidden(false);
    }

    fn exec(&self, script: &str) {
        let _ = self.webview.evaluate_script(script);
    }

    /// `ExecuteJS(script, name)`, as on Windows.
    fn exec_logged(&self, script: &str, name: &str) {
        let mut quoted = String::new();
        crate::jss::quote(script, &mut quoted);
        let mut source = String::new();
        crate::jss::quote(name, &mut source);
        self.exec(&format!("try{{(0,eval)({quoted})}}catch(e){{window.__acReport&&__acReport('error',{source}+': '+e)}}"));
    }

    fn enter_theme(&self, event: &str) {
        self.exec(&js_event(event, &[]));
        self.exec(&js_event("ACVisible", &[]));
    }

    /// `JSIncludeDefaultLibs`.
    fn include_default_libs(&self) {
        let base = format!("{}.base\\", self.bridge.folders.default_themes_dir);
        for name in ["init.js", "jquery-1.9.1.js", "jquery.easing.js", "jquery.flot.js", "jquery.selectbox.js", "jquery.stickyfloat.js", "jquery.ui.js", "ac.utils.js", "__ACClasses.js", "__AC.js", "__ACUI.js"] {
            let text = net::read_all_text(&format!("{base}{name}")).unwrap_or_default();
            self.exec_logged(&text, &format!("ac://js/{name}"));
        }
        for script in &self.theme.scripts {
            let file = format!("{}\\js\\{script}.js", self.theme.folder());
            let text = if net::file_exists(&file) {
                net::read_all_text(&file).unwrap_or_default()
            } else {
                format!("console.log('{script} not found at {}' );", file.replace('\\', "\\\\"))
            };
            self.exec_logged(&text, &format!("ac://theme/{}/js/{script}.js", self.theme.id));
        }
    }

    /// `BrowserLoadEnded`.
    fn load_ended(&mut self, url: &str) {
        self.log(&format!("loaded {url}"));
        let url = url.to_lowercase();
        if url.contains("file://") && url.contains("index.html") && self.theme.load_default_libs {
            self.include_default_libs();
        }
    }

    fn scheme_event(&mut self, host: &str, path: &str) {
        match host {
            "uiready" => {
                self.log("event uiready");
                if !self.pinging {
                    self.pinging = true;
                    every(2000, || {
                        with_app(App::ping);
                    });
                }
                self.enter_theme("ACIntroEvent");
            }
            "forcetotheme" => self.enter_theme("ACIntroEvent"),
            "setlanguage" => self.log(&format!("event setlanguage {path}")),
            _ => {}
        }
    }

    /// Drive's checks: the race's cars and track against the DLC lists, or whether they load.
    fn check_race(&mut self) -> Result<(), String> {
        let race = IniFile::new(appini::get(&self.bridge.folders, "race"));
        let read = |s: &str, k: &str| race.read(Some(s), Some(k));
        if read("REMOTE", "ACTIVE") == "1" || read("REPLAY", "ACTIVE") == "1" {
            return Ok(());
        }
        let Some(lists) = &self.lists else {
            self.log("check: no required-files lists beside the program, Drive is not checked");
            return Ok(());
        };
        let root = rustyac_content::install::ac_root().unwrap_or_default();
        let exists = |p: &str| rustyac_content::vfs::is_file(&root.join(p));
        let mut picks = vec![("tracks", read("RACE", "TRACK"), read("RACE", "CONFIG_TRACK"))];
        for n in 0..64 {
            // `-`: the player's car, [RACE] MODEL (as the game reads it)
            let car = match read(&format!("CAR_{n}"), "MODEL") {
                m if m == "-" => read("RACE", "MODEL"),
                m => m,
            };
            if !car.is_empty() && !picks.iter().any(|p| p.1.eq_ignore_ascii_case(&car)) {
                picks.push(("cars", car, String::new()));
            }
        }
        for (kind, id, layout) in picks.into_iter().filter(|p| !p.1.is_empty()) {
            if !lists.check_pick(kind, &id, &exists)? {
                rustyac_content::required::loads(&root, kind, &id, &layout, lists, &exists)?;
            }
        }
        Ok(())
    }

    fn event(&mut self, event: Event) {
        self.log(&format!("event {event:?}"));
        match event {
            Event::Start => {
                if self.game.as_mut().is_some_and(|g| matches!(g.try_wait(), Ok(None))) {
                    return;
                }
                if let Err(why) = self.check_race() {
                    self.log(&format!("check: {why}"));
                    if self.options.script.is_none() {
                        tell(Some(&self.window), &why);
                    }
                    return self.ping();
                }
                let mut cmd = crate::page::game_command(&self.bridge.folders, &self.options.game, &self.options.game_args);
                // the game reads the same files: a zip or extra roots through RUSTYAC_GAME_FILES
                // (inherited), else this folder
                if std::env::var_os("RUSTYAC_GAME_FILES").is_none() {
                    cmd.env("AC_ROOT", crate::page::os_path(&self.options.ac_root));
                }
                let line = format!("game {cmd:?}");
                self.log(&line);
                match cmd.spawn() {
                    Ok(child) => self.game = Some(child),
                    Err(e) => self.log(&format!("game failed to start: {e}")),
                }
                self.ping();
            }
            Event::Home => {
                let _ = self.webview.load_url(&theme_url(&self.theme.path));
            }
            Event::Exit => self.window.close(),
            Event::ContentErrors(list) => self.log(&format!("ERRORS with content: {list} view log for details")),
            Event::OpenControls => self.exec(&crate::page::show_controls_js()),
            Event::CloseControls => self.exec(&crate::page::hide_controls_js()),
            Event::ControlsError(text) => self.exec(&crate::page::controls_error_js(&text)),
            // (the game-files chooser has the extras here: the bridge never asks for this off Windows)
            Event::StartMusic | Event::StopMusic | Event::SetVolume | Event::AddExtra(_) => {}
        }
    }

    /// `acping_Tick`, watching rustyac instead of a process named acs.
    fn ping(&mut self) {
        let mut active = false;
        if let Some(game) = &mut self.game {
            match game.try_wait() {
                Ok(None) => active = true,
                Ok(Some(status)) => {
                    let line = format!("game exit {status}");
                    self.game = None;
                    self.log(&line);
                }
                Err(_) => self.game = None,
            }
        }
        if self.ac_active != active {
            self.log(if active { "event ACRunningEvent" } else { "event ACStoppedEvent" });
            self.exec(&js_event(if active { "ACRunningEvent" } else { "ACStoppedEvent" }, &[]));
            if !active && self.options.offscreen.is_none() {
                show(&self.window, false);
            }
        }
        self.ac_active = active;
        self.acticks += 1;
        if self.acticks == 6 {
            if !active {
                self.exec(&js_event("ACSoftStoppedEvent", &[]));
            }
            self.exec(&js_event("ACShowroomSoftStopped", &[]));
            self.acticks = 0;
        }
    }

    fn fail(&mut self, why: &str) {
        self.log(&format!("FAIL {why}"));
        self.exit_code = 1;
        self.steps.clear();
    }

    /// Runs the script on until a step has to wait (as on Windows).
    fn step(&mut self) {
        let now = Instant::now();
        match std::mem::replace(&mut self.running, Running::Idle) {
            Running::Idle => {}
            Running::WaitUntil(t) if now < t => return self.running = Running::WaitUntil(t),
            Running::WaitUntil(_) => {}
            Running::Busy(done) => {
                if !*done.borrow() {
                    return self.running = Running::Busy(done);
                }
            }
            Running::Checking { deadline, asked, expr, answer } => {
                let a = *answer.lock().unwrap();
                match a {
                    Some(true) => self.log(&format!("ok until {expr}")),
                    _ if now >= deadline => self.fail(&format!("until {expr}")),
                    Some(false) => {
                        *answer.lock().unwrap() = None;
                        self.check(&expr, &answer);
                        return self.running = Running::Checking { deadline, asked: now, expr, answer };
                    }
                    None if now >= asked + Duration::from_secs(1) => {
                        self.check(&expr, &answer);
                        return self.running = Running::Checking { deadline, asked: now, expr, answer };
                    }
                    None => return self.running = Running::Checking { deadline, asked, expr, answer },
                }
            }
            Running::GameExit(deadline, started) => {
                let running = self.game.is_some() || self.ac_active;
                if !started || running {
                    if now >= deadline {
                        self.fail("game-exit");
                    } else {
                        return self.running = Running::GameExit(deadline, started || running);
                    }
                }
            }
        }
        let Some(step) = self.steps.pop_front() else {
            if self.options.script.is_some() {
                self.window.close();
                self.options.script = None;
            }
            return;
        };
        self.log(&format!("step {step:?}"));
        match step {
            Step::Wait(ms) => self.running = Running::WaitUntil(now + Duration::from_millis(ms)),
            Step::Js(code) => self.exec_logged(&code, "step"),
            Step::Click(selector) => {
                let mut q = String::new();
                crate::jss::quote(&selector, &mut q);
                self.exec_logged(&format!("var e=$({q});if(!e.length)throw 'nothing matches '+{q};e.first().click();"), "click");
            }
            Step::Until(ms, expr) => {
                let answer = Arc::new(Mutex::new(None));
                self.check(&expr, &answer);
                self.running = Running::Checking { deadline: now + Duration::from_millis(ms), asked: now, expr, answer };
            }
            Step::Shot(file) => {
                if let Err(e) = rustyac_content::guard::check(Path::new(&file)) {
                    return self.fail(&format!("shot {file}: {e}"));
                }
                let done = Rc::new(RefCell::new(false));
                let flag = done.clone();
                let block = RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
                    // SAFETY: WebKit hands a valid image or null
                    let saved = unsafe { image.as_ref() }.and_then(|image| save_png(image, &file));
                    if saved.is_none() {
                        with_app(|app| app.fail(&format!("shot {file}")));
                    }
                    *flag.borrow_mut() = true;
                });
                // SAFETY: the block is called once on the main thread
                unsafe { self.webview.webview().takeSnapshotWithConfiguration_completionHandler(None, &block) };
                self.running = Running::Busy(done);
            }
            Step::GameExit(ms) => self.running = Running::GameExit(now + Duration::from_millis(ms), false),
            Step::Log(text) => self.log(&format!("log {text}")),
        }
    }

    fn check(&self, expr: &str, answer: &Arc<Mutex<Option<bool>>>) {
        let answer = answer.clone();
        let _ = self.webview.evaluate_script_with_callback(&format!("(function(){{try{{return !!({expr});}}catch(e){{return false;}}}})()"), move |result| {
            *answer.lock().unwrap() = Some(result == "true");
        });
    }
}

/// A snapshot as a PNG file (its pixels, not its points).
fn save_png(image: &NSImage, file: &str) -> Option<()> {
    let tiff = image.TIFFRepresentation()?;
    let bitmap = NSBitmapImageRep::imageRepWithData(&tiff)?;
    // SAFETY: an empty dictionary of properties
    let png = unsafe { bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    std::fs::write(file, png.to_vec()).ok()
}

fn drain_events() {
    while let Some(Some(url)) = with_app(|app| app.queue.pop_front()) {
        let (host, path, _) = split_url(&url);
        with_app(|app| app.scheme_event(&host, &path));
    }
}

fn respond(responder: RequestAsyncResponder, answer: &Answer) {
    let response = Response::builder()
        .status(200)
        .header("Content-Type", format!("{}; charset=utf-8", answer.mime))
        .header("Access-Control-Allow-Origin", "*")
        .header("Cache-Control", "no-store")
        .body(answer.body.clone())
        .expect("a response");
    responder.respond(response);
}

/// An `ac://` request, answered through `reply` (the online ones from a thread of their own,
/// later). `sync`: the page waits for it (the synchronous port of the bridge's server).
fn bridge_call(url: String, body: Option<String>, sync: bool, reply: Reply) {
    let url = crate::shell_web::bridge_url(url);
    if let Some(Some(job)) = with_app(|app| app.bridge.job(&url, body.as_deref())) {
        with_app(|app| app.log(&format!("bridge {url} waits")));
        std::thread::spawn(move || {
            let answer = job();
            on_main(move || {
                with_app(|app| {
                    app.log(&format!("bridge {url} -> {} {} {}", answer.mime, answer.ok, answer.body.len()));
                    app.queue.push_back(url);
                });
                reply(answer);
                on_main(drain_events);
            });
        });
        return;
    }
    // a long listing off the main loop, so the page's synchronous requests meanwhile (WebKit ends
    // them after 10 s) are answered; a synchronous one is never queued behind it
    if let Some(Some(listing)) = with_app(|app| if sync { None } else { app.bridge.listing(&url, body.as_deref()) }) {
        let post = body.as_ref().map_or(String::new(), |b| format!(" POST {b}"));
        let id = LISTINGS.with(|l| {
            let mut l = l.borrow_mut();
            l.0 += 1;
            let id = l.0;
            l.1.insert(id, (url, post, reply));
            id
        });
        let _ = lister().send((id, listing));
        return;
    }
    let answered = with_app(|app| {
        let (answer, events) = app.bridge.request(&url, body.as_deref());
        // (the controls window's page looks ten times a second: only what it does is logged)
        if !url.contains("://rustyaccontrols") || url.contains("do=") {
            let line = format!("bridge {url}{} -> {} {} {}", body.as_ref().map_or(String::new(), |b| format!(" POST {b}")), answer.mime, answer.ok, answer.body.len());
            app.log(&line);
        }
        for name in app.bridge.not_ported.drain(..).collect::<Vec<_>>() {
            app.log(&format!("not ported: {name}"));
        }
        app.queue.push_back(url.clone());
        (answer, events)
    });
    let Some((answer, events)) = answered else { return };
    reply(answer);
    for event in events {
        with_app(|app| app.event(event));
    }
    on_main(drain_events);
}

type Waiting = (String, String, Reply);

thread_local! {
    /// The listings on [`lister`]'s thread: the last id, and each one's url, POST text and reply.
    static LISTINGS: RefCell<(u64, std::collections::HashMap<u64, Waiting>)> = RefCell::default();
}

/// The listings' thread ([`Bridge::listing`]): one at a time in the order asked, as Windows
/// answers them, so the log keeps their order.
fn lister() -> &'static std::sync::mpsc::Sender<(u64, crate::bridge::Listing)> {
    static LISTER: std::sync::OnceLock<std::sync::mpsc::Sender<(u64, crate::bridge::Listing)>> = std::sync::OnceLock::new();
    LISTER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<(u64, crate::bridge::Listing)>();
        std::thread::spawn(move || {
            for (id, listing) in rx {
                let (answer, events) = listing();
                on_main(move || listed(id, answer, events));
            }
        });
        tx
    })
}

/// A listing's answer, on the main loop: logged as an answer in turn is.
fn listed(id: u64, answer: Answer, events: Vec<Event>) {
    let Some((url, post, reply)) = LISTINGS.with(|l| l.borrow_mut().1.remove(&id)) else { return };
    with_app(|app| {
        app.log(&format!("bridge {url}{post} -> {} {} {}", answer.mime, answer.ok, answer.body.len()));
        app.queue.push_back(url);
    });
    reply(answer);
    for event in events {
        with_app(|app| app.event(event));
    }
    on_main(drain_events);
}

fn answer_request(request: Request<Vec<u8>>, responder: RequestAsyncResponder) {
    let body = (request.method() == "POST").then(|| String::from_utf8_lossy(request.body()).into_owned());
    // (Task P3e: a POST's body, or none, for the checks' log)
    if request.method() == "POST" {
        with_app(|app| app.log(&format!("scheme POST {} body {} bytes", request.uri(), request.body().len())));
    }
    bridge_call(request.uri().to_string(), body, false, Box::new(move |answer| respond(responder, &answer)));
}

/// A beacon of the page's scripts: a throw (not a bridge request's status: the theme asks for
/// things that may be missing), else a console line for the log.
fn report(line: String) {
    with_app(|app| match line.strip_prefix("error ").filter(|e| !e.starts_with("XMLHttpRequest ")) {
        Some(e) => app.page_error(e),
        None => app.log(&line),
    });
}

/// A folder or a zip, chosen in AppKit's open panel.
fn pick(folder: bool, title: &str) -> Option<PathBuf> {
    let panel = NSOpenPanel::openPanel(mtm());
    panel.setCanChooseDirectories(folder);
    panel.setCanChooseFiles(!folder);
    panel.setAllowsMultipleSelection(false);
    panel.setMessage(Some(&NSString::from_str(title)));
    if !folder {
        // (allowedContentTypes needs UniformTypeIdentifiers; the extension says the same)
        #[allow(deprecated)]
        panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&[NSString::from_str("zip")])));
    }
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    panel.URL().and_then(|u| u.path()).map(|p| PathBuf::from(p.to_string()))
}

/// The game's files chosen and mounted for the launcher and the game it starts: the remembered
/// choice when it still opens and checks out (unless `choose`), else the chooser page, with
/// Steam's install (or the remembered one) offered and a **Change…** for another folder or a zip,
/// and extra cars and tracks to add. Returns AC's folder as the bridge sees it; `None`: the
/// player closed the window.
pub fn choose_game_files(choose: bool) -> Result<Option<PathBuf>, String> {
    // a tester's pack beside the program: its files, without asking or the base game's check
    if let Some(pack) = rustyac_content::imports::test_pack() {
        let layers = Layers::open(Some(&pack), &[])?;
        let line = format!("test pack: {} at {}", layers.ids("cars").join(", "), layers.ids("tracks").join(", "));
        eprintln!("rustyac-launcher: {line}");
        let _ = TEST_PACK_LINE.set(line);
        return Ok(Some(use_layers(layers, None)));
    }
    let file = Remembered::file().ok_or("no HOME: rustyAC's settings folder is unknown")?;
    let lists = shipped_lists();
    // the base game's check only warns (a Kunos patch, a regional difference or a mistake in
    // the list must never lock a player out): the warning, unless "Continue anyway" kept this folder
    let check = Rc::new(move |r: &Remembered| -> Result<Checked, String> {
        let layers = Layers::open(r.root.as_deref(), &r.extra)?;
        let warning = match &lists {
            Some(lists) if r.accepted.is_none() || r.accepted != r.root => lists.check_full(&|p| rustyac_content::vfs::Vfs::is_file(&layers, &layers.root.join(p))).err(),
            _ => None,
        };
        Ok((layers, warning))
    });
    let mut choice = Remembered::load(&file);
    if !choose && choice.root.is_some() {
        if let Ok((layers, None)) = check(&choice) {
            return Ok(Some(use_layers(layers, Some(&file))));
        }
    }
    if choice.root.is_none() {
        choice.root = rustyac_content::install::ac_root();
    }
    application(false);
    let state = Rc::new(RefCell::new((choice, None::<Checked>, false)));
    let window = new_window("rustyAC: Assetto Corsa's game files", (760.0, 560.0), false);
    let first = check(&state.borrow().0);
    let html = chooser_page(&state.borrow().0, &first);
    state.borrow_mut().1 = first.ok();
    let (st, win, check2) = (state.clone(), window.clone(), check.clone());
    let handle = view_handle(&window);
    let webview = WebViewBuilder::new()
        .with_html(html)
        .with_ipc_handler(move |request: Request<String>| {
            let what = request.body().clone();
            let (verb, arg) = what.split_once(' ').unwrap_or((&what, ""));
            let mut s = st.borrow_mut();
            match verb {
                "continue" if s.1.is_some() => {
                    if s.1.as_ref().is_some_and(|c| c.1.is_some()) {
                        s.0.accepted = s.0.root.clone();
                    }
                    s.2 = true;
                    drop(s);
                    // (closed from the loop, not from inside WebKit's message)
                    let win = win.clone();
                    on_main_local(move || win.close());
                    return;
                }
                "root-folder" | "root-zip" => {
                    if let Some(p) = pick(verb == "root-folder", "The folder (or zip) with Assetto Corsa's game files") {
                        s.0.root = Some(p);
                    }
                }
                "add-folder" | "add-zip" => {
                    if let Some(p) = pick(verb == "add-folder", "A folder or zip with cars and / or tracks") {
                        if !s.0.extra.contains(&p) {
                            s.0.extra.push(p);
                        }
                    }
                }
                "remove" => {
                    if let Ok(i) = arg.parse::<usize>() {
                        if i < s.0.extra.len() {
                            s.0.extra.remove(i);
                        }
                    }
                }
                _ => return,
            }
            let status = check2(&s.0);
            let html = chooser_page(&s.0, &status);
            s.1 = status.ok();
            drop(s);
            CHOOSER.with(|c| {
                if let Some(w) = c.borrow().as_ref() {
                    let _ = w.load_html(&html);
                }
            });
        })
        .build(&handle)
        .map_err(|e| format!("the browser: {e}"))?;
    CHOOSER.with(|c| *c.borrow_mut() = Some(webview));
    show(&window, false);
    run_loop(&window);
    CHOOSER.with(|c| c.borrow_mut().take());
    let (choice, layers, accepted) = Rc::try_unwrap(state).map_err(|_| "chooser still in use")?.into_inner();
    match (accepted, layers) {
        (true, Some((layers, _))) => {
            choice.save(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            Ok(Some(use_layers(layers, Some(&file))))
        }
        _ => Ok(None),
    }
}

/// Runs `f` on the main thread soon, after what it is doing now (it need not be `Send`: it is
/// already there).
fn on_main_local(f: impl FnOnce() + 'static) {
    thread_local! {
        static LATER: RefCell<VecDeque<Box<dyn FnOnce()>>> = RefCell::default();
    }
    LATER.with(|l| l.borrow_mut().push_back(Box::new(f)));
    on_main(|| {
        while let Some(f) = LATER.with(|l| l.borrow_mut().pop_front()) {
            f();
        }
    });
}

thread_local! {
    static CHOOSER: RefCell<Option<wry::WebView>> = const { RefCell::new(None) };
}

/// "test pack: <car> at <track>" when a tester's pack is the game's files (the window's title).
static TEST_PACK_LINE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Mounts the choice for the launcher (its files) and names it for the game it starts (`file`,
/// the remembered choice; a tester's pack has none: the game finds the pack itself).
fn use_layers(layers: Layers, file: Option<&Path>) -> PathBuf {
    let root = layers.root.clone();
    rustyac_content::install::set_ac_root(Some(root.clone()));
    if !layers.is_plain() {
        // before any thread of the launcher starts; the game it starts inherits it
        if let Some(file) = file {
            std::env::set_var("RUSTYAC_GAME_FILES", file);
        }
        let shared = Arc::new(layers);
        rustyac_content::vfs::mount(Some(shared.clone()));
        crate::files::mount(Some(Arc::new(crate::files::LayeredFiles(shared))));
    }
    root
}

/// A check's run reaches this computer only (the theme's news and video feeds never leave it):
/// WebKit's content rules block every load but the launcher's schemes and the bridge's server on
/// 127.0.0.1. `then` runs once they are in place (or failed to compile: said, and nothing loads).
fn local_only(webview: &wry::WebView, then: impl FnOnce() + 'static) {
    // (WebKit's rules know no `|`: a rule for each scheme)
    const RULES: &str = r#"[{"trigger":{"url-filter":".*"},"action":{"type":"block"}},
{"trigger":{"url-filter":"^ac:"},"action":{"type":"ignore-previous-rules"}},
{"trigger":{"url-filter":"^acfile:"},"action":{"type":"ignore-previous-rules"}},
{"trigger":{"url-filter":"^about:"},"action":{"type":"ignore-previous-rules"}},
{"trigger":{"url-filter":"^data:"},"action":{"type":"ignore-previous-rules"}},
{"trigger":{"url-filter":"^blob:"},"action":{"type":"ignore-previous-rules"}},
{"trigger":{"url-filter":"^http://127\\.0\\.0\\.1[:/]"},"action":{"type":"ignore-previous-rules"}}]"#;
    let manager = webview.manager();
    let then = RefCell::new(Some(then));
    let block = RcBlock::new(move |list: *mut WKContentRuleList, error: *mut NSError| {
        // SAFETY: WebKit hands a valid list or null, and an error or null
        match unsafe { list.as_ref() } {
            // SAFETY: a compiled list, added on the main thread
            Some(list) => unsafe { manager.addContentRuleList(list) },
            None => {
                let why = unsafe { error.as_ref() }.map(|e| e.localizedDescription().to_string()).unwrap_or_default();
                eprintln!("rustyac-launcher: the checks' local-only rules did not compile: {why}");
                with_app(|app| app.fail(&format!("local-only rules: {why}")));
                return;
            }
        }
        if let Some(then) = then.borrow_mut().take() {
            then();
        }
    });
    let Some(store) = (unsafe { WKContentRuleListStore::defaultStore(mtm()) }) else {
        eprintln!("rustyac-launcher: no content rule store: the checks' local-only rules are missing");
        return with_app(|app| app.fail("local-only rules: no store")).unwrap_or(());
    };
    // SAFETY: the block is called once on the main thread
    unsafe { store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(Some(ns_string!("rustyac-local-only")), Some(&NSString::from_str(RULES)), Some(&block)) };
}

/// The theme's fonts, Windows' "Segoe UI" and "Segoe UI Light", named with no generic family after
/// them: WKWebView would fall back to its standard font, a serif (Linux's fontconfig picks a sans).
/// They are Helvetica Neue's faces here (macOS's system font before San Francisco, on every Mac; the
/// San Francisco faces cannot be named in `local()`), added before the page's own styles.
const FONTS_JS: &str = "(function(){try{var F=[['Segoe UI','local(\\'Helvetica Neue\\'),local(\\'HelveticaNeue\\')','400'],['Segoe UI','local(\\'Helvetica Neue Bold\\'),local(\\'HelveticaNeue-Bold\\')','700'],\
['Segoe UI Light','local(\\'Helvetica Neue Light\\'),local(\\'HelveticaNeue-Light\\')','400'],['Segoe UI Light','local(\\'Helvetica Neue\\'),local(\\'HelveticaNeue\\')','700']];\
F.forEach(function(f){document.fonts.add(new FontFace(f[0],f[1],{weight:f[2]}))})}catch(e){}})();";

/// Starts the launcher: the player's folder is set up, the window opens with the theme, and
/// the main loop runs until it is closed. Returns the exit code (1: a script step failed).
pub fn run(options: Options) -> Result<i32, String> {
    let app = application(options.offscreen.is_some());
    let marker = mtm();
    let folders = AppFolder::new(&options.ac_root, &options.docs);
    struct Boxes;
    impl setup::Ask for Boxes {
        fn version_mismatch(&self, text: &str) -> bool {
            let alert = NSAlert::new(mtm());
            alert.setMessageText(ns_string!("Version Mismatch"));
            alert.setInformativeText(&NSString::from_str(text));
            alert.setAlertStyle(NSAlertStyle::Warning);
            alert.addButtonWithTitle(ns_string!("OK"));
            alert.addButtonWithTitle(ns_string!("Cancel"));
            alert.runModal() == NSAlertFirstButtonReturn
        }
        fn setup_error(&self, text: &str) {
            let alert = NSAlert::new(mtm());
            alert.setMessageText(ns_string!("Error setting up user folders"));
            alert.setInformativeText(&NSString::from_str(text));
            alert.setAlertStyle(NSAlertStyle::Critical);
            alert.runModal();
        }
    }
    if let Some(player_cfg) = &options.player_cfg {
        setup::seed_from_player(&folders, player_cfg);
    }
    if setup::setup_user_directory(&folders, &Boxes).is_err() {
        return Ok(0);
    }
    let launcher_ini = IniFile::new(format!("{}launcher.ini", folders.user_config_dir));
    let theme = current_theme(&folders, &launcher_ini);

    let title = match TEST_PACK_LINE.get() {
        Some(line) => format!("Assetto Corsa Launcher ({line})"),
        None => "Assetto Corsa Launcher".to_string(),
    };
    let offscreen = options.offscreen.is_some();
    let size = options.offscreen.map_or((1600.0, 900.0), |(w, h)| (w as f64, h as f64));
    let window = new_window(&title, size, offscreen);
    if !offscreen {
        let full = launcher_ini.read(Some("WINDOW"), Some("fullscreen"));
        if full == "1" || full.is_empty() {
            // maximised: the screen less its menu bar and Dock (not macOS's full screen Space)
            if let Some(screen) = window.screen().or_else(|| NSScreen::mainScreen(marker)) {
                window.setFrame_display(screen.visibleFrame(), false);
            }
        }
    }

    // the launcher's browser keeps its data in launcherdata (CefSettings.CachePath)
    let mut context = WebContext::new(Some(PathBuf::from(crate::page::os_path(&folders.user_launcher_data_dir))));
    let scripted = options.script.is_some();
    let hooks = crate::shell_web::BridgeHooks {
        post: |f| on_main(f),
        report,
        call: bridge_call,
    };
    let (ports, token) = crate::shell_web::serve_bridge(hooks).map_err(|e| format!("the bridge's server: {e}"))?;
    let handle = view_handle(&window);
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_initialization_script(REPORT_JS)
        .with_initialization_script(xhr_js(ports, &token))
        .with_initialization_script(WIZARD_JS)
        .with_initialization_script(FONTS_JS)
        .with_asynchronous_custom_protocol("ac".into(), |_, request, responder| answer_request(request, responder))
        .with_asynchronous_custom_protocol("acfile".into(), |_, request, responder| file_request(request, responder))
        .with_ipc_handler(|request: Request<String>| {
            let text = request.body().clone();
            with_app(|app| app.log(&text));
        })
        .with_on_page_load_handler(|event, url| {
            if matches!(event, PageLoadEvent::Finished) {
                with_app(|app| app.load_ended(&url));
            }
        })
        // the theme opens no windows of its own
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        // the page keeps its timers while the game is in front (it watches the game) or off screen
        .with_background_throttling(BackgroundThrottlingPolicy::Disabled)
        // a check's run is a new player each time: the page's storage in memory only (WKWebView keeps
        // its store per app under ~/Library, not in launcherdata)
        .with_incognito(scripted)
        .with_autoplay(true)
        .build(&handle)
        .map_err(|e| format!("the browser: {e}"))?;
    if offscreen {
        // a window off every screen counts as hidden to WebKit: no rendering updates (no animation
        // frames, the theme's CSS fades stay at their start, its menus invisible in a shot). The
        // check's window tells WebKit not to look (WKWebView's SPI, where this macOS has it)
        let wk = webview.webview();
        let selector = sel!(_setWindowOcclusionDetectionEnabled:);
        if wk.respondsToSelector(selector) {
            // SAFETY: the selector exists on this WKWebView and takes a BOOL
            unsafe {
                let _: () = objc2::msg_send![&*wk, _setWindowOcclusionDetectionEnabled: false];
            }
        } else {
            eprintln!("rustyac-launcher: this WebKit has no _setWindowOcclusionDetectionEnabled: the off-screen page may not render");
        }
    }
    // the line that says a page error happened, over the page's foot
    let note = NSTextField::labelWithString(ns_string!(""), marker);
    note.setFrame(NSRect::new(NSPoint::new(8.0, 4.0), NSSize::new(size.0 - 16.0, 20.0)));
    note.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewMaxYMargin);
    note.setDrawsBackground(true);
    note.setBackgroundColor(Some(&NSColor::windowBackgroundColor()));
    note.setSelectable(true);
    note.setHidden(true);
    if let Some(view) = window.contentView() {
        view.addSubview(&note);
    }

    let log = options.log.as_ref().and_then(|p| rustyac_content::guard::create(p).ok());
    let steps: VecDeque<Step> = options.script.iter().flatten().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).filter_map(|l| parse_step(l.trim())).collect();
    let url = theme_url(&theme.path);
    let host = sys::Unix { player_name: options.player_name.clone() };
    let mut bridge = Bridge::new(folders, Box::new(host));
    bridge.game = Some(options.game.clone());
    bridge.lobby = Arc::new(Mutex::new(crate::online::Lobby::new(options.lobby.clone())));
    APP.with(|a| {
        *a.borrow_mut() = Some(App {
            window: window.clone(),
            webview,
            bridge,
            theme,
            options,
            game: None,
            ac_active: false,
            acticks: 0,
            pinging: false,
            queue: VecDeque::new(),
            steps,
            running: Running::Idle,
            log,
            exit_code: 0,
            lists: shipped_lists(),
            note,
        })
    });
    show(&window, offscreen);
    let load = move || {
        with_app(|app| {
            let _ = app.webview.load_url(&url);
        });
    };
    if scripted {
        with_app(|app| local_only(&app.webview, load));
        every(100, || {
            with_app(App::step);
        });
    } else {
        load();
    }
    drop(app);
    run_loop(&window);
    let code = APP.with(|a| {
        let mut app = a.borrow_mut().take();
        let code = app.as_ref().map_or(0, |a| a.exit_code);
        if let Some(app) = &mut app {
            app.log("closed");
            if let Some(game) = &mut app.game {
                let _ = game.wait();
            }
        }
        code
    });
    drop(context);
    Ok(code)
}

