//! Port of the function selection behind the GUI's `$name` skolems: `A4SolutionWriter.writeInstance` (the
//! `extraSkolems` loops) fed with `CompModule.getAllReachableUserDefinedFunc()` (`SimpleReporter.writeXML`).
//!
//! G4.1a: candidate list. G4.1b: per-state tuples (`gui_macro_tuples`). G4.1c: `pastDepth` unrolls
//! (`gui_unrolls`, `gui_state_count`). The XML emission with `<types>` (G4.1d) comes later.

use crate::eval::expr::eval_expr_horizon;
use crate::eval::temporal::TimeHorizon;
use crate::eval::{AtomIdx, TraceEnv, Value};
use alloy_core::error::{AlloyError, ErrorKind};
use alloy_core::jtype;
use alloy_core::loader::LoadedModule;
use crate::exact::Hier;
use crate::xml::{XmlGuiFunc, XmlState};
use alloy_core::sema::{FuncId, Model, RExpr, SigId, SigKind, SIG_NONE, SIG_STRING};
use alloy_core::syntax::{BinOp, UnOp};

/// G4.1d: the `$name` skolems of `A4SolutionWriter.writeInstance` for one trace, ready for `XmlData::gui_funcs`,
/// plus the extra XML states the GUI writes after the solver's own (`pastDepth` unrolls, G4.1d-b3; the caller
/// appends them to `XmlData::states`). `skolem_labels` / `strings` as in [`gui_states`].
/// Java: the `extraSkolems` loop with `f.call()` (static type, no growth) and `getAllReachableUserDefinedFunc`.
pub fn gui_xml_funcs(
    modules: &[LoadedModule],
    model: &Model,
    env: &TraceEnv,
    skolem_labels: &[String],
    strings: &[String],
) -> Result<(Vec<XmlGuiFunc>, Vec<XmlState>), AlloyError> {
    let cands = gui_macro_funcs(modules, model);
    let unrolls = gui_unrolls(model, &cands);
    let k = env.states.len();
    let count = gui_state_count(k, env.loop_state, unrolls);
    let extra = if count > k {
        gui_states(model, env, unrolls, k..count, skolem_labels, strings)?
    } else {
        Vec::new()
    };
    let tuples = gui_macro_tuples(model, env, &cands)?;
    let rets = jtype::func_return_types(model);
    let mut out = Vec::with_capacity(cands.len());
    for (c, per_state) in cands.iter().zip(tuples) {
        let Some(jt) = rets.get(c.func as usize).and_then(|t| t.as_ref()) else {
            continue;
        };
        let jt = crate::exact::JType { entries: jt.entries.clone() };
        let types: Vec<Vec<SigId>> = Hier { model }
            .fold(&jt)
            .into_iter()
            .filter(|r| !r.is_empty() && !r.contains(&SIG_NONE))
            .collect();
        if types.is_empty() {
            continue;
        }
        out.push(XmlGuiFunc {
            label: c.label.clone(),
            is_private: c.is_private,
            types,
            tuples: per_state,
        });
    }
    Ok((out, extra))
}

/// G4.1d-b2: XML states `range` of a trace, read from the evaluator instead of the instance. Java:
/// `A4SolutionWriter.writeInstance` writes instance `i` with `writeSig` (`sol.eval(sig, i)` minus the direct
/// children), `writeField` and `writeSkolem` (`sol.eval(x, i)`). `range` = `k..count` for the extra instances
/// (`count` = [`gui_state_count`]), or `0..k` for a self-check against the solver's own states.
/// State `t` reads lasso state `TimeHorizon::state_of(t)`; `unrolls` is the horizon depth (see `eval_expr_horizon`).
/// `skolem_labels` = `XmlData.skolems` labels (with `$`), `strings` = the String atoms (constant over states).
/// Tuple rows keep the evaluator's order; the solver path keeps its own, so compare them sorted.
pub fn gui_states(
    model: &Model,
    env: &TraceEnv,
    unrolls: usize,
    range: std::ops::Range<usize>,
    skolem_labels: &[String],
    strings: &[String],
) -> Result<Vec<XmlState>, AlloyError> {
    let horizon = TimeHorizon::new(env.states.len(), env.loop_state, unrolls);
    let mut out = Vec::with_capacity(range.len());
    for t in range {
        let rel = |e: RExpr, what: &str| -> Result<Vec<Vec<String>>, AlloyError> {
            let v = eval_expr_horizon(model, env, &e, t, unrolls)
                .map_err(|err| AlloyError::new(ErrorKind::Other, None, format!("{what}: {}", err.message)))?;
            value_tuples(env, &v, what)
        };
        let n_sigs = model.sigs.len();
        let user: Vec<bool> = model.sigs.iter().map(|s| s.kind == SigKind::User).collect();
        let mut sig_rows: Vec<Vec<Vec<String>>> = vec![Vec::new(); n_sigs];
        for sid in 0..n_sigs {
            if user[sid] {
                sig_rows[sid] = rel(RExpr::Sig(sid as SigId), "sig")?;
            }
        }
        let mut sig_direct_atoms: Vec<Vec<String>> = vec![Vec::new(); n_sigs];
        sig_direct_atoms[SIG_STRING as usize] = strings.to_vec();
        for sid in 0..n_sigs {
            if !user[sid] {
                continue;
            }
            // Java writeSig: a prim sig lists its atoms minus its direct prim children's atoms; a subset sig lists all.
            let mut child_atoms: std::collections::HashSet<&str> = std::collections::HashSet::new();
            if model.sigs[sid].subset_of.is_empty() {
                for c in 0..n_sigs {
                    let cs = &model.sigs[c];
                    if user[c] && cs.subset_of.is_empty() && cs.parent == Some(sid as SigId) {
                        child_atoms.extend(sig_rows[c].iter().filter_map(|r| r.first().map(String::as_str)));
                    }
                }
            }
            sig_direct_atoms[sid] = sig_rows[sid]
                .iter()
                .filter_map(|r| r.first())
                .filter(|a| !child_atoms.contains(a.as_str()))
                .cloned()
                .collect();
        }
        let mut field_tuples = Vec::with_capacity(model.fields.len());
        for fid in 0..model.fields.len() {
            field_tuples.push(rel(RExpr::Field(fid as _), "field")?);
        }
        // Skolems: the lasso state's own `skolem:*` relations (`state_skolems` has one list per solver state).
        let sk_state = horizon.state_of(t);
        let sk_vals: &[(String, Vec<Vec<AtomIdx>>)] =
            env.state_skolems.get(sk_state).map(Vec::as_slice).unwrap_or(&[]);
        let mut skolem_tuples = Vec::with_capacity(skolem_labels.len());
        for label in skolem_labels {
            // `state_skolems` names are the instance keys without their `skolem:` prefix (eval/mod.rs).
            let rows = sk_vals.iter().find(|(n, _)| n == label).map(|(_, r)| r.as_slice()).unwrap_or(&[]);
            let names = |a: AtomIdx| env.universe.atoms.get(a.0 as usize).cloned().unwrap_or_default();
            skolem_tuples.push(rows.iter().map(|t| t.iter().map(|&a| names(a)).collect()).collect());
        }
        out.push(XmlState { sig_direct_atoms, field_tuples, skolem_tuples });
    }
    Ok(out)
}

/// G4.1b: tuples of each candidate at each written state, as atom names (the rows `writeExpr` prints).
/// `out[c][st]` is the tuple list of `cands[c]` at state `st`, for `st` in `0..gui_state_count(..)`.
/// Java: `A4Solution.eval(ExprCall, st)`; an `Int` result is a unary tuple of the Int atom.
pub fn gui_macro_tuples(
    model: &Model,
    env: &TraceEnv,
    cands: &[GuiMacroFunc],
) -> Result<Vec<Vec<Vec<Vec<String>>>>, AlloyError> {
    let k = env.states.len();
    let unrolls = gui_unrolls(model, cands);
    let count = gui_state_count(k, env.loop_state, unrolls);
    let mut out = Vec::with_capacity(cands.len());
    for c in cands {
        let mut per_state = Vec::with_capacity(count);
        for st in 0..count {
            // The writer's horizon is the GUI `unrolls`, not the call's own depth (G4.1d-b3).
            let v = eval_expr_horizon(model, env, &RExpr::Call(c.func, Vec::new(), Default::default()), st, unrolls)
                .map_err(|e| AlloyError::new(ErrorKind::Other, None, e.message))?;
            per_state.push(value_tuples(env, &v, &c.label)?);
        }
        out.push(per_state);
    }
    Ok(out)
}

/// G4.1c: `unrolls` of `A4SolutionWriter.writeInstance`: the largest `pastDepth` of the candidates' bodies
/// (only values `> 0` count; a body whose `pastDepth` is -1 is ignored).
/// Java: `for (Func f : extraSkolems) if (f.count()==0 && hasTuple) { dpt = f.getBody().pastDepth(); if (dpt>0) unrolls = max }`.
pub fn gui_unrolls(model: &Model, cands: &[GuiMacroFunc]) -> usize {
    cands
        .iter()
        .filter_map(|c| model.funcs.get(c.func as usize))
        .filter_map(|f| java_past_depth(model, &f.body))
        .filter(|&d| d > 0)
        .max()
        .unwrap_or(0)
}

/// G4.1c: number of instances the GUI writes: `traceLength + unrolls*(traceLength-loopState)`
/// (`A4SolutionWriter.writeInstance`). `k` = states of the trace, `loop_state` = `None` when not temporal
/// (then the loop is the last state, so the extra term is 0).
pub fn gui_state_count(k: usize, loop_state: Option<usize>, unrolls: usize) -> usize {
    let l = loop_state.unwrap_or(k).min(k);
    k + unrolls * (k - l)
}

/// G4.1c: Java `Expr.pastDepth()` (Expr.java:526, visitor at :410), NOT the translator's height of
/// [`crate::eval::past_depth`]: the visitor is copied as written, including its quirks.
/// `ExprITE` reads `right` twice (the then-branch is never counted); `ExprCall` visits only the function body
/// (arguments ignored); `ExprLet` visits only the body (bindings ignored). `None` = Java's `-1`: an `ExprChoice`
/// makes `accept` throw an `Err`, which leaves `d = -1` for the whole expression.
/// A recursive call would overflow the Java stack (an error there); here a cycle is reported as `None` as well.
pub fn java_past_depth(model: &Model, e: &RExpr) -> Option<usize> {
    let mut visiting = Vec::new();
    past_rec(model, e, &mut visiting)
}

fn past_rec(model: &Model, e: &RExpr, visiting: &mut Vec<FuncId>) -> Option<usize> {
    Some(match e {
        RExpr::Sig(_) | RExpr::Field(_) | RExpr::Local(_) | RExpr::Const(_) | RExpr::Num(_) | RExpr::Str(_) => 0,
        RExpr::Un(op, x) => {
            let add = usize::from(matches!(op, UnOp::Before | UnOp::Historically | UnOp::Once));
            past_rec(model, x, visiting)? + add
        }
        RExpr::Bin(op, a, b) => {
            let add = usize::from(matches!(op, BinOp::Since | BinOp::Triggered));
            past_rec(model, a, visiting)?.max(past_rec(model, b, visiting)?) + add
        }
        RExpr::Quant(_, ds, body) | RExpr::Compr(ds, body) => {
            let mut d = 0;
            for dd in ds {
                d = d.max(past_rec(model, &dd.bound, visiting)?);
            }
            d.max(past_rec(model, body, visiting)?)
        }
        // Java ExprITE.visit: d1 = right, d2 = right, d3 = cond (so `left`, the then-branch, is skipped).
        RExpr::Ite(cond, _then, els) => {
            let d_else = past_rec(model, els, visiting)?;
            d_else.max(past_rec(model, cond, visiting)?)
        }
        RExpr::Let(_, body) => past_rec(model, body, visiting)?,
        RExpr::Call(fid, _args, _) => {
            if visiting.contains(fid) {
                return None;
            }
            let Some(f) = model.funcs.get(*fid as usize) else {
                return Some(0);
            };
            visiting.push(*fid);
            let d = past_rec(model, &f.body, visiting);
            visiting.pop();
            d?
        }
        RExpr::Block(xs) | RExpr::Disj(xs) | RExpr::TotalOrder(xs) => {
            let mut d = 0;
            for x in xs {
                d = d.max(past_rec(model, x, visiting)?);
            }
            d
        }
        RExpr::Choice(_) => return None,
    })
}

fn value_tuples(env: &TraceEnv, v: &Value, label: &str) -> Result<Vec<Vec<String>>, AlloyError> {
    let atoms = &env.universe.atoms;
    let name = |a: AtomIdx| -> Result<String, AlloyError> {
        atoms.get(a.0 as usize).cloned().ok_or_else(|| {
            AlloyError::new(ErrorKind::Other, None, format!("{label}: atom index {} out of range", a.0))
        })
    };
    match v {
        Value::Rel(r) => r
            .tuples
            .iter()
            .map(|t| t.iter().map(|&a| name(a)).collect::<Result<Vec<_>, _>>())
            .collect(),
        Value::Int(i) => {
            let a = env.universe.int_atom.get(i).copied().ok_or_else(|| {
                AlloyError::new(ErrorKind::Other, None, format!("{label}: no atom for integer {i}"))
            })?;
            Ok(vec![vec![name(a)?]])
        }
        Value::Bool(_) => Err(AlloyError::new(
            ErrorKind::Other,
            None,
            format!("{label}: boolean value has no tuples"),
        )),
    }
}

/// One zero-argument, relation-valued user function that the GUI writes as a `$label` skolem.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiMacroFunc {
    pub func: FuncId,
    /// Java: `"$" + f.label` with leading `$` characters removed first (`A4SolutionWriter.writeInstance`).
    pub label: String,
    /// Java: `f.isPrivate != null`, written as `private="yes"`.
    pub is_private: bool,
}

/// Java: `CompModule.getHelper(-1, ans, key)`. The root module comes first, then each module reached through
/// its opens in declaration order (depth first, every open followed, each module listed once).
pub fn reachable_modules(modules: &[LoadedModule]) -> Vec<usize> {
    let mut seen = vec![false; modules.len()];
    let mut out = Vec::new();
    // Pre-order DFS with an explicit stack: children are pushed in reverse so the first open is visited first.
    let mut stack = vec![0usize];
    while let Some(m) = stack.pop() {
        if m >= modules.len() || seen[m] {
            continue;
        }
        seen[m] = true;
        out.push(m);
        for o in modules[m].opens.iter().rev() {
            stack.push(o.target);
        }
    }
    out
}

/// Java: `Module.getAllReachableUserDefinedFunc()` (skipping `util/integer`) filtered as `writeInstance` does:
/// `f.count() == 0 && f.call().type().hasTuple()`. Predicates have a formula call type and are never selected.
///
/// Order: reachable modules as in [`reachable_modules`], then each module's functions in declaration order
/// (Java groups them in a `LinkedHashMap` by label; labels are unique within a module, so the order matches).
pub fn gui_macro_funcs(modules: &[LoadedModule], model: &Model) -> Vec<GuiMacroFunc> {
    let rets = jtype::func_return_types(model);
    let mut out = Vec::new();
    for m in reachable_modules(modules) {
        if modules[m].name == "util/integer" {
            continue;
        }
        for (fid, f) in model.funcs.iter().enumerate() {
            if f.module != m || f.nparams != 0 {
                continue;
            }
            // Java `hasTuple()` on the return type; an untyped return is treated as not having tuples.
            if !rets[fid].as_ref().is_some_and(|t| t.has_tuple()) {
                continue;
            }
            out.push(GuiMacroFunc {
                func: fid as FuncId,
                label: format!("${}", f.label.trim_start_matches('$')),
                is_private: f.is_private,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::parse_everything_from_file;
    use alloy_core::sema::Model as M;
    use std::path::PathBuf;

    fn load(files: &[(&str, &str)]) -> (Vec<LoadedModule>, Model) {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir: PathBuf = std::env::temp_dir().join(format!("alloy_rs_gui_macros_{}_{}", std::process::id(), n));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, text) in files {
            std::fs::write(dir.join(name), text).unwrap();
        }
        let world = parse_everything_from_file(&dir.join(files[0].0)).unwrap();
        let model = alloy_core::sema::build(&world.modules).unwrap();
        (world.modules, model)
    }

    #[test]
    fn selects_zero_arg_relation_functions_only() {
        let (mods, model) = load(&[(
            "m.als",
            "sig A {}\npred p {}\nfun f : set A { A }\nprivate fun g : A { A }\nfun h[x: A] : set A { x }\n",
        )]);
        let got: Vec<(String, bool)> = gui_macro_funcs(&mods, &model).into_iter().map(|g| (g.label, g.is_private)).collect();
        assert_eq!(got, vec![("$this/f".to_string(), false), ("$this/g".to_string(), true)]);
    }

    #[test]
    fn root_module_first_then_opens() {
        let (mods, model) = load(&[
            ("m.als", "open n\nsig A {}\nfun f : set A { A }\n"),
            ("n.als", "module n\nfun q : set univ { univ }\n"),
        ]);
        assert_eq!(reachable_modules(&mods)[0], 0);
        let got: Vec<String> = gui_macro_funcs(&mods, &model).into_iter().map(|g| g.label).collect();
        assert_eq!(got, vec!["$this/f".to_string(), "$n/q".to_string()]);
    }

    #[test]
    fn skips_predicates_keeps_int_returns() {
        // `fun n : Int` returns Int, which is a relation with a tuple, so it is selected; a predicate is not.
        let (mods, model) = load(&[("m.als", "pred p {}\nfun n : Int { 1 }\n")]);
        let got: Vec<String> = gui_macro_funcs(&mods, &model).into_iter().map(|g| g.label).collect();
        assert_eq!(got, vec!["$this/n".to_string()]);
    }

    /// Solves command 0 and builds the trace environment the way `verify_instance` does.
    fn solve_env(src: &str) -> (Model, TraceEnv, alloy_core::World) {
        let (_mods, _model) = load(&[("m.als", src)]);
        let dir = std::env::temp_dir().join(format!("alloy_rs_gui_tuples_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("t{}.als", src.len()));
        std::fs::write(&path, src).unwrap();
        let world = parse_everything_from_file(&path).unwrap();
        let model = alloy_core::sema::build(&world.modules).unwrap();
        let opt = crate::Options { want_instance: true, ..Default::default() };
        let sol = crate::execute_command(&world, 0, &opt).unwrap();
        assert!(sol.sat);
        let inst = sol.instance.expect("instance");
        let env = TraceEnv::from_instance(&model, 0, &inst, &opt).unwrap();
        (model, env, world)
    }

    #[test]
    fn state_skolems_mirror_instance_per_state() {
        // G4.1d-b1: every state keeps its own `skolem:*` list; state 0 is the legacy `skolems` field.
        let src = "sig A { var r: set A }
run { eventually some a: A | some a.r } for 2 but 3 steps
";
        let (_model, env, _world) = solve_env(src);
        assert_eq!(env.state_skolems.len(), env.states.len());
        assert_eq!(env.state_skolems[0].len(), env.skolems.len());
        for (sk, _) in &env.skolems {
            assert!(env.state_skolems.iter().all(|st| st.iter().any(|(n, _)| n == sk)), "{sk} missing in some state");
        }
    }

    #[test]
    fn tuples_of_relation_function_match_its_sig_atoms() {
        // exactly 2: `for 2` allows 1 or 2 atoms and the portfolio race picks either (the test was flaky)
        let src = "sig A {}
fun f : set A { A }
run { some A } for exactly 2 A
";
        let (model, env, world) = solve_env(src);
        let cands = gui_macro_funcs(&world.modules, &model);
        let got = gui_macro_tuples(&model, &env, &cands).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].len(), 1);
        let mut names: Vec<String> = got[0][0].iter().map(|t| t[0].clone()).collect();
        names.sort();
        assert_eq!(names.len(), 2);
        assert!(names.iter().all(|n| n.starts_with("A$")), "{names:?}");
    }

    #[test]
    fn gui_macros_xml_writes_m_ids_private_flag_and_static_types() {
        let src = "sig A {}
fun f : set A { A }
private fun g : A -> A { iden }
run { some A } for 2
";
        let dir = std::env::temp_dir().join(format!("alloy_rs_gui_xml_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("gui_xml.als");
        std::fs::write(&path, src).unwrap();
        let world = parse_everything_from_file(&path).unwrap();
        let opt = crate::Options { want_xml: true, gui_macros: true, ..Default::default() };
        let sol = crate::execute_command(&world, 0, &opt).unwrap();
        let xml = sol.to_xml().unwrap();
        assert!(xml.contains("<skolem label=\"$this/f\" ID=\"m0\">"), "{xml}");
        assert!(xml.contains("<skolem label=\"$this/g\" ID=\"m1\" private=\"yes\">"), "{xml}");
        // `$f : set A`: one type row whose sig is the same ID as the `A` sig in the XML.
        let a_id = xml.split("<sig label=\"this/A\" ID=\"").nth(1).unwrap().split('"').next().unwrap().to_string();
        let f_part = xml.split("label=\"$this/f\"").nth(1).unwrap().split("</skolem>").next().unwrap();
        assert!(f_part.contains(&format!("<type ID=\"{a_id}\"/>")), "{f_part}");
        // Without the flag nothing extra is written.
        let plain = crate::execute_command(&world, 0, &crate::Options { want_xml: true, ..Default::default() })
            .unwrap()
            .to_xml()
            .unwrap();
        assert!(!plain.contains("$f"));
    }

    #[test]
    fn int_function_gives_unary_int_atom_tuples() {
        let src = "fun n : Int { 1 }
run {} for 2
";
        let (model, env, world) = solve_env(src);
        let cands = gui_macro_funcs(&world.modules, &model);
        let got = gui_macro_tuples(&model, &env, &cands).unwrap();
        let one = env.universe.atoms[env.universe.int_atom[&1].0 as usize].clone();
        assert_eq!(got[0][0], vec![vec![one]]);
    }

    #[test]
    fn java_past_depth_counts_quirks() {
        let m = M::default();
        let once = RExpr::Un(UnOp::Once, Box::new(RExpr::Local(0)));
        let before = RExpr::Un(UnOp::Before, Box::new(RExpr::Local(0)));
        // ITE: the then-branch (`before`) is not counted, the condition (`once`) is.
        let ite = RExpr::Ite(Box::new(once.clone()), Box::new(before), Box::new(RExpr::Num(1)));
        assert_eq!(java_past_depth(&m, &ite), Some(1));
        // Since adds one above the deeper side.
        let since = RExpr::Bin(BinOp::Since, Box::new(once.clone()), Box::new(RExpr::Num(1)));
        assert_eq!(java_past_depth(&m, &since), Some(2));
        // Let counts its body only.
        let let_ = RExpr::Let(vec![(0, once.clone())], Box::new(RExpr::Num(1)));
        assert_eq!(java_past_depth(&m, &let_), Some(0));
        // A choice makes the whole result -1.
        assert_eq!(java_past_depth(&m, &RExpr::Choice(vec![once])), None);
    }

    #[test]
    fn state_count_follows_writer_formula() {
        assert_eq!(gui_state_count(3, Some(1), 0), 3);
        assert_eq!(gui_state_count(3, Some(1), 2), 3 + 2 * (3 - 1));
        assert_eq!(gui_state_count(1, None, 0), 1);
    }

    #[test]
    fn temporal_candidate_gets_unrolled_states() {
        let src = "var sig A {}
fun g : set A { { a : A | once (some A) } }
run { some A } for 3
";
        let (model, env, world) = solve_env(src);
        let cands = gui_macro_funcs(&world.modules, &model);
        assert_eq!(gui_unrolls(&model, &cands), 1);
        let got = gui_macro_tuples(&model, &env, &cands).unwrap();
        assert_eq!(got[0].len(), gui_state_count(env.states.len(), env.loop_state, 1));
        assert!(got[0].len() > env.states.len());
    }

    fn sorted(st: &XmlState) -> XmlState {
        let norm = |rows: &Vec<Vec<String>>| {
            let mut r = rows.clone();
            r.sort();
            r
        };
        let sort_lists = |lists: &Vec<Vec<Vec<String>>>| lists.iter().map(norm).collect::<Vec<_>>();
        XmlState {
            sig_direct_atoms: st.sig_direct_atoms.iter().map(|a| {
                let mut a = a.clone();
                a.sort();
                a
            }).collect(),
            field_tuples: sort_lists(&st.field_tuples),
            skolem_tuples: sort_lists(&st.skolem_tuples),
        }
    }

    #[test]
    fn gui_states_reproduce_solver_states() {
        // G4.1d-b2 self-check: the evaluator-built states for 0..k equal the XML states the solver path writes.
        let cases = [
            "sig A { var r: set A }
sig B extends A {}
run { eventually some a: A | some a.r } for 2 but 3 steps
",
            "sig A { f: set A }
sig B extends A {}
fun g: set A { A }
run { some a: A | some a.f } for 2
",
        ];
        for (i, src) in cases.iter().enumerate() {
            let dir = std::env::temp_dir().join(format!("alloy_rs_gui_states_{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join(format!("states{i}.als"));
            std::fs::write(&path, src).unwrap();
            let world = parse_everything_from_file(&path).unwrap();
            let model = alloy_core::sema::build(&world.modules).unwrap();
            let opt = crate::Options { want_instance: true, want_xml: true, ..Default::default() };
            let sol = crate::execute_command(&world, 0, &opt).unwrap();
            let inst = sol.instance.as_ref().expect("instance");
            let data = sol.xml_data().expect("xml data");
            let env = TraceEnv::from_instance(&model, 0, inst, &opt).unwrap();
            let k = env.states.len();
            let labels: Vec<String> = data.skolems.iter().map(|s| s.label.clone()).collect();
            let strings = data.states[0].sig_direct_atoms[SIG_STRING as usize].clone();
            let built = gui_states(&model, &env, 0, 0..k, &labels, &strings).unwrap();
            assert_eq!(built.len(), data.states.len());
            for (t, (a, b)) in built.iter().zip(&data.states).enumerate() {
                let (a, b) = (sorted(a), sorted(b));
                assert_eq!(a.sig_direct_atoms, b.sig_direct_atoms, "case {i} state {t}: sig atoms");
                assert_eq!(a.field_tuples, b.field_tuples, "case {i} state {t}: fields");
                assert_eq!(a.skolem_tuples, b.skolem_tuples, "case {i} state {t}: skolems");
            }
            // Extra instances (t >= k, unrolls = 1) read the lasso state they map to, as the solver's states do.
            let h = TimeHorizon::new(k, env.loop_state, 1);
            let extra = gui_states(&model, &env, 1, k..h.n_max, &labels, &strings).unwrap();
            for (j, st) in extra.iter().enumerate() {
                let want = &data.states[h.state_of(k + j)];
                let (a, b) = (sorted(st), sorted(want));
                assert_eq!(a.sig_direct_atoms, b.sig_direct_atoms, "case {i} extra {j}: sig atoms");
                assert_eq!(a.field_tuples, b.field_tuples, "case {i} extra {j}: fields");
            }
        }
    }
}
