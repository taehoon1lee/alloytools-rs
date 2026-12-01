//! Port of `edu.mit.csail.sdg.alloy4viz.AlloyTuple`: a tuple of two or more atoms.

use crate::element::AlloyAtom;
use std::cmp::Ordering;
use std::fmt;

/// Port of `AlloyTuple`. Atoms are compared with `AlloyAtom.compareTo`, the tuple by arity first.
// Java: AlloyTuple
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AlloyTuple {
    atoms: Vec<AlloyAtom>,
}

impl AlloyTuple {
    // Java: AlloyTuple(List<AlloyAtom>) / AlloyTuple(AlloyAtom...): "must have 2 or more atoms" otherwise
    pub fn new(atoms: Vec<AlloyAtom>) -> Result<Self, String> {
        if atoms.len() < 2 {
            return Err("An AlloyTuple object must have 2 or more atoms.".to_string());
        }
        Ok(AlloyTuple { atoms })
    }

    // Java: AlloyTuple.getArity()
    pub fn arity(&self) -> usize {
        self.atoms.len()
    }

    // Java: AlloyTuple.getAtoms()
    pub fn atoms(&self) -> &[AlloyAtom] {
        &self.atoms
    }

    // Java: AlloyTuple.getStart()
    pub fn start(&self) -> &AlloyAtom {
        &self.atoms[0]
    }

    // Java: AlloyTuple.getEnd()
    pub fn end(&self) -> &AlloyAtom {
        &self.atoms[self.atoms.len() - 1]
    }

    // Java: AlloyTuple.project(Collection<Integer> columns): the atoms of the columns NOT listed
    pub fn project(&self, columns: &[usize]) -> Vec<AlloyAtom> {
        self.atoms
            .iter()
            .enumerate()
            .filter(|(i, _)| !columns.contains(i))
            .map(|(_, a)| a.clone())
            .collect()
    }

    // Java: AlloyTuple.reverse()
    pub fn reverse(&self) -> AlloyTuple {
        let mut atoms = self.atoms.clone();
        atoms.reverse();
        AlloyTuple { atoms }
    }

    // Java: AlloyTuple.compareTo(AlloyTuple): arity first, then atom by atom
    pub fn compare_to(&self, that: &AlloyTuple) -> i32 {
        if self.atoms.len() < that.atoms.len() {
            return -1;
        }
        if self.atoms.len() > that.atoms.len() {
            return 1;
        }
        for (a, b) in self.atoms.iter().zip(that.atoms.iter()) {
            let r = a.compare_to(Some(b));
            if r != 0 {
                return r;
            }
        }
        0
    }
}

impl fmt::Display for AlloyTuple {
    // Java: AlloyTuple.toString(): "<a, b, c>" with each atom's toString()
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<")?;
        for (i, a) in self.atoms.iter().enumerate() {
            if i != 0 {
                write!(f, ", ")?;
            }
            write!(f, "{}", a.viz_name_no_theme(true))?;
        }
        write!(f, ">")
    }
}

impl PartialOrd for AlloyTuple {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for AlloyTuple {
    fn cmp(&self, other: &Self) -> Ordering {
        self.compare_to(other).cmp(&0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::AlloyType;

    fn house() -> AlloyType {
        AlloyType::new("House", false, false, false, false, false, false, false)
    }

    #[test]
    fn rejects_fewer_than_two_atoms() {
        assert!(AlloyTuple::new(vec![AlloyAtom::new(house(), 0)]).is_err());
        assert!(AlloyTuple::new(vec![]).is_err());
    }

    #[test]
    fn display_and_ends() {
        let t = AlloyTuple::new(vec![
            AlloyAtom::new(house(), 0),
            AlloyAtom::new(AlloyType::int(), 3),
        ])
        .unwrap();
        assert_eq!(t.to_string(), "<House0, 3>");
        assert_eq!(t.start().index(), 0);
        assert_eq!(t.end().index(), 3);
        assert_eq!(t.reverse().to_string(), "<3, House0>");
        assert_eq!(t.project(&[0]).len(), 1);
    }

    #[test]
    fn compares_arity_then_atoms() {
        let a =
            AlloyTuple::new(vec![AlloyAtom::new(house(), 1), AlloyAtom::new(house(), 2)]).unwrap();
        let b =
            AlloyTuple::new(vec![AlloyAtom::new(house(), 1), AlloyAtom::new(house(), 3)]).unwrap();
        let c = AlloyTuple::new(vec![
            AlloyAtom::new(house(), 0),
            AlloyAtom::new(house(), 0),
            AlloyAtom::new(house(), 0),
        ])
        .unwrap();
        assert_eq!(a.compare_to(&b), -1);
        assert_eq!(a.compare_to(&c), -1);
        assert_eq!(c.compare_to(&a), 1);
        assert_eq!(a.compare_to(&a.clone()), 0);
    }
}
