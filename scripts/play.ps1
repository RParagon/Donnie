# Starts the title with the settings this fork is played with (README.md, "How to run it").
# It runs as the Series S, at 1280x720.
#   scripts\play.ps1 -Exe <path of your own copy's executable>
# -Safe         without the newer, faster ways (the first thing to try when something is wrong)
# -RayTracing   the title's own ray-traced indirect light: lit interiors, about a third slower
# -Build        target\diag (the default, the build all measurements are of) or target\release
# -More         other settings: -More @{DONNIE_PANEL='1'}
# Device-removed data keeps page faults only (DONNIE_D3D12_DRED=faults): the runtime's breadcrumbs
# after every command (=light) cost an RTX 2080 Ti about 37 ms of card time a frame. For a device
# loss: -More @{DONNIE_D3D12_DRED='light'}
# Run it from a normal window, not as administrator: the driver then keeps its shader cache elsewhere.
# These are the settings docs\findings.md was measured with. scripts\play-donnie-classico.ps1 and donnie.exe play set
# more since (the heaps' records at the submit, write-combined copies left on the card, the texture pool's): to
# compare with those, pass them with -More.
param(
    [Parameter(Mandatory)][string]$Exe,
    [switch]$Safe,
    [switch]$RayTracing,
    [ValidateSet('diag', 'release')][string]$Build = 'diag',
    [hashtable]$More = @{}
)
$settings = @{
    DONNIE_TEXTURE_NO_WAIT = '1'; DONNIE_RELAY = '2'; DONNIE_WIDE_BACK = '1'; DONNIE_CARD_REHASH_RUNS = '1'
    DONNIE_JOIN_COPIES = '1'; DONNIE_INDIRECT_WINDOW = '1'; DONNIE_RELAY_COPY = '1'; DONNIE_CARD_STEPS = '2'
    DONNIE_INDIRECT_BATCH = '2'; DONNIE_MAP_THREADS = '1'; DONNIE_TITLE_PRIORITIES = '0'; DONNIE_CARD_AWAKE = '0'
    DONNIE_SHOW_AFTER = '1'; DONNIE_AMBIENT = '0.8'; DONNIE_D3D12_DRED = 'faults'; DONNIE_SKIP_PIPELINES = 'none'
    DONNIE_DISPLAY_MODE = '1280x720'
}
if ($Safe) {
    $settings.DONNIE_UNDER_WIDE = '0'; $settings.DONNIE_LAND_ECHO = '0'
} else {
    $settings.DONNIE_THIN = '1'; $settings.DONNIE_JOIN_PARTS = '8'; $settings.DONNIE_UPLOAD_AHEAD = '1'
}
if ($RayTracing) { $settings.DONNIE_BVH_BUILDER = '1' }
foreach ($k in $More.Keys) { $settings[$k] = $More[$k] }

$donnie = Join-Path $PSScriptRoot "..\target\$Build\donnie.exe"
if (-not (Test-Path $donnie)) { Write-Host "No $donnie. Build it first (README.md)."; exit 1 }
if (-not (Test-Path $Exe)) { Write-Host "No $Exe."; exit 1 }
# (Other settings left over in this window go; where your files are, and which card, stay: the launcher's KEPT,
# apps\donnie\src\play.rs. Without DONNIE_HOME here the files went to %LOCALAPPDATA%, #751.)
$paths = 'DONNIE_MENU_PAD', 'DONNIE_HOME', 'DONNIE_ADAPTER', 'DONNIE_CONFIG', 'DONNIE_GAME_DIR', 'DONNIE_CACHE_DIR', 'DONNIE_DATA_DIR', 'DONNIE_STREAMLINE_DIR', 'DONNIE_FIDELITYFX_DIR', 'DONNIE_LOG'
Get-ChildItem Env:DONNIE_* | Where-Object { $_.Name -notin $paths } | ForEach-Object { Remove-Item "Env:$($_.Name)" }
foreach ($k in $settings.Keys) { Set-Item "Env:$k" $settings[$k] }
$Exe = (Resolve-Path $Exe).Path
Push-Location (Join-Path $PSScriptRoot '..')   # donnie.toml is looked for here
try { & $donnie run $Exe --console series-s --execute } finally { Pop-Location }
exit $LASTEXITCODE
