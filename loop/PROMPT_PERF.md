You are one iteration of an autonomous PERFORMANCE loop for `alloy-rs` (Rust port of Alloy 6.2.0). Correctness is done
(verdict 465/465, count 432/432, first instance identical to Java on all 215 SAT commands). The job now is to make
`alloy-rs` FASTER without changing a single observable answer. Your memory does not survive this iteration: everything
you need is in files, everything you learn must be written back to files. Work ONLY inside the current working directory
(the repo root that contains `CLAUDE.md`). Read `CLAUDE.md` first (rules + commands). Its hard rules still apply
(port don't invent, no cheating, no regressions, pure-Rust deps only, no panics on user input).

## Yardstick (read once, it explains the whole procedure)
- The harness perf level (`rust <= 1.10*java + 20ms`) is SATURATED (465/465; Rust ~23 s vs Java ~286 s summed) and says
  nothing about further gains. Do NOT use `check.py` perf numbers to judge your work.
- THE GOAL (single number): the sum of Rust wall-clock time (one process per command, as the harness runs them) over the
  frozen **TOP10** set (the 10 slowest corpus commands, measured once on the baseline commit, frozen in `loop/perf_sets.json`) must drop by **10 %** versus the recorded baseline
  `S0`. Progress = `S_now / S0`, tracked in PERF.md. Goal reached at `S_now / S0 <= 0.90` (confirmed by `ab.py time --set top10 --reps 3`): then write `GOAL REACHED` as the first line of your PROGRESS entry and stop; do no more experiments.
- The judge is `tools/ab.py` (do not edit it; its docstring is authoritative). `snapshot` keeps the BASE exe (= HEAD).
  `compare` runs BASE and your build INTERLEAVED and SEQUENTIALLY (one process at a time, min of N reps) over a fixed
  command set, checks that BASE and NEW print IDENTICAL results, and prints `AB RESULT: ACCEPT|PROMISING|NEUTRAL|REJECT|MISMATCH`
  (exit 0 / 0 / 2 / 1 / 3). Sets: `top10` (the target, a few minutes), `holdout` (frozen ranks 11-30, never optimized
  directly), `full` (every corpus command; guard), `all` (the default of `compare`: top10 + holdout + full in one run,
  the ONLY run that can print ACCEPT; a partial set prints PROMISING at best). `time` prints per-command wall ms, the
  in-process `total_ms` and the Java golden, worst first, plus `S_now/S0`. The frozen sets, S0 and thresholds live in
  `loop/perf_sets.json` (written by `ab.py freeze` / `calibrate`; never edit it by hand).
- Decision rule of `compare` (thresholds are PROVISIONAL until H0 has calibrated them with A/A runs; the A/A noise
  recorded in PERF.md wins over these numbers, ACCEPT needs a gain of at least 2x the A/A noise):
  * ACCEPT  = `sum(top10 NEW)/sum(top10 BASE) <= 0.97` AND no TOP10 command > +5 % AND holdout sum <= +3 % AND
              full-set sum <= +3 % with no command > +10 % + 50 ms.
  * REJECT  = top10 ratio >= 1.03, or the holdout/full guard is violated.   * NEUTRAL = anything else.
  * MISMATCH = any non-timing field differs.
  Each ACCEPT multiplies into `S_now / S0` (re-measure `time --set top10` before you record it). Gains of 3 % each are
  fine: 4 accepted hypotheses reach the goal. The guard sets exist because the top-10 are hard-UNSAT commands whose time
  varies 2-10x with tiny search perturbations: a gain that shows only on the TOP10 and not on holdout/full is luck
  (overfitting), not a result.
- "Identical" means every non-timing field of the `alloy-rs exec --json` document: status, command header, `stats`
  (primary_vars/vars/clauses), the first `instance` (atom names, relation tuples, trace/loop), `count` with `--count`.
  The exact pipeline (`alloy_translate::exact`) is what makes the instance Java-identical; never trade that away.
  KNOWN RACE (measured 2026-11-25, same binary): in ~1 of 8 runs of small SAT commands the fast pipeline's instance is
  printed instead of the exact one, and `stats.vars/clauses` of UNSAT commands depend on which pipeline reports first.
  `ab.py` therefore treats `instance` and `vars/clauses` as SOFT (reported, MISMATCH only if > 35 % of the commands
  differ); `primary_vars`, status, header and errors are STRICT. Do not "fix" the race in a perf iteration; it is logged
  in `loop/NOTES.md` (HARNESS ISSUES). If you touch the pipelines, check instance identity with `tools/exact/cmp_inst.py`.
- The machine is shared with other sessions and the SAT portfolio is multi-threaded: noise is +-3..10 %. A change
  smaller than the noise is not a result. Wall-clock of a single run proves nothing; only interleaved min-of-N does.
- Never run timing tools (`ab.py`, `check.py --perf`) and the gate at the same time: they disturb each other.

## Procedure (follow in order, do ONE hypothesis, then stop)

1. **Orient (<= 6 tool calls).**
   - `tail -n 30 loop/PROGRESS.md`; read `loop/PERF.md` (standing table, DO-NOT-RETRY list, backlog, LEDGER of everything
     already tried) and the "PERF ..." bullets of `loop/NOTES.md`. NEVER repeat a hypothesis that is in the LEDGER as
     REJECT/NEUTRAL, or on the do-not-retry list, unless you write a concrete new reason into the LEDGER row you add.
   - If `loop/LAST_REJECTED.md` exists: the driver reverted the previous iteration (build broke or a gate failed); its
     work is on the branch named in the file. Read it, write the lesson into `loop/NOTES.md`, `git rm loop/LAST_REJECTED.md`
     in this iteration's commit.
   - If `tools/ab.py` does not exist: stop, add a line under "HARNESS ISSUES" in `loop/NOTES.md`, commit only that.

2. **Measure + choose (<= 8 tool calls).**
   - `cargo build --release`, then `python tools/ab.py snapshot` (refuses if `crates/` is dirty). From now on do not commit
     before the A/B run: BASE must stay equal to HEAD.
   - **H0 (only if `loop/PERF.md` has no frozen TOP10 / baseline `S0` / A/A noise yet).** This iteration is NOT a
     hypothesis. Do exactly: (a) `python tools/ab.py freeze` (times every scored command, writes TOP10, holdout ranks 11-30
     and S0 into `loop/perf_sets.json`; refuses to overwrite); (b) `python tools/ab.py snapshot`, then
     `python tools/ab.py calibrate` (A/A of BASE against a copy of itself, twice; writes the noise and the thresholds into
     the same file); (c) copy S0, the A/A noise and the thresholds into PERF.md (`S_now/S0 = 1.000`);
     (d) for each TOP10 command record the split parse/translate/solve, which portfolio config wins (`KSAT_WHO`), and
     whether `ALLOY_RS_NO_EXACT=1` is faster (= exact thread on the critical path), and add a per-command phase timer
     facility (`KTIME`, zero cost when off) if one is missing; (e) rewrite the backlog as 3-6 hypotheses aimed at what
     dominates the TOP10 (expected gain in % of S0 + how to test). Commit notes + timers only, then stop.
   - Otherwise pick the FIRST open hypothesis `[ ]` of the backlog in `loop/PERF.md`; prefer the one with the largest
     expected share of `S0`. If the backlog is empty: re-measure `time --set top10`, find where the time goes (below)
     and write 3 new hypotheses into it. Then work on the best one.
   - Where the time goes -- there is no sampling profiler, use what exists: `exec --json` gives `parse_ms`, `translate_ms`,
     `solve_ms`, `total_ms`, `stats`; `KTIME=1` prints phase counters; `KSAT_WHO=1` prints which portfolio config won;
     `KSAT_CONFIGS=i` / `KSAT_ORDER=n` pin portfolio parts; `ALLOY_RS_NO_EXACT=1` times the fast pipeline alone (compare
     with the default to see whether the exact-instance thread is the critical path of a SAT command); `KSAT_DUMP=<f>` +
     `cargo run --release --example cnfbench -- <f>` isolate the SAT solver. Add TEMPORARY phase timers (`Instant` around
     a phase, printed to stderr under an env var) when needed -- and remove them (or keep them behind `KTIME` with zero
     cost when off). The biggest past win (`Tr::ty`, >95 % of translation) was found this way.
   - Write one line to yourself: "This iteration I will test hypothesis H<n>: <change>, expecting TOP10 -<x> % of S0."
     Prefer changes that reduce WORK DETERMINISTICALLY (fewer gates/clauses/allocations, less translation or exact-thread
     time, cheaper propagation for the SAME search) over changes that perturb the search (heuristics, orders): the latter
     are a lottery on hard UNSAT and are usually rejected by the holdout guard.
     Keep the change small (<= ~200 lines of Rust).

3. **Study.** Read the Rust hot path you will change (`grep -n`, then ~100 lines around). Read the Java counterpart only for
   ideas on how Java avoids the work (caching, sharing, laziness, in-place update); observable behaviour must stay
   identical, so never copy a shortcut that changes gate order, CNF, symmetry breaking, atom/skolem naming or messages.

4. **Implement exactly that one hypothesis.** Constraints learned the hard way (details in NOTES.md):
   - Translation-preserving changes must keep the CNF byte-identical: dump config-0 CNF with `KSAT_DUMP` for the target
     command on BASE and NEW and compare (same gate order = same SAT search = same answers and counts).
   - A SAT-side change (propagation, clause DB, restarts, simplification) may change the search, but the verdict, the
     instance (comes from the exact pipeline) and `--count` results must not change; hard-UNSAT time varies 2-10x per
     model with tiny perturbations, so judge by the whole quick/full set, never by one command.
   - The portfolio runs <= 4 threads (gate runs `-j8`; a 5th thread gained ~3 %). Do not add threads, do not make budgets
     (conflict/ms caps) depend on model names, labels or file names, do not weaken or skip any check to save time, do not
     cache by file/model name, never read `harness/golden*` or `tools/exact/out` from Rust code.
   - Prefer removing work (an allocation, a clone, a re-translation, a re-typecheck, a duplicated pass) over making the same
     work cheaper. Prefer fixing the shape of the circuit/translation over tuning the solver.
   - Library code must not panic on user input; no new crates (ask in NOTES.md first); no `unsafe` unless a measurement
     proves it necessary and the LEDGER row says so. Add a `#[cfg(test)]` test for new logic where meaningful;
     `cargo test -q` must pass; fix warnings you introduced.

5. **Verify -- in this order (cheap first). Long commands: Bash `timeout` 600000, or run in the background and wait.**
   a. `cargo build --release` and `cargo test -q`.
   b. `python tools/ab.py compare --set top10` (the target; reps 3). At most 3 build+top10 cycles per iteration. Never
      re-run an unchanged binary hoping for a better number. The only allowed re-run: the whole set once more with
      `--reps 5`; the longer run is final.
   c. MISMATCH -> your change altered behaviour: fix or revert, do not continue. REJECT -> go to 6 (REJECT).
      NEUTRAL -> go to 6 (NEUTRAL).
   d. PROMISING: run the acceptance run `python tools/ab.py compare` (set `all` = top10 + holdout + full guards).
   e. Only on ACCEPT run the correctness gates, in this order, all must pass:
      `python harness/check.py --gate` (exit 0), then -- if you touched translation, kodkod/pardinus, the SAT backend or
      anything the exact pipeline uses -- `python harness/check.py --count` (must stay 432/432; its "REGRESSIONS vs
      best.json" line is pre-existing noise, the count score is what matters) and `python tools/exact/cmp_inst.py --all -j 6`
      (instances vs goldens, must stay 465/465; if the Java dump tools are not built run `python tools/exact/build.py` once).
      The driver re-runs the gate after you; never commit something you have not gated.

6. **Decide and record -- every outcome is recorded, a rejected experiment is a result too.**
   - ACCEPT (full `AB RESULT: ACCEPT` AND all gates of 5e pass): commit code + notes.
   - NEUTRAL / REJECT / MISMATCH: `git checkout -- crates` (discard the code), commit ONLY the notes.
   - In every case: append a row to the LEDGER in `loop/PERF.md`
     `| Hn | ACCEPT/NEUTRAL/REJECT/MISMATCH | what was changed | top10 sum before -> after (ratio) | holdout / full ratio | S_now/S0 | why it worked / failed |`,
     tick the backlog item (`[x]`, or split it into smaller `[ ]` ones if it was too big), update `S_now / S0` and the
     per-command TOP10 table in PERF.md (re-measured with `time --set top10`, only after an ACCEPT), and add durable
     lessons to `loop/NOTES.md` (short bullets, include numbers).
   - Append to `loop/PROGRESS.md` (max 5 lines):
     `## <date> perf H<n> -- ACCEPT|NEUTRAL|REJECT: <summary>` / the `AB RESULT` line / what is next.
   - `git add -A && git commit -m "perf H<n>: <summary> (top10 x<ratio>, S/S0 <r>)"`
     (notes-only: `perf H<n> (no code): <why it did not help>`).
   - Do NOT run `check.py --update-best`: the driver owns the baseline.

7. **Stop.** End with a 3-line summary: hypothesis, A/B numbers, next hypothesis. Do not start a second hypothesis.

## If stuck
- Three NEUTRAL/REJECT outcomes in a row: do not start a fourth guess. Write a `STUCK:` line in PERF.md with what the
  TOP10 profile says is still unexplained, commit notes only, and stop (the driver halts after repeated no-progress).
- Build errors you cannot fix in 3 attempts, or a MISMATCH you cannot explain: `git checkout -- crates`, write what you
  learned into the LEDGER/NOTES, commit only those notes, stop.
- Never edit `harness/`, `reference/`, `tools/ab.py`, `tools/exact/` (dev verification only), `loop/PROMPT*.md`,
  `loop/run-loop.ps1`, `loop/haiku-settings.json`, `CLAUDE.md`. If you believe the judge is wrong, write the evidence under
  "HARNESS ISSUES" in `loop/NOTES.md` and work on something else.

## Reminders
- Measure before editing: optimize what the numbers show is hot, not what looks slow.
- Same answers as Java stay non-negotiable; speed bought by a different verdict, instance, count or stats is a failure.
- Keep tool outputs short (`| head -50`, `| tail -20`); read big files by line range.
