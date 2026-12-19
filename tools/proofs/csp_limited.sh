#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# limited <cpu s> <clock s> <command...>: the command (a program itself, not a script that starts one), ended
# when its own CPU time passes the first limit, or the clock the second (a hang uses no CPU). The clock
# alone killed csp's `core ks_ferrari_f2004 2`, 105 s by itself, when it got a third of a core beside six
# lanes (W8 Part 7). csp.sh reads this file; run by itself it checks the function (about 15 s).
limited() {
    lim_cpu=$1 lim_clock=$2; shift 2
    "$@" & lim_p=$!
    ( t=$SECONDS
      while sleep 2 > /dev/null; do
          # after the name: state ppid pgrp session tty tpgid flags four fault counts utime stime, in ms
          read -r s < "/proc/$lim_p/stat" || exit
          read -r _ _ _ _ _ _ _ _ _ _ _ u k _ <<< "${s##*) }"
          if [ $(((u + k) / 1000)) -ge "$lim_cpu" ]; then echo "error: ended after $lim_cpu s of its own CPU time"
          elif [ $((SECONDS - t)) -ge "$lim_clock" ]; then echo "error: ended after $lim_clock s on the clock, $(((u + k) / 1000)) s of CPU time used"
          else continue; fi
          kill "$lim_p"; exit
      done ) 2> /dev/null & lim_w=$!
    wait "$lim_p"; lim_rc=$?
    kill "$lim_w" 2> /dev/null
    return $lim_rc
}
[ "${BASH_SOURCE[0]}" = "$0" ] || return 0

node=$(command -v node.exe)
bad=0
is() { if [ "$2" = "$3" ]; then echo "ok    $1"; else echo "WRONG $1: [$2], want [$3]"; bad=1; fi; }
t=$SECONDS; said=$(limited 3 60 "$node" -e "for (;;);")
is "a busy program is ended by its CPU time" "$said, $((SECONDS - t < 12))" "error: ended after 3 s of its own CPU time, 1"
t=$SECONDS; said=$(limited 60 3 "$node" -e "setTimeout(() => {}, 60000)")
is "a sleeping program is ended by the clock" "${said%%,*}, $((SECONDS - t < 12))" "error: ended after 3 s on the clock, 1"
limited 60 60 "$node" -e "process.exit(7)"; is "an exit code is kept" $? 7
exit $bad
