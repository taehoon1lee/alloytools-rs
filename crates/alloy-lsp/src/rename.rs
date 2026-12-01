//! Port of `AlloyTextDocumentService.rename` for the root module (single file; sibling-file references and
//! library targets are G5.4g-2).

use alloy_core::resolve::{all_name_refs, field_decl_of_name, DeclKind, Resolved};
use alloy_core::syntax::Span;
use alloy_core::World;
use serde_json::{json, Value};

use crate::definition::selection_anchor;
use crate::references::find_target;
use crate::symbols::range;

/// Java: `rename(params)` after `getCompModuleForFileUri` succeeded. `Err(())` = the Java NullPointerException
/// (`module.find(pos)` found nothing, so `expr.referenced()` throws) that the LSP answers as an internal error.
/// Edits: `findAllReferencesGlobally(.., includeSelf=false)` (distinct uses of the target, in source order), then the
/// target's label position (`labelPos` for sigs, fields, funs, preds, asserts and macros; the name otherwise).
pub fn rename(world: &World, uri: &str, text: &str, line0: i64, char0: i64, new_name: &str) -> Result<Value, ()> {
    let anchor = selection_anchor(text, line0, char0).ok_or(())?;
    let (module, target) = find_target(world, anchor).ok_or(())?;
    if module != 0 {
        // Java edits the library file too; that needs the sibling-file scan (G5.4g-2)
        return Ok(Value::Null);
    }
    let mut spans = Vec::new();
    for (span, resolved) in all_name_refs(&world.modules, 0) {
        if let Some((m, r)) = resolved {
            if m == module && r.decl_span == target.decl_span && !spans.contains(&span) {
                spans.push(span);
            }
        }
    }
    spans.push(label_position(world, &target));
    let edits: Vec<Value> = spans
        .iter()
        .map(|s| json!({"range": range(s.start, s.end), "newText": new_name}))
        .collect();
    Ok(json!({"changes": {uri: edits}}))
}

/// Java: `targetExpr = targetModule.find(referenced().pos())`, then `labelPos` of the `Field` that `find` returns.
/// Every name of a multi-name field declaration (`a, b, c: T`) shares the declaration span, so Java's `find` answers
/// the declaration's LAST field: a rename of `a` edits the label of `c`. Mirrored here (the observed Java answer).
fn label_position(world: &World, target: &Resolved) -> Span {
    if target.kind == DeclKind::Field {
        if let Some((_, decl, _)) = world.modules.first().and_then(|lm| field_decl_of_name(&lm.module, target.name_span)) {
            if let Some(last) = decl.name_spans.last() {
                return *last;
            }
        }
    }
    target.name_span
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_edits_each_use_then_the_name() {
        let src = "sig A {}\nfact { some A }\nfact { no A }\n";
        let w = alloy_core::parse_everything_from_text(std::path::Path::new("t.als"), src).unwrap();
        let v = rename(&w, "file:///t.als", src, 1, 12, "B").unwrap();
        let edits = v["changes"]["file:///t.als"].as_array().unwrap();
        assert_eq!(edits.len(), 3);
        assert_eq!(edits[2]["range"]["start"], json!({"line": 0, "character": 4}));
        assert!(rename(&w, "file:///t.als", src, 0, 0, "B").is_err());
    }
}
