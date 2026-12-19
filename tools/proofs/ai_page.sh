#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# AI drivers and the game modes in the page (Tasks 37c, 38, 45): Task 37c's Quick Race (seed 28005, the desktop's tape in
# re/gold/ai_page) three ways: the desktop's replay, native race_proof, and the page in headless
# Chrome (its own frame loop): the same race_out.json as Task 38's page run, byte for byte.
# Needs the test pack in re/gold/web/pack (tools/web_pack with tools/proofs/test_pack.toml, see the README).
area=ai_page
. "$(dirname "$0")/lib.sh"
q=$gold/ai_page
need "$q/full.ryin" "Task 37c's Quick Race tape"
need "$gold/web/pack/manifest.json" "the test pack"
build rustyac cargo build --release --locked --quiet -p rustyac-game --bin rustyac
# Task 45: Time Attack, Drift and Drag Race from race.ini. The desktop drives each (autodrive,
# recorded), then race_proof (the page's setup and code, native) and, for the pack's Spa, the page
# in Chrome replay the tape: race_out.json (the mode's extras too) byte for byte as the desktop's.
# (Task 45b: the test pack has ks_drag/drag400 and the e30, so the drag runs in Chrome too.)
m=$out/modes
mkdir -p "$m"
printf '[RACE]\nTRACK=spa\nCONFIG_TRACK=\nMODEL=ks_ferrari_f2004\nCARS=1\n[CAR_0]\nMODEL=ks_ferrari_f2004\nSKIN=\n[SESSION_0]\nNAME=Time Attack\nTYPE=5\nSPAWN_SET=START\n' > "$m/ta.ini"
sed -e 's/=Time Attack/=Drift/' -e 's/^TYPE=5/TYPE=6/' "$m/ta.ini" > "$m/drift.ini"
printf '[RACE]\nTRACK=ks_drag\nCONFIG_TRACK=drag400\nMODEL=bmw_m3_e30\nCARS=2\nAI_LEVEL=100\n[CAR_0]\nMODEL=bmw_m3_e30\nSKIN=\n[CAR_1]\nMODEL=bmw_m3_e30\nSKIN=\nAI_LEVEL=100\n[SESSION_0]\nNAME=Drag Race\nTYPE=7\nSPAWN_SET=START\nMATCHES=3\n' > "$m/drag.ini"
# (both read an empty Documents folder, as the page's own: the player's gameplay.ini changes Time Attack's budget)
# mode_drive <name> <seed> <seconds> <rustyac.exe options>: the desktop's drive of a mode. It runs by the
# clock (200, 90, 120 s) on a thread or two: in the background from here (Task Q5, as fresh.sh's drives)
drives=
mode_drive() {
    local name=$1 seed=$2 secs=$3; shift 3
    mkdir -p "$m/$name" && cp "$m/$name.ini" "$m/$name/race.ini"
    # (drift without traction or stability control: the autodriver slides now and then)
    case $name in drift) sed -e 's/^STABILITY_CONTROL=.*/STABILITY_CONTROL=0/' -e 's/^TRACTION_CONTROL=.*/TRACTION_CONTROL=0/' "$q/assists.ini" ;; *) cat "$q/assists.ini" ;; esac > "$m/$name/assists.ini"
    rustyac target/release/rustyac.exe --headless --no-shm --no-audio --race-ini "$m/$name/race.ini" --autodrive --duration "$secs" --race-seed "$seed" --record "$m/$name/drive.ryin" --out-dir "$m/$name/desktop" "$@" > "$m/$name/desktop.txt" 2>&1 &
    drives="$drives $name:$!"
}
mode() { # mode <name> <seed>: race_proof's race_out.json of that drive (waited for here) against the desktop's
    local name=$1 seed=$2
    for p in $drives; do [ "${p%:*}" = "$name" ] && wait "${p#*:}"; done
    cargo run --release --locked --quiet -p rustyac-web --example race_proof -- --race "$m/$name/race.ini" --assists "$m/$name/assists.ini" --seed "$seed" --tape "$m/$name/drive.ryin" --out "$m/$name/native" --documents "$(own)/docs" > "$m/$name/native.txt" 2>&1
    cmp -s "$m/$name/native/race_out.json" "$m/$name/desktop/race_out.json" && grep -q "^setup: the recorded drive's" "$m/$name/native.txt" \
        && verdict "$name: native race_proof race_out.json" IDENTICAL "$(node -e 'console.log(JSON.stringify(JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).extras[0]))' "$m/$name/desktop/race_out.json")" \
        || verdict "$name: native race_proof race_out.json" DIFFERENT "$(tail -n 1 "$m/$name/native.txt")"
}
# (the page's seed n is the desktop's --race-seed n --ai-seed n-28000; a drive alone has no AI seed: 28000)
# (a quick run: the modes of tools/proofs/quick/ai_page.txt)
keep ta && mode_drive ta 28000 200 --track spa --car ks_ferrari_f2004
keep drift && mode_drive drift 28000 90 --track spa --car ks_ferrari_f2004
keep drag && mode_drive drag 28005 120 --track ks_drag --layout drag400 --car bmw_m3_e30 --ai-seed 5
rustyac target/release/rustyac.exe --replay "$q/full.ryin" --headless --state-hash --physics-threads 8 > "$out/desktop.txt" 2>&1
grep -q '^state hash 7aea29db0a574b43: 2 cars, 93774 steps' "$out/desktop.txt" && verdict "desktop replay" IDENTICAL "$(head -n 1 "$out/desktop.txt")" || verdict "desktop replay" DIFFERENT "$(tail -n 1 "$out/desktop.txt")"
cargo run --release --locked --quiet -p rustyac-web --example race_proof -- --race "$q/race.ini" --assists "$q/assists.ini" --seed 28005 --tape "$q/full.ryin" --out "$out/native" --documents "$(own)/docs" > "$out/native.txt" 2>&1
cmp -s "$out/native/race_out.json" "$q/race_out.json" && verdict "native race_proof race_out.json" IDENTICAL || verdict "native race_proof race_out.json" DIFFERENT

page_build
python web/serve.py --port 8137 --pack "$gold/web/pack" > "$out/serve.txt" 2>&1 &
sp=$!
trap 'kill $sp 2>/dev/null; proof_unlock' EXIT
serving $sp "$out/serve.txt"
# Task W4: the GPU process of each page run stays under this (it reached 18.5 GB when kgl made an
# upload buffer for every pass); check.mjs stops a run that goes over, before the PC runs out
mem_limit=4000
peak() { # peak <name> <page.json> <page.err>: that run's GPU-process peak, MB, or why there is none
    { grep -m1 '^Error: memory:' "$3" || node -e 'const r = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8")); console.log((r.peak_mb || {})["gpu-process"] ?? "no sample")' "$2" 2>/dev/null || echo "no report"; } | sed "s/^/$1 /" >> "$out/peaks.txt"
}
js() { node -e 'process.stdout.write(JSON.stringify(require("fs").readFileSync(process.argv[1],"utf8")))' "$1"; }
{
    printf 'for (let i = 0; i < 600 && !(window.rustyac && window.rustyac.frameProof && window.rustyac.launcher); i++) await new Promise((r) => setTimeout(r, 100));\n'
    printf 'return await window.rustyac.frameProof(%s, %s, "%s", 0, 0);\n' "$(js "$q/race.ini")" "$(js "$q/assists.ini")" "$(base64 -w0 "$q/full.ryin")"
} > "$out/page.js"
# the Quick Race's page (93774 steps in its own frame loop: the race's 281 s or more) runs beside the modes'
# pages, which come one after another: two browsers at most (Task Q5; each has a profile folder, a port and
# a GPU process of its own, and nothing here is timed: race_out.json is the same bytes at any frame rate)
node web/check.mjs --url "http://127.0.0.1:8137/?seed=28005" --launcher --script "$out/page.js" --profile "$out/chrome_profile_race" --port 9338 --timeout 3600 --memory-limit $mem_limit > "$out/page.json" 2> "$out/page.err" &
race_page=$!
pages=1  # the Quick Race's page, then one a mode
for name in ta drift drag; do
    keep "$name" || continue
    pages=$((pages + 1))
    seed=28000; [ "$name" = drag ] && seed=28005
    mode "$name" "$seed"
    {
        printf 'for (let i = 0; i < 600 && !(window.rustyac && window.rustyac.frameProof && window.rustyac.launcher); i++) await new Promise((r) => setTimeout(r, 100));\n'
        printf 'return await window.rustyac.frameProof(%s, %s, "%s", 0, 0);\n' "$(js "$m/$name/race.ini")" "$(js "$m/$name/assists.ini")" "$(base64 -w0 "$m/$name/drive.ryin")"
    } > "$m/$name/page.js"
    node web/check.mjs --url "http://127.0.0.1:8137/?seed=$seed" --launcher --script "$m/$name/page.js" --profile "$out/chrome_profile_$name" --port 9337 --timeout 3600 --memory-limit $mem_limit > "$m/$name/page.json" 2> "$m/$name/page.err"
    peak $name "$m/$name/page.json" "$m/$name/page.err"
    node -e 'const r = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8")); require("fs").writeFileSync(process.argv[2], (r.script || {}).race_out || ""); console.log(`step ${(r.script||{}).step}, error ${r.error}`);' "$m/$name/page.json" "$m/$name/page_race_out.json" > "$m/$name/page.txt" 2>&1
    cmp -s "$m/$name/page_race_out.json" "$m/$name/desktop/race_out.json" && verdict "$name: page frameProof race_out.json" IDENTICAL "$(cat "$m/$name/page.txt")" \
        || verdict "$name: page frameProof race_out.json" DIFFERENT "$(cat "$m/$name/page.txt")"
    rm -rf "$out/chrome_profile_$name"  # a folder per page: the browser before can hold its folder a while
done
wait $race_page
peak race "$out/page.json" "$out/page.err"
node -e '
const r = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8"));
const s = r.script || {};
require("fs").writeFileSync(process.argv[2], s.race_out || "");
console.log(`step ${s.step} chain ${s.chain} ${(s.fps||0).toFixed(1)} fps, error ${r.error}`);
' "$out/page.json" "$out/page_race_out.json" > "$out/page.txt" 2>&1
cmp -s "$out/page_race_out.json" "$q/race_out.json" && verdict "page frameProof race_out.json" IDENTICAL "$(cat "$out/page.txt")" \
    || verdict "page frameProof race_out.json" DIFFERENT "$(cat "$out/page.txt")"
kill $sp 2>/dev/null
rm -rf "$out"/chrome_profile*
awk -v l=$mem_limit -v n=$pages '!($2 ~ /^[0-9]+$/ && $2 < l) { bad = 1 } END { exit bad || NR != n }' "$out/peaks.txt" && verdict "page GPU process under $mem_limit MB" IDENTICAL "$(paste -sd, "$out/peaks.txt")" \
    || verdict "page GPU process under $mem_limit MB" DIFFERENT "$(paste -sd, "$out/peaks.txt")"
summary
