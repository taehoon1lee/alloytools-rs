# PROGRESS_GUI — one entry per GUI iteration (newest at the bottom, max 6 lines each)



## 2026-11-30 G0 — GUI harness built (environment builder)

VizOracle + 215 Java input XMLs + 789 goldens (default 225, magic 225, thm 126, proj 213), `check_viz.py`, `alloy-rs viz` stub, driver GUI gate.

Score: model 0/789 | graph 0/789 | layout 0/789 (rust status unsupported=789).

Next: G1.1 create `crates/alloy-viz` + port `XMLNode`.



## 2026-12-01 G1.1 — alloy-viz crate + XMLNode port

Created `crates/alloy-viz` (std only, lib `alloy_viz`), wired into the workspace and `alloy-cli`; `xml.rs` mirrors XMLNode.java

(UTF-16 pushback model, Java line/column bookkeeping, Java error texts; error texts checked against the real Java class).

`viz_cmd::run_case` reports an XML parse failure as IOException at stage model (Java parseInstance order).

Score: model 0/789 | graph 0/789 | layout 0/789 (unchanged; all 215 inputs parse in a unit test).

Next: G1.2 data types (AlloyElement/AlloyType/AlloySet/... + Util.slashComparator).



## 2026-12-01 G1.2a — slashComparator, AlloyType, AlloyAtom

`util.rs` (Java compareTo / compareToIgnoreCase on UTF-16 units, Util.slashComparator), `element.rs` (AlloyType: eq/ord by name;

AlloyAtom compareTo incl. seq/Int treated as Int; no-theme getVizName). 11 unit tests. G1.2 was split into a/b/c (too big for one iteration).

Score: model 0/789 | graph 0/789 | layout 0/789 (unchanged; CLI gate ok, viz gate ok).

Next: G1.2b AlloySet/AlloyRelation/AlloyTuple.



## 2026-12-01 G1.2b — AlloySet, AlloyRelation, AlloyTuple, AlloyElement

`relation.rs` (AlloySet with name+type identity, AlloyRelation with arity>=2 check, `AlloyElement` enum: sets before relations),

`tuple.rs` (AlloyTuple: arity-first compare, `<a, b>` toString, project/reverse). 7 new unit tests (18 in alloy-viz).

Score: model 0/789 | graph 0/789 | layout 0/789 (unchanged; viz gate and CLI gate ok).

Next: G1.2c AlloyModel (hierarchy, getSuperType, sorted sets) and AlloyInstance (atom2sets, rel2tuples).



## 2026-12-01 G1.2c — AlloyModel (hierarchy, subtypes, sorted sets)

`model.rs`: TreeSet semantics via sort + dedup (first inserted wins), univ added to types, cyclic/unknown parents -> univ,

univ dropped from hierarchy; getSuperType/topmost/sub/direct/isEqualOrSubtype and hasType/hasSet/hasRelation. 5 new unit tests (23 total).

Score: model 0/789 | graph 0/789 | layout 0/789 (unchanged; viz gate and CLI gate: no regressions; baseline updated).

Next: G1.2d AlloyInstance (atom2sets, rel2tuples), then G1.3 instance XML reader.



## 2026-12-01 G1.2d — AlloyInstance (atom2sets, set2atoms, type2atoms, rel2tuples)

`instance.rs`: constructor filters as Java (atom type in model, sets in model and supertype-compatible, relation in model, tuple arity and column subtype checks), TreeMap replace-on-equal for atom2sets, accessors. 3 new unit tests (26 in alloy-viz).

Score: model 0/789 | graph 0/789 | layout 0/789 (unchanged; viz gate and CLI gate exit 0; viz_best updated).

Next: G1.3 instance side of the XML (`A4SolutionReader` → sigs, atoms, fields/skolems tuples) feeding AlloyInstance.



## 2026-12-01 G1.3a — raw instance XML reader (A4SolutionReader, validation side)

`crates/alloy-viz/src/raw.rs`: `read_solution(root)` gives header attrs, sigs (flags, parentID / subset `<type>` parents, own atoms),

fields and skolems (column products, arity, tuples) per `<instance>` state, plus atoms/strings sets; same IOException/ErrorSyntax/ErrorFatal

texts and order as Java. 3 new unit tests (29 in alloy-viz).

Score: model 0/789 | graph 0/789 | layout 0/789 (unchanged; viz gate and CLI gate exit 0; viz_best updated).

Next: G1.3b object side (sig-atom closure over ancestors, id -> sig mapping, per-state solution struct for StaticInstanceReader).



## 2026-12-01 G1.3b — object side of A4SolutionReader (`solution.rs`)

Builds per-state sigs (index parents, subset parents, closure atoms over primitive ancestors, builtins empty), fields and skolems (column index lists per <types> alternative, sorted tuple sets). Java parent/subset/cycle errors. 3 new unit tests (32 in alloy-viz).

Score: model 0/789 | graph 0/789 | layout 0/789 (unchanged; viz gate and CLI gate exit 0; viz_best updated).

Next: G1.4 StaticInstanceReader (sig/sigMETA meta sets, atoms() minus children, setOrRel, Int/seq loop) wired into viz_cmd.rs.



## 2026-12-01 G1.4a — type half of StaticInstanceReader (`types.rs`)

`TypeTable`: non-meta preamble (univ/Int/seq-Int/String types, seq/Int -> Int in `ts`), `make_type` with `'` suffixes for duplicate labels, `sig(PrimSig)` recursion (parent linked unless univ; Java put order). `util::tail_this`. 4 new unit tests.

Score: model 0/789 | graph 0/789 | layout 0/789 (unchanged; viz gate and CLI gate exit 0; viz_best updated).

Next: G1.4b atoms/sets/relations (sig2atom, atoms(), setOrRel, Int loop) — split further if too big.



## 2026-12-01 G1.4b-1 — primitive-sig atoms (`atoms.rs`)

`AtomTable::atoms`: children first, own atoms = closure minus children's closure, `$`-index parse, unnumbered single-atom rule, atom2sets/string2atom, nonempty types over trace states. `TypeTable` now keyed by sig ID (trace states share types). 5 new unit tests (38 in alloy-viz).

Score: model 0/789 | graph 0/789 | layout 0/789 (unchanged; viz gate and CLI gate exit 0; viz_best updated).

Next: G1.4b-2 `setOrRel` (sets from single-column products, relations from multi-column products, atom2sets fill).



## 2026-12-01 G1.4b-2 — setOrRel (`sets.rs`)

`SetTable::set_or_rel`: unary alternatives -> AlloySet (+ atom2sets fill), multi-column -> AlloyRelation with filtered tuples; `makeSet`/`makeRel` labels via new `util::tail` (Java Util.tail). `AtomTable::add_set` (LinkedHashSet semantics). 4 new unit tests (42 in alloy-viz).

Score: model 0/789 | graph 0/789 | layout 0/789 (unchanged; viz gate and CLI gate exit 0; viz_best updated).

Next: G1.4b-3 driver: subset sigs -> fields (per sig, XML order) -> skolems per state, then Int/seq atoms loop and sig/sigMETA; wire viz_cmd.rs.



## 2026-12-01 G1.4b-3a — non-meta driver (`static_reader.rs`)

`read_non_meta`: Int/seq atoms over `Util.min/max(bitwidth)` (Java int arithmetic), prim sig types, top-level atoms (UNIV parent), subset-sig `setOrRel` (one alternative per `<type>` parent), fields per owner, skolems. `AtomTable::put_atom` made pub. 4 new unit tests (46 in alloy-viz).

Score: model 0/789 | graph 0/789 | layout 0/789 (unchanged; viz gate and CLI gate exit 0; viz_best updated).

Next: G1.4b-3b meta branch (sigMETA, meta sets, exts/mems/ins/eqs, builtin pruning), then wire viz_cmd.rs. Open: String builtin atoms (`RawSolution.strings`) not read yet.



## 2026-12-01 G1.4b-3b — meta branch (`meta_reader.rs`)

`read_meta`: `sigMETA` over prim sigs from univ (enum/abstract/one/lone/some/var/enum-member sets, exts/mems), subset sigs (ins/eqs, ts -> SET), field rels from declared columns, `in`/`=`, pruning of univ/String/Int/seq atoms from exts and atom2sets, `extends`/`member`. 5 new unit tests (51 in alloy-viz).

Score: model 0/789 | graph 0/789 | layout 0/789 (unchanged; no corpus input has metamodel="yes"; viz gate and CLI gate exit 0; viz_best updated).

Next: G1.4b-3c wire the non-meta and meta readers into AlloyModel/instance and `viz_cmd.rs` (model level).



## 2026-12-01 G1.4b-3c-a — model + instance assembly (`instance_reader.rs`)

Previous iteration 13 was rejected (comment mentioned `harness/java-oracle` in crates/); its leftover marker is removed, lesson in NOTES.

`read_instance`: meta or non-meta reader -> `AlloyModel` (types = `sig2type.values()`, `ts`, `nonempty` incl. types) + `AlloyInstance` (header filename/command/tracelength/looplength). `AlloyElement::Type` added. 2 new unit tests (53 in alloy-viz).

Score: model 0/789 | graph 0/789 | layout 0/789 (unchanged; viz gate and CLI gate exit 0; viz_best updated).

Next: G1.4b-3c-b wire `read_instance` into `viz_cmd.rs::run_case` and emit the `model` section for default (needs `is_meta` from the XML header).



## 2026-12-01 G1.4b-3c-b — wire read_instance into viz_cmd (`viz_cmd.rs`, `raw.rs`)

`RawHeader.is_meta` from the first `<instance metamodel>`; `run_case` = XML -> `read_solution` -> `build_states` -> `read_instance`; `model_section` emits the `model` section for `default` without projection (non-default/projected stay `unsupported`).

Score: model 211/789 (default 211/225) | graph 0/789 | layout 0/789. viz gate, CLI gate and workspace tests pass; viz_best updated.

Next: G1.4b-4 fix the 14 open model failures (tuple order = Java order, `closure` relation lookup miss, `rfc7617` atom_count), then G1.5 projection.



## 2026-12-01 G1.4b-4a — builtin univ/Int columns (`sets.rs`)

`eval` matches `univ` / `Int` / `seq/Int` mask columns against the universe (atom table + sig atoms); 1 new unit test (54 in alloy-viz).

Score: model 219/789 (default 219/225) | graph 0/789 | layout 0/789 (viz and CLI gates exit 0; viz_best updated).

Next: G1.4b-4b tuple numbering of `Name$k` atoms (handshake, life, 1 rfc7617 atom_count); evidence and failed rule in NOTES "GUI / visualizer".



## 2026-12-01 G1.4b-4b — tuple renumbering investigation (no commit)

Stuck: handshake#2 Java tuple names = rank of label among sorted sig labels, but ringElection2#3/philosophers#1 keep XML numbers; no rule found yet.

Score: model 219/789 (default 219/225) | graph 0/789 | layout 0/789 (unchanged, no code changed).

Next: diff oracle tuples for ringElection2#3 vs handshake#2 to find what makes the difference, then port.



## 2026-12-01 G1.4b-4b — tuple renumbering solved (`rename.rs`)

Reader's `sol.solve()` runs `A4Solution.rename`: each primitive sig's atoms become `Sig$i` (i = sorted rank, or `next`/`prev` chain order). Applied to a copy of the raw solution in `build_states`. 2 new unit tests (56 in alloy-viz).

Score: model 224/789 (default 224/225) | graph 0/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated).

Next: G1.4b-4c rfc7617 `atom_count` (type 38, Java 6 vs Rust 0), then G1.5 projection.



## 2026-12-01 G1.4b-4c — String builtin atoms (`atoms.rs`, `sets.rs`, `element.rs`)

Java `Sig.STRING` is a toplevel whose atoms are `A4Solution.strings` (its XML `<sig>` atoms are solution-wide); `StateSolution.strings` carries them. Mask columns of type `String` match those atoms; String atoms print their original name (theme branch of `getVizName`).

Score: model 225/789 (default 225/225) | graph 0/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated).

Next: G2.1 graph enums (`DotColor`/`DotShape`/`DotStyle`) or G1.5 projection — pick the first `[ ]` in TASKS_GUI.md.



## 2026-12-01 G1.5 — projection (`projection.rs`, re-applied)

Iteration 6's G1.5 commit (on `rejected/iter-006-20261201-180852`) was rejected for a CLI-gate `PermissionError` (CreateProcess denied), not a regression; re-applied its crates code unchanged, and both gates pass now.

`StaticProjector` (projection over top-level types, model + instance) feeds the `proj` variant; `LAST_REJECTED.md` removed.

Score: model 438/789 (proj 213/213, default 225/225, magic 0/225, thm 0/126) | graph 0/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated).

Next: G1.6 `VizState` theme maps (thm variant) or G1.7 magic layout; then G2.1 graph enums.



## 2026-12-01 G1.6a — theme model level (`theme.rs`, `viz_cmd.rs`)

`VizTheme` ports the model-level VizState fields (projection, useOriginalName, flags, type labels, numberatoms) and `parseView` for them; `getVizName` theme branch; `thm:` loads via `VizTheme::load`. Graph attributes and set/relation entries wait for G1.6b.

Score: model 564/789 (default 225/225, thm 126/126, proj 213/213, magic 0/225) | graph 0/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated).

Next: G1.7 magic layout (`MagicLayout`/`MagicColor`/`MagicUtil`), the biggest model-level bucket (225 cases); then G2.1 graph enums.



## 2026-12-01 G1.7a — magic model level (`magic.rs`, `viz_cmd.rs`)

Ported the model-level steps of `MagicLayout.magic` + `MagicColor.nodeNames`: enumeration detection, projection choice (first max-score type, max ≥ 2), type `/Ord` hiding, and type label trimming with `""` for a single visible user type (`VizTheme` gets `node_visible`/`set_label`). 2 new unit tests.

Score: model 789/789 (default 225/225, magic 225/225, thm 126/126, proj 213/213) | graph 0/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated).

Next: G2.1 graph enums (`DotColor`/`DotShape`/`DotStyle`/`DotPalette`) — then G1.7b (magic graph steps) and G2.3 `StaticGraphMaker`; the whole graph level is still 0/789.



## 2026-12-01 G2.1 — Dot enums (`dot.rs`)

Ported `DotColor` (palette-indexed Graphviz names, RGB chain, `valuesWithout`), `DotPalette`, `DotShape` (20 entries), `DotStyle`, `DotDirection`; icons skipped (UI-only). 3 unit tests.

Score: model 789/789 | graph 0/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated).

Next: G2.2 graph data model (`GraphNode`/`GraphEdge`/`Graph` fields), then G2.3 `StaticGraphMaker`.



## 2026-12-01 G2.2 — graph data model (`graph.rs`)

Arena `Graph<M: TextMetrics>` with `GraphNode`/`GraphEdge` (Java list order, outs/ins/selfs as edge indices), `add_node`, `add_edge(_full)` (null group = fresh identity), legends (`put` semantics), edge labelbox via `SyntheticMetrics`. 4 unit tests (71 in alloy-viz).

Score: model 789/789 | graph 0/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated).

Next: G2.3 `StaticGraphMaker` (nodes first: `createNode` labels/attributes, then edges); legends need Java `compareTo` keys.



## 2026-12-01 G2.3 — split into subtasks (no code change)

G2.3 (StaticGraphMaker, 471 Java lines) needs VizState graph fields and magic colours first; split into G2.3-pre, G2.3a–d in TASKS_GUI.md, Java facts recorded in NOTES.md.

Score: model 789/789 | graph 0/789 | layout 0/789 (no code change, gates unaffected).

Next: G2.3-pre (VizState graph fields with reset defaults in `theme.rs`).



## 2026-12-01 G2.3-pre — VizState graph node maps (`theme.rs`)

Added `MMap<T>` (Java `VizState.MMap`: get/put/resolve over set -> type -> super types -> null key) and the node maps nodeColor/nodeStyle/shape/nodeVisible/hideUnconnected/showAsLabel/showAsAttr with the resetTheme defaults (meta overrides included); per-atom `node_color_for`/`node_style_for`/`shape_for`/`node_visible_for`. 2 new unit tests (73 in alloy-viz).

Score: model 789/789 | graph 0/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated).

Next: G2.3a `static_graph.rs` shell (`produceGraph`, `atomname`, `createNode` for the default theme).



## 2026-12-01 G2.3a — static_graph node half (`static_graph.rs`)

`StaticGraphMaker` node half: `create_all_nodes` (constructor atom loop), `create_node` (labels from sets, shape/style/colour, `atom2node`, `attribs` store), `atomname`; `VizTheme` gains `node_palette` (CLASSIC) and `label_of_set`. 2 new unit tests (75 in alloy-viz).

Score: model 789/789 | graph 0/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated).

Next: G2.3b `createEdge` + `edgesAsArcs` (default theme) and legends with `(n)` counts.



## 2026-12-01 G2.3b — edges and legends (`static_graph.rs::produce`, `theme.rs`)

Added the edge maps to `VizTheme` (edgeColor/Style/Visible, layoutBack, mergeArrows, attribute as `MMap`s; weight and relation label) with resetTheme defaults, and `StaticGraphMaker::produce` in Java order: edge loop (`edges_as_arcs`, `create_edge`, palette colours, weight/direction) → `create_all_nodes` → relation legends with `(n)`. 1 new unit test (77 in alloy-viz).

Score: model 789/789 | graph 0/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated). Graph level still 0 because `viz_cmd` does not emit a graph section yet.

Next: wire `produce` into `viz_cmd::run_case` with a graph section (protocol in SCHEMA_VIZ.md), then G2.3c `edgesAsAttribute` + attribs merge.



## 2026-12-01 G2.3-wire — graph section in `viz_cmd` (`viz_cmd.rs`, `static_graph.rs`, `dot.rs`)

`graph_section` serializes `StaticGraphMaker::produce()` on the projected instance (default_scale 1.0); `DotShape::constant_name` gives Java enum names; edge uuid is the tuple `<a, b>`. Unit tests 76+ pass; no new warnings.

Score: model 789/789 | graph 77/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated).

Next: G2.3c `edgesAsAttribute` + attribs merge (Java adds "(address)" labels on nodes, the proj=Addr failures), then G2.3d (every-atom-hidden node, magic node colours).



## 2026-12-01 G2.3c — edgesAsAttribute + attribs merge (`static_graph.rs`, `graph.rs`)

`edges_as_attribute` (Java map per start node, `label: B->C, D` text via `atomname(.., true)`, `edge_label`), `attribs` merged into node labels in Java order (after nodes, before legends) through the new `Graph::add_label` (empty labels dropped).

Score: model 789/789 | graph 287/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated).

Next: G2.3d magic node colours (needs G1.7b), set labels `($show_b)` vs `(b)` in magic/thm, then the relation legend keys (`addr :  Book -> ...`).



## 2026-12-01 G2.3d-a — magic node colours (`magic.rs`, `static_graph.rs`)

`MagicColor.nodeColour` (visible user types or topmost types when >5, `DotColor.values()` order so MAGIC comes first) and MARTHA node palette; `StaticGraphMaker` type loop fills `type_colors` used by `create_all_nodes`. 0 new failures; 11 magic-colour failures gone.

Score: model 789/789 | graph 293/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated).

Next: G2.3d-b magic node shape + skolemColour (BOLD style, label after last `_`), which explains the `(b)` vs `($show_b)` labels.



## 2026-12-01 G2.3d-b — magic node shape + skolemColour (`magic.rs`, `theme.rs`)

`MagicColor.nodeShape` (FAMILIES, exact then closest-larger family, `assignNodeShape`) and `skolemColour` (BOLD style on every set, label after last `_`, stored in a new set-keyed label map `VizTheme::put_set_label`). Shared helpers `visible_user_types` and `partially_visible_user_top_level_types`.

Score: model 789/789 | graph 436/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated).

Next: G2.3d-c "every atom hidden" node and the `thm:` variant paths (thm graph 0/8 in quick); then DASHED default set style (`buffer#0` default) and edge label `adjs` (magic).



## 2026-12-01 G2.3d-c1 — view palettes from thm (`theme.rs::parse_view`)

`<view nodetheme=..>` / `edgetheme=..` now set the node/edge DotPalette (Java `parseView`, null parse ignored). Fixes the Yellow/Red colours of Martha/Standard thm files.

Score: model 789/789 | graph 447/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test all green).

Next: G2.3d-c2 (`<node color>` set colours in thm, "every atom hidden" node, thm node order).



## 2026-12-01 G2.3d-c0 — legend order by AlloyRelation.compareTo (`graph.rs`, `relation.rs`, `static_graph.rs`, `viz_cmd.rs`)

Java `Graph.legends` is a TreeMap keyed by the AlloyRelation; Rust sorted by the `toString()` string, which mis-ordered 62+ legends. Legend keys are now `AlloyRelation` with Ord = `compareTo`; JSON key stays `toString()`.

Score: model 789/789 | graph 582/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated).

Next: G2.3d-c2 (`every atom hidden` node graph.nodes length, DASHED temporal style, thm labels `(...)`/`prefixes:`).



## 2026-12-01 G2.3d-c2a — "every atom hidden" node + applyDefaultVar (`static_graph.rs`, `theme.rs`, `viz_cmd.rs`)

6.2.0 jar `produceGraph`: empty `graph.nodes` adds one node (uuid "", two labels, white, SOLID, BOX). `VizTheme::apply_default_var` (Java `VizState.applyDefaultVar`, run by the `new VizState(view)` copy in produceGraph) dashes var types/sets/relations.

Score: model 789/789 | graph 642/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green). Default graph 225/225.

Next: G2.3d-c2b (thm node colours and uuid order, thm label `prefixes:`, magic edge colour/label/endpoints).



## 2026-12-01 G2.3d-c2b — theme node/edge attributes + set/relation children (`theme.rs`)

`parse_view` now handles `<node>`/`<edge>` attributes for default, type, set and relation targets (visible, hideunconnected, showlabel/showinattr, numberatoms, style, color, shape, label, weight, attribute, merge, layout) plus `<set>`/`<relation>` lookups in the projected model (Java `parseAlloySet`/`parseAlloyRelation`). Fixes thm shape/colour/label/node-order failures.

Score: model 789/789 | graph 735/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green).

Next: G2.3d-c2c magic graph gaps (edge colour #d6d6d6, edge label adjs, node labels/uuid order in magic).



## 2026-12-01 G2.3d-c2c-a — MagicLayout.spine (`magic.rs`)

`identify_enumeration_types` now returns the list; `spine` greys non-spine relations (`edgeColor GRAY`), spines inherit the default colour, binary `parent` relations get `layoutBack`. Fixes 21 magic `#d6d6d6` edge colours.

Score: model 789/789 | graph 758/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green).

Next: G2.3d-c2c-b (magic node label length `ringlead`, edge label `adjs` = MagicLayout.edgeLabels, node uuid order).



## 2026-12-01 G2.3d-c2c-b — MagicLayout.attributes + edgeLabels (`magic.rs`, `theme.rs`)

`attributes` (binary non-projection non-spine relations with an enumeration target become attributes, edge hidden) and `edgeLabels` (trim labels before last slash; a lone binary visible edge gets an empty label). `projection` returns the winning type and `spine` returns the spine relations, as Java keeps them in fields.

Score: model 789/789 | graph 789/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green).

Next: G3.1 TextMetrics + calcBounds (layout level, 0/789).



## 2026-12-01 G3.1 — node bounds (`bounds.rs`, `graph.rs::calc_node_bounds`)

`GraphNode.calcBounds` ported for every DotShape: label widths, hw/hh rounding, octagon rings (poly2/poly3), circle/triangle/diamond/square math, EGG/ELLIPSE fall-through into the BOX tail, self-loop `reserved`. Java `updown=-1` initializer kept. 6 unit tests.

Score: model 789/789 | graph 789/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green).

Next: G3.2 `layout_assignOrder` / `layout_backEdges` / `layout_decideLayer` (Graph.layout steps 1–2).



## 2026-12-01 G3.2 — layout steps 1–5 (`layout.rs`, `graph.rs`, `static_graph.rs`, `viz_cmd.rs`)

`Graph::layout_order_and_layers` = Java `layout()` up to the x pass: ELS ordering (`layout_assign_order`, bins + `sort_nodes`), back edges (`reverse_edge`), layers (`set_layer`, move-up loop), dummy nodes (`change_edge_to`, `push_edge`), barycenter per layer. `GraphNode.shape` is now `Option` (dummy = None); `Graph.order` = Java `nodelist` (node ids; `pos` = index). 3 unit tests (hand-traced triangle with one dummy).

Score: model 789/789 | graph 789/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; no output change yet).

Next: G3.3 x/y assignment (initial x per layer, 3 × `layout_xAssignment`, layer y from `layerPH`/`yJump`).



## 2026-12-01 G3.3 — x/y assignment (`xpos.rs`, `graph.rs` x/y fields)

`layout_x_assignment` = Java `Graph.layout_xAssignment` (Block arena, `des`/`wt`, `(int)` truncation); `layout_positions` = initial X per layer, 3 refinement passes (layers > 1), Y from `layerPH`/`yJump`. `GraphNode` gains `x`/`y` (Java centerX/centerY). 3 hand-traced unit tests.

Score: model 789/789 | graph 789/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; no output change yet).

Next: G3.4 `relayout_edges` (straight/curved edges, self loops, arrow heads, label boxes) and `recalcBound`.



## 2026-12-01 G3.4a — Curve (`curve.rs`)

Port of `alloy4graph/Curve.java`: segments as `Rc<Cell<Cubic>>` so `join` shares segments like Java; `dup`, `line_to`, `cubic_to`, `bend_up/down`, `chop_start/end`, `get_x/get_y`, `get_x_at_y`, `divide`. 6 unit tests. No output change yet.

Score: model 789/789 | graph 789/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green).

Next: G3.4b `AvailableSpace` + `relayout_edges` (Graph.java:846, :942).



## 2026-12-01 G3.4b-1 — AvailableSpace (`avail.rs`)

Port of `alloy4graph/AvailableSpace.java`: `ok` (inclusive-edge overlap tests both ways), `add` (drops empty boxes), `clear`. 3 unit tests. No output change yet.

Score: model 789/789 | graph 789/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green).

Next: G3.4b-2 `relayout_edges(boolean)` (Graph.java:846-940); task split in TASKS_GUI.md.



## 2026-12-01 G3.4b-2a — straighten branch of relayout_edges (`relayout.rs`)

`free` (Line2D/Rectangle2D intersectsLine port), virtual-node and chain straightening, per-layer x sort (stable) and bunching (`relayout_straighten`). Not wired into `layout()`; `#![allow(dead_code)]` until G3.4b-2b. 3 unit tests (incl. hand-traced bunching: a → -12, b stays 3).

Score: model 789/789 | graph 789/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; no output change yet).

Next: G3.4b-2b edge reset + checkUpper/LowerCollision (Graph.java:606-688, 919-940).



## 2026-12-01 G3.4b-2b — edge paths + collisions (`edgepath.rs`, `graph.rs` `GraphEdge.path`)

`reset_path` = `GraphEdge.resetPath` (straight/fan-out parallel edges, self loops with label box); `check_upper_collision` / `check_lower_collision` with the layer loop in `relayout_edges_collide`. 4 unit tests. Java's `right = left` quirk in both checks is mirrored.

Score: model 789/789 | graph 789/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; no output change yet).

Next: G3.4b-3 `relayout_edges(int i)` (Graph.java:942-1027).



## 2026-12-01 G3.4b-3a — repositionLabel (`label.rs`)

`reposition_label` = `GraphEdge.repositionLabel`: dummy-node walk via `ins[0]`/`outs[0]`, `Curve.join`, t-search from 0.5 in 0.05 steps, `failed` fallback at t>=1. 3 unit tests.

Score: model 789/789 | graph 789/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; no output change yet).

Next: G3.4b-3b `layout_arrowHead` needs `GraphNode.contains` (Polygon first, then the Path winding test).



## 2026-12-01 G3.4b-3b-1 — GraphNode.contains (`outline.rs`, `bounds.rs::PathSeg`)

`outline_contains`: `Polygon.contains` (npoints<=2 false, int bbox, even-odd) and `Path2D.Float.contains` (non-zero winding over move/quad/close, `pointCrossingsForQuad` subdivision, level cap 52). `Outline::Path` stores its segments; `GraphNode::contains` shifts by centre. 6 unit tests. Ported from the JDK 25 src.zip (in NOTES).

Score: model 789/789 | graph 789/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; no output change yet).

Next: G3.4b-3b-2 `layout_arrowHead` (GraphEdge.java:429), bisection over `GraphNode::contains`.



## 2026-12-01 G3.4b-3b-2 — layout_arrowHead (`arrowhead.rs`)

`layout_arrowhead(e)` = `GraphEdge.layout_arrowHead`: bisection (tol 1e-4) of `t` over `GraphNode::contains`, `chop_start`/`chop_end` in place; self loop `out = 0.5`. Path reset lazily like Java `path()`. 3 unit tests (target end at x=95, source start at x=5, no-head no-op). Not wired yet.

Score: model 789/789 | graph 789/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; no output change yet).

Next: G3.4b-3c `Graph.relayout_edges(int i)` (Graph.java:942-1027), which calls `layout_arrowhead` + `reposition_label` per edge.



## 2026-12-01 G3.4b-3c — relayout_edges(int) (`edgepath.rs`)

`relayout_edges_layer(i)` = `Graph.relayout_edges(int)`: self-loop reset + arrowhead for layer i, collision passes for layer i±1 (outs reset first), then the shared arrow/label pass (`relayout_arrows_and_labels`, AvailableSpace of node boxes). Removed the `allow(dead_code)` in label.rs/arrowhead.rs. 1 unit test (arrow end chopped to y=95, start kept; bad layer index is an error).

Score: model 789/789 | graph 789/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; no output change yet).

Next: G3.4c `recalcBound(boolean)` (Graph.java:775) and the arrow/label parts needed by `layout()` (Graph.java:707-769).



## 2026-12-01 G3.4c — recalcBound (`bound.rs`)

`Graph::recalc_bound(fresh)` = Graph.java:775: empty-graph fixed frame, fresh top/bottom from `order[0]`, node and self-loop label x-extent, legend widening (visible legends only). `Frame` lives on `Graph.frame`. 4 unit tests (hand-traced, incl. legend 19px / height 46).

Score: model 789/789 | graph 789/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; no output change yet).

Next: G3.5 `Graph.toString()` DOT export (GraphNode/GraphEdge toString, esc), then G3.6 `layout()` driver wiring.



## 2026-12-01 G3.5 — DOT export (`dot_export.rs`)

`Graph::to_dot` = `Graph.toString`, `GraphNode`/`GraphEdge.toString` (virtual nodes/edges print nothing, edge target walks `outs[0]` through dummies; empty `outs` is an error), `esc`. Header and string constants checked against the 6.2.0 jar with javap. 4 unit tests.

Score: model 789/789 | graph 789/789 | layout 0/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; no output change yet).

Next: G3.6 wire the `layout()` driver (Graph.java:707-769) and emit `layout.dot`, starting with the steps that are still missing.



## 2026-12-01 G3.6a — Graph.layout() driver + layout section (`layout.rs`, `viz_cmd.rs::layout_section`)

`Graph::layout()` = Graph.java:707-769 (order/layers/dummies/reorder, `layout_positions`, `relayout_edges(true)` via `relayout_edges_straight`, `recalc_bound(true)`); `layout` JSON section (frame, layers, nodes, edges with curves/labelbox, DOT). Fixed self-loop height (`getHeight()/2*0.7`). 2 driver tests.

Score: model 789/789 | graph 789/789 | layout 425/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green).

Next: G3.6b frame parity for legend cases (magic left/bottom/total_width; see NOTES "Layout frame").



## 2026-12-01 G3.6b — frame parity (`bound.rs::recalc_bound`)

The frame used the node `width`/`height` fields; Java `recalcBound` uses `getWidth()`/`getHeight()`/`getReserved()` (side*2, updown*2). Dummy nodes (width 10, getWidth 30) moved the left and right edges by 10 px. Fixed; unit test helper now sets side/updown like calcBounds.

Score: model 789/789 | graph 789/789 | layout 789/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green).

Next: G4.1 `--gui-macros` zero-argument user functions as `$name` skolems in the XML writer (crates/alloy-translate/src/xml.rs).



## 2026-12-01 G4.1 — research and split (no commit of code)

Checked Java `writeInstance`/`writeExpr`/`getAllReachableUserDefinedFunc` and the Rust evaluator (`eval::TraceEnv::from_instance`, `eval_expr`). G4.1 is too big for one iteration, so it is split into G4.1a–d in TASKS_GUI.md; findings in NOTES "GUI / visualizer".

Score: unchanged (model 789/789 | graph 789/789 | layout 789/789).

Next: G4.1a `gui_macro_funcs` candidate list with unit tests.



## 2026-12-01 G4.1a — candidate list (`crates/alloy-translate/src/gui_macros.rs`)

`gui_macro_funcs(modules, model)` = `writeInstance` filter over `getAllReachableUserDefinedFunc` (`getHelper` order: root, then opens depth-first, each module once; `util/integer` skipped). Keeps `nparams==0` and return type `hasTuple()` (new `jtype::func_return_types`); label `$` + stripped name; `is_private`. 3 unit tests.

Score: model 789/789 | graph 789/789 | layout 789/789 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; no XML output change yet).

Next: G4.1b per-state tuples for each candidate (`TraceEnv::from_instance` + `eval_expr`, Java `writeExpr`).



## 2026-12-01 G4.1b — per-state tuples (`alloy-translate/src/gui_macros.rs`)

`gui_macro_tuples(model, env, cands)` evaluates each candidate as `RExpr::Call(f, [])` per state via `eval_expr` on a `TraceEnv`; rows become atom names (Int results = unary Int atom). 2 unit tests (`execute_command` on `run { some A }`, and an `Int` function).

Score: model 789/789 | graph 789/789 | layout 789/789 (viz gate exit 0; CLI gate no regressions; cargo test green; no XML output change yet).

Next: G4.1c `pastDepth` unrolls and the instance count, then G4.1d (`<types>` for skolems + `--gui-macros`).



## 2026-12-01 env — synthetic cases from a code review (environment builder)

A review of alloy-viz found gaps the corpus never reaches (theme fontsize, UTF-16 string order, review nits). Added 60

synthetic cases (generated themes `thm=syn-*`, `synthetic/unicode/*` inputs); the 789 corpus goldens are unchanged.

Score: model 821/849 | graph 789/849 | layout 789/849 (no regressions; the new cases are G3.7a–c).

Next: G3.7a fontsize.



## 2026-12-01 G3.7a — theme fontsize (`theme.rs` `font_size`/`set_font_size`/`get_int`, `viz_cmd.rs` default_scale)

`parse_view` reads `fontsize` via `getint` (malformed = 0) and `VizState.setFontSize` guard (ignored when equal or when current <= 0); graph scale = `font_size / 12.0`. Unit test `font_size_follows_java_set_font_size`.

Score: model 821/849 | graph 821/849 | layout 821/849 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; 0 warnings).

Next: G3.7b `numberatoms="no"` and the other syn-b view settings.



## 2026-12-01 G3.7b — numberatoms / Int defaults (`theme.rs::reset`)

Java `resetTheme` sets `number.put(Int, true)` and `number.put(seq/Int, true)`; Rust started with an empty `number` map, so `numberatoms="no"` on the default node also hid Int atom values (Java prints `-8`). Fixed by seeding both entries. The 16 syn-b cases now pass.

Score: model 837/849 | graph 837/849 | layout 837/849 (viz gate and CLI gate exit 0; viz_best updated; cargo test green).

Next: G3.7c UTF-16 code-unit string order (`util::java_compare_to`); the 12 unicode cases fail at `model.original_types[].name`.



## 2026-12-01 G3.7c — Java string order (util.rs, viz_cmd.rs non_empty, layout.rs uuid, static_graph.rs attribs)

`java_compare_to_ignore_case` folds code points (JDK 16+); `non_empty` sorted by UTF-16 units; layout uuid tie order uses `java_compare_to`; `util::JavaStr` for the attribs TreeSet. Unit test for the supplementary-character case.

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 0/849 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; 0 warnings).

Next: G3.7d review nits, then G3.8a display-list types.





## 2026-12-01 G3.7d-a — review nits (bounds.rs, relayout.rs, edgepath.rs)

`java_round` is Java `Math.round` (fixes 0.49999999999999994); `relayout_straighten`/`first_out` return `GraphError` instead of `expect`; `allow(dead_code)` removed from relayout.rs (kept in edgepath.rs, which is still unwired until G3.4c).

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 0/849 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; 0 warnings).

Next: G3.7d-b viz_cmd.rs nits (theme name after instance load, ErrorFatal for XML read failures, trailing `--project` items, panic fallback fields).



## 2026-12-01 G3.7d-b — CLI review nits (viz_cmd.rs, edgepath.rs, static_graph.rs)

`viz_cmd::run_case` checks the theme name after `parseInstance` (Java order); XML read failures are `ErrorFatal` "Error reading the XML file: java.io.IOException: ..."; trailing empty `--project` items dropped (`java_split_comma`); panic fallback has `tool`, `case` and the stage reached (`STAGE`). `edgepath.rs` file-wide allow → two method-level allows; stale "not ported" comments in static_graph.rs fixed.

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 0/849 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; 0 warnings).

Next: G3.8a display-list types + Artist port (draw level, `crates/alloy-viz/src/draw.rs`).



## 2026-12-01 G3.8a — display-list types + Artist (draw.rs)

`draw.rs`: `Artist` records `PaintOp{color, op}` in device coords (`s*x + m02`, translate updates m02 like AffineTransform); `set(DotStyle)` = Java BasicStroke rules; `draw_shape`/`draw_curve`/`draw_smoothly` port drawSmoothly; empty strings paint nothing. 6 unit tests.

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 0/849 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; 0 warnings).

Next: G3.8b `GraphNode.draw` (GraphNode.java:472) shapes/labels.



## 2026-12-01 G3.8b — GraphNode.draw (node_draw.rs)

`Graph::draw_node` (Java `GraphNode.draw`): circle family (radius, M-circle lines, double ring), poly/poly2/poly3 fill + outline, M-diamond/M-square lines, labels with `ad` line spacing and the black/white text rule; calls `calc_node_bounds` when `updown < 0`. 6 unit tests (integer label offset, highlight colour, dummy node silent).

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 0/849 (viz gate and CLI gate exit 0; viz_best updated; cargo test green).

Next: G3.8c `GraphEdge.draw` (GraphEdge.java:459).



## 2026-12-01 G3.8c — GraphEdge.draw (edge_draw.rs)

`Graph::draw_edge` (Java `GraphEdge.draw`): highlight pen (BOLD / group colour / LIGHT_GRAY), self-loop curve or the `ins`/`outs` chain joined and drawn smoothly, label + erase box via `draw_label`, arrowheads via `draw_arrowhead` with the Java fan rule (fan from the edge's own style). 4 unit tests. Not yet in the draw section (G3.8d).

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 0/849 (viz gate and CLI gate exit 0; viz_best updated; cargo test green).

Next: G3.8d `Graph.draw` (Graph.java:1029): painting order, highlight label erase, legends, wire the `draw` section into `viz_cmd.rs`.



## 2026-12-01 G3.8d — Graph.draw + draw section (graph_draw.rs, viz_cmd.rs)

`Graph::draw(art, s, show_legends)` = Java `Graph.draw` with `highlight == null`: edges per node in `nodelist` order (`order`, not the id order; the first mismatch was this), node bodies, then the legend box. `viz_cmd` emits `draw` = `{scale, ops}` with the oracle's op names, `#rrggbb` colours and BasicStroke fields. 2 unit tests.

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 849/849 (viz gate and CLI gate exit 0; viz_best updated; cargo test green; 0 warnings).

Next: G4.1 (gui-macros XML option in alloy-translate), or a G5 task from TASKS_GUI.md.



## 2026-12-01 G4.1c — pastDepth unrolls + writer state count (gui_macros.rs)

`java_past_depth` = Java `Expr.pastDepth` visitor as written (ITE then-branch skipped, Call args ignored, Let bindings ignored, Choice → -1); `gui_unrolls` = max over candidates (> 0); `gui_state_count` = `k + u*(k-loop)`; `eval_expr_unrolled` accepts states up to the lasso `n_max`. `gui_macro_tuples` iterates the full count. 4 new unit tests, cargo test green, 0 warnings.

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 849/849 (viz gate and CLI gate exit 0; viz_best unchanged).

Next: G4.1d `--gui-macros` in `alloy-rs exec --xml` + XmlCheck oracle mode (writes the `$f` skolems per state).



## 2026-12-01 G4.1d-a — `--gui-macros` XML skolems (xml.rs, gui_macros.rs, lib.rs, CLI)

`Options::gui_macros` + CLI `--gui-macros`: `execute_command` adds `XmlData::gui_funcs` (`gui_macros::gui_xml_funcs`), written after the ordinary skolems as `<skolem label="$f" ID="m<K>" [private="yes"]>` with the folded static return type (ExprCall never grows it). Default output unchanged. Unsupported when `pastDepth` unrolls add instances (G4.1d-b). 1 new unit test (9 gui_macros tests green).

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 849/849 (viz gate exit 0, no regressions; CLI gate exit 0, no regressions; cargo test green; 1 pre-existing warning in alloy-viz/relayout.rs).

Next: G4.1d-b extra instances for unrolls (states >= trace length through the lasso, sig/field tuples included).



## 2026-12-01 G4.1d-b — split only (no code change, no commit of code)

Blocker: per-state skolems are dropped by `TraceEnv` (only state 0 kept); extra-instance output has no Java oracle until G4.1d-c. Split into G4.1d-b1 (skolems per state), b2 (extra XmlState builder + self-check), b3 (wire + verify). Findings in NOTES "G4.1d-b research".

Score: unchanged (model 849/849 | graph 849/849 | layout 849/849 | draw 849/849). Next: G4.1d-b1 or G4.1d-c (Java oracle mode, gives b3 a reference).



## 2026-12-01 G4.1d-b1 — per-state skolem values (eval/mod.rs)

`TraceEnv::state_skolems` (one `skolem:*` list per state, same iteration order as the instance); legacy `skolems` stays = state 0, so the evaluator's witness path is unchanged. 1 unit test (state count, state 0 equals `skolems`, every state has each skolem name).

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 849/849 (viz gate exit 0, no regressions; CLI gate exit 0, no regressions; cargo test green; 0 warnings).

Next: G4.1d-b2 `gui_extra_states` (extra XmlState builder + self-check against build_xml_data for states < k).



## 2026-12-01 G4.1d-b2 — gui_states: extra XML states from the evaluator (gui_macros.rs, eval/expr.rs)

`gui_states(model, env, unrolls, range, labels, strings)` builds `XmlState`s per instance from `eval_expr_horizon` (new: explicit past depth, so sig/field reads get the unrolled horizon) and `state_skolems[state_of(t)]`. Self-check test: states 0..k equal `XmlData.states` (sorted), extra states equal their lasso states. Not wired yet (dead code outside tests).

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 849/849 (viz gate exit 0, no regressions; CLI gate exit 0, no regressions; cargo test green; 0 warnings).

Next: G4.1d-b3 wire `gui_states(k..count)` into `gui_xml_funcs` (drop the Unsupported error) — needs G4.1d-c Java oracle to confirm; otherwise G4.1d-c first.





## 2026-12-01 G4.1e — function labels carry the module path (sema.rs)

`Func.label` = `this/f` (root) or `<path>/f` (opened module), as Java `CompModule` `fullname`. Fixes the alias-prefix bucket. 4 gui_macros unit tests updated to the new labels.

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 849/849 (viz gate exit 0; CLI gate exit 0; XML gate 212/215, was 130/215; cargo test green; 0 warnings).

Next: G4.1d-c Java oracle mode for the 3 pastDepth-unroll cases (`extra/examples/temporal/leader#0`), then G4.1d-b3.



## 2026-12-01 G4.1d-c — Java GUI-macro oracle (tools/xml_check/XmlCheck.java)

`XmlCheck --dump-java-gui` writes with `getAllReachableUserDefinedFunc()` as SimpleReporter does. Reference XMLs for the 3 unroll cases (`extra/examples/temporal/leader#0/#1/#3`) in `tools/xml_check/out/java-gui/` (gitignored): 2, 7 and 2 instance blocks, with `$ordering/*` and `$this/elected` skolems.

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 849/849 (viz gate exit 0, no regressions; CLI gate exit 0, no regressions; XML gate 212/215 unchanged; Rust unchanged).

Next: G4.1d-b3 wire `gui_states(k..count)` into `gui_xml_funcs`, diff against `out/java-gui`.



## 2026-12-01 G4.1d-b3 — extra unroll instances written with --gui-macros (gui_macros.rs, lib.rs)

`gui_xml_funcs` now returns `(funcs, extra_states)`: states `k..count` come from `gui_states` (G4.1d-b2) and `lib.rs` appends them to `XmlData::states`. Macro tuples are read with the GUI `unrolls` horizon (`eval_expr_horizon`), not the call's own depth (that was the "state index 1 out of bounds" bug).

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 849/849 (viz gate exit 0, no regressions; CLI gate exit 0; XML gate 215/215 (was 212), cargo test green).

Next: none in G4; pick next GUI milestone from TASKS_GUI (G5 Tauri app work is in gui/).



## 2026-12-01 G5.2a — visualizer pipeline moved into alloy-viz (pipeline.rs)

`alloy_viz::pipeline::run_case(XmlSource, CaseOptions, metric, on_stage)` runs model → graph → layout → draw and returns typed stages (`ModelStage`, `Graph`, `LayoutStage{graph,dot}`, `DrawStage`) plus the first error. `StaticGraphMaker` is generic over `TextMetrics`; `Graph` derives Clone. `viz_cmd.rs::run_case` is now a serializer over it (harness JSON unchanged). 2 new unit tests (error paths).

Score: model 849/849 | graph 849/849 | layout 849/849 | draw 849/849 (viz gate exit 0, no regressions; CLI gate exit 0, no regressions; XML gate 215/215; cargo test green, 0 new warnings).

Gate pitfall: the graph section must be serialized before layout (dummy nodes); fixed by cloning the pre-layout graph.

Next: G5.2b and G5.3 are environment-builder tasks; loop candidates left are G5.4 (LSP port) and G5.5 (viz perf level).



## 2026-12-02 G5.4b — spans: end positions and name spans in the parser (lexer.rs, syntax.rs, parser.rs)

`Token.end_line/end_col` (exclusive, set after each lexed token); `Span{start,end}`; `SigDecl`/`Decl` get `name_spans` + `end`, `Func`/`Macro` `name_span` + `end`, `Assert` `name_span` (opt) + `end`, `Command` `keyword_span` + `end`. Rust `loc` unchanged (CLI error positions). 2 unit tests `spans_*` check addressBook1-style ranges.

Score: lsp init 199/199 | symbols 0/199 | commands 0/597 | diagnostics 0/1933 | hover 1345/4444 (lsp gate exit 0, no regressions; numbers unchanged, no update-best needed). CLI gate exit 0; viz gate exit 0; XML gate exit 0; cargo test green.

Next: G5.4c `getCompModuleForFileUri` + documentSymbol + codeLens + commands (needs resolution mode 2 in alloy-core first if a session needs it).



## 2026-12-02 G5.4c-1 — documentSymbol (alloy-lsp symbols.rs, parser.rs)

`textDocument/documentSymbol` = `moduleSymbols` of the root module (commands, sigs, fields, funcs, asserts, macros; Java order and kinds). Parser: `Command.start` (label), `Command.end` excludes `expect`, `SigDecl.end` includes the appended fact. Unit test `symbols_order_kinds_and_ranges`.

Score: symbols 129/199 full (was 0); quick 15/20. LSP gate exit 0 (no regressions); CLI gate exit 0; viz gate exit 0; XML gate 215/215; cargo test green (one pre-existing unused-Result warning in alloy-viz/relayout.rs:266).

Next: G5.4c-2 codeLens + documentLink + ListAlloyCommands (commands category); then the `Univ`/`Default` implicit sigs in symbols.



## 2026-12-02 G5.4c-2 — codeLens, documentLink, ListAlloyCommands (alloy-lsp commands.rs, server.rs, symbols.rs)

`commands.rs` = `getCommands` over root commands + the implicit `Default` command of a command-less module (`addDefaultCommand`); `codeLens`/`documentLink`/`alloy/commandsListResult` wired in `server.rs`. `symbols::range` now `pub(crate)`. 3 unit tests (`lenses_links_and_list_match_java_shapes`, gson/uri helpers).

Score: commands 525/597 -> 576/597 (symbols 129/199 unchanged, quick 15/20 unchanged; lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz gate exit 0; XML gate 215/215; cargo test green.

Next: G5.4c-0 leftovers (resolution mode 2 in alloy-core for `integer`/`basic-auth`; `Univ` implicit sig in symbols), then G5.4d diagnostics.



## 2026-12-02 G5.4c-0 — module cache, parse-error diagnostics, Univ symbol (alloy-lsp server.rs, symbols.rs)

`Server::comp_module(uri)` ports `getCompModuleForFileUri`: one cached module (failed parse cached without moving `cache_uri`), `publishDiagnostics` on any parse error (range = error token, severity 1), empty publish after a fixed syntax error, cache reset on didChange/didSave-with-text. `Univ` symbol for modules with no sig declarations (Java quirk, `unknown_pos_uri`).

Score: symbols 129/199 -> 139/199; diagnostics notes-length failures 144 -> 74 in quick (messages now the only diff for syntax errors); commands 576/597; LSP gate exit 0 (lsp_best.json updated); CLI gate exit 0; viz gate exit 0; XML gate 215/215; cargo test green, no new warnings.

Next: G5.4k CUP expected-token text is the blocker for diagnostics (0/1933); otherwise G5.4e definition/hover (`find(pos)` needs expression spans).



## 2026-12-02 G5.4d-1 — hover/definition/references/rename run getCompModuleForFileUri (alloy-lsp server.rs)

`module_side_effects` (hover, definition), `references`/`rename` answer null + `window/showMessage` warning on a parse error (Java `catch (Err)`); answers themselves still TODO (G5.4e-g, G5.4f).

Score: diagnostics notes-length failures 74 -> 0 (only CUP message text left, 108 steps = G5.4k); hover 130/408, definition 130/408 on quick (unchanged, no regressions in lsp gate, lsp gate exit 0). LSP gate exit 0; CLI gate exit 0; viz gate exit 0; XML gate 215/215; cargo test green; no new warnings.

Next: G5.4e definition (`CompModule.find(pos)` over `visitExpressionsResilient`, needs expression spans in alloy-core).



## 2026-12-02 G5.4e-0 — expression spans + name lookup (alloy-core syntax.rs, parser.rs, loader.rs)

`Expr.span` (primary expressions get the exact end from `prev_end`); `syntax::name_at(module, pos)` = innermost `Name` containing the position, walking every expression container. Unit test `name_at_finds_innermost_name_span`.

Score: unchanged — lsp quick 15/20 symbols 17/20 commands 57/60 hover 130/408 definition 130/408 (no judged category moves; this is the prerequisite for G5.4e-1/-2).

Gates: LSP exit 0; CLI exit 0; viz 849/849 exit 0; XML 215/215 exit 0; cargo test green (one flaky gui_macros test seen once, passes on reruns).

Next: G5.4e-1 link a name reference to its declaration (sema), then G5.4e-2 definition answer.



## 2026-12-02 G5.4e-1 — name -> declaration (alloy-core resolve.rs)

`resolve::resolve_at(module, pos)`: innermost Name at pos, scope-aware (locals from quantifiers/comprehensions/let/params shadow root-module sigs, fields, funs, preds, macros, asserts; `this/` and `@` stripped; qualified names unresolved). Returns kind + name span. 2 unit tests.

Score: unchanged (lsp quick definition 130/408, hover 130/408). LSP gate exit 0 (no regressions); CLI gate exit 0; viz gate exit 0; XML gate exit 0; cargo build/test green, no new warnings.

Next: G5.4e-2 definition answer (`getCurrentWordSelectionAsPos` -> resolve_at -> Location; check Java target range vs golden first).



## 2026-12-02 G5.4e-2 — textDocument/definition (alloy-lsp definition.rs, alloy-core resolve.rs, parser.rs)

`definition.rs`: Java word selection (`selection_anchor`, UTF-16 units, `inWord`) then `resolve_at` -> declaration range (`Resolved.decl_span`: sig name..`}`, field decl, fun/pred/assert/macro keyword..end). Parser: exact `sig_ref` spans, `Command.target_span`, `TypeScope.sig_span`. Java quirks mirrored: `open` args, macro bodies/invocations, sig on the left of `<:` get no answer.

Score: definition 130/408 quick -> full 3942/4444 (lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz 849/849 exit 0; XML 215/215 exit 0; cargo test green (pre-existing unused-Result warning in alloy-viz).

Next: G5.4e-3 definition into opened library modules (filePathResolved/file URIs), biggest remaining definition failure.



## 2026-12-02 G5.4d-2 — CUP-format syntax messages (alloy-core parser.rs)

`cup_syntax_message` + `cup_name` + `err_expected`: `expect(t)` and the NAME/NUMBER sites now say "There are N possible tokens that can appear here:

<sorted names>" like `Alloy.cup` `report_error`. Only the parser's own expectation set is listed (not CUP's LALR set).

Score: diagnostics 0/185 -> 60/185 quick (diag_exact still 0; exact lists = G5.4k). Generic `err(msg)` sites keep the old text.

Next: G5.4d-3 (missing publishes, models Rust accepts that Java rejects), or extend `err_expected` to the generic sites.



## 2026-12-02 G5.4d-3 — resolution errors at LSP load (alloy-lsp server.rs)

`comp_module` now also runs `alloy_core::sema::build` after parsing (Java `CompUtil.parseEverything` -> `CompModule.resolveAll`) and treats a `Type` error as the load error (cached, published, `latestFileUrisWithSyntaxError` untouched). Unknown names (`The name "X" cannot be found.`) now publish like Java and codeLens/symbols answer as Java does.

Score: quick diagnostics 60 -> 136/185 (diag_exact 0 -> 76/185); full LSP run diagnostics 1368/1933, hover/definition unchanged (3942/4444 definition). lsp_best.json updated. LSP gate exit 0, CLI gate exit 0, viz gate exit 0, XML gate exit 0, alloy-lsp tests green.

Next: G5.4d leftovers (generic `err(msg)` syntax messages need the CUP token lists; `sequniv` uri quirk), then G5.4e-3 definition into opened modules.



## 2026-12-02 G5.4f-1 — hover for sig references (alloy-lsp hover.rs, alloy-core resolve.rs)

`hover.rs`: `resolve_at` -> sig -> `Sig.explain()` text for field-less sigs (`abstract`/`lone`/`one`/`some` + `sig <name>`), markdown "```\n...\n```". Tests `hover_explains_plain_and_multiplicity_sigs`.

Score: hover quick 130 -> 150/408; full LSP hover 1345 -> 1713/4444; definition/diagnostics unchanged. lsp_best.json updated.

Gates: LSP exit 0, CLI exit 0, viz 849/849 exit 0, XML 215/215 exit 0, cargo test green, build warning-free.

Next: G5.4f-2 hover for sigs with fields and fields/funs (type printing via Type.join), then G5.4d leftovers (blocked on CUP tables, G5.4k).



## 2026-12-02 G5.4d-4 — generic syntax errors in CUP format (alloy-core parser.rs)

`expected 'sig'`, `expected expression`, `expected '|' or '{'`, quantifier and `/` name sites now call `err_expected` with honest token sets (`SIG_START`, `EXPR_START`), so diagnostics read "There are N possible tokens that can appear here:" like Java.

Score: diagnostics 136 -> 181/185 quick (diag_exact 76 -> 88/185); full diagnostics 1905/1933; hover/definition unchanged. LSP gate exit 0; CLI gate exit 0; viz 849/849 exit 0; XML 215/215 exit 0; cargo test green. lsp_best.json updated.

Next: G5.4e-3 definition into opened library modules (largest definition failure), or G5.4g references.



## 2026-12-02 G5.4e-3 — definition into opened modules (alloy-core resolve.rs, alloy-lsp definition.rs)

`resolve_in_world(modules, root, pos)`: root declarations, then direct opens (explicit before implicit `util/integer`); `alias/name` resolves inside the module opened as `alias`. Answer uri = declaring module: root keeps the request uri, embedded `models/...` written under `<temp>/alloy-tmp/`, sibling files by path.

Score: definition quick 350 -> 378/408; full 3942 -> 4102/4444 (lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz 849/849 exit 0; XML 215/215 exit 0; cargo test green.

Next: G5.4e-3b module header parameter spans (`Data` in `checkFixedSize [Addr, Data]`), then G5.4e-3c (`open` path word quirk) or G5.4g references.



## 2026-12-02 G5.4e-3b — definition on module header parameters (alloy-core parser.rs/resolve.rs)

`ModuleHeader.param_spans` recorded in `module_header`; root-module header params (`module m [A, B]`) are `Sig` globals whose name span is the decl (Java: param is a sig of root scope). Opened modules' params are not in scope (`is_root` flag).

Score: definition quick 378 -> 380/408; full 4102 -> 4151/4444 (lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz 849/849 exit 0; XML 215/215 exit 0; cargo test green.

Next: G5.4e-3c (`open util/ordering` path-word quirk), or G5.4e-4 / G5.4g references.



## 2026-12-02 G5.4e-3c — open path words in definition (no commit, reverted)

Java answers `open` path words with the opened file at 0:0-0:1 (ringlead: definition 24/24 quick). But checkFixedSize's second open answers nothing, and single-open variants depend on the rest of the file, so the naive rule (full definition 4151 -> 4192) regresses checkFixedSize#34 and fails the LSP gate. Code reverted; evidence + next step in loop/NOTES.md (LSP).

Score unchanged: definition quick 380/408 (lsp_best.json untouched). Next: find Java's rule in CompUtil.parseEverything's open loop, or move to G5.4e-4 / G5.4g.



## 2026-12-02 G5.4e-3c — re-read of the open path-word quirk (no commit, no code change)

Read Java `CompModule.visitExpressionsResilient`/`find`, `CompUtil.parseRecursively` (setResolvedFilePath) and `addOpen` alias keying; ruled out sig-visit exception and duplicate aliases as causes (details in loop/NOTES.md LSP).

Score unchanged: definition quick 380/408, full 4151/4444. lsp_best.json untouched.

Next: scratch Java probe of `CompModule.find` on checkFixedSize line 3 (tmp/, not harness), then the naive rule or G5.4e-4.



## 2026-12-02 G5.4f-2 — hover for sigs with fields (alloy-lsp hover.rs, alloy-core jtype.rs)

`Sig.explain` now prints ` {

 name : type,

}` per field; the type is `Type.join(sig type, field type)` printed with `Type.fold` + `toString`, `this/` stripped (`jtype.rs` `field_join_text`, `Hier::fold`). The model is rebuilt by `sema::build` only for sigs that have fields.

Score: hover quick 150 -> 191/408; full 1713 -> 2129/4444 (lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz 849/849 exit 0; XML 215/215 exit 0; cargo test green.

Next: G5.4f-3 fields / funs / asserts hover (`Field.explain`, `Func.explain`), then G5.4g references.



## 2026-12-02 G5.4f-3 — hover for root pred/fun/assert (alloy-core jtype.rs/resolve.rs, alloy-lsp hover.rs)

`Func.explain` (`func_explain_text`: head, `[ name : {type} ]` params, ` ⟶ {type}` ret) and `Assert.explain` (`assert <name>`) for root-module declarations, reached via `run`/`check`/references.

Score: hover quick 191 -> 214/408; full 2129 -> 2368/4444 (lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz 849/849 exit 0; XML 215/215 exit 0; cargo test green.

Next: G5.4f variables (`ExprVar.explain`: `Name : n`, 1916 hover failures are mostly these and fields), or G5.4g references.



## 2026-12-02 G5.4f-4 — hover for root-module variables (alloy-core sema.rs/jtype.rs, alloy-lsp hover.rs)

`ExprVar.explain` for quantifier, comprehension and parameter variables: `Util.tailThis(Type.explain()) + " : " + label`, type = the declared bound (`LocalDecl` recorded for module 0 in `sema.rs`).

Score: hover quick 214 -> 311/408; full 2368 -> 3280/4444 (lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz 849/849 exit 0; XML 215/215 exit 0; cargo test green (one known flaky gui_macros test, passed on rerun).

Next: G5.4f fields (`Field.explain`, the largest hover gap: `addr : Book->Name->Addr`), then `let` variables/macros, or G5.4g references.

## 2026-12-02 G5.4f-5 — hover for root-module fields (alloy-core resolve.rs/jtype.rs, alloy-lsp hover.rs)

`Field.explain`: `private ` prefix, field name, ` : `, then the field's full type (owner sig first) via `Hier::explain`, `this/` stripped.

Score: hover quick 311 -> 341/408; full 3280 -> 3816/4444 (lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz 849/849 exit 0; XML 215/215 exit 0; cargo test green.

Next: G5.4f `let` variables / macros / opened-module hovers, or G5.4g references.



## 2026-12-02 G5.4f-6 — hover for sigs of opened modules (alloy-lsp hover.rs, alloy-core resolve_in_world)

Hover now resolves through the opens (`resolve_in_world`); a sig from an opened module explains as `sig amemory/Memory { data : {Addr->Data} }`.

Score: hover quick 341 -> 353/408; full 3816 -> 3855/4444 (lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz 849/849 exit 0; XML 215/215 exit 0; cargo test green.

Next: opened-module fields/preds (`pred amemory/init`), header-param sigs (`sig Data`), or G5.4g references.



## 2026-12-02 G5.4f-7 — hover for opened-module preds, header-param sigs, let variables (alloy-lsp hover.rs, alloy-core sema.rs)

`func_hover` takes the module index (`pred amemory/init [ m : {amemory/Memory} ]`), header params explain as `sig Data`, let binds are recorded as `LocalDecl` (type = bound expr) so `Process : readable` answers.

Score: hover quick 353 -> 376/408; full 4019 -> 4039/4444 (lsp_best.json updated, definition unchanged 4151). LSP gate exit 0; CLI gate exit 0; viz 0; XML 0; cargo test green.

Next: G5.4g references/rename (largest quick gap: references 17/80, rename 0/80), or the open-path `ModuleReference` quirk (G5.4e-3c) for hover/definition.



## 2026-12-02 G5.4g-1 — same-file references (alloy-core resolve.rs, alloy-lsp references.rs)

`all_name_refs` walks every name occurrence of the root module (Walker collect mode); targets are a use's resolution, a sig/field/fun name (`decl_name_at`) or a local decl (`local_decl_at`); the target declaration span is listed first, then each use.

Score: references quick 17 -> 68/80; full 4151 -> 657/794 (lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz 0; XML 0; cargo test green.

Next: G5.4g-2 sibling files / library targets (7 steps), then rename (G5.4g-3).



## 2026-12-02 G5.4f-8 — hover for let variables whose bound uses enclosing variables (alloy-core jtype.rs)

`local_explain_text` now types every earlier `LocalDecl` before the target (a bound like `s.buffer[p.~rightNeighbor]` inside `pred VT2Helper[p, s]` had no env, so it answered null).

Score: hover quick 376 -> 380/408; full 4039 -> 4136/4444 (lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz 0; XML 0; cargo test green.

Next: G5.4g-2 sibling-file references, or G5.4f `ModuleReference` (open path words; see NOTES G5.4e-3c).



## 2026-12-02 G5.4g-3 — rename, single file (alloy-lsp rename.rs, references.rs find_target, server.rs)

`rename.rs`: distinct uses of the target in source order, then the target's name (Java `labelPos`); `Err` (no name at the position) = Java NPE = -32603 `Internal error.`; multi-name field label = the decl's last name (Java `find` quirk).

Score: rename quick 0 -> 69/80; full 0 -> 676/794 (lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz/XML gates: see commit message. cargo test -p alloytools-rs-lsp green (16).

Next: G5.4g-2 sibling-file references/rename (checkFixedSize#61 abstractMemory.als), or G5.4f leftovers (macros, ModuleReference, ExprConstant).



## 2026-12-02 G5.4g-2 — sibling-file references and rename (alloy-lsp server.rs, references.rs, rename.rs, definition.rs)

Java `findAllReferencesGlobally` over the directory: each `.als`/Alloy `.md` file goes through `comp_module`; a target matches by file key + declaration span; library targets use Java's `posToLocation` uri.

Score: references quick 68 -> 71/80, rename quick 69 -> 72/80; full references 657 -> 674/794, rename 676 -> 691/794 (lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz 849/849 exit 0; XML 215/215 exit 0; cargo test -p alloytools-rs-lsp 17 green.

Next: G5.4g-4 handshake visit order (1 step), then `module`/`open` path-word targets (syncimpl#55 expects sync.als 0:0-0:1), or G5.4h workspace/symbol.





## 2026-12-02 G5.4f-9 — hover + definition on library `open` path words (alloy-core resolve.rs open_target_at, alloy-lsp hover.rs, definition.rs)

Java `ModuleReference`: hover `module \$alloy4$\models\util\ordering.als`, definition the file at 0:0-0:1; `Open.name_span` added to the AST.

Score: hover quick 380 -> 383/408, definition quick 380 -> 383/408; full hover 4172/4444, definition 4187/4444 (lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz 0; XML 0; cargo test green.

Next: sibling-file open words (Java `find` quirk, NOTES LSP G5.4f-9), or G5.4g-4 handshake visit order.



## 2026-12-02 G5.4g-4 — Java visit order for multi-name sigs (alloy-core resolve.rs Walker::paragraph)

`sig A, B extends C {..} {..}` shares parents, fields and the appended fact across its names; Java visits them once per Sig, so each use there is listed once per name (handshake#58).

Score: references quick 72 -> 73/80; full 674 -> 686/794 (lsp_best.json updated). LSP gate exit 0; CLI gate exit 0; viz 849/849 exit 0; XML 215/215 exit 0; cargo test alloy-core 17 green.

Next: G5.4h workspace/symbol (5/199 full), or the sibling-file open words (NOTES LSP G5.4f-9).



## 2026-12-02 G5.4f-10 — let variables inside appended sig facts (alloy-core jtype.rs local_explain_text)

Each sig fact is `all this: Sig | body`; a let bound such as `room.currentKey` starts from `this`, so its type is now bound before typing (hotel3 hover).

Score: hover full 4172 -> 4179/4444 (lsp_best.json updated; the 112-step first-diff bucket was mostly the sibling-file quirk, not this). LSP gate exit 0; CLI gate exit 0; viz 0; XML 0; cargo test green.

Next: sibling-file open-word hover (`module <root>\...`, checkCache#8, 105 steps) needs the G5.4e-3c rule (NOTES LSP G5.4f-11, reverted this iteration); or G5.4h workspace/symbol.



## 2026-12-02 G5.4h — workspace/symbol (alloy-lsp server.rs workspace_symbol, symbols.rs, alloy-core parser.rs java_end)

Java `folderSymbols`: each directory `.als`/Alloy `.md` file through the checked loader; open documents by path; name filter lower-case contains. moduleSymbols gained the anonymous `run$N`/`check$N`, header-param sigs, `assert$N`; `$$Default` only in the folder (mode-1) load and `Univ` only in the document (mode-2) load; decl end excludes a paren group's `)`.

Score: workspace quick 1 -> 20/20, full 5 -> 178/199; symbols quick 17 -> 19/20, full 161/199; definition full 4187 -> 4202 (lsp_best.json updated). LSP gate exit 0; CLI gate 0; viz 0; XML 0; cargo test green, no warnings.

Next: G5.4i execute (0/186, every session times out waiting for RunCompleted), then symbols/workspace leftovers (opened modules, `keySet` qualified names in file_system#63).



## 2026-12-02 G5.4i — execute (alloy-lsp execute.rs, server.rs handle/do_run, alloy-translate Solution.bitwidth/maxseq)

Java `doRun` + `SimpleTask1.run` messages: Starting, Executing "<cmd>", translate (Solver/Bitwidth/MaxSeq/SkolemDepth/Symmetry), solve stats, Writing XML, sat/unsat result + ms, RunCompleted, publish clean-up; response is sent before the run.

Score: execute quick 0 -> 16/18, full 0 -> 168/186 (lsp_best.json updated). LSP gate 0; CLI gate 0; viz 849/849 ok, no regression; XML 215/215 exit 0; cargo test lsp 21 + translate 45 green.

Next: G5.4i-2 (stats of trivial translations, 6 steps), then the publish leftovers (boolean#78 uri, p300-hotel#78) or the warnings bundle (lists#78).



## 2026-12-02 G5.4i-2 — stats of constant-folded translations (no commit)

Analysed `extra/book/appendixA/tree#36`: Java's non-trivial Kodkod CNF prints `N clauses.`; Rust's folded circuit reports 0 clauses. No code change: a placeholder count would be faking the output.

Score unchanged: execute quick 16/18 (lsp_best.json untouched); no code changed, so no gate rerun needed for this iteration.

Next: G5.4i publish leftovers (boolean#78 library uri, p300-hotel#78) or the warnings bundle (lists#78); NOTES LSP G5.4i-2.





GOAL REACHED

## 2026-12-02 G5.5d — viz perf goal check (no code change)

Two full `--perf` runs: perf 837/849 and 833/849  time: rust 976-979 ms vs java 1127 ms (-13%); stages rust/java: model 712/745, graph 126/92, layout 109/222, draw 25/65. viz gate exit 0 (849/849 x4).

Remaining fails are 0.5-2 ms cases dominated by model stage (xml parse) and graph; optional polish only.



## 2026-12-02 G5.4l — symbols gap (alloy-lsp symbols.rs, alloy-core syntax.rs/parser.rs EnumDecl spans + Decl.disj_loc)

`$$Default` listed in both loads (Java `addDefaultCommand`); enums as `Enum`/`EnumMember` in declaration order; receiver funs keep the bare name; a leading `disj` starts a multi-name field span.

Score: symbols full 161 -> 190/199, workspace 178 -> 199/199 (lsp_best.json updated). LSP gate 0; CLI gate 0; viz 849/849 exit 0; XML 215/215 exit 0; cargo build no warnings, cargo test green.

Next: GOAL still open. Largest gaps: references 687/794 and rename 691/794 (need +68/+64), hover 4179 and definition 4202 (need +43/+20), execute 168/186 (+9). Start with references (NOTES LSP: `module`/`open` path-word targets, G5.4g-4 done).



## 2026-12-02 G5.4e-4 — integer model ambiguity probe (no commit of code)

Quick scoreboard unchanged: hover 383/408, definition 383/408, references 73/80, rename 72/80, execute 16/18 (no code changed).

Cause of the integer hover/definition diffs: Java's ambiguity error sits at `prev` 97:44 and Rust flags `~next` 94 (no position). Java's rule for `~next` in util/integer is not understood yet (NOTES LSP G5.4e-4 probe).

Next: one Java probe with `module util/integer` header in a tiny model, then give `shadowed_uses` a Pos and match Java's order.



## 2026-12-02 G5.4e-4 — integer ambiguity probe 2 (no commit of code)

Java's reported ambiguity site for `models/utilities/types/integer` depends on unrelated declarations (drop `int2elem/elem2int` -> flags 97:44; drop `max:one/min:one` -> flags 94-ish `~next`); no local rule found, so no code change.

Score unchanged: quick hover 383/408, definition 383/408, references 73/80, rename 72/80, execute 16/18, diag_exact 88/185 (lsp_best.json untouched).

Next: G5.4e-4 probe 3 (rename `max`/`min` in the full file to test a container-order hypothesis), or G5.4e-3c open-word quirk.



## 2026-12-02 G5.4m — resolution mode 2 (split only, no code)

Quick scoreboard unchanged: hover 383/408, definition 383/408, references 73/80, rename 74/80, execute 16/18; lsp_best.json untouched.

Read Java `CompModule.populate` mode-2 candidate rules; alloy-core has no mode switch, so G5.4m is split into m-0 (probe) .. m-3 in TASKS_GUI.md (facts in NOTES LSP).

Next: G5.4m-0 (map Rust name resolution in sema.rs/resolve.rs), then m-1 field candidates.



## 2026-12-02 G5.4m-0 — resolution mode 2 name-resolution map (probe, no code, no commit of code)

Mapped the two resolvers: `resolve.rs` (surface finder, single candidate) and `sema.rs` `lookup_any`/`field_ref` (typed, has `Choice` penalty + `set_operand_names` ambiguity path). Written to NOTES LSP G5.4m-0.

Score unchanged (no code): lsp_best.json untouched; quick hover 383/408, definition 383/408, references 73/80, rename 74/80, execute 16/18.

Next: G5.4m-1 — `resolution_mode` option in `loader.rs` (LSP passes 2) + field candidates in `sema.rs` `lookup_any`/`field_ref`.



## 2026-12-02 G5.4m-1 — resolution mode 2 for sig facts (alloy-core sema.rs/jtype.rs, alloy-lsp)

`sema::build_with_mode(mods, 2)` in the LSP (server + hover; workspace/symbol stays 1 like Java folderSymbols). Mode-2 fields: owner overlaps `this` -> `this.f`, else plain, no penalty; ambiguity text gets Java's leading newline and `field S <: this.f` reasons.

Score: full hover 4179 -> 4203, definition 4202 -> 4226, symbols 190 -> 191 (lsp_best.json updated); basic-auth fully passes. Gates: LSP 0, CLI 0, viz 849/849 exit 0, XML 215/215 exit 0, cargo test green.

Next: G5.4m-1b (java-map pred receiver: plain + join candidates, NOTES LSP).



## 2026-12-02 G5.4m-1b — receiver-body resolution mode 2 (alloy-core sema.rs)

`recv_sig` marks a function with a receiver (`pred Map.isEmpty`); an overlapping field there yields `this.f` AND plain `f` (Java rootsig == null). java-map hover/definition 24/24.

Score: full hover 4203 -> 4227/4444, definition 4226 -> 4250/4444 (lsp_best.json updated). LSP gate 0; CLI gate 0; viz gate 0; XML gate 0; cargo test green, no build warnings.

Known gap (NOTES LSP): ambiguity errors run after the whole build, so an earlier "cannot be found" wins (java-map appended fact, diagnostics 21 steps).

Next: G5.4m-2 fun/pred candidates for mode 2 (`pred this.f` + integer `fun this/prev` vs `fun integer/prev`).



## 2026-12-02 G5.4m-2 — mode-2 fun/pred `this.f` candidates (alloy-core sema.rs)

Bare one-parameter fun/pred in a sig body/fact/receiver body -> `f[this]` when the first parameter overlaps `this` (Java populate, resolution 2); enclosing fun excluded (`cur_func`).

Scores unchanged: quick hover 383/408, definition 383/408, references 73/80, rename 74/80, execute 16/18; full hover 4227/4444, definition 4250/4444 (lsp_best.json untouched). Gates: LSP 0, CLI 0, viz 0, XML 0; cargo test green (new unit test).

Next: G5.4m-3 alias check for `natural` 21:9 ("You cannot import two different modules using the same alias.").



## 2026-12-02 G5.4m-3 — alias clash span + parse-time order (alloy-core parser.rs/loader.rs/error.rs, alloy-lsp server.rs)

`open ... as integer` clash now has Java's span (`Open.end`, `AlloyError.end`) and beats a later syntax error (`parse_module`). natural 82/82 ok.

Scores (full, lsp_best.json updated): hover 4227 -> 4251/4444, definition 4250 -> 4274/4444, diagnostics 1917/1933; references 705/794, rename 740/794, execute 168/186 (goal not met).

Gates: LSP 0, CLI 0, viz 0, XML 0; cargo test green (new unit test `integer_alias_clash_wins_over_a_later_syntax_error`).

Next: G5.4e-3c open-word quirk (`util` path word) or the references/rename gap; pick the largest bucket with `check_lsp.py --cat references`.



## 2026-12-02 G5.4e-4 — integer ambiguity root cause lead (analysis only, no code) (no commit of code)

Quick scores unchanged: hover 383/408, definition 383/408, references 73/80, rename 74/80, execute 16/18, diag_exact 88/185.

Found in Java: `resolveAll` collects all body errors in a `JoinableList` and throws `pick()` = root item (odd-position error), not the first; written to NOTES LSP "G5.4e-4 lead".

Next: count Java's per-body ambiguity errors for `models/utilities/types/integer` and verify the odd-position rule before porting `check_identical_overloads` with Pos.



## 2026-12-02 G5.4m-4 — integer ambiguity order lead (no code) (no commit of code)

Scores unchanged: integer quick 0/76 steps (hover 0/24, definition 0/24, references 0/4, rename 0/4); no code change, lsp_best.json untouched.

Found in Java: `resolveFuncBody` walks `funcs` grouped by name in first-occurrence order (`max` group before `prev`), so the ambiguity list is [prev97, ~next94] and the odd-position pick gives 97:44; written to NOTES LSP 'G5.4m-4 lead'.

Next: test the parity rule with an AlloyOracle probe (replace `min` body at line 100 by `none`), then port per-body ambiguity errors with Pos in funcs-map order.



## 2026-12-02 G5.4m-4 — integer ambiguity: first use in funcs-map order + Pos (alloy-core sema.rs)

Model.shadowed_uses -> `ShadowedUse{group,pos,owner}` recorded in `name()` (both paths); `check_identical_overloads` picks the first use in Java's funcs-map order (name groups by first occurrence); message gets Java's leading "\n". Probes (AlloyOracle tmp/p1..p3) confirm the order rule.

Scores full (lsp_best.json updated): hover 4251 -> 4275/4444, definition 4274 -> 4298/4444, references 705 -> 709/794, rename 740 -> 759/794; quick hover 407/408, definition 407/408, commands 60/60, symbols 20/20.

Gates: LSP 0, CLI 0, viz 0, XML 0; cargo test green.

Next: G5.4m-5 `seqrel` 96:7 typecheck message (LSP 95:6), then m-6 `sequence` 125:18.



## 2026-12-02 G5.4m-5 — seqrel typecheck lead (no code) (no commit of code)

Scores unchanged: quick hover 407/408, definition 407/408, references 77/80, rename 78/80, diagnostics 182/185.

Found: Rust's seqrel ambiguity is a sibling-file (integer.als) error published under seqrel; Java's real error is a `let` EMPTY-type error that only appears in the real folder (the tmp copy has no error), so sibling lookup is the first suspect.

Next: G5.4m-5b compare `alloy_core::loader` module lookup with Java `CompUtil` for `util/integer` from a folder with sibling files; then the let EMPTY error.



## 2026-12-02 G5.4m-5 — opened-module params are not public names (alloy-core sema.rs collect_public)

Java `getRawNQS` exports only sigs/funcs of an opened module; Rust also exported its PARAMs, so a sibling `util/ordering[SeqIdx]` made `elem` ambiguous in seqrel. Fixed: the folder copy with ordering.als now solves like Java.

Scores full (lsp_best.json updated): hover 4275/4444, definition 4298/4444, references 709/794, rename 759/794, diagnostics 1918/1933, execute 168/186; quick unchanged except diagnostics 182/185.

Gates: LSP 0, CLI 0, viz 0, XML 0; cargo test green.

Next: G5.4m-5c (NOTES 'G5.4m-5c'): seqrel 96:7 is Java's EMPTY-let error from two util/integer instances; Rust reports integer prev ambiguity first.



## 2026-12-02 G5.4g-5 — open path-word references + enum values (alloy-lsp references.rs/server.rs, alloy-core resolve.rs/parser.rs)

Scores full (lsp_best.json updated): references 709 -> 744/794, definition 4298 -> 4321/4444, rename 759, hover 4275/4444, diagnostics 1918/1933; quick references 80/80.

Gates: LSP 0, CLI 0, viz 0, XML 0; cargo test green (new unit test `enum_values_resolve_to_their_atom_declaration`).

Next: references left = `boolean`/`sequniv` diagnostics side effects (24+4 steps) and `fixedSizeMemory` order (6); then rename `tube`/`trash` library uri keys; execute 168/186 (stats, G5.4i-2 blocked).




## 2026-12-02 G5.4m-6 — `sequence` 124:17 traced; split into 6a/6b (no code) (no commit of code)
Scores unchanged: quick hover 407/408, definition 407/408, references 80/80, rename 78/80, diagnostics 182/185, diag_exact 89/185.
Found: Java keeps both `pred this/add` and `fun integer/add` as bad calls (CompModule.populate); Rust's `func_cands` drops the wrong-arity one and check_calls has no position. Diagnostics messages are compared exactly, so both the span and the full text are needed.
Next: G5.4m-6a (wrong-arity candidates + error span), then m-6b (ExprBadCall text), NOTES LSP 'G5.4m-6'.

## 2026-12-02 G5.4i-3 — sibling/published uri forms + Java HashSet clear order (alloy-lsp uri.rs, server.rs, jset.rs)
Sibling parses (references/rename folder scan) use Java's `File.toURI()` form for `getCompModuleForFileUri`; error publishes use the error file's `filePathToUri`; `published_uris` is a Java HashSet iteration-order model (`jset.rs`). (b) temporal already passes.
Scores full (lsp_best.json updated): execute 168 -> 176/186 (goal needs 177), other categories unchanged (references 744, rename 759, hover 4275, definition 4321, diagnostics 1918).
Gates: LSP 0, CLI 0, viz 0, XML 0; cargo test green.
Next: G5.4i-3c (tree trivial-translation CNF counts) or G5.4i-3d (p300 set), then the rest of the execute goal (+1 step).

## 2026-12-02 G5.4m-6a/6b — scoped, no code (no commit of code)
Scores unchanged (no code change). First unchecked task G5.4i-3c is a Kodkod-size port (same blocker as i-2); not started.
Found: m-6a alone scores 0 because `sequence` diagnostics compare the full ExprBadCall text exactly; 6a+6b must land together.
Next: probe Java's exact ExprBadCall text on a reduced 2-choice model under tmp/, then port Expr/Type printers + wrong-arity candidates (NOTES LSP 'G5.4m-6a/6b scoping').


## 2026-12-02 G5.4i-3b — temporal solve line prefix `startStep..seenStep steps.` (alloy-lsp execute.rs, alloy-translate seen_step)
Scores full (lsp_best.json updated): execute 176 -> 180/186; other categories unchanged (hover 4275, definition 4321, references 744, rename 759, diagnostics 1918, diag_exact 955).
Gates: LSP 0, CLI 0, viz 0, XML 0; cargo test green. GOAL not reached: references 744/794 and rename 759/794 are below 95%.
Next: G5.4i-3c (tree#36 trivial translation CNF counts; Kodkod-size port) or G5.4i-3d (p300-hotel syntax-error uri in the clear-on-done set).

## 2026-12-02 G5.4i-3d — investigated, blocked by the golden (no code) (no commit of code)
Scores unchanged (lsp p300-hotel execute 1/2; full run not repeated, no code changed).
Found: golden p300-hotel#78 has no trailing clear publish; live Java 6.2.0 replay emits one (twice); 184/186 other goldens do. Logged under NOTES 'HARNESS ISSUES'.
Next: G5.4i-3c (tree#36, real CNF counts for a trivial translation, Kodkod-size port) or G5.4m-6a/6b (ExprBadCall text probe first, NOTES 'G5.4m-6a/6b scoping').

## 2026-12-02 G5.4g-6 (part 1) — sibling error publish uses the Paths uri (alloy-lsp server.rs)
Fallback for an error without a file name: `path_to_uri(parsed file)` instead of the File-form uri; stored set unchanged.
Scores unchanged: lsp full references 744/794, rename 759/794, execute 180/186 (no step flipped yet: the range/text of the sequence error is still wrong).
Gates: LSP 0, CLI 0, viz 0, XML 0; cargo test green.
Next: G5.4m-6a/6b (wrong-arity candidates, ExprBadCall text), then G5.4g-6b.

## 2026-12-02 G5.4m-6a/6b — split again, no code (no commit of code)
Scores unchanged: references 744/794 (sequence#55 still fails on the ExprBadCall text), rename 759, execute 180/186.
Found: alloy-core has no Expr/Type printer; ExprBadCall text rules recorded in NOTES LSP 'G5.4m-6 iteration 3'.
Next: G5.4m-6p (probe the Java printing rules), then 6q (printer, unit tests), then 6r (wire-up, scores), then G5.4g-6b.

## 2026-12-02 G5.4m-6p — Java printing rules probed (no code, no score change)
Scores unchanged (lsp full: references 744/794, rename 759/794, execute 180/186).
Found: `this/inds[s]` is an ExprCall (`fun inds [s:Seq]`), `Int[1]` is CAST2SIGINT, Type prints `{label}`; full rules in NOTES LSP 'G5.4m-6p printing rules'.
Next: G5.4m-6q (alloy-core print.rs + unit tests), then G5.4m-6r (wire-up, ExprBadCall text, scores).

## 2026-12-02 G5.4m-6q — expression + type printer (alloy-core print.rs, no score change)
Scores unchanged: lsp full references 744/794, rename 759/794, execute 180/186 (no LSP code touched).
Gates: LSP 0, CLI 0, viz 0, XML 0; cargo test green (6 new print tests).
Next: G5.4m-6r (ExprBadCall text, wrong-arity candidates, merged error span), then G5.4g-6b.

## 2026-12-02 G5.4m-6r — split again, no code (no commit of code)
No code changed, so no full run. Measured `--filter sequence` only: 8/82 ok; sequence#55 still publishes 0:0-0:6 (Java 124:17 text missing).
Found: RExpr has no span; check_calls fail has pos None; func_cands drops the wrong-arity `pred this/add`.
Next: G5.4m-6r1 (span on the failing call), then 6r2 (keep bad candidates), then 6r3 (ExprBadCall text, the score step). NOTES LSP 'G5.4m-6r scoping'.

## 2026-12-02 G5.4m-6r1 — span on the failing call (alloy-core sema.rs/jtype.rs, enabling step)
sequence#55 range is now exactly Java's 124:17-124:29 (`RExpr::Call` carries `CallSpan`; Java rule probed live: name + all arg spans, no `]`). Scores unchanged (text still wrong): lsp references 744/794, rename 759/794, execute 180/186.
Gates: LSP 0, CLI 0, viz 0, XML 0; cargo test green.
Next: G5.4m-6r2 (keep wrong-arity `pred this/add` as a bad candidate in `func_cands`), then 6r3 (ExprBadCall text).

## 2026-12-02 G5.4m-6r2/6r3 — ExprBadCall text for all same-name functions (alloy-core sema.rs/jtype.rs)
sequence#55 text exact: sequence session hover/definition 24/24, references 4/4, rename 4/4.
Scores (full): references 748/794, rename 763/794, hover 4299/4444, definition 4345/4444, execute 180/186, workspace 199/199. Gates: LSP 0, CLI 0, viz 0, XML 0; cargo test green.
Next: G5.4g-6b (sibling error publish + sequence diagnostics #73 range), then remaining buckets (hover `module <root>` 82, execute 6).

GOAL REACHED
## 2026-12-02 G5.4m-5c — seqrel/integer errors in Java's order (alloy-core sema.rs/jtype.rs)
Full lsp: init 199/199 | symbols 197/199 | commands 597/597 | diagnostics 1921/1933 | hover 4347/4444 | definition 4393/4444 | references 772/794 | rename 771/794 | workspace 199/199 | execute 180/186.
Gates: LSP 0, CLI 0, viz 0, XML 0; cargo test green. Every category except diag_exact >= 95%.

## 2026-12-02 G5.4k-1 — CompSym token stream (alloy-core compsym.rs, enabling step)
Port of CompFilter (scanners A label rewrite, B NOT/arrow/fun-pred merges, C `- NUMBER`, outer NO2/ALL2/...); corpus test: all reference models Rust parses are accepted by `lalr::run`. No score change: lsp full unchanged (diag_exact 958/1933).
Gates: LSP 0, CLI 0, viz 0, XML 0. (Flaky unrelated: gui_macros `tuples_of_relation_function_match_its_sig_atoms` failed once in a full `cargo test`, passes alone.)
Next: G5.4k-2 (on a Rust syntax error run `lalr::run` over the stream; use its message + Java's position rule).

## 2026-12-02 G5.4k-2 — CUP message for syntax errors (alloy-core parser.rs `cup_refine`)
On a Rust syntax error at the token where `lalr::run` over `comp_sym_stream` fails, the message and span are Java's. Full lsp: diag_exact 958 -> 1921/1933 (other categories unchanged).
Gates: LSP 0, CLI 0, viz 0, XML 0; cargo test green. Next: the 12 remaining diag_exact steps (range line, e.g. java-map#73), then G5.4g-6b.

GOAL REACHED
## 2026-12-02 G5.4 phase 2 — verification only (no code)
Full lsp: init 199/199 | symbols 197/199 | commands 597/597 | diagnostics 1921/1933 | hover 4347/4444 | definition 4393/4444 | references 772/794 | rename 771/794 | workspace 199/199 | execute 180/186 | diag_exact 1921/1933 (>= 1837 goal; every category >= 95%).
`check_lsp.py` reports no regressions vs lsp_best.json. Leftovers (optional): hover `module <root>` 82, java-map#73 range 12, definition/rename ordering-library quirks.
