//! Alloy language server. Port of `org.alloytools.alloy.lsp.provider` (Alloy 6.2.0 jar):
//!   AlloyLanguageServer / AlloyTextDocumentService -> [`server`]
//!   AlloyLanguageServerUtil (URI/Pos conversions)  -> [`uri`] (+ ranges in `server`)
//!   lsp4j's stdio launcher                          -> [`rpc`]
//!
//! Run as `alloy-rs lsp` (stdio). The harness (`python harness/check_lsp.py`, harness/SCHEMA_LSP.md)
//! replays scripted editor sessions against this server and the Java one and compares every response
//! and notification. Tasks: loop/TASKS_GUI.md (G5.4*).

pub mod commands;
pub mod jset;
pub mod definition;
pub mod execute;
pub mod hover;
pub mod references;
pub mod rename;
pub mod rpc;
pub mod server;
pub mod symbols;
pub mod uri;

pub use server::{serve_stdio, Server};
