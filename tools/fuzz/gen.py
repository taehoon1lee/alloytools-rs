"""Random Alloy model generator for differential fuzzing against Java Alloy 6.2.0 (`tools/fuzz/fuzz.py`).

`generate(seed) -> str` is deterministic. Models are small (scopes <= 4) but cover the language broadly: sig
hierarchies (abstract / one / lone / some, extends, in), fields with multiplicities and arrows, Int fields,
util/ordering, quantifiers (disj, bounded by expressions), set and relational operators, comprehensions, let,
if-then-else, cardinalities and integer arithmetic, preds / funs / asserts, run / check commands with scopes
(exactly, int, seq, steps, expect) and Alloy 6 temporal logic (var sigs / fields, primes, LTL and past operators).

Types are tracked by top-level sig so most expressions type-check; the rest are kept on purpose (Java decides what
an error is, Rust must agree).
"""
from __future__ import annotations

import random

LETTERS = "ABCDEFGH"


class Gen:
    def __init__(self, seed: int):
        self.r = random.Random(seed)
        self.temporal = self.r.random() < 0.25
        self.sigs: list[dict] = []      # {name, parent, how ('extends'|'in'|None), abstract, mult, var}
        self.fields: list[dict] = []    # {name, owner, cols: [sig|'Int'], var, text}
        self.preds: list[dict] = []     # {name, params: [(name, sig)]}
        self.funs: list[dict] = []      # {name, params, ret: tuple of tops}
        self.asserts: list[str] = []
        self.ordering: str | None = None
        self.seqs: list[dict] = []      # seq fields {name, owner, elem}
        self.n_var = 0

    # ---------------------------------------------------------------- helpers
    def chance(self, p: float) -> bool:
        return self.r.random() < p

    def pick(self, xs):
        return self.r.choice(xs)

    def sig(self, name: str) -> dict:
        return next(s for s in self.sigs if s["name"] == name)

    def top(self, name: str) -> str:
        if name == "Int":
            return "Int"
        s = self.sig(name)
        while s["parent"] is not None:
            s = self.sig(s["parent"])
        return s["name"]

    def tops(self) -> list[str]:
        return [s["name"] for s in self.sigs if s["parent"] is None]

    def under(self, top: str) -> list[str]:
        return [s["name"] for s in self.sigs if self.top(s["name"]) == top]

    def fresh(self, base: str = "x") -> str:
        self.n_var += 1
        return f"{base}{self.n_var}"

    # ---------------------------------------------------------------- declarations
    def gen_sigs(self):
        n = self.r.randint(2, 5)
        for i in range(n):
            name = LETTERS[i]
            parent, how = None, None
            cands = [s for s in self.sigs if not s["var"]]
            if cands and self.chance(0.4):
                p = self.pick(cands)
                if p["how"] != "in" and self.chance(0.8):
                    parent, how = p["name"], "extends"
                else:
                    parent, how = p["name"], "in"
            var = self.temporal and self.chance(0.25)
            abstract = how != "in" and not var and self.chance(0.2)
            mult = None
            r = self.r.random()
            if r < 0.1:
                mult = "one"
            elif r < 0.17:
                mult = "lone"
            elif r < 0.25:
                mult = "some"
            self.sigs.append({"name": name, "parent": parent, "how": how, "abstract": abstract, "mult": mult,
                              "var": var})

    def col_type(self) -> str:
        if self.chance(0.08):
            return "Int"
        return self.pick([s["name"] for s in self.sigs])

    def gen_fields(self):
        n = self.r.randint(1, 5)
        for i in range(n):
            owner = self.pick(self.sigs)["name"]
            var = self.temporal and self.chance(0.35)
            name = f"f{i}"
            if self.chance(0.06) and not var:
                elem = self.pick([s["name"] for s in self.sigs])
                self.seqs.append({"name": name, "owner": owner, "elem": elem})
                self.fields.append({"name": name, "owner": owner, "cols": ["Int", elem], "var": False,
                                    "text": f"seq {elem}", "seq": True})
                continue
            if self.chance(0.6):
                t = self.col_type()
                m = self.pick(["set", "one", "lone", "some", "set"])
                if t == "Int":
                    m = self.pick(["one", "lone"])
                text, cols = f"{m} {t}", [t]
            else:
                a, b = self.pick([s["name"] for s in self.sigs]), self.pick([s["name"] for s in self.sigs])
                ma = self.pick(["", "", "", "lone ", "one ", "some "])
                mb = self.pick(["", "", "lone ", "one ", "some "])
                text, cols = f"{a} {ma}->{(' ' + mb) if mb else ' '}{b}".replace("  ", " "), [a, b]
                if not ma and not mb and self.chance(0.3):
                    text = f"set {a} -> set {b}"
            self.fields.append({"name": name, "owner": owner, "cols": cols, "var": var, "text": text, "seq": False})

    def field_type(self, f: dict) -> tuple:
        return tuple([self.top(f["owner"])] + [self.top(c) for c in f["cols"]])

    # ---------------------------------------------------------------- expressions
    def leaves(self, ty: tuple, env: list) -> list[str]:
        out = []
        if len(ty) == 1:
            if ty[0] != "Int":
                out += self.under(ty[0])
            out += [v for v, t in env if t == ty[0]]
            if self.ordering and ty[0] == self.ordering:
                out += ["ord/first", "ord/last"]
        for f in self.fields:
            if not f["seq"] and self.field_type(f) == ty:
                out.append(f["name"])
        if len(ty) == 2 and ty[0] == ty[1] and ty[0] != "Int":
            if self.ordering == ty[0]:
                out += ["ord/next", "ord/prev"]
        for fn in self.funs:
            if fn["ret"] == ty and not fn["params"]:
                out.append(fn["name"])
        return out

    def rel(self, ty: tuple, env: list, d: int) -> str:
        """A relational expression whose columns have the top-level sigs `ty`."""
        lv = self.leaves(ty, env)
        if d <= 0 or (lv and self.chance(0.35)):
            if lv:
                e = self.pick(lv)
                if self.temporal and self.chance(0.12):
                    e = f"({e})'" if not e.isidentifier() else e + "'"
                return e
            if len(ty) == 1:
                return "Int" if ty[0] == "Int" else ty[0]
            return "(" + " -> ".join(self.pick(self.under(t)) if t != "Int" else "Int" for t in ty) + ")"
        k = self.r.random()
        n = len(ty)
        # a join: left (.., m) . right (m, ..)
        if k < 0.32:
            m = self.pick(self.tops())
            i = self.r.randint(0, n)
            left, right = ty[:i] + (m,), (m,) + ty[i:]
            if len(left) > 3 or len(right) > 3:
                return self.rel(ty, env, 0)
            if self.chance(0.15) and len(right) >= 2:
                return f"{self.paren(self.rel(right, env, d - 1))}[{self.rel(left, env, d - 1)}]"
            return f"{self.paren(self.rel(left, env, d - 1))}.{self.paren(self.rel(right, env, d - 1))}"
        if k < 0.50:
            op = self.pick(["+", "&", "-", "+", "++"] if n >= 1 else ["+"])
            return f"({self.rel(ty, env, d - 1)} {op} {self.rel(ty, env, d - 1)})"
        if k < 0.58 and n >= 2:
            j = self.r.randint(1, n - 1)
            mults = ["", "", "", "lone ", "some ", "one "]
            a, b = ty[:j], ty[j:]
            return f"({self.rel(a, env, d - 1)} -> {self.rel(b, env, d - 1)})"
        if k < 0.64 and n == 2:
            return f"~{self.paren(self.rel((ty[1], ty[0]), env, d - 1))}"
        if k < 0.70 and n == 2 and ty[0] == ty[1]:
            return f"{self.pick(['^', '*'])}{self.paren(self.rel(ty, env, d - 1))}"
        if k < 0.76 and n >= 2:
            if self.chance(0.5):
                return f"({self.rel(ty[:1], env, d - 1)} <: {self.rel(ty, env, d - 1)})"
            return f"({self.rel(ty, env, d - 1)} :> {self.rel(ty[-1:], env, d - 1)})"
        if k < 0.82 and n <= 2 and "Int" not in ty:
            decls, env2 = [], list(env)
            for t in ty:
                v = self.fresh()
                decls.append(f"{v}: {self.pick(self.under(t))}")
                env2.append((v, t))
            return "{" + ", ".join(decls) + " | " + self.formula(env2, d - 1) + "}"
        if k < 0.87:
            return f"({self.formula(env, d - 1)} => {self.rel(ty, env, d - 1)} else {self.rel(ty, env, d - 1)})"
        if k < 0.91 and n == 1:
            v = self.fresh("l")
            t = self.pick(self.tops())
            return f"(let {v} = {self.rel((t,), env, d - 1)} | {self.rel(ty, env + [(v, t)], d - 1)})"
        if k < 0.95:
            for fn in self.funs:
                if fn["ret"] == ty and fn["params"]:
                    args = ", ".join(self.rel((t,), env, d - 1) for _, t in fn["params"])
                    return f"{fn['name']}[{args}]"
        if self.seqs and n == 1 and self.chance(0.5):
            s = self.pick(self.seqs)
            if self.top(s["elem"]) == ty[0]:
                own = self.rel((self.top(s["owner"]),), env, d - 1)
                return f"{self.paren(own)}.{s['name']}.{self.pick(['elems', 'first', 'last'])}"
        return self.rel(ty, env, 0)

    @staticmethod
    def paren(e: str) -> str:
        return e if e.replace("/", "").replace("'", "").isidentifier() else f"({e})"

    def int_expr(self, env: list, d: int) -> str:
        k = self.r.random()
        int_fields = [f for f in self.fields if f["cols"] == ["Int"]]
        if d <= 0 or k < 0.25:
            return str(self.r.randint(-1, 3))
        if k < 0.55:
            return f"#{self.paren(self.rel((self.pick(self.tops()),), env, d - 1))}"
        if k < 0.65 and int_fields:
            f = self.pick(int_fields)
            return f"{self.paren(self.rel((self.top(f['owner']),), env, d - 1))}.{f['name']}"
        if k < 0.80:
            op = self.pick(["plus", "minus", "mul", "rem", "div"]) if self.chance(0.3) else self.pick(["plus", "minus"])
            return f"{op}[{self.int_expr(env, d - 1)}, {self.int_expr(env, d - 1)}]"
        if k < 0.88:
            v, t = self.fresh(), self.pick(self.tops())
            body = self.int_expr(env + [(v, t)], d - 1)
            return f"(sum {v}: {self.pick(self.under(t))} | {body})"
        if k < 0.94:
            return f"({self.int_expr(env, d - 1)} {self.pick(['+', '-'])} {self.int_expr(env, d - 1)})"
        return f"({self.formula(env, d - 1)} => {self.int_expr(env, d - 1)} else {self.int_expr(env, d - 1)})"

    def formula(self, env: list, d: int) -> str:
        k = self.r.random()
        if d <= 0 or k < 0.30:
            return self.atom(env, max(d, 1))
        if k < 0.48:
            q = self.pick(["all", "some", "no", "one", "lone", "all", "some"])
            t = self.pick(self.tops())
            if self.chance(0.2) and q in ("all", "some", "no"):
                a, b = self.fresh(), self.fresh()
                dom = self.pick(self.under(t))
                return f"({q} disj {a}, {b}: {dom} | {self.formula(env + [(a, t), (b, t)], d - 1)})"
            v = self.fresh()
            dom = self.pick(self.under(t)) if self.chance(0.7) else self.rel((t,), env, 1)
            return f"({q} {v}: {dom} | {self.formula(env + [(v, t)], d - 1)})"
        if k < 0.68:
            op = self.pick(["and", "or", "=>", "<=>", "&&", "||", "implies"])
            return f"({self.formula(env, d - 1)} {op} {self.formula(env, d - 1)})"
        if k < 0.74:
            return f"not {self.formula(env, d - 1)}"
        if k < 0.78:
            return f"({self.formula(env, d - 1)} => {self.formula(env, d - 1)} else {self.formula(env, d - 1)})"
        if k < 0.83 and self.preds:
            p = self.pick(self.preds)
            args = ", ".join(self.rel((t,), env, d - 1) for _, t in p["params"])
            return f"{p['name']}[{args}]"
        if k < 0.87:
            v, t = self.fresh("l"), self.pick(self.tops())
            return f"(let {v} = {self.rel((t,), env, d - 1)} | {self.formula(env + [(v, t)], d - 1)})"
        if self.temporal and k < 0.97:
            u = self.pick(["always", "eventually", "after", "historically", "once", "before"])
            if self.chance(0.3):
                b = self.pick(["until", "releases", "since", "triggered", ";"])
                return f"({self.formula(env, d - 1)} {b} {self.formula(env, d - 1)})"
            return f"({u} {self.formula(env, d - 1)})"
        return self.atom(env, d)

    def atom(self, env: list, d: int) -> str:
        k = self.r.random()
        arity = 1 if self.chance(0.65) else 2
        ty = tuple(self.pick(self.tops()) for _ in range(arity))
        if k < 0.35:
            op = self.pick(["in", "=", "!=", "not in", "in"])
            return f"{self.rel(ty, env, d - 1)} {op} {self.rel(ty, env, d - 1)}"
        if k < 0.6:
            return f"{self.pick(['some', 'no', 'lone', 'one'])} {self.paren(self.rel(ty, env, d - 1))}"
        if k < 0.85:
            op = self.pick(["=", "<", "<=", ">", ">=", "!="])
            return f"{self.int_expr(env, d - 1)} {op} {self.int_expr(env, d - 1)}"
        if self.ordering and k < 0.92:
            o = self.ordering
            return f"ord/{self.pick(['lt', 'gt', 'lte'])}[{self.rel((o,), env, 0)}, {self.rel((o,), env, 0)}]"
        if self.temporal and k < 0.97:
            vs = [f for f in self.fields if f["var"]]
            if vs:
                f = self.pick(vs)
                return f"{f['name']}' {self.pick(['=', 'in'])} {f['name']}"
        return self.pick(["some univ", "no none", "univ in univ"]) if self.chance(0.2) else \
            f"some {self.paren(self.rel(ty, env, d - 1))}"

    # ---------------------------------------------------------------- paragraphs
    def gen_paragraphs(self) -> list[str]:
        out = []
        for i in range(self.r.randint(0, 2)):
            params = [(self.fresh("p"), self.pick(self.tops())) for _ in range(self.r.randint(0, 2))]
            ret = tuple(self.pick(self.tops()) for _ in range(self.r.randint(1, 2)))
            env = list(params)
            body = self.rel(ret, env, 2)
            ps = ", ".join(f"{v}: {self.pick(self.under(t))}" for v, t in params)
            rt = " -> ".join(self.pick(self.under(t)) for t in ret)
            name = f"g{i}"
            out.append(f"fun {name}{'[' + ps + ']' if params else ''}: {'set ' if len(ret) == 1 else ''}{rt} {{\n  {body}\n}}")
            self.funs.append({"name": name, "params": params, "ret": ret})
        for i in range(self.r.randint(0, 3)):
            params = [(self.fresh("p"), self.pick(self.tops())) for _ in range(self.r.randint(0, 2))]
            body = self.formula(list(params), 2)
            ps = ", ".join(f"{v}: {self.pick(self.under(t))}" for v, t in params)
            name = f"q{i}"
            out.append(f"pred {name}{'[' + ps + ']' if params or self.chance(0.3) else ''} {{\n  {body}\n}}")
            self.preds.append({"name": name, "params": params})
        for i in range(self.r.randint(0, 3)):
            out.append(("fact {\n  " if self.chance(0.6) else f"fact F{i} {{\n  ") + self.formula([], 2) + "\n}")
        for i in range(self.r.randint(0, 2)):
            name = f"a{i}"
            out.append(f"assert {name} {{\n  {self.formula([], 2)}\n}}")
            self.asserts.append(name)
        return out

    def scope(self) -> str:
        parts = []
        k = self.r.randint(1, 4)
        base = f"for {k}" if self.chance(0.75) else ""
        for s in self.r.sample(self.sigs, min(len(self.sigs), self.r.randint(0, 2))):
            if s["mult"] == "one" and not self.chance(0.1):
                continue
            if s["var"] and not self.chance(0.15):
                continue
            ex = "exactly " if self.chance(0.3) else ""
            parts.append(f"{ex}{self.r.randint(1, 3)} {s['name']}")
        if self.chance(0.25):
            parts.append(f"{self.r.randint(2, 5)} {self.pick(['int', 'Int'])}")
        if self.seqs and self.chance(0.4):
            parts.append(f"{self.r.randint(1, 3)} seq")
        if (self.temporal and self.chance(0.85)) or self.chance(0.03):
            lo, hi = self.r.randint(1, 3), self.r.randint(1, 4)
            parts.append(self.pick([f"{max(lo, hi)} steps", f"{min(lo, hi)}..{max(lo, hi)} steps", f"1.. steps"])
                         if self.chance(0.9) else f"{self.r.randint(1, 3)} Time")
        if not base and parts:
            return "for " + ", ".join(parts)
        if base and parts:
            return base + " but " + ", ".join(parts)
        return base

    def gen_commands(self) -> list[str]:
        out = []
        for i in range(self.r.randint(1, 4)):
            label = f"c{i}: " if self.chance(0.2) else ""
            k = self.r.random()
            if k < 0.3 and self.preds:
                head = f"run {self.pick(self.preds)['name']}"
            elif k < 0.5 and self.asserts:
                head = f"check {self.pick(self.asserts)}"
            elif k < 0.75:
                head = "run {" + (" " + self.formula([], 2) + " " if self.chance(0.8) else "") + "}"
            else:
                head = "check {" + self.formula([], 2) + "}"
            sc = self.scope()
            exp = f" expect {self.r.randint(0, 1)}" if self.chance(0.1) else ""
            out.append(f"{label}{head}{(' ' + sc) if sc else ''}{exp}")
        return out

    def model(self) -> str:
        self.gen_sigs()
        lines = []
        if self.chance(0.15):
            cands = [s["name"] for s in self.sigs if s["parent"] is None and not s["var"] and s["mult"] != "one"]
            if cands:
                self.ordering = self.pick(cands)
                lines.append(f"open util/ordering[{self.ordering}] as ord")
        if self.chance(0.1):
            lines.append("open util/integer")
        self.gen_fields()
        for s in self.sigs:
            mods = ("var " if s["var"] else "") + ("abstract " if s["abstract"] else "") + (s["mult"] + " " if s["mult"] else "")
            ext = f" {s['how']} {s['parent']}" if s["parent"] else ""
            fs = [f for f in self.fields if f["owner"] == s["name"]]
            body = ", ".join(("var " if f["var"] else "") + f"{f['name']}: {f['text']}" for f in fs)
            fact = ""
            if self.chance(0.12):
                fact = " { " + self.formula([("this", self.top(s["name"]))], 1).replace("(this)", "this") + " }"
            lines.append(f"{mods}sig {s['name']}{ext} {{{(' ' + body + ' ') if body else ''}}}{fact}")
        lines += self.gen_paragraphs()
        lines += self.gen_commands()
        return "\n".join(lines) + "\n"


def generate(seed: int) -> str:
    return f"// fuzz seed {seed}\n" + Gen(seed).model()


if __name__ == "__main__":
    import sys

    for s in (int(a) for a in sys.argv[1:] or ["0"]):
        print(generate(s))
