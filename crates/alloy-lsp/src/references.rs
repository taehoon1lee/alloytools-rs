//! Port of `AlloyTextDocumentService.references` and `findAllReferencesGlobally` (G5.4g-1/2). The target is the
//! declaration the name refers to (`expr.referenced().pos()`); occurrences are searched in every `.als` (and Alloy
//! `.md`) file of the directory, each one parsed through the server's module cache (`Server::occurrences_globally`).

use std::io::BufRead;
use std::path::Path;

use alloy_core::resolve::{all_name_refs, decl_name_at, local_decl_at, resolve_in_world, Resolved};
use alloy_core::syntax::{Loc, Span};
use alloy_core::World;
use serde_json::{json, Value};

use crate::symbols::range;

/// Java `Pos.filename` identity of a loaded module: the file it came from. Embedded library modules keep their
/// `models/<name>.als` key. Two modules with the same key hold the same declarations (`Pos.equals` compares the
/// filename).
pub fn module_key(path: &str) -> String {
    if path.starts_with("models/") {
        return path.to_string();
    }
    match std::fs::canonicalize(path) {
        Ok(p) => p.to_string_lossy().into_owned(),
        Err(_) => path.to_string(),
    }
}

/// The declaration a name refers to: `expr.referenced()` with the index of the module that declares it.
pub struct Target {
    pub module: usize,
    pub key: String,
    pub resolved: Resolved,
}

impl Target {
    /// Java `referenced().pos()`: the whole declaration span.
    pub fn span(&self) -> Span {
        self.resolved.decl_span
    }
}

/// Java: `module.find(pos)` + `expr.referenced()` for the name at `anchor` (see [`find_target`]), keyed by file.
pub fn target_of(world: &World, anchor: Loc) -> Option<Target> {
    let (module, resolved) = find_target(world, anchor)?;
    let key = module_key(&world.modules.get(module)?.path);
    Some(Target { module, key, resolved })
}

/// Java `findAllReferencesGlobally`, one file: the spans of the root module's names whose `referenced().pos()` is
/// `target` (same file, same declaration span).
pub fn occurrences(world: &World, target: &Target) -> Vec<Span> {
    let keys: Vec<String> = world.modules.iter().map(|m| module_key(&m.path)).collect();
    all_name_refs(&world.modules, 0)
        .into_iter()
        .filter_map(|(span, resolved)| {
            let (m, r) = resolved?;
            let same_file = keys.get(m).map(String::as_str) == Some(target.key.as_str());
            (same_file && r.decl_span == target.span()).then_some(span)
        })
        .collect()
}

/// Java `findAllReferencesGlobally` for a module target (an `open` path word), one file: the root module's opens of the
/// module file `key` (see `alloy_core::resolve::open_spans_to`).
pub fn open_occurrences(world: &World, key: &str) -> Vec<Span> {
    alloy_core::resolve::open_spans_to(&world.modules, 0, &module_key, key)
}

/// Java: `module.find(pos)` + `expr.referenced()` for a name: a use resolves through the scope, a declaration name is
/// its own target (Java `find` on a declaration), a local declaration is found by its binding.
pub fn find_target(world: &World, anchor: Loc) -> Option<(usize, Resolved)> {
    if let Some(found) = resolve_in_world(&world.modules, 0, anchor) {
        return Some(found);
    }
    decl_name_at(&world.modules, 0, anchor)
        .map(|r| (0, r))
        .or_else(|| local_decl_at(&world.modules, 0, anchor).map(|r| (0, r)))
}

/// Java `alloyFilesInDir(dir)`: the `.als` files and the Alloy `.md` files (first line `---`) of a directory.
/// Java lists them in the file system's order; NTFS (case-insensitive name order) is mirrored here.
pub fn als_files_in_dir(dir: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<(String, String)> = entries
        .flatten()
        .filter(|e| e.file_type().map_or(false, |t| t.is_file()))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path().to_string_lossy().into_owned()))
        .filter(|(name, path)| name.ends_with(".als") || (name.ends_with(".md") && is_alloy_markdown(path)))
        .collect();
    files.sort_by_key(|(name, _)| name.to_lowercase());
    files.into_iter().map(|(_, path)| path).collect()
}

/// Java `AlloyTextDocumentService.isAlloyMarkdownFile`: the first line is `---`.
fn is_alloy_markdown(path: &str) -> bool {
    let Ok(file) = std::fs::File::open(Path::new(path)) else {
        return false;
    };
    let mut line = String::new();
    std::io::BufReader::new(file).read_line(&mut line).is_ok() && line.trim_end_matches(['\r', '\n']) == "---"
}

/// Java `posToLocation(pos)` for the declaration of module `module`: `filePathToUri(pos.filename)` with the file
/// name as Java stores it. A library module's name is the in-jar path `$alloy4$/models/<path>` (no alloy home), which
/// `Paths.get` resolves against the working directory's drive. The root module keeps the request uri.
pub fn pos_uri(root_uri: &str, world: &World, module: usize) -> String {
    match world.modules.get(module) {
        Some(lm) if module != 0 && lm.path.starts_with("models/") => {
            let drive = std::env::current_dir()
                .ok()
                .and_then(|d| d.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned()))
                .unwrap_or_default();
            let rest = lm.path["models/".len()..].replace('/', "\\");
            crate::uri::path_to_uri(&format!("{drive}\\$alloy4$\\models\\{rest}"))
        }
        _ => crate::definition::decl_uri(root_uri, world, module),
    }
}

/// A `Location` object for a span of the file `uri`.
pub fn location(uri: &str, span: Span) -> Value {
    json!({"uri": uri, "range": range(span.start, span.end)})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definition::selection_anchor;

    #[test]
    fn references_list_the_declaration_then_each_use() {
        let src = "sig A {}\nfact { some A }\nfact { no A }\n";
        let w = alloy_core::parse_everything_from_text(Path::new("t.als"), src).unwrap();
        let t = target_of(&w, selection_anchor(src, 1, 12).unwrap()).unwrap();
        // the declaration (name start .. closing brace) is listed first by the server; then the two uses
        assert_eq!(occurrences(&w, &t).len(), 2);
        assert!(target_of(&w, selection_anchor(src, 0, 0).unwrap()).is_none());
    }

    #[test]
    fn occurrences_match_a_declaration_in_another_file() {
        let dir = std::env::temp_dir().join(format!("alloy_lsp_refs_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a.als"), dir.join("b.als"));
        let (a_src, b_src) = ("module a\nsig A {}\n", "module b\nopen a\nfact { some A }\n");
        std::fs::write(&a, a_src).unwrap();
        std::fs::write(&b, b_src).unwrap();
        let wa = alloy_core::parse_everything_from_text(&a, a_src).unwrap();
        let t = target_of(&wa, selection_anchor(a_src, 1, 4).unwrap()).unwrap();
        // `A` in b.als resolves to a.als's sig: one occurrence in that file, none in a.als itself
        let wb = alloy_core::parse_everything_from_text(&b, b_src).unwrap();
        assert_eq!(occurrences(&wb, &t).len(), 1);
        assert_eq!(occurrences(&wa, &t).len(), 0);
        let names: Vec<String> = als_files_in_dir(&dir.to_string_lossy()).iter().map(|p| Path::new(p).file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, vec!["a.als".to_string(), "b.als".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
