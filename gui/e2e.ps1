<#
.SYNOPSIS
  End-to-end test of the real app through WebDriver: builds the app (like smoke.ps1), starts tauri-driver with an
  msedgedriver that matches the installed WebView2 runtime, and runs gui/tests-e2e/run.mjs (open a model from the
  command line, outline from the language server, run + graph, check, hover, F12, a syntax error and its fix), then
  the "stop" suite (tests-e2e/fixtures/hotel-slow.als: a ~20 s check stopped with the Stop button) and the
  "temporal" suite (tests-e2e/fixtures/temporal-next.als: New Config / New Trace / New Init / New Fork).

.EXAMPLE
  pwsh -File gui/e2e.ps1               # debug build
  pwsh -File gui/e2e.ps1 -Release      # release build (custom-protocol, windows subsystem)

.NOTES
  One-time setup (pure Rust, but link it with rust-lld like the app: a GNU-ld build segfaults at start):
    . gui/env.ps1
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "rust-lld"
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS = "-C linker-flavor=ld.lld"
    cargo install tauri-driver --locked
  msedgedriver is downloaded on first use into gui/.tools/edgedriver/<version>/ from https://msedgedriver.microsoft.com.
#>
param(
    [switch]$Release,
    [string]$Model = "reference/models/puzzles/farmer-chicken-fox/farmer.als",
    [int]$Port = 4444
)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "env.ps1")
$repo = Split-Path $PSScriptRoot -Parent
$src = Join-Path $PSScriptRoot "src-tauri"
function Fail([string]$why) { Write-Host "E2E FAIL: $why"; exit 1 }

# 1. drivers
$tauriDriver = (Get-Command tauri-driver -ErrorAction SilentlyContinue).Source
if (-not $tauriDriver) { Fail "tauri-driver not found: run '. gui/env.ps1; cargo install tauri-driver --locked'" }
$wv = (Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -ErrorAction SilentlyContinue).pv
if (-not $wv) { $wv = (Get-ItemProperty 'HKCU:\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -ErrorAction SilentlyContinue).pv }
if (-not $wv) { Fail "WebView2 runtime version not found in the registry" }
$edgeDir = Join-Path $PSScriptRoot ".tools\edgedriver\$wv"
$edgeDriver = Join-Path $edgeDir "msedgedriver.exe"
if (-not (Test-Path $edgeDriver)) {
    New-Item -ItemType Directory -Force $edgeDir | Out-Null
    $zip = Join-Path $edgeDir "edgedriver_win64.zip"
    Write-Host "[e2e] downloading msedgedriver $wv"
    Invoke-WebRequest -Uri "https://msedgedriver.microsoft.com/$wv/edgedriver_win64.zip" -OutFile $zip
    Expand-Archive -Path $zip -DestinationPath $edgeDir -Force
    if (-not (Test-Path $edgeDriver)) { Fail "msedgedriver.exe missing after download" }
}

# 2. build (front end embedded at compile time, then the Rust app)
Push-Location $PSScriptRoot
try {
    $stamp = Join-Path $PSScriptRoot "node_modules\.package-lock.json"
    if (-not (Test-Path $stamp) -or (Get-Item "package-lock.json").LastWriteTime -gt (Get-Item $stamp).LastWriteTime) {
        & npm ci --no-audit --no-fund
        if ($LASTEXITCODE -ne 0) { Fail "npm ci failed" }
    }
    & npm run build | Out-Null
    if ($LASTEXITCODE -ne 0) { Fail "npm run build failed" }
} finally { Pop-Location }
Push-Location $src
try {
    $cargoArgs = @("build") + $(if ($Release) { @("--release", "--features", "custom-protocol") } else { @() })
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { Fail "cargo build failed" }
} finally { Pop-Location }
$targetRoot = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $src "target" }
$exe = Join-Path $targetRoot ("{0}\alloy-gui.exe" -f $(if ($Release) { "release" } else { "debug" }))
$modelPath = (Resolve-Path $(if ([IO.Path]::IsPathRooted($Model)) { $Model } else { Join-Path $repo $Model })).Path

# 3. tauri-driver (it starts msedgedriver itself) + the scenarios
# Each suite gets its own tauri-driver: the model reaches the app through ALLOY_GUI_OPEN, inherited by
# tauri-driver -> msedgedriver -> the app (startup_file).
function Invoke-Suite([string]$suite, [string]$model) {
    $env:ALLOY_GUI_OPEN = $model
    $driver = Start-Process -FilePath $tauriDriver -ArgumentList @("--port", "$Port", "--native-driver", $edgeDriver) -PassThru -WindowStyle Hidden
    try {
        $deadline = (Get-Date).AddSeconds(20)
        while ((Get-Date) -lt $deadline) {
            try { Invoke-WebRequest -Uri "http://127.0.0.1:$Port/status" -UseBasicParsing -TimeoutSec 2 | Out-Null; break } catch { Start-Sleep -Milliseconds 300 }
        }
        $env:TAURI_DRIVER_URL = "http://127.0.0.1:$Port"
        Write-Host "[e2e] suite $suite ($(Split-Path $model -Leaf))"
        # print (not return) node's output: a PowerShell function returns everything it does not consume
        & node (Join-Path $PSScriptRoot "tests-e2e\run.mjs") $exe $model $suite | ForEach-Object { Write-Host $_ }
        $code = $LASTEXITCODE
        return $code
    } finally {
        Stop-Process -Id $driver.Id -Force -ErrorAction SilentlyContinue
        Get-Process msedgedriver, alloy-gui -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$targetRoot*" -or $_.Path -like "$edgeDir*" } |
            Stop-Process -Force -ErrorAction SilentlyContinue
    }
}
$rc1 = Invoke-Suite "main" $modelPath
$rc2 = Invoke-Suite "stop" (Join-Path $PSScriptRoot "tests-e2e\fixtures\hotel-slow.als")
$rc3 = Invoke-Suite "temporal" (Join-Path $PSScriptRoot "tests-e2e\fixtures\temporal-next.als")
exit $(if ($rc1 -eq 0 -and $rc2 -eq 0 -and $rc3 -eq 0) { 0 } else { 1 })
