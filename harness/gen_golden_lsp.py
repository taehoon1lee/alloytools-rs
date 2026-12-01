"""Builds the LSP sessions (harness/lsp/sessions.json) and records the Java 6.2.0 language server's transcripts
(harness/golden_lsp/<session>.json). TASKS_GUI G5.4; protocol in harness/SCHEMA_LSP.md.

Environment builder only (the loop never runs this).

  python harness/gen_golden_lsp.py                 # sessions + all goldens (Java LSP from the 6.2.0 jar, -j 4)
  python harness/gen_golden_lsp.py --filter farmer # re-record a subset
  python harness/gen_golden_lsp.py --sessions-only

One session per corpus model, run against a fresh server whose workspace root is the model's directory:
  initialize, initialized, didOpen(model)
  symbols     textDocument/documentSymbol
  commands    textDocument/codeLens, textDocument/documentLink, ListAlloyCommands (-> alloy/commandsListResult)
  hover       textDocument/hover       at up to 24 identifier positions (evenly sampled, comments skipped)
  definition  textDocument/definition  at the same positions
  references  textDocument/references  at 4 of them (searches every .als in the workspace directory)
  rename      textDocument/rename      at the same 4 (newName "Renamed_")
  workspace   workspace/symbol         one query (first letter of the first sampled name)
  diagnostics a syntax error appended, a keyword misspelled mid-file, a type error appended, then the original
              text again: each followed by codeLens (+ documentSymbol and a hover while broken)
  execute     ExecuteAlloyCommand on the first command when Java solves it in < 3 s (CLI golden), with every
              alloy/showExecutionOutput until RunCompleted, then the final publishDiagnostics
"""
from __future__ import annotations

import argparse
import json
import re
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from common import HARNESS, ROOT, golden_name, load_json
from lsp_common import (GOLDEN_LSP, LSP_DIR, LSP_QUICK, LSP_SESSIONS, java_lsp_cmd, run_session)

N_POS, N_REF = 24, 4
EXEC_LIMIT_MS = 3000
KEYWORDS = set("""abstract all and as assert but check disj else exactly expect extends fact for fun iden iff implies
in Int int let lone module no none not one open or pred run set sig some sum univ seq this var enum private
always eventually after before historically once releases since triggered until steps String steps""".split())
IDENT = re.compile(r"[A-Za-z_][A-Za-z0-9_'\"]*")


def comment_mask(text: str) -> list[bool]:
    """True for characters inside //, -- or /* */ comments."""
    mask = [False] * len(text)
    i, n = 0, len(text)
    while i < n:
        if text.startswith("/*", i):
            j = text.find("*/", i + 2)
            j = n if j < 0 else j + 2
            for k in range(i, j):
                mask[k] = True
            i = j
        elif text.startswith("//", i) or text.startswith("--", i):
            j = text.find("\n", i)
            j = n if j < 0 else j
            for k in range(i, j):
                mask[k] = True
            i = j
        else:
            i += 1
    return mask


def lsp_pos(text: str, offset: int) -> tuple[int, int]:
    """(line, UTF-16 character) of a str offset; lines split at \\n (a \\r stays part of the line)."""
    line = text.count("\n", 0, offset)
    start = text.rfind("\n", 0, offset) + 1
    return line, len(text[start:offset].encode("utf-16-le")) // 2


def identifier_positions(text: str) -> list[tuple[int, int, str]]:
    mask = comment_mask(text)
    toks = [(m.start(), m.group(0)) for m in IDENT.finditer(text)
            if not mask[m.start()] and m.group(0) not in KEYWORDS]
    if not toks:
        return []
    if len(toks) > N_POS:
        idx = sorted({round(i * (len(toks) - 1) / (N_POS - 1)) for i in range(N_POS)})
        toks = [toks[i] for i in idx]
    out = []
    for off, tok in toks:
        line, ch = lsp_pos(text, off + (1 if len(tok) > 1 else 0))
        out.append((line, ch, tok))
    return out


def first_keyword(text: str, word: str) -> int | None:
    mask = comment_mask(text)
    for m in re.finditer(r"\b" + word + r"\b", text):
        if not mask[m.start()]:
            return m.start()
    return None


def make_session(entry: dict) -> dict:
    path = ROOT / entry["path"]
    text = path.read_text(encoding="utf-8")
    doc = {"textDocument": {"uri": "<URI>"}}
    steps: list[dict] = [
        {"cat": "init", "req": "initialize",
         "params": {"processId": None, "rootUri": "<ROOT>/" + path.parent.relative_to(ROOT).as_posix(), "capabilities": {}}},
        {"note": "initialized", "params": {}},
        {"note": "textDocument/didOpen",
         "params": {"textDocument": {"uri": "<URI>", "languageId": "alloy", "version": 1, "text": "<TEXT>"}}},
        {"cat": "symbols", "req": "textDocument/documentSymbol", "params": doc},
        {"cat": "commands", "req": "textDocument/codeLens", "params": doc},
        {"cat": "commands", "req": "textDocument/documentLink", "params": doc},
        {"cat": "commands", "req": "ListAlloyCommands", "params": "<URI>"},
    ]
    pos = identifier_positions(text)
    for line, ch, _ in pos:
        steps.append({"cat": "hover", "req": "textDocument/hover",
                      "params": {"textDocument": {"uri": "<URI>"}, "position": {"line": line, "character": ch}}})
    for line, ch, _ in pos:
        steps.append({"cat": "definition", "req": "textDocument/definition",
                      "params": {"textDocument": {"uri": "<URI>"}, "position": {"line": line, "character": ch}}})
    refs = [pos[round(i * (len(pos) - 1) / (N_REF - 1))] for i in range(N_REF)] if len(pos) >= N_REF else pos
    refs = list(dict.fromkeys(refs))
    for line, ch, _ in refs:
        steps.append({"cat": "references", "req": "textDocument/references",
                      "params": {"textDocument": {"uri": "<URI>"}, "position": {"line": line, "character": ch},
                                 "context": {"includeDeclaration": True}}})
    for line, ch, _ in refs:
        steps.append({"cat": "rename", "req": "textDocument/rename",
                      "params": {"textDocument": {"uri": "<URI>"}, "position": {"line": line, "character": ch},
                                 "newName": "Renamed_"}})
    query = pos[0][2][0].lower() if pos else "a"
    steps.append({"cat": "workspace", "req": "workspace/symbol", "params": {"query": query}})

    hover0 = ({"textDocument": {"uri": "<URI>"}, "position": {"line": pos[0][0], "character": pos[0][1]}}
              if pos else {"textDocument": {"uri": "<URI>"}, "position": {"line": 0, "character": 0}})
    edits = [{"$text": "append", "s": "\nsig {"}]
    at = first_keyword(text, "sig")
    if at is not None:
        edits.append({"$text": "splice", "at": at, "del": 3, "ins": "sgi"})
    edits.append({"$text": "append", "s": "\nfact { no NoSuchThing_ }"})
    version = 2
    for e in edits:
        steps.append({"note": "textDocument/didChange",
                      "params": {"textDocument": {"uri": "<URI>", "version": version}, "contentChanges": [{"text": e}]}})
        version += 1
        steps.append({"cat": "diagnostics", "req": "textDocument/codeLens", "params": doc})
        steps.append({"cat": "diagnostics", "req": "textDocument/documentSymbol", "params": doc})
        steps.append({"cat": "diagnostics", "req": "textDocument/hover", "params": hover0})
    steps.append({"note": "textDocument/didChange",
                  "params": {"textDocument": {"uri": "<URI>", "version": version}, "contentChanges": [{"text": "<TEXT>"}]}})
    steps.append({"cat": "diagnostics", "req": "textDocument/codeLens", "params": doc})

    g = load_json(HARNESS / "golden" / golden_name(entry["id"])) or {}
    cmds = g.get("commands") or []
    if cmds and cmds[0].get("status") in ("SAT", "UNSAT") and (cmds[0].get("total_ms") or 1e9) < EXEC_LIMIT_MS:
        steps.append({"cat": "execute", "req": "ExecuteAlloyCommand", "wait": "run_completed",
                      "params": ["<URI>", 0, "$cmd0_line", "$cmd0_char"]})
    return {"id": entry["id"], "file": entry["path"], "steps": steps}


def fill_command_positions(session: dict, java_steps: list[dict]) -> None:
    """The ExecuteAlloyCommand arguments are the ones Java's codeLens put on command 0 (what an editor sends)."""
    lens = next((s for s in java_steps if s["cat"] == "commands" and s["k"] == 4), None)
    result = ((lens or {}).get("response") or {}).get("result") or []
    if not result:  # Java shows no command (e.g. the LSP's resolution mode 2 rejects the model): nothing to click
        session["steps"] = [st for st in session["steps"] if st.get("req") != "ExecuteAlloyCommand"]
        return
    for st in session["steps"]:
        if st.get("req") == "ExecuteAlloyCommand":
            args = result[0]["command"]["arguments"]
            st["params"] = ["<URI>", 0, args[2], args[3]]


def session_golden_name(sid: str) -> str:
    return golden_name(sid)


def record(session: dict) -> dict:
    t0 = time.time()
    tmp = dict(session)
    # pass 1 has placeholder command positions only in the execute step, which comes last
    out = run_session(java_lsp_cmd(), tmp, stderr_path=None)
    return {"schema": 1, "tool": "java-alloy-6.2.0-lsp", "session": session["id"], "file": session["file"],
            "seconds": round(time.time() - t0, 2), "error": out["error"], "steps": out["steps"]}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--filter")
    ap.add_argument("--sessions-only", action="store_true")
    ap.add_argument("-j", type=int, default=4)
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    corpus = json.loads((HARNESS / "corpus.json").read_text(encoding="utf-8"))
    sessions = [make_session(e) for e in sorted(corpus, key=lambda e: e["id"])]

    # the execute step needs Java's codeLens position of command 0: take it from a quick Java pass over the
    # commands part only (cheap), so that sessions.json is self-contained
    def lens_positions(s):
        head = {"id": s["id"], "file": s["file"], "steps": s["steps"][:7]}
        return run_session(java_lsp_cmd(), head)["steps"]

    todo = [s for s in sessions if not a.filter or a.filter in s["id"]]
    old = {s["id"]: s for s in (json.loads(LSP_SESSIONS.read_text(encoding="utf-8")) if LSP_SESSIONS.exists() else [])}
    need = [s for s in sessions if any(st.get("req") == "ExecuteAlloyCommand" for st in s["steps"])
            and (s in todo or s["id"] not in old)]
    with ThreadPoolExecutor(max_workers=a.j) as ex:
        for s, steps in zip(need, ex.map(lens_positions, need)):
            fill_command_positions(s, steps)
    need_ids = {s["id"] for s in need}
    sessions = [old[s["id"]] if s["id"] not in need_ids and s["id"] in old else s for s in sessions]
    LSP_DIR.mkdir(parents=True, exist_ok=True)
    LSP_SESSIONS.write_text(json.dumps(sessions, indent=0), encoding="utf-8")
    quick = [s["id"] for i, s in enumerate(sessions) if i % 10 == 0]
    LSP_QUICK.write_text("# LSP smoke subset (every 10th session)\n" + "\n".join(quick) + "\n", encoding="utf-8")
    n_steps = sum(1 for s in sessions for st in s["steps"] if "req" in st)
    print(f"{len(sessions)} sessions, {n_steps} request steps -> {LSP_SESSIONS.relative_to(ROOT)}")
    if a.sessions_only:
        return 0

    GOLDEN_LSP.mkdir(parents=True, exist_ok=True)
    t0 = time.time()
    done = 0

    def job(s):
        g = record(s)
        (GOLDEN_LSP / session_golden_name(s["id"])).write_text(json.dumps(g, ensure_ascii=False), encoding="utf-8")
        return s["id"], g

    with ThreadPoolExecutor(max_workers=a.j) as ex:
        for sid, g in ex.map(job, todo):
            done += 1
            flag = f"  ERROR {g['error']}" if g["error"] else ""
            print(f"[{done}/{len(todo)}] {sid}  {len(g['steps'])} steps  {g['seconds']}s{flag}", flush=True)
    print(f"recorded {len(todo)} sessions in {time.time() - t0:.0f}s")
    return 0


if __name__ == "__main__":
    sys.exit(main())
