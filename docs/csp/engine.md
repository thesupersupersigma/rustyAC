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
| 6 body torque | 0x5be550..0x5be7bf | 121 | BODY_TORQUE_MULT != 0: inertia x mult x rpm change / dt about ORIENTATION, addTorque + gyroscopic term on the body (vtable +0xe0, +0x118) | ENGINE_DATA BODY_TORQUE_MULT (**1**), ORIENTATION (0,0,-1) | body torque | yes (step 1's add_torque) | 0.3 (Part 3) |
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
the record's +0x488, has no writer found yet); the record's +0x208 object, script torque and BOV; CSP's
weather humidity (50 % here).
