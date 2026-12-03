"""Records Java's answers for the "next instance" judge (harness/SCHEMA_NEXT.md) into harness/golden_next.json.

  python harness/gen_golden_next.py [-j 4] [--filter SUBSTR]

Needs harness/java-oracle/classes/NextOracle.class (javac -cp <jar> -d harness/java-oracle/classes
harness/java-oracle/src/NextOracle.java). Environment builder only: the loop never runs this.
"""
from __future__ import annotations

import argparse
import json
import sys
import time
from concurrent.futures import ThreadPoolExecutor

from next_common import GOLDEN_NEXT, java_cmd, make_cases, run_case


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("-j", type=int, default=4)
    ap.add_argument("--filter")
    ap.add_argument("--timeout", type=float, default=300.0)
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    cases = [c for c in make_cases() if not a.filter or a.filter in c["id"]]
    old = json.loads(GOLDEN_NEXT.read_text(encoding="utf-8")) if GOLDEN_NEXT.exists() else {}
    cases_out = dict(old.get("cases", {}))
    t0 = time.time()
    with ThreadPoolExecutor(max_workers=a.j) as ex:
        for c, r in zip(cases, ex.map(lambda c: run_case(java_cmd(c), a.timeout), cases)):
            r.pop("seconds", None)
            cases_out[c["id"]] = {"case": {k: c[k] for k in ("file", "cmd", "symmetry", "ops", "cap")}, "java": r}
            print(f"{c['id']}: {r.get('status')} {r.get('counts')} {r.get('errors') or ''}", flush=True)
    GOLDEN_NEXT.write_text(json.dumps({"schema": 1, "tool": "java-alloy-6.2.0 NextOracle", "cases": cases_out},
                                      indent=1, sort_keys=True), encoding="utf-8")
    print(f"{len(cases)} cases in {time.time() - t0:.0f}s -> {GOLDEN_NEXT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
