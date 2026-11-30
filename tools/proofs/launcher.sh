#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The launcher (Tasks 35-37b): every request list of re/gold/launcher (made by launcher_record.sh
# from the click scripts of tools/proofs/launcher/) answered by the game's own handlers
# (tools/launcher_oracle, AssettoCorsa.exe's code in .NET) and by the port (rustyac-launcher
# --transcript), each from its own empty player folder, answer for answer. One case per list.
area=launcher
. "$(dirname "$0")/lib.sh"
ls ${LAUNCHER_LISTS:-$gold/launcher}/*.req > /dev/null 2>&1 || need "$gold/launcher/practice.req" "the request lists (sh tools/proofs/launcher_record.sh)"
# NuGet's and dotnet's own folders inside the repo (never the user's profile or the system temp)
nu=$repo/target/nuget; mkdir -p "$nu/tmp"
export NUGET_PACKAGES="$(cygpath -w "$nu/packages")" DOTNET_CLI_HOME="$(cygpath -w "$nu/home")" TEMP="$(cygpath -w "$nu/tmp")" TMP="$(cygpath -w "$nu/tmp")" DOTNET_CLI_TELEMETRY_OPTOUT=1
{ dotnet restore --locked-mode --source https://api.nuget.org/v3/index.json tools/launcher_oracle/launcher_oracle.csproj &&
  dotnet build -c Release --no-restore tools/launcher_oracle/launcher_oracle.csproj; } > "$out/dotnet.txt" 2>&1 || { echo "dotnet build failed (see $out/dotnet.txt)" >&2; exit 2; }
build rustyac-launcher cargo build --release --locked --quiet -p rustyac-launcher
LO=$(ls tools/launcher_oracle/bin/Release/launcher_oracle.exe tools/launcher_oracle/bin/Release/net*/launcher_oracle.exe 2> /dev/null | head -n 1)
# the oracle takes only a fake player folder under re\scratch (never Documents); it is deleted at the end
fake=$repo/re/scratch/proofs/launcher
# the same display modes on both sides (the screen's own list changed between runs); twice to keep the dedup
export RUSTYAC_DISPLAY_MODES=1280x720,1280x720,1600x900,1920x1080
for req in ${LAUNCHER_LISTS:-$gold/launcher}/*.req; do
    name=$(basename "$req" .req)
    keep "$name" || continue  # quick keys: the list's name
    # both sides in the same folder (answers name it), one after the other, the folders kept apart after
    rm -rf "$fake"; mkdir -p "$fake/docs"
    "$LO" --docs "$(cygpath -w "$fake/docs")" --requests "$(cygpath -w "$req")" --out "$(cygpath -w "$out/$name.oracle.txt")" > "$out/$name.oracle.log" 2>&1
    mv "$fake/docs" "$fake/o"; mkdir -p "$fake/docs"
    target/release/rustyac-launcher.exe --transcript "$req" "$out/$name.port.txt" --docs "$fake/docs" --ac-root "$ac" > "$out/$name.port.log" 2>&1
    mv "$fake/docs" "$fake/p"
    python tools/proofs/tdiff.py "$out/$name.oracle.txt" "$out/$name.port.txt" > "$out/$name.diff.txt" 2>&1
    # the player folders the two sides leave must be the same too (backups/ is named by the time)
    diff -r -x backups "$fake/o" "$fake/p" >> "$out/$name.diff.txt" 2>&1; same_dir=$?
    res=$(tail -n 1 "$out/$name.diff.txt")
    if [ "$same_dir" = 0 ] && ! grep -q '^DIFFERENT' "$out/$name.diff.txt" && grep -q 'unchanged' "$out/$name.oracle.log"; then
        verdict "launcher $name" IDENTICAL "$(grep -m1 ' the same ' "$out/$name.diff.txt")"
    else
        verdict "launcher $name" DIFFERENT "$(grep -m1 -E '^DIFFERENT|^Only|differ' "$out/$name.diff.txt") $res"
    fi
done
# The controls window (Task W6): AC's own WPF window off the screen, with the devices of a stand-in
# dinput8.dll / xinput1_3.dll, and the port's, through the same script (tools/proofs/launcher/controls):
# after every step the window's state and the files it wrote, at the end the whole cfg folder.
scripts=$(for s in tools/proofs/launcher/controls/*.txt; do keep "controls_$(basename "$s" .txt)" && echo "$s"; done)
if [ -n "$scripts" ]; then
    MSYS_NO_PATHCONV=1 cmd /c "tools\\launcher_oracle\\standin\\build.cmd x86 target\\standin\\x86" > "$out/standin.txt" 2>&1 || { echo "the stand-in DLLs did not build (see $out/standin.txt)" >&2; exit 2; }
    build controls cargo build --release --locked --quiet -p rustyac-launcher --example controls
    printf 'SETUP x\n' > "$out/setup.req"
fi
for script in $scripts; do
    name=controls_$(basename "$script" .txt)
    for side in o p; do
        rm -rf "$fake/docs"; mkdir -p "$fake/docs/cfg"
        "$LO" --docs "$(cygpath -w "$fake/docs")" --requests "$(cygpath -w "$out/setup.req")" --out "$(cygpath -w "$out/setup.txt")" > "$out/$name.setup.log" 2>&1
        if [ $side = o ]; then
            timeout 300 "$LO" --docs "$(cygpath -w "$fake/docs")" --controls "$(cygpath -w "$script")" --standin "$(cygpath -w "$repo/target/standin/x86")" --out "$(cygpath -w "$out/$name.oracle.txt")" > "$out/$name.oracle.log" 2>&1
        else
            timeout 300 target/release/examples/controls.exe "$ac" "$fake/docs" "$script" "$out/$name.port.txt" > "$out/$name.port.log" 2>&1
        fi
        rm -rf "$fake/$side"; mv "$fake/docs/cfg" "$fake/$side"
    done
    diff "$out/$name.oracle.txt" "$out/$name.port.txt" > "$out/$name.diff.txt" 2>&1 && diff -r "$fake/o" "$fake/p" >> "$out/$name.diff.txt" 2>&1; same=$?
    if [ $same = 0 ] && grep -q 'unchanged' "$out/$name.oracle.log"; then
        verdict "launcher $name" IDENTICAL "$(grep -c '^== ' "$out/$name.oracle.txt") steps, $(grep -c '^file ' "$out/$name.oracle.txt") files written"
    else
        verdict "launcher $name" DIFFERENT "$(head -n 2 "$out/$name.diff.txt" | tr '\n' ' ' | cut -c1-200)"
    fi
done
rm -rf "$fake"
summary
