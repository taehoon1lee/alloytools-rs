//! Code lenses, document links and the command list of one Alloy file.
//! Port of `AlloyTextDocumentService.getCommands` (6.2.0 jar), `codeLens`, `documentLink` and `ListAlloyCommands`.
//! Scope: the root module's commands (`getAllCommands` order = source order), as `symbols.rs`.
//! Not yet: the `latestFileUrisWithSyntaxError` clear of getCommands (diagnostics belong to G5.4d).

use alloy_core::syntax::{Loc, Paragraph, Span};
use alloy_core::World;
use serde_json::{json, Value};

use crate::symbols::range;

/// One `Pair<ast.Command, lsp Command>` of Java's `getCommands`.
pub struct FileCommand {
    /// `Command.toString()` (= `CommandInfo.scope_string`), the title of `alloy/commandsListResult`.
    pub title: String,
    /// `Command.pos`: label (or keyword) .. end of the scopes.
    pub pos: Span,
    /// `Command.commandKeyword.pos`: the `run`/`check` keyword.
    pub keyword: Span,
    /// The file URI as the client sent it (`args.get(0)`).
    pub uri: String,
    /// Index of the command in the file (`i` of `getCommands`).
    pub index: usize,
    /// Java `posToPosition(command.pos)`: 0-based (line, character) of the start.
    pub line: i32,
    pub character: i32,
}

impl FileCommand {
    /// The lsp4j `Command` `{title: "Execute", command: "ExecuteAlloyCommand", arguments: [uri, i, line, char]}`.
    pub fn command_json(&self) -> Value {
        json!({
            "title": "Execute",
            "command": "ExecuteAlloyCommand",
            "arguments": [self.uri, self.index, self.line, self.character],
        })
    }
}

/// Java: `getCommands(uri)` over an already parsed module (the caller maps a failed parse to an empty list).
pub fn get_commands(world: &World, uri: &str) -> Vec<FileCommand> {
    let Some(root) = world.modules.first() else {
        return Vec::new();
    };
    let labels = world.commands();
    let mut out = Vec::new();
    let mut index = 0usize;
    for p in &root.module.paragraphs {
        let Paragraph::Command(c) = p else {
            continue;
        };
        let title = labels.get(index).map(|l| l.scope_string.clone()).unwrap_or_default();
        out.push(FileCommand {
            title,
            pos: Span { start: c.start, end: c.end },
            keyword: c.keyword_span,
            uri: uri.to_string(),
            index,
            line: c.start.line - 1,
            character: c.start.col - 1,
        });
        index += 1;
    }
    // Java: `addDefaultCommand` gives a root module without commands one `Default` command at `Pos.UNKNOWN`
    if out.is_empty() {
        if let Some(info) = labels.first() {
            out.push(FileCommand {
                title: info.scope_string.clone(),
                pos: unknown_pos(),
                keyword: unknown_pos(),
                uri: uri.to_string(),
                index: 0,
                line: 0,
                character: 0,
            });
        }
    }
    out
}

/// Java `Pos.UNKNOWN` = `new Pos("", 1, 1)`: line 1, columns 1..2 in the 1-based Rust `Loc`s, i.e. LSP 0:0-0:1.
pub(crate) fn unknown_pos() -> Span {
    Span { start: Loc { line: 1, col: 1 }, end: Loc { line: 1, col: 2 } }
}

/// Java: `codeLens(params)`: one lens per command, range = `createRangeFromPos(command.pos)`.
pub fn code_lenses(cmds: &[FileCommand]) -> Value {
    Value::Array(
        cmds.iter()
            .map(|c| json!({"range": range(c.pos.start, c.pos.end), "command": c.command_json()}))
            .collect(),
    )
}

/// Java: `documentLink(params)`: range = the keyword; target `command:ExecuteAlloyCommand?` + Gson(args).
/// When `new java.net.URI(uri)` throws, Java leaves the target unset (the key is omitted).
pub fn document_links(cmds: &[FileCommand]) -> Value {
    Value::Array(
        cmds.iter()
            .map(|c| {
                let mut link = serde_json::Map::new();
                link.insert("range".into(), range(c.keyword.start, c.keyword.end));
                if java_uri_parses(&c.uri) {
                    let args = gson_json(&c.command_json()["arguments"]);
                    link.insert("target".into(), json!(format!("command:ExecuteAlloyCommand?{args}")));
                }
                Value::Object(link)
            })
            .collect(),
    )
}

/// Java: `ListAlloyCommands` payload of `alloy/commandsListResult`: `{commands: [{title, command}]}`.
pub fn commands_list_result(cmds: &[FileCommand]) -> Value {
    let items: Vec<Value> = cmds.iter().map(|c| json!({"title": c.title, "command": c.command_json()})).collect();
    json!({"commands": items})
}

/// Approximates `new java.net.URI(s)` succeeding: no spaces, control characters or the characters
/// `" < > \ ^ ` { | }`, and every `%` followed by two hex digits. Other non-ASCII characters are legal in Java.
fn java_uri_parses(s: &str) -> bool {
    let b = s.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        if c <= 0x20 || c == 0x7f || b"\"<>\\^`{|}".contains(&c) {
            return false;
        }
        if c == b'%' && !(b.get(i + 1).is_some_and(|d| d.is_ascii_hexdigit()) && b.get(i + 2).is_some_and(|d| d.is_ascii_hexdigit())) {
            return false;
        }
    }
    true
}

/// Gson's default (HTML-safe) serialization of a JSON value: `<`, `>`, `&`, `=` and `'` inside strings become
/// `<`, `>`, `&`, `=`, `'`. Those characters occur only inside strings in our payloads.
fn gson_json(v: &Value) -> String {
    v.to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('=', "\\u003d")
        .replace('\'', "\\u0027")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn lenses_links_and_list_match_java_shapes() {
        let text = "sig A {}\nrun show for 3\nassert n { no none }\ncheck n for 2\n";
        let world = alloy_core::parse_everything_from_text(Path::new("m.als"), text).unwrap();
        let uri = "file:///m.als";
        let cmds = get_commands(&world, uri);
        assert_eq!(cmds.len(), 2);
        assert_eq!(cmds[0].command_json()["arguments"], json!([uri, 0, 1, 0]));
        assert_eq!(cmds[1].command_json()["arguments"], json!([uri, 1, 3, 0]));

        let lens = code_lenses(&cmds);
        assert_eq!(lens[0]["range"]["start"], json!({"line": 1, "character": 0}));
        assert_eq!(lens[0]["range"]["end"], json!({"line": 1, "character": 14}));
        assert_eq!(lens[0]["command"]["command"], "ExecuteAlloyCommand");

        let links = document_links(&cmds);
        assert_eq!(links[0]["range"]["end"], json!({"line": 1, "character": 3}));
        assert_eq!(links[0]["target"], "command:ExecuteAlloyCommand?[\"file:///m.als\",0,1,0]");

        let list = commands_list_result(&cmds);
        assert_eq!(list["commands"][0]["title"], "Run show for 3");
        assert_eq!(list["commands"][1]["command"]["arguments"][1], 1);
    }

    #[test]
    fn gson_escapes_html_characters_and_bad_uris_get_no_target() {
        assert_eq!(gson_json(&json!(["a<b=c", 1])), "[\"a\\u003cb\\u003dc\",1]");
        assert!(!java_uri_parses("file:///a b.als"));
        assert!(java_uri_parses("file:///a%20b.als"));
        assert!(!java_uri_parses("file:///a%zz"));
    }
}
