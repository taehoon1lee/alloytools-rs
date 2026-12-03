# alloytools-rs (`alloy-rs`) — Pure-Rust Alloy Analyzer 6.2.0

[![Crates.io](https://img.shields.io/crates/v/alloytools-rs.svg)](https://crates.io/crates/alloytools-rs)
[![GitHub Release](https://img.shields.io/github/v/release/taehoon1lee/alloytools-rs)](https://github.com/taehoon1lee/alloytools-rs/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

English | [한국어](https://github.com/taehoon1lee/alloytools-rs/blob/main/README.ko.md)

`alloytools-rs` (`alloy-rs`) is a **pure-Rust port of the [Alloy Analyzer](https://alloytools.org) 6.2.0** formal specification and relational model-finding tool. It parses and type-checks Alloy (`.als`) models, translates each `run` and `check` command through a port of the Kodkod/Pardinus relational engine (including Alloy 6 temporal logic with `var`, LTL, and past operators), and solves them with a built-in BatSat SAT solver. Together with its Language Server (`alloy-rs lsp`), graph visualizer (`alloy-viz`), and desktop GUI (`gui/`), the goal is to give **identical answers to Java Alloy 6.2.0** while running **~14× faster** with **no JVM and no C/C++ toolchain required**.

## Features

- Runs `run` and `check` commands, including Alloy 6 temporal logic (`var`, LTL and past operators, `steps` scopes)
- Prints one JSON document per invocation: command headers, verdict, timings, CNF statistics and the first
  instance or counterexample
- Exports instances as Alloy 6.2.0 XML
- Counts solutions
- Optionally re-checks SAT instances with an independent AST evaluator
- **Language Server (`alloy-rs lsp`)**: Alloy LSP server over stdio supporting diagnostics, hover, go-to-definition, references, and rename
- **Visualizer & Desktop GUI**: Ported Alloy graph visualizer (`crates/alloy-viz`) and an experimental Tauri 2 desktop application ([`gui/`](https://github.com/taehoon1lee/alloytools-rs/blob/main/gui/README.md)) with static/temporal solution navigation
- Written entirely in Rust under the MIT license

## Installation

### Prebuilt binaries

Binaries for Windows, Linux and macOS are attached to each
[GitHub release](https://github.com/taehoon1lee/alloytools-rs/releases).

### From crates.io

```sh
cargo install alloytools-rs        # installs the `alloy-rs` binary
```

### From source

A recent stable Rust toolchain is enough. The git submodules are only needed for testing, not for building.

```sh
git clone https://github.com/taehoon1lee/alloytools-rs.git
cd alloytools-rs
cargo build --release              # binary: target/release/alloy-rs (.exe on Windows)
```

## Usage

Given `model.als`:

```alloy
sig Node { link: lone Node }

run { some link } for 3

assert NoSelfLoop { no n: Node | n in n.link }
check NoSelfLoop for 3
```

run all of its commands:

```sh
alloy-rs exec --json --file model.als
```

The output is a single line of JSON. Formatted and abridged to the second command:

```json
{
  "status": "ok",
  "command_count": 2,
  "commands": [
    {
      "index": 1,
      "label": "NoSelfLoop",
      "kind": "check",
      "scope": "Check NoSelfLoop for 3",
      "status": "SAT",
      "instance": {
        "trace_length": 1,
        "loop": -1,
        "states": [
          {
            "this/Node": [["Node$0"], ["Node$1"], ["Node$2"]],
            "this/Node.link": [["Node$0", "Node$0"], ["Node$1", "Node$2"], ["Node$2", "Node$2"]],
            "skolem:$NoSelfLoop_n": [["Node$2"]]
          }
        ]
      }
    }
  ]
}
```

For a `check` command, `SAT` means that a counterexample was found.

More examples (command indices start at 0):

```sh
# parse and type-check only, and list the commands
alloy-rs exec --file model.als --no-solve

# count up to 100 solutions of the first command, without symmetry breaking
alloy-rs exec --file model.als --command 0 --symmetry 0 --count 100 --no-instance

# write the instance of the first command as Alloy XML
alloy-rs exec --file model.als --command 0 --xml instance.xml
```

### Options

| Option | Description |
|---|---|
| `--file <F>` | Model file to execute (required) |
| `--json` | Print the JSON document (the default, unless `--xml` is given) |
| `--display-name <N>` | Name reported in the `file` field |
| `--command <I>` | Run only command `I` (default: all commands) |
| `--no-solve` | Parse and list the commands without solving |
| `--timeout-ms <MS>` | Per-command timeout (default: 60000). A timeout stops the remaining commands |
| `--symmetry <S>` | Symmetry breaking level (default: 20) |
| `--count <N>` | Also count solutions, up to `N` |
| `--no-instance` | Omit instances from the output |
| `--verify` | Re-check SAT instances with the independent evaluator (same as `ALLOY_RS_VERIFY=1`) |
| `--xml <PATH>` | Write the instance as Alloy XML (`-` for stdout). Needs `--command` if the model has several commands |

Exit code `3` means that a command timed out. The full JSON format is described in
[harness/SCHEMA.md](harness/SCHEMA.md).

### Language Server (LSP)

Start the Alloy Language Server over standard input/output for editor integration:

```sh
alloy-rs lsp
```

## Compatibility and performance

Measured against Java Alloy 6.2.0 on 199 model files from the
[Alloy models repository](https://github.com/AlloyTools/models) and Alloy's bundled examples
(as of 2026-11-24):

| Check | Result |
|---|---|
| File status and command list | 199/199 |
| SAT / UNSAT / ERROR verdict per command | 465/465 |
| Solution counts with symmetry breaking off | 432/432 |
| Total command time, sequential | 20.47 s vs. 285.66 s for Java (about 14× faster) |

The Java timings include JVM start-up and JIT warm-up for each file, and timings vary with machine load.
Error positions are not fully matched yet. See [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md#current-status)
for the detailed status and the excluded commands.

## Project structure

| Path | Contents |
|---|---|
| `crates/alloy-core` | Lexer, parser, AST, module loading, type checker |
| `crates/alloy-translate` | Alloy → Kodkod/Pardinus translation, bounds, instances, XML |
| `crates/pardinus` | Relational engine (port of Kodkod/Pardinus), including temporal solving |
| `crates/satsolver` | SAT solver trait and backend |
| `crates/batsat` | Vendored, modified copy of the BatSat solver |
| `crates/alloy-viz` | Graph visualizer pipeline (instance XML → model → graph → layout) |
| `crates/alloy-lsp` | Alloy Language Server (`alloy-rs lsp`) |
| `crates/alloy-cli` | The `alloy-rs` binary |
| `gui/` | Experimental Tauri 2 desktop app (separate Cargo workspace; see [`gui/README.md`](https://github.com/taehoon1lee/alloytools-rs/blob/main/gui/README.md)) |
| `harness/` | Comparison harness against Java Alloy |
| `reference/` | Pinned Java sources and sample models (git submodules) |
| `docs/` | Project documentation |

## Development

```sh
cargo test -q                      # unit tests
python harness/check.py --quick    # compare a smoke set with Java Alloy
python harness/check.py --gate     # full comparison; fails on any regression
```

The comparison harness needs Python, a JDK and the reference submodules. See
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) for the setup.

Guidelines for changes:

- Port, don't invent: where behavior differs from Java Alloy, follow the corresponding Java code.
- Use pure-Rust dependencies only.
- Do not special-case models or hard-code answers.
- `python harness/check.py --gate` must pass.

## Documentation

| Document | Contents |
|---|---|
| [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) | Repository layout, test harness, current status, debugging |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Solving pipeline, temporal logic, solution counting |
| [docs/EXACT_PORT.md](docs/EXACT_PORT.md) | Translation pipeline and how its exactness is verified |
| [docs/GUI_PORT.md](docs/GUI_PORT.md) | Visualizer & GUI port design |
| [docs/JAVA_MAP.md](docs/JAVA_MAP.md) | Java file ↔ Rust module map |
| [docs/LOOP.md](docs/LOOP.md) | The agent loop used to port the code |
| [gui/README.md](https://github.com/taehoon1lee/alloytools-rs/blob/main/gui/README.md) | Desktop app build & tests |
| [harness/SCHEMA.md](harness/SCHEMA.md) | JSON output format |

## License

MIT. [LICENSE](LICENSE) includes the upstream Alloy, Kodkod, MiniSat and BatSat notices, as well as the
MIT (Massachusetts Institute of Technology) no-endorsement clause. See
[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) for the provenance of each component.
