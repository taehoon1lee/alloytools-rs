"""Records the Java 6.2.0 visualizer's per-case time (TASKS_GUI G5.5) -> harness/golden_viz_perf.json.

Environment builder only (the loop never runs this). Timings are machine-dependent: regenerate on the machine that
runs `check_viz.py --perf`, with the machine otherwise idle.

  python harness/gen_viz_perf.py            # all cases in harness/viz/cases.json (one JVM, ~ a few minutes)
  python harness/gen_viz_perf.py --filter hotel --print   # ad-hoc look, writes nothing

The oracle (`VizOracle --perf WARM REPS`) first runs every case once (JIT warm-up: a GUI user's JVM has visualized
before), then per case WARM untimed + REPS timed runs of the pipeline without JSON dumps; it reports the median total
and the median of each stage (model, graph, layout, draw) in ms. The golden is the per-case median over --runs
separate JVMs (default 3).
"""
from __future__ import annotations

import argparse
import json
import platform
import statistics
import subprocess
import sys
from datetime import datetime

from common import ROOT
from viz_common import PERF_REPS, PERF_WARM, VIZ_CASES, VIZ_PERF_GOLDEN, ensure_oracle, oracle_cmd


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--filter")
    ap.add_argument("--print", action="store_true", help="print the timings, do not write the golden")
    ap.add_argument("--runs", type=int, default=3, help="separate JVM runs; the golden is their per-case median")
    a = ap.parse_args()
    ensure_oracle()
    cases = json.loads(VIZ_CASES.read_text(encoding="utf-8"))
    if a.filter:
        cases = [c for c in cases if a.filter in c["id"]]
    lines = ["\t".join([c["id"], c["xml"], str(c["state"]), c["theme"], c["project"]]) for c in cases]
    runs = []
    for r in range(a.runs):
        p = subprocess.run(oracle_cmd("--perf") + [str(PERF_WARM), str(PERF_REPS)], cwd=str(ROOT),
                           input="\n".join(lines) + "\n", capture_output=True, text=True, encoding="utf-8",
                           errors="replace", timeout=7200)
        docs = [json.loads(l) for l in p.stdout.splitlines() if l.startswith("{")]
        if p.returncode != 0 or len(docs) != len(lines):
            print(f"VizOracle --perf failed rc={p.returncode} ({len(docs)}/{len(lines)})\n" + p.stderr[-2000:])
            return 1
        runs.append(docs)
        print(f"  run {r + 1}/{a.runs}: java total {sum(d['ms'] for d in docs if d.get('status') == 'ok'):.1f} ms", flush=True)
    out = {}
    for i, c in enumerate(cases):
        ds = [run[i] for run in runs]
        assert all(d["case"] == c["id"] for d in ds), (ds[0]["case"], c["id"])
        if all(d.get("status") == "ok" for d in ds):
            # median over the JVM runs of the per-run medians (one JVM's JIT luck is not the reference)
            out[c["id"]] = {"ms": statistics.median(d["ms"] for d in ds),
                            "stage_ms": {k: statistics.median(d["stage_ms"][k] for d in ds) for k in ds[0]["stage_ms"]}}
    total = sum(v["ms"] for v in out.values())
    print(f"{len(out)}/{len(cases)} cases timed; java total {total:.1f} ms")
    if a.print or a.filter:
        for cid, v in sorted(out.items(), key=lambda kv: -kv[1]["ms"])[:25]:
            print(f"  {v['ms']:9.2f} ms  {cid}  {v['stage_ms']}")
        return 0
    VIZ_PERF_GOLDEN.write_text(json.dumps({
        "time": datetime.now().isoformat(timespec="seconds"),
        "machine": f"{platform.node()} {platform.processor()}",
        "java": subprocess.run(["java", "-version"], capture_output=True, text=True).stderr.splitlines()[0],
        "warm": PERF_WARM, "reps": PERF_REPS, "runs": a.runs, "cases": out}, indent=0), encoding="utf-8")
    print(f"wrote {VIZ_PERF_GOLDEN.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
