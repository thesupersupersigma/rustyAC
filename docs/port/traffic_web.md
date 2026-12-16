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
- **How many traffic cars:** on this PC Full mode gives about 30 frames a second with 10 traffic cars and
  25 with 20 (three runs each, Part 3). What slows it is AC's own car sound: the page plays a car's sound
  for every place in the server's list, used or not, on the browser's one thread. With the sound off, 20
  traffic cars run at 46. The server stays at **10 round each player, 20 at most**; its 28 places gave 24
  frames a second on Black Cat County. Fewer places would be faster, for fewer players.
- **"Out of order" was the server:** the desktop's count of the browser car's updates "out of order"
  counts updates the server never passed on. Kunos' server passes on every one (100 % of the browser's);
  the traffic server passes on only the newest each 55 ms, and only 4 a second for a player more than
  500 m away, so even desktop to desktop it gets 91 %. The game draws the car fine from what arrives.
- **Black Cat County in the browser:** 5 minutes with traffic, no kick, all ten traffic cars drawn and
  driving, their name tags right.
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
- Frame rates on any other PC. On this one the spread between rounds (28 to 45 fps at 4 slots) is bigger
  than some differences between cells; the Debug view was not measured again in Part 3.
- The sound's cost per empty slot is read from the fit and the Black Cat County run (21.3 ms for 28 slots,
  11 of them driving), not measured slot by slot.
- The page on Black Cat County: one run of 5 minutes, one player.
- The skipped ids (section 3) were measured on the Windows build of the traffic server on this PC; on
  Linux in Docker its 55 ms sleep may jitter less, and the share in order may differ.
