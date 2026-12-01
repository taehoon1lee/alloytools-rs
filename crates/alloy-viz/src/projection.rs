//! Port of `edu.mit.csail.sdg.alloy4viz.{AlloyProjection,StaticProjector}` and the projection
//! part of `VizState` (`canProject`, `project`, `getProjectedTypes`) plus `VizGraphPanel.remakeAll`'s
//! choice of atom (first atom of the sorted atom list).
//!
//! The projected model and instance are computed exactly as Java does; no graph is built here.

use std::collections::HashMap;

use crate::element::{AlloyAtom, AlloyType};
use crate::instance::AlloyInstance;
use crate::model::AlloyModel;
use crate::relation::{AlloyRelation, AlloySet};
use crate::tuple::AlloyTuple;

/// Port of `AlloyProjection`: the projected types, each with its chosen atom.
/// Kept sorted by type (Java `TreeMap`); a type whose atom is missing is dropped
/// (the Java constructor skips null values).
// Java: AlloyProjection
#[derive(Clone, Debug, Default)]
pub struct AlloyProjection {
    map: Vec<(AlloyType, AlloyAtom)>,
}

impl AlloyProjection {
    // Java: AlloyProjection(Map<AlloyType,AlloyAtom>)
    pub fn new(entries: Vec<(AlloyType, Option<AlloyAtom>)>) -> Self {
        let mut map: Vec<(AlloyType, AlloyAtom)> = Vec::new();
        for (t, a) in entries {
            let Some(a) = a else { continue };
            match map.binary_search_by(|(k, _)| k.compare_to(&t).cmp(&0)) {
                // TreeMap.put on an equal key keeps the old key object and replaces the value.
                Ok(i) => map[i].1 = a,
                Err(i) => map.insert(i, (t, a)),
            }
        }
        AlloyProjection { map }
    }

    // Java: AlloyProjection.getProjectedTypes() (sorted)
    pub fn projected_types(&self) -> impl Iterator<Item = &AlloyType> {
        self.map.iter().map(|(t, _)| t)
    }

    // Java: AlloyProjection.getProjectedAtom(type): None when the type is not projected
    pub fn projected_atom(&self, ty: &AlloyType) -> Option<&AlloyAtom> {
        self.map.iter().find(|(t, _)| t == ty).map(|(_, a)| a)
    }
}

/// Java `VizState.canProject`: `isTopLevel(type) && !type.isVar`, where
/// `isTopLevel` is `UNIV.equals(model.getSuperType(type))`.
// Java: VizState.canProject / VizState.isTopLevel
pub fn can_project(model: &AlloyModel, ty: &AlloyType) -> bool {
    model.get_super_type(ty).as_ref() == Some(&AlloyType::univ()) && !ty.is_var
}

/// The `projectedTypes` set of a `VizState` after calling `project(t)` for each type in order:
/// only `canProject` types are added, and the result is a Java `TreeSet` (sorted by `compareTo`).
// Java: VizState.project(AlloyType) applied in sequence, projectedTypes = TreeSet
pub fn project_types(inst: &AlloyInstance, types: &[AlloyType]) -> Vec<AlloyType> {
    let mut out: Vec<AlloyType> = Vec::new();
    for t in types {
        if !can_project(&inst.model, t) {
            continue;
        }
        match out.binary_search_by(|k| k.compare_to(t).cmp(&0)) {
            Ok(_) => {}
            Err(i) => out.insert(i, t.clone()),
        }
    }
    out
}

/// `VizGraphPanel.remakeAll`: each projected type -> first atom of the sorted atom list.
/// A type with no atoms gets a null atom, which `AlloyProjection` then drops.
// Java: VizGraphPanel.remakeAll (VizOracle.makeProjection in the harness)
pub fn make_projection(inst: &AlloyInstance, projected: &[AlloyType]) -> AlloyProjection {
    let entries = projected
        .iter()
        .map(|t| {
            let mut atoms: Vec<AlloyAtom> = inst.type2atoms(t).to_vec();
            // Java: Collections.sort(atoms) (stable)
            atoms.sort_by(|a, b| a.compare_to(Some(b)).cmp(&0));
            (t.clone(), atoms.into_iter().next())
        })
        .collect();
    AlloyProjection::new(entries)
}

/// Java `StaticProjector.project(model, types)` without the data side-table.
// Java: StaticProjector.project(AlloyModel, Collection<AlloyType>)
pub fn project_model(model: &AlloyModel, types_to_project: &[AlloyType]) -> AlloyModel {
    project_model_with_data(model, types_to_project).0
}

/// Java `StaticProjector.project(AlloyModel, Collection, Map data)`. `data` maps each old relation
/// (by equality) to the column indices that were removed from it.
// Java: StaticProjector.project(AlloyModel, Collection, Map<AlloyRelation,List<Integer>>)
fn project_model_with_data(
    model: &AlloyModel,
    types_to_project: &[AlloyType],
) -> (AlloyModel, Vec<(AlloyRelation, Vec<usize>)>) {
    // Java: LinkedHashSet<AlloyType> types = unprojectedModel.getTypes()
    let mut types: Vec<AlloyType> = model.types().to_vec();
    let mut sets: Vec<AlloySet> = model.sets().to_vec();
    let mut relations: Vec<AlloyRelation> = Vec::new();
    let mut data: Vec<(AlloyRelation, Vec<usize>)> = Vec::new();

    // Get rid of all projected types, as well as their subtypes.
    for ty in types_to_project {
        types.retain(|t| t != ty);
        for sub in model.get_sub_types(ty) {
            types.retain(|t| *t != sub);
        }
    }
    // "univ" has to be a type
    types.push(AlloyType::univ());

    // Now go over the relations...
    for rel in model.relations() {
        let mut kept: Vec<AlloyType> = Vec::new();
        let mut indices: Vec<usize> = Vec::new();
        for (i, t) in rel.types().iter().enumerate() {
            if types.contains(t) {
                kept.push(t.clone());
            } else {
                indices.push(i);
            }
        }
        // Still at least two types: a new relation. Exactly one: a new set.
        if kept.len() > 1 {
            if let Ok(r) = AlloyRelation::new(
                rel.name(),
                rel.is_private,
                rel.is_meta,
                rel.is_var,
                rel.is_skolem,
                kept,
            ) {
                relations.push(r);
                data.push((rel.clone(), indices));
            }
        } else if kept.len() == 1 {
            let ty = kept.remove(0);
            sets.push(AlloySet::new(rel.name(), rel.is_private, rel.is_meta, rel.is_var, rel.is_skolem, ty));
            data.push((rel.clone(), indices));
        }
    }

    // Finally, go through the sets and remove any whose type was removed.
    sets.retain(|s| types.contains(s.ty()));

    (AlloyModel::with_old(&types, &sets, &relations, model), data)
}

/// Java `StaticProjector.project(AlloyInstance, AlloyProjection)`.
// Java: StaticProjector.project(AlloyInstance, AlloyProjection)
pub fn project_instance(old: &AlloyInstance, proj: &AlloyProjection) -> AlloyInstance {
    let to_project: Vec<AlloyType> = proj.projected_types().cloned().collect();
    let (new_model, data) = project_model_with_data(&old.model, &to_project);

    // Java: LinkedHashMap<AlloyAtom, LinkedHashSet<AlloySet>>, first all atoms of the old instance.
    let mut a_index: HashMap<AlloyAtom, usize> = HashMap::new();
    let mut a2s: Vec<(AlloyAtom, Vec<AlloySet>)> = Vec::new();
    for atom in old.all_atoms() {
        let mut sets: Vec<AlloySet> = Vec::new();
        for s in old.atom2sets(atom) {
            if !sets.contains(s) {
                sets.push(s.clone());
            }
        }
        a_index.insert(atom.clone(), a2s.len());
        a2s.push((atom.clone(), sets));
    }

    // Java: LinkedHashMap<AlloyRelation, LinkedHashSet<AlloyTuple>>
    let mut r_index: HashMap<AlloyRelation, usize> = HashMap::new();
    let mut r2t: Vec<(AlloyRelation, Vec<AlloyTuple>)> = Vec::new();

    // Now, decide what tuples to generate
    for r in old.model.relations() {
        let Some(cols) = data.iter().find(|(k, _)| k == r).map(|(_, c)| c) else {
            continue; // This means that relation was deleted entirely
        };
        'tuples: for old_tuple in old.relation2tuples(r) {
            // A column that is projected must hold the chosen atom of its (topmost) type.
            for &i in cols {
                let a = &old_tuple.atoms()[i];
                let chosen = old
                    .model
                    .get_topmost_super_type(&r.types()[i])
                    .and_then(|bt| proj.projected_atom(&bt));
                if chosen != Some(a) {
                    continue 'tuples;
                }
            }
            let new_tuple = old_tuple.project(cols);
            let new_types = r.project(cols);
            if new_types.len() > 1 && new_tuple.len() > 1 {
                let Ok(r2) = AlloyRelation::new(
                    r.name(),
                    r.is_private,
                    r.is_meta,
                    r.is_var,
                    r.is_skolem,
                    new_types,
                ) else {
                    continue;
                };
                let Ok(t2) = AlloyTuple::new(new_tuple) else {
                    continue;
                };
                let idx = match r_index.get(&r2) {
                    Some(i) => *i,
                    None => {
                        r_index.insert(r2.clone(), r2t.len());
                        r2t.push((r2, Vec::new()));
                        r2t.len() - 1
                    }
                };
                if !r2t[idx].1.contains(&t2) {
                    r2t[idx].1.push(t2);
                }
            } else if new_types.len() == 1 && new_tuple.len() == 1 {
                let a = new_tuple[0].clone();
                let idx = match a_index.get(&a) {
                    Some(i) => *i,
                    None => {
                        a_index.insert(a.clone(), a2s.len());
                        a2s.push((a.clone(), Vec::new()));
                        a2s.len() - 1
                    }
                };
                let s = AlloySet::new(
                    r.name(),
                    r.is_private,
                    r.is_meta,
                    r.is_var,
                    r.is_skolem,
                    new_types[0].clone(),
                );
                if !a2s[idx].1.contains(&s) {
                    a2s[idx].1.push(s);
                }
            }
        }
    }

    // Java: new AlloyInstance(..., -1, -1); the constructor discards what is not in the new model.
    AlloyInstance::new(
        &old.filename,
        &old.commandname,
        new_model,
        a2s,
        r2t,
        old.is_metamodel,
        -1,
        -1,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_drops_empty_types_and_sorts() {
        let a = AlloyType::new("A", false, false, false, false, false, false, false);
        let p = AlloyProjection::new(vec![(a.clone(), None)]);
        assert_eq!(p.projected_types().count(), 0);
        assert!(p.projected_atom(&a).is_none());
    }
}
