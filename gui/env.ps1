<#
.SYNOPSIS
  Prepares the toolchain for building the Tauri app on x86_64-pc-windows-gnu without a C compiler.
  Dot-source it:   . gui/env.ps1

.DESCRIPTION
  1. rustup component `llvm-tools` (for llvm-ar, used as llvm-dlltool)
  2. gui/.tools/dlltool.exe = copy of llvm-ar.exe. LLVM picks its tool mode from the file name, so this
     is llvm-dlltool: rustc needs a dlltool for `raw-dylib` crates, and the GNU dlltool that rustup ships
     cannot run without an assembler.
  3. gui/.tools/windres.exe = gui/tools/windres-lite (std-only subset of GNU windres) for the Windows
     resource script that tauri-build always compiles.
  4. prepends gui/.tools to PATH for this session.
  The linker switch (rust-lld) lives in gui/src-tauri/.cargo/config.toml.
#>
$ErrorActionPreference = "Stop"
$GuiRoot = $PSScriptRoot
$Tools = Join-Path $GuiRoot ".tools"
$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:PATH = "$cargoBin;$env:PATH" }

$sysroot = (& rustc --print sysroot).Trim()
$host_ = ((& rustc -vV) | Where-Object { $_ -like "host:*" }) -replace "host:\s*", ""
if ($host_ -ne "x86_64-pc-windows-gnu") { Write-Warning "gui/env.ps1 is written for x86_64-pc-windows-gnu (host is $host_)" }
$rustlibBin = Join-Path $sysroot "lib\rustlib\$host_\bin"
$llvmAr = Join-Path $rustlibBin "llvm-ar.exe"
if (-not (Test-Path $llvmAr)) {
    Write-Host "[gui/env] installing rustup component llvm-tools"
    & rustup component add llvm-tools
    if (-not (Test-Path $llvmAr)) { throw "llvm-ar.exe not found in $rustlibBin after installing llvm-tools" }
}
New-Item -ItemType Directory -Force $Tools | Out-Null

$dlltool = Join-Path $Tools "dlltool.exe"
if (-not (Test-Path $dlltool) -or (Get-Item $dlltool).Length -ne (Get-Item $llvmAr).Length) {
    Copy-Item $llvmAr $dlltool -Force
}

$wrDir = Join-Path $GuiRoot "tools\windres-lite"
$wrExe = Join-Path $wrDir "target\release\windres.exe"
$wrNewest = Get-ChildItem (Join-Path $wrDir "src"), (Join-Path $wrDir "Cargo.toml") -Recurse -File |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not (Test-Path $wrExe) -or (Get-Item $wrExe).LastWriteTime -lt $wrNewest.LastWriteTime) {
    Write-Host "[gui/env] building windres-lite"
    & cargo build --release --quiet --manifest-path (Join-Path $wrDir "Cargo.toml")
    if ($LASTEXITCODE -ne 0) { throw "building windres-lite failed" }
}
Copy-Item $wrExe (Join-Path $Tools "windres.exe") -Force

if (-not (($env:PATH -split ";") -contains $Tools)) { $env:PATH = "$Tools;$env:PATH" }
Write-Host "[gui/env] ready: dlltool -> llvm-dlltool, windres -> windres-lite, linker -> rust-lld (src-tauri/.cargo/config.toml)"
