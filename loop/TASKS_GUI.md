# TASKS_GUI — Alloy GUI visualizer (Java) → Rust port

Work top to bottom, one `[ ]` per iteration; split big tasks when you start them. Judge:
`python harness/check_viz.py` (levels model ⊂ graph ⊂ layout, 789 cases; see `harness/SCHEMA_VIZ.md`).
Paths: `VIZ` = `reference/alloy-java/org.alloytools.alloy.application/src/main/java/edu/mit/csail/sdg/alloy4viz`,
`GR` = `.../sdg/alloy4graph`, `A4` = `reference/alloy-java/org.alloytools.alloy.core/src/main/java/edu/mit/csail/sdg/alloy4`.

## STATUS (2026-12-01) — 849/849 at all levels model, graph, layout and draw; XML gate 215/215 (G1–G3 done; G4.1d-b3/c left for the 3 unroll cases)

## G0 — Environment (done by the environment builder)
- [x] `VizOracle` (Java replay of the visualizer, synthetic font metric), 215 input XMLs, 789 goldens
      (deterministic: `gen_golden_viz.py --verify` 789/789), `check_viz.py`, `alloy-rs viz` stub, driver GUI gate

## G1 — Instance + theme model (level `model`)
- [x] G1.1 Create `crates/alloy-viz` (std only), add to the workspace + as a dependency of `alloy-cli`; port
      `A4/XMLNode.java` (656 lines: the tiny XML parser the visualizer uses — entities, attributes, children,
      error messages). Unit tests on the files in `harness/viz/inputs` (parse all 215 without error).
- [x] G1.2a `Util.slashComparator` (+ Java compareTo/compareToIgnoreCase), `AlloyType` (flags, compare, eq by name),
      `AlloyAtom` (compare incl. seq/Int-as-Int rule, no-theme `getVizName`). Theme branch of `getVizName` waits for G1.6.
- [x] G1.2b `AlloyElement`/`AlloyNodeElement` (as the `AlloyElement` enum), `AlloySet`, `AlloyRelation`, `AlloyTuple` (compareTo, toString, project).
- [x] G1.2c `AlloyModel` (hierarchy, `getSuperType`, sorted type/set/relation sets; `model.rs`).
- [x] G1.2d `AlloyInstance` (atom2sets, set2atoms, type2atoms, rel2tuples; `instance.rs`).
- [x] G1.3a `raw.rs`: XML side of `A4SolutionReader` (header attrs, sigs/fields/skolems/tuples per `<instance>` state,
      Java validation errors and order; no Sig/Expr objects).
- [x] G1.3b Object side (`solution.rs`, done): sig-atom closure over ancestors (`expr2ts`), sig/field id→object mapping, subset-sig parents,
      per-state `A4Solution`-like struct that `StaticInstanceReader` can consume.
- [x] G1.3 (rest; complete — all model cases pass) Instance side of the XML (what `StaticInstanceReader` gets from `A4SolutionReader.read`, CORE
      `translator/A4SolutionReader.java` 525 lines): sigs (`<sig>` id/parent/builtin/one/abstract/private/meta/var/enum,
      `<atom>`s per state), subset sigs (`<type ID>`), fields and skolems (`<types>` product types → `Type.fold()`
      lists of PrimSig columns, `<tuple>`s per state), atom names as Java prints them. Port only what the
      visualizer reads; no `Expr` evaluator: compute `sig minus children` and `expr ∩ (T1->...->Tn)` on tuple sets.
- [x] G1.4a `types.rs`: StaticInstanceReader type half (non-meta preamble, `makeType` unique labels, `sig(PrimSig)`, `ts`).
- [x] G1.4b-1 `atoms.rs`: `atoms(sol, s, state)` for primitive sigs (children first, own = closure minus children, `$`-index parse,
      `ts.size()==1` unnumbered rule, `atom2sets`/`string2atom`, `nonempty` over trace states). Open: `String` builtin atoms (Java calls
      `atoms` for `Sig.STRING` too), `nonempty_types` not yet merged into `AlloyElement`.
- [x] G1.4b-2 `sets.rs` `setOrRel` (one AlloySet per single-column product, one AlloyRelation per multi-column product, `atom2sets` fill, nonempty; `makeSet`/`makeRel`; `Util.tail` added to util.rs).
- [x] G1.4b-3a non-meta driver (`static_reader.rs::read_non_meta`): Int/seq atoms loop, sig types, top-level atoms, subset sets, fields, skolems. (4 unit tests)
- [x] G1.4b-3b meta branch (`meta_reader.rs`: `sigMETA`, meta sets, field rels, `in`/`=`, `extends`/`member` tail, builtin pruning; 5 unit tests, no corpus metamodel input).
- [x] G1.4b-3c-a `instance_reader.rs::read_instance`: meta or non-meta reader -> `AlloyModel` + `AlloyInstance` (header fields, `nonempty` incl. types via new `AlloyElement::Type`; 2 tests).
- [x] G1.4b-3c-b (2026-12-01) wire `read_instance` into `viz_cmd.rs::run_case`; `RawHeader.is_meta`; `model` section for `default` without projection (211/225 default model).
      Open model failures (next task G1.4b-4): relation tuple order (`handshake` Person2 vs Person5), 8 `closure` relations empty in Rust (`relation2tuples` lookup miss), 1 `atom_count` (`rfc7617` type 38, Java 6 vs 0). Former text: Original G1.4b-3c text: (model level; `ts`, nonempty, Int/String atoms from `RawSolution.strings`). Original G1.4b text: atoms/sets/relations half of `StaticInstanceReader` (`sig2atom`, `atoms()`, `setOrRel`, Int loop) on top of G1.3 + G1.4a: `sig`/`sigMETA` (types, `exts`/`mems`, the
      abstract/one/lone/some/var/enum meta sets), `atoms()` (state `s` minus children; `nonempty` scans **every**
      trace state), `setOrRel()` (one AlloySet/AlloyRelation per folded column list, nonempty across states), the
      Int/seq atoms loop (l.401), metamodel mode. Wire `viz_cmd.rs::run_case` to emit `model` for `default`
      (`VizState` defaults from `VizState.resetTheme`, `applyDefaultVar`). Goal: `--variant default` model ≥ 200/225.
- [x] G1.5 (2026-12-01, re-applied from rejected iter 6) `VIZ/AlloyProjection.java`, `VIZ/StaticProjector.java`, `VizState.project/canProject`,
      projection map = first sorted atom → `proj` variant model level.
- [x] G1.6a (2026-12-01) `theme.rs`: `VizTheme` = the model-level VizState theme (projection, useOriginalName, hidePrivate/hideMeta/hideSkolem flags, type labels (`MString`), `numberatoms` (`MMap.resolve`), `getVizName` theme branch) + `StaticThemeReaderWriter.parseView` for those keys. `thm` variant model level 126/126.
- [x] G1.6b (2026-12-01, G2.3d-c2b) theme graph attributes: `<node>`/`<edge>` `visible`, `hideunconnected`, `showlabel`, `showinattr`, `color`, `shape`, `style`, `weight`, `label`, set and relation entries (`theme.rs::parse_node_viz`/`parse_edge_viz`). Open: `fontsize` (not in the judge output) and `constraint` (no graph consumer).
- [x] G1.7a (2026-12-01) `magic.rs`: model-level steps of `MagicLayout.magic` (`identifyEnumerationTypes`, `projection`, `nodeVisibility` for types) and `MagicColor.nodeNames` (type label trimming, label "" for a single visible user type). Magic model 225/225.
- [x] G1.7b (complete — all magic cases pass the graph level) graph-level magic steps: `MagicLayout.spine`/`attributes`/`edgeLabels` (relation labels, edge/attribute visibility, constraint, layoutBack), `MagicColor.nodeShape`/`nodeColour`/`skolemColour` (palette MARTHA, node styles), set entries of `nodeVisible`; lands with G2.1–G2.3.
- [x] G1.4b-4a (2026-12-01) `sets.rs::eval`: builtin `univ` / `Int` / `seq/Int` mask columns match the universe atoms (XML lists none for them). Fixes closure (8), queens (4) → default 219/225.
- [x] G1.4b-4b (2026-12-01) tuple renumbering = `A4Solution.rename` run by the reader (`rename.rs`, `isOrder` chains). Fixed handshake/life/ringElection2/philosophers. Remaining: G1.4b-4c rfc7617 `atom_count` (type 38: Java 6, Rust 0). Former text: the 6.2.0 oracle renumbers tuple atoms of `Name$k` sigs by lexicographic rank (handshake `Person$10` shows as `Person2`, see NOTES), but renumbering by that rule breaks ringElection2/philosophers (Java keeps the XML numbers there). Find the real rule before porting. See NOTES "GUI / visualizer".
- [x] G1.4b-4c (2026-12-01) String builtin atoms: `atoms.rs::string_atoms` (`A4Solution.strings`, first toplevel), `StateSolution.strings`, `sets.rs` String mask column, `element.rs::viz_name_default_theme` (String → original name). Default model 225/225.
- [x] G1.8 (2026-12-01) every case passes the `model` level (789/789).

## G2 — Graph (level `graph`)
- [x] G2.1 (2026-12-01) `GR/{DotColor,DotShape,DotStyle,DotPalette,DotDirection}.java` → `dot.rs` (names, palettes, RGB; icons not ported).
- [x] G2.2 (2026-12-01, `graph.rs`: arena `Graph<M>`/`GraphNode`/`GraphEdge`, `TextMetrics`+`SyntheticMetrics`, legends, edge labelbox; layout fields and `reverse` left for G3) Graph data model: `GR/GraphNode`/`GraphEdge` fields and constructors, `Graph` node/edge lists, legends
      (index-based arena; keep Java's list order and identity semantics).
- [x] G2.3 (split 2026-12-01; complete — graph 789/789) `VIZ/StaticGraphMaker.java` (471) = subtasks below.
  - [x] G2.3-pre (2026-12-01) `VizState` graph node fields (G1.6b-a): `nodeColor`/`nodeStyle`/`shape`/`nodeVisible`/`hideUnconnected`/
        `showAsLabel`/`showAsAttr`/`label` as `MMap`s with the `VizState.reset` defaults (null key: WHITE, SOLID, ELLIPSE,
        visible true, hideUnconnected false, showAsLabel true), plus `VizState.nodeColor(atom, inst)` etc. (sets first, VizState.java ~732).
  - [x] G2.3a (2026-12-01) `static_graph.rs`: node half (`create_all_nodes`, `create_node`, `atomname`, `atom2node`, `attribs` store); `produceGraph` empty-graph messages (`wrap`/`Justif`) left to G2.3d.
  - [x] G2.3b (2026-12-01) `createEdge` + `edgesAsArcs` + legends with `(n)` counts; edge maps (edgeColor/Style/Visible, layoutBack, mergeArrows, attribute, weight, label) with resetTheme defaults in `theme.rs`. Graph section still not serialized by `viz_cmd`, so the harness graph level stays 0.
  - [x] G2.3-wire (2026-12-01) `viz_cmd::graph_section` serializes `produce()` output on the projected instance (default_scale 1.0); edge uuid = `AlloyTuple` toString `<a, b>`; `DotShape::constant_name`. Graph level 77/789.
  - [x] G2.3c (2026-12-01) `edgesAsAttribute` (`static_graph.rs`) + the `attribs` merge (sorted `TreeSet` labels, `GraphNode.addLabel` = `graph.add_label`). Graph level 287/789.
  - [x] G2.3d-a (2026-12-01) magic node colours: `MagicColor.nodeColour` (`magic.rs`, MARTHA node palette, DotColor.values() order so the first type is MAGIC) + the `StaticGraphMaker` type loop (`type_colors`). Graph level 293/789.
  - [x] G2.3d-b (2026-12-01) magic node shape (`MagicColor.nodeShape`, families, `assignNodeShape`) and `skolemColour` (BOLD style, label after last `_`, set labels in `VizTheme::put_set_label`). Graph level 436/789.
  - [x] G2.3d-c1 (2026-12-01) `<view nodetheme/edgetheme>` parsed into the node/edge palettes (`theme.rs::parse_view`).
  - [x] G2.3d-c0 (2026-12-01) legend map keyed by `AlloyRelation` (Java `compareTo` order, `AlloyRelation: Ord`); graph level default 138→214/225, viz graph 582/789.
  - [x] G2.3d-c2a (2026-12-01) 6.2.0 "every atom is hidden" node (`static_graph.rs::produce`) + `VizTheme::apply_default_var` (dashed var types/sets/relations, run on the copy in `viz_cmd`). Default graph 225/225.
  - [x] G2.3d-c2b (2026-12-01) thm graph parity: `<node>`/`<edge>` attributes and `<set>`/`<relation>` children parsed (`theme.rs`). thm graph 126/126, default 225/225, proj 213/213.
  - [x] G2.3d-c2c-a (2026-12-01) `MagicLayout.spine` (`magic.rs`): non-spine relations grey `#d6d6d6`, spines inherit, `parent` layoutBack. Magic graph 194/225.
  - [x] G2.3d-c2c-b (2026-12-01) `MagicLayout.attributes` + `edgeLabels` (`magic.rs`; `projection`/`spine` now return the projected type and the spine relations). Magic graph 225/225; graph level 789/789.
  Goal: `--variant default` graph ≥ 200/225 after G2.3b–c.
- [x] G2.4 Make every case pass the `graph` level (789/789 after G2.3d-c2c-b).

## G3 — Layout (level `layout`)
- [x] G3.1 (2026-12-01) `TextMetrics` trait + the synthetic metric (already in `graph.rs`); `bounds.rs::calc_bounds` = `GraphNode.calcBounds` for every
      `DotShape` (width/height/side/updown/reserved incl. self-loop reservations, polygons for G3.4). Wired as `Graph::calc_node_bounds`. Layout level still 0/789 (no output yet).
- [x] G3.2 (2026-12-01) `Graph.layout()` steps 1–5 in `layout.rs`: `layout_assignOrder` (Eades–Lin–Smyth bins), `layout_backEdges`,
      `layout_decideLayer`, `layout_dummyNodesIfNeeded`, `layout_reorderPerLayer` (barycenter, stable sort). Not yet wired into `viz_cmd` (no output).
- [x] G3.3 (2026-12-01) x/y assignment in `xpos.rs`: initial x per layer, 3 × `layout_x_assignment` (Block merging, des/wt), layer y (`layerPH`, `yJump`). `layout_positions` returns `layerPH`. 3 unit tests (hand-traced). Not wired to `viz_cmd` yet (no output).
- [x] G3.4a (2026-12-01) `GR/Curve.java` = `curve.rs` (cubic segments as `Rc<Cell<Cubic>>` so `join` shares segments like Java; chop/bend/getX/getXatY). 6 unit tests.
- [x] G3.4b-1 (2026-12-01) `GR/AvailableSpace.java` = `avail.rs` (ok/add/clear, inclusive-edge tests). 3 unit tests.
- [x] G3.4b-2a (2026-12-01) `relayout.rs`: `free` + `rect_intersects_line` (Line2D/Rectangle2D) + straighten branch of `relayout_edges` (virtual-node moves, chain moves, per-layer sort + bunching). Not wired (no output change). 3 unit tests.
- [x] G3.4b-2b (2026-12-01) `edgepath.rs`: `GraphEdge.path` (`reset_path`, self loops incl. label box), `check_upper/lower_collision` (Java's `right = left` quirk kept), `relayout_edges_collide` = reset + layer loop. 4 unit tests (hand-traced). Not yet called from a `layout()` driver: the Rust `layout()` (Graph.java:707) does not exist yet, so the wiring waits for G3.6; `relayout_edges(true)` = `relayout_straighten()` then `relayout_edges_collide()`.
- [x] G3.4b-3a (2026-12-01) `label.rs` = `GraphEdge.repositionLabel` (GraphEdge.java:385): label box beside the curve, `AvailableSpace` search, dummy-node walk. 3 unit tests (values from Java's makeline, x(0.5)=46.25 on a straight edge).
- [x] G3.4b-3b-1 (2026-12-01) `outline.rs` = `GraphNode.contains`: `Polygon.contains` (bbox + even-odd), `Path2D.Float.contains` (non-zero winding, `Curve.pointCrossingsForLine/ForQuad` subdivision). `Outline::Path` now stores its segments (`bounds.rs::PathSeg`). 6 unit tests. Not used by the layout yet.
- [x] G3.4b-3b-2 `GraphEdge.layout_arrowHead` (GraphEdge.java:429): bisection on `t` (tolerance 1e-4) over `GraphNode::contains` with `chop_start`/`chop_end`; needs the `ahead`/`bhead` flags on `GraphEdge` (check `graph.rs`), and the self-loop case `b == a` (`out = 0.5`).
- [x] (2026-12-01) G3.4b-3c `Graph.relayout_edges(int i)` (Graph.java:942-976): reset self loops and layer i±1 edges, collision passes, then arrowheads + `reposition_label` for every edge. Depends on G3.4b-3a/3b. Only interactive re-layout calls it, so it has no output effect in `layout()`.
- [x] G3.4c (2026-12-01) `Graph.recalcBound(boolean)` = `bound.rs` (`Frame` on `Graph.frame`; legend widening via metrics). 4 unit tests. Arrow/label parts were already done in G3.4b-3.
- [x] (2026-12-01) G3.5 `Graph.toString()` DOT export (`dot_export.rs`, 4 unit tests; not yet in the layout output) (`GraphNode.toString`, `GraphEdge.toString`, `esc`).
- [x] G3.6a (2026-12-01) `Graph::layout()` driver (`layout.rs`, Graph.java:707-769) + `relayout_edges_straight` + the `layout` section
      in `viz_cmd::layout_section`; fixed self-loop height (`h = getHeight()/2*0.7`). Layout level 425/789.
- [x] G3.6b (2026-12-01) DONE: recalc_bound used the `width`/`height` fields; Java uses getWidth()/getHeight()/getReserved() (side*2, updown*2). Former text: Frame parity (`left`, `total_width`, `bottom`, `top`): 303 of 364 remaining failures. Nodes and edges match Java in the
      magic cases, so the difference is in `recalcBound` inputs (legends: width widening, `bottom`/`top` legend height). Start with
      `addressBook1#0@0/magic` (Java left -226 / Rust -218, bottom 306 / 298) and `ring#0@0/magic` (Java top 0 where nodes give 8,
      total_height 62 = 30 + 2*16 but golden shows 1 legend with color null). `javap` shows recalcBound == source, so dump the Java
      legends map (VizOracle field) to see which entries widen the frame.
- [x] G3.6c (2026-12-01, already green after G3.6b: layout 789/789) remaining edge `path` diffs (`layout.edges[].path`) after G3.6b.

## G3.7 — fidelity gaps found by a code review (2026-12-01); judged by the synthetic cases
The environment builder added 60 cases (`thm=syn-a/b/c` generated themes, `synthetic/unicode/...` inputs with sigs
renamed `S\uFF21` / `S\U0001F600`) because the corpus never reached these paths. Work them like any failure bucket
(`python harness/check_viz.py --filter syn` / `--filter unicode`).
- [x] G3.7a (2026-12-01, graph 32 syn-a cases fixed) Theme `fontsize` (`StaticThemeReaderWriter.parseView`: `getint` → malformed = 0; `VizState.setFontSize` guard)
      → the graph's scale is `fontSize / 12.0` (StaticGraphMaker.produceGraph). 32 cases fail at `graph.default_scale`.
- [x] G3.7b (2026-12-01) `numberatoms="no"` and the other syn-b view settings (`AlloyAtom.getVizName`, `VizState.label`/`number`
      resolve; note Java prints Int atoms as their value here). 16 cases fail at `model.atoms[].viz_name`.
- [x] G3.7c (2026-12-01; the 12 unicode cases pass at model/graph/layout) Java string order = UTF-16 code units wherever Java uses `compareTo`/`TreeMap`/`TreeSet`:
      `Util.slashComparator` (types are mis-ordered at the model level now), `Graph.layout_assignOrder`'s
      `-uuid.toString().compareTo` (layout.rs ~191), `StaticGraphMaker.attribs` `TreeSet<String>` (static_graph.rs ~48).
      Use one helper (`util::java_compare_to`) everywhere. 12 unicode cases.
- [x] G3.7d-a (2026-12-01) Rust nits: `bounds.rs` `java_round` = Java `Math.round` (floor, +1 when fraction >= 0.5);
      `relayout.rs` `first_out`/`relayout_straighten` return `GraphError` (no `expect`); stale `allow(dead_code)` removed from relayout.rs
      (kept in edgepath.rs, scoped to G3.4c). Done without output change.
- [x] G3.7d-b (2026-12-01, done without output change; stale comments in static_graph/edgepath fixed, file-wide allow narrowed) Review nits, CLI side (no case fails today; keep the gates green):
      `bounds.rs` `java_round` must be Java 7+ `Math.round` (closest long, ties up; `floor(x + 0.5)` differs at
      0.49999999999999994); `relayout.rs` `first_out` `.expect(..)` → `GraphError` (CLAUDE.md rule 7); remove the stale
      `#![allow(dead_code)]` (edgepath.rs, relayout.rs) and outdated "not ported/not wired" comments (viz_cmd.rs header,
      graph.rs, layout.rs, xpos.rs, label.rs, arrowhead.rs); `viz_cmd.rs`: check the theme name after loading the instance
      (Java order: parseInstance, then makeState), report XML read failures as kind `ErrorFatal` with msg
      `Error reading the XML file: java.io.IOException: <msg>` (StaticInstanceReader.parseInstance), drop trailing empty
      `--project` items like Java `String.split`, and give the panic fallback document `tool`, `case` and the stage reached.

## G3.8 — draw level (what the visualizer paints; added 2026-12-01, see harness/SCHEMA_VIZ.md "draw")
Port the painting half of alloy4graph into `crates/alloy-viz/src/draw.rs`: a renderer-neutral list of paint ops in
device coordinates, exactly as the oracle records them, emitted as the `draw` section of `alloy-rs viz --json`.
- [x] G3.8a (2026-12-01, `draw.rs`, 6 unit tests) Display-list types + an `Artist` port: `translate`, `set(DotStyle, scale)` (BasicStroke widths/dashes as
      f32 like Java), `setColor`, `setFont(bold)`, `drawString`, `drawCircle`/`fillCircle` (arcs), `drawLine`,
      `draw(Shape, fill)`, `draw(Curve)`, `drawSmoothly(Curve)`; Java2D path semantics: `Polygon` int coordinates,
      `GeneralPath` float coordinates, `CubicCurve2D` segments; device coordinates = scale × (translate + point).
- [x] G3.8b (2026-12-01, `node_draw.rs`, 6 unit tests) `GraphNode.draw` (GraphNode.java:472) = `Graph::draw_node`: circle family, poly/poly2/poly3 outline, M-decorations, labels with `ad` spacing and the white-text rule. Not yet in the draw section (G3.8d).
- [x] G3.8c (2026-12-01, `edge_draw.rs`, 4 unit tests) `GraphEdge.draw` (GraphEdge.java:459): path through virtual nodes, arrowheads, label box, highlight off.
- [x] G3.8d (2026-12-01, `graph_draw.rs`, 2 unit tests) `Graph.draw(gr, s, null, true)` (Graph.java:1029): edges of each node in `nodelist`
      order (outs, then selfs), then node bodies, then the legend box (GRAY RoundRectangle2D, bold entries). Highlight branch not ported
      (no selection in the viewer yet). `viz_cmd::run_case` emits the `draw` section. Draw 849/849.

## G4 — Instance XML parity for the GUI
Judge (added 2026-12-01): `python harness/check_xml.py` — for every SAT command, Java reads `alloy-rs exec --xml F
--gui-macros` and checks the `$name` macro skolems (labels incl. the module alias, e.g. `$timeOrder/first`; IDs
`m<K>`; private flags; values per instance block, evaluated by Java) and the number of instance blocks. Java's own
GUI XMLs pass 215/215. Start: 130/215 (most failures: functions of opened modules lack their `alias/` prefix). (layer A, `crates/alloy-translate/src/xml.rs`)
- [x] G4.1 (2026-12-01, G4.1d-b3 wired the unroll states; XML gate 215/215) SimpleGUI writes zero-argument user functions as `$name` skolems (`A4SolutionWriter` `extraSkolems`,
      `CompModule.getAllReachableUserDefinedFunc()`, incl. the `pastDepth` unroll states). Add an option to
      `xml::write_solution_xml` and `alloy-rs exec --xml` (`--gui-macros`), keeping the current default output.
      Check with `python tools/xml_check/run_all.py` (must stay 215/215). (Split 2026-12-01; too big for one iteration.)
  - [x] G4.1a (2026-12-01, `alloy-translate/src/gui_macros.rs`, 3 unit tests) Candidate list: `gui_macro_funcs(model)` = `getAllReachableUserDefinedFunc()` order (reachable modules,
        skip `util/integer`, per-module `funcs` in LinkedHashMap insertion order) filtered by `count()==0` and return
        type `hasTuple()`; label: strip leading `$`, prefix `$`; `private` flag from `isPrivate`. Unit tests only.
        Needs: module order (`alloy_core::World.modules`, `Func.module`), `hasTuple` on the return type.
  - [x] G4.1b (2026-12-01, `gui_macros.rs::gui_macro_tuples`, 2 unit tests via `execute_command` + `TraceEnv`) Per-state tuples: for each candidate and state `st`, `TraceEnv::from_instance` + `eval::eval_expr(model, env,
        RExpr::Call(fid, []), st)` (Java `writeExpr`: grow the `<types>` by `type.merge` while `expr.minus(sum)` is non-empty;
        ExprCall stops the loop at once). Emit `<skolem label="$f" ID="mK">` after the normal skolems, within each `<instance>`.
  - [x] G4.1c (2026-12-01, `gui_macros.rs`: `java_past_depth`, `gui_unrolls`, `gui_state_count`; `eval/expr.rs::eval_expr_unrolled`, 4 new unit tests) `unrolls = max(pastDepth(body))` over the candidates, instance count `traceLength + unrolls*(traceLength-loopState)`, and `gui_macro_tuples` now evaluates every written state (t ≥ k via the lasso horizon). Java's visitor quirks are copied (ITE then-branch skipped, Call args ignored). Not yet written to XML (G4.1d).
  - [x] G4.1d-a (2026-12-01, `xml.rs::write_gui_skolem`, `gui_macros.rs::gui_xml_funcs`, `Options::gui_macros`, CLI `--gui-macros`; 1 unit test)
        `$name` skolems with `ID="m<K>"` (+ `private="yes"`) after the ordinary skolems of each instance; types = folded static return type.
        Errors (`Unsupported`) when `pastDepth` unrolls would write extra instances (count != trace length).
  - [x] G4.1d-b1 (2026-12-01, `eval/mod.rs`: `TraceEnv::state_skolems`, 1 unit test) per-state skolem values: keep `skolem:*` of every state in `TraceEnv` (today only state 0, eval/mod.rs ~836),
        so skolem tuples exist at each state < k. Verifiable by a unit test (state 0 unchanged, other states match the instance).
  - [x] G4.1d-b2 (2026-12-01, `gui_macros.rs::gui_states(model, env, unrolls, range, labels, strings)`, `eval/expr.rs::eval_expr_horizon`; 2 unit tests) `gui_states` over `k..count` = extra states (sig direct atoms, field and skolem tuples via the evaluator at the lasso state `state_of(t)`). Self-check: states `0..k` equal the solver's `XmlData.states` (sorted), and extra states equal the lasso states they map to. Not yet wired into `gui_xml_funcs` (dead code outside tests; that is G4.1d-b3).
  - [x] G4.1e (2026-12-01, `sema.rs` Func label = `this/f` or `<path>/f` like Java `CompModule` fullname; XML gate 130 → 212/215)
        The alias prefix was the top failure bucket (`$ord/first` written as `$first`). Remaining 3 = pastDepth unrolls (extra instances).
  - [x] G4.1d-b3 (2026-12-01, XML gate 215/215) wire extra states into `gui_xml_funcs` (drop the `Unsupported` error in gui_macros.rs) once G4.1d-c can confirm the
        output against Java on an unrolled model (pastDepth > 0, e.g. `{ a : A | once (some A) }`-style bodies).
  - [x] G4.1d-c (2026-12-01, `tools/xml_check/XmlCheck.java --dump-java-gui`; Java reference XMLs for `leader#0/#1/#3` in `tools/xml_check/out/java-gui`: 2, 7, 2 instances) Java oracle mode in `tools/xml_check/XmlCheck.java` that calls `writeInstance` with
        `getAllReachableUserDefinedFunc()`, plus `run_all.py --gui` to diff `--gui-macros` output (`harness/` is off limits).

## G5 — Tauri app (front end decided 2026-12-01; G5.2–G5.3 are environment-builder tasks, not for the loop)
- [x] G5.1 Feasibility spike (2026-12-01): Tauri 2.13 skeleton `gui/` builds (debug + release) and passes
      `pwsh -File gui/smoke.ps1` (WebView2 page → IPC → Rust). Recipe in `gui/README.md`: llvm-dlltool via
      `gui/env.ps1`, `rust-lld` in `gui/src-tauri/.cargo/config.toml`, `gui/tools/windres-lite`.
- [x] G5.2 (2026-12-01) TS + Vite + CodeMirror 6 UI: open/save, Alloy highlighting, live analysis (commands or
      first error), Execute on the editor text (`alloy_core::parse_everything_from_text`, Java's snapshot), Java
      verdict sentences, instance as text per state. `gui/smoke.ps1` drives it end to end and compares with the CLI.
- [x] G5.2a (2026-12-01, `alloy-viz/src/pipeline.rs`; viz_cmd.rs is a serializer; viz gate 849/849) Move the pipeline out of `viz_cmd.rs` into `alloy_viz::pipeline` (XML text or `XmlNode` +
      state + theme + projection → model, graph, layout and draw ops, with the text metric as a parameter) and make
      `viz_cmd.rs` a thin wrapper over it; the harness must stay unchanged. The Tauri backend will call the same function.
- [x] G5.2b (environment builder, 2026-12-01) Graph view in the app: `visualize` = `alloy_viz::pipeline` on the
      `--gui-macros` XML with a webview-measured metric; SVG from the `draw` ops (gui/src/drawSvg.ts); theme, projection
      and state controls; smoke.ps1 requires a drawn graph for SAT results.
- [x] G5.3 (2026-12-01) UI test harness: mock `Backend` + Playwright in the system Edge (`npm run test:ui`, 15 scenarios incl.
      the graph view). `tauri-driver` E2E on the packaged app remains for later;
      gate wired into the driver.

## G5.6+ — app features (environment builder, 2026-12-02)
- [x] G5.6 WebDriver E2E on the real app: `gui/e2e.ps1` (tauri-driver linked with rust-lld + msedgedriver for the installed
      WebView2) runs `gui/tests-e2e/run.mjs`: suite main (farmer: open via ALLOY_GUI_OPEN, outline from the LSP, run + graph,
      check, hover, F12, syntax error underline + fix; 7/7) and suite stop (fixtures/hotel-slow.als, ~20 s check; 1/1).
- [x] G5.7 NSIS installer: `npx tauri build` (npm @tauri-apps/cli; `cargo install tauri-cli` needs ring = C) ->
      bundle/nsis/Alloy (Rust)_0.1.0_x64-setup.exe. MSI off: WiX light.exe fails in CreateCabFinish on this Windows build.
- [x] G5.8 Stop button: `alloy_translate::execute_command_with_stop` (STOPPED_MSG), pardinus portfolio forwards the caller's
      flag to the running SAT solvers (watcher thread; CLI has no flag, unchanged); app `stop_execution`, Stop visible while a
      command runs; UI test + E2E stop suite. Also: the app opens a model given on the command line (`alloy-gui model.als`).
- [x] G5.9 LSP `StopExecution` (environment builder 2026-12-03): ExecuteAlloyCommand answers at once and the run goes to its
      own thread (Java `CompletableFuture.runAsync` + `WorkerEngine`); a run asked for while one is busy is dropped
      (`isBusy`); StopExecution cuts the run off (`WorkerEngine.stop`: nothing more of it is sent) and answers
      `RunCompleted "Stopped"` (bold) + null, idle or not. "Starting", "Executing" and the translate line ("Generating
      CNF...", through the new `alloy_translate::Options::on_translate` = `A4Reporter.translate`) come before solving.
      Behaviour recorded on the Java jar's LSP (idle stop, stop during a run, execute while busy, re-run) and mirrored by
      unit tests in crates/alloy-lsp/src/server.rs. Still different: Java sends the CNF-size line ("N vars... Solving...")
      before solving; this port's translation and solving are one call, so it comes with the result.
- [x] G5.10 next instance (Java "Next", static commands; environment builder 2026-12-02): `pardinus::translator::solve_excluding`
      (same problem + one blocking clause per earlier answer over every primary variable, Java-order SBP, one
      deterministic config; trivially true problems enumerate the free primaries), `alloy_translate::next_solution`
      + `Solution::primary_model`; app `next_instance(run_id)` keeps the chain (file, text, command, answers shown) and the
      Next button (answer N in the verdict, Java's "There are no more satisfying instances." at the end, Stop works).
      Checks: unit tests (Next with symmetry 0 enumerates exactly `count_solutions` on 3 models; with symmetry 4 classes
      for `sig A {} run {} for 3`; temporal = Unsupported), ignored corpus test `next_matches_count_on_the_corpus`,
      UI tests (26/26), E2E main suite (Next on farmer).
  - [x] G5.10b temporal Next (environment builder 2026-12-03): port of Pardinus `SolutionIterator.nextC/nextP/nextS`
        + `instanceToSat` (`pardinus::temporal::{TemporalIter, next_solution}`: iteration steps re-encoded at every
        trace length, unrolled lassos with equivalent loops, stage/restart rules), `solve_with_clauses`;
        `alloy_translate::next_temporal_solution(.., &mut TemporalEnumeration, TemporalNext::{Config, Trace, Init,
        Fork(k)})`, `Solution::{temporal_enumeration, has_configs}`. Solver portfolio: an answer of a member without
        Java's symmetry-breaking predicate is moved to its symmetric twin the predicate keeps (`java_sbp_twin`), so
        Next / New Config never count one answer more than Java. App: New Config / New Trace / New Init / New Fork with
        VizGUI's rules (Config iff `hasConfigs`, no New Trace after Init/Fork, Fork = shown state + 1, buttons kept
        after "no more"). Judge `python harness/check_next.py` (harness/SCHEMA_NEXT.md, `alloy-rs next-count` vs
        `NextOracle`): 241/241 cases, 281/281 comparable op counts (P/I/F not comparable when the first answer is
        not Java's: 96). Unit tests (counts = Java's on 2 models, fork prefix, twin), UI tests 27/27, E2E temporal
        suite 3/3.
  - [x] G5.10c keep the solver per chain, static commands (environment builder 2026-12-03): Java keeps Kodkod's
        incremental solver; `pardinus::translator::{KeptSolver, solve_excluding_kept}` keeps the winning batsat of
        the first Next (a race of 4 Java-order-SBP configs) and later Nexts only add the new blocking clauses (key:
        max primary, circuit root, variable count; a changed key builds afresh). `alloy_translate::{NextSolver,
        next_solution_kept}` (the app's chain and `alloy-rs next-count` use it; a stopped call drops the solver).
        handshake#3: 527 ms -> ~10 ms per later Next, hanoi#0 last (UNSAT) Next 590 -> 213 ms. Checks: kept
        enumeration = stateless one = `count_solutions` (unit tests + ignored corpus test, 18 commands), check_next
        241/241. Not done (low value, every temporal op of the corpus is <= 30 ms): a kept solver for temporal Next,
        and the translation is still redone per Next (views#0: ~86 ms of each Next).

## G5.4 — LSP port (judge: `python harness/check_lsp.py`, protocol: harness/SCHEMA_LSP.md, prompt: loop/PROMPT_LSP.md)
Java: `reference/alloy-java/org.alloytools.alloy.lsp/src/main/java/org/alloytools/alloy/lsp/provider/` (the 6.2.0 jar
is the judge). Rust: `crates/alloy-lsp` (server), `alloy-rs lsp`. Categories: init symbols commands diagnostics hover
definition references rename workspace execute (+ diag_exact). Baseline 2026-12-02: init 199/199, hover 1345/4444 and
definition 1345/4444 (only the steps where Java answers null), references 143/794, workspace 5/199, the rest 0.
PHASE 2 GOAL (environment builder, 2026-12-02 afternoon; phase 1 below was REACHED at d9b2b60, lsp 14534/15722):
`diag_exact` >= 95% (1837/1933; it was 958) on a FULL `check_lsp.py` run while every other category stays >= 95%.
Work on G5.4k first (it is the whole gap). Then write `GOAL REACHED` as the first line of your PROGRESS_GUI entry.
PHASE 1 (done) GOAL (environment builder, 2026-12-02, after 32 iterations): every category except `diag_exact` >= 95% on a FULL
`check_lsp.py` run. Then write `GOAL REACHED` as the first line of your PROGRESS_GUI entry (the driver stops).
Gaps at 13888/15722 (full run): symbols 161/199 (+29), references 687/794 (+68), rename 691/794 (+64),
hover 4179/4444 (+43), definition 4202/4444 (+20), workspace 178/199 (+12), execute 168/186 (+9); init, commands,
diagnostics are already >= 95%. Work on the category with the largest gap first, taking its largest failure
bucket (`check_lsp.py --cat <c>` prints them); the open tasks below are the known ones. `diag_exact` (G5.4k) is
not part of the goal.
- [x] (2026-12-02 goal met via G5.4m-5c) G5.4g-6 (2026-12-02 PART (1) DONE: sibling publish uses the Paths form `path_to_uri(parsed file)` when the error has no
      file name (`server.rs` comp_module); the stored set keeps the File form. No score change yet: every step still fails on (2).
      Left = G5.4g-6b below. Original spec (DO THIS FIRST, environment builder analysis 2026-12-02; the goal now only needs references +11:
      744 -> 755/794; every other category is >= 95%). Largest bucket, 16+12 steps in `models/utilities/types/*`
      (`check_lsp.py --id models/utilities/types/boolean --cat references --verbose`):
      (1) when references parse a sibling that fails, Java publishes with `toPublishDiagnosticsParams(err)` =
          `filePathToUri(err.pos.filename)` = Paths form `file:///D:/...`; only `fileUrisOfLastPublishedDiagnostics`
          stores the request uri in File form (`file:/D:/...`, G5.4i-3). Rust now publishes the sibling error with the
          File form: publish with the Paths form, keep the File form in the stored set.
      (2) the sibling `sequence.als` error itself (G5.4m-6): Java "Name cannot be resolved; possible incorrect
          function/predicate call; perhaps you used ( ) when you should have used [ ]\n\nThis cannot be a correct call to
          pred this/add.\nThe parameters are\n  s: {this/Seq}\n  e: {this/elem}\n  added: {this/Seq}\nso the argu..." at
          LSP 124:17-124:29; Rust says "...call to integer/add." at 0:0. Rust picks the opened `util/integer` add where
          Java (mode 2) reports the module's own `pred this/add`; the range must be the call's.
      Every `models/utilities/types/*` references/rename step carries these notes, so (1)+(2) together are > 11 steps.
      G5.4g-6b (split 2026-12-02): (2) = the error Pos (124:17-124:29) and ExprBadCall text; same work as G5.4m-6a/6b
      (wrong-arity candidates + Expr/Type printers). Do G5.4m-6a/6b first, then this step scores.
- [x] G5.4i-3 (2026-12-02) DONE (a): sibling uris. Sibling parses use Java's `File.toURI()` form (`uri.rs` `file_to_uri`), the error publish uses the error file's `filePathToUri` form, and the clear-on-done set is a Java HashSet iteration order (`jset.rs`). execute 168 -> 176/186. (b) already passes (temporal sessions 0 failures). Left (split below as G5.4i-3c/d). Original spec (DO THIS FIRST; environment builder analysis 2026-12-02; execute needs +9 for the goal, these are 10)
      (a) 6 steps `models/utilities/types/{boolean,graph,ordering,relation,ternary,time}` (#74/#78): the publishDiagnostics
      that `done()` sends to clear `fileUrisOfLastPublishedDiagnostics` must carry the uri EXACTLY as Java stored it.
      For a sibling parsed by references/rename, Java stored `child.toURI().toString()` (java.io.File.toURI form:
      `file:/D:/sw/.../integer.als`, ONE slash), not the `Paths.toUri` form (`file:///D:/...`) Rust writes. Keep the
      uri string a request/sibling scan used when it is added, and send that string back.
      (b) 4 temporal steps (`extra/examples/temporal/{buffer,leader,leader_events,trash}` #78): Java's progress line
      starts with the step range: `"   1..1 steps. N vars. N primary vars. N clauses. Nms.\n   Solving...\n"`
      (SimpleReporter.solve with `maxtrace >= 1`: `"   " + mintrace + ".." + currentTrace + " steps. " + ...`).
      Rust writes the line without that prefix. Check SimpleReporter in the jar for the exact rule.
      (Also: `extra/book/appendixA/tree#36` Java prints `N clauses.` even for a constant-folded translation; Rust
      omits the clause count there.)
  - [x] G5.4i-3b (2026-12-02) DONE: temporal solve line `startStep..seenStep steps. ` (`execute.rs` run_command, `seen_step` through `ExactOutcome`/`Solution` from pardinus `TemporalSolution.steps`). execute 176 -> 180/186 full; temporal sessions 4/4. Java's vars/clauses are cumulative over tried lengths (not ported; judge normalizes numbers). Original spec:
        progress line, `extra/examples/temporal/{buffer,leader,leader_events,trash}#78`. Java
        (application/.../alloy4whole/SimpleReporter.java `solve(step, pv, tv, cl)`, lines 423-450):
            if (startStep < 0) startStep = step;  if (startStep == step) startCount++;  seenStep = max(seenStep, step);
            primaryVars += pv; totalVars += tv; clauses += cl;
            sb = "";  if (startCount > 1) sb += startCount + " configs. ";
            if (seenStep > 0) sb += startStep + ".." + seenStep + " steps. ";
            if (totalVars >= 0) sb += totalVars + " vars. ";   if (primaryVars >= 0) sb += primaryVars + " primary vars. ";
            if (clauses > 0) sb += clauses + " clauses. ";      if (sb.isEmpty()) sb = "No translation information available. ";
            sb += ms + "ms.\n";  cb("solve", sb)       (the LSP prints "   " + it + "   Solving...\n")
        For a temporal command `step` is the trace length being solved (Java expects "   1..1 steps. N vars. ..."
        when the instance is found at length 1); for a static command step is 0 (no prefix). Note `clauses > 0`:
        that is also why tree#36 (3c) differs - Java's count there is not 0.
  - [ ] G5.4i-3c (2026-12-02 split) `extra/book/appendixA/tree#36` (6 steps): Rust's translation is `trivial` (constant-folded, `exact/instance.rs` `solved.translation.trivial`), so it reports 0 vars / 0 primary / no clauses; Java builds a real CNF (1022 vars, 404 primary, 1106 clauses). Output shape must be `N vars. N primary vars. N clauses. Nms.` Needs the real CNF counts for the trivial case (or the same CNF build), NOT invented numbers. NOTES LSP 'G5.4i-3c'.
  - [ ] G5.4i-3d (2026-12-02 split; 2026-12-02 BLOCKED: golden p300-hotel#78 has no trailing clear publish, live Java does; see NOTES 'HARNESS ISSUES') `extra/book/appendixE/p300-hotel` #78 (2 steps, `$.notes` length 8 vs 9): Java's done() clears no uri although a syntax error at step 64 was published (set should hold it); Rust's set still does. Find where Java's set loses the uri (NOTES LSP 'G5.4i-3d'). Also `extra/book/chapter5/lists` #78 (2 steps): Java emits "There were errors/warnings!" + a warning Err from the solver callback that Rust does not produce.
- [ ] G5.4m (FIRST, SPLIT into m-0..m-3 below, environment builder analysis 2026-12-02) RESOLUTION MODE 2. The biggest remaining cluster (~400
      steps of hover/definition/references/rename + symbols) is 7 sessions where Java's LSP rejects the model because
      it parses with `CompUtil.parseEverything_fromFile(null, map, path, 2)` (CompModule `resolution = 2`) while
      alloy-core only implements the CLI's mode 1. Java's diagnostics there (golden_lsp, any hover step's notes):
        integer / sequniv: integer.als 97:44 "\nThis name is ambiguous due to multiple matches:\nfun this/prev\nfun integer/prev"
        java-map 22:6 "...ambiguous...\nfield this/Map <: this.entries\nfield this/Map <: entries"
        basic-auth 11:6 "...ambiguous...\nfield this/BasicChallenge <: this.charset\nfield this/BasicCredentials <: charset\n..."
        natural 21:9 "You cannot import two different modules\nusing the same alias."
        seqrel 96:7 "This expression failed to be typechecked line 96, column 7 ..."   sequence 125:18 "Name cannot be resolved; ..."
      Java: CompModule.java `populate` (~lines 2360-2460): with `resolution == 2`, inside a sig (THIS != null) a field
      name yields BOTH `THIS.join(field)` ("field S <: this.f") and the plain field ("field S <: f") unless rootsig != null
      (then only the join), and a fun/pred with a first parameter compatible with THIS yields `pred this.f` as well as
      the plain call; then ExprChoice picks by type and reports the ambiguity text above when several survive. Also how
      mode 2 treats a module's own funcs vs an opened module's (integer: `fun this/prev` vs `fun integer/prev`).
      Plan: a `resolution_mode` option on the alloy-core parse (CLI keeps 1; `alloy-lsp` passes 2), port the mode-2
      candidate rules + the ambiguity message, then check that the 7 sessions publish Java's diagnostic on every
      request. Split into smaller steps if needed (e.g. m-1 field candidates, m-2 fun/pred candidates, m-3 alias
      check of `natural`). The CLI gate must stay green (mode 1 unchanged).
  SPLIT (2026-12-02, after reading CompModule.populate 2355-2460): alloy-core has no resolution-mode concept; its names
  are resolved in `sema.rs`/`resolve.rs`, not by a CompModule-style candidate list, so m-1 must first map that code.
  - [x] G5.4m-0 (2026-12-02, probe, no code) map written to NOTES LSP G5.4m-0: list the Rust name-resolution entry points for a use inside a sig (`this`) and find where a
        field candidate set `{this.f, f}` and an ambiguity error could be produced; write the map into NOTES LSP.
  - [x] G5.4m-1 (2026-12-02) DONE for sig facts: `sema::build_with_mode(mods, resolution)` (CLI `build` = 1, LSP = 2; the mode lives in sema, not the parse, because only name resolution depends on it), mode-2 field candidates `field_ref_mode2` (overlapping owner -> `this.f`, else plain, no penalty), ambiguity reason `field S <: this.f` and the leading newline of Java's ExprChoice message. basic-auth 14 -> 82/82 ok. Left: java-map pred-receiver case (next line). Original spec: `resolution_mode` option on the alloy-core parse (CLI stays 1, LSP passes 2) + field candidates
        (Java populate 2430-2445: `THIS.join(f)` then plain `f` unless rootsig != null) + ExprChoice ambiguity text
        ("
This name is ambiguous due to multiple matches:" ExprChoice.java:239) for java-map 22:6 and basic-auth 11:6.
  - [x] G5.4m-1b (2026-12-02) DONE: receiver bodies (`recv_sig` in sema.rs set by the function routine, `receiver_candidates_mode2`): an overlapping field gives BOTH `this.f` and `f` (Java rootsig == null, no `continue`). java-map hover/definition 24/24. hover 4203 -> 4227, definition 4226 -> 4250 full. Original spec: `pred Map.isEmpty { no entries }` (java-map 22:6): Java's receiver body has `THIS` but rootsig == null, so BOTH `this.entries` and plain `entries` are candidates (the `continue` only applies inside a sig). Needs the receiver sig in the Builder (`funcs[fid].owner` at sema.rs ~1022) so the Name arm can push two candidates for an overlapping field.
  - [x] G5.4m-2 (2026-12-02) DONE, no score change: `sema.rs` `this_fun_candidate_mode2` (bare fun/pred with args -> `f[this]` when its first param overlaps `this`; `cur_func` = Java rootfunbody excluded). Unit test `bare_pred_with_this_argument_mode2`. Original spec: fun/pred candidates for mode 2 (Java populate 2389-2395, 2397-2400: `pred this.f` when f.get(0) overlaps
        THIS, excluded for the enclosing root fun body) + integer/sequniv `fun this/prev` vs `fun integer/prev` ambiguity.
  - [x] G5.4m-3 (2026-12-02) DONE: `natural` 21:9 alias clash. The error span is Java's `o.merge(c.pos)` (`Open.end`, `AlloyError.end`, LSP uses it); `parser.rs` `parse_module` raises the clash when it came before a later syntax error (Java throws it while reducing the `open`). natural 82/82 (hover 4251, definition 4274 full).
  - [x] G5.4m-4 (2026-12-02) DONE: the ambiguity error is the first use in funcs-map order and carries its Pos (`sema.rs` `ShadowedUse`, `check_identical_overloads`), message gets Java's leading newline. quick hover 407/408, definition 407/408, references 77/80, rename 78/80 (NOTES LSP G5.4m-4 RESOLVED). Original spec: `integer` + `sequniv`: Java's LSP rejects
        `models/utilities/types/integer.als` at 97:44 (LSP 96:43) "\nThis name is ambiguous due to multiple
        matches:\nfun this/prev\nfun integer/prev" (sequniv opens it: "fun ui/prev\nfun integer/prev"). Rust still
        accepts it, so m-2's fun/pred part did not cover this case: find which two `prev` candidates mode 2 keeps
        (the module's own `fun prev` vs the opened `util/integer` one) and why mode 1 picks one. This matters far beyond
        these two sessions: references/rename parse EVERY sibling in the folder, so all 12 `models/utilities/types/*`
        sessions fail their references/rename steps while integer.als (and seqrel/sequence, m-5/m-6) is wrong:
        that is most of the remaining references (89) and rename (54) failures.
  - [x] G5.4m-5 (2026-12-02) PARTLY DONE: opened-module PARAMS are no longer public names (Java `getRawNQS` exports only sigs/funcs; `sema.rs` `collect_public`). A sibling `util/ordering` made `elem` ambiguous (seqrel 26:37); fixed, Rust now solves the folder copy like Java. Left (m-5c): seqrel 96:7 is Java's EMPTY-let error from two `util/integer` instances (see NOTES 'G5.4m-5c'); Rust reports the integer `prev` ambiguity first. Original spec (2026-12-02 probes, no code: NOTES LSP 'G5.4m-5 lead'; the error depends on the sibling files of the folder, Java resolves util/integer through them) `seqrel` 96:7 "This expression failed to be typechecked line 96, column 7 (96,11), filename=..." (LSP 95:6).
  - [ ] G5.4m-6a/6b (2026-12-02 split, NOTES LSP 'G5.4m-6'; scoped 2026-12-02, see NOTES "G5.4m-6a/6b scoping", 6a alone scores 0): 6a = same-name functions with the wrong arity stay as bad
        candidates in `sema.rs` `func_cands` + ExprChoice typing (EMPTY), error span = merged choice spans; 6b = Java
        ExprBadCall text per bad choice (`ExprBadCall.make`, `ExprChoice.complain`); diagnostics messages are exact.
        (2026-12-02 iteration 3: no code. Found alloy-core has NO Expr/Type printer at all, so 6b cannot start; split below.)
    - [x] G5.4m-6p (2026-12-02, probe, no code) Java text of the printed pieces: rules written to NOTES LSP 'G5.4m-6p printing rules'
          (correction: `this/inds[s]` is an ExprCall (`fun inds`), not a join; `Int[1]` is CAST2SIGINT; `{Int}` / `{this/SeqIdx}` = Type.toString).
    - [x] G5.4m-6q (2026-12-02) DONE: `alloy-core/src/print.rs` `expr_text` (None for unported forms) + `type_text`; 6 unit tests (ExprCall args, CAST2SIGINT `Int[1]`, JOIN, arrows, None, `{this/SeqIdx}`). No LSP change, no score change.
    - [x] G5.4m-6r1 (2026-12-02) DONE: `RExpr::Call` carries a `CallSpan` (sema.rs; always-equal, error position only) = Java `ExprBadCall.span()` (name merged with every arg span, no `]`, parens dropped; probed live in Java); `jtype.rs` `check_calls` publishes it (pos + `with_end`). sequence#55 range now exactly 124:17-124:29; the text is still 6r2/6r3.
    - [x] G5.4m-6r2/6r3 (2026-12-02) DONE together: `CallSpan` also carries every function of the called name in lookup order (`sema.rs` `call_span`); `jtype.rs` `bad_call_text` prints Java's `ExprBadCall.make` block per function (wrong-arity ones too), blocks joined by a blank line; number literal args print `Int[n]` (resolve_as_set cast2sigint). sequence hover/definition 24/24, references 744->748, rename 759->763, hover 4299, definition 4345 (full). Left: sequence diagnostics 3 steps (range line 124 vs 167 at #73), then G5.4g-6b.
    - [x] (old note) G5.4m-6r split 2026-12-02 (NOTES LSP 'G5.4m-6r scoping'): 6r1 = error span on the call (jtype.rs fail / sema.rs
          RExpr lowering), 6r2 = wrong-arity same-name functions kept as bad Choice candidates (sema.rs func_cands), 6r3 = ExprBadCall text
          (print.rs) + ExprChoice joining. Score only moves at 6r3. Original spec: ExprBadCall text (`ExprBadCall.java:98-132`: header `pred|fun <label>.`, `The parameters are` lines, `so the
          arguments cannot be` lines `  <expr> (type = <type>)`, `cannot be empty` variant) + keep wrong-arity same-name
          functions as bad candidates in `sema.rs` `func_cands` (typed EMPTY) + merged span in `jtype.rs` `check_calls`.
          Score target: sequence#55 diagnostics exact; then G5.4g-6b.
  - [ ] G5.4m-6 `sequence` 125:18 "Name cannot be resolved; possible incorrect function/predicate call; perhaps you
        used ( ) when you should have used [ ]..." (LSP 124:17).
- [x] G5.4a (environment builder, 2026-12-02) Java transcripts (`gen_golden_lsp.py`: 199 sessions, 13.8k steps),
      `check_lsp.py` + gate in the driver, `crates/alloy-lsp` skeleton (framing, `initialize`, document sync,
      shutdown/exit, -32601 for unknown methods, Java URI<->path in `uri.rs`).
- [x] G5.4b (2026-12-02) Spans. DONE: `Token.end_line/end_col`, `Span{start,end}`, `SigDecl/Decl/Func/Assert/Macro/Command` gained `name_spans`/`name_span`/`keyword_span` + `end` (parser.rs `prev_end`/`name_span`); 2 unit tests `spans_*` (addressBook1 ranges). The judged LSP categories do not move yet (no documentSymbol handler). Original spec:
      Spans. Java `Pos` has an end (x2, y2) built by `Pos.merge` in the `Alloy.cup` actions; Rust `Pos`/`Loc`
      only keep the start. Add the end to the parser's positions for what `moduleSymbols`/`getCommands` read:
      `Sig.pos` (name .. closing brace), `Field.pos` (name .. type), `Func.pos` (`pred`/`fun` .. `}`),
      `Assert.pos`, `Macro.pos`, `Command.pos` and `Command.commandKeyword.pos`, plus the label positions
      (`Sig/Field/Func/Assert.labelPos`, `Macro.namePos`) rename needs. Expected ranges: the `symbols` and
      `commands` steps of `harness/golden_lsp` via `check_lsp.py --id <session> --verbose`; unit-test a few in
      alloy-core. The CLI gate must stay green (Pos equality must not change error output).
- [x] G5.4c-1 (2026-12-02, ticked 2026-12-02) `documentSymbol` (root module only): `symbols.rs` = `moduleSymbols` (commands, sigs, fields, funcs, asserts, macros); parser: `Command.start` (label), `Command.end` without `expect`, `SigDecl.end` after the appended fact. symbols 0 -> 129/199 full run. Left: `Univ`/`Default` implicit sigs, `integer` (Java null: resolution-mode-2 error), opened modules, cache + diagnostics side effects.
- [x] G5.4c-2 (2026-12-02) `codeLens` + `documentLink` + `ListAlloyCommands` in `alloy-lsp/src/commands.rs` (args [uri, i, line, char], Gson HTML-safe target, implicit `Default` command). commands 525 -> 576/597. Left: 18 steps where Java rejects a model under resolution mode 2 (`models/ietf-rfcs/rfc7617-BasicAuth/basic-auth`, `models/utilities/types/integer`), and the `latestFileUrisWithSyntaxError` clear (G5.4d).
- [x] G5.4c-0 (2026-12-02) module cache + diagnostics: `Server::comp_module` (Java `getCompModuleForFileUri`: one cached module, failed parse cached without moving the uri, publish on error, empty publish after a fixed syntax error, cache dropped by didChange/didSave with text) and `symbols.rs` `Univ` for sig-less modules. symbols 129 -> 139/199. Left: resolution mode 2 (`integer`, `basic-auth`), `Default`/`Univ` range quirks of opened modules, exact CUP text (G5.4k). Original spec: `getCompModuleForFileUri` cache + diagnostics on error + `documentSymbol` + `codeLens` + `documentLink` + `ListAlloyCommands`.
      Port the cache (`cachedCompModuleForFileUri[_Uri]`, kept even when a parse fails), the diagnostics it
      publishes on an error and the clear-after-syntax-error (`latestFileUrisWithSyntaxError`), `moduleSymbols`
      (order: commands, sigs, fields, funcs, assertions, macros; `SymbolKind` per sig/func kind; `Util.tailThis`),
      `getCommands` (CodeLens "Execute"/`ExecuteAlloyCommand` [uri, i, line, char]; DocumentLink target
      `command:ExecuteAlloyCommand?` + Gson JSON of the args), `alloy/commandsListResult` (title = `Command.toString()`).
      NOTE: the LSP parses with resolution mode 2 (`parseEverything_fromFile(null, map, path, 2)`, CompModule
      `resolution == 2` branches); add that mode to alloy-core if a session needs it (7 models are rejected by
      Java's LSP, e.g. `models/utilities/types/sequniv`: "This name is ambiguous ...").
- [x] G5.4d-1 (2026-12-02) hover/definition/references/rename call `comp_module` first (cache + publish side effects, references/rename `window/showMessage` warnings on a parse error). notes-length diagnostics 74 -> 0 in quick; diagnostics messages only remain (G5.4d-2 = G5.4k). Left for G5.4d-2: exact CUP message text (blocked on G5.4k), `latestFileUrisWithSyntaxError` edge cases.
- [x] G5.4d (2026-12-02, leftovers closed: generic syntax errors now CUP-format, see G5.4d-4; exact token lists = G5.4k) (partly done in G5.4c-0: ranges from the error token, publish/clear notifications; messages still Rust's, so every syntax-error step fails until G5.4k) diagnostics: error ranges (`createRangeFromPos(err.pos)`) and messages for syntax errors (position of
      the token where Java's LALR parser stops) and type errors; severity 1 (2 for warnings). The CUP token list
      is masked in this category (`diag_exact` is the stretch goal, G5.4k).
      NOTE (environment builder, 2026-12-02): diagnostics is NOT blocked on G5.4k. The `diagnostics` category
      masks everything after the first line of Java's syntax message: Java writes
      `"There are " + N + " possible tokens that can appear here:\n" + tok1 + " " + tok2 + " " ...` and the
      harness compares it as `There are # possible tokens that can appear here:\n#`. So a Rust syntax error must
      use that format with the tokens ITS parser expected at the error token (honest list, any order; empty list
      -> Java's message is "" ), e.g. "There are 2 possible tokens that can appear here:\nNAME this ". Today Rust
      writes "Syntax error: expected a name, found LBrace" -> 1131 of the 1933 failing steps. Other buckets in
      the last full run (harness/results/lsp_latest.json): 390 steps where Java publishes and Rust does not, 198
      documentSymbol steps where Java answers null (the model is broken for Java) but Rust parses it, ~200 codeLens
      steps where Java answers [] (broken model) and Rust lists commands. Split: G5.4d-2 message format,
      G5.4d-3 missing publishes / models Rust accepts but Java rejects.
  - [x] G5.4d-2 (2026-12-02) CUP message format for the parser's own expectations: `alloy-core/src/parser.rs`
    `cup_syntax_message` ("There are N possible tokens that can appear here:
" + sorted names) used by `expect(t)` (token
    CUP name via `cup_name`) and the NAME/NUMBER sites. diagnostics 0 -> 60/185 quick. Left: generic `err(msg)` sites
    (`expected expression`, ...) keep the old text (45 quick steps); exact token lists = G5.4k (diag_exact).
  - [x] G5.4d-4 (2026-12-02) generic parser syntax errors (`expected 'sig'`, `expected expression`, `expected '|' or '{'`, quantifier, `/` name) use `err_expected` with honest token sets (`parser.rs` `SIG_START`, `EXPR_START`). diagnostics 136 -> 181/185 quick, 1905/1933 full; lsp_best.json updated.
  - [x] G5.4d-3 (2026-12-02) models Rust accepted but Java rejects: `comp_module` runs `sema::build` after parsing (Java `resolveAll`)
    and publishes its `Type` errors (e.g. `The name "X" cannot be found.`). `alloy-lsp/src/server.rs`. diagnostics 1368 -> full run
    (quick 60 -> 136/185). Left in G5.4d: generic `err(msg)` syntax texts (45 quick steps) and the `$.notes` uri quirk for `sequniv`.
- [ ] G5.4e definition (split; G5.4e-0 done 2026-12-02): `CompModule.find(pos)` over `visitExpressionsResilient` (Java order, smallest span that
      contains the position, preferring expressions with `referenced() != null`), `Expr.referenced()` for
      sig/field/func/var/macro references, `getCurrentWordSelectionAsPos`, target = `referenced().pos()`; library
      targets need a file URI (`filePathResolved`: write the embedded `util/*.als` under a cache dir, see SCHEMA_LSP).
  - [x] G5.4e-0 (2026-12-02) expression spans: `Expr.span` (primary exprs get exact end in `parser.rs`), `syntax::name_at(module, pos)`
    = innermost `Name` whose span contains the position (walk over all paragraphs). Unit test `name_at_finds_innermost_name_span`. No judged category moves.
  - [x] G5.4e-1 (2026-12-02) name -> declaration: `alloy-core/src/resolve.rs` `resolve_at(module, pos)` (surface tree, scope-aware: locals shadow root-module sigs/fields/funs/preds/macros/asserts; returns kind + name span). Unit tests `resolves_sigs_fields_params_and_quantifier_vars`, `unknown_and_qualified_names_do_not_resolve`. Left: opened modules, enum values, macro params (resolve to nothing).
  - [x] G5.4e-2 (2026-12-02) `textDocument/definition` answer: `alloy-lsp/src/definition.rs` (`selection_anchor` = Java word selection, `definition` = `resolve_at` -> declaration range). Also `resolve.rs` decl spans, command `run name` / scope `for 2 Sig` refs (`Command.target_span`, `TypeScope.sig_span`), `sig_ref` exact spans; Java quirks: no answer for `open` args, macro bodies/invocations, a sig left of `<:`. definition 130 -> 3942/4444 (full).
  - [x] G5.4e-3 (2026-12-02) definition into opened modules: `alloy-core/src/resolve.rs` `resolve_in_world` (root decls, then the direct opens' decls, explicit opens before the implicit `util/integer`; `alias/name` looks only in the module opened as `alias`), `alloy-lsp/src/definition.rs` `module_uri` (embedded library written to `<temp>/alloy-tmp/models/...`, sibling files by path). definition 3942 -> 4102/4444 full. Left: G5.4e-3b, G5.4e-3c below. Original spec: definition into opened modules / library files: `resolve_at` only sees the root module; Java answers `util/ordering` names via `filePathResolved` + `filePathToUri` (write the embedded library under the alloy home, see harness/SCHEMA_LSP.md). Largest remaining definition failure (~370 steps `extra/book/appendixE/p300-hotel` etc.).
  - [x] G5.4e-3b (2026-12-02) definition on module header parameters: `ModuleHeader.param_spans` (parser `module_header`), `resolve.rs` `collect_globals(.., is_root)` adds root header params as `Sig` globals (name span = decl). definition 4102 -> 4151/4444 full. Original spec: definition on module header parameters (`module chapter6/memory/checkFixedSize [Addr, Data]`: a use of `Data` answers the header name, 0:45-0:49): `ModuleHeader.params` has no spans; add them in `parser.rs` and treat them as root-module sig globals (Java `Sig` of the param).
  - [ ] (LAST: hard, ~40 steps, failed twice) G5.4e-3c (2026-12-02 attempt reverted: naive rule regresses checkFixedSize#34; re-read 2026-12-02 narrowed the Java facts; next = scratch Java probe of `find()` in NOTES LSP) `open util/ordering` path words (e.g. `util` in `open util/ordering[Process] as po`, quick `models/algorithms/election/stable_ringlead` #31) answer `<lib>/util/ordering.als` 0:0-0:1 in Java (module `Pos` quirk); reproduce from Java source before implementing.
  - [ ] G5.4e-4 (2026-12-02 probe x2, no code; 2026-12-02 lead: Java picks the ODD-position error of `JoinableList` (NOTES LSP 'G5.4e-4 lead'); x2 = Java site depends on other decls, NOTES LSP G5.4e-4 probe 2: integer ambiguity = `sema.rs` shadowed-use check flags `~next` at 94 where Java flags `prev` at 97:44 with no error at 94; see NOTES LSP G5.4e-4 probe) definition answers in `models/ietf-rfcs/rfc7617-BasicAuth/basic-auth` and `models/utilities/types/integer` (~73 `$.notes` steps: Java rejects them under resolution mode 2), and 24 steps where only the diagnostic `range.end` differs (`natural`).
  - [x] G5.4f-1 (2026-12-02) hover for sig references without fields: `alloy-lsp/src/hover.rs` (`Sig.explain()`: abstract/lone/one/some + `sig <name>`), `alloy-core/src/resolve.rs` `sig_decl_of_name`. hover 1345 -> 1713/4444 full. Left: sigs with fields (type printing), fields, funs/preds, asserts, macros, ExprBad/ExprConstant.
  - [x] G5.4f-2 (2026-12-02) hover for sigs with fields: `alloy-lsp/src/hover.rs` `sig_explain` (` {
 <field> : <type>,
}` realFields loop) + `alloy-core/src/jtype.rs` `field_join_text` (`Type.join` of the sig type with the field type, `Type.fold` port, `Type.toString`). hover 1713 -> 2129/4444 full. Left: fields, funs/preds, asserts, macros, ExprBad/ExprConstant.
  - [x] G5.4f-3 (2026-12-02) hover for root pred/fun/assert: `alloy-core/src/jtype.rs` `func_explain_text` (Java `Func.explain`: `pred show [
 b : {this/Book}
]`, `fun f ⟶ {type}`; params keep `this/`), `alloy-core/src/resolve.rs` `func_decl_of_name` / `assert_decl_of_name`, `alloy-lsp/src/hover.rs` `func_hover` + `Assert.explain` (`assert <name>`). hover quick 191 -> 214/408, full 2129 -> 2368/4444. Left: variables (`ExprVar.explain`: `Name : n`, needs the expression type), fields, macros, opened-module hovers.
  - [x] G5.4f-4 (2026-12-02) hover for root-module variables (quantifier, comprehension, parameter decls): `sema.rs` `LocalDecl`/`note_local_decl` (module 0 only), `jtype.rs` `local_explain_text` + `Hier::explain` (Java `Type.explain`), `hover.rs` `local_hover`. hover quick 214 -> 311/408; full 2368 -> 3280/4444. Left: fields (`Field.explain`: `addr : Book->Name->...`, ~1000 full steps), `let` variables, macros, opened-module sigs, ExprConstant.
  - [x] G5.4f-5 (2026-12-02) hover for root-module fields: `resolve.rs` `field_decl_of_name`, `jtype.rs` `field_explain_text` (Java `Field.explain`: `private ` + name + ` : ` + owner-first field type), `hover.rs` `field_hover`. hover quick 311 -> 341/408; full 3280 -> 3816/4444. Left: `let` variables, macros, opened-module sigs/fields, ExprConstant.
- [ ] G5.4f hover (split; G5.4f-1..6 done; G5.4f-6 2026-12-02 opened-module sigs, hover 341 -> 353/408 quick): `Clause.explain()` texts (`Sig`, `Field`, `Func`, `ExprVar`, `Assert`, `Macro`, `ModuleReference`,
      `CompModule`) and the `ExprConstant` rule, inside "```
...
```".
  - [x] G5.4f-7 (2026-12-02) hover for opened-module preds/funs (`hover.rs` `func_hover(world, module, span)`, `Func.explain` with the alias label `pred amemory/init`), module header params as `sig <name>` (Java plain sig), and `let` variables (`sema.rs` records `LocalDecl` for let binds; `Object : x`-style `ExprVar.explain`). hover quick 353 -> 376/408; full 3855 -> 4039/4444 (lsp_best.json updated). Left: `ModuleReference` (open path words, the G5.4e-3c quirk), macros, opened-module fields and `let`-typed `Field` shapes, ExprConstant, `m"` primed-variable labels.
  - [x] G5.4f-8 (2026-12-02) let variables whose bound mentions enclosing variables (`let r = s.buffer[p]` in `pred f[p, s]`): `jtype.rs` `local_explain_text` types every earlier `LocalDecl` first (env walk). hover quick 376 -> 380/408; full 4039 -> 4136/4444 (lsp_best.json updated). Left: `ModuleReference` (open path words), macros, opened-module fields, ExprConstant, module-name hover (`module <root>...`).
  - [x] G5.4f-9 (2026-12-02) hover + definition on a library `open` path word (`util/ordering`): `alloy-core/src/resolve.rs` `open_target_at` (`Open.name_span`), `hover.rs` (`module \$alloy4$\models\...`), `definition.rs` (uri, range 0:0-0:1). hover quick 380 -> 383/408, definition 380 -> 383/408; full hover 4172, definition 4187. Sibling-file open words stay unanswered (NOTES LSP G5.4f-9).
  - [x] G5.4f-10 (2026-12-02) let variables inside appended sig facts (`jtype.rs` `local_explain_text` binds each sig fact's `this` to its sig type). hover full 4172 -> 4179/4444 (lsp_best.json updated). Left: `module <root>\...` answer for sibling-file open words (checkCache#8, 105 steps; NOTES LSP G5.4f-11), macros, ExprConstant, `this/nextKey` ordering bug (NOTES LSP G5.4f-10).
- [ ] G5.4g references + rename (split; G5.4g-1..4 done): G5.4g-2 sibling files (done 2026-12-02, see below),
      G5.4g-3 rename (`WorkspaceEdit`, 0/794 now), G5.4g-4 Java visit order (1 step: `handshake` index 11).
  - [x] G5.4g-1 (2026-12-02) same-file references: `alloy-core/src/resolve.rs` `all_name_refs` (Walker collect mode), `decl_name_at` / `local_decl_at` (declaration-name targets, Java `find` on a decl), `alloy-lsp/src/references.rs` (decl span first, then uses). references quick 17 -> 68/80; full 4151 -> 657/794 (lsp_best.json updated).
  - [x] G5.4g-2 (2026-12-02) sibling-file scan: `server.rs` `occurrences_globally` walks `references::als_files_in_dir(dir)` (sorted), each file through `comp_module` (cache + diagnostics side effects; the document reuses its world); matches by `references::module_key` + decl span; targets in library modules get Java's `posToLocation` uri (`references::pos_uri`). references quick 68 -> 71/80 (full 657 -> 674/794); rename quick 69 -> 72/80 (full 676 -> 691/794). Left: `module`/`open` path-word targets answer 0:0-0:1 in Java (syncimpl#55, stable_ringlead#55), handshake order (G5.4g-4).
  - [x] G5.4g-3 (2026-12-02) rename, single file: `alloy-lsp/src/rename.rs` (distinct uses in source order, then the target's name; Java's NPE (no expr at position) = -32603 `Internal error.`; Java's last-field label quirk for `a, b, c: T`). rename quick 0 -> 69/80, full 0 -> 676/794. Left: sibling-file uses (G5.4g-2), library targets (answer null for now), builtin operators such as `dom` (Java warns `Cannot rename...`, needs the `find` port: syncimpl#60).
  - [x] G5.4g-4 (2026-12-02) Java visit order: `sig A, B extends C { fields } { fact }` visits the parents, fields and appended fact once per name (shared Sig parts, CompModule.visitExpressionsResilient); `resolve.rs` Walker Sig arm repeats per name. handshake#58 (one sig, two names extending Person) now answers both uses. references quick 72 -> 73/80.
  - [x] G5.4g-5 (2026-12-02) `open` path words as references targets (`references.rs` `open_occurrences`, `resolve.rs` `open_spans_to`: target = module file 0:0-0:1, occurrences = opens of that file, enum's implicit `util/ordering` spans the whole enum (`EnumDecl.span`)); enum values resolve (`resolve.rs` collect_globals Enum arm; rename of an enum value = internal error, `is_enum_value`). references 709 -> 744/794, definition 4298 -> 4321/4444, rename 759 unchanged (lsp_best.json updated).
- [ ] G5.4g references + rename: `findAllReferencesGlobally` over `alloyFilesInDir(directory)` (`.als` + Alloy `.md`),
      sibling files parsed through `getCompModuleForFileUri` (with its cache and diagnostics side effects),
      `window/showMessage` warnings; rename's `WorkspaceEdit` (distinct refs + the declaration's label position).
- [x] G5.4h (2026-12-02) workspace/symbol: `server.rs` `workspace_symbol` (Java `folderSymbols` = every `.als`/Alloy `.md` of the directory parsed with `load_checked`, open documents by path, unparsable files skipped; lower-case `contains` filter). `symbols.rs` `module_symbols(.., folder)`: header params are sigs, `run {}`/`check {}` add `run$N` predicates and `check$N` assertions (block targets only), anonymous `assert$N`, `$$Default` (folder mode only) and `Univ` (document mode only); `Decl.end` skips the `)` of a paren group (`parser.rs` `java_end`). workspace quick 1 -> 20/20, full 5 -> 178/199; symbols full 161/199.
- [x] G5.4i (2026-12-02) execute: `ExecuteAlloyCommand` -> `crates/alloy-lsp/src/execute.rs` (SimpleTask1 messages in Java order, response first, RunCompleted, publish clean-up). execute 0 -> 168/186 full, 16/18 quick. Left: stats of the trivial translation (`tree`: 0 vars), library-uri publishes (boolean#78), extra publish after a fixed syntax error (p300-hotel#78), warnings bundle (lists#78); NOTES LSP G5.4i.
  - [~] G5.4i-2 (2026-12-02) stats of constant-folded translations (`tree#36`, 6 steps): BLOCKED. Java prints `N clauses.` from Kodkod's un-folded CNF; Rust folds the circuit and reports 0 clauses. Needs a Kodkod-size port, not a placeholder count (NOTES LSP G5.4i-2).
      Original spec: `ExecuteAlloyCommand` -> background run (`doRun`) streaming `alloy/showExecutionOutput`
      exactly like `solverCallbackMsgToAlloyMsg` turns SimpleReporter callbacks into messages ("Starting the
      solver...", `Executing "<cmd>"`, the `Solver=.. Bitwidth=.. MaxSeq=.. SkolemDepth=.. Symmetry=.. Mode=batch`
      line, `N vars. N primary vars. N clauses. Nms.`, "Writing the XML file...", the verdict sentence + `Nms.`,
      RunCompleted, then publishDiagnostics of the warnings). Numbers, times, solver name and links are masked.
- [x] G5.4j (environment builder, 2026-12-02, merge 872c7b4) the Tauri editor uses the server: `gui/src-tauri/src/lsp.rs`
      hosts `alloy_lsp::Server` in-process (IPC `lsp_call`), `gui/src/lsp.ts` = diagnostics (lint marks), hover,
      F12/Ctrl+click definition, Outline panel, F2 rename (other files after confirmation); mock server +
      `gui/tests/lsp.spec.ts` (7 scenarios). NOT a loop task.
- [x] G5.4l (2026-12-02) symbols gap (goal categories): `symbols.rs` lists `$$Default` in both loads, enums (`Enum` + `EnumMember`
      in declaration order, `syntax.rs` `EnumDecl.name_span/value_spans`), receiver funs by bare name (`pred MapRef.keySet` -> `keySet`),
      `Decl.disj_loc` (a leading `disj` of several names starts the field span; `Loc` now Ord). symbols 161 -> 190/199,
      workspace 178 -> 199/199 (lsp_best.json updated). Goal still open: references 687/794, rename 691/794, hover 4179/4444,
      definition 4202/4444, execute 168/186 (need >=95% each).
- [ ] G5.4k (PHASE 2, DO THIS FIRST) `diag_exact`: Java's syntax-error text comes from CUP's LALR tables. The environment
      builder ported them (2026-12-02): `alloy-core/src/cup_tables.rs` (generated from the 6.2.0 jar by
      `python tools/cup_tables/gen.py`: productions, action/goto rows, `sym::*` = Java `CompSym` ids, `DISPLAY` = the
      `ch` map of `CompParser.syntax_error` read from the jar's bytecode) and `alloy-core/src/lalr.rs` (CUP
      `get_action`/`get_reduce`/parse loop + `syntax_error`/`alloy_confirm`; `lalr::run(&[i16]) -> Outcome::Error{at,
      message}` gives Java's exact message, e.g. `[SIG, LBRACE, EOF]` -> "There are 3 possible tokens that can appear
      here:\nNAME seq this "). What is left is the INPUT: the exact terminal stream Java's parser reads.
  - [x] (2026-12-02 DONE: `alloy-core/src/compsym.rs` `comp_sym_stream(&[Token], eof) -> Vec<Sym>` = scanners A,B,C + outer filter, unit test: every corpus model Rust parses is `Outcome::Accepted`; no score change yet, k-2 wires it) G5.4k-1 `CompSym` token stream: a function in alloy-core that turns a file's text into `Vec<(i16, Pos)>` =
        what `CompFilter.next_token()` hands to CUP: map every Rust lexer token to its `CompSym` id (keywords, operators,
        `ID`, `NUMBER`, `STR`, `EOF`), then port `CompFilter` (reference/.../parser/CompFilter.java, ~460 lines):
        the run/check label rewrite ("ID : RUN ID" -> ..., done by the inner Scanner A), NOT+op merges (NOTEQUALS, NOTIN,
        NOTLT, ...), the 15 multiplicity arrows (e.g. ONE ARROW ONE -> ONE_ARROW_ONE) and NO/ALL/SUM/LONE/ONE/SOME ->
        NO2/... (quantifier form) - in Java's order. Check with `lalr::run`: every corpus model that Java parses must be
        `Outcome::Accepted` (a unit test over reference/models/**/*.als and the extra models is a good oracle: Java
        accepts all but the known syntax-error model). Read `Alloy.lex` (CompLexer) for token-level details
        (e.g. how `seq/Int`, `fun/...`, `$` names, numbers and `@` are lexed).
  - [x] (2026-12-02 DONE: `parser.rs` `cup_refine` in `parse_module`; diag_exact 958 -> 1921/1933; left = 12 steps with a wrong range line, e.g. java-map#73 and sequence#73) G5.4k-2 use it: when the Rust parser reports a syntax error, run `lalr::run` on the stream; when its error
        token is the token Rust stopped at (same position), use its message (Java `syntax_error`: "" when the set is
        empty) and the position rule of `syntax_error(Symbol x)` (x.value Pos / Expr pos / x.pos). Measure with
        `check_lsp.py --cat diag_exact`. Keep the CLI gate green (the CLI harness compares only error kinds).
      (previous text:) `diag_exact`: CUP's expected-token lists need the LALR tables of the jar's `CompParser`.

## G5.5 — visualizer performance (judge: `python harness/check_viz.py --perf`, sequential, not gated)
- [x] G5.5a (environment builder, 2026-12-02) `VizOracle --perf` (warm JVM, median of 5 runs per stage),
      `harness/gen_viz_perf.py` -> `harness/golden_viz_perf.json`, `alloy-rs viz --repeat K`, `check_viz.py --perf`
      (perf = draw ok AND rust <= 1.10*java + 0.5 ms). Baseline (Java = median of 3 JVM runs): perf 759/849, total rust 1204 ms vs java 1127 ms (+6.8%);
      by stage rust/java: model 825/745, graph 242/92, layout 108/222, draw 24/65.
- [ ] G5.5b graph stage is ~2.5x Java (e.g. `extra/book/chapter6/hotel3#0@0/default` graph 1.61 vs 0.22 ms,
      `extra/examples/algorithms/opt_spantree#0@0/default` 0.92 vs 0.15). Find the hot spot (time the pieces of
      `pipeline::run_case` between `on_stage("graph")` and `on_stage("layout")` with `--repeat 200` on one case),
      fix it without changing any output; target: graph-stage sum <= Java's on the full `--perf` run.
      PART DONE (environment builder, 2026-12-02, 83c9c02): `AlloyAtom::compare_to` no longer builds
      `AlloyType::int()/seq_int()` (3 String allocations per comparison, inside every sorted lookup); `MMap` is one
      map per element kind with borrowed lookups (`get_set`, `resolve_set/type/rel`); `viz --repeat` warms up 2 runs
      like Java. graph stage 242 -> 134 ms (java 92), total 1204 -> 1079 ms (java 1127), perf 759 -> 776/849 (measured
      while the LSP loop ran). Profile of `produce()` showed theme lookups + atom comparisons; still left: ~54 other
      `AlloyType::int()/seq_int()/univ()/string()` constructions in non-test code (each allocates; compare names or
      keep shared instances), `edge_label`/`label_of_set` clones, `format!` in `create_edge` uuids.
- [ ] G5.5c model stage (rust 800 vs java 745 ms in total; per case up to 2x, e.g. `ringlead#3@0/magic` 4.2 vs 1.9,
      `stable_ringlead#0@0/default` 2.4 vs 0.75): XML parsing (`xml.rs`, `instance_reader.rs`), instance/model
      building, theme loading for `.thm` cases. With `--repeat 200` the model stage is close to Java on small cases,
      so look at the big ones first.
- [x] G5.5d perf >= 807/849 (95%) on a full `check_viz.py --perf` run. (2026-12-02: 837/849 and 833/849 in two full runs; rust 976 ms vs java 1127 ms.)
- [x] G5.4m-5c (2026-12-02) DONE: root-first error order, call ambiguity across module instances, let-var error, ambiguity range end (`sema.rs`, `jtype.rs`). Full: references 772/794, rename 771, hover 4347, definition 4393, symbols 197, commands 597, execute 180: every category >= 95% = GOAL.
