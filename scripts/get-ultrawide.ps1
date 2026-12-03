# Ultrawide (F1 > SISTEMA > Ultrawide, DONNIE_ULTRAWIDE=1): on a monitor wider than 16:9 (21:9, 32:9), the
# community mod VI-Ultrawide (github.com/outcome/VI-Ultrawide, someone else's, about 1 MB) makes the game render
# and lay out its HUD at the monitor's size, with the right field of view, instead of a 16:9 picture with black
# bars. The same mod and the same way as the Donnie AMD package (from the jaxe AMD launcher): release v0.1.5 is
# pinned and its dxgi.dll checked against a known SHA-256, kept as ultrawide\vi-ultrawide.dll in the Donnie folder
# (never beside the exe: as a dxgi.dll it would start before the game is mapped), and its options file is told the
# monitor's size. donnie.exe loads it once the game is mapped (DONNIE_ULTRAWIDE_DLL).
# Prints one line "size WxH" when the monitor is wide and the mod is ready, else says why and prints nothing more.
param(
    [string]$To = ''
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
$dir = if ($To) { $To } elseif ($env:DONNIE_HOME) { Join-Path $env:DONNIE_HOME 'ultrawide' } else { Join-Path $env:LOCALAPPDATA 'donnie\ultrawide' }
$url = 'https://github.com/outcome/VI-Ultrawide/releases/download/v0.1.5/dxgi.dll'
$sha = 'A2FAC3F1BA58221868A5B5AAF85B8A532046F12987FD6A045A8B79D28103D2DC'

# The monitor's real size (the video card's current mode: not scaled by Windows' display scaling).
$mode = Get-CimInstance Win32_VideoController | Where-Object { $_.CurrentHorizontalResolution -gt 0 } |
    Sort-Object { [int64]$_.CurrentHorizontalResolution * $_.CurrentVerticalResolution } -Descending | Select-Object -First 1
if (-not $mode) { Write-Host 'Ultrawide: the monitor size could not be read; the game runs at its own size.'; exit 0 }
$w = [int]$mode.CurrentHorizontalResolution
$h = [int]$mode.CurrentVerticalResolution
if ($w / [double]$h -le 1.85) { Write-Host "Ultrawide: the monitor is ${w}x${h}, not wider than 16:9; nothing to do."; exit 0 }

$dll = Join-Path $dir 'vi-ultrawide.dll'
if (-not ((Test-Path $dll) -and (Get-FileHash $dll -Algorithm SHA256).Hash -eq $sha)) {
    Write-Host 'Ultrawide: fetching VI-Ultrawide v0.1.5 (someone else''s mod) from github.com/outcome/VI-Ultrawide...'
    New-Item -ItemType Directory -Force $dir | Out-Null
    $part = "$dll.part"
    try {
        Invoke-WebRequest -Uri $url -OutFile $part -UseBasicParsing -TimeoutSec 60
        if ((Get-FileHash $part -Algorithm SHA256).Hash -ne $sha) { throw 'the file is not the one expected (SHA-256)' }
        Move-Item -LiteralPath $part -Destination $dll -Force
    } catch {
        Remove-Item -LiteralPath $part -ErrorAction SilentlyContinue
        Write-Host "Ultrawide: VI-Ultrawide not set up ($($_.Exception.Message)); the game runs at its own size."
        exit 0
    }
}
# Its options: the size, never its own guess; everything else (FOV, HUD size) stays as the player set it there.
$ini = Join-Path $dir 'uw-options.ini'
$text = if (Test-Path -LiteralPath $ini) { [IO.File]::ReadAllText($ini) } else { '' }
foreach ($kv in @(@('auto_res', 'false'), @('res_x', $w), @('res_y', $h))) {
    $pattern = "(?m)^[ \t]*$($kv[0])[ \t]*=.*$"
    if ($text -match $pattern) { $text = [regex]::Replace($text, $pattern, "$($kv[0]) = $($kv[1])") }
    else { $text += "`r`n$($kv[0]) = $($kv[1])`r`n" }
}
[IO.File]::WriteAllText($ini, $text)
Write-Host "size ${w}x${h}"
