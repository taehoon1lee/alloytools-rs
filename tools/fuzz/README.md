# Differential fuzzing against Java Alloy 6.2.0

Generated models (`gen.py`, deterministic per seed) are run by Java (`harness/java-oracle`: `AlloyOracle`,
`NextOracle`) and by `alloy-rs`, and compared (`fuzz.py`). Unlike the corpus judges, the inputs are new every
time you pick new seeds, so the check measures how well the port generalizes beyond the sample models.

```
cargo build --release
python tools/fuzz/fuzz.py --n 300 --seed 0 -j 6      # seeds 0..299
python tools/fuzz/fuzz.py --seeds 17,42              # re-run some seeds (models in tools/fuzz/out/, git-ignored)
python tools/fuzz/gen.py 17                          # print the model of seed 17
```

What is compared per model: file status (and error position, soft), command headers (`Command.toString()`,
temporal flag, trace bounds), the verdict of every command Java decides (Rust runs with `--verify`, so its instance
is also checked by the independent evaluator), solution counts at symmetry 0, and Next / New Config counts at
symmetry 20. Categories and exit code: see the docstring of `fuzz.py`. Failing models are copied to
`tools/fuzz/out/fail/`.

The generator covers sig hierarchies (abstract / one / lone / some / var, extends / in), fields (multiplicities,
arrows, Int, seq, var), util/ordering, quantifiers, set and relational operators, comprehensions, let, if-then-else,
integers, preds / funs / asserts / sig facts, Alloy 6 temporal operators, and run / check commands with labels,
scopes (exactly, int, seq, steps, expect).

## Results (2026-12-03)

Seeds 0..699 (700 models, 640 loaded by Java, 102 temporal, 1545 commands decided by Java, 496 SAT): every model is
equal on all hard checks after the fixes below, except one status difference (seed 470) and 3 soft `tcount`s:

- **Load-time type errors** (`status`: Java `type_error`, Rust `ok`): Rust has no port of Java's bottom-up type
  checker (`ExprBinary`/`ExprUnary`/... constructors: arity errors such as a join of two unary sets,
  `ExprBadJoin`). Rust only checks calls and ambiguous names (`alloy_core::jtype`), so such a model loads and the
  command fails later (or, if the bad expression is never solved, runs). Task M9 in `loop/TASKS.md`.
- **Temporal `--count` with several configurations** (soft `tcount`): Java counts the traces of the configuration
  of its first answer (SAT4J); Rust picks the lexicographically smallest configuration.

Fixed from the fuzz findings (each with a unit test, `alloy_translate::fuzz_regressions`, parser test):
ScopeComputer command checks (subset / one / lone / some / var one sigs, duplicate scopes, String, bitwidth,
`steps` on static models), raised parent scopes, `CompModule.resolveCommand` scope errors ("The sig ... cannot be
found", mutable sub sigs, exact var sigs) as load-time errors reported after the type errors of bodies and facts
(`CompModule.resolveAll` order), per-command temporal detection
(`CompUtil.isTemporalModel`: calls are not followed) and Pardinus' static reading of temporal operators,
`CompFilter` labels after `for N`, temporal `--count` from `min_trace > 1` (`nextP` blocking), `var one` sig scopes
and symbolic field bounds, and the evaluator's `let` / call substitution under temporal operators.
