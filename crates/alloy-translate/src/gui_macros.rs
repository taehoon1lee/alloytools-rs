//! Port of the function selection behind the GUI's `$name` skolems: `A4SolutionWriter.writeInstance` (the
//! `extraSkolems` loops) fed with `CompModule.getAllReachableUserDefinedFunc()` (`SimpleReporter.writeXML`).
//!
//! G4.1a: candidate list. G4.1b: per-state tuples (`gui_macro_tuples`). `pastDepth` unrolls (G4.1c) and the
//! XML emission with `<types>` (G4.1d) come later.

use crate::eval::{eval_expr, AtomIdx, TraceEnv, Value};
use alloy_core::error::{AlloyError, ErrorKind};
use alloy_core::jtype;
use alloy_core::loader::LoadedModule;
use alloy_core::sema::{FuncId, Model, RExpr};

/// G4.1b: tuples of each candidate at each trace state, as atom names (the rows `writeExpr` prints).
/// `out[c][st]` is the tuple list of `cands[c]` at state `st`.
/// Java: `A4Solution.eval(ExprCall, st)`; an `Int` result is a unary tuple of the Int atom.
pub fn gui_macro_tuples(
    model: &Model,
    env: &TraceEnv,
    cands: &[GuiMacroFunc],
) -> Result<Vec<Vec<Vec<Vec<String>>>>, AlloyError> {
    let mut out = Vec::with_capacity(cands.len());
    for c in cands {
        let mut per_state = Vec::with_capacity(env.states.len());
        for st in 0..env.states.len() {
            let v = eval_expr(model, env, &RExpr::Call(c.func, Vec::new()), st)
                .map_err(|e| AlloyError::new(ErrorKind::Other, None, e.message))?;
            per_state.push(value_tuples(env, &v, &c.label)?);
        }
        out.push(per_state);
    }
    Ok(out)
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
        assert_eq!(got, vec![("$f".to_string(), false), ("$g".to_string(), true)]);
    }

    #[test]
    fn root_module_first_then_opens() {
        let (mods, model) = load(&[
            ("m.als", "open n\nsig A {}\nfun f : set A { A }\n"),
            ("n.als", "module n\nfun q : set univ { univ }\n"),
        ]);
        assert_eq!(reachable_modules(&mods)[0], 0);
        let got: Vec<String> = gui_macro_funcs(&mods, &model).into_iter().map(|g| g.label).collect();
        assert_eq!(got, vec!["$f".to_string(), "$q".to_string()]);
    }

    #[test]
    fn skips_predicates_keeps_int_returns() {
        // `fun n : Int` returns Int, which is a relation with a tuple, so it is selected; a predicate is not.
        let (mods, model) = load(&[("m.als", "pred p {}\nfun n : Int { 1 }\n")]);
        let got: Vec<String> = gui_macro_funcs(&mods, &model).into_iter().map(|g| g.label).collect();
        assert_eq!(got, vec!["$n".to_string()]);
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
    fn tuples_of_relation_function_match_its_sig_atoms() {
        let src = "sig A {}
fun f : set A { A }
run { some A } for 2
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
}
