# How honest are the proofs? (Task A1, 2026-12-09)

rustyAC proves a system by running the real game's code (`acs.exe`, and CSP) in the same process next
to the port, and comparing the two. That only works if the **game side really runs the game's code**.
Wherever the oracle does by its own hand what the game would do, the port can be wrong in the same way
and the proof still says IDENTICAL.

That is how Monza's chicane barriers went missing (Task B3): the render oracle held a copy of the
port's rule for which track objects show, so both sides agreed on the same mistake, and no render case
had one of those objects in view anyway. B3 replaced that copy with the game's own
`findChildrenByPrefix` and `setActive`.

This page lists the other places like that, and what the proofs never look at.

**How the list was made.** A search through the game sides of `tools/render_oracle`, `tools/car_oracle`,
`tools/csp_oracle`, `tools/audio_oracle`, `tools/ode_oracle`, `tools/tyre_oracle`, `tools/sctm_oracle`
and the proof scripts for code that builds, decides, reads or reshapes something in the game's place
(about 70,000 lines). Every hit was then read. It is not a line-by-line review: an entry can still be
missing, mostly in the GUI oracle's many stand-ins, which were sampled rather than all read.

Not on the list: reading the game's memory into the port's shape, and feeding both sides the same
inputs (a tape, a pose, a script's clicks). Stand-in objects that only *answer* the game's questions
(a clock, a socket, a GUI parent) are inputs too, unless they decide something the port also decides.

## 1. Where the game side does the game's work by hand

Ordered by how much each one worries us: what a wrong port could hide there, and how many cases rest on it.

| # | Where | What the oracle does by hand | The game's own code | What a wrong port could hide | Size |
|---|---|---|---|---|---|
| 1 (done, A2) | render: `frames.rs` (track spec), `ac.rs` 856-874 | Which track models load, in which order and where, comes from the **port's** `models.ini` reader (`loader::track_models`) and the port's placing (`loader::top_node_matrix` via `frames::placed`); a missing file is dropped by the port's rule | the loop over `models.ini` in `TrackAvatar::init3D` 0x1401c8740, on the game's `INIReader` | a model left out, loaded twice, in the wrong order or in the wrong place, on every track case | 1 session |
| 2 (done, A2) | render: `ac.rs` 789 `hide_helpers` | Hides every node whose name starts with `AC_`: the same code as the port's `Scene::hide_helpers` (`scene.rs` 579). B3's twin, the "hide" half | `TrackAvatar::processPhysicsNode` 0x1401cc5e0 (376 bytes) | a helper drawn that the game hides, or a real object hidden | 1-2 hours |
| 3 (done, A2) | proof script: `csp.sh` 469 (`view=`) | The CSP rows' verdict leaves out 16 members of the car's state (whole `tyre_thermal_states`, `wheel_angular_speed`, `acc_g`, `ride_height`, `normalized_spline_position`, `caster` and more), because rustyAC's state record (`rustyac-game/src/view.rs`) does not fill them like the game | nothing to call: the port must fill them (they are also what apps and shared memory read), or the compare must mask only the half that is the view's | any CSP-mode difference in those values, including CSP's own tyre thermal model | 1 session |
| 4 | car: `game/pit.rs` (`GamePit::window`) | The mandatory pit window's opening, closing and black flag are "written out here a second time from the listing" | the online path of `RaceManager::update` (needs `Sim::client`; `net.rs` already builds an `ACClient`) | a wrong pit window or a black flag that never comes | 1 session |
| 5 | car: `setup_screen.rs` 27, `game.rs` 1828 | What the setup screen does to every car at session start: the default compound and each setup item's round trip through its spinner, mirrored from the listing | `SetupScreen::loadINI` 0x14017d950, `SetupTab::addItem` 0x140183850, the spinner job 0x140183620 (the GUI oracle already builds setup screens) | a wrong start value of any setup item: every physics case starts from these | 1 session |
| 6 | car: `game.rs` 1856 `load_saved_setup` | A saved setup's gear, tyre, fuel and TC tabs by hand: gear ratios from the port's `.rto` reader, the compound count, a 30 l tank when `MAX_FUEL` is 0, the TC steps | the setup screen's tab handlers (lambda 0x140171560 and the others) | a saved setup applied differently | 3 hours (with 5) |
| 7 | render: `ac.rs` 1387 | The pit box marker's show/hide/place rules are the **port's** (`PitIndicator::rules_only`) | `PitStop::update` (the GUI oracle's `gui_ac_pit.rs` already builds a `PitStop`) | a marker that shows when the game's would not, or in the wrong place | 3 hours |
| 8 | render: `ac_car.rs` 664-1000 | `CarAvatar::init3D` by hand around the game's constructors: the order of calls, the two transform nodes, taking `CINTURE_OFF` out of the tree, and `GRAPHICS_OFFSET`, `GRAPHICS_PITCH_ROTATION`, `DRIVEREYES` and `MIRROR_POSITION` read with the port's INI reader | `CarAvatar::init3D` 0x1400d3b90 (needs most of `Sim`) | the wrong seat belt shown, a car drawn offset or tilted | 1 session |
| 9 | render: `ac_car.rs` 1192-1230 | `CarAvatar::update`'s steering wheel matrix (the port's `xm_matrix_multiply`) and its driver block (which of the two driver models shows, the special camera that hides it) | `CarAvatar::update` 0x1400db830 | a driver or steering wheel shown or hidden wrongly | 4 hours |
| 10 | render: `frames.rs` 286, `ac.rs` 1032 | The time-attack gates come from the port's `overlays.ini` reader, or from the port's own `create_overlays` text when the track has no file | `TimeAttack::TimeAttack` 0x1401b7e20 reading the file; `createAndSaveOverlays` (already run when `RENDER_ORACLE_OVERLAYS` is set) | gates in the wrong place | 3 hours |
| 11 | render, car, csp, audio: `IniReader::load` on the game side (`frames.rs` 404, 672-690, `ac_car.rs` 204, 277, 923, `ac.rs` 1263, 1355, `audio_oracle/crew.rs` 49, ...) | Values from the car's and track's ini files read with the **port's** INI reader and written into the game's objects: steer lock, gear count, tyre widths, the sun's angles of `lighting.ini`, `skidmarks.ini`, the crew's textures, the pit crew's timeline | the game's `INIReader` (`race_ini.rs` already calls it) | an INI-reading rule (a default, a comment, a repeated key) wrong on both sides | 4 hours |
| 12 | audio: `harness.rs` 311 | The cars ranked by distance to the listener (which car gets which sound detail), from the listing of `Sim::update`, with a stable sort | the block at 0x14019f39d inside `Sim::update` (no function of its own) | a wrong ranking when cars are at equal distance or in the pits | 2 hours |
| 13 | audio: `crew.rs` 69 | The pit crew's timeline numbers on the game's side come from the port's `CrewTimeline::read` | `PitCrew`'s constructor reading `pitcrewtyre.ini` | wrong wheel-gun timing | 2 hours |
| 14 | car: `race.rs`, `net.rs`, `pit.rs`, `ghost.rs`, `replay.rs`, `telemetry.rs`; render: `ac_car.rs` 1323 | Main-thread objects laid out by hand "as the constructor leaves them": `RaceManager` (constructor and `loadSessions`), `ACClient` (constructor and handshake), `PitStop` and `QuickMenuPitstop` (menu items from the port's reading of `setup.ini`), the ghost, replay and telemetry recorders; the render ghost from the port's `GhostCarRecorder::load_bytes` | each object's constructor, which wants a whole `Sim` | a member the constructor sets differently from the listing | 2 sessions (all of them) |
| 15 | render: `ac.rs` 80 | `Track::rayCast` answered by the port's ray on the port's track (pit boxes put on the road, the ideal line) | `Track::rayCast` 0x140278bb0 on the game's track | little: the physics area proves the port's track rays against the game | 1 session |
| 16 | render GUI: `ac.rs` 467 | Every `operator new` of the GUI oracle's game side returns zeroed memory (for FW1's index buffer); now listed in `differences.md` | narrow it to the one buffer | a GUI read of memory the game never sets | 3 hours |
| 17 | sctm: `sctm.rs`, `ini.rs` | The SCTM's values copied in by the oracle's own small reader instead of `Tyre::init` | `Tyre::init` (tyre_oracle `coverage` already compares its loads with the Rust loader) | little | 2 hours |
| 18 | render GUI: `gui_ac_hud2.rs` | `FlagManager`'s three checks cut out (a script sets the flag); `FuelLight` laid out by hand | the referee's checks (proven in Task 28) and `FuelLight`'s constructor | little | 2 hours |
| 19 (done, C5l Resume 27) | csp: `csp_oracle` `real_track` | Adds every track mesh through `Track::addSurface` with collision category 0 (a "ghost" track), where the game keeps the `surfaces.ini`'s 1; found by A2 once the CSP rows compared the whole `tyre_surface_def` | the game's `TrackAvatar::addPhysicsMesh` path with each mesh's own category (as `render_oracle` now runs it), or the category only in the copy the tyres read | anything that reads a surface's category (the state, apps); the body's collisions with the track if the ghost is ever dropped | 2 hours |

**Open work, added up:** 6 sessions and 30 hours (about 12 sessions in all at one session per
5 hours of work; after Task A2: entries 1, 2 and 3 done, entry 19 added). In the order we would do them: 2, 1, 3, 5 with 6, 7, 9, 4, 11, 8, 10, 12, 13,
16, 14, 15, 17, 18. Entry 2 comes first because it is small and is exactly B3's kind of copy.

**The CSP oracle** came out clean: CSP's code runs on its own, the oracle only reads its memory into
the port's shape, and the branches it forces (to reach code no installed car reaches) are forced the
same on both sides, as the "port all of it" rule allows. Its `--world` stage steps CSP's world with the
port's contact joints on purpose, to look at the solver alone; the joints are compared on their own.
**The ODE and tyre oracles** build their rigs from fake objects around the game's own `Tyre`, solver
and maths functions: inputs, not decisions.

### Memory the game never sets (rule 18)

Zeroing memory the game never writes is allowed when `differences.md` lists it. Six places were not
listed. Task A1 listed them under "Repeatability": `SuspensionML`'s four members, the replay frame's
gaps and saved stack bytes, `bounce_vel`, the GUI oracle's zeroed `operator new`, CSP's
`Car+0x2b0` and the tyre extension's masked bytes. The ones that were listed already are the YEBIS
glare scale and AO flag, the glare ghost's stack, `FFPostProcessor`'s type and the `SurfaceDef`
stack bytes.

## 2. What no proof case looks at

From the code and the case lists (`tools/proofs/render_list.txt`, 240 cases; `gui_list.txt`).
"Covered" means a case turns the feature on, or uses a car or track that has it. It does not mean the
thing is in view: that is B3's other lesson, and this table cannot tell it from the case list alone.

### Render: track and car features

| Feature | Case that covers it | Cheapest case to add |
|---|---|---|
| Loose objects (`AC_POBJECT`) | rb3_01 (Monza) | |
| Crowds (`CameraFacing`) | Task 22 cases (r22_*) | |
| Track grooves (`DynamicTrackManager`) | Task 22 cases | |
| Start lights and the semaphore | `--set tts` cases (10) | |
| Pit lane crew (lollipop men) | r22c_13, r22c_14 | |
| Pit box marker | r22c_13 (`--view pit`) | (its rules are the port's: entry 7) |
| Tyre changers (`--set crew`) | **none** | r22c_13 with `--set pitstate=1,crew=<seconds>` |
| Ghost car (`--ghost`) | **none** | any spa F2004 case with `--ghost` of a ghost file saved by car_oracle's `multi --ghost` |
| Exhaust flames (`Flames`) | **none** | a Kunos car whose data has `flames.ini`, chase view at the limiter on a launch tape (which car: not looked up) |
| Engine smoke (`EngineSmoke`) | **none** | a damaged-engine tape on any case car |
| Dirt on the car (`--set dirt`) | **none** | r21-style F2004 chase case with `--set dirt=...` |
| Brake disc glow (`BrakeDiscGraphics`) | **none** on purpose (only incidental) | F2004 rear view on a heavy-braking tape |
| Skid marks | only incidental (tapes that slide) | F2004 `spa_launch` tape, rear view |
| Animated suspensions (`USE_ANIMATED_SUSPENSIONS=1`) | unknown (which case cars use it was not looked up) | a Kunos car with the key, chase view |
| Damage (`--set damage`) | 1 case | |
| Ideal line, time-attack gates | `--set ideal` (4), `--set gate` (3) | |
| Mirrors, virtual mirror, cube map | 21, 11, 8 cases | |
| Digital and analog dashboards | 25 `--view dash` cases (F2004, M3 E30, 488 GT3 and others) | |
| LOD switching | 8 `--view far` cases | |
| Headlights, brake lights, flash | `--set lights` (4), `--set flash` (1) | |
| Tyre blur, tyre smoke | 9, 13 cases | |
| Waving track flags (`ksFlags`) | Imola is a case track and has them; **not checked** that a case has them in view | an Imola pose facing the flags |
| The camera's exposure and depth of field per view (car.ini `ONBOARD_EXPOSURE` / `OUTBOARD_EXPOSURE`, dash_cam.ini `EXP`, cameras.ini `EXPOSURE`, 30 for the track and start cameras; `dofFactor` 0 in the cockpit, drivable and car views) | **covered since D2 Resume 2** (2026-12-10), at the camera, not in a render case: the fresh area's camera tapes run the game's own `CameraOnBoard::update`, `CameraDrivableManager::update` and `CameraCarManager::update` on made-up cars whose three exposures and car cameras' exposures are random (10 to 40, never 40 by rule), with the scene camera's `dofFactor` at 10 before each frame, and compare the exposure and `dofFactor` each writes with the port's `DrivingCamera::exposure` / `dof_factor` (`cameras <seed> driving cameras`); `CameraTrack::update`'s 30 and depth of field are in `cameras <seed> track cameras`. Where the car's values come from (`CarAvatar::init3D` 0x1400d447f/0x1400d453e: 0 means 40; `CameraDrivableManager`'s ctor 0x1400c5aa0: dash_cam.ini EXP only when the key is there) is read from the code, not run. A render case would not add a proof: the render oracle's `CarAvatar::init3D` is done by hand (entry 8), so its exposure would be the harness's copy of the port's rule. The eye adaptation after a switch is checked at 40 (D2 Resume 1, 240 frames IDENTICAL, `--view-at`) | |

### Render: shaders installed Kunos content uses that no case's car or track has

Found with `kn5_info --materials` over every installed track and each car's main `.kn5`
(`re/scratch/taskA1/shaders.py`). Only Kunos content counts; cockpit and LOD files other than the
main one were not scanned.

| Shader | Used by | Cheapest case |
|---|---|---|
| `ksCarPaintSimple` | 12 Kunos cars (Audi Sport quattro, Escort Mk1, GT40, Lotus 72D, Porsche 917 K, ...) | `ks_ford_escort_mk1` on magione, chase view |
| `ksSkinnedMesh_NMDetaill` | 23 Kunos road cars (MX-5, GT86, Supra, 370Z, ...) | `ks_mazda_miata` on magione, chase view |
| `ksOrenNayar` | `lotus_evora_s`, `lotus_evora_s_s2` | `lotus_evora_s` on magione, chase view |
| `ksPerPixelMultiMap_damage` | `ks_zandvoort` | ks_zandvoort, one pose (the track is not in any case) |
| `ksPerPixelNM_UV2` | `ks_zandvoort` | the same case |

### GUI

Every app and form the port has (`crates/rustyac-gui/src`: the 40 `app_*` modules, the HUD, the
leaderboards, the ESC and pause menus, the pit menu, the setup screen's tabs, the replay bar, the
special events' HUDs) has at least one case in `gui_list.txt`. Branches inside them were not
surveyed here.

One branch known since D2 Resume 2: the driver banner's camera name (`DriverStatusSystemMessage::render`
0x14008f800, label `CAMERA_DESCRIPTION`). The GUI oracle's game side has no `ACCameraManager`, so
`loadDriversInfo` 0x14008f0b0 makes no camera names and both sides leave the label with its own name;
rustyac.exe had the same empty list, so its banner showed the literal `CAMERA_DESCRIPTION`. Fixed in
`render/gui.rs` (the six views and the track's camera sets); no case looks at the named label yet.

### Not surveyed

Physics, sound, AI and network features: Part 2 was asked for render and gui first, and stopped there.

## 3. What was fixed

- The six unlisted zeroings and masks above: listed in `differences.md` (docs only, so no proof run).

No code entry of Part 1 was small enough to fix in minutes: each needs a game function called on
objects the oracle does not have yet.

## 4. Task A2: entries 2, 1 and 3 (2026-12-09)

**Done** (Resume 1): entries 2, 1 and 3; the open total at the top of section 1 updated.

### Entry 2: hiding the helpers (done)

- **The game side now calls** `TrackAvatar::processPhysicsNode` 0x1401cc5e0 on the game's loaded track
  model, as `TrackAvatar::initPhysics` 0x1401ca440 does, on a `TrackAvatar` holding a real
  `PhysicsEngine`'s `Track` (`Track::Track` 0x140277100) and the game's own `SurfacesManager`
  0x1401ae9b0 (it reads `system/data/surfaces.ini` and the track's `data/surfaces.ini`, copied into
  the oracle's scratch root), and the game's own `physicsStats.groups` map head (0x1401c6d30). So
  `addPhysicsMesh` 0x1401c78e0 runs too, collision meshes and all. Still not the game's: the AI spline
  `initPhysics` loads after it (nothing in the picture reads it), and the frame's rays, which stay the
  stand-in's of entry 15 on a second `TrackAvatar`.
- **What the copy had hidden:** `addPhysicsMesh` sets `Mesh::isStatic` (Renderable +0x100) on every
  mesh whose name starts with a sector number (`NKUtils::getSectorID` not 0) and which has vertices.
  `CameraMeshFilter::isVisible` 0x140219af0, the only reader of that byte in `acs.exe`, then takes the
  mesh's bounding sphere as it is, without the world matrix. The port never set it. Fixed in
  `Scene::process_physics_node` (was `hide_helpers`), with a unit test.
- **No case turned DIFFERENT**, and none could on installed content: the flag changes a picture only
  where a physics mesh's world matrix is not the identity, and the only such meshes installed are two
  on `acu_mexico_2021` (`AHR_EuroRacers2022.kn5`, `00871b10_meb_*`, moved 3 to 7 cm). Kunos layouts
  that place a model off the origin (`100.kn5` of `ks_barcelona`, `ks_highlands`, `ks_nordschleife`
  endurance, `ks_nurburgring`, `ks_black_cat_county`) place no physics mesh. (Scan:
  `re/scratch/taskA2/static_scan.py`.)
- **So the compare now looks at the flags themselves:** every track case writes each track node's
  `isActive`, and `isStatic` for what the game's own `dynamic_cast<Mesh>` takes, after
  `processPhysicsNode` and the track objects (`<frame>.ac.nodes` / `.port.nodes`), and `compare` prints
  `track nodes: ...` and fails on any line that differs. With the port's old rule (no static flag) the
  first `vhe_interlagos` case turns DIFFERENT at `1kerb003`; with the new rule all ten tracks of
  `render_list.txt` (one case each: `r20_01` to `r20_04`, `r21_26`, `r22_23`, `r22c_03`, `r22c_04`,
  `r22c_09`, `r22c_10`) are IDENTICAL, 327 to 4168 nodes each. The other 231 rows use the same ten
  tracks, so their flags are the same.
- **New case `ra2_01`** (`--track monza --view pit`, also a quick sample): Monza's pit box from the pit
  lane. `AC_PIT_0`'s marker mesh and the crews' `AC_CREW_*` meshes are in view and switched off by the
  game; with the port showing `AC_` nodes, it draws 342 more meshes (39266 pixels differ).

### Entry 1: which track models load, in which order, where (done)

- **The game side now calls** `TrackAvatar::init3D` 0x1401c8740 itself, on the same `TrackAvatar` as
  entry 2: the game's `INIReader` on `models.ini` or `models_<layout>.ini` (and the layout's mandatory
  file), `[MODEL_n]` from 0 to the first missing, `Model::load` 0x140217d30 with one `KN5IO`, the
  placing (`mat44f::createFromEuler` and `XMMatrixMultiply` when `ROTATION` is not zero, then
  `POSITION` written over the translation), `GraphicsManager::compile` and `Sim::trackNode->addChild`.
  The game reads all that from `content/tracks/<name>` under the working folder, so the oracle puts the
  track there (`mirror_track` in `ac.rs`): its models, pictures and big binaries as hard links, every
  other file as a copy, so no write of the oracle or the game can reach the install (Resume 1: each
  link is held open with no writer shared while the oracle runs, and `render.sh` removes the mirror at
  its start and end; `docs/disk.md`). Nothing on the
  game side comes from the port's `models.ini` reader or placing any more; what is still the
  oracle's: the DLC keys of the kn5 files (an input SteamInit gives the game) and the `Sim`/`Game`
  stand-ins `init3D` reads `graphics` and `trackNode` from.
- **What the copy had hidden:** `init3D` first reads `system/cfg/track_skins.ini` and adds
  `content/tracks/<track>/skins/<NAME>` for each `[FOLDER_n]` to the importer, before any model, so
  those pictures replace the models' own. The installed file has `FOLDER_0 NAME=default`, and ten
  installed tracks have a `skins/default` folder (monza: `Flag_3.dds`, `flag_8.dds`; spa, imola,
  magione, mugello, ks_vallelunga, ks_nordschleife, ks_nurburgring, ks_black_cat_county,
  acu_mexico_2021). The port never read it: with the game's loop, monza's `r20_02` turned DIFFERENT
  (one texture: the game's 512x512 override, the port's 256x256 from the kn5). Fixed in
  `rustyac_physics::track::loader::track_skin_folders` (with a unit test), used by the game's renderer,
  the oracle's port side and the browser pack's file list (`rustyac-web` `files_of_picture`, so the page
  gets the same pictures).
- **What the absolute folder had hidden (R5 Resume 1):** a texture's name is `<model folder>::<file>`,
  and the game's model folder is relative (`content/tracks/spa`). `TrackAvatar::initPitCrew`
  0x1401ca630 cuts that name at its first ':' to dress each active `AC_CREW_<n>` mesh in car n's
  colours: `DRIVER_Suit.dds` becomes `DRIVER_Suit2.dds`, looked up in the skin's `[CREW] SUIT`
  folder (`content/texture/crew_SUIT<value>`) when it has the file, else in the car's skin folder.
  With the oracle's old absolute folder the first ':' was the drive letter, nothing was dressed, and
  the port copied that. Once the game side ran `init3D` itself, `r22c_13` (Spa, Ferrari skin: the
  skin folder) and `r22c_14` (Magione, bmw skin with `[CREW]`: `ac_crew.dds` from the skin folder)
  turned DIFFERENT. Fixed in `pit_crew.rs`; both IDENTICAL. `quick/render.txt` brings `r22c_13`
  back on any change to the skin code.
- **The compare looks at the placing too:** the track nodes line now also holds each model's top
  matrix (as bits), so every track case checks where `init3D` put each model, in view or not.
- **Cases:** the ten tracks' rows (above) and `rb3_01` IDENTICAL; new `ra2_02`
  (`--track ks_nordschleife --layout endurance`): a layout's `models_endurance.ini` with 17 models,
  `100.kn5` turned by `ROTATION=225` and moved by `POSITION`, every top matrix the same bit for bit.
- **A missing model file** (unproven by a case): the one installed (`shuto_revival_project_beta`,
  `models_tatsumi_pa_traffic.ini` `[MODEL_4]`) is on a track the vanilla game cannot draw (it exits on
  `stPerPixelNM_UVflow`, a CSP shader). Calling the game's `KN5IO::load` on a missing file showed it
  reads the failed stream (version 1, values the read never set) and returned an inactive, empty,
  childless node; the port leaves the model out. Nothing that draws differs; listed in
  `differences.md` ("Crashes and stops").

### Entry 3: the CSP rows look at the whole car (done)

- **What the port fills now** (`rustyac-game/src/view.rs`, from `Car::getPhysicsState` 0x140270d70
  and `Car::getTyreThermalState` 0x1402727b0): the whole `tyre_surface_def` (the sound's file name,
  `sectorID`, pitch, vibration and the rest, not four members), `thermalInput` (with the road's
  temperature), `cpTemperature`, `lastSetIMO`, `lastGrain`, `lastBlister`, `timeStamp` (the physics
  clock in ms, not the seconds driven), `lockControlsTime`, `lastFF_Final`, `bodyWorkVolume`,
  `rideHeight` (every car's snapshot after each step, `RollingChassis::state_snapshot`, not only a
  car with the shared-memory writer), `setupState`, `gearRpmWindow` (`Drivetrain::getRpmWindowStatus`),
  `antiSquat` (`RaceEngineer::getAntiSquat` 0x14027b710, ported: `RollingChassis::anti_squat`) and
  `caster`, the last two for the player's car only, as the game does.
- **What the port had wrong:** `lastFF_Final` multiplied in the wrong order (`(gain * user) * ff`;
  the game rounds `user * ff` first), which the shared memory's page reads too; and a tyre in the air
  handed out an empty surface (grip 0, not valid track), where the game's state keeps the last surface
  the tyre touched (`getPhysicsState` copies it only while the tyre has one): the f2004 wall row turned
  DIFFERENT on it at step 4252, after the hit. Now `RollingChassis::state_surfaces`, kept after every
  step. Everything else was missing, not wrong.
- **What the mask had hidden on the oracle's side:** `collisionCategory` is 0 in the oracle's state and
  1 in the port's. The game's own code keeps 1 (`loadSurfaceDefinitions` sets it, `addPhysicsMesh` and
  `Track::addSurface` copy it); csp_oracle's `real_track` adds the meshes with 0. New entry 19, fixed in C5l Resume 27:
  the geom keeps the ghost's category 0, and the object's own surface def (`getUserPointer`) gets the game's
  category back after `Track::addSurface`; the mask is gone.
- **Still masked** (`csp.sh` `view=`, `csp_view=`, listed in `differences.md`): `actions_state` on
  every row (the game's 25 buttons of `Car::controls` live in rustyAC's input layer; about 1 session to
  move them into the car's controls); on the CSP rows only, `ground_plane`,
  `normalized_spline_position`, `acc_g`, `wheel_angular_speed` (CSP's `getPhysicsState` hook
  +0x590220, equal on the vanilla row) and `ride_height` (taken over that plane).
- **Cases:** the csp area's quick run 77 of 77 (5 expected skips): `row ks_ferrari_f2004 lap`, `wall`,
  `two` and `row tc_inertia lap` IDENTICAL with every filled member compared at every step (1089, 1089,
  1089 + 1092 and 1087 of 1106 values equal; the rest are the masks above); the four pinned rows
  (`rss_formula_rss_3_v6_2026`, `bdc_streetspec_s14_v4`, `tc_thermal`, `tc_inertia vanilla`) keep
  their pinned first difference.
