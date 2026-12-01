//! Port of `AlloyTextDocumentService.references` for the root module (`findAllReferencesGlobally` without the
//! sibling-file scan, G5.4g-1).

use alloy_core::resolve::{all_name_refs, decl_name_at, local_decl_at, resolve_in_world};
use alloy_core::syntax::Span;
use alloy_core::World;
use serde_json::{json, Value};

use crate::definition::selection_anchor;
use crate::symbols::range;

/// Java: `findAllReferencesGlobally(module, pos, dir, includeSelf=true, continueOnError=true)` mapped to Locations.
/// The target is `expr.referenced().pos()` (the declaration span), listed first; then every name occurrence of the
/// root module whose target is that declaration. A position that names nothing answers []. Targets declared in a
/// library module answer [] until the sibling-file scan is ported.
pub fn references(world: &World, uri: &str, text: &str, line0: i64, char0: i64) -> Value {
    let Some(anchor) = selection_anchor(text, line0, char0) else {
        return json!([]);
    };
    // A use resolves through the scope; a declaration name is its own target (Java `find` on a declaration)
    let (module, target) = match resolve_in_world(&world.modules, 0, anchor) {
        Some(found) => found,
        None => match decl_name_at(&world.modules, 0, anchor) {
            Some(r) => (0, r),
            None => match local_decl_at(&world.modules, 0, anchor) {
                Some(r) => (0, r),
                None => return json!([]),
            },
        },
    };
    if module != 0 {
        return json!([]);
    }
    let mut out = vec![location(uri, target.decl_span)];
    for (span, resolved) in all_name_refs(&world.modules, 0) {
        if let Some((m, r)) = resolved {
            if m == module && r.decl_span == target.decl_span {
                out.push(location(uri, span));
            }
        }
    }
    Value::Array(out)
}

fn location(uri: &str, span: Span) -> Value {
    json!({"uri": uri, "range": range(span.start, span.end)})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_list_the_declaration_then_each_use() {
        let src = "sig A {}\nfact { some A }\nfact { no A }\n";
        let w = alloy_core::parse_everything_from_text(std::path::Path::new("t.als"), src).unwrap();
        // `A` in the first fact (line 1, char 12): declaration (name start .. closing brace) + two uses
        let v = references(&w, "file:///t.als", src, 1, 12);
        assert_eq!(v.as_array().map(Vec::len), Some(3));
        assert_eq!(references(&w, "file:///t.als", src, 0, 0), json!([]));
    }
}
