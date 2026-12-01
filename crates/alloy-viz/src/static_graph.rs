//! Port of `edu.mit.csail.sdg.alloy4viz.StaticGraphMaker` (TASKS_GUI.md G2.3a): the node half of the
//! constructor for the default theme. `createNode` (labels from sets, shape/style/colour from the
//! theme, `atom2node`), `atomname`, and the node loop of the constructor.
//!
//! Not ported yet (later G2.3 subtasks): `createEdge`/`edgesAsArcs` and the relation legends (G2.3b),
//! `edgesAsAttribute` and the merge of `attribs` into the node labels (G2.3c), the magic colours
//! (`magicColor` is passed as `None` everywhere, G2.3d), and `produceGraph`'s empty-graph messages.
//! The instance passed in must already be projected (`StaticProjector.project`, done by the caller).

use std::collections::{BTreeMap, BTreeSet};

use crate::dot::DotColor;
use crate::element::AlloyAtom;
use crate::graph::{Graph, Rgb, SyntheticMetrics};
use crate::instance::AlloyInstance;
use crate::relation::{AlloyElement, AlloySet};
use crate::theme::{type_key, VizTheme};

/// The state of `StaticGraphMaker` the node half reads and writes. `graph` is Java's `graph`
/// (created by `produceGraph` with `new Graph(view.getFontSize() / 12.0)`).
pub struct StaticGraphMaker<'a> {
    pub graph: Graph<SyntheticMetrics>,
    view: &'a VizTheme,
    instance: &'a AlloyInstance,
    /// Java `atom2node` (a `LinkedHashMap` used only for lookups): atom -> node index.
    atom2node: BTreeMap<AlloyAtom, usize>,
    /// Java `attribs` (a `LinkedHashMap<GraphNode,TreeSet<String>>`): node index -> labels, in insertion order.
    attribs: Vec<(usize, BTreeSet<String>)>,
}

impl<'a> StaticGraphMaker<'a> {
    // Java: StaticGraphMaker(Graph, AlloyInstance, VizState, AlloyProjection) field setup
    pub fn new(view: &'a VizTheme, instance: &'a AlloyInstance, default_scale: f64) -> Self {
        StaticGraphMaker {
            graph: Graph::new(default_scale, SyntheticMetrics),
            view,
            instance,
            atom2node: BTreeMap::new(),
            attribs: Vec::new(),
        }
    }

    /// Java `StaticGraphMaker` constructor, first loop: one `createNode` per atom that is visible
    /// through one of its sets, or through its type when it has no set. Magic colours are not
    /// computed yet, so every node uses its theme colour.
    // Java: StaticGraphMaker constructor (atoms loop)
    pub fn create_all_nodes(&mut self) {
        let view = self.view;
        let inst = self.instance;
        let hide_skolem = view.hide_skolem;
        for atom in inst.all_atoms() {
            let mut any = false;
            for s in inst.atom2sets(atom) {
                if !(hide_skolem && s.is_skolem) {
                    any = true;
                    if set_visible(view, s) && !set_hide_unconnected(view, s) {
                        self.create_node(atom, None);
                        break;
                    }
                }
            }
            if !any {
                let ty = atom.ty();
                if type_visible(view, ty) && !type_hide_unconnected(view, ty) {
                    self.create_node(atom, None);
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
            node.shape = shape;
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
            self.attrib_set_mut(idx).insert(text);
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
    fn attrib_set_mut(&mut self, idx: usize) -> &mut BTreeSet<String> {
        let pos = match self.attribs.iter().position(|(n, _)| *n == idx) {
            Some(p) => p,
            None => {
                self.attribs.push((idx, BTreeSet::new()));
                self.attribs.len() - 1
            }
        };
        &mut self.attribs[pos].1
    }

    /// Consumes the maker and returns the graph built so far (labels from `attribs` not yet merged).
    pub fn into_graph(self) -> Graph<SyntheticMetrics> {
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
        let mut maker = StaticGraphMaker::new(&view, &inst, 1.0);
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
        let mut maker = StaticGraphMaker::new(&view, &inst, 1.0);
        maker.create_all_nodes();
        assert_eq!(maker.into_graph().nodes.len(), 0);
    }
}
