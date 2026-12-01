//! Port of `edu.mit.csail.sdg.alloy4viz.StaticGraphMaker` (TASKS_GUI.md G2.3a): the node half of the
//! constructor for the default theme. `createNode` (labels from sets, shape/style/colour from the
//! theme, `atom2node`), `atomname`, and the node loop of the constructor.
//!
//! `produce` runs the constructor in Java's order: the edge loop (`createEdge`/`edgesAsArcs`) and the
//! relation legends, `edgesAsAttribute`, the merge of `attribs` into the node labels and the magic type
//! colours (`MagicColor.nodeColour`), the skolem colour, and the 6.2.0 "every atom is hidden" node
//! (`produceGraph`'s empty-graph message). The instance passed in must already be projected
//! (`StaticProjector.project`, done by the caller).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::util::JavaStr;

use crate::dot::{DotColor, DotDirection, DotPalette};
use crate::element::AlloyAtom;
use crate::graph::{Graph, Rgb, TextMetrics};
use crate::instance::AlloyInstance;
use crate::relation::{AlloyElement, AlloyRelation, AlloySet};
use crate::theme::{type_key, VizTheme};
use crate::tuple::AlloyTuple;

// Java: StaticGraphMaker.colorsClassic / colorsStandard / colorsMartha / colorsNeon / colorsColorBlind
const COLORS_CLASSIC: [Rgb; 6] = [(228, 26, 28), (166, 86, 40), (255, 127, 0), (77, 175, 74), (55, 126, 184), (152, 78, 163)];
const COLORS_STANDARD: [Rgb; 5] = [(227, 26, 28), (255, 127, 0), (200, 123, 122) /* Java 251*8/10, 154*8/10, 153*8/10 */, (51, 160, 44), (31, 120, 180)];
const COLORS_MARTHA: [Rgb; 5] = [(231, 138, 195), (252, 141, 98), (166, 216, 84), (102, 194, 165), (141, 160, 203)];
const COLORS_NEON: [Rgb; 6] = [(231, 41, 138), (217, 95, 2), (166, 118, 29), (102, 166, 30), (27, 158, 119), (117, 112, 179)];
const COLORS_COLOR_BLIND: [Rgb; 7] = [(119, 170, 221), (153, 221, 255), (187, 204, 51), (170, 170, 0), (238, 136, 102), (255, 170, 187), (221, 221, 221)];

// Java: StaticGraphMaker.getColors(palette) (any palette not listed is Neon)
fn palette_colors(pal: DotPalette) -> &'static [Rgb] {
    match pal {
        DotPalette::Classic => &COLORS_CLASSIC,
        DotPalette::Standard => &COLORS_STANDARD,
        DotPalette::Martha => &COLORS_MARTHA,
        DotPalette::TolLight => &COLORS_COLOR_BLIND,
        DotPalette::Neon => &COLORS_NEON,
    }
}

/// The state of `StaticGraphMaker` the node half reads and writes. `graph` is Java's `graph`
/// (created by `produceGraph` with `new Graph(view.getFontSize() / 12.0)`).
pub struct StaticGraphMaker<'a, M: TextMetrics> {
    pub graph: Graph<M>,
    view: &'a VizTheme,
    instance: &'a AlloyInstance,
    /// Java `atom2node` (a `LinkedHashMap` used only for lookups): atom -> node index.
    atom2node: BTreeMap<AlloyAtom, usize>,
    /// Java `attribs` (a `LinkedHashMap<GraphNode,TreeSet<String>>`): node index -> labels, in insertion order.
    attribs: Vec<(usize, BTreeSet<JavaStr>)>,
    /// Java `magicColor` for types (the node colour of atoms whose theme colour is MAGIC), by type name.
    type_colors: BTreeMap<String, Rgb>,
}

impl<'a, M: TextMetrics> StaticGraphMaker<'a, M> {
    // Java: StaticGraphMaker(Graph, AlloyInstance, VizState, AlloyProjection) field setup
    pub fn new(view: &'a VizTheme, instance: &'a AlloyInstance, default_scale: f64, metrics: M) -> Self {
        StaticGraphMaker {
            graph: Graph::new(default_scale, metrics),
            view,
            instance,
            atom2node: BTreeMap::new(),
            attribs: Vec::new(),
            type_colors: BTreeMap::new(),
        }
    }

    /// Java `StaticGraphMaker` constructor, first loop: one `createNode` per atom that is visible
    /// through one of its sets, or through its type when it has no set. Each node gets the magic
    /// colour of its type (`type_colors`, filled by `produce`).
    // Java: StaticGraphMaker constructor (atoms loop)
    pub fn create_all_nodes(&mut self) {
        let view = self.view;
        let inst = self.instance;
        let hide_skolem = view.hide_skolem;
        for atom in inst.all_atoms() {
            let magic = self.type_colors.get(atom.ty().name()).copied();
            let mut any = false;
            for s in inst.atom2sets(atom) {
                if !(hide_skolem && s.is_skolem) {
                    any = true;
                    if set_visible(view, s) && !set_hide_unconnected(view, s) {
                        self.create_node(atom, magic);
                        break;
                    }
                }
            }
            if !any {
                let ty = atom.ty();
                if type_visible(view, ty) && !type_hide_unconnected(view, ty) {
                    self.create_node(atom, magic);
                }
            }
        }
    }

    /// Java `createNode(hidePrivate, hideMeta, hideSkolem, atom, magicColor)`: the node of `atom`
    /// (created on first use); `None` when the atom is hidden.
    // Java: StaticGraphMaker.createNode
    pub fn create_node(&mut self, atom: &AlloyAtom, magic_color: Option<Rgb>) -> Option<usize> {
        let view = self.view;
        let inst = self.instance;
        if let Some(&idx) = self.atom2node.get(atom) {
            if view.node_color_for(atom, inst) == DotColor::Magic {
                if let Some(c) = magic_color {
                    self.graph.nodes[idx].color = c;
                }
            }
            return Some(idx);
        }
        let hide_private = view.hide_private;
        if (hide_private && atom.ty().is_private) || (view.hide_meta && atom.ty().is_meta) || !view.node_visible_for(atom, inst) {
            return None;
        }
        for set in inst.atom2sets(atom) {
            if hide_private && set.is_private {
                return None;
            }
        }
        // Make the node
        let color = view.node_color_for(atom, inst);
        let style = view.node_style_for(atom, inst);
        let shape = view.shape_for(atom, inst);
        let label = self.atomname(atom, false);
        let idx = self.graph.add_node(&atom.viz_name_no_theme(true), &[label.as_str()]);
        {
            let node = &mut self.graph.nodes[idx];
            node.shape = Some(shape);
            node.style = style;
            node.color = match magic_color {
                Some(c) if color == DotColor::Magic => c,
                _ => color.color(view.node_palette),
            };
        }
        // Get the label based on the sets and relations
        let show_label_by_default = view.show_as_label_map.get(None).copied().unwrap_or(true);
        let mut sets_label = String::new();
        for set in inst.atom2sets(atom) {
            let x = view.label_of_set(set);
            if x.is_empty() || (view.hide_skolem && set.is_skolem) {
                continue;
            }
            let show_label = view.show_as_label_map.get(Some(&AlloyElement::Set(set.clone()))).copied();
            if (show_label.is_none() && show_label_by_default) || show_label == Some(true) {
                if !sets_label.is_empty() {
                    sets_label.push_str(", ");
                }
                sets_label.push_str(&x);
            }
        }
        if !sets_label.is_empty() {
            let text = format!("({})", sets_label);
            self.attrib_set_mut(idx).insert(JavaStr(text));
        }
        self.atom2node.insert(atom.clone(), idx);
        Some(idx)
    }

    /// Java `atomname(atom, showSets)`: the atom's viz name, plus the sets shown as attributes
    /// (`label (attr, attr)`) when `show_sets` is set.
    // Java: StaticGraphMaker.atomname
    pub fn atomname(&self, atom: &AlloyAtom, show_sets: bool) -> String {
        let view = self.view;
        let label = view.viz_name(atom, view.number_resolve(atom.ty()));
        if !show_sets {
            return label;
        }
        let mut attr = String::new();
        let show_in_attr_by_default = view.show_as_attr_map.get(None).copied().unwrap_or(false);
        for set in self.instance.atom2sets(atom) {
            let x = view.label_of_set(set);
            if x.is_empty() {
                continue;
            }
            let show_as_attr = view.show_as_attr_map.get(Some(&AlloyElement::Set(set.clone()))).copied();
            if (show_as_attr.is_none() && show_in_attr_by_default) || show_as_attr == Some(true) {
                if !attr.is_empty() {
                    attr.push_str(", ");
                }
                attr.push_str(&x);
            }
        }
        if label.is_empty() {
            return if attr.is_empty() { String::new() } else { format!("({})", attr) };
        }
        if attr.is_empty() {
            label
        } else {
            format!("{} ({})", label, attr)
        }
    }

    /// Java `atom2node.get(atom)`.
    pub fn node_of(&self, atom: &AlloyAtom) -> Option<usize> {
        self.atom2node.get(atom).copied()
    }

    /// Java `attribs.put(node, new TreeSet)` on first use, then `list.add(...)`.
    // Java: StaticGraphMaker.createNode (attribs)
    fn attrib_set_mut(&mut self, idx: usize) -> &mut BTreeSet<JavaStr> {
        let pos = match self.attribs.iter().position(|(n, _)| *n == idx) {
            Some(p) => p,
            None => {
                self.attribs.push((idx, BTreeSet::new()));
                self.attribs.len() - 1
            }
        };
        &mut self.attribs[pos].1
    }

    /// Java `StaticGraphMaker` constructor in Java's order: the edge loop (it creates the nodes its
    /// tuples need), then `create_all_nodes`, the `attribute` relations and the `attribs` merge, then the
    /// relation legends. Magic node colours are G2.3d.
    // Java: StaticGraphMaker constructor (edge loop, then the legends)
    pub fn produce(&mut self) {
        let view = self.view;
        let inst = self.instance;
        let model = &inst.model;
        let hide_private = view.hide_private;
        let hide_skolem = view.hide_skolem;
        let palette = view.edge_palette;
        let colors = palette_colors(palette);
        let mut ci = 0usize;
        // Java `rels`: each relation with its edge count and legend colour (`magicColor`)
        let mut rels: Vec<(&AlloyRelation, usize, Rgb)> = Vec::new();
        for rel in model.relations() {
            let c = view.edge_color(rel);
            let cc = if c == DotColor::Magic { colors[ci] } else { c.color(palette) };
            let skip = (hide_private && rel.is_private) || (hide_skolem && rel.is_skolem);
            let count = if skip || !view.edge_visible(rel) { 0 } else { self.edges_as_arcs(rel, colors[ci]) };
            rels.push((rel, count, cc));
            if !skip && view.edge_visible(rel) && model.nonempty().contains(&AlloyElement::Relation(rel.clone())) {
                ci = (ci + 1) % colors.len();
            }
        }
        // Java: the type loop of the constructor, magic colour per type (node palette)
        let node_colors = palette_colors(view.node_palette);
        let mut nci = 0usize;
        for typ in model.types() {
            let c = view.node_color_map.resolve(&type_key(typ), model).copied().unwrap_or(DotColor::White);
            let cc = if c == DotColor::Magic { node_colors[nci] } else { c.color(palette) };
            self.type_colors.insert(typ.name().to_string(), cc);
            if !(hide_private && typ.is_private) && type_visible(view, typ) && model.nonempty().contains(&type_key(typ)) {
                nci = (nci + 1) % node_colors.len();
            }
        }
        self.create_all_nodes();
        // Java: the `attribute` relations, then the `attribs` merge into the node labels
        for rel in model.relations() {
            if !(hide_private && rel.is_private) && !(hide_skolem && rel.is_skolem) && view.attribute(rel) {
                self.edges_as_attribute(rel);
            }
        }
        let attribs = std::mem::take(&mut self.attribs);
        for (idx, set) in attribs {
            for s in set {
                self.graph.add_label(idx, &s.0);
            }
        }
        for (rel, count, cc) in rels {
            if count > 0 {
                self.graph.add_legend(rel, &format!("{}: {}", rel.name(), count), Some(cc));
            } else {
                self.graph.add_legend(rel, rel.name(), None);
            }
        }
        // Java: StaticGraphMaker.produceGraph (6.2.0 jar): no node at all -> one BOX node with the
        // "every atom is hidden" text (uuid "", white, SOLID). Only the jar's text, not the master source's.
        if self.graph.nodes.is_empty() {
            self.graph.add_node("", &["Due to your theme settings, every atom is hidden.", "Please click Theme and adjust your settings."]);
        }
    }

    /// Java `edgesAsAttribute`: each visible tuple of an `attribute` relation adds a line `label: B->C, D`
    /// (its atoms after the start atom, `atomname` with sets) to its start node's `attribs`.
    // Java: StaticGraphMaker.edgesAsAttribute
    fn edges_as_attribute(&mut self, rel: &AlloyRelation) {
        let inst = self.instance;
        let view = self.view;
        // Java `map`: a LinkedHashMap from start node to the joined attribute text
        let mut map: Vec<(usize, String)> = Vec::new();
        for tuple in inst.relation2tuples(rel) {
            // Java: null means the node is not shown, so it has no attributes
            let Some(start) = self.node_of(tuple.start()) else { continue };
            let atoms = tuple.atoms();
            let mut attr = String::new();
            for i in 1..atoms.len() {
                if i > 1 {
                    attr.push_str("->");
                }
                attr.push_str(&self.atomname(&atoms[i], true));
            }
            if attr.is_empty() {
                continue;
            }
            match map.iter().position(|(n, _)| *n == start) {
                Some(p) => {
                    if !map[p].1.is_empty() {
                        attr = format!("{}, {}", map[p].1, attr);
                    }
                    map[p].1 = attr;
                }
                None => map.push((start, attr)),
            }
        }
        for (node, attr) in map {
            let label = view.edge_label(rel);
            let attr = if label.is_empty() { attr } else { format!("{}: {}", label, attr) };
            self.attrib_set_mut(node).insert(JavaStr(attr));
        }
    }

    /// Java `edgesAsArcs`: one edge per visible tuple; with `mergeArrows`, a tuple and its reverse
    /// become one bidirectional edge. Returns the number of edges drawn (Java `count`).
    // Java: StaticGraphMaker.edgesAsArcs
    fn edges_as_arcs(&mut self, rel: &AlloyRelation, magic: Rgb) -> usize {
        let inst = self.instance;
        let tuples = inst.relation2tuples(rel);
        let mut count = 0;
        if !self.view.merge_arrows(rel) {
            for tuple in tuples {
                if self.create_edge(rel, tuple, false, magic) {
                    count += 1;
                }
            }
            return count;
        }
        let set: HashSet<AlloyTuple> = tuples.iter().cloned().collect();
        let mut ignore: HashSet<AlloyTuple> = HashSet::new();
        for tuple in tuples {
            if ignore.contains(tuple) {
                continue;
            }
            // A reverse tuple in the same relation that is not a self-edge becomes a <-> arrow
            let reverse = if tuple.arity() > 2 { None } else { Some(tuple.reverse()) };
            match reverse {
                Some(rev) if set.contains(&rev) && rev != *tuple => {
                    ignore.insert(rev);
                    if self.create_edge(rel, tuple, true, magic) {
                        count += 2;
                    }
                }
                _ => {
                    if self.create_edge(rel, tuple, false, magic) {
                        count += 1;
                    }
                }
            }
        }
        count
    }

    /// Java `createEdge`: the edge for one tuple, its end nodes created on demand. Returns false when
    /// an end is hidden (the edge is not drawn). The label of an arity>2 tuple lists the middle atoms.
    // Java: StaticGraphMaker.createEdge
    fn create_edge(&mut self, rel: &AlloyRelation, tuple: &AlloyTuple, bidirectional: bool, magic: Rgb) -> bool {
        let view = self.view;
        let inst = self.instance;
        for atom in [tuple.start(), tuple.end()] {
            if (view.hide_private && atom.ty().is_private) || (view.hide_meta && atom.ty().is_meta) || !view.node_visible_for(atom, inst) {
                return false;
            }
        }
        let start = self.create_node(tuple.start(), None);
        let end = self.create_node(tuple.end(), None);
        let (Some(start), Some(end)) = (start, end) else {
            return false;
        };
        let layout_back = view.layout_back(rel);
        let mut label = view.edge_label(rel);
        let atoms = tuple.atoms();
        if atoms.len() > 2 {
            let mut more = String::new();
            for (i, atom) in atoms.iter().enumerate().take(atoms.len() - 1).skip(1) {
                if i > 1 {
                    more.push_str(", ");
                }
                more.push_str(&self.atomname(atom, false));
            }
            if !label.is_empty() {
                label = format!("{} [{}]", label, more);
            }
        }
        let dir = if bidirectional {
            DotDirection::Both
        } else if layout_back {
            DotDirection::Back
        } else {
            DotDirection::Forward
        };
        let color = view.edge_color(rel);
        let rgb = if color == DotColor::Magic { magic } else { color.color(view.edge_palette) };
        let (from, to) = if layout_back { (end, start) } else { (start, end) };
        // Java: the uuid is the AlloyTuple itself, so its toString() is "<a, b>"
        let uuid = format!("<{}>", atoms.iter().map(|a| a.viz_name_no_theme(true)).collect::<Vec<_>>().join(", "));
        let group = rel.to_string_java();
        let idx = match self.graph.add_edge_full(
            from,
            to,
            &uuid,
            Some(&label),
            dir != DotDirection::Forward,
            dir != DotDirection::Back,
            Some(view.edge_style(rel)),
            Some(rgb),
            Some(&group),
        ) {
            Ok(i) => i,
            Err(_) => return false,
        };
        let weight = view.weight(rel);
        self.graph.edges[idx].weight = if weight < 1 {
            1
        } else if weight > 100 {
            10000
        } else {
            100 * weight
        };
        true
    }

    /// Consumes the maker and returns the graph built so far (labels from `attribs` already merged).
    pub fn into_graph(self) -> Graph<M> {
        self.graph
    }
}

// Java: VizState.nodeVisible.resolve(set) (sets have no super types, so only the null-key default applies)
fn set_visible(view: &VizTheme, s: &AlloySet) -> bool {
    view.node_visible_map.resolve(&AlloyElement::Set(s.clone()), view.current_model()).copied().unwrap_or(true)
}

// Java: VizState.hideUnconnected.resolve(set)
fn set_hide_unconnected(view: &VizTheme, s: &AlloySet) -> bool {
    view.hide_unconnected_map.resolve(&AlloyElement::Set(s.clone()), view.current_model()).copied().unwrap_or(false)
}

// Java: VizState.nodeVisible.resolve(type)
fn type_visible(view: &VizTheme, ty: &crate::element::AlloyType) -> bool {
    view.node_visible_map.resolve(&type_key(ty), view.current_model()).copied().unwrap_or(true)
}

// Java: VizState.hideUnconnected.resolve(type)
fn type_hide_unconnected(view: &VizTheme, ty: &crate::element::AlloyType) -> bool {
    view.hide_unconnected_map.resolve(&type_key(ty), view.current_model()).copied().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AlloyModel;
    use crate::element::AlloyType;
    use std::collections::{HashMap, HashSet};

    fn ty(name: &str) -> AlloyType {
        AlloyType::new(name, false, false, false, false, false, false, false)
    }

    fn instance(atoms: Vec<AlloyAtom>) -> AlloyInstance {
        let types = vec![AlloyType::univ(), AlloyType::int(), ty("Person")];
        let model = AlloyModel::new(&types, &[], &[], HashSet::new(), &HashMap::new());
        let a2s: Vec<(AlloyAtom, Vec<AlloySet>)> = atoms.into_iter().map(|a| (a, Vec::new())).collect();
        AlloyInstance::new("f.als", "run$1", model, a2s, Vec::new(), false, 1, -1)
    }

    #[test]
    fn default_theme_creates_one_node_per_atom() {
        let person = ty("Person");
        let inst = instance(vec![AlloyAtom::new(person.clone(), 0), AlloyAtom::new(person.clone(), 1)]);
        let view = VizTheme::reset(&inst.model);
        let mut maker = StaticGraphMaker::new(&view, &inst, 1.0, crate::graph::SyntheticMetrics);
        maker.create_all_nodes();
        let g = maker.into_graph();
        assert_eq!(g.nodes.len(), 2);
    }

    #[test]
    fn hidden_type_creates_no_node() {
        let person = ty("Person");
        let inst = instance(vec![AlloyAtom::new(person.clone(), 0)]);
        let mut view = VizTheme::reset(&inst.model);
        view.node_visible_map.put(Some(type_key(&person)), Some(false));
        let mut maker = StaticGraphMaker::new(&view, &inst, 1.0, crate::graph::SyntheticMetrics);
        maker.create_all_nodes();
        assert_eq!(maker.into_graph().nodes.len(), 0);
    }
}

#[cfg(test)]
mod edge_tests {
    use super::*;

    #[test]
    fn palette_colors_use_java_int_arithmetic() {
        // Java: new Color(200, 123, 122) /* Java 251*8/10, 154*8/10, 153*8/10 */ = (200, 123, 122)
        assert_eq!(palette_colors(DotPalette::Standard)[2], (200, 123, 122));
        assert_eq!(palette_colors(DotPalette::Classic).len(), 6);
        assert_eq!(palette_colors(DotPalette::TolLight).len(), 7);
        assert_eq!(palette_colors(DotPalette::Neon).len(), 6);
    }
}
