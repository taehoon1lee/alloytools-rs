// Alloy 6 syntax highlighting for CodeMirror (token-level, from the keyword list of Alloy.lex).
import { StreamLanguage, type StringStream } from "@codemirror/language";

const keywords = new Set([
  "abstract", "all", "and", "as", "assert", "but", "check", "disj", "else", "enum", "exactly", "expect",
  "extends", "fact", "for", "fun", "iden", "iff", "implies", "in", "let", "lone", "module", "no", "none",
  "not", "one", "open", "or", "pred", "private", "run", "seq", "set", "sig", "some", "steps", "sum",
  "this", "univ", "var", "always", "eventually", "after", "before", "historically", "once", "since",
  "until", "releases", "triggered", "Int", "int", "String",
]);

interface State {
  inBlockComment: boolean;
}

function token(stream: StringStream, state: State): string | null {
  if (state.inBlockComment) {
    if (stream.skipTo("*/")) {
      stream.next();
      stream.next();
      state.inBlockComment = false;
    } else {
      stream.skipToEnd();
    }
    return "comment";
  }
  if (stream.eatSpace()) return null;
  if (stream.match("//") || stream.match("--")) {
    stream.skipToEnd();
    return "comment";
  }
  if (stream.match("/*")) {
    state.inBlockComment = true;
    return token(stream, state) ?? "comment";
  }
  if (stream.match(/^"(?:[^"\\]|\\.)*"?/)) return "string";
  if (stream.match(/^(?:0x[0-9a-fA-F]+|0b[01]+|\d+)/)) return "number";
  if (stream.match(/^[A-Za-z_][\w'"]*/)) {
    const w = stream.current();
    return keywords.has(w) ? "keyword" : "variableName";
  }
  if (stream.match(/^(?:=>|<=>|->|<:|:>|\+\+|!=|>=|=<|<=|>>>|<<|>>|[~^*#.&|+\-=<>!@'])/)) return "operator";
  stream.next();
  return null;
}

export const alloyLanguage = StreamLanguage.define<State>({
  name: "alloy",
  startState: () => ({ inBlockComment: false }),
  token,
  languageData: { commentTokens: { line: "//", block: { open: "/*", close: "*/" } } },
});
