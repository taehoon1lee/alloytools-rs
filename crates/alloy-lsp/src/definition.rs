//! Port of `AlloyTextDocumentService.definition` and the word selection it uses
//! (`getCurrentWordSelectionAsPos`, `getCurrentWordSelection`, `inWord` from OurSyntaxWidget).

use alloy_core::resolve::{open_target_at, resolve_in_world};
use alloy_core::syntax::Loc;
use alloy_core::World;
use serde_json::{json, Value};

use crate::symbols::range;

/// Java `Character`-level test of `inWord`: alphabetic, digit, identifier-ignorable, Java identifier part,
/// `'` or `"`. Java operates on UTF-16 units; a lone surrogate is not a word character.
fn in_word(u: u16) -> bool {
    if u < 0x80 {
        let c = u as u8;
        return c.is_ascii_alphanumeric()
            || c == b'_'
            || c == b'$'
            || c == b'\''
            || c == b'"'
            // identifier-ignorable controls: 0x00-0x08, 0x0E-0x1B, 0x7F
            || c <= 0x08
            || (0x0E..=0x1B).contains(&c)
            || c == 0x7F;
    }
    match char::from_u32(u as u32) {
        // approximates Character.isAlphabetic / isDigit / isJavaIdentifierPart for non-ASCII text
        Some(ch) => ch.is_alphanumeric() || (0x7F..=0x9F).contains(&u),
        None => false,
    }
}

/// Java `Pos.toStartEnd` for the point (line0, char0) followed by `OurSyntaxWidget.getCurrentWordSelection`;
/// returns the 1-based `Loc` of the selection start, which is the anchor `CompModule.find` uses.
/// `None` where Java returns null (and then answers []).
pub fn selection_anchor(text: &str, line0: i64, char0: i64) -> Option<Loc> {
    let t: Vec<u16> = text.encode_utf16().collect();
    let len = t.len() as i64;
    // Pos.toStartEnd: walk to the line, then add the column
    let mut index: i64 = 0;
    let mut row = line0;
    while index < len && row > 0 {
        row -= 1;
        let nl = t[index as usize..].iter().position(|&u| u == b'\n' as u16)?;
        index += nl as i64 + 1;
    }
    index += char0.max(0);
    if index > len {
        return None;
    }
    let valid = |s: i64, e: i64| s >= 0 && s <= e && e <= len;
    let mut s = index;
    let mut e = (index + 1).min(len);
    if !valid(s, e) {
        return None;
    }
    while valid(s - 1, e) && in_word(t[(s - 1) as usize]) {
        s -= 1;
    }
    while valid(s, e + 1) && in_word(t[e as usize]) {
        e += 1;
    }
    if !valid(s, e) || s >= e {
        return None;
    }
    // Pos.toPos(text, s, e): the start as 1-based line and column
    let before = &t[..s as usize];
    let line = 1 + before.iter().filter(|&&u| u == b'\n' as u16).count() as i32;
    let line_start = before.iter().rposition(|&u| u == b'\n' as u16).map_or(0, |i| i + 1);
    let col = (s as usize - line_start) as i32 + 1;
    Some(Loc { line, col })
}

/// Java: `AlloyTextDocumentService.definition` after `getCompModuleForFileUri` succeeded. The target is
/// `expr.referenced().pos()` in the same file; a name that resolves to nothing answers [].
pub fn definition(world: &World, uri: &str, text: &str, line0: i64, char0: i64) -> Value {
    let Some(anchor) = selection_anchor(text, line0, char0) else {
        return json!([]);
    };
    // Java: the open's `ModuleReference` has pos `Pos(fileName, 1, 1, 1, 1)`: the file's uri, range 0:0-0:1.
    // Only library modules are answered: Java answers [] for a sibling-file path word (checkFixedSize#34), unexplained.
    if let Some(lm) = open_target_at(&world.modules, 0, anchor).and_then(|t| world.modules.get(t)).filter(|m| m.path.starts_with("models/")) {
        return json!([{"uri": module_uri(&lm.path, &lm.source), "range": range(Loc { line: 1, col: 1 }, Loc { line: 1, col: 2 })}]);
    }
    match resolve_in_world(&world.modules, 0, anchor) {
        Some((module, r)) => {
            json!([{"uri": decl_uri(uri, world, module), "range": range(r.decl_span.start, r.decl_span.end)}])
        }
        None => json!([]),
    }
}

/// Java: the declaration's `Pos.filename` -> file uri (`filePathToUri`); the root module (index 0) keeps the
/// request uri, any other module is the file it was loaded from.
pub fn decl_uri(root_uri: &str, world: &World, module: usize) -> String {
    match world.modules.get(module) {
        Some(lm) if module != 0 => module_uri(&lm.path, &lm.source),
        _ => root_uri.to_string(),
    }
}

/// Java's file name of a library module (`Util.jarPrefix() + "models" + path`): `\$alloy4$\models\util\ordering.als`.
pub fn jar_file_name(path: &str) -> String {
    let rest = path.strip_prefix("models/").unwrap_or(path).replace('/', "\\");
    format!("\\$alloy4$\\models\\{rest}")
}

/// File uri of a module loaded for `open`. Embedded library modules (`models/<path>.als`) are written under the
/// temp folder (`alloy-tmp/models/...`, standing in for Java's alloy home) so an editor can open them; any other
/// module is the file it was loaded from. Write failures are ignored: the uri is still the answer.
fn module_uri(path: &str, source: &str) -> String {
    if path.starts_with("models/") {
        let file = std::env::temp_dir().join("alloy-tmp").join(path);
        if std::fs::read_to_string(&file).map_or(true, |old| old != source) {
            if let Some(dir) = file.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&file, source);
        }
        return crate::uri::path_to_uri(&file.to_string_lossy());
    }
    crate::uri::path_to_uri(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_extends_over_word_characters() {
        // `abc.de` cursor on '.' (line 0, char 3): Java extends left over `abc` and right over `de`
        let text = "abc.de\n";
        assert_eq!(selection_anchor(text, 0, 3), Some(Loc { line: 1, col: 1 }));
        // cursor on `d` of the second line-word
        assert_eq!(selection_anchor("x\n  foo", 1, 3), Some(Loc { line: 2, col: 3 }));
        // a space after `)` selects " b" (the right neighbour is a word character): anchor at the space
        assert_eq!(selection_anchor("(a) b", 0, 3), Some(Loc { line: 1, col: 4 }));
        // a space whose neighbours are not word characters selects just itself (anchor = its column)
        assert_eq!(selection_anchor("(a) )", 0, 3), Some(Loc { line: 1, col: 4 }));
    }

    #[test]
    fn definition_answers_declaration_range_or_nothing() {
        let src = "sig A {}\nfact { some A }\n";
        let w = alloy_core::parse_everything_from_text(std::path::Path::new("t.als"), src).unwrap();
        // `A` in the fact (line 1, char 12) -> the sig: name start .. closing brace (exclusive)
        let v = definition(&w, "file:///t.als", src, 1, 12);
        assert_eq!(
            v,
            json!([{"uri": "file:///t.als", "range": {"start": {"line": 0, "character": 4},
                "end": {"line": 0, "character": 8}}}])
        );
        assert_eq!(definition(&w, "file:///t.als", src, 0, 0), json!([]));
    }
}
