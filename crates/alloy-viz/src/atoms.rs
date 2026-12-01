//! Port of the atom half of `edu.mit.csail.sdg.alloy4viz.StaticInstanceReader` for primitive sigs:
//! `atoms(sol, s, state)` (sig atoms minus the atoms of its children, most specific sig wins),
//! plus the `atom2sets` / `string2atom` / `nonempty_elems` bookkeeping it touches.
//! Sets and relations (`setOrRel`) and the Int/seq loop come in G1.4b-2/3.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::element::{AlloyAtom, AlloyType};
use crate::raw::SolutionError;
use crate::relation::AlloySet;
use crate::solution::StateSolution;
use crate::types::TypeTable;

/// The atom-side state of `StaticInstanceReader`.
#[derive(Debug, Default)]
pub struct AtomTable {
    /// Java `atom2sets` (`LinkedHashMap<AlloyAtom, Set<AlloySet>>`): insertion order, `put` on an equal
    /// key keeps the position. The sets are added by `SetTable::set_or_rel` (`add_set`).
    atom2sets: Vec<(AlloyAtom, Vec<AlloySet>)>,
    atom_pos: HashMap<AlloyAtom, usize>,
    /// Java `string2atom`: atom label -> atom (last `put` wins).
    pub string2atom: HashMap<String, AlloyAtom>,
    /// Java `nonempty_elems`, restricted to the types this half produces (merged into the
    /// `AlloyElement` set once the set/relation half exists).
    pub nonempty_types: HashSet<AlloyType>,
}

impl AtomTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java `atom2sets.put(at, new LinkedHashSet<AlloySet>()); string2atom.put(label, at);`
    // Java: StaticInstanceReader.atoms (the two puts)
    pub fn put_atom(&mut self, at: AlloyAtom, label: &str) {
        match self.atom_pos.get(&at) {
            Some(&pos) => self.atom2sets[pos].1.clear(),
            None => {
                self.atom_pos.insert(at.clone(), self.atom2sets.len());
                self.atom2sets.push((at.clone(), Vec::new()));
            }
        }
        self.string2atom.insert(label.to_string(), at);
    }

    /// Java `atom2sets.put(at, new LinkedHashSet<AlloySet>())` without the `string2atom` put
    /// (the meta branch's `sigMETA` does not label its atoms).
    // Java: StaticInstanceReader.sigMETA (atom2sets.put)
    pub fn put_atom_sets_only(&mut self, at: AlloyAtom) {
        match self.atom_pos.get(&at) {
            Some(&pos) => self.atom2sets[pos].1.clear(),
            None => {
                self.atom_pos.insert(at.clone(), self.atom2sets.len());
                self.atom2sets.push((at, Vec::new()));
            }
        }
    }

    /// Java `atom2sets.get(at).add(set)` (a no-op when `at` is not a key, which Java would NPE on).
    // Java: StaticInstanceReader.sigMETA (atom2sets.get(atom).add)
    pub fn push_atom_set(&mut self, at: &AlloyAtom, set: AlloySet) {
        if let Some(&pos) = self.atom_pos.get(at) {
            let sets = &mut self.atom2sets[pos].1;
            if !sets.contains(&set) {
                sets.push(set);
            }
        }
    }

    /// Java `atom2sets.remove(at)`; later entries keep their order.
    // Java: StaticInstanceReader (atom2sets.remove(univAtom) and friends)
    pub fn remove_atom(&mut self, at: &AlloyAtom) {
        if let Some(pos) = self.atom_pos.remove(at) {
            self.atom2sets.remove(pos);
            self.atom_pos = self.atom2sets.iter().enumerate().map(|(i, (a, _))| (a.clone(), i)).collect();
        }
    }

    /// The atoms in `atom2sets`, in Java's iteration order.
    pub fn atom2sets(&self) -> impl Iterator<Item = &AlloyAtom> {
        self.atom2sets.iter().map(|(a, _)| a)
    }

    /// `atom2sets` as (atom, sets) pairs in Java's iteration order.
    pub fn atom_sets(&self) -> &[(AlloyAtom, Vec<AlloySet>)] {
        &self.atom2sets
    }

    /// Java `atom2sets.get(string2atom.get(label)).add(set)` (a `LinkedHashSet`: no duplicates).
    // Java: StaticInstanceReader.setOrRel (the atom2sets fill)
    pub fn add_set(&mut self, label: &str, set: &AlloySet) -> Result<(), SolutionError> {
        let pos = self
            .string2atom
            .get(label)
            .and_then(|at| self.atom_pos.get(at))
            .copied()
            .ok_or_else(|| SolutionError {
                kind: "ErrorFatal",
                msg: format!("Unexpected XML inconsistency: cannot resolve atom {label}"),
            })?;
        let sets = &mut self.atom2sets[pos].1;
        if !sets.contains(set) {
            sets.push(set.clone());
        }
        Ok(())
    }

    /// Java `atoms(sol, Sig.STRING, state)`: the String atoms are `A4Solution.strings` (no `<sig>` tuples in
    /// the XML for the builtin sig). Same unnumbered-singleton rule as primitive sigs; `nonempty` is set when
    /// any trace state has a string (all states share the same set here).
    // Java: StaticInstanceReader.atoms (called for toplevels with Sig.STRING)
    pub fn string_atoms(&mut self, strings: &BTreeSet<String>, trace_len: usize) {
        let single = strings.len() == 1;
        for label in strings {
            let i = parse_index(label);
            let index = if single { i32::MAX } else { i };
            let at = AlloyAtom::with_original_name(AlloyType::string(), index, label);
            self.put_atom(at, label);
        }
        if !strings.is_empty() && trace_len > 0 {
            self.nonempty_types.insert(AlloyType::string());
        }
    }

    /// Java `atoms(sol, s, state)` for the primitive sig at index `idx` of `states[state]`.
    /// Children are handled first (recursively), exactly as Java does, so `ts` gets the same
    /// insertion order. `nonempty` then scans every trace state.
    // Java: StaticInstanceReader.atoms(A4Solution, PrimSig, int)
    pub fn atoms(&mut self, types: &mut TypeTable, states: &[StateSolution], state: usize, idx: usize) {
        let sigs = &states[state].sigs;
        for c in children_of(sigs, idx) {
            self.atoms(types, states, state, c);
        }
        let own = own_atoms(sigs, idx);
        let single = own.len() == 1;
        for label in &own {
            let i = parse_index(label);
            // Java: ts.size() == 1 && s.isVariable == null ? Integer.MAX_VALUE : i
            let index = if single && !sigs[idx].raw.is_var { i32::MAX } else { i };
            let ty = types.sig(sigs, idx);
            let at = AlloyAtom::with_original_name(ty, index, label);
            self.put_atom(at, label);
        }
        let id = &sigs[idx].raw.id;
        for st in states {
            // Java: sol.eval(s.minus(sum), i) for every trace state i; the sig is matched by identity (ID).
            let Some(j) = st.sigs.iter().position(|x| &x.raw.id == id) else {
                continue;
            };
            if !own_atoms(&st.sigs, j).is_empty() {
                let ty = types.sig(&st.sigs, j);
                self.nonempty_types.insert(ty);
                break;
            }
        }
    }
}

/// Java `s.children()` of a PrimSig: the sigs whose `parentID` is `idx`, in document order.
fn children_of(sigs: &[crate::solution::SolSig], idx: usize) -> Vec<usize> {
    sigs.iter().enumerate().filter(|(_, c)| c.parent == Some(idx)).map(|(i, _)| i).collect()
}

/// Java `s.minus(sum)` with `sum` = union of the children: closure atoms of `idx` that no child has.
// Java: StaticInstanceReader.atoms (`Expr sum`, then `s.minus(sum)`)
fn own_atoms(sigs: &[crate::solution::SolSig], idx: usize) -> BTreeSet<String> {
    let mut out = sigs[idx].atoms.clone();
    for c in children_of(sigs, idx) {
        for a in &sigs[c].atoms {
            out.remove(a);
        }
    }
    out
}

/// Java: `atom.lastIndexOf('$')` then `Integer.parseInt(rest)`; on failure `Integer.MAX_VALUE`.
// Java: StaticInstanceReader.atoms (the `dollar`/`parseInt` block)
pub fn parse_index(atom: &str) -> i32 {
    let tail = match atom.rfind('$') {
        Some(p) => &atom[p + 1..],
        None => atom,
    };
    tail.parse::<i32>().unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw::RawSig;
    use crate::solution::{SolSig, StateSolution};

    fn sig(id: &str, label: &str, parent: Option<usize>, atoms: &[&str], var: bool) -> SolSig {
        SolSig {
            raw: RawSig {
                id: id.into(),
                label: label.into(),
                builtin: false,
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
            },
            parent,
            subset_parents: Vec::new(),
            atoms: atoms.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// univ(0) <- Animal(1) <- Dog(2); Animal has no own atoms, Dog has `Dog$0`, `Dog$1`.
    fn states() -> Vec<StateSolution> {
        let univ = SolSig { raw: RawSig { builtin: true, ..sig("univ", "univ", None, &[], false).raw }, parent: None, subset_parents: vec![], atoms: BTreeSet::new() };
        let animal = sig("a", "this/Animal", Some(0), &["Dog$0", "Dog$1"], false);
        let dog = sig("d", "this/Dog", Some(1), &["Dog$0", "Dog$1"], false);
        let mut st = StateSolution::default();
        st.sigs = vec![univ, animal, dog];
        vec![st]
    }

    #[test]
    fn parse_index_takes_text_after_last_dollar() {
        assert_eq!(parse_index("Dog$12"), 12);
        assert_eq!(parse_index("3"), 3);
        assert_eq!(parse_index("a$b"), i32::MAX);
        assert_eq!(parse_index("x$-4"), -4);
    }

    #[test]
    fn most_specific_sig_owns_the_atom() {
        let states = states();
        let mut types = TypeTable::new(&states[0].sigs);
        let mut atoms = AtomTable::new();
        // Animal's own atoms are closure(Animal) minus closure(Dog) = {}.
        atoms.atoms(&mut types, &states, 0, 1);
        assert!(atoms.string2atom.get("Dog$0").is_some_and(|a| a.ty().name() == "Dog"));
        assert_eq!(atoms.atom2sets().count(), 2);
        assert!(atoms.nonempty_types.contains(&AlloyType::new("Dog", false, false, false, false, false, false, false)));
        assert!(!atoms.nonempty_types.iter().any(|t| t.name() == "Animal"));
    }

    #[test]
    fn single_atom_is_unnumbered_unless_variable() {
        let univ = sig("univ", "univ", None, &[], false);
        let mut u = univ;
        u.raw.builtin = true;
        let one = sig("o", "this/One", Some(0), &["One$0"], false);
        let mut st = StateSolution::default();
        st.sigs = vec![u, one];
        let states = vec![st];
        let mut types = TypeTable::new(&states[0].sigs);
        let mut atoms = AtomTable::new();
        atoms.atoms(&mut types, &states, 0, 1);
        assert_eq!(atoms.string2atom["One$0"].index(), i32::MAX);

        let var_states = {
            let mut s = states[0].clone();
            s.sigs[1].raw.is_var = true;
            s.sigs[1].raw.id = "o".into();
            vec![s]
        };
        let mut types = TypeTable::new(&var_states[0].sigs);
        let mut atoms = AtomTable::new();
        atoms.atoms(&mut types, &var_states, 0, 1);
        assert_eq!(atoms.string2atom["One$0"].index(), 0);
    }
}
