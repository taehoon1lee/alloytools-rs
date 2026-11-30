# The agent loop

This Java → Rust rewrite is built as a loop-engineering environment. Opus built the environment; the actual
porting is done by **separate Haiku sessions running in an iteration loop**. There is a single judge: the score
of `python harness/check.py` (see [DEVELOPMENT.md](DEVELOPMENT.md)).

The loop files are in `loop/`; the rules every session reads are in [../CLAUDE.md](../CLAUDE.md).

All commands below are run from the repository root.

## Running the Haiku loop

### Option A — headless driver (recommended)
Every iteration starts a Haiku session with a **fresh context** and performs one task.
```powershell
pwsh -File loop/run-loop.ps1                          # defaults: --model haiku, up to 100 iterations, 45 min each
pwsh -File loop/run-loop.ps1 -MaxIterations 10 -IterationTimeoutMin 30 -MaxBudgetUsdPerIter 2
New-Item loop/STOP                                    # stop after the current iteration
```
After every iteration the driver:
1. reverts any change to protected files (harness/, PROMPT.md, CLAUDE.md, the driver, settings)
2. commits leftover uncommitted changes
3. **re-runs the full gates** (`check.py --gate --update-best`, then the GUI gate `check_viz.py --gate --update-best`)
   - pass → updates and commits the baseline (best.json)
   - build failure / regression → keeps that iteration's work on a `rejected/iter-NNN` branch, resets HEAD to the state before the iteration and records the reason in `loop/LAST_REJECTED.md`, which the next iteration reads
4. stops after 4 consecutive iterations without changes under `crates/` (stuck detection)

GUI (visualizer) port loop: `pwsh -File loop/run-loop.ps1 -PromptName loop\PROMPT_GUI.md` — tasks in
`loop/TASKS_GUI.md`, log in `loop/PROGRESS_GUI.md`, plan in [GUI_PORT.md](GUI_PORT.md).

Logs: `loop/logs/driver.log` (summary), `loop/logs/iter-NNN-*.jsonl` (full stream-json of each session).
To test the driver itself without calling Claude, substitute a fake agent with `-Agent <fake-agent.ps1>`.

### Option B — interactive Haiku session
```powershell
claude --model haiku --settings loop/haiku-settings.json
> /loop read loop/PROMPT.md and perform one iteration following that procedure
```
Context keeps accumulating in one session (with automatic summarization), so Option A is better for long runs.
In Option B nothing reverts regressions for you, so run `python harness/check.py --gate` yourself now and then.

## Watching progress
```powershell
python harness/check.py --no-build          # current scoreboard (skip the build)
Get-Content harness/results/history.csv     # score history per run
Get-Content loop/PROGRESS.md -Tail 30       # Haiku work log
git log --oneline | Select-Object -First 20
```

## Anti-cheating
Rust code must not read golden files or special-case file names (CLAUDE.md). Protected files are guarded twice:
the deny rules in `loop/haiku-settings.json` (the driver applies them to Haiku only, via `--settings`) and the
driver's automatic revert. The deny rules do not apply to interactive sessions (Option B), so start those with
`claude --model haiku --settings loop/haiku-settings.json`.
