# Native builds beyond Windows x64 (Task P1, spike)

macOS (Apple Silicon, Intel), Linux (x64, ARM) and Windows on ARM: what stands in the way, what
already gives the same bits, and the order to build it in. A spike: no game code changed, no
version. The only code is the manual workflow `.github/workflows/platforms.yml`.

**What differs between the systems** (Windows, Linux, macOS, the browser), one row each with why
and the plan: [platform_differences.md](platform_differences.md).

## Resume here

- P1 done: the inventory (section 2), the workflow (section 3), the bit-exactness section (4), the
  game files, FMOD and Python decisions (5 to 7), the plan (8).
- P2 done (section 10): run 1 read (3.3), the workflow counts skipped goldens, the physics, ODE,
  maths and net goldens are identical on x86 Linux and on ARM under QEMU, the NaN sign audit
  (nothing reads it), and `rustyac-audio` and `rustyac-game --features wgpu` build off Windows.
- Next: Super merges and reruns the workflow (10.5); its rows should match section 3.4. Then P3,
  the native game from section 8's L1, starting with the list in 10.4.
- **P3 (Task P3a, branch `web`): done (section 11).** L1 (11.2), L2 + L3 (11.3, 11.4), the frame
  check against the page's Full mode, the physics dumps and quitting (11.5).
- **P3b (branch `web`), section 12:** L4 done (12.1: pads, wheels, force feedback on SDL3, proved
  against kernel devices made with `uinput`). L5 done (12.2: `/dev/shm`, pages byte-identical to
  Windows'). L6's sound done (12.3: FMOD Engine 2.03 native, call logs identical to the page's on
  the 18 drives and to the game's on the 3 end-to-end rows), its licence text and required-files
  list too, split into the base game and one list per DLC (12.3). **P3b done**; next is L7 (12.4).
- **P3c (branch `web`), section 13:** L7 done (13.1 imports, zip, the lists' checks; 13.2 the
  launcher on wry with the chooser; 13.3 the page's synchronous requests never wait on a listing,
  letter case, every read of AC's folder through `vfs`, `quickrace` against fresh Windows gold).
  L8's pieces done (13.4 the tar.gz and `release.yml`'s Linux job, runnable by hand as "Linux
  only", 13.5 the tester's kit), the tester's pack done and proved on WSL (13.6, with five fixes),
  Resume 2's answers (13.7), Resume 3 (13.8: the required-files lists from Steam's own depot
  manifests, the test pack stored, the seven other scripts and the transcripts on Linux against
  fresh Windows gold, a failed base check now a warning with **Continue anyway**), Resume 4 (13.9:
  the click stall was WebKit's 6 connections to a port held by slow listings; listings now have a
  port of their own, raceweekend and quickrace 3 of 3), Resume 5 (13.11: the tester's round 1, the
  G29's pedals on Linux and force feedback fixed, `--ffb-test`, round 2's update; the binding page not
  built, about 2 sessions). **Resume at 13.10**: round 2's archive.
- **W5 (branch `web`), section 14:** partial imports in the browser and the Windows launcher: a
  folder or zip of cars and / or tracks only is added over the preview pack, the player's folder or
  the install, never replacing it.
- **P3d (branch `web`), section 15:** each tester round is one whole file (`TEST_ROUND=`), round
  2 built and proved; `docs/platform_differences.md`; the Linux gap hunt (the keyboard layouts and
  the surface fixed, glibc 2.43 found, `linux_check.sh` records the tester's setup). Resume 1
  (15.6): the programs need glibc 2.35 at most. Resume 2 (15.6): CI's own file proved, round 3 made
  from it. **Resume at 15.5** (round 2's archive).
- **F1 (branch `web`), section 18:** force feedback as AC: on, no cap (`--ffb-cap` / `--no-ffb`
  opt in), the soft lock and the system file's settings ported, the chain held against the game's
  own `SetParameters` over a strong drive (Windows and Linux, the kernel's uploads up to full strength); K1's question answered (the AI
  driver of `INPUT_METHOD=AI` loses its aid with AUTO_CLUTCH=0, fixed). Done; the damper effect is next.
- **F2 (branch `web`), section 19:** the damper and the post-processor. Done.
- **R3 (branch `web`, v1.1.7), sections 20 and 21:** ENABLE_GYRO and `[LOW_SPEED_FF]` read from the file; Linux on
  the release (CI's file proved on a new `rustyac-2204`, kept). Done. **Next for wheels:** the rev LEDs (Logitech's
  escape in `InputDevice::setG27Leds` 0x14023fb80, every 51st call; `FanatecUpdater` 0x140099f70 / 0x14009a610 over
  Fanatec's SDK), their own task.
- **F3 (branch `web`), section 22:** the rev lights. Logitech done (22.1: the escape on Windows, `hid-lg4ff`'s
  lights on Linux; one call in 52, not every 51st). Fanatec's `FanatecUpdater` ported and proven against the game on a
  stand-in SDK (22.2). **Resume at 22.3:** the SDK's own side, then Linux, then the game making the updater.
- **P3e (branch `macos`), section 23:** macOS on Super's Intel MacBook Pro. Part 0 (23.1: AC's folder on the
  Windows partition is WOF-compressed, unreadable here; the tester's pack instead) and Part 1 (23.2: the game on
  Metal with sound, Retina, shared memory, no App Nap, CrossOver / Whisky bottles) done. Session 2: Part 2 (23.4,
  the launcher on WKWebView) and Part 3 (23.5, the tests and the replays against Windows) done. Session 3: Part 4
  (23.7, the universal app, Gatekeeper, `release.yml`'s `macos` job), Part 5 (23.8, the tester round, built and sent
  to nobody) and Part 6 (23.9) done. **Resume at 23.10.**

## 1. Plain-English summary

rustyAC already builds off Windows today, but only as the **replay runner**: `src/main.rs`
compiles a `--replay <file> --headless` program on any target that isn't Windows, the same one
the WASI build is. Everything a player sees is behind `cfg(windows)`: the window, Direct3D 11,
the devices, the sound DLLs, Python, the launcher's WebView2 and the shared memory.

The good news is that the browser already did most of the hard part. Its Full mode runs AC's own
renderer on **wgpu** (`kgl_wgpu.rs`), which is Vulkan on Linux and Metal on macOS natively. It
plays AC's banks on **FMOD 2.03**, and its physics is **proven bit for bit** against the desktop.
A native build is mostly plumbing around code that exists: a window and input layer (SDL3), the
wgpu surface, FMOD's native libraries, `wry` for the launcher, and the game-files chooser. The
first Linux x64 build is about **9 sessions**, and macOS Apple Silicon adds about **2**. The other
targets are small after that.

The physics gives the same bits on every target, because it runs AC's maths in plain Rust
(including the FMA3 paths, through a correctly rounded software `fma`). Where there is no
`rcpps` instruction it uses Intel's `rcpps` table. Task P2 checked this: every physics, ODE, net
and maths golden gives the game's bits on x86 Linux and on ARM Linux under QEMU, with the real
car and track files. **The sign of a NaN** made by an invalid operation (negative on x86,
positive on ARM) does differ, but nothing in the drive reads it, so only the proofs' compares need
to treat NaNs as equal, which they already do. A replay on a real Apple Silicon Mac is the last
check.

## 2. The Windows-only inventory

Sizes are lines of code today, and the estimate is the work to make each piece cross-platform
(one session is about one Opus session).

| Piece (crate: files) | Windows-only because | Replacement | Size |
|---|---|---|---|
| Game loop and window (game: `desktop.rs` 3,056, `window.rs` 225, `mouse_hider.rs` 161, `cli.rs` 1,361) | Win32 window, message loop and cursor; `cli`, `conditions`, `identity`, `join`, `gateway`, `ai_record`, `achievements` are gated only because they sit next to it (Documents via `USERPROFILE`, backslash paths) | **SDL3** (`sdl3` crate, zlib licence): window, keyboard, mouse. Split `desktop.rs` into a portable loop plus a small platform layer, and ungate the portable modules | 2 sessions |
| Renderer, Direct3D 11 (render: `kgl.rs` 1,078, `shader.rs` 510, `texture.rs` 378, `post.rs` 459, `fw1.rs` 1,015 DirectWrite; game: `render/mod.rs` 1,149 debug view, `font.rs`, `models.rs`, `picture.rs`) | D3D11, DXGI, DirectWrite | **The browser's Full mode path**: `kgl_wgpu.rs` (2,077, already done) plus `fw1_wgpu.rs`/`ttf.rs` text. Natively it needs a wgpu surface on the SDL window, present and resize. The D3D11 debug view is left out (Full only) | 1 session |
| Post-processing, YEBIS (render: `yebis*.rs` ~6,000) | Its draws are on D3D11 only (not in the browser either) | Port the 8+ draws to `kgl_wgpu` once, for native **and** the browser | 2–3 sessions, after the first build |
| Pads (game: `input/pad.rs` 831, `input/live.rs` 403) | XInput, raw input | **SDL3 gamepad** (Xbox layout, the same as XInput's) with rumble | 0.5 session |
| Wheels and force feedback (game: `input/dinput.rs` 377, the portable `wheel.rs` 719 stays) | DirectInput 8 | **SDL3 joystick + haptic** (constant force, as AC's FFB uses). gilrs has no wheel FFB. Linux: wheels with kernel drivers (Logitech, Fanatec via hid-fanatecff, Moza and Simagic via hid-pidff). macOS: best effort, few wheels have drivers | 1 session, then tests on Super's wheel under Linux |
| Physics thread timer (game: `timer.rs` 99, `physics_thread.rs` 827) | QPC, `timeBeginPeriod`, thread priority | `std::time::Instant` plus a sleep-then-spin wait. Timing never touches bits | 0.3 session |
| Shared memory, SimHub etc. (game: `shm.rs` 329) | `CreateFileMapping("Local\acpmf_*")` | **Keep, change**: POSIX `shm_open("/acpmf_physics")` etc. with the same layouts (Linux `/dev/shm`, the place Proton bridges like simshmbridge use). SimHub itself is Windows-only; Linux dashboards read `/dev/shm` | 0.3 session |
| Sound (audio: `fmod/raw.rs` loader; game: `audio.rs` 994, its sink gated) | `LoadLibraryExW` of AC's **FMOD 1.08.12** Windows DLLs | **FMOD Engine 2.03 native libraries** (`libfmod`/`libfmodstudio` `.so`/`.dylib`), shipped (section 6). The 1.08 to 2.03 differences are already bridged for the browser in `fmod/web.rs` (220): the same mapping over the C ABI, loaded with `libloading` (already a dependency). AC's two DSP plug-ins (`dsp/`) are left out, as in the browser | 1 session |
| Python apps (python: the whole crate, 2,220, `#![cfg(windows)]`) | Loads AC's `python33.dll` | **Leave out first** (as the browser does). Later: our own CPython 3.3 build per target (section 7), `dlopen` of the same 28 functions | 0.3 session binding + 2 sessions of CPython builds, later |
| Launcher (launcher: `shell.rs` 853, `sys.rs` 129, `webview2-com`) | WebView2 | **`wry`** (MIT/Apache): WKWebView on macOS, WebKitGTK on Linux (the player installs `libwebkit2gtk-4.1`). The ported bridge (`bridge.rs` 1,090 and the rest) is already portable | 1 session |
| Finding AC (content: `install.rs` registry part, ~50) | Registry, `C:\` defaults, backslashes | Linux Steam roots (`~/.steam/steam`, `~/.local/share/Steam`, Flatpak's `~/.var/app/com.valvesoftware.Steam/.local/share/Steam`) and the existing `libraryfolders.vdf` parser. Plus the chooser, check and zip (section 5) | 0.3 + 1.5 sessions |
| Maths DLL (math: `msvcr120` loader; game: `crt.rs` `expf`) | `MSVCR120.dll` | **Nothing to do**: without the DLL the `pure` backend is chosen, which is bit-identical | 0 |
| TLS for `--join wss://` (game: `rustls` dependency) | Only declared under `cfg(windows)` | Ungate (rustls + ring build everywhere) | 0.1 session |
| TrackIR (game: `trackir.rs` 294) | `NPClient64.dll` | **Leave out**. Linux players use opentrack | 0 |
| Steam (game: `steam.rs` 206, `achievements.rs` 916) | AC's `steam_api64.dll` | **Leave out**. Everything loads without Steam (the file says so): no DLC keys are checked, and the online GUID comes from the player's settings. A `libsteam_api` can't be shipped (Steamworks terms) | 0 |
| VR (render: `vr.rs` 822 OpenVR, `oculus.rs` 927) | AC's OpenVR / Oculus DLLs, D3D11 textures | **Leave out**. Oculus is Windows-only. SteamVR on Linux would mean OpenXR on wgpu later | 0 |
| Triple screens (render: `triple.rs` 170) | Nothing Windows-specific, but only tried on D3D11 | **Keep**, try it on wgpu after the first build | 0.3 session |
| CSP (`--csp`, ode `csp_*`) | CSP is a Windows DLL inside AC's folder | **Leave out** (Windows only) | 0 |
| Oracle logs (render: `gpulog.rs` 1,516; all `tools/*_oracle`) | They map `acs.exe` / log D3D11 calls | **Windows only, forever** (section 4) | 0 |

## 3. The workflow

### 3.1 What it does

`.github/workflows/platforms.yml`: **manual only** (`workflow_dispatch`), `contents: read`, no
secrets, GitHub's standard hosted runners (free on a public repo), Rust 1.97.0 from
`rust-toolchain.toml`, and `fail-fast: false`. Per target it:

1. installs rustup if the image has none, plus the toolchain and the target. It **checks that the
   runner's host is the target**, so a renamed runner label can't build the wrong thing;
2. builds `rustyac` (the game on Windows, the replay runner elsewhere), then **every crate on its
   own** so one failure doesn't hide the rest. It also builds `rustyac-render --features
   backend-wgpu` and `rustyac-game --features wgpu` (the Full-mode renderer, natively);
3. runs the **game-free bit proofs**: the tests of `rustyac-math`, `-ode`, `-physics`, `-net`,
   `-content`, `-gui` and `-audio`. These are the committed recorded hashes and goldens, and tests
   that need AC print NOT TESTED, which are counted;
4. writes a table to the run's page and uploads `logs/` (one log per row) as `logs-<target>`.

| Matrix row | Runner |
|---|---|
| `x86_64-unknown-linux-gnu` | `ubuntu-24.04` |
| `aarch64-unknown-linux-gnu` | `ubuntu-24.04-arm` |
| `aarch64-apple-darwin` | `macos-15` |
| `x86_64-apple-darwin` | `macos-15-intel` |
| `aarch64-pc-windows-msvc` | `windows-11-arm` |
| `x86_64-pc-windows-msvc` (emulated) | `windows-11-arm`: the x64 build and its tests run under Windows' x64 emulation, which answers the Windows-on-ARM question of section 8 |

### 3.2 Steps for Super

1. Merge `web` into `master` and push. GitHub only offers a manual workflow from the default
   branch.
2. Start it: GitHub, **Actions → Platforms → Run workflow** (branch `master`), or
   `gh workflow run platforms.yml --ref master`.
3. Wait (`gh run watch`). It takes about 30–60 min a target in parallel. The macOS runners are the
   slowest.
4. Download the logs into the scratch folder: `gh run download <run id> --dir
   re/scratch/taskP1/run` (the id is in `gh run list --workflow platforms.yml`).
5. Give the next session the run id, or just say the logs are there.

A red target is expected (see the table below). The job is red when any row failed, so a mistake
is never shown as green.

### 3.3 Results of the first run (run 44794455197, P1's workflow, read in Task P2)

Logs: `re/scratch/taskP1/run/logs-<target>/`.

| Row | Linux x64 / ARM, macOS ARM / Intel | Windows ARM64 | x64 emulated |
|---|---|---|---|
| `rustyac` | ok (the replay runner) | ok (the full game, D3D11 included) | ok |
| each crate | ok **except** `rustyac-render` (its `compile_error!` without `backend-wgpu`: by design) and `rustyac-web` (unresolved `render::ac`, `gui_apps`, `rustyac_game::audio`: they are Windows / wasm only) | ok | ok |
| `render-wgpu` | ok | ok | ok |
| `game-wgpu` | FAILED: `rustyac_render` not found (the dependency was Windows / wasm only; fixed in P2) | ok | ok |
| tests | ok except `rustyac-audio` (`raw::load` missing in its golden test and `fmod_smoke`; fixed in P2). **But every golden that needs car data or the track returned early after NOT TESTED and passed in 0.00 s**: libtest hides the output of passing tests, so the "NOT TESTED lines" column read 0. No car was stepped on any runner | ok | ok, and `rcpps_tests::the_table_is_the_instruction_on_an_intel_processor` ran and passed: Windows' x64 emulator answers `rcpps` as Intel does |

So the run proved that everything builds on every target apart from the four rows above, and that
the game-free tests pass everywhere. It did **not** prove the physics bit-exact on ARM: Task P2's
step 2 (section 10.2) does that on this PC.

### 3.4 What the next run should show (after Task P2)

The summary's last column is now **tests run / skipped**: tests run with `--show-output`, and a
test that printed NOT TESTED counts as skipped, not as run. Rows that fail by design say
**expected (by design)** and don't fail the job.

| Row | Linux x64 / ARM, macOS ARM / Intel | Windows ARM64 / x64 emulated |
|---|---|---|
| `rustyac`, crates, `render-wgpu` | ok; `rustyac-render` and `rustyac-web` say expected | ok |
| `game-wgpu` | **ok** on Linux x64 (built here, section 10.4); macOS's Metal side of wgpu not tried | ok |
| `test-rustyac-math` | 4 / 1 (the MSVCR120 sample is skipped) | more run: the DLL's tests are Windows only |
| `test-rustyac-ode` | 27 / 0 | the same |
| `test-rustyac-physics` | 107 / 28 (the goldens with car data or a track, section 10.1) | the same |
| `test-rustyac-net` | 19 / 2 (the two Laguna Seca join goldens) | the same |
| `test-rustyac-content`, `-gui` | as in run 1 (not counted here) | the same |
| `test-rustyac-audio` | **ok**, 9 / 1 (the FMOD 1.08 golden) | 9 / 1 (no AC on the runner) |

A Linux or macOS job is green unless something fails that isn't by design. The numbers are this
PC's Linux x64 run with the game files hidden (section 10.1); a macOS row may differ by a few
platform-gated tests.

## 4. What stays bit-exact

**Same bits on every target already (from the code and earlier proofs):**

- **The physics, ODE and the network logic.** Every transcendental in `rustyac-physics` and
  `rustyac-ode` goes through `rustyac-math` (the ODE's `Real::sin/cos` included). None goes through
  the system's libm, whose bits differ between glibc, Apple and the UCRT. Without `MSVCR120.dll`
  the `pure` backend is chosen: the DLL's **FMA3** algorithms in plain Rust, with `fma` from
  `libm::fma` (correctly rounded everywhere, which is also what ARM's `fmadd` gives). Proofs: the
  WebAssembly build against the desktop (`docs/port/web.md` section 3), and the farm VM (a
  CPU with no FMA3, `RUSTYAC_MATH=pure`, quick physics 9/9 IDENTICAL, `docs/proof_farm.md`).
- **`rcpps`** (ODE's `_dLDLTRemove`): x86 executes the instruction, as the game does. Every other
  architecture uses `rcp_table.rs`, Intel's answers for all 2^32 operands. An Apple Silicon Mac
  therefore matches an Intel PC.
- **MXCSR**: off x86 the control word reads as 0 and setting it does nothing. ARM's default (no
  flush-to-zero) is what AC runs with, so denormals behave the same.

**Not proven yet:**

- **The NaN sign on ARM** (settled by Task P2, section 10.3: a platform difference, not a bug).
  An invalid operation (0/0, ∞−∞) gives `0xFFC00000` on x86 and `0x7FC00000` on ARM. AC's states
  do hold NaNs (the AI line's side velocity, `web.md` 3.2), but nothing in the drive reads their
  sign. Comparisons between platforms must count any NaN as equal to any NaN (`replay_hash`'s
  NaN-blind hash, the golden tests' compares). Still to do on real hardware: one replay on an
  Apple Silicon Mac, `rustyac --replay x.ryin --headless --dump-states` against the Windows dump
  (the WASI proof's recipe), compared NaN-blind. The ARM goldens already pass under QEMU (10.2).
- **x64 under emulation** (Windows on ARM's Prism, macOS's Rosetta 2): run 1 showed that Prism
  answers `rcpps` as Intel's table does (the emulated row's ODE test). Rosetta 2 isn't tried yet.
  `MSVCR120`'s FMA3 or SSE2 choice follows the CPUID the emulator reports.

**Proven on Intel macOS (Task P3e, session 2, 2026-12-15):** the Windows clone's kept drives
(`oracle/game`, read in place from the Windows partition) replayed on the Mac (i9-9980HK, macOS
26.6.2, `pure` maths: no MSVCR120 there) against the Windows quick run of 2026-12-14 18:04 (its
`target/proofs/browser.log` and `dumps.log`; the physics' last commit before it was 17:47):
`replay_hash` **6 of 6 identical**, the plain hash and the NaN-blind one (`awd2_r8_wc_stops`,
`car_random`, `collide_spa_kerb_strike`, `hy_ks_ferrari_f138_hy_deploy`,
`t18_magione___bmw_m3_e30_trk_lap`, `t22b_bmw_m3_e30_spa_crash`: 4,334 to 42,954 steps), and
`rustyac --replay <drive> --headless --no-shm --dump-states -` **6 of 6 byte for byte** (sha256 of
the dump: `car_random`, `conditions_spa_cold_green_wind`, `spa_autodrive_300s`,
`t17_col_bmw_m3_e30_spa_kerb_strike`, `t18_ks_laguna_seca__bmw_m3_e30_trk_pit`,
`t22b_bmw_m3_e30_spa_crash`). Four of those name Spa or Laguna Seca by the PC's path: they replay as
a copy naming the Mac's AC folder, as `lib.sh`'s `drive()` does on the farm. No NaN-blind allowance
was needed (an x86 CPU makes x86's NaNs). Script and results: `re/scratch/taskP3e/s2/replays.sh`,
`replays.txt`, `replays_dumps.txt`. Rosetta 2 and Apple Silicon cannot be tried on this Mac: Part 5's
tester round (23.8: `mac_check.sh` replays two recordings natively and, where Rosetta 2 is there,
the Intel half under it, against these dumps).

**What CI can prove without the game:** only what is committed. That is the physics goldens
(`crates/rustyac-physics/tests/golden`, 37 files, 4.6 MB: tyre, SCTM, replays.rs), the ODE's
recorded operations (`crates/rustyac-ode/tests/data`, 34 files, 1.2 MB), the maths' recorded
hashes, and the net and audio goldens (176 KB, 140 KB). All of that is already in the repo and
already in the workflow (Task P2 measured it: 157 tests run and 31 skip without the game's files,
section 10.1). **No kept recording can go in the repo.** A replay needs the car's and
track's own data files (AC's, rule 7), and `re/gold` is untracked (0 files in git). Replays off
Windows therefore run where AC's files are: a player's or Super's Mac or Linux PC, or a Linux VM
on the farm with Super's own copy of the files (the farm's `physics` area, already
`RUSTYAC_MATH=pure`).

**Windows x64 only, forever:** everything compared with `acs.exe` (every oracle maps it into its
own process), the render oracle against D3D11 call logs, the sound against FMOD 1.08's call logs,
CSP, and the launcher oracle (.NET, `AssettoCorsa.exe`). Off Windows the proof is "same bits as
the Windows port", which in turn is proven against the game.

## 5. Choosing the game files (every OS)

The player gets AC's files themselves (a Windows Steam install, Proton, or a copy). rustyAC
downloads nothing.

1. **Find:** `AC_ROOT` overrides as today. Next comes the remembered choice. Then Steam's library
   list: `install.rs` already parses `libraryfolders.vdf` and looks for
   `steamapps/common/assettocorsa` in each library (app 244210). On Linux it needs the Steam roots
   listed in section 2; Proton installs the normal folder. macOS has no AC on Steam, so it goes
   straight to the chooser. Documents: Proton's
   `steamapps/compatdata/244210/pfx/drive_c/users/steamuser/Documents/Assetto Corsa`, otherwise
   `~/Documents/Assetto Corsa`.
2. **Offer:** "Assetto Corsa found in <folder>. **Change…**". When none is found: "Assetto
   Corsa's install folder wasn't found: choose the folder with the game files". The choice is
   remembered in rustyAC's own settings file (`~/.config/rustyAC/` or `~/Library/Application
   Support/rustyAC/`, from `HOME`/`XDG_CONFIG_HOME`, no new crate). The dialog is `rfd` (MIT,
   native dialog, portals on Linux) or the launcher page's own.
3. **Check:** against a **required-files list** generated at build time by `tools/web_pack`'s
   probes (`content::files_read_by_drive` + `files_of_picture` + the sound banks, per car and per
   track). It holds paths and sizes only, never content. There are two lists: "base game" and
   "everything". Missing files are named, grouped by car or track, so a player missing one DLC can
   still drive the rest. Sizes: this install is 38 GB in all (`content` 33.5 GB: 209 cars
   21.4 GB, 26 tracks 10.3 GB, mods and CSP included). The lists (step L6, section 12.3):
   **base 28.6 GB** (19,714 files), **everything 34.3 GB** (21,372 files).
4. **A zip** of the game files: checked the same way, then **read in place, not unpacked**.
   Measured here (`re/scratch/taskP1/zipspeed.py`, Spa's 441 MB `spa.kn5`): deflate decompresses
   at **310 MB/s on one core**, 1.42 s against 1.19 s for reading the plain file. A drive already
   holds the whole model file in memory to parse it (`web.md` section 7), so in place costs about
   1.4 s more CPU per Spa load (Laguna Seca's 844 MB: about 2.7 s), no extra memory, and no second
   20–30 GB copy on disk. Stored (`zip -0`) and deflate are read. Other methods (LZMA, zstd) get
   "unzip it and choose the folder". This needs zip64 (the archive is over 4 GB): the `zip` crate
   (MIT) reads it, mounted through the existing `content::vfs`, the browser's virtual file layer.

## 6. FMOD off Windows, and the licence

- AC's FMOD DLLs are Windows binaries. Native builds ship **FMOD Engine 2.03** (2.03.15, the
  browser's version, which already plays AC's banks) from fmod.com, for Linux x64/arm64 and macOS
  (universal), under FMOD's EULA. Super registers rustyAC as a free non-commercial project in his
  FMOD profile. The credit "Audio engine: FMOD Studio by Firelight Technologies Pty Ltd." goes in
  the game's About text and the zip's notices.
- **GPL:** `LICENSING.md` **already has** the section-7 additional permission for linking or
  combining with the FMOD Engine. It is worded for any FMOD Engine, not only the DLLs, and Super
  is the copyright holder of every GPL file (no third-party GPL code is in the dependency list).
  When the first native zip ships, the wording to change is the paragraph above the permission:
  "On Windows it uses the FMOD DLLs from the player's own install … FMOD is not part of this
  repository or its releases". The new text says the macOS and Linux zips **carry FMOD's
  unchanged libraries**, under the FMOD EULA, not the GPL and not part of the Corresponding
  Source. The FMOD list entry above it gets the same change. Not changed now: nothing ships yet.
- **The current Windows build** asks the same question and is covered twice. It conveys no FMOD
  at all (it loads the player's own DLLs at run time), and the existing permission covers the
  combination anyway. Nothing to change.

## 7. Python apps off Windows

- **First builds: off**, as in the browser. The apps' `.py` files come with the player's AC
  files anyway.
- **Later: CPython 3.3 built by rustyAC** (PSF licence, GPL-compatible) per target as a shared
  library, with the same 28 functions bound by `dlopen`. Linux x64/arm64: 3.3's
  `config.guess`/`config.sub` replaced with current ones, and a few `CFLAGS` for a modern GCC.
  About 0.5 session. **Apple Silicon** came with 3.9.1, years after 3.3, so 3.3 there needs the
  new `config.guess` plus a configure patch for `arm64-apple-darwin`, a modern **libffi**
  (`--with-system-ffi`: 3.3's bundled libffi has no arm64 macOS trampolines, so `ctypes` breaks
  without it), and fixes for clang's errors on implicit declarations. About 1–1.5 sessions with
  real risk. The standard library may come from the player's own `system/x64/Python33.zip` (pure
  `.py`), so rustyAC would ship only the interpreter (not tried).
- What breaks either way: apps that bundle Windows `.pyd` files (third-party `_ctypes.pyd`
  copies), and apps that open AC's shared memory by its Windows name with `mmap(…, tagname=…)`,
  for example the popular `sim_info.py`.
- **Fallback, a modern CPython (3.12+):** AC's apps hit removed names. `time.clock` was removed in
  3.8 and many apps use it. The `collections.Mapping`-style aliases went in 3.10, `imp` in 3.12.
  A shim module could put those back. Less work than building 3.3, but each app is a gamble.

## 8. The plan

**Order:** Linux x64 first (CI-checkable, Proton players already have AC's files), then macOS
Apple Silicon, then Linux ARM and macOS Intel (the same code, one more target each). Windows on
ARM: ship nothing new until the emulated row is green.

**Parts in order** (each one committed and proven before the next):

| Step | Part | Sessions |
|---|---|---|
| L1 | Ungate the portable modules (`cli`, `conditions`, `identity`, `join`, `gateway`, TLS), Documents and Steam paths per OS | 0.5 |
| L2 | SDL3 window, keyboard, mouse; `desktop.rs` split into a portable loop | 2 |
| L3 | Full mode renderer on the SDL window's wgpu surface (Vulkan / Metal), HUD and GUI as in the page | 1 |
| L4 | Pads, then wheels with FFB (SDL3); `controls.ini` as on Windows | 1.5 |
| L5 | Timer, physics thread, `/dev/shm` shared memory | 0.5 |
| L6 | FMOD 2.03 native (the `fmod/web.rs` mapping over the C ABI), the required-files list generator, licence text | 1.5 |
| L7 | Launcher on `wry`, folder chooser, check, zip read in place | 2 |
| L8 | Packaging: a release workflow row per target (tar.gz / unsigned `.app` in a zip), proof on Super's Linux | 0.5 |
| M1 | macOS Apple Silicon: Metal limits, app bundle, Gatekeeper (ad-hoc signed, not notarised: Privacy & Security, **Open Anyway** once, or `xattr -dr com.apple.quarantine`; Open Anyway tried on 26.6.2 in 23.7; right-click, Open is gone since macOS 15; notarising needs a paid Apple account), the NaN replay check | 2 |
| X1 | Linux ARM + macOS Intel (universal binary) | 0.5 |
| W1 | Windows on ARM: read the emulated row; if `rcpps` differs, the table under emulation | 0.5 |
| Later | YEBIS on wgpu (also brings post-processing to the browser) 2–3; CPython 3.3 builds 2; triple screens on wgpu 0.3; VR via OpenXR (not sized); kgl on wgpu's GL backend 0.5 (non-filtering samplers for float textures without `FLOAT32_FILTERABLE`, one sampler per texture in a shader: only for WSLg's GPU and cards without Vulkan, section 11.3) | 5+ |

**Per platform:**

| Platform | First-build features | Player supplies | Sessions |
|---|---|---|---|
| Linux x64 | The browser's list (bit-exact physics, AC's renderer and graphics settings without YEBIS, HUD/menus/apps, AI races, multiplayer, replays) **plus** what a browser can't do: wheels with FFB, `controls.ini`, real files and setups, `/dev/shm` telemetry, no memory cap, any car or track without a reload. No Python apps, VR, TrackIR, Steam, CSP or YEBIS | AC's files (a Proton install is found by itself), `libwebkit2gtk-4.1` and SDL3 from the distro (or SDL3 shipped), Vulkan drivers | ~9.5 (L1–L8) |
| macOS Apple Silicon | Same as Linux, on Metal; wheels best effort; shared memory for native tools only | AC's files copied from a Windows install (no Steam AC on macOS); allowing the unnotarised app once (Open Anyway) | +2 (M1) |
| Linux ARM | Same as Linux x64 | Same | +0.3 (X1) |
| macOS Intel | Same as Apple Silicon (one universal app) | Same | +0.2 (X1) |
| Windows on ARM | **The x64 release as it is**, under Windows' emulation: everything, because AC's FMOD, Python and MSVCR120 DLLs are x64 and load fine in an emulated x64 process. What could break: `rcpps` and the maths path through the emulator (section 4); D3D11 on the ARM GPU driver is ordinary. A native ARM64 build couldn't load those x64 DLLs: no sound, no Python, until FMOD's Windows ARM64 library and the 2.03 mapping (L6) are used | Nothing new | 0.5 (W1) |

## 9. Not done, and open questions

- **Not done (P1):** no game code changed. Run 1 was read in P2 (section 3.3), and P2 built and
  ran Linux x64 and ARM locally in WSL (section 10.2).
- **Not done (P2):** the rerun of the workflow with P2's changes (Super, 10.5); the made-up whole
  car for runners (10.1, about one session); a replay on a real ARM Mac; the native game itself
  (P3).
- The base-game size of the required-files list: measured in L6 (section 12.3), 28.6 GB.
- `actions/upload-artifact`: raised from v5 (Node 20) to v7 (Node 24) in P2.
- Questions for Super: (1) SDL3 for window, input and FFB (one C library, zlib licence, shipped or
  from the distro) instead of `winit` + `gilrs` + our own FFB: recommended, because it is the only
  one with wheel FFB on Linux and macOS. (2) Unsigned macOS app for now? (3) Is Super's wheel
  testable under Linux (a live USB is enough)? (4) Once the NaN check is done on a Mac, does a
  difference there count as "the game's" (`differences.md`) or as a bug to fix? A fix would
  canonicalise NaNs at the few places that make them. (Answered by Task P2's audit, section 10.3:
  nothing in the drive reads a new NaN's sign, so it is a platform difference for the compare
  tools.)

## 10. Task P2: what the first run proved, the ARM bits, the cheap build fixes

### 10.1 An honest workflow

- **The blind spot:** a golden that needs car data (`cardata/`) or AC's folder prints NOT TESTED
  and returns, so it passes in 0.00 s. libtest only shows the output of failing tests, so run 1's
  column counted nothing. The tests now run with `-- --show-output`, and the summary counts the
  tests whose output says NOT TESTED as **skipped**, apart from the ones that **ran** (an awk over
  the log, the same as `re/scratch/taskP2/counts.awk`). What passes is unchanged.
- **Rows that fail by design** off Windows (`rustyac-render` without `backend-wgpu`, and
  `rustyac-web`) say "expected (by design)" and don't fail the job. If one starts to build, it
  says ok.
- `actions/upload-artifact@v7` (Node 24; v5 ran on Node 20), the same major as
  `actions/checkout@v7`.
- **What a runner with no game files proves** (measured: the Linux x64 test binaries run again
  with `cardata/` hidden and no `AC_ROOT`, `re/scratch/taskP2/nofiles.sh`): 157 tests run and 31
  skip. The ones that run are all of **ODE**'s recorded operations, functions and car rows (27);
  the **tyre** and **SCTM** goldens, the **replay** save/load/play tests, the **referee** against
  the oracle's approved file and the weekend sessions, three pit-stop and eight chassis tests
  (file read-backs, damper branches) and the physics unit tests (107 in all); **net**'s unit and
  robustness tests (19); the **maths**' recorded sample hash (4). The 31 skipped are every
  whole-car replay: the chassis, track, collision, AWD/ERS and Task 17 goldens, the whole-car
  F2004 tests, several cars, AI, pit stops, the race start, the Laguna Seca join (twice), the
  tyre tester, Spa's AI-line grid, plus the MSVCR120 sample.
- **Could a small car run on a runner?** **Yes, as our own made-up car, never AC's.** The repo
  already does this for tyres (`tests/golden/synthetic_car/`: invented `tyres.ini` and LUTs whose
  golden was recorded from the game's own code). The whole-car tests drive the F2004 on a flat
  road with no track (`whole_car.rs`), so a made-up car (every ini and LUT written by us), driven
  on that flat road in `acs.exe` by the car oracle, would give a whole-car golden with no AC file
  in it. Not done: about one session (the car's files, the oracle recording, the test). AC's own
  cars and tracks: never (rule 7).

### 10.2 The ARM bits, on this PC (WSL + QEMU)

Set-up (inside the WSL distro `Ubuntu` 26.04 only): `build-essential`, `gcc-aarch64-linux-gnu`,
`libc6-dev-arm64-cross`, `qemu-user`, and rustup with 1.97.0 and `aarch64-unknown-linux-gnu`:
2.3 GB in the distro, whose disk is on C:. Sources, `target/` and logs stay in the repo through
`/mnt/c`, in `re/scratch/taskP2/`. `wsl_tests.sh <target>` builds and runs the math, ODE, physics
and net tests with `AC_ROOT` and `cardata/` on the real files (read only). The aarch64 binaries
are aarch64 ELF files and run under `qemu-aarch64 -L /usr/aarch64-linux-gnu`. Run it from Git
Bash as `MSYS_NO_PATHCONV=1 wsl -d Ubuntu -- bash /mnt/c/…/re/scratch/taskP2/wsl_tests.sh
aarch64-unknown-linux-gnu` (without `MSYS_NO_PATHCONV`, Git Bash rewrites the `/mnt/c` path).

| Golden test (steps, from the golden files' names) | x86 Windows | x86 Linux (WSL) | ARM Linux (QEMU) |
|---|---|---|---|
| `golden_ai_race` (3000) | identical, 3.96 s | identical, 10.2 s | identical, 53.6 s |
| `golden_ai_passes_a_car_asleep_on_the_grid` (2400) | identical, 3.31 s | identical, 7.7 s | identical, 41.1 s |
| `golden_pit_stops_on_fed_states` (3600) | identical, 1.69 s | identical, 4.9 s | identical, 32.5 s |
| `golden_race_start_with_the_referee` (2700) | identical, 2.56 s | identical, 7.3 s | identical, 39.7 s |
| `golden_rear_end` (1900) and `one_car_in_the_engine_is_the_car_alone` | identical, 1.53 + 0.39 s | identical, 8.1 + 1.8 s | identical, 31.5 + 6.7 s |
| `golden_laguna_join` and `…_the_browsers_way` (3000 each) | identical, 2.8 s each | identical, 7.7 s each | identical, 39.0 / 39.8 s |
| `the_car_on_spa_matches_the_game` (300 + 200) | identical, 0.67 s | identical, 8.9 s | identical, 16.6 s |
| `the_car_on_magione_matches_the_game` (200 + 300) | identical, 1.18 s | identical, 10.8 s | identical, 23.9 s |
| `the_car_hits_spa_s_walls_and_lands_on_its_roof_like_the_game` (200 + 200 + 340 + 420) | identical, 0.98 s | identical, 11.1 s | identical, 24.0 s |
| `the_awd_car_and_the_ers_car_match_the_game` (300 + 400) | identical, 0.39 s | identical, 6.5 s | identical, 6.0 s |
| `strut_axle_rear_steer_and_old_tyre_match_the_game` (4 × 300) | identical, 0.44 s | identical, 6.9 s | identical, 7.7 s |
| chassis `golden_steps_are_ac_s` (300 + 300 + 460 + 400 + 400) | identical, 0.52 s | identical, 7.4 s | identical, 9.4 s |
| `track::spline` lookup grid (Spa's AI line) | identical, 12.1 s | identical, 10.9 s | identical, 110 s |
| the whole-car F2004 tests, the referee, weekend, tyre, SCTM and ODE goldens | identical | identical | identical |
| `rcpps` is the instruction on an Intel processor | identical | identical | not run (x86 only; ARM uses the table) |
| maths: `sample_matches_msvcr120` | identical (the DLL) | not run (no DLL) | not run (no DLL) |

Totals: Windows 190 run / 0 skipped, Linux x64 187 / 1, ARM 186 / 1. The skips are the MSVCR120
sample, and the totals differ by the Windows-only and x86-only tests. **No golden differs
anywhere**, and none printed NOT TESTED. Linux is slower than Windows because the car and track
files are read through `/mnt/c`.

**What QEMU proves and doesn't.** QEMU runs the real aarch64 machine code the compiler made, with
ARM's floating-point rules done in software. An invalid operation gives ARM's default NaN
(`0x7FC00000`, positive), NaNs propagate by ARM's operand rules, and flush-to-zero is off, as
Linux and macOS leave it. So it proves that the code paths ARM takes (the `rcpps` table, no
`MXCSR`, the pure maths) give the game's bits. Fused multiply-add: Rust never fuses on its own and
our `fma` is software (`libm::fma`), so no `fmadd` is executed either way. What it doesn't prove:
a real core's hardware (QEMU's soft-float models the spec, not the silicon), and macOS's own
runtime. A replay on an Apple Silicon Mac (section 4's `--dump-states` check) confirms it.

**x86 Linux against Windows:** no difference, so no bug to find.

**NaN in the goldens:** the comparisons count any NaN as equal to any NaN (`same_word` in
`engine/record.rs`, `car/replay.rs`'s field compare and hash), and the committed goldens hold
almost no NaN words (three byte matches of a NaN pattern in `chassis_kerb_2684_300.chgold`,
alignment not checked). So step 2 shows that every non-NaN value is identical on ARM. That a NaN's
sign never changes one is section 10.3's audit.

### 10.3 The NaN sign audit

x86 makes `0xFFC00000` from an invalid operation, ARM makes `0x7FC00000`. Only a **new** NaN
differs: a NaN that is passed through keeps its sign on both. I searched physics, ODE, net, maths,
replays and the proofs for `copysign`, `signum`, `is_sign_*`, `total_cmp`, `to_bits`/`from_bits`
on floats, sign-bit masks, and float bits compared as integers.

| Hit | Can a NaN reach it? | Would the sign change a result? |
|---|---|---|
| `race/output.rs` `stream_float` (`-1.#IND` vs `1.#QNAN`) | No known source: it prints mode scores, speeds and times from finite state, and pit presets read from files | Yes, the text, if one ever got there |
| `rustyac-ode` `collision.rs` ray/triangle sign-bit tests of `u`, `v`, `dist` | Only from a NaN ray origin (a car already at NaN): the mesh and the direction are finite | Yes then (hit or no hit), but that drive is already lost |
| `odemath.rs` `safe_normalize3` `copysign`; the same in `csp_core.rs` | No: `a[idx]` is the largest component and never NaN (a NaN first component takes the zero-vector branch) | — |
| `dxmath.rs` `xm_atan2` sign bits | In `xm_quaternion_slerp` (net cars, replays, ghosts): `sin_omega = sqrt(1 - cos²)` is NaN only when cos > 1, and then the linear branch throws `omega` away | No |
| `dxmath.rs` `xm_sin` sign masks | Only from a NaN angle, whose result is NaN either way | Only the NaN's own sign |
| `track/spline.rs` `side_velocity` (0/0 every step: the game's post-step divides by a zero time step) | **Yes, every step** | No: it is only stored, traced and saved. Nothing reads it |
| `world.rs` body moved (bits), `chassis.rs` ray cache (bits), `collide_ttl.rs` contact key (bits) | Only from a NaN body position | No in practice: both sides come from the same machine |
| `replay/half.rs`, the state savers, net packets, `referee.rs`/`pitstop.rs` proof lines | Yes: `side_velocity` in a trace or a state | Only in the saved or printed bits, never in the drive |
| CSP: `csp_lcp.rs` `copysign(∞, -w)`, `csp_space.rs` `is_sign_negative` | CSP is a Windows x64 DLL: never on ARM | — |
| `total_cmp` sorts in `track_info.rs`, the desktop and the renderer | Tools and the D3D11 debug view, not the physics | — |

**Decision: a platform difference, not a bug.** Nothing in the drive reads a new NaN's sign, so
proofs that compare different platforms treat any two NaNs as equal, in the **compare tools only,
never the physics**. The golden tests already do (above), and `replay_hash` has its NaN-blind
second hash. The Mac check of section 4 must use that hash (or a NaN-blind dump compare), not the
plain one. No code change: nothing reachable needs canonicalising.

### 10.4 The cheap build fixes

- `rustyac-audio`: its golden test and the `fmod_smoke` example are gated like `raw::load`
  (Windows and wasm). Elsewhere the test prints NOT TESTED and the example says it needs FMOD
  1.08. The loader's private `keep` got the same gate (it was dead code off Windows). `cargo test
  -p rustyac-audio` passes on Linux x64 (9 run / 1 skipped) and clippy is clean.
- `rustyac-game --features wgpu`: `rustyac-render` is now an optional dependency off Windows and
  the browser, turned on by `wgpu`. **The library and `rustyac` (the replay runner) then build on
  Linux x64 with no error**, clippy clean, with the wgpu stack and `render::ac` compiled. One lib
  test line (`usable`, Windows only) got its `cfg`. The lock file is unchanged.
- **The next layer (for P3):** `cargo clippy -p rustyac-game --features wgpu --all-targets` off
  Windows has 6 errors in 4 targets, all of one kind: they import modules that are still
  `cfg(windows)`. They are `examples/achievements_check.rs` (`achievements`, `steam`),
  `examples/steam_check.rs` (`steam`), `tests/replay.rs` (`shm`, twice) and
  `tests/write_guard.rs` (`cli`). They are compile errors only in tests and examples. The real next
  layer is the gate itself: the window, the loop, input, sound, shared memory, the CLI and the
  rest of `lib.rs`'s `cfg(windows)` modules, which is section 8's L1–L6. Not started (P3).
- `rustyac-web` for a native target: **excluded** (expected by design). It is the wasm crate, and
  its desktop build only exists for the Windows desktop's tests of its plain logic. What it lacks
  off Windows (`render::ac` without `wgpu`, `gui_apps`, `rustyac_game::audio`) is exactly what P3
  ports, so gating it now would only move that code around. Revisit once the native game has
  sound.

### 10.5 Steps for Super

1. Merge `web` into `master` and push.
2. `gh workflow run platforms.yml --ref master`, then `gh run watch`.
3. `gh run download <run id> --dir re/scratch/taskP2/run` and give the next session the run id.
4. What it should show is section 3.4. A Linux or macOS job going red means a row failed that
   isn't by design: `game-wgpu` on macOS is the one not tried here.

### 10.6 Checks run for P2

- Windows x64: `cargo test --release -p rustyac-math -p rustyac-ode -p rustyac-physics -p
  rustyac-net` with the game files (190 run, 0 skipped); clippy `-D warnings --all-targets` on
  `rustyac-audio` and `rustyac-game`, with and without `wgpu`.
- Linux x64 (WSL) and ARM (QEMU): the same tests (section 10.2); Linux x64 also ran `cargo test -p
  rustyac-audio` and clippy on `rustyac-audio` and on `rustyac-game --features wgpu` (lib and bins).
- Skipped: `run_all.sh --quick`, because the Windows build compiles the same code as before (the
  audio and game changes are `cfg` gates for other targets, and the Windows dependency graph and
  lock file are unchanged), so it can't break what the quick lane proves. Wasm clippy also skipped:
  the wasm side compiles the same code as before (the gates include `wasm32`).

## 11. Task P3: the native Linux game (L1 to L3)

### 11.1 Where it runs

WSL's distro `Ubuntu` on this PC is **Ubuntu 26.04.1** (P2 upgraded it; the prompt says 24.04).
Packages go inside the distro; sources, `target/` and logs stay in the repo through `/mnt/c`.
`re/scratch/taskP3/wsl.sh <log> <cmd...>` runs a command there with P2's toolchain (1.97.0) and
P2's target folder (`re/scratch/taskP2/target-linux`, reused so nothing builds twice). P3 added
the two wasm targets to WSL's 1.97.0 (this PC's Windows Rust has none, so wasm clippy runs there).

What WSLg offers a window (checked, nothing installed for it yet): Wayland and X11 (`wayland-0`,
`:0`); SDL3 is in the archive (`libsdl3-dev` 3.4.2); Mesa 26.0.8's Vulkan drivers have **no
`dzn`** (Vulkan on D3D12), so Vulkan is only lavapipe (the CPU); the GPU is reached through
Mesa's d3d12 driver for **OpenGL** (WSLg's `/usr/lib/wsl/lib/libd3d12.so`). So wgpu gets GL (EGL)
on the GPU, or Vulkan on the CPU. Which one works for kgl's shaders is L3's first check.

### 11.2 L1: the portable modules (done)

- **Ungated off Windows:** `cli`, `conditions`, `identity`, `join`, `gateway`, `steam`,
  `achievements` (native targets only: both wasm builds keep the modules they had), and `audio`
  (now every native target too).
  `ai_record` stays Windows: it is a physics-thread sink (L5).
- **TLS:** `rustls` and `webpki-roots` are declared for every native target (they were Windows
  only); `rustyac-audio` too (sound off Windows comes with L6). The lock file is unchanged.
- **Steam off Windows:** `steam::load` and `achievements::Flat::loaded` answer "no Steam", so the
  rest of both modules (the achievement rules, the stand-in Steam of `steam_check`) builds and
  runs everywhere. `identity::default_name` reads `USER` off Windows (`USERNAME` on Windows).
- **FMOD off Windows:** `rustyac-audio`'s `raw::load` says "no FMOD on this platform yet (step
  L6)"; the drive goes on without sound, as when the DLLs are missing on Windows.
- **Paths** (`rustyac-content::install`): the game's folder inside a library is joined one part at
  a time (a backslash is no separator off Windows; on Windows the string is the same). Off
  Windows Steam's folders are `~/.local/share/Steam`, `~/.steam/steam` and Flatpak's
  `~/.var/app/com.valvesoftware.Steam/.local/share/Steam`, each read through the existing
  `libraryfolders.vdf` parser (a test now holds a Linux file too). `Documents\Assetto Corsa` off
  Windows is the one in **Proton's prefix** beside the library AC is in
  (`steamapps/compatdata/244210/pfx/drive_c/users/steamuser/Documents/Assetto Corsa`), else
  `~/Documents/Assetto Corsa`. The write guard (`guard.rs`) uses the same function.
- **A guard hole found on Linux and closed:** `std::path::absolute` keeps `..` off Windows (it
  folds it on Windows), so `resolved` met a last part with no file name and let the path through.
  It now keeps the `..` and folds it itself (`documents_refused_elsewhere_allowed` caught it on
  Linux). On Windows the path never ends in `..` there, so nothing changes.
- **Tests and examples:** `the_static_page_holds_the_hybrid_as_built` is Windows until `shm` (L5);
  `mirror_check` needs `--features wgpu` off Windows; `tls_front` runs on any native target.
- Without `wgpu`, `conditions` and `audio` skip `render::gui_apps` off Windows (the replay
  runner build has no renderer).

Proofs (logs in `re/scratch/taskP3/`):

| Check | Result |
|---|---|
| Linux x64: `cargo build --locked --workspace --all-targets --exclude rustyac-web --exclude rustyac-render` (the two by-design rows of 10.4) | ok (`l1_ws6.log`) |
| Linux x64: clippy `-D warnings --all-targets`, `rustyac-game` (with and without `wgpu`), `rustyac-content`, `rustyac-audio` | clean |
| Linux x64: `cargo test --release` of those three (with `wgpu`, the real AC files read through `/mnt/c`) | all pass (`l1_test2.log`) |
| wasm32-unknown-unknown: clippy `-D warnings --all-targets -p rustyac-web` | clean |
| wasm32-wasip1: clippy `-D warnings` lib and bins of `rustyac-game`, `rustyac-content` | clean (`--all-targets` fails as before P3: `write_guard.rs` imports `cli`) |
| Windows: clippy `-D warnings --all-targets`, the three crates, with and without `wgpu` | clean |
| Windows: `run_all.sh --quick`, every area, 2 lanes (10.3 GB free RAM) | **258 cases IDENTICAL** in 14 areas, 0 different, 0 errors, csp's 1 expected skip; 1h05m (`quick_l1.log`) |

### 11.3 L2 + L3 steps 1 to 3: the game on Linux (built, committed as one piece)

The plan was three commits; they came as one, because the loop, the timer and the surface only
run together (the window needs the surface to draw the first frame, the drive needs the timer).

- **`desktop.rs` builds for `any(all(windows, not(wgpu)), all(linux, wgpu))`.** On Windows its
  code paths are as they were: the cfg picks a file, and the few Win32 calls the loop made itself
  (`GetAsyncKeyState`, `GetCursorPos`, `SetCursorPos`, `GetWindowRect`, the screen's size) are
  now `window::key_async` and friends, which make the same calls in `window.rs`.
- **The platform layer, Linux** (`#[path]` picks the file, the Windows file is untouched):
  `window_sdl.rs` (the same `Event`s, the virtual-key codes `controls.ini` binds made from SDL's
  scancodes, keys and the cursor in atomics for the physics thread, `WM_CHAR`'s control
  characters, Win32's `ShowCursor` counter for `mouse_hider.rs`), `timer_unix.rs` (sleep, then a
  250 us spin; no raised priority without `CAP_SYS_NICE`), `input/dinput_none.rs` and a
  non-Windows `XInput` (no pads or wheels: L4), `shm_none.rs` (no pages: L5). TrackIR, Python,
  VR, the power request and the debug view (`--debug-view`, D3D11)
  are Windows only; SDL keeps the screen saver off by itself. (Ctrl+C: 11.5.)
- **Opened to Linux** (their code unchanged): `physics_thread`, `live`, `wheel`, `mouse_hider`,
  `ai_record`, `audio::AudioSink`, `Bindings::load`. `render::picture` (`box_downscale` and
  `write_png` moved there from `render/mod.rs`, which re-exports them) has a debug view that
  cannot be made on Linux, so its arms stay as they are.
- **The surface** (`Window::create`): a wgpu instance with SDL's display handle (GL needs it),
  a surface from SDL's raw handles, an adapter compatible with it, the device given to kgl
  (`AcRenderer::give_device`) before the renderer is made; `AcRenderer::swap_chain` /
  `resize_swap_chain` / `present` on Linux take that surface (`present_to`, as the page does).
  `WGPU_BACKEND` (`vulkan`, `gl`) is read by rustyAC (wgpu's own reading needs its `std`
  feature, which is off).
- **SDL3: built from source and linked statically** (`sdl3` 0.22 with `build-from-source-static`,
  SDL 3.4.20): the player needs no SDL package. The build needs CMake, a C compiler and the X11 /
  Wayland headers (in WSL: `cmake ninja-build pkg-config libx11-dev libxext-dev libxrandr-dev
  libxcursor-dev libxi-dev libxss-dev libxfixes-dev libxtst-dev libxkbcommon-dev libwayland-dev
  wayland-protocols libegl-dev libgl-dev libdecor-0-dev libdrm-dev libgbm-dev libudev-dev
  libdbus-1-dev libasound2-dev libpulse-dev`); SDL loads X11 / Wayland at run time. What a player
  needs: an X11 or Wayland desktop, Vulkan drivers (Mesa's or the GPU maker's), and for L7's
  launcher `libwebkit2gtk-4.1`. Licences: `LICENSING.md` (SDL's row, 13 new crates in the list)
  and `tools/notices.py` (SDL's Zlib text with its copyright).

**What wgpu gets in WSLg** (Ubuntu 26.04.1, Mesa 26.0.8, SDL picks X11 there):

| Backend | Adapter | Result |
|---|---|---|
| Vulkan (the default pick) | llvmpipe (lavapipe, the CPU) | **right**: 0 wgpu errors; 1.9 FPS at 1280 x 720 (Spa, the F2004, autodrive) |
| GL (`WGPU_BACKEND=gl`) | llvmpipe through EGL (no DRI3 on WSLg's X server) | 461 validation errors in 30 s, 7.2 FPS |
| GL with `GALLIUM_DRIVER=d3d12` | **D3D12 (AMD Radeon Pro 5500M)**, GL 4.6: the GPU | the same validation errors, 7.2 FPS |

kgl on wgpu's GL backend breaks two GL limits: AC's float targets are sampled with filtering
samplers (GL adapters have no `FLOAT32_FILTERABLE`: "Sampler binding N expects filtering =
false"), and one texture is read with two samplers in one shader (GLSL's combined samplers
cannot: "A image was used with multiple samplers"). Real Linux has Vulkan on the GPU, so this
only matters for WSLg; as the lead chat allowed, L3 is proved on lavapipe and a GPU run waits
for L8's live USB. A kgl fix for GL is in "Not done". (Wayland, `SDL_VIDEO_DRIVER=wayland`:
the GL run crashed on exit, exit code 139: found and fixed in 11.5. X11 is SDL's pick on WSLg.)

### 11.4 Proofs of 11.3

| Check | Result |
|---|---|
| Windows: `run_all.sh --quick render gui fresh` (one lane, 10.5 GB free RAM) | **110 cases IDENTICAL** (render 18, gui 29, fresh 63), 0 different, 0 errors; 33 min (`re/scratch/taskP3/quick_l2.log`) |
| Windows: clippy `-D warnings --all-targets -p rustyac-game`, with and without `wgpu` | clean |
| Linux: clippy `-D warnings --all-targets -p rustyac-game`, with and without `wgpu` | clean |
| Linux: `cargo test -p rustyac-game --features wgpu --lib window` (scancodes to virtual keys, Ctrl's sides) | pass |
| Linux, WSLg: `--autodrive` at Spa, 90 s (`run/gl60`) | physics 30,060 steps at 333.33 Hz; 169 frames, 1.9 FPS on lavapipe; clean end |
| Linux, WSLg: real X11 keys from `xdotool` (`keys.sh keys2`): Up held 8 s, F8, Esc | the car drove about 190 m on the Up key; F8 wrote the game's own picture (right colours); Esc opened AC's pause menu (Resume, Back to pits, Restart Session, Replay, Exit); the end at `--duration`: exit 0, the usual report |
| Linux, WSLg: the same with a click on the menu's Exit (`keys.sh keys6`) | the program ended at once, exit 0, the usual report |
| wasm32-unknown-unknown clippy `-p rustyac-web --all-targets`; wasm32-wasip1 clippy lib + bins `rustyac-game`, `rustyac-content` | clean |

Pictures: `re/scratch/taskP3/run/keys6/2_esc.png` (the pause menu over Spa, grabbed with
ImageMagick's `import`), `run/keys2/screenshots/` (the game's own F8 picture). The grabs in
`run/keys2/*.png` have wrong colours: `xwdtopnm` reads WSLg's 32-bit visual as (G, R, alpha).
Focus: WSLg's window manager has no `_NET_ACTIVE_WINDOW`; `xdotool windowfocus` gives the window
the keyboard, but only while nobody is using the desktop (runs keys3 to keys5 got none: the
physics stayed paused, as the game does without focus). One drive by hand ended with its report
and then sat until the 300 s watchdog of `run.sh` killed it (exit 124, `run/super_drive`); it
was not seen again (keys2 at `--duration`, keys6 at Exit: exit 0).

### 11.5 P3a's end: the frame check, the physics dumps, quitting (done)

**L3's frames against the browser's Full mode.** The `browser` area compares physics only, so the
check is Task 38i's (`docs/port/web_renderer.md`, "Step 4"): the page's fixed frame (`full.rs`, a
drive as it starts, 3 frames of 1/60 s, 1280 x 720, HUD hidden, kgl's call log from the
renderer's making to the last frame), run by the `full_frame` example. 38i showed that the page's
log equals native wgpu's and native Direct3D 11's (Spa: 17,409 lines). `full_frame` now builds on
Linux (`rustyac-web --features wgpu`: `full` and `rustyac-render` open to it, as `rustyac-game`
takes the renderer there; the lock file is unchanged), so the Linux log is compared with Windows'
Direct3D 11 one, which stands for the page through 38i's chain. The game's own frames after a
drive (`--screenshot`) are compared as pictures: in the game `--gpu-log` is Direct3D 11's own
log (`gpulog`, below kgl), so it has no kgl log to set beside Linux's.

| Frame (1280 x 720) | kgl log, Linux (wgpu, lavapipe) vs Windows (Direct3D 11) | pixels vs Windows on the GPU (Radeon Pro 5500M) |
|---|---|---|
| fixed frame, ks_ferrari_f2004 at Spa from the pit | **IDENTICAL** (17,409 lines, the page's count in 38i) | 39.75 dB, 0.48 % off by more than 8 |
| fixed frame, bmw_m3_e30 at Laguna Seca from the pit | **IDENTICAL** (17,898 lines) | 35.84 dB, 1.70 % |
| the game, `--replay spa_autodrive_300s.ryin --at 20 --screenshot` (269.1 km/h on both) | (none, above) | 28.60 dB, 11.7 % (the road's and grass's texture detail at speed) |
| the game, `--track ks_laguna_seca --car bmw_m3_e30 --autodrive --at 8 --screenshot` | (none) | 30.61 dB, 4.1 % |

The picture differences are the two rasterizers' (lavapipe against AMD's driver; 38i measured
31–35 dB between the page and WARP). Side by side pictures (Windows left, Linux right):
`re/scratch/taskP3/run/ff/*_win_linux.png`, `run/shots/*_win_linux.png`; the window with AC's
pause menu: `run/keys6/2_esc.png`.

**Frame time (release build, lavapipe, 1280 x 720, Spa, the F2004):** 2.1 FPS in the window
(42 frames in 20.1 s, slowest 518 ms; `run/rel_wm`); the fixed frame's 3 frames with loading,
26 s (Windows on the GPU: 8 s). A GPU's numbers come with L8 (Vulkan on real Linux).

**The physics from the Linux game build.** The dumps area's quick drives, `rustyac --replay
<drive> --headless --dump-states -` by the Linux release game build (`--features wgpu`, on copies
of the drives whose AC folder is `/mnt/c/...`, as `drive()` rewrites them for the farm) and by
Windows' `rustyac.exe`: **6 of 6 byte-identical** dumps (sha256; car_random,
conditions_spa_cold_green_wind, t17 kerb strike, t22b crash, t18 Laguna Seca pit, the 300 s Spa
autodrive). Both x86, so no NaN-blind compare was needed.

**Quitting** (`re/scratch/taskP3/close.sh <name> wm|int|term`, `close.py` sends the close
button's `WM_DELETE_WINDOW`; `head_int.sh` for a headless run):

| How | Result |
|---|---|
| the window's close button (debug twice, release once) | the end report, exit 0 |
| Ctrl+C (SIGINT) in a window drive | the end report, exit 0 (before the fix too: SDL turned it into its quit event) |
| Ctrl+C in a headless drive | **the end report, exit 0** (before: the process died at once) |
| the GL run under Wayland | **exit 0** (before: SIGSEGV after the end report) |

- **Ctrl+C:** a SIGINT / SIGTERM handler (`desktop.rs`, `cfg(unix)`) sets the `STOP` flag that
  Windows' console handler sets, so every loop ends the same tidy way. A second Ctrl+C ends the
  process at once (the handler puts the default back). Set before SDL starts, so SDL leaves the
  two signals alone.
- **The Wayland crash, found:** gdb's stack (`run/wl_gl1/out.txt`): `eglTerminate` in wgpu's GL
  instance's drop, inside `libwayland-client`, after `Window`'s drop had shut SDL down and closed
  its Wayland display. wgpu's instance holds that display and goes last (the renderer's buffers,
  kgl's given device). `window_sdl.rs` now never shuts SDL's video down (the window itself is
  still destroyed), so the display stays open until the process ends: exit 0 under gdb.
- **The hand drive that sat after its report (11.4), narrowed:** it hung after the last line
  `run_window` prints, so in the teardown after it (the renderer's and kgl's wgpu objects, then
  the process's end), the same place as the Wayland crash. On X11 with Vulkan, lavapipe's
  surface code also talks to SDL's display. Not seen in this session's 8 ends (the close button 3 times,
  Ctrl+C in a window twice and headless once, `--duration` twice under Wayland GL). If it comes back, `close.sh` prints the
  command for every thread's stack (`wsl -u root gdb -p <pid>`, as ptrace_scope is 1).

### 11.6 Resume here (P3a)

- P3a is done: L1 (11.2), L2 + L3 (11.3, 11.4), the frame check, the physics dumps and quitting
  (11.5). Next: L4 (pads, wheels with FFB on SDL3).
- Tools: `re/scratch/taskP3/run.sh <name> <args>` (a windowed run with its own cfg and Documents),
  `keys.sh` (real keys), `close.sh` (quit tests), `ff.sh` / `shots.sh` + `frames.py` (the frame
  check), `dumps.sh` (the physics dumps), `wsl.sh` (builds). Builds:
  `re/scratch/taskP2/target-linux/{debug,release}/rustyac`, `release/examples/full_frame`.
- Not done, for later: kgl on wgpu's GL backend (section 8's "Later"); the window grabs' colours
  (a tool's fault, 11.4); the dumps of all 228 drives (only the quick six ran).

## 12. Task P3b: pads, wheels, shared memory, sound (L4 to L6)

### 12.1 L4: pads and wheels with force feedback (SDL3)

The Windows files are untouched. Linux gets the same two device layers that AC's classes sit on,
built on SDL3 (already linked statically since P3a), so `pad.rs`'s `JoypadCarControl` and
`wheel.rs`'s `DiCarControl` (the ported arithmetic: dead zones, curves, gamma, filters) run
unchanged on the same numbers as on Windows.

- **Pads** (`input/xinput_sdl.rs`, `pad::XInput` on Linux): the first SDL gamepad that is not a
  wheel, turned back into the `XINPUT_GAMEPAD` Windows reads. SDL defines its values from
  XInput's in its own XInput backend (`SDL_xinputjoystick.c`: the sticks' y as `~y`, a trigger
  byte `b` as `b * 257 - 32768`, then the gamepad's 0..32767); `xinput_sdl::pad_state` undoes
  exactly that. Linux's `xpad` driver reports the same (`~y`, triggers 0..255, which SDL's evdev
  scaling turns into the same `b * 257 - 32768`). Buttons by position (south = A ...). Rumble:
  `SDL_RumbleGamepad` with XInput's two motor words (`pad::motor_word`), restarted on each send
  (XInput keeps a level until the next call; SDL's lasts its duration, 65 s).
- **Wheels** (`input/dinput_sdl.rs`, replacing P3a's `dinput_none.rs`): DirectInput's calls
  (`open`, `poll`, `state`, `enable_ff`, `send_ff`, the device list) on SDL's joysticks and haptics.
  - Values: SDL scales an evdev axis from the device's range to -32768..32767 in float
    (`AxisCorrect`); the raw value is found again from the range (read from the device,
    `EVIOCGABS`) and mapped to DirectInput's -10000..10000 as `MulDiv` does it (Wine's
    `joystick_map_axis`; Windows' own rounding is the one thing not measured: below).
  - Force: one constant force on SDL's steering axis (`SDL_HAPTIC_STEERING_AXIS`, Linux direction
    0x4000), endless, the wheel's auto-centre off (AC's `DIPROPAUTOCENTER_OFF`), capped at 30 % as
    on Windows. The level sent is the smallest that SDL's own DirectInput backend turns back into
    DirectInput's magnitude (`level * 10000 / 0x7fff`), so both systems mean the same force.
  - Not as on Windows: no exclusive access (evdev has none for force feedback); a device
    unplugged and plugged in again is found at the next start only.

**How a Windows `controls.ini` maps on Linux** (read and written as on Windows; `rustyAC`
writes only its own `rustyac_controls.ini`, which on Linux keeps `[CONTROLLERS]` too):

| Key | Windows (acs.exe) | Linux (rustyAC) |
|---|---|---|
| `JOY=n` | the n-th device of DirectInput's enumeration (the game never reads `[CONTROLLERS]`; CSP re-sorts by it) | the device whose product GUID is `[CONTROLLERS] PGUIDn`, built from SDL's vendor and product ids (`C24F046D-0000-0000-0000-504944564944` is a G29); a listed device that is missing keeps its number, empty ("not connected"); unlisted devices follow in SDL's order. No `[CONTROLLERS]`: SDL's order. `__IGUIDn` (instance GUIDs) and `CONn` (Windows' names) are not used: neither exists on Linux |
| `AXLE=k` | `DIJOYSTATE2`'s slot: X, Y, Z, Rx, Ry, Rz, slider 0, slider 1 | the same slot: Linux's `hid-input` gives HID's X..Rz, Slider and Dial the evdev codes 0..7 in that order; SDL numbers only the axes a device has, so the codes come from the device (`EVIOCGBIT`). Other codes (`ABS_WHEEL`, `ABS_GAS`...) get no slot |
| `BUTTON=b` | DirectInput's button b | SDL's button b (evdev's key codes in order from `BTN_JOYSTICK`, as `hid-input` numbers HID buttons) |
| `INPUT_METHOD=X360`, `[X360]` | XInput pad 0 | the first SDL gamepad that is not a wheel; an Xbox-layout pad is listed under its `JOY` number but read as the pad, as Windows does with XInput's twin |

**Proof in WSL** (`re/scratch/taskP3/`): WSL has no pads, but its kernel has `uinput` and evdev
as modules. `fakedev.py` (as root) makes two kernel devices, an Xbox 360 pad as `xpad` reports one
(045e:028e) and a Logitech G29 (046d:c24f) with force feedback (`FF_CONSTANT`, `FF_GAIN`,
`FF_AUTOCENTER`) and axes X (0..65535), Z and Rz (0..255), a 10-bit slider and a hat, but **no Y**
(so the slot map is tested), sets them to raw values and sends the same values to the example
`linux_input_check` (`l4run.sh`). That goes further than SDL's virtual joystick, which the prompt
named: the virtual joystick skips the kernel, SDL's evdev code and its pad mappings, and has no
haptic, so force feedback could not have come out of it. The example reads the devices through the
Linux path and computes Windows' (XInput's raw state as it is; DirectInput's value of the raw
value), runs both through AC's classes and compares; the script answers the kernel's force
uploads and compares each with DirectInput's magnitude. Bindings: AC's defaults, `[CONTROLLERS]`
with the pad as JOY 0 and the wheel as JOY 1, while SDL lists the wheel first.

| Check | Result |
|---|---|
| unit tests (Linux): every XInput stick value and trigger byte back through SDL's numbers; every raw value of the ranges 0..255, 0..1023, 0..4095, 0..16383, 0..65535, -32768..32767, -511..512 through SDL's float scaling to DirectInput's value; every magnitude -10000..10000 back out of SDL's DirectInput backend; the `[CONTROLLERS]` order; the slot map | pass (`l4_b2.log`) |
| the device list | JOY 0 the pad (read as the pad), JOY 1 the G29 (steering wheel, force feedback, steers), as `[CONTROLLERS]` says |
| 400 pad states (random, the dead zone's edges, the ends), `JoypadCarControl` on both | **400 IDENTICAL** (`l4_run2.log`) |
| 400 wheel states (all four axes, hat, 16 buttons), DirectInput's state and `DiCarControl` on both | **400 IDENTICAL** (before the range fix: 32 one-unit misses on the 10-bit slider, `l4_run1.log`) |
| 53 forces (0, ±1, ±1.5, NaN, tiny, random), what reached the kernel vs DirectInput's magnitude | **53 IDENTICAL**: constant force, direction 0x4000, endless, level back to the magnitude; unchanged magnitudes send nothing, as on Windows |
| 6 rumbles (0, 1, over 1, below 0, NaN) | **6 IDENTICAL**: the kernel's strong / weak = XInput's motor words |
| the wheel's set-up | the kernel saw gain 100 % and auto-centre 0 |
| clippy `-D warnings --all-targets -p rustyac-game` (Linux with `wgpu`; Windows with and without); wasm32 clippy (`rustyac-web` all targets, wasip1 lib + bins) | clean |

**Needs real hardware (L8):** a wheel's force direction (SDL's 0x4000 with a positive level is the
convention, but each kernel driver turns it into its own motor sign: a real wheel must pull the way
the car does); Windows' DirectInput rounding of a device range to ±10000 (the MulDiv model is
Wine's: read one wheel's raw values on both systems); pedal and wheel ranges and the axis codes
real drivers give (Logitech's `hid-logitech`, Fanatec's `hid-fanatecff`, Moza and Simagic on
`hid-pidff`); hot-plugging; SDL's mapping for pads other than Xbox ones (a DualShock is a gamepad on
Linux but a plain DirectInput device on Windows, where AC can't use it as the pad).

### 12.2 L5: the shared memory in `/dev/shm`

`shm.rs` now builds on Linux too: its pages, writers and timing are the same code. Only its two
Windows calls have a Linux twin (`shm_unix.rs`); the Windows lines are as they were (only
`cfg(windows)` added above them), and P3a's `shm_none.rs` is gone.

- **Names and layout:** `Local\acpmf_physics`, `acpmf_graphics`, `acpmf_static` become POSIX
  shared memory `/acpmf_physics` ... (`shm_open`), the files `/dev/shm/acpmf_physics` ..., with
  the same bytes. Each file is whole 4096-byte pages, as Windows rounds a mapping (a reader may
  map its own, longer struct). Mode 0600, the user's own, as Windows' default for a session's
  objects.
- **After the drive:** the files stay, with `status` = `AC_OFF`, as a Windows object stays while a
  reader holds it; the next drive writes into the same files (the console says "still held open"
  then).
- **Two writers:** rustyAC refuses to publish while `acs.exe` (under Proton or Wine the process is
  still called that, `/proc/<pid>/comm`) or another `rustyac` runs, as on Windows.
- **Who reads it on Linux:** tools that read AC's layout from `/dev/shm/acpmf_*`: Spacefreak18's
  `simapi` / `simd` (it makes those files for AC under Proton, through `simshmbridge`, which copies
  the Wine mapping out to `/dev/shm`; its docs check AC by `hexdump /dev/shm/acpmf_physics`) and
  `wine-linux-shm-adapter`. With rustyAC native, no bridge is needed: rustyAC writes the files
  those tools read. SimHub itself is Windows only. AC's Python apps that open the pages by their
  Windows name (`sim_info.py`) do not run on Linux anyway (section 7).

| Check | Result |
|---|---|
| Linux unit test: a page made, written, made again (`existed`), 4096 bytes in `/dev/shm` | pass |
| Linux: `the_static_page_holds_the_hybrid_as_built` (was Windows only until L5) | pass |
| the same recorded drives (`car_random`, `conditions_spa_cold_green_wind`), `--replay <drive> --headless --realtime` (the paced loop with every sink); Windows: a script holds the three named mappings (as a reader would) and dumps them after the drive (`shm_win.ps1`); Linux: `/dev/shm/acpmf_*` copied after the drive (`shm_linux.sh`) | **6 of 6 pages byte-identical** (4096 bytes each; 68 to 436 non-zero bytes: the physics page at the last step, the graphics page at `AC_OFF`, the static page) (`run/shm/`) |
| clippy `-D warnings --all-targets -p rustyac-game` (Linux with `wgpu`; Windows with and without) | clean |

A third drive (Laguna Seca's pit, t18) could not run on Windows: Super started Assetto Corsa
during the runs, and rustyAC refused to publish next to it, as it should. (The second drive's run
ended two seconds after AC started; AC writes its own pages every frame and its static page after
loading, so nothing of rustyAC's was left in them.)

### 12.3 L6: sound, the licence, the required-files list

**FMOD Engine 2.03 for Linux (done).** The library is Firelight's `fmodstudioapi20315linux.tar.gz`
(fmod.com, FMOD Engine 2.03.15, Linux), unpacked by Super in `ignored/fmod/fmodstudioapi20315linux/`
(`api/core/lib/x86_64/libfmod.so.14`, `api/studio/lib/x86_64/libfmodstudio.so.14`). The game looks
for both next to its program (the Linux zip, L7), then where the system's loader finds them
(`LD_LIBRARY_PATH` in the proofs). `crates/rustyac-audio/src/fmod/native.rs` binds `raw`'s 1.08
functions to 2.03's C interface (`libloading`, a new dependency of `rustyac-audio` off Windows,
already in the lock file through other crates): 50 of the 65 have a 2.03 C function with the same
arguments (`getLowLevelSystem` is 2.03's `getCoreSystem`), and 15 are translated as `web/sound.js`
translates them for the browser (the version answer 0x10812; `setParameterValue` to
`setParameterByName`; `getMaximumDistance` to `getMinMaxDistance`; the listener with no
attenuation position and 1.08's default before the first set; `Studio::System::create` with
2.03's header version; both advanced-settings structures; `getCPUUsage`'s two structures as
1.08's one; and the `bool` arguments as `FMOD_BOOL`). Unlike the browser's build, the native one has
`Geometry::addPolygon` and runs the game's two DSP plug-ins from the banks: the plug-in ABI
(`FMOD_DSP_DESCRIPTION`, `FMOD_DSP_STATE`, the parameter descriptions, the data-parameter types)
is the same in 2.03's headers as in 1.08's, and 2.03 accepts the game's plug-in SDK version 108.
The credit "Audio engine: FMOD Studio by Firelight Technologies Pty Ltd." is printed when the
sound starts.

Proofs (`re/scratch/taskP3/`):

| What | Against | Result |
|---|---|---|
| The `sound` area's 18 drives: the port's side on Linux (`tape_proof`, a new example: the page's `sound_proof` with native paths; `tapes.sh`) | the page's 2.03 HTML5 path in node (`page18.sh`: `tools/web_checks/task41/node_proof.mjs` on this branch's site) | **18 / 18 identical** call logs (`snd_cmp.py`, `l6s_cmp18.log`) |
| the same 18 | Windows' port side with FMOD 1.08 (`audio_oracle run --side port`, `desk18.sh`) | 11 identical; the other 7 differ only where FMOD 2.03 ends an event earlier than 1.08 (it answers stopping or stopped where 1.08 answers playing), the same 7 as the page in Task 41 (`docs/port/web_sound.md`) |
| The area's three end-to-end rows: Linux's `rustyac --replay ... --headless --audio-script <the game's log>` (`e2e_linux.sh`) | Assetto Corsa's own sound code (`audio_oracle run --side ac`, FMOD 1.08) | **3 / 3 identical** (`logdiff.py`), the game's own hashes |
| The mix (WAV, 3 drives, levels per second from each file's first sound, `levels.py`) | Windows' port, FMOD 1.08 | 0.36 to 0.76 dB RMS apart (Windows against itself: 0.10 to 0.13 dB; the page without the plug-ins was up to +8 dB on trackside) |
| A real-time drive in WSLg (`listen.sh`: `--headless --realtime --audio-log`) | | FMOD found one output device (WSLg's PulseAudio, `PULSE_SERVER`), the game held its socket, the mixer ran the 24 s at 1.6 % of a core. **Whether it is heard is Super's to check** (`listen.sh`, by ear) |

Two things the comparison leaves out, both FMOD's and not the mapping's: the setup's loop over
the sound devices (`snd_cmp.py` skips `getNumDrivers` / `getDriverInfo`: this PC has 5 under
Windows, WSL none without the WAV writer), and in its clock-less mode FMOD 2.03 mixes a few silent
blocks while each bank loads (about 1 s more silence before the drive's first sound than 1.08), so
WAV files are compared from their first sound. A headless run without `--audio-log` or
`--audio-wav` has no sound at all, as on Windows. Windows: the `sound` area's quick rows 4 / 4
identical (`l6s_quick_sound.log`); clippy `-D warnings --all-targets` clean on Linux, Windows and
both wasm targets, `audio_oracle`'s too.

**The licence** (`LICENSING.md`, done now as the prompt asks): an entry for FMOD Engine 2.03.15
for Linux and macOS (the release zips carry Firelight's unchanged `libfmod` / `libfmodstudio`,
under the FMOD EULA, not the GPL, loaded at run time through the C interface; the credit "Audio
engine: FMOD Studio by Firelight Technologies Pty Ltd." when the sound starts and in the zips'
notices), and the FMOD section says the Linux and macOS zips carry the libraries and that FMOD is
in no release's Corresponding Source. The section-7 permission itself needed no change (it names
the FMOD Engine, not the DLLs).

**The required-files list:** `web_pack --config <cars ["*"], tracks ["*"]> --required <folder>`
(`docs/flags.md`) probes every car and track as the pack does (`files_read_by_drive` +
`files_of_picture` + the sound banks per car and track, the shared files, AC's launcher's files)
and writes two manifests in the pack's format, paths and sizes only (no hashes, nothing copied):
`base.json` (Kunos' cars and tracks; DLCs are Kunos' too, so a player missing one sees that
DLC's cars or tracks named as missing, as section 5 planned) and `everything.json` (mods too).
On this install (about 5 minutes; `re/scratch/taskP3/required/`, `l6_required.log`):

| List | Cars | Tracks and layouts | Shared | AC's launcher | **In all** |
|---|---|---|---|---|---|
| base | 178 (15.4 GB) | 46 (22.7 GB; layouts share files) | 1.18 GB | 0.47 GB | **28.6 GB, 19,714 files** |
| everything | 189 (17.6 GB) | 64 (30.8 GB) | 1.18 GB | 0.54 GB | **34.3 GB, 21,372 files** |

Left out of both (28): content made for Custom Shaders Patch (CSP is Windows only) and two DLC
cars this install does not own. Against section 5's 38 GB for the whole folder: the rest is what no
drive reads (CSP, its content, unused files). Checks: `web_pack` clippy `-D warnings --all-targets`,
its 6 tests; the `browser` area (its flags check now lists `--required`).

**Split into the base game and the DLCs** (the lead chat's answer after session 1). How a car or
track is assigned: by **the DLC key in its models' headers**, the game's own rule. A kn5 of
version 6 and up carries a key after its version (0 for the base game); `KN5IO::load` refuses a
model whose key the player's Steam account does not own, and `SteamInit` maps each key to a DLC's
Steam app (`rustyac-game`'s `steam::DLC_KEYS`, 11 of them). The apps' names are Steam's own,
from its local app cache (`appcache/appinfo.vdf`, each app's record read by its id and length,
`re/scratch/taskP3/dlc_names.py`); Steam's install record (`appmanifest_244210.acf`) lists the
same 11 apps as installed depots. Kunos' `dlc_ui_car.json` / `dlc_ui_track.json` markers (what the
launcher shows a DLC badge for) agree with the keys on every marked car and track, but miss two
Kunos cars that carry a DLC key without a marker (`ks_lamborghini_countach_s1`,
`ks_lamborghini_gallardo_sl_s3`): the keys are the rule, the markers are not
(`re/scratch/taskP3/dlc_survey.py`). `web_pack --required` now writes `base.json` (Kunos' content with
key 0, the shared files, AC's launcher's), one `dlc_<app>.json` per DLC (its cars and tracks and
their own launcher pictures, no shared files: checked only when one of them is picked, "this car
needs the Dream Pack 1 DLC") and `everything.json` as before. A Kunos model with a key of no DLC
in the table stops the run. Mods that reuse a DLC's models carry its key too (two here:
`bdc_streetspec_ae86_v4`, Japanese Pack; `urd_darche_992_23`, Porsche Pack III): they stay in
`everything.json` only, and L7's check of a mod (whether it loads) is where the missing DLC shows.

| List (`re/scratch/taskP3/required/`, `l6d_required.log`) | Steam app | Cars | Tracks and layouts | **Size, files** | Steam's depot |
|---|---|---|---|---|---|
| `base.json`: the base game | 244210 | 86 | 36 | **17.6 GB, 11,016** (shared 1.18 GB, launcher 0.20 GB) | 27.5 GB |
| `dlc_347990.json`: Dream Pack 1 | 347990 | 10 | 4 (`ks_nordschleife`: four layouts) | 2.04 GB, 1,128 | 2.82 GB |
| `dlc_404430.json`: Dream Pack 2 | 404430 | 10 | 2 (`ks_barcelona`) | 1.23 GB, 1,046 | 1.70 GB |
| `dlc_423630.json`: Dream Pack 3 | 423630 | 9 | 2 (`ks_brands_hatch`) | 1.23 GB, 978 | 1.96 GB |
| `dlc_467980.json`: Japanese Pack | 467980 | 12 | 0 | 0.94 GB, 911 | 1.50 GB |
| `dlc_493190.json`: Red Pack | 493190 | 7 | 2 (`ks_red_bull_ring`) | 1.21 GB, 801 | 1.73 GB |
| `dlc_509350.json`: Tripl3 Pack | 509350 | 3 | 0 | 0.26 GB, 364 | 1.44 GB |
| `dlc_526060.json`: Porsche Pack I | 526060 | 7 | 0 | 0.67 GB, 710 | 1.19 GB |
| `dlc_540710.json`: Porsche Pack II | 540710 | 9 | 0 | 0.85 GB, 642 | 1.10 GB |
| `dlc_540711.json`: Porsche Pack III | 540711 | 8 | 0 | 0.87 GB, 592 | 1.20 GB |
| `dlc_619680.json`: Ready to Race Pack | 619680 | 10 | 0 | 0.95 GB, 875 | |
| `dlc_675590.json`: Ferrari Pack (Steam's name; the 70th Anniversary pack) | 675590 | 7 | 0 | 0.75 GB, 651 | |
| `everything.json`: DLCs and mods too | | 189 | 64 | **37.4 GB, 21,969** | |

The base game and the 11 DLCs add up to session 1's Kunos list (28.6 GB, 178 cars, 46 tracks and
layouts): nothing is lost or counted twice. Each list is smaller than its Steam depot (what no
drive reads: unused files, CSP content). `everything.json` grew since session 1 (34.3 GB, 21,372
files): the install's mod tracks changed in between, not the code (session 1's program gives the
same 37.4 GB on today's install). Checks: `web_pack` clippy `-D warnings --all-targets`, its 7 tests
(one new: a model's header names its DLC); `docs/flags.md` says what `--required` writes.

### 12.4 Resume here (P3b), plan changes, not done

- **P3b is done.** Next: L7 (the folder / zip chooser, which checks `base.json` and the DLC
  lists), then L8 (the hardware list below).
- Tools (`re/scratch/taskP3/`): `fakedev.py` + `l4run.sh` (L4, as root), `shm_win.ps1` /
  `shm_linux.sh` (L5; never while Assetto Corsa runs), `all.toml` + `web_pack --required` (L6's
  list), `tapes.sh` / `page18.sh` / `desk18.sh` / `snd_cmp.py`, `e2e_linux.sh`, `levels.py`,
  `listen.sh`, `smoke.sh` (L6's sound), `wsl.sh` / `wasm.sh` (builds, wasm clippy; run `wsl` with
  `MSYS_NO_PATHCONV=1` from Git Bash).
- **Plan changes:** **L7**'s folder / zip check reads these manifests: ship `base.json` and the 11
  `dlc_<app>.json` (made from a full Kunos install: paths and sizes of Kunos' files, none of their
  content) with the native zips; missing base files: "this folder is not a complete Assetto
  Corsa"; a picked car or track in a DLC list whose files are missing: "this car needs the <name>
  DLC" (the names: the table in 12.3, to carry into L7's code). Mods are checked when chosen
  (whether they load), since no shipped list can know them.
  **L8** gains the hardware list of 12.1 (a real wheel's force direction and DirectInput's
  rounding on Windows against Linux, real pedal ranges, hot-plugging, non-Xbox pads) and a
  real Linux PC's PulseAudio / PipeWire listen. Nothing else in L7 / L8 changes.
- **Not done:** the hardware checks (L8); hot-plugging a wheel during a drive
  on Linux (found at the next start only); a Windows run of the third page drive (Assetto Corsa
  was running).
- **Windows unchanged:** every Windows line of the changed files is as it was (`cfg` attributes
  and `cfg!` added, the Windows strings the same); quick proofs of every area the changed files
  touch: fresh 63, csp 71, sound 4, replays 6, ai_page 10, launcher 1, dumps 6 IDENTICAL, browser
  18 IDENTICAL on its rerun (its one difference in the first run was the flags check: `docs/flags.md`
  now lists `--required`) (`quick_l5.log`,
  `quick_l6_browser.log`).

## 13. Task P3c: the launcher on wry, the game-files chooser, packaging (L7 to L8)

### 13.1 L7 part 1: the portable pieces (done, `rustyac-content`)

For every platform (the web build and the Windows launcher wire them in with Task W5):

- **`imports`**: what a chosen folder or zip holds: the whole game (`content` with cars or
  tracks, and `system`), cars and / or tracks (`content/cars|tracks`, `cars|tracks`), or one car
  (`data.acd` or `data/`, and `ui/ui_car.json`) or one track (`models*.ini` or a `.kn5`, and
  `ui/`); a folder or zip with only one folder in it is looked into (a zip of a folder).
  **`Layers`** lays the extra imports' cars and tracks over the base's `content/cars` and
  `content/tracks` (the base wins, then the first extra), reads every file in place, and is a
  `vfs::Vfs`, so the game's readers need nothing new; a zip base stands at `<zip>/<folder>`.
  `Layers::open` gives the player's messages ("Assetto Corsa's install folder wasn't found:
  choose the folder with the game files", "… holds cars or tracks only …", "… holds no cars or
  tracks …"). **`Remembered`**: the choice in `game_files.txt` (`root=`, `extra=`) under
  `$XDG_CONFIG_HOME/rustyAC` (else `~/.config`), `~/Library/Application Support` on macOS,
  `%APPDATA%` on Windows.
- **`zip`**: only the central directory is read when the zip is opened; each file is read out of
  the archive when asked for and checked against its CRC; zip64; stored and deflate (anything
  else, or an encrypted entry: "unzip it and choose the folder"). `miniz_oxide` and `crc32fast`,
  already in the tree, pure Rust.
- **`required`**: `base.json` and the `dlc_<app>.json` lists (12.3) read back; `check_full`
  ("this folder is not a complete Assetto Corsa: N files of the base game are missing:
  content/cars/abarth500 (2 files), system/data (1 file), …"), `check_pick` ("this car needs the
  Japanese Pack DLC"), `loads` for anything in no list (the car's data and the models its
  `lods.ini` names, or the layout's models, opened as kn5; a model carrying a DLC's key needs that
  DLC's files). The DLC table (key, app, name) moved here from `web_pack`, which uses it.
- Tests on made-up folder trees and zips (built in the test, zip64 too): 9 kinds of folder and
  their zips, layered reads, the messages, a mod's DLC key; and on this PC the real lists against
  the real install (11,016 base files there, a base car loads). Linux, Windows and both wasm
  targets clippy clean.

### 13.2 L7 part 2: the launcher on Linux (built, not yet proved)

- `crates/rustyac-launcher/src/shell_gtk.rs` (the module `shell` on Linux) and `sys_unix.rs` (the
  bridge's host from GDK / GLib): a GTK window with WebKitGTK 4.1 through `wry` 0.58 (no tao, no
  x11 feature), the same `Bridge`, theme, script steps and log as the WebView2 shell. The pieces
  that do not depend on the browser moved verbatim from `shell.rs` to `page.rs` (theme, events,
  steps, the wizard script, the controls page, Drive's command line, which now spells its paths
  the system's way through `os_path`: unchanged on Windows).
- **The bridge's synchronous requests:** WebKitGTK's custom schemes (and WKWebView's) give no
  synchronous loads, and the theme's `$.ACCall` is `async: false`: the first synchronous request
  failed inside WebKit ("loadResourceSynchronously … internal error") and the page hung. The
  page's XMLHttpRequests now go to a small server of the launcher's on 127.0.0.1 (a free port, a
  random token in every path, one write per answer: two writes waited on the delayed ACK, 50 ms a
  request), which hands each to the main loop; `http://ac/` POSTs (CEF's
  `OnBeforeResourceLoad`) are rewritten in the same hook. URLs are spelled as Chromium spells them
  (host lower case, an empty path `/`), so the log matches Windows'. A scripted run's proxy
  (127.0.0.1:9) leaves 127.0.0.1 alone.
- **The chooser** (`choose_game_files`, before the theme unless `AC_ROOT`, `--ac-root`, a script
  or a transcript names the folder; `--choose-files` brings it back): the remembered choice when
  it still opens and checks out, else rustyAC's own page: "Assetto Corsa found in <folder>. N cars
  and M tracks." or the message of 13.1, **Change… (a folder)** / **Change… (a zip)**, **Extra cars
  and tracks** (Add a folder… / Add a zip… / Remove), **Continue** only when the choice checks out
  against `required/base.json` beside the program. GTK's native file chooser (portals where the
  desktop has them).
- **Drive** checks the race's track and every distinct car (`check_pick`, else `loads`) and shows
  the message instead of starting the game. The game gets `AC_ROOT`, or `RUSTYAC_GAME_FILES` (the
  remembered file) when a zip or extra roots are in the choice: the game (off Windows) then mounts
  the same layers at its start (`Remembered::mount_file`). FMOD's `loadBankFile` takes a bank the
  disk does not have from the mounted files (`LoadBankMemory`, `fmod/native.rs`).
- New crates (Linux only; every Windows entry of the lock file keeps its version, only second
  versions were added): `wry`, `gtk`, `webkit2gtk` and what they pull, in `LICENSING.md`
  (61 names, and WebKitGTK's own entry). `docs/flags.md`: `--choose-files`, `RUSTYAC_GAME_FILES`.

**Measured, and where it stops.** Under Xvfb in WSL (`re/scratch/taskP3/l7_run.sh <name>`: a
click script of `tools/proofs/launcher/`, X11, WebKit's caches in the run's folder) the theme
loads and 2,600 to 2,700 bridge requests are answered, then the page stalls. Two causes found:

1. **WSL's `/mnt/c` is 33 times slower than Windows for the bridge's listing work**:
   `listcars` + `listtracks` + `listspecialevents` take **337 s** on Linux through 9P against
   **10.4 s** on Windows (`l7_time.sh`, the same three requests through `--transcript`). The main
   loop is busy that long.
2. While it is busy, the page's synchronous requests fail in WebKit with `NetworkError: A network
   error occurred` without reaching the server (`uimessage`, `carcount`, `uiready`, `getresults`…;
   a lone synchronous request on a free main loop is answered with status 200). Not yet known: a
   WebKit / libsoup limit (connections per host, a time limit) or something of the server's.

On a native Linux disk the listing should take about what Windows takes; this PC cannot show it
(the repo and AC's files are on `/mnt/c`, and files stay in the repo, rule 6).

### 13.3 L7 part 3: the page never waits on a listing, letter case, every read through `vfs`, the proof

**The `NetworkError`, found** (`l7_probe3.txt`: a page-side timer sends synchronous requests while
a listing runs): **WebKitGTK ends a synchronous request after 10 s** (`TimeoutError` at 10,012 ms;
Chromium, so the Windows launcher, waits as long as it takes). The theme sends its three listings
with `async=true` and polls `carcount` / `uimessage` synchronously meanwhile, so any listing longer
than 10 s on the main loop failed the polls, and the page stalled. WSL's slow disk only showed it:
a slow HDD or a network share does the same. The fix, in three parts, all Linux-only:

1. **The listings run on a thread of their own.** `Bridge::listing` (shared code, used only by the
   Linux shell) hands every request the theme sends with `async=true` whose handler reads files
   only (`listcars`, `listtracks`, `listspecialevents`, `listseries`, `listfiles`, `getiniasjson`,
   `getachievements`, `getskinmeta`) to a bridge without the window's host on one worker thread,
   in the order asked, as Windows answers them (the log keeps that order). The state they fill in
   and other requests read (`carcount`, `eventcount`, `generatecss`) is shared (`Arc<Mutex>`); on
   Windows every request is still answered in turn on the window's thread. Chosen over a cache or
   answering in parts: no stale lists, and it is the theme's own `async=true`.
2. **Synchronous requests on a port of their own.** After `listcars` the theme sends ~2,500
   asynchronous `getskinmeta`; WebKit counts its connections per host and port and queued a
   synchronous `uimessage` behind them past 10 s. The bridge's server now listens on two ports;
   the hook in the page sends `async: false` requests to the second, and the server never queues
   one of those on the listings' thread.
3. **`until` asks again**: wry keeps a script sent before the first page has loaded and drops its
   callback, so a script's first check never got its answer (the page sat "loading" for good in
   the step runner's eyes). A check unanswered for a second is asked again.

Also found on the way: **wry's `ipc` drops every message of a `file://` page** (it makes an
`http::Request` of the page's address and `http` refuses `file:///...`), so the page's errors and
console lines never reached the log (13.2's item 3): they now go to the bridge's server (a beacon
to `__report`). **`net::uri_path` wrote `file:////mnt/...`** for a Unix path (fixed off Windows:
the path's own `/` is the third). Requests on WSL's `/mnt/c` that still take long are printed
(`bridge: <url> answered after <s> s`).

**Letter case** (`vfs::on_disk`, `vfs::or_on_disk`): off Windows, a path that is not there as
spelled is looked for again ignoring ASCII case, one folder at a time from the deepest folder that
is there, each folder listed once and its names kept; two names that differ only in case: the
smaller. The game (every `vfs` call), the launcher (`files::Disk`) and the imports' folders and
disk fallbacks use it; the zip reader already ignored case. The launcher's theme pages go through it
too since v1.1.8 (`acfile://`, 13.6 item 2): through `file://` WebKit opened them itself, with the
disk's case, and a plain Steam folder (`modules/profile/profile.html`, the theme asks for
`modules/Profile/Profile.html`) left Start doing nothing (issue #5). What else opens a game file by
name, not through `vfs`: FMOD's banks (`studio_load_bank_file` falls back to `vfs::read`: covered);
CSP's `[USE: x.lua]` (`luaL_loadfilex` on a path `inipp::resolve_file` found with `std::fs`: CSP is a
Windows DLL, so Windows only today); Python apps' own `open()` and `import` (names the app wrote, not
covered: an app that spells its own files in another case than on disk fails here, not under
Proton); the theme's sounds and videos (GStreamer opens them: WebKitGTK gives it a custom scheme's
media as is, and GStreamer knows no `acfile://`, so the shell rewrites a media `src` to `file://`:
exact case, as in v1.1.7; the six click sounds match Steam's names, the videos are asked for
by their exact names, whether they play is not proven). SDL opens no game file. `tools/proofs/launcher_linux.sh`
drives every click script on such a folder. **Cost:** nothing for a path found as
spelled (the call is tried first); a path not there as spelled costs one more `lstat`, one per
folder up to the deepest one that is there, and a look-up in each kept listing below it (a folder
is listed once: about 50 bytes a name kept). A probe for a file that really is missing (the
game's `dlc_ui_car.json`, LODs) pays that each time. Shortcut: a file made after its folder was
listed and asked for in another case is not found. The unit test (`vfs`, mixed-case tree, the
"two names" case) needs a case-sensitive folder: under WSL's `/mnt/c` that is
`target\test-scratch\case-sensitive` (`fsutil file setCaseSensitiveInfo <dir> enable`, made here;
new folders inherit it); elsewhere it says it was not tried.

**The reads that went around `vfs`** (13.2's item 4): of ~130 direct `std::fs` reads in the game's
crates, the ones that read Assetto Corsa's folder now go through `vfs` (zips and extra roots, letter
case): the skins of a car (`session.rs`, `desktop.rs`), `skin_available`, the track models
(`desktop.rs`), `cfg/replay.ini`, `system/cfg/chase_cam.ini`, `pitstop.ini`,
`assetto_corsa.ini` (twice), the apps' car-file checks (`gui_apps.rs`, `console.rs`), the car
boundaries' model (`scene.rs`), `ppfilters` (`app_pp_filter.rs`); file times (`ai_line.rs`'s side
files, `car.rs`'s `proview_nodes.ini`, the fake-shadow stamp) follow the case only (a zip's files
have no time: the side files are then never "newer", `proview_nodes.ini` never fresh, as when it is
missing). The rest read the player's own folders (Documents, cfg, setups, replays, ghosts), the
program's folder, `/proc`, or are Windows-only (D3D11, DirectWrite, Python, YEBIS) or CSP's
(untouched). `race/shm.rs` reads `changelog.txt` from the working folder, as the game does.

**The proof** (`re/scratch/taskP3/l7_run.sh <name>`, `l7_cmp.py`): fresh Windows request lists
for this install, recorded as new gold (`LAUNCHER_GOLD=launcher_p3c sh
tools/proofs/launcher_record.sh`: `re/gold/launcher_p3c/`, 8 scripts, about 22,800 requests).
`launcher_record.sh` now passes `--player-cfg none --player-name "You, the player"`: the first
recording seeded the empty player folder from the real `Documents\Assetto Corsa\cfg` (Task 46c),
which chose another default car. Linux, the same `quickrace` script under Xvfb (waits x3, and 150 s
after the page is ready: WSL's listings go on for minutes, where Windows has them in seconds):

| | Windows (WebView2) | Linux (WebKitGTK 4.1, Xvfb, WSL `/mnt/c`) |
|---|---|---|
| script steps | 0 failed | **0 failed**, Drive started the Linux game, exit 0, the results page |
| requests | 2,849 | 2,979 (the progress polls: the page now polls while listing, as it was written to) |
| asynchronous requests (as a set) | 2,508 | **2,508**, the same but the personal best's lap time (the race is driven in real time) |
| synchronous requests (as a set, no polls) | 340 | 333: the same but the screen size (3072 x 1920 against Xvfb's 1600 x 900), the random AI opponent's name and nation, one `specialevents_neutral.ini` (timing), and six `getskinmeta/urd_darche_992_23/` that WebKit sends once (identical requests in flight: that car's skins start with `#`, so the URL ends before the skin) |
| `race.ini` written | | **identical** but the random AI opponent's name and nation |

The other seven scripts and the transcripts (every list through Linux's `--transcript
--fixed-host` against Windows') are next (13.6).

### 13.4 L8: the Linux tar.gz

`packaging/package_linux.sh <version> <inputs> <out>` (as `package.ps1` for Windows): the archive's
whole content is listed in the script and read back. **`rustyAC-v1.1.5-linux-x64.tar.gz`, 12 MB
(33 MB unpacked)**, made here from the WSL build (`re/scratch/taskP3/l8_dist/`): `rustyac`
(25 MB, SDL3 built in), `rustyac-launcher` (2.9 MB), `libfmod.so.14` and `libfmodstudio.so.14`
(Firelight's, unchanged, 1.6 MB each), `required/` (`base.json` and the 11 DLC lists), `HOW_TO_RUN.txt`
(`packaging/HOW_TO_RUN_LINUX.txt`: what a player needs, the FMOD credit), `linux_check.sh`, the
README, `LICENSING.md`, `THIRD_PARTY_NOTICES.txt` and the licence files. Unpacked and run as it is
(no `LD_LIBRARY_PATH`): no library missing (`ldd`), `--list-tracks` finds the install, a headless
drive loads FMOD from beside the program ("Audio engine: FMOD Studio by Firelight Technologies Pty
Ltd.") and writes its sound.

**What a player needs:** Linux x64 (X11 or Wayland), Vulkan drivers (Mesa's radv / anv or
NVIDIA's; Arch / CachyOS: `vulkan-icd-loader` and `vulkan-radeon` / `vulkan-intel` /
`nvidia-utils`), WebKitGTK 4.1 (`webkit2gtk-4.1`; Debian / Ubuntu `libwebkit2gtk-4.1-0`), and
their own AC files (a Steam / Proton install is found).

**`release.yml`:** a `linux` job on `ubuntu-24.04` (WebKitGTK's and GTK's dev packages, the build,
the tests that need no game files plus the launcher's, `package_linux.sh`) hands the tar.gz to the
Windows job, which publishes it with the others. FMOD's libraries and the lists cannot come from the
repository: the job reads `linux-inputs.tar.gz` from the pre-release `linux-inputs`, which Super
uploads once (`docs/release.md`, step 3b). **`platforms.yml`** gets the same two dev packages: since
L7 its Linux rows build the launcher, which needs them. Not run (no release in this task).

**Licences:** `LICENSING.md`'s table had 80 crates of the lock files missing (wry's macOS, Android
and optional-feature dependencies, which L7's check, made for Linux alone, did not see): now all
341, by `re/scratch/taskP3/l8_lic.py` (`cargo metadata` for every platform and feature, the
tools' lock files too). Five of them are MPL-2.0 (`cssparser`, `cssparser-macros`, `dtoa-short`,
`selectors`: wry's optional HTML parser, not built; `option-ext`); `tools/about.toml` accepts
MPL-2.0 (file-level, GPL-compatible), and `THIRD_PARTY_NOTICES.txt` is made again (366 crates,
167 licence texts, 12 lock files). `tools/web_pack/Cargo.lock` had not followed L7's new crates
(`--locked` refused it): updated offline, every version as the root lock's.

### 13.5 The tester's kit (CachyOS)

Super sends the tester (who owns AC but cannot run Steam) one file, the test build with its own
game files (13.6): `re/scratch/taskP3/l8_dist/rustyAC-test-linux-x64.tar.gz`, never a release,
never CI, never a public link (`_rules.md`, "Test builds for outside testers"). What the tester
does:

1. **Install** (Arch / CachyOS): `sudo pacman -S --needed webkit2gtk-4.1 vulkan-icd-loader` and
   the GPU's Vulkan driver (`vulkan-radeon`, `vulkan-intel` or `nvidia-utils`; CachyOS usually has
   it). `vulkan-tools` (for `vulkaninfo` in step 1) is optional: without it the step lists the
   graphics card with `lspci`.
2. **Unpack** anywhere: `tar -xzf rustyAC-test-linux-x64.tar.gz && cd rustyAC-test-linux-x64`.
3. **The game files** come with it (`rustyAC-test-pack.zip`, used by itself: no Steam, no AC
   install, no chooser). Without a pack (a release), a Steam install with Proton is found by
   itself; otherwise the launcher asks for the folder, or a zip of it.
4. **Run** `./linux_check.sh` (about 10 minutes) and send back the `rustyac-check-<time>.tar.gz` it
   makes. Its steps: the computer (distribution, kernel, CPU, RAM, GPU and Vulkan driver, audio
   server, the package versions, missing libraries); the game files (counts only: drivable and
   refused tracks, and without a pack which of Kunos' base-game tracks are missing; never the list,
   which names mods); the launcher
   (choose the files if asked, Drive a short race, two y / n answers); the frame check (a screenshot
   of the BMW M3 E30 at Laguna Seca after 8 s, off screen, to compare with Windows'); frame times and
   sound (a window, the AI drives 60 s: the end report's FPS and slowest frame, "did you hear the
   engine", "did the picture look right"); the devices (`--list-devices`); driving by hand
   (keyboard, pad or wheel, with force feedback on), then the close button, **the hang check** (the
   end report printed and the process still there 20 s later is recorded as a hang and killed);
   with a pad or wheel (an `Xbox pad on XInput slot` or a `JOY=` line in the devices step), two more
   answers (does it drive, does the force feedback pull towards the centre). **It collects** only
   what it lists at its top: no game, settings or replay file; the launcher's log without the values
   it sent (they can hold the driver name); home folder, user name and computer name replaced by
   `~`, `<user>`, `<host>`.
5. **The archive that comes back:** Super puts it, as received, in `ignored/linux_tester/` (made
   for it; ignored by git, read only for tasks). The next session unpacks it into
   `re/scratch/taskP3/tester/` and reads: `system.txt` (GPU, Vulkan driver, audio server, missing
   libraries), `frame_laguna.png` against the same drive's frames here (`run/pack.png` of 13.6 on
   WSL's lavapipe, and Windows' `re/scratch/taskP3/run/shots/win/laguna_m3_auto.png`, with
   `frames.py`), `window.txt`'s frame times, `hand.txt` (a `HANG` line is the hang check failing),
   `launcher.log` (failed requests), `devices.txt` and `answers.txt`; what fails becomes a fix with
   a test here, and the frame, frame times and hang go into 13.8.

### 13.6 The tester's pack (Super's request, done)

**What it is:** `rustyAC-test-pack.zip` beside the programs in the test tar.gz: the files the Linux
game and launcher read for a drive of `bmw_m3_e30` on `ks_laguna_seca`, Kunos' files only.
Made from `tools/web_pack`'s per-car and per-track lists (`files_read_by_drive`,
`files_of_picture`, the launcher's theme, `cfg`, `system`, fonts, the sound banks):

```
tools/web_pack/target/release/web_pack.exe --config re/scratch/taskP3/tp/pack.toml --out re/scratch/taskP3/tp/web
python re/scratch/taskP3/tp/make_pack.py "<AC folder>" re/scratch/taskP3/tp/web re/scratch/taskP3/tp/rustyAC-test-pack.zip
TEST_PACK=re/scratch/taskP3/tp/rustyAC-test-pack.zip packaging/package_linux.sh 1.1.5 re/scratch/taskP3/l8_inputs re/scratch/taskP3/l8_dist
```

`make_pack.py` leaves out FMOD's browser build and every file Steam did not write on the day it
wrote `acs.exe` (27 here, all in `content/fonts`: VRC's, RSS's and other mods' fonts, and two mod
copies over Kunos names). **2,521 files, 1,103 MB, 609 MB zipped; the test tar.gz is 589 MB**
(`package_linux.sh` with `TEST_PACK=`, which CI refuses).

**The programs:** `imports::test_pack()` (portable) finds the pack beside the running program.
The launcher (`choose_game_files`) uses it without asking and without the base-game check, its
window titled "Assetto Corsa Launcher (test pack: bmw_m3_e30 at ks_laguna_seca)", also with a
click script (a check); the car and track lists hold just what is in it. The game (off Windows)
mounts it when no `RUSTYAC_GAME_FILES` names a choice and `AC_ROOT` is unset or inside the pack
(the launcher names the pack's root there). `AC_ROOT` / `--ac-root` still override; the chooser is
unchanged otherwise.

**The proof** (`re/scratch/taskP3/tp/proof.sh`: the tar.gz unpacked into an empty folder, `AC_ROOT`
unset, `HOME` in the run's folder, no Steam, no `LD_LIBRARY_PATH`):

| | result |
|---|---|
| `--list-tracks` | `--track ks_laguna_seca (Laguna Seca)`, nothing else |
| frame check (8 s, off screen) | **PNG identical** to the same drive from the real install; the same end state (step 2,667, 91.0 km/h, gear 2) |
| sound | the pack's drive recorded, replayed with FMOD's non-real-time writer: **event log identical** to the real install's; FMOD from beside the program. The WAV repeats from the pack (twice identical) but not from AC's folder on `/mnt/c` (4,905,646 then 4,908,846 bytes: sample loading on the slow disk), so WAVs are not compared |
| launcher (quickrace's clicks with the M3 and Laguna Seca, Xvfb) | the theme loads, the grids fill with no errors, Drive passes its check and starts the game with `AC_ROOT=<pack>.zip/assettocorsa`, exit 0, 60 s of sound written (12 MB WAV). The last step (the results tab) fails as it should: 60 s is no lap of Laguna Seca, `race_out.json` has no laps, the theme says "Invalid results" |
| `linux_check.sh` end to end (`check_e2e.sh`: Xvfb, every answer y, the launcher and the hand drive closed with their close buttons) | exit 0 in 574 s; its frame identical to the proof's; no hang; a 1.2 MB archive with no home path, user or host name in it |

**Found on the way, fixed** (each a bug of L7 / L8, not of the pack):

1. **`\` between folders on the Linux disk:** a skin's `skin.ini` names the driver's suit as
   `driver_HELMET\helmet_1985\red`; Windows and the zip reader split there, Linux's disk did not, so
   the frame from AC's folder had no helmet or gloves textures (the pack's had them).
   `vfs::on_disk` now reads `\` as `/` off Windows (the letter-case test has the case).
2. **The launcher could not show its pages from a zip:** WebKit cannot open a `file://` page inside
   a zip (an error page, "The operation is insecure"). When the game files are laid (a zip, extra
   roots) the theme now comes from `acfile://game/<path>`, served from the layers and registered as
   local, secure and CORS-enabled (what `file://` may do); the bridge's absolute paths in the page
   resolve to the same scheme. A plain folder kept `file://` until v1.1.8, and WebKit read it with
   the disk's letter case: Start did nothing on Steam's lower-case `modules/profile/` (issue #5;
   the tester round drove the pack, so `acfile://`). Now every theme page is `acfile://`; a page or
   script of the theme that is not there, or a throw, is one line under the page (the rest on stderr
   and in `--log`); on Windows too since the P3e follow-up (a page WebView2 could not load, a throw, a
   `<script>` not found; proved with a theme copy whose `ui.js` throws, and no line on the real one:
   `re/scratch/taskP3eW/pageerr.sh`, `pageok.sh`). The theme's sounds and videos stay `file://`: every
   name the page asks for (`audio/*.wav`, `career/start.ogv`, `seriesN/start.ogv`) is lower case on disk.
3. **Drive's check refused every race:** AC writes `[CAR_0] MODEL=-` (the player's car is
   `[RACE] MODEL`), and the check took `-` for a car ("the car - is not there"). It never ran in the
   proofs: the dev build has no `required/` beside it. Now `-` means `[RACE] MODEL`, as the game reads it.
4. **The tar.gz held a stale launcher:** `cargo build -p rustyac-game --bin rustyac -p
   rustyac-launcher` builds only the `rustyac` binary (`--bin` applies to both packages), so
   `package_linux.sh` packed whatever launcher was there, and `release.yml` would have stopped at
   "rustyac-launcher is missing" on a fresh machine. Two builds now, in both.
5. **`linux_check.sh` asked the pad and wheel questions with no device** (`pad` matched "no Xbox pad
   on XInput").

**Found, not fixed: the required-files lists hold mods.** `base.json` (made by `web_pack
--required` from Super's install) lists files no clean install has: the `monaco_2017` track (a mod
whose `ui_track.json` has `"author": null`, so the catalog counts it as Kunos'), VRC and RSS suit
textures and a VRC driver model (`shared` gathers what every car read, mods included), 27 mod
fonts (`content/fonts` is taken whole) and mod layouts' `ui` files inside Kunos track folders
(`monza`, `spa`, `ks_silverstone`). On a clean install the chooser would say "this folder is not a
complete Assetto Corsa". The pack does not use the check; a release does. The fix (per-item shared
files, Kunos' tracks by a list rather than an empty author, fonts and `ui` by what Kunos items
read) and `--required` made again: a task of its own, before the first Linux release (13.8).

### 13.7 Resume 2: the answers and the rest

- **`linux-inputs`:** the pre-release's title and notes now say "Build inputs, not a release"
  (`docs/release.md`, 3b).
- **MPL-2.0:** none of the five crates applies Exhibit B ("Incompatible With Secondary Licenses"):
  their source files carry Exhibit A's header only; the text appears only inside their `LICENSE`
  copy of MPL-2.0 itself. File-level copyleft, GPL-3.0-compatible as used.
- **`release.yml` by hand:** "Run workflow" now has **Linux only**: the `linux` job builds and tests
  the chosen branch and packs the tar.gz with `Cargo.toml`'s version, kept as the run's artifact
  `linux-x64` (7 days); the publishing job is skipped; no tag needed. Steps: `docs/release.md`, 3c.
  It needs 3b's pre-release first.
- **`linux_check.sh` step 2:** counts only (13.5), the test tar.gz made again.
- **`career`'s failing step is Windows' too:** the Windows recording of `re/gold/launcher_p3c`
  (`target/proofs/launcher_record/cases.log`) ends `career: exit 1, 2716 requests, 1 failed steps`,
  on the same step, `until $('#career .series .datalist .item:not(.error)[data-id=series1]')`
  (why the theme marks it is not looked into). Not Linux's.
- **The seven other launcher scripts and the transcripts (13.3): not run** this session (the
  tester pack came first, and its fixes 2 and 3 above changed the launcher); next (13.8).

### 13.8 Resume 3: the base-game list from Steam, the safety net, the other scripts

**1. The base-game list, right by construction.** Steam keeps the file list of every installed
depot in `Steam\depotcache\<depot>_<manifest>.manifest` (protobuf: the payload section's
FileMappings, names in clear text here, `filenames_encrypted` 0); `appmanifest_244210.acf`'s
`InstalledDepots` names which manifest is installed: the base game is depot **244211** (23,490
entries, 19,614 files), each DLC is a depot of its own app id. `web_pack --required` now reads
them (`steam_depots`, `depot_files`; a unit test on a made-up manifest): a car or track layout gets
into a Kunos list only when every file it reads is shipped by some depot of AC, and each list keeps
only the files its **own** depot ships (shared and launcher files included). Found on the way: the
DLC cars' `ui/dlc_preview.png` and `dlc_ui_car.json` are in the **base** depot (the store card
for players without the DLC), so they leave the DLC lists; 8 files of `dlc_404430` were in no depot
(mod layouts' `ui` files in `ks_barcelona`).

| list | before (files) | after (files) | what left |
|---|---|---|---|
| `base.json` | 11,016 (86 cars, 36 tracks / layouts, shared 1,182 MB) | **10,883** (86 cars, 35, shared 804 MB) | `monaco_2017` (29), 27 mod fonts, 65 VRC / RSS suit, helmet and glove textures, 2 VRC driver models, 10 mod layouts' `ui` files in `monza`, `spa`, `ks_silverstone` |
| 11 `dlc_<app>.json` | 364 to 1,128 each | 358 to 1,102 each (11 to 32 fewer) | the 2 store-card files per car (base depot), `dlc_404430`'s 8 mod files |

Every list now holds 0 files outside its own depot (`re/scratch/taskP3/base3/survey.py`). **The
proof on a clean install**, through the zip path, nothing of the game copied
(`base3/stubs.py`: zips of **empty** files, since the check only asks whether each file is
there): `base_json.zip` (exactly `base.json`'s 10,883 names) and `base_depot.zip` (all 19,614
files of depot 244211, a clean Steam install of the base game by name). The new lists pass both,
`abarth500` passes, `ks_mazda_mx5_cup` is refused "this car needs the Japanese Pack DLC"; the old
lists on `base_depot.zip`: "this folder is not a complete Assetto Corsa: 133 files of the base
game are missing: content/tracks/monaco_2017 (29 files), content/driver (2 files), content/fonts
(27 files), ..." (the unit test `a_clean_install_passes_the_base_check`, on Windows and on Linux).
The new lists are in `re/scratch/taskP3/l8_inputs/required/` (both tar.gz files are made with them)
and in `re/scratch/taskP3/l8_dist/linux-inputs.tar.gz`, ready for `docs/release.md` 3b
(**upload it again**: the lists changed). The old lists stay in `base3/required_old/`.

**2. The tester's zip stored, not deflated** (`make_pack.py` writes `ZIP_STORED`; the existing pack
was rewritten entry by entry by `tp/restore.py`, CRCs checked, the same 2,521 files): 1,052 MB
(was 581 MB deflated); the test tar.gz is **581 MB** (was 588 MB), the release tar.gz 12 MB.

**3. The other seven scripts on Linux, quickrace again.** Super's install lost two tracks on
2026-11-25 (69, not 71), after `re/gold/launcher_p3c` was recorded, so every list differed by them:
fresh Windows gold for today's install, **`re/gold/launcher_r3/`** (`LAUNCHER_GOLD=launcher_r3 sh
tools/proofs/launcher_record.sh`: career fails its one step, the seven others 0). Linux
(`re/scratch/taskP3/base3/scripts.sh`: `l7_run.sh` with `GOLD=re/gold/launcher_r3
SETTLE=150000`, then `l7_cmp.py`):

| script | Linux steps | asynchronous requests (as a set) | synchronous, in order |
|---|---|---|---|
| quickrace | 0 failed (its first run: 1, below) | 2,508 = 2,508, 1 apart (the personal best's lap time) | 340 / 333 |
| career | **1 failed, the same step as Windows** (`#career .series ... series1`) | 2,507 = 2,507 | 208 / 202 |
| champs | 0 failed; the saved championship **identical** (its JSON but the random id) | 2,509 / 2,508: one `listfiles/champs` fewer (asked earlier, during the listings) | 528 / 405 |
| hotlap | 0 failed | 2,508, 1 apart | 319 / 312 |
| options | 0 failed | 2,507 / 2,506 | 244 / 233 |
| practice | 0 failed | 2,508, 1 apart | 322 / 315 |
| raceweekend | 1 failed (the page stops answering clicks: below) | 2,507 = 2,507 | 371 / 291 |
| special | 0 failed | 2,507 = 2,507 | 342 / 335 |

The synchronous differences are 13.3's (Xvfb's screen size, the random AI opponent, WebKit
sending identical in-flight `getskinmeta` once) plus **order**: the page's two slow listings
(`listspecialevents`, then `listseries`) take 190 to 240 s on WSL's `/mnt/c` (seconds on Windows),
so the theme's career and championship code runs earlier, while they are still going.

**Open: the page stops answering clicks (Linux, intermittent)** (found and fixed in 13.9). `until #drive .tracks
.item[data-track=magione]` failed in quickrace's first run (its second passed) and in raceweekend
every time (three runs). What is known:
- **Not** the listings' overlap: the listings (`listspecialevents` then `listseries`, 190 to 240 s
  on WSL's `/mnt/c`) end long before the step with `SETTLE=300000`, and it still fails.
- **Not** the first-run language screen: both sides show it (an empty player folder) under the
  whole script, Windows too (`target/proofs/launcher_record/quickrace/out/quickrace_setup.png`); the
  steps click hidden elements on both.
- In a failing run the page's last output is "setting race laps to: 5"; the next steps' clicks
  (the cars tab, `abarth500`, the tracks tab) send **no** request and log nothing, where Windows
  sends `setsetting/race?CAR_0/SKIN=...` and logs "Summary redraw: car" at once; `until` on the cars
  grid still passes (the elements are there), and `js` steps' exceptions no longer reach the log.
  At the launcher's exit WebKit says "WebProcess didn't exit as expected after the UI process
  connection was closed": the page's web process is stuck or its event handling is.
- The theme logs `TypeError: null is not an object (evaluating '_localized[key + "_name"]')` 28
  times a run on Linux, never on Windows (wrong: Windows logs it too, in Chromium's words, 13.9) (it reads `career_neutral.ini`, 14 bytes on both, at line
  1,379 of 2,900, Windows at 2,798: its career locale code runs while the listings still go); also
  in the passing runs, so not shown to be the cause.
- Reproduce: `GOLD=re/gold/launcher_r3 SETTLE=150000 bash re/scratch/taskP3/l7_run.sh raceweekend`
  in WSL (about 10 minutes); `re/scratch/taskP3/base3/probe_rw.txt` is the script cut at the step,
  with screenshots and probes (`SCRIPT=`). Next: why the clicks stop (a hung synchronous request
  to the bridge's second port, or a script loop in the web process: WebKit's inspector or
  `WEBKIT_DEBUG`, a `gdb` backtrace of `WebKitWebProcess` at the stall), then whether a real Linux
  disk (the tester's) shows it at all.

**Transcripts** (`base3/tr.sh win|linux`, every `re/gold/launcher_r3` list through `--transcript
--fixed-host` from an empty player folder, `base3/trcmp.py`: answer for answer with the AC folder and
the player folder written as `<AC>` / `<DOCS>`, `file:///C:/` and `file://` + `/mnt/c/` as one URL form, and each
answer header's raw size left out, since the folder's spelling changes it): **22,831 of 22,831 answers identical**, all 12
lists (career 2,717, champs 3,039, hotlap 2,829, options 2,753, practice 2,832, quickrace 2,850,
raceweekend 2,880, special 2,851, probe 55, replays 15, results 7, videomodes 3). Windows answers a
list in about 15 s, Linux on `/mnt/c` in about 9 minutes.

**4. The safety net.** A failed base-game check is no longer a refusal: the chooser shows the
message ("this folder is not a complete Assetto Corsa: 39 files of the base game are missing:
content/tracks/monza (39 files). If this is your Assetto Corsa all the same, **Continue anyway**
uses it as it is (not asked again for this folder).") and its button says **Continue anyway**;
taken, `game_files.txt` gains `accepted=<folder>` (`Remembered::accepted`), and the check is not
run again while `root` is that folder (another folder is checked anew). A folder that does not
open, or holds no AC, is still refused; a picked DLC car or track whose DLC is missing is still
refused for that car or track only (`check_pick`, unchanged). **Proof**
(`re/scratch/taskP3/base3/warn.sh`: the release tar.gz unpacked into an empty folder, `AC_ROOT`
unset, the remembered root a zip of empty files named as `base.json` without `monza`, Xvfb): run
1 opens the chooser with the warning (screenshot `base3/warn/focused.png`), Tab to **Continue
anyway**, Enter: the theme's window opens and `game_files.txt` has `accepted=`; run 2 with the same
choice goes straight to the theme's window. (The status line now wraps with `overflow-wrap:
anywhere`, not `word-break: break-all`, which split "Continue anyway" mid-word.)

**Checks:** `web_pack` tests and clippy; `rustyac-content` tests on Windows and Linux (23); clippy
`-D warnings --all-targets` on `rustyac-content` and `rustyac-launcher`, Windows and Linux; the
launcher's tests on Linux; `run_all.sh --quick`: **every area IDENTICAL, 0 ERROR** (1 h 10; the
first try was killed from outside after 28 minutes, its one cut-off case showed as a stale line in
`gui/cases.log`). Windows: the shared code's change is the new `accepted=` line (read and written
only by the Linux chooser) and a test; the Windows launcher and game are unchanged.

### 13.9 Resume 4: the click stall found and fixed

**The `_localized` TypeError is not Linux-only.** The Windows recordings log it 28 times a run too
(`target/proofs/launcher_record/*/run.log`, every script), in Chromium's words: `TypeError: Cannot
read properties of null (reading 'series1_name')`; 13.8 searched for WebKit's wording only. It is the
theme's own (`career2.js` line 484 reads `_localized[key + "_name"]` while `career_neutral.ini`
gives no `text` section), on both, and nothing to do with the stall.

**The cause: WebKit's 6 connections to a port, held by the listings.** WebKitGTK (2.52, libsoup 3.6)
opens at most **6 connections to one host and port**; a 7th request to that port waits until one of
the 6 is answered. Shown alone (`re/scratch/taskP3/r4/wk_conn.py`: a `file://` page, a server on two
127.0.0.1 ports that holds `/slow` 30 s): with 5 slow requests pending a fast asynchronous one to the
same port takes 5 ms; with 6 pending it takes **29,021 ms**, while the other port answers in 4 ms
(asynchronous or synchronous). The launcher answered every `async=true` request of
`Bridge::listing`'s 8 kinds (`listcars`, `listtracks`, `listspecialevents`, `listseries`,
`listfiles`, `getiniasjson`, `getachievements`, `getskinmeta`) one at a time on the lister thread,
on the same port as every other asynchronous request. When a 100 to 130 s listing
(`listspecialevents`, then `listseries`, on WSL's `/mnt/c`) is at the head of that queue and 5 more
listings wait behind it, all 6 connections are taken and every other asynchronous request waits for
minutes: a click's `setsetting/race?CAR_0/SKIN=...` (asynchronous in the theme), and with it the
handler's callbacks ("Summary redraw: car") and the tracks grid. Seen in a probe run (`r4/rw_probe.txt`
+ a server log of every connection): the abarth500 click's requests reached the server only the
moment `listseries` was answered, 98 s later, all at once; in a run where `listseries` was the only
listing waiting (5 free connections) the same click went through at once. So it hangs on timing, not
on one step: why it was intermittent, and why a longer settle did not help (the career listings start
late and the 2,491 `getskinmeta` queue in the same line). A real slow disk or network share would do
the same; Windows answers a listing in seconds, so it never fills the 6.

**The fix** (`shell_gtk.rs`, Linux only): the listings get a **third port** of their own
(`serve_bridge` listens on three, `xhr_js` sends an `ac://` request whose host is in
`bridge::LISTINGS`, now one shared list, and that carries `async=true` there). Listings now only wait
behind listings (in their order, as before: the log keeps Windows' order); every other asynchronous
request has its 6 connections to itself, the synchronous ones theirs. The routing was checked on
made-up URLs (`ac://ListTracks/?async=TRUE` to the listings, `?async=trueish` and `getiniasjson`
without `async` not).

**Proof** (`re/scratch/taskP3/r4/proof.sh`: `l7_run.sh` with 13.8's settings, `GOLD=re/gold/launcher_r3
SETTLE=150000`, then `l7_cmp.py`; results in `r4/proof/`): **raceweekend 3 of 3 and quickrace 3 of 3,
0 failed steps**; the WebKit "WebProcess didn't exit" message is gone from all six.

| run | steps failed | synchronous, in order (Windows / Linux) | asynchronous (as a set) |
|---|---|---|---|
| raceweekend 1, 2, 3 | 0, 0, 0 | 371 / 364, 360, 364 (was 371 / 291, stopped) | 2,507 / 2,508, 2,507, 2,508 |
| quickrace 1, 2, 3 | 0, 0, 0 | 340 / 333, 329, 333 | 2,508 / 2,508, 2,507, 2,508 |

The asynchronous differences: the personal best's save (its date; in raceweekend a save the Windows
recording does not have, not looked into: it comes after the race, from the game's results), and in two runs `listseries`
not yet answered when the script ended (the launcher closes at its end). The synchronous ones are
13.3's and 13.8's (Xvfb's screen size, the random opponent, `getskinmeta` sent once, the order around
the slow listings).

**Rebuilt** with the fix (`packaging/package_linux.sh`, as `base3/lb2.sh`): the release
`rustyAC-v1.1.5-linux-x64.tar.gz` (12,033,834 bytes) and the test `rustyAC-test-linux-x64.tar.gz`
(609,180,521 bytes, 581 MiB) in `re/scratch/taskP3/l8_dist/`. **The test build Super sent** is
unlikely to hit the stall: with the test pack (one car, one track) every listing takes milliseconds
on a real disk, far from 6 waiting at once; it could on a full install on a slow disk. Sending the new
one is optional.

**Windows:** the shared change is `bridge::LISTINGS` moved out of `Bridge::listing` (the same list,
used by the Linux shell only); the Windows launcher's code is the same. Checks: clippy `-D warnings
--all-targets` on `rustyac-launcher`, Windows and Linux; `run_all.sh --quick launcher` on Windows:
**IDENTICAL** (1 of 1, 0 errors).

### 13.10 Resume here (P3c)

- **Done:** L7 (13.1 to 13.3), L8 (13.4, 13.5), the tester's pack (13.6), Resume 2 (13.7),
  Resume 3 (13.8), Resume 4 (13.9: the click stall), Resume 5's steps 1, 2, 4 and 5 (13.11: the
  tester's round 1 read, the G29's Linux layout and the force feedback log lines, `--ffb-test`, the
  round-2 update), committed on `web`.
- **Not done:** Resume 5's step 3, the wheel binding page (13.11: no such page exists on any
  system; about 2 sessions). Needs Super's call: build it as its own task, or leave binding to AC's
  launcher / Content Manager / `rustyac_controls.ini` and the known-wheel layouts.
- **Next (replaced by 15.1: round 2 is now one whole file, `rustyAC-test-linux-x64-r2.tar.gz`, with
  15.1's message; the update file is deleted):** Super sends the round-2 build; the archive comes back to `ignored/linux_tester/`; the next session reads
  `ffb_test.txt` (which way is left on Linux: 12.1's open question), `hand.txt`'s force feedback
  lines and slowest / latest step, and the pedal answer (the G29 layout's hardware check).
- **Super:** upload `re/scratch/taskP3/l8_dist/linux-inputs.tar.gz` again (`docs/release.md` 3b,
  `--clobber`: the lists changed); try **Linux only** (3c) before the first Linux release; merge `web`.

### 13.11 Resume 5: the tester's results (round 1), force feedback, round 2

The CachyOS tester's archive (`ignored/linux_tester/rustyac-check-20261127-173031/`, copied to
`re/scratch/taskP3/tester/`), read as 13.5 says.

| Check | Result | What was done |
|---|---|---|
| the machine | Ryzen 7 7800X3D, RX 7900 XTX on RADV (Mesa 26.3.1), KDE on Wayland, PipeWire 1.6.11, WebKitGTK 2.54.3, no library missing | none needed |
| launcher | AC's menu shown, Drive started the race (y, y) | two console messages explained (below) |
| the frame (`frame_laguna.png`) | the same picture as Windows' and lavapipe's | compared (below) |
| frame times, sound | 333.33 Hz, 0 late steps in the AI's 60 s, 119.6 FPS with vsync, slowest frame 9.4 ms; engine heard, no crackling (y) | none needed |
| devices | a Logitech G29 (`JOY=0`, force feedback) and a Leo Bodnar G25 shifter (`JOY=1`) | the G29's layout fixed (below) |
| drive by hand | steering, throttle, brakes worked; the wheel drove (y, y); 7 steps more than 3 ms late, at most 22 ms | the late steps are one stall (below); the log now says when |
| force feedback | **no** ("i had no FFB because my wheel wasn't calibrated and right bound for this rust version") | cause found and fixed (below), proved in WSL |
| the hang check | none: the process ended after its report (`exit 0`) | none needed |

**The frame** (`r5/frames3.py`, `frames.py`'s measures; side by side in `r5/frames3.png`): the
tester's RADV frame against WSL's lavapipe frame of the same command (13.6, `tp/run/pack.png`):
PSNR 38.66 dB, 2.64 % of pixels off by more than 8; against Windows'
(`run/shots/win/laguna_m3_auto.png`): 31.10 dB, 1.88 % off, 57.2 % identical; lavapipe against
Windows: 30.63 dB, 4.04 % off. The same picture (car, track, sky, HUD), placed a hair differently:
RADV is closer to Windows than lavapipe is. No call log comes from a tester's run (it is the
in-game `--screenshot`, not the page's `full_frame`), so this is pixels only, as 13.6's.

**The by-hand drive's 7 late steps are one stall, not seven.** `hand.txt`: step time max 25.031 ms,
start after due time max 22.041 ms, 8 steps more than 1 ms late, 7 more than 3 ms. One paced step
that takes 25 ms makes the next one start 22 ms late; at about 0.09 ms a step the thread then catches
up 3 ms a step: 22, 19, 16, 13, 10, 7, 4 ms late (7 steps over 3 ms), then about 1 ms (the 8th over
1 ms). It is **the start**: the first step
of a run is its slow one (one-time work: 24.1 ms in the tester's AI window, 38 to 99 ms in WSL). In
the AI window it is a spawn-sequence step, run unpaced, so never late (that run has 0 late steps).
In the by-hand drive with the test pack (the tester's case) the session begins in the ESC menu with
the car held, and step 0 is **paced**: the round-2 build's end report says so in WSL with the same
pack and command (`r5/run/e2e`, `linux_check.sh wheel`): "the slowest: step 0, at 0.00 s, paced",
"the latest: step 1, at 0.00 s". So the tester's 25 ms step was almost surely step 0 and the 7 late
steps its catch-up, before anybody drives (with the full install's GUI the first step stays
unpaced, `r5/esc.sh`, which is why a first look said otherwise). Round 2's `hand.txt` names the step
(the end report now gives the slowest and the latest step's number, time and whether it was paced:
`physics_thread.rs`, `Timing::step_max_at`, `late_max_at`) to confirm it on the tester's machine.

**The launcher's two console messages:**
- "Could not run filter on gforcex / gforcey": the theme's own (`js/ui.js` catches a missing entry
  in `widgetfilters` for those two sliders and logs it). Windows logs it too
  (`re/scratch/taskP3/l7win/quickrace/run.log` lines 2620, 2622). Nothing to fix.
- "Unhandled Promise Rejection: NotSupportedError: The operation is not supported.": the theme's
  click sounds. `$.playsound` (`themes/.base/ac.utils.js`) calls `audio.play()` on `audio/*.wav`
  without catching its promise. WebKitGTK plays media through GStreamer; without GStreamer's WAV
  parser (`wavparse`, in the good plugins) the play is refused with exactly this message. Shown
  alone (`r5/wk_audio.py`, WebKitGTK 4.1 under Xvfb, AC's `bighit.wav` read in place, autoplay
  allowed as the launcher allows it): as installed in WSL (`gstreamer1.0-plugins-good`) "played";
  with `GST_PLUGIN_FEATURE_RANK=wavparse:NONE` "rejected: NotSupportedError: The operation is not
  supported." The tester's `pacman -Q` list did not ask for it; Arch's `webkit2gtk-4.1` has the good
  plugins as an optional dependency only. Fixed in the packaging: `HOW_TO_RUN_LINUX.txt` names
  `gst-plugins-good` (Debian / Ubuntu `gstreamer1.0-plugins-good`) for the click sounds, and
  `linux_check.sh` records its version. Only the menu's click sounds are missing without it.

**Why no force reached the wheel: the guessed pedals.** With no bindings (the test pack has no
`controls.ini`, so rustyAC's own `rustyac_controls.ini` is written from AC's defaults: input method
KEYBOARD), `WheelDevice::open` guessed "wheel = X, throttle = Y, brake = Rz" for the G29 (AC's presets'
layout, which is Logitech's Windows driver's). Linux's `hid-logitech` gives a G29 **X wheel, Y clutch,
Z throttle, Rz brake** (below). So the G29's throttle pedal did nothing (the guess read the clutch),
the car only moved on the keyboard's throttle, and a car that stands or crawls has almost no steering
force; and while a key is held the keyboard drives, and a wheel that is not driving gets 0
(`WheelDevice::send_ff`, as before: only the device that drives gets force). The other leads, checked
in the code and in WSL: `steer_joy()` is not None with guessed bindings (the guess sets
`[STEER]`'s JOY and AXLE; the log said "steers"); the gains were not 0 (the guess sets the wheel's
`FF_GAIN` to 1 when the file has none; the car's own gain is 1); the effect was made (the log said
"force feedback ON", which needs `SDL_CreateHapticEffect`) and the node was writable (SDL opens it
read-write or not at all). Shown in WSL with the tester's own binary (`r5/before/`, from the v1.1.5
tar.gz: the input code is unchanged since P3b) under the tester's conditions (`r5/ffdrive.sh before`:
a uinput G29 with Linux's layout, its node open to the normal user, no bindings, empty Documents,
`--ffb`, the keyboard's Up held 6 s with real X11 keys, then the wheel turned to and fro with its
throttle pedal pressed 12 s): the kernel got 4,937 constant-force uploads but **the largest level was
112 of 32,767 (0.3 % of the wheel)**: nothing a hand feels. The same run with the fix
(`r5/ffdrive.sh after`): **levels up to 7,927 (24.2 %)**, 6,847 uploads.

**The G29's layout on Linux, from the code, not a guess.** The kernel's source can't be read here
(no network); SDL 3.4.20's own copy of lg4ff (`SDL_hidapi_lg4ff.c` in the cargo registry, written
"by Michal Malý, Simon Wood", from `hid-lg4ff.c`) is. Its report parser numbers each wheel's axes
in the order the kernel's evdev node has them (SDL numbers an evdev device's axes by code): for the
G29 the wheel is axis 0, report byte 6 axis 2, byte 7 axis 3, byte 8 axis 1; for the G25 / G27 bytes
5, 6, 7 the same way; for the Driving Force GT and Pro bytes 6, 7 (5, 6) are axes 1, 2. With the
pedal bytes in the report as throttle, brake, clutch, that is X wheel, Z throttle, Rz brake, Y clutch
for the G25 / G27 / G29, and X, Y throttle, Rz brake for the GT and Pro. **What is not read here:**
which byte is which pedal comes from the kernel's code as remembered, not re-read (no network on
this PC): lg4ff's combined-pedals axis is made from the first two (throttle minus brake), and
`hid-lg.c`'s fixed descriptor for the Pro says "separate throttle (Y) and brake (RZ)", which fits the
method (SDL's Pro bytes 5, 6 are axes 1, 2 = Y, Rz). Marked `shortcut:` in `known_wheel`; the
real-hardware check is round 2's pedal question. The G920 and G923 are not lg4ff wheels (HID++,
`hid-logitech-hidpp`): no documented layout, so they keep the plain guess.

**The fixes** (`input/wheel.rs`, `input/dinput_sdl.rs`, `input/dinput.rs`, `input/live.rs`,
`sim.rs`, `physics_thread.rs`, `desktop.rs`):
- `known_wheel` (Linux only): the five lg4ff wheels by product GUID; a known wheel with no bindings
  gets its layout and 900 degrees of lock (lg4ff's range at start), and its log line says so:
  "it is a Logitech G29, whose axes Linux gives as wheel = X, throttle = Z, brake = Rz, clutch = Y
  (Linux's hid-logitech lg4ff layout), 900 degrees of lock". Windows keeps the old guess (Logitech's
  driver there gives AC's presets' layout). A unit test checks the table.
- SDL's own HIDAPI driver for these wheels is turned off (`SDL_JOYSTICK_HIDAPI_LG4FF=0`): on a
  system where the user may open `hidraw`, SDL would otherwise take the wheel itself, with its own
  axis numbers and its own force feedback, instead of the kernel's evdev node that the slot map and
  the force were proved on (the tester's log shows the kernel's name, so the tester had the kernel
  path).
- The log says why force feedback is off or failing, once each: where the effect was made ("force
  feedback ON (the constant force made on /dev/input/event5, opened read-write)"), or why not (a node
  that can be read but not written now says so: SDL's own message is only
  "SDL_SYS_HapticOpenFromJoystick failed", `r5/ffdrive.sh readonly`); "none while the keyboard or a
  pad drives"; "every force is 0: the gain is 0 (...)"; the first force sent; the first error of
  `SDL_UpdateHapticEffect` / `SDL_RunHapticEffect` (or DirectInput's `SetParameters`), which were
  dropped before. Both systems' `send_ff` now return what they sent or the error.
- The end report's line: "force feedback: 6846 updates sent, largest 24.19 %, errors: none" (WSL,
  after: the kernel's 6,847 uploads are those 6,846 and the effect's creation; 7,927 / 32,767 =
  24.19 %).

**`--ffb-test`** (both systems, `docs/flags.md`): no car; the bound wheel, or a known wheel with no
bindings, gets 20 % of its strength (DirectInput magnitude 2000) to the left for 1.5 s, then to the
right, then nothing, and the console says each. **Which sign is left** comes from the game, not a
guess: AC's force is positive when it pulls a wheel turned right back to the centre (measured,
`r5/ffsign.sh`: the AI's Laguna Seca lap in the Linux build, the shared memory's `steerAngle` (+ =
right, the keyboard's Right) and `finalFF` read every 0.1 s: in 35 of 43 corner samples the force has
the steering's sign). So +20 % is "left": if the tester's wheel goes right first, the motor's sign on
Linux is the other way round from Windows' convention and 12.1's open question is answered. In WSL
(`USER_SCRIPT=fftest_user.sh r5/ffdrive.sh ffbtest`): the kernel got level +6554 at 1.547 s, -6554 at
3.048 s, 0 at 4.551 s, direction 0x4000, and the console printed the three steps and "force
feedback: 3 updates sent, largest 20 %, errors: none". On Windows it opens a small window (DirectInput
gives a wheel's force only to a program with one); it is built and clippy-clean there, not run (no
wheel on this PC).

**Step 3 (binding and calibrating a wheel on the launcher's Controls page): not done, much bigger
than sized.** The prompt takes the Controls page for AC's own page that needs SDL's devices. It is
not: rustyAC's launcher has **no wheel page on any system**. The theme's controls button
(`showcontrols`) opens rustyAC's own small page (`crates/rustyac-launcher/src/controls.html`:
the steering's speed sensitivity and the keyboard's steering speeds), on Windows too
(`shell.rs`: "the launcher's WPF controls window is rustyAC's own page here"); AC's controls window
(device list, axis bars, bind by moving, calibration, lock, FF gain, shifter, `controls.ini` with
`[CONTROLLERS]`) was never ported. Windows players bind in AC's own launcher or Content Manager and
rustyAC reads that `controls.ini`; a Linux player without either has only the known-wheel layout or
`rustyac_controls.ini` by hand. Building it: a device layer in the launcher process (SDL on Linux,
DirectInput on Windows, the game's `dinput*.rs` reused: list, live state), bridge requests for the
page on both shells, the page (devices, bars, bind by moving an axis or pressing a button, min / max
calibration, lock, FF gain, the shifter's gears), saving `controls.ini` as §12 maps it, and its
proofs (`fakedev.py` on Linux, the gui area if it touches the theme): **about 2 sessions** (1 for the
device layer and the bridge, 1 for the page, saving and proofs). Rule 32: stopped before it. The
known-wheel layout covers the tester's G29 meanwhile; the G25 shifter stays unbound (AC's paddles or
the keyboard shift).

**Tester round 2** (`re/scratch/taskP3/r5/update.sh`, built in WSL from commit 574bc9b9, as
`package_linux.sh` builds the game): `re/scratch/taskP3/l8_dist/rustyAC-test-linux-x64-update2.tar.gz`,
**9,371,537 bytes (8.9 MiB)**, sha256 in the `.sha256` beside it: only `rustyAC-test-linux-x64/rustyac`
(the new game) and `rustyAC-test-linux-x64/linux_check.sh`, so it unpacks over the folder the tester
has (`tar -xzf rustyAC-test-linux-x64-update2.tar.gz` in the folder that holds
`rustyAC-test-linux-x64/`). The launcher and the 581 MiB content zip are unchanged and not in it.
`linux_check.sh wheel` runs only: the computer (now with `gst-plugins-good`'s version), the devices,
the force feedback test (Enter to start; "Did it push the wheel LEFT first, then right?", and if not
"RIGHT first, then left?"), the drive by hand with the wheel and its pedals (steering / throttle /
brakes, did the wheel drive, **did the wheel's own pedals work**, did it pull toward the centre, was
it stronger in corners), packing. It collects `system.txt`, `devices.txt`, `ffb_test.txt`,
`hand.txt` (with the new force feedback lines and the end report's slowest / latest step) and
`answers.txt`, with the same anonymising. "Bind the wheel on the Controls page" is replaced by the
pedal question: there is no such page (above), and a G29 needs no binding now. Plain
`./linux_check.sh` keeps the full checklist (9 steps, the force test added).

Proved in WSL end to end (`USER_SCRIPT=e2e_user.sh r5/ffdrive.sh e2e`): the round-1 test tar.gz
unpacked into an empty folder, the update over it, `./linux_check.sh wheel` with the fake G29 and
the answers piped in: exit 0, the five files in the archive, the force test's three forces at the
kernel (+6554, -6554, 0), the known-G29 line and "force feedback ON (...event0, opened read-write)"
in `hand.txt`. Not automated: AC's ESC menu's Drive (the tester clicks it, as in round 1; WSL's
frames show no GUI to click), so in this run the car stayed held and its drive sent no force; the
force in a drive is `r5/ffdrive.sh after`'s (the same build, `--no-esc-start`).

**Message for Super to send** (with the update file): "Round 2, about 3 minutes, wheel only. In the
folder that holds `rustyAC-test-linux-x64/`, run `tar -xzf rustyAC-test-linux-x64-update2.tar.gz`
(it replaces two files), then `cd rustyAC-test-linux-x64 && ./linux_check.sh wheel`. Nothing to bind:
rustyAC now knows the G29's pedals on Linux. Optional, for the launcher's click sounds: `sudo pacman
-S --needed gst-plugins-good`. In the drive, click Drive in the menu, then drive with the wheel and
its pedals (not the keyboard: only a wheel that drives gets force feedback), 30 s or so, then close
the window. Send back the `rustyac-check-<time>.tar.gz` it makes."

**Windows unchanged:** the shared changes are behaviour-neutral there (`send_ff` / `enable_ff`
return what they sent / an empty note, the new log lines and the end report line, `--ffb-test`, the
timing report's two new fields; `known_wheel` and the SDL hint are Linux only). Checks: clippy `-D
warnings --all-targets -p rustyac-game` on Windows with and without `wgpu`, and on Linux with
`wgpu`; the input unit tests on Linux (35 pass, the new layout test among them);
`run_all.sh --quick`: **all 14 areas IDENTICAL, 268 cases, 0 different, 0 errors** (launcher 1/1, gui
29/29), 1 h 16 min.

## 14. Task W5: partial imports in the browser and the Windows launcher

Super's request (2026-11-25): the browser refused a folder holding only tracks ("not Assetto
Corsa's folder"). Every platform now takes, besides a full AC folder, `root/content/cars|tracks/...`,
`root/cars|tracks/...`, one car or track folder, or a zip of any of those, and **adds** that content
over what is there; a car or track the base already has stays the base's.

### 14.1 The shared code (`rustyac-content`)

- `zip::Zip` reads through a `zip::Bytes` source: the disk (as before), or **`zip::Parts`**, the
  parts of a file handed over so far. The browser reads a picked file asynchronously, so a read of
  a part not there yet fails with `zip::Need` (where, how many bytes); the page hands that part
  over and makes the call again (three rounds to open a zip, two to read a file).
  **`Zip::listing`**: a folder's paths as a zip with no bytes, so `imports::detect` classifies a
  browser folder too.
- `Remembered::mount_file`: no `root=` (the Windows launcher writes extras only) means the install
  the game finds itself.
- Tests: the detection test runs every case as a listing too; the zip test reads a zip64 archive
  through `Parts` (2 rounds for a 100 kB file) and checks a listing.

### 14.2 The browser (Part 1)

- **What is accepted:** "Open your Assetto Corsa folder" (the folder picker, or the file list where
  Chrome refuses the folder) now asks `imports::detect` (wasm `detect_listing`, over the folder's
  paths three levels down, and further below a folder of a folder) what the folder is: the whole
  game is opened as before; cars and / or tracks are **added**. New: **Add cars or tracks from a
  zip** (`showOpenFilePicker`, else a file input; wasm `PickedZip`, the zip read in place through
  `Parts`), and in the bar under the theme **Add cars or tracks (a folder)** / **(a zip)**. A full
  game in a zip is taken as an extra (its cars and tracks); a partial import with nothing open yet
  says to open the game's folder first.
- **How it is layered:** a `Layered` folder handle (`web/app.js`) merges the base's entries with the
  extras' `content/cars/<id>` and `content/tracks/<id>`; the base's name wins, then the first extra.
  Over the player's folder the usual folder walk runs on the merged handle (the lists, the cars'
  check, Full mode's extra listing, the theme's files). Over the preview pack the extras are walked
  as a tree of their own (`scanFolder(..., true)`), listed into the wasm side beside the pack's
  files, and the pack's source sends their paths to the player's files; the theme gets them
  through its own folder walk (`launcher.js`). Nothing is copied into the browser's storage.
- **Does it load:** when a drive starts with an added car or track, wasm `check_pick` runs the
  desktop launcher's check (`required::loads`: the data, every model of `lods.ini` or the layout's,
  opened as kn5; a model with a DLC's key: "this car needs the Japanese Pack DLC"); the files it
  names are read first, then it is asked again. The page has no DLC lists: over the preview pack
  (no DLC there) a DLC's model is refused with that message; over the player's own folder it is let
  through (the folder may hold the DLC; the game's own load then decides).
- **Remembered:** for the visit, and **across visits** where the browser's pickers were used: the
  handles (folders and zip files) are kept in IndexedDB (`extras`); on the next visit the ones the
  browser still grants are added at once, the others are offered in one button ("Add ... again",
  which asks the browser's permission). The file list (`webkitdirectory`) and the file input's zip
  cannot be kept: picked again on each visit.
- Test hooks: `?testimport=<url>,<url>` (folders over `serve.py`, or zips); `serve.py --mount
  /PREFIX/=FOLDER`, where a folder above prefixes lists them (made-up folders of the install's own
  files, nothing copied).

**Proof** (`tools/proofs/browser.sh`, the browser area: 246 cases, 245 IDENTICAL; the one
DIFFERENT was a `?list=1` I wrote in `docs/flags.md`, fixed, its check run again: IDENTICAL). The
six new cases, over the test pack: the four kinds at once (content/: ks_mazda_miata + magione;
cars/ + tracks/: abarth500 + drift; one car: bmw_1m; a zip of ks_toyota_gt86's folder) listed
beside the pack's; the theme's own lists (`ac://listcars`, `ac://listtracks`) hold every one; a drive
in the zip's car (Laguna Seca, 8 s, 59.9 km/h); a drive on a track added over the install
(`?testfolder`, a renamed magione, 32 km/h); a DLC car (ks_mazda_mx5_cup): "this car needs the
Japanese Pack DLC"; the file list (`--pick-folder`, a copied cars/abarth500): "preview pack and
copied: 4 cars". The existing cases are unchanged. Also tried by hand: Full mode on a track from a
folder (it draws), and on the zip's car (the debug view: the preview pack has no
`content/driver/driver_no_HANS.kn5`, which that car's driver needs; the pack's gap, not the
layering's).

### 14.3 The Windows launcher (Part 2)

- **The option:** rustyAC's own settings page (the theme's controls button) has **Extra cars and
  tracks**: the list (with why one is left out, when it no longer opens), **Add a folder...**,
  **Add a zip...** (Windows' own chooser, `sys::pick`) and **Remove**. The choice is kept in
  `%APPDATA%\rustyAC\game_files.txt` (`extra=` lines; `RUSTYAC_GAME_FILES` instead when it is set,
  and never the player's file in a proof run) and laid over the install at once
  (`files::mount_extras`: the bridge's reads and `vfs`); the theme lists them when it is shown
  again. The bridge answers `rustyacextras` on Windows only (Linux has 13.2's chooser; the browser
  hides the section).
- **The game** gets `RUSTYAC_GAME_FILES` from Drive (`page::game_command`) and now mounts it on
  Windows as on Linux (`desktop.rs`). AC's own folder is never written: the extras are read where
  they are.
- The Linux shell's `LayeredFiles` moved to `files.rs` (shared, unchanged).

**Proof:** a drive in a car from a zip (`re/scratch/taskW5/zipdrive.sh`): the launcher on an AC
folder without ks_toyota_gt86 (`re/scratch/taskW5/fakebase.sh make`: junctions into the install;
`fakebase.sh rm` removes the links only) with that car's zip as the extra. The click script
(`w5_zipcar.txt`, quickrace's with that car) found the car in the theme's list, and Drive started
the game on it at magione: 160 s of AI driving, exit 0, 0 failed steps, `race_out.json` written.
Checks: clippy `-D warnings --all-targets` on Windows, on Linux (WSL), wasm32-unknown-unknown and
wasm32-wasip1; `run_all.sh --quick`: 268 cases in 14 areas, all identical, 0 errors (every area, the launcher's and the browser's among them).

### 14.4 Resume here (W5)

- **Not done:** on Windows, the theme's pictures of an added car or track (its `file://` previews
  under AC's folder, which does not have them; the list and the drive are fine); Drive's own check
  before the game on Windows (`check_pick` / `loads`, as on Linux: the game itself says why a car
  does not load); in the browser a big file of a picked zip is held packed and unpacked at once
  (twice a model's size for a moment).
- **Super:** merge `web`. The web zip gains no new file (only files already in it changed).

## 15. Task P3d: one whole file a round, the differences file, the Linux gap hunt

### 15.1 Round 2 as one whole file (Part 1)

- **The rule** (`prompts/_rules.md`, Super, 2026-11-28): every tester round is one complete file;
  the tester deletes the old folder, unpacks the new file and runs one command.
- **`packaging/package_linux.sh`**: a tester's build (`TEST_PACK=`) now needs `TEST_ROUND=<n>`
  and is always the whole build, named `rustyAC-test-linux-x64-r<n>.tar.gz` (its folder stays
  `rustyAC-test-linux-x64/`). The release's name and contents are unchanged.
- **Round 2** (`re/scratch/taskP3d/r2.sh`: the release game and launcher built in WSL from this
  tree, then the script with the test pack): `re/scratch/taskP3/l8_dist/rustyAC-test-linux-x64-r2.tar.gz`,
  **609,186,243 bytes (581 MiB)**, sha256 in the `.sha256` beside it: the programs, FMOD's two
  libraries, `linux_check.sh`, `HOW_TO_RUN.txt`, the licences, `required/` and
  `rustyAC-test-pack.zip`. It carries this task's fixes (15.3). The 13.11 update file
  (`rustyAC-test-linux-x64-update2.tar.gz`) is deleted; `r5/update.sh` is no longer used.
- **The message for Super to send** (with the file):

  > Round 2, about 5 minutes, wheel only. This file replaces everything from round 1.
  > 1. Delete the old folder: `rm -rf rustyAC-test-linux-x64`
  > 2. In the folder where you saved the file: `tar -xzf rustyAC-test-linux-x64-r2.tar.gz`
  > 3. `cd rustyAC-test-linux-x64 && ./linux_check.sh wheel`
  >
  > Optional, for the launcher's click sounds: `sudo pacman -S --needed gst-plugins-good`.
  > Nothing to bind: rustyAC now knows the G29's pedals on Linux. The script first pushes the
  > wheel left and right (hold it lightly, press Enter, then say which way it went first). Then
  > the drive: click Drive in AC's menu, drive 30 s or so with the wheel and its pedals (not the
  > keyboard: only a wheel that drives gets force feedback), close the window with its close
  > button, and answer the questions. Send back the `rustyac-check-<time>.tar.gz` it makes (it
  > prints where).

**Proved in WSL** (`re/scratch/taskP3d/e2e_user.sh`, run by `r5/ffdrive.sh` as root with the
fake G29; results in `re/scratch/taskP3/r5/run/p3d_e2e/`): an empty folder named `r2 Test ü`, `tar
-xzf` of the r2 file, `cd rustyAC-test-linux-x64`, `./linux_check.sh wheel` under
`LANG=LC_ALL=de_DE.UTF-8` with WSLg's X keyboard set to German (`setxkbmap de`, back to `us` after),
the answers piped in: **exit 0**, the archive with its five files. The force test's three forces
reached the kernel (+6554, -6554, 0, direction 0x4000). `hand.txt` has the known-G29 line, "force
feedback ON (... event0, opened read-write)", the new setup line (`keyboard: 'qwertzuiop' on the US
layout's QWERTYUIOP`: the German layout seen live; the display 3072 x 1920 at 59.96 Hz, scale 1;
lavapipe's driver line; `Bgra8Unorm`) and the end report (exit 0, no hang). `system.txt` has the new
lines (glibc 2.43, the German locale, the layout, libdecor 0.2.5), and `devices.txt` has the G29's
kernel entry (`ABS=30027`: X, Y, Z, Rz and the hat; its FF bits). As in 13.11, AC's ESC menu's
Drive can't be clicked in WSL (WSLg's frames show no GUI), so the car stayed held and the drive
sent no force ("none while the keyboard or a pad drives"); a drive's force is 13.11's `r5/ffdrive.sh
after`. A cosmetic line from P3c's script: the drive step's wait loop can grep `hand.txt` before
the game has opened it (one "No such file" line, harmless).

### 15.2 The differences file (Part 2)

`docs/platform_differences.md`: one row per difference between Windows, Linux, macOS (planned)
and the browser, with why and the plan; linked from the top of this file and the README's download part.
Rows: post-processing (YEBIS), Python apps, VR, triple screens, CSP, Steam, TrackIR, wheels and force
feedback (the known-wheel layouts), the controls window (W6), pads, keyboard layouts, shared memory,
game files (finding, paths, letter case, Documents), the launcher's browser engine, the click
sounds (GStreamer), in-game text (DirectWrite vs `ttf.rs`), fonts, the window and full screen,
the graphics API, sound, the timer, maths, multiplayer, what the build needs of the system (glibc),
the oracles. Found on the way: **the browser maps keys by place too** (`web/app.js`,
`VK[event.code]`), the same kind as Linux's keyboard bug below; a row of the file, later.

### 15.3 The gap hunt (Part 3): is the G29 bug rare, or a kind?

**A kind.** The G29's pedals were Logitech's Windows axis order carried into Linux. The same kind
of Windows assumption was found three more times in the code: **the keyboard** (US key places
taken for Windows' layout-following virtual keys), **the surface** (the first format and alpha mode
a driver lists, where Direct3D always had 8-bit, opaque) and **the packaging** (a build linked on
the newest glibc, as a Windows exe never needs to think about). The first two are fixed; the
third needs another build base. Every other unknown wheel still gets the same Windows guess (row
W1), which is the G29 bug waiting for the next brand.

**Fixed in this task** (`crates/rustyac-game/src/window_sdl.rs`, Linux only):
- **Keyboard layouts:** a key's virtual key was made from SDL's scancode (its place on a US
  keyboard), so on a German keyboard the key labelled Z sent VK_Y, and on a French one A / Q, Z / W
  and M were all moved (AC's bindings and shortcuts with them). Windows names letters by the
  layout. Now letters, and `,` `.` `-` `+` (Microsoft documents these four as named by character
  on every layout), come from the layout's unmodified character
  (`SDL_GetKeyFromScancode(..., SDL_KMOD_NONE, false)`, without SDL's keycode options, which would
  give a Cyrillic layout Latin letters and a French number row digits, unlike Windows); everything
  else stays by place, as Windows does. Unit test `window::tests::scancodes_give_windows_virtual_keys`
  (US, German, French, Russian cases). Marked `shortcut:`: other punctuation that a layout moves
  (Dvorak, the German `#`) keeps the US place's code.
- **The surface:** an 8-bit format first (`Bgra8Unorm` / `Rgba8Unorm`, as Direct3D's
  R8G8B8A8_UNORM), not the first non-sRGB one (a driver that lists `Rgb10a2Unorm` first would round
  the picture differently); and **opaque alpha** when the surface allows it, not the first mode
  listed: the present blit writes AC's own alpha, which a Wayland compositor would blend with the
  desktop behind a premultiplied window.
- **A setup line at start** (`window:` is followed by `displays: ...`): each display's mode, refresh
  rate and scale, which one has the window, the window's scale and pixel density, the letters the
  layout puts on the US QWERTYUIOP keys, and (in the `window:` line) the GPU driver and its
  version. SDL's view, so it is the same on X11, Wayland, KDE, GNOME and gamescope.

**`linux_check.sh` now records** glibc, the locale, the keyboard layout (`localectl`, KDE's
`kxkbrc`, GNOME's input sources), the session (Wayland / X11 display, gamescope), GNOME's scaling
and KDE's outputs and scale, `libdecor` and `glibc` / `libc6` among the packages, "THIS BUILD NEEDS
A NEWER GLIBC" when the programs can't start, and the kernel's entry of each joystick (id, name,
drivers, axes and force-effect bits from `/proc/bus/input/devices`). **It asks** (both modes, after
the drive): did the window have a title bar you could move it by, was the picture sharp, more than
one monitor, and if so did the game open on the one you wanted.

**The table.** "WSL" means checked here in this task; results below.

| # | Assumption | Where in the code | Risk (who hits it) | How to check | Fix |
|---|---|---|---|---|---|
| K1 | Letters by US key place = Windows' virtual keys | `window_sdl.rs` `virtual_key` | every German / French / other non-US player: bindings and shortcuts on the moved letters | unit test; WSL `setxkbmap de` drive | **fixed** |
| K2 | Other punctuation by US place | the same | players who bind `#`, `ß`, umlauts, Dvorak users | tester | later (`shortcut:`) |
| K3 | Dead keys | `window_sdl.rs` (`KeyDown` by place, text by `TextInput`) | typing in AC's text boxes (chat, names) with `^` / `´` | tester | later; driving keys are unaffected |
| K4 | No IME in the game's window | `video.text_input().start` is always on | a CJK IME (ibus / fcitx) may take letter keys | tester with an IME | later |
| K5 | The launcher page's IME | WebKitGTK's GTK input method | typing a driver name with an IME | tester | later (WebKit's own) |
| K6 | The browser's keys by place | `web/app.js` `VK[event.code]` | browser players with a non-US layout | a browser with a German layout | later, small |
| L1 | Numbers through the C locale (decimal comma) | none in the game: Rust's formatting and parsing ignore the C locale, nothing calls `setlocale`; LuaJIT and Embree are Windows x64 only; FMOD reads binary banks | a German or French locale | **WSL under `de_DE.UTF-8`**: clippy, tests, builds, the e2e drive | none needed |
| L2 | GTK sets the C locale in the launcher | `gtk_init` (wry) | the same | the launcher writes its inis in Rust; the theme uses `toFixed` / `parseFloat` (locale-free) and `toLocaleDateString` with its own language, as on Windows; launcher tests under `de_DE` | none needed |
| L3 | Shell scripts' numbers | `linux_check.sh` | bash's `printf '%.1f' 1.5` fails under `de_DE` ("invalid number", seen in WSL) | the script uses only `%s` | none; keep it so |
| D1 | No high-density window | `Window::create` (no `SDL_WINDOW_HIGH_PIXEL_DENSITY`) | fractional / 200 % scaling on Wayland: the compositor scales a logical-size picture (blurry); the mouse stays right | setup line's scale + "sharp?" | later, small (the flag and the mouse in pixels) |
| D2 | Full screen on the primary screen | SDL's default position | more than one monitor | setup line marks the window's display + question | later |
| D3 | Full screen mode | SDL's desktop full screen = Windows' borderless window | none | code | none needed |
| D4 | 60 Hz | `PresentMode::Fifo`, physics paced on its own | none seen: round 1 had 119.6 FPS | round 1 | none needed |
| G1 | The surface's first listed format | `window_sdl.rs` `surface` | drivers that list 10-bit first | code | **fixed** (8-bit first) |
| G2 | The surface's first listed alpha mode | the same | a premultiplied first mode on Wayland: a see-through window | code | **fixed** (opaque) |
| G3 | Vulkan with the features kgl asks | `surface` (`adapter.limits()`, `wanted_features`) | NVIDIA's own driver, Intel, older AMD (GCN on RADV) | tester (setup line: driver) | later; GL fallback is 11.3's 0.5 session |
| S1 | Server-side title bars | SDL (libdecor loaded at run time) | GNOME on Wayland without libdecor: no title bar in windowed mode | `libdecor` recorded + question | later (name it in `HOW_TO_RUN.txt` once a tester shows it) |
| S2 | A normal desktop | SDL | Steam Deck / gamescope, tiling window managers | session recorded | tester |
| S3 | XWayland exists | SDL picks Wayland when X11 is missing; GTK too | Wayland-only systems | 11.5 ran the game on `SDL_VIDEO_DRIVER=wayland` | tester for the launcher |
| P1 | Xbox-shaped pads | `input/xinput_sdl.rs` (SDL's buttons by place) | PlayStation, Switch Pro, 8BitDo: sane (south = A); the Switch Pro's labels are the other way round and its triggers are buttons (throttle all or nothing) | tester (devices list) | none needed; Windows sees none of these without Steam Input |
| P2 | SDL can read the pad | SDL's HIDAPI needs `hidraw` (udev rules from `steam-devices`), else evdev with SDL's mapping list | distros without those rules | tester | later |
| W1 | Wheels other than the five lg4ff ones laid out as on Windows | `input/wheel.rs` (no bindings: "wheel = X, throttle = Y, brake = Rz") | Thrustmaster (hid-tmff2), Fanatec (hid-fanatecff), Moza / Simagic (hid-pidff), G920 / G923 (hid-logitech-hidpp): likely the G29's bug again | tester: the kernel's joystick entry is now recorded; which axis is which pedal needs the wheel | later, per wheel (a `known_wheel` row each, small) |
| W2 | Lock and range | `known_wheel` 900 degrees for lg4ff; other wheels AC's default; the kernel's range is never read or set | wheels set to another range in their driver | tester | later |
| A1 | PulseAudio or ALSA | FMOD 2.03 picks its output; rustyAC does not log which | ALSA-only systems, plain PulseAudio | `pactl info` recorded + "heard the engine?" | later, small (log FMOD's output) |
| A2 | The output device stays | FMOD's stream on the default device | changing the default device while driving | tester | later |
| F1 | Documents beside the library | `install.rs`: `compatdata/244210/.../steamuser/Documents` next to AC's library | a prefix elsewhere (`STEAM_COMPAT_DATA_PATH`, a non-Steam Proton) | tester | later |
| F2 | Steam's folders | `install.rs`: native, `~/.steam/steam`, Flatpak | Snap's Steam, custom roots | tester | later (the chooser covers it) |
| F3 | Case-insensitive files | `vfs::on_disk` | ext4, and NTFS through ntfs3 / ntfs-3g (case-sensitive lookups too) | 13.3's proof | none needed |
| F4 | ASCII paths | Rust paths are bytes; `net::uri_path` percent-encodes every other byte | spaces, umlauts | **WSL: the e2e ran in a folder named `r2 Test ü`** | none needed; a non-ASCII user name: tester |
| B1 | The system's glibc is as new as the build's | the build | **the WSL-built tester files need glibc 2.43** (2.38's `__isoc23_*` and `strlcpy` from SDL built with GCC's C23 default; 2.43's `atan2f`, `acosf`, `asinf`, `sinhf`, `coshf`, `log10f`); the launcher 2.39. Ubuntu 24.04 (2.39), Debian 12 (2.36) can't start it | **WSL: `objdump -T`** (`re/scratch/taskP3d/libs.txt`) | **fixed** (15.6): built on Ubuntu 22.04, 2.35 at most, checked by `package_linux.sh` |
| B2 | The libraries | the launcher needs webkit2gtk-4.1, GTK 3, libsoup 3, JavaScriptCore; the game only libc, libm, libgcc_s, the rest loaded when there (X11, Wayland, libdecor, Vulkan, PulseAudio, ALSA, udev, D-Bus) | missing packages | **WSL: `readelf -d`, `strings`** + `ldd` in `linux_check.sh` | none needed |

None of the physics or the AI reaches glibc's float maths: they go through `rustyac_math::pure`;
the `std` functions `pure` keeps (`log10f`, f64 `cos` / `asin` / `acos` / `tan`) are listed in its
code with their readers (a rounded wheel speed, the AI line's start-up), so a newer glibc changes
no proved bit.

**Tester coverage we still want** (for Super's Discord):
- a German keyboard (the round-2 tester) and a **French AZERTY** one;
- **Ubuntu 22.04 / 24.04, Debian 12, Mint** (r3, 15.6, not r2), **Fedora**;
- **GNOME on Wayland** (title bars, scaling), **a tiling window manager** (Sway, Hyprland, i3);
- **NVIDIA's own driver**, an **Intel** GPU, an **older AMD** card (Polaris / Vega);
- **HiDPI with fractional scaling** (125 %, 150 %) and **two or more monitors**, a 144 Hz+ screen;
- the **Steam Deck** (gamescope, SteamOS; r3, 15.6);
- wheels: **Thrustmaster** (T300 / T150 / TMX), **Fanatec**, **Moza / Simagic**, **Logitech G920 /
  G923**, a **G25 / G27 / Driving Force GT** (the known layouts);
- pads: **DualShock 4 / DualSense**, **Switch Pro**, **8BitDo**;
- audio: **plain PulseAudio** (no PipeWire), **ALSA only**;
- installs: **Flatpak Steam**, AC in a Steam library on a second (NTFS) drive, a **non-ASCII user
  name**.

### 15.4 Checks run for P3d

- **Linux** (WSL, `re/scratch/taskP3d/lin.sh`, everything under `LANG=LC_ALL=de_DE.UTF-8`):
  clippy `-D warnings --all-targets` on `rustyac-game --features wgpu` and on `rustyac-launcher`:
  clean; the input tests: 35 pass; `window::tests::scancodes_give_windows_virtual_keys`: passes;
  `cargo test -p rustyac-content -p rustyac-launcher`: 29 pass, 0 failed; the release game and
  launcher built. glibc and the libraries: `re/scratch/taskP3d/libs.sh` (`libs.txt`).
- **Windows:** clippy `-D warnings --all-targets -p rustyac-game`: clean. **Windows unchanged:**
  `window_sdl.rs` is compiled only for `all(target_os = "linux", feature = "wgpu")` (`lib.rs`), so
  neither the Windows exe nor the wasm builds read it. Shown with cargo's own fingerprint
  (`re/scratch/taskP3d/fresh_win.txt`): after `touch window_sdl.rs`, Windows' clippy says `Fresh
  rustyac-game`; after `touch window.rs` (the control) it says `Dirty ... window.rs has changed`.
  The other changed files are packaging scripts and docs (`areas.map`: none).
- **Skipped:** the quick lanes `areas.map` gives `window_sdl.rs` (fresh, csp, sound, replays,
  browser, ai_page, launcher, dumps: about an hour), because the map goes by folder and this file
  can't reach any of those builds (shown above; rule 21). No wasm clippy, for the same reason.

### 15.5 Resume here (P3d)

- **Done:** Part 1 (15.1: `package_linux.sh` builds the whole file per round, round 2 built and
  proved in WSL, the update file deleted), Part 2 (15.2: `docs/platform_differences.md`), Part 3
  (15.3: the gap table, the keyboard and surface fixes, `linux_check.sh`'s records and questions,
  the coverage list). Committed on `web`.
- **Next:** Super sends `re/scratch/taskP3/l8_dist/rustyAC-test-linux-x64-r2.tar.gz` with 15.1's
  message; the archive comes back to `ignored/linux_tester/`; the next session reads `ffb_test.txt`
  (left first?), `hand.txt`'s force feedback lines and slowest / latest step, the pedal answer, and
  the new facts (the setup line should say `qwertzuiop` on the German tester's keyboard; the title
  bar, sharpness and monitor answers).
- **Later, sized in 15.3:** W6 (the controls window, about 2), W1 (known wheels as testers report
  them), K6 (the browser's keys by layout, small), D1 (a high-density window, small), A1 (log
  FMOD's output, small).
- **Super:** disk is 16 GB free (19 GB at the start); `archive_kept.sh --move` could not reach
  10.0.0.140 (ssh timed out at its first step, nothing moved or deleted; 6.9 GB of old kept
  recordings wait). Build folders to decide on: `rustyAC-web/target` 31 GB,
  `re/scratch/taskP2/target-linux` 19 GB, `rustyAC/target` 15 GB. The round-1 file
  `l8_dist/rustyAC-test-linux-x64.tar.gz` (581 MiB) is superseded by r2 and can go when you like.

### 15.6 Resume 1: every Linux file starts on glibc 2.35

**Route.** CI builds the programs, the tester's pack is added here: `release.yml`'s Linux job now
runs on `ubuntu-22.04` (glibc 2.35), and `package_linux.sh` takes the programs from
`PROGRAMS=<folder>` (CI's unpacked tar.gz). Kunos' files never reach CI. `package_linux.sh` reads
each packed ELF file with `objdump -T` and stops if one needs more than 2.35, in CI as well as here.

**Two things found on the way:**
- **The job had never built.** Its one run (45938901615, 2026-11-27) failed in SDL 3's CMake step:
  the job installed only the launcher's libraries, and a missing SDL header stops SDL's build. It
  now installs all of them; a clean Ubuntu 22.04 with that list, a compiler, CMake and pkg-config
  builds both programs.
- **GitHub removes the `ubuntu-22.04` machine on 2027-04-17** (actions/runner-images issue 14254;
  jobs fail on purpose on 2027-03-23, 03-30, 04-06 and 04-13). Marked `shortcut:` in the job: then
  `ubuntu-24.04` with `container: ubuntu:22.04`.

**The highest GLIBC_ version each shipped file needs** (`objdump -T`, `g22_pack.sh`):

| file | built in WSL (26.04) | built on 22.04 here | built by CI (Resume 2) |
|---|---|---|---|
| `rustyac` | 2.43 | **2.35** | **2.35** |
| `rustyac-launcher` | 2.39 | **2.34** | **2.34** |
| `libfmod.so.14`, `libfmodstudio.so.14` (Firelight's) | 2.2.5 (GLIBCXX 3.4) | the same files | the same files |

SDL loads the same libraries by name in both, plus `libfribidi` and `libthai` on 22.04.

**Proved** with programs built by the job's own steps (`re/scratch/taskP3d/glibc22.sh` reads the
package list, Build and Test out of `release.yml`) in a clean Ubuntu 22.04 WSL distro
(`rustyac-2204`, its disk in `re/scratch/taskP3d/ubuntu2204`), packed with the test pack
(`re/scratch/taskP3d/g22_dist/`):
- the job's tests on 22.04: all pass;
- the guard: exit 1 and nothing packed for the 2.43 build, exit 0 for the 22.04 build;
- round 2's flow (`g22_e2e.sh`: a hidden X display, the fake G29) on **26.04**, in the folder
  `r2 Test ü`: exit 0, 19216 physics steps, force feedback without errors, the archive made;
- the same file on **22.04** (glibc 2.35, `g22_e2e_home.sh`): exit 0, 16194 steps at 331.9 Hz, the
  force test's three forces at the kernel, no library missing; its launcher ran AC's menu page until
  our 90 s limit stopped it (`g22_launch.sh`, 577 log lines; its 28 `_localized` lines are the
  theme's, as in 13.2's runs on 26.04). The flow's folder there is `r2 Test`, see the next paragraph.

**A crash on 22.04 that isn't rustyAC's:** in a folder with a non-ASCII letter the game crashed in
AMD's Windows driver inside WSL (`amdxc64.so`, loaded by Mesa 23.2's EGL). `vkegl.c`, a few lines of C
without rustyAC, crashes in `/home/.../ü` too and runs in a plain folder; rustyAC runs in plain
folders and in ones with a space. A real Linux machine does not have that driver.

**Not a fault either:** in a first run on WSLg's screen the physics stopped after 1 step: another
window had the focus, and the game pauses without it. The proofs now use a hidden display.

**CI's own file (Resume 2, 2026-11-29).** Run 46345661316 (`linux_only`, `web` at `1d48765a`) built
on `ubuntu-22.04`, its tests passed, and its tar.gz has the sha256 its log prints (`7e66f734...`).
`re/scratch/taskP3d/ci_pack.sh` makes the table above and the round-3 file from CI's programs:
`re/scratch/taskP3/l8_dist/rustyAC-test-linux-x64-r3.tar.gz`, **608,993,549 bytes (581 MiB)**,
sha256 `3d11f4c9...`; read back, the programs, FMOD and `linux_check.sh` in it are CI's byte for byte.
Same code as r2 (no file under `crates/` changed between them), so it can also replace r2. Runs (`ci_e2e.sh`):

| run | result |
|---|---|
| round 2's flow on 26.04 (`g22_e2e.sh`, folder `r2 Test ü`) | exit 0, 17586 steps at 333.33 Hz, no force feedback error, the archive made |
| round 2's flow on 22.04, glibc 2.35 (`g22_e2e_home.sh`) | exit 0, 16334 steps at 333.33 Hz, the force test's +6554 / -6554 at the kernel, no library missing, the archive made |
| the full checklist on 22.04 (`ci_all.sh`: `./linux_check.sh`, what new testers run) | exit 0 through all 9 steps: the frame drawn, the 60 s window (19983 steps), the drive, the archive made |
| the launcher's close button on 22.04 (`ci_close.sh`) | AC's menu page up, WM_DELETE_WINDOW, exit 0 one second later |

As before, nobody clicks Drive in AC's ESC menu in WSL, so the car stayed held in the drives; the
answers were piped in. In the full checklist our helper killed the launcher: without `GDK_BACKEND=x11`
GTK takes WSLg's `wayland-0` even when `WAYLAND_DISPLAY` is unset, so the window was not on the hidden
X display. It likely was not in Resume 1's `g22_launch.sh` run either (same environment, its window list is empty).
`ci_close.sh` sets `GDK_BACKEND=x11`.

**The message for Super to send** (Ubuntu, Debian and Mint testers, with the r3 file):

  > rustyAC's Linux test, about 10 minutes (Ubuntu 22.04 / Debian 12 / Mint 21 or newer, about
  > 2 GB of free disk). It brings its own game files. If you have an older one, this replaces it.
  > 1. Delete the old folder, if you have one: `rm -rf rustyAC-test-linux-x64`
  > 2. What it needs from your system:
  >    `sudo apt install libwebkit2gtk-4.1-0 gstreamer1.0-plugins-good libvulkan1 mesa-vulkan-drivers`
  >    (with an NVIDIA card, its own driver too)
  > 3. In the folder where you saved the file: `tar -xzf rustyAC-test-linux-x64-r3.tar.gz`
  > 4. `cd rustyAC-test-linux-x64 && ./linux_check.sh`
  >
  > It opens the launcher (press Drive, drive a bit, quit the race, close the launcher), then a
  > 60 s drive by the AI (listen), then a drive of your own: click Drive in AC's menu, drive 30 s or so
  > with your keyboard, pad or wheel, close the window with its close button. With a force feedback
  > wheel it first pushes the wheel left and right: hold it lightly and press Enter. Answer the y / n
  > questions and send back the `rustyac-check-<time>.tar.gz` it makes (it prints where). If it does not
  > start, send what the terminal says.

**The next round's file** from CI: `gh workflow run release.yml --ref web -f linux_only=true`, `gh run
watch`, `gh run download --name linux-x64 --dir re/scratch/taskP3d/ci`, unpack it there, `ci_pack.sh`
with the new round's number. **Resume here:** nothing left in 15.6. The distro `rustyac-2204` can go
(`wsl --unregister rustyac-2204`); next is 15.5.

## 16. Task W6: AC's controls window in the launcher (Windows and Linux)

### 16.1 Survey

**Where it lives:** nothing of it is in the theme. The theme's button asks `ac://showcontrols`, and
the launcher's native side (`AssettoCorsa.exe`, C#) shows a WPF control over the browser:
`AC.Launcher.Controls.ControllerSetupSlimDX` (2,269 lines of code, 836 of XAML, 98 boxes to bind,
24 sliders), with the preset lists (`ControllerConfigList`), the calibration wizard
(`WizardControl`, 969 + 302 lines) and about 1,500 lines of small parts. It reads devices through
SlimDX (DirectInput and XInput) on a 50 ms timer. The page makes no `ac://` call: the only bridge
traffic is `showcontrols` (answered today) and the `ACControlsEvent` the window sends the theme
(`Visible`, `Error`: not sent today).

| Page or feature | AC's call | The bridge today | Needed |
|---|---|---|---|
| open and close | `ac://showcontrols`; event `ACControlsEvent Visible true/false` (the theme then rereads `controls?HEADER/INPUT_METHOD`) | opens rustyAC's own sliders page; no event | the window; the event |
| errors at start ("... not connected") | event `ACControlsEvent Error <text>` | none | the event, with the window |
| device list, plugging and unplugging | DirectInput 8 `EnumDevices` (game controllers, attached), every 41st tick; writes `cfg\controllers\<instance guid>.ini` (NAME, PRODUCT) | none | the game's device layer, raw values 0..65535 |
| bind an axis (steer, throttle, brakes, clutch, handbrake) | the axis' moves added up until a threshold (3000 steer, 6000 pedals, 15000 on a gamepad); writes `AXLE`, `JOY`, `MIN`, `MAX` / `SCALE`, `[CONTROLLERS] CONn`, `PGUIDn` (the **instance** GUID, upper case) | none | port |
| bind a button (gears, shifter, 25 secondary ones) | a button's **release**; the same writes; "already assigned: press again" | none | port |
| hats | listed by DirectInput, but AC never shows or binds them (`ListPOVs` stays empty) | none | nothing |
| pedals' range, invert, combined | `MIN` / `MAX` swapped or set from a two-thumb slider | none | port |
| degrees, FF gain / filter / minimum force / kerb / road / slip / ABS, understeer, half rate, brake gamma, steering gamma / filter / speed, debouncing | one ini key per slider or tick (`IniWriteValue`), snapped as WPF's `Slider` does | `savejsontoini` writes five of them from rustyAC's page | port |
| X360 tab | XInput pad 0; `XBOXBUTTON`, `[X360]` | none | port |
| keyboard / mouse tab | WPF keys; `KEY=0x..; Name`, `[KEYBOARD]` | none | port |
| input method | the tab itself: `[HEADER] INPUT_METHOD` | none | port |
| presets (load), saved setups (save, load, delete) | file copies in `cfg\controllers\presets` and `savedsetups`, then `AppIniFile.Merge` with the game's `controls.ini` | `copyini`, `Merge` ported | port |
| calibration wizard | the window's own wizard: wheel, pedals, shifter in steps, then the same writes with `MIN` / `MAX` measured | none | port |
| **test force** | **AC has none** (no force effect is ever made by the launcher) | none | nothing; `rustyac --ffb-test` stays |
| labels | `launcher\locales\<language>.ini` of the player's install, English text in the code | none | port (read from the install) |

**Not expected, found on the way:** the game itself does not read `[SHIFTER]` yet
(`input/wheel.rs`: "Not ported: the H-pattern shifter"), on any system. Binding gears that do
nothing would be no use, so it is part of this task.

**Estimate:** 3 to 3.5 sessions (the prompt: 2): the real window in an oracle with stand-in devices
0.5, the window's model 0.75, the wizard 0.5, the page on both shells with the device source 0.75,
the H-shifter 0.5, the Linux proofs 0.5. Done in committed, proven parts.

### 16.2 The oracle (done)

`tools/launcher_oracle --controls <script>` (`Controls.cs`) shows **the real
`ControllerSetupSlimDX`** off the screen, its timer stopped, and does what a player does line by line
(click a box, press a key, drag a slider, tick a box, pick a preset, `TICK n` polls). The devices come
from a stand-in `dinput8.dll` / `xinput1_3.dll` (`standin/standin.c`) that reads a text file, so
wheels, shifters and pads can be made up, moved, pressed and unplugged without hardware. After each
line the parts of the window's state that changed and the files it wrote go to a transcript. The
player's folder is a fake one and `Documents\Assetto Corsa` is checked to be unchanged.

### 16.3 The window's model and the wizard (done)

`rustyac-launcher`'s `controls.rs` (the window: boxes, devices, sliders, presets) and
`controls_wizard.rs` (the calibration wizard): what every click, key, slider, device move and poll
does to the window and to the files, with no drawing. `ControlsWindow::view` is what a page will draw.
Nothing calls it yet but the example `controls`, which runs the oracle's scripts.

Kept as AC does them (the transcripts show each): a button binds on its **release**; an axis' first
move is swallowed; the pad's early returns leave the whole poll, so the rescan counter stands still;
`CONn` names land on every box of a section, keyboard ones too; the two-thumb sliders write on a
code-made change once they have ever been dragged; the wizard's steering step writes `MIN=0`, `MAX=0`
into `[STEER]`; the wizard keeps its measured numbers when it is opened a second time.

| Check (AC's real window against the port) | Result |
|---|---|
| 31 scripts of the window (1 by hand, 30 random), Windows' own ini calls | 31 IDENTICAL |
| 30 scripts of the wizard (random players, half of them making mistakes) | 30 IDENTICAL |
| all 61 with the pure ini code (what Linux and the browser use) | 61 IDENTICAL |
| the Linux build in WSL, 5 of them | 5 IDENTICAL |
| proof area `launcher` (its 12 request lists and 5 of the scripts, `tools/proofs/launcher/controls/`) | 17 of 17 IDENTICAL |
| clippy `-D warnings --all-targets` (Windows, Linux, both wasm targets), `rustyac-launcher`'s tests | clean |

IDENTICAL: after every step the window's state (98 boxes, 24 sliders, 14 ticks, 4 ranges, devices, lists,
texts, wizard) and at the end the whole `cfg` folder, byte for byte. 13,072 steps, 934 writes of
`controls.ini`. The random scripts found three mistakes a hand-made one had not.

Not compared: `logs\launcher_controllers.log` (not written by the port), the right click on the
throttle's box (AC highlights the box and then does nothing with it), keyboards other than US off
Windows (the layout's character of an `Oem` key is the US one there), a device unplugged between a
wizard step and Apply.

Not run: `run_all.sh --quick`. Nothing but the `launcher` area builds or calls what changed (two new
modules, `jss::double_r` split in two with the same answers).

### 16.4 The device source, the page and the proofs (Resume 1, done)

**`build.cmd` and line endings:** git stores it with LF, and cmd runs it so: a fresh checkout (a
scratch `git worktree`, the file LF on disk) builds both stand-in DLLs, as `farm_task.cmd` (LF too) has
always run on the VM. Nothing changed. ("vswhere is not recognized" comes from `vcvarsall.bat`.)

**The device source**, `rustyac --controls-devices` (`desktop.rs`): started by the launcher while the
window is open, 20 readings a second on its standard output (`dev` lines in the stand-in's own format
plus the `JOY` number, `pad`, `end`), ended with the window. The game's own device code:
- **Windows** (`dinput.rs`): opened as AC's launcher does, DirectInput's own range (0..65535) and an
  Xbox pad's twin too. Plugged in or out: DirectInput's list, once a second.
- **Linux** (`dinput_sdl.rs`): the numbers `JOY` has in the game (`[CONTROLLERS] PGUIDn`), the product
  GUID as the instance GUID. An Xbox-layout pad keeps its number and shows nothing to bind (the game
  reads it as the pad). A second device of one model is left out (`shortcut:`).
- **Found on the way, fixed:** SDL 3.4.20 hears of a new device from udev only in `SDL_PumpEvents`, not
  in `SDL_UpdateJoysticks`; the process pumps now. And `ordered` took `PGUIDn` only up to the first
  number without a line, but the window writes a line only for what it has bound: with a wheel as
  device 1 and nothing bound on device 0, the game's numbers depended on SDL's order.

**The page** (`controls.html`, drawn from `ControlsWindow::view`; `controls_link.rs` feeds the model):
an `<iframe>` over the theme, which stays alive underneath as it does under AC's window, so it gets
`ACControlsEvent Visible true / false` and `Error`. `showcontrols` opens it, the page asks
`rustyaccontrols[?do=<a line of the oracle's scripts>]`. Labels from the install's
`system/locales/launcher`. rustyAC's own slider (the keyboard's speed sensitivity) and the extra cars
and tracks are below the window. Without a device source the page is the sliders it was; the browser
does not open it today (`onControls` shows its own panel).

**What drives:** the game's own copy of the bindings (`rustyac_controls.ini`, written at its first
drive) came before any `controls.ini`, so a second Drive would have ignored the window. Once the window
has been opened (it makes `cfg\controllers\savedsetups`), the newer of the two drives (section 17; until
then the launcher passed `--controls`). A player who never opens it drives as before.

| Proof | Result |
|---|---|
| **Windows, the page against AC's real window:** the page in rustyAC's launcher, its elements clicked, the devices through `rustyac --controls-devices` and the x64 stand-in DLLs. `page` (245 lines: axes, gears, H-shifter, buttons, sliders, ranges, ticks, X360, keyboard, presets, save, load, delete, unplug and plug in), `pagewiz`, `pagewiza` (the wizard left and applied), `lx`, `lxplug` | `controls.ini` and the `controllers` folder (25 to 27 files) byte-identical, 5 of 5 |
| **Linux (WSL), kernel devices (uinput):** a G29, an Xbox pad and a G25-style shifter bound on the page (`lx`), the wizard (`lxwiz`), unplugged and plugged in (`lxplug`), against AC's real window on the same lines | byte-identical, 3 of 3 |
| **The shifter's keys:** `[SHIFTER] ACTIVE, JOY, GEAR_1..6, GEAR_R` (bound by hand and by the wizard) | as AC writes them (in the files above) |
| **Linux, the saved file drives:** Drive from the launcher, BMW M3 E30 at Laguna Seca, the shared memory read while the fake G29 moves | wheel right / left: steer +0.221 / -0.237; half throttle 0.500, full 1.000; brake 1.000; paddles 1 -> 2 -> 3 -> 2; 333.33 Hz |
| **Force reaches the kernel** | 6,300 constant-force uploads, 5,961 not zero, errors none |
| the model in the proof area `launcher`: its scripts and the new `page` | 6 of 6 IDENTICAL |
| the events the theme got | `Visible, true`, the `Error`s, `Visible, false` (both systems) |
| `run_all.sh --quick` (14 areas) | 271 of 271 IDENTICAL (one sound case crashed in FMOD 1.08.12's own DLL, `leftovers.md`'s FMOD row, and was IDENTICAL run again alone) |
| full `gui` and `launcher` | 155 of 155 and 18 of 18 IDENTICAL |
| clippy `-D warnings --all-targets` (Windows, Linux, both wasm targets), the launcher's and the input's tests on Windows and Linux | clean, all pass |

With `AUTO_SHIFTER=1` (AC's default assists) the automatic gearbox takes a paddle's gear back, as it
should; the gear row above is with it off.

**Rerun** (`re/scratch/taskW6/`): `pagegen.py`, `lxgen.py` (the scripts), `cmp.sh <name>` (AC's window
and the model), `page_cmp.sh <names>` (the page on Windows), `linux_page.sh <names>` as root in WSL
(`DRIVE=1`: then Drive), from script files (`lx_both.sh`): Git Bash and `wsl` both rewrite arguments.
`page_run.py` is the player, `wheel.py` the kernel devices, `run/ac` the tester's pack
(`taskP3/tp/rustyAC-test-pack.zip`, to be unpacked there again; its
short car list makes the theme fast on `/mnt/c`). A run counts only with `RUN COMPLETE`. `cd` into `re/`
and `..` leads to the main folder (a junction): absolute paths.

Not done: AC stops polling while its window has no focus (this one goes on); the errors AC raises at its
own start (before its theme listens) come when the window is opened instead; the pictures of AC's wizard
(a wheel, pedals, a gate) are text and the live bars here.

### 16.5 Resume here (W6)

W6 is done. The H-pattern shifter in the game (`wheel.rs`, `DICarControl::acquireControls` @
0x14007fe70, the branch left out) was Task I1 (section 17).

## 17. The H-pattern shifter and the two controls files (Task I1, done)

**The rules** (`DICarControl` in acs.exe; `input/wheel.rs`):

| Key / event | What it does |
|---|---|
| `[SHIFTER] ACTIVE` | 0 or missing: nothing else is read, the paddles shift. Else the lever is on ("preferred") |
| `JOY` | the device of the lever; not there: neutral, always |
| `GEAR_1` ... `GEAR_7`, `GEAR_R` | the buttons; -1: none; a missing key is button 0. Numbers outside 0..127 read the bytes beside the buttons (axes before, hats behind), and so do we; past those (-33 and less, 144 and more) it is the game's own memory: `unproven:`, taken as not held, one line in the log |
| the car | `drivetrain.ini [GEARBOX] SUPPORTS_SHIFTER=1`, else the paddles shift |
| a gear held | the request goes to the gearbox as it is: 0 reverse, 1 neutral, n + 1 gear n. Nothing held: neutral. Several held: the highest. The paddles and their keys do nothing |
| the clutch pedal | does not matter to the request; whether the gear goes in is `Drivetrain::setCurrentGear`'s rule (clutch, revs, grinding), ported long ago |
| the automatic gearbox (`AUTO_SHIFTER`, Ctrl+G) | on: the lever is off, the paddles and the aid shift. Off again: the lever is back. An AI driver that has taken over (Ctrl+C) keeps the key's news from the device |
| a server's "auto clutch off" | counts with the wheel only: a pad and the keyboard need the aid (`isAutoclutchNeeded`), and `CarAvatar::setAutoClutchEnabled` ignores the request to switch it off (Task K1; we heard the server on every device before) |
| the AI driver after Ctrl+C | its constructor switches the aid on, and nothing switches it off again |
| `INPUT_METHOD=AI` (Task F1) | the AI driver is the session's device (`CarAvatar::initControls`), made before `DrivingAssistManager`, and it does not need the aid (`isAutoclutchNeeded` 0): `AUTO_CLUTCH=0` or a server's "off" switches its aid off again at every session's start (we used to leave it on) |
| the automatic clutch | does not know the lever. On, it overwrites the clutch of every device each step; `--clutch-override` / `[RUSTYAC] CLUTCH_OVERRIDE=1` (not AC's, off by default): it stands back while the clutch is held |

**Not AC's** (`docs/game/first_drive.md` 5): AC has one device a session. When a pad or the keyboard
takes over from the wheel, the lever's request ends.

**The two files.** `rustyac_controls.ini` (yours) and the launcher's `cfg\controls.ini`: `--controls`
first; then, once the controls window has been opened (it makes `cfg\controllers\savedsetups`), the newer
of the two, yours when they are equally old, with rustyAC's own sections from `rustyac_controls.ini` either
way; before that only yours; then AC's own; then the built-in layout. `bindings from <file> (<why>)` at
the start. The launcher passes no `--controls`, only `--cfg-dir` (where its window saves), so both ways of
starting choose alike. Its start used to write `cfg\controls.ini` again unchanged
(`AppIniFile.Format`), which would have made it the newer one every time: unchanged, it now keeps its time.

| Proof | Result |
|---|---|
| the game's own `DICarControl` (constructor, `acquireControls`, `onAutoShifterChanged`) against ours on 4 tapes of made-up files and devices, on Windows and the same tapes on Linux: 200,000 calls in 400 settings, every gear, neutral, reverse, the clutch up and down, the aid on and off, cars with and without the support | IDENTICAL, every output bit (request, paddles, axes, 15 buttons, the triggers); the deliberate fault is caught |
| the gearbox behind it: `pt_lever` / `pt_lever_aid` (the lever through R, N, 1 to 7 and back, the clutch down and up; the automatic clutch off / on) through the game's `Car` and ours, BMW M3 E30 and GT86 | bit-exact, 4 x 5,334 steps (the E30's are kept in `oracle/car_lever`, area `physics`) |
| Linux, the kernel's devices: a G29, a G25-style shifter, the game started without the launcher | E30 (automatic clutch on) and GT86 (off): every gear the car has and R reach the gearbox, nothing held is neutral, gear 6 in the five-speed E30 is neutral, the paddle does nothing, the car drives off in 1st. Automatic gearbox on: the lever does nothing. 458 GT2 (paddles): the lever does nothing, the paddle shifts. `bindings from .../cfg/controls.ini (not older than .../rustyac_controls.ini ...)` |
| the two files: both orders, equal times, the window never opened, one unusable, one missing, `--controls` | unit test `the_newer_of_the_two_controls_files_counts` |
| the same with the launcher's start line | that test, and rustyac-launcher's `a_drive_takes_the_bindings_as_the_game_alone_does` (the line itself) |
| the clutch held with the automatic clutch on: by default `GameSim` equals the car stepped directly, which equals the game's (`launch_autoclutch_on`, `pt_lever_aid`), every bit of 1,970 steps; with the switch the old behaviour, also in its replay | test `the_clutch_button_holds_the_car_only_with_the_switch` |
| Task K1: the server's and the AI driver's clutch aid through whole sessions of `GameSim` (the clutch held by hand, a reset, a new session). The game's side: its own `DrivingAssistManager` on its own wheel, pad and keyboard objects, aid off and on, offline and both servers (18 sessions, 10,800 steps); and the aid's flags after each of 10,000 steps of a drive begun without it and handed to `AIDriver` (`ai_handover_manual`: off until step 300, on from there), the drive itself bit-exact at 0, 1 and 8 threads | IDENTICAL; with `sim.rs` as before I1 Resume 1 (`clutch_check --fault`) both are DIFFERENT. Area `fresh`, part `clutch` (in `--quick`) |

**Rerun:** `car_oracle wheel-micro --seed <n> --steps <calls> --root <scratch>`, then the example
`wheel_check <scratch>/wheel.tape [--fault]`; `car_oracle all --car <car> --out <dir> --only
pt_lever,pt_lever_aid`, `chassis_compare run --dir <dir>` (the oracle's own tyre-only check says
"pressureStatic" for cars with a setup; it is not this proof). Linux: `re/scratch/taskI1/drive.sh <name>
<car>` as root in WSL.

## 18. Force feedback as AC: no cap, on by default (Task F1)

**Why:** the CachyOS tester's round 2 (G29) said yes to everything, with one note: "force feedback was
very light but worked". That was rustyAC's own safety cap (`FF_CAP = 0.3` in `input/dinput.rs` and
`dinput_sdl.rs`, from before anyone had a wheel): his drive's largest force was 30 %, so every strong
force was clipped too. And force feedback was off unless `--ffb` was given.

**Now, as AC:** a bound wheel gets the car's force while it drives (as before: turning it or pressing its
pedals takes over from the keyboard or a pad), with no cap; the strength is AC's own chain only, all set in
the controls window (W6): `[STEER] FF_GAIN` and `FILTER_FF`, `[FF_TWEAKS] MIN_FF` and the centre boost,
`[FF_ENHANCEMENT]`, the car's gain and yours.

| Option | What it does |
|---|---|
| `--no-ffb`, `[RUSTYAC] FFB=0` | no force feedback |
| `--ffb-cap <percent>`, `[RUSTYAC] FFB_CAP` | **not AC's**: no force beyond this share of the wheel's strength (a stronger one is held there); default 100, none |
| `--ffb` | does nothing now (kept so that old command lines start) |
| `--ffb-test` | unchanged: 20 % left, 20 % right, nothing |

**Ported on the way** (`DICarControl` in acs.exe, `input/wheel.rs`; they were missing):
- `sendFF` 0x140080e40's **soft lock**: with `system/cfg/assetto_corsa.ini [SOFT_LOCK] ENABLED` (read where
  the section is there, `!= 0`; ships as 0) and the wheel past the car's lock (`|currentLock| > 1`), full
  force back towards the centre (damper 1) instead of the car's.
- `ffEnabled` (+0x8, on from the constructor): off, the force is 0 and only the vibrations go out.
- The constructor's `system/cfg/assetto_corsa.ini`: `[FORCE_FEEDBACK] FF_SKIP_STEPS` when the file reads
  (ships as 0), else the constructor's own **1**, the port's old guess was 0; controls.ini's
  `[FF_SKIP_STEPS] VALUE` before both; a "SideWinder Force Feedback Wheel (USB)" gets 4 whatever they say.
- `InputDevice::sendFF` 0x14023f9b0's `cvttss2si`: a force too large for an int (over 214,748 times the
  wheel's strength, from gains in the thousands) is full force **the other way**, as in AC. The one
  difference kept: a force that is not a number sends nothing (AC: full force one way), as before.

**Still not ported:** the damper effect (`InputDevice::initFF` makes a `GUID_Damper` effect; `sendFF` sets
its coefficients to the car's damper x 10000 when it changes, and `[FF_EXPERIMENTAL] DAMPER_GAIN=1.0` ships
on, so AC's wheels are damped and ours are not), the force post-processor (`cfg/ff_post_process.ini`,
ships `ENABLED=0`), the rev LEDs. And rustyAC sends a magnitude only when it changed (AC: every due step,
the same value again); the force is the same.

| Proof | Result |
|---|---|
| **Windows, in process:** the game's own car (`car_oracle run --scenario spa_lap --track spa --car ks_ferrari_f2004`, `CAR_ORACLE_FF`) records every `sendFF(force, damper, userGain)` with the device's input and vibrations: 20,001 calls, 9,223 above 30 % of the wheel's strength, 420 above 100 %. `car_oracle ff-micro` hands them to the game's own `DICarControl` (constructor, `acquireControls`, `setVibrations`, `sendFF`) on a made-up wheel whose constant-force effect is a stand-in: the magnitude and flags its `SetParameters` gets. The example `ffb_check` plays the tape through `DiCarControl` and DirectInput's magnitude as `WheelDevice::send_ff` sends them | **68,001 calls IDENTICAL** in 25 settings, 46,195 forces sent. The drive with the wheel as AC's controls window leaves it (FF_GAIN 1, MIN_FF 0.05): every magnitude the game's, the largest **10000 (100 %)**, 9,222 past the old cap. The other 24: gains 0 to 1,000,000 and negative (1,992 overflow forces of -10000), minimum force, centre boost, skipped steps 0 / 1 / 2 / 4, no system file, the soft lock in 12 (1,367 full forces from weak requests), `ffEnabled` off, the SideWinder. Area `fresh`, part `ffb` (in `--quick`); `--fault` (the old cap back) is DIFFERENT at the second call |
| flags | the game's `SetParameters` flags are `DIEP_START | DIEP_DIRECTION | DIEP_TYPESPECIFICPARAMS` (0x20000140) the first time, `DIEP_TYPESPECIFICPARAMS` (0x100) after: dinput.rs's |
| unit tests | `force_feedback_is_on_with_no_cap_unless_asked` (keys and flags), `the_force_chain` (the soft lock, `ffEnabled`, the system file), `magnitude`'s overflow |
| **Linux (WSL)**: the same tape through the Linux build (`re/scratch/taskF1/lb.sh`); Linux clippy (`wgpu`, all targets) and the input tests | **68,001 IDENTICAL**, the drive's largest 10000; clean, pass |
| **Linux, the kernel's uploads**: `linux_input_check` on taskP3's uinput G29 (`fakedev.py`): 53 forces (0, +-1, +-1.5, NaN, tiny, random) as the kernel's constant-force level against DirectInput's magnitude, now with no cap | **53 IDENTICAL** (+-1 and beyond: the full level) |
| **Linux, a drive** (P3c's `ffdrive.sh` with `re/scratch/taskF1/ffdrive_user.sh`: no bindings, the game started **without** `--ffb`, BMW M3 E30 at Laguna Seca, the keyboard first, then the fake G29 turned to and fro, pedals pressed) | "force feedback ON (the constant force made on /dev/input/event0, opened read-write)"; the kernel got **12,162 uploads**, levels **-27171 .. 32767** (32767 = the wheel's full strength), 11,611 not zero; the game's end line "12160 updates sent, **largest 100 %**, errors: none" (before F1, capped: 24.19 %) |
| **K1's question** (section 17): `car_oracle clutch-micro` now also makes the session's device an `AIDriver` (its class, and what its constructor 0x140298c60 sets that the manager reads) before the game's own `DrivingAssistManager`: AUTO_CLUTCH 0 / 1, offline / server off / on | the game: **off** with AUTO_CLUTCH=0 or the server's off (`0 1`), on otherwise. `clutch_check`: 24 sessions **IDENTICAL** (6 of them the AI driver's at Magione, through a reset and a new session); before the fix DIFFERENT ("step 0 has (true, true), the game (false, true)") |

| `run_all.sh --quick` (13 of 14 areas, in two parts: the PC turned off during the first) | **190 of 190 IDENTICAL**, 0 errors: physics 9, dumps 6, render 18, shaders 4, fresh 67 (with `ffb` and the clutch's AI sessions), net 20, gui 29, python 1, sound 4, replays 6, launcher 2, browser 24, ai_page 10. **csp not run**: the suspect `extension/internal/patch.lua` / `user.lua` were back in the install (written 2026-12-03 00:30), and csp runs wait until Super quarantines them |
| clippy `-D warnings --all-targets` (Windows, Linux with `wgpu`, both wasm targets, car_oracle) | clean |

**Rerun:** `CAR_ORACLE_FF=<scratch>/forces.txt car_oracle run --track spa --scenario spa_lap --car
ks_ferrari_f2004 --out <dir> --root <root>`, then `car_oracle ff-micro --root <scratch>` (reads
`forces.txt`, writes `ff.tape`), then the example `ffb_check <scratch>/ff.tape [--fault]`; or
`FRESH_PARTS=ffb bash tools/proofs/fresh.sh`.

**Done.** Left for later: the damper effect (above), the post-processor (both done in Task F2, section 19), the csp area of this commit's quick run.

## 19. The wheel's damper and the force post-processor, as AC (Task F2)

**Why:** after F1 the force was AC's, but AC's wheels are also **damped**: `system/cfg/assetto_corsa.ini
[FF_EXPERIMENTAL] DAMPER_GAIN=1.0` ships on, and rustyAC sent no damper. (The prompt says controls.ini's
DAMPER_GAIN; AC reads both damper keys from the system file, in `PhysicsEngine`'s constructor.)

**Ported** (`input/wheel.rs`, `dinput.rs`, `dinput_sdl.rs`, `desktop.rs`):
- **The car's damper**, `Car::onTyresStepCompleted` (already ported, now `chassis::device_damper`):
  `((1 - DAMPER_MIN_LEVEL) * fade + DAMPER_MIN_LEVEL) * DAMPER_GAIN`, `fade` 1 at a standstill to 0 by
  10 km/h. New: the two keys are read from the install's `system/cfg/assetto_corsa.ini` as
  `PhysicsEngine` 0x140262430 reads them (whether `[FF_EXPERIMENTAL]` is there or not, a missing key 0),
  before they were always the shipped 0 and 1. A value the game throws on is said in the log, and the
  damper keeps 0 and 1.
- **The effect**, `InputDevice::initFF` 0x14023f580: a `GUID_Damper` next to the constant force (coefficients
  and saturations 10000, endless, not started). A wheel whose driver cannot make one: "force feedback ON,
  no damper (the wheel's driver ...)" once at the start, and the force goes on alone, as AC's ("ERROR:
  DAMPER CREATION FAILED").
- **Its updates**, `InputDevice::sendFF` 0x14023fa90, on every step the force is due: the first sets
  `DIEP_START | DIEP_DIRECTION | DIEP_TYPESPECIFICPARAMS | DIEP_GAIN` (gain 10000), later ones only
  `DIEP_TYPESPECIFICPARAMS`, and only when the value changed (a value that is not a number: never). The
  `DICONDITION`: offset 0, both coefficients `cvttss2si(damper * 10000)` (no clamp: beyond an int it is
  `i32::MIN`), both saturations 10000, dead band 0. Past the car's lock with `[SOFT_LOCK]` on, the damper is 1.
- **Linux:** SDL's `SDL_HAPTIC_DAMPER` (the kernel's `FF_DAMPER`) with the same `DICONDITION`, converted as F1
  converts magnitudes: the smallest SDL value that SDL's own DirectInput backend turns back into it
  (coefficients `haptic_level`, saturations 65534 for 10000: `CCONVERT(sat / 2)`).
- **rustyAC's own, as for the force:** a wheel that is not driving (the keyboard or a pad drives), or the
  pause, gets damper 0; `--ffb-cap` does not touch the damper (it is no force).
- **The post-processor**, `FFPostProcessor` (DICarControl +0xa88): its constructor 0x140279560 reads Documents'
  `cfg/ff_post_process.ini` (ships `[HEADER] ENABLED=0`); `getProcessedFF` 0x140279a80 shapes the force after
  the gains: `TYPE=GAMMA` `sign * |f|^[GAMMA] VALUE`, `TYPE=LUT` `[LUT] CURVE(|f|) * sign` (an inline curve or a
  file beside the ini; none: an empty curve, every force 0), sign 1 / 0 / -1 (not a number: -1). Another
  `TYPE` leaves the type as memory had it: zero here, gamma with gamma 1 (`docs/port/differences.md`,
  Repeatability). The soft lock's full force is not post-processed. On, the start says so in one line.

| Proof | Result |
|---|---|
| **Windows, in process** (`fresh`, part `ffb`, three drives): F1's Spa lap in the F2004 with the damper keys `0 0`, `0.2 0.5`, `0 1` (`CAR_ORACLE_DAMPER`); `ff-micro` now also gives the game's `InputDevice` a stand-in damper (its `SetParameters`: the `DICONDITION`, `dwGain`, flags, and the rest of the `DIEFFECT` checked) and each settings a `cfg/ff_post_process.ini` (10 files: off, gamma 0.5 / 1.7 / none, two inline curves, a missing curve file, an unknown and a lower-case type, no file). `ffb_check` holds the port to every call: the car's damper from the call's speed and the keys, the post-processor's reading (enabled, gamma, type, the curve's points as hex), the magnitude and flags, the damper's parameters | **3 x 68,001 calls IDENTICAL** in 25 settings (21 with the post-processor on). Damper updates: 860 / 2,504 / 2,504; the drive's own: 1 (all 0) / 574 (largest coefficient 5000) / 574 (largest **10000**). The drive's hash is the same at the three gains (the damper does not touch the physics). `--fault` (the cap), `--fault post` (no post-processor), `--fault damper` (the gain read as 1): each DIFFERENT |
| **Linux (WSL)**: the three tapes through the Linux build (`re/scratch/taskF2/lb.sh`), its input tests and clippy (`wgpu`, all targets) | **3 x 68,001 IDENTICAL**; 36 tests pass; clean |
| **Linux, the kernel's uploads**: `linux_input_check` (new `damper <f>`) on P3's uinput G29, which now also offers `FF_DAMPER` (`re/scratch/taskF2/fakedev.py`, `linux.sh` as root): 43 dampers (1, 0.5, 0, 0.97125, 2, -0.3, NaN, 1e6, tiny, repeats, 30 random): each upload's `ff_condition_effect` against DirectInput's `DICONDITION` through SDL's DirectInput conversion, direction 0x4000, endless; no upload where DirectInput gets none | **43 IDENTICAL** ("force feedback ON (the constant force and the damper made on /dev/input/event0 ...)"); forces 53, rumble 6 IDENTICAL as before |
| unit tests | `the_damper_and_the_post_processor`, the soft lock's damper in `the_force_chain` |
| `run_all.sh --quick` (13 of 14 areas) | **194 of 194 IDENTICAL**, 0 errors: physics 9, dumps 6, render 18, shaders 4, fresh 67 (`ffb` with the three damper settings), net 20, gui 29, python 1, sound 4, replays 6, launcher 2, browser 24, ai_page 10. The browser's "Full mode's render scale 100 % to 50 %" hung once under the full lane load (the page did not answer in 900 s, no `scale_100.png`) and was IDENTICAL when `run_all` ran it again alone; cause not found (this task changes no browser code). **csp not run**: the suspect `extension/internal/patch.lua` / `user.lua` are still in the install |

**Rerun:** `CAR_ORACLE_DAMPER="0.2 0.5" CAR_ORACLE_FF=<scratch>/forces.txt car_oracle run --track spa --scenario
spa_lap --car ks_ferrari_f2004 --out <dir> --root <root>`, `car_oracle ff-micro --root <scratch>`, the example
`ffb_check <scratch>/ff.tape [--fault [post|damper]]`; or `FRESH_PARTS=ffb bash tools/proofs/fresh.sh`. Linux:
`re/scratch/taskF2/lb.sh` (WSL user), `re/scratch/taskF2/linux.sh` (`wsl -u root`).

**Not done:** the rev LEDs; `[FF_EXPERIMENTAL] ENABLE_GYRO` and `[LOW_SPEED_FF]` (read from the file since Task R3, section 20),
were then the shipped values (they change the physics' force, not the damper).

## 20. The gyro and the low-speed force read from the file (Task R3, part 0)

**Ported** (`chassis::ff_physics_keys`, applied in `desktop.rs` next to F2's damper keys): `system/cfg/assetto_corsa.ini`
as `PhysicsEngine`'s constructor 0x140262430 and `initLowSpeedFF` 0x140263c90 read it, before this always the
shipped values. `[FF_EXPERIMENTAL] ENABLE_GYRO` only where the section is there (`getInt != 0`: `gyroWheelGain`
0.004, else 0); `[LOW_SPEED_FF] SPEED_KMH, MIN_VALUE` only where that section is there (a missing key 0, and
`initLowSpeedFF`'s own line "USING FF LOW SPEED VALUES: ..."). Without the section, or without a file, the
constructor's **3 km/h and 0.5** (not the shipped 0.01). A value the game throws on is said in the log and the
three keep 0, 3 and 0.01. A replay keeps the values it was recorded with. Section names are case-sensitive and a
repeated key keeps its first value, as in AC. The browser reads no system file: it keeps 0, 3 and 0.01.

| Proof | Result |
|---|---|
| **The keys** (`car_oracle ff-keys-micro`): 60 files (the shipped one, ENABLE_GYRO 0 / 1 / 2 / -1 / 0.9 / 1.7 / empty, no key, a near-miss and a lower-case section, partial and empty `[LOW_SPEED_FF]`, 0 / negative / `1e2` / comment values, a repeated key, no sections, an empty file, no file, 40 random) through the game's own `PhysicsEngine` constructor; its `gyroWheelGain` (+0x148) and `mzLowSpeedReduction` (+0x13c, +0x140) against `ff_physics_keys` on the same file | **60 IDENTICAL**, 21 with the gyro on |
| **A lap** (`CAR_ORACLE_FF_KEYS="1 400 0.3"`: the gyro on, the reduction over the whole lap): F2004 at Spa, `spa_lap`, chassis_compare with the port reading the drive's keys (`ff_keys` in the recording) | **20,001 of 20,001 steps bit-exact** (`car.lastFF`, the page's final FF). The gyro's term had only ever run at gain 0. Fault (the shipped keys given to the port): DIFFERENT at step 0, `page.finalFF` |
| clippy `-D warnings --all-targets` (rustyac-physics, rustyac-game, car_oracle, chassis_compare) | clean |

Both run in `fresh`, part `ffb` (in `--quick`). **Rerun:** `car_oracle ff-keys-micro --root <scratch>`;
`CAR_ORACLE_FF_KEYS="1 400 0.3" car_oracle run --track spa --scenario spa_lap --car ks_ferrari_f2004 --out <dir>
--root <root>`, then `chassis_compare run --dir <dir>`; or `FRESH_PARTS=ffb bash tools/proofs/fresh.sh`.

## 21. Linux on the release (Task R3, v1.1.7)

**release.yml:** a tag builds the Linux tar.gz again (R2's 7eb69e20 reversed, the runner kept at ubuntu-22.04), and
the Windows job `needs: linux`: no release unless both build. The Windows job downloads the `linux-x64` artifact and
publishes `rustyAC-vX.Y.Z-linux-x64.tar.gz` and its `.sha256` with the zips. The asset is programs only (the two
programs, FMOD's two libraries, the required-file lists, the licences, `HOW_TO_RUN.txt`): no Kunos file.

**On the way:** CI's first Linux-only run (47345363580) failed in its Test step: `rustyac-math`'s
`log2f_exact_powers` made 2^-149 with `powi`, which is 0 on Linux (1 / 2^149, and 2^149 overflows), so `log2f` rightly
said -inf. The test now builds each power from its bits (fc76aa9b); the port was right.

**The 22.04 distro again:** `rustyac-2204` was gone, so it was made anew from Canonical's own WSL image
(`ubuntu-jammy-wsl-amd64-ubuntu22.04lts.rootfs.tar.gz`, sha256 checked), its disk in `re/scratch/taskR3/ubuntu2204`,
set up as a tester's desktop by `re/scratch/taskR3/setup22.sh` (HOW_TO_RUN's packages, the X and sound libraries SDL
loads, Xvfb, xdotool, de_DE, the uid 1000 user, systemd). No build tools: it runs CI's programs. **Kept registered
for later Linux releases** (Super, 2026-12-04).

| Proof | Result |
|---|---|
| CI's file: release.yml's Linux-only run on `web` at fc76aa9b (run 47351656453), `rustyAC-v1.1.7-linux-x64.tar.gz`, 11.5 MB | built, the job's tests pass, packed; sha256 OK after download |
| The GLIBC_ table of CI's files (`re/scratch/taskR3/ci_pack.sh`, on 22.04) | `rustyac` **GLIBC_2.35**, `rustyac-launcher` GLIBC_2.34, `libfmod.so.14` / `libfmodstudio.so.14` GLIBC_2.2.5 (GLIBCXX_3.4, the same files as the inputs); `ldd`: 0 libraries missing for either program on glibc 2.35 |
| The test file from CI's programs with the test pack added here (never on CI): `re/scratch/taskR3/dist/rustyAC-test-linux-x64-r4.tar.gz` (581 MB, a proof file, not sent) | every program, `linux_check.sh` and `HOW_TO_RUN.txt` in it byte for byte as CI made them |
| Round 2's flow on **Ubuntu 22.04** (P3d's `g22_e2e_home.sh` with `FILE=` the r4 file: the folder `r2 Test`, de_DE, the X keyboard German, the fake G29, `./linux_check.sh wheel` with the answers piped) | `linux_check exit 0`; the force test's three forces at the kernel, "3 updates sent, largest 20 %, errors: none"; the drive **16,395 physics steps in 49.2 s = 333.33 Hz**, 952 frames; the archive made. The 317 GL shader messages (`vec4` to `uvec4`) are the same count as P3d's 22.04 runs |

**Rerun:** `gh workflow run release.yml --ref web -f linux_only=true`, `gh run download <id> --name linux-x64 --dir
re/scratch/taskR3/ci`; `wsl -d rustyac-2204 -u root bash .../re/scratch/taskR3/ci_pack.sh`; `MSYS_NO_PATHCONV=1 wsl
-d rustyac-2204 -u root env FILE=<the r4 file> bash .../re/scratch/taskP3d/g22_e2e_home.sh <run name>` (results in
`re/scratch/taskP3/r5/run/<run name>`).

## 22. The rev lights (Task F3)

AC drives a wheel's rev lights in two ways; Task F3 ports both.

### 22.1 Logitech: `setG27Leds`

`Car::pollControls` 0x140274e70 hands the driver's device `setEngineRPM(rpm, limiter x 0.75, limiter x 0.95)` every
physics step (`(0, 1000, limiter)` while the controls are locked); `DICarControl::setEngineRPM` 0x140081000 passes it
to the steering device's `InputDevice::setG27Leds` 0x14023fb80. That one sends only when the device is open and its
`lightCounter` (+0xd8, 0 from the constructor) is above 50; the send sets the counter to 0 without counting itself, so
it is **one call in 52** (the 52nd, 104th ...), not every 51st as R3's note said. What it sends is
`IDirectInputDevice8::Escape` (vtable slot 24) with a `DIEFFESCAPE` of size 40, command 0, 20 bytes in, nothing out: the
`LogitechSteeringWheel::WheelData` size 20, version 1, the rpm, the first light's rpm, the red line. The game ignores the
answer. `~InputDevice` 0x14023f4a0 sets the counter to 100 and sends `(0, 10, 20)`: every open device's lights go out.

- **Windows** (`input/dinput.rs`): the same escape on the steering device (`DirectInput::set_g27_leds`), the off
  escape on every open device in `Drop`. A driver that refuses it (every wheel but Logitech's) is said once:
  "rev lights: ... does not take Logitech's escape".
- **Linux** (`input/dinput_sdl.rs`): there is no evdev escape. Linux's `hid-lg4ff` gives a G27 / G29 five LED-class
  lights, found from the wheel's evdev node: `/sys/class/input/eventN/device/device/leds/<hid name>::RPM1..5`. At
  the same calls, `lg4ff_leds` lights them from the same three values: the first at the first light's rpm, one more
  each quarter of the way, all five at the red line. **unproven:** Logitech's Windows driver turns the escape into
  lights in its own code, which is not ours to read; the first use writes one line saying so. Only a change is
  written. The files belong to root: a refusal is said once with the udev rule that opens them
  (`ACTION=="add", SUBSYSTEM=="leds", KERNEL=="*::RPM[1-5]", RUN+="/bin/chmod a+w /sys%p/brightness"`).
- The shared part is in `input/wheel.rs`: `g27_wheel_data`, `G27Leds` (the counter), `lg4ff_leds`.

| Proof | Result |
|---|---|
| **The game's own chain**: the drive (`CAR_ORACLE_FF`, F2004 at Spa, `spa_lap --steps 42001`, 126 s along the AI line) now records every `setEngineRPM` the game's `Car::pollControls` makes (`rpm` lines); `car_oracle ff-micro` hands them to the game's `DICarControl::setEngineRPM` on its stand-in wheel, whose `Escape` logs the `DIEFFESCAPE` and its bytes, then calls the game's `~InputDevice`; `ffb_check` holds `G27Leds` and `g27_wheel_data` to it | **IDENTICAL: 42,001 calls, 807 escapes and the destructor's**, byte for byte. Fault (`--fault leds`, the counter one call ahead): DIFFERENT at the first escape |
| The same with the default 20,001 steps (as `fresh` runs it) | IDENTICAL: 384 escapes and the destructor's |
| **Linux's lights for the lap's escapes** (`ffb_check`, `lg4ff_leds` on each) | 0 lit 378, 1 lit 44, 2 lit 58, 3 lit 88, 4 lit 143, 5 lit 96 |
| Unit tests: `rev_lights_as_set_g27_leds` (the bytes, the 52nd / 104th / 156th call, a closed device only counts, the destructor's send, the mapping's edges, NaN, a red line at or below the first light), `rev_lights_are_found_from_the_evdev_node` (Linux: a fake `/sys/class/input`, the order RPM1..5, another node, a wheel with four lights) | pass (Windows; Linux in WSL) |

No Logitech wheel or `hid-lg4ff` here (WSL's kernel has no `LOGIWHEELS_FF`): the lights themselves are not seen.
In `fresh`, part `ffb` (each of its three drives). **Rerun:** `bash re/scratch/taskF3/leds/lap.sh` (`STEPS=42001` for
the long drive); `MSYS_NO_PATHCONV=1 wsl -e bash /mnt/c/.../re/scratch/taskF3/leds/lb.sh` for Linux.

### 22.2 Fanatec: `FanatecUpdater`

`Sim`'s constructor makes a `FanatecUpdater` 0x140099f70 for the player's car and keeps it only when it found a wheel
(`IsConnected`); the game then calls its `update` 0x14009a610 every frame, and its destructor 0x14009a520 at the end.
Ported in `input/fanatec.rs`, the SDK behind a trait (`FanatecSdk`: `enumerate`, `caps`, `query`, `led_count`, and the
calls that answer nothing, `Cmd`):

- **Constructor:** `system/cfg/fanatec.ini [SETTINGS]` (AC ships `ENABLED=1`, `BLINK_MAX_TIME=0.1`,
  `MESSAGE_MAX_TIME=1.0`, `GEAR_MAX_TIME=1.0`, `SHOW_NEXT_GEAR=0`): `ENABLED` 0 stops there; no file keeps the
  defaults (0.1, 1, 1, off) and goes on. Then `FSDeviceEnumerator::EnumerateInstance(0, 1, ...)` until a device's
  `GetDeviceInfo` name is `FSDeviceWheelPorsche`, `...CSR`, `...CSW` or `...CSL` (each other one is released). Caps bit
  0x10: the rim's rev lights (`QueryInterface` 5), else the base's (6); bit 4: the display (4); always the wheel (8),
  whose autocentre is switched off.
- **update(dt):** the bounds `limiter x 0.75` / `x 0.95` (made again while either is 0 or NaN). A gear change starts the
  gear timer; revs over the limiter start the "message": the lights then blink all together every `BLINK_MAX_TIME`,
  else light one by one from `min + 10` rpm in `(max - min) / (count - 1)` steps, `count + 1` calls from index
  `count` down to 0 (one past the last light, as the game does). The display shows the speed (km/h, or mph with
  `Speed::useMPH`, truncated as `cvttss2si`) from 5 km/h once the gear has shown for `GEAR_MAX_TIME`, else "r", "n" or
  the gear's number in the middle digit (the next gear while blinking with `SHOW_NEXT_GEAR`), with the game's fixed
  segments on the outer two digits. Without rev lights the gear timer never starts, as in the game.
- **Destructor:** lights off, display 0 and off, the interfaces destroyed, the device released.

| Proof | Result |
|---|---|
| **The game's own `FanatecUpdater`** (`car_oracle fanatec-micro`): `EnumerateInstance` patched to hand out stand-in devices whose `IFSDevice`, `IFSCmdLedRevs`, `IFSCmdLedSevenSegmentDisplayThreeDigits` and `IFSCmdWheel` log every call; 60 cases (each of 9 `fanatec.ini` files: AC's, `SHOW_NEXT_GEAR=1`, `ENABLED=0`, none, odd times, keys missing, `ENABLED=` empty, another section, negative values; then random device lists with other names, caps 0 / 4 / 0x10 / 0x14 / 0xff, interfaces refused, 16 / 10 / 6 / 4 / 2 / 1 / 0 lights, mph), 400 frames each of a made-up car (limiters 0 / 7250 / 8000 / 18000, revs over the limiter, gear changes, slow speeds, NaN revs and speeds, dt 0 to 0.4 s), then the destructor; `fanatec_check` plays it through the port | **IDENTICAL: 60 cases (33 with a wheel), 13,200 frames, 69,295 SDK calls** and the updater's fields after every frame (2,712 frames blinking, 1,457 showing the speed; "r" 58, "n" 299, a gear number 3,379 times). Faults: `--fault display` (a segment flipped), `--fault blink` (the blink timer): DIFFERENT at the first frame |
| clippy `-D warnings --all-targets` (rustyac-game, car_oracle) | clean |

In `fresh`, part `ffb`. **Rerun:** `car_oracle fanatec-micro --root <dir>`, then `cargo run --release -p rustyac-game
--example fanatec_check -- <dir>/fanatec.tape`.

**Not done yet (22.3):** what is behind the SDK. The updater is ported and proven, but the game does not make one yet:
nothing answers `FanatecSdk` until Fanatec's SDK itself is ported (below), and no Fanatec wheel is here to show it.

### 22.3 Resume here: Fanatec's SDK, Linux, the game

Sized after reading the SDK's entry points: about 49 KB of acs's code (0x1401dde00 to 0x1401ea000). **1 to 1.5
sessions for (a) and (b), 0.5 for (c) and (d).**

- **(a) The SDK's Windows side**, as acs links it, behind `FanatecSdk`: `FWDeviceEnumeratorImpl::_GetInstance`
  0x1401de180 (SetupAPI through `DSWinSetupApiDeviceInfoSet` 0x1401dea00 to 0x1401ded50; `_isFanatecDevice`
  0x1401de350: vendor 0x0EB7, wheels PID 0x0197, 0x0011, 0x038E, 0x0001, 0x0004 col01, 0x0E03, 0x0005 / 0x0006 /
  0x0007 col01; add-ons 0x1839, 0x183B, 0x6204, 0x1A95, 0x1A92, 0x1A93), `FWDeviceWheel` 0x1401df440 /
  `FWDeviceAddOn` 0x1401df860 (their `GetDeviceInfo`, `GetDeviceCaps`, `QueryInterface`, `Release`),
  `FSCmdLedRevsWheelRim` 0x1401e1870 / `...WheelBase` 0x1401e1940 over `FSCmdLedRevsBase` 0x1401e8b40 to 0x1401e9990
  (`ItemSetOn/Off`, `SubmitToDevice`, `InternalSendCmdLeds`, `...RevsWithChanges`, `...LedColorChange`,
  `InternalRp1LedCmdTranslate`, `SyncRevLedsCmdSend`), the display's class (from `FWDeviceWheel`'s `QueryInterface`
  kind 4), `FSCmnCmdWheel::SetAutocenter` 0x1401e3440, `FSWinCmdUsbHid` 0x1401e3610 to 0x1401e3ab0 (`Open`, `Write`,
  `HidSendCommand`), `FSWinCmdWheelConfig` 0x1401e3ac0 (the rim type from the registry), `FWThreadOutputHandler::Start`
  0x1401e9cc0 (the output thread).
- **(b) The proof:** the HID reports can be proven after all, in process: car_oracle stands in for the device at the
  Windows calls the SDK makes (SetupAPI's lists, `CreateFileW`, `WriteFile` / `HidD_SetOutputReport`, the registry
  key), runs `FanatecUpdater` over the real SDK, and logs every report; the port's reports must match byte for byte.
  Only what Windows' HID stack and the wheel do with them stays unproven (no Fanatec wheel here).
- **(c) Linux:** which of `hid-fanatecff`'s files (LED-class rev lights, the display) exist, driven from the same
  `Cmd`s; else listed in `platform_differences.md`. Needs the driver's source or README (not on this PC).
- **(d) The game:** make the updater at the session's start for the player's car (`IsConnected` decides whether it
  stays), `update(frame dt)` every frame from `CarPhysicsState` (`engine_rpm`, `gear`, `speed`, `limiter_rpm`) and the
  car's `max_gear`, the destructor at the end; the first use of each unproven piece writes its one log line.

## 23. Task P3e: macOS (M1 and X1), on Super's Intel MacBook Pro

### 23.1 Where it runs (Part 0)

Super's MacBook Pro 16" 2019 under macOS (the Windows PC's own machine, Boot Camp): i9-9980HK, 32 GB, an AMD
Radeon Pro 5500M (4 GB) and an Intel UHD 630, both **Metal 3**; the built-in Retina screen (3072 x 1920, shown as
1792 x 1120 points, 2 pixels a point) and an external 1920 x 1080 one at 120 Hz (the main screen, 1 pixel a point).
**macOS 26.6.2** (25G83), the Command Line Tools (`/Library/Developer/CommandLineTools`, no Xcode.app: enough for
SDL3's CMake build and the frameworks), rustc 1.97.0, CMake 4.5.1. The clone is `~/Desktop/project4/rustyAC`
(branch `macos`), scratch `re/scratch/taskP3e/`. FMOD Engine 2.03.15 for macOS: `ignored/fmod/fmodstudioapi20315mac/`
(universal `libfmod.dylib`, `libfmodstudio.dylib`, macOS 10.13 and up).

**AC's folder on the Windows partition cannot be read here.** The partition mounts read only (macOS 26's own NTFS
driver), but Windows has compressed the install (CompactOS / WOF: **16,281 of its 41,353 files**, 17.8 GB as
stored, every large `.kn5` among them). macOS shows such a file at its full size with only zeros in it, the data
sitting in a `WofCompressedData` stream it cannot unpack (`ls -l@`). The kept recordings (`re/gold`) and
`Documents\Assetto Corsa` are not compressed. Part 1 therefore drives from P3c's tester's pack
(`re/scratch/taskP3/tp/rustyAC-test-pack.zip` on the Windows partition: Kunos' `bmw_m3_e30` at `ks_laguna_seca`),
read in place as the launcher names a chosen zip (`RUSTYAC_GAME_FILES`). **Super's answer:** the install is
uncompressed on Windows (`compact /u /s /a /i /q` in AC's folder, about 15 GB more on C:) before Part 3.

### 23.2 Part 1: the game on Intel macOS (built, committed)

- **One condition for the native SDL build:** `rustyac-game`'s `build.rs` sets `sdl_native` for Linux or macOS
  with the `wgpu` feature; the 40 `all(target_os = "linux", feature = "wgpu")` sites became it (the window, the
  loop, the timer, the devices, the physics thread, the shared memory, the renderer's surface). Kept Linux only:
  `linux_input_check` (uinput), the evdev axis codes, lg4ff's sysfs rev lights and the write-access hint, the
  HIDAPI-lg4ff hint, `/dev/shm`, Proton's and Flatpak's Steam folders. `[CONTROLLERS]` is kept on both. Not `unix`
  (it takes in the BSDs and WASI). Linux's lines are unchanged.
- **SDL3 3.4.20 built from source and linked statically** on macOS too (Cocoa); **wgpu 30 on Metal**
  (`Backends::METAL`, also for kgl's own device off screen). `adapter_info` (a new `rustyac-render` example) lists
  both GPUs with every feature kgl asks for: BC textures, filterable and blendable 32-bit floats, line polygons
  (`re/scratch/taskP3e/adapter_info.txt`: 96 sampled textures and 16 samplers a stage, 8 bind groups, 16384 2D). The
  surface is `Bgra8Unorm`, opaque.
- **Retina:** the window asks for the screen's pixels (`high_pixel_density`); SDL's points become pixels
  (`DENSITY`) for the window's place and size, the mouse and the cursor warps; `video.ini`'s size is pixels, so on
  a Retina screen the window is half as many points. Moved to a screen of another density, a window keeps AC's
  pixel size (else its picture doubled while AC's GUI kept its size: the mouse and the GUI disagreed and the app bar
  flickered, found by Super). Full screen uses the screen's own pixels.
- **FMOD 2.03:** `libfmod.dylib` / `libfmodstudio.dylib` from the app's `Contents/Frameworks`, else beside the
  program, else the loader's paths. Firelight's dylibs are Developer ID signed but **not notarised**, and the .dmg
  left Safari's quarantine on them: the first `dlopen` waited on macOS's "not opened" prompt (the first release
  drive "hung" there), and each library must be allowed once (Privacy & Security). The proofs use unquarantined
  copies in `target/`; the app (Part 4) must cover them with its own signature.
- **Shared memory:** `shm_open("/acpmf_physics")` etc. with the same layouts; names under 31 characters; the size
  set once; the names removed at the drive's end (`shm_unlink`); the other-writer check through
  `proc_listallpids` / `proc_name` (no `/proc`).
- **No App Nap while driving:** an `NSProcessInfo` activity (user-initiated, latency-critical) for the window's
  life, through `objc2` (`app_nap.rs`); the timer is Linux's sleep-then-spin.
- **Finding AC:** `AC_ROOT`, the remembered choice, then a Windows Steam in a CrossOver or Whisky bottle, then the
  chooser. The bottles' places come from the projects' own docs (read 2026-12-06): CodeWeavers' "Advanced CrossOver
  Mac Configuration" (`~/Library/Application Support/CrossOver/Bottles`, published bottles in `/Library/Application
  Support/CrossOver/Bottles`), Whisky's "What's Where?" (`~/Library/Containers/com.isaacmarovitz.Whisky/Bottles`).
  A bottle's `libraryfolders.vdf` holds Windows paths: read through the bottle's `dosdevices/<letter>:` links
  (`install::wine_path`). Documents: the bottle's `drive_c/users/*/Documents/Assetto Corsa` when there, else
  `~/Documents/Assetto Corsa`. Letter case: `vfs::on_disk` as on Linux.
- **A hidden window's frames:** with the window behind others Metal answers "occluded" and the frame is skipped;
  kgl's end-of-frame submit was skipped with it, so every frame's passes piled into one encoder, and the first frame
  shown again committed more than **4096 Metal command buffers** at once, which wgpu counts as a lost device (a black
  window, then "the window gave no picture to draw into"). Found by Super (steps 2 and 4), reproduced by script
  (`front.sh`: the window brought to the front), fixed on macOS: a skipped frame still submits. wgpu's own warnings
  now reach the log on macOS, and a refused frame is said and retried. **Linux skipped the same way** (its surface
  answers occluded or timeout for a hidden Wayland window; Vulkan has no limit, so memory would only grow): the
  Windows follow-up made the fix for every SDL platform. Not reproduced in WSLg: a minimised X11 window there never
  answers occluded (the game's memory flat with and without the fix), and no script could minimise the Wayland
  one (`re/scratch/taskP3eW/hide.sh`).
- **Keyboard: Cmd is not Ctrl.** Keys by SDL's scancodes as on Linux; AC's Ctrl commands are Alt (Option) or the
  right Ctrl (the left one is AC's gear-down; MacBooks have no right Ctrl); Cmd is Windows' Win key (`0x5b`) and does
  nothing. **Option+letter gave no key at all** (Super's step 4: Option+I, the ideal line, did nothing): on the US
  layout Option+I is a dead key and, with text input on, macOS kept it for composing; SDL's `SDL_MAC_OPTION_AS_ALT`
  = both makes Option Alt (a key trace: Option+I now reaches the game, `IDEAL LINE: ON` / `OFF`; Cmd+I arrives as
  Win+I and does nothing). Cmd+Q quits as the close button does. No permission prompt appeared (keyboard, mouse, an
  Xbox pad).
- **Wheels:** Super has no wheel. SDL's joystick and haptic path builds on macOS (SDL's numbers for the axes, no
  evdev codes); the first controller other than an Xbox pad writes `unproven: wheels on macOS ...`. Needs a tester
  with a wheel (Part 5).

| Check (logs in `re/scratch/taskP3e/run/<name>/out.txt`) | Result |
|---|---|
| Off-screen frame, `--autodrive --at 15 --screenshot` (`first`) | AC's renderer on Metal, 1107 draws, 2.47 M triangles (`run/first_shot.png`) |
| Window drive, release, `--autodrive --no-focus`, 40 s (`rel3`) | physics 16,318 steps at **333.33 Hz**; **FMOD 2.03**: 2 output devices, the car's bank, 7 ambience emitters; 32.3 FPS at 1280 x 720 (waiting for the display); exit 0 |
| The pages read by a native reader (`tools/shm_reader.py`, Python's `shm_open`) during `rel3` | all three: `smVersion` 1.7, `bmw_m3_e30` / `ks_laguna_seca`, status live, packets at 333 a second; at the end `AC_OFF` in the reader's mapping and the names gone |
| `cargo test -p rustyac-game --features wgpu --lib shm window`, `-p rustyac-content install` | pass (the macOS page test, the writers by name, `wine_path`) |
| `ffb_check` on F2's three tapes (no device: the chain's arithmetic) | **3 x 68,001 calls IDENTICAL**; `--fault` DIFFERENT |
| Super by hand, step 1 (Odyssey, 1280 x 720): keyboard drive, pause, Esc menu, Resume, a replay, Exit | all as expected; 43 FPS; exit 0; no permission prompt |
| Step 3: full screen (SDL's desktop full screen, its own Space) | right; 1920 x 1080 at 44.5 FPS; an **Xbox pad** drove it (`driver: Xbox pad`); exit 0 |
| Steps 2 and 4 (Retina, Cmd vs Ctrl), first try | the 4096-command-buffer loss above; fixed, then the Retina flicker; fixed (`retina4`: 1280 x 720 pixels as 640 x 360 points on the Retina screen) |
| Step 4 again on the fixed build (`hand_4b`): Retina and back twice, Cmd+I, left Control+I, Cmd+Q | no flicker, the window kept 1280 x 720 pixels each way; Cmd+I nothing, Control+I gear down only, Cmd+Q quit, exit 0; Option+I nothing: fixed after (above) |
| Physics timing, the same autodrive, no App Nap: **battery** (`hand_5`, 60 s) / **mains** (`rel3`, 40 s) | steps start 0.127 / 0.188 ms after due on average, at most 1.87 / 7.02 ms; over 1 ms late: 1 / 10 steps; over 3 ms: 0 / 7 |
| clippy `-D warnings --all-targets` (macOS): `rustyac-game` with and without `wgpu`, `rustyac-content`, `rustyac-audio`; `rustyac-render --features backend-wgpu` lib and `adapter_info` | clean (`rustyac-render --all-targets` stops at its Windows-only test and example, as on Linux) |

### 23.3 Resume here (P3e, after session 1)

Session 1's list, kept as it was; session 2's is 23.6.

- **Session 1 (Parts 0 and 1): done**, Part 0 (23.1) and Part 1 (23.2) committed. Open from it: Option+I by hand
  on the fixed build (proved by script), whether clicks land on the buttons on the Retina screen (Super saw no
  flicker; `retina.sh`).
- **Next, session 2: Parts 2 and 3** (the launcher on WKWebView; the tests and three replays against the Windows
  dumps). Part 3 needs AC's folder uncompressed on Windows first (23.1).
- Tools (`re/scratch/taskP3e/`): `run.sh` (a run with its own cfg and Documents, the pack by
  `RUSTYAC_GAME_FILES`; `BIN=`, `ALARM=`, `SHM=`), `front.sh` (a window brought to the front by script),
  `hand.sh` / `retina.sh` / `cmd.sh` (Super's hand steps), `tools/shm_reader.py`. FMOD for the proofs: unquarantined
  copies in `target/{debug,release}/`.
- **For the Windows follow-up** (`re/scratch/taskP3e/windows_followup.md`): Linux build and tests in WSL (the shared
  cfg), clippy on Windows, `run_all.sh --quick`; `THIRD_PARTY_NOTICES.txt` again with cargo-about (two new crates:
  `objc2-core-graphics`, `objc2-io-surface`); whether Linux piles up a hidden window's frames (23.2); the wheel tape
  for `wheel_check`: kept as `re/gold/wheel/wheel.tape` (`car_oracle wheel-micro --seed 1`, 20,000 calls in 40
  settings, IDENTICAL on Windows, `--fault` DIFFERENT; `re/gold/README.md` says how to remake it).

### 23.4 Part 2: the launcher on macOS (session 2, 2026-12-15)

Session 2 began on `origin/master` 226a8cc7 (v1.1.9; `macos` fast-forwarded), AC's folder uncompressed on Windows and
read in place as `AC_ROOT`. Built and tested once before any change: all passed (the counts of 23.5).

- **The window: plain AppKit through `objc2`, not `tao`.** wry already brings `objc2-app-kit` and `objc2-web-kit`; the
  launcher needs one window, a menu, alerts, an open panel and the main thread's queue (GCD, `dispatch2`, also already
  in the lock): no new crate. `tao` would have added itself, `muda` (menus) and `rfd` (dialogs). `shell_mac.rs`; the
  bridge's Host in `sys_mac.rs` (the screens from `NSScreen`, points for the primary size and pixels for the modes;
  the local time from `localtime_r`; month names from the user's locale). What WebKitGTK's shell and this one do the
  same way (the options, the theme's address, the page's start scripts, the bridge's server on 127.0.0.1, the
  chooser's page) moved to `shell_web.rs`, used by both; `shell_gtk.rs` kept its GTK code and lost only the moved
  parts (not built here: the Windows follow-up builds it in WSL).
- **macOS manners:** an app menu (Quit, Cmd-Q, which ends the launcher as closing does), Edit (copy and paste in the
  theme's boxes), Window (Minimize, Close: Cmd-W). The window maximised (the screen less its menu bar and Dock) as
  `[WINDOW] fullscreen` asks. The game-files chooser as on Linux, with AppKit's open panel. Message boxes: `NSAlert`
  (Drive's refusal as a sheet on the window, the version and folder boxes modal).
- **The checks off screen** (`--offscreen`, `tools/proofs/launcher_macos.sh`, Linux's script without Xvfb): a
  borderless window off every screen, the app never active (no Dock icon). Two things were needed: WebKit counts such
  a window as hidden (no animation frames: the clicks still worked, but the theme's menus stayed at opacity 0 and the
  shots showed the background only), so the check's window turns WebKit's occlusion detection off
  (`_setWindowOcclusionDetectionEnabled:`, WKWebView's SPI; asked with `respondsToSelector` first); and the run
  reaches this computer only, by WebKit content rules (every load blocked but `ac:`, `acfile:`, `about:`, `data:`,
  `blob:` and `http://127.0.0.1`), its browser storage in memory (a new player each run).
- **Linux's WebKit workarounds tried on WKWebView** (`re/scratch/taskP3e/s2/probe/`: the theme in the launcher, a
  scratch server on 127.0.0.1 answering late), all kept:

| Question | WKWebView's answer (macOS 26.6.2) |
|---|---|
| a synchronous XHR's limit | `TimeoutError` after **10.1 s** (asked for 15 s): the synchronous port stays |
| connections a host and port | **6**: 12 requests of 3 s ended in two waves (3.1 s, 6.1 s), the server saw 6 at once: three ports stay |
| `ac://` POST bodies (`WKURLSchemeHandler`) | there: a string 11 bytes, bytes 7, a form 137 (wry reads `HTTPBody`, else the stream). Synchronous XHRs still need the server (no synchronous custom scheme) |
| page errors by beacon | yes (`page error: Error: probe throw`) |
| click sounds | WKWebView plays the WAVs through `acfile://` (ready, played, `play()` resolved); `$.playsound` held the page 41 ms and a synchronous request right after took 10 ms: never blocking (Linux's B6 stall was GStreamer's sound server) |
| video | no Ogg Theora (`canPlayType` ""): the career's `start.ogv` gives `NotSupportedError` and the page goes on; Ogg Vorbis "probably" |
| fonts | "Segoe UI" (Light) is not on macOS and the theme names no generic family: WebKit's standard font, a serif. Now Helvetica Neue's faces (`FontFace` at the page's start); San Francisco can't be named in `local()` |
| v1.1.8's `acfile://` and case-insensitive reader | taken: the theme always comes through `acfile://` and the launcher's reader. On macOS's default (case-insensitive) volumes, and on the NTFS partition here, the exact name opens first; the case fold (`vfs::on_disk`, Linux's) is reached only on a case-sensitive APFS volume, not tried (it would need a copy of the theme) |

| Check | Result |
|---|---|
| `launcher_macos.sh` on the install (`re/scratch/taskP3e/s2/suite1/`): career, champs, hotlap, options, practice, quickrace, raceweekend, special, `quickrace+slow` | **9 of 9 PASS**; practice and quickrace started the game (headless, AI driving) and it exited 0; page errors: champs.js:90 (the theme's own, as on Linux) and career's two (the Theora video above) |
| `quickrace+slow` (`RUSTYAC_TEST_SLOW_ANSWER=listspecialevents:20000`) | late, not stuck: the listings answered after 22 to 24 s, every step passed |
| Drive's checks (the shipped lists beside the program, `re/scratch/taskP3/required/` of the Windows clone) | abarth500 at magione passes (the game started); `ks_mazda_mx5_cup` with the Japanese Pack's list naming one file that isn't there: "check: this car needs the Japanese Pack DLC", no game started |
| By hand (Super, `re/scratch/taskP3e/s2/hand.sh`, its own home and player folder) | the chooser (Change… a folder, the install on BOOTCAMP, Continue: `game_files.txt` written), the theme maximised, two windowed drives started from the launcher (`bmw_z4_gt3` at magione, exit 0), the launcher back in front after each, Cmd-W closed it; Option in the game: 23.5 |
| clippy `-D warnings --all-targets --locked` (macOS): `rustyac-launcher`, `rustyac-gui`, `rustyac-game` with and without `wgpu`; `cargo test -p rustyac-launcher` | clean; 9 pass |
| rule 36: `cargo check --locked -p rustyac-web --lib --target wasm32-unknown-unknown` | passes (rustup's wasm std: the Mac has no `target/wasm-sysroot`) |

**The controls window (W6):** the page is the same as Linux's and its devices come from `rustyac --controls-devices`
(SDL3), but it was not opened in the hand run (no request in its log), and no G29 is here (Super has no wheel): its
G29 binding is **not proved** on macOS (Part 5's tester, or Super's Xbox pad by hand next session).

**Option is Alt only while no text box has the keys** (the extra item of 2026-12-06): the GUI says once a frame
whether a visible text input has the focus while the GUI is active (`Gui::text_input_has_keys`, the conditions of
`TextInput::onKeyChar`), and the SDL window sets `SDL_MAC_OPTION_AS_ALT` to `none` then, `both` otherwise (SDL reads
the hint again when it changes). By hand: the Setup app's name box took Option+E, E and Option+U, U (a setup saved as
**`téüst.ini`**), and Option+I outside the box toggled the ideal line (the game's log: `IDEAL LINE: OFF`, from the
default on).

**`--csp` on macOS:** accepted and runs: CSP mode's readers and CSP's core are Rust and switch on, but a car's CSP
configs are left out without a word (INIpp's Lua values need LuaJIT, built for x64 Windows only) and there is no
CSP DLL. Not a CSP mode to drive in; Linux takes the same path. Not changed here (`platform_differences.md`).

### 23.5 Part 3: the bits on macOS (session 2)

**The tests** (`re/scratch/taskP3e/s2/tests.sh`, `--release --locked`, `AC_ROOT` the install, `cardata/` the
Windows clone's read in place through a link (kept out of git by `.git/info/exclude`), each test's output shown so a
golden that says NOT TESTED counts as skipped, section 10.1):

| Crate | Run | Skipped | Failed |
|---|---|---|---|
| `rustyac-math` | 8 | 1 (the MSVCR120 sample: Windows only) | 0 |
| `rustyac-ode` | 29 | 0 | 0 |
| `rustyac-physics` | **195** (every golden with car data and a track) | 0 | 0 |
| `rustyac-net` | 34 | 0 | 0 |
| `rustyac-content` | 24 | 0 | 0 |
| `rustyac-gui` | 23 | 0 | 0 |
| `rustyac-audio` | 9 | 1 (the FMOD 1.08 golden: Windows only) | 0 |
| `rustyac-game --features wgpu --lib` (run once after the merge) | 84 | not counted | 0 |

**The replay check:** 6 of 6 `replay_hash` and 6 of 6 `--dump-states` identical to Windows (section 4). Rosetta 2
and Apple Silicon can't be tried on this Intel Mac: Part 5.

### 23.6 Resume here (P3e, after session 2)

- **Sessions 1 and 2 done** (Parts 0 to 3). Commits of session 2: the launcher (`db2a1419`), Option as Alt
  (`deba8742`), these docs.
- **Open from session 2:** the controls window by hand (open it from the launcher, bind the Xbox pad; the G29 has no
  tester yet); the case fold of the launcher's reader on a case-sensitive APFS volume (untried).
- **Next, session 3: Parts 4 to 6** (the universal app and its package, Gatekeeper, `release.yml`'s `macos` job; the
  Apple Silicon tester round, to nobody until Super names the tester; the docs and the Windows follow-up).
- **For the Windows follow-up** (`re/scratch/taskP3e/windows_followup.md`, session 2's part): `shell_gtk.rs` changed
  without a Linux build (its toolkit-free parts moved to `shell_web.rs`, the bridge's token now from `/dev/urandom`,
  not GLib's UUID): build and clippy `rustyac-launcher` in `rustyac-2204` and run `tools/proofs/launcher_linux.sh`
  (all eight cases and `quickrace+slow`); clippy and the tests of `rustyac-gui` and `rustyac-game` on Windows
  (`Gui::text_input_has_keys` is new, shared); `run_all.sh --quick --changed`.

### 23.7 Part 4: the universal app and its zip (session 3, 2026-12-15)

Session 3 began on `macos` at c2ec8251 (`origin/master` had not moved: 226a8cc7); built and tested once first: the
counts of 23.5, unchanged.

- **The arm64 half is cross-built on this Intel Mac** (`rustup target aarch64-apple-darwin`, the Command Line Tools'
  clang; SDL 3's CMake build per target by the `cmake` crate): the game in 3 min 04 s at the first try, the launcher
  too. No CI was needed for it. `lipo -create` joins each program (`packaging/package_macos.sh`, `X86=` / `ARM=`
  folders, default the two `--target` folders). The arm64 half cannot run here (23.8).
- **`packaging/package_macos.sh <version> <inputs> <out>`** makes `rustyAC.app`: `Contents/MacOS/rustyac-launcher`
  (the bundle's program) and `rustyac`; `Contents/Frameworks/libfmod.dylib` and `libfmodstudio.dylib`, Firelight's
  universal files unchanged (no install name needed: the game opens the core first, then Studio, whose
  `@rpath/libfmod.dylib` is then already loaded; their Developer ID signature, team FNXNE97GV7, is kept);
  `Contents/Resources`: `rustyAC.icns` (from `web/favicon.svg`, the repo's one square icon: `packaging/rustyAC.icns`,
  made with `rsvg-convert` and `iconutil`, committed as CI has no SVG renderer), `required/`, README, LICENSING,
  THIRD_PARTY_NOTICES and the licence files. `Info.plist`: `com.thesupersupersigma.rustyac` (Windows' version
  resource says CompanyName `thesupersupersigma`, ProductName `rustyAC`; Linux sets no id), the version,
  `LSMinimumSystemVersion` **10.13**, `NSHighResolutionCapable`, `LSApplicationCategoryType`
  `public.app-category.racing-games`, no camera or microphone keys. It refuses a program or dylib without both
  `x86_64` and `arm64`, signs from the inside out (`codesign --sign -`: the game with its own identifier, then the
  app), packs with `ditto -c -k --norsrc --keepParent`, reads the zip back (the staged names exactly) and checks the
  signature again after unpacking. `rustyAC-v1.1.9-macos-universal.zip` (a test with today's version, no release):
  20,537,547 bytes, `946834df...`.
- **10.13, from the parts:** wgpu 30's Metal backend ("our 10.13 minimum", `wgpu-hal/src/metal/surface.rs`), SDL 3.4
  ("deploying to macOS 10.13 and newer", its `README-macos.md`), FMOD 2.03 (its x86_64 half says 10.13, arm64 11.0),
  WebKit's `WKURLSchemeHandler` and content rules (10.13). Rust's own floor is lower (10.12 / 11.0). The launcher
  asked `NSScreen.maximumFramesPerSecond` (macOS 12) unguarded: now only where it answers (`respondsToSelector`).
  Only 26.6.2 was tried.
- **The app writes nothing into itself.** Beside the program, as on Windows and Linux, would be inside the signed
  bundle, and a downloaded app runs from a read-only copy (App Translocation) until moved. In a bundle
  (`install::app_bundle_of`), rustyAC's own folder is `~/Library/Application Support/rustyAC` (the game's `cfg` and
  the rest, the launcher's `--docs`, the player's id: `install::own_folder`), the lists are read from
  `Contents/Resources` (`shipped_folder`), a tester's pack beside the app (`program_place`). Plain builds are
  unchanged. Proved: a drive from the unpacked app (a scratch `HOME`) wrote `cfg`, `setups`, `rustyac_controls.ini`
  there and the app's signature stayed valid; FMOD 2.03 started from `Contents/Frameworks`.
- **The launcher from the app:** `launcher_macos.sh` on `rustyAC.app/Contents/MacOS` (`re/scratch/taskP3e/s3/suite_app`):
  **9 of 9 PASS** (the same page errors as 23.4), the app unchanged after; Drive's DLC check with the lists only in
  `Contents/Resources` refused the Japanese Pack car as in 23.4.
- **What the app's game draws** is what `target/release` draws: alternating 20 s windows at Magione (Lotus Elise,
  AC's default `video.ini`, 1280 x 720): 46.3 / 46.6 / 46.4 / 46.4 FPS.
- **`--csp` off x64 Windows** now says once: `CSP: Custom Shaders Patch's configs and scripts are not loaded on
  this platform (they need LuaJIT, built for x64 Windows only): CSP mode runs without them` (`sim.rs`; macOS and
  Linux; shown with `--csp`, absent without).

**Gatekeeper, tried on macOS 26.6.2** (a copy with Safari's quarantine flag on the zip, unpacked by `ditto`, which
carries the flag to every file, as Archive Utility does): `spctl --assess` "rejected", `syspolicy_check
distribution` "Adhoc Signed App" and "Notary Ticket Missing". By hand (Super, `re/scratch/taskP3e/s3/hand3.sh`):
double-click: a box ("Apple could not verify ... is free of malware", Done / Move to Bin), Done; System Settings,
Privacy & Security, Security: Open Anyway; a second box: Open Anyway and the password; the app opened (syspolicyd:
the prompt, the denial, then a pass). The flag then reads `00c3` (was `0083`: approved). No box for FMOD's dylibs
(session 1 had one for each loose library: inside the approved app they are covered). The terminal way on a second
copy (`xattr -dr com.apple.quarantine rustyAC.app`): it opened with no box. Right-click, Open was not tried: Apple took that way
out in macOS 15 (the M1 line in 8 is corrected). Also seen: an app reading `~/Desktop`,
`~/Documents` or another volume waits on macOS's privacy prompt (a launcher started by `open` with its player folder
under `~/Desktop` stood in `opendir` until stopped): `HOW_TO_RUN_MACOS.txt` says to allow it.

**By hand from the app (Super):** the chooser (the install on BOOTCAMP), the launcher, the controls window with the
**Xbox pad**: listed, bound (AC's X360 method: left stick, RT, LT) and the next drive used it (`bindings from
~/Library/Application Support/rustyAC/cfg/controls.ini`: gear up A, headlights D-pad up, the window's own layout),
sound, no FMOD box. **No wheel was tried** (none here). Super found it very laggy and saw the sun strobe in full
screen: **Low Power Mode was on for the power adapter**. Measured with it on / off: the launcher's page 30.5 / 59.7
fps (`requestAnimationFrame`, the same from Terminal: 30.4), the game 46.4 / 64.0 FPS (1280 x 720; full screen 1920 x
1080 with it on: 38.6 FPS, worst frame 559 ms). `HOW_TO_RUN_MACOS.txt` says so, `mac_check.sh` records it. **The sun
strobing is not explained** and was not looked for again (Super: skip it, watch for it).

**`release.yml`:** a `macos` job on `macos-15` (rustup if missing, both targets, the same tests as Linux's job on the
arm64 half, `package_macos.sh` with `macos-inputs.tar.gz` from the pre-release `macos-inputs`), the artifact
`macos-universal`; the release job needs `linux` and `macos` and attaches the zip and its `.sha256`; a **macOS only**
input as Linux's (docs/release.md 3b, 3c). **Not run yet** (it needs `macos-inputs`). The inputs are ready on the Mac:
`re/scratch/taskP3e/s3/macos-inputs.tar.gz` (2.2 MB: the two dylibs and `required/`, the same lists as
`linux-inputs`), and Super's command (from the repo on the Mac):

```
gh release create macos-inputs re/scratch/taskP3e/s3/macos-inputs.tar.gz --prerelease --title "Build inputs, not a release" --notes "Not a release of rustyAC: the files the release workflow's macOS job packs (FMOD Engine 2.03's two libraries under the FMOD EULA, and the required-files lists: paths and sizes, no game content), the same files every macOS zip ships."
gh workflow run release.yml --ref macos -f macos_only=true && gh run watch
```

`LICENSING.md` already named the macOS zip; it now says the dylibs sit in the app's `Contents/Frameworks`.

### 23.8 Part 5: the Apple Silicon tester round (built, sent to nobody)

- **A `.ryin` holds inputs only** (`re/scratch/taskP3e/s3/ryin_check.py`, `ryin_check.txt`, from `input_file.rs`'s
  layout): a text header of names (car, scenario, track folder), settings and the start pose (6 floats as bits), then
  40-byte records of the driver's controls. Both shipped recordings: every header line accounted for, 52,658 and 6,667
  records, every value in range (pedals 0..1, steer -1..1, gear, flags, events, device 0). No car or track data, no
  `.setup` file beside them: they ship.
- **The recordings:** the Windows clone's `t18_ks_laguna_seca__bmw_m3_e30_trk_pit` and
  `t18_ks_laguna_seca___bmw_m3_e30_trk_lap`, with the track named by its folder (`oracle_track_folder=ks_laguna_seca`,
  was the PC's path), so they find it in the pack. Their dumps here, from the pack and from the install:
  `81e4e7d6ece18992` and `324eaf5588a09958`, **the Windows dumps** (quick run of 2026-12-14; run of 2026-12-05).
- **`packaging/mac_check.sh`** (like `linux_check.sh`; macOS's bash 3.2 and no `timeout`): the computer (`sw_vers`,
  `uname -m`, the processor, memory, Rosetta 2, Low Power Mode, the GPU and displays without serials), the app's
  quarantine flag as Open Anyway left it (then removed), the replay check (each recording natively, and the Intel
  half under Rosetta 2 when it is there, against `check/expected.txt`), the launcher (`open -W` with a log), the frame
  check, 60 s of sound and frames, the devices (force feedback only with a wheel), a drive by hand, the answers, then
  `rustyac-check-<time>.zip` with the home, user and host names replaced. Its first two steps ran here from a
  quarantined unpack: both replays **IDENTICAL** (found a bash 3.2 bug first: an empty array under `set -u`).
- **`rustyAC-test-macos-r1.zip`** (`TEST_PACK=... TEST_ROUND=1 TEST_FILES=... package_macos.sh`;
  `re/scratch/taskP3e/s3/tester/`): the universal app, P3c's pack (Kunos' `bmw_m3_e30` at `ks_laguna_seca` and the
  base files, nothing else), `mac_check.sh`, `check/` (the two recordings, `expected.txt`), `HOW_TO_RUN_MACOS.txt`:
  616,659,020 bytes, `9d2b9762...`. **Sent to nobody:** Super names the tester; the message is
  `re/scratch/taskP3e/s3/tester_message.txt`. Never a CI artifact or a public link.

### 23.9 Part 6: docs

`platform_differences.md`: the macOS column says what the build does (no "planned" left): the G29 not tried, the
controls window with a pad, the career video (no Ogg Theora) and the untried case-sensitive APFS fallback as known,
multiplayer's code, what the build needs; new rows **Signing and the first start** and **rustyAC's own folder**
(Retina, App Nap, Cmd vs Ctrl, the bottles, shared memory and the WKWebView answers were there from sessions 1 and 2).
README's platform part, `docs/flags.md` (`--cfg-dir`, `--docs` in the app), `docs/release.md` 3b and 3c.

### 23.10 Resume here (P3e, after session 3)

- **Sessions 1 to 3 done** (Parts 0 to 6). Commits of session 3: `--csp`'s line (`cab0d612`), the app's own folder
  (`6dd22b83`), the packaging and `release.yml` (`17bfbb7d`), these docs.
- **Open:** the tester round (Super names an Apple Silicon tester who owns AC; Rosetta 2 comes with it); `macos-inputs`
  and a **macOS only** run of `release.yml` (the job has never run); a wheel on macOS (none tried, G29 included); the
  sun strobing in full screen (seen once with Low Power Mode on; watch for it); the case fold on a case-sensitive
  APFS volume; macOS below 26.6 (declared 10.13, not tried); multiplayer from a Mac.
- **For the Windows follow-up** (`re/scratch/taskP3e/windows_followup.md`, all three sessions' parts).
