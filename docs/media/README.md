# The README's pictures (Task D2)

## Resume here

- Part 1 (offline video: `--video`, `tools/media/video.sh`) and Part 2 (these files, the README) are done.
- Next: Part 3, the site's new pictures (3840 x 2160 WebP into `..\rustyACSite\assets-src\media\screenshots\`),
  then Part 4 in the next session (the YouTube clips into `ignored/video/raw/`).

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
| `shot_cockpit.webp` | 68 KB | the 488 GT3's cockpit at Laguna Seca, the dash working |
| `shot_race.webp` | 121 KB | the start of a 9-car race at Laguna Seca, chase view of car 5 |
| `shot_launcher.webp` | 55 KB | AC's launcher (its video settings page) in rustyAC's launcher window |
| `shot_hud.webp` | 103 KB | the race with AC's HUD and apps |
| `video_poster.webp` | 49 KB | a frame of the README video (until the video's own address replaces it) |
| all seven | 536 KB | (under the task's 3 MB) |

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

    target/release/rustyac.exe --car ks_ferrari_488_gt3 --track ks_laguna_seca --no-race-ini --autodrive --at 14 --lead-in 1 --camera cockpit --no-hud --width 1920 --height 1080 $COMMON --cfg-dir $D/cfg --screenshot $D/shots/cockpit.png
    target/release/rustyac.exe --car ks_ferrari_488_gt3 --track ks_laguna_seca --ai-cars 9 --ai-drive --at 24 --lead-in 1 --focus 5 --camera chase --no-hud --width 1920 --height 1080 $COMMON --cfg-dir $D/cfg --screenshot $D/shots/race.png

**shot_hud.webp**: the same race 40 s in, at 1280 x 720 so that the HUD is not tiny, with a cfg folder whose
`acos.ini` (written by a first run of rustyAC) shows six apps where they do not overlap: on all four
desks, `VISIBLE=1` and `POSX`/`POSY` (pixels of the supersampled 2560 x 1440 picture) of `REAL_TIME_APP`
24/24, `PERF_METER` 24/360, `AC_ESSENTIALS` 820/1310, `TYRES_APP` 2290/1150, `PEDALS` 2150/1150, `KSMAP` 2180/24.

    target/release/rustyac.exe --car ks_ferrari_488_gt3 --track ks_laguna_seca --ai-cars 9 --ai-drive --at 40 --lead-in 2 --camera chase --width 1280 --height 720 $COMMON --cfg-dir $D/cfg_hud --screenshot $D/shots/hud.png

**shot_launcher.webp**: `rustyac-launcher.exe` off screen with a script (`tools/media/launcher_shot.txt`),
a time limit, and a scratch player folder whose `cfg/launcher.ini` is the game's `cfg/launcher.ini` (its
`[WINDOW] VERSION`, so the launcher's "Version Mismatch" box never comes up) plus `LANGUAGE=en` (so the
first-run wizard does not either). The video settings page shows no car or track list (the lists would show
the install's mods) and no player name.

    mkdir -p $D/launcher/docs/cfg && cd $D/launcher
    tr -d '\r' < "$AC_ROOT/cfg/launcher.ini" | sed 's/^VERSION=2$/VERSION=2\nLANGUAGE=en/' > docs/cfg/launcher.ini
    timeout 120 <repo>/target/release/rustyac-launcher.exe --docs "$(cygpath -w $PWD/docs)" --script "$(cygpath -w <repo>/tools/media/launcher_shot.txt)" --log launcher.log --offscreen 1600x900

The four PNGs to WebP:

    ffmpeg -i <shot>.png -vf scale=1280:-1 -c:v libwebp -q:v 80 -compression_level 6 docs/media/shot_<name>.webp

**video_poster.webp** and the video itself. The video (`ignored/video/readme/rustyac_readme.mp4`, 28 s,
1920 x 1080, 60 frames a second, with sound, under 10 MB) is never committed: GitHub plays a README video
only from its own upload address, so Super uploads it once and its address replaces the poster.

    bash tools/media/video.sh ignored/video/readme/rustyac_readme.mp4 --max-mb 9.5 -- --car ks_ferrari_488_gt3 --track ks_laguna_seca --ai-cars 9 --ai-drive --race-start-in 4 --duration 28 --focus-script "track@0,chase@5,cockpit@13,track@20" --cfg-dir $D/cfg_hud --documents $D/docs
    ffmpeg -ss 25 -i ignored/video/readme/rustyac_readme.mp4 -frames:v 1 -vf scale=1280:-1 -c:v libwebp -q:v 80 docs/media/video_poster.webp
