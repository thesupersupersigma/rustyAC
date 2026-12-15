#!/bin/bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Packs the macOS release: rustyAC-vX.Y.Z-macos-universal.zip and its .sha256, with rustyAC.app
# (Intel and Apple Silicon in one) and HOW_TO_RUN_MACOS.txt beside it (docs/platforms.md 23.7):
#
#   cargo build --release --locked --target x86_64-apple-darwin -p rustyac-game --features wgpu --bin rustyac
#   cargo build --release --locked --target x86_64-apple-darwin -p rustyac-launcher
#   (the same two with --target aarch64-apple-darwin)
#   packaging/package_macos.sh 1.2.0 <inputs> dist
#
# The programs are joined with lipo from X86=<folder> and ARM=<folder> (default the two
# --target folders under ${CARGO_TARGET_DIR:-target}), or taken from PROGRAMS=<folder> when they
# are universal already. A program that is not universal (x86_64 and arm64) is refused.
# <inputs> holds what the repository cannot: FMOD Engine 2.03's universal libfmod.dylib and
# libfmodstudio.dylib (Firelight's, fmod.com's macOS download: api/core/lib and api/studio/lib)
# and required/ (base.json and the dlc_<app>.json lists, as for Linux). Firelight's dylibs keep
# their own signature; the programs and then the app are signed ad hoc (codesign --sign -),
# from the inside out: arm64 code does not run unsigned. Not notarised (no paid Apple account):
# macOS asks the player to allow it once (HOW_TO_RUN_MACOS.txt). The zip is read back: the
# expected names only, and the app's signature checked again after unpacking. No Assetto Corsa
# file is ever packed, except in a tester's build:
#
#   TEST_PACK=<rustyAC-test-pack.zip> TEST_ROUND=1 TEST_FILES=<folder> packaging/package_macos.sh 1.2.0 <inputs> <out>
#
# makes rustyAC-test-macos-r1.zip (folder rustyAC-test-macos/) with the pack and mac_check.sh
# beside the app, and TEST_FILES' files (the check's recordings and their expected dumps) in
# check/: always the whole build, never an update over an older round (prompts/_rules.md); built
# here only, sent privately, never by CI, never in a release.
set -euo pipefail
version=${1:?the version, e.g. 1.2.0}
inputs=${2:?the folder with libfmod.dylib, libfmodstudio.dylib and required/}
out=${3:-dist}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "the version must look like 1.2.0, not '$version'" >&2; exit 1; }
root=$(cd "$(dirname "$0")/.." && pwd)
target=${CARGO_TARGET_DIR:-$root/target}
[[ $target = /* ]] || target=$root/$target
abs() { [[ $1 = /* ]] && echo "$1" || echo "$root/$1"; }
name=rustyAC-v$version-macos-universal
file=$name
pack=${TEST_PACK:-}
if [[ -n $pack ]]; then
    [[ -z ${CI:-} ]] || { echo "a tester's pack holds Kunos' files: never built by CI" >&2; exit 1; }
    [[ ${TEST_ROUND:-} =~ ^[0-9]+$ ]] || { echo "a tester's build needs TEST_ROUND=<n>, the round it is for" >&2; exit 1; }
    name=rustyAC-test-macos
    file=$name-r$TEST_ROUND
fi
for f in "$inputs/libfmod.dylib" "$inputs/libfmodstudio.dylib" "$inputs/required/base.json" "$root/packaging/rustyAC.icns"; do
    [[ -f $f ]] || { echo "$f is missing" >&2; exit 1; }
done
mkdir -p "$out"
out=$(cd "$out" && pwd)
stage=$out/$name
rm -rf "$stage" "$out/$file.zip" "$out/$file.zip.sha256"
app=$stage/rustyAC.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Frameworks" "$app/Contents/Resources/required"

# the two programs, universal
for prog in rustyac-launcher rustyac; do
    if [[ -n ${PROGRAMS:-} ]]; then
        cp "$(abs "$PROGRAMS")/$prog" "$app/Contents/MacOS/$prog"
    else
        x86=$(abs "${X86:-$target/x86_64-apple-darwin/release}")/$prog
        arm=$(abs "${ARM:-$target/aarch64-apple-darwin/release}")/$prog
        for half in "$x86" "$arm"; do [[ -f $half ]] || { echo "$half is missing (build both targets first)" >&2; exit 1; }; done
        lipo -create "$x86" "$arm" -output "$app/Contents/MacOS/$prog"
    fi
done
cp "$inputs/libfmod.dylib" "$inputs/libfmodstudio.dylib" "$app/Contents/Frameworks/"
# every piece of code holds both halves, or there is no package
for code in "$app/Contents/MacOS/"* "$app/Contents/Frameworks/"*; do
    archs=$(lipo -archs "$code")
    [[ " $archs " == *" x86_64 "* && " $archs " == *" arm64 "* ]] || { echo "$(basename "$code") is not universal (it has: $archs); build x86_64 and arm64 and join them" >&2; exit 1; }
    echo "$(basename "$code"): $archs"
done

# what the launcher reads (the required-files lists), the icon, the licences
for list in "$inputs"/required/*.json; do
    case $(basename "$list") in base.json | dlc_*.json) cp "$list" "$app/Contents/Resources/required/" ;; esac
done
cp "$root/packaging/rustyAC.icns" "$app/Contents/Resources/"
for f in README.md LICENSING.md THIRD_PARTY_NOTICES.txt LICENSE-GPL LICENSE-MIT LICENSE-APACHE crates/rustyac-ode/LICENSE-ODE; do
    cp "$root/$f" "$app/Contents/Resources/"
done
printf 'APPL????' > "$app/Contents/PkgInfo"
# LSMinimumSystemVersion 10.13: what wgpu's Metal backend, SDL 3, FMOD 2.03 (Intel; arm64 is 11.0
# anyway) and WebKit's scheme handler and content rules need (docs/platforms.md 23.7)
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>en</string>
	<key>CFBundleDisplayName</key>
	<string>rustyAC</string>
	<key>CFBundleExecutable</key>
	<string>rustyac-launcher</string>
	<key>CFBundleIconFile</key>
	<string>rustyAC</string>
	<key>CFBundleIdentifier</key>
	<string>com.thesupersupersigma.rustyac</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>rustyAC</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$version</string>
	<key>CFBundleVersion</key>
	<string>$version</string>
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.racing-games</string>
	<key>LSMinimumSystemVersion</key>
	<string>10.13</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSHumanReadableCopyright</key>
	<string>rustyAC by thesupersupersigma, GPL-3.0-or-later. Assetto Corsa is Kunos Simulazioni's; FMOD is Firelight Technologies'.</string>
</dict>
</plist>
EOF
plutil -lint "$app/Contents/Info.plist" > /dev/null

# signed from the inside out: Firelight's dylibs keep their own (Developer ID) signature, the game
# is signed ad hoc, then the app (which signs the launcher, its main program, and seals the rest).
# No extended attributes may be left (a quarantine flag on an input stops codesign).
xattr -cr "$app"
for lib in "$app/Contents/Frameworks/"*; do
    codesign --verify --strict "$lib" 2> /dev/null || codesign --force --sign - --timestamp=none "$lib"
done
codesign --force --sign - --timestamp=none --identifier com.thesupersupersigma.rustyac.game "$app/Contents/MacOS/rustyac"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --deep --strict --verbose=1 "$app"

sed -e "s/@VERSION@/$version/g" "$root/packaging/HOW_TO_RUN_MACOS.txt" > "$stage/HOW_TO_RUN_MACOS.txt"
if [[ -n $pack ]]; then
    cp "$pack" "$stage/rustyAC-test-pack.zip"
    install -m 755 "$root/packaging/mac_check.sh" "$stage/mac_check.sh"
    if [[ -n ${TEST_FILES:-} ]]; then
        mkdir -p "$stage/check"
        cp "$(abs "$TEST_FILES")"/* "$stage/check/"
    fi
fi

# ditto keeps the signatures and the programs' modes; --norsrc: no AppleDouble files
(cd "$out" && ditto -c -k --norsrc --keepParent "$name" "$file.zip")
expected=$(cd "$out" && find "$name" -type f | sort)
rm -rf "$stage"
# read it back: exactly the staged names, and the app still signed once unpacked
packed=$(zipinfo -1 "$out/$file.zip" | grep -v '/$' | sort)
[[ $expected == "$packed" ]] || { echo "the zip does not hold what it should:" >&2; diff <(echo "$expected") <(echo "$packed") >&2; exit 1; }
back=$out/.readback-$$
rm -rf "$back" && mkdir -p "$back"
ditto -x -k "$out/$file.zip" "$back"
codesign --verify --deep --strict "$back/$name/rustyAC.app" || { echo "the app's signature did not survive the zip" >&2; exit 1; }
rm -rf "$back"
(cd "$out" && shasum -a 256 "$file.zip" > "$file.zip.sha256")
echo "packed $out/$file.zip ($(stat -f %z "$out/$file.zip") bytes, $(du -h "$out/$file.zip" | cut -f1))"
echo "$packed" | sed 's/^/  /'
cat "$out/$file.zip.sha256"
