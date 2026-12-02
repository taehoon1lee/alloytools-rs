//! Port of `edu.mit.csail.sdg.parser.CompFilter` (+ the `CompSym` ids of `Alloy.lex`): turns the Rust lexer's tokens into
//! the exact terminal stream Java's CUP parser reads (`CompFilter.next_token()`), for `lalr::run` (Java's syntax-error text).
//!
//! Java chains four scanners over `CompLexer`: A (label rewrite `ID : RUN/CHECK ID|{`), B (NOT/arrow/`pred/totalOrder`/
//! `fun/add` merges), C (`- NUMBER` merge) and the outer filter (quantifier `NO` -> `NO2`, ...). Each stage here maps
//! a whole vector, which is equivalent because every stage only looks ahead in its input stream.

use crate::cup_tables::sym::*;
use crate::lexer::{Tok, Token};

/// One terminal of Java's stream: `Symbol(sym, left=Pos, right=Pos)`; `name` is the ExprVar label of an `ID`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sym {
    pub sym: i16,
    pub line: i32,
    pub col: i32,
    pub end_line: i32,
    pub end_col: i32,
    pub name: Option<String>,
}

// Java: CompLexer rules (Alloy.lex)
fn tok_sym(t: &Tok) -> i16 {
    match t {
        Tok::Id(_) => ID,
        Tok::Num(_) => NUMBER,
        Tok::Str(_) => STR,
        Tok::Not => NOT,
        Tok::Hash => HASH,
        Tok::And => AND,
        Tok::Ampersand => AMPERSAND,
        Tok::LParen => LPAREN,
        Tok::RParen => RPAREN,
        Tok::Star => STAR,
        Tok::PlusPlus => PLUSPLUS,
        Tok::Plus => PLUS,
        Tok::Comma => COMMA,
        Tok::Arrow => ARROW,
        Tok::Minus => MINUS,
        Tok::Dot => DOT,
        Tok::Slash => SLASH,
        Tok::Range => RANGE,
        Tok::Colon => COLON,
        Tok::Iff => IFF,
        Tok::Lte => LTE,
        Tok::Domain => DOMAIN,
        Tok::Shl => SHL,
        Tok::Lt => LT,
        Tok::Implies => IMPLIES,
        Tok::Equals => EQUALS,
        Tok::Shr => SHR,
        Tok::Sha => SHA,
        Tok::Gte => GTE,
        Tok::Gt => GT,
        Tok::At => AT,
        Tok::LBracket => LBRACKET,
        Tok::RBracket => RBRACKET,
        Tok::Caret => CARET,
        Tok::LBrace => LBRACE,
        Tok::RBrace => RBRACE,
        Tok::Or => OR,
        Tok::Bar => BAR,
        Tok::Tilde => TILDE,
        Tok::Prime => PRIME,
        Tok::TrcSeq => TRCSEQ,
        Tok::Abstract => ABSTRACT,
        Tok::All => ALL,
        Tok::As => AS,
        Tok::Assert => ASSERT,
        Tok::But => BUT,
        Tok::Check => CHECK,
        Tok::Disj => DISJ,
        Tok::Else => ELSE,
        Tok::Enum => ENUM,
        Tok::Exactly => EXACTLY,
        Tok::Expect => EXPECT,
        Tok::Extends => EXTENDS,
        Tok::Fact => FACT,
        Tok::For => FOR,
        Tok::Fun => FUN,
        Tok::Iden => IDEN,
        Tok::SigInt => SIGINT,
        Tok::Int => INT,
        Tok::In => IN,
        Tok::Let => LET,
        Tok::Lone => LONE,
        Tok::Module => MODULE,
        Tok::NoneKw => NONE,
        Tok::No => NO,
        Tok::One => ONE,
        Tok::Open => OPEN,
        Tok::Pred => PRED,
        Tok::Private => PRIVATE,
        Tok::Run => RUN,
        Tok::Seq => SEQ,
        Tok::Set => SET,
        Tok::Sig => SIG,
        Tok::SomeKw => SOME,
        Tok::StringKw => STRING,
        Tok::Sum => SUM,
        Tok::This => THIS,
        Tok::Univ => UNIV,
        Tok::Always => ALWAYS,
        Tok::After => AFTER,
        Tok::Eventually => EVENTUALLY,
        Tok::Historically => HISTORICALLY,
        Tok::Before => BEFORE,
        Tok::Once => ONCE,
        Tok::Releases => RELEASES,
        Tok::Until => UNTIL,
        Tok::Since => SINCE,
        Tok::Triggered => TRIGGERED,
        Tok::Var => VAR,
        Tok::Time => TIME,
        Tok::Eof => EOF,
    }
}

/// Java `CompFilter.merge`: a.pos = a.pos.merge(b.pos), a.sym = sym.
fn merge(mut a: Sym, b: &Sym, sym: i16) -> Sym {
    if (b.line, b.col) < (a.line, a.col) {
        a.line = b.line;
        a.col = b.col;
    }
    if (b.end_line, b.end_col) > (a.end_line, a.end_col) {
        a.end_line = b.end_line;
        a.end_col = b.end_col;
    }
    a.sym = sym;
    a
}

/// A reader over a vector that repeats the final `EOF` forever (JFlex returns `%eofval` on every call after the end).
struct Reader {
    v: Vec<Sym>,
    p: usize,
}

impl Reader {
    fn next(&mut self) -> Sym {
        let i = self.p.min(self.v.len() - 1);
        self.p += 1;
        self.v[i].clone()
    }
}

/// Java `CompFilter` scanner A: `ID : RUN/CHECK ID|{` becomes `RUN/CHECK ID ID|{`.
fn stage_a(input: Vec<Sym>) -> Vec<Sym> {
    let n = input.len();
    let at = |i: usize| input[i.min(n - 1)].sym;
    let mut out = Vec::with_capacity(n);
    let mut i = 0usize;
    while i < n {
        let a = &input[i];
        if a.sym == EOF {
            out.push(a.clone());
            break;
        }
        if a.sym == ID && at(i + 1) == COLON && (at(i + 2) == RUN || at(i + 2) == CHECK) && (at(i + 3) == ID || at(i + 3) == LBRACE) {
            out.push(input[i + 2].clone());
            out.push(a.clone());
            i += 3; // the token after `RUN/CHECK` is read again as the next window's first token
            continue;
        }
        out.push(a.clone());
        i += 1;
    }
    out
}

fn is_name(s: &Sym, label: &str) -> bool {
    s.sym == ID && s.name.as_deref() == Some(label)
}

/// Java `CompFilter` scanner B: merges NOT+op, `pred/totalOrder`, `fun/add`..., and the 15 multiplicity arrows.
fn stage_b(input: Vec<Sym>) -> Vec<Sym> {
    let mut a = Reader { v: input, p: 0 };
    let mut undo: Option<Sym> = None;
    let mut out = Vec::new();
    loop {
        let x = match undo.take() {
            Some(x) => x,
            None => a.next(),
        };
        let done = x.sym == EOF;
        let r = b_step(x, &mut a, &mut undo);
        out.push(r);
        if done {
            break;
        }
    }
    out
}

fn b_step(x: Sym, a: &mut Reader, undo: &mut Option<Sym>) -> Sym {
    match x.sym {
        NOT => {
            let y = a.next();
            let m = match y.sym {
                IN => NOTIN,
                EQUALS => NOTEQUALS,
                LT => NOTLT,
                LTE => NOTLTE,
                GT => NOTGT,
                GTE => NOTGTE,
                _ => {
                    *undo = Some(y);
                    return x;
                }
            };
            merge(x, &y, m)
        }
        PRED => {
            let y = a.next();
            if y.sym != SLASH {
                *undo = Some(y);
                return x;
            }
            let z = a.next();
            if is_name(&z, "totalOrder") {
                return merge(x, &z, TOTALORDER);
            }
            *undo = Some(z); // (the SLASH is dropped, as in Java)
            x
        }
        FUN => {
            let y = a.next();
            if y.sym != SLASH {
                *undo = Some(y);
                return x;
            }
            let z = a.next();
            for (label, s) in [("add", INTADD), ("sub", INTSUB), ("mul", INTMUL), ("div", INTDIV), ("rem", INTREM), ("min", INTMIN), ("max", INTMAX), ("next", INTNEXT)] {
                if is_name(&z, label) {
                    return merge(x, &z, s);
                }
            }
            *undo = Some(z);
            x
        }
        ONE | LONE | SOME | SET => {
            let y = a.next();
            if y.sym != ARROW {
                *undo = Some(y);
                return x;
            }
            let z = a.next();
            let pick = |one: i16, lone: i16, some: i16, any: i16| match z.sym {
                ONE => Some(one),
                LONE => Some(lone),
                SOME => Some(some),
                SET => Some(any),
                _ => None,
            };
            let (r, fallback) = match x.sym {
                ONE => (pick(ONE_ARROW_ONE, ONE_ARROW_LONE, ONE_ARROW_SOME, ONE_ARROW_ANY), ONE_ARROW_ANY),
                LONE => (pick(LONE_ARROW_ONE, LONE_ARROW_LONE, LONE_ARROW_SOME, LONE_ARROW_ANY), LONE_ARROW_ANY),
                SOME => (pick(SOME_ARROW_ONE, SOME_ARROW_LONE, SOME_ARROW_SOME, SOME_ARROW_ANY), SOME_ARROW_ANY),
                _ => (pick(ANY_ARROW_ONE, ANY_ARROW_LONE, ANY_ARROW_SOME, ARROW), ARROW),
            };
            match r {
                Some(s) => merge(x, &z, s),
                None => {
                    *undo = Some(z);
                    merge(x, &y, fallback)
                }
            }
        }
        ARROW => {
            let z = a.next();
            let s = match z.sym {
                ONE => ANY_ARROW_ONE,
                LONE => ANY_ARROW_LONE,
                SOME => ANY_ARROW_SOME,
                SET => ARROW,
                _ => {
                    *undo = Some(z);
                    return x;
                }
            };
            merge(x, &z, s)
        }
        _ => x,
    }
}

/// Java `CompFilter` scanner C: `- NUMBER` becomes one NUMBER unless the `-` follows an operand.
fn stage_c(input: Vec<Sym>) -> Vec<Sym> {
    let mut a = Reader { v: input, p: 0 };
    let mut undo: Option<Sym> = None;
    let mut last: Option<i16> = None;
    let mut out = Vec::new();
    loop {
        let x = match undo.take() {
            Some(x) => x,
            None => a.next(),
        };
        let done = x.sym == EOF;
        let operand_before = matches!(
            last,
            Some(
                RPAREN | RBRACKET | RBRACE | DISJ | TOTALORDER | INT | SUM | ID | NUMBER | STR | IDEN | THIS | INTMIN | INTMAX | INTNEXT | UNIV | SIGINT | NONE
            )
        );
        let r = if !operand_before && x.sym == MINUS {
            let y = a.next();
            if y.sym == NUMBER {
                merge(x, &y, NUMBER)
            } else {
                undo = Some(y);
                x
            }
        } else {
            x
        };
        last = Some(r.sym);
        out.push(r);
        if done {
            break;
        }
    }
    out
}

/// Java `CompFilter.next_token` (outer): `NO ID,.. :` -> `NO2` etc.
fn outer(mut v: Vec<Sym>) -> Vec<Sym> {
    let n = v.len();
    let mut last: Option<i16> = None;
    for i in 0..n {
        let c = match v[i].sym {
            NO => NO2,
            ALL => ALL2,
            SUM => SUM2,
            LONE => LONE2,
            ONE => ONE2,
            SOME => SOME2,
            _ => {
                last = Some(v[i].sym);
                continue;
            }
        };
        if last != Some(COLON) && last != Some(DISJ) {
            let at = |j: usize| v[j.min(n - 1)].sym;
            let mut j = i + 1;
            let mut b = at(j);
            if b == PRIVATE {
                j += 1;
                b = at(j);
            }
            if b == DISJ {
                j += 1;
                b = at(j);
            }
            while b == ID {
                j += 1;
                b = at(j);
                if b == COMMA {
                    j += 1;
                    b = at(j);
                } else if b == COLON {
                    v[i].sym = c;
                    break;
                } else {
                    break;
                }
            }
        }
        last = Some(v[i].sym);
    }
    v
}

/// The terminal stream (ending with `EOF`) that Java's `CompParser` reads for the lexed `tokens`
/// (`tokens` has no trailing `Eof`; `eof` is the position of the end of the text).
pub fn comp_sym_stream(tokens: &[Token], eof: (i32, i32)) -> Vec<Sym> {
    let mut v: Vec<Sym> = tokens
        .iter()
        .map(|t| Sym {
            sym: tok_sym(&t.tok),
            line: t.line,
            col: t.col,
            end_line: t.end_line,
            end_col: t.end_col,
            name: if let Tok::Id(s) = &t.tok { Some(s.clone()) } else { None },
        })
        .collect();
    v.push(Sym { sym: EOF, line: eof.0, col: eof.1, end_line: eof.0, end_col: eof.1, name: None });
    outer(stage_c(stage_b(stage_a(v))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lalr::{run, Outcome};
    use crate::lexer::lex;

    fn syms(src: &str) -> Vec<i16> {
        let toks = lex("t.als", src).expect("lex");
        comp_sym_stream(&toks, (1, 1)).iter().map(|s| s.sym).collect()
    }

    #[test]
    fn merges_like_comp_filter() {
        assert_eq!(syms("a != b"), vec![ID, NOTEQUALS, ID, EOF]);
        assert_eq!(syms("one sig A { f: one B }"), vec![ONE, SIG, ID, LBRACE, ID, COLON, ONE, ID, RBRACE, EOF]);
        assert_eq!(syms("A one -> lone B"), vec![ID, ONE_ARROW_LONE, ID, EOF]);
        assert_eq!(syms("all x: A | x"), vec![ALL2, ID, COLON, ID, BAR, ID, EOF]);
        assert_eq!(syms("a - 1"), vec![ID, MINUS, NUMBER, EOF]);
        assert_eq!(syms("(- 1)"), vec![LPAREN, NUMBER, RPAREN, EOF]);
        assert_eq!(syms("l: run p {"), vec![RUN, ID, ID, LBRACE, EOF]);
    }

    fn collect(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    collect(&p, out);
                } else if p.extension().map_or(false, |x| x == "als") {
                    out.push(p);
                }
            }
        }
    }

    /// Every corpus model the Rust parser accepts is accepted by Java's LALR tables on this stream.
    #[test]
    fn corpus_models_are_accepted_by_the_lalr_tables() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/models");
        let mut files = Vec::new();
        collect(&root, &mut files);
        let (mut ok, mut bad) = (0, Vec::new());
        for f in files {
            let Ok(src) = std::fs::read_to_string(&f) else { continue };
            let Ok(toks) = lex("t.als", &src) else { continue };
            if crate::parser::parse_module(&f.to_string_lossy(), &src).is_err() {
                continue;
            }
            let s: Vec<i16> = comp_sym_stream(&toks, (1, 1)).iter().map(|s| s.sym).collect();
            match run(&s) {
                Outcome::Accepted => ok += 1,
                Outcome::Error { at, .. } => bad.push(format!("{}: error at {at}", f.display())),
                o => bad.push(format!("{}: {o:?}", f.display())),
            }
        }
        assert!(bad.is_empty(), "{} accepted, rejected: {:#?}", ok, &bad[..bad.len().min(10)]);
        assert!(ok > 50, "only {ok} files");
    }
}
