//! Port of `AlloyTextDocumentService.rename`: the edits are `findAllReferencesGlobally(.., includeSelf=false)` (the
//! distinct uses in every file of the directory) plus the target's label position, grouped by file uri.

use alloy_core::resolve::DeclKind;
use alloy_core::syntax::Span;
use alloy_core::resolve::field_decl_of_name;
use alloy_core::World;
use serde_json::{json, Value};

use crate::references::Target;
use crate::symbols::range;

/// Java: `targetExpr = targetModule.find(referenced().pos())`, then `labelPos` of the `Field` that `find` returns.
/// Every name of a multi-name field declaration (`a, b, c: T`) shares the declaration span, so Java's `find` answers
/// the declaration's LAST field: a rename of `a` edits the label of `c`. Mirrored here (the observed Java answer).
pub fn label_position(world: &World, target: &Target) -> Span {
    if target.resolved.kind == DeclKind::Field {
        let decl = world
            .modules
            .get(target.module)
            .and_then(|lm| field_decl_of_name(&lm.module, target.resolved.name_span));
        if let Some((_, decl, _)) = decl {
            if let Some(last) = decl.name_spans.last() {
                return *last;
            }
        }
    }
    target.resolved.name_span
}

/// Java: the `WorkspaceEdit.changes` of rename. `refs` are (file uri, span) of the uses, `label` the target's label
/// (its file uri and span). Uses are made distinct (`refs.stream().distinct()`), the label comes last; each edit
/// goes to the uri of its file.
pub fn changes(refs: &[(String, Span)], label: (String, Span), new_name: &str) -> Value {
    let mut edits: Vec<(String, Span)> = Vec::new();
    for r in refs {
        if !edits.contains(r) {
            edits.push(r.clone());
        }
    }
    edits.push(label);
    let mut map = serde_json::Map::new();
    for (uri, span) in edits {
        let edit = json!({"range": range(span.start, span.end), "newText": new_name});
        if let Value::Array(list) = map.entry(uri).or_insert_with(|| Value::Array(Vec::new())) {
            list.push(edit);
        }
    }
    json!({"changes": map})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definition::selection_anchor;
    use crate::references::{occurrences, target_of};

    #[test]
    fn rename_edits_each_use_then_the_name() {
        let src = "sig A {}\nfact { some A }\nfact { no A }\n";
        let w = alloy_core::parse_everything_from_text(std::path::Path::new("t.als"), src).unwrap();
        let t = target_of(&w, selection_anchor(src, 1, 12).unwrap()).unwrap();
        let uri = "file:///t.als";
        let refs: Vec<(String, Span)> = occurrences(&w, &t).into_iter().map(|s| (uri.to_string(), s)).collect();
        let v = changes(&refs, (uri.to_string(), label_position(&w, &t)), "B");
        let edits = v["changes"][uri].as_array().unwrap();
        assert_eq!(edits.len(), 3);
        assert_eq!(edits[2]["range"]["start"], json!({"line": 0, "character": 4}));
    }
}
