#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Self-check of lib.sh's cache_key on a made-up install (target/proofs/key_test/ac, a few seconds): what a
# recording reads changes its key, another car or track does not.
area=key_test
PROOF_LOCKED=heavy  # (runs nothing)
real=$(cd "$(dirname "$0")/../.." && pwd)
export AC_ROOT=$real/target/key_test_ac
rm -rf "$AC_ROOT"
for f in acs.exe system/data/surfaces.ini content/cars/{ks_ferrari_f2004,ks_audi_r8_plus,some_mod}/data.acd content/tracks/{spa,some_track}/data/surfaces.ini; do
    mkdir -p "$(dirname "$AC_ROOT/$f")"; echo a > "$AC_ROOT/$f"
done
. "$(dirname "$0")/lib.sh"
bad=0
key() { (PROOF_INSTALL_KEY=; rm -rf "$out/reads"; install_key > /dev/null; cache_salt=$(salt_of car_oracle); cache_key "$@"); }
was=$(key run --track spa --car ks_audi_r8_plus)
# is <same|new> <what>: the key now against $was
is() {
    now=$(key run --track spa --car ks_audi_r8_plus)
    if { [ "$now" = "$was" ] && [ "$1" = same ]; } || { [ "$now" != "$was" ] && [ "$1" = new ]; }; then echo "ok    $2: $1 key"; else echo "WRONG $2: not the $1 key"; bad=1; fi
    was=$now
}
is same "nothing changed"
mkdir "$ac/content/cars/new_mod"; echo a > "$ac/content/cars/new_mod/data.acd"; is same "a mod car installed"
echo ab > "$ac/content/cars/some_mod/data.acd"; is same "another car changed"
echo ab > "$ac/content/tracks/some_track/data/surfaces.ini"; is same "another track changed"
echo ab > "$ac/content/cars/ks_audi_r8_plus/data.acd"; is new "the named car changed"
echo ab > "$ac/content/tracks/spa/data/surfaces.ini"; is new "the named track changed"
echo ab > "$ac/content/cars/ks_ferrari_f2004/data.acd"; is new "the oracle's own default car changed"
echo ab > "$ac/system/data/surfaces.ini"; is new "a file of system/ changed"
echo ab > "$ac/acs.exe"; is new "acs.exe changed"
[ "$(key run --car ks_audi_r8_plus)" != "$(key run --car some_mod)" ] && echo "ok    other arguments: new key" || { echo "WRONG other arguments"; bad=1; }
[ "$(reads ks_audi_r8_plus | grep -c '^cardata/ks_audi_r8_plus/car.ini ')" = 1 ] && echo "ok    the car's cardata/ is in it" || { echo "WRONG no cardata/"; bad=1; }
rm -rf "$AC_ROOT"
[ $bad = 0 ] && echo "all ok"
exit $bad
