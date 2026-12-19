# SPDX-License-Identifier: GPL-3.0-or-later
#
# Shared by the area scripts of tools/proofs (sourced, never run): where things are, how the
# tools are built, and the tally every area prints last:
#   PROOF <area> cases=<n> identical=<n> different=<n> errors=<n> skipped=<n> expected=<n>
# An area script sets $area before sourcing this file.

repo=$(cd "$(dirname "$0")/../.." && pwd)
# in Windows form (C:/...) for the programs no MSYS path conversion reaches
repo_w=$(cd "$repo" && { pwd -W 2>/dev/null || pwd; })
# an area run alone waits for the proof run of any checkout (inside run_all.sh: nothing to do);
# before the rm below, so that a waiting run deletes nothing of the running one; PROOF_SHORT=1: as a
# short run (one case by hand, PROOF_QUICK_RE, that ends within 2 min), into target/proofs/short<slot>
. "$repo/tools/proofs/lock.sh"
proof_lock "$repo" "$area alone" ${PROOF_SHORT:+short}
[ -z "$proof_short_slot" ] || PROOF_OUT=${PROOF_OUT:-$repo/target/proofs/short$proof_short_slot}
ac=${AC_ROOT:-"C:/Program Files (x86)/Steam/steamapps/common/assettocorsa"}
# RUSTYAC_PREBUILT=1: the programs of tools/proofs/prebuild.sh, no cargo, dotnet or git
. "$repo/tools/proofs/prebuilt/env.sh"
gold=$repo/re/gold
# what a run writes: build output, deleted and remade by every run of the area; PROOF_SHARD=<i>/<n>
# (run_all.sh's lane word "<area>.<i>"): only the cases whose key hashes to i of n, into <area>.<i>
out=${PROOF_OUT:-$repo/target/proofs}/$area${PROOF_SHARD:+.${PROOF_SHARD%/*}}
rm -rf "$out"
mkdir -p "$out"
log=$out/cases.log
: > "$log"
# times.tsv: the seconds each case took (from the end of the one before), for the table of README.md
times=$out/times.tsv
: > "$times"
date +%s > "$out/last_case"  # a file: verdicts in a pipe run in a subshell
cd "$repo"
# 8 build jobs, 4 while the side worktree ../rustyAC-web exists (rule 13: two checkouts build at once)
if [ -z "${CARGO_BUILD_JOBS:-}" ] && [ -d "$(git rev-parse --show-toplevel 2> /dev/null)/../rustyAC-web" ]; then export CARGO_BUILD_JOBS=4; else export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-8}; fi

# Task 46c: no proof run reads what an earlier run wrote, nor the player's own files. rustyac.exe
# and race_proof refuse to start without folders of their own while this is set (a case that would
# use the default cfg folder fails), and every run gets fresh ones from `own` / `rustyac`.
export RUSTYAC_PROOF_RUN=1
# the kept starting copy of a player's Documents\Assetto Corsa: the setup a drive names, the
# replays of replays.sh, two saved laps (re/gold/README.md)
docs_gold=$gold/docs
export RENDER_ORACLE_DOCUMENTS=$(cygpath -w "$docs_gold")
# own: a fresh folder for one run under $out/own (its cfg/ and an empty docs/ for its Documents),
# printed in Windows form
own() {
    mkdir -p "$out/own"
    _o=$(mktemp -d "$out/own/run.XXXXXX") && mkdir -p "$_o/cfg" "$_o/docs" && cygpath -m "$_o"
}
# rustyac <exe> <args...>: that rustyac.exe (this one or an older one) on a fresh own folder
rustyac() {
    _o=$(own) && _x=$1 && shift && "$_x" --cfg-dir "$_o/cfg" --documents "$_o/docs" "$@"
}
# drive <file.ryin>: the drive as the proofs replay it (a path from the repo): one naming a file under
# the player's Documents (conditions_spa_setup: its setup) as a copy naming the kept one instead, and
# with AC_ROOT elsewhere (the proof farm) one naming the PC's AC folder (its track) as a copy naming $ac
drive() {
    pc_ac='C:\Program Files (x86)\Steam\steamapps\common\assettocorsa'
    [ "$(cygpath -w "$ac")" = "$pc_ac" ] && pc_ac=
    grep -aqF '\Documents\Assetto Corsa\' "$1" || { [ -n "$pc_ac" ] && grep -aqiF "$pc_ac" "$1"; } || { echo "$1"; return; }
    mkdir -p "$out/drives"
    c=$out/drives/$(basename "$1")
    [ -f "$c" ] || DOCS=$(cygpath -w "$docs_gold") FROM=$pc_ac AC=$(cygpath -w "$ac") perl -0777 -pe \
        's/[A-Za-z]:\\Users\\[^\\\n]+\\Documents\\Assetto Corsa/$ENV{DOCS}/g; $ENV{FROM} ne "" and s/\Q$ENV{FROM}\E/$ENV{AC}/gi' "$1" > "$c"
    echo "${c#"$repo"/}"
}
# own_print: what a run without --cfg-dir would read and write: the default own folder beside
# target/release/rustyac.exe (summary() fails the area when it changed during the run);
# own_print newest: the last file written there, with its time
own_print() {
    (cd "$repo/target/release" 2>/dev/null && find cfg setups replay GhostCar ctelemetry out screenshots rustyac_cache rustyac_net.ini rustyac_controls.ini -printf "${1:+%TY-%Tm-%Td %TH:%TM }%p %s %T@\n" 2>/dev/null | sort) |
        if [ -n "$1" ]; then tail -n 1 | cut -d' ' -f1-3; else sha1sum; fi
}
own_before=$(own_print)

CO=tools/car_oracle/target/release/car_oracle.exe
CC=tools/chassis_compare/target/release/chassis_compare.exe
RO=tools/render_oracle/target/release/render_oracle.exe
AO=tools/audio_oracle/target/release/audio_oracle.exe
# PROOF_LIST_KEYS=<file> (archive_kept.sh): each kept folder the run would read goes into <file>;
# no oracle runs, nothing is built, recorded or unpacked
[ -z "$PROOF_LIST_KEYS" ] || { CO=true; CC=true; PROOF_BUILT="car_oracle chassis_compare rustyac"; }

# PROOF_QUICK=1 (run_all.sh --quick): only the cases whose key matches a whole line (a regex) of
# tools/proofs/quick/<area>.txt run; each area says what its keys look like in that file
quick_re=$out/quick.re
grep -vE -e '^\s*(#|$)' -e ' if changed: ' "${PROOF_QUICK_RE:-$repo/tools/proofs/quick/$area.txt}" > "$quick_re" 2>/dev/null
# and the keys run_all.sh --quick --changed brought back ("<key> if changed: <globs>" lines)
[ -n "$PROOF_QUICK_RE" ] || cat "$PROOF_QUICK_BACK/$area.txt" >> "$quick_re" 2>/dev/null
# keep <key>: whether a case runs (always, unless this is a quick run and the key is not listed)
keep() {
    { [ -z "$PROOF_QUICK" ] || printf '%s
' "$1" | grep -qxE -f "$quick_re"; } &&
        { [ -z "$PROOF_SHARD" ] || [ $(( $(printf %s "$1" | cksum | cut -d' ' -f1) % ${PROOF_SHARD#*/} + 1 )) = "${PROOF_SHARD%/*}" ]; } &&
        { echo "$1" 2> /dev/null > "$out/now"; true; }  # now: for proof_tui
}

# The game's recordings, kept (xz) in re/gold/fresh/rec/<name>/<key>/ (made once, byte for byte
# the same every time the game records them again). PROOF_RERECORD=1 (--full, --rerecord) records
# again and holds the new recording against the kept one; nothing kept is ever replaced or deleted.
# Below PROOF_KEEP_MIN_GB (18) of free disk nothing new is kept (the run goes on, recording as before).
cache=$gold/fresh/rec
# salt_of <tool>: the oracle's own source (not its lock file, which every release changes for
# rustyAC's version) and the game's files (install_key)
# shortcut: the port crates an oracle links are not in the key (they change every task, the game's
# side only reads a few of their files); a stale result shows as a difference, and `--rerecord`
# holds every kept result against a new one.
salt_of() {
    { if [ -n "$RUSTYAC_PREBUILT" ]; then cat "$repo/target/prebuilt/src/$1.txt"  # git's lines, saved by prebuild.sh
      else git ls-tree -r HEAD -- "tools/$1" | grep -v 'Cargo\.lock$'
        git diff HEAD -- "tools/$1" ":!tools/$1/Cargo.lock"; fi; install_key; } 2>/dev/null | sha1sum | cut -c1-16
}
# maths_path: FMA3 or SSE2, the bodies MSVCR120.dll runs here. Its __fma3_lib_init sets
# __use_fma3_lib from CPUID leaf 1 ECX bit 12 alone, and _set_FMA3_enable(1) returns that flag
# (docs/proof_farm.md, F2). A result made on one path never stands in for the other.
maths_path=$(python -c "import ctypes; print('FMA3' if ctypes.CDLL('msvcr120')._set_FMA3_enable(1) else 'SSE2')")
[ -n "$maths_path" ] || { echo "MSVCR120.dll's maths path is unknown (python, ctypes, msvcr120.dll)" >&2; exit 2; }
# install_key: the game's files every case may read: acs.exe's bytes, the names, sizes and times of
# system/, and the maths path when it is not FMA3; once an area, here (its callers run in $(...)
# subshells). The cars and tracks are in each recording's own key (reads, below): until Task Q4 all of
# them were in here, so one new mod or skin recorded everything again, and every area walked their
# 46,000 files first (5 to 6 min when Windows had not read them lately)
install_key() {
    [ -n "$PROOF_INSTALL_KEY" ] || PROOF_INSTALL_KEY=$({ sha1sum "$ac/acs.exe" | cut -c1-40
        (cd "$ac" && find system -type f -printf '%p %s %T@\n' | sort)
        [ "$maths_path" = FMA3 ] || echo "maths $maths_path"; } | sha1sum | cut -c1-16)
    echo "$PROOF_INSTALL_KEY"
}
install_key > /dev/null
cache_salt=$(salt_of car_oracle)
# reads <text...>: the name, size and time of every file of each car and track folder (content/, cardata/)
# whose name is anywhere in the text or in the source of car_oracle (its defaults, its scenarios' cars);
# a name inside a longer one counts too (one folder too many only records again)
oracle_src=$repo/tools/car_oracle/src
[ -z "$RUSTYAC_PREBUILT" ] || oracle_src=$repo/target/prebuilt/src/car_oracle.words
[ -e "$oracle_src" ] || { echo "missing: $oracle_src (the names in a recording's key)" >&2; exit 2; }
reads() {
    if [ ! -d "$out/reads" ]; then
        mkdir -p "$out/reads"
        grep -rhoE '[A-Za-z0-9_.-]+' "$oracle_src" | sort -u > "$out/reads/words.txt"
        (cd "$ac" && printf '%s\n' content/cars/*/ content/tracks/*/; cd "$repo" && printf '%s\n' cardata/*/) > "$out/reads/folders.txt"
    fi
    { printf '%s\n' "$@"; cat "$out/reads/words.txt"; } | awk '
        NR == FNR { text = text "\n" $0; next }
        { n = split($0, p, "/"); if (index(text, p[n - 1])) print }' - "$out/reads/folders.txt" | while read -r d; do
        l=$out/reads/$(echo "$d" | tr '/ ' '__')
        [ -f "$l" ] || (case $d in cardata/*) cd "$repo" ;; *) cd "$ac" ;; esac && find "$d" -type f -printf '%p %s %T@\n' | sort) > "$l"
        cat "$l"
    done
}
# cache_key <words...>: the key of one recording (its arguments, the content of any file named in them,
# the cars and tracks they and that file's text name)
cache_key() {
    { echo "${key_salt:-$cache_salt}"; printf '%s
' "$@"; for a in "$@"; do [ -f "$a" ] && cat "$a"; done
        reads "$@" "$(for a in "$@"; do [ -f "$a" ] && sed '/^end\r*$/q' "$a" | tr -d '\000'; done)"; } | sha1sum | cut -c1-16
}
# cache_get <dir> <into>: the kept recording into <into>; fails when there is none or when re-recording
cache_get() {
    [ -z "$PROOF_LIST_KEYS" ] || { echo "$1" >> "$PROOF_LIST_KEYS"; mkdir -p "$2"; return 0; }
    [ -z "$PROOF_RERECORD" ] && [ -f "$1/done" ] || return 1
    mkdir -p "$2"
    for f in "$1"/*.xz "$1"/*.gz; do
        [ -f "$f" ] && { unpack "$f" > "$2/$(basename "${f%.*}")" || return 1; }
    done
    return 0
}
# unpack <kept file>: its bytes (the first recordings of Task 38f were kept gzipped)
unpack() {
    case "$1" in *.gz) gunzip -c "$1" ;; *) xz -dc "$1" ;; esac
}
# cache_put <dir> <from> <what>: keeps what was just recorded; when something is kept already the
# two must be the same bytes (a DIFFERENT case when not), apart from the game's heap address in the
# header (tools/proofs/same_rec.py) and the port's own *.result.txt (it has timings)
cache_put() {
    if [ -f "$1/done" ]; then
        for f in "$2"/*; do
            [ -f "$f" ] || continue
            case "$f" in *.result.txt) continue ;; esac
            k=$(ls "$1/$(basename "$f")".* 2>/dev/null | head -n 1)
            if [ -z "$k" ] || ! { unpack "$k" > "$out/kept.tmp" && python "$repo/tools/proofs/same_rec.py" "$out/kept.tmp" "$f" > "$out/same.txt"; }; then
                verdict "re-recorded $3: $(basename "$f")" DIFFERENT "not the bytes kept in ${1#"$repo"/}: $(cat "$out/same.txt" 2>/dev/null)"
                rm -f "$out/kept.tmp"
                return
            fi
        done
        rm -f "$out/kept.tmp"
        echo "re-recorded $3: the same bytes as ${1#"$repo"/}" >> "$out/rerecord.txt"
        return
    fi
    free=$(df -Pk "$repo" | awk 'NR == 2 { print int($4 / 1048576) }')
    if [ "$free" -lt "${PROOF_KEEP_MIN_GB:-18}" ]; then
        echo "not kept (${free} GB free): $3" >> "$out/rerecord.txt"
        return
    fi
    mkdir -p "$1"
    for f in "$2"/*; do [ -f "$f" ] && xz -1 -T4 -c "$f" > "$1/$(basename "$f").xz"; done
    echo "$3" > "$1/what.txt"
    : > "$1/done"
}

# tool <name>: builds tools/<name> (its own workspace and lock file); run_all.sh builds the shared
# ones once and names them in PROOF_BUILT
tool() {
    case " $PROOF_BUILT " in *" $1 "*) return 0 ;; esac
    CARGO_BUILD_JOBS=${PROOF_TOOL_JOBS:-$CARGO_BUILD_JOBS} cargo build --release --locked --quiet --manifest-path "tools/$1/Cargo.toml" || { echo "tools/$1 does not build" >&2; exit 2; }
}
# build <name> <command...>: one build of rustyAC's own programs, skipped when run_all.sh made it
# already (PROOF_BUILT): an area never rebuilds a program another area is running
build() {
    b=$1; shift
    case " $PROOF_BUILT " in *" $b "*) return 0 ;; esac
    "$@" || { echo "$b does not build" >&2; exit 2; }
}

# page_build: the page (web/build.py, 3 min with nothing to compile, 8 after a physics change), once a
# run_all.sh run: the first of browser and ai_page builds it (one lane, one after the other), the
# other finds run_all.sh's mark $PROOF_PAGE; an area run alone always builds
page_build() {
    [ -z "$PROOF_PAGE" ] || [ ! -f "$PROOF_PAGE" ] || return 0
    python web/build.py > "$out/build.txt" 2>&1 || { verdict "page build" DIFFERENT "$(tail -n 1 "$out/build.txt")"; summary; exit; }
    [ -z "$PROOF_PAGE" ] || touch "$PROOF_PAGE"
}

# example <name> <args...>: an example of rustyac-game, run as its own program: `cargo run` waits for any
# other lane's build in target/ even when there is nothing to build (12 min beside shaders, Task Q4)
example() {
    build "$1" cargo build --release --locked --quiet -p rustyac-game --example "$1"
    _x=$1; shift
    "target/release/examples/$_x.exe" "$@"
}

# verdict <case> <IDENTICAL|DIFFERENT> [detail]: one line in the tally
# A DIFFERENT whose detail is a crash, running out of memory or an error exit (of either side) is an
# ERROR instead: nothing was compared (run_all.sh runs it once more, alone, at the end)
crash_re='memory allocation of [0-9]+ bytes failed|0xc0000[0-9a-fA-F]{3}|panicked at|STATUS_[A-Z_]{4,}|stack overflow'
verdict() {
    _v=$2
    if [ "$_v" = DIFFERENT ] && { echo "$3" | grep -qE "$crash_re" ||
        { ! echo "$3" | grep -qE 'DIFFERENT|differ|IDENTICAL' && echo "$3" | grep -qE '[Ee]rror|panic|failed|^no result'; }; }; then _v=ERROR; fi
    echo "$_v $1${3:+ | $3}" | tee -a "$log"
    now=$(date +%s); printf '%s\t%s\n' $((now - $(cat "$out/last_case"))) "$1" >> "$times"; echo "$now" > "$out/last_case"
}
# why <file> <regex>: the line of a tool's output that says why a case failed: its crash first; an
# empty or cut-off output (the tool was killed) says "no result", which verdict counts as an ERROR
why() {
    grep -m1 -E "$crash_re" "$1" || grep -m1 -E "$2" "$1" || echo "no result: the tool's output ends without a verdict (killed?)"
}
# room: a heavy case (render, gui) starts only with 6 GB of memory free (another lane's case may be
# using it); shortcut: gives up waiting after 30 min and starts anyway, the rerun alone catches an ERROR
room() {
    for _i in $(seq 180); do
        [ "$(awk '/^MemFree:/ {print $2}' /proc/meminfo)" -ge 6291456 ] && return
        sleep 10
    done
}
# skip <case> <reason>: a case that did not run, listed with its reason and counted in the tally;
# EXPECTED instead when tools/proofs/expected_skips.txt lists it (a case the game cannot run, on purpose)
skip() {
    why=$(awk -F' [|] ' -v k="$area $1" '$1 == k && $2 !~ /^first / { print $2; exit }' "$(dirname "$0")/expected_skips.txt" 2> /dev/null)
    if [ -n "$why" ]; then echo "EXPECTED $1 | $why" | tee -a "$log"
    else echo "SKIPPED $1 | $2" | tee -a "$log"; fi
    date +%s > "$out/last_case"
}
# pinned <case> <first difference>: the reason tools/proofs/expected_skips.txt gives when that is the
# case's known first difference (a line "<area> <case> | first <difference> | why", the difference up
# to its ':'); empty for any other (an earlier step or another value is still DIFFERENT)
pinned() {
    awk -F' [|] ' -v k="$area $1" -v f="first ${2%%:*}" '$1 == k && $2 == f { print $3; exit }' "$(dirname "$0")/expected_skips.txt" 2> /dev/null
}

# need <path> <what>: a recording the area cannot run without
need() {
    [ -e "$1" ] || { echo "missing: $1 ($2); see tools/proofs/README.md" >&2; exit 2; }
}

# serving <pid> <log>: the area's web/serve.py (started in the background as <pid>) is still up
# 5 s on; one that could not have its port (another run's server on it) ends the area
serving() {
    sleep 5
    kill -0 "$1" 2>/dev/null || { verdict "page server" ERROR "web/serve.py did not start: $(tail -n 1 "$2")"; summary; exit; }
}

summary() {
    [ "$(own_print)" = "$own_before" ] || verdict "the default own folder (target/release/cfg and the rest)" DIFFERENT "something wrote there during the run (newest: $(own_print newest)): a proof run without --cfg-dir and --documents, or rustyac.exe / the launcher started by hand from this checkout's target/release (play from another folder during a proof run)"
    identical=$(grep -c '^IDENTICAL ' "$log")
    different=$(grep -c '^DIFFERENT ' "$log")
    errors=$(grep -c '^ERROR ' "$log")
    skipped=$(grep -c '^SKIPPED ' "$log")
    expected=$(grep -c '^EXPECTED ' "$log")
    echo "PROOF $area cases=$((identical + different + errors)) identical=$identical different=$different errors=$errors skipped=$skipped expected=$expected"
    # a run of pinned cases only (EXPECTED) passes too: a pin never fails a run (C5l Resume 15)
    [ "$different" = 0 ] && [ "$errors" = 0 ] && [ $((identical + different + errors + expected)) -gt 0 ]
}

# multi_list <file> <root> <rec> [cache]: one `car_oracle multi` a line ("scenario track cars steps [more]",
# "-" for the scenario's own cars or steps), the port at 0, 1 and 8 threads; IDENTICAL when all three
# say so and nothing says DIFFERENT. The recording is deleted after each line. With [cache], a line
# without --replay / --ghost / --telemetry (those are checked while the game records) is recorded
# once into the cache and checked from there with `car_oracle multi-check`. Quick keys:
# "multi <scenario> <track> <cars> <more>".
multi_list() {
    m_root=$2; m_rec=$3; m_cache=$4
    grep -vE '^\s*(#|$)' "$1" | while read -r s t cars steps more; do
        name="${m_label:-multi} $s $t $cars $more"
        keep "$name" || continue
        set -- --scenario "$s" --track "$t"
        [ "$cars" = - ] || set -- "$@" --cars "$cars"
        [ "$steps" = - ] || set -- "$@" --steps "$steps"
        c=
        if [ -n "$m_cache" ] && ! echo "$more" | grep -qE -- '--(replay|ghost|telemetry|ai-line|ai-record)'; then
            # shellcheck disable=SC2086
            c=$m_cache/multi_$s/$(cache_key multi "$@" $more)
        fi
        if [ -n "$c" ] && cache_get "$c" "$m_rec/m"; then
            "$CO" multi-check "$(ls "$m_rec"/m/*.mcrec | head -n 1)" --threads 0,1,8 > "$out/multi.txt" 2>&1 < /dev/null
        else
            # shellcheck disable=SC2086
            "$CO" multi "$@" $more --threads 0,1,8 --out "$m_rec/m" --root "$m_root" > "$out/multi.txt" 2>&1 < /dev/null                 && [ -n "$c" ] && cache_put "$c" "$m_rec/m" "$name"
        fi
        n=$(grep -cE "^$s threads [0-9]+: IDENTICAL" "$out/multi.txt")
        # --replay / --ghost / --telemetry: their own verdict line must agree too
        feature=$(echo "$more" | grep -oE -- '--(replay|ghost|telemetry|ai-record)' | head -n 1 | sed 's/^--//; s/-/_/')
        if [ -n "$feature" ] && ! grep -qE "^$feature \| $s \| all \| (IDENTICAL|no lap became a ghost|no lap was finished)" "$out/multi.txt"; then n=0; fi
        if [ "$n" = 3 ] && ! grep -q 'DIFFERENT' "$out/multi.txt"; then
            verdict "$name" IDENTICAL "$(grep -m1 -oE '[0-9]+ steps, [0-9]+ values' "$out/multi.txt")"
        else
            verdict "$name" DIFFERENT "$(why "$out/multi.txt" 'DIFFERENT|rror|panic')"
        fi
        cat "$out/multi.txt" >> "$out/multi_all.txt"
        rm -rf "$m_rec/m"
    done
}
