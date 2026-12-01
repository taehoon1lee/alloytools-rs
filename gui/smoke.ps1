<#
.SYNOPSIS
  Builds the Tauri app (front end + Rust) and launches it in smoke mode. The UI opens a model, analyzes it and
  executes its first command through the same code a click runs (UI -> IPC -> alloy-core/alloy-translate), then
  reports and exits. Pass = the report is complete and agrees with `alloy-rs exec` on the same model.

.EXAMPLE
  pwsh -File gui/smoke.ps1                       # debug build, default model
  pwsh -File gui/smoke.ps1 -Release              # release build (custom-protocol, windows subsystem)
  pwsh -File gui/smoke.ps1 -Model reference/models/puzzles/money.als
  pwsh -File gui/smoke.ps1 -NoModel              # only page load + IPC round trip
  pwsh -File gui/smoke.ps1 -SaveSvg out.svg      # also save the graph the app drew
#>
param(
    [switch]$Release,
    [switch]$NoModel,
    [string]$Model = "reference/models/software-abstractions-book/chapter2/addressBook2a.als",
    [string]$SaveSvg = "",
    [int]$TimeoutSec = 120
)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "env.ps1")
$repo = Split-Path $PSScriptRoot -Parent
$src = Join-Path $PSScriptRoot "src-tauri"

function Fail([string]$why) { Write-Host "SMOKE FAIL: $why"; exit 1 }

# 1. front end (gui/dist is embedded into the binary at compile time)
Push-Location $PSScriptRoot
try {
    $stamp = Join-Path $PSScriptRoot "node_modules\.package-lock.json"
    if (-not (Test-Path $stamp) -or (Get-Item "package-lock.json").LastWriteTime -gt (Get-Item $stamp).LastWriteTime) {
        & npm ci --no-audit --no-fund
        if ($LASTEXITCODE -ne 0) { Fail "npm ci failed" }
    }
    & npm run build
    if ($LASTEXITCODE -ne 0) { Fail "npm run build failed" }
} finally { Pop-Location }

# 2. Rust
Push-Location $src
try {
    $cargoArgs = @("build") + $(if ($Release) { @("--release", "--features", "custom-protocol") } else { @() })
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { Fail "cargo build failed" }
} finally { Pop-Location }

# 3. launch in smoke mode
$targetRoot = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $src "target" }
$exe = Join-Path $targetRoot ("{0}\alloy-gui.exe" -f $(if ($Release) { "release" } else { "debug" }))
$psi = New-Object System.Diagnostics.ProcessStartInfo $exe
$psi.UseShellExecute = $false
$psi.RedirectStandardOutput = $true
$psi.RedirectStandardError = $true
$psi.WorkingDirectory = Split-Path $exe
$psi.Environment["ALLOY_GUI_SMOKE"] = "1"
$modelPath = $null
if (-not $NoModel) {
    $modelPath = (Resolve-Path $(if ([IO.Path]::IsPathRooted($Model)) { $Model } else { Join-Path $repo $Model })).Path
    $psi.Environment["ALLOY_GUI_SMOKE_MODEL"] = $modelPath
}
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$p = [System.Diagnostics.Process]::Start($psi)
$out = $p.StandardOutput.ReadToEndAsync()
$err = $p.StandardError.ReadToEndAsync()
if (-not $p.WaitForExit($TimeoutSec * 1000)) {
    $p.Kill($true)
    Fail "no exit within $TimeoutSec s (the UI never reported, or the close guard kept the window open)"
}
$p.WaitForExit()
$lines = $out.Result -split "`r?`n"
if ($p.ExitCode -ne 0) {
    Write-Host ($err.Result -split "`r?`n" | Select-Object -Last 10 | Out-String)
    Fail "app exit code $($p.ExitCode)"
}
if ($NoModel) {
    $m = $lines | Where-Object { $_ -like "ALLOY_GUI_SMOKE ipc-ok*" } | Select-Object -First 1
    if (-not $m) { Fail "no IPC marker" }
    Write-Host ("SMOKE OK in {0:N1}s: {1}" -f $sw.Elapsed.TotalSeconds, $m)
    exit 0
}
$line = $lines | Where-Object { $_ -like "ALLOY_GUI_SMOKE result *" } | Select-Object -First 1
if (-not $line) { Fail "no smoke report on stdout" }
$r = $line.Substring("ALLOY_GUI_SMOKE result ".Length) | ConvertFrom-Json
foreach ($k in "exception", "analysis_error", "run_error") {
    if ($r.$k) { Fail "${k}: $($r.$k)" }
}
if (-not ($r.commands -ge 1) -or $null -eq $r.sat -or -not $r.rendered_verdict) { Fail "incomplete report: $line" }
# the graph view (alloy-viz pipeline + SVG): a SAT result must draw, with labels
$graph = "no instance"
if ($r.sat -and $r.run_id -gt 0) {
    if ($r.graph_error) { Fail "graph: $($r.graph_error)" }
    if (-not ($r.graph_texts -ge 1)) { Fail "graph drew no labels: $line" }
    $graph = "graph $($r.graph_texts) labels, $($r.graph_paths) paths"
    if ($SaveSvg) { Set-Content -Path $SaveSvg -Value $r.graph_svg -Encoding utf8 }
}

# 4. the GUI must agree with the CLI on the same model (wiring check; correctness is check.py's job)
$cli = Join-Path $repo "target\release\alloy-rs.exe"
$agree = "CLI not built (cargo build --release at the repo root) - comparison skipped"
if (Test-Path $cli) {
    $parse = (& $cli exec --json --file $modelPath --no-solve) | ConvertFrom-Json
    $run = (& $cli exec --json --file $modelPath --command 0) | ConvertFrom-Json
    $cliSat = $run.commands[0].status -eq "SAT"
    if ($parse.command_count -ne $r.commands) { Fail "command count: gui=$($r.commands) cli=$($parse.command_count)" }
    if ($run.commands[0].label -ne $r.label) { Fail "label: gui=$($r.label) cli=$($run.commands[0].label)" }
    if ($cliSat -ne [bool]$r.sat) { Fail "verdict: gui sat=$($r.sat) cli=$($run.commands[0].status)" }
    $agree = "agrees with alloy-rs exec ($($run.commands[0].status))"
}
# 5. the in-process language server (crates/alloy-lsp) answered documentSymbol (null = the model did not parse there,
#    or that request is not ported yet; its answers are judged by harness/check_lsp.py)
$lspInfo = if ($null -ne $r.lsp_symbols) { "lsp outline $($r.lsp_symbols) symbols" } else { "lsp outline: none" }
Write-Host ("SMOKE OK in {0:N1}s: {1} -> {2} [{3} instance lines; {4}; {5}]; {6}" -f $sw.Elapsed.TotalSeconds, $r.label,
    $r.rendered_verdict, $r.instance_text_lines, $graph, $lspInfo, $agree)
exit 0
