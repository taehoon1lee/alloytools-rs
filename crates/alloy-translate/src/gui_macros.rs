//! Port of the function selection behind the GUI's `$name` skolems: `A4SolutionWriter.writeInstance` (the
//! `extraSkolems` loops) fed with `CompModule.getAllReachableUserDefinedFunc()` (`SimpleReporter.writeXML`).
//!
//! G4.1a: candidate list only. Tuples per state (G4.1b) and `pastDepth` unrolls (G4.1c) come later.

use alloy_core::jtype;
use alloy_core::loader::LoadedModule;
use alloy_core::sema::{FuncId, Model};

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
}
