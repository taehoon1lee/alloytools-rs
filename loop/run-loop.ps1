<#
.SYNOPSIS
  Loop-engineering driver: runs fresh headless Claude sessions (default model: haiku), one task per
  iteration, and keeps the repository monotonically green.

.DESCRIPTION
  Each iteration:
    1. feeds loop/PROMPT.md to `claude -p --model <Model>` (fresh context every time), cwd = repo root
    2. restores any protected file the agent touched (harness/, loop/PROMPT*.md, this script, CLAUDE.md) and
       resets the baselines (best.json, viz_best.json) to their pre-iteration content
    3. auto-commits leftover changes, rejects the iteration if crates/ reference the answers ($AuditPattern),
       then runs the full gates (CLI, then GUI/visualizer):
         python harness/check.py --gate --update-best
         python harness/check_viz.py --gate --update-best --no-build
         python harness/check_xml.py --gate --update-best --no-build
         python harness/check_lsp.py --gate --update-best --no-build
       - pass  -> baselines (harness/results/best.json, viz_best.json, xml_best.json, lsp_best.json) updated and committed
       - fail  -> the iteration's commits are saved on branch rejected/iter-NNN-*, HEAD is reset to the
                  pre-iteration commit, and loop/LAST_REJECTED.md explains why (next iteration reads it)
    4. stops after -MaxNoProgress iterations without a commit touching crates/, or when loop/STOP exists.

.EXAMPLE
  pwsh -File loop/run-loop.ps1                         # haiku, up to 100 iterations
  pwsh -File loop/run-loop.ps1 -MaxIterations 5 -IterationTimeoutMin 30
  New-Item loop/STOP                                   # graceful stop after the current iteration
  # performance loop (rejected/neutral experiments are notes-only commits, so allow more of them in a row):
  pwsh -File loop/run-loop.ps1 -PromptName loop\PROMPT_PERF.md -Model sonnet -MaxIterations 12 -IterationTimeoutMin 75 -MaxNoProgress 8
  # GUI (visualizer) port loop, judged by harness/check_viz.py (both gates run in every mode):
  pwsh -File loop/run-loop.ps1 -PromptName loop\PROMPT_GUI.md
  # LSP port loop (judged by harness/check_lsp.py) and visualizer perf loop (check_viz.py --perf):
  pwsh -File loop/run-loop.ps1 -PromptName loop\PROMPT_LSP.md
  pwsh -File loop/run-loop.ps1 -PromptName loop\PROMPT_VIZPERF.md -Model sonnet -MaxNoProgress 6
#>
[CmdletBinding()]
param(
    [int]$MaxIterations = 100,
    [string]$Model = "haiku",
    [int]$IterationTimeoutMin = 45,
    [int]$MaxNoProgress = 4,
    [double]$MaxBudgetUsdPerIter = 0,
    # Prompt fed to the agent, relative to the repo root: "loop\PROMPT.md" (port/parity), "loop\PROMPT_PERF.md"
    # (performance) or "loop\PROMPT_GUI.md" (GUI/visualizer port).
    [string]$PromptName = "loop\PROMPT.md",
    [switch]$NoGate,
    # Testing only: path to a .ps1 that stands in for the claude agent (driver self-test).
    [string]$Agent = ""
)

$ErrorActionPreference = "Continue"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
[Environment]::CurrentDirectory = $Root
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:PYTHONUTF8 = "1"
$Logs = Join-Path $Root "loop\logs"
New-Item -ItemType Directory -Force $Logs | Out-Null
$DriverLog = Join-Path $Logs "driver.log"
$PromptFile = Join-Path $Root $PromptName
$Rejected = Join-Path $Root "loop\LAST_REJECTED.md"
$AgentSettings = Join-Path $Root "loop\haiku-settings.json"

# Paths the agent must never change (restored from the pre-iteration commit if touched).
$Protected = @(
    "harness/golden", "harness/golden_count", "harness/java-oracle/src", "harness/common.py",
    "harness/check.py", "harness/corpus.py", "harness/gen_golden.py", "harness/setup.py",
    "harness/corpus.json", "harness/quick.txt", "harness/SCHEMA.md",
    "harness/golden_viz", "harness/viz", "harness/viz_common.py", "harness/check_viz.py", "harness/gen_golden_viz.py",
    "harness/SCHEMA_VIZ.md", "harness/test_viz_harness.py", "harness/check_xml.py",
    "harness/golden_lsp", "harness/lsp", "harness/lsp_common.py", "harness/check_lsp.py", "harness/gen_golden_lsp.py",
    "harness/SCHEMA_LSP.md", "harness/gen_viz_perf.py", "harness/golden_viz_perf.json",
    "loop/PROMPT.md", "loop/PROMPT_PERF.md", "loop/PROMPT_GUI.md", "loop/PROMPT_LSP.md", "loop/PROMPT_VIZPERF.md", "tools/ab.py", "loop/run-loop.ps1", "loop/haiku-settings.json", "CLAUDE.md", ".claude/settings.json", ".gitattributes"
)

# Baselines only grow through the driver's own `--update-best`: any edit by the agent is undone before the gates.
$Baselines = @("harness/results/best.json", "harness/results/viz_best.json", "harness/results/xml_best.json",
    "harness/results/lsp_best.json")
# Rust code must never read the answers or run the Java oracle (comments naming oracle classes are fine; reading the
# Java-made inputs under harness/viz/inputs in tests is fine too).
$AuditPattern = 'harness/golden|golden_viz|golden_lsp|golden_count|cases\.json|sessions\.json|java-oracle|Command::new\(.java'

function Write-Log([string]$m) {
    $line = "[{0}] {1}" -f (Get-Date -Format "yyyy-MM-dd HH:mm:ss"), $m
    Write-Host $line
    Add-Content -Path $DriverLog -Value $line -Encoding utf8
}

# NOTE: never name this function "Git" - PowerShell is case-insensitive and it would call itself.
function Invoke-Git {
    $out = & git.exe @args 2>$null
    if ($null -eq $out) { return "" }
    return (($out | ForEach-Object { "$_" }) -join "`n").Trim()
}

function Get-Score {
    $h = Join-Path $Root "harness\results\history.csv"
    if (-not (Test-Path $h)) { return "-" }
    $last = Get-Content $h | Where-Object { $_ -match ",full," } | Select-Object -Last 1
    if (-not $last) { return "-" }
    $c = $last.Split(",")
    $cli = "parse $($c[4])/$($c[3]) commands $($c[5])/$($c[3]) verdict $($c[7])/$($c[6]) perf $($c[8])/$($c[6]) (rust $($c[9])s java $($c[10])s)"
    $vh = Join-Path $Root "harness\results\viz_history.csv"
    if (-not (Test-Path $vh)) { return $cli }
    $vlast = Get-Content $vh | Where-Object { $_ -match ",full," } | Select-Object -Last 1
    if (-not $vlast) { return $cli }
    $v = $vlast.Split(",")
    $viz = "$cli | viz model $($v[4])/$($v[3]) graph $($v[5])/$($v[3]) layout $($v[6])/$($v[3]) draw $($v[7])/$($v[3])"
    $xl = Join-Path $Root "harness\results\xml_latest.json"
    if (Test-Path $xl) {
        try {
            $recs = (Get-Content $xl -Raw | ConvertFrom-Json).records
            $viz += " | xml $(@($recs | Where-Object { $_.ok }).Count)/$(@($recs).Count)"
        } catch { }
    }
    $lh = Join-Path $Root "harness\results\lsp_history.csv"
    if (Test-Path $lh) {
        $llast = Get-Content $lh | Where-Object { $_ -match ",full," } | Select-Object -Last 1
        if ($llast) {
            # time,rev,scope,sessions,steps,init,symbols,commands,diagnostics,hover,definition,references,rename,workspace,execute,diag_exact,...
            $l = $llast.Split(",")
            $ok = 0; for ($k = 5; $k -le 15; $k++) { $ok += [int]$l[$k] }
            $viz += " | lsp $ok/$($l[4]) (sym $($l[6]) cmd $($l[7]) diag $($l[8]) hov $($l[9]) def $($l[10]) ref $($l[11]) ren $($l[12]) ws $($l[13]) exe $($l[14]))"
        }
    }
    return $viz
}

function Restore-Protected([string]$base, [int]$iter) {
    $dirty = Invoke-Git status --porcelain -- @Protected
    $committed = Invoke-Git diff --name-only $base HEAD -- @Protected
    if (-not $dirty -and -not $committed) { return }
    Write-Log "iter ${iter}: agent touched protected files -> restoring: $(($dirty + ' ' + $committed) -replace '\s+', ' ')"
    Invoke-Git restore "--source=$base" --staged --worktree -- @Protected | Out-Null
    Invoke-Git clean -fdq -- @Protected | Out-Null
    Invoke-Git commit -qm "loop: restore protected files changed in iteration $iter" | Out-Null
}

# ---- preflight -------------------------------------------------------------------------------
& python harness/setup.py
if ($LASTEXITCODE -ne 0) { Write-Log "setup.py failed; aborting"; exit 1 }
if (-not (Invoke-Git rev-parse HEAD)) { Write-Log "not a git repository with commits; aborting"; exit 1 }
if (Invoke-Git status --porcelain) {
    Invoke-Git add -A | Out-Null
    Invoke-Git commit -qm "loop: snapshot before driver start" | Out-Null
}
if (-not (Test-Path "harness\results\best.json") -and -not $NoGate) {
    Write-Log "creating initial baseline"
    & python harness/check.py --update-best | Select-Object -First 12
    Invoke-Git add -A | Out-Null
    Invoke-Git commit -qm "loop: initial baseline" | Out-Null
}
if (-not (Test-Path "harness\results\xml_best.json") -and -not $NoGate) {
    Write-Log "creating initial GUI XML baseline"
    & python harness/check_xml.py --update-best | Select-Object -First 12
    Invoke-Git add -A | Out-Null
    Invoke-Git commit -qm "loop: initial GUI XML baseline" | Out-Null
}
if (-not (Test-Path "harness\results\lsp_best.json") -and -not $NoGate) {
    Write-Log "creating initial LSP baseline"
    & cargo build --release -q
    & python harness/check_lsp.py --update-best --no-build | Select-Object -First 12
    Invoke-Git add -A | Out-Null
    Invoke-Git commit -qm "loop: initial LSP baseline" | Out-Null
}
if (-not (Test-Path "harness\results\viz_best.json") -and -not $NoGate) {
    Write-Log "creating initial GUI baseline"
    & python harness/check_viz.py --update-best | Select-Object -First 12
    Invoke-Git add -A | Out-Null
    Invoke-Git commit -qm "loop: initial GUI baseline" | Out-Null
}
Write-Log "driver start: model=$Model maxIter=$MaxIterations timeout=${IterationTimeoutMin}m root=$Root score: $(Get-Score)"

$noProgress = 0
for ($i = 1; $i -le $MaxIterations; $i++) {
    if (Test-Path (Join-Path $Root "loop\STOP")) { Write-Log "loop/STOP found -> stopping"; break }
    $tag = "{0:D3}" -f $i
    $stamp = Get-Date -Format "yyyyMMdd-HHmmss"
    $out = Join-Path $Logs "iter-$tag-$stamp.jsonl"
    $err = Join-Path $Logs "iter-$tag-$stamp.stderr.txt"
    $before = Invoke-Git rev-parse HEAD
    if (-not $before) { Write-Log "cannot read HEAD; aborting"; break }
    Write-Log "iter ${i}: start (HEAD $($before.Substring(0,8)))"

    if ($Agent) {
        $exe = "pwsh"; $argList = @("-NoProfile", "-File", $Agent)
    } else {
        $exe = "claude"
        # deny rules (protected files) apply only to the loop agent, via loop/haiku-settings.json
        $argList = @("-p", "--model", $Model, "--dangerously-skip-permissions", "--settings", $AgentSettings,
            "--output-format", "stream-json", "--verbose")
        if ($MaxBudgetUsdPerIter -gt 0) { $argList += @("--max-budget-usd", "$MaxBudgetUsdPerIter") }
    }
    $p = Start-Process -FilePath $exe -ArgumentList $argList -WorkingDirectory $Root -RedirectStandardInput $PromptFile `
        -RedirectStandardOutput $out -RedirectStandardError $err -NoNewWindow -PassThru
    if (-not $p.WaitForExit($IterationTimeoutMin * 60 * 1000)) {
        Write-Log "iter ${i}: TIMEOUT after $IterationTimeoutMin min -> killing"
        & taskkill /F /T /PID $p.Id | Out-Null
    }
    # summarize the agent's final message
    $res = Get-Content $out -ErrorAction SilentlyContinue | Where-Object { $_ -match '"type":"result"' } | Select-Object -Last 1
    if ($res) {
        try {
            $r = $res | ConvertFrom-Json
            $txt = ("" + $r.result) -replace "\s+", " "
            if ($txt.Length -gt 300) { $txt = $txt.Substring(0, 300) }
            Write-Log "iter ${i}: agent done turns=$($r.num_turns) cost=`$$($r.total_cost_usd) :: $txt"
        } catch { Write-Log "iter ${i}: could not parse result line" }
    } else { Write-Log "iter ${i}: no result line (see $err)" }

    Restore-Protected $before $i
    foreach ($b in $Baselines) {
        if (Invoke-Git ls-tree --name-only $before -- $b) { Invoke-Git checkout $before -- $b | Out-Null }
    }
    if (Invoke-Git status --porcelain) {
        Invoke-Git add -A | Out-Null
        Invoke-Git commit -qm "loop: auto-commit leftovers of iteration $i" | Out-Null
    }

    if (-not $NoGate) {
        # comment-only lines (//, ///, //!) may name oracle files as the Java counterpart; code may not
        $audit = (Invoke-Git grep -n -I -E $AuditPattern -- crates) -split "`n" |
            Where-Object { $_ -and $_ -notmatch '^[^:]+:\d+:\s*//' }
        $vizRc = 0
        if ($audit) {
            $gate = @("crates/ must not read harness answers or run the Java oracle; offending lines:") + @($audit -split "`n")
            $gateRc = 1
            $build = $false
        } else {
            $gate = & python harness/check.py --gate --update-best 2>&1 | ForEach-Object { "$_" }
            $gateRc = $LASTEXITCODE
            $build = [bool]($gate | Select-String -SimpleMatch "BUILD FAILED")
            if ($gateRc -eq 0 -and -not $build) {
                # GUI gate (the release binary was just built by check.py)
                $vizGate = & python harness/check_viz.py --gate --update-best --no-build 2>&1 | ForEach-Object { "$_" }
                $vizRc = $LASTEXITCODE
                $gate = @($gate) + @("", "--- GUI gate (harness/check_viz.py) ---") + @($vizGate)
                if ($vizRc -eq 0) {
                    $xmlGate = & python harness/check_xml.py --gate --update-best --no-build 2>&1 | ForEach-Object { "$_" }
                    $vizRc = $LASTEXITCODE
                    $gate = @($gate) + @("", "--- GUI XML gate (harness/check_xml.py) ---") + @($xmlGate)
                }
                if ($vizRc -eq 0) {
                    $lspGate = & python harness/check_lsp.py --gate --update-best --no-build 2>&1 | ForEach-Object { "$_" }
                    $vizRc = $LASTEXITCODE
                    $gate = @($gate) + @("", "--- LSP gate (harness/check_lsp.py) ---") + @($lspGate)
                }
            }
        }
        if ($gateRc -ne 0 -or $build -or $vizRc -ne 0) {
            $branch = "rejected/iter-$tag-$stamp"
            Invoke-Git branch -f $branch HEAD | Out-Null
            Invoke-Git reset -q --hard $before | Out-Null
            $why = if ($audit) { "crates/ reference harness answers or the Java oracle" } elseif ($build) { "cargo build failed" } elseif ($gateRc -ne 0) { "regression vs harness/results/best.json" } else { "GUI regression vs harness/results/viz_best.json, xml_best.json or lsp_best.json (or check_viz.py / check_xml.py / check_lsp.py failed)" }
            $body = @("# Last iteration was REJECTED and reverted by the driver",
                "Iteration $i ($stamp). Its commits are kept on branch ``$branch`` (inspect with ``git log $branch`` / ``git diff $before $branch``).",
                "Reason: $why", "", "Gate output (head):", '```') + ($gate | Select-Object -First 80) + @('```',
                "", "Read this, learn from it (see loop/NOTES.md), then ``git rm loop/LAST_REJECTED.md`` in your iteration's commit.")
            Set-Content -Path $Rejected -Value $body -Encoding utf8
            Invoke-Git add loop/LAST_REJECTED.md | Out-Null
            Invoke-Git commit -qm "loop: iteration $i rejected (saved on $branch)" | Out-Null
            Write-Log "iter ${i}: REJECTED ($why, gate rc=$gateRc, viz rc=$vizRc) -> reset to $($before.Substring(0,8)), saved $branch"
        } else {
            if (Invoke-Git status --porcelain) {
                Invoke-Git add -A | Out-Null
                Invoke-Git commit -qm "loop: baseline after iteration $i" | Out-Null
            }
            Write-Log "iter ${i}: gate OK :: $(Get-Score)"
        }
    }

    # performance loops: the agent writes GOAL REACHED as the first line of its PROGRESS entry when the goal is met
    # (loop/PROGRESS.md for PROMPT_PERF, loop/PROGRESS_GUI.md for PROMPT_VIZPERF); only lines added this iteration count
    $goal = $false
    foreach ($pf in @("loop/PROGRESS.md", "loop/PROGRESS_GUI.md")) {
        # a line the agent merely moved shows up as -/+ in the diff: only a net new GOAL REACHED line counts
        $lines = (Invoke-Git diff $before HEAD -- $pf) -split "`n"
        $net = @($lines -match "^\+GOAL REACHED").Count - @($lines -match "^-GOAL REACHED").Count
        if ($net -gt 0) { $goal = $true; Write-Log "GOAL REACHED reported in $pf -> stopping" }
    }
    if ($goal) { break }
    $touched = Invoke-Git diff --name-only $before HEAD -- crates
    if ($touched) { $noProgress = 0 } else { $noProgress++ }
    if ($noProgress -ge $MaxNoProgress) {
        Write-Log "no crates/ progress for $noProgress iterations -> stopping (inspect loop/logs, adjust TASKS.md, restart)"
        break
    }
}
Write-Log "driver end :: $(Get-Score)"
