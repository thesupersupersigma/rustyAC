# AssettoServer: what rustyAC needs to join it (with AI traffic)

Task NH (research only: no code, no builds, no servers run, no network). Goal: rustyAC with CSP on,
playing on **our own, unmodified** AssettoServer with AI traffic, No Hesi style. No Hesi's own servers
and their anti-cheat are a later step.

* **Source read:** `ignored/AssettoServer/` (a clone of `compujuckel/AssettoServer`), `git describe --tags`
  = **`v0.0.55-pre49`** (commit `563a17f`, 2026-11-14). Older stable compared: **`v0.0.54`** (`51737e2`,
  2023-12-21); 319 commits lie between the two. All paths below are relative to `ignored/AssettoServer/`
  unless they start with `docs/` or `crates/`. Line numbers are pre49's.
* **Client side cross-checked with** `docs/csp/online.md` (CSP build 4184). rustyAC targets build 4305
  (`docs/csp/version.md`), above every CSP version gate in this server (the highest is 0.2.8 = 3424,
  `AssettoServer/Utils/CSPVersion.cs:8-12`).
* Tags used below: `[src]` read in the server's source; `[interp]` inferred, needs a capture to confirm.

## Summary in plain English

AssettoServer speaks Kunos' protocol 202 and adds a small CSP layer on top. Almost everything in that
layer is switched by `extra_cfg.yml`. **pre49's defaults switch most of it on**, though: Steam auth, CSP
client messages, WeatherFX and custom car updates, with a minimum CSP version of 0.2.0. v0.0.54's
defaults had all of these off. **AI traffic uses no new wire format.** Traffic cars are ordinary
entry-list slots driven by the server, and their positions go out in the ordinary `'H'` (0x48) batched
car-update datagram, which `crates/rustyac-net` already parses. CSP is "needed for traffic" for three
reasons:

1. The server **requires** it in the handshake by default (`CLIENT_MESSAGES` and `WEATHERFX_V1` are
   mandatory features, plus the minimum-version trick in the track name).
2. A few traffic niceties travel only as CSP messages: hiding AI nametags and minimap dots, AI colour
   changes, and turning collisions off for a slot.
3. The server's Lua script (an info/admin window, the reset-car key, collision toggles) runs only in
   CSP's Lua host.

A **fork is not needed**. Every CSP requirement can be switched off in config, and the server already
has debug switches that dump what it sends. That gives a clear order of work. First join a local server
with the CSP extras switched off, which needs nearly nothing new. Then switch the extras back on one at
a time until rustyAC joins the **default** config like real CSP does.

## 1. The handshake

**The client's request (TCP `0x3D`).** `AssettoServer.Shared/Network/Packets/Incoming/HandshakeRequest.cs:17-42` `[src]`:
AC's fields (`u16` protocol, Steam ID as a UTF-8 string, name as UTF-32, team, nation, requested car,
password), then **two CSP tail fields**, each read only if more than 2 bytes remain:

* `Features`: a UTF-8 string with a **u16 length** (`ReadUTF8String(true)`). It is a comma-separated
  list. **Its last element is the client's CSP build number**, parsed with `int.TryParse`
  (`AssettoServer/Network/Tcp/ACTcpClient.cs:393-402`, `:433-437`). This answers `online.md` open
  question 5: **CSP does send its version, in this field.** Which features CSP 4305 lists is not in the
  server's source. It needs a capture.
* `SessionTicket`: `i16` length, then that many bytes. It is accepted only if the length equals exactly
  the rest of the packet (`HandshakeRequest.cs:32-40`).

The requested car may carry `:<slot index>` (`AssettoServer/Server/EntryCarManager.cs:221-237`; feature
`SLOT_INDEX`, added after v0.0.54).

**The checks, in order** (`ACTcpClient.cs:404-424`) `[src]`:

1. Protocol must be `0x3D` with version **202**, else `UnsupportedProtocol` (0x42).
2. A Steam ID of 0 is refused unless `EnableACProSupport` is on.
3. Blacklist, password, session open, non-empty name.
4. **"Missing CSP features. Please update CSP and/or Content Manager."** This is `AuthFailed` (0x6F),
   sent when a feature marked mandatory is missing from the client's list
   (`AssettoServer/Server/CSPFeatureManager.cs:14-25`). Mandatory features in pre49:
   * `CLIENT_MESSAGES`, when `EnableClientMessages` is on (`AssettoServer/Server/ACServer.cs:61-70`);
   * `WEATHERFX_V1`, when `EnableWeatherFx` is on
     (`AssettoServer/Server/Weather/Implementation/WeatherFxV1Implementation.cs:15`);
   * `STEAM_TICKET`, **mandatory** whenever `UseSteamAuth` is on (`AssettoServer/Server/Steam/SteamService.cs:27-31`).

   Non-mandatory features that are only advertised: `SPECTATING_AWARE`, `LOWER_CLIENTS_SENDING_RATE`,
   `EMOJI`, `SLOT_INDEX` (`ACServer.cs:56-59`), `CLIENT_UDP_MESSAGES` (`:72-80`), `CUSTOM_UPDATE`
   (`:82-85`), and `FREQUENT_TRACK_CHANGES` from a plugin
   (`Plugins/VotingPresetPlugin/VotingPresetPlugin.cs:67`).
5. Open-slot filters (`ShouldAcceptConnectionAsync`). With `UseSteamAuth` on, `SteamSlotFilter` runs
   (`AssettoServer/Startup.cs:131-138`, `AssettoServer/Server/OpenSlotFilters/SteamSlotFilter.cs:20`).
   It calls Steam's `BeginAuthSession(ticket, steamId)` and waits up to 10 s for Steam's answer. A
   missing ticket gives "Missing session ticket". Family-sharing owners are blacklist-checked, and
   `ValidateDlcOwnership` app IDs are checked too (`SteamService.cs:68-157`). The check needs the
   server's own connection to Steam, so it **cannot work offline**. For our local tests,
   `UseSteamAuth: false`.
6. A free slot. Then `HandshakeResponse` (0x3E) goes out with the checksum file list (`ACTcpClient.cs:448-501`).

**`CUSTOM_UPDATE` per client** is on only when the server enables it **and** the client lists it
(`ACTcpClient.cs:431`).

**The minimum CSP version is enforced by the client, through the track name.**
`AssettoServer/Server/Configuration/ACServerConfiguration.cs:78-97` merges `extra_cfg`'s
`MinimumCSPVersion` with the one encoded in `server_cfg`'s track. It **rewrites the track name** to
`csp/<build>/../<track>`, or `csp/<build>/../<flag letter>/../<track>`
(`AssettoServer/Server/Configuration/CSPTrackOptions.cs:12-63`; flag letter = 'A' + bits
`CustomCarPhysics=1`, `CustomTrackPhysics=2`, `HidePitCrew=4`). The handshake reply carries that name.
Vanilla AC then fails to find the track. CSP parses the prefix, compares the build, and loads `<track>`
`[interp]`: the client parser is not in `online.md`, and the CSP global `0x18268cd08` ("required build",
`online.md` 1.2 item 4 and open question 8) is very likely what this sets. The default
`MinimumCSPVersion` is **2651 (0.2.0)** in pre49 (`AssettoServer/Server/Configuration/Extra/ACExtraConfiguration.cs:16`).
v0.0.54 had no extra_cfg key; the minimum existed only if the track name already carried it.

**The server's welcome to CSP (TCP `0xAB 0x03`, after the first update).** It is sent when client
messages are on (`ACTcpClient.cs:897-904`; `AssettoServer.Shared/Network/Packets/Outgoing/CSPHandshakeIn.cs:10-18`):
`AB 03 FF` + `u16 0` (HandshakeIn) + `u32 MinVersion` + `bool RequiresWeatherFx`. CSP answers with
**HandshakeOut** (type 1): `u32 version, bool weatherFxActive, u8 inputMethod, bool rainFxActive,
u8 pad, u64 uniqueKey` (`AssettoServer.Shared/Network/Packets/Incoming/CSPHandshakeOut.cs:13-21`). The
server **only logs it** (`AssettoServer/Network/CSPClientMessageHandler.cs:174-181`; it keeps
`InputMethod`). The "HWID" is a hardware ID that our client must make up or derive. It is not
checked here.

**Checksums.** The handshake reply lists files to hash. The client answers with TCP `0x44` carrying
MD5s, one per listed file in order, then **one more for the car** (`ACTcpClient.cs:638-669`). The list
is built in `AssettoServer/Server/ChecksumManager.cs`: `system/data/surfaces.ini`, the track's
`data/surfaces.ini` and `models*.ini` (per layout), and every `surfaces.ini` / `*.kn5` in the track
root (`:68-90`, `:175-192`). Car checksums are of `data.acd`, plus `collider.kn5` with
`EnableAlternativeCarChecksums` (`:104-128`). Paths in the list use the **virtual**
`content/tracks/csp/<build>/../<track>` name (`:72-87`).

**CSP surfaces quirk.** When a minimum CSP version is set, the server hashes the track's `surfaces.ini`
with the first `SUR` of `SURFACE_0` replaced by `CSP`, giving `CSPFACE_0` (`ChecksumManager.cs:135-149`,
`surfaceFix`). So a CSP client must hash that modified text. CSP very likely renames the section in
memory so vanilla AC finds no surfaces `[interp]`. rustyAC has to reproduce it byte for byte. This
check was added after v0.0.54.

**Timing.** The checksum must arrive before the server answers the first `0x46` (UDP car update):
`AssettoServer/Network/Udp/ACUdpServer.cs:140-148`. A client is kicked after
`PlayerChecksumTimeoutSeconds` = 40 s (`ACTcpClient.cs:914-925`), after `PlayerLoadingTimeoutMinutes`
= 10 min without spawning (`:503-510`), and after 15 s without a ping answer (`ACServer.cs:173-182`).

## 2. CSP's extra messages

All of them use the `0xAB` envelope (`AssettoServer.Shared/Network/Packets/Protocol.cs:48`, `:88-102`) `[src]`.

| Transport | Id | Name | Layout | Direction | Needed |
|---|---|---|---|---|---|
| TCP | `AB 00` | SpectateCar | `u8 session id` (`Incoming/SpectateCar.cs`; handler `ACTcpClient.cs:625-636`) | C to S | feature |
| TCP | `AB 02` | CarVisibilityUpdate | `u8 session id, u8 0 = visible / 1 = invisible` (`Outgoing/CSPCarVisibilityUpdate.cs:14-20`) | S to C | traffic nicety (`HideAiCars`, default **on**) |
| TCP | `AB 03` | ClientMessage | `u8 session id` (255 = server), `u16 type`, then type-specific bytes (`Shared/CSPClientMessage.cs:15-26`) | both | yes: carries HandshakeIn |
| TCP | `AB 04` | SystemMessage | enum only, not sent in core | | no |
| TCP | `AB 05` | KickBanMessage | `string` (UTF-8, 4-byte length) (`Outgoing/CSPKickBanMessageOverride.cs:8-13`) | S to C | nicety (kick reason) |
| UDP | `AB 01` | WeatherUpdate | `u64 unix time, u8 type, u8 upcoming type, u16 transition, 10 x f16` (ambient, road, grip, wind dir, wind speed, humidity, pressure, rain intensity, wetness, water) (`Outgoing/CSPWeatherUpdate.cs:20-38`) | S to C | yes, if WeatherFX is on |
| UDP | `AB 03` | CustomUpdate | `u8 count`, then per car the layout of `CSPPositionUpdate.CustomUpdateFormat` (`Outgoing/CSPPositionUpdate.cs:5-42`) | S to C | only if the client lists `CUSTOM_UPDATE` |
| UDP | `AB 05` | ClientMessage | as TCP `AB 03` | both | feature |

Client-message types (`u16`, `Shared/CSPClientMessage.cs:35-59`): HandshakeIn 0, HandshakeOut 1,
Signature In/Out/VerificationIn/Out 2-5, ConditionsV1/V2 1000/1001, ChatSharedSetup 2000,
TrackSharedTrigger(Allow) 10000/10001, DriverNameChange 14000, **CarColorChange 15000** (RGBA bytes,
`Shared/CSPCarColorUpdate.cs:15-21`), CarTyreState 15001, CarPartsState 15002, NewModeChase*
30000/30001, AdminPenalty 50000 (`Shared/CSPAdminPenalty.cs`), **LuaMessage 60000-60003**.

* Lua messages (`CSPClientMessageHandler.cs:120-172`): `[f16 range if ranged][u8 target if targeted]
  u32 event key, payload`. The server handles the keys it knows and forwards the rest: to everyone, to
  the target, or to cars within range (UDP).
* **Event key** (`AssettoServer/Network/ClientMessages/OnlineEventGenerator.cs:38-53`): an early XXH3 (xxHash
  0.7.0's, not the final XXH3-64: §NH-3.3) of `"server_script"` + the layout text with all whitespace removed, folded as
  `(u32)h ^ (u32)(h >> 32)`. The layout text follows CSP's `ac_struct_item.lua` field reordering
  (`:55-...`). The same rule tells us how CSP keys every `ac.OnlineEvent` `[src]`.
* Unknown types are rebroadcast (`CSPClientMessageHandler.cs:94-116`). The server never answers or
  asserts on them.
* When `EnableClientMessages` is **off**, client messages go as chat (`0x47`) with text
  `\t\t\t\t$CSP0:<base64 without padding>` (`Outgoing/CSPClientMessageOutgoing.cs:30-37`). This matches
  `online.md` 1.1 channel 4.

**Welcome text (`0x51`) payload.** `AssettoServer.Shared/Utils/CSPServerExtraOptionsParser.cs:10-67` `[src]`:
the visible message, then **32 tabs** + `$CSP0:` + base64 (padding cut) of the **zlib-compressed**
UTF-8 INI. This answers `online.md` open question 1. The server always adds `[EXTRA_TWEAKS]
MIN_TIME_BETWEEN_COLLISIONS = 2`, plus `[EXTRA_DATA] CUSTOM_UPDATE_FORMAT = '...'` when custom updates
are on, and `[EXTRA_TWEAKS] VERIFY_STEAM_API_INTEGRITY = 1` when **Steam auth is off**
(`AssettoServer/Server/Configuration/CSPServerExtraOptions.cs:30-43`). The script entries come next (§4).

**What is needed only to stay connected:** answering pings, sending the checksum `0x44` in time, and
sending `0x46` updates. Nothing CSP-specific is needed after the handshake. HandshakeOut is not
required: the server never times out waiting for it. Unknown `0xAB` frames only have to be skipped.
Everything else in the table is for features.

**Server feature discovery.** `/api/details` returns `Features = cspFeatureManager.Features.Keys`
(`AssettoServer/Network/Http/HttpController.cs:96-150`, `:146`), which matches `online.md` 1.2 item 2.

## 3. AI traffic

* AI cars are **ordinary entry-list slots** with an AI mode (`AssettoServer/Server/EntryCar.cs:122`;
  `EnableAi`, default off). They join through the usual `CarConnected` (0x5A) with the AI's name and
  leave through `CarDisconnected` (`AssettoServer/Server/EntryCarAi.cs:301-337`). A player taking a slot
  despawns its AI (`ACTcpClient.cs:439-440`).
* **Positions:** every server tick, each AI slot produces a normal `PositionUpdateOut` for each player
  (`ACServer.cs:185-205`). AI updates are always batched. Clients without `CUSTOM_UPDATE` get the plain
  `'H'` / 0x48 mega packet (`u32 time, u16 ping, u8 n, n x state`,
  `Outgoing/BatchedPositionUpdate.cs:16-25`), in chunks of 20 (`ACServer.cs:209-230`). **No new message
  is needed to see traffic.**
* **One slot, many AI cars ("overbooking").** A slot holds several AI states. Each player is sent the
  state closest to them (`EntryCarAi.cs:166` `GetBestStateForPlayer`; `EntryCar.cs:240-288`), with a
  **per-viewer** sequence counter (`EntryCar.cs:306-308`). When the chosen state changes, the same slot
  **jumps** elsewhere. If `AiEnableColorChanges` is set, the server sends CarColorChange at that moment
  (`EntryCar.cs:271-285`). For rustyAC's remote-car model (`net_car.rs`, AC's dead reckoning) these jumps
  look like teleports. CSP has its own jump and collision-resume handling (`online.md` 1.5) `[interp]`.
* Cars outside `NetworkBubbleDistance` (500 m) are updated at 4 Hz (`EntryCar.cs:294-304`;
  `ACExtraConfiguration.cs:40-42`).
* **What needs CSP for traffic, and why:**
  1. Nothing in the traffic stream itself. The gates come from §1 defaults (mandatory
     `CLIENT_MESSAGES`, `WEATHERFX_V1`, the `csp/` track name).
  2. `HideAiCars` (default **true**, `AssettoServer/Server/Configuration/Extra/AiParams.cs:63-64`:
     "Hide AI car nametags and make them invisible on the minimap") sends `AB 02` for every AI slot. A
     client that ignores it shows nametags and minimap dots for traffic.
  3. Collisions: `SetCollisions` sends the Lua online event `AS_CollisionUpdate`
     (`EntryCar.cs:336-349`; "broken on CSP < 0.2.8"). It is applied on the client by the **Lua
     script** with `physics.disableCarCollisions` (`AssettoServer/Embedded/Lua/assettoserver.lua:81-89`).
     Pending toggles are re-sent on `AS_LuaReady` (`ACTcpClient.cs:247-258`). Without a Lua host, the
     "no collision" state of a car is not applied.
  4. AI colour changes (optional) need CarColorChange 15000.
  5. Car reset (`EnableCarReset`, default off) needs CSP 0.2.8, client messages and an AI spline
     (`ACServer.cs:88-95`).
* The traffic **car models** must exist on the client like any entry-list car
  (`AutoAssignTrafficCars` picks AI slots by car folder name, `AiParams.cs:10-12`).

## 4. Server Lua scripts

* **How they ship.** `AssettoServer/Server/CSPServerScriptProvider.cs:79-125` adds one INI section per
  script to the welcome payload: `[SCRIPT_<10+n>-<name>]` `SCRIPT = 'http://{ServerIP}:{ServerHTTPPort}/api/scripts/<n>'`,
  plus optional extra keys (e.g. `CHECKSUM`). CSP substitutes the placeholders and downloads over HTTP
  from `GET /api/scripts/{n}` (`HttpController.cs:152-155`, `text/x-lua`). A `DebugScriptUserGroup`
  gets local file names instead (`:41-52`). This is the plain format **as the server writes it**.
  `online.md` 1.3.5 lists CSP's *reader* of these keys as obfuscated and blocked, but we now have the
  format from open-source server code, without decoding CSP.
* **Scripts in pre49:** core `assettoserver.lua` (284 lines, always loaded, `ACServer.cs:87`).
  `ai_debug.lua` (51) is loaded only for AI debugging (`AssettoServer/Server/Ai/AiBehavior.cs:54`).
  Plugins add `fasttravel.lua` (798), `automoderation.lua` (47), `replay.lua` (42),
  `reconnectclient.lua` (43) and `tagmode.lua` (20).
* **What `assettoserver.lua` uses of CSP's Lua API:** `ac.OnlineEvent` + `ac.StructItem.key/string/vec3/boolean/byte`
  (events `AS_ApiKey`, `AS_TeleportCar`, `AS_CollisionUpdate`, `AS_TeleportToPits`, `AS_RequestResetCar`,
  `AS_LuaReady`); `web.get/post`, `JSON.parse`, `stringify`; `ac.getServerIP`, `ac.getServerPortHTTP`,
  `ac.getTrackID`, `ac.log/debug`, `ac.INIConfig.onlineExtras():get`, `ac.ControlButton(...):onPressed`,
  `ac.SpawnSet.Pits`; `physics.setCarPosition`, `setCarVelocity`, `disableCarCollisions`, `teleportCarTo`;
  `car.sessionID`, `sim.isAdmin`; `os.openURL`; and the ImGui subset `ui.registerOnlineExtra`, `tabBar`,
  `tabItem`, `childWindow`, `image` (from a URL), `text*`, `pushFont`, `treeNode`, `checkbox`, `beginCombo`,
  `selectable`, `inputText`, `button`, `addIcon`, `toast`, `setTooltip`, `pushStyleColor` (lines 20-284).
  The last line, `luaReadyEvent({})`, tells the server that the scripts loaded. The server then sends
  `AS_ApiKey` (used for the admin config HTTP API) and the collision states.
* **Is the Lua host needed early?** Not to connect or stay connected: nothing kicks a client that never
  sends `AS_LuaReady`. It is needed for collision toggles, the reset key, teleports (FastTravel) and the
  admin window. The online-script kind is CSP-11 (Lua host) + CSP-17 (`ui.*`) + the `physics.*` subset
  + `web` / `JSON` (`online.md` 1.8).

## 5. Weather / time sync

* `EnableWeatherFx` defaults to **true** in pre49 (`ACExtraConfiguration.cs:50`; v0.0.54: false). It
  picks `WeatherFxV1Implementation` over the vanilla one (`AssettoServer/Server/Weather/WeatherModule.cs:17-27`).
  It makes `WEATHERFX_V1` **mandatory** and sends UDP `AB 01` (layout in §2) to everyone, or to one
  client on join (`WeatherFxV1Implementation.cs:18-46`; join: `ACTcpClient.cs:866`).
* In FX mode the time of day travels **as a unix timestamp** in that packet. Vanilla mode sends AC's
  `WeatherUpdate` (0x78) + `SunAngleUpdate` (0x54) (`AssettoServer/Server/Weather/Implementation/VanillaWeatherImplementation.cs:20-70`).
  `CSPHandshakeIn.RequiresWeatherFx` tells the client too.
* For rustyAC: honouring `AB 01` properly is CSP-13 (weather + true night). A stop-gap is to map the FX
  type onto a vanilla weather and compute the sun from the timestamp. For our own server, the cheap
  path is `EnableWeatherFx: false` until then. Traffic servers in the wild (No Hesi style) do use
  WeatherFX `[interp]`: it is the default.

## 6. Hard-wired vs configurable

| Requirement | Switch (`extra_cfg.yml`) | Default pre49 / v0.0.54 | In code only |
|---|---|---|---|
| Steam ticket (`STEAM_TICKET` mandatory) | `UseSteamAuth` | true / false | Off adds `VERIFY_STEAM_API_INTEGRITY = 1` to the welcome payload (CSP-side check, meaning not read) |
| Minimum CSP build (`csp/` track name, surfaces fix) | `MinimumCSPVersion` (`uint?`, null allowed), or the track name in `server_cfg.ini` | 2651 / none | |
| `CLIENT_MESSAGES` mandatory | `EnableClientMessages` | true / false | Mandatory whenever on. Startup refuses it with a minimum below 1937 (`ACServer.cs:63-66`), but a **null** minimum passes that check (C# lifted `<` gives false) `[interp]` |
| `CLIENT_UDP_MESSAGES` | `EnableUdpClientMessages` | true / false | needs min 2651 (`ACServer.cs:72-80`) |
| `WEATHERFX_V1` mandatory | `EnableWeatherFx` | true / false | |
| `CUSTOM_UPDATE` | `EnableCustomUpdate` | true / false | never mandatory |
| AI hide / colours / reset | `AiParams.HideAiCars`, per-entry `AiEnableColorChanges`, `EnableCarReset` | true, false, false | |
| Base features (`SPECTATING_AWARE`, `EMOJI`, `SLOT_INDEX`, `LOWER_CLIENTS_SENDING_RATE`) | none | always advertised | never mandatory, harmless |
| `assettoserver.lua` | none | always added | the client may ignore it |
| Protocol 202, Steam ID ≠ 0 | `EnableACProSupport` for ID 0 | | yes; rustyAC already sends 202 and a Steam ID |
| Client security level | `MandatoryClientSecurityLevel` (`internal set`) | 0 | reset to 0 unless the closed `ClientSecurityPlugin` is installed (`ACServerConfiguration.cs:349-353`; used in `ACUdpServer.cs:148`) |

**Fork: not needed.** Every CSP requirement above has a switch, so an unmodified server can be set up
from "vanilla-like" to "default". The server already ships the logging we need:
`DebugWelcomeMessage: true` writes `debug_welcome.<slot>.txt` and `debug_csp_extra_options.<slot>.ini`
(`CSPServerExtraOptions.cs:63-67`), `DebugClientMessages: true` logs every client message
(`CSPClientMessageHandler.cs:58-61`, `:106-109`, `:139-144`), and the log level can be raised to
Verbose for every packet id (`ACTcpClient.cs:368-371`). A fork would only be worth it for test hooks
(e.g. forcing an AI state switch on command), and the `CustomCommandPlugin` / Rcon may already cover
that. No Hesi runs its own build and plugins, so a fork would not teach us their behaviour anyway.

## 7. Licence

`LICENSE` is the **GNU AGPL v3** (661 lines). `README.md:39-50` adds two section-7 permissions:
combining with the Steamworks SDK, and with the project's Patreon plugins. The same text is in
`assettoserver.lua:1-18`. What this means:

* **Running it unmodified** for other players carries no extra obligation.
* **Running a modified copy that other players connect to** triggers AGPL section 13 (`LICENSE:540`):
  every player who interacts with it over the network must be offered the **complete corresponding
  source of the modified version**, e.g. a link in the welcome message or a public fork. The
  `assettoserver.lua` window also shows the licence in game.
* **rustyAC talking to it is interoperability, not a derived work.** We describe the protocol in our
  own words (this file) and do **not copy AGPL code** (C# or Lua) into rustyAC.
* Super's own server config, passwords and plugins stay out of the repo (rules 7, 8).

## 8. Versions: v0.0.54 (stable) vs v0.0.55-pre49 (newest pre-release)

Things between them that change what a client must do `[src]` (from `git diff v0.0.54 v0.0.55-pre49`
and `git log`):

* **Defaults:** v0.0.54 has `UseSteamAuth`, `EnableClientMessages`, `EnableUdpClientMessages`,
  `EnableWeatherFx` and `EnableCustomUpdate` all **false** and no `MinimumCSPVersion` key. pre49 has
  them **true** with minimum 2651 (commits `84330f1` "Enable Steam auth by default", `6d01c08` "update
  default min CSP version to 0.2.0"). Out of the box, v0.0.54 accepts a near-vanilla client and pre49
  does not.
* **Handshake:** the `Features` + ticket tail exists in both. pre49 adds the `car:slot` form
  (`a19de3a`, feature `SLOT_INDEX`) and tolerates a non-numeric Steam ID (`TryParse`). The ticket-length
  fix (`4fc795a`) is only in the server's own writer.
* **Checksums:** pre49 adds the `CSPFACE` surfaces fix and the virtual `csp/` paths (`ChecksumManager.cs`
  changes). It also waits for checksums before the first update and the welcome (`8af59c1`).
* **Lua:** `AS_LuaReady`, `AS_CollisionUpdate`, `AS_TeleportCar` and `AS_RequestResetCar` are new
  (`2fabb97`, `16647b8`). The online-event key generator was reworked (`OnlineEventGenerator.cs`, 123
  lines changed; `68c37e1` "uint never worked"). The embedded `assettoserver.lua` moved into
  `Embedded/`.
* **Other CSP packets:** AdminPenalty 50000 (`1fab95f`), `JumpStartPenalty` client event 0x0C. Protocol
  id 0x3B was renamed `Blacklisted` (same value).
* Steam auth moved to a single Steamworks implementation (`0e60c6c`, `5237c0d`). The wire stays the
  same: the ticket is in the handshake.

**Target pre49** (or newer), since it is what current traffic servers run. v0.0.54 is the easy first
target if we want "connect with zero CSP".

## Proposed task list (rustyAC side)

Sizes are hours for one session. "CSP-n" refers to `docs/csp/plan.md` §2; online pieces refer to
`docs/csp/online.md` §7 rows.

| # | Task | Delivers | Depends on | Size |
|---|---|---|---|---|
| **NH-1** | Join a "vanilla-like" local AssettoServer | No code expected: `crates/rustyac-net` speaks 202. Config `UseSteamAuth/EnableClientMessages/EnableWeatherFx/EnableCustomUpdate: false`, `MinimumCSPVersion: null`, `EnableAi: true`. Proof that traffic shows through `'H'`, plus a list of the `0xAB` frames still arriving (`AB 02` from `HideAiCars`) | none | 2 h |
| **NH-2** | CSP handshake basics | `Features` tail (list + build number); `csp/<build>/../[X/../]<track>` name parse; `CSPFACE` surfaces checksum and virtual checksum paths; `$CSP0:` welcome decode (tabs, cut base64, zlib, INI); `0xAB` TCP/UDP envelope receive, unknown ids skipped; HandshakeIn read and HandshakeOut reply. Then join with `MinimumCSPVersion: 2651` and `EnableClientMessages: true` | `online.md` rows 1, 2, 4; CSP-1 (`--csp` switch); INI reader (not full INIpp) | 5 h |
| **NH-3** | Traffic niceties without Lua | `AB 02` visibility (hide nametag / minimap); CarColorChange 15000; `AS_CollisionUpdate` read natively as a stop-gap until the Lua host exists. The event key hash (XXH3 of the layout) gets a unit test against keys computed from the server's generator rule | NH-2 | 4 h |
| **NH-4** | WeatherFX V1 | `WEATHERFX_V1` in the feature list; `AB 01` parsed; stop-gap mapping to vanilla weather + sun from the timestamp; the full look comes with CSP-13 | NH-2; CSP-13 for parity | 3 h (+ CSP-13) |
| **NH-5** | Remote-car jumps (AI state switching) | rustyAC's `net_car.rs` handling of slot jumps / per-viewer sequence restarts matched to CSP's jump handling (`online.md` row 8) | NH-1; `online.md` row 8 | 5 h |
| **NH-6** | Server Lua scripts | `[SCRIPT_n-name] SCRIPT=` entries; HTTP fetch from the server's port (localhost only in tests); run as the online-script kind with the API in §4; `AS_LuaReady` sent | CSP-11 (Lua host), CSP-17 (`ui.*`), `physics.*` subset, `web`/`JSON` | 5 h x2 (after CSP-11/17) |
| **NH-7** | `CUSTOM_UPDATE` | the format DSL from `[EXTRA_DATA] CUSTOM_UPDATE_FORMAT`, `AB 03` UDP parse; advertised only once done | NH-2; `online.md` row 11 | 5 h |
| **NH-8** | Steam ticket | `STEAM_TICKET` + ticket in the handshake via the game's `steam_api64.dll`. Needs Steam running, and a server with `UseSteamAuth: true` needs the network to validate. Last: it is only needed for public servers | `online.md` row 3 | 4 h |

Order: NH-1, NH-2 (connect, stay connected), NH-3 + NH-4 (default config joins, traffic looks right),
NH-5, then NH-6 once the Lua host exists, then NH-7 / NH-8.

## What to record from real AC + CSP (local AssettoServer only, loopback)

One kit, `re/scratch/taskNH*/`: a **local** AssettoServer pre49 (its own folder in the repo,
made-up passwords, `UseSteamAuth: false`, `DebugWelcomeMessage` + `DebugClientMessages` on, log level
Verbose), a small traffic track, real AC + CSP 4305 joined through Content Manager, and a loopback
packet capture. Never a public server.

| Proves | Capture |
|---|---|
| NH-1 | Server config A (all CSP off) + rustyAC: server log "has connected", `'H'` datagrams with AI slots, `CarConnected` names |
| NH-2 | Config B (defaults minus Steam): CSP's `0x3D` frame (the exact `Features` string and order; with and without `STEAM_TICKET`); the `0x44` checksum frame (order and the `CSPFACE` hash); the `0x51` frame vs `debug_welcome.N.txt`; the `AB 03` HandshakeIn / HandshakeOut pair; CSP's log lines "Server features ..." |
| NH-3 | `AB 02` per AI slot; a colour change with `AiEnableColorChanges`; an `AS_CollisionUpdate` frame + server log (event key) |
| NH-4 | `AB 01` datagrams across a weather change and a time jump, with CSP screenshots at the same moments |
| NH-5 | A drive past several AI cars sharing a slot: datagrams + a CSP video / log of what CSP shows at each switch |
| NH-6 | `GET /api/scripts/n` requests and bodies; the `AS_LuaReady` / `AS_ApiKey` frames |
| NH-7 | Config with `CUSTOM_UPDATE`: the `[EXTRA_DATA]` format line and `AB 03` UDP datagrams |
| NH-8 | Later, with Steam: the `0x3D` frame with a ticket (length field and size only; the ticket bytes are never kept in the repo) |

## Not done / open questions

* No capture was made and no server was run (research only). Every `[interp]` above needs the captures
  in the previous section.
* ~~**Which features CSP 4305 lists** in the handshake, and whether it lists only what `/api/details`
  advertised or everything it supports.~~ Answered in §NH-2.1: its own list, not the server's.
* How CSP parses `csp/<build>/../` and applies `CSPFACE` (client side, no decompile here). Also what
  `VERIFY_STEAM_API_INTEGRITY` checks on the client.
* ~~The exact meaning of CarVisibility on CSP's side, beyond the server's description (nametags, minimap).~~
  Answered in §NH-3.1: also the proximity arrows and the overlay leaderboard.
* The plugin scripts (`fasttravel.lua` and others) were not read API by API. No Hesi's scripts are
  unknown.
* The `ClientSecurityPlugin` (closed source, Patreon) is not in the clone. It may matter for No Hesi.
* `re/scratch/taskNH/` was not created: research needed no scratch files.

## NH-1: the first join

Task NH-1 (2026-11-22, branch `web`): rustyAC joined an unmodified AssettoServer **v0.0.55-pre49**
(the Windows release, `ignored/AssettoServer-bin/`) on this PC with every CSP requirement switched off and
AI traffic on. **It joined with no protocol code changed**, as §1-§3 predicted: handshake, checksums,
welcome and the `'H'` traffic batches all went through rustyAC's Kunos-protocol client as it is.
Two players stayed **330 s** each (the long runs below) with no kick, and the four traffic slots were
drawn at their positions and moved. Two small HUD fixes came out of it (§NH-1.5).

### NH-1.1 The server

* **Runtime:** none to install. The release is self-contained (`SelfContained=true` for Release in
  `AssettoServer/AssettoServer.csproj`). Building it from source would need the .NET 11 SDK (`net11.0`);
  this PC has only the .NET 10 runtimes.
* **Track: `spa`** (Kunos', no layout). The server builds its spline from AC's own `ai/fast_lane.ai`
  (`Parsed content\tracks/spa/ai/fast_lane.ai, id range 0 - 4469`, cache made in 0.3 s), so no
  `fast_lane.aip` is needed. Spa was the prompt's first choice and it worked.
* **Content:** a junction `server/content/tracks/spa` into AC's Spa (read only: the server writes only
  under its working folder: `cache/`, `cfg/`, `logs/`, `crash/`, `schemas/`), copies of `data.acd` of
  `bmw_1m` and `ks_mazda_miata`, and AC's `system/data/surfaces.ini`. Checksums: 9 track files
  (`system/data/surfaces.ini`, Spa's `data/surfaces.ini`, `models.ini` and its six `.kn5`) plus the car.
* **`server_cfg.ini`:** practice 600 min, TCP/UDP 9650, HTTP 8091, `REGISTER_TO_LOBBY=0`,
  `MAX_CLIENTS=6`, a made-up admin password. **`entry_list.ini`:** `CAR_0`/`CAR_1` `bmw_1m` `AI=none`
  (the two player slots), `CAR_2`..`CAR_5` `ks_mazda_miata` `AI=fixed`.
* **`extra_cfg.yml`** (the whole file):

  ```yaml
  MinimumCSPVersion: ~
  UseSteamAuth: false
  EnableClientMessages: false
  EnableUdpClientMessages: false
  EnableWeatherFx: false
  EnableCustomUpdate: false
  EnableUPnP: false
  EnableLegacyPluginInterface: false
  EnableAi: true
  DebugWelcomeMessage: true
  DebugClientMessages: true
  AiParams:
    AutoAssignTrafficCars: false
    AiPerPlayerTargetCount: 10
    MaxAiTargetCount: 20
    MaxPlayerDistanceToAiSplineMeters: 30
    PlayerAfkTimeoutSeconds: 600
  ```

  Started with `--verbose` (every ini key and packet id is logged).
* **Localhost only, and what that took** (read in the server's source):
  * the sockets **bind `0.0.0.0` with no setting to change it** (TCP `Network/Tcp/ACTcpServer.cs:26`,
    UDP `Network/Udp/ACUdpServer.cs:57`, HTTP `Program.cs:260`). Windows may show its firewall prompt the
    first time; refusing it keeps other machines out and localhost working;
  * an **unconditional** `GET http://ip-api.com/json` at start (`Server/GeoParams/GeoParamsManager.cs:27`).
    The run script points `HTTP_PROXY`/`HTTPS_PROXY`/`ALL_PROXY` at `127.0.0.1:9`, a dead port. The log then
    shows "Failed to get IP geolocation parameters ... refused (127.0.0.1:9)", which proves nothing left;
  * `cfg/data_track_params.ini` missing means a download from GitHub
    (`Server/TrackParams/IniTrackParamsProvider.cs:27-33`), and the server **refuses to start** without
    the track's entry ("No track params found for spa"). Our file has one `[spa]` section
    (`NAME`, `LATITUDE`, `LONGITUDE`, `TIMEZONE=Europe/Brussels`);
  * lobby registration: `REGISTER_TO_LOBBY=0`. UPnP is on by default only when the lobby registration is
    on (`Server/UpnpService.cs:22-23`); set `false` anyway. Steam: `UseSteamAuth: false` keeps
    `SteamService` out entirely (`Startup.cs:131-138`);
  * `netstat` while running: only the three listening sockets, no outgoing connection.
* **Weight** (Get-Process, two samples each):

  | When | Working set | Private | CPU |
  |---|---|---|---|
  | idle, no player | 113 MB | 44 MB | 0.5-1.4 % of one core |
  | 2 players + 8 AI cars | 117-119 MB (peak 121) | 46-47 MB | 0.2-0.9 % of one core |

  Start to "Server startup completed": about 12 s, most of it hashing Spa's 421 MB `spa.kn5`. **Light**:
  it can stay on this PC; moving it to Super's server is not needed for weight.

### NH-1.2 The join

`rustyac --join 127.0.0.1:9650 --car bmw_1m --no-steam --guid <made-up> --headless --autodrive`
(the line follower drives, so the server sees a player on its spline and spawns traffic).

* Server: "has connected", then "AI Slot overbooking update". rustyAC: "lets you in: slot 0, bmw_1m
  (crimson_red) at spa, session Practice, 18 updates a second", checksums answered (one `0x44`, 161 bytes
  = 10 MD5s: the 9 track files then the car, as §1 says), welcome read, then 0x5B names, 0x78 weather,
  0x54 sun.
* **Long run** (`long.sh`, the worktree's own build): two rustyAC players, 330 s each, both
  "there at the end", **no kick**, physics paced at 333.33 Hz. Earlier runs gave the same.
* **Traffic:** `'H'` (0x48) only, 1,630 datagrams in 90 s for one player. All four slots arrive as
  `CarConnected` names `Traffic 2..5` and **move**: about 7 km each in 330 s, the server's 80 km/h top
  speed. rustyAC's line follower drives into them from behind (it does not see other cars). The server logs
  "Collision between NH1 rustyAC (0) and Traffic 4 (4), rel. speed 100km/h", so the remote cars are solid
  in rustyAC's physics too.
* **Drawn:** an off-screen frame (`--bench-render --bench-shot`) shows a traffic Miata in its entry-list
  skin beside the player and others further up the road, each with a name tag.
* **Slot jumps.** Measured from `--net-arrivals` (`jumps.py`: two states in a row more than 30 m apart):
  * with **one player**, 3-9 jumps per slot in 90 s, although each slot holds only one AI car
    ("Overbooking: 1"). The server takes AI cars that fall too far from the players and respawns them
    near a player. **A slot jumps even without overbooking.** NH-5 should expect this too;
  * with **two players**, "Overbooking: 2" (target = players x min(per-player target, slots), capped by
    `MaxAiTargetCount`: `Server/Ai/AiBehavior.cs:452-462`), 10-24 jumps per slot in 330 s, of 40 m to
    1.1 km. **The two viewers saw different jumps** at different times for the same slot. That is the
    per-viewer "closest state" of §3, seen on the wire;
  * **what rustyAC does:** a teleport. AC's rule snaps any correction of 3 m or more
    (`NetCarStateProvider` in `net_car.rs`). No crash, no stuck car: the per-viewer sequence number
    **carries on across a jump** (no state went back in sequence, none repeated), so AC's "newer" test
    never rejects the state after a jump. Each slot's only "out of order" count is its first state.

### NH-1.3 What the captures confirm or correct

No packet capture tool is installed. rustyAC's own `--net-tape` (every message both ways) and
`--net-arrivals` are the captures, with the server's `--verbose` log and its `DebugWelcomeMessage` dumps.
Real AC + CSP was not run (rule 4), so the CSP-side `[interp]` points stay open (NH-2's captures).

* **Confirmed, `AB 02` from `HideAiCars`** (§3 item 2): 5 TCP frames `AB 02 <slot> <0|1>` after the join,
  `1` (invisible) for each AI slot 2-5. **Correction:** one more for the player's own slot, `AB 02 00 00`
  (visible). rustyAC skips them as unknown messages (`Other { id: 171 }`) with no harm.
* **Confirmed, welcome payload** (§2): the 0x51 text ends with **32 tabs**, `$CSP0:`, base64 with its `=`
  padding cut, of a **zlib** stream (`78 9c`) that decodes to exactly the server's
  `debug_csp_extra_options.0.ini`. With Steam auth off it holds `[EXTRA_TWEAKS] VERIFY_STEAM_API_INTEGRITY = 1`
  and `[EXTRA_TWEAKS] MIN_TIME_BETWEEN_COLLISIONS = 2` as **two separate sections with the same name**
  (the client's INI reader must merge them), then `[SCRIPT_10-assettoserver.lua] SCRIPT =
  'http://{ServerIP}:{ServerHTTPPort}/api/scripts/0'`. **The script entry is there even with client
  messages off.**
* **Confirmed, no `csp/` track name** with `MinimumCSPVersion: ~`: the handshake reply says `spa`, and
  the checksum list uses the plain paths. The null minimum also passed the startup check with client
  messages off (§6 table, `[interp]` there for client messages *on*: still open).
* **Confirmed, `'H'` batches only** for traffic, no CSP message needed to see it (§3). No `AB 01` / `AB 03`
  UDP arrived (WeatherFX and custom updates off).
* **Confirmed, the 500 m bubble** (§3): the other *player*, often far away, arrived in sequence steps of
  5 (361 times in one run), which is 18 Hz / 4 Hz. Inside the bubble the steps are 1. rustyAC's summary line
  "N out of order" is AC's QoS counter (`qos_bad_packets`: sequence gaps other than 1), **not** rejected
  states.
* **New, the weather name** (§5): even with `EnableWeatherFx: false`, the vanilla 0x78 carries a
  WeatherFX-style graphics name, `3_clear_type=-1_start=1795305600` (`Server/Weather/Implementation/VanillaWeatherImplementation.cs:22-31`,
  `WeatherFxParams.ToString`: the type, then the UTC start of the day). rustyAC kept its own default
  `3_clear` look. What acs.exe does with that name, and what CSP reads from it, is for NH-4.

### NH-1.4 The game's own client on the same tape

The net area's tooling replays a tape in the game's own `ACClient` (`car_oracle net`, no CSP) beside the
port. Here it ran on an AssettoServer tape for the first time, unchanged: `car_oracle net
join/long2a.nettape --track spa --steps 110000`, in the four scenarios of `tools/net_gold/gold.sh`.
Results:

| Scenario | Verdict | Values compared | Outgoing messages compared |
|---|---|---|---|
| `net_watch` | IDENTICAL over 110,000 steps | 124,190,000 | 6,428 |
| `net_block` | IDENTICAL over 110,000 steps | 124,190,000 | 6,429 |
| `net_drive` | IDENTICAL over 110,000 steps | 124,190,000 | 6,430 |
| `net_pit` | IDENTICAL over 110,000 steps | 124,190,000 | 6,428 |

Five remote cars (the other player and four traffic slots), 47-63 s per scenario. The tape holds the
slot jumps of NH-1.2, so **the port's handling of AssettoServer's traffic, jumps included, is the game's
own**: vanilla AC teleports them the same way. CSP's handling stays the open question for NH-5. The
tape is in scratch (not a golden in `re/gold/net`: it would add a server we don't ship to the net area's
proofs; say so if it should).

### NH-1.5 Fixed

* **Name tags and tables showed "Driver N" online.** The HUD's per-car names were fixed when it was
  built (race.ini's `DRIVER_NAME`, else `Driver <n>`). The server's names (0x5A / 0x5B, which AC applies
  in `CarAvatar::setDriverInfo`) reached only rustyAC's debug standings. Now `GameGui::update` copies the
  online session's names into the name tags' cars and into the tables' fixed rows. **Kunos' acServer
  players see this too**: other drivers' name tags read "Driver N" there as well (v1.1.4).
* **The off-screen picture (`--bench-render`) had no online state.** Its HUD info left `online` empty,
  unlike the window's. Now both pass it, so the picture shows what the window shows.
* Neither touches the net messages or the physics: the `net` area quick run is IDENTICAL (§NH-1.6).

### NH-1.6 Checks

* `net` area, `run_all.sh --quick net`: **16 cases, 16 IDENTICAL** (4 min 34 s).
* `cargo clippy -p rustyac-game --all-targets -D warnings`: clean; `--locked` release build passes.
* Skipped: `physics` (no shared code changed: only the game crate's HUD and its off-screen picture
  path); `gui` (the new code runs only with an online session, which no GUI proof case has; the
  offline HUD info is unchanged).

### NH-1.7 For NH-2..5

* **NH-2:** the `$CSP0:` welcome payload is decoded only by CSP. rustyAC shows the whole text, tabs and
  base64 included (AC does the same: the tabs push it out of the visible box); two `[EXTRA_TWEAKS]`
  sections of the same name must merge; the script entry arrives even with client messages off.
* **NH-3:** `AB 02` is ignored. The traffic keeps its name tags (now "Traffic 2..5") and, presumably, its
  minimap dots.
* **NH-4:** the vanilla weather name `3_clear_type=<n>_start=<unix day>`: what acs.exe and CSP do with it.
* **NH-5:** jumps come from respawns as well as from overbooking, at any player count; after a jump the
  remote car's collider is also somewhere new, possibly on top of the player. The line follower drives
  into traffic, so live tests of NH-5 want a driver that keeps behind the car ahead, or a slower
  `--autodrive` speed.
* AssettoServer's `MaxPlayerDistanceToAiSplineMeters` (default 7 m) and `PlayerAfkTimeoutSeconds`
  (default 10 s) decide whether traffic spawns near a test client at all: raised here to 30 m and 600 s.

### NH-1.8 How to rerun

Scratch `re/scratch/taskNH1/` (git-ignored): `server/` (configs, the Spa junction: remove it with a plain
`rmdir` of the junction, never a recursive delete), `srv.sh <s>` (the server, outbound HTTP to the dead
proxy, refuses to start if one is already running), `join.sh <label> <s> [options]` (one headless
rustyAC with tape and arrivals; `NAME` / `GUID` from the environment), `long.sh <label> <s>` (server +
two players + RAM/CPU samples to `long/usage.txt`), `jumps.py <arrivals.csv>`. `bin/` holds copies of the
exe: `re` is a junction into the main folder, so copy from the worktree by its full path, not `../`.

## NH-2: the CSP handshake

### NH-2.0 The capture kit (part 0)

* **CSP in AC's install is build 4305** (`extension/config/data_manifest.ini`: `0.3.2-preview2`,
  `SHADERS_PATCH_BUILD=4305`; its `dwrite.dll` has the same MD5 as `ignored/CSP/lights-patch-v0.3.2-preview2/`).
  No switch is needed for the capture.
* **Config B**, `re/scratch/taskNH2/cfg/`: NH-1's server and entry list (Spa, 2 `bmw_1m` player slots,
  4 `ks_mazda_miata` traffic slots) with an `extra_cfg.yml` that leaves every CSP key at pre49's default
  (`MinimumCSPVersion` 2651, client messages, UDP client messages, WeatherFX, custom updates all on).
  Only Steam auth is off, plus UPnP off, AI on, both debug dumps on, and NH-1's `AiParams`. Started with
  `--verbose`. The server runs from NH-1's folder (content, cache, `cfg/data_track_params.ini`) with
  `-c`/`-e` pointing at this `cfg/`, so the debug dumps land in it (`BaseFolder` is the folder of `-c`,
  `Server/Configuration/ConfigurationLocations.cs:24-30`). Startup log: "Using minimum required CSP
  Version 2651", track name `csp/2651/../spa`, checksums of 8 track files under that path.
* **Why a relay.** The server logs CSP's feature list (`ACTcpClient.cs:397`, Debug), but not the raw
  `0x3D` (ticket field and anything after it: `HandshakeRequest.cs` reads a `u16` length only if bytes
  are left), the `0x44` MD5s (only a failure is logged) or the bytes of any frame. No capture tool is
  installed. So `relay.py` (Python standard library, binds 127.0.0.1 only) sits in front:
  TCP 9650 to the server's 9652, every chunk both ways in `cap/tcp.log` (time, connection, `C>S`/`S>C`,
  hex), and HTTP 8090 to the server's 8091, with the ports Content Manager may follow (`"tport"`,
  `"cport"`, `"wrappedPort"`, the name's `ℹ<port>` suffix; all the same length) pointed at the relay.
  UDP goes straight to the server's 9650; the server logs what the client sends there
  (`DebugClientMessages`). The server checks that UDP comes from the TCP peer's IP
  (`ACTcpClient.TryAssociateUdp`), which holds: both are 127.0.0.1.
* **Tested with rustyAC** (no CSP features): it joined through the relay and got "Missing CSP features"
  (`0x3D` and the refusal logged both ways); `/INFO` and `/api/details` through the relay hold no
  9652 or 8091; after the run no port stays open.
* **The relay flipped (2026-11-23).** With real AC that layout failed twice: Content Manager's "add
  server 127.0.0.1:8090" showed the server but Join never connected, and its **LAN tab** found the
  server itself (it binds all addresses) and joined from the PC's LAN address, past the relay (no bytes,
  but the server log and dumps of that run gave the feature list and CSP's handshake). Now the relay owns
  the public ports on all addresses and the server sits on ports no LAN scan reaches (`cfg/server_cfg.ini`
  TCP 19662, HTTP 18101, UDP 19660):
  * TCP 9652 to the server's 19662, logged as before. The upstream connection goes to **the client's own
    address**, so the server sees the IP the client's UDP comes from.
  * HTTP 8091 to the server's 18101; the JSON's `tport`, `cport`, `wrappedPort` and the name's `ℹ<port>`
    rewritten to the relay's.
  * UDP 9650 only answers LAN checks (`0xC8`) with HTTP 8091. It must: the server's own answer names its
    `HTTP_PORT` (`Network/Udp/ACUdpServer.cs:45-48`), and that port can't differ from the one it binds
    (`Program.cs:249-260`: `UseUrls(0.0.0.0:<HTTP_PORT>)` with every configuration source cleared, so no
    Kestrel override). The game's UDP goes straight to the server's 19660 (the handshake reply names it).
  * `srv.sh` waits on the server in the background (`wait`), so Ctrl+C runs its trap at once and stops
    both (the native server under `timeout` never gets Git Bash's signal; it is stopped by name, and
    `srv.sh` refuses to start beside another server).
* **The run:** `sh re/scratch/taskNH2/srv.sh [seconds]` (default 1800), then join from Content Manager's
  LAN tab ("rustyAC NH-2 local (CSP defaults) ℹ8091"). It leaves `cap/out.txt` (server log), `cap/tcp.log`,
  `cap/http.log`, `cfg/debug_welcome.<slot>.txt` and `cfg/debug_csp_extra_options.<slot>.ini`.
  `python -I frames.py cap/tcp.log [--full]` splits the TCP log into frames (`u16` length, id).
  CSP's own log is `Documents\Assetto Corsa\logs\custom_shaders_patch.log` (read only, overwritten by
  the next AC start).

### NH-2.1 What CSP 4305 sends and receives (part 1)

The capture: 2026-11-23, Super's AC + CSP 4305 (Content Manager, LAN tab), `bmw_1m` at Spa, through the
flipped relay. Joined 17:34:50; the server's timeout ended it after about 10 min. Everything below is from
`cap/tcp.log`, the server log and dumps, CSP's log and `race.ini` (all read only). The player id, the
"HWID" and the API key are in those files and nowhere in this doc.

* **`0x3D` (298 bytes).** Kunos' fields exactly as §1 (protocol 202, the 17-character Steam id, the name,
  empty team, nation `PLA`, `bmw_1m`, empty password), then **`Features`, `u16` length 189**:
  `STEAM_TICKET,CLIENT_MESSAGES,SPECTATING_AWARE,WEATHERFX_V1,WEATHERFX_V2,WEATHERFX_V3,BATCH_FIX_V2,CUSTOM_UPDATE,CUSTOM_UPDATE_V2,CLIENT_UDP_MESSAGES,BATCH_MESSAGES,EXPLICIT_ADMIN_STATE,4305`.
  **The packet ends there: no ticket field at all**, although `STEAM_TICKET` is listed (Steam auth off;
  the server doesn't advertise `STEAM_TICKET` then). The case with a ticket stays NH-8's.
* **The list is CSP's own, not the server's.** The server advertised (`/api/details`, which Content Manager
  wrote into `race.ini` as `[REMOTE] __FEATURES=` and CSP logged as "Server features (race.ini)" and
  "(/api/details)") `SPECTATING_AWARE, LOWER_CLIENTS_SENDING_RATE, EMOJI, SLOT_INDEX, CLIENT_MESSAGES,
  CLIENT_UDP_MESSAGES, CUSTOM_UPDATE, WEATHERFX_V1`. CSP's list has seven the server never named and lacks
  three it did. So it is very likely a fixed list per build `[interp]`: one server seen.
* **`0x3E` (602 bytes).** Track **`csp/2651/../spa`**: the server's minimum (2651, pre49's default), not
  the client's build. 9 checksum files, in order: `system/data/surfaces.ini`, then under
  `content/tracks/csp/2651/../spa/`: `data/surfaces.ini`, `models.ini`, `1.kn5`, `100.kn5`, `2.kn5`,
  `3.kn5`, `4.kn5`, `spa.kn5`. CSP loaded plain `content/tracks/spa` (its log), so it strips the prefix.
* **`0x44` (161 bytes) = the id + 10 MD5s**: the 9 files in list order, then the car's `data.acd`.
  Recomputed from the install, **all 10 equal**: the track's `data/surfaces.ini` hashed with
  `SURFACE_0` → `CSPFACE_0` (the first match only), **every other file plain, `system/data/surfaces.ini`
  too**.
* **`0xAB` server to client**, all in one burst right after the welcome `0x51` (first update):
  * `AB 02 <slot> <0|1>` for slots 0 (the player, visible), 2-5 (traffic, hidden); none for empty slot 1;
  * `AB 03 FF 0000 5B0A0000 01`: HandshakeIn, minimum 2651, WeatherFX required.
* **`0xAB` client to server**:
  * 164 ms later, **the handshake reply**: `AB 03 0100 D1100000 01 03 01 00` + 8 bytes: HandshakeOut
    (type 1), version 4305, WeatherFX on, input 3 (wheel), RainFX on, a zero pad, the 8-byte key the
    server logs as "HWID".
  * `AB 03 60EA` + `u32` key `0x46A6F13C`, **no payload**: very likely `AS_LuaReady` (the server's
    `assettoserver.lua` sends it once loaded; its `dummy` byte is not on the wire) `[interp]`: keys not
    recomputed (no XXH3 here). The server answered `AB 03 FF 60EA` + key `0x27612FAB` + 32 ASCII bytes:
    `AS_ApiKey` (32-byte `key` field, `Network/ClientMessages/ApiKeyPacket.cs`).
* **Correction to §2's table:** a client message **from the client has no session-id byte**:
  `AB 03`, `u16` type, data. The `u8` session id (255 = the server) is only in the server's messages.
* **`0x51` (2568 bytes):** id, a `0` byte, `u16` 641, then UTF-32: the visible text, **32 tabs**, `$CSP0:`
  and 516 base64 characters (a multiple of 4: no padding to restore this time), zlib (`78 9C`), giving a
  748-byte CRLF INI **identical to the server's dumps**: `[EXTRA_DATA] CUSTOM_UPDATE_FORMAT` (the
  18-field layout), `[EXTRA_TWEAKS] VERIFY_STEAM_API_INTEGRITY = 1`, a second `[EXTRA_TWEAKS]
  MIN_TIME_BETWEEN_COLLISIONS = 2`, `[SCRIPT_10-assettoserver.lua] SCRIPT =
  'http://{ServerIP}:{ServerHTTPPort}/api/scripts/0'`. CSP fetched that script from the server's address
  and HTTP port (its log).
* **Every other id** in the capture is Kunos' and already in `rustyac-net` (`0x3F/0x40`, `0x0D`, `0x0E`,
  `0x49`, `0x50`, `0x53`, `0x58`, `0x5B`, `0x70`, `0x82` collisions). UDP was not recorded (the server
  logged no UDP client message).
* **`[interp]` points settled:** CSP strips `csp/<build>/../` and loads `<track>`: **confirmed** (§1;
  which global holds the required build stays open). `CSPFACE`: **confirmed**, the track's
  `data/surfaces.ini` only (§1). Which features CSP lists: **answered** (above; §"Not done"). Client-message
  layout: **corrected** (above). Still open: §3's jump handling (NH-5), the WeatherFX-in-the-wild line
  (§5) and the null-minimum startup check with client messages on (§6): this capture used minimum 2651.

### NH-2.2 rustyAC `--csp` sends and handles the same (part 2)

Code: `crates/rustyac-net/src/csp.rs` (new), the join and the client (`handshake.rs`, `client.rs`), the
game's side in `crates/rustyac-game/src/{join,online}.rs`. **Without `--csp` nothing changes**: the join
request has no tail, no `0xAB` is intercepted, the track name and checksums are read as before.

* **The request (`0x3D`):** Kunos' fields, then `u16` 189 and CSP 4305's list exactly as §NH-2.1, no
  ticket field (`csp::FEATURES`). rustyAC claims what CSP claims, as the prompt asks.
* **The track name:** `csp/<build>/../[<letter>/../]<track>` (AssettoServer's own pattern) loads `<track>`.
  A minimum build above 4305 is refused with its own message, as CSP would. The checksum paths keep the
  server's names in the list and are read from `content/tracks/<track>/`.
* **`CSPFACE`:** a track's `data/surfaces.ini` (never `system/`) is hashed with the first `SURFACE_0`
  read as `CSPFACE_0`, not at byte 0 (the server's own rule, `ChecksumManager.cs`).
* **The welcome (`0x51`):** the text before the tabs is shown; after `$CSP0:` the base64 (padding cut),
  zlib (`miniz_oxide`, already in the tree through `flate2`, pure Rust, builds for wasm) and the INI. A
  repeated section adds its keys to the first (`csp::parse_ini`; `'...'` values over several lines). No
  key matches a setting rustyAC's `--csp` reads yet, so all four are **stored** (`OnlineSession::csp_settings`)
  **and listed** on the console. *shortcut:* not INIpp (no includes, variables or expressions); enough for
  what AssettoServer writes.
* **`0xAB`:** HandshakeIn (`AB 03 FF 0000`) is answered at once with HandshakeOut: `AB 03 0100`, 4305,
  WeatherFX 1, input 3, RainFX 1, 0, then **rustyAC's own 8-byte key** (MD5 of a fixed text and the player
  id: the same for the same player, nobody's hardware). `AB 02` visibility and `AB 05` kick reasons are
  read and logged; other client messages are logged with type and size; UDP `AB xx` are logged once per
  sub-id. Nothing in them can crash or end the session.

**Proof (2026-11-23, `re/scratch/taskNH2/proof.sh 360`):** the CSP-default server (§NH-2.0's config B,
the relay's capture to `cap_rusty/`), rustyAC `--csp --autodrive` headless at Spa in `bmw_1m`:

* **joined and stayed 6 min** (120,457 steps): the server's log has the connect at 18:43:13 and
  "has disconnected" at 18:49:14 (rustyAC's own goodbye at `--duration`). No kick, no checksum failure, no
  timeout.
* **bytes, `cmp.py ref_csp/frames.txt cap_rusty/frames.txt`:** the `0x3D` tail (191 bytes) **EQUAL**;
  `0x44` (10 MD5s, the `CSPFACE` one included) **EQUAL**; HandshakeOut 20 bytes, all but the key **EQUAL**.
  The `0x3D` fields before it differ only where the player differs (id, name, nation: Content Manager
  wrote `PLA` into race.ini; rustyAC sends the nation it is given).
* **the server's log, both clients side by side** (names, ids and keys cut):

| Real AC + CSP 4305 (17:34) | rustyAC `--csp` (18:43) |
|---|---|
| `<player> (<id> - 10.0.0.0:…) is attempting to connect (bmw_1m)` | `NH2 rustyAC (<id> - 127.0.0.0:…) is attempting to connect (bmw_1m)` |
| `supports extra CSP features: ["STEAM_TICKET", "CLIENT_MESSAGES", …]` | the same list |
| `has connected` (slot 0, `bmw_1m-crimson_red`) | the same |
| `CSP handshake received …: Version=4305 WeatherFX=True InputMethod=Wheel RainFX=True HWID <cut>` | the same line, its own key |
| collisions with traffic and walls, laps | collisions with walls only (see below) |
| the server's timeout after ~10 min (Super had left) | `has disconnected` after 6 min |

* **rustyAC's log** (`join/csp1.log`): the visible welcome lines, the four server settings, `AB 02` for
  slots 0 and 2-5, the handshake answered, UDP `AB 01` (34 bytes, weather) and `AB 03` (63 bytes, custom
  update) skipped.

**What `--csp` still ignores** (logged, never a kick):

* **`CUSTOM_UPDATE` (NH-7) — a cost of claiming CSP's list.** With `CUSTOM_UPDATE` in the list, the server
  sends **every** other car's position as UDP `AB 03` instead of `0x46`, so in the 6-minute run rustyAC
  got **0 remote-car states** (`join/csp1.arrivals.csv`; NH-1's run without CSP: 26,414). Traffic is in
  the car list but never moves on screen, which is also why rustyAC hit only walls. Until NH-7 reads the
  format, a `--csp` join on AssettoServer shows no other cars. Dropping `CUSTOM_UPDATE`/`_V2` from the
  list would bring them back, at the cost of the byte-equal handshake (a choice for the lead).
* UDP `AB 01` WeatherFX (NH-4); `AB 02` visibility not applied, client messages unread (NH-3); the server
  script and `AS_LuaReady` (`AB 03 60EA`, CSP's second message) not sent (NH-6); the ticket (NH-8); the
  four server settings not applied.

### NH-2.3 NH-1's AssettoServer tape as a net golden (part 3)

NH-1's `long2a.nettape` (**2.2 MB**, Spa, CSP off, AI on, five remote cars with the slot jumps of NH-1.2)
is `re/gold/net/tapes/as_spa.nettape`. `sh tools/net_gold/gold.sh as_spa` (new: named tapes only, the
others untouched, Spa as the track) made its four goldens with the game's own client: **IDENTICAL** in
`net_watch`, `net_block`, `net_drive` and `net_pit` over 110,000 steps each (124,190,000 values; 6,428 to
6,430 outgoing messages), **7.0 MB each** (28 MB, git-ignored like all of `re/`). The net area now has
24 goldens (96 cases); `as_spa_net_drive` is in the quick list. No server is shipped: the tape is
recorded input.

### NH-2.4 Checks

* `cargo test -p rustyac-net` (new: `csp::tests`, the `0x3D` tail in `handshake_request_layout`); clippy
  `-D warnings` native (`rustyac-net`, `rustyac-game`, all targets) and both wasm targets
  (`rustyac-net` + `rustyac-web` on `wasm32-unknown-unknown`, `rustyac-net` on `wasm32-wasip1`): clean.
* `run_all.sh --quick` (2026-11-23): sound 4, launcher 1, dumps 6, render 18, shaders 4, **net 20 of 20**
  (`as_spa_net_drive` four ways included), gui 29, python 1, ai_page 10, all IDENTICAL. The first run
  had `car_oracle` failing to build and `browser`'s `web_pack` test failing, both on `--locked`: the
  tools' own lock files lacked `miniz_oxide` (fixed in `2de0f9fd`). Rerun of those areas: physics 9,
  fresh 63, replays 6, browser 18, all IDENTICAL; csp 64 IDENTICAL, 3 EXPECTED and **3 DIFFERENT
  (`refused off`, `layouts`, `row ks_ferrari_f2004 two`) that `master` already fixed** (`65bebd60`,
  `70a5c9cc`; `web` is 3 commits behind it; `master`'s own csp run at 17:36: 66 of 66). The csp area
  runs no net code.

### NH-2.5 How to rerun

`re/scratch/taskNH2/` (git-ignored): `srv.sh [s]` (`CAP=<folder>` keeps `cap/` untouched), `proof.sh
[s]` (server + rustyAC `--csp` join, label `LABEL`, default `csp1`), `join.sh <label> <s> [options]`
(NH-1's, on the relay's port 9652, `rcfg/` as rustyAC's cfg, `bin/rustyac.exe` copied from the
worktree's `target/release`), `cmp.py <ref frames> <rustyAC frames>`, `frames.py`. `ref_csp/` is a copy of
the real CSP capture (`cap/` and the server's dumps; it holds the player's id, name and key: never copy
them out).

## NH-7: CSP's custom car updates

With `--csp` the feature list stays byte-equal to CSP 4305's (lead's decision), so the server sends every
car position as UDP `AB 03` (§NH-2.2). NH-7 reads that format and sends rustyAC's own car the way CSP does.

### NH-7.0 The capture kit (part 0)

* **Why a new relay.** NH-2's relay logs TCP only; the custom updates are UDP, and the game's UDP went
  straight to the server's 19660. `re/scratch/taskNH7/relay.py` is NH-2's relay plus UDP both ways:
  * The handshake reply (`0x3E`: `u8` n, n × `u32` name, then the `u16` UDP port) is the first frame
    the server sends. The relay rewrites its port from 19660 to 9650 (and the JSON's `"port"`), so the
    game's UDP comes to the relay. `tcp.log` keeps the server's bytes as sent and notes the rewrite.
  * UDP 9650 still answers LAN checks (`0xC8`) itself. Everything else goes to the server's 19660 and
    back, both ways in `cap/udp.log` (time, the client's endpoint, `C>S`/`S>C`, hex). The relay uses one
    upstream socket per client endpoint.
  * **The server takes UDP only from the TCP connection's IP** (`ACTcpClient.TryAssociateUdp`: the
    `CarConnect` `0x4E`'s address must `IpEquals` the TCP peer's, and the first one that passes is
    kept as the car's endpoint). It still holds: the TCP upstream connects to the client's own address
    (as in NH-2), and each UDP upstream socket is **bound to the client's IP** and sends to that same
    address, so the server sees the same IP on both (the port is the relay's, which the server
    doesn't check).
  * A refused upstream connection (a client that comes before the server is up) now drops only that
    client. In NH-2's relay it ended the TCP accept loop.
* `srv.sh` is NH-2's, using the new relay and `taskNH2/cfg/` (same server, entry list and CSP
  defaults; the debug dumps still land in `taskNH2/cfg/`). It also clears `udp.log`. `join.sh` is
  NH-2's, with `bin/rustyac.exe` copied from NH-2 (v1.1.5 + NH-2).
* **Tested with rustyAC `--csp`** (90 s and 30 s joins, `CAP=cap_kit`): the server associated the
  relayed UDP (no "Rejected UDP association"). In 90 s the relay logged 3,713 datagrams: 1,629 `AB 03`
  and 91 `AB 01` from the server, and rustyAC's `0x4E`, `0x4F` and `0x46`. rustyAC itself still got 0
  remote-car states (expected until part 2). After each run no relay or server port stayed open.

### NH-7.1 The formats (part 1)

From Super's capture (`re/scratch/taskNH7/cap/`: real AC + CSP 4305 through the relay, 482 s near the
four traffic Miatas), decoded by `taskNH7/ab03.py` (independent of rustyAC), AssettoServer pre49's source
and CSP 4305's `dwrite.dll`.

**What went over UDP** (482 s, one client):

| Way | Id | Count | Rate | Size |
|---|---|---|---|---|
| C>S | `0x46` own car | 8,940 | 18.5/s | 62 |
| C>S | `0x4E` association, `0x4F` session check, `0xF8` pong | 1, 238, 462 | | 2, 2, 9 |
| S>C | `AB 03` custom update | 8,770 | 18.2/s | 3 + 60 × n (n = 1..4; 7,448 with all four cars) |
| S>C | `AB 01` weather, `0x57` race start, `0xF9` ping, `0x4E` | 484, 444, 462, 1 | about 1/s | 34, 11, 7, 1 |

* **No `0x48` at all**: every car came as `AB 03` (§NH-2.2's finding, confirmed).
* **CSP 4305 sends its own car as Kunos' `0x46`, unchanged** (62 bytes, the same layout and rate as
  AC's, `ACClient::sendCarPosition`). `CUSTOM_UPDATE` changes only what the server sends. rustyAC
  `--csp` already sends the same kinds and sizes (the kit's run: `0x46` 62 bytes at 19.3/s, `0x4E`,
  `0x4F`, `0xF8`), so **nothing changes on the way out**.

**The server's `AB 03`** (`CSPPositionUpdate` + `PositionUpdateOut.ToWriterCustom`):
`AB 03`, `u8` n, then n records of 60 bytes, little-endian:

| Bytes | Field | Format line | What it is |
|---|---|---|---|
| 1 | session id | `sessionID` | the car's slot |
| 1 | sequence | `pakSequenceID` | the sender's `0x46` counter; for AI a **per-viewer** counter (`AiPakSequenceIds[viewer]++`) |
| 4 | time stamp | `timestamp` | the state's time on the sender's clock minus the **viewer's** `TimeOffset`: already in the viewer's clock, per car |
| 2 | ping | `ping: ushort` | the sender's ping (0 for AI) |
| 12 × 3 | position, rotation, velocity | `float3` × 3 | as sent in `0x46` (AI: the server's own state) |
| 4 | wheel speeds FL FR RL RR | `byte, -100, tyreAngularSpeed` | AC's byte: `±(10^(\|b-100\|/20) - 1)` rad/s |
| 1 | steer | `byte, -127` | degrees |
| 1 | wheel angle | `byte, -127, /2` | degrees |
| 2 | engine rpm | `ushort` | |
| 1 | gear | `byte` | |
| 4 | status bits | `statusBytes` | AC's status, plus `LightsOn` when the server forces lights |
| 1 | gas | `byte, /255` | |
| 2 | performance delta | `short` | the `0x46` value, ms |

* **It is the `'H'` record (57 bytes) plus gas and performance delta**, in the opposite order from
  `0x46` (`0x46`: delta then gas). **No quantisation is added**: every byte is what the car's `0x46`
  carried (the format line only says how to read it). The batch has no shared time stamp or ping
  (`'H'` has one of each that AC doesn't read); each record has its own.
* **Batching and rate:** one server tick (`RefreshRateHz`, 18 here: time stamps 54-56 ms apart) puts every
  car due for this viewer into one list, sent as datagrams of up to 20 records. **Near / far:** a car
  more than `NetworkBubbleDistance` (500 m) from the viewer (or any car while the viewer spectates) is
  sent at most every `1000 / OutsideNetworkBubbleRefreshRateHz` ms (4 Hz → 250 ms). The same rule
  applies to `'H'`. In the capture slots 2-4 arrived about 18/s each, and slot 5 a little less
  (7,755).
* **When:** `SupportsCSPCustomUpdate = EnableCustomUpdate (default true) && features contains
  "CUSTOM_UPDATE"`. The server says how to read it in the welcome's
  `[EXTRA_DATA] CUSTOM_UPDATE_FORMAT` (the format above as text, `debug_csp_extra_options.<slot>.ini`).
  `CUSTOM_UPDATE_V2` is not used anywhere in pre49.
* **NH's inferred points:** "`AB 03` per car, the DSL from `[EXTRA_DATA]`" (§2, NH-7's row) is
  **confirmed**. **Corrected:** there is no new quantisation and no client-side counterpart: the server
  re-sends the client's `0x46` bytes with gas / delta appended, and only the server's direction changes.

**How CSP 4305 reads it** (`dwrite.dll`):

* The format parser (@ 0x180d77360) builds one descriptor per field. A number field (@ 0x180d75820)
  has a reader (`float`, `half`, `int`, `uint`, `short`, `ushort`, `byte`, `char`, `pbyteNM`), a
  **scale** (1) and an **offset** (0). The modifiers act in order: `*k` and `/k` scale both the scale
  and the offset, `+k` / `-k` move the offset, `tyreAngularSpeed` sets a flag. So `byte, -127, /2`
  is scale 0.5, offset -63.5. Any other modifier throws "Unknown modifier".
* The UDP handler for `AB 03` (registered @ 0x180d78cf0, then 0x180d77280 / 0x180d788a0) reads the
  group's `u8` count, then each record (@ 0x180d76dd0) into a copy of the slot's last state:
  * a number is `(float)raw * scale + offset` (separate `mulss` / `addss`, @ 0x180d75780: so `-0.0`
    comes out `+0.0`). `tyreAngularSpeed` then gives `(powf(10, |v| * 0.05) - 1) * (v < 0 ? -1 : 1)`;
  * the time stamp is read as a **signed** `int` into the double (AC's `0x48`: unsigned);
  * rpm is clamped to 0..65535, ping and gear go through `int`, the status bits are copied raw;
  * gas is `raw * (1/255)`, which is AC's constant `0x3B808081`: the same bits, without AC's clamp
    (not needed, since a byte stays in 0..1);
  * **performance delta has no scale**, so CSP stores the server's milliseconds where AC's `0x46` reader
    stores seconds (`× 0.001`). It is CSP's behaviour, kept;
  * `brake` and `clutch` fields (not in pre49's format) would go straight into the car (+2380 / +2384);
  * the state then goes to AC's `NetCarStateProvider` add (through CSP's hook, below). The slot's
    stored copy is replaced only when its time stamp is newer.
  * Steer, wheel angle and wheel speed give **the same bits as AC's `0x48` reader** for every byte.
    The `powf` is the same too: ucrtbase's and msvcr120's `powf(10, b × 0.05)` agree for all 156
    magnitudes (checked on this PC).
* **CSP's hook on the state add** (@ 0x18061ec60, wrapping AC's): it applies to **every** remote
  state, whether it came from `'H'`, `0x46` or `AB 03`. So it is a general CSP remote-car change, not
  part of the custom update:
  * a state with a position, rotation or velocity component ≥ `FLT_MAX` is dropped (rustyAC already
    drops non-finite ones; a NaN passes CSP's test);
  * a **teleport** (status bit `0x20000000`, or a move of 50 m or more when a CSP setting is on, or a
    per-car flag) refills the three history states with this one at -30, -60 and -90 ms, so the car
    snaps instead of being interpolated across the jump;
  * it measures the send interval per car (time-stamp step / sequence step, smoothed by 0.1, reset
    after a gap of more than 10 states or 1 s) and, unless a setting says otherwise, swaps it into the
    sim's interval while AC's add runs.

  **Not ported here** (size below): it needs the two settings' sources (`byte_1827F9388`,
  `byte_1827F9495` / `word_182803260`) and an oracle row. rustyAC `--csp` uses AC's add as it is,
  which is NH-1's teleport rule (snap at 3 m or more).

### NH-7.2 rustyAC reads them (part 2)

* **In:** `datagram::decode_custom_update` (`crates/rustyac-net/src/datagram.rs`) reads `AB 03` the
  way CSP's record handler does (§NH-7.1), into the same `Incoming::CarState` that `0x48` feeds. So
  slot, sequence, time stamp, ping, position / rotation / velocity, wheel speeds, steer, wheel angle,
  rpm, gear, status bits, gas and performance delta all reach the same `NetCarStateProvider` path. The
  client uses it **only with `--csp`** (`client.rs` `on_datagram`); without `--csp` a server never
  sends `AB 03` (it needs `CUSTOM_UPDATE` in the handshake), and the Kunos path is untouched.
  `--net-arrivals` counts `AB 03` states too (`join.rs`).
  * ~~Shortcut: the record layout is AssettoServer's format, hard-wired.~~ Since NH-5.3 the reader is
    built from the server's `[EXTRA_DATA] CUSTOM_UPDATE_FORMAT` (`custom_update.rs`).
* **Out:** no change. CSP 4305 sends its own car as Kunos' `0x46`, and so does rustyAC (§NH-7.1).
* **Proof** (2026-11-23, `taskNH7`: `CAP=proof srv.sh 420`, then `join.sh nh7 330 --csp`, the
  worktree's build):
  * joined the CSP-default server, **330 s, no kick** ("has connected" 22:40:33, "has disconnected"
    22:46:05 at the end of `--duration`), with 22 collisions logged (the line follower drives into the
    traffic: the remote cars are solid);
  * **21,222 remote-car states received** from 5,992 `AB 03` datagrams (18.2/s), and **taken**:
    slots 2-5 got 4,988 / 5,237 / 5,457 / 5,536 in order plus 1 out of order each (the first), all
    "there at the end". **Moving:** 7.10 / 7.19 / 7.10 / 6.56 km each in 330 s (steps under 30 m;
    NH-1 measured about 7 km with `'H'`). Before NH-7: 0;
  * **values equal:** `cmp.sh proof join/nh7.arrivals.csv` compares the relay's bytes decoded by
    `ab03.py` with rustyAC's own decode (slot, sequence and position bits): **21,222 = 21,222,
    IDENTICAL**. The unit test `custom_update_record` checks every field of the first `AB 03` of
    Super's capture against the Python decode, and checks steer / wheel / wheel speed against AC's
    reader.
* **The first run used the wrong exe:** `re/` is a junction into the main folder, so
  `cp ../../../target/...` copied the main folder's build. Copy by absolute path (now in the kit's
  memory note).

* **Checks:** `cargo test -p rustyac-net --lib datagram` (5 pass, `custom_update_record` new);
  clippy `-D warnings --all-targets` on `rustyac-net` + `rustyac-game`: clean;
  `run_all.sh --quick net`: **20 / 20 IDENTICAL**, `as_spa_net_drive` included (the Kunos path is
  unchanged without `--csp`). **Skipped:** the wasm clippy (both targets) and the browser area, because
  this PC's toolchain (Program Files Rust 1.97, no rustup) has no wasm std installed. The change is
  plain Rust with nothing platform-specific; the web build only gains `car_state_keys` reading
  `AB 03`.

### NH-7.3 Left over

* **CSP's state-add hook** (§NH-7.1: teleport refill at -30/-60/-90 ms, ≥ FLT_MAX drop, per-car send
  interval swapped in). It applies to all remote cars under CSP, with or without `CUSTOM_UPDATE`.
  Size: **~1 session** (find where the two settings come from, port, one oracle row: CSP `--csp`
  vs rustyAC on a slot jump). Best with NH-5 (slot switches), which tests the same jumps.
* Parsing `CUSTOM_UPDATE_FORMAT` (the DSL: types, `*` `/` `+` `-`, `tyreAngularSpeed`, `pbyteNM`,
  `padding`, `skip`, `single`, several `packet`s with a selector byte): **~0.5 session**, needed only for
  a server that sends a different format.
* `CUSTOM_UPDATE_V2`: not used by pre49; nothing to do until a server uses it.
* For NH-3 / NH-4 / NH-6 / NH-8: nothing new. `AB 01` (weather, NH-4) and `AB 02` (NH-3) are still
  only logged. The capture's `AB 01` (484 of them, 34 bytes, about 1/s) is in `cap/udp.log` for NH-4.

## NH-5: CSP's remote-car hook and the AI slot jumps

Scratch `re/scratch/taskNH5/` (git-ignored): `csp_dis.py <lo> <hi>` (read-only listing of CSP's
`dwrite.dll` with rip-relative strings and constants), `cmpfn.py` (two libm functions compared
instruction by instruction), the run outputs (`hook_*.txt`, `maths.txt`, `jumps_*.txt`, `proof_net.txt`).

### NH-5.1 CSP's state-add hook (part 1)

**What it is.** `dwrite.dll` @ 0x18061ec60 is installed as the detour of the game's
`NetCarStateProvider::onRemoteStateReceived` (the install table @ 0x18023a270; the original goes to
`qword_182814C60`), and the `AB 03` reader calls it directly. So **every** remote state goes through it:
`'H'`, `0x46` and `AB 03` alike. (Two other callers are not on the online path: 0x18030d3a0, part of the
scripted "new modes" API (`new_modes_bgphys`, `configure`), and a stream reader @ 0x180563630.)

1. **Drop test** (@ 0x18061e750). A state is dropped when a position, rotation or velocity value is at
   or above `FLT_MAX` or NaN (`comiss MAX, x; jbe`). The heading (rotation[0]) is tested the other way
   round (`comiss x, MAX; jae`), so **a NaN heading passes**, as do `-inf` values anywhere. This corrects
   NH-7.1, which had "a NaN passes" in general.
2. **Teleport snap.** When the car is disconnected (AC's own `isDisconnected` at +0x13b8; NH-7.1's "per-car
   flag" is this field, which the game sets until the first state and after five seconds without news), or
   when `RESET` is on and the state has status bit `0x20000000` or is 50 m or more from where the car is
   drawn (`bodyMatrix` row 3; `(dx² + dy²) + dz² >= 2500`): the body matrix becomes the state's rotation
   (CSP's own matrix: the transpose of `Ry(-r0)·Rx(-r1)·Rz(-r2)`, @ 0x180306bf0 with its axis-angle
   @ 0x180307e60 and product @ 0x180307830, each value `(p0 + p2) + (p1 + p3)`) with the state's position,
   and the three history states become copies of it with sequence −1/−2/−3, time stamp and receive time
   −30/−60/−90 ms (the receive time from `PhysicsEngine::physicsTime`, the same clock as the game's
   `ACClient::getPhysicsTime`). Then the game's add runs, so the car snaps.
3. **Measured interval.** `(time stamp − newest's) / max(sequence step mod 256, 1)` per car. If the step
   is above 0 or the time step above 1000 ms, `dword_182813040[guid]` gets 0 (step > 10 or > 1000 ms), the
   value (stored 0 or NaN), or `(value − stored) × 0.1 + stored`. That smoothed value is read only by CSP's
   body-matrix smoothing (`SMOOTH`, below). With raw extrapolation, the **unsmoothed** value of this state
   replaces the client's `sendInterval` (+0x418) while the game's add runs.

**The settings** (read by @ 0x1805596e0 from the welcome's `$CSP0:` options, in the same pass as
`MIN_TIME_BETWEEN_COLLISIONS`, `REAL_MASS`, `JUMP_LIMIT` and the rest):

| Setting | Source | Switches on | AssettoServer pre49 default |
|---|---|---|---|
| `RESET` (`byte_1827F9388`) | `[EXTRA_TWEAKS] CUSTOM_MOTION`, a list compared item by item, case-sensitive; without the key, on when the server's `csp/<build>/../` number (`dword_1827FAD98`, parsed by @ 0x18055e340) is **3266 or more** | the 50 m / status-bit snap | **off**: no `CUSTOM_MOTION`, build 2651 |
| raw interval (`word_182803260` high byte) | `[CUSTOM_PHYSICS] EXTRAPOLATE_STATE`: its **third** list item is `RAW` (@ 0x1802ccc20 index 2) | the swap of the send interval | **off**: no key |
| `byte_1827F9495` | set when `RaceManager::ini` runs (its detour @ 0x181152710) | with it 0 the swap would always happen; it is 1 in every race | on |
| `SMOOTH` (`word_182803260` low byte), list non-empty (`qword_182803258` top byte) | the same `CUSTOM_MOTION` | CSP's body-matrix smoothing hook @ 0x18061cac0 (not this hook; not ported) | off |

Always on with CSP: the drop test, the snap of a disconnected car, the interval measure. The version gate
is raised to at least 3782 only by the scripted modes' `configure` call, which no online join makes.

**No `$CSP0:` options at all** (resume session). The reader still runs. CSP hooks it after
`ACClient::onWelcomeMessageReceived` (the hook list entry is built by @ 0x180219060, and the hook @
0x18055d960 calls @ 0x180558c50 and then @ 0x1805596e0). @ 0x180558c50 looks for `$CSP0:`. Without it, it
decodes nothing and hands back CSP's settings INI (`qword_1827FAE30`) as it was, which is empty on a first
join. So on any welcome, `RESET` = build ≥ 3266 (the build comes from the track's `csp/<build>/../`, not
from `$CSP0:`) and the raw interval is off. A server that sends no welcome message never runs the reader:
`RESET` stays 0. rustyAC now does the same (`online.rs`): with `--csp`, every welcome runs `read_settings` on
the stored settings (empty unless a `$CSP0:` came), and the `AB 03` reader is built in the same place.

**The port.** `crates/rustyac-net/src/csp_motion.rs`: `CspMotion::new(build)` at the join (RESET off
until the settings arrive, as CSP's byte is 0 until its reader runs), `read_settings` on the welcome's
`$CSP0:` options (`online.rs`), `add` in place of the game's add in `NetSession` (`session.rs`), only
with `--csp`. Without `--csp` the session calls the game's add as before.

* **sinf / cosf.** CSP's statically linked `sinf` / `cosf` (0x181dc7c90 / 0x181dc75f0) are a third AMD
  libm version (not msvcr120's code, not this PC's `ucrtbase.dll`). `csp_oracle --maths`
  (`CSP_ORACLE_MATHS=sincos`, at the game thread's MXCSR) ran them over all 2^32 inputs: **0 differ**
  from `f32::sin` / `f32::cos` (the static UCRT's), **0 differ** from MSVCR120's. So the port uses
  `rustyac_math::sinf` / `cosf`, which the browser has too.
* **rustyAC's own guard stays** (checked again in the resume session). rustyAC's client drops a state
  with any value that isn't finite before any add (`Client::on_datagram`), with `--csp` and without.
  The game (and CSP, which lets a NaN heading and `-inf` through) passes them into the game's add.
  Rule 16 would copy that if a test could show rustyAC can't crash on it, and no unit test can. A
  remote car's state goes on past the session into the physics body and its collider, the track's
  ray cast for the car's height, the renderer, the track-map app and the sound. A test of the session
  and physics leaves the rest unchecked, and nothing has measured what the game itself does with such
  a car. It is reachable: AssettoServer forwards a client's `0x46` bytes unchecked. Kept until a
  capture shows the game's outcome and a whole-game run shows rustyAC survives it. (The game's own
  sound code already refuses non-finite 3D positions; `rustyac-audio` ports that check.)

**Proof** (`csp_oracle --net-hook <file>`, `tools/csp_oracle/src/nethook.rs`). In the oracle process,
CSP's hook (with the game's add behind it: CSP had detoured the mapped `acs.exe`'s add, `e9` at its first
byte, and its trampoline is the original) and `CspMotion::add` get the same arrivals. Every add compares as
bits: the measured interval, the body matrix, the error vector, ping, QoS, `isDisconnected`, the last
screen position and the three 0x88-byte states. Four runs: `RESET` and the raw interval off/on. After the
input come made-up states: every drop case (inf, −inf, NaN, ±MAX in each of the nine values), the teleport
bit, a 60 m jump, sequence steps of 20 and 250, a 2 s and a 6 s gap, and a reconnection. States that
aren't finite (which rustyAC's client never passes) have only the drop test compared, against CSP's
@ 0x18061e750.

| Input | States | Adds per run | Drop test | 4 runs |
|---|---|---|---|---|
| `re/gold/net/tapes/as_spa.nettape` (NH-1, `'H'`) | 26,414 | 26,484 | 27 / 27 | **IDENTICAL** |
| `taskNH7/cap/udp.log` (Super's real CSP capture, `AB 03`) | 33,688 | 33,758 | 27 / 27 | **IDENTICAL** |

The first try compared the hook's return value too. The game's add is `void`, so CSP hands back whatever
is in `al`; that word is no longer compared, and a dropped state shows as unchanged states instead.

### NH-5.2 AI slot jumps (part 2)

**The premise needs a correction:** with AssettoServer's settings, **CSP does not snap a slot jump**.
`RESET` is off (no `CUSTOM_MOTION`, build 2651 < 3266), so the hook snaps only a disconnected car. A
jump goes through the game's own add and step, exactly as without CSP. The 50 m snap needs a server that
sends `CUSTOM_MOTION = ..., RESET` or a `MinimumCSPVersion` of 3266 or more.

**Checked** with `crates/rustyac-net/examples/csp_jumps.rs`: the golden's local car
(`as_spa_net_watch.netgold`) on a tape, replayed on rustyAC's port with its physics and remote-car steps,
three ways. A jump is a new state 50 m or more from the one before. Each is measured after the step it
arrived in:

| Tape | Way | Jumps | History snapped | Drawn > 10 m from the new state (worst) | Nearer the old place | Collider apart | Heading > 5° off (worst) | Stuck |
|---|---|---|---|---|---|---|---|---|
| `as_spa.nettape` (`'H'`, 330 s) | game's add | 49 | 0 | 8 (31.0 m) | 0 | 0 | 38 (158°) | 0 |
| | CSP, AssettoServer's settings | 49 | 0 | 8 (31.0 m) | 0 | 0 | 38 (158°) | 0 |
| | CSP with `RESET` | 49 | 49 | 0 (0.1 m) | 0 | 0 | 0 (0°) | 0 |
| `taskNH7/join/nh7.nettape` (`--csp`, `AB 03`, 330 s) | game's add | 126 | 0 | 23 (32.0 m) | 0 | 0 | 107 (158°) | 0 |
| | CSP, AssettoServer's settings | 126 | 0 | 23 (32.0 m) | 0 | 0 | 107 (158°) | 0 |
| | CSP with `RESET` | 126 | 125 | 0 (9.6 m) | 0 | 0 | 1 (7°) | 0 |

* **No car is drawn across the map** either way: the drawn car is never nearer the old place than the
  new one. The game's own rule snaps the drawn position on any correction of 3 m or more. What's left in
  the game's way is an **overshoot of up to 32 m** for a step or a few: the projection uses the
  acceleration between the old state and the new one, which is a velocity jump over 54 ms. The heading
  turns over from the old car's (the 0.1 lerp of `getSmoothBodyMatrix`). That is what the game shows, and
  CSP with these settings too.
* With `RESET`, the history is the new state, so there is no acceleration and no overshoot. The heading
  starts at the state's. That checks that CSP's matrix is the game's orientation (worst 7°, from the
  first step's turn). One jump of 126 wasn't snapped: the car was drawn within 50 m of the new state, and
  CSP measures from the drawn car.
* **The collider jumps with the car** (body within 1 m of the drawn car after every jump), and **no car
  got stuck**: no five-second window where the states moved 20 m and the drawn car under 1 m.
* "The NH-7 capture" here is rustyAC's own `--csp` run on the same server (`nh7.nettape`). Super's real
  CSP capture is a relay log, not a rustyAC tape, so it was used in NH-5.1 (the hook in process), where
  the oracle counted 116 jumps of 50 m, 110 snapped with `RESET` and 0 without. The oracle runs no step,
  so its "50 m" is from the last snap: the stepped counts above are the ones to quote.

### NH-5.3 The format text (part 3)

`crates/rustyac-net/src/custom_update.rs` replaces NH-7's hard-wired layout (the shortcut in `datagram.rs` is
gone). `Format::parse` follows CSP's parser, and `Reader::decode` follows its reader. With `--csp`, the welcome's
`[EXTRA_DATA] CUSTOM_UPDATE_FORMAT` builds the client's reader (`online.rs`). Without the key there is no reader
and `AB 03` is not read, as in CSP: its handler is registered only after a parse.

**The parser** (@ 0x180d77360, called by @ 0x180d78cf0 from @ 0x180d78a20):

* The text is split on `\n`, and each line is trimmed (space, tab, CR) and dropped when empty. Everything from
  `#` on is cut, and the rest is split on `:` (empty parts kept, each trimmed).
* `packet:` starts a packet. `group:` (a count byte, then that many records) and `single:` (one record) start
  an entry of the newest packet. `skip: n` **ends** the entry and adds n bytes before the next one. A field
  line before any entry is an error.
* Fields: `sessionID` and `pakSequenceID` take one byte, `timestamp` and `statusBytes` four (@ 0x180d754c0 /
  0x180d75620). Only `-` or that one type (`byte` / `uint`) may be named. `pos`, `rotation` and `velocity`
  (@ 0x180d764d0) default to `float3`; the others are `half3` and `ushort3` / `short3` (6 bytes) and
  `char3` / `byte3` (3). Every other number (@ 0x180d75820) defaults to `byte`; its types are `float`, `half`,
  `int`, `uint`, `short`, `ushort`, `byte`, `char` and `pbyteNM`. `padding: n` leaves n bytes. **A name CSP
  doesn't know is passed over and takes no bytes.**
* Modifiers (comma items after the type): `*k` / `/k` multiply / divide both the scale and the offset, and
  `+k` / `-k` move the offset. `tyreAngularSpeed` (numbers only) turns on AC's wheel-speed curve. k is read
  by CSP's own number reader (@ 0x1815d5b90). It isn't correctly rounded: the digits build a double as
  `whole × 10 + d` and `fraction += d × 0.1ⁿ`, then `× sign`, then `× 10^e` by squaring (@ 0x1815d58a0).
  Then it goes to float. An empty k is 1 (`*`, `/`) or 0 (`+`, `-`).
* `skip` / `padding` numbers: `0x` hex or decimal (no digits: -1); a negative one is an error.
* **The `pbyte` quirk:** CSP accepts `pbyteNM` only when the spec has exactly **seven** comma items (it tests
  the item count where it means the word's length). N is 1, 2 or 4, and M < 8 / N. `pbyteN0` takes a new
  byte, and `pbyteNM` with M > 0 reads the byte before. The value is `(b >> N·M) & (2ᴺ − 1)`. Ported as it is.
* After the text: no packet is "No valid definitions found", and an entry without `sessionID`,
  `pakSequenceID` or `timestamp` is an error. **Any error** is caught by @ 0x180d78a20 (its catch @
  0x181e70050 logs "Failed to initialize: …"). The old reader was already cleared, so no `AB 03` is read.
  rustyAC puts the same line in the console (`csp: Failed to initialize: …`). Every error text is CSP's.

**The reader** (@ 0x180d77280 → 0x180d788a0 → records @ 0x180d76dd0):

* With more than one packet, the datagram's first byte after `AB 03` picks it. CSP doesn't check the
  index (it reads past its list), so rustyAC drops such a datagram (marked shortcut, a game fault). Each
  entry: skip, then the count byte (`group`), then the records. A short datagram stops with "Unexpected end",
  and the records before it stay read.
* A record starts from **the slot's last stored state**, so a field the format leaves out keeps its last
  value. Each named field is `(float)raw × scale + offset` (`mulss`, `addss`), then the wheel-speed curve.
  Ping, gear and rpm go through `cvttss2si` (rpm then clamped to 0..65535). The time stamp is read as a signed
  `int`, and the status bits are copied raw. The stored copy is replaced only when the time stamp is
  newer (it starts at 0).
* `half` uses CSP's tables. They give IEEE binary16 for all 65,536 halves (`taskNH5/half_check.py`), so the
  port converts directly.
* `brake` / `clutch` go into the car object (+2380 / +2384), not the state. They are parsed (so the layout
  is right) but not applied (marked shortcut: no known server sends them). CSP also sets a byte at +396
  of the car before each add; nothing in rustyAC reads it.
* Not ported: CSP fills a slot's car pointer once, at parse time, and skips records for slots without a
  car. rustyAC keeps a state for any slot and lets the session ignore unknown slots.

**Proof:**

| Check | States | Result |
|---|---|---|
| Fresh `--csp` join on the CSP-default AssettoServer (`taskNH7` kit, `CAP=proof3`, 330 s), the reader built from the welcome's own text: relay bytes decoded by `ab03.py` vs rustyAC's `--net-arrivals` (`cmp.sh`) | 23,110 = 23,110 | **IDENTICAL**, no parse error |
| NH-7's proof tape (`join/nh7.nettape`, NH-7's 21,222 states) through `csp_jumps --csp` with the parsed AssettoServer text, 3 modes | 21,222 | output **byte-identical** to NH-5.2's (`jumps_nh7.txt`: 126 jumps, every count) |
| Unit tests (`custom_update`): AssettoServer's layout (offsets, scale / offset bits, the first `AB 03` of Super's capture field by field), a **made-up layout** (two packets with the selector, `skip: 0x2`, a `single`, padding, `half3` / `short3` / `half` / `char` / `float` / `int`, an unknown name, a left-out field keeping its value, a short datagram, an unknown packet), CSP's error texts, the number reader, halves, `pbyte` | | 6 tests (NH-7's `custom_update_record` moved here) pass; `rustyac-net` lib 29 / 29 |

The arrivals recorder (`join.rs`) reads the format from the welcome the same way. `csp_oracle --net-hook` and
the `csp_jumps` example use the AssettoServer text (`custom_update::ASSETTO_SERVER`, kept for tools and tests),
because their inputs come from that server.

### NH-5.4 Checks

* `cargo test -p rustyac-net --lib`: 24 pass (`csp_motion`'s two new). Clippy `-D warnings --all-targets`
  clean on `rustyac-net` + `rustyac-game` and on `tools/csp_oracle`.
* `run_all.sh --quick net`: **20 / 20 IDENTICAL** (`as_spa` included; 5 min 15 s after waiting for the
  main folder's proof lock). Without `--csp` the session's add is the game's, as before.
* Skipped: the other areas, because only `rustyac-net` (its session add and a new module) and the online
  join of `rustyac-game` changed, and nothing outside `--csp` reaches the new code.
* **Wasm:** not checked. This PC's toolchain has no wasm std (NH-7). `csp_motion` is plain Rust, and its
  maths is `rustyac_math`'s, which the browser build already uses.

**Part 3 and the resume items** (resume session):

* `cargo test -p rustyac-net --lib`: **29 / 29** pass (6 in `custom_update`). Clippy `-D warnings --all-targets`
  clean on `rustyac-net` + `rustyac-game`, on `rustyac-web` (native), and on `tools/csp_oracle`.
* `run_all.sh --quick net`: **20 / 20 IDENTICAL** (`as_spa` included, 9 min 26 s with the main folder's
  oracle running). Without `--csp` nothing changed: no reader is built and `datagram::decode` is as before.
* The live join (§NH-5.3) ran on the exe from before the last `online.rs` change, which moves `read_settings`
  and the reader's build out of the `$CSP0:` branch. AssettoServer always sends `$CSP0:`, so that run took
  the same path. Not rerun.
* Skipped: the other areas (only `rustyac-net`'s `AB 03` read, the online join's `--csp` welcome and the
  arrivals recorder changed); `csp_oracle --net-hook` (its decode is now the parsed reader, whose output on
  the capture's server text equals the old layout's: the 21,222-state replay above; and the main folder's
  C5k oracle was running).
* **Wasm:** not checked (no wasm std on this PC, no `rustup`). `rustyac-web` changed one argument, and
  `custom_update` is plain Rust; its clippy passes natively.

### NH-5.5 For NH-3 / NH-4 / NH-6 / NH-8

* **NH-6 (Lua):** nothing new. The server's `[EXTRA_TWEAKS]` / `[CUSTOM_PHYSICS]` keys are listed above
  (from the reader @ 0x1805596e0) for whoever reads the rest of them.
* **NH-3 / NH-4 / NH-8:** nothing new.
* **Later:** CSP's body-matrix smoothing (`SMOOTH`, @ 0x18061cac0: the measured interval × 2.5 as the
  fade time, a slow-speed blend near a resting car) is the other half of `CUSTOM_MOTION`. It's off on
  AssettoServer by default; port it when a server sends `SMOOTH`.

## NH-3: `AB 02`, colour changes, collision updates (done; the repaint moved to phase 4)

Scratch `re/scratch/taskNH3/` (git-ignored). `dwrite+0x…` addresses are build 4305's.

### NH-3.1 `AB 02`: what CSP does, and rustyAC

**CSP.** The TCP table's handlers are registered only online (dwrite+0x155cb37: 2, 4 a notice of two
strings, 5 the kick reason; WeatherFX adds 6, type 7 is the car swap). `AB 02` is dwrite+0xf432e0: for the
car whose slot matches (the player's own from `ACClient`, the others' from their net car) the second byte
sets (not 0) or clears **bit 0** of the car's label flags. Nothing else clears it: not a disconnect, not a
new driver. A slot without a car is passed over.

The flags have four detours as readers, all through dwrite+0xb2b130: it takes every car that is connected
(`carNode->isActive`, what `CarAvatar::isConnected` 0x1400d8b40 returns) and has any flag set, sets `isActive`
to 0, lets the game's function run, and puts it back to 1. So inside these four, and nowhere else, the car
counts as **not connected**:

| Detour | Game function | What the player sees |
|---|---|---|
| dwrite+0x5aca40 | `DriverNameDisplayer::renderHUD` | no name tag |
| dwrite+0x69bf10 | `TrackMap::render` | no dot on the track map |
| dwrite+0x54f480 | `ProximityIndicator::renderHUD` | no red arrow for a car within 10 m |
| dwrite+0x5062a0 | `OverlayLeaderboard::renderHUD` | no place on the bottom strip |

The last two go beyond the server's description (§3). The **car itself stays drawn, heard and solid**, and
the leaderboard, the "Realtime" app, `connectedCarsCount` and everything else count it as before. That
answers "the exact meaning of CarVisibility on CSP's side" (§"Not done").

**rustyAC** (`--csp`): `rustyac_net::csp::CarLooks` keeps the slots, `CarView::labels_hidden` carries it, and the
same four widgets read `connected` and not hidden. Other writers of the flags, not ported because no
message here sets them: bit 1 `[EXTRA_TWEAKS] SHOW_DISCONNECTED`, bit 2 Lua's, and for bit 0 race.ini
`[CAR_n] _EXT_HIDE_LABELS` and the welcome's `[SPECIAL_CARS] HIDE_LABELS` (a list of slots). Other readers, CSP's
own: `ac.StateCar.isHidingLabels` (NH-6), the replay stream `hideLabelsFlags`, a priority list
(dwrite+0x1113e60) and three CSP apps (dwrite+0x969f38, +0x99e3e1, +0x9a0041, not identified).

### NH-3.2 Type 15000, the colour

**CSP reads it** in dwrite+0xf3fdea, on the main thread (a message from another thread is queued to it):

* exactly 4 bytes, else it logs "Size for type 15000 does not match" and reads nothing;
* the sender becomes a car number: 255 (the server) is -1, the player's own slot **and a slot without a car**
  are 0. Both 0 and -1 are passed over, so no server colours the player's car this way;
* four zero bytes: the skin's own paint again (red = -1). Anything else: R, G, B, each × 0.003921569
  (`0x3b808081`). **The alpha isn't used** (it only tells black from "no colour");
* the colour goes into **channel 0** of 32 (MAIN). Type 15007 sets the other channels; AssettoServer doesn't
  send it. Equal R, G, B: nothing happens.

**When:** AssettoServer sends it each time the viewer is shown another AI state in the slot, or the same one
respawned (`EntryCar.cs:271-285`), so a slot's colour changes together with its jump.

**`AiEnableColorChanges` is not a config key.** It is bit `0x10` of the slot's driver options, packed behind the
**skin**: `SKIN=00_classic_red/ABAH` (base64 of `00 10 07`: version 0, the options, options ^ 0x17).
**rustyAC refused to join such a server** ("that is no folder's name"). CSP cuts the skin at its first `/`, online
only (dwrite+0x110dc50), and reads the options (dwrite+0xf37240). With `--csp`, rustyAC now cuts it too
(`csp::split_skin`); the eight option bits are not read.

**What CSP paints** (decoded; **not ported**, see "Resume here"):

1. The first colour a car ever gets makes CSP walk the car's nodes below the body node (dwrite+0xb2ff40: each
   child first its own children, then itself if it is a mesh). Every material with a `txDetail` texture has
   that texture's **file name** (after the last `:`, `\` or `/`) tested against the seven filters of
   `extension/config/data_paintable.ini [CAR_PAINT_FILTERS]` in the order MAIN, SECONDARY, ROOF, RIMS, CALIPERS,
   ROLL_CAGE, INTERIOR; the first that matches is the material's channel. Its
   original texture is kept. The walk is done once.
2. Each channel has one paint (dwrite+0xb22070), made from the **first** material's texture. Either side 16 or
   less (or no texture): a 1x1 RGBA8 dynamic texture. Larger: an RGBA8 render target of the same size with
   mips. The Miata, the 1M and most Kunos cars have 512 x 512 ones, so **the second is the usual one**
   (`paint.txt`: the survey of the 210 installed cars).
3. Each component becomes `min(c, 1) × 0.9 + 0.05` (a negative one 0.05; a negative red: back to the original
   texture). The 1x1 texel is `(int)(c × 255)`, alpha 255 (dwrite+0xb223d0).
4. The render target is drawn with `custom/accCarColorize_ps.fxo` (in the DLL's first zip under a hashed name;
   `__packed_data.ini [FILES]` of that zip maps the names) and a full-screen triangle, the colour in `cb10`,
   the original in `t0`, then `GenerateMips`. The shader keeps the original's pattern: it compares each texel's
   luma with that of the smallest mip (LOD 20), darkens the colour where the texel is darker, and lightens
   it towards white where it is brighter. Sampler `s5` not settled.
5. Each material of the channel gets the painted texture (or its original back), the car's skin counter goes
   up, and Lua gets `customCarColor` (NH-6).

**rustyAC** (`--csp`): reads the message and keeps the colour (`CarLooks::paint`, equal to CSP's), with
`paint_tone` and `paint_texel` ready. **It isn't painted yet**: the console line says so.

### NH-3.3 `AS_CollisionUpdate`: waits for NH-6

CSP has **no native handling**. The dispatcher (dwrite+0x5640c0) puts a type 60000 message into a queue by its
`u32` key, for the script that made an `ac.OnlineEvent` with that key. `assettoserver.lua` is what applies it
(`physics.disableCarCollisions(sender.index, not enabled, true)`). Since C6 the Lua host runs **car physics** scripts;
the online-script kind, `ac.OnlineEvent` and that native are NH-6's. A native stop-gap would be a guess at the
native's rules, so there is none: rustyAC reads the event, says it in the console and changes nothing.
It matters little for traffic: **no AI slot ever gets one**. The server sends it only for a *player's* slot, on
an admin's `/noclip` (minimum CSP 3424) or for 10 s around a car reset (`EnableCarReset`).

**The event key. Correction to §2:** it isn't the XXH3-64 CSP uses elsewhere but **XXH3 as it was in xxHash
0.7.0** (dwrite+0x1647cd0: additive folds, a 29-bit avalanche, the key as 48 `u32`). Ported from CSP's function as
`csp::event_hash` / `event_key`. `AS_LuaReady` `0x46A6F13C` and `AS_ApiKey` `0x27612FAB` (the two keys of NH-2.1's
capture, whose rule was `[interp]` there) come out exactly; `AS_CollisionUpdate` is `0x6386E4DD`.

### NH-3.4 Proofs

`csp_oracle … --net-cars` (about 10 s): CSP's own functions in process on made-up cars, against
`rustyac_net::csp`, 2,000 random messages:

| Check | Cases | Result |
|---|---|---|
| event hash, every length 0..3000 (dwrite+0x1647cd0) | 3,001 | IDENTICAL |
| `AB 02` (dwrite+0xf432e0): all six cars' flag after each message | 5,916 | IDENTICAL |
| what `isConnected` gives inside each of the four detours, and after it | 4 × 986 | IDENTICAL |
| type 15000 (dwrite+0xf3f020): sizes 3..5, unknown / own / server's sender, zero and black | 6,084 | IDENTICAL |
| the painted texel (dwrite+0xb223d0), every byte value | 1,000 | IDENTICAL |

Broken on purpose (four one-line changes: the clearing, the scale, the tone, the hash), all eight lines say
DIFFERENT. That the four widgets read `isActive` as "connected" is the gui area's proof.

**The wire** (`kit.sh kit 100`: the server with the colour option on the four traffic slots, rustyAC `--csp`
headless, 100 s): the relay's TCP bytes split by `cmp.py` against rustyAC's console lines: 41 frames, 5 `AB 02` and
36 colours, **IDENTICAL**. No `AS_CollisionUpdate` (it needs an admin's chat line).

**Vanilla unchanged** (2026-11-30): `run_all.sh --quick` 271 of 271 IDENTICAL (14 areas, 1 h 29 min; 2 expected skips
in csp), then the whole net area 96 of 96 IDENTICAL. `cargo test -p rustyac-net --lib` 30 of 30. Clippy `-D warnings`
clean on `rustyac-net`, `rustyac-gui`, `rustyac-game`, `rustyac-web` (native) and `csp_oracle`. Wasm clippy not run: no wasm
std on this PC.

### NH-3.5 How to rerun

* `csp_oracle.exe re/csp/fakeac <new run folder> re/scratch/taskC1/cfgC --net-cars`
* `sh re/scratch/taskNH3/kit.sh <label> <seconds>` with a fresh `bin/rustyac.exe` (full path: `re` is a junction), then
  `python -I cmp.py cap_<label> join/<label>.log`. `srv.sh` alone is the server for real AC; it writes `cap/`.
* `shader.py`, `dis.py`: the DLL's first zip and its shaders' listing (to the screen only).

### NH-3.6 For NH-4 / NH-6 / NH-8

* **NH-6:** `AS_CollisionUpdate` with the other events (`csp::event_key` is the key), `ac.StateCar.isHidingLabels` (any flag
  but bit 1) and `customCarColor`. The options byte behind a skin.
* **NH-4 / NH-8:** nothing new. `AB 01` is still only logged; the ticket field untouched.
* **Other CSP modes of the same paint:** type 15007 (more channels), the chat app's own colour picker.

### NH-3.7 Resume 1 (2026-12-03): Super's capture, and the size of the repaint

**The capture.** Super joined from Content Manager on 2026-12-03 (BMW 1M, Spa, "rustyAC NH-3 local (colours)", CSP 4305,
Pure off), about 15 minutes. The relay wrote `re/scratch/taskNH3/cap/`; CSP's and AC's logs were copied to
`cap1203/` before anything started AC again. `python -I cmp.py cap` lists the frames (`cap1203/frames.txt`). CSP logs
none of the three messages when it handles them (its handlers have no log line except the size error), so "what CSP
logged" is checked through what is there and what isn't:

| Message | The relay (server to CSP) | CSP's log | Agrees? |
|---|---|---|---|
| `AB 02` | 5 frames at the join (relay 204.197 s): slot 0 (Super's) shown, slots 2-5 (the four Miatas) hidden | no line, as decoded; the session's features (`SLOT_INDEX`, `CLIENT_MESSAGES`, `CUSTOM_UPDATE`…) as NH-2 | yes, as far as a log can say |
| type 15000 | 231 frames from 204.364 s to 1096.353 s: slot 2 61, slot 3 45, slot 4 52, slot 5 73; all 4 bytes, alpha 255, none `0 0 0 0` (no "back to the skin") | no "Size for type 15000 does not match": all 231 have the size CSP reads | yes |
| `AS_CollisionUpdate` (type 60000, key bytes `dd e4 86 63` = `0x6386E4DD`) | 3 frames, slot 0: off at 398.585 s, on at 408.527 s, off at 516.458 s, each 2-130 ms after Super's chat line `/noclip true`, `/noclip false`, `/noclip true` (relay 398.456, 408.506, 516.456) | `SCRIPT_10-assettoserver.lua` loaded, the script that applies the event (§NH-3.3); no Lua error | yes |

Two chat lines gave **no frame**, as AssettoServer's code says they should: the first `/noclip true` (339.9 s) came before
`/admin` worked (the first `/admin` sent the literal placeholder and was refused), and `/noclip enabled` (510.3 s) isn't a
boolean. The key computed by `csp::event_key` from the layout is the one on the wire.

**What the capture can't show.** CSP saved four screenshots (21:32:45-57, Documents `screens/`, after the `AB 02` frames), but
CSP's screenshot renders without the apps (log: "Making a shot: 24 samples"), so no name tag, map dot or leaderboard row is in
them, hidden or not. There are none of the Miatas' colours (step 4 of the capture wasn't done). So the `AB 02` effect on screen
and the colours on the cars are checked only by the in-process proof of §NH-3.4, not by this capture.

**The repaint, decoded further** (build 4305):

* **The filters** are loaded once (dwrite+0xb22780) from `data_paintable.ini [CAR_PAINT_FILTERS]`, in the order MAIN, SECONDARY,
  ROOF, RIMS, CALIPERS, ROLL_CAGE, INTERIOR; a missing key leaves an empty slot that matches nothing. The value becomes a matcher
  through **CSP's general filter code** (dwrite+0x35b2b0 → +0x11ee560, one item per comma-separated part), the same code every
  CSP config uses to pick nodes and materials, not something of the paint's own.
* **One item** (dwrite+0x15cdf10, called with case-insensitive on): `` `…` `` (at least two characters, a backtick at both ends) is a
  `std::regex`, cached by its hash; `<?…>` at the start carries options (an `I` turns case-insensitive on, already on here) and the
  rest is the pattern; anything else is a **glob** (dwrite+0x15cf890): `?` is any run of characters (none included), every other
  character must match, ASCII letters case-folded, trailing spaces and tabs of the **name** ignored (not of the pattern). So
  `rim_colo?r.dds` takes `rim_color.dds` and `rim_colour.dds`. The list and `{…}` expression code (dwrite+0x14ae170 and its
  neighbours +0x14adc90, +0x14adf20) is not read yet.
* **The walk** (dwrite+0xb2ff40): children first for node types below 5, meshes are type 15; a material seen again (two meshes
  sharing it) keeps the channel and original texture it got first; a channel's paint (dwrite+0xb22070) is made at its first
  material.
* **The draw** (dwrite+0xb2fcd0, inside a state save/restore, dwrite+0x123b3e0): the paint's render target is bound
  (dwrite+0xbc4d60), CSP's cached blend state (with a blend factor only when a global asks for it), rasterizer state and
  depth-stencil state are set (all three made at CSP's render start-up, not here), `t0` = the original texture (dwrite+0x11e6910),
  CSP's full-screen vertex shader, `accCarColorize_ps.fxo`, `cb10` = the three tone values, the full-screen draw
  (dwrite+0x1238aa0), then `GenerateMips` on the paint's view. **Sampler `s5` isn't bound here**: the shader samples with whatever
  sampler CSP's frame set-up left in slot 5. Which one that is, and the three states' descriptions, are in CSP's render start-up.

**Why the repaint isn't ported in this resume.** It is much bigger than the 0.7 session written in "Resume here" (rule 32):

1. **CSP's filter code, all of it** (glob, options, `std::regex` with MSVC's ECMAScript rules, lists, `{…}` expressions) with a
   proof in process: `csp_oracle` can run CSP's own matcher on every installed car's `txDetail` names and on made-up ones without a
   GPU. About **0.5 session**. It is shared code, so C6's configs gain from it too.
2. **The draw on rustyAC's side**: the three states and `s5` from CSP's render start-up, the shader from the player's own
   `dwrite.dll` (D3D11; kgl's wgpu backend through `rustyac-dxbc`), the 1x1 paint, `GenerateMips`, `CarLooks` through `CarView` to the
   car's materials, the console line removed. About **1 session**.
3. **The proof the amendment asks for** (CSP's own repaint against the port's, in process): **no oracle has CSP's renderer.**
   `csp_oracle` stops on purpose at `D3D11CreateDevice` (Task C1: CSP is loaded for its physics and Lua, with no device), and
   `render_oracle` runs `acs.exe`'s renderer without CSP. CSP's repaint reads a dozen globals that only its render start-up fills
   (the device and context, the state cache, the shader pack loader, the constant-buffer setter at dwrite+0x2805060, the full-screen
   vertex shader); setting them by hand would copy into the oracle the very values the proof should test. The honest path is to let
   CSP start its renderer on a real (headless) device inside `csp_oracle`: a spike of its own, about **2-3 sessions**. It isn't
   impossible, only big; without it the only other proof is screenshots, which the amendment rules out.

Total: about **3.5-4.5 sessions**. Nothing more is needed from Super for any of it.

**online.md's addresses.** The rows NH-3 touches now give build 4305's: the two message hooks (UDP dwrite+0x564a20, TCP
+0x565b40, with the car swap inline in the TCP one), the two 256-entry tables (UDP `0x1827fafb8`, TCP `0x1827fc7b8`, registered by
+0x5648a0 / +0x564920), the size check (+0x567230) and the client-message dispatcher (+0x5640c0). Every other address in
online.md is still the older build's: for NH-4, §1.1-1.3 (the feature flags `0x1826950d0…`, the welcome reader 0x566030 / 0x566ac0,
the extra-rules globals), §1.4 apart from the envelope (the `'H'` fix 0x5709d0, `$CSP0:` 0x574460, the arrival stamp
`0x18268ff28`), §1.5 and the hook table (§2) apart from the two message hooks, the function list (§3) and the decompile requests.

**Checks.** Docs only: no build, no proofs (rule 21). `run_all.sh --quick` and the net area weren't run: no code changed since the
2026-11-30 runs of §NH-3.4, so they would prove nothing new (rule 31).

### NH-3.8 Resume 2 (2026-12-03): CSP's shared string filter

Decision (the lead chat): the CSP-renderer spike opens **phase 4** (every CSP visual task needs CSP's renderer in an oracle),
and the repaint (§NH-3.7 items 2-3) goes there with it. Until then `--csp` traffic keeps its skin colours (a known gap in
`online.md` §1.10 and `docs/releases/next.md`). This resume ported the filter the repaint will use.

**What CSP does** (build 4305, `rustyac_physics::csp::filter` and `csp::std_regex`): `data_paintable.ini [CAR_PAINT_FILTERS]`
(dwrite+0xb22780) gives each of the seven keys to CSP's **general filter** (dwrite+0x35b2b0 → +0x11ee560 → +0x14ae8a0), the code
every CSP config uses to pick things by name:

* **Items** (the INI's comma list, widened to UTF-16) are OR-ed in order. An item of more than two characters in `{…}` is an
  **expression** (dwrite+0x14ae770); any other is one pattern, kept as it is.
* **Expressions** (dwrite+0x14ad940 down to +0x14ae170): `|` or `,` (OR) over `^` (XOR, CSP's `node_nor`) over `&` (AND) over any
  number of `!` (NOT for an odd count) over `( … )` or a pattern. A pattern ends at an operator, at the end, or at `)` followed by
  one of those (dwrite+0x14ae0f0); `"`, `'` and `` ` `` quote (an operator in quotes is text; a different quote inside switches
  the quote). Spaces (space, tab, line feed) around a pattern go, those inside stay; `"…"` and `'…'` lose their quotes, `` `…` ``
  keeps them. A missing `)` is no error; what can't be read is dropped.
* **A pattern** (dwrite+0x15cdf10): `` `…` `` is a `std::regex`; `<?…>` in front carries options (`I`: ignore case; a `<?`
  without `>` is plain text); anything else is a **glob** (dwrite+0x15cf890): `?` is any run of characters (none included),
  ASCII letters fold when ignoring case, the name's trailing spaces and tabs (not the pattern's) are ignored. The paint walk tests
  with ignore-case on. `node_match`'s `kind:` prefix and flags are for scene-node tests, not string tests.
* **The regex** is MSVC's `std::wregex`, ECMAScript, case counting (dwrite+0x15cf630, kept 62 by hash), tested with
  `regex_match` + `match_any` (dwrite+0x103c080: the whole name). MSVC's matcher, read from CSP's copy (`_Match_pat`
  dwrite+0x4fd1e0, `_Do_if` +0x4fedc0, `_Do_rep` +0x4ff000, `_Do_rep0` +0x500cc0, the loop walk at the end of +0x4f2050), differs
  from ECMAScript where it matters: `^` / `$` also hold at a line feed; `.` excludes `\n`, `\r`, U+2028 and U+2029; `\b` uses
  ASCII word characters but `\w` / `\d` / `\s` use the Unicode tables (`\d` takes ², ³, ¹ and other scripts' digits); a
  back-reference only to a group already closed (else the constructor throws); entering group *n* forgets groups *n* and up,
  and a loop alone forgets nothing; a failed negative look-ahead leaves what it captured; after an empty iteration the required
  ones left count as done, and past the minimum greedy goes on only after an empty *first* iteration; a loop with no alternative
  and no loop in or around it (look-aheads apart) is MSVC's "simple" loop: its body takes its first way, and an empty iteration
  ends it. The three class tables are CSP's answers on every code unit, as ranges in `std_regex.rs`.
* **Ported but unproven** (log lines name them): a pattern `std::regex` refuses (CSP throws `regex_error`; what its caller does
  then isn't read) and past MSVC's step and depth limits (it throws `error_complexity` / `error_stack` at its own counts; the
  port's step limit isn't that count).

**Where C6's config code matches filters:** nowhere. INIpp's own `?` pattern (`inipp_lua::Pat`, used by `ac.INIConfig` lookups)
is a different CSP function (dwrite+0x1487ae0: bytes, case counting, a recursive search); it stays, and its shortcut can now be
replaced from that decompile (not done: not this filter). So no config changes, and the csp area's configs cases are the check.

**Proof** (`csp_oracle … --filters`, no GPU, a few minutes): CSP builds every filter with its own code (+0x14ae8a0, the items in its
heap) and tests every name through its own `wstring_test_args`; the port does the same:

| Check | Cases | Result |
|---|---|---|
| `\w`, `\d`, `\s`, `.` on every UTF-16 code unit | 4 × 65,536 | IDENTICAL |
| `data_paintable.ini`: CSP's own seven filters (+0xb22780) on the 5,849 texture names of every installed car's kn5 files | 40,943 | IDENTICAL |
| one pattern: globs, `<?…>` (closed and not), both flags | 160,000 | IDENTICAL |
| `{…}` expressions and lists (every operator, `!` runs, brackets, quotes, stray braces) | 80,000 | IDENTICAL |
| `std::regex` alone and inside expressions (groups, look-aheads, back-references, classes, anchors, every quantifier, lazy) | 120,000 | IDENTICAL |
| hand-made probes of MSVC's loop and capture rules (`probe*.txt`) | 41 | IDENTICAL |

A second seed (`CSP_ORACLE_FILTERS_SEED=987654321123`): all IDENTICAL. On the way, the stage caught every wrong guess (Unicode `\w`
for `\b`, ECMAScript's per-iteration capture reset, the empty-iteration rules, line-feed anchors), each fixed from CSP's own code.
Matches on the installed cars, MAIN to INTERIOR: 4, 38, 2, 4, 5, 0, 58 texture names.

**Rerun:** `csp_oracle.exe re/csp/fakeac <new run folder> re/scratch/taskC1/cfgC --filters`; `CSP_ORACLE_FILTERS_SEED=<n>`
another sequence, `CSP_ORACLE_FILTERS_DUMP=1` prints CSP's class ranges, `CSP_ORACLE_FILTERS_PROBE=<absolute file>` (lines
`item<TAB>name`) prints CSP's and the port's answers, `CSP_ORACLE_FILTERS_LAST=1` prints each regex before CSP builds it (a pattern
`std::regex` refuses aborts the run).

**Checks** (2026-12-04): `run_all.sh --quick`, 14 areas, 1 h 19 min: **274 of 275 IDENTICAL**, 0 errors, 0 skipped, csp's 2
expected skips. The one DIFFERENT is csp `configs`: `acu_yasmarina` entry `457b0869` ("rustyAC loads no such cached file"). CSP
cached it in Super's game session of 2026-12-02 (a track config depending only on `conditions.ini`, a kind C6a-2c's track loader
doesn't make); no csp run had seen that entry since the quick runs of F1/F2 left csp out. Not from this change (no config code
touched); left open for the config loader's owner. The net area: 20 of 20 IDENTICAL in the same run. CM's `extension/internal/patch.lua`
and `user.lua` were there (written at the 2026-12-03 capture). `cargo test -p rustyac-physics --lib csp::` 20 of 20; clippy
`-D warnings --all-targets` clean on `rustyac-physics` (with `lua`) and `csp_oracle`. Wasm clippy not run: no wasm std on this PC.

## Resume here

**NH-3 is done**, except the repaint, which moved to **phase 4**: there, the CSP-renderer spike (CSP's renderer on a headless
device in `csp_oracle`, §NH-3.7 item 3, 2-3 sessions) comes first, then **"NH-3 repaint"** (§NH-3.7 item 2: the walk dwrite+0xb2ff40
with `csp::filter::paint_filters`, the two paints, `accCarColorize_ps.fxo` from the player's `dwrite.dll`, `s5` and the three states
from CSP's render start-up, D3D11 and kgl's wgpu backend; about 1 session), proven against CSP's own repaint on `cap/`'s colours.
The `data_paintable.ini` loader with the user's override folder (dwrite+0x158b000) goes with it.

NH-5 and the parts before it: nothing to resume. For later: `SMOOTH` (§NH-5.5), `brake` / `clutch` of a custom
format (§NH-5.3), and the non-finite guard (§NH-5.1).
