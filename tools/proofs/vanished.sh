#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The cases that the last run of the same mode had and this one, asked to do them, has not, one a
# line; then this run's cases into the lists <out>/cases/<mode>/<area>.txt (run_all.sh; vanished_test.sh):
#   bash tools/proofs/vanished.sh <out> <mode> <area>...
# The areas are the run's own, so a named area says nothing of the others. A case is its name without
# " (run again alone)". An area cut to some of its cases is asked only for those, and its list keeps
# the rest: GUI_ONLY / RENDER_ONLY / SWEEP_ONLY say which; with a cut that names no cases (FRESH_PARTS,
# SURVEY_FROM, DUMPS_EVERY, LAUNCHER_LISTS, PROOF_QUICK_RE) nothing is compared.
out=$1 mode=$2; shift 2
retired=${PROOF_RETIRED:-$(dirname "$0")/retired.txt}
# a case reported gone by a run of either checkout (the git store they share: "<commit>\t<mode>\t<area> <case>",
# written only from a clean tree) is not reported again where that commit is in HEAD's history
git=(git -C "$(dirname "$0")")
shared=${PROOF_VANISHED:-$("${git[@]}" rev-parse --path-format=absolute --git-common-dir)/rustyac-proofs/vanished}
head=$("${git[@]}" rev-parse HEAD)
seen=$(awk -F'\t' -v m="$mode" '$2 == m { print $1 "\t" $3 }' "$shared" 2> /dev/null |
    while IFS=$'\t' read -r s c; do "${git[@]}" merge-base --is-ancestor "$s" HEAD 2> /dev/null && echo "$c"; done)
names() { sed -E 's/ \(run again alone\)$//' | sort -u; }
mkdir -p "$out/cases/$mode"
for a in "$@"; do
    log=$out/$a/cases.log list=$out/cases/$mode/$a.txt
    [ -s "$log" ] || continue  # the area did not run (the table says so): its list stays
    case $a in
        gui) only=$GUI_ONLY cut= ;;
        render) only=$RENDER_ONLY cut= ;;
        yebis_sweep) only=$SWEEP_ONLY cut= ;;
        fresh) only= cut=$FRESH_PARTS$SURVEY_FROM ;;
        dumps) only= cut=$DUMPS_EVERY ;;
        launcher) only= cut=$LAUNCHER_LISTS ;;
        *) only= cut= ;;
    esac
    new=$(sed -nE 's/^(IDENTICAL|DIFFERENT|ERROR|SKIPPED|EXPECTED) ([^|]*[^ |]) *(\|.*)?$/\2/p' "$log" | names)
    old=$([ ! -f "$list" ] || names < "$list")
    if [ -n "$cut$PROOF_QUICK_RE" ]; then asked=
    elif [ -n "$only" ]; then asked=$(printf '%s\n' "$old" | grep -E "^($only)( |\$)")
    else asked=$old; fi
    # a quick list's "<key> if changed:" case runs only when its files changed (run_all.sh): never missed
    [ "$mode" != quick ] || asked=$(printf '%s\n' "$asked" | grep -vxF -f <(sed -n 's/ if changed: .*//p' "$(dirname "$0")/quick/$a.txt" 2> /dev/null))
    gone=$(comm -23 <(printf '%s\n' "$asked") <(printf '%s\n' "$new") | grep . |
        grep -vxF -f <(sed -nE "s/^$a ([^|]*[^ |]) *\|.*/\1/p" "$retired") | sed "s/^/$a /" | grep -vxF -f <(printf '%s\n' "$seen"))
    if [ -n "$gone" ]; then
        echo "$gone"
        ! "${git[@]}" diff --quiet HEAD || { mkdir -p "$(dirname "$shared")"; printf '%s\n' "$gone" | sed "s/^/$head\t$mode\t/" >> "$shared"; }
    fi
    # what was not asked for stays in the list
    { comm -23 <(printf '%s\n' "$old") <(printf '%s\n' "$asked"); printf '%s\n' "$new"; } | grep . | sort -u > "$list.new"
    mv "$list.new" "$list"
    cp "$out/$a/times.tsv" "$out/cases/$mode/$a.times" 2> /dev/null  # for proof_tui's next ETA
done
exit 0
