# Installs the DLLs and te-settings.exe built by build.ps1 under Program Files, registers the
# DLLs, adds a Start menu shortcut to the settings window and an entry to the installed apps of
# Windows, or removes all of it. The user's settings file (%APPDATA%\te.ime\settings.ini) is
# left in place.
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
$installedApp = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\te.ime'
$regsvr32 = [ordered]@{
    'x64' = Join-Path $env:SystemRoot 'System32\regsvr32.exe'
    'x86' = Join-Path $env:SystemRoot 'SysWOW64\regsvr32.exe'
}

# Paths under both folders; the DLLs embed the data the licenses under data are for. This script
# and uninstall.cmd are what the entry in the installed apps runs: an update leaves no release
# zip behind that has them.
# An install that is cut off while they change places, which takes a moment, can leave some of
# them missing: install.cmd of the release zip then puts them back.
$files = @(
    'LICENSE', 'NOTICE', 'data\mcbopomofo\LICENSE.txt', 'data\scowl\Copyright', 'data\bigram\LICENSE.txt',
    'x64\teime.dll', 'x86\teime.dll', 'te-settings.exe', 'te-plugin.exe', 'install.ps1', 'uninstall.cmd'
)

# Both end at once when started with --version, which te-plugin.exe also prints.
$programs = @('te-settings.exe', 'te-plugin.exe')
$answers = @{}

# Another program, such as a virus scanner, may hold a file for a moment.
function Move-File([string]$from, [string]$to, [int]$attempts) {
    for ($attempt = 1; ; $attempt++) {
        try {
            Move-Item -LiteralPath $from -Destination $to
            return
        } catch {
            if ($attempt -ge $attempts) { throw }
            Start-Sleep -Milliseconds 200
        }
    }
}

# Only administrators can look into it, and the names in it cannot be guessed, so no program
# finds a file there and holds it when it has to go back.
function New-PreviousFolder([string]$folder) {
    $created = New-Item -ItemType Directory $folder
    $access = New-Object Security.AccessControl.DirectorySecurity
    $access.SetSecurityDescriptorSddlForm('D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;RC;;;OW)', 'Access')
    # Windows PowerShell started by PowerShell 7 by way of another program, such as cmd.exe,
    # finds the wrong module for Set-Acl; PowerShell 7 has no such method.
    if ($PSVersionTable.PSEdition -eq 'Core') {
        Set-Acl -LiteralPath $folder -AclObject $access
    } else {
        $created.SetAccessControl($access)
    }
}

function Get-PreviousName([string]$folder, [string]$file) {
    return Join-Path $folder "$($file -replace '\\', '-').$([guid]::NewGuid().ToString('N')).old"
}

function Invoke-Regsvr32([string]$exe, [string[]]$arguments) {
    $process = Start-Process -FilePath $exe -ArgumentList $arguments -Wait -PassThru -NoNewWindow
    if ($process.ExitCode -ne 0) {
        throw "regsvr32 $($arguments -join ' ') failed with exit code $($process.ExitCode)"
    }
}

# Windows may refuse to run a file it does not know: Smart App Control blocks unsigned ones.
# regsvr32 finds that out for the DLLs. Returns what the program prints.
function Test-Program([string]$program) {
    $start = New-Object Diagnostics.ProcessStartInfo $program, '--version'
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    try {
        $process = [Diagnostics.Process]::Start($start)
    } catch {
        throw "Windows does not run ${program}: $($_.Exception.GetBaseException().Message)"
    }
    $said = $process.StandardOutput.ReadToEnd()
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) {
        throw "$program ended with exit code $($process.ExitCode)"
    }
    return $said.Trim()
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
    # te-settings.exe adds one for each account that chose to look for updates.
    Get-ScheduledTask -TaskPath '\te.ime\' -TaskName 'update-*' -ErrorAction SilentlyContinue |
        ForEach-Object {
            $_ | Unregister-ScheduledTask -Confirm:$false -ErrorAction SilentlyContinue
            Write-Host "==> removed the task $($_.TaskName)"
        }
}

# Installs all files or leaves all as they were. The new ones are copied beside the installed
# ones; then every installed one is moved away, and only if that worked for all of them do the
# new ones take their places. Applications that loaded an old DLL, or a settings window still
# open, keep the old file open; it can still be moved, and is removed below once free.
function Install-Files {
    foreach ($file in $files) {
        if (-not (Test-Path (Join-Path $source $file))) {
            throw "Missing $(Join-Path $source $file); $missingHint."
        }
    }
    $previous = Join-Path $installDir "previous-$([guid]::NewGuid().ToString('N'))"
    $moved = [ordered]@{}
    $placed = @()
    $registered = @()
    try {
        foreach ($file in $files) {
            $target = Join-Path $installDir $file
            New-Item -ItemType Directory -Force (Split-Path $target) | Out-Null
            Copy-Item (Join-Path $source $file) "$target.new" -Force
            # Files extracted from a downloaded zip carry the mark of the web; installed copies
            # should not.
            Unblock-File "$target.new"
        }
        New-PreviousFolder $previous
        foreach ($file in $files) {
            $target = Join-Path $installDir $file
            if (Test-Path $target) {
                $kept = Get-PreviousName $previous $file
                Move-File $target $kept 5
                $moved[$file] = $kept
            }
        }
        foreach ($file in $files) {
            $target = Join-Path $installDir $file
            Move-File "$target.new" $target 5
            $placed += $file
        }
        foreach ($program in $programs) {
            $answers[$program] = Test-Program (Join-Path $installDir $program)
        }
        foreach ($arch in $regsvr32.Keys) {
            $dll = Join-Path $installDir "$arch\teime.dll"
            # Before it is done: a registration that fails may have changed something.
            $registered += $arch
            Invoke-Regsvr32 $regsvr32[$arch] @('/s', "`"$dll`"")
            Write-Host "==> registered $dll"
        }
    } catch {
        $reason = $_
        $lost = @(Restore-Files $previous $moved $placed $registered)
        if ($lost.Count -gt 0) {
            throw "$($reason.Exception.Message) Could not put back the previous $($lost -join ', '); install te.ime again."
        }
        throw $reason
    }
}

# Returns what could not be put back as it was.
function Restore-Files([string]$previous, $moved, [string[]]$placed, [string[]]$registered) {
    $lost = @()
    foreach ($file in $placed) {
        $target = Join-Path $installDir $file
        $arch = Split-Path $file
        try {
            if ($registered -contains $arch -and -not $moved.Contains($file)) {
                Invoke-Regsvr32 $regsvr32[$arch] @('/s', '/u', "`"$target`"")
            }
        } catch {
            Write-Host "Could not unregister ${target}: $($_.Exception.Message)"
        }
        # Moved and not deleted: an application may have loaded it already. Security software
        # may also have taken it away.
        try {
            if (Test-Path $target) { Move-File $target (Get-PreviousName $previous $file) 25 }
        } catch {
            Write-Host "Could not remove ${target}: $($_.Exception.Message)"
        }
    }
    foreach ($file in $moved.Keys) {
        try {
            Move-File $moved[$file] (Join-Path $installDir $file) 25
        } catch {
            $lost += $file
        }
    }
    foreach ($arch in $registered) {
        $file = "$arch\teime.dll"
        if (-not $moved.Contains($file) -or $lost -contains $file) { continue }
        try {
            Invoke-Regsvr32 $regsvr32[$arch] @('/s', "`"$(Join-Path $installDir $file)`"")
        } catch {
            $lost += "registration of $file"
        }
    }
    foreach ($file in $files) {
        Remove-Item "$(Join-Path $installDir $file).new" -Force -ErrorAction SilentlyContinue
    }
    # It holds the only copy of what could not be put back.
    if ($lost.Count -eq 0) {
        Remove-Item $previous -Recurse -Force -ErrorAction SilentlyContinue
    }
    return $lost
}

# What Windows shows in Settings > Apps > Installed apps, and runs from there.
function Write-InstalledApp {
    $size = ($files | ForEach-Object { (Get-Item -LiteralPath (Join-Path $installDir $_)).Length } |
        Measure-Object -Sum).Sum
    $version = $answers['te-plugin.exe'] -replace '^te-plugin '
    $command = Join-Path ([Environment]::SystemDirectory) 'cmd.exe'
    New-Item -Path $installedApp -Force | Out-Null
    foreach ($value in @(
            @('DisplayName', 'te.ime', 'String'),
            @('DisplayVersion', $version, 'String'),
            @('DisplayIcon', (Join-Path $installDir 'te-settings.exe'), 'String'),
            @('Publisher', 'te.ime', 'String'),
            @('URLInfoAbout', 'https://github.com/Twcat0503/te.ime', 'String'),
            @('InstallLocation', $installDir, 'String'),
            @('InstallDate', (Get-Date -Format 'yyyyMMdd'), 'String'),
            @('EstimatedSize', [int]($size / 1KB), 'DWord'),
            @('NoModify', 1, 'DWord'),
            @('NoRepair', 1, 'DWord'),
            @('UninstallString', "`"$command`" /d /c `"$installDir\uninstall.cmd`"", 'String'))) {
        New-ItemProperty -Path $installedApp -Name $value[0] -Value $value[1] -PropertyType $value[2] -Force | Out-Null
    }
}

if ($Uninstall) {
    foreach ($arch in $regsvr32.Keys) {
        $dll = Join-Path $installDir "$arch\teime.dll"
        if (Test-Path $dll) {
            Invoke-Regsvr32 $regsvr32[$arch] @('/s', '/u', "`"$dll`"")
            Write-Host "==> unregistered $dll"
        }
    }
} else {
    Install-Files
    Write-Host "==> installed te.ime, te-settings.exe, te-plugin.exe and the licenses to $installDir"
    # te.ime works without the entry.
    try {
        Write-InstalledApp
        Write-Host '==> added te.ime to the installed apps'
    } catch {
        Write-Host "Could not add te.ime to the installed apps: $($_.Exception.Message)"
    }
}

# The DLLs open the settings window from the folder above theirs, from the taskbar's mode menu.
$settingsExe = Join-Path $installDir 'te-settings.exe'
if ($Uninstall -and (Test-Path $installedApp)) {
    Remove-Item $installedApp -Recurse -Force
    Write-Host '==> removed te.ime from the installed apps'
}
if ($Uninstall -and (Test-Path $shortcut)) {
    Remove-Item $shortcut -Force
    Write-Host "==> removed the Start menu shortcut"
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

# Versions before the previous-* folders left their .old files beside the installed ones.
Get-ChildItem $installDir -Recurse -Filter '*.old' -ErrorAction SilentlyContinue |
    ForEach-Object { Remove-Item $_.FullName -ErrorAction SilentlyContinue }
Get-ChildItem $installDir -Directory -Filter 'previous-*' -ErrorAction SilentlyContinue |
    ForEach-Object { Remove-Item $_.FullName -Recurse -Force -ErrorAction SilentlyContinue }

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
