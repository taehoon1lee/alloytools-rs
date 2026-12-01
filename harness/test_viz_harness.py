"""Self-tests for the GUI harness scorer (no Rust visualizer needed).

  python harness/test_viz_harness.py

Positive control: every golden scored against itself passes all levels. Negative controls: perturbations of a
golden fail at exactly the expected level; Java error stages and Rust non-ok statuses are scored as documented
in harness/SCHEMA_VIZ.md.
"""
from __future__ import annotations

import copy
import json
import sys
import unittest

from check_viz import all_diffs, score
from viz_common import GOLDEN_VIZ, LEVELS, VIZ_CASES, first_diff


def load_cases():
    return json.loads(VIZ_CASES.read_text(encoding="utf-8"))


def golden(c):
    return json.loads((GOLDEN_VIZ / c["golden"]).read_text(encoding="utf-8"))


def passed(rec):
    return tuple(rec[l] for l in LEVELS)


class FirstDiff(unittest.TestCase):
    def test_float_tolerance(self):
        self.assertIsNone(first_diff(100.0, 100.0 + 5e-5))
        self.assertIsNotNone(first_diff(100.0, 100.0 + 2e-4))
        self.assertIsNone(first_diff(0.0, 5e-7))
        self.assertIsNone(first_diff(192.0, 192))       # Rust may print an integral float as an int
        self.assertIsNone(first_diff(52, 52.0))         # ... or a Java int as an integral float
        self.assertIsNotNone(first_diff(100, 100.00005))  # but a Java int is never compared with tolerance

    def test_exact_types(self):
        self.assertIsNotNone(first_diff(1, 2))
        self.assertIsNotNone(first_diff(True, 1))        # bool is not an int here
        self.assertIsNotNone(first_diff(1, True))
        self.assertIsNotNone(first_diff(None, 0))
        self.assertIsNotNone(first_diff("a", "b"))
        self.assertIsNotNone(first_diff([1, 2], [1, 2, 3]))
        self.assertIsNotNone(first_diff({"a": 1}, {"a": 1, "b": 2}))
        self.assertIsNotNone(first_diff({"a": 1, "b": 2}, {"a": 1}))
        self.assertIsNone(first_diff({"a": [1, {"b": "x"}]}, {"a": [1, {"b": "x"}]}))

    def test_path_in_message(self):
        d = first_diff({"nodes": [{"x": 1}, {"x": 2}]}, {"nodes": [{"x": 1}, {"x": 3}]}, "layout")
        self.assertTrue(d.startswith("layout.nodes[1].x"), d)


class Score(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.cases = load_cases()
        cls.ok_case = next(c for c in cls.cases if golden(c)["status"] == "ok" and golden(c)["layout"]["edges"])

    def test_every_golden_matches_itself(self):
        for c in self.cases:
            g = golden(c)
            rec = score(g, copy.deepcopy(g))
            self.assertEqual(passed(rec), (True, True, True, True), (c["id"], rec["diff"]))

    def perturbed(self, fn):
        g = golden(self.ok_case)
        r = copy.deepcopy(g)
        fn(r)
        return score(g, r)

    def test_model_perturbation(self):
        rec = self.perturbed(lambda r: r["model"]["atoms"].reverse() if len(r["model"]["atoms"]) > 1
                             else r["model"].update(commandname="x"))
        self.assertEqual(passed(rec), (False, False, False, False))

    def test_graph_perturbation(self):
        rec = self.perturbed(lambda r: r["graph"]["nodes"][0].update(color="#123456"))
        self.assertEqual(passed(rec), (True, False, False, False))
        self.assertIn("graph.nodes[0].color", rec["diff"])

    def test_layout_perturbation(self):
        rec = self.perturbed(lambda r: r["layout"]["nodes"][0].update(x=r["layout"]["nodes"][0]["x"] + 1))
        self.assertEqual(passed(rec), (True, True, False, False))

    def test_draw_perturbation(self):
        def recolor(r):
            r["draw"]["ops"][0]["color"] = "#010203"
        self.assertEqual(passed(self.perturbed(recolor)), (True, True, True, False))

    def test_layout_float_noise_tolerated(self):
        def noise(r):
            seg = r["layout"]["edges"][0]["path"][0]
            seg[2] = seg[2] * (1 + 1e-9)
        self.assertEqual(passed(self.perturbed(noise)), (True, True, True, True))

    def test_dot_text_exact(self):
        rec = self.perturbed(lambda r: r["layout"].update(dot=r["layout"]["dot"] + " "))
        self.assertEqual(passed(rec), (True, True, False, False))

    def test_unsupported_and_crash_fail_everything(self):
        g = golden(self.ok_case)
        for st in ("unsupported", "crash", "timeout"):
            rec = score(g, {"status": st, "error": {"kind": st, "stage": "model", "msg": ""}})
            self.assertEqual(passed(rec), (False, False, False, False))

    def test_partial_rust_output(self):
        g = golden(self.ok_case)
        r = {k: copy.deepcopy(v) for k, v in g.items() if k != "layout"}
        r.update(status="error", error={"kind": "x", "stage": "layout", "msg": "not yet"})
        self.assertEqual(passed(score(g, r)), (True, True, False, False))

    def test_rust_status_must_be_ok(self):
        g = golden(self.ok_case)
        r = copy.deepcopy(g)
        r.update(status="error", error={"kind": "x", "stage": "graph", "msg": ""})
        self.assertEqual(passed(score(g, r)), (True, False, False, False))   # sections beyond its own error stage don't count
        r.update(status="unsupported")
        self.assertEqual(passed(score(g, r)), (False, False, False, False))

    def test_malformed_rust_documents(self):
        g = golden(self.ok_case)
        for bad in ({"status": "unsupported", "error": "boom"}, {"status": "ok", "model": [], "graph": 1},
                    {"status": "error", "error": ["x"]}, {}):
            rec = score(g, bad)
            self.assertEqual(passed(rec), (False, False, False, False), bad)
            self.assertIsInstance(all_diffs(g, bad), list)

    def test_java_error_stage(self):
        g = golden(self.ok_case)
        jg = {k: v for k, v in g.items() if k not in ("graph", "layout")}
        jg.update(status="error", error={"kind": "ErrorFatal", "stage": "graph", "msg": "boom"})
        same = dict(jg, error={"kind": "Whatever", "stage": "graph", "msg": "other text"})
        self.assertEqual(passed(score(jg, same)), (True, True, True, True))
        wrong_stage = dict(jg, error={"kind": "x", "stage": "layout", "msg": ""})
        self.assertEqual(passed(score(jg, wrong_stage)), (True, False, False, False))
        self.assertEqual(passed(score(jg, copy.deepcopy(g))), (True, False, False, False))  # Rust "succeeds" where Java threw


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    unittest.main(verbosity=1)
