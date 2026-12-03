"""Shared definitions of the "next instance" judge (harness/SCHEMA_NEXT.md): which cases exist and how one is run.

A case = (file, command index, symmetry, ops). For each op, the op is repeated from the first answer on the latest
answer until UNSAT or `cap` answers (Java solves afresh per op, deterministically; Rust reuses its first answer). Ops follow Java's VizGUI buttons (A4Solution.fork codes):
  N = next() (static "New"), C = New Config (-1), P = New Trace (-2), I = New Init (0), F1/F2 = New Fork at 1/2.
"""
from __future__ import annotations

import glob
import json
from pathlib import Path

from common import (CP_SEP, GOLDEN_DIR, HARNESS, JAR, ORACLE_CLASSES, ROOT, RUST_BIN, golden_name, last_json_line,
                    load_corpus, load_json, run_proc)

NEXT_DIR = HARNESS / "next"
SYNTH_DIR = NEXT_DIR / "models"
GOLDEN_NEXT = HARNESS / "golden_next.json"
TEMPORAL_OPS = "P,C,I,F1,F2"
STATIC_OPS = "N"
CAP_TEMPORAL = 12
CAP_STATIC = 10
FAST_MS = 1500          # corpus commands Java solves faster than this (CLI golden)


def case_id(c: dict) -> str:
    return f"{c['file']}#{c['cmd']}@s{c['symmetry']}"


def make_cases() -> list[dict]:
    cases = []
    # synthetic temporal models: every command, both symmetry settings
    for f in sorted(glob.glob(str(SYNTH_DIR / "*.als"))):
        rel = Path(f).resolve().relative_to(ROOT).as_posix()
        n = Path(f).read_text(encoding="utf-8").count("\nrun ") + Path(f).read_text(encoding="utf-8").count("\ncheck ")
        for i in range(max(n, 1)):
            for sym in (0, 20):
                cases.append({"file": rel, "cmd": i, "symmetry": sym, "ops": TEMPORAL_OPS, "cap": CAP_TEMPORAL})
    # corpus: fast SAT commands (temporal: every op, both symmetries; static: Next with the default symmetry --
    # symmetry 0 is already judged by `check.py --count`)
    for e in sorted(load_corpus(), key=lambda e: e["id"]):
        g = load_json(GOLDEN_DIR / golden_name(e["id"])) or {}
        for c in g.get("commands") or []:
            if c.get("status") != "SAT" or (c.get("total_ms") or 1e9) > FAST_MS:
                continue
            if c.get("temporal"):
                for sym in (0, 20):
                    cases.append({"file": e["path"], "cmd": c["index"], "symmetry": sym, "ops": TEMPORAL_OPS,
                                  "cap": CAP_TEMPORAL})
            else:
                cases.append({"file": e["path"], "cmd": c["index"], "symmetry": 20, "ops": STATIC_OPS,
                              "cap": CAP_STATIC})
    for c in cases:
        c["id"] = case_id(c)
    return cases


def args_of(c: dict) -> list[str]:
    return ["--file", str(ROOT / c["file"]), "--cmd", str(c["cmd"]), "--symmetry", str(c["symmetry"]),
            "--cap", str(c["cap"]), "--ops", c["ops"]]


def java_cmd(c: dict) -> list[str]:
    return ["java", "-Djava.awt.headless=true", "-Xmx2g", "-cp", f"{JAR}{CP_SEP}{ORACLE_CLASSES}", "NextOracle"] + args_of(c)


def rust_cmd(c: dict) -> list[str]:
    return [str(RUST_BIN), "next-count"] + args_of(c)


def run_case(cmd: list[str], timeout_s: float) -> dict:
    rc, out, err, secs = run_proc(cmd, timeout_s)
    if rc is None:
        return {"status": "TIMEOUT", "seconds": round(secs, 2)}
    doc = last_json_line(out)
    if doc is None:
        return {"status": "CRASH", "rc": rc, "stderr": err[-500:], "seconds": round(secs, 2)}
    doc["seconds"] = round(secs, 2)
    return doc
