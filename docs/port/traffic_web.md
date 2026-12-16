# Task W8: the browser on our own traffic server

The traffic server is AssettoServer (v0.0.55-pre49), run unchanged, with its AI traffic on and every CSP
requirement off (Task NH-1, `docs/csp/assettoserver.md`). Task W8 put the browser on it through the
gateway (`crates/rustyac-gateway`, `docs/port/multiplayer_web.md`).

## In plain English

- **It works.** The browser joins the traffic server through the gateway, stays, and draws the traffic
  cars driving round it. Part 0 found this with no code change (158 s, four traffic cars, 41 frames a
  second). Part 1 stayed **10½ minutes** with the browser and the desktop on the same server and ten
  traffic cars: no kick, nothing lost.
- **Two small fixes:**
  1. AC's name tags over the traffic cars in Full mode now carry the server's names ("Traffic 2" ...),
     as on the desktop. Before, the page showed "Driver 1", "Driver 2". AC's own online overlays stay off
     in the page (it has its own panel).
  2. The traffic cars made tyre smoke because the server assumes every traffic car has 0.65 m tyres.
     That is a server setting: each traffic car now gets its own tyre size (below).
- **How many traffic cars:** on this PC, 10 to 20 round a player keep Full mode at about 24 frames a
  second and the Debug view at 31 to 48. At 40, Full mode halves. The server is set to **10 round each
  player, 20 at most**.
- **A track:** Black Cat County (long layout) is the recommendation: free, a 560 MB download, 11 km of
  country roads. The list is below.
- **What a browser player misses without CSP:** traffic shows name tags and map dots, the server's own
  window (its Lua script) does not run, collisions with traffic cannot be switched off, and the cars
  drive on the base game's physics.

## 1. The name tags (fix 1)

`GameGui::server_names` (`crates/rustyac-game/src/render/gui.rs`) is the loop `GameGui::update` already
ran for the desktop (`CarAvatar::setDriverInfo`: the server names the drivers, name tags and tables
follow), taken out so that the page can call it alone. The page calls it after every frame with the
client's cars (`OnlineSession::net_cars`, `crates/rustyac-web/src/full.rs`, `GuiLoop::exchange`). The
page's `HudInfo.online` stays `None`, so AC's online overlays (the ping and quality overlay, the welcome
box, the disconnect countdown, the server's rules on "Race control") stay off. The page's online JSON
lists the tags' names as `name_tags` (what the kept case reads).

A car whose driver left reads "car <slot>", as on the desktop (`OnlineSession::driver_of`).

**AC's overlays as a choice, later:** about a quarter of a session. A page setting (a `?` parameter in
`docs/flags.md` and a switch in the page's settings) that puts `online.gui_state(player_in_pit)` into
`full::hud_info`, as the desktop does, and one browser case. The decision to make first: the page's panel
and AC's overlays would both show the chat and the drivers, and both want Enter for the chat line, so one
of them has to give way while the overlays are on.

## 2. Tyre smoke (fix 2, a server setting)

The server sends each traffic car's wheel speed as `speed / (TyreDiameterMeters / 2)` (`AiState.cs`),
with 0.65 m for every car unless `AiParams.CarSpecificOverrides` gives a car its own. An E30's tyres are
0.609 m, so its wheels turned 6 % too slowly for the road and the clients drew smoke. The per-car sizes,
from each car's own `data.acd` (`tyres.ini`, the default compound of `[COMPOUND_DEFAULT] INDEX`,
`2 x RADIUS`; read with `tools/acd_extract.py`):

| car | default compound | RADIUS front / rear | `TyreDiameterMeters` | DLC |
|---|---|---|---|---|
| `bmw_m3_e30` | Semislick | 0.30445 / 0.30445 | 0.6089 | none |
| `ks_toyota_gt86` | Semislicks | 0.3126 / 0.3126 | 0.6252 | none |
| `alfa_romeo_giulietta_qv` | Street | 0.3205 / 0.3205 | 0.641 | none |
| `ks_mazda_miata` | Street 90s | 0.2888 / 0.2888 | 0.5776 | none |
| `ks_audi_a1s1` | Semislicks | 0.30735 / 0.30735 | 0.6147 | none |
| `ks_alfa_mito_qv` | Semislicks | 0.3126 / 0.3126 | 0.6252 | none |
| `ks_porsche_macan` | Street | 0.373 / 0.373 | 0.746 | none |
| `ks_porsche_cayenne` | Street | 0.3696 / 0.3696 | 0.7392 | none |
| `ks_maserati_quattroporte` | Street | 0.3525 / 0.3525 | 0.705 | none |
| `ks_ford_mustang_2015` | Semislick | 0.3433 / 0.3513 | 0.6946 (the mean; each axle 1.1 % off) | none |

(DLC: the key in the car's model files, as `crates/rustyac-content/src/required.rs` reads it. The
`ks_mazda_mx5_nd` and `ks_nissan_370z` need the Japanese Pack and `ks_bmw_m4` Dream Pack 2: left out.)

What stays: the server rounds the wheel speed to steps of 1/20 of a decade (`log10(w + 1) * 20`, one
byte), so between steps a traffic car's wheels can still be up to about 6 % off. And the tyre grows a
little with speed (`RADIUS_ANGULAR_K`, under 1 mm at 80 km/h). Neither was measured for smoke.

`server/traffic/cfg/extra_cfg.yml` has the three cars of the server's entry list;
`tools/proofs/traffic_server.sh` has the E30.

## 3. Results (all on this PC, 127.0.0.1)

The runs: `re/scratch/taskW8/p1/run.sh` (traffic server, gateway, page, optionally the desktop),
`tools/proofs/traffic_server.sh` (the server's files and its start).

**The long stay:** ten traffic slots at Spa, the desktop (`rustyac.exe --join ws://...`) and the page
(Full mode, medium) through the gateway, **630 s**. Both stayed to the end, no kick (the server's log has
none), the page lost no datagram and was never "lost"; at the end all ten traffic cars were there and
moving. The desktop took 6400 to 9100 states of each traffic car in order; the page's car reached it
out of order more often than in order (1239 + 1887), as in Part 0 (261 + 391): the page's states come
through the WebSocket at the page's frame rate, not on the physics' clock. Not looked into here.

**Frames a second:** the page alone (no desktop), Spa, one player, graphics preset **medium**, 1280 x 720,
headless Chrome, this PC's AMD Radeon Pro 5500M; 60 s of driving, one run each:

| traffic slots | Full mode (WebGPU) | Debug view (WebGL2) | traffic cars within 300 m at the end |
|---|---|---|---|
| 4 (the smoke run) | 42.2 | - | 4 |
| 10 | 24.8 | 48.5 | 6 / 5 |
| 20 | 23.8 | 31.0 | 6 / 8 |
| 40 | 12.2 | 17.9 | 9 / 13 |

In Full mode the time goes to the GPU (83-193 ms of waiting a frame). What counts is how many traffic
cars are near, more than how many slots there are; the server keeps that number with
`AiPerPlayerTargetCount`. **Set the server to 10 round each player and 20 in all**
(`AiPerPlayerTargetCount: 10`, `MaxAiTargetCount: 20`, 20 traffic slots): no slot then stands for more than
one car (no jumps, NH-1.2), and a player sees about what the 10 and 20 rows measured. One run per cell:
the numbers move with what else the PC does.

## 4. Tracks

Traffic needs the track's AI line, `ai/fast_lane.ai` (or `fast_lane.aip`), in the server's copy of the
layout. Every installed track the public pack holds has one, so every track works. A Kunos line is one
lane, one way: the traffic drives the racing line in the racing direction. Two-way traffic and several
lanes need lines made for it (none installed).

For cruising:

| track / layout | what it is | length | pit boxes | browser download | DLC | the server needs |
|---|---|---|---|---|---|---|
| **`ks_black_cat_county` / `layout_long`** (recommended) | US country roads, Kunos | 11.2 km | 24 | 559 MB | none | the layout's `ai/` added to the pack, a `data_track_params.ini` entry (made-up place) |
| `ks_highlands` / `layout_long` | Scottish country roads, Kunos | 12.2 km | 24 | 1111 MB | none | as above |
| `ks_highlands` / `layout_int` | the same roads, shorter | 8.2 km | 24 | 1111 MB | none | as above |
| `ks_nordschleife` / `touristenfahrten` | the tourist drive, Kunos | 19.1 km | 32 | 1163 MB | Dream Pack 1 | as above; its AI line is 17.7 MB (the server builds a cache from it once) |
| `spa` | the circuit (what the tests drove) | 7.0 km | 24 | 517 MB | none | as above |
| `ct_backwoods` | a mod's country circuit | - | 32 | 179 MB | none | as above; a mod, Super decides |

Left out: `trento-bondone` (point to point, 4 pit boxes), the drag strips, and every circuit not listed
(they work, but are race tracks). Player slots come first in the entry list and take the pit boxes; traffic
slots need none (the server's config checks no pit count).

**Black Cat County with `server/traffic/cfg` as committed** (`re/scratch/taskW8/p1/bcc.sh`): the Windows build of the server read the 28 slots, the desktop joined
directly (slot 1, a GT86), drove 90 s and left at 95 km/h; ten traffic cars (slots 8-17, all three models)
were round it, there at the end, each 745 to 1551 states in order. The page did not drive it (the test pack
has no Black Cat County).

## 5. What a browser player misses without CSP

The page speaks Kunos' protocol, as the desktop in Vanilla mode does, so it misses what only CSP brings
(`docs/csp/assettoserver.md` §3-4):

- **Name tags and map dots on traffic.** The server asks CSP clients to hide them (`AB 02`); the page and
  the desktop ignore that message and show them, now with the server's names.
- **The server's window.** AssettoServer's Lua script (its info and admin window, the car reset key) runs
  only in CSP's Lua host. The page has no Lua and gets no window.
- **Collisions with traffic.** The server switches them off per car through that Lua script; without it,
  traffic can always be hit.
- **Physics.** The player's car drives on the base game's physics; CSP's extended physics (`--csp` on the
  desktop) is not in the page. The traffic cars are drawn where the server puts them, so they are the same
  for everybody.
- Also off on this server, for everybody: CSP weather (WeatherFX), CSP's car updates, Steam sign-in.

## 6. The kept case

`tools/proofs/browser.sh`, "Full mode on the traffic server through the gateway": the traffic server
(`traffic_server.sh`, one player slot and four traffic slots at Spa), a gateway, the page in Full mode
driving 60 s; IDENTICAL when it is driving, not lost, all four traffic cars are there and one or more is
moving at the end, and the name tags read `Player, Traffic 1, Traffic 2, Traffic 3, Traffic 4`. Skipped
where `ignored/AssettoServer-bin` is missing. About 2 minutes.

## 7. Setting it up on the server (for Super)

The panel of Task 38e cannot start it: its containers are fixed templates of our acServer and gateway
images. So the traffic server runs as a fixed server beside its own gateway, from `server/traffic/`
(AssettoServer's makers' own Docker image, which carries the .NET runtime it needs; nothing to install).
Its game port is not published: players reach it only through the gateway's WebSocket and the tunnel.

1. **On the PC (PowerShell): the pack with the track, the cars and the AI line.**

   ```powershell
   cd C:\Users\thesupersupersigma\Desktop\project5\rustyAC-web
   python server/make_server_pack.py --car bmw_m3_e30 --car ks_toyota_gt86 --car alfa_romeo_giulietta_qv --track ks_black_cat_county/layout_long
   $ai = "C:\Program Files (x86)\Steam\steamapps\common\assettocorsa\content\tracks\ks_black_cat_county\layout_long\ai"
   New-Item -ItemType Directory -Force dist-server\content\tracks\ks_black_cat_county\layout_long | Out-Null
   Copy-Item -Recurse -Force $ai dist-server\content\tracks\ks_black_cat_county\layout_long\
   scp -r dist-server tsss-server:/srv/rustyac/
   ```

2. **On the server: the code, the folders, the start.** `server/.env` (the kit's) gives `GATEWAY_BIND`
   and `GATEWAY_ORIGINS`.

   ```sh
   cd ~/rustyac-src && git pull
   chmod -R u=rwX,go=rX /srv/rustyac/dist-server
   sudo mkdir -p /srv/rustyac/traffic/cache /srv/rustyac/traffic/logs
   sudo cp -r ~/rustyac-src/server/traffic/cfg /srv/rustyac/traffic/
   cd ~/rustyac-src/server/traffic
   docker compose --env-file ../.env up -d
   docker compose logs --tail 30 traffic-server   # look for "Server startup completed"
   ```

   An admin password, if wanted: `ADMIN_PASSWORD=` in `/srv/rustyac/traffic/cfg/server_cfg.ini` (the copy,
   never the repo), then `docker compose restart traffic-server`.

3. **Cloudflare Tunnel:** one more route above the site's own entry, as for Spa and Laguna Seca
   (`docs/port/multiplayer_web.md`, "Cloudflare Tunnel routes"): `rustyac` / your domain, path
   `net/traffic`, service `http://localhost:9692` (or `<GATEWAY_BIND>:9692`).

4. **The page's list:** add this line to `web/servers.json` (after the Laguna Seca line, with a comma
   after that one), commit, push, and redeploy the site in Coolify:

   ```json
   { "id": "traffic", "name": "Black Cat County, traffic (BMW M3 E30, Toyota GT86, Alfa Giulietta)", "url": "/net/traffic", "cars": ["bmw_m3_e30", "ks_toyota_gt86", "alfa_romeo_giulietta_qv"], "track": "ks_black_cat_county", "layout": "layout_long" }
   ```

5. **How a player picks it:** in the page, Multiplayer (or AC's launcher's online list in the page):
   "Black Cat County, traffic", pick one of the three cars, Join. The page downloads the track and the
   three cars once (about 820 MB).

Another track: change `TRACK=` and `CONFIG_TRACK=` in the server's `cfg/server_cfg.ini`, add its section to
`cfg/data_track_params.ini`, put that layout and its `ai/` into the pack (step 1 with its name), and change
the `servers.json` line.

## 8. Not proven

- The server on Linux in Docker (only the Windows build ran, on this PC), the tunnel route and the page
  on the site: Part 2's steps are untested words.
- Tyre smoke itself was not measured (the size comes from the cars' data and the server's formula).
- Frame rates on any other PC; each cell is one run.
- The page's own car reaching the desktop out of order (section 3) was seen, not explained.
