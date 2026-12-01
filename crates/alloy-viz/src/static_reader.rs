//! Port of the non-meta driver of `edu.mit.csail.sdg.alloy4viz.StaticInstanceReader`'s constructor
//! (the `if (!isMeta) { ... }` block): the Int/seq atoms loop, sig types, top-level atoms, subset
//! sets, fields and skolems, in Java's order. The meta-model branch and the `exts`/`mems` tail
//! come in a later task.
//!
//! Java's `A4Solution` is replaced by the per-state `StateSolution` (see `solution.rs`).

use crate::atoms::AtomTable;
use crate::element::{AlloyAtom, AlloyType};
use crate::raw::{RawHeader, SolutionError};
use crate::sets::{ExprRef, SetFlags, SetTable};
use crate::solution::{SolRel, StateSolution};
use crate::types::TypeTable;

/// The state a non-meta `StaticInstanceReader` fills before its (later) meta/tail steps.
#[derive(Debug)]
pub struct StaticParts {
    pub types: TypeTable,
    pub atoms: AtomTable,
    pub sets: SetTable,
}

/// Java `Util.min(bitwidth)`: `bitwidth < 1 ? 0 : 0 - (1 << (bitwidth - 1))` (Java int arithmetic).
// Java: Util.min
pub fn int_min(bitwidth: i32) -> i32 {
    if bitwidth < 1 {
        0
    } else {
        0i32.wrapping_sub(1i32.wrapping_shl((bitwidth - 1) as u32))
    }
}

/// Java `Util.max(bitwidth)`: `bitwidth < 1 ? -1 : (1 << (bitwidth - 1)) - 1` (Java int arithmetic).
// Java: Util.max
pub fn int_max(bitwidth: i32) -> i32 {
    if bitwidth < 1 {
        -1
    } else {
        1i32.wrapping_shl((bitwidth - 1) as u32).wrapping_sub(1)
    }
}

/// Java `StaticInstanceReader` constructor, `!isMeta` branch, for the state `states[state]`.
// Java: StaticInstanceReader.StaticInstanceReader (the `if (!isMeta)` block)
pub fn read_non_meta(states: &[StateSolution], header: &RawHeader, state: usize) -> Result<StaticParts, SolutionError> {
    let st = states.get(state).ok_or_else(|| SolutionError {
        kind: "ErrorFatal",
        msg: format!("state {state} out of range"),
    })?;
    let mut types = TypeTable::new(&st.sigs);
    let mut atoms = AtomTable::new();
    let mut sets = SetTable::new();

    // Java: the Int / seq-Int atoms of the bitwidth (`sol.min()` .. `sol.max()`, `sol.getMaxSeq()`).
    let (min, max, maxseq) = (int_min(header.bitwidth), int_max(header.bitwidth), header.maxseq);
    let mut i = min as i64;
    while i <= max as i64 {
        let index = i as i32;
        let ty = if index >= 0 && index < maxseq { AlloyType::seq_int() } else { AlloyType::int() };
        atoms.put_atom(AlloyAtom::with_original_name(ty, index, &index.to_string()), &index.to_string());
        i += 1;
    }

    // Java: for (Sig s : sol.getAllReachableSigs()) if (!s.builtin && s instanceof PrimSig) sig((PrimSig) s);
    for idx in 0..st.sigs.len() {
        if is_prim_sig(states, state, idx) {
            types.sig(&st.sigs, idx);
        }
    }

    // Java: toplevels = PrimSigs whose parent is UNIV; atoms(...) for each one that is not builtin
    // (plus `Sig.STRING`). Builtin sigs have no XML atoms here, so only the non-builtin ones add atoms.
    // `Sig.STRING` is the first toplevel in Java (builtins come first in getAllReachableSigs).
    let univ = st.sigs.iter().position(|s| s.raw.builtin && s.raw.label == "univ");
    atoms.string_atoms(&st.strings, states.len());
    for idx in 0..st.sigs.len() {
        if univ.is_some() && st.sigs[idx].parent == univ && is_prim_sig(states, state, idx) {
            atoms.atoms(&mut types, states, state, idx);
        }
    }

    // Java: for (Sig s : sol.getAllReachableSigs()) if (s instanceof SubsetSig) setOrRel(...)
    for s in st.sigs.iter().filter(|s| !s.raw.parents.is_empty() && !s.raw.builtin) {
        let alts: Vec<Vec<usize>> = s.subset_parents.iter().map(|&p| vec![p]).collect();
        let expr = ExprRef { id: &s.raw.id, is_sig: true, alternatives: &alts };
        let flags = SetFlags { is_private: s.raw.is_private, is_meta: s.raw.is_meta, is_var: s.raw.is_var, is_skolem: false };
        sets.set_or_rel(states, state, &mut types, &mut atoms, &expr, &s.raw.label, flags)?;
    }

    // Java: for (Sig s : sol.getAllReachableSigs()) for (Field f : s.getFields()) setOrRel(...)
    for owner in 0..st.sigs.len() {
        for f in st.fields.iter().filter(|f| f.parent == Some(owner)) {
            field_set_or_rel(states, state, &mut types, &mut atoms, &mut sets, f, false)?;
        }
    }

    // Java: for (ExprVar s : sol.getAllSkolems()) setOrRel(s.label, s, false, false, false, true, state)
    for k in &st.skolems {
        field_set_or_rel(states, state, &mut types, &mut atoms, &mut sets, k, true)?;
    }

    Ok(StaticParts { types, atoms, sets })
}

/// Java `setOrRel` for a field (`skolem == false`) or a skolem (`skolem == true`).
fn field_set_or_rel(
    states: &[StateSolution],
    state: usize,
    types: &mut TypeTable,
    atoms: &mut AtomTable,
    sets: &mut SetTable,
    r: &SolRel,
    skolem: bool,
) -> Result<(), SolutionError> {
    let expr = ExprRef { id: &r.raw.id, is_sig: false, alternatives: &r.columns };
    let flags = if skolem {
        SetFlags { is_skolem: true, ..SetFlags::default() }
    } else {
        SetFlags { is_private: r.raw.is_private, is_meta: r.raw.is_meta, is_var: r.raw.is_var, is_skolem: false }
    };
    sets.set_or_rel(states, state, types, atoms, &expr, &r.raw.label, flags)
}

/// A primitive sig: not builtin and not a subset sig (Java `s instanceof PrimSig`).
fn is_prim_sig(states: &[StateSolution], state: usize, idx: usize) -> bool {
    let s = &states[state].sigs[idx];
    !s.raw.builtin && s.raw.parents.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw::{RawRelation, RawSig};
    use crate::solution::SolSig;
    use std::collections::BTreeSet;

    fn sig(id: &str, label: &str, builtin: bool, parent: Option<usize>, atoms: &[&str]) -> SolSig {
        SolSig {
            raw: RawSig {
                id: id.into(),
                label: label.into(),
                builtin,
                atoms: atoms.iter().map(|s| s.to_string()).collect(),
                ..RawSig::default()
            },
            parent,
            subset_parents: Vec::new(),
            atoms: atoms.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>(),
        }
    }

    fn header(bitwidth: i32, maxseq: i32) -> RawHeader {
        RawHeader { bitwidth, maxseq, ..RawHeader::default() }
    }

    #[test]
    fn util_min_max_follow_java_int_rules() {
        assert_eq!((int_min(0), int_max(0)), (0, -1));
        assert_eq!((int_min(4), int_max(4)), (-8, 7));
        assert_eq!((int_min(1), int_max(1)), (-1, 0));
    }

    #[test]
    fn int_atoms_and_seq_typing() {
        // bitwidth 3 -> -4..=3; 0 and 1 are seq indices when maxseq is 2.
        let st = StateSolution {
            sigs: vec![
                sig("univ", "univ", true, None, &[]),
                sig("Int", "Int", true, None, &[]),
                sig("seq/Int", "seq/Int", true, None, &[]),
                sig("String", "String", true, None, &[]),
            ],
            ..StateSolution::default()
        };
        let p = read_non_meta(std::slice::from_ref(&st), &header(3, 2), 0).unwrap();
        assert_eq!(p.atoms.string2atom.len(), 8);
        assert_eq!(p.atoms.atom2sets().count(), 8);
        assert_eq!(p.atoms.string2atom["-4"].ty(), &AlloyType::int());
        assert_eq!(p.atoms.string2atom["0"].ty(), &AlloyType::seq_int());
        assert_eq!(p.atoms.string2atom["3"].ty(), &AlloyType::int());
    }

    #[test]
    fn binary_field_becomes_one_relation_with_its_tuples() {
        let mut a = sig("A", "this/A", false, Some(0), &["A$0", "A$1"]);
        a.raw.parent_id = "univ".into();
        let st = StateSolution {
            sigs: vec![sig("univ", "univ", true, None, &[]), a],
            fields: vec![SolRel {
                raw: RawRelation { id: "f".into(), label: "this/A.f".into(), ..RawRelation::default() },
                parent: Some(1),
                columns: vec![vec![1, 1]],
                tuples: [vec!["A$0".to_string(), "A$1".to_string()]].into_iter().collect(),
            }],
            ..StateSolution::default()
        };
        let p = read_non_meta(std::slice::from_ref(&st), &header(0, 0), 0).unwrap();
        assert_eq!(p.sets.rels.len(), 1);
        assert_eq!(p.sets.rels[0].1.len(), 1);
        assert!(p.atoms.string2atom.contains_key("A$0"));
    }

    #[test]
    fn string_atoms_come_from_the_solution_strings() {
        // Java: STRING is a toplevel whose atoms are A4Solution.strings; "5" is an unnumbered-by-$ label.
        let mut st = StateSolution {
            sigs: vec![sig("univ", "univ", true, None, &[]), sig("String", "String", true, None, &[])],
            ..StateSolution::default()
        };
        st.strings = ["\"a\"", "\"b\""].iter().map(|s| s.to_string()).collect();
        let p = read_non_meta(std::slice::from_ref(&st), &header(0, 0), 0).unwrap();
        assert_eq!(p.atoms.string2atom.len(), 2);
        assert_eq!(p.atoms.string2atom["\"a\""].index(), i32::MAX);
        assert_eq!(p.atoms.string2atom["\"a\""].ty(), &AlloyType::string());
        assert!(p.atoms.nonempty_types.contains(&AlloyType::string()));
    }

    #[test]
    fn out_of_range_state_is_an_error_not_a_panic() {
        let err = read_non_meta(&[], &header(0, 0), 0).unwrap_err();
        assert_eq!(err.kind, "ErrorFatal");
    }
}
