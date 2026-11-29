//! Zugangsdaten in der App selbst: eine Datei im Daten-Ordner der App
//! (Mac: ~/Library/Application Support/dev.kimjongunnk.nduportal/credentials.json,
//! Windows: %APPDATA%\dev.kimjongunnk.nduportal\credentials.json).
//!
//! Bewusst NICHT im Schlüsselbund / in der Passwörter-App – so gewünscht. Die Datei darf nur
//! dein Benutzerkonto lesen (Mac: Rechte 600), sie ist aber nicht verschlüsselt.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Muss zu `identifier` in tauri.conf.json passen (Tauri legt den App-Ordner genauso an).
const APP_ID: &str = "dev.kimjongunnk.nduportal";
const FILE: &str = "credentials.json";

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials").field("username", &self.username).field("password", &"***").finish()
    }
}

/// Wo die Datei liegt. Im Debug-Build (Entwicklung, Tests) per NDU_PORTAL_CREDENTIALS_FILE
/// umlenkbar; im Release-Build gibt es das nicht.
fn path() -> PathBuf {
    #[cfg(debug_assertions)]
    if let Some(p) = std::env::var_os("NDU_PORTAL_CREDENTIALS_FILE") {
        return p.into();
    }
    dirs::data_dir().unwrap_or_else(std::env::temp_dir).join(APP_ID).join(FILE)
}

pub fn load() -> Option<Credentials> {
    let raw = std::fs::read_to_string(path()).ok()?;
    serde_json::from_str::<Credentials>(&raw)
        .ok()
        .filter(|c| !c.username.is_empty() && !c.password.is_empty())
}

pub fn save(creds: &Credentials) -> Result<(), String> {
    if creds.username.trim().is_empty() || creds.password.is_empty() {
        return Err("leere Zugangsdaten".into());
    }
    if load().as_ref() == Some(creds) {
        return Ok(());
    }
    let path = path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let raw = serde_json::to_string(creds).map_err(|e| e.to_string())?;
    // Erst in eine Nachbardatei, dann umbenennen: nie eine halb geschriebene Datei.
    let tmp = path.with_extension("json.tmp");
    write_private(&tmp, raw.as_bytes())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

pub fn delete() -> Result<(), String> {
    match std::fs::remove_file(path()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// Datei nur für den eigenen Benutzer lesbar anlegen.
fn write_private(path: &std::path::Path, data: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path).map_err(|e| e.to_string())?;
    f.write_all(data).map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwort_taucht_nicht_im_log_auf() {
        let c = Credentials { username: "u".into(), password: "geheim".into() };
        assert!(!format!("{c:?}").contains("geheim"));
    }

    #[test]
    fn speichern_laden_loeschen() {
        let dir = std::env::temp_dir().join(format!("ndu-creds-{}", std::process::id()));
        let file = dir.join("credentials.json");
        std::env::set_var("NDU_PORTAL_CREDENTIALS_FILE", &file);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(load().is_none());
        let c = Credentials { username: "62600001".into(), password: "a\"b ü".into() };
        save(&c).unwrap();
        assert_eq!(load(), Some(c.clone()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600, "nur für dich lesbar");
        }
        assert!(save(&Credentials { username: " ".into(), password: "x".into() }).is_err());
        delete().unwrap();
        assert!(load().is_none());
        delete().unwrap(); // zweimal löschen ist kein Fehler
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ordner_passt_zur_app_kennung() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(conf["identifier"], APP_ID);
    }
}
