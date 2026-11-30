# Architecture notes

See [EXACT_PORT.md](EXACT_PORT.md) for the pipeline stages and their verification, and
[JAVA_MAP.md](JAVA_MAP.md) for where each Java file went.

## Solving pipeline
- **Unified pure-MIT pipeline**: a single pipeline translates Alloy → Pardinus AST (`crates/alloy-translate/src/exact/`) → Boolean circuit (`crates/pardinus`, wiring `Options.{symmetry, skolem_depth, no_overflow, unrolls}`) → 4-thread `batsat` portfolio (`solve_portfolio`, racing `JavaOrder`/`ArityDecl`/`DeclOrder`/`NoSbp` SBPs + restart/polarity schedules including fixed negative polarity). Any SAT model is runtime-verified against both the pre-BVE CNF (`verify_cnf_model`) and the SBP-free original circuit (`Factory::eval_bv`), failing loudly on any mismatch. Temporal commands use `pardinus::temporal::solve` over `min..=max` steps.
- **SAT solver**: the pure-Rust `batsat` (MiniSat family, vendored in `crates/batsat` with binary-clause watches) sits behind the `satsolver` trait; `satsolver::simp` adds MiniSat-style variable elimination.

## Temporal logic (Alloy 6)
(`crates/alloy-translate/src/exact/`, `crates/pardinus/src/temporal.rs`)
- Traces of length k are solved for k = min..max steps (default 1..10), stopping at the first SAT; after 2 UNSAT lengths, a max-trace probe (`max_trace`) fast-paths UNSAT bounds (`KTRACE_ALL=1` disables the probe). An unbounded `N..` steps range gives the same ERROR as Java ("Bounded engines do not support complete model checking.").
- Uses Pardinus's `LTL2FOLTranslator` and `TemporalBoundsExpander` (`ExplicitUnrolls` with unroll count derived from past-operator nesting height `countHeight`), expanding `var` sigs/fields with a trailing time column and encoding future/past operators (`always`, `eventually`, `after`, `before`, `historically`, `once`, `until`, `since`, `releases`, `triggered`, `'`) over explicit trace/loop relations.
- Each trace step `k` can solve either via the 4-thread `BatSat` portfolio (`solve`) or sequentially in `record=true` mode (for `cmp_alloy.py` 8/8 temporal `.kk`/CNF verification).

## Solution counting (`--count`)
(`alloy_translate::count_solutions`, `pardinus::translator::{count_all, count_projected, first_instance}`, `pardinus::temporal::count_solutions`)
- Non-temporal models: solutions are counted one by one without symmetry breaking, adding a clause that blocks the primary and skolem variables of each solution found (limit N, reported as `count_capped`).
- Temporal models follow Pardinus `next()` semantics. The first solution fixes the static relations (`first_instance`); afterwards only distinct lasso traces are counted, over increasing trace lengths. Each trace is counted once, at its minimal prefix and minimal loop period (`canonical_lasso`).
- Java's count depends on its first solution (MiniSat's false-first phase), so the static-relation variables are chosen lexicographically smallest (`first_instance` + `SatSolver::solve_assuming`).
