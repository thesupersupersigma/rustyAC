#!/bin/bash
# the traffic server back to Kunos' one lane and its earlier settings (run on tsss-server)
set -e
L=~/rustyac/dist-server/content/tracks/ks_black_cat_county/layout_long
C=traffic-traffic-server-1
cd "$L"
test -e ai_kunos
mkdir -p ~/rustyac/lanes_made && rm -rf ~/rustyac/lanes_made/ai && mv ai ~/rustyac/lanes_made/ai && mv ai_kunos ai
for f in extra_cfg.yml entry_list.ini server_cfg.ini; do
    docker exec $C sh -c "cp /data/cfg/$f.bak-onelane /data/cfg/$f"
done
cd ~/rustyac-src/server/traffic
docker compose restart traffic-server
sleep 30
docker compose logs --since 50s traffic-server 2>&1 | grep -i -E 'ERR|FTL|failed|startup completed' | tail -8
