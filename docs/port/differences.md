# Where rustyAC differs from Assetto Corsa on purpose

Everything else runs the game's own rules, checked against acs.exe. These are the places rustyAC
does something else on purpose, each with its reason and the report that has the detail.

## Files

- **The write guard.** Every file rustyAC writes, makes, renames, copies or deletes goes through
  `rustyac_content::guard`, which refuses any path inside the AC install or the player's
  `Documents\Assetto Corsa`. The game writes into both. Why: rustyAC must never change the
  player's game or its settings (a windowed run changes into the AC folder for the Python apps,
  so a relative path would land there). Python apps' own writes are theirs. (leftovers_43b.md)
- **rustyAC's own folder instead of Documents.** Its cfg (camera_manager.ini, gameplay.ini,
  python.ini, acos.ini, …), TempRuns, savedData, setups, replay, GhostCar, ctelemetry, out,
  screenshots and the shadow cache sit beside rustyac.exe; `--cfg-dir` moves all of them (the
  rest beside its folder). Settings are read from this copy first, then Documents'. Why: as above.
  (proofs.md Task 46c, cameras.md, python_apps.md)
- **race_out.json** goes to `out\` (or `--out-dir`), never Documents; same format, copy it over
  for Content Manager. (race_rules.md)
- **FFB Quick Adjust / `saveff`** writes rustyAC's copy `cfg\content\cars\<car>\data\car.ini`, not
  the car folder's. (apps_user.md, apps_telemetry.md)
- **AI lines and track limits**: the game rewrites old `fast_lane.ai` files and saves recomputed
  limits into the track folder; rustyAC computes both in memory on every load. (ai.md, content_tools.md)
- **py_log.txt** goes to rustyAC's logs folder. (python_apps.md)
- **Replays** go to `replay\` (or `--replay-dir`), get the `.acreplay` extension (launchers know
  it), write the format's undefined bytes as 0 (the same run makes the same file), and saving
  refuses a folder that looks like the game's. (replays.md)
- **Ghost car and car telemetry** go to `GhostCar\` and `ctelemetry\player\` beside the exe;
  telemetry is sampled every physics step; dirt is stored as 0 (frame-rate free); nothing is
  recorded in `--headless` runs. (replays.md)

## rustyAC's own files and settings

- **rustyac_controls.ini**: rustyAC's copy of the bindings, made once from AC's controls.ini, with
  rustyAC-only keys (`[RUSTYAC] COMMAND_MODIFIER`, `CLUTCH_OVERRIDE`, `[RUSTYAC_KEYS_2]`). Once the launcher's controls
  window has been opened, the newer of it and the window's `cfg\controls.ini` drives, with the
  rustyAC-only keys from this file either way. (conditions.md, awd_ers.md, platforms.md 17)
- **rustyac_net.ini**: the online id when Steam is not running, made once (`--net-identity`
  names another file). (multiplayer.md)
- **`[KEYBOARD] RUSTYAC_SPEED_SENSITIVITY`**: rustyAC's own; 1 or no key is AC's rule. (web_launcher.md)

## Identity and Steam

- The player id is Steam's when Steam runs (asked as the game asks), else rustyac_net.ini's;
  `--no-steam` forces the latter. race.ini's `GUID` is not read (it could be someone else's). rustyAC
  never prints or stores the Steam id. (multiplayer.md)
- Steam on (Task 47): rustyAC starts without Steam (the game does not), never installs Steam's
  crash-dump filter, and does not check DLC keys in proof runs (`RUSTYAC_PROOF_RUN`). (screens_steam.md)
- The launcher without Steam: no `SteamAPI.Init` or overlay calls, `isowner` True, no achievements,
  the name from rustyAC's setting; `getguid` / `getid` answer the id rustyac.exe joins with (the
  original makes a new GUID per call without Steam). (launcher.md, launcher_online.md)

## Launcher and page

- **The game's log**: the launcher keeps what the game prints in `logs\rustyac_log.txt` of the
  player folder (the game's own `logs\log.txt` is left alone); the game has no such file. The
  log starts with the graphics card, its driver and what it can draw into, names every Direct3D
  call that failed (once each), and warns when the world is drawn black under the HUD.
- Start writes race.ini and the other cfg files into rustyAC's `cfg\` and reads `out\race_out.json`
  back. On first start the cfg files it lacks are copied from Documents' cfg (only read).
  (launcher.md, web_launcher.md)
- The controls page is rustyAC's own (`crates/rustyac-launcher/src/controls.html`). The player name:
  `--player-name`, the launcher's profile.ini, Documents' race.ini, then "You, the player". (web_launcher.md, launcher.md)
- acShowroom.exe is not ported: AC's own works on the same files. (README.md)

## Cameras

- **F2 / F3 on a track without camera sets.** acs.exe crashes (`nextSet` 0x1400cbc90 reads an
  empty list's first set: F3 a second time, or F2's first track camera). rustyAC keeps the camera
  still, as `CameraTrack::update` does without sets, and writes one line to its log
  (`CAMERA: the track has no camera sets …`, once a run), no message on screen. No shipped track
  lacks `cameras.ini`. (cameras.md)

- **VR: Oculus only with a signed runtime, OpenVR only with the game's own openvr_api.dll.** As
  the game: LibOVRRT64_1.dll must carry Oculus' Authenticode signature, else the plain camera.
  (screens_steam.md, Task 47b)

## Crashes and stops the game has that rustyAC avoids

- **A track model file that `models.ini` names and the folder lacks** (Task A2; installed:
  `shuto_revival_project_beta`, `models_tatsumi_pa_traffic.ini` `[MODEL_4]` `srp_mirai_0_9_2.kn5`): the game's
  `KN5IO::load` 0x1402151a0 opens the missing file anyway, keeps version 1 and reads materials and nodes
  from the failed stream, so what it returns comes from values the read never set (the render oracle's
  game side got an inactive node with an empty name and no children; `TrackAvatar::init3D` then
  places it with that model's `POSITION`/`ROTATION`). rustyAC leaves the model out (and the physics
  loader says so in its report): nothing that draws differs, the scene tree has one node fewer. No
  render row has it: the vanilla game cannot draw that track at all (a shader only CSP has).
- **A post-processing filter with fewer numbers than a key takes** (video.ini `[POST_PROCESS]
  FILTER`, issue #4): the game crashes at start on a filter key that should hold two numbers and
  holds fewer (`INIReader::getVector2` reads a null token; render row `rb1_06` is that crash, an
  expected skip); rustyAC draws that session without YEBIS and says so once, on screen and in the
  log. The filter's other cases are the game's own rules, each a render row against the game: a
  section the filter lacks keeps the default filter's values (`rb1_01`), a single-number key it
  lacks is 0 (`rb1_02`), a filter only in `Documents/cfg/ppfilters` is read from there (`rb1_03`),
  a name with no file leaves the default filter on (`rb1_04`; rustyAC also says so on screen, the
  game only in its log), no name and `NONE` are the default (`rb1_05`). Before v1.1.8 a lacking
  section and a missing file drew a black world under the HUD. A frame YEBIS fails on is drawn
  without post-processing and said once: the flat screen tries YEBIS again the next frame, a
  headset (OpenVR, Oculus; their filter is always `default.ini`) lets YEBIS go for the session
  (before, its eyes stayed black). The weather's lights are read again at the levels of no
  post-processing (before, the flat screen's fallback was washed out); what was made while the
  session loaded (the reflection picture, the cars' lights) keeps the levels it was made at.
  (yebis.md)
- **Triple screens without a full `cfg/triple_screen.ini`** (video.ini `[CAMERA] MODE=TRIPLE`): the
  game crashes on a missing file or a point with fewer than two numbers (`INIReader::getVector2`
  reads a null token); rustyAC stops with a message naming the file (the page's Full mode
  too). (screens_steam.md)
- **No Python DLL**: the game exits ("Failed to load Python, exiting"); rustyAC says so and runs
  without apps. (python_apps.md)
- **Python calls that crash the game** (`getCarMinHeight`, `getCarLeaderboardPosition`,
  `getCarRealTimeLeaderboardPosition`, `getLastSplits`, `getCurrentSplits`, `isCameraOnBoard`,
  `getCameraCarCount` with a bad car, `getCarState` 41/42/55/58 with wheel -1 or 4,
  `printErr` with an exception object, `ac.log(5)`): rustyAC returns -1, clamps or prints an empty
  message; `getPosition` with a bad handle gives -1 (the game: NULLs). (python_apps.md; shortcuts.md #41, #43)
- **Replays the game's loader crashes on** (a leaderboard snapshot with fewer entries): the port
  leaves the snapshots out and plays them. (replays.md)
- **Console `testCrash`**: rustyAC prints what the game would do and goes on. (apps_telemetry.md)
- **`[PHYSICS_THREADING] THREADS=1`**: the game throws every step; rustyAC runs one worker. (several_cars.md)
- **A bad `.lut` line**: the game crashes; the port reports the error. (tyre_step.md)
- **Cars refused with a message**: no usable power curve (the game crashes), `[PUSH_TO_PASS]`
  without a turbo (a critical error in the game), an unknown `[TRACTION] TYPE` (the game warns and
  drives it as rear-wheel drive). (drivetrain.md)
- **A missing track `MODEL_n`** is left out with a message; only a track with every model missing
  is refused (the game would let the car fall). (tracks.md)
- **Bad spawn slots**: the game puts a car at the origin or on a taken slot; rustyAC reuses slots
  from the first and says so. A car without a model is left out with a console line. (draw_hear_cars.md)
- **Audio device lost**: AC stops; rustyAC prints a line and plays on silently. (audio.md)
- **Keyboard steering with no AI line point ahead** (`controls.ini [KEYBOARD]` look-ahead, or a
  NaN distance): the game's search loops forever; rustyAC stops after one lap of points. (shortcuts.md #5)
- **Setup debug app on an online remote car**: a remote CarAvatar has no RaceEngineer, so
  `SetupDebug::render` 0x140318010 reads address 8 and crashes; rustyAC shows the player's car. (shortcuts.md #19)
- **Time Attack's first frame after Still to On**: `timeToTimeAttackString` 0x1401be000 formats a
  buffer it never wrote; rustyAC shows `0.000"`. (shortcuts.md #26)
- **An online lap with a sector the car missed**: the game reads past its split list; rustyAC
  reads 0. (shortcuts.md #36)
- **A damage index outside 0..5**: the game writes past its array; rustyAC ignores it. (shortcuts.md #44)
- **More than 30 cars with heat shimmer**: the game reads past `heatParticleSets[30]`; rustyAC's
  extra cars share the last volume. (shortcuts.md #45)
- **An OpenVR device index past 16** other than SteamVR's -1: the game reads past its pose array;
  rustyAC reads the -1 slot for all. (shortcuts.md #50)

## Repeatability

- The renderer's random numbers are kept apart from the physics' (one stream in the game, so a
  picture option could change the physics): replays stay bit-exact. (renderer_scene.md)
- The AI drives as AC does without the physics thread pool, at any thread count (AC with the pool
  is not repeatable). (ai.md)
- Online: the pong carries the physics clock, not the wall clock (sessions replay from tapes).
  (multiplayer.md)
- YEBIS's composite (draw 8) uploads an alpha weight of zero. The game's is -0 while its
  `CRenderGlare`+0x108 is negative and rustyAC's is +0. Only `GenerateGlare` writes that field (never
  with GLARE=0), not the constructor, so it is a heap value in every `CRenderGlare`, the start-up
  one and each remake's. The oracle's game side zeroes it after the constructor, so the logs match
  with no ignored bit. The picture is the same either way. (yebis.md, Tasks Y2b and Y3d-3)
- YEBIS's `CPostEffect` constructor never writes its ambient-occlusion flag (+0x131) and its
  start-up only ever sets it, so on some runs the game makes, and later frees, an extra full-size
  normal-depth target from a non-zero heap byte. The oracle's game side zeroes the flag after
  the constructor; rustyAC never makes that target. The picture is the same either way.
  (yebis.md, Task Y3d-2b)
- The glare ghost's second pass (`CTextureUtil::PointSymmetryT3_S8`) uploads its eight scalers'
  `.y` from stack it never writes, so the game's value changes from run to run; the shader never
  reads it. rustyAC uploads 0, and the oracle's game side clears the stack before that call so
  the logs match. (yebis.md, Task Y5c)
- `FFPostProcessor`'s constructor (in `DICarControl`, a heap object) sets its type only for
  `[HEADER] TYPE=GAMMA` or `LUT`; with the post-processor on and another type the game reads a
  heap value (0 gamma, 1 LUT, else the force as it is). `car_oracle ff-micro`'s wheel is zeroed
  memory, and rustyAC takes 0: gamma, its gamma 1, the force as it was (-0 and 0 both 0).
  (platforms.md 19, Task F2)
- A track `SurfaceDef` holds stack bytes no code sets (the wav name after its NUL, the padding
  after its two bools and its last float), and `Car::getPhysicsState` copies them into the state.
  csp_oracle zeroes them after `getSurfaceDescFromMeshName` (`BuildPlan::clean_surfaces`), so its
  state hash repeats; nothing reads them. (csp/core.md, Task C5b)
- With CSP, the oracle starts a drive when CSP's job pool is idle (loading jobs such as AI grids
  change the car when they land), as the game's loading screen would. (csp/core.md, Task C5b)
- `SuspensionML` (multilink) never writes `bumpStopRate`, `bumpStopUp`, `bumpStopDn` and
  `packerRange`, and its step reads two of them: the game drives on whatever the heap block held
  until a setup writes them. rustyAC starts them at 0; car_oracle and `multi` write 0 into the
  game's four members right after the car is built. (suspensions.md, listed here by Task A1)
- A replay frame has six bytes the game never writes (the gaps at 0x12, 0x26 and 0xee, and `boh`
  at 0x10b) plus three after every wing's angle, and a saved file has three stack bytes after each
  lap's flag. car_oracle's replay check clears the game's frame ring before recording and skips
  the file's stack bytes (`save_undefined`); rustyAC writes 0. (replays.md, listed here by Task A1)
- A contact joint's `bounce_vel` is never set by the game (stack left-overs: 0 on floors, half an
  address on walls). car_oracle's collision check compares it only for mesh contacts, whose value
  rustyAC reproduces. (contacts.md, listed here by Task A1)
- The GUI oracle's game side hands out zeroed memory for every `operator new` (calloc): FW1's index
  buffer is one index longer than its quads need and the game never writes the last one, which the
  command log hashes. This zeroes every other heap block of the GUI too, so a GUI read of memory
  the game never sets would not show. (render_oracle `ac.rs` `operator_new_zeroed`, listed here
  by Task A1; narrowing it is open in proof_honesty.md)
- With the collider file missing, `FileChangeObserver::observe` copies an uninitialised stack value
  into `Car+0x2b0` (`colliderManager.observer.lastFileTime`). csp_oracle zeroes it after the car is
  built. (csp_oracle `main.rs`, listed here by Task A1)
- CSP's tyre extension never writes +0x24c, +0x75c and +0x203c (heap garbage), and its compound
  entries keep garbage in their tail padding (+0x5f4) and stack left-overs in the last 12 bytes of
  each FREQUENCY record. csp_oracle's row-1 compares mask those bytes. (csp/core.md, listed here
  by Task A1)
- The CSP rows (`tools/proofs/csp.sh`, `view=` and `csp_view=`) still leave members of the car's
  state out of their verdict (Task A2; every other member of `Car::getPhysicsState` is filled by
  `rustyac-game/src/view.rs` as the game does and compared):
  - `actions_state` on every row: the game sets its bits from `Car::controls`' 25 buttons (gear,
    TC, ABS, turbo, brake balance, engine brake, MGU-K/H, DRS, KERS) and from the controls
    provider's glances, horn, headlights and camera actions. rustyAC keeps most of those buttons in
    its input layer, not in the car's controls, so the state cannot be filled until they move there.
  - `ground_plane`, `normalized_spline_position`, `acc_g`, `wheel_angular_speed` on the CSP rows
    only: equal on the vanilla row, written over by CSP's own `getPhysicsState` hook (+0x590220),
    which the CSP mode does not port yet; and `ride_height` there, which the game takes over that
    ground plane (equal on f2004, whose minimum-height rule takes `RaceEngineer`'s estimate).
  - `tyre_surface_def`'s `collisionCategory` on every row, only the value 0 against 1: csp_oracle's
    `real_track` adds the game's meshes with category 0 (its "ghost" track), while the game keeps the
    1 `SurfacesManager::loadSurfaceDefinitions` 0x1401afad0 sets, through `addPhysicsMesh` and
    `Track::addSurface`'s copy, as the port does. An oracle side to fix (`proof_honesty.md` entry 19).

## Online

- Non-ASCII names are read as Latin-1 (the game shows a wrong character); a server's NaN numbers
  are dropped. (multiplayer.md)
- Keyboard drivers keep the quick pit menu and the strategy page (the game gives them only the
  mouse pit menu). (online_menus.md)
