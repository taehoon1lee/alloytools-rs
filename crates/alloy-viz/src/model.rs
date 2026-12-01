//! Port of `edu.mit.csail.sdg.alloy4viz.AlloyModel` (type hierarchy, sorted sets, lookups).
//!
//! Java keeps `types`, `sets` and `relations` in `TreeSet`s (ordered by `compareTo`, and two
//! elements with `compareTo == 0` collapse to the first one inserted). Those are `Vec`s here,
//! sorted and de-duplicated the same way. `hierarchy` is a `HashMap` used for lookups only; it is
//! never iterated, so its order does not matter.

use crate::element::AlloyType;
use crate::relation::{AlloyElement, AlloyRelation, AlloySet};
use std::collections::{HashMap, HashSet};

/// Java `AlloyModel`. Immutable after construction.
// Java: AlloyModel
#[derive(Clone, Debug)]
pub struct AlloyModel {
    types: Vec<AlloyType>,
    sets: Vec<AlloySet>,
    relations: Vec<AlloyRelation>,
    nonempty: HashSet<AlloyElement>,
    /// Child type -> direct super type (`univ` is never a key).
    hierarchy: HashMap<AlloyType, AlloyType>,
}

/// Java `AlloyModel.isCycle`: true when following `map` from `x` takes too many steps
/// (the `-5` start offset is copied from Java).
// Java: AlloyModel.isCycle
pub fn is_cycle(map: &HashMap<AlloyType, AlloyType>, x: &AlloyType) -> bool {
    let mut cur = Some(x.clone());
    let mut i: i64 = -5;
    let n = map.len() as i64;
    while let Some(t) = cur {
        cur = map.get(&t).cloned();
        i += 1;
        if i >= n {
            return true;
        }
    }
    false
}

/// Java `TreeSet.addAll` semantics: sort by `compareTo`, keep the first of equal elements.
fn tree_set<T: Clone>(items: impl IntoIterator<Item = T>, cmp: impl Fn(&T, &T) -> i32) -> Vec<T> {
    let mut v: Vec<T> = items.into_iter().collect();
    v.sort_by(|a, b| cmp(a, b).cmp(&0)); // stable: equal items keep insertion order
    v.dedup_by(|later, kept| cmp(kept, later) == 0);
    v
}

impl AlloyModel {
    /// Java `AlloyModel(types, sets, rels, nonempty, map)`.
    // Java: AlloyModel(Collection, Collection, Collection, Set, Map)
    pub fn new(
        types: &[AlloyType],
        sets: &[AlloySet],
        rels: &[AlloyRelation],
        nonempty: HashSet<AlloyElement>,
        map: &HashMap<AlloyType, AlloyType>,
    ) -> Self {
        let all_types = tree_set(
            types
                .iter()
                .cloned()
                .chain(std::iter::once(AlloyType::univ())),
            |a, b| a.compare_to(b),
        );
        let has_type = |t: &AlloyType| all_types.iter().any(|x| x == t);
        let all_sets = tree_set(sets.iter().filter(|s| has_type(s.ty())).cloned(), |a, b| {
            a.compare_to(b)
        });
        let all_rels = tree_set(
            rels.iter()
                .filter(|r| r.types().iter().all(|t| has_type(t)))
                .cloned(),
            |a, b| a.compare_to(b),
        );

        // Java builds a LinkedHashMap in sorted-type order, then removes univ.
        let mut hierarchy = HashMap::new();
        let univ = AlloyType::univ();
        for t in &all_types {
            let sup = if is_cycle(map, t) {
                None
            } else {
                map.get(t).cloned()
            };
            let sup = match sup {
                Some(s) if has_type(&s) => s,
                _ => univ.clone(),
            };
            hierarchy.insert(t.clone(), sup);
        }
        hierarchy.remove(&univ);

        AlloyModel {
            types: all_types,
            sets: all_sets,
            relations: all_rels,
            nonempty,
            hierarchy,
        }
    }

    /// Java `AlloyModel(types, sets, rels, old)`: reuses `old`'s nonempty set and hierarchy.
    // Java: AlloyModel(Collection, Collection, Collection, AlloyModel)
    pub fn with_old(
        types: &[AlloyType],
        sets: &[AlloySet],
        rels: &[AlloyRelation],
        old: &AlloyModel,
    ) -> Self {
        Self::new(types, sets, rels, old.nonempty.clone(), &old.hierarchy)
    }

    /// Java `getSuperType`: `None` for `univ` (Java `null`), `univ` for unknown types.
    // Java: AlloyModel.getSuperType
    pub fn get_super_type(&self, ty: &AlloyType) -> Option<AlloyType> {
        if ty.name() == "univ" {
            return None;
        }
        Some(
            self.hierarchy
                .get(ty)
                .cloned()
                .unwrap_or_else(AlloyType::univ),
        )
    }

    /// Java `getTopmostSuperType`: `None` for `univ` or null input.
    // Java: AlloyModel.getTopmostSuperType
    pub fn get_topmost_super_type(&self, ty: &AlloyType) -> Option<AlloyType> {
        let univ = AlloyType::univ();
        if *ty == univ {
            return None;
        }
        let mut cur = ty.clone();
        loop {
            match self.get_super_type(&cur) {
                Some(top) if top != univ => cur = top,
                _ => break,
            }
        }
        Some(cur)
    }

    /// Java `getSubTypes`: every type that is a proper subtype of `ty`, in sorted order.
    // Java: AlloyModel.getSubTypes
    pub fn get_sub_types(&self, ty: &AlloyType) -> Vec<AlloyType> {
        self.types
            .iter()
            .filter(|s| self.is_subtype(s, ty))
            .cloned()
            .collect()
    }

    /// Java `getDirectSubTypes`.
    // Java: AlloyModel.getDirectSubTypes
    pub fn get_direct_sub_types(&self, ty: &AlloyType) -> Vec<AlloyType> {
        self.types
            .iter()
            .filter(|s| self.is_direct_subtype(s, ty))
            .cloned()
            .collect()
    }

    /// Java `isSubtype`: strict; `isSubtype(X, X)` is false.
    // Java: AlloyModel.isSubtype
    pub fn is_subtype(&self, sub: &AlloyType, sup: &AlloyType) -> bool {
        if !self.has_type(sub) || *sub == AlloyType::univ() {
            return false;
        }
        let mut cur = sub.clone();
        while let Some(next) = self.get_super_type(&cur) {
            if *sup == next {
                return true;
            }
            cur = next;
        }
        false
    }

    /// Java `isDirectSubtype`.
    // Java: AlloyModel.isDirectSubtype
    pub fn is_direct_subtype(&self, sub: &AlloyType, sup: &AlloyType) -> bool {
        if !self.has_type(sub) || *sub == AlloyType::univ() {
            return false;
        }
        if *sup == AlloyType::univ() && !self.hierarchy.contains_key(sub) {
            return true;
        }
        self.hierarchy.get(sub) == Some(sup)
    }

    /// Java `isEqualOrSubtype`: reflexive subtype test.
    // Java: AlloyModel.isEqualOrSubtype
    pub fn is_equal_or_subtype(&self, sub: &AlloyType, sup: &AlloyType) -> bool {
        let mut cur = Some(sub.clone());
        while let Some(t) = cur {
            if *sup == t {
                return true;
            }
            cur = self.get_super_type(&t);
        }
        false
    }

    /// Java `hasType(AlloyType)`.
    // Java: AlloyModel.hasType(AlloyType)
    pub fn has_type(&self, ty: &AlloyType) -> bool {
        self.types.iter().any(|t| t == ty)
    }

    /// Java `hasType(String)`: the type with this name, if any.
    // Java: AlloyModel.hasType(String)
    pub fn type_by_name(&self, name: &str) -> Option<&AlloyType> {
        self.types.iter().find(|t| t.name() == name)
    }

    /// Java `hasSet(name, type)`.
    // Java: AlloyModel.hasSet
    pub fn has_set(&self, name: &str, ty: &AlloyType) -> Option<&AlloySet> {
        self.sets.iter().find(|s| s.name() == name && s.ty() == ty)
    }

    /// Java `hasRelation(name, types)`: `List.equals` on the column types.
    // Java: AlloyModel.hasRelation
    pub fn has_relation(&self, name: &str, types: &[AlloyType]) -> Option<&AlloyRelation> {
        self.relations
            .iter()
            .find(|r| r.name() == name && r.types() == types)
    }

    // Java: AlloyModel.getTypes / getSets / getRelations / getNonEmpty
    pub fn types(&self) -> &[AlloyType] {
        &self.types
    }
    pub fn sets(&self) -> &[AlloySet] {
        &self.sets
    }
    pub fn relations(&self) -> &[AlloyRelation] {
        &self.relations
    }
    pub fn nonempty(&self) -> &HashSet<AlloyElement> {
        &self.nonempty
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ty(name: &str) -> AlloyType {
        AlloyType::new(name, false, false, false, false, false, false, false)
    }

    fn sample() -> AlloyModel {
        // univ > Animal > {Cat, Dog}; "Ghost" is a map entry for a type that is not in the list, so it is ignored.
        let types = [ty("Dog"), ty("Animal"), ty("Cat")];
        let mut map = HashMap::new();
        map.insert(ty("Dog"), ty("Animal"));
        map.insert(ty("Cat"), ty("Animal"));
        map.insert(ty("Animal"), AlloyType::univ());
        map.insert(ty("Ghost"), ty("Animal"));
        AlloyModel::new(&types, &[], &[], HashSet::new(), &map)
    }

    #[test]
    fn types_are_sorted_with_univ() {
        let m = sample();
        let names: Vec<&str> = m.types().iter().map(|t| t.name()).collect();
        assert_eq!(names, ["Animal", "Cat", "Dog", "univ"]);
    }

    #[test]
    fn super_and_topmost() {
        let m = sample();
        assert_eq!(m.get_super_type(&ty("Dog")).unwrap().name(), "Animal");
        assert_eq!(m.get_super_type(&ty("Animal")).unwrap().name(), "univ");
        assert!(m.get_super_type(&AlloyType::univ()).is_none());
        assert!(m.get_topmost_super_type(&ty("Dog")).unwrap() == ty("Animal"));
        assert!(m.get_topmost_super_type(&AlloyType::univ()).is_none());
    }

    #[test]
    fn subtypes() {
        let m = sample();
        let subs: Vec<String> = m
            .get_sub_types(&ty("Animal"))
            .iter()
            .map(|t| t.name().to_string())
            .collect();
        assert_eq!(subs, ["Cat", "Dog"]);
        assert!(!m.is_subtype(&ty("Animal"), &ty("Animal")));
        assert!(m.is_equal_or_subtype(&ty("Animal"), &ty("Animal")));
        assert!(m.is_direct_subtype(&ty("Animal"), &AlloyType::univ()));
        assert!(!m.is_direct_subtype(&ty("Dog"), &AlloyType::univ()));
        let direct: Vec<String> = m
            .get_direct_sub_types(&AlloyType::univ())
            .iter()
            .map(|t| t.name().to_string())
            .collect();
        assert_eq!(direct, ["Animal"]);
    }

    #[test]
    fn cycle_is_cut() {
        let mut map = HashMap::new();
        map.insert(ty("A"), ty("B"));
        map.insert(ty("B"), ty("A"));
        let m = AlloyModel::new(&[ty("A"), ty("B")], &[], &[], HashSet::new(), &map);
        assert_eq!(m.get_super_type(&ty("A")).unwrap().name(), "univ");
        assert_eq!(m.get_super_type(&ty("B")).unwrap().name(), "univ");
    }

    #[test]
    fn lookups() {
        let m = sample();
        assert_eq!(m.type_by_name("Cat").map(|t| t.name()), Some("Cat"));
        assert!(m.type_by_name("Nope").is_none());
        assert!(m.has_type(&ty("Dog")));
        assert!(m.has_set("x", &ty("Dog")).is_none());
    }
}
