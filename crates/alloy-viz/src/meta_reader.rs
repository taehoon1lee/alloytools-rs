//! Port of the meta-model branch of `edu.mit.csail.sdg.alloy4viz.StaticInstanceReader`'s constructor
//! (`if (isMeta) { ... }`): the `sigMETA` recursions over prim sigs (from `univ`) and subset sigs,
//! the meta sets (abstract/one/lone/some/var/enum/enum-member), field relations built from their
//! declared column types, the `in`/`=` relations, and the `extends`/`member` tail with the builtin
//! pruning. No corpus input is a metamodel instance, so this is checked by unit tests only.
//!
//! Java's `A4Solution` is replaced by the per-state `StateSolution` (see `solution.rs`).

use std::collections::HashMap;

use crate::atoms::AtomTable;
use crate::element::{AlloyAtom, AlloyType};
use crate::raw::SolutionError;
use crate::relation::{AlloyRelation, AlloySet};
use crate::sets::{SetFlags, SetTable};
use crate::solution::{SolSig, StateSolution};
use crate::tuple::AlloyTuple;
use crate::types::TypeTable;

/// What the meta branch leaves behind: the type map, the atom map and the sets/relations.
#[derive(Debug)]
pub struct MetaParts {
    pub types: TypeTable,
    pub atoms: AtomTable,
    pub sets: SetTable,
}

fn fatal(msg: impl Into<String>) -> SolutionError {
    SolutionError { kind: "ErrorFatal", msg: msg.into() }
}

fn tuple(atoms: Vec<AlloyAtom>) -> Result<AlloyTuple, SolutionError> {
    AlloyTuple::new(atoms).map_err(fatal)
}

// Java: LinkedHashSet.add
fn add_unique<T: PartialEq>(v: &mut Vec<T>, x: T) {
    if !v.contains(&x) {
        v.push(x);
    }
}

// Java: LinkedHashMap.put on a relation key (an equal key keeps its position and gets the new value)
fn put_rel(rels: &mut Vec<(AlloyRelation, Vec<AlloyTuple>)>, rel: AlloyRelation, tuples: Vec<AlloyTuple>) {
    match rels.iter_mut().find(|(r, _)| *r == rel) {
        Some(entry) => entry.1 = tuples,
        None => rels.push((rel, tuples)),
    }
}

/// The Java meta-only state of one `StaticInstanceReader`; sigs are keyed by their index in the state.
struct Meta<'a> {
    sigs: &'a [SolSig],
    types: TypeTable,
    atoms: AtomTable,
    sets: SetTable,
    /// Java `sig2atom`.
    sig2atom: HashMap<usize, AlloyAtom>,
    /// Java `exts`, `mems`, `ins`, `eqs` (LinkedHashSets).
    exts: Vec<AlloyTuple>,
    mems: Vec<AlloyTuple>,
    ins: Vec<AlloyTuple>,
    eqs: Vec<AlloyTuple>,
    /// Names of the meta sets that got at least one atom (Java `absts.size() > 0` etc.), in first-seen order.
    seen: Vec<&'static str>,
    /// Java `sig2type.put(null, SET)` happens once however many times it is called.
    null_key_set: bool,
}

impl<'a> Meta<'a> {
    // Java: a SubsetSig (non-empty `parents`) as opposed to a PrimSig
    fn is_subset(&self, idx: usize) -> bool {
        !self.sigs[idx].raw.parents.is_empty()
    }

    // Java: Sig.UNIV and the other builtin sigs, looked up by label
    fn builtin_idx(&self, label: &str) -> Option<usize> {
        self.sigs.iter().position(|s| s.raw.builtin && s.raw.label == label)
    }

    fn univ(&self) -> Option<usize> {
        self.builtin_idx("univ")
    }

    // Java: PrimSig.isEnumMember (the parent is an enum)
    // Java: Sig.isEnumMember
    fn is_enum_member(&self, idx: usize) -> bool {
        if self.is_subset(idx) {
            return false;
        }
        match self.sigs[idx].parent {
            Some(p) => self.sigs[p].raw.is_enum,
            None => false,
        }
    }

    fn atom_of(&self, idx: usize) -> Result<AlloyAtom, SolutionError> {
        self.sig2atom.get(&idx).cloned().ok_or_else(|| fatal("meta reader: sig has no atom"))
    }

    // Java: atom2sets.get(atom).add(set) plus the `absts`/`ones`/... list it also joins
    fn mark(&mut self, atom: &AlloyAtom, set_name: &'static str) {
        self.atoms.push_atom_set(atom, AlloySet::meta(set_name));
        add_unique(&mut self.seen, set_name);
    }

    // Java: sig2type.put(null, AlloyType.SET)
    fn set_null_key(&mut self) {
        if !self.null_key_set {
            self.null_key_set = true;
            self.types.push_value(AlloyType::set());
        }
    }

    /// Java `sigMETA(PrimSig s)`: returns the type of the sig (created on first visit).
    // Java: StaticInstanceReader.sigMETA(PrimSig)
    fn sig_meta_prim(&mut self, idx: usize) -> Result<AlloyType, SolutionError> {
        let sigs = self.sigs;
        let s = &sigs[idx];
        if let Some(ty) = self.types.type_of(&s.raw.id) {
            return Ok(ty.clone());
        }
        let ty = self.types.meta_type(sigs, idx);
        let index = if ty == AlloyType::seq_int() { i32::MIN } else { i32::MAX };
        let atom = AlloyAtom::with_original_name(ty.clone(), index, &s.raw.label);
        self.atoms.put_atom_sets_only(atom.clone());
        self.sig2atom.insert(idx, atom.clone());
        if let Some(p) = s.parent {
            if Some(p) != self.univ() {
                let parent_ty = self.sig_meta_prim(p)?;
                self.types.ts_put(ty.clone(), parent_ty);
            }
            let parent_atom = self.atom_of(p)?;
            let t = tuple(vec![atom.clone(), parent_atom])?;
            if !self.is_enum_member(idx) {
                add_unique(&mut self.exts, t);
            } else {
                add_unique(&mut self.mems, t);
            }
        }
        if s.raw.is_enum {
            self.mark(&atom, "enum");
        } else if s.raw.is_abstract {
            self.mark(&atom, "abstract");
        }
        if self.is_enum_member(idx) {
            self.mark(&atom, "enum-member");
        } else if s.raw.is_one {
            self.mark(&atom, "one");
        }
        if s.raw.is_lone {
            self.mark(&atom, "lone");
        }
        if s.raw.is_some {
            self.mark(&atom, "some");
        }
        if s.raw.is_var {
            self.mark(&atom, "var");
        }
        // Java: children() (PrimSig children, or the toplevels for univ) in sig order.
        let children: Vec<usize> = (0..sigs.len()).filter(|&j| sigs[j].parent == Some(idx) && !self.is_subset(j)).collect();
        for c in children {
            self.sig_meta_prim(c)?;
        }
        Ok(ty)
    }

    /// Java `sigMETA(SubsetSig s)`: a subset sig is an atom with `ins`/`eqs` links to its parents.
    // Java: StaticInstanceReader.sigMETA(SubsetSig)
    fn sig_meta_subset(&mut self, idx: usize) -> Result<(), SolutionError> {
        let sigs = self.sigs;
        let s = &sigs[idx];
        if self.types.type_of(&s.raw.id).is_some() {
            return Ok(());
        }
        let ty = self.types.meta_type(sigs, idx);
        let atom = AlloyAtom::with_original_name(ty.clone(), i32::MAX, &s.raw.label);
        self.atoms.put_atom_sets_only(atom.clone());
        self.sig2atom.insert(idx, atom.clone());
        self.types.ts_put(ty, AlloyType::set());
        for &p in &s.subset_parents {
            if self.is_subset(p) {
                self.sig_meta_subset(p)?;
            } else {
                self.sig_meta_prim(p)?;
            }
            let t = tuple(vec![atom.clone(), self.atom_of(p)?])?;
            if !s.raw.is_exact {
                add_unique(&mut self.ins, t);
            } else {
                add_unique(&mut self.eqs, t);
            }
        }
        if s.raw.is_one {
            self.mark(&atom, "one");
        }
        if s.raw.is_lone {
            self.mark(&atom, "lone");
        }
        if s.raw.is_some {
            self.mark(&atom, "some");
        }
        if s.raw.is_var {
            self.mark(&atom, "var");
        }
        Ok(())
    }

    /// Java `univAtom`/`intAtom`/...: the builtin sig's atom, or `None` when a relation tuple uses it.
    fn free_builtin_atom(&self, label: &str) -> Option<AlloyAtom> {
        let idx = self.builtin_idx(label)?;
        let atom = self.sig2atom.get(&idx)?;
        let used = self.sets.rels.iter().any(|(_, ts)| ts.iter().any(|t| t.atoms().contains(atom)));
        if used {
            None
        } else {
            Some(atom.clone())
        }
    }
}

/// Java `StaticInstanceReader` constructor, `if (isMeta)` branch, for the state `states[state]`.
// Java: StaticInstanceReader.StaticInstanceReader (the `if (isMeta)` block)
pub fn read_meta(states: &[StateSolution], state: usize) -> Result<MetaParts, SolutionError> {
    let st = states.get(state).ok_or_else(|| fatal(format!("state {state} out of range")))?;
    let sigs = &st.sigs[..];
    let mut m = Meta {
        sigs,
        types: TypeTable::default(),
        atoms: AtomTable::new(),
        sets: SetTable::new(),
        sig2atom: HashMap::new(),
        exts: Vec::new(),
        mems: Vec::new(),
        ins: Vec::new(),
        eqs: Vec::new(),
        seen: Vec::new(),
        null_key_set: false,
    };
    let univ = m.univ().ok_or_else(|| fatal("meta reader: no univ sig"))?;
    m.sig_meta_prim(univ)?;
    for idx in 0..sigs.len() {
        if m.is_subset(idx) {
            m.sig_meta_subset(idx)?;
        }
    }

    // Java: for (Sig s ...) for (Field f : s.getFields()): one relation per declared column alternative,
    // holding the single tuple of the owner/column atoms (not the XML tuples).
    for owner in 0..sigs.len() {
        for f in st.fields.iter().filter(|f| f.parent == Some(owner)) {
            for ps in &f.columns {
                let mut types = Vec::with_capacity(ps.len());
                let mut atoms = Vec::with_capacity(ps.len());
                for &c in ps {
                    types.push(m.types.sig(sigs, c));
                    atoms.push(m.atom_of(c)?);
                }
                let flags = SetFlags { is_private: f.raw.is_private, is_meta: false, is_var: f.raw.is_var, is_skolem: false };
                let rel = m.sets.make_rel(&f.raw.label, flags, types)?;
                put_rel(&mut m.sets.rels, rel, vec![tuple(atoms)?]);
            }
        }
    }

    if !m.ins.is_empty() {
        m.set_null_key();
        let ins = m.ins.clone();
        put_rel(&mut m.sets.rels, AlloyRelation::in_rel(), ins);
    }
    if !m.eqs.is_empty() {
        m.set_null_key();
        let eqs = m.eqs.clone();
        put_rel(&mut m.sets.rels, AlloyRelation::eq_rel(), eqs);
    }

    // Java: sets.add(ABSTRACT) ... sets.add(ENUMMEM), in that order, for the non-empty ones.
    for name in ["abstract", "one", "lone", "some", "var", "enum", "enum-member"] {
        if m.seen.contains(&name) {
            let set = AlloySet::meta(name);
            add_unique(&mut m.sets.sets, set);
        }
    }

    // Java: the builtin atoms still used by a tuple keep their place; the others are pruned from `exts`
    // and from atom2sets.
    let univ_atom = m.free_builtin_atom("univ");
    let int_atom = m.free_builtin_atom("Int");
    let seq_atom = m.free_builtin_atom("seq/Int");
    let str_atom = m.free_builtin_atom("String");
    if let Some(u) = univ_atom {
        m.exts.retain(|t| t.start() != &u && t.end() != &u);
        m.atoms.remove_atom(&u);
    }
    if let Some(s) = str_atom {
        m.exts.retain(|t| t.start() != &s && t.end() != &s);
        m.atoms.remove_atom(&s);
    }
    if let (Some(i), Some(q)) = (int_atom, seq_atom) {
        m.exts.retain(|t| t.start() != &i && t.end() != &i && t.start() != &q && t.end() != &q);
        m.atoms.remove_atom(&i);
        m.atoms.remove_atom(&q);
    }
    if !m.exts.is_empty() {
        let exts = m.exts.clone();
        put_rel(&mut m.sets.rels, AlloyRelation::extends(), exts);
    }
    if !m.mems.is_empty() {
        let mems = m.mems.clone();
        put_rel(&mut m.sets.rels, AlloyRelation::member(), mems);
    }

    Ok(MetaParts { types: m.types, atoms: m.atoms, sets: m.sets })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw::{RawRelation, RawSig};
    use crate::solution::SolRel;
    use std::collections::BTreeSet;

    fn sig(id: &str, label: &str, builtin: bool, parent: Option<usize>) -> SolSig {
        SolSig {
            raw: RawSig { id: id.into(), label: label.into(), builtin, ..RawSig::default() },
            parent,
            subset_parents: Vec::new(),
            atoms: BTreeSet::new(),
        }
    }

    // univ(0), Int(1), seq/Int(2), String(3), A(4, under univ, abstract), B(5, under A)
    fn base_state() -> StateSolution {
        let mut sigs = vec![
            sig("univ", "univ", true, None),
            sig("Int", "Int", true, Some(0)),
            sig("seq/Int", "seq/Int", true, Some(0)),
            sig("String", "String", true, Some(0)),
            sig("A", "this/A", false, Some(0)),
            sig("B", "this/B", false, Some(4)),
        ];
        sigs[4].raw.is_abstract = true;
        StateSolution { sigs, fields: Vec::new(), skolems: Vec::new(), ..StateSolution::default() }
    }

    #[test]
    fn meta_exts_pruned_of_builtin_atoms() {
        let parts = read_meta(&[base_state()], 0).expect("meta read");
        let ext = parts.sets.rels.iter().find(|(r, _)| *r == AlloyRelation::extends()).expect("extends present");
        // only B -> A survives: univ, String, Int and seq/Int are pruned from `exts`
        assert_eq!(ext.1.len(), 1);
        assert_eq!(ext.1[0].start().original_name(), "this/B");
        assert_eq!(ext.1[0].end().original_name(), "this/A");
    }

    #[test]
    fn meta_abstract_set_and_no_univ_atom_left() {
        let parts = read_meta(&[base_state()], 0).expect("meta read");
        assert!(parts.sets.sets.contains(&AlloySet::meta("abstract")));
        assert!(!parts.sets.sets.contains(&AlloySet::meta("one")));
        assert!(parts.atoms.atom_sets().iter().all(|(a, _)| a.original_name() != "univ"));
    }

    #[test]
    fn meta_subset_sig_gives_in_relation() {
        let mut st = base_state();
        let mut sub = sig("S", "this/S", false, None);
        sub.raw.parents = vec!["A".into()];
        sub.subset_parents = vec![4];
        st.sigs.push(sub);
        let parts = read_meta(&[st], 0).expect("meta read");
        let inr = parts.sets.rels.iter().find(|(r, _)| *r == AlloyRelation::in_rel()).expect("in present");
        assert_eq!(inr.1.len(), 1);
        assert_eq!(inr.1[0].start().original_name(), "this/S");
        assert_eq!(inr.1[0].end().original_name(), "this/A");
    }

    #[test]
    fn meta_field_becomes_relation_over_its_declared_columns() {
        let mut st = base_state();
        st.fields.push(SolRel {
            raw: RawRelation { id: "f".into(), label: "this/A.f".into(), ..RawRelation::default() },
            parent: Some(4),
            columns: vec![vec![4, 5]],
            tuples: BTreeSet::new(),
        });
        let parts = read_meta(&[st], 0).expect("meta read");
        let (rel, tuples) = parts.sets.rels.iter().find(|(r, _)| r.name() == "A.f").expect("field relation");
        assert_eq!(rel.arity(), 2);
        assert_eq!(tuples.len(), 1);
        assert_eq!(tuples[0].atoms()[0].original_name(), "this/A");
        assert_eq!(tuples[0].atoms()[1].original_name(), "this/B");
    }

    #[test]
    fn meta_out_of_range_state_is_an_error() {
        assert!(read_meta(&[base_state()], 3).is_err());
    }
}
