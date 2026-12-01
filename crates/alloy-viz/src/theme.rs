//! Port of the model-level part of `edu.mit.csail.sdg.alloy4viz.VizState` (the theme: projection,
//! `useOriginalName`, `hidePrivate` / `hideMeta` / `hideSkolem`, type labels, `numberatoms`) and of the
//! XML side of `StaticThemeReaderWriter.readAlloy` / `parseView` for exactly those keys.
//!
//! Not ported yet (graph level, see TASKS_GUI.md G1.6b / G2): set and relation entries of a theme, node and
//! edge colours, shapes, styles, visibility, weights and palettes, and the font size. None of them reach the
//! `model` section, so the model level is complete without them.

use std::collections::HashMap;

use crate::element::{AlloyAtom, AlloyType};
use crate::model::AlloyModel;
use crate::projection::{can_project, project_model};
use crate::xml::XmlNode;

/// The theme state read by the `model` section. Keys are type names (types are equal by name).
// Java: VizState (theme fields that the model level reads)
#[derive(Clone, Debug)]
pub struct VizTheme {
    /// Java `useOriginalNames` (`useOriginalName()`).
    pub use_original_names: bool,
    /// Java `hidePrivate` (graph level only; kept so the state is complete).
    pub hide_private: bool,
    /// Java `hideMeta` (graph level only).
    pub hide_meta: bool,
    /// Java `hideSkolem` (graph level only).
    pub hide_skolem: bool,
    /// Java `projectedTypes`: a `TreeSet`, kept sorted by `AlloyType::cmp`.
    projected: Vec<AlloyType>,
    /// Java `currentModel`: the original model with the projected types (and their subtypes) removed.
    current: AlloyModel,
    /// Java `MString label`. A missing entry means "the type's own name" (`MString.get`).
    label: HashMap<String, String>,
    /// Java `MMap<Boolean> number` on types. A missing entry inherits from the super type (`MMap.resolve`).
    number: HashMap<String, bool>,
    /// Java `number`'s null key (the default for every type).
    number_default: bool,
    /// Java `nodeVisible` restricted to types (sets are graph level). A missing entry is Java's `null`.
    node_visible: HashMap<String, bool>,
}

impl VizTheme {
    /// Java `VizState.resetTheme()` on a fresh state for `original` (the unprojected model).
    // Java: VizState.resetTheme
    pub fn reset(original: &AlloyModel) -> Self {
        let mut label = HashMap::new();
        // Java: resetTheme's label defaults for Int, seq/Int and the meta type `set`
        for name in ["Int", "seq/Int", "set"] {
            label.insert(name.to_string(), String::new());
        }
        VizTheme {
            use_original_names: false,
            hide_private: true,
            hide_meta: true,
            hide_skolem: false,
            projected: Vec::new(),
            current: original.clone(),
            label,
            number: HashMap::new(),
            number_default: true,
            node_visible: HashMap::new(),
        }
    }

    /// Java `StaticThemeReaderWriter.readAlloy(filename, theme)` on a theme that was just reset
    /// (`VizState.loadPaletteXML` calls `resetTheme()` first). `Err` carries Java's IOException message.
    // Java: StaticThemeReaderWriter.readAlloy
    pub fn load(original: &AlloyModel, filename: &str) -> Result<Self, String> {
        let root = crate::xml::XmlNode::from_file(std::path::Path::new(filename)).map_err(|_| {
            format!("The file \"{filename}\" is not a valid XML file, or an error occurred in reading.")
        })?;
        Ok(Self::from_xml(original, &root))
    }

    /// `readAlloy` on an already parsed document: every `<view>` child of the root, in order.
    // Java: StaticThemeReaderWriter.readAlloy (the loop over elem.getChildren("view"))
    pub fn from_xml(original: &AlloyModel, root: &XmlNode) -> Self {
        let mut theme = Self::reset(original);
        for view in root.children_of("view") {
            theme.parse_view(original, view);
        }
        theme
    }

    /// Java `VizState.getProjectedTypes()`, sorted.
    pub fn projected_types(&self) -> &[AlloyType] {
        &self.projected
    }

    /// Java `VizState.currentModel` (the projected model the theme sees).
    pub fn current_model(&self) -> &AlloyModel {
        &self.current
    }

    /// Java `VizState.project(AlloyType)`: silently ignored unless `canProject`; the projected model is
    /// recomputed when the set changes.
    // Java: VizState.project
    pub fn project(&mut self, original: &AlloyModel, ty: &AlloyType) {
        if !can_project(original, ty) {
            return;
        }
        if let Err(i) = self.projected.binary_search(ty) {
            self.projected.insert(i, ty.clone());
            self.current = project_model(original, &self.projected);
        }
    }

    /// Java `VizState.deprojectAll()`.
    // Java: VizState.deprojectAll
    fn deproject_all(&mut self, original: &AlloyModel) {
        if !self.projected.is_empty() {
            self.projected.clear();
            self.current = project_model(original, &self.projected);
        }
    }

    /// Java `nodeVisible.get(type)`: `None` for Java `null` (absent or explicitly null).
    // Java: VizState.nodeVisible (types)
    pub fn node_visible(&self, ty: &AlloyType) -> Option<bool> {
        self.node_visible.get(ty.name()).copied()
    }

    /// Java `nodeVisible.put(type, v)`; `None` removes the entry (Java `put(t, null)`).
    // Java: VizState.nodeVisible (types)
    pub fn set_node_visible(&mut self, ty: &AlloyType, v: Option<bool>) {
        match v {
            Some(b) => {
                self.node_visible.insert(ty.name().to_string(), b);
            }
            None => {
                self.node_visible.remove(ty.name());
            }
        }
    }

    /// Java `label.put(type, v)` on the type label map.
    // Java: VizState.label (MString.put)
    pub fn set_label(&mut self, ty: &AlloyType, value: String) {
        self.label.insert(ty.name().to_string(), value);
    }

    /// Java `MString.get(type)`: the label, or the type's name (trimmed) when none is set.
    // Java: VizState.MString.get
    pub fn label(&self, ty: &AlloyType) -> String {
        match self.label.get(ty.name()) {
            Some(s) => s.clone(),
            None => ty.name().trim().to_string(),
        }
    }

    /// Java `MMap.resolve(type)` on `number`: the first explicit value up the super-type chain.
    // Java: VizState.MMap.resolve
    pub fn number_resolve(&self, ty: &AlloyType) -> bool {
        let mut x = Some(ty.clone());
        while let Some(t) = x {
            if let Some(v) = self.number.get(t.name()) {
                return *v;
            }
            x = self.current.get_super_type(&t);
        }
        self.number_default
    }

    /// Java `AlloyAtom.getVizName(VizState, numberAtoms)`, the theme branch.
    // Java: AlloyAtom.getVizName (theme != null)
    pub fn viz_name(&self, atom: &AlloyAtom, number_atoms: bool) -> String {
        let ty = atom.ty();
        if self.use_original_names || ty.name() == "String" {
            return atom.original_name().to_string();
        }
        let label = self.label(ty);
        // Java: special handling for the meta model (only the meta model has these indices)
        if atom.index() == i32::MAX && ty.name() == "Int" && label.is_empty() {
            return "Int".to_string();
        }
        if atom.index() == i32::MIN && ty.name() == "seq/Int" && label.is_empty() {
            return "seq/Int".to_string();
        }
        if atom.index() == i32::MAX || !number_atoms {
            label
        } else {
            format!("{}{}", label, atom.index())
        }
    }

    /// Java `StaticThemeReaderWriter.parseView`: `<view>` with its projection and flags, then its
    /// `<defaultnode>` and `<node>` entries. Does nothing if the element is not a `view`.
    // Java: StaticThemeReaderWriter.parseView
    fn parse_view(&mut self, original: &AlloyModel, x: &XmlNode) {
        if !x.is("view") {
            return;
        }
        for xml in x.children() {
            if xml.is("projection") {
                self.deproject_all(original);
                for t in parse_projection_list(original, xml) {
                    self.project(original, &t);
                }
            }
        }
        if let Some(b) = get_bool(x, "useOriginalAtomNames") {
            self.use_original_names = b;
        }
        if let Some(b) = get_bool(x, "hidePrivate") {
            self.hide_private = b;
        }
        if let Some(b) = get_bool(x, "hideMeta") {
            self.hide_meta = b;
        }
        if let Some(b) = get_bool(x, "hideSkolem") {
            self.hide_skolem = b;
        }
        for xml in x.children() {
            if xml.is("defaultnode") {
                self.parse_node_viz(xml, None);
            } else if xml.is("node") {
                // Java: each <type> child of <node>; set children only affect the graph level.
                for sub in xml.children_of("type") {
                    if let Some(t) = self.parse_alloy_type(sub) {
                        self.parse_node_viz(xml, Some(&t));
                    }
                }
            }
        }
    }

    /// Java `StaticThemeReaderWriter.parseAlloyType`: looked up in the projected model (`getCurrentModel`).
    // Java: StaticThemeReaderWriter.parseAlloyType
    fn parse_alloy_type(&self, x: &XmlNode) -> Option<AlloyType> {
        if !x.is("type") {
            return None;
        }
        let name = x.get_attribute("name");
        if name.is_empty() {
            return None;
        }
        self.current.type_by_name(name).cloned()
    }

    /// Model-level attributes of `parseNodeViz`: `numberatoms` (types and the null key) and `label` (types).
    /// Colours, shapes, styles, visibility and the other attributes wait for the graph level.
    // Java: StaticThemeReaderWriter.parseNodeViz
    fn parse_node_viz(&mut self, xml: &XmlNode, ty: Option<&AlloyType>) {
        if has(xml, "numberatoms") {
            match (ty, get_bool(xml, "numberatoms")) {
                // Java: put(t, null) stores an "inherit" entry, which resolves like no entry
                (Some(t), None) => {
                    self.number.remove(t.name());
                }
                (Some(t), Some(b)) => {
                    self.number.insert(t.name().to_string(), b);
                }
                (None, Some(b)) => self.number_default = b,
                // Java: put(null, null) is a no-op
                (None, None) => {}
            }
        }
        if let Some(t) = ty {
            if has(xml, "label") {
                let v = xml.get_attribute("label");
                // Java: MString.put stores null (inherit) when the value equals the type's name
                if v == t.name() {
                    self.label.remove(t.name());
                } else {
                    self.label.insert(t.name().to_string(), v.to_string());
                }
            }
        }
    }
}

/// Java `StaticThemeReaderWriter.parseProjectionList`: the named top-level types of the original model,
/// as a sorted set.
// Java: StaticThemeReaderWriter.parseProjectionList
fn parse_projection_list(original: &AlloyModel, x: &XmlNode) -> Vec<AlloyType> {
    let mut out: Vec<AlloyType> = Vec::new();
    if x.is("projection") {
        for sub in x.children_of("type") {
            let name = sub.get_attribute("name");
            if name.is_empty() {
                continue;
            }
            if let Some(t) = original.type_by_name(name) {
                out.push(t.clone());
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Java `getbool`: "yes"/"true" and "no"/"false" (case-insensitive), anything else is null.
// Java: StaticThemeReaderWriter.getbool
fn get_bool(x: &XmlNode, attr: &str) -> Option<bool> {
    let v = x.get_attribute(attr);
    if v.eq_ignore_ascii_case("yes") || v.eq_ignore_ascii_case("true") {
        Some(true)
    } else if v.eq_ignore_ascii_case("no") || v.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

/// Java `has`: the attribute is present (even when empty).
// Java: StaticThemeReaderWriter.has
fn has(x: &XmlNode, attr: &str) -> bool {
    x.attributes().any(|(k, _)| k == attr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Two top-level sigs `Key` and `Time` (both extend univ) plus `Int`, as a model.
    fn model() -> AlloyModel {
        let key = AlloyType::new("Key", false, false, false, false, false, false, false);
        let time = AlloyType::new("Time", false, false, false, false, false, false, false);
        let types = vec![AlloyType::univ(), AlloyType::int(), key, time];
        AlloyModel::new(&types, &[], &[], HashSet::new(), &HashMap::new())
    }

    #[test]
    fn default_labels_and_numbering() {
        let m = model();
        let t = VizTheme::reset(&m);
        let key = m.type_by_name("Key").unwrap().clone();
        let int = AlloyType::int();
        assert_eq!(t.label(&key), "Key");
        assert_eq!(t.label(&int), "");
        assert!(t.number_resolve(&key));
        let a = AlloyAtom::new(key, 3);
        assert_eq!(t.viz_name(&a, true), "Key3");
        assert_eq!(t.viz_name(&a, false), "Key");
        let i = AlloyAtom::new(int, i32::MAX);
        assert_eq!(t.viz_name(&i, true), "Int");
    }

    #[test]
    fn view_sets_label_numbering_and_projection() {
        let m = model();
        let xml = r#"<?xml version="1.0"?><alloy><view>
            <projection> <type name="Time"/> <type name="Nope"/> </projection>
            <defaultnode/>
            <node visible="no" label="K"><type name="Key"/></node>
            <node numberatoms="no"><type name="Time"/></node>
            </view></alloy>"#;
        let root = XmlNode::parse(xml).unwrap();
        let t = VizTheme::from_xml(&m, &root);
        let names: Vec<&str> = t.projected_types().iter().map(|x| x.name()).collect();
        assert_eq!(names, vec!["Time"]);
        let key = m.type_by_name("Key").unwrap().clone();
        assert_eq!(t.viz_name(&AlloyAtom::new(key, 2), true), "K2");
        // Time is projected, so it is missing from the projected model and its node entry is skipped
        assert!(t.current_model().type_by_name("Time").is_none());
    }

    #[test]
    fn string_atoms_keep_their_original_name_under_the_default_theme() {
        let m = model();
        let t = VizTheme::reset(&m);
        let a = AlloyAtom::with_original_name(AlloyType::string(), i32::MAX, "\":\"");
        assert_eq!(t.viz_name(&a, true), "\":\"");
        assert_eq!(t.viz_name(&AlloyAtom::new(AlloyType::int(), 7), true), "7");
    }

    #[test]
    fn use_original_names_wins() {
        let m = model();
        let root = XmlNode::parse(r#"<alloy><view useOriginalAtomNames="yes"/></alloy>"#).unwrap();
        let t = VizTheme::from_xml(&m, &root);
        let key = m.type_by_name("Key").unwrap().clone();
        assert_eq!(t.viz_name(&AlloyAtom::with_original_name(key, 1, "Key$1"), true), "Key$1");
    }
}
