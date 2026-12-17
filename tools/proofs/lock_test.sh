#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Self-check of lock.sh (about 4 min) on a lock folder of its own: which kinds run beside which, a holder
# that died, a short run over its limit.
here=$(cd "$(dirname "$0")" && pwd)
t=$here/../../target/lock_test
rm -rf "$t"; mkdir -p "$t"; t=$(cd "$t" && pwd)
export PROOF_LOCK_DIR=$t/proof.lock PROOF_SHORT_FLOOR=0 PROOF_HISTORY=$t/history.tsv
unset PROOF_LOCKED PROOF_SHORT
bad=0
# run <name> <kind> <seconds>: a run of that kind in the background; <name>.on while it holds the lock
run() { bash "$here/lock.sh" "$2" "$1" bash -c "touch '$t/$1.on'; sleep $3; rm '$t/$1.on'" > "$t/$1.txt" 2>&1 & }
# is <what> <seconds> <names that must hold the lock by then> [/ <names that must not>]
is() {
    what=$1; end=$((SECONDS + $2)); shift 2; want="$*"; on=" ${want%%/*} "; off=; case $want in */*) off=${want#*/} ;; esac
    while :; do
        ok=1; for n in $on; do [ -f "$t/$n.on" ] || ok=; done
        [ -n "$ok" ] && break; [ $SECONDS -lt $end ] || break; sleep 0.2
    done
    [ -z "$off" ] || sleep 5  # two looks of a waiting run
    for n in $off; do [ ! -f "$t/$n.on" ] || ok=; done
    for n in $on; do [ -z "$off" ] || [ -f "$t/$n.on" ] || ok=; done
    if [ -n "$ok" ]; then echo "ok    $what"; else echo "WRONG $what (holding: $(cd "$t" && echo *.on))"; bad=1; fi
}
# has <what> <regex> <name>: that run's output says so (within 70 s: a waiting run speaks once a minute)
has() { for _ in $(seq 70); do ! grep -qE "$2" "$t/$3.txt" || break; sleep 1; done
    if grep -qE "$2" "$t/$3.txt"; then echo "ok    $1"; else echo "WRONG $1: $(cat "$t/$3.txt")"; bad=1; fi; }
# kill9 <name>: its shell, and no word to its programs
kill9() { kill -9 "$(grep -lx "$(sed -n 2p "$1/owner")" /proc/[0-9]*/winpid 2> /dev/null | cut -d/ -f3)"; }

run h1 heavy 22
is "a heavy run starts" 10 h1
run s1 short 14; run s2 short 14
is "two short runs beside each other and a heavy one" 10 h1 s1 s2
run s3 short 1; run h2 heavy 12
is "a third short run waits, heavy waits for heavy" 1 h1 s1 s2 / s3 h2
has "a waiting run names the one it waits for" 'for the heavy proof run in .* \(h1, PID [0-9]+, started ' h2
is "heavy starts once heavy is done" 30 h2
run s4 short 25; is "a short run beside it" 10 s4
until [ ! -f "$t/h2.on" ]; do sleep 0.5; done
run q1 quiet 12
is "a quiet run waits for a short one" 1 s4 / q1
run s5 short 4
is "a quiet run starts after it" 30 q1
is "a quiet run keeps short runs out" 1 q1 / s5
is "a short run starts after the quiet one" 40 s5
wait
PROOF_SHORT_FLOOR=9999 run l1 short 12; is "low memory: a short run alone starts" 10 l1
PROOF_SHORT_FLOOR=9999 run l2 short 1; is "low memory: none beside another run" 1 l1 / l2
has "and it says why" 'GB of memory free, a short run beside it needs 9999' l2
wait

# a holder that died: its shell and its program gone
run d1 heavy 100; is "a holder" 10 d1
kill9 "$PROOF_LOCK_DIR"; rm -f "$t/d1.on"
run h3 heavy 8; is "a dead heavy holder is taken over" 60 h3
has "and the log says so" 'is stale: that run is gone, taking it over' h3
wait
run d2 short 100; run d3 short 100; is "two short holders" 10 d2 d3
kill9 "$PROOF_LOCK_DIR.short.1"; rm -f "$t/d2.on" "$t/d3.on"
run s6 short 8; is "a crash in a short holder frees its slot" 60 s6
kill9 "$PROOF_LOCK_DIR.short.2"
wait

# a program that hangs: over its limit, no CPU time, its PID said; and once its shell is gone, still held
export PROOF_SHORT_LIMIT=3
hang() { bash "$here/lock.sh" short "$1" timeout 150 python -c "import time; time.sleep(140)" > "$t/$1.txt" 2>&1 & }
hang g1; hang g2
for _ in $(seq 60); do [ "$(cat "$PROOF_LOCK_DIR".short.?/owner 2> /dev/null | grep -cx 'g[12]')" = 2 ] && break; sleep 1; done
sleep 4
run s7 short 8
has "a hung short run is named with its program's PID" 'over the limit of a short run; its programs: python[^ ]* \(PID [0-9]+\)' s7
has "and as hung at the second look" 'no CPU time used since the last look' s7
kill9 "$PROOF_LOCK_DIR.short.1"; kill9 "$PROOF_LOCK_DIR.short.2"
sleep 5
is "its shell gone but its program there: not taken over" 0 / s7
is "taken over once the program is gone" 100 s7
wait
run o1 short 5; wait
has "a short run over its limit says so at its end" 'over the 3 s of one: run it as heavy' o1
# the waits kept: h2's for h1 (at least 10 s), and none of h1, which waited for nobody
if awk -F'\t' '$3 == "lock heavy" && $4 == "h2" && $8 >= 10 { f = 1 } $4 == "h1" || NF != 9 { b = 1 } END { exit !(f && !b) }' "$PROOF_HISTORY"; then echo "ok    the history keeps each wait"; else echo "WRONG the history: $(cat "$PROOF_HISTORY")"; bad=1; fi
ls "$t"/proof.lock* > /dev/null 2>&1 && { echo "WRONG a lock is left: $(ls -d "$t"/proof.lock*)"; bad=1; }
[ $bad = 0 ] && echo "all ok"
exit $bad
