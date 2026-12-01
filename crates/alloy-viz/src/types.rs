//! Port of the type half of `edu.mit.csail.sdg.alloy4viz.StaticInstanceReader` (non-metamodel path):
//! the builtin preamble of its constructor, `makeType` (unique labels), `sig(PrimSig)` (one AlloyType per
//! sig plus the `ts` supertype map). The atom, set and relation halves come in G1.4b+.

use std::collections::HashMap;

use crate::element::AlloyType;
use crate::solution::SolSig;
use crate::util::tail_this;

/// Java `StaticInstanceReader.sig2type` (keyed by sig index here) together with `ts`.
#[derive(Debug, Default)]
pub struct TypeTable {
    /// Keyed by the sig `ID` (Java keys by the Sig object, which is the same object in every trace state)
    sig2type: HashMap<String, AlloyType>,
    /// Java `sig2type.values()`: every type made so far, used for the uniqueness check of `makeType`.
    all: Vec<AlloyType>,
    /// Java `ts`: LinkedHashMap from a type to its supertype, in insertion order.
    ts: Vec<(AlloyType, AlloyType)>,
}

impl TypeTable {
    /// Java constructor, non-meta branch: `sig2type` gets univ/Int/seq/Int/String and `ts` gets seq/Int -> Int.
    // Java: StaticInstanceReader constructor (the `!isMeta` preamble)
    pub fn new(sigs: &[SolSig]) -> Self {
        let mut t = TypeTable::default();
        let builtins = [
            AlloyType::univ(),
            AlloyType::int(),
            AlloyType::seq_int(),
            AlloyType::string(),
        ];
        for s in sigs.iter() {
            if !s.raw.builtin {
                continue;
            }
            if let Some(ty) = builtins.iter().find(|b| b.name() == s.raw.label) {
                t.sig2type.insert(s.raw.id.clone(), ty.clone());
            }
        }
        t.all.extend(builtins);
        t.ts_put(AlloyType::seq_int(), AlloyType::int());
        t
    }

    /// Java `sigMETA` type step: builtin sigs map to the builtin types (also recorded in `sig2type`
    /// and in the uniqueness list), every other sig goes through `makeType`. No `ts` link is made here.
    // Java: StaticInstanceReader.sigMETA (the type part)
    pub fn meta_type(&mut self, sigs: &[SolSig], idx: usize) -> AlloyType {
        let s = &sigs[idx];
        let builtin = if s.raw.builtin {
            match s.raw.label.as_str() {
                "univ" => Some(AlloyType::univ()),
                "Int" => Some(AlloyType::int()),
                "seq/Int" => Some(AlloyType::seq_int()),
                "String" => Some(AlloyType::string()),
                _ => None,
            }
        } else {
            None
        };
        let ty = match builtin {
            Some(ty) => {
                self.all.push(ty.clone());
                ty
            }
            None => self.make_type(s),
        };
        self.sig2type.insert(s.raw.id.clone(), ty.clone());
        ty
    }

    /// Java `sig2type.put(null, AlloyType.SET)` adds one value to `sig2type.values()`.
    // Java: StaticInstanceReader (sig2type.put(null, SET))
    pub fn push_value(&mut self, ty: AlloyType) {
        self.all.push(ty);
    }

    /// Java `sig2type.get(s)`: the type of an already-registered sig.
    pub fn type_of(&self, id: &str) -> Option<&AlloyType> {
        self.sig2type.get(id)
    }

    /// Java `ts` in insertion order.
    /// Java `sig2type.values()` (every type made so far, in creation order).
    pub fn all_types(&self) -> &[AlloyType] {
        &self.all
    }

    pub fn ts(&self) -> &[(AlloyType, AlloyType)] {
        &self.ts
    }

    /// Java `ts.get(ty)`.
    pub fn super_of(&self, ty: &AlloyType) -> Option<&AlloyType> {
        self.ts.iter().find(|(k, _)| k == ty).map(|(_, v)| v)
    }

    // Java: LinkedHashMap.put — an existing key keeps its position and gets the new value.
    pub(crate) fn ts_put(&mut self, key: AlloyType, value: AlloyType) {
        match self.ts.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = value,
            None => self.ts.push((key, value)),
        }
    }

    // Java: makeType(label, isOne, isAbstract, isBuiltin=false, isPrivate, isMeta, isEnum, isVar).
    // The label gets `this/` removed, then `'` is appended until no existing type has that name.
    fn make_type(&mut self, s: &SolSig) -> AlloyType {
        let mut label = tail_this(&s.raw.label);
        loop {
            let ans = AlloyType::new(
                &label,
                s.raw.is_one,
                s.raw.is_abstract,
                false,
                s.raw.is_private,
                s.raw.is_meta,
                s.raw.is_enum,
                s.raw.is_var,
            );
            if !self.all.contains(&ans) {
                self.all.push(ans.clone());
                return ans;
            }
            label.push('\'');
        }
    }

    /// Java `sig(PrimSig s)`: the AlloyType of sig `idx`, created with its supertype chain if needed.
    /// The parent is only linked when it is not `univ` (Java `s.parent != Sig.UNIV`).
    // Java: StaticInstanceReader.sig(PrimSig)
    pub fn sig(&mut self, sigs: &[SolSig], idx: usize) -> AlloyType {
        let id = &sigs[idx].raw.id;
        if let Some(ty) = self.sig2type.get(id) {
            return ty.clone();
        }
        let s = &sigs[idx];
        let ans = self.make_type(s);
        self.sig2type.insert(id.clone(), ans.clone());
        if let Some(p) = s.parent {
            if !sigs[p].raw.builtin {
                let parent = self.sig(sigs, p);
                self.ts_put(ans.clone(), parent);
            }
        }
        ans
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw::RawSig;
    use std::collections::BTreeSet;

    fn sig(label: &str, parent: Option<usize>, builtin: bool) -> SolSig {
        sig_with_id(label, label, parent, builtin)
    }

    fn sig_with_id(id: &str, label: &str, parent: Option<usize>, builtin: bool) -> SolSig {
        SolSig {
            raw: RawSig {
                id: id.to_string(),
                label: label.to_string(),
                builtin,
                is_abstract: false,
                is_one: false,
                is_lone: false,
                is_some: false,
                is_private: false,
                is_meta: false,
                is_enum: false,
                is_exact: false,
                is_var: false,
                parent_id: String::new(),
                parents: Vec::new(),
                atoms: Vec::new(),
            },
            parent,
            subset_parents: Vec::new(),
            atoms: BTreeSet::new(),
        }
    }

    #[test]
    fn builtins_and_top_level_sigs() {
        // 0 univ, 1 Int, 2 seq/Int, 3 String, 4 this/House (parent univ)
        let sigs = vec![
            sig("univ", None, true),
            sig("Int", None, true),
            sig("seq/Int", None, true),
            sig("String", None, true),
            sig("this/House", Some(0), false),
        ];
        let mut t = TypeTable::new(&sigs);
        assert_eq!(t.ts().len(), 1);
        assert_eq!(t.super_of(&AlloyType::seq_int()), Some(&AlloyType::int()));
        let house = t.sig(&sigs, 4);
        assert_eq!(house.name(), "House");
        assert_eq!(t.ts().len(), 1, "univ parent is not recorded");
        assert_eq!(t.type_of("Int"), Some(&AlloyType::int()));
    }

    #[test]
    fn child_links_parent_and_labels_stay_unique() {
        // 0 univ, 1 this/A, 2 this/A (second sig with the same label), 3 this/Sub (parent 1)
        let sigs = vec![
            sig("univ", None, true),
            sig_with_id("A1", "this/A", Some(0), false),
            sig_with_id("A2", "this/A", Some(0), false),
            sig("this/Sub", Some(1), false),
        ];
        let mut t = TypeTable::new(&sigs);
        let sub = t.sig(&sigs, 3);
        assert_eq!(sub.name(), "Sub");
        let a = t.sig(&sigs, 1);
        assert_eq!(a.name(), "A");
        let a2 = t.sig(&sigs, 2);
        assert_eq!(a2.name(), "A'");
        assert_eq!(t.super_of(&sub).map(|x| x.name().to_string()), Some("A".into()));
        // Java `ts` order: the parent is inserted before the child that triggered it.
        let names: Vec<&str> = t.ts().iter().map(|(k, _)| k.name()).collect();
        assert_eq!(names, vec!["seq/Int", "Sub"]);
    }

    #[test]
    fn tail_this_removes_every_prefix_occurrence() {
        assert_eq!(tail_this("this/a/this/B"), "a/B");
    }
}
