# Builds teime.dll for 64-bit and 32-bit applications into dist/windows/<arch>/.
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
