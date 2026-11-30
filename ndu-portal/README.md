# NDU Portal

Das [Webportal der New Design University](https://webportal.ndu.ac.at/scripts/mgrqispi.dll?APPNAME=CampusNet&PRGNAME=EXTERNALPAGES&ARGUMENTS=-N000000000000001,-N000299,-AHomedeWelcome) als eigene App für Mac und Windows. Du öffnest die App, klickst auf „Anmelden“, kopierst Benutzername und Passwort aus dem Kasten rechts und bist drin, ohne Browser und ohne Passwortmanager.

> Inoffiziell. Nicht von der New Design University.

**Download:** [Releases → ndu-portal](https://github.com/KimJongUnNK/KimJongUnNK/releases/tag/ndu-portal). Wie die App beim ersten Start geöffnet wird, steht in [RELEASE.md](RELEASE.md).

## So funktioniert's

```
App startet ─► Webportal-Startseite ─► du klickst „Anmelden“ ─► dsf.ndu.ac.at (Login)
                                                                  │
                     rechts: Kasten „NDU Portal · Zugangsdaten“ mit Benutzername + Passwort
                     ─► „Kopieren“ ─► links einfügen (⌘V) ─► du klickst „Login“ ─► drin
```

- **Nichts passiert automatisch.** Die App setzt nie selbst etwas ins Login-Formular und schickt nie selbst ab. Automatische Versuche haben das NDU-Konto sperren lassen.
- **Kasten rechts neben der Login-Box** (oben bündig): Benutzername und Passwort, je mit „Kopieren“-Knopf, das Passwort verdeckt (👁 zeigt es). Eintragen und „Speichern“ merkt sich die App. Ist das Fenster zu schmal, steht der Kasten unter der Login-Box.
- **Dunkelmodus:** Darstellung → **Hell / Dunkel / Wie System** (wird gespeichert). Die NDU-Seiten werden dabei umgefärbt: helle Flächen dunkel, Schrift hell, das NDU-Gelb bleibt exakt gelb. Wechselt macOS/Windows zwischen hell und dunkel, schaltet die App bei „Wie System“ live mit.
- **Kasten abgeschottet:** Der Kasten steckt in einem Shadow DOM. Die NDU-Seite und ihre Skripte sehen seine Felder nicht, er kann das Login-Formular also nicht stören.
- **Portal → Ohne App-Zusätze (zum Testen):** Die App startet neu und lädt die NDU-Seiten ganz ohne Kasten und Dunkelmodus, wie ein normaler Browser. Klappt der Login auch so nicht, liegt es am NDU-Konto, nicht an der App.
- **Merken nach erfolgreichem Login:** Meldest du dich mit selbst eingefügten Daten an und kommst ins Portal, merkt sich die App sie für den Kasten.
- **Zugangsdaten** speichert die App selbst, **nicht** im Schlüsselbund bzw. in der Passwörter-App: Mac `~/Library/Application Support/dev.kimjongunnk.nduportal/credentials.json`, Windows `%APPDATA%\dev.kimjongunnk.nduportal\credentials.json`. Nur dein Benutzerkonto darf die Datei lesen (Mac: Rechte 600). Sie ist **nicht verschlüsselt**, wer an deinem entsperrten Rechner sitzt, kann sie öffnen. Portal → „Abmelden und Zugangsdaten vergessen“ löscht sie.
- **Nur die NDU-Login-Seite** darf der App Daten übergeben, geregelt in [`capabilities/ndu-login.json`](src-tauri/capabilities/ndu-login.json). Der Rust-Code prüft das zusätzlich noch einmal.
- **Falsches Passwort**: Der Kasten weist auf die Ablehnung hin. Passwort im Kasten korrigieren, „Speichern“, kopieren, einfügen.
- **Startseite zuerst**: Die App öffnet immer die Startseite des Webportals und klickt nicht selbst auf „Anmelden“.
- **Sitzung abgelaufen**: Die App merkt das und geht zurück zur Startseite. Ein Klick auf „Anmelden“ reicht.
- **Selbst abgemeldet**: Die App meldet dich nicht von selbst wieder an.
- **Fremde Links** (Facebook, Moodle-Links nach außen …) öffnen im normalen Browser. **Downloads** landen in „Downloads“ und gehen direkt auf.
- **Updates:** Beim Start schaut die App still nach einer neuen Version und fragt dich, falls es eine gibt. Manuell geht das über **Portal → Nach Updates suchen …**. Die App lädt das Update aus dem GitHub-Release, prüft die SHA-256-Prüfsumme, installiert und startet neu. Auf dem Mac taucht dabei keine Gatekeeper-Warnung mehr auf.
- **Passwort gespeichert wird erst nach erfolgreichem Login.** Ein vertipptes Passwort wird also nie gespeichert.
- **Mac:** Fenster schließen blendet die App nur aus. Ein Klick aufs Dock-Icon holt sie angemeldet zurück. Beenden mit ⌘Q.

## Menü „Portal“

| | Mac | Windows |
|---|---|---|
| Startseite (neu anmelden) | ⌘⇧H | Strg+Umschalt+H |
| Neu laden | ⌘R | Strg+R |
| Zurück / Vorwärts | ⌘[ / ⌘] | Strg+[ / Strg+] |
| Aktuelle Seite im Browser öffnen | ⌘⇧O | Strg+Umschalt+O |
| Hell / Dunkel / Wie System | Darstellung | Darstellung |
| Vergrößern / Verkleinern / Original | ⌘= / ⌘- / ⌘0 | Strg+= / Strg+- / Strg+0 |
| Nach Updates suchen | Menü | Menü |
| Abmelden und Zugangsdaten vergessen | Menü | Menü |

## Aufbau

| Datei | Was |
|---|---|
| `src-tauri/src/portal.rs` | Welche Seite ist welche, was dort passiert (mit Tests) |
| `src-tauri/src/credentials.rs` | Zugangsdaten-Datei der App |
| `src-tauri/src/updater.rs` | Updates: `latest.json` aus dem Release, Download mit Prüfsumme, Installation |
| `src-tauri/src/lib.rs` | Fenster, Menü, Downloads, Links nach außen |
| `src-tauri/scripts/login.js` | Kasten mit Zugangsdaten zum Kopieren; merkt sich, was du selbst abschickst |
| `src-tauri/scripts/dark.js` | Dunkelmodus für die NDU-Seiten |
| `src-tauri/src/settings.rs` | Einstellungen (Hell / Dunkel / Wie System) |
| `src-tauri/scripts/session.js` | Erkennt „Sitzung abgelaufen“ |

Gebaut mit [Tauri 2](https://tauri.app) (Rust). Die App nutzt die eingebaute Web-Engine des Systems (WebKit auf dem Mac, WebView2 unter Windows) und ist deshalb nur ca. 6 MB groß.

## Tests

```bash
cd ndu-portal
cargo test --manifest-path src-tauri/Cargo.toml          # Logik
node tests/login-script.test.mjs                         # Kasten: Kopieren, nie absenden, Speichern, Position (Playwright)
node tests/dark.test.mjs                                 # Dunkelmodus: Gelb bleibt gelb, live hin- und zurückschalten
cargo build --manifest-path src-tauri/Cargo.toml
sudo python3 tests/e2e/run_e2e.py                        # echte App (Linux, Xvfb) gegen nachgebautes NDU-Portal über HTTPS
```

Der End-to-End-Test spielt acht Abläufe durch: Start bleibt auf der Startseite, erster Start mit Merken, erst vertippt dann richtig, gespeicherte Daten ohne automatischen Login, Speichern aus dem Kasten, Startseite mit Sitzung, abgelaufene Sitzung und selbst abmelden. Die GitHub-Action [`ndu-portal.yml`](../.github/workflows/ndu-portal.yml) führt alle Tests aus, baut danach für macOS (Universal) und Windows und legt die Dateien ins Release.

## Selbst bauen

```bash
cd ndu-portal
npx @tauri-apps/cli@2.12.4 build                                   # Windows
npx @tauri-apps/cli@2.12.4 build --target universal-apple-darwin   # Mac
```

## Wenn die NDU etwas ändert

- **Neues Login-Formular:** `login.js` sucht das Passwortfeld und das Textfeld davor und klickt den Knopf mit `value="login"` bzw. „Login“/„Anmelden“, nie „Abbrechen“. Das hält auch größere Umbauten aus.
- **Zwei-Faktor-Anmeldung:** Fragt die NDU irgendwann einen Code ab, bleibt das Formular einfach offen, und du tippst den Code. Mit einem TOTP-Code (Authenticator-App) ließe sich auch das automatisieren.
- **Andere Adresse der Startseite:** `WELCOME_URL` in `portal.rs`.
