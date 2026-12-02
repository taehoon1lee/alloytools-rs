//! Port of the text forms of `edu.mit.csail.sdg.ast.Expr.toString` (`toString(sb, -1)`), `ExprUnary`,
//! `ExprBinary`, `ExprCall`, `ExprConstant`, `ExprVar` and `Type.toString`, as used inside Java's `ExprBadCall`
//! messages (`ExprBadCall.make`, `ExprChoice.complain`).
//!
//! Only the forms whose Java text is known are printed. [`expr_text`] returns `None` for anything else (quantifiers,
//! comprehensions, `let`, `if-then-else`, blocks, builtins, sequence/negation casts), so the caller can fall back
//! instead of printing a guessed string.

use crate::jtype::JType;
use crate::sema::{Model, RExpr};
use crate::syntax::{BinOp, Const, Mult, UnOp};

/// Java `Expr.toString(sb, -1)`; `None` when the form is not ported.
// Java: Expr.toString (indent < 0 form)
pub fn expr_text(model: &Model, e: &RExpr) -> Option<String> {
    match e {
        // Java: ExprVar.toString -> label
        RExpr::Sig(id) => model.sigs.get(*id as usize).map(|s| s.label.clone()),
        RExpr::Field(id) => model.fields.get(*id as usize).map(|f| f.label.clone()),
        RExpr::Local(id) => model.locals.get(*id as usize).cloned(),
        RExpr::Const(c) => Some(const_text(model, *c)),
        // Java: ExprConstant.toString -> NUMBER prints the number
        RExpr::Num(n) => Some(n.to_string()),
        // Java: ExprConstant.toString -> STRING prints the literal
        RExpr::Str(s) => Some(s.clone()),
        RExpr::Un(op, sub) => unary_text(model, *op, sub),
        RExpr::Bin(op, l, r) => {
            let (l, r) = (expr_text(model, l)?, expr_text(model, r)?);
            // Java: ExprBinary.toString -> left + " " + op.label + " " + right
            Some(format!("{l} {} {r}", bin_label(*op)?))
        }
        // Java: ExprCall.toString -> fun.label, then `[args]` when there are arguments
        RExpr::Call(fid, args, _) => {
            let label = model.funcs.get(*fid as usize)?.label.clone();
            if args.is_empty() {
                return Some(label);
            }
            let mut parts = Vec::with_capacity(args.len());
            for a in args {
                parts.push(expr_text(model, a)?);
            }
            Some(format!("{label}[{}]", parts.join(", ")))
        }
        _ => None,
    }
}

/// Java `ExprConstant.Op.toString()` / `Sig.toString()` for the constants the parser produces.
fn const_text(model: &Model, c: Const) -> String {
    match c {
        Const::Univ => "univ".into(),
        Const::Iden => "iden".into(),
        Const::None => "none".into(),
        Const::SigInt => model.sigs.get(crate::sema::SIG_INT as usize).map_or("Int".into(), |s| s.label.clone()),
        Const::SigString => model.sigs.get(crate::sema::SIG_STRING as usize).map_or("String".into(), |s| s.label.clone()),
        Const::This => "this".into(),
        Const::IntMin => "min".into(),
        Const::IntMax => "max".into(),
        Const::IntNext => "next".into(),
    }
}

/// Java `ExprUnary.toString(sb, -1)`: casts and prime have their own shape, the others print
/// `op.label + " " + sub` (`some `, `set `, ... for the `*OF` ops; the label is the Java `Op` label).
// Java: ExprUnary.toString
fn unary_text(model: &Model, op: UnOp, sub: &RExpr) -> Option<String> {
    let s = expr_text(model, sub)?;
    Some(match op {
        // Java CAST2SIGINT: `Int[` sub `]`
        UnOp::SigInt => format!("Int[{s}]"),
        // Java PRIME: `(` sub `)'`
        UnOp::Prime => format!("({s})'"),
        // Java SOMEOF/LONEOF/ONEOF/SETOF/EXACTLYOF print `some `/`lone `/`one `/`set `/`exactly `
        UnOp::Some | UnOp::Lone | UnOp::One | UnOp::Set | UnOp::ExactlyOf => {
            let kw = match op {
                UnOp::Some => "some",
                UnOp::Lone => "lone",
                UnOp::One => "one",
                UnOp::Set => "set",
                _ => "exactly",
            };
            format!("{kw} {s}")
        }
        // Java default branch: `op.toString() + ' ' + sub`
        UnOp::Not => format!("! {s}"),
        UnOp::No => format!("no {s}"),
        UnOp::Card => format!("# {s}"),
        UnOp::Transpose => format!("~ {s}"),
        UnOp::Closure => format!("^ {s}"),
        UnOp::ReflClosure => format!("* {s}"),
        UnOp::Always => format!("always {s}"),
        UnOp::Eventually => format!("eventually {s}"),
        UnOp::Historically => format!("historically {s}"),
        UnOp::Once => format!("once {s}"),
        UnOp::Before => format!("before {s}"),
        UnOp::After => format!("after {s}"),
        // Not verified against Java's text yet (Seq, Neg, IntCast, ...).
        UnOp::Seq | UnOp::Neg | UnOp::IntCast => return None,
    })
}

/// Java `ExprBinary.Op.label` for the operators Rust models one-to-one.
// Java: ExprBinary.Op (label strings)
fn bin_label(op: BinOp) -> Option<String> {
    Some(
        match op {
            BinOp::Or => "||",
            BinOp::Iff => "<=>",
            BinOp::Implies => "=>",
            BinOp::And => "&&",
            BinOp::Until => "until",
            BinOp::Releases => "releases",
            BinOp::Since => "since",
            BinOp::Triggered => "triggered",
            BinOp::Equals => "=",
            BinOp::In => "in",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::Plus => "+",
            BinOp::Minus => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::IntPlus => "@+",
            BinOp::IntMinus => "@-",
            BinOp::Intersect => "&",
            BinOp::Override => "++",
            BinOp::Join => ".",
            BinOp::DomainRestrict => "<:",
            BinOp::RangeRestrict => ":>",
            BinOp::Shl => "<<",
            BinOp::Sha => ">>",
            BinOp::Shr => ">>>",
            // Java ARROW labels: `left-mult` + "->" + `right-mult`, e.g. "->", "->some", "some->one".
            BinOp::Arrow(l, r) => return Some(format!("{}->{}", mult_text(l), mult_text(r))),
        }
        .to_string(),
    )
}

fn mult_text(m: Mult) -> &'static str {
    match m {
        Mult::Set => "",
        Mult::One => "one",
        Mult::Lone => "lone",
        Mult::Some => "some",
    }
}

/// Java `Type.toString()` for a relational type without the `PrimitiveBoolean` flag: `{` + the products (each
/// `A->B` of sig labels) joined by `, ` + `}`. Java's `fold()` (abstract-parent folding) is not ported.
// Java: Type.toString
pub fn type_text(model: &Model, t: &JType) -> String {
    let products: Vec<String> = t
        .entries
        .iter()
        .map(|p| {
            p.iter()
                .map(|id| model.sigs.get(*id as usize).map_or(String::from("?"), |s| s.label.clone()))
                .collect::<Vec<_>>()
                .join("->")
        })
        .collect();
    format!("{{{}}}", products.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sema::{build, FuncId, SIG_INT};
    use std::path::Path;

    fn model(src: &str) -> Model {
        let mods = crate::loader::load_root_source(Path::new("t.als"), src).unwrap();
        build(&mods).unwrap()
    }

    fn sig(m: &Model, label: &str) -> u32 {
        m.sigs.iter().position(|s| s.label == label).expect("sig") as u32
    }

    fn func(m: &Model, label: &str) -> FuncId {
        m.funcs.iter().position(|f| f.label == label).expect("func") as FuncId
    }

    fn local(m: &Model, name: &str) -> u32 {
        m.locals.iter().position(|n| n == name).expect("local") as u32
    }

    // The sequence golden: `this/inds[s]` is an ExprCall with one argument `s`.
    #[test]
    fn call_with_argument_prints_label_and_bracketed_args() {
        let m = model("sig Seq { inds: set Int }\nfun inds [s: Seq] : set Int { s.inds }\n");
        let e = RExpr::Call(func(&m, "this/inds"), vec![RExpr::Local(local(&m, "s"))], Default::default());
        assert_eq!(expr_text(&m, &e).as_deref(), Some("this/inds[s]"));
    }

    // Java `Int[1]` is CAST2SIGINT over the number 1.
    #[test]
    fn sig_int_cast_of_number_prints_int_brackets() {
        let m = model("sig A {}\n");
        let e = RExpr::Un(UnOp::SigInt, Box::new(RExpr::Num(1)));
        assert_eq!(expr_text(&m, &e).as_deref(), Some("Int[1]"));
    }

    // Java ExprBinary JOIN prints `left . right` with spaces around the operator.
    #[test]
    fn join_prints_with_spaces() {
        let m = model("sig Seq { inds: set Int }\n");
        let e = RExpr::Bin(
            BinOp::Join,
            Box::new(RExpr::Sig(sig(&m, "this/Seq"))),
            Box::new(RExpr::Field(0)),
        );
        // The field label is the model's (`sig.label + "." + name`), printed as Java's ExprVar label.
        let field = m.fields[0].label.clone();
        assert_eq!(expr_text(&m, &e), Some(format!("this/Seq . {field}")));
    }

    #[test]
    fn arrow_multiplicities_follow_java_labels() {
        let m = model("sig A {}\n");
        let a = RExpr::Sig(sig(&m, "this/A"));
        let b = RExpr::Const(Const::Univ);
        let e = RExpr::Bin(BinOp::Arrow(Mult::Some, Mult::One), Box::new(a.clone()), Box::new(b.clone()));
        assert_eq!(expr_text(&m, &e).as_deref(), Some("this/A some->one univ"));
        let plain = RExpr::Bin(BinOp::Arrow(Mult::Set, Mult::Set), Box::new(a), Box::new(b));
        assert_eq!(expr_text(&m, &plain).as_deref(), Some("this/A -> univ"));
    }

    #[test]
    fn unsupported_forms_return_none() {
        let m = model("sig A {}\n");
        let e = RExpr::Block(vec![]);
        assert_eq!(expr_text(&m, &e), None);
    }

    // Java Type.toString: `{this/SeqIdx}` for a single sig, products joined by `->`.
    #[test]
    fn type_prints_braced_sig_labels() {
        let m = model("sig SeqIdx {}\nsig A {}\n");
        let single = JType { entries: vec![vec![sig(&m, "this/SeqIdx")]] };
        assert_eq!(type_text(&m, &single), "{this/SeqIdx}");
        let product = JType { entries: vec![vec![sig(&m, "this/A"), sig(&m, "this/SeqIdx")]] };
        assert_eq!(type_text(&m, &product), "{this/A->this/SeqIdx}");
        let int = JType { entries: vec![vec![SIG_INT]] };
        assert_eq!(type_text(&m, &int), "{Int}");
    }
}
