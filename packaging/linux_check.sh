#!/bin/bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# rustyAC's Linux checklist for a tester: run it from the unpacked rustyAC folder,
#
#   ./linux_check.sh          everything (about 10 minutes)
#   ./linux_check.sh wheel    only the computer, the devices, the force feedback test and the
#                             drive by hand (about 3 minutes)
#
# then send back the rustyac-check-<time>.tar.gz it makes. With a test build, the game files
# come with it (rustyAC-test-pack.zip, used by itself). A few steps ask you to drive or to
# answer y / n. What it collects (and nothing else): the distribution, kernel, CPU, RAM,
# graphics card and driver, audio server, glibc, locale, keyboard layout, desktop session, the
# displays' modes and scale, and the versions of the packages rustyAC needs; how
# many tracks were found (counts only, no names but missing Kunos tracks); the output of each
# step (frame rates, a screenshot of a car on Laguna Seca, the launcher's log without the values
# it sends, the devices found, what force feedback sent) and your answers. Your home
# folder, user name and computer name are replaced by ~, <user> and <host> everywhere; no file of
# your game, your settings or your replays is copied.
set -u
cd "$(dirname "$0")"
mode=${1:-all}
case $mode in
    all) total=9 ;;
    wheel) total=5 ;;
    *) echo "usage: ./linux_check.sh [wheel]"; exit 2 ;;
esac
k=0
stamp=$(date +%Y%m%d-%H%M%S)
o=rustyac-check-$stamp
mkdir -p "$o"
say() { printf '\n== %s\n' "$*" | tee -a "$o/answers.txt"; }
step() { k=$((k + 1)); say "$k/$total $*"; }
# the answer is left in $answer
ask() {
    answer=""
    while [[ $answer != y && $answer != n ]]; do read -r -p "$1 (y/n) " answer; done
    echo "$1 -> $answer" >> "$o/answers.txt"
}
# a step's output, bounded in time
run() {
    local name=$1 limit=$2
    shift 2
    echo "\$ $*" > "$o/$name.txt"
    timeout --kill-after=10 "$limit" "$@" >> "$o/$name.txt" 2>&1
    echo "exit $?" >> "$o/$name.txt"
}
# a test build's pack of game files beside the programs, else the game files the launcher
# remembered (a zip or extra folders included)
pack=rustyAC-test-pack.zip
remembered=${XDG_CONFIG_HOME:-$HOME/.config}/rustyAC/game_files.txt
if [[ -f $pack ]]; then
    unset AC_ROOT RUSTYAC_GAME_FILES
elif [[ -f $remembered ]]; then
    export RUSTYAC_GAME_FILES=$remembered
fi
drive=(--track ks_laguna_seca --car bmw_m3_e30)

step "the computer"
{
    grep -E '^(NAME|VERSION_ID|BUILD_ID)=' /etc/os-release
    uname -srm
    grep -m1 'model name' /proc/cpuinfo
    grep MemTotal /proc/meminfo
    echo "session: ${XDG_SESSION_TYPE:-?} ${XDG_CURRENT_DESKTOP:-?}, Wayland: ${WAYLAND_DISPLAY:-none}, X11: ${DISPLAY:-none}${GAMESCOPE_WAYLAND_DISPLAY:+, gamescope}"
    echo "glibc: $(ldd --version 2> /dev/null | head -1)"
    echo "locale: LANG=${LANG:-} LC_ALL=${LC_ALL:-} LC_NUMERIC=${LC_NUMERIC:-}"
    command -v localectl > /dev/null && localectl status 2> /dev/null | grep -E 'Layout|Variant'
    command -v kreadconfig6 > /dev/null && echo "KDE keyboard layouts: $(kreadconfig6 --file kxkbrc --group Layout --key LayoutList)"
    command -v gsettings > /dev/null && echo "GNOME: keyboard $(gsettings get org.gnome.desktop.input-sources sources 2> /dev/null), scaling $(gsettings get org.gnome.desktop.interface scaling-factor 2> /dev/null), text $(gsettings get org.gnome.desktop.interface text-scaling-factor 2> /dev/null), mutter $(gsettings get org.gnome.mutter experimental-features 2> /dev/null)"
    command -v kscreen-doctor > /dev/null && kscreen-doctor -o 2> /dev/null | sed 's/\x1b\[[0-9;]*m//g' | grep -E 'Output:|Scale:|Geometry:'
    if command -v vulkaninfo > /dev/null; then vulkaninfo --summary 2> /dev/null | grep -E 'apiVersion|driverName|driverInfo|deviceName|deviceType'; else echo "vulkaninfo: not installed (vulkan-tools)"; lspci 2> /dev/null | grep -iE 'vga|3d'; fi
    command -v pactl > /dev/null && pactl info 2> /dev/null | grep -E 'Server Name|Server Version'
    if command -v pacman > /dev/null; then pacman -Q webkit2gtk-4.1 gtk3 gst-plugins-good libdecor glibc vulkan-icd-loader mesa nvidia-utils pipewire-pulse pulseaudio 2>&1 | grep -v 'was not found'; fi
    if command -v dpkg-query > /dev/null; then dpkg-query -W libwebkit2gtk-4.1-0 libgtk-3-0 gstreamer1.0-plugins-good libdecor-0-0 libc6 libvulkan1 mesa-vulkan-drivers 2>&1; fi
    echo "libraries not found:"; ldd ./rustyac ./rustyac-launcher | grep 'not found' || echo "  none"
    ldd ./rustyac ./rustyac-launcher 2>&1 | grep -q "GLIBC_.* not found" && echo "THIS BUILD NEEDS A NEWER GLIBC than this system has: it will not start; tell Super"
} > "$o/system.txt" 2>&1
cat "$o/system.txt"

if [[ $mode == all ]]; then
step "the game files (counts only)"
# only counts, and which of Kunos' base-game tracks are missing: never the track list (mod names)
list=$(timeout --kill-after=10 300 ./rustyac --list-tracks 2>&1)
{
    [[ -f $pack ]] && echo "the test pack"
    echo "drivable: $(grep -c '^--track ' <<< "$list")"
    echo "refused: $(grep -c ' refused: ' <<< "$list")"
    if [[ ! -f $pack ]]; then
        missing=""
        for t in $(sed -n '/^  "tracks"/,/^  "shared"/p' required/base.json | grep -o '"id": "[^"]*"' | cut -d'"' -f4 | sort -u); do
            grep -qE "^--track $t( |$)| refused: $t[ :]" <<< "$list" || missing+=" $t"
        done
        echo "Kunos base-game tracks missing:${missing:- none}"
    fi
} > "$o/tracks.txt"
cat "$o/tracks.txt"

step "the launcher: choose the game files if it asks, then Drive a short race (any car and track), drive a bit, quit the race and close the launcher"
# Steam's own folder when it is there, as a player has it (a pack or a zip is read by the launcher
# itself, which ignores letter case; a plain folder was read by WebKit: issue #5)
steam_ac=$(for s in ~/.local/share/Steam ~/.steam/steam ~/.var/app/com.valvesoftware.Steam/.local/share/Steam; do
    { echo "$s"; grep -o '"path"[[:space:]]*"[^"]*"' "$s/steamapps/libraryfolders.vdf" 2> /dev/null | cut -d'"' -f4; } |
        while read -r l; do [[ -d $l/steamapps/common/assettocorsa/content ]] && echo "$l/steamapps/common/assettocorsa"; done
done | head -n 1)
echo "game files: ${steam_ac:+the Steam folder}${steam_ac:-the pack or the remembered choice}" > "$o/launcher.txt"
if [[ -n $steam_ac ]]; then
    env -u RUSTYAC_GAME_FILES AC_ROOT="$steam_ac" ./rustyac-launcher --log "$o/launcher_full.log" >> "$o/launcher.txt" 2>&1
else
    ./rustyac-launcher --log "$o/launcher_full.log" >> "$o/launcher.txt" 2>&1
fi
echo "exit $?" >> "$o/launcher.txt"
# the requests without their values (they can hold your driver name)
sed -E 's/\?[^ ]*//; s/ POST .* ->/ POST ->/' "$o/launcher_full.log" > "$o/launcher.log" 2> /dev/null
rm -f "$o/launcher_full.log"
ask "Did the launcher show Assetto Corsa's menu?"
ask "Did Drive start the race?"

step "the frame check (off screen, about a minute)"
run frame 600 ./rustyac "${drive[@]}" --autodrive --at 8 --screenshot "$o/frame_laguna.png"
tail -3 "$o/frame.txt"

step "frame times and sound: a window, the AI drives 60 s; listen"
run window 300 ./rustyac "${drive[@]}" --autodrive --windowed --duration 60
grep -E '^render:' "$o/window.txt"
ask "Did you hear the engine and the tyres, without crackling?"
ask "Did the picture look right (the car, the track, the sky, the HUD)?"
fi

step "the devices"
run devices 60 ./rustyac --list-devices
cat "$o/devices.txt"
# the kernel's entry of each joystick (its id, name, drivers, which axes and force effects it has):
# how Linux lays out a wheel rustyAC does not know yet
{ echo; echo "the kernel's joysticks:"; awk -v RS= '/H: Handlers=[^\n]*js[0-9]/' /proc/bus/input/devices | grep -E '^(I|N|H):|^B: (ABS|FF)='; } >> "$o/devices.txt" 2>&1
wheel=no
grep -qE '^  JOY=.*force feedback' "$o/devices.txt" && wheel=yes

step "the force feedback test (a wheel with force feedback only)"
if [[ $wheel == yes ]]; then
    echo "Hold the wheel lightly. It is pushed one way for 1.5 s, then the other way, then let go."
    read -r -p "Press Enter to start. " _
    run ffb_test 60 ./rustyac --ffb-test
    cat "$o/ffb_test.txt"
    ask "Did it push the wheel LEFT first, then right?"
    [[ $answer == n ]] && ask "Did it push the wheel RIGHT first, then left?"
else
    echo "no wheel with force feedback: skipped" | tee "$o/ffb_test.txt"
fi

step "drive yourself: 30 s or so (with a wheel: its wheel and pedals, not the keyboard, as only a wheel that drives gets force feedback), then close the window with its close button"
./rustyac "${drive[@]}" --windowed --ffb > "$o/hand.txt" 2>&1 &
game=$!
# the hang this checks: the end report printed, then the process does not end
while kill -0 "$game" 2> /dev/null && ! grep -q '^render:' "$o/hand.txt"; do sleep 1; done
for _ in $(seq 20); do kill -0 "$game" 2> /dev/null || break; sleep 1; done
if kill -0 "$game" 2> /dev/null; then
    echo "HANG: still running 20 s after its end report" | tee -a "$o/hand.txt"
    kill -9 "$game"
fi
wait "$game" 2> /dev/null
echo "exit $?" >> "$o/hand.txt"
ask "Did steering, throttle and brakes work?"
if grep -qE '^  (Xbox pad on XInput slot|JOY=)' "$o/devices.txt"; then
    ask "Did the pad / wheel drive the car?"
fi
if [[ $wheel == yes ]]; then
    ask "Did the wheel's own pedals work (throttle and brake, and the clutch if you have one)?"
    ask "Did force feedback pull the wheel toward the centre (not away from it)?"
    ask "Was the pull stronger in corners than on the straights?"
fi
ask "Did the window have a title bar you could move it by?"
ask "Was the picture sharp (not blurry, not too small for your screen)?"
ask "Do you have more than one monitor connected?"
[[ $answer == y ]] && ask "Did the game open on the monitor you wanted?"

step "packing"
for f in "$o"/*.txt "$o"/*.log; do
    [[ -f $f ]] && sed -i -e "s#$HOME#~#g" -e "s#\b$USER\b#<user>#g" -e "s#\b$(hostname)\b#<host>#g" "$f"
done
tar -czf "$o.tar.gz" "$o" && rm -rf "$o"
echo "Done: send $(pwd)/$o.tar.gz back. It holds:"
tar -tzf "$o.tar.gz" | sed 's/^/  /'
