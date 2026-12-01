//! Port of `edu.mit.csail.sdg.alloy4viz.MagicLayout` and of `MagicColor.nodeNames` / `MagicUtil`, for the
//! parts that write model-level state: the projection, the type visibility that decides which types are
//! "user types", and the type labels (which name the atoms). `nodeShape`, `nodeColour` and `skolemColour`
//! (set labels and styles) are ported too.
//!
//! `spine` (edge colours, `layoutBack`), `attributes` and `edgeLabels` (relation labels and edge visibility)
//! are ported too. Not ported yet (TASKS_GUI.md G1.7b): the set entries of `nodeVisible` (graph level).
//! Java swallows errors from `MagicLayout`/`MagicColor` in `VizOracle`/`VizGUI`; none of the steps below
//! can throw, so they are applied unconditionally here.

use crate::dot::{DotColor, DotPalette, DotShape, DotStyle};
use crate::element::AlloyType;
use crate::model::AlloyModel;
use crate::relation::{AlloyElement, AlloyRelation, AlloySet};
use crate::theme::{type_key, VizTheme};

/// Java `MagicColor.families`: the shape families, in Java's list order.
// Java: MagicColor.families
const FAMILIES: [&[DotShape]; 6] = [
    &[DotShape::Box, DotShape::Trapezoid, DotShape::House],
    &[DotShape::Ellipse, DotShape::Egg],
    &[DotShape::Hexagon, DotShape::Octagon, DotShape::DoubleOctagon, DotShape::TripleOctagon],
    &[DotShape::InvTriangle, DotShape::InvHouse, DotShape::InvTrapezoid],
    &[DotShape::MDiamond, DotShape::MSquare, DotShape::MCircle],
    &[DotShape::Parallelogram, DotShape::Diamond],
];

/// Java `MagicLayout.LIKELY_PROJECTION_TYPE_NAMES`.
// Java: MagicLayout.LIKELY_PROJECTION_TYPE_NAMES
const LIKELY_PROJECTION_TYPE_NAMES: [&str; 5] = ["State", "TrainState", "Time", "Tick", "TimeStep"];

/// Java `MagicLayout.hasLikelyProjectionTypeName`.
// Java: MagicLayout.hasLikelyProjectionTypeName
fn has_likely_projection_type_name(n: &str) -> bool {
    LIKELY_PROJECTION_TYPE_NAMES.iter().any(|s| n.starts_with(s) || n.ends_with(s))
}

/// Java `MagicLayout.magic(vizState)` followed by `MagicColor.magic(vizState)`, restricted to the steps
/// that the `model` section can observe. `theme` must be a freshly reset theme (`resetTheme`), and
/// `original` is the unprojected model (`VizState.originalInstance.model`).
// Java: MagicLayout.magic + MagicColor.magic (model-level steps)
pub fn magic(theme: &mut VizTheme, original: &AlloyModel) {
    let enumeration_types = identify_enumeration_types(theme);
    let projection_type = projection(theme, original);
    node_visibility(theme);
    let spine_relations = spine(theme, &enumeration_types);
    attributes(theme, &enumeration_types, projection_type.as_ref(), &spine_relations);
    edge_labels(theme);
    // Java: MagicColor.magic sets the node palette first
    theme.node_palette = DotPalette::Martha;
    node_names(theme);
    node_shape(theme, original);
    node_colour(theme, original);
    skolem_colour(theme);
}

/// Java `MagicUtil.visibleUserTypes`: the non-builtin types of the current model that are actually visible,
/// in model order (a `LinkedHashSet`).
// Java: MagicUtil.visibleUserTypes
fn visible_user_types(theme: &VizTheme, model: &AlloyModel) -> Vec<AlloyType> {
    model.types().iter().filter(|t| !t.is_builtin && is_actually_visible(theme, model, t)).cloned().collect()
}

/// Java `MagicUtil.partiallyVisibleUserTopLevelTypes`: the topmost super type (in the original model) of
/// every visible user type, first occurrence order, without duplicates.
// Java: MagicUtil.partiallyVisibleUserTopLevelTypes
fn partially_visible_user_top_level_types(theme: &VizTheme, model: &AlloyModel, original: &AlloyModel) -> Vec<AlloyType> {
    let mut out: Vec<AlloyType> = Vec::new();
    for t in visible_user_types(theme, model) {
        if let Some(top) = original.get_topmost_super_type(&t) {
            if !out.contains(&top) {
                out.push(top);
            }
        }
    }
    out
}

/// SYNTACTIC/VISUAL: shapes for nodes. Java `MagicColor.nodeShape`: each top-level type claims the shape
/// family whose size equals (visible subtypes + 1 if the type itself is visible), else the closest larger
/// unused family; a family is used at most once.
// Java: MagicColor.nodeShape
fn node_shape(theme: &mut VizTheme, original: &AlloyModel) {
    let model = theme.current_model().clone();
    let mut used: Vec<usize> = Vec::new();
    for t in partially_visible_user_top_level_types(theme, &model, original) {
        // Java: MagicUtil.visibleSubTypes (sub types of the current model that are visible user types)
        let visible = visible_user_types(theme, &model);
        let sub_types: Vec<AlloyType> = model.get_sub_types(&t).into_iter().filter(|s| visible.contains(s)).collect();
        let is_visible = is_actually_visible(theme, &model, &t);
        let size = sub_types.len() + usize::from(is_visible);

        // 1. exact match
        let exact = (0..FAMILIES.len()).find(|&i| size == FAMILIES[i].len() && !used.contains(&i));
        // 2. approximate match: the smallest distance wins, the first family in list order on ties
        let chosen = exact.or_else(|| {
            let mut best: Option<usize> = None;
            let mut best_distance = usize::MAX;
            for (i, family) in FAMILIES.iter().enumerate() {
                if size <= family.len() && !used.contains(&i) {
                    let distance = family.len() - size;
                    if distance < best_distance {
                        best = Some(i);
                        best_distance = distance;
                    }
                }
            }
            best
        });
        // 3. re-use a family matched to something else: give up (Java does the same)
        if let Some(i) = chosen {
            used.push(i);
            assign_node_shape(theme, &t, &sub_types, is_visible, FAMILIES[i]);
        }
    }
}

/// Java `MagicColor.assignNodeShape`: the type takes the first shape of the family when visible, then each
/// visible subtype takes the next one.
// Java: MagicColor.assignNodeShape
fn assign_node_shape(theme: &mut VizTheme, t: &AlloyType, sub_types: &[AlloyType], is_visible: bool, family: &[DotShape]) {
    let mut index = 0usize;
    if is_visible {
        if let Some(shape) = family.get(index) {
            theme.shape_map.put(Some(type_key(t)), Some(*shape));
        }
        index += 1;
    }
    for st in sub_types {
        if let Some(shape) = family.get(index) {
            theme.shape_map.put(Some(type_key(st)), Some(*shape));
        }
        index += 1;
    }
}

/// SYNTACTIC/VISUAL: colours for nodes. Java `MagicColor.nodeColour`: when at most five user types are
/// visible, each gets the next `DotColor.values()` entry (MAGIC first, so the node takes a palette
/// colour in `StaticGraphMaker`); otherwise the topmost super types of the visible types do.
// Java: MagicColor.nodeColour
fn node_colour(theme: &mut VizTheme, original: &AlloyModel) {
    let model = theme.current_model().clone();
    let unique: Vec<AlloyType> = if visible_user_types(theme, &model).len() <= 5 {
        visible_user_types(theme, &model)
    } else {
        partially_visible_user_top_level_types(theme, &model, original)
    };
    let mut index = 0usize;
    for t in &unique {
        theme.node_color_map.put(Some(type_key(t)), Some(DotColor::ALL[index]));
        index = (index + 1) % DotColor::ALL.len();
    }
}

/// SYNTACTIC/VISUAL: skolem constants (sets) are drawn BOLD and labelled with the text after their last
/// `_`. Java `MagicColor.skolemColour`.
// Java: MagicColor.skolemColour
fn skolem_colour(theme: &mut VizTheme) {
    let sets: Vec<AlloySet> = theme.current_model().sets().to_vec();
    for s in &sets {
        theme.node_style_map.put(Some(AlloyElement::Set(s.clone())), Some(DotStyle::Bold));
        let mut label = theme.label_of_set(s);
        if let Some(i) = label.rfind('_') {
            label = label[i + 1..].to_string();
        }
        theme.put_set_label(s, label);
    }
}

/// Java `VizState.nodeVisible` for a type: `None` for Java `null` (inherit from the super type).
// Java: MagicUtil.isActuallyVisible(VizState, AlloyType)
fn is_actually_visible(theme: &VizTheme, model: &AlloyModel, t: &AlloyType) -> bool {
    if t.is_abstract {
        return false;
    }
    if let Some(v) = theme.node_visible(t) {
        return v;
    }
    // inherited value: walk up the super types of the current model to the first real setting
    let mut parent = model.get_super_type(t);
    while let Some(p) = parent.clone() {
        if theme.node_visible(&p).is_some() {
            break;
        }
        parent = model.get_super_type(&p);
    }
    match parent {
        // made it to univ without finding a real setting
        None => true,
        Some(p) => theme.node_visible(&p).unwrap_or(false),
    }
}

/// SYNTACTIC: An enumeration follows the pattern "abstract sig Colour; one sig Red; one sig Blue".
// Java: MagicLayout.identifyEnumerationTypes
fn identify_enumeration_types(theme: &mut VizTheme) -> Vec<AlloyType> {
    let model = theme.current_model().clone();
    // Java: enumerationTypes (LinkedHashSet); only membership is read here
    let mut enumeration_types: Vec<AlloyType> = Vec::new();
    for t in model.types() {
        if enumeration_types.contains(t) {
            continue; // we've already checked this one
        }
        if !t.is_builtin && t.is_abstract {
            let sub_types = model.get_sub_types(t);
            let singleton_subs = sub_types.iter().filter(|st| st.is_one).count();
            if sub_types.len() == singleton_subs {
                // we have a winner!
                enumeration_types.push(t.clone());
                for st in &sub_types {
                    if !enumeration_types.contains(st) {
                        enumeration_types.push(st.clone());
                    }
                }
                for st in &sub_types {
                    // Java: nodeVisible.put(st, null)
                    theme.set_node_visible(st, None);
                }
                // hide unless these are the source of some relation
                let visible = model.relations().iter().any(|r| match r.types().first() {
                    Some(src) => src == t || sub_types.contains(src),
                    None => false,
                });
                theme.set_node_visible(t, Some(visible));
            }
        }
    }
    enumeration_types
}

/// SEMANTIC/LAYOUT: which relations form the spine (they influence the layout; the others are grey).
/// Only the colour and the `layoutBack` entries are written here (the constraint flag is not stored).
// Java: MagicLayout.spine
fn spine(theme: &mut VizTheme, enumeration_types: &[AlloyType]) -> Vec<AlloyRelation> {
    let model = theme.current_model().clone();
    let relations: Vec<AlloyRelation> = model.relations().to_vec();
    if relations.is_empty() {
        return Vec::new(); // only mess with the relations if there are some
    }
    // only binary relations are candidates; the target must not be an enumeration type
    let mut spines: Vec<AlloyRelation> = Vec::new();
    for r in &relations {
        if r.arity() == 2 {
            let target_type = &r.types()[1];
            if !enumeration_types.contains(target_type) && !spines.contains(r) {
                spines.push(r.clone());
            }
            // however, binary relations named parent are laid out backwards
            if r.name() == "parent" {
                theme.layout_back_map.put(Some(AlloyElement::Relation(r.clone())), Some(true));
            }
        }
    }
    // do we have any spines? if so, use them, if not use all relations
    let spine_relations: &[AlloyRelation] = if spines.is_empty() { &relations } else { &spines };
    // set everything to not influence layout (grey)
    for r in &relations {
        theme.edge_color_map.put(Some(AlloyElement::Relation(r.clone())), Some(DotColor::Gray));
    }
    // set spines to influence layout; inherit the default colour (black)
    for s in spine_relations {
        theme.edge_color_map.put(Some(AlloyElement::Relation(s.clone())), None);
    }
    spine_relations.to_vec()
}

/// SEMANTIC/LAYOUT: non-projection, non-spine binary relations whose target is an enumeration become
/// attributes (and are hidden as edges).
// Java: MagicLayout.attributes
fn attributes(
    theme: &mut VizTheme,
    enumeration_types: &[AlloyType],
    projection_type: Option<&AlloyType>,
    spine_relations: &[AlloyRelation],
) {
    let model = theme.current_model().clone();
    for r in model.relations() {
        let r_types = r.types();
        // it's binary, non-projection and non-spine
        let is_projection = projection_type.is_some_and(|p| r_types.contains(p));
        if r.arity() == 2 && !is_projection && !spine_relations.contains(r) {
            // target is an enumeration: we have an attribute
            let target_type = &r_types[1];
            if enumeration_types.contains(target_type) {
                theme.attribute_map.put(Some(AlloyElement::Relation(r.clone())), Some(true));
                theme.edge_visible_map.put(Some(AlloyElement::Relation(r.clone())), Some(false));
            }
        }
    }
}

/// PRESENTATIONAL: labels for edges. Trims the relation labels before the last slash; when exactly one
/// relation is drawn as an edge and it is binary, its label is cleared.
// Java: MagicLayout.edgeLabels
fn edge_labels(theme: &mut VizTheme) {
    let model = theme.current_model().clone();
    let mut relations_as_edges = 0;
    let mut visible_relation: Option<&AlloyRelation> = None;
    for r in model.relations() {
        // Java: edgeVisible.get(r) == null means visible
        let v = theme.edge_visible_map.get(Some(&AlloyElement::Relation(r.clone()))).copied();
        if v.unwrap_or(true) {
            relations_as_edges += 1;
            visible_relation = Some(r);
            // Java: MagicUtil.trimLabelBeforeLastSlash
            let label = theme.edge_label(r);
            let trimmed = match label.rfind('/') {
                Some(i) => label[i + 1..].to_string(),
                None => label,
            };
            theme.set_edge_label(r, trimmed);
        }
    }
    // Java: if only one relation is visible as an edge and it's binary, no need to label it
    if let (1, Some(r)) = (relations_as_edges, visible_relation) {
        if r.arity() == 2 {
            theme.set_edge_label(r, String::new());
        }
    }
}

/// SEMANTIC/LAYOUT: pick at most one type to project over (score: likely name, ternary membership).
// Java: MagicLayout.projection
fn projection(theme: &mut VizTheme, original: &AlloyModel) -> Option<AlloyType> {
    // Java: only fiddle with this if it hasn't already been set somewhere else
    if !theme.projected_types().is_empty() {
        return None;
    }
    let winner = {
        let model = theme.current_model();
        // Java: scores (LinkedHashMap in model.getTypes() order)
        let scores: Vec<(AlloyType, i32)> = model
            .types()
            .iter()
            .map(|t| {
                let mut score = 0;
                if has_likely_projection_type_name(t.name()) {
                    score += 1;
                }
                // is it in some ternary relation?
                for r in model.relations() {
                    if r.arity() > 2 && r.types().contains(t) {
                        score += 1;
                    }
                }
                (t.clone(), score)
            })
            .collect();
        // Java: the winners are every type with the final maximum; the first one is picked
        // (`winners.iterator().next()`). A maximum below 2 means no projection.
        let max = scores.iter().map(|(_, s)| *s).fold(0, i32::max);
        if max < 2 {
            None
        } else {
            scores.into_iter().find(|(_, s)| *s == max).map(|(t, _)| t)
        }
    };
    if let Some(ty) = winner {
        theme.project(original, &ty);
        return Some(ty);
    }
    None
}

/// SYNTACTIC/VISUAL: hide the `/Ord` ordering types.
// Java: MagicLayout.nodeVisibility (type half; the set half is graph level)
fn node_visibility(theme: &mut VizTheme) {
    let model = theme.current_model().clone();
    for t in model.types() {
        if !t.is_builtin && is_actually_visible(theme, &model, t) && t.name().ends_with("/Ord") {
            theme.set_node_visible(t, Some(false));
        }
    }
}

/// SYNTACTIC/VISUAL: trim the names of visible user types; hide them when only one type is visible.
// Java: MagicColor.nodeNames
fn node_names(theme: &mut VizTheme) {
    let model = theme.current_model().clone();
    // Java: MagicUtil.visibleUserTypes
    let visible: Vec<AlloyType> = {
        let th: &VizTheme = theme;
        model.types().iter().filter(|t| !t.is_builtin && is_actually_visible(th, &model, t)).cloned().collect()
    };
    // Java: MagicUtil.trimLabelBeforeLastSlash per visible type
    for t in &visible {
        let label = theme.label(t);
        let trimmed = match label.rfind('/') {
            Some(i) => label[i + 1..].to_string(),
            None => label,
        };
        theme.set_label(t, trimmed);
    }
    // hide names if there's only one node type visible
    if visible.len() == 1 {
        theme.set_label(&visible[0], String::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    fn ty(name: &str, is_one: bool, is_abstract: bool) -> AlloyType {
        AlloyType::new(name, is_one, is_abstract, false, false, false, false, false)
    }

    #[test]
    fn name_rule_matches_prefix_or_suffix() {
        assert!(has_likely_projection_type_name("State"));
        assert!(has_likely_projection_type_name("MyTime"));
        assert!(has_likely_projection_type_name("TimeStep2Tick")); // starts with Time
        assert!(!has_likely_projection_type_name("Person"));
    }

    #[test]
    fn model_without_scoring_types_has_no_projection() {
        let key = ty("Key", false, false);
        let types = vec![AlloyType::univ(), AlloyType::int(), key];
        let m = AlloyModel::new(&types, &[], &[], HashSet::new(), &HashMap::new());
        let mut theme = VizTheme::reset(&m);
        magic(&mut theme, &m);
        assert!(theme.projected_types().is_empty());
        // one user type visible -> its label is hidden
        assert_eq!(theme.label(&key_of(&m)), "");
    }

    fn key_of(m: &AlloyModel) -> AlloyType {
        m.type_by_name("Key").cloned().expect("Key type")
    }
}
