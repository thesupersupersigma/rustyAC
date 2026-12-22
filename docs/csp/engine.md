# CSP's Engine::step detour (Task C9)

CSP 0.3.0-preview 4305 (dwrite.dll) hooks acs's `Engine::step` (acs +0x5cbdc0) with +0x5bdfa0. Every
car with CSP's extension record (`car.ini VERSION=extended-N`) runs it; its engine object (the record's
+0x200, 0x228 bytes) is made by the loader +0x830c30 from `engine.ini` when the record is built
(+0x7ebe60, the call at 0x7ec9af). Survey row 51 / task C4b-3 (docs/csp/coverage.md).

Why it matters: every BDC row's first difference was step 0 `engine_rpm` (C5l, docs/csp/core.md): the
game's `outTorque` at the start of step 1 is acs's 15 Nm idle floor times the ambient factor below
(S14 14.9983245, Aristo 15.1899469). The LIMITER grouping of C5l was a coincidence: the factor splits
turbo cars (S14, R32, S13, Miata: the record's +0x6cf set, no temperature term) from NA cars.

## Inventory

Instruction counts are static (capstone over 4305); "BDC" is what the ten BDC streetspec cars reach on
Spa's lap tape (plain breaks at each branch, 3 steps, all ten the same).

| piece | range | instr | what it does | inputs (key, default) | outputs | BDC | sessions |
|---|---|---|---|---|---|---|---|
| 1 prologue | 0x5bdfa0..0x5be1da | 130 | "Car #1/Engine" profiler, the record (car+0x338 index), TLS+0x170 air density for acs's step: `+0x67e0d0` (turbo 1.1839, else the CSP air law +0xb10410, no record: 1.2922-0.0041T) times the per-car multiplier (1) | record +0x228/+0x6cf | TLS density | yes | ported (C4a, `car/engine.rs` density) |
| 2 starter | 0x5be1da..0x5be2cd | 58 | car flag 0x2000: starter torque from the record's +0x250 object or 20; TLS+0x1ae | car+0x3db4, Engine+0x170 | Engine+0x174 | no | 0.1 |
| 3 gas / timer | 0x5be2cd..0x5be351 | 26 | car+0x3e8 timer down; gas = record+0xd4 unless FLT_MAX (a script's gas) | record+0xd4 | input gas | default only | 0.05 |
| 4 engine prelude | 0x5be351..0x5be53a | 91 | +0x124 bay temperature blend (THERMAL_PROPERTIES ENGINE_BAY_TEMP_SCALE 1.4, _K 20), one-time +0x28 vector from +0x60 per map, debug app values (+0x72d200), +0x110 rpm rate | +0x60, +0x10 | +0x124, +0x110 | yes | 0.2 |
| 5 map on power curve | 0x5be53a..0x5be550 + **+0x836480** (131) | 136 | when [MAP] is there: a new map index rebuilds acs's power curve = CSP's curve (+0x60) times map (linear LUTs at each rpm point); record +0x2a8 = index | [MAP] DEFAULT (0), MAP_n, HEADER POWER_CURVE, ENGINE_DATA TORQUE_MULT (1) | acs power curve ys | yes (map 1 of 3) | **ported** (`csp::engine::apply_map`) |
| 6 body torque | 0x5be550..0x5be7bf | 121 | BODY_TORQUE_MULT != 0: inertia x mult x rpm change / dt about ORIENTATION, addTorque + gyroscopic term on the body (vtable +0xe0, +0x118) | ENGINE_DATA BODY_TORQUE_MULT (**1**), ORIENTATION (0,0,-1) | body torque | yes (step 1's add_torque) | **ported** (`csp::engine::body_torque`, Resume 1) |
| 7 misfire | 0x5be7bf..0x5be980 | 93 | DAMAGE MALFUNCTION_CHANCE_CURVE over damage: random (+0x13faf90) cut timer +0x218, gas 0, tyre record values 0.01 | DAMAGE MALFUNCTION_CHANCE_CURVE (none) | gas, +0x218 | no | 0.3 (needs CSP's RNG) |
| 8 limiter | 0x5be980..0x5bea32 | 37 | LIMITER_HZ cycles; record +0x1e0 or +0xba: acs's limiter off (bit 0x10000000), CSP's own (limiter x multiplier < rpm: limiterOn, electronicOverride = fminf(on/cycles)) | record +0x1e0/+0xba | Engine+0x11c/+0x1f4/+0x1f8 | no | 0.1 |
| 9 power wrap + step | 0x5bea32..0x5bec1c | 122 | DAMAGE TORQUE_MULTIPLIER_CURVE: Engine+0x45 = 0xd5 and TLS+0x198/+0x1a0 for the hooked curve read; VERSION 2: CSP's own step **+0x5bd7a0** (431) with +0x5bd0a0 (243), +0x5bd020 (31), pedal map **+0x835e40** (244); else acs's step | HEADER VERSION (1), DAMAGE TORQUE_MULTIPLIER_CURVE (none), PEDAL_MAP | outTorque | acs's step | 0.9 |
| 10 after the step | 0x5bec1c..0x5beec2 + **+0x835270** (110) | 250 | unless VERSION 2: outTorque x ambient factor (+0x835270: POWER_CURVE_STANDARD references, humidity, sqrt temperature ratio unless turbo, AMBIENT_EFFECT); map ram effect (RAM_EFFECT_LUT cubic, INTAKE_RESTRICTION) or RAM x torque; minus (1-gas) x FRICTION; then min with SPEED_TORQUE_LUT(km/h); + record+0x208's +0x174, + record+0x6d4 (script torque); record+0xd0 -> BOV | HEADER POWER_CURVE_STANDARD (0), HUMIDITY_REF (0), TEMPERATURE_REF (-100), PRESSURE_REF (-100); ENGINE_DATA AMBIENT_EFFECT (1), RAM_EFFECT_LUT (1), INTAKE_RESTRICTION (1), FRICTION (0), SPEED_TORQUE_LUT (9.97e34); CSP humidity +0x26baf70 (50) | outTorque | yes | **ported** but record+0x208/+0x6d4/+0xd0 (scripts) |
| 11 loader | **+0x830c30** | 4270 (+ ~110 name-decrypt lambdas, no logic) | 58 reads: the keys above, LAMBDA_PEAK, RESPONSE_*/TRANSPORT_DELAY, OVERRUN_*, FUEL_CONSUMPTION (LOG_FUEL_FLOW, THERMAL_EFFICIENCY(_LUT), MAX_FUEL_FLOW(_LUT), LAMBDA_REF, TURBO_EFFICIENCY, FUEL_LHV), MECHANICAL_EFFICIENCY(_LUT), IDLE_THROTTLE/MINIMUM/IDLE_CUTOFF, TURBO_n MAX_BOOST/FLOW_ON_CUT, TURBO_VERSION, sounds.ini [ENGINE] POSITION | engine.ini | object | all | subset **ported** (`csp::engine::Engine::load`); rest 0.7 |
| 12 engine / pedal maps | +0x836690 | 283 | ENGINE_MAPS / PEDAL_MAPS, `__EXT_ENGINEMAP_UP` cockpit switch | ENGINE_MAPS, PEDAL_MAPS | +0xf8 map index | default map | 0.3 |
| 13 turbo hooks | +0x6191e0 (410), +0x69d8e0 (120), +0x69dae0 (62), +0x69d890 (22), +0x69dcd0 (75) | 689 | EXT_GAS_CURVE / EXT_SPIN_DELAY, turbo step hooks | TURBO_n EXT_* | turbo | turbo cars | 0.6 |
| 14 loadINI hook | +0x5bce90 | 76 | acs Engine::loadINI tail | engine.ini | Engine | all | 0.1 |
| 15 wiring + rows | - | - | `--csp-core` rows' next differences, pins, generic checker cases | | | | 1.0 |

Sum: about **5.6 sessions** (of it done here: pieces 5 and 10, the loader's part they read). The static
closure of the whole row is 18,141 instructions, 7,990 calibrated (static / 2.27), 5.3-6.7 sessions at
1,200-1,500 a session: under the 8-session stop.

BDC cars: all ten take the same path. Their engine.ini adds only CSP's [MAP] (DEFAULT=1, MAP_0..2 =
engine_map0..2.lut; map 1 = x1.10 at idle .. x1.145 mid .. x1.13 at 8000 rpm, the same for all ten)
to Kunos's keys; four have TURBO_0 (S14, R32, S13, Miata). No CSP config (extension/config) sets any
engine key for them. BODY_TORQUE_MULT is unset: its default 1 runs piece 6 for every extended car.

## Ported (Task C9 sessions 1-2)

`crates/rustyac-physics/src/csp/engine.rs`: `Engine::load` (the keys pieces 5 and 10 read),
`apply_map` (+0x836480), `ambient_factor` (+0x835270), `after_step` (0x5bec2d..0x5beea3). Wired in
`VanillaEngine::step` (`car/engine.rs`) for an extended car under `--csp` (sim.rs gives the engine the
object). Unproven / not ported, each with its marker: RAM_EFFECT_LUT of two points or more (its input,
the record's +0x488, 0 in every proof, see Resume 1); the record's +0x208 object, script torque and BOV; CSP's
weather humidity (50 % in every proof, see Resume 1).

## Resume 1: piece 6, the two inputs

Piece 6 (`Engine::body_torque`, called by `Drivetrain::csp_body_torque` right before acs's engine step in
`step_2wd` / `step_4wd`, under `--csp` with BODY_TORQUE_MULT != 0): local torque ORIENTATION x
I' x (rpm - lastInput.rpm) x C / dt, then world torque I' x (L x w) with L = rpm x C x ORIENTATION in world
axes, w the body's angular velocity, I' = inertia x BODY_TORQUE_MULT. C is CSP's pi/30, bits 0x3dd67751
(one ulp under the nearest f32: the literal 0.10471977 left step 1 one ulp off on all ten cars).
ORIENTATION is [ENGINE_DATA] (its section and key are decrypted at run time: +0x83e450 / +0x83e320),
normalised by +0x2be110 (1 / sqrt((y y + x x) + z z)).

The rpm it is fed is not acs's. CSP's drivetrain copy (the two chunks at +0x5b1fb8 / +0x5b2236 that call
the detour +0x5bdfa0) builds the engine input itself: gas = car +0x164, rpm = (f32) drivetrain +8 x 9.549297
(one multiply, constant at +0x238bdfc), where acs does `(v x 0.15915507) x 60`. On S14 step 1 that is
3.3051567 against 3.3051593 (11 ulps), and it was the whole step 1 difference on the ten BDC cars (a
brute force over rpm, inertia and C found only the rpm, a CSP_ORACLE_XMM=1 break at +0x5be609 showed
xmm9 = 3.3051567). `Drivetrain::input_rpm` takes CSP's multiply whenever the engine has the detour; the
same rpm goes on into acs's engine step.

The two inputs left open in sessions 1-2:

- The record's +0x488 (RAM_EFFECT_LUT's input): the record's constructor (+0x7eb2a0, +0x7eb687) writes 0;
  the only other writer of a float there is +0x7fbb0e in +0x7fb490 (2,365 instructions, reached only
  through a virtual call from +0x58b790 via +0x5765f0): |the body's velocity at the record's +0x434 point|
  when over 0.001 (an intake air speed). A hardware write watch on car 0's record (`CSP_ORACLE_WATCH_OBJ=rec`,
  re/scratch/taskC9/r1/watch.sh rec) saw no write in 20 S14 steps: csp_oracle's game has no car avatars,
  so in every proof session +0x488 is 0. A RAM_EFFECT_LUT of two points or more is read at 0 there; the
  live value needs +0x7fb490 (not ported, marker in engine.rs stays).
- CSP's humidity +0x26baf70: written only by +0x13a6a30 (the weather conditions update, from +0x13a7170):
  clamp(conditions+0x2c, 0, 1) x 100, or 50 when it is 0 (the same function writes +0x26baf68 temperature
  and +0x26baf6c pressure, 101325 outside 75000..125000). The read/write watch (`CSP_ORACLE_WATCH=26baf70`)
  saw only the ambient factor's read (+0x8353de) in 20 steps: no proof session changes it, 50 is right
  for every proof; a live CSP weather sets it.

## Resume 1 results: the ten BDC rows

The row compare now reports display-only values on their own line (`tools/proofs/csp.sh`: tyre_surface_def
sector_id / collision_category, spline position, ground_plane, acc_g, wheel speed, ride_height,
anti_squat) and pins on the first physics difference; each row prints the last step with every physics
member equal. Negative check: BODY_TORQUE_MULT's default at 1.01 moved S14 step 1 (world_matrix[4]
2.2623846e-5 game, 2.2620401e-5 port); with 1 and CSP's rpm, step 1 angular_velocity is equal on all ten.

| car | physics equal to | first physics difference | owner |
|---|---|---|---|
| s14, 350z, ae86, e36, miata, s13 | step 2 | step 3 world_matrix[11] | CSP `Suspension::step` hook +0x118a580: addTorque on each front hub from +0x118b74d, nonzero from step 3 (S14 body 2: 0.0005316, 0.0994, 1.14e-5); the port has no such call. Coverage row 44, not C9 |
| r32 | step 2 | step 3 world_matrix[4] | as above |
| rx7 | step 2 | step 3 world_matrix[9] | as above |
| altezza | step 0 (state to step 2) | step 1 suspension_matrix[73], one ulp | an output matrix only: forces equal over steps 0-1 (force trace), angular velocity first differs at step 3 as on the others; owner not traced (the suspension hook above is the likely one) |
| aristo | step 0 (state to step 2) | step 1 suspension_matrix[101], one ulp | as altezza |

engine_rpm now first differs at step 13-603 (S14 586, was 274), after the state has gone.

## Resume 2: the suspension hook and the rear rods

**The hook's inventory** (`Suspension::step` +0x118a580, installed by +0x289410; plain breaks, 2 steps,
all ten BDC cars the same, `re/scratch/taskC9/r2/hook.sh`):

| piece | where | inputs (CSP default) | BDC | sessions |
|---|---|---|---|---|
| debug "DWB" recorder | BYTE5(+0x2803200) | debug flag | no (debug only) | 0 |
| DWB2 / damper LUT block | ext+0x1b8: +0x827ba0, geometry tables +0x118b970, +0x8a4060 | `USE_DWB2`, `DAMPER_LUTS` | no (ext+0x1b8 = 0 at +0x118a81a, 80/80 hits) | 1.0-1.5 |
| front travel LUT | ext+0x1b0: +0x8473b0, writes car+0x34a0 | suspensions.ini extension LUT | no (ext+0x1b0 = 0 at +0x118af3c) | 0.3 |
| progressive halving | suspension +0x34 bit 0: progressiveK / bumpStopProgressive halved for the step | FIX_PROGRESSIVE_RATE | no (+0x118af5c never hit) | 0.05 |
| active actuator | a1+0x60: PID via +0x27f9470 | (nothing sets it) | no (+0x118b064 never hit) | 0.2 |
| spring, packer, damper | as acs's (`Damper::getForce` copy +0x598b90) | - | yes, already equal | 0 |
| bump stops | rate 500000 (+0x238c748) in place of bumpStopRate | - | yes | **ported** |
| gyroscopic hub torque | +0x118b4ee..+0x118b757: n = -(hub x axis / len) x tyre omega (+0x2fc), t = (n x w) x inertia (+0x1c), stored at ext+0x498+12i; rear: Suspension::addTorque(t); front: addTorque(s t) + hub addTorque((1-s) t), s = min(abs(lastSteerPosition / steerRatio) x 1.6666666, 1) | Tyre angular velocity / inertia, car +0x3e34 / +0x178 | yes | **ported** (`csp::suspension`) |
| app_car_debug_data | +0x72d200 | - | debug only | 0 |

The BDC path summed to about half a session; ported in `crates/rustyac-physics/src/csp/suspension.rs`
and `VanillaDwb::step` (`csp: Some(Wheel)`, set each step by `step_car_late` for an extended car under
`--csp`). Vanilla is untouched. Negative check: without the gyro torque (Resume 1 rows) every row stops at
step 3 on world_matrix, the front hub torque; zeroing the steer share alone changes nothing on S14
(lastSteerPosition is 0 in the first steps, so the share is 0 either way). CSP also registers an `addForceAtPos` hook (+0x118a2d0, the steer
torque scaled by the rod's share of the force), but a break at its entry never hits on BDC S14 (porting
it put step 1's last_ff_pure off on every row), so it is not ported. **Row 44 left:** DWB2, damper LUTs,
the front travel LUT, FIX_PROGRESSIVE_RATE, the actuator and the torque mode, about 2 sessions, its own
task.

**The rear rods (Altezza/Aristo's 1-ulp hub matrix).** In the force trace the step-0 world differed
only in the rear steering rods' DBall anchors (low double bits: 0.12499999999998969 game, 0.125 port).
CSP re-seats every rod at the spawn pose (`reseatDistanceJointLocal` +0x92fbb0, callers from a break
log: its reset +0x86c000 for all four, +0x58b790 at +0x58c594/+0x58c5d2 and its setup step +0x1159f70
at +0x115a079 for the rears at step 0); the port had seated them only at construction, at the identity
pose. `step_car_late` now re-seats the rears on the first step for an extended car under `--csp`. With it,
S14's step-0 world is equal body for body and joint for joint, and Altezza passes step 1 (negative check:
without it, rows3 below, Altezza and Aristo stop at step 1 on suspension_matrix as before).

**The ten rows** (`re/scratch/taskC9/r2/rows4.txt`; rows3 = the hook without the re-seat):

| car | physics equal to (rows3 -> rows4) | next difference | owner |
|---|---|---|---|
| s14 | 18 -> 3 | step 4 mz[1], 1 ulp | not traced: the game-side mirror misses CSP's engine body torque (it is put on the body outside the traced wrappers), so the force trace cannot name it past step 0 |
| 350z | 2 -> 19 | step 20 velocity[3] | as s14 |
| ae86 | 33 -> 9 | step 10 slip_angle[2] | as s14 |
| altezza | 0 -> 5 | step 6 nd_slip[2] | as s14 |
| aristo | 0 -> 9 | step 10 velocity[3] | as s14 |
| e36 | 17 -> 11 | step 12 velocity[3] | as s14 |
| miata | 28 -> 61 | step 62 slip_ratio[3] | as s14 |
| r32 | 19 -> 18 | step 19 velocity[3] | as s14 |
| rx7 | 11 -> 11 | step 12 velocity[3] | as s14 |
| s13 | 11 -> 11 | step 12 velocity[3] | as s14 |

All of them are one-ulp differences in state, not a missing force: every core force call is equal to
step 20 on S14 (`re/scratch/taskC9/r2/fdiff.py`). The F2004 row stays IDENTICAL, RSS 3 EXPECTED.

**More than one car.** The 2WD copy is not car-0-only: +0x5af680 (and +0x5b17c0 for 4WD) look the car
up in the extension table by its index (+0x3e9c) and run the copy for any car with an entry, so the
port's rpm rule (CSP's multiply whenever the engine has the detour) is already right for car 1. A
two-car row with BDC S14 as both cars cannot run yet: CSP's dirt/trail loop +0xb44200 (from +0x6a65e0
via +0x8cc4c0) reads each later car's avatar from the car list +0x28213d8, whose end (+0x28213e0)
csp_oracle never sets without CSP_ORACLE_FRAMES, and faults at +0xb44335 (null). csp_oracle work, about
0.25 session.

## Resume 3: the re-seat as CSP does it, the torque reader, the owner

**The rods.** CSP re-seats steering rods at four places: its `Car::forcePosition` hook (+0x58d330 ->
+0x86c000, all four unless the record's skip bit +0x6d0 is set for the wheel), `Car::resetSuspensionDamageLevel`
(+0x586be0, record +0x6d1 = 0x0F), its suspension damage (+0x88b430 / +0x88b500, bits as the damage
grows) and the setup step's forced first run (+0x1159f70, the rear toe items). The pending bits are
read at the end of CSP's `Car::step` (+0x58c536): the rears only (bits 1 and 2 cleared with no call),
when `SteeringSystem.has4ws` (car+0x3c00, acs.pdb) is 0. A rod's anchors depend only on the pose and
nothing moves the bodies before the next world step, so one pending flag (`csp_reseat_rears`, set at
construction, by `force_position_with` and by `reset_suspension_damage_level`, taken by the step)
gives the same bytes. Proof: every joint's two anchors at step 0, game against port, all ten BDC cars:
21 joints, 0 differ (`re/scratch/taskC9/r3/anchors.sh`); negative: the traces from before the re-seat
(Resume 2) differ on the rear rods. S14's first difference did not move with it (step 4 mz[1]).
Shortcut: CSP's own suspension damage and the steer joint override (+0x859f20, the +0x6d0 skip bits)
are not ported.

**The torque reader.** csp_oracle's world compare (port.rs `compare`, with `CSP_CORE_TRACE` only) reads
each body's tacc from CSP's world; a gap from the mirror is traced as an `add_torque` (the gap in f32)
and the mirror takes CSP's sum, so the force trace is whole. S14's calls then match step for step to
step 5 as multisets (`re/scratch/taskC9/r3/fset.py`; the reader's line comes at the step's end);
negative: with the read engine torque line taken out, step 1 differs.

**The owner (S14 step 4, 350Z step 20).** The Tyre images at the tyre step's entry are equal at those
steps (`td.sh`, `tdcmp.py`), the outputs not (S14 wheel 0: mz +0x308, road_velocity_x +0x60c,
sliding_velocity_x +0x608, total_hub_velocity +0x614, thermal_input +0x330); the join is IDENTICAL, so an
input differs. In acs's `addTyreForces` (VERSION < 10) the hub's `getPointVelocity` answer differed by
one ulp (S14 step 4 wheel 0 vel.z; step 3 wheel 2 vel.x first). Its inputs are the bodies: rustyAC's
world dumps against the mirror's (CSP's) first differ at the second world step, in the chassis tacc
(913.7080986186683 CSP, 913.7080986363011 port). Root cause: the engine detour's crank reaction goes
through `addLocalTorque` (+0x9340e0 -> `dBodyAddRelTorque` +0x91ae30: R t in doubles added to tacc
as `(z r2 + x r0) + (y r1 + tacc0)` ...), the port rotated it to f32 first and added that with
`addTorque`. The f32 torque was the same (so the force trace matched), the double sum was not. Fixed:
`Core::add_local_torque`, used by the car's ADD_LOCAL_TORQUE and by the mirror (+0x9340e0 was skipped as
not ported). After it the world dumps are equal at every world step (S14 6 steps, 350Z 22) and the
rows run equal to step 424 (rows6):

| car | physics equal to (rows5 -> rows6) | next difference | owner |
|---|---|---|---|
| s14 | 3 -> 424 | step 425 suspension_matrix[4] | not traced |
| 350z | 19 -> 424 | step 425 suspension_matrix[4] | not traced |
| ae86 | 9 -> 424 | step 425 suspension_matrix[4] | not traced |
| altezza | 5 -> 424 | step 425 suspension_matrix[4] | not traced |
| aristo | 9 -> 424 | step 425 suspension_matrix[4] | not traced |
| e36 | 11 -> 424 | step 425 suspension_matrix[4] | not traced |
| miata | 61 -> 301 | step 302 world_matrix[3] | not traced |
| r32 | 18 -> 424 | step 425 suspension_matrix[4] | not traced |
| rx7 | 11 -> 424 | step 425 suspension_matrix[4] | not traced |
| s13 | 11 -> 424 | step 425 suspension_matrix[4] | not traced |

Nine cars at the same step on the same front hub value points at the drive, not the car: a guess
(unchecked) is the first steering of the lap, where the front gyro torque's steer share (Resume 2) stops
being 0. Also seen: the mirror answers wheel 0's step-time set-up ray (+0x92fac0) with ODE's normal,
CSP with Embree's (one ulp): the port core's Embree gate waits for a +0x92b970 tyre ray that extended
cars never make; rustyAC's own caster gives CSP's normal, so this is the oracle's only.

## Resume here

Part A is done. Next: the step-425 difference (owner, likely the steer share), then Part B, the engine
pieces 4, 9, 11 (rest), 13 and 14 in the rows' order. Left of C9: about 4.4 sessions by the table, plus
0.25 for the two-car oracle fix. Scratch runners: re/scratch/taskC9/r1 (rows.sh, force.sh STEPS=n,
xmm.sh, watch.sh), re/scratch/taskC9/r2 (rows.sh/rows.re, hook.sh, fdiff.py, neg.sh), re/scratch/taskC9/r3
(anchors.sh/.py, fset.py, td.sh + tdcmp.py, ct.sh, fix.sh, join.re).
