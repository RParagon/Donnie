@echo off
setlocal EnableExtensions DisableDelayedExpansion
if not "%~1"=="" if /i not "%~1"=="pareto-residency" (
  echo Usage: Play-donnie.cmd pareto-residency 1>&2
  exit /b 2
)
if not defined DONNIE_GAME_DIR set "DONNIE_GAME_DIR=%~dp0..\game"
if not exist "%DONNIE_GAME_DIR%\game_scarlett_master.exe" (
  echo Set DONNIE_GAME_DIR to your own dump folder containing game_scarlett_master.exe. 1>&2
  exit /b 2
)
set "runner=%~dp0donnie-3d-rtx-pareto-residency.exe"
if not exist "%runner%" set "runner=%~dp0target\release\donnie.exe"
if not exist "%runner%" (
  echo Extract the Windows release or run cargo build --release --locked -p donnie. 1>&2
  exit /b 2
)
if not defined DONNIE_AMBIENT_AIR set "DONNIE_AMBIENT_AIR=1.5"
if not defined DONNIE_CACHE_DIR if defined DONNIE_HOME set "DONNIE_CACHE_DIR=%DONNIE_HOME%\cache-pareto"
if not defined DONNIE_CACHE_DIR set "DONNIE_CACHE_DIR=%LOCALAPPDATA%\donnie\cache-pareto"
if not defined DONNIE_TEXTURE_NO_WAIT set "DONNIE_TEXTURE_NO_WAIT=1"
if not defined DONNIE_RELAY set "DONNIE_RELAY=2"
if not defined DONNIE_WIDE_BACK set "DONNIE_WIDE_BACK=1"
if not defined DONNIE_CARD_REHASH_RUNS set "DONNIE_CARD_REHASH_RUNS=1"
if not defined DONNIE_JOIN_COPIES set "DONNIE_JOIN_COPIES=1"
if not defined DONNIE_INDIRECT_WINDOW set "DONNIE_INDIRECT_WINDOW=1"
if not defined DONNIE_RELAY_COPY set "DONNIE_RELAY_COPY=1"
if not defined DONNIE_CARD_STEPS set "DONNIE_CARD_STEPS=2"
if not defined DONNIE_INDIRECT_BATCH set "DONNIE_INDIRECT_BATCH=2"
if not defined DONNIE_MAP_THREADS set "DONNIE_MAP_THREADS=1"
if not defined DONNIE_CARD_AWAKE set "DONNIE_CARD_AWAKE=0"
if not defined DONNIE_SHOW_AFTER set "DONNIE_SHOW_AFTER=1"
if not defined DONNIE_AMBIENT set "DONNIE_AMBIENT=0.8"
if not defined DONNIE_THIN set "DONNIE_THIN=1"
if not defined DONNIE_JOIN_PARTS set "DONNIE_JOIN_PARTS=8"
if not defined DONNIE_UPLOAD_AHEAD set "DONNIE_UPLOAD_AHEAD=1"
if not defined DONNIE_LEVELS_ON_DEMAND set "DONNIE_LEVELS_ON_DEMAND=1"
if not defined DONNIE_CARD_BUFFERS_MIN_KB set "DONNIE_CARD_BUFFERS_MIN_KB=64"
if not defined DONNIE_LOG if not defined RUST_LOG set "DONNIE_LOG=warn"
"%runner%" run "%DONNIE_GAME_DIR%\game_scarlett_master.exe" --console series-s --execute
exit /b %errorlevel%
