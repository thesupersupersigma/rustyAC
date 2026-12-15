#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The launcher area's Linux half (Task B2, issue #5): each click script of tools/proofs/launcher/
# drives the Linux launcher (off screen, under Xvfb, the game headless with the AI driving) on a
# plain folder of game files, as a new player (an empty player folder and home, no --player-name).
# A case passes when the script ends with no failed step and no theme file missing; practice and
# quickrace must also reach the game and write their race.ini. Run it on a case-sensitive folder whose
# theme files are named as Steam names them (lower case): that is where v1.1.7 failed. Its small files
# on a Linux disk, not /mnt/c: there the launcher's listings take minutes and the theme's 10 s
# requests fail. Kunos' files never go to CI: it runs on Linux where they are (the WSL distro rustyac-2204, docs/platforms.md).
#   tools/proofs/launcher_linux.sh <folder with rustyac and rustyac-launcher> <AC folder> [name ...]
# OUT=<folder> (default re/scratch/proofs/launcher_linux): each case's logs, shots and player folder. On a
# Linux disk too when the repo is on /mnt/c: there the Drive page's car list stays empty past its 30 s wait.
# In WSL it needs the PC quiet (the page's waits of 10 and 30 s, Task B6), so from Git Bash in the repo:
#   MSYS_NO_PATHCONV=1 bash tools/proofs/lock.sh quiet launcher_linux wsl -d rustyac-2204 -- bash <this script> ...
# Exit 0 when every case passes.
set -u
[ -z "${WSL_DISTRO_NAME:-}" ] || [ -n "${PROOF_LOCKED:-}" ] || { echo "take the PC's proof lock: MSYS_NO_PATHCONV=1 bash tools/proofs/lock.sh quiet launcher_linux wsl -d $WSL_DISTRO_NAME -- bash $0 $*" >&2; exit 2; }
repo=$(cd "$(dirname "$0")/../.." && pwd)
bin=$(cd "$1" && pwd) ac=$(cd "$2" && pwd)
shift 2
out=${OUT:-$repo/re/scratch/proofs/launcher_linux}
# <name>+slow: that script with the special events' list answered 20 s late, as from a slow disk (Task B6)
names=${*:-$(cd "$repo/tools/proofs/launcher" && ls *.txt | sed 's/\.txt$//') quickrace+slow}
display=:${PROOF_DISPLAY:-97}
Xvfb "$display" -screen 0 1600x900x24 -nolisten tcp > /dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb 2> /dev/null' EXIT
sleep 2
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
    sed '0,/^until /{/^until /a\
until 60000 $("div.flag[data-mode=en]:visible").length>0\
js window.__acFlag=1;$("div.flag[data-mode=en]:visible").first().click()\
until 120000 !window.__acFlag&&window.jQuery&&!$("body").hasClass("loading")&&$("#menu li[data-panel=drive]").length>0
}' "$repo/tools/proofs/launcher/$script.txt" > "$run/script.txt"
    # the script's shots land in out/ of the cwd; a new home: no browser storage, no Documents; no sound
    # server: WSLg's can leave the page's sound volume call waiting forever, the page then answers nothing (B6)
    (cd "$run" && timeout --kill-after=10 900 env -u WAYLAND_DISPLAY -u RUSTYAC_GAME_FILES -u AC_ROOT -u XDG_CONFIG_HOME -u XDG_DATA_HOME -u XDG_CACHE_HOME \
        RUSTYAC_TEST_SLOW_ANSWER=$slow PULSE_SERVER=unix:/nonexistent DISPLAY=$display GDK_BACKEND=x11 HOME="$run/home" WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1 \
        dbus-run-session -- "$bin/rustyac-launcher" --ac-root "$ac" --docs "$run/docs" --player-cfg none "$@" \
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
    if [ -z "$why" ]; then echo "PASS linux $name | $(grep -c '^step ' "$run/run.log") steps, $js page errors${first:+ (first: $first)}"
    else echo "FAIL linux $name | $why ($js page errors${first:+, first: $first})"; failed=$((failed + 1)); fi
done
echo "$failed failed"
[ $failed = 0 ]
