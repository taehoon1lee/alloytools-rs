//! Port of `AlloyTextDocumentService.hover` (G5.4f: sig references, with and without fields).
//! Java: `module.find(pos)` -> `expr.referenced().explain()`, answered as markdown "```\n<text>\n```".
//! Also: pred/fun (`Func.explain`, root module) and named asserts (`Assert.explain`).
//! Also: root-module fields (`Field.explain`), sigs and preds/funs of opened modules (`sig_hover_in_module`, `func_hover`; label keeps the alias).
//! Not ported yet: macro, opened-module fields/funs and ExprBad/ExprConstant answers. Those answer null here.

use alloy_core::jtype::{self, field_join_text};
use alloy_core::resolve::{assert_decl_of_name, field_decl_of_name, func_decl_of_name, open_target_at, resolve_in_world, sig_decl_of_name, DeclKind};
use alloy_core::sema::{self, FieldId, FuncId, Model, SigId};
use alloy_core::syntax::{Loc, SigDecl, SigExtends, Span};
use alloy_core::World;
use serde_json::{json, Value};

/// Java: `Sig.explain()`: modifiers `abstract`, `lone`/`one`/`some`, then `sig <label>`; a sig with fields
/// adds ` {\n <field> : <type>,\n ... \n}` (the realFields loop; `model` supplies the field types).
/// Returns None for shapes that are not ported (private/var sigs, subset sigs, var fields).
// Java: Sig.explain
fn sig_explain(s: &SigDecl, label: &str, name: &str, model: Option<&Model>, module: usize) -> Option<String> {
    let q = &s.quals;
    if q.is_private || q.var || matches!(s.extends, Some(SigExtends::In(_))) {
        return None;
    }
    let mut out = String::new();
    if q.is_abstract {
        out.push_str("abstract ");
    }
    if q.lone {
        out.push_str("lone ");
    }
    if q.one {
        out.push_str("one ");
    }
    if q.some {
        out.push_str("some ");
    }
    out.push_str("sig ");
    out.push_str(label);
    if s.fields.is_empty() {
        return Some(out);
    }
    let model = model?;
    let sig_id = model.sigs.iter().position(|x| x.module == module && x.name == name)? as SigId;
    let mut lines = Vec::new();
    for &f in &model.sigs[sig_id as usize].fields {
        let fd = &model.fields[f as usize];
        if fd.is_var {
            return None;
        }
        lines.push(format!(" {} : {}", fd.name, field_join_text(model, sig_id, f)?));
    }
    out.push_str(" {\n");
    out.push_str(&lines.join(",\n"));
    out.push_str("\n}");
    Some(out)
}

/// Java: `Sig.explain()` of a sig declared in an opened module (`module` = index into `world.modules`). The label keeps
/// the open's alias (`amemory/Memory`); field types print like the root's (`this/` stripped by `field_join_text`).
fn sig_hover_in_module(world: &World, module: usize, name_span: Span) -> Value {
    let Some(lm) = world.modules.get(module) else {
        return Value::Null;
    };
    let Some((sig, i)) = sig_decl_of_name(&lm.module, name_span) else {
        return Value::Null;
    };
    let Some(name) = sig.names.get(i) else {
        return Value::Null;
    };
    let Ok(model) = sema::build_with_mode(&world.modules, 2) else {
        return Value::Null;
    };
    let Some(sid) = model.sigs.iter().position(|x| x.module == module && x.name == *name) else {
        return Value::Null;
    };
    let label = model.sigs[sid].label.replace("this/", "");
    match sig_explain(sig, &label, name, Some(&model), module) {
        Some(text) => md(&text),
        None => Value::Null,
    }
}

/// Java: `Func.explain()` of the pred/fun declared at `name_span` in `module` (`func_explain_text`). Opened modules
/// keep their alias in the label (`pred amemory/init`), so the lookup uses the module index, not the bare name.
fn func_hover(world: &World, module: usize, name_span: Span) -> Value {
    let Some(lm) = world.modules.get(module) else {
        return Value::Null;
    };
    let Some(f) = func_decl_of_name(&lm.module, name_span) else {
        return Value::Null;
    };
    let Ok(model) = sema::build_with_mode(&world.modules, 2) else {
        return Value::Null;
    };
    let Some(fid) = model.funcs.iter().position(|x| x.module == module && x.owner.is_none() && x.name == f.name) else {
        return Value::Null;
    };
    match jtype::func_explain_text(&model, fid as FuncId) {
        Some(text) => md(&text),
        None => Value::Null,
    }
}

/// Java: `Field.explain()` of a root-module field declared at `name_span` (`field_explain_text`). The field is
/// found among the model's fields owned by one of the declaring sig's names (module 0).
fn field_hover(world: &World, name_span: Span) -> Value {
    let Some(root) = world.modules.first() else {
        return Value::Null;
    };
    let Some((s, d, i)) = field_decl_of_name(&root.module, name_span) else {
        return Value::Null;
    };
    let Some(fname) = d.names.get(i) else {
        return Value::Null;
    };
    let Ok(model) = sema::build_with_mode(&world.modules, 2) else {
        return Value::Null;
    };
    let fid = model.fields.iter().position(|f| {
        f.module == 0 && f.name == *fname && model.sigs[f.owner as usize].module == 0 && s.names.iter().any(|n| *n == model.sigs[f.owner as usize].name)
    });
    let Some(fid) = fid else {
        return Value::Null;
    };
    match jtype::field_explain_text(&model, fid as FieldId) {
        Some(text) => md(&text),
        None => Value::Null,
    }
}

/// Java: `ExprVar.explain()` of a root-module quantifier/comprehension/parameter variable (`local_explain_text`).
fn local_hover(world: &World, name_span: Span) -> Value {
    let Ok(model) = sema::build_with_mode(&world.modules, 2) else {
        return Value::Null;
    };
    match jtype::local_explain_text(&model, name_span) {
        Some(text) => md(&text),
        None => Value::Null,
    }
}

fn md(text: &str) -> Value {
    json!({"contents": {"kind": "markdown", "value": format!("```
{text}
```")}})
}

/// Java: `AlloyTextDocumentService.hover` after `getCompModuleForFileUri` succeeded (`pos` = the raw cursor).
pub fn hover(world: &World, line0: i64, char0: i64) -> Value {
    let Some(root) = world.modules.first() else {
        return Value::Null;
    };
    let pos = Loc { line: (line0 + 1) as i32, col: (char0 + 1) as i32 };
    // Java: `ModuleReference.explain()` = "module " + the file name (library modules: the in-jar name)
    if let Some(lm) = open_target_at(&world.modules, 0, pos).and_then(|t| world.modules.get(t)) {
        if lm.path.starts_with("models/") {
            return md(&format!("module {}", crate::definition::jar_file_name(&lm.path)));
        }
        return Value::Null;
    }
    // Java: `find` resolves names through the opens (as `definition` does); only sigs are explained outside the root
    let Some((module, r)) = resolve_in_world(&world.modules, 0, pos) else {
        return Value::Null;
    };
    if module != 0 {
        return match r.kind {
            DeclKind::Sig => sig_hover_in_module(world, module, r.name_span),
            DeclKind::Pred | DeclKind::Fun => func_hover(world, module, r.name_span),
            _ => Value::Null,
        };
    }
    match r.kind {
        DeclKind::Sig => {}
        DeclKind::Field => return field_hover(world, r.name_span),
        DeclKind::Pred | DeclKind::Fun => return func_hover(world, 0, r.name_span),
        DeclKind::Local => return local_hover(world, r.name_span),
        DeclKind::Assert => {
            let Some(a) = assert_decl_of_name(&root.module, r.name_span) else {
                return Value::Null;
            };
            return match a.name.as_deref() {
                // Java: Assert.explain = "assert " + label
                Some(n) => md(&format!("assert {n}")),
                None => Value::Null,
            };
        }
        _ => return Value::Null,
    }
    let Some((sig, i)) = sig_decl_of_name(&root.module, r.name_span) else {
        // Java: a module header parameter (`module m [Addr, Data]`) is a plain sig: `Sig.explain` = `sig <name>`
        return match root.module.header.as_ref().and_then(|h| h.params.iter().zip(&h.param_spans).find(|(_, sp)| **sp == r.name_span)) {
            Some((n, _)) => md(&format!("sig {n}")),
            None => Value::Null,
        };
    };
    let Some(name) = sig.names.get(i) else {
        return Value::Null;
    };
    // Java: `Sig.explain()` reads the field types of the resolved model (`sema::build`)
    let model = if sig.fields.is_empty() {
        None
    } else {
        match sema::build_with_mode(&world.modules, 2) {
            Ok(m) => Some(m),
            Err(_) => return Value::Null,
        }
    };
    match sig_explain(sig, name, name, model.as_ref(), 0) {
        Some(text) => json!({"contents": {"kind": "markdown", "value": format!("```\n{text}\n```")}}),
        None => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn md(text: &str) -> Value {
        json!({"contents": {"kind": "markdown", "value": format!("```\n{text}\n```")}})
    }

    #[test]
    fn hover_explains_plain_and_multiplicity_sigs() {
        let src = "abstract sig Name {}\none sig Barber extends Name {}\nsig Addr {}\nfact { some Addr and some Barber and some Name }\n";
        let w = alloy_core::parse_everything_from_text(std::path::Path::new("t.als"), src).unwrap();
        // `Addr` in the fact: line 3 (0-based), char 13
        assert_eq!(hover(&w, 3, 13), md("sig Addr"));
        // `Barber` in the fact
        assert_eq!(hover(&w, 3, 28), md("one sig Barber"));
        // `Name`: abstract
        assert_eq!(hover(&w, 3, 42), md("abstract sig Name"));
        // no name under the cursor
        assert_eq!(hover(&w, 3, 0), Value::Null);
    }

    #[test]
    fn hover_explains_sig_fields_with_joined_types() {
        // Java `Sig.explain` for addressBook1: `address : {Addr, Name}` = Name.join(Name->(Addr+Name))
        let src = "module appendixA/addressBook1\nabstract sig Name {\n\taddress: set Addr+Name\n}\nsig Alias, Group extends Name { }\nsig Addr { }\nfact { some Addr and some Name }\n";
        let w = alloy_core::parse_everything_from_text(std::path::Path::new("t.als"), src).unwrap();
        // `Name` in the fact: line 6, char 26
        assert_eq!(hover(&w, 6, 26), md("abstract sig Name {\n address : {Addr, Name}\n}"));
    }

    #[test]
    fn hover_explains_fields() {
        // Java `Field.explain`: `addr : Book->Name->Addr` (the owner sig comes first in the field type)
        let src = "sig Name, Addr { }
sig Book {
	addr: Name -> lone Addr
}
pred add [b: Book, n: Name, a: Addr] {
	b.addr = b.addr + n->a
}
";
        let w = alloy_core::parse_everything_from_text(std::path::Path::new("t.als"), src).unwrap();
        // `addr` in the body: line 5, char 3
        assert_eq!(hover(&w, 5, 3), md("addr : Book->Name->Addr"));
    }

    #[test]
    fn hover_explains_preds_funs_and_asserts() {
        let src = "sig Book { }
pred show [b: Book] { some b }
fun first : Book { Book }
assert Closed { no none }
check Closed
run show for 3
";
        let w = alloy_core::parse_everything_from_text(std::path::Path::new("t.als"), src).unwrap();
        // `show` in `run show`: line 5, char 4
        assert_eq!(hover(&w, 5, 5), md("pred show [
 b : {this/Book}
]"));
        // `Closed` in `check Closed`
        assert_eq!(hover(&w, 4, 8), md("assert Closed"));
    }

    #[test]
    fn hover_explains_let_variables_and_header_params() {
        // Java `ExprVar.explain` of a let variable: `Util.tailThis(type.explain()) + " : " + label`
        let src = "sig A {}
fact { let x = A | some x }
";
        let w = alloy_core::parse_everything_from_text(std::path::Path::new("t.als"), src).unwrap();
        // `x` in `some x`: line 1, char 24
        assert_eq!(hover(&w, 1, 24), md("A : x"));
        // module header parameter `Data` used in a fact: a plain sig
        let src = "module m [Addr, Data]
fact { some Data }
";
        let w = alloy_core::parse_everything_from_text(std::path::Path::new("t.als"), src).unwrap();
        assert_eq!(hover(&w, 1, 12), md("sig Data"));
    }

    #[test]
    fn hover_explains_let_bound_inside_sig_fact() {
        // Java: an appended sig fact is `all this: Entry | ...`; `room` is `this.room`, so the let bound is `Key->Time`
        let src = "sig Key, Time {}
sig Room {
	keys: set Key,
	currentKey: keys one -> Time
}
sig Entry { room: Room } { let ck = room.currentKey | some ck }
";
        let w = alloy_core::parse_everything_from_text(std::path::Path::new("t.als"), src).unwrap();
        // `ck` in `some ck`: line 5 (0-based)
        assert_eq!(hover(&w, 5, 59), md("Key->Time : ck"));
    }
}

