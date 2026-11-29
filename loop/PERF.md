# PERF — performance loop state (used by loop/PROMPT_PERF.md)

Judge: `python tools/ab.py ...` (read its docstring). Sequential, interleaved, min-of-N, identical-result check.
Edit this file freely: tick backlog items, add LEDGER rows, refresh STANDING. Keep it short (numbers, not stories).

## Goal
**Sum of Rust wall-clock time (one process per command) over the frozen TOP10 (the 10 slowest corpus commands) down by 10 % vs the baseline S0.**
Done at `S_now / S0 <= 0.90`. Guards: holdout (ranks 11-30) and the full corpus must not get slower; identical results.

## FROZEN SET + BASELINE (H0 fills this in from `loop/perf_sets.json`; never change it afterwards)
- baseline commit: _tbd_    machine/date: _tbd_    S0 = _tbd_ ms (min of 3, sequential)
- A/A noise (top10 sum / worst command): _tbd_   -> thresholds in force: ACCEPT ratio <= _tbd_ (provisional 0.97), per-command slower > _tbd_ % (provisional 5 %)
- `S_now / S0` = **1.000** (update after each ACCEPT)

| rank | corpus id # command | rust ms | java ms | parse/translate/solve ms | winner config | NO_EXACT faster? |
|---|---|---|---|---|---|---|
| 1..10 | _tbd_ | | | | | |

HOLDOUT (ranks 11-30): _tbd_

## Do NOT retry (measured and rejected earlier; details in NOTES.md "PERF 2026-11-22 (1)/(2)")
- Glucose LBD clause DB / dynamic restarts; Glucose binary-implication learnt minimization (+5 %); ternary watch lists;
  longer SBP (`symmetry` > 20); plain learnt-limit sweeps; carrying VSIDS activity into the post-BVE solver stage.
- Luby restarts (5x slower than geometric on hard UNSAT); `phase_saving=0` (helps one command, hurts dijkstra); `splr` (4x slower).
- Plain Tseitin vs polarity encoding (no difference); disabling symmetry breaking (15 regressions).
- A 5th portfolio thread (+3 % only); more than 4 threads (gate runs -j8). Debug atomics in hot paths (contended by the portfolio threads).
- Anything that changes gate order / CNF / SBP / atom naming / the exact pipeline's output.

## BACKLOG (top = next). H0 is mandatory first; H1.. below are PRE-H0 GUESSES, H0 rewrites them from the TOP10 profile.
- [ ] H0 Freeze TOP10/holdout, S0, A/A noise, per-command phase split, winner config, NO_EXACT comparison (see PROMPT_PERF.md step 2).
- [ ] H1 (guess) Critical path of SAT commands: if default >> `ALLOY_RS_NO_EXACT=1`, the exact thread is the critical path;
      profile it with phase timers; remove one copy/allocation/pass. Deterministic work reduction.
- [ ] H2 (guess) Kodkod->CNF translation of whole-matrix formulas (high fan-in AND gates): allocation/hash-consing cost in
      `pardinus` circuit construction. CNF must stay byte-identical (`KSAT_DUMP`).
- [ ] H3 (guess) Temporal: translation rebuilt per trace length k; reuse k-independent parts. Results must not change.
- [ ] H4 (guess) BVE (`satsolver::simp`) cost share on hard UNSAT: cheaper occurrence lists / subsumption queue / early exit.
- [ ] H5 (guess) batsat BCP memory layout (clause arena, watcher size, `reduce_db` cadence), same search, cheaper per propagation.

## LEDGER (append one row per experiment; newest at the bottom; seeded from NOTES.md)
| id | outcome | change | top10 sum before -> after (ratio) | holdout / full ratio | S_now/S0 | why |
|---|---|---|---|---|---|---|
| s1 | ACCEPT | vendored batsat with binary-clause watch lists (SBP configs only) | hard UNSAT ~ -7 % | n/a | n/a | BCP over Kodkod gate chains |
| s2 | ACCEPT | `satsolver::simp` two-stage BVE (2000 conflicts plain, then BVE + fresh solver) | hotel4 6.0 -> 3.2 s | n/a | n/a | easy problems never pay for BVE |
| s3 | ACCEPT | temporal: after two UNSAT trace lengths try the longest first | leader_events#3 3.7 -> 0.75 s | n/a | n/a | SAT(k) implies SAT(k+1) |
| s4 | ACCEPT | 2-input gates hash-consed without allocation; join accumulates in sorted Vec; debug atomics only under `KTIME` | translation -x | n/a | n/a | byte-identical CNF; atomics contended by 4 threads |
| s5 | ACCEPT | portfolio = 3 SBP relation orders + 1 no-SBP, chosen from a per-config timing matrix | 26.8 -> 21.4 s | n/a | n/a | UNSAT proof time varies 2-10x with SBP order |
| s6 | ACCEPT | `Tr::ty` env cached per `local_bound` version | hotel2#2 133 -> 9 ms | n/a | n/a | recomputed all local types per call (>95 % of translation) |
| s7 | ACCEPT | batsat `propagate`: unchecked long-clause loop + prefetch of the clause 2 watchers ahead | BCP ~ -8 % | n/a | n/a | cache misses on clause memory |
| s8 | REJECT | Glucose LBD + dynamic restarts; binary-implication minimization; ternary watches; longer SBP; splr | <1 % / +5 % / none | n/a | n/a | see do-not-retry |
