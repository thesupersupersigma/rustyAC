# CSP's car physics features: what is ported and what proves it (Task C7)

One row per feature CSP 0.3.2-preview2 (build 4305) adds to a car's physics or its data: the key or
switch, whether rustyAC ports it, and **what proves it today**. Written from `docs/csp/` (the surveys
`physics_config_and_api.md` 3.1-3.5, `physics_tyres_suspension.md`, `physics_powertrain_aero.md`,
`core.md`, `lua_host.md`), the port's code (`crates/rustyac-physics/src/csp/`, `crates/rustyac-ode/src/csp_*`)
and `acd_check --keys tools/csp_oracle/coverage_keys.txt` over this PC's install (61 extended cars, names
only, no values). State: branch `web` at Task C7 plus C5l Resumes 29-30 (on `master`, rows 35 and 38).

**Proof kinds**

- **case**: a case of the `csp` proof area (`tools/proofs/csp.sh`), run by `run_all.sh`.
- **session**: checked once in process by a C5l session (csp_oracle's break kinds feed the port the game's
  inputs and compare its outputs; runners under `re/scratch/taskC5l/`), not a proof case. The tyre
  ports are not wired into rustyAC's own drive yet, so this is the only proof they have.
- **forced**: the oracle sets a global or value so CSP takes the branch (rule "Port all of it", 3).
- **nothing**.

**Mod only** (⚠): the only cars that prove it are installed mods (BDC, VRC, RSS, pxw, No Hesi). When
Super's install changes, the proof goes with them. A not-ported row has no proof, so it is never ⚠; its
"set by" counts say which installed cars would need it.

**Size** (Task C4b-survey): the row's CSP code in instructions, static / calibrated, and the task that ports it; see "What is left, measured".

**tc_all**: in `tools/csp_oracle/testcars.py` (`everything`), or why not. "later" = not ported: the key
goes into `tc_all` with its port (a car with an unported feature on would only move the row's pin).

## The table

### Car: opting in, car.ini

| # | Feature | Key or switch | Ported | What proves it today | ⚠ | tc_all | Size: static / calibrated | Task |
|---|---|---|---|---|---|---|---|---|
| 1 | Extended physics (CSP's car record) | car.ini `[HEADER] VERSION=extended-N` / `extendedV2-N` | yes (`csp.rs`, `csp_core`) | case `words` on 15 extended cars, `refused off/csp`; case `words tc_all` (C7) | | yes | ported | |
| 2 | Explicit inertia, player's car | car.ini `[EXPLICIT_INERTIA] INERTIA` | yes (K2) | case `row tc_inertia lap` | | yes | ported | |
| 3 | Real mass / explicit inertia of remote cars | `REAL_MASS_ONLINE`, `[EXPLICIT_INERTIA]` on NetCarStateProvider (+0x61da90) | no | nothing | | no: online only | 573 / 300 | C4b-7 |
| 4 | Car's CSP gate and developer keys | car.ini `[_EXTENSION] REQUIRED_VERSION`, `RAIN_DEV`, `SCRIPT_INPUTS_REPLAY` | no | nothing (set by 50 installed cars) | | later | 0: no physics code (below) | - |
| 5 | Steering rack, power steering, FFB low-pass | car.ini `[CONTROLS] RACK_TRAVEL_LUT`, `POWER_STEERING_*`, `FFB_LOW_PASS_HZ` | no | nothing (set by 2) | | later | 12877 / 5700 | C8 |
| 6 | Centre-of-gravity shift, ballast | `CG_SHIFT`, `CG_OFFSET_DEFAULT`, `BALLAST_MASS` | no | nothing | | later | 1342 / 600 | C4b-7 |
| 7 | CSP's air density for an extended car | (the record; the track's altitude) | yes (`csp::air`) | case `air` (4 Kunos tracks) | | yes (any extended car) | ported | |

### Tyres: tyres.ini (ported in C5l, not wired into the drive yet)

| # | Feature | Key or switch | Ported | What proves it today | ⚠ | tc_all | Size: static / calibrated | Task |
|---|---|---|---|---|---|---|---|---|
| 8 | Tyre extension object | tyres.ini `[_EXTENSION]`: 21 keys (rays, slip / relax / VKM / CP-flex switches, CS multipliers, frequency), +0x8bc070 | yes (`tyre_ext`) | session BDC S14 (all defaults), VRC alpha 2026 (set by 7) | ⚠ | yes, all 21 off their defaults | ported | |
| 9 | Rim rate | suspensions.ini `[FRONT]`/`[REAR] RIM_RATE` | yes (`tyre_ext`) | nothing (set by none) | | yes | ported | |
| 10 | Survey keys 4305's loaders don't read | tyres.ini `[_EXTENSION] EXTENDED_RAYTRACING`, `RIM_SPRING_RATE`, `RIM_DAMPING_RATE` | no (not in +0x8bc070 or +0x8c0e40; C4b-survey found the reader: `RIM_SPRING_RATE`, `RIM_DAMPING_RATE` are read by +0x7edca0, the per-car `[_EXTENSION]` reader; `EXTENDED_RAYTRACING` has no text in the dll) | nothing (set by 49) | | later | 11927 / 5300 (with the readers) | C4b-1 |
| 11 | Generated rain tyres | automatic for slicks; `[_EXTENSION] GENERATE_EXTRA_TYRES` | yes (`tyre_gen`, `config`) | session BDC S14, VRC alpha 2026, every tc_* car, drm_aero (own rain) | | yes | ported | |
| 12 | Ice tyres (ICE-R, ICE-S) | CSP's ice gate (the track's, not a car key) | yes (`tyre_gen`) | forced (`CSP_ORACLE_ICE=1`) | | no: not a car key | ported | |
| 13 | An IR gravel compound skips the ice tyres | `TYPE_HINT=GRAVEL` | yes, `unproven:` | nothing: csp_oracle crashes in surfaces_fx.ini's loader on such a car | | no: crashes the oracle | ported | |
| 14 | Compound loader | tyres.ini compounds (+0x8c0e40, 137 keys, isTyreLegal) | yes (`tyre_compound`) | session BDC S14 x10, VRC alpha 2026, the tc_* cars; forced `CSP_ORACLE_ILLEGAL` | | yes | ported | |
| 15 | Self-aligning torque | `SAT_*` (7) | yes (loader) | session VRC alpha 2026 (set by 3 VRC) | ⚠ | yes | ported | |
| 16 | Combined slip | `COMBINED_FACTOR_1`, `_BRAKE_MULT`, `_LOAD_K` | yes (loader) | session VRC alpha 2026 (set by 3) | ⚠ | yes | ported | |
| 17 | Drop-off and falloff | `DROPOFF_FACTOR_*`, `FALLOFF_LOAD_K1/K2`, `FALLOFF_YSPEED_MULT`, `FALLOFF_*_CURVE` | yes (loader) | session VRC alpha 2026 (set by 7) | ⚠ | yes | ported | |
| 18 | Hysteresis | `HYST_*` (7) | yes (loader) | nothing (set by none) | | yes | ported | |
| 19 | Sidewall | `SIDEWALL_*` (10) | yes (loader) | session VRC alpha 2026 (set by 3) | ⚠ | yes | ported | |
| 20 | Relaxation length | `RELAXATION_LENGTH_MIN`, `_MULT_X`, `_SLIP_EXP`, `_SLIP_PEAK`, `_VERT` | yes (loader) | nothing (set by none) | | yes | ported | |
| 21 | Slip velocity and slip curves | `SLIP_CS_FACTOR_*`, `SLIP_CURVE_X/Y`, `SLIP_FREQUENCY_*`, `SLIP_VEL_*` | yes (loader) | nothing (set by none) | | yes | ported | |
| 22 | Camber and load | `CAMBER_LOAD_*`, `CAMBER_PRESSURE_LOAD_*_LAT`, `CAMBER_SPRING_MULT`, `DX_CAMBER_*` | yes (loader, `tyre_rate`) | session tc_thermal (`CAMBER_SPRING_MULT`), VRC alpha 2026 | | yes | ported | |
| 23 | Pressure | `PRESSURE_GROWTH_GAIN`, `PRESSURE_D_GAIN_X`, `PRESSURE_IDEAL_X_MULT` | yes (loader) | session VRC alpha 2026 (set by 2) | ⚠ | yes | ported | |
| 24 | Grip and load sensitivity | `GRIP_MULT_X/Y`, `LOAD_SENS_MULT_X/Y`, `FRICTION_LIMIT_LOAD`, `TEMPERATURE_SLIP_MULT` | yes (loader) | nothing (set by none) | | yes | ported | |
| 25 | Radius, angular spring, damping | `RADIUS_ANGULAR_K_2`, `ROLLING_RADIUS_MULT`, `SPRING_ANGULAR_K(_2)`, `ECU_CIRCUMFERENCE`, `STRETCH`, `FLEX_GAIN`, `DAMP_*` | yes (loader) | session VRC alpha 2026 (set by 50, 42 of them No Hesi cars no session ran) | ⚠ | yes | ported | |
| 26 | Wear and blankets | `WEAR_RATE`, `WEAR_MU_K`, `OVERRIDE_BLANKETS_TEMP`, `RATE_TEMP` | yes (loader) | session VRC alpha 2026 (set by 2) | ⚠ | yes | ported | |
| 27 | Type hint and tread | `TYPE_HINT`, `TYPE_HINT_MODIFIER`, `TREAD_*` | yes (loader, `tyre_gen`) | session drm_aero (`RAIN`), VRC alpha 2026 | | yes (`SLICK`) | ported | |
| 28 | Layered thermal model | `[THERMAL_MODEL] VERSION`>=4, `EXTRA_LAYERS`, the 17 `[THERMAL_*]` keys (+0x8e6fb0) | yes (`tyre_thermal`) | session tc_thermal, tc_master, tc_nofk, drm_aero, VRC alpha 2026 | | yes (5, 10 layers) | ported | |
| 29 | Thermal debug | `[THERMAL_MODEL] DEBUG` | yes | session tc_master | | yes | ported | |
| 30 | Performance map | `[THERMAL_*] PERFORMANCE_MAP` (file, inline, missing, empty), `OPTIMAL_TEMP_OFFSET` | yes | session tc_thermal, tc_master | | yes (file on the drive's compound, inline, empty, missing) | ported | |
| 31 | Master curve | `USE_MASTER_CURVE`, `MASTER_CURVE_*`, `USE_PRACTICAL_TEMP`, `GLASS_TRANSITION` | yes | session tc_master | | yes (on the drive's compound) | ported | |
| 32 | Thermal model version 3 | `VERSION=3`, `THERMAL2_*` | yes | session tc_v3 | | no: one thermal version a car (tc_v3) | ported | |
| 33 | Thermal sections without `FRICTION_K` / `ROLLING_K` | (keys left out) | yes | session tc_nofk | | no: tc_all keeps them (tc_nofk) | ported | |
| 34 | `_MAP` holders | the six `*_MAP` keys (+0x8bbce0) | yes (`tyre_compound`) | session tc_thermal, tc_master | | yes (all six on the drive's compound; empty and missing on the hard one) | ported | |
| 35 | SCTM's 2D maps | `SLIP_CURVE_X/Y_MAP`, `CAMBER_PRESSURE_LOAD_*_LAT_MAP` in SCTM::solve (+0x68f640, +0x68f820) | yes (`sctm`) | session tc_tester, tc_cosmic (C5l Resume 30, on `master`) | | yes (the camber maps need the model's camber curve, which the F2004 may not have) | ported | |
| 36 | Volume curve | `PRESSURE_GAIN_MAP` on `[COMPOUND_DEFAULT]`'s compound (+0x14a6100) | yes (`tyre_finish`) | session tc_tester | | yes | ported | |
| 37 | Tyre tester (speed and pressure overrides, +0x308) | `data/tyre_tester.ini`, offline race; its on-flag no ini sets | yes (`tyre_finish`) | forced (`CSP_ORACLE_FINISH=1`) on tc_tester | | yes (the file) | ported | |
| 38 | CSP's record tyre step | every extended car (rows 2-11: rate, frame, grid, rays, cast, contact, D / slip, ray processing, post, end, finish, SCTM body, sectors) | in parts: about 4-6 sessions left with the wiring (row 8's body 1958 instructions, row 10's tail, row 11, the thermal hooks) | session BDC S14, VRC alpha 2026, tc_thermal, tc_tester, tc_cosmic, natural and forced; case rows pinned at step 0 (wiring) | | yes | C5l's (4-6 sessions) | C5l |
| 39 | Grid angles above 10000 | (no key) | yes, `unproven:` | nothing | | no: no key reaches it | ported | |
| 40 | The dirt hook's divided grip | (dirt level) | yes, `unproven:` | nothing (forcing +0x2280 is not enough) | | no: no key reaches it | ported | |
| 41 | Surfaces FX tyre model | cfg `surfaces_fx.ini [BASIC] ENABLED` + tyres `VERSION`>=10; `_SFX_*` keys; `[_EXTENSION] DISALLOW_SURFACESFX` | no (+0x43acd0, logged) | nothing (VRC alpha 2026 reaches it with SFX on) | | no: a cfg switch (tc_all reaches it with it on) | 2072 / 900 | C4b-7 |
| 42 | SFP tyre model | ext_config `SFP_TYRE_MODEL`, `data/sfp.ini` | no | nothing | | no: CSP refuses it with a car script | 144 + CSP's Lua module | C4b-7 |

### Suspension, chassis and the other data files

| # | Feature | Key or switch | Ported | What proves it today | ⚠ | tc_all | Size: static / calibrated | Task |
|---|---|---|---|---|---|---|---|---|
| 43 | COSMIC suspension | suspensions.ini `TYPE=COSMIC`, `[COSMIC] ENABLE_WHEEL_BODIES`, bodies, joints, coil-overs, torsion bars; its engine maps (+0x8354b0); the tyre contact's cosmic route | no (C8); the tyre step's cosmic term is ported (`tyre_finish`) | the term: session tc_cosmic (VRC alpha 2026's data) | | no (C8) | 49913 / 22000 | C8 |
| 44 | DWB2, damper LUTs, torque mode | suspensions.ini `[_EXTENSION] USE_DWB2`, `DAMPER_LUTS`, `TORQUE_MODE_EX`, `FIX_PROGRESSIVE_RATE`, `SEPARATE_BSH_GAPS` | no | nothing (set by 7) | | later | 29528 / 13000 | C4b-2 |
| 45 | Extra links | `[_EXTRA_LINK_n]` | no | nothing (set by none) | | later | 4639 / 2000 (611 outside row 10's readers) | C4b-1 |
| 46 | Chassis flex | `[_EXTENSION_FLEX]` | no | nothing (set by none) | | later | 1174 / 500 (all inside row 10's readers) | C4b-1 |
| 47 | Anti-roll bar extension | `[ARB] EXTEND`, `FRONT/REAR_MOTION_RATIO` | no | nothing (set by 5) | | later | 3713 / 1600 | C4b-2 |
| 48 | Damper hysteresis | dampers.ini | no | nothing (set by 3) | | later | 12329 / 5400 | C4b-2 |
| 49 | Bump-stop stacks | bumpstops.ini | no | nothing (set by 7) | | later | 5573 / 2500 | C4b-2 |
| 50 | Brakes extension | brakes.ini `[_EXTENSION]`, `[TEMPS_*]` | no | nothing (set by 6) | | later | 24536 / 10800 (+ CSP's ABS 8881 / 3900) | C4b-3 |
| 51 | Engine extension | engine.ini `EXT_GAS_CURVE`, `EXT_SPIN_DELAY`, `WATER_*`, `ENGINE_MAPS`, `PEDAL_MAPS`, `BODY_TORQUE_MULT` | no | nothing | | later | 18313 / 8100 | C4b-3 |
| 52 | Drivetrain extension | drivetrain.ini `[DAMAGE]` torque thresholds, `DIFF_*` extensions, `CLUTCH_LUT`, `AWD2_INVERTED`, `SUPPORTS_MANUAL_CUTOFF` | no | nothing (set by none) | | later | 14252 / 6300 (with 53) | C4b-7 |
| 53 | Autoclutch extension | drivetrain.ini `[_EXTENSION_AUTOCLUTCH]` | no | nothing (set by none) | | later | in row 52 | C4b-7 |
| 54 | Aero maps and fans | aero.ini `[MAP_n]` | no | nothing (set by none) | | later | 13365 / 5900 (+ wing keys 1092 / 500, ERS 5768 / 2500) | C4b-7 |
| 55 | Colliders extension | colliders.ini `[_EXTENSION]`, per box `STIFFNESS`, `DAMPING`, `FRICTION`, `MAX_WEAR`, capsules, curves | the gate only (`core_car`: such a car has no box floor) | nothing (set by 4) | | later | 7939 / 3500 | C4b-4 |
| 56 | Traction control 2 | electronics.ini `[TRACTION_CONTROL_2]` | no | nothing (set by none) | | later | 16948 / 7500 | C4b-5 |
| 57 | CSP's controller inputs | ctrl_*.ini `INPUT=` (35 names, `SCRIPT_n`) | no | nothing | | later | 4133 / 1800 | C4b-5 |
| 58 | Setup controllers | setup.ini `EXT_CONTROLLER`, `EXT_ENABLED_WITH`, `EXT_VISIBLE_WITH`, ... | no | nothing | | later | 11370 / 5000 | C4b-5 |

### Car script (data/script.lua; `csp::car_script`, proven by replaying CSP's tape, not wired into the drive)

| # | Feature | Key or switch | Ported | What proves it today | ⚠ | tc_all | Size: static / calibrated | Task |
|---|---|---|---|---|---|---|---|---|
| 59 | Script host: load, `update(dt)`, the view | `data/script.lua`, `ac.accessCarPhysics` (cphys0) | yes | case `script` RSS 3, VRC lithium 2023, tc_all (C7) | | yes | ported | |
| 60 | Script setup values | setup.ini `[CUSTOM_SCRIPT_ITEM_n]`, `ac.getScriptSetupValue` (cphys62) | yes | case `script tc_all` (C7) | | yes | ported | |
| 61 | `ac.setEngineRPMLimit` and `car.rpmLimiter` | cphys66 (b false) | yes; C7 fixed two things a moving limit showed (below) | case `script tc_all` (RSS 3's limit never moves) | | yes | ported | |
| 62 | The limiter hook | cphys66 with b true (+0x59cae0) | no (names itself, stops) | nothing | | no: stops the script | 300 / 100 | C4b-6 |
| 63 | `ac.overrideCarState`, numbers and booleans | nativf 0x196e70f4, 13 car + 11 wheel keys | yes | case `script` RSS 3, tc_all | | yes | ported | |
| 64 | `ac.overrideCarState`, other value types | | no (stops) | nothing | | no: stops the script | not sized (inside nativf 0x196e70f4) | C4b-6 |
| 65 | `ac.DataLUT11` / `ac.DataLUT21` | `lj_lut_*`, `lj_lut2d_*` | yes (`lua_natives`) | case `lua env`, `script tc_all` | | yes | ported | |
| 66 | `ac.ControlButton`, not the player's | `lj_binaryinput_*` (null button) | yes | case `script` RSS 3, tc_all | | yes | ported | |
| 67 | `ac.ControlButton` pressed | the player's bindings | no | nothing (the oracle cannot press one) | | no: the oracle cannot press it | not sized (the player's bindings) | C4b-6 |
| 68 | `ac.INIConfig.carData`, plain files | C6b part 5 | yes | case `lua env`, `script tc_all` (car.ini) | | yes | ported | |
| 69 | `ac.INIConfig.carData` of tyres.ini | CSP's generated tyres (sub_180914710) | no (names itself, stops: found by tc_all) | nothing | | no: stops the script | not sized (small: the native's branch to `tyre_gen`) | C4b-6 |
| 70 | `ac.encodeBase64`, `ac.structBytes`, `ac.getPatchVersionCode` | | yes | case `lua env`, `script tc_all` | | yes | ported | |
| 71 | `ac.decodeBase64`, the random seed | | yes | case `lua env` | | no: the seed is random, decode left to `lua env` | ported | |
| 72 | Sim and car state, the 5 ported fields | `isInMainMenu`, `isSessionStarted`, `index`, `rpmLimiter`, `isAIControlled` | yes | case `script` (sim read watch) | | yes (3 of them) | ported | |
| 73 | Sim and car state, the other ~75 fields | | no | nothing | | later | 4404 / 1900 | C4b-6 |
| 74 | The other car-script natives | about 80 of the 82 slots, ~95 `ac.*` functions | no (each names itself and stops) | nothing | | later | 15550 / 6900 | C4b-6 |

### CSP configs

| # | Feature | Key or switch | Ported | What proves it today | ⚠ | tc_all | Size: static / calibrated | Task |
|---|---|---|---|---|---|---|---|---|
| 75 | Car configs (CSP's shipped, the car's `ext_config.ini`), INIpp with Lua, filters | `extension/config/cars`, `<car>/extension/ext_config.ini` | yes (`config`, `inipp`, `filter`) | case `configs`, `inipp` (every installed file) | | no: no physics key of it is ported | ported | |
| 76 | ext_config.ini physics keys | `SFP_TYRE_MODEL`, `COLLIDER_n_SPARKS_AS`, ... | no | nothing | | later | in rows 42 and 55; sparks are the renderer's | - |

### CSP's general.ini switches (the player's cfg, not a car's)

| # | Feature | Key or switch | Ported | What proves it today | ⚠ | tc_all | Size: static / calibrated | Task |
|---|---|---|---|---|---|---|---|---|
| 77 | Wheel angles | `[PHYSICS_EXPERIMENTS_DONE] RANDOMIZE_WHEEL_ANGLES` | as 0 (rustyAC's CSP mode) | case: every csp case runs with 0 | | n/a | ported | |
| 78 | Smooth collisions | `SMOOTH_COLLISIONS` | yes (`csp_collide`, `csp_ttl`) | case `collision`, `core`, rows | | n/a | ported | |
| 79 | Mesh colliders | `ENABLE_MESH_COLLIDER_SOONER`, `CLAMP_MESH_COLLIDERS` | yes (`collider`, `core_car`) | case `core`, rows | | n/a | ported | |
| 80 | Wheel-car contacts | `WHEEL_CAR_CONTACTS` | yes (`tyre_proc`'s gate) | forced (C5l Resume 21) | | n/a | ported | |
| 81 | Non-finite guard | byte +0x280320f | yes (`core_body`) | case rows | | n/a | ported | |
| 82 | Sliding fix / brakes limit | +0x2803206 | yes (`tyre_finish`) | session (default) | | n/a | ported | |
| 83 | Tyre surface switches | `TYRE_SHIFT_SURFACE_PROPERLY`, `TYRE_SINE_ALTERS_NORMALS`, `TYRE_PERLIN_SURFACE_NOISE` | yes (`tyre_frame`, `tyre_cast`) | session (default on; off forced) | | n/a | ported | |
| 84 | The other experiments | `[PHYSICS_EXPERIMENTS]`, `[OTHER_EXPERIMENTS]`, `[PHYSICS_EXPERIMENTS_DONE]` (physics_config_and_api.md 3.1.1-3.1.3) | no | nothing | | n/a | 9826 / 4300 for 14 keys; 33 keys not sized | 84 |

## Counts

84 features, 53 of them ported (rows 38 and 61 in parts or with C7's fixes).

| What proves it today | Rows |
|---|---|
| a test car (a case or a session on a tc_* car) | 26 |
| only installed mods (⚠: 8, 15, 16, 17, 19, 23, 25, 26) | 8 |
| only a forced branch (12, 37 is also tc_tester's) | 2 |
| other cases and sessions (Kunos cars, CSP's and the install's files, the player's cfg) | 10 |
| nothing | 38: 30 not ported, 8 ported (9, 13, 18, 20, 21, 24, 39, 40) |

`python -I re/scratch/taskC7/count.py docs/csp/coverage.md` recounts. Of the 8 ported rows nothing proves, five
(rim rate, hysteresis, relaxation, slip velocity, grip and load sensitivity) are now **reached** by tc_all:
its row runs them, but the row is pinned at step 0 until the tyre step is wired. A C5l session that runs its
compare kinds on tc_all would prove them sooner (C5l's next sessions: add `tc_all` to their car lists).

## What is left, measured (Task C4b-survey)

The plan held **two sessions** for every not-ported row ("C4b, the rest of the CSP-2 table"). Measured, the rest
is about **112,000 instructions, 75-94 sessions** at C5l's rate (1200-1500 proven instructions a session), and up
to 255,000 instructions (170-213 sessions) if every function the code can reach has to be ported. The sizes column
of the tables above is per row; this section is the plan that follows from it.

**How it was measured** (build 4305, `re/scratch/taskC4b/`):

- `idx.py` indexes the dll: every function of `.pdata` with its chained chunks folded in (as C5l Resume 28), plus
  the leaf functions `.pdata` does not list (call targets, code addresses taken by `lea` or stored in data):
  65,925 functions. Instruction counts agree with C5l's (row 8's body: 1964 here, 1958 there).
- A row's **roots** are the readers of its keys (`who.py`: the functions that reference the key's text) and the
  hooks and step code the surveys name. The surveys' addresses are build 4184's: `rematch.py` moved them to 4305
  (same string set, masked bytes, nearest string set, `.pdata` neighbours: every address this section names), and
  finds 9 of the 10 pairs `inprocess.md` 3.7 checked by hand (not 0x59e920).
- `size.py` follows each root's direct calls and the virtual methods of the vtables it references (the objects it
  builds), and stops at CSP's static CRT, at what the crates already port (an address named in `crates/`), at
  the car-script Lua host (+0x84bcf0, +0x84c500, +0x84ac70) and at shared helpers (12 or more direct callers;
  238 functions, 18,271 instructions over all rows, not counted in any row). A function goes to the first task
  that reaches it.
- **Calibration.** The same closure from the tyre step's two roots (+0x6a0570, +0x5897d0) gives 50,182
  instructions where C5l Resume 28's inventory of what five running cars reached is 22,107: the static number is
  2.27 times what the game runs (error paths, logs, debug panels, branches no car takes). It also misses calls
  made through function pointers (48 of Resume 28's 112 functions). **Calibrated = static / 2.27**: the planning
  number; static is the ceiling.
  **Corrected by C5l Resume 40:** that inventory had a hole. Counted again over every function of the DLL, the same five
  cars reach **34,406** instructions in the tyre and record steps, not 22,107, so the ratio is **1.46**, not 2.27: the
  112,000 calibrated instructions below become about 175,000 and **75-94 sessions become 117-146**. The per-task numbers
  keep the old ratio: multiply by 1.56. Rows 52 and 54a are not "no installed car" either: CSP's own drivetrain step and
  wings run on every extended car ([core.md](core.md), "C5l Resume 40").

### The plan

Tasks in the order of the installed cars they serve. Each line splits into tasks of at most three sessions
(the "tasks" column).

| task | rows | static | calibrated | sessions (calibrated) | tasks | cars that set it |
|---|---|---|---|---|---|---|
| C4b-1 the per-car `[_EXTENSION]` readers and the link and flex objects they build | 10, 45, 46 | 12,538 | 5,500 | 4-5 | 2 | 49 set row 10's keys (No Hesi 42, RSS 3, VRC 4); links, flex: none |
| C4b-2 suspension extension: DWB2, torque mode, bump stops, ARB, dampers | 44, 49, 47, 48 | 40,750 | 18,000 | 12-15 | 5 | 7: rss_formula_2010, rss_formula_hybrid_2026, rss_formula_rss_3_v6_2026, vrc_formula_alpha_2025_csp, vrc_formula_alpha_2026_csp, vrc_formula_beta_2024_csp, vrc_formula_lithium_2023_csp (ARB: 5, dampers: the 3 COSMIC VRC) |
| C4b-3 engine, turbo, brakes, CSP's four-channel ABS | 51, 50, (50a) | 47,302 | 20,800 | 14-18 | 6 | engine 7 (the same RSS 3 and VRC 4; RSS only `LOG_FUEL_FLOW`), brakes 6 (rss_formula_2010, rss_3_v6_2026, VRC 4) |
| C4b-4 colliders extension | 55 | 7,939 | 3,500 | 3 | 1 | 4: the VRC cars |
| C4b-5 CSP's controllers: setup controllers, controller inputs, traction control 2 | 58, 57, 56 | 31,952 | 14,100 | 10-12 | 4 | setup controllers 4 (rss_formula_hybrid_2026, vrc alpha 2025 / 2026, beta 2024); inputs and TC2: not counted / none |
| C8 COSMIC, steering rack and power steering | 43, 5 | 50,037 | 22,000 | 15-19 | 7 | COSMIC 3 (vrc alpha 2025 / 2026, beta 2024), steering 2 (alpha 2025 / 2026) |
| C4b-6 car-script natives, state fields, the limiter hook | 74, 73, 62 (64, 67, 69) | 17,783 | 7,800 | 6-7 | 3 | the script cars that call them: at least rss_formula_2010, rss_formula_hybrid_2026, vrc alpha 2025 / 2026, beta 2024 (`lua_host.md`); the 42 No Hesi scripts not surveyed per native |
| C4b-7 no installed car: drivetrain and autoclutch, aero maps, wing keys, ERS, CG shift, remote mass, Surfaces FX, SFP | 52, 53, 54, (54a, 54b), 6, 3, 41, 42 | 36,768 | 16,200 | 11-14 | 5 | none (Surfaces FX: a cfg switch that any `VERSION`>=10 tyre reaches; vrc_formula_beta_2024_csp sets an `AEROMAP` setup controller, its aero maps were not found by name) |
| 84 the `_DONE` experiments' code | 84 | 9,826 | 4,300 | 3-4 | 2 | every car (the player's `general.ini`) |
| **total** | | **254,895** | **112,300** | **75-94** | **35** | |

Not in the total: row 38 (C5l's own estimate, 4-6 sessions), the shared helpers (18,271 static), the 33
experiment keys and the rows below that could not be sized.

**Rows no installed car sets** (ported last, with test cars only): 3 (online), 6, 45, 46, 52, 53, 54 (by name),
56, 41 and 42 (a cfg switch and an ext_config key), and the three rows the survey added (50a, 54a, 54b).

**Rows the survey added** (CSP code a car's keys reach that C7's table has no row for): **50a** CSP's
four-channel ABS (+0x3f9ef0 the loader, its section names built at run time; +0x556b70 the `ABS::step` hook),
**54a** the `aero.ini [WING_n]` keys `FIXED_AOA`, `DOWNWARD_NORMAL` and CSP's `Wing::step` copy (+0x6af640,
+0x6afcc0), **54b** CSP's ERS (`ers.ini`, +0x42fa90, names built at run time).

### Each row

Roots are build 4305's, with their own instruction counts; "static" is the row's whole closure (a function
shared by two rows is in both rows here, once in the plan above).

| row | roots | static | test car (a Kunos car plus keys) | needs first |
|---|---|---|---|---|
| 3 | +0x61da90 (573, `NetCarStateProvider`'s body mass) | 573 | none: a remote car (online, the local AssettoServer kit) | online |
| 4 | none: `REQUIRED_VERSION` and `RAIN_DEV` have no reader by name in the car path (names built at run time); `SCRIPT_INPUTS_REPLAY` is read by the car avatar's reader +0xb244c0 (replay side) | 0 | any car | the replay port, for `SCRIPT_INPUTS_REPLAY` |
| 5 | +0x865b80 (4776, car controls, "POWER STEERING MAP LOADED"), +0x86aa10 (280, `POWER_STEERING_*`) | 12,877 | `[CONTROLS] POWER_STEERING_*` on any car; `RACK_TRAVEL_LUT` has no text (built at run time) | `FFB_LOW_PASS_HZ` is a COSMIC joint key (+0x873d80); the FFB side |
| 6 | +0x805280 (1195, `CG_REF`, `CG_OFFSET_DEFAULT`), +0x806800 (147, `CG_SHIFT`, `BALLAST_MASS`) | 1,342 | yes, once the section is read from +0x805280 | none |
| 10 | +0x7edca0 (1341, the `[_EXTENSION]` keys of suspensions, engine, drivetrain, assists and the rim keys), +0x7ecc50 (1002, per-car set-up: SFP, `EXTENDED_AIR_DENSITY`, it builds the links and flex objects) | 11,927 | tc_all plus `RIM_SPRING_RATE`, `RIM_DAMPING_RATE` | the tyre step (row 38) uses the rim values |
| 41 | +0x43acd0 (10, the logged branch), +0x43add0 (371, `DISALLOW_SURFACESFX`), +0x4363d0 (929), +0x913490 (671, the `_SFX_*` keys) | 2,072 | any car with `VERSION`>=10 tyres and the test cfg's `surfaces_fx.ini [BASIC] ENABLED=1` | the tyre step (row 38) |
| 42 | +0x2fd780 (144) and +0x7ecc50's branch; the model is CSP's own Lua module `alt_sfp1` | 144 | a car without a script, `SFP_TYRE_MODEL` and `data/sfp.ini` | the Lua host (C6c), the module decoded like `car_cphys` |
| 43 | +0x873d80 (12448, loader), +0x872d90, +0x8730e0, +0x8832f0, +0x884070 (2569), +0x8837e0, +0x88cbb0 (3255, per step "Car #1/Cosmic"), +0x891260 (2369, setup bindings), +0x8874f0 (314, step slot 1), +0x888df0 (1949, geometry solve), +0x891110, +0x8354b0 (539, engine maps), +0x84dc70, +0x896bb0 (key decoder), +0x1189f90 (the `Suspension` constructor hook) | 49,913 | tc_cosmic (built on VRC alpha 2026, the one mod-based test car); a Kunos-based COSMIC car would need a hand-written `suspensions.ini` with the decoded key names | `csp_world` (ported), dampers and bump stops (C4b-2), the tyre step's cosmic term (ported) |
| 44 | +0x89e970 (3416, "Using AC Patch Custom DWB Suspension"), +0x8a4f70 (882, heave spring), +0x118a580 (1013, `Suspension::step` hook), +0x5dda80, +0x8a4060, +0x8473b0, +0x8291b0, +0x118a2d0 (131, `Suspension::addForceAtPos` hook) | 29,528 | a Kunos DWB car with `USE_DWB2=1`, `DAMPER_LUTS=1`, `TORQUE_MODE_EX=2`, setup.ini `SPRING_*` | the Vanilla suspension (ported) |
| 45 | +0x841880 (1389, `_EXTRA_LINK_n`), +0x840820, +0x8404c0, the four `attach` hooks (+0x118a170, +0x6977c0, +0x697420, +0x697650) | 4,639 | yes, `[_EXTRA_LINK_0]` | row 10's reader builds them |
| 46 | +0x806a90 (818, `[_EXTENSION_FLEX]`), +0x8077d0 (356) | 1,174 | yes | row 10's reader builds them; `csp_world` joints |
| 47 | +0x844630 (1989, "Creating cphys ARB"), +0x57d320 (181, `AntirollBar::step` hook: negative rates) | 3,713 | yes, `[ARB] EXTEND`, motion ratios | none |
| 48 | +0x822880 (4104, "Loading damper hysteresis params"), +0x826b20 (973, `DAMPER_LUTS`), +0x827ba0 (1314), +0x8295d0 (755), +0x697a70 (102, strut step hook), +0x598c10 (14, `Damper::getForce` hook) | 12,329 | yes, `dampers.ini` and its lut files | none |
| 49 | +0x81f570 (75, `bumpstops.ini`), +0x8a5f30 (1092, `BUMPSTOP_*`) | 5,573 | yes, `bumpstops.ini` | none |
| 50 | +0x807e30 (5668, brake hysteresis controllers), +0x10f15f0 (270, `BrakeSystem::step` hook), +0x10f1a90 (47, `reset` hook) | 24,536 | yes, `brakes.ini [_EXTENSION]`, `[TEMPS_*]` | CSP's controller library (+0x3fead0, here first) |
| 50a | +0x3f9ef0 (1531), +0x3fe2c0 (431), +0x3fc850 (49), +0x556b70 (99) | 8,881 | after its section names are decoded | the decode of run-time-built names |
| 51 | +0x830c30 (4270, engine loader), +0x836690 (284, `ENGINE_MAPS`), +0x835e40 (244, pedal map), +0x5bdfa0 (859, `Engine::step`), +0x5bd020, +0x5bce90 (`loadINI`), the turbo hooks +0x69d8e0, +0x69dae0, +0x69d890, +0x6191e0 (411, `EXT_GAS_CURVE`) | 18,313 | a Kunos turbo car with `[TURBO_0] EXT_*` and the `[HEADER]` / `[ENGINE_DATA]` keys | C9: the map on the power curve (+0x836480), the ambient factor (+0x835270) and the torque chain after acs's step, the loader's keys they read (`csp::engine`); inventory docs/csp/engine.md |
| 52, 53 | +0x82b250 (4214, drivetrain loader), +0x82f040 (447, `DIFF_*`), +0x801500 (2359), +0x82ed40, the `Drivetrain` hooks +0x5ade50, +0x5af680, +0x5b0810 (788), +0x5b17c0, +0x5b1e50, +0x5b20c0, +0x5b1d40, +0x5ae0e0, +0x821ec0 (569, `[DAMAGE]`) | 14,252 | yes; `AWD2_INVERTED` on a Kunos AWD car | none |
| 54 | +0x7f49f0 (1416), +0x7f7370 (4411, `[MAP_n]`), +0x5765f0 (99, the `AeroMap::step` wrapper), +0x7f0430, +0x7fb490 (2365, fans), +0x7f5e60 | 13,365 | yes, `[MAP_0]`; the fans' keys are not known by name | none |
| 54a | +0x6af640 (400), +0x6afc80, +0x6afcc0, +0x6b00d0, +0x6b0120 (217) | 1,092 | yes, `[WING_0] FIXED_AOA` | none |
| 54b | +0x42fa90 (2112) | 5,768 | a Kunos ERS car, after its names are decoded | the decode |
| 55 | +0x93e2c0 (2280, collider kinds, `RIGID_*_COLLISIONS`), +0x677590 (1100, friction curves, `SOFT_CFM`) | 7,939 | yes; today such a car is refused by `core_car`'s gate | `csp_collide` (ported) |
| 56 | +0x906bc0 (526), +0x8fcd10 (3848, the TC controllers), +0x906640, +0x905d70, +0x69c000 (`TractionControl::step` hook) | 16,948 | yes, `electronics.ini [TRACTION_CONTROL_2]` | the controller library (C4b-3) |
| 57 | +0x7f3700, +0x7f3bf0, +0x919b50 (830, the input table), the `DynamicWingController` hooks +0x5bbe60, +0x5bc040 | 4,133 | yes, a `ctrl_*.ini` with CSP's `INPUT` names | the controller library |
| 58 | the `SetupManager` hooks +0x1159df0, +0x1159f00, +0x115a500 (456), +0x1159d50; +0x119c3f0 (1708, item parser), +0x115e6d0 (409, `EXT_ENABLED_WITH`), +0x115af10, +0x864850 (302, `EXT_CONTROLLER`) | 11,370 | yes, setup.ini `EXT_CONTROLLER` plus a controller file | the controller library |
| 62 | +0x59cae0 (205) | 300 | tc_all's script with `setEngineRPMLimit(rpm, true)` | the Lua host (ported) |
| 73 | +0x10ad540 (230, the "Lua/States" update; the car and sim states Lua apps read too) | 4,404 | tc_all's script reading the fields | the Lua host |
| 74 | 79 natives +0x84fa70..+0x85ac30, registered by +0x85ad10 (6,787 instructions before their callees) | 15,550 | tc_all's script calling each | the Lua host |
| 84 | users of the 14 `_DONE` / other keys whose globals the readers +0x1402bd0 and +0x13fcd80 store (20 functions not ported: `PARALLELIZED_CONTACTS` +0x679f90, +0x67b4b0; `CUSTOM_POBJECTS_MOTION` +0x680d60; `PHYSICS_SHADOWS` +0xb531c0 and 4 more; `FIX_SPAWN_POINTS`; `ODE_AFTER_GRAPHICS`; ...) | 9,826 (the functions that hold the branches) | the test cfg | some are thread order, not values |

**Rows not sized, and why**

- **4**: nothing to port for the physics (a version gate and a developer flag whose readers are not found by
  name; the replay key is the replay's).
- **64, 69**: inside functions already ported (nativf 0x196e70f4's other value types; `carData('tyres.ini')`'s
  branch to the generated tyres, `tyre_gen`): small, not separable by this method.
- **67**: the player's bindings (the input side), not physics code.
- **76**: no physics key beyond `SFP_TYRE_MODEL` (row 42) was found; `COLLIDER_n_SPARKS_AS` is read by +0xb199a0,
  the smoke and sparks (renderer).
- **84, 33 of 47 keys**: the `[PHYSICS_EXPERIMENTS]` and `[OTHER_EXPERIMENTS]` keys go into a settings object
  through a register, not a global, so their users need a field-by-field search (IDA's struct xrefs). At the
  `_DONE` keys' average (700 instructions a key) that would be about 23,000 more, static.
- **Function-pointer calls** (both ways): the closure misses what is called only through a pointer that is not a
  vtable slot; the calibration counts this.

**Two things found on the way**

- `RIM_SPRING_RATE` and `RIM_DAMPING_RATE` (row 10, "no reader known") are read by +0x7edca0.
- CSP's `Suspension::addForceAtPos` hook (+0x118a2d0, 131 instructions) is **unconditional**: the surveys say it
  changes the steer-torque share of every DWB wheel, Kunos cars included, and no crate ports it. A Kunos DWB car
  in CSP mode would differ only where the steer torque is read (FFB); not checked here.

**C8 completed** (C5l Resume 30's survey in `core.md`): 243 functions, 49,913 static, 22,000 calibrated, against
its "about 100 KB, maybe 25,000 instructions"; 12,500 of the static closure is the damper and bump-stop code
C4b-2 ports first. At C5l's rate that is 15-19 sessions with the steering rack, not Resume 30's 10-15 (which
assumed 1500-2500 a session).

**Rerun**: `cd re/scratch/taskC4b`, `python idx.py 4305 4184` (once, a minute), `python size.py rows2.txt`,
`python plan.py rows2.txt`, `python detail.py rows2.txt <row>` (a row's biggest functions and who reaches them),
`python who.py 4305 <KEY>...`, `python rematch.py <4184 rva>...`, `python exps.py <KEY>...`. The cars:
`target/release/acd_check.exe --keys re/scratch/taskC4b/extra_keys.txt`, summed by `sumnames.py`.

## tc_all

`python tools/csp_oracle/testcars.py tc_all`: Kunos' `ks_ferrari_f2004` (compounds 0 soft, 1 medium =
`[COMPOUND_DEFAULT] INDEX` and the drive's, 2 hard), unpacked, then:

- car.ini `VERSION=extended-2`, `[BASIC] INERTIA` replaced by `[EXPLICIT_INERTIA] INERTIA=750,800,120`;
- tyres.ini `[_EXTENSION]`: all 21 tyre-extension keys off their defaults (5 x 8 rays, no doubling, force
  weighting, every switch on) and `GENERATE_EXTRA_TYRES=1` (CSP adds the rain compound);
- `[THERMAL_MODEL] VERSION=5`, `EXTRA_LAYERS=10`, `DEBUG=1`; soft: an inline performance map front, a master
  curve rear; medium (the drive's): the `tc_grip.2Dlut` map with `OPTIMAL_TEMP_OFFSET` front, a master curve
  with gain, K_A, practical temp off and glass transition rear; hard: an empty and a missing map file;
- 53 CSP compound keys near but off their defaults on all six compound sections (SAT, combined, drop-off,
  hysteresis, sidewall, relaxation, slip velocity, camber, pressure, grip, radius / spring, wear, `TYPE_HINT=SLICK`);
- the six `_MAP` holders on the medium compound (`PRESSURE_GAIN_MAP` there is the volume curve), an empty
  and a missing holder on the hard one;
- suspensions.ini `RIM_RATE` front and rear; `data/tyre_tester.ini`;
- a car script of our own (`data/script.lua`, in the builder) and a `[CUSTOM_SCRIPT_ITEM_0]` in setup.ini: each
  step it calls `accessCarPhysics`'s view, `getScriptSetupValue`, `DataLUT11`, `DataLUT21.carData`, a
  `ControlButton`, `structBytes`, `encodeBase64`, `getPatchVersionCode`, `getSim` / `getCar`, and sets the rpm
  limit from all of their results (`setEngineRPMLimit`) and `overrideCarState('fuel')`. `INIConfig.carData`
  reads car.ini once at load.

**Their own cars, as before:** tc_v3 (thermal version 3), tc_nofk (no `FRICTION_K`), drm_aero (a drm_ car's own
rain compound), tc_inertia (explicit inertia on a plain car: the Vanilla row), tc_thermal / tc_master (missing
map files, empty inline tables: also in tc_all, kept for pinpointing), tc_tester (the 488's SCTM 2D maps of
C5l Resume 30, on `master`), tc_cosmic (COSMIC, C8). Not on any car: ice tyres (a track gate, forced), an
IR gravel compound (crashes the oracle), Surfaces FX (a cfg switch), SFP (refused with a car script).

**Copied from a mod: nothing.** Every key and file is written by the builder; tc_cosmic (Resume 25) is still
the one test car built on a mod (VRC alpha 2026) and it goes with C8.

**The rows** (csp area, test root):

| Case | Verdict |
|---|---|
| `words tc_all` | IDENTICAL: 1651 words, 19 CSP's own, the pressures as rustyAC's (`acd_check --data`) |
| `script tc_all` | IDENTICAL: 4000 steps, every native call, written value and read sim field |
| `row tc_all lap` | EXPECTED, pinned at car 0 step 0 `world_matrix[3]` (game -0.9870495, port -0.9870496): CSP's record tyre step, not wired (row 38), the same first value as tc_thermal's pin; tc_inertia's row (explicit inertia) is identical and the script only moves the rpm limit. 631 of 1106 values equal over 4000 steps; the collision callback equal at all 69 calls; row 8 entered 16000 times |

**What tc_all found (fixed in C7, `csp::car_script`):** RSS 3 sets the same rpm limit every step, so two
things never showed. (1) cphys66 kept its copy of the limit (host+1468) apart from the view, but host+1468
*is* the view's `rpmLimit` (view = host+1336, +132): the script reads back what it set. (2) The car state's
`rpmLimiter` was engine.ini's `LIMITER` every step; it is the engine's limit at that moment, which cphys66
moves. And one not-ported native found: `INIConfig.carData('tyres.ini')` (row 69) stops the script.

## Rerun

- The key scan: `cargo build --release -p rustyac-physics --bin acd_check`, then
  `target/release/acd_check.exe --keys tools/csp_oracle/coverage_keys.txt` (names only), summed per
  feature by `re/scratch/taskC7/sum.py tools/csp_oracle/coverage_keys.txt <its output>`.
- The test cars: `python tools/csp_oracle/testcars.py tc_all`.
- The rows: `bash tools/proofs/run_all.sh --quick` with `csp` (cases `words tc_all`, `row tc_all lap`,
  `script tc_all`).
