#!/bin/bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# rustyAC's macOS checklist for a tester (an Apple Silicon Mac above all): run it from the unpacked
# rustyAC-test-macos folder,
#
#   bash mac_check.sh
#
# then send back the rustyac-check-<time>.zip it makes. The game files come with the test build
# (rustyAC-test-pack.zip beside the app, used by itself). A few steps ask you to drive or to answer
# y / n. What it collects (and nothing else): the macOS version, the processor (and whether Rosetta 2
# is there), the memory, the graphics card and the displays' modes; whether macOS still marked the
# app as downloaded; the replay check's results (two recordings in check/, replayed here and compared
# with the same replays on an Intel Mac and on Windows); the output of each step (frame rates, a
# screenshot of a car on Laguna Seca, the launcher's log without the values it sends, the devices
# found) and your answers. Your home folder, user name and computer name are replaced by ~, <user>
# and <host> everywhere; no file of yours is copied.
set -u
cd "$(dirname "$0")"
app=rustyAC.app
bin=$app/Contents/MacOS
total=8
k=0
stamp=$(date +%Y%m%d-%H%M%S)
o=rustyac-check-$stamp
mkdir -p "$o/cfg" "$o/docs"
say() { printf '\n== %s\n' "$*" | tee -a "$o/answers.txt"; }
step() { k=$((k + 1)); say "$k/$total $*"; }
# the answer is left in $answer
ask() {
    answer=""
    while [[ $answer != y && $answer != n ]]; do read -r -p "$1 (y/n) " answer; done
    echo "$1 -> $answer" >> "$o/answers.txt"
}
# a step's output, bounded in time (macOS has no timeout: perl's alarm)
run() {
    local name=$1 limit=$2
    shift 2
    echo "\$ $*" > "$o/$name.txt"
    perl -e 'alarm shift; exec @ARGV or die "$!"' "$limit" "$@" >> "$o/$name.txt" 2>&1
    echo "exit $?" >> "$o/$name.txt"
}
[[ -d $app && -f rustyAC-test-pack.zip ]] || { echo "run this from the unpacked rustyAC-test-macos folder (rustyAC.app and rustyAC-test-pack.zip beside it)"; exit 2; }
# the pack beside the app is the game's files: nothing else is looked for
unset AC_ROOT RUSTYAC_GAME_FILES
# the checks' own settings and Documents, in this folder
own=(--cfg-dir "$o/cfg" --documents "$o/docs")
drive=(--track ks_laguna_seca --car bmw_m3_e30)
rosetta=no
[[ $(uname -m) == arm64 ]] && arch -x86_64 /usr/bin/true 2> /dev/null && rosetta=yes

step "the computer"
{
    sw_vers
    echo "machine: $(uname -m), this shell under Rosetta: $(sysctl -n sysctl.proc_translated 2> /dev/null || echo 0)"
    echo "processor: $(sysctl -n machdep.cpu.brand_string)"
    echo "memory: $(($(sysctl -n hw.memsize) / 1073741824)) GB"
    echo "Rosetta 2: $rosetta"
    echo "Low Power Mode (now): $(pmset -g 2> /dev/null | awk '/lowpowermode/ {print $2}')"
    system_profiler SPDisplaysDataType 2> /dev/null | grep -v -i -E 'serial|EDID'
    echo "the programs: $(lipo -archs "$bin/rustyac"), $(lipo -archs "$bin/rustyac-launcher")"
    echo "marked as downloaded (quarantine): $(xattr -p com.apple.quarantine "$app" 2> /dev/null | cut -d';' -f1 || true)"
    spctl --assess --type execute -v "$app" 2>&1
    codesign --verify --deep --strict "$app" 2>&1 && echo "the app's signature: valid"
} > "$o/system.txt" 2>&1
cat "$o/system.txt"
# what Open Anyway left is written down above; the checks below run the programs from the terminal
xattr -dr com.apple.quarantine "$app" rustyAC-test-pack.zip 2> /dev/null

step "the replay check (a few minutes, no window)"
# each recording replayed with no window; the sha256 of every step's state, against an Intel Mac's
# and Windows' (check/expected.txt). Native first, then the Intel half under Rosetta 2.
halves=(native)
[[ $rosetta == yes ]] && halves+=(rosetta)
: > "$o/replays.txt"
for f in check/*.ryin; do
    expected=$(awk -v f="$(basename "$f")" '$1 == f { print $2 }' check/expected.txt)
    for half in "${halves[@]}"; do
        # (macOS's bash 3.2 calls an empty array unbound under set -u)
        pre=(env)
        [[ $half == rosetta ]] && pre=(arch -x86_64)
        start=$(date +%s)
        got=$(perl -e 'alarm shift; exec @ARGV or die "$!"' 900 "${pre[@]}" "$bin/rustyac" "${own[@]}" --replay "$f" --headless --no-shm --dump-states - 2> "$o/replay_err.txt" | shasum -a 256 | cut -c1-16)
        [[ $got == "$expected" ]] && v=IDENTICAL || v=DIFFERENT
        echo "$v $(basename "$f") $half: $got (Intel Mac and Windows: $expected), $(($(date +%s) - start)) s" | tee -a "$o/replays.txt"
        [[ $v == IDENTICAL ]] || tail -5 "$o/replay_err.txt" >> "$o/replays.txt" 2>&1
    done
done

step "the launcher: Drive a short race (Practice is fine: the BMW M3 E30 at Laguna Seca), drive a bit, quit the race (Esc, Exit) and quit the launcher (Cmd-Q)"
# the app as a player starts it, with its log here
open -W "$app" --args --log "$PWD/$o/launcher_full.log" > "$o/launcher.txt" 2>&1
echo "exit $?" >> "$o/launcher.txt"
# the requests without their values (they can hold your driver name)
sed -E 's/\?[^ ]*//; s/ POST .* ->/ POST ->/' "$o/launcher_full.log" > "$o/launcher.log" 2> /dev/null
rm -f "$o/launcher_full.log"
ask "Did the launcher show Assetto Corsa's menu?"
ask "Did Drive start the race?"
ask "Did any box about FMOD, libfmod or 'cannot be opened' show up?"

step "the frame check (off screen, about a minute)"
run frame 600 "$bin/rustyac" "${own[@]}" "${drive[@]}" --autodrive --at 8 --screenshot "$o/frame_laguna.png"
tail -3 "$o/frame.txt"

step "frame times and sound: a window, the AI drives 60 s; listen"
run window 300 "$bin/rustyac" "${own[@]}" "${drive[@]}" --autodrive --windowed --duration 60
grep -E '^(render|window|displays):' "$o/window.txt"
ask "Did you hear the engine and the tyres, without crackling?"
ask "Did the picture look right (the car, the track, the sky, the HUD)?"

step "the devices"
run devices 60 "$bin/rustyac" --list-devices
cat "$o/devices.txt"
wheel=no
grep -qE '^  JOY=.*force feedback' "$o/devices.txt" && wheel=yes
if [[ $wheel == yes ]]; then
    echo "Hold the wheel lightly. It is pushed one way for 1.5 s, then the other way, then let go."
    read -r -p "Press Enter to start. " _
    run ffb_test 60 "$bin/rustyac" --ffb-test
    cat "$o/ffb_test.txt"
    ask "Did it push the wheel LEFT first, then right?"
fi

step "drive yourself: 30 s or so (a pad or wheel if you have one), then close the window with its close button (or Cmd-Q)"
run hand 900 "$bin/rustyac" "${own[@]}" "${drive[@]}" --windowed --ffb
grep -E '^(render|driver|bindings)' "$o/hand.txt" | head -5
ask "Did steering, throttle and brakes work?"
if grep -qE '^  (Xbox pad on XInput slot|JOY=)' "$o/devices.txt"; then
    ask "Did the pad / wheel drive the car?"
fi
ask "Option+I: did the ideal line show (and hide on Option+I again)?"
ask "Was the picture sharp (not blurry, not too small for your screen)?"

step "packing"
for f in "$o"/*.txt "$o"/*.log; do
    [[ -f $f ]] && perl -pi -e "s#\\Q$HOME\\E#~#g; s#\\b\\Q$USER\\E\\b#<user>#g; s#\\b\\Q$(scutil --get LocalHostName 2> /dev/null || hostname -s)\\E\\b#<host>#g" "$f"
done
rm -rf "$o/cfg" "$o/docs"
ditto -c -k --keepParent "$o" "$o.zip" && rm -rf "$o"
echo "Done: send $(pwd)/$o.zip back. It holds:"
zipinfo -1 "$o.zip" | sed 's/^/  /'
