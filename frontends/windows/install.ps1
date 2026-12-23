# Installs the DLLs and te-settings.exe built by build.ps1 under Program Files, registers the
# DLLs and adds a Start menu shortcut to the settings window, or removes all of it. The user's
# settings file (%APPDATA%\te.ime\settings.ini) is left in place.
# Usage (elevated PowerShell): frontends/windows/install.ps1 [-Uninstall | -Update]
# The release zip (package.ps1) carries this script beside the DLLs; install.cmd elevates it.
# -Update is how an installed te-settings.exe runs the script of a newer package, so it has to
# stay: it replaces the files and leaves the keyboard list and the Start menu as they are. The
# administrator may be another account than the user, and either may have changed them. It runs
# without the user's environment and without PATHEXT: name programs by their full path.
# Program Files is readable by app containers, which Store apps, Start and search need.
# Keep this file ASCII: Windows PowerShell 5.1 reads BOM-less scripts in the system code page.
param([switch]$Uninstall, [switch]$Update)

$ErrorActionPreference = 'Stop'

if ($Uninstall -and $Update) {
    throw 'Use either -Uninstall or -Update.'
}

$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = New-Object Security.Principal.WindowsPrincipal($identity)
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run this script from an elevated (administrator) PowerShell.'
}

# The files to install: beside this script in the release zip, or what build.ps1 put in dist/
# when run from the repository.
if (Test-Path (Join-Path $PSScriptRoot 'x64\teime.dll')) {
    $source = $PSScriptRoot
    $missingHint = 'the release zip is incomplete; extract it again'
} else {
    $source = Join-Path $PSScriptRoot '..\..\dist\windows'
    $missingHint = 'run frontends/windows/build.ps1 first'
}
$installDir = Join-Path $env:ProgramFiles 'te.ime'
# "te.ime <settings>" in Traditional Chinese, spelled with character codes to keep this file ASCII.
$shortcut = Join-Path $env:ProgramData ("Microsoft\Windows\Start Menu\Programs\te.ime " +
    [char]0x8A2D + [char]0x5B9A + '.lnk')
$regsvr32 = [ordered]@{
    'x64' = Join-Path $env:SystemRoot 'System32\regsvr32.exe'
    'x86' = Join-Path $env:SystemRoot 'SysWOW64\regsvr32.exe'
}

# Copied beside the installed file first, so a failed copy leaves the old one in place.
# Applications that loaded an old DLL, or a settings window still open, keep the old file
# open; an open file can still be renamed, and the .old files are removed below once free.
# Returns the new name of the file that was there, if there was one.
function Install-File([string]$built, [string]$target) {
    if (-not (Test-Path $built)) {
        throw "Missing $built; $missingHint."
    }
    New-Item -ItemType Directory -Force (Split-Path $target) | Out-Null
    $incoming = "$target.new"
    Copy-Item $built $incoming -Force
    # Files extracted from a downloaded zip carry the mark of the web; installed copies should not.
    Unblock-File $incoming
    if (Test-Path $target) {
        $stale = "$target.$(Get-Date -Format 'yyyyMMddHHmmss').old"
        Move-Item $target $stale
        try {
            Move-Item $incoming $target
        } catch {
            Move-Item $stale $target
            throw
        }
        return $stale
    } else {
        Move-Item $incoming $target
    }
}

function Invoke-Regsvr32([string]$exe, [string[]]$arguments) {
    $process = Start-Process -FilePath $exe -ArgumentList $arguments -Wait -PassThru -NoNewWindow
    if ($process.ExitCode -ne 0) {
        throw "regsvr32 $($arguments -join ' ') failed with exit code $($process.ExitCode)"
    }
}

# A replaced DLL stays loaded, under its new .old name, in every application that had it
# open, and a loaded DLL cannot be deleted: the .old files left after cleanup are the ones
# still in use. Process.Modules would not do here: it keeps the original path and, from a
# 64-bit host, hides the modules of 32-bit processes. So each process's module list is read
# with EnumProcessModulesEx and the file name every module is mapped from is compared with
# the leftovers. Best effort: protected processes refuse access and are skipped.
function Write-StaleProcessReport([string]$dir) {
    $leftover = @(Get-ChildItem $dir -Recurse -Filter '*.old' -ErrorAction SilentlyContinue |
        ForEach-Object { $_.Name })
    if ($leftover.Count -eq 0) { return }
    if (-not ('TeIme.Modules' -as [type])) {
        Add-Type -Namespace TeIme -Name Modules -MemberDefinition @'
[DllImport("kernel32.dll")]
private static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
[DllImport("kernel32.dll")]
private static extern bool CloseHandle(IntPtr handle);
[DllImport("psapi.dll")]
private static extern bool EnumProcessModulesEx(IntPtr process, IntPtr[] modules, uint size, out uint needed, uint filter);
[DllImport("psapi.dll", CharSet = CharSet.Unicode)]
private static extern uint GetMappedFileNameW(IntPtr process, IntPtr address, System.Text.StringBuilder name, uint size);

public static bool MapsAny(int pid, string[] fileNames) {
    // PROCESS_QUERY_INFORMATION | PROCESS_VM_READ
    IntPtr process = OpenProcess(0x0410, false, pid);
    if (process == IntPtr.Zero) return false;
    try {
        IntPtr[] modules = new IntPtr[4096];
        uint needed;
        // LIST_MODULES_ALL: 32-bit and 64-bit modules.
        if (!EnumProcessModulesEx(process, modules, (uint)(modules.Length * IntPtr.Size), out needed, 3)) return false;
        int count = (int)Math.Min(needed / (uint)IntPtr.Size, (uint)modules.Length);
        System.Text.StringBuilder name = new System.Text.StringBuilder(1024);
        for (int i = 0; i < count; i++) {
            name.Length = 0;
            if (GetMappedFileNameW(process, modules[i], name, (uint)name.Capacity) == 0) continue;
            string path = name.ToString();
            string leaf = path.Substring(path.LastIndexOf('\\') + 1);
            foreach (string candidate in fileNames) {
                if (string.Equals(leaf, candidate, StringComparison.OrdinalIgnoreCase)) return true;
            }
        }
        return false;
    } finally {
        CloseHandle(process);
    }
}
'@
    }
    $holders = @{}
    foreach ($process in Get-Process) {
        try {
            if ([TeIme.Modules]::MapsAny($process.Id, [string[]]$leftover)) {
                $holders[$process.ProcessName] += @($process.Id)
            }
        } catch {
            # A process that exits while it is inspected is no longer a problem.
        }
    }
    if ($holders.Count -eq 0) {
        Write-Host "Old te.ime DLL files are still in use under $dir; sign out and back in, then run this script again to remove them."
        return
    }
    Write-Host '==> applications still using the previous te.ime DLL (restart them or sign out to load the new one):'
    foreach ($name in ($holders.Keys | Sort-Object)) {
        Write-Host "    $name (PID $($holders[$name] -join ', '))"
    }
}

# Registration only makes te.ime available; InstallLayoutOrTip adds it to (or removes it
# from) the keyboard list of the user running this script, as Settings would. Must match
# LANGID_ZH_TW, CLSID_TEXT_SERVICE and GUID_PROFILE in src/guids.rs.
$tip = '0404:{972603EF-AB30-49CD-A4C8-989217204B0D}{D908FED2-36AA-4663-A498-150E3F99C3F4}'
$ILOT_UNINSTALL = 0x1
if (-not $Update) {
    Add-Type -Namespace TeIme -Name Input -MemberDefinition @'
[DllImport("input.dll", CharSet = CharSet.Unicode)]
public static extern bool InstallLayoutOrTip(string psz, uint dwFlags);
'@
}

if ($Uninstall) {
    if ([TeIme.Input]::InstallLayoutOrTip($tip, $ILOT_UNINSTALL)) {
        Write-Host "==> removed te.ime from the keyboard list"
    }
}

# The license files build.ps1 puts beside the DLLs; the DLLs embed McBopomofo and SCOWLv2 data.
if (-not $Uninstall) {
    foreach ($file in @('LICENSE', 'NOTICE', 'data/mcbopomofo/LICENSE.txt', 'data/scowl/Copyright', 'data/bigram/LICENSE.txt')) {
        $license = Join-Path $source $file
        if (-not (Test-Path $license)) {
            throw "Missing $license; $missingHint."
        }
        $target = Join-Path $installDir $file
        New-Item -ItemType Directory -Force (Split-Path $target) | Out-Null
        Copy-Item $license $target -Force
        Unblock-File $target
    }
    Write-Host "==> copied LICENSE, NOTICE and the McBopomofo, SCOWLv2 and bigram licenses to $installDir"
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
    $previous = Install-File (Join-Path $source "$arch\teime.dll") $dll
    try {
        Invoke-Regsvr32 $regsvr32[$arch] @('/s', "`"$dll`"")
    } catch {
        # Security software may block the new DLL or take it away: the one that worked goes back.
        if ($previous) {
            if (Test-Path $dll) { Move-Item $dll "$previous.old" }
            Move-Item $previous $dll
        }
        throw
    }
    Write-Host "==> registered $dll"
}

# The DLLs open the settings window from the folder above theirs, from the taskbar's mode menu.
$settingsExe = Join-Path $installDir 'te-settings.exe'
$pluginCliExe = Join-Path $installDir 'te-plugin.exe'
if ($Uninstall) {
    if (Test-Path $shortcut) {
        Remove-Item $shortcut -Force
        Write-Host "==> removed the Start menu shortcut"
    }
} else {
    Install-File (Join-Path $source 'te-settings.exe') $settingsExe | Out-Null
    # The last file to be replaced: te-plugin.exe takes only versions newer than its own, so
    # after an update that stopped halfway it still finds this version and it can be installed
    # again.
    Install-File (Join-Path $source 'te-plugin.exe') $pluginCliExe | Out-Null
    Write-Host "==> installed $settingsExe and te-plugin.exe"
}
if (-not $Uninstall -and -not $Update) {
    # WScript.Shell saves a shortcut under its name in the system code page, which cannot
    # spell the Chinese name on, for example, an English system. So the shortcut is saved
    # under an ASCII name in the same folder, which also gives it that folder's permissions,
    # and then renamed.
    $incomingLink = Join-Path (Split-Path $shortcut) 'te.ime-settings.new.lnk'
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut($incomingLink)
    $link.TargetPath = $settingsExe
    $link.WorkingDirectory = $installDir
    $link.Description = 'te.ime settings'
    try {
        $link.Save()
        Move-Item $incomingLink $shortcut -Force
    } catch {
        Remove-Item $incomingLink -Force -ErrorAction SilentlyContinue
        throw
    }
    Write-Host "==> added the Start menu shortcut"
}

if (-not $Uninstall -and -not $Update) {
    if ([TeIme.Input]::InstallLayoutOrTip($tip, 0)) {
        Write-Host "==> added te.ime to the keyboard list (switch with Win+Space)"
    } else {
        Write-Host "Could not add te.ime to the keyboard list; add it in Settings > Time & language."
    }
}

Get-ChildItem $installDir -Recurse -Filter '*.old' -ErrorAction SilentlyContinue |
    ForEach-Object { Remove-Item $_.FullName -ErrorAction SilentlyContinue }

if (-not $Uninstall -and -not $Update) {
    try {
        Write-StaleProcessReport $installDir
    } catch {
        Write-Host "Could not list applications that still use the previous te.ime DLL: $($_.Exception.Message)"
    }
}

if ($Uninstall -and (Test-Path $installDir)) {
    Remove-Item -Recurse -Force $installDir -ErrorAction SilentlyContinue
    if (Test-Path $installDir) {
        Write-Host "Some files are still in use; sign out and delete $installDir."
    }
}
