#!/bin/bash
# the traffic server from one Kunos lane to five made lanes (run on tsss-server); back: back_onelane.sh
set -e
L=~/rustyac/dist-server/content/tracks/ks_black_cat_county/layout_long
C=traffic-traffic-server-1
cd "$L"
if [ ! -e ai_kunos ]; then mv ai ai_kunos; mkdir ai; fi
rm -f ai/fast_lane*.ai
cp ~/rustyac/lanes5/fast_lane_f*.ai ai/
chmod -R u=rwX,go=rX ai ai_kunos
echo "ai: $(ls ai | tr '\n' ' ')"; echo "ai_kunos: $(ls ai_kunos | tr '\n' ' ')"
for f in extra_cfg.yml entry_list.ini server_cfg.ini; do
    docker exec $C sh -c "test -e /data/cfg/$f.bak-onelane || cp /data/cfg/$f /data/cfg/$f.bak-onelane"
    docker cp ~/rustyac/highway5/$f $C:/data/cfg/$f
done
cd ~/rustyac-src/server/traffic
docker compose restart traffic-server
sleep 40
docker compose ps --format '{{.Name}} {{.Status}}'
docker compose logs --since 70s traffic-server 2>&1 | grep -v 'Invite link' | grep -i -E 'ERR|FTL|failed|Exception|lane|spline|startup completed|slots|overbook' | tail -25
