//! Alloy visualizer model and graph layout: port of `edu.mit.csail.sdg.{alloy4viz,alloy4graph}`.
//!
//! Std only, and UI-free: text measurement enters through a trait (see `TASKS_GUI.md`), so
//! the same crate serves the harness, the Tauri backend and a future WASM build.

pub mod xml;

pub use xml::{XmlError, XmlNode, XmlResult};
