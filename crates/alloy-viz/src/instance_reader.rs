//! Port of the end of `edu.mit.csail.sdg.alloy4viz.StaticInstanceReader`'s constructor: the
//! `if (isMeta) ... else ...` split, then `AlloyModel am = new AlloyModel(sig2type.values(), sets,
//! rels.keySet(), nonempty_elems, ts)` and `ans = new AlloyInstance(sol, filename, command, am,
//! atom2sets, rels, isMeta, tracelen, looplen)`. `StaticInstanceReader.parseInstance` is `read_instance`.
//!
//! The Java `A4Solution` is replaced by the `RawSolution` header plus the per-state `StateSolution`s.

use std::collections::{HashMap, HashSet};

use crate::atoms::AtomTable;
use crate::element::AlloyType;
use crate::instance::AlloyInstance;
use crate::meta_reader::read_meta;
use crate::model::AlloyModel;
use crate::raw::{RawSolution, SolutionError};
use crate::relation::{AlloyElement, AlloyRelation};
use crate::sets::SetTable;
use crate::solution::StateSolution;
use crate::static_reader::read_non_meta;
use crate::types::TypeTable;

/// Java `StaticInstanceReader.parseInstance(file, state)` after the XML is read.
// Java: StaticInstanceReader.parseInstance / constructor tail
pub fn read_instance(
    raw: &RawSolution,
    states: &[StateSolution],
    state: usize,
    is_meta: bool,
) -> Result<AlloyInstance, SolutionError> {
    let header = &raw.header;
    // Java: `if (isMeta) {...} else {...}` -- both branches fill sig2type, atom2sets, sets, rels.
    let (types, atoms, sets): (TypeTable, AtomTable, SetTable) = if is_meta {
        let p = read_meta(states, state)?;
        (p.types, p.atoms, p.sets)
    } else {
        let p = read_non_meta(states, header, state)?;
        (p.types, p.atoms, p.sets)
    };

    // Java: nonempty_elems (sigs from `atoms()`, sets and relations from `setOrRel`).
    let mut nonempty: HashSet<AlloyElement> = HashSet::new();
    for ty in &atoms.nonempty_types {
        nonempty.insert(AlloyElement::Type(ty.clone()));
    }
    for elem in &sets.nonempty {
        nonempty.insert(elem.clone());
    }

    // Java: `ts` is a LinkedHashMap; `AlloyModel` only looks entries up.
    let ts: HashMap<AlloyType, AlloyType> = types.ts().iter().cloned().collect();
    let all_types: Vec<AlloyType> = types.all_types().to_vec();
    let rel_keys: Vec<AlloyRelation> = sets.rels.iter().map(|(r, _)| r.clone()).collect();
    let model = AlloyModel::new(&all_types, &sets.sets, &rel_keys, nonempty, &ts);

    Ok(AlloyInstance::new(
        &header.filename,
        &header.command,
        model,
        atoms.atom_sets().to_vec(),
        sets.rels.clone(),
        is_meta,
        header.tracelength,
        header.looplength,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw::read_solution;
    use crate::solution::build_states;
    use crate::xml::XmlNode;

    const SAMPLE: &str = r#"<alloy builddate="x"><instance bitwidth="4" maxseq="3" mintrace="-1" maxtrace="-1" command="Run show for 3" filename="f.als" tracelength="1" looplength="1">
<sig label="seq/Int" ID="0" parentID="1" builtin="yes"></sig>
<sig label="Int" ID="1" parentID="2" builtin="yes"></sig>
<sig label="String" ID="3" parentID="2" builtin="yes"></sig>
<sig label="this/Alias" ID="4" parentID="5"><atom label="Alias$0"/></sig>
<sig label="this/Name" ID="5" parentID="2" abstract="yes"></sig>
<field label="address" ID="7" parentID="5"><tuple> <atom label="Alias$0"/> <atom label="Addr$1"/> </tuple>
<types> <type ID="5"/> <type ID="8"/> </types></field>
<sig label="this/Addr" ID="8" parentID="2"><atom label="Addr$1"/></sig>
<sig label="univ" ID="2" builtin="yes"></sig>
</instance></alloy>"#;

    fn instance(xml: &str) -> AlloyInstance {
        let raw = read_solution(&XmlNode::parse(xml).expect("xml")).expect("raw");
        let states = build_states(&raw).expect("states");
        read_instance(&raw, &states, 0, false).expect("instance")
    }

    #[test]
    fn header_fields_and_types_reach_the_instance() {
        let inst = instance(SAMPLE);
        assert_eq!(inst.commandname, "Run show for 3");
        assert_eq!(inst.tracelen, 1);
        assert_eq!(inst.looplen, 1);
        assert!(!inst.is_metamodel);
        let addr = inst.model.type_by_name("Addr").expect("Addr type").clone();
        assert_eq!(inst.type2atoms(&addr).len(), 1);
        assert!(inst.model.has_type(&addr));
    }

    #[test]
    fn nonempty_contains_types_with_atoms_and_nonempty_relations() {
        let inst = instance(SAMPLE);
        let addr = inst.model.type_by_name("Addr").expect("Addr type").clone();
        assert!(inst.model.nonempty().contains(&AlloyElement::Type(addr)));
        let alias = inst.model.type_by_name("Alias").expect("Alias type").clone();
        assert!(inst.model.nonempty().contains(&AlloyElement::Type(alias)));
        // `address` is a field from Alias to Addr with one tuple.
        assert!(inst.model.nonempty().iter().any(|e| e.name() == "address"));
    }
}
