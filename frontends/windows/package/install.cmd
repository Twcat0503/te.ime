@echo off
rem Installs te.ime from this folder: Windows asks for administrator rights, then install.ps1
rem runs in a new window that stays open to show the result.
setlocal
set "TEIME_SCRIPT=%~dp0install.ps1"
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$q = [char]34; Start-Process powershell.exe -Verb RunAs -ErrorAction Stop -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-NoExit', '-File', ($q + $env:TEIME_SCRIPT + $q))"
if errorlevel 1 pause
