//! Port of `edu.mit.csail.sdg.alloy4viz.{AlloyType,AlloyAtom}` (the name/flag parts; the theme-dependent
//! `getVizName(VizState, ...)` branch comes with `VizState` in G1.6).

use crate::util::{java_compare_to, slash_comparator};
use std::cmp::Ordering;

/// Port of `AlloyType` (an `AlloyNodeElement`): immutable name plus the sig meta flags.
/// Equality and hashing are by name, as in Java.
// Java: AlloyType
#[derive(Clone, Debug)]
pub struct AlloyType {
    name: String,
    pub is_one: bool,
    pub is_abstract: bool,
    pub is_builtin: bool,
    pub is_private: bool,
    pub is_meta: bool,
    pub is_enum: bool,
    pub is_var: bool,
}

impl AlloyType {
    // Java: AlloyType(String, boolean x7)
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: &str,
        is_one: bool,
        is_abstract: bool,
        is_builtin: bool,
        is_private: bool,
        is_meta: bool,
        is_enum: bool,
        is_var: bool,
    ) -> Self {
        AlloyType {
            name: name.to_string(),
            is_one,
            is_abstract,
            is_builtin,
            is_private,
            is_meta,
            is_enum,
            is_var,
        }
    }

    // Java: AlloyType.UNIV / INT / SEQINT / STRING / SET (static constants)
    pub fn univ() -> Self {
        Self::new("univ", false, false, true, false, false, false, false)
    }
    pub fn int() -> Self {
        Self::new("Int", false, false, true, false, false, false, false)
    }
    pub fn seq_int() -> Self {
        Self::new("seq/Int", false, false, true, false, false, false, false)
    }
    pub fn string() -> Self {
        Self::new("String", false, false, true, false, false, false, false)
    }
    pub fn set() -> Self {
        Self::new("set", false, false, false, false, false, false, false)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    // Java: AlloyType.compareTo(AlloyType) -> Util.slashComparator on the names
    pub fn compare_to(&self, other: &AlloyType) -> i32 {
        slash_comparator(Some(&self.name), Some(&other.name))
    }
}

impl PartialEq for AlloyType {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}
impl Eq for AlloyType {}
impl std::hash::Hash for AlloyType {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.name.hash(state)
    }
}
impl PartialOrd for AlloyType {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for AlloyType {
    fn cmp(&self, other: &Self) -> Ordering {
        self.compare_to(other).cmp(&0)
    }
}

/// Port of `AlloyAtom`: a type, an index (Java `int`), and the original name.
/// `index == i32::MAX` marks a singleton/meta atom (no number shown), as in Java.
// Java: AlloyAtom
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AlloyAtom {
    original_name: String,
    ty: AlloyType,
    index: i32,
}

impl AlloyAtom {
    // Java: AlloyAtom(AlloyType, int): originalName = type.getName() + "." + index
    pub fn new(ty: AlloyType, index: i32) -> Self {
        let original_name = format!("{}.{}", ty.name(), index);
        AlloyAtom {
            original_name,
            ty,
            index,
        }
    }

    // Java: AlloyAtom(AlloyType, int, String)
    pub fn with_original_name(ty: AlloyType, index: i32, original_name: &str) -> Self {
        AlloyAtom {
            original_name: original_name.to_string(),
            ty,
            index,
        }
    }

    pub fn index(&self) -> i32 {
        self.index
    }

    pub fn original_name(&self) -> &str {
        &self.original_name
    }

    pub fn ty(&self) -> &AlloyType {
        &self.ty
    }

    // Java: AlloyAtom.getVizName(null, numberAtoms): the "no theme" branch.
    pub fn viz_name_no_theme(&self, number_atoms: bool) -> String {
        if self.ty.name() == "Int" || self.ty.name() == "seq/Int" {
            return self.index.to_string(); // Java: special override to display integers better
        }
        if self.index == i32::MAX || !number_atoms {
            self.ty.name().to_string()
        } else {
            format!("{}{}", self.ty.name(), self.index)
        }
    }

    // Java: AlloyAtom.compareTo(AlloyAtom). `None` is Java `null` (returns 1).
    pub fn compare_to(&self, other: Option<&AlloyAtom>) -> i32 {
        let other = match other {
            None => return 1,
            Some(o) => o,
        };
        // Java: seq/Int is treated as Int so that Int and seq/Int atoms interleave by index.
        // AlloyType equality and order depend on the name only, so compare the names (this runs inside
        // every sorted lookup: no allocation here).
        let at = if self.ty.name() == "seq/Int" { "Int" } else { self.ty.name() };
        let bt = if other.ty.name() == "seq/Int" { "Int" } else { other.ty.name() };
        if at == "Int" && bt == "Int" {
            return match self.index.cmp(&other.index) {
                Ordering::Less => -1,
                Ordering::Greater => 1,
                Ordering::Equal => 0,
            };
        }
        // Java: AlloyType.compareTo -> Util.slashComparator on the names
        let result = crate::util::slash_comparator(Some(at), Some(bt));
        if result != 0 {
            return result;
        }
        if self.index != other.index {
            return if self.index < other.index { -1 } else { 1 };
        }
        java_compare_to(&self.original_name, &other.original_name)
    }
}

impl PartialOrd for AlloyAtom {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for AlloyAtom {
    fn cmp(&self, other: &Self) -> Ordering {
        self.compare_to(Some(other)).cmp(&0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atom_names_without_theme() {
        let s = AlloyType::new("House", false, false, false, false, false, false, false);
        assert_eq!(
            AlloyAtom::new(s.clone(), 2).viz_name_no_theme(true),
            "House2"
        );
        assert_eq!(
            AlloyAtom::new(s.clone(), 2).viz_name_no_theme(false),
            "House"
        );
        assert_eq!(
            AlloyAtom::new(s.clone(), i32::MAX).viz_name_no_theme(true),
            "House"
        );
        assert_eq!(
            AlloyAtom::new(AlloyType::int(), 7).viz_name_no_theme(true),
            "7"
        );
        assert_eq!(AlloyAtom::new(s, 0).original_name(), "House.0");
    }

    #[test]
    fn atoms_sort_ints_across_seq_int_and_by_type_then_index() {
        let house = AlloyType::new("House", false, false, false, false, false, false, false);
        let mut atoms = vec![
            AlloyAtom::new(house.clone(), 0),
            AlloyAtom::new(AlloyType::int(), 5),
            AlloyAtom::new(AlloyType::seq_int(), 0),
            AlloyAtom::new(AlloyType::int(), -1),
            AlloyAtom::new(house, 1),
        ];
        atoms.sort();
        let names: Vec<String> = atoms.iter().map(|a| a.viz_name_no_theme(true)).collect();
        // Int and seq/Int atoms interleave by index; otherwise the type name decides first
        // ("House" < "Int" under slashComparator), so the House atoms come before the Int ones
        assert_eq!(names, vec!["House0", "House1", "-1", "0", "5"]);
    }

    #[test]
    fn type_equality_is_by_name() {
        let a = AlloyType::new("X", true, false, false, false, false, false, false);
        let b = AlloyType::new("X", false, true, false, false, false, false, true);
        assert_eq!(a, b);
        assert_eq!(a.compare_to(&b), 0);
    }
}
