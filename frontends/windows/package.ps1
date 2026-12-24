# Packs what build.ps1 put in dist/windows/ into dist/te.ime-<version>-windows.zip: both DLLs,
# te-settings.exe, the license files, install.ps1, install.cmd / uninstall.cmd and a README
# (docs/adr/0016-beta-release-packaging.md).
# Usage: frontends/windows/package.ps1 (after build.ps1)
# Works in Windows PowerShell 5.1 and PowerShell 7. Keep this file ASCII: 5.1 reads
# BOM-less scripts in the system code page.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
Set-Location $root

$metadata = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$version = ($metadata.packages | Where-Object { $_.name -eq 'te-core' }).version
$name = "te.ime-$version-windows"
$stage = Join-Path $root "dist\package\$name"
$zip = Join-Path $root "dist\$name.zip"

if (Test-Path (Join-Path $root 'dist\package')) {
    Remove-Item -Recurse -Force (Join-Path $root 'dist\package')
}
foreach ($file in @('x64\teime.dll', 'x86\teime.dll', 'te-settings.exe', 'te-plugin.exe', 'LICENSE', 'NOTICE',
        'data\mcbopomofo\LICENSE.txt', 'data\scowl\Copyright', 'data\bigram\LICENSE.txt')) {
    $from = Join-Path $root "dist\windows\$file"
    if (-not (Test-Path $from)) {
        throw "Missing $from; run frontends/windows/build.ps1 first."
    }
    # A computer without the Visual C++ runtime could not load such a file. CI has the runtime,
    # so installing there would not show it.
    if ($file -match '\.(dll|exe)$' -and
        [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($from)) -match '(?i)vcruntime\d+|api-ms-win-crt-') {
        throw "$from needs $($Matches[0]); .cargo/config.toml should link the C runtime into it."
    }
    $to = Join-Path $stage $file
    New-Item -ItemType Directory -Force (Split-Path $to) | Out-Null
    Copy-Item $from $to
}
Copy-Item (Join-Path $root 'frontends\windows\install.ps1') $stage
Copy-Item (Join-Path $root 'frontends\windows\package\install.cmd') $stage
Copy-Item (Join-Path $root 'frontends\windows\package\uninstall.cmd') $stage

# Notepad on every supported Windows reads a UTF-8 file with a BOM and CRLF line ends.
$readme = [IO.File]::ReadAllText((Join-Path $root 'frontends\windows\package\README.txt'))
$readme = $readme.Replace('@VERSION@', $version).Replace("`r`n", "`n").Replace("`n", "`r`n")
[IO.File]::WriteAllText((Join-Path $stage 'README.txt'), $readme, (New-Object Text.UTF8Encoding $true))

# Entries are added one by one because Windows PowerShell 5.1's ZipFile.CreateFromDirectory
# writes '\' into entry names, which the zip format does not allow.
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
if (Test-Path $zip) { Remove-Item $zip }
$archive = [IO.Compression.ZipFile]::Open($zip, [IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($file in Get-ChildItem $stage -Recurse -File | Sort-Object FullName) {
        $entry = "$name/" + $file.FullName.Substring($stage.Length + 1).Replace('\', '/')
        [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, $entry) | Out-Null
        Write-Host "    $entry ($($file.Length) bytes)"
    }
} finally {
    $archive.Dispose()
}
Write-Host "==> $zip"
