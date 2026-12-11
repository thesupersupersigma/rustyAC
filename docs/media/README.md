# The README's pictures (Task D2)

## Resume here

- Parts 1 to 4 are done. Resume 2 (2026-12-10/11): the camera fix proven on the game's own camera code
  (fresh area camera tapes), the driver banner's camera name fixed, the Spa videos made again, 32 raw
  clips in `ignored/video/raw/` with `clips.md` (Kunos only; made by `re/scratch/taskD2/clips.sh`,
  `debug_vs_ac.sh`, `proof_moving.sh` with `video.sh --crf 16` and `--no-hud`). Left for later: mod cars
  and tracks (every installed mod car is a packed data.acd: which are plain was not checked), a crash with
  sparks, a pit stop, the setup screen, the launcher in use, the browser build (no cheap headless capture).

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

**video_poster.webp** and the videos. None is committed: GitHub plays a README video only from its own
upload address, so Super uploads one and its address replaces the poster. All are H.264 (x264 slow) with
AAC sound, BT.709, `+faststart` (they start playing before they have loaded), in `ignored/video/readme/`:

| File | What | Length | Size, bitrate |
|---|---|---|---|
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
