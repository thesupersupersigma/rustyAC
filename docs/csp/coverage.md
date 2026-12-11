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

**tc_all**: in `tools/csp_oracle/testcars.py` (`everything`), or why not. "later" = not ported: the key
goes into `tc_all` with its port (a car with an unported feature on would only move the row's pin).

## The table

### Car: opting in, car.ini

| # | Feature | Key or switch | Ported | What proves it today | ⚠ | tc_all |
|---|---|---|---|---|---|---|
| 1 | Extended physics (CSP's car record) | car.ini `[HEADER] VERSION=extended-N` / `extendedV2-N` | yes (`csp.rs`, `csp_core`) | case `words` on 15 extended cars, `refused off/csp`; case `words tc_all` (C7) | | yes |
| 2 | Explicit inertia, player's car | car.ini `[EXPLICIT_INERTIA] INERTIA` | yes (K2) | case `row tc_inertia lap` | | yes |
| 3 | Real mass / explicit inertia of remote cars | `REAL_MASS_ONLINE`, `[EXPLICIT_INERTIA]` on NetCarStateProvider (+0x61da90) | no | nothing | | no: online only |
| 4 | Car's CSP gate and developer keys | car.ini `[_EXTENSION] REQUIRED_VERSION`, `RAIN_DEV`, `SCRIPT_INPUTS_REPLAY` | no | nothing (set by 50 installed cars) | | later |
| 5 | Steering rack, power steering, FFB low-pass | car.ini `[CONTROLS] RACK_TRAVEL_LUT`, `POWER_STEERING_*`, `FFB_LOW_PASS_HZ` | no | nothing (set by 2) | | later |
| 6 | Centre-of-gravity shift, ballast | `CG_SHIFT`, `CG_OFFSET_DEFAULT`, `BALLAST_MASS` | no | nothing | | later |
| 7 | CSP's air density for an extended car | (the record; the track's altitude) | yes (`csp::air`) | case `air` (4 Kunos tracks) | | yes (any extended car) |

### Tyres: tyres.ini (ported in C5l, not wired into the drive yet)

| # | Feature | Key or switch | Ported | What proves it today | ⚠ | tc_all |
|---|---|---|---|---|---|---|
| 8 | Tyre extension object | tyres.ini `[_EXTENSION]`: 21 keys (rays, slip / relax / VKM / CP-flex switches, CS multipliers, frequency), +0x8bc070 | yes (`tyre_ext`) | session BDC S14 (all defaults), VRC alpha 2026 (set by 7) | ⚠ | yes, all 21 off their defaults |
| 9 | Rim rate | suspensions.ini `[FRONT]`/`[REAR] RIM_RATE` | yes (`tyre_ext`) | nothing (set by none) | | yes |
| 10 | Survey keys 4305's loaders don't read | tyres.ini `[_EXTENSION] EXTENDED_RAYTRACING`, `RIM_SPRING_RATE`, `RIM_DAMPING_RATE` | no (not in +0x8bc070 or +0x8c0e40; another reader not found) | nothing (set by 49) | | no: no reader known |
| 11 | Generated rain tyres | automatic for slicks; `[_EXTENSION] GENERATE_EXTRA_TYRES` | yes (`tyre_gen`, `config`) | session BDC S14, VRC alpha 2026, every tc_* car, drm_aero (own rain) | | yes |
| 12 | Ice tyres (ICE-R, ICE-S) | CSP's ice gate (the track's, not a car key) | yes (`tyre_gen`) | forced (`CSP_ORACLE_ICE=1`) | | no: not a car key |
| 13 | An IR gravel compound skips the ice tyres | `TYPE_HINT=GRAVEL` | yes, `unproven:` | nothing: csp_oracle crashes in surfaces_fx.ini's loader on such a car | | no: crashes the oracle |
| 14 | Compound loader | tyres.ini compounds (+0x8c0e40, 137 keys, isTyreLegal) | yes (`tyre_compound`) | session BDC S14 x10, VRC alpha 2026, the tc_* cars; forced `CSP_ORACLE_ILLEGAL` | | yes |
| 15 | Self-aligning torque | `SAT_*` (7) | yes (loader) | session VRC alpha 2026 (set by 3 VRC) | ⚠ | yes |
| 16 | Combined slip | `COMBINED_FACTOR_1`, `_BRAKE_MULT`, `_LOAD_K` | yes (loader) | session VRC alpha 2026 (set by 3) | ⚠ | yes |
| 17 | Drop-off and falloff | `DROPOFF_FACTOR_*`, `FALLOFF_LOAD_K1/K2`, `FALLOFF_YSPEED_MULT`, `FALLOFF_*_CURVE` | yes (loader) | session VRC alpha 2026 (set by 7) | ⚠ | yes |
| 18 | Hysteresis | `HYST_*` (7) | yes (loader) | nothing (set by none) | | yes |
| 19 | Sidewall | `SIDEWALL_*` (10) | yes (loader) | session VRC alpha 2026 (set by 3) | ⚠ | yes |
| 20 | Relaxation length | `RELAXATION_LENGTH_MIN`, `_MULT_X`, `_SLIP_EXP`, `_SLIP_PEAK`, `_VERT` | yes (loader) | nothing (set by none) | | yes |
| 21 | Slip velocity and slip curves | `SLIP_CS_FACTOR_*`, `SLIP_CURVE_X/Y`, `SLIP_FREQUENCY_*`, `SLIP_VEL_*` | yes (loader) | nothing (set by none) | | yes |
| 22 | Camber and load | `CAMBER_LOAD_*`, `CAMBER_PRESSURE_LOAD_*_LAT`, `CAMBER_SPRING_MULT`, `DX_CAMBER_*` | yes (loader, `tyre_rate`) | session tc_thermal (`CAMBER_SPRING_MULT`), VRC alpha 2026 | | yes |
| 23 | Pressure | `PRESSURE_GROWTH_GAIN`, `PRESSURE_D_GAIN_X`, `PRESSURE_IDEAL_X_MULT` | yes (loader) | session VRC alpha 2026 (set by 2) | ⚠ | yes |
| 24 | Grip and load sensitivity | `GRIP_MULT_X/Y`, `LOAD_SENS_MULT_X/Y`, `FRICTION_LIMIT_LOAD`, `TEMPERATURE_SLIP_MULT` | yes (loader) | nothing (set by none) | | yes |
| 25 | Radius, angular spring, damping | `RADIUS_ANGULAR_K_2`, `ROLLING_RADIUS_MULT`, `SPRING_ANGULAR_K(_2)`, `ECU_CIRCUMFERENCE`, `STRETCH`, `FLEX_GAIN`, `DAMP_*` | yes (loader) | session VRC alpha 2026 (set by 50, 42 of them No Hesi cars no session ran) | ⚠ | yes |
| 26 | Wear and blankets | `WEAR_RATE`, `WEAR_MU_K`, `OVERRIDE_BLANKETS_TEMP`, `RATE_TEMP` | yes (loader) | session VRC alpha 2026 (set by 2) | ⚠ | yes |
| 27 | Type hint and tread | `TYPE_HINT`, `TYPE_HINT_MODIFIER`, `TREAD_*` | yes (loader, `tyre_gen`) | session drm_aero (`RAIN`), VRC alpha 2026 | | yes (`SLICK`) |
| 28 | Layered thermal model | `[THERMAL_MODEL] VERSION`>=4, `EXTRA_LAYERS`, the 17 `[THERMAL_*]` keys (+0x8e6fb0) | yes (`tyre_thermal`) | session tc_thermal, tc_master, tc_nofk, drm_aero, VRC alpha 2026 | | yes (5, 10 layers) |
| 29 | Thermal debug | `[THERMAL_MODEL] DEBUG` | yes | session tc_master | | yes |
| 30 | Performance map | `[THERMAL_*] PERFORMANCE_MAP` (file, inline, missing, empty), `OPTIMAL_TEMP_OFFSET` | yes | session tc_thermal, tc_master | | yes (file on the drive's compound, inline, empty, missing) |
| 31 | Master curve | `USE_MASTER_CURVE`, `MASTER_CURVE_*`, `USE_PRACTICAL_TEMP`, `GLASS_TRANSITION` | yes | session tc_master | | yes (on the drive's compound) |
| 32 | Thermal model version 3 | `VERSION=3`, `THERMAL2_*` | yes | session tc_v3 | | no: one thermal version a car (tc_v3) |
| 33 | Thermal sections without `FRICTION_K` / `ROLLING_K` | (keys left out) | yes | session tc_nofk | | no: tc_all keeps them (tc_nofk) |
| 34 | `_MAP` holders | the six `*_MAP` keys (+0x8bbce0) | yes (`tyre_compound`) | session tc_thermal, tc_master | | yes (all six on the drive's compound; empty and missing on the hard one) |
| 35 | SCTM's 2D maps | `SLIP_CURVE_X/Y_MAP`, `CAMBER_PRESSURE_LOAD_*_LAT_MAP` in SCTM::solve (+0x68f640, +0x68f820) | yes (`sctm`) | session tc_tester, tc_cosmic (C5l Resume 30, on `master`) | | yes (the camber maps need the model's camber curve, which the F2004 may not have) |
| 36 | Volume curve | `PRESSURE_GAIN_MAP` on `[COMPOUND_DEFAULT]`'s compound (+0x14a6100) | yes (`tyre_finish`) | session tc_tester | | yes |
| 37 | Tyre tester (speed and pressure overrides, +0x308) | `data/tyre_tester.ini`, offline race; its on-flag no ini sets | yes (`tyre_finish`) | forced (`CSP_ORACLE_FINISH=1`) on tc_tester | | yes (the file) |
| 38 | CSP's record tyre step | every extended car (rows 2-11: rate, frame, grid, rays, cast, contact, D / slip, ray processing, post, end, finish, SCTM body, sectors) | in parts: about 4-6 sessions left with the wiring (row 8's body 1958 instructions, row 10's tail, row 11, the thermal hooks) | session BDC S14, VRC alpha 2026, tc_thermal, tc_tester, tc_cosmic, natural and forced; case rows pinned at step 0 (wiring) | | yes |
| 39 | Grid angles above 10000 | (no key) | yes, `unproven:` | nothing | | no: no key reaches it |
| 40 | The dirt hook's divided grip | (dirt level) | yes, `unproven:` | nothing (forcing +0x2280 is not enough) | | no: no key reaches it |
| 41 | Surfaces FX tyre model | cfg `surfaces_fx.ini [BASIC] ENABLED` + tyres `VERSION`>=10; `_SFX_*` keys; `[_EXTENSION] DISALLOW_SURFACESFX` | no (+0x43acd0, logged) | nothing (VRC alpha 2026 reaches it with SFX on) | | no: a cfg switch (tc_all reaches it with it on) |
| 42 | SFP tyre model | ext_config `SFP_TYRE_MODEL`, `data/sfp.ini` | no | nothing | | no: CSP refuses it with a car script |

### Suspension, chassis and the other data files

| # | Feature | Key or switch | Ported | What proves it today | ⚠ | tc_all |
|---|---|---|---|---|---|---|
| 43 | COSMIC suspension | suspensions.ini `TYPE=COSMIC`, `[COSMIC] ENABLE_WHEEL_BODIES`, bodies, joints, coil-overs, torsion bars; its engine maps (+0x8354b0); the tyre contact's cosmic route | no (C8); the tyre step's cosmic term is ported (`tyre_finish`) | the term: session tc_cosmic (VRC alpha 2026's data) | | no (C8) |
| 44 | DWB2, damper LUTs, torque mode | suspensions.ini `[_EXTENSION] USE_DWB2`, `DAMPER_LUTS`, `TORQUE_MODE_EX`, `FIX_PROGRESSIVE_RATE`, `SEPARATE_BSH_GAPS` | no | nothing (set by 7) | | later |
| 45 | Extra links | `[_EXTRA_LINK_n]` | no | nothing (set by none) | | later |
| 46 | Chassis flex | `[_EXTENSION_FLEX]` | no | nothing (set by none) | | later |
| 47 | Anti-roll bar extension | `[ARB] EXTEND`, `FRONT/REAR_MOTION_RATIO` | no | nothing (set by 5) | | later |
| 48 | Damper hysteresis | dampers.ini | no | nothing (set by 3) | | later |
| 49 | Bump-stop stacks | bumpstops.ini | no | nothing (set by 7) | | later |
| 50 | Brakes extension | brakes.ini `[_EXTENSION]`, `[TEMPS_*]` | no | nothing (set by 6) | | later |
| 51 | Engine extension | engine.ini `EXT_GAS_CURVE`, `EXT_SPIN_DELAY`, `WATER_*`, `ENGINE_MAPS`, `PEDAL_MAPS`, `BODY_TORQUE_MULT` | no | nothing | | later |
| 52 | Drivetrain extension | drivetrain.ini `[DAMAGE]` torque thresholds, `DIFF_*` extensions, `CLUTCH_LUT`, `AWD2_INVERTED`, `SUPPORTS_MANUAL_CUTOFF` | no | nothing (set by none) | | later |
| 53 | Autoclutch extension | drivetrain.ini `[_EXTENSION_AUTOCLUTCH]` | no | nothing (set by none) | | later |
| 54 | Aero maps and fans | aero.ini `[MAP_n]` | no | nothing (set by none) | | later |
| 55 | Colliders extension | colliders.ini `[_EXTENSION]`, per box `STIFFNESS`, `DAMPING`, `FRICTION`, `MAX_WEAR`, capsules, curves | the gate only (`core_car`: such a car has no box floor) | nothing (set by 4) | | later |
| 56 | Traction control 2 | electronics.ini `[TRACTION_CONTROL_2]` | no | nothing (set by none) | | later |
| 57 | CSP's controller inputs | ctrl_*.ini `INPUT=` (35 names, `SCRIPT_n`) | no | nothing | | later |
| 58 | Setup controllers | setup.ini `EXT_CONTROLLER`, `EXT_ENABLED_WITH`, `EXT_VISIBLE_WITH`, ... | no | nothing | | later |

### Car script (data/script.lua; `csp::car_script`, proven by replaying CSP's tape, not wired into the drive)

| # | Feature | Key or switch | Ported | What proves it today | ⚠ | tc_all |
|---|---|---|---|---|---|---|
| 59 | Script host: load, `update(dt)`, the view | `data/script.lua`, `ac.accessCarPhysics` (cphys0) | yes | case `script` RSS 3, VRC lithium 2023, tc_all (C7) | | yes |
| 60 | Script setup values | setup.ini `[CUSTOM_SCRIPT_ITEM_n]`, `ac.getScriptSetupValue` (cphys62) | yes | case `script tc_all` (C7) | | yes |
| 61 | `ac.setEngineRPMLimit` and `car.rpmLimiter` | cphys66 (b false) | yes; C7 fixed two things a moving limit showed (below) | case `script tc_all` (RSS 3's limit never moves) | | yes |
| 62 | The limiter hook | cphys66 with b true (+0x59cae0) | no (names itself, stops) | nothing | | no: stops the script |
| 63 | `ac.overrideCarState`, numbers and booleans | nativf 0x196e70f4, 13 car + 11 wheel keys | yes | case `script` RSS 3, tc_all | | yes |
| 64 | `ac.overrideCarState`, other value types | | no (stops) | nothing | | no: stops the script |
| 65 | `ac.DataLUT11` / `ac.DataLUT21` | `lj_lut_*`, `lj_lut2d_*` | yes (`lua_natives`) | case `lua env`, `script tc_all` | | yes |
| 66 | `ac.ControlButton`, not the player's | `lj_binaryinput_*` (null button) | yes | case `script` RSS 3, tc_all | | yes |
| 67 | `ac.ControlButton` pressed | the player's bindings | no | nothing (the oracle cannot press one) | | no: the oracle cannot press it |
| 68 | `ac.INIConfig.carData`, plain files | C6b part 5 | yes | case `lua env`, `script tc_all` (car.ini) | | yes |
| 69 | `ac.INIConfig.carData` of tyres.ini | CSP's generated tyres (sub_180914710) | no (names itself, stops: found by tc_all) | nothing | | no: stops the script |
| 70 | `ac.encodeBase64`, `ac.structBytes`, `ac.getPatchVersionCode` | | yes | case `lua env`, `script tc_all` | | yes |
| 71 | `ac.decodeBase64`, the random seed | | yes | case `lua env` | | no: the seed is random, decode left to `lua env` |
| 72 | Sim and car state, the 5 ported fields | `isInMainMenu`, `isSessionStarted`, `index`, `rpmLimiter`, `isAIControlled` | yes | case `script` (sim read watch) | | yes (3 of them) |
| 73 | Sim and car state, the other ~75 fields | | no | nothing | | later |
| 74 | The other car-script natives | about 80 of the 82 slots, ~95 `ac.*` functions | no (each names itself and stops) | nothing | | later |

### CSP configs

| # | Feature | Key or switch | Ported | What proves it today | ⚠ | tc_all |
|---|---|---|---|---|---|---|
| 75 | Car configs (CSP's shipped, the car's `ext_config.ini`), INIpp with Lua, filters | `extension/config/cars`, `<car>/extension/ext_config.ini` | yes (`config`, `inipp`, `filter`) | case `configs`, `inipp` (every installed file) | | no: no physics key of it is ported |
| 76 | ext_config.ini physics keys | `SFP_TYRE_MODEL`, `COLLIDER_n_SPARKS_AS`, ... | no | nothing | | later |

### CSP's general.ini switches (the player's cfg, not a car's)

| # | Feature | Key or switch | Ported | What proves it today | ⚠ | tc_all |
|---|---|---|---|---|---|---|
| 77 | Wheel angles | `[PHYSICS_EXPERIMENTS_DONE] RANDOMIZE_WHEEL_ANGLES` | as 0 (rustyAC's CSP mode) | case: every csp case runs with 0 | | n/a |
| 78 | Smooth collisions | `SMOOTH_COLLISIONS` | yes (`csp_collide`, `csp_ttl`) | case `collision`, `core`, rows | | n/a |
| 79 | Mesh colliders | `ENABLE_MESH_COLLIDER_SOONER`, `CLAMP_MESH_COLLIDERS` | yes (`collider`, `core_car`) | case `core`, rows | | n/a |
| 80 | Wheel-car contacts | `WHEEL_CAR_CONTACTS` | yes (`tyre_proc`'s gate) | forced (C5l Resume 21) | | n/a |
| 81 | Non-finite guard | byte +0x280320f | yes (`core_body`) | case rows | | n/a |
| 82 | Sliding fix / brakes limit | +0x2803206 | yes (`tyre_finish`) | session (default) | | n/a |
| 83 | Tyre surface switches | `TYRE_SHIFT_SURFACE_PROPERLY`, `TYRE_SINE_ALTERS_NORMALS`, `TYRE_PERLIN_SURFACE_NOISE` | yes (`tyre_frame`, `tyre_cast`) | session (default on; off forced) | | n/a |
| 84 | The other experiments | `[PHYSICS_EXPERIMENTS]`, `[OTHER_EXPERIMENTS]`, `[PHYSICS_EXPERIMENTS_DONE]` (physics_config_and_api.md 3.1.1-3.1.3) | no | nothing | | n/a |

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
