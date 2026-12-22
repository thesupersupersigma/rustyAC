#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Custom Shaders Patch mode (Task C3, docs/csp/port_c3.md), against the game's own code with CSP 0.3.2
# (build 4305) live in tools/csp_oracle:
#   words <car>    the game's car built with CSP and without (a copy of its data with VERSION=N), word
#                  by word: only CSP's own words differ (csp_words.py), the tyre pressures as rustyAC's
#                  CSP mode builds them (acd_check --csp --pressures), the first lap armed as it arms it
#   car <car>      the same car, the game's Car::Car (car_oracle) against the port (chassis_compare)
#   refused off|csp  every installed car through acd_check: which are refused, with which reason
#   layouts        track_survey without and with --csp: the six *_fa_2026 layouts load with it (those installed; a new CSP-only layout passes, named)
#   wav <track> <layout>  their WAV_PITCH=extended-N read by the port and by CSP's getFloat
#   air <track>|still  CSP's air density (Task C4a, docs/csp/port_c4.md): the game's car driven 60 s with
#                  CSP live, CSP's own density law, near-ground temperature, ground plane and altitude
#                  table called at every step against crates/rustyac-physics/src/csp/air.rs, bit for bit
#   ode <car>      CSP's double ODE functions and solver kernels against rustyac-ode's f64 ones (Tasks C5c, C5d),
#                  inputs from a Spa drive
#   island <car>   CSP's dxStepIsland against rustyac-ode's csp_step on that car's recorded Spa islands (Task C5d)
#   world <car> <n>  CSP's world step (auto-disable, islands, island steps) against rustyac-ode's csp_world on
#                  n cars' recorded Spa worlds, CSP workers 0 and 7 (Task C5e)
#   collision <car> <n>  CSP's collision step against rustyac-ode's csp_collision on n cars' Spa drive, then
#                  the world stepped on the port's own contacts (Task C5f)
#   core <car> <n>  CSP's cphys:: wrappers built by rustyac-ode's csp_core from the car's own calls, nothing
#                  copied: set-up, every answer and every world step; n=2 is two F2004 that touch (Task C5g)
#   row <car> lap|wall  the whole car with CSP live against rustyac --csp --csp-core, step by step on one tape (Task C5i-b)
#   lua            CSP's own LuaJIT (a fresh state from its lua_newstate, its libraries) against rustyac-lua's
#                  on tools/csp_oracle/lua_snippets.txt, each result's bits, at two MXCSR values (Task C6a)
#   lua env        the same in CSP's car physics Lua state (its ac_common_base, ac_car_cphys) against
#                  csp::lua_env's, tools/csp_oracle/lua_env_snippets.txt (Task C6b)
#   script <car>   the car's Lua script (RSS 3, VRC lithium 2023, the test car tc_all) run by CSP for 4000 Spa steps against csp::car_script
#                  replaying the oracle's tape on CSP's state: every native call and written value (Task C6c)
#   inipp          every .ini under extension/config and the installed cars' and tracks' extension folders,
#                  flattened by CSP's INIpp with Lua on (csp_oracle --inipp) against rustyac-physics'
#                  csp::inipp on rustyAC's LuaJIT (inipp_flat, feature lua), file by file (Tasks C6a-2a/2b, csp_inipp.py)
#   configs        every installed car's and track's CSP configs as rustyAC's loader finds, orders and flattens them
#                  (csp::config, inipp_flat --configs) against the ConfigsCache the game wrote (cache/csp_configs,
#                  Task C6a-2c, csp_configs.py); entries from an older CSP install are skipped, counted
#   kinds bdc_streetspec_s14_v4  every in-process break kind (C5l) on BDC S14's lap, 300 steps, 0 differ at every call (the third run:
#                  piece 10's thermal functions, C5l Resume 41)
#   noblanket tc_thermal  the compound reset (C5l Resume 32): a change forced every 200 steps with tyre blankets off, kinds ~ and +
#   join tyre step  the tyre step's driver (csp::tyre_driver, C5l) on the game's state, 300 steps: BDC S14 to piece 11 as it drives
#                  and wet with every path forced, tc_cosmic to piece 8 with the branches no BDC car takes forced, BDC S14 on the
#                  builders' blocks carried 300 steps (own, C5l Resume 43); locals and memory, 0 differ
#   join montreal  the same join to piece 11, BDC S14 on two whole Montreal tapes (oracle/csp_tapes): kerb strike and sand trap
#   smoke          rustyAC's own CSP mode (Task C5i-a), on CSP's core (--csp-core): both proof cars driven at Spa, the drive replayed twice
# Quick keys (tools/proofs/quick/csp.txt): the case names above; many run in a quick run only when their code changed.
area=csp
. "$(dirname "$0")/lib.sh"
. "$(dirname "$0")/csp_limited.sh"
tool car_oracle
tool chassis_compare
tool csp_oracle
build acd_check cargo build --release --locked --quiet -p rustyac-physics --bin acd_check
build track_survey cargo build --release --locked --quiet -p rustyac-physics --bin track_survey
build inipp_flat cargo build --release --locked --quiet -p rustyac-physics --bin inipp_flat --features lua
CSP=tools/csp_oracle/target/release/csp_oracle.exe
need re/csp/fakeac/dwrite.dll "the AC folder with CSP, a junction made by Task C1 (re/csp/fakeac)"

# the cars CSP makes loadable (docs/csp/content_needs.md, acd_check), then plain cars (rss_formula_rss_3_v6 is plain since its reinstall of 2026-11-17)
extended="bdc_streetspec_350z_v4 bdc_streetspec_ae86_v4 bdc_streetspec_altezza_v4 bdc_streetspec_aristo_v4
bdc_streetspec_e36_v4 bdc_streetspec_miata_v4 bdc_streetspec_r32_v4 bdc_streetspec_rx7_v4 bdc_streetspec_s13_v4
bdc_streetspec_s14_v4 pxw_sl_v4 rss_formula_2010 rss_formula_hybrid_2026 rss_formula_rss_3_v6_2026 vrc_formula_lithium_2023_csp"
plain="ks_ferrari_f2004 bmw_m3_e30 bmw_z4_gt3 rss_formula_rss_3_v6"
still_refused="urd_darche_992_23 vrc_formula_alpha_2025_csp vrc_formula_alpha_2026_csp vrc_formula_beta_2024_csp"
# more cars refused in both modes, whose names no committed file may hold (rule 5: VRC, RSS, URD): one a
# line in tools/proofs/csp_refused.local, git-ignored, kept on this PC
still_refused="$still_refused $(grep -v '^#' tools/proofs/csp_refused.local 2>/dev/null | tr -d '\r' | tr '\n' ' ')"
layouts="ks_barcelona/layout_moto_fa_2026 ks_red_bull_ring/layout_gp_fa_2026 ks_silverstone/gp_fa_2026
montreal/montreal_fa_2026 monza/monza_fa_2026 spa/spa_fa_2026"

# the oracle's own game cfg: CSP's RANDOMIZE_WHEEL_ANGLES=0 (rustyAC's CSP mode), a session that starts
# on the hot-lap line (CSP arms the first lap there), the keyboard (no controls message box)
cfg=$out/cfg
mkdir -p "$cfg/extension"
printf '[CONTROL]\r\nRELEASE_DPAD=1\r\n\r\n[PHYSICS_EXPERIMENTS_DONE]\r\nRANDOMIZE_WHEEL_ANGLES=0\r\n' > "$cfg/extension/general.ini"
printf '[HEADER]\r\nINPUT_METHOD=KEYBOARD\r\n' > "$cfg/controls.ini"
sed -n '/^const RACE_INI: &str = "/,/^";/p' tools/csp_oracle/src/main.rs | sed '1s/.*"//; $d; s/^SPAWN_SET=PIT$/SPAWN_SET=HOTLAP_START/' | sed 's/$/\r/' > "$cfg/race.ini"
grep -q 'SPAWN_SET=HOTLAP_START' "$cfg/race.ini" || { echo "csp_oracle's RACE_INI has no SPAWN_SET=PIT to change" >&2; exit 2; }

# oracle <run> <args...>: one csp_oracle run into $out/runs/<run> (a new folder each time)
oracle() {
    r=$out/runs/$1; shift
    rm -rf "$r"; mkdir -p "$out/runs"
    # every car's CSP record, as real CSP (Task C5k), but RSS 3's unless asked: its record holds the car on its Lua car script (phase 2)
    rec=1; case "$r $*" in *rss_formula_rss_3_v6_2026*) rec=0 ;; esac
    CSP_ORACLE_RECORD=${CSP_ORACLE_RECORD:-$rec} limited 1200 300 1800 "$CSP" "${CSP_ROOT:-re/csp/fakeac}" "$r" "$cfg" "$@" > "$r.txt" 2>&1
}
# stale <car>: the install's data.acd no longer matches its copy in cardata/ (the car was reinstalled
# or updated): its cases say so instead of DIFFERENT
stale() { target/release/acd_check.exe --steps 1 --only "$1" 2>&1 | grep -q "^FAILED $1: files differ"; }
# builders_off <run text>: the builders' first-step lines that differ anywhere but in +0x8cd060's two pointer
# tables, o+0x778..+0x7a8 (not ported, no piece reads them; which of their bytes differ follows the game's
# pointer values, so the check is by range, not by the first differing byte)
builders_off() {
    local l k
    echo "$1" | sed -n '/^B1 builders (record::build)/,/^B1 builders at/p' | grep -E 'differ [1-9]' | while read -r l; do
        case "$l" in "obj: "*) ;; *) echo "$l"; continue;; esac
        case "$l" in *...) echo "$l"; continue;; esac
        for k in ${l#*differ [0-9]* }; do (( ${k#+} >= 0x778 && ${k#+} < 0x7a8 )) || { echo "$l"; break; }; done
    done
}

# tc_all (Task C7): the test car with every ported CSP feature that fits in one car, on the test root
for car in $extended $plain tc_all; do
    keep "words $car" || continue
    tc=; data=cardata/$car
    case $car in
    tc_*) tc=$(cygpath -m "$PWD/ignored/testcars/root"); data=$tc/content/cars/$car/data
        [ -d "$data" ] || { skip "words $car" "no test car (python tools/csp_oracle/testcars.py)"; continue; } ;;
    *) [ -f "cardata/$car/car.ini" ] || { skip "words $car" "no cardata/$car (tools/acd_extract.py)"; continue; }
        stale "$car" && { skip "words $car" "content changed: $car, refresh cardata/"; continue; } ;;
    esac
    # the Vanilla build reads the same data with car.ini's VERSION=extended-N as plain N
    mkdir -p "$out/plain"; rm -rf "$out/plain/$car"; cp -r "$data" "$out/plain/$car"
    sed -i 's/^VERSION=extended\(V2\)\{0,1\}-/VERSION=/' "$out/plain/$car/car.ini"
    if CSP_ROOT=$tc oracle "${car}_van" --car "$car" --car-data "$out/plain/$car" --vanilla && CSP_ROOT=$tc oracle "${car}_csp" --car "$car" ${tc:+--car-data "$data"}; then
        if [ -n "$tc" ]; then
            port=$(target/release/acd_check.exe --steps 1 --csp --pressures --data "$data" | tr -d '\r' | grep -m1 '^PRESSURES ')
        else
            port=$(target/release/acd_check.exe --steps 1 --only "$car" --csp --pressures | tr -d '\r' | grep -m1 '^PRESSURES ')
        fi
        line=$(python tools/proofs/csp_words.py "$out/runs/${car}_van/car_root/car_words.txt" "$out/runs/${car}_csp/car_root/car_words.txt" "$port")
        verdict "words $car" "${line%% |*}" "${line#* | }"
    else
        verdict "words $car" DIFFERENT "csp_oracle failed: $(why "$r.txt" 'error|panic|exit')"
    fi
done

for car in $extended $plain; do
    keep "car $car" || continue
    [ -f "cardata/$car/car.ini" ] || { skip "car $car" "no cardata/$car"; continue; }
    stale "$car" && { skip "car $car" "content changed: $car, refresh cardata/"; continue; }
    rm -rf "$out/rec"
    if "$CO" run --car "$car" --scenario wc_stops --out "$out/rec" --root "$out/root" > "$out/rec_$car.txt" 2>&1; then
        "$CC" run --dir "$out/rec" > "$out/cmp_$car.txt" 2>&1
        if grep -q 'bit-exact: 100 %' "$out/cmp_$car.txt"; then
            verdict "car $car" IDENTICAL "$(grep -m1 -o 'bit-exact: 100 % ([0-9/]*)' "$out/cmp_$car.txt")"
        else
            # a known first difference is EXPECTED (expected_skips.txt "csp car <car> | first step N <value> | why")
            first=$(sed -n 's/.*first difference at step \([0-9]*\): \([^:]*\):.*/step \1 \2/p' "$out/cmp_$car.txt" | head -n 1)
            pin=$(pinned "car $car" "$first")
            [ -n "$pin" ] && verdict "car $car" EXPECTED "$(why "$out/cmp_$car.txt" 'bit-exact') first $first; pinned: $pin" ||
                verdict "car $car" DIFFERENT "$(why "$out/cmp_$car.txt" 'first difference|bit-exact|error')"
        fi
    else
        verdict "car $car" DIFFERENT "car_oracle failed: $(why "$out/rec_$car.txt" 'error|panic|refus')"
    fi
done

# refused off|csp: acd_check over the install; off refuses every extended car for its VERSION (as
# acs.exe does) and the CSP-encrypted ones, --csp only the COSMIC and CSP-encrypted ones, each with its reason. The lists follow the
# install (Task C5j): a listed car no longer installed is left out, a refused car not in the lists passes
# when its reason is the expected one and the verdict names it (add it to the lists above)
installed() { for c; do [ -d "$ac/content/cars/$c" ] && echo "$c"; done | sort | tr '\n' ' '; }
minus() { comm -23 <(tr ' ' '\n' <<< "$1" | grep . | sort) <(tr ' ' '\n' <<< "$2" | grep . | sort) | tr '\n' ' '; }
for mode in off csp; do
    keep "refused $mode" || continue
    flag=; [ $mode = csp ] && flag=--csp
    target/release/acd_check.exe --steps 1 --refused $flag > "$out/acd_$mode.txt" 2>&1
    got=$(grep '^  REFUSED ' "$out/acd_$mode.txt" | tr -d '\r')
    names=$(echo "$got" | awk '{sub(":", "", $2); print $2}' | sort | tr '\n' ' ')
    if [ $mode = off ]; then
        want=$(installed $extended $still_refused)
        bad=$(echo "$got" | grep -v 'VERSION=extended' | grep -vc 'encrypted for Custom Shaders Patch by its maker')
    else
        want=$(installed $still_refused)
        bad=$(echo "$got" | grep -v 'encrypted for Custom Shaders Patch by its maker' | grep -vc 'COSMIC suspension: a later rustyAC version')
    fi
    new=$(minus "$names" "$want"); gone=$(minus "$want" "$names")
    changed=$(grep -o '^FAILED [^:]*: files differ' "$out/acd_$mode.txt" | awk '{sub(":", "", $2); print $2}' | sort -u | tr '\n' ' ')
    if [ -n "$changed" ]; then
        skip "refused $mode" "content changed: ${changed% }, refresh cardata/"
    elif [ -z "$gone" ] && [ "$bad" = 0 ] && grep -q '^RESULT' "$out/acd_$mode.txt"; then
        verdict "refused $mode" IDENTICAL "$(echo "$names" | wc -w) refused, each with the expected reason${new:+; new (add to the lists in csp.sh): ${new% }}"
    else
        verdict "refused $mode" DIFFERENT "refused: $names(want $want), ${gone:+not refused now: ${gone% }; }$bad with another reason"
    fi
done

if keep layouts; then
    target/release/track_survey.exe > "$out/survey_off.md" 2>&1 & s=$!
    target/release/track_survey.exe --csp > "$out/survey_csp.md" 2>&1
    wait $s
    # rows that changed: each one of the six (those installed), refused before and loaded now; a layout not
    # in the list passes when it is refused as CSP-only without --csp and loads with it, named (Task C5j)
    changed=$(diff "$out/survey_off.md" "$out/survey_csp.md" | grep '^> ' | sed 's/^> | `\([^`]*\)`.*/\1/' | tr -d ' ' | sort | tr '\n' ' ')
    want=$(for l in $layouts; do [ -d "$ac/content/tracks/$l" ] && echo "$l"; done | sort | tr '\n' ' ')
    new=$(minus "$changed" "$want"); gone=$(minus "$want" "$changed"); odd=; tick='`'
    for l in $new; do
        row="| $tick${l/\// / }$tick "
        grep -F "$row" "$out/survey_off.md" | grep -q 'made for Custom Shaders Patch only' &&
            ! grep -F "$row" "$out/survey_csp.md" | grep -qE '\*\*refused|\*\*does not load' || odd="$odd$l "
    done
    refused_now=$(grep -cE 'fa_2026.*(\*\*refused|\*\*does not load)' "$out/survey_csp.md")
    if [ -z "$gone$odd" ] && [ "$refused_now" = 0 ] && [ "$(wc -l < "$out/survey_off.md")" = "$(wc -l < "$out/survey_csp.md")" ]; then
        verdict layouts IDENTICAL "the $(echo $want | wc -w) *_fa_2026 layouts load with --csp, nothing else changes${new:+; new CSP-only layouts (add to the list in csp.sh): ${new% }}"
    else
        verdict layouts DIFFERENT "changed: $changed(want $want), ${odd:+changed but not a CSP-only layout: ${odd% }; }$refused_now still refused"
    fi
fi

if echo "$layouts" | tr ' ' '\n' | while read -r l; do keep "wav ${l%/*} ${l#*/}" && exit 0; done; then
    target/release/track_survey.exe --csp --wav-pitch 2>&1 | tr -d '\r' > "$out/wav_port.txt"
fi
for l in $layouts; do
    t=${l%/*}; y=${l#*/}
    keep "wav $t $y" || continue
    file=$ac/content/tracks/$t/$y/data/surfaces.ini
    [ -f "$file" ] || { skip "wav $t $y" "not installed"; continue; }
    port=$(awk -v t="$t" -v y="$y" '$1 == t && $2 == y { print $3 " " $4 }' "$out/wav_port.txt")
    if [ -z "$port" ]; then
        verdict "wav $t $y" DIFFERENT "the port read no WAV_PITCH=extended-N"
    elif oracle "wav_$t" --surfaces "$(cygpath -w "$file")"; then
        game=$(tr -d '\r' < "$out/runs/wav_$t.txt" | awk '$2 == "WAV_PITCH" { print $1 " " $3 }')
        missing=$(echo "$port" | while read -r line; do echo "$game" | grep -qxF "$line" || echo "$line"; done)
        if [ -z "$missing" ]; then
            verdict "wav $t $y" IDENTICAL "$port"
        else
            verdict "wav $t $y" DIFFERENT "port $missing, game: $(echo "$game" | head -n 2 | tr '\n' ' ')"
        fi
    else
        verdict "wav $t $y" DIFFERENT "csp_oracle failed: $(why "$out/runs/wav_$t.txt" 'error|panic|exit')"
    fi
done

# air <case>: track:ambient:road:wind, the highest and the lowest table tracks installed beside Spa, an
# unstable (road warmer), a calm and a stable (road colder) case; still = the car standing
tape=oracle/game/car_random.ryin
for c in spa:spa:14:20:3 ks_black_cat_county:ks_black_cat_county:26:38:0 ks_zandvoort:ks_zandvoort:18:16:6 still:spa:14:20:3; do
    name=${c%%:*}; spec=${c#*:}
    keep "air $name" || continue
    [ -f "$tape" ] || { skip "air $name" "no $tape (car_oracle run --scenario random)"; continue; }
    flag=; [ $name = still ] && flag=--still
    if oracle "air_$name" --car ks_ferrari_f2004 --drive "$(cygpath -w "$tape")" $flag --air "$spec"; then
        run=$out/runs/air_$name.txt
        line=$(tr -d '\r' < "$run" | grep -m1 '^air: [0-9]* steps')
        if grep -q '^air: altitude table: .* all as CSP' "$run" && [ "$(grep -c '^air: grid: .* 0 differ' "$run")" = 2 ]             && echo "$line" | grep -q '^air: 20001 steps, differ: plane 0, height 0, temperature 0, density 0'; then
            verdict "air $name" IDENTICAL "${line#air: }"
        else
            verdict "air $name" DIFFERENT "$(why "$run" '^air|error|panic|fault')"
        fi
    else
        verdict "air $name" DIFFERENT "csp_oracle failed: $(why "$out/runs/air_$name.txt" 'error|panic|fault|exit')"
    fi
done

# lua: Lua chunks (arithmetic, math.*, string <-> number, hot loops run as traces, build-option probes)
# run by CSP's LuaJIT in the oracle and by rustyac-lua's built from source, results as bits (Task C6a)
if keep "lua"; then
    if oracle lua --lua tools/csp_oracle/lua_snippets.txt; then
        run=$out/runs/lua.txt
        l1=$(tr -d '\r' < "$run" | grep -m1 '^lua MXCSR 0x1f80: ')
        l2=$(tr -d '\r' < "$run" | grep -m1 '^lua MXCSR 0x9fc0: ')
        if echo "$l1" | grep -qE ': [0-9]{3,} snippets, 0 differ$' && echo "$l2" | grep -qE ': [0-9]{3,} snippets, 0 differ$'; then
            verdict "lua" IDENTICAL "${l1#lua MXCSR 0x1f80: } under both MXCSR"
        else
            verdict "lua" DIFFERENT "$l1 / $l2 $(why "$run" '^lua 0x|error|panic|fault')"
        fi
    else
        verdict "lua" DIFFERENT "csp_oracle failed: $(why "$out/runs/lua.txt" 'error|panic|fault|exit')"
    fi
fi

# lua env: the same in CSP's car physics state (opener mode 0, CSP's ac_common_base and ac_car_cphys out of
# dwrite.dll) and in csp::lua_env's: maths types, class, tostring, ffi.C, table extension, key lists (Task C6b)
if keep "lua env"; then
    if oracle lua_env --lua-env tools/csp_oracle/lua_env_snippets.txt; then
        run=$out/runs/lua_env.txt
        l1=$(tr -d '' < "$run" | grep -m1 '^lua MXCSR 0x1f80: ')
        l2=$(tr -d '' < "$run" | grep -m1 '^lua MXCSR 0x9fc0: ')
        if echo "$l1" | grep -qE ': [0-9]{2,} snippets, 0 differ$' && echo "$l2" | grep -qE ': [0-9]{2,} snippets, 0 differ$'; then
            verdict "lua env" IDENTICAL "${l1#lua MXCSR 0x1f80: } under both MXCSR"
        else
            verdict "lua env" DIFFERENT "$l1 / $l2 $(why "$run" '^lua 0x|error|panic|fault')"
        fi
    else
        verdict "lua env" DIFFERENT "csp_oracle failed: $(why "$out/runs/lua_env.txt" 'error|panic|fault|exit|CSP Lua')"
    fi
fi

# script <car>: the car's own Lua script (Task C6c part 3): CSP runs it for 4000 Spa steps and the oracle tapes
# each step's car state in, every script native call (arguments, results) and what the script wrote; the port
# (csp::car_script on rustyAC's LuaJIT) replays the tape fed CSP's state and must call and write the same.
# A read watch (CSP_ORACLE_READS=sim) lists what the script read of the sim state: only the fields
# csp::car_script::PORTED fills may show, so a script reading sim.frame (+152) or any other unported field fails.
# Sim only: the car state is a heap block, and page guards on its pages (shared with other threads' heap
# lists) make ntdll's SList pop fault (+ExpInterlockedPopEntrySListFault) reach the oracle as a crash
for car in rss_formula_rss_3_v6_2026 vrc_formula_lithium_2023_csp tc_all; do
    keep "script $car" || continue
    tc=; data=$ac/content/cars/$car/data
    case $car in tc_*) tc=$(cygpath -m "$PWD/ignored/testcars/root"); data=$tc/content/cars/$car/data
        [ -d "$data" ] || { skip "script $car" "no test car (python tools/csp_oracle/testcars.py)"; continue; } ;; esac
    brk=84c500I,84c505O,10aed20S,10ae6e0S,84f980S,489f40S,48a250S,857c00S,fee8b0S,feeb10S,859620S
    r=$out/runs/script_$car
    if CSP_ROOT=$tc CSP_ORACLE_READS=sim CSP_ORACLE_RECORD=1 CSP_ORACLE_FRAMES=11 CSP_ORACLE_LOADER=use CSP_ORACLE_BREAK_SETUP=1 CSP_ORACLE_PORT=1 CSP_ORACLE_BREAK=$brk \
        oracle "script_$car" --car $car ${tc:+--car-data "$data"} --track "${tc:-$ac}/content/tracks/spa" --drive "$(cygpath -w "$(drive oracle/game/track_spa_lap.ryin)")" --workers 0 --steps 4000 \
        && [ -s "$r/car_root/script_tape.bin" ]; then
        "$CSP" --script-replay "$r/car_root/script_tape.bin" "$data" re/csp/fakeac/dwrite.dll > "$r.replay.txt" 2>&1
        line=$(tr -d '\r' < "$r.replay.txt" | grep -m1 '^script replay: ')
        # the sim bytes PORTED fills: 325, 436
        unported=$(tr -d '\r' < "$r/car_root/script_reads.txt" 2>/dev/null | awk '!($1=="sim"&&($2==325||$2==436)){printf "%s+%s ", $1, $2}')
        if [ ! -s "$r/car_root/script_reads.txt" ]; then
            verdict "script $car" DIFFERENT "no script_reads.txt from the read watch"
        elif [ -n "$unported" ]; then
            verdict "script $car" DIFFERENT "the script reads unported state bytes: $unported"
        elif [ "$line" = "script replay: 4000 steps identical" ]; then
            verdict "script $car" IDENTICAL "4000 steps: every native call, written value and read sim field"
        else
            verdict "script $car" DIFFERENT "${line:-$(why "$r.replay.txt" 'error|panic|CSP Lua')}"
        fi
    else
        verdict "script $car" DIFFERENT "csp_oracle failed: $(why "$r.txt" 'error|panic|fault|exit')"
    fi
done

# inipp: CSP's INIpp with Lua ($" " expressions, [FUNCTION], [USE]) against the port (Tasks C6a-2a/2b)
if keep "inipp"; then
    list=$out/inipp_list.txt
    find "$ac/extension/config" "$ac"/content/cars/*/extension "$ac"/content/tracks/*/extension -iname '*.ini' 2> /dev/null | sort > "$list"
    if oracle inipp --inipp "$list"; then
        target/release/inipp_flat.exe "$list" re/csp/fakeac/dwrite.dll > "$out/runs/inipp_ours.txt" 2>&1
        line=$(python tools/proofs/csp_inipp.py "$out/runs/inipp.txt" "$out/runs/inipp_ours.txt" 2>&1)
        verdict "inipp" "${line%% |*}" "${line#* | }"
    else
        verdict "inipp" DIFFERENT "csp_oracle failed: $(why "$out/runs/inipp.txt" 'error|panic|fault|exit')"
    fi
fi

# configs: CSP's car and track config loader against the configs cache CSP wrote when the game ran (Task C6a-2c)
if keep "configs"; then
    mkdir -p "$out/runs"
    if target/release/inipp_flat.exe --configs "$ac" re/csp/fakeac/dwrite.dll > "$out/runs/configs_ours.txt" 2> "$out/runs/configs_err.txt"; then
        line=$(python tools/proofs/csp_configs.py "$ac" "$out/runs/configs_ours.txt" 2>&1)
        verdict "configs" "${line%% |*}" "${line#* | }"
    else
        verdict "configs" DIFFERENT "inipp_flat --configs failed: $(why "$out/runs/configs_err.txt" 'error|panic')"
    fi
fi

# ode <car>: CSP's double ODE (Task C5c, docs/csp/core.md): a 600-step Spa drive logs the inputs of its
# rotation functions and dxStepBody (breakpoint dumps), then rustyac-ode's f64 functions against CSP's own on those,
# edge values and random bits, at two MXCSR values (26 lines, each "0 differ"); the ball, fixed, contact and dball joint rows take the drive's bodies;
# then the solver kernels (Task C5d, csp_matrix) on 1..40-row matrices from the drive's values and dSolveLCP (csp_lcp) on step-shaped problems (24 lines, each "0 differ")
lap=oracle/game/track_spa_lap.ryin
for car in ks_ferrari_f2004 rss_formula_rss_3_v6_2026; do
    keep "ode $car" || continue
    [ -f "$lap" ] || { skip "ode $car" "no $lap"; continue; }
    if CSP_ORACLE_BREAK=168b7b0d,168b990d,168bca0d,16c61b0b oracle "ode_drive_$car" --car $car --track "$ac/content/tracks/spa" --drive "$(cygpath -w "$lap")" --workers 0 --steps 600 \
        && oracle "ode_$car" --ode "$(cygpath -aw "$out/runs/ode_drive_$car/car_root/breaks.txt")" \
        && oracle "solver_$car" --solver "$(cygpath -aw "$out/runs/ode_drive_$car/car_root/breaks.txt")"; then
        run=$out/runs/ode_$car.txt; srun=$out/runs/solver_$car.txt
        if [ "$(tr -d '\r' < "$run" | grep -c '^ode [a-z_0-9]* mxcsr 0x[0-9a-f]*: [0-9]* inputs, 0 differ')" = 26 ] \
            && [ "$(tr -d '\r' < "$srun" | grep -c '^solver [a-z_0-9]* mxcsr 0x[0-9a-f]*: [0-9]* inputs, 0 differ')" = 24 ]; then
            verdict "ode $car" IDENTICAL "11 functions + contact and dball rows + 10 solver kernels + dSolveLCP x 2 MXCSR, $(tr -d '\r' < "$run" | grep -m1 '^ode: ' | cut -d' ' -f2-6) from the drive, 0 differ"
        else
            verdict "ode $car" DIFFERENT "$(why "$run" '^ode|error|panic|fault') $(why "$srun" '^solver|error|panic|fault')"
        fi
    else
        verdict "ode $car" DIFFERENT "csp_oracle failed: $(why "$r.txt" 'error|panic|fault|exit')"
    fi
done

# island <car>: CSP's dxStepIsland (Task C5d, csp_step): a 600-step Spa drive records every island at
# dxStepIsland's entry, at dxSolveLCP's entry and after the world step (CSP_ORACLE_ISLANDS, every joint given a
# feedback block), then rustyac-ode steps each recorded island from the same state: bodies, joint feedback
# and the solver's inputs bit for bit (one line, "0 differ, solver inputs 0 differ")
for car in ks_ferrari_f2004 rss_formula_rss_3_v6_2026; do
    keep "island $car" || continue
    [ -f "$lap" ] || { skip "island $car" "no $lap"; continue; }
    bin=$out/runs/island_$car.bin; rm -f "$bin"
    if CSP_ORACLE_BREAK=16c24b0i,16c6d00w,16ffe10l CSP_ORACLE_ISLANDS="$(cygpath -aw "$bin")" CSP_ORACLE_FEEDBACK=1         oracle "island_drive_$car" --car $car --track "$ac/content/tracks/spa" --drive "$(cygpath -w "$lap")" --workers 0 --steps 600         && [ -s "$bin" ]; then
        run=$out/runs/island_$car.txt
        "$CSP" --islands "$(cygpath -aw "$bin")" > "$run" 2>&1
        line=$(tr -d '\r' < "$run" | grep -m1 '^island ')
        if echo "$line" | grep -q '^island 600 steps, 600 islands (.*): 0 differ, solver inputs 0 differ'; then
            verdict "island $car" IDENTICAL "${line#island }"
        else
            verdict "island $car" DIFFERENT "$(why "$run" '^island|^step|error|panic')"
        fi
        rm -f "$bin"
    else
        verdict "island $car" DIFFERENT "csp_oracle failed: $(why "$out/runs/island_drive_$car.txt" 'error|panic|fault|exit')"
    fi
done

# world <car> <n>: CSP's world step (Task C5e, csp_world): a 600-step Spa drive with n cars (20 m apart along
# the spawn heading) records the whole ODE world before the auto-disable / island build and after the islands
# were stepped (CSP_ORACLE_ISLANDS, records 4 and 5), once with CSP's worker count 0 and once with 7; rustyac-ode's
# CspWorld steps every recorded world (the recorded contacts fed in): every body, its auto-disable state and every
# joint feedback bit for bit in both recordings, and both recordings' after-states the same (hash)
for car in ks_ferrari_f2004 rss_formula_rss_3_v6_2026; do
    for n in 1 3; do
        keep "world $car $n" || continue
        [ -f "$lap" ] || { skip "world $car $n" "no $lap"; continue; }
        lines=
        for w in 0 7; do
            bin=$out/runs/world_${car}_${n}_$w.bin; rm -f "$bin"
            run=$out/runs/world_${car}_${n}_$w.txt
            if CSP_ORACLE_BREAK=16c7650a,92ea7dz CSP_ORACLE_ISLANDS="$(cygpath -aw "$bin")" CSP_ORACLE_FEEDBACK=1 oracle "world_drive_${car}_${n}_$w" --car $car --track "$ac/content/tracks/spa" --drive "$(cygpath -w "$lap")" --cars $n --workers $w --steps 600 && [ -s "$bin" ]; then
                "$CSP" --world "$(cygpath -aw "$bin")" > "$run" 2>&1
            else
                echo "csp_oracle failed: $(why "$out/runs/world_drive_${car}_${n}_$w.txt" 'error|panic|fault|exit')" > "$run"
            fi
            rm -f "$bin"
            lines="$lines$(tr -d '\r' < "$run" | grep -m1 '^world \|^csp_oracle failed')
"
        done
        w0=$(echo "$lines" | sed -n 1p); w7=$(echo "$lines" | sed -n 2p)
        if echo "$w0" | grep -q "^world 600 steps, $((600 * n)) islands, .*: 0 differ, after " && [ "$w0" = "$w7" ]; then
            verdict "world $car $n" IDENTICAL "${w0#world } (workers 7 the same)"
        else
            verdict "world $car $n" DIFFERENT "workers 0: $w0 / workers 7: $w7 $(why "$out/runs/world_${car}_${n}_0.txt" '^step|panic')"
        fi
    done
done

# collision <car> <n>: CSP's collision step (Task C5f, csp_collision): a 600-step Spa drive with n cars (CSP
# workers 0) where, at every step, the oracle copies CSP's geoms, spaces, bodies and kept pairs into the port's
# Collision and runs CspWorld::collide, then compares the contact joints CSP made (order and every word), the
# kept pairs, every box's OPCODE cache and every geom's flags, box and pose; 8 made-up poses a step through CSP's
# space computeAABB against the port's refresh (both MXCSR settings, NaN against NaN counted apart). The world
# is recorded with the port's joints (record 6) and CspWorld steps every recorded world on them instead of
# CSP's: every body and joint feedback bit for bit
for car in ks_ferrari_f2004 rss_formula_rss_3_v6_2026; do
    for n in 1 3; do
        keep "collision $car $n" || continue
        [ -f "$lap" ] || { skip "collision $car $n" "no $lap"; continue; }
        bin=$out/runs/collision_${car}_${n}.bin; rm -f "$bin"
        run=$out/runs/collision_${car}_${n}.txt
        drive=$out/runs/collision_drive_${car}_${n}.txt
        if CSP_ORACLE_BREAK=92c2b0q,16c7650a,92ea7dz CSP_ORACLE_ISLANDS="$(cygpath -aw "$bin")" CSP_ORACLE_FEEDBACK=1 oracle "collision_drive_${car}_${n}" --car $car --track "$ac/content/tracks/spa" --drive "$(cygpath -w "$lap")" --cars $n --workers 0 --steps 600 && [ -s "$bin" ]; then
            "$CSP" --world "$(cygpath -aw "$bin")" > "$run" 2>&1
        else
            echo "csp_oracle failed: $(why "$drive" 'error|panic|fault|exit')" > "$run"
        fi
        rm -f "$bin"
        col=$(tr -d '\r' < "$drive" | grep -m1 '^collision: ')
        wld=$(tr -d '\r' < "$run" | grep -m1 '^world \|^csp_oracle failed')
        if echo "$col" | grep -q "^collision: 300 static + 300 dynamic steps, 600 compared (.*), 0 differ, not ported {};.* 0x1f80 [0-9]* cases 0 differ .* 0x9fc0 [0-9]* cases 0 differ" &&
            echo "$wld" | grep -q "^world 600 steps (600 on the port's contacts), $((600 * n)) islands, .*: 0 differ, after "; then
            verdict "collision $car $n" IDENTICAL "$(echo "$col" | sed 's/^collision: //; s/; (class.*made-up/; made-up/') / ${wld#world }"
        else
            verdict "collision $car $n" DIFFERENT "$col / $wld $(why "$drive" '^  step|^  pose|panic')"
        fi
    done
done

# core <car> <n>: CSP's car physics core (Task C5g, csp_core): every call the car makes into CSP's cphys::
# wrappers (tools/csp_oracle/wrappers.txt, the wrapper vtables' functions) is done again on the port, which
# builds its own bodies, joints, colliders, spaces and contacts from them and nothing else: the answers
# (getters, creators) against CSP's returns and, at every world step's entry, every body, joint, car space,
# geom, kept pair and the contact load against CSP's. n=2: car 0 parked, car 1 5.5 m behind drives into it
# (1600 steps, contacts from step ~800), CSP's trimesh-trimesh collider also called on the live pair and 8
# moved shadows against csp_ttl. The world is recorded with the port's joints (record 6) and CspWorld steps
# every recorded world on them: the contact joints word for word, every body and joint bit for bit.
# C5h: the track rays too (+0x92fac0 set-up, +0x92b970 tyre): the port's own Embree scene and ODE ray,
# CSP's Embree-ready race pinned to the port's (932900y), CSP's Embree device "threads=1" (18d4260n)
# C5i-a: the port's track and car colliders are built by rustyAC's loaders (CSP_ORACLE_LOADER=use), each
# also compared with CSP's own ("loader track/car" lines, 0 differ).
for cn in "ks_ferrari_f2004 1" "rss_formula_rss_3_v6_2026 1" "ks_ferrari_f2004 2"; do
    set -- $cn; car=$1; n=$2
    keep "core $car $n" || continue
    [ -f "$lap" ] || { skip "core $car $n" "no $lap"; continue; }
    bin=$out/runs/core_${car}_${n}.bin; rm -f "$bin"
    run=$out/runs/core_${car}_${n}.txt
    drive=$out/runs/core_drive_${car}_${n}
    brk=$(sed 's/$/p/' tools/csp_oracle/wrappers.txt | paste -sd,),1688ab0p,16c7650a,92ea7dz,932900y,18d4260n
    steps=600; extra=
    [ $n = 2 ] && { steps=1600; brk=$brk,16bc1b0t; extra="CSP_ORACLE_GAP=5.5 CSP_ORACLE_PARK=1"; }
    # (a subshell: `oracle` is a function, `env` cannot run it)
    if ( [ -n "$extra" ] && export $extra; CSP_ORACLE_LOADER=use CSP_ORACLE_BREAK=$brk CSP_ORACLE_ISLANDS="$(cygpath -aw "$bin")" CSP_ORACLE_PORT=1 CSP_ORACLE_BREAK_SETUP=1 oracle "core_drive_${car}_${n}" --car $car --track "$ac/content/tracks/spa" --drive "$(cygpath -w "$lap")" --cars $n --workers 0 --steps $steps ) && [ -s "$bin" ]; then
        "$CSP" --world "$(cygpath -aw "$bin")" > "$run" 2>&1
    else
        echo "csp_oracle failed: $(why "$drive.txt" 'error|panic|fault|exit')" > "$run"
    fi
    rm -f "$bin"
    prt=$(tr -d '\r' < "$drive.txt" | grep -m1 '^port: ')
    stop=$(tr -d '\r' < "$drive.txt" | grep -m1 '^port stopped')
    ttl=$(tr -d '\r' < "$drive.txt" | grep -m1 '^ttl live ')
    wld=$(tr -d '\r' < "$run" | grep -m1 '^world \|^csp_oracle failed')
    ldr=$(tr -d '\r' < "$drive.txt" | grep '^loader ' | paste -sd' ')
    if [ -z "$stop" ] && echo "$ldr" | grep -q "^loader .*settings same" && ! echo "$ldr" | grep -q "[1-9][0-9]* differ" && echo "$prt" | grep -q "^port: $((2 * steps)) world steps compared, 0 differ; answers set-up [0-9]* (0 wrong), steps [0-9]* (0 wrong)" &&
        { [ $n = 1 ] || echo "$ttl" | grep -q "^ttl live [1-9][0-9]* calls 0 differ, shadow [1-9][0-9]* calls 0 differ"; } &&
        echo "$wld" | grep -q "^world $steps steps ($steps on the port's contacts), .*: 0 differ, after "; then
        verdict "core $car $n" IDENTICAL "$(echo "$prt" | sed 's/^port: //; s/; calls.*//') ${ttl:+/ $ttl }/ ${wld#world }"
    else
        verdict "core $car $n" DIFFERENT "$stop $ldr / $prt / $ttl / $wld $(why "$drive.txt" '^  world step|^  body|panic')"
    fi
done

# row <car> <drive>: the whole car, step by step (Task C5i-b): CSP live drives the tape (csp_oracle,
# every car state after every step, states.bin), rustyac --csp replays the same tape on the same machine
# (--physics-states), csp_oracle --compare-states compares every value of the two. CSP's car collision
# callback +0x587cc0 is checked in process at every call (Task C5i-c, CSP_ORACLE_BREAK kind f: the port's
# csp_hit on the same inputs and car fields; a call that differs is DIFFERENT). The first differing value
# printed skips the state fields only CSP's getPhysicsState hook (+0x590220) or rustyAC's view fill (the
# view list below). A row whose first difference is the one expected_skips.txt pins is EXPECTED (Task
# C5i-c). The two row (Task C5i-c): car 1 parked 5.5 m ahead of car 0 along the spawn's tail, on rustyAC's
# parked controls (CSP_ORACLE_PARK=last; the tape's opponent and oracle_gap), 0.2 m higher than the spawn
# (Task C5j: the road climbs ~19 cm there, at the spawn's height it started sunk; oracle_lift)
# CSP_ORACLE_RECORD=1: RSS 3's record too (Task C5k; it holds the car on its Lua script, BDC S14's turns on CSP's own tyre contact, both pinned)
# (Task A2: view.rs fills the rest as Car::getPhysicsState does; actions_state's buttons live in the input layer.
# csp_view: on the CSP rows only, the members CSP's getPhysicsState hook +0x590220 writes, not ported yet, and the
# ride height taken over its ground plane)
view='actions_state'
csp_view='ground_plane|normalized_spline_position|acc_g|wheel_angular_speed|ride_height'
for row in "ks_ferrari_f2004 lap 4000" "rss_formula_rss_3_v6_2026 lap 4000" "bdc_streetspec_s14_v4 lap 4000" "bdc_streetspec_350z_v4 lap 4000" "bdc_streetspec_ae86_v4 lap 4000" "bdc_streetspec_altezza_v4 lap 4000" "bdc_streetspec_aristo_v4 lap 4000" "bdc_streetspec_e36_v4 lap 4000" "bdc_streetspec_miata_v4 lap 4000" "bdc_streetspec_r32_v4 lap 4000" "bdc_streetspec_rx7_v4 lap 4000" "bdc_streetspec_s13_v4 lap 4000" "tc_thermal lap 4000" "tc_inertia lap 4000" "tc_inertia vanilla 4000" "tc_all lap 4000" "ks_ferrari_f2004 wall 6667" "ks_ferrari_f2004 two 1600"; do
    set -- $row; car=$1; kind=$2; steps=$3
    keep "row $car $kind" || continue
    tape=$lap; [ $kind = wall ] && tape=oracle/game/collide_spa_wall_high.ryin
    [ -f "$tape" ] || { skip "row $car $kind" "no $tape"; continue; }
    # a test car (Task C5l Resume 14, tc_*: VERSION 10 with CSP's extended tyre and no script, rows 7 and 8
    # on its path): both sides on the test root tools/csp_oracle/testcars.py builds
    tc=; case $car in tc_*) tc=$(cygpath -m "$PWD/ignored/testcars/root")
        [ -d "$tc/content/cars/$car/data" ] || { skip "row $car $kind" "no test car (python tools/csp_oracle/testcars.py)"; continue; } ;; esac
    tape=$(drive "$tape")  # on the farm: a copy naming its own AC folder
    build rustyac cargo build --release --locked --quiet -p rustyac-game --bin rustyac
    r=$out/runs/row_${car}_$kind
    # the lap tape has no collide keys, so rustyac would replay with collisions off; the game always collides
    cars=1; more=; [ $kind = wall ] || more="\\noracle_collide=1\\noracle_collider_mesh=1\\noracle_mesh_bounce_vel=0000028b\\noracle_no_collision_steps=0\\noracle_floor=0"
    [ $kind = two ] && { cars=2; more="$more\\nopponent=$car:parked\\noracle_gap=-5.5\\noracle_lift=0.2"; }
    # CSP_ORACLE_LOADER: the cars' own collider.kn5 as the port has, not the oracle's stand-in 0.6 m box
    # (Task C5j: with the box, the two row's cars met differently from step 620)
    # Task K2: the vanilla row is the lap with neither side on CSP (csp_oracle --vanilla, no csp=1; no CSP callback to check)
    van=; mode='\ncsp=1\ncsp_core=1'; [ $kind = vanilla ] && { van=--vanilla; mode=; }
    ( [ $kind = two ] && export CSP_ORACLE_PARK=last CSP_ORACLE_GAP=-5.5 CSP_ORACLE_LIFT=0.2
      # +0x6a84a0 (row 8, CSP's addTyreForcesV10): counted in the line; VRC, RSS 3 and the test cars enter it every step (C5l Resume 28)
      [ -z "$van" ] && export CSP_ORACLE_RECORD=1 CSP_ORACLE_BREAK=587cc0f,6a84a0
      CSP_ROOT=$tc CSP_ORACLE_LOADER=use oracle "row_${car}_$kind" --car $car ${tc:+--car-data $tc/content/cars/$car/data} --track "${tc:-$ac}/content/tracks/spa" --drive "$(cygpath -w "$tape")" --workers 0 --cars $cars --steps $steps $van )
    # the tape for rustyac: this car (and the parked one), CSP mode on CSP's core unless vanilla, cut after its first $steps steps (40 bytes a step)
    perl -0777 -pe "s/^car=.*\$/car=$car/m; s/\nend\n/$more$mode\nend\n/" "$tape" > "$r.ryin.full"
    head -c $((steps * 40 + $(perl -0777 -ne 'print index($_, "\nend\n") + 5' "$r.ryin.full"))) "$r.ryin.full" > "$r.ryin"
    # RUSTYAC_CSP_STRICT: the driver's heap panics on a byte its builder never wrote (C5l Resume 34)
    ( [ -n "$tc" ] && export AC_ROOT=$(cygpath -w "$tc")
      RUSTYAC_CSP_STRICT=1 rustyac target/release/rustyac.exe --replay "$r.ryin" --headless --no-shm --physics-threads 0 --state-hash --physics-states "$r.port.bin" > "$r.port.txt" 2>&1 )
    if [ -s "$r/car_root/states.bin" ] && [ -s "$r.port.bin" ]; then
        "$CSP" --compare-states "$r/car_root/states.bin" "$r.port.bin" $cars > "$r.cmp.txt" 2>&1
    else
        echo "csp_oracle failed: $(why "$r.txt" 'error|panic|fault|exit') / rustyac: $(why "$r.port.txt" 'error|panic|rustyac:')" > "$r.cmp.txt"
    fi
    hit=$(tr -d '\r' < "$r.txt" | grep -m1 '^car collision callback' | sed 's/^car collision callback (+0x587cc0): //')
    # a run that drove but never called it (Task C5k: the oracle's CSP holds RSS 3 asleep) prints no line: none differ
    [ -z "$hit" ] && tr -d '\r' < "$r.txt" | grep -q '^drove ' && hit="0 calls, 0 differ from the port's csp_hit, 0 mass scales differ from the port's"
    row8=0; [ -z "$van" ] && { row8=$(tr -d '\r' < "$r/car_root/breaks.txt" 2> /dev/null | grep -c ' 0x6a84a0 '); hit="$hit; row 8 entries: $row8"; }
    eq=$(tr -d '\r' < "$r.cmp.txt" | grep '^car [0-9]*: ' | sed 's/ values equal at every step//' | paste -sd ',')
    # Task C9: the display-only members (csp_view, the surface's sector_id / collision_category, anti_squat) on
    # their own line, so a pin is never on a value that hides the physics behind it (C5l Resume 47)
    cmp=$(tr -d '\r' < "$r.cmp.txt" | grep -vE "^  step [0-9]+ ($view)\[")
    disp=; [ -z "$van" ] && disp=$(echo "$cmp" | grep -E "^  step [0-9]+ (($csp_view|anti_squat)\[|tyre_surface_def\[[0-9]+\]: game (sector_id|collision_category):)")
    [ -n "$disp" ] && cmp=$(echo "$cmp" | grep -vxF "$disp")
    shown=; [ -n "$disp" ] && shown="; display only (the view's task): $(echo "$disp" | wc -l) values, from step $(echo "$disp" | awk '{ print $2 }' | sort -n | head -n 1)"
    # per car, the last step at which every physics value is still equal
    upto=$(echo "$cmp" | awk '/^car [0-9]+:/ { c = $2; sub(":", "", c); n[c] } /^  step / && !(c in f) { f[c] = $2 }
        END { for (k in n) printf "%scar %s %s", (s++ ? ", " : ""), k, !(k in f) ? "every step" : f[k] == 0 ? "none" : "to step " f[k] - 1 }')
    upto="; physics equal: $upto"
    # the earliest first difference of any car, past the view and display lists: "car <n> step <s> <value>: ..."
    first=$(echo "$cmp" | awk '/^car [0-9]+:/ { c = $2; sub(":", "", c) }
        /^  step / && !(c in f) { f[c] = $2; l[c] = $0 }
        END { b = ""; for (k in f) if (b == "" || f[k] + 0 < f[b] + 0 || (f[k] + 0 == f[b] + 0 && k + 0 < b + 0)) b = k
              if (b != "") { s = l[b]; sub(/^  /, "", s); print "car " b " " s } }')
    pin=$(pinned "row $car $kind" "$first")
    # mass scales that differ, pinned in expected_skips.txt as "first callback" (a known contact-maker gap): then the states as usual
    scales=; echo "$hit" | grep -q " 0 mass scales differ" && scales=ok
    [ -z "$scales" ] && cpin=$(pinned "row $car $kind" callback) && [ -n "$cpin" ] && scales=pinned && hit="$hit (pinned: $cpin)"
    if ! echo "$hit" | grep -q " 0 differ from the port's csp_hit" || [ -z "$scales" ]; then
        verdict "row $car $kind" DIFFERENT "$steps steps: the callback: ${hit:-no line (the oracle did not finish?)}"
    elif [ -z "$first" ] && [ "$(tr -d '\r' < "$r.cmp.txt" | grep -cE '^car [0-9]+: [0-9]+ of [0-9]+ values')" = $cars ]; then
        # every value past the view list equal at every step (the view list's fields only one side fills)
        verdict "row $car $kind" IDENTICAL "$steps steps, every value past the view list equal: $eq$shown; callback $hit"
    elif [ -n "$pin" ]; then
        verdict "row $car $kind" EXPECTED "$steps steps: $eq$upto; first physics: $first; pinned: $pin$shown; callback $hit"
    else
        verdict "row $car $kind" DIFFERENT "$steps steps: ${eq:-$(head -n 1 "$r.cmp.txt")}$upto; first physics: $first$shown; callback $hit"
    fi
done

# kinds: every in-process break kind of C5l (tyre_rate..tyre_finish, rays, tyre_d, sctm/solve, sectors, heat, hub)
# on BDC S14's lap, 300 steps, CSP's function against its port at every call: a difference anywhere fails it.
# Two runs: kinds J and X both break at +0x6a511d (C5l Resume 30); the second with water on the tyres (the wet grip, Resume 40)
if keep "kinds bdc_streetspec_s14_v4"; then
    tape=$(drive "$lap"); r=$out/runs/kinds; bad=
    for brk in 6a0893T,6a0cd7T,6a0cdaF,6a0fbaF,6a1438F,6a1495Y,6a27f2Y,6a3ad5Y,6a2838Y,91aac0B,6a5c50C,6aabf0D,6aad30D,69ee20D,8cae80D,6a3f27Q,6a4109Q,6a449bQ,6a27f7E,6a2c40E,6a3972E,6a3974E,6a14baE,6a1475E,6a3a30E,6a3e3dE,6a3adaE,6a3bf5E,6a3ecaE,6a3ecdE,6a3993E,6a39a0E,6a39a8E,6a449eX,6a4b1cX,6a4b21X,6a4cecX,6a4d88X,6a4f60X,6a5045X,6a511dX,68fc60Z,8cdbe0Z,8cd610Z,68f390Z,68f640Z,8cd7a0Z,68f820Z,690f70^,68fd60^,69061d^,690622^,8c97a0~,6a0711~,6a089b~,6ae3f0+,6ad300+,6adcc0+,6ad790+,6adb60+,118a080+,118a13d+,934f90+,5be163+,5be1d6+,587cc0f,58dc23M,58df1dM \
               6a511dJ,6a5365J,6a536aJ,6a53cdJ,6a53f2J,6a5417J,6a5429J,6a542fJ,6a5470J,6a5475J,6a547eJ,6a5483J,6a549dJ,6a5568J,6a556dJ,6a55f9J,6a5626J,6a562cJ,6a563eJ,6a5644J,6a582bJ,6a58b8J,6a58c8J,6a58d5J,6a59a9J,6a5a4eJ,6a5a9aJ,6a5a89J,6a5ad7J,6a5b1fJ,6a5babJ,6a5bdaJ,18d41e0P,6a65e0%,6a65fa%,6a66d7%,8cc4c0%,8cce3e% \
               6a69a0+,6a6fe0+,8c9f50+,8c9d00+,b102a0+,6ad300+,6adcc0+,6a6e60+,6a6e80+,6a6f37+,6a6f57+,6a6d7c+,6a6da5+,6a6dc2+,6a6c5c+,6a6d21+,6a6d55+,6a6e9c+,6a6e25+,6a6eaf+,6a6f70+; do
        n=kinds_${brk%%[A-Z+]*}; mkdir -p "$out/runs/$n"
        CSP_ORACLE_WET=water,rain CSP_ORACLE_EXT="$(cygpath -wa "$out/runs/$n")\ext.bin" CSP_ORACLE_LOADER=use CSP_ORACLE_BREAK=$brk oracle "$n" --car bdc_streetspec_s14_v4 \
            --track "$ac/content/tracks/spa" --drive "$(cygpath -w "$tape")" --workers 0 --cars 1 --steps 300
        tr -d '\r' < "$out/runs/$n.txt" | grep -q '^drove 300 steps' || bad="$bad${bad:+; }$n: $(why "$out/runs/$n.txt" 'error|panic|exit')"
        # "N differ/wrong" past 0, "differ N" or a listed offset, a kind armed and never run
        bad="$bad$(tr -d '\r' < "$out/runs/$n.txt" | grep -E '[1-9][0-9]* (differ|wrong)|differ (0x|[1-9]|\+)|FAILED|never ran|panicked' | head -n 3 | sed "s/^/; $n: /")"
    done
    lines=$(cat "$out/runs/"kinds_*.txt | tr -d '\r' | grep -cE ' 0 differ|\(0 wrong')
    if [ -z "$bad" ]; then verdict "kinds bdc_streetspec_s14_v4" IDENTICAL "300 steps, three runs, $lines lines of 0 differ"
    else verdict "kinds bdc_streetspec_s14_v4" DIFFERENT "${bad#; }"; fi
fi

# noblanket: the compound reset (+0x8c9260, C5l Resume 32) no installed car reaches in a lap: tc_thermal (thermal version > 0)
# with a compound change forced every 200 steps and allowTyreBlankets off, kinds ~ (select, reset) and + (set temperature)
if keep "noblanket tc_thermal"; then
    tc=$(cygpath -m "$PWD/ignored/testcars/root"); n=noblanket
    if [ ! -d "$tc/content/cars/tc_thermal/data" ]; then skip "noblanket tc_thermal" "no test car (python tools/csp_oracle/testcars.py)"
    else
        CSP_ROOT=$tc CSP_ORACLE_PROLOGUE=compound,noblanket CSP_ORACLE_EXT="$(cygpath -wa "$out/runs")\\$n.ext.bin" CSP_ORACLE_LOADER=use \
            CSP_ORACLE_BREAK=6a0711~,6a089b~,6adcc0+ oracle $n --car tc_thermal --car-data "$tc/content/cars/tc_thermal/data" \
            --track "$tc/content/tracks/spa" --drive "$(cygpath -w "$(drive "$lap")")" --workers 0 --cars 1 --steps 300
        t=$(tr -d '\r' < "$out/runs/$n.txt")
        pro=$(echo "$t" | grep -m1 '^tyre step prologue' | sed 's/^tyre step prologue ([^)]*): //')
        set_t=$(echo "$t" | grep -m1 '^set temperature' | sed 's/^set temperature ([^)]*): //; s/;.*//')
        bad=$(echo "$t" | grep -E '[1-9][0-9]* (differ|wrong)|differ (0x|[1-9]|\+)|FAILED|never ran|panicked' | head -n 3 | paste -sd ';')
        echo "$t" | grep -q '^drove 300 steps' || bad="${bad:+$bad; }$(why "$out/runs/$n.txt" 'error|panic|exit')"
        # it must really reset, with CSP's thermal branch: "reset N (thermal version > 0: M)", N and M past 0
        echo "$pro" | grep -qE 'reset [1-9][0-9]* \(thermal version > 0: [1-9]' || bad="${bad:+$bad; }no reset with thermal version > 0: $pro"
        if [ -z "$bad" ]; then verdict "noblanket tc_thermal" IDENTICAL "300 steps: $pro; set temperature $set_t"
        else verdict "noblanket tc_thermal" DIFFERENT "$bad"; fi
    fi
fi

# join: the tyre step's driver run on a copy of the game's state from the step's entry to the last joined piece's
# end break (csp_oracle kind &, join.rs: END), its locals and every byte of memory compared. A new piece: pieces=
# and its end break. Every path and height it names must have run in the forced drive
tc=$(cygpath -m "$PWD/ignored/testcars/root")
if keep "join tyre step" && [ ! -d "$tc/content/cars/tc_cosmic/data" ]; then skip "join tyre step" "no test car (python tools/csp_oracle/testcars.py)"
elif keep "join tyre step"; then
    # piece 11's end +0x6a5bda (+0x6a4d88: VERSION 10 and above stop at row 8's force call; forced, G7's air call's two
    # breaks change its altitude and conditions and +0x6a582b makes a strut's kind 0 so the torque runs); tc_cosmic stays at 8: with the
    # hub lifted its no-contact path asks the layered thermals' grip (+0x8eed90), not ported
    bad=; said=
    # own (C5l Resume 43, B1): the driver's blocks made by csp::record's builders and carried from step to step,
    # the reads of bytes no builder made listed (RUSTYAC_CSP_STRICT=all), the builders' first step compared
    for run in bdc_streetspec_s14_v4:11 bdc_streetspec_s14_v4:11:forced tc_cosmic:8:forced bdc_streetspec_s14_v4:11::own; do
        IFS=: read -r car pieces forced own <<< "$run"
        n=join_$car${forced:+_forced}${own:+_own}; root=; data=; tr=$ac/content/tracks/spa; strict=1
        [ -z "$own" ] || strict=all
        b=6a05f0\&,6a449b\&; [ "$pieces" = 11 ] && b=6a05f0\&,6a5bda\&,6a4d88\&
        [ -z "$forced" ] || b=$b,6a0e78\&,6a27f2\&
        [ -z "$forced" ] || [ "$pieces" != 11 ] || b=$b,6a5483\&,6a549d\&,6a582b\&
        [ "$car" != tc_cosmic ] || { root=$tc; data=$tc/content/cars/$car/data; tr=$tc/content/tracks/spa; }
        # (in a subshell: csp_oracle tests the forcing variables by their presence)
        (
            [ -z "$forced" ] || export CSP_ORACLE_JOIN_FORCE=1 CSP_ORACLE_JOIN_PATH=1 CSP_ORACLE_JOIN_HYST=0.02
            [ -z "$forced" ] || [ "$pieces" != 11 ] || export CSP_ORACLE_JOIN_WET=1
            [ -z "$own" ] || export CSP_ORACLE_JOIN_OWN=1
            CSP_ROOT=$root RUSTYAC_CSP_STRICT=$strict CSP_ORACLE_JOIN=$pieces CSP_ORACLE_EXT="$(cygpath -wa "$out/runs")\\$n.ext.bin" CSP_ORACLE_LOADER=use CSP_ORACLE_BREAK=$b \
                oracle "$n" --car "$car" ${data:+--car-data "$data"} --track "$tr" --drive "$(cygpath -w "$(drive "$lap")")" --workers 0 --cars 1 --steps 300
        )
        t=$(tr -d '\r' < "$out/runs/$n.txt")
        line=$(echo "$t" | grep -a -m1 "^tyre step join (pieces 1..=$pieces): ")
        echo "$t" | grep -q '^drove 300 steps' || bad="$bad; $n: $(why "$out/runs/$n.txt" 'error|panic|exit')"
        echo "$line" | grep -q ': 1200 checks .* 0 differ;' || bad="$bad; $n: ${line:-no join line}"
        [ -z "$forced" ] || ! echo "$line" | grep -qE '(caster|ray|grid|254|255|calls|contact|none|wet|forced|torque) 0[,;]' || bad="$bad; $n: a forced path never ran: $line"
        # the builders' first step: equal but for +0x8cd060's two tables (builders_off)
        [ -z "$own" ] || [ -z "$(builders_off "$t")" ] || bad="$bad; $n: a builder's block differs: $(builders_off "$t" | head -1)"
        [ -z "$own" ] || echo "$t" | grep -q '^  held table: .* differ 0$' || bad="$bad; $n: no held table line"
        said="$said${said:+; }$n pieces 1..=$pieces $(echo "$line" | grep -oE '[0-9]+ checks')${own:+, $(echo "$t" | grep -ac 'read but never written') reads unbuilt}"
    done
    if [ -z "$bad" ]; then verdict "join tyre step" IDENTICAL "300 steps each: $said, 0 differ"
    else verdict "join tyre step" DIFFERENT "${bad#; }"; fi
fi

# join montreal (C5l Resume 50): the same join, pieces 1..=11, BDC S14 on two whole Montreal tapes (oracle/csp_tapes, car_oracle's
# trk_kerb_strike and mtl_sand): kerbs and the sand trap, the surfaces Spa's lap never touches
if keep "join montreal"; then
    bad=; said=
    for tape in mtl_kerb_strike mtl_sand; do
        n=join_$tape; f=oracle/csp_tapes/$tape.ryin
        [ -f "$f" ] || { bad="$bad; $n: no tape $f"; continue; }
        RUSTYAC_CSP_STRICT=1 CSP_ORACLE_JOIN=11 CSP_ORACLE_EXT="$(cygpath -wa "$out/runs")\\$n.ext.bin" CSP_ORACLE_LOADER=use CSP_ORACLE_BREAK=6a05f0\&,6a5bda\&,6a4d88\& \
            oracle "$n" --car bdc_streetspec_s14_v4 --track "$ac/content/tracks/montreal" --drive "$(cygpath -w "$(drive "$f")")" --workers 0 --cars 1 --steps 6000
        t=$(tr -d '\r' < "$out/runs/$n.txt")
        line=$(echo "$t" | grep -a -m1 "^tyre step join (pieces 1..=11): ")
        echo "$t" | grep -q '^drove [0-9]* steps' || bad="$bad; $n: $(why "$out/runs/$n.txt" 'error|panic|exit')"
        echo "$line" | grep -qE ': [1-9][0-9]* checks .* 0 differ;' || bad="$bad; $n: ${line:-no join line}"
        said="$said${said:+; }$n $(echo "$line" | grep -oE '[0-9]+ checks over [0-9]+ steps')"
    done
    if [ -z "$bad" ]; then verdict "join montreal" IDENTICAL "pieces 1..=11: $said, 0 differ"
    else verdict "join montreal" DIFFERENT "${bad#; }"; fi
fi

# generic: every port of csp::ram::PORTS by its address (csp_oracle kind @, generic.rs, Task Q3), tc_cosmic's calls
# and 2 forced ones before each; a new port: its address here when a car of the test root reaches it
tc=$(cygpath -m "$PWD/ignored/testcars/root")
if keep "generic ports" && [ ! -d "$tc/content/cars/tc_cosmic/data" ]; then skip "generic ports" "no test car (python tools/csp_oracle/testcars.py)"
elif keep "generic ports"; then
    n=generic; ports="8290c0 8291b0 8200c0 820300 14a2070 4c3c90 2cc330 811200 88b710 934e80 8473b0 888d30"
    CSP_ROOT=$tc CSP_ORACLE_FUZZ=2 CSP_ORACLE_RECORD=1 CSP_ORACLE_LOADER=use CSP_ORACLE_BREAK=$(printf '%s@,' $ports | sed 's/,$//') oracle $n --car tc_cosmic \
        --car-data "$tc/content/cars/tc_cosmic/data" --track "$tc/content/tracks/spa" --drive "$(cygpath -w "$(drive "$lap")")" --workers 0 --cars 1 --steps 300
    t=$(tr -d '\r' < "$out/runs/$n.txt")
    # every port's line: 0 differ, natural and forced; no call without its port (a forced one may make up a method)
    bad=$(echo "$t" | grep -aE '^generic .*, [1-9][0-9]* differ(;| [(])|FAILED|^  not checkable yet.*port \(|panicked' | head -n 3 | paste -sd ';')
    echo "$t" | grep -q '^drove 300 steps' || bad="${bad:+$bad; }$(why "$out/runs/$n.txt" 'error|panic|exit')"
    ran=$(echo "$t" | grep -acE '^generic .* 0 differ; [0-9]+ forced, 0 differ')
    [ "$ran" = "$(echo $ports | wc -w)" ] || bad="${bad:+$bad; }$ran of $(echo $ports | wc -w) ports ran"
    if [ -z "$bad" ]; then verdict "generic ports" IDENTICAL "300 steps, $ran ports, natural and forced, 0 differ"
    else verdict "generic ports" DIFFERENT "$bad"; fi
fi

# strut: a car CSP's core cannot build yet (Task C5i-c: abarth500, a strut suspension) drives the lap's
# first 1000 steps in CSP mode on Vanilla's physics with CSP's data, and says so
if keep "strut abarth500"; then
    build rustyac cargo build --release --locked --quiet -p rustyac-game --bin rustyac
    r=$out/runs/strut; mkdir -p "$out/runs"
    perl -0777 -pe "s/^car=.*\$/car=abarth500/m; s/\nend\n/\ncsp=1\ncsp_core=1\nend\n/" "$(drive "$lap")" > "$r.ryin.full"
    head -c $((1000 * 40 + $(perl -0777 -ne 'print index($_, "\nend\n") + 5' "$r.ryin.full"))) "$r.ryin.full" > "$r.ryin"
    rustyac target/release/rustyac.exe --replay "$r.ryin" --headless --no-shm --physics-threads 0 --state-hash > "$r.txt" 2>&1
    said=$(tr -d '\r' < "$r.txt" | grep -m1 "^CSP: CSP physics for this car isn't ready yet: it runs with Vanilla's physics and CSP's data")
    ran=$(tr -d '\r' < "$r.txt" | grep -m1 '^state hash .* 1000 steps')
    if [ -n "$said" ] && [ -n "$ran" ]; then
        verdict "strut abarth500" IDENTICAL "the message and 1000 steps: ${ran%%:*}"
    else
        verdict "strut abarth500" DIFFERENT "message: ${said:-none}; drive: ${ran:-$(why "$r.txt" 'error|panic|rustyac:')}"
    fi
fi

# smoke: rustyAC's own CSP mode (Task C5i-a part 2: its cars' physics in csp_core, the tyres on CSP's rays):
# both proof cars driven 10 s at Spa (the F2004 by the autodriver, the RSS beside it on its own), then the
# recording played back twice: no panic, the car still on the road (finite, under 400 km/h), one hash
if keep "smoke"; then
    build rustyac cargo build --release --locked --quiet -p rustyac-game --bin rustyac
    s=$out/runs/smoke; rm -rf "$s"; mkdir -p "$s"
    rustyac target/release/rustyac.exe --csp --csp-core --headless --no-shm --no-audio --car ks_ferrari_f2004 --opponent rss_formula_rss_3_v6_2026:auto \
        --track spa --no-race-ini --spawn start --autodrive --duration 10 --record "$s/drive.ryin" > "$s/drive.txt" 2>&1
    car=$(tr -d '\r' < "$s/drive.txt" | grep -m1 '^the car after ')
    for i in 1 2; do
        rustyac target/release/rustyac.exe --replay "$s/drive.ryin" --headless --no-shm --state-hash --physics-threads 0 > "$s/replay$i.txt" 2>&1
    done
    h1=$(tr -d '\r' < "$s/replay1.txt" | grep -m1 '^state hash ' | cut -d' ' -f3-7)
    h2=$(tr -d '\r' < "$s/replay2.txt" | grep -m1 '^state hash ' | cut -d' ' -f3-7)
    if echo "$car" | grep -qE '^the car after [0-9]{4,} steps: [0-3]?[0-9]?[0-9]\.[0-9] km/h' && ! grep -qwiE 'nan|inf' "$s/drive.txt" &&
        echo "$h1" | grep -qE '^[0-9a-f]{16}: 2 cars, [0-9]{4,} steps' && [ "$h1" = "$h2" ]; then
        verdict "smoke" IDENTICAL "${car#the car after } / replayed twice: $h1"
    else
        verdict "smoke" DIFFERENT "$car / $h1 / $h2 $(why "$s/drive.txt" 'panic|error|rustyac:') $(why "$s/replay1.txt" 'panic|error|rustyac:')"
    fi
fi

summary
