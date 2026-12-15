#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The launcher area's macOS half (Task P3e), as launcher_linux.sh is its Linux half: each click script of
# tools/proofs/launcher/ drives the macOS launcher (WKWebView, its window off every screen and never the
# active app, the game headless with the AI driving) on a folder of game files, as a new player (an empty
# player folder and home, the browser's storage kept in memory, no --player-name). A case passes when the
# script ends with no failed step and no theme file missing; practice and quickrace must also reach the
# game and write their race.ini. The scripted run reaches this computer only (WebKit content rules).
#   tools/proofs/launcher_macos.sh <folder with rustyac and rustyac-launcher> <AC folder> [name ...]
# The program folder holds libfmod.dylib and libfmodstudio.dylib (without the download's quarantine) and
# required/ (the base game's lists, web_pack --required) for Drive's checks.
# OUT=<folder> (default re/scratch/proofs/launcher_macos): each case's logs, shots and player folder.
# Exit 0 when every case passes.
set -u
repo=$(cd "$(dirname "$0")/../.." && pwd)
bin=$(cd "$1" && pwd) ac=$(cd "$2" && pwd)
shift 2
out=${OUT:-$repo/re/scratch/proofs/launcher_macos}
out=$(mkdir -p "$out" && cd "$out" && pwd)
# <name>+slow: that script with the special events' list answered 20 s late, as from a slow disk (Task B6)
names=${*:-$(cd "$repo/tools/proofs/launcher" && ls *.txt | sed 's/\.txt$//') quickrace+slow}
failed=0
for name in $names; do
    run=$out/$name script=${name%+slow} slow=${RUSTYAC_TEST_SLOW_ANSWER:-}
    [ "$script" = "$name" ] || slow=listspecialevents:20000
    rm -rf "$run"; mkdir -p "$run/docs" "$run/home" "$run/cfg" "$run/out"
    extra=$(sed -n '1s/^# game args[^:]*: *//p' "$repo/tools/proofs/launcher/$script.txt")
    set --
    for a in --headless --no-steam --autodrive --duration 160 --cfg-dir "$run/cfg" $extra; do set -- "$@" --game-arg "$a"; done
    # a new player first picks English on the theme's flags (AC's own screen asks it before the theme;
    # with none, Career and Special Events look for career_neutral.ini and list nothing). The click
    # reloads the page: wait for the new one (its listings come after the old page's, which a slow disk delays)
    awk 'done != 1 && /^until / { print; print "until 60000 $(\"div.flag[data-mode=en]:visible\").length>0"; print "js window.__acFlag=1;$(\"div.flag[data-mode=en]:visible\").first().click()"; print "until 120000 !window.__acFlag&&window.jQuery&&!$(\"body\").hasClass(\"loading\")&&$(\"#menu li[data-panel=drive]\").length>0"; done = 1; next } { print }' \
        "$repo/tools/proofs/launcher/$script.txt" > "$run/script.txt"
    # the script's shots land in out/ of the cwd; a new home: no Documents; 900 s at most (perl's alarm:
    # macOS has no timeout)
    (cd "$run" && env -u RUSTYAC_GAME_FILES -u AC_ROOT RUSTYAC_TEST_SLOW_ANSWER=$slow HOME="$run/home" \
        perl -e 'alarm shift; exec @ARGV or die "$!"' 900 "$bin/rustyac-launcher" --ac-root "$ac" --docs "$run/docs" --player-cfg none "$@" \
        --script "$run/script.txt" --log run.log --offscreen 1600x900) > "$run/launcher.txt" 2>&1
    status=$?
    # a theme file not read fails; a script throw is counted only (AC's theme has its own, e.g. champs.js:90)
    why=$(grep -m1 -E '^FAIL|nothing matches|page error: .* was not found' "$run/run.log" 2> /dev/null)
    [ -s "$run/run.log" ] || why="no run.log"
    [ $status = 0 ] || why="${why:-exit $status}"
    # (the launcher writes a race.ini at its start: the game's clean exit says Start reached it)
    case $script in practice | quickrace)
        [ -f "$run/docs/cfg/race.ini" ] || why="${why:+$why; }no race.ini"
        grep -q '^game exit exit status: 0' "$run/run.log" 2> /dev/null || why="${why:+$why; }the game did not run" ;;
    esac
    js=$(grep -c '^page error' "$run/run.log") first=$(grep -m1 '^page error' "$run/run.log" | cut -c13-160)
    if [ -z "$why" ]; then echo "PASS macos $name | $(grep -c '^step ' "$run/run.log") steps, $js page errors${first:+ (first: $first)}"
    else echo "FAIL macos $name | $why ($js page errors${first:+, first: $first})"; failed=$((failed + 1)); fi
done
echo "$failed failed"
[ $failed = 0 ]
