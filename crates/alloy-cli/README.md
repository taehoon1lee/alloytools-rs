# alloytools-rs (`alloy-rs`)

A pure-Rust port of the [Alloy Analyzer](https://alloytools.org) 6.2.0 formal specification and
relational model-finding tool (parser, type checker, Kodkod/Pardinus translation including Alloy 6
temporal logic, built-in BatSat SAT solver, and stdio LSP server). It aims to give the same answers
as Java Alloy 6.2.0 while running ~14× faster — with no JVM and no C/C++ toolchain required.

```sh
cargo install alloytools-rs        # installs the `alloy-rs` binary
alloy-rs exec --json --file model.als
alloy-rs lsp                       # Alloy Language Server over stdio
```

Prebuilt binaries for Windows, Linux and macOS are attached to each
[GitHub release](https://github.com/taehoon1lee/alloytools-rs/releases).

The `exec` command prints a JSON document with one entry per `run`/`check` command (status, bounds,
CNF statistics, timings, and the first instance or counterexample), and can also export Alloy 6.2.0
XML (`--xml`), count solutions (`--count`), and verify SAT instances (`--verify`).

See the [GitHub repository](https://github.com/taehoon1lee/alloytools-rs) for full options,
Java Alloy 6.2.0 compatibility benchmarks, architecture docs, and the experimental desktop GUI.

## License

MIT. See `LICENSE` (includes the upstream Alloy, Kodkod, MiniSat and BatSat notices).
