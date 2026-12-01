//! Port of `AlloyTextDocumentService.hover` (G5.4f-1: sig references only).
//! Java: `module.find(pos)` -> `expr.referenced().explain()`, answered as markdown "```\n<text>\n```".
//! Not ported yet: field, fun/pred, assert, macro and sigs with fields (their explain() prints types),
//! ExprBad/ExprConstant answers. Those answer null here.

use alloy_core::resolve::{resolve_at, sig_decl_of_name, DeclKind};
use alloy_core::syntax::{Loc, SigExtends, SigDecl};
use alloy_core::World;
use serde_json::{json, Value};

/// Java: `Sig.explain()` for a sig without fields: modifiers `abstract`, `lone`/`one`/`some`, then `sig <label>`.
/// Returns None for shapes that are not ported (private/var sigs, subset sigs, sigs with fields).
// Java: Sig.explain
fn sig_explain(s: &SigDecl, name: &str) -> Option<String> {
    let q = &s.quals;
    if !s.fields.is_empty() || q.is_private || q.var || matches!(s.extends, Some(SigExtends::In(_))) {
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
    match sig_explain(sig, name) {
        Some(text) => json!({"contents": {"kind": "markdown", "value": format!("```\n{text}\n```")}}),
        None => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_explains_plain_and_multiplicity_sigs() {
        let src = "abstract sig Name {}\none sig Barber extends Name {}\nsig Addr {}\nfact { some Addr and some Barber and some Name }\n";
        let w = alloy_core::parse_everything_from_text(std::path::Path::new("t.als"), src).unwrap();
        // `Addr` in the fact: line 3 (0-based), char 13
        assert_eq!(hover(&w, 3, 13), json!({"contents": {"kind": "markdown", "value": "```\nsig Addr\n```"}}));
        // `Barber` in the fact
        assert_eq!(hover(&w, 3, 28), json!({"contents": {"kind": "markdown", "value": "```\none sig Barber\n```"}}));
        // `Name`: abstract
        assert_eq!(hover(&w, 3, 42), json!({"contents": {"kind": "markdown", "value": "```\nabstract sig Name\n```"}}));
        // no name under the cursor
        assert_eq!(hover(&w, 3, 0), Value::Null);
    }
}
