@echo off
rem Removes te.ime: Windows asks for administrator rights, then install.ps1 -Uninstall runs in
rem a new window that stays open to show the result. The installed copy is what the entry in
rem the installed apps of Windows runs.
setlocal
set "TEIME_SCRIPT=%~dp0install.ps1"
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$q = [char]34; Start-Process powershell.exe -Verb RunAs -ErrorAction Stop -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-NoExit', '-File', ($q + $env:TEIME_SCRIPT + $q), '-Uninstall')"
if errorlevel 1 pause
