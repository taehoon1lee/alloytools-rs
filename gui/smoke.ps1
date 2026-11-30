<#
.SYNOPSIS
  Builds the Tauri app and launches it in smoke mode: the page loads in WebView2, calls the Rust `ready`
  command over IPC, and the app exits. Pass = exit code 0 and the IPC marker on stdout.

.EXAMPLE
  pwsh -File gui/smoke.ps1            # debug build
  pwsh -File gui/smoke.ps1 -Release   # release build (windows subsystem)
#>
param([switch]$Release, [int]$TimeoutSec = 90)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "env.ps1")
$src = Join-Path $PSScriptRoot "src-tauri"

Push-Location $src
try {
    $cargoArgs = @("build") + $(if ($Release) { @("--release") } else { @() })
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { Write-Host "SMOKE FAIL: cargo build failed"; exit 1 }
} finally { Pop-Location }

$exe = Join-Path $src ("target\{0}\alloy-gui.exe" -f $(if ($Release) { "release" } else { "debug" }))
$psi = New-Object System.Diagnostics.ProcessStartInfo $exe
$psi.UseShellExecute = $false
$psi.RedirectStandardOutput = $true
$psi.RedirectStandardError = $true
$psi.WorkingDirectory = Split-Path $exe
$psi.Environment["ALLOY_GUI_SMOKE"] = "1"
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$p = [System.Diagnostics.Process]::Start($psi)
$out = $p.StandardOutput.ReadToEndAsync()
$err = $p.StandardError.ReadToEndAsync()
if (-not $p.WaitForExit($TimeoutSec * 1000)) {
    $p.Kill($true)
    Write-Host "SMOKE FAIL: no exit within $TimeoutSec s (window up but IPC never reached the backend?)"
    exit 1
}
$p.WaitForExit()
$marker = ($out.Result -split "`r?`n") | Where-Object { $_ -like "ALLOY_GUI_SMOKE ipc-ok*" } | Select-Object -First 1
if ($p.ExitCode -eq 0 -and $marker) {
    Write-Host ("SMOKE OK in {0:N1}s: {1}" -f $sw.Elapsed.TotalSeconds, $marker)
    exit 0
}
Write-Host "SMOKE FAIL: exit=$($p.ExitCode) marker=$([bool]$marker)"
Write-Host ($err.Result -split "`r?`n" | Select-Object -Last 10 | Out-String)
exit 1
