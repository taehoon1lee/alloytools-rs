//! Port of `edu.mit.csail.sdg.alloy4viz.{AlloyElement,AlloyNodeElement,AlloySet,AlloyRelation}`.
//! The Java base classes become the `AlloyElement` enum (a set or a relation); `AlloyNodeElement` is
//! the set side of it. Names are sorted with `Util.slashComparator`, as in Java.

use crate::element::AlloyType;
use crate::util::slash_comparator;
use std::cmp::Ordering;

fn ord(i: i32) -> Ordering {
    i.cmp(&0)
}

/// Port of `AlloySet` (an `AlloyNodeElement`): a named set with its parent type and sig flags.
/// Equality and hashing use only name and type; the flags are display metadata, as in Java.
// Java: AlloySet
#[derive(Clone, Debug)]
pub struct AlloySet {
    name: String,
    ty: AlloyType,
    pub is_private: bool,
    pub is_meta: bool,
    pub is_var: bool,
    pub is_skolem: bool,
}

impl AlloySet {
    // Java: AlloySet(String, boolean x4, AlloyType)
    pub fn new(
        name: &str,
        is_private: bool,
        is_meta: bool,
        is_var: bool,
        is_skolem: bool,
        ty: AlloyType,
    ) -> Self {
        AlloySet {
            name: name.to_string(),
            ty,
            is_private,
            is_meta,
            is_var,
            is_skolem,
        }
    }

    // Java: AlloySet.ABSTRACT / ONE / LONE / SOME / VAR / ENUM / ENUMMEM (static constants, parent UNIV)
    pub fn meta(name: &str) -> Self {
        Self::new(name, false, false, false, false, AlloyType::univ())
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    // Java: AlloySet.getType()
    pub fn ty(&self) -> &AlloyType {
        &self.ty
    }

    // Java: AlloySet.compareTo(AlloySet): slashComparator on the names, then the parent types
    pub fn compare_to(&self, other: &AlloySet) -> i32 {
        let n = slash_comparator(Some(&self.name), Some(&other.name));
        if n != 0 {
            n
        } else {
            self.ty.compare_to(&other.ty)
        }
    }

    // Java: AlloySet.toString() = name + " :  " + type name
    pub fn to_string_java(&self) -> String {
        format!("{} :  {}", self.name, self.ty.name())
    }
}

impl PartialEq for AlloySet {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.ty == other.ty
    }
}
impl Eq for AlloySet {}
impl std::hash::Hash for AlloySet {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.name.hash(state);
        self.ty.hash(state);
    }
}

/// Port of `AlloyRelation` (an `AlloyElement`): a named relation with its column types (arity >= 2).
// Java: AlloyRelation
#[derive(Clone, Debug)]
pub struct AlloyRelation {
    name: String,
    types: Vec<AlloyType>,
    pub is_private: bool,
    pub is_meta: bool,
    pub is_var: bool,
    pub is_skolem: bool,
}

impl AlloyRelation {
    // Java: AlloyRelation(String, boolean x4, List<AlloyType>); "must have 2 or more types" otherwise
    pub fn new(
        name: &str,
        is_private: bool,
        is_meta: bool,
        is_var: bool,
        is_skolem: bool,
        types: Vec<AlloyType>,
    ) -> Result<Self, String> {
        if types.len() < 2 {
            return Err("An AlloyRelation object must have 2 or more types.".to_string());
        }
        Ok(AlloyRelation {
            name: name.to_string(),
            types,
            is_private,
            is_meta,
            is_var,
            is_skolem,
        })
    }

    // Java: AlloyRelation.EXTENDS / MEMBER / IN / EQ (static constants)
    pub fn extends() -> Self {
        Self::builtin("extends", AlloyType::univ(), AlloyType::univ())
    }
    pub fn member() -> Self {
        Self::builtin("member", AlloyType::univ(), AlloyType::univ())
    }
    pub fn in_rel() -> Self {
        Self::builtin("in", AlloyType::set(), AlloyType::univ())
    }
    pub fn eq_rel() -> Self {
        Self::builtin("=", AlloyType::set(), AlloyType::univ())
    }
    fn builtin(name: &str, a: AlloyType, b: AlloyType) -> Self {
        AlloyRelation {
            name: name.to_string(),
            types: vec![a, b],
            is_private: false,
            is_meta: false,
            is_var: false,
            is_skolem: false,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    // Java: AlloyRelation.getTypes()
    pub fn types(&self) -> &[AlloyType] {
        &self.types
    }

    // Java: AlloyRelation.getArity()
    pub fn arity(&self) -> usize {
        self.types.len()
    }

    // Java: AlloyRelation.project(Collection<Integer> columns): the types of the columns NOT listed
    pub fn project(&self, columns: &[usize]) -> Vec<AlloyType> {
        self.types
            .iter()
            .enumerate()
            .filter(|(i, _)| !columns.contains(i))
            .map(|(_, t)| t.clone())
            .collect()
    }

    // Java: AlloyRelation.compareTo(AlloyRelation): name, then arity, then each column type
    pub fn compare_to(&self, other: &AlloyRelation) -> i32 {
        let n = slash_comparator(Some(&self.name), Some(&other.name));
        if n != 0 {
            return n;
        }
        if self.types.len() != other.types.len() {
            return if self.types.len() < other.types.len() {
                -1
            } else {
                1
            };
        }
        for (a, b) in self.types.iter().zip(other.types.iter()) {
            let n = a.compare_to(b);
            if n != 0 {
                return n;
            }
        }
        0
    }

    // Java: AlloyRelation.toString(): "name :  T1 -> T2 -> ..."
    pub fn to_string_java(&self) -> String {
        let mut s = String::new();
        for (i, t) in self.types.iter().enumerate() {
            if i == 0 {
                s.push_str(&self.name);
                s.push_str(" :  ");
            } else {
                s.push_str(" -> ");
            }
            s.push_str(t.name());
        }
        s
    }
}

impl PartialEq for AlloyRelation {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.types == other.types
    }
}
impl Eq for AlloyRelation {}
// Java: AlloyRelation implements Comparable (compareTo: name, arity, column types); TreeMap keys use it
impl PartialOrd for AlloyRelation {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for AlloyRelation {
    fn cmp(&self, other: &Self) -> Ordering {
        ord(self.compare_to(other))
    }
}
impl std::hash::Hash for AlloyRelation {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.name.hash(state);
        self.types.hash(state);
    }
}

/// Java `AlloyElement`: the common base of `AlloySet` (node element) and `AlloyRelation`.
/// Sets sort before relations (`AlloySet.compareTo(AlloyElement)` returns -1 for a relation).
// Java: AlloyElement / AlloyNodeElement
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AlloyElement {
    Set(AlloySet),
    Relation(AlloyRelation),
    /// Java `AlloyType` is an `AlloyElement` too: `nonempty_elems.add(sig(s))` puts sigs in the set.
    Type(AlloyType),
}

impl AlloyElement {
    // Java: AlloyElement.getName()
    pub fn name(&self) -> &str {
        match self {
            AlloyElement::Set(s) => s.name(),
            AlloyElement::Relation(r) => r.name(),
            AlloyElement::Type(t) => t.name(),
        }
    }

    // Java: AlloySet.compareTo(AlloyElement) / AlloyRelation.compareTo(AlloyElement)
    pub fn compare_to(&self, other: &AlloyElement) -> Ordering {
        match (self, other) {
            (AlloyElement::Set(a), AlloyElement::Set(b)) => ord(a.compare_to(b)),
            (AlloyElement::Set(_), AlloyElement::Relation(_)) => Ordering::Less,
            (AlloyElement::Relation(_), AlloyElement::Set(_)) => Ordering::Greater,
            (AlloyElement::Relation(a), AlloyElement::Relation(b)) => ord(a.compare_to(b)),
            // Unverified against Java (no caller sorts mixed kinds yet): types sort first.
            (AlloyElement::Type(a), AlloyElement::Type(b)) => ord(a.compare_to(b)),
            (AlloyElement::Type(_), _) => Ordering::Less,
            (_, AlloyElement::Type(_)) => Ordering::Greater,
        }
    }
}

impl PartialOrd for AlloyElement {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.compare_to(other))
    }
}
impl Ord for AlloyElement {
    fn cmp(&self, other: &Self) -> Ordering {
        self.compare_to(other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn house() -> AlloyType {
        AlloyType::new("House", false, false, false, false, false, false, false)
    }

    #[test]
    fn set_identity_is_name_and_type_only() {
        let a = AlloySet::new("owner", false, false, true, false, house());
        let b = AlloySet::new("owner", true, true, false, true, house());
        assert_eq!(a, b);
        assert_eq!(a.compare_to(&b), 0);
        assert_eq!(a.to_string_java(), "owner :  House");
        let c = AlloySet::new("owner", false, false, false, false, AlloyType::univ());
        assert_ne!(a, c);
        assert_eq!(AlloySet::meta("one").ty().name(), "univ");
    }

    #[test]
    fn relation_compares_name_then_arity_then_types() {
        let r2 = AlloyRelation::new(
            "r",
            false,
            false,
            false,
            false,
            vec![house(), AlloyType::int()],
        )
        .unwrap();
        let r3 = AlloyRelation::new(
            "r",
            false,
            false,
            false,
            false,
            vec![house(), house(), house()],
        )
        .unwrap();
        assert_eq!(r2.compare_to(&r3), -1);
        assert_eq!(r3.compare_to(&r2), 1);
        let r2b =
            AlloyRelation::new("r", false, false, false, false, vec![house(), house()]).unwrap();
        assert_eq!(r2.compare_to(&r2b), AlloyType::int().compare_to(&house()));
        assert_eq!(r2.to_string_java(), "r :  House -> Int");
        assert!(AlloyRelation::new("bad", false, false, false, false, vec![house()]).is_err());
    }

    #[test]
    fn relation_project_drops_listed_columns() {
        let r = AlloyRelation::new(
            "r",
            false,
            false,
            false,
            false,
            vec![house(), AlloyType::int(), AlloyType::univ()],
        )
        .unwrap();
        let p: Vec<String> = r
            .project(&[1])
            .iter()
            .map(|t| t.name().to_string())
            .collect();
        assert_eq!(p, vec!["House", "univ"]);
        assert_eq!(r.project(&[]).len(), 3);
    }

    #[test]
    fn sets_sort_before_relations() {
        let s = AlloyElement::Set(AlloySet::meta("zzz"));
        let r = AlloyElement::Relation(AlloyRelation::extends());
        assert_eq!(s.compare_to(&r), Ordering::Less);
        assert_eq!(r.compare_to(&s), Ordering::Greater);
        assert_eq!(r.name(), "extends");
        let mut v = vec![r.clone(), s.clone()];
        v.sort();
        assert_eq!(v, vec![s, r]);
    }
}
