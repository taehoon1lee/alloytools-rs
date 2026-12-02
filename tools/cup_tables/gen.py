"""Regenerates crates/alloy-core/src/cup_tables.rs from the Alloy 6.2.0 jar (environment builder tool).

  python tools/cup_tables/gen.py

1. javap the jar's CompParser.syntax_error and read its `ch.put(<int>, "<text>")` pairs from the bytecode (the
   terminal display names Java prints; taken from the jar, not from the master Alloy.cup in reference/).
2. DumpCupTables.java (reflection on CompParser's static tables + CompSym constants) writes the Rust file.
"""
from __future__ import annotations

import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
JAR = ROOT / "reference" / "bin" / "org.alloytools.alloy.dist.jar"
HERE = Path(__file__).resolve().parent
CLASSES = HERE / "classes"
OUT = ROOT / "crates" / "alloy-core" / "src" / "cup_tables.rs"
SEP = ";" if os.name == "nt" else ":"


def display_pairs() -> list[tuple[int, str]]:
    """(CompSym id, text) in the order syntax_error puts them into its LinkedHashMap."""
    out = subprocess.run(["javap", "-c", "-p", "-constants", "-cp", str(JAR), "edu.mit.csail.sdg.parser.CompParser"],
                         capture_output=True, text=True, encoding="utf-8", errors="replace").stdout
    start = out.index("void syntax_error(java_cup.runtime.Symbol)")
    body = out[start:out.index("java/util/TreeSet", start)]
    pairs: list[tuple[int, str]] = []
    pending: int | None = None
    for line in body.splitlines():
        m = re.search(r"\b(?:bipush|sipush)\s+(-?\d+)", line)
        if m:
            pending = int(m.group(1))
            continue
        m = re.search(r"\biconst_(m1|\d)\b", line)
        if m:
            pending = -1 if m.group(1) == "m1" else int(m.group(1))
            continue
        m = re.search(r"// String (.*)$", line)
        if m and pending is not None:
            text = m.group(1)
            # javap -constants prints the string as in the constant pool (escapes as Java source would)
            text = text.encode("latin-1", "backslashreplace").decode("unicode_escape")
            pairs.append((pending, text))
            pending = None
    return pairs


def main() -> int:
    pairs = display_pairs()
    if len(pairs) < 50:
        print(f"could not read syntax_error's display map from the jar ({len(pairs)} pairs)")
        return 1
    disp = HERE / "display.tsv"
    disp.write_text("".join(f"{k}\t{v}\n" for k, v in pairs), encoding="utf-8")
    CLASSES.mkdir(exist_ok=True)
    r = subprocess.run(["javac", "-nowarn", "-encoding", "UTF-8", "-cp", str(JAR), "-d", str(CLASSES),
                        str(HERE / "DumpCupTables.java")], capture_output=True, text=True)
    if r.returncode != 0:
        print(r.stderr)
        return 1
    r = subprocess.run(["java", "-cp", f"{JAR}{SEP}{CLASSES}", "DumpCupTables", str(disp), str(OUT)],
                       capture_output=True, text=True)
    print(r.stdout.strip(), r.stderr.strip()[-2000:])
    return r.returncode


if __name__ == "__main__":
    sys.exit(main())
