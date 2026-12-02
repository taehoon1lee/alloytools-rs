//! Port of the parts of `edu.mit.csail.sdg.ast.Type` (sig-level relational types) and of
//! `CompModule.applicable` that decide which overloaded function calls are legal.
//!
//! After name resolution (`sema`), Java has typed every expression; a call whose argument types cannot fit the
//! parameter types is an `ExprBadCall`: it is never chosen among overloads, and when no candidate is left the file
//! has a type error ("This cannot be a correct call"). [`check_calls`] reproduces that with Java's types.
//! Types that cannot be computed here are treated as unknown, which keeps the candidate (never a spurious error).

use std::collections::HashMap;

use crate::error::{AlloyError, ErrorKind};
use crate::sema::{CallSpan, FieldId, FuncId, LocalId, Model, RExpr, SigId, SIG_INT, SIG_NONE, SIG_SEQINT, SIG_STRING, SIG_UNIV};
use crate::syntax::{BinOp, Const, Quant, Span, UnOp};

/// `ast.Type` restricted to relational product types.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct JType {
    pub entries: Vec<Vec<SigId>>,
}

impl JType {
    /// `Type.hasTuple`: some product type has no `none` column.
    pub fn has_tuple(&self) -> bool {
        self.entries.iter().any(|e| !e.is_empty() && !e.contains(&SIG_NONE))
    }
    pub fn has_common_arity(&self, o: &JType) -> bool {
        self.entries.iter().any(|a| o.entries.iter().any(|b| a.len() == b.len()))
    }
}

/// The prim-sig hierarchy as Java sees it (UNIV is the parent of every top-level sig, Int and String).
pub struct Hier<'a> {
    pub model: &'a Model,
}

impl Hier<'_> {
    fn parent(&self, s: SigId) -> Option<SigId> {
        match s {
            SIG_UNIV | SIG_NONE => None,
            SIG_INT | SIG_STRING => Some(SIG_UNIV),
            SIG_SEQINT => Some(SIG_INT),
            _ => Some(self.model.sigs[s as usize].parent.unwrap_or(SIG_UNIV)),
        }
    }
    /// `PrimSig.isSameOrDescendentOf`
    pub fn same_or_desc(&self, a: SigId, b: SigId) -> bool {
        if a == SIG_NONE || a == b || b == SIG_UNIV {
            return true;
        }
        if a == SIG_UNIV || b == SIG_NONE {
            return false;
        }
        let mut me = Some(a);
        while let Some(x) = me {
            if x == b {
                return true;
            }
            me = self.parent(x);
        }
        false
    }
    fn isect(&self, a: SigId, b: SigId) -> SigId {
        if self.same_or_desc(a, b) {
            a
        } else if self.same_or_desc(b, a) {
            b
        } else {
            SIG_NONE
        }
    }
    fn is_empty_pt(p: &[SigId]) -> bool {
        p.is_empty() || p.contains(&SIG_NONE)
    }
    fn subtype(&self, x: &[SigId], y: &[SigId]) -> bool {
        (0..x.len()).rev().all(|i| self.same_or_desc(x[i], y[i]))
    }
    /// `Type.add(entries, arities, x)`
    fn add(&self, ee: &mut Vec<Vec<SigId>>, x: Vec<SigId>) {
        if x.is_empty() {
            return;
        }
        let arity = x.len();
        let mut n = ee.len();
        let mut i = ee.len();
        while i > 0 {
            i -= 1;
            if ee[i].len() != arity {
                continue;
            }
            if self.subtype(&x, &ee[i]) {
                return;
            }
            if self.subtype(&ee[i], &x) {
                n -= 1;
                ee.swap(i, n);
                ee.truncate(n);
            }
        }
        ee.push(x);
    }
    pub fn make(&self, s: SigId) -> JType {
        JType { entries: vec![vec![s]] }
    }
    pub fn product(&self, a: &JType, b: &JType) -> JType {
        let mut ee = Vec::new();
        for x in &a.entries {
            for y in &b.entries {
                let n = x.len() + y.len();
                let p = if Self::is_empty_pt(x) || Self::is_empty_pt(y) {
                    vec![SIG_NONE; n]
                } else {
                    let mut v = x.clone();
                    v.extend(y.iter().copied());
                    v
                };
                self.add(&mut ee, p);
            }
        }
        JType { entries: ee }
    }
    /// `Type.merge`: every product type of both
    pub fn merge(&self, a: &JType, b: &JType) -> JType {
        let mut ee = a.entries.clone();
        for x in &b.entries {
            self.add(&mut ee, x.clone());
        }
        JType { entries: ee }
    }
    /// `Type.unionWithCommonArity`
    pub fn union(&self, a: &JType, b: &JType) -> JType {
        let has = |t: &JType, n: usize| t.entries.iter().any(|e| e.len() == n);
        let mut ee = Vec::new();
        for x in &a.entries {
            if has(b, x.len()) {
                self.add(&mut ee, x.clone());
            }
        }
        for x in &b.entries {
            if has(a, x.len()) {
                self.add(&mut ee, x.clone());
            }
        }
        JType { entries: ee }
    }
    pub fn intersect(&self, a: &JType, b: &JType) -> JType {
        let mut ee = Vec::new();
        for x in &a.entries {
            for y in &b.entries {
                if x.len() == y.len() {
                    let mut v: Vec<SigId> = x.iter().zip(y.iter()).map(|(&p, &q)| self.isect(p, q)).collect();
                    if v.contains(&SIG_NONE) {
                        v = vec![SIG_NONE; x.len()];
                    }
                    self.add(&mut ee, v);
                }
            }
        }
        JType { entries: ee }
    }
    /// `Type.intersects`
    pub fn intersects(&self, a: &JType, b: &JType) -> bool {
        a.entries.iter().any(|x| {
            b.entries.iter().any(|y| {
                x.len() == y.len()
                    && !Self::is_empty_pt(x)
                    && !Self::is_empty_pt(y)
                    && x.iter().zip(y.iter()).all(|(&p, &q)| self.isect(p, q) != SIG_NONE)
            })
        })
    }
    pub fn join(&self, a: &JType, b: &JType) -> JType {
        let mut ee = Vec::new();
        for x in &a.entries {
            for y in &b.entries {
                if x.len() > 1 || y.len() > 1 {
                    let n = x.len() + y.len() - 2;
                    let c = self.isect(*x.last().unwrap(), y[0]);
                    let p = if c == SIG_NONE || Self::is_empty_pt(x) || Self::is_empty_pt(y) {
                        vec![SIG_NONE; n]
                    } else {
                        let mut v = x[..x.len() - 1].to_vec();
                        v.extend(y[1..].iter().copied());
                        v
                    };
                    self.add(&mut ee, p);
                }
            }
        }
        JType { entries: ee }
    }
    pub fn transpose(&self, a: &JType) -> JType {
        let mut ee = Vec::new();
        for x in &a.entries {
            if x.len() == 2 {
                self.add(&mut ee, vec![x[1], x[0]]);
            }
        }
        JType { entries: ee }
    }
    pub fn closure(&self, a: &JType) -> JType {
        let mut ans = JType { entries: a.entries.iter().filter(|e| e.len() == 2).cloned().collect() };
        let u = ans.clone();
        let mut uu = u.clone();
        for _ in 0..64 {
            uu = self.join(&uu, &u);
            let old = ans.clone();
            ans = self.union(&ans, &uu);
            if old == ans {
                break;
            }
        }
        ans
    }
    /// `Sig.type()`: a subset sig has the union of its parents' types
    pub fn sig_type(&self, s: SigId) -> JType {
        if s <= SIG_SEQINT || self.model.sigs[s as usize].subset_of.is_empty() {
            return self.make(s);
        }
        let mut t = JType::default();
        for &p in &self.model.sigs[s as usize].subset_of {
            if p == s {
                continue;
            }
            let pt = self.sig_type(p);
            t = self.merge(&t, &pt);
        }
        t
    }
}

/// Java type of a resolved expression (only what overload legality needs).
#[derive(Clone, Debug)]
enum T {
    Rel(JType),
    Int,
    Bool,
}

struct Typer<'a> {
    h: Hier<'a>,
    env: Vec<(LocalId, Option<JType>)>,
    fields: HashMap<FieldId, Option<JType>>,
    rets: HashMap<FuncId, Option<JType>>,
    busy: Vec<FuncId>,
    /// Span of the call that failed to type-check (read by `check_calls` for the error position).
    fail_span: CallSpan,
    /// Java `ExprBadCall.make` text of every candidate of the failing call (set with `fail_span`).
    fail_text: Option<String>,
    /// Several applicable candidates of identical signature (Java `ExprChoice` "ambiguous"): the group and the call.
    fail_ambig: Option<(Vec<FuncId>, CallSpan)>,
    /// Outermost `let` variable whose bound expression holds the failure (Java `ExprLet.make`).
    fail_let: Option<LocalId>,
}

fn strip_mult(e: &RExpr) -> &RExpr {
    match e {
        RExpr::Un(UnOp::Set | UnOp::One | UnOp::Lone | UnOp::Some | UnOp::ExactlyOf, x) => strip_mult(x),
        RExpr::Block(v) if v.len() == 1 => strip_mult(&v[0]),
        other => other,
    }
}

impl Typer<'_> {
    fn rel(&mut self, e: &RExpr) -> Option<JType> {
        match self.ty(e)? {
            T::Rel(t) => Some(t),
            T::Int => Some(self.h.make(SIG_INT)),
            T::Bool => None,
        }
    }
    fn local(&self, l: LocalId) -> Option<JType> {
        self.env.iter().rev().find(|(x, _)| *x == l).and_then(|(_, t)| t.clone())
    }
    fn field(&mut self, f: FieldId) -> Option<JType> {
        if let Some(t) = self.fields.get(&f) {
            return t.clone();
        }
        self.fields.insert(f, None); // recursion guard
        let fd = &self.h.model.fields[f as usize];
        let (owner, this_l, decl) = (fd.owner, fd.this_local, fd.decl.clone());
        let ot = self.h.sig_type(owner);
        self.env.push((this_l, Some(ot.clone())));
        let dt = self.decl_type(&decl);
        self.env.pop();
        let t = dt.map(|d| self.h.product(&ot, &d));
        self.fields.insert(f, t.clone());
        t
    }
    fn decl_type(&mut self, b: &RExpr) -> Option<JType> {
        match b {
            RExpr::Un(UnOp::Seq, x) => {
                let t = self.rel(strip_mult(x))?;
                Some(self.h.product(&self.h.make(SIG_SEQINT), &t))
            }
            _ => self.rel(strip_mult(b)),
        }
    }
    /// return type of a function (`returnDecl.type()`, typed with the parameter types)
    fn ret(&mut self, fid: FuncId) -> Option<JType> {
        if let Some(t) = self.rets.get(&fid) {
            return t.clone();
        }
        if self.busy.contains(&fid) {
            return None;
        }
        self.busy.push(fid);
        let func = &self.h.model.funcs[fid as usize];
        let (params, ret) = (func.params.clone(), func.ret.clone());
        let old = self.env.len();
        for (l, b) in &params {
            let t = self.decl_type(b);
            self.env.push((*l, t));
        }
        let t = ret.as_ref().and_then(|r| self.decl_type(r));
        self.env.truncate(old);
        self.busy.pop();
        self.rets.insert(fid, t.clone());
        t
    }
    fn ty(&mut self, e: &RExpr) -> Option<T> {
        let h = &self.h;
        Some(match e {
            RExpr::Sig(s) => T::Rel(h.sig_type(*s)),
            RExpr::Field(f) => T::Rel(self.field(*f)?),
            RExpr::Local(l) => T::Rel(self.local(*l)?),
            RExpr::Const(c) => match c {
                Const::Univ => T::Rel(h.make(SIG_UNIV)),
                Const::None => T::Rel(h.make(SIG_NONE)),
                Const::Iden => T::Rel(h.product(&h.make(SIG_UNIV), &h.make(SIG_UNIV))),
                Const::SigInt => T::Rel(h.make(SIG_INT)),
                Const::SigString => T::Rel(h.make(SIG_STRING)),
                _ => return None,
            },
            RExpr::Num(_) => T::Int,
            RExpr::Str(_) => T::Rel(h.make(SIG_STRING)),
            RExpr::Un(op, x) => match op {
                UnOp::Card | UnOp::IntCast | UnOp::Neg => T::Int,
                UnOp::SigInt => self.ty(x)?,
                UnOp::Transpose => {
                    let t = self.rel(x)?;
                    T::Rel(self.h.transpose(&t))
                }
                UnOp::Closure | UnOp::ReflClosure => {
                    let t = self.rel(x)?;
                    let c = self.h.closure(&t);
                    if *op == UnOp::ReflClosure {
                        let u = self.h.product(&self.h.make(SIG_UNIV), &self.h.make(SIG_UNIV));
                        T::Rel(self.h.merge(&c, &u))
                    } else {
                        T::Rel(c)
                    }
                }
                UnOp::Set | UnOp::ExactlyOf | UnOp::Prime => self.ty(x)?,
                UnOp::Seq => T::Rel(self.decl_type(e)?),
                _ => T::Bool,
            },
            RExpr::Bin(op, a, b) => match op {
                BinOp::Join => {
                    let (x, y) = (self.rel(a)?, self.rel(b)?);
                    T::Rel(self.h.join(&x, &y))
                }
                BinOp::Arrow(..) => {
                    let (x, y) = (self.rel(a)?, self.rel(b)?);
                    T::Rel(self.h.product(&x, &y))
                }
                BinOp::Plus | BinOp::Override => {
                    let (x, y) = (self.rel(a)?, self.rel(b)?);
                    T::Rel(self.h.union(&x, &y))
                }
                BinOp::Intersect => {
                    let (x, y) = (self.rel(a)?, self.rel(b)?);
                    T::Rel(self.h.intersect(&x, &y))
                }
                BinOp::Minus | BinOp::RangeRestrict => T::Rel(self.rel(a)?),
                BinOp::DomainRestrict => T::Rel(self.rel(b)?),
                BinOp::IntPlus | BinOp::IntMinus | BinOp::Mul | BinOp::Div | BinOp::Rem | BinOp::Shl | BinOp::Shr | BinOp::Sha => {
                    T::Int
                }
                _ => T::Bool,
            },
            RExpr::Ite(_, a, b) => match (self.ty(a)?, self.ty(b)?) {
                (T::Rel(x), T::Rel(y)) => T::Rel(self.h.union(&x, &y)),
                (T::Int, T::Int) => T::Int,
                (T::Bool, T::Bool) => T::Bool,
                (T::Int, T::Rel(y)) | (T::Rel(y), T::Int) => T::Rel(self.h.union(&self.h.make(SIG_INT), &y)),
                _ => return None,
            },
            RExpr::Let(binds, body) => {
                let old = self.env.len();
                for (l, x) in binds {
                    let t = self.rel(x);
                    self.env.push((*l, t));
                }
                let r = self.ty(body);
                self.env.truncate(old);
                r?
            }
            RExpr::Call(fid, _, _) => {
                if self.h.model.funcs[*fid as usize].is_pred {
                    T::Bool
                } else {
                    T::Rel(self.ret(*fid)?)
                }
            }
            RExpr::Block(v) if v.len() == 1 => self.ty(&v[0])?,
            RExpr::Block(_) | RExpr::Disj(_) | RExpr::TotalOrder(_) => T::Bool,
            RExpr::Quant(Quant::Sum, ..) => T::Int,
            RExpr::Quant(..) => T::Bool,
            RExpr::Compr(ds, _) => {
                let old = self.env.len();
                let mut t: Option<JType> = None;
                let mut ok = true;
                for d in ds {
                    let dt = self.decl_type(&d.bound);
                    for &v in &d.vars {
                        self.env.push((v, dt.clone()));
                        match (&t, &dt) {
                            (_, None) => ok = false,
                            (None, Some(x)) => t = Some(x.clone()),
                            (Some(a), Some(x)) => t = Some(self.h.product(a, x)),
                        }
                    }
                }
                self.env.truncate(old);
                if !ok {
                    return None;
                }
                T::Rel(t?)
            }
            RExpr::Choice(c) => {
                let mut t = JType::default();
                for x in c {
                    let xt = self.rel(x)?;
                    t = self.h.merge(&t, &xt);
                }
                T::Rel(t)
            }
        })
    }

    /// Java `ExprChoice.complain` body: `ExprBadCall.make` text of every function the called name denotes, blocks
    /// separated by a blank line. `None` when an argument form has no ported printer (callers fall back).
    // Java: ExprBadCall.make, ExprChoice.complain
    fn bad_call_text(&mut self, sp: &CallSpan, args: &[RExpr]) -> Option<String> {
        if sp.1.is_empty() {
            return None;
        }
        let mut arg_texts = Vec::new();
        for a in args {
            let mut txt = crate::print::expr_text(self.h.model, a)?;
            // Java: Expr.resolve_as_set casts a small-int value (a number literal) with `cast2sigint`
            if matches!(a, RExpr::Num(_)) {
                txt = format!("Int[{txt}]");
            }
            let ty = crate::print::type_text(self.h.model, &self.rel(a)?);
            arg_texts.push((txt, ty));
        }
        let mut blocks = Vec::new();
        for &fid in &sp.1 {
            let f = &self.h.model.funcs[fid as usize];
            let (label, is_pred, params) = (f.label.clone(), f.is_pred, f.params.clone());
            let mut sb = format!("This cannot be a correct call to {} {}", if is_pred { "pred" } else { "fun" }, label);
            sb.push_str(if params.is_empty() { ".
It has no parameters,
" } else { ".
The parameters are
" });
            let old = self.env.len();
            for (l, b) in &params {
                let p = self.decl_type(b);
                self.env.push((*l, p.clone()));
                let name = self.h.model.locals.get(*l as usize)?.clone();
                let ty = crate::print::type_text(self.h.model, &p?);
                sb.push_str(&format!("  {name}: {ty}
"));
            }
            self.env.truncate(old);
            sb.push_str(if args.is_empty() || params.is_empty() { "so the arguments cannot be empty.
" } else { "so the arguments cannot be
" });
            for (txt, ty) in arg_texts.iter().take(params.len()) {
                sb.push_str(&format!("  {txt} (type = {ty})
"));
            }
            blocks.push(sb);
        }
        Some(blocks.join("
"))
    }

    /// `CompModule.applicable(f, args)`
    fn applicable(&mut self, fid: FuncId, args: &[RExpr]) -> bool {
        let params = self.h.model.funcs[fid as usize].params.clone();
        if params.len() != args.len() {
            return params.len() < args.len();
        }
        let old = self.env.len();
        let mut ok = true;
        for ((l, b), a) in params.iter().zip(args) {
            let p = self.decl_type(b);
            self.env.push((*l, p.clone()));
            let (Some(p), Some(a)) = (p, self.rel(a)) else { continue };
            if !a.has_common_arity(&p) || (a.has_tuple() && p.has_tuple() && !self.h.intersects(&a, &p)) {
                ok = false;
                break;
            }
        }
        self.env.truncate(old);
        ok
    }

    /// Visits `e`, removing inapplicable calls from overloads. Returns the label of a call that cannot be legal.
    fn walk(&mut self, e: &mut RExpr, in_choice: bool) -> Result<(), String> {
        match e {
            RExpr::Call(fid, args, sp) => {
                for a in args.iter_mut() {
                    self.walk(a, false)?;
                }
                if !in_choice && !self.applicable(*fid, args) {
                    self.fail_span = sp.clone();
                    self.fail_text = self.bad_call_text(sp, args);
                    return Err(self.h.model.funcs[*fid as usize].label.clone());
                }
            }
            RExpr::Choice(cands) => {
                for c in cands.iter_mut() {
                    self.walk(c, true)?;
                }
                if cands.len() > 1 {
                    let mut keep = Vec::new();
                    let mut bad = None;
                    let mut bad_args: Option<(CallSpan, Vec<RExpr>)> = None;
                    for c in cands.drain(..) {
                        let inner = match &c {
                            RExpr::Choice(v) if v.len() == 1 => &v[0],
                            other => other,
                        };
                        let legal = match inner {
                            RExpr::Call(fid, args, sp) => {
                                let (fid, args) = (*fid, args.clone());
                                let ok = self.applicable(fid, &args);
                                if !ok {
                                    self.fail_span = sp.clone();
                                    bad_args = Some((sp.clone(), args.clone()));
                                    bad = Some(self.h.model.funcs[fid as usize].label.clone());
                                }
                                ok
                            }
                            _ => true,
                        };
                        if legal {
                            keep.push(c);
                        }
                    }
                    if keep.is_empty() {
                        if let Some((sp, args)) = bad_args {
                            self.fail_text = self.bad_call_text(&sp, &args);
                        }
                        return Err(bad.unwrap_or_default());
                    }
                    if keep.len() == 1 {
                        let only = keep.remove(0);
                        *e = match only {
                            RExpr::Choice(mut v) if v.len() == 1 => v.remove(0),
                            other => other,
                        };
                    } else {
                        let calls: Vec<(FuncId, &CallSpan)> = keep
                            .iter()
                            .filter_map(|c| match c {
                                RExpr::Call(f, _, sp) => Some((*f, sp)),
                                RExpr::Choice(v) if v.len() == 1 => match &v[0] {
                                    RExpr::Call(f, _, sp) => Some((*f, sp)),
                                    _ => None,
                                },
                                _ => None,
                            })
                            .collect();
                        if calls.len() == keep.len() {
                            let first = &self.h.model.funcs[calls[0].0 as usize];
                            let same = first.ret.is_some()
                                && calls.iter().all(|(f, _)| {
                                    let g = &self.h.model.funcs[*f as usize];
                                    g.ret == first.ret
                                        && g.is_pred == first.is_pred
                                        && g.params.len() == first.params.len()
                                        && g.params.iter().zip(&first.params).all(|(x, y)| x.1 == y.1)
                                });
                            if same {
                                let group = calls.iter().map(|(f, _)| *f).collect();
                                self.fail_ambig = Some((group, calls[0].1.clone()));
                                return Err(String::new());
                            }
                        }
                        *cands = keep;
                    }
                }
            }
            RExpr::Sig(_) | RExpr::Field(_) | RExpr::Local(_) | RExpr::Const(_) | RExpr::Num(_) | RExpr::Str(_) => {}
            RExpr::Un(_, x) => self.walk(x, false)?,
            RExpr::Bin(_, a, b) => {
                self.walk(a, false)?;
                self.walk(b, false)?;
            }
            RExpr::Ite(c, a, b) => {
                self.walk(c, false)?;
                self.walk(a, false)?;
                self.walk(b, false)?;
            }
            RExpr::Let(binds, body) => {
                let old = self.env.len();
                for (l, x) in binds.iter_mut() {
                    if let Err(n) = self.walk(x, false) {
                        self.fail_let = Some(*l);
                        return Err(n);
                    }
                    let t = self.rel(x);
                    self.env.push((*l, t));
                }
                self.walk(body, false)?;
                self.env.truncate(old);
            }
            RExpr::Quant(_, ds, body) | RExpr::Compr(ds, body) => {
                let old = self.env.len();
                for d in ds.iter_mut() {
                    self.walk(&mut d.bound, false)?;
                    let t = self.decl_type(&d.bound);
                    for &v in &d.vars {
                        self.env.push((v, t.clone()));
                    }
                }
                self.walk(body, false)?;
                self.env.truncate(old);
            }
            RExpr::Block(xs) | RExpr::Disj(xs) | RExpr::TotalOrder(xs) => {
                for x in xs.iter_mut() {
                    self.walk(x, false)?;
                }
            }
        }
        Ok(())
    }
}

/// `ExprChoice.resolveHelper` for the operand of `#`, `no`, `some`, `lone` and `one`: Java resolves it against the
/// union of the candidates' own types (`ExprUnary.resolve`), so every candidate that has a tuple matches, and two or
/// more of them with the smallest weight make the name ambiguous. Other positions need the parent's relevant type
/// and are not checked here.
/// Return type of every function, typed like `returnDecl.type()` (`None` for predicates and untypable returns).
/// Java: `Func.call().type()`, which `A4SolutionWriter.writeInstance` tests with `hasTuple()`.
pub fn func_return_types(model: &Model) -> Vec<Option<JType>> {
    let mut t = Typer { h: Hier { model }, env: Vec::new(), fields: HashMap::new(), rets: HashMap::new(), busy: Vec::new(), fail_span: CallSpan::default(), fail_text: None, fail_ambig: None, fail_let: None };
    (0..model.funcs.len()).map(|f| t.ret(f as FuncId)).collect()
}

pub fn check_ambiguous_names(model: &Model, module_paths: &[String]) -> Result<(), AlloyError> {
    let mut t = Typer { h: Hier { model }, env: Vec::new(), fields: HashMap::new(), rets: HashMap::new(), busy: Vec::new(), fail_span: CallSpan::default(), fail_text: None, fail_ambig: None, fail_let: None };
    for (pos, cands) in &model.set_operand_names {
        // (penalized, is a field, Java's reason line)
        let mut matches: Vec<(bool, bool, String)> = Vec::new();
        let field_match = |t: &mut Typer, f: FieldId, join: bool| {
            let field = &model.fields[f as usize];
            let owner = &model.sigs[field.owner as usize].label;
            // Java `Field` candidate reason: `field S <: f`, or `field S <: this.f` for the implicit join
            let reason = match join {
                true => format!("field {owner} <: this.{}", field.name),
                false => format!("field {owner} <: {}", field.name),
            };
            (true, t.field(f), reason)
        };
        for c in cands {
            // a one-element `Choice` marks a penalized candidate
            let (penalized, c) = match c {
                RExpr::Choice(v) if v.len() == 1 => (true, &v[0]),
                other => (false, other),
            };
            let (is_field, ty, reason) = match c {
                RExpr::Sig(s) => {
                    let label = &model.sigs[*s as usize].label;
                    (false, Some(t.h.sig_type(*s)), format!("sig {label}"))
                }
                RExpr::Call(f, args, _) if args.is_empty() => {
                    let func = &model.funcs[*f as usize];
                    if func.is_pred {
                        continue;
                    }
                    // Java's label is qualified by the module path (`this/` for the root module)
                    let path = match module_paths[func.module].as_str() {
                        "" => "this",
                        p => p,
                    };
                    (false, t.ret(*f), format!("fun {path}/{}", func.name))
                }
                RExpr::Field(f) => field_match(&mut t, *f, false),
                // `this.f` inside a sig fact
                RExpr::Bin(BinOp::Join, a, b) => match (&**a, &**b) {
                    (RExpr::Local(_), RExpr::Field(f)) => field_match(&mut t, *f, true),
                    _ => continue,
                },
                _ => continue,
            };
            if ty.is_some_and(|ty| ty.has_tuple()) && !matches.iter().any(|(_, _, r)| *r == reason) {
                matches.push((penalized, is_field, reason));
            }
        }
        // only the candidates with the smallest weight compete
        if matches.iter().any(|m| !m.0) {
            matches.retain(|m| !m.0);
        }
        if matches.len() > 1 {
            // Java lists sigs and functions before fields
            matches.sort_by_key(|m| m.1);
            let reasons: Vec<String> = matches.into_iter().map(|m| m.2).collect();
            return Err(AlloyError::type_err(
                pos.clone(),
                // Java `ExprChoice`: the message starts with a newline
                format!("\nThis name is ambiguous due to multiple matches:\n{}", reasons.join("\n")),
            ));
        }
    }
    Ok(())
}

/// Java's typecheck of calls: drops overloaded calls whose arguments cannot fit (`ExprBadCall`) and reports a
/// type error when a call has no legal candidate left.
pub fn check_calls(model: &mut Model) -> Result<(), AlloyError> {
    // the typer reads sigs, fields, parameters and return types; the bodies it rewrites are taken out meanwhile
    let field_decls: Vec<RExpr> = model.fields.iter_mut().map(|f| f.decl.clone()).collect();
    let mut bodies: Vec<RExpr> = model.funcs.iter_mut().map(|f| std::mem::replace(&mut f.body, RExpr::Block(Vec::new()))).collect();
    let mut facts: Vec<RExpr> = model.facts.iter_mut().map(|f| std::mem::replace(&mut f.body, RExpr::Block(Vec::new()))).collect();
    let mut asserts: Vec<RExpr> = model.asserts.iter_mut().map(|f| std::mem::replace(&mut f.body, RExpr::Block(Vec::new()))).collect();
    let mut sfacts: Vec<RExpr> = model.sig_facts.iter_mut().map(|f| std::mem::replace(&mut f.1, RExpr::Block(Vec::new()))).collect();
    let mut cmds: Vec<RExpr> = model.commands.iter_mut().map(|c| std::mem::replace(&mut c.formula, RExpr::Block(Vec::new()))).collect();
    let mut decls = field_decls.clone();
    let result = {
        let m: &Model = model;
        let mut t = Typer { h: Hier { model: m }, env: Vec::new(), fields: HashMap::new(), rets: HashMap::new(), busy: Vec::new(), fail_span: CallSpan::default(), fail_text: None, fail_ambig: None, fail_let: None };
        let fail = |name: String, sp: CallSpan, text: Option<String>, ambig: Option<(Vec<FuncId>, CallSpan)>, let_var: Option<LocalId>| {
            if let Some(d) = let_var.and_then(|l| m.local_decls.iter().find(|d| d.local == l)) {
                // Java `ExprLet.make`: the erroneous bound makes the variable's type EMPTY; its own error leads.
                let which = ambig.as_ref().map(|(_, s)| s).unwrap_or(&sp);
                let file = which.0.as_ref().map(|x| x.0.file.clone()).unwrap_or_default();
                let sp2 = d.name_span;
                let shown = if cfg!(windows) { file.replace('/', "\\") } else { file.clone() };
                return AlloyError::new(
                    ErrorKind::Type,
                    Some(crate::error::Pos { file, line: sp2.start.line, col: sp2.start.col }),
                    format!(
                        "This expression failed to be typechecked line {}, column {} ({},{}), filename={}",
                        sp2.start.line, sp2.start.col, sp2.end.line, sp2.end.col - 1, shown
                    ),
                )
                .with_end(sp2.end);
            }
            if let Some((group, sp)) = ambig {
                let names: Vec<String> = group
                    .iter()
                    .map(|f| format!("{} {}", if m.funcs[*f as usize].is_pred { "pred" } else { "fun" }, m.funcs[*f as usize].label))
                    .collect();
                let mut err = AlloyError::new(
                    ErrorKind::Type,
                    sp.0.as_ref().map(|s| s.0.clone()),
                    format!("
This name is ambiguous due to multiple matches:
{}", names.join("
")),
                );
                if let Some(s) = &sp.0 {
                    err = err.with_end(s.1);
                }
                return err;
            }
            let mut err = AlloyError::new(
                ErrorKind::Type,
                sp.0.as_ref().map(|s| s.0.clone()),
                format!(
                    "Name cannot be resolved; possible incorrect function/predicate call; perhaps you used ( ) when you should have used [ ]

{}",
                    text.unwrap_or_else(|| format!("This cannot be a correct call to {name}."))
                ),
            );
            if let Some(s) = &sp.0 {
                err = err.with_end(s.1);
            }
            err
        };
        (|| -> Result<(), AlloyError> {
            for (fi, body) in bodies.iter_mut().enumerate() {
                t.env.clear();
                for (l, b) in &m.funcs[fi].params {
                    let ty = t.decl_type(b);
                    t.env.push((*l, ty));
                }
                t.walk(body, false).map_err(|n| fail(n, std::mem::take(&mut t.fail_span), t.fail_text.take(), t.fail_ambig.take(), t.fail_let.take()))?;
            }
            t.env.clear();
            for e in facts.iter_mut().chain(asserts.iter_mut()).chain(sfacts.iter_mut()).chain(cmds.iter_mut()) {
                t.walk(e, false).map_err(|n| fail(n, std::mem::take(&mut t.fail_span), t.fail_text.take(), t.fail_ambig.take(), t.fail_let.take()))?;
            }
            for (fi, d) in decls.iter_mut().enumerate() {
                t.env.clear();
                t.env.push((m.fields[fi].this_local, Some(t.h.sig_type(m.fields[fi].owner))));
                t.walk(d, false).map_err(|n| fail(n, std::mem::take(&mut t.fail_span), t.fail_text.take(), t.fail_ambig.take(), t.fail_let.take()))?;
            }
            Ok(())
        })()
    };
    for (f, b) in model.funcs.iter_mut().zip(bodies) {
        f.body = b;
    }
    for (f, b) in model.facts.iter_mut().zip(facts) {
        f.body = b;
    }
    for (f, b) in model.asserts.iter_mut().zip(asserts) {
        f.body = b;
    }
    for (f, b) in model.sig_facts.iter_mut().zip(sfacts) {
        f.1 = b;
    }
    for (c, b) in model.commands.iter_mut().zip(cmds) {
        c.formula = b;
    }
    for (f, d) in model.fields.iter_mut().zip(decls) {
        f.decl = d;
    }
    result
}

impl Hier<'_> {
    /// Java `Type.fold()` helper `fold(entries, a, i)`: when `a[i]`'s abstract parent has no children left
    /// outside `entries`, drop the sibling tuples and return `a` with `a[i]` replaced by the parent.
    // Java: Type.fold (private static fold(ArrayList, List, int))
    fn fold_at(&self, entries: &mut Vec<Vec<SigId>>, a: &[SigId], i: usize) -> Option<Vec<SigId>> {
        let parent = self.parent(a[i])?;
        if parent == SIG_UNIV {
            return None;
        }
        let mut subs: Vec<SigId> = (0..self.model.sigs.len() as SigId).filter(|&s| self.parent(s) == Some(parent)).collect();
        let mut to_delete: Vec<Vec<SigId>> = Vec::new();
        for b in entries.iter().rev() {
            if b.len() != a.len() {
                continue;
            }
            for j in 0.. {
                if j >= b.len() {
                    to_delete.push(b.clone());
                    if let Some(p) = subs.iter().position(|&s| s == b[i]) {
                        subs.remove(p);
                    }
                    break;
                }
                if i == j && self.parent(b[j]) != Some(parent) {
                    break;
                }
                if i != j && b[j] != a[j] {
                    break;
                }
            }
        }
        if let Some(p) = subs.iter().position(|&s| s == a[i]) {
            subs.remove(p);
        }
        if !subs.is_empty() {
            return None;
        }
        entries.retain(|e| !to_delete.contains(e));
        if let Some(p) = entries.iter().position(|e| e.as_slice() == a) {
            entries.remove(p);
        }
        let mut folded = a.to_vec();
        folded[i] = parent;
        Some(folded)
    }

    /// `Type.fold()`: merge every product tuple whose column is the full set of direct subsigs of an abstract sig.
    // Java: Type.fold
    pub fn fold(&self, entries: &[Vec<SigId>]) -> Vec<Vec<SigId>> {
        let mut e: Vec<Vec<SigId>> = Vec::new();
        for xx in entries {
            let mut x = xx.clone();
            loop {
                let n = x.len();
                let mut changed = false;
                let mut i = 0;
                while i < n {
                    let bt = x[i];
                    let abstract_parent = match self.parent(bt) {
                        Some(p) if p != SIG_UNIV && self.model.sigs[p as usize].is_abstract => true,
                        _ => false,
                    };
                    if abstract_parent {
                        if let Some(folded) = self.fold_at(&mut e, &x, i) {
                            x = folded;
                            changed = true;
                            continue; // Java: i-- then i++ re-examines the same column
                        }
                    }
                    i += 1;
                }
                if !changed {
                    break;
                }
            }
            e.push(x);
        }
        e
    }

    /// `Type.toString()` (labels keep their `this/` prefix; callers strip it like `Util.tailThis`).
    // Java: Type.toString
    pub fn type_to_string(&self, t: &JType) -> String {
        let parts: Vec<String> = self
            .fold(&t.entries)
            .iter()
            .map(|r| r.iter().map(|&s| self.model.sigs[s as usize].label.as_str()).collect::<Vec<_>>().join("->"))
            .collect();
        format!("{{{}}}", parts.join(", "))
    }

    /// `Type.explain()`: the stored product types (not folded), each `->`-joined, joined by `->`, no braces.
    // Java: Type.explain
    pub fn explain(&self, t: &JType) -> String {
        t.entries
            .iter()
            .map(|r| r.iter().map(|&s| self.model.sigs[s as usize].label.as_str()).collect::<Vec<_>>().join("->"))
            .collect::<Vec<_>>()
            .join("->")
    }
}

/// Java `Sig.explain` line for one field: `Util.tailThis(type.join(f.type).toString())`, where `type` is the
/// sig's own type. `None` when the model does not know the field.
// Java: Sig.explain (realFields loop)
pub fn field_join_text(model: &Model, sig: SigId, field: FieldId) -> Option<String> {
    let mut t = Typer { h: Hier { model }, env: Vec::new(), fields: HashMap::new(), rets: HashMap::new(), busy: Vec::new(), fail_span: CallSpan::default(), fail_text: None, fail_ambig: None, fail_let: None };
    let ft = t.field(field)?;
    let h = Hier { model };
    let joined = h.join(&h.make(sig), &ft);
    Some(h.type_to_string(&joined).replace("this/", ""))
}

/// Java `Func.explain`: `pred ` or `fun ` + the label without `this/`, then a bracketed list of
/// `name : {type}` lines for the parameters (one line per name, `decl.expr.type`, labels keep `this/`), then ` ⟶ {type}` for a function.
/// `None` for receiver functions and for types that cannot be computed here.
// Java: Func.explain
pub fn func_explain_text(model: &Model, fid: FuncId) -> Option<String> {
    let func = model.funcs.get(fid as usize)?;
    if func.owner.is_some() {
        return None;
    }
    let h = Hier { model };
    let mut t = Typer { h: Hier { model }, env: Vec::new(), fields: HashMap::new(), rets: HashMap::new(), busy: Vec::new(), fail_span: CallSpan::default(), fail_text: None, fail_ambig: None, fail_let: None };
    let mut out = String::from(if func.is_pred { "pred " } else { "fun " });
    out.push_str(func.label.strip_prefix("this/").unwrap_or(&func.label));
    if !func.params.is_empty() {
        let mut lines = Vec::new();
        for (l, b) in &func.params {
            let ty = t.decl_type(b)?;
            let name = model.locals.get(*l as usize)?;
            lines.push(format!(" {} : {}", name, h.type_to_string(&ty)));
        }
        out.push_str(" [
");
        out.push_str(&lines.join(",
"));
        out.push_str("
]");
    }
    if !func.is_pred {
        let ret = t.ret(fid)?;
        out.push_str(" ⟶ ");
        out.push_str(&h.type_to_string(&ret));
    }
    Some(out)
}

/// Java `Field.explain`: `private ` when declared private, then `Util.tailThis(label) + " : " +
/// Util.tailThis(type.explain())`, where `type` is the field's full type (owner sig first, e.g. `Book->Name->Addr`).
// Java: Field.explain
pub fn field_explain_text(model: &Model, fid: FieldId) -> Option<String> {
    let fd = model.fields.get(fid as usize)?;
    let mut t = Typer { h: Hier { model }, env: Vec::new(), fields: HashMap::new(), rets: HashMap::new(), busy: Vec::new(), fail_span: CallSpan::default(), fail_text: None, fail_ambig: None, fail_let: None };
    let ft = t.field(fid)?;
    let h = Hier { model };
    let mut out = String::new();
    if fd.is_private {
        out.push_str("private ");
    }
    out.push_str(&fd.name.replace("this/", ""));
    out.push_str(" : ");
    out.push_str(&h.explain(&ft).replace("this/", ""));
    Some(out)
}

/// Java `ExprVar.explain`: `Util.tailThis(type.explain()) + " : " + label`, where `type` is the declared bound of
/// the root-module variable whose declaration name is at `name_span` (`ExprVar.type` = `decl.expr.type`).
/// `None` when no such variable is recorded or its bound cannot be typed here.
// Java: ExprVar.explain
pub fn local_explain_text(model: &Model, name_span: Span) -> Option<String> {
    let pos = model.local_decls.iter().position(|d| d.name_span == name_span)?;
    let d = &model.local_decls[pos];
    let mut t = Typer { h: Hier { model }, env: Vec::new(), fields: HashMap::new(), rets: HashMap::new(), busy: Vec::new(), fail_span: CallSpan::default(), fail_text: None, fail_ambig: None, fail_let: None };
    // Java: an appended sig fact is `all this: Sig | ...`, so a let bound inside it (`let ck = room.currentKey`)
    // may start from `this`; bind each appended fact's `this` to its sig before typing the bounds.
    for (sid, body) in &model.sig_facts {
        if let RExpr::Quant(_, decls, _) = body {
            if let Some(&lid) = decls.first().and_then(|d| d.vars.first()) {
                t.env.push((lid, Some(t.h.sig_type(*sid))));
            }
        }
    }
    // A bound may mention enclosing variables (`let r = s.buffer[p]` inside `pred f[p, s]`): type every variable
    // noted before this one (bounds only refer to earlier locals; `LocalId`s are unique), as the walk would.
    for prev in &model.local_decls[..pos] {
        let ty = t.decl_type(&prev.bound);
        t.env.push((prev.local, ty));
    }
    let ty = t.decl_type(&d.bound)?;
    let label = model.locals.get(d.local as usize)?;
    let h = Hier { model };
    Some(format!("{} : {}", h.explain(&ty).replace("this/", ""), label))
}
