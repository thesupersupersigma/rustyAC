// SPDX-License-Identifier: GPL-3.0-or-later
include!("../../packaging/version_res.rs");

fn main() {
    version_res("rustyac", "rustyac.exe", "rustyAC");
    // `sdl_native`: the native game on SDL3 and wgpu (Linux, Task P3a; macOS, Task P3e), the
    // `wgpu` feature on one of those systems. What only one of them has keeps its `target_os`
    // (Linux: evdev, lg4ff's lights, `/dev/shm`). Not `unix`: that takes in the BSDs and WASI too.
    println!("cargo::rustc-check-cfg=cfg(sdl_native)");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if matches!(os.as_str(), "linux" | "macos") && std::env::var_os("CARGO_FEATURE_WGPU").is_some() {
        println!("cargo::rustc-cfg=sdl_native");
    }
}
