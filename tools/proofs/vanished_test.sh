#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Self-check of vanished.sh: made-up runs, what each must print and leave in the area's list.
here=$(cd "$(dirname "$0")" && pwd)
d=$here/../../target/vanished_test
n='
'
bad=0
export PROOF_VANISHED=$d.shared  # never the git store's record
head=$(git -C "$here" rev-parse HEAD)
# every check starts with another area's list and cases.log of an earlier run
fresh_dir() {
    rm -rf "$d"; mkdir -p "$d/cases/full" "$d/physics"
    printf 'gui old | went on purpose\n' > "$d/retired.txt"
    printf 'p1\np2\n' > "$d/cases/full/physics.txt"; echo 'IDENTICAL p1' > "$d/physics/cases.log"
}
# check <what> <area> <list before> <this run's log> <expected output> <expected list after>
check() {
    m=${VMODE:-full}
    fresh_dir; mkdir -p "$d/$2" "$d/cases/$m"
    [ -z "$3" ] || printf '%s\n' "$3" > "$d/cases/$m/$2.txt"
    printf '%s' "${4:+$4$n}" > "$d/$2/cases.log"
    got=$(PROOF_RETIRED=$d/retired.txt bash "$here/vanished.sh" "$d" "$m" "$2")
    if [ "$got" = "$5" ] && [ "$(cat "$d/cases/$m/$2.txt")" = "$6" ]; then echo "ok    $1"
    else echo "WRONG $1: printed [$got], want [$5]; list [$(cat "$d/cases/$m/$2.txt")], want [$6]"; bad=1; fi
}
check "nothing vanished" gui "a${n}b" "IDENTICAL a${n}DIFFERENT b | why" "" "a${n}b"
check "a case vanished" gui "a${n}b" "IDENTICAL a" "gui b" "a"
check "a retired case" gui "a${n}old" "IDENTICAL a" "" "a"
check "the first run" gui "" "IDENTICAL a" "" "a"
check "an area that did not run" gui "a${n}b" "" "" "a${n}b"
check "run again alone" gui "a${n}b" "IDENTICAL a${n}IDENTICAL b (run again alone)" "" "a${n}b"
check "run again alone in the last run" gui "a${n}b (run again alone)" "IDENTICAL a${n}IDENTICAL b | x (run again alone)" "" "a${n}b"
check "spaces and brackets stay" browser "Full mode at 50 %${n}t (x)" "IDENTICAL Full mode at 50 % | ok 1${n}SKIPPED t (x) | no" "" "Full mode at 50 %${n}t (x)"
GUI_ONLY='a.*' check "GUI_ONLY: the rest was not asked for" gui "a1${n}a2${n}b" "IDENTICAL a1${n}IDENTICAL a2" "" "a1${n}a2${n}b"
GUI_ONLY='a.*' check "GUI_ONLY: one that was asked for vanished" gui "a1${n}a2${n}b" "IDENTICAL a1" "gui a2" "a1${n}b"
GUI_ONLY='a.*' check "GUI_ONLY says nothing of another area" net "a1${n}b" "IDENTICAL a1" "net b" "a1"
FRESH_PARTS=car check "FRESH_PARTS: nothing compared, nothing forgotten" fresh "f2004/brake${n}survey x" "IDENTICAL f2004/brake" "" "f2004/brake${n}survey x"
check "a named area" gui "a" "IDENTICAL a" "" "a"
# (quick/browser.txt's "if changed:" line names this case)
VMODE=quick check "quick: an if-changed case not brought back" browser "docs/flags.md, web_pack's options${n}x" "IDENTICAL x" "" "docs/flags.md, web_pack's options${n}x"
# (quick/browser.txt, Task Q5: every case of the page is out of a quick run unless its code changed)
pages="theme lists the on-demand server${n}?join of a listed on-demand server${n}?join of an unlisted server${n}Full mode's fallback banner (montreal)${n}Full mode's render scale 100 % to 50 % mid-drive${n}Esc round trips back to the launcher${n}every drive with sound, no bank file left${n}GPU process under 1500 MB after each trip${n}reloads from the launcher and from a drive${n}partial imports over the pack (content/, cars and tracks/, one car, a zip)${n}the theme lists the imports${n}a drive in a car from a zip${n}an added car whose model needs a DLC${n}the file list of a folder of cars${n}Full mode on the traffic server through the gateway"
VMODE=quick check "quick: the page's cases not brought back" browser "$pages${n}x" "IDENTICAL x" "" "$(printf '%s\n' "$pages" x | sort -u)"
# (quick/csp.txt: an "if changed:" key is a regex, as every quick key is)
VMODE=quick check "quick: an if-changed regex key not brought back" csp "smoke${n}wav spa spa_fa_2026" "IDENTICAL smoke" "" "smoke${n}wav spa spa_fa_2026"
: > "$PROOF_VANISHED"
check "reported gone in a checkout once" gui "a${n}b" "IDENTICAL a" "gui b" "a"
printf '%s\tfull\tgui b\n' "$head" > "$PROOF_VANISHED"
check "reported gone by the other checkout at a commit HEAD has" gui "a${n}b" "IDENTICAL a" "" "a"
printf '%s\tquick\tgui b\n' "$head" > "$PROOF_VANISHED"
check "reported gone, but in the other mode" gui "a${n}b" "IDENTICAL a" "gui b" "a"
printf '0000000000000000000000000000000000000000\tfull\tgui b\n' > "$PROOF_VANISHED"
check "reported gone at a commit HEAD has not" gui "a${n}b" "IDENTICAL a" "gui b" "a"
: > "$PROOF_VANISHED"
[ "$(cat "$d/cases/full/physics.txt")" = "p1${n}p2" ] && echo "ok    a named area leaves the other areas' lists" || { echo "WRONG a named area changed another area's list"; bad=1; }
got=$(PROOF_RETIRED=$d/retired.txt bash "$here/vanished.sh" "$d" full gui physics)
[ "$got" = "physics p2" ] && echo "ok    a full run compares every area" || { echo "WRONG a full run printed [$got]"; bad=1; }
rm -rf "$d" "$PROOF_VANISHED"
exit $bad
