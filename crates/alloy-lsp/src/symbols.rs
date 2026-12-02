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
const KIND_ENUM: u8 = 10;
const KIND_ENUM_MEMBER: u8 = 22;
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

/// Java: only a command with a block (`run { .. }`, `check { .. }`) gets the anonymous `run$N`/`check$N`
/// predicate or assertion; `run name` / `check name` refer to the existing declaration instead.
fn anonymous(c: &alloy_core::syntax::Command) -> bool {
    matches!(c.target, alloy_core::syntax::CommandTarget::Block(_))
}

/// The bare function name: the parser keeps a receiver as `Sig.name` (see `func_name`), Java keeps only `name`.
fn func_label(name: &str) -> String {
    tail_this(name.rsplit('.').next().unwrap_or(name))
}

/// `moduleSymbols(module)` for the root module of `world`; `uri` is the file the module was parsed from.
/// `folder`: the module comes from `folderSymbols` (workspace/symbol, parsed in resolution mode 1) instead of the
/// open document (`getCompModuleForFileUri`, mode 2). Java observed: only the mode-2 load lists the implicit `Univ`;
/// both loads list the `$$Default` predicate of a module without commands (`CompModule.addDefaultCommand`).
pub fn module_symbols(world: &World, uri: &str, folder: bool) -> Vec<Value> {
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
    // Java: the header parameters (`module m[Addr, Data]`) are sigs, each at its own name (class)
    let header_params = module.header.as_ref().map(|h| h.params.as_slice()).unwrap_or(&[]);
    if let Some(h) = &module.header {
        for (name, sp) in h.params.iter().zip(&h.param_spans) {
            out.push(symbol(tail_this(name), KIND_CLASS, uri, range(sp.start, sp.end), None));
        }
    }
    // Java `getAllSigs()` is in declaration order and an enum is a sig too (`Enum`), its values are the
    // `EnumMember` sigs that follow it.
    for p in paragraphs {
        match p {
            Paragraph::Sig(s) => {
                let kind = if s.quals.one || s.quals.lone { KIND_OBJECT } else { KIND_CLASS };
                for (i, name) in s.names.iter().enumerate() {
                    let start = s.name_spans.get(i).map(|sp| sp.start).unwrap_or(s.loc);
                    out.push(symbol(tail_this(name), kind, uri, range(start, s.end), None));
                }
            }
            Paragraph::Enum(e) => {
                out.push(symbol(tail_this(&e.name), KIND_ENUM, uri, range(e.name_span.start, e.name_span.end), None));
                for (name, sp) in e.values.iter().zip(&e.value_spans) {
                    out.push(symbol(tail_this(name), KIND_ENUM_MEMBER, uri, range(sp.start, sp.end), None));
                }
            }
            _ => {}
        }
    }

    // Java observed (6.2.0 jar): a module with no sig declarations (and no header parameters) lists `Univ` as a
    // class at Pos.UNKNOWN (0:0-0:1, file = the module's directory) between the commands and the fields.
    if sigs.is_empty() && header_params.is_empty() && !folder {
        out.push(symbol("Univ".into(), KIND_CLASS, &unknown_pos_uri(), range(Loc { line: 1, col: 1 }, Loc { line: 1, col: 2 }), None));
    }

    // fields: per sig, in declaration order; container = the sig's name
    for s in &sigs {
        for name in &s.names {
            for d in &s.fields {
                // Java: every field of one declaration `a, b: T` spans from the first name to the end of `T`
                // (`Decl.span()`: a leading `disj` of several names starts the span, `var`/`private` do not)
                let first = d.name_spans.first().map(|sp| sp.start).unwrap_or(d.loc);
                let start = d.disj_loc.map_or(first, |disj| disj.min(first));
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

    // funcs in insertion (source) order: pred -> Boolean, fun -> Function; each `run` command also adds the
    // predicate `run$N` (Java `CompModule.addCommand`: `addFunc(e.span().merge(pos), ...)`, the command's range)
    let mut command_no = 0;
    for p in paragraphs {
        match p {
            // Java `Func.label` is the bare name; a receiver (`pred MapRef.keySet`, Alloy.cup `SigRef DOT Name`)
            // is only the `this` parameter, so the symbol is `keySet`.
            Paragraph::Pred(f) => out.push(symbol(func_label(&f.name), KIND_BOOLEAN, uri, range(f.loc, f.end), None)),
            Paragraph::Fun(f) => out.push(symbol(func_label(&f.name), KIND_FUNCTION, uri, range(f.loc, f.end), None)),
            Paragraph::Command(c) => {
                command_no += 1;
                if !c.check && anonymous(c) {
                    out.push(symbol(format!("run${command_no}"), KIND_BOOLEAN, uri, range(c.start, c.end), None));
                }
            }
            _ => {}
        }
    }

    // Java `CompModule.addDefaultCommand`: a module without commands also has the predicate `$$Default` (Pos.UNKNOWN),
    // added after the parsed funcs (so it comes last among them)
    if ci == 0 {
        out.push(symbol("$$Default".into(), KIND_BOOLEAN, &unknown_pos_uri(), range(Loc { line: 1, col: 1 }, Loc { line: 1, col: 2 }), None));
    }

    // assertions in insertion (source) order (Java `asserts` map): named asserts, anonymous asserts (`assert$N`)
    // and each `check` command, whose assertion is `check$N` with the command's range (`addCommand`)
    let mut assert_count = 0;
    command_no = 0;
    for p in paragraphs {
        match p {
            Paragraph::Command(c) => {
                command_no += 1;
                if c.check && anonymous(c) {
                    assert_count += 1;
                    out.push(symbol(format!("check${command_no}"), KIND_PROPERTY, uri, range(c.start, c.end), None));
                }
            }
            Paragraph::Assert(a) => {
                let name = a.name.clone().unwrap_or_else(|| format!("assert${}", assert_count + 1));
                assert_count += 1;
                // the paragraph starts at the label `initOk:` when there is one, else at the `assert` keyword
                let start = match a.name_span {
                    Some(sp) if (sp.start.line, sp.start.col) < (a.loc.line, a.loc.col) => sp.start,
                    _ => a.loc,
                };
                out.push(symbol(tail_this(&name), KIND_PROPERTY, uri, range(start, a.end), None));
            }
            _ => {}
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
        let syms = module_symbols(&world, "file:///m.als", false);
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

    #[test]
    fn anonymous_commands_header_params_and_paren_field_end() {
        // `run { }` / `check { }` add `run$N` / `check$N` (N = command index); `run r` adds nothing; the paren
        // group of `f`'s type does not extend its end (Alloy.cup `LPAREN Expr RPAREN` keeps the inner pos)
        let text = "module m[Addr]
sig A { f: A -> (A + A) }
run { some A }
check { no A }
run r for 2
";
        let world = alloy_core::parse_everything_from_text(std::path::Path::new("m.als"), text).unwrap();
        let syms = module_symbols(&world, "file:///m.als", false);
        let find = |name: &str| syms.iter().find(|s| s["name"] == name).cloned();
        // the command `run$1` (kind 24) and its predicate (kind 17) share the name
        assert!(syms.iter().any(|s| s["name"] == "run$1" && s["kind"] == json!(KIND_BOOLEAN)));
        assert!(syms.iter().any(|s| s["name"] == "check$2" && s["kind"] == json!(KIND_PROPERTY)));
        assert!(find("run$3").is_none());
        assert_eq!(find("Addr").map(|s| s["kind"].clone()), Some(json!(KIND_CLASS)));
        assert!(find("Univ").is_none());
        let f = find("f").expect("field f");
        assert_eq!(f["location"]["range"]["end"], json!({"line": 1, "character": 22}));
    }
}
