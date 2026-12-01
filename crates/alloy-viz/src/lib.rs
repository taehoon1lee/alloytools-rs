//! Alloy visualizer model and graph layout: port of `edu.mit.csail.sdg.{alloy4viz,alloy4graph}`.
//!
//! Std only, and UI-free: text measurement enters through a trait (see `TASKS_GUI.md`), so
//! the same crate serves the harness, the Tauri backend and a future WASM build.

pub mod arrowhead;
pub mod atoms;
pub mod avail;
pub mod bound;
pub mod bounds;
pub mod curve;
pub mod dot;
pub mod dot_export;
pub mod draw;
pub mod edge_draw;
pub mod edgepath;
pub mod graph;
pub mod graph_draw;
pub mod layout;
pub mod element;
pub mod instance;
pub mod instance_reader;
pub mod label;
pub mod magic;
pub mod meta_reader;
pub mod node_draw;
pub mod outline;
pub mod pipeline;
pub mod model;
pub mod raw;
pub mod rename;
pub mod sets;
pub mod static_graph;
pub mod static_reader;
pub mod theme;
pub mod projection;
pub mod relation;
pub mod relayout;
pub mod solution;
pub mod tuple;
pub mod types;
pub mod util;
pub mod xml;
pub mod xpos;

pub use element::{AlloyAtom, AlloyType};
pub use relation::{AlloyElement, AlloyRelation, AlloySet};
pub use tuple::AlloyTuple;
pub use xml::{XmlError, XmlNode, XmlResult};
