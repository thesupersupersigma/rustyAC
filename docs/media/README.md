# The README's pictures (Task D2)

## Resume here

- D2 Resume 4 (2026-12-11) done: the Spa videos again as `*_v3` with `--no-hud` (Super's choice: the
  picture alone) and `--ai-seed 0`; why two runs of the same race differed (the AI seed is the clock's,
  no camera option touches the physics); the ten gallery and hero pictures again as `*_v3` with
  `--lead-in 4`; `web_laguna_full_v3` from the browser build. The exit crash one of the two full-length README runs
  had (below) is FMOD's, found in Task B5. Left for later as in Resume 2: mod content in the clips, a crash with
  sparks, a pit stop, the setup screen, the launcher in use, the browser build.

## Resume 3: what the game does in its first second

Checked against the game's code; nothing in the port differed, so nothing in it was changed:

- **Exposure.** YEBIS's auto exposure starts every session at 1.0 and moves at most 8 stops a second
  (`AutoExposure`, the game's `CTextureLuminanceManage::UpdateFrame` 0x140433230 and `UpdateAutoExposure`).
  It moves by the frame time the game hands it: `YebisPP::updatePPCameraValues` 0x14002bcc0 stores its `dt`
  as `pp.dt`, and `updatePP` 0x14002c270 passes that to `SetRenderSceneParameters`. So the game's own first
  frames are bright too, until the eye has adapted: about 2 s at 1/60 s a frame. The render oracle's eye case
  (Resume 1) is IDENTICAL on both sides from frame 1 on with that clock. Not traced: the frame time the game's
  main loop gives the very first frame after loading.
- **`LAB_TEXT`** (Performance Delta): `PerformanceMeterApp::render` 0x140303090 draws the form
  (`CarLabel::render`) before it sets the label's text, so in the game too the first frame an app is drawn
  shows the label's name. The port does the same (GUI oracle sequence `app_delta`).
- **The Realtime app's gaps** (-78.4, -159.3, -238.1 on the grid): `getTimeDifferenceOnSpline` 0x1400d3860
  divides the distance by the car's speed, floored at 0.1 m/s. Standing on the grid, 7.84 m reads 78.4 s.
  **Its empty black rows**: `FormRealTimeTiming::render` 0x14032cda0 always draws the dark background of
  seven rows and three last laps, filled or not. Both as the game (GUI oracle sequence `app_realtime`
  plays the grid and the start).
- **The chase camera before the TV camera**: the old command's `--focus-script track@0`. The camera changed
  at the first frame, and the eye adapted from the chase view's exposure to the TV camera's 30.

So the videos now start after the picture has settled: `--video --at <s>` (new in D2 Resume 3) draws the
race from its start but writes frames from `<s>` on. `--duration` and `--focus-script` still count from the
session's start, and the sound starts at the first written frame. The state hash is the same with and
without `--at` (`3670c30f512eb9b0`, 2132 steps: the 488 GT3 at Laguna Seca, `--autodrive --duration 5`).

The same holds for `--screenshot`: with no `--lead-in` it draws one frame, so the eye never adapts.
`--lead-in 1` is still a quarter too bright (Spa, the F2004 at 12 s: mean brightness 122 against about 96
with 2 to 8 s). The README stills and Part 3's ten site pictures used `--lead-in 1`; the `renderer_core_*`
pictures below use `--lead-in 4`.

## Resume 1: why the first video looked bright and blurred

The video's run did use `--graphics max` (`video.sh` passes it; the log says "--graphics max: the built-in
settings"), but not the stills' `--cube-size 2048 --aa 8`. Neither was the cause. Two faults of rustyAC's
own camera code, both the same for `--video`, the window and `--screenshot`:

- **Blur**: AC's track (TV) cameras set the scene camera's depth of field, and every other camera sets its
  `dofFactor` to 0 every frame (`CameraOnBoard::update` 0x1400c9ea0, `CameraDrivableManager`'s five views,
  `CameraCarManager::update` 0x1400c47d0). rustyAC did not, so after the video's first shot (a TV camera)
  the cockpit kept the TV camera's focus, tens of metres away: the dash was out of focus.
- **Brightness**: every game camera writes its exposure on the scene camera every frame: the cockpit the
  car's `ONBOARD_EXPOSURE`, the chase, bonnet and bumper views its `OUTBOARD_EXPOSURE`, the dash view
  dash_cam.ini `EXP`, the car's own cameras theirs, the track and start cameras 30. rustyAC kept
  `Camera::Camera`'s 40 in every view. The auto exposure aims at `exposure / 30 x TARGET`, so the 488 GT3's
  cockpit (12) was 3.3 times too bright and its chase view (30) 1.33 times: the white track and the
  blown-out cockpit. Fixed in `fix(render)` (D2 Resume 1).
- **Eye adaptation itself**: the same as the game's. Render oracle, the 488 GT3 at Laguna Seca, the chase
  view for 30 frames then the cockpit (`--view-at 30:onboard`), 240 frames at 1/60 s with YEBIS, glare 5,
  quality 5 and light shafts: command log and pixels IDENTICAL in all 240 frames (frames 1, 60, 120 and 180
  after the switch dumped whole). The oracle leaves 40 on both sides, which is why no proof had seen the
  exposure fault (`docs/port/proof_honesty.md`). So no player setting (exposure.ini, another filter) was
  needed: the videos use AC's default filter and exposure.
- **The bitrate**: `--max-mb 9.5` held 28 s of 1080p60 to 2.7 Mbit/s. `video.sh --crf` now encodes with
  x264 slow at a quality setting; CRF 21 gives about 15 Mbit/s here.
- `--video` frame against `--screenshot` of the same moment (the 488 parked at Laguna Seca, 5 s, cockpit
  after a track camera): the same picture (luma 91.5 / 92.3, PSNR 36 dB, which is H.264 at CRF 16). The state
  hash with and without `--video` stays `9ab010537611f85e` (3121 steps).

Every file here is rustyAC's own output with Kunos cars and tracks; the one exception is the left half
of the proof picture, which is the game's own frame and says so. Committed media stay small: a file in
git stays in its history for good (all of them together: see the table).

Shared by the commands below, from the repository's root in Git Bash (`target/release/rustyac.exe` built
with `cargo build --release -p rustyac-game --bin rustyac`; ffmpeg on the PATH):

    D=re/scratch/taskD2   # a scratch folder: cfg/ and docs/ start empty (rustyAC's defaults, driver "Player")
    COMMON="--graphics max --cube-size 2048 --aa 8 --motion-blur 0 --supersample 2 --documents $D/docs --no-steam"

| File | Size | What |
|---|---|---|
| `logo.webp` | 17 KB | the site's logo, 640 px wide, on GitHub's dark background (its grey subtitle vanishes on white otherwise) |
| `proof_spa.webp` | 124 KB | render proof case `ry6_03`: the game's frame and rustyAC's, with the numbers that case gave |
| `shot_cockpit.webp` | 99 KB | the 488 GT3's cockpit at Laguna Seca, the dash working (1920 x 1080) |
| `shot_race.webp` | 266 KB | the start of a 9-car race at Laguna Seca, chase view of car 5 |
| `shot_launcher.webp` | 90 KB | AC's launcher (its video settings page, high settings) in rustyAC's launcher window |
| `shot_hud.webp` | 182 KB | the race with AC's HUD and apps, at 1920 x 1080 |
| `video_poster.webp` | 180 KB | a frame (10 s) of the Spa README video (until the video's own address replaces it) |
| all seven | 958 KB | (under the task's 3 MB) |

Since fa47bbd5 the README shows only `logo.webp` and `proof_spa.webp` (and the video, by its upload address).
**Not used by anything any more** (Super removes them): `shot_cockpit.webp`, `shot_race.webp`,
`shot_launcher.webp`, `shot_hud.webp`, `video_poster.webp`. Their commands stay below until then.

## How each was made

**logo.webp** (the site's `src/assets/logo.png`, read only):

    ffmpeg -f lavfi -i color=0x0d1117:s=640x354 -i ../rustyACSite/src/assets/logo.png -filter_complex "[1]scale=640:354[l];[0][l]overlay" -frames:v 1 -c:v libwebp -q:v 90 -compression_level 6 docs/media/logo.webp

**proof_spa.webp**: one render proof case run again by the render oracle (it waits for the shared proof
lock), the game's frame (`acs.exe`'s renderer) left, rustyAC's right, both on WARP, and under them the
case's own numbers (pixels that differ, Direct3D 11 calls compared). Only an IDENTICAL case makes a picture.

    bash tools/media/proof_picture.sh docs/media/proof_spa.webp ry6_03

`ry6_03` is the F2004 at Spa in the chase view with YEBIS post-processing, depth of field and light shafts
(`tools/proofs/render_list.txt`). Spa's `skins/default` in this install replaces one texture, the flag
`flag_8.dds`; everything else in view is Kunos'.

**shot_cockpit.webp, shot_race.webp** (Laguna Seca has no track skins folder):

    target/release/rustyac.exe --car ks_ferrari_488_gt3 --track ks_laguna_seca --no-race-ini --autodrive --at 14 --lead-in 1 --camera cockpit --no-hud --width 1920 --height 1080 $COMMON --cfg-dir $D/cfg --screenshot $D/shots2/cockpit.png
    target/release/rustyac.exe --car ks_ferrari_488_gt3 --track ks_laguna_seca --ai-cars 9 --ai-drive --at 24 --lead-in 1 --focus 5 --camera chase --no-hud --width 1920 --height 1080 $COMMON --cfg-dir $D/cfg --screenshot $D/shots2/race.png

**shot_hud.webp**: the same race 40 s in, at 1920 x 1080 without supersampling (so the HUD has the size a
player sees at 1080p), with a cfg folder whose `acos.ini` (written by a first run of rustyAC) shows six apps
where they do not overlap: on all four desks `VISIBLE=1` for `REAL_TIME_APP`, `PERF_METER`, `AC_ESSENTIALS`,
`TYRES_APP`, `PEDALS` and `KSMAP`, their `POSX`/`POSY` the first video's scaled by 0.75 (`$D/cfg_hud1080`).

    target/release/rustyac.exe --car ks_ferrari_488_gt3 --track ks_laguna_seca --ai-cars 9 --ai-drive --at 40 --lead-in 2 --camera chase --width 1920 --height 1080 --graphics max --cube-size 2048 --aa 8 --motion-blur 0 --documents $D/docs --no-steam --cfg-dir $D/cfg_hud1080 --screenshot $D/shots2/hud.png

**shot_launcher.webp**: `rustyac-launcher.exe` off screen with a script (`tools/media/launcher_shot.txt`),
a time limit, and a scratch player folder whose `cfg/launcher.ini` is the game's `cfg/launcher.ini` (its
`[WINDOW] VERSION`, so the launcher's "Version Mismatch" box never comes up) plus `LANGUAGE=en` (so the
first-run wizard does not either). The video settings page shows no car or track list (the lists would show
the install's mods) and no player name. Its `cfg/video.ini` (the launcher writes one at its first run, every
slider at its lowest) is set to high values first: `WORLD_DETAIL=5`, cube map 2048 with 6 faces, `SMOKE=5`,
mirror 1024, `DOF=5`, `QUALITY=5`, `HEAT_SHIMMER=1`, `AASAMPLES=4` (the launcher's highest: its slider
offers 1, 2 and 4), `ANISOTROPIC=16`, `SHADOW_MAP_SIZE=4096`, `FULLSCREEN=0`. At 1920 x 1080 the page has
no red line at the right edge (the 1600 x 900 one had).

    mkdir -p $D/launcher/docs/cfg && cd $D/launcher
    tr -d '\r' < "$AC_ROOT/cfg/launcher.ini" | sed 's/^VERSION=2$/VERSION=2\nLANGUAGE=en/' > docs/cfg/launcher.ini
    timeout 120 <repo>/target/release/rustyac-launcher.exe --docs "$(cygpath -w $PWD/docs)" --script "$(cygpath -w <repo>/tools/media/launcher_shot.txt)" --log launcher.log --offscreen 1920x1080

The four PNGs to WebP:

    ffmpeg -i <shot>.png -vf scale=1920:-2 -c:v libwebp -q:v 80 -compression_level 6 docs/media/shot_<name>.webp

**video_poster.webp** (not used any more) and the videos. None is committed: GitHub plays a README video
only from its own upload address, so Super uploads one and its address goes on the line under the README's
`<!-- VIDEO -->` comment. All are H.264 (x264 slow) with
AAC sound, BT.709, `+faststart` (they start playing before they have loaded), in `ignored/video/readme/`:

| File | What | Length | Size, bitrate |
|---|---|---|---|
| `rustyac_readme_spa_v3.mp4` | **for the README** (D2 Resume 4): the `_v2` shots with no HUD at all (no apps, banner, virtual mirror or arrows) and a fixed AI seed; the cockpit's dash is the one instrument in view | 20 s | 36.9 MB, 15.5 Mbit/s (two-pass) |
| `rustyac_site_spa_v3.mp4` | **for rustyac.com** (D2 Resume 4): the same, and from 45 s the TV cameras along Les Combes | 35 s | 33.3 MB, 8.0 Mbit/s (two-pass) |
| `rustyac_readme_spa_v2.mp4` | **for the README** (D2 Resume 3): the same Spa race on lap 1, from 25 s on: a TV camera at Eau Rouge as the pack comes down from La Source, the chase view of the Z4 GT3 through Eau Rouge, the cockpit up Raidillon and the Kemmel straight | 20 s | 36.9 MB, 15.3 Mbit/s (two-pass) |
| `rustyac_site_spa_v2.mp4` | **for rustyac.com** (D2 Resume 3): the same, and from 45 s a TV camera at Les Combes, where the cars are side by side | 35 s | 33.3 MB, 7.8 Mbit/s (two-pass) |
| `rustyac_readme_spa.mp4` | for the README: the BMW Z4 GT3 at Spa in a field of Kunos GT3 cars (track camera at the start, chase from 7 s, cockpit from 14 s) | 20 s | 36.9 MB, 15.5 Mbit/s (CRF 21) |
| `rustyac_site_spa.mp4` | for rustyac.com: the same race, track, chase, cockpit, track | 35 s | 125.3 MB, 30.0 Mbit/s (CRF 14) |
| `rustyac_readme.mp4`, `rustyac_site.mp4` | the same at Laguna Seca with nine 488 GT3s (`--sun -40`) | 20 s, 35 s | 31.4 MB at 13.2 Mbit/s; 125.8 MB at 30.2 Mbit/s |

The Spa grid is every Kunos GT3 car of this install and the 458 GT2: car 0, on pole, the 911 GT3 R 2016
(AI), then the 488 GT3, Huracán GT3, 650S GT3, Mercedes-AMG GT3, **the Z4 GT3 (slot 5, `--focus 5`: every
camera follows it)**, GT-R GT3, SLS GT3, MP4-12C GT3 and 458 GT2. rustyAC has no option for the player's
grid slot, so the Z4 is a focused AI car rather than car 0. Spa's `skins/default` replaces one flag texture.
At the start AC shows its focus banner ("Driver 5, BMW Z4 GT3, TV 1, Position : 6"): default names only. The Spa pair
was made again in D2 Resume 2 after the banner's camera name was fixed (it read `CAMERA_DESCRIPTION`); the Laguna
Seca pair has no banner (no focus change), so it stayed.

    GRID="--car ks_porsche_911_gt3_r_2016 --track spa --opponent ks_ferrari_488_gt3:ai --opponent ks_lamborghini_huracan_gt3:ai --opponent ks_mclaren_650_gt3:ai --opponent ks_mercedes_amg_gt3:ai --opponent bmw_z4_gt3:ai --opponent ks_nissan_gtr_gt3:ai --opponent mercedes_sls_gt3:ai --opponent mclaren_mp412c_gt3:ai --opponent ferrari_458_gt2:ai --ai-drive --focus 5"
    QUALITY="--cube-size 2048 --aa 8 --motion-blur 0 --cfg-dir $D/cfg_hud --documents $D/docs"
    bash tools/media/video.sh ignored/video/readme/rustyac_readme_spa.mp4 --crf 21 -- $GRID --race-start-in 2 --duration 20 --focus-script "track@0,chase@7,cockpit@14" $QUALITY
    bash tools/media/video.sh ignored/video/readme/rustyac_site_spa.mp4 --crf 14 -- $GRID --race-start-in 2 --duration 35 --focus-script "track@0,chase@8,cockpit@17,track@26" $QUALITY
    ffmpeg -ss 10 -i ignored/video/readme/rustyac_readme_spa.mp4 -frames:v 1 -vf scale=1920:-2 -c:v libwebp -q:v 78 -compression_level 6 docs/media/video_poster.webp

The Laguna Seca pair: `--car ks_ferrari_488_gt3 --track ks_laguna_seca --ai-cars 9 --ai-drive --sun -40` in
place of `$GRID`, the same shots and CRFs.

The `_v2` pair (D2 Resume 3): the race runs from its start, the file from 25 s (the exit of La Source on lap 1).
The TV camera is on from 20 s, so the eye has adapted to it before the first written frame. The frame-0
check (`re/scratch/taskD2/r3/frame0.sh`: the mean brightness of frames 0 to 119 against frame 120) gave
-2.4 % to +2.5 % (README copy) and -4.2 % to +2.5 % (site copy); frame 0 is saved beside each file as
`<name>_frame0.png`.

    bash tools/media/video.sh ignored/video/readme/rustyac_readme_spa_v2.mp4 --max-mb 37.5 -- $GRID --race-start-in 2 --at 25 --duration 45 --focus-script "track@20,chase@29.5,cockpit@33" $QUALITY
    bash tools/media/video.sh ignored/video/readme/rustyac_site_spa_v2.mp4 --max-mb 35 -- $GRID --race-start-in 2 --at 25 --duration 60 --focus-script "track@20,chase@29.5,cockpit@33,track@45" $QUALITY

Two runs of the same race were not the same race (at 25 s the Z4 fifth in one, sixth in the other). D2
Resume 4 found why: a live run, and so a `--video` run, takes the AI drivers' seed from the clock
(`desktop.rs`, `setup.ai.seed` and the referee's seed; only `--screenshot` and `--headless` take 0), as the
game's `rand()` does. No race.ini is read here (no wind, no grip draw), so `--race-seed` plays no part. The
state hash of the race over 30 s (9995 steps, `re/scratch/taskD2/r4/hash.sh`, 640 x 360):

| Run | Options | State hash |
|---|---|---|
| a1, a2 | the same options, no seed | `97dab9c1fb5410b7`, `92c5781daa3f86d3` |
| b1, b2 | `--ai-seed 0 --race-seed 1` | `87504609b4441647` both |
| c | b, the camera list `chase@0` | `87504609b4441647` |
| d | b, no camera list, `--camera cockpit` | `87504609b4441647` |

So no camera option changes the physics, and `--ai-seed 0` makes the race the same every time.

The `_v3` pair (D2 Resume 4): `$GRID` plus `--ai-seed 0`, `$QUALITY` plus `--no-hud`, the `_v2` shots. With
the seed the race is another draw than `_v2`'s; the pack is still together through Eau Rouge and side by
side along Les Combes. Frame 0 check: -1.9 % to +7.8 % (README copy) and -1.5 % to +8.2 % (site copy), none
outside 10 %. Beside each file: `<name>_frame0.png`, `_tv.png` (2 s), `_chase.png` (6 s), `_cockpit.png` (14 s).

    bash tools/media/video.sh ignored/video/readme/rustyac_readme_spa_v3.mp4 --max-mb 37.5 -- $GRID --ai-seed 0 --race-start-in 2 --at 25 --duration 45 --focus-script "track@20,chase@29.5,cockpit@33" $QUALITY --no-hud
    bash tools/media/video.sh ignored/video/readme/rustyac_site_spa_v3.mp4 --max-mb 35 -- $GRID --ai-seed 0 --race-start-in 2 --at 25 --duration 60 --focus-script "track@20,chase@29.5,cockpit@33,track@45" $QUALITY --no-hud

**The crash at the end (found in Task B5).** The first README `_v3` run wrote all 1200 frames and the WAV,
then `rustyac.exe` stopped with an access violation in FMOD 1.08.12 (fmod64.dll +0x8fc37) while the sound
was torn down; `video.sh` then stopped without joining the file. It is FMOD's own bug in the clock-less
WAV setup `--video` uses, known from the sound proof (`docs/port/leftovers.md`, the FMOD row); a player's
sound card output never runs it. Since B5 such a run ends with FMOD's release alone (rarer), and `video.sh`
joins the file anyway, with a WARNING, when the crash comes after the frames and the WAV are written.

## The site's new pictures (Part 3, not committed here)

Written to `..\rustyACSite\assets-src\media\screenshots\` as WebP under new names (`<old name>_v2.webp`);
a site task swaps them in. Each is the October picture's subject and pose (`assets-src/media/README.md` of
the site), now with YEBIS post-processing (`--graphics max`), at 3840 x 2160 drawn at twice that and
averaged down, except `og_burnout_v2` at the share image's 2400 x 1260. All ten drawn again in Resume 1
after the camera exposure fix (the two burnout pictures of the first session were too bright). Spa's `skins/default` replaces one
flag texture (`flag_8.dds`), Monza's two (`Flag_3.dds`, `flag_8.dds`); Laguna Seca has no skins folder.

    SITE="--graphics max --cube-size 2048 --aa 8 --supersample 2 --documents $D/docs --cfg-dir $D/cfg --no-steam"
    K="--width 3840 --height 2160"
    # each: target/release/rustyac.exe <options> $SITE --screenshot <name>.png, then
    # ffmpeg -i <name>.png -c:v libwebp -q:v 88 -compression_level 6 <name>_v2.webp

| New file (site folder) | Replaces | Options (before `$SITE`) |
|---|---|---|
| `hero_burnout_v2.webp` (1.8 MB) | `hero_burnout` | `--car ks_ferrari_f2004 --track spa --no-race-ini --flat-out --flat-out-brake 0.6 --no-auto-clutch --at 5 --lead-in 5 $K --motion-blur 0 --no-hud --free-camera 5,0.5,3/0,0.5,-1/50` |
| `og_burnout_v2.webp` (0.8 MB) | `og_burnout` | the same with `--width 2400 --height 1260 --free-camera 5,0.5,3/-0.9,0.7,0.2/50` |
| `gallery_f2004_spa_chase_v2.webp` (1.1 MB) | `gallery_f2004_spa_chase` | `--car ks_ferrari_f2004 --track spa --no-race-ini --autodrive --at 21.6 --lead-in 1 $K --no-hud --motion-blur 4` |
| `gallery_f2004_spa_trackside_v2.webp` (1.7 MB) | `gallery_f2004_spa_trackside` | `--car ks_ferrari_f2004 --track spa --no-race-ini --autodrive --at 19 --lead-in 1 $K --no-hud --motion-blur 0 --free-camera 4,0.7,11/0,0.5,0/22` |
| `gallery_f2004_cockpit_v2.webp` (1.0 MB) | `gallery_f2004_cockpit` | `--car ks_ferrari_f2004 --track spa --no-race-ini --autodrive --at 21.6 --lead-in 1 --camera cockpit $K --no-hud --motion-blur 0` |
| `gallery_night_lights_v2.webp` (1.5 MB) | `gallery_night_lights` | dusk, not night (plain AC's sun stops at the end of the day: `--sun` 95 and 110 draw the same as 80), from behind with the lights on and the camera turned away from the sun (at `--sun 86` facing it, glare washed the picture out): `--car bmw_1m --track spa --no-race-ini --sun 80 --show-lights --autodrive --at 12 --lead-in 1 $K --no-hud --motion-blur 0 --free-camera -3.5,0.9,-7/0,0.6,0/40` |
| `gallery_heavy_clouds_v2.webp` (1.7 MB) | `gallery_heavy_clouds` | `--car ks_ferrari_f2004 --track spa --no-race-ini --autodrive --at 30 --lead-in 1 --camera chase2 --weather 7_heavy_clouds --sun 30 $K --no-hud --motion-blur 0` |
| `gallery_crash_damage_v2.webp` (1.6 MB) | `gallery_crash_damage` | `--car bmw_1m --track spa --no-race-ini --show-damage 70,65,80,75,80 --at 2 $K --no-hud --motion-blur 0 --free-camera -3,1.0,5/0,0.6,0.5/40` |
| `gallery_f40_monza_v2.webp` (1.3 MB) | `gallery_f40_monza` | `--car ferrari_f40 --track monza --no-race-ini --autodrive --at 12 --lead-in 1 $K --no-hud --motion-blur 0 --free-camera -4,0.7,7/0,0.6,0/38` |
| `gallery_488_gt3_laguna_seca_v2.webp` (1.3 MB) | `gallery_488_gt3_laguna_seca` | stronger: in a pack of AI cars, `--car ks_ferrari_488_gt3 --track ks_laguna_seca --ai-cars 9 --ai-drive --race-start-in 4 --at 14 --lead-in 1 --focus 3 $K --no-hud --motion-blur 0 --free-camera -4.5,0.9,8/0,0.6,0/35` |

### The renderer_core pictures (D2 Resume 3)

The six slider pictures of the site's renderer page (the real renderer and the debug view, the same pose),
made again after the camera exposure fix as `renderer_core_<track>[_debug]_v2.png` in
`..\rustyACSite\assets-src\media\screenshots\`, 2560 x 1440 PNG like the old ones. The site's commands
(its `assets-src/media/README.md`) plus `--lead-in 4` (one drawn frame has no eye adaptation) and the
scratch folders:

    S="--no-race-ini --autodrive --at 12 --lead-in 4 --width 2560 --height 1440 --graphics max --cube-size 2048 --aa 8 --motion-blur 0 --supersample 2 --no-hud --no-steam --cfg-dir $D/cfg --documents $D/docs"
    target/release/rustyac.exe --car ks_ferrari_f2004 --track spa $S [--debug-view] --screenshot renderer_core_spa[_debug]_v2.png
    target/release/rustyac.exe --car bmw_1m --track monza $S [--debug-view] --screenshot renderer_core_monza[_debug]_v2.png
    target/release/rustyac.exe --car bmw_m3_e30 --track ks_laguna_seca $S [--debug-view] --screenshot renderer_core_laguna_seca[_debug]_v2.png

| New file | Replaces | Mean brightness, old to new |
|---|---|---|
| `renderer_core_spa_v2.png` (6.1 MB) | `renderer_core_spa.png` | 124.6 to 97.8 |
| `renderer_core_spa_debug_v2.png` (4.7 MB) | `renderer_core_spa_debug.png` | 87.9 to 88.4 |
| `renderer_core_monza_v2.png` (7.3 MB) | `renderer_core_monza.png` | 90.0 to 117.7 (the October one had no YEBIS: darker tarmac) |
| `renderer_core_monza_debug_v2.png` (5.4 MB) | `renderer_core_monza_debug.png` | 73.9 to 73.9 |
| `renderer_core_laguna_seca_v2.png` (5.7 MB) | `renderer_core_laguna_seca.png` | 143.7 to 118.0 |
| `renderer_core_laguna_seca_debug_v2.png` (4.2 MB) | `renderer_core_laguna_seca_debug.png` | 106.3 to 106.4 |

### The gallery and hero pictures again, and web_laguna_full (D2 Resume 4)

The ten pictures of the table above made again with `--lead-in 4` in place of `--lead-in 1` (one second of
eye adaptation left them about a quarter too bright), as `<old name>_v3.webp` in the same site folder. The
options are the table's, with two changes: the burnout pair keeps its `--lead-in 5` (it was already long
enough), and the crash picture is at `--at 4` (at `--at 2` the lead-in stops at the session's start; the
car stands still, so the pose is the same). Commands: `re/scratch/taskD2/r4/pics.sh` (it checks for 12 GB of
free RAM before each picture).

| New file (site folder) | Replaces | Mean brightness, `_v2` to `_v3` |
|---|---|---|
| `hero_burnout_v3.webp` (1.8 MB) | `hero_burnout` | 103.4 to 103.4 (the same command) |
| `og_burnout_v3.webp` (0.8 MB) | `og_burnout` | 103.1 to 103.1 (the same command) |
| `gallery_f2004_spa_chase_v3.webp` (1.1 MB) | `gallery_f2004_spa_chase` | 119.5 to 112.5 |
| `gallery_f2004_spa_trackside_v3.webp` (1.6 MB) | `gallery_f2004_spa_trackside` | 118.0 to 104.5 |
| `gallery_f2004_cockpit_v3.webp` (0.9 MB) | `gallery_f2004_cockpit` | 99.4 to 84.1 |
| `gallery_night_lights_v3.webp` (1.5 MB) | `gallery_night_lights` | 135.3 to 125.9 |
| `gallery_heavy_clouds_v3.webp` (1.7 MB) | `gallery_heavy_clouds` | 76.9 to 76.9 (the eye's start and its target agree there) |
| `gallery_crash_damage_v3.webp` (1.4 MB) | `gallery_crash_damage` | 165.8 to 121.6 (the `_v2` one had no lead-in at all) |
| `gallery_f40_monza_v3.webp` (1.3 MB) | `gallery_f40_monza` | 120.0 to 109.8 |
| `gallery_488_gt3_laguna_seca_v3.webp` (1.2 MB) | `gallery_488_gt3_laguna_seca` | 141.1 to 119.8 |
| `web_laguna_full_v3.png` (1.1 MB) | `web_laguna_full` (/play) | the browser build of this checkout |

`web_laguna_full_v3.png`: the browser build (`python web/build.py`) in Full mode (AC's renderer on WebGPU)
with the install's files, the F2004 at Laguna Seca, 1280 x 720 like the old one, taken by headless Chrome
20 s into the drive (the page's key list shows for the first 15 s):

    python web/serve.py --port 8150 --ac "$AC_ROOT" &
    node web/check.mjs --url "http://127.0.0.1:8150/?testfolder=/ac-test/&go=1&car=ks_ferrari_f2004&track=ks_laguna_seca&spawn=hotlap&autodrive=1&backend=full&graphics=high" --seconds 20 --screenshot web_laguna_full_v3.png --profile <scratch>/chrome_profile --port 9343 --timeout 900 --flags "--enable-features=Vulkan"
