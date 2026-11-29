"""A/B timing + behaviour-equivalence judge for the PERFORMANCE loop (loop/PROMPT_PERF.md).  Read-only use of harness/.

  python tools/ab.py snapshot                       # build HEAD (crates/ must be clean), keep the exe as the BASE
  python tools/ab.py freeze   [--reps N] [--out F]  # H0 ONLY: time every scored command, freeze TOP10 (10 slowest) and
                                                    # HOLDOUT (ranks 11-30) + baseline S0 into loop/perf_sets.json
  python tools/ab.py calibrate [--runs N]           # H0 ONLY: A/A (BASE vs a copy of BASE) -> noise -> thresholds
  python tools/ab.py compare  [--set top10|holdout|full|all] [--reps N] [ids-or-substrings...]
                                                    # BASE vs target/release/alloy-rs.exe, interleaved, min of N
  python tools/ab.py time     [--set top10|holdout|full|all] [--reps N] [ids...]
                                                    # current exe only: per-command ms (worst first), sum, S_now/S0

A "command" is one corpus command, run as its own process exactly like the harness does
(`alloy-rs exec --json --file F --display-name ID --command I --timeout-ms T`), key `<corpus id>#<index>`.  Only commands
that Java decided (SAT/UNSAT/ERROR in harness/golden) are used.  Time = wall clock of the process (parse + translate +
solve + thread teardown + startup), sequential, one process at a time.  Machine noise is handled by interleaving BASE and
NEW (alternating order per rep) and taking the min of N.

Identity: every NON-timing field of the command document (status, header, error, stats.primary_vars, ...) must be equal
between BASE and NEW.  `instance` and `stats.vars/clauses` are RACY (which of the fast / exact pipelines reports first:
the same binary prints another first instance in ~1 of 8 runs of small SAT commands): differences there are only
reported as SOFT (same binary: ~10 % of the commands show one), and count as MISMATCH only when they affect more than 35 % of the compared commands.  Instance identity
with Java is verified by `python tools/exact/cmp_inst.py --all -j 6`, CNF identity with KSAT_DUMP.  A field that already differs between repeated BASE runs is reported as UNSTABLE and ignored.

`compare` result (thresholds in loop/perf_sets.json, written by `calibrate`; provisional floors below):
  MISMATCH (exit 3)  a stable non-timing field differs
  REJECT   (exit 1)  top10 sum ratio >= reject_ratio, OR a guard is violated: a TOP10 command slower than cmd_pct %
                     (+cmd_abs_ms), holdout sum > +guard_pct %, full sum > +guard_pct %, a full-set command slower than
                     full_cmd_pct % (+full_cmd_abs_ms)
  ACCEPT   (exit 0)  `--set all` only: top10 ratio <= accept_ratio and no guard violated
  PROMISING(exit 0)  partial sets (top10 / holdout / full alone): top10 ratio <= accept_ratio, guards not (all) checked
  NEUTRAL  (exit 2)  anything else
Sets: top10 = the target; holdout = frozen ranks 11-30 (never optimize directly); full = every command; all = full with
more reps for top10+holdout and the ACCEPT verdict.  `ab.py` is protected: do not edit it.
"""
import argparse, datetime, hashlib, json, math, os, shutil, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "harness"))
import common as C       # noqa: E402  (read-only use)

AB = ROOT / "tmp" / "ab"
BASE_EXE, BASE_REV, AA_EXE = AB / "base.exe", AB / "base.rev", AB / "aa.exe"
NEW_EXE = Path(C.RUST_BIN)
SETS_FILE = ROOT / "loop" / "perf_sets.json"
TIMING_KEYS = {"translate_ms", "solve_ms", "total_ms", "count_ms", "parse_ms"}
PROVISIONAL = {"accept_ratio": 0.97, "reject_ratio": 1.03, "cmd_pct": 5.0, "cmd_abs_ms": 50.0,
               "guard_pct": 3.0, "full_cmd_pct": 10.0, "full_cmd_abs_ms": 50.0}


# ---------------------------------------------------------------------------------------------------------------- setup
def git(*a):
    return subprocess.run(["git", *a], cwd=ROOT, capture_output=True, text=True).stdout.strip()


def cargo_build():
    env = dict(os.environ)
    env["PATH"] = str(Path.home() / ".cargo" / "bin") + os.pathsep + env.get("PATH", "")
    return subprocess.run(["cargo", "build", "--release", "-q"], cwd=ROOT, env=env).returncode == 0


def newest_source_mtime():
    best = 0.0
    for pat in ("crates/**/*.rs", "crates/**/Cargo.toml", "Cargo.toml", "Cargo.lock"):
        for f in ROOT.glob(pat):
            best = max(best, f.stat().st_mtime)
    return best


def commands():
    """All scored commands: [{key, id, path, index, java_ms, tmo_ms}] in corpus order (same timeout rule as check.py)."""
    out, seen = [], set()
    for e in C.load_corpus():
        g = C.load_json(C.GOLDEN_DIR / C.golden_name(e["id"]))
        if not g or g.get("status") != "ok":
            continue
        try:   # the corpus holds byte-identical copies of some models (extra/book vs models/...): count each once
            fh = hashlib.sha1((ROOT / e["path"]).read_bytes()).hexdigest()
        except OSError:
            continue
        for jc in g.get("commands", []):
            if jc.get("status") not in ("SAT", "UNSAT", "ERROR"):
                continue
            if (fh, jc["index"]) in seen:
                continue
            seen.add((fh, jc["index"]))
            jt = float(jc.get("total_ms") or 0) + float(jc.get("count_ms") or 0)
            out.append({"key": f"{e['id']}#{jc['index']}", "id": e["id"], "path": e["path"], "index": jc["index"],
                        "java_ms": jt, "tmo_ms": int(min(60000, max(3000, 5 * jt + 2000)))})
    return out


def load_sets():
    return json.loads(SETS_FILE.read_text(encoding="utf-8")) if SETS_FILE.exists() else None


def thresholds(sets):
    t = dict(PROVISIONAL)
    if sets:
        t.update(sets.get("thresholds") or {})
    return t


def select(a, allc, sets):
    """-> (entries, top10 keys, holdout keys)"""
    by = {c["key"]: c for c in allc}
    top = [k["key"] for k in (sets or {}).get("top10", [])]
    hold = [k["key"] for k in (sets or {}).get("holdout", [])]
    if a.ids:
        ents = [c for c in allc if any(p == c["key"] or p == c["id"] or p in c["key"] for p in a.ids)]
    elif a.set == "full" or a.set == "all":
        ents = allc
    else:
        if not sets:
            sys.exit("no frozen sets: run H0 first (`python tools/ab.py freeze`), or pass ids / --set full")
        keys = top if a.set == "top10" else hold
        miss = [k for k in keys if k not in by]
        if miss:
            sys.exit(f"frozen commands missing from the corpus: {miss}")
        ents = [by[k] for k in keys]
    if not ents:
        sys.exit("no commands selected")
    return ents, set(top), set(hold)


# ------------------------------------------------------------------------------------------------------------- running
def run_one(exe, c):
    """-> (wall_ms, signature dict or None, json total_ms)"""
    cmd = [str(exe), "exec", "--json", "--file", c["path"], "--display-name", c["id"], "--command", str(c["index"]),
           "--timeout-ms", str(c["tmo_ms"])]
    rc, out, _err, el = C.run_proc(cmd, timeout_s=c["tmo_ms"] / 1000 + 15)
    doc = C.last_json_line(out) if rc is not None else None
    if not doc or not doc.get("commands"):
        return el * 1000, {"_fail": f"rc={rc}"}, None
    cd = dict(doc["commands"][0])
    # RACY fields ("soft", key prefix "~"): which of the two racing pipelines (fast / exact) reports first changes
    # `instance` (measured: same binary, 4-bit-adder#0 gives a different first instance in ~1 of 8 runs) and
    # `stats.vars/clauses` (dijkstra-K-state#2: 15356 vs 15734 clauses).  Everything else, incl. primary_vars, is strict.
    st = cd.pop("stats", None)
    soft = {"~instance": cd.pop("instance", None)}
    if isinstance(st, dict):
        cd["stats.primary_vars"] = st.get("primary_vars")
        soft["~stats.vars_clauses"] = [st.get("vars"), st.get("clauses")]
    cd.update(soft)
    sig = {k: hashlib.sha1(json.dumps(v, sort_keys=True).encode()).hexdigest()[:12]
           for k, v in cd.items() if k not in TIMING_KEYS}
    sig["_rc3"] = rc == 3
    return el * 1000, sig, cd.get("total_ms")


def measure(exe, ents, reps, label="time"):
    rows = {}
    for n, c in enumerate(ents):
        ts = []
        for _ in range(reps_for(c, reps)):
            t, sig, tj = run_one(exe, c)
            ts.append(t)
        rows[c["key"]] = {"ms": min(ts), "json_ms": tj, "sig": sig}
        print(f"  [{n + 1}/{len(ents)}] {c['key']:62s} {min(ts):9.1f} ms", flush=True)
    return rows


def reps_for(c, reps):
    return reps(c) if callable(reps) else reps


def pair(exe_a, exe_b, ents, reps):
    """Interleaved A/B. -> {key: {a, b, a_sigs, b_sigs}} (a, b = min ms)."""
    res = {}
    for n, c in enumerate(ents):
        ta, tb, sa, sb = [], [], [], []
        for rep in range(reps_for(c, reps)):
            order = [("a", exe_a), ("b", exe_b)] if rep % 2 == 0 else [("b", exe_b), ("a", exe_a)]
            for tag, exe in order:
                t, sig, _ = run_one(exe, c)
                (ta if tag == "a" else tb).append(t)
                (sa if tag == "a" else sb).append(sig)
        res[c["key"]] = {"a": min(ta), "b": min(tb), "a_sigs": sa, "b_sigs": sb}
        print(f"  [{n + 1}/{len(ents)}] {c['key']:62s} base {min(ta):9.1f}  new {min(tb):9.1f}  x{min(tb) / max(min(ta), 1e-9):5.3f}",
              flush=True)
    return res


def identity(res):
    """-> (strict mismatches, unstable-in-BASE strict fields, soft differences)"""
    mism, unstable, soft = [], [], []
    for k, r in res.items():
        fields = set().union(*[s.keys() for s in r["a_sigs"] + r["b_sigs"]])
        for f in sorted(fields):
            avals = {s.get(f) for s in r["a_sigs"]}
            if f.startswith("~"):
                if any(s.get(f) not in avals for s in r["b_sigs"]):
                    soft.append((k, f))
            elif len(avals) > 1:
                unstable.append((k, f))
            elif any(s.get(f) not in avals for s in r["b_sigs"]):
                mism.append((k, f))
    return mism, unstable, soft


def ssum(res, keys, side):
    return sum(res[k][side] for k in keys if k in res)


# --------------------------------------------------------------------------------------------------------- subcommands
def cmd_snapshot(a):
    dirty = git("status", "--porcelain", "--", "crates", "Cargo.toml", "Cargo.lock")
    if dirty:
        sys.exit("snapshot refused: crates/ has uncommitted changes (the BASE must be exactly HEAD):\n" + dirty)
    if not cargo_build():
        sys.exit("cargo build --release failed")
    AB.mkdir(parents=True, exist_ok=True)
    shutil.copy2(NEW_EXE, BASE_EXE)
    BASE_REV.write_text(git("rev-parse", "HEAD"))
    print(f"BASE = HEAD {git('rev-parse', '--short', 'HEAD')} -> {BASE_EXE.relative_to(ROOT)}")


def need_base():
    if not BASE_EXE.exists():
        sys.exit("no BASE: run `python tools/ab.py snapshot` BEFORE editing crates/")


def need_fresh_new():
    if not NEW_EXE.exists() or NEW_EXE.stat().st_mtime < newest_source_mtime():
        sys.exit("target/release/alloy-rs.exe is older than the sources: run `cargo build --release` first")


def cmd_freeze(a):
    out = Path(a.out) if a.out else SETS_FILE
    if out.exists() and not a.force:
        sys.exit(f"{out} exists: the TOP10/S0 are frozen once (H0). Use --force only if the user asked for a new baseline.")
    need_fresh_new()
    print("timing every scored command ...", flush=True)
    rows = measure(NEW_EXE, commands(), a.reps)
    ranked = sorted(((r["ms"], k) for k, r in rows.items() if not r["sig"].get("_fail") and not r["sig"].get("_rc3")),
                    reverse=True)
    mk = lambda xs: [{"key": k, "ms": round(ms, 1)} for ms, k in xs]
    sets = {"commit": git("rev-parse", "HEAD"), "date": datetime.datetime.now().isoformat(timespec="seconds"),
            "reps": a.reps, "top10": mk(ranked[:10]), "holdout": mk(ranked[10:30]),
            "s0_ms": round(sum(ms for ms, _ in ranked[:10]), 1), "thresholds": dict(PROVISIONAL)}
    out.write_text(json.dumps(sets, indent=1), encoding="utf-8")
    print(f"\nTOP10 sum S0 = {sets['s0_ms']:.0f} ms  (written to {out})")
    for x in sets["top10"]:
        print(f"  {x['key']:62s} {x['ms']:9.1f} ms")
    print("next: `python tools/ab.py snapshot` then `python tools/ab.py calibrate`")


def cmd_calibrate(a):
    need_base()
    sets = load_sets()
    if not sets:
        sys.exit("run `ab.py freeze` first")
    shutil.copy2(BASE_EXE, AA_EXE)
    allc = commands()
    top, hold = {x["key"] for x in sets["top10"]}, {x["key"] for x in sets["holdout"]}
    ents = [c for c in allc if c["key"] in top or c["key"] in hold] if not a.full else allc
    worst = {"top10_sum": 0.0, "holdout_sum": 0.0, "full_sum": 0.0, "top10_cmd_pct": 0.0, "full_cmd_pct": 0.0}
    for r in range(a.runs):
        print(f"A/A run {r + 1}/{a.runs}", flush=True)
        res = pair(BASE_EXE, AA_EXE, ents, a.reps)
        mism, unst, soft = identity(res)
        print(f"A/A soft (racy instance/vars/clauses) differences: {len(soft)} of {len(res)} commands")
        if mism:
            print("A/A MISMATCH (BASE differs from itself in a strict field):", mism[:10])
        if unst:
            print("UNSTABLE fields in BASE (ignored by compare):", unst[:10])
        dev = lambda keys: abs(ssum(res, keys, "b") / max(ssum(res, keys, "a"), 1e-9) - 1) * 100
        worst["top10_sum"] = max(worst["top10_sum"], dev(top))
        worst["holdout_sum"] = max(worst["holdout_sum"], dev(hold))
        worst["full_sum"] = max(worst["full_sum"], dev([c["key"] for c in ents]))
        for k, v in res.items():
            d = (v["b"] / max(v["a"], 1e-9) - 1) * 100
            if k in top:
                worst["top10_cmd_pct"] = max(worst["top10_cmd_pct"], abs(d))
            worst["full_cmd_pct"] = max(worst["full_cmd_pct"], abs(d) if v["a"] > 200 else 0)
    t = dict(PROVISIONAL)
    t["accept_ratio"] = round(min(PROVISIONAL["accept_ratio"], 1 - 2 * worst["top10_sum"] / 100), 3)
    t["reject_ratio"] = round(max(PROVISIONAL["reject_ratio"], 1 + 2 * worst["top10_sum"] / 100), 3)
    t["cmd_pct"] = round(max(PROVISIONAL["cmd_pct"], 2 * worst["top10_cmd_pct"]), 1)
    t["guard_pct"] = round(max(PROVISIONAL["guard_pct"], 2 * max(worst["holdout_sum"], worst["full_sum"])), 1)
    sets["aa_noise_pct"] = {k: round(v, 2) for k, v in worst.items()}
    sets["thresholds"] = t
    SETS_FILE.write_text(json.dumps(sets, indent=1), encoding="utf-8")
    print("A/A worst deviation (%):", sets["aa_noise_pct"])
    print("thresholds written to loop/perf_sets.json:", t)
    if t["accept_ratio"] < 0.9:
        print("WARNING: noise so high that a 10 % goal cannot be judged per hypothesis; consider --reps 5 in compare")


def cmd_time(a):
    sets = load_sets()
    allc = commands()
    ents, top, hold = select(a, allc, sets)
    java = {c["key"]: c["java_ms"] for c in allc}
    rows = measure(NEW_EXE, ents, a.reps)
    print("\nworst first (wall ms | json total_ms | java golden ms):")
    for k, r in sorted(rows.items(), key=lambda kv: -kv[1]["ms"])[:40]:
        print(f"  {k:62s} {r['ms']:9.1f} | {r['json_ms'] if r['json_ms'] is not None else float('nan'):9.1f} | {java[k]:9.1f}")
    s = lambda keys: sum(rows[k]["ms"] for k in keys if k in rows)
    print(f"\nsum over {len(rows)} commands: {s(rows):.0f} ms")
    if sets:
        st = s(top)
        if all(k in rows for k in top):
            print(f"TOP10 sum S_now = {st:.0f} ms, S0 = {sets['s0_ms']:.0f} ms, S_now/S0 = {st / sets['s0_ms']:.3f}"
                  f"  (goal <= 0.900)")
        if all(k in rows for k in hold):
            print(f"HOLDOUT sum = {s(hold):.0f} ms (frozen {sum(x['ms'] for x in sets['holdout']):.0f} ms)")
    return 0


def cmd_compare(a):
    need_base()
    need_fresh_new()
    if BASE_REV.read_text().strip() != git("rev-parse", "HEAD"):
        print("WARNING: HEAD moved since the snapshot - BASE is not the parent of your change", flush=True)
    same_bin = BASE_EXE.read_bytes() == NEW_EXE.read_bytes()
    if same_bin:
        print("WARNING: new exe is byte-identical to BASE (nothing changed, or the change was not built)", flush=True)
    sets = load_sets()
    th = thresholds(sets)
    allc = commands()
    ents, top, hold = select(a, allc, sets)
    full_reps = max(2, a.reps - 1)
    reps = (lambda c: a.reps if (c["key"] in top or c["key"] in hold) else full_reps) if a.set == "all" and not a.ids else a.reps
    res = pair(BASE_EXE, NEW_EXE, ents, reps)
    mism, unst, soft = identity(res)
    if unst:
        print("UNSTABLE fields in BASE (ignored):", unst[:10])
    # soft fields: a few differences are the known fast/exact race; many are a real change of the instance/CNF
    sat_n = max(1, len(res))
    if soft:
        print(f"SOFT differences (instance / vars / clauses) in {len({k for k, _ in soft})} of {len(res)} commands; "
              f"the race alone gives ~10 % on the full set. First: {soft[:6]}")
        if len({k for k, _ in soft}) > 0.35 * sat_n:
            mism = mism + soft
            print("... that is too many for the race: treated as a real behaviour change")
    if mism:
        print("MISMATCH (behaviour differs between BASE and NEW; fix correctness before anything else):")
        for k, f in mism[:20]:
            print(f"   {k}: field '{f}'")
        print("AB RESULT: MISMATCH")
        return 3
    keys = list(res)
    ratio = lambda ks: ssum(res, ks, "b") / max(ssum(res, ks, "a"), 1e-9)
    slower = lambda ks, pct, ab: [(k, res[k]["b"] / res[k]["a"]) for k in ks
                                  if res[k]["b"] > res[k]["a"] * (1 + pct / 100) + ab]
    t_keys = [k for k in keys if k in top]
    h_keys = [k for k in keys if k in hold]
    viol, parts = [], []
    if not sets or a.ids:   # ad-hoc: identity + plain ratios only
        print(f"AB RESULT: ADHOC  sum new/base {ratio(keys):.3f} over {len(keys)} commands (no frozen sets / ids given); identical results")
        return 0
    if t_keys:
        tr = ratio(t_keys)
        parts.append(f"top10 {tr:.3f}")
        bad = slower(t_keys, th["cmd_pct"], th["cmd_abs_ms"])
        if bad:
            viol.append("TOP10 command(s) slower: " + ", ".join(f"{k} x{r:.3f}" for k, r in bad))
    else:
        tr = None
    if a.set in ("holdout", "all") and h_keys:
        hr = ratio(h_keys)
        parts.append(f"holdout {hr:.3f}")
        if hr > 1 + th["guard_pct"] / 100:
            viol.append(f"holdout sum x{hr:.3f} > +{th['guard_pct']} %")
    if a.set in ("full", "all"):
        fr = ratio(keys)
        parts.append(f"full {fr:.3f}")
        if fr > 1 + th["guard_pct"] / 100:
            viol.append(f"full sum x{fr:.3f} > +{th['guard_pct']} %")
        bad = slower(keys, th["full_cmd_pct"], th["full_cmd_abs_ms"])
        if bad:
            viol.append("command(s) slower than BASE: " + ", ".join(f"{k} x{r:.3f}" for k, r in bad[:8]))
    summary = ", ".join(parts) + f"; reps {a.reps}; thresholds accept<={th['accept_ratio']} reject>={th['reject_ratio']}"
    for v in viol:
        print("VIOLATION:", v)
    if (tr is not None and tr >= th["reject_ratio"]) or viol:
        print(f"AB RESULT: REJECT  ({summary})")
        return 1
    if same_bin:
        print(f"AB RESULT: NEUTRAL  ({summary}); identical binaries, ratios are pure noise")
        return 2
    if tr is not None and tr <= th["accept_ratio"]:
        if a.set == "all":
            print(f"AB RESULT: ACCEPT  ({summary})")
        else:
            print(f"AB RESULT: PROMISING  ({summary}); guards not complete: run `python tools/ab.py compare` (set all) for ACCEPT")
        return 0
    print(f"AB RESULT: NEUTRAL  ({summary}); gain needs top10 ratio <= {th['accept_ratio']}")
    return 2


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd", choices=["snapshot", "freeze", "calibrate", "compare", "time"])
    ap.add_argument("ids", nargs="*")
    ap.add_argument("--set", choices=["top10", "holdout", "full", "all"], default=None)
    ap.add_argument("--reps", type=int, default=None)
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--out", default=None)
    ap.add_argument("--force", action="store_true")
    ap.add_argument("--full", action="store_true", help="calibrate over the full set (slow)")
    a = ap.parse_args()
    if a.set is None:
        a.set = "all" if a.cmd == "compare" else "top10"
    if a.reps is None:
        a.reps = {"compare": 3, "time": 2, "freeze": 2, "calibrate": 3}.get(a.cmd, 1)
    sys.exit(globals()["cmd_" + a.cmd](a) or 0)


if __name__ == "__main__":
    main()
