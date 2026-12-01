//! Port of `edu.mit.csail.sdg.alloy4viz.AlloyInstance`: the atom/set/type/relation indexes of one
//! instance, built from the raw maps and filtered against the model.
//!
//! Java keeps `atom2sets` in a `TreeMap` (keys ordered by `AlloyAtom.compareTo`, so two atoms that
//! compare equal are one key: a later `put` replaces the value, the first key object stays). The
//! Rust side keeps that as a sorted `Vec` with the same replace-on-equal rule. `type2atoms`,
//! `set2atoms` and `rel2tuples` are only read by key (`type2atoms(..)` and friends), so they are
//! hash maps here; no API exposes their iteration order.

use crate::element::{AlloyAtom, AlloyType};
use crate::model::AlloyModel;
use crate::relation::{AlloyRelation, AlloySet};
use crate::tuple::AlloyTuple;
use std::collections::HashMap;

/// Port of `AlloyInstance`. `originalA4` is not ported (the visualizer reads only the indexes).
// Java: AlloyInstance
#[derive(Debug)]
pub struct AlloyInstance {
    // Java: AlloyInstance.isMetamodel / filename / commandname / model / tracelen / looplen (public finals)
    pub is_metamodel: bool,
    pub filename: String,
    pub commandname: String,
    pub model: AlloyModel,
    pub tracelen: i32,
    pub looplen: i32,
    // Java: atom2sets (TreeMap<AlloyAtom, ConstList<AlloySet>>), sorted by AlloyAtom.compareTo
    atom2sets: Vec<(AlloyAtom, Vec<AlloySet>)>,
    // Java: set2atoms / type2atoms (sorted lists per key), rel2tuples (sorted TreeSet per key)
    set2atoms: HashMap<AlloySet, Vec<AlloyAtom>>,
    type2atoms: HashMap<AlloyType, Vec<AlloyAtom>>,
    rel2tuples: HashMap<AlloyRelation, Vec<AlloyTuple>>,
}

impl AlloyInstance {
    // Java: AlloyInstance(A4Solution, String, String, AlloyModel, Map<AlloyAtom,Set<AlloySet>>,
    //       Map<AlloyRelation,Set<AlloyTuple>>, boolean, int, int)
    // `atom2sets` / `rel2tuples` are the input maps as (key, value) pairs in Java's iteration order.
    pub fn new(
        filename: &str,
        commandname: &str,
        model: AlloyModel,
        atom2sets: Vec<(AlloyAtom, Vec<AlloySet>)>,
        rel2tuples: Vec<(AlloyRelation, Vec<AlloyTuple>)>,
        is_metamodel: bool,
        tracelen: i32,
        looplen: i32,
    ) -> Self {
        // First, atom2sets: a TreeMap keyed by AlloyAtom.compareTo.
        let mut a2s: Vec<(AlloyAtom, Vec<AlloySet>)> = Vec::new();
        for (atom, sets_in) in atom2sets {
            // We discard any AlloyAtom whose type is not in this model.
            if !model.has_type(atom.ty()) {
                continue;
            }
            // We discard any AlloySet not in this model, and any set whose type does not
            // contain the atom's type.
            let mut sets: Vec<AlloySet> = sets_in
                .into_iter()
                .filter(|s| {
                    model.sets().contains(s) && model.is_equal_or_subtype(atom.ty(), s.ty())
                })
                .collect();
            // Java: Collections.sort(sets) (stable)
            sets.sort_by(|a, b| a.compare_to(b).cmp(&0));
            match a2s.binary_search_by(|(k, _)| k.compare_to(Some(&atom)).cmp(&0)) {
                // TreeMap.put on an equal key: the value is replaced, the key object is kept.
                Ok(i) => a2s[i].1 = sets,
                Err(i) => a2s.insert(i, (atom, sets)),
            }
        }

        // Next, set2atoms: iterate atom2sets in key order, then sort the lists of model sets.
        let mut set2atoms: HashMap<AlloySet, Vec<AlloyAtom>> = HashMap::new();
        for (atom, sets) in &a2s {
            for set in sets {
                set2atoms.entry(set.clone()).or_default().push(atom.clone());
            }
        }
        for set in model.sets() {
            if let Some(atoms) = set2atoms.get_mut(set) {
                atoms.sort_by(|a, b| a.compare_to(Some(b)).cmp(&0));
            }
        }

        // Next, type2atoms: every atom counts for its type and all supertypes (getSuperType chain).
        let mut type2atoms: HashMap<AlloyType, Vec<AlloyAtom>> = HashMap::new();
        for (atom, _) in &a2s {
            let mut t = Some(atom.ty().clone());
            while let Some(cur) = t {
                type2atoms
                    .entry(cur.clone())
                    .or_default()
                    .push(atom.clone());
                t = model.get_super_type(&cur);
            }
        }
        for ty in model.types() {
            if let Some(atoms) = type2atoms.get_mut(ty) {
                atoms.sort_by(|a, b| a.compare_to(Some(b)).cmp(&0));
            }
        }

        // Finally, rel2tuples. Each tuple must have the relation's arity, and every atom of the
        // tuple must be in atom2sets with a type that is a subtype of the column type. The tuples
        // are a TreeSet (AlloyTuple.compareTo), so duplicates collapse.
        let mut r2t: HashMap<AlloyRelation, Vec<AlloyTuple>> = HashMap::new();
        for (rel, tuples_in) in rel2tuples {
            // We discard any AlloyRelation not in this model.
            if !model.relations().contains(&rel) {
                continue;
            }
            let mut tuples: Vec<AlloyTuple> = Vec::new();
            for tuple in tuples_in {
                // The arity must match.
                if tuple.arity() != rel.arity() {
                    continue;
                }
                let mut ok = true;
                for (i, a) in tuple.atoms().iter().enumerate() {
                    // Every atom must exist (Java containsKey on the TreeMap: compareTo equality).
                    if a2s
                        .binary_search_by(|(k, _)| k.compare_to(Some(a)).cmp(&0))
                        .is_err()
                    {
                        ok = false;
                        break;
                    }
                    // Atom must match the type.
                    if !model.is_equal_or_subtype(a.ty(), &rel.types()[i]) {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    if let Err(i) = tuples.binary_search_by(|t| t.compare_to(&tuple).cmp(&0)) {
                        tuples.insert(i, tuple);
                    }
                }
            }
            if !tuples.is_empty() {
                r2t.insert(rel, tuples);
            }
        }

        AlloyInstance {
            is_metamodel,
            filename: filename.to_string(),
            commandname: commandname.to_string(),
            model,
            tracelen,
            looplen,
            atom2sets: a2s,
            set2atoms,
            type2atoms,
            rel2tuples: r2t,
        }
    }

    // Java: getAllAtoms(): the sorted key set of atom2sets.
    pub fn all_atoms(&self) -> Vec<&AlloyAtom> {
        self.atom2sets.iter().map(|(a, _)| a).collect()
    }

    // Java: atom2sets(AlloyAtom): sorted sets of this atom; empty if the atom is unknown.
    pub fn atom2sets(&self, atom: &AlloyAtom) -> &[AlloySet] {
        match self
            .atom2sets
            .binary_search_by(|(k, _)| k.compare_to(Some(atom)).cmp(&0))
        {
            Ok(i) => &self.atom2sets[i].1,
            Err(_) => &[],
        }
    }

    // Java: type2atoms(AlloyType): sorted atoms of this type and its subtypes; empty if none.
    pub fn type2atoms(&self, ty: &AlloyType) -> &[AlloyAtom] {
        self.type2atoms.get(ty).map(|v| v.as_slice()).unwrap_or(&[])
    }

    // Java: set2atoms(AlloySet): sorted atoms in this set; empty if none.
    pub fn set2atoms(&self, set: &AlloySet) -> &[AlloyAtom] {
        self.set2atoms.get(set).map(|v| v.as_slice()).unwrap_or(&[])
    }

    // Java: relation2tuples(AlloyRelation): sorted tuples of this relation; empty if none.
    pub fn relation2tuples(&self, rel: &AlloyRelation) -> &[AlloyTuple] {
        self.rel2tuples
            .get(rel)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn ty(name: &str) -> AlloyType {
        AlloyType::new(name, false, false, false, false, false, false, false)
    }

    // univ > Animal > {Dog}; Ghost is not in the model.
    fn model_with(sets: &[AlloySet], rels: &[AlloyRelation]) -> AlloyModel {
        let mut map = HashMap::new();
        map.insert(ty("Dog"), ty("Animal"));
        map.insert(ty("Animal"), AlloyType::univ());
        AlloyModel::new(&[ty("Dog"), ty("Animal")], sets, rels, HashSet::new(), &map)
    }

    #[test]
    fn filters_and_indexes() {
        let dog = ty("Dog");
        let pets = AlloySet::new("pets", false, false, false, false, ty("Animal"));
        let other = AlloySet::new("other", false, false, false, false, ty("Dog"));
        let walks = AlloyRelation::new(
            "walks",
            false,
            false,
            false,
            false,
            vec![ty("Dog"), ty("Animal")],
        )
        .unwrap();
        let model = model_with(&[pets.clone()], &[walks.clone()]);
        let d1 = AlloyAtom::new(dog.clone(), 1);
        let d0 = AlloyAtom::new(dog.clone(), 0);
        let ghost = AlloyAtom::new(ty("Ghost"), 0);
        let inst = AlloyInstance::new(
            "f.als",
            "run$1",
            model,
            vec![
                (d1.clone(), vec![pets.clone(), other.clone()]), // `other` is not in the model
                (d0.clone(), vec![pets.clone()]),
                (ghost.clone(), vec![pets.clone()]), // type not in the model: dropped
            ],
            vec![(
                walks.clone(),
                vec![
                    AlloyTuple::new(vec![d1.clone(), d0.clone()]).unwrap(), // Dog, Dog: ok (Dog <: Animal)
                    AlloyTuple::new(vec![d1.clone(), ghost.clone()]).unwrap(), // ghost atom: dropped
                ],
            )],
            false,
            3,
            -1,
        );
        assert_eq!(inst.all_atoms().len(), 2);
        assert_eq!(inst.atom2sets(&d1), &[pets.clone()]);
        assert!(inst.atom2sets(&ghost).is_empty());
        assert_eq!(inst.set2atoms(&pets), &[d0.clone(), d1.clone()]);
        assert!(inst.set2atoms(&other).is_empty());
        assert_eq!(inst.type2atoms(&dog), &[d0.clone(), d1.clone()]);
        assert_eq!(inst.type2atoms(&ty("Animal")), &[d0.clone(), d1.clone()]);
        assert_eq!(inst.relation2tuples(&walks).len(), 1);
        assert_eq!(inst.commandname, "run$1");
        assert_eq!((inst.tracelen, inst.looplen), (3, -1));
    }

    #[test]
    fn tuple_arity_and_type_checks() {
        let d = AlloyAtom::new(ty("Dog"), 0);
        let rel = AlloyRelation::new("r", false, false, false, false, vec![ty("Dog"), ty("Dog")])
            .unwrap();
        let model = model_with(&[], &[rel.clone()]);
        let inst = AlloyInstance::new(
            "f.als",
            "c",
            model,
            vec![(d.clone(), vec![])],
            vec![(
                rel.clone(),
                vec![AlloyTuple::new(vec![d.clone(), d.clone(), d.clone()]).unwrap()],
            )],
            false,
            0,
            0,
        );
        // Arity 3 against a 2-column relation: discarded, so the relation has no entry at all.
        assert!(inst.relation2tuples(&rel).is_empty());
    }

    #[test]
    fn duplicate_atoms_replace_value_and_unknown_keys_are_empty() {
        let model = model_with(&[], &[]);
        let d = AlloyAtom::new(ty("Dog"), 5);
        let inst = AlloyInstance::new(
            "f",
            "c",
            model,
            vec![(d.clone(), vec![]), (AlloyAtom::new(ty("Dog"), 5), vec![])],
            vec![],
            true,
            1,
            1,
        );
        assert_eq!(inst.all_atoms().len(), 1);
        // The one Dog atom also counts for its supertype Animal (getSuperType walk); Ghost-type is absent.
        assert_eq!(inst.type2atoms(&ty("Animal")).len(), 1);
        assert!(inst.type2atoms(&ty("Ghost")).is_empty());
        assert!(inst.is_metamodel);
    }
}
