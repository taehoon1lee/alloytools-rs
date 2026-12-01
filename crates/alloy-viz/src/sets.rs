//! Port of the set/relation half of `edu.mit.csail.sdg.alloy4viz.StaticInstanceReader`:
//! `setOrRel` (one `AlloySet` per unary column, one `AlloyRelation` per multi-column product), the
//! label-uniquifying `makeSet` / `makeRel`, the `atom2sets` fill and `nonempty_elems`.
//!
//! Java evaluates `sol.eval(expr.intersect(mask), i)` on Kodkod. Here there is no Expr evaluator:
//! a sig's tuples are its closure atoms, a field's or skolem's tuples are its `<tuple>` rows, and
//! `intersect(mask)` keeps the rows whose column `k` atom belongs to the sig `mask[k]` of that state.
//! Sigs and relations are matched across trace states by ID, as in `atoms.rs`.

use std::collections::BTreeSet;

use crate::atoms::AtomTable;
use crate::element::AlloyType;
use crate::raw::SolutionError;
use crate::relation::{AlloyElement, AlloyRelation, AlloySet};
use crate::solution::{SolSig, StateSolution};
use crate::tuple::AlloyTuple;
use crate::types::TypeTable;
use crate::util::tail;

/// The four flags `StaticInstanceReader` passes to `makeSet` / `makeRel` (`isPrivate`, `isMeta`,
/// `isVar`, `isSkolem`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SetFlags {
    pub is_private: bool,
    pub is_meta: bool,
    pub is_var: bool,
    pub is_skolem: bool,
}

/// The `expr` argument of `setOrRel`: a sig or subset sig (`is_sig`), or a field / skolem.
#[derive(Debug, Clone, Copy)]
pub struct ExprRef<'a> {
    /// Sig ID, or field / skolem ID.
    pub id: &'a str,
    pub is_sig: bool,
    /// Java `expr.type().fold()`: one list of column sig indices (into the state being read) per alternative.
    pub alternatives: &'a [Vec<usize>],
}

/// The set/relation side of `StaticInstanceReader`.
#[derive(Debug, Default)]
pub struct SetTable {
    /// Java `sets` (`LinkedHashSet<AlloySet>`), insertion order.
    pub sets: Vec<AlloySet>,
    /// Java `rels` (`LinkedHashMap<AlloyRelation, Set<AlloyTuple>>`), insertion order.
    pub rels: Vec<(AlloyRelation, Vec<AlloyTuple>)>,
    /// Java `nonempty_elems` (`LinkedHashSet<AlloyElement>`), insertion order.
    pub nonempty: Vec<AlloyElement>,
}

impl SetTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java `makeSet`: tail of the label, `univ`/`Int`/`seq/Int`/`String` get a `'`, then a `'` per clash.
    // Java: StaticInstanceReader.makeSet
    fn make_set(&self, label: &str, flags: SetFlags, ty: AlloyType) -> AlloySet {
        let mut label = unique_base_label(label);
        loop {
            let ans = AlloySet::new(&label, flags.is_private, flags.is_meta, flags.is_var, flags.is_skolem, ty.clone());
            if !self.sets.contains(&ans) {
                return ans;
            }
            label.push('\'');
        }
    }

    /// Java `makeRel`: same label rule, clashes checked against `rels` keys.
    // Java: StaticInstanceReader.makeRel
    pub(crate) fn make_rel(&self, label: &str, flags: SetFlags, types: Vec<AlloyType>) -> Result<AlloyRelation, SolutionError> {
        let mut label = unique_base_label(label);
        loop {
            let ans = AlloyRelation::new(&label, flags.is_private, flags.is_meta, flags.is_var, flags.is_skolem, types.clone())
                .map_err(|msg| SolutionError { kind: "ErrorFatal", msg })?;
            if !self.rels.iter().any(|(r, _)| r == &ans) {
                return Ok(ans);
            }
            label.push('\'');
        }
    }

    /// Java `setOrRel(sol, label, expr, isPrivate, isMeta, isVar, isSkolem, state)`.
    // Java: StaticInstanceReader.setOrRel
    pub fn set_or_rel(
        &mut self,
        states: &[StateSolution],
        state: usize,
        types: &mut TypeTable,
        atoms: &mut AtomTable,
        expr: &ExprRef,
        label: &str,
        flags: SetFlags,
    ) -> Result<(), SolutionError> {
        let st = &states[state];
        for ps in expr.alternatives {
            if ps.len() == 1 {
                let t = ps[0];
                let ty = types.sig(&st.sigs, t);
                let set = self.make_set(label, flags, ty);
                self.sets.push(set.clone());
                let mask = [st.sigs[t].raw.id.as_str()];
                for row in eval(states, expr, state, &mask, atoms) {
                    atoms.add_set(&row[0], &set)?;
                }
                for i in 0..states.len() {
                    if !eval(states, expr, i, &mask, atoms).is_empty() {
                        self.add_nonempty(AlloyElement::Set(set.clone()));
                        break;
                    }
                }
            } else {
                let mut col_types = Vec::with_capacity(ps.len());
                let mut mask = Vec::with_capacity(ps.len());
                for &c in ps {
                    col_types.push(types.sig(&st.sigs, c));
                    mask.push(st.sigs[c].raw.id.as_str());
                }
                let rel = self.make_rel(label, flags, col_types)?;
                let mut ts = Vec::new();
                for row in eval(states, expr, state, &mask, atoms) {
                    let mut ats = Vec::with_capacity(row.len());
                    for name in &row {
                        let at = atoms.string2atom.get(name).cloned().ok_or_else(|| SolutionError {
                            kind: "ErrorFatal",
                            msg: format!("Unexpected XML inconsistency: cannot resolve atom {name}"),
                        })?;
                        ats.push(at);
                    }
                    let tuple = AlloyTuple::new(ats).map_err(|msg| SolutionError { kind: "ErrorFatal", msg })?;
                    if !ts.contains(&tuple) {
                        ts.push(tuple);
                    }
                }
                self.rels.push((rel.clone(), ts));
                for i in 0..states.len() {
                    if !eval(states, expr, i, &mask, atoms).is_empty() {
                        self.add_nonempty(AlloyElement::Relation(rel.clone()));
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    /// Java `nonempty_elems.add` (`LinkedHashSet`: an element is kept once, at its first position).
    fn add_nonempty(&mut self, el: AlloyElement) {
        if !self.nonempty.contains(&el) {
            self.nonempty.push(el);
        }
    }
}

/// Java `makeSet`/`makeRel` label prefix: `Util.tail`, then `'` after the reserved names.
// Java: StaticInstanceReader.makeSet / makeRel (the first two statements)
fn unique_base_label(label: &str) -> String {
    let mut l = tail(label);
    if matches!(l.as_str(), "univ" | "Int" | "seq/Int" | "String") {
        l.push('\'');
    }
    l
}

/// Java `sol.eval(expr.intersect(mask), i)` as a sorted tuple set of atom labels.
// Java: A4Solution.eval on `expr.intersect(product of mask)`
///
/// A mask column that is the builtin `univ` sig matches every atom of the universe: the Int and
/// String atoms known to the atom table, and every sig atom of state `i` (Java `UNIV` is the whole
/// universe, so a skolem column typed `univ` also holds the Int atoms). `Int` / `seq/Int` match the
/// Int atoms of the table (the XML lists none for those builtin sigs).
fn eval(states: &[StateSolution], expr: &ExprRef, i: usize, mask: &[&str], atoms: &AtomTable) -> BTreeSet<Vec<String>> {
    let st = &states[i];
    let rows: Vec<Vec<String>> = if expr.is_sig {
        match st.sigs.iter().find(|s| s.raw.id == expr.id) {
            Some(s) => s.atoms.iter().map(|a| vec![a.clone()]).collect(),
            None => Vec::new(),
        }
    } else {
        match st.fields.iter().chain(st.skolems.iter()).find(|r| r.raw.id == expr.id) {
            Some(r) => r.tuples.iter().cloned().collect(),
            None => Vec::new(),
        }
    };
    rows.into_iter()
        .filter(|row| {
            row.len() == mask.len()
                && row
                    .iter()
                    .zip(mask)
                    .all(|(atom, sig_id)| {
                        match builtin_sig(st.sigs.as_slice(), sig_id) {
                            Some(Builtin::Univ) => atoms.string2atom.contains_key(atom) || st.sigs.iter().any(|s| s.atoms.contains(atom)),
                            Some(Builtin::Int) => atoms.string2atom.get(atom).is_some_and(|a| *a.ty() == AlloyType::int() || *a.ty() == AlloyType::seq_int()),
                            Some(Builtin::SeqInt) => atoms.string2atom.get(atom).is_some_and(|a| *a.ty() == AlloyType::seq_int()),
                            Some(Builtin::Str) => atoms.string2atom.get(atom).is_some_and(|a| *a.ty() == AlloyType::string()),
                            None => sig_atoms(st.sigs.as_slice(), sig_id).is_some_and(|set| set.contains(atom)),
                        }
                    })
        })
        .collect()
}

/// The builtin sigs whose atoms are not in the XML sig lists (Java `UNIV`, `SIGINT`, `SEQIDX`, `STRING`).
#[derive(Clone, Copy)]
enum Builtin {
    Univ,
    Int,
    SeqInt,
    Str,
}

/// The builtin kind of the sig with `id`, if it is one of `Builtin`.
fn builtin_sig(sigs: &[SolSig], id: &str) -> Option<Builtin> {
    let s = sigs.iter().find(|s| s.raw.id == id && s.raw.builtin)?;
    match s.raw.label.as_str() {
        "univ" => Some(Builtin::Univ),
        "Int" => Some(Builtin::Int),
        "seq/Int" => Some(Builtin::SeqInt),
        "String" => Some(Builtin::Str),
        _ => None,
    }
}

/// The closure atoms of the sig with `id` in one state.
fn sig_atoms<'a>(sigs: &'a [SolSig], id: &str) -> Option<&'a BTreeSet<String>> {
    sigs.iter().find(|s| s.raw.id == id).map(|s| &s.atoms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw::{RawRelation, RawSig};
    use crate::solution::SolRel;

    fn raw_sig(id: &str, label: &str, builtin: bool, var: bool) -> RawSig {
        RawSig {
            id: id.into(),
            label: label.into(),
            builtin,
            is_abstract: false,
            is_one: false,
            is_lone: false,
            is_some: false,
            is_private: false,
            is_meta: false,
            is_enum: false,
            is_exact: false,
            is_var: var,
            parent_id: String::new(),
            parents: Vec::new(),
            atoms: Vec::new(),
        }
    }

    fn sig(id: &str, label: &str, parent: Option<usize>, atoms: &[&str]) -> SolSig {
        SolSig {
            raw: raw_sig(id, label, false, false),
            parent,
            subset_parents: Vec::new(),
            atoms: atoms.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn field(id: &str, label: &str, tuples: &[&[&str]]) -> SolRel {
        SolRel {
            raw: RawRelation {
                id: id.into(),
                label: label.into(),
                is_private: false,
                is_meta: false,
                is_var: false,
                parent_id: Some("a".into()),
                types: Vec::new(),
                arity: 2,
                tuples: Vec::new(),
            },
            parent: Some(1),
            columns: vec![vec![1, 1]],
            tuples: tuples.iter().map(|t| t.iter().map(|s| s.to_string()).collect()).collect(),
        }
    }

    /// univ(0) <- A(1) with atoms A$0, A$1; field `f: A -> A` with tuples given per state.
    fn states(field_tuples: &[&[&str]]) -> Vec<StateSolution> {
        let mut univ = sig("univ", "univ", None, &[]);
        univ.raw.builtin = true;
        let mut st = StateSolution::default();
        st.sigs = vec![univ, sig("a", "this/A", Some(0), &["A$0", "A$1"])];
        st.fields = vec![field("f", "this/f", field_tuples)];
        vec![st]
    }

    #[test]
    fn univ_and_int_columns_match_builtin_atoms() {
        // Java: a skolem typed `univ -> Int` holds the Int atoms, which the XML never lists.
        let mut int_sig = sig("i", "Int", None, &[]);
        int_sig.raw.builtin = true;
        let mut st = StateSolution::default();
        let mut univ = sig("univ", "univ", None, &[]);
        univ.raw.builtin = true;
        st.sigs = vec![univ, sig("a", "this/A", Some(0), &["A$0"]), int_sig];
        let mut k = field("k", "$k", &[&["A$0", "-1"]]);
        k.columns = vec![vec![0], vec![2]];
        st.skolems = vec![k];
        let states = vec![st];
        let mut types = TypeTable::new(&states[0].sigs);
        let mut atoms = AtomTable::new();
        atoms.atoms(&mut types, &states, 0, 1);
        atoms.put_atom(crate::element::AlloyAtom::with_original_name(AlloyType::int(), -1, "-1"), "-1");
        let mut sets = SetTable::new();
        let alts = vec![vec![0usize, 2usize]];
        let expr = ExprRef { id: "k", is_sig: false, alternatives: &alts };
        sets.set_or_rel(&states, 0, &mut types, &mut atoms, &expr, "$k", SetFlags { is_skolem: true, ..SetFlags::default() })
            .unwrap();
        assert_eq!(sets.rels.len(), 1);
        assert_eq!(sets.rels[0].1.len(), 1);
    }

    #[test]
    fn unary_sig_gives_one_set_and_fills_atom2sets() {
        let states = states(&[]);
        let mut types = TypeTable::new(&states[0].sigs);
        let mut atoms = AtomTable::new();
        atoms.atoms(&mut types, &states, 0, 1);
        let mut sets = SetTable::new();
        let alts = vec![vec![1usize]];
        let expr = ExprRef { id: "a", is_sig: true, alternatives: &alts };
        sets.set_or_rel(&states, 0, &mut types, &mut atoms, &expr, "this/A", SetFlags::default()).unwrap();
        assert_eq!(sets.sets.len(), 1);
        assert_eq!(sets.sets[0].name(), "A");
        assert_eq!(sets.nonempty.len(), 1);
        let (_, a0) = atoms.atom_sets().iter().find(|(a, _)| a.original_name() == "A$0").unwrap();
        assert_eq!(a0.len(), 1);
    }

    #[test]
    fn field_keeps_only_tuples_inside_the_columns() {
        // A$0->A$1 is inside A x A; the second row has an atom that no sig owns.
        let states = states(&[&["A$0", "A$1"], &["A$9", "A$0"]]);
        let mut types = TypeTable::new(&states[0].sigs);
        let mut atoms = AtomTable::new();
        atoms.atoms(&mut types, &states, 0, 1);
        let mut sets = SetTable::new();
        let alts = vec![vec![1usize, 1]];
        let expr = ExprRef { id: "f", is_sig: false, alternatives: &alts };
        // Java would fail to resolve A$9 in the tuple loop only if it were kept; the mask drops it first.
        sets.set_or_rel(&states, 0, &mut types, &mut atoms, &expr, "this/f", SetFlags::default()).unwrap();
        assert_eq!(sets.rels.len(), 1);
        assert_eq!(sets.rels[0].0.name(), "f");
        assert_eq!(sets.rels[0].1.len(), 1);
        assert_eq!(sets.nonempty.len(), 1);
    }

    #[test]
    fn duplicate_labels_get_quotes() {
        let states = states(&[]);
        let mut types = TypeTable::new(&states[0].sigs);
        let mut atoms = AtomTable::new();
        atoms.atoms(&mut types, &states, 0, 1);
        let mut sets = SetTable::new();
        let alts = vec![vec![1usize]];
        let expr = ExprRef { id: "a", is_sig: true, alternatives: &alts };
        sets.set_or_rel(&states, 0, &mut types, &mut atoms, &expr, "this/A", SetFlags::default()).unwrap();
        sets.set_or_rel(&states, 0, &mut types, &mut atoms, &expr, "this/A", SetFlags::default()).unwrap();
        assert_eq!(sets.sets[1].name(), "A'");
        assert_eq!(unique_base_label("this/Int"), "Int'");
        assert_eq!(unique_base_label("$x"), "$x");
    }

    #[test]
    fn nonempty_scans_every_trace_state() {
        let mut s0 = states(&[]);
        let s1 = states(&[&["A$0", "A$1"]]);
        s0.push(s1[0].clone());
        let mut types = TypeTable::new(&s0[0].sigs);
        let mut atoms = AtomTable::new();
        atoms.atoms(&mut types, &s0, 0, 1);
        let mut sets = SetTable::new();
        let alts = vec![vec![1usize, 1]];
        let expr = ExprRef { id: "f", is_sig: false, alternatives: &alts };
        sets.set_or_rel(&s0, 0, &mut types, &mut atoms, &expr, "this/f", SetFlags::default()).unwrap();
        assert!(sets.rels[0].1.is_empty());
        assert_eq!(sets.nonempty.len(), 1);
    }
}
