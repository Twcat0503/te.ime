# Installs the DLLs built by build.ps1 under Program Files and registers them, or removes them.
# Usage (elevated PowerShell): frontends/windows/install.ps1 [-Uninstall]
# Program Files is readable by app containers, which Store apps, Start and search need.
# Keep this file ASCII: Windows PowerShell 5.1 reads BOM-less scripts in the system code page.
param([switch]$Uninstall)

$ErrorActionPreference = 'Stop'

$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = New-Object Security.Principal.WindowsPrincipal($identity)
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run this script from an elevated (administrator) PowerShell.'
}

$repo = Join-Path $PSScriptRoot '..\..'
$installDir = Join-Path $env:ProgramFiles 'te.ime'
$regsvr32 = [ordered]@{
    'x64' = Join-Path $env:SystemRoot 'System32\regsvr32.exe'
    'x86' = Join-Path $env:SystemRoot 'SysWOW64\regsvr32.exe'
}

function Invoke-Regsvr32([string]$exe, [string[]]$arguments) {
    $process = Start-Process -FilePath $exe -ArgumentList $arguments -Wait -PassThru -NoNewWindow
    if ($process.ExitCode -ne 0) {
        throw "regsvr32 $($arguments -join ' ') failed with exit code $($process.ExitCode)"
    }
}

foreach ($arch in $regsvr32.Keys) {
    $dll = Join-Path $installDir "$arch\teime.dll"
    if ($Uninstall) {
        if (Test-Path $dll) {
            Invoke-Regsvr32 $regsvr32[$arch] @('/s', '/u', "`"$dll`"")
            Write-Host "==> unregistered $dll"
        }
        continue
    }
    $built = Join-Path $repo "dist\windows\$arch\teime.dll"
    if (-not (Test-Path $built)) {
        throw "Missing $built; run frontends/windows/build.ps1 first."
    }
    New-Item -ItemType Directory -Force (Split-Path $dll) | Out-Null
    if (Test-Path $dll) {
        # Applications that loaded the old DLL keep it open; a loaded DLL can still be renamed.
        $stale = "$dll.$(Get-Date -Format 'yyyyMMddHHmmss').old"
        Move-Item $dll $stale
    }
    Copy-Item $built $dll
    Invoke-Regsvr32 $regsvr32[$arch] @('/s', "`"$dll`"")
    Write-Host "==> registered $dll"
}

Get-ChildItem $installDir -Recurse -Filter '*.old' -ErrorAction SilentlyContinue |
    ForEach-Object { Remove-Item $_.FullName -ErrorAction SilentlyContinue }

if ($Uninstall -and (Test-Path $installDir)) {
    Remove-Item -Recurse -Force $installDir -ErrorAction SilentlyContinue
    if (Test-Path $installDir) {
        Write-Host "Some files are still in use; sign out and delete $installDir."
    }
}
