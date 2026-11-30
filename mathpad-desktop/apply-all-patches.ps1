# Einrichtung unter Windows: Projekt nach $HOME\mathpad-desktop kopieren, Rechner-Taste auf
# MathPad II legen, bauen und starten.
#
# Die HTML-Patches (Ans, Sofort-Speichern, Auto-Scroll, randbündiges Fenster, deutsches ^)
# stecken jetzt in src-tauri/src/html_patch.rs und laufen bei jedem `cargo build`, auf Windows
# und auf dem Mac gleich.
param(
    [string]$HtmlPath = "$HOME\Downloads\MathPad-II.html"
)

$ErrorActionPreference = 'Stop'
$r    = "$HOME\mathpad-desktop"
$exe  = "$env:LOCALAPPDATA\MathPadII\MathPad II.exe"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

New-Item -ItemType Directory -Force -Path "$r\src" | Out-Null

# 1. HTML übernehmen
if (Test-Path $HtmlPath) {
    Copy-Item $HtmlPath "$r\src\MathPad-II.html" -Force
} elseif (-not (Test-Path "$r\src\MathPad-II.html") -and -not (Test-Path "$r\src\index.html")) {
    throw "MathPad-II.html nicht gefunden unter: $HtmlPath"
}

# 2. Projektdateien aus diesem Paket übernehmen (außer man startet direkt aus $r)
if ((Resolve-Path $here).Path -ne (Resolve-Path $r).Path) {
    foreach ($d in 'src-tauri\src', 'src-tauri\inject', 'src-tauri\icons', 'src-tauri\capabilities', 'src-tauri\tests') {
        New-Item -ItemType Directory -Force -Path "$r\$d" | Out-Null
        Copy-Item "$here\$d\*" "$r\$d\" -Recurse -Force
    }
    foreach ($f in 'src-tauri\Cargo.toml', 'src-tauri\build.rs', 'src-tauri\tauri.conf.json', 'update.ps1') {
        Copy-Item "$here\$f" "$r\$f" -Force
    }
}

# 3. Rechner-Taste (AppKey 18) startet MathPad II
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\AppKey\18'
New-Item -Path $key -Force | Out-Null
New-ItemProperty -Path $key -Name 'ShellExecute' -Value $exe -PropertyType String -Force | Out-Null

# 4. Bauen, ersetzen, starten
& "$r\update.ps1"
