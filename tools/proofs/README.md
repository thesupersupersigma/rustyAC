# Proofs

Every proof the reports claim reruns from here, one area at a time or all at once:

    bash tools/proofs/run_all.sh --quick            # every area on a small sample (tools/proofs/quick/), 47 min to 1h23m
    bash tools/proofs/run_all.sh --quick --changed  # that sample of only the areas the files changed since the last passed run ask for
    bash tools/proofs/run_all.sh --quick --changed v1.1.8  # the same since a tag or commit
    bash tools/proofs/run_all.sh --changed v0.38.4  # the areas the files changed since a tag ask for, every case
    bash tools/proofs/run_all.sh [--full]           # every area, every case, against the game's kept results (milestones), 7 h or more
    bash tools/proofs/run_all.sh --rerecord         # the same, and the game's results made again and held against the kept ones
    bash tools/proofs/run_all.sh gui net            # only these areas (with any of the above)
    bash tools/proofs/run_all.sh --quick --farm     # the @farm areas shared with the proof farm's VM, the rest here
    bash tools/proofs/render.sh                     # one area by itself (prints PROOF <area> cases= identical= different= errors= skipped= expected=)

Each task runs `--quick --changed`; `--full` is for milestones.
A quick run's areas this week (Tasks B1 to C5l Resume 20, 2026-12-06 to 08), each in its lane: csp 18-33 min,
browser 14-44, ai_page 26-31, fresh 18-35, gui 15-22, net 7-13, render 6-13, shaders 1-11, dumps 2-16,
replays 4-8, physics 1-6, launcher 1-7, sound 0-6, python under 1; the slowest lane sets the wall clock.
Since Q1 Resume 1 (2026-12-09) two areas' quick samples are smaller; these cases run in the full run only:
- ai_page: the drift and drag pairs (native `race_proof` and the page), Time Attack's pair stays
  (`quick/ai_page.txt`); 22 min (its cases added up to 29 min before, 22.5 after);
- browser: "Full mode at render scale 50 %", "a drive on a track added over the install" and
  "docs/flags.md, web_pack's options"; 20 min with the last one, 18 without (its cases added up to
  22.6 min before).

Since Task Q4's Part 3 (2026-12-17) the csp quick samples are 44 of its 98 cases (their times added up to 41 min,
now 18; two lanes share them). **What a quick run no longer sees** unless the files named changed (`quick/csp.txt`;
the full list runs every case):

| cases (quick/csp.txt) | time | back when these changed | not seen otherwise |
|---|---|---|---|
| `words` and `car` of 8 BDC cars (ae86, altezza, aristo, e36, miata, r32, rx7, s13); S14 and 350Z always run | 16 cases, 2.8 min | CSP's code | a difference only one of those eight cars' data reaches |
| `generic ports`, `kinds`, `noblanket`, `join tyre step` | 4.7 min | CSP's code (the join: its own list) | the tyre ports in process (they run no shared code) |
| `lua`, `lua env`, the three `script` cases | 1.3 min | CSP's code | LuaJIT's bits and the car scripts |
| the eleven `row` cases pinned at step 0 (RSS 3, 8 BDC cars as above, tc_thermal, tc_all) | about 5 min | CSP's code | their pinned first difference moving; the F2004, tc_inertia, BDC S14 and 350Z rows always run |
| `air` on Black Cat County and Zandvoort (Spa and `still` always run) | 2.5 min | CSP's code | the air table's highest and lowest track |
| `ode` on RSS 3, `island`, `world` and `collision` with one car (three cars always run) | 2.2 min | CSP's code | the second car's solver inputs, the one-car world |
| `layouts`, the six `wav` cases | 5.7 min | CSP's code or `track/`, `track_survey` | a CSP-only layout's loader, WAV_PITCH |
| `configs`, `inipp` | 2.6 min | `csp/config.rs`, `csp/inipp*`, `std_regex.rs`, `inipp_flat`, `rustyac-lua`, the oracle's `inipp.rs`, `csp_*.py` | an installed config flattening differently after another change |

"CSP's code": `crates/rustyac-physics/src/csp/*` and `csp.rs`, `crates/rustyac-ode/*`, `crates/rustyac-math/*`,
`crates/rustyac-lua/*`, `tools/csp_oracle/*`, `tools/proofs/csp.sh`. So a change to the shared physics outside
those (a Vanilla tyre, the drivetrain, `rustyac-game`) is checked under CSP on 7 cars' `words` and `car`, the
F2004's rows, cores, worlds and collisions, `refused`, `strut` and `smoke`, and no longer on the rest.
fresh: `multi rc_jump` (four cars, 56 s) left the quick list; `ffb` and `multi ai_pass_front` stay.

Since Task Q5 (2026-12-18) the browser area's quick samples are, after a change to physics code only, its 7 cases
that compare bits or lists (the six drives desktop against wasm, `docs/flags.md`'s parameters): about 1 min and the
wasm build (2m19 to 4m29), where its 22 cases took 14 to 53 min. ai_page compares physics bits in every case and
keeps them all; its mode drives run from its start and the Quick Race's page beside the mode's (17 min to 12 with
nothing to compile). Measured: the two areas alone 31 min to 16; the nine areas of a physics change with
`curve.rs` touched 50 to 78 min before, 41 min after, of which ai_page 27m39: 20 of those minutes it waits for
cargo and builds (the page for wasm32 alone 10m52 with the two jobs a lane's build gets), and fresh takes 27 min
beside six other lanes. The builds, not the cases, are what is left. The page's
cases come back all together (`quick/browser.txt`, one line; they share the page's build and its servers):

| cases (quick/browser.txt) | time | back when these changed | not seen otherwise |
|---|---|---|---|
| `theme lists the on-demand server`, the two `?join` cases | 0.8 min, and the page's build (3 min, 8 after a physics change) | the page's code | the theme's server list and `?join` in the page |
| `Full mode's fallback banner (montreal)`, `Full mode's render scale 100 % to 50 % mid-drive` | 1.7 min | the page's code | Full mode starting, its banner, the picture after a scale change |
| the `Esc round trips` run (4 cases: the trips, sound's bank files, the GPU process, the reloads) | 3.9 min | the page's code | the way back to the launcher and into a second drive, FMOD's late mix, memory growing a trip |
| the five import cases (`partial imports`, `the theme lists the imports`, a drive from a zip, the DLC car, the file list) | 1.7 min | the page's code | imports over the pack and a drive in an imported car |
| `Full mode on the traffic server through the gateway` | 1.9 min | the page's code | the page online among AssettoServer's traffic |

"The page's code": `web/*`, `crates/rustyac-web`, `-render`, `-dxbc`, `-gui`, `-audio`, `-net`, `-gateway`, `-launcher`,
`-game` and `-content`, `server/*`, `tools/web_pack/*`, `browser.sh` with its page scripts and `lib.sh`, the root
`Cargo.toml` and `Cargo.lock`. So a change to `rustyac-physics`, `-ode` or `-math` alone is checked in the page by
ai_page's two replays (the Quick Race and Time Attack, `race_out.json` byte for byte) and under wasm by the six
drives, and no longer by a drive the page starts itself: a physics change that only breaks the page's start-up,
loading or drawing (a panic in a path no tape reaches, a slower step that drops frames) shows in the next run
with a page change, or the full list. **A plain `--quick` (no `--changed`) never runs the page's cases**:
`bash tools/proofs/run_all.sh browser` does (the full list, 3 more cases).

A quick list's line `<key> if changed: <glob> ...` (`quick/browser.txt`) names a case left out of the
quick samples that a `--quick --changed` run brings back when one of those files changed;
`run_all.sh` and its `--dry-run` say so (`browser: "docs/flags.md, web_pack's options" back in the
quick samples (docs/flags.md changed)`), and vanished.sh does not count it as vanished when it doesn't run.

`--quick --changed [<ref>]` takes the files changed since `<ref>` (committed, uncommitted and new
files not ignored), the areas `areas.map` gives them, and runs those areas' quick samples. Without
`<ref>` it asks, area by area, which commits no passed run covers. Every run that exits 0 (any mode,
named areas or not, but not one cut to some cases by `GUI_ONLY`, `FRESH_PARTS` and the like) adds a line to
`rustyac-proofs/passed` in the git store both checkouts share (`git rev-parse --git-common-dir`): the
commit it started from, the areas it ran, the files uncommitted then. Such a run covers its commit and
every ancestor, for the areas it ran only. A merge of a branch whose tip passed adds only what the merge
itself changed (a conflict's resolution, `git log --diff-merges=remerge`); a commit that passed with fewer
areas than the map now asks for its files still counts for the rest; the files uncommitted at the covering
run are asked for again. An area no record covers runs (no record at all: every area). The dry run prints,
per group of areas with the same covering runs, the runs and each file's areas. Two changes that each
passed can still break together once merged: that is what the full run and the release gate are for.
The table's "left out" row names the areas the change did not ask for.
`vanished.sh` writes each case it reports (from a clean tree) to `rustyac-proofs/vanished` in the same
store, and the other checkout does not report it again once it has that commit.
A crash, out of memory or error exit is ERROR, not DIFFERENT: run_all.sh runs each ERROR case again
alone at the end, and with less than 12 GB free it runs half the lanes (lib.sh's `room` holds a heavy
case until 6 GB are free). A case the game cannot run on purpose is listed in `expected_skips.txt`
with its reason and counted as an expected skip, not red; any other skip is red.

Which runs go beside which on this PC, whatever the checkout (`lock.sh`, its self-check `lock_test.sh`):

| kind | what | beside it |
|---|---|---|
| heavy | `run_all.sh` in any mode, an area's script, the render oracle (two at once make the game's side flaky), anything over 2 min or with many lanes | no other heavy run; up to two short ones |
| short | one oracle or tool run of one lane that ends within 2 min (a `csp_oracle` break kind, a join, one case by hand) | one other short run and one heavy one, with 10 GB of memory free (alone: always) |
| quiet | the quiet list below | nothing |

How a script asks:

    . tools/proofs/lock.sh; proof_lock "$PWD" "what it runs" short      # or heavy (the default), quiet
    bash tools/proofs/lock.sh short "what it runs" <command...>         # the same around one command
    PROOF_SHORT=1 PROOF_QUICK=1 PROOF_QUICK_RE=<file with the case's key> bash tools/proofs/csp.sh  # one case (output: target/proofs/short<slot>)
    proof_quiet_on; <the case>; proof_quiet_off                         # a quiet case inside an area's script

A script that makes many short runs takes the lock for each, never once around all. A short run never builds
in a checkout whose heavy run is on (that run would test the new program): build before, or wait; the
`PROOF_SHORT=1` form builds, so it waits by itself. Over its 2 min a short run is not ended: it keeps its slot and the others
wait for it as for any run, and it says at its end that it was one for the heavy lock.

A waiting run prints `<hh:mm> waiting <n> min for the <kind> proof run in <path> (<what>, PID <shell>, started
<time>)` once a minute, and of a short run over its limit the programs it runs with their PIDs and whether they used
CPU time since the last look. A lock is taken over, and the log says so, only when its shell and its programs are
gone. No run ends another's process: the agent that waits for one that looks hung sends Super those two lines and
asks whether to end that PID.
The locks are folders in `%USERPROFILE%\.rustyac`: `proof.lock` (heavy, quiet), `proof.lock.short.1` and `.2`.

**The quiet list** (a result that depends on time, so on how busy the PC is):

| case | why |
|---|---|
| `launcher_linux.sh`, every case | the launcher's own waits of 10 and 30 s, on WSL's slower disk (Task B6). From Git Bash through `lock.sh quiet` (its header has the line); in WSL it refuses to start without. It runs with no sound server (`PULSE_SERVER=unix:/nonexistent`: WSLg's left the page frozen, B6), so **the launcher's sound on Linux is not tested in WSL**; it gets a real test when a machine boots Linux |
| browser: `Full mode at render scale 50 %`, `Full mode's render scale 100 % to 50 % mid-drive` | the picture is checked 3 s by the clock after the change (Task K1: the game's red arrow stays longer the slower the PC) |
| browser: the `Esc round trips` run (its 4 cases) | limits of 60 to 120 s a step, fixed waits of 2 to 6 s before each key and click |
| every ERROR case `run_all.sh` runs again alone at its end | FMOD 1.08's crash comes more often on a busy PC (docs/proof_farm.md), so "alone" has to be true |

The two browser rows keep short runs out while they run (about 6 min); their own run's other lanes go on as before.
Not on it: physics, fresh, csp, render, python, replays, shaders, dumps, yebis_sweep, net and launcher compare bits,
call logs or files on a clock of their own: load makes them slower, not different (csp's limits are 1200 s of a run's own CPU time, 300 s without any, and 1800 s of the clock,
`csp_limited.sh`, since 300 s of the clock ended a 105 s case beside six lanes; the
longest takes about 105; launcher's controls window 300 s, about 10). gui has the same compare and a second try for a
log that differed under load (`gui.sh`). sound compares call logs, its crashes are run again. ai_page and the other
browser cases wait for a state, not a time, and the frame rate they print is in no verdict. csp's `smoke` and ai_page's modes
drive by the real clock, so the drive's length differs in every run, busy PC or not; what is compared is that drive's
own replays. Measured (Task Q2, 2026-12-14): the csp quick list alone and beside 389 short `csp_oracle` runs, 83 of
83 identical both times, the same lines but for `smoke`'s length.
`tools/proof_tui` shows who has the lock in its last line.

**The kept history** (Task Q4): `rustyac-proofs/history.tsv` in the git store both checkouts share, one line a
`run_all.sh` run (date, checkout, mode, areas, cases, seconds of the builds and of each area, wall clock, seconds it
waited for the lock, passed or failed) and one line a wait of 5 s or more for the lock (`lock <kind>`, what waited, the seconds; a
run's own wait is in its line as well). `column -ts $'\t' "$(git rev-parse --git-common-dir)/rustyac-proofs/history.tsv"`.

`--dry-run` only says which areas would run (and, with `--changed`, why: each changed file and
the rule of `areas.map` it matched; a file no rule matches runs every area; a `Cargo.toml` or
`Cargo.lock` whose only change is rustyAC's own version asks for nothing; any other `Cargo.lock`
change asks for the areas of the crates it reaches, `lock_crates.py`, or every area when it
can't tell; a `.rs` file whose only change is `mod x;` lines asks for nothing, the module's own file
does; `expected_skips.txt` and `retired.txt` ask for the areas their changed lines name). `bash tools/proofs/areas_test.sh` checks the rules on made-up lists of files.

No proof reads or writes a player's folders (Task 46c): every rustyac.exe run goes through lib.sh's
`rustyac <exe> <args>` (fresh `--cfg-dir` and `--documents` under `$out/own/`), files a player keeps
come from `re/gold/docs/`, rustyac.exe refuses to start under lib.sh's `RUSTYAC_PROOF_RUN=1` without
both options, and an area whose run changed `target/release/cfg` (or the rest beside the exe) is
DIFFERENT. docs/port/proofs.md lists the files.

The game's recordings that `fresh` compares against are made once and kept (xz) in
`re/gold/fresh/rec/<name>/<key>/` (the key covers the oracle's arguments, the files they name, the
source of `tools/car_oracle`, and of the install `acs.exe`'s bytes and the name, size and time of every
file of `system/` and of the cars and tracks (`content/`, `cardata/`) whose names are in the arguments or the
oracle's source, lib.sh's `reads`; a change to any of them records again. Until Task Q4 (2026-12-17) every car
and track counted: each mod or skin Super installed recorded all of it again, 11 runs of 11 in ten days, each
time the same bytes).
`--quick`, `--changed` and `--full` compare against those; `--rerecord` records every one again and
counts it DIFFERENT if its bytes are not the kept ones,
apart from the game's heap address (the `bounce_vel` the game never writes into its mesh contact
joints: the header lines `mesh_bounce_vel` / `mesh_geom_high`, and in a several-car recording the
words `world.contactHash` / `world.meshBounceVel` of a step where that word is each run's own
address; `same_rec.py`) and the port's own `*.result.txt` (nothing kept is ever replaced; below 18 GB of free disk, `PROOF_KEEP_MIN_GB`, nothing new is
kept and those cases are recorded on the spot as before). The port's crates are not in the key: a
port change can only turn a kept result's case DIFFERENT, never hide one. `dumps` builds the last
release's rustyac.exe once per tag into `target/proofs/old_exe/<tag>/` and keeps its dump of each
drive in `re/gold/dumps/` (keyed on that exe's bytes, the drive and the install in the same way; `--rerecord`
dumps again and holds it against the kept one).

Kept results whose key today's sources no longer make (an older car oracle, an older install) are
never compared again. `archive_kept.sh` lists them with their size (it asks `fresh.sh` for today's
keys with `PROOF_LIST_KEYS`, nothing is built or run); `archive_kept.sh --move` sends them to the
server (`ARCHIVE_DEST`, default `thesupersupersigma@10.0.0.140:/storage/rustyac-archive/kept/`, a
folder per day; tar over ssh), checks every file's SHA-256 on both sides and only then removes them
here. Today's keys stay, so `fresh` records nothing again after a move.

Every program more than one lane runs (car_oracle, chassis_compare, the render oracle, rustyac.exe,
replay_hash, track_survey, rustyac-launcher) is built once before any area starts, with 8 jobs (4 while
`../rustyAC-web` exists), so no area relinks an exe another lane is running; what one lane alone runs its area
builds. Then seven lanes run side by side, the areas of a lane one after the other:
`render gui python yebis_sweep` (the render oracle), `fresh`, `csp.1` and `csp.2` (two halves of its cases), `physics dumps shaders sound replays
launcher`, `net` (Task Q5: 7 to 24 min by itself, its two builds wait for cargo) and `browser ai_page` (never loads the game's code; one after the
other, so the page is built once for both, lib.sh's `page_build`, and ai_page's browsers never draw beside browser's quiet cases;
ai_page runs two browsers at once, the Quick Race's page beside each mode's); of the jobs the one build cargo allows at a time in `target/` gets
half, a tool's own a quarter. An example runs as its own program (lib.sh's `example`): `cargo run` waits for every build in `target/`. `fresh`'s drives that run
by the clock (`drive ta`, 200 s, `drag`, `drift`) go in the background from its start. Each area writes `times.tsv`
(seconds per case). A case that
cannot run is never dropped: the area counts it as skipped with its reason, and the run prints
every skipped case after the table (in red when there is one) and in `target/proofs/skipped.txt`.
A case the last run of the same mode had and this one has not is printed as vanished (red, and in
`target/proofs/vanished.txt`; each area's list is kept in `target/proofs/cases/<mode>/`); a case
retired on purpose goes in `tools/proofs/retired.txt` with its reason. Only cases the run was asked for
count (`vanished.sh`, its self-check `vanished_test.sh`): its own areas, and of an area cut by
`GUI_ONLY`, `RENDER_ONLY` or `SWEEP_ONLY` the matching ones; with any other cut nothing is compared.

What a run needs: this repository, the Assetto Corsa install (read only; `AC_ROOT` if it is not the
Steam default), the ignored `oracle/` folder (the saved game recordings of Tasks 9 to 34) and the
ignored `re/gold/` folder (what was re-made in Task 38c, see `re/gold/README.md`). Nothing in
`re/scratch/` is read. Output goes to `target/proofs/<area>/` (`PROOF_OUT` to move it); each area
deletes its own output before it starts. One render-oracle area at a time: two render compares at
once make the render oracle's game side flaky (the render oracle and the car oracle side by side
are fine: Task P1's full runs).

| Area | Script | What is compared | Inputs |
|---|---|---|---|
| physics | `physics.sh` | the saved one-car recordings (`chassis_compare run --dir oracle/car*`) and several-car recordings (`car_oracle multi-check` at 0, 1, 8 threads) | `oracle/` |
| fresh | `fresh.sh` | the game's recordings (kept, or made when their key is new) against the port: the F2004's scenarios, conditions, 4WD, KERS/ERS, suspensions, contacts, the road under the wheels on every track, the referee's micro drives, the automatic clutch aid online and after Ctrl+C, race.ini, the several-car runs of `multi_fresh.txt` | AC, `re/gold/fresh/` |
| csp | `csp.sh` | Custom Shaders Patch mode (Task C3): the game's car with CSP 0.3.2 live and without (`tools/csp_oracle`), word by word, for the 14 cars CSP makes loadable and 3 plain cars; the same cars' Car::Car against the port; which installed cars are refused with and without `--csp`; the six `*_fa_2026` layouts and their `WAV_PITCH=extended-N`; every CSP `.ini` flattened by CSP's INIpp without Lua against the port (Task C6a-2a) | AC, `re/csp/fakeac`, `cardata/`, `oracle/csp_tapes` (Montreal join tapes) |
| sound | `sound.sh` | the audio oracle's 18 tapes (game's FMOD calls against the port's), the DSP check, three drives end to end | `oracle/audio*`, `oracle/game` |
| render | `render.sh` | the 239 frames and sequences of `render_list.txt` (Task 20 on), call log and pixels; `drawn timeattack` (B1, full runs only): Time Attack started from the launcher's window, that session (`TYPE=5`, the car where the run drew it) drawn by the game and the port, call log and pixels; as extras the run's picture and the same with a filter that is not there must not be black (`black_check.py`, on the graphics card) | `oracle/audio`, `oracle/render_tapes` |
| gui | `gui.sh` | the 122 GUI sequences of `gui_list.txt` (Tasks 29 to 34) | `cardata/`, `oracle/t32` |
| python | `python.sh` | AC's Python apps (Task 42): `py_quick`, `py_apps`, the game's PythonInterface and rustyac-python on the same apps | `oracle/t32`, the player's `system/x64/python33.dll` |
| replays | `replays.sh` | the replay, ghost and telemetry sessions of `replay_list.txt`, a player's replays (the kept copy re/gold/docs), rustyac.exe's replay at 0, 1, 8 workers | AC, re/gold/docs |
| net | `net.sh` | the 20 multiplayer goldens, four ways (`tools/net_gold/check.sh`) | `re/gold/net/` |
| browser | `browser.sh` | every drive of `oracle/game` desktop against wasm32-wasip1 (`replay_hash`); `BROWSER_DIGEST=1` adds `math_proof digest` | `oracle/game`, wasmtime |
| ai_page | `ai_page.sh` | Task 37c's Quick Race: desktop replay, native `race_proof`, the page in headless Chrome | `re/gold/ai_page/`, `re/gold/web/pack/` |
| shaders | `shaders.sh` | `dxbc_reflect`, `shader_table`, `shader_proof` on SwiftShader and WARP against Task 38b's tables | `re/gold/shaders/` |
| launcher | `launcher.sh` | the 12 request lists of `re/gold/launcher` (8 recorded from the click scripts of `launcher/` by `launcher_record.sh`, 4 written by hand), the game's own handlers (`tools/launcher_oracle`) against the port, answers and the player folder left behind; AC's controls window off the screen with stand-in devices against the port's, 5 scripts of `launcher/controls/` | `re/gold/launcher/`, the .NET SDK |
| dumps | `dumps.sh` | every drive's state dump, the last release's rustyac.exe (kept dumps) against this one | `oracle/game`, `re/gold/dumps/` |
| yebis_sweep | `yebis_sweep.sh` | `--full` only (or named): the 528 YEBIS settings cases of `yebis_sweep.py` (every PP quality × glare × DOF × light shafts, pairwise extras, every shipped filter), call log and pixels, ≈ 1h30m (Task Y7d, joined in Y7e) | `oracle/audio` |

Not an area (no same-or-different verdict, a GPU and SwiftShader differ by rounding):
`render_wgpu.sh` (Task 38h) draws the cases of `render_list.txt` once more with the port on kgl's
wgpu backend and gives, per case, the kgl call log against the Direct3D 11 port's (must be
identical) and PSNR / largest difference against the game's WARP pixels, with side-by-side
pictures. `ADAPTERS`, `SWIFTSHADER`, `SEQ_EVERY` and `ONLY` are in its header.

Not areas either, the launcher's other systems (each runs the click scripts of `launcher/` as a new player and
passes a case when no step failed and no theme file was missing): `launcher_linux.sh` (Task B2) runs in WSL's
`rustyac-2204` on WebKitGTK (quiet list above); `launcher_macos.sh` (Task P3e) is its macOS half on WKWebView,
off screen, and **runs only on a Mac** (`run_all.sh` never calls it; its header has the program folder it needs).

The lists say for each line where it came from; where a lost script's exact values (a tape frame,
a `--set` frame) could not be read back from the reports they were chosen anew, so call counts can
differ from a report's numbers while the proof (game = port) is the same. `docs/port/proofs.md`
has the table of every scratch path the reports named and what replaces it.

## Prebuilt programs and the proof farm (Task F2)

`bash tools/proofs/prebuild.sh` builds every program the areas run except browser's and ai_page's,
with the areas' own commands, and writes `target/prebuilt/` (a `sha256sum -c` manifest, the git
lines `salt_of` reads, the test programs, the dumps area's release tag). A run with
`RUSTYAC_PREBUILT=1` then needs no cargo, dotnet or git: `prebuilt/env.sh` puts the stand-ins of
`prebuilt/` first on PATH (`cargo build` does nothing, `cargo run --bin|--example` and `cargo test
--test` run the built programs, anything else stops with "not prebuilt") and stops the run when a
file is not the manifest's. Not prebuilt: browser (`web_pack`'s unit test, the wasm builds) and
ai_page (they stay on the PC); the dumps area's old release is built once per tag (`old_exe.sh`).
`FARM_SHARE=//<vm>/rustyac-farm bash tools/proofs/farm_sync.sh [part ...]` sends a part's files to
the farm with robocopy, only what changed. `run_all.sh --farm` (with `--quick` or `--full`) does
both itself, then splits the farm's areas into shards on one queue (longest first, from the last
run's case times) that the VM's eight lanes and the PC's free lanes both take from (`farm.sh`,
`farm_run.sh`, Task F4), while the PC-only areas (browser, ai_page, shaders, csp) run here;
it needs `%USERPROFILE%\.rustyac\farm.env` (`FARM_HOST`, `FARM_SHARE`) and stops at once
when the farm isn't set up or doesn't answer (`--farm-fallback`: its areas run here instead). `PROOF_LANES` sets other lanes; a lane word
`<area>.<i>` runs shard i of the area's cases (`PROOF_SHARD`). docs/proof_farm.md has the rest.
