"""Generate the GUI (visualizer) goldens with the official Java Alloy 6.2.0. See harness/SCHEMA_VIZ.md.

Run by the environment builder (Opus) only. The loop must NOT regenerate or edit these files.

  python harness/gen_golden_viz.py            # inputs (if missing) + harness/viz/cases.json + harness/golden_viz/
  python harness/gen_golden_viz.py --verify   # determinism self-test: re-run the oracle (reverse order) vs goldens
Options: --force-inputs (re-solve the XML inputs), --filter SUBSTR (model id; only with --verify)

Steps
  1. every command that is SAT in harness/golden/ is solved again by Java (sat4j, default options) and written
     the way SimpleGUI writes it (macros = root.getAllReachableUserDefinedFunc(), no <source>)
     -> harness/viz/inputs/<model>__<cmd>.xml
  2. cases = each input x state (every state of a temporal trace, at most MAX_STATES) x variant:
       default            fresh VizState (what the visualizer shows first)
       magic              "Magic Layout" button (MagicLayout + MagicColor)
       thm=<stem>         every .thm theme in the model's directory ("Load Theme"); the .thm files are
                          snapshotted into harness/viz/themes/ so the goldens do not depend on reference/
       proj=<Type>        default theme, projected over the first projectable non-builtin type with atoms whose
                          projected graph is not the "every atom is hidden" node (else the first such type)
  3. synthetic cases (harness/viz/synthetic/, added 2026-12-01 after a code review found gaps the corpus never hits):
       thm=syn-a/b/c      generated themes (fontsize, palettes, original atom names, hidePrivate/hideMeta/hideSkolem,
                          every-node shapes incl. double/triple octagons, all relations as attributes, edge styles)
                          on every 13th static input
       synthetic/unicode  4 static inputs whose first two user sigs are renamed S\uFF21 / S\U0001F600 (Java orders
                          strings by UTF-16 code unit, which differs from UTF-8 byte order) x default/magic/syn-b
  4. VizOracle --batch -> harness/golden_viz/<case>.json ; harness/viz/quick.txt = deterministic smoke subset
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from common import GOLDEN_DIR, ROOT, eprint, golden_name, load_corpus, load_json, run_proc
from viz_common import (GOLDEN_VIZ, VIZ_CASES, VIZ_DIR, VIZ_INPUTS, VIZ_QUICK, VIZ_SYNTHETIC, VIZ_THEMES,
                        case_golden_name, ensure_oracle, first_diff, input_xml_name, oracle_cmd)

MAX_STATES = 12
HIDDEN = "Due to your theme settings, every atom is hidden."


def rel(p: Path) -> str:
    return p.resolve().relative_to(ROOT).as_posix()


def run_oracle_lines(mode: str, lines: list[str], timeout_s: float = 7200) -> list[dict]:
    """Feeds TSV lines to one oracle JVM; returns one JSON doc per line (in order)."""
    import subprocess

    p = subprocess.run(oracle_cmd(mode), cwd=str(ROOT), input="\n".join(lines) + "\n", capture_output=True,
                       text=True, encoding="utf-8", errors="replace", timeout=timeout_s)
    docs = [json.loads(l) for l in p.stdout.splitlines() if l.startswith("{")]
    if p.returncode != 0 or len(docs) != len(lines):
        raise SystemExit(f"VizOracle {mode} failed rc={p.returncode} ({len(docs)}/{len(lines)} docs)\n"
                         + p.stderr[-2000:])
    return docs


def sat_commands():
    """(entry, golden command doc) for every SAT command in harness/golden, in corpus order."""
    out = []
    for e in load_corpus():
        g = load_json(GOLDEN_DIR / golden_name(e["id"]))
        if not g or g.get("status") != "ok":
            continue
        for c in g.get("commands", []):
            if c.get("status") == "SAT":
                out.append((e, c))
    return out


def make_inputs(force: bool) -> list[dict]:
    VIZ_INPUTS.mkdir(parents=True, exist_ok=True)
    todo, items = [], []
    for e, c in sat_commands():
        xml = VIZ_INPUTS / input_xml_name(e["id"], c["index"])
        meta = xml.with_suffix(".meta.json")
        items.append({"id": e["id"], "path": e["path"], "cmd": c["index"], "xml": xml, "meta": meta})
        if force or not xml.exists() or not (load_json(meta) or {}).get("ok"):
            todo.append(items[-1])  # failed solves are retried on every run
    if todo:
        eprint(f"solving {len(todo)} SAT commands with Java to produce input XMLs ...")
        docs = run_oracle_lines("--dump-xml", [f"{it['path']}\t{it['cmd']}\t{rel(it['xml'])}" for it in todo])
        for it, d in zip(todo, docs):
            if not d.get("ok"):
                eprint(f"  no input for {it['id']}#{it['cmd']}: {d.get('error')}")
                it["xml"].unlink(missing_ok=True)
                d = {"ok": False, "error": d.get("error")}
            it["meta"].write_text(json.dumps(d, indent=1), encoding="utf-8")
    keep = {it["xml"].name for it in items} | {it["meta"].name for it in items}
    for f in VIZ_INPUTS.iterdir():
        if f.name not in keep:
            eprint(f"  pruning stale input {f.name}")
            f.unlink()
    ok = []
    for it in items:
        m = load_json(it["meta"]) or {}
        if m.get("ok") and it["xml"].exists():
            it.update(temporal=bool(m.get("temporal")), trace_length=int(m.get("trace_length") or 1))
            ok.append(it)
    eprint(f"{len(ok)}/{len(items)} SAT commands have an input XML")
    return ok


def snapshot_themes(inputs: list[dict]) -> dict[Path, Path]:
    """Copies every .thm next to an input's model into harness/viz/themes/ (unique, stable names)."""
    VIZ_THEMES.mkdir(parents=True, exist_ok=True)
    snap = {}
    for it in inputs:
        for t in sorted((ROOT / it["path"]).parent.glob("*.thm")):
            if t in snap:
                continue
            dst = VIZ_THEMES / (rel(t.parent).replace("/", "__") + "__" + t.name)
            data = t.read_bytes()
            if not dst.exists() or dst.read_bytes() != data:
                dst.write_bytes(data)
            snap[t] = dst
    used = set(snap.values())
    for f in VIZ_THEMES.glob("*.thm"):
        if f not in used:
            f.unlink()
    return snap


def base_cases(inputs: list[dict]) -> list[dict]:
    cases = []
    snap = snapshot_themes(inputs)
    for it in inputs:
        model_dir = (ROOT / it["path"]).parent
        themes = sorted(model_dir.glob("*.thm"))
        states = list(range(min(it["trace_length"], MAX_STATES))) if it["temporal"] else [0]
        for st in states:
            variants = [("default", "default", "-"), ("magic", "magic", "-")]
            variants += [(f"thm={t.stem}", f"thm:{rel(snap[t])}", "-") for t in themes]
            for variant, theme, project in variants:
                cases.append(dict(model=it["id"], cmd=it["cmd"], state=st, variant=variant, theme=theme,
                                  project=project, xml=rel(it["xml"]), temporal=it["temporal"]))
    return cases


SYNTHETIC_THEMES = {
    "syn-a": """<?xml version="1.0"?>
<alloy>
<view nodetheme="Martha" edgetheme="Neon" useOriginalAtomNames="yes" fontsize="18">
<defaultnode shape="Dbl Octagon" style="Bold"/>
<defaultedge style="Dashed"/>
</view>
</alloy>
""",
    "syn-b": """<?xml version="1.0"?>
<alloy>
<view nodetheme="Tol" edgetheme="Standard" hidePrivate="no" hideMeta="no" fontsize="9">
<defaultnode shape="Tpl Octagon" color="Green" numberatoms="no"/>
<defaultedge attribute="yes" color="Blue"/>
</view>
</alloy>
""",
    "syn-c": """<?xml version="1.0"?>
<alloy>
<view nodetheme="Standard" edgetheme="Classic" hideSkolem="yes" fontsize="30">
<defaultnode shape="Lined Diamond" style="Dotted" color="Yellow"/>
<defaultedge style="Bold" merge="no" weight="3"/>
</view>
</alloy>
""",
}


def static_inputs(inputs: list[dict]) -> list[dict]:
    return sorted((it for it in inputs if not it["temporal"]), key=lambda it: (it["id"], it["cmd"]))


def write_if_changed(p: Path, text: str) -> None:
    p.parent.mkdir(parents=True, exist_ok=True)
    if not p.exists() or p.read_text(encoding="utf-8") != text:
        p.write_text(text, encoding="utf-8", newline="\n")


def unicode_variant(xml: str) -> str | None:
    """Renames the first two user sigs to S\uFF21 / S\U0001F600 (labels only; everything refers to IDs)."""
    import re

    labels = []
    for m in re.finditer(r'<sig label="this/([^"]+)"', xml):
        if m.group(1) not in labels:
            labels.append(m.group(1))
    if len(labels) < 2:
        return None
    out = xml
    for old, new in zip(labels[:2], ["S\uFF21", "S\U0001F600"]):
        out = out.replace(f'<sig label="this/{old}"', f'<sig label="this/{new}"')
    return out


def synthetic_cases(inputs: list[dict]) -> list[dict]:
    """Generated themes and Unicode-renamed inputs (see the module docstring)."""
    themes_dir, inputs_dir = VIZ_SYNTHETIC / "themes", VIZ_SYNTHETIC / "inputs"
    for name, text in SYNTHETIC_THEMES.items():
        write_if_changed(themes_dir / f"{name}.thm", text)
    cases = []
    for it in static_inputs(inputs)[::13]:
        for name in SYNTHETIC_THEMES:
            cases.append(dict(model=it["id"], cmd=it["cmd"], state=0, variant=f"thm={name}",
                              theme=f"thm:{rel(themes_dir / (name + '.thm'))}", project="-",
                              xml=rel(it["xml"]), temporal=False))
    picked = 0
    for it in static_inputs(inputs)[3::17]:
        text = unicode_variant(it["xml"].read_text(encoding="utf-8"))
        if text is None:
            continue
        dst = inputs_dir / it["xml"].name
        write_if_changed(dst, text)
        for variant, theme in [("default", "default"), ("magic", "magic"),
                               ("thm=syn-b", f"thm:{rel(themes_dir / 'syn-b.thm')}")]:
            cases.append(dict(model=f"synthetic/unicode/{it['id']}", cmd=it["cmd"], state=0, variant=variant,
                              theme=theme, project="-", xml=rel(dst), temporal=False))
        picked += 1
        if picked == 4:
            break
    return [finish(c) for c in cases]


def finish(c: dict) -> dict:
    c["id"] = f"{c['model']}#{c['cmd']}@{c['state']}/{c['variant']}"
    c["golden"] = case_golden_name(c["model"], c["cmd"], c["state"], c["variant"])
    return c


def batch_line(c: dict) -> str:
    return "\t".join([c["id"], c["xml"], str(c["state"]), c["theme"], c["project"]])


def generate(force_inputs: bool) -> int:
    ensure_oracle()
    inputs = make_inputs(force_inputs)
    cases = [finish(c) for c in base_cases(inputs)]
    eprint(f"running VizOracle on {len(cases)} base cases ...")
    docs = run_oracle_lines("--batch", [batch_line(c) for c in cases])
    by_id = {c["id"]: d for c, d in zip(cases, docs)}

    # projection cases: among the projectable, non-builtin types with atoms (default case's model, in order),
    # prefer the first one whose projected graph shows something; fall back to the first candidate
    cands = []
    for c in cases:
        if c["variant"] != "default" or by_id[c["id"]].get("status") != "ok":
            continue
        group = [finish(dict(c, variant=f"proj={t['name']}", theme="default", project=t["name"]))
                 for t in by_id[c["id"]]["model"]["original_types"]
                 if t["can_project"] and t["atom_count"] > 0 and not t["is_builtin"]]
        if group:
            cands.append(group)
    flat = [p for g in cands for p in g]
    eprint(f"running VizOracle on {len(flat)} projection candidates ...")
    cand_docs = {p["id"]: d for p, d in zip(flat, run_oracle_lines("--batch", [batch_line(p) for p in flat]))}

    def hidden(d):
        nodes = (d.get("graph") or {}).get("nodes") or []
        return len(nodes) == 1 and (nodes[0].get("labels") or [""])[0] == HIDDEN

    proj = []
    for g in cands:
        ok_visible = [p for p in g if cand_docs[p["id"]].get("status") == "ok" and not hidden(cand_docs[p["id"]])]
        pick = ok_visible[0] if ok_visible else g[0]
        proj.append(pick)
        by_id[pick["id"]] = cand_docs[pick["id"]]
    eprint(f"{len(proj)} projection cases ({sum(1 for p in proj if hidden(by_id[p['id']]))} still all-hidden)")
    cases += proj

    syn = synthetic_cases(inputs)
    eprint(f"running VizOracle on {len(syn)} synthetic cases ...")
    for c, d in zip(syn, run_oracle_lines("--batch", [batch_line(c) for c in syn])):
        by_id[c["id"]] = d
    cases += syn

    names = [c["golden"] for c in cases]
    if len({n.lower() for n in names}) != len(names):  # Windows file names are case-insensitive
        raise SystemExit("golden file name collision")
    GOLDEN_VIZ.mkdir(parents=True, exist_ok=True)
    for old in GOLDEN_VIZ.glob("*.json"):
        if old.name not in set(names):
            old.unlink()
    for c in cases:
        (GOLDEN_VIZ / c["golden"]).write_text(json.dumps(by_id[c["id"]], separators=(",", ":")) + "\n",
                                              encoding="utf-8")
    cases.sort(key=lambda c: c["id"])
    VIZ_CASES.write_text(json.dumps(cases, indent=1), encoding="utf-8")

    # smoke subset: per variant kind, every k-th ok case (deterministic)
    quick = []
    for kind in ("default", "magic", "thm=", "proj="):
        ks = [c["id"] for c in cases if c["variant"].startswith(kind) and by_id[c["id"]].get("status") == "ok"]
        quick += ks[:: max(1, len(ks) // 8)][:8]
    VIZ_QUICK.write_text("# smoke subset of harness/viz/cases.json (generated)\n" + "\n".join(quick) + "\n",
                         encoding="utf-8")

    n_err = sum(1 for d in by_id.values() if d.get("status") != "ok")
    eprint(f"wrote {len(cases)} goldens ({n_err} Java-side errors) -> {rel(GOLDEN_VIZ)}; quick={len(quick)}")
    for c in cases:
        d = by_id[c["id"]]
        if d.get("status") != "ok":
            eprint(f"  java error: {c['id']}: {d.get('error')}")
    return 0


def verify(filt: str | None) -> int:
    """Determinism self-test: the oracle must reproduce every golden (fresh JVM, reverse order)."""
    ensure_oracle()
    cases = json.loads(VIZ_CASES.read_text(encoding="utf-8"))
    if filt:
        cases = [c for c in cases if filt in c["id"]]
    cases = list(reversed(cases))
    docs = run_oracle_lines("--batch", [batch_line(c) for c in cases])
    bad = 0
    for c, d in zip(cases, docs):
        g = load_json(GOLDEN_VIZ / c["golden"])
        diff = first_diff(g, d)
        if diff:
            bad += 1
            if bad <= 10:
                print(f"NONDETERMINISTIC {c['id']}: {diff}")
    print(f"verify: {len(cases) - bad}/{len(cases)} goldens reproduced")
    return 1 if bad else 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--verify", action="store_true")
    ap.add_argument("--force-inputs", action="store_true")
    ap.add_argument("--filter")
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    VIZ_DIR.mkdir(parents=True, exist_ok=True)
    if a.verify:
        return verify(a.filter)
    if a.filter:
        raise SystemExit("--filter is only supported with --verify (goldens are generated as one set)")
    return generate(a.force_inputs)


if __name__ == "__main__":
    sys.exit(main())
