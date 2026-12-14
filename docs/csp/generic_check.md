# Task Q3: one checker for any CSP function

A port written against memory by address (`csp::ram`: `Ram`, `Regs`, `Port`, `PORTS`) needs no checking code of
its own: csp_oracle's break kind `@` (`generic.rs`) runs it at the function's entry on an overlay of CSP's live
memory, lets CSP's own code run, then compares the port's writes, rax, xmm0 and what CSP changed in the 0x400
bytes after every pointer the port got or read. `CSP_ORACLE_FUZZ=n` adds n forced cases a call (other floats,
flags, small integers, pointers; unread floats scrambled). Kind `=` (`tools/csp_oracle/blocks.py`) lists the
blocks nothing reached.

## State: done

| Step | State |
|---|---|
| Checker, reference pieces (rate, lut_pair, shape) | done: 0 differ; three ports broken on purpose all caught |
| Ports: dampers, bump-stop list, brake cooling, anti-roll bars | done, table below |
| `csp` proof case `generic ports` (tc_cosmic, 300 steps, 12 ports, natural and forced) | IDENTICAL, in every quick csp run |
| `run_all.sh --quick --changed` | 14 areas, 277 of 277 identical (2026-12-14, 1h05m) |
| The plan's sessions task by task | done, "What it would change in the plan" |

## The ports

| Port | Instructions | Cars | Natural calls | Forced | Differ | Blocks not reached |
|---|---|---|---|---|---|---|
| damper force +0x8291b0, hysteresis +0x8290c0 | 277 | VRC alpha 2026, tc_cosmic | 36,000 | 138,629 | 0 | 3 of 46 (a blow-off line with points) |
| bump-stop list +0x8200c0 and four callees (allocates) | 279 | VRC alpha 2026, tc_cosmic | 152 | 1,007, none of the growth itself | 0 | 11 of 31 (insert not at the end, blocks of 4 KB on, throws) |
| brake cooling +0x811200 and two callees (virtual calls) | 450 | VRC alpha 2026, tc_cosmic | 2,150 | 3,729 | 0 | 1 of 37 (car index 256 on) |
| anti-roll bars +0x8473b0, two status getters (virtual calls) | 496 | RSS 3 V6 2026, VRC alpha 2026, tc_cosmic | 14,000, one different result a car | 43,673 | 0 | 7 of 65 on the RSS (a 2D table, curves of no or one point) |

(Runs d4, v4, b7, u1, u2 and arb_* in `re/scratch/taskQ3/runs`. A branch not reached writes one `(unproven)` log line.)

## What it found

- Natural calls can prove nothing: `sctm::shape` gives one NaN in all 23,628 calls of the S14's 2000 steps.
- Forced cases found three faults in shared, hand-proven code: `lut::bounds` (which NaN wins), `csp::powf`
  (a quiet NaN to the power 0 is 1) and `csp::air` (MSVCR120's `expf` at -inf), and one in the new brake port (the ground plane read from the wrong
  object, hidden because road and air are equally warm in the drive).

## What it cannot see

A write outside the windows that the port misses; in natural calls, a missed write of the value already there; a
branch on an integer, zero or pointer the port never reads; integers of 4 or more are never forced; calls that
allocate or free, and pieces inside a function, are never forced; a piece's locals on the stack are not compared;
the values CSP gives its car debug app (+0x72d200) are left out of the ports.

Cost: on a `Heap` the damper force takes about 2 to 3 us a call against about 12 ns on plain values (measured
with the PC busy). None of these ports is called from the game yet.

## What it would change in the plan

How much of each task is per-step maths, the code this method was measured on (`re/scratch/taskC4b/split.py`: a
function counts as maths when a quarter or more of its instructions are float moves and arithmetic; checked on 13
known functions, loaders have 0.05 to 0.14 and step code 0.30 on):

| Task | Static | Maths | Loaders | Other | Sessions today | With this method |
|---|---|---|---|---|---|---|
| C4b-1 readers, links, flex | 12,538 | 25 (0 %) | 82 % | 17 % | 4-5 | 4-5 |
| C4b-2 suspension | 40,750 | 6,979 (17 %) | 58 % | 24 % | 12-15 | 9-13 |
| C4b-3 engine, brakes, ABS | 47,294 | 4,488 (9 %) | 42 % | 48 % | 14-18 | 12-16 |
| C4b-4 colliders | 7,939 | 311 (3 %) | 79 % | 16 % | 3 | 2-3 |
| C4b-5 controllers, TC2 | 31,952 | 1,736 (5 %) | 65 % | 28 % | 10-12 | 9-11 |
| C8 COSMIC, steering | 50,037 | 7,195 (14 %) | 56 % | 28 % | 15-19 | 11-16 |
| C4b-6 script natives | 17,783 | 1,204 (6 %) | 25 % | 67 % | 6-7 | 5-6 |
| C4b-7 no installed car | 36,768 | 7,364 (20 %) | 55 % | 24 % | 11-14 | 7-12 |
| 84 the `_DONE` experiments | 9,826 | not split | | | 3-4 | 3-4 |
| **total** | **254,887** | **29,302 (12 %)** | | | **75-94** | **60-86** |

The last column takes 4,000 to 6,000 proven instructions a session for the maths (an estimate from four ports) and
today's 1,200 to 1,500 for the rest; the maths is taken as all run (best) or 1 / 2.27 of it (the survey's
calibration, worst). Loaders were not tried: they run once, allocate (so no forced cases) and work on CSP's strings
and ini objects, which rustyAC holds as Rust values (`csp::config`, `inipp`), not at addresses. "Other" is small
helpers, containers and glue; the checker takes them, at no measured rate.
