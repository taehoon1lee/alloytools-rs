//! Port of `AlloyTextDocumentService.hover` (G5.4f: sig references, with and without fields).
//! Java: `module.find(pos)` -> `expr.referenced().explain()`, answered as markdown "```\n<text>\n```".
//! Not ported yet: field, fun/pred, assert and macro answers, ExprBad/ExprConstant answers. Those answer null here.

use alloy_core::jtype::field_join_text;
use alloy_core::resolve::{resolve_at, sig_decl_of_name, DeclKind};
use alloy_core::sema::{self, Model, SigId};
use alloy_core::syntax::{Loc, SigDecl, SigExtends};
use alloy_core::World;
use serde_json::{json, Value};

/// Java: `Sig.explain()`: modifiers `abstract`, `lone`/`one`/`some`, then `sig <label>`; a sig with fields
/// adds ` {\n <field> : <type>,\n ... \n}` (the realFields loop; `model` supplies the field types).
/// Returns None for shapes that are not ported (private/var sigs, subset sigs, var fields).
// Java: Sig.explain
fn sig_explain(s: &SigDecl, name: &str, model: Option<&Model>) -> Option<String> {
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
    out.push_str(name);
    if s.fields.is_empty() {
        return Some(out);
    }
    let model = model?;
    let sig_id = model.sigs.iter().position(|x| x.module == 0 && x.name == name)? as SigId;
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

/// Java: `AlloyTextDocumentService.hover` after `getCompModuleForFileUri` succeeded (`pos` = the raw cursor).
pub fn hover(world: &World, line0: i64, char0: i64) -> Value {
    let Some(root) = world.modules.first() else {
        return Value::Null;
    };
    let pos = Loc { line: (line0 + 1) as i32, col: (char0 + 1) as i32 };
    let Some(r) = resolve_at(&root.module, pos) else {
        return Value::Null;
    };
    if r.kind != DeclKind::Sig {
        return Value::Null;
    }
    let Some((sig, i)) = sig_decl_of_name(&root.module, r.name_span) else {
        return Value::Null;
    };
    let Some(name) = sig.names.get(i) else {
        return Value::Null;
    };
    // Java: `Sig.explain()` reads the field types of the resolved model (`sema::build`)
    let model = if sig.fields.is_empty() {
        None
    } else {
        match sema::build(&world.modules) {
            Ok(m) => Some(m),
            Err(_) => return Value::Null,
        }
    };
    match sig_explain(sig, name, model.as_ref()) {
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
}
