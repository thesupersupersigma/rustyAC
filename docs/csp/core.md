# Task C5a: CSP's physics core, surveyed, and the plan to port it

Plan row **CSP-3** follow-up ([plan.md](plan.md), [port_c4.md](port_c4.md)). CSP 0.3.2-preview2, build
4305 ([version.md](version.md)). Every `dwrite+0x…` offset is build 4305's, relative to the DLL's base.
Nothing is ported in C5a: this page is the map and the plan. Task C5b ran plan parts 1 and 2
([below](#task-c5b-a-real-track-and-three-cars)).

## Resume here

| Step | State |
|---|---|
| 0. release v1.1.1 | done (tag `v1.1.1`) |
| 1. IDA survey + breakpoint log in `csp_oracle` | done (this page) |
| 2. plan | done (last section) |
| C5b 0. stale `cardata/` copy of `rss_formula_rss_3_v6` | done: proof area `csp` says "content changed" |
| C5b 1. `csp_oracle --track` on Spa, repeatability, ray path | done |
| C5b 2. three-car origin contacts | done: car 0 of three = one car |
| C5b plan update | done (Plan) |
| C5c 0. release notes from `docs/releases/<tag>.md` | done |
| C5c A. CSP's ODE release | done: ODE master `66615b8a` (2025-01-05), [below](#task-c5c-csps-ode-release) |
| C5c B. `rustyac-ode` generic, f64 proofs | split into parts 3 (C5c) and 4 (C5d) (rule 32) |
| C5c B0. does CSP call `dWorldStep`? | done: yes, every step; QuickStep never runs for cars ([answer](#does-csp-call-dworldstep-yes-every-physics-step)) |
| C5c B1. `rustyac-ode` generic over the number type | done for rotation and mass: 7 f64 functions bit-identical to CSP's ([below](#part-3-step-1-rotation-and-mass-in-double)); Vanilla unchanged |
| C5c B2a. are CSP's matrix / LDLT loops vectorised? | done: partly, the LDLT / L1 solves are scalar ([answer](#part-3-step-2-vectorised-loops-and-odemath)) |
| C5c B2b. odemath helpers in f64 | done: `dxSafeNormalize3` bit-identical to CSP's; the other helpers have no out-of-line copy in CSP, proven inside their callers ([below](#part-3-step-2-vectorised-loops-and-odemath)) |
| C5c B2c. body integration in f64 | done: `dxStepBody` bit-identical to CSP's ([below](#part-3-step-2c-body-integration-in-double)) |
| C5c B2d. joint rows in f64 | done: ball and fixed `getInfo2` bit-identical to CSP's; CSP has no hinge; ray-vs-trimesh moved to part 8 ([below](#part-3-step-2d-joint-rows-in-double)). Part 3 done |
| C5d 1.1 solver kernels in f64 | done: master's LDLT factor, L1 / L1T solves, dots, `dxLDLTAddTL`, `dxLDLTRemove` bit-identical to CSP's ([below](#task-c5d-part-1-step-1-solver-kernels-in-double)) |
| C5d 1.2 `dSolveLCP` in f64 | done: `csp_lcp::solve_lcp` bit-identical to CSP's on 96,000 problems ([below](#task-c5d-part-1-step-2-dsolvelcp-in-double)) |

| C5d 1.3 contact rows, fixed joint's other path | done: `csp_contact::get_info1` / `get_info2` bit-identical to CSP's on 1.2 M contacts; the other fixed path decoded, not ported ([below](#task-c5d-part-1-step-3-contact-rows-and-the-fixed-joints-other-path)) |

| C5d 2.1 dball rows | done: `csp_joints::dball_get_info2` bit-identical to CSP's on 1.2 M joints ([below](#task-c5d-part-2-the-car-islands-and-dball)) |

| C5d 2.2 `dxStepIsland` in f64 | done: `csp_step::step_island` bit-identical to CSP's on 1,200 recorded car islands (bodies, joint feedback, solver inputs) ([below](#task-c5d-part-2-dxstepisland-in-double)). C5d done |

| C5e 1. CSP's world step decoded | done: `+0x92e4a0`, workers 0 and > 0 paths, auto-disable, island builder ([below](#task-c5e-csps-world-step)) |
| C5e 2. `csp_world::CspWorld::step` in f64 | done: 600-step Spa worlds of 1 and 3 cars of both proof cars bit-identical to CSP's, recorded at workers 0 and 7, the two recordings the same ([below](#task-c5e-csps-world-step)). C5e done |

| C5f 1. collision decoded, colliders on Spa | done: one pair, box against trimesh; `csp_btl` / `csp_opcode` / `csp_space` bit-identical to CSP's ([below](#task-c5f-csps-collision)) |
| C5f 2. reduction, contact joints, switches | done: `csp_reduce`, `csp_collide` bit-identical to CSP's; "soft deep" is the one step switch on |
| C5f 3. collision step, world on its own contacts | done: `csp_collision`; 600-step Spa worlds of 1 and 3 cars of both proof cars identical on the port's contacts. C5f done |

| C5g 1. wrapper calls recorded | done: `csp_oracle` kind `p`/`o` breaks log every outermost call into a `cphys::` wrapper and its return (records 7/8, `CSP_ORACLE_BREAK_SETUP=1` also logs the set-up); the switches decoded ([below](#task-c5g-csps-car-wrappers)) |
| C5g 2. port fed live, set-up compared | done (bodies, joints): `rustyac_ode::csp_core` fed every outermost call in process (`CSP_ORACLE_PORT=1`, `tools/csp_oracle/src/port.rs`); F2004: 6 bodies, 20 DBall + 1 fixed joint and their nodes identical at both step-0 world step entries, 85 set-up getter answers bit-exact. Getters after a world step are wrong until the port steps |
| C5g 3. car geoms, placement, the step | done: `csp_core` makes the car's boxes and mesh collider, places them with the car step's "Prepare spaces" (`+0x1688ab0` on the car container) and steps the world with its own collision; 600 Spa steps of F2004 and RSS3 with nothing copied but the track's and the car mesh's built trimesh data: 1200 world step entries each, bodies, joints, nodes, car spaces, geoms, boxes, OPCODE caches, kept pairs identical, 95655 / 83092 getter answers bit-exact. Part 1 done ([below](#part-1-proof)) |

| C5g 4. car against car | done: the car container's self-collide on the prepare's table, `dSpaceCollide2` of car spaces, `+0x92bab0`, the load reduction `+0x169fd90`, CSP's trimesh-trimesh collider (`csp_ttl`), two-body contact joints, kept car pairs; two F2004 touching on Spa, 1600 steps, 3200 world step entries identical with nothing copied, contacts word for word ([below](#part-2-car-against-car)). Proof area `csp` cases `core <car> <n>`. Part 2 done |

| C5g 5. Vanilla checks | done: `--quick` all areas identical (physics 9/9, fresh 63/63) except C5f's 4 `collision` cases, whose harness still marked car geoms dirty in the dynamic step and built no container table; the harness now takes CSP's flags after the prepare and builds the table, 4/4 identical |

| C5h 1. Embree linked, CSP's raycaster | done: `rustyac-ode` feature `embree` builds Embree 3.13.4 as CSP did (`build.rs`); `csp_ray` = `+0x932900`'s Embree half; every Embree ray of both proof cars identical to CSP's, at SSE2, AVX and AVX2 ([below](#task-c5h-the-tyre-rays)) |
| C5h 2. ODE's ray | done: `csp_raycast` = `+0x926270` in f64; 19,387 rays per car identical to CSP's with `ODE_BATCH_RAYCAST=1`, and every ODE ray of the default mode; builds for wasm |
| C5h 3. the whole world with own rays | done: `csp_core` casts the set-up's and the tyres' rays itself (Embree scene from the track's meshes, ODE ray on its own track space); 600 Spa steps of both cars and 1,600 of two F2004 touching identical with nothing taken from CSP |
| C5h 4. Vanilla | see [below](#vanilla-c5h) |

| C5i sizing | stopped before part 1 step 1 (rule 32): part 9 is 4-7 sessions, not 1-2 ([below](#task-c5i-sizing-the-whole-car)) |
| C5i-a 1. CSP's set-up from rustyAC's loaders | done: track, car boxes and mesh collider (`CLAMP_MESH_COLLIDERS`) 0 differ for both proof cars; the `core` cases run on them; `csp_ttl` b-major fix ([below](#c5i-a-part-1-csps-set-up-from-rustyacs-loaders)) |
| C5i-a 2. `PhysicsCore`'s second backend | done: `rustyac --csp` steps `csp_core`; smoke case `csp/smoke`; Vanilla bits and step time unchanged ([below](#c5i-a-part-2-physicscores-second-backend)) |
| C5i-a 3. Embree in `rustyac.exe`, CI, release | done: x64 Windows builds link Embree; uncached release build 24 min 52 s ([below](#c5i-a-part-3-embree-in-rustyacexe-ci-and-the-release)) |
| C5i-b 1. CSP's own record | done: `states.bin` per step, repeatable; `--compare-states` checked on Vanilla (1071 of 1106, the rest view-only) ([below](#task-c5i-b-the-whole-car-against-csp)) |
| C5i-b 2. rows | done: three C5i-a wiring mistakes fixed (lone car, `no_finite`, fixed joint ERP); proof cases `csp/row …` DIFFERENT, first difference CSP's tyre step (b) |
| C5i-b 3. CI's Embree, shortcut lists | done: one Embree build per CI cache miss (`RUSTYAC_EMBREE_LIB`); strut cars and loose-object tracks listed |
| C5i part 3 | done, nothing to change: the `csp` area keeps no results (CSP and the port run live on one CPU), and the port's Embree has CSP's ISA set, so both take SSE2 on the farm VM (Xeon E5620: SSE2, SSE4.2; no AVX, AVX2, AVX-512, FMA3) and AVX2 on this PC (i9-9980HK: all but AVX-512) |
| C5i-c 0. the C runtime | done: Windows builds link it statically (Embree `/MT`, `+crt-static`); no VC++ redist DLL imported ([below](#task-c5i-c-the-c-runtime-csp-modes-refusals-the-car-collision-callback-two-cars)) |
| C5i-c 1. strut cars, loose objects | refused, not ported: such a session runs Vanilla's core with CSP's data and says so; case `csp/strut abarth500` |
| C5i-c 2. callback `+0x587cc0` | done: `csp_hit`, equal to CSP's at every call of every row (break kind `f`) |
| C5i-c 3. Spa's track config | answered: real CSP gives an extended car CSP's air (the port is right); the oracle skips CSP's car-load finisher, RSS 3 row pinned EXPECTED |
| C5i-c 4. two cars | done: `oracle_gap`, row `csp/row ks_ferrari_f2004 two`; car 1 differs from step 1 (also in Vanilla), DIFFERENT |

| C5j 0. two cars' second car | done: it stood 19 cm into the climbing road; `oracle_lift` lifts it 0.2 m, car 1 matches to step 171 ([below](#task-c5j-csps-tyre-step-for-stock-cars)) |
| C5j 1. survey | done: CSP's tyre step runs Vanilla's for stock cars (no tyre extension) but for `updateAngularSpeed`'s tail |
| C5j 2. port | started: that tail ported (`angular_speed_tail`), bit-equal in process (kinds `U`/`V`); F2004 lap row's first difference step 2 → 63 |
| C5j s2 1. body difference | done: the lap tape had no collide keys (row set-up); CSP's car step sets the sleep limit to 250 frames (ported); F2004 lap/wall rows differ only in `tyre_grain` from step 1417/1414, the two-car row at the cars' contact (step 620) |
| C5j s2 3. RSS 3 air | more than small: the finisher's record wakes record-dependent CSP code (air, dirt, splines) that needs session objects the oracle lacks; pin stays |

| C5j s3 1. `tyre_grain` | done: the port's step was right; its `--physics-states` record left grain/blister 0 (`view.rs`); F2004 lap/wall rows IDENTICAL past the view list |
| C5j s3 2. two-car contact | done: the row ran the game's car on csp_oracle's stand-in box collider; `CSP_ORACLE_LOADER=use` on the rows, two-car row IDENTICAL past the view list |

| C5k s1 part 1. finisher | done: csp_oracle runs CSP's car-load finisher (record, trails array, stand-ins); RSS 3's air is CSP's (1.1128, the port's); the air pin goes |
| C5k s1 part 2. survey | the first record-woken difference is CSP's Lua car script (`data/script.lua`), held in the oracle; pin moved to it |
| C5k s2 1. frame count | no physics reader; past 10 the script path faults on the game window (+0x2820640): RSS 3 pinned "Lua car script: needs the Lua host (phase 2)" |
| C5k s2 2. record without script | BDC S14 (record, no script): the record turns on CSP's own tyre contact (+0x6a0570), not ported (2-4 sessions); row `bdc_streetspec_s14_v4 lap` pinned at step 0 |
| C5k s2 3. installed cars | record ⇔ car.ini `VERSION=extended-N`: 19 of 210 cars; 9 of them carry a car script |
| C5k s2 4. record by default | on for every csp case but RSS 3's (its record holds the car on the script); `words` passes with +0x3d10 on CSP's own list |
| C5k s2 5. phase 2 sizing | Lua host + the scripts' ~35 `ac.*` calls: about 7-10 sessions, needs LuaJIT (a new dependency) |
| C5l s1 part 1. survey | record on: 60 functions per step vs 22; CSP's own ray grid, contact and forces (11 rows); all ten BDC cars the same path; about 10-14 sessions, stopped before a port |
| C5l Resume 17. car mesh on the track | `rustyac_ode::csp_collide` takes a car mesh collider against the track (+0x92ce22): tagged surface (mode 28902, plane-space motion), the normal smoothing (`SMOOTH_COLLISIONS` on now and off at the core's creation; per-world state), the soft branch (d² on mu, bounce, erp/cfm and the callback's mass scale); kind `j` tc_thermal lap 917 calls (351 mesh, 214 soft) 0 differ, forced (`CSP_ORACLE_JOINTS=1`) 730 / 0 with every branch; callback 0 mass scales differ, pin taken out; BDC S14's lap makes no contact; `csp_hit` NaN speed fix |
| C5l Resume 26. row 8 | not reached in a race: +0x6a84a0 runs only from CSP's detour of acs `addTyreForcesV10`, which acs's own `Tyre::step` calls, which CSP's record step runs only for a car without an extension, and the detour then finds none (one lookup by car+0x3e9c, one by t+0x654). Callees named (camber with CSP's UCRT `asinf`, `_fdtest`, SCTM static DY/DX, the dirt detour); ports kept as scratch patches, not committed; fresh area 67/67; NaN rules unit test from CSP's captured inputs |
| C5l Resume 30. 2D maps, C8, BDC S14's functions | the 2D maps (cfg+0x208 and the camber maps) proven on tc_tester/tc_cosmic (kinds `Z`, `^`); C7 is the test-car task, the COSMIC port is **C8** (survey: three VRC cars plus tc_cosmic, XL 10-15 sessions); every one of BDC S14's 22 functions placed: ported and proven in process (kinds `~`, `+`: `csp::tyre_sectors`, `csp::tyre_heat` with +0x6ad790 and +0x8f15d0 that Resume 28's list missed, `csp::hub_camber`, `csp::core_body::vector_to_world`) or found not to need a port (the shared-memory export, scene plumbing, glue); csp case `kinds bdc_streetspec_s14_v4` (every in-process kind, 300 steps, about 12 s). Left: S14 0, tc_tester 2430, tc_thermal 2696 instructions; S14's row needs the wiring |
| C5l Resume 29. names, who needs what, SCTM::solve's body | IDA names: the VRC/tc_cosmic "extension objects" are CSP's COSMIC suspension (`cphys_suspension_cosmic`), +0x8354b0 its engine maps, so those rows (1905 instructions) go with the COSMIC port (C8; Resume 30: not C7, which is the test-car task); order from now on BDC S14 (1939 left), tc_tester, tc_thermal (4635 for the three); SCTM::solve's body and detour `csp::sctm::solve` / `detour` kind `^` 0 differ on five cars natural, forced and airborne (and f2004's acs branch); CSP's tanf without FMA3 = `pure::tanf` over 2^32; about 4-6 sessions left |
| C5l Resume 28. inventory, SCTM callees, row 8 | the inventory of every CSP function an extended car's step reaches (five cars, 4630 breaks from the running game): 7429 instructions left to port in 44 functions (row 8's body 1958, SCTM::solve's body 920, the VRC/cosmic extension objects ~1900, row 11 ~850, row 10's tail ~680, CSP's thermal hooks ~360), about 6-8 sessions with the wiring; SCTM::solve's seven callees `csp::sctm` kind `Z` 0 differ natural and forced; row 8 is reached (VRC, RSS 3, the test cars) and its callees are proven (kind `%`: `W` was row 7's); tanf = `pure::tanf` |
| C5l Resume 27. SCTM::solve, the ghost category, row 8 count, getPhysicsState | +0x69100e is CSP's `SCTM::solve` detour calling its own body +0x68fd60 for every wheel of every extended car (from acs `Tyre::addTyreForces`): on the wiring's path, ~2.4k new instructions, about 2 sessions; csp_oracle's ghost track gives the objects their real category back (mask dropped, f2004 lap IDENTICAL); CSP rows fail if row 8 is entered (0 on f2004 and BDC S14); the getPhysicsState hook +0x590220 named (wheel speeds low-passed 0.25 against the buffer's old values, `acc_g` ramp, plane from +0x1111d20), not ported (0.5-1 session); row 8's callees committed unproven; wiring not started |
| C5l Resume 25. G7 part 2, the four branches | `csp::tyre_finish::torque` (+0x6a582b..+0x6a5bda: the wheel's gyroscopic torque to the suspension, the cosmic split, x86's NaN rules spelled out) kind `J` 0 differ on ten 4000-step laps (BDC S14, VRC alpha 2026, tc_thermal, tc_tester, tc_cosmic, natural and forced); part 1's four branches reached: volume curve = tyres.ini `PRESSURE_GAIN_MAP` on the default compound, +0x308 = CSP's tyre tester (`data/tyre_tester.ini`, offline races; forced on), cosmic = suspensions.ini `[COSMIC] ENABLE_WHEEL_BODIES=1`; row 8 surveyed |
| C5l Resume 24. G7 part 1 | `csp::tyre_finish` (+0x6a511d..+0x6a57a3 + the debug write ..+0x6a582b: the brake limit, driven t+0x53c, the lock test, the gas-law pressure) kind `J` 16000 calls a lap on BDC S14, VRC alpha 2026 and tc_thermal, natural and forced, 0 differ; four branches unproven and logged (cosmic, +0x308 overrides, volume curve); part 2 (+0x6a582b..+0x6a5c47, the hub torque) not ported; the flag bytes +22/+17 named |
| C5l Resume 23. Surfaces FX, three bytes | the extension's +0x268 = Surfaces FX (+0x43add0: `surfaces_fx.ini [BASIC] ENABLED`, default 0, and tyres.ini VERSION ≥ 10); VRC alpha 2026 takes `map` on every call with it on, 0 differ; port 2-3 sessions, not started (rule 32); +0x2803214/5/6 = `[PHYSICS_EXPERIMENTS_DONE]` `TYRE_SHIFT_SURFACE_PROPERLY` / `TYRE_SINE_ALTERS_NORMALS` / `TYRE_PERLIN_SURFACE_NOISE` (true); G7 sized, not started |
| C5l Resume 22. glue G5 / G6 | `csp::tyre_end` (G5 +0x6a44a4..+0x6a4f66, G6 +0x6a4fd9..+0x6a5051, the shared end ..+0x6a511d) kind `X` 16000 calls a lap on BDC S14, VRC alpha 2026 and tc_thermal, natural and forced, 0 differ, every branch but +0x43acd0 (`_MAP`, no car sets one; logged); CSP's FMA3 `acosf` ported (85182 inputs differ from MSVCR120's), `turn`'s NaN fixed; +0x6a511d..+0x6a5c47 split off as G7 (not ported); +0x6a143f is a null test; wiring plan and the `WHEEL_CAR_CONTACTS` log line in the doc |
| C5l Resume 21. +0x8cae10 ported | `csp::tyre_proc::relax` (+0x8cae10 → +0x8ca8f0: the per-ray 15-value relaxation, 8-lane `rcpps` + Newton, the rest divided) inside `process`; kind `E` compares every ray entry (+4 and the values) bit for bit: 6 laps × 16000 calls, 0 differ, n > 15 and rest < 4 only forced; AMD note in platform_differences.md; `Extended+0x2160` put back by the step's end, confirmed in process; +0x925570 = `[PHYSICS_EXPERIMENTS] WHEEL_CAR_CONTACTS` (default off), wheel cylinders against other cars, sized 2-3 sessions, not ported; G2 / G3 (`single`, `track_ray`) never run naturally, forced 668 / 664 calls a lap on all three cars, every branch, 0 differ |
| C5l Resume 20. glue G1 (ray processing) | `csp::tyre_proc` (+0x6a27f7..+0x6a3993, exits +0x6a3972 / +0x6a3993 exact) kind `E` 16000 calls a lap on BDC S14, VRC alpha 2026 and tc_thermal, natural and forced, 0 differ; +0x8cae10 and +0x925570 taken as their answers (next); `ENABLE_MESH_COLLIDER_SOONER` = `[PHYSICS_EXPERIMENTS]`, default true, found in process |
| C5l Resume 19. glue G4 (Post RC) | the csp area owed by Resume 18: 75 / 73 identical, 2 different (`refused`, K2's), 3 expected; the glue mapped into six pieces; `csp::tyre_post` (+0x6a3f27..+0x6a449b: the down cast, the height byte +0x6a4468, t+0x3f4 / t+0x3e8, the straight-down probe) kind `Q` 16000 calls a lap on BDC S14, VRC alpha 2026 and tc_thermal, natural and forced, 0 differ; the hint's 303 changed results split (0 / 3 / 300) |
| C5l Resume 14. row 6/7 inputs, step-0 cause | `csp::tyre_d` (getDY/getDX +0x6aabf0/+0x6aad30, getCorrectedD +0x69ee20) and `csp::tyre_slip` (+0x8cae80) 0 differ in process with every reachable branch forced (kind `D`); BDC S14 step 0 = CSP's record tyre step (wheel 0 load halved), not the spawn; case `row tc_thermal lap` (test car reaching rows 7 and 8) pinned at step 0; wiring stopped (rule 32: the step's glue is not ported), 4-7 sessions |
| C5l Resume 13. CSP maths, row 7 ported | `rustyac_math::csp` (CSP's static sinf/cosf/expf/log2f on all 2^32 inputs, pow and powf on 2^32 random pairs, 0 differ; Windows = Linux digest); `csp::tyre_contact` (+0x6a7190 with load curve, RK4 damper): VRC alpha 2026 8000 wheel steps and RSS 3 2400, 0 differ, forcing `CSP_ORACLE_CONTACT` for the rest, cosmic route unproven; BDC S14 row unchanged (its tyres are below VERSION 10) |
| C5l Resume 11. clock guard, configs, row 5 done | csp_oracle refuses a future-dated cache; `configs` 6/6 (cache-hit-only entries counted); `csp::tyre_cast` (+0x6a5c50 with hysteresis, shifted casts, sink, sine, granularity, Perlin and simplex noise) 0 wrong on BDC S14, unreached branches forced; row 6 is not surface lookups (D by load goes with row 8) |
| C5l Resume 10. Spa crash, row 5 batch ported | the csp Spa crash was the oracle's own future-dated AI payload cache (`CSP_ORACLE_FILES=1` read log); `Scene::tyre_rays` = +0x91aac0 with its batch +0x922c00: 420094 rays 0 wrong on BDC S14, AVX2 (8-wide) and SSE2 (4-wide) |
| C5l Resume 8. record default, rows 3-4 ported | csp_oracle keeps the car's record (`CSP_ORACLE_RECORD=0` off), an armed C5l compare that never ran fails (exit 3); `csp::tyre_frame` (row 3) and `csp::tyre_grid` with CSP's sincosf (row 4) equal every step on BDC S14 and VRC alpha 2026 600 steps, unreached branches forced |
| C5l Resume 7. row 2 ported | `csp::tyre_rate` (+0x6a0893..+0x6a0cd7 with +0x8c8ff0/+0x8c9150): Tyre+0x14/+0x7c/+0x250/+0x560 and the smoothing state equal as bits every step, BDC and VRC 600 steps, tc_thermal/tc_master/tc_v3 300 |
| C5l Resume 7. master curve ported | USE_MASTER_CURVE (+0x8e5e10 fit, +0x8ee150 quadrature, +0x8e5720 Cholesky) and the empty PERFORMANCE_MAP; test car tc_master equal in process; VRC's resetSuspensionDamageLevel crash = oracle record 0 (`REC=1` drives) |
| C5l Resume 6. thermal + `_MAP` ported | `csp::tyre_thermal` (+0x8e6fb0) and the six `_MAP` holders; test-car root `tools/csp_oracle/testcars.py`; equal in process on VRC alpha 2026 (28 thermal), BDC S14 and tc_thermal / tc_v3 / tc_nofk / drm_aero; ice tyres equal with `CSP_ORACLE_ICE=1`; master curve, DEBUG, the IR-gravel skip not proven |
| C5l Resume 5. +0x8c0e40 ported | `csp::tyre_compound` (+0x8c0e40) on the generated tyres.ini: entries, count +0x240 and FREQUENCY records equal in process on BDC S14 (4 entries), VRC alpha 2026 (7) and the other nine BDC cars; `CSP_ORACLE_ILLEGAL` forces isTyreLegal (dropped and all-refused compounds equal); THERMAL_MODEL per-wheel objects (+0x8e6fb0) and `_MAP` objects (+0x8bbce0) not built |
| C5l Resume 4. extra tyres ported | `csp::tyre_gen` (+0x914710: +0x90c6c0, rain +0x9153f0, post passes); CSP's flattened tyres.ini after generation equal in process: BDC S14 516 lines 22 sections (4 compounds, rain added), VRC alpha 2026 1672 lines 35 sections; ice generators not ported (not reached) |
| C5l Resume 3. +0x8bc070 ported | `csp::tyre_ext`; in process 7927/7927 compared bytes equal on BDC S14 and VRC alpha 2026; 52 B not yet (+0x240, +0x2050..+0x2080, compound stage); extra-tyre generation mapped, not ported |
| C5l Resume 2 s1. key survey, dump | acd_check --keys: BDC sets only Vanilla keys (CSP keys all default), VRC alpha 2026 sets 88 (second car); CSP_ORACLE_EXT dump; LUTs already ported; extra-tyre generation is new row-1 scope; no port yet |
| C5l Resume 1 s1. row 1 keys | csp_oracle kind `K` logs the ini names: 137 tyre keys (21 LUTs) in a second loader +0x8c0e40; rows 1-2 about 3-3.5 sessions, not 1-2; stopped before a port (rule 32, disk under 18 GB) |

**Resume here:** C5l Resume 8 made the oracle keep the car's record by default (a C5l compare that
never ran now fails) and ported rows 3 (`csp::tyre_frame`) and 4 (`csp::tyre_grid`, CSP's sincosf),
equal every step on BDC S14 and VRC alpha 2026. Resume 10 ported row 5's batch (`Scene::tyre_rays`, +0x91aac0), Resume 11 its caller (`csp::tyre_cast`, +0x6a5c50) and found row 6 to be the friction D by load, Resume 13 CSP's own maths (`rustyac_math::csp`) and row 7 (`csp::tyre_contact`, +0x6a7190). Resume 14 ported getDY/getDX, getCorrectedD and +0x8cae80 (`csp::tyre_d`, `csp::tyre_slip`) and stopped before the wiring. Resumes 19-22 ported the glue's G4 (`csp::tyre_post`), G1, +0x8cae10, G2 and G3 (`csp::tyre_proc`), G5 and G6 (`csp::tyre_end`). Resume 23 found the extension's +0x268 (Surfaces FX, a CSP config switch; port 2-3 sessions, not started) and the three bytes' ini names, and sized G7. Resume 24 ported and proved G7 part 1 (`csp::tyre_finish`), Resume 25 part 2 (`csp::tyre_finish::torque`) and reached part 1's four branches with two test cars. Resume 26 found row 8 (+0x6a84a0) not reached in a race (dropped). Resume 27 found CSP's own `SCTM::solve` body (+0x68fd60) on every extended car's path. Resume 28 took the inventory from the running game ("C5l Resume 28": 44 functions, 7429 instructions left), ported and proved SCTM::solve's seven callees (`csp::sctm`) and found row 8 reached after all (VRC, RSS 3, the test cars; its callees proven). Resume 29 named the rest (the VRC/tc_cosmic rows are CSP's COSMIC suspension: C8, its own task), set the order (BDC S14's rows, then tc_tester's, then tc_thermal's) and ported and proved SCTM::solve's body and detour (`csp::sctm::solve`, kind `^`). Resume 30 proved the 2D maps, surveyed C8 and placed all of BDC S14's functions (ported and proven in process, or no port needed; csp case `kinds bdc_streetspec_s14_v4`). Resume 31 checked Resume 30's two open values (the grid-fill byte is set naturally on tc_thermal; acs's cp / practical branches equal on S14), ported and proved the step's prologue (`csp::tyre_step`, kind `~`) and wrote the Tyre's byte image (`csp::tyre_image`), the first piece of the wiring. Resume 32 listed the step's 456 blocks by piece, ported and proved the compound select and reset (`csp::tyre_step`, kind `~`, forced), found the hub swap unreachable, and moved the first three pieces' readers into the port over `csp::heap::Mem` (kinds `T`, `F`, `Y` now run them). Resume 33 built record e and the per-car images (`csp::record`) and the axle tables (`csp::tyre_grid::table`). Resume 34 answered +0x6cf (the engine has a turbo; it fixed C4a's engine air) and gave the driver's heap a guard on bytes the builder never wrote. Resume 35 proved the engine air's branch in process (S14 constant, 350z law, bmw_1m formula), moved proc/post/end/finish's memory reads into the port (`with_mem`, proven by `kinds`) and listed the 82 step locals the driver passes. Resume 36 wrote the driver (`csp::tyre_driver`, pieces 1-4) and its join (kind `&`); Resume 37 ran the joins on the builder's car, PhysicsEngine and avatar (equal to the game's, 0 differ for pieces 1-4), showed each join's check fails with its piece left out (`CSP_ORACLE_JOIN_SKIP`), and counted the code between the proven pieces (piece 5's head, loop stores and tail; piece 6's surface list). Resume 38 joined pieces 5 (grid and cast) and 6 (ray processing) with their vectors, held lists, mix slot and surface list on the heap, 0 differ on ten cars, natural and forced (6 of 11). Resume 39 joined pieces 7 (the single and the track ray) and 8 (the post), 0 differ on ten cars as they drive and with every path forced (8 of 11), made the joins a csp case (`join tyre step`), and found that Resume 28's inventory had dropped 149 leaf hook targets: the thermal step's body +0x6a69a0 and three more functions S14 runs are not ported, so Resume 30's "all of BDC S14's functions" was not all. Resume 40 counted every function of the DLL a car's step reaches (S14: 849 instructions left in piece 10, the survey's 22,107 is 34,406: ratio 1.46), ported the wet grip and the water trails, and joined piece 9 (row 7, acs's addTyreForces with CSP's hooks and solve), 0 differ on the ten BDC cars as they drive and forced (9 of 11 for them; the cars of VERSION 10 and above stop at row 8's force call). Resume 41 ported piece 10's five functions (the thermal step's body +0x6a69a0, the blankets +0x6a6fe0, the sectors' heat +0x8c9f50 and its weight +0x8c9d00 with CSP's double exp, the air's pressure +0xb102a0), each 0 differ alone on the ten BDC and seven extended cars, every branch forced. **Resume here:** piece 10's join (G7 with acs's thermal step under CSP's hooks on the heap, one session), then 11 (a half), the loop behind `--csp-core`, S14's row and the nine other BDC cars (one): about two and a half sessions (see "C5l Resume 41" in [C5l](#c5l-csps-extended-tyre-contact)).

## The core in one paragraph

CSP replaces acs's ODE for every car through the `ksPhysicsCoreODEFactory::create` detour
(`dwrite+0x238c80` → creator `+0x6149c0`, a 13,016-byte `ode_impl_core`). Under it is a **full
ODE in double precision, newer than 0.13.1**, built from CSP's own tree (`C:\Development\ode-fresh`)
with trimesh (OPCODE, 16-bit indices, new collider), libccd (internal, cylinder / capsule / convex
pairs), multithreaded collisions and ODE's threading interface but **no** built-in thread pool: CSP
runs islands on its own job pool. The car-side objects are `cphys::` wrappers around ODE bodies,
geoms and joints. Tyre rays go through CSP's raycaster, which uses Intel Embree 3.13.4 unless
`ODE_BATCH_RAYCAST=1` asks for ODE's ray-vs-trimesh (the installed default is Embree, C5b).

## Types (vtables and creators)

The 18 `cphys::` RTTI names are interfaces; the concrete classes live in an anonymous namespace
(`?A0x6f542c96`). A class with no complete-object locator below is a pure interface.

| Type | vtable | Made by | Role |
|---|---|---|---|
| `ode_impl_core` (`ode64_core`, `IPhysicsCore`) | `+0x2304e10`, second interface `+0x2304ed8` | `+0x6149c0` | the world; vtable+0x10 = world step `+0x92e4a0`; second interface: `+0x92ee80`, `+0x92ff50` (create dynamic collider), `+0x92f1a0`, `+0x92f2e0` |
| `ode_impl_raycaster` | `+0x2304eb8` (`+0x35c190`, `+0x92b970` cast, `+0x926900`) | `+0x92fe80` | tyre / probe rays |
| `ode_impl_rigidbody_spec<Base>` / `<SplitAlong>` (`ode64_rigidbody`) | `+0x2305480` / `+0x2304cc0` | `+0x937d90`, `+0x937f90` | body + its geoms (`finalize_dynamic_collider`) |
| `ode_impl_dynamic_collider` (`ode64_dynamic_collider`) | `+0x23052f8` | `+0x926b20`, `+0x92ff50` | moving collision mesh |
| `ode_impl_body_collision_mesh` | shared_ptr block `+0x2304aa0` | | car collision mesh data |
| `ode_impl_collision_{box,plane,cylinder,sphere,capsule,custom,object}` | | | static / track geoms; `get_wall_cobj` dummy `+0x23055d0` |
| joints: ball `+0x23050a0`, slider `+0x2305088`, fixed `+0x23051f0`, distance `+0x23052b0`, angular motor `+0x2305208`, linear motor `+0x2305310`, damper `+0x2304f68`, shifting `+0x2304f80`, repairing `+0x2305148`, pits `+0x2304f58` | | | each over an `ode_impl_*_joint_base` interface (`damper_joint_base` `+0x2304f98`) |
| `ode_impl_ragdoll` (`ode64_ragdoll`) | `+0x2304fb0` | | driver ragdoll |
| `cphys_suspension_cosmic` / `_dummy` | `+0x22d4370` / `+0x22d4450` | `+0x592090` / `+0x591f50` | COSMIC and dummy suspensions |
| `non_joint` | `+0x23019c8` | | no-op joint |
| `cphys_script::impl::cphys_script_limp` | `+0x2301cf8` | `+0x84bcf0` | car-script limp mode |
| `virtual_surface` | `+0x23812d8` | `+0x164b960` | script-made surfaces |

## World set-up (`+0x91c630`, the function that prints ODE's build flags)

| Value | |
|---|---|
| gravity | (0, -9.806, 0) |
| ERP / CFM | 0.3 / 1e-7 |
| contact max correcting velocity | 3.0 |
| contact surface layer | 0.001 |
| quickstep iterations | 48 (SOR left at ODE's default) |
| core fields | +12796 = 50, +12800 = 150, +12816 = 1.0, +12824 = 0.05 |

ODE build string (`+0x23823d0`): `ODE_EXT_no_debug ODE_EXT_trimesh ODE_EXT_opcode ODE_OPC_16bit_indices
ODE_OPC_new_collider ODE_EXT_libccd ODE_CCD_IMPL_internal ODE_CCD_COLL_{cyl_cyl,cap_cyl,box_conv,cap_conv,conv_cyl,conv_conv}
ODE_EXT_mt_collisions ODE_EXT_threading ODE_double_precision`.

ODE version: the `StepIsland Stage*` names match 0.13.1's `step.cpp`, but `QuickStepIsland
Stage4LCP_*`, `ReorderPrep` and `ConstraintsReordering` are not in 0.13.1: they are the threaded
quickstep of the 0.14+ line (0.16.x). There is no version string; the exact release is found in
part 4 by comparing stage functions with the 0.14–0.16.x sources.

## Switches (CSP's `general.ini`, read by `+0x1402bd0`)

| Key | Default | Global |
|---|---|---|
| `MT_ODE_STEP` | 1 | `BYTE2(+0x2803220)` |
| `ENABLE_MESH_COLLIDER_SOONER`, `CLAMP_MESH_COLLIDERS`, `EXTEND_COLLIDER_BOXES` | 1, 1, 1 | |
| `HASH_SPACE_TRACK` (1 / 2 pick two space kinds) | 0 | |
| `HASH_SPACE_CARS`, `ISOLATE_CARS`, `WHEEL_CAR_CONTACTS` | 0 | |
| `TRIMESH_OBB_PREFILTER`, `TRIMESH_AABB_TEST` | 1, 8 | copied into ODE's trimesh globals by the core's creator |
| `ODE_BATCH_RAYCAST` | 0 | `BYTE3(+0x28031fc)` = use Embree: set when the key is 0, or always when the flag `[+0x2821078]+0x16` is set (`+0x13fdd06` in `+0x13fcd80`). C5a had this the wrong way round |
| `INTEL_EMBREE_ROBUST` | 0 | |

The `PHYSICS_EXPERIMENTS` keys are read only for an unlocked session (two config bytes clear and a
third set). Car-level switches (`RIM_COLLISION`, `SMOOTH_COLLISIONS`, `ODE_AFTER_GRAPHICS`,
`PARALLELIZED_CONTACTS`, `FIX_GROUND_COLLIDERS`, …) come through `+0x13fcbb0`.

## Step order

Static graph from `+0x92e4a0` ("ODE64: world step"), confirmed at run time by the breakpoint log
(below):

1. Skip when the late-step byte `+0x2803210` or `+0x27f92b6` is set (C4a: the game's own call is
   skipped; the oracle calls the world step itself).
2. Collision step: pending contact batches (`+0x92c9f0`) else the space collide `+0x92c2b0`
   (near callback `+0x9324a0` → `dCollide` `+0x1687280`, at most 32 / 8 / 16 contacts → CSP's
   contact reduction `+0x169fd90` / `+0x169f060` → contact joints `+0x92c9f0`).
3. `+0x91d670` on the world; the core's callback list; per-item `+0x92b140`.
4. With `MT_ODE_STEP` and workers: CSP's island builder `+0x168d1c0` (in CSP's `ode.cpp`), then the
   job pool `+0x5864f0` runs island jobs `+0x938c50`; the worker count is
   min(islands, threads), cut by a measured-time rule (core +12944). Without: ODE's
   process-islands `+0x16c7650` with the island stepper `+0x16c5850`, then `+0x16c6d00`.
5. Post-step body / joint flags; `+0x168ccc0` on the space.

Cars: `+0x67e2e0` steps each car (`+0x58afc0`) on the same pool when there is more than one car
and workers exist (jobs `+0x67eb80` / `+0x67e6d0` / `+0x67e690`), else in order.

Quickstep's constraint reordering (`+0x16bf520`) is the only user of `dRandInt` (`+0x16c0900`, seed
dword `+0x284dc20`) besides `+0x16c0780`.

### Breakpoint log in `csp_oracle`

`CSP_ORACLE_BREAK=rva,rva,…` (hex DLL offsets; suffix `d` also prints 12 doubles at `rdx`) puts an
`int3` on each address and logs `step thread rva caller rcx rdx r8 r9` to `breaks.txt` beside the
run's `steps.txt`. The steps are byte-identical with and without the log. Results (F2004, flat road):

| Run | What ran |
|---|---|
| 1 car, workers 0 | per step: `67ede0` → `67e2e0` → `58afc0`; world step; `92c2b0`; `91d670`; `16c7650` → `16c5850`; `16c6d00`; `168ccc0`. No contacts, no quickstep, no `dRandInt`, **no raycaster call** |
| 1 car, workers 7 | car step on a worker; world through `168d1c0` → pool → one island job |
| 3 cars, workers 7 | the three car steps on three threads at once |
| 3 cars | 3 contact batches per step near the world origin (x ±0.30, y 0.3–0.67, z ±0.5, depth up to 0.9) and 24–36 calls of the car collision callback `+0x587cc0` across all three cars; the same with the cars moved to x = 100 / 120 / 140 |

## Embree

| | |
|---|---|
| Version | 3.13.4 (string beside "Embree Ray Tracing Kernels") |
| ISAs built | SSE2, AVX (BVH4 + BVH8), AVX2 (only the triangle-mesh ISA and the BVH4 colliders); no SSE4.2 / AVX-512 kernels |
| Tasking | Embree's internal tasking system, device created with `threads=1` |
| Geometry | triangles only; scene quality HIGH; `RTC_SCENE_FLAG_ROBUST` only with `INTEL_EMBREE_ROBUST=1`; meshes added in the order of CSP's mesh list `+0x2885370` |
| Dispatch | at run time, by CPU: best of SSE2 / AVX / AVX2. CSP also picks its packet width from the device (8 if native RAY8, 4 if RAY4, else 1) |
| Used | by the raycaster when `BYTE3(+0x28031fc)` is set, i.e. `ODE_BATCH_RAYCAST` is 0, the default (`rtcIntersect1` in `+0x932900`); otherwise ODE's ray (`+0x926270`) |

**Does a hit depend on the CPU?** Yes, CSP's own does (C5h): pinned to SSE2 or AVX the F2004's
600-step drive hashes `1a094e29d506e081`, at AVX2 (this PC's default) `c26ebd88f4c50b6e`. The port
matches CSP at each ISA when both are pinned to it (`CSP_ORACLE_ISA`), so the farm VM (SSE2 only)
needs its own kept results for the `csp` rows, or every side pinned to one ISA.

**Port or link: link.** Embree is Apache-2.0; the car-physics tools are GPL-3.0-or-later, which may
use Apache-2.0 code ([LICENSING.md](../../LICENSING.md), SwiftShader is the precedent). Bit-exact
needs: 3.13.4, the same ISA set (`EMBREE_MAX_ISA`/`EMBREE_ISA_*` set to SSE2 + AVX + AVX2, internal
tasking), `threads=1`, quality HIGH, robust off, same geometry order, float vertices built from the
track mesh exactly as CSP converts them. Cost: a C++ build (CMake, MSVC) inside the tools, and no
browser build (Embree is SIMD C++; the browser keeps the ODE ray path). A Rust port of a HIGH-quality
SAH build with spatial splits, bit-exact, is several sessions on its own and is not worth it while
the default path does not use Embree. Do it only if part 1 shows Embree is on for the cars we prove:
**it is** (C5b: every tyre ray of the F2004 and of the extended `rss_formula_rss_3_v6_2026` on Spa).

Other open-source pieces: ODE itself (BSD-3, `rustyac-ode` already has 0.13.1's `dWorldStep`, LCP,
OPCODE and the box / trimesh colliders in float), libccd (BSD-3, inside ODE: not in `rustyac-ode`),
the newer threaded quickstep (BSD-3/LGPL dual like ODE: not in `rustyac-ode`). All are ported, not
linked, so the browser gets them.

## Answers to C4a's open questions

- **Q2, do CSP's workers take the 3 cars in parallel?** Yes: with workers the three car steps run on
  three threads at once (`+0x67e2e0` → pool). The world's islands also go to the pool. With workers
  0 (CSP mode, [port_c3.md](port_c3.md)) everything is on one thread.
- **Q3, why car 0 of three differs from one car from step 0.** With three cars, contacts appear
  every step at fixed points near the world origin and feed every car's collision callback; one car
  has none. They stay at the origin when the cars are moved away, so they come from geoms that do
  not follow the cars, most likely per-car colliders the oracle's stand-ins leave at their zeroed
  default. **C5b: wrong guess.** The geoms were the cars' own collision meshes, all three left at
  the world origin because CSP's `Car::forcePosition` never ran (section C5b). Fixed in the oracle.

## Plan

Each part ends bit-exact against `csp_oracle` running CSP's own code, the way C4a proved the air
density: same inputs through CSP's function and the port, every output compared as bits.

| # | Part | Sessions | Proof |
|---|---|---|---|
| 1 | `csp_oracle` on a real track (Spa, CSP track config stand-in) with breakpoints on the raycaster: which ray path the cars take, whether `ODE_BATCH_RAYCAST` is forced | 1-2 | **done in C5b** |
| 2 | Q3: owner of the origin contacts, fix the stand-in or document it | 0.5-1 | **done in C5b** |
| 3 | `rustyac-ode` generic over the number type (f32 Vanilla, f64 CSP; the float path's results must not move), then the code that is the same in 0.13.1 and `66615b8a` proven in double: rotation, mass, odemath and matrix helpers that did not change, body integration, ball / fixed rows (**done in C5c**; ray-vs-trimesh went to part 8, the LDLT / solve kernels to part 4: master rewrote them; CSP has no hinge) | 2 used (planned 4-6) | existing ODE proofs unchanged; each ODE function vs CSP's copy in-process, bits |
| 4 | the `66615b8a` code 0.13.1 does not have (C5d): `step.cpp` changes and the new LDLT / LCP solvers (CSP steps cars with `dWorldStep`, [answer](#does-csp-call-dworldstep-yes-every-physics-step)), contact and dball `getInfo2`, `matrix` changes (**done in C5d**, 1 session); the box / trimesh colliders that changed (1) and libccd pairs (1) moved to part 6. QuickStep (3,600 lines) only runs for islands whose bodies all carry CSP's flag `0x200`, never seen for cars: later, not counted | 1 used (planned 3.5-5.5) | per-stage in-process compare |
| 5 | CSP's world step: island builder, island jobs, worker count rule, post-step flags (**done in C5e**, 1 session; the space clean-up and geom flags go with part 6) | 1 used (planned 1-2) | whole world identical per step, workers 0 and 7 |
| 6 | collision: near callback, contact reduction, contact creation, the switches above; the box / trimesh colliders that changed (**done in C5f**: Spa uses box against trimesh only; libccd, car against car and the car collision callback go to part 7) | 1 used (planned 4-5) | contact joints identical per step, world on its own contacts |
| 7 | `cphys::` wrappers stock cars use: core, rigid bodies, dynamic collider, joints of the suspensions, raycaster, dummy suspension; and what CSP's loading jobs (AI grids, AI payloads, C5b) hand to the car | 2.5-4 | body states identical after set-up and per step |
| 8 | tyre rays: Embree linked, the default for every car (2-3); ODE ray path for `ODE_BATCH_RAYCAST=1` and the browser (1) (**done in C5h**, 1 session) | 1 used (planned 3-4) | hit points identical |
| 9 | whole-car rows in proof area `csp`, `rustyac --csp` steps CSP's core (C5i sized it: C5i-a 2-2.5, C5i-b 1-1.5, C5i-c 1-3) | 4-7 (planned 1-2) | rows identical on this PC |
| | **Total left after C5i's sizing** | **4-7** (part 9; after C5h: 1-2) | |

Later, not counted: QuickStep (bodies with CSP's flag `0x200`; who sets it is an open question), COSMIC, car-script limp, ragdoll, repairing / pits joints, virtual surfaces,
hash spaces (all off or unused for stock cars by default).

### Decisions

- Port ODE, link Embree (needed: C5b found it on for every car). ODE runs in the browser; Embree
  cannot, so the browser's CSP mode takes ODE's ray and is not bit-exact with the desktop's default.
- Prove each part in-process against CSP's own function before the whole car: a whole-car diff
  without them only says "different".
- Proofs on this PC only until a part shows no CPU dependence (Embree, FMA).

### Risks

- The ODE release behind `ode-fresh` may be a CSP-modified tree; parts 3-4 then compare against
  CSP's machine code instead of a source tarball (slower). **C5c:** it is ODE master `66615b8a`
  with at least the island-builder and contact-reduction changes listed there; every other
  function still has to be checked against that commit as parts 3-4 reach it.
- Island jobs on several threads: islands are independent, but CSP's measured-time worker rule
  makes the thread count vary run to run; part 5 must show the result does not depend on it.
- The float-to-double split in `rustyac-ode` could move the float path's last bits; part 3 guards
  with the existing proofs.
- CSP's loading jobs change the car's physics when they land (C5b). Which value they feed is not
  known yet; part 7 finds it.

## Task C5b: a real track and three cars

### Step 0: a stale `cardata/` copy

`rss_formula_rss_3_v6` was reinstalled (2026-11-17) and is no longer a CSP car (`car.ini` `VERSION=1`,
was `extended-1`); the git-ignored `cardata/` copy was the old one, so two `csp` cases said DIFFERENT.
The copy was remade the way it was made (`python tools/acd_extract.py --car <AC>/content/cars/<car>
--out cardata/<car>`) and the car moved to the area's plain list. The area now asks `acd_check
--only <car>` first and reports `SKIPPED | content changed: <car>, refresh cardata/` instead of
DIFFERENT when the install no longer matches the copy.

### Part 1: `csp_oracle --track <folder>`

`csp_oracle ... --track <AC>/content/tracks/spa --drive oracle/game/track_spa_lap.ryin` builds the
track with car_oracle's builder (`tools/car_oracle/src/track.rs`: the game's own `Track`,
`SurfacesManager` and `Track::addSurface` for all 455 physics meshes, ghost as the tape, the three
timing lines) and drives from the tape's spawn with car_oracle's session start setup (tyre compound,
setup screen defaults). Visuals are not loaded. What CSP needed around it:

| Need | Where | Stand-in |
|---|---|---|
| the `Track` inside its `TrackAvatar` at +0xf8, the avatar in the Sim global `+0x2820268` | CSP reaches the track through the avatar | `BuildPlan::in_avatar` |
| the Sim global `+0x2820e60` set before the track is built | AI-line detour `+0x5f1d60` (spline reversal check) reads Sim+0x128 | track built after the stand-ins; zeroed Sim: no reversal |
| track info global `+0x2821430` (+0x68 track name, +0x88 layout) | AI grid cache name in `+0x5f2920` | 0x200 zero block with the two strings |
| `Car::forcePosition` | CSP's hook `+0x58d7d0` teleports at once only off CSP's main thread (`+0x26bada8`, the loading thread); on it the call is queued (`+0x2814d78`) for its `PhysicsAvatar::stepCommandQueue` hook `+0x676470` | the oracle steps on its own physics thread, set up as CSP's `+0x67d6a0` does (FTZ+DAZ, `+0x2814e50`, `+0x67d8a0`), and runs that queue before each step |
| CSP's job pool (workers `+0x572660`, jobs queued or running at pool+696) builds AI grids and AI payloads after loading; when they land the car's tyres change | | the drive starts when every pool is idle (about 250 ms), as the game's loading screen would wait |
| `SurfaceDef` bytes no code sets (wav name after its NUL, padding) differ run to run | copied into the physics state | `BuildPlan::clean_surfaces` zeroes them |
| one physics state buffer per car | CSP's `getPhysicsState` hook `+0x590220` smooths wheel speeds against the buffer's old contents | |

Results (F2004, Spa, 60 s, 20001 steps): two CSP runs at workers 0 give the same `steps.txt` (car
and physics state, steps hash `53ce0e8f5ddf5716`). With `--vanilla` the chassis body matches
car_oracle's own game recording of `spa_lap` in 20001 of 20001 steps. Before the pool wait two CSP
runs split at a random step (35-51 with Embree, 7113 with ODE's ray): the jobs' timing.

**Ray path:** the installed `general.ini` has `ODE_BATCH_RAYCAST=0`, so `BYTE3(+0x28031fc)` = 1 (the
forcing flag is 0). Every tyre ray of the F2004 and of the extended `rss_formula_rss_3_v6_2026`
(4 per step, `Tyre::step` → `+0x92b970` → `+0x932900`) goes through Embree; ODE's ray `+0x926270`
runs once at set-up. With `ODE_BATCH_RAYCAST=1` in the run's `general.ini` the switch is 0 and the
rays take ODE.

### Part 2: the origin contacts

They were the cars' own collision meshes: under CSP `Car::forcePosition` was queued on the main
thread and never ran, so all three cars sat at the world origin inside each other (C5a's runs
too). With the physics thread the cars start at x = 0 / 20 / 40, no contact batch or `+0x587cc0`
call is left, and car 0 of three equals one car in car words and physics state for 2000 of 2000
steps (`car_random.ryin`, workers 0), CSP and Vanilla alike.

## Task C5c: CSP's ODE release

**Answer: ODE's `master` branch at commit `66615b8a` (2025-01-05, "Improve speed, accuracy, and
readability of dCollideBoxPlane"), double precision, plus CSP's own changes.** No tagged release
matches: the 0.16.x tags sit on a side branch and lack every feature below. How sure: high for
the lower bound (two independent body checks), medium-high for the upper bound (one missing
string, which CSP could have removed by hand).

| Evidence in `dwrite.dll` | Oldest ODE commit with it | Newest without it |
|---|---|---|
| strings `Stage4LCP_*`, `Stage6a` sync names | 0.13.2 | |
| asserts `!row1_norm_fault` (odemath), `nj < ~((atomicord32)0) / dJCB__MAX` (step) | 0.15 | |
| world set-up writes QuickStep's dynamic iteration fields (`qs` +172 = `(int)(+176 * 48)`, +200 = "dynamic on") | master `7811250d` (2019-02-21), not in any tag | |
| `dGetConfiguration` lists `ODE_CCD_IMPL_internal` and the `ODE_CCD_COLL_*` pairs | master `197ed3ff` (2020-02-19) | |
| `dWorldCreate` (`+0x168cf90`, 312 bytes): after `body_flags` / `islands_max_threads` come two more `unsigned` (0 = unlimited, then 1) before `wmem`: `stepping_max_threads`, `solving_max_threads` | master `2cebd640` (2024-12-29) | |
| box-vs-plane collider (`+0x169c2c0`, `colliders[1][4]` of the table the init at `+0x1686990` fills) sorts the three projected sides, writes the deepest corner first and goes on past four contacts | master `66615b8a` (2025-01-05) | |
| `dGetConfiguration` has no `ODE_EXT_inelastic_collisions` | | master `aff542d5` (2025-01-14) |

No `ode/src` commit lies between `66615b8a` and `aff542d5`, so the snapshot is exactly one tree.
`ODE_THR_builtin_impl` is missing too: ODE's thread pool was built out, CSP runs islands on its
own job pool (C5a).

### CSP's changes to that tree (known so far)

- Island builder (`+0x168d1c0`): asserts `islandCount <= (sizeint)INT_MAX`, a string in no ODE
  commit on any branch, so CSP edited the function.
- Contact reduction after `dCollide` (`+0x169fd90`, `+0x169f060`, C5a): CSP's own, not ODE.
- Build: `ODE_EXT_no_debug`, double, OPCODE 16-bit indices, no GIMPACT, no built-in threads.

Licence: `66615b8a`'s `LICENSE-BSD.TXT` and `LICENSE.TXT` are unchanged since 0.13.1 and the BSD text is the one in `crates/rustyac-ode/LICENSE-ODE`, so [LICENSING.md](../../LICENSING.md)'s ODE row (BSD-3-Clause) covers the f64 side as it is.

Not done: a function-by-function compare of every ODE function in `dwrite.dll` against
`66615b8a`. Parts 3 and 4 do it function by function as the in-process proofs reach each one; a
differing proof is then either a CSP change or a port bug, and the source of `66615b8a` tells which.

### Size of the gap to `rustyac-ode` (0.13.1 in float)

`git diff -w 0.13.1 66615b8a`, ignoring line endings, per file:

| File | + / - lines | Goes to |
|---|---|---|
| `rotation.cpp` | 0 | part 3 |
| `mass.cpp` | 3 / 3 | part 3 |
| `collision_kernel.cpp`, `collision_trimesh_ray.cpp`, `util.cpp` (islands) | 21-63 each | parts 6, 8, 5 |
| joints `ball` / `fixed` / `hinge` | 9-33 each | part 3 (no hinge in CSP) |
| `odemath.cpp` / `matrix.cpp` | 174 / 71, 211 / 125 | part 3 (`dxSafeNormalize3`), part 4 (the rest, with the solvers) |
| `joints/contact.cpp` | 206 / 198 | part 4 |
| `box.cpp`, `collision_trimesh_box.cpp`, `collision_trimesh_opcode.cpp` | 309 / 26, 169 / 237, 446 / 574 | part 4 |
| `quickstep.cpp` | 2668 / 786 (3,587 lines; `rustyac-ode` has no QuickStep) | part 4 |
| `step.cpp`, `lcp.cpp` + new `fast*_impl.h` LDLT solvers (~4,500 lines) | 620 / 408, 452 / 353 | part 4 (CSP steps cars with `dWorldStep`, below) |

Vanilla AC steps with `dWorldStep` (Dantzig LCP). CSP sets QuickStep's iteration count to 48 in
its world set-up, but does not step the cars with it:

### Does CSP call `dWorldStep`? Yes, every physics step

- Workers 0: the world step `+0x92e4a0` calls `+0x16c7650(world, info, dt, +0x16c5850)` then
  `+0x16c6d00` = `ode.cpp`'s `dWorldStep` body (`66615b8a` line 1879): `+0x16c5850` has the
  `m * dPAD(m)` A-matrix term of `step.cpp`'s `dxEstimateStepMemoryRequirements`, and
  `+0x16c6d00`'s call-count estimator `+0x16c5a10` returns `2 * n + 4` = `step.cpp`'s
  `dxEstimateStepMaxCallCount`.
- Workers > 0: CSP's island builder `+0x168d1c0` picks the estimator per island in `+0x168d180`:
  QuickStep's (`+0x16c1f80`, no m×m term) only when every body of the island has flag `0x200`
  (`+56`), else `step.cpp`'s. `0x200` is CSP's own: ODE's body flags stop at `dxBodyGyroscopic = 256`.
- Breakpoint counts, Spa, `track_spa_lap.ryin`, 600 steps (`re/scratch/taskC5b/runs/c5c_brk_*`):
  F2004 and `rss_formula_rss_3_v6_2026` at workers 0, F2004 at workers 4: `+0x16c5850` 600,
  `+0x16c1f80` 0 in all three.

So part 4's LDLT / LCP item is needed and QuickStep is not, for stock and extended cars.

### Part 3, step 1: rotation and mass in double

- `crates/rustyac-ode/src/common.rs` has `trait Real` (f32 and f64): constants, `sqrt` (f32: the
  runtime's `sqrtf` as before, f64: `f64::sqrt`) and `FAST`. `Vector3`, `Quaternion`, `Matrix3` and
  `Mass` take the number type with f32 as default, so every Vanilla caller is unchanged.
- CSP's ODE is compiled with reassociation (SSE2, no FMA): some sums come out in another order
  than ODE's source and than the decompiler's pseudo-C. Where the order differs the code has
  `if R::FAST { CSP's order } else { ODE's order }`, the f64 branch read from the machine code:
  `dQMultiply1` +0x168b7b0 (`r[0]`), `dRfromQ` +0x168b990 (`r[2]`, `r[4]`, `r[9]` as
  `(q0+q0)*q2 + (q1+q1)*q3` and so on), `dDQfromW` +0x168bca0 (row 2). `dQMultiply0` +0x168b680,
  `dQMultiply3` +0x168b8a0, `dQfromR` +0x168bae0 (`0.5/s`, the same bits as `0.5*(1/s)`),
  `dMassSetZero` +0x168d4f0 and `dMassSetBoxTotal` +0x168d670 keep ODE's order.
- Called during a 600-step Spa drive (both cars, 0 workers): `dQMultiply1` 600, `dRfromQ` 3600,
  `dDQfromW` 3600, mass functions 2 each; `dQfromR`, `dQMultiply0/3` not called.
- Proof: `csp_oracle --ode <breaks.txt>` (`tools/csp_oracle/src/ode.rs`) calls CSP's 7 functions
  in process and rustyac-ode's f64 ones on the drive's own inputs (4200 quaternions, 3600 angular
  velocities from breakpoint dumps), every pair of 25 edge values, random bit patterns and unit
  quaternions, at MXCSR 0x1f80 and 0x9fc0 (flush-to-zero): 1,204,200 inputs each, 0 differ, for
  both cars. With the f64 path planted to ODE's order it finds 119,662 / 59,074 / 1,486
  differences in `dQMultiply1` / `dRfromQ` / `dDQfromW`. Proof area `csp`, cases `ode <car>`
  (quick set, 2m40s).
- Size: 7 functions took a session because each needs its order read from the machine code; the
  matrix and LDLT loops may be vectorised as well. Part 3 is now 4-6 sessions, one done.

### Part 3, step 2: vectorised loops and odemath

**Are CSP's matrix / LDLT loops vectorised?** Partly. Counted over every function of CSP's ODE
(dwrite.dll +0x1680000..+0x1710000, packed-double `addpd/subpd/mulpd/divpd` and horizontal adds
`unpckhpd/haddpd/movhlps` per function):

- Element-wise loops are packed two doubles at a time and unrolled (`a[i] += s*b[i]` @ +0x16ff6b6:
  eight per round with `mulpd`/`addpd`, a scalar tail). Each lane does what the scalar code does:
  same bits, the port can stay scalar.
- Some sums of products are reduced in pairs: +0x16fe3d0 (a solve kernel with two accumulators)
  multiplies with `mulpd`, adds the two packed products with `addpd`, then folds the halves with
  `unpckhpd` + `addsd`, so four products are summed `(p0+p2) + (p1+p3)` before they meet the
  accumulator. That is reassociated: the f64 port must copy this order. 18 functions have such
  horizontal adds (the body / joint / collider code at +0x168d930, +0x169e9f0, +0x16ae450,
  +0x16b77c0, +0x16bd6b0, +0x16bf3b0, +0x16c0100, +0x16c16dc, +0x16c2834, +0x16c5370 and the
  solver code at +0x16fc470, +0x16fe3d0, +0x16fed7b); each gets its order read when it is ported.
- The big LDLT factor and L1 solve kernels (+0x17010c9 / +0x1702789, +0x17017b0 / +0x1702e80, two
  copies each, and +0x1702440) are scalar `mulsd`/`addsd` only, unrolled like ODE's
  `fastldlt` / `fastlsolve` source: no lane reordering, but the unrolled sums still follow the
  compiler's order, read from the machine code.
- Sizing: the vectorised reductions are a few lines each where they occur; they do not change
  the plan (part 3: 4-6 sessions, part 4: 3.5-5.5).

**odemath.** Of master's `odemath.cpp` only `dxSafeNormalize3` has an out-of-line copy
(+0x168aed0; `dNormalize3` +0x168b060 calls it, 40 callers in the colliders and joints).
`dxPlaneSpace`, `dxOrthogonalizeR`, `dxSafeNormalize4` and the header inlines (dot, cross, the
`dMultiply` family) are inlined into their callers; they are proven with those callers (body
integration, joints, colliders), not on their own.

- `dxSafeNormalize3` keeps master's source order: the largest component taken as exactly one,
  `l = 1/sqrt(1 + ti*ti + tj*tj)` (the machine code adds `ti*ti + 1` then `tj*tj`: the same
  bits), the other two `*l`, the largest one `_copysign(l, a[idx])` (CRT +0x1dc98f0). A zero
  vector returns false and is left unchanged (0.13.1 wrote (1, 0, 0)).
- `safe_normalize3` in `crates/rustyac-ode/src/odemath.rs` is generic: `if R::FAST` takes
  master's code, f32 keeps 0.13.1's. `Real` gained `abs` and `copysign`.
- Proof: `csp_oracle --ode` checks both halves of each 8-value input (2,408,400 vectors) with
  the return value: 0 differ at MXCSR 0x1f80 and 0x9fc0. With the f64 path planted to 0.13.1's
  code it finds 476,219 / 542,137 differences. Proof area `csp`, cases `ode <car>`: 16 lines.

### Part 3, step 2c: body integration in double

CSP's `dxStepBody` is +0x16c61b0 (called from the island steppers +0x16c5370 and +0x16c1e80).
It keeps master's `step.cpp` order except in three places, which the f64 path copies:

- The quaternion normalise (master's `dxSafeNormalize4`, inlined at +0x16c67df) is
  reassociated: `l = (q0*q0 + q1*q1) + (q2*q2 + q3*q3)`; `l > 0` gives `q *= 1/sqrt(l)`,
  anything else (zero, NaN) `(1, 0, 0, 0)`. `safe_normalize4` and `dot3` in
  `crates/rustyac-ode/src/odemath.rs` are now generic, `if R::FAST` takes that order.
- In the finite-rotation-axis case the infinitesimal update is inlined (+0x16c664c): row 0
  is `q0 - h*(0.5*(w0*q1 + w1*q2 + w2*q3))`, a subtraction of the positive sum where the
  source adds the negated one. Same value, but an exact-zero sum gives the other zero sign.
  Rows 1-3 match the out-of-line `dDQfromW` (+0x168bca0, row 2 reordered as in step 1).
- `sin` / `cos` are CSP's statically linked CRT (+0x1dbef50 / +0x1dbfb40); Rust's `f64::sin`
  / `cos` give the same bits on every input below.

The geoms loop and the moved callback are skipped when byte `[[[[body+8]+0xa0]+8]+0x28]` is
set; the oracle gives CSP a fake world chain with that byte set, so only the integration is
compared. `Body`, `Damping` and `AutoDisable` in `crates/rustyac-ode/src/world.rs` take
`R = f32`; `step_body` and `sinc` in `crates/rustyac-ode/src/step.rs` are generic; `Real`
gained `ONE_SIXTH`, `sin`, `cos`, `to_f64`. The f32 path is unchanged.

Proof: the Spa drive logs each `dxStepBody` call (breakpoint kind `b`: h, flags and the body
fields); `csp_oracle --ode` runs CSP's function and `step_body::<f64>` on a fake body with
those values under all 32 combinations of the finite-rotation, axis, linear / angular damping
and max-angular-speed flags, plus edge values and random bits: 1,319,392 bodies, position,
quaternion, R, lvel and avel compared, 0 differ at MXCSR 0x1f80 and 0x9fc0. Planted with the
source-order normalise it finds 53,036 / 53,031 differences; before the row-0 fix it found 16 /
38 (zero signs, edge set only). Proof area `csp`, cases `ode <car>`: 18 lines.

### Part 3, step 2d: joint rows in double

**Which joints.** CSP's ODE has the vtables of ball (type 1, `getInfo2` +0x16a3ba0), slider (3),
contact (4), universal (5), fixed (7, +0x16a0fd0), AMotor (9), LMotor (10), PU (13) and DBall
(15); no hinge (type 2) is linked, so there is nothing to prove for it.

- Ball: `getInfo2` writes the joint's cfm (+0xe8) to the three rows and tail-calls `setBall`
  (+0x16c8670) with erp +0xe0, anchor1 +0xa0, anchor2 +0xc0. `setBall` keeps master's source
  order (`k * (a2 + b1.pos - a1 - b0.pos)`, `k = fps * erp`).
- Fixed: `getInfo2` first tests the field +0x110 against -1; -1 runs master's code (qrel +0xa0,
  offset +0xc0, erp +0xe0, cfm +0xf8), any other value CSP's own path (+0x16a1287): part 4.
  `setFixedOrientation` (+0x16c8a10) differs from the source twice: the inlined `dQMultiply2`
  regroups row 0 to `(c3*b3 + c2*b2) + (c0*b0 + c1*b1)` (rows 1-3 keep ODE's order; row 0 only
  feeds the sign test), and the rhs factor is `(erp + erp) * fps`, not `fps * erp * 2`
  (another result on overflow).
- Port: `Info2` is generic; `ball_get_info2` and `fixed_get_info2` in
  `crates/rustyac-ode/src/joint.rs` are public and generic, `q_multiply2` and the rhs factor take
  CSP's order `if R::FAST`. `multiply0_331` and `set_cross_matrix_plus/minus` are generic.
- Proof: `csp_oracle --ode` calls CSP's two `getInfo2` on a joint stand-in with two dxBody
  stand-ins: the drive's 3,600 bodies (rotation from their quaternion, 333 Hz), then each input
  set four values at a time, rotations from the quaternions and raw in turn, every fourth joint
  without a second body. It compares the Jacobian rows (angular part moved from CSP's column 3
  to the port's 4, padding included), rhs and cfm: 1,207,788 joints each, 0 differ at MXCSR
  0x1f80 and 0x9fc0. Plants: ODE's `dQMultiply2` order 18 / 8 differ (edge values only, row 0
  feeds only the sign test), `fps * erp * 2` 1,607 / 881, a regrouped ball rhs 133,845 / 133,758.
  Proof area `csp`, cases `ode <car>`: 22 lines.

## Task C5d, part 1, step 1: solver kernels in double

CSP builds ODE master `66615b8a`'s dense kernels (not 0.13.1's), so `rustyac-ode` gets them as a new
f64-only module, `crates/rustyac-ode/src/csp_matrix.rs`; the f32 path keeps 0.13.1's `matrix.rs`.
dSolveLCP (`+0x16ffe10`) calls them on the pairs layout (`b` and `d` interleaved, stride 2) with
`nskip = n <= 1 ? n : (n + 3) & ~3`. Copies in CSP:

| Kernel | stride 1 | stride 2 |
|---|---|---|
| `factorMatrixAsLDLT` | `+0x1700e90` | `+0x1701f60` |
| `solveL1Straight` | `+0x1701090` | `+0x1702750` |
| `solveL1Transposed` | `+0x17017b0` | `+0x1702e80` |
| `calculateLargeVectorDot` (`dxDot` = stride 1) | `+0x16cb540` | `+0x1703b80` |
| `scaleAndFactorizeL1Stripe_2` | `+0x1702440` | `+0x1703870` |
| `solveL1Stripe_2` / `solveStripeL1_1` | `+0x16fe080` / `+0x16fe3d0` | (shared) |
| `dxLDLTAddTL` / `dxLDLTRemove` | `+0x168ded0` / `+0x168e5d0` | |

Moves-only helpers (bit-trivial): `+0x16fe530` (swap problem), `+0x1703630` and `+0x1702160` (row
swaps). All kernels are scalar SSE2 except `solveStripeL1_1`'s packed block. The sums, as the
machine code adds them (`a0..` the products in source order):

- every unrolled loop adds its first columns one by one, as the source does;
- the big block is reassociated: 4 columns `((z + a0) + a1) + (a2 + a3)` (factor stripes),
  8 columns `(((z + a0) + a1) + (a2 + a3)) + ((a4 + a5) + (a6 + a7))` (L1 and L1T solves);
- `solveStripeL1_1`'s 4-column block is packed: `z + ((a0 + a2) + (a1 + a3))`;
- dot products: blocks of four add `(m3 + m2) + (m1 + m0)`, the rest one by one;
- `solveL1Transposed`'s odd first row starts `z = a`, not `0 + a` (matters for -0.0);
- `dxLDLTAddTL`'s first step: `alpha1 = alpha2 = 1` folded away, `W21 * W21` computed as
  `(a0/2 - 1)^2 * 0x3fe0000000000001` (the rounded square of `1/sqrt 2`), `k2 = (gamma1 * W21) * W11 - W21`;
- `dxLDLTRemove` divides (`L / d`), it has no reciprocal approximation.

Proof: `csp_oracle --solver <breaks.txt>` (`tools/csp_oracle/src/solver.rs`) calls the ten kernels
in the DLL and the port on matrices of 1 to 40 rows (row skip as dSolveLCP's, every third one 4
wider), 1,500 per size and set: values from the Spa drive's `dxStepBody` calls (`B*B^T + nI`,
positive definite, the solves and the rank-2 update run on CSP's factors), the same from random
values in [-1, 1], edge values and random bits; `ldlt_remove` with A behind shuffled row pointers.
240,000 inputs per kernel, at MXCSR `0x1f80` and `0x9fc0`: **0 differ** for all ten. Planted bugs
(each the source order instead of CSP's) show: factor stripe-2 block one by one 3,379 differ per
stride, stripe-1 block as `sum4` 14,479, L1 8-block one by one 10,737 / 10,937, L1T 10,984 / 11,116,
dot in source order 16,260 / 16,096, `dxLDLTAddTL` with `W21 * W21` 35,987, `dxLDLTRemove` with
`L * (1/d)` 602. Proof area `csp`, case `ode <car>`, now runs `--solver` after `--ode` (20 more
lines, 30 s).

## Task C5d, part 1, step 2: `dSolveLCP` in double

`crates/rustyac-ode/src/csp_lcp.rs` is master's `lcp.cpp` (Dantzig solver, `dLCP` with row pointers,
the NUB and findex moves) in f64 on `csp_matrix`'s kernels. `dxSolveLCP` is +0x16ffe10 (the all
unbounded path inline: factor<2>, L1<2>, scale, L1T<2>); the rest is outlined at +0x16fffa0 with the
`dLCP` constructor +0x16fe5f0, `transfer_i_to_C` +0x16febb0, `transfer_i_from_N_to_C` +0x16fed30,
`transfer_i_from_C_to_N` +0x16ff260, `pN_plusequals_ANi` +0x16ff3c0, `pC_plusequals_s` +0x16ff690,
`solve1` +0x16ff830, `swapProblem` +0x16fe530, `swapRowsAndCols` +0x1702160 (row data) and
+0x1703630 (row pointers). CSP's differences from the source:

| what | CSP |
|------|-----|
| `dInfinity` | 1e300, not infinity (+0x170013c / +0x170014e): bounds of 1e300 count as unbounded, true infinities do not |
| `s = -w(i) / delta_w(i)` and the cmd 4 step | `(-1 / dw) * w` |
| the "zero denominator" nudge | `nextafter(A(i,i), 1e300)` (+0x1da8110) |
| `==` / `!=` tests | `ucomisd` + `jne`: NaN counts as equal; `<` / `<=` tests that branch on `jae` / `ja` are `!(a >= b)` / `!(a > b)`, so NaN takes the "less" side |
| `transfer_i_from_N_to_C` dot | vectorised (+0x16fefd0): columns 4k, 4k+1 into lanes a, 4k+2, 4k+3 into lanes b, `(a0 + b0) + (a1 + b1)`, then the last `nC % 4` in order |
| everything else | source order (the other `ell . Dell` dot is `dxDot`) |

Proof (`csp_oracle --solver`, two more lines per MXCSR): problems shaped like a step's,
`A = B B^T + diag(1e-5 |v|)` with B 1 to 2n columns (often rank deficient), n 1..40, rows mixed
unbounded (1e300, one in eight true infinity) / contact normal / friction on an earlier normal's x
(findex) / bounded, with and without findex, values from the Spa drive, unit randoms and edge values;
compared are x, lo / hi, A after the call and findex. 36,000 general + 12,000 all unbounded problems
per MXCSR (0x1f80 and 0x9fc0): 0 differ. Planted bugs, each caught: N-to-C dot in lane order 1,469 /
1,569 differ, cmd 5 / 6 bounds swapped 6,371 / 6,547, s <= 0 exit without zeroing x 439 / 470, `==` with
NaN unequal 13,099 / 13,083, cmd 4 not zeroing w 245 / 246, C-to-N swap without state 1,565 / 1,638,
`-w / dw` 8,053 / 8,032. Case `ode <car>` now wants 24 solver lines.

## Task C5d, part 1, step 3: contact rows and the fixed joint's other path

**Contact joint** (vtable 0x182383170: getInfo1 +0x16c79d0, getInfo2 +0x16c7b30; layout: the_m +0xa0,
`dContact` from +0xa8, mode +0xa8, mu +0xb0 .. slip2 +0x118, pos +0x120, normal +0x140, depth +0x160,
fdir1 +0x180; reverse = flag 2 at +0x30; world contactp max_vel / min_depth at world +0xf8 / +0x100).
Port: `crates/rustyac-ode/src/csp_contact.rs`. Differences from master's `contact.cpp`:

| where | CSP |
|---|---|
| getInfo1 | every coefficient tested `>= 0`, so NaN is zeroed like a negative one; `dInfinity` = 1e300 |
| depth | `maxsd(depth - min_depth, 0)`: NaN gives 0 |
| normal rhs | `min(erp * fps * depth, max_vel) + motionN` (minsd: NaN takes max_vel) |
| bounce, body 1 | `((ja1 av1 + ja0 av0) + ja2 av2) - ((n1 l1 + n0 l0) + n2 l2)` |
| bounce, body 0 | `motionN - (((n2 l2 + n0 l0) + n1 l1) + ((ja2 av2 + ja0 av0) + ja1 av1) + outgoing1)`; new rhs by maxsd |
| dPlaneSpace | the `a * k` component is `sqrt(a)`; `|n2| > SQRT1_2` by comisd, so NaN takes the n0/n1 branch |

CSP's cars build their contacts in +0x18091c8e0: one contact becomes two world-attached joints (one per
body), mode `|= 0xe2` (FDIR1, MOTION1, MOTION2, MOTION_N), soft_cfm / slip1 / slip2 halved when set,
BOUNCE dropped below 0.02 or when the approach speed is under bounce_vel.

Proof (`csp_oracle --ode`, line `ode contact`): getInfo1 + getInfo2 on CSP's side and the port's,
compared are m, nub, the five coefficients after getInfo1 and per row J1, J2, rhs, cfm, lo, hi,
findex. Inputs: 4,180 contacts from the drive's bodies (contact point, normal and fdir1 from a third
body) with set coefficients, then the edge / bits / unit sets six at a time; modes from all surface
bits, every other one with CSP's `| 0xe2`, every third reversed, every fourth without body 1. 1,207,780
contacts per MXCSR (0x1f80, 0x9fc0): 0 differ. Planted bugs: body-0 linear dot in source order 1,641
differ; `a * k` in dPlaneSpace plus `min` after `+ motionN` 434,280 / 435,880. Case `ode <car>` now
wants 24 ode lines.

**Fixed joint's other path.** dxJointFixed (vtable 0x182382928, ctor +0x16a04f0 sets +0xe0..+0xf0 and
+0x128..+0x138 to the world ERP, +0xf8 to the world CFM, +0x100..+0x120 to -1). getInfo2 +0x16a0fd0:
+0x110 == -1 → master's path (proven in C5c); else +0x118 == -1 → +0x16a0670; else → +0x16a0a60.
The fields are set by CSP's `cphys::ode_impl_shifting_joint_base` (RTTI
`.?AUode_impl_shifting_joint_base@cphys@@`): a box body joined to the car by two fixed joints
(created in +0x1809272e0, bodies +0x180926e70); its updater +0x180927570 (from +0x180935280 after a
QueryPerformanceCounter delay, and +0x18093af30) copies 12 values p0..p11: +0xe0..+0xf0 = p6..p8
(linear ERP per axis), +0x128..+0x138 = p9..p11 (angular ERP per axis); if p0 = p1 = p2 and
p3 = p4 = p5 it sets +0xf8 = p0 and +0x110 = p3 (or -1 when p3 = p0), the rest -1; otherwise
+0xf8..+0x108 = p0..p2 (linear CFM per axis), +0x110..+0x120 = p3..p5 (angular CFM per axis).

What the two paths compute (both write nothing without body 1): rows 0..2 linear, rows 3..5 angular
(master has them the other way). Angular rows (+0x169fed0 / +0x16a01a0): J1 = I, J2 = -I,
q = q0⁻¹ q1 (dQMultiply1), error = qrel⁻¹ q (sign flipped when its w < 0), each component times
its axis' angular ERP, back to world by R0, times 2·fps; cfm = +0x110 (one value) or +0x110..+0x120.
Linear rows: +0x16a0670 keeps world axes (J1 = I with the cross of R0·offset, J2 = -I), rhs = R0 ·
(per-axis ERP · R0ᵀ (p1 - p0 + R0·offset)) · fps, one cfm +0xf8; +0x16a0a60 uses body 0's axes (J1 =
R0 columns, J2 = -R0 columns, angular part = (R0·offset) × axis), rhs = (R0ᵀ (p1 - p0) + offset) · axis
ERP · fps, cfm +0xf8 / +0x100 / +0x108. Not ported: no config key found that makes a car create
this joint, and neither proof car does (part 2's island capture checks the joints it steps).

## Task C5d, part 2: the car islands and dball

**What CSP's cars step.** `dxStepIsland` is +0x16c24b0 (context: world +0, h +8, memarena +0x10,
bodies +0x20, joints +0x28, nb +0x30, nj +0x34, allowed threads +0x38; one thread → Stage0 bodies
+0x16c26d0, Stage0 joints +0x16c35d0, then a tail jump to Stage1 +0x16c38f0). `dWorldStep` +0x16c6d00
hands it to the island processor. csp_oracle's island recorder (`CSP_ORACLE_BREAK=16c24b0i,16c6d00w`,
`CSP_ORACLE_ISLANDS=<file>`, tools/csp_oracle/src/island.rs) copies every island raw at entry and
again when the world step returns. On the 600-step Spa drive (h = 0.003 as f32→f64):

| car | island | joints |
|---|---|---|
| ks_ferrari_f2004 | 6 bodies | 1 fixed (6 rows), 20 dball (1 row each), 0..4 contacts on 8 steps |
| rss_formula_rss_3_v6_2026 | 6 bodies | 1 fixed, 20 dball, no contacts |

Every body has flag 0x100 (gyroscopic, so Stage0's implicit gyroscopic torque runs), world gravity
(0, -9.806, 0) at world +0x40, ERP 0.3 at +0x60, CFM 0 at +0x68, contactp max_vel 3 / min_depth 0.001 at
+0xf8 / +0x100. No joint has a feedback struct (+0x68 is null), so the island proof compares bodies.
The fixed joints keep +0x110 = -1 (master's path).

**dball** (vtable 0x1823829e8: getInfo1 +0x16a2fc0 m = nub = 1, getInfo2 +0x16a2fd0; anchor1 +0xa0,
anchor2 +0xc0, erp +0xe0, cfm +0xe8, target distance +0xf0, CSP stores target - |q| at +0xf8). Port:
`csp_joints::dball_get_info2`. Differences from master's `dball.cpp`: body 1's anchor sums as
`(a2 R_k2 + a0 R_k0) + (a1 R_k1 + pos_k)`; the short-q test is `!(|q| >= 1e-12)` (NaN takes it); body
0's point velocity takes `R a1` where the source has `globalA1 - pos`; the rhs reuses `|q|` from before
the velocity fallback; J1's angular part is `r × q` and J2's `q × r` as plain products (no `0 * q0`
term). Proof (`ode dball`, same inputs as the ball / fixed rows, velocities from spare slots): 1,207,788
joints per MXCSR, 0 differ. Planted bug (body-1 anchor in source order plus `len < 1e-12`): 273,898 /
271,603 differ. Case `ode <car>` now wants 26 ode lines.

## Task C5d, part 2: `dxStepIsland` in double

**Port.** `crates/rustyac-ode/src/csp_step.rs`: `step_island(world, bodies, joints, h)` is master's
`dxStepIsland` for one thread (Stage0 bodies and joints, 2a rows, 2b `J invM` and `rhs_tmp`, 2c A and
rhs, 3 `csp_lcp::solve_lcp`, 4 constraint forces, joint feedback, velocities, `dxStepBody`) over a slice
of `Body<f64>` and `Joint { kind, b0, b1, feedback }` (ball, fixed on master's path, dball, contact).
Master's ordering of the joints (unbounded, mixed, LCP) is kept as written; the "nub" master hands the
solver is the count of unbounded joints, not rows (CSP's too). Every stage was read in the machine code
(two-lane SSA trace of the SSE code, re/scratch/taskC5d/ssa.py); the CSP orders that differ from the
source:

| stage | CSP's order | master |
|---|---|---|
| Stage0 gyroscopic torque (+0x16c2c5e..+0x16c3529) | `tacc_x = (T02 L2 + T01 L1) + (T00 L0 + tacc_x)`, y: `(T12 L2 + T10 L0) + (T11 L1 + tacc_y)`, z: `(T22 L2 + T20 L0) + (T21 L1 + tacc_z)` | `tacc += T L` |
| Stage2c `MultiplyAddJinvMxJToA` (+0x16c47c0) | `A = ((AY + AX) + (AZ + A)) + ((LZ + LX) + LY)` | `A += ((((LX + LY) + LZ) + AX) + AY) + AZ` |
| Stage2c `MultiplySubJxRhsTmpFromRHS` | `rhs -= ((AZ + AY) + AX) + ((LX + LZ) + LY)` | sequential sum |
| Stage4 `avel += invI acc` (+0x16c5757) | z row: `(acc_y I21 + avel_z) + (acc_x I20 + acc_z I22)`; x, y as source | `dMultiplyAdd0_331` |

Everything else (world inverse inertia, the closed-form 3×3 inverse, `J invM`, `rhs_tmp`, the
constraint-force sums, the linear velocity) is source order up to commutative swaps.

**Proof.** csp_oracle's recorder now also breaks at `dxSolveLCP`'s entry (`16ffe10l`: m, nub, A's lower
triangle, rhs / cfm pairs, lo / hi pairs, findex and the bodies' force accumulators) and, with
`CSP_ORACLE_FEEDBACK=1`, gives every joint a zeroed `dJointFeedback` (CSP's cars set none; the step
only writes it). `csp_oracle --islands <file>` steps every recorded island with `csp_step` from its
entry state and compares bit for bit: every body's pos, q, R, lvel, avel, facc, tacc after the step,
every joint's feedback, and the solver's inputs. On the 600-step Spa drive:

| car | islands | with contacts | joint feedbacks | differ | solver inputs differ |
|---|---|---|---|---|---|
| ks_ferrari_f2004 | 600 | 8 (24 / 25 joints) | 12,626 | 0 | 0 |
| rss_formula_rss_3_v6_2026 | 600 | 0 | 12,600 | 0 | 0 |

Each step starts from CSP's recorded state (not a chained 600-step run of the port). Planted bugs:
master's A sum plus the source-order z row: 167,048 / 162,873 differ (solver inputs 73,679 / 75,614);
the gyroscopic y row in source order plus a feedback nudge: 30,900 / 31,783 (solver inputs 1,274 /
1,349). Proof area `csp`, case `island <car>` (record about 12 s, check under 1 s).

Not done in part 2: the other fixed path (CSP's shifting joint, decoded in step 3, no car of the proof
uses it) and hinge (CSP has none) are not in `JointKind`; ray-vs-trimesh stays part 8. Wiring
`csp_step` into `World` (body / joint lists, islands, auto-disable) is the next part's (5).

## Task C5e: CSP's world step

**What CSP does each physics step** (`+0x92e4a0`, CSP's physics world's step; addresses are offsets in
CSP's `dwrite.dll`):

1. Leaves at once while the late-step byte is set (C4a's `0x2803210` and its twin).
2. Collision: the pending contact batches (world `+0x328c` / `+0x3280` / `+0x3288`, `+0x92c9f0`) or
   the space collide (`+0x92c2b0`), then `+0x91d670` and the callbacks `+0x92b140`, `+0x938b40`,
   `+0x1226fa0`. Part 6's.
3. The ODE step, by worker count (`dll+0x267b338`, the dword `--workers` sets):
   - **workers 0** (CSP mode's rule): `h` as float widened to double, then
     `dxReallocateWorldProcessContext` (`+0x16c7650`, estimator `+0x16c5850`) and `dxProcessIslands`
     (`+0x16c6d00`) with the stepper hard-coded to `dxStepIsland` (`+0x16c24b0`). QuickStep never runs.
   - **workers > 0** (and the multi-thread byte): `+0x168d1c0` calls the same `+0x16c7650` with an
     estimator chooser (`+0x168d180`) and writes one 0x14-byte record per island (first body, first
     joint, body count, joint count, a byte "every body has flag `0x200`"); the job pool (`+0x5864f0`,
     job `+0x92ebd0`) hands islands out by an atomic counter, each job steps its island on one thread
     with `dxStepIsland`, or QuickStep (`+0x16bd3f0`) when that byte is set. After the jobs CSP marks
     every island body's geoms moved (geom `+0xc |= 2`, parents through `dGeomMoved`) and calls the
     body's moved callback (`+0x2c0`): the workers never call them.
4. Both paths join at `+0x92ea7d`: timing, the world's `+0x3230` countdown (back to 6), and with a
   global byte set the space clean-up `+0x168ccc0`. Part 6's.

`+0x16c7650` calls `+0x16c6ab0` (master's `BuildIslandsAndEstimateStepperMemoryRequirements`), which
runs auto-disable (`+0x16c5e60`) first. Both are master `66615b8a` with these differences:

| | CSP | master's C |
|---|---|---|
| joint enabled for islands | `flags & 8 == 0 && (!(0 >= b0.invMass) \|\| (b1 && !(0 >= b1.invMass)))` (`comisd`: a NaN mass counts as movable) | `invMass > 0` |
| auto-disable average | `buffer[0] + buffer[1] + …` then `(1.0 / samples) * sum` | same, but `dIASSERT` checks (none in CSP) |
| idle test | `!(dot > threshold)`: a NaN speed counts as idle | same expression |

**Port.** `crates/rustyac-ode/src/csp_world.rs`: `CspWorld { params, bodies, joints, nodes }` in
ODE's list order (newest first), `step(h)` = auto-disable, the island build above (body tag = its
index in its island), each island through C5d's `csp_step::step_island` and back. A type of its own,
not `World<f64>`: `World` holds f32 joints, geoms and spaces, and making all of it generic is part 7's
size, not this part's. Joint tags after the step are not set the way master does (`i` / `-1`); the
next build resets them, nothing reads them in between.

Found on the way: `step_island`'s constraint-force sum started from `+0.0`; CSP starts from the first
row's product, so a joint whose rows are all `-0` gives `-0` (seen in 3-car contact feedback). Fixed in
`csp_step`; the `island` cases re-run identical.

**Proof.** csp_oracle breaks at `+0x16c7650` (`a`: the whole world before auto-disable: world block,
every body with its sample buffers and joint list, every joint with feedback) and at the join
`+0x92ea7d` (`z`: the whole world after), so the same recording works at workers 0 and 7. `csp_oracle
--world <file>` steps each recorded world with `CspWorld::step` and compares every body (pos, q, R,
lvel, avel, facc, tacc, flags, tag, auto-disable state) and every joint feedback bit for bit, and prints
a hash of the after-states. The contacts are CSP's recorded ones (this proves the step, not
collision). 600-step Spa drive, cars 20 m apart along the spawn heading:

| car | cars | islands | contacts | differ (workers 0 / 7) | after-hash workers 0 = 7 |
|---|---|---|---|---|---|
| ks_ferrari_f2004 | 1 | 600 | 26 | 0 / 0 | yes |
| ks_ferrari_f2004 | 3 | 1,800 | 1,140 | 0 / 0 | yes |
| rss_formula_rss_3_v6_2026 | 1 | 600 | 0 | 0 / 0 | yes |
| rss_formula_rss_3_v6_2026 | 3 | 1,800 | 252 | 0 / 0 | yes |

Proof area `csp`, case `world <car> <n>`.

**Workers 7 against 0: identical, and why.** Islands share no body and no joint, every island is
stepped whole by one thread with `dxStepIsland`, and the moved callbacks and geom flags run after all
jobs on the calling thread in island order; so the order the jobs finish in cannot reach a bit. The
one way the worker count could change a result is QuickStep: an island whose bodies all carry flag
`0x200` takes QuickStep with workers > 0 but `dxStepIsland` with workers 0. No car body has that flag
(C5c, again here); who sets it stays an open question.

Auto-disable is ported but not proven: every recorded car body carries only flag `0x100` (gyroscopic), never
`0x10` (auto-disable), so CSP's `+0x16c5e60` skips every car body and so does the port. A world with an
auto-disabled body (none of CSP's stock objects found so far) would prove it.

Not done in part 5: the space clean-up, the geom moved flags and the body moved callback (no geoms in
`csp_world` yet: part 6), the `+0x3230` countdown (what reads it is not known yet), QuickStep.

## Task C5f: CSP's collision

**What CSP does in the collision part of a step** (`+0x92c2b0`, the "v2" path chosen by the byte
`dll+0x2803218+5`, set on every run seen). `v = *(world+0x20)`: `v[0]` the track's hash space, `v[1]` a
hash space holding one simple space per car (6 boxes and, for the F2004, a trimesh), `v[2]` / `v[3]`
empty on Spa. The world's `+0x4c` flips every step:

- **static steps** (`+0x4c != 0`): the kept car pairs (`+0x60`, none on Spa) through the pair processor
  `+0x9324a0`, then `dSpaceCollide2(v[1], v[0])` (`+0x168a5b0`) with the static callback `+0x92bef0`.
  The container has fewer children than the track, so the track's `collide2` (`+0x1689bf0`) runs once
  per car space; each (car space, trimesh) candidate comes back to the callback, which sees a space and
  calls `dSpaceCollide2(car space, trimesh)`: the car space's `collide2` (`+0x1688800`) cleans its
  children, then tests each enabled child against the trimesh (`+0x16880b0`: same body, category /
  collide bits either way, AABB overlap, both `AABBTest`s) and calls the callback with (box, trimesh).
- **the callback on a geom pair**: category and collide bits both ways (AND), the geom with a body,
  skip a disabled body; box (class 1 or 10): `dCollide` with 16 contacts, then reduction
  `+0x169f060` with `{4, 1, 4, 0.95}`; other classes 32 contacts and `+0x169fd90` (not seen on Spa);
  no contacts: done; else the contact joints (`+0x92c9f0`) and the pair is kept (`world+0x50`).
- **dynamic steps**: each kept pair through the pair processor (tag 0: `dCollide` 16, reduction,
  joints, no tests), the list emptied, then the car-against-car walk `+0x91bd40` (container
  self-collide, callback `+0x92bcb0`, 32 contacts and `+0x169fd90`, pairs kept in `+0x60`).
- `dCollide` (`+0x1687280`): `flags & 0xffff == 0`, same geom or same body: 0; poses refreshed; the
  colliders table (`qword_1828342C0`, 40 classes, `{fn, reverse}`); a reversed pair is collided the other
  way round, then each contact's normal negated and its geoms and sides swapped.

**Pairs on Spa.** One: box (class 1, on a car body) against trimesh (class 8), 16 contacts. 600 steps,
3 F2004s: 4,671 `dCollide` calls (4,519 from the static callback, 152 from kept pairs), 297 with
contacts. No sphere, capsule, cylinder, plane, ray or libccd pair, no car-against-car contact (cars
20 m apart). libccd and the other colliders are not ported: nothing on Spa calls them.

**Box against trimesh** (`+0x16b1b90`, master's `dCollideBTL` with CSP's OPCODE build): the OBB query
`+0x16d1890` (class I / II / III node tests, class III only with `fullBoxBoxTest`, which is on),
master's `InitQuery` with temporal coherence (four cache slots per box, round robin `+0x16a8210`, fat
box 1.1), master's triangle clip and contact merge. Port: `csp_opcode.rs` (`obb_query`, `BoxTc`,
`aabb_test`), `csp_btl.rs` (`collide_btl`). Proof: `csp_oracle` break kind `c` runs CSP's collider on
the live box and on 24 changed copies a call (noise, big moves, edge values, random bits, six flags
values) under MXCSR `0x1f80` and `0x9fc0`, contacts and cache bits compared: F2004 1 car 73,696
compared, 3 cars 228,879, RSS 3 cars 37,730, 0 differ. On Spa's meshes `Model::build` gives CSP's tree
node for node. Hash space `collide2` (`csp_space.rs`, kind `h`): candidates in CSP's order.

**Contact reduction** (`+0x169f060`): normal groups (join at `dot >= 0.95`), per-group quota, deepest
first then farthest, the selection sort's mixed `>` / `!(>=)` (NaN rules from the machine code).
`csp_reduce.rs`. Kind `r`: live calls plus 16 made-up inputs a call (up to 300 contacts, more than 8
groups, NaN / denormal / random bits): F2004 3 cars 5,049 + 5,049, RSS 3 cars 1,955 + 1,955, 0 differ.

**Contact joints** (`+0x92c9f0`). For a car box against the track: mode `0x701c`, mu 0.1 (0.4 with the
grip bit of the body's user data), bounce 0, erp `0.7142857142857143`, cfm `0.0009523809523809524`; a
contact is dropped when its float normal dotted with the body's up axis is below 0.9; deep contacts
(`depth > 0.07f`) are softened (`+0x91c520`, CSP's "soft deep" switch, on by default). Joints go to the
head of the world's list. `csp_collide.rs` (`contact_joints`, `soften`). Kind `j`: F2004 3 cars 297
calls, 1,140 contacts and joints; RSS 3 cars 115 calls, 448 contacts, 252 joints (196 dropped by the
up test); every joint word 0 differ; `soften` on 24 made-up cases a call, 0 differ.

**Switches that act on Spa.** In the step: "soft deep" (on). Off on every run: surface mixing,
depth-from-speed, the deferred batches (`+0x328c`), batched joints (`+0x3279`), the skip counter
(`+0x48`); the port says "not ported" when one is on. `HASH_SPACE_*`, `ISOLATE_CARS`,
`WHEEL_CAR_CONTACTS` (0) are not on the Spa path; `TRIMESH_OBB_PREFILTER` / `TRIMESH_AABB_TEST` are the
trimesh globals the oracle reads. `ENABLE_MESH_COLLIDER_SOONER`, `CLAMP_MESH_COLLIDERS`,
`EXTEND_COLLIDER_BOXES` act when the car's colliders are made (part 7's): their result is in the boxes
the oracle copies (not decoded).

**Geom poses and boxes.** `+0x1686600` (offset pose from the body), `+0x1686440` (rotation product),
box AABB `+0x1699680`, simple space AABB `+0x1688460` (children's union from `±1e300`; a NaN low side
is taken, a NaN high side is not), each with the machine code's operand order (a NaN's sign follows the
first operand). At collision entry every geom is already clean (`flags & 7 == 0`): code before the step
places them (part 7's). `+0x168ccc0` is not a space clean-up: it empties the contact joint group.

**Port.** `crates/rustyac-ode/src/csp_collision.rs`: `Geom`, `Shape` (box with its OPCODE caches,
trimesh, simple space), `Collision` (geoms, the track's meshes, car spaces, track hash space, kept
pairs, step kind, switches), `refresh` (pose and box), `CspWorld::collide` (the step above for box
against trimesh), `CspWorld::add_contacts`, `joint_of`.

**Proof** (`csp_oracle` break kind `q` at `+0x92c2b0` and its return): the oracle copies CSP's geoms,
spaces, bodies and kept pairs into a `Collision`, the car boxes and car spaces marked dirty so the port
places them from the bodies, runs `collide`, then compares the joints CSP made (order and every word),
the kept pairs, every box's OPCODE cache and every geom's flags, box and pose; 8 made-up poses a step go
through CSP's space `computeAABB` and the port's `refresh`, both MXCSR settings. The world recording
gets the port's joints (record 6) and `--world` steps every world on them instead of CSP's. 600-step Spa
drive, workers 0, proof area `csp` case `collision <car> <n>`:

| car | cars | steps compared | joints | differ | made-up poses (each MXCSR) | world on its own contacts |
|---|---|---|---|---|---|---|
| ks_ferrari_f2004 | 1 | 600 | 26 | 0 | 4,800, 0 differ | 600 steps, 600 islands, 0 differ |
| ks_ferrari_f2004 | 3 | 600 | 1,140 | 0 | 4,800, 0 differ | 600 steps, 1,800 islands, 0 differ |
| rss_formula_rss_3_v6_2026 | 1 | 600 | 0 | 0 | 4,800, 0 differ | 600 steps, 600 islands, 0 differ |
| rss_formula_rss_3_v6_2026 | 3 | 600 | 252 | 0 | 4,800, 0 differ | 600 steps, 1,800 islands, 0 differ |

Made-up poses with NaNs: 43-153 cases a run differ only as a NaN against a NaN of another sign or
payload (LLVM may swap a commutative operation's operands); counted apart, like the colliders'.

Planted bugs: clip grouping (1,517 + 1,471 differ), OBB dump order (8 + 12), reduction NaN rule and
`d2` grouping (2 + 2), `soften` grouping (139 + 136), up test on the X axis (32), pose grouping with
the reversed pair's side swap removed (189 steps, 727 poses): caught. Not caught: the OPCODE class II
grouping, the 0.95 up threshold and a row-for-column up axis (no Spa value near the edge).

**Not done in C5f.** Car against car (`+0x91bd40`, `+0x92bcb0`, `+0x169fd90`, pair tags 1 and 2): no
Spa drive has two cars touching; the port says "not ported" when two car spaces pass the pair test.
libccd and the other colliders (unused on Spa). A trimesh's own AABB (the track's are taken from CSP;
the car spaces' trimesh is never dirty). The joints' wake-up and body attach through the user data
(every Spa body is enabled and the geom's own). The car collision callback `+0x587cc0` (car side
effects, part 7). The geom placement before the step (part 7).

## Task C5g: CSP's car wrappers

Part 7 of the plan: the `cphys::` objects the car code makes through the core built by rustyAC.

### Switches decoded

Read once by `+0x1402bd0` from `extension/physics.ini`-level switches into bytes the wrappers test:

| Switch | Byte | Read by |
|---|---|---|
| `ENABLE_MESH_COLLIDER_SOONER` | `+0x280320a` | `+0x58dc00` (car collider status detour), `+0x92c9f0` (contact joints, at `+0x92d36f`) |
| `CLAMP_MESH_COLLIDERS` | `+0x280320b`, only read when SOONER is on (else 0) | `+0x58e720` |
| `EXTEND_COLLIDER_BOXES` | `+0x280320c` | `+0x413c20` (sets the box-size floor `+0x27f9950` to `max(INERTIA.z * 0.2, INERTIA.y * 0.5)` from car.ini `[BASIC] INERTIA` around the original call, then restores it), `+0x13ce600`, `+0x13d6840` |

Other wrapper bytes: `+0x280320f` (no finite rotation for new bodies: `+0x937f90`, `+0x936950`), `+0x2803208` (track meshes forced to arg 8 true: `+0x92f0f0`), `+0x28031fd` (`+0x1696450` on new trimeshes: `+0x92ff50`, `+0x921aa0`, `+0x926430`).

### The calls

`CSP_ORACLE_BREAK=<rva>p,...` on every wrapper function (the 166 of `tools/csp_oracle/wrappers.txt`, the wrapper vtables' functions, shared stubs left out) with `CSP_ORACLE_ISLANDS=<file>` records each outermost call (record 7: step, rva, thread, the four register and six stack arguments, xmm0..3, 8 words behind each pointer argument) and its return (record 8: rax, xmm0, 8 words behind rax and the call's rdx / r8). `CSP_ORACLE_BREAK_SETUP=1` logs the set-up too (step `usize::MAX - 1`).

On a 20-step F2004 Spa drive: set-up 6 `createRigidBody` (`+0x92ed80`), 6 `addBoxCollider` (`+0x933cc0`), 1 `addMeshCollider` (`+0x9337b0`), 20 `createDistanceJoint` (`+0x92f050`) with 20 `setERPCFM` (`+0x928310`) and 4 reseats (`+0x92fbb0` → `+0x928350`), 1 fixed joint (`+0x92fd20`), 4 raycasters (`+0x92fe80`), 455 track meshes (`+0x92f0f0`), 16986 set-up rays (`+0x92fac0`, Embree, part 8); per step about 300 calls: force / torque adders, getters, 4 ray casts, 20 `setERPCFM`, 2 reseats and the world step (`+0x92e4a0`, called twice, the one from `dwrite+0x67ee13` steps). The DUMMY / COSMIC suspensions (`+0x591f50` / `+0x592090`) are chosen by suspensions.ini `TYPE`; both proof cars are DWB on both axles, so neither runs.

### Part 1 proof

`csp_core` (in `crates/rustyac-ode/src/csp_core.rs`) now also holds the collision state:

- `addBoxCollider` (`+0x933cc0`): a box lower than the f32 floor `+0x27f9950` (0 unless EXTEND_COLLIDER_BOXES raised it at load) is made that high and its centre raised by half the difference; it goes in the car space of its key (`+0x91bdb0`, the +72 map: a simple space made in the car container the first time, its data the key), gets the body, an offset position, then `dGeomSetRotation` (`+0x1687da0`) with the body's own rotation, which sets the body's rotation and position again through `getBodyPosr` (`+0x1687900`).
- `addMeshCollider` (`+0x9337b0`, the trimesh path; the convex path behind byte `+0x280320d` and the remove path are asserted off): offset rotation the 4x4's 3x3 transposed, offset position the mesh centre (0) through the 4x4 in f32, then into the car space when wrapper byte +154 is set and the key is not -569524499 (`+0x939880`).
- `+0x933710` sets / clears wrapper byte +159 bits (bit 0: grip 0.4 in the joint maker), `+0x933750` sets mesh collider `i`'s collide bits.
- `dGeomMoved` (`+0x16881b0`), `dSpaceAdd`, `dGeomSetBody` keep ODE's list orders: a moved geom goes to its space's head, the space to the container's head.
- Placement: the car step (`+0x67e2e0`) calls `+0x1688ab0` on the car container before the cars step: `cleanGeoms` (`+0x1689360`) refreshes each dirty car space's dirty children (`+0x16886d0`, stopping at the first clean one) and the space. Nothing else places a geom; the world step moves each stepped body's geoms.
- The world step: collision (`csp_collision`) with the static and dynamic steps alternating, the ODE step, the contact joints dropped.
- The trimesh's own box (`+0x1694130`) is ported in `csp_collision` (`Shape::Mesh` carries the data's centre and half sides).

Proof (`PORT=1 SETUP_LOG=1 BRK=<fns.txt and 1688ab0, kind p> bash re/scratch/taskC5g/brk.sh <car> 600`): `port: 1200 world steps compared, 0 differ` for `ks_ferrari_f2004` (95655 answers) and `rss_formula_rss_3_v6_2026` (83092 answers, one box). Taken from CSP: the track's trimeshes and hash table at the first world step (C5f's reader), and the car mesh's built OPCODE data (tree, box, TC flag) at the mesh collider's return; building OPCODE trees is not ported.

Not reached by the proof cars: the dynamic collider (`+0x92ff50`), the split-along body (`+0x936950`, core +0x3298), DUMMY / COSMIC suspensions, a body offset (wrapper byte +156), reseat by point velocity. Rays (`+0x92fe80`, `+0x92b970`, `+0x92fb30`, `+0x92fac0`) are part 8. The collision callback `+0x587cc0` changes car state only (damage, events), part 9.

### Part 2: car against car

Decoded (dwrite IDA; every op order read from the machine code):

- **The dynamic step's car pass** `+0x91bd40`: the car container (a hash space) self-collides (`+0x16894f0`) with `+0x92bcb0` as callback. The self-collide rebuilds the table (`+0x1688ab0`) only when it was never built or with byte +218 and +217 set; otherwise it uses the table the car step's "Prepare spaces" built, from boxes one world step old (two world steps per car step). Pairs come out as in ODE's hash space: each entry against the cells of every level at or above its own, the first common cell only, same level only once; then each entry against each big geom, then big against big.
- `+0x92bcb0` / `+0x92bab0`: two car spaces go through `dSpaceCollide2` (`+0x168a5b0`: the space with more geoms, the first on a tie, is queried with each of the other's children through its `collide2`, `+0x1688800`, which cleans it first). Two geoms: categories both ways, one body awake, `dCollide` up to 32 contacts, the load reduction `+0x169fd90` with weight `max(p(g1), p(g2))` (`p`: wrapper byte +159 bit 2 → 1.0, bit 4 → 0.3f, else 0) and "at least three" unless the bodies' relative speed squared is over 1 (`+0x92ba10`), the contact maker `+0x92c9f0`, and the pair kept in the car list (+0x60) for the next static step, which runs it again through `+0x9324a0` (tag 0) before the track.
- **The load** (+0x31f8 of the core: counter, lo 50, hi 150, average, up 1.0, down 0.05): at each collision step's entry `avg = (counter - avg) * rate + avg` (down when `counter <= avg` or NaN), counter 0; `+0x169fd90` picks `per group / groups / total` from `strict = (1 - free) * (1 - weight)` and adds what the reduction kept to the counter.
- **Trimesh against trimesh** `+0x16bc1b0` (CSP's own, double): OBB prefilter (`TRIMESH_OBB_PREFILTER`, the smaller-volume mesh's box against the other's tree, `+0x16bbea0`), then CSP's OPCODE AABB tree collider (f32, `+0x16dfb50` / `+0x16e5900`: its own box-box sums, class III only at the root, the 9 edge axes of tri-box only with byte `+0x27f91a6`), each pair's triangles clipped against each other (`+0x16bce00`: deepest face, ±1e300 starts, 1e-8 / 1e-6 limits) and merged into a 256-bucket hash of contacts (`+0x16bbbc0`: key from `floor(p * 10000)`, same point within 1.732e-4, deeper replaces, equal depth averages the normals). The hint path (one body only) is not on the car-car path.
- **The contact maker with two bodies**: default surface (mode 0x701c, mu 0.25, bounce 0.01, erp 0.3, cfm 1e-4, softened past 0.1 m with "soft deep"), joints attached to both bodies. The callback `+0x587cc0` runs per side after it (car state, part 9).

Port: `crates/rustyac-ode/src/csp_ttl.rs` (new: the trimesh collider and CSP's tree walk), `csp_space.rs` `HashSpace::self_pairs`, `csp_collision.rs` (`Load`, the dynamic car pass, kept car pairs, trimesh pairs to `collide_ttl`), `csp_collide.rs` (two bodies, `Side::weight`), `csp_core.rs` (the container's table built at "Prepare spaces" when a car moved; `Core::step` returns its contact joints).

Proof: proof area `csp` case `core <car> <n>` (`tools/proofs/csp.sh`): the port fed every outermost wrapper call (`tools/csp_oracle/wrappers.txt`), nothing copied but the track and car mesh OPCODE data, compared at every world step entry (bodies, joints, nodes, car spaces, geoms, OPCODE caches, kept track and car pairs, the load) and every answer; the world recorded with the port's contact joints (record 6), `--world` checks them word for word against CSP's (bodies, contact words but the 4th words of pos / normal, which CSP's trimesh collider sets to 1.0 / the normal's length and nothing reads) and steps every world on them. The touch drive: two F2004 on Spa, car 0 parked (`CSP_ORACLE_PARK=1`, brake on), car 1 5.5 m behind (`CSP_ORACLE_GAP=5.5`) drives into it; 1600 steps, car-car contacts from step ~800. Break kind `t` (`+0x16bc1b0`) also calls CSP's trimesh collider on the live pair and on 8 moved shadows of the second geom (same body, own pose) against `collide_ttl`.

| case | world steps compared | differ | answers (set-up / steps) | trimesh pairs (live / shadows) | world on the port's contacts |
|---|---|---|---|---|---|
| core ks_ferrari_f2004 1 | 1,200 | 0 | 85 / 95,655, 0 wrong | none | 600 steps, 26 contacts, 0 differ |
| core rss_formula_rss_3_v6_2026 1 | 1,200 | 0 | 85 / 83,092, 0 wrong | none | 600 steps, 0 contacts, 0 differ |
| core ks_ferrari_f2004 2 | 3,200 | 0 | 169 / 500,791, 0 wrong | 102 / 816, 0 differ | 1,600 steps, 898 contacts, 0 differ |

Found on the way: the port had never read the joint maker's switches ("soft deep" stayed off; no single-car contact was deeper than 0.07 m, the touch's are 0.25 m).

Not done in part 2: pair tags 1 and 2 of `+0x9324a0` (never pushed on the drive), batched car-car joints (`car_pairs` switch, body flag 0x200), the moving-surface joint (wrapper +152 and not +153), a container rebuilt at every collide (+218, asserted clear), libccd, the box-trimesh path between cars (the boxes collide only with the track's category).

## Task C5h: the tyre rays

### The raycaster (dwrite IDA)

- `+0x92fe80(core, length)`: a tyre raycaster (32 bytes, `cphys::ode_impl_raycaster`): +24 the length,
  +16 an ODE ray geom (`+0x169dbb0`, class 5) with flags |= 0x10000 (first contact) | 0x20000 (back-face
  cull). Four per car, made in the set-up.
- `+0x92b970(raycaster, out, org, dir)`: the tyre's ray, `+0x92fac0(_, out, org, dir, length)`: the set-up's
  (16,986 on Spa for either car); both call the hook `+0x2817688` when set and `dir.y == -1` (never set),
  else `+0x932900(out, org, dir, length, ray geom or null)`.
- `+0x932900`: Embree when `+0x2820270` is null, byte `+0x28031ff` (Embree on: `ODE_BATCH_RAYCAST` 0) is 1 and
  `+0x9229f0`'s state byte (`+0x2838668`) is > 0. `rtcIntersect1` (tnear 0, tfar = length, mask and id left
  as they were, context flags 0, instID -1); miss: hit byte +32 and mesh +24 cleared; a hit is taken unless
  the ray is "down" (`dir.y == -1`, a ray geom, byte `+0x2812c7f` clear) and the face's `Ng.y < 0`: point =
  org + dir * tfar per axis, normal = Ng * (1 / sqrt((x² + y²) + z²)), flipped by `+0x922b80` when the mesh
  is two-sided (+40, all 455 Spa meshes) and faces away, mesh = list entry of `geomID`. Otherwise ODE's
  ray `+0x926270` (the thread's own ray `+0x924ff0`, flags |= 0x30000, when the caller gave none; its
  length was the cast's in every proof).
- `+0x9229f0`: the first call sets the state byte to -1 and posts the scene build (`+0x922b70` →
  `+0x9223e0`) to a pool; the state becomes 1 when it is done. **Which rays find it ready is a race**:
  4 runs switched after 16,986, 11,806, 9,431 and 9,319 of the 16,986 set-up rays; never later, so
  every tyre ray of every run went through Embree.
- `+0x926270(_, ray, out, org, dir)`: out = point 0, normal (0, 1, 0), mesh 0, hit 0; `dGeomRaySet`
  (`+0x169dc30`, origin and normalised direction in double); `dSpaceCollide2` (`+0x168a5b0`) of the ray
  against the track space (`**(+0x2817690 + 16)`) under its SRW lock with `+0x932f70`: spaces recursed,
  else both bodies null → `dCollide` with one contact, kept when its depth < the best (strict). Hit: point
  and normal to f32, mesh = the other geom's user data. The ray-first collider is the swapped
  `dCollideRTL` (`+0x16b2490`): ray flags at +12, max distance (f32) the ray length, the mesh's
  rotation as floats with no translation, origin (f32)(ray pos - mesh pos), OPCODE's `InitQuery`
  (`+0x16f4a80`) and segment stab (`+0x16f65c0`), groupings as the Vanilla port's; per face the
  world triangle in double (`+0x1694600`), its normal by the cross product, `dSafeNormalize3`, depth =
  the face distance, pos = depth * dir + ray pos.
- The mesh list `+0x2885370`: 455 mesh objects on Spa, newest first against the track space's geoms
  (list i = geom 454 - i), each with its ODE geom (+16), two-sided flag (+40), vertex / index block
  (+48: f32 vertices, u16 indices, the same arrays the trimesh got).

### Embree's build (part 1)

`crates/rustyac-ode/build.rs`, only with the feature `embree` (on in `tools/csp_oracle` only; the
browser and `rustyac` without `--csp` never link it): the source from `EMBREE_DIR`, else
`git archive v3.13.4` of `ignored/embree`; CMake with Ninja inside `vcvars64` (found by `vswhere`;
Visual Studio ships both), Release, `EMBREE_STATIC_LIB`, tasking INTERNAL, ISPC, tutorials and
filter functions off, ISA SSE2 + AVX + AVX2 on, SSE4.2 and AVX-512 off (CSP's strings: no ray masks,
back-face culling or filter functions, every geometry type), `CMAKE_POLICY_VERSION_MINIMUM=3.5` for
CMake 4. Needs on the PC: Visual Studio with the C++ tools (found by `vswhere -latest`), git (for the archive);
about 23 minutes at 4 jobs, 390 MB of build output per target folder. CI: a step clones
v3.13.4 into `$RUNNER_TEMP/embree` and sets `EMBREE_DIR`; the job's timeout is 90 minutes for an
uncached build. Built with MSVC 19.51; CSP used 19.29 (VS 2019 16.11): identical on every ray, so
the compiler does not matter here. Licence: Apache-2.0 rows in `LICENSING.md` and
`THIRD_PARTY_NOTICES.txt` (`tools/notices.py`).

Port: `crates/rustyac-ode/src/csp_ray.rs`: `Scene::new` (device string, quality HIGH, robust from
CSP's byte, one triangle geometry per list mesh with the list index as id, u16 indices widened),
`intersect` and `cast` (`+0x932900`'s Embree half: `Cast::Miss` / `Hit` / `Ode`).

### Proofs (parts 1 and 2)

`csp_oracle` break kinds `e` (`rtcIntersect1` `+0x18d40f0`, inside a cast only), `y` (`+0x932900`), `n`
(`rtcNewDevice` `+0x18d4260`: CSP's device string replaced by the oracle's, `CSP_ORACLE_ISA=<isa>` adds
`max_isa=` on both sides), `v` (`+0x926270`, the port's ODE ray against a copy of CSP's track space;
return sites `s`: `x`, `k` and `u` are the island and collision recorders'),
`tools/csp_oracle/src/rays.rs`. `SETUP_LOG=1 BRK=18d40f0e,932900y,18d4260n,926270v bash
re/scratch/taskC5h/brk.sh <car> 600` (`ODE=1` writes `[PHYSICS_EXPERIMENTS] ODE_BATCH_RAYCAST=1`):

| run | Embree intersections / casts (wrong) | ODE casts (wrong) | drive hash |
|---|---|---|---|
| F2004, default | 9,955 / 9,955 (0) | 9,432 (0) | `c26ebd88f4c50b6e` |
| RSS3, default | 9,447 / 9,447 (0) | 9,940 (0) | `9dfc977c30fa86af` |
| F2004, `ODE_BATCH_RAYCAST=1` | none | 19,387 (0) | `410bb67f9225aab0` |
| RSS3, `ODE_BATCH_RAYCAST=1` | none | 19,387 (0) | |
| F2004 pinned to SSE2 / AVX / AVX2 | 2,400 / 2,400 (0) each | | `1a094e29…` / `1a094e29…` / `c26ebd88…` |

Every compare is bits: Embree's tfar, geomID and on a hit Ng, u, v, primID; the out struct's point,
normal, mesh and hit byte. The ODE rays' flags are only ever 0x3001d / 0x30019 (first contact and
cull, no closest hit). wasm: `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="--sysroot <target/wasm-sysroot,
Windows form>" cargo clippy -p rustyac-ode --target wasm32-unknown-unknown -- -D warnings` clean.

Port of the ODE ray: `crates/rustyac-ode/src/csp_raycast.rs` (`cast(&Collision, org, dir, &Ray)`), the
OPCODE half shared with Vanilla's `collide_ray_mesh` through `collision::stab` (Vanilla unchanged).
Unhandled: closest-hit rays, trimesh ray callbacks, quantised OPCODE trees (one Spa mesh has one; no
ray reached it).

### Part 3: the whole world with own rays

`csp_core::Core::set_rays` (the list's meshes, Embree's settings, `+0x2812c7f`) and `Core::cast`
(`+0x932900`: Embree once ready, else ODE's ray on the port's own track space, cleaned as
`dSpaceCollide2` cleans it: stale boxes made, dirty marks cleared, table rebuilt). The port's track
now comes in at the first ray (`port.rs` `track_in`; the core is `+0x2817690` less 16), not at the
first world step, since 16,986 rays come first. **The race**: the port's model is "ODE until the first
tyre ray, Embree from it", what every run above did; the oracle pins CSP to it (`rays.rs` `pin`: the
state byte held at -1 until then, then CSP's build started and waited for). Drive hashes with the pin
equal the unpinned ones above.

Proof (`tools/proofs/csp.sh` `core <car> <n>`, breaks `932900y,18d4260n` added; run by
`re/scratch/taskC5h/p3.sh`), nothing taken from CSP but the track's built data:

| case | world steps compared | differ | answers set-up / steps, wrong | rays set-up / tyre | trimesh pairs |
|---|---|---|---|---|---|
| core ks_ferrari_f2004 1 | 1,200 | 0 | 17,071 / 98,055, 0 | 16,986 / 2,400 | |
| core rss_formula_rss_3_v6_2026 1 | 1,200 | 0 | 17,071 / 85,492, 0 | 16,986 / 2,400 | |
| core ks_ferrari_f2004 2 | 3,200 | 0 | 17,155 / 513,591, 0 | 16,986 / 12,800 | 102 / 816, 0 differ |
| F2004 with `ODE_BATCH_RAYCAST=1` | 1,200 | 0 | 17,071 / 98,055, 0 | all ODE | |

Traps: Embree's first device made inside a break hung (`rtcNewDevice` never returned; on its own
thread too): the oracle makes an empty scene at start when the port is on. Before the first world
step the track's boxes are stale (flags 0x1d): ODE's ray cleans the space first, so the port must too.
The track space is `**(+0x2817690 + 16)`, not `*(+0x2817690 + 16)`.

### Vanilla (C5h)


Vanilla's ray against the trimesh (`collision.rs` `collide_ray_mesh`) now calls the OPCODE half it shares
with `csp_raycast` (`collision::stab`), unchanged otherwise; `rustyac-ode` and `rustyac-physics` unit tests
pass. `tools/proofs/run_all.sh --quick` (2026-11-20, 1 h 06 min): physics 9/9, fresh 63/63, render 18/18,
gui 29/29, browser 18/18, ai_page 10/10, net 16/16, replays 6/6, dumps 6/6, shaders 4/4, sound 4/4,
python 1/1, launcher 1/1 identical. The csp area's first run found two oracle faults of this task (both
fixed): the ray break kinds had taken the island and collision recorders' letters (`x`,
`k`, `u`; the ray kinds are now `v` and `s`), and a script edit had turned `csp.sh`'s literal CR in
`tr -d` into a newline (every `words` case). Rerun of the csp area: 64/64 identical (13 min), the three `core` cases on the port's own rays among them.

## Task C5i: sizing the whole car

C5i (part 9) was planned at 1-2 sessions. It stopped before part 1 step 1 (rule 32), because the step
is several sessions on its own:

- **Nothing in rustyAC steps `csp_core` yet.** Only `tools/csp_oracle` builds a `Core`, and it feeds
  it from CSP's wrapper calls (`port.rs`) and from CSP's memory (`collision.rs` `port_track`: geoms,
  hash levels, `static_step`, `aabb_limit`, the prefilter / edge bytes; `rays::ray_meshes`: the Embree
  mesh list). `rustyac --csp` (`crates/rustyac-physics/src/csp.rs`) only changes how content is read.
- **`PhysicsCore` needs a second backend.** `car/body.rs` wraps Vanilla's f32 `World` directly
  (about 70 methods), and 65 more places in `rustyac-physics` reach `.world.` or `JointId`
  (`car/replay.rs` 19, `engine/mod.rs` 12, `race/referee.rs` 11, the suspensions, the track loader).
- **The set-up must come from rustyAC's own loaders.** The pieces are proven (`Model::build` gives
  CSP's tree node for node, `HashSpace::build`, the box floor of `EXTEND_COLLIDER_BOXES`, the mesh
  list's newest-first order), but nothing yet builds CSP's track (455 meshes on Spa) and car colliders
  from the track and car files instead of copying them from CSP.

Estimate, as three tasks:

| Task | Work | Sessions |
|---|---|---|
| C5i-a | `PhysicsCore` on `csp_core` with `--csp`; CSP's track and car set-up built from rustyAC's loaders and checked against `port_track`'s copy; Embree in the Windows desktop `rustyac.exe` (release workflow, CI, licence rows) | 2-2.5 |
| C5i-b | whole-car rows: `rustyac --csp` against `csp_oracle` per step (pose, velocities, tyres, suspension, engine, controls), F2004 and RSS 3 V6 on Spa, 600+ steps; first verdicts | 1-1.5 |
| C5i-c | the first differences: CSP car code outside the core that is not ported (unknown size until C5i-b's rows run), the car collision callback `+0x587cc0` if a row reaches it, then v1.1.5 | 1-3 |

**Part 3 (CPU answer), done.** Every `csp` case runs CSP and the port live on one machine and compares
in that run; the area keeps no results, so there is no cache key that Embree's ISA should be part of.
The ISA only has to go into a key when a C5i-b row keeps a recording. The port's Embree is built with
CSP's ISA set (`crates/rustyac-ode/build.rs`: SSE2, AVX, AVX2; SSE4.2 and AVX-512 off), so on any CPU
both pick the same kernels. Measured CPU flags (`IsProcessorFeaturePresent`, FMA3 from MSVCR120's
`_set_FMA3_enable`):

| Machine | CPU | SSE2 | SSE4.2 | AVX | AVX2 | AVX-512 | FMA3 | Embree picks |
|---|---|---|---|---|---|---|---|---|
| farm VM | Xeon E5620 | yes | yes | no | no | no | no | SSE2 |
| this PC | i9-9980HK | yes | yes | yes | yes | no | yes | AVX2 |

### C5i-a part 1: CSP's set-up from rustyAC's loaders

`crates/rustyac-physics/src/csp/core_track.rs` (`build(&Track) -> CspTrack`) and `core_car.rs`
(`build(data, game_root, car) -> CspCar`) build what `port_track`, `ray_meshes` and the car's
collider calls used to copy out of CSP. `csp_oracle` checks them with `CSP_ORACLE_LOADER=compare`
(compare only) or `=use` (compare, then step on the loaders' set-up instead of CSP's copy); the `core`
proof cases run with `use` and need the "loader track" / "loader car" lines at 0 differ.

What the loaders had to learn:
- **Track.** One-triangle meshes (Spa geom 391) keep no tree data (mesh `None`, `tree_test` false).
  The Embree list is pushed per mesh geom n-1-i, then reversed. Category 1, hash levels (2, 11),
  `aabb_limit` 8, full box-box on, car levels (0, 5), prefilter on, edges off (switch table above).
- **Car boxes.** The `EXTEND_COLLIDER_BOXES` floor is skipped (CSP +0x413850) when the data has
  `script.lua`, or `colliders.ini` has `[_EXTENSION]` or a `COLLIDER*` section with `MAX_WEAR`
  (RSS 3 V6: floor 0).
- **Car mesh (`CLAMP_MESH_COLLIDERS`, detour +0x58e720 of `Car::initColliderMesh`).** Each vertex
  plus `[_EXTENSION] MESH_OFFSET`, through the body matrix, y raised to the lowest box bottom
  (`min(CENTRE.y - SIZE.y/2)`, start 1.0 or suspensions.ini `[FRONT] BASEY`), back through CSP's own
  4x4 inverse (+0x304a40, cofactors, not DirectXMath's). Under 0.3 m between top and floor: warning,
  car flag 0x200, mesh unchanged. The f32 round trip moves most vertices by an ulp, so the clamp
  has to run even where no vertex is raised.

Proof (F2004 and RSS 3 V6 on Spa): geoms 455/455, meshes 454/454, ray meshes 455/455, settings,
boxes (F2004 6, RSS 1) and the mesh collider (bits, node for node) 0 differ. The C5h `core` cases on
the loaders' set-up: F2004 600 steps (1200 world steps, set-up 17071, steps 98055, 0 wrong), RSS 600
(85492 steps, 0 wrong), two F2004 1600 steps (3200 world steps, 512937 answers, ttl live 978 and
shadow 7824 calls, 18078 contacts, all 0 differ).

**`csp_ttl` traversal fix.** With the real collider.kn5 instead of `csp_oracle`'s 8-vertex stand-in
box, 60 of 7824 shadow calls had the same contacts in another order. `+0x16e5900` is not stock
OPCODE: when both of a's children are nodes and b has a leaf, b's slots are the outer loop (each b
leaf fetched once, walked down a.pos then a.neg; b node children `collide(a.pos, ·)`,
`collide(a.neg, ·)`). Every other case is a-major as before.

### C5i-a part 2: `PhysicsCore`'s second backend

**Shape.** `PhysicsCore` (crates/rustyac-physics/src/car/body.rs) keeps Vanilla's f32 `World` as it was
and gains `csp: Option<Box<CspBody>>` (crates/rustyac-physics/src/csp/core_body.rs). `None` is Vanilla:
every method runs its old code. `Some` is CSP mode: each method's first line hands the call to
`CspBody`, which drives `rustyac_ode::csp_core::Core` (the double world, CSP's wrappers, collision and
ray code proven in C5g/C5h). One check of an `Option` is what Vanilla pays. A body's `RigidBody` id
is the CSP body id, a joint's `JointId` the CSP joint id, a `GeomId` the index into CSP's geoms.
`PhysicsEngine::set_track` turns the backend on (`use_csp`) when CSP mode is on, before any body is made.

**One track core.** `Track::csp_core()` builds CSP's track once per loaded track (part 1's
`core_track::build` → `Core::set_track`, `set_rays`, the track space cleaned as the cars' first tyre ray
cleans it). Every physics core of CSP mode starts as a copy of it (the trimesh data is shared,
`Arc<TrackMesh>`). The tyres' rays go to a second copy behind a lock (`CspCore::tyre_ray`):
`Track::ray_cast` asks it in CSP mode, so cars, replays, the net session and the recorder get CSP's rays
through the same `RayTrackCollisionProvider` as before.

**The engine's copies.** The engine keeps one world and each car a copy (as in Vanilla). The direct
`.world` reads and writes in the engine, the state hash, the HUD, the AI's car view, the net replay rows,
the chassis trace and the recorder go through neutral calls instead: `body_state` (pos, q, velocities,
R, mass, inertia, force accumulators as f32), `slot_counts`, `copy_body_state_from`,
`copy_joint_state_from`, `copy_geom_bits_from`. `csp_core::Core` got the matching pieces: `step` split
into `collide` + `step_world`, `copy_body_from`, `copy_joint_from`, `geom_body`, `joints_made`, `clean_track`.
Left on Vanilla's world on purpose: `car/replay.rs`'s 18 sites (the oracle runner replaying the game's
own Vanilla calls), the recorder's fault injection, and the oracles in `tools/`.

**What CSP mode does not have yet (shortcuts, each marked in the code).**
- Slider and ball joints (only the strut suspension makes them): CSP mode asserts. No strut car is
  among the CSP cars tested.
- Loose track objects (cones, `--track-objects`): CSP mode builds none.
- `set_contacts` (the oracles' recorded contacts) and the force tape stay Vanilla-only.
- `no_finite` (CSP byte +0x280320f) is taken as false (its default). Wrong: it is `OPTIMIZE_ROTATION`,
  default 1; fixed in C5i-b ([below](#task-c5i-b-the-whole-car-against-csp)).
- Local-force calls CSP never recorded (`ADD_LOCAL_FORCE_AT_POS`, `ADD_LOCAL_TORQUE`, the
  velocity setters, `local_to_world_normal`) are made from world vectors with CSP's own maths.
- A build without Embree (the browser, non-x64 targets) casts ODE's rays (CSP's `ODE_BATCH_RAYCAST=1`
  path). Since part 3 the Windows `rustyac.exe` casts Embree's, as CSP does by default.

**Smoke test** (proof case `csp/smoke`). `rustyac --csp`: the F2004 (autodriver) and the RSS
(`--opponent …:auto`) together for 10 s at Spa, recorded, then replayed twice. Result: 3700 steps, no panic, the F2004
at 59.8 km/h on the road, both replays hash `120d2b99955bbd8b`. Also by hand: each car alone for 20 s
(after 20 s the F2004 is at 298.1 km/h in CSP mode and in Vanilla, 1 m apart: C5i-b found a lone car
still on Vanilla's world), two
F2004, and a F2004 against an AI F2004 (the autodriver runs into the AI car at La Source in both modes).
Replaying a CSP recording runs CSP mode (`csp=1` in the header). The same inputs with `csp=0` give
another hash, so the backend is really in use.

**Step time.** Vanilla, the same 60 s Spa drive (20463 steps, hash `bd3caf77f90d3989` before and after),
7 replays each, interleaved, while another program loaded the PC: before median 0.1441 ms a step,
after median 0.1440. (Earlier, with the PC idle, before was 0.0573.) CSP mode, one F2004, 3791 steps:
0.066 ms a step on ODE's rays, against 0.053 in Vanilla. Two cars: 0.35 ms (the car-against-car tree
collider). With Embree (part 3): 0.043 ms.

### C5i-a part 3: Embree in `rustyac.exe`, CI and the release

- **Which builds.** `crates/rustyac-game/Cargo.toml` turns on `rustyac-ode`'s `embree` for
  `cfg(all(windows, target_arch = "x86_64"))`: the release's `rustyac.exe` (and the launcher, which links
  rustyac-game). The browser (wasm) and the other `platforms.yml` targets keep ODE's rays: Windows on
  ARM cannot build Embree's x86 ISAs. Vanilla never calls it.
- **Build.** `crates/rustyac-ode/build.rs` builds Embree once per target folder (`target/embree-3.13.4-mt`,
  shared by the profiles, clippy and the tests; built in `OUT_DIR`, then moved). Source: `EMBREE_DIR`,
  else `ignored/embree` at tag v3.13.4. It stops with what is missing: no source (with the clone line),
  no Visual Studio with the C++ tools (vswhere), or CMake / Ninja failing.
- **CI.** `ci.yml`, `release.yml` and (x64 Windows only) `platforms.yml` clone v3.13.4 into
  `$RUNNER_TEMP/embree` before the build. CI caches `target` and `tools/*/target`, so the Embree build is
  cached with them (a cache miss: about 20 minutes, three times: the workspace's, `csp_oracle`'s and
  `web_pack`'s, which links rustyac-game through rustyac-web). The release builds the workspace
  without a cache: `timeout-minutes` 60 → 120.
- **Build time.** An uncached `cargo build --release --workspace --locked` on this PC (4 jobs): 24 min
  52 s, Embree about 20 of them (no other crate built while it ran). `rustyac.exe`: 12.1 → 30.1 MB.
- **Licence.** Embree is Apache-2.0: `LICENSE-APACHE` is the same text as Embree's `LICENSE.txt`, and
  `tools/notices.py` already writes its row (`THIRD_PARTY_NOTICES.txt`; Embree is not a crate, so the row
  is fixed in the script). The library's sources (`common`, `kernels`, `include`) carry only Intel's
  copyright; Kitware's lines are on CMake scripts and `sse2neon.h` (MIT) is ARM only. LICENSING.md
  says so.
- **Proofs.** The `csp/smoke` case on the Embree build: 3778 steps, the F2004 at 61.3 km/h, both replays
  `d20a8d396f2d1309`. Vanilla, the 60 s Spa drive with the PC idle, 5 runs each, interleaved: before
  median 0.0517 ms a step, after (Embree linked) 0.0506; hash `bd3caf77f90d3989` both. `run_all.sh
  --quick` (the `csp` area is all its cases): every area identical (physics 9, fresh 63, csp 65,
  render 18, gui 29, browser 18, ai_page 10, net 16, the rest too); workspace clippy clean.

**Resume here (C5i-a):** done. Next: C5i-b ([sizing](#task-c5i-sizing-the-whole-car)).

## Task C5i-b: the whole car against CSP

### Part 1: CSP's own record

`csp_oracle --drive` writes `car_root/states.bin`: after every physics step, every car's
`CarPhysicsState` as CSP's `Car::getPhysicsState` gives it (the game's 0xb70-byte layout, the one the
Vanilla physics area compares). `rustyac --physics-states <file>` writes the same layout from
`rustyac --replay --headless` (`CarView::capture_world`). `csp_oracle --compare-states <game> <port>
<cars>` compares them value by value (`member[k]`: line k of the member's `{:#?}` text; an f32 prints
so it reads back to its bits) and prints, per value, the first step it differs, earliest first.

- **Repeatable.** The F2004 on the Spa lap tape, 1000 steps, run twice: `states.bin` byte for byte the
  same (steps hash `fab5e99c7314a9b6` both).
- **The comparison itself, on Vanilla.** `csp_oracle --vanilla` (acs.exe's own car, CSP not loaded)
  against `rustyac --replay` of the same tape, F2004, 300 steps: 1071 of 1106 values equal at every step.
  The 35 others are fields rustyAC's view does not fill like the game's (sector ids of
  `tyre_surface_def`, `last_ff_final`, `body_work_volume`, `time_stamp`, `ride_height`, `setup_state`,
  `gear_rpm_window`, the view half of `tyre_thermal_states`, `lock_controls_time`, `anti_squat`,
  `caster`), all constant from step 0. Pose, velocities, every tyre value, suspension, engine and gear
  are bit-equal.
- **CSP's view.** CSP's `getPhysicsState` hook (`+0x590220`, first chunk 3076 bytes) rewrites some
  fields after the step: it low-passes `acc_g` (0.25) and the wheels' angular speed (the wall row's
  step-1 tyre speeds are exactly 0.25 × the port's), and fills `ground_plane` and
  `normalized_spline_position` from its own plane and spline. Those are view values; the proof case
  skips them when it names the first differing value.

### Part 2: the rows (proof area `csp`, cases `row <car> <drive>`)

Each case: CSP live drives the tape (`csp_oracle`, workers 0, `RANDOMIZE_WHEEL_ANGLES=0`), the same tape
(car swapped, `csp=1`, cut after the case's steps) replayed by `rustyac --csp` with the same start, the
two records compared; `CSP_ORACLE_BREAK=587cc0` counts CSP's car collision callback. Live on one PC, no
kept recording (so no Embree ISA key).

**Two wiring mistakes of C5i-a found and fixed (a).** A per-step core trace (`CSP_CORE_TRACE=<file>`:
every force, torque, body, joint and world step of `csp_core`, written by `rustyac --csp` and by
`csp_oracle`'s port fed CSP's own calls) found them:

1. **A lone car never used CSP's core.** Only `PhysicsEngine::set_track` (two or more cars) switched the
   core to CSP's; a car alone (and the replay runner's car) built Vanilla's f32 world with CSP's rays.
   C5i-a's "alone, CSP and Vanilla 1 m apart after 20 s" was that. `RayTrackCollisionProvider::track`
   now gives the track and `RollingChassis::new_with_objects` calls `use_csp` in CSP mode.
2. **Body flags.** CSP makes every car body with `no_finite` set: the byte `+0x280320f` is general.ini
   `[PHYSICS_EXPERIMENTS_DONE] OPTIMIZE_ROTATION` (hidden, default 1; written by `+0x1402bd0` at
   `+0x1403f04`), not false as C5i-a took it.
3. **The fuel tank's fixed joint.** rustyAC set its ERP to 0.9 below 1 m/s, as Vanilla does; CSP's fixed
   joint's `setERPCFM` (vtable `+0x23051f0` slot 1) is a bare `ret`, so it stays 0.3.

After them the first three world steps' entries (bodies, joints, parameters) are identical, and the
first difference is a tyre force at physics step 2.

| Row | Steps | Verdict | Values equal at every step | First differing value (past CSP's view) | `+0x587cc0` calls | Class |
|---|---|---|---|---|---|---|
| `row ks_ferrari_f2004 lap` | 4000 | DIFFERENT | 644 of 1106 | step 2 `world_matrix`: 2.0008296e-5 (CSP) vs 2.005232e-5; from front-left tyre's force at step 2 (load 259.70 vs 259.30) | 26 | (b) CSP's tyre step |
| `row rss_formula_rss_3_v6_2026 lap` | 4000 | DIFFERENT | 610 of 1106 | step 0 `air_density`: 1.1855999 (CSP, Vanilla's law) vs 1.1127756 (port, CSP's extended law) | 621 | open (oracle limit) |
| `row ks_ferrari_f2004 wall` | 6667 | DIFFERENT | 621 of 1106 | step 154 `world_matrix[3]`: -0.5623173 vs -0.56231904 (CSP's view fields differ from step 1) | 3977 (from step 55) | (b) as the lap row |
| two F2004 touching (C5g layout) | 1600 (CSP only) | not run on the port | | | 1599 (from step 65) | C5i-c |

- **F2004 (b).** Every core call before the tyres' first forces matches; the front-left tyre's force at
  step 2 has the same direction and 0.15 % more load in CSP. The force comes from `Tyre::step`, which
  CSP replaces for stock cars too (`docs/csp/physics_tyres_suspension.md` §1-2: gas-law pressure,
  vertical-stiffness conditioning, brake torque limit, CSP's contact search, `getCorrectedD`,
  `stepDirtyLevel`; plan item CSP-7). The exact item is not found yet. Three hidden switches set to 0 in
  the oracle's `general.ini` (`BRAKES_LIMIT`, `SLIDING_FIX`, `SMOOTH_CONTROLS_LOCKING`) left the row as it
  was (877 of 1106 at 50 steps each time).
- **RSS 3 (open).** The car is `extended-2`, so the port uses CSP's air law (C4a, proven against CSP's
  own function). CSP live in the oracle keeps Vanilla's density at every step, though its extended-car
  creator (`+0x5e32e0`) runs once and `+0x588850` / `+0x5bdfa0` every step: in the oracle CSP has no
  track config (C4a: a registered record makes CSP's whole extended step run, which needs it), so this row
  cannot tell which side is right until the oracle loads CSP's track config.
- **The callback.** `+0x587cc0` (first chunk 2946 bytes; car state only: damage, events) is reached by
  every row, the lap too (26 times in 4000 steps), not ported.
- **Two cars.** Not run on the port: the oracle-tape runner is a lone car, and the C5g layout (the second
  F2004 parked 5.5 m beside) has no spawn on the replay side. The callback is reached; the row goes to
  C5i-c with the rest, as the single car already differs at step 2.

**(b) list for C5i-c.**

| Item | Where | Size | Rows |
|---|---|---|---|
| CSP's `Tyre::step` for stock cars (the first difference) | Tyre hooks, `Tyre::step`; `addTyreForcesV10` body; `addGroundContact` body | 152,494 bytes of pseudo-C (2,544 lines for `Tyre::step`); 10,040 B; 4,532 B | all |
| CSP's `getPhysicsState` view (low-passed `acc_g` / wheel speed, plane, spline) | `+0x590220` | 3,076 B | all (view only) |
| car collision callback | `+0x587cc0` | 2,946 B | all |
| CSP's extended air in the oracle (track config) | `0x2821430` | unknown (C4a: grows without end) | RSS 3 |

### Part 3

- **CI's Embree.** `web_pack` builds Embree because it depends on `rustyac-web`, which depends on
  `rustyac-game`, which turns `rustyac-ode`'s `embree` on for x64 Windows; `web_pack` itself only packs
  content and never casts a ray. Not cut (moving the feature out of `rustyac-game` would touch every
  desktop build). Instead `build.rs` reads `RUSTYAC_EMBREE_LIB` (the folder to build into and link from),
  and `ci.yml` points it at `$GITHUB_WORKSPACE/target/embree-3.13.4-mt`: the workspace builds it, and
  `csp_oracle` and `web_pack` find it there. A cache miss builds it once instead of three times. The
  release stays one uncached build.
- **CSP mode's shortcuts on the installed content** (no drive; C5i-c refused both: such a session runs
  Vanilla's core with CSP's data and says so, [C5i-c part 1](#part-1-strut-cars-and-loose-track-objects-refused-not-ported)):
  - **Strut suspension asserts** (`PhysicsCore::create_slider_joint` / `create_ball_joint`, "CSP mode has
    no slider joint yet"): `acd_check --strut` lists 55 of the 207 installed cars: abarth500,
    abarth500_s1, alfa_romeo_giulietta_qv(_le), bmw_1m(_s3), bmw_m3_e30 (+ _drift, _dtm, _gra, _s1),
    bmw_m3_e92 (+ _drift, _s1), bmw_m3_gt2, bmw_z4 (+ _drift, _gt3, _s1), ks_abarth500_assetto_corse,
    ks_alfa_mito_qv, ks_alfa_romeo_155_v6 (front and rear), ks_alfa_romeo_4c (rear), ks_audi_a1s1,
    ks_audi_sport_quattro (+ _rally, _s1; front and rear), ks_audi_tt_cup, ks_audi_tt_vln,
    ks_bmw_m235i_racing, ks_bmw_m4 (+ _akrapovic), ks_ford_escort_mk1, ks_ford_mustang_2015,
    ks_porsche_718_boxster_s (+ _pdk) and _cayman_s (front and rear), ks_porsche_911_carrera_rsr,
    _911_gt3_cup_2017, _911_gt3_r_2016, _911_gt3_rs, _911_r, _935_78_moby_dick, _991_carrera_s,
    _991_turbo_s, ks_porsche_cayman_gt4_clubsport / _std (front and rear), ks_ruf_rt12r (+ _awd),
    ks_toyota_ae86 (+ _drift, _tuned), ks_toyota_celica_st185 (front and rear), ks_toyota_gt86,
    ruf_yellowbird.
  - **Loose track objects not built** (`track_survey --csp`, the loose-objects column): 37 of the 66
    installed layouts have some: ks_barcelona (3 layouts, 13), ks_black_cat_county (3, 3), ks_brands_hatch
    (2, 20), ks_laguna_seca (33), ks_monza66 (3, 13), ks_nordschleife (endurance 35, endurance_cup 25,
    nordschleife / touristenfahrten 14), ks_nurburgring (4, 21-23), ks_red_bull_ring (3, 11),
    ks_silverstone (4, 24-26), ks_silverstone1967 (41), ks_vallelunga (14 / 10 / 6), ks_zandvoort (8),
    monza (2, 20), mugello (8), spa (2, 6). Spa's 6 are on the rows' track: a row that hits one would
    differ there.

### Vanilla

Vanilla's code paths are unchanged (the fixes only run with `--csp`). `run_all.sh csp physics`: csp 65 of
68 identical (the 3 others are the new rows), physics 121 of 121. `run_all.sh --quick`: every area
identical but the 3 rows and browser's flags.md check, which failed only because the edit had turned
`docs/flags.md` into CRLF (web_pack's test splits on `
## `); LF again, `usage_and_docs` passes.

**Resume here (C5i-b):** see the table at the top.

## Task C5i-c: the C runtime, CSP mode's refusals, the car collision callback, two cars

### Part 0: one C runtime inside the exe (the release blocker)

Since C5i-a linked Embree, `rustyac.exe` and `csp_oracle.exe` needed the Visual C++ redistributable
(`MSVCP140.dll`, `VCRUNTIME140.dll`, `VCRUNTIME140_1.dll` and seven `api-ms-win-crt-*` sets), which the
farm VM (like many players' PCs) doesn't have. Now every Windows MSVC build links the C runtime
statically: `.cargo/config.toml` gives `x86_64-pc-windows-msvc` `-C target-feature=+crt-static` (so CI
and the release get it too, and every tool under `tools/`), and `crates/rustyac-ode/build.rs` builds
Embree with `/MT` into `<target>/embree-3.13.4-mt` (the release flags on the CMake line:
`CMAKE_MSVC_RUNTIME_LIBRARY` left Embree on `/MD` under CMake 4.4). build.rs stops with a message when the
build has no `+crt-static` (a `RUSTFLAGS` in the environment replaces the config file's), as a mixed
link fails with 8 unresolved `__imp_*` CRT symbols.

| exe | imports before | after |
|---|---|---|
| rustyac.exe | MSVCP140, VCRUNTIME140, VCRUNTIME140_1, api-ms-win-crt-{convert,heap,locale,math,runtime,stdio,string} + system DLLs | system DLLs only (ADVAPI32, KERNEL32, WS2_32, bcrypt, d3d11, d3dcompiler_47, dinput8, dwrite, gdi32, ole32, oleaut32, user32, winmm, xinput1_4, ...) |
| csp_oracle.exe | the same runtime DLLs + ADVAPI32, KERNEL32, ntdll, ole32, bcryptprimitives | ADVAPI32, KERNEL32, ntdll, ole32, bcryptprimitives, synch |

Why static and not shipping the redistributable's DLLs: nothing shares C runtime state with another
module. Rust's allocator is `HeapAlloc` (no `malloc` handed across), the game-side maths that must match
the game go through `msvcr120.dll` loaded at run time (`rustyac-math`), and FMOD, `python33.dll` and CSP's
`dwrite.dll` keep their own runtimes. The maths rustyAC itself takes from the UCRT (`f32::sin`, `powf`, ...
in code that isn't held against the game) now comes from the SDK's static `libucrt` instead of the
machine's `ucrtbase.dll`: same source, and the proofs below (the areas that start `rustyac.exe`) say
whether a bit moved.

On the farm VM (no VC++ redistributable), `run_all.sh --quick --farm dumps launcher fresh sound replays
gui csp` (the areas that failed there with the runtime DLLs missing), 1 h 23 min:

| area | cases | identical | different | errors | before (missing DLLs) |
|---|---|---|---|---|---|
| dumps | 6 | 6 | 0 | 0 | every case ERROR |
| launcher | 1 | 1 | 0 | 0 | every case ERROR |
| fresh | 63 | 63 | 0 | 0 | DIFFERENTs |
| sound | 4 | 4 | 0 | 0 | DIFFERENTs |
| replays | 6 | 6 | 0 | 0 | DIFFERENTs |
| gui | 28 | 28 | 0 | 0 | `hud_cars_simple` DIFFERENT |
| csp | 69 | 61 | 8 | 0 | 47 ERRORs |

- The quick fresh subset's t18 game-replay cases (`t18_magione__ks_ferrari_f2004` lap and kerb strike)
  run and are identical on the VM; whether all 74 t18 cases are back needs a full run (not run here).
  `hud_cars_simple` isn't in the quick gui subset, so whether its frame-0 difference had the same cause
  is open for the next full run.
- csp's 8 differences on the VM: the 4 rows and the strut case named the PC's AC folder (Spa from the
  tape), which the VM doesn't have; csp.sh now passes them through lib.sh's `drive` (a copy naming the
  VM's AC folder), not proven on the VM yet. The 3 `core <car> <n>` cases are a VM difference, not the
  runtime: CSP itself runs to the end there, but its world hash differs from the PC's (`4509fe7bf7076e59`
  against `f363a77722849402`) and the port's loader answered no set-up call ("answers set-up 0"); the
  VM's CPU (Xeon E5620, no AVX) takes other paths in CSP (its Embree switch, ISA dispatch). The csp area
  keeps no results and was only ever proven on the PC; running it on the farm is new.

### Part 1: strut cars and loose track objects: refused, not ported

Sizes: CSP's strut is its own `SuspensionStrut` hooks (constructor, extra links, `setDamage`, step with
the damper marker and hash block, FIX_STRUT_FFB's steer basis: 9,210 bytes of pseudo-C,
[physics_tyres_suspension.md](physics_tyres_suspension.md)) plus a double slider joint the f64 core lacks;
loose objects are the `PhysicsObject` constructor hook (39,244 bytes: collider optimisation, a Barcelona
special case), `setWorldMatrix`, the pose sync `+0x68b330` and `CUSTOM_POBJECTS_MOTION`
([physics_car_core.md](physics_car_core.md)). Neither is small, so CSP mode refuses them:

- `rustyac_physics::csp::choose_core` (called by `GameSim::build` before anything is built, with the
  player's and the opponents' data folders and the track) keeps the session off CSP's core when a car has
  a STRUT suspension (front or rear) or a collider box with a zero side (`CspCore::add_box_collider`
  refuses it), or the track has loose objects (the desktop game builds them, `track_objects`), or the
  track doesn't build in CSP's core. The session then runs as `--csp` did before C5i-a: Vanilla's core
  with CSP's data (`csp::enabled()` still true; `csp::core()` false).
- What the player sees: the game's message banner, title "Custom Shaders Patch", "CSP physics for this
  car isn't ready yet: it runs with Vanilla's physics and CSP's data (<why>)" (`track` for a track), and
  the same line in the log (stderr, `CSP: ...`). The web build has no banner (log only).
- The asserts behind it stay (`create_slider_joint`, `create_ball_joint`, `create_track_object` in CSP
  mode) but no car or track reaches them now.
- The rest of CSP mode's panics, checked: the load-time ones (zero-side box, track core build) are
  `choose_core`'s too. Left: mid-step `Unhandled` collisions in `csp_collision.rs` (a trimesh tree kind,
  a pair other than box/trimesh, a reduction keeping no contact, container/space shapes), "a track geom
  moved" (`csp_core.rs`) and Embree ray errors: none was ever hit by a row, a car or a track can't be
  told from them before the drive, so they are in Not done.
- Note: with `track_objects` on (the desktop game) Spa and 36 other layouts run Vanilla's core in CSP
  mode; the rows and the oracle-made tapes have no loose objects.

Proof: `csp/strut abarth500` (the lap's first 1000 steps, CSP mode, abarth500): the line is printed, the
drive runs to the end (state hash 269aaa221602dd2d), no panic.

### Part 2: CSP's car collision callback `+0x587cc0`, ported

`chassis.rs` `csp_hit` (pure: inputs and the car fields it writes) and `RollingChassis::on_csp_collision`
(what CSP then does with the answer) replace `Car::onCollisionCallBack` in CSP mode. The branch is
general.ini `ALT_COLLISIONS_HANDLING=1` (this install's and CSP's default): CSP's own closing speed from
the contact's point velocities (double, `csp_core` `point_vel`), the other body's mass over the car's
(at most 1), damage zones from the car's box (front, back, +x, -x by the side the point is furthest out
of), suspension damage at most once in 0.1 s, sleeping frames, last collision times, the engine blow-up.
A ground shape (group 1 or 0x10) changes no damage. Shortcuts: only the ALT branch; online CSP's sleeping
car rule (`[ONLINE] CUSTOM_MOTION`) is not there.

Proof, in process: csp_oracle break kind `f` (`CSP_ORACLE_BREAK=587cc0f`) stops at every call of CSP's
callback, reads its inputs and the car's fields, calls the port's `csp_hit` on the same, lets CSP run, and
compares every field CSP wrote, as bits. Every row:

| row | calls | ground | damaging | setDamage | differ |
|---|---|---|---|---|---|
| F2004 lap 4000 | 26 | 26 | 0 | 0 | 0 |
| RSS 3 lap 4000 | 621 | 621 | 0 | 0 | 0 |
| F2004 wall 6667 | 3977 | 3977 | 0 | 0 | 0 |
| two F2004 1600 | 1917 | 443 | 1474 | 590 | 0 |

The rows' first differences didn't move (the callback writes nothing the tyre step's first difference
depends on): the wall row's is still step 154.

### Part 3: does real CSP give Spa a track config? Yes; the port's air is right

This install has `extension/config/tracks/loaded/spa.ini` (visual), and CSP's extended air doesn't hang
on it anyway: CSP's air density hook (`+0x588850`) takes the car's CSP record from the per-car list at
`dwrite+0x28213f0` (or the loading object's +0xe0 while a car loads), and only with a record whose
+0x228 is set uses CSP's law. The list is filled by CSP's car-load finisher (`+0xf35b50`), which runs
in the game for every car and which the oracle never calls (it builds cars through the game's own
constructor, not the loader). So in the game an extended car (RSS 3) at Spa gets CSP's law (1.1128 at
Spa's start), the port's value; the oracle's CSP keeps Vanilla's 1.1856. Pushing the record into the
list by hand crashed the oracle's step (the finisher's other set-up is missing), so the oracle side stays
as it is: the RSS 3 row's first difference is pinned EXPECTED with that reason
(`tools/proofs/expected_skips.txt`), and C5j or a later oracle task that runs the finisher removes it.

### Part 4: two cars

`--physics-states` now writes each car's GUID (the views come in GUID order). A tape can place the oracle
cars: `oracle_gap=<m>` (the opponents at the spawn plus n×gap along the spawn's tail, as csp_oracle's
`CSP_ORACLE_GAP`), and an oracle set-up's opponents are built into the engine (`TrackRun::build_in`;
before, they weren't, and the engine's step asserted). csp_oracle `CSP_ORACLE_PARK=last` parks the last
car on rustyAC's parked driver's controls (brake and clutch 1, the rest 0), so car 0 drives the tape as
rustyAC's player does. Row `csp/row ks_ferrari_f2004 two 1600`: car 0 drives the lap tape, car 1 stands
5.5 m ahead of it (`oracle_gap=-5.5` along the tail) and car 0 drives into it (1474 damaging callback
calls).

| row | steps | verdict | first difference past the view list (pinned) |
|---|---|---|---|
| F2004 lap | 4000 | EXPECTED (644 of 1106 equal) | car 0 step 2 world_matrix[4] 2.0008296e-5 vs 2.005232e-5: CSP's stock tyre step (C5j) |
| RSS 3 lap | 4000 | EXPECTED (610 of 1106) | car 0 step 0 air_density 1.1855999 vs 1.1127756: the oracle's air (part 3) |
| F2004 wall | 6667 | EXPECTED (621 of 1106) | car 0 step 154 world_matrix[3] -0.5623173 vs -0.56231904: CSP's stock tyre step (C5j) |
| two F2004 | 1600 | DIFFERENT (car 0 687, car 1 698 of 1106) | car 1 step 1 world_matrix[3] -0.98705477 vs -0.98706245 (not pinned); car 0's is the lap row's, step 2 world_matrix[4] |
| strut abarth500 | 1000 | IDENTICAL | the message, and the drive runs to its end |

Car 1's first difference is at step 1 (world matrix; body velocity 0.608 vs 0.373 m/s, wheel speeds
different, no tyre load different): the parked car is not the same from its first step. It is not CSP's: the same
row with Vanilla on both sides (csp_oracle `--vanilla`, the tape without `csp=1`) has car 1's first
difference at step 1 too, so it is the second car's set-up (its spawn drop, its controls or its aids
against the oracle's), not found in this task (rule 32). Not pinned: it stays DIFFERENT.

### Pinned first differences (EXPECTED)

`lib.sh` `pinned`: a line `<area> <case> | first <difference> | why` in `expected_skips.txt` makes a row
EXPECTED only while its first difference (past the view list: car, step and value) is that one; an
earlier step or another value is DIFFERENT again. The F2004 lap and wall rows pinned CSP's stock-car tyre
step (since C5j, the later body difference: [C5j](#task-c5j-csps-tyre-step-for-stock-cars)), the RSS 3
row the oracle's air (above).

### Vanilla

Vanilla's code paths are unchanged (CSP mode only: `csp::core()` is false without `--csp`, the callback
runs only on CSP's core's contacts, `oracle_gap` only in an oracle tape). On the PC, `run_all.sh --quick`:
every area identical (physics 9, fresh 63, sound 4, render 18, gui 29, python 1, replays 6, net 16,
browser 18, ai_page 10, shaders 4, launcher 1, dumps 6) but csp (66 identical, 3 EXPECTED rows, the two
row DIFFERENT); `run_all.sh csp physics`: csp the same, physics 121 of 121.

**Resume here (C5i-c):** see the table at the top.

## Task C5j: CSP's tyre step for stock cars

### Part 0: the two-car row's second car

`oracle_gap` put car 1 5.5 m ahead of car 0 at car 0's spawn height, but Spa's road climbs about 19 cm
there: car 1 started sunk (step-0 tyre loads 38370, 24778, 32791, 26678 N against car 0's 767, 0, 0, 0),
and the port and CSP push a sunk car out differently. Not its parked controls. Tape key
`oracle_lift=<m>` (csp_oracle `CSP_ORACLE_LIFT`) lifts each opponent by n×lift; 0.18 m still sinks it at
step 2, 0.2 m lands it at step 22. Row `two` uses 0.2: car 1 now matches to step 171 (859 of 1106
equal; before, step 1, 698). Open question: a sunk lone car differs at steps 1-3 too (the port's and the
game's push out of a deep start), not looked at.

### Part 1: the survey

Every function of CSP's tyre region (`+0x69d320`..`+0x6acff0`) as a plain break (`re/scratch/taskC5j/survey.sh`),
F2004 and RSS 3, steps 0-2: both cars take the same path, every tyre every step. CSP's `Tyre::step`
(`+0x6a0570`, called from the car step `+0x58bccc`) finds no tyre extension for a stock car (`+0xf2f660`
gives null) and calls the original `Tyre::step` (`0x140283800`, slot `0x1827f9780`); in there each hooked
call finds no extension either and calls the original through its slot. The doc's claim (build 4184,
`physics_tyres_suspension.md`) that stock cars get CSP's extended tyre is wrong for 4305 in the oracle.

| hook (call site in acs) | address | size | reached (F2004, RSS 3) | differs from Vanilla's | what it changes | estimate |
|---|---|---|---|---|---|---|
| Tyre::step (`+0x58bccc`) | `+0x6a0570` | 0x56d8 | both, every tyre | no: calls the original; the after-call (`+0xf4cd50`) has no scope object, `+0x6a5808` only copies `tyre+0x2f4` out | nothing | - |
| addGroundContact (`acs+0x283f54`) | `+0x6a70c0` (body `+0x6a7190`) | 0x11f0 | both | no: original | - | 1 session (extended cars) |
| addTyreForcesV10 (`acs+0x283f99`) | `+0x6a8410` (body `+0x6a84a0`) | 0x2738 | both | no: original | - | 2 sessions (extended cars) |
| acos helper (`acs+0x27f07c`) | `+0x6a8380` | 0x8a | both | no: TLS `+0x188` null, the original | - | - |
| getCorrectedD (`acs+0x27f2b8`) | `+0x69ee20` | | both, steps ≥ 1 | no: original | - | - |
| stepDirtyLevel (`acs+0x27f3b2`) | `+0x6a65e0` | | both | no: original, then nothing | - | - |
| updateAngularSpeed (`acs+0x28426a`, non-driven fronts) | `+0x69e640`, tail `+0x69e80d` | 0x28d | both, 2 tyres | **yes**: CSP's own tail | sign test counts 0 as +1, so a wheel starting from 0 doesn't lock | ported |
| updateLockedState (from the tail; driven rears `acs+0x28427d`) | `+0x6a0290` | | both | no: original | - | - |
| stepThermalModel (`acs+0x284331`) | `+0x6a6940` (body `+0x6a69a0`) | 0x63d | both | no: original | - | 1 session (extended cars) |
| blankets (`acs+0x284ef5`) | `+0x6a6fe0` | | both | no: original | - | - |

Breaks on rvas ending in a-f trap: `arm_breaks` reads a last letter that is a kind as the kind, so
`…a`/`…b`/`…d`/`…e`/`…f` are not plain breaks (use the next instruction's address). Every lowercase
letter is now a kind; C5j's are uppercase.

**The difference.** CSP's tail (no extension): `w = torque/inertia·dt + w`; lock when
`(w_new >= 0) != !(0 > w_old)`; `w_old = w_new`; locked → 0; `|w| < 1` (or NaN) → ×0.9. Vanilla's
`sign()` gives 0 for 0, so at step 1 (`w_old` 0, `w_new` 0.0194) Vanilla locks the front-left and CSP
doesn't: the row's step-1 `wheel_angular_speed[1]` (0.0175 vs 0) and step-2 world matrix.

### Part 2: the port

`rustyac_physics::tyre::angular_speed_tail` is the tail after `updateLockedState`, with `csp` the CSP
sign test (`crate::csp::enabled()` in the step). In process: csp_oracle break kinds `U` (`+0x69e818`,
after `updateLockedState`: runs the port on the tyre's inputs) and `V` (`+0x69e8a4`, the end: speed, old
speed and lock as bits against the port's), `CSP_ORACLE_BREAK=69e818U,69e8a4V`: F2004 300 steps, 600 of
600 tails same.

| row | steps | before | now |
|---|---|---|---|
| F2004 lap | 4000 | step 2 world_matrix[4] | step 63 world_matrix[3] -0.98427385 vs -0.98427343 (644 of 1106) |
| F2004 wall | 6667 | step 154 world_matrix[3] | the same |
| two F2004 | 1600 | car 0 step 2 | car 0 step 165 world_matrix[3] (car 1 step 171) |
| RSS 3 lap | 4000 | step 0 air_density (the oracle's air) | the same |

At the lap row's step 63 the body (velocity, angular velocity, suspension and world matrices, cg height)
differs first; tyre loads, slips and forces only from step 64. So the next difference is not in a tyre's
outputs: the car step's other CSP hooks or the core. The three F2004 rows are pinned at these steps.

### Plan (sessions)

1. C5j part 2 continued (1 session): break the car step's other CSP hooks at steps 62-63 (suspension,
   drivetrain, aero, `+0x58b790`'s own components) the same way, port the first that differs.
2. Extended tyres (CSP's `addTyreForcesV10`, `addGroundContact`, thermal bodies): only for cars with a
   tyre extension, none of the proof cars; 3-4 sessions when one is chosen.

### Vanilla

`update_angular_speed` keeps Vanilla's sign test without `--csp`. On the PC: `run_all.sh --full physics`
121 of 121 identical; `--full csp` 66 identical, 4 EXPECTED (the rows above); `--quick` every other area
identical (fresh 63, render 18, gui 29, net 16, dumps 6, shaders 4, replays 6, sound 4, python 1,
launcher 1) but browser 17 of 18 (render scale 100 % to 50 %: an edge along the middle column, 17
against 4); browser again alone, 18 of 18.

### Session 2: the body difference

**The lap rows' set-up.** `oracle/game/track_spa_lap.ryin` has no `oracle_collide` keys, so rustyAC
replayed the F2004 lap row with collisions off (`replay.rs`: `chassis.collisions_enabled = self.collide.on`)
while the game always collides; at world step 62 the game has 3 chassis-vs-track contact joints. `csp.sh`
now adds the wall tape's collide keys (`oracle_collide=1 oracle_collider_mesh=1 oracle_mesh_bounce_vel=0000028b
oracle_no_collision_steps=0 oracle_floor=0`) to the lap and two rows' rustyAC tapes. With them, every core
call (`CSP_CORE_TRACE`) is equal through step 164.

**The sleep limit.** At step 165 the port's chassis velocity was zero: Vanilla's sleeping rule
(`sleepingFrames > framesToSleep`, 50) stopped the car, the game's did not. CSP's `Car::step` wrapper
`+0x58afc0` sets `framesToSleep` (Car+0x3e28) to 250 before the original, every step: other cars directly
(`+0x58b108`), the car with GUID 0 at the start of `+0x58a8d0`. That function then applies
`[PHYSICS_EXPERIMENTS] DISABLE_AUTOBRAKING` (general.ini, byte `0x28031e8`; 0 "Original" by default,
1 realistic, 2 adapted, 3 auto-braking: 500 frames, `sleepingFrames` capped at 498, flag 0x10000) and
a second setting (byte `0x2803218`+6, probably `AWAKE_IN_PITS`, not checked: within 1 m of a stored
position, `sleepingFrames = 0`). In the oracle (mode 0, not
in the pits) only the 250 stays (breaks: `+0x58ae06` and the return hit, `+0x58ac05` / `+0x58ae17` /
`+0x58af5e` not). Ported in `RollingChassis::step_car_begin` under `csp::enabled()`; the other modes are a
`shortcut:` comment. Break-tool note: plain breaks on instructions with a RIP-relative operand
(`+0x58ae0e`, `+0x58ae4a`, `+0x58af42`) never logged a hit here; break the next instruction.

`actions_state` joined the rows' view list (CSP's getPhysicsState fills it; rustyAC's view does not).

| row | steps | session 1 | now |
|---|---|---|---|
| F2004 lap | 4000 | step 63 world_matrix[3] | step 1417 tyre_grain[1] 4.08e-11 vs 0 (1012 of 1106 equal; nothing else differs) |
| F2004 wall | 6667 | step 154 world_matrix[3] | step 1414 tyre_grain[1] 5.46e-11 vs 0 (988; nothing else differs) |
| two F2004 | 1600 | car 0 step 165 | step 620 both cars (car 0 meets the parked car 1; port damage 14.09, game 0) |
| RSS 3 lap | 4000 | step 0 air_density | the same (pinned) |

`tyre_grain`: core temperatures, loads, slips and forces are equal at every step; CSP does not hook
`Tyre::stepGrainBlister` (`0x140284600`), but does hook `Tyre::setCompound` and `Tyre::reset`, so the
grain inputs (`GRAIN_THRESHOLD`, `GRAIN_GAIN`) or the surface are the suspects. The two-car contact: every
collision callback (`+0x587cc0`) equals the port's `csp_hit`, so it is in the contact itself.

**RSS 3 tail (U/V).** `COL=1 BRK=69e818U,69e8a4V rowc.sh rss_formula_rss_3_v6_2026 600`: 1200 tails, all same.

**RSS 3 air: more than small.** The finisher `+0xf35b50` (from `+0xf36950`, the car-extension step) was
run for its physics part (`re/scratch/taskC5j/finisher.patch`: car+0x3db4 bits, car+0x3e9c list index, the
per-car record pushed to `0x28213f0`, `+0x7ef3a0`). With a record, more CSP code wakes up, each needing a
session object the oracle does not have: the air hook reads the avatar's RaceEngineer (`avatar+0xf80`,
stand-in fixed it); `stepDirtyLevel` (`+0x6a65e0`) reads `record+528` and runs CSP's dirt/wet code
(`+0x8cc4c0`, scales the tyre's grip factors `+768/+772/+796/+800`) on the per-car array `0x28177c0`
(sized at session start by `+0x676560`; built by hand, fixed); then a fault in acs `SplineLocator::step`
(`FuelLapEvaluator::step`, a null CSP spline object via `+0x936db0`). Stopped there. So the part-1 survey's
"stepDirtyLevel: original, then nothing" holds only without a record: a car with CSP's record (RSS 3)
gets CSP's dirt code, which the port lacks too.

**Not now (written down).** CSP's own tyre code for cars with a tyre extension (3-4 sessions; neither
proof car has one). The sunk lone car's push-out difference at steps 1-3.

### Plan (sessions, after session 2)

1. `tyre_grain` (1 session): break the grain inputs in process (CSP's `setCompound` result: thresholds,
   gains), port what differs.
2. The two-car contact at step 620 (1 session): `CSP_CORE_TRACE` both cars around it.
3. RSS 3 air and dirt (2-3 sessions): the oracle builds CSP's session objects (spline, dirt arrays,
   RaceEngineer) so the finisher can run; then port CSP's dirt code.

### Session 3: neither difference was in the physics

**`tyre_grain`: the record, not the step.** csp_oracle break kind `G` (`CSP_ORACLE_BREAK=6a0570G`, at
CSP's `Tyre::step` hook: wheel, `GRAIN_THRESHOLD`, gamma, `GRAIN_GAIN`, load, ndSlip, core temperature,
hub velocity, grain, surface gripMod, consumption rate) gave CSP's inputs; the port's
`step_grain_blister` computes the same grain from them (4.083846691933005e-11 at step 1417, wheel 0).
The port's `--physics-states` never wrote it: `CarView::physics_state` left `tyre_grain` and
`tyre_blister` at 0. `RenderState` now carries `grain`/`blister` per wheel (`view.rs`). The lap and wall
rows: nothing past the view list differs in 4000 / 6667 steps; their pins are gone.

**The two-car contact: the oracle's collider.** Without `CSP_ORACLE_LOADER`, csp_oracle gives the game's
car an 8-vertex stand-in box (0.6 × 0.2 × 1 m) as its collider mesh (main.rs `build_car`, C5i-a); the
port has the car's `collider.kn5`. The two row never set it, so from step 620, when car 0 reaches car
1, the two worlds met different shapes (1315 callbacks, 491 `setDamage` with the box; 2043, 0 with the
real mesh). With `CSP_ORACLE_LOADER=use` (every row now), nothing past the view list differs in 1600
steps, both cars; its pin is gone. The callback check could not see it: it compares CSP's answer with
the port's on CSP's own inputs.

**Rows verdict.** A row whose values past the view list are all equal is IDENTICAL (the check had
wanted every one of the 1106 equal, the view list's too, which no row can be).

**Cases follow the installed content.** "refused off/csp" want the listed cars that are installed;
a refused car not in a list passes (named: "new (add to the lists in csp.sh)"), a listed one no longer
refused fails. "layouts" wants the listed `*_fa_2026` layouts that are installed; a layout not in the
list passes when the survey without `--csp` refuses it as "made for Custom Shaders Patch only" and
loads it with `--csp` (named), any other changed row fails. With Super's `pxw_sl_v4` and
`acu_mexico_2021`: all three IDENTICAL, naming them.

**Resume here (C5j):** see the table at the top.

## C5k: the car's CSP record

Task C5k: CSP's per-car record for cars with extended data (RSS 3), the oracle side first.

### Session 1: the finisher, and the record is a Lua script

**The finisher (part 1).** At the end of `build_car`, csp_oracle now does what CSP's car-load
finisher (+0xf35b50) does for physics (`finish_car` in `tools/csp_oracle/src/main.rs`): the car's
state slot (`dwrite+0x28213d8[guid]`) gets the car and its list index, the loading context's record
(`context+0xe0`) is filled (+0x318 car, +0x320 avatar, +0x328/+0x330 avatar parts, CSP's own set-up
+0x7ef3a0, +0x6ec stamp) and pushed onto the per-car record list `dwrite+0x28213f0` the air hook
reads. The session objects it wakes, each CSP's own where CSP has a constructor:

| Object | Built from | Why |
|---|---|---|
| per-car tyre-trail array `dwrite+0x28177c0` (1376 B a car) | CSP's constructor +0xb448a0, once for all the cars before they load | the dirt hook (+0x6a65e0 -> +0x8cc4c0) reads it; real CSP sizes it from the car list at session start (+0x676560), which the oracle never runs (rebuilt per car, three RSS 3 faulted in the dirt code at +0xb44335) |
| RaceEngineer, avatar+0xf80 | stand-in: zeroed 0x100, +8 = Car | the air hook's ground height (+0x1150ae0) reads only +8 |
| Sim's car vector, Sim+0x208..0x218 | stand-in: the avatars by guid | acs `Sim::getCar` from the record step |
| SetupInformation `dwrite+0x2815000` | stand-in: zeroed 0x180, +0x178 = Sim | the record step's debug readout (+0x692530) reads only its Sim |

Checked how: no real-game dump (reading a running game is not the oracle's means); instead the
record run's values against the port's on the same tape. RSS 3's step-0 air is now CSP's law,
1.1127756, the port's (and real CSP's, C5j); the row's air pin is gone from
`tools/proofs/expected_skips.txt`.

The record is opt-in: `CSP_ORACLE_RECORD=1` (the four rows in `csp.sh`). Without it the finisher
still runs but lists no record, so the oracle's CSP runs every car as one without (Vanilla air), as
before C5k. Why: with the record on everywhere, the RSS cars' other csp cases failed: `words` (CSP's
set-up +0x7ef3a0 writes Car+0x3d10 = 2, not on the own-words list), `collision rss 3` and `core rss 1`
(the world step on the port's contacts: 8914 and 10848 values differ, the held car), and `world rss 3`
at workers 0 (a fault in the dirt code at +0xb44335 with three record cars; workers 7 ran). Those wait
until the script part matches.

**The survey (part 2).** New break kind `R` (rcx = Car): the Car's 16032 bytes as words into
`snap_<n>.txt` in the run folder (pointers as `ptr`), so a `CSP_ORACLE_RECORD=1` run and one
without can be diffed hook by hook (`re/scratch/taskC5k/rowt.sh`, `REC=1`). Step 0, RSS 3 at Spa:

| Hook | Reached | Differs (record vs no record) | Ported |
|---|---|---|---|
| +0x58afc0 car step wrapper | yes | no | - |
| +0x591910 pollControls | yes | yes: handBrake (+0x150) 1.0, drivetrain +0x250 flag 1, sleepingFrames (+0x3d94) 3 | no |
| +0x588850 air | yes | no (CSP's air, the port's value) | (C5j) |
| +0x58b790 stepComponents | yes | 108 more Car words after it (the held car) | no |

The pollControls difference is CSP's car script runner +0x84c110 (record+0x258/+0x250 objects):
RSS 3's `data/script.lua` (Race SIM Studio's throttle and clutch maps, `Clutch_map.2Dlut` /
`throttle_map.2Dlut`, a launch-control rpm limit). While CSP's frame count `dwrite+0x2820e90` is
below 10 the runner holds the car (pedals 0, handbrake 1, sleeping 3, drivetrain +0x250 = 1,
+0x318 = 0); after that it runs the script every step. The oracle draws no frames, so the count stays
0 and the oracle's CSP holds RSS 3 at every step; real CSP is past 10 frames before the session and
runs the script. So the oracle's record run is not yet real CSP. The row is pinned on its new first
difference (`world_matrix[3]`, step 0) with that reason.

**Plan change.** Part 2's "port what differs" is now a Lua car-script question, not dirt/grip:
the port would need CSP's script runner and the `ac.*` car API the script uses (or LuaJIT itself).
Next: (1) give the oracle a frame count past 10 (one write; check the other ~30 readers of
`dwrite+0x2820e90` are not physics) and see the script run in process; (2) then decide with Super
how the port runs car scripts. The dirt/grip hooks come after, once the script part matches.

The held car never calls the collision callback, so its run prints no callback line; `csp.sh`
now reads a run that drove with no line as 0 calls, none differing.

**Not done:** part 3 (which installed cars get a record: needs where CSP sets `context+0xe0`);
the dirt/grip survey past the script; the record on by default (the four cases above).

### Session 2

**Part 1: the frame count.** New watch `CSP_ORACLE_WATCH=<rva>` (a hardware read/write watch on the
8 bytes at `dwrite+rva`, on the main thread and the drive's physics thread; each instruction that
touches them is logged once as a `watch` line in `breaks.txt`). On `dwrite+0x2820e90`, RSS 3 at
Spa: the only writer is CSP's frame update +0x1223740 (`inc`, frames 1..10 also call the Lua
states update +0x10ad540, at 10 a one-shot job queue `dwrite+0x2805a20`), which the oracle never
calls; the readers at set-up are `cmp` tests (+0x5cc878, +0x124f232, +0xfaab5e, +0x921f39,
+0x577bd4, +0xb24e0e, +0xb2494a) and the one in the drive is the script runner +0x84c165. No
physics reader. Setting the count to 11 before the drive (tried, removed) makes the runner take the
script path, which faults at step 0 (+0x10b23e7, reading address 0x14): the script's sim state
(+0x10b23c0 from +0x10b2730) reads the game window object `dwrite+0x2820640`, which the oracle has
not got. So the script needs the Lua host's state, not one write: the RSS 3 row stays pinned at
step 0, now with the reason "Lua car script: needs the Lua host (phase 2)".

**Part 2: a record without a car script.** The ten BDC street cars have a record and no script;
`bdc_streetspec_s14_v4` at Spa (`rowt.sh`, `coret.sh`, 600 and 20 steps). Without the record the
oracle and the port agree hook by hook (core: 40 world steps, 0 differ); with it the car differs
from step 0 (core: 326 world steps differ from world step 3). Survey, record on vs off:

| hook | reached | differs | ported |
|---|---|---|---|
| finisher +0xf35b50 | yes | Car+0x3db4 only (the record flag) | yes (C5k s1) |
| stepComponents +0x58b790 | yes | air density Car+0xae8 (1.1856 vs 1.1128), then the tyre step | air yes |
| tyre step +0x6a0570 (x4, "Car #1/Tyre/Raycasts", "Ray processing", "Post RC") | yes | CSP's own tyre rays replace acs.exe's (no 92b970 ray from acs+0x283a9a); forces/torques from +0x118a580 (`add_force_at_local_pos` 4x, `add_torque`), +0x5bdfa0, +0x6a43b9, +0x6afebb | no |
| record step +0x5897d0 | yes | `body_add_force` +0x5898cd, +0x5899c9 | no |

So the record switches CSP's extended tyre contact on for every extended car; the port has only
the no-record branch. Porting it is the tyre step's record branch (2,934 decompiled lines) and its
force callers: 2-4 sessions, not this one. New row `bdc_streetspec_s14_v4 lap 4000` pinned at its
first difference (step 0 `world_matrix[3]`, -0.98704976 vs -0.98704994): "CSP extended tyre
contact, not ported".

**Part 3: installed cars.** 210 cars. The record is set exactly for car.ini `VERSION=extended-N`
(`extendedV2-N` too): 15 of 15 loaded extended cars set it, 114 of 114 others do not (81 more have
no extracted `cardata/` and are judged by their car.ini). 19 cars have a record: the ten
`bdc_streetspec_*_v4`, `rss_formula_2010`, `rss_formula_hybrid_2026`, `rss_formula_rss_3_v6_2026`,
`vrc_formula_alpha_2026_csp`, `vrc_formula_lithium_2023_csp`, `pxw_sl_v4`, `urd_darche_992_23`,
`vrc_formula_alpha_2025_csp`, `vrc_formula_beta_2024_csp`. 9 of them carry a car script (`.lua` in
`data`): all but the BDC cars. Readable: RSS 3, `rss_formula_2010`, `pxw_sl_v4`,
`vrc_formula_lithium_2023_csp`, `vrc_formula_alpha_2026_csp`; `rss_formula_hybrid_2026` is
obfuscated; `urd_darche_992_23` and the alpha 2025 / beta 2024 CSP scripts are encrypted for CSP
(never decrypted).

**Part 4: the record by default.** `csp.sh`'s `oracle` sets `CSP_ORACLE_RECORD=1` for every run but
RSS 3's (a run may still set it, the RSS 3 row does; `CSP_ORACLE_RECORD=0` is off). The session 1
failures: `words` (CSP's record set-up +0x7ef3a0 writes 2 at Car+0x3d10): +0x3d10 is on
`csp_words.py`'s list of CSP's own words; all 18 `words` cases IDENTICAL (13 extended cars with the record).
`collision rss 3` and `core rss 1` (the held car) and `world rss 3` (dirt fault +0xb44335 with
workers 0) are RSS 3's: its record holds the car on its Lua script until the Lua host exists, so
RSS 3's cases keep running it without the record. The F2004 cases are unchanged (no record).

**Part 5: phase 2 sizing.** The readable scripts call about 35 `ac.*` functions: RSS 3's
(`ac.getSim`, `ac.accessCarPhysics`, `ac.overrideCarState`, `ac.setEngineRPMLimit`,
`ac.getScriptSetupValue`, `ac.DataLUT21.carData`, `ac.ControlButton`, `ac.setMessage`, `car.*`
fields, `script.update`), `rss_formula_2010`'s (`ac.setEngineRPM`, `ac.setEngineStalling`,
`ac.StructItem`/`ac.connect` shared memory, `ac.DataLUT11`, session/flag enums), `pxw_sl_v4`'s
(`ac.addForce`, `ac.decodeBase64`, `ac.getServerIP`, `os.queueEvent`, `bit.*`; an online check),
lithium's (`ac.setTurboUserWastegate`, `sim.*` session flags). CSP's LuaJIT is "LuaJIT
2.1.1791809196" (rolling 2.1, JIT on with "fold cse dce fwd dse narrow loop abc sink fuse", FFI
used); the car physics API is `extension/internal/lua-sdk/ac_car_cphys/lib.lua` (473 `ac.`
functions, stubs; bodies in CSP's `lua.zip`). Estimate: LuaJIT host, loader and CSP's update
cadence 1-2 sessions; the car state / `accessCarPhysics` structs 2; the ~35 calls 2-3; the oracle
running CSP's real script path (its sim state, the window object) 1-2: about 7-10 sessions. It
needs LuaJIT as a dependency (Super's decision). Obfuscated or encrypted scripts stay out of reach.

**Resume here (C5k):** see the table at the top.

## C5l: CSP's extended tyre contact

Task C5l: port the record's tyre path (BDC S14, the `bdc_streetspec_s14_v4 lap` pin). Session 1
did part 1 (the survey) and stopped there: the path is far bigger than the task's 2-4 sessions.

**Method.** As C5j, in process: every function reachable from the tyre step +0x6a0570 and the
record step +0x5897d0 (static callee closure, re/scratch/taskC5l) is a plain break, BDC S14 on
Spa, 3 steps, record off (`CSP_ORACLE_RECORD=0`) and on; the step-1 sets are compared. Two oracle
traps found on the way: the vectored handler was installed after the int3s were armed (CSP's own
threads could hit one first: crash 0x80000003; now installed first, `arm_breaks` in
`tools/csp_oracle/src/main.rs`), and a break on `__security_check_cookie` +0x181a620 kills the
process (never break it).

**Result.** Record off: 22 functions per step (the C5j stock-car set: acs's Tyre::step runs, CSP's
hooks +0x6a70c0 / +0x6a8410 forward to acs). Record on: 60. `car.ini [HEADER] VERSION=extended-2`
makes +0xf2f660 return the car's extension; the tyre step then reads its "extended physics" object
(extension+0x210, made at load by +0x8bc070 from extra keys in the normal `tyres.ini` compound
sections and `suspensions.ini` FRONT/REAR; see the key survey below) and runs its own
branch (0x56d8 bytes of the step). All ten `bdc_streetspec_*_v4` cars take the same path (same 59-60
functions, same per-ray counts; only generic helpers' counts differ). The 9 extended cars with a car
script were not surveyed (their record holds the car on the script: phase 2).

The record path in call order (step 1, counts for 4 wheels; "new" = not run without the record):

| # | function | rva | size | what | reached | estimate |
|---|---|---|---|---|---|---|
| 1 | load: extended physics object | +0x8bc070 | 0x4dcc | reads `tyres.ini`/`suspensions.ini` extension keys (grid size +0x74c.., LUTs, smoothing) | once at load (only caller +0x7ebe60) | 1-2 sessions (with 2) |
| 2 | stiffness / LUT block | +0x8c8ff0, +0x8c9150, +0x14a2120, +0x14a3780, +0x72d200 | 0x160, 0x6d, 0xc2, 0x61, 0x12d | per-step radial stiffness Tyre+0x14 (data.k) and Tyre+0x250/+0x560/+0x7c from LUTs (front if wheel<2), smoothed; +0x72d200 runs 66× (**ported in Resume 7**: `csp::tyre_rate`, kind `T` equal every step) | every wheel, every step (new) | (with 1) |
| 3 | hub frame, field resets | tyre step +0x6a0cd7..+0x6a1438 (+0x8ccf90 inline) | | reset timer, speed scale on four fields, hub matrix via the hub's vtable +8, zeroes Tyre+0x334.., guard on an infinite wheel speed, ray grid size (**ported in Resume 8**: `csp::tyre_frame`, kind `F` equal every step) | every wheel | 0.5 |
| 4 | ray grid | +0x6ab050, +0x6aca80, +0x6abef0 | 0x8f, 0x168, 0x1ce | (2·n+1)·(2·m+1) rays per wheel, rotated by a step angle (vec3×mat3 800×, mat3×mat3 796×); **done in Resume 8** (`csp::tyre_grid`, kind `Y`) | every wheel (new) | 1 |
| 5 | raycasts ("Car #1/Tyre/Raycasts", "Post RC") | +0x6a5c50 → +0x91aac0 → +0x922c00 → +0x18d41e0 | 0x96b, 0x26, 0x2106, 0x74 | batched ray query on CSP's scene; +0x18d41e0 per ray (88×), sibling of C5h's +0x18d4260 | 7 batches per step (new) | 2 (**ported in Resumes 10-11**: `Scene::tyre_rays`, `csp::tyre_cast`, kinds `B`/`C`) |
| 6 | surface / ray processing | +0x6aabf0, +0x6aad30, +0x922390, +0x9229f0 | | surface lookup per hit (twice as many calls as without the record); **Resume 11**: +0x6aabf0/+0x6aad30 are the friction D by load (with row 8), +0x922390/+0x9229f0 scene plumbing (done with 5) | every wheel | (with 5) |
| 7 | addGroundContact, CSP's own body | +0x6a7190 (+0x8cdb60, +0x8cd9f0, +0x8cae80) | 0x11f0 | contact point/normal from the ray grid; **done in Resume 13** (`csp::tyre_contact`; +0x8cae80 is not its callee) | every wheel (new; without the record +0x6a70c0 forwards to acs) | 1-2 |
| 8 | addTyreForcesV10, CSP's own body | +0x6a84a0 (+0x68fd60) | 0x2738 (0x20e) | tyre forces | every wheel (new) | 2-3 |
| 9 | forces on the body | +0x118a580 (+0x118b250 → +0x494720) | | add force at local position ×4, torque | every wheel | (ported: C5g) |
| 10 | tail | +0x8c9760 → +0x8c97a0 → +0x83f5a0, +0x6adcc0 (from acs+0x284ef5), +0xb102a0, +0xf32f00 | 0x31, 0x10c, 0x91, 0x11e, 0x166, 0x81 | post-step state, called back from acs's tyre code | every wheel (new) | 1 |
| 11 | record step | +0x5897d0 (from +0x58b5f9) → +0x588cd0 → +0x142b2a0 → +0x15d0810; +0x692530 ×8, +0x763070, +0x576770/+0x5767e0 | 0x1015, 0xafc, 0x130, 0x1b5 | body forces (body_add_force at +0x5898cd, +0x5899c9), readouts | once per step (new) | 1-2 |

Rays (row 5): the same Embree scene as C5h's tyre rays as far as the callee tells (+0x18d41e0 next to
C5h's +0x18d4260); the batch query +0x922c00 is new code; whether it needs a new ray kind is not
settled.

**Estimate.** About 10-14 sessions for the whole path (rows 1-11), against 2-4 in the task. The
first proven piece would be rows 1-2 (the load object and the per-step stiffness), 1-2 sessions.

**Row 1 key survey (Resume 1, session 1).** Row 1 is two loaders, not one. +0x8bc070 (0x4dcc)
makes the 0x22a8-byte object (defaults from +0x8bafe0) and reads about 30 keys itself (16 section
lookups; float, int, bool and double getters; 13 LUT/vector blocks), for example +0x7ac (a REAR key,
default +inf), +0x234 (default 0.25), +0x230 (default 0, clamped to [0, 1]), +0x738 (default 0.75),
+0x74c (int, default -1: 3 or 0 by a global), +0x750 (int, default 6), +0x754 (60.0), +0x758 (1.3).
It then calls +0x8c0e40 (0x773c, 5696 instructions, 163 float getters, about 200 key-name decoders)
once per compound, FRONT and REAR, into 1528-byte entries (count at +0x240). csp_oracle break kind
`K` logs the MSVC string in rdx; on the section lookup +0x2c5af0 and the key lookup +0x2c5f20 with
`CSP_ORACLE_BREAK_SETUP=1` it gives every name in read order. BDC S14, load: 1170 key lookups, 137
keys (21 of them `_CURVE`/`_MAP` LUTs) over sections FRONT, FRONT_1-3, REAR, REAR_1-3 and HEADER. The keys
sit in the normal compound sections. Examples: `GRIP_MULT`, `FLEX_GAIN`, `LOAD_SENS_MULT_X/Y`,
`RELAXATION_LENGTH*`, `DROPOFF_FACTOR_*`, `COMBINED_FACTOR_*`, `HYST_*`, `RADIUS_ANGULAR_K*`,
`SLIP_CS_FACTOR_0..3`, `SIDEWALL_*`, `PRESSURE_*`, `SLIP_CURVE_X/Y_MAP`, `CAMBER_LOAD_*`,
`FRICTION_LIMIT_LOAD(_CURVE)`, `CX_MULT(_CURVE)`, `RATE_TEMP(_CURVE)`, `FREQUENCY_*`. The log does
not show which keys are present (BDC's data is in data.acd). Every installed car ships data.acd only
(no unpacked data/ folder), so naming a car with its own values for these keys needs an acd read.

**Re-estimate (rule 32).** Row 1 = top loader (0.5 session) + per-compound loader (137 keys × up to
8 sections, 21 LUTs, derived values: 1.5-2) + object-dump proof tooling (0x22a8 object + 1528-byte
entries: 0.5) = 2.5-3 sessions; row 2 adds 0.5. Rows 1-2 are about 3-3.5 sessions (task: 1-2), and
the whole path is about 12-16 (task: 10-14). Session 1 stopped before a port. Disk was also under
18 GB (17,379 MB free) after `archive_kept.sh --move` failed (ssh to the archive PC timed out).

**Resume 2, session 1 (no port yet).**
- **Which keys each car sets.** `acd_check --keys <list>` reads tyres.ini, suspensions.ini and
  car.ini from data.acd in memory and prints key names and counts only. It ran over the 19 extended
  cars. All ten BDC cars set the same 27 listed keys, and every one of them is a Vanilla key (NAME,
  RADIUS, RATE, PRESSURE_IDEAL, FLEX_GAIN, CX_MULT, ...). So **every CSP extension key is at its
  default on BDC**, and an object proof on BDC alone only proves the defaults.
  - Script cars set more keys: pxw_sl_v4 38; the RSS cars and VRC lithium 48; VRC beta 2024 78,
    alpha 2025 84, alpha 2026 88. Together they set 88 of the 137 keys.
  - RSS and VRC also have the sections `_EXTENSION`, `ADDITIONAL1` and `THERMAL_MODEL` that BDC
    lacks, plus compound keys missing from BDC's logged list (`COMBINED_FACTOR`, `DX_CURVE`,
    `DY_CURVE`, `DCAMBER_LUT(_SMOOTH)`, `CAMBER_SPRING_MULT`). These are the "+30": BDC never reads
    them, because a missing section skips its key lookups.
  - urd_darche_992_23's tyres.ini is encrypted, so it was not read.
  - **Second proof car: `vrc_formula_alpha_2026_csp`.**
- **Curves.** CSP's LUT getter is +0x158b330. A value starting with `(` is an inline LUT; anything
  else is a file found by +0x1587610 and parsed by +0x14a1b30. These are CSP's own LUT functions,
  not acs's `Curve`, and they are already ported in `csp::lua_natives` (`parse_lut`, `lut_value`,
  the .lut parse). Row 1 reuses them; only the file locate +0x1587610 is new.
- **Dump.** `CSP_ORACLE_EXT=<file>` (csp_oracle) writes the 0x22a8 object, then the 0x5f8-byte
  compound entries. BDC S14 has 4 entries; VRC alpha 2026 has 7.
- **New scope.** BDC's tyres.ini has 3 compounds, but CSP holds 4 entries. Before +0x8bc070 reads
  any key, CSP's tyres.ini open (+0x1507a10) runs extra-tyre generation (+0x90c6c0, +0x914710,
  `_VIRTUAL_ORIGIN` sections, off with `[_EXTENSION] GENERATE_EXTRA_TYRES=0`). `tyres_as_read` in
  lua_natives already refuses it. It must be ported before the entry count can match, so it becomes
  part of row 1.
- **Map so far (+0x8bc070).** RIM_RATE front and rear (default +inf) go to +0x7ac. RADIUS ×4 builds
  +0x460 and +0x470. 13 vector blocks (+0x158, +0x4a0, ...), the per-wheel vectors at +0x168/+0x1c8
  and +0x7d8/+0x7f0, and bools +0x228..+0x22d all come from `_EXTENSION`. +0x234 = 0.25, from the
  same section. The key strings are XOR-obfuscated in the decompile, so their names have to come
  from kind `K` on a car that has `_EXTENSION`.
- **Open.** The kind `K` survey on VRC alpha 2026 crashes. With BRK `0x2c5af0K,0x2c5f20K` or
  `0x2c5f20K` it hits an access violation in `Tyre::reset` under `Car::forcePosition`, after load;
  without breaks the car loads. It looks like stack exhaustion in the break handler (the faulting
  address sits just past rbx). BDC works.

**Re-estimate.** Extra-tyre generation adds about 1-1.5 sessions to row 1. Rows 1-2 are now about
4-5 sessions, and the whole path about 13-17 sessions.

### C5l Resume 3: the first loader ported

- **Key names.** Decoded statically from the decompile: CSP's XOR decode applied to its own
  constants (scratch script, not in git, rule 5). The VRC kind `K` crash was not needed, so it is
  still open.
- **Port.** `csp::tyre_ext::Extended::load(tyres, suspensions, no_cp_flex, promoted)` is +0x8bc070.
  `csp_bytes()` lays out the 0x22a8 object with +0x8bafe0's defaults and the loader's stores. The
  inputs: tyres/suspensions as CSP's INIpp reads them (Lua on); the car extension's +0xb0 (it
  turns `USE_CP_FLEX` off); and the global +0x2812b96, set by +0x8bbf40, which makes a missing or
  negative `LATERAL_RAYS` 3 and sets +0x7aa. The keys and their offsets are in the module's field docs.
- **Proof.** csp_oracle's `CSP_ORACLE_EXT` run also compares the port with CSP's object (`tyre_ext:`
  line, counts and offsets only). **BDC S14 and VRC alpha 2026: 7927 of 7927 compared bytes equal**,
  and vector lengths are equal (+0x168/+0x1c8 4×60 B, +0x7d8/+0x7f0 48 B).
  - Masked: heap pointers and vectors, and the padding byte +0x7ab.
  - Also masked: +0x24c, +0x75c and +0x203c. CSP never writes these, so they hold heap garbage.
    A hardware watch armed when +0x8bc070 returns saw no write up to the dump, and the bytes change
    from run to run.
  - **Not yet (52 B):** the entry count +0x240 and two vectors at +0x2050/+0x2068 (36 B per compound
    entry: BDC 4, VRC 7). The compound stage (+0x8c0e40) writes them after the extra-tyre generation.
- **Extra-tyre generation, ported (Resume 4, `csp::tyre_gen`).** The oracle's `CSP_ORACLE_EXT` run
  loads tyres.ini through CSP (+0x1507a10 on extension+0x28), flattens it (+0x149ceb0) and prints
  `tyre_gen: ... equal` against the port; both texts land beside the dump (`.csp.ini`, `.port.ini`).
  Equal on BDC S14 (516 lines, 22 sections: FRONT_3/REAR_3 "Rain" from Soft, THERMAL_*_3, empty
  THERMAL2_*_2/3) and VRC alpha 2026 (1672 lines; it has its own rain tyres, so only the post passes).
  Decoded beyond the map: the source score (+0x90dfd0: "soft"/"ss" 3, plus "super" 4, slick 2,
  semislick 1; ties go to the later compound), the 17 `drm_*` cars that get rain tyres anyway
  (+0x90e690), the rain transform (NAME Rain, SHORT_NAME WET, TYPE_HINT RAIN, TREAD 0.007/0.35/3,
  GRIP_MULT x0.96 or 0.96, FRICTION_LIMIT_ANGLE x1.2, RELAXATION_LENGTH x1.5, `_VIRTUAL_ORIGIN`=source),
  the thermal one (FRICTION_K x1.6, ROLLING_K x1.15), TREAD_* per type (+0x911d50), the `_SFX_*`
  sizes (+0x913490, one constant is 0x3f3851eb, not 0.72f) and the ice keys (+0x913fa0).
  Not ported: ice (+0x915d00/+0x916600, not reached), `_SFX_THREAD_LUT` (+0x915250, rally/gravel only).
  The map as found:
  - Unless the tyres object's +72/+73 bytes are set, it runs +0x90c6c0 first. That removes every
    section with a `_VIRTUAL_ORIGIN` key and, if it removed any, saves the file back
    (a "Damaged" note).
  - Then it needs +0x90d9f0 (the extended-car test) and `[_EXTENSION] GENERATE_EXTRA_TYRES`
    (missing, or true).
  - It counts the FRONT compounds (+0x181589da0) and lists the names (+0x90ff30(front, i)). If any
    compound has `_VIRTUAL_ORIGIN`, it only runs the post passes.
  - Rain (+0x9153f0) picks a source and target index (+0x90dfd0; target = count + 1 when new). For
    each axle it copies three section kinds from source to target:
    - +0x90ff30 names, through the rain transform +0x90ea70 (4.3 KB);
    - +0x910180 names, through +0x90fb30;
    - +0x9103d0 names, copied as they are.
  - Ice (+0x915d00, +0x916600) runs only when byte +0x2812945 is set, or when
    `!*(+0x2821078+22) && byte +0x26b9958`.
  - Post passes run on every listed section: +0x911b00, then +0x911d50 (4.9 KB), +0x913490, +0x913fa0.
  - In all, about 31 KB of code, as big as +0x8c0e40. The proof will be CSP's own flattened
    tyres.ini after the generation (inipp_flat, C6a-2c) against the port's sections.
  - `config.rs::has_rain_tyres` already ports the decision.

**Re-estimate.** The generation is about 1-1.5 sessions, and +0x8c0e40 about 1.5-2. Rows 1-2 are
about 3-4 sessions; the path is about 12-16.

### C5l Resume 5: the compound loader

- `csp::tyre_compound::load(tyres, header_version, legal, file)` ports +0x8c0e40 for every
  compound ([FRONT]/[REAR], then [FRONT_n]/[REAR_n] while [FRONT_n] has a NAME). `csp::lut` now holds
  the LUT parser (moved from `lua_natives`). `Extended::load` reads the generated tyres.ini.
- Oracle: `ext_compare` passes CSP's own `PhysicsEngine::isTyreLegal` (pointer dll+0x27f9430, `this`
  = dll+0x2814e40). It takes a **`std::wstring`**: a narrow string makes CSP see "C " and keep every
  compound. `compound_compare` reads CSP's entry vector (object +0x8/+0x10). It masks +0xe8..+0x108
  (thermal pointers) and +0x5f4..+0x5f8 (tail padding, garbage after the vector grows). It compares
  the first 24 B of each 36-B FREQUENCY record; the last 12 are stack leftovers of a dead `std::string`.
- `CSP_ORACLE_ILLEGAL=<SHORT_NAME,...|*>` swaps the isTyreLegal pointer for a stub that refuses
  those names. VRC alpha 2026 with C4,WET refused: 5 entries equal. With all 7 refused: CSP's second
  pass loads all 7, equal.
- Results, in process (`re/scratch/taskC5l/survey.sh`, `r5all.sh`): BDC S14 4 entries 2800/2800
  bytes, 1264 vector bytes; VRC alpha 2026 7 entries 4900/4900, 4340 vector bytes; tyre_ext 7931/7931
  with +0x240. The other nine BDC cars: tyre_gen 516 lines, tyre_ext and tyre_compound the same.
- Not built: the THERMAL_MODEL per-wheel objects (VRC reaches them: [THERMAL_MODEL] VERSION > 0).
  +0x8e6fb0(ctx, entry, wheel, ini, version) allocates 864 B, constructor +0x8e4eb0, keys through
  +0x8ea8c0 (BRAKE_TO_CORE, CONDUCTIVITY, RIM_*, EFFUSIVITY, ...) and +0x8e5e10. About 7400
  instructions, 1-1.5 sessions. 33 of its key names are built by a different stack-string table
  (0x1808e7c73..0x1808e8307), not yet decoded by `decode_keys.py`.
- Not built: the `_MAP` objects (+0x8bbce0 into +0x190, +0x208, +0x218, +0x228, +0x268, +0x278).
- Test cars: `re/csp/fakeac/content` is a link to the real AC content, so a test car must not go there.
  The plan is a second fake root under `ignored/testcars/` with its own content/ (junctions for the
  track and the cars, the test car unpacked with `tools/acd_extract.py --car <dir> --out <dir>`).
  Not built yet.

### C5l Resume 6: thermal objects, `_MAP` objects, test cars, branches

- `csp::tyre_thermal::load(sections, index, wheel, version, file)` ports +0x8e6fb0 (constructor
  +0x8e4eb0, keys +0x8ea8c0): the 864-B object per wheel per compound (THERMAL2_* when [THERMAL_MODEL]
  VERSION <= 3), its LUTs and the optimum-temperature curve +832. With a PERFORMANCE_MAP the factory
  writes OPTIMAL_TEMP_OFFSET into the table's +0x50 offset first, so every point is read at
  x - offset (sub_1814A6100); a 2D value off by exactly the offset is that.
- `csp::lut2d` holds the 2D LUT (moved from `lua_natives`): `config_map` = sub_181587E30 (key, inline
  `(...)` or file; a key without values is a holder with no table), `get2d` = sub_1814A6100.
- `_MAP` objects: `Compound::maps`, the six keys PRESSURE_GAIN, SLIP_CURVE_X, SLIP_CURVE_Y,
  CAMBER_SPRING_MULT, CAMBER_PRESSURE_LOAD_GAIN_LAT, CAMBER_PRESSURE_LOAD_STRETCH_LAT + `_MAP`, front
  and rear slot (+0x8bbce0). The oracle compares the holders and their tables (`holder_compare`).
- Test cars: `python tools/csp_oracle/testcars.py` builds `ignored/testcars/root` (links to fakeac,
  a copy of `cache` since CSP writes AI-line caches there and a run on fakeac at the same time crashed
  `AISpline::loadFast`, and a link to bmw_m3_e30, the race.ini car). Cars: tc_thermal (THERMAL_MODEL
  5, PERFORMANCE_MAP inline/file/missing, `_MAP` inline/file/missing, CAMBER_SPRING_MULT inline and a
  missing LUT file), tc_v3 (header 3, thermal 3), tc_nofk (no FRICTION_K/ROLLING_K), drm_aero (own
  rain compound, on CSP's drm_* list). Run with `--car-data <root>/content/cars/<car>/data` and the
  track under the same root.
- Results, in process, all equal: VRC alpha 2026 7 entries, 28 thermal objects; BDC S14 4 entries;
  tc_thermal 615 lines, 4 entries, 16 thermal, 10 maps; tc_v3 680 lines, 16 thermal; tc_nofk 581
  lines (the generated rain compound has FRICTION_K=0 ROLLING_K=0 in CSP too); drm_aero 449 lines.
- Ice tyres: `tyre_gen::generate(.., ice_gate)` ports +0x915d00 (Ice Street, ICE-S, GRIP_MULT
  x0.96) and +0x916600 (Ice Rally, ICE-R, TYPE_HINT_MODIFIER=RALLY, x0.93), their source +0x9184b0 and
  the thermal +0x9174f0 (inline PERFORMANCE_CURVE, FRICTION_K x1.5). The gate is byte dll+0x2812945
  (the surface loader +0x6edd00 sets it for tracks with ice; no installed track has ice), or
  +0x26b9958 while +0x2821078's +22 is clear. `CSP_ORACLE_ICE=1` sets the byte: equal on BDC S14
  (784 lines, 6 entries), VRC alpha 2026 (2172 lines, 9 entries, 36 thermal), tc_thermal (931 lines,
  24 thermal, 10 maps) and tc_v3 (996 lines). It also fixed `_SFX_ICE_FORCE_MULT_K`'s width factor
  (0.64516133, one ulp off before). The port logs once when it makes ice tyres.
- Unproven, with a log line: "no ice tyres, the car has an IR gravel compound". Any gravel compound
  makes +0x911b00 run the surfaces_fx.ini loader +0x439f90, which crashes in csp_oracle (its listeners
  at dll+0x28213d8 need the game's car context); that loader is not ported (surface effects).
- Not ported: USE_MASTER_CURVE (+0x8e5e10's fit), DEBUG graphs (+0x8e5200), a PERFORMANCE_MAP holder
  without values (all three done in Resume 7).
- VRC alpha 2026's one-step drive after the compare still crashes in `Car::resetSuspensionDamageLevel`
  (as since Resume 4); the compare lines come first (cause found in Resume 7).

### C5l Resume 7: master curve, empty PERFORMANCE_MAP, DEBUG, the VRC crash

- USE_MASTER_CURVE: the factory calls +0x8e5e10 before GLASS_TRANSITION is read. It fills +728/+752
  with an 8-point Gauss-Legendre quadrature (+0x8ee150: frequencies expf(t), weights
  expf(t*(2-2*0.8))*h*w over log(2pi/0.0005)..log(2pi/2e-5), normalised, 0.125 each if the sum is not
  > 0), samples 1024 temperatures from -15 to 15 (the WLF-style shift factors MASTER_CURVE_K_A/K_B/
  EXP/M_A/M_B around MASTER_CURVE_P, times MASTER_CURVE_GAIN unless USE_PRACTICAL_TEMP), fits 256
  points on a log10 frequency grid by least squares with a second-difference penalty
  (lambda = trace/256 * 1e-4, 2e-4, 4e-4) and solves with +0x8e5720 (Cholesky in double, dot products
  in four lanes summed `(s + (l2 + l0)) + (l3 + l1)`, false if a pivot <= 1e-18), into LUT +328.
  Then +832 holds, for p = 0.1 to 30 step 0.2 (f32 sums), the temperature -100..500 (step 1, last
  `>=` wins) with the best sub_1808E6CD0 performance. The master path skips PERFORMANCE_MAP's
  optimum, PERFORMANCE_CURVE and the table's +0x50 offset (goto past them); a map holder is still
  read. `csp::tyre_thermal::{quadrature, master_fit, cholesky, master_perf}`; sub_181E2F5D0 is
  msvcr120 log10f (proven by the equal fit).
- PERFORMANCE_MAP without values (a key with `()` or an empty file): the holder exists with no
  table, and +832 gets 50 points (0, 0) (the map loop evaluates nothing). `Thermal::map` is now
  `Option<Option<Table>>`.
- DEBUG: the only physics effect is the flag +0x1b0; +0x8e5200 registers 33 graph names in a hash
  map at +352 for CSP's debug drawing. Not ported, listed in docs/platform_differences.md; the oracle
  masks +360..+376 and +400..+424 when the flag is set.
- Test car tc_master (`testcars.py`): master curve front (with an inline map and OPTIMAL_TEMP_OFFSET)
  and rear (USE_PRACTICAL_TEMP=0, gain 1.2, K_A override, GLASS_TRANSITION -20), DEBUG=1, compound 1
  with an empty `.2Dlut` file and `PERFORMANCE_MAP=()`. In process: 4 entries, 2416 of 2416 bytes,
  41680 vector bytes, 16 thermal objects, differ none. tc_thermal unchanged (differ none).
- VRC crash, oracle set-up: CSP's hook on `Car::resetSuspensionDamageLevel` (dll+0x88b500, from
  `Car::forcePosition`) does `or [list[Car+0x3e9c] + 0x6d1], r8b` with the per-car record list
  qword dll+0x28213f0, unchecked. csp_oracle pushes record 0 unless CSP_ORACLE_RECORD is set (the
  game always has a record for an extended car), so the write hits 0x6d1. With `REC=1` VRC drives
  3 steps and its compare stays equal (7 entries, 4228 bytes, 918148 vector bytes, 28 thermal).
  csp.sh already sets the record for its runs; C5l survey runs of VRC need `REC=1`.
- IR gravel ice branch: stays `unproven:` until Task C5m (surfaces_fx.ini loader +0x439f90 and
  CSP's surface effects, gravel and ice, with the listeners at dll+0x28213d8) is ported.

### C5l Resume 7: row 2, the per-step radial rate

- The block: tyre step +0x6a0570 from +0x6a0893 to +0x6a0cd7 (Tyre in r15, car extension in r12,
  dt at rsp+0x60), run only with the car's record (CSP_ORACLE_RECORD / `REC=1`). Compound entry =
  object+0x20 (+0x69dde0 picks it; +0x8c9260 on a compound change resets record state, row 10).
- Falloffs (+0x8c8ff0): FALLOFF_LEVEL / FALLOFF_SPEED LUTs (entry +0x80/+0xb0, rear +0x18) at
  Tyre+0x4e8 (thermal VERSION >= 1) or (T+0x45c + T+0x4e8) * 0.5 (VERSION 0), written to
  T+0x250/+0x684 and T+0x560/+0x688. T+0x7c (+0x8c9150): the +0x50 LUT at T+0x45c, mixed with the
  wheel's THERMAL_MODEL object when there is one: (1 - th+0xd0) * T+0x45c + th+0xd0 * th+0x28.
- Rate: base = (T+0x348 - T+0x344) * T+0x94; CAMBER_SPRING_MULT LUT at camber * 57.2958 (0x42652ee6);
  SPRING_ANGULAR_K terms (+0x4e8, +0x4e0 by |T+0x2fc|); CAMBER_SPRING_MULT_MAP (slot +0x228: null 1.0,
  a holder without values 0.0, else get2d at (|camber| * 0x42652ee0, object+0x5a0)); RATE LUT
  (+0x438); in series with RIM_RATE (object+0x7ac); smoothed over RELAXATION_LENGTH_VERT (+0x110)
  at max(|v|, 5) into T+0x14 with state object+0x640/+0x650.
- +0x72d200 is CSP's car debug app (apps::app_car_debug_data) and writes no physics: not ported.
- Proof, csp_oracle break kind `T` (`CSP_ORACLE_BREAK=6a0893T,6a0cd7T`, tools/csp_oracle/src/rate.rs):
  BDC S14 600 steps 2400 wheel steps, VRC alpha 2026 600 steps 2400, tc_thermal (table camber map),
  tc_master (now also `CAMBER_SPRING_MULT_MAP=()` rear) and tc_v3 300 steps 1200 each: 0 differ.
  Branches: thermal version 0 (BDC) and >= 1 (VRC), thermal object none/some, camber map null /
  without values / table.

### C5l Resume 8: the record by default, and no silent "nothing checked"

- csp_oracle now keeps the car's CSP record as the game does; `CSP_ORACLE_RECORD=0` switches it
  off (csp.sh still does for RSS 3). Survey runs no longer need `REC=1`.
- A C5l compare armed with nothing compared fails: its line says `FAILED, armed and never ran` and
  the oracle stops with code 3 (`never_ran(kind)` in tools/csp_oracle/src/main.rs). Proven on
  BDC S14 600 steps, kind `T`: default run 2400 wheel steps 0 differ, exit 0; `REC=0` run FAILED,
  exit 3. A run without `CSP_ORACLE_EXT` (no loader port to compare with) fails the same way.

### C5l Resume 8: row 3, the block after the radial rate (`csp::tyre_frame`)

- Where: the tyre step +0x6a0570 from +0x6a0cd7 (row 2's end) to +0x6a1438 (the ray grid's first
  test, `cmp [r15+0x5a8], rdx`). The survey's +0x8ccf90 is a leaf this block calls (no .pdata
  entry), not the block; it is inline in the port. Registers: Tyre r15, extension r12 (reused
  from +0x6a1001; the step keeps it at rbp-0x60), dt rsp+0x60, r13 the original hub when the
  hub is swapped (t+0x5a4 & 4), else 0.
- What, in order: the count-down e+0xc4 (else t+0x378 := 0 unless e+0xbc > limit[w] and
  (f32)t+0x350 < e+0xc0 and e+0xc8 > level[w]); t+0x6c := t+0x678; +0x8ccf90 when [o]+0xb6:
  t+0x67c, +0x680 scaled by 1 - 0.12·clamp(t+0x54·833.33), and when o+0x238 < 1 t+0x20 and
  t+0x448 by a second clamp (0.7..1); `if e+0xb4: +0x2bae90` is a bare `ret`; zeroes Tyre
  +0x2e8, +0x300 (8), +0x308, +0x310, +0x32c, +0x334, +0x410 (8); hub matrix (vtable +8) copied to
  t+0x3a8 with its fourth row's xyz zeroed and kept at t+0x5f8; an infinite t+0x2fc logs "Should
  Not Reach: Wheel Angular Velocity Infinite" and is zeroed; the nudge (t+0x30c 0, hub not
  swapped, car+0x3d10 == 1) hands hub row 0 × (t0+t1+t2) to the hub's vtable +0x20; grid size
  n = o+0x74c, m = o+0x750, m doubled below 10 m/s when o+0x754/(m+1) > 2 and not o+0x7a8, both 0
  for wheels 1-3 when [e+0x308]+8; the load o+0x2220 (+ [e+0x310]+0x4a8 and its direction
  +0x518, turned by +0x69ef00) and o+0x2230, both zeroed, o+0x2240 their sum; mode 2 when
  TYRE_SHIFT_SURFACE_PROPERLY (global +0x2803214) else 0. The mode-1 call (+0x69f060, +0xf4ccb0) is
  dead code: the mode is never 1.
- Proof, kind `F` (`CSP_ORACLE_BREAK=6a0cdaF,6a0fbaF,6a1438F`, tools/csp_oracle/src/frame.rs; it
  starts 3 bytes in, +0x6a0cd7 is row 2's end break): every Tyre field, object field and step
  local above bit for bit, plus the nudge's vector. 600 steps: BDC S14 2400 wheel steps 0 differ,
  VRC alpha 2026 2400 / 0 (VRC opens o+0x238 ≥ 1, BDC the second clamp). No car opened the reset,
  the guard, the nudge, wheel off or the e+0x310 load (they hang on extension objects and car
  state, not on car data a test car could set), so `CSP_ORACLE_FRAME_FORCE=100,300,500` forces
  them (infinite t+0x2fc, e+0xc0 -inf, car+0x3d10 = 1, stand-in objects at e+0x308 / e+0x310):
  BDC S14 2400 / 0 with every branch run (reset 12, guard 12, nudge 12, wheel off 9, extra 12).

### C5l Resume 8: row 4, the ray grid (`csp::tyre_grid`)

- Where: the tyre step from +0x6a1438 to the raycast calls +0x6a27f2 (grid) and +0x6a3ad5 (one
  ray), then +0x6abef0 at +0x6a2833. Gates: t+0x5a8 and t+0x620 non-zero (else +0x6a39a0 /
  +0x6a3e3d, not this row); grid when CSP's global +0x28031fc has byte 0 = 0 or byte 3 ≠ 2, and
  n > 0 or m > 0 (row 3's sizes); else one ray from row 3's hub position down the hub's -up, 3 long.
- Grid: centre = hub row 3 + (o+0x6b0[w], 0, o+0x690[w]) × hub 3×3 (+0x6ab050), length
  |t+0x2fc|·t+0x50 + t+0x10, step o+0x754·0.017453294. Ray 0 straight down; then per pass (start 0,
  sign +1; start 1, sign -1) and v in start..=m the down vector is turned about -side by
  (sign·step)·0.5 when m = 1, (v/m)·(sign·step) otherwise (Rodrigues with +0x6aca80, CSP's own
  sincosf +0x1de4670); per side s = ±1 and table row n-k ([[o+0x760]+24·(w/2)], f64 d0 d1 d2): origin
  side·d0·s + dir·d1, direction turned by atanf(s·d2) about dir × side, length the smaller of
  |(d1 + len)/cosf(a)| and the row's distance when d2 ≠ 0. 28-byte entries (origin - dir·L, dir, L).
  o+0x20e0[w] := o+0x20f0[w], o+0x20f0[w] := 0. +0x6abef0 then sizes e+0x3d8 + 16w to the ray count,
  filled with zeroes (count from t+0x424's ray number).
- CSP's sincosf is not MSVCR120's: ported (`tyre_grid::sincosf`, the SSE2 / SSE4.1 sums, both equal);
  `CSP_ORACLE_MATHS=sincosf` checks all 2^32 inputs: every difference is at |x| (+ pi/2 for the cos
  lane) above 10000, CSP's Payne-Hanek path, not ported (`unproven:`, logged once). Grid angles stay
  within a few radians.
- Proof, kind `Y` (`CSP_ORACLE_BREAK=6a1495Y,6a27f2Y,6a3ad5Y,6a2838Y`, tools/csp_oracle/src/grid.rs):
  ray count, every entry bit for bit, the o+0x20e0/+0x20f0 move and the e+0x3d8 list. 600 steps:
  BDC S14 2400 wheel steps 0 differ (175 rays per wheel), VRC alpha 2026 2400 / 0. Forced
  (`CSP_ORACLE_GRID_FORCE=100,300,500` grid off through the global, `CSP_ORACLE_GRID_M=1@200,0@250,1@400`):
  BDC 2400 / 0 with single ray 12, m = 0 4, half step 8, turned rows 2376, both angled sides.

**Resume here (C5l):** rows 1-4 are ported and equal in process (`csp::tyre_ext`/`tyre_compound`/
`tyre_gen`/`tyre_thermal`, `tyre_rate`, `tyre_frame`, `tyre_grid`), and row 5's batch (`rustyac_ode::csp_ray::
Scene::tyre_rays` = +0x91aac0 → +0x922c00 → +0x18d41e0, Resume 10). Next: the rest of row 5, its caller +0x6a5c50
(a lambda: per-wheel hysteresis that lengthens the rays by `*a1[0]` while a ray hit last step, `a1+32`/`a1+40`
surface paths +0x6ab100/+0x6ab370, mode 2 at `*a1[64]` with +0x69f060 per hit; which branches the cars reach is not
surveyed yet). Resume 11 did the clock guard, the `configs` difference and ported +0x6a5c50 (`csp::tyre_cast`,
below); row 6 turned out to be the friction D by load (+0x6aabf0/+0x6aad30). Resume 13 ported CSP's own maths
(`rustyac_math::csp`) and row 7 (`csp::tyre_contact`, +0x6a7190, equal in process on VRC alpha 2026 and RSS 3 and
every forced branch but the cosmic route). Resume 14 ported the rest of row 6/7's inputs (`csp::tyre_d`:
getDY/getDX +0x6aabf0/+0x6aad30 and getCorrectedD +0x69ee20; `csp::tyre_slip`: +0x8cae80), found BDC S14's step-0
cause (CSP's record tyre step, not the spawn) and added the `row tc_thermal lap` case; it stopped before the wiring
(rule 32, below). Next: port the rest of the record tyre step +0x6a0570 (the block between the cast and
addGroundContact, the airborne branch), then row 8 (+0x6a84a0 with SCTM::solve +0x68fd60, the layered thermal
+0x8eed90), then wire rows 1-8 into the game's step behind `--csp-core` for the BDC S14 and tc_thermal rows.
Sessions left: about 4-7. Resume 15 (stopped early) did the two fixes and surveyed the soft contacts. Resume 16 ran the quick run owed, ported and proved CSP's collider-status hook +0x58dc00 and its slots (`csp::collider`, `Core::set_mesh_soft`), not wired (its inputs come from the glue and the record step), and surveyed the joint maker's car-mesh-on-track path: see "C5l Resume 16" below. Resume 17 ported that joints path (`csp_collide`: the tagged surface, `SMOOTH_COLLISIONS`'s smoothing with the world's state, the soft branch, the callback's d²), 0 differ in process on every tc_thermal contact and every forced branch; the tc_thermal callback pin is gone: see "C5l Resume 17" below. Resume 18 answered the two proof questions (csp.sh does rebuild its oracle; category and d are still compared on every geom CSP has them on), closed the oracle's smoothing-pair shortcut (every car-mesh/track pair, `CSP_ORACLE_SMOOTH`) and found and ported the trimesh collider's body hint (`csp_ttl::Hint`, +0x16bce00 / +0x16bca70; on this install it is on for every car mesh against the track): see "C5l Resume 18" below. Resume 19 ran the owed csp area (75 / 73 identical, the two `refused` cases K2's), mapped the glue into six pieces and ported G4, Post RC (`csp::tyre_post`, +0x6a3f27..+0x6a449b, the height byte +0x6a4468), 0 differ in process on every call of three 4000-step laps and every forced branch: see "C5l Resume 19" below. Resume 20 ported G1, the ray processing (`csp::tyre_proc`, +0x6a27f7..+0x6a3993), 0 differ in process on every call of six 4000-step laps, and found `ENABLE_MESH_COLLIDER_SOONER` in process (`[PHYSICS_EXPERIMENTS]`, default true): see "C5l Resume 20" below. Resume 21 ported +0x8cae10, G2 and G3, Resume 22 G5 and G6 (`csp::tyre_end`, 0 differ on six 4000-step laps) and split the step's end off as G7: see "C5l Resume 21" and "C5l Resume 22" below. Resume 24 ported G7 part 1 (`csp::tyre_finish`, 0 differ on six 4000-step laps): see "C5l Resume 24" below. Resume 25 ported G7 part 2 (`csp::tyre_finish::torque`, 0 differ on ten 4000-step laps) and reached part 1's four branches: see "C5l Resume 25" below. Resume 26 dropped row 8 (not reached in a race). Resume 27 found CSP's own `SCTM::solve` body (+0x68fd60, reached from acs `Tyre::addTyreForces` on every extended car), fixed the oracle's ghost category, added the row 8 entry count to the CSP rows and named the getPhysicsState hook: see "C5l Resume 27" below. **Next: port CSP's SCTM::solve body (+0x68fd60 and its callees, 2), then the wiring by the plan in "C5l Resume 22" (2), then the getPhysicsState view (0.5-1).** Sessions left: about 4-6.

Open (Resume 8's `run_all.sh --quick`): every area identical but csp, 58 / 5 different / 14 errors.
ks_ferrari_f2004 and RSS 3 (and the BDC 4000-step rows) crash while loading the install's Spa, in a
CSP worker at dwrite.dll+0x14333b0 (null + 0x90, `AISpline::loadFast` on the stack). The oracle built
from c7aa4e71's sources crashes the same way on the same drive, so it is not Resume 8's code (nor the
install: Resume 10 below found the cause in the oracle's own cache). csp was 75 / 75 on 2026-11-30 20:09, and at 07:12 on 2026-12-01 the install's extension/config-ext,
weather, weather-controllers, lua/pp-filters and system/cfg/ppfilters lost entries (folder times only,
no new files).

Resume 9 (2026-12-03), stopped at step 1 before any csp run. The two obfuscated files in the install's
`extension/internal` (patch.lua, user.lua; the same bytes as `ignored/ac_quarantine`) were back. Content
Manager writes them at the same instant it logs `StartAsync_Ui(): Starting game` (11-29 23:29:52.34 / .346,
12-02 19:32:22, 12-02 21:11:50.781 / .781), on any track and car. Moving them out therefore lasts only until
the next game start from CM. Their content was not found in plain text in the install, Documents cfg, CM's data
folder or `Content Manager.exe` (0.8.2895.40668, file date 2026-08-09, packed). Whether this is CM's own
behaviour or something added to it is open. Not proven to cause the Spa crash. Super's checks come before
any csp run (the oracle loads CSP from the install).
Resume 10 (2026-12-03): the Spa crash is the oracle's own payload cache, not the install. With
`CSP_ORACLE_FILES=1` (new: csp_oracle logs every file opened for reading) the CSP worker T7 reads
`content/tracks/spa/ai/fast_lane.ai`, the grid cache, then
`re/csp/fakeac/cache/ai_payloads/magione__38400d8eb5e5e5df.bin` (CSP names the cache after race.ini's
`TRACK=magione`, keyed by the spline's hash) and faults at once. That file and its pit-lane twin were dated
2026-12-10 09:11, the day the clock jumped. +0x577d00 (CSP's payload loader, "Loading cached payloads for")
compares the cache's file time with the `.ai` file's and then calls +0x1433320, which reads a path from the
global +0x2820268/+0x2820270 that the oracle never sets (null + 0x80, string length at +0x90). A fresh cache
file takes the same loader without the fault; the fresh file re-dated to 2026-12-10 faults again, so the
future date alone is the trigger. Fixed by moving the three future-dated files (two payloads, one Spa grid
`spa__a7b409740d06cf95.bin`) to `re/scratch/taskC5l/r10/payloads_moved/`; CSP rebuilt them and Spa and Monza
run. If the clock jumps again: `find re/csp/fakeac/cache -newermt now -type f` lists the files to move (since
Task Q2 no longer needed: csp_oracle gives every run its own empty `cache` folder, because a second run beside it
dates the shared files after the first one's start, the same crash). The
"pure" pp-filter the CSP log asks for is named by Documents\Assetto Corsa\cfg\extension\graphics_adjustments.ini
`[SCRIPTABLE_FILTER] ENABLED=1, IMPLEMENTATION=pure` (the install's own default is `ENABLED=0`); weather_fx.ini
there also names `CONTROLLER='pureCtrl static'`. Neither is read by the oracle (its own cfg).

Resume 10, row 5's batch: +0x91aac0 (count, rays of 28 B: origin, direction, length; answers of 24 B: mesh,
normal, distance; returns the first hit's index or -1) calls the batch +0x922c00, which falls back ray by ray to
+0x932900 only while CSP's scene is not built (0x7FFFFFFF). The batch's packet width is the scene's state byte
(+0x9223e0: 3 when Embree reports native 8-wide rays, 2 for 4-wide, else 1), with `rtcIntersect1`-style calls
(+0x18d4130) for four rays or fewer. It keeps Embree's `tfar` as the distance (not the hit point's distance: that
was 38808 of 420094 rays off by an ulp or two), the length on a miss, and turns the normal like the single cast
(+0x922b80, now `Scene::normal`). Proofs: break kind `P` on `rtcIntersect8` (+0x18d41e0) checks each active lane
against the port's single-ray `intersect`: BDC S14 600 steps 420000 lanes, 0 wrong (the only other input is the
mask, which CSP's Embree does not read). Break kind `B` on +0x91aac0 checks `Scene::tyre_rays` against its
answers and index: `BRK=91aac0B bash re/scratch/taskC5l/survey.sh bdc_streetspec_s14_v4 600 r10/b2` 420094 rays
0 wrong, 0 index wrong (8-wide, plus 94 short calls); with `CSP_ORACLE_ISA=sse2 BRK=18d4260n,91aac0B` the
4-wide path, 420094 / 0. State 1 (no 4-wide rays) cannot happen with this Embree on x64. ks_ferrari_f2004 has no
record, so no extended-tyre rays.

Resume 11 (2026-12-03): csp_oracle refuses to start when `<root>\cache` holds a file dated in the future
(names them, exit 2; Resume 10's crash). The csp `configs` case's one difference was cache entry 457b0869 in
`cache\csp_configs\acu_yasmarina.zip`: `extension\config\tracks\loaded\acu_yasmarina.ini` (Paul12451's config),
written 10 minutes after the track's own `extension\ext_config.ini` entry (Mitch9's, `[BASIC]
IGNORE_OTHER_CONFIGS=1`). The track loader +0x141a1a0 / per file +0x1416320 sets the ignore flag only when it
parses the file; on a ConfigsCache hit (+0x141b750, "[ConfigsCache] Loaded cached version of") it returns before
the check, so CSP's second start at a track with IGNORE_OTHER_CONFIGS also loads the dropped files. rustyAC keeps
no ConfigsCache and loads as CSP's first start (`shortcut:` in csp::config::load_all); no case runs
acu_yasmarina, so csp_configs.py counts such entries ("read only on a cache hit") instead of comparing them:
`configs` 6/6 IDENTICAL, 1 counted.

Resume 11, row 5's caller: +0x6a5c50 is the tyre step's lambda (called at +0x6a27f2, +0x6a3ad5, +0x6a407f), now
`csp::tyre_cast::cast`. Captures: [0] hysteresis length, [8] the acs Tyre (+0xc width, +0x10 reach, +0x628
wheel, +0x640 car), [16]/[24] set to the table's second half and 0.5 after a hysteresis cast, [32] depth, [40]
height, [48] the ground plane's normal (y set to 1 after a shifted cast), [56] the plane's point (x +48, z +56),
[64] mode, [80] first noisy point, [88] first noise. In order: (A) with 2..512 rays and a hysteresis, rays 1..n
that hit last time (table +0x2856a60, 1024 B per wheel and car) are lengthened, the table updated and the
length taken back after the cast; (B) the batch +0x91aac0, or with a height the shifted casts +0x6ab100 /
+0x6ab370 (origin moved to the plane at the ray's end, normals turned by +0x69ef00), and the sink of surfaces
whose CSP table byte 18 is set (distance minus depth over the ray's steepness, dropped past the length);
(C) in mode 2 the surface noise +0x69f060 on downward rays: the sine (+0x69f590, SIN_HEIGHT/SIN_LENGTH), the
granularity (+184, three sines) and CSP's own noise kinds from table byte 14 (1: Perlin +0x69f440 →
+0x6ac210, normal +0x6ab910; else simplex +0x69f2f0 → +0x6ac4b0 / +0x3e82a0, normal +0x6abb80; -1 only with
byte 17 and global +0x2803216, at 0.8 of the height; octaves byte 15, persistence +8); the hit moves by the
noise over the steepness and its normal turns. Installed cars reach only the plain batch and mode 2 (all four
surveyed: hysteresis, depth and height 0); Spa's grass (GRS-CUT, SIN_HEIGHT 0.03) gives the sine with normal.
Proofs, break kind `C` on +0x6a5c50 (answers, rays after, hysteresis table, captures written, all as bits),
BDC S14 on `oracle/game/track_spa_grass.ryin` (`LAP=... BRK=6a5c50C bash re/scratch/taskC5l/survey.sh`): 1500
steps 6085 casts 0 wrong (5289 sine lookups). The rest forced with `CSP_ORACLE_CAST` (600 steps each,
`re/scratch/taskC5l/r11/force.sh` and `noise.sh`): hysteresis + granularity + sink 2584/0, shifted 2481/0,
shifted with sink 3118/0 and 2541/0, Perlin (noise=1) 2482/0, simplex (noise=2) 2482/0, kind -1 enabled with
granularity 2483/0, kind -1 not enabled (the sine) 2482/0. sinf/cosf/expf/log2f were Rust std's (the same UCRT on
Windows only); Resume 13 ported them as `rustyac_math::csp` (below).

Row 6 (survey, Resume 11): not surface lookups. +0x922390 is a lazily made 16-byte singleton getter (+0x2885370)
used by the scene code; +0x9229f0 is the scene's ready state, already handled in the batch (casts "before CSP's
scene was ready" counted by kind `C`). +0x6aabf0 and +0x6aad30 (0x13b each, the same body on two blocks, +0x138
and +0x1b8) take the tyre model and a load: a LUT (+312, by +0x5ad680 or a callback when byte +2089) when one is
loaded, else a power curve (+0x1db47a0 powf, +572/+568) or the linear `load * 0.0005 * (+96) + (+92)`, divided by
`1 + 0.2 * clamp(+880 * 0.01, 0, 1)`: the extended model's friction D by load (DX/DY), so they belong with row 8's
forces, called from the tyre step and from acs's tyre code (+0x8cb850). Next: row 7 (+0x6a7190) with them.

Resume 13 (2026-12-03), CSP's maths: CSP links its own UCRT statically. sinf +0x1dc7c90 and cosf +0x1dc75f0 are
MSVCR120's FMA3 bodies (= `rustyac_math::pure`); expf +0x1db8350 is too but for -inf (+0, not -inf's MSVCR120
result) and NaN (quieted, `| 0x400000`, sign kept); log2f +0x1dc7810 dispatches on the FMA flag to +0x1ddbce0 (FMA3,
ARM optimized-routines' log2f, table +0x21d4e80, polynomial +0x21d4f80) or +0x1dc7830 (SSE2, the same table and
results). Ported as `rustyac_math::csp::{sinf, cosf, expf, log2f}` (pure Rust), used by `csp::tyre_cast` (no more
`shortcut:`). Proof: `CSP_ORACLE_MATHS=csp csp_oracle --maths` holds each against CSP's own DLL function and Rust
std on all 2^32 inputs (`re/scratch/taskC5l/r13/maths.sh`): 0 differ from the port, 0 from the UCRT, MXCSR 0x9fc0.
`math_proof digest` hashes the four after the MSVCR120 set: the same on Windows and Linux (WSL), stride 4099 and all
inputs (`re/scratch/taskC5l/r13/digest.sh`).

Row 7's sidewall law calls CSP's double `pow` (+0x1dc3b70, FMA3 body +0x1dd8630: ARM optimized-routines' pow, log
table +0x21d36f8, exp table +0x21d26b0, both generated into `crates/rustyac-math/src/csp_pow_table.rs` by
`re/scratch/taskC5l/r13/pow_table.sh`). Ported as `rustyac_math::csp::pow`. A double pair has 2^128 inputs, so the
proof is `CSP_ORACLE_MATHS=pow csp_oracle --maths` (`r13/pow.sh`): 1764 edge pairs and 2^32 random pairs in four
kinds (raw bits, f32 widened, half-integer exponents, exponents within 2^±64): 0 differ from the port, 2 and 1302
from the UCRT (Rust std): the system pow is not CSP's.

CSP's powf (+0x1db47a0) is the UCRT's (0 differ from Rust std's `f32::powf` on 2^32 random pairs) and MSVCR120's
but for NaNs: two NaNs give x quieted, an invalid result (x < 0 with a fraction) 0xffc00000. `rustyac_math::csp::
powf` = `pure::powf` with those two rules, 0 differ (`CSP_ORACLE_MATHS=pow`, "maths powf" line); atanf +0x1dc7150
is MSVCR120's (C4a), re-exported as `csp::atanf`.

Row 7 (Resume 13): +0x6a7190 ported as `csp::tyre_contact::contact`, with the load curve +0x8cdb60/+0x8cd9f0
(`LoadCurve`: `scale * x^exponent / x`, or acs's `Curve::getCubicSplineValue` 0x1402068f0 through CSP's slot
+0x27f8cc8, not `getValue`: the slot is a CSP trampoline, the oracle prints its target) and the vertical damper's RK4
+0x7f71e0/+0x7f7130. Only tyres of VERSION 10 or more (Tyre+0x58) run it; below, acs's original runs through the
slot +0x27f9758 (BDC S14: all 1200 calls are below 10). Inputs taken, not ported here: the hub's frame (vtable+8)
and point velocity (vtable+16), getCorrectedD +0x69ee20 (row 8's area), the grip scale *(+0x2814e40)+0x198+0x128.
+0x8cae80 is not called from +0x6a7190: it is the grip-by-load side (row 6 / 8). Out: the Tyre's +0x50 +0x2e8
+0x2ec +0x318 +0x338 +0x33c +0x340 +0x5a4, the extension's per-wheel +0x158 +0x290 +0x2a0 +0x2b0 +0x5b0 +0x5c0
+0x660 +0x690 +0x6b0 +0x200c and load history +0x80c, the force with its hub call (cosmic vtable+0x110 / hub
+0xc0 with the torque off the axle / hub +0x18).
Proof: csp_oracle break kinds `A` (+0x6a7190 entry: inputs, arms `W` at the return), `H` (+0x6a7280 frame,
+0x6a7750 getCorrectedD, +0x6a7c15 velocity, +0x6a8006/+0x6a8123/+0x6a814a the force call), `W` (port on the
same inputs, bits compared); needs `CSP_ORACLE_EXT=<absolute path>` (the loaders' port) and `CSP_ORACLE_RECORD=1`
for VRC: `EXT=<abs> REC=1 BRK=6a7190A,6a7280H,6a7750H,6a7c15H,6a8006H,6a8123H,6a814aH bash re/scratch/taskC5l/
survey.sh <car> <steps> <tag>`. VRC alpha 2026: 8000 wheel steps over a 2000-step lap, 1200 on grass, 0 differ
(contact, cleared, curve table, torque route); RSS 3: 2400, 0 differ. `CSP_ORACLE_CONTACT=slip,roll,power,damper,
external,object,plain` (VRC, 600 steps): 2400, 0 differ, every forced branch reached; `noext,power`: 2400, 0
differ. Unproven: the cosmic route (no installed car has a cphys_suspension_cosmic with its +0x78 flag; one-time
log line). Not in the game's step yet, like rows 1-6, so the BDC S14 row is unchanged (car 0 step 0
world_matrix[3]); BDC never reaches CSP's body anyway.

### C5l Resume 14: the rest of row 6/7's inputs, BDC's step-0 cause, the tc_thermal row

**Ported and proven in process** (csp_oracle break kind `D`, `tools/csp_oracle/src/dload.rs`; every run below 0 differ):
- `csp::tyre_d::d`: CSP's Tyre::getDY / getDX hooks (+0x6aabf0 / +0x6aad30, registered under "Tyre::getDY"). Unlike
  vanilla's get_dy/get_dx: no load > 0 test, acs's linear `Curve::getValue` (slot +0x27f8cb0, times the
  thread-local scale when the curve's byte +0x3d is 0xd5 and TLS+0x198 is the curve), the cubic spline when byte
  +0x829, the power law `ls_mult * load^ls_exp / load`, then `/ (1 + 0.2 * clamp(blister * 0.01, 0, 1))` with the
  blister a double (+0x370). BDC S14 600 steps: record on 7188 calls, record off 4792; VRC alpha 2026 never calls
  them. Forced (`CSP_ORACLE_DLOAD=blister,power,linear,curve,spline,zero,nan,big,tagged` and pairs): 1188 calls each.
- `csp::tyre_d::corrected_d`: getCorrectedD (+0x69ee20, thermal half +0x6ad250 on the ThermalModel at Tyre+0x420):
  thermal off → d, the extended model's entry set → 1, else d * ThermalModel+0xc4; times the wear curve (Tyre+0xb0
  at the virtual km Tyre+0x350) when the caller asks for the factor (r8), which it stores. No pressure term, unlike
  vanilla's. Without the car's extension both go to acs's originals (slots +0x27f9788 / +0x27f9830). BDC record on
  2396 calls (grip path, wear stored); forced `c_off`, `c_on`, `c_wear`, `c_nostore`, `c_ext` (and pairs): 396 each.
  Unproven: one lookup finds the car and the other not (Tyre+0x654 vs the ThermalModel's +0xdc index).
- `csp::tyre_slip::slip_vel`: +0x8cae80, SLIP_VEL_MULT's factors (the curve +0x378 at the slip speed + +0x490 over
  its value at +0x468, scaled by +0x478 / +0x488), SLIP_VEL_SURFACE_CORR (+0x3a8, skipped when the extension's
  +0x308 has byte +8), the speed an `exponent`-norm of the scaled extension slips +0x2e0 / +0x2f0 when the 6th
  argument is above 0, the PERFORMANCE_MAP (THERMAL_MODEL +0x320 holder, count o+0x238 1..3: mixed by the slips into
  e+0x318+0x858w+0x100c) or the layered model +0x8eed90 (count above 3: taken as input, not ported), and the
  smoothing over the +0x5d8 rates (byte o+0x22f, vector o+0x330, e+0x6ec). Its callers are the tyre step's
  airborne branch (+0x6a4fd9, r12b 0) and the SCTM::solve hook (+0x690f70 → +0x68fd60, from row 8). Natural calls:
  tc_thermal 200 steps 688 (exponent, a3 > 0). No installed car reaches it, so kind `D` at the tyre step +0x6a0570
  calls it for each wheel itself and puts back what it wrote (`call_slip`): BDC 400 and tc_thermal 120 calls, forced
  `s_pow,s_a3,s_surf,s_smooth`, `s_entry0` (the first compound current: layered), `s_entry0,s_count1` (the map),
  all of them together; every forced run's states.bin equals a run without the break (tc_thermal 30 steps, 1106/1106). Unproven: a map holder without a
  table (+8, 0), and a null holder with +0xac set (CSP reads through it and crashes).
- Both need `CSP_ORACLE_EXT=<absolute path>` (the loaders' port; without it the compare has no compounds). The
  tyre step's own extension lookup (+0xf2f660) is the car's (Tyre+0x640) +0x3e9c index, not Tyre+0x654.
  Runner: `re/scratch/taskC5l/r14/row.sh` (`EXT=1 BRK=6a0570D CSP_ORACLE_DLOAD=... bash .../row.sh <car> <steps>
  <tag>`; test cars with `ROOT`, `CARDATA`, `TRACK` absolute and `AC_ROOT` for the port).

**BDC S14's step-0 difference** (car 0 world_matrix[3], game -0.98704976, port -0.98704994): with the record off the
oracle's game equals the port at step 0 (877/1106, the first dynamic difference step 3, 1 ulp); with it on the
game's own step 0 differs from its record-off step 0: wheel 0's load 9885.107 against 19778.871, its velocity
0.0016102 against 0.00024694, the contact points ~4 cm away, loaded radius 0.22686747 against 0.22689728, the
position only ~6e-7. The spawn is the same on both. Cause: CSP's record tyre step (+0x6a0570: rows 1-7 and the
unported block between the cast and addGroundContact) on the first step, not a load-time field. Ours to fix only by
porting and wiring that step; nothing is wired yet, so the difference has not moved.

**Rows that measure row 7:** ks_ferrari_488_gt3 (VERSION 10, no script) has no CSP extension: it reaches neither
+0x6a7190 nor +0x6a84a0, and its 4000-step lap row is equal at every step past the view list but
`turbo_boost_level` (game 1.0, port 0.0 from step 0: rustyAC's state fill, `view.rs` physics_state never sets it;
BDC's is 100 against 0). The test car tc_thermal (testcars.py: the 488 with CSP's extended tyre, VERSION 10, no
script) reaches row 7 (+0x6a7190) and row 8 (+0x6a84a0), 4 calls a step each: case `row tc_thermal lap` (csp.sh:
both sides on `ignored/testcars/root`, `AC_ROOT` for rustyac; skipped without the test cars), pinned at its first
difference: car 0 step 0 world_matrix[3], game -0.98706764, port -0.9870507 (623/1106 values equal), the same
mechanism as BDC's. Before and after this session: the same, nothing wired.

**Stopped before the wiring (rule 32):** rows 1-7 are pieces of the record step +0x6a0570 (0x56d8 bytes); the step's
glue (the ~1300 decompiled lines between the cast and addGroundContact, the airborne branch, the tail) is not
ported, and BDC's step-0 load comes from that glue. Wiring the pieces alone gives a step that is neither CSP's nor
Vanilla's and no row could prove it. Estimate: the glue 2-3 sessions, row 8 (+0x6a84a0 0x2738 bytes, +0x68fd60
0x1210, +0x8eed90 0x8cd with its callees) 2-3, the wiring and the rows 1. Row 8 runs only for cars with the
extension (tc_thermal, not the 488) and only through acs's addTyreForcesV10 hook (+0x6a8410).

**The tc_thermal row's callback (found by the first `run_all.sh --quick` with it):** CSP's contact maker +0x92c9f0
passes the car callback (+0x587cc0, from +0x92e1de) a mass scale of `d*d * min(m_other / m_car, 1)` when qword
0x2803208 byte 2 is set, the track geom's +144 is 1 and its data float +40 (`d`) is below 1; the same branch sets
that joint's mu `d*d*0.25`, bounce `d*d*0.01`, cfm `1 / (d*d*7000 + d*d*3000)`, erp `d*d*3000 * cfm`. Neither
`rustyac_ode::csp_collide` nor `on_csp_collision` has it (the port's scale is the mass ratio alone). tc_thermal's
lap reaches it in 214 of 2305 calls (scales 0.049 to 0.96), the 488 GT3's lap in none. Pinned as `first callback`
in expected_skips.txt (csp.sh reads that pin for mass-scale differences only; csp_hit differences stay red).
Next: what the track geom's +144 = 1 and data +40 are (a surface record?), then port the branch with a
CSP_ORACLE joints check; about half a session.

`run_all.sh --quick` at the end of Resume 14 (1h52m): every area identical; csp 76 cases, 75 identical, 1 different
(the tc_thermal row's callback, pinned since in 150eaacf; alone it is now EXPECTED), 2 expected (RSS 3, BDC S14).
The f2004 / RSS 3 / BDC rows ran this time (no Spa load crash).

### C5l Resume 15 (stopped early, usage limit): the two fixes, the soft-contact survey

- `csp.sh` exiting 1 on an EXPECTED case: `lib.sh summary` passed only when identical + different + errors > 0, so a
  run of pinned cases only (`row tc_thermal lap` alone) counted 0 cases. EXPECTED now counts (6e36de0d); the farm
  writes `run_all.sh`'s exit, which comes from the same `summary`. Proven: the row alone exits 0.
- `turbo_boost_level` filled from `Engine::getTurboBoostLevel` (3eabe49a): the tc_thermal and BDC S14 rows no longer
  differ in it (BDC's is 100 on both sides).
- **Soft track contacts (+0x92c9f0), surveyed, not ported (rule 32: about 1-1.5 sessions, not the half planned).**
  - **Where:** the branch (+0x92d376) runs only for **two trimeshes, exactly one with a body** (a car's mesh collider on
    the track; a car box takes the plain path). Before it: a tagged data pointer on the bodiless side takes the 28902
    path (mu 0.05, bounce 0.1, frame from the tagged object's +48); unless qword 0x2803200's high byte is 0 or byte
    0x27f91a5 is set, the normal smoothing (world +12880..+12920, 0.95 blend, a hash of both geoms) runs first.
  - **The test:** with qword 0x2803208 byte 2, the geom on the side **without** the body's +144 (ODE's
    `category_bits`; every track geom is 1) == 1, and `d` = the float +40 of the data (+16) of the geom on the side
    **with** the body. That is the car's mesh collider, not the track (the decompile's `v79 = v16 ? v235 : v236`).
  - **The object:** made by +0x926430 (vtable +0x23052c8, the dynamic collider's mesh data; +32/+36 its two args,
    +40 = 1.0, a dxConvex at +16 when qword 0x2803208 byte 5). Its +40 is written only by +0x933730 (slot +296 of the
    rigid body wrapper's second interface, vtables +0x2305330 / +0x2304b70): it takes the body's first mesh collider
    (list +0x28/+0x30), sets its geom's collide bits |= 1 (+0x94: the track now collides with it) and stores xmm1 at +40.
  - **Who calls it:** CSP's car collider status detour **+0x58dc00** (`ENABLE_MESH_COLLIDER_SOONER`, qword 0x2803208
    byte 2, car flag +15796 bit 0x200 clear, the car's CSP config via +0x3e9c), once a step:
    - with any wheel's load (car +3744/+5880/+8016/+10152) below 1e-4, slot +296 with 1.0;
    - else a byte counter at car +15917 (0x3e2d), moved by the four tyres' bytes at +4298/+6434/+8570/+10706: +1, or
      +10 with two of them above 30, when not (three below 3, or a front and a rear side at most 10); -3 with three
      below 3, -1 with three below 5; below 30 it resets to 0. Above 30 it calls slot +296 with
      `max(clamp((cfg+0x4dc - 0.7) * -3.3333333, 0, 1), clamp((counter - 30) * (1/90), 0, 1))` (f32; the constants
      0.7 0x3f333333, -3.3333333 0xc0555556, 30, 0x3c360b61). Stored clamped to 0..255;
    - then always slot +304 (dl 1, r8 = the unloaded-wheel bool); at entry the body's flags through +320/+304 (& ~0xc
      with car +15796 bit 2, | 0xc with car +15976 and byte 1 of global +0x28176b0).
    Probed on tc_thermal's lap (oracle at the callback, a hardware write watch on +40): `d` 0.22222222 = (50-30)/90 at
    the first soft call, the only writer +0x933730 (step 3514 seen); scales 0.049 to 0.96 = d².
  - **With d < 1:** mode 28700, mu `d²*0.25`, bounce `d²*0.01`, cfm `f32(1/(d²*7000 + d²*3000))`, erp
    `d²*3000 * cfm`, the callback's scale `d²` (times the mass ratio, 1 for the track); the jump to +0x92d8fe skips
    the up-axis drop, the grip bit, surface mixing and soft-deep. With d = 1 the plain path (+0x92d43f).
  - **Not in the port:** +0x58dc00 and slot +296/+304 are not called, so the 488's mesh collider never gets track
    collision, and `csp_collide::contact_joints` refuses that pair anyway ("trimesh against trimesh"). To port: the
    detour (+ who writes the tyre bytes +4298.., what cfg+0x4dc is), slots +296/+304, then the mesh-on-track joints
    with the smoothing block and the soft branch, proven with a joints check (kind `j`) and the tc_thermal row's
    callback pin. Probe kept in `re/scratch/taskC5l/r15/probe_hit.diff` (apply to tools/csp_oracle/src/hit.rs).
- Next: the soft-contact port above (1-1.5 sessions), the glue (2-3), the wiring and rows (1), row 8 (2-3).

### C5l Resume 16: the quick run owed, CSP's collider-status hook and its slots

**`run_all.sh --quick` (owed by Resume 15):** 1h07m, every area identical but csp: 75 cases, 73 identical, 2 different, 3 expected (RSS 3, BDC S14, tc_thermal). The two differences are `refused off` / `refused csp`: `vrc_rhp_showroom_model` is in the install since 2026-12-04 17:29 (the `content/cars` folder's time; its files keep their old dates), refused by the port for `[BASIC] INERTIA` missing (the game would treat it as `[EXPLICIT_INERTIA]`, not ported; that refusal is from October), a reason the cases' lists don't have. An install change, not code. (`pxw_sl_v4` stays a named new refused car.) 3eabe49a's `turbo_boost_level` changed no render, gui or shared-memory case. `extension/internal/patch.lua` and `user.lua` were there (CM, 2026-12-04 22:19). The farm and the `lib.sh` fix (6e36de0d): an area the
VM runs writes its `.bad` from the same `summary` (the VM runs the synced `run_all.sh` → `run_area` → `<area>.sh`),
a sharded area merged on the PC fails only on different + errors (`run_all.sh` merge), and csp is PC-only (F4). So
the farm agrees: a pinned-only area passes there too.

**+0x58dc00, CSP's `Car::updateColliderStatus` detour** (acs's original first, through qword +0x2812808), ported as
`csp::collider::status` (rustyac-physics `src/csp/collider.rs`). In order:
- Car+0x3db4 bit 0x2: mesh 0's collide bits (first interface slot +320 = +0x9336b0 get, +304 = +0x933750 set; geom
  +0x94) lose 0xc; else with Car+0x3e68 and byte 1 of `*(+0x28176b0)` they gain 0xc. (Resume 15's doc and
  physics_car_core.md said "category": it is the collide bits.) Writers of bit 0x2, Car+0x3e68 and the +0x28176b0
  object are outside this hook: inputs.
- `unloaded`: any tyre load (Car+0xea0 + 0x858·w, TyreStatus load; tyres at Car+0xb28) below 1e-4 (`comiss`, NaN not).
- With `ENABLE_MESH_COLLIDER_SOONER` (qword +0x2803208 byte 2 = +0x280320a), Car+0x3db4 bit 0x200 clear (the mesh
  clamp failed) and the car's record (the loading context's +0xe0 while cars load, else list +0x28213f0 at
  Car+0x3e9c; none: nothing more):
  - unloaded: slot +296 with 1.0;
  - else the counter Car+0x3e2d from the four tyres' **Tyre+0x5a2**. That byte is the wheel's height off the ground in
    cm: `clamp((|v| - Tyre+0x338) * 100, 0, 254)` after a hit (+0x6a4146), 255 when the downward probe after it finds nothing, 0 or 255 on the glue's other paths (+0x6a4296 / +0x6a429b), written by the
    record tyre step's glue at +0x6a4468 (0 at the Tyre hook +0x69de90). Falling (three wheels below 3 cm, or a
    front and a rear wheel at most 10): under 30 the counter goes to 0, else -3 with three below 3, -1 with three
    below 5; rising: +10 with two wheels above 30 cm, else +1. Above 30, slot +296 with
    `max(clamp((up - 0.7) * -3.3333333, 0, 1), clamp((counter - 30) / 90, 0, 1))`; stored clamped to 0..255.
  - **`up` = the record's +0x4dc**: the record step +0x5897d0 stores the body's `getWorldMatrix` (IRigidBody +0x48) at
    record +0x4c8..+0x507 each step (+0x58a6cd..+0x58a6ee), so +0x4dc is row 1's y, the up axis's height. The term is
    1 from up 0.4 (tipped ~66°) and 0 from 0.7.
- Then always slot +304 of the second interface (+0x933710, already `Core::set_user_bits`) with bit 0 = unloaded:
  the body's grip bit that the box joints read (friction 0.4 instead of 0.1).

**Slots:** +296 = +0x933730 (both secondary vtables +0x2305330 / +0x2304b70, at wrapper +8; primary
+0x2305480): the wrapper's first mesh collider (list +48, 16 bytes an entry) gets collide |= 1 and its object's +40
(d). Ported as `Core::set_mesh_soft`, with `Core::mesh_collide` (+0x9336b0); `Side::d` is the object's +40 (1.0 as
+0x926430 makes it). Nothing calls them yet (below).

**Proofs (break kind `M`, `tools/csp_oracle/src/collider.rs`):** `BRK=58dc23M,58df1dM` (`re/scratch/taskC5l/r14/row.sh`; test cars with ROOT/CARDATA/TRACK and AC_ROOT). tc_thermal lap 4000 calls, 0 differ (rising 141, +10 86, falling to 0 3634, -3 124, -1 12, soft 68, clamped at 255 129); BDC S14 lap 4000, 0 differ (on the ground but for one rising step); BDC with `REC=0` 600, 0 differ (no record). Forced, `CSP_ORACLE_COLLIDER=1` (step by step in turn: a wheel without load, heights and counter around 30, the record's up 0.5, flag 0x2, Car+0x3e68 with a stand-in rules object, flag 0x200; put back at the second break): tc_thermal 600 and BDC 600, 0 differ, every branch reached (unloaded 60, up term wins 60, 0xc off 60, 0xc on 60). Unit test `csp::collider::tests::branches`.

**Not wired (on purpose):** two of the hook's inputs come from CSP code that is not ported yet: Tyre+0x5a2 from the
record tyre step's glue, the record's +0x4dc from the record step. Wiring the hook alone would give a counter of 0
every step. It goes in with the glue (Resume 15's step 4).

**Step 4 surveyed (not ported): the car mesh on the track in the joint maker +0x92c9f0.** For two trimeshes with
exactly one body (+0x92ce22): (a) a tagged data pointer on the bodiless side (+0x92ce37) takes mode 28902, mu 0.05
(0x3fa999999999999a), bounce 0.1, erp/cfm from `si128` (+0x2390fe0), and a contact frame from the tagged object's
+48..+56 floats with the normal split by |n.z| ≤ √½ (+0x92ce73), sign by which side has the body; (b) unless qword
+0x2803200's high byte is 0 or byte +0x27f91a5 is set, the normal smoothing: a hash of the pair (+0x355760 of g1,
+0x1647300 of g2, boost-style combine) against world +12916 and +0x304e90 (the point near world +12880): on a match
the stored normal (+12904..) starts as the last normal (+12892..) when flag +12920 is clear and the dot is below 0.1,
is turned to face away from the body's position (geom +312..+328 doubles), the contact normal flipped to agree, then
`stored += n * 0.95` and the contact normal = its normalisation (+0x2be110); no match clears +12920; the point, normal
and hash are kept (+12880..+12916); (c) the soft branch (+0x92d376) as Resume 15 found; (d) else the plain path
(+0x92d43f, already ported for boxes). All of these jump to +0x92d6xx/LABEL_151 (the joint and the callback with the
d² mass scale), not surveyed yet. The pair hash is of heap pointers: only its equality matters, so the port can key
it by the geom pair. Estimate: about 1 session with the joints check (kind `j` for the pair, CSP_ORACLE forcing for
the tagged path) and the callback pin.

### C5l Resume 17: the joint maker's car mesh on the track

**wasm clippy (owed by Resume 16):** the MSI toolchain has no wasm targets, but the repo's sysroot
(`target/wasm-sysroot`, `docs/port/web.md`) has both. `CARGO_TARGET_<T>_RUSTFLAGS="--sysroot <repo>/target/wasm-sysroot"
cargo clippy --locked -p rustyac-ode -p rustyac-physics --all-targets --target <T> -- -D warnings` was clean on
`wasm32-unknown-unknown` and `wasm32-wasip1` for Resume 16's tree, and again after this resume's changes.

**Ported (`rustyac_ode::csp_collide::contact_joints`, +0x92c9f0):** two trimeshes with exactly one body (+0x92ce22)
no longer give `Unhandled`. Per contact, in CSP's order:
- **Tagged track surface** (+0x92ce37): the bodiless side's data pointer has its low bit set. Mode 28902 (0x70e6),
  mu 0.05, bounce 0.1, erp 0.5 and cfm 1e-7 (`xmmword +0x2390fe0`). fdir1 is ODE's plane space of the normal, but
  CSP uses `sqrt(a)` where ODE has `a·k`. The motion is the tag object's floats +48..+56 in the (p, q, n) frame,
  motion2 and motionN signed +1 when the first geom has the body, else -1. It skips the smoothing, the soft branch
  and the deep-contact softening (jump to +0x92d8f5). `Side::tag`.
- **Normal smoothing** (+0x92d004..+0x92d34b): runs when `SMOOTH_COLLISIONS` (+0x2803207) is set now and its copy
  from the core's creation (+0x27f91a5, written by +0x6149d1) is clear. With the copy set, ODE's trimesh collider
  (+0x16bc1b0) reads it instead, so on this install (switch on from the start) the joint maker never smooths.
  The state is per world (+12880 point, +12892 last normal, +12904 smoothed normal, +12916 pair hash, +12920 in
  use) and ported as `Smooth` in `Collision::smooth`. On the same pair (CSP hashes both geom pointers, +0x1647300
  and a boost-style combine; the port keys by the pair, since only equality counts) within 3 m (+0x304e90,
  `9 > d²` in f32):
  - not in use and `!(n·last ≥ 0.1)`: the smoothed normal starts as the last normal, in use;
  - the smoothed normal turns away from the body (`(p − body)·s > 0` in f32 → reversed), in use or not;
  - in use: n reversed when `!(s·n ≥ 0)`, `s += n·0.95`, and the contact's normal becomes `s` normalised (+0x2be110,
    `1/sqrt` in f32).

  Otherwise the state is no longer in use. The point, the last normal (the smoothed one when it was used) and the
  pair are always kept. The contact keeps its double normal unless replaced. The closing speed (the callback's
  speed) uses the normal from before the smoothing, the callback the joint's.
- **Soft branch** (+0x92d376): with `ENABLE_MESH_COLLIDER_SOONER`, the track geom's category 1 (+0x90, `Side::category`
  filled from the geom) and the mesh's d `!(d ≥ 1)` (NaN too): mode 0x701c, mu `f64(d²)·0.25`, bounce
  `f64(d²)·0.01`, cfm `f64(f32(1 / (d²·7000 + d²·3000)))`, erp `f64(d²·3000)·cfm`, no deep-contact softening, and
  `NewJoint::scale` = d², which `CspContact::scale` carries into the callback's mass scale (+0x92e18e,
  `on_csp_collision`).
- else the plain path as before.

`csp_hit`: CSP tests the scaled speed with `ucomiss`/`jz` and no parity check (+0x587dad), so a NaN speed or scale
returns at once. The port now does the same. A forced NaN d found it.

**Proofs (break kind `j` + `f`, `tools/csp_oracle/src/joints.rs`, `hit.rs`):** the port's smoothing state starts
from CSP's world at the maker's entry and is compared with it at the return (bits, in use, pair hash). The
callback's mass scale is checked with the port's `soft_d2` on the callback's two geoms.
`BRK=92c9f0j,587cc0f re/scratch/taskC5l/r17/row.sh` (test cars with ROOT/CARDATA/TRACK and AC_ROOT, as Resume 16).
- tc_thermal lap 4000: 917 calls compared (351 car mesh on the track, 214 soft joints), 0 differ, 0 not ported
  (before: the 351 were refused); callback 2305 calls, 0 differ, **0 mass scales differ**.
- BDC S14 lap 4000: the joint maker never runs (no collision contact at all; the car stays on its wheels).
- Forced, `CSP_ORACLE_JOINTS=1`: the smoothing on throughout (the copy cleared). On every tenth mesh call, in turn:
  a stand-in tagged surface (motion in ±0.5, or 0), with the largest normal component swapped into z every other
  time; the track's category 2; the switch off; the world's last normal reversed; d 0.5 or NaN (that call's joints
  get the plain surface after the compare so the drive goes on); the copy set. Now and then the pair is handed
  reversed (`joints::swap`: geoms swapped in r9 and the stack, normals reversed, geoms and sides swapped in each
  contact), one of them a tagged call. Result: tc_thermal 730 calls, 0 differ, with tagged 15 (6 with |n.z| > √½,
  5 reversed), reversed 42, soft 51, smoothing turned on 22 and off 22, smoothed normals 397; callback 1843 calls,
  0 differ, 0 mass scales differ.
- `expected_skips.txt`: the `row tc_thermal lap | first callback` pin is taken out. `csp.sh` on that row: EXPECTED,
  pinned only at step 0 (the unwired tyre step), callback 2305 / 0 / 0. BDC S14's row is unchanged (step 0,
  `world_matrix[3]` -0.98704976 / -0.98704994).
- Unit test `csp_collide::tests::mesh_on_track`.

**`run_all.sh --quick`** (1h23m): every area identical but csp, 75 cases, 70 identical, 5 different, 3 expected.
`refused off` / `refused csp` are Resume 16's install change (`vrc_rhp_showroom_model`). The three `core` cases
(f2004 1 and 2, RSS 3 1) differed in the loader's and the world's geom text: the oracle's `joints::side` gave every
kept geom the new category and a d read from the track data's +40 (Resume 16's read: `csp.sh` runs the oracle binary
as built and never rebuilds it, so this was the first run on it). Now a kept geom holds no category, as the port's,
and d is read only on a geom with a body (0 elsewhere, as the port keeps it). The three cases rerun: IDENTICAL. The
tc_thermal checks above rerun on that binary: unchanged. `extension/internal/patch.lua` and `user.lua` were there.

**Still not in the port's step:** the hook (Resume 16) that sets the mesh's collide bits and d is not wired, so the
port's own drive makes no car-mesh-on-track pair yet. The port's `Switches` stay at their defaults (all off), as
before. Wiring sets `sooner`/`smooth` from CSP's config together with the hook (with the glue).


### C5l Resume 18: the two proof questions, the smoothing's pair, the trimesh collider's body hint

**`csp.sh` and its oracle.** `csp.sh` does build `csp_oracle` every run: `tool csp_oracle` (lib.sh) runs `cargo build
--release --locked` on `tools/csp_oracle/Cargo.toml`, whose path dependencies are the port crates, and `run_all.sh`
never names it in `PROOF_BUILT`. Checked: a build on an unchanged tree takes 1 s and keeps the binary; touching
`joints.rs` relinks it (26 s). Every other area builds what it runs (`tool car_oracle` / `chassis_compare` /
`render_oracle` / `audio_oracle` / `math_proof`, or `run_all.sh` before the areas; `render_wgpu.sh` its own cargo).
Resume 17's reading was wrong: the three `core` cases differed because 58f6888a (Resume 16) added the d read to
`joints::side` after Resume 16's own quick run, and no csp run happened between that commit and Resume 17's quick
run. The hole is in the order of the checks, not the script: a change to `csp_oracle` that the `core` /
`collision` cases share needs those cases run before its commit.

**What 77a1570a dropped, and where it is still compared:**
- **category** (+0x90): the oracle's kept `Geom.category` still holds the game's +0x90 for every geom, and
  `describe` prints it (`cat`): the `core` cases compare it for every car-space geom at every world step
  (`port.rs`, car spaces) and for every track geom at load (`loader_compare`). Only the copy in `Side` is 0; the
  port fills that copy from `Geom.category` at the joint maker (`csp_collision::side`), and kind `j` reads it from
  the geom on each call. Nothing is lost.
- **d** (object +40): CSP has it only on a car mesh collider's object (+0x926430, a trimesh with a body); the joint
  maker reads it only on the side with the body. The oracle reads it on every trimesh with a body and the `core`
  cases compare it in `side` at every step (the port's 1.0 from `add_mesh_collider`, later `set_mesh_soft`). A
  bodiless track trimesh's +40 belongs to another object (the track's mesh data), never read as d: 0 on both sides.

**The smoothing's last pair (`collision.rs` shortcut closed).** CSP keeps a hash of the last pair's geom pointers
(world +12916) and writes it only in the smoothing block, which only a trimesh with a body against one without
reaches (+0x92ce22). The oracle's kind `q` state now hashes every such pair of the world, in both orders (it
looked only among the kept pairs), and stops as not handled if two share the hash. `CSP_ORACLE_SMOOTH=1` turns
the smoothing on at each collision step's entry (switch set, copy +0x27f91a5 clear). tc_thermal lap 4000 steps,
`BRK=92c2b0q re/scratch/taskC5l/r18/q.sh`: natural 2305 joints, 0 differ (no stored pair: the copy is set on this
install); smoothing on 2162 joints, 0 differ, a stored pair at 486 step entries, **381 of them not a kept pair**
(the shortcut would have handed the port none there).

**Found: the trimesh collider's body hint is not in the port.** Kind `j` now labels each call with the raw bytes:
on this install `SMOOTH_COLLISIONS` is 1 and its copy +0x27f91a5 is 1 on all 917 calls. With the copy set,
`dCollideTTL` (+0x16bc1b0) passes +0x16bce00 a hint when exactly one geom has a body (the car mesh on the track):
the body's position (geom +312), ±1.0 (+1 when the first geom has it) and which side. +0x16bce00's tail then, when
the deepest face found is that side's, depth ≥ 0 and contacts > 0: the contacts' mean against the body position,
scaled by the sign, dotted with the normal; when `|dot| > 0.1·|offset|` and the dot is negative, it clips again with
the normal reversed (+0x16bca70) and, at depth ≥ 0, takes that result with the normal turned. `csp_ttl::collide_ttl`
has no hint. The tc_thermal lap never takes the turn (kind `q` 0 differ on its 351 car-mesh calls), but the wiring
makes these pairs in the port's own drive, so it has to be ported (next).

**Ported: the body hint** (`csp_ttl::Hint`, `collide_ttl`'s last argument, `Collision::body_hint` = the copy
+0x27f91a5). `csp_collision` hands it over for a trimesh pair with exactly one body when `body_hint` is set: that
body's position, and whether it is the first geom's (+1.0, else -1.0). `tri_tri` (+0x16bce00) keeps each face's
clipped polygon. When the face found is the hinted side's (the second triangle's when the first geom has the body),
`turn` takes the depth ≥ 0, at least one point, `x = (body − mean) · sign` summed per axis from +0.0 and scaled by
`1.0 / n`, the dot `(x·n0 + y·n1) + z·n2`. With `|dot| > √((y² + x²) + z²) · 0.1` (`jbe`: NaN keeps the result) and
`dot < 0`, it takes the polygon's deepest points against the face with normal and distance negated (+0x16bca70 =
`deepest`). Depth ≥ 0 gives those points and the normal turned; below 0 (or NaN, `jb`), the pair has no contacts.
Unit test `csp_ttl::tests::body_hint_turns_the_face`.

**Proof (kind `t`, `btl.rs`):** the oracle gives the port CSP's inputs (the copy, both geoms' bodies, body +312). A
pair with one body also runs with that body's position moved (0.05, 0.3, 1 or 3 m per axis, `CSP_ORACLE_BTL_N`
times, only the hint reads it) and once with the copy flipped, each put back. The summary line counts the calls
whose result the hint changed. tc_thermal lap 4000 steps, `BRK=16bc1b0t re/scratch/taskC5l/r18/q.sh`: live 502
calls, shadow 4016, body moved 4016, copy flipped 502, **0 differ**, and the hint changed **303** results. Kind `q`
with the hint in the state: 2305 joints, 0 differ. Not counted apart: how many of the 303 dropped the pair (depth
below 0) and how many turned it (the unit test and the compare cover both outcomes, without a count).

**The port's own drive:** `Core`'s `Collision::body_hint` stays false (the default), like its `Switches`. The wiring
sets it from CSP's config at the core's creation, with `sooner` / `smooth`. On this install it would be true.

**`run_all.sh --quick` (owed: crates changed), cut short.** Claude Code stopped it after about 25 min because the PC ran
critically low on memory: 4.4 GB free, with the WSL VM of the browser worktree's Linux task at 11.1 GB. Finished
before then, all identical: physics 9/9, dumps 6/6, render 18/18, shaders 4/4, net 20/20. Not run: csp, fresh,
sound, gui, python, replays, browser, ai_page, launcher. **Owed at the start of the next session**, with the csp
area above all (`csp_collision` and `csp_ttl` changed). The run's stale proof lock was removed.

### C5l Resume 19: the owed quick run, the glue's map, Post RC (the height byte)

**The glue, mapped** (the record tyre step +0x6a0570 after row 5's main cast +0x6a27f2; decompiled-line counts
are rough sizes; ranges marked "about" are not traced to the byte). In the game's order:

| Piece | Where | What | State |
|---|---|---|---|
| G1 ray processing | +0x6a27f7..+0x6a3993 (one entry; exits +0x6a3972 with a contact, on to +0x6a3997, and the fall-through at +0x6a3993 without; G2 also joins at +0x6a3993) | per ray: the penetration (length − distance, × getDY·getDX when the extension asks), the weighted sums of points and normals, the lateral load profile (record +984 + 16·wheel), the surface-mix objects (+0x6f06d0 / +0x6f07e0 / +0x6f08d0 / +0x6f0990 at record +824 + 8·wheel), the extra contact source +0x925570, +0x8cae10 into +8432, the contact-patch value (+8880 / +1424), the final point and normal | **ported, `csp::tyre_proc`** (+0x8cae10 and +0x925570 taken as their answers, not ported yet) |
| G2 the single-ray path | around +0x6a3ad5, to +0x6a3e38 | when the grid gives no rays: one ray (+0x6a3ad5), +0x930fc0 against the car's record (+8544 list, +0x6a65c0) | not ported (~100) |
| G3 the caster fallback | +0x6a3e3d..+0x6a3f17 | the track caster (t+0x5a8 slot +8, 2 m) on a branch not traced yet | not ported (~20) |
| G4 Post RC | +0x6a3f27..+0x6a449b | no contact: clears t+0x410/+0x314/+0x300/+0x31c/+0x2e8/+0x604 and casts 10 m down the wheel's axis; then the height byte t+0x5a2 (+0x6a4468), t+0x3f4 / t+0x3e8, the noise sum and the straight-down probe | **ported, `csp::tyre_post`** |
| G5 the contact path | +0x6a44a4..+0x6a4f66 (exact; enters from +0x6a449e's je with r12b set) | the normal tilted to 0.96 of the hub's up axis (or the hub frame's 15° limit, +0x5f4420), +0x69ef00, the smoothing (+0x4a1d70, record +0x2260), +0x43acd0, the wet mix (record +0x2280, slot ext+0x338), the noise (+0x69f060), row 7 (+0x6a70c0), record +0x460/+0x470/+0x480, addTyreForces (acs's or +0x6a8410 → row 8), the surface damping force | **ported, `csp::tyre_end::contact`** (Resume 22) |
| G6 no contact | +0x6a4fd9..+0x6a5051 (exact), then the end shared with G5, +0x6a4f69..+0x6a511d | the resets (t+0x410/+0x314/+0x300/+0x31c/+0x2e8/+0x604/+0x2f4) and the airborne slip (+0x8cae80, xmm2 = xmm3 = 0, exponent 2); shared: the contact point into the car debug data (+0x72d200 +0x2400 + 12·wheel) | **ported, `csp::tyre_end::no_contact` / `debug_point`** (Resume 22) |
| G7 the step's end | +0x6a511d..+0x6a5c47 (the step's ret; both paths) | the cosmic suspension's spring term, t+0x334, +0x6a0290 / +0x69e640, acs's originals at +0x27f97e8 / +0x27f97b8 / +0x27f97c0, +0x8c9760, +0x6a6940, the pressure t+0x348, then debug draws and +0x887da0 / +0x886be0 / +0x887030 (about 550 asm lines, 60 calls) | not ported (split off G6 in Resume 22) |

G4 went first, out of the game's order, because it is self-contained and writes the height byte CSP's collider
hook reads. Each piece is proven in process on CSP's own inputs, so the order in which they are ported changes
no proof; the port's step will call them in the game's order.

**Step 3's switches, from the code (not ported yet).** `smooth` and `body_hint` are the same switch at two times:
`SMOOTH_COLLISIONS` is read by the config loader +0x1402bd0 at +0x1403ec2 through +0x13fcbb0 into byte
+0x2803207: true when the object at +0x2821078 has byte +22 or +17 set, else `[PHYSICS_EXPERIMENTS_DONE]
SMOOTH_COLLISIONS` of `general.ini`, true when the key is missing. The core's creator +0x6149c0 copies that byte to
+0x27f91a5 (`body_hint`) before it builds `cphys::ode_impl_core`; the joint maker reads the live byte (`smooth`).
`ENABLE_MESH_COLLIDER_SOONER` (byte +0x280320a) is read at +0x14048ad, in the part of the loader whose section names
are decoded at run time (+0x14080e0); its section and default are still to be traced.

**`run_all.sh --quick`, the csp area (owed by Resume 18, first, on d1c8435f + 9f08bec5):** 23m28s, 75 cases, 73
identical, 2 different, 3 expected. The two are `refused off` / `refused csp` (Resume 16's install change,
`vrc_rhp_showroom_model`, task K2's); the expected are the RSS 3, BDC S14 and tc_thermal rows, each pinned at step 0
as before. `extension/internal/patch.lua` and `user.lua` were there. The areas Resume 18's cut run never reached ran
at the end of this session, on c31f2b72 + e9bc777f (1h21m, after waiting for the browser worktree's run): fresh 67/67,
sound 4/4, gui 29/29, python 1/1, replays 6/6, browser 24/24, ai_page 10/10, launcher 2/2, all identical. Not run
again: physics, dumps, render, shaders, net (identical on 9f08bec5 in Resume 18's run; this session's code is a module
nothing calls yet, so it cannot change them). wasm clippy (`rustyac-physics`, both targets) clean.

**G4 ported: `csp::tyre_post::post`** (rustyac-physics `src/csp/tyre_post.rs`). In order:
- a contact at entry (r12b): height 0, nothing cast;
- else the reset (t+0x410, +0x300, +0x31c, +0x2e8, +0x604 qwords, +0x314 dword) and one cast along the wheel's
  down axis `d = −up` from the wheel, 10 m: the track caster (t+0x5a8 slot +8) when byte +0x28031fc is set and byte
  +0x28031ff is 2, else the tyre cast +0x6a5c50 (point = wheel + d·distance, surface = the mesh's slot +16). Its
  captures cap[80] (the first noisy point, rbp+0xd8) and cap[88] (the first kept noise, rbp+0x194) are the step's
  locals, so the block's own cast may set them (the port passes both to the cast as `&mut`);
  - a hit: the height `clamp((|(p − wheel)·d| − t+0x338)·100, 0, 254)` truncated (below 0 or NaN → 0; the dot as
    `(y·y + x·x) + z·z`), the point moved up by the sink depth (rbp+0x218) when the surface's table byte 18 is set
    (+0x6f06a0), the contact (point, normal, surface) taken, t+0x3f4 = the point, the first point set when unset;
  - a miss: t+0x3f4 = wheel + d·t+0x338, height 255;
- the first kept noise (when set) added to the record's +0x210 → +0x2240 + 4·wheel; the global
  +0x28155f0[wheel + 4·car] takes it either way;
- the straight-down probe (track caster, (0, −1, 0), 10 m) when the contact is at least 2·t+0x10 from the wheel in
  x/z (`(dz·dz + dx·dx) ≥ (2r)²`), or the body's slot +0x68 (`worldToLocalNormal`, the port's
  `CspCore::world_to_local_normal`) gives the up axis a y below 0.2 (NaN too), or no first point yet: a hit sets
  the first point, a miss the height 255;
- t+0x5a2 = the height (+0x6a4468); t+0x3e8 = the first point when set.

"Unset" is CSP's `ucomiss` against f32::MAX: equal or NaN. Unit test `csp::tyre_post::tests::branches`.

**Proof (break kind `Q`, `tools/csp_oracle/src/post.rs`):** at +0x6a3f27 the inputs (Tyre r15, contact r12b,
surface r14, the locals off rbp) and a marker on the probe's found byte; at +0x6a4109 the first cast's answer
(the hit vector in rbx, or the caster's record at rbp+0x2d0) and the captures after it; at +0x6a449b the port runs
on CSP's inputs and CSP's answers, and the height byte, t+0x3f4, t+0x3e8, the reset fields, the locals (contact
flag, surface, point, normal, first point, first noise), the record's sum, the global and whether the probe ran are
compared bit for bit. Runner `BRK=6a3f27Q,6a4109Q,6a449bQ [TC=1] bash re/scratch/taskC5l/r19/q.sh <car> <steps>
<tag>`. 4000-step laps, 16000 calls each, **0 differ**:

| run | at entry | caster first | cast hit / miss | sinks | far | tipped | probe hit / miss | noise | 254 |
|---|---|---|---|---|---|---|---|---|---|
| BDC S14 | 15878 | 0 | 122 / 0 | 0 | 0 | 0 | 6329 / 0 | 9532 | 0 |
| VRC alpha 2026 | 15859 | 0 | 141 / 0 | 0 | 0 | 0 | 15859 / 0 | 0 | 0 |
| tc_thermal | 14944 | 0 | 937 / 119 | 0 | 119 | 0 | 6576 / 149 | 9088 | 0 |
| BDC S14 forced | 4204 | 2000 | 9389 / 407 | 1970 | 4572 | 741 | 7915 / 239 | 5699 | 1712 |
| VRC alpha 2026 forced | 100 | 2000 | 13900 / 0 | 2000 | 3986 | 14 | 4072 / 0 | 4000 | 1986 |
| tc_thermal forced | 5555 | 2000 | 8164 / 281 | 2000 | 2950 | 1038 | 7190 / 0 | 6064 | 681 |

`CSP_ORACLE_POST=1` forces, step by step in turn (step % 8): no contact at entry (1, 2, 7), the track caster's first
cast (2: bytes +0x28031fc = 1, +0x28031ff = 2), t+0x10 = 0.001 (3: far), the up axis (1, 0, 0) (4: tipped), the
first point unset (5), a first noise of 0.001 (6, 7), and every surface sinking by 3 cm (7: table byte 18 and the
depth); each put back at the third break. The first run had 28 / 824 / 1519 differences on BDC / tc_thermal / BDC
forced: the first noise and first point were taken as inputs, but the block's own cast writes them (cap[80] /
cap[88]). They are in/out locals now.

**Step 4: the body hint's 303 changed results** (kind `t`, tc_thermal lap 4000, `BRK=16bc1b0t TC=1 q.sh`): live 502 /
shadow 4016 / moved 4016 / copy flipped 502 calls, 0 differ; of the 303 results the hint changed, **0** left the pair
without a contact, **3** have fewer contacts (a face pair dropped, or fewer deepest points after the turn: not told apart), **300** have as many, turned.

### C5l Resume 20: G1, the ray processing

**The range, exact.** G1 runs from +0x6a27f7 (after the main cast's call +0x6a27f2) to +0x6a3993, entered only there
(no jump from outside lands inside it). It leaves at +0x6a3972 (`jmp +0x6a3997`, a contact: r12b = 1, r14 = the first
mesh's surface) or falls through +0x6a3974..+0x6a3993 (none: r12b = 0, r14 = 0). G2 jumps to +0x6a3993 too (from
+0x6a3dce and +0x6a3e38), so the join is shared; a break that must see G1 alone goes on +0x6a3972 / +0x6a3974.

**Ported: `csp::tyre_proc::process`** (rustyac-physics `src/csp/tyre_proc.rs`). In the game's order:
- the profile (the extension's vector +0x3d8 + 16·wheel) is assigned rbp+0x110 zeros (+0x6abef0 is `assign(n, v)`);
- ray 0: its point `origin + dir·distance`, penetration `max(length − distance, 0)` (`maxss`: NaN → 0), weight = the
  penetration, × getDX·getDY of `rate·penetration` (rbp+0x10, the Tyre's rate with its pressure term) when
  ENABLE_RAY_FORCE_WEIGHTING (o+0x7a9) is set; the normal (the hit's, or −dir on a miss) and the point into the sums ×
  weight with no weight test; every profile entry + weight·0.5; a mesh: the mix slot begun (made zeroed when empty),
  the loaded count 1 when weight > 1e-5; +0x8cae10's answer × weight into o+0x20f0 + 4·wheel (rbp−0x6f); the extra
  source +0x925570 when Tyre+0x3a0's frame slot, byte +0x2803226 and the car's byte +0x2817480 are set: a weight above
  0 with a mesh adds its normal and point, becomes the first mesh when ray 0 had none, and stores its vector at
  o+0x2160 + 12·wheel (a closure built by +0x6ab860 puts the old one back at the step's end, +0x6a0570's tail);
- the other rays in the grid's order: passes 0 and 1 (pass ≤ m), rows pass..m, sides +1 / −1, columns
  0..max(m > 0 && row > 0, n + 1), skipping column n on row 0 and on side −1 (the centre, ray 0); per ray the weight
  as above, raised to `penetration·rbp+0x228` on rays the cast's held list (rbp+0x310) marks, the count when above
  1e-5, +0x8cae10, the sums when above 0, the lateral value `(side·table[n − column].x as f32·−2)/t+0xc` clamped to
  [−1, 1] (NaN → −1) and every profile entry `+ (((2j/len − 1)·x·0.5) + 0.5)·penetration` (the penetration weighted,
  not raised), the mix (begin on the first mesh, else add);
- the profile: summed as CSP's loop does (two 4-lane sums over the first `len & !7` entries, folded, then the rest);
  above FLT_EPSILON each `a − (a − p/sum)·t+0x4ec` (a = 1/len); summed again: above FLT_EPSILON scaled to 1, else
  re-assigned `t+0x424` entries of `1/t+0x424`; copied to the layered model's vector (+0x6ac0c0) when o+0x238 ≥ 4;
- the patch value `(a − r)·o+0x2250[w] + r`, a = rbp+0x190·2π·t+0xc, r = (count/rbp+0x294)·(MAX_RAY_ANGLE·0.8/180·a),
  to o+0x590 + 4·wheel and the car debug data's +0x22b0 + 4·wheel (+0x72d200, the app's data);
- a first mesh and a weight sum above 0: the point = the sum / weight (moved into the wheel plane along the hub axis
  rbp+0x5e0 when o+0x7aa, the promotion flag, is set), o+0x20f0 / weight, the normal normalised
  (`1/sqrt((y·y + x·x) + z·z)`), the mix ended with 1/weight.

The mix (+0x6f06d0's 200-byte object) is a copy of the acs surface: the name (`wcscpy_s`, 62 wide chars), +124, +128,
+136, +148, +156, +160, +164, +172, +176, +184, +192 copied; +144, +152, +168, +180, +188 × weight, then summed and
scaled back; +172 and +192 take the larger (`maxss`: the new one only when greater). CSP's debug line drawer
(rbp+0x108, +0xf4ccb0) draws only and is not ported; the profiler sections neither. Unit tests `csp::tyre_proc::tests`.

**Not ported yet, taken as their answers:** +0x8cae10 (→ +0x8ca8f0, 0x500 bytes of SSE: a 15-entry per-ray vector
relaxed toward a value through `rcpps`, the approximate reciprocal, whose bits are the CPU's; it also writes the ray
entry's +4) and +0x925570 (0xa1a bytes, the extra contact source). The oracle keeps their answers at their return
sites; their own ports are G1's next pieces.

**Proof (break kind `E`, `tools/csp_oracle/src/rayproc.rs`):** at +0x6a27f7 the inputs (the rays and hits, the grid
n / m / table, the Tyre's and the extension's fields, the locals, the mix slot, o+0x20f0); at +0x6a2b23 / +0x6a3169
+0x8cae10's answers, at +0x6a2c40 +0x925570's; at +0x6a3972 / +0x6a3974 the port runs (getDY / getDX and the meshes'
surface getters are CSP's own, which only read) and the contact, the first mesh and its surface, the point, normal,
count and sums, the profile, the mix slot's 200 bytes and whether the local holds it, o+0x20f0, the patch value in
both places, the layered copy and o+0x2160 are compared bit for bit. Runner `bash re/scratch/taskC5l/r20/all.sh`
(q.sh with `BRK=6a27f7E,6a2b23E,6a3169E,6a2c40E,6a3972E,6a3974E`). 4000-step laps, 16000 calls each, **0 differ**:

| run | contact / none | slot made | weighting | +0x8cae10 | held raised | extra taken (first mesh) | lanes | fallback | layered | promoted | single ray |
|---|---|---|---|---|---|---|---|---|---|---|---|
| BDC S14 | 15878 / 122 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 15878 | 0 |
| VRC alpha 2026 | 15859 / 141 | 4 | 16000 | 16000 | 0 | 0 | 0 | 0 | 16000 | 0 | 0 |
| tc_thermal | 14944 / 1056 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 16000 | 14944 | 0 |
| BDC S14 forced | 2190 / 13810 | 4 | 2000 | 0 | 427 | 834 (409) | 2000 | 1769 | 0 | 1959 | 2000 |
| VRC alpha 2026 forced | 1276 / 14724 | 4 | 14000 | 14000 | 208 | 422 (220) | 2000 | 1841 | 16000 | 159 | 2000 |
| tc_thermal forced | 6296 / 9704 | 4 | 2000 | 0 | 1016 | 1925 (935) | 2000 | 1168 | 16000 | 5464 | 2000 |

Every lap also has rays that miss (normal −dir), unloaded rays, clamped lateral values, reused slots and the mix's
add. `CSP_ORACLE_RAYS=1` forces, by step % 8: ENABLE_RAY_FORCE_WEIGHTING flipped (1), a held list on every third ray
with scale 1.5 (2), the extra source on with its answer replaced by a weight of 0.3 on the first hit mesh (3; 4 also
drops ray 0's mesh), a single ray n = m = 0 (5), every distance past its ray, on every other such step no mesh either
(6), a profile of 9, the promotion flipped and +0x8cae10 off (7). **Reached only when forced:** the weighting on BDC
S14 and tc_thermal, the held list, the extra source, the 8-lane sums, the fallback and the single ray; +0x8cae10 only
on VRC alpha 2026 (it was not forced on where CSP has no data for it).

**`ENABLE_MESH_COLLIDER_SOONER`, found in process.** The read at +0x14048ad builds its key from the plain string at
+0x236b8a0 and its section from +0x22d2018 (`PHYSICS_EXPERIMENTS`) and calls +0x2c2ea0 with default 1 (r9b); the byte
is +0x280320a. Read at G1's first call with the key set to 0 (20-step runs): nothing set → sooner 1, smooth 1, body hint
1; `[PHYSICS_EXPERIMENTS]` → **0**, 1, 1; `[PHYSICS_EXPERIMENTS_DONE]` → 1, 0, 0 (that is `SMOOTH_COLLISIONS`'s section,
and the core's copy +0x27f91a5 follows it). So the key is `[PHYSICS_EXPERIMENTS] ENABLE_MESH_COLLIDER_SOONER`,
default true. Not ported yet (it belongs to the hook's wiring).

### C5l Resume 21: +0x8cae10, the ray relaxation

**Ported: `csp::tyre_proc::relax`** (+0x8cae10 → +0x8ca8f0), now called by `process` where Resume 20 took its answer.
+0x8cae10 takes the penetration `max(ray+0x18 − hit+0x14, 0)` (`maxss`) and whether the hit has a mesh, and hands
+0x8ca8f0 the ray's entry (the vector at o+0x2080 + 24·wheel, 32 bytes an entry, entry k for ray k), the rates (the
vector at +0x5d8 of the object at o+0x20), their scale (that object's +0x5f0) and the step's second argument (dt,
rsp+0x60). +0x8ca8f0: a vector under 15 values is assigned 15 zeros (`(i32)len < 15`); on a hit each value moves toward
the penetration, `(dt·rate·pen + v)/(dt·rate + 1)`, and `pen − v` is summed; on a miss it moves toward 0, `v/(dt·rate +
1)`. Groups of 8 go through `rcpps` and one Newton step `((q + q) − (q·q)·c)·x` with c = 1 + dt·rate (two 4-lane sums,
folded `(l2 + l0) + (l3 + l1)`), the rest a true division, as CSP's loops do. The answer `sum·scale / (i32)len` goes to
the entry's +4 and, × the weight, into o+0x20f0. CSP's third loop, taken when the two vectors overlap in memory, cannot
run (two live vectors) and is not ported. `rcpps` is `rustyac_ode::matrix::rcpps`: the instruction on x86, Intel's
table elsewhere; an AMD processor answers differently, and so does CSP on it ([platform_differences.md](../platform_differences.md)).
Unit test `csp::tyre_proc::tests::relax_branches`.

**Proof (kind `E`, breaks `6a27f7E,6a2c40E,6a3972E,6a3974E`; runner `bash re/scratch/taskC5l/r21/e.sh`).** At
+0x6a27f7 the oracle also reads the wheel's entries, the rates (as many as the longest entry has values; it stops if
CSP would read past the vector), the scale and dt; at the exits every entry's +4 and values are compared bit for bit
with the port's, with the rest of Resume 20's comparison. 4000-step laps, 16000 calls each, **0 differ**:

| run | +0x8cae10 calls | hit | miss | assigned 15 | n > 15 | rest < 4 |
|---|---|---|---|---|---|---|
| BDC S14 | 0 | 0 | 0 | 0 | 0 | 0 |
| VRC alpha 2026 | 16000 | 15859 | 16000 | 16000 | 0 | 0 |
| tc_thermal | 0 | 0 | 0 | 0 | 0 | 0 |
| BDC S14 forced | 6000 | 968 | 6000 | 6000 | 2000 | 668 |
| VRC alpha 2026 forced | 14000 | 1283 | 14000 | 14000 | 2000 | 668 |
| tc_thermal forced | 6000 | 2407 | 6000 | 6000 | 2000 | 668 |

(The tallies count calls where some ray took the branch.) Natural laps use 15-value entries only (rest 7 after one
group of 8). `CSP_ORACLE_RAYS=1` now also switches +0x8cae10 on at step % 8 = 1, 3 and 6 (CSP's own rates when it has enough,
else 32 made-up ones) and at 3 gives ray 0 17, 20 or 24 values (n > 15, rest < 4).

**`Extended+0x2160`, put back: confirmed in process.** G1 builds the closure at +0x6a2df8 (+0x6ab860: a
std::function holding the slot's address and its 12 bytes before the write, invoker +0x65e450 writes them back) and
hands it to the step's list of things run when the step leaves (rbp+0x690). Kind `E` now keeps each slot G1 changed
and reads it again at that slot's next G1: on the forced laps BDC S14 834, VRC alpha 2026 443, tc_thermal 1925 slots
written, **all put back, none not**. For the wiring: G1's o+0x2160 + 12·wheel vector lives for the rest of the step
only; the step's end restores the value it had before.

**+0x925570 (the extra contact source): stopped before the port (rule 32), sized.** Its switch, found in the
reader +0x1402bd0 at +0x181404ccd: `[PHYSICS_EXPERIMENTS] WHEEL_CAR_CONTACTS`, **default 0** (byte +0x2803226); with
it the car's byte +0x2817480 and CSP's ray world (+0x2817690) must be there. What it does: a `dxCylinder` per wheel
(+0x1698e10 is `dCreateCylinder(space, r, l)`), placed on the wheel, `dSpaceCollide2` (+0x168a5b0) against two
spaces with callback +0x926230 (it goes into sub-spaces, classes 11..15 in CSP's build, skipping the space at +104,
its own car's), `dCollide` with 16 contacts (+0x1687280, +0x925f90) keeping the deepest; then the normal and point,
a contact pushed into the world's dynamic-object list when the hit geom has a body, and `min(depth, 0.1)`. So it is
wheels against other cars' collision shapes. A port needs ODE's cylinder colliders in double (against trimesh, box
and the rest: ODE's `collision_cylinder_*.cpp`, about 2,500 lines; `rustyac-ode` has no cylinder yet), the space
walk, the contact push, and a two-car run with the key set to prove it: **about 2-3 sessions.** It is an experiment,
off by default, and no car on this install turns it on, so G1 keeps taking its answer as an input (`ProcIn.extra`,
the `extra` closure) until the wiring needs it; plan row: after G2/G3 and row 8, only if a player's general.ini sets
it.

**G2 and G3 ported: `csp::tyre_proc::single` and `track_ray`.** Where they are entered (+0x6a1438..+0x6a14c8): Tyre+0x5a8
caster equal to rdx (null: rdx is zeroed at +0x6a130b and no jump lands between there and the compare, Resume 22) → straight to +0x6a39a0; the origin rbp+0x1a8 = the wheel (rbp+0x40), the direction rbp+0x160
from rbp+0x5f0; Tyre+0x620 zero → **G3** (+0x6a3e3d); +0x91aaa0 false, or the grid empty (n ≤ 0 and m ≤ 0) → **G2**
(+0x6a3a30); else G1.
- **G2** (+0x6a3a30..+0x6a3e38): the rays and hits resized to 1 when either is empty; ray 0 = the wheel, the
  direction, 3 m (`3.0f`); +0x6a5c50 casts that one ray (it also writes the step's near point rbp+0xd8 through its
  captures). The distance d is the hit's, 1000 on a miss. When d > Tyre+0x10, Tyre+0x3a0's frame slot is set and
  `WHEEL_CAR_CONTACTS` is on (+0x6a0560 reads +0x2803226), +0x930fc0 (the wheel against the other cars, an input
  like +0x925570) gives depth, point, normal, a vector and a geom: depth > 0, `!(|p − o|² ≥ d²)` (NaN passes) and a
  geom make the contact (its point and normal, the geom's surface; the near point = `o + dir·distance` when its x is
  still FLT_MAX or NaN and the ray hit; o+0x2160 + 12·wheel = the vector, with the same put-back closure as G1),
  joining at +0x6a39a0. Otherwise a hit is the contact (`o + dir·distance`, the hit's normal, the mesh's surface),
  joining at +0x6a3993; a miss leaves r12b / r14 as they were.
- **G3** (+0x6a3e3d..+0x6a3f17): the track caster's slot +8 from 2 m above the wheel (y + 2), straight down
  (0, −1, 0), 2 m; a hit gives the surface (r14), point and normal; r12b = the answer's found byte; joins at +0x6a39a8.
  From 2 m above, 2 m long, the ray ends at the wheel's centre, so it reaches the road only where the road is that high.

**Proof (kind `E`, more breaks: `6a14baE,6a1475E,6a3a30E,6a3e3dE,6a3adaE,6a3bf5E,6a3ecaE,6a3ecdE,6a3993E,6a39a0E,6a39a8E`;
runner `re/scratch/taskC5l/r21/e.sh`).** At the entries the inputs and r12b / r14; after G2's cast the ray CSP wrote,
the hit, the lengths and the near point; +0x930fc0's answer at +0x6a3bf5; G3's caster arguments at +0x6a3eca and its
answer at +0x6a3ecd; at the joins the port runs and r12b, r14, the point, normal, near point, ray, lengths, o+0x2160
and the join taken are compared bit for bit. **Neither runs on the natural laps** (0 calls on all three cars).
`CSP_ORACLE_RAYS=1` forces them by setting ZF on the two `je`s: G2 at step % 24 = 8 (+0x930fc0 switched on at step %
48 = 8, its answer replaced on a hit mesh: depth ±0.05 by turns, a point 0.1 m along the ray; at % 48 = 32 the cast's
hit dropped; at % 72 = 32 an empty ray list), G3 at step % 24 = 16 (its ray 4 m long at % 48 = 16, recorded before).
4000-step forced laps, **0 differ**:

| run | G2 / G3 calls | resized | hit / miss | car on / taken / refused / near set | G3 hit |
|---|---|---|---|---|---|
| BDC S14 forced | 668 / 664 | 224 | 336 / 332 | 296 / 144 / 152 / 128 | 332 |
| VRC alpha 2026 forced | 668 / 664 | 224 | 336 / 332 | 311 / 149 / 162 / 106 | 332 |
| tc_thermal forced | 668 / 664 | 224 | 336 / 332 | 205 / 102 / 103 / 82 | 332 |

G1 on the same laps: 14668 calls each (the forced G2 / G3 steps skip it), 0 differ. +0x930fc0 itself is the same
experiment as +0x925570 and stays an input with it. G2 and G3 are one commit: G3 is a single caster call and shares
G2's breaks and comparison.

### C5l Resume 22: G5 and G6, the wiring's plan

**The loose end:** +0x6a143f's `cmp qword [r15+0x5a8], rdx` / `je +0x6a39a0` is a null test: rdx is zeroed at
+0x6a130b and no jump lands between there and +0x6a1438 (read in the code; the G3 note above is corrected).

**Exact ranges.** G5 is +0x6a44a4..+0x6a4f66 and G6 +0x6a4fd9..+0x6a5051; both go on to +0x6a4f69, a short end
(the debug point) that stops at +0x6a511d. What Resume 19's map called "G6 the common tail" from +0x6a511d on runs
for both paths and is the step's own end: it is now **G7** in the map, not ported (about 550 asm lines).

**The port:** `csp::tyre_end` (G5 `contact`, G6 `no_contact`, the end `debug_point`); CSP's calls stay closures
(the hub body's frame, +0x43acd0, the surface table, +0x69f060, row 7, addTyreForces, the body's velocity and mass).
Found on the way:
- CSP's `acosf` (+0x1e2ef70, FMA3 body +0x1e2fa60) is not MSVCR120's: the rational part is fused, 85182 inputs
  differ by one bit. `rustyac_math::csp::acosf` is CSP's, all 2^32 inputs 0 differ (`CSP_ORACLE_MATHS=csp`).
- `tyre_cast::turn` (+0x69ef00) returned early for a NaN y; CSP's `comiss`/`jbe` goes on to the turn (fixed).
- +0x4a1d70 is `new + (old − new)·k`, and t+0x338 is read after row 7 (row 7 writes it).
- +0x43acd0 (the extension's `_MAP` object, ext+0x268) is not ported and no installed car sets one: its
  answer (the record's wet byte) is taken as given, `unproven:` in the code and one log line when it is set.

**Proof:** kind `X` (breaks +0x6a449e, the five G5 call sites +0x6a4b1c / +0x6a4b21 / +0x6a4cec / +0x6a4d88 /
+0x6a4f60, +0x6a5045, +0x6a511d, with `8cae80D`); every write of G5 / G6 and the arguments of every call
compared bit for bit; `CSP_ORACLE_END=1` forces 15 cases in turn (see `force` in `tools/csp_oracle/src/end.rs`).

| Lap (4000 steps) | Calls | Differ | G5 / G6 | Reached |
|---|---|---|---|---|
| BDC S14 | 16000 | 0 | 16000 / 0 | hub frame, acs forces |
| VRC alpha 2026 | 16000 | 0 | 16000 / 0 | hub frame, row 8's hook (VERSION ≥ 10) |
| tc_thermal | 16000 | 0 | 15881 / 119 | hub frame turned 144 |
| each car forced | 16000 | 0 | 15000 / 1000 | every branch but `map`: tilt 2000 (d ≤ −1 1000), no hub body 1000, +0x69ef00 1000, smoothing 1000, wet 4000 (new mix 3, mix ≥ 0.3 3000-3507), kind −1 clear 1000, noise 1000-1508, damping 1000 and skipped 1000, no debug point 1000 |

**`WHEEL_CAR_CONTACTS`** stays unported (Super decides). The port reads no `[PHYSICS_EXPERIMENTS]` value yet, so the
log line goes in with the wiring: where the core is made and `ENABLE_MESH_COLLIDER_SOONER` / `SMOOTH_COLLISIONS` are
read, a true `WHEEL_CAR_CONTACTS` writes once (house pattern, `static LOGGED: Once`) "CSP tyres: [PHYSICS_EXPERIMENTS]
WHEEL_CAR_CONTACTS is on; the per-wheel cylinder against other cars (+0x925570 / +0x930fc0) is not ported
(unproven: wheels touch only the track)" and the port passes false to `ProcIn.extra` and `SingleIn.car_contacts`.

**The wiring's plan** (the next resume; not started). The port's record tyre step, per wheel, in CSP's order:
1. row 1 at car load only (`tyre_ext`, `tyre_compound`, `tyre_gen`, `tyre_thermal`'s `_MAP` holders);
2. row 2 `tyre_rate` (+0x6a0893..+0x6a0cd7), row 3 `tyre_frame` (..+0x6a1438), row 4 `tyre_grid`;
3. row 5 `tyre_cast` (+0x6a5c50, the batch `Scene::tyre_rays`), G1 `tyre_proc::process` (+0x8cae10 inside),
   or G2 `single` / G3 `track_ray` when the grid gives no rays;
4. G4 `tyre_post` (the height byte t+0x5a2);
5. G5 `tyre_end::contact` with row 7 `tyre_contact` (row 6's getDY/getDX/getCorrectedD inside) and
   addTyreForces (acs's, or row 8 for VERSION ≥ 10: not ported, the next big piece), or G6 `no_contact`
   (`tyre_slip`), then `debug_point`;
6. G7 (not ported).
After the four wheels the car step's collider hook (`csp::collider`, +0x58dc00, reads t+0x5a2) and, inside the
ODE collide, the trimesh body hint (`csp_ttl::Hint`) for car meshes against the track. The exact call site of the
hook in the car step is to be read when wiring.

Values each needs when the core is made: the car's extended tyre object (row 1, from `tyres.ini` /
`suspensions.ini`), its VERSION (t+0x58, ≥ 10 picks row 8), `[PHYSICS_EXPERIMENTS] ENABLE_MESH_COLLIDER_SOONER`
(+0x280320a, default true) and `WHEEL_CAR_CONTACTS` (default false, the log line above), the car's
`SMOOTH_COLLISIONS` (`body_hint` / `smooth`), `ODE_BATCH_RAYCAST` (the ray path), and CSP's global bytes
+0x2803214 / +0x2803215 / +0x2803216 (the cast's noise done, the sine normal, the kind −1 noise: general.ini
`[PHYSICS_EXPERIMENTS_DONE]` `TYRE_SHIFT_SURFACE_PROPERLY`, `TYRE_SINE_ALTERS_NORMALS`, `TYRE_PERLIN_SURFACE_NOISE`,
each default true, see "C5l Resume 23"), `surfaces_fx.ini [BASIC] ENABLED` (default 0; makes the extension's
+0x268, G5's `map`), G7's +0x2803206 (`[PHYSICS_EXPERIMENTS_DONE]` `SLIDING_FIX` or `BRAKES_LIMIT`, see "C5l
Resume 24"), and the flags object's two bytes that make those general.ini keys count only offline (when either is
set every one of them is true): `[+0x2821078]+22` = race.ini `[REMOTE] ACTIVE` (an online session, written at
+0x1250427) and `+17` = race.ini `[SPECIAL_EVENT] GUID` not zero (a special event, written at +0x12505f8).

### C5l Resume 23: Surfaces FX (+0x43acd0), the three bytes, G7's size

**The extension's +0x268 is CSP's Surfaces FX object, not a tyre ini key.** Its maker is +0x43add0 (called per
car by the surfaces_fx.ini loader +0x439f90 and at car load by +0x7ecc50): it builds the object (8 B holder → 512 B,
first qword the car's extension) only when all hold:
- the global byte +0x27f8858 is set: +0x439f90 reads `surfaces_fx.ini [BASIC] ENABLED` (**default 0**, CSP ships
  `ENABLED=0`), and only when the flags object `[+0x2821078]+22` is 0 (else the byte stays 0);
- the car's tyres.ini `[HEADER] VERSION` ≥ 10;
- not `[_EXTENSION] DISALLOW_SURFACESFX` (true) in tyres.ini.
Otherwise nothing is made (car reset +0x58d330 calls the reset +0x4394b0 only when +0x268 is set).

Proven in process: with `surfaces_fx.ini` `[BASIC] ENABLED=1` in the run's `cfg/extension` (runner
`re/scratch/taskC5l/r23/q.sh`, `SFX=1`), VRC alpha 2026 (VERSION 10) takes G5's `map` branch on every call (400
steps: 1600 of 1600, 0 differ, the wet result taken from CSP); BDC S14 (VERSION 1) stays 0. tc_thermal is VERSION
10 too, so no new test car is needed: the switch is a CSP config, not a car key.

**Not ported (rule 32): about 12 KB of code, 2-3 sessions.** +0x43acd0 → +0x439130 (0x37c) per wheel: reloads
its parameters (+0x4363d0, 0xf74: tyres.ini `[FRONT]`/`[REAR]` or per compound `_SFX_*` keys and LUTs:
`_SFX_BASE_FORCE_MULT_K`, `_SFX_LOAD_MULT_K`, `_SFX_TREAD_*`, `_SFX_SIDE_*`, `_SFX_THREAD_LUT`, `_SFX_SLIP_LUT`,
`_SFX_LOAD_LUT`, `_SFX_ICE_*` ...) when the compound changes; two per-wheel byte counters (≤ 20) rise on surface
entries with byte 18 set (gravel force, +0x437600, 0xff0) or kind 7 / kind 8 without byte 18 (ice, +0x4385f0,
0xb38) and fall otherwise; writes the record's +0x2280 / +0x2284 + wheel, +0x21c0 + 4·wheel and +0x2260 + 4·wheel
(×0.99: G5's `smooth`). On Spa's tarmac only the falling path runs; the gravel and ice paths need a track with
such surfaces (none found yet). The port keeps `ContactCalls::map` (the wet result as given) and its one log line.

**The three bytes** (written by general.ini's loader +0x1402bd0 through +0x13fcbb0): section
`[PHYSICS_EXPERIMENTS_DONE]`, default **true**; the key's value counts only when `[+0x2821078]+22` and `+17` are 0
(else true):
| Byte | Key | G5 / row use |
|---|---|---|
| +0x2803214 | `TYRE_SHIFT_SURFACE_PROPERLY` | row 4's mode 2; the cast's noise done (rbp−0x6e) |
| +0x2803215 | `TYRE_SINE_ALTERS_NORMALS` | the sine normal (+0x69f060) |
| +0x2803216 | `TYRE_PERLIN_SURFACE_NOISE` | the kind −1 noise |

**G7 (+0x6a511d..+0x6a5c47): 551 instructions, 67 calls (64 direct to 41 targets, 3 through registers).** Most are std::string / small helpers;
the work: +0x69e640 (0x28d), +0x6a0290 (0xd1), +0x6a6940, +0xb102a0 (0x166), +0x14a6100 / +0x14a2120,
+0x72d200 (0x12d, 6 calls), +0xf4cd50 / +0xf4cb70, +0x887030 (0x4ba) and +0x886be0 (0x444); five RTTI
dynamic_casts (+0x1d93344 on 0x182767298 / 0x182767270), four import calls through 0x1827f97e8, 0x1827f97b8,
0x1827f97c0 and 0x1827f9780 (acs functions to be named), five vtable calls. About G5 + G6's size with ~4 KB of
callees: one session on its own; a likely split is at +0x6a57c0 (the first half the wheel's physics calls, the
second the casts and the two 1 KB calls), to be checked against the blocks.

### C5l Resume 24: G7 part 1, the step's end (`csp::tyre_finish`)

**G7 is +0x6a511d..+0x6a5c47** (G5 and G6 both arrive at +0x6a511d; +0x6a5c47 is the step's return). It is split
at +0x6a582b (the blocks' own seam, not +0x6a57c0): part 1 is +0x6a511d..+0x6a57a3 plus the common end's debug
write +0x6a5808..+0x6a582b, part 2 is +0x6a582b..+0x6a5c47. The four acs functions it calls through the import
table (named from CSP's hook installer +0x246650): +0x27f97e8 `Tyre::stepRotationMatrix`, +0x27f97b8
`Tyre::stepGrainBlister`, +0x27f97c0 `Tyre::stepFlatSpot`, +0x27f9780 `Tyre::step` (the original, called at
+0x6a57ae when the car has no extension; that path is acs's own step, already ported).

**Part 1 is ported and proven** (`csp::tyre_finish::finish`): acs's `Tyre::step` tail with CSP's changes:
- the torque: rolling resistance + electric torque + the record's +0x2270 (zeroed by G5/G6), then VERSION < 10
  adds radius × Fx, VERSION ≥ 10 takes t+0x854 off;
- the brake: with +0x2803206 set and no cosmic wheel, a brake that stops the wheel never turns it backwards (the
  torque is cut to what reaches 0 in dt); else acs's brake by the speed's sign; the brake used goes to the record's
  +0x2120; a torque not finite becomes 0;
- driven wheels: acs's lock test (+0x6a0290 is acs's test, now `tyre::stays_locked`), the old speed kept, no
  integration here; t+0x53c (not 0, not NaN) unlocks, is added to the torque and becomes 0 or FLT_MIN (car
  +0x3d94 > +0x3e28 → 0);
- other wheels: +0x69e640 (lock test + `angular_speed_tail` with CSP's form; a cosmic suspension's own speed is
  taken as given, logged), the extension's +0x308 speed override (logged), `stepRotationMatrix`;
- below 10 the hub speed scales the slip factor t+0x310; then row 10 (+0x8c9760), the thermal hook +0x6a6940;
- the pressure: CSP's air pressure (+0xb102a0, kPa → psi ×0.145038), a gas law on the core temperature over the
  air's (+273.15), a volume term from the tyre's loaded radius (0.8145062 × width², the record's +0x20 object's
  +0x188 per axle) and the axle's volume holder (none 1, a constant, or a curve at the record's |+0x6b0|, +0x2b0),
  then the +0x308 pressure override (logged);
- `stepGrainBlister`, `stepFlatSpot`, the debug data (+0x174/+0x17c per axle, +0x2460 per wheel, when the
  extension's +0xb0 is 0), seven step locals back to the Tyre, the slip angle in degrees to debug +0x194.

Proof (in process only): break kind `J` (`tools/csp_oracle/src/finish.rs`, 21 breaks: the start, each call site
and return, the end at +0x6a582b), runner `re/scratch/taskC5l/r24/x.sh`: every call of three 4000-step Spa laps
(BDC S14, VRC alpha 2026, TC=1 tc_thermal), natural and with `CSP_ORACLE_FINISH=1` (step % 12 forces: brakes limit
off, a 5000 brake, an infinite torque, driven flipped, t+0x53c = 5 (every other time with the car's +0x3d94 above
+0x3e28) and NaN, locked, no debug, the record's +0x238 = 1, a constant volume holder, none): **6 × 16000 calls, 0
differ** on every Tyre field, the record's two values, the debug data and the Tyre at each call. Reached: every
branch but four, each logged `unproven:` in the port: the cosmic suspension (no car has one; the cosmic suspension
is not ported anywhere), the +0x308 speed and pressure overrides (nothing known makes the object), the volume
curve (no car's holder has one). Notes: +0x6a542f is both the rotation call's return and the driven path's jump
target; the thermal model reads the extension's +0xb0 and the record's +0x238 and +0x20 object, so those forces are
put after it.

**Part 2 (+0x6a582b..+0x6a5c47), ported in Resume 25 (below):** when the suspension type (+0x36) is not 1 or 3:
a torque from the suspension's vectors (vtable calls +0xa8, +8, +0x38; a matrix product of +8's result scaled by
t+0x2fc and then t+0x1c, crossed (+0x2be0a0) with +0x38's: it reads as the wheel's gyroscopic torque), written to the extension's +0x498 per wheel and given to the suspension (vtable +0x20; fronts scaled by 1);
for cosmic suspensions the extension's +0x1c0 splits it (+0x887da0); wheel 0 also +0x886be0 / +0x887030 into the
extension's +0x320 (+0xe48/+0xf44/+0xf48); then the debug data's +0x184 and +0x22d0 and t+0x3a0.

**The two flag bytes** (the flags object `[+0x2821078]`, made at +0x124f951 from race.ini): +22 is race.ini
`[REMOTE] ACTIVE` (written at +0x1250427), +17 is `[SPECIAL_EVENT] GUID` not zero (written at +0x12505f8). Either
set makes every `[PHYSICS_EXPERIMENTS_DONE]` key true (the three bytes and +0x2803206) and keeps
`surfaces_fx.ini` off. In the wiring plan's list.

**+0x2803206** is general.ini `[PHYSICS_EXPERIMENTS_DONE]` `SLIDING_FIX` (its own byte +0x2803204) or
`BRAKES_LIMIT` (written at +0x1403f3e through the reader +0x13fcbb0, default true).

### C5l Resume 25: G7 part 2 and part 1's four branches

**Part 1's four branches, from the reader side** (each now reached and compared; test cars in
`tools/csp_oracle/testcars.py`, built by `python tools/csp_oracle/testcars.py tc_tester tc_cosmic`):
- **The volume curve** (+0x14a6100): the holder is the record's +0x20 object (the current compound) +0x190 + 8·axle,
  tyres.ini `PRESSURE_GAIN_MAP` of the compound `[COMPOUND_DEFAULT] INDEX` picks (tc_thermal set it on compound 0,
  its default is 1). `tc_tester`: `[FRONT_1]` an inline 2D table, `[REAR_1]` `tc_grip.2Dlut`.
- **The +0x308 object is CSP's tyre tester** (+0x45f0f0, 0x518 bytes, ctor +0x45ed30): the extension maker
  (+0x7ecab7) makes it only when the byte +0x27f9497 is set (at +0x1152462, "Initializing offline race", which
  csp_oracle never runs) and the car's data has `tyre_tester.ini` (else null; its section and key names are
  XOR-obfuscated; it reads `tyre_test_info.ini` `[PARAMS]` HUB_MOVING, USE_ANG_VEL, OVERRIDE_STATE). Its on-flag
  (+8, zeroed by the maker) is written by no ini or loader found (only "TyreTesterForm", a profiler label): it is
  the tester's UI. `tc_tester` has an empty `data/tyre_tester.ini`; force 12 calls CSP's own maker
  `+0x45f0f0(ext, ext+0x28)` when null and sets +8 with +0x398 / +0x39a / +0x39c / none in turn.
- **The cosmic term**: suspensions.ini `TYPE=COSMIC` (type 5), and its +0x78 flag is `[COSMIC] ENABLE_WHEEL_BODIES=1`
  (set at +0x8752b2 in the cosmic loader +0x873d80; name decoded from the XOR table, decoder +0x896bb0). VRC alpha
  2026 is cosmic without it. `tc_cosmic` = VRC alpha 2026 with the key: its wheel speeds go NaN at once (wheel
  bodies explode), still compared bit for bit. The cosmic suspension's own wheel speed (+0x69e640) stays taken as
  given (the cosmic suspension is not ported: C8's list).

**Part 2** (+0x6a582b..+0x6a5bda; +0x6a5bda on is a local's destructor, the stack cookie and the epilogue),
`csp::tyre_finish::torque`: nothing when t+0x640 or the extension is null; when the wheel's object in the
extension's +0x338 (made by +0x6f06d0 when the record's +0x2280 + wheel byte is set) exists it goes to t+0x3a0 and
nothing else runs. Suspension type +0x36 1 or 3: only the debug travel. Else: vtable +0xa8 (the steer basis; the
axis vector is kept), +8 (matrix: row 0 normalised, +0x2be110), +0x38 (hub angular speed); v = t+0x1c ·
-(t+0x2fc · -row) (+0x2bbaf0 scalar first, +0x2be380 negate), torque = v × ω (+0x2be0a0), written to the extension's
+0x498 + 12·wheel. Not cosmic: vtable +0x20 (addTorque; fronts scaled by 1). Cosmic: with wheel bodies nothing;
fronts with the extension's +0x1c0 object: x = |car+0x3e34 / e+0x74| clamped to [0, 1] (NaN 0, +0x35fe80),
part = (1 − x)·e+0x70, addTorque(torque·(1 − part)) and +0x887da0(torque·part) on the cosmic suspension (cast
+0x1d93344); else addTorque(torque). Cosmic wheel 0: +0x886be0's first float to the extension's +0x320 object
+0xe48, +0x887030's two to +0xf44 (·π/180) and +0xf48. Debug on (extension +0xb0 = 0): the debug data's
+0x184 + 4w = axis · torque, +0x22d0 + 4w = vtable +0x48's travel.

**NaN rules**: CSP's products and sums keep their operand order, and x86 gives a NaN result the first NaN
operand's bits (quietened), else the default NaN (sign set). LLVM swaps a product's operands and folds -(k·-x)
into k·x, so `black_box` was not enough: part 2's maths go through `mul`/`add`/`sub` that spell the x86 rule out
(also right on ARM). tc_cosmic's NaN wheels found this (294 of 800 differed before).

Proof (in process only): break kind `J` now 32 breaks (part 2: the start at +0x6a582b, ten call returns
+0x6a58b8 .. +0x6a5bab, the end +0x6a5bda; `torque_start`/`torque_call`/`torque_end` in
`tools/csp_oracle/src/finish.rs`), runner `re/scratch/taskC5l/r25/x.sh`: five 4000-step Spa laps (BDC S14, VRC
alpha 2026, TC=1 tc_thermal, tc_tester, tc_cosmic), natural and with `CSP_ORACLE_FINISH=1` (part 1 step % 13, part
2 step % 5: 1 a held object, 2 no debug, 3 a fake +0x1c0 split, 4 type 1/3 made 0): **10 × 16000 calls, 0 differ**
in both parts on every Tyre field, every write (+0x498, +0x320's three, the debug data) and every call's
argument. Part 1's four branches: volume curve 16000 (tc_tester), speed and pressure override 1228 each (forced,
tc_tester), cosmic 16000 (tc_cosmic). Part 2: type 1/3 on BDC S14, tc_thermal and tc_tester (every installed
non-cosmic car: their +0x36 is 1 even with DWB all round, so +0x36 is not the ini TYPE), cosmic split 8000 and
whole 8000 and wheel 0 4000 (VRC alpha 2026, its +0x1c0 is set), wheel bodies 16000 (tc_cosmic), held / no debug
/ plain (fronts 1600) forced. Not reached: "no car" (t+0x640 or the extension null: G7 runs only with the
extension, a plain return).

**Row 8 survey (static only).** addTyreForcesV10 +0x6a84a0 is 1964 instructions with 46 calls: 16 through
vtables, +0x69ed60 ×6 and +0x69ec90 ×3 (curve lookups on the compound's +0x60 / +0xe0 vectors, flag +0x1c9, ~20
instructions each), +0x1da9df0 ×3 (a jump to the CRT's +0x1dd2000, not named yet), getCorrectedD +0x69ee20
(ported, `csp::tyre_d`), the load curve +0x8cdb60 (ported), SCTM::solve +0x68fd60 (932 instructions to its first
return), +0x69f870 (476), +0x8cb850 (629), stepDirtyLevel +0x6a65e0 (138), the acos
helper +0x6a8380, CSP's sinf / atanf / expf / powf (ported, `rustyac_math::csp`), and +0xf4c6f0 / +0xf4ca00 / +0xf4cb70
(not named) and the stack-cookie check +0x181a620. The layered thermal +0x8eed90 (0x8cd) is separate. About
2-3 sessions as Resume 14 sized it: +0x6a84a0's body, then SCTM::solve, +0x69f870 and +0x8cb850.

### C5l Resume 26: row 8 is not reached in a race

**Fresh area's pass**: `run_all.sh --quick fresh` alone, 67 cases, 67 identical (25m46s), in the shared record.

**Row 8 (+0x6a84a0) has one caller, and a race never gets there.** Its only call is in +0x6a8410, CSP's detour of
acs `Tyre::addTyreForcesV10` (hook table entry made at +0x2477f6; the original's slot +0x27f9760). acs calls
addTyreForcesV10 only from `Tyre::step` (call site 0x140283f94), and CSP detours `Tyre::step` to the record step
+0x6a0570, which runs acs's original step (slot +0x27f9780, the call at +0x6a57b7) only when +0xf2f660(car+0x3e9c)
finds no extension for the car. The V10 detour looks the extension up in the same table by t+0x654 (written by CSP's
Tyre constructor detour at +0x69df9d: the loading car's index, -1 without one) and hands over to acs's original
when there is none. So row 8 runs only when the two lookups disagree: a Tyre with no car (t+0x640 null) but a car
index. Measured: plain breaks at +0x6a8410 / +0x6a57ae / +0x6a0570 on BDC S14 (100 steps): the record step 400 times,
the fallback and the detour never; the row 8 callee breaks (below) never ran on BDC S14 and VRC alpha 2026 (4000
steps each) or abarth500 (400). +0x69f870, +0x8cb850 and the wet grip +0x8cc4c0 have no caller but row 8 (SCTM::solve
+0x68fd60 also has +0x69100e). Port nothing of it unless Super wants that case.

**The callees, named** (ported with a break kind `W` for the camber, the static DY/DX and the dirt hook, then left
out: unreachable code is not committed; the code is kept as patches in `re/scratch/taskC5l/r26/row8_pieces.patch`
and `asinf.patch`):
- +0x6a8380: CSP's `ks_calc_camber_rad`, with the record set (TLS +0x188) `-asinf((a.y·b.y + a.x·b.x) + a.z·b.z)` of
  t+0x400 and t+0x3a8, -π/2 at ±1 or NaN; without it acs's own. Its `asinf` (+0x1e2f1b0, FMA3 body +0x1e2fc60) is
  the UCRT's, not MSVCR120's: 493354 of 2^32 inputs differ from `pure::asinf`, 0 from the UCRT; a port with the
  rational part, the transform's c and p − q, and the small path's u·y + y fused matched all 2^32
  (`CSP_ORACLE_MATHS=csp`).
- +0x1da9df0: a jump to the CRT's `_fdtest` (+0x1dd2000; above 0 = an infinity or a NaN): the force is zeroed then.
- +0x69ed60 / +0x69ec90: SCTM getStaticDY / getStaticDX on the Tyre's SCTM at t+0x660 (not the compound, as the
  Resume 25 survey said): the curve at +0x40 / +0xc0 when its values (+0x60 / +0xe0) are not empty (+0x1c9: the
  cubic spline, else `Curve::getValue` with the thread-local scale), else `powf(load, +0xc) · +8 / load` (+0x14,
  +0x10 for DX), 0 at a load of 0 or NaN. The same curve code as `csp::tyre_d`.
- +0x6a65e0: CSP's `Tyre::stepDirtyLevel` detour: acs's own step, then with the extension's +0x210 object: VERSION
  < 10 and a car and the object's +0x2280 + wheel: Fy, Fx / the grip (+0x2814e40 → +0x198 → +0x128); the wet grip
  +0x8cc4c0 (rain: puddle depth, aquaplaning; 259 lines); the extension's +0xb4: a factor `((0.025 − w²·2.4414063e-5)
  − ((1 − g)·0.5 − w²(1 − g)·2^-11))·(1 − (1/(e + 1))²) + 1` (w = +0x2814e40's +0x104, e = expf((t+0x62c − 1.7)·−3.3))
  on Fy, Fx, t+0x31c, t+0x320 (and the debug data +0x264 + 4w); the per-wheel factors +0x21c0 · +0x21d0 / +0x21d4;
  then t+0x5a4 bit 2: Fx, Fy, Mz · 1e-4, else t+0x41a: · (1 − b/255).
- +0xf4ca00 / +0xf4c6f0 / +0xf4cb70: the debug point drawer (row 8's static friction block): renderer phase.
- Row 8's second argument is the extension (r12 in the record step), not the record.

**NaN rules on every target**: `tyre_finish::tests::torque_nans_as_csp` feeds part 2 inputs captured from CSP on
tc_cosmic, forced (`CSP_ORACLE_FINISH=1`; natural laps have no NaN; `CSP_ORACLE_NAN=1` prints the calls with a NaN
in CSP's answer) and asserts CSP's answer bits (NaN signs from the operand order), so `cargo test` holds the x86
rules on Linux, Mac and wasm. Checked: with the rule taken out the test fails in a release build.

### C5l Resume 27: SCTM::solve is on the wiring's path

**+0x69100e is in CSP's detour of acs `SCTM::solve`, and a race reaches it on every extended car.** The detour
(+0x690f70, registered by +0x2405f0 as "SCTM::solve", original kept at +0x27f9568) finds the car's extension (the
+0x2817d90 → +0xe0 object, else the table +0x28213f0 by t+0x654) and, when its +0x318 and +0x210 are set, calls
CSP's own solve body +0x68fd60 from +0x69100e instead of acs's (0x14044bc20). Its one acs caller is
`Tyre::addTyreForces` (call at 0x14027e904, tyre.cpp:851), which G5 calls. Measured with plain breaks, 100 steps:
BDC S14 396 detour calls and 396 bodies (4 wheels, steps 1-99), RSS 3 400 bodies, ks_ferrari_f2004 400 detour
calls and no body (no extension: acs's own solve). So SCTM::solve belongs to the wiring, not to row 8: the port's
`tyre::sctm` (acs's) answers for extended cars until CSP's body is ported.

Size: the body is ~930 instructions (acs's is ~300). Its callees: +0x68fc60 (58), +0x68f640 (105), +0x68f820
(211), +0x68f390 (131), +0x8cd7a0 (110), +0x8cd610 (82), +0x8cdbe0 (32), +0x14a3780 (75), +0x14a55e0 (674),
+0x1db47a0 (788, called 9 times: a UCRT maths function, not identified yet); already ported: +0x8cdb60 (load curve,
`csp::tyre_contact`), +0x8cae80 (`csp::tyre_slip`), +0x14a6100 (`csp::tyre_finish`), +0x1dc7c90 (UCRT maths,
`csp::tyre_cast`), +0x72d200 (debug app data, no physics). It reads the extended object's +0x2048/+0x204c and
the Tyre's +0x6ec, +0x730..+0x738 among others. About 2 sessions: one to port it with an oracle kind on the
body's entry/return, one to prove it on the 19 extended cars.

**Row 8 entry count on every CSP row** (`csp.sh`): `CSP_ORACLE_BREAK=587cc0f,6a84a0`; a plain break at row 8's
entry (only the V10 detour past its hand-back calls it) writes a breaks.txt line per entry; the row says
"row 8 entries: N" and is DIFFERENT when N is not 0.

**CSP's `getPhysicsState` hook (+0x590220, registered over acs `Car::getPhysicsState`)**, what it writes:
- Path A, when +0x58daf0 finds an override object for the car (not in a plain race): the state comes from that
  object's own copy (pose, velocities, `acc_g`, `ground_plane` +0x774, wheel speeds +0x24c), with a blend timer.
- Path B (the race): keeps the buffer's OLD wheel speeds (+0x24c..+0x258) and +0x25c..+0x264, calls acs's
  `getPhysicsState` (car+0x3d94 set to car+0x3e28 + 1 for the call while car+0x3db4 bit 0x10000 and
  car+0x3e90 < 0.1), then +0x1111d20 (148 instructions: a plane from the four Tyres car+0xf10/+0x1768/+0x1fc0/
  +0x2818 into `ground_plane` +0x774..+0x780), state+0xb6c = car+0x150, state+0x7d4 bits 0x40/0x400 from
  car+0x3db4 bits 0x200000/0x20000; then
  - `wheel_angular_speed[i] = old + (new − old) · 0.25` (old = what the caller's buffer held: the oracle's states
    buffer, so a view value; step 1 = 0.25 × the port's, as Resume A2 saw);
  - +0x25c..+0x264 the same with 0.02 when car+0x3db4 bit 4 and the byte +0x280334a is 0; car+0x174 × (+0xf2dec0)+0x60
    into +0x25c when bit 0x400000;
  - `acc_g ·= max(2·car+0x3e90 − 1, 0)` while car+0x3e90 < 1 (the first second);
  - `ground_plane = (0, −1, 0, −1e25)` when any Tyre's +0x10ca byte is 0xff (no surface under it);
  - +0xb4c = 0 under two global switches; the extension's +0x258/+0x250 objects get the state (+0x84dd70) when
    car+0x3db4 bit 0x80; the rest (+0x151d2e0, +0x2827768.., +0x2828f68..) are CSP's frame statistics.
  `normalized_spline_position` and `ride_height` are not written here; they differ through acs's own code on
  CSP's inputs (car+0x3d94 during the call, CSP's plane). Not ported (estimate over 2 hours: the plane function,
  the old-buffer rule in the port's state record, the spline/ride-height follow-up and the oracle side to unmask
  five members, about 0.5-1 session). The hook writes the state buffer only (car+0x3d94 is put back), so no
  compared member shows the wheel-speed low-pass; `wheel_angular_speed` stays masked as a view value.

### C5l Resume 28: the inventory, SCTM::solve's callees, row 8 proven in a race

**Row 8 is reached.** Resume 26's "row 8 (+0x6a84a0) never runs in a race" is wrong: the fresh quick run
(csp 79 cases, 2 DIFFERENT) failed `rss_formula_rss_3_v6_2026 lap` (row 8 entered 16000 times in 4000 steps)
and `tc_thermal lap` (15881); the inventory trace below sees it on VRC alpha 2026, tc_thermal, tc_tester and
tc_cosmic every step (400 calls in 100 steps), not on BDC S14. Those cars enter CSP's SCTM::solve body
(+0x68fd60) from row 8; BDC S14 enters it through the detour +0x690f70 (Resume 27). Resume 26's kind `W` had
never run: row 7's return kind is `W` too and its branch comes first, so row 8's breaks went to
`contact::leave`. Row 8's oracle is kind `%` now. Proof: the camber (+0x6a8380), static DY/DX (+0x69ed60 /
+0x69ec90) and the stepDirtyLevel hook (+0x6a65e0), five 4000-step laps (BDC S14 dirt only; VRC, tc_thermal,
tc_tester, tc_cosmic all four), 0 differ: VRC camber 16000, static DY 32456, DX 16456 (spline curve), dirt
16000; tc_thermal 15881 / 33240 / 17359 (power law, load 0 or NaN 2814). Forced on tc_thermal (1000 steps,
`CSP_ORACLE_ROW8=`): cam_one, cam_nan (±1 / NaN 4000), s_zero, s_nan, s_power, s_curve, s_spline, s_tagged,
d_wet, d_flag, d_41a, all 0 differ. Not reached even forced: the dirt hook's divided grip (`d_2280` sets the byte
but t+0x58 is 10 or more by then), kept `unproven:` with its log line. The unproven marks on `camber`,
`static_d` and `step_dirty_level` are gone.

**SCTM::solve's callees** (`csp::sctm`, oracle kind `Z`, `tools/csp_oracle/src/sctm.rs`), each against CSP's
own at its return, bit for bit:

| callee | port | 300 steps natural, five cars | forced (`CSP_ORACLE_SCTM=`, tc_thermal and tc_cosmic, 1000 steps) |
|---|---|---|---|
| +0x68fc60 | `lut_pair` | 2092-2208 calls, 0 differ | every run, 0 differ |
| +0x8cdbe0 (+0x8cdb60, +0x8cdaa0) | `d_blend` | 1046-1104, 0 | `d_power` (no curve values: the power law), 0 |
| +0x8cd610 | `falloff` | 0 calls (no car's +0x2048 is above 0) | `falloff`: CSP's function called on a made-up object at every +0x68fc60, 7704-7776 calls, 0 |
| +0x68f390 | `shape` | 3138-3312; below the peak on all, past it on VRC and the test cars | `shape_zero` (args 5/6 = ∞/0: the peak at 0), 3839-3889 at 0, 0 |
| +0x68f640 | `map_or_shape` | 2092-2208, no map | `map_const` (a holder with no table, -1.75), 0; the 2D table (tc_tester, Resume 30), 0 |
| +0x8cd7a0 | `relax` | 2092-2208, off | `relax_on` (+0x22b set, +0x22c clear), on and second 3834-3892, 0 |
| +0x68f820 | `camber_grip` | 1046-1104; closed form on S14/thermal/tester, curve on VRC/cosmic | `map_const`, 0; its 2D maps (tc_cosmic, Resume 30), 0 |

The 788-instruction maths function Resume 27 left unnamed (+0x1db47a0) is CSP's `powf`, ported and proven in
Resume 13 (`rustyac_math::csp::powf`). The body also calls CSP's `tanf` (+0x1dc8300, FMA3 switch +0x27f8710):
`rustyac_math::pure::tanf` equals it on all 2^32 inputs (`CSP_ORACLE_MATHS=csp --maths`, 0 differ; so does the UCRT's;
this PC takes CSP's FMA3 path, the other is not run). The body
itself (920 instructions in 4 chunks: per-axle LUTs from the extension's config, the combined slip
(|sy|^n + |sx|^n)^(1/n) with powf, camber with tanf, load sensitivity, the grip curves, relaxation state written
into the extension's +0x210 object, the 2D map and the trail) is not ported yet; notes in
`re/scratch/taskC5l/r28/sctm_body_notes.md`.

**The inventory.** Every CSP function an extended car's step reaches, from the running game: breakpoints at the
entry of every function in the closure of the tyre step (+0x6a0570), the record step (+0x5897d0), the SCTM
detour (+0x690f70) and all 1029 of CSP's hook targets in acs.exe (the 21 hit in the windows were roots), plus
every indirect call site in them (its target logged, hook trampolines followed to acs.exe); two passes (the second
adds the indirect targets hit), 4630 breakpoints, 110 steps per car on BDC S14, VRC alpha 2026, tc_thermal,
tc_tester and tc_cosmic, counted in steps 1-100 between the tyre step's entry and the car step's next instruction
(+0x58bcd3), and the record step's (+0x58b5f9). Hits are entries over 100 steps (400 = once per wheel per step).
Instructions count every .pdata chunk of the function. CSP's static CRT is left out except its maths (the rest is
memcpy, locks, new/delete). Indirect calls into hook trampolines (471714 over the five runs) all end in acs.exe:
`Curve::getCubicSplineValue` 429886, `Curve::getValue` 27206, `Suspension::getHubWorldMatrix` 13082,
`AeroMap::getCurrentLiftKG` / `DragKG` 550 each, `ksCalcCamberRAD` 440: acs's own code, already ported.
"ported" names the files under `crates/rustyac-physics/src/csp` (and `rustyac-math`'s `csp.rs`) that carry the
address; "proven" the oracle kinds that check it (`oracle main.rs` = a maths or contact check in main.rs).
Tooling: `re/scratch/taskC5l/r28/inv.py` (breaks / grow / table), `final.py` (chunks folded), `ported.py`,
`doc_table.py`; csp_oracle's `CSP_ORACLE_BREAK=@file`, `CSP_ORACLE_BREAK_LATE=1` (armed at step 0: 4630 breaks
through the track load take over 20 minutes), the `.` suffix (plain break at an rva ending in a kind letter) and
` -> target` on indirect calls.

| rva | what | instructions | hits S14 / VRC / thermal / tester / cosmic | ported (crates/rustyac-physics/src/csp, rustyac-math) | proven (oracle kind) | left |
|---|---|---|---|---|---|---|
| +0x2ba490 | std text conversion (3 chunks) | 94 (3 chunks) | 100 / 100 / 100 / 100 / 100 | - | - | no port |
| +0x2bace0 | std vector growth (operator new) | 29 | 591 / 13041 / 13012 / 612 / 13043 | - | oracle main.rs | no port |
| +0x307830 | 4x4 float matrix multiply in place (SSE; generic, reached only from the COSMIC step) | 68 | 0 / 4400 / 0 / 0 / 0 | - | - | port |
| +0x307e60 | matrix rotate by an angle (sinf/cosf; generic, reached only from the COSMIC step) | 212 | 0 / 8800 / 0 / 0 / 0 | - | - | port |
| +0x576770 | row 11 record step: body force | 29 | 100 / 100 / 100 / 100 / 100 | - | - | no port (shm export) |
| +0x5767e0 | row 11 record step: body torque | 29 | 100 / 100 / 100 / 100 / 100 | - | - | no port (shm export) |
| +0x588cd0 | row 11 record step body | 595 | 100 / 100 / 100 / 100 / 100 | - | - | no port (shm export) |
| +0x5897d0 | see collider.rs | 935 | 100 / 100 / 100 / 100 / 100 | collider.rs | oracle main.rs | done |
| +0x692530 | record step's debug readout (reads its Sim only) | 154 (7 chunks) | 800 / 800 / 800 / 800 / 800 | - | oracle main.rs | no port |
| +0x72d200 | see tyre_contact.rs | 59 | 5818 / 10076 / 9384 / 6984 / 10067 | tyre_contact.rs, tyre_end.rs, tyre_rate.rs | %, E, J, X | done |
| +0x763070 | row 11 record step | 118 (3 chunks) | 100 / 100 / 100 / 100 / 100 | - | - | no port (shm export) |
| +0x8354b0 | CSP's engine maps and fuel flow step (`__EXT_ENGINEMAP_UP`, "Engine Map", "Fuel flow (kg/hr): "; the controls button +0x13b87c0, LUTs) | 528 | 0 / 100 / 0 / 0 / 100 | - | - | port |
| +0x8874f0 | `cphys::cphys_suspension_cosmic` vtable +0x22d4370 slot 1: the COSMIC suspension's step (calls +0x307830/+0x307e60) | 314 (3 chunks) | 0 / 4400 / 0 / 0 / 3600 | - | - | port |
| +0x91b5e0 | see csp_core.rs | 64 | 100 / 100 / 100 / 100 / 100 | csp_core.rs | - | done |
| +0x9347a0 | see csp_core.rs | 39 | 200 / 200 / 200 / 200 / 200 | csp_core.rs | core | done |
| +0x934ec0 | see csp_core.rs | 42 | 1400 / 1400 / 1400 / 1400 / 1400 | csp_core.rs | core | done |
| +0x934f90 | csp_core point transform (doubles) | 42 | 100 / 100 / 100 / 100 / 100 | core_body.rs | + (R30) | done |
| +0x936db0 | see csp_core.rs | 26 | 100 / 100 / 100 / 100 / 100 | csp_core.rs | core | done |
| +0x937620 | see csp_core.rs | 43 (3 chunks) | 3000 / 1600 / 4200 / 3800 / 1400 | csp_core.rs | core | done |
| +0x118a080 | extension lookup by car+0x3e9c, then (acs + tyre step) | 54 | 2000 / 0 / 3200 / 2800 / 0 | hub_camber.rs | + (R30, block forced) | done |
| +0x13b87c0 | controls button state (the Lua host's hooked key) | 31 (3 chunks) | 0 / 100 / 0 / 0 / 100 | - | - | input, no physics |
| +0x142b2a0 | row 11 record step | 73 | 100 / 100 / 100 / 100 / 100 | - | - | no port (shm export) |
| +0x14a2120 | see lut.rs | 51 | 800 / 1000 / 800 / 800 / 1000 | lut.rs, tyre_finish.rs, tyre_rate.rs | - | done |
| +0x14a3780 | lut::segment (inline in csp::lut) | 73 (3 chunks) | 0 / 1700 / 0 / 0 / 1700 | lut.rs, tyre_rate.rs | - | done |
| +0x15d0810 | record step: name to UTF-8 (WideCharToMultiByte) | 126 | 100 / 100 / 100 / 100 / 100 | - | - | no port |
| +0x1dc75f0 | see csp.rs | 97 | 60800 / 50400 / 60800 / 60800 / 41600 | csp.rs, tyre_cast.rs | oracle main.rs | done |
| +0x1dc7c90 | see csp.rs | 172 | 708 / 10500 / 1855 / 1857 / 1695 | csp.rs, tyre_cast.rs | oracle main.rs | done |
| +0x2b94f0 | std copy (memcpy) | 56 | 0 / 1600 / 1600 / 0 / 1600 | - | - | no port |
| +0x2bad90 | std copy (memcpy) | 46 (3 chunks) | 0 / 1200 / 1200 / 0 / 1200 | - | - | no port |
| +0x2bafe0 | std allocation | 30 | 0 / 12400 / 12400 / 0 / 12400 | - | - | no port |
| +0x2bbcf0 | virtual getter glue (vtable +0x58) | 12 | 300 / 300 / 300 / 300 / 300 | - | - | done (with +0x6a0570) |
| +0x2bbd30 | virtual getter glue (vtable +0x68) | 12 | 800 / 800 / 800 / 800 / 800 | - | - | done (with +0x6a0570) |
| +0x2be0a0 | see tyre_end.rs | 26 | 10400 / 7600 / 10400 / 10400 / 7600 | tyre_end.rs, tyre_finish.rs, tyre_grid.rs | - | done |
| +0x2c60e0 | CSP's callback list (empty without scripts) | 21 | 400 / 400 / 400 / 400 / 400 | - | oracle main.rs | done (with +0x6a0570) |
| +0x2c85f0 | callback list glue | 17 | 400 / 400 / 400 / 400 / 400 | - | - | done (with +0x6a0570) |
| +0x2cad10 | std allocation | 33 | 0 / 1200 / 1200 / 0 / 1200 | - | - | no port |
| +0x2e4370 | std vector reserve | 11 | 491 / 538 / 509 / 509 / 540 | - | - | no port |
| +0x334eb0 | row 10 tail | 48 (3 chunks) | 0 / 400 / 400 / 0 / 400 | - | - | port |
| +0x5ad600 | CSP's Curve::getCubicSplineValue path (clamped spline) | 25 | 0 / 258 / 0 / 0 / 255 | - | - | port |
| +0x5ad680 | CSP's Curve::getValue hook (linear, TLS tag) | 26 | 1200 / 1716 / 1200 / 1600 / 1710 | tyre_d.rs | D (R30: linear) | done |
| +0x67e0d0 | air glue (calls +0xb10410) | 43 | 0 / 400 / 400 / 0 / 400 | - | - | with its caller |
| +0x68fd60 | CSP's SCTM::solve body (`csp::sctm::solve`, Resume 29) | 920 (4 chunks) | 400 / 400 / 400 / 400 / 400 | sctm.rs | D, Z, ^ | done |
| +0x690f70 | CSP's SCTM::solve detour (S14; the others enter the body from row 8; `csp::sctm::detour`) | 49 | 400 / 0 / 0 / 0 / 0 | sctm.rs | ^ | done |
| +0x69e640 | see tyre_finish.rs | 136 | 200 / 200 / 200 / 200 / 200 | tyre_finish.rs | J | done |
| +0x69ec90 | see tyre_d.rs | 53 | 0 / 466 / 537 / 531 / 504 | tyre_d.rs | %, oracle main.rs | done |
| +0x69ed60 | see tyre_d.rs | 53 | 0 / 866 / 937 / 931 / 904 | tyre_d.rs | %, oracle main.rs | done |
| +0x69ee20 | see tyre_contact.rs | 53 (3 chunks) | 400 / 800 / 800 / 800 / 800 | tyre_contact.rs, tyre_d.rs | D, oracle main.rs | done |
| +0x69f870 | row 8 callee (owed, Resume 26) | 472 (8 chunks) | 0 / 400 / 400 / 400 / 400 | tyre_forces.rs | - | port |
| +0x6a0570 | see collider.rs | 4302 | 400 / 400 / 400 / 400 / 400 | collider.rs, tyre_end.rs, tyre_finish.rs, tyre_frame.rs, tyre_grid.rs, tyre_post.rs, tyre_proc.rs, tyre_rate.rs | D, oracle main.rs | done |
| +0x6a5c50 | see tyre_cast.rs | 561 | 491 / 538 / 509 / 509 / 540 | tyre_cast.rs, tyre_grid.rs, tyre_post.rs, tyre_proc.rs | C/R, oracle main.rs | done |
| +0x6a65e0 | see tyre_forces.rs | 156 (5 chunks) | 400 / 400 / 400 / 400 / 400 | tyre_forces.rs | %, oracle main.rs | done |
| +0x6a70c0 | see tyre_contact.rs | 47 | 400 / 400 / 400 / 400 / 400 | tyre_contact.rs, tyre_end.rs | - | done |
| +0x6a7190 | see tyre_contact.rs | 898 | 400 / 400 / 400 / 400 / 400 | tyre_contact.rs | contact | done |
| +0x6a8380 | see tyre_forces.rs | 28 | 400 / 400 / 400 / 400 / 400 | tyre_forces.rs | %, oracle main.rs | done |
| +0x6a8410 | see tyre_end.rs | 32 | 0 / 400 / 400 / 400 / 400 | tyre_end.rs | - | done |
| +0x6a84a0 | row 8 body (CSP's addTyreForcesV10): callees proven (kind %), body not | 1958 | 0 / 400 / 400 / 400 / 400 | tyre_forces.rs | % | port |
| +0x6aabf0 | see tyre_d.rs | 74 | 800 / 95600 / 400 / 400 / 95600 | tyre_d.rs, tyre_proc.rs | D, E, oracle main.rs | done |
| +0x6aad30 | see tyre_d.rs | 74 | 400 / 95200 / 0 / 0 / 95200 | tyre_d.rs, tyre_proc.rs | D, E, oracle main.rs | done |
| +0x6ab050 | see tyre_grid.rs | 33 | 80000 / 54400 / 80000 / 80000 / 54400 | tyre_grid.rs | - | done |
| +0x6abef0 | see tyre_grid.rs | 138 | 491 / 538 / 509 / 509 / 540 | tyre_grid.rs | Y | done |
| +0x6ac0c0 | layered thermal vector copy (o+0x238 >= 4) | 78 (3 chunks) | 0 / 400 / 400 / 0 / 400 | - | - | port |
| +0x6aca80 | see tyre_grid.rs | 78 | 79600 / 54000 / 79600 / 79600 / 54000 | tyre_grid.rs | - | done |
| +0x6ad300 | CSP's TyreThermalModel::getCurrentCPTemp hook | 80 (3 chunks) | 800 / 134 / 46 / 821 / 240 | tyre_heat.rs | + (R30) | done |
| +0x6adb60 | CSP's TyreThermalModel::step hook | 80 (3 chunks) | 400 / 400 / 400 / 400 / 400 | tyre_heat.rs | + (R30) | done |
| +0x6ad790 | CSP's practical temperature (the step hook's +0xc8; missing from Resume 28's list; VRC not run) | 228 | 400 / 0 / 400 / 400 / 400 | tyre_heat.rs | + (R30, counts 1-3 forced) | done |
| +0x6adcc0 | row 10 tail (from acs+0x284ef5) | 143 (7 chunks) | 400 / 400 / 400 / 400 / 400 | tyre_heat.rs | + (R30) | done |
| +0x8f15d0 | setTemperature's layer fill (missing from Resume 28's list; VRC not run) | 54 | 0 / 0 / 1074 / 0 / 2800 | tyre_heat.rs | + (R30) | done |
| +0x6ae380 | CSP's TyreThermalModel::addThermalInput hook | 25 | 400 / 0 / 0 / 400 / 0 | tyre_heat.rs | + (R30) | done |
| +0x6ae3f0 | its body | 101 | 400 / 0 / 0 / 400 / 0 | tyre_heat.rs | + (R30, road code forced) | done |
| +0x6f06d0 | see tyre_proc.rs | 53 | 3 / 3 / 3 / 3 / 3 | tyre_proc.rs | X | done |
| +0x83f440 | row 10 tail | 49 | 0 / 400 / 400 / 0 / 400 | - | - | port |
| +0x83f500 | row 10 tail | 48 (3 chunks) | 0 / 400 / 400 / 0 / 400 | - | - | port |
| +0x83f5a0 | row 10 tail | 46 | 400 / 400 / 400 / 400 / 400 | - | - | no port (std fill, inside +0x8c97a0) |
| +0x84dc70 | pending suspension adjustment flush: car+0x1188 / +0x118c (flag +0x1190) into the front / rear suspension's per-type field (+0x84a030: type byte +0x36 1/2/4/5) | 29 | 0 / 100 / 0 / 0 / 100 | - | - | port |
| +0x886be0 | see tyre_finish.rs | 231 | 0 / 100 / 0 / 0 / 100 | tyre_finish.rs | - | done |
| +0x887030 | see tyre_finish.rs | 253 (5 chunks) | 0 / 100 / 0 / 0 / 100 | tyre_finish.rs | - | done |
| +0x887a50 | `cphys_suspension_cosmic` slot 3 | 113 (3 chunks) | 0 / 324 / 0 / 0 / 359 | - | - | port |
| +0x887c60 | `cphys_suspension_cosmic` slot 4 | 67 | 0 / 800 / 0 / 0 / 0 | - | - | port |
| +0x887db0 | `cphys_suspension_cosmic` slot 21 | 90 (3 chunks) | 0 / 3086 / 0 / 0 / 859 | - | - | port |
| +0x890960 | `cphys_suspension_cosmic` slot 24 | 415 (5 chunks) | 0 / 1462 / 0 / 0 / 0 | - | - | port |
| +0x891110 | COSMIC wheel body velocity relative to the hub (non-virtual; +0x78 ENABLE_WHEEL_BODIES; tc_cosmic only) | 69 | 0 / 0 / 0 / 0 / 200 | - | - | port |
| +0x8c8ff0 | see tyre_rate.rs | 91 | 400 / 400 / 400 / 400 / 400 | tyre_rate.rs | - | done |
| +0x8c9150 | see tyre_rate.rs | 29 | 400 / 400 / 400 / 400 / 400 | tyre_rate.rs | - | done |
| +0x8c9760 | see tyre_finish.rs | 11 | 400 / 400 / 400 / 400 / 400 | tyre_finish.rs | - | done |
| +0x8c97a0 | row 10 tail | 314 (9 chunks) | 400 / 400 / 400 / 400 / 400 | tyre_sectors.rs | ~ (R30) | done |
| +0x8ca8f0 | see tyre_proc.rs | 322 (3 chunks) | 0 / 47600 / 0 / 0 / 47600 | tyre_proc.rs | - | done |
| +0x8cae10 | see tyre_proc.rs | 23 | 0 / 47600 / 0 / 0 / 47600 | tyre_proc.rs | E | done |
| +0x8cae80 | see tyre_end.rs | 539 (9 chunks) | 308 / 258 / 291 / 291 / 255 | tyre_end.rs, tyre_slip.rs | D, X, oracle main.rs | done |
| +0x8cd9f0 | see sctm.rs | 47 | 616 / 2916 / 2982 / 2982 / 2910 | sctm.rs, tyre_contact.rs | - | done |
| +0x8cdb60 | see sctm.rs | 32 | 308 / 1458 / 1491 / 1491 / 1455 | sctm.rs, tyre_contact.rs | - | done |
| +0x91aac0 | see csp_ray.rs | 87 (5 chunks) | 491 / 538 / 509 / 509 / 540 | csp_ray.rs, tyre_cast.rs | C/R | done |
| +0x91af10 | see csp_core.rs | 43 | 1018 / 324 / 1119 / 1113 / 1019 | csp_core.rs | - | done |
| +0x91b510 | see csp_core.rs | 39 | 1418 / 6772 / 3038 / 3026 / 2318 | csp_core.rs | - | done |
| +0x91b740 | see csp_core.rs | 47 | 800 / 662 / 691 / 691 / 1170 | csp_core.rs | - | done |
| +0x91b840 | see csp_core.rs | 36 | 400 / 400 / 400 / 400 / 400 | csp_core.rs | - | done |
| +0x922390 | row 6 surface lookup per hit | 18 | 800 / 800 / 800 / 800 / 800 | - | - | no port (scene plumbing) |
| +0x9229f0 | row 6 surface lookup (thread cache) | 75 | 800 / 800 / 800 / 800 / 800 | - | C/R | no port (Core::embree_ready) |
| +0x922c00 | see csp_ray.rs | 1863 | 491 / 538 / 509 / 509 / 540 | csp_ray.rs | C/R | done |
| +0x933e30 | see csp_core.rs | 26 | 800 / 662 / 691 / 691 / 1170 | csp_core.rs | core | done |
| +0x936fc0 | see csp_core.rs | 20 | 1018 / 324 / 1119 / 1113 / 1019 | csp_core.rs | core | done |
| +0x937520 | see csp_core.rs | 26 | 400 / 400 / 400 / 400 / 400 | csp_core.rs | core | done |
| +0x9375a0 | see csp_core.rs | 26 | 1418 / 6772 / 3038 / 3026 / 2318 | csp_core.rs | core | done |
| +0xb0fcc0 | see air.rs | 308 (3 chunks) | 400 / 1600 / 1600 / 400 / 1600 | air.rs | oracle main.rs | done |
| +0xb102a0 | the air's pressure (named in tyre_finish.rs, not ported: Resume 39) | 77 | 400 / 400 / 400 / 400 / 400 | - | - | port |
| +0xb10410 | see air.rs | 82 | 0 / 400 / 400 / 0 / 400 | air.rs | oracle main.rs | done |
| +0xf32f00 | row 10 tail (post-step state) | 29 | 600 / 600 / 600 / 600 / 600 | - | oracle main.rs | no port (script context getter) |
| +0xf4c6f0 | profiler scope (QueryPerformanceCounter) | 82 (3 chunks) | 0 / 66 / 137 / 131 / 104 | - | - | no port |
| +0xf4ca00 | profiler scope begin | 72 | 600 / 666 / 737 / 731 / 704 | - | - | no port |
| +0xf4cb70 | profiler scope end | 79 | 600 / 666 / 737 / 731 / 704 | - | - | no port |
| +0x1150ae0 | see air.rs | 72 (4 chunks) | 400 / 1800 / 1600 / 400 / 1800 | air.rs | oracle main.rs | done |
| +0x14a6100 | see lua_natives.rs | 45 | 0 / 516 / 0 / 400 / 510 | lua_natives.rs, lut2d.rs, sctm.rs, tyre_finish.rs | Z | done |
| +0x1db47a0 | see csp.rs | 741 | 7560 / 22976 / 29629 / 12483 / 22491 | csp.rs | oracle main.rs | done |
| +0x1db8350 | see csp.rs | 61 | 3724 / 356661 / 207067 / 2898 / 356722 | csp.rs, tyre_cast.rs | oracle main.rs | done |
| +0x1dc8300 | CSP's tanf = rustyac_math::pure::tanf (2^32 inputs, this PC's FMA3 path) | 157 | 925 / 974 / 873 / 873 / 965 | - | oracle main.rs | done |

**Left, from this table only:** 7429 instructions to port in 44 functions (row 8's body 1958, SCTM::solve's
body 920, the extension objects VRC and tc_cosmic step (+0x8874f0 and its virtuals +0x887a50 / +0x887c60 /
+0x887db0 / +0x890960 / +0x891110, +0x307830 / +0x307e60, +0x8354b0, +0x84dc70) about 1900, row 11's record
step about 850, row 10's tail about 680, CSP's TyreThermalModel hooks (+0x6adb60 step, +0x6ad300
getCurrentCPTemp, +0x6ae380 / +0x6ae3f0 addThermalInput, +0x6ac0c0) about 360, CSP's Curve hooks +0x5ad600 /
+0x5ad680, the row 6 surface lookup +0x922390 / +0x9229f0, +0x118a080, +0x934f90, the detour, +0x69f870 and
105 instructions of glue); 812 instructions need no port (std containers, the profiler scopes,
the record step's debug readout and name conversion), 31 are the controls button. Names in "what" for unported
rows are from their callers, callees and imports, not from IDA (not connected this session); the extension
virtuals are unnamed. At the C5l rate so far (about 1200-1500 proven instructions a session) that is 5-6
sessions, then the wiring (1-2): **about 6-8 sessions**.

**Left after Resume 29** (SCTM::solve's body and detour done, 969 instructions): 6460 instructions in 42
functions by the count above (6565 with the glue in 35 rows by `who.py`). 1905 of them are the COSMIC
suspension and engine map rows, which only VRC alpha 2026 and tc_cosmic reach and which go with the COSMIC
port (C8). What BDC S14, tc_tester and tc_thermal need is 4635 (S14 alone 1939, tc_tester 4369,
tc_thermal 4509). At 1200-1500 instructions a session that is about 3-4 sessions, then the wiring (1-2):
**about 4-6 sessions** for the C5l cars.

### C5l Resume 29: the names, who needs what, SCTM::solve's body

**Names** (IDA on dwrite.dll 4305 with RTTI, `re/scratch/taskC5l/r29/rtti.py`): the "extension object"
+0x8874f0 and its virtuals +0x887a50 / +0x887c60 / +0x887db0 / +0x890960 are slots 1, 3, 4, 21 and 24 of
`cphys::cphys_suspension_cosmic` (vtable +0x22d4370): CSP's COSMIC suspension. +0x891110 is that class's
wheel body velocity relative to the hub (tc_cosmic sets `[COSMIC] ENABLE_WHEEL_BODIES=1`). +0x307830 /
+0x307e60 are a 4x4 matrix multiply and a rotate by an angle, reached only from the COSMIC step. +0x8354b0 is
CSP's engine maps and fuel flow step (`__EXT_ENGINEMAP_UP`, "Fuel flow (kg/hr): "), +0x84dc70 the flush of a
pending suspension adjustment (car+0x1188 / +0x118c) into the front and rear suspension's per-type field. The
inventory's "what" column has the names now.

**Who needs what.** VRC alpha 2026 and tc_cosmic have COSMIC suspensions, which the port refuses
(`car/chassis.rs`, csp.sh's `still_refused`): their eleven COSMIC / engine map rows (about 1900 instructions)
belong to the COSMIC port (C8, physics_config_and_api.md sizes it XL; see Resume 30), not to the C5l wiring. Unported rows
each car reaches (`re/scratch/taskC5l/r29/who.py`, the inventory's left = port or with its caller):

| car | functions | instructions | its own rows besides the all-five set |
|---|---|---|---|
| BDC S14 (and the other BDCs, RSS 2010/hybrid) | 24 | 2908 | detour +0x690f70, thermal input +0x6ae380 / +0x6ae3f0, +0x118a080 |
| tc_tester | 25 | 5289 | row 8 +0x6a84a0 (1958), +0x69f870 (472), the thermal input pair, +0x118a080 |
| tc_thermal | 28 | 5429 | row 8, +0x69f870, +0x118a080, the thermal hooks +0x6ac0c0 / +0x334eb0 / +0x67e0d0 / +0x83f440 / +0x83f500 |
| VRC alpha 2026 | 37 | 7236 | row 8, +0x69f870, the thermal hooks, COSMIC, engine maps |
| tc_cosmic | 34 | 6543 | as VRC, plus +0x891110 |

The all-five set is row 11 (+0x588cd0 and four small ones), the glue, SCTM::solve's body, CSP's thermal
model hooks +0x6ad300 / +0x6adb60 / +0x6adcc0, +0x5ad680, +0x83f5a0, +0x8c97a0, the row 6 surface lookup
+0x922390 / +0x9229f0, +0x934f90, +0xf32f00. **Order from now on:** BDC S14's set first (the smallest; the
first extended car to be IDENTICAL), then tc_tester (row 8 and +0x69f870), then tc_thermal (the five thermal
hooks), VRC and tc_cosmic with the COSMIC port.

**SCTM::solve's body and its detour** (`csp::sctm::solve`, `csp::sctm::detour`; oracle kind `^`,
`tools/csp_oracle/src/sctm.rs`). The body (+0x68fd60, 920 instructions) is the whole of CSP's tyre model
for one wheel: the max slips from the debug curves (ext+0xb0 == 0), camber into the slip angle, flag A's
slip from the +0x210 object (+0x2e0 / +0x2f0) once the contact patch moves faster than 1, the combined slip
with a load-shaped exponent (powf when SCTM's combined factor is not 2), DX / DY by load with the blister
term, the two `lut_pair`s and `camber_grip`, the falloff and +0x8cae80's slip pair, the two relaxations,
the peak slip `x5` (grip, wear, grain, pressure; the surface's +0x90 branch with cfg+0xe8's entry), the
two `map_or_shape`s and the shape or the cfg+0x208 map, the trail and the aligning torque. The oracle keeps
what the body writes before it reads at the entry, takes +0x8cae80's arguments and pair at its call
(+0x69061d / +0x690622), reads the rest at the return and compares the output, the SCTM's max slips and
the +0x210 object's fourteen words bit for bit. The detour (+0x690f70) check redoes its car lookup (the
thread's +0x4e0 Tyre, CSP's car list) at its entry and compares the choice with whether the body ran.

| run (4000 steps) | calls | differ | branches |
|---|---|---|---|
| BDC S14 natural / forced / airborne | 15996 each | 0 | detour body 15996, debug, slip ratio < 0 6213, zeroed early 120; forced: flag A (h > 1 11127), powf, falloff, the constant maps, the zero byte, relax on |
| VRC alpha 2026 natural / forced / airborne | 16000 each | 0 | e and the surface branch (count) 16000, flag A natural (h > 1 3231), powf natural |
| tc_thermal natural / forced (no `count`) / airborne | 15881 / 16000 / 15883 | 0 | e 15881 |
| tc_tester natural / forced / airborne | 15900 / 16000 / 15881 | 0 | debug off forced |
| tc_cosmic natural / forced / airborne | 16000 each | 0 | as VRC |
| ks_ferrari_f2004 (no extension), 1000 steps | detour 4000 | 0 | the detour hands back to acs's SCTM::solve |

Forced is `CSP_ORACLE_SOLVE=debug,flag_a,relax_on,power,map_const,count,falloff,zero`, airborne
`CSP_ORACLE_SOLVE=airborne`. `count` crashes tc_thermal in +0x8cae80 (the car has no per-count data to
read), so it ran without it; the count branch runs naturally on VRC and tc_cosmic. Not reached: the 2D map
table at cfg+0x208 (`SLIP_CURVE_X_MAP`; proven in Resume 30 on tc_tester). The first run
differed only in NaN sign bits on BDC S14's wheel 0 at spawn: LLVM turns the ±1 product into a negation
(xor of the sign bit) where CSP multiplies; the products use `tyre_finish`'s x86 `mul` now.

**tanf without FMA3.** CSP's tanf (+0x1dc8300) jumps to a second body (+0x1dc7fe0) when the flag
+0x27f8710 is 0 (a CPU without FMA3). `CSP_ORACLE_MATHS=tanf` with `--maths` runs both bodies over all
2^32 inputs against `rustyac_math::pure::tanf`: 0 differ on both (and 0 from the UCRT's): the port is right whichever body the CPU takes. **wasm:** clippy for wasm32-unknown-unknown
and wasm32-wasip1 (the repo sysroot) on `rustyac-physics` with `csp::sctm`: clean.

### C5l Resume 30: the 2D maps, C8, BDC S14's rows

**The 2D maps** (cfg+0x208 and the rest, `tools/csp_oracle/testcars.py`). The keys are tyres.ini's
`SLIP_CURVE_X_MAP` (cfg+0x208 + 8 per axle), `SLIP_CURVE_Y_MAP` (+0x218), `CAMBER_PRESSURE_LOAD_GAIN_LAT_MAP` (+0x268)
and `CAMBER_PRESSURE_LOAD_STRETCH_LAT_MAP` (+0x278) (`csp::tyre_compound`'s `MAPS`). tc_thermal had the slip maps,
but on `[FRONT]` while its default compound is `INDEX=1`, so no run reached them. Now tc_tester carries both slip
maps on its default compound (front an inline table and a file, rear a table whose first key's y is below 0, so the
signed branch runs) and tc_cosmic the two camber maps on its own (`INDEX=2`; the camber maps need the model's camber
curve, which only the VRC-based car has). 1000 steps each, natural:

| run | what ran | differ |
|---|---|---|
| kind `Z` tc_tester | `map_or_shape` table 3888, table signed 3884 | 0 of 7772 |
| kind `Z` tc_cosmic | `camber_grip` with the 2D maps (curve 3825) | 0 of 3825 |
| kind `^` tc_tester | `solve` map208 table 4000 | 0 of 4000 |
| kind `^` tc_cosmic | `solve` (map208 none) | 0 of 4000 |

The three `unproven:` markers and their log lines in `csp/sctm.rs` are gone.

**C8, the COSMIC suspension port** (survey only; not written yet; C7 is the test-car task, its coverage table and
`tc_all`, not a port):

- *Which installed cars have it* (`TYPE=COSMIC` in suspensions.ini, every non-Kunos car, packed ones unpacked with
  `tools/acd_extract.py`): `vrc_formula_alpha_2025_csp`, `vrc_formula_alpha_2026_csp`, `vrc_formula_beta_2024_csp`,
  COSMIC on both axles each; plus `tc_cosmic` (alpha 2026 with `[COSMIC] ENABLE_WHEEL_BODIES=1`).
  `vrc_rhp_showroom_model` has no physics data. The fourth car in csp.sh's `still_refused`, `urd_darche_992_23`, is
  not COSMIC by this survey (csp.sh's header: the other refusal is a car its maker encrypted for CSP).
- *What it needs outside the tyre step*: the car build (the cosmic loader +0x873d80, 60 KB with the XOR-decoded key
  names, decoder +0x896bb0; `car/chassis.rs` refuses the type today); the class `cphys::cphys_suspension_cosmic`
  (vtable +0x22d4370, 25 slots, about 43 KB of code: the step slot 1 +0x8874f0, +0x888df0 the 10 KB geometry solve
  with the matrix helpers +0x307830 / +0x307e60, +0x884070 11 KB and +0x88cbb0 15 KB which build its links and
  wheel bodies, slots 3/4/21/24, +0x891110 the wheel body velocity); the wheel bodies are ODE bodies and joints in
  the car's world, so the solver side is `csp_world` (ported, C5e) plus whatever joint types they use; CSP's engine
  maps / fuel flow (+0x8354b0) and the suspension adjustment flush (+0x84dc70) go with it, as the VRC cars reach them.
- *Size*: about 100 KB of code, maybe 25000 instructions (the loader's share is mostly key reads), so **XL, about
  10-15 sessions** at 1500-2500 instructions a session, more if the wheel bodies need joint types `csp_world` lacks.

**BDC S14's functions.** Every one of the 22 is placed (the inventory table above says which):

| rva | what it is | how |
|---|---|---|
| +0x8c97a0 (+0x83f5a0 a std fill inside it) | the tyre's contact sectors (count, weights, triples) | `csp::tyre_sectors`, kind `~`, 0 differ S14 / tc_tester / tc_cosmic |
| +0x6ae380 / +0x6ae3f0 | CSP's `TyreThermalModel::addThermalInput` hook | `csp::tyre_heat::add_thermal_input`, kind `+`, road code forced too |
| +0x6ad300 | `getCurrentCPTemp` hook | `csp::tyre_heat::cp_temp`, kind `+` (CSP's branch on tc_thermal) |
| +0x6adcc0 (+0x8f15d0) | `setTemperature` hook, its layer fill | `csp::tyre_heat::set_patches` / `fill_layers`, kind `+` |
| +0x6adb60 (+0x6ad790) | `step` hook, the practical temperature | `csp::tyre_heat::step_plan` / `step_grip` / `practical`, kind `+`, counts 1-3 forced |
| +0x118a080 | `Suspension::getHubWorldMatrix` hook (static camber + a block's degrees) | `csp::hub_camber`, kind `+`; no installed car has the block, so `CSP_ORACLE_HUB_DEG` forces one (2.5, -1.25: 32992 calls, 0 differ) |
| +0x934f90 | the body's R v in doubles | `csp::core_body::vector_to_world`, kind `+`, 0 differ on four cars |
| +0x5ad680 | CSP's `Curve::getValue` hook | already `csp::tyre_d::linear` (kind `D`) |
| +0x588cd0, +0x142b2a0, +0x763070, +0x576770, +0x5767e0 | CSP's shared-memory export (`cphys_data`, `ac_ier_mem`: readouts, kerb flags) | no port: it writes no physics state (a feature for the shm task) |
| +0x9229f0, +0x922390 | Embree scene getter (lazy build), a lazy singleton | no port: `Core::embree_ready` models it |
| +0xf32f00 | the script runner's car context getter | no port |
| +0x2bbcf0, +0x2bbd30, +0x2c60e0, +0x2c85f0 | virtual getter and callback-list glue | with +0x6a0570 (done) |

`who.py` (Resume 29's, with +0x68fd60 +0x690f70) before and after:

| car | before | after |
|---|---|---|
| BDC S14 | 22 functions, 1939 instructions | 0 |
| tc_tester | 24, 4369 | 2, 2430 (row 8's body +0x6a84a0 and +0x69f870) |
| tc_thermal | 27, 4509 | 7, 2696 |
| VRC alpha 2026 | 36, 6316 | 17, 4557 (COSMIC: C8) |
| tc_cosmic | 33, 5623 | 14, 3864 (C8) |
| all | 35 + glue, 6565 | 17, 4626 |

S14's row stays pinned: the pieces are proven in process but none is wired into the port's tyre step yet (the
port's car runs only the no-record branch, Task C5k). The pin's reason now says so. The new csp case `kinds
bdc_streetspec_s14_v4` runs every in-process kind (`T F Y B C D Q E X Z ^ ~ + f M`, then `J P`, two runs: `J` and `X`
share +0x6a511d) on S14's lap for 300 steps and fails on any difference; about 12 s of oracle time.

**Left after Resume 30**: S14 nothing to port, its wiring (the record branch of the port's tyre step calling the
ported pieces in CSP's order, state kept across steps: about 1-2 sessions, likely more for the first car); then
row 8's body +0x6a84a0 (1958) and +0x69f870 (472) for tc_tester and the thermal glue rows for tc_thermal (266):
about 2 sessions. **About 3-5 sessions** for the C5l cars.

### C5l Resume 31: the wiring's first pieces, Resume 30's two checks

**Resume 30's two checks** (`tools/csp_oracle/src/heat.rs`, kind `+`, 300 steps):
- The grid-fill byte (thermal object +0x258) *is* set in set-temperature runs: tc_thermal 1196 of 4800 CSP
  thermal objects, all compared, 0 differ. Forcing it on objects whose grids are empty panics the port and would
  make CSP write through an empty vector, a state no car reaches, so the forcing was dropped again.
- The branches where CSP hands back to acs's own code are now compared too: getCurrentCPTemp's (acs's formula on
  the same model, the hook's tail call) and getPracticalTemp's (acs's `(cp - core) * 0.25 + core` on the hook's
  cp): BDC S14 3600 and 1200 calls, 0 differ; tc_thermal takes CSP's branches only (1246 / 1200, 0 differ).

**The step's prologue** (+0x6a05e3..+0x6a0893, the glue before row 2; no kind covered it):
`csp::tyre_step::prologue` (record e+0x458/+0x468/+0x478 + 4w, the extension's +0x2c0 + 4w and its SLIP flag
+0x22f, cleared on every car but the first). Kind `~` now also breaks at +0x6a0711 (inputs) and +0x6a089b (outputs;
+0x6a0893 is kind T's): S14 1200 calls 0 differ; with `CSP_ORACLE_PROLOGUE=filter,slip` and two cars (a filter
object at e+0x1f8 with +0x2c = 0.02, the SLIP flag set) 2400 calls 0 differ, filtered 2400, cleared 1200. The csp
case `kinds bdc_streetspec_s14_v4` arms both breaks. `never_ran_at` takes the kind now. Left in the prologue for
the driver, not in the piece: the profiler scope, the TLS tyre slot, the wheel-0 suspension adjustment flush
(+0x84dc70, VRC only), the hub swap while t+0x5a4 bit 2 (+0x6a0490, restored at the step's end) and the
compound-change reset (+0x8c9260, row 10, only when the compound changes mid-run).

**The Tyre as bytes** (`csp::tyre_image`): the pieces read the Tyre by acs offset (`t2fc` = +0x2fc). `put` writes
the port's `VanillaTyre` members (151 of them, acs's PDB layout, and the SCTM's at +0x660 through the new
`TyreModel::sctm`) into a 0x858-byte image, `take` reads them back. Bytes no member covers stay in the image between
steps: that is where CSP keeps its own Tyre bytes, found so far +0x41a (force scale), +0x5a2 (height byte, G4),
+0x5a4 (flags), +0x62c, +0x64e (tyres.ini `[COMPOUND_DEFAULT] INDEX`, u16, from the ctor detour +0x69de90) and +0x654
(the loading car's index, same detour).

**What the driver still needs** (the size of the wiring): the oracle readers in `tools/csp_oracle/src/` read about
90 offsets on CSP's per-car record (e) and the extension object (e+0x210) besides the Tyre (frame 18, contact 14,
finish 15, end 10, heat 16, sctm 9, ...). Each has to come from the port's loaders (rows 1's holders,
`csp::tyre_ext`'s `Extended`, the compound table) as a per-car image like the Tyre's, then the pieces called in the
plan's order ("C5l Resume 22") on those images. That is the S14 wiring: about 2-3 sessions, not 1.

### C5l Resume 32: the tyre step's blocks, the compound reset, the driver's readers

**The tyre step's blocks.** +0x6a0570 is CSP's `Tyre::step` hook (registered by +0x247220 under "Tyre::step",
acs's original kept at +0x27f9780; the only code caller is +0x58bcc7; `physics_tyres_suspension.md` names an older
build's address). From entry to ret it has 456 basic blocks, 4330 instructions (IDA's count; the scratch
`re/scratch/taskC5l/r32/blocks.py` walks them with capstone and names each block's piece):

| Piece (kind) | Range | Blocks | Instructions |
|---|---|---|---|
| `tyre_step::prologue` (`~`) | +0x6a0622..+0x6a0893 | 20 | 106 |
| `tyre_rate` (`T`) | +0x6a0893..+0x6a0cd7 | 11 | 207 |
| `tyre_frame` (`F`) | ..+0x6a1438 | 38 | 333 |
| `tyre_grid` + `tyre_cast`'s call (`Y`, `C`) | +0x6a1495..+0x6a27f7 | 40 | 900 |
| `tyre_proc::process` (`E`) | +0x6a27f7..+0x6a3997 | 136 | 992 |
| `tyre_proc::single`, `track_ray` (`E`) | +0x6a3a30..+0x6a3f17 | 22 | 248 |
| `tyre_post` (`Q`) | +0x6a3f27..+0x6a449b | 32 | 264 |
| `tyre_end::contact`, `no_contact`, `debug_point` (`X`) | +0x6a44a4..+0x6a511d | 62 | 629 |
| `tyre_finish`, `torque` (`J`) | +0x6a511d..+0x6a5bda | 80 | 526 |
| not a piece (below) | | 15 | 125 |

The blocks that are no piece, and who reaches them:

| Block | What | Port |
|---|---|---|
| +0x6a0570..+0x6a0622, +0x6a5bda..+0x6a5c48 | saves, stack cookie, profiler scope (+0xf4ca00 / +0xf4cb70), the car's index (car+0x3e9c) | none needed (no physics) |
| +0x6a062f | the car's record (+0xf2f660 by index); none: acs's own step (+0x6a57ae) | the driver: cars without a record keep Vanilla's step |
| +0x6a0656..+0x6a06a3 | +0x2c60e0, the thread's current Tyre (gs:[0x58]+0x4e0) | none needed |
| +0x6a06a6..+0x6a06e1 | wheel 0 only: e+0x258 / e+0x250 set → +0x84dc70 (the suspension adjustment flush) | not ported: VRC/COSMIC only (C8); BDC S14 never sets them |
| +0x6a06e6..+0x6a070a | t+0x5a4 bit 2 → t+0x3a0 = +0x6a0490 (a thread-local `AC::hub_suspension_dummy` wrapping the hub, put back at the end) | not ported: no installed car reaches it (below) |
| +0x6a082d..+0x6a0893 | the compound select +0x69dde0, then the reset +0x8c9260 | ported and proven (below) |
| +0x6a1438..+0x6a14c0 | the ray dispatch: no ray caster (t+0x5a8) → +0x6a39a0, t+0x620 == 0 → G3, +0x6ac1d0 ×2 (per-wheel vectors), +0x91aaa0 false → G2 | the driver's control flow |
| +0x6a3997..+0x6a3a30, +0x6a3f1c..+0x6a3f27 | "Car #1/Tyre/Post RC" profiler scope | none needed |
| +0x6a449b, +0x6a4f66 | the G5/G6 choice (r12b), a zeroed register | the driver's control flow |

**Who sets t+0x5a4 bit 2.** Every instruction in dwrite.dll that writes (or takes the address of) a +0x5a4
displacement (`re/scratch/taskC5l/r32/writes.py`): on a Tyre only the constructor detour +0x69dee5 (zeroes the dword)
and row 7 +0x6a79b7 (sets or clears bit 3, keeps the rest). The other writers are other objects (+0xc29583 and
+0x12bec19 a byte flag beside +0x66c / +0x668, +0x7eb746 a qword in a zeroed run). No CSP code sets bit 2, so the hub
swap and the forces' 1e-4 scale (`tyre_forces`) are unreachable on 4305; left unported.

**The compound reset.** +0x69dde0 (`csp::tyre_step::select_compound`): when the Tyre's compound index (t+0x648)
differs from the extension's +0x23c, +0x23c takes it and +0x20 points at entry `min(idx, n-1)` (the first for a
negative index) of the 1528-byte entries from +8. Then, unless `PhysicsEngine::allowTyreBlankets` (car+0x138 → +0xb8) is set,
+0x8c9260 runs: CSP's `TyreThermalModel::reset` hook (+0x6ae230, registered at +0x2485b0, acs's original 0x1402ae1c0
= the port's `TyreThermalModel::reset`) inlined for the four wheels' thermal models (Tyre+0x420). Per wheel: acs's
reset, then (the model has a car, the record a car and an extension) the record's +0xc4 = 1, the extension's +0x460
and +0x470 + 4w = the Tyre's radius, +0x158 + 4w = 0, and with a thermal version above 0 the model's core = CSP's
road temperature (+0x2814e40 → +0x104) and +0x6adcc0 with mask 15 (`tyre_heat`'s set-temperature, kind `+`).
`csp::tyre_step::compound_reset`. The same hook runs at every car reset (acs's Tyre::reset), outside the step.
Who reaches it: the Tyre's index changes at a pit stop with a tyre change (and the set-up screen), on any extended
car, so BDC S14 needs it. Kind `~` predicts the select and reset at +0x6a0711 and compares at +0x6a089b (+0x23c,
+0x20, per wheel +0x460 / +0x470 / +0x158, e+0xc4, the model's phase 0 and core); `CSP_ORACLE_PROLOGUE=compound`
forces a change on wheel 0 every 200 steps (+0x23c set to another index), `noblanket` clears
allowTyreBlankets. 1200 steps each: BDC S14 natural (csp case `kinds`) 1200 calls 0 differ, 1 change (the first
step), reset 0 (blankets allowed); forced 4800 calls 0 differ, 7 changes, reset 0; forced with `noblanket` 7
resets, 0 differ (thermal version 0: acs's reset only); tc_thermal forced with `noblanket` 7 resets, all with
thermal version > 0, kind `+` 28 set-temperature calls 0 differ. So a car reaches the reset only at a compound
change in a session that disallows tyre blankets.

**The driver's readers** (`csp::heap`): the pieces' inputs are read by address the way CSP's code reads them.
`csp::heap::Mem` is that read: in csp_oracle it is the game's memory (`Process`), in the driver a `Heap` of
per-car byte images at made-up addresses with the pointers between them stored in the images. The first three
pieces' readers moved from csp_oracle into the port (`tyre_rate::read_in` / `writes`, `tyre_frame::read_in` /
`writes`, `tyre_grid::read_table` / `read_in`), so kinds `T`, `F` and `Y` now prove the readers the driver
will use. What the images need for those three (the pointers the readers follow): e+0x210 → the extension object
(`Extended::csp_bytes`, +0x240 the compound count), its +8 / +0x10 / +0x20 → the compound entries (`Compound::bytes`,
1528 B each) and the current one, the entry's +0xe8 + 8w → the wheel's THERMAL_MODEL object (+0xd0, +0x28),
[o]+0xb6 (the speed-scale switch: o+0 is the record itself, +0x8bc070 is called from +0x7eca91 with e, so it is e+0xb6), o+0x760 → the axles' ray rows (three f64 each), e+0x320 → the avatar's
+0xd94 / +0xa60 per wheel, e+0x318 and t+0x640 → the car (+0x3e90 its speed, +0x3d10), e+0x308 / e+0x310 (null
on every car so far), and CSP's globals +0x2746f90, +0x2803214, +0x28031fc as arguments. The record's bytes over a run
(`CSP_ORACLE_EDUMP=<prefix>@<steps>`, BDC S14 at steps 0, 1, 600, 1199): 99 of its 444 dwords are set at step 0,
and only +0xc4, +0x338..+0x514 and +0x6d0 / +0x6d8 change: the rest is fixed when the car loads. Left: the other pieces' readers (proc, post, end, finish, heat, sctm: these also read the world, the
surface table and the car body, which the driver takes from the port's own objects), the images' builder (the
extension object from `Extended::csp_bytes`, the compound entries from `Compound::bytes`, the record e), and the
driver's loop behind `--csp-core`.

### C5l Resume 33: the noblanket case, record e, the axle tables

**Csp case `noblanket tc_thermal`.** Resume 32's forced reset as a case: tc_thermal on the lap, 300 steps,
`CSP_ORACLE_PROLOGUE=compound,noblanket`, kinds `~` (+0x6a0711 / +0x6a089b) and `+` (+0x6adcc0). It reads
`1200 calls 0 differ; compound changed 3 (forced 2), reset 3 (thermal version > 0: 3); set temperature 12 calls
0 differ`. The quick run takes every csp case, so it is in there; it adds about 6 s to the csp area.

**Record e.** Its constructor is +0x7eb2a0 (e, car, flag): +0xb0 = the flag (what `ext_compare` reads as the
no-CP-flex switch), then the constants (+0xb4 0xff000000, +0xd0 / +0xd4 FLT_MAX, +0xd8 200, +0xdc 100, +0xe0 8e6,
+0xe4 80000, +0x134 / +0x13c FLT_MAX, +0x144..+0x150 FLT_MAX, +0x674 -1, +0x6c4 0.1, +0x6c8 FLT_MAX, +0x6dc..+0x6e8
1.0, +0x6ec 0.003). Next come +0x7ebe60, +0x7ecc50 (which makes the extension object, +0x8bc070 at +0x7eca91) and
+0x7edca0, the loader: car.ini, drivetrain.ini, engine.ini, suspensions.ini and tyres.ini keys. For the tyre step
the ones that matter are tyres.ini [_EXTENSION] RIM_FRICTION_X / _Z, RIM_SPRING_RATE, RIM_DAMPING_RATE (+0xd8..+0xe4,
the constructor's values as defaults) and BLOW_WORN_TYRES / BLOW_DRIVEN_TYRES / BLOW_TYRES_WITH_SUSPENSION_DAMAGE
(+0xbc / +0xc0 / +0xc8, 0 or less is FLT_MAX); also suspensions.ini [FRONT] / [REAR] EXT_DAMAGE_THRESHOLD (no key
gives FLT_MAX, a key without a value gives 0) and EXT_DAMAGE_GAIN, and +0xb6, the rain byte: 1, set to 0 offline
when assists.ini says _EXT_RAIN_PHYSICS is off. `csp::record::image` builds those bytes (`record::SET`, 125 bytes in
8 ranges), and `csp::record::build` puts a car's images on a `Heap`: record, extension object (`Extended::csp_bytes`,
count at +0x240), compound entries with their vectors, and each wheel's THERMAL_MODEL object at +0xe8 + 8w, linked
as CSP links them (e+0x210, o+8 / +0x10 / +0x18 / +0x20). Kind `T` compares the game's record against the image at
its first call (csp case `kinds`: `record e (+0x7eb2a0 / +0x7edca0): 125 bytes in 8 ranges, differ none`). The
first run disagreed at +0x6cf: it is not the constructor's, +0x7ef3a0 sets it (`car+0x548` vector not empty), so
it left the set. Left at zero: the car-file cache (+0x28..+0xb0) and the drivetrain / engine keys, because no
piece of the tyre step reads them.

**The axle tables (o+0x760).** +0x8cd060 (obj, tyre) builds them on the car's first step: the car step +0x58b790
calls it at +0x58bace (Tyre 0) and +0x58bae1 (Tyre 2) while the vector has fewer than 2 entries. Each axle gets
rows of three f64 (x, y, z along the tyre's profile, CSP's double `pow`), a row kept once its arc length reaches
the spacing `width / (2n) * ratio` (o+0x758). It also fills o+0x778 / o+0x790 (x by each curve), and no piece
reads those. `csp::tyre_grid::table(n, ratio, width, radius)`. Kind `Y` compares each (object, axle, n) once:
`axle tables (+0x8cd060): 2 tables, 8 rows, 0 differ` on BDC S14.

**Not done.** These are not written yet: the step loop behind `--csp-core`, the readers for the pieces after
`tyre_grid` (proc, post, end, finish, heat, sctm; they need the world, the surface table and the car body), the
record's changing fields (+0xc4, +0x338..+0x514, +0x6d0 / +0x6d8, written by the step and the car), and the
one-time log lines for `WHEEL_CAR_CONTACTS` / Surfaces FX at the core's config read. BDC S14's row stays pinned at
`car 0 step 0 world_matrix[3]`. The other nine BDC cars (350z, ae86, altezza, aristo, e36, miata, r32, rx7, s13;
the same path as S14 since C5l s1) get their rows when the driver runs a step. Before that, each would be one more
row pinned at step 0.

### C5l Resume 34: +0x6cf, the heap's guard

**+0x6cf.** Two writers in dwrite.dll: +0x80bc17 (+0x807e30, called from +0x7ebe60 right after the constructor)
zeroes it, and +0x7effe7 in +0x7ef3a0 sets it to `car+0x548 != car+0x550`. acs.pdb: Car+0x310 is the Drivetrain,
Drivetrain+0xe0 the Engine, Engine+0x158 `std::vector<Turbo> turbos`; so +0x6cf is "the engine has a turbo"
(engine.ini `[TURBO_0]`). +0x7ef3a0 is the record's last loader (electronics.ini ABS_ANTIALIASING, engine.ini
[_EXTENSION] WATER_THERMAL_MASS, colliders.ini, drivetrain.ini): it runs once at car load from +0xf35b50, and again
only from +0x592de0, the reload callback the Car::step wrapper +0x58afc0 registers (it fires when e[0] is set and
reruns +0x7ecc50, +0x7edca0, +0x7ef3a0). Turbos do not change, so the byte is fixed for a run. Readers: +0x67e0d0
(4305's per-car density provider: 1.1839 with +0x6cf, else the law, times the per-car multiplier; called by the
Engine::step detour +0x5bdfa0 and the thermal hooks +0x8354b0 / +0x8ef660 / +0x8f16b0), +0x5bd510 (the same
constant into the thread's density), +0x5bdb84 / +0x8353b5 (+0x835270 skips a `sqrt((x+c)/y)`: CSP's engine
WATER_THERMAL, not ported, docs/csp/coverage.md). No tyre-step piece reads it, but a ported piece does: C4a's
engine air. [port_c4.md](port_c4.md) said no data sets it; wrong: every extended car with a turbo gets 1.1839 for
the engine (BDC Miata, R32, S13, S14; most No Hesi cars; the VRC cars; `acd_check --keys` with engine.ini TURBO_0,
names only). `VanillaEngine::step` now takes 1.1839 when the car has `csp_air` and a turbo (`--air-density` still
wins; aero keeps the law). `record::image` takes `turbo` and +0x6cf is back in `record::SET`: csp case `kinds`
reads `record e (+0x7eb2a0 / +0x7edca0): 110 bytes in 9 ranges, differ none` on BDC S14 (a turbo car, byte 1).
The engine branch is proven by S14's row once the driver runs (no row that is equal today has an extended car
with a turbo: tc_inertia is VERSION 1, tc_all has no turbo).

**The heap's guard.** `csp::heap::Heap` remembers which bytes were written. A read that touches a byte nobody
wrote panics in tests and with `RUSTYAC_CSP_STRICT` set (csp.sh's row case sets it on rustyac's replay), and in a
player's run logs one line (`unproven:`) and reads zero. `record::build` writes only what is proven: the record's
`SET`, the extension object less `Extended::unbuilt()` (the ranges csp_oracle's object compare masks, now one list
for both), the compound entries less their padding (+0x5f4). It also sets o+0 = e, which `tyre_frame::read_in`
follows for e+0xb6. So a reader that reaches e+0x318 (the car), e+0x320 (the avatar), e+0x308 / e+0x310 or any
record field outside `SET` fails until the driver builds it.

**Not done.** The rest of Resume 34 (the readers for proc, post, end, finish, heat and sctm, the record's changing
fields, the step loop at `RollingChassis::step_tyre` behind `csp::core()`, the WHEEL_CAR_CONTACTS / Surfaces FX log
lines at the core's config read, S14's row and the nine other BDC cars). Most of those pieces' inputs are the
step's locals (the oracle reads them off the stack), so their readers on `Mem` are only the Tyre, object and global
fields; the driver passes the rest from one piece to the next.

### C5l Resume 35: engine air in process, four readers, the step's locals

**Engine air (port_c4.md's three checks).** A car without the extension does not get 1.1839 (no record
holder at the per-car object's +0x228: `jz` at +0x5be16f to acs's formula); the per-car Lua multiplier
scales 1.1839 too (+0x5be1d2, the port keeps 1); break kind `+` at +0x5be163 / +0x5be1d6
(`tools/csp_oracle/src/engine_air.rs`, in csp case `kinds`) checks CSP's branch against the port's and the
constant bit for bit: BDC S14 300 constant, BDC 350z 300 law, Kunos bmw_1m 300 formula, 0 differ, multiplier
1 on every call (hand runs, `re/scratch/taskC5l/air35.sh`). Details in [port_c4.md](port_c4.md).

**Readers.** `tyre_proc::with_mem`, `tyre_post::with_mem`, `tyre_end::with_mem` and `tyre_finish::with_mem`
take a piece's input with its step locals filled and add what the piece reads of the Tyre, the record, its
extension object and (finish) the car. csp_oracle builds those pieces' inputs through them now, so csp case
`kinds bdc_streetspec_s14_v4` proves them: IDENTICAL, two runs, 30 lines of 0 differ (proc, post, end, finish
and torque 1200 calls each). Finish reads its torque and the car's +0x3d94 / +0x3e28 at the piece's start and
the rest at its end (forced 10 / 11 change the holder in between). heat and sctm need no new reader: their
breaks already read only Tyre / thermal-object fields through the port's own structs.

**The step's locals** (`re/scratch/taskC5l/locals.py` over `f6a0570.asm`): 82 stack locals are read by a
piece before it writes them, after an earlier piece wrote them (rate 1, frame 2, dispatch 3, grid 6, proc 23,
single/track ray 15, post 7, end 11, finish 11, torque 3). Most come from the prologue (rbp−0x60 the record,
+0x108, +0x220, +0x258, +0x338, +0x6a0, +0x6f0), frame (the hub frame and the wheel: +0x40, +0x5e0,
+0x5f0, +0x610, +0x98..+0xa0, +0x280..+0x2c8) and grid (the counts −0x10 / −0x6c, the table, the reach).
Not in that count: what passes in registers (r12b the contact, r13 the mix slot, r14 the surface, the
end's G5/G6 choice taken on r12b) and locals a callee fills through a pointer (lea). The
driver's `Locals` is this list; each piece's `Out` struct already names most of them.

**What the driver still needs.** (1) A car image on the heap behind the Tyre's t+0x640 and e+0x318: +0x138
(→ +0x100 the air's temperature), +0x2c88 (the suspensions), +0x3d10, +0x3d94, +0x3e28, +0x3e34, +0x3e90,
+0x3e9c, written from rustyAC's car each step; the avatar (e+0x320: +0xd94, +0xa60 per wheel); e+0x308 /
+0x310 null. (2) The finish's closures from rustyAC's own code: acs's `Tyre::stepRotationMatrix`,
`stepGrainBlister`, `stepFlatSpot` (Vanilla tyre), row 10 (`csp::tyre_sectors`), the air's pressure
(+0xb102a0), the volume curve (+0x14a6100), and the torque's body calls (csp_core's wheel body). (3) The
locals above passed piece to piece, then the loop at `RollingChassis::step_tyre` behind `--csp-core` and a
kind that takes the game's state at +0x6a0570 and runs the port's whole step (item 4), then S14's row and
the nine other BDC cars. Not started this session: the release gate in the web window held the proof lock
from 18:33 to about 20:30, and the readers came first.

### C5l Resume 36: the join list

The step (+0x6a0570) in order, one piece per line: what it takes from the step's locals (rbp±, the 82 of
Resume 35) and registers, from the images (t = Tyre, e = record, o = e+0x210, car = t+0x640 = e+0x318,
avatar = e+0x320), what it hands on, and its size as a join (the driver's code to call the proven piece on
the heap, carry its locals and apply its writes). M = 11.

| k | piece | takes | images | hands on | size |
|---|---|---|---|---|---|
| 1 | prologue +0x6a05e3..+0x6a0893 (`tyre_step::prologue`, kind `~`) | dt | car+0x3e9c (record e by car index, +0xf2f660); t+0x2f8/+0x2fc/+0x33c/+0x5b0/+0x5a4 bit 2/+0x628/+0x648; e+0x1f8, +0x22f, +0x250/+0x258, +0x478; o+0x23c | −0x60 e; +0x258 = t+0x3a0 when bit 2 (t+0x3a0 swapped for a TLS `hub_suspension_dummy`, +0x6a0490); +0x108 debug drawer, +0x220/+0x338 TLS current tyre, +0x690/+0x6a0 profiler scope, +0x6f0 cookie (no physics: not carried) | small |
| 2 | rate +0x6a0893..+0x6a0cd7 (`tyre_rate`, kind `T`) | −0x60 | t, e, o | +0x10 | small |
| 3 | frame ..+0x6a1438 (`tyre_frame`, kind `F`) | −0x60, +0x108 | car+0x3d10, +0x3e90; avatar+0xd94, +0xa60 per wheel | −0x6e mode, −0x6c m, −0x10 n, +0x40/+0x48 wheel, +0x98..+0xa0, +0xb8, +0x100, +0x194, +0x218 held, +0x228, +0x280..+0x2c8, +0x310, +0x5e0 hub (acs fills it inside the block: the driver must), +0x5f0, +0x610 | medium |
| 4 | dispatch ..+0x6a14c0 | −0x60, +0x40, +0x48 | t+0x5a8 caster, t+0x620; +0x6ac1d0 ×2, +0x91aaa0 | +0x78, +0x80; G2 / G3 / grid | small |
| 5 | grid + cast ..+0x6a27f7 (`tyre_grid`, `tyre_cast`, kinds `Y` `C`) | −0x10, −0x6c, +0x68, +0x78, +0x80, +0xb8 | o's table; the track's ray mesh | −0x70, −0x3c, +0x18, +0x54, +0xa8, +0xd0, +0x110, +0x120, +0x160, +0x168, +0x190, +0x1a0, +0x1a8, +0x1b0, +0x1c8, +0x1e0, +0x288, +0x294, +0x4e0; three vectors (e+0x358, e+0x398, +0x288); CSP's held table +0x2856a60 | large (was medium: see below) |
| 6 | process ..+0x6a3997 (`tyre_proc::process`, kind `E`) | 23 (Resume 35) | o+0x238, +0x2250, +0x7aa; t+0xc, +0x424, +0x4ec | r12b contact, r13 mix slot, r14 surface, −0x78, −0x8, +0x40, +0x60, +0x88, +0xb8, +0xf0, +0x138, +0x530, +0x540; o+0x590, avatar+0x22b0 | large |
| 7 | single / track ray +0x6a39a0..+0x6a3f27 (G2 / G3, kind `E`) | 15 | t+0x10, +0x5a8; WHEEL_CAR_CONTACTS | +0xd8 near, r12b, r14 | medium |
| 8 | post ..+0x6a449b (`tyre_post`, kind `Q`) | 7 | t, o | +0x6c, +0x90 | small |
| 9 | end ..+0x6a511d (`tyre_end` contact / no_contact, G5 / G6 on r12b, kind `X`) | 11 + r12b, r13, r14 | e+0xb0, +0x268; o+0x2260, +0x460; t+0x58, +0x5a2; car+0x118 body | t+0x3f4, +0x400, +0x410; the force call | medium |
| 10 | finish ..+0x6a582b (`tyre_finish::finish`, kind `J`) | 11 | car+0x138→+0x100, +0x2c88 suspensions, +0x3d94, +0x3e28; e+0x308; o+0x20 entry, +0x238, +0x2270, +0x6b0; closures: stepRotationMatrix, grain/blister, flat spot, row 10, air pressure +0xb102a0, volume curve +0x14a6100 | +0x214; t+0x20, +0x448, +0x564, +0x67c..+0x684, +0x7c; o+0x2120; avatar debug | large |
| 11 | torque ..+0x6a5bda (`tyre_finish::torque`, kind `J`) | −0x18, +0x214, +0x6f0 | car+0x3e34, suspension +0x36; the wheel body calls | o+0x498; avatar+0x184, +0x22d0 | medium |

Not pieces: the epilogue (TLS / profiler restore) and the branch with no record e (+0x6a57ae, acs's own
`Tyre::step`: rustyAC's vanilla step). The prologue's +0x84dc70 calls on e+0x250 / +0x258 (t+0x628 == 0)
reset a script object's two accumulators: the driver leaves them `unproven:` (one log line when either is set).

Proof of a join: break kind `&` at +0x6a05f0 (dt stored, r15 = t) copies the game's t, e, o, its entries,
car, avatar into a `Heap` at the game's own addresses and runs the driver's pieces 1..k; at piece k's own end
break the driver's handed-on locals and the images it wrote are compared with the game's.
Sessions left from the list: smalls 1, 2, 4, 8 (~0.5), mediums 3, 5, 7, 9, 11 (~0.5 each), larges 6, 10
(~1 each): about 5 sessions, then the loop, S14's row and the nine cars (~1).

**4 of 11 joined and proven.** `csp::tyre_driver::step(heap, env, t, e, dt, upto)` runs pieces 1..=upto
on a `Heap` and returns the handed-on locals (`Locals::stack` gives them as rbp offsets); `Env` carries what
is not on the heap (compounds, extension, road temperature, CSP's bytes +0x2746f90 / +0x2803214, the grid
switch +0x28031fc, and the hub matrix acs's suspension hands the frame). csp_oracle kind `&`
(`CSP_ORACLE_JOIN=k`, `join.rs`): at +0x6a05f0 the game's t, e, o, entries, thermal objects, filter, car,
PhysicsEngine, avatar and e+0x308 / +0x310 are copied onto a strict `Heap::copy` at their own addresses;
at piece k's end break (+0x6a0893, +0x6a0cd7, +0x6a1438, +0x6a14c0) the driver runs 1..=k and its locals and
every copied byte are compared with the game's. BDC S14, 3000 steps (12000 wheel steps, wheel speed t+0x2fc
changed in 11041): k = 1, 2, 3, 4 each 0 differ. Negative check: the driver stopped at k = 1 but compared at
rate's end: 8 differ, steps 0–1 only (t+0x14, +0x250, +0x560, +0x684, +0x688; o+0x640 / +0x650): S14's rate
writes settle to the same bits after step 1, so on this car the rate's join bites at steps 0–1 only.
The car / avatar images: `record::car_images` / `put_car` build them for the loop (car 0x3ea0 with
+0x138 → PhysicsEngine 0x108, avatar 0x12a8 with its CarPhysicsState at +0x268, e+0x308 / +0x310 null);
the join copies the game's, so the builder is first compared when the loop runs.

Piece 5 is larger than its line (medium → large), so the session stopped before it. Besides the rays
(`tyre_grid::rays`, proven) and the cast (`tyre_cast::cast`, proven) the block computes, unported, the
locals process reads from the game's stack today (rayproc.rs): +0x6a14c0..+0x6a1690 sets +0xd0 = o,
+0x288 = +0x412d80(o+0x2080, w), +0x18 = +0x404e40(o), +0x1e0 = +0x3d1f30(o+0x760, w/2) (the table),
−0x6f slip = xmm14 < [+0x2ba250(+0x18 + 0x170)][w/2], −0x70 weighting = o+0x7a9, +0x110 profile_len =
t+0x424, +0x294 grid_rays = (2m+1)(2n+1), +0x190 reach = |t+0x2fc|·t+0x50 + t+0x10, +0x1a0 angle =
o+0x754, +0x1c8 = n, +0xa8 count = 0, and grows three vectors to 8·(grid_rays/8)+8 (e+0x358 + 16w by
+0x6ab6a0, e+0x398 + 16w by +0x6ab7a0, +0x288 by +0x6abdf0): their buffers live outside the copied
images, so the driver needs them as heap blocks. The cast's captures (rbp+0x370..+0x3c8) are the frame's
locals (+0x290 hysteresis 0, +0x218, +0x38, +0x98, +0x5e0, −0x6e, +0xd8, +0x194), but its held table is a
CSP global (+0x2856a60 + 8·(w + 4·car+0x3238), 1024 bytes the cast writes) and the call runs under a lazily made
profiler timer, not a lock (Resume 38; +0x2858a68 when car+0x3238 is 0, +0x780020 / +0x781180; no physics). So piece 5 is: the head's
locals (small), the three vectors on the heap (medium), the held table as an `Env` block and the cast's
batch + surface lookup as closures (csp_oracle's port Embree in the join, csp_core's track in the loop).
Sessions left from the list: 5 (~1), 6 (~1), 7 (~0.5), 8 (~0.25), 9 (~0.5), 10 (~1), 11 (~0.5): about 5,
then the loop, S14's row and the nine cars (~1).

The finish's reader caveat (item 5). `tyre_finish::with_mem` was proven read at the oracle's times, not
CSP's; the driver reads it once at the piece's start. Where CSP reads each input (finish
+0x6a511d..+0x6a582b, torque ..+0x6a5bda) and the calls before that read inside the piece:

| input | CSP reads at | oracle read | calls before CSP's read |
|---|---|---|---|
| o+0x2270 + 4w (torque) | +0x6a513b (then zeroes it) | start | none |
| car+0x3e28, +0x3d94 | +0x6a5337 | start | +0x32d6c0, +0x1d93344 (cast), +0x319150, +0x2c2660, +0x315490, +0x6a0290 |
| e+0x308 (override) | +0x6a536a, +0x6a55ce | end | the above, +0x69e640, +0x4023d0 ×3, an import, row 10 +0x8c9760, thermal +0x6a6940, air +0xb102a0, volume +0x14a6100 |
| o+0x2b0 / +0x6b0 + 4w (curve_at) | +0x6a54b7 / +0x6a54c1 | end | the above up to +0xb102a0 |
| [o+0x20]+0x190 + 8·axle (holder), +0x188 + 4·axle (k) | +0x6a54f8, +0x6a553a | end | the same |
| [car+0x138]+0x100 (air temperature) | +0x6a5595 | end | the same and +0x14a6100 |
| e+0xb0 (debug) | +0x6a5644, +0x6a5b5f, +0x6a5b97 | end | the same, +0x14a2120, three imports |
| o+0x238 | +0x6a573a | end | the same, +0x72d200 ×3 |
| car+0x3e34 (torque) | +0x6a5a05 | torque's start | the hub's vtable calls, +0x2bbaf0, +0x32d850 |

Stores to the car's three fields anywhere in CSP (dll.asm, displacement stores): +0x3d94 23, +0x3e28 7,
+0x3e34 5; the record's offsets are too common to settle by counting. Their 19 functions are not in the
direct callee trees above (IDA callgraph, depth 12), but the hub's vtable calls and the imports are not
covered by that. Measured instead: kind `J` now counts, on unforced pieces, every input above whose value
at the piece's end differs from its start (`finish.rs`, "inputs read at the start, changed by the end").
BDC S14, 3000 steps, 24000 pieces (finish and torque): 0 for every input. So reading them once at the
piece's start gives the value CSP reads, on S14; caveat: S14 has no override (e+0x308 null), no volume
curve and no cosmic suspension, so those inputs are constant there, and the nine cars' run is where it is
checked again.

### C5l Resume 37: the code between the proven pieces

Resume 32 put 441 of 456 blocks in ported pieces by address range; a range holds a proven function, not
the glue around it, and piece 5 alone turned out to need about a dozen locals no port makes (the third
time step code was missed: the prologue, the compound select, now this). Counted again, per piece, from
the instructions with an effect (re/scratch/taskC5l/r37: `rbp.py` lists each piece's rbp locals written
and its stores to memory, `hand.py` the writer of each local a later piece reads, Resume 35's `locals.py`
the readers), each effect checked against what the piece's port returns:

| k | not inside a ported function | instructions | what the driver must do |
|---|---|---|---|
| 5 | the head +0x6a14c0..+0x6a1789 | 136 (17 calls) | the grid test (n > rbp+0x1c8's r13 or edi > 0, else G2 +0x6a3a30); +0xd0 = o; +0x288 = +0x412d80(o+0x2080, w) (a vector); +0x18 = +0x404e40(o); +0x1e0 = +0x3d1f30(o+0x760, w/2) (the table); −0x6f slip = xmm14 < [+0x18 → +0x170][w/2]; −0x70 = o+0x7a9; +0x110 = t+0x424; +0x294 = (2m+1)(2n+1); the three vectors grown to 8·(+0x294/8)+8 when above slot +0x78's +8 (e+0x358+16w +0x6ab6a0, e+0x398+16w +0x6ab7a0, +0x288 +0x6abdf0); o+0x20e0[w] = o+0x20f0[w], o+0x20f0[w] = 0; +0x190 = abs(t+0x2fc)·t+0x50 + t+0x10; +0x1a0 = o+0x754, +0xf8 = o+0x754·k; −0x20 and +0x270 zeroed; +0x1c8 = n; +0xa8 = 0; +0x1a8 / +0x248 / +0x1b8 = hub rows (+0x306040, +0x2c9770, +0x2ba250), +0x5b0 = its 3x3 (+0x4549a0), +0x1a8 += [o+0x6b0, 0, o+0x690]·+0x5b0, +0x160 / +0x168 the direction |
| 5 | the grid loop +0x6a1789..+0x6a2735 | 716 | the rays are `tyre_grid::rays` (kind `Y`); the loop's own effects: each ray's 0x1c bytes stored into the vector [rbp+0xb0] at +0x198's count (+0x6a26a4..+0x6a26b6), +0x120 / +0x4e0 the last ray's; −0x3c and +0x54 are vector temporaries proc rewrites before reading (not carried) |
| 5 | the tail +0x6a2735..+0x6a27f7 | 45 | the held table's pointer (CSP's global +0x2856a60, or with car+0x3238 == 0 a profiler timer made lazily at +0x2858a68 by +0x780020 / +0x781180, no physics: Resume 38), +0xc0, the cast's call with the captures rbp+0x370 |
| 6 | +0x6a27f7..+0x6a2838 | 15 | the profiler timer's end (+0x7801c0, no physics: Resume 38); the surface list e+0x3d8+16w resized to +0x110 zeroes (+0x6abef0: checked by kind `Y`, done by no port) |
| 6 | the rest to +0x6a3997 | – | `tyre_proc::process`: its handed-on locals are its `ProcOut`; the static list's −0x78, +0xf0, +0x138, +0x530, +0x540 are vector temporaries rewritten by a callee before their reader or read only on G2's path (not after the grid), −0x18 is the torque's own +0x2be0a0 result (written through `lea rcx, [rbp−0x20]` at +0x6a594c), +0x40 an out-argument |
| 7 | none past `single` / `track_ray` | – | o+0x2160's put-back at the step's end (`t2160`) is the driver's |
| 8 | none | – | +0x6c / +0x90 are copies of the contact (+0x88's) |
| 9 | the G5 / G6 choice on r12b (+0x6a449b, +0x6a4f66) | 4 | a branch |
| 10 | none (+0x6a57a3..+0x6a5808 is the branch without a record) | – | +0x214 = the record's +0x2b0 + 4w, read by the torque: in `FinishIn` |
| 11 | none | – | – |

New sizes: piece 5 stays large (the head is the size of a medium piece on its own: 17 calls, three
vectors and the held table as heap images); piece 6 grows from large by the surface list (a vector
resize on the heap). The rest keep Resume 36's sizes. Sessions left from this list: piece 5 one and a
half (the head and the vectors, then the cast's captures and held table), piece 6 one, pieces 7 and 8
half together, pieces 9 and 11 half each, piece 10 one: five and a half, then the loop. Not counted: values carried in
registers (r12b, r13, r14, which Resume 35 found) and locals a callee writes through a pointer beyond
the ones named.

Open (Resume 36's finish inputs that never change on S14, and the writers no count reaches), each with
the car that settles it: the override e+0x308 (null on S14: the nine BDC cars' run, where a car with
an override object shows it, else `tc_tester` with the override forced); the volume curve +0x14a6100
(the nine BDC cars, else `tc_tester`'s volume keys); the cosmic suspension's split (`tc_cosmic`); the
car fields' writers behind the hub's vtable calls and the imports (+0x3d94, +0x3e28, +0x3e34: kind `J`'s
start-vs-end count on the nine cars and on `tc_cosmic`, whose hub is not acs's).

The builder compared (item 2): kind `&` now puts the car, its PhysicsEngine and CSP's avatar on the heap
with `record::link_car` / `put_car` (the car's fields read from the game, its CarPhysicsState through
`from_game_bytes` / `to_game_bytes`) at the game's own addresses, copies in only the four Tyres, and
compares the builder's bytes with the game's once: BDC S14, car 64 bytes, PhysicsEngine 5, avatar 2928
(the state), record e's four links (+0x308..+0x320): differ none. The four joins then run on the built
images under `RUSTYAC_CSP_STRICT=1` (a read of a byte the builder did not write panics), 300 steps,
1200 checks each: 0 differ for pieces 1..=1, 1..=2, 1..=3, 1..=4. So the builder holds every byte
pieces 1-4 read, and the one field Resume 36 had to copy by hand (avatar e+0x320, e+0x308 / +0x310)
is the builder's.

The negative check (item 4), `CSP_ORACLE_JOIN_SKIP=1` (the driver stops one piece short, the compare
stays at the piece's end), S14, 300 steps, 1200 checks each:

| piece left out | checks caught | by memory | steps caught |
|---|---|---|---|
| 1 prologue | 1121 | 1121 | 0..=299 |
| 2 rate | 1200 | 8 | 0..=299 (memory 0-1 only) |
| 3 frame | 1200 | 1200 | 0..=299 |
| 4 dispatch | 1200 | 0 | 0..=299 |

The rate's memory writes (t+0x14, +0x7c, +0x250, +0x560, their copies, e+0x640 / +0x650) are back at
the step entry's values from step 2 on, since on S14 they settle to the same numbers every step, so memory
catches the missing rate only in steps 0-1. Its local rbp+0x10 (the rate the process piece reads)
changes every step and catches all 1200 checks; no S14 input moves the memory writes, and a car whose
compound keeps them moving was not looked for. The dispatch writes no memory at all: its locals and
the path are the whole check. The prologue's 79 missed checks are steps where its outputs equal the
entry's values.

Proof lock (item 7): the web worktree held it (pid 19376, full render list, then pid 21272, quick
--changed); both processes were alive when checked (`Get-Process -Id`), so it was waited for, never
taken over.

### C5l Resume 38: pieces 5 and 6 joined

**6 of 11 joined and proven.** `csp::tyre_driver` runs pieces 1..=6 on the heap; csp_oracle kind `&` ends
piece 5 at +0x6a27f7 and piece 6 at +0x6a3972 (a contact) or +0x6a398c (none; +0x6a3993 is also the single
ray's). New in the driver, by part:

| part | ported as | proven by |
|---|---|---|
| 5, the head | `grid_cast`: o+0x20's entry, the axle's rows, the wheel's relax entries, slip (`comiss` / `setb`: a NaN sets it), weighting, t+0x424, the ray count, reach, angle; o+0x20f0 moved to o+0x20e0 | 15 new stack values at +0x6a27f7, o's block |
| 5, the three vectors | `resize` (+0x6ab6a0, +0x6ab7a0: {data, u32 length, u32 capacity}), `resize_relax` (+0x6abdf0: a `std::vector`, half as much again) | what both pointers hold, lengths and capacities; forced: a new block, growth within the block, a move with the old elements, a cut |
| 5, the rays' stores and the cast | `tyre_grid::rays` and `tyre_cast::cast` into e+0x358 / e+0x398; a miss keeps the normal its answer held | every byte of both vectors, misses too; the answers' mesh pointers as the port's mesh index + 1 |
| 5, the held lists | the cast's 1024 bytes behind the car's four pointers (+0x2856a60), made at the first hysteresis | the step sets the hysteresis (rbp+0x290) to 0 and nothing changes it: forced 0.02 m at +0x6a27f2, 1200 of 1200 checks |
| 6, the surface list | `assign` (+0x6abef0): +0x110 zeroes, then the profile or the fallback | e+0x3d8's vector; forced to a new block |
| 6, the process | `rays_process`: `tyre_proc::process` with its inputs and outputs on the heap: the mix slot's object (e+0x338), +0x8cae10's values (`read_relax`, `write_relax`), the layered copy (+0x6ac0c0 into the thermal object's +0xe8), o+0x20f0, +0x590, +0x2160 | the contact, sums, count, r12b, r13, r14, the first mesh, every block; forced: weighting, promotion, relax values, each on and off |

**There is no lock** (Resumes 36 and 37 called +0x2858a68 / +0x780020 / +0x781180 / +0x7801c0 one). It is a
profiler timer, "Car #1/Tyre/Raycasts", made for car 0 only when CSP's profiler byte +0x27f9194 is set: its start
takes the thread's id with a compare-exchange and reads `QueryPerformanceCounter`, its end adds the time and
counts the call. When the exchange fails the step runs on untimed, so it protects nothing, the held table
included. Not ported: no physics.

Runs, 300 steps and 1200 checks each, `RUSTYAC_CSP_STRICT=1`, pieces 1..=6, natural and then with every forced
branch and the hysteresis: **0 differ** on BDC S14 (also 3000 steps, 12000 checks, pieces 1..=5 and 1..=6), BDC
350z, BDC Miata, VRC alpha 2026, VRC lithium 2023, RSS 3 2026, tc_thermal, tc_tester, tc_all, tc_cosmic. The
layered copy is natural on tc_thermal, tc_all, tc_cosmic and VRC alpha; weighting on tc_all, tc_cosmic and VRC
alpha; the relax values on tc_cosmic and VRC alpha. No check was left out for an unbuilt Embree scene.

The negative checks (`CSP_ORACLE_JOIN_SKIP=1`, 300 steps, 1200 checks):

| piece left out | car | checks caught | by memory | steps caught |
|---|---|---|---|---|
| 5 grid and cast | S14 | 1200 | 1200 | 0..=299 |
| 5 | tc_cosmic, VRC alpha | 1200 | 1200 | 0..=299 |
| 6 process | S14 | 1110 | 1110 | 0..=299 |
| 6 | tc_thermal | 1092 | 1092 | 0..=299 |
| 6 | tc_cosmic | 1104 | 1104 | 0..=299 |
| 6 | VRC alpha | 1106 | 1106 | 0..=299 |

Unlike the rate's, both pieces' memory moves every step, so no other car was needed for that. Piece 6's missed
checks are wheels in the air, where it leaves what was there.

What each join compares, and what it cannot see (item 5):

| join | handed-on values compared | not seen |
|---|---|---|
| 1 | −0x60, +0x258 | +0x108 drawer, +0x220 / +0x338 TLS, the profiler scope, the cookie: no physics |
| 2 | +0x10 (until piece 6 reuses the slot at +0x6a2f20) | – |
| 3 | −0x10, −0x6c, −0x6e, +0x38, +0x40..+0x48, +0x98..+0xa0, +0xd8..+0xe0, +0x194, +0x218, +0x228, +0x310, the seven saved Tyre fields, the contact's zeroes (+0x88, −0x8), +0xb8 | the hub's matrix (+0x5e0) and the hysteresis (+0x290) are the game's own, given to the driver; the hub call's vector (`nudge`) is kind `F`'s |
| 4 | +0x1a8, +0x160, +0x78, +0x80, the path (only the grid's end break fires) | the other three paths |
| 5 | +0x18, +0x1e0, +0x288, +0x1c8, −0x6f, −0x70, +0x110 (until +0x6a375c), +0x294, +0x190, +0x1a0, +0xa8, −0x20, +0x270; the cast's +0xd8, +0x194, +0x98, +0x310, +0x228 | the ray count in esi only through the two vectors; +0xd0 is o; +0x118..+0x120, +0x4d8..+0x4e4, −0x3c, +0x54 are temporaries, each written again before its next read |
| 6 | +0x88, −0x8, +0xa8, −0x20, +0x270, +0xb8, +0x60 and the registers r12b, r13, r14 (r14 without a contact is not read) | `put_back` (o+0x2160's old value: only with the extra source); +0x22b0 of the debug app's data |

Found on the way:
- acs's load `Curve` builds its cubic spline at its first reading (`cubicSplineReady` at +0x3c, `cSpline` at
  +0x40..+0x80, 0x1402068f0). getDY / getDX on a Tyre with +0x829 set do that inside piece 6, so 8 curves' bytes
  in the Tyre change on tc_cosmic's and VRC alpha's step 0. The port's `Curve` holds the same cache off the heap: the
  join takes the game's bytes only on the step that sets the flag, and counts them.
- The prologue can change the compound at step 0, so piece 6 may write another compound's layers than the ones
  in use when the step began.
- `record::build` left the thermal object's array at +0xe8 null with a length of 3; it is built now.

Not joined: the extra contact source +0x925570 (WHEEL_CAR_CONTACTS, off by default, sized in Resume 21): `Env::extra`
is None and the join fails if CSP runs it. For the loop's builder: record e's +0x338..+0x418 and o+0x2080..+0x20e0
are not marked as written ([`SET`](../../crates/rustyac-physics/src/csp/record.rs), `Extended::unbuilt`), and o+0x760's axle
tables are the driver's to make on the first step.

Sessions left from the list: pieces 7 and 8 a half together (the single ray and the post's own cast reuse `resize`
and the cast; new are acs's track caster, the body's world-to-local and the surface table's byte 18), 9 a half, 10 one,
11 a half: **two and a half to piece 11**, then the loop, S14's row and the nine cars (about 1).

Proofs: `run_all.sh --quick --changed` chose csp: 81 of 81 identical; the wasm32 check and clippy clean. Kind `&` is
not in the csp area's cases: the joins are run by hand until the loop's row covers them.

Rerun: `bash re/scratch/taskC5l/join38.sh <k> [car] [steps]` with `SKIP=1`, `FORCE=1`, `HYST=0.02`; every car:
`re/scratch/taskC5l/r38/cars.sh`.

### C5l Resume 39: pieces 7 and 8 joined, the sizes of 9 and 10, a hole in the inventory

**8 of 11 joined and proven.** `csp::tyre_driver` runs pieces 1..=8 on the heap. Kind `&`'s end breaks for them, +0x6a39a8
and +0x6a449b, are on every path of the dispatch.

| piece | ported as | compared |
|---|---|---|
| 7, the paths without a grid | `one_ray`: G3 (`tyre_proc::track_ray` through acs's track caster) or G2 (`tyre_proc::single`, one ray of 3 m, the two vectors set to one element when either is empty) | contact, point, normal, near point, r12b, r13, r14, the vectors' first elements |
| 8, the post | `after_rays`: `tyre_post::post`; its own cast (10 m) goes through the same `cast_rays` as pieces 5 and 7 | the same, t+0x2e8..+0x410, +0x5a2, +0x604, o+0x2240, CSP's global +0x28155f0 |

The dispatch's names were wrong and are fixed: without a track caster (t+0x5a8) the step casts no ray before the post
(`Path::NoCaster`); without t+0x620 it takes the track caster's ray (`Path::Track`). +0x28155f0, the post's copy of the
noise, is read outside the step (+0x596250): the caller's to keep, from `Locals::noise`.

No car takes a path without a grid, so the join forces them: `CSP_ORACLE_JOIN_PATH=1` (by step % 12: no caster, no
t+0x620, +0x91aaa0 answering no, an empty grid through e+0xb0) and a break at +0x6a0e78, where acs has just filled the
hub's matrix and nothing has read it: the hub 1 m down, 5 or 30 m up, or on its side, for CSP and the driver alike.

Runs, 300 steps and 1200 checks each, `RUSTYAC_CSP_STRICT=1`, pieces 1..=8: **0 differ** on BDC S14 (also 3000 steps,
12000 checks), BDC 350z, BDC Miata, VRC alpha 2026, VRC lithium 2023, RSS 3 2026, tc_thermal, tc_tester, tc_all and
tc_cosmic, as they drive and with every path, branch and the hysteresis forced (no caster 12, track ray 200, single ray
300, grid 688 checks). As they drive, piece 8 really runs (the height byte is above 0 in 57 to 295 checks of a car);
height 255, the post's track caster first and the tipped probe only when forced; a sinking surface only in kind `Q`.

| piece left out (`CSP_ORACLE_JOIN_SKIP=1`) | car | checks caught | by memory | steps caught |
|---|---|---|---|---|
| 7 single / track ray | S14 as it drives | 0 of 1200 | 0 | none: every check is the grid's, where piece 7 does nothing |
| 7 | S14, paths forced | 400 | 300 | 3..=294 |
| 7 | tc_cosmic, paths forced | 372 | 300 | 3..=294 |
| 7 | VRC alpha, paths forced | 373 | 300 | 3..=294 |
| 8 post | S14, as it drives and forced | 1200 | 1200 | 0..=299 |
| 8 | tc_cosmic / VRC alpha | 1200 | 1199 / 1200 | 0..=299 |

**WHEEL_CAR_CONTACTS** stays parked: with the switch on (`Env::contacts`) the driver says so once, and the join's line
names the contact source as the open part (it fails if CSP runs it).

**A gap for the loop, found by the forcing:** with byte +0x28031ff not 1 CSP's tyre rays are ODE's, not Embree's: +0x91aac0
then casts them one by one through +0x932900 (distance = sqrt(|point − origin|²), a hit below the length). A player
gets that with `ODE_BATCH_RAYCAST=1` in general.ini. `Scene::tyre_rays` is the Embree batch only; `csp_raycast::cast` is
the ODE ray. Not a piece of the step: `Env::batch` is the caller's.

**The joins are a proof case now:** csp `join tyre step`, pieces 1..=8 on S14 as it drives and on tc_cosmic with
everything forced (the car that also takes weighting, relax values and layers by itself), about 20 s. It is left out of a
plain quick run and back with `--changed` when a file of csp, rustyac-ode, rustyac-math or csp_oracle changed. A new
piece: its number and end break in `csp.sh`. With piece 8 left out the case is DIFFERENT.

#### Stopped before piece 9: larger than its line

Resume 36 called it medium (half a session) and "the force call" a call. The call writes the Tyre and the extension's
object inside the piece, so the driver must run it on the heap, and of what it runs only the glue reads the heap today:

| part | what | state | size |
|---|---|---|---|
| 9a | G5 / G6 (`tyre_end`), then row 7 (`tyre_contact`), up to the force call +0x6a4d88 | proven; row 7's inputs (about 35) and writes (about 25) are read and written by csp_oracle only; four hub answers as closures | half to one session |
| 9b | the force call of a VERSION below 10 (S14, the BDC cars): acs's `Tyre::addTyreForces` (Vanilla's) with CSP's camber, DY / DX, getCorrectedD, dirt and `SCTM::solve` inside; G6's +0x8cae80 | each proven alone; Vanilla's function has no place for the five hooks and leaves the solve call out; solve's 60 inputs and +0x8cae80's are read by csp_oracle only | one session |
| 9c | the force call of VERSION 10 and above (VRC, RSS 3, the test cars): row 8 +0x6a84a0 and +0x69f870 | **not ported**, 2430 instructions | two to three sessions; no BDC car needs it |

9b's risk: acs fills only six of the solve input's fields there (load, slip angle, slip ratio, camber, speed, 1.0) and throws
the answer away; the tyre index, contact length, grain, blister and pressure ratio are what the stack held. Vanilla can
skip the call. CSP's solve cannot: it uses them for what it writes into the extension's object (o+0x3d0, +0x3e0, +0x3e4,
+0x4a0, +0x530, +0x540). First thing in 9b: who reads those six on a BDC car. If someone does, the oracle zeroes the bytes
(the repeatability rule).

#### Piece 10: its calls, and the hole in Resume 28's inventory

`inv.py` dropped, without a word in the table, every hook target that has no `.pdata` entry: 149 of CSP's 1029, all leaf
functions, among them the ones that only jump to their body. Counted now (`re/scratch/taskC5l/r39`: `skipped.py`,
`leafhits.py`, `grow.py`, `growhits.py`; 100 steps of S14, VRC alpha, tc_thermal): in the tyre step it hid the hook of
`Tyre::stepThermalModel` with its body, and `stepTyreBlankets`.

| function | instructions | calls S14 / VRC / tc_thermal | what |
|---|---|---|---|
| +0x6a69a0 (from +0x6a6940) | 323 | 400 / 400 / 400 | stepThermalModel's body: without extended thermals acs's own with t+0x20 scaled by o+0x2210, else CSP's inputs and step |
| +0x8c9f50 | 287 | 400 / 400 / 400 | heat per contact sector (o+0x38, +0x28, +0x244, +0x248) |
| +0x8c9d00 | 113 | 400 / 800 / 800 | its weight |
| +0x6a6fe0 | 45 | 400 / 400 / 400 | stepTyreBlankets |
| +0x8ef660 | 1566 | 0 / 400 / 400 | the layered thermal step |
| +0x8ed220, +0x8ed450 | 123, 85 | 0 / 400 / 400 | the layered inputs |

So 768 instructions more for S14 and the BDC cars, 1774 more for cars with extended thermals. Also hidden, once a step and
not the tyre step's: `TractionControl::step` (+0x69c000, body 137), `Engine::getThrottleResponseGas` (+0x5bd020),
`SetupManager::step` (+0x1159f00), `PhysicsEngine::getAirDensity` (+0x67e1a0, in C4a): to look at when the loop's row
differs outside the tyre.

Which code each of piece 10's calls will run:

| call | runs | why |
|---|---|---|
| `Tyre::stepRotationMatrix` (slot +0x27f97e8), `stepGrainBlister` (+0x27f97b8), `stepFlatSpot` (+0x27f97c0) | Vanilla's port, on the Tyre taken from the heap (`tyre_image`) | CSP calls acs's originals through its slots |
| updateLockedState / updateAngularSpeed (+0x6a0290, +0x69e640) | `tyre_finish`, over Vanilla's `stays_locked` and `angular_speed_tail` | CSP's versions, ported there |
| row 10 (+0x8c9760) | `csp::tyre_sectors` | CSP's own |
| stepThermalModel (+0x6a6940) | **to port** (the table above); inside it Vanilla's `step_thermal_model` with `csp::tyre_heat`'s hooks | CSP's body around acs's original |
| the air's pressure (+0xb102a0) | **to port**, 77 instructions; its temperature and height are `csp::air`'s | CSP's own |
| the volume curve (+0x14a6100) | `csp::lut2d` on the compound's holder | CSP's own |
| the tyre tester's curves (e+0x308) | `csp::lut` | CSP's own; null in every race |

**Sessions left**, S14 and the nine other BDC cars: 9a and 9b one and a half to two, 10 two (one for the finish, one for the
thermal body), 11 a half: **about four and a half to piece 11** (Resume 38 said two and a half for 7 to 11; 7 and 8 took
the half it gave them), then the loop and the rows, one. The cars of VERSION 10 and above: row 8 two to three more,
the layered thermals one and a half to two.

Proofs: `run_all.sh --quick --changed` chose csp: 82 of 82 (the new case among them), none vanished; clippy and the wasm32 check clean.

Rerun: `bash re/scratch/taskC5l/join39.sh <k> [car] [steps]` with `SKIP=1`, `FORCE=1`, `HYST=0.02`, `PATHS=1`; every car:
`re/scratch/taskC5l/r39/q4.sh` (as they drive, the negative checks) and `q6.sh` (forced).

### C5l Resume 40: the inventory without a candidate list, piece 9's unset inputs, the wet grip

#### The inventory, closed

Resume 28's inventory armed a list of candidates (the closure of the direct calls) and could only be as complete as that
list. It missed twice over: the leaf hooks (Resume 39), everything called only from them, and every function whose address
a crate merely names ("not ported yet" counted as ported). Now `csp_oracle` has a one-shot break, kind `!`: the first hit is
kept and the break is gone. All **47,821** functions of the DLL below its CRT (C4b's index, leaves included, and the CRT's
maths) are armed at step 0 and a 4000-step lap takes 10 seconds, so no list can leave anything out. A second run counts the
hits of what ran by window (tyre step, record step, elsewhere). The breaks do not change the drive: the physics states are
equal at every step (in 2 of 5 runs the hash of the car's raw words moved at one step; the next step's is equal again).

What a car's tyre and record steps reach and no port covers, over 4000 steps of Spa (S14, BDC 350z, VRC alpha 2026, RSS 3
2026, tc_thermal, tc_tester, tc_cosmic, tc_all; names from callers, callees and strings). Left out: functions under 25
instructions, all inline in proven pieces or std glue, and the helpers the proven pieces hold inline (+0x69f590, +0x3086a0,
+0x924dc0, +0x14a9df0, +0x14a9e80).

| rva | what | instructions | reached by | piece / task |
|---|---|---|---|---|
| +0x8cc4c0 | wet grip | 514 | all eight | 9b, **done in Resume 40** |
| +0xb43d80 | a front wheel lays its water trail | 238 | all eight | 9b, **done** |
| +0xb44200 | water cleared from a rear wheel | 229 | all eight | 9b, **done** |
| +0xb439e0 | the trail list | 173 | all eight | 9b, **done** |
| +0x6a69a0 | stepThermalModel's body (from +0x6a6940) | 323 | all eight | 10 |
| +0x8c9f50 | heat per contact sector | 291 | all eight | 10 |
| +0x8c9d00 | its weight | 113 | all eight | 10 |
| +0xb102a0 | the air's pressure | 77 | all eight | 10 |
| +0x6a6fe0 | stepTyreBlankets | 45 | all eight | 10 |
| +0x6a84a0 | row 8's body (addTyreForcesV10) | 1964 | VRC, RSS 3, thermal, tester, cosmic, all | 9c |
| +0x8cb850 | row 8's friction with the relaxation | 629 | all | 9c |
| +0x69f870 | row 8's camber and grip part | 476 | VRC, RSS 3, thermal, tester, cosmic, all | 9c |
| +0x8ca460 | 8cb850's curve (doubles) | 262 | all | 9c |
| +0x5ad600 | spline curve clamp | 26 | VRC, cosmic | 9c |
| +0x8f16b0 | its solver, one call a wheel | 3168 | VRC, thermal, cosmic, all | layered |
| +0x8ef660 | layered thermal step | 1566 | VRC, thermal, cosmic, all | layered |
| +0x8eed90 | the layered model's grip answer | 441 | VRC, cosmic, all | layered |
| +0x8fb290 | 2D table value | 282 | all | layered |
| +0x8ed5b0 | layer conduction | 205 | VRC, thermal, cosmic, all | layered |
| +0x8edec0 | a layer's mean (from 8c9d00) | 138 | VRC, thermal, cosmic, all | layered |
| +0x8f50e0 | the solver's inner step | 131 | VRC, thermal, cosmic, all | layered |
| +0x8ed220 | layered inputs | 123 | VRC, thermal, cosmic, all | layered |
| +0x8ed450 | layered inputs | 85 | VRC, thermal, cosmic, all | layered |
| +0x305eb0 | vector fill | 81 | VRC, thermal, cosmic, all | layered |
| +0x6ac0c0 | layer vector copy | 79 | VRC, thermal, cosmic, all | layered |
| +0x8e5500 | table lookup of the solver | 63 | VRC, thermal, cosmic, all | layered |
| +0x8f6740 | 2D table row | 62 | all | layered |
| +0x8e5620 | the master curve from a loaded table | 56 | all | layered |
| +0x2baa50 | its text key | 52 | all | layered |
| +0x334d80 | vector assign | 52 | VRC, RSS 3, thermal, tester, cosmic, all | layered |
| +0x334eb0 | vector assign | 49 | VRC, thermal, cosmic, all | layered |
| +0x83f500 | vector assign | 48 | VRC, thermal, cosmic, all | layered |
| +0x67e0d0 | engine air density (ported, kind `+`) | 45 | VRC, RSS 3, thermal, cosmic, all | layered |
| +0x2caf80 | vector growth | 43 | VRC, thermal, cosmic, all | layered |
| +0x8eecd0 | grip answer's lookup | 42 | VRC, cosmic, all | layered |
| +0x801490 | grid size | 21 | VRC, thermal, cosmic, all | layered |
| +0x83f440 | relaxation values reset | 50 | VRC, thermal, cosmic, all | G1, in the driver |
| +0x8354b0 | engine maps, fuel flow | 539 | VRC, RSS 3, cosmic | C4b-3 |
| +0x835270 | engine water temperature | 110 | RSS 3 | C4b-3 |
| +0x890960 | COSMIC slot 24 | 415 | VRC | C8 |
| +0x8874f0 | COSMIC step | 314 | VRC, cosmic | C8 |
| +0x307e60 | matrix rotate | 213 | VRC | C8 |
| +0x887a50 | COSMIC slot 3 | 113 | VRC, cosmic | C8 |
| +0x887db0 | COSMIC slot 21 | 90 | VRC, cosmic | C8 |
| +0x891110 | COSMIC wheel body | 69 | cosmic | C8 |
| +0x307830 | matrix product | 69 | VRC | C8 |
| +0x887c60 | COSMIC slot 4 | 68 | VRC | C8 |
| +0x16c9460 | ODE joint row (COSMIC) | 58 | cosmic | C8 |
| +0x935e10 | body force at a point | 49 | VRC, cosmic | C8 |
| +0x84dc70 | pending suspension adjustment | 29 | VRC, RSS 3, cosmic, all | C8 |


| instructions left by piece | S14 | 350z | VRC | RSS 3 | thermal | tester | cosmic | all |
|---|---|---|---|---|---|---|---|---|
| 9b | 1154 | 1154 | 1154 | 1154 | 1154 | 1154 | 1154 | 1154 |
| 10 | 849 | 849 | 849 | 849 | 849 | 849 | 849 | 849 |
| 9c | 0 | 0 | 2466 | 2440 | 2440 | 2440 | 2466 | 3331 |
| layered | 0 | 0 | 6380 | 97 | 5897 | 52 | 6380 | 6832 |
| G1 | 0 | 0 | 50 | 0 | 50 | 0 | 50 | 50 |
| C4b-3 | 0 | 0 | 539 | 649 | 0 | 0 | 539 | 0 |
| C8 | 0 | 0 | 1360 | 29 | 0 | 0 | 722 | 29 |
**S14 and the BDC cars:** 849 instructions left (piece 10) once the wet grip is in; nothing of 9c, the layered thermals,
C4b or C8 is reached. The layered thermals are 5900 to 6800 instructions, not Resume 39's 1774 (its solver +0x8f16b0 was
the part nobody had seen): four to five sessions for the cars with them.

**Outside the tyre step**, the three hooks Resume 39 named, on every extended car (CSP's car step
calls the first and the last body itself; the F2004 only enters the throttle's first lines):

| hook | body | task (`coverage.md`) |
|---|---|---|
| `TractionControl::step` +0x69c000 | +0x69c070, 139 | C4b-5 (row 56) |
| `Engine::getThrottleResponseGas` +0x5bd020 | +0x5bd0a0, 243, and the pedal map +0x835e40, 244 | C4b-3 (row 51) |
| `SetupManager::step` +0x1159f00 | +0x1159f70, 313 | C4b-5 (row 58) |

They are not alone: S14 runs 3927 instructions outside the tyre step that the F2004 (whose csp rows are equal) never runs.
CSP's own two-wheel drivetrain step (+0x5af6b0 with its callees, 1301; C4b-7, row 52), the wings (+0x6afcf0, +0x6b0120, 428;
C4b-7, row 54a), the turbo hooks and the throttle (894; C4b-3), traction control and setup (452; C4b-5) and two functions no
row has, called from the car step before the engine (+0x86b220, +0x86bce0, 719; beside the car controls' code of C8's
row 5). C4b's plan calls rows 52 and 54a "no installed car": their keys, yes, but CSP runs its own versions on every
extended car. Where those give other bits than acs's, the loop's row will differ outside the tyre.

Rerun: `re/scratch/taskC5l/r40`: `all_brk.py`, `once.sh 4000 <car>...`, `win.py breaks`, `q1.sh`, `win.py table`, `doc40.py`.

#### Piece 9's unset inputs: the same bits every time, and read by nobody on a BDC car

acs's `Tyre::addTyreForces` sets six of the solve input's fields (load, slip angle, slip ratio, camber, speed, 1.0) and
leaves six words of its frame as they are: tyre index +0x18, contact length +0x1c, grain +0x20, blister +0x24, pressure
ratio +0x28 and the simple-model byte +0x2c.

- **Where they come from.** The frame lies where the step's last call had its own: row 7 (+0x6a70c0, +0x48, then
  +0x6a7190). Its prologue saves xmm12 and xmm11 at exactly those words, and nothing writes there again. The step holds
  1.0 in xmm12 from +0x6a063b on (a `movss`, the other lanes 0) and CSP's abs mask in xmm11 (+0x6a1415, +0x6a3960, +0x6a397a), except
  on G5's tilt (+0x6a44ed..+0x6a47a6, the normal more than acos 0.96 off the hub's up axis), which leaves the tilted
  normal's x there with lanes of 0. So: index = the bits of 1.0, contact length = grain = blister = 0, pressure ratio = the
  NaN 0x7fffffff (or the tilted x), simple model = 0xff (or 0).
- **Two runs give the same bits:** 15,996 calls of S14's lap, twice, byte for byte; 79,706 calls of a 20,000-step lap and
  4000 steps of each other BDC car: always `3f800000 0 0 0 7fffffff 7fffffff` (`CSP_ORACLE_SOLVE=unset_log`).
- **Who reads the answers.** acs throws solve's output away. CSP's body stores values made from them in the extension's object:
  o+0x3d0, +0x3e0, +0x3e4 (the pressure), +0x530, +0x540 (the blister). Their only readers in CSP's car code are the body
  itself, in the same call, and row 8 (+0x6a84a0, +0x69f870, +0x8cb850), which a tyre of VERSION below 10 never runs.
  Replacing the six words by zeros or by index 3, length 0.27, grain 40, blister 60, ratio 0.6 (`unset_zero`,
  `unset_other`) leaves S14's 4000 steps equal.
- **So:** nothing is masked or left out. The driver hands the port's solve these words by the rule above, and the join
  compares o+0x3d0 .. +0x540 with the rest of memory.

#### The wet grip

`csp::tyre_wet` ports +0x8cc4c0, which CSP's stepDirtyLevel hook calls on every extended car, dry or not (byte e+0xb6): the
grip from the water on the tyre, the tread left under the contact, speed, load, dust and road, on Fx, Fy, Dx and Dy; a push
at the hub against the rolling; and, for a front wheel, the value at o+0x7d4. `Trails` is its list at +0x28177c0: each front wheel
lays a trail of 16 points where it cleared the water, and a rear wheel on it stands in less. A CSP quirk, kept: the trail's
"in use" byte is only set when wheel 3 lays one, and CSP only passes wheels 0 and 1, so no car's trail counts but the
first's, which skips that test.

Proof, kind `%` at +0x8cc4c0, the port on copies of the car, e, o, the compounds and the trails, every byte compared at the return:

| run | calls | differ |
|---|---|---|
| S14 4000 steps, VRC alpha, tc_cosmic, tc_thermal, BDC Miata 2000, as they drive | 47,992 | 0 |
| S14 with water 0.1 to 10 mm (`CSP_ORACLE_WET`), with rain, the bounds' refresh, the exponent's source, dust, no tread list, a jump, no load | 71,980 | 0 |
| tc_cosmic and tc_thermal wet | 16,000 | 0 |
| two cars on one another's trails (a stand-in for CSP's avatar list) | 31,984 | 0 |
| byte e+0xb6 off | 7,996 | 0 |

It is in csp's `kinds bdc_streetspec_s14_v4`, whose second run now drives wet.

#### Piece 9 joined for VERSION below 10 (the BDC cars): 9 of 11

`csp::tyre_force`: G5 / G6, acs's own addGroundContact and addTyreForces on the Tyre's image with CSP's hooks (getDY / getDX,
getCorrectedD, solve, the dirt step with the wet grip), row 7 from VERSION 10 on. The join (kind `&`, end +0x6a511d; from
VERSION 10 on the force call +0x6a4d88, where the driver stops: row 8 is not ported) also compares every force handed to the hub and
the body, and the water trails. Found by it: the camber there is acs's (no record on the thread), acs's dirt step reads the surface through
t+0x410 and not the mixed ground it is handed, row 7 stores the wear factor t+0x39c.

| run (`re/scratch/taskC5l/r40/q9.sh`, `join40.sh 9`) | checks | differ |
|---|---|---|
| S14 3000 steps; the nine other BDC cars 300 each | 22,800 | 0 |
| S14 wet, every path and branch forced, 3000 steps (2746 without a contact); wet alone 1000; Miata forced 300 | 17,200 | 0 |
| VRC alpha, VRC lithium, RSS 3, tc_thermal, tc_tester, tc_cosmic, tc_all, up to the force call, as they drive | 8,400 | 0 |
| piece 9 left out: S14, Miata, tc_cosmic as they drive; S14 forced | 4,800 | 1200, 1200, 1200, 1129 caught |
| tc_cosmic and VRC alpha with every path forced: with a contact (G5's tilt 76 and 64 times among them) | 1,772 | 0 |
| **open:** the same without a contact | 628 | 328 and 298 |

The forced rows first had 32 more differences, on a contact: the join's forcing wrote SIDEWALL_LOSS_FACTOR_Z (the compound's +0x170) into
CSP's memory, and row 7 in the port reads the loaders' compound, so the damping (o+0x5c0) differed. Row 7's own check (kind `A`) said the
same; both were the test's. The forcing writes the port's compound too now (`join.rs` `force`). What is left is the layered thermals'
grip (+0x8eed90, 321 lines of pseudocode with five callees, of the layered thermals' 5897 to 6832 instructions), asked by +0x8cae80
when the hub is lifted off the ground; the driver answers 1 and says so. No BDC car has layered thermals.

**Resume here:**
1. The open row: +0x8eed90, with the layered thermals (VRC, RSS 3, the test cars), not before.
2. G5's tilt runs in the forced joins of tc_cosmic and VRC alpha (equal), but the word it leaves for the solve (the tilted x) is read only by
   acs's force call of a VERSION below 10, and no BDC car tilts: that word is from the code alone.
3. Done: csp's case `join tyre step` runs pieces 1..=9 on S14 as it drives and on S14 wet with every path forced, and tc_cosmic forced
   to piece 8 (piece 9 there reaches +0x8eed90), about 30 s.
4. The sctm / contact / slip kinds still read their inputs in csp_oracle; `solve_at`, `tyre_contact::with_mem` and `tyre_slip::read_in` can replace that.
5. Piece 10 (849 instructions: two sessions), then 11 (a half), then the loop and S14's row (one): about three and a half sessions for the
   BDC cars. VERSION 10 and above: row 8 two to three more, the layered thermals (with +0x8eed90) one and a half to two.

### C5l Resume 41: piece 10's five functions

Piece 10's own functions are ported and proven alone, each against CSP in the game's process (csp_oracle kind `+`, `therm.rs`), as
the cars drive and with every branch forced; the join of piece 10 is not started.

| Function | Port | How it is proven |
|---|---|---|
| stepThermalModel's body +0x6a69a0 (323 instructions) | `csp::tyre_therm::body` on the heap; every call out is the caller's (`Call`) | entry to return on a heap copy, every byte compared; each call caught at its call site (arguments, the Tyre before) and its return (the Tyre after, put in) |
| the blankets +0x6a6fe0 (45) | `tyre_therm::blankets`: the temperature setTemperature's hook gets, the byte t+0x64c | its own entry; setTemperature itself is heat.rs's (Resume 30) |
| the sectors' heat +0x8c9f50 (291) | `tyre_therm::sector_heat`: the vector grown (moved, zeros), the sum o+0x28, the counter o+0x248, the debug page | every byte, a moved vector by its contents |
| its weight +0x8c9d00 (113) | `tyre_therm::weight` with CSP's double `exp` (+0x1dc3410, UCRT's FMA3 body, now `rustyac_math::csp::exp`) | the answer's bits; `exp` alone on 2^32 random inputs and 13 edge ones (`CSP_ORACLE_MATHS=exp`), 0 differ |
| the air's pressure +0xb102a0 (77) | `csp::air::pressure` (divides by the temperature, not by its inverse as the density does) | the answer's bits |

| Run (steps) | calls of each | differ |
|---|---|---|
| S14 3000; the nine other BDC cars 300 | 22,800 | 0 |
| VRC alpha, VRC lithium, RSS 3, tc_thermal, tc_tester, tc_cosmic, tc_all, 1000 each | 28,000 | 0 |
| forced (`CSP_ORACLE_THERM=scale,back,warm,shrink,version,pressure,infinite,weight,plain`): S14 1500, VRC alpha 1000, tc_thermal 1000, RSS 3 600; Miata 600 and VRC lithium 300 with fewer keys | 20,000 | 0 |

The forcing reaches every branch of the body (scaled and scaled back on 1 and 2 counts, the infinite input, versions below 5 and from
6, the model's own add-input hook and the layered calls), the blankets coming off and the compound's temperature, the vector grown and the
average, and the weight past 0 (no installed car gives it a factor: the compound's +0x1a0 is 0). Two traps: the Tyres live inside the car
object (copy the car's two read fields, not the car), and the body stores its input before the finite test, so a NaN's bits are SSE's
(`tyre_finish::mul`, first operand's NaN). The layered thermals' calls (+0x8ed220, +0x8ed450, +0x8ef660) and the weight's layered
temperature +0x8edec0 stay unported (`unproven:` once, the contact patch's taken); the check replays their object as CSP left it. The
pressure's caller logic (the flag's two altitude globals, the plane height +0x1150ae0, no conditions, a NaN altitude) is the oracle's
here and the join's next: only the flag set with a height ran. csp's case `kinds bdc_streetspec_s14_v4` runs the five as a third run
(a run's folder is named up to the first capital or `+`: the whole list ran past MAX_PATH and CSP faulted at start).

Piece 10's join is larger than one more step: G7 (`tyre_finish::finish`) works on a `Wheel`, and its calls need acs's
stepThermalModel with CSP's thermal hooks on the heap (`csp::tyre_heat`'s add input, cp, set temperature, practical, step) where the
vanilla port calls its own model, stepRotationMatrix / stepGrainBlister / stepFlatSpot through `tyre_image` and a `TyreCar` on the heap,
row 10 (`csp::tyre_sectors`) written into the record's vectors, the volume curve and the pressure with its inputs. About one session.

**What the loop needs that no join shows** (Resume 42 and after): ODE_BATCH_RAYCAST=1's ODE rays (the batch path, not the scene's);
WHEEL_CAR_CONTACTS (wheel against car contacts, gate only so far); the Surfaces FX log line (ext+0x268); the order of the four wheels
inside RollingChassis::step_tyre (o+0x248, the sectors' vectors and the debug page are per car, written wheel by wheel); the cosmic
suspension's own wheel speed (G7's `cosmic_speed`, not ported); the tyre tester's curves (e+0x308, null in races); the pressure's
caller logic above; the "INFINITE TIRE THERMAL INPUT" log line.

**Order for VERSION 10 and above, after the BDC cars drive:** row 8's force call (two to three sessions), then the layered thermals with
+0x8eed90 and the body's layered calls (one and a half to two). Not started.

**Resume here:**
1. Piece 10's join (about one session): G7 with the calls above in the tyre driver, `END` +0x6a582b in `join.rs`, `join tyre step` to 10.
2. Piece 11 (G7 part 2, `tyre_finish::torque`) and its join (a half).
3. The loop behind `--csp-core`, S14's row and the nine other BDC cars (one). About two and a half sessions for the BDC cars.

### C5l Resume 42: pieces 10 and 11 joined, 11 of 11

The tyre step's driver (`csp::tyre_driver::step`) now runs all eleven pieces on the heap: piece 10 (`tyre_force::finish`, G7 part 1,
+0x6a511d..+0x6a582b) and piece 11 (`tyre_force::torque`, G7 part 2, ..+0x6a5bda). Vanilla's port is not rewritten: acs's own
calls run on the port's `VanillaTyre` with the heap's Tyre carried in and out, and Vanilla's results are unchanged (its callers pass
no hooks).

**What crosses for piece 10.** G7 itself works on a `tyre_finish::Wheel` (36 Tyre fields, `Wheel::load` / `Wheel::store` at the
heap's Tyre). Around each call it makes into acs:

| Call (site) | Heap → port | Port → heap |
|---|---|---|
| stepRotationMatrix (+0x6a5429), stepGrainBlister (+0x6a5626), stepFlatSpot (+0x6a563e) | `Wheel::store`, then `tyre_image::take`: `csp::tyre_image`'s 151 members (the thermal model's scalars +0x420..+0x4f8 among them) | `tyre_image::put` of the 151, then `Wheel::load` |
| the thermal step's body (+0x6a547e → +0x6a69a0, `tyre_therm::body` on the heap) calling acs's stepThermalModel | the 151, and each thermal patch's `t` and `input_t` (+0x18, +0x1c of the 40 bytes at t+0x428; the links are the port's own `buildTyre`) | the 151 and the two per patch |
| its sectors' heat (+0x8c9f50, `tyre_therm::sector_heat` with `weight`) | nothing: it runs on the heap | o+0x38's vector (grown on a car's first step), o+0x28, o+0x244, o+0x248, the debug page |
| row 10 (+0x6a5470 → +0x8c97a0, `csp::tyre_sectors::sectors`) | the contact length o+0x270, radius, angle, n, m | o+0xf8's weights (`assign(n, 0)`) and o+0x98's triples (`clear`, `push_back` each), MSVC's growth either way |
| the air's pressure (+0xb102a0) | the altitude global, the conditions, y and the plane height (the game's, `FinishEnv`) | its answer into G7 |
| G7's own writes | | o+0x2270 + 4w = 0, o+0x2120 + 4w = the brake, the debug page (slip +0x194, +0x174/+0x17c per axle, +0x2460) |

acs's stepThermalModel runs with CSP's hooks (`tyre::ThermalHooks`, `tyre_force::Thermal`) where CSP hooks it: addThermalInput's body
(`tyre_heat::add_thermal_input`), the step hook (+0x6adb60: acs's step, then the practical temperature into +0xc8 and its grip curve
into +0xc4 through `tyre_heat::step_grip`) and the blankets (`tyre_therm::blankets`, then setTemperature). A record with thermal blocks
(o+0x238 ≠ 0) is CSP's own thermal step: `unproven:` once. Also left `unproven:` (once each): the cosmic suspension's wheel speed, the
tyre tester's curves and pressure (e+0x308), the volume holder's table +0x14a6100 (the game's, asked through `FinishEnv::volume`).

**Piece 11.** r13 at G7 is rbp+0x258 (reloaded at +0x6a4ec6 and +0x6a504a), the hub the prologue swapped out of t+0x3a0: 0 on 4305
(no CSP code sets t+0x5a4 bit 2), so `TorqueIn::held` is `Locals::hub_set`, not the mix slot. The torque goes to the hub (vtable +0x20,
`Suspension::add_torque`) and e+0x498 + 12w, and CSP leaves it at rbp-0x20 (`Locals::torque`). A cosmic suspension: `unproven:`.

**The join.** `END` has +0x6a582b and +0x6a5bda. `enter` copies the volume holder (`[o+0x20]+0x190+8·axle`, a static in CSP's data);
`follow` follows the thermal patches, row 10's two vectors and the tread's sectors; the port's Tyre gets `buildTyre`'s patch links and
the performance curve. Checked besides the heap: the debug page (G7's slip, its per-axle and +0x2460 values, the sectors' sum, weight
and average, piece 11's dot +0x184 and travel +0x22d0). `enter` puts 0xffffdead in piece 11's two, so a value CSP writes and the port
does not shows. The `GameCar` answers the thermal step's questions from the game (ambient +0x100 and road +0x104 of PhysicsEngine,
blankets +0xb8, speed car+0x3e90, sleeping car+0x3d94 > +0x3e28).

Forcing (`CSP_ORACLE_JOIN_FORCE`, breaks `6a5483&,6a549d&` and `6a582b&`): by step % 4 the altitude global +0x27fa4e0 NaN, 1500 m, or
no conditions (+0x2814e40 null), put back at +0x6a549d; on odd steps a strut's or multilink's kind (+0x36: 1, 3 have no torque, every
BDC car) made 0 at +0x6a582b so the torque, its dot and the hub's torque call run. The kind goes back as the end break starts (the
port's earlier pieces read the suspension then) and only piece 11 gets the 0. The flag-0 altitude global (+0x27fa488) and the
height's default 0.5 (no object) are not reachable from G7.

| Run (steps) | checks | differ |
|---|---|---|
| S14 3000 as it drives | 12,000 | 0 |
| 350z, AE86, Altezza, Aristo, E36, Miata, R32, RX-7, S13, 300 each as they drive | 10,800 | 0 |
| the same nine forced (paths, hysteresis 0.02, wet, air, kind), 300 each: air forced 900, torque 600 each | 10,800 | 0 |
| S14 forced 1000: air forced 3000, torque 2000 | 4,000 | 0 |
| VRC alpha 2026, RSS 3, tc_thermal, tc_tester, tc_cosmic, tc_all, 300 each (VERSION 10: they stop at row 8's force call, G7 not reached) | 7,200 | 0 |

Negative checks (`CSP_ORACLE_JOIN_SKIP=1`): piece 10 left out on S14 and Miata: 1200 of 1200 differ (the thermal patches, the Tyre's thermal members, the record's vectors);
piece 11 left out: 1200 of 1200 differ (the debug page's travel, still 0xffffdead on the port's side).

csp's case `join tyre step` runs S14 to piece 11 as it drives and forced (wet, paths, hysteresis, air, kind), and tc_cosmic to 8.
The wasm32 check (rule 36) passes.

**Resume here (stage B):** the loop at `RollingChassis::step_tyre` behind `--csp-core` (the order of the four wheels, o+0x248 and the
debug page per car), the unproven list above, S14's row and the nine other BDC cars, then driving by hand.

### C5l Resume 42 stage B: stopped before the loop (rule 32)

The loop is more than the one session the prompt gives it. Nothing outside `csp/` calls `tyre_driver::step`, and every
input the joins hand it is the game's: `join.rs` copies the Tyre (0x858), record e's blocks, e+0x1f8's filter object, the
held table (+0x2856a60), the wheel's vectors (e+0x338/+0x358/+0x398/+0x3d8, o+0x2080, the thermal patches t+0x428, row 10's,
the tread's sectors), the axle rows o+0x760 and the volume holder, and its `Env` asks the game for the rest. What the loop
needs that no code builds yet from rustyAC's own car and track:

| Part | What | Size |
|---|---|---|
| B1 | the per-car heap at the core's creation: the Tyre's whole 0x858 (`tyre_image`'s 151 members plus the links t+0x3a0, +0x5a8, +0x620, +0x628, +0x640, +0x648, the flags +0x5a4, +0x419, the patches t+0x428), e+0x1f8's object, the held table, the empty vectors, the axle rows (+0x8cd060's call on the first step), the volume holder; each block compared with the game's in `join.rs`'s `build` the way the car images are | one session |
| B2 | the `Env` from rustyAC's track: CSP's 200-byte surface and its 48-byte table entry (+0x28173a0) built from `surfaces.ini` and CSP's keys, compared with the game's on Spa; the Embree hit's mesh to that surface; acs's track caster = the port's ray; the body's and the hub body's frames (+0x5f4420); the air (altitude, conditions, +0x1150ae0's height); the wet world (rain, other cars, trails, avatar) | one to one and a half |
| B3 | the loop at `RollingChassis::step_tyre`: wheels 0..3 in order on one heap, the Tyre put in and taken back into the port's `VanillaTyre`, forces through `with_tyre_ports`' hub and car, the `unproven:` lines (the stage's item 2), the smoke run | a half to one |
| B4 | S14's row to 4000 steps, the nine other BDC cars with `RUSTYAC_CSP_STRICT=1`, each difference to its piece | one to two (what the rows find) |

About three and a half to five and a half sessions for the BDC cars to drive, against one. Not started: no code changed.

### C5l Resume 43: B1, the driver's memory from rustyAC's builders (B2 not started: IDA down)

Item 0: Super's merge of `web` (Task Q3) had left `crates/rustyac-math/src/csp.rs` and `tools/csp_oracle/src/main.rs` in
conflict; resolved in one commit (both tests kept; break letters with `'@' | '='`, master's `'!'` block before Q3's dispatch,
`generic::finish()` on the report line). After it: `join tyre step` IDENTICAL (S14 natural and forced to piece 11, tc_cosmic
forced to 8, 1200 checks each), `kinds bdc_streetspec_s14_v4` IDENTICAL (42 lines), `generic ports` IDENTICAL (12 ports).

**The OWN join** (`CSP_ORACLE_JOIN_OWN=1`, `join.rs`): on the car's first step the driver's blocks come from
`csp::record::build` (record e, the object, the compound entries, their vectors, thermal objects and layers) and are moved to
the game's addresses (pointers into a built block rewritten); the Tyre gets only `tyre_image::put`'s member bytes; the axle
rows o+0x760 come from `tyre_grid::table` (count o+0x74c, step o+0x758, the axle's Tyre width +0xc and radius +0x10); the held
table (+0x2856a60 + 32 * car+0x3238) is built null. The heap is then kept from step to step: the game's copy is not made again,
each step's driver output stays, so the comparison at step 300 is the drift. `RUSTYAC_CSP_STRICT=all` lists every byte read
that no builder wrote, once, and goes on (`re/scratch/taskC5l/r43/inv.py` groups them).

| Block | Bytes | Equal at the first step | Equal after 300 steps |
|---|---|---|---|
| record e | 0x6f0 | yes (426 written) | yes |
| e+0x210's object | 0x22a8 | but o+0x778 / o+0x790 (+0x8cd060's two other tables, not ported, no piece reads them: left unwritten) | yes, with o+0x490..+0x49c and o+0x2040 the game's each step (below) |
| compound entries, their vectors, thermal objects, layers | 0x5f8 each + vectors | yes | yes |
| Tyre (members) | 0x858 (151 members) | yes | yes |
| axle rows o+0x760 | 2 x 96 | yes | yes |
| held table | 32 | yes (null) | yes |
| car / physics / avatar links | `record::link_car` / `put_car` | yes | yes |

Driver on these blocks: 1200 checks over 300 steps, **0 differ**, on BDC S14, 350Z and AE86. Two object fields are written by
CSP outside the eleven joined pieces each step and are the game's in the OWN run, as rustyAC's loop (B3) must give them:
o+0x2040 (the ring's step count, read by `tyre_contact.rs` for o+0x80c's ring slot; +1 a step) and o+0x490..+0x49c (one
float a wheel, from step 2; their writer not found, IDA was down). Bytes read that no builder wrote (S14's last run), what
B1 still has to build: record e's 47 (+0xb4 .. +0x478, outside `record::SET`), the object's 36 (the tread's o+0x38 + 24w and
the relax vectors' o+0x2080 + 24w headers), each Tyre's +0x54, +0x5a4, +0x5a8, +0x620 (16 in the car block), and four 72-byte
vectors' +0x18 / +0x1c every 0x28 (the wheels' vectors, still the game's copy). On S14 e+0x1f8 (filter), e+0x308 and e+0x310
are null; the volume holder (k >= 10) and the empty vectors stay the game's copy: not built in this resume.

Proof: `join tyre step` runs a fourth drive, `join_bdc_streetspec_s14_v4_own` (OWN, STRICT=all): 1200 checks 0 differ, every
builder line differ 0 but the object's 32 bytes at +0x778, the held table line.

**Speed (item 5)**, the join's wheel step timed in the release oracle on S14, 1200 wheel steps (a web proof run sharing the
machine): whole step median 441 us (90% 485, 99% 700); of that the game's ray batch and track caster 66 us; **the port alone
375 us** median (an earlier run with less load: 140 us whole). At 333 Hz (3 ms a physics step) four wheels are 1.5 ms: half
the step for one car, about ten times real time for 20 cars (with the 140 us figure: 19 % and 3.7 times). Far over a few
percent. Not profiled; the likely cost is `csp::heap`'s `Mem`: every member read is a binary search over all blocks plus a
scan of the per-byte written flags. The fix for B3: a production `Mem` without the written flags (they stay under
`RUSTYAC_CSP_STRICT`) and the wheel's blocks found once a step, not per read; profile first.

**Resume here:** B2 (needs IDA: CSP's loader of the 48-byte surface entries +0x28173a0 and o+0x490's writer), then item 4,
the whole step on B1 + B2 only, then B3 and B4.

### C5l Resume 44: the speed fix (profiled), and the redesign as its own task

**Profile first.** Timers around the eleven pieces and their calls (S14, join 11, 300 steps, 1200 wheel steps; taken out
again). The guess of Resume 43 was half right: a member read was a binary search over 18 blocks (cheap) plus the written-flag
scan (not cheap), but a third of the step was per-step copies and allocations: the whole 0x858-byte Tyre image copied out
and back around every call of acs's on the port's tyre (8.5 a wheel step), `tyre_frame::writes` naming 39 outputs with
`format!` every step, `tyre_d::linear` building a `Curve` from pairs every call. About 1570 reads and 2550 writes a wheel
step go through `csp::heap`.

**Fixes** (each on the shipped path; tests and `RUSTYAC_CSP_STRICT` keep every check):
- `heap.rs`: the written-byte check runs only when strict (`cfg!(test)` or `RUSTYAC_CSP_STRICT` set); the player's run
  reads plain bytes. `Heap::view` / `view_mut` give a block's bytes in place (`Mem::bytes` is a copy of `view`). A block is
  found through a 4 KB page table (the first block on each page) instead of a binary search; csp_oracle's copies at the
  game's addresses span too much for it and keep the search. A micro bench of 4100 reads: 64 us with the search, 21 with
  the table.
- `tyre_force.rs` `take` / `put`: the Tyre image read and written in place (no 0x858-byte copies).
- `tyre_frame::targets`: the 39 outputs as (address, bits) in an array; `writes` (the names, for csp_oracle) is built on it.
- `curve::linear_value`: `Curve::get_value`'s lookup on two slices; `tyre_d::linear` uses it without building a curve.

**Before and after** (quiet lock, release csp_oracle, S14 on the builders' blocks (OWN), strict off as the player's run,
two runs each; rustyAC-web's proof run not running):

| | whole wheel step median | 90% | 99% | the game's ray batch + track caster | the port alone |
|---|---|---|---|---|---|
| before (226a8cc7) | 207.3 / 206.8 us | 320 / 336 | 412 / 493 | 25.4 / 25.7 | 181.7 / 181.1 |
| after | 124.2 / 125.3 us | 199 / 204 | 215 / 267 | 23.2 / 23.6 | 101.0 / 101.6 |

Join checks 1200 over 300 steps, **0 differ** in all four, steps hash c10e43c68b19e525 in all four. Vanilla's tyre step
(`RollingChassis::step_tyre`, same lap tape cut to 300 steps, AE86 / F2004 / 370Z; S14 itself will not run Vanilla) is
about 3.5 us: the CSP wheel step is about 35 times it.

What it means at 333 Hz (3 ms a physics step), on one thread: one car's four wheels 0.83 ms before, **0.50 ms after (17 %
of the step)**; 20 cars (80 wheels) 16.6 ms before, **9.9 ms after: 3.3 times real time** on one thread. Super's target:
a 20-car CSP grid in real time = about **35 us a wheel on one thread** (3 ms / 80). Not reached; that is the redesign below.

#### Task C5l-S (the redesign, sized): 20 CSP cars in real time

**Threads first: yes, cars can be stepped on separate threads here.** rustyAC already steps the heavy part of every car on
the game's pool (`engine/mod.rs` `step_cars`: AI drivers asked first in creation order, then the game's split, the first
`cars / workers + 1` cars on the calling thread and one task each for the others; `worker_threads` gives half the logical
CPUs for the default key, 8 workers on this 16-thread PC). Each car's CSP memory (its `Heap`, record, object, Tyres) is its
own, so the tyre driver runs inside each car's own step like the game's. With 8 workers, 80 wheels at 124 us are about
1.1-1.3 ms of the 3 ms step: **real time for 20 cars on this PC as the code is now**, once B3 wires it. What a threaded
driver needs (part of B3, not extra):
1. the driver's state per car and `Send` (the `Env` holds `RefCell`s and references into one car's memory: fine per car,
   not shared between cars);
2. the one cross-car piece, the wet trails (`tyre_wet::Trails`, +0xb43d80 / +0xb439e0 write a car's trail, +0xb44200 reads
   the cars nearby). Answered in Resume 45 (IDA): no lock. The trails are one array of all cars (+0x28177c0, 1376 bytes a
   car: four wheels of 336, a ring of 16 points); +0x8cc4c0 calls the write (+0xb43d80, 0x1808cc86b) then the read
   (+0xb44200, 0x1808cc87a) for each wheel in turn, and the read walks every other car's trails (skipping only its own car's
   same wheel; distance² under 10000, then a box, then |dy| under 20). So CSP reads the live array: this step's trail for
   cars already stepped, last step's for the rest. **Answered in Resume 46 (IDA): CSP itself steps the cars on worker
   threads.** CSP replaces `PhysicsEngine::step` (hook +0x67ede0); its cars part (+0x67e2e0) calls the `Car::step` hook
   (+0x58afc0, which reaches `Car::stepComponents` +0x58b790, the tyres, the stepDirtyLevel hook +0x6a65e0 and +0x8cc4c0)
   in a plain loop only for one car or with no LLTP threads (dword +0x267b338); with two cars or more it hands one index
   per car to its LLTP pool (+0x5864f0, threads "LLTP (%d)", the calling thread taking indices too, +0x586440) and spins
   until all are done. The trails have no lock, so in the wet a car within 100 m of another reads that car's trail of
   this step or the last depending on which thread got there first: CSP's result there is timing-dependent and has no
   single right answer. B3 needs no grouping: rustyAC's own split (any order, any thread) is as right as CSP's. One car
   (every join run) is the plain loop, so the 0 differ there stands;
3. the track ray / caster the driver calls (B2) shared read-only.

**One thread at 35 us** (machines with 4 or fewer logical CPUs get no workers: `worker_threads` returns 0 below 4) is the
big part. Where the 101 us of the port still go (the timers' means, before the last fixes): the contact and force call
(piece 9, `tyre_end::contact` with the solve hook) about 30, the finish (piece 10: rotation, thermal step, grain, flat
spot through acs's tyre) about 25, the grid caster and the frame about 10, the rest under 10 each; underneath all of them
about 4100 member reads and writes through the heap, now about 5 ns each (20 us). Reaching 35 us means:
- the Tyre as the port's `VanillaTyre` itself on the shipped path, not an image taken in and put back 8.5 times a step
  (the image stays for the oracle and the tests): 1 session;
- the hot members of the record, the object and the Tyre as typed fields (a struct per block read once a step and written
  back once) for pieces 9 and 10 and the thermal step, with `csp::heap` kept as the checked image in tests: 2-3 sessions
  (about 300 member reads move; the join must stay 0 differ after each piece);
- the SCTM solve's 340-word table read once a car, not once a solve: part of the above.
Sized **3-4 sessions** for one thread at 35 us, done after B3 (threads alone may make it unnecessary for most PCs).
Proof: the join's step time line under the quiet lock, 0 differ on the three BDC cars.

### C5l Resume 45: B1 finished, B2's surface table, the trail answer

`RUSTYAC_CSP_STRICT` = `0`, `false` or empty is now off (`heap::strict_on`). Runner: `re/scratch/taskC5l/r45/join45.sh`
(join44.sh with the short lock), `b1cars.sh` (the ten BDC cars), `surf.sh <track>...` (the surface table alone).

**B1's last 387 unwritten reads**, each from its CSP writer (IDA):
- the record e (+0x7eb2a0, the record's constructor): +0xb4 = 0xff000000, +0xbc..+0xc8 zero, +0x1f8..+0x268 zero,
  +0x290..+0x330 zero, +0x338..+0x414 the per-wheel 16-byte lists zero (eh-vector-ctor, 4 × 0x10 at +0x358/+0x398/+0x3d8),
  +0x458..+0x488 zero; +0xc4 = 1.0 is CSP's `TyreThermalModel::reset` hook (+0x6ae230, 0x1806ae2bb). The loader
  (+0x7edca0) writes only +0xb5..+0xb7. `record.rs` SET has the 16 ranges.
- the object (+0x8bafe0): eight empty 0x18 vectors (+0x38, +0x98, +0xf8, +0x168, +0x1c8, +0x330, +0x400, +0x2080), +0x490,
  +0x498 and +0x2040 zero: built empty, `Extended::unbuilt` no longer lists them.
- each Tyre: CSP's `Tyre::init` hook (+0x69de90) zeroes +0x54, +0x5a2, +0x5a4, +0x62c (`record::tyre_init`); +0x5a8
  (rayCollisionProvider) and +0x620 (rayCaster) are acs's, the caller's (rustyAC's track), the join copies the game's.
- the four 0x5a0 arrays at t+0x428 (+0x18 / +0x1c of each 40 bytes) are acs's thermal patches' temperature and input:
  the port's model's members; the join copies the game's when it joins piece 10 or later.
S14, 300 steps, join 11 OWN STRICT=all: 1200 checks 0 differ, the builders 403 differ 0, **0 unwritten reads**.
Ten BDC cars (`b1cars.sh`, Spa, 300 steps, join 11, OWN, STRICT=all; S14 / 350Z / AE86 / Altezza / Aristo / E36 / Miata /
R32 / RX-7 / S13): each 1200 checks **0 differ**, **0 unwritten reads**, no panic; the builders differ only at o+0x778..+0x7a8
(+0x8cd060's two tables nobody reads, `h.forget`), S13 the one car where its first byte happens to match.

**B2's surface table** (`csp::surfaces::Table`): CSP's hook +0x1189620 on `SurfacesManager::loadSurfaceDefinitions`
(a map of `WALL` alone: `WALL` gets index 0 and a fixed entry, type 9), then each `[SURFACE...]` section whose KEY acs knows
gets the next index (SurfaceDef +124) and its 48-byte entry (+0x6efcc0 then +0x6edd00): word 12 the KEY's place in CSP's
registry, 14 Perlin noise, 15 octaves, 16 the type (`_EXT_SURFACE_TYPE`, else the WAV name), 17 loose, 18 sinks, 19 typed;
floats +0 abrasion, +4 wear, +8 persistence, +20..+44 the `_SFX_*` force and damping (defaults by type and
`_EXT_SURFACE_TYPE_MODIFIER`, then clamped). Ice and snow set the surface's grip 1 and dirt 0. `csp_oracle` compares the
table on every CSP track run (`B2 surfaces` line; `CSP_ORACLE_SURFACES=1` stops there): **Spa 23 entries, Montreal 12, 0
differ** (types 0, 1, 2, 4, 6, 9). No installed track has `_EXT_` / `_SFX_` keys: those paths have the unit test only.
Not ported: +0x6ee8e0's per-track patches (embedded table + surfaces_fx.ini `ALTER_SPECIAL_SURFACES`; CSP logs
"[SFX] Found surface type patch" when one applies, Spa and Montreal have none).

**What Resume 46 was given (the writer and item 5 done there):** Left of B2: the ray hit's surface from rustyAC's track (the mesh's
SurfaceDef from rustyAC's SurfacesManager, its +124 from `Table::index`), the track ray from rustyAC's meshes (the join's
`rays::port_batch` builds its scene from the game's mesh list), the frames (+0x5f4420), the air, the wet world, and the
writer of o+0x490..0x49c and o+0x2040 (IDA, three searches: only the constructor's zeroes and the loader's +0x2040 at
0x1808bd2c7 are direct; the writer goes through a computed pointer; reader of +0x2040 at 0x1806a81e7). Then item 5: the
driver on B1 + B2 alone beside the game, 300 steps on S14.

### C5l Resume 46: the object's two writers, the threads answer

Runners: `re/scratch/taskC5l/r46/join46.sh` (join45.sh, its own tag), `b1cars.sh` (the ten BDC cars),
`objwatch.sh [car] [steps]`.

**The writers of o+0x490..0x49c and o+0x2040**, found at run time: `CSP_ORACLE_WATCH_OBJ=1` (csp_oracle) sets
write watchpoints (debug registers on every thread of the process) on car 0's object at its first step and logs each
writer with its callers. Both are CSP hooks outside the tyre step, read in IDA:
- +0x2040 (8 bytes): CSP's `Car::stepComponents` hook (+0x58b790) adds 1 at 0x18058bd0c, once a car step, after the
  tyres (the tyres of step 0 read 0); `tyre_contact` reads its low 7 bits.
- +0x490 + 4·wheel: CSP's `Drivetrain::step` hook (+0x5ade80; the object is its record's +0x210) copies each Tyre's
  `status.feedback_torque` (+0x334, car+0xe5c / +0x16b4 / +0x1f0c / +0x2764) after acs's step; the next step's tyres
  read it. (The same hook also scales the throttle around acs's step and writes the drivetrain's +0xc8 / +0xcc from
  [e+0x1e8]: the drivetrain's, not the tyre's.)
`record::count_step` and `record::drivetrain_copy`; the OWN join runs them once a car step in place of copying the
game's bytes. Ten BDC cars (`b1cars.sh`, Spa, 300 steps, join 11, OWN, STRICT=all): each 1200 checks **0 differ**,
0 unwritten reads, no panic.

**Item 5 (B3's question)**: CSP steps cars on its own worker threads (C5l-S item 2 above): with two cars or more its
`PhysicsEngine::step` hands each `Car::step` to its LLTP pool, and the trails have no lock, so in the wet CSP's result
for cars within 100 m of each other depends on thread timing. B3 needs no grouping.

**B2's rest: the driver on rustyAC's own track.** `CSP_ORACLE_JOIN_TRACK=1` (join46.sh `TRACK=1`; `TRK=montreal`
with `LAP=oracle/game/t18_montreal__ks_ferrari_f2004_trk_lap.ryin`, a tape's track must be the run's) feeds the driver
from rustyAC's own track, each answer counted against the game's, which stays the check:
- the ray batch and the track caster: `core_track`'s scene and `CspCore::tyre_ray`;
- the hit's surface: `csp::surfaces::Table` by the mesh's `KEY`; its 200 bytes: `surfaces::def_image` (acs's
  `SurfaceDef` members, CSP's table index at +124, `userPointer` 0: the game's is the drawn mesh);
- the frames (+0x5f4420: the hub body by the suspension's type byte +54; with OWN): `core_body::vector_from_world` /
  `vector_to_world` on the body's R (wrapper +0x48, +0x158), the hub body's and the car body's;
- the air's altitude: `csp::air::track_altitude` from the track's surfaces.ini and AC_PIT_0;
- the wet world: no rain, the exponent's three debug-page globals at their image values (+0x27462a8: 0, 0.001,
  0.0005, read only by the debug page's sliders), no water source.

S14, 300 steps, join 11, OWN:

| | Spa | Montreal |
|---|---|---|
| meshes | 455 | 223 |
| ray batches | 1294, 0 differ | 1242, 0 differ |
| surfaces (entry) | 19139, 0 differ | 19242, 0 differ |
| track casts | 1106, 0 differ | 1158, 0 differ |
| sinks | 94, 0 differ | 42, 0 differ |
| 200-byte surfaces | 21629, 0 differ | 21680, 0 differ |
| hub bodies / turns | 1200 / 3600, 0 differ | 1200 / 3600, 0 differ |
| altitudes | 1200, 0 differ | 1200, 0 differ |
| wet world | 1200, 0 differ | 1200, 0 differ |
| tyre step join | 1200 checks, 0 differ | 1200 checks, 0 differ |

**csp_oracle's game had every track surface on WALL's entry.** The track build's `clean_surfaces`
(tools/car_oracle/src/track.rs) zeroed each `SurfaceDef` from the wav name's end to 0x80, and so CSP's table index at
+124 (written by +0x1189620 into the manager's map, dword 47 of the node, from a global counter) with it: every
mesh read index 0. It now keeps +0x7c..0x80; the steps hash on Spa went from c10e43c68b19e525 to 6693365d74cdeebb
(CSP's real entries: asphalt kinds, grass, kerbs). Every csp proof before this ran on that one entry on both sides.
The car state copies the surface's whole name buffer, so the index now shows in its tail (`wav_string[62]`): `csp_oracle
--compare-states` skips the name past its end as car_oracle's replay compare does (the quick run's five csp rows
that turned DIFFERENT on it are IDENTICAL again, the vanilla one back on its pin).

Left the game's in the join (not B2's to build): the car's places in the wet world (CSP's car avatars
+0x28213d8; csp_oracle's game has none, the list is empty, so rustyAC's cannot be compared here), the weather
(the conditions +0x2814e40: road and ambient temperature, wind), CSP's config bytes, acs's own car (the tyre, hub,
suspension and car objects the driver reads, the D-load function, the thermal patches).

**Item 4: the whole step on rustyAC's own inputs.** `re/scratch/taskC5l/r46/item4.sh <cars>`: OWN (B1's builders'
blocks), TRACK=1 (all of B2 above), STRICT=all (the inventory), 300 steps on Spa beside the game, every byte of the
driver's blocks compared:

| car | steps hash | join | unwritten reads | panics | B2 counts |
|---|---|---|---|---|---|
| S14 | 6693365d74cdeebb | 1200 checks, 0 differ | 0 | 0 | all 0 differ |
| 350Z | 1d4c44938ef07790 | 1200 checks, 0 differ | 0 | 0 | all 0 differ |
| AE86 | 05284e6eb9525eac | 1200 checks, 0 differ | 0 | 0 | all 0 differ |

S14 on Montreal the same way: 1200 checks 0 differ, 0 unwritten reads (hash 7d5de66226e817fe).

**Per-track surface patches (+0x6ee8e0).** A lazy static: its first call reads CSP's embedded rule table (sections by
track and track/layout; `ALTER_SPECIAL_SURFACES=1` in surfaces_fx.ini, on by default) into a list at +0x28599c8 (16
bytes a rule: a name test and a type byte); each later call tests a surface name against the rules and gives the
type. The "[SFX] Found surface type patch" line is written only when CSP's log is verbose, so no line proves nothing;
csp_oracle's surface check now prints the list's size (`B2 surface patches: N rules`). `r46/surfall.sh` over every
installed track (32): 0 rules on all 30 that load, the table 0 differ on each. Two stop before the table:
monaco_2017 (its surfaces.ini has KEY=OFFTRACK and KEY=OFFTRACK-PIT; for the mesh `02OFFTRACK-PIT` acs takes the
OFFTRACK-PIT one, rustyAC's track loader `get_surface` takes "more than one match: the default": a rustyAC track
loader gap, not CSP's) and vhe_hockenheim (layouts only, no layout-less track). Unproven (no installed proof track
has a rule): the patch rules themselves and the type they give.

**Resume here (Resume 47): B3 and B4.** B2 is done; the step runs on rustyAC's own inputs with 0 differ on S14, 350Z
and AE86 (Spa) and S14 (Montreal). Still the game's: the cars' places in the wet world (no avatars in csp_oracle's
game), the weather conditions, CSP's config bytes, acs's own car. B3 (wet trails): CSP runs +0x8cc4c0 on its LLTP
workers with no lock (C5l-S item 2), so B3 makes the same call in the same place, no grouping. The monaco_2017
`get_surface` gap belongs to the track loader (not C5l).

### C5l Resume 47: B3, the driver in rustyAC's own loop; S14's row

**The csp area, fresh (item 2).** 80 cases: 75 IDENTICAL, 5 EXPECTED, 0 different, before any B3 code was built
(log `re/scratch/taskC5l/r47/csp_area.log`). Four cases did not run because B3's first edits landed while the run
was building rustyac (rule: never edit what a running proof builds); they ran again in the closing quick run.

**B3 (item 3).** `csp::tyre_loop` (feature `embree`, on for the Windows game build): at car load
`CspTyres::load` runs the loaders and B1's builders when `tyre_gen` says the car is extended (`None` otherwise:
the car stays Vanilla); the track's side (`TrackSide`: the Embree scene of CSP's ray meshes, CSP's surface table,
the altitude) is built once a track (`Track::csp_tyres`). Each car step, in `RollingChassis::step`:
`csp_prepare` before the tyres (the car's fields; on the first step the Tyres' images, the ray providers, the
thermal patches' arrays, the axle rows), `step_tyre_csp` in the place of `step_tyre` (the driver, piece 1 to
11, on the port's own hub, car and track), `after_tyres` (`count_step`, CSP's `stepComponents` hook) and
`after_drivetrain` after the drivetrain (`drivetrain_copy`). The trails and the cars' places are statics with
no grouping, as CSP's workers use them. All of it only when `csp::core()` is on (`--csp --csp-core`).

Two config inputs were missing, both found from the S14 row's first difference:
- **Tyre+0x829** (getDY / getDX read the load curve as a cubic spline): CSP's Tyre init hook +0x69de90 sets
  it from the car's tyres.ini `[_EXTENSION] SMOOTH_LOAD_SENS`, default 1 (0 logs "Using linear
  interpolation on tire load sensitivity curves"). The same hook zeroes +0x54, +0x62c, +0x419, +0x53c, +0x5a2,
  +0x5a4, sets +0x654 from a global and +0x64e from `[COMPOUND_DEFAULT] INDEX`; the driver reads none of
  those but +0x54 and +0x5a4 (0 here too, STRICT=all inventory).
- **The lateral rays' promotion:** +0x8bbf40 runs when general.ini `[PHYSICS_EXPERIMENTS]
  EXTRA_CONTACT_POINTS` is on (the default CSP ships: 1), and makes a missing `LATERAL_RAYS` 3. Off, S14's
  wheels cast 26 rays; the game casts 176 (25 centre, three sets of 50 lateral). `Extended::load` now gets
  `promoted = true`. Still a shortcut: the user's own general.ini is not read.

**S14's row (item 4).** `re/scratch/taskC5l/r47/s14.sh` (rebuild, replay the row tape, `--compare-states`):
4000 steps, 637 of 1106 values equal at every step. Step 0's world matrix and every Tyre member but two now
equal the game's (the Tyre images at step 1's entry compared byte for byte, `CSP_ORACLE_EDUMP` now also
writes each wheel's Tyre). What is left at step 0:
- the thermal model: practical temperature (+0x4e8) 26.000122 game, 26.000046 port, and +0x4e4
  (0.97300011 / 0.97300005) on the fronts: the thermal step's inputs not yet compared;
- `engine_rpm` 3.3051593 game, 3.3055284 port (the drivetrain on equal Tyres: not looked at);
- view only: `tyre_surface_def` sector_id 26 / collision_category 1 in the game, 0 in the port (rustyAC's
  view fill on the CSP path), `anti_squat`, and the csp view list (ground plane, spline position, ride height).
From step 1 the body follows (world_matrix[4] 2.26e-5 / 2.30e-5).

**Closing quick run** (`run_all.sh --quick --changed`, 58 min): physics 9, fresh 67, sound 4, replays 6, net 20,
browser 22, ai_page 6, launcher 2, dumps 6 all identical (the Vanilla areas unchanged); csp 85 cases, 83 as before
and two rows whose first difference moved with B3, repinned and EXPECTED on a rerun: S14 (step 0 `engine_rpm`)
and tc_all (step 0 world_matrix[4], was [3]; not looked at). tc_thermal's row is unchanged (still step 0
world_matrix[3]): why B3 does not move it is not looked at.

**Not done this session:** item 5 (off-road drive), item 6 (step time: the replay's own line says 0.29 ms a
step with STRICT on, not a timing run; `--ai-cars 20` is the way to a grid), item 8.

**Resume here (Resume 48):** S14's step 0 thermal and engine_rpm differences (tc_all's and tc_thermal's rows
beside it), then items 5 to 8 of Resume 47.

### C5l Resume 48: the moved pins, S14's owners

**The two repinned rows (item 1).** Both test cars' tyres are VERSION 10, so every wheel of every step
takes row 8 (`addTyreForcesV10`, +0x6a84a0; the game's breaks: tc_all 16000 entries in 4000 steps, tc_thermal
15857), which is not ported. Under B3 `csp::tyre_loop` ran CSP's driver on them up to row 8's call and stopped
there (`tyre_force::end` returns false): **no tyre force at all**, a car that sinks onto its body. Before B3
they ran acs's tyre step (wrong, pinned, but drivable).
- `tc_all`: before B3 step 0 `world_matrix[3]` (game -0.9870495, port -0.9870496); with B3 the missing forces
  happened to leave [3] equal at step 0 and [4] became first (-1.2813062e-7 / -1.2841302e-7). B3 made it worse.
- `tc_thermal`: the same no-force path; its first member stayed [3], only the value moved (-0.9870507 before
  B3, -0.9870501 with it). A pin names the member, not the value, so the row stayed EXPECTED.
- **Fix:** `CspTyres::load` returns `None` for tyres of `[HEADER] VERSION` 10 or more, with one log line
  ("... VERSION 10 (row 8, addTyreForcesV10, not ported): acs's tyre step instead"), until row 8 is ported.
  Both rows are back on their pre-B3 values exactly (tc_thermal -0.9870507 as in Resume 14), repinned on
  step 0 `world_matrix[3]` with row 8 as the cause; S14 (row 8 entries 0) is unchanged. VRC alpha 2026 takes
  row 8 too, so it is on acs's tyre step under `--csp-core` as well.

**S14 step 0 (item 2).**
- Thermal practical temperature +0x4e8 / +0x4e4 (26.000122 game, 26.000046 port): **tyre path, fixed.** The
  thermal model (Tyre+0x420) reads its car at model+0xd0 = Tyre+0x4f0 (`Thermal::add_input` sets `HeatIn.car`
  from it; without a car `tyre_heat::add_thermal_input` heats against 26.0 instead of the road's 30).
  `record::link_car` set Tyre+0x640 but not +0x4f0; the game holds the same car pointer in both. Now both are set.
  `tyre_thermal_states` no longer differs at step 0 (the first thermal difference is step 2's thermal input,
  after the body moved).
- `engine_rpm` 3.3051593 game / 3.3055284 port: **CSP's `Engine::step` detour** (acs 0x1402880e0 → +0x5cbdc0
  → +0x5bdfa0, physics_powertrain_aero.md; coverage row 51 "Engine extension", survey task C4b-3, Phase 1b
  powertrain). Not the tyre path: every Tyre value is equal through step 1 and the wheel speeds are equal at
  step 1; S14's engine.ini and drivetrain.ini have no CSP sections, and what C4a/R34 found (turbo density
  1.1839, starter torque 20) is ported. The nine other BDC rows (below) show the shape: the game's step-0 value
  is 3.3051593 for `LIMITER` 7800-7900 (S14, miata, r32, s13) and 3.3473868 for 8000-8700 (aristo, 350z, e36,
  altezza, ae86, rx7), every car `INERTIA=0.13`, `MINIMUM=900`; the port gives 3.3055284 for all of them. So
  the detour starts the engine from a value that depends on the rev limiter. Which part of the detour it is
  was not narrowed. S14's pin stays here.
- Display only, and who fills them (not physics; neither side's step reads them):
  - `tyre_surface_def` `sector_id` 26 / 0 and `collision_category` 1 / 0: the game copies acs's SurfaceDef
    through `getPhysicsState`; rustyAC's view fill on the CSP path leaves those two fields at 0.
  - `normalized_spline_position`, `ground_plane`, and the low-passed `acc_g` / `wheel_angular_speed`: CSP's
    `getPhysicsState` hook (+0x590220).
  - `ride_height`: `Car::computeRideHeight`'s CSP detour (+0x5972b0); rustyAC's view also differs on Vanilla.
  - `anti_squat` 0.30671757 / 0.31672966: `RaceEngineer::getAntiSquat`, player car only (telemetry.md);
    rustyAC's view also differs on Vanilla.

**S14 step 1 (item 3).** The first member is `world_matrix[4]` (2.2623846e-5 game / 2.2968368e-5 port). Step 1
differs only in the body (world and suspension matrices, velocities, `acc_g`, `body_work_volume`); the tyre
members (load, slip, dy, mz, nd_slip, wheel speed) first differ at step 2, after the body. Ruled out:
`TORQUE_MODE_EX` (read at +0x7ee46b, 0 = acs's), the `Suspension::addForceAtPos` hook (+0x118a2d0, steer
torque only), and axle torque reaction (S14 is DWB at both ends). The owner was not named in the one session
allowed. Step 0's `engine_rpm` comes first, so the pin does not move.

**Off-road join (item 5).** `r43/join43.sh 11` with `OWN=1` (the port's own builders carried) on the two
off-road tapes, S14 swapped in (`re/scratch/taskC5l/r48/q48.sh`, surfaces by `r48/surf.py` from the game's
states):
- `collide_spa_kerb_strike` 5300 steps: 21200 checks, **0 differ**; grass (0.6, invalid) 14503 wheel-steps,
  track asphalt (0.98) 6697.
- `collide_spa_wall_gravel` 6600 steps: 26400 checks, **0 differ**; run-off `OUT` (0.96, invalid) 10943,
  grip-1.0 road 6558, asphalt (0.98) 6294, grass 2605.
- Not reached: kerb and sand/gravel. Spa has no sand or gravel surface at all (its surfaces.ini: asphalts,
  CURB/KERB/GRILLE/BLOCK-CONCR with kerb.wav, carpet, grass cuts, OUT); the two tapes were recorded with the
  F2004, and the S14 on the same inputs leaves the line before the kerbs. Covering them needs an S14 tape
  over a kerb, and a track with a SAND surface in CSP's oracle.

**Step time (item 6).** Under `--csp-core` the live game turns CSP's core away on any track with loose
objects (`csp::choose_core`: the session's `track_objects` is always on outside replays), which is Spa,
Monza, Vallelunga, Red Bull Ring, Brands Hatch. On those the run is Vanilla's physics. The rows and joins
replay tapes, whose header has no objects, so they do run the core. Magione and Imola have none and run it.
Measured there (`r48/time48.sh`, quiet lock, `RUSTYAC_CSP_STRICT` unset, S14, `--autodrive`, 60 s headless;
the report's new line "the physics step alone (paced) mean / 99 %"):

| cars | mean | 99 % | rate | Vanilla on Spa (the core turned away), for scale |
|---|---|---|---|---|
| 1 | 0.487 ms | 0.940 ms | 333.33 Hz | 0.106 / 0.176 ms |
| 20 | **7.977 ms** | **12.286 ms** | 123.5 Hz, 35 s behind after 56 s | 0.833 / 1.532 ms |

One car is well inside 3 ms; twenty are not (about 0.4 ms a CSP car a step, against 0.04 Vanilla). The cost is
the driver itself (Resume 44: 125 us a wheel strict-off then, 35 us the target); making it fit is speed work for
a later resume.

**Super's drive (item 7).** Resume 47's drive on Spa was therefore Vanilla's physics with CSP's data (the
`CSP:` banner says so). Started here once with a window, 10 s with `--autodrive` on Magione: no crash, the
car pulled away (59.9 km/h in second gear at the end). Command: `target\release\rustyac.exe --csp --csp-core
--car bdc_streetspec_s14_v4 --track magione` (or `--track imola`).

**The nine other BDC cars (item 9),** `r48/rows.sh` (csp.sh's row case, `RUSTYAC_CSP_STRICT=1`): every one
has row 8 entries 0, and the same first difference, step 0 `engine_rpm` (owner: the Engine detour above),
then the view-only `tyre_surface_def` fields; 636-639 of 1106 values equal at every step. Not pinned (they have
no csp case yet).

### C5l Resume 49: twenty cars in parallel, loose objects sized, step 1's owner

**Twenty CSP cars (item 2): the cause was one lock, fixed.** `step_cars` does take its worker path (8 workers
from `[THREADING] THREADS=-1` on 16 CPUs; opponents are `DeviceRef::Anywhere`), but `csp::tyre_loop`'s wheel
step took the global `TRAILS` lock (CSP's water trails, +0x8cc4c0's list) before building its `Env` and held
it until `tyre_driver::step` returned: every wheel of every car ran behind one another. Now the lock is only
taken inside `wet_grip` around the trails' two calls (`Env.trails` / `WetEnv.trails` are a `&Mutex<Trails>`;
csp_oracle's `join.rs` and `wet.rs` hold theirs in a Mutex too). No bit can move with the cars' order:
rustyAC has no rain, so a wheel lays no water and `Trails::cleared` reads 0 (CSP itself writes the trails
from its workers with no lock). `r49/time49.sh` (quiet lock, `RUSTYAC_CSP_STRICT` unset, S14, Magione,
`--autodrive`, 60 s headless), physics step alone (paced) mean / 99 %:

| run | before | after |
|---|---|---|
| CSP core, 1 car | 0.441 / 0.952 ms | 0.493 / 0.895 ms |
| CSP core, 20 cars | **8.352 / 13.264 ms** (117.9 Hz, 35.7 s behind) | **2.217 / 3.621 ms** (331.6 Hz) |
| `--csp` (acs's tyres), 20 cars | 0.779 / 1.278 ms | 0.844 / 1.855 ms |

What is left between 2.2 and acs's 0.8: every tyre ray still locks `CspCore`'s one `rays: Mutex<Core>`
(docs/enhanced/speed_ideas.md).

**Live core on tracks with loose objects (item 3): not done, sized.** `choose_core` refuses them because none
of CSP's `PhysicsObject` side is ported: the constructor hook +0x68d500 (1,039 lines: `OPTIMIZE_COLLIDERS`
welds and reduces each object's collider triangles before acs builds it, so the mesh the core collides
against is CSP's, not the kn5's; the `ks_barcelona` AC_POBJECT_026-028 special case), `setWorldMatrix`
+0x68f230 (stops the body), the pose sync +0x68b330 (4-pose ring, awake flag +0x161, collision mask 0x1f
awake / 0x0c asleep: what an object collides with changes with its sleep) and `CUSTOM_POBJECTS_MOTION`. The
port has `create_track_object` asserting `csp.is_none()`; csp_oracle has never run a session with objects
(rows and tapes have none) and its port feeder knows no object body. Size: the oracle side with Spa's 6
objects (one session), the hooks above (one and a half to two), object bodies and their trimesh geoms in
`csp_core` (box against a moving trimesh, the object against the track) and a Spa row to 0 differ (one to
two): **3.5 to 5 sessions.** Release wording: "CSP physics on tracks without loose objects" (Magione, Imola;
Spa, Monza, Vallelunga, Red Bull Ring, Brands Hatch and the rest with objects run Vanilla's physics with
CSP's data, and the banner says so).

**Step 1's body by method (item 4): CSP's Engine detour.** `r49/force.sh`: csp_oracle fed every CSP core
call to the port (`CSP_ORACLE_PORT=1`, the wrappers with `p`) with `CSP_CORE_TRACE`, and rustyac replaying the
row tape with `CSP_CORE_TRACE`; `r49/fcmp.py` lists each world step's force, torque and stop calls side by
side (`ZERO=skip` drops calls with a zero vector, which add nothing). The feeder's unported calls (+0x936e30,
+0x9340e0, +0x934f90, +0x92f0f0) are getters, not forces. Step 0: the same 9 non-zero calls. Step 1: the first
difference is a call the game makes and the port never does, `add_torque` on the car body,
[-1.6707289e-5, 4.0151823e-5, 2.7151405e-6], right after the body's local forces at [0, 0.33, -2.1]; the
callers (`CSP_ORACLE_BREAK=934100,936fc0,936f00,936ea0`, breaks.txt) name it: `dwrite+0x5be765`, inside
+0x5bdfa0 ("Car #1/Engine"), CSP's `Engine::step` detour, the same owner as step 0's `engine_rpm` (Resume 48).
Engine extension, coverage row 51 (`BODY_TORQUE_MULT` among its keys), survey task C4b-3, Phase 1b
powertrain: 18,313 bytes / 8,100 instructions, about 5 to 7 sessions of C4b-3's 14-18. The S14 pin now says so.

**The autodriver stuck at 7.5 km/h (item 5): the autodriver's.** The same one-car drive with `--csp` (acs's
own physics, no CSP core) ends the same way (6.5 km/h, full lock, gas 1, x -80 z -380), so the core path is
out. Timed runs (15 to 40 s) show the S14 leaves the track at about 20 % of the lap at 105 km/h, then
crawls on full lock at 2 m/s: the stuck rule only counted below 1 m/s. Now below 4 m/s (3 s with the gas
down, then "to track"); the 90 s core run then drove on (48 % of the lap, 122.6 km/h at the end). The S14
still leaves the track at that corner under the autodriver with either physics (its line and brakes, not
looked at).

**The thermal fix (item 6), against fresh Tyre dumps.** Game: `CSP_ORACLE_EDUMP=<prefix>@0,1,2` (survey46.sh,
`587cc0f,6a84a0,6a0711~`); port: a scratch dump of the driver's Tyre image before `tyre_driver::step`
(removed); `r49/tdcmp.py`. Every Tyre word the image maps is equal for all four wheels at the entry of steps 0,
1 and 2, the thermal model's included (+0x420 to +0x4f8: core and practical temperature, transfers, phase).
What differs is never read: +0xe8, +0x120/+0x128, +0x1b0, +0x230, +0x2d8, +0x40c, +0x498, +0x4d0/+0x4d8
(unmapped integers) and +0x4e1 (the padding after `is_active`, the wheel index in the game).

**Not done:** item 7 (an S14 tape over kerbs on a track with sand or gravel; done in Resume 50).

**Still open for CSP's tyre path and core:**

| What | Size |
|---|---|
| CSP's `Engine::step` detour (C4b-3 engine part): S14 and the BDC cars' first difference, step 0 `engine_rpm` and step 1's body torque | 5-7 sessions |
| Loose track objects under the live core (above) | 3.5-5 sessions |
| Row 8, `addTyreForcesV10` (+0x6a84a0, VERSION 10 and above: VRC, RSS 3, the test cars) | 2-3 sessions |
| The layered thermals for VERSION 10 (+0x8eed90, the body's layered calls) | 1.5-2 sessions |
| The COSMIC suspension (C8, VRC / tc_cosmic) | see C8's survey |
| Strut cars under the core (CSP's `SuspensionStrut` and a double slider joint) | not sized (refused) |
| The ray lock (`CspCore::tyre_ray`), 20 cars 2.2 ms to about 1 | half a session |
| tc_all / tc_thermal step 0 `world_matrix` (not looked at) | half a session |
| The nine other BDC cars' csp cases and pins | half a session |
| An S14 off-road tape on sand or gravel, joined (item 7) | one session |

**Resume here (Resume 50):** the Engine detour (C4b-3's engine part) for S14's step 0 and 1, or the ray lock
if twenty cars must reach 1 ms first.

### C5l Resume 50: the close of C5l

**The autodriver's stuck rule (item 1): a switch.** Resume 49 raised the stuck speed from 1 to 4 m/s, and
every autodriver drive (Vanilla's too) used it. Proving every area that drives identical (csp, fresh, the
browser, the launchers, the AI page, replays) would take hours, so the old 1 m/s is back everywhere and the
new rule runs only by `RUSTYAC_AUTODRIVE_STUCK=<m/s>` (docs/flags.md); `r49/time49.sh` sets 4.

**The ten BDC rows (item 2).** csp.sh has a `row bdc_streetspec_<car>_v4 lap 4000` case for each of the ten
cars; the nine new ones are pinned in expected_skips.txt on S14's owner (step 0 `engine_rpm`, CSP's
`Engine::step` detour +0x5bdfa0, survey task C4b-3; the value by the car's LIMITER, Resume 48). The quick list
(tools/proofs/quick/csp.txt) runs S14 and 350Z always, the other eight when CSP code changed
(`crates/rustyac-physics/src/csp`, `rustyac-ode`, `rustyac-math`, `tools/csp_oracle`).

**The ray lock (item 3): gone, and it was not the cost.** `CspCore`'s ray core is no longer in a `Mutex`:
`Core::tyre_cast(&self)` casts on the shared scene (Embree, or ODE's ray when the track space is clean,
else `Unhandled`). Magione, 60 s headless, quiet lock (`r49/time49.sh`, physics step alone, mean / 99 %):

| Run | Before (Resume 49) | After |
|---|---|---|
| core, 1 car | 0.493 / 0.895 ms | 0.483 / 0.870 ms |
| core, 20 cars | 2.217 / 3.621 ms | 2.246 / 3.450 ms |
| acs, 20 cars | 0.844 / 1.855 ms | 0.701 / 1.222 ms |

No gain: 99 % of steps under 3 ms is not reached. Per phase (temporary timers, removed): 20 core cars on 8
workers spend 1.4-1.9 ms in the cars, 0.6-0.7 ms in CSP's world step (serial, double) and 0.2 ms in the
rest. On one thread the cars take 6.9 ms, 6.5 of it in the CSP tyre step: 324 us a car, against about 20 us
for a whole acs car. On the pool the tyre steps add up to 1.5 times their serial time (allocations, the
places lock and clones, a `Trails` and curve copies made per wheel in `csp/tyre_loop.rs`). Reaching acs's
time needs a speed task on the tyre step (about 3 times faster) and a parallel world step; written in
docs/enhanced/speed_ideas.md.

**tc_all and tc_thermal, step 0 `world_matrix` (item 4): row 8.** By Resume 49's method
(`r50/force50.sh`, every force and torque call on the bodies, both sides, `fcmp.py ZERO=skip`): tc_thermal's
first difference is the wheel-0 hub's `add_force_at_pos` (game [552.76, 9960.34, 249.59], port about twice
that), then a call the game makes and the port does not; tc_all's is the hub's (game [5.75, 104.74, 2.63],
port [42.23, 765.99, 19.27]) and a game `add_torque` where the port adds a force. The callers (plain breaks on
the body calls and +0x6a84a0) put every one of them right after row 8, `addTyreForcesV10` (+0x6a84a0, called
from +0x6a8480) on every wheel every step: both cars are VERSION 10, whose forces the port still leaves to
acs's `addTyreForces`. The existing pins name row 8 already; nothing to port here (row 8 is open, below).

**Kerbs and sand (item 5): Montreal, 0 differ.** Montreal has no loose objects (the core runs there) and
the surfaces KERB, CUT, GRASS and SAND (friction 0.8, damping 0.1, `sand.wav`; Magione and Imola have no
sand or gravel). Two S14 tapes driven by S14 in the game (car_oracle, `--collide`, then
`chassis_compare game-replay` for the `.ryin`):
- `trk_kerb_strike` (5334 steps): road, kerb 156, grass 2215, cut 1296 wheel-steps;
- `mtl_sand`, new (car_oracle `TrackKind::SandTrap`, Montreal only): 30 m before the chicane at 1938 m
  along the AI line, then the wheel let go at half throttle, over the cut and into the sand mesh
  `1sand_23` (5001 steps): road 13907, grass 2645, cut 1745, sand 1707 wheel-steps.

The join (pieces 1 to 11, csp.sh's join case on these tapes, `r50/join50.sh`): 21,336 and 20,004 checks,
**0 differ** (the sand run: no-contact 2082, heights 255 in 2132). The nine other BDC cars on the join case's
Spa tape, 300 steps each: 1200 checks, 0 differ. The tapes stay in re/scratch/taskC5l/r50 (not proof cases).

**Checks.** wasm32 check and clippy clean; `run_all.sh --quick --changed`: 0h48m wall clock, every case
identical or expected (physics, fresh, csp 83 with 15 expected, the ten BDC rows among them, sound, replays,
browser, ai_page, launcher, dumps).

### C5l closed: what is proven, what `--csp-core` does, what is open

**Proven.** CSP's tyre step (the driver +0x6a05f0 and its eleven pieces, from the frame and the rays to the
thermals) is ported
(`csp::tyre_*`) and joined: run on a copy of the game's state from the step's entry to the last piece's end,
every local and every byte compared. On the game's body: S14 at Spa (plain, every path forced, 300 steps
each), tc_cosmic to piece 8, the ten BDC cars at Spa and S14 at Montreal over kerbs and into the sand (this
Resume), 0 differ. On rustyAC's own inputs: the OWN join (Resume 43), the driver's blocks made by
`csp::record`'s builders and carried from step to step, 300 steps, and B2's writers and own track (Resume 46),
0 differ. The pieces' functions are proven one by one before that (kinds in the breakpoint log, the csp
proof area).

**`--csp-core` today.** With `--csp`, a car's physics runs in `rustyac-ode`'s `csp_core` (CSP's ODE in
double) with the ported tyre step wired in (`csp::tyre_loop`); VERSION 10 tyres keep acs's force step
(row 8 not ported). Refused, with the game's banner and the log, and run on Vanilla's core: a strut
suspension, a collider box with a zero side, a track with loose objects (Spa, Monza, Vallelunga, RBR, Brands
Hatch) and a track that does not build. Runs on Magione, Imola and Montreal. Not CSP-exact yet: every BDC row
first differs at step 0 `engine_rpm` (CSP's Engine detour).

**Open:**

| What | Owner (CSP code) | Size |
|---|---|---|
| The BDC rows' first difference: step 0 `engine_rpm`, step 1's body torque | `Engine::step` detour +0x5bdfa0 (C4b-3, Phase 1b powertrain) | 5-7 sessions |
| Loose track objects under the live core | the core's object bodies (Resume 49) | 3.5-5 sessions |
| VERSION 10 tyre forces (VRC, RSS 3, the test cars; tc_all and tc_thermal step 0) | row 8, `addTyreForcesV10` +0x6a84a0 | 2-3 sessions |
| The layered thermals for VERSION 10 | +0x8eed90, the body's layered calls | 1.5-2 sessions |
| The COSMIC suspension (VRC, tc_cosmic) | C8 | see C8's survey |
| Strut cars under the core | CSP's `SuspensionStrut`, a double slider joint | not sized (refused) |
| 20 core cars from 2.2 ms to acs's 0.7-0.8 | the port's tyre step (324 us a car) and the serial world step | a speed task, not sized |
| The Montreal kerb and sand tapes as proof cases | the join case | small |

**Resume here (after C5l):** the Engine detour (C4b-3's engine part), then row 8.

### Left for the renderer phase (C5l)

CSP draws these for its debug views; the physics port leaves them out on purpose:
- G1's debug line drawer (rbp+0x108, +0xf4ccb0: the rays and contact points), Resume 20, and G5's
  (+0xf4ccb0 / +0xf4cd50 on the same object, the normal and the point), Resume 22;
- the tyre THERMAL_MODEL DEBUG graphs (+0x8e5200, 33 graphs), Resume 6 (also in
  [platform_differences.md](../platform_differences.md)).

