//! Updates aus dem GitHub-Release „ndu-portal“.
//!
//! Der Workflow legt neben die Downloads eine `latest.json` mit Version, Adresse und SHA-256 jeder
//! Datei. Die App vergleicht die Version, lädt die Datei für ihr System, prüft die Prüfsumme und
//! installiert:
//! - **Mac:** ZIP mit „NDU Portal.app“ entpacken (`ditto`), alte App gegen neue tauschen, neu starten.
//! - **Windows:** Setup still ausführen (`/S`), danach die App neu starten.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const MANIFEST_URL: &str = "https://github.com/KimJongUnNK/KimJongUnNK/releases/download/ndu-portal/latest.json";
pub const RELEASE_PAGE: &str = "https://github.com/KimJongUnNK/KimJongUnNK/releases/tag/ndu-portal";

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub version: String,
    #[serde(default)]
    pub macos: Option<Asset>,
    #[serde(default)]
    pub windows: Option<Asset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub url: String,
    pub sha256: String,
}

fn parse_version(v: &str) -> Option<Vec<u64>> {
    let v = v.trim().trim_start_matches('v');
    let core = v.split(['-', '+']).next()?;
    core.split('.').map(|p| p.parse().ok()).collect()
}

/// Ist `remote` neuer als `local`? Unlesbare Versionen sind nie neuer.
pub fn is_newer(remote: &str, local: &str) -> bool {
    match (parse_version(remote), parse_version(local)) {
        (Some(mut r), Some(mut l)) => {
            let n = r.len().max(l.len());
            r.resize(n, 0);
            l.resize(n, 0);
            r > l
        }
        _ => false,
    }
}

fn agent() -> ureq::Agent {
    // TLS des Systems (macOS Security.framework, Windows SChannel): System-Zertifikate, kein C-Code.
    let mut builder = ureq::AgentBuilder::new();
    if let Ok(tls) = native_tls::TlsConnector::new() {
        builder = builder.tls_connector(std::sync::Arc::new(tls));
    }
    builder
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(60))
        .user_agent(concat!("NDU-Portal/", env!("CARGO_PKG_VERSION")))
        .build()
}

pub fn fetch_manifest(url: &str) -> Result<Manifest, String> {
    let body = agent()
        .get(url)
        .call()
        .map_err(|e| format!("Update-Server nicht erreichbar ({e})"))?
        .into_string()
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&body).map_err(|e| format!("Update-Info unlesbar ({e})"))
}

/// Die Datei für das System, auf dem die App gerade läuft.
pub fn platform_asset(m: &Manifest) -> Option<&Asset> {
    if cfg!(target_os = "macos") {
        m.macos.as_ref()
    } else if cfg!(target_os = "windows") {
        m.windows.as_ref()
    } else {
        None
    }
}

/// Lädt `asset` nach `dir` und prüft die SHA-256. Stimmt sie nicht, bleibt keine Datei liegen.
pub fn download_verified(asset: &Asset, dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let name = asset
        .url
        .rsplit('/')
        .next()
        .filter(|n| !n.is_empty() && !n.contains(['\\', ':']) && *n != "." && *n != "..")
        .unwrap_or("update.bin");
    let path = dir.join(name);
    let mut reader = agent()
        .get(&asset.url)
        .call()
        .map_err(|e| format!("Download fehlgeschlagen ({e})"))?
        .into_reader();
    let mut file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let result = (|| -> Result<(), String> {
        loop {
            let n = reader.read(&mut buf).map_err(|e| format!("Download abgebrochen ({e})"))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        }
        file.flush().map_err(|e| e.to_string())?;
        let got: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if !got.eq_ignore_ascii_case(asset.sha256.trim()) {
            return Err("Prüfsumme stimmt nicht – Update verworfen.".into());
        }
        Ok(())
    })();
    drop(file);
    if let Err(e) = result {
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    Ok(path)
}

/// Ordner für Update-Dateien. Wird beim Start aufgeräumt.
pub fn work_dir() -> PathBuf {
    std::env::temp_dir().join("ndu-portal-update")
}

/// Reste eines früheren Updates entfernen (beim Start aufrufen).
pub fn cleanup() {
    let _ = std::fs::remove_dir_all(work_dir());
    #[cfg(target_os = "macos")]
    if let Some(bundle) = current_bundle() {
        if let Some(parent) = bundle.parent() {
            let _ = std::fs::remove_dir_all(parent.join(".ndu-portal-update"));
        }
    }
}

#[cfg(target_os = "macos")]
fn current_bundle() -> Option<PathBuf> {
    // …/NDU Portal.app/Contents/MacOS/ndu-portal
    let exe = std::env::current_exe().ok()?;
    let bundle = exe.parent()?.parent()?.parent()?.to_path_buf();
    (bundle.extension().and_then(|e| e.to_str()) == Some("app")).then_some(bundle)
}

/// Installiert die geladene Datei und startet die App neu. Bei Erfolg muss die App danach beendet
/// werden (der Aufrufer macht das).
#[cfg(target_os = "macos")]
pub fn install(file: &Path) -> Result<(), String> {
    use std::process::Command;
    let bundle = current_bundle().ok_or("Die App läuft nicht als „NDU Portal.app“ – bitte den Download aus dem Release nehmen.")?;
    let parent = bundle.parent().ok_or("Ordner der App unbekannt")?;
    // Im selben Ordner entpacken, damit der Tausch ein einfaches Umbenennen ist.
    let staging = parent.join(".ndu-portal-update");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)
        .map_err(|e| format!("Kein Schreibrecht in {} ({e}). App in „Programme“ oder deinen Benutzerordner legen.", parent.display()))?;
    let ok = Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(file)
        .arg(&staging)
        .status()
        .map_err(|e| e.to_string())?
        .success();
    if !ok {
        return Err("Update ließ sich nicht entpacken.".into());
    }
    let new_app = std::fs::read_dir(&staging)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
        .ok_or("Im Update steckt keine App.")?;
    let backup = staging.join("alt.app");
    std::fs::rename(&bundle, &backup).map_err(|e| format!("Alte App ließ sich nicht verschieben ({e})"))?;
    if let Err(e) = std::fs::rename(&new_app, &bundle) {
        let _ = std::fs::rename(&backup, &bundle);
        return Err(format!("Neue App ließ sich nicht einsetzen ({e})"));
    }
    // Neu starten, sobald diese Instanz beendet ist.
    Command::new("/bin/sh")
        .arg("-c")
        .arg("sleep 1; /usr/bin/open \"$0\"")
        .arg(&bundle)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn install(file: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Kurz warten, bis diese Instanz beendet ist, dann still installieren und neu starten.
    std::process::Command::new("cmd")
        .raw_arg(format!(
            "/C timeout /t 2 /nobreak >nul & \"{}\" /S & start \"\" \"{}\"",
            file.display(),
            exe.display()
        ))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn install(_file: &Path) -> Result<(), String> {
    Err("Automatische Updates gibt es nur für Mac und Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn versionen_vergleichen() {
        assert!(is_newer("1.0.12", "1.0.9"));
        assert!(is_newer("1.1.0", "1.0.99"));
        assert!(is_newer("v2.0", "1.9.9"));
        assert!(!is_newer("1.0.9", "1.0.12"));
        assert!(!is_newer("1.0.0", "1.0"));
        assert!(!is_newer("kaputt", "1.0.0"));
        assert!(!is_newer("1.0.5", "1.0.5"));
        assert!(is_newer("1.0.6", "1.0.5-dev"));
    }

    #[test]
    fn manifest_lesen() {
        let m: Manifest = serde_json::from_str(
            r#"{"version":"1.0.7","notes":"x","macos":{"url":"https://h/NDU-Portal-macOS.zip","sha256":"ab"},"windows":{"url":"https://h/s.exe","sha256":"cd"}}"#,
        )
        .unwrap();
        assert_eq!(m.version, "1.0.7");
        assert_eq!(m.macos.unwrap().sha256, "ab");
        let leer: Manifest = serde_json::from_str(r#"{"version":"1.0.7"}"#).unwrap();
        assert!(platform_asset(&leer).is_none());
    }

    /// Kleiner HTTP-Server, der einmal `body` ausliefert.
    fn serve_once(body: &'static [u8]) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = l.accept() {
                let mut req = [0u8; 2048];
                let _ = s.read(&mut req);
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(body);
            }
        });
        format!("http://{addr}/NDU-Portal-macOS.zip")
    }

    fn sha(b: &[u8]) -> String {
        Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
    }

    #[test]
    fn download_mit_richtiger_pruefsumme() {
        let body: &'static [u8] = b"neue App";
        let dir = tempdir("ok");
        let p = download_verified(&Asset { url: serve_once(body), sha256: sha(body).to_uppercase() }, &dir).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), body);
        assert_eq!(p.file_name().unwrap(), "NDU-Portal-macOS.zip");
    }

    #[test]
    fn download_mit_falscher_pruefsumme_wird_verworfen() {
        let dir = tempdir("bad");
        let err = download_verified(&Asset { url: serve_once(b"manipuliert"), sha256: sha(b"original") }, &dir).unwrap_err();
        assert!(err.contains("Prüfsumme"));
        assert!(!dir.join("NDU-Portal-macOS.zip").exists());
    }

    fn tempdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ndu-upd-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }
}
