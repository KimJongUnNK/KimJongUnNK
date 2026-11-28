//! Zugangsdaten im Schlüsselbund des Systems:
//! macOS-Schlüsselbund, Windows-Anmeldeinformationsverwaltung, unter Linux der Secret Service.
//! Nichts davon landet in einer Datei der App.

use serde::{Deserialize, Serialize};

const SERVICE: &str = "NDU Portal";
const ACCOUNT: &str = "webportal-login";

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

/// Nur für Entwicklung und Tests (Debug-Build): Zugangsdaten aus einer JSON-Datei statt aus dem
/// Schlüsselbund, z. B. in einem Container ohne Schlüsselbund. Im Release-Build gibt es das nicht.
#[cfg(debug_assertions)]
fn test_file() -> Option<std::path::PathBuf> {
    std::env::var_os("NDU_PORTAL_CREDENTIALS_FILE").map(Into::into)
}
#[cfg(not(debug_assertions))]
fn test_file() -> Option<std::path::PathBuf> {
    None
}

fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| e.to_string())
}

pub fn load() -> Option<Credentials> {
    let raw = match test_file() {
        Some(path) => std::fs::read_to_string(path).ok()?,
        None => entry().ok()?.get_password().ok()?,
    };
    serde_json::from_str::<Credentials>(&raw)
        .ok()
        .filter(|c| !c.username.is_empty() && !c.password.is_empty())
}

pub fn save(creds: &Credentials) -> Result<(), String> {
    if creds.username.trim().is_empty() || creds.password.is_empty() {
        return Err("leere Zugangsdaten".into());
    }
    // Unverändert? Dann den Schlüsselbund gar nicht erst anfassen (spart Rückfragen von macOS).
    if load().as_ref() == Some(creds) {
        return Ok(());
    }
    let raw = serde_json::to_string(creds).map_err(|e| e.to_string())?;
    match test_file() {
        Some(path) => std::fs::write(path, raw).map_err(|e| e.to_string()),
        None => entry()?.set_password(&raw).map_err(|e| e.to_string()),
    }
}

pub fn delete() -> Result<(), String> {
    match test_file() {
        Some(path) => match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        },
        None => match entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwort_taucht_nicht_im_log_auf() {
        let c = Credentials { username: "u".into(), password: "geheim".into() };
        assert!(!format!("{c:?}").contains("geheim"));
    }
}
