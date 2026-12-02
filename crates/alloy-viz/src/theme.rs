//! Port of the model-level part of `edu.mit.csail.sdg.alloy4viz.VizState` (the theme: projection,
//! `useOriginalName`, `hidePrivate` / `hideMeta` / `hideSkolem`, type labels, `numberatoms`) and of the
//! XML side of `StaticThemeReaderWriter.readAlloy` / `parseView` for exactly those keys.
//!
//! Not ported yet (graph level, see TASKS_GUI.md G1.6b / G2): set and relation entries of a theme, node and
//! edge colours, shapes, styles, visibility, weights and palettes, and the font size. None of them reach the
//! `model` section, so the model level is complete without them.

use std::collections::HashMap;

use crate::dot::{DotColor, DotPalette, DotShape, DotStyle};
use crate::element::{AlloyAtom, AlloyType};
use crate::instance::AlloyInstance;
use crate::model::AlloyModel;
use crate::projection::{can_project, project_model};
use crate::relation::{AlloyElement, AlloyRelation, AlloySet};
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
    /// Java `MMap<DotColor> nodeColor` (types, sets and the null key).
    pub node_color_map: MMap<DotColor>,
    /// Java `MMap<DotStyle> nodeStyle`.
    pub node_style_map: MMap<DotStyle>,
    /// Java `MMap<DotShape> shape`.
    pub shape_map: MMap<DotShape>,
    /// Java `MMap<Boolean> nodeVisible` (types and sets; a type entry is Java's `null` when absent).
    pub node_visible_map: MMap<bool>,
    /// Java `MMap<Boolean> hideUnconnected`.
    pub hide_unconnected_map: MMap<bool>,
    /// Java `MMap<Boolean> showAsLabel`.
    pub show_as_label_map: MMap<bool>,
    /// Java `MMap<Boolean> showAsAttr`.
    pub show_as_attr_map: MMap<bool>,
    /// Java `nodePalette` (`VizState.resetTheme` sets CLASSIC; theme files are not read for it yet).
    pub node_palette: DotPalette,
    /// Java `MMap<DotColor> edgeColor` (relations; the null key is MAGIC).
    pub edge_color_map: MMap<DotColor>,
    /// Java `MMap<DotStyle> edgeStyle`.
    pub edge_style_map: MMap<DotStyle>,
    /// Java `MMap<Boolean> edgeVisible`.
    pub edge_visible_map: MMap<bool>,
    /// Java `MMap<Boolean> layoutBack`.
    pub layout_back_map: MMap<bool>,
    /// Java `MMap<Boolean> mergeArrows`.
    pub merge_arrows_map: MMap<bool>,
    /// Java `MMap<Boolean> attribute` (relations drawn as node attributes).
    pub attribute_map: MMap<bool>,
    /// Java `MInt weight`: no parent resolution, and a missing entry is 0.
    weight: HashMap<AlloyRelation, i32>,
    /// Java `MString label` for relations: a missing entry is the relation's name (trimmed).
    edge_label: HashMap<AlloyRelation, String>,
    /// Java `label` entries whose key is a set (`MString` over `AlloyElement`); missing means the set's name.
    set_label: HashMap<AlloySet, String>,
    /// Java `edgePalette` (CLASSIC from `resetTheme`).
    pub edge_palette: DotPalette,
    /// Java `VizState.fontSize` (12 by default; `StaticGraphMaker` uses `fontSize / 12.0` as the scale).
    pub font_size: i32,
}

/// Java `VizState.MMap<T>`: a map from elements (and the null key, the default for everything) to a
/// value, where a missing or `null` entry means "inherit". Only lookups are done, never iteration.
/// One map per element kind (an `AlloyElement` key equals another only within its kind), so lookups
/// borrow the element instead of building an owned key.
// Java: VizState.MMap
#[derive(Clone, Debug)]
pub struct MMap<T> {
    null: Option<T>,
    types: HashMap<AlloyType, T>,
    sets: HashMap<AlloySet, T>,
    rels: HashMap<AlloyRelation, T>,
}

impl<T> MMap<T> {
    // Java: new MMap() (the map starts empty)
    fn new() -> Self {
        MMap { null: None, types: HashMap::new(), sets: HashMap::new(), rels: HashMap::new() }
    }

    /// Java `MMap.get(obj)`: the value stored for exactly `obj` (`None` = Java `null`).
    // Java: VizState.MMap.get
    pub fn get(&self, obj: Option<&AlloyElement>) -> Option<&T> {
        match obj {
            None => self.null.as_ref(),
            Some(AlloyElement::Type(t)) => self.types.get(t),
            Some(AlloyElement::Set(s)) => self.sets.get(s),
            Some(AlloyElement::Relation(r)) => self.rels.get(r),
        }
    }

    /// `get(Some(&AlloyElement::Set(set)))` without building the element.
    pub fn get_set(&self, set: &AlloySet) -> Option<&T> {
        self.sets.get(set)
    }

    /// Java `MMap.put(obj, value)`: `None` stores Java `null` ("inherit"), `put(null, null)` is a no-op.
    // Java: VizState.MMap.put
    pub fn put(&mut self, obj: Option<AlloyElement>, value: Option<T>) {
        match (obj, value) {
            (None, None) => {}
            (None, Some(v)) => self.null = Some(v),
            (Some(AlloyElement::Type(t)), Some(v)) => {
                self.types.insert(t, v);
            }
            (Some(AlloyElement::Set(s)), Some(v)) => {
                self.sets.insert(s, v);
            }
            (Some(AlloyElement::Relation(r)), Some(v)) => {
                self.rels.insert(r, v);
            }
            (Some(AlloyElement::Type(t)), None) => {
                self.types.remove(&t);
            }
            (Some(AlloyElement::Set(s)), None) => {
                self.sets.remove(&s);
            }
            (Some(AlloyElement::Relation(r)), None) => {
                self.rels.remove(&r);
            }
        }
    }

    /// Java `MMap.resolve(obj)`: walks from `obj` up through its parents (`parent`, over the projected
    /// `model`) and returns the first value found; the null key ends the walk. Java loops forever when
    /// the null key is absent; here that case returns `None` instead.
    // Java: VizState.MMap.resolve
    pub fn resolve(&self, obj: &AlloyElement, model: &AlloyModel) -> Option<&T> {
        match obj {
            AlloyElement::Type(t) => self.resolve_type(t, model),
            AlloyElement::Set(s) => self.resolve_set(s, model),
            AlloyElement::Relation(r) => self.resolve_rel(r),
        }
    }

    /// `resolve` of a set: the set, then its type's chain (Java `VizState.parent`: a set's parent is its type).
    pub fn resolve_set(&self, s: &AlloySet, model: &AlloyModel) -> Option<&T> {
        match self.sets.get(s) {
            Some(v) => Some(v),
            None => self.resolve_type(s.ty(), model),
        }
    }

    /// `resolve` of a type: the type, its super types up to univ, then the null key.
    pub fn resolve_type(&self, t: &AlloyType, model: &AlloyModel) -> Option<&T> {
        if let Some(v) = self.types.get(t) {
            return Some(v);
        }
        let mut cur = model.get_super_type(t);
        while let Some(c) = cur {
            if let Some(v) = self.types.get(&c) {
                return Some(v);
            }
            cur = model.get_super_type(&c);
        }
        self.null.as_ref()
    }

    /// `resolve` of a relation: the relation, then the null key (relations have no parent).
    pub fn resolve_rel(&self, r: &AlloyRelation) -> Option<&T> {
        self.rels.get(r).or(self.null.as_ref())
    }
}

/// The map key for a relation (Java: the `AlloyRelation` itself is an `AlloyElement`).
fn rel_key(rel: &AlloyRelation) -> AlloyElement {
    AlloyElement::Relation(rel.clone())
}

/// The map key for a type (Java: the `AlloyType` itself is an `AlloyElement`).
pub(crate) fn type_key(ty: &AlloyType) -> AlloyElement {
    AlloyElement::Type(ty.clone())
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
        // Java: resetTheme's node maps (null keys first, then the Int / seq/Int and meta-model defaults)
        let mut node_color_map = MMap::new();
        node_color_map.put(None, Some(DotColor::White));
        let mut node_style_map = MMap::new();
        node_style_map.put(None, Some(DotStyle::Solid));
        let mut shape_map = MMap::new();
        shape_map.put(None, Some(DotShape::Ellipse));
        let mut node_visible_map = MMap::new();
        node_visible_map.put(None, Some(true));
        let mut hide_unconnected_map = MMap::new();
        hide_unconnected_map.put(None, Some(false));
        let mut show_as_attr_map = MMap::new();
        show_as_attr_map.put(None, Some(false));
        let mut show_as_label_map = MMap::new();
        show_as_label_map.put(None, Some(true));
        // Java: "nice defaults" for the Int and seq/Int types
        hide_unconnected_map.put(Some(type_key(&AlloyType::int())), Some(true));
        hide_unconnected_map.put(Some(type_key(&AlloyType::seq_int())), Some(true));
        // Java: meta-model defaults (unconditional in resetTheme, so they override the null keys above)
        let set_ty = AlloyType::set();
        let var = AlloySet::meta("var");
        shape_map.put(None, Some(DotShape::Box));
        node_color_map.put(None, Some(DotColor::Yellow));
        node_style_map.put(Some(AlloyElement::Set(var.clone())), Some(DotStyle::Dashed));
        shape_map.put(Some(type_key(&set_ty)), Some(DotShape::Ellipse));
        node_color_map.put(Some(type_key(&set_ty)), Some(DotColor::Blue));
        // Java: resetTheme's edge maps (null keys, then the meta-model relations)
        let mut edge_color_map = MMap::new();
        edge_color_map.put(None, Some(DotColor::Magic));
        let mut edge_style_map = MMap::new();
        edge_style_map.put(None, Some(DotStyle::Solid));
        let mut edge_visible_map = MMap::new();
        edge_visible_map.put(None, Some(true));
        let mut layout_back_map = MMap::new();
        layout_back_map.put(None, Some(false));
        let mut merge_arrows_map = MMap::new();
        merge_arrows_map.put(None, Some(true));
        let mut attribute_map = MMap::new();
        attribute_map.put(None, Some(false));
        let mut weight = HashMap::new();
        for rel in [AlloyRelation::extends(), AlloyRelation::member(), AlloyRelation::in_rel(), AlloyRelation::eq_rel()] {
            edge_color_map.put(Some(rel_key(&rel)), Some(DotColor::Black));
            layout_back_map.put(Some(rel_key(&rel)), Some(true));
            weight.insert(rel, 100);
        }
        // Java: "there are no sub-relations, must be done manually": var relations are dashed
        for rel in original.relations() {
            if rel.is_var {
                edge_style_map.put(Some(rel_key(rel)), Some(DotStyle::Dashed));
            }
        }
        VizTheme {
            use_original_names: false,
            hide_private: true,
            hide_meta: true,
            hide_skolem: false,
            projected: Vec::new(),
            current: original.clone(),
            label,
            // Java: resetTheme `number.put(sigint, true)` and `number.put(seqidx, true)`
            number: HashMap::from([("Int".to_string(), true), ("seq/Int".to_string(), true)]),
            number_default: true,
            node_color_map,
            node_style_map,
            shape_map,
            node_visible_map,
            hide_unconnected_map,
            show_as_label_map,
            show_as_attr_map,
            node_palette: DotPalette::Classic,
            edge_color_map,
            edge_style_map,
            edge_visible_map,
            layout_back_map,
            merge_arrows_map,
            attribute_map,
            weight,
            edge_label: HashMap::new(),
            set_label: HashMap::new(),
            edge_palette: DotPalette::Classic,
            font_size: 12,
        }
    }

    /// Java `VizState.setFontSize(n)`: the new size is ignored when it equals the current one, and
    /// once the size is 0 (or negative) it can no longer change.
    // Java: VizState.setFontSize
    pub fn set_font_size(&mut self, n: i32) {
        if self.font_size != n && self.font_size > 0 {
            self.font_size = n;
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
        self.node_visible_map.get(Some(&type_key(ty))).copied()
    }

    /// Java `nodeVisible.put(type, v)`; `None` stores Java `null` (inherit).
    // Java: VizState.nodeVisible (types)
    pub fn set_node_visible(&mut self, ty: &AlloyType, v: Option<bool>) {
        self.node_visible_map.put(Some(type_key(ty)), v);
    }

    /// Java `VizState.nodeColor(AlloyAtom, AlloyInstance)`: the first set of the atom that has a colour
    /// (skolem sets skipped under `hideSkolem`), else the colour resolved for the atom's type.
    // Java: VizState.nodeColor
    pub fn node_color_for(&self, atom: &AlloyAtom, inst: &AlloyInstance) -> DotColor {
        for s in inst.atom2sets(atom) {
            if let Some(v) = self.node_color_map.get_set(s) {
                if !(self.hide_skolem && s.is_skolem) {
                    return *v;
                }
            }
        }
        // The null key is always set by `reset`, so the fallback is never used.
        self.node_color_map.resolve_type(atom.ty(), &self.current).copied().unwrap_or(DotColor::White)
    }

    /// Java `VizState.applyDefaultVar()`: a var type or var set is dashed unless its style is set
    /// (a var type whose supertype is var or styled inherits instead). Run on the copy that
    /// `produceGraph` draws from (Java `new VizState(old)` calls it), never on the saved theme.
    // Java: VizState.applyDefaultVar
    pub fn apply_default_var(&mut self) {
        let model = self.current.clone();
        for ty in model.types() {
            let key = type_key(ty);
            if self.node_style_map.get(Some(&key)).is_none() && ty.is_var {
                let sup = model.get_super_type(ty);
                let sup_var = sup.as_ref().is_some_and(|s| s.is_var);
                let sup_styled = sup.as_ref().is_some_and(|s| self.node_style_map.get(Some(&type_key(s))).is_some());
                if !(sup_var || sup_styled) {
                    self.node_style_map.put(Some(key), Some(DotStyle::Dashed));
                }
            }
        }
        for rel in model.relations() {
            let key = rel_key(rel);
            if self.edge_style_map.get(Some(&key)).is_none() && rel.is_var {
                self.edge_style_map.put(Some(key), Some(DotStyle::Dashed));
            }
        }
        for set in model.sets() {
            let key = AlloyElement::Set(set.clone());
            let ty_key = type_key(set.ty());
            if self.node_style_map.get(Some(&key)).is_none() && set.is_var {
                let ty = set.ty();
                if !(ty.is_var || self.node_style_map.get(Some(&ty_key)).is_some()) {
                    self.node_style_map.put(Some(key), Some(DotStyle::Dashed));
                }
            }
        }
    }

    /// Java `VizState.nodeStyle(AlloyAtom, AlloyInstance)`; same walk as `node_color_for`.
    // Java: VizState.nodeStyle
    pub fn node_style_for(&self, atom: &AlloyAtom, inst: &AlloyInstance) -> DotStyle {
        for s in inst.atom2sets(atom) {
            if let Some(v) = self.node_style_map.get_set(s) {
                if !(self.hide_skolem && s.is_skolem) {
                    return *v;
                }
            }
        }
        self.node_style_map.resolve_type(atom.ty(), &self.current).copied().unwrap_or(DotStyle::Solid)
    }

    /// Java `VizState.shape(AlloyAtom, AlloyInstance)`; same walk as `node_color_for`.
    // Java: VizState.shape
    pub fn shape_for(&self, atom: &AlloyAtom, inst: &AlloyInstance) -> DotShape {
        for s in inst.atom2sets(atom) {
            if let Some(v) = self.shape_map.get_set(s) {
                if !(self.hide_skolem && s.is_skolem) {
                    return *v;
                }
            }
        }
        self.shape_map.resolve_type(atom.ty(), &self.current).copied().unwrap_or(DotShape::Ellipse)
    }

    /// Java `VizState.nodeVisible(AlloyAtom, AlloyInstance)`: an atom in one or more (non-skolem-hidden)
    /// sets is visible if one of those sets resolves to visible; an atom in no set uses its type.
    // Java: VizState.nodeVisible(AlloyAtom, AlloyInstance)
    pub fn node_visible_for(&self, atom: &AlloyAtom, inst: &AlloyInstance) -> bool {
        let mut any = false;
        for s in inst.atom2sets(atom) {
            if !(self.hide_skolem && s.is_skolem) {
                any = true;
                if self.node_visible_map.resolve_set(s, &self.current).copied().unwrap_or(true) {
                    return true;
                }
            }
        }
        if any {
            return false;
        }
        self.node_visible_map.resolve_type(atom.ty(), &self.current).copied().unwrap_or(true)
    }

    // Java: VizState.edgeColor.resolve(rel) (relations have no parent, so the null key applies)
    pub fn edge_color(&self, rel: &AlloyRelation) -> DotColor {
        self.edge_color_map.resolve_rel(rel).copied().unwrap_or(DotColor::Magic)
    }

    // Java: VizState.edgeStyle.resolve(rel)
    pub fn edge_style(&self, rel: &AlloyRelation) -> DotStyle {
        self.edge_style_map.resolve_rel(rel).copied().unwrap_or(DotStyle::Solid)
    }

    // Java: VizState.edgeVisible.resolve(rel)
    pub fn edge_visible(&self, rel: &AlloyRelation) -> bool {
        self.edge_visible_map.resolve_rel(rel).copied().unwrap_or(true)
    }

    // Java: VizState.layoutBack.resolve(rel)
    pub fn layout_back(&self, rel: &AlloyRelation) -> bool {
        self.layout_back_map.resolve_rel(rel).copied().unwrap_or(false)
    }

    // Java: VizState.mergeArrows.resolve(rel)
    pub fn merge_arrows(&self, rel: &AlloyRelation) -> bool {
        self.merge_arrows_map.resolve_rel(rel).copied().unwrap_or(true)
    }

    // Java: VizState.attribute.resolve(rel)
    pub fn attribute(&self, rel: &AlloyRelation) -> bool {
        self.attribute_map.resolve_rel(rel).copied().unwrap_or(false)
    }

    // Java: VizState.weight.get(rel) (`MInt.get`: 0 when absent)
    pub fn weight(&self, rel: &AlloyRelation) -> i32 {
        self.weight.get(rel).copied().unwrap_or(0)
    }

    // Java: VizState.label.get(rel) for a relation (`MString.get`: the trimmed name when absent)
    pub fn edge_label(&self, rel: &AlloyRelation) -> String {
        self.edge_label.get(rel).cloned().unwrap_or_else(|| rel.name().trim().to_string())
    }

    /// Java `label.put(relation, v)` on the label map (relation keys).
    // Java: VizState.label (MString.put, AlloyRelation key)
    pub fn set_edge_label(&mut self, rel: &AlloyRelation, value: String) {
        self.edge_label.insert(rel.clone(), value);
    }

    /// Java `VizState.label.get(set)` for a set: `MString.get` default, the set's name trimmed.
    /// Set entries of `<set>` theme elements are not parsed yet (TASKS_GUI.md G1.6b).
    // Java: VizState.label (MString.get)
    pub fn label_of_set(&self, set: &AlloySet) -> String {
        match self.set_label.get(set) {
            Some(s) => s.clone(),
            None => set.name().trim().to_string(),
        }
    }

    /// Java `label.put(set, v)` on the label map (set keys).
    // Java: VizState.label (MString.put, AlloySet key)
    pub fn put_set_label(&mut self, set: &AlloySet, value: String) {
        self.set_label.insert(set.clone(), value);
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
        // Java: parseView -> now.setNodePalette(parseDotPalette(x, "nodetheme")); a null parse is ignored
        // by VizState.setNodePalette, so only a known palette name changes the value.
        if has(x, "nodetheme") {
            if let Some(p) = DotPalette::parse(x.get_attribute("nodetheme")) {
                self.node_palette = p;
            }
        }
        if has(x, "edgetheme") {
            if let Some(p) = DotPalette::parse(x.get_attribute("edgetheme")) {
                self.edge_palette = p;
            }
        }
        // Java: now.setFontSize(getint(x, "fontsize")); getint gives 0 for a malformed value
        if has(x, "fontsize") {
            self.set_font_size(get_int(x, "fontsize"));
        }
        for xml in x.children() {
            if xml.is("defaultnode") {
                self.parse_node_viz(xml, None);
            } else if xml.is("defaultedge") {
                self.parse_edge_viz(xml, None);
            } else if xml.is("node") {
                // Java: every <type> child, then every <set> child, of <node>
                for sub in xml.children_of("type") {
                    if let Some(t) = self.parse_alloy_type(sub) {
                        self.parse_node_viz(xml, Some(AlloyElement::Type(t)));
                    }
                }
                for sub in xml.children_of("set") {
                    if let Some(s) = self.parse_alloy_set(sub) {
                        self.parse_node_viz(xml, Some(AlloyElement::Set(s)));
                    }
                }
            } else if xml.is("edge") {
                for sub in xml.children_of("relation") {
                    if let Some(r) = self.parse_alloy_relation(sub) {
                        self.parse_edge_viz(xml, Some(r));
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

    /// Java `StaticThemeReaderWriter.parseAlloySet`: `<set name type/>`, looked up in the projected model.
    // Java: StaticThemeReaderWriter.parseAlloySet
    fn parse_alloy_set(&self, x: &XmlNode) -> Option<AlloySet> {
        if !x.is("set") {
            return None;
        }
        let name = x.get_attribute("name");
        let ty = x.get_attribute("type");
        if name.is_empty() || ty.is_empty() {
            return None;
        }
        let t = self.current.type_by_name(ty)?;
        self.current.has_set(name, t).cloned()
    }

    /// Java `StaticThemeReaderWriter.parseAlloyRelation`: `<relation name><type/>...</relation>` (2 or more columns).
    // Java: StaticThemeReaderWriter.parseAlloyRelation
    fn parse_alloy_relation(&self, x: &XmlNode) -> Option<AlloyRelation> {
        if !x.is("relation") {
            return None;
        }
        let name = x.get_attribute("name");
        if name.is_empty() {
            return None;
        }
        let mut types = Vec::new();
        for sub in x.children_of("type") {
            let tn = sub.get_attribute("name");
            if tn.is_empty() {
                return None;
            }
            types.push(self.current.type_by_name(tn)?.clone());
        }
        if types.len() < 2 {
            return None;
        }
        self.current.has_relation(name, &types).cloned()
    }

    /// Java `StaticThemeReaderWriter.parseNodeViz` for a node element: `None` is the default node (Java `null`),
    /// otherwise a type or a set. A missing or malformed value stores Java `null` ("inherit") in the map.
    // Java: StaticThemeReaderWriter.parseNodeViz
    fn parse_node_viz(&mut self, xml: &XmlNode, target: Option<AlloyElement>) {
        if has(xml, "visible") {
            self.node_visible_map.put(target.clone(), get_bool(xml, "visible"));
        }
        if has(xml, "hideunconnected") {
            self.hide_unconnected_map.put(target.clone(), get_bool(xml, "hideunconnected"));
        }
        // Java: showlabel / showinattr apply to the default node and to sets only
        if matches!(target, None | Some(AlloyElement::Set(_))) {
            if has(xml, "showlabel") {
                self.show_as_label_map.put(target.clone(), get_bool(xml, "showlabel"));
            }
            if has(xml, "showinattr") {
                self.show_as_attr_map.put(target.clone(), get_bool(xml, "showinattr"));
            }
        }
        // Java: numberatoms applies to the default node and to types only
        if has(xml, "numberatoms") && matches!(target, None | Some(AlloyElement::Type(_))) {
            match (&target, get_bool(xml, "numberatoms")) {
                // Java: put(t, null) stores an "inherit" entry, which resolves like no entry
                (Some(AlloyElement::Type(t)), None) => {
                    self.number.remove(t.name());
                }
                (Some(AlloyElement::Type(t)), Some(b)) => {
                    self.number.insert(t.name().to_string(), b);
                }
                (None, Some(b)) => self.number_default = b,
                // Java: put(null, null) is a no-op
                _ => {}
            }
        }
        if has(xml, "style") {
            self.node_style_map.put(target.clone(), DotStyle::parse(xml.get_attribute("style")));
        }
        if has(xml, "color") {
            self.node_color_map.put(target.clone(), DotColor::parse(xml.get_attribute("color")));
        }
        if has(xml, "shape") {
            self.shape_map.put(target.clone(), DotShape::parse(xml.get_attribute("shape")));
        }
        // Java: label.put(x, value) for types and sets (the default node's label is never read)
        if has(xml, "label") {
            let v = xml.get_attribute("label");
            match &target {
                Some(AlloyElement::Type(t)) => {
                    // Java: MString.put stores null (inherit) when the value equals the element's name
                    if v == t.name() {
                        self.label.remove(t.name());
                    } else {
                        self.label.insert(t.name().to_string(), v.to_string());
                    }
                }
                Some(AlloyElement::Set(s)) => {
                    if v == s.name() {
                        self.set_label.remove(s);
                    } else {
                        self.set_label.insert(s.clone(), v.to_string());
                    }
                }
                _ => {}
            }
        }
    }

    /// Java `StaticThemeReaderWriter.parseEdgeViz`: `None` is the default edge, otherwise a relation.
    /// `constraint` is not stored (no graph consumer reads it in `StaticGraphMaker`).
    // Java: StaticThemeReaderWriter.parseEdgeViz
    fn parse_edge_viz(&mut self, xml: &XmlNode, rel: Option<AlloyRelation>) {
        let key = rel.as_ref().map(rel_key);
        if has(xml, "visible") {
            self.edge_visible_map.put(key.clone(), get_bool(xml, "visible"));
        }
        if has(xml, "attribute") {
            self.attribute_map.put(key.clone(), get_bool(xml, "attribute"));
        }
        if has(xml, "merge") {
            self.merge_arrows_map.put(key.clone(), get_bool(xml, "merge"));
        }
        if has(xml, "layout") {
            self.layout_back_map.put(key.clone(), get_bool(xml, "layout"));
        }
        if has(xml, "style") {
            self.edge_style_map.put(key.clone(), DotStyle::parse(xml.get_attribute("style")));
        }
        if has(xml, "color") {
            self.edge_color_map.put(key.clone(), DotColor::parse(xml.get_attribute("color")));
        }
        // Java: MInt.put clamps negatives to 0 and getint gives 0 for a malformed value.
        // The null key is never read by MInt.get, so a default edge's weight is dropped.
        if has(xml, "weight") {
            if let Some(r) = &rel {
                let v = xml.get_attribute("weight").parse::<i32>().unwrap_or(0).max(0);
                self.weight.insert(r.clone(), v);
            }
        }
        if has(xml, "label") {
            if let Some(r) = &rel {
                let v = xml.get_attribute("label");
                // Java: MString.put stores null (inherit) when the value equals the relation's name
                if v == r.name() {
                    self.edge_label.remove(r);
                } else {
                    self.edge_label.insert(r.clone(), v.to_string());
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

/// Java `StaticThemeReaderWriter.getint`: `Integer.parseInt` of the attribute, 0 when malformed.
// Java: StaticThemeReaderWriter.getint
fn get_int(x: &XmlNode, attr: &str) -> i32 {
    x.get_attribute(attr).parse::<i32>().unwrap_or(0)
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

    #[test]
    fn font_size_follows_java_set_font_size() {
        let m = model();
        let t = |xml: &str| VizTheme::from_xml(&m, &XmlNode::parse(xml).unwrap()).font_size;
        assert_eq!(t(r#"<alloy><view/></alloy>"#), 12);
        assert_eq!(t(r#"<alloy><view fontsize="24"/></alloy>"#), 24);
        // Java getint: a malformed value is 0, and VizState.setFontSize(0) then freezes the size
        assert_eq!(t(r#"<alloy><view fontsize="abc"/></alloy>"#), 0);
        assert_eq!(t(r#"<alloy><view fontsize="0"/></alloy>"#), 0);
        let mut th = VizTheme::reset(&m);
        th.set_font_size(0);
        th.set_font_size(30);
        assert_eq!(th.font_size, 0);
    }

    #[test]
    fn node_map_defaults_follow_reset_theme() {
        let m = model();
        let t = VizTheme::reset(&m);
        let key = m.type_by_name("Key").unwrap().clone();
        let key_e = AlloyElement::Type(key.clone());
        // Java resetTheme: the meta-model shape null key (BOX) overrides ELLIPSE; colour null key YELLOW
        assert_eq!(t.shape_map.resolve(&key_e, t.current_model()), Some(&DotShape::Box));
        assert_eq!(t.node_color_map.resolve(&key_e, t.current_model()), Some(&DotColor::Yellow));
        assert_eq!(t.node_style_map.resolve(&key_e, t.current_model()), Some(&DotStyle::Solid));
        assert_eq!(t.node_visible_map.resolve(&key_e, t.current_model()), Some(&true));
        assert_eq!(t.show_as_label_map.resolve(&key_e, t.current_model()), Some(&true));
        assert_eq!(t.show_as_attr_map.resolve(&key_e, t.current_model()), Some(&false));
        // Int and seq/Int hide unconnected atoms; user types do not
        assert_eq!(t.hide_unconnected_map.get(Some(&type_key(&AlloyType::int()))), Some(&true));
        assert_eq!(t.hide_unconnected_map.resolve(&key_e, t.current_model()), Some(&false));
        // the meta set `set` is blue, and the meta set `var` dashed
        let set_e = AlloyElement::Type(AlloyType::set());
        assert_eq!(t.node_color_map.get(Some(&set_e)), Some(&DotColor::Blue));
        assert_eq!(t.node_style_map.get(Some(&AlloyElement::Set(AlloySet::meta("var")))), Some(&DotStyle::Dashed));
    }

    #[test]
    fn mmap_put_none_inherits_and_null_null_is_noop() {
        let m = model();
        let mut t = VizTheme::reset(&m);
        let key = m.type_by_name("Key").unwrap().clone();
        t.set_node_visible(&key, Some(false));
        assert_eq!(t.node_visible(&key), Some(false));
        // Java put(key, null) stores "inherit": get is null, resolve falls back to the null key
        t.set_node_visible(&key, None);
        assert_eq!(t.node_visible(&key), None);
        assert_eq!(t.node_visible_map.resolve(&type_key(&key), &m), Some(&true));
        // Java put(null, null) is a no-op: the null key survives
        t.node_visible_map.put(None, None);
        assert_eq!(t.node_visible_map.get(None), Some(&true));
    }
}
