# MathPad II Desktop

CAS-Grafikrechner als native App für **macOS** (Apple Silicon und Intel, ab macOS 11) und **Windows**.
Die Hülle ist Rust (Tauri 2), angezeigt wird über die Web-Engine, die das System schon mitbringt:
WebKit auf dem Mac, WebView2 auf Windows. Kein Chromium im Paket, die App ist ~5 MB groß.

## Was die Hülle macht

- Fenster sitzt beim ersten Start am rechten Bildschirmrand, volle Höhe des Arbeitsbereichs
  (Windows: ohne Taskleiste, Mac: unter der Menüleiste, über dem Dock).
- Passt die Fensterbreite exakt an das Gerät an (`fit_edges`), merkt sich Position und Größe.
  Ist der Monitor weg, auf dem das Fenster zuletzt war, startet es wieder am rechten Rand.
- Komplett offline: Navigation und Netzwerk sind gesperrt, nur die App-interne IPC ist erlaubt.
- Windows: nur eine Instanz, die Rechner-Taste holt das Fenster nach vorne.
- Mac: Standardmenü (⌘C/⌘V/⌘Q), Klick aufs Dock-Symbol holt ein minimiertes Fenster zurück.
- Deutsches `^` (Dead-Key) funktioniert auf beiden Systemen. Auf dem Mac meldet WebKit die Taste
  bei ISO-Tastaturen als `IntlBackslash`, das ist abgefangen.

## Die HTML-Patches

Die rohe `MathPad-II.html` wird bei **jedem `cargo build`** von `src-tauri/build.rs` gepatcht und
als `dist/index.html` eingebaut. Der Code steckt in `src-tauri/src/html_patch.rs` (früher PowerShell,
lief nur auf Windows):

| Patch | Wirkung |
|---|---|
| Ans | `ans` wird vor dem Rechnen eingesetzt, `+ − × ÷ ^` in leerer Zeile beginnt mit `ans`, `ans` ist im Grafikmodus als Zahl verfügbar |
| Speichern | Zoom, Einstellungen, Tastatur werden sofort und beim Schließen gespeichert |
| Scrollen | Verlauf scrollt automatisch nach unten, ohne beim Neuzeichnen zu springen |
| Desktop-Block | randbündiges Fenster + deutsches `^` (`src-tauri/inject/desktop-fix.html`) |

Alle Patches sind idempotent und vertragen CRLF/BOM. Eine schon gepatchte `src/index.html`
aus der alten PowerShell-Zeit funktioniert weiter.

## Mac

```bash
./install-mac.sh ~/Downloads/MathPad-II.html
```

Baut die App für deinen Mac, legt sie nach `/Applications` (sonst `~/Applications`) und startet sie.
Ohne Argument nimmt das Skript `~/Downloads/MathPad-II.html`, wenn die neuer ist, sonst
`src/MathPad-II.html`. Braucht Xcode Command Line Tools (`xcode-select --install`) und Rust
(rustup). Die Tauri-CLI installiert das Skript beim ersten Mal selbst über `cargo install`.

Fertige Downloads (DMG/ZIP, Universal) baut GitHub Actions, siehe unten.

## Windows

Erstes Einrichten (kopiert nach `%USERPROFILE%\mathpad-desktop`, legt die Rechner-Taste auf MathPad II):

```powershell
.\apply-all-patches.ps1
```

Aktualisieren (nimmt `Downloads\MathPad-II.html`, baut, ersetzt, startet):

```powershell
& "$HOME\mathpad-desktop\update.ps1"
```

Position und Größe liegen wie bisher unter `%LOCALAPPDATA%\MathPadII\window.cfg`, der Rechnerverlauf
bleibt erhalten (gleiche App-ID).

## Selbst bauen

```bash
cd src-tauri
cargo build --release                       # nimmt ../src/MathPad-II.html
MATHPAD_HTML=/pfad/zur/datei.html cargo build --release
```

Bundles (DMG, Setup.exe) mit der Tauri-CLI: `cargo tauri build` bzw. auf dem Mac universal
`cargo tauri build --target universal-apple-darwin --bundles app,dmg`.

## Tests

```bash
cd src-tauri
MATHPAD_HTML=tests/fixtures/mini.html cargo test
```

Testet jeden Patch (greift, idempotent, CRLF/BOM, alte Blöcke) und die Fensterlogik (Startposition
auf Full HD und MacBook, gespeicherte Position nach Monitorwechsel, Einpassen). `tests/fixtures/mini.html`
ist nur ein Testgerüst mit allen Stellen, an denen die Patches ansetzen, nicht der echte Rechner.

## CI (`.github/workflows/mathpad-desktop.yml`)

1. **Tests** auf Ubuntu: `cargo test`, Clippy, App startet unter Xvfb und muss danach exakt am
   rechten Rand sitzen (beweist, dass die Oberfläche Rust per IPC erreicht).
2. **Bauen**: macOS Universal (`.app`, `.dmg`, ad-hoc signiert, Start-Test) und Windows (`Setup.exe`).
3. **Release** `mathpad-desktop` auf `main`, aber nur, wenn `src/MathPad-II.html` im Repo liegt.
   Ohne sie baut CI mit dem Testgerüst und veröffentlicht nichts.
