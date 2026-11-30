# MathPad II unter Windows bauen und die installierte Version ersetzen.
# Die HTML-Patches wendet jetzt build.rs beim Bauen an (gleicher Code wie auf dem Mac).
$ErrorActionPreference = 'Stop'
$r   = "$HOME\mathpad-desktop"
$exe = "$env:LOCALAPPDATA\MathPadII\MathPad II.exe"
$src = "$HOME\Downloads\MathPad-II.html"

if (Test-Path $src) {
    New-Item -ItemType Directory -Force -Path "$r\src" | Out-Null
    Copy-Item $src "$r\src\MathPad-II.html" -Force
}

Push-Location "$r\src-tauri"
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build ist fehlgeschlagen." }
} finally { Pop-Location }

Get-Process "MathPad II" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300
New-Item -ItemType Directory -Force -Path (Split-Path $exe) | Out-Null
Copy-Item "$r\src-tauri\target\release\mathpad-ii.exe" $exe -Force
Start-Process $exe
Write-Host "MathPad II wurde aktualisiert und gestartet."
