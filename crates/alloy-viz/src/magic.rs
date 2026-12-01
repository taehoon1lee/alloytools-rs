//! Port of `edu.mit.csail.sdg.alloy4viz.MagicLayout` and of `MagicColor.nodeNames` / `MagicUtil`, for the
//! parts that write model-level state: the projection, the type visibility that decides which types are
//! "user types", and the type labels (which name the atoms).
//!
//! Not ported yet (graph level, TASKS_GUI.md G1.7b): `spine`, `attributes`, `edgeLabels` (relation labels
//! and edge visibility), `nodeShape`, `nodeColour`, `skolemColour` (set labels and styles), and the set
//! entries of `nodeVisible`. None of them reach the `model` section.
//! Java swallows errors from `MagicLayout`/`MagicColor` in `VizOracle`/`VizGUI`; none of the steps below
//! can throw, so they are applied unconditionally here.

use crate::dot::{DotColor, DotPalette};
use crate::element::AlloyType;
use crate::model::AlloyModel;
use crate::theme::{type_key, VizTheme};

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
    identify_enumeration_types(theme);
    projection(theme, original);
    node_visibility(theme);
    // Java: MagicColor.magic sets the node palette first
    theme.node_palette = DotPalette::Martha;
    node_names(theme);
    node_colour(theme, original);
}

/// SYNTACTIC/VISUAL: colours for nodes. Java `MagicColor.nodeColour`: when at most five user types are
/// visible, each gets the next `DotColor.values()` entry (MAGIC first, so the node takes a palette
/// colour in `StaticGraphMaker`); otherwise the topmost super types of the visible types do.
// Java: MagicColor.nodeColour
fn node_colour(theme: &mut VizTheme, original: &AlloyModel) {
    let model = theme.current_model().clone();
    let visible: Vec<AlloyType> = {
        let th: &VizTheme = theme;
        model.types().iter().filter(|t| !t.is_builtin && is_actually_visible(th, &model, t)).cloned().collect()
    };
    let unique: Vec<AlloyType> = if visible.len() <= 5 {
        visible
    } else {
        // Java: MagicUtil.partiallyVisibleUserTopLevelTypes (a LinkedHashSet over the original model)
        let mut out: Vec<AlloyType> = Vec::new();
        for t in &visible {
            if let Some(top) = original.get_topmost_super_type(t) {
                if !out.contains(&top) {
                    out.push(top);
                }
            }
        }
        out
    };
    let mut index = 0usize;
    for t in &unique {
        theme.node_color_map.put(Some(type_key(t)), Some(DotColor::ALL[index]));
        index = (index + 1) % DotColor::ALL.len();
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
fn identify_enumeration_types(theme: &mut VizTheme) {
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
}

/// SEMANTIC/LAYOUT: pick at most one type to project over (score: likely name, ternary membership).
// Java: MagicLayout.projection
fn projection(theme: &mut VizTheme, original: &AlloyModel) {
    // Java: only fiddle with this if it hasn't already been set somewhere else
    if !theme.projected_types().is_empty() {
        return;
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
    }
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
