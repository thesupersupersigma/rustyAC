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
- **How many traffic cars:** Part 3 found the page slowed by AC's own sound bookkeeping, done for every
  place in the server's list, used or not (24 frames a second on Black Cat County). **Part 4 took it out
  for the browser** (section 9): the same server now gives **45 frames a second** with the sound on, and
  what is heard is the same. The server stays at **10 round each player, 20 at most**, 28 places.
- **"Out of order" was the server:** the desktop's count of the browser car's updates "out of order"
  counts updates the server never passed on. Kunos' server passes on every one (100 % of the browser's);
  the traffic server passes on only the newest each 55 ms, and only 4 a second for a player more than
  500 m away, so even desktop to desktop it gets 91 %. The game draws the car fine from what arrives.
- **Black Cat County in the browser:** 5 minutes with traffic, no kick, all ten traffic cars drawn and
  driving, their name tags right.
- **Lanes (Part 5, section 10):** a Kunos AI line is one lane, so a full road needs lanes made for it.
  `tools/traffic/make_lanes.py` makes them from the Kunos line; two-way traffic and four lanes one way both
  ran on this PC with every traffic car in its lane and on the tarmac. A full road (40 cars) was too much
  for the browser on this PC (16 frames a second).
- **A full road in the browser (Part 6, section 11):** the highway is five lanes with 40 traffic cars a
  player since 2026-12-18. Five fixes took the page on it from **19 to 33 frames a second** on this PC: the
  picture's submit no longer makes a GPU object for every draw, the physics no longer repeats per step what
  only changes with a car's new state, and for cars that are far or silent the page leaves out work nobody
  can see or hear. And the desktop no longer answers a server before its picture is loaded (a `--video` run
  was dropped at 48 places).
- **Never laggy (Part 7, section 12):** two more fixes nobody can tell take the full road from **32.5 to
  36 frames a second** on this PC with all 40 traffic cars. And the page now has a **frame budget**: when
  a frame takes more than 33 ms it stops stepping, drawing and playing the farthest traffic cars, never
  one within 150 m, and takes them back when there is room. On a PC a quarter slower than this one that
  is **31 frames a second instead of 23**. The graphics panel has the setting: Traffic cars shown, Auto
  (the default), 10, 20, All. What it cannot do: a machine too slow for the road itself and the ten cars
  nearest the player stays under 30.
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
"out of order" more often than in order (1239 + 1887), as in Part 0 (261 + 391). Part 3 found why
(below): the server, not the page.

**The page's car "out of order" (Part 3).** Nothing arrives out of order: the desktop's count of
"out of order" states is the game's `qos.badPackets`, and that counts a state whose sequence id is **more
than one** past the last one taken. The game takes every newer state, counts it good when its id is
the next one and bad otherwise, and drops an older or equal one without counting it
(`NetCarStateProvider::onRemoteStateReceived` @ 0x14011b1e0: the newer test at 0x14011b248, the gap
`seq - last` at 0x14011b413, good/bad at 0x14011b46e/0x14011b476; `crates/rustyac-net/src/net_car.rs`).
A state that comes after a skipped id is drawn as usual: for a gap under 5 its time stamp is still pulled
towards `last + gap x sendInterval` (0x14011b437-0x14011b461), so the car is placed at the right time, only
from fewer states. So "bad" means **ids the server never passed on**. The traffic server skips them in two
places (its source, `ignored/AssettoServer/AssettoServer/Server/`):

1. **Every tick, only the latest state of each player** (`ACServer.cs` `MainLoop`: a fixed 55 ms schedule,
   1000/18 in whole ms, `nextTick += sleepMs`; a car is sent when `HasUpdateToSend`, set once for each
   state that came in, `EntryCar.cs:199`). The clients send every 54 ms (`ACClient::sendInterval`), so a
   tick that gets two of them (a little jitter is enough) passes on only the second. Kunos' acServer
   passes on every state.
2. **Players more than 500 m apart get each other 4 times a second** (`NetworkBubbleDistance: 500`,
   `OutsideNetworkBubbleRefreshRateHz: 4`, `EntryCar.cs` `GetPositionUpdateForCar`): gaps of 4 to 7. This
   is most of Part 1's count: the page and the desktop drove apart round Spa (gaps of 4-7: 1688 of 3125).

Measured in Part 3 (`re/scratch/taskW8/p3/order.sh`, `count.py`): a desktop listens; a second client (the
desktop again, or the page in Full mode) drives at Spa; both through one gateway on this PC; 67-90 s
each. On the traffic server the 500 m bubble was widened to 100 km for these runs, so only point 1 counts.

| server | second client | states taken | in order (gap 1) | worst 60 s |
|---|---|---|---|---|
| Kunos' acServer (Spa, `server/spa`) | desktop | 1688 | **99.88 %** | 99.82 % |
| Kunos' acServer | page | 1247 | **100.00 %** | 100.00 % |
| traffic server (bubble off) | desktop | 1532 | **91.19 %** | 89.91 % |
| traffic server (bubble off) | page | 1307 | **88.60 %** | 88.26 % |

The page sends on the same 54 ms of physics time as the desktop, but its physics steps run in a batch
at each frame (`crates/rustyac-web/src/session.rs`), so its states leave 36 to 75 ms apart (median 54)
instead of evenly. acServer passes all of them on; the traffic server loses 2.6 points more of them than
of the desktop's. Not changed: a pacer that spread the page's sends would cost up to a frame of delay on
every state and could gain at most those 2.6 points, while 99 % is out of reach on that server for every
client. Nothing to fix on our side; the game handles the skipped ids as above.

**Frames a second (Part 1):** the page alone (no desktop), Spa, one player, graphics preset **medium**,
1280 x 720, headless Chrome, this PC's AMD Radeon Pro 5500M; 60 s of driving, one run each:

| traffic slots | Full mode (WebGPU) | Debug view (WebGL2) | traffic cars within 300 m at the end |
|---|---|---|---|
| 4 (the smoke run) | 42.2 | - | 4 |
| 10 | 24.8 | 48.5 | 6 / 5 |
| 20 | 23.8 | 31.0 | 6 / 8 |
| 40 | 12.2 | 17.9 | 9 / 13 |

**Frames a second (Part 3): three runs a cell, Full mode,** the same setting, each run under the quiet
proof lock (`re/scratch/taskW8/p3/fps.sh`, `fps2.sh`, table by `fps_table.py`). Two player slots (one
taken) plus the traffic slots, every traffic slot driving (`AiPerPlayerTargetCount` = the slots). "work":
the page's own time per frame (physics steps, the picture's draw calls, AC's sound, encode and submit);
"cars within": the mean over the drive (`web/check.mjs`'s new `others_near`).

| traffic slots | fps, runs 1 / 2 / 3 | mean | work ms (physics, draw, sound, submit) | GPU wait ms | cars within 100 m / 300 m |
|---|---|---|---|---|---|
| 4 | 45.4 / 28.3 / 39.3 | **37.6** | 27.0 (2.6, 9.9, 8.1, 6.4) | 65 | 0.8 / 2.1 |
| 6 | 41.3 / 34.0 / 38.4 | **37.9** | 26.5 (2.7, 9.0, 8.9, 5.9) | 60 | 0.8 / 2.7 |
| 10 | 33.4 / 27.6 / 29.7 | **30.2** | 34.4 (4.8, 10.1, 13.0, 6.5) | 78 | 1.1 / 4.2 |
| 20 | 25.7 / 24.6 / 24.4 | **24.9** | 39.9 (6.5, 9.5, 17.7, 6.1) | 88 | 1.1 / 5.4 |
| 20, name tags off (Ctrl+L) | 17.0 / 24.7 / 24.7 | **22.1** | 46.6 (9.6, 10.5, 19.6, 6.8) | 112 | 1.0 / 5.7 |
| 20, sound off (`&sound=0`) | 49.3 / 43.5 / 46.0 | **46.3** | 20.5 (4.0, 9.9, 0.0, 6.5) | 47 | 1.3 / 5.9 |

The rounds ran one cell after another (4, 6, 10, 20, tags off, then the next round), so a round's cells
saw the same PC. Round 2 was slower in every cell (a laptop GPU and CPU that had warmed up): read the
cells within a round, not single runs. Part 1's 10 = 20 was one such run (24.8 at 10); with three runs
10 is 30 fps and 20 is 25.

**What sets the floor: AC's sound, one car's worth for every slot of the entry list.**

- **Not a cap:** 4 slots reach 45 fps; with the sound off, 20 slots reach 46.
- **The page's one thread, not the GPU:** in every cell the frame rate is 1000 / work (37.6 fps at 27 ms,
  30.2 at 34, 24.9 at 40). The GPU wait (submit to done) is longer than a frame because frames overlap.
- **Not draw calls or the cars' level of detail:** the draw calls' CPU time stays at 9-10 ms from 4 to 20
  slots, and with the sound off the GPU wait halves with the same cars near (Full mode runs the game's
  `CarLodManager`, so far traffic is drawn at its low LODs).
- **Not the name tags:** with them off (the game's "Driver Names OFF" message on screen,
  `re/scratch/taskW8/p3/out/keys/keys_start.jpg`) rounds 2 and 3 gave 24.7 fps, as with them on (24.6,
  24.4); round 1's 17.0 is the warm PC.
- **The sound:** 4.2 ms + 0.67 ms per car each frame (all 18 runs; the fit counts the two player slots
  too), and 0 with `&sound=0`, which doubles the frame rate at 20 slots. The page has a car's sounds for
  **every slot of the entry list, taken or not** (`GameSim::opponent_infos`: the remote cars are "their
  slots, taken or not", as the game builds a car for every entry), and FMOD's HTML5 build mixes them on
  the page's only thread. Physics adds 0.36 ms per car that drives (less with the sound off: the sound's
  feed is filled during the steps).

**The server's numbers.** Black Cat County as committed (28 slots: 8 players, 20 traffic; one player
there, ten traffic cars driving) measured **23.9 fps** with 21.3 ms of sound a frame, what the fit gives for
all 28 slots (22.9 ms), against 5.3 ms of physics for the 11 cars that drove. So:

- **`AiPerPlayerTargetCount: 10` stays** (recommended): ten traffic cars round a player cost the page
  3.6 ms of physics a frame, and gave **1.9 traffic cars within 100 m and 5.0 within 300 m** on Black Cat
  County (Spa: 1.1 and 4.2 at 10). Five would save about 1.8 ms (1 fps) and halve the traffic.
- **What costs is the entry list's size**, about 0.67 ms a frame per slot whether a car is in it or not:
  28 slots gave 24 fps on this PC. For 30 fps on this PC (33 ms a frame, 8.6 ms less than the
  41.9 measured) the list needs about 15 slots or fewer (for example 4 players and 10 traffic slots,
  `MaxAiTargetCount: 10`), which serves fewer players. Super's call;
  the committed 28 is left as it is.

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
were round it, there at the end, each 745 to 1551 states in order.

**The page on Black Cat County (Part 3)** (`re/scratch/taskW8/p3/bcc_page.sh`; the pack from
`bcc_pack.toml`, the three cars and `ks_black_cat_county/layout_long`, 984 MB, built into the task's scratch
folder): the same committed config, the gateway, the page in Full mode (medium) as a GT86 in slot 1,
**300 s** of driving. No kick (the server's log: it connected, collided with traffic now and then, and
disconnected when the page closed); never lost, no datagram dropped, no console error; **all ten traffic cars
(slots 8-17) there and moving** at the end (15 to 97 km/h, 5 to 715 m away), 1.9 within 100 m and 5.0 within
300 m on average; the name tags read `Traffic 8` ... `Traffic 17` for them (the empty slots keep AC's "car
N" and are not drawn). 23.9 fps (section 3).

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
(AssettoServer's makers' own Docker image, which carries the .NET runtime it needs; nothing to install;
pinned to `0.0.55-pre49` and its digest, the version tried here: Docker Hub's `latest` is 2023's 0.0.54).
Its game port is not published: players reach it only through the gateway's WebSocket and the tunnel.

1. **On the PC (PowerShell): the pack with the track, the cars and the AI line.**

   ```powershell
   cd C:\Users\thesupersupersigma\Desktop\project5\rustyAC-web
   python server/make_server_pack.py --car bmw_m3_e30 --car ks_toyota_gt86 --car alfa_romeo_giulietta_qv --track ks_black_cat_county/layout_long
   $ai = "C:\Program Files (x86)\Steam\steamapps\common\assettocorsa\content\tracks\ks_black_cat_county\layout_long\ai"
   New-Item -ItemType Directory -Force dist-server\content\tracks\ks_black_cat_county\layout_long | Out-Null
   Copy-Item -Recurse -Force $ai dist-server\content\tracks\ks_black_cat_county\layout_long\
   scp -r dist-server tsss-server:rustyac/
   ```

   The pack's place on the server is `AC_PACK_DIR` of `server/.env`: on tsss-server `~/rustyac/dist-server`
   (not `/srv/rustyac/dist-server`, the kit's example), and the compose file reads it from there.

2. **On the server: the code, the folders, the start.** `server/.env` (the kit's) gives `GATEWAY_BIND`
   and `GATEWAY_ORIGINS`.

   ```sh
   cd ~/rustyac-src && git pull
   chmod -R u=rwX,go=rX ~/rustyac/dist-server
   sudo mkdir -p /srv/rustyac/traffic/cache /srv/rustyac/traffic/logs
   sudo cp -r ~/rustyac-src/server/traffic/cfg /srv/rustyac/traffic/
   cd ~/rustyac-src/server/traffic
   docker compose --env-file ../.env up -d
   docker compose logs --tail 30 traffic-server   # look for "Server startup completed"
   ```

   The copy `/srv/rustyac/traffic/cfg` is root's (the server writes into it). To change a file there later
   without sudo, write it through the container and restart:
   `docker cp ~/rustyac-src/server/traffic/cfg/extra_cfg.yml traffic-traffic-server-1:/data/cfg/`, then
   `docker compose --env-file ../.env restart traffic-server`.

   An admin password, if wanted: `ADMIN_PASSWORD=` in `/srv/rustyac/traffic/cfg/server_cfg.ini` (the copy,
   never the repo), then `docker compose restart traffic-server`.

3. **Cloudflare Tunnel:** one more route, as for Spa and Laguna Seca (`docs/port/multiplayer_web.md`,
   "Cloudflare Tunnel routes"): `rustyac` / your domain, path `net/traffic`, service
   `http://localhost:9692` (or `<GATEWAY_BIND>:9692`). **A new route lands at the bottom of the list, below
   the site's own entry, which then answers for it: move it above that entry.**

4. **The page's list:** `web/servers.json` holds this line (since Part 5); push, and redeploy the site in
   Coolify:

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
- Frame rates on any other PC. On this one the spread between rounds (28 to 45 fps at 4 slots) is bigger
  than some differences between cells; the Debug view was not measured again in Part 3.
- Part 4's frame rates are this PC's only; the live page's sound was checked on one 12 s tape (section
  9), and on the desktop's FMOD 1.08, not on the page's FMOD 2.03 (the page's call log is not kept in a
  live drive). The places that come and go (a traffic car placed or taken away) were in that tape only as
  far as the server did it in 12 s.
- The page on Black Cat County: one run of 5 minutes, one player.
- The skipped ids (section 3) were measured on the Windows build of the traffic server on this PC; on
  Linux in Docker its 55 ms sleep may jitter less, and the share in order may differ.

- Part 5: the lanes ran on the Windows build on this PC only, with one player; the live server's steps are
  untested words. 15 traffic cars was not run: 12 and 20 were. The one-way drive's collisions were not
  counted. (Two lanes each way, overbooking and the drop while loading: Part 6, section 11.)
- Part 6: the frame rates are this PC's, one drive of 90 s a run; the third round of each series ran on a
  warmer laptop (both sites lost about a fifth). The far cars' rays are proven by a unit test on a slope,
  not on a track; the stopped events' sound by call logs on the desktop's FMOD 1.08 over two 12 s tapes
  (the 5 s wait leaves 7 s of each), not on the page's FMOD 2.03. The 5 s taken for a stopped event's
  fade-out was not checked against the banks. The dynamic offsets ran on Chrome's WebGPU on this PC only
  (not on Vulkan, Metal or Firefox). Overbooking was seen from the desktop's tape, with the page as the
  second player: what the page itself was sent was not recorded. The window's start on a slow disk (a
  loading longer than this PC's) was not tried: the hold makes it the game's order whatever the time.

## 9. Part 4: the page's sound for cars that are not there

**In short:** on the traffic server's Black Cat County (28 places, one player and ten traffic cars there)
the page went from **27.1 to 44.6 frames a second** on this PC, with what is heard unchanged. The cost was
not the cars far away: it was AC's own bookkeeping, done for every sound event of every place each frame,
which the page pays for in microseconds a call where the game's DLL pays next to nothing.

### What the game does (acs.exe)

- **Every place has its sounds.** The game builds a car, with its `CarAudioFMOD` and its FMOD events (about
  33 a car), for every entry-list place, taken or not.
- **A place nobody is in, every frame.** `Game::onIdle` (0x140242730) calls `Game::renderAudio`
  (0x140242dc0), which walks the object tree and skips only objects whose own `isActive` is off; the car's
  sound object stays on. `CarAudioFMOD::renderAudio` (0x1400669b0) runs `startStopEvents` (0x1400678c0) and
  `setEventVolumes` (0x140067330) for every car, then returns (0x140066a16) when the car's node is not
  active (`car->carNode->isActive`: an empty place, or a car whose newest state is over 5 s old,
  `NetCarStateProvider::update` 0x14011d950). So such a car's events are stopped and given their volumes
  every frame, but get no position or parameters. `startStopEvents` also asks `isWithinRange` for its
  outside engine first: the "is it there" test comes after.
- **Every event of every place, every frame.** `AudioEngine::update` (0x1401fc080) walks every event ever
  made: its 3D attributes, `getGeometryOcclusion` between it and the listener, then
  `setVolume(base × (1 − direct occlusion))`. That is the per-place cost Part 3 measured.
- **A car too far: no distance cut in the updates.** A car that is there gets its positions and
  parameters every frame however far it is. Distance only decides what plays: `Sim::update` (0x14019ef90)
  ranks the cars that are there by distance to the listener; the outside engine, horn, outside traction
  control and limiter play for the 7 nearest (`listenerPriority < 7`), the turbo for the 6 nearest, and the
  outside engine and horn only within the event's own range (`AudioEvent::isWithinRange` 0x1401fa1c0: the
  listener's distance times the roll-off scale against the event's maximum distance). The other events of
  a car that is not the player's (wind, wheels, dirt, bodywork, gearbox) play only for the focused car.

### Where the page's time went

A CPU profile of the page (`web/check.mjs --cpu-profile`, a site built with names kept; ms per second
of drive, profiled at 15 fps) and a count of FMOD calls per frame (a scratch copy of `web/sound.js`):

| | before |
|---|---|
| the sound's frame (`AudioWorld::frame`) | 446 ms of 950 |
| ... in FMOD calls through `web/sound.js` | 440 |
| FMOD calls a frame | about 3,100 |
| ... of them `AudioEngine::update`'s walk | 946 `get3DAttributes` (each its own crossing from the wasm into JavaScript) + 936 `setVolume` |
| ... the places nobody is in (stops and volumes) | about 600 (17 places × about 35, from the code) |
| FMOD Studio's own update | 35 ms of 446 |

FMOD's HTML5 build answers each call through JavaScript (`get3DAttributes` fills a JavaScript object,
about 10 µs a call), on the page's one thread.

### The fix (the browser's live drive only)

`AudioOptions::live_page` (`crates/rustyac-game/src/audio.rs`), set by the page (`web.rs`) unless the drive
keeps a sound tape (a proof), leaves out two things (`docs/platform_differences.md`, "The sound's per-frame
bookkeeping"):

1. **`AudioWorld::skip_absent`** (`crates/rustyac-audio/src/sim.rs`): no `renderAudio` for a car that was not
   there the frame before either. Its first frame away still runs (every event stopped); it comes back
   started and given its volumes in one frame, before FMOD's update, as in the game.
2. **`AudioEngine::skip_occlusion`** (`crates/rustyac-audio/src/engine.rs`): no walk in `update`. The page's
   FMOD has no geometry (its HTML5 build has no `addPolygon`; the wasm answers occlusion 0), so the walk
   would set each event to its base volume, which FMOD already has: `event_set_base_volume` sets both, and
   both start at 1.

The desktop game and every proof do all the game does. `--audio-live-page` gives the desktop the page's
way, for the check below.

### What is heard

The mix can't be compared as a WAV: two plain desktop mixes of the same tape (FMOD 1.08's offline writer)
already differ about 0.8 s in. So the check is on FMOD's calls. The page's sound tape on the traffic server
(Black Cat County, 12 s, 28 places, 17 not there), heard on the desktop as the game and with
`--audio-live-page`, each with `--audio-log`:

```
python tools/web_checks/w8/live_page_check.py game.log live.log
game 1063952 lines, live 253434; left out: 439445 question, 64469 stop of a stopped event, 306604 volume it has
IDENTICAL apart from calls that change nothing
```

Every call the live way makes, answers included, is the game's, in the game's order; every call it
leaves out is a question (an FMOD `get`), a stop of an event that is stopped, or a volume the event already
has (the checker tracks both from the game's own calls; its self-test checks that a stop of a playing
event and a new volume are caught). The tape: `re/scratch/taskW8/p4/out/heard/page.soundtape`
(`re/scratch/taskW8/p4/heard.sh` makes it again).

### Frames a second

Black Cat County as committed (`server/traffic/cfg`), Full mode, medium, sound on, 90 s each, before and
after in turns (A B A B A B), each run under the quiet lock (`re/scratch/taskW8/p4/ab.sh`):

| site | fps runs 1 / 2 / 3 | mean | work ms (physics, draw, sound, submit) | cars within 100 m / 300 m |
|---|---|---|---|---|
| before (`101612b6`) | 27.1 / 27.0 / 27.4 | **27.1** | 36.0 (3.9, 8.0, 18.3, 5.7) | 1.1 / 3.9 |
| after | 43.6 / 44.8 / 45.4 | **44.6** | 21.6 (2.6, 8.1, 5.2, 5.7) | 1.2 / 4.0 |

No kick in any run. A first try that left out only the places nobody is in (and answered the 3D getters
from what the page last set, since dropped) gave 26.7 against 27.6: the walk was the cost.

**What the frame costs now:** the picture's draw calls (8.1 ms) and its encode and submit (5.7) are the
largest; the sound is 5.2 ms (the cars that are there: their positions, parameters, volumes, and FMOD's
update: 5.2 ms for the 11 cars there). So the entry list's size no longer sets the frame rate: a place
nobody is in costs nothing a frame after its first. **`AiPerPlayerTargetCount: 10` and the committed 28
places stay as they are.** FMOD in a worker is sized in `docs/enhanced/speed_ideas.md` (not done).

## 10. Part 5: lanes made from a Kunos line

**In short:** a Kunos AI line is one lane on the racing line. `tools/traffic/make_lanes.py` makes lanes side
by side from it, following the road, and the traffic server (unchanged) takes them: two-way traffic and a
four-lane road both ran on this PC, every traffic car on its lane and on the tarmac. **The road near one
player holds at most as many traffic cars as the entry list has traffic slots**, so a full road needs 40
slots, and that is what the browser pays for (the table below).

### How the server takes lanes (its source at v0.0.55-pre49, read, nothing copied)

- **Which files:** the layout's `ai/` folder (the track's, if the layout has none). `fast_lane.aip` if it is
  there (a zip of `.ai` files and a `config.yml`), else **every `fast_lane*.ai`, each one lane**, in name
  order, and a `config.yml` beside them if there is one. So Kunos' `fast_lane.ai` must not stay in a folder
  with made lanes: it would be one more lane, crossing the others.
- **Two file formats:** Kunos' version 7 (it takes each point's position, radius and camber and skips the
  rest, the room to the edges included) and its own compact one, version -1 (a count, then x, y, z, radius,
  camber a point). A lane whose ends are within 50 m is a loop. The file's point order is the lane's
  direction of travel.
- **A cache:** `cache/<hash>.aic`, keyed on the files' bytes, `LaneWidthMeters` and `TwoWayTraffic`: new
  lanes or settings make a new one by themselves.
- **Neighbouring lanes** are found by distance, nothing in the files names them: from every point the
  server looks `LaneWidthMeters` to the left and to the right (level, square to the lane) and takes a
  point of any lane within 2 m of that spot as the neighbour. Two lanes run the same way when their
  directions there agree. So **lanes must lie `LaneWidthMeters` apart**, and it refuses a width under
  2.1 m. The lanes side by side at a point (ten at most) are a group; its size is the key of
  `LaneCountSpecificOverrides`.
- **`TwoWayTraffic: true`** puts oncoming lanes into that group (a car is then spawned in any lane of the
  road, either way) and gives traffic to a player driving against a lane. Off, the group is only the lanes
  running the same way.
- **Lane changes: there are none.** A traffic car follows its lane point by point for as long as it lives.
  The only way from one file to another is a **junction** written in `config.yml` (a point of one lane to
  a point of another, with a probability and an indicator side; `ConnectEnd` joins a lane's end to
  another). Made lanes declare none, so cars never leave their lane. Junctions are also how a real map's
  exits and merges are made.
- **Speed:** each car draws `MaxSpeedKph` within `MaxSpeedVariationPercent`, plus `RightLaneOffsetKph` if
  the lane it is spawned in **has a lane to its left** (same way or oncoming). That is all the server knows
  of lanes' speeds: the leftmost lane is one speed, every other lane the other. In corners a car slows to
  `sqrt(9.81 x CorneringSpeedFactor x the point's radius)`.
- **Where cars are put:** from the lane point nearest the player, `MinSpawnDistancePoints` to
  `MaxSpawnDistancePoints` **points** on in his direction, then a random lane of the group there; never
  within `SpawnSafetyDistanceToPlayerMeters` of a player, and with the car's own gap (`Min`/
  `MaxAiSafetyDistanceMeters`) to the traffic cars next ahead and behind in that lane. A car is taken away
  once it is `PlayerRadiusMeters` from every player's place moved `PlayerPositionOffsetMeters` ahead.
- **How many:** `min(players x min(AiPerPlayerTargetCount, traffic slots), MaxAiTargetCount)`. Overbooking
  is that number over the slots: a slot then stands for two or more cars, at least 200 m apart
  (`MinStateDistanceMeters`), put down at least 1000 m apart, and each player is sent the nearest. So
  **overbooking adds nothing round one player**: it serves a second player somewhere else from the same
  slots.
- **FastLaneUtils** (its own command-line tool): cuts a line to a new start and end, reverses it, moves it
  up or down, and converts between Kunos' format and the compact one. It does not move a line sideways:
  it makes no lanes.

### `tools/traffic/make_lanes.py`

    python tools/traffic/make_lanes.py <the layout's fast_lane.ai> <out folder> --lanes N [--two-way] [--drive-left] [--lane-width 3.0] [--margin 0.5]
    python tools/traffic/make_lanes.py --widths <content/tracks> [track ...]
    python tools/traffic/make_lanes.py --test

- **The road from the line:** every point of a Kunos line carries the room to the track's left and right
  edge, which the game measures by walking sideways in 5 cm steps until the surface is no valid track
  (`AISpline::buildSides`, 0x1402a5630; left is `(dz, 0, -dx)` of the line's direction). The road's centre
  is the point moved by half the difference, its width the sum. Where the track is over a metre wider than
  its 120 m running median (a pit exit, a run-off: 10 to 40 m at a time) each side's own running median
  stands in, so the lanes do not swerve into the opening.
- **The lanes:** offsets of that centre line, `--lane-width` apart (what the server's neighbour search
  needs), `N` lanes centred on the road, or with `--two-way` `N` each way, the oncoming ones on the left of
  the centre (`--drive-left`: on the right) with their points reversed. Height follows the road's plane at
  the line's point (its normal), radius is the lane's own (the circle through points 9 m either side),
  camber is the line's (its sign turned for a reversed lane). Written in the server's compact format as
  `fast_lane_f<n>.ai` (the line's way) and `fast_lane_r<n>.ai` (against it), with `lanes.csv` for the check
  below. It refuses a folder that holds another `fast_lane*.ai`.
- **Made from Kunos' file:** the output goes into the server's pack only. Never committed, never in the
  web pack (the page needs no AI line online).
- **Checks:** `--test` (a 12 m road round a circle with the line swaying 3 m either side: the lanes stay
  within 5 cm of the road, the server's neighbour rule finds each lane's neighbour, reversed lanes run the
  other way). And on the real track, `track_info <track> <layout> --points <out folder>/lanes.csv`: the
  surface under every lane point and its height over the road.
- **What the line's "edge" is:** where the surface stops being valid track. On most Kunos tracks that is
  the grass. Where run-off tarmac counts as track (Silverstone's `OUT` and `CARPET`) the file says the road
  is wider than it is and the lanes wander onto the run-off: the check above shows it.

### The widths of every Kunos layout

From each layout's `fast_lane.ai` (`--widths`; 3 m lanes, 0.5 m kept at each edge; the mod layouts and
tracks installed here are left out):

| track / layout | length | narrowest | median | lanes one-way | lanes each way | loop | DLC |
|---|---|---|---|---|---|---|---|
| `imola` Imola | 4.9 km | 9.7 m | 10.5 m | 2 | 1 | yes | no |
| `ks_barcelona/layout_gp` Barcelona - GP | 4.6 km | 11.1 m | 12.3 m | 3 | 1 | yes | yes |
| `ks_barcelona/layout_moto` Barcelona - Moto | 4.7 km | 10.9 m | 12.2 m | 3 | 1 | yes | yes |
| `ks_black_cat_county/layout_int` Black Cat County | 6.4 km | 13.4 m | 14.4 m | 4 | 2 | yes | no |
| `ks_black_cat_county/layout_long` Black Cat County - Long | 11.2 km | 11.7 m | 13.9 m | 3 | 1 | yes | no |
| `ks_black_cat_county/layout_short` Black Cat County - Short | 6.5 km | 12.3 m | 13.0 m | 3 | 1 | yes | no |
| `ks_brands_hatch/gp` Brands Hatch - GP | 3.9 km | 8.5 m | 9.9 m | 2 | 1 | yes | yes |
| `ks_brands_hatch/indy` Brands Hatch - Indy | 1.9 km | 9.6 m | 11.2 m | 2 | 1 | yes | yes |
| `ks_drag/drag1000` Drag 1000m | 2.5 km | 20.0 m | 20.1 m | 6 | 3 | no | no |
| `ks_drag/drag2000` Drag 2000m | 2.5 km | 20.0 m | 20.1 m | 6 | 3 | no | no |
| `ks_drag/drag200` Drag 200m | 2.5 km | 20.0 m | 20.1 m | 6 | 3 | no | no |
| `ks_drag/drag400` Drag 400m | 2.5 km | 20.0 m | 20.1 m | 6 | 3 | no | no |
| `ks_drag/drag500` Drag 500m | 2.5 km | 20.0 m | 20.1 m | 6 | 3 | no | no |
| `ks_highlands/layout_drift` Highlands Drift | 5.2 km | 7.3 m | 10.5 m | 2 | 1 | yes | no |
| `ks_highlands/layout_int` Highlands | 8.1 km | 7.2 m | 10.5 m | 2 | 1 | yes | no |
| `ks_highlands/layout_long` Highlands Long | 12.2 km | 6.7 m | 10.3 m | 1 | 0 | yes | no |
| `ks_highlands/layout_short` Highlands Short | 1.7 km | 6.8 m | 9.0 m | 1 | 0 | yes | no |
| `ks_laguna_seca` Laguna Seca | 3.6 km | 9.2 m | 12.0 m | 2 | 1 | yes | no |
| `ks_monza66/full` Monza 1966 - Full Course | 10.0 km | 7.8 m | 10.7 m | 2 | 1 | yes | no |
| `ks_monza66/junior` Monza 1966 - Junior Course | 2.4 km | 8.2 m | 11.3 m | 2 | 1 | yes | no |
| `ks_monza66/road` Monza 1966 - Road Course | 5.8 km | 8.2 m | 9.6 m | 2 | 1 | yes | no |
| `ks_nordschleife/endurance` Nordschleife - Endurance | 25.2 km | 7.2 m | 8.3 m | 2 | 1 | yes | yes |
| `ks_nordschleife/endurance_cup` Nordschleife - Endurance Cup | 24.2 km | 5.0 m | 8.2 m | 1 | 0 | yes | yes |
| `ks_nordschleife/nordschleife` Nordschleife | 20.7 km | 5.0 m | 8.1 m | 1 | 0 | yes | yes |
| `ks_nordschleife/touristenfahrten` Nordschleife - Tourist | 20.7 km | 5.3 m | 8.2 m | 1 | 0 | yes | yes |
| `ks_nurburgring/layout_gp_a` Nurburgring - GP | 5.1 km | 8.2 m | 11.1 m | 2 | 1 | yes | no |
| `ks_nurburgring/layout_gp_b` Nurburgring - GP (GT) | 5.1 km | 8.2 m | 11.0 m | 2 | 1 | yes | no |
| `ks_nurburgring/layout_sprint_a` Nurburgring - Sprint | 3.6 km | 8.2 m | 12.1 m | 2 | 1 | yes | no |
| `ks_nurburgring/layout_sprint_b` Nurburgring - Sprint (GT) | 3.6 km | 8.2 m | 12.0 m | 2 | 1 | yes | no |
| `ks_red_bull_ring/layout_gp` Red Bull Ring GP | 4.3 km | 11.6 m | 11.9 m | 3 | 1 | yes | yes |
| `ks_red_bull_ring/layout_national` Red Bull Ring National | 2.3 km | 10.7 m | 12.6 m | 3 | 1 | yes | yes |
| `ks_silverstone1967` Silverstone 1967 | 4.7 km | 12.0 m | 14.2 m | 3 | 1 | yes | no |
| `ks_silverstone/gp` Silverstone GP | 5.8 km | 13.1 m | 15.3 m | 4 | 2 | yes | no |
| `ks_silverstone/international` Silverstone - International | 2.9 km | 14.3 m | 17.4 m | 4 | 2 | yes | no |
| `ks_silverstone/national` Silverstone - National | 2.6 km | 13.1 m | 15.1 m | 4 | 2 | yes | no |
| `ks_vallelunga/classic_circuit` Vallelunga - Classic | 3.2 km | 11.0 m | 12.3 m | 3 | 1 | yes | no |
| `ks_vallelunga/club_circuit` Vallelunga - Club | 1.7 km | 10.0 m | 12.1 m | 3 | 1 | yes | no |
| `ks_vallelunga/extended_circuit` Vallelunga | 4.0 km | 10.9 m | 11.9 m | 3 | 1 | yes | no |
| `ks_zandvoort` Zandvoort | 4.2 km | 6.1 m | 10.3 m | 1 | 0 | yes | no |
| `magione` Magione | 2.5 km | 10.3 m | 11.2 m | 3 | 1 | yes | no |
| `monza` Monza | 5.8 km | 8.6 m | 9.9 m | 2 | 1 | yes | no |
| `mugello` Mugello | 5.2 km | 9.4 m | 10.9 m | 2 | 1 | yes | no |
| `spa` Spa | 6.9 km | 8.9 m | 10.4 m | 2 | 1 | yes | no |
| `trento-bondone` Trento-Bondone | 17.1 km | 4.6 m | 6.3 m | 1 | 0 | no | no |

`drift` has an older line format (version 3) with no room to the edges: not in the table. DLC: Barcelona is
Dream Pack 2, Brands Hatch Dream Pack 3, the Nordschleife Dream Pack 1, the Red Bull Ring the Red Pack.
"Lanes each way" is half the one-way count. The widths are the track's as the line has them: valid track,
kerbs and run-off tarmac included.

**The best highway is Black Cat County**, the long layout (11.2 km) or the middle one (6.4 km, four lanes
with the margin kept everywhere): no DLC, the longest of the wide ones, the track the live server and its
players already have, and the only wide one that is a road. Its road is painted as two lanes each way
with a double yellow line between, about 14 m of tarmac. Checked against the track itself: with four 3 m
lanes on the long layout **every point of every lane is on `ROAD` or `OLD` (tarmac)**, though at the
narrowest place (11.7 m) the outer lanes' edges are 15 cm over and a car's side is still half a metre in.
Silverstone is as wide (13 to 15 m) but shorter, a circuit, and its width is partly run-off: four lanes on
the GP layout put a few points on kerbs and grass, and on the International layout a quarter of the outer
lane is on run-off. The drag strip is 20 m wide and not a loop. Everything else has room for two or three
lanes at most; Highlands Long, Zandvoort, the Nordschleife alone and Trento-Bondone for one.

### Tried on this PC

The server unchanged (its Windows build), the lanes made into its `ai/` folder, the desktop driving by
itself for 300 s as a GT86, every state it was sent kept (`--net-tape`) and counted by
`tools/web_checks/w8/lanes_drive.py` (`re/scratch/taskW8/p5/drive.sh`):

| | two-way, one lane each way | four lanes one way (`server/highway/cfg` with 40 cars a player) |
|---|---|---|
| lanes | `--lanes 1 --two-way`, 3 m; `TwoWayTraffic: true` | `--lanes 4`, 3 m |
| traffic slots, cars seen | 20, 20 | 40, 40 |
| states of traffic cars | 95,899 | 178,175 |
| from the lane's centre line | 99 % within 0.00 m, largest 0.01 m | 99 % within 0.01 m, largest 0.02 m |
| surface under the cars | `ROAD` and `OLD` only | `ROAD` and `OLD` only |
| against its lane's direction | 0 states | 0 states |
| lane changes | 0 | 0 |
| speed by lane (median) | 88 km/h both | 105 km/h the leftmost, 86 the other three |
| two traffic cars at one moment, nearest | **0.91 m, twice** (below) | 3.00 m (side by side in two lanes) |
| traffic cars within 100 m of the player | 4.2 (1 to 10) | **9.6** (0 to 15) |
| within 300 m | 11.3 (6 to 18) | **24.5** (8 to 35) |
| kick | none | none |

- **Traffic stays on the road and in its lane** in both: every state on a lane's centre line, on tarmac,
  facing the lane's way.
- **No lane changes**, as the source says. A car is taken away behind the player and put down ahead in
  another lane (276 and 494 times), which a player does not see happen.
- **A car through another: twice, two-way only.** At 147 s and 220 s the server put a car down on top of
  one already in the oncoming lane (1.1 m and 0.9 m apart, centre to centre), 460 m and 400 m from the
  player; they were apart again within half a second. It is the server's spawn check: it looks at the
  lane's points after and before the spawn point for a car, never at the point itself. Not seen in 494
  spawns on the four one-way lanes.
- **Two-way puts the oncoming lane where the player's line is.** The driver follows Kunos' racing line,
  which crosses the centre: 55 collisions with traffic in 300 s, 23 of them at over 100 km/h (head on).
  A player who keeps right meets none head on. (The one-way drive's collisions were not counted: its
  server log was overwritten by a later run.)
- **The paint:** Black Cat County's road is painted two lanes each way. The made lanes are offsets of the
  tarmac's middle, which is within about half a metre of the painted middle: now and then a car runs with
  its wheels on a line (the pictures). Four lanes one way means traffic on both sides of the double yellow
  line going the same way. **Two lanes each way** (`--lanes 2 --two-way`, group key 4) is what the paint
  shows; it was made and checked on the track (all four lanes on tarmac) but not driven.

**Pictures** (the browser page on the same two set-ups; the desktop gave none: its `--screenshot` draws no
online session, and with a window or `--video` the server dropped it while it loaded the 48 cars, "has
not sent a ping response for over 15 seconds"):
`re/scratch/taskW8/p5/shots/shots_twoway/near_1.jpg` to `near_8.jpg` and
`re/scratch/taskW8/p5/shots/shots_highway/near_1.jpg` to `near_8.jpg`.

### The settings that fill it

`server/highway/cfg/` is the highway: the traffic server's files with these changes
(`server/traffic/cfg/` is the one-lane set-up, the way back). **Since 2026-12-18 it is what the live server
runs, with five lanes** (Super: five lanes, 40 cars a player): `make_lanes.py --lanes 5 --lane-width 2.4
--margin 0.3`, `LaneWidthMeters: 2.4`, `AiPerPlayerTargetCount: 40`, the overrides under `5`. Every point
of the five lanes is on ROAD or OLD (`track_info --points`); the tool warns that the road is narrower than
12.6 m at 60 of 7284 points. The bullets below are Part 5's four lanes, as they were tried on this PC.

- **Slots:** 40 traffic slots for up to 40 cars round one player (the three models in turn), 8 player
  slots, 48 places. `AiPerPlayerTargetCount`: 40 in the drive above, **15 as committed** (the browser,
  below). `MaxAiTargetCount: 80`: with two players apart the same slots serve each his own (untried: one
  player only was driven).
- **Lanes:** `LaneWidthMeters: 3`, `TwoWayTraffic: false`, `LaneCountSpecificOverrides` under `4`
  (gaps 10 to 40 m).
- **Speeds:** `MaxSpeedKph: 110` (the leftmost lane), `RightLaneOffsetKph: -20` (the other three: 90).
  With two-way lanes every lane has a lane to its left, so every lane gets the offset: there the speed is
  `MaxSpeedKph + RightLaneOffsetKph` everywhere.
- **The window:** the lanes' points are 1.54 m apart, so `MinSpawnDistancePoints: 70` and
  `MaxSpawnDistancePoints: 300` put cars down 108 to 462 m ahead; `PlayerRadiusMeters: 300` with
  `PlayerPositionOffsetMeters: 150` keeps them from 150 m behind to 450 m ahead: 600 m of four lanes for 40
  cars, one every 60 m in a lane.
- **Traffic is only round a player who drives faster than it.** Cars are put down ahead and never nearer
  than 90 m: a player at traffic speed keeps them ahead of him.

### The browser on it

Black Cat County's four one-way lanes (`--lanes 4`, the highway's settings), the page in Full mode, medium,
sound on, driving by itself for 90 s, each run under the quiet lock; 20 and 40 in turns (A B A B A B), then
12 (`re/scratch/taskW8/p5/series.sh`, `series12.sh`, `page.sh`). "Traffic cars" is the traffic slots and
`AiPerPlayerTargetCount`, both; every one of them was there in every run.

| traffic cars (places) | fps runs 1 / 2 / 3 | mean | work ms (physics, draw, sound, submit) | cars within 100 m / 300 m |
|---|---|---|---|---|
| 12 (20) | 40.4 / 40.8 / 40.4 | **40.5** | 23.9 (2.7, 8.8, 5.8, 6.6) | 2.8 / 7.6 |
| 20 (28) | 21.5 / 20.1 / 25.7 | **22.4** | 46.4 (9.8, 14.0, 11.7, 10.9) | 3.7 / 10.6 |
| 40 (48) | 13.8 / 13.6 / 20.9 | **16.1** | 71.6 (24.2, 16.5, 18.7, 12.2) | 3.8 / 13.0 |

No kick in any run, no lost connection. (Part 4's 44.6 was 10 traffic cars on one lane.)

- **What sets the floor now: the traffic cars that are there**, not the places and not how near they are
  (the server keeps every one of them within 450 m). From 12 to 20 cars each car adds about 2.8 ms a frame:
  0.9 physics, 0.7 sound, 0.65 draw, 0.55 submit.
- **Physics grows fastest.** The page steps the physics 333 times a second whatever the frame rate, and
  every step moves every car that is there: a slower frame holds more steps, each dearer. At 40 cars the
  physics is a third of the frame, and in two runs of three the page fell behind real time (317 steps a
  second). The third run did not and drew 21 frames a second: at 40 the page is on that edge.
- **The count that keeps 30 frames a second on this PC: about 15** (between 12 at 40.5 and 20 at 22.4,
  by the frame's time; 15 itself was not run). `server/highway/cfg` is therefore committed with
  `AiPerPlayerTargetCount: 15` and 40 traffic slots: raising that one number to 40 fills the road as the
  desktop's drive above had it.
- **Fewer cars near than on the desktop** (3.8 against 9.6 within 100 m at 40): the page's 90 s include the
  half minute in which the server fills the road, and at 14 frames a second the page's car is slower.
  So the page's numbers are with a road less full than it gets.
- The pictures' runs (a screenshot every 2 s on top): 26.8 fps with 20 cars two-way, 15.4 with 40.

### Super's steps for the live server

The lanes are made on the PC and copied into the server's pack; the config goes in through the container
(the cfg copy on the server is root's). Each block starts where it says.

1. **PC (PowerShell): make the lanes and copy them and the config.**

   ```powershell
   cd C:\Users\thesupersupersigma\Desktop\project5\rustyAC-web
   $line = "C:\Program Files (x86)\Steam\steamapps\common\assettocorsa\content\tracks\ks_black_cat_county\layout_long\ai\fast_lane.ai"
   python tools\traffic\make_lanes.py $line dist-lanes\lanes5 --lanes 5 --lane-width 2.4 --margin 0.3
   scp -r dist-lanes\lanes5 tsss-server:rustyac/lanes5
   scp -r server\highway\cfg tsss-server:rustyac/highway5
   ```

   (`dist-lanes\` is not in git: add nothing from it. If `server_cfg.ini` on the server has an admin
   password, put it into the copied file before the next step.)

2. **Server: the switch.** `server/highway/go_highway5.sh` (in the server's clone after a pull) moves
   Kunos' `ai` folder to `ai_kunos` once, puts the five lanes in `ai`, keeps each config file's one-lane
   copy as `<file>.bak-onelane` in the container, copies the three files in, restarts the traffic server
   and prints its log's lines about lanes and errors:

   ```sh
   bash ~/rustyac-src/server/highway/go_highway5.sh   # "Adjacent lane detection completed", "Server startup completed"
   ```

3. **Nothing to change in the page:** the cars, the track and the address are the same.

**Back to one lane:** `bash ~/rustyac-src/server/highway/back_onelane.sh` (Kunos' `ai` back, the made
lanes to `~/rustyac/lanes_made/ai`, the three `.bak-onelane` files back, restart).

**Two lanes each way instead** (as the road is painted): `--lanes 2 --two-way` in step 1, and in
`extra_cfg.yml` `TwoWayTraffic: true`, `LaneWidthMeters: 3` and the overrides' key 4.

### A mod map

Not in this part. A highway map with lanes its community made would give exits, merges and lane changes
(junctions), which no Kunos track has. It would take: the map makers' yes to their files in the web pack
(Super's call), the map and its lane package in the server's pack, the map in the page's pack (its size
sets the download), and a frame-rate run, since such maps are far bigger than Black Cat County.

## 11. Part 6: what a traffic car costs the page, and the drop while loading

The highway the live server runs since 2026-12-18 (`server/highway/cfg`: five lanes one way, 40 traffic
cars a player, 48 places), on this PC with the server unchanged; the page in Full mode, medium, sound on,
driving by itself. Runners and logs: `re/scratch/taskW8/p6/` (`page.sh`, `ab.sh`, `prof2.sh`, `split.py`,
`kids.py`, `chain.sh`, `item4.sh`, `overbook.sh`, `pops.py`, `tape40.sh`).

### Where a remote car's time goes

Chrome's CPU profile of 90 s at 40 and at 12 traffic cars, before any fix (16.7 and 30.9 frames a second
with the profiler on). "A car more" is the difference over the 28 cars: a physics step's work by the
second (333 steps whatever the frame rate), a frame's work by the frame at 30 a second.

```
                                         40 cars            12 cars          a car more
                                      ms/s  ms/frame     ms/s  ms/frame    ms/s  ms/frame@30
PHYSICS (Session::advance)           288.3   17.30      132.7    4.29      5.56     0.185
  remote cars' step (after_cars)     179.6   10.78       66.4    2.14      4.05     0.135
    ground rays                      113.8    6.83       41.5    1.34      2.58     0.086
    sines and cosines (matrices)      44.7    2.68       17.3    0.56      0.98     0.033
  collision pass                      61.9    3.71       22.6    0.73      1.40     0.047
    counting to a space's member      26.8    1.61        4.3    0.14      0.80     0.027
  the player's car                    14.4    0.87       16.1    0.52      0        0
  world step                          13.1    0.79       11.9    0.39      0.04     0.001
DRAW (full::draw)                    235.1   14.10      348.1   11.25      3.05     0.102
  main pass                           98.1    5.88      128.9    4.17      1.84     0.061
  shadow maps                         68.3    4.10      131.5    4.25      0        0
  cars' update (CarAvatar::update)    27.2    1.63       23.4    0.76      0.94     0.031
  reflection cube                     22.5    1.35       41.8    1.35      0        0
SOUND (FMOD calls)                   214.9   12.89      185.0    5.98      7.41     0.247
  set3DAttributes                     67.6    4.05       56.1    1.81      2.40     0.080
  FMOD's own update                   49.3    2.96       45.5    1.47      1.59     0.053
  getListenerAttributes               23.5    1.41       22.6    0.73      0.73     0.024
  setParameterValue                   16.1    0.97       10.9    0.35      0.66     0.022
  stop                                 8.1    0.48        5.8    0.19      0.32     0.011
SUBMIT (present_to)                  181.2   10.87      240.4    7.77      3.32     0.111
  bind groups made                   138.3    8.30      182.2    5.89      2.58     0.086
```

- **A traffic car that is there cost 5.6 ms of every second in the physics** (whatever the frame rate) and
  0.46 ms of every frame in draw, sound and submit. Part 5's "2.8 ms a car" was that at 20 frames a
  second, where a frame holds 16 steps.
- **The physics was not superlinear in the cars**: per second it is a straight line (133 ms at 12, 288 at
  40). It looked so per frame because a slower frame holds more steps.
- **The biggest single cost was not a car's at all:** the picture's submit made a new GPU bind group for
  every draw that has constant buffers (8.3 ms a frame at 40 cars, 5.9 at 12).

**What the game does for a remote car** (acs.exe): every physics step `NetCarStateProvider::step`
(0x14011bd00, after `dWorldStep`): `getSmoothBodyMatrix` (0x140119310: the matrix of the newest state's
Euler angles, and the one before's, which it never reads; the heading turned by the velocity's change; a
ray under the body), then per wheel two camber matrices, two steer matrices at the front, a ray to the
ground, the spin's matrix; the body's place into ODE, the wake for the slipstream (`stepLagging`
0x14011cf60 instead after 5 s without news). Every second step the collision pass (`dSpaceCollide2`
0x1403430a0, `dxSimpleSpace::collide2` 0x140342a60) tries each remote car's space against the static
world. Once a step for all of them `ACClient::onPhysicsStep` (0x14004f1d0). Once a frame
`NetCarStateProvider::update` (0x14011d950), and the sound: `CarAudioFMOD::startStopEvents`
(0x1400678c0), `renderAudio` (0x1400669b0), `AudioEngine::update` (0x1401fc080).

**The desktop, one line of reference:** the desktop on the same server with 40 traffic cars
(`re/scratch/taskW8/p6/desk.sh`: headless, frames drawn off screen at 1600 x 900 with the default video
settings, FMOD without a sound card; physics, picture and sound on threads of their own): the physics
step 0.93 ms (333 a second held, a third of one core), a frame 14.5 ms (69 a second); the sound's time
is not printed in that mode. The page's one thread did all three in 57.8 ms a frame before the fixes
(a physics step 0.87 ms) and does them in 31.1 now (a step 0.51 ms). The desktop's step is no shorter
than the page's: not looked into.

### The fixes

| | what | where it runs | the same? |
|---|---|---|---|
| 1 | The picture's constant buffers are bound with dynamic offsets: one bind group for a set of sizes, kept, where every draw made its own (`kgl_wgpu.rs`) | every wgpu build (the page, Linux, macOS) | the same draws with the same bytes; kgl's call log, which the proofs compare, is recorded above it |
| 2 | A collision space's members are walked once, where each was counted to from the list's head again (`rustyac-ode` `BroadPhase::members`) | everywhere | same bits (the same pairs in the same order) |
| 3 | A remote car's camber, steer, spin and rotation matrices are kept while their angle has the same bits, and the matrix the game never reads is not made (`net_car.rs` `StepMemo`) | everywhere | same bits (unit test `a_kept_matrix_is_the_matrix_made_again`; the net proofs) |
| 4 | An event stopped for 5 s is not stopped again and gets no 3D attributes until it starts (the newest are set right before); the listener's attributes are remembered, not asked (`AudioEngine::skip_stopped`) | the browser's live drive | nothing heard changes: `tools/web_checks/w8/live_page_check.py` on two tapes, below (`docs/platform_differences.md`) |
| 5 | A remote car more than 150 m from the player casts its five ground rays only in a frame's last three physics steps (`NetSession::coarse_far`) | the browser's live drive | the body's turn and place along the road the same bits, its height and wheels within 0.1 mm where a frame draws them (unit test; `docs/platform_differences.md`) |

The sound's proof, as Part 4's: a page's sound tape heard on the desktop as the game and with
`--audio-live-page`, the two FMOD call logs compared. The checker now also lets a stopped event's 3D
attributes be left out, demands the newest of them before the event's next start, and checks that every
answer FMOD gave the game about 3D attributes is what was last set (the live drive answers those itself).

```
Part 4's tape (28 places, 12 s):
game 1063952 lines, live 232283; left out: 446846 question, 72601 stop of a stopped event, 306604 volume it has, 5618 3D attributes of a stopped event
IDENTICAL apart from calls that change nothing
the highway (48 places, 40 traffic cars, 12 s; re/scratch/taskW8/p6/tape40.sh):
game 1279040 lines, live 245520; left out: 541049 question, 96950 stop of a stopped event, 392746 volume it has, 2775 3D attributes of a stopped event
IDENTICAL apart from calls that change nothing
```

(FMOD 1.08's offline writer crashed at the end of 5 of 9 such desktop runs, game and live alike: the
known fault of `docs/port/leftovers.md`. A crashed run is run again.)

### Frames a second, before and after

40 traffic cars, 90 s a run, each under the quiet lock, the two sites in turns (before, after, before,
after, before, after):

| site | fps runs 1 / 2 / 3 | mean | work ms (physics, draw, sound, submit) | steps a second | cars within 100 m / 300 m |
|---|---|---|---|---|---|
| before | 19.2 / 20.0 / 16.5 | **18.6** | 57.8 (16.9, 14.0, 16.0, 10.8) | 331 | 3.7 / 13.1 |
| after | 36.8 / 33.1 / 29.4 | **33.1** | 31.1 (5.1, 13.0, 8.7, 4.3) | 333 | 4.0 / 14.1 |

No kick, no lost connection, all 40 seen in every run. **The target (40 traffic cars at 30) is met on the
mean and in two runs of three**; the third round ran on a warmer laptop (before fell to 16.5 in it too).
An earlier series with fixes 1 to 4 only gave 28.5 / 25.9 / 18.1 against 18.9 / 17.3 / 17.5. With 20
traffic cars and a desktop player on the server the page drew 36.4 (the overbooking run below, not a
measured series).

**What still costs at 40 cars:** the draw (13.0 ms, about 10 of it the track and the player's car), the
sound (8.7: FMOD's own update, and the parameters and volumes every event still gets every frame), the
physics (5.1), the submit (4.3). Ideas noted in `docs/enhanced/speed_ideas.md`: the collision pass's
bit test before the walk, the software `fma` behind sines on wasm, a stopped event's parameters.

**A setting for how many traffic cars are drawn with their models** (asked for if the target stayed
short; not built): a car's model now costs about 0.1 ms a frame to draw and 0.03 to submit. Drawing the
nearest 20 of 40 would give back about 2.5 ms (33 to about 36 frames a second), the nearest 10 about 4.
The cars not drawn would still cost their physics and sound, which is most of what is left.

### The drop while loading

- **What the game does** (acs.exe): `Sim::Sim` (0x140192070) makes `PhysicsAvatar` (0x140120930, at
  0x140192935) with its thread not started; `RaceManager::loadSessions` (0x14013ecb0, at 0x140192dfd)
  runs `initOnline` (0x14013d160), which makes `ACClient` (0x14003a2c0: the handshake, the car list) and
  loads every car; only near its end does it call `PhysicsAvatar::startPhysics` (0x1401223a0, at
  0x140195213 -> `PhysicsDriveThread::start` 0x140123480). The server's pings are answered inside
  `UDPSocket::receive` (0x14025d400), called from `ACClient::onPhysicsStep` (0x14004f1d0) and nowhere
  else, right after `sendCarPosition` (0x140052230). So **while it loads the game sends no position and
  answers no ping**; once loaded, its physics thread does both whatever the picture's thread is doing.
- **The traffic server** starts pinging a player at his first position and drops him when 15 s pass
  without an answer (`ACServer.cs`); before the first position only its loading limit of minutes counts.
  **A normal desktop player is not dropped**: his first position comes after the loading.
- **Ours:** the desktop started its physics thread before it loaded the picture. With a window the thread
  kept answering (30 s at 48 places: no drop, before and after). With `--video` the steps follow the
  frames, so after the unpaced steps of the start (which sent positions) nothing answered while 48 cars'
  models loaded: **dropped after 18 s, every time** (`re/scratch/taskW8/p6/item4.sh`).
- **The fix, the game's order:** online with a picture the physics thread takes no step until the
  picture is loaded (`Shared::hold`, `physics_thread.rs`). `--video` at 48 places: 30 s driven, no drop.
  A window's `--duration` now counts from the end of the loading.
- **The page** makes its session and its picture in one call and steps from its first frame, after the
  loading: 40 traffic cars at 48 places joined in every run of this part and of Part 5 without a drop.
  A tab frozen for more than 15 s (in the background) is dropped like any player who stops answering.

### Two lanes each way

`make_lanes.py --lanes 2 --two-way`, `TwoWayTraffic: true`, `LaneWidthMeters: 3`, the overrides' key 4,
40 traffic cars; 302 s on the desktop driving by itself (`re/scratch/taskW8/p6/run/twoway2`):

| | two lanes each way |
|---|---|
| from the lane's centre line | 99 % within 0.00 m, largest 0.01 m |
| surface under the cars | `ROAD` only |
| against its lane's direction | 0 states |
| lane changes | 0 (450 respawns) |
| speed by lane (median) | the player's way 88 and 90 km/h; the oncoming outer lane 82, the oncoming inner lane 28 (a jam, below) |
| traffic cars within 100 m of the player | **15.8** (4 to 24) |
| within 300 m | **30.6** (15 to 38) |
| kick | none |

- **The spawn on another car: once in 450 spawns.** At 222 s two cars were put down 0.93 m apart in one
  lane, 435 m from the player (Part 5's one lane each way: twice, 400 and 460 m away). Too far to see.
- **Three more pairs under 2.5 m were not spawns:** 12 to 17 m from the player, in the oncoming inner
  lane, a car the player had hit standing and the next traffic car driving through it (0.01 to 0.34 m).
  The server's cars do not see a stopped one in time.
- **The driver, not the lanes, made the jam:** Kunos' racing line runs in the oncoming inner lane for 70 %
  of the lap, so the car that drives by itself met traffic head on: 103 collisions in 302 s, 12,883
  standing states in that lane. A player who keeps to his side meets none of it; this was not driven.

### Overbooking seen by two players

20 traffic slots, `AiPerPlayerTargetCount: 20`, `MaxAiTargetCount: 40`, the five lanes; the desktop
drove 602 s by itself with a session tape, the page joined 244 s in and drove 390 s, the two 219 to
2295 m apart (median 1360). The server's log: "No. players: 2 - Target AI count: 40 - Overbooking: 2".

| | the desktop alone (60 to 244 s) | with the page far away |
|---|---|---|
| traffic cars within 300 m of the desktop | 15.3 (6 to 20) | 14.6 (8 to 20) |
| a slot's car jumping (taken away and put down, or the slot showing its other car) | 28 a minute | 35 a minute |

Over the whole drive, seen from the desktop: **a car appears no nearer than 90 m** (ahead) and 94 m
(behind), 20 times within 120 m in ten minutes (11 ahead, 9 behind); **a car vanishes no nearer than
151 m, always behind** (ahead never under 227 m). Those are the server's own limits
(`SpawnSafetyDistanceToPlayerMeters: 90`, the kept window's rear edge 150 m), and Part 5's one-player
drive without overbooking has the same (91 m and 153 m). **So overbooking adds no pop a player could not
already see**: a car put down 90 m ahead on a straight is in sight with or without it, and none vanishes
in front of him. The page drew 36.4 frames a second, kept 15.6 traffic cars within 300 m, no kick.
Raising `SpawnSafetyDistanceToPlayerMeters` (and `MinSpawnDistancePoints`, 70 points = 108 m) would move
the appearing further out; not changed here.

## 12. Part 7: the page never laggy

The live highway (`server/highway/cfg`: five lanes, 48 places) with 0 to 40 traffic cars a player, on this
PC, the server unchanged; the page in Full mode, medium, sound on, driving by itself, 90 s a run, every run
under the quiet lock, the sites and counts in turns. Runners and logs: `re/scratch/taskW8/p7/` (`page.sh`,
`series.sh`, `table.py`, `chain.sh`, `chain3.sh`, `chain4.sh`, `tape.sh`, `out/`). No kick and no lost
connection in any of the 35 runs.

### The table as it stood

Before any change of this part (the site of 9578d20d), three runs a count, the counts in turns:

```
traffic   fps runs             mean   work ms   physics  draw  sound  submit   cars within
cars                                  a frame                                  100 m / 300 m
   0      57.8 / 59.7 / 59.8   59.1     9.3       1.0     4.9    1.3    2.1     0   /  0
  10      52.4 / 52.1 / 54.5   53.0    17.5       1.9     8.3    3.9    3.3     2.9 /  6.7
  20      43.8 / 44.2 / 46.2   44.7    22.2       2.8     9.9    5.5    4.0     3.8 / 10.5
  30      36.2 / 38.3 / 40.0   38.2    26.6       4.0    11.4    7.1    4.1     3.6 / 11.7
  40      30.2 / 33.0 / 34.2   32.5    31.7       5.3    13.1    8.6    4.6     4.5 / 13.8
```

- **The floor is the display's 60 a second**: with no traffic a frame's work is 9.3 ms, and the page waits
  for the screen. Nothing here can beat that line.
- **The first ten cars cost 0.8 ms a frame each, every ten after them 0.5 ms each.** The first ten are the
  ones round the player: drawn close, in the shadow maps, heard. Of a car's half millisecond further out,
  0.2 is draw calls, 0.2 sound, 0.1 physics.
- 333 physics steps a second were held in every run.

### The two fixes nobody can tell

| | what | where it runs | the same? |
|---|---|---|---|
| 1 | A sound event stopped for 5 s keeps the newest value of each of its parameters and gets them right before it starts, as its 3D attributes since Part 6 (`AudioEngine::skip_stopped`, `engine.rs`) | the browser's live drive | nothing heard changes: the call logs, below (`docs/platform_differences.md`) |
| 2 | The collision pass does not walk the static world for a shape whose category and collide bits can meet none of its meshes: a remote car's mesh (category 8, mask 4) against the track (masks 0x14). Since Task R6 the skip is per static sub-space and for any shape; the static space's own members (97 sub-spaces on this track) are walked as in the game, their boxes first (`BroadPhase::collide2`, `geom.rs`) | everywhere | same bits: the same pairs of shapes in the same order (unit test `a_skipped_static_sub_space_changes_no_pair_and_no_count`; the physics, net and replay proofs). The count of pairs with a space in them (`broadTestCount`) is the game's (Part 7 left it wrong, Task R6 put it right) |

40 traffic cars, every car shown, the two sites in turns:

```
site      fps runs             mean   work ms   physics  draw  sound  submit
before    30.2 / 33.0 / 34.2   32.5    31.7       5.3    13.1    8.6    4.6
after     33.2 / 37.3 / 37.9   36.1    28.2       4.1    12.7    7.1    4.3
```

From the CPU profiles: `setParameterValue` 16.1 ms of every second (Part 6) to 3.8; the collision pass 61.9
(Part 6, 26.8 of it the counting Part 6 took out) to 16.9.

**All 40 at 40 frames a second is not reached: 36.1.** What a frame of 31.9 ms still holds, from the
profile at 40 cars (`out/prof_40/page.cpuprofile`, 31.4 frames a second with the profiler on):

```
                                        ms a frame
PICTURE (draw calls)                      14.9
  main pass                                6.5
  shadow maps                              3.8
  every car's frame update                 1.7   (CarAvatar::update, 40 cars, 13 of them within 300 m)
  reflection cube                          0.9
SOUND (FMOD calls)                         6.2
  FMOD's own update                        2.9
  3D attributes of playing events          1.2
  volumes                                  0.5
  parameters                               0.1
PHYSICS                                    4.4
  remote cars' step                        2.2   (ground rays 1.5)
  collision pass                           0.5
  the player's car                         0.5
  world step                               0.4
SUBMIT                                     4.4
```

Half of the picture's time is the track with no car on it (4.9 ms of draw calls at 0 cars). None of what
is left is a cheap same-bits fix of a millisecond; the candidates are in `docs/enhanced/speed_ideas.md`
(a car's frame update only when a view draws it, the far cars' rays every second frame, the sound in a
worker).

### The frame budget

- **The rule** (`crates/rustyac-web/src/budget.rs`, the live drive only): the page keeps the mean of a
  frame's work over about half a second. Over 33 ms, once a second an eighth of the other cars shown lose
  full work, the farthest first, **never one within 150 m of the player**; under 31 ms one comes back a
  second. Nothing changes in a drive's first 5 s (the shaders are still compiled), and one hitch counts as
  one frame.
- **A car without full work** is left out the way the game leaves out a car that is not there
  (`NetCarStateProvider::absent`): a ghost in the physics, not stepped, not drawn, not heard. Its states
  are still taken, so it is back within a physics step: within 15 cm at once and within 2 cm half a second
  later (the game's own easing after a jump; unit test). The page's driver list, lap times and chat hold
  every car. The page says nothing false: such a car is past the page's draw distance.
- **The setting:** the graphics panel's "Traffic cars shown": Auto (the default), 10, 20, All; kept in the
  browser like the render scale, counted at once (`?graphics=...,TRAFFIC=auto|10|20|all`,
  `Game::set_cars_shown`). A count shows the nearest that many, and every car within 150 m whatever the
  count.
- **It counts every other car, a player's too:** without CSP the page cannot tell a traffic car from a
  player's. On a race server a slow machine in Auto stops drawing players more than 150 m away.
- A proof run (a tape, a counted run) shows every car. Browser only: `docs/platform_differences.md`.

**The two runs** (Chrome's CPU throttle from the drive's start, `check.mjs --cpu-throttle`; 40 traffic
cars; "shown" is the mean count of cars with full work, of about 33 that are there at a time):

```
throttle  setting     fps runs             mean  work ms  shown
none      all         33.2 / 37.3 / 37.9   36.1     28.2   33.3
none      auto        40.1 / 40.4          40.3     24.9   27.7
1.25      all         22.5 / 24.0          23.2     43.4   32.8
1.25      auto        30.5 / 31.4          30.9     31.9   13.5
1.5       all         18.4                 18.4     59.3   32.3
1.5       auto        24.8                 24.8     41.5    9.9
2         all         7.3                   7.3    134.5   32.0
2         auto        20.4                 20.4     51.3    7.9
4         all         6.3                   6.3    155.9   32.1
4         auto        8.3                   8.3    121.3    6.3
4         no traffic  3.7                   3.7    268.5      -
```

(The rows at 1.5, 2 and 4 are from the build before the budget's last change, one hitch counting as one
frame; with every car shown the builds are the same.)

- **At a throttle of 1.25, `auto` holds 30 and `all` does not: 30.9 against 23.2**, with 13.5 cars shown.
- **At four times it does not hold, and cannot:** with the throttle at 4 the road with no traffic on it
  drew 3.7 frames a second, so no count of cars reaches 30. Chrome's throttle is not "a PC that many times
  slower" for this page: at 1.5 a frame's work doubles, at 2 it is 4.6 times, at 4 the page no longer
  keeps real time (121 to 267 physics steps a second, not 333) and the numbers scatter.
- **Where `auto` stops helping:** at 1.5 and above it is already down to the cars within 150 m (8 to 10 on
  this road) and the track, and those alone take more than 33 ms. It still gives 24.8 for 18.4 and 20.4
  for 7.3.
- **On this PC** `auto` draws 40.3 frames a second and shows 27.7 of the 33 cars: where the road is
  fullest a frame passes 33 ms for a moment, the farthest few go, and they come back one a second.
  `All` shows every car at 36.1.
- A limit of 30 ms with cars back under 25 was tried first: 41.6 frames a second, 24.5 shown. Cars that
  had room stayed away, so the limits are 33 and 31.

**What a player on a slow machine sees:** the road near him as full as on a fast one, every car within
150 m there, driving, heard, solid. Further up the road fewer cars, or none; one that comes within 150 m
appears there (the server itself puts cars down 90 m ahead, Part 6). The frame rate stays near 30 as long
as his machine can draw the road and the nearest cars at 30; below that the budget has nothing left to
give, and the graphics preset (Low) and the render scale are his settings.

### What is heard

Part 6's sound tape of the highway (48 places, 40 traffic cars, 12 s, 165 frames) heard on the desktop as
the game and with `--audio-live-page`, the two FMOD call logs compared by
`tools/web_checks/w8/live_page_check.py` (`re/scratch/taskW8/p7/tape.sh`). The checker now also lets a
stopped event's parameters be left out and demands the newest value of each before the event's next start.

FMOD 1.08's offline writer crashed near the end of **every** such run on 2026-12-19 (23 of 23: the game
side in its frame 164, the live side in frame 156 or 165, and the main checkout's exe without this part's
change 3 of 3 in frame 164; Part 6 had 5 of 9; the known fault of `docs/port/leftovers.md`). So the two logs
end in different frames, and the checker takes a number of frames to compare:

```
the first 155 frames of each log
game 1195899 lines, live 220112; left out: 508244 question, 91299 stop of a stopped event, 370662 volume it has, 1956 3D attributes of a stopped event, 3626 parameter of a stopped event
IDENTICAL apart from calls that change nothing
```

An earlier pair, the live log whole and the game's cut in frame 164: every line of the game's log accounted
for to its last, 4952 parameters left out. The broad phase's fix is shared code: the physics, fresh, net,
replays and dumps areas of the closing run are its proof.

### Item 0 (Q5's open ends)

- **`core ks_ferrari_f2004 2` (csp) ERROR beside other lanes:** `csp.sh` gave every oracle run
  `timeout 300` on the clock. The case takes 105 s alone; beside six lanes and the builds it got a third
  of a core and was ended at 304 s in all three runs that hold its time (the main window's and Q5's two).
  Now a run is ended by its own CPU time (1200 s), by 300 s without any CPU time (a hang: the old limit
  for a run that does nothing), or by 1800 s of the clock (`tools/proofs/csp_limited.sh`, which checks
  itself when run alone). No retry. A first limit of 300 s of CPU time was too tight: in the closing run
  `generic ports` used more than that beside six lanes (74 s alone) and was ended; with the limits above
  the case and `core ks_ferrari_f2004 2` (137 s beside the lanes) are IDENTICAL.
- **`join tyre step` DIFFERENT in the closing run**, by chance, as Part 6 saw once: the check of the
  builders' first step allows the two unported tables at o+0x778 and asked for the first differing byte
  to be +0x778 itself. The two are pointers; where the game's pointer has the port's low byte (once in
  sixteen runs) the first differing byte is +0x779. The check now takes it anywhere in the tables' 16
  bytes (`csp.sh`).
- **`areas_test.sh`'s one WRONG:** the check that a file changed only by `mod` lines asks for no area
  compared history with the tree, and `csp.rs` has changed since. `areas.sh` takes `PROOF_UNTIL=<commit>`
  for that check; the test pins it (15454e0a to e8b9477a). Zero WRONG.
- **`web/build.py`:** wasm-bindgen's and wasm-opt's two files are kept beside the wasm they were made
  from (`target/wasm32-unknown-unknown/release/pkg_kept`, the key: the wasm's SHA-256 and the tools'
  versions) and copied when the same wasm comes again: a rerun 337 s to 2 s, the files the same bytes.
- **The closing run:** `bash tools/proofs/run_all.sh --quick --changed` asked for every area both times
  (the shared record still wanted render, gui, python and shaders for Part 6's renderer change). The first
  run, at 1532005e: 14 areas, 279 cases, 278 IDENTICAL in 39 min; the one DIFFERENT was the join case
  below, and `generic ports` was an ERROR of the first CPU limit until it ran again alone. The second run,
  at 8346313a with the two script fixes: **279 of 279 IDENTICAL, 0 errors, 31 min** (41 with the wait for
  the lock), recorded. **It is the first real run with the page cases brought back:** the browser area ran
  its 15 page cases, the traffic server's among them (23 cases; 24 min 10 s in the first run, 17 min 51 s
  in the second).

### Not proven (Part 7)

- The budget on a real slow machine, a real 60 Hz screen, a phone: only Chrome's CPU throttle on this PC.
- The budget on a race server with players (it counts their cars too): not driven.
- A car coming back into full work was not looked at in a picture, only in the unit test's numbers.
- (Closed by Task R6, 2026-12-21: the panel's row, by real key presses in the open panel during one drive with
  40 traffic cars. 10 showed 10 cars, 20 showed 20, All 40, Auto 14 to 17; no car within 150 m was left out,
  the choice was kept in the browser and counted at once. 3 to 5 cars were within 150 m at 10, 9 to 14 later.)
- 40 cars at 40 frames a second with every car shown: 36.1. (Task R6, 2026-12-21, the same PC on a slower
  evening, two runs each in turns: Part 7's page 28.4 / 29.1, v1.2.0's 28.2 / 26.8; the physics 513 us a step
  before, 546 with the game's count of pairs back. A first version of that count cost 90 us a step.)
