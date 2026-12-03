"""Differential fuzzing of alloy-rs against Java Alloy 6.2.0 on generated models (tools/fuzz/gen.py).

    python tools/fuzz/fuzz.py --n 200 --seed 0 -j 6          # seeds 0..199
    python tools/fuzz/fuzz.py --seeds 17,42 --verbose        # re-run some seeds, print both sides

Per model: Java `AlloyOracle` vs `alloy-rs exec --json` (the harness protocol, harness/SCHEMA.md), compared on
  status     file status (ok / syntax_error / type_error ...)
  errpos     both rejected the file, at another line/col (soft: error parity is a known gap)
  header     command count and Command.toString() fields; temporal / trace bounds of solved commands
  verdict    SAT / UNSAT / ERROR of every command Java decided (Rust runs with --verify: its instance is checked by
             the independent AST evaluator, a failed check is an ERROR)
  count      number of solutions at symmetry 0 (--count CAP), the semantics of the whole command
  next       Next counts at symmetry 20 (harness/SCHEMA_NEXT.md: N for static commands, C = New Config for temporal)
  slow       Rust took more than 2x Java + 100 ms on a command (soft)
  tcount     a temporal count differs on a command with several configurations (soft): Java counts the traces of its
             first answer's configuration (`next()` = Pardinus `nextP`), which comes from SAT4J; Rust's first
             configuration is the lexicographically smallest one (pardinus::temporal::count_solutions)
Java timeouts are not scored. Models land in tools/fuzz/out/ (git-ignored), failing ones in tools/fuzz/out/fail/.
"""
from __future__ import annotations

import argparse
import json
import shutil
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(ROOT / "harness"))
sys.path.insert(0, str(HERE))

from common import CP_SEP, JAR, ORACLE_CLASSES, RUST_BIN, last_json_line, run_proc  # noqa: E402
from gen import generate  # noqa: E402

OUT = HERE / "out"
HEADER_FIELDS = ["label", "kind", "expects", "scope", "overall", "bitwidth", "maxseq", "minprefix", "maxprefix"]
HARD = ["status", "header", "verdict", "count", "next", "crash"]
SOFT = ["errpos", "slow", "tcount"]
JAVA = ["java", "-Djava.awt.headless=true", "-Xmx2g", "-cp", f"{JAR}{CP_SEP}{ORACLE_CLASSES}"]


def run(cmd: list[str], timeout_s: float) -> dict:
    rc, out, err, secs = run_proc(cmd, timeout_s)
    doc = last_json_line(out) if rc is not None else None
    if doc is None:
        return {"status": "TIMEOUT" if rc is None else "CRASH", "rc": rc, "stderr": err[-400:]}
    return doc


def check_seed(seed: int, a) -> dict:
    src = generate(seed)
    f = OUT / f"s{seed}.als"
    f.write_text(src, encoding="utf-8")
    fs = str(f)
    tmo = str(a.timeout_ms)
    rec = {"seed": seed, "diffs": [], "soft": [], "cmds": 0, "decided": 0, "sat": 0, "temporal": False}

    def diff(cat, msg):
        (rec["soft"] if cat in SOFT else rec["diffs"]).append(f"{cat}: {msg}")

    proc_s = a.timeout_ms / 1000 * 6 + 30
    j = run(JAVA + ["AlloyOracle", "--file", fs, "--timeout-ms", tmo, "--no-instance"], proc_s)
    r = run([str(RUST_BIN), "exec", "--json", "--file", fs, "--timeout-ms", tmo, "--no-instance", "--verify"], proc_s)
    rec["java_status"], rec["rust_status"] = j.get("status"), r.get("status")
    if j.get("status") in ("TIMEOUT", "CRASH"):
        rec["skipped"] = f"java {j.get('status')}"
        return rec
    if r.get("status") in ("TIMEOUT", "CRASH"):
        diff("crash", f"rust {r.get('status')} rc={r.get('rc')} {r.get('stderr', '')[-200:]}")
        return rec
    if j.get("status") != r.get("status"):
        diff("status", f"java={j.get('status')} rust={r.get('status')} | java: {(j.get('error') or {}).get('msg', '')[:160]!r}"
                       f" | rust: {(r.get('error') or {}).get('msg', '')[:160]!r}")
        return rec
    if j.get("status") != "ok":
        je, re_ = j.get("error") or {}, r.get("error") or {}
        if (je.get("line"), je.get("col")) != (re_.get("line"), re_.get("col")):
            diff("errpos", f"java {je.get('line')}:{je.get('col')} rust {re_.get('line')}:{re_.get('col')}")
        return rec
    if j.get("command_count") != r.get("command_count"):
        diff("header", f"command_count java={j.get('command_count')} rust={r.get('command_count')}")
        return rec
    rmap = {c["index"]: c for c in r.get("commands", [])}
    sat_cmds = []
    for jc in j.get("commands", []):
        i, rc_ = jc["index"], rmap.get(jc["index"])
        rec["cmds"] += 1
        if rc_ is None:
            diff("verdict", f"#{i} missing in rust")
            continue
        hd = [f"{k}: java={jc.get(k)!r} rust={rc_.get(k)!r}" for k in HEADER_FIELDS if jc.get(k) != rc_.get(k)]
        if jc.get("status") in ("SAT", "UNSAT") and rc_.get("status") in ("SAT", "UNSAT"):
            hd += [f"{k}: java={jc.get(k)!r} rust={rc_.get(k)!r}" for k in ("temporal", "min_trace", "max_trace")
                   if jc.get(k) != rc_.get(k)]
        if hd:
            diff("header", f"#{i} " + "; ".join(hd))
        if jc.get("status") not in ("SAT", "UNSAT", "ERROR"):
            continue
        rec["decided"] += 1
        rec["temporal"] |= bool(jc.get("temporal"))
        if jc.get("status") != rc_.get("status"):
            diff("verdict", f"#{i} {jc.get('scope')!r}: java={jc.get('status')} rust={rc_.get('status')}"
                            f" {((rc_.get('error') or {}).get('msg') or '')[:200]}")
            continue
        if jc.get("status") == "SAT":
            rec["sat"] += 1
            sat_cmds.append((i, bool(jc.get("temporal"))))
        jm, rm = float(jc.get("total_ms") or 0), float(rc_.get("total_ms") or 0)
        if rm > 2 * jm + 100:
            diff("slow", f"#{i} java={jm:.0f}ms rust={rm:.0f}ms")
    if a.no_count:
        return rec
    cap = str(a.cap)
    jc_ = run(JAVA + ["AlloyOracle", "--file", fs, "--timeout-ms", tmo, "--no-instance", "--count", cap,
                      "--symmetry", "0"], proc_s)
    rc2 = run([str(RUST_BIN), "exec", "--json", "--file", fs, "--timeout-ms", tmo, "--no-instance", "--count", cap,
               "--symmetry", "0"], proc_s)
    if rc2.get("status") in ("TIMEOUT", "CRASH"):
        diff("crash", f"rust --count {rc2.get('status')} {rc2.get('stderr', '')[-200:]}")
    elif jc_.get("status") == "ok":
        rmap = {c["index"]: c for c in rc2.get("commands", [])}
        for c in jc_.get("commands", []):
            if c.get("status") not in ("SAT", "UNSAT"):
                continue
            o = rmap.get(c["index"]) or {}
            if (c.get("count"), c.get("count_capped")) != (o.get("count"), o.get("count_capped")):
                cat = "count"
                if c.get("temporal") or o.get("temporal"):
                    cfg = run(JAVA + ["NextOracle", "--file", fs, "--cmd", str(c["index"]), "--symmetry", "0",
                                      "--cap", "2", "--ops", "C"], proc_s)
                    if ((cfg.get("counts") or {}).get("C") or 0) >= 2:
                        cat = "tcount"
                diff(cat, f"#{c['index']} {c.get('scope')!r}: java={c.get('count')} rust={o.get('count')}"
                              f" ({o.get('status')} {((o.get('error') or {}).get('msg') or '')[:120]})")
    for i, temporal in sat_cmds[: a.next_cmds]:
        args = ["--file", fs, "--cmd", str(i), "--symmetry", "20", "--cap", "10", "--ops", "C" if temporal else "N"]
        jn = run(JAVA + ["NextOracle"] + args, proc_s)
        rn = run([str(RUST_BIN), "next-count"] + args, proc_s)
        if jn.get("status") not in ("SAT", "UNSAT", "ERROR"):
            continue
        if rn.get("status") in ("TIMEOUT", "CRASH"):
            diff("crash", f"rust next-count #{i} {rn.get('status')} {rn.get('stderr', '')[-200:]}")
            continue
        if (jn.get("counts"), sorted(jn.get("errors") or {})) != (rn.get("counts"), sorted(rn.get("errors") or {})):
            diff("next", f"#{i}: java={jn.get('counts')} {jn.get('errors') or ''} rust={rn.get('counts')}"
                         f" {rn.get('errors') or ''}")
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--n", type=int, default=100)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--seeds", help="comma-separated seeds instead of --seed/--n")
    ap.add_argument("-j", type=int, default=4)
    ap.add_argument("--timeout-ms", type=int, default=15000)
    ap.add_argument("--cap", type=int, default=30, help="--count cap")
    ap.add_argument("--next-cmds", type=int, default=2, help="SAT commands per model whose Next counts are compared")
    ap.add_argument("--no-count", action="store_true")
    ap.add_argument("--verbose", action="store_true")
    a = ap.parse_args()
    if not RUST_BIN.exists():
        sys.exit(f"build first: {RUST_BIN}")
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "fail").mkdir(exist_ok=True)
    seeds = [int(s) for s in a.seeds.split(",")] if a.seeds else list(range(a.seed, a.seed + a.n))
    recs = []
    with ThreadPoolExecutor(max_workers=a.j) as ex:
        for rec in ex.map(lambda s: check_seed(s, a), seeds):
            recs.append(rec)
            if rec["diffs"]:
                shutil.copy(OUT / f"s{rec['seed']}.als", OUT / "fail" / f"s{rec['seed']}.als")
                print(f"DIFF s{rec['seed']}: " + " || ".join(rec["diffs"])[:600], flush=True)
            if a.verbose:
                print(json.dumps(rec), flush=True)
    by = {c: sum(1 for r in recs if any(d.startswith(c + ":") for d in r["diffs"] + r["soft"])) for c in HARD + SOFT}
    ok = sum(1 for r in recs if r.get("java_status") == "ok")
    print(f"fuzz: {len(recs)} models (java ok {ok}, skipped {sum(1 for r in recs if r.get('skipped'))}, "
          f"temporal {sum(1 for r in recs if r['temporal'])}), {sum(r['decided'] for r in recs)} decided commands "
          f"({sum(r['sat'] for r in recs)} SAT); models with a difference: "
          + ", ".join(f"{c} {n}" for c, n in by.items()))
    (OUT / "report.json").write_text(json.dumps(recs, indent=1), encoding="utf-8")
    sys.exit(1 if any(r["diffs"] for r in recs) else 0)


if __name__ == "__main__":
    main()
