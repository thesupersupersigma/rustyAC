# Task L1 — the leftovers before v1.0

## Resume here
- Done: (a) refused custom-filter keys, b8297a8. The frame draws without the key's effect,
  and the warning shows once a run on AC's banner (title "Post-processing filter") and in the
  log. Checked on the live exe with a custom filter that turns `[FEEDBACK] ENABLED=1` on:
  the banner shows, and the frame is pixel-identical to the default filter's apart from the
  banner rows (0..81) (`re/scratch/taskL1/shot/`, `l1_refused.jpg`).
- Done: chromatic aberration off (`[CHROMATIC_ABERRATION] ENABLED=0`) on a flat camera. The
  filter's enable is kept in `PostEffect::ca_enabled`, and the draw list without CA (VR's,
  proven in Y5d) is used when it is 0. The game: `initPostProcessing` 0x140024ca0 sets init
  flag 0x40000 only when CA is enabled; `setPostProcessing` 0x140025080 sets CA only then.
  Row `rl1_01` (test filter `rustyac_caoff`): command log and pixels IDENTICAL in all 175
  frames. Shimmer + CA off on a flat camera is not ported; it draws with CA and warns once.
- Step 1 table: written below.
- Done: the saturation key (`Sim::onKeyDown` 0x14019a940): Shift+Ctrl+numpad + / - moves
  GraphicsManager +0x11c (the lighting saturation) by 0.01 (f32), clamped to 0..2, and shows
  "Saturation: N%" (`(int)(s * 100.0f)`); nothing while the console shows. Desktop only.
  Proof: unit test `saturation_step_clamps_at_0_and_2`; the saturation itself draws as in Y7e.
- FMOD crash (rule 20): measured on the sound proof's e2e case `spa_launch cockpit`. The game
  side (acs.exe's sound code in audio_oracle) crashed in 12 of 200 runs, rustyac.exe in 1 of 400.
  Every crash happens on the main thread inside `studio_update` of frame 1408, and the call logs
  are the same as the passing runs up to there. That is very likely the update where event h68,
  started every 25 frames and last at 1383, ends by itself. The crash site is fmod64.dll +0x8fc37
  (read) or +0xf5776 (write): the deferred low-level command at 0xf5755 calls 0x8f7d0 with a
  channel group (fields +0x178/+0x17a) whose memory is already gone. It is not FMOD's stream
  thread: `FMOD_INIT_STREAM_FROM_UPDATE` still gave 9 of 200 (reverted). So the bug is inside
  FMOD 1.08.12 in the clock-less (NRT) setup the oracles use; the game's real-time output never
  showed it. The fix is in the proof: `tools/proofs/sound.sh`'s e2e part makes a crashed run
  again (three tries a side), as `audio_oracle compare` already did; the e2e cases run 20 times
  in a row: 60 of 60 IDENTICAL. Scripts:
  `re/scratch/taskL1/fmod/` (rep.sh port side, game_rep.sh game side, fmoddis.py; taskL1 is archived on the server: `taskL1.tar`, see docs/disk.md).
  **Task B5 (2026-12-11): the same bug ends `--video` runs.** A crash filter in a local build gave
  the stack: the main thread in `GameAudio::finish`, the game's event-by-event teardown
  (`CarAudio::destroy` -> `destroy_event` -> the layer's NRT `unloadSampleData`, whose
  `flushCommands` is a synchronous update that also mixes a block), fmod64.dll +0x8fc37. A 4 s Spa
  race of ten cars at 640x360 crashed so in 4 of 25 `--video` runs with sound, 0 of 25 with
  `--no-audio` (and the first run of all); every crash had that stack. The game's real-time output
  never runs this path, so players are not affected. Neither `mixerSuspend` (FMOD 1.08 still mixes
  in an NRT update) nor `flushSampleLoading` (also a mixing update) helped. Now a clock-less run
  without `--audio-log` (`--video`, `--audio-wav`) ends with `Studio::System::release` alone
  (`GameAudio::teardown`): the WAV loses the ~390 blocks the teardown used to mix after the last
  frame. The same bug can still hit inside that release (`Sound::release`): 1 of 100 runs after the change (run 60), against 4 of 25 before. So
  `tools/media/video.sh` now joins the file when rustyac.exe fails after its `video:` and
  `video sound:` lines (every frame and WAV byte is on disk then; ffmpeg reads a WAV whose header
  FMOD never finished), with a WARNING. Runs with `--audio-log` (the sound proof) keep the game's
  order and the proof's retries. Scripts: `re/scratch/taskB5/` (loop.sh, crashed logs in kept/).
- Done: the scratch archive: 16 old folders (25,843 files) went to the server with
  `re/scratch/taskL1/archive_scratch.sh` (archive_kept.sh's method), every SHA-256 matched there.
- Done: render_oracle's clippy errors: `cargo clippy --release --locked --all-targets` on it is
  clean with `-D warnings` (11 same-type casts, 2 `is_multiple_of`, 1 `ptr::eq`, the video.ini
  key names allowed on `video_ini`; arguments, types and `!(a >= b)` allowed crate-wide as in
  the ported crates). No behaviour change.
- Done: step 3. `run_all.sh --quick`: 174 of 174 cases identical in 13 areas, 0 ERROR, 0 skipped
  (`re/scratch/taskL1/checks/quick.txt`); clippy with `-D warnings` native, both wasm targets,
  the wgpu renderer and render_oracle all clean (`re/scratch/taskL1/clippy.txt`). README has the
  v1.0 known-gaps list, and its post-processing paragraph says refused keys draw without their
  effect. Released as v0.51.0.
- Table totals: 66 items; 6 fixed in L1, 33 known gaps for v1.0, 27 after v1.0. Nothing is left
  for Task L1b.
- Still refused per frame (not filter keys): glare resample sizes, a glare halving with
  several taps, the heat shimmer in VR; these still skip YEBIS for the frame.

## Table

Every "Not done", open question and leftover in `docs/port/*.md` since Task 43, plus the older
open ones still true (collected in `re/scratch/taskL1/collected.md`). Items later tasks already
did are left out. Task S2 step 0 rechecked every row against later reports and the code and
removed what was already done: the server's forced virtual mirror (47d, screens_steam.md
step 3), the server's DRS zones, `race_out.json` after the next race and the kept AI lap
(44c, content_tools.md), the photo window's END ray picker and exposure start value (44c, Y6),
the Python rows (`getCarTyreCompound` reads the car's compound, `setCameraMode` 0-7 runs the
camera at once (46b), `freeCameraSetClearColor` and Delete's blur are applied in
`render/ac.rs`), and the DOF + glare resize question (Y7c: the oracle's harness). **Hits**: whether a player meets it (yes / rare / dev-only). **Size**: small /
medium / big. **Plan**: *L1* = fixed in this task; *gap* = a v1.0 known gap (README list);
*after* = after v1.0 (Enhanced mode, CSP, custom-filter work).

### Post-processing (YEBIS)

| Item | Source | Hits | Size | Plan |
|---|---|---|---|---|
| A custom filter's refused key gave black frames | yebis.md (Y7f) | yes | small | **L1, done** (b8297a8): banner + log once, drawn without the key |
| `[CHROMATIC_ABERRATION] ENABLED=0` drew CA on | yebis.md | rare | small | **L1, done** (VR's draw list for the flat camera, row rl1_01) |
| Heat shimmer with CA off on a flat camera | L1 | rare | medium | gap (drawn with CA, warned once) |
| Per frame: glare resample sizes the port lacks (skips YEBIS that frame) | yebis.md (Y5) | rare | medium | gap |
| Per frame: glare halving with several taps | yebis.md (Y5) | rare | medium | gap |
| Per frame: heat shimmer in VR (no CA) | yebis.md (Y3e) | rare (VR) | medium | gap |
| Custom-filter keys drawn as the shipped filters: HDR=0, tone map functions 0/3-8, tone map viewport, feedback, lens distortion, AE delay, vignette FOV, colour temperature < 4000 K, vintage afterimage / anamorphic flare | yebis.md (Y7b/Y7f) | rare | big | after (custom-filter work) |
| Airy disc (b&w, sepia at very narrow FOV / huge width) | yebis.md (Y7f) | rare | big | after |
| More than 2 DOF front levels; DOF + shafts / shimmer; mask variants other than S4 | yebis.md | rare | big | after |
| Library-shape ghosts, SHAPE_GHOST_DISTORTION / SHARPENESS / CONCENTRIC=0 | yebis.md | rare | medium | after |
| BackgroundBlurFactorNormalize not drawn | yebis.md | rare | medium | after |
| Untested: glare without AE, star counts other than 1/5/6/12, QUALITY other than the rows | yebis.md | rare | small | gap (untested, not known wrong) |
| Measured shortcuts: pool f9 list, pair clear order, teardown counted not walked, shimmer copy sampler, diaphragm aperture term, frame 0 startup not compared, one more blend/A2C set | yebis.md | dev-only | medium | after |
| Open: which +0x248 target glare[1] is; s1024 frames 10-13 once; extra W×H f9 in some game runs; CA weights as immediates | yebis.md | dev-only | – | after |
| rustyac.exe draws more rand() for shimmer sets than acs.exe; no shimmer row in tools/proofs | yebis.md | dev-only | small | after |
| Numpad saturation key (Shift+Ctrl+numpad + / -) | yebis.md (Y7e) | yes | small | **L1, done** |
| Saturation in the browser page | yebis.md (Y7e) | rare | medium | gap |
| Full mode in the page has no YEBIS | web_graphics.md | yes (page) | big | gap |
| Start lights use summed frame times, not the wall clock | postfx.md | rare | small | gap |

### Game, GUI and apps

| Item | Source | Hits | Size | Plan |
|---|---|---|---|---|
| Friends Leaderboard rows made but not drawn | screens_steam.md (47e) | rare | medium | gap |
| MOTION_TRACKER=RIGHT_HAND with no right controller | screens_steam.md | rare (VR) | medium | gap |
| Headless without --drawn-frames: no achievement checks | screens_steam.md | dev-only | small | after |
| Mouse pit menu online is the OnlinePit HUD lines | leftovers_43b.md | rare | medium | gap |
| Start Benchmark (BenchmarkMode not ported) | content_tools.md (44d) | rare | medium | gap |
| Photo mode: FOV / roll before Start (END's ray picker and the exposure start value: done in 44c / Y6) | content_tools.md (44c Not done) | rare | medium | gap |
| `--screenshot` of the photo window shows FOV 0 | content_tools.md | dev-only | small | after |
| Driver model `data_<config>` save path (MODEL_CONFIG unused) | content_tools.md | dev-only | small | after |
| FormAI window, 3D splines, AUTO_FUEL_CONS, AUTO_SHIFTER copy, side spline indexes | content_tools.md | dev-only | big | after |
| AI line swap with several cars (after all cars, not inside car 0's step) | content_tools.md | rare | medium | gap |
| Camera editor doesn't read back its saved cameras.ini / dash_cam.ini; AUTOEXP quit after save | content_tools.md | dev-only | small | after |
| Console axisMode, lodDebug, editBoxes / editCMesh, observe* reloads, cockpit exposure | dev_tools.md | dev-only | medium | after |
| ACSuspension TempRun button writes nothing (write guard) | dev_tools.md | dev-only | small | after |
| Telemetry RIDE_HEIGHT_* one step late at the 2 m/s edge | dev_tools.md | rare | small | gap |
| Online: remote cars have no Car, Setup debug shows the player's car | dev_tools.md | dev-only | medium | after |
| Online tape car's delta may stay 0 in net_drive; online / replay graphics page fields not in the oracle | dev_tools.md | dev-only | small | after |
| camera_manager.ini written into rustyAC's cfg each run (open) | cameras.md | dev-only | – | after |
| Open: RACE_OVER_TIME=150 had no visible effect | content_tools.md | rare | – | gap |
| C++ plugin SDK, CSP Lua | python_apps.md | – | big | after (CSP) |

### Browser page

| Item | Source | Hits | Size | Plan |
|---|---|---|---|---|
| Page doesn't save acos.ini / gameplay.ini / exposure.ini / last.ini (GameGui::shutdown; apps' own files are saved since 47d) | screens_steam.md:116-117 | yes (page) | medium | gap |
| F5's keys-and-orbit camera (the page's keys reach the game only through the key layout) | cameras.md | rare (page) | small | gap |
| Special Events sorted by name (a browser folder handle has no dates) | content_tools.md | rare | – | gap (no dates to sort by) |
| Opponent car that won't load is fatal for a join | web_fixes.md | rare | small | gap |
| No reconnect (AC has none) | web_fixes.md | rare | – | gap (as AC) |
| AC's two DSP plug-ins, track occluders, online / replay / remote sound states, pit guns, Audio app, opponents' sfx prefetch | web_sound.md | yes (page) | big | gap |
| Event lifetimes differ FMOD 1.08 vs 2.03 | web_sound.md | rare | – | gap (FMOD's) |
| No TrueType hinting, no CJK fallback fonts, no frame counts for stats apps on wgpu | web_hud.md | rare | medium | gap |
| End-of-race teleport rule not seen live, IGNORE_RESULT_TELEPORT not read, no fade before teleport | web_keys.md | rare | small | gap |
| Full mode main-thread load ≈930 ms/s; slower machines untried | web_keys.md | yes (page) | big | gap |
| View settings outside video.ini; settings change at the next drive; Medium preset rustyAC's own | web_graphics.md | rare | small | gap |
| Launcher: benchmark notice, ?launcher=0 graphics preset, no rustyAC tab icon, raw `<l18n>` in Profile filters, Clear cache / Changelog / language unexercised | web_settings.md | rare | small | gap |
| Locked look / F7 cinematic / mouse wrap not checked in the page (headless) | cameras.md | dev-only | – | after |
| Preview pack lacks career / event pictures; TA event tier not driven in the page | game_modes.md | dev-only | small | after |
| Open: frame-rate limit wording, desktop logs no ac://eventcount, tab column at ~900 px, page leave button, Chromebook stored copy, gateway idle timeout 300 s, python.ini ACTIVE default | several | rare | – | after |

### Proofs and tooling

| Item | Source | Hits | Size | Plan |
|---|---|---|---|---|
| Flaky FMOD crash in a sound proof case (fmod64.dll, frame 1408; same rerun alone passes) | prompt, web_keys.md | dev-only | medium | **L1, done**: FMOD 1.08.12's own bug in the NRT setup (6 % game side, 0.25 % port side); the e2e proof repeats a crashed run |
| render_oracle's 41 old clippy errors | yebis.md | dev-only | small | **L1, done** (39 at -D warnings, now 0) |
| car_oracle's ~70 old lints (rustc 1.97) | screens_steam.md | dev-only | small | after |
| Old scratch folders (~11 GB) to the server | prompt | dev-only | small | **L1, done** (archive_kept.sh's method, not task46c; 25,843 files, SHA-256 checked there) |
| Six render rows lost their made-up car data; four sound drives' .ryin lost; Task 36 lobby recording; Task 37c Race Weekend tape | proofs.md | dev-only | medium | after |
| re/gold/fresh/rec grows ~12 GB per car_oracle source change | proofs.md | dev-only | medium | after |
| Fifth lane, D: drive, keeping the game side of compares | proofs.md | dev-only | – | after |
| dumps.sh leaves out conditions_spa_setup_launch; drift drive headless at an uneven frame rate | game_modes.md | dev-only | small | after |
