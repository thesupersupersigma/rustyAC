# SPDX-License-Identifier: GPL-3.0-or-later
#
# Which proof runs go beside which on this PC, whatever the checkout (sourced by run_all.sh and lib.sh;
# by hand: bash tools/proofs/lock.sh <short|heavy|quiet> "<what>" <command...>). Three kinds:
#   heavy  one at a time: two would share the CPU, the memory and the game's kept results
#   short  one oracle or tool run of one lane that ends within proof_short_limit seconds: two at a time,
#          beside each other and beside one heavy run
#   quiet  alone, no short run either: its result depends on time (README.md, the quiet list)
# A lock is a folder made with mkdir (atomic): %USERPROFILE%\.rustyac\proof.lock (heavy and quiet) and
# proof.lock.short.1 and .2; a file quiet.<pid> in proof.lock keeps short runs out. Its file "owner",
# one a line: the repo's path, the Windows PID of the run's shell, the start time, what it runs, its kind,
# the MSYS session of its processes, the start in seconds.

proof_lock_dir=${PROOF_LOCK_DIR:-${USERPROFILE:-$HOME}/.rustyac/proof.lock}
proof_short_limit=${PROOF_SHORT_LIMIT:-120}
# a short run beside another run starts with this much memory free (GB): lib.sh's 6 GB for the heavy
# run's next big case (room), and 2 GB each for two short runs that start at the same moment (a
# csp_oracle run's peak: 0.6 GB for a join, 2.1 GB for the largest case of csp.sh, Task Q2)
proof_short_floor=${PROOF_SHORT_FLOOR:-10}

# proof_history <repo> <what it was> <areas or what it ran> <cases> <each area's seconds> <wall clock s>
# <s waiting for the lock> <passed|failed|->: one line, tab-separated, at the end of history.tsv in the git
# store both checkouts share (README.md); PROOF_HISTORY: another file; none without git (the proof farm)
proof_history() {
    h=${PROOF_HISTORY:-$(git -C "$1" rev-parse --path-format=absolute --git-common-dir 2> /dev/null)/rustyac-proofs/history.tsv}
    [ "$h" != /rustyac-proofs/history.tsv ] && mkdir -p "$(dirname "$h")" || return 0
    [ -s "$h" ] || printf 'date\tcheckout\tmode\tareas\tcases\tarea seconds\twall s\tlock wait s\tresult\n' > "$h"
    c=$(basename "$1"); shift
    (IFS=$'\t'; printf '%s\n' "$(date '+%Y-%m-%d %H:%M:%S')"$'\t'"$c"$'\t'"$*") >> "$h"
}

proof_unlock() {
    [ -n "$proof_lock_mine" ] || return 0
    rm -rf "$proof_lock_mine"
    if [ "$PROOF_LOCKED" = short ] && [ $((SECONDS - lock_from)) -gt "$proof_short_limit" ]; then
        echo "this short run held its slot $((SECONDS - lock_from)) s, over the $proof_short_limit s of one: run it as heavy next time" >&2
    fi
    proof_lock_mine= PROOF_LOCKED=
}

# proof_procs <MSYS session>: the run's own programs still there (not the shells and MSYS tools), one a
# line: Windows PID, program, CPU time
proof_procs() {
    [ -n "$1" ] || return 0
    for p in /proc/[0-9]*; do
        s= e= w=
        # (exename has no line end: its read fails with the name read)
        { read -r s < "$p/stat"; read -r e < "$p/exename"; read -r w < "$p/winpid"; } 2> /dev/null
        [ -n "$w" ] || continue
        # after the name: state ppid pgrp session ... utime stime
        read -r _ _ _ s _ _ _ _ _ _ _ u k _ <<< "${s##*) }"
        [ "$s" = "$1" ] || continue
        case $e in /usr/*|/bin/*|/mingw64/*|/[cC]/[wW][iI][nN][dD][oO][wW][sS]/*) ;; *) echo "$w ${e##*/} $((u + k))" ;; esac
    done
}

# is the shell with this Windows PID still there? (no answer from tasklist counts as yes:
# a lock is only ever taken over on proof)
proof_lock_alive() {
    grep -qx "$1" /proc/[0-9]*/winpid 2> /dev/null ||
        tasklist 2> /dev/null | awk -v p="$1" '$2 == p && /sh\.exe/ { f = 1 } END { exit !(f || NR < 5) }'
}

proof_owner() {
    lock_repo= lock_pid= lock_start= lock_what= lock_whose= lock_sid= lock_epoch=
    { read -r lock_repo; read -r lock_pid; read -r lock_start; read -r lock_what; read -r lock_whose; read -r lock_sid; read -r lock_epoch; } 2> /dev/null < "$1/owner"
}

# proof_held <lock folder>: whether a run holds it (lock_*: which); one whose shell and programs are
# gone is taken away
proof_held() {
    [ -d "$1" ] || return 1
    proof_owner "$1"
    # between the other run's mkdir and its write: look once more before calling it stale
    [ -n "$lock_pid" ] || { sleep 2; [ -d "$1" ] || return 1; proof_owner "$1"; }
    if [ -n "$lock_pid" ]; then
        lock_left=
        proof_lock_alive "$lock_pid" && return 0
        lock_left=$(proof_procs "$lock_sid")
        [ -z "$lock_left" ] || return 0
        # another waiting run may have taken it over meanwhile
        [ "$(sed -n 2p "$1/owner" 2> /dev/null)" = "$lock_pid" ] || return 0
    fi
    # mv is atomic: of two waiting runs only one takes the stale lock away
    if mv "$1" "$1.stale.$$" 2> /dev/null; then
        rm -rf "$1.stale.$$"
        echo "the proof lock of ${lock_repo:-an unknown run} (PID ${lock_pid:-?}, started ${lock_start:-?}) is stale: that run is gone, taking it over"
    fi
    return 1
}

proof_is_quiet() { ls "$proof_lock_dir"/quiet.* > /dev/null 2>&1; }

# proof_take <folder> <repo> <what> <kind>: makes it, or fails
proof_take() {
    mkdir "$1" 2> /dev/null || return 1
    read -r s < /proc/$$/stat
    read -r _ _ _ s _ <<< "${s##*) }"
    printf '%s\n' "$2" "$(cat /proc/$$/winpid)" "$(date '+%Y-%m-%d %H:%M:%S')" "$3" "$4" "$s" "$(date +%s)" > "$1/owner"
}

# proof_try <repo> <what> <kind>: takes the lock now, or fails with lock_* the run in the way
proof_try() {
    lock_why=
    if [ "$3" != short ]; then
        proof_held "$proof_lock_dir" && return 1
        proof_take "$proof_lock_dir" "$@" && proof_lock_mine=$proof_lock_dir
        return
    fi
    beside= slot=
    if proof_held "$proof_lock_dir"; then
        beside=1
        ! proof_is_quiet || { lock_why=", which needs the PC quiet now"; return 1; }
        # an area's script builds: never the programs a run of the same checkout is using
        [ -z "$PROOF_SHORT" ] || [ "$lock_repo" != "$1" ] || { lock_why=", in this same checkout, whose programs an area's script may build again"; return 1; }
    fi
    for i in 2 1; do
        if proof_held "$proof_lock_dir.short.$i"; then beside=1; else slot=$i; fi
    done
    [ -n "$slot" ] || return 1
    free_gb=$(awk '/^MemFree:/ { print int($2 / 1048576) }' /proc/meminfo)
    [ -z "$beside" ] || [ "$free_gb" -ge "$proof_short_floor" ] || { lock_why=", $free_gb GB of memory free, a short run beside it needs $proof_short_floor"; return 1; }
    proof_take "$proof_lock_dir.short.$slot" "$@" || return 1
    # a run that went quiet since the look above now waits for this slot: give it back
    if proof_is_quiet; then rm -rf "$proof_lock_dir.short.$slot"; return 1; fi
    proof_lock_mine=$proof_lock_dir.short.$slot proof_short_slot=$slot
}

# proof_waiting: once a minute, whose run this one waits for; of a short run over its limit, or one
# whose shell is gone, what its programs do
proof_waiting() {
    # (no run named: another one took the free lock first, the next look names it)
    [ -n "$lock_pid" ] && [ $((SECONDS - lock_said)) -ge 60 ] || return 0
    lock_said=$SECONDS
    echo "$(date +%H:%M) waiting $(((SECONDS - lock_from) / 60)) min for the ${lock_whose:-heavy} proof run in $lock_repo (${lock_what:-areas not said}, PID $lock_pid, started $lock_start)$lock_why"
    over=$(($(date +%s) - ${lock_epoch:-0} - proof_short_limit))
    if [ -n "$lock_left" ]; then state="its shell is gone"
    elif [ "$lock_whose" = short ] && [ "$over" -gt 0 ]; then state="it is $((over / 60)) min $((over % 60)) s over the limit of a short run"
    else lock_cpu=; return 0; fi
    cpu=$(proof_procs "$lock_sid")
    echo "    $state; its programs: $(echo "${cpu:-none}" | awk '{ printf "%s%s%s", (NR > 1 ? ", " : ""), $2, ($1 == "none" ? "none" : " (PID " $1 ")") }')"
    if [ -n "$cpu" ] && [ "$cpu" = "$lock_cpu" ]; then
        echo "    no CPU time used since the last look: it looks hung. Never end another window's process: tell Super this line and the one above, and ask whether to end that PID"
    fi
    lock_cpu=$cpu
}

# proof_lock <repo> [what it runs] [heavy|short|quiet]: returns once this run holds the lock; at once
# inside a run that holds it. A waiting run says whose run it waits for, once a minute.
proof_lock() {
    set -- "$1" "$2" "${3:-heavy}"
    if [ -n "$PROOF_LOCKED" ]; then
        [ "$PROOF_LOCKED" != short ] || [ "$3" = short ] || { echo "a $3 proof run ($2) inside a short one: take the $3 lock outside" >&2; exit 2; }
        [ "$3" != quiet ] || { proof_quiet_on; trap proof_quiet_off EXIT; }
        return 0
    fi
    mkdir -p "$(dirname "$proof_lock_dir")"
    lock_said=-60 lock_from=$SECONDS lock_cpu=
    until proof_try "$@"; do proof_waiting; sleep 2; done
    proof_waited=$((SECONDS - lock_from)) lock_from=$SECONDS
    [ "$proof_waited" -lt 5 ] || proof_history "$1" "lock $3" "$2" - - - "$proof_waited" -
    export PROOF_LOCKED=$3
    trap proof_unlock EXIT
    trap 'exit 130' INT TERM
    [ "$3" != quiet ] || proof_quiet_on
}

# proof_quiet_on, proof_quiet_off: around a case of the quiet list inside a heavy run: no short run
# starts, and the case waits for those still going
proof_quiet_on() {
    true 2> /dev/null > "$proof_lock_dir/quiet.$$" || return 0
    lock_said=-60 lock_from=$SECONDS lock_cpu= lock_why=", before a quiet case"
    while proof_held "$proof_lock_dir.short.1" || proof_held "$proof_lock_dir.short.2"; do proof_waiting; sleep 2; done
    [ $((SECONDS - lock_from)) -lt 5 ] || proof_history "${repo:-$PWD}" "lock quiet case" "${area:--}" - - - $((SECONDS - lock_from)) -
}
proof_quiet_off() { rm -f "$proof_lock_dir/quiet.$$"; }

if [ "${BASH_SOURCE[0]}" = "$0" ]; then
    case $1 in short|heavy|quiet) ;; *) echo "bash tools/proofs/lock.sh <short|heavy|quiet> \"<what>\" <command...>" >&2; exit 2 ;; esac
    proof_lock "$(cd "$(dirname "$0")/../.." && pwd)" "$2" "$1"
    shift 2
    # (into WSL too: launcher_linux.sh asks for it)
    WSLENV=PROOF_LOCKED${WSLENV:+:$WSLENV} "$@"
fi
