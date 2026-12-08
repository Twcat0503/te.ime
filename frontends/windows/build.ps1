# Builds teime.dll for 64-bit and 32-bit applications into dist/windows/<arch>/, with the
# license files the DLLs must be distributed with.
# Usage: frontends/windows/build.ps1 [-DebugBuild]
# Works in Windows PowerShell 5.1 and PowerShell 7. Keep this file ASCII: 5.1 reads
# BOM-less scripts in the system code page.
param([switch]$DebugBuild)

$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..\..')

if ($DebugBuild) {
    $cargoProfile = 'dev'
    $outDir = 'debug'
} else {
    $cargoProfile = 'release-windows'
    $outDir = 'release-windows'
}
$targets = [ordered]@{ 'x64' = 'x86_64-pc-windows-msvc'; 'x86' = 'i686-pc-windows-msvc' }

$installed = @(rustup target list --installed)
foreach ($arch in $targets.Keys) {
    $target = $targets[$arch]
    if ($installed -notcontains $target) {
        rustup target add $target
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    cargo build -p te-windows --profile $cargoProfile --target $target
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $dest = "dist/windows/$arch"
    New-Item -ItemType Directory -Force $dest | Out-Null
    Copy-Item "target/$target/$outDir/teime.dll" $dest -Force
    Write-Host "==> $dest/teime.dll"
}

# The DLLs embed a dictionary derived from McBopomofo data (MIT) and a word list from SCOWLv2,
# so their notices and licenses go with them (ADR-0013, ADR-0019), at the paths NOTICE refers
# to. install.ps1 reads the same list.
foreach ($file in @('LICENSE', 'NOTICE', 'data/mcbopomofo/LICENSE.txt', 'data/scowl/Copyright')) {
    $dest = "dist/windows/$file"
    New-Item -ItemType Directory -Force (Split-Path $dest) | Out-Null
    Copy-Item $file $dest -Force
    Write-Host "==> $dest"
}
