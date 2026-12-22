# Every option, in one place

What you can type after `rustyac.exe` and the other programs, what you can put in the browser
page's address, and the settings and variables rustyAC reads. Tests keep this page and the
programs in step: an option that is added, renamed or removed without this page fails the build's
tests.

Two tags:

- **not AC**: an extra that Assetto Corsa does not have. Everything else behaves as the game does.
- **checks**: made for the project's own tests and for developers. Harmless, but of little use
  while driving.

Options are typed in a terminal (PowerShell or Command Prompt) in the folder of the program.
An option that takes a value is followed by it: `--car bmw_z4_gt3`. Assetto Corsa's own files
are only ever read, never changed.

## Common recipes

Drive a car on a track, in a window:

    rustyac.exe --car bmw_z4_gt3 --track spa --windowed

Join a server (the server names the track; you ask for a car):

    rustyac.exe --join 192.168.1.20:9600 --car bmw_z4_gt3 --name "Your Name"

Record a lap and watch it again (the inputs of every physics step, played back exactly):

    rustyac.exe --car bmw_z4_gt3 --track spa --windowed --record lap.ryin
    rustyac.exe --replay lap.ryin --windowed

Take a screenshot five seconds into a drive, with nobody at the wheel:

    rustyac.exe --car bmw_z4_gt3 --track spa --autodrive --screenshot shot.png --width 1920 --height 1080 --at 5

Draw an AI race into a video, 1920 x 1080 at 60 frames a second with its sound, not in real time
(**not AC**; needs ffmpeg on the PATH):

    bash tools/media/video.sh race.mp4 -- --car ks_ferrari_488_gt3 --track ks_laguna_seca --ai-cars 9 --ai-drive --duration 30 --focus-script chase@0,cockpit@10,track@20

Run without a window for a minute (a line follower drives):

    rustyac.exe --car bmw_z4_gt3 --track spa --autodrive --headless --duration 60

## rustyac.exe

The game. Without any option it starts as Assetto Corsa's last session says (the `race.ini` that
the launcher or Content Manager wrote), or with the Ferrari F2004 on an endless flat road when
there is no such file. `rustyac.exe --help` prints the same list in short.

### Car and track

| Option | Default | What it does |
|---|---|---|
| `--car <name\|folder>` | `ks_ferrari_f2004` | The car, by its folder name in Assetto Corsa's `content\cars`, or a path to a car folder. Example: `--car bmw_z4_gt3`. |
| `--skin <folder>` | race.ini's, else the first | The car's skin (its paint). |
| `--track <name>` | the endless flat road | The track: its folder name (`ks_laguna_seca`), the name the game's menu shows, or a part of either that fits one track (`laguna`). |
| `--layout <name>` | race.ini's layout of this track, else the first | The track's layout. Needs `--track`. Example: `--track ks_nurburgring --layout layout_gp_a`. |
| `--list-tracks` | | Prints every installed track and layout (and why some are refused), then stops. |
| `--flat` | on | The endless flat road. |
| `--spawn <hotlap\|pit\|start>` | where race.ini's session starts, else `hotlap` | Where the car starts on a track: just before the line, in the pits, or on the grid. |
| `--csp` | off | Custom Shaders Patch mode: cars with `VERSION=extended-N` in car.ini and layouts with `WAV_PITCH=extended-N` load as CSP reads them (COSMIC suspensions and CSP-encrypted cars are still refused, with the reason). Off, every file is read as plain Assetto Corsa reads it. The physics is Vanilla's core with CSP's data (as v1.1.4). Online it joins as CSP 4305 does: CSP's handshake, its custom car updates (`AB 03`) and its filter on other cars' states (Tasks NH-2, NH-5, NH-7). Each car's CSP configs are read as CSP reads them, nothing uses them yet (Task C6a). Also `[CSP] ENABLED=1` in `cfg\rustyac.ini`. |
| `--csp-core` | off | **Experimental, a developer switch.** With `--csp`, the cars' physics in CSP's own core (rustyac-ode's `csp_core`, Task C5i). Not CSP-exact yet: CSP's tyre step is ported and joined at 0 differ, but CSP's engine is ported only in part (docs/csp/engine.md), and nine of the ten BDC cars' rows first differ from CSP at step 425 (the Miata's at step 302), not traced yet. A car or track the core can't take yet (strut suspension, a collider box with a zero side, loose track objects, a track that doesn't build) is refused and runs on Vanilla's core, said in the game's banner and the log. The tape keeps it (`csp_core=1`), so a replay runs on the same core. Also `[CSP] CORE=1` in `cfg\rustyac.ini`. |

### Session and conditions

| Option | Default | What it does |
|---|---|---|
| `--race-ini [file]` | on when the file exists | Takes the session from Assetto Corsa's last session file (`Documents\Assetto Corsa\cfg\race.ini`, with `assists.ini` beside it): temperatures, grip, wind, ballast, aids. The file name is optional. |
| `--no-race-ini` | | The built-in conditions instead: 26 C air, 30 C road, grip 100 %, no wind. |
| `--air <C>` | race.ini's, else 26 | Air temperature. |
| `--road <C>` | race.ini's, else 30 | Road temperature. |
| `--grip <percent>` | race.ini's, else 100 | The track's grip, fixed. Example: `--grip 97`. |
| `--wind <km/h>` | race.ini's, else none | The wind, exactly this strong. 0: none. |
| `--wind-dir <deg>` | race.ini's | The direction the wind comes from. |
| `--wind-from-log` | | The wind Assetto Corsa drew in its last session (read from its `log.txt`), for a lap in the same wind as the lap just driven in the game. |
| `--sun <angle>` | race.ini's | The sun's angle: -80 sunrise, 0 one o'clock, 80 sunset, beyond that night. |
| `--weather <name>` | race.ini's | A folder of Assetto Corsa's `content\weather`. Example: `--weather 7_heavy_clouds`. |
| `--time-mult <n>` | race.ini's | How fast the sun and the clouds move. |
| `--sessions <list>` | race.ini's sessions | The sessions without a race.ini. `p10,q5,r3` is a practice of 10 minutes, a qualifying of 5 and a race of 3 laps; `rt20` is a race of 20 minutes, `rt20+` the same and the lap after. |
| `--no-referee` | | No race rules. |
| `--penalties <0\|1>` | race.ini's | Penalties off or on. |
| `--jump-start <0\|1\|2>` | race.ini's | What a jump start costs (race.ini's `JUMP_START_PENALTY`). |
| `--pit-window <open>,<close>` | none | A mandatory pit stop window, in the leader's laps (minutes in a timed race). |
| `--no-pit-stop` | | No pit stop for your car. |
| `--race-start-in <s>` | | The green light of a race comes this many seconds after the session's start. |
| `--start-lights <s>` | | A race start for the picture: the start lights count down, the start being this many seconds away. The car is not held on the grid. |
| `--esc-start`, `--no-esc-start` | on for a drive at the wheel in a window | The session begins in the ESC menu with the car held until you click Drive, as in the game, or it does not. Off by default for replays, unattended drives, pictures and online. |
| `--out-dir <folder>` | `out` beside rustyac.exe | Where the results (`race_out.json`, `laps.ini`) go. |
| `--air-density <kg/m3>` | the game's formula | **not AC.** A fixed air density, to try what Custom Shaders Patch's thinner air at altitude does (about 1.165 at Spa at 14 C). |
| `--pressure-law <a>,<b>` | the game's formula | **not AC.** Tyre pressure = a + b x (core temperature - 26 C), to try what Custom Shaders Patch's pressures do. Example: `--pressure-law 10.97,0.084`. |

### Setup, aids and damage

| Option | Default | What it does |
|---|---|---|
| `--setup <name\|file>` | the car's default setup | A saved setup: a file, or a name in `Documents\Assetto Corsa\setups\<car>\<track>` (then `generic`). |
| `--setups-dir <folder>` | `setups` beside rustyac.exe | Where the setup screen saves. |
| `--no-ac-setups` | | The setups of `Documents\Assetto Corsa\setups` are not listed. |
| `--damage <percent>` | assists.ini's | Mechanical damage: 0 off, 100 full. At 0 a crash bends no suspension and no tyre can burst. |
| `--auto-shifter`, `--no-auto-shifter` | assists.ini's, else off | The automatic gearbox on or off. Alt+G or Ctrl+G switches it while driving. |
| `--auto-clutch`, `--no-auto-clutch` | on with a pad or the keyboard, else assists.ini's | The automatic clutch on or off. With a pad or the keyboard the game forces it on. |
| `--clutch-override` | off | While you hold the clutch (pedal, button or key) the automatic clutch stands back. Without it the automatic clutch wins, as in Assetto Corsa. Also `[RUSTYAC] CLUTCH_OVERRIDE=1` in `rustyac_controls.ini`. **not AC** |
| `--auto-blip`, `--no-auto-blip` | assists.ini's | The automatic throttle blip on down-shifts, on or off. |
| `--ideal-line`, `--no-ideal-line` | assists.ini's | The ideal line (the coloured arrows on the road) on or off from the start. Ctrl+I switches it while driving. |

### Sound

The sound is Assetto Corsa's own: its FMOD DLLs and sound banks are loaded from its folder.
Without them rustyAC is silent.

| Option | Default | What it does |
|---|---|---|
| `--no-audio` | | No sound. |
| `--volume <0..1>` | audio.ini's master level | Master volume. Example: `--volume 0.5`. |
| `--audio-ini <file>` | `Documents\Assetto Corsa\cfg\audio.ini` | The sound settings from this file instead. |
| `--audio-wav <file>` | | Writes the sound to a WAV file instead of playing it. Works with `--headless` too. |
| `--sound-tape <file>` | | With `--audio-wav`: the sound of a browser page's sound tape, every frame as the page heard it. **checks** |
| `--audio-log <file>` | | Writes every call to the sound engine to a text file. **checks** |
| `--audio-null` | | The sound engine runs but nothing is heard (for timing runs). **checks** |

### Graphics, window and screenshots

The video settings come from Assetto Corsa's `Documents\Assetto Corsa\cfg\video.ini`; the options
here win over it. There is no option for the post-processing filter, triple screens or VR: those
are read from Assetto Corsa's own settings (see "VR, screens and input").

| Option | Default | What it does |
|---|---|---|
| `--windowed` | borderless full screen | A window instead of full screen. |
| `--width <px>`, `--height <px>` | 1280 x 720 | The size of the window with `--windowed`, or of the picture of `--screenshot`. |
| `--vsync <0\|1>` | 1 | Wait for the display, or not. |
| `--no-focus` | | Shows the window without activating it and keeps running in the background. |
| `--camera <name>` | `chase` | The view to start in: `chase`, `chase2`, `bonnet`, `bumper`, `dash`, `cockpit`, `track`, or `car0`, `car1` ... (the car's own cameras). F1 goes through the first six while driving. |
| `--virtual-mirror` | | The virtual mirror on from the start (F11 switches it). Needs mirrors in video.ini. |
| `--show-fps` | | The frame-rate counter on from the start (Ctrl+F or F12 switches it). |
| `--graphics <max\|low>` | your video.ini | Built-in video settings instead of your video.ini: everything at its highest, or everything off or at its lowest. The options below still win. |
| `--video-ini <file>` | `Documents\Assetto Corsa\cfg\video.ini` | The video settings from this file instead. |
| `--video-ini-exact` | | Follows video.ini also where plain Assetto Corsa cannot make a proper picture with it (the values Content Manager writes for Custom Shaders Patch: everything in shadow, no reflections). |
| `--aa <n>` | video.ini's | Anti-aliasing samples per pixel: 1, 2, 4 or 8. |
| `--post <0\|1>` | video.ini's | Post-processing off or on (filter, tone mapping, glare, light shafts, depth of field, heat shimmer). |
| `--fxaa <0\|1>` | video.ini's | FXAA. 1 switches post-processing on too. |
| `--motion-blur <n>` | video.ini's | Motion blur, 0 to 12. Above 0 it switches post-processing on too. |
| `--hdr-levels` | | With post-processing: the engine's HDR light levels as the game sets them. |
| `--cube-size <n>` | video.ini's | The size of the reflections: 512, 1024 or 2048. 2048 is costly, in the game too. |
| `--cube-faces <n>` | video.ini's | How many of the six reflection faces are drawn again every frame, 0 to 6. |
| `--mirror-size <n>` | video.ini's | The mirror picture's width. 0: no mirrors. |
| `--mirror-hq <0\|1>` | video.ini's | The high-quality mirror. |
| `--world-detail <0..5>` | video.ini's | World detail: clouds and skid marks need 1, crowds 3 to 5. |
| `--texture-size <px>` | 1024 | The longest side of a texture on the graphics card. 0: as stored. |
| `--no-textures` | | Flat colours instead of textures. |
| `--boxes` | | Draws the car as boxes, not with its 3D model. |
| `--language <code>` | the game's, else `en` | The language of the menus and apps: `en`, `it`, `de`, `fr`, `es`, `chs`, `cht`. |
| `--dev-apps` | | Assetto Corsa's developer apps get their icons in the app bar. |
| `--video <mp4>` | | **not AC.** Draws every frame of the window's loop off screen at `--width` x `--height` (no window is shown), on a clock of its own: each frame is 1/60 s of the game however long it takes to draw, and the physics waits for it. The frames go to ffmpeg (on the PATH) as H.264, converted and tagged as BT.709 (so that a browser shows the colours ffmpeg wrote). With `--audio-wav` the same frames' sound is written; `tools/media/video.sh` joins the two (with a CRF quality setting for x264 slow if asked; the file starts playing before it has loaded). Ends at `--duration` (seconds of video) or at the end of a recorded drive. The physics is the same with and without it (`--state-hash`); the steps take no wall-clock time, so AC's "CPU OCCUPANCY > 99%" warning and Render Stats' occupancy stay at 0. Windows only for now. |
| `--debug-hud` | | rustyAC's own panels and numbers too (F10 switches them in the window). **not AC** |
| `--no-gui` | | Without Assetto Corsa's apps, messages, flags and name tags. |
| `--screenshot <png>` | | Draws one frame off screen into a PNG and stops. |
| `--at <s>` | the end of the replay, or 3 | With `--screenshot`: how many seconds into the drive. With `--video`: the file starts this many seconds into the session; the frames before are drawn as usual (eye adaptation, apps) but not written, and `--duration` and `--focus-script` still count from the session's start. |
| `--no-hud` | | With `--screenshot` or `--video`: the picture alone, without apps, panels and the virtual mirror. **not AC** |
| `--supersample <n>` | 1 | With `--screenshot`: draws the picture 2, 3 or 4 times wider and higher and averages it down, for smoother edges. The drawn picture may be 7680 x 4320 at most. |
| `--free-camera <r,u,a>[/<r,u,a>[/<fov>]]` | | With `--screenshot`: a camera beside the car. Its place in metres to the right of, above and ahead of the car, then the point it looks at (default `0,0.4,0`) and its field of view in degrees (default 60). Example: `--free-camera -4,0.6,-5/0,0.4,0/45` is low, behind and to the left. |
| `--lead-in <s>` | | With `--screenshot`: draws the last seconds frame by frame first, so that smoke, skid marks and flames are in the picture. |
| `--flat-out` | | With `--screenshot`: nobody steers, the throttle is held down from the start (a launch with wheelspin). |
| `--flat-out-brake <0..1>` | 0 | With `--flat-out`: the brake held too. Around 0.6 the F2004 does a burnout on the spot. |
| `--show-lights` | | With `--screenshot`: the headlights on. |
| `--show-damage <f,r,l,r,c>` | | With `--screenshot`: the car drawn with these damage levels (km/h of impact: front, rear, left, right, centre). |

#### The simple view and why it is drawn

The simple view (Windows; `--debug-view` asks for it) is also what is drawn when Assetto Corsa's renderer
cannot start a session. The reason stays on the picture and is printed once as a `WARNING:` line:
`Assetto Corsa's renderer can't draw <car> at <track> yet: <reason>; drawing the simple view`. Every reason,
from the start's code (`make_ac` in `crates/rustyac-game/src/desktop.rs` and what it calls). Elsewhere
(Linux, macOS) there is no simple view: the same reason ends the program. **not AC**

| Reason | `<reason>` on the screen | Installed content that hits it |
|---|---|---|
| The game's folder is not found | `Assetto Corsa was not found in Steam's usual place or in any Steam library; set the environment variable AC_ROOT ...`, or `AC_ROOT is set to <folder>, which is not Assetto Corsa's folder ...` | none (no folder, no content) |
| An option names what is not there | `--video-ini <file>: no such file`, `--graphics <name>: max or low`, `RUSTYAC_WGPU_ADAPTER=<name> is not gpu or swiftshader` | none |
| Direct3D 11 does not start, or refuses a target, a state or a shader of the frame (the screen, the post-processing targets, the sky, the HUD, the mirror) | `no Direct3D 11 device`, or `Direct3D's` call by name with Windows' error | none (the PC, not the content) |
| A shader the game's own `system/shaders` lacks | `the shader <name> is not in <folder>` | the tracks `montreal`, `shuto_revival_project_beta` and `vhe_hockenheim` (mods): their models ask for `stPerPixelNM_UVflow`, which is not one of the game's shaders |
| video.ini has `[SATURATION]` without a number in `LEVEL` | the ini reader's line for that key | none |
| Triple screens with no Documents folder, or no readable `cfg/triple_screen.ini` in it | `no Documents folder for cfg/triple_screen.ini`, `triple screens: <error>` | none |
| The track's folder, its layout's `models_<layout>.ini` or a model that file lists is missing | `the track folder <folder> does not exist`, `the layout "<layout>" needs <file>`, `<file> lists no model`, `<kn5>: <Windows' error>` | none of the 31 installed tracks (the three above stop at the shader) |
| A model file (`.kn5`) of the track or a car that cannot be read, or is empty | `<kn5>: <error>`, `<kn5>: no node in the model` | none of the 191 installed cars that start |
| A part of the car's model the game needs: a detail level, the driver (`<file> is missing: the game cannot seat a driver without it`, `the driver model <file> has no <hand>`), the damage, mirrors, instruments, lights, tyres or brake discs | that part's own line | none |
| Another car of the session has no 3D model | `no 3D model of <car> (car <n>) in Assetto Corsa's folder` | none |
| The track's reflection picture cannot be made | Direct3D's call by name | none |

Not reasons (the Full view stays and a line is printed): your own car without a 3D model (no car is
drawn), no headset (the plain camera), YEBIS that does not start or fails a frame (drawn without it), no
ideal line, pit crew, crowds, start lights or ground shadow, AC's GUI that cannot be made. A car whose
physics data rustyAC refuses ends the program before any picture: 19 installed cars made for Custom
Shaders Patch's physics (`[HEADER] VERSION=extended-2`; `--csp` is for them) and 3 folders with no
`car.ini`. (Each installed car at Magione and each installed track with the Abarth 500, Task B1.)

### Multiplayer

| Option | Default | What it does |
|---|---|---|
| `--join <host:port>` | | Joins a Kunos acServer (its TCP port), as Assetto Corsa does. The server names the track and gives you a car. `--join ws://...` or `--join wss://...` goes through a WebSocket gateway next to the server (see "rustyac-gateway"). Without it, a start without `--car` and `--track` joins the server Content Manager wrote into race.ini. |
| `--name <name>` | your Steam name, else your Windows user name | Your driver name. |
| `--team <name>` | none | Your team. |
| `--password <text>` | none | The server's password. |
| `--guid <id>` | Steam's, else rustyAC's own | The player id to send. |
| `--offline` | | Never joins a server, whatever race.ini says. |
| `--no-steam` | | Does not ask Steam for your player id: rustyAC's own id is used (a random number made once, kept in `rustyac_net.ini`). |
| `--net-identity <file>` | `rustyac_net.ini` | Takes rustyAC's own player id from this file (a second player on one PC). |
| `--steam-achievements <on\|off>` | off | The game's Steam achievements, stats and Friends Leaderboard scores. They need Steam running. |
| `--chat <text>@<s>` | | Sends a chat line after this many seconds. Repeat it for more. |
| `--join-header <Name: value>` | | One more header of the WebSocket request. Repeat it for more. |
| `--tls-root <file.pem>` | | Trusts this certificate too for `wss://` (a gateway of your own). |
| `--net-tape <file>` | | Writes every message of the online session to this file at its end. Your player id and the password are blanked in it; names and chat lines are in it. **checks** |
| `--net-arrivals <csv>` | | Writes when every state of another car arrived, to measure delay. **checks** |

### AI and opponents

| Option | Default | What it does |
|---|---|---|
| `--ai-cars <n>` | | n cars in all: the others are copies of your car, each with Assetto Corsa's AI driver. Without a session in race.ini this is a race from the grid. |
| `--opponent <car>[:<skin>]:<ai\|parked\|auto\|file.ryin>` | | Another car: driven by the AI, parked, driven by the line follower, or by a recorded drive. Repeat it for more. Example: `--opponent bmw_z4_gt3:ai`. |
| `--ai-level <0..100>` | race.ini's, else 100 | How good the AI drivers are. |
| `--ai-aggression <0..100>` | race.ini's, else 0 | How aggressive they are. |
| `--ai-laps <n>` | race.ini's, else 5 | The race's laps as the AI drivers are told them (they fuel for them). |
| `--ai-drive` | | An AI driver drives your car from the start. While driving, Ctrl+C hands your car to one. |
| `--ai-at <s>` | | Hands your car to an AI driver after this many seconds. |
| `--no-race-cars` | | race.ini's other cars are left out. |
| `--stand-in-drivers` | | race.ini's other cars are driven by rustyAC's line follower, not the AI. **not AC** |
| `--focus <n>` | 0 | The car the camera is on at the start. 0: yours. |
| `--autodrive` | | On a track: a simple driver follows the track's AI line, with the automatic gearbox. For watching and for checks. Needs `--track`. **not AC** |
| `--cars <n>` | | n cars in all: the others are copies of your car driven by the line follower. **not AC** |
| `--drift-drive` | | On the drift track: a scripted driver that holds slides one way and the other. **checks** |
| `--drag-drive` | | A drag session as the game's test mode drives it: the AI drag driver drives your car too. **checks** |
| `--ai-seed <n>` | the clock | What the AI drivers' random numbers start from. **checks** |
| `--race-seed <n>` | the clock | What race.ini's draws start from (grip, wind, grid skins). **checks** |
| `--physics-threads <n>` | as the game: half the logical processors | Worker threads that step the cars. The result never depends on it. |

### Recording, replays and telemetry

| Option | Default | What it does |
|---|---|---|
| `--record <file>` | | Logs the inputs of every physics step into a file (`.ryin`). **not AC** |
| `--replay <file>` | | Drives from a recorded input file, or plays one of Assetto Corsa's own replays (`.acreplay`; the file names its track and cars). In the window the game's replay keys work: Ctrl+Space or P play and pause, Ctrl+S slow motion, Ctrl+F faster, Home back to the start. |
| `--replay-dir <dir>` | `replay` beside rustyac.exe | Where replays are saved (F10 in a replay). |
| `--save-replay <file>` | | Writes the session's replay to this file when the run ends. |
| `--no-ac-replay` | | Records no replay. |
| `--ghost <record\|play\|both\|off>` | race.ini's | The ghost car (the see-through car that drives your best lap again): keep the best lap, show the last one, both, or neither. Never on a server. |
| `--ghost-file <file>` | | Loads this `.ghost` file (one of the game's too). |
| `--ghost-advantage <s>` | 0 | The ghost runs this many seconds ahead. |
| `--ghost-dir <dir>` | `GhostCar` beside rustyac.exe | Where ghost cars are kept. |
| `--telemetry-dir <dir>` | `ctelemetry` beside rustyac.exe | Where your best lap's gear, speed and pedals are kept (a `.tc` file, as the game's comparative telemetry). Never on a server. |
| `--no-telemetry` | | Records no comparative telemetry. |
| `--no-shm` | | Does not publish the shared memory that telemetry apps read (`acpmf_physics`, `acpmf_graphics`, `acpmf_static`). |
| `--ai-record <dir>` | | Records your laps into an AI line, as the game's own tool does; the last lap is saved as `fast_lane.ai.candidate` in that folder. |

### VR, screens and input

VR headsets (OpenVR, Oculus), triple screens and TrackIR have no options of their own: rustyAC
follows Assetto Corsa's settings for them (`video.ini`, `oculus.ini`, `triple_screen.ini`), as the
game does. Set them in the launcher or in Content Manager.

| Option | Default | What it does |
|---|---|---|
| `--controls <ini>` | see `rustyac_controls.ini` below | The bindings file to use. |
| `--default-controls` | | Ignores controls.ini and uses the built-in Xbox pad and keyboard layout. |
| `--list-devices` | | Prints the detected devices and the active bindings, then stops. |
| `--controls-devices` | | For the launcher's controls window, which starts it: the devices' readings on the standard output, 20 times a second, until nobody reads them. |
| `--no-ffb` | force feedback on | No force feedback. Without it, as in Assetto Corsa, the bound wheel gets the car's force while it drives (turning it or pressing its pedals takes over from the keyboard or a pad), at the strength Assetto Corsa's own chain gives: the bindings' `[STEER] FF_GAIN` and `FILTER_FF`, `[FF_TWEAKS] MIN_FF`, the car's gain and yours (all set in the controls window), no cap; the wheel damped and the force shaped by the install's `system/cfg/assetto_corsa.ini` (`[FF_EXPERIMENTAL] DAMPER_MIN_LEVEL, DAMPER_GAIN, ENABLE_GYRO`, `[LOW_SPEED_FF]`) and Documents' `cfg\ff_post_process.ini`, read as Assetto Corsa reads them. Also `[RUSTYAC] FFB=0` in `rustyac_controls.ini`. |
| `--ffb-cap <percent>` | 100 (none) | No force stronger than this share of the wheel's own maximum (0 to 100): a stronger one is held there. rustyAC's old safety cap, always on, was 30. Also `[RUSTYAC] FFB_CAP` in `rustyac_controls.ini`. **not AC** |
| `--ffb` | | Does nothing: force feedback is on by default now (kept so that old command lines still start). |
| `--ffb-test` | | No car: the bound wheel (or a known wheel with no bindings) gets a constant force of 20 % of its strength to the left for 1.5 s, then to the right, then nothing; the console says what it sends at each moment. "Left" is AC's positive force, the one that pulls a wheel turned right back to the centre. Shows which way a wheel really turns for the car's force. |
| `--no-rumble` | | No rumble on the Xbox pad. |

### Where rustyAC keeps its files

| Option | Default | What it does |
|---|---|---|
| `--cfg-dir <folder>` | `cfg` beside rustyac.exe (the macOS app: `~/Library/Application Support/rustyAC/cfg`) | Where rustyAC keeps its own settings. The folder above it holds the rest of rustyAC's own files (setups, replays, ghosts, telemetry, results, screenshots) unless their own options name other folders. |
| `--documents <folder>` | `Documents\Assetto Corsa` | That folder instead of Assetto Corsa's Documents folder (its cfg, setups, replays). The launcher names its own. |

### Checks and developer tools

All **checks**: for the project's tests and for developers.

| Option | Default | What it does |
|---|---|---|
| `--help`, `-h`, `/?` | | Prints the list of options. |
| `--headless` | | No window. With `--replay` it runs the file as fast as possible, otherwise in real time with nobody driving. |
| `--duration <s>` | | Stops by itself after this many seconds. |
| `--realtime` | | With `--replay --headless`: keeps to the clock and publishes shared memory. |
| `--dump-states <file>` | | With `--replay --headless`: writes the car's state after every step. |
| `--physics-states <file>` | | With `--replay --headless`: writes every car's `CarPhysicsState` (the game's 0xb70-byte layout, the player's car first) after every step (Task C5i-b). |
| `--state-hash` | | With `--replay --headless`: prints a hash over every car's state of every step, and how long a step took. With `--video`: the same hash over the steps of the run. |
| `--drawn-frames <seed>` | | With `--headless`: Time Attack, Drift and Drag on drawn frames of uneven length. |
| `--bench-render` | | With `--headless`: also draws frames off screen and reports their rate. |
| `--bench-shot <png>` | | With `--headless --bench-render`: writes the last frame drawn to a PNG. |
| `--debug-view` | | A fast debug view that shows the physics, instead of Assetto Corsa's renderer. **not AC** |
| `--warp` | | Draws with Windows' software rasteriser: slow, but no graphics card is needed. |
| `--gpu-log <file>` | | Writes the Direct3D command log of the second frame. |
| `--render-seed <n>` | the clock while driving | What the picture's random numbers start from. |
| `--no-a2c` | | **not AC**, a diagnosis only: no alpha to coverage. Trees and fences turn into solid cards. |
| `--pose-out <file>` | | With `--screenshot`: also writes the car's state the picture is made from. |
| `--gui-do <commands>` | | Things done to the apps and menus before the first frame (clicks, keys, messages), `;` between them. |
| `--replay-script <list>` | | With `--replay` in a window: presses the replay's keys by the clock. Example: `--replay-script slow@2,pause@4,ffwd@5,stop@8`. |
| `--focus-script <list>` | | The camera's car keys by the clock. Example: `--focus-script next@2,previous@4,player@6`; also `track` (F3), `random` (F2), `onboard` (F5) and the views of `--camera` (`cockpit@10`, `chase@14`, `car0@18`). |
| `--new-session-at <s>` | | In a window: a new session after this many seconds. |
| `--next-session-at <s>`, `--restart-session-at <s>` | | The referee's two buttons, pressed after this many seconds. |
| `--ai-pit-at <s>` | | Calls the AI driver of your car (`--ai-drive`) in for a pit stop after this many seconds. |
| `--pit-key <key>@<s>` | | A key of the pit menu pressed after this many seconds: `left`, `up`, `right`, `down` or `drive`. |
| `--pit-click <control>@<s>` | | A click in the old mouse pit menu after this many seconds: `tyre:2`, `fuel_up`, `confirm` ... |
| `--audio-oracle-camera <cockpit\|chase\|trackside>` | | The place the sound is heard from, as the sound test tool sets it. |
| `--audio-script <log>` | | Another run's answers to the sound engine's state questions. |
| `--audio-live-page` | | The sound as the browser's live drive does it: no work for cars not there, no occlusion walk (`docs/platform_differences.md`). With `--sound-tape`: a check that the mix stays the same. |

### Options that only work together

- `--no-hud` and `--at` need `--screenshot` or `--video`.
- `--supersample`, `--free-camera`, `--lead-in`, `--flat-out`, `--show-lights`,
  `--show-damage` and `--pose-out` need `--screenshot`. `--flat-out-brake` needs `--flat-out`.
- `--layout` and `--autodrive` need `--track <name>`.
- `--state-hash`, `--dump-states`, `--physics-states` and `--realtime` need `--replay` and `--headless` (`--state-hash` also works with `--video`).
- `--video` does not go with `--headless` (`--screenshot` wins over it), and needs an even `--width` and `--height`.
- `--bench-render` and `--drawn-frames` need `--headless`; `--bench-shot` needs `--bench-render`.
- `--sound-tape` needs `--audio-wav`. `--replay-script` needs `--replay` in a window.
- `--record` with `--screenshot` needs `--autodrive` or `--flat-out` (somebody has to drive).
- `--hdr-levels` needs post-processing (`--post 1`). `--fxaa 1` and `--motion-blur` above 0 switch
  post-processing on by themselves.

## rustyac-launcher.exe

Assetto Corsa's launcher (its own pages, in a window), with rustyAC behind the Drive button.

| Option | Default | What it does |
|---|---|---|
| `--docs <folder>` | the launcher's own folder (the macOS app: `~/Library/Application Support/rustyAC`) | The player's folder: where the launcher keeps its settings, setups and personal bests. |
| `--ac-root <folder>` | `AC_ROOT`, else Steam's install | Assetto Corsa's folder. |
| `--game <exe>` | `rustyac.exe` beside the launcher | The program Drive starts. |
| `--game-arg <arg>` | | One more option handed to the game. Repeat it for more. |
| `--player-cfg <folder\|none>` | `Documents\Assetto Corsa\cfg` | Where missing settings files are first copied from. Only read. |
| `--player-name <name>` | your profile's name, else race.ini's driver name | Your driver name. |
| `--import-pbs [<folder>]` | | Copies the personal bests of an Assetto Corsa Documents folder into the launcher's own where they beat yours, then stops. |
| `--log <file>` | | Writes the launcher's log to this file. |
| `--script <file>` | | Runs a list of clicks and checks instead of waiting for you. **checks** |
| `--offscreen <w>x<h>` | | With `--script`: no window on screen (macOS: a borderless window off every screen, never the active app; the page's loads reach 127.0.0.1 only). **checks** |
| `--lobby <host:port>` | Kunos' lobby | Another server list for the online page. **checks** |
| `--transcript <requests> <out>` | | Answers a recorded list of the pages' requests into a file, without a window. **checks** |
| `--pure-ini` | | Reads and writes ini files with rustyAC's own code only. **checks** |
| `--fixed-host` | | With `--transcript`: fixed answers for what depends on the PC. **checks** |
| `--choose-files` | | Linux and macOS: shows the game-files chooser (the game's folder or zip, extra cars and tracks) even when a choice is remembered. |
| `--help`, `-h` | | Prints the list of options. |

What the game prints while you drive is kept in `logs\rustyac_log.txt` of the player folder (`--docs`; each start writes it anew). It names the graphics card and its driver, every Direct3D call that failed, and why a session was drawn in the simple view: the file to send with a report. **not AC**

On Linux the launcher (`rustyac-launcher`) first finds the game's files: `AC_ROOT` or `--ac-root`, else the choice
remembered in `~/.config/rustyAC/game_files.txt`, else Steam's install (Proton's too), offered with a
**Change…** (a folder or a zip of the game, read in place) and extra cars and tracks to lay over it. A full
install is checked against `required/base.json` beside the program; Drive checks the picked cars and track
(a DLC's list, else whether it loads).

## rustyac-gateway

A small server program that stands next to a Kunos acServer and carries the game's messages over
a WebSocket, for the browser page and for `rustyac.exe --join ws://...`. Every option with a value
can also be given as an environment variable: `GATEWAY_` and the option's name in capitals, with
underscores for the dashes (`GATEWAY_MAX_CLIENTS`). The command line wins. The log never holds a player id,
password, name or chat line.

| Option | Default | What it does |
|---|---|---|
| `--name <text>` | `gateway` | The name in the log lines. |
| `--listen <addr:port>` | `127.0.0.1:9601` | Where the gateway listens. |
| `--server <addr:port>` | `127.0.0.1:9600` | The acServer's TCP port. |
| `--udp-port <port>` | the TCP port | The acServer's UDP port. |
| `--origins <list>` | `http://127.0.0.1:*,http://localhost:*` | The sites whose pages may connect, with commas between them: `https://site.example`; `http://127.0.0.1:*` is any port; `*` is every site. A program that is not a browser is let in. |
| `--max-clients <n>` | 24 | The most players at once. |
| `--max-message <bytes>` | 4096 | The longest message taken (at least 64). |
| `--idle-timeout <s>` | 300 | A silent player is dropped after this many seconds. |
| `--ping-interval <s>` | 20 | How often the connection is pinged. |
| `--quiet` | | Fewer log lines. |
| `--check [addr:port]` | | Asks a running gateway whether it is well and stops (exit code 0 when it answers). |
| `--help`, `-h` | | Prints the list of options. |

## web_pack

Makes the pack of cars and tracks the browser page downloads, from your Assetto Corsa install
(`cargo run --release --manifest-path tools/web_pack/Cargo.toml -- <options>`). See
[web.md](web.md).

| Option | Default | What it does |
|---|---|---|
| `--config <file>` | `web/my_pack.toml` when it exists, else `web/preview.toml` | The list of cars and tracks to pack. |
| `--out <folder>` | `dist-web/preview` | Where the pack goes. |
| `--ac <folder>` | the install that is found | Assetto Corsa's folder. |
| `--dry-run` | | Checks the list and says what would be packed; writes nothing. |
| `--delta <manifest.json>` | | Writes only the files that are new or changed against that manifest of a live pack, plus the new manifest, into an empty `--out`. |
| `--required <folder>` | | Writes the native builds' required-files list instead of a pack: `base.json` (Kunos' cars and tracks without the DLCs), one `dlc_<Steam app>.json` per DLC (by the key in its models' headers) and `everything.json` (DLCs and mods too), paths and sizes only. Kunos' lists hold only what Steam ships: a car or layout whose files are not all in AC's depots is left out, and each list keeps only its own depot's files (`appmanifest_244210.acf`'s installed depots, read from Steam's `depotcache`). |
| `--exclude <file>` | `ignored/pack_exclude.txt` when it exists | Car and track ids (or `track/layout`) left out of the pack, one per line, `#` starts a comment; a line says so for each. Not applied to `--required`. |
| `--check <manifest.json>` | | Writes nothing: fails, naming each one, if the manifest lists an id of the exclude list. Run it on the live manifest before and after every pack update. |
| `--help`, `-h` | | Prints the options. |

## The server kit

The folder `server/`: two Kunos acServer instances with a gateway each, and the server panel, as
Docker containers. See [server/README.md](../server/README.md).

`server/make_server_pack.py` makes the folder of cars and tracks the servers need:

| Option | Default | What it does |
|---|---|---|
| `--ac <folder>` | `AC_ROOT`, else the usual Steam path | Assetto Corsa's folder. |
| `--out <folder>` | `dist-server` | Where the pack goes. |
| `--server <name>` | every server of the kit | Only this server's cars and track. Repeat it for more. |
| `--windows` | | Also copies `acServer.exe`. |
| `--all` | | Every car and track layout that acServer and rustyAC can run. |
| `--car <name>` | | Adds this car. Repeat it for more. |
| `--track <name>` | | Adds this track, or `track/layout`. Repeat it for more. |
| `--no-check` | | Skips rustyAC's check of the pack. |

`server/docker-compose.yml` reads these variables (from the shell, or from a file `.env` beside it):

| Variable | Default | What it is |
|---|---|---|
| `AC_PACK_DIR` | `/srv/rustyac/dist-server` | The folder `make_server_pack.py` made. |
| `AC_ADMIN_PASSWORD` | none: set it | The servers' admin password. Never kept in git. |
| `AC_PASSWORD` | empty | The password players need. |
| `GATEWAY_SRC` | `../crates/rustyac-gateway` | Where the gateway's source is. |
| `GATEWAY_BIND` | `127.0.0.1` | Where the gateways listen. `0.0.0.0` to reach them from the network. |
| `GATEWAY_ORIGINS` | `https://rustyac.example.com` | The sites whose pages may connect. |
| `GATEWAY_MAX_CLIENTS` | 12 | The most players of a gateway. |
| `SPA_GAME_PORT`, `SPA_HTTP_PORT`, `SPA_GATEWAY_PORT` | 9600, 8081, 9601 | The Spa server's ports. |
| `LAGUNA_GAME_PORT`, `LAGUNA_HTTP_PORT`, `LAGUNA_GATEWAY_PORT` | 9610, 8082, 9611 | The Laguna Seca server's ports. |
| `PANEL_PORT`, `PANEL_ROUTER_PORT` | 9680, 9681 | The server panel's ports. |
| `PANEL_DATA_DIR` | `/srv/rustyac/panel` | Where the panel keeps its data. |
| `PANEL_SITE_URL`, `PANEL_GAME_HOST` | empty | The site's address and the name players reach the servers by. |
| `PANEL_MAX_SERVERS` | 3 | The most servers the panel starts at once. |
| `CF_ACCESS_TEAM_DOMAIN`, `CF_ACCESS_AUD` | empty | The Cloudflare Access team domain and application tag the panel checks sign-ins against (see the kit's README). |
| `PANEL_GAME_PORTS`, `PANEL_HTTP_PORTS`, `PANEL_GATEWAY_PORTS` | 9620-9629, 9630-9639, 9640-9649 | The port ranges of the panel's servers. |

A server's container also reads `AC_SERVER` (the kit folder, default `spa`), `AC_PACK` (default
`/pack`) and `AC_CFG` (its settings folder); the compose file sets them.

## The browser page

### In the address

Put them after the page's address: `?car=bmw_z4_gt3&track=ks_laguna_seca&go=1`.

| Parameter | Default | What it does |
|---|---|---|
| `?car=<folder>` | the page's choice | The car picked when the page opens. |
| `?track=<folder>` | the page's choice | The track. |
| `?layout=<name>` | the track's first | The track's layout. |
| `?go=1` | | Starts the drive without a click. |
| `?spawn=<hotlap\|pit\|start>` | the page's choice (`pit` online) | Where the car starts. |
| `?autodrive=1` | | A line follower drives. |
| `?backend=<full\|webgl>` | the page's setting | `full`: Assetto Corsa's own renderer (needs WebGPU). `webgl`: the debug picture on WebGL2. |
| `?graphics=<preset>` | the page's setting | `low`, `medium` or `high`, then single settings if you like: `?graphics=high,VIDEO/SHADOW_MAP_SIZE=1024`. It is kept. |
| `?tex=<px>` | 0: as stored | Smaller textures, for example `512`. |
| `?msaa=<n>` | 4 | Anti-aliasing samples of the debug picture. 1: none. |
| `?sound=0` | on | No sound. |
| `?launcher=0` | on | The plain page instead of Assetto Corsa's launcher. |
| `?pack=<folder>` | `preview/` | Another pack of cars and tracks on the site. |
| `?join=<server>` | | Joins this server of the site's list. |
| `?name=<text>` | the name you typed last, else `rustyAC driver` | Your driver name online. |
| `?password=<text>` | | The server's password. |
| `?mpcar=<folder>` | any free car | The car to ask the server for. |
| `?cars=<m>` | 0 | Online: up to this many metres away, other cars are drawn as models. |
| `?sessions=<list>` | | The sessions, as `--sessions` of rustyac.exe (`p10,q5,r3`). |
| `?set=<list>` | | Controls values for this visit only: `?set=X360.SPEED_SENSITIVITY=0,KEYBOARD.STEERING_SPEED=3`. |
| `?nocontrols=1` | | Does not use the kept Controls settings. |
| `?nocache=1` | | Keeps nothing of the pack in the browser's storage. |

For the project's tests (**checks**):

| Parameter | What it does |
|---|---|
| `?seed=<n>` | What the random draws start from (default: the clock). |
| `?selftest=<steps>`, `?keys=<list>`, `?hold=<list>` | Drives a number of steps by itself, with these keys pressed or held, and reports. |
| `?guido=<commands>` | Things done to the apps and menus first, as `--gui-do` of rustyac.exe. |
| `?fullproof=<n>`, `?fullgui=<commands>` | Draws fixed frames with Assetto Corsa's renderer for a comparison with the desktop program. |
| `?dragdrive=1` | The AI drag driver drives your car too. |
| `?soundtape=<n>` | Keeps a tape of the sound's inputs. |
| `?arrivals=1` | Records when every state of another car arrived. |
| `?server=<address>`, `?servercars=<list>`, `?servertrack=<name>`, `?serverpass=1` | A server named in the address instead of the site's list. Only on this computer. |
| `?ondemand=<address>` | The address of a server panel's router. Only on this computer. |
| `?testfolder=<path>` | The Assetto Corsa folder without the folder picker. |
| `?testimport=<url>,<url>` | Cars and / or tracks added over the pack or the folder without the pickers (Task W5): a folder over HTTP (`serve.py`'s folder listing), or a zip (a URL ending `.zip`). |
| `?font=selawik` | The launcher's text in the Selawik font. |

### On the page

- **Where the cars and tracks come from**: the site's pack, or your own Assetto Corsa folder
  (Open folder; the browser asks for permission, nothing is uploaded).
- **Car, track, start place, automatic gearbox**, then **Drive**.
- **Settings** (the gear tile under Drive): Assetto Corsa's own Video, Audio, Profile and General
  pages. What a browser decides for itself (resolution, full screen, vertical sync) is greyed out.
- The **rustyAC** tab of Settings (during a drive: the gear at the bottom right, or O):
  - full screen;
  - sound volume and mute;
  - the picture: Full (Assetto Corsa's own renderer) or Debug;
  - the graphics preset (Low, Medium, High, Custom) and its single settings;
  - controls: load your own `controls.ini`, or reset; keyboard and pad sensitivity; the key list;
  - the downloaded data: what is kept in the browser, and buttons to clear it;
  - Copy diagnostics.
- **Multiplayer**: the server, the car, your name, the password, then Join.

## cfg\rustyac.ini

rustyAC's own settings file, in the folder of `--cfg-dir` (default: `cfg` beside rustyac.exe; the macOS app: `~/Library/Application Support/rustyAC/cfg`).
You make it yourself; two keys are read.

| Key | Default | What it does |
|---|---|---|
| `[STEAM] ACHIEVEMENTS` | 0 | 1: the game's Steam achievements, stats and Friends Leaderboard scores are on. `--steam-achievements on` or `off` wins. |
| `[CSP] ENABLED` | 0 | 1: Custom Shaders Patch mode, as `--csp`. |
| `[CSP] CORE` | 0 | 1: with CSP mode, CSP's own physics core, as `--csp-core` (experimental). |

Two more files of rustyAC's own sit beside the program and are not for editing by hand:
`rustyac_net.ini` (your own player id, made once) and `rustyac_controls.ini` (bindings saved by
rustyAC; yours to edit). Once the launcher's controls window has been opened, the newer of it and the
window's `cfg\controls.ini` counts, with and without the launcher; "bindings from ..." at the start says which and why, and the
`[RUSTYAC...]` sections come from `rustyac_controls.ini` either way. `--controls` wins over both, and
both win over Assetto Corsa's own controls.ini.

## Environment variables

| Variable | What it does |
|---|---|
| `AC_ROOT` | Assetto Corsa's folder, when it is not where Steam says. Read by rustyac.exe, the launcher and the tools. |
| `LIBOVR_DLL_DIR` | The folder of the Oculus runtime's `LibOVRRT64_1.dll`, when it is not found by itself. |
| `CF_ACCESS_HOST`, `CF_ACCESS_CLIENT_ID`, `CF_ACCESS_CLIENT_SECRET` | A Cloudflare Access service token for `--join wss://...`: sent only over `wss://` and only to that host. |
| `GATEWAY_NAME`, `GATEWAY_LISTEN`, `GATEWAY_SERVER`, `GATEWAY_UDP_PORT`, `GATEWAY_ORIGINS`, `GATEWAY_MAX_CLIENTS`, `GATEWAY_MAX_MESSAGE`, `GATEWAY_IDLE_TIMEOUT`, `GATEWAY_PING_INTERVAL` | The gateway's options (see "rustyac-gateway"). |
| `RUSTYAC_WGPU_ADAPTER` | In the builds that draw with wgpu: `gpu` or `swiftshader`. **checks** |
| `RUSTYAC_MATH` | Which maths functions are used. Default: the game's own (its `MSVCR120.dll`), or rustyAC's exact copy of them when the DLL is missing. `pure`: the copy. `no-dll`: as if the DLL were missing. `std`: the standard library's; results then differ from the game's in the last digits. **checks** |
| `RUSTYAC_PROOF_RUN` | Set by the proof scripts: rustyac.exe then refuses to start without `--cfg-dir` and `--documents`, and never asks Steam. **checks** |
| `RUSTYAC_AUDIO_VERBOSE` | More lines from the sound engine. **checks** |
| `RUSTYAC_GAME_FILES` | A file in the launcher's `game_files.txt` form (`root=`, `extra=` lines): the game reads its files from that folder or zip (no `root=`, as the Windows launcher writes it: the install the game finds itself) with the extra cars and tracks laid over it. The launcher sets it when the choice needs it. The Windows launcher reads its extras from it too when it is set (a proof's own file; else `%APPDATA%\rustyAC\game_files.txt`, never in a proof run, Task W5). Without it (and without `AC_ROOT`, or with `AC_ROOT` inside the pack), a tester's pack beside the program, `rustyAC-test-pack.zip`, is the game's files, unasked and unchecked (`docs/platforms.md` 13.6). |
| `RUSTYAC_TEST_SLOW_ANSWER` | `<request>:<ms>` (`listspecialevents:6000`): the launcher answers that request this much later, as a slow disk does. **checks** |
| `RUSTYAC_DISPLAY_MODES` | The launcher's list of display sizes, fixed (`1920x1080,1280x720`). **checks** |
| `RUSTYAC_AUTODRIVE_STUCK` | `--autodrive`: below this speed (m/s, default 1) a car that has moved counts as standing while the gas is down; 3 s of it and it goes back to the track. The proofs' drives use 1; C5l's timing runs use 4 (a car beached on full lock crawls at 2 m/s). **checks** |
| `RUSTYAC_ROW_DUMP`, `RUSTYAC_ALSO` | What a replay that differs from its recording prints. **checks** |
| `CSP_CORE_TRACE` | A file: on CSP's core (`--csp --csp-core`, and `csp_oracle`'s port) every force, torque, body, joint and world step of CSP's core as one line, to compare with CSP's own (Task C5i-b). **checks** |
| `RUSTYAC_EMBREE_LIB` | Building: the folder Embree is built into and linked from, instead of `<target>/embree-3.13.4-mt` (CI points every target folder at one). **checks** |
| `RUSTYAC_FW1_GLYPHS` | A file to dump every drawn letter into. **checks** |
| `RENDER_ORACLE_TEXTURE_DATA` | 1: the graphics log hashes a texture again after each upload. **checks** |
| `RUSTYAC_DIAG_DRAW_ONE_CAR`, `RUSTYAC_DIAG_NO_CUBE_MIPS`, `RUSTYAC_DIAG_FINISH_SPIN` | 1: diagnosis switches of the renderer (only your car is drawn; no smaller copies of the reflections; wait for the frame without yielding). **not AC**, **checks** |
| `RUSTYAC_DIAG_POISON_TARGETS` | 1: every new render target starts filled with NaN instead of what the driver hands out, so a pass that reads a target before anything wrote it shows in the picture (issue #4's three Time Attack sessions: the same bytes with and without it). **not AC**, **checks** |
| `RUSTYAC_D3D_DEBUG` | 1: Direct3D's debug layer (Windows' optional feature "Graphics Tools"); what it says is printed after each frame as `D3D11 ...` lines. **not AC**, **checks** |

`USERPROFILE` and `USERNAME` are Windows' own: rustyAC reads them to find your Documents folder
and your default driver name.
