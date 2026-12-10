#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The README's proof picture: one case of tools/proofs/render_list.txt drawn by the game (acs.exe's
# own renderer, inside the render oracle) and by rustyAC, both on WARP, side by side, with the numbers
# that compare printed under them. Only an IDENTICAL case makes a picture; a sequence shows its last frame.
#
#   tools/media/proof_picture.sh <out.webp> [case, default ry6_03]
set -eo pipefail  # (no -u: lock.sh reads unset variables)

out=${1:?usage: tools/media/proof_picture.sh <out.webp> [case]}
case=${2:-ry6_03}
repo=$(cd "$(dirname "$0")/../.." && pwd)
cd "$repo"
work=re/scratch/media_proof
root=$work/root
# the render oracle's mirror is hard links into the install: never outlives the run
. tools/proofs/lock.sh
proof_lock "$repo" "proof picture $case"
rm -rf "$root"
trap 'rm -rf "$root"; proof_unlock' EXIT
mkdir -p "$work"
cargo build --release --locked --quiet --manifest-path tools/render_oracle/Cargo.toml
args=$(grep -E "^$case " tools/proofs/render_list.txt | cut -d'|' -f2-)
[ -n "$args" ] || { echo "no case $case in tools/proofs/render_list.txt" >&2; exit 2; }
# the row's keys as render.sh passes them: --post is the real YEBIS from frame 0, KEY:value an environment variable
case " $args " in *" --post "*) export RENDER_ORACLE_YEBIS=1; args="$args --capture 0" ;; esac
for key in RESIZE GLARE PP_QUALITY RAYS DOF SATURATION HEAT_SHIMMER; do
    v=$(echo "$args" | grep -oE "(^| )$key:[^ ]+" | tr -d ' ') || true
    if [ -n "$v" ]; then export "RENDER_ORACLE_$key=${v#"$key":}"; args=$(echo "$args" | sed "s#$v##"); fi
done
# a sequence keeps only hashes: its last frame is written whole (--dump)
n=$(echo "$args" | grep -oE -- '--frames [0-9]+' | cut -d' ' -f2) || true
[ -z "$n" ] || args="$args --dump $((n - 1))"
rm -rf "$work/frames"
# shellcheck disable=SC2086
tools/render_oracle/target/release/render_oracle.exe compare $args --label "$case" --root "$root" --out "$work/frames" > "$work/$case.txt" 2>&1 < /dev/null || true
grep -q '^command log: IDENTICAL' "$work/$case.txt" && grep -q '^pixels: IDENTICAL' "$work/$case.txt" && ! grep -q DIFFERENT "$work/$case.txt" ||
    { tail -5 "$work/$case.txt" >&2; echo "$case is not IDENTICAL: no picture" >&2; exit 1; }
if grep -q '^frame ' "$work/$case.txt"; then
    # one frame: "frame <name>: <calls> calls and <draws> draws of the game, ..."
    name=$(sed -n 's/^frame \([^:]*\): .*/\1/p' "$work/$case.txt")
    read -r ncalls ndraws <<< "$(sed -n 's/^frame [^:]*: \([0-9]*\) calls and \([0-9]*\) draws of the game.*/\1 \2/p' "$work/$case.txt")"
    ac=$work/frames/$name.ac.png port=$work/frames/$name.port.png count=1
else
    # a sequence: "sequence <name>: <n> frames of the game, <n> of the port; <calls> calls (...) and <draws> draws of the game"
    name=$(sed -n 's/^sequence \([^:]*\): .*/\1/p' "$work/$case.txt")
    read -r count ncalls ndraws <<< "$(sed -n 's/^sequence [^:]*: \([0-9]*\) frames of the game.*; \([0-9]*\) calls .* and \([0-9]*\) draws of the game.*/\1 \2 \3/p' "$work/$case.txt")"
    ac=$work/frames/$name.ac.f$((count - 1)).png port=$work/frames/$name.port.f$((count - 1)).png
fi
[ -n "$ncalls" ] && [ -f "$ac" ] && [ -f "$port" ] || { echo "the compare's numbers or pictures are not in $work" >&2; exit 1; }
IFS=, read -r w h <<< "$(ffprobe -v error -show_entries stream=width,height -of csv=p=0 "$ac")"
[ -n "$w" ] && [ -n "$h" ] || { echo "no size for $ac" >&2; exit 1; }
pixels=$((w * h * count))
frames=""
[ "$count" = 1 ] || frames=" in $count frames"
font="fontfile='C\\:/Windows/Fonts/arial.ttf':fontcolor=white"
# (the filter goes through a file: no shell quoting inside it)
{
    echo "[0]drawtext=$font:fontsize=30:text='Assetto Corsa (acs.exe)':x=24:y=20:box=1:boxcolor=black@0.6:boxborderw=8[a];"
    echo "[1]drawtext=$font:fontsize=30:text='rustyAC':x=24:y=20:box=1:boxcolor=black@0.6:boxborderw=8[b];"
    echo "[a][b]hstack,pad=iw:ih+70:0:0:0x0d1117,drawtext=$font:fontsize=28:text='Render proof case $case\\: 0 of $pixels pixels differ$frames, $ncalls Direct3D 11 calls ($ndraws draws) the same on both sides':x=(w-tw)/2:y=h-50,scale=1600:-1"
} > "$work/filter.txt"
ffmpeg -loglevel error -y -i "$ac" -i "$port" -filter_complex_script "$work/filter.txt" -frames:v 1 -c:v libwebp -q:v 82 -compression_level 6 "$out"
echo "$out: $case ($name), $count frame(s), $pixels pixels, $ncalls calls, $ndraws draws, $(( $(stat -c %s "$out") / 1024 )) KB"
