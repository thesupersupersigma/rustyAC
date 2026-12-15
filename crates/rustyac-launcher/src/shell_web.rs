// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Assetto Corsa's launcher (AssettoCorsa.exe, Kunos Simulazioni).

//! What the launcher's window off Windows does the same way on WebKitGTK (`shell_gtk.rs`, Linux) and
//! WKWebView (`shell_mac.rs`, macOS): the launcher's options, the theme's address, the scripts the page
//! starts with, the bridge's server on this computer and the game-files chooser's page. Nothing here
//! knows the window's toolkit: the shells hand it the way to reach their main thread.

use std::io::Write;
use std::path::PathBuf;

use rustyac_content::imports::{Layers, Remembered};
use rustyac_content::required::Lists;

use crate::bridge::Answer;
use crate::net;

/// How the launcher is started (as on Windows).
pub struct Options {
    pub ac_root: String,
    pub docs: String,
    pub game: PathBuf,
    pub game_args: Vec<String>,
    pub player_name: String,
    pub player_cfg: Option<PathBuf>,
    pub script: Option<Vec<String>>,
    pub log: Option<PathBuf>,
    pub offscreen: Option<(i32, i32)>,
    pub lobby: Option<String>,
}

/// The theme's `index.html` as a URL: a path off Windows starts with `/` already.
pub fn file_url(path: &str) -> String {
    net::uri_path(path).replacen("file:////", "file:///", 1)
}

/// The theme's page, always `acfile://game/<path>` (a host: wry refuses an empty one), never
/// `file://`: WebKit would read the disk itself, with its letter case, and the theme asks for
/// `modules/Profile/Profile.html` where Steam's files are `modules/profile/profile.html` (issue
/// #5); the launcher's files ignore the case, and read a zip and extra roots too. The bridge's
/// absolute paths in the page (`/…/skins/x/livery.png`) then resolve to the same scheme.
pub fn theme_url(path: &str) -> String {
    file_url(path).replacen("file:///", "acfile://game/", 1)
}

/// An `acfile://` file's type, by its extension (lower case).
pub fn mime(ext: &str) -> &'static str {
    match ext {
        "html" | "htm" => "text/html",
        "js" => "text/javascript",
        "css" => "text/css",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ttf" | "otf" | "woff" | "woff2" => "font/ttf",
        "ogg" | "ogv" => "video/ogg",
        "mp3" => "audio/mpeg",
        "txt" | "ini" => "text/plain",
        _ => "application/octet-stream",
    }
}

/// The shipped required-files lists: `required/` beside the program (the macOS app's
/// `Contents/Resources`).
pub fn shipped_lists() -> Option<Lists> {
    let folder = rustyac_content::install::shipped_folder()?.join("required");
    Lists::load(&folder).ok()
}

/// Script errors and console lines back to the shell, for the log: to the bridge's server
/// ([`xhr_js`]'s `__acPost`), as wry's `window.ipc` drops every message of a `file://` page (it
/// makes an `http::Request` of the page's address, and `http` refuses `file:///...`).
pub const REPORT_JS: &str = "(function(){var post=function(k,m){try{window.__acPost(k+' '+m)}catch(e){}};window.__acReport=post;\
window.addEventListener('error',function(e){post('error',e.message+' @ '+e.filename+':'+e.lineno)});\
window.addEventListener('unhandledrejection',function(e){post('error','unhandled rejection '+e.reason)});\
['log','warn','error'].forEach(function(l){var o=console[l];console[l]=function(){post('console.'+l,Array.prototype.map.call(arguments,String).join(' '));return o.apply(console,arguments)}});})();";

/// The page's requests to the bridge from its XMLHttpRequests: WebKitGTK (and WKWebView) give a
/// custom scheme no synchronous loads, and the theme makes many (`async: false`), so they go to
/// [`serve_bridge`]'s server on this computer instead. `http://ac/...` is CEF's `ac://` POST
/// (`OnBeforeResourceLoad`). Other `ac://` loads (a picture, say) stay on the scheme. The
/// synchronous ones go to a port of their own: WebKit counts its connections per host and port,
/// and ends a synchronous request after 10 s, so one must not wait behind the theme's ~2,500
/// asynchronous `getskinmeta` on a slow disk. The listings ([`crate::bridge::Bridge::listing`],
/// answered one at a time) go to a third: WebKit opens at most 6 connections to a port, so six
/// waiting behind a 2-minute `listseries` would hold up every other asynchronous request (a
/// click's `setsetting`).
pub fn xhr_js([port, sync_port, list_port]: [u16; 3], token: &str) -> String {
    let lists = format!("{:?}", crate::bridge::LISTINGS);
    // a send that throws (a failed synchronous load) goes to the log with its URL
    format!("(function(){{var o=XMLHttpRequest.prototype.open,s=XMLHttpRequest.prototype.send,b='http://127.0.0.1:{port}/{token}/',bs='http://127.0.0.1:{sync_port}/{token}/',bl='http://127.0.0.1:{list_port}/{token}/',L={lists};XMLHttpRequest.prototype.open=function(m,u,a){{if(typeof u=='string'){{if(u.indexOf('http://ac/')==0)u='ac://'+u.substring(10);if(u.indexOf('ac://')==0){{var r=u.substring(5),l=L.indexOf(r.split(/[\\/?#]/)[0].toLowerCase())>=0&&/[?&]async=true(?:[&#]|$)/i.test(r);arguments[1]=(a===false?bs:l?bl:b)+r;this.__acUrl=u}}}}return o.apply(this,arguments)}};window.__acPost=function(m){{navigator.sendBeacon(bs+'__report',m)}};XMLHttpRequest.prototype.send=function(){{var u=this.__acUrl;if(u)this.addEventListener('loadend',function(){{if(this.status!==200&&window.__acReport)__acReport('error','XMLHttpRequest '+u+': status '+this.status)}});try{{return s.apply(this,arguments)}}catch(e){{window.__acReport&&__acReport('error','XMLHttpRequest '+this.__acUrl+': '+e.name+' '+e.message);throw e}}}}}})();")
}

/// A random token for the bridge's paths (the system's random bytes, as hex).
fn random_token() -> String {
    use std::io::Read;
    let mut bytes = [0u8; 16];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes)).is_err() {
        // never a fixed token: the clock and this process at the least
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        bytes = (t ^ (u128::from(std::process::id()) << 64)).to_le_bytes();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Where an answer of the bridge goes (from any thread).
pub type Reply = Box<dyn FnOnce(Answer) + Send>;

/// What [`serve_bridge`]'s threads hand to the shell's main thread.
pub struct BridgeHooks {
    /// Runs a closure on the main thread (GLib's idle, GCD's main queue).
    pub post: fn(Box<dyn FnOnce() + Send>),
    /// A beacon of [`REPORT_JS`] (`error ...`, `console.log ...`), on the main thread.
    pub report: fn(String),
    /// An `ac://` request (its URL, POST text, whether the page waits for it), on the main thread;
    /// the answer goes to the reply, from any thread.
    pub call: fn(String, Option<String>, bool, Reply),
}

/// A small HTTP server on 127.0.0.1 (a free port, a random token in every path) that hands each
/// request to the main thread's bridge and writes its answer back. Three ports ([`xhr_js`]: the
/// asynchronous requests', the synchronous ones' and the listings'), and the token.
pub fn serve_bridge(hooks: BridgeHooks) -> std::io::Result<([u16; 3], String)> {
    use std::io::{BufRead, BufReader, Read};
    let bind = || std::net::TcpListener::bind(("127.0.0.1", 0));
    let listeners = [bind()?, bind()?, bind()?];
    let ports = [listeners[0].local_addr()?.port(), listeners[1].local_addr()?.port(), listeners[2].local_addr()?.port()];
    let token = random_token();
    let BridgeHooks { post, report, call } = hooks;
    for (sync, listener) in [false, true, false].into_iter().zip(listeners) {
        let prefix = format!("/{token}/");
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let prefix = prefix.clone();
                std::thread::spawn(move || -> std::io::Result<()> {
                    stream.set_nodelay(true)?;
                    let mut reader = BufReader::new(stream.try_clone()?);
                    let mut line = String::new();
                    reader.read_line(&mut line)?;
                    let mut parts = line.split_whitespace();
                    let (method, target) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
                    let mut length = 0usize;
                    loop {
                        let mut header = String::new();
                        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
                            break;
                        }
                        if let Some((k, v)) = header.split_once(':') {
                            if k.trim().eq_ignore_ascii_case("content-length") {
                                length = v.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                    let mut body = vec![0; length.min(64 << 20)];
                    reader.read_exact(&mut body)?;
                    let mut out = stream;
                    let cors = "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: *\r\nCache-Control: no-store\r\nConnection: close\r\n";
                    let Some(rest) = target.strip_prefix(&prefix) else {
                        return out.write_all(format!("HTTP/1.1 403 Forbidden\r\n{cors}Content-Length: 0\r\n\r\n").as_bytes());
                    };
                    if rest == "__report" {
                        let line = String::from_utf8_lossy(&body).into_owned();
                        post(Box::new(move || report(line)));
                        return out.write_all(format!("HTTP/1.1 204 No Content\r\n{cors}Content-Length: 0\r\n\r\n").as_bytes());
                    }
                    if method == "OPTIONS" {
                        return out.write_all(format!("HTTP/1.1 204 No Content\r\n{cors}Content-Length: 0\r\n\r\n").as_bytes());
                    }
                    let url = format!("ac://{rest}");
                    let body = (method == "POST").then(|| String::from_utf8_lossy(&body).into_owned());
                    let (tx, rx) = std::sync::mpsc::channel::<Answer>();
                    let (asked, shown) = (std::time::Instant::now(), url.clone());
                    // on the main loop's thread, where the app is
                    post(Box::new(move || call(url, body, sync, Box::new(move |answer| drop(tx.send(answer))))));
                    let answer = rx.recv().unwrap_or_else(|_| Answer { mime: "text/plain".into(), ok: false, body: Vec::new() });
                    if asked.elapsed().as_secs() >= 5 {
                        // WebKit ends a synchronous request after 10 s: what kept one waiting
                        eprintln!("bridge: {shown} answered after {:.1} s", asked.elapsed().as_secs_f64());
                    }
                    // one write: headers and body apart would wait on the delayed ACK (Nagle)
                    let mut all = format!("HTTP/1.1 200 OK\r\n{cors}Content-Type: {}; charset=utf-8\r\nContent-Length: {}\r\n\r\n", answer.mime, answer.body.len()).into_bytes();
                    all.extend_from_slice(&answer.body);
                    out.write_all(&all)
                });
            }
        });
    }
    Ok((ports, token))
}

/// The URL of an `ac://` request as the bridge takes it: its host lower case, as Chromium (the
/// launcher's CEF, WebView2) spells it, and an empty path `/` (`ac://uimessage?msg=` is
/// `ac://uimessage/?msg=` there too).
pub fn bridge_url(url: String) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) => {
            let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
            let slash = if rest[end..].starts_with('/') { "" } else { "/" };
            format!("{scheme}://{}{slash}{}", rest[..end].to_ascii_lowercase(), &rest[end..])
        }
        None => url,
    }
}

/// A choice that opens: its layers, and the base game's check's warning (missing files named).
pub type Checked = (Layers, Option<String>);

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// rustyAC's own page for the choice of the game's files (not the launcher's).
pub fn chooser_page(choice: &Remembered, status: &Result<Checked, String>) -> String {
    let (line, ok) = match status {
        Ok((layers, None)) => (format!("Assetto Corsa found in <b>{}</b>. {} cars and {} tracks.", escape(&choice.root.as_ref().map(|p| p.display().to_string()).unwrap_or_default()), layers.ids("cars").len(), layers.ids("tracks").len()), true),
        Ok((_, Some(warning))) => (format!("{}. If this is your Assetto Corsa all the same, <b>Continue anyway</b> uses it as it is (not asked again for this folder).", escape(warning)), true),
        Err(why) => (escape(why), false),
    };
    let warned = matches!(status, Ok((_, Some(_))));
    let extra: String = choice.extra.iter().enumerate().map(|(i, p)| format!("<li><span>{}</span><button onclick=\"post('remove {i}')\">Remove</button></li>", escape(&p.display().to_string()))).collect();
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>rustyAC: the game files</title><style>\
:root{{--bg:#16181c;--panel:#20242a;--text:#e8e8e8;--dim:#9aa0a8;--accent:#e0a030;--bad:#e06050}}\
body{{margin:0;background:var(--bg);color:var(--text);font:15px/1.45 system-ui,sans-serif}}main{{max-width:680px;margin:0 auto;padding:24px 16px}}\
h1{{font-size:22px;margin:0 0 16px}}section{{background:var(--panel);border-radius:8px;padding:16px;margin-bottom:16px}}h2{{font-size:17px;margin:0 0 10px}}\
p.status{{margin:0 0 12px;overflow-wrap:anywhere}}p.bad{{color:var(--bad)}}p.note{{color:var(--dim);margin:0 0 10px}}ul{{list-style:none;padding:0;margin:0 0 10px}}\
li{{display:flex;gap:10px;align-items:center;justify-content:space-between;margin:6px 0;word-break:break-all}}\
button{{background:#2e343c;color:var(--text);border:1px solid #444b55;border-radius:6px;padding:6px 14px;font:inherit;cursor:pointer}}\
button:hover,button:focus-visible{{border-color:var(--accent)}}button.primary{{background:var(--accent);color:#111;border-color:var(--accent)}}button:disabled{{opacity:.4;cursor:default}}\
.bar{{display:flex;gap:10px;flex-wrap:wrap}}</style></head><body><main><h1>Assetto Corsa's game files</h1>\
<section><h2>The game</h2><p class=\"status{bad}\" role=\"status\">{line}</p><div class=\"bar\"><button onclick=\"post('root-folder')\">Change… (a folder)</button><button onclick=\"post('root-zip')\">Change… (a zip)</button></div></section>\
<section><h2>Extra cars and tracks</h2><p class=\"note\">Folders or zips with cars and / or tracks, read where they are, added to the game's own.</p><ul>{extra}</ul>\
<div class=\"bar\"><button onclick=\"post('add-folder')\">Add a folder…</button><button onclick=\"post('add-zip')\">Add a zip…</button></div></section>\
<div class=\"bar\"><button class=\"primary\" onclick=\"post('continue')\"{disabled}>{go}</button></div></main>\
<script>function post(m){{window.ipc.postMessage(m)}}</script></body></html>",
        bad = if ok && !warned { "" } else { " bad" },
        go = if warned { "Continue anyway" } else { "Continue" },
        disabled = if ok { "" } else { " disabled" },
    )
}
