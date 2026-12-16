#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Task W8: our own traffic server (AssettoServer, unchanged, ignored/AssettoServer-bin) on 127.0.0.1 for a
# test: CSP extras off, AI traffic on, Spa, `players` slots of bmw_z4_gt3 then `traffic` slots of
# bmw_m3_e30. Writes its cfg into <folder>, copies the content it reads (the cars' data.acd, the track's
# ai/ and data/) from the install, starts it for <seconds> in the background and returns when it is up.
# The caller ends it (taskkill //F //IM AssettoServer.exe). Ports: TCP/UDP 9650, HTTP 8091.
# Usage: traffic_server.sh <folder> <players> <traffic> <seconds>
# Its sockets bind 0.0.0.0 (hard-wired); its outbound HTTP (an IP geolocation lookup it always tries) goes
# to a dead loopback proxy, so nothing leaves the PC (rule 9).
dir=$1; players=$2; traffic=$3; secs=$4
repo=$(cd "$(dirname "$0")/../.." && pwd)
ac=${AC_ROOT:-"C:/Program Files (x86)/Steam/steamapps/common/assettocorsa"}
exe=$repo/ignored/AssettoServer-bin/AssettoServer.exe
[ -f "$exe" ] || { echo "no $exe (docs/csp/assettoserver.md, NH-1)"; exit 2; }
tasklist | grep -qi AssettoServer.exe && { echo "an AssettoServer is still running"; exit 1; }
rm -rf "$dir/cfg" "$dir/cache" "$dir/logs" "$dir/content"
mkdir -p "$dir/cfg" "$dir/content/tracks/spa" "$dir/dotnet_extract"
for car in bmw_z4_gt3 bmw_m3_e30; do mkdir -p "$dir/content/cars/$car" && cp "$ac/content/cars/$car/data.acd" "$dir/content/cars/$car/"; done
cp -r "$ac/content/tracks/spa/ai" "$ac/content/tracks/spa/data" "$dir/content/tracks/spa/"
total=$((players + traffic))
sed "s/^MAX_CLIENTS=.*/MAX_CLIENTS=$total/" > "$dir/cfg/server_cfg.ini" <<'INI'
[SERVER]
NAME=rustyAC traffic test
CARS=bmw_z4_gt3;bmw_m3_e30
CONFIG_TRACK=
TRACK=spa
SUN_ANGLE=16
PASSWORD=
ADMIN_PASSWORD=traffic-test-admin
UDP_PORT=9650
TCP_PORT=9650
HTTP_PORT=8091
MAX_BALLAST_KG=0
PICKUP_MODE_ENABLED=1
LOOP_MODE=1
SLEEP_TIME=1
CLIENT_SEND_INTERVAL_HZ=18
RACE_OVER_TIME=60
KICK_QUORUM=85
VOTING_QUORUM=80
VOTE_DURATION=20
BLACKLIST_MODE=1
FUEL_RATE=100
DAMAGE_MULTIPLIER=0
TYRE_WEAR_RATE=100
ALLOWED_TYRES_OUT=-1
ABS_ALLOWED=1
TC_ALLOWED=1
START_RULE=0
TIME_OF_DAY_MULT=1
RESULT_SCREEN_TIME=10
MAX_CONTACTS_PER_KM=-1
STABILITY_ALLOWED=0
AUTOCLUTCH_ALLOWED=1
TYRE_BLANKETS_ALLOWED=1
FORCE_VIRTUAL_MIRROR=0
REGISTER_TO_LOBBY=0
MAX_CLIENTS=0
NUM_THREADS=2
UDP_PLUGIN_LOCAL_PORT=0
UDP_PLUGIN_ADDRESS=
AUTH_PLUGIN_ADDRESS=
LEGAL_TYRES=
WELCOME_MESSAGE=

[PRACTICE]
NAME=rustyAC traffic test
TIME=600
IS_OPEN=1

[DYNAMIC_TRACK]
SESSION_START=100
RANDOMNESS=0
SESSION_TRANSFER=100
LAP_GAIN=1

[WEATHER_0]
GRAPHICS=3_clear
BASE_TEMPERATURE_AMBIENT=20
BASE_TEMPERATURE_ROAD=6
VARIATION_AMBIENT=0
VARIATION_ROAD=0
WIND_BASE_SPEED_MIN=0
WIND_BASE_SPEED_MAX=0
WIND_BASE_DIRECTION=0
WIND_VARIATION_DIRECTION=0
INI
printf '[spa]\nNAME=Spa-Francorchamps\nLATITUDE=50.4372\nLONGITUDE=5.9714\nTIMEZONE=Europe/Brussels\n' > "$dir/cfg/data_track_params.ini"
skins=(0_jet_black Brilliant_red Cinnabar_red Macau_Blue_Metallic)
for ((i = 0; i < total; i++)); do
    if ((i < players)); then model=bmw_z4_gt3 skin=0_bmw_motorsport_2013_black ai=none; else model=bmw_m3_e30 skin=${skins[i % 4]} ai=fixed; fi
    printf '[CAR_%d]\nMODEL=%s\nSKIN=%s\nSPECTATOR_MODE=0\nDRIVERNAME=\nTEAM=\nGUID=\nBALLAST=0\nRESTRICTOR=0\nAI=%s\n\n' "$i" "$model" "$skin" "$ai"
done > "$dir/cfg/entry_list.ini"
# one AI state per traffic slot (no slot stands for several cars); the e30's own tyre size (W8: its
# data.acd tyres.ini, default compound, RADIUS 0.30445 front and rear) instead of the server's 0.65 m
cat > "$dir/cfg/extra_cfg.yml" <<YML
MinimumCSPVersion: ~
UseSteamAuth: false
EnableClientMessages: false
EnableUdpClientMessages: false
EnableWeatherFx: false
EnableCustomUpdate: false
EnableUPnP: false
EnableLegacyPluginInterface: false
EnableAi: true
AiParams:
  AutoAssignTrafficCars: false
  AiPerPlayerTargetCount: $traffic
  MaxAiTargetCount: $traffic
  MaxPlayerDistanceToAiSplineMeters: 30
  PlayerAfkTimeoutSeconds: 600
  CarSpecificOverrides:
    - Model: bmw_m3_e30
      TyreDiameterMeters: 0.6089
YML
cd "$dir" || exit 1
(HTTP_PROXY=http://127.0.0.1:9 HTTPS_PROXY=http://127.0.0.1:9 ALL_PROXY=http://127.0.0.1:9 NO_PROXY= \
    DOTNET_BUNDLE_EXTRACT_BASE_DIR="$(cygpath -w "$dir/dotnet_extract")" DOTNET_CLI_TELEMETRY_OPTOUT=1 \
    timeout "$secs" "$exe" > out.txt 2>&1 &)
for _ in $(seq 90); do grep -q "Server startup completed" out.txt 2>/dev/null && exit 0; sleep 1; done
echo "the traffic server did not start: $(grep -m1 -E 'ERR|FTL|Exception' out.txt)"
taskkill //F //IM AssettoServer.exe > /dev/null 2>&1
exit 1
