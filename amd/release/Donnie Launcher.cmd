@echo off
rem The launcher hides this window once it is running. If it stays open, it shows why the launcher could not start.
start "Donnie AMD" powershell -NoProfile -NoExit -ExecutionPolicy Bypass -File "%~dp0donnie.ps1"
