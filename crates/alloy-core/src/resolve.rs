//! Port of the name-reference part of `CompModule.find(pos)` + `Expr.referenced()` on the *surface* tree
//! (before semantic resolution), restricted to the root module. Used by the language server's
//! `textDocument/definition` (G5.4e).
//!
//! Java counterparts: `CompModule.find` (the `Name` at a position), `ExprVar`/`ExprBADJOIN` resolution
//! done by `CompModule.resolveAll`. Scope rules implemented here: locals (quantifier/comprehension
//! declarations, `let`, function and predicate parameters) shadow global names; globals are the sigs,
//! fields, functions, predicates, macros and assertions declared in the root module.
//! Names of the direct `open`s are resolved by `resolve_in_world` (unqualified, and `alias/name`).
//! Module header parameters (`module m [A, B]`) of the root module are sigs in root scope (Java `CompModule` params).
//! Not yet: macro parameters (they resolve to nothing).

use crate::loader::LoadedModule;
use crate::syntax::{contains, BinOp, CommandTarget, Decl, Expr, ExprKind, Func, Loc, Module, Paragraph, SigDecl, Span, SigExtends};

/// What a name refers to (subset of Java `Sig`/`Field`/`Func`/`Macro`/`Assert`/`ExprVar` classes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclKind {
    Sig,
    Field,
    Fun,
    Pred,
    Macro,
    Assert,
    /// Quantifier, comprehension, `let` or parameter variable.
    Local,
}

/// The declaration a name reference resolves to: its kind and the source range of its name
/// (Java `referenced().pos()`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolved {
    pub kind: DeclKind,
    pub name_span: Span,
    /// Java `referenced().pos()`: the whole declaration (sig: name .. closing brace; field: decl;
    /// fun/pred/assert/macro: keyword .. body end). Locals: the name itself.
    pub decl_span: Span,
}

/// Global declarations in source order: (name, kind, name span, declaration span, module index).
struct Globals {
    entries: Vec<(String, DeclKind, Span, Span, usize)>,
}

impl Globals {
    /// Java precedence when several globals share a name is not modelled; sigs win over fields,
    /// fields over functions, and so on. Within one kind the first declaration wins.
    /// `only`: restrict to the declarations of one module (qualified `alias/name`).
    fn lookup(&self, name: &str, only: Option<usize>) -> Option<(usize, Resolved)> {
        let rank = |k: DeclKind| match k {
            DeclKind::Sig => 0,
            DeclKind::Field => 1,
            DeclKind::Fun | DeclKind::Pred => 2,
            DeclKind::Macro => 3,
            DeclKind::Assert => 4,
            DeclKind::Local => 5,
        };
        let mut best: Option<(u8, usize, Resolved)> = None;
        for (n, k, sp, decl, module) in &self.entries {
            if only.map_or(false, |t| t != *module) {
                continue;
            }
            // Java: macro invocations (`overlap[a, b]`) are expanded before name resolution, so they have no referenced()
            if *k == DeclKind::Macro {
                continue;
            }
            if n == name {
                let r = rank(*k);
                if best.map_or(true, |(b, _, _)| r < b) {
                    best = Some((r, *module, Resolved { kind: *k, name_span: *sp, decl_span: *decl }));
                }
            }
        }
        best.map(|(_, m, r)| (m, r))
    }
}

/// Local variables in scope; `None` = a local whose declaration has no usable span (macro parameter).
type Env = Vec<(String, Option<Span>)>;

/// The declaration of the innermost `Name` expression of `m` that contains `pos` (1-based Java `Pos`).
/// `None` if no name is at `pos`, or the name is not declared in the root module.
pub fn resolve_at(m: &Module, pos: Loc) -> Option<Resolved> {
    let globals = collect_globals(m, 0, true);
    resolve_walk(m, &globals, &[], pos).map(|(_, r)| r)
}

/// `resolve_at` for `modules[root]` with the names of the modules it `open`s in scope (Java: the root's
/// declarations first, then each direct open's declarations; an opened module's own opens are not in scope).
/// Returns the index into `modules` of the module that declares the name, with the declaration.
pub fn resolve_in_world(modules: &[LoadedModule], root: usize, pos: Loc) -> Option<(usize, Resolved)> {
    let (globals, aliases) = world_scope(modules, root)?;
    let lm = modules.get(root)?;
    resolve_walk(&lm.module, &globals, &aliases, pos)
}

/// The opened module whose path word (`util/ordering` in `open util/ordering[S] as o`) is at `pos` in `modules[root]`.
/// Java: `find` returns the open's name expression, whose `referenced()` is the `ModuleReference` of the resolved file
/// (`CompModule.Open.setResolvedFilePath`). Implicit opens have no paragraph and never match.
// Java: CompModule.find over visitExpressionsResilient (opens) + Open.setResolvedFilePath
pub fn open_target_at(modules: &[LoadedModule], root: usize, pos: Loc) -> Option<usize> {
    let lm = modules.get(root)?;
    lm.module.paragraphs.iter().enumerate().find_map(|(i, p)| match p {
        Paragraph::Open(o) if contains(o.name_span, pos) => lm.opens.iter().find(|ro| ro.paragraph == Some(i)).map(|ro| ro.target),
        _ => None,
    })
}

/// Java: the root module's `open`s that refer to the module `target` (matched by `key_of(path)`, the caller's
/// module identity), as the spans Java's `findAllReferences` reports for a `ModuleReference`: the path word of an
/// `open`, and the whole `enum` declaration for the implicit `open util/ordering` of an enum (Java `addEnum`).
/// Implicit opens without a paragraph never match.
// Java: CompModule.addEnum (ExprVar.make(pos, "util/ordering")), Open.setResolvedFilePath
pub fn open_spans_to(modules: &[LoadedModule], root: usize, key_of: &dyn Fn(&str) -> String, target: &str) -> Vec<Span> {
    let Some(lm) = modules.get(root) else {
        return Vec::new();
    };
    lm.opens
        .iter()
        .filter(|ro| modules.get(ro.target).map_or(false, |m| key_of(&m.path) == target))
        .filter_map(|ro| match lm.module.paragraphs.get(ro.paragraph?)? {
            Paragraph::Open(o) => Some(o.name_span),
            Paragraph::Enum(e) => Some(e.span),
            _ => None,
        })
        .collect()
}

/// Whether the declaration span `decl` of module `module` is an enum value (an atom of `enum E { a, b }`).
pub fn is_enum_value(modules: &[LoadedModule], module: usize, decl: Span) -> bool {
    modules.get(module).map_or(false, |lm| {
        lm.module.paragraphs.iter().any(|p| matches!(p, Paragraph::Enum(e) if e.value_spans.contains(&decl)))
    })
}

/// The root-module declaration whose name is at `pos` (a declaration, not a use). Java: `CompModule.find` on a
/// declaration returns the declaration itself, so its `referenced()` target is the declaration span.
pub fn decl_name_at(modules: &[LoadedModule], root: usize, pos: Loc) -> Option<Resolved> {
    let lm = modules.get(root)?;
    collect_globals(&lm.module, root, true)
        .entries
        .into_iter()
        .find(|(_, k, sp, _, module)| *module == root && *k != DeclKind::Macro && contains(*sp, pos))
        .map(|(_, kind, name_span, decl_span, _)| Resolved { kind, name_span, decl_span })
}

/// The local variable (quantifier, comprehension or `let` declaration) whose name is at `pos`; its target is the
/// name itself (Java: `find` on a local declaration gives the `ExprVar`, whose `referenced()` is its own name).
pub fn local_decl_at(modules: &[LoadedModule], root: usize, pos: Loc) -> Option<Resolved> {
    let (globals, aliases) = world_scope(modules, root)?;
    let lm = modules.get(root)?;
    let mut w = Walker { pos, globals: &globals, aliases: &aliases, env: Vec::new(), found: None, done: false, all: None, decls: Vec::new() };
    for p in &lm.module.paragraphs {
        w.paragraph(p);
    }
    w.decls.into_iter().find(|sp| contains(*sp, pos)).map(|sp| Resolved { kind: DeclKind::Local, name_span: sp, decl_span: sp })
}

/// Every name occurrence of `modules[root]` (Java: `visitExpressionsResilient` over the root module) with the
/// declaration it resolves to (`None` = unresolved). The span is the occurrence's span; `run name` and scope
/// sig names are included with their own spans. Used by `textDocument/references` (G5.4g).
pub fn all_name_refs(modules: &[LoadedModule], root: usize) -> Vec<(Span, Option<(usize, Resolved)>)> {
    let Some((globals, aliases)) = world_scope(modules, root) else {
        return Vec::new();
    };
    let Some(lm) = modules.get(root) else {
        return Vec::new();
    };
    let mut w = Walker { pos: Loc { line: 0, col: 0 }, globals: &globals, aliases: &aliases, env: Vec::new(), found: None, done: false, all: Some(Vec::new()), decls: Vec::new() };
    for p in &lm.module.paragraphs {
        w.paragraph(p);
    }
    w.all.unwrap_or_default()
}

/// The names in scope of `modules[root]`: its own declarations, then the declarations of its direct opens
/// (explicit opens first, the implicit ones after), and the `alias` table for qualified names.
fn world_scope(modules: &[LoadedModule], root: usize) -> Option<(Globals, Vec<(String, usize)>)> {
    let lm = modules.get(root)?;
    let mut globals = collect_globals(&lm.module, root, true);
    // Explicit opens before the implicit `open util/integer` (whose `next` would otherwise win; Java answers the
    // explicit module for `t1.next` under `open util/ordering [Time] as timeOrder`)
    let explicit = lm.opens.iter().filter(|o| o.paragraph.is_some());
    let implicit = lm.opens.iter().filter(|o| o.paragraph.is_none());
    for o in explicit.chain(implicit) {
        if let Some(opened) = modules.get(o.target) {
            globals.entries.extend(collect_globals(&opened.module, o.target, false).entries);
        }
    }
    // Java: `alias/name` names the declarations of the module opened under that alias
    let aliases: Vec<(String, usize)> = lm.opens.iter().map(|o| (o.alias.clone(), o.target)).collect();
    Some((globals, aliases))
}

fn resolve_walk(m: &Module, globals: &Globals, aliases: &[(String, usize)], pos: Loc) -> Option<(usize, Resolved)> {
    let mut w = Walker { pos, globals, aliases, env: Vec::new(), found: None, done: false, all: None, decls: Vec::new() };
    for p in &m.paragraphs {
        if w.done {
            break;
        }
        w.paragraph(p);
    }
    w.found
}

/// The sig paragraph that declares the name at `name_span`, with that name's index in `names`.
/// Java: the `Sig` object `referenced()` returns for a sig reference.
pub fn sig_decl_of_name(m: &Module, name_span: Span) -> Option<(&SigDecl, usize)> {
    for p in &m.paragraphs {
        if let Paragraph::Sig(s) = p {
            for (i, sp) in s.name_spans.iter().enumerate() {
                if sp.start == name_span.start && sp.end == name_span.end {
                    return Some((s, i));
                }
            }
        }
    }
    None
}

/// The field declaration whose name is at `name_span`: its sig paragraph, the `Decl` and the name's index.
/// Java: the `Field` object `referenced()` returns (`Field.decl()` / `labelPos`).
pub fn field_decl_of_name(m: &Module, name_span: Span) -> Option<(&SigDecl, &Decl, usize)> {
    for p in &m.paragraphs {
        if let Paragraph::Sig(s) = p {
            for d in &s.fields {
                if let Some(i) = d.name_spans.iter().position(|sp| sp.start == name_span.start && sp.end == name_span.end) {
                    return Some((s, d, i));
                }
            }
        }
    }
    None
}

/// The `pred`/`fun` paragraph whose name is at `name_span` (Java: the `Func` `referenced()` returns).
pub fn func_decl_of_name(m: &Module, name_span: Span) -> Option<&Func> {
    m.paragraphs.iter().find_map(|p| match p {
        Paragraph::Pred(f) | Paragraph::Fun(f) if f.name_span.start == name_span.start && f.name_span.end == name_span.end => Some(f),
        _ => None,
    })
}

/// The named `assert` paragraph whose name is at `name_span` (Java: the `Assert` `referenced()` returns).
pub fn assert_decl_of_name(m: &Module, name_span: Span) -> Option<&crate::syntax::Assert> {
    m.paragraphs.iter().find_map(|p| match p {
        Paragraph::Assert(a) if a.name_span.is_some_and(|sp| sp.start == name_span.start && sp.end == name_span.end) => Some(a),
        _ => None,
    })
}

/// `is_root`: the module being resolved in; only its header parameters are in scope (an opened module's
/// parameters are bound to the open's arguments, not visible to the opening module).
fn collect_globals(m: &Module, module: usize, is_root: bool) -> Globals {
    let mut entries = Vec::new();
    if let (true, Some(h)) = (is_root, &m.header) {
        for (n, sp) in h.params.iter().zip(&h.param_spans) {
            entries.push((n.clone(), DeclKind::Sig, *sp, *sp));
        }
    }
    for p in &m.paragraphs {
        match p {
            Paragraph::Sig(s) => {
                // Java: Sig.pos = name .. closing brace (WHERE attribute), per name
                for (i, n) in s.names.iter().enumerate() {
                    if let Some(sp) = s.name_spans.get(i) {
                        let decl = Span { start: sp.start, end: s.end };
                        entries.push((n.clone(), DeclKind::Sig, *sp, decl));
                    }
                }
                for d in &s.fields {
                    push_decl_names(&mut entries, d, DeclKind::Field);
                }
            }
            Paragraph::Pred(f) => entries.push((f.name.clone(), DeclKind::Pred, f.name_span, func_span(f))),
            Paragraph::Fun(f) => entries.push((f.name.clone(), DeclKind::Fun, f.name_span, func_span(f))),
            Paragraph::Macro(mc) => {
                let decl = Span { start: mc.loc, end: mc.end };
                entries.push((mc.name.clone(), DeclKind::Macro, mc.name_span, decl));
            }
            Paragraph::Assert(a) => {
                if let (Some(n), Some(sp)) = (&a.name, a.name_span) {
                    entries.push((n.clone(), DeclKind::Assert, sp, Span { start: a.loc, end: a.end }));
                }
            }
            // Java: CompModule.addEnum adds the enum sig (pos = its name) and each value as an `one sig` (pos = the value)
            Paragraph::Enum(e) => {
                entries.push((e.name.clone(), DeclKind::Sig, e.name_span, e.name_span));
                for (v, sp) in e.values.iter().zip(&e.value_spans) {
                    entries.push((v.clone(), DeclKind::Sig, *sp, *sp));
                }
            }
            Paragraph::Open(_) | Paragraph::Fact(_) | Paragraph::Command(_) => {}
        }
    }
    Globals { entries: entries.into_iter().map(|(n, k, s, d)| (n, k, s, d, module)).collect() }
}

/// Java: `Func.pos` = `pred`/`fun` keyword .. body end.
fn func_span(f: &Func) -> Span {
    Span { start: f.loc, end: f.end }
}

/// Java: `Field.pos` = `Decl.span()` (its keywords and names .. the bounding expression).
fn push_decl_names(entries: &mut Vec<(String, DeclKind, Span, Span)>, d: &Decl, kind: DeclKind) {
    for (i, n) in d.names.iter().enumerate() {
        if let Some(sp) = d.name_spans.get(i) {
            entries.push((n.clone(), kind, *sp, Span { start: d.loc, end: d.end }));
        }
    }
}

struct Walker<'g> {
    pos: Loc,
    globals: &'g Globals,
    /// Direct opens: (alias, module index) for qualified names.
    aliases: &'g [(String, usize)],
    env: Env,
    found: Option<(usize, Resolved)>,
    /// Set once the name at `pos` was reached (its result is in `found`, possibly `None`).
    done: bool,
    /// Collect mode (`all_name_refs`): every name occurrence with its resolution, `pos` is ignored.
    all: Option<Vec<(Span, Option<(usize, Resolved)>)>>,
    /// Name spans of the local declarations walked so far (quantifier, comprehension and `let` variables).
    decls: Vec<Span>,
}

impl Walker<'_> {
    fn paragraph(&mut self, p: &Paragraph) {
        match p {
            Paragraph::Sig(s) => {
                // Java: `sig A, B extends C { f: T } { fact }` builds one `Sig` per name, all sharing the parents,
                // the fields and the appended fact (Alloy.cup `Sig`), and `visitExpressionsResilient` visits them
                // once per Sig (CompModule.java `sigs.values()`): every use in them is reported once per name.
                for _ in 0..s.name_spans.len().max(1) {
                    // Field declarations bind nothing: their names are globals, not locals.
                    for d in &s.fields {
                        self.expr(&d.expr);
                    }
                    match &s.extends {
                        Some(SigExtends::Extends(e)) => self.expr(e),
                        Some(SigExtends::In(v)) | Some(SigExtends::Equal(v)) => self.exprs(v),
                        None => {}
                    }
                    if let Some(f) = &s.appended_fact {
                        self.exprs(f);
                    }
                }
            }
            Paragraph::Fact(f) => self.exprs(&f.body),
            Paragraph::Pred(f) | Paragraph::Fun(f) => {
                let mark = self.env.len();
                for d in &f.params {
                    self.decl(d);
                }
                // Parameters are in scope for the result type and the body; bind them after walking
                // their bounds (`decl` binds as it goes, so the bounds see earlier parameters too).
                if let Some(r) = &f.ret {
                    self.expr(r);
                }
                self.expr(&f.body);
                self.env.truncate(mark);
            }
            Paragraph::Assert(a) => self.exprs(&a.body),
            // Java: visitExpressionsResilient does not reach macro bodies, so names inside `let m[a] = ...`
            // (and macro invocations in them) get no definition. Only the macro's own name is a declaration.
            Paragraph::Macro(_) => {}
            Paragraph::Command(c) => {
                if let CommandTarget::Block(v) = &c.target {
                    self.exprs(v);
                }
                // `run name`: the name is a reference to a pred/fun/assert of the root module
                if let (CommandTarget::Name(n), Some(sp)) = (&c.target, c.target_span) {
                    self.name_ref(sp, n);
                }
                // `for 2 Book`: the scope's sig name is a reference to a root-module sig
                for ts in &c.scopes.typescopes {
                    if let Some(sp) = ts.sig_span {
                        self.name_ref(sp, &ts.sig);
                    }
                }
            }
            // Java: visitExpressionsResilient does not visit `open` arguments (`open util/ordering [Book]`
            // answers no definition for `Book`)
            Paragraph::Open(_) => {}
            Paragraph::Enum(_) => {}
        }
    }

    /// A name occurrence at `span`: in collect mode it is recorded, otherwise it is the answer when `span` holds `pos`.
    fn name_ref(&mut self, span: Span, raw: &str) {
        let r = self.resolve(raw);
        match self.all.as_mut() {
            Some(all) => all.push((span, r)),
            None if contains(span, self.pos) => {
                self.found = r;
                self.done = true;
            }
            None => {}
        }
    }

    /// Walks a declaration's bound, then brings its names into scope (for the rest of the enclosing scope).
    fn decl(&mut self, d: &Decl) {
        self.expr(&d.expr);
        for (i, n) in d.names.iter().enumerate() {
            if let Some(sp) = d.name_spans.get(i) {
                self.decls.push(*sp);
            }
            self.env.push((n.clone(), d.name_spans.get(i).copied()));
        }
    }

    fn exprs(&mut self, v: &[Expr]) {
        for e in v {
            if self.done {
                return;
            }
            self.expr(e);
        }
    }

    fn expr(&mut self, e: &Expr) {
        if self.done {
            return;
        }
        match &e.kind {
            ExprKind::Name(n) => self.name_ref(e.span, n),
            ExprKind::Const(_) | ExprKind::Num(_) | ExprKind::Str(_) => {}
            ExprKind::Unary(_, a) | ExprKind::Paren(a) => self.expr(a),
            ExprKind::Binary(op, a, b) => {
                // Java: a sig name as the left operand of `<:` (`A <: f`) gets no referenced() in find
                if !(*op == BinOp::DomainRestrict && matches!(a.kind, ExprKind::Name(_))) {
                    self.expr(a);
                }
                self.expr(b);
            }
            ExprKind::BoxJoin(a, args) => {
                self.expr(a);
                self.exprs(args);
            }
            ExprKind::Quant(_, decls, body) | ExprKind::Compr(decls, body) => {
                let mark = self.env.len();
                for d in decls {
                    self.decl(d);
                }
                self.expr(body);
                self.env.truncate(mark);
            }
            ExprKind::Let(binds, body) => {
                let mark = self.env.len();
                for b in binds {
                    self.expr(&b.expr);
                    let len = b.name.chars().count() as i32;
                    let sp = Span { start: b.loc, end: Loc { line: b.loc.line, col: b.loc.col + len } };
                    self.decls.push(sp);
                    self.env.push((b.name.clone(), Some(sp)));
                }
                self.expr(body);
                self.env.truncate(mark);
            }
            ExprKind::IfElse(a, b, c) => {
                self.expr(a);
                self.expr(b);
                self.expr(c);
            }
            ExprKind::Block(v) => self.exprs(v),
        }
    }

    /// Java: a bare name is a local if one is in scope, otherwise a declaration of the module or of its direct opens.
    /// `this/` and `@` prefixes are dropped; `alias/name` looks in the module opened as `alias`; other qualified names
    /// (`util/ordering`) are not resolved here.
    fn resolve(&self, raw: &str) -> Option<(usize, Resolved)> {
        let mut n = raw.strip_prefix('@').unwrap_or(raw);
        n = n.strip_prefix("this/").unwrap_or(n);
        if let Some((prefix, rest)) = n.split_once('/') {
            if rest.contains('/') {
                return None;
            }
            let (_, target) = self.aliases.iter().find(|(a, _)| a == prefix)?;
            return self.globals.lookup(rest, Some(*target));
        }
        for (name, sp) in self.env.iter().rev() {
            if name == n {
                return sp.map(|s| (0, Resolved { kind: DeclKind::Local, name_span: s, decl_span: s }));
            }
        }
        self.globals.lookup(n, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(src: &str, line: i32, col: i32) -> Option<Resolved> {
        let m = crate::parser::parse_module("t.als", src).unwrap();
        resolve_at(&m, Loc { line, col })
    }

    #[test]
    fn enum_values_resolve_to_their_atom_declaration() {
        // `a` in the fact (line 2, col 13) -> the atom `a` of `enum E { a, b }` (line 1, col 10..11)
        let src = "enum E { a, b }
fact { some a }
";
        let atom = Span { start: Loc { line: 1, col: 10 }, end: Loc { line: 1, col: 11 } };
        let r = at(src, 2, 13).expect("enum value resolves");
        assert_eq!((r.kind, r.decl_span), (DeclKind::Sig, atom));
        let w = crate::parse_everything_from_text(std::path::Path::new("t.als"), src).unwrap();
        assert!(is_enum_value(&w.modules, 0, atom));
        assert!(!is_enum_value(&w.modules, 0, Span { start: Loc { line: 1, col: 1 }, end: Loc { line: 1, col: 5 } }));
    }

    fn resolves_sigs_fields_params_and_quantifier_vars() {
        let src = "sig A { f: set B }\nsig B {}\nfun g[x: A]: set B { x.f }\nfact { all y: A | y.f in B }\n";
        let sp = |l, c| Span { start: Loc { line: l, col: c }, end: Loc { line: l, col: c + 1 } };
        // `set B` in the field declaration -> sig B (line 2, col 5)
        let sig_b = Span { start: Loc { line: 2, col: 5 }, end: Loc { line: 2, col: 9 } };
        assert_eq!(at(src, 1, 16), Some(Resolved { kind: DeclKind::Sig, name_span: sp(2, 5), decl_span: sig_b }));
        // `x` in the body -> the parameter (line 3, col 7)
        assert_eq!(at(src, 3, 22), Some(Resolved { kind: DeclKind::Local, name_span: sp(3, 7), decl_span: sp(3, 7) }));
        // `f` in the body -> field f (line 1, col 9)
        assert_eq!(at(src, 3, 24), Some(Resolved { kind: DeclKind::Field, name_span: sp(1, 9), decl_span: Span { start: Loc { line: 1, col: 9 }, end: Loc { line: 1, col: 17 } } }));
        // `y` in the fact body -> the quantifier variable (line 4, col 12)
        assert_eq!(at(src, 4, 19), Some(Resolved { kind: DeclKind::Local, name_span: sp(4, 12), decl_span: sp(4, 12) }));
        // a space between names resolves to nothing
        assert_eq!(at(src, 3, 21), None);
    }

    #[test]
    fn resolves_module_header_parameters_as_root_sigs() {
        // `B` in the module header is at line 1, col 14; the use in `sig S` (line 2, col 16) answers it.
        let src = "module m [A, B]
sig S { f: set B }
";
        let sp = Span { start: Loc { line: 1, col: 14 }, end: Loc { line: 1, col: 15 } };
        assert_eq!(at(src, 2, 16), Some(Resolved { kind: DeclKind::Sig, name_span: sp, decl_span: sp }));
    }

    #[test]
    fn resolves_names_in_sig_extends_clauses() {
        let src = "abstract sig Name {}
sig Alias, Group extends Name { }
sig In in Name {}
";
        // `Name` after `extends` (line 2, col 27) -> the abstract sig's name (line 1, col 14)
        assert_eq!(at(src, 2, 27).map(|r| (r.kind, r.name_span.start)), Some((DeclKind::Sig, Loc { line: 1, col: 14 })));
        assert_eq!(at(src, 3, 9).map(|r| r.kind), None);
    }

    #[test]
    fn unknown_and_qualified_names_do_not_resolve() {
        let src = "sig A {}\nfact { all x: A | x in Nope }\nfact { util/ordering in A }\n";
        assert_eq!(at(src, 2, 27), None);
        assert_eq!(at(src, 3, 9), None);
    }
}

#[cfg(test)]
mod opened_tests {
    use super::*;

    #[test]
    fn resolves_names_of_direct_opens_unqualified_and_by_alias() {
        // `o/first` (line 3, col 15) is `first` of util/ordering, opened as `o`; `A.next` finds its `next`
        let src = "open util/ordering[A] as o
sig A {}
fact { some o/first and some A.next }
";
        let mods = crate::loader::load_root_source(std::path::Path::new("t.als"), src).unwrap();
        let (m, r) = resolve_in_world(&mods, 0, Loc { line: 3, col: 15 }).expect("o/first resolves");
        assert_eq!(r.kind, DeclKind::Fun);
        assert_eq!(mods[m].path, "models/util/ordering.als");
        let (m2, r2) = resolve_in_world(&mods, 0, Loc { line: 3, col: 32 }).expect("A.next resolves");
        assert_eq!((m2, r2.kind), (m, DeclKind::Fun));
        // the root's own sig still resolves to the root module
        assert_eq!(resolve_in_world(&mods, 0, Loc { line: 3, col: 30 }).map(|(m, r)| (m, r.kind)), Some((0, DeclKind::Sig)));
    }
}

