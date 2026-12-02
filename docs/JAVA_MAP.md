# Java → Rust map

Roots: `CORE` = `reference/alloy-java/org.alloytools.alloy.core/src/main/java/edu/mit/csail/sdg`,
`KK` = `reference/alloy-java/org.alloytools.pardinus.core/src/main/java/kodkod`.
Sizes are Java line counts (to plan how many iterations a port takes). Update the Rust column as you go.

## Front-end → `crates/alloy-core`
| Java | lines | Rust | notes |
|---|---|---|---|
| `org.alloytools.alloy.core/parser/Alloy.lex` | 257 | `lexer.rs` | JFlex spec: token list, keywords, comments |
| `org.alloytools.alloy.core/parser/Alloy.cup` | 1159 | `parser.rs` | CUP grammar; precedence table at the top; actions call CompModule |
| `CORE/parser/CompModule.java` | 2721 | `module.rs`, `sema.rs`, `loader.rs` | module building, opens, sig/func/fact/command resolution |
| `CORE/parser/CompUtil.java` | 484 | `lib.rs`, `loader.rs` | `parseEverything_fromFile`, recursive file loading |
| `CORE/parser/CompFilter.java` | 465 | `lexer.rs`, `parser.rs` | token post-processing: `!in` merge in `parser.rs` (`compare_level`), quantifier detection and `one ->` arrows |
| `CORE/parser/Macro.java` | ~150 | `sema.rs`, `exact/visit.rs` | `let` macros (substituted lazily as expressions) |
| `CORE/ast/Expr*.java` | ~4000 | `sema.rs`, `types.rs` | resolved expression IR + `resolve()` typing + `jtype` |
| `CORE/ast/Type.java` | 1305 | `types.rs`, `jtype.rs` | relational types (union of product types) |
| `CORE/ast/Sig.java` | 1059 | `sema.rs` | sig hierarchy, fields |
| `CORE/ast/Command.java`, `CommandScope.java` | 389 | `lib.rs` (`CommandInfo`) | `toString()` is what `scope_string` must equal |
| `CORE/ast/Func.java`, `Decl.java`, `Attr.java` | ~700 | `sema.rs` | |
| `CORE/alloy4/{Pos,Err,ErrorSyntax,ErrorType,ErrorFatal}.java` | small | `error.rs` | done |
| `org.alloytools.alloy.core/src/main/resources/models/util/*.als` | | `lib/util/*.als`, `stdlib.rs` | done (embedded) |

## Translator → `crates/alloy-translate`
| Java | lines | Rust | notes |
|---|---|---|---|
| `CORE/translator/TranslateAlloyToKodkod.java` | 1623 | `exact.rs`, `exact/{facts,visit}.rs`, `resolve.rs` | visitor Alloy Expr → Pardinus AST; `execute_command` / `count_solutions` in `lib.rs` |
| `CORE/translator/ScopeComputer.java` | 538 | `scope.rs` | per-sig scopes, bitwidth, maxseq |
| `CORE/translator/BoundsComputer.java` | 505 | `exact/bounds.rs` | atoms, lower/upper bounds, sig/field relations, symbolic bounds |
| `CORE/translator/A4Solution.java` | 2209 | `exact/instance.rs`, `exact.rs` | setup, solving, atom renaming (`rename`), sig/field/skolem evaluation |
| `CORE/translator/Simplifier.java` | 338 | `exact/simplify.rs` | partial-instance inference |
| `CORE/translator/A4Options.java` | ~200 | `lib.rs` (`Options`) | defaults: `symmetry=20`, `skolem_depth=0`, `no_overflow=false`, `unrolls=-1` (all wired) |

## Kodkod / Pardinus → `crates/pardinus` & `crates/satsolver`
| Java | lines | Rust | notes |
|---|---|---|---|
| `KK/ast/*` | 5261 | `pardinus/src/ast.rs`, `annotate.rs`, `replace.rs` | Relation, Variable, Expression, Formula, IntExpression, Decls |
| `KK/instance/*` | 3432 | `pardinus/src/instance.rs` | Universe, Tuple, TupleSet, Bounds, Options, Problem |
| `KK/engine/bool/*` | 5952 | `pardinus/src/bool.rs` | `Factory` (`CBCFactory` flat pool + structural hashing), `eval_bv`, `BooleanMatrix`, two's complement `Int`, `DefCond` |
| `KK/engine/fol2sat/Translator.java` | 777 | `pardinus/src/translator.rs` | `resolve`, `translate_circuit`, `emit_cnf`, `solve_portfolio` (4-thread `BatSat` + model verification), `count_all`/`count_projected`, `first_instance` |
| `KK/engine/fol2sat/FOL2BoolTranslator.java` + `LeafInterpreter.java` + `FOL2BoolCache.java` | ~2000 | `pardinus/src/fol2bool.rs` | core translation, primary variable allocation, node caching |
| `KK/engine/fol2sat/Bool2CNFTranslator.java` | 413 | `pardinus/src/cnf.rs` | iterative polarity + Plaisted-Greenbaum CNF, `SolverSink`, `ClauseBuffer`, `verify_cnf_model` |
| `KK/engine/fol2sat/SymmetryDetector.java`, `SymmetryBreaker.java` | ~900 | `pardinus/src/symmetry.rs` | partition detection (`JHashMap`), matrix symmetry breaking, `SbpOrder` (`JavaOrder`/`ArityDecl`/`DeclOrder`/`NoSbp`) |
| `KK/engine/fol2sat/Skolemizer.java` | 607 | `pardinus/src/replace.rs` | skolemization (`skolem_depth`) & predicate inlining |
| `KK/engine/Evaluator.java` | 297 | `pardinus/src/translator.rs` (`evaluate`) | constant expression evaluation |
| `KK/engine/ltl2fol/*`, `KK/engine/TemporalPardinusSolver.java` | ~3100 | `pardinus/src/temporal.rs` | LTL2FOL, `TemporalBoundsExpander`, `solve` (portfolio + max-length probe), `canonical_lasso`, `count_solutions` |
| `KK/engine/satlab/SATSolver.java` | | `crates/satsolver` + `crates/batsat` | pure-Rust `BatSat` (binary watches + `simp.rs` variable elimination + model extension) |

## GUI visualizer → `crates/alloy-viz` (planned; judge `harness/check_viz.py`, plan `docs/GUI_PORT.md`)
`VIZ` = `reference/alloy-java/org.alloytools.alloy.application/src/main/java/edu/mit/csail/sdg/alloy4viz`, `GR` = `.../sdg/alloy4graph`.
The 6.2.0 jar differs from this source only in `StaticGraphMaker.produceGraph` (see `harness/SCHEMA_VIZ.md`).
| Java | lines | Rust | notes |
|---|---|---|---|
| `VIZ/VizState.java` (theme model fields) + `VIZ/StaticThemeReaderWriter.java` (parseView, model-level keys) | 777 + 628 | `crates/alloy-viz/src/theme.rs` | partial (G1.6a + G2.3-pre): projection, flags, type labels, numberatoms, `getVizName` theme branch; `MMap` node maps (nodeColor/nodeStyle/shape/nodeVisible/hideUnconnected/showAs*) with `resolve`, per-atom `node_color_for`/`node_style_for`/`shape_for`/`node_visible_for`; edge maps, `applyDefaultVar` (`apply_default_var`, G2.3d-c2a) done; theme graph attributes (`parse_node_viz`/`parse_edge_viz`, set/relation children) done (G1.6b); `fontsize` (`font_size`, `set_font_size` = VizState.setFontSize, G3.7a) done; `constraint` not stored |
| `CORE/alloy4/XMLNode.java` | 656 | `crates/alloy-viz/src/xml.rs` | ported (G1.1): parser, pushback/line/column, Java error text; `XmlNode::from_file` |
| `VIZ` pipeline order (`VizGraphPanel`/`GraphViewer` ctor, harness `VizOracle.makeState`/`vizCase`) | — | `crates/alloy-viz/src/pipeline.rs` | ported (G5.2a): `run_case(XmlSource, CaseOptions, metric, on_stage)` → typed `VizCase` (model, graph, layout, draw) with stage errors; `viz_cmd.rs` only serializes |
| `CORE/alloy4/Util.java` (slashComparator) | — | `crates/alloy-viz/src/util.rs` | ported (G1.2a): Java compareTo / compareToIgnoreCase on UTF-16 units |
| `VIZ/Alloy{Element,NodeElement,Type,Set,Relation,Atom,Tuple}.java` | ~900 | `src/element.rs` (Type, Atom), `src/relation.rs` (Element enum, Set, Relation), `src/tuple.rs` (Tuple), `src/util.rs` (`slash_comparator`) | G1.2a/b ported: AlloyType, AlloyAtom, AlloySet, AlloyRelation, AlloyTuple (compare/toString/project); theme-name branch pending (G1.6) |
| `VIZ/AlloyModel.java` | 349 | `crates/alloy-viz/src/model.rs` | ported (G1.2c): sorted types/sets/relations (TreeSet dedup), hierarchy, subtype queries, lookups |
| `VIZ/AlloyInstance.java` | 348 | `crates/alloy-viz/src/instance.rs` | ported (G1.2d): constructor filters, atom2sets/set2atoms/type2atoms/rel2tuples, accessors; `originalA4` not ported |
| `VIZ/StaticInstanceReader.java` | 549 | `crates/alloy-viz/src/types.rs` | partial: builtin preamble, `makeType`, `sig(PrimSig)`, `ts` (`types.rs`, G1.4a); primitive-sig `atoms()` + `atom2sets`/`string2atom` (`atoms.rs`, G1.4b-1); `setOrRel`, `makeSet`/`makeRel`, `nonempty` (`sets.rs`, G1.4b-2); non-meta driver of the constructor (Int/seq atoms, sig types, top-level atoms, subset sets, fields, skolems) in `static_reader.rs` (G1.4b-3a); meta branch (`sigMETA`, meta sets, field rels, `in`/`=`, `extends`/`member` tail, builtin pruning) in `meta_reader.rs` (G1.4b-3b, unit tests only); model + instance assembly (`AlloyModel(...)`, `AlloyInstance(...)`, `nonempty` incl. types) in `instance_reader.rs::read_instance` (G1.4b-3c-a); `viz_cmd.rs` wiring done (G1.4b-3c-b): `model` section for `default` without projection, 211/225; String builtin atoms in `atoms.rs::string_atoms` (G1.4b-4c), default 225/225 |
| `CORE/translator/A4SolutionReader.java` (object side: parseSig atom closure, field/skolem columns + tuple sets) | 525 | `crates/alloy-viz/src/solution.rs` | ported (G1.3b): `build_states` → per-state sigs (index-based parents, closure atoms), fields, skolems |
| `CORE/translator/A4Solution.java` (`rename`, `isOrder`: atom names `Sig$i` run by the reader's `solve`) | — | `crates/alloy-viz/src/rename.rs` | ported (G1.4b-4b): sig atoms renamed children-first, chain order from `next`/`prev` fields; no `unused` atoms yet |
| `CORE/translator/A4SolutionReader.java` (XML side) | 525 | `crates/alloy-viz/src/raw.rs` | partial (G1.3a): header, sigs/fields/skolems/tuples per state, Java validation; object side (G1.3b) in `solution.rs` |
| `VIZ/AlloyProjection.java`, `StaticProjector.java` | 325 | `alloy-viz/src/projection.rs` | projection over top-level types (model + instance) |
| `VIZ/VizState.java` | 777 | — | theme state (`resetTheme` defaults, `MMap`/`MInt`/`MString` resolve via super types) |
| `VIZ/StaticThemeReaderWriter.java` | 628 | — | `.thm` files |
| `VIZ/Magic{Layout,Color,Util}.java` | 696 | `alloy-viz/src/magic.rs` (model-level steps: projection, enumeration + `/Ord` visibility, type label trimming; `nodeShape`, `nodeColour`, `skolemColour` (BOLD + label after last `_`)) | "Magic Layout" button |
| `VIZ/StaticGraphMaker.java` | 471 | `static_graph.rs` (`produce`: edge loop, nodes, `edges_as_attribute`, `attribs` merge, legends; magic node colours, shapes and skolem styles in); `viz_cmd.rs::graph_section` | instance + theme → Graph; level `graph` (436/789) |
| `GR/Dot{Color,Shape,Style,Palette,Direction}.java` | 566 | `dot.rs` (G2.1, icons not ported) | enums, palettes |
| `GR/GraphNode.java`, `GraphEdge.java` | 1606 | `graph.rs` (data model, G2.2); `bounds.rs` = `calcBounds` per shape + self-loop reserve (G3.1); routing pending | edge routing (G3.4) |
| `GR/Graph.java`, `Curve.java`, `AvailableSpace.java` | 1529 | `layout.rs` = layout steps 1–5 (G3.2) and the `Graph.layout()` driver (G3.6a); `xpos.rs` = x/y assignment (G3.3); `curve.rs` = `Curve` (G3.4a); `avail.rs` = `AvailableSpace` (G3.4b-1); `relayout.rs` = `free` + straighten branch of `relayout_edges` (G3.4b-2a); `edgepath.rs` = `GraphEdge.resetPath` + collision passes (G3.4b-2b); `label.rs` = `GraphEdge.repositionLabel` (G3.4b-3a); `outline.rs` = `GraphNode.contains` (Polygon + Path2D winding, G3.4b-3b-1); `edgepath.rs` also has `relayout_edges_layer(int)` (G3.4b-3c, Graph.java:942) and the shared arrow/label pass; `arrowhead.rs` = `layout_arrowHead` (G3.4b-3b-2), `bound.rs` = `recalcBound` + `Frame` (top/bottom/left/totalWidth/totalHeight, G3.4c; uses getWidth/getHeight/getReserved, G3.6b); `dot_export.rs` = `Graph.toString`/`GraphNode`/`GraphEdge.toString`/`esc` (G3.5) | Sugiyama-style layout, DOT export; level `layout` |
| `VIZ/VizGUI.java`, `VizGraphPanel.java`, `VizCustomizationPanel.java`, `VizTree.java`, `GR/GraphViewer.java` | ~4800 | — | Swing UI: not ported 1:1 (new front end) |
| `GR/Artist.java` (graphics mode) | 329 | `crates/alloy-viz/src/node_draw.rs` = `GraphNode.draw` (G3.8b); `crates/alloy-viz/src/edge_draw.rs` = `GraphEdge.draw`/`drawLabel`/`drawArrowhead` (G3.8c); `crates/alloy-viz/src/draw.rs` | display-list types + `Artist` (G3.8a): translate, set(DotStyle), colour, font, string, circles, line, shape, curve, smooth; `crates/alloy-viz/src/graph_draw.rs` = `Graph.draw` (G3.8d, unhighlighted call only) | display-list types + `Artist` (G3.8a) |
| `alloy4whole/SimpleGUI.java` (`doRun`, `text.takeSnapshot()`), `SimpleReporter.java` (verdict text) | ~3500 | `gui/src-tauri/src/backend.rs`, `gui/src/present.ts`, `alloy_core::parse_everything_from_text` | Tauri app (G5.2) |

## LSP → `crates/alloy-lsp` + `crates/alloy-core` (judge `harness/check_lsp.py`)
| Java (`org.alloytools.alloy.core` / `lsp`) | Rust |
|---|---|
| `alloy4.Pos` x/y/x2/y2 (1-based, end exclusive) | `alloy-core/src/lexer.rs` `Token.end_line/end_col` (set after each token), `syntax.rs` `Span{start,end}` |
| `Sig.pos` (name .. closing brace), `Sig.labelPos` | `SigDecl.name_spans`, `SigDecl.end` (`parser.rs` `sig`) |
| `Field.pos` (name .. type), `Field.labelPos` | `Decl.name_spans`, `Decl.end` (`parser.rs` `decl`) |
| `Func.pos` (`pred`/`fun` .. `}`), `Func.labelPos` | `Func.name_span`, `Func.end` (`parser.rs` `func`) |
| `Assert.pos` / `labelPos`, `Macro.pos` / `namePos` | `Assert.name_span/end`, `Macro.name_span/end` (`parser.rs` `assert`, `macro_decl`) |
| `Command.pos` (label or keyword .. scopes, no `expect`), `Command.commandKeyword.pos` | `Command.start`, `Command.end`, `Command.keyword_span` (`parser.rs` `command`) |
| LSP server (`AlloyTextDocumentService`) | `alloy-lsp/src/server.rs` (framing `rpc.rs`, URIs `uri.rs`) |
| `fileUrisOfLastPublishedDiagnostics` (HashSet order) / `child.toURI()` | `alloy-lsp/src/jset.rs` `JavaStringSet`, `uri.rs` `file_to_uri` |
| `AlloyTextDocumentService.moduleSymbols` + `Lsp4jUtil.newSymbolInformation` + `posToLocation` | `alloy-lsp/src/symbols.rs` `module_symbols` (root module only) |
| `AlloyTextDocumentService.documentSymbol` + `getCompModuleForFileUri` (cache, publish on error, `latestFileUrisWithSyntaxError`) | `alloy-lsp/src/server.rs` `document_symbol`, `comp_module`, `diagnostic`, `token_end` |
| `AlloyTextDocumentService.getCommands` + `codeLens` + `documentLink` + `ListAlloyCommands` (`commandsListResult`), `CompModule.addDefaultCommand` (`Default` at `Pos.UNKNOWN`) | `alloy-lsp/src/commands.rs` (`get_commands`, `code_lenses`, `document_links`, `commands_list_result`, `unknown_pos`); `server.rs` `commands_of` |
| `Ast.Expr.explain` of a let variable inside an appended sig fact (`all this: Sig` wrapper) | `alloy-core/src/jtype.rs` `local_explain_text` (binds each `sig_facts` this-variable first) |
| `Alloy.cup` `report_error` ("There are N possible tokens...") | `alloy-core/src/parser.rs` `cup_syntax_message`, `err_expected`, `SIG_START`/`EXPR_START` (expected-token sets approximated, not CUP LALR) |
| `Func.explain` (opened module, alias label) / `Sig.explain` of a header param / `ExprVar.explain` of a `let` | `alloy-lsp/src/hover.rs` `func_hover`, `hover` (header params), `alloy-core/src/sema.rs` Let branch -> `note_local_decl` |
| `AlloyTextDocumentService.references` / `findAllReferences` (root module, G5.4g-1) | `alloy-lsp/src/references.rs` `references` -> `alloy-core/src/resolve.rs` `all_name_refs`, `decl_name_at`, `local_decl_at` |
| `CompUtil.parseEverything` -> `CompModule.resolveAll` (typecheck at load; LSP `getCompModuleForFileUri` keeps `Type` errors) | `alloy-lsp/src/server.rs` `comp_module` -> `alloy-core/src/sema.rs` `build` |
| `SimpleReporter.solve` (temporal `startStep..seenStep steps.` prefix) | `alloy-lsp/src/execute.rs` `run_command`; `seen_step` from `alloy-translate/src/exact/instance.rs` (pardinus `TemporalSolution.steps`) |
| `CompModule.populate` resolution 2, sig body (`this.f` only if overlapping) | `alloy-core/src/sema.rs` `field_ref_mode2`, `sigs_overlap` |
| `CompModule.populate` resolution 2, receiver body (rootsig == null: `this.f` and `f`) | `alloy-core/src/sema.rs` `receiver_candidates_mode2`, `recv_sig` |
| `CompModule.find` name case + `Expr.referenced()` for root-module names (locals shadow sigs/fields/funs/macros/asserts) | `alloy-core/src/resolve.rs` `resolve_at` (surface tree; opens and enum values not yet) |
| `AlloyTextDocumentService.hover/definition/references/rename` (the `getCompModuleForFileUri` call and its `Err` branches: `showMessage` warnings) | `alloy-lsp/src/server.rs` `module_side_effects`, `references`, `rename`, `show_warning` (answers still TODO) |
| `AlloyTextDocumentService.definition` + `getCurrentWordSelectionAsPos` / `getCurrentWordSelection` / `inWord` (OurSyntaxWidget) + `Pos.toStartEnd` | `alloy-lsp/src/definition.rs` `definition`, `selection_anchor` (root-module targets only; `Decl.loc..end` / `Func.loc..end` / `SigDecl.end` ranges) |
| `CompModule.visitExpressionsResilient` skips `open` args; command `run name` and scope `for 2 Sig` names referenced (`Command.pos`, `TypeScope` sig) | `alloy-core/src/resolve.rs` `Walker::paragraph` (Command branch), `parser.rs` `command` (`target_span`), `typescope` (`sig_span`) |

## Where things actually live now (2026-11-24)
| Java | Rust |
|---|---|
| `CompModule.resolveModules` (merge identical instances) | `alloy-core/src/loader.rs` `merge_instances` |
| `CompModule.populate` (name resolution, penalties, `this.f`) | `alloy-core/src/sema.rs` `name`, `field_ref`, `lookup_any`; `jtype.rs` `check_calls` |
| `ExprChoice` resolution by type | `alloy-translate/src/resolve.rs` + `exact/resolve.rs` |
| `BoundsComputer` + `ScopeComputer` + `Simplifier` | `alloy-translate/src/scope.rs`, `exact/bounds.rs`, `exact/simplify.rs` |
| `TranslateAlloyToKodkod` (`makeFacts`, `visitThis`, `isIn`) | `alloy-translate/src/exact.rs`, `exact/facts.rs`, `exact/visit.rs` |
| `SymmetryDetector` / `SymmetryBreaker` | `pardinus/src/symmetry.rs` (`partition`, `break_matrix_symmetries`, `generate_sbp`, `SbpOrder`) |
| `Skolemizer` (`skolemDepth`) & `PredicateInliner` | `pardinus/src/replace.rs` |
| `FOL2BoolTranslator` + `CBCFactory` + `Bool2CNFTranslator` | `pardinus/src/fol2bool.rs`, `bool.rs`, `cnf.rs` |
| Portfolio solving + verification + `--count` | `pardinus/src/translator.rs` (`solve_portfolio`, `verify_cnf_model`, `eval_bv`, `count_all`, `count_projected`, `first_instance`) |
| Temporal solving + counting | `pardinus/src/temporal.rs` (`ltl2fol`, `expand`, `solve`, `canonical_lasso`, `count_solutions`) |
| `A4Solution` atom renaming & evaluation | `alloy-translate/src/exact/instance.rs` |
| SAT solver (replacing SAT4J) | `satsolver` (`BatSat` over vendored `batsat` with binary watches, positive/negative initial polarities, geometric/Luby restarts, `simp.rs` BVE) |

## LSP (hover)
| Java | Rust |
|---|---|
| `AlloyTextDocumentService.hover` (sig references) | `crates/alloy-lsp/src/hover.rs` `hover` (G5.4f-1) |
| `ExprVar.explain` of a let/quantifier variable whose bound uses outer variables (`Type.explain` of the walked env) | `alloy-core/src/jtype.rs` `local_explain_text` (G5.4f-8) |
| `Sig.explain()` (sigs, incl. realFields loop) | `crates/alloy-lsp/src/hover.rs` `sig_explain` |
| `Type.join(f.type)` + `Type.toString()` of a field line | `crates/alloy-core/src/jtype.rs` `field_join_text` |
| `Type.fold()` / `fold(entries, a, i)` | `crates/alloy-core/src/jtype.rs` `Hier::fold`, `Hier::fold_at` |
| `Expr.referenced()` for a sig name | `crates/alloy-core/src/resolve.rs` `resolve_at` + `sig_decl_of_name` |

## LSP (references, open path words, enums)
| Java | Rust |
|---|---|
| `CompModule.addEnum` (implicit `open util/ordering`, pos = enum decl) | `alloy-core/src/parser.rs` `enum_decl` (`EnumDecl.span`), `resolve.rs` `collect_globals` (enum + values) |
| `AlloyTextDocumentService.references` on a `ModuleReference` | `alloy-lsp/src/server.rs` `references`, `references.rs` `open_occurrences`, `resolve.rs` `open_spans_to` |
| rename of an enum value (NPE) | `resolve.rs` `is_enum_value`, `server.rs` `rename` |

## LSP (definition)
| Java | Rust |
|---|---|
| `AlloyTextDocumentService.definition` (name -> declaration, incl. opened modules) | `crates/alloy-lsp/src/definition.rs` `definition` |
| `CompModule.find` + `referenced()` across `open`s (`alias/name`, root then direct opens) | `crates/alloy-core/src/resolve.rs` `resolve_in_world` |
| library module file under the alloy home (`filePathToUri`) | `crates/alloy-lsp/src/definition.rs` `module_uri` |

## LSP hover (G5.4f-3)
| Java | Rust |
|---|---|
| `Func.explain` | `alloy-core/src/jtype.rs` `func_explain_text` |
| `Assert.explain` | `alloy-lsp/src/hover.rs` `hover` (Assert arm) |
| `AlloyTextDocumentService.hover` (pred/fun) | `alloy-lsp/src/hover.rs` `func_hover`, `alloy-core/src/resolve.rs` `func_decl_of_name` |

## LSP hover (G5.4f-4, locals)
| Java | Rust |
|---|---|
| `ExprVar.explain` (quantifier, comprehension, parameter variables) | `alloy-core/src/jtype.rs` `local_explain_text` |
| `Type.explain` (stored product types joined by `->`, no braces) | `alloy-core/src/jtype.rs` `Hier::explain` |
| `ExprVar.type` = `decl.expr.type` | `alloy-core/src/sema.rs` `LocalDecl` / `note_local_decl` (root module only) |
| `AlloyTextDocumentService.hover` (local) | `alloy-lsp/src/hover.rs` `local_hover` |

### LSP hover (G5.4f-5)
| Java | Rust |
|---|---|
| `Field.explain` (Sig.java) | `alloy-core/src/jtype.rs` `field_explain_text`; `alloy-lsp/src/hover.rs` `field_hover` |
| field declaration at a name | `alloy-core/src/resolve.rs` `field_decl_of_name` |

### LSP hover (G5.4f-6, opened-module sigs)
| Java | Rust |
|---|---|
| `Sig.explain` of a sig reached through an open (label `alias/Name`) | `alloy-lsp/src/hover.rs` `sig_hover_in_module`, `sig_explain(.., label, module)` |
| `CompModule.find` resolving through the opens | `alloy-core/src/resolve.rs` `resolve_in_world` (used by hover now) |

| Java | Rust |
|---|---|
| `AlloyTextDocumentService.rename` (single file, G5.4g-3) | `alloy-lsp/src/rename.rs` `rename`, `label_position`; `references.rs` `find_target` |

## LSP (references, rename; G5.4g-1/2)
| Java | Rust |
|---|---|
| `AlloyTextDocumentService.references` (target first, then each occurrence) | `crates/alloy-lsp/src/server.rs` `references` |
| `findAllReferencesGlobally` over `alloyFilesInDir(dir)` (each file via `getCompModuleForFileUri`, `continueOnError`) | `crates/alloy-lsp/src/server.rs` `occurrences_globally`, `search_dir` |
| `alloyFilesInDir` / `isAlloyMarkdownFile` | `crates/alloy-lsp/src/references.rs` `als_files_in_dir` |
| `Pos.equals` (filename + span) for `referenced().pos()` | `crates/alloy-lsp/src/references.rs` `module_key`, `Target`, `occurrences` |
| `posToLocation` of a library declaration (`file:///D:/$alloy4$/models/...`) | `crates/alloy-lsp/src/references.rs` `pos_uri` |
| `AlloyTextDocumentService.rename` edits (`refs.distinct()` + label, grouped per file) | `crates/alloy-lsp/src/rename.rs` `changes`, `label_position`; `server.rs` `rename` |
| `CompModule.find` on an `open` path word -> `Open.setResolvedFilePath` `ModuleReference` (hover `module \$alloy4$\models\...`, definition `Pos(fileName,1,1,1,1)`) | `alloy-core/src/resolve.rs` `open_target_at`; `alloy-lsp/src/hover.rs` `hover`; `alloy-lsp/src/definition.rs` `jar_file_name`, `definition` |
| `CompModule.visitExpressionsResilient` visits each `Sig` of `sig A, B extends C {..} {..}` (one per name; parents, fields and the appended fact shared) | `crates/alloy-core/src/resolve.rs` `Walker::paragraph` (Sig arm, repeated per name) -> `all_name_refs` |

## LSP workspace/symbol (G5.4h)
| Java | Rust |
|---|---|
| `AlloyTextDocumentService.symbol` (WorkspaceService) | `alloy-lsp/src/server.rs` `workspace_symbol` |
| `AlloyTextDocumentService.folderSymbols` + `alloyFilesInDir` | `server.rs` `workspace_symbol` + `references.rs` `als_files_in_dir` |
| `CompUtil.parseEverything_fromFile` (no cache) | `server.rs` `load_checked` |
| `moduleSymbols` (folder vs document load) | `alloy-lsp/src/symbols.rs` `module_symbols(.., folder)` |
| `CompModule.addCommand` anonymous `run$N` / `check$N` | `symbols.rs` (block targets only) |
| `CompModule.addAssertion` anonymous `assert$N` | `symbols.rs` assertions loop |
| `CompModule.addDefaultCommand` (`$$Default`) | `symbols.rs` `$$Default` (both loads, after the funcs) |
| `Sig.getAllSigs` enum `Enum` + `EnumMember` symbols; `Func.label` (receiver dropped); `Decl.span()` leading `disj` | `symbols.rs` (`EnumDecl.name_span/value_spans`, `Decl.disj_loc`) |
| `Alloy.cup` `LPAREN Expr RPAREN` keeps inner pos | `alloy-core/src/parser.rs` `java_end` |

## LSP (execute, G5.4i)
| Java | Rust |
|---|---|
| `AlloyTextDocumentService.ExecuteAlloyCommand` | `alloy-lsp/src/server.rs` `execute_alloy_command` (answered in `handle`: response first) |
| `AlloyTextDocumentService.doRun` + worker `getWorkerCallback` (`done`/`fail`/`publishDiagnostics`) | `server.rs` `do_run`, `publish_last_diagnostics` |
| `SimpleReporter.SimpleTask1.run` (one command), `SimpleReporter.translate/solve/resultSAT/resultUNSAT` | `alloy-lsp/src/execute.rs` `run_command` (`ExecMsg` = `AlloyLSMessage`) |
| `AlloyTextDocumentService.solverCallbackMsgToAlloyMsg` (sat/unsat/translate/solve texts) | `execute.rs` `run_command` (texts written directly) |
| `A4Solution` bitwidth/maxseq in `translate` | `alloy-translate/src/exact/instance.rs` `ExactOutcome.bitwidth/maxseq` -> `Solution.bitwidth/maxseq` |


## LSP name resolution mode 2 (G5.4m-1)
| Java | Rust |
|---|---|
| `CompUtil.parseEverything_fromFile(..., resolution 2)` (LSP) | `alloy-core/src/sema.rs` `build_with_mode(mods, 2)`; `alloy-lsp/src/server.rs` `load_checked` |
| `CompModule.populate`, `resolution == 2`, field candidates (`THIS.join(f)` vs plain `f`) | `sema.rs` `field_ref_mode2`, Name arm (no penalty in mode 2) |
| `ExprChoice` "This name is ambiguous due to multiple matches" | `jtype.rs` `check_ambiguous_names` (reason `field S <: this.f`) |

## LSP (alias clash, G5.4m-3)
| Java | Rust |
|---|---|
| `CompModule.addOpen` "You cannot import two different modules / using the same alias." (pos = `o.merge(c.pos)`) | `alloy-core/src/loader.rs` `load_one` (after parse) + `alloy-core/src/parser.rs` `parse_module` (`integer_clash`, raised before a later syntax error) |
| `Alloy.cup` `Spec ::= ... OPEN Name AS Name` span | `alloy-core/src/parser.rs` `open` (`Open.end`) -> `AlloyError.end`; `alloy-lsp/src/server.rs` `diagnostic` |

## LSP ambiguous bare names (G5.4m-4)
| Java | Rust |
|---|---|
| `CompModule.resolveFuncBody` (bodies grouped by name, first occurrence) + `ExprChoice` ambiguity error with `Pos` | `alloy-core/src/sema.rs` `check_identical_overloads` (`name_rank`, first use in that order wins) |
| `CompModule.populate` / `ExprChoice` candidates of a bare name (own module first, then opened copies) | `sema.rs` `name()` pushes `ShadowedUse { group, pos, owner: cur_func }` |


## LSP: opened-module params (G5.4m-5)
| Java | Rust |
|---|---|
| `CompModule.getRawNQS` (sigs/funcs only, no PARAMs) | `alloy-core/src/sema.rs` `collect_public` |

## LSP printers (G5.4m-6q)
| Java | Rust |
|---|---|
| `Expr.toString(sb,-1)`, `ExprUnary/ExprBinary/ExprCall/ExprConstant` toString | `alloy-core/src/print.rs` `expr_text` (None for unported forms) |
| `Type.toString` (no fold, no PrimitiveBoolean) | `alloy-core/src/print.rs` `type_text` |

| ExprBadCall.span / ExprChoice.complain (LSP error range) | `alloy-core/src/sema.rs` `CallSpan`, `call_span`, `ast_span`; `jtype.rs` `check_calls` |
| `ExprBadCall.make` / `ExprChoice.complain` text | `alloy-core/src/jtype.rs` `Typer::bad_call_text` (candidates from `sema.rs` `CallSpan.1`; printers `print.rs`) |
| `ExprChoice.resolveHelper` ambiguity of identical-signature calls (two instances of one module) | `alloy-core/src/jtype.rs` `Typer::walk` (`fail_ambig`), message in `check_calls` `fail` |
| `ExprLet.make` (erroneous bound -> let var type EMPTY -> "failed to be typechecked <pos>") | `alloy-core/src/jtype.rs` `fail_let` / `fail` and `sema.rs` `ShadowedUse.let_var` |
| `CompModule.resolveAll` module order (root first, first error wins) | `alloy-core/src/sema.rs` `check_identical_overloads` key + `build` (root call error beats a sibling ambiguity) |

| LSP/syntax errors | Java | Rust |
|---|---|---|
| `CompFilter` (scanners A/B/C + outer) | `parser/CompFilter.java` | `alloy-core/src/compsym.rs` `comp_sym_stream` |
| CUP tables / `syntax_error` | jar `CompParser` | `alloy-core/src/{cup_tables,lalr}.rs` |

| Java (LSP syntax error text) | Rust |
|---|---|
| `CompParser.syntax_error(Symbol)` / `alloy_confirm` | `alloy-core/src/lalr.rs` `expected`; wired by `parser.rs` `cup_refine` |
| `CompFilter.next_token` | `alloy-core/src/compsym.rs` `comp_sym_stream` |
