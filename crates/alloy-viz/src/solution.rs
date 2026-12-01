//! Port of the object side of `edu.mit.csail.sdg.translator.A4SolutionReader` (`parseSig`'s atom
//! propagation to primitive ancestors, `parseField`/`parseSkolem` column lists and tuple sets) on top
//! of the validated XML reader in `raw.rs`. Java `Sig`/`Field` objects become indices into the state's
//! vectors; no `Expr` evaluator is involved (see `TASKS_GUI.md` G1.3b).

use std::collections::{BTreeSet, HashMap};

use crate::raw::{RawRelation, RawSig, RawSolution, RawState, SolutionError};

/// One `<sig>` of a state. `atoms` is the tuple set Java's `expr2ts` gives the sig: its own atoms plus the
/// atoms of every primitive descendant. Builtin sigs get no atoms (Java returns before filling `expr2ts`).
#[derive(Debug, Clone)]
pub struct SolSig {
    pub raw: RawSig,
    /// Index of the primitive parent sig (`parentID`); `None` for univ, builtins and subset sigs.
    pub parent: Option<usize>,
    /// Indices of the `<type>` parents of a subset sig (empty for primitive sigs).
    pub subset_parents: Vec<usize>,
    /// Closure atoms, sorted (Java `TupleSet` of arity 1).
    pub atoms: BTreeSet<String>,
}

/// One `<field>` or `<skolem>` of a state.
#[derive(Debug, Clone)]
pub struct SolRel {
    pub raw: RawRelation,
    /// Owner sig index (fields only).
    pub parent: Option<usize>,
    /// Column sig indices, one list per `<types>` alternative (Java folds them with `Expr.plus`).
    pub columns: Vec<Vec<usize>>,
    /// Tuple set (sorted, duplicates removed), as atom labels.
    pub tuples: BTreeSet<Vec<String>>,
}

/// The per-state solution Java builds with `new A4Solution(...)` and `sol.addRel`, minus the Kodkod side.
#[derive(Debug, Clone, Default)]
pub struct StateSolution {
    pub sigs: Vec<SolSig>,
    pub fields: Vec<SolRel>,
    pub skolems: Vec<SolRel>,
    /// Java `A4Solution.strings`: the atoms of the builtin `String` sig (solution-wide, same in every state).
    pub strings: BTreeSet<String>,
}

/// Builds one `StateSolution` per `<instance>` of a validated `RawSolution`.
// Java: A4SolutionReader calls sol.solve(...) per <instance>, which renames the atoms (rename.rs) before the objects are read.
pub fn build_states(raw: &RawSolution) -> Result<Vec<StateSolution>, SolutionError> {
    let renamed = crate::rename::apply_renames(raw);
    renamed
        .states
        .iter()
        .map(|s| {
            let mut st = build_state(s)?;
            st.strings = renamed.strings.clone();
            Ok(st)
        })
        .collect()
}

fn io_err(msg: String) -> SolutionError {
    SolutionError {
        kind: "IOException",
        msg,
    }
}

// Java: A4SolutionReader.parseSig (object side). Walks parents first, as Java does, so cycles are reported.
fn build_state(state: &RawState) -> Result<StateSolution, SolutionError> {
    let index: HashMap<&str, usize> = state
        .sigs
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id.as_str(), i))
        .collect();
    let lookup = |id: &str| -> Result<usize, SolutionError> {
        index
            .get(id)
            .copied()
            .ok_or_else(|| io_err(format!("Unknown SigID {id} encountered.")))
    };

    let n = state.sigs.len();
    let mut parents: Vec<Option<usize>> = Vec::with_capacity(n);
    let mut subset_parents: Vec<Vec<usize>> = Vec::with_capacity(n);
    for raw in &state.sigs {
        let subs = raw
            .parents
            .iter()
            .map(|p| lookup(p))
            .collect::<Result<Vec<_>, _>>()?;
        let parent = if raw.builtin || !raw.parents.is_empty() || raw.parent_id.is_empty() {
            None
        } else {
            let p = lookup(&raw.parent_id)?;
            // Java: "Parent of sig X (id=Y) must not be a subset sig."
            if !state.sigs[p].parents.is_empty() {
                return Err(io_err(format!(
                    "Parent of sig {} (id={}) must not be a subset sig.",
                    raw.label, raw.id
                )));
            }
            Some(p)
        };
        parents.push(parent);
        subset_parents.push(subs);
    }

    // Java: parseSig adds each primitive sig's own atoms to every primitive ancestor (stops at builtins).
    let own: Vec<BTreeSet<String>> = state
        .sigs
        .iter()
        .map(|s| {
            if s.builtin {
                BTreeSet::new()
            } else {
                s.atoms.iter().cloned().collect()
            }
        })
        .collect();
    let mut closure = own.clone();
    for i in 0..n {
        if own[i].is_empty() {
            continue;
        }
        let mut cur = parents[i];
        let mut steps = 0usize;
        while let Some(p) = cur {
            if state.sigs[p].builtin {
                break;
            }
            steps += 1;
            if steps > n {
                return Err(io_err(format!(
                    "Sig {} (id={}) is in a cyclic inheritance relationship.",
                    state.sigs[i].label, state.sigs[i].id
                )));
            }
            closure[p].extend(own[i].iter().cloned());
            cur = parents[p];
        }
    }

    let sigs = state
        .sigs
        .iter()
        .enumerate()
        .map(|(i, raw)| SolSig {
            raw: raw.clone(),
            parent: parents[i],
            subset_parents: std::mem::take(&mut subset_parents[i]),
            atoms: std::mem::take(&mut closure[i]),
        })
        .collect();

    let fields = state
        .fields
        .iter()
        .map(|r| rel(r, &lookup))
        .collect::<Result<Vec<_>, _>>()?;
    let skolems = state
        .skolems
        .iter()
        .map(|r| rel(r, &lookup))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(StateSolution {
        sigs,
        fields,
        skolems,
        strings: BTreeSet::new(),
    })
}

// Java: parseField / parseSkolem (object side: column sigs and tuple set).
fn rel(
    raw: &RawRelation,
    lookup: &dyn Fn(&str) -> Result<usize, SolutionError>,
) -> Result<SolRel, SolutionError> {
    let columns = raw
        .types
        .iter()
        .map(|alt| {
            alt.iter()
                .map(|id| lookup(id))
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>()?;
    let parent = match &raw.parent_id {
        Some(p) => Some(lookup(p)?),
        None => None,
    };
    let tuples = raw.tuples.iter().cloned().collect();
    Ok(SolRel {
        raw: raw.clone(),
        parent,
        columns,
        tuples,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw::read_solution;
    use crate::xml::XmlNode;

    const SAMPLE: &str = r#"<alloy builddate="x"><instance bitwidth="4" maxseq="3" mintrace="-1" maxtrace="-1" command="c" filename="f.als" tracelength="1" looplength="1">
<sig label="univ" ID="2" builtin="yes"></sig>
<sig label="this/A" ID="4" parentID="2" abstract="yes"></sig>
<sig label="this/B" ID="5" parentID="4"><atom label="B$0"/></sig>
<sig label="this/S" ID="6"><type ID="4"/><atom label="S$1"/></sig>
<sig label="this/C" ID="7" parentID="5"><atom label="C$0"/></sig>
<field label="f" ID="8" parentID="4"><tuple> <atom label="B$0"/> <atom label="C$0"/> </tuple> <tuple> <atom label="B$0"/> <atom label="C$0"/> </tuple>
<types> <type ID="5"/> <type ID="7"/> </types></field>
</instance></alloy>"#;

    fn states(s: &str) -> Vec<StateSolution> {
        let root = XmlNode::parse(s).expect("xml");
        let raw = read_solution(&root).expect("read");
        build_states(&raw).expect("build")
    }

    fn idx(st: &StateSolution, label: &str) -> usize {
        st.sigs
            .iter()
            .position(|s| s.raw.label == label)
            .expect("sig")
    }

    #[test]
    fn atoms_propagate_to_primitive_ancestors_only() {
        let st = &states(SAMPLE)[0];
        let set = |v: &[&str]| {
            v.iter()
                .map(|s| s.to_string())
                .collect::<BTreeSet<String>>()
        };
        assert_eq!(st.sigs[idx(st, "this/A")].atoms, set(&["B$0", "C$0"]));
        assert_eq!(st.sigs[idx(st, "this/B")].atoms, set(&["B$0", "C$0"]));
        assert_eq!(st.sigs[idx(st, "this/C")].atoms, set(&["C$0"]));
        // subset sig: own atoms only, no propagation to its `<type>` parent
        assert_eq!(st.sigs[idx(st, "this/S")].atoms, set(&["S$1"]));
        assert!(st.sigs[idx(st, "univ")].atoms.is_empty());
    }

    #[test]
    fn parents_and_subset_parents_are_indices() {
        let st = &states(SAMPLE)[0];
        let a = idx(st, "this/A");
        let b = idx(st, "this/B");
        assert_eq!(st.sigs[b].parent, Some(a));
        assert_eq!(
            st.sigs[a].parent,
            Some(idx(st, "univ")),
            "top-level sigs point at univ"
        );
        assert_eq!(st.sigs[idx(st, "this/S")].subset_parents, vec![a]);
    }

    #[test]
    fn field_columns_and_tuples_are_sorted_sets() {
        let st = &states(SAMPLE)[0];
        let f = &st.fields[0];
        assert_eq!(f.parent, Some(idx(st, "this/A")));
        assert_eq!(f.columns, vec![vec![idx(st, "this/B"), idx(st, "this/C")]]);
        assert_eq!(
            f.tuples.len(),
            1,
            "duplicate tuples collapse like a TupleSet"
        );
    }
}
