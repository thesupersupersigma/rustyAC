// SPDX-License-Identifier: GPL-3.0-or-later

//! `window.rs` on Linux (Task P3a) and macOS (Task P3e): the game's window, keyboard and mouse on SDL3, with the same
//! [`Event`]s, and the wgpu surface AC's renderer presents to ([`Chain`]).
//!
//! The keys are Windows' virtual-key codes (AC's `controls.ini` binds those), made as Windows
//! makes them: a letter (and `,` `.` `-` `+`) by what the keyboard's layout puts on the key, every
//! other key by its place (SDL's scancode). The physics thread asks for keys and the cursor ([`key_async`], [`cursor_pos`]):
//! the window's thread keeps them in atomics as its events come, so no SDL call leaves it.
//!
//! macOS's Retina screens: the window asks for the screen's own pixels (`high_pixel_density`),
//! so the picture is drawn at full resolution, and SDL's window sizes, places and mouse
//! positions, which are in points there, are turned into pixels ([`DENSITY`]) where AC uses
//! pixels. On Linux the density stays 1 (no high-density window is asked for).

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU32, Ordering};

use rustyac_render::wgpu;
use sdl3::event::{Event as SdlEvent, WindowEvent};
use sdl3::mouse::MouseButton;
use wgpu::rwh::{HasDisplayHandle, HasWindowHandle};

/// What happened to the window since the last look (as in `window.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Close,
    Key { key: u32, left_ctrl: bool, right_ctrl: bool, alt: bool, shift: bool },
    Focus(bool),
    Resize(u32, u32),
    Mouse { x: i32, y: i32, action: MouseAction },
    Char(u32),
}

/// What the mouse did (as in `window.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseAction {
    Move,
    Down(i32),
    Up(i32),
    Wheel(i32),
}

/// Never set here: SDL has no modal loop of its own inside the window's events.
pub static MODAL_LOOP: AtomicBool = AtomicBool::new(false);

/// Virtual keys held now (by Windows' code), the mouse buttons at 1, 2 and 4 as Windows has them.
static KEYS: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];
/// The cursor in the window, and the window's place and size (screen pixels).
static MOUSE: [AtomicI32; 2] = [const { AtomicI32::new(0) }; 2];
static RECT: [AtomicI32; 4] = [const { AtomicI32::new(0) }; 4];
/// A cursor move asked for by another thread (x << 32 | y, screen pixels), done by `pump`.
static WARP: AtomicI64 = AtomicI64::new(NO_WARP);
const NO_WARP: i64 = i64::MIN;
/// macOS: frames wgpu refused in a row (see `Chain::present`).
#[cfg(target_os = "macos")]
static REFUSED: AtomicU32 = AtomicU32::new(0);
/// Pixels a point (an `f32`'s bits): macOS's window's pixel density, 1 elsewhere.
static DENSITY: AtomicU32 = AtomicU32::new(0x3f80_0000);

/// Points (SDL's window units on macOS) to pixels.
fn px(points: f32) -> i32 {
    (points * f32::from_bits(DENSITY.load(Ordering::Relaxed))).round() as i32
}

/// Pixels to points.
fn points(px: i32) -> f32 {
    px as f32 / f32::from_bits(DENSITY.load(Ordering::Relaxed))
}

/// macOS: the window's density now (it changes when the window goes to another screen). A
/// window (not full screen) keeps its size in pixels, AC's `video.ini` size, which AC's GUI and
/// the mouse are laid out in: going from a 1x screen to a Retina one it becomes half as many
/// points, as when it opens there. (Kept in points, its picture would double while AC's GUI keeps
/// its size: the GUI and the mouse would disagree, the app bar flickers.)
fn keep_density(_window: &sdl3::video::Window) {
    #[cfg(target_os = "macos")]
    {
        let density = _window.pixel_density().max(1.0);
        let old = f32::from_bits(DENSITY.swap(density.to_bits(), Ordering::Relaxed));
        if old != density {
            let (w, h) = _window.size();
            let fullscreen = _window.fullscreen_state() != sdl3::video::FullscreenType::Off;
            if fullscreen {
                println!("window: {density} pixels a point now ({} x {} pixels)", (w as f32 * density) as u32, (h as f32 * density) as u32);
            } else {
                // the pixels it had: its points at the old density
                let (pw, ph) = ((w as f32 * old).round(), (h as f32 * old).round());
                let (nw, nh) = ((pw / density).round() as i32, (ph / density).round() as i32);
                // SAFETY: the window is SDL's, alive, on its own thread
                unsafe { sdl3::sys::video::SDL_SetWindowSize(_window.raw(), nw, nh) };
                println!("window: {density} pixels a point now; the window keeps {pw} x {ph} pixels ({nw} x {nh} points)");
            }
        }
    }
}

/// The SDL window, as an address (the game's `activeWindow`).
#[derive(Clone, Copy)]
pub struct Handle(pub *mut std::ffi::c_void);

/// The window's wgpu surface on the device AC's renderer draws with (given to kgl before the
/// renderer is made), taken once by [`take_chain`].
pub struct Chain {
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: RefCell<wgpu::SurfaceConfiguration>,
    /// The adapter and its backend, in words.
    pub adapter: String,
}

thread_local! {
    static CHAIN: RefCell<Option<Chain>> = const { RefCell::new(None) };
}

/// The surface `Window::create` made (once).
pub fn take_chain() -> Result<Chain, String> {
    CHAIN.with(|chain| chain.borrow_mut().take()).ok_or_else(|| "the window has no wgpu surface".to_string())
}

pub struct Window {
    pub handle: Handle,
    // (dropped in this order: the events, the window; SDL itself never: see `Drop`)
    pump: RefCell<sdl3::EventPump>,
    window: sdl3::video::Window,
    _video: std::mem::ManuallyDrop<sdl3::VideoSubsystem>,
    _sdl: std::mem::ManuallyDrop<sdl3::Sdl>,
}

/// The display's handle as wgpu's GL backend wants it at the instance (EGL's display).
#[derive(Debug)]
struct Display(wgpu::rwh::RawDisplayHandle);
// SAFETY: only an address of the display, which SDL's video keeps open until the process ends.
unsafe impl Send for Display {}
// SAFETY: as above.
unsafe impl Sync for Display {}
impl HasDisplayHandle for Display {
    fn display_handle(&self) -> Result<wgpu::rwh::DisplayHandle<'_>, wgpu::rwh::HandleError> {
        // SAFETY: the handle came from SDL's live display.
        Ok(unsafe { wgpu::rwh::DisplayHandle::borrow_raw(self.0) })
    }
}

impl Window {
    /// Opens the window (see `window.rs`) and its wgpu surface. The backend: `WGPU_BACKEND`
    /// (`vulkan`, `gl`, `metal`), else Vulkan or GL, whichever adapter is the better one (Linux),
    /// Metal (macOS). `width` and `height` are pixels, as AC's `video.ini` gives them.
    pub fn create(title: &str, width: u32, height: u32, windowed: bool, no_focus: bool) -> Result<Window, String> {
        if no_focus {
            sdl3::hint::set("SDL_WINDOW_ACTIVATE_WHEN_SHOWN", "0");
        }
        // macOS (Task P3e): Option is Alt, as AC's Alt shortcuts need (Option+I is a dead key on
        // the US layout: with text input on, macOS kept the I for composing and SDL gave no key),
        // while no text box has the keys ([`text_box_has_keys`])
        #[cfg(target_os = "macos")]
        sdl3::hint::set("SDL_MAC_OPTION_AS_ALT", "both");
        let sdl = sdl3::init().map_err(|e| format!("SDL: {e}"))?;
        let video = sdl.video().map_err(|e| format!("SDL video: {e}"))?;
        let mut builder = video.window(title, width, height);
        #[cfg(target_os = "macos")]
        builder.high_pixel_density();
        if windowed {
            builder.position_centered().resizable();
        } else {
            builder.fullscreen();
        }
        let mut window = builder.build().map_err(|e| format!("the window could not be created: {e}"))?;
        keep_density(&window);
        if windowed && f32::from_bits(DENSITY.load(Ordering::Relaxed)) != 1.0 {
            // (macOS: the size asked for was points; AC's is pixels)
            let _ = window.set_size(points(width as i32).round() as u32, points(height as i32).round() as u32);
            let _ = window.set_position(sdl3::video::WindowPos::Centered, sdl3::video::WindowPos::Centered);
        }
        video.text_input().start(&window);
        let pump = sdl.event_pump().map_err(|e| format!("SDL events: {e}"))?;
        let handle = Handle(window.raw() as *mut _);
        let (x, y) = window.position();
        let (w, h) = window.size();
        for (slot, value) in RECT.iter().zip([x, y, w as i32, h as i32].map(|v| px(v as f32))) {
            slot.store(value, Ordering::Relaxed);
        }
        let chain = surface(&window)?;
        println!("window: SDL {} on {}, wgpu: {}", sdl3::version::version(), video.current_video_driver(), chain.adapter);
        println!("{}", setup_line(&video, &window));
        CHAIN.with(|c| *c.borrow_mut() = Some(chain));
        Ok(Window { handle, pump: RefCell::new(pump), window, _video: std::mem::ManuallyDrop::new(video), _sdl: std::mem::ManuallyDrop::new(sdl) })
    }

    /// The client area's size, pixels.
    pub fn client_size(&self) -> (u32, u32) {
        let (w, h) = self.window.size_in_pixels();
        (w.max(1), h.max(1))
    }

    /// Handles the waiting events; returns what happened.
    pub fn pump(&self) -> Vec<Event> {
        let warp = WARP.swap(NO_WARP, Ordering::Relaxed);
        if warp != NO_WARP {
            let (x, y) = ((warp >> 32) as i32 - RECT[0].load(Ordering::Relaxed), warp as i32 - RECT[1].load(Ordering::Relaxed));
            self._sdl.mouse().warp_mouse_in_window(&self.window, points(x), points(y));
        }
        keep_density(&self.window);
        let mut events = Vec::new();
        for event in self.pump.borrow_mut().poll_iter() {
            translate(event, &mut events);
        }
        events
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // a surface left unused must go before its window
        CHAIN.with(|c| c.borrow_mut().take());
        // SDL's video stays up (its display connection open) until the process ends: wgpu's
        // instance holds that display and goes last (the renderer, kgl's device), and its GL
        // backend's eglTerminate on a display SDL had closed crashed on exit under Wayland
    }
}

/// What a tester's log needs of the desktop (Task P3d): each display's mode and scale, the
/// window's scale, and the letters the keyboard's layout puts on the US layout's Q..P keys.
fn setup_line(video: &sdl3::VideoSubsystem, window: &sdl3::video::Window) -> String {
    let own = window.get_display().ok();
    let displays: Vec<String> = video.displays().unwrap_or_default().into_iter().map(|d| {
        let mode = d.get_mode().map_or("?".to_string(), |m| format!("{} x {} at {:.2} Hz", m.w, m.h, m.refresh_rate));
        let mark = if Some(d) == own { " (the window's)" } else { "" };
        format!("{}{mark}: {mode}, scale {}", d.get_name().unwrap_or_default(), d.get_content_scale().unwrap_or(0.0))
    }).collect();
    let row: String = [20, 26, 8, 21, 23, 28, 24, 12, 18, 19].iter().map(|&n| {
        let key = sdl3::keyboard::Scancode::from_i32(n).and_then(|s| sdl3::keyboard::Keycode::from_scancode(s, sdl3::sys::keycode::SDL_KMOD_NONE, false));
        key.and_then(|k| char::from_u32(u32::from(k.to_ll()))).unwrap_or('?')
    }).collect();
    format!("displays: {}; the window: scale {}, {} pixels a point; keyboard: '{row}' on the US layout's QWERTYUIOP", displays.join("; "), window.display_scale(), window.pixel_density())
}

fn surface(window: &sdl3::video::Window) -> Result<Chain, String> {
    #[cfg(target_os = "macos")]
    if log::set_logger(&WgpuLog).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
    let display = window.display_handle().map_err(|e| format!("SDL display: {e}"))?.as_raw();
    let raw_window = window.window_handle().map_err(|e| format!("SDL window: {e}"))?.as_raw();
    let mut d = wgpu::InstanceDescriptor::new_with_display_handle(Box::new(Display(display))).with_env();
    // (wgpu's own reading of the variable needs its `std` feature, which the build leaves off)
    let default = if cfg!(target_os = "macos") { wgpu::Backends::METAL } else { wgpu::Backends::VULKAN | wgpu::Backends::GL };
    d.backends = std::env::var("WGPU_BACKEND").map_or(default, |list| wgpu::Backends::from_comma_list(&list));
    let instance = wgpu::Instance::new(d);
    // SAFETY: the window outlives the surface (`Window` drops an untaken one first; the game
    // drops the chain before the window).
    let surface = unsafe { instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(display), raw_window_handle: raw_window }) }.map_err(|e| format!("wgpu surface: {e}"))?;
    let adapter = pollster(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: false, compatible_surface: Some(&surface), apply_limit_buckets: false }))
        .map_err(|e| format!("wgpu adapter: {e}"))?;
    let info = adapter.get_info();
    let features = crate::render::ac::AcRenderer::wanted_features(adapter.features());
    let (device, queue) = pollster(adapter.request_device(&wgpu::DeviceDescriptor { label: Some("kgl"), required_features: features, required_limits: adapter.limits(), ..Default::default() })).map_err(|e| format!("wgpu device: {e}"))?;
    #[cfg(not(target_os = "macos"))]
    device.on_uncaptured_error(std::sync::Arc::new(|e: wgpu::Error| eprintln!("wgpu error: {e}")));
    #[cfg(target_os = "macos")]
    device.on_uncaptured_error(std::sync::Arc::new(|e: wgpu::Error| eprintln!("wgpu error: {}", describe(&e))));
    crate::render::ac::AcRenderer::give_device(device.clone(), queue.clone(), adapter.features());
    let caps = surface.get_capabilities(&adapter);
    // (a plain 8-bit format: the picture is written as it is, as into Direct3D's R8G8B8A8_UNORM;
    // a driver that lists a 10-bit one first, Rgb10a2Unorm, would round it differently)
    let eight = |f: &wgpu::TextureFormat| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm);
    let format = caps.formats.iter().copied().find(eight).or(caps.formats.iter().copied().find(|f| !f.is_srgb())).or(caps.formats.first().copied()).ok_or("the surface takes no format")?;
    let (w, h) = window.size_in_pixels();
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: w.max(1),
        height: h.max(1),
        present_mode: wgpu::PresentMode::Fifo,
        desired_maximum_frame_latency: 2,
        // opaque where the surface allows it: the frame's alpha is AC's, which Direct3D's window ignores
        // and a Wayland compositor would blend with the desktop behind it
        alpha_mode: if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) { wgpu::CompositeAlphaMode::Opaque } else { caps.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Auto) },
        view_formats: Vec::new(),
        color_space: wgpu::SurfaceColorSpace::Auto,
    };
    surface.configure(&device, &config);
    Ok(Chain { surface, device, queue, config: RefCell::new(config), adapter: format!("{} ({:?}, {:?}, driver {} {})", info.name, info.backend, format, info.driver, info.driver_info) })
}

/// macOS: wgpu's and naga's own warnings and errors (its `log` lines, which say what a refused
/// frame was) go to the game's log.
#[cfg(target_os = "macos")]
struct WgpuLog;

#[cfg(target_os = "macos")]
impl log::Log for WgpuLog {
    fn enabled(&self, meta: &log::Metadata) -> bool {
        meta.level() <= log::Level::Warn && (meta.target().starts_with("wgpu") || meta.target().starts_with("naga"))
    }
    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("wgpu {} ({}): {}", record.level(), record.target(), record.args());
        }
    }
    fn flush(&self) {}
}

/// A wgpu error with every cause under it, on one line.
#[cfg(target_os = "macos")]
fn describe(e: &wgpu::Error) -> String {
    let mut text = e.to_string().replace('\n', " ");
    let mut source = std::error::Error::source(e);
    while let Some(cause) = source {
        text.push_str(&format!(": {cause}"));
        source = cause.source();
    }
    text
}

/// The adapter's and the device's futures: wgpu answers them at once natively.
fn pollster<F: std::future::Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(v) = future.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}

impl Chain {
    /// The window has a new size.
    pub fn resize(&self, width: u32, height: u32) {
        let mut config = self.config.borrow_mut();
        (config.width, config.height) = (width.max(1), height.max(1));
        self.surface.configure(&self.device, &config);
    }

    /// The next picture of the window, drawn by `draw`, then shown. `Ok(false)`: the window
    /// is hidden or the surface had to be made again (no frame shown).
    pub fn present(&self, vsync: bool, draw: impl FnOnce(&wgpu::TextureView, wgpu::TextureFormat)) -> Result<bool, String> {
        let mode = if vsync { wgpu::PresentMode::Fifo } else { wgpu::PresentMode::AutoNoVsync };
        if self.config.borrow().present_mode != mode {
            self.config.borrow_mut().present_mode = mode;
            self.surface.configure(&self.device, &self.config.borrow());
        }
        // macOS (Task P3e): a refused frame's message is caught, to be said in the log
        #[cfg(target_os = "macos")]
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let current = self.surface.get_current_texture();
        #[cfg(target_os = "macos")]
        let caught = pollster(scope.pop());
        let frame = match current {
            wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                #[cfg(target_os = "macos")]
                REFUSED.store(0, Ordering::Relaxed);
                frame
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config.borrow());
                return Ok(false);
            }
            // macOS: the surface is configured again and the frame skipped, as for an outdated
            // one; only many refusals in a row end the drive
            #[cfg(target_os = "macos")]
            wgpu::CurrentSurfaceTexture::Validation if REFUSED.fetch_add(1, Ordering::Relaxed) < 30 => {
                let config = self.config.borrow();
                println!("window: wgpu refused the frame ({}); the surface ({} x {}) is configured again", caught.map_or("no message".to_string(), |e| describe(&e)), config.width, config.height);
                self.surface.configure(&self.device, &config);
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return Ok(false),
            other => return Err(format!("the window gave no picture to draw into ({other:?})")),
        };
        let format = self.config.borrow().format;
        draw(&frame.texture.create_view(&wgpu::TextureViewDescriptor::default()), format);
        self.queue.present(frame);
        Ok(true)
    }
}

/// `GetAsyncKeyState(vk) != 0`: the key (or mouse button) is held.
pub fn key_async(vk: i32) -> bool {
    let held = |vk: usize| KEYS[vk].load(Ordering::Relaxed);
    match vk {
        0x10 => held(0xa0) || held(0xa1),
        0x11 => held(0xa2) || held(0xa3),
        0x12 => held(0xa4) || held(0xa5),
        1..=255 => held(vk as usize),
        _ => false,
    }
}

/// The cursor in screen pixels (the window's place plus the cursor in it: under Wayland the
/// window's place is unknown, so both are the window's own pixels).
pub fn cursor_pos() -> (i32, i32) {
    (RECT[0].load(Ordering::Relaxed) + MOUSE[0].load(Ordering::Relaxed), RECT[1].load(Ordering::Relaxed) + MOUSE[1].load(Ordering::Relaxed))
}

/// Moves the cursor (screen pixels), on the window's thread's next look at its events.
pub fn set_cursor_pos(x: i32, y: i32) {
    WARP.store(((x as i64) << 32) | (y as u32 as i64), Ordering::Relaxed);
}

/// The window's rectangle in screen pixels: left, top, right, bottom.
pub fn window_rect(_window: isize) -> [i32; 4] {
    let [x, y, w, h] = [0, 1, 2, 3].map(|i| RECT[i].load(Ordering::Relaxed));
    [x, y, x + w, y + h]
}

/// The screen's size (right edge, height), as the orbit cameras read it: the window's own.
pub fn screen_size() -> (i32, i32) {
    let [_, _, right, bottom] = window_rect(0);
    (right, bottom)
}

/// macOS: whether a text box of the GUI has the keys now (the chat's, a Python app's), told once a
/// frame. While one has, Option is Option again (macOS composes accented letters and the box gets
/// them); else it is Alt, for AC's Alt shortcuts. SDL reads its hint again when it changes.
#[cfg(target_os = "macos")]
pub fn text_box_has_keys(has: bool) {
    static HAS: AtomicBool = AtomicBool::new(false);
    if HAS.swap(has, Ordering::Relaxed) != has {
        sdl3::hint::set("SDL_MAC_OPTION_AS_ALT", if has { "none" } else { "both" });
    }
}

/// `ShowCursor`'s display counter: the cursor shows while it is not negative.
static CURSOR_COUNT: AtomicI32 = AtomicI32::new(0);

/// Win32's `ShowCursor`: one up or down on the display counter, which is returned; SDL shows
/// or hides the cursor to match. On the window's thread only.
pub fn show_cursor(show: bool) -> i32 {
    let count = CURSOR_COUNT.fetch_add(if show { 1 } else { -1 }, Ordering::Relaxed) + if show { 1 } else { -1 };
    // SAFETY: plain SDL calls on the thread that made the window.
    unsafe {
        if count >= 0 {
            sdl3::sys::mouse::SDL_ShowCursor();
        } else {
            sdl3::sys::mouse::SDL_HideCursor();
        }
    }
    count
}

/// Whether the cursor shows (the display counter is not negative).
pub fn cursor_shown() -> bool {
    CURSOR_COUNT.load(Ordering::Relaxed) >= 0
}

fn set_key(vk: u32, down: bool) {
    if let Some(slot) = KEYS.get(vk as usize) {
        slot.store(down, Ordering::Relaxed);
    }
}

fn translate(event: SdlEvent, out: &mut Vec<Event>) {
    match event {
        SdlEvent::Quit { .. } => out.push(Event::Close),
        SdlEvent::Window { win_event, .. } => match win_event {
            WindowEvent::CloseRequested => out.push(Event::Close),
            WindowEvent::FocusGained => out.push(Event::Focus(true)),
            WindowEvent::FocusLost => {
                for key in &KEYS {
                    key.store(false, Ordering::Relaxed);
                }
                out.push(Event::Focus(false));
            }
            WindowEvent::PixelSizeChanged(w, h) if w > 0 && h > 0 => out.push(Event::Resize(w as u32, h as u32)),
            WindowEvent::Moved(x, y) => {
                RECT[0].store(px(x as f32), Ordering::Relaxed);
                RECT[1].store(px(y as f32), Ordering::Relaxed);
            }
            WindowEvent::Resized(w, h) => {
                RECT[2].store(px(w as f32), Ordering::Relaxed);
                RECT[3].store(px(h as f32), Ordering::Relaxed);
            }
            _ => {}
        },
        SdlEvent::KeyDown { scancode: Some(scancode), repeat, .. } => {
            let vk = layout_key(scancode);
            // (WM_CHAR's control characters, which typing in AC's text boxes reads; they repeat)
            if let Some(c) = match vk {
                0x08 => Some(8),
                0x09 => Some(9),
                0x0d => Some(13),
                0x1b => Some(27),
                _ => None,
            } {
                out.push(Event::Char(c));
            }
            if vk == 0 || repeat {
                return;
            }
            set_key(vk, true);
            // WM_KEYDOWN names Shift, Ctrl and Alt without their side
            let key = match vk {
                0xa0 | 0xa1 => 0x10,
                0xa2 | 0xa3 => 0x11,
                0xa4 | 0xa5 => 0x12,
                other => other,
            };
            out.push(Event::Key { key, left_ctrl: key_async(0xa2), right_ctrl: key_async(0xa3), alt: key_async(0x12), shift: key_async(0x10) });
        }
        SdlEvent::KeyUp { scancode: Some(scancode), .. } => set_key(layout_key(scancode), false),
        SdlEvent::TextInput { text, .. } => {
            let mut units = [0u16; 2];
            for c in text.chars().filter(|c| !c.is_control()) {
                for unit in c.encode_utf16(&mut units).iter() {
                    out.push(Event::Char(*unit as u32));
                }
            }
        }
        SdlEvent::MouseMotion { x, y, .. } => out.push(mouse(x, y, MouseAction::Move)),
        SdlEvent::MouseButtonDown { mouse_btn, x, y, .. } | SdlEvent::MouseButtonUp { mouse_btn, x, y, .. } => {
            let down = matches!(event, SdlEvent::MouseButtonDown { .. });
            let (vk, button) = match mouse_btn {
                MouseButton::Left => (1, Some(0)),
                MouseButton::Right => (2, Some(1)),
                MouseButton::Middle => (4, None),
                _ => (0, None),
            };
            set_key(vk, down);
            if let Some(button) = button {
                out.push(mouse(x, y, if down { MouseAction::Down(button) } else { MouseAction::Up(button) }));
            }
        }
        SdlEvent::MouseWheel { y, mouse_x, mouse_y, .. } => out.push(mouse(mouse_x, mouse_y, MouseAction::Wheel((y * 120.0) as i32))),
        _ => {}
    }
}

fn mouse(x: f32, y: f32, action: MouseAction) -> Event {
    // (Linux: the density is 1, and `px` of a whole number is `as i32` of it; SDL's positions
    // there are whole pixels)
    let (x, y) = if f32::from_bits(DENSITY.load(Ordering::Relaxed)) == 1.0 { (x as i32, y as i32) } else { (px(x), px(y)) };
    MOUSE[0].store(x, Ordering::Relaxed);
    MOUSE[1].store(y, Ordering::Relaxed);
    Event::Mouse { x, y, action }
}

/// The key's virtual-key code under the keyboard's layout: [`virtual_key`] with the character
/// the layout gives the key without modifiers (not SDL's own keycode options, which make Latin
/// letters of a Cyrillic layout and digits of a French one: Windows keeps those by place too).
fn layout_key(scancode: sdl3::keyboard::Scancode) -> u32 {
    let key = sdl3::keyboard::Keycode::from_scancode(scancode, sdl3::sys::keycode::SDL_KMOD_NONE, false).map_or(0, |k| u32::from(k.to_ll()));
    virtual_key(scancode as u32, key)
}

/// Windows' virtual-key code of a USB scancode (SDL's) whose key gives the character `key` (0:
/// none): a German keyboard's Z is VK_Z, a French one's A and M VK_A and VK_M, as on Windows,
/// where letters and `,` `.` `-` `+` are named by their character on every layout and the other
/// keys by place (Microsoft's VK_OEM_* list). 0: no key.
/// shortcut: a Latin layout that moves other punctuation (Dvorak, the German `#`) keeps the US
/// place's code for it, so two keys can share one; upgrade if a tester's layout needs it.
fn virtual_key(scancode: u32, key: u32) -> u32 {
    match char::from_u32(key).unwrap_or('\0') {
        c @ 'a'..='z' => return 0x41 + (c as u32 - 'a' as u32),
        ',' => return 0xbc,
        '.' => return 0xbe,
        '-' => return 0xbd,
        '+' => return 0xbb,
        _ => {}
    }
    match scancode {
        4..=29 => 0x41 + scancode - 4,      // A..Z
        30..=38 => 0x31 + scancode - 30,    // 1..9
        39 => 0x30,                         // 0
        40 => 0x0d,                         // Return
        41 => 0x1b,                         // Escape
        42 => 0x08,                         // Backspace
        43 => 0x09,                         // Tab
        44 => 0x20,                         // Space
        45 => 0xbd,                         // -
        46 => 0xbb,                         // =
        47 => 0xdb,                         // [
        48 => 0xdd,                         // ]
        49 | 50 => 0xdc,                    // backslash, the non-US #
        51 => 0xba,                         // ;
        52 => 0xde,                         // '
        53 => 0xc0,                         // `
        54 => 0xbc,                         // ,
        55 => 0xbe,                         // .
        56 => 0xbf,                         // /
        57 => 0x14,                         // Caps Lock
        58..=69 => 0x70 + scancode - 58,    // F1..F12
        70 => 0x2c,                         // Print Screen
        71 => 0x91,                         // Scroll Lock
        72 => 0x13,                         // Pause
        73 => 0x2d,                         // Insert
        74 => 0x24,                         // Home
        75 => 0x21,                         // Page Up
        76 => 0x2e,                         // Delete
        77 => 0x23,                         // End
        78 => 0x22,                         // Page Down
        79 => 0x27,                         // Right
        80 => 0x25,                         // Left
        81 => 0x28,                         // Down
        82 => 0x26,                         // Up
        83 => 0x90,                         // Num Lock
        84 => 0x6f,                         // keypad /
        85 => 0x6a,                         // keypad *
        86 => 0x6d,                         // keypad -
        87 => 0x6b,                         // keypad +
        88 => 0x0d,                         // keypad Enter
        89..=97 => 0x61 + scancode - 89,    // keypad 1..9
        98 => 0x60,                         // keypad 0
        99 => 0x6e,                         // keypad .
        100 => 0xe2,                        // the non-US backslash
        104..=115 => 0x7c + scancode - 104, // F13..F24
        224 => 0xa2,                        // left Ctrl
        225 => 0xa0,                        // left Shift
        226 => 0xa4,                        // left Alt
        227 => 0x5b,                        // left Windows key
        228 => 0xa3,                        // right Ctrl
        229 => 0xa1,                        // right Shift
        230 => 0xa5,                        // right Alt
        231 => 0x5c,                        // right Windows key
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn scancodes_give_windows_virtual_keys() {
        // A, Z, 1, 0, F1, F12, keypad 0 and 9, left Ctrl, right Shift
        let pairs = [(4, 0x41), (29, 0x5a), (30, 0x31), (39, 0x30), (58, 0x70), (69, 0x7b), (98, 0x60), (97, 0x69), (224, 0xa2), (229, 0xa1)];
        for (scancode, vk) in pairs {
            assert_eq!(super::virtual_key(scancode, 0), vk, "{scancode}");
        }
        // the US layout: the same; German: Y and Z swapped, `-` where the US `/` is; French: A
        // and Q, Z and W, M where the US `;` is, `,` where the US M is, `&` on 1 still VK_1;
        // Russian: Ф on the US A's key is VK_A, by place
        let keyed = [(4, 'a', 0x41), (28, 'z', 0x5a), (29, 'y', 0x59), (56, '-', 0xbd), (20, 'a', 0x41), (4, 'q', 0x51), (26, 'z', 0x5a), (51, 'm', 0x4d), (16, ',', 0xbc), (30, '&', 0x31), (4, 'ф', 0x41)];
        for (scancode, key, vk) in keyed {
            assert_eq!(super::virtual_key(scancode, key as u32), vk, "{scancode} {key}");
        }
        super::set_key(0xa3, true);
        assert!(super::key_async(0x11) && super::key_async(0xa3) && !super::key_async(0xa2));
        super::set_key(0xa3, false);
    }
}
