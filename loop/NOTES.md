# NOTES — durable knowledge (keep bullets short; newest at the bottom of each section)



## Environment

- Windows 11, Rust stable via rustup, host `x86_64-pc-windows-gnu`, **no C compiler** → pure-Rust crates only.

- `cargo` lives in `%USERPROFILE%\.cargo\bin`; add to PATH if a shell does not see it.

- Java 25 (only for the oracle). Alloy reference jar: `reference/bin/org.alloytools.alloy.dist.jar` (6.2.0).

- On Windows the Java launcher expands `*` arguments as file globs — irrelevant for us (oracle has no wildcard args).



## Harness facts

- Goldens were produced with `TranslateAlloyToKodkod.execute_command` (NOT `execute_commandFromBook`), SAT4J,

  symmetry 20, skolemDepth 0, per-command timeout 60s, sequential (-j1) on this machine.

- Java timings include JVM/JIT cold start per file (first command of a file is the slowest).

- `temporal` in goldens = `A4Solution.getMinTrace() != -1`.

- Instances are informational only: different SAT solvers legitimately find different instances.

- Corpus golden status: 194 ok, 4 type_error, 1 syntax_error (natural.als: duplicate alias).

  Commands: 238 UNSAT, 215 SAT, 12 ERROR (higher-order quantification not skolemizable), 1 Java TIMEOUT (unscored). 19 temporal commands.

- Java SAT/UNSAT total time over the corpus ~286 s; dominated by hotel4 NoBadEntry (47 s), p306-hotel NoIntruder (24 s), temporal buffer (21-24 s).



## Java quirks (add as you discover them)

- Anonymous command labels: `run$N` / `check$N` with N = 1 + number of commands already added (CompModule ~l.1951).

- `Command.toString()` is at `CORE/ast/Command.java` ~l.137; scopes print like `3 Prisoner, exactly 2 X`.



- Lexer (Alloy.lex): longest match, ties -> earlier rule. `1_000` is a "Name cannot start with a number" error

  (name rule ties with decimal and wins). Hex `0x` digits come in pairs (`0xa_b` is an error, `0xab_cd` ok).

- Lexer emits raw `!` `=` for `!=`, `!` `in` for `!in`; the parser must merge them (Java Filter class).

- `Version.experimental = true`, so string literals are accepted. Java keeps the quote chars inside the string

  value; our `Tok::Str` stores the content without quotes (keep this in mind when comparing string constants).



- Expression precedence (CUP call chain, loosest first): `;` (trace seq, right) < `||` < `<=>` < `=>`/`else` (right)

  < `&&` < `until/since/releases/triggered` < prefix `!` `always`.. < `=` `in` `<` `>` `<=` `>=` (+ `!` forms)

  < `<<` `>>` `>>>` < `+` `-` (+ `fun/add`,`fun/sub`) < `fun/mul`,`fun/div`,`fun/rem` < prefix `#`/`sum`/`int`

  < `++` < `&` < `->` (right) < `<:` < `:>` < `.` and `[]` (same level, left) < prefix `~` `*` `^` < postfix `'`.

  So `a + b & c` = `a + (b & c)` and `a.b[c]` = `c.(a.b)`.

- Quantifier keywords (`all no some lone one sum`) are quantifiers only when a `[private] [disj] names :` follows

  and the previous token is not `:` / `disj` (CompFilter). Otherwise they are multiplicity prefixes (`x: one A`).

- `A set -> some B`: multiplicity keywords between/after `->` are merged into the arrow (CompFilter). `A -> set B` == `A -> B`.

- `-1` merges into a number literal only in primary position (CompFilter rule: not after `) ] } ID NUMBER ...`).



## Design decisions

- Surface AST (`syntax.rs`): `c => a else b` is `ExprKind::IfElse`; `a !in b` / `a != b` have no own BinOp —

  build `Unary(Not, Binary(In|Equals))` like Java's `ExprUnary.Op.NOT` wrapping. `a[b]` stays `BoxJoin` until M3.

- SAT backend: `satsolver::BatSat` (pure-Rust MiniSat-like). Java baseline uses SAT4J (Java MiniSat-like).



- Expression parser (`parser.rs`): one method per CUP level, no precedence table. Surface conventions are listed in

  the module doc (e.g. `{}` = TRUE, `disj[..]`/`pred/totalOrder[..]` = `BoxJoin(Name(..))`, `int[e]`/`e.int` = `IntCast`).

- Paragraph parser (`parse_module`): `Super` blocks are `Vec<Expr>` conjuncts; `a; b c` is parsed by `super_p` as

  `a` and `after({b; c})` (Java `SuperP`), NOT by `expr()` (which would make `after(b)` and leave `c` at time 0).

  `pred`/`fun` bodies are `Block(conjuncts)`; `{}` = `Block([])` = TRUE. Sig-local names are kept as `Sig.name`.

  `sig A = B` is `SigExtends::Equal` (Java marker `"="`), `in` is `SigExtends::In`, `extends` is `SigExtends::Extends`.

- Labelled commands (`L: run {..}`) exist in the corpus (Alloy 6 syntax); now parsed (M1.4b).

- Labelled commands: CompFilter rewrites `L: run` to `run L ...`; the label is the ID before the colon. `run L foo` / `run L {`

  means label L; `run foo` alone is a target. A following `Id :` is the next labelled paragraph, not a name.

- Scopes: `for N` is overall only when followed by nothing or `but`; `for 5 int`/`for 3 seq`/`for 2..4 steps` are typescopes.

  `int` and `Int` both set bitwidth. `N..M` is exact when N==M. `3:2 Node` = increment 2, end MAX (increment comes before the sig).

  The Java `c(...)` extraction (univ/int/seq/steps out of the list, dup errors) is done in the parser (`Parser::scope`).

- Labels for CommandInfo: explicit label, else the target name, else `run$N`/`check$N` (N = 1 + commands before it).

- Known gaps (not ported yet): `int[a, b]` multi-argument form (error for now); the `x = e` declaration form

  (`Declb EQUALS`, used for fields); multiplicity on `in`/`=` right operands is not rewritten to `*Of` forms (M3 must

  apply `CompModule.mult`).

- Ambiguous names are a load-time type error only as the direct operand of `#`/`no`/`some`/`lone`/`one`

  (`jtype::check_ambiguous_names`); other positions need Java's top-down relevant types and still fail per command.



- Module loading (`loader.rs`): `open` target not next to the file -> embedded library (`stdlib.rs`). `examples/algorithms/messaging`

  is embedded too (Java gets it from the distribution `models/`). Default alias = last segment if plain identifier and no args, else `open$N` renamed to that segment when free.

- OPEN QUESTION (natural.als): Java rejects `open util/integer as integer` ("same alias") even alone in a neutral module, but accepts `as foo`

  and no alias; `open util/ordering as integer` after `open util/integer as bar` is also rejected. The clash source is not in addOpen's

  visible state; investigate the `opens` map seeding in CompModule (~l.1370 `opens.clear()` pass) before porting.



- IMPLICIT `integer` OPEN (Java): every module except util/integer implicitly has `open util/integer as integer`; that is why

  `minus[a,b]` and `integer/minus` resolve without an open, and why an explicit `open ... as integer` is a syntax error (natural.als).

- Macros: `m[a,b]` is a call only if arity matches; `x.m[a]` passes the receiver first; a parameterless macro boxed with args is a join.

- Funcs: `x.f` / `x.f[a]` with f taking params = call with the receiver first (`p.grandpas`).

- Root module parameters (`module m[Addr]` as root) become free sigs.

- Corpus survey (`cargo test corpus_resolution_survey -- --nocapture`): 113 resolved, 2 unsupported (string constants, overloads with args), 1 expected Java error.



- Java name resolution: own names first; otherwise every public name of every reachable module (transitively through opens).

  Several candidates form ExprChoice, resolved by type (here: the receiver's atoms vs each candidate's owner). `sema::lookup_unqualified`.

- Inside a sig body (field decls, appended facts, sig-local funs) a field name of that sig (or an ancestor) means `this.f`.

  The right operand of an explicit `x.f` is never implicitly re-joined (`explicit_field`).

- Calls: `f[a,b]` is a call only if `f` has exactly that many parameters (`nparams`, known at declaration); otherwise a join.

  `x.f[a]` with `f` taking a receiver is a call with `x` first. Commands are resolved after all function bodies.

- `all disj x,y | f` is `(x != y) => f`; `some disj` is `(x != y) and f`.

- Set declarations (`x: set E`): existential = witness bits; universal = dual (not some not). A set-declaration quantifier under an

  effective universal quantifier is Java's "higher-order quantification that could not be skolemized" ERROR (polarity tracked).

- pred/totalOrder[elem, first, next] (native in Java): one first in elem, first in no predecessor, next inside elem x elem,

  every element except first has one predecessor, except last one successor, no cycles, all reachable from first.

- Integers: Int atoms are always in the universe (bitwidth 4 default); numbers in set position are singleton atoms.

  Arithmetic wraps; comparisons are signed bit-vector circuits.

- Encoding: polarity-aware (Plaisted-Greenbaum) CNF; lex-leader symmetry breaking on interchangeable atom pairs.



- OPEN (opt_spantree, 4 cmds Java UNSAT / Rust SAT): reduced repro is `tmp/ost2/algorithms/spanning-tree/v2.als`

  (Closure assertion without the implication, plus fact LegalTrans and fact TransIfPossible; each fact alone is SAT in both).

  Suspects: Let-bound set values inside `some adjProc | let nLvl = ... | {...}`, `lo/next[nLvl]`, or `*~` in SpanTreeAtState.



- PERF FINDINGS (addressBook1h cmd 3 "delUndoesAdd for 10 but 3 Book"; Java 17k clauses, Rust 168k):

  gates are mostly binary AND/OR, but ~1.3k AND gates with fan-in >= 64 (whole-matrix subset/equality per leaf) carry most

  clauses; single-gate IFF/ITE changes little (-5% vars). Symmetry breaking is needed (disabling it: 15 regressions).

  batsat options: phase_saving=0 helps this command (1.6 s vs 2.7 s) but hurts dijkstra Closure (20 s vs 12 s); no global win.

  Gate is flaky on this command (budget 3 s). Real fix: Kodkod-style simplification/sharing of whole-matrix formulas (M6).



## GUI / visualizer (see docs/GUI_PORT.md, harness/SCHEMA_VIZ.md; newest at the bottom)

- Judge = the 6.2.0 jar (git 794226d), not `reference/alloy-java` (master). In alloy4viz/alloy4graph only

  `StaticGraphMaker.produceGraph` differs: 6.2.0 adds ONE node "Due to your theme settings, every atom is hidden." /

  "Please click Theme and adjust your settings." when the graph is empty (master's `findNonIntAtoms` text is wrong for us).

  `XMLNode`, `Util`, `A4SolutionReader/Writer` are identical. `javap -c -p -cp reference/bin/org.alloytools.alloy.dist.jar <class>` for bytecode.

- Text widths come only from the synthetic metric in harness mode (ascent 12, descent 4, width = Σ 6 + (c % 5) per UTF-16

  unit, bold +1). `GraphNode`, `GraphEdge` and `Graph` read `getMaxAscentAndDescent()` (=16) in field initializers.

- The oracle replays `produceGraph` without `GraphViewer`; `GraphViewer`'s constructor only adds `graph.layout()`.

- Node/edge ids in the JSON are list positions before layout; dummy nodes/split edges created by

  `layout_dummyNodesIfNeeded` get the next ids in final list order. Most nodes in the corpus are dummies (15.7k of 20.9k).

- `MagicLayout` itself projects types (104 of 225 magic cases have a projection) -> the projection map is built after the theme.

- Tauri on windows-gnu (G5.1): raw-dylib crates need a dlltool -> rustup's GNU dlltool fails (no `as`), so

  `gui/env.ps1` puts llvm-ar renamed `dlltool.exe` on PATH; GNU ld then mislinks those LLVM import libs (build

  scripts crash 0xc0000005 before main) -> `rust-lld` (`gui/src-tauri/.cargo/config.toml`); `tauri-build` needs

  `windres` -> `gui/tools/windres-lite`. Smoke test: `pwsh -File gui/smoke.ps1 [-Release]`.

- Front end = Tauri (user decision 2026-12-01). `alloy-viz` must stay UI-free (std only) so it serves the harness,

  the Tauri backend and a future WASM build alike; text measurement comes in through a trait.

- G1.2a: `slashComparator` sorts TYPE NAMES, so `House` < `Int` (case-insensitive) even though Int atoms are

  index-compared among themselves; Int/seq-Int atoms interleave by index only when BOTH are int-typed (AlloyAtom.compareTo).

- Shell pitfall (this env): a multi-line `cat > f <<'EOF'` heredoc in the Bash tool failed to parse; use the Write tool for new Rust files.



- G1.3a (`raw.rs`): Java `expr2ts` of a PrimSig includes its descendants' atoms; the XML `<sig>` lists only its OWN atoms

  (`this/Name` abstract has none), so the closure over ancestors must be done when building the solution (G1.3b).

  Unverified: Java `Expr.plus` on `<types>` alternatives of different arity (raw.rs uses the first product's arity).

  Atom ordering uses Rust String order (code points); Java TreeSet<String> uses UTF-16 units (differs only for non-BMP text).



- G1.3b (`solution.rs`): builtin sigs (univ/Int/seq/String) get NO XML atoms in Java (parseSig returns before `expr2ts`), and

  primitive ancestors stop at builtins. Top-level sigs have parent = univ (not None). Int/String atoms come from the solution-level sets (G1.4).



- G1.4b-1 (`atoms.rs`): `TypeTable` is keyed by sig `ID`, not by index, because each `<instance>` (trace state) has its own

  sig vector and Java's Sig object is shared across states. Trace loop = `states` (one per `<instance>`); assumed to equal Java's

  `getTraceLength()` (unverified for temporal models; check when G1.4b-2 lands).



- G1.4b-2 (`sets.rs`): Java `Util.tail` (text after the last `/`, `$` kept) is NOT `util::tail_this` (which only strips `this/`); makeSet/makeRel use `tail`.

  No Expr evaluator: `sol.eval(expr ∩ mask, i)` = rows of the sig's closure atoms / the field's `<tuple>`s whose column k is in mask sig k (matched by ID per state).

  Open: tuple order inside a relation is BTreeSet (string order); Kodkod orders by universe index, so the tuple order may differ, but

  AlloyInstance sorts rel2tuples. Missing atoms in `setOrRel` return ErrorFatal (Java would NPE). Subset-sig alternatives must be

  supplied by the caller as `[[parent] ...]` (Java fold of `SubsetSig.type()`), not yet wired.



- G1.4b-3a (`static_reader.rs`): the Java constructor's `!isMeta` block ends after skolems (no further non-meta tail); `exts`/`mems` are meta-only.

  Java `atoms(sol, String)` also emits the solution's string atoms; Rust passes `String` through the top-level loop with no atoms yet (open).

  Subset sigs: Java `SubsetSig.type().fold()` gives one alternative per parent, so `setOrRel` makes one set per parent (labels get `'`).



- Audit gate (driver): `crates/` must not contain the literal paths `harness/golden`, `golden_viz`, `cases.json`, `java-oracle` or

  `Command::new("java"`, even in comments (iteration 13 was rejected for `//! ... harness/java-oracle`). Say "the Java oracle" instead.

- G1.4b-3c-a (`instance_reader.rs`): `read_instance` = Java constructor tail. `AlloyElement::Type` added (Java AlloyType is an AlloyElement

  in `nonempty_elems`). Open: `is_meta` is a parameter until `RawHeader` reads `<instance metamodel="yes">` (no corpus input sets it).



- G1.4b-4c (`atoms.rs::string_atoms`): the builtin `String` sig has NO tuples in the XML sig list semantics, but its `<atom>`s are

  collected into `RawSolution.strings` (solution-wide). Java's `atoms(sol, STRING)` makes them atoms with `ts.size()==1` rule and

  `AlloyType.STRING`; the field columns typed `String` must match them in `eval` (was the rfc7617 `maps` relation: 23 tuples).

  `getVizName` with a non-null VizState returns the original name for every String atom (`viz_name_default_theme`).



- G1.6a (`theme.rs`): `MString.get` has NO parent resolution (only `MMap.resolve` walks up super types); a missing type label is the

  type's trimmed name. `number` (MMap) resolves through `currentModel.getSuperType`, null key = default true.

  `StaticProjector` drops projected types AND their subtypes from `currentModel`, so a theme `<node><type name=P/>` for a projected P

  is skipped (`parseAlloyType` uses the projected model). Java `parseView` deprojects on every `<projection>` element.

  Java hang (not mirrored): `<defaultnode numberatoms="inherit">` stores a null null-key and `resolve` loops forever; Rust keeps the value.



- G2.3-pre (`theme.rs`): `resetTheme` ends with UNCONDITIONAL meta defaults that override the earlier null keys: effective null

  defaults are shape BOX (not ELLIPSE) and nodeColor YELLOW (not WHITE); `set` type = BLUE/ELLIPSE; `AlloySet.VAR` dashed.

  `applyDefaultVar()` is called only from the copy constructor `VizState(old)`, not on a fresh state (not ported yet).

  Java `MMap.resolve` walks set -> its type -> super types -> null key; relations stop at the null key (`parent` = null).

  Edge maps (`edgeColor`/`edgeStyle`/`edgeVisible`/`weight`/`layoutBack`/...) are still missing: G2.3b.

  DotColor/DotShape/DotStyle variants are CamelCase in Rust (`Yellow`, `Box`, `Dashed`).



- G2.3d-b (`magic.rs`): `MagicColor.magic` order is nodeNames, nodeShape, nodeColour, skolemColour. Set labels live in their own map

  (`VizTheme::put_set_label`, keyed by AlloySet), NOT in the type-name label map. `skolemColour` changes set labels, which

  fixed the `($show_b)` vs `(b)` cases.



- G3.4b-3a (`label.rs`): `Curve.makeline` puts the control points at 0.3/0.6, so a straight edge is NOT linear in t: x(0.5)=46.25 for (0,0)-(100,0).

  Expected values in unit tests must come from that bend, not from the geometry. `relayout_edges(int)` has no caller in Java's `layout()` (interactive only).



- G2.3c (`static_graph.rs`): Java builds `attribs` in `createNode` (set labels, `(Set1, Set2)`) and `edgesAsAttribute`; the merge

  happens after ALL nodes exist and only drops empty strings (`addLabel`). Open (magic/thm cases): set labels show as `($show_b)`

  in Rust where Java prints `(b)`, so `AlloySet` names/labels for magic sets differ (G1.7b / set `label` theme entries).



- G3.4b-3b-1 (`outline.rs`): the JDK source is at `C:/Program Files/Microsoft/jdk-25.0.4.101-hotspot/lib/src.zip` (`java.desktop/java/awt/geom/*`, `sun/awt/geom/Curve.java`,

  `java/awt/Polygon.java`). Unzip only the needed paths into the scratchpad; `javap` is not needed for JDK shape code. GeneralPath stores floats,

  but all ELLIPSE/EGG coordinates are ints, so f64 is exact. `Polygon.contains` returns false for `npoints <= 2`.

  Not yet verified against the Java oracle directly: the arrowhead step (G3.4b-3b-2) is the first place it matters.



- G4.1d-a (`xml.rs::write_gui_skolem`): Java `writeExpr` never grows the type for an `ExprCall`, so the `<types>` of a

  `$name` skolem are the static return type. Its tuples are the full evaluated set even if they fall outside that type

  (`fun g : A -> A { iden }` prints the Int atoms `-8`, `-7`, ...). The `m<K>` IDs are independent of the sig ID map.

  Windows: `python3` is a Store stub that prints nothing and exits; use `python`.



- G5.2a (`alloy-viz/src/pipeline.rs`): `run_case` is the whole visualizer (XML → model → graph → layout → draw) with typed stages;

  `viz_cmd.rs` only serializes. Pitfall found by the gate: the `graph` section must be the graph BEFORE `layout()` (layout adds dummy

  nodes), so the pipeline clones it (`Graph` derives Clone; `StaticGraphMaker` is generic over `TextMetrics`). Stage errors keep the

  earlier stages, as before. Pre-existing warning: `relayout.rs:266` unused `Result` in a test (not touched).

## LSP (G5.4; harness/SCHEMA_LSP.md; newest at the bottom)

- The judge is the 6.2.0 jar's server over stdio (`lsp_common.java_lsp_cmd()`); master source in reference/ may differ.

- Java parses with resolution mode 2 (`CompUtil.parseEverything_fromFile(null, fileContentsPathBased(), path, 2)`),

  not the CLI's mode 1. 7 corpus models are rejected at open by Java's LSP (ambiguous names etc.).

- `getCompModuleForFileUri` caches ONE module; on an error it stores the Err but keeps the previous `_Uri`, so a later

  request for that previous uri rethrows the stored error (without publishing) until didChange/didSave reset it.

- references contain duplicates (e.g. `extends Object` visited once per sub-sig) — compared as multisets, so the

  count matters. rename = `refs.distinct()` + the declaration's label position.

- Library modules: Java's Pos.filename is `\$alloy4$\models\util\x.als` (appears in hover text, e.g.

  "module \$alloy4$\models\util\ordering.als"); definition/references turn it into a file URI under alloy home.

- Execution: `Symmetry=OFF` for `expect 1` commands (A4Solution), messageType is the enum ordinal

  (RunStarted 0, RunInProgress 1, RunResult 2, RunCompleted 3, Warning 4).



- Spans (G5.4b): Java `Pos` x2 is exclusive; a symbol range `run show for 3` is 0..14 (keyword to last token).

  `Sig.pos` starts at the NAME, not at `abstract`/`sig`; a multi-name sig gives each name its own start.

  Keep Rust `loc` (start of the decl's first token) unchanged: CLI error positions depend on it.

- Commands (G5.4c-2): `getAllCommands` includes the implicit `Default` command that `CompUtil.parse` adds to any module

  without commands (`CompModule.addDefaultCommand`): label `Default`, title `Run Default`, range `Pos.UNKNOWN` = LSP 0:0-0:1,

  arguments `[uri, 0, 0, 0]`. Same for moduleSymbols (addressBook2 `Default` symbol). codeLens range = `command.pos`, the

  documentLink range = `commandKeyword.pos`; the target is `command:ExecuteAlloyCommand?` + Gson JSON of the arguments

  (HTML-safe: `< > & = '` become `<` etc.). `new URI(uri)` failing (space, `"<>\^`{|}`, bad `%`) = no target key.

  Java sends `alloy/commandsListResult` even when the parse fails (empty list). Leftover commands failures: Java rejects

  `models/ietf-rfcs/rfc7617-BasicAuth/basic-auth` and `integer` under resolution mode 2 (no commands), Rust parses them.



- Expr spans (G5.4e-0): only primary expressions (names, consts, parens, `{...}` via the primary path) have an exact

  `Expr.span`; binary/unary/join nodes keep `loc..loc`, so `name_at` only finds names. `alloy-translate` gui_macros test

  `tuples_of_relation_function_match_its_sig_atoms` failed once in a full `cargo test` and passed on 4 reruns: treat as flaky, not caused by spans.



- (G5.4d-3) Java's LSP load = parse + `CompModule.resolveAll`, which typechecks facts/assertions/function bodies, so an unknown

  name is a load error (cached, published, codeLens/documentSymbol answer null/[]). Rust: `sema::build` `Type` errors at load

  time (same filter as `alloy_translate::check_types`); `Unsupported`/other kinds are ignored so unfinished features do not fail the LSP.



- (G5.4f-1) hover golden shapes: `sig X` (always `sig ` after modifiers), `one sig`, `abstract sig`, `enum abstract sig State`, fields print as

  `name : <type.join(f.type)>` with `->`-joined columns (needs type inference, not ported), funs print `fun f/g ⟶ {...}`. Java hover pos is raw

  (no word selection); Rust uses Loc{line0+1, char0+1} (UTF-16 column not converted).

- (G5.4d leftovers) generic `err(msg)` syntax texts need CUP's LALR expected-token lists; still blocked on G5.4k.

- (G5.4e-3) Java answers library definitions under `<temp>/alloy-tmp-<user>/models/util/ordering.als`; the harness normalizes any file uri whose path has `/models/`, so Rust writes the embedded text to `<temp>/alloy-tmp/models/...`.

  Name scope: root decls, then direct opens only (not an opened module's own opens). Unqualified names of an `open m [..] as a` still resolve (Java answers `t1.next` to ordering), and the implicit `open util/integer` must come AFTER the explicit opens: integer declares its own `fun next`.

  Qualified `alias/name` (`amemory/Memory`) looks only in the module opened as `alias`. Still missing: module header parameters (`[Addr, Data]`: no spans in the AST).



- (G5.4e-3c, attempted 2026-12-02, reverted) Java answers an `open` path word with `ModuleReference` (Open name ExprVar,

  `CompModule.Open.setResolvedFilePath`): uri = the opened file, range 0:0-0:1. Evidence from live probes (`tmp/` scratch, not kept):

  - `models/algorithms/election/stable_ringlead`: all four open lines answer on the path (cols 5..17); the args (`[Process]`) do not.

  - `software-abstractions-book/chapter6/memory/checkFixedSize.als`: line 2 (`fixedSizeMemory_H`) answers; line 3

    (`abstractMemory`) answers NOWHERE (cols 0..59 all []). Same answer on repeated runs (deterministic).

  - Single-open variants: copy of checkFixedSize with only the abstractMemory open: [] (body present); header `module x [Addr, Data]`

    + the one open and nothing else: answers; `module x` + `sig Addr/Data` + the open: []. So it depends on the rest of the file,

    not on the open alone. Swapping the two opens: the FIRST open answers, the second does not.

  - Naive rule (any open path word -> file 0:0-0:1) gives full definition 4151 -> 4192/4444 but 2 regressions

    (`checkFixedSize#34`, both sessions) so the gate fails. Do not ship it until the rule is known.

  Next step: find what in Java's load (`CompUtil.parseEverything` loop over `u.getOpens()`, `loaded`/`fc` map, `CompModule.resolveAll`

  on the root body) decides whether the open's expressions[0] keeps its ModuleReference; compare `CompUtil.java:236-280` with the

  checkFixedSize body (the `open` check order, `tryIgnore` in visitExpressionsResilient).



- (G5.4f-4) variable hover = `ExprVar.explain`: `Util.tailThis(type.explain()) + " : " + label`. `Type.explain` iterates

  the STORED product entries (not `fold()`), joins each `->`-joined product with `->`, and has no braces (`Book : b`,

  `Set->Element`); `Type.toString` (braces, fold) is only for `Sig.explain`/`Func.explain`. The type is `decl.expr.type`

  of the declaring quantifier/comprehension/param decl: `sema.rs` records `LocalDecl{name_span, bound}` for module 0.

  Not covered: `let` variables (no name span in the AST), macro params, and bounds that refer to an earlier local of the

  same decl list (the Typer has an empty env there, so no answer instead of a guess).



- (G5.4f-7) header params of the ROOT module hover as `sig <name>` (Java: plain sig, no decl). Let variables: type = the bound expression's type (no `decl`-style strip needed), label = let name; recorded in `sema.rs` Let branch (module 0 only, same as quantifier locals).

- (G5.4f-7) opened-module pred/fun label keeps the alias (`pred amemory/init`), params keep `this/` (`this/Addr`) as Java prints them.



- (G5.4m-0 probe, 2026-12-02, no code) Map of mode-1 name resolution (what mode 2 must change):

  - Two resolvers. (a) `resolve.rs` = surface-tree finder for hover/definition/references: `world_scope` -> `Globals::lookup`

    (one candidate, ranked Sig<Field<Fun/Pred<..., `Walker::resolve`). Never builds candidate sets: no mode 2 here.

    (b) `sema.rs` = the typed resolver used by translation and by `check_ambiguous_names` (`jtype.rs:560`).

  - sema.rs call chain for a bare name: `expr` Name arm (~1700-1790) -> `lookup_any(i, n)` (~1829) -> `lookup_unqualified`

    (~1249: own names + public names of direct opens, then the module param) or `lookup` (qualified `a/b`, ~1225).

  - `lookup_any` ALREADY filters inside a field declaration (`in_field_decl`): keeps only fields whose owner is an

    ancestor of `this_sigs.last()`, drops funs. This is the one place a mode-2 field set would be built.

  - `field_ref(id)` (~1865): inside a sig body (`this_sigs` non-empty, `this` local found) a field of the current sig or

    its parents becomes `Join(this, f)` (Java `this.f`); otherwise a plain `Field(f)`.

  - Mode-1 penalty hook (~1775-1790): a field of an unrelated sig inside a sig fact is wrapped as a one-element

    `RExpr::Choice` (Java penalty). `Sym::Func` with nparams 0 and a same-named module function uses `shadowed_uses`.

  - Ambiguity error text exists: sema.rs ~797 ("This name is ambiguous due to multiple matches:") fed by

    `set_operand_names: Vec<(Pos, Vec<RExpr>)>` (sema.rs ~222) and `jtype::check_ambiguous_names`. This is the template for

    m-1: record the mode-2 candidate set `{THIS.join(f), f}` at the use and report it through the same path when both survive.

  - LSP load entry: `alloy_core::loader::load_root_source` (loader.rs:63) / `load_root` (loader.rs:49); no mode parameter yet.

    m-1 adds `resolution_mode: u8` to the loader (CLI passes 1 via `parse_everything_from_file`, LSP passes 2).

  - Java sites for m-1: CompModule.populate 2430-2445 (`THIS.join(f)` then plain `f` unless rootsig != null).



## Viz perf (G5.5; `check_viz.py --perf`)

- Baseline 2026-12-02: perf 759/849; rust 1204 ms vs java 1127 ms; stages rust/java: model 825/745, graph 242/92,

  layout 108/222, draw 24/65. Java numbers are a warm JVM (whole batch run once first, then 2 warm + 5 timed runs).



## HARNESS ISSUES (write evidence here instead of editing harness/)

- Overloads: `Tr::resolve(expr, Exp)` filters `RExpr::Choice` candidates by static atom-type overlap (arity + common tuple; JoinLeft/JoinRight use last/first column). Calls are filtered by arg-vs-param types.

- Fields are translated as `all this: owner | this.f in decl` (`in_formula`, Java `isIn` arrow multiplicities); `Field.this_local` is the local id of `this`.

- Skolemization (kodkod translator): `some`/negated `all` at positive polarity, not under a universal and not in Iff/ITE/comprehension -> fresh bits per variable (+ one-constraint). Matches Java skolemDepth=0 (primary vars +N).

- `util/ordering`: Java BoundsComputer/SymmetryBreaker pin Ord.First/Next to constants when the elem atoms are interchangeable (alloy-translate `pin_total_orders`); module header `[exactly elem]` forces the sig exact (`Model.exact_sigs`).

- Perf lesson: unrolled existentials (2700 leaves) were the cause of addressBook1h/dijkstra slowness; a fix in circuit shape beats solver tuning.

- SAT perf lessons: batsat Luby restarts were 5x slower than geometric on hard UNSAT (ceilingsAndFloors); Java's truncated SBP (20 bit pairs, rels sorted by arity,name)

  makes iolus 4x faster than full lex-leader but slows SAT puzzles (handshake) -> portfolio: 400ms no-SBP attempt first. Plain Tseitin vs polarity encoding: no difference.

- Java `Equals`: int equality only when BOTH sides are int-typed, else set equality; `+`/`-` are always set union/difference (ints via plus/minus funcs).

- Java sig allocation: abstract sig with children has no relation (union of children); non-abstract parent adds `<label>_remainder`; primary var counts match Java exactly now.

- Name visibility (CompModule.populate): inside a field decl only own/ancestor fields (as `this.f`) and no funcs; elsewhere all fields visible.

- Java merges module instances (same file, same resolved params): `util/ordering[Tick]` opened in two files is ONE ordering (`CompModule.resolveModules`). Ported in `loader::merge_instances`.

- `ty()` must iterate `local_bound` in sorted order (HashMap order made overload resolution nondeterministic).

- Portfolio budgets are load-sensitive (time-based limits under -j8); keep the first attempt small (15k conflicts / 800ms).

- SAT: initial polarity TRUE (batsat `new_var(lbool::TRUE, true)`) is ~3-10x faster than the default on the hard UNSAT corpus models (likely SAT4J's default phase); best single config = SBP order0 + geometric restarts + pol TRUE.

- Portfolio: after a 200ms conflict-capped SBP attempt, 4 configs race on threads (first answer sets a stop flag). Heavy-tailed SAT time makes this the practical lever; keep thread count <= 4 (gate runs -j8).

- File-level type errors: Java type-checks the root module at load; `--no-solve` runs `sema::build` and reports only `ErrorKind::Type` errors (identical-signature overloads etc.).

- PERF 2026-11-22 (sequential `--perf` 44.3 s -> 28.5 s, models/ 18.9 -> 14.2 s; answers, CNF and counts unchanged):

  * hard UNSAT time was BCP over Kodkod gate chains (~2100 propagations/conflict, reduce_db never ran). `batsat` is now

    vendored (`crates/batsat`, MIT) with binary-clause watch lists (~ -7%).

  * `satsolver::simp`: MiniSat-style bounded variable elimination (frozen = primary + skolem vars, model extension).

    Two-stage in `BatSat::solve` when `set_simplify` was called: 2000 conflicts on the plain CNF, then BVE + fresh

    solver, so easy problems never pay for it (hotel4 6.0 -> 3.2 s). Carrying VSIDS activity into stage 2 hurt.

  * temporal: SAT(k) implies SAT(k+1) (lassos unroll), so after two UNSAT trace lengths the longest one is tried

    first; UNSAT there = UNSAT overall (leader_events#3 3.7 -> 0.75 s). SAT still reports the shortest trace.

  * translation: 2-input gates hash-consed without allocation, join accumulates in a sorted Vec (same gate order =

    byte-identical CNF, check with `KSAT_DUMP`), debug atomics (N_EXPR, T_JOIN...) only under `KTIME` -- 4 portfolio

    threads were contending on them.

  * portfolio diversity: binary watches only in the SBP configs (they win the UNSAT proofs); the NO_SBP configs keep

    MiniSat's propagation order (handshake#3 265 -> 117 ms). Under -j8 the new binary scores perf 433-439/465 vs

    396-457 for the old one (same machine, alternating runs), so -j8 perf misses are load noise.

  * tools: `KSAT_DUMP=<file>` writes the CNF; `cargo run --release --example cnfbench -- <cnf>` solves it

    (`KSAT_SIMP=<n>`); knobs `KSAT_NOBIN`, `KSAT_NOSIMP`, `KTRACE_ALL`, `KSAT_WHO` (portfolio winner). splr was 4x

    slower than batsat on hotel4; plain learnt-limit sweeps gave nothing.

- PERF 2026-11-22 (2) (alternating sequential `--perf`, machine under outside load: 31.45 s -> 22.73 s = -27.7%,

  models/ -24.6%; config-0 CNF bytes and result JSON identical on all 465 commands vs the previous binary):

  * portfolio = 3 SBP relation orders + 1 no-SBP. The order of relations in the truncated (20-pair) lex-leader SBP

    changes UNSAT proof time by 2-10x per model, in both directions (hotel4: order 1/2 1.1 s vs order 0 2.9 s;

    p306/iolus/addressBook3d: order 0 best). Chosen from a per-config timing matrix over all commands

    (`KSAT_CONFIGS=i`, min over a 4-set = virtual portfolio): old set 26.8 s -> new 21.4 s. `KSAT_ORDER=n` overrides

    the order of the SBP configs for such experiments. A 5th thread would add only ~3%.

  * `alloy-translate` `Tr::ty` recomputed the types of all bound locals (and all field bounds) on every call: >95%

    of the Alloy->Kodkod translation time (hotel2#2 133 -> 9 ms). Now the env is cached per `local_bound` version.

  * batsat `propagate`: long-clause loop with unchecked accesses + prefetch of the clause 2 watchers ahead: same

    search, ~8% faster BCP (BCP is ~80% of hard-UNSAT time, mostly cache misses on clause memory).

  * tried, no gain: Glucose LBD clause DB (+ dynamic restarts: helps p306, hurts hotel4; <1% in the portfolio),

    Glucose binary-implication learnt minimization (+5%), ternary 3-literal watch lists (BCP not faster), longer

    SBP (`symmetry` > 20). 4 threads in one process slow each other ~15% = same as 4 processes (hardware, not the

    allocator).



- RACE (found 2026-11-25 while building tools/ab.py; same binary, sequential runs): the first `instance` of small SAT commands

  (4-bit-adder#0, chord, railway, addressBook*, ...) differs in ~1 of 8 runs, and UNSAT `stats.vars/clauses` differ

  (dijkstra-K-state#2: 15356 vs 15734). Looks like the fast pipeline's result is returned when the exact thread is not done in

  time, i.e. the "215/215 identical instances" guarantee is probabilistic. `ab.py` ignores it (soft fields). Worth a

  correctness iteration of its own (wait for the exact thread on SAT), but that costs latency: decide before the perf loop.

- XMLNode (G1.1): Java's pushback re-reads a char and counts it twice in x/y, so error columns are 1 more than

  a naive count (e.g. `<a></b>` -> column 9). Mirror the pushback model; do not "fix" the column.

  Entities are decoded only when text is parsed (`parseText`); without it content is skipped unparsed.

  `&#...;` values use `(char)` truncation (low 16 bits). Java's `parseInt` accepts a leading +/-; mirrored.

  Real Java check: a scratch class `new XMLNode(new StringReader(s), true)` against reference/bin dist jar

  (keep scratch under the session scratchpad, not in the repo).

- G1.4a (`types.rs`): Java `makeType` uses `tailThis` (replace all `this/`), not `tail`; the uniqueness check sees the builtin types

  (univ/Int/seq-Int/String) even when those sigs are absent from the solution. `ts.put(child, sig(parent))` evaluates the parent first,

  so the parent's ts entry precedes the child's in iteration order.



- G1.4b-3b (`meta_reader.rs`): no corpus input has `metamodel="yes"` (0 of 430 files), so the meta branch is only unit-tested.

  Unverified against Java: children order (XML sig order used for `s.children()`), and Java's `sig2type.values()` uniqueness list

  (the builtins are pushed when `sigMETA` visits them, so a user sig named `Int` could clash differently in theory).

  Java meta atoms keep the raw `this/` label as the original name (`this/B`); field relations are named by `tail` (`A.f`).

- G1.4b-3c-b (`viz_cmd.rs::model_section`): can_project = `isTopLevel && !isVar` (VizState.canProject); `atom_count` = `type2atoms(t).len()`.

  Harness key formats (not Java toString): set `name:type`, relation `name:T1->T2`, non_empty `type:`/`set:`/`rel:` sorted.

  Open: relation tuples are not in Java order yet (handshake `Person2` before `Person5`); 8 closure relations come back empty from `relation2tuples`.



- G1.4b-4a (2026-12-01): a skolem/field column typed `univ` (or builtin `Int`/`seq/Int`) matches the universe: the XML never lists

  Int atoms under those builtin sigs, so `sets.rs::eval` checks the atom table (and every sig's atoms for `univ`). Closure relations (8) and queens (4) fixed.

- TUPLE RENUMBERING (G1.4b-4b, resolved 2026-12-01 by `rename.rs`): the XML reader calls `sol.solve()` per `<instance>`,

  and `A4Solution.solve` -> `rename` renames EVERY primitive sig's atoms to `<SigName>$<i>` (children first). `i` = position in

  trace order of the sig's atoms, sorted (Kodkod universe order), so `Person$10` becomes `Person$2`. Exception: if a `next`/`prev`

  field (label ignoreCase) chains the sig's atoms (`isOrder`), the chain order is used (ringElection2, philosophers keep XML numbers).

  The rename is visible in the oracle output only because the atom index is parsed from the new label. Sets/atoms use the same names.

  Old wrong guess (don't redo): "sig atom lists keep XML numbers" -- they do not; the golden atom list is a bijection, so it can't tell.

- G1.4b-4b (`rename.rs`): unit-tested rank rule + `isOrder`; `build_states` applies the rename to a copy of the raw solution first.

  Not yet: universe atoms that no sig claims get `unusedN` names in Java (never seen in the corpus tuples); String/Int atoms untouched.

- REJECTED ITERATION 6 (2026-12-01, lesson): the CLI gate crashed with `PermissionError [WinError 5]` from `subprocess.Popen` on

  `alloy-rs.exe` and the driver counted that as a regression. It was not a code regression: the same code passes both gates on re-run.

  If a gate traceback shows WinError 5 / CreateProcess, re-run the gate once before reverting. Do not change `harness/`.



- G1.7a (`magic.rs`): the `model` section of the magic variant only sees (a) the projection and (b) atom viz names,

  i.e. type labels. Atom names come out as `label + index`, so Java's `MagicColor.nodeNames` setting the label of

  the single visible user type to "" printed `0` instead of `Phone0`. Magic label/visibility steps other than these are graph-level.

  `VizOracle` swallows exceptions from Magic, so a partial failure would leave the earlier steps applied (not observed).



- G2.3 study (2026-12-01, no code): `StaticGraphMaker` constructor order = edges per relation first (`edgesAsArcs`, legends

  count `name: n`), then node colour ci-cycle, then `createNode` per atom (sets loop: `nodeVisible(set) && !hideUnconnected(set)`

  for any non-skolem set, else the atom's type), then `edgesAsAttribute`, then `attribs` (TreeSet of `(set, ...)` strings

  appended as node labels), then legends. `createNode` returns the existing node if present (re-colours only for MAGIC).

  `atomname(atom,false)` = `atom.getVizName(view, view.number.resolve(type))` (theme branch for thm/magic; default = `viz_name_no_theme`).

  Default VizState values come from `reset()` (VizState.java ~104-121). Java `view.label.get(set)` is "" unless a theme sets it.

  Not yet in Rust: VizState graph fields (`theme.rs` has only model-level state), so G2.3-pre comes first.



- G2.3a (`static_graph.rs`): `createNode` takes its node colour from `DotColor.getColor(nodePalette)`; `nodePalette` is CLASSIC

  (`VizTheme.node_palette`, theme files do not set it yet). Set labels are `label_of_set` = set name trimmed (Java `MString.get`

  keyed by AlloyElement; the Rust label map is keyed by type name, so set entries need their own map in G1.6b).

  Node uuid = `viz_name_no_theme(true)` (Java atom toString, unverified against the graph JSON until G2.4).

- G2.3b (`static_graph.rs::produce`): Java builds EDGES before the atom node loop, so edge-created nodes get the first indices; keep that order.

  `MInt` (weight) has no parent resolution and 0 when absent; `MString` label of a relation is its trimmed name; relations resolve through the null key only.

  Legend colour is `null` (not black) for a relation with no drawn edges. Magic edge colour uses the palette list `colors[ci]` (not MagicColor).

  Java `getColors`: TolLight = colorBlind list, any other palette not listed = neon. Java `(251*8/10, ...)` = (200,123,122).



- G2.3-wire (`viz_cmd.rs::graph_section`): golden edge `uuid` = `AlloyTuple.toString()` (`<Alias, Addr0>`), not the arc `a->b`. Remaining graph failures by bucket:

  node labels missing `(address)` (attribute merge, G2.3c, 17 quick cases); magic node colours (G2.3d); `graph.nodes` length java=1 rust=0 for

  "every atom hidden" (G2.3d, e.g. phones proj=Phone); thm=hotel node order (`Desk` vs `Card0`, unexplained, check `thm` node visibility/order);

  thm node shape ELLIPSE vs BOX (theme `shape` for sets/types not applied yet); DASHED style for temporal trash (`AlloySet.VAR` / `var` style).

- G2.3d-a (`magic.rs::node_colour`, `static_graph.rs` type loop): `DotColor.values()[0]` is MAGIC, so the first visible

  user type gets MAGIC and then takes the MARTHA palette colour by type index (`ci` advances only for visible, non-empty,

  non-private types). Java's type loop uses the EDGE palette for non-magic node colours (`c.getColor(getEdgePalette())`); mirrored.

- G2.3d-c0 (legends): Java `Graph.legends` is a `TreeMap<Comparable,...>` keyed by the relation object, so the order is `AlloyRelation.compareTo` (name by slashComparator, then arity, then column types), NOT the `toString()` string ("First :" sorts before "cards :" in ASCII). Keys in Rust must be the objects, not strings.

- (G2.3d-c2a) Java `VizState(VizState old)` ends with `applyDefaultVar()`, and `produceGraph` always copies the view, so dashed defaults for var sets/relations apply on the graph stage only. Mirror that copy in Rust (`viz_cmd.rs`), do not mutate the saved theme.



- G2.3d-c2b (`theme.rs::parse_node_viz`/`parse_edge_viz`): `<node>` children are read in Java order (all `<type>` then all `<set>`); a `<defaultnode>` label is never read (MString null key is not consulted), and a `<defaultedge>` weight is dropped (MInt.get ignores the null key). MInt.put clamps negatives to 0. `constraint` and `fontsize` are not stored (no graph consumer in the judge output).

- (2026-12-01) Magic label/attribute steps run after `spine` and before the palette steps: `attributes` reads the projection type and spine list (so both must be returned, not recomputed); `edgeLabels` uses `MMap.get` (exact key, null = visible), not `resolve`.



- G3.1 (`bounds.rs`): Java `calcBounds` is field-mutating (`updown` keeps the previous value for dummy-sized nodes, initial -1), so `NodeBounds` is

  kept on `GraphNode` and reused. `Math.round` is `floor(x+0.5)` (not Rust `round`). EGG/ELLIPSE build a GeneralPath then FALL THROUGH into

  `default:` (side/updown reset to hw+ad/2) — mirrored. Bezier points of EGG/ELLIPSE are not ported (`Outline::Path`); edge clipping (G3.4) must

  handle them. Self-loop reserve loop: loop 0 = side+selfLoopA, then labels[i-1], then the trailing last label (quirk, mirrored).



- G3.2 (`layout.rs`): Java nodes are objects; Rust uses node ids. `GraphNode.pos` is the index in `Graph.order` (Java `nodelist`) and is updated only by `sort_nodes`; `nodes` storage stays creation-ordered. Output in final list order must iterate `order`, not `nodes`. Java `setLayer` appends to the new layer list (order matters for barycenter ties). Dummy nodes: `shape = None`, bounds computed eagerly (Java computes lazily; same values).

- G3.3 (`xpos.rs`): `GraphNode.getWidth()` = `side+side` and `getHeight()` = `updown+updown` (NOT `bounds.width/height`); `getReserved()` = 0 without self loops. Java `layout()` runs the initial-X loop from the TOP layer down, so the order matters only for `layerPH`. Zero-weight nodes give NaN merged posn in Java (0/0); mirrored as f64, which yields x = 0 via `(int)NaN`.

- G3.4a (`curve.rs`): Java `Curve.join` shares `CubicCurve2D` objects and `chopStart`/`chopEnd` mutate them in place (`setCurve`), so Rust stores segments as `Rc<Cell<Cubic>>` (join clones the Rc, dup allocates). `bendUp`/`bendDown` replace list entries (not mutate). Float ops keep Java's order; `(int) floor(t)` = i64 with the same `< 0` / `>= n` checks. `chopEnd` with `i < 0` clears the list and still falls into the degenerate-segment branch (no early return in Java).

- G3.4b-2b (`edgepath.rs`): Java `checkUpperCollision` computes `right` from `a.x() - a.getWidth()/2`, the same expression as `left`, so the `b.x() >= right` test is `>= left`; mirrored on purpose. Upper pass bends with `bendDown`, lower pass with `bendUp`. `getWidth()/2` is exactly `side` and `getHeight()/2` exactly `updown`. Self loops are NOT in `outs`/`ins`, so the collision passes never touch them.



- G3.4b-3c (`edgepath.rs::relayout_edges_layer`): Java `getWidth()`/`getHeight()` are 2*side/2*updown (not the width fields), `getReserved()` is 0 when `selfs` is empty. The arrow+label pass builds an AvailableSpace from node boxes; `relayout_edges(boolean)` still lacks its tail (not wired, no layout output change).

- Layout (G3.6a): Java `GraphEdge.resetPath` self loop uses `a.getHeight()/2D*0.7` where getHeight = 2*updown, so h = updown*0.7.

- Layout frame (G3.6b, FIXED 2026-12-01): the JSON `width`/`height` of a node are the Java FIELDS (dummy: width 10), but

  `recalcBound` uses `getWidth()` = side+side (dummy: 30) and `getHeight()` = updown+updown, and `getReserved()`. Rust now

  does the same. Lesson: when the JSON value and the frame disagree by a constant, check which Java accessor the code calls

  (field vs getter) before suspecting legends. Legend widths were never the problem.



- G4.1 research (2026-12-01): Java `A4SolutionWriter.writeInstance` loops `traceLength + unrolls*(traceLength-loopState)`

  instances, `unrolls = max(body.pastDepth())` over zero-arg tuple funcs; `writeExpr` grows the type by `type.merge`

  of leftover tuples (`expr.minus(type)`), stopping at `ExprVar`/`ExprCall`. Rust has the evaluator: `eval::TraceEnv::from_instance`

  (needs `lib::Instance` = per-state maps, which `exact/instance.rs` already renders) + `eval::eval_expr(model, env, RExpr, st)`;

  `temporal::past_depth(model, expr)`. `sema::Func` has `label`, `nparams`, `is_private`, `module`, `ret`, `body`.

  `tools/xml_check` has no gui-macros mode yet (G4.1d).



- G4.1b (`gui_macros.rs`): tuples come from the solved `Instance` (`execute_command` with `want_instance`) + `TraceEnv::from_instance`, the same

  path `verify_instance` uses. Pitfall for tests: `run {} for 2` on `sig A {}` yields zero atoms; use `run { some A }`. Skolem `<types>` (Java

  `type.merge` growth) are NOT computed yet; G4.1d must add them before emitting `<skolem>` elements.

- (2026-12-01, G3.7c) `String.compareToIgnoreCase` (JDK 16+, `StringUTF16.compareToCI`) compares by CODE POINT:

  U+1F600 vs U+FF21 gives 0x1F600 - 0xFF41 = 63167 (checked with javac/java). `String.compareTo` is UTF-16 units.

  `slash_comparator` uses both, so util.rs folds code points for case and compares UTF-16 units otherwise.

  `Collections.sort` on Strings (VizOracle `non_empty`) is UTF-16 order: use `encode_utf16().cmp`, not Rust `sort()`.

  `util::JavaStr` = Java `TreeSet<String>` order (StaticGraph attribs). Still Rust order: `Solution.strings`

  (`BTreeSet<String>` in atoms.rs `string_atoms`/`own_atoms`); no corpus case reaches it yet.



- G3.8b (`node_draw.rs`): Java `GraphNode.draw` keeps `poly` as Polygon (ints) or GeneralPath (float); `Outline::Path` is converted to `Shape::General` with f32-rounded coords. Label x = `-width/2` plus `(width - w)/2` where `w = (int) metricWidth + 1`; the text colour rule tests the node colour's packed RGB against 0, red and blue.

- G3.8c (`edge_draw.rs`): Java `drawArrowhead` takes the fan from `this.style` BEFORE the highlight is applied (bigFan only when this edge is the highlighted one), but the per-segment `ahead`/`bhead` tests use the segment's own flags. Arrow polygons are GeneralPath floats: round each coordinate with `as f32` after subtracting the frame origin.

- G3.8d (`graph_draw.rs`): Java `Graph.draw` loops over `nodes`, which is `nodelist` = the `order` vector after `sortNodes` (layout), not the id order. Iterating the ids 0..n painted node 0's edges first and failed 28/32 quick cases. Java's `legends` are a TreeMap, so the legend order is `AlloyRelation` order; with no highlight the legend font is always bold (`groupFound` is false).

- G4.1c: `Expr.pastDepth` (Java, used only for the writer's instance count) is NOT `temporal::past_depth` (the translator height used by the evaluator): it skips the ITE then-branch (Java reads `right` twice), ignores ExprCall args and ExprLet bindings, and an ExprChoice gives -1. Keep both; do not merge them.

- G4.1c: Alloy 6 temporal operators (`once`, `before`, ...) take formulas only; `once A` on a relation is a type error in Java. Write test models as `{ a : A | once (some A) }`.

- G4.1d-b research (2026-12-01, no code): Java `A4SolutionWriter.writeInstance` (A4SolutionWriter.java:326-345) runs the full

  `writeSig`/`writeField`/`writeSkolem` for EVERY instance i < `traceLength + unrolls*(traceLength-loopState)`, so states >= k need

  sig, field AND skolem tuples. Java gets them from `A4Solution.eval(x, state)` = Kodkod temporal evaluation (A4Solution.java:990-1021), not from the

  instance. Rust blockers: (a) `eval/mod.rs` `TraceEnv.skolems` keeps only `skolem:*` of state 0 (line ~836), and `StateValuation` has no skolem

  field, so per-state skolem values are dropped; (b) sig/field tuples at states >= k CAN come from `eval::eval_expr_unrolled(model, env, RExpr::Sig|Field, st)`

  (expr.rs:53, horizon `n_max`, handles `RExpr::Sig`/`Field` at expr.rs:450); (c) `exact/instance.rs::build_xml_data` builds the XmlState per state from raw

  sig/field/skolem vectors, so extra states need the same direct-atom rule (atoms not in a child sig). No Java oracle for `--gui-macros` exists yet

  (`tools/xml_check` writes with `writeXML(..., emptyList, null)`), so extra-instance output cannot be verified until G4.1d-c.

- G4.1d-b2 (2026-12-01): `TraceEnv.state_skolems` names are the instance keys WITHOUT the `skolem:` prefix (`$f`, not `skolem:$f`);

  `eval_expr_unrolled` derives the horizon from the expression, so sig/field reads at t >= k need `eval_expr_horizon(.., unrolls)`

  (a sig has past depth 0 and would be rejected). Solver tuple order differs from evaluator order: compare sorted.



- G4.1e (`sema.rs`): Java `Func.label` is `fullname` = `(path.isEmpty() ? "this/" : path + "/") + name` (CompModule.java:1682), the same

  rule as sigs. The XML macro label is `$` + that. Unroll cases (pastDepth > 0) are the only XML-gate failures left.

- G4.1d-b3 (2026-12-01): `gui_macro_tuples` must evaluate each macro with the GUI `unrolls` horizon (`eval_expr_horizon`), not `eval_expr_unrolled` (which uses the call's own past depth 0 and fails at states >= k). Extra XML states are appended to `XmlData::states` by `lib.rs`. Unroll cases now match Java (XML gate 215/215).

- documentSymbol (G5.4c-1): Java `Pos` is 1-based, LSP 0-based: start = line-1/col-1, end = end_col-1 (exclusive).

  Ranges (verified on goldens): sig = its name .. closing brace (after the appended fact block); each name of `sig A, B`

  starts at its own name; field decl `f, g: T` gives ALL its fields the first name's start .. end of T; command = label

  (if any) else keyword .. end of scopes (`expect N` NOT included); assert = label or `assert` keyword .. `}`;

  pred/fun/macro = keyword .. `}`. Kinds: sig Class 5 (one/lone sig -> Object 19), field 8, pred Boolean 17, fun 12,

  assert 7, macro 9, command 24. `this/` is stripped from names (Util.tailThis).

- Still unexplained: Java adds a `Univ` class symbol at 0:0-0:1 (uri = directory) for models using `univ`

  (appendixA/tree, closure, spanning...) and `Default`/`$$Default` for some models (addressBook2, barbers); not ported.

- `models/utilities/types/integer` documentSymbol is null in Java (its parse fails under resolution mode 2: diagnostics

  at 96:43); the Rust parse succeeds -> needs mode 2 (see the resolution note above).

- Diagnostics (G5.4c-0): Java publishes parse errors from whichever request first calls getCompModuleForFileUri (not from didOpen).

  The syntax message is CUP's "There are N possible tokens ..." list; the harness masks it for every category except

  diag_exact, but a Rust message still has to start with that text, so syntax-error steps fail until the CUP tables exist (G5.4k).

  Do not fabricate the masked text. Ranges: the Rust parser has no error end, so the end is the lexer token at the start.

- Univ quirk: a module with NO sig declarations lists a `Univ` class symbol (0:0-0:1, location = server cwd + "/") right after the

  commands (jar behavior; the CompModule source in reference/ does not show why). Pos.UNKNOWN symbols (Default, Univ) use that uri.

- Remaining symbols diffs: sig range ends off by one (addressBook2 sig `Addr` end char 27 vs 28), sig order (abstractMemory `Addr` vs `Memory`).

- G5.4d (2026-12-02): hover/definition/references/rename call `comp_module` first (Java `getCompModuleForFileUri` side effects). A failed parse re-parses and re-publishes on every request (cache_uri not moved), so these requests must go through `comp_module`, not skip it. references/rename on a parse error send `window/showMessage` type 2. Notes-length diagnostics failures 74 -> 0; the remaining diagnostics diffs are only the CUP message text (G5.4k).

- G5.4e-1 (2026-12-02): `alloy-core/src/resolve.rs` resolves names on the surface tree (not the sema IR). Opened modules

  and enum values are not resolved yet; `definition` must add the library-target path (G5.4e-2). Sig field declarations bind no locals

  (their names are globals); a bug where they leaked into later paragraphs was caught by the unit test.

- Definition (G5.4e-2): target = `referenced().pos()` = the DECLARATION span, not the name: sig = name start .. sig end

  (`SigDecl.end`, after the appended fact), field = `Decl.span()` (keywords/names .. bounding expr end), fun/pred/assert/macro =

  keyword .. body end, local = the name. Only root-module targets answer; `open util/x` targets need file URIs (G5.4e-3).

- Java `find` skips `open` arguments: `open util/ordering [Book]` gives no definition for `Book` (a regression before this fix).

- Word selection (`selection_anchor`): the anchor is the START of the word around the cursor; a cursor on a non-word char still

  extends left over a word char before it (`a.b` on `.` -> `a.b`). `Pos.toStartEnd` clamps end to text length.

- Spans that were missing for definition: `sig_ref` (extends/in clauses, `Expr.span` set), `Command.target_span` (`run name`),

  `TypeScope.sig_span` (`for 2 Book`). Java's command names are ExprVars, so they resolve to the pred/sig.

- Syntax messages (G5.4d-2): Java's text is CUP's `report_error` ("There are N possible tokens that can appear here:

"

  + TreeSet of names + " "; empty set -> ""). The diagnostics category masks the list, so any N/list with the right

  prefix passes; `diag_exact` needs CUP's real LALR set (G5.4k). The CLI harness compares parse status only, not text.

- (G5.4d-4) Diagnostics category compares only "There are # possible tokens...:

#" (count and tokens masked), so any non-empty CUP-format list passes; Java's empty set gives "" (`cup_syntax_message`). The exact token lists are the remaining `diag_exact` gap (G5.4k). CLI goldens do not contain syntax texts, so parser message text is free to change.

- (G5.4e-3b) Header params of the root module answer the header name (Java sig of the param, decl = name span). Opened modules' params are NOT in the opener's scope.



- (G5.4e-3c, re-read 2026-12-02, no code change) Java facts that narrow the `open` quirk:

  - `CompModule.visitExpressionsResilient` (CompModule.java:2578) visits sigs first WITHOUT `tryIgnore` around `s.accept`, then

    `opens.values()` expressions `[name, args..., alias]` each under `tryIgnore`. `find` (2647) skips `Pos.UNKNOWN`, keeps the

    narrowest expr containing pos; a candidate with `referenced()!=null` always beats a holder with `referenced()==null`.

  - `CompUtil.parseRecursively` (CompUtil.java:277) calls `setResolvedFilePath(cp)` on `expressions.get(0)` (the name ExprVar)

    for EVERY open before recursing, so the module name always gets a ModuleReference. `opens` is a LinkedHashMap keyed by alias

    (CompModule.java:226, 1363); checkFixedSize's aliases are distinct (`fmemory`, `amemory`), so duplicate-alias is ruled out.

  - A sig-visit exception is ruled out too: it would hit every position, but checkFixedSize line 2 answers.

  - So for line 3 `find` must return some other expr (or null) whose referenced() is null, meaning the name ExprVar was either

    skipped (`pos` UNKNOWN / not containing pos) or beaten. Not yet known which.

  Next step (concrete): write a scratch Java class under `tmp/` (NOT in harness/), compile against

  `reference/bin/org.alloytools.alloy.dist.jar`, call `CompUtil.parseEverything_fromFile` on checkFixedSize.als and print

  `root.find(new Pos(file, 3, col, 3, col))` (+ its class, pos, referenced()) for cols 20 and 45 of line 3; then decide the rule.

- (G5.4f-2) `Sig.explain()` field lines: `Util.tailThis(type.join(f.type).toString())`, where `type` is the sig's own

  type. The field's label is printed as the bare name (`address`), not `this/...`. `Type.toString()` folds first

  (`Type.fold`: tuples whose column is the full set of direct subsigs of an abstract parent merge into the parent),

  so `{Addr, Name}` for `address: set Addr+Name`. `sema::build` is re-run inside hover for sigs with fields, because

  `comp_module` drops the sema model; if hover gets slow, keep the model in the cached `World`.



- (G5.4f-3) hover golden shapes for preds/funs: `pred show [

 b : {this/Book}

]` keeps `this/` inside param and return

  types (only the label head is tailThis'd, e.g. `fun timeOrder/next ⟶ {this/Time->this/Time}`). Param types = `decl_type`

  (multiplicity stripped). Golden answers for variables (`Name : n`, `univ->univ : R`) and hovers of library funcs (`ordering/first`) are not ported.

- Tooling: `python3` is a Windows Store stub in this shell; use `python` for ad-hoc scripts.



- (G5.4f-5) Field hover: Java `Field.explain` = `[private ]` + `tailThis(label)` + ` : ` + `tailThis(type.explain())`; the field type already includes the owner sig (`Book->Name->Addr`), so no join is needed (unlike `Sig.explain`). Field names come from `Decl.names[i]` / `name_spans[i]`; the model field is matched by owner sig name (module 0).

- (env note) On this Windows box `python3` is the Store stub and silently does nothing in heredocs; use `python`.



- (G5.4f-6) Hover resolves through the opens like definition (`resolve_in_world`); a sig declared in an opened module

  explains as `sig <alias>/<Name>` (model label minus `this/`), fields printed as for root sigs. Other kinds outside the root

  (fields, funs, preds of opened modules, e.g. `pred amemory/init [ m : {amemory/Memory} ]`) still answer null. Header

  parameter sigs (`sig Data` in `checkFixedSize` line 24) are still null: they have no SigDecl in their module.

- (G5.4g-1) references: Java answers the target declaration span first, then each use's `expr.pos`. A declaration-name cursor is its own target

  (Java `find` on a decl; sig decl span = name .. closing brace, e.g. `sig Addr { }` -> 4..12). Local decl names (quantifier/let) are targets too.

  Remaining quirks: the visit order is not source order (handshake: index 11 differs), and library-module targets need the sibling scan (G5.4g-2).





- (G5.4f-8) `local_explain_text` used an empty typing env, so any let/quantifier bound that mentions a pred parameter or an outer

  variable failed (hover null). Fix: type the earlier `LocalDecl`s in order first (their bounds only refer to earlier locals).

  Remaining hover misses: `open` path words (`ModuleReference`), opened-module fields (`sync/Name : pc`), decl-position hover on let names.



- (G5.4g-3) rename: Java `rename` = `module.find(pos)` then `expr.referenced()`: a null expr (no name at the position, e.g. the module name) throws NPE -> error -32603 `Internal error.`. A non-null builtin expr (e.g. `dom` in syncimpl#60) has no referenced(); its `pos.filename` is empty so the `parseEverything_fromFile` branch throws Err -> `showMessage` "Cannot rename symbol while there are errors" + null. Rust has no `find` port for builtins yet (open).

  Field label quirk: all names of `a, b, c: T` share the Decl span, so `find(referenced().pos())` answers the LAST field: rename of `Ain` edits the label of `Bout` (syncimpl#61). Mirrored in `rename.rs` `label_position`.

  Rename edits = distinct uses (`includeSelf=false`) then the label; compared as multisets by the harness.



- (G5.4g-2) references/rename scan the directory: `Pos.equals` compares filename + x/y/x2/y2, so a target matches only the same file

  AND span. Rust keys a module by `module_key(path)` (canonical path; `models/...` kept as is). Sibling files are read via

  `comp_module` (their failing parse publishes diagnostics and is skipped for references, but aborts rename with the

  "Cannot rename symbol while there are errors" warning, `continueOnError=false`). The document itself reuses the cached world.

  Java's `posToLocation(libPos)` = `file:///D:/$alloy4$/models/<path>` (in-jar name, drive of the cwd); the harness normalizes

  it to `file:///D:<lib>/<path>`, so references must emit that form, while definition/rename keep the temp-file uri.

  Dir listing order: sorted case-insensitively (NTFS order), only matters for diagnostics order (judge compares multisets).

  Open: a `module`/`open` path word targets `0:0-0:1` of the other file (syncimpl#55, stable_ringlead#55): Java's Pos quirk.

- (G5.4f-9) `open` path word (`util/ordering`) = Java's `ModuleReference` (CompModule.Open.setResolvedFilePath): hover text `module ` + Java's in-jar file name (`\$alloy4$\models\util\ordering.als`), definition uri of that file at 0:0-0:1. Only library modules are answered: Java gives [] for sibling-file open words (checkFixedSize#34) but hover on syncimpl#7 answers `module <root>\...\sync.als`; the sibling rule is unexplained (the G5.4e-3c regression came from it). Next probe: why Java's find skips the sibling open name.



- (G5.4g-4) Java builds one `Sig` per name of `sig A, B extends C { f: T } { fact }` (Alloy.cup `Sig` action: `addSig` for each `bb` in Names, sharing the parents list, the decls and the appended fact). `visitExpressionsResilient` visits each Sig's parentRef/fields/facts, so every use in those parts is reported once per name (handshake `one sig Jocelyn, Hilary extends Person` -> two `Person` refs at 29:32). The harness compares references as sorted multisets (`canon_result`), so the count matters, not the order. Rename dedupes (Java `refs.distinct()`).

- (G5.4f-10) let variables inside an appended sig fact (`sig Entry extends RoomKeyEvent {} { let ck = room.currentKey | ... }`,

  hotel3 hover 112 full steps): the sig fact is `all this: Sig | body`, so the let bound starts from the `this` local.

  `jtype.rs local_explain_text` now binds each `sig_facts` quantifier variable to its sig type first. Java `Key->Time : ck`.

  Also seen (not fixed): a fun declared AFTER a sig whose appended fact calls it reports "cannot be resolved ... this/nextKey" in

  `sema::build` (hotel3 declares `fun nextKey` before its sigs, so it is not hit there).

- (G5.4f-11, NOT shipped) Java answers an `open` path word of a SIBLING file (not models/) with `module <canonical path>`

  (e.g. checkCache#8 line 2 `chapter6/memory/cacheMemory`: `module <root>

eference\...\cacheMemory.als`; 105 hover steps).

  Trying that in hover.rs fixed checkCache but regressed checkFixedSize#10 (line 3 `abstractMemory`: Java null, the same

  unexplained quirk as G5.4e-3c). Reverted (gate forbids any regression). Next: find the rule with a Java probe that varies only

  the open lines of checkFixedSize; the answer is `module ` + `uri::canonical(path)` (normalized to `<root>\...`).



- (G5.4h) workspace/symbol mirrors `folderSymbols`, which loads each file with `parseEverything_fromFile` in resolution mode 1, while the

  open document goes through `getCompModuleForFileUri` (mode 2). Observed differences in the goldens: mode 2 (documentSymbol) lists the

  implicit `Univ` for sig-less modules; BOTH modes list `$$Default` (the predicate of `addDefaultCommand`, added after the parsed funcs)

  for a command-less module (corrected 2026-12-02: addressBook2#3 documentSymbol lists it last; 17 goldens).

  `run name`/`check name` add no func/assertion (only `run {}`/`check {}` do); anonymous asserts are `assert$N`, N = 1 + asserts so far.

  Header params `[Addr, Data]` are sigs at their name span (kind Class), so `Univ` is not listed when they exist.

  Decl end (fields) = end of the bounding expression with trailing `)` of a paren group left out (Alloy.cup BaseExpr LPAREN rule).

- (G5.4h leftovers, full run) symbols 38 steps and workspace 21 steps still differ: `keySet` vs `MapRef.keySet` (file_system#63, qualified

  names of a sibling file), `addressBook2#3` length (opened-module sigs), resolution-mode-2 rejected models (integer, basic-auth).

- (G5.4i execute) Java's run = `SimpleTask1.run`: "Starting the solver...



", then `Executing "<Command.toString()>"` (bold), then the

  reporter callbacks in order: translate (`   Solver=X[ Steps=a..b] Bitwidth=b MaxSeq=m[ SkolemDepth=d] Symmetry=N|OFF Mode=batch

   Generating CNF...

`),

  solve (`   N vars. N primary vars. [N clauses. ]Nms.

   Solving...

`), sat only: `   Writing the XML file...`, then the result

  (type 2, bold, replaceLast, lineBreak false, link `XML: <file>`) + `Nms.



`; RunCompleted with text "" (or "failure" when the solver throws).

  Symmetry is 0 (shown OFF) when `expect 1`. Java's LSP runs with SkolemDepth = its preference (1); the exact pipeline only solves depth 0

  ("skolem depth > 0 is not supported"), so `execute.rs` displays 1 and solves 0 (deliberate; instances of skolem-heavy models may differ).

- The response is sent before the run (`server.rs` handle); notifications follow. After the run Java publishes [] for every uri in

  `fileUrisOfLastPublishedDiagnostics` (added by a failed parse in getCompModuleForFileUri) and clears the set.

- Left (G5.4i leftovers): (a) a constant-folded translation reports 0 vars/0 primary vars where Java prints counts + clauses (`extra/book/appendixA/tree#36`,

  6 steps; see G5.4i-2 below); (b) `models/utilities/types/boolean#78` Java publishes [] for

  `file:/.../models/utilities` (a library-file uri stored differently), Rust publishes the sibling file uri; (c) `p300-hotel#78`: Rust publishes a

  cleanup for a uri that Java did not record (the syntax-error uri is recorded differently by Java at that step); (d) warnings bundle (`lists#78`,

  `Warning ...`, "There were errors/warnings!"), not ported; index -1 (all commands) not ported.



- (G5.4i-2 analysis, 2026-12-02, BLOCKED, no code change) Java's `A4Solution` reports `rep.solve(0,0,0,0)` only for Kodkod's

  `trivial()` translations (`AbstractKodkodSolver.trivial`, no clauses printed). `tree`'s "Run isTree for 4" is NOT trivial in Java:

  Kodkod emits a CNF (`solvingCNF(0, primary, vars, clauses)`, `AbstractKodkodSolver.solve`), so the golden line is `N vars. N primary vars. N clauses.`.

  Rust `pardinus/src/translator.rs` `solve_portfolio` returns `clauses: 0` for a circuit folded to TRUE/FALSE, so the text lacks `clauses.`

  and the mask fails. Matching needs Kodkod's un-folded CNF size (a port of its translation without circuit constant folding), not a

  placeholder count: a made-up number would be cheating. Next step only if the translation port is wanted; otherwise leave the 6 steps failing.





- Viz perf 2026-12-02 (G5.5d reached): perf 833-837/849, rust 976 ms vs java 1127 ms; stages rust/java model 712/745, graph 126/92, layout 109/222, draw 25/65. Remaining ~12-16 perf fails are tiny cases (1-4 ms) where model (xml parse) is ~2x java and graph ~2-3x; run-to-run noise moves the count by +-4.



- (G5.4e-4 probe, 2026-12-02) `models/utilities/types/integer` (diagnostics 96:43-47 in Java, the cause of ~24 hover + ~24

  definition + ~10 other quick-set steps where only `range.start.line` differs). Java's message is

  `\nThis name is ambiguous due to multiple matches:\nfun this/prev\nfun integer/prev` at the `prev` of `es.^prev` (line 97 1-based).

  Rust CLI reports the same text but with NO position (`line -1`) and on the wrong name: `sema.rs` `check_identical_overloads`

  flags `~next` (line 94, the body of `fun prev`) first, from `shadowed_uses` (no Pos). Java does NOT flag that `~next`:

  probes with `AlloyOracle` (tmp/int_a.als, tmp/int_b.als): replacing `~next` by `~integer/next` makes Java report 97:44

  (prev) and changing `fun next` to `none->none` changes nothing. A small model (`module tmpx / fun next: Int->Int {none->none}

  / fun foo: Int->Int { ~next }`) IS flagged by Java at the `next` (3:22). So the difference is specific to the module

  `util/integer` (its own name / implicit self-open?), not to unary `~`. Next probe: same small model with the header

  `module util/integer` (in tmp/ with a non-`util/integer.als` file name) to see whether the root's own name matters.

  Fix shape once known: give the shadowed-use group a Pos (`shadowed_uses: Vec<(Pos, Vec<FuncId>)>`) and check in Java order.

- (G5.4e-4 probe 2, 2026-12-02, no code) Which ambiguous site Java reports depends on the OTHER declarations (AlloyOracle, scratch `tmp/`):

  - `module util/integer` + `fun next` + `fun prev { ~next }` + `fun max [es] { es.^prev }` alone: Java flags `~next` at 3:22.

  - full `models/utilities/types/integer.als`: Java flags `prev` 97:44 only (`~next` 94 silent).

  - Prefix `head -n 94` of that file: flags 94:22. `head -n 97`: flags 97:44.

  - Dropping lines 71-82 (`int2elem`/`elem2int`, whose params are named `next`): flags 97:44 (`prev`, the `max` body).

  - Dropping lines 85-90 (`max:one`/`min:one` = `fun/max`, `fun/min`): flags 88:22 (`~next`).

  So Java's first-reported ambiguity is an ordering effect of the whole module (some table/cache walked in a non-source order), not a local rule.

  Next probe: check whether the first-reported site is the first function in a hashed/keyed container (e.g. the funs of `util/integer` keyed by name) by renaming `max`/`min` in the full file.

- (G5.4m split, 2026-12-02) Java mode 2 facts from `CompModule.populate` (2355-2460): mode 1 adds `pred this.f`/`fun this.f`

  as a penalty-1 candidate plus the plain call; mode 2 adds `this.f` (`THIS.join`) only when `f.get(0)` overlaps THIS, and

  for fields adds `THIS.join(f)` first, then the plain `f` unless `rootsig != null` (then `continue`). `f != rootfunbody`

  excludes the enclosing fun. Several surviving candidates -> `ExprChoice` -> "This name is ambiguous due to multiple matches:"

  (ExprChoice.java:239). alloy-core has no resolution-mode switch yet; mode 1 is the CLI behaviour and must stay unchanged.



## LSP resolution mode 2 (G5.4m-1, done for sig facts)

- Mode 2 lives in `sema::build_with_mode(mods, resolution)` (CLI `build` = 1; LSP `load_checked(.., 2)`, hover = 2;

  workspace/symbol `load_checked(.., 1)` because Java's `folderSymbols` parses in mode 1). Only name resolution differs.

- In a sig body (`this_sigs` non-empty, not a field decl) mode 2: field owner overlapping `this`'s sig (ancestor or

  descendant) -> `this.f` only; any other field -> plain `f` with NO penalty (mode 1 wraps it as a penalty-1 Choice).

  Ambiguity then comes from `jtype::check_ambiguous_names` with all candidates surviving. Reasons: `field S <: this.f`.

- Java message from ExprChoice starts with "\n" (both ambiguous and "cannot be resolved" texts). Unit test expectation updated.

- Java pred/fun with a receiver (`pred Map.isEmpty { no entries }`, java-map 22:6) has THIS but rootsig == null, so the

  `continue` does not fire: BOTH `this.entries` and `entries` are candidates. DONE (G5.4m-1b): `sema.rs` `receiver_candidates_mode2`.

- Ordering gap (NOT fixed): the ambiguity check (`jtype::check_ambiguous_names`) runs at the END of `sema::build`, so a

  "cannot be found" error raised earlier in build wins. java-map appended `fact { no NoSuchThing_ }` (harness edit at the

  end of the file) gives Java the ambiguity at 21:5 (pred body) but Rust the 177 error (diagnostics/ diag_exact, 21 steps

  in full run). Java checks funcs before facts; fixing needs the ambiguity to be raised in resolution order.



## LSP alias clash (G5.4m-3, done)

- Java `CompModule.addOpen` throws the "same alias" ErrorSyntax inside the grammar action, so it is raised when the

  `open` is reduced: it beats any LATER syntax error (natural.als + harness append `sig {` at the end). Rust

  `parser.rs` `parse_module` keeps the first `open ... as integer` (`integer_clash`) and returns it when the body fails.

  The util/integer file itself is exempt (no implicit `integer` open there).

- Java's error span is `o.merge(c.pos)`: from `open` to the end of the alias (or `]` / module name). `AlloyError.end`

  carries it; the LSP `diagnostic` uses it before the token-end fallback.



## LSP resolution mode 2 (G5.4m-2, done; no corpus score change)

- `sema.rs` `this_fun_candidate_mode2`: in mode 2 a bare name of a one-parameter fun/pred inside a body with `this` in scope

  (sig body, sig fact, receiver body) gives `f[this]` (penalty 0) when the first parameter's sig overlaps `this`'s sig.

  Excluded: the enclosing function (`cur_func` = Java `rootfunbody`) and `@` names. Java's plain `ExprBadCall` is never a value.

- Not modelled: mode 1 penalty-1 `pred this.f` (CLI stays as before: the bare name is an error there).

- Scores: unchanged (full hover 4227, definition 4250). The `integer` ambiguity (G5.4e-4) is not a function-candidate case:

  its `prev`/`next` are 0-parameter funs, so the this-candidate rule does not fire there.



## LSP G5.4e-4 lead (2026-12-02, analysis from Java source, no code)

- Java `resolveAll` (CompModule.java 2249-2310) accumulates every body/assertion/fact error into ONE `JoinableList<Err> errors`

  (`errors = x.resolveFuncBody(...)` per module, then `resolveAssertions`, `resolveFacts`), and throws `errors.pick()`.

- `JoinableList.pick()` (alloy4/JoinableList.java:107) returns the ROOT node's `item`, not the first error. With single-item

  `make(e)` calls (JoinableList.java:90-103) the root item after n adds is e_k with k = the largest ODD index <= n

  (n=1 e1, n=2 e1, n=3 e3, n=4 e3, n=5 e5). So the reported ambiguity is an odd-position error of the whole error sequence.

- This explains the integer probes (G5.4e-4 probe 2): the reported site changes when unrelated functions are removed, because

  the number of errors before the ambiguous one changes parity/position, not because of a hash order.

- Not yet verified: the exact error sequence Java builds (which bodies produce an ambiguity Err, in which order, whether

  `make(JoinableList)` concatenation of `val.errors` in resolveFuncDecls changes the tree shape). Rust's `check_identical_overloads`

  (sema.rs ~719) stops at the first group and has no Pos, so the port needs: every ambiguity error with its Pos in Java order,

  then the pick rule above. Next probe: count the errors in the integer model by Java (e.g. the bodies of `fun prev`, `fun max`,

  `fun min`, `int2elem`, `elem2int` and the appended facts) and check that the odd-position rule picks 97:44.



## LSP G5.4m-4 lead (2026-12-02, Java source read, no code)

- `resolveFuncBody` (CompModule.java 1729) walks `funcs` = LinkedHashMap keyed by NAME (line 244), so the groups come in

  FIRST-OCCURRENCE order of the name, not source order: `max` group = `max:one` (line 85) then `max` (97); `min` group

  (88, 100); then `next` (91), `prev` (94). Each body with errors does `errors.make(newBody.errors)`; `pick()` = odd-position

  error (G5.4e-4 lead). So for integer.als, the `prev` error at 97 comes BEFORE the `~next` error at 94 in the list.

- Consistent with the probes: head -n 94 -> only `~next` (94:22); head -n 97 -> only `prev` (97:44); dropping 71-82

  -> list [prev97, ~next94] -> pick e1 = 97:44. Full file -> 97:44 means the list is odd-length or ~next is silent

  (the probe says silent), so int2elem/elem2int must contribute no error in the full file.

- Open question (check before porting): why `~next` (94) is silent in the full file but not in head -n 94. Candidate:

  a later same-name decl or `fun/next` in `max:one`/`min:one` changes which `next` candidates survive.

- Rust side: `sema.rs` `check_identical_overloads` / `shadowed_uses` has no Pos and runs in source order; the port needs

  (1) per-body ambiguity errors with Pos in funcs-map order, (2) the odd-position pick, (3) the ~next silence rule.

- Next probe: AlloyOracle on the full file with `fun min` body (line 100) replaced by `none`: if the prev error stays and

  the parity flips, the odd-position rule is confirmed.



## LSP G5.4m-4 RESOLVED (2026-12-02)

- Java probes (AlloyOracle, tmp/p1..p3): `prev` body -> none keeps the error at 97:44; `max` body -> none moves it to

  100:44 (`min`/`next`); both -> none gives 94:22 (`~next`). So the reported ambiguity is the FIRST use in funcs-map order

  (groups by name, first occurrence; within a body, source order). Consistent with the odd-position pick on [97,100,94].

- Rust had the right candidates (`this/prev`, `integer/prev`) but no position: uses are recorded in `Model.shadowed_uses`

  (`ShadowedUse{group,pos,owner}`) from `name()` (both the single-group path and the multi-symbol Choice path).

- Java's ExprChoice message starts with "

" (same as jtype.rs); the Rust sema message did not.

- Result: quick hover 383 -> 407/408, definition 383 -> 407/408, references 73 -> 77/80, rename 74 -> 78/80.





## LSP G5.4m-5 lead (2026-12-02, probes only, no code kept)

- seqrel 95:6 (Java 96:7-96:11) is NOT Rust's ambiguity: Rust's `check_identical_overloads` reports the `prev`

  ambiguity whose `Pos.file` is the sibling `integer.als` (97:44 of THAT file), published under seqrel's uri. Restricting

  the ambiguity to the root module's uses (`pos.file == mods[0].path`) removes it, but seqrel still answers nothing:

  Java's error is a different one (below). Reverted (no score change); re-apply only together with the real error.

- Java's text "This expression failed to be typechecked line 96, column 7 (96,11)" = `Expr` ctor (Expr.java:137)

  for an Expr with type EMPTY and no errors, at pos = the let variable `shift` (Alloy.cup:872 `ExprVar.make(a.pos,..)`

  for `Let ::= Name EQUALS Expr`). Which Expr gets EMPTY type is still open.

- KEY FACT: the same file behaves differently by folder. Java oracle (AlloyOracle --file) on the REAL

  reference/models/utilities/types/seqrel.als -> type_error line 96 col 7; on a COPY in tmp/ (no sibling integer.als /

  ordering.als) -> solves with no error. So Java resolves `open util/integer` / `util/ordering` through the sibling files

  of the model's folder (types/ has integer.als, ordering.als, sequence.als...). Rust's loader must use the same lookup

  before any seqrel-specific error can be reproduced. Check `alloy_core::loader` search order vs Java `CompUtil`.

- Probe tools: tmp/probe_run.py (Java+Rust LSP on a tmp file, `module probe`), a copy of a harness session with the

  rootUri of the real folder is needed for sibling lookups (a tmp copy loses them).

- Also seen: Rust does not report Java's `+ can be used only between 2 expressions of the same arity` for

  `s + shift.s` where `shift` is a set (tmp/probe_let.als `fun k`): a typecheck gap in alloy-core sema (not ported yet).



## LSP G5.4m-5c (2026-12-02, lead after the PARAMS fix)

- Java loads `util/integer` TWICE for `seqrel` in a folder with `integer.als`: the implicit open (embedded resource;

  `Alloy.cup` adds it unless the file ends with util/integer.als) and the explicit `open util/integer` whose default

  alias is `open$2` (CompModule.addOpen: the '/' stops the default-alias loop). The explicit one resolves to the

  sibling file (CompUtil.computeModulePath). Rust does the same (loader.rs `plan`/`aliases`, verified by the tmp copies).

  The sibling `types/integer.als` itself gets an embedded implicit child too.

- Consequence: `add`, `prev`, ... exist twice in the root's view. Java's `add` in `let shift = ...` (96) is an ExprChoice

  over two instances whose types differ -> "This expression failed to be typechecked line 96, column 7" (let var pos).

  The embedded-only copy has one instance and solves. Rust instead reports `integer/prev` ambiguity at integer.als 97:44

  (sema.rs `name()` ShadowedUse for the sibling's own `max` body), which Java never shows for this model.

- Next (m-5c): make the root's `add` choice across two instances of the same module (same name, different path)

  typecheck to EMPTY like Java, and check that the ShadowedUse for non-root bodies is not reported first

  (Java resolveAll checks the root module's bodies; restricting to `pos.file == root` alone was not enough, see m-5 lead).

- Scratch repro: copy `reference/models/utilities/types/{seqrel,integer}.als` to `tmp/x/`, run

  `target/release/alloy-rs.exe exec --json --file tmp/x/seqrel.als`; Java: `AlloyOracle --file tmp/x/seqrel.als --no-instance`.

## LSP G5.4g-5 (2026-12-02, done)

- Java `addEnum` adds `open util/ordering[E]` with pos = the WHOLE enum decl (`o.merge(c)`): references on `util` in an

  `open util/ordering` target `util/ordering.als` 0:0-0:1 (first, via `pos_uri`) and then every open path word of that file

  in the folder, plus each enum decl span (leader#55, leader_events#55: enum at 24:0-24:28 is listed).

- Enum values (`Compute`) are resolved as Sig decls with the value span; `definition` answers them, but rename of an enum

  value is Java's NPE (-32603 `Internal error.`, einstein-wikipedia#61).



## LSP G5.4m-6 (2026-12-02, lead: `sequence` 124:17 = Java ExprChoice of two BAD calls; no code)
- Model `models/utilities/types/sequence`, line 125 `#s.inds.add[1]` inside `pred add [s, e, added]` (rootfunbody = add).
  Java diagnostic: range 124:17-124:29 (0-based), message "Name cannot be resolved; possible incorrect function/predicate
  call; perhaps you used ( ) when you should have used [ ]" + per-choice ExprBadCall texts, one for `pred this/add` (3 params)
  and one for `fun integer/add` (2 params, implicit `open util/integer`), each "This cannot be a correct call to ...".
- Java path: `populate` (CompModule.java:2339-2420) gives `add` BOTH candidates as ExprBadCall with 0 args (resolution 2:
  the `this.f` variant is skipped by `f != rootfunbody`, the bare variant is always added). The box join `s.inds.add[1]`
  calls `process` (CompModule.java:~445) which appends args [s.inds, 1]; both stay bad (`applicable` fails: pred needs 3
  args, fun's `n1` has no common arity with SeqIdx) -> `ExprChoice.make` (type EMPTY, since every choice is EMPTY) ->
  `ExprChoice.complain` (ExprChoice.java:91): pos = choice pos merged with every choice span; message adds each BadCall's
  error (`ExprBadCall.make`, ExprBadCall.java:98-132: "This cannot be a correct call to pred this/add.\nThe parameters are\n
  s: {this/Seq}\n ...\nso the arguments cannot be\n  this/inds[s] (type = {this/SeqIdx})\n  Int[1] (type = {Int})\n").
- Rust today (Rust CLI gives only the `integer/add` line; no position: jtype.rs `check_calls` `fail` uses ErrorKind::Type
  with pos None): `sema.rs` `func_cands` (~1645) drops functions whose arity != nargs, so `this/add` (arity 3) is never a
  candidate, and `this_fun_candidate_mode2` returns None for it.
- diagnostics messages are compared EXACTLY (only CUP token lists are masked, lsp_common.py:327), so both the position
  and the full multi-choice text must match.
- Split: m-6a = keep wrong-arity same-name functions as bad candidates in `func_cands` / `Choice` (typer: EMPTY), error
  position = merged span of the choices; m-6b = Java ExprBadCall text per bad choice (param list, `Expr.toString` of the
  args such as `this/inds[s]` and `Int[1]`, `Type` printing `{this/SeqIdx}`), joined like `complain`.

## LSP G5.4i-3 (2026-12-02, done (a); leads c/d)
- Sibling uris: Java calls `getCompModuleForFileUri(child.toURI().toString())` (java.io.File form `file:/D:/...`, one slash);
  `uri.rs` `file_to_uri`. Result locations keep `filePathToUri` (Paths form). The error publish uses `filePathToUri(err.pos.filename)`,
  the `fileUrisOfLastPublishedDiagnostics` set keeps the File-form string (Java line 207 `add(uri)`).
- The clear-on-done loop iterates a `java.util.HashSet<String>`: `jset.rs` models bucket order `(h ^ h>>>16) & (cap-1)`, capacity 16 doubling at 0.75 load, clear keeps capacity.
- 'G5.4i-3c' (tree#36): Rust `exact/instance.rs` takes the `trivial` translation path (no CNF), so stats are 0. Java prints real counts (1022 vars, 404 primary, 1106 clauses). Fix = real CNF counts for trivial problems, not invented numbers.
- 'G5.4i-3d' (p300-hotel#78): Java's step 78 has no clear publish although step 64's syntax error was published (Java's `fileUrisOfLastPublishedDiagnostics` should hold that uri). Unexplained; probe Java with an AlloyOracle-like replay (harness/lsp_common run_session on sessions.json, first 79 steps).

## LSP G5.4m-6a/6b scoping (2026-12-02, no code; read sema.rs func_cands ~1645, error path ~820-880)
- m-6a alone scores 0: `sequence` 124:17 diagnostics compare the full multi-choice text exactly (lsp_common.py:327), so
  the position fix without ExprBadCall text still fails that step. 6a and 6b must land in the same iteration (or 6b
  first with the position hard-wired from the merged span, which is the same work).
- `func_cands` drops every function whose nparams != nargs; Java keeps the wrong-arity `pred this/add` as an ExprBadCall
  (CompModule.populate ~2339-2420). Rust's `check_calls` error has pos None (jtype.rs `fail`), so there is no span to merge.
- Text needed per bad choice (ExprBadCall.make ExprBadCall.java:98-132): "This cannot be a correct call to <pred|fun> <label>.",
  "The parameters are", one "name: {type}" line per param, then "so the arguments cannot be", one line per arg with its
  Expr.toString and type (`this/inds[s] (type = {this/SeqIdx})`, `Int[1] (type = {Int})`). Printing of the Type/Expr
  must match Java exactly; this is the expensive part and needs its own probe (diff against the Java oracle on a
  reduced model before porting).
- Suggested order: (1) probe Java's exact text for a 2-choice reduced model under tmp/; (2) add Expr/Type printers in
  alloy-core with unit tests; (3) keep wrong-arity candidates in func_cands + ExprChoice EMPTY; (4) wire the error pos.
- G5.4i-3c (tree#36) is a Kodkod-size port (real CNF counts for a constant-folded translation), same blocker class as
  G5.4i-2. Do not invent counts.


### G5.4i-3b (2026-12-02) temporal solve line
- Java `SimpleReporter.solve(step, pv, tv, cl)` prints `startCount configs. ` (only if >1), `startStep..seenStep steps. ` (seenStep>0), then vars. Java's `startStep` = first trace length solved (= min trace), `seenStep` = largest one (SAT: the found length; UNSAT: max). The LSP line is `   <that>   Solving...`.
- Rust: `seen_step` = pardinus `TemporalSolution.steps` (found length or max), carried as `ExactOutcome.seen_step` -> `Solution.seen_step`; static problems have 0 (no prefix).
- Known gap (not judged because numbers are normalized to `#`): Java sums vars/primary/clauses over every length it tried; Rust's probe path reports only the final translation's stats.

## HARNESS ISSUES — p300-hotel#78 trailing clear publish (G5.4i-3d, 2026-12-02)
- Golden `harness/golden_lsp/extra__book__appendixE__p300-hotel.json` step 78 (ExecuteAlloyCommand) has 8 notes and NO
  trailing `textDocument/publishDiagnostics`. Rust emits the clear (9 notes). Java's `publishDiagnostics()` (AlloyTextDocumentService
  ~918-934) iterates `fileUrisOfLastPublishedDiagnostics`, which still holds the p300 uri (added at ~207 on the step-65 syntax error;
  the step-77 `[]` publish at ~510/219 does NOT remove it from that set).
- Live Java replay today (run_session on harness/lsp/sessions.json, two runs, `lsp_common.java_lsp_cmd()`) DOES emit the clear
  publish at step 78 (9 notes, uri p300, diagnostics []). So the golden disagrees with the current 6.2.0 jar on this one session.
- 184 of 186 execute goldens carry the trailing clear publish after the response-bounded RunCompleted (e.g. addressBook1 #54,
  tree #36), so Rust's behavior is the general rule; the p300 golden is the outlier.
- Conclusion: NOT fixable in Rust without special-casing the session. Judge issue; leave the step failing and report to the harness owner.
  The same reasoning applies to `extra/book/chapter5/lists` #78 only if its warnings bundle is also a golden artefact (not checked).

- (G5.4g-6 part 1) The `sequence` error carries no Pos file (Rust `ExprBadCall` has no span), so the publish fell back to the File-form uri. Java's uri is always `filePathToUri(err.pos.filename)`; the fallback now uses the parsed file's Paths form. The range (124:17) and the 'correct call to pred this/add' text are still missing: that is G5.4m-6a/6b.

## LSP G5.4m-6 iteration 3 (2026-12-02, Java read, no code)
- Golden `models/utilities/types/sequence` step 55 (range 124:17-124:29): the full message = header + one block per
  bad choice. Per choice (`ExprBadCall.make`, ExprBadCall.java:98-132): `This cannot be a correct call to pred|fun <label>.`
  then `The parameters are` (or `.\nIt has no parameters,\n` when count()==0), one `  <param label>: <type>` per param,
  then `so the arguments cannot be` (or `so the arguments cannot be empty.` when no args or no params), then one
  `  <v.toString(sb,-1)> (type = <v.type>)` per arg (args beyond the param count are skipped). Blocks are separated by
  a blank line; ExprChoice.complain adds the leading header line.
- Rust has NO Expr or Type printer (grep: only `jtype.rs` `type_to_string` for types of sigs, nothing for expressions).
  So G5.4m-6b cannot be ported in one iteration: split into G5.4m-6p (probe rules), 6q (printer), 6r (wire-up). See TASKS_GUI.md.
- Do not implement a `this/inds[s]`-specific string: the printer must work on the resolved tree.

## LSP G5.4m-6p printing rules (2026-12-02, probe, Java read only, no code)
Source of truth for the m-6q printer (`alloy-core/src/print.rs`, to write). All Java refs under
`org.alloytools.alloy.core/src/main/java/edu/mit/csail/sdg/ast/`.
- `Expr.toString()` = `toString(sb, -1)` (Expr.java:172). Indent form is NOT needed for LSP messages.
- ExprVar (ExprVar.java:37): output = `label` (e.g. `s`, `this/Seq`, `this/inds`).
- ExprCall (ExprCall.java:80): `fun.label`; if args non-empty: `[` + args joined by `, ` (each `toString(-1)`) + `]`.
  So the `this/inds[s]` text of the sequence golden is an ExprCall (`fun inds [s:Seq]` in sequence.als:93), NOT a join.
- ExprBinary (ExprBinary.java:145-153): if op == ISSEQ_ARROW_LONE: `seq ` + right; else left + ` ` + op.label + ` ` + right.
  Op labels: JOIN is `.` (line 204), DOMAIN `<:`, the others are the `label` strings of the enum (e.g. `->`, `=`).
- ExprUnary (ExprUnary.java:77-115): CAST2SIGINT -> `Int[` sub `]` (so `Int[1]` = sub ExprConstant `1`);
  CAST2INT -> `int[` sub `]`; PRIME -> `(` sub `)'`; NOOP -> sub; SOMEOF `some `, LONEOF `lone `, ONEOF `one `,
  SETOF `set `, EXACTLYOF `exactly `; any other op -> `op.toString()` + ` ` + sub (NOT label-less: `!` is label `!`, so `! x`).
- ExprConstant (ExprConstant.java:62-70): NUMBER -> decimal `num`; STRING -> `string`; other ops -> op label (TRUE/FALSE/IDEN etc.).
- Type.toString() (Type.java:1265): `{` + (`PrimitiveBoolean` if is_bool) + for each fold() group: group members joined `->`,
  groups joined `, ` + `}`. Single-sig type = `{<sig label>}`: `{Int}`, `{this/SeqIdx}`. Sig.toString() = `label` (Sig.java:79).
  Sub-case not needed for the sequence golden (fold of a multi-column product is untested; port fold only when needed).
- ExprBadCall.make (ExprBadCall.java:98-132) text, per bad choice: `This cannot be a correct call to pred|fun <fun.label>.`
  then `\nThe parameters are\n` (or `.\nIt has no parameters,\n` when fun.count()==0), params `  <v.label>: <v.type>\n`,
  then `so the arguments cannot be\n` (or `so the arguments cannot be empty.\n` if args empty or count 0), then for each
  arg (stop after count() args) `  <arg.toString(-1)> (type = <arg.type>)\n`.
  Args of the golden: `this/inds[s]` (ExprCall, type `{this/SeqIdx}`) and `Int[1]` (CAST2SIGINT, type `{Int}`).
- Box join `x.f[a]` building (CompModule.java:436-462 `process`): a bad call with fewer args than count gets the box arg
  appended (`Util.append(bc.args, arg)`), so the args list = [receiver, box arg] (sequence.als:125 `s.inds.add[1]`).
- Name of the step-55 golden choice order: `pred this/add` first, then `fun integer/add` (ExprChoice list order).
Next: G5.4m-6q (print.rs + unit tests on: ExprCall with args, ExprBinary JOIN, CAST2SIGINT of NUMBER, Type `{this/SeqIdx}`).

## LSP G5.4m-6q printer (2026-12-02, done)
- `alloy-core/src/print.rs`: `expr_text(model, RExpr) -> Option<String>` and `type_text(model, JType)`. Labels come from the
  model (`sig.label`, `field.label` = `this/Seq.inds` form, `func.label`, `model.locals[id]`), Java op labels are literal.
- Unverified by a Java golden so far: `Const::IntMin/Max/Next` print `min|max|next`; `BinOp::Shr/Sha` = `>>>`/`>>`; temporal
  binary/unary labels (`until`, `always`, ...) are from ExprBinary/ExprUnary enums. Quantifiers, comprehensions, let, ite, blocks,
  builtins, `Seq`, `Neg`, `IntCast` return None (callers must fall back, never guess).
- Type fold (abstract-parent folding in `Type.fold`) and the PrimitiveBoolean flag are not ported.
- Next: G5.4m-6r (ExprBadCall text + wrong-arity candidates in `sema.rs` func_cands + merged span in `jtype.rs` check_calls).

## LSP G5.4m-6r scoping (2026-12-02, no code; split into 6r1..6r3)
- Measured: `check_lsp.py --id models/utilities/types/sequence --cat references` step 55: Java publishes ONE diagnostic
  at 124:17-124:29 with the full multi-choice text (`pred this/add` block, then `fun integer/add` block; golden text in
  harness/golden_lsp/models__utilities__types__sequence.json, do not copy it into Rust). Rust publishes
  0:0-0:6 with only `This cannot be a correct call to integer/add.`. The same wrong publish breaks hover 24,
  definition 24, rename 4, references 4, diagnostics 4, commands 3 of this one session.
- Blockers found in code:
  1. `RExpr` (sema.rs:131) has no span. `Typer::walk` (jtype.rs:455) returns `Err(String)`, and `check_calls` `fail`
     (jtype.rs:~640) builds `AlloyError::new(ErrorKind::Type, None, ..)`. The AST `Expr.span` (syntax.rs:373) exists but
     is lost when `sema.rs` lowers a Name/box join to RExpr.
  2. `func_cands` (sema.rs:1645) drops `Sym::Func` whose `nparams != nargs`, so `pred this/add` (3 params) never
     becomes a Choice candidate; the Choice keeps only `fun integer/add`, which is then reported alone.
  3. Java's per-choice text needs `print.rs` `expr_text` on the RESOLVED args (`this/inds[s]` = ExprCall after the box-join
     rewrite) and `type_text` on their types; `Int[1]` is CAST2SIGINT. Those printers exist (G5.4m-6q).
- Split (each step must be scored or at least keep gates green):
  - G5.4m-6r1: span plumbing. Give the error path a position: the Choice/Call that fails carries the AST span of the
    call (or merged choice spans, Java `ExprChoice.complain`). Alone it changes only the range (no score: message still
    wrong), so it is an enabling step; check `check.py --gate` (CLI error text/position must not change).
  - G5.4m-6r2: keep wrong-arity same-name functions as bad candidates in `func_cands` (Java populate keeps the bare
    variant always); typed EMPTY in `Typer::walk` Choice handling; CLI output must stay identical (run check.py --gate).
  - G5.4m-6r3: ExprBadCall text per bad choice (print.rs) joined like `ExprChoice.complain`; this is the step that can
    flip sequence#55 and the ~50 dependent steps. Verify with `--filter sequence` and then full `--gate`.
- Do not special-case `sequence`, `add`, or `integer`: the text must come from the resolved tree.

## LSP G5.4m-6r1 (2026-12-02, done)
- Java span of a bad call (probed on the live Java LSP with scratch models): `name` merged with every argument span, NOT the closing `]`, parentheses dropped (`p[(s)]` ends at `s`). The receiver counts as an argument (`s.inds.add[1]` = 17..29 = `s.inds` .. `1`). `ExprChoice.complain` merges the same spans of every candidate, so all candidates share one range.
- Rust: `CallSpan` (3rd field of `RExpr::Call`, `PartialEq` always true) is filled by `Sema::call_span` from the AST (`ast_span`: composite spans merged from parts, since the parser only gives primaries an exact end) at the three call-building sites; `Typer.fail_span` hands it to `check_calls`. Code that rebuilds a Call must pass the span along (`sp.clone()`), `Default::default()` otherwise.
- Left: 6r2 (`func_cands` drops the wrong-arity `pred this/add`; Java keeps it as an ExprBadCall candidate when args < count) and 6r3 (ExprBadCall text per candidate with print.rs, then both blocks joined as in `ExprChoice.complain`). Probe helper pattern: tmp/probe/p.py (opens a file in the Java or Rust LSP, prints publishDiagnostics).

## LSP G5.4m-6r2/6r3 (2026-12-02, done)
- Instead of keeping bad candidates in `func_cands` (affects the CLI overload logic), `CallSpan.1` lists every `Sym::Func` of the called name in lookup order; `Typer::bad_call_text` (jtype.rs) builds Java's `ExprChoice.complain` body from it when a call fails. Funcs of any arity print (Java populate adds an ExprBadCall per func); only the first `count()` args are listed; param types via `decl_type`, arg types via `rel`.
- A number literal arg prints `Int[n]` (Java `resolve_as_set` -> `cast2sigint` for `is_small_int`); other small-int exprs are not handled (falls to plain text).
- If an arg has no ported printer (`expr_text` None) the old one-line text is used.

## LSP G5.4m-5c (2026-12-02, RESOLVED)
- Java `resolveAll` checks `allModules` in order (root first) and `errors.pick()` = FIRST error. Rust now keys `check_identical_overloads` by (module, name rank) and, when its error is in a sibling file, runs `check_calls` on a clone: a root-file error wins.
- Two instances of one module (explicit sibling `util/integer` + embedded implicit) make `add[..]` an `ExprChoice` of identical-signature calls: after dropping inapplicable overloads (this/add of seqrel), >1 left -> "This name is ambiguous" (`jtype.rs` `fail_ambig`).
- An error inside a `let` BOUND expression is reported as the let variable's own error: `ExprVar` gets type EMPTY -> "This expression failed to be typechecked line L, column C (L,C2), filename=<Windows path>" at the var name (outermost let wins). Same for bare-name ShadowedUse (`let_var`).
- Ambiguity diagnostics' range ends at the name's end (`ShadowedUse.end`). Left: second instance label should print `open$2/add` (we print `integer/add`).

### LSP G5.4k-1 (2026-12-02)
- `compsym::comp_sym_stream` maps the Rust lexer tokens to Java's CompSym stream. Quirks ported: `pred/<not totalOrder>` and `fun/<not add..>` DROP the SLASH (Java `CompFilter` B); scanner A rewrites `ID : RUN/CHECK ID|{` to `RUN/CHECK ID ID|{` and the token after is re-examined; `ONE/LONE/SOME/SET ARROW` falls back to the *_ARROW_ANY form without consuming the third token. Stages are materialised vectors (equivalent: each only looks ahead).
- Rust's lexer returns no EOF token; `comp_sym_stream` appends one at the `eof` position the caller gives (Java: `alloy_here(" ")` at yycolumn+1, yyline+1 after the last char).
- Flaky test seen once: alloy-translate `gui_macros::tuples_of_relation_function_match_its_sig_atoms` (needs 2 atoms from a SAT instance that may pick 1).

### LSP G5.4k-2 (2026-12-02, done)
- `parser::cup_refine` (called from `parse_module`): if the Rust error is a Syntax error whose pos equals the start of the token where `lalr::run` fails, replace the message with CUP's list and end the span at that token (EOF: no end). EOF position = line count / last line length + 1 of the text (Java `alloy_here(" ")`). When Rust fails at a different token the old message stays. Remaining 12 diag_exact steps are range differences (java-map#73 java line 21 vs rust 177), not messages.
