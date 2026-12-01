//! Document symbols of one parsed module.
//! Port of `AlloyTextDocumentService.moduleSymbols` (6.2.0 jar) with `Lsp4jUtil.newSymbolInformation`,
//! `AlloyLanguageServerUtil.posToLocation`/`createRangeFromPos` and `Util.tailThis`.
//! Scope: the root module only (opened modules are not listed yet).
//! Order: commands, sigs, fields (per sig), funcs, assertions, macros (Java `Stream.of(...)`).

use alloy_core::syntax::{Loc, Paragraph};
use alloy_core::World;
use serde_json::{json, Map, Value};

// lsp4j SymbolKind ordinals
const KIND_CLASS: u8 = 5;
const KIND_FIELD: u8 = 8;
const KIND_CONSTRUCTOR: u8 = 9;
const KIND_FUNCTION: u8 = 12;
const KIND_PROPERTY: u8 = 7;
const KIND_OBJECT: u8 = 19;
const KIND_BOOLEAN: u8 = 17;
const KIND_EVENT: u8 = 24;

/// `Util.tailThis`: `string.replace("this/", "")`.
fn tail_this(s: &str) -> String {
    s.replace("this/", "")
}

/// `AlloyLanguageServerUtil.createRangeFromPos`: 0-based lines/characters; the end is exclusive.
pub(crate) fn range(start: Loc, end: Loc) -> Value {
    json!({
        "start": {"line": start.line - 1, "character": start.col - 1},
        "end": {"line": end.line - 1, "character": end.col - 1},
    })
}

fn symbol(name: String, kind: u8, uri: &str, range: Value, container: Option<String>) -> Value {
    let mut m = Map::new();
    m.insert("name".into(), json!(name));
    m.insert("kind".into(), json!(kind));
    m.insert("location".into(), json!({"uri": uri, "range": range}));
    if let Some(c) = container {
        m.insert("containerName".into(), json!(c));
    }
    Value::Object(m)
}

/// The location uri of a `Pos.UNKNOWN` (empty file name): Java resolves it against the server's working
/// directory, with a trailing slash.
fn unknown_pos_uri() -> String {
    let cwd = std::env::current_dir().map(|d| crate::uri::path_to_uri(&d.display().to_string())).unwrap_or_default();
    if cwd.ends_with('/') {
        cwd
    } else {
        format!("{cwd}/")
    }
}

/// `moduleSymbols(module)` for the root module of `world`; `uri` is the file the module was parsed from.
pub fn module_symbols(world: &World, uri: &str) -> Vec<Value> {
    let Some(root) = world.modules.first() else {
        return Vec::new();
    };
    let module = &root.module;
    let paragraphs = &module.paragraphs;
    let mut out = Vec::new();

    // commands: `getAllCommands` (labels from the same command list the CLI uses)
    let labels = world.commands();
    let mut ci = 0;
    for p in paragraphs {
        if let Paragraph::Command(c) = p {
            let label = labels.get(ci).map(|l| l.label.clone()).unwrap_or_default();
            ci += 1;
            out.push(symbol(
                tail_this(&label),
                KIND_EVENT,
                uri,
                range(c.start, c.end),
                None,
            ));
        }
    }

    // Java: the implicit `Default` command of a module without commands (`CompModule.addDefaultCommand`)
    if ci == 0 {
        if let Some(l) = labels.first() {
            let sp = crate::commands::unknown_pos();
            out.push(symbol(tail_this(&l.label), KIND_EVENT, &unknown_pos_uri(), range(sp.start, sp.end), None));
        }
    }

    // sigs: one symbol per name (each name starts at its own label position, ends at the closing brace)
    let sigs: Vec<&alloy_core::syntax::SigDecl> = paragraphs
        .iter()
        .filter_map(|p| match p {
            Paragraph::Sig(s) => Some(s),
            _ => None,
        })
        .collect();
    for s in &sigs {
        let kind = if s.quals.one || s.quals.lone { KIND_OBJECT } else { KIND_CLASS };
        for (i, name) in s.names.iter().enumerate() {
            let start = s.name_spans.get(i).map(|sp| sp.start).unwrap_or(s.loc);
            out.push(symbol(tail_this(name), kind, uri, range(start, s.end), None));
        }
    }

    // Java observed (6.2.0 jar): a module with no sig declarations lists `Univ` as a class at Pos.UNKNOWN
    // (0:0-0:1, file = the module's directory) between the commands and the fields.
    if sigs.is_empty() {
        out.push(symbol("Univ".into(), KIND_CLASS, &unknown_pos_uri(), range(Loc { line: 1, col: 1 }, Loc { line: 1, col: 2 }), None));
    }

    // fields: per sig, in declaration order; container = the sig's name
    for s in &sigs {
        for name in &s.names {
            for d in &s.fields {
                // Java: every field of one declaration `a, b: T` spans from the first name to the end of `T`
                let start = d.name_spans.first().map(|sp| sp.start).unwrap_or(d.loc);
                for f in &d.names {
                    out.push(symbol(
                        tail_this(f),
                        KIND_FIELD,
                        uri,
                        range(start, d.end),
                        Some(tail_this(name)),
                    ));
                }
            }
        }
    }

    // funcs: pred -> Boolean, fun -> Function
    for p in paragraphs {
        let (f, kind) = match p {
            Paragraph::Pred(f) => (f, KIND_BOOLEAN),
            Paragraph::Fun(f) => (f, KIND_FUNCTION),
            _ => continue,
        };
        out.push(symbol(tail_this(&f.name), kind, uri, range(f.loc, f.end), None));
    }

    // assertions
    for p in paragraphs {
        if let Paragraph::Assert(a) = p {
            let name = a.name.clone().unwrap_or_default();
            // the paragraph starts at the label `initOk:` when there is one, else at the `assert` keyword
            let start = match a.name_span {
                Some(sp) if (sp.start.line, sp.start.col) < (a.loc.line, a.loc.col) => sp.start,
                _ => a.loc,
            };
            out.push(symbol(tail_this(&name), KIND_PROPERTY, uri, range(start, a.end), None));
        }
    }

    // macros
    for p in paragraphs {
        if let Paragraph::Macro(m) = p {
            out.push(symbol(tail_this(&m.name), KIND_CONSTRUCTOR, uri, range(m.loc, m.end), None));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_order_kinds_and_ranges() {
        let text = "one sig A { f, g: lone B }\nsig B {}\npred p {}\nassert n { no none }\nrun p for 3 expect 1\n";
        let world = alloy_core::parse_everything_from_text(std::path::Path::new("m.als"), text).unwrap();
        let syms = module_symbols(&world, "file:///m.als");
        let names: Vec<(&str, u64)> = syms
            .iter()
            .map(|s| (s["name"].as_str().unwrap(), s["kind"].as_u64().unwrap()))
            .collect();
        assert_eq!(names, vec![("p", 24), ("A", 19), ("B", 5), ("f", 8), ("g", 8), ("p", 17), ("n", 7)]);
        // `run p for 3` ends before `expect 1`; `f, g` share the declaration's start
        assert_eq!(syms[0]["location"]["range"]["end"]["character"], 11);
        assert_eq!(syms[3]["location"]["range"]["start"]["character"], 12);
        assert_eq!(syms[4]["location"]["range"]["start"]["character"], 12);
        assert_eq!(syms[3]["containerName"], "A");
    }
}
