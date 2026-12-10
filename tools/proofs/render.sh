#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The render oracle (Tasks 20-23, Y2c): every frame and sequence of tools/proofs/render_list.txt drawn by
# the game's renderer and by the port on WARP, compared call by call and byte by byte.
#   RENDER_ONLY=<regex> runs only the matching case names.
# One compare at a time: two at once make the game's side load-flaky.
area=render
. "$(dirname "$0")/lib.sh"
tool render_oracle
root=$out/root
# the mirror's hard links are the install's own files: none outlives a run, a failed or stopped one too
rm -rf "$root"; trap 'rm -rf "$root"' EXIT

# shellcheck disable=SC2086
grep -vE '^\s*(#|$)' tools/proofs/render_list.txt | grep -E "^(${RENDER_ONLY:-.*}) " | while IFS='|' read -r name args; do
    name=$(echo "$name" | tr -d ' ')
    keep "$name" || continue  # quick keys: the row's name
    # POSE:<tape>:<frame> -> a pose cut from the tape
    for p in $(echo "$args" | grep -oE 'POSE:[^ ]+'); do
        spec=${p#POSE:}; tape=${spec%:*}; frame=${spec##*:}
        pose=$out/poses/$name.pose
        mkdir -p "$out/poses"
        "$RO" pose-of --tape "$tape" --tape-from "$frame" --pose "$pose" > /dev/null 2>&1 < /dev/null
        args=$(echo "$args" | sed "s#$p#$pose#")
    done
    # Task Y5: RESIZE:<frame>:<W>x<H>, GLARE:<0-5>, PP_QUALITY:<0-5>, RAYS:1 (Y5d), DOF:<1-5>[,<focus m>] (Y6), SATURATION:<n> (Y7e), HEAT_SHIMMER:1 (B1) -> RENDER_ORACLE_<KEY> (see render_list.txt)
    for key in RESIZE GLARE PP_QUALITY RAYS DOF SATURATION HEAT_SHIMMER; do
        v=$(echo "$args" | grep -oE "(^| )$key:[^ ]+" | tr -d ' ')
        if [ -n "$v" ]; then export RENDER_ORACLE_$key=${v#$key:}; args=$(echo "$args" | sed "s#$v##"); else unset RENDER_ORACLE_$key; fi
    done
    # Task Y2c: a --post row is the real YEBIS on both sides (an empty value would still count as on)
    # Task Y3d-2: and from frame 0, where YEBIS makes its programs and wraps the scene's views
    case " $args " in *" --post "*) export RENDER_ORACLE_YEBIS=1; args="$args --capture 0" ;; *) unset RENDER_ORACLE_YEBIS ;; esac
    room
    for try in 1 2; do  # a second try only for a log that differs while the pictures agree (load-flaky)
        "$RO" compare $args --label "$name" --root "$root" --out "$out/frames" > "$out/$name.txt" 2>&1 < /dev/null
        grep -q '^command log: DIFFERENT' "$out/$name.txt" && grep -q '^pixels: IDENTICAL' "$out/$name.txt" || break
    done
    detail=$(grep -m1 -E '^frame |frames:' "$out/$name.txt")
    if grep -q '^command log: IDENTICAL' "$out/$name.txt" && grep -q '^pixels: IDENTICAL' "$out/$name.txt" && ! grep -q 'DIFFERENT' "$out/$name.txt"; then
        verdict "$name" IDENTICAL "$detail"
    elif grep -q "the game's code crashed" "$out/$name.txt" && grep -q "^render $name |" "$(dirname "$0")/expected_skips.txt"; then
        # Task B1: a row the game is known to crash on (expected_skips.txt says where); any other crash stays an ERROR
        skip "$name" "the game refuses the row"
    else
        verdict "$name" DIFFERENT "$(why "$out/$name.txt" 'DIFFERENT|rror|panic')"
    fi
    rm -rf "$out/frames"
done

# Task 45b: every layout of the install without data/overlays.ini: the game's own
# createAndSaveOverlays (into $out/ov, not the install) against the port's text, byte for byte,
# then the frame drawn by both (the gate view where there is a gate)
for t in "$ac"/content/tracks/*/; do
    t=${t%/}; n=$(basename "$t"); layouts=""
    for l in "$t"/*/; do l=${l%/}; [ -f "$l/data/surfaces.ini" ] && layouts="$layouts $(basename "$l")"; done
    for l in ${layouts:--}; do
        if [ "$l" = "-" ]; then data=$t; args="--track $n"; key=$n; else data=$t/$l; args="--track $n --layout $l"; key=$n/$l; fi
        [ -f "$data/data/overlays.ini" ] || [ ! -f "$data/ai/fast_lane.ai" ] && continue
        name="overlays ${key}"; keep "$name" || continue
        file=$out/ov_${key//\//_}.txt
        # (no AC_TIME_0_L: no gate to look at, the start's view)
        view="--view gate"; grep -qa "AC_TIME_0_L" "$data"/../*.kn5 "$t"/*.kn5 2>/dev/null || view=""
        # shellcheck disable=SC2086
        RENDER_ORACLE_OVERLAYS="$out/ov/${key//\//_}" "$RO" compare $args $view --frames 1 --set gate=0 --label "ov_${key//\//_}" --root "$root" --out "$out/frames" > "$file" 2>&1 < /dev/null
        if grep -q '^overlays .* IDENTICAL$' "$file" && grep -q '^command log: IDENTICAL' "$file" && grep -q '^pixels: IDENTICAL' "$file"; then
            verdict "$name" IDENTICAL "$(grep -m1 '^overlays' "$file" | sed 's/^overlays [^:]*: //')"
        elif grep -q '^the ac side failed' "$file" && grep -q '^ERROR: Shader .* NOT FOUND, RETURNING NULL' "$file"; then
            # Task K2: a track whose kn5 asks for a shader only Custom Shaders Patch has: the game exits there (expected_skips.txt lists the known ones)
            skip "$name" "the game refuses the track: $(grep -m1 '^ERROR: Shader' "$file")"
        else
            verdict "$name" DIFFERENT "$(why "$file" '^overlays|DIFFERENT|rror|panic|failed')"
        fi
        rm -rf "$out/frames"
    done
done

# Task B1 (issue #4, a black world under the HUD): Time Attack as a player starts it, the launcher's
# window (off screen) clicked through Drive > Time Attack > Abarth 500 > Monza > Start from an empty
# player folder, the game drawing one frame on the graphics card (the click script is hotlap's).
# That session (race.ini TYPE=5, the car where the run drew it, the gates, the real YEBIS) is then
# drawn by the game and by the port and compared as every row above is: that is the verdict.
# Extras that can only fail it: the run's picture shows a world (black_check.py), and so does the
# same session with video.ini naming a filter that is not there (what blacked the world; rb1_04 is
# that rule against the game).
if keep "drawn timeattack"; then
    build rustyac cargo build --release --locked --quiet -p rustyac-game --bin rustyac
    build rustyac-launcher cargo build --release --locked --quiet -p rustyac-launcher
    d=$out/drawn; rm -rf "$d"; mkdir -p "$d/docs" "$d/cfg" "$d/out"  # (out: the script's shot)
    sed '/^until 120000 !/,$d; s/hotlap/timeattack/g; s/magione/monza/g' tools/proofs/launcher/hotlap.txt > "$d/script.txt"
    w=$(cygpath -m "$d")
    set --
    for a in --no-steam --no-audio --cfg-dir "$w/cfg" --screenshot "$w/launcher.png" --pose-out "$w/launcher.pose"; do set -- "$@" --game-arg "$a"; done
    (cd "$d" && "$repo/target/release/rustyac-launcher.exe" --docs "$w/docs" --player-cfg none --player-name "You, the player" "$@"         --script "$w/script.txt" --log run.log --offscreen 1600x900) > "$d/launcher.txt" 2>&1 < /dev/null
    r=""
    grep -q 'TYPE=5' "$d/docs/cfg/race.ini" 2>/dev/null || r="the launcher wrote no Time Attack session"
    room
    [ -z "$r" ] && RENDER_ORACLE_YEBIS=1 "$RO" compare --track monza --view chase --car abarth500 --pose "$w/launcher.pose" --post --capture 0 --size 1280x720         --set session=5,gate=0 --label drawn --root "$root" --out "$out/frames" > "$d/compare.txt" 2>&1 < /dev/null
    if [ -z "$r" ] && ! { grep -q '^command log: IDENTICAL' "$d/compare.txt" && grep -q '^pixels: IDENTICAL' "$d/compare.txt"; }; then
        r=$(why "$d/compare.txt" 'DIFFERENT|rror|panic')
    fi
    rm -rf "$out/frames"
    sed -i 's/^FILTER=.*/FILTER=b1_no_such_filter/' "$d/docs/cfg/video.ini"
    target/release/rustyac.exe --no-steam --no-audio --documents "$w/docs" --cfg-dir "$w/cfg" --out-dir "$w/out" --car abarth500 --track monza --screenshot "$w/no_filter.png" > "$d/no_filter.txt" 2>&1 < /dev/null
    grep -q 'No post-processing filter "b1_no_such_filter"' "$d/no_filter.txt" || r=${r:-"the log does not say the filter is missing"}
    for shot in launcher no_filter; do
        b=$(python tools/proofs/black_check.py "$d/$shot.png" 2>&1 | tr -d '' | tail -n 1)
        case "$b" in ok*) ;; *) r=${r:-"$shot: $b"} ;; esac
    done
    if [ -z "$r" ]; then verdict "drawn timeattack" IDENTICAL "$(grep -m1 '^frame ' "$d/compare.txt"); both pictures show a world"
    else verdict "drawn timeattack" DIFFERENT "$r"; fi
fi

rm -rf "$root"
summary
