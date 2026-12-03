# "Next instance" judge (`harness/check_next.py`)

What the GUI's Next buttons do after a SAT answer, compared with Java Alloy 6.2.0's `A4Solution.fork(code)`
(what VizGUI's buttons call):

| op | Java | button | Rust |
|----|------|--------|------|
| `N`  | `fork(-3)` = `next()` | static "Next" | `alloy_translate::next_solution_kept` (blocked primary models, one kept solver) |
| `C`  | `fork(-1)` = `nextC`  | New Config | `next_temporal_solution(.., TemporalNext::Config)` |
| `P`  | `fork(-2)` = `nextP`  | New Trace  | `TemporalNext::Trace` |
| `I`  | `fork(0)`  = `nextS(0, 1, vars)` | New Init | `TemporalNext::Init` |
| `F1`, `F2` | `fork(k)` = `nextS(k, 1, vars)` | New Fork while state k-1 is shown | `TemporalNext::Fork(k)` |

## Cases (`next_common.make_cases`)

- every command of `harness/next/models/*.als` (synthetic temporal models), symmetry 0 and 20, ops `P,C,I,F1,F2`,
  cap 12;
- corpus SAT commands Java solves in under 1.5 s (CLI goldens): temporal ones with the temporal ops at symmetry 0
  and 20 (cap 12), static ones with `N` at symmetry 20 (cap 10; symmetry 0 is judged by `check.py --count`).

Case id: `<file>#<command index>@s<symmetry>`.

## One run

Java: `java -cp <jar>;harness/java-oracle/classes NextOracle --file F --cmd I --symmetry S --cap N --ops ...`
Rust: `alloy-rs next-count --file F --cmd I --symmetry S --cap N --ops ...`

Both print one JSON line:

```json
{"cmd": 0, "symmetry": 20, "status": "SAT|UNSAT|ERROR", "temporal": true,
 "first": {"trace_length": 2, "loop": 1, "states": [{"this/A": [["A$0"]], ...}, ...]},
 "counts": {"C": 9, "P": 12, ...}, "errors": {"F2": "ErrorAPI: ..."}, "error": "only when status is ERROR"}
```

`counts[op]` = the answers produced by repeating `op` from the first answer, the first one included, until
"no more" or `cap`. Every op starts from the first answer (Java solves afresh per op, which is deterministic; Rust
reuses the one printed as `first`, since its solver portfolio may find another one when solved again). `errors[op]`
= the op was refused (Java: an exception such as Pardinus' "Cannot iterate boundless after segment iteration").

## Verdict

Per case: `status` and `temporal` must be equal. `C` and `N` enumerate every configuration / instance, so they
never depend on the first answer and are always compared. `P`, `I` and `F*` depend on it (its configuration and
prefix): compared only when Rust's `first` equals Java's, else counted as "not comparable". An op must be an error
on both sides or on neither. Exit 1 on any difference.

Rust's first answer comes from a batsat portfolio (not SAT4J), so it is often another (equally valid) answer than
Java's; when a portfolio member without Java's symmetry-breaking predicate wins, the answer is moved to its
symmetric twin that the predicate keeps (`pardinus::translator::java_sbp_twin`), as Java's own answers always
satisfy it, so `N` / `C` counts stay Java's.

## Goldens

`python harness/gen_golden_next.py [-j 4]` (environment builder only) writes `harness/golden_next.json`:
`{"schema": 1, "tool": "...", "cases": {"<id>": {"case": {...}, "java": {<Java's line>}}}}`.
Needs `NextOracle.class`: `javac -nowarn -encoding UTF-8 -cp reference/bin/org.alloytools.alloy.dist.jar
-d harness/java-oracle/classes harness/java-oracle/src/AlloyOracle.java harness/java-oracle/src/NextOracle.java`.
