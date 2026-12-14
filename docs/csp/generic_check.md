# Task Q3: one checker for any CSP function

A port written against memory by address (`csp::ram`: `Ram`, `Regs`, `Port`, `PORTS`) needs no checking code of
its own: csp_oracle's break kind `@` (`generic.rs`) runs it at the function's entry on an overlay of CSP's live
memory, lets CSP's own code run, then compares the port's writes, rax, xmm0 and what CSP changed in the 0x400
bytes after every pointer the port got or read. `CSP_ORACLE_FUZZ=n` adds n forced cases a call (other floats,
flags, small integers, pointers; unread floats scrambled). Kind `=` (`tools/csp_oracle/blocks.py`) lists the
blocks nothing reached.

## Resume here

| Step | State |
|---|---|
| Checker, reference pieces (rate, lut_pair, shape) | done: 0 differ; three ports broken on purpose all caught |
| Ports: dampers, bump-stop list, brake cooling, anti-roll bars | done, table below |
| `csp` proof case `generic ports` | **written, never run**: `re/scratch/taskQ3/csp_case.patch`. Forced runs are slow (about 15 ms a case; the brakes at FUZZ=8 over 1500 steps passed the 400 s limit), so time it first |
| `run_all.sh --quick --changed` | **not run** |
| The plan's sessions task by task | not done: needs each task's share of loader code against per-step code |

## The ports

| Port | Instructions | Cars | Natural calls | Forced | Differ | Blocks not reached |
|---|---|---|---|---|---|---|
| damper force +0x8291b0, hysteresis +0x8290c0 | 277 | VRC alpha 2026, tc_cosmic | 36,000 | 138,629 | 0 | 4 of 46 (blow-off curves of one point or more) |
| bump-stop list +0x8200c0 and four callees (allocates) | 279 | VRC alpha 2026, tc_cosmic | 152 | 1,007, none of the growth itself | 0 | 11 of 31 (insert not at the end, blocks of 4 KB on, throws) |
| brake cooling +0x811200 and two callees (virtual calls) | 450 | VRC alpha 2026, tc_cosmic | 2,100 | 167 (501 before the last edit) | 0 | 7 of 37 (duct, car index 256 on, no record) |
| anti-roll bars +0x8473b0, two status getters (virtual calls) | 496 | RSS 3 V6 2026, VRC alpha 2026, tc_cosmic | 14,000, one different result a car | 43,673 | 0 | 8 of 65 on the RSS |

(Natural and forced counts are the runs d4, v4, b6, b7 and arb_* in `re/scratch/taskQ3/runs`.)

## What it found

- Natural calls can prove nothing: `sctm::shape` gives one NaN in all 23,628 calls of the S14's 2000 steps.
- Forced cases found two faults in shared, hand-proven code: `lut::bounds` (which NaN wins) and `csp::powf`
  (a quiet NaN to the power 0 is 1), and one in the new brake port (the ground plane read from the wrong
  object, hidden because road and air are equally warm in the drive).

## What it cannot see

A write outside the windows that the port misses; in natural calls, a missed write of the value already there; a
branch on an integer, zero or pointer the port never reads; integers of 4 or more are never forced; calls that
allocate or free, and pieces inside a function, are never forced; a piece's locals on the stack are not compared;
the values CSP gives its car debug app (+0x72d200) are left out of the ports.

Cost: on a `Heap` the damper force takes about 2 to 3 us a call against about 12 ns on plain values (measured
with the PC busy). None of these ports is called from the game yet.
