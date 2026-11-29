# NDU Portal

Das [Webportal der New Design University](https://webportal.ndu.ac.at/scripts/mgrqispi.dll?APPNAME=CampusNet&PRGNAME=EXTERNALPAGES&ARGUMENTS=-N000000000000001,-N000299,-AHomedeWelcome) als eigene App für Mac und Windows. Du öffnest die App, klickst auf „Anmelden“ und bist drin, ohne Browser und ohne Passwortmanager.

> Inoffiziell. Nicht von der New Design University.

**Download:** [Releases → ndu-portal](https://github.com/KimJongUnNK/KimJongUnNK/releases/tag/ndu-portal). Wie die App beim ersten Start geöffnet wird, steht in [RELEASE.md](RELEASE.md).

## So funktioniert's

```
App startet ─► Webportal-Startseite ─► du klickst „Anmelden“ ─► dsf.ndu.ac.at (IdentityServer)
                                                              │
                     Zugangsdaten im Schlüsselbund? ──ja──► füllt aus, hakt „Angemeldet bleiben“ an, klickt „Login“
                                                    └─nein─► du tippst einmal selbst, die App merkt es sich
                                                              │
                                                              ▼
                                         CampusNet (LOGINCHECK) ─► du bist drin
```

- **Zugangsdaten** liegen nur im Schlüsselbund des Systems: auf dem Mac in der App „Schlüsselbundverwaltung“ unter „NDU Portal“, unter Windows in der Anmeldeinformationsverwaltung. Sie stehen nie in einer Datei, nie im Code und gehen an keinen anderen Server als `dsf.ndu.ac.at`.
- **Nur die NDU-Login-Seite** darf der App Daten übergeben, geregelt in [`capabilities/ndu-login.json`](src-tauri/capabilities/ndu-login.json). Der Rust-Code prüft das zusätzlich noch einmal.
- **Falsches Passwort** (z. B. nach einer Änderung): Die App versucht es genau einmal und zeigt dann die Fehlermeldung. Du tippst das neue Passwort, und die App merkt es sich.
- **Startseite zuerst**: Die App öffnet immer die Startseite des Webportals und klickt nicht selbst auf „Anmelden“. Das machst du, danach läuft der Login automatisch.
- **Sitzung abgelaufen**: Die App merkt das und geht zurück zur Startseite. Ein Klick auf „Anmelden“ reicht.
- **Selbst abgemeldet**: Die App meldet dich nicht von selbst wieder an.
- **Fremde Links** (Facebook, Moodle-Links nach außen …) öffnen im normalen Browser. **Downloads** landen in „Downloads“ und gehen direkt auf.
- **Updates:** Beim Start schaut die App still nach einer neuen Version und fragt dich, falls es eine gibt. Manuell geht das über **Portal → Nach Updates suchen …**. Die App lädt das Update aus dem GitHub-Release, prüft die SHA-256-Prüfsumme, installiert und startet neu. Auf dem Mac taucht dabei keine Gatekeeper-Warnung mehr auf.
- **Passwort gespeichert wird erst nach erfolgreichem Login.** Ein vertipptes Passwort landet also nie im Schlüsselbund.
- **Mac:** Fenster schließen blendet die App nur aus. Ein Klick aufs Dock-Icon holt sie angemeldet zurück. Beenden mit ⌘Q.

## Menü „Portal“

| | Mac | Windows |
|---|---|---|
| Startseite (neu anmelden) | ⌘⇧H | Strg+Umschalt+H |
| Neu laden | ⌘R | Strg+R |
| Zurück / Vorwärts | ⌘[ / ⌘] | Strg+[ / Strg+] |
| Aktuelle Seite im Browser öffnen | ⌘⇧O | Strg+Umschalt+O |
| Vergrößern / Verkleinern / Original | ⌘= / ⌘- / ⌘0 | Strg+= / Strg+- / Strg+0 |
| Nach Updates suchen | Menü | Menü |
| Abmelden und Zugangsdaten vergessen | Menü | Menü |

## Aufbau

| Datei | Was |
|---|---|
| `src-tauri/src/portal.rs` | Welche Seite ist welche, wann wird ausgefüllt, Schutz gegen Endlosschleifen (mit Tests) |
| `src-tauri/src/credentials.rs` | Schlüsselbund (`keyring`) |
| `src-tauri/src/updater.rs` | Updates: `latest.json` aus dem Release, Download mit Prüfsumme, Installation |
| `src-tauri/src/lib.rs` | Fenster, Menü, Downloads, Links nach außen |
| `src-tauri/scripts/login.js` | Füllt den Login aus bzw. merkt sich, was du tippst |
| `src-tauri/scripts/session.js` | Erkennt „Sitzung abgelaufen“ |

Gebaut mit [Tauri 2](https://tauri.app) (Rust). Die App nutzt die eingebaute Web-Engine des Systems (WebKit auf dem Mac, WebView2 unter Windows) und ist deshalb nur ca. 6 MB groß.

## Tests

```bash
cd ndu-portal
cargo test --manifest-path src-tauri/Cargo.toml          # Logik
node tests/login-script.test.mjs                         # Login-Skript gegen 4 Varianten des Login-Formulars (Playwright)
cargo build --manifest-path src-tauri/Cargo.toml
sudo python3 tests/e2e/run_e2e.py                        # echte App (Linux, Xvfb) gegen nachgebautes NDU-Portal über HTTPS
```

Der End-to-End-Test spielt acht Abläufe durch: Start bleibt auf der Startseite, erster Start mit Merken, erst vertippt dann richtig, automatischer Login, Startseite mit Sitzung, falsches Passwort (kein Loop), abgelaufene Sitzung und selbst abmelden. Die GitHub-Action [`ndu-portal.yml`](../.github/workflows/ndu-portal.yml) führt alle Tests aus, baut danach für macOS (Universal) und Windows und legt die Dateien ins Release.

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
