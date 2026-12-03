"""Judge of the GUI's "next instance" operations (harness/SCHEMA_NEXT.md): `alloy-rs next-count` vs Java's NextOracle.

  python harness/check_next.py [--filter SUBSTR] [-j 4] [--verbose]

For every case (file, command, symmetry) and op (N, C, P, I, F1, F2), the number of answers produced by repeating
the op from the first answer (capped) must equal Java's. C and N enumerate everything and are always compared; P, I
and F depend on the first answer and are compared when it is Java's (else reported as not comparable). Exit 1 on
any mismatch.
"""
from __future__ import annotations

import argparse
import json
import sys
from concurrent.futures import ThreadPoolExecutor

from next_common import GOLDEN_NEXT, rust_cmd, run_case


# counts of these ops depend on the first answer (its configuration / prefix); C and N enumerate everything
FIRST_DEPENDENT = ("P", "I", "F")


def compare(java: dict, rust: dict) -> tuple[list[str], list[str]]:
    """(differences, ops not comparable because the first answers differ)"""
    diffs: list[str] = []
    if java.get("status") != rust.get("status"):
        return [f"status java={java.get('status')} rust={rust.get('status')} {rust.get('error') or rust.get('stderr') or ''}"], []
    if java.get("status") != "SAT":
        return diffs, []
    if java.get("temporal") != rust.get("temporal"):
        diffs.append(f"temporal java={java.get('temporal')} rust={rust.get('temporal')}")
    jc, rc = java.get("counts") or {}, rust.get("counts") or {}
    je, re_ = java.get("errors") or {}, rust.get("errors") or {}
    same_first = java.get("first") == rust.get("first")
    skipped = []
    for op in sorted(set(jc) | set(rc) | set(je) | set(re_)):
        if not same_first and op.startswith(FIRST_DEPENDENT):
            skipped.append(op)
            continue
        if op in je or op in re_:
            if (op in je) != (op in re_):
                diffs.append(f"{op}: java={jc.get(op, je.get(op))} rust={rc.get(op, re_.get(op))}")
            continue
        if jc.get(op) != rc.get(op):
            diffs.append(f"{op}: java={jc.get(op)} rust={rc.get(op)}")
    return diffs, skipped


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--filter")
    ap.add_argument("-j", type=int, default=4)
    ap.add_argument("--timeout", type=float, default=300.0)
    ap.add_argument("--verbose", action="store_true")
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    golden = json.loads(GOLDEN_NEXT.read_text(encoding="utf-8"))["cases"]
    ids = [k for k in sorted(golden) if not a.filter or a.filter in k]

    def run(cid):
        c = dict(golden[cid]["case"], id=cid)
        return run_case(rust_cmd(c), a.timeout)

    bad = 0
    ops_total = ops_ok = ops_skipped = 0
    first_differs = []
    with ThreadPoolExecutor(max_workers=a.j) as ex:
        for cid, rust in zip(ids, ex.map(run, ids)):
            java = golden[cid]["java"]
            diffs, skipped = compare(java, rust)
            if skipped:
                first_differs.append(cid)
            n_ops = len((java.get("counts") or {})) + len(java.get("errors") or {}) - len(skipped)
            ops_skipped += len(skipped)
            ops_total += n_ops
            if diffs and diffs[0].startswith(("status", "temporal")):
                pass  # no op is comparable
            else:
                ops_ok += n_ops - len(diffs)
            if diffs:
                bad += 1
                print(f"DIFF {cid}: " + "; ".join(diffs), flush=True)
            elif a.verbose:
                print(f"ok   {cid}: {java.get('counts')}", flush=True)
    if first_differs:
        print(f"first answer differs from Java's (P/I/F not comparable, {ops_skipped} op counts): " + ", ".join(first_differs))
    print(f"next: {len(ids) - bad}/{len(ids)} cases, {ops_ok}/{ops_total} op counts equal to Java"
          f" ({ops_skipped} not comparable: first answer differs)")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
