//! Wissen über das NDU-Webportal: welche Seite ist welche, welche Skripte laufen wo.
//! Bewusst ohne Tauri, damit es sich mit `cargo test` prüfen lässt.

use std::time::{Duration, Instant};
use url::Url;

use crate::credentials::Credentials;

/// Startseite des Webportals (nicht angemeldet). Auf ihr klickt die App „Anmelden“.
pub const WELCOME_URL: &str = "https://webportal.ndu.ac.at/scripts/mgrqispi.dll?APPNAME=CampusNet&PRGNAME=EXTERNALPAGES&ARGUMENTS=-N000000000000001,-N000299,-AHomedeWelcome";

/// Direkter Einstieg in den NDU-Login (OpenID Connect, Client „ClassicWeb“), so wie ihn der
/// „Anmelden“-Knopf aufruft. Nur Notfall, falls der Knopf auf der Startseite fehlt.
pub const AUTHORIZE_URL: &str = "https://dsf.ndu.ac.at/IdentityServer/connect/authorize?client_id=ClassicWeb&scope=openid%20DSF%20email&response_mode=query&response_type=code&ui_locales=de&redirect_uri=https%3A%2F%2Fwebportal.ndu.ac.at%2Fscripts%2Fmgrqispi.dll%3FAPPNAME%3DCampusNet%26PRGNAME%3DLOGINCHECK%26ARGUMENTS%3D-N000000000000001%2Cids_mode%26ids_mode%3DY";

/// Sitzungsnummer von CampusNet, solange niemand angemeldet ist.
const ANONYMOUS_SESSION: &str = "-n000000000000001";

pub const PORTAL_HOST: &str = "webportal.ndu.ac.at";
pub const LOGIN_HOST: &str = "dsf.ndu.ac.at";

/// So oft füllt die App den Login hintereinander höchstens aus. Danach tippst du selbst
/// (z. B. weil das gespeicherte Passwort nicht mehr stimmt).
pub const MAX_AUTOFILL_ATTEMPTS: u32 = 2;
/// So oft darf die App innerhalb von [`AUTO_LOGIN_WINDOW`] automatisch „Anmelden“ klicken.
pub const MAX_AUTO_LOGINS: usize = 3;
pub const AUTO_LOGIN_WINDOW: Duration = Duration::from_secs(90);

const LOGIN_JS: &str = include_str!("../scripts/login.js");
const WELCOME_JS: &str = include_str!("../scripts/welcome.js");
const SESSION_JS: &str = include_str!("../scripts/session.js");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Login-Formular der NDU (IdentityServer, „Lokaler Login“).
    Login,
    /// Startseite des Webportals, nicht angemeldet.
    Welcome,
    /// Abmelden (CampusNet oder IdentityServer).
    Logout,
    /// Jede andere Seite des Webportals oder der NDU.
    Portal,
    /// Fremde Seite: öffnet im normalen Browser.
    External,
    /// about:, data:, blob: … – einfach laden lassen.
    Internal,
}

fn host(url: &Url) -> String {
    url.host_str().unwrap_or_default().to_ascii_lowercase()
}

fn query_value(url: &Url, key: &str) -> Option<String> {
    url.query_pairs()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.into_owned())
}

/// Darf diese Adresse in der App bleiben? NDU-Seiten ja, Microsoft-Login (falls die NDU
/// einmal darauf umstellt) auch, alles andere geht in den normalen Browser.
pub fn is_inside(url: &Url) -> bool {
    let h = host(url);
    let inside = |d: &str| h == d || h.ends_with(&format!(".{d}"));
    inside("ndu.ac.at") || inside("microsoftonline.com") || inside("login.live.com") || inside("msauth.net") || inside("msftauth.net")
}

pub fn classify(url: &Url) -> Page {
    match url.scheme() {
        "http" | "https" => {}
        _ => return Page::Internal,
    }
    if !is_inside(url) {
        return Page::External;
    }
    let h = host(url);
    let path = url.path().to_ascii_lowercase();

    if h == LOGIN_HOST {
        if path.contains("/account/logout") || path.contains("/connect/endsession") || path.contains("/account/loggedout") {
            return Page::Logout;
        }
        if path.ends_with("/account/login") || path.ends_with("/account/login/") {
            return Page::Login;
        }
        return Page::Portal;
    }

    if h == PORTAL_HOST {
        let prg = query_value(url, "PRGNAME").unwrap_or_default().to_ascii_uppercase();
        if prg == "LOGOUT" {
            return Page::Logout;
        }
        let args = query_value(url, "ARGUMENTS").unwrap_or_default().to_ascii_lowercase();
        // Nur die Startseite OHNE Anmeldung: CampusNet trägt die Sitzung in ARGUMENTS ein, nicht
        // angemeldet ist das immer -N000000000000001. Angemeldet zeigt dieselbe Seite eine echte
        // Sitzungsnummer – dort darf die App nicht wieder „Anmelden“ suchen.
        if prg == "EXTERNALPAGES" && args.starts_with(ANONYMOUS_SESSION) && args.contains("welcome") {
            return Page::Welcome;
        }
        // https://webportal.ndu.ac.at/ ohne Parameter leitet auf die Startseite.
        if url.query().is_none() && (path == "/" || path.is_empty()) {
            return Page::Welcome;
        }
    }
    Page::Portal
}

fn js_string(s: &str) -> String {
    serde_json::to_string(s).expect("String lässt sich immer als JSON schreiben")
}

/// `fill`: damit ausfüllen (oder `None`: nur zum Merken beobachten).
/// `have_saved`: Es sind Daten gespeichert (für den Hinweis, falls die NDU sie ablehnt).
pub fn login_script(fill: Option<&Credentials>, have_saved: bool) -> String {
    let creds = match fill {
        Some(c) => serde_json::json!({ "username": c.username, "password": c.password }).to_string(),
        None => "null".into(),
    };
    // Eigener Block: die Konstanten kollidieren nicht, falls das Skript zweimal auf derselben Seite landet.
    format!("{{\nconst NDU_CREDS = {creds};\nconst NDU_HAVE_SAVED = {have_saved};\n{LOGIN_JS}\n}}")
}

pub fn welcome_script() -> String {
    format!("{{\nconst NDU_AUTHORIZE_URL = {};\n{WELCOME_JS}\n}}", js_string(AUTHORIZE_URL))
}

pub fn session_script() -> String {
    format!("{{\nconst NDU_WELCOME_URL = {};\n{SESSION_JS}\n}}", js_string(WELCOME_URL))
}

/// Was die App gerade über den Login weiß.
#[derive(Debug, Default)]
pub struct LoginState {
    /// Wie oft der Login hintereinander automatisch ausgefüllt wurde.
    pub autofill_attempts: u32,
    /// Du hast dich selbst abgemeldet: Startseite nicht automatisch wieder anmelden.
    pub user_logged_out: bool,
    /// Wann die App zuletzt automatisch „Anmelden“ geklickt hat.
    pub auto_logins: Vec<Instant>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// Login ausfüllen (mit gespeicherten Daten) bzw. nur zum Merken beobachten (`false`).
    Login { autofill: bool },
    ClickAnmelden,
    CheckSession,
    Nothing,
}

impl LoginState {
    /// Entscheidet, was auf einer fertig geladenen Seite passieren soll.
    pub fn on_page_loaded(&mut self, page: Page, have_credentials: bool, now: Instant) -> Action {
        match page {
            Page::Login => {
                // Wer auf der Login-Seite steht, will angemeldet werden.
                self.user_logged_out = false;
                if have_credentials && self.autofill_attempts < MAX_AUTOFILL_ATTEMPTS {
                    self.autofill_attempts += 1;
                    Action::Login { autofill: true }
                } else {
                    Action::Login { autofill: false }
                }
            }
            Page::Welcome => {
                if self.user_logged_out {
                    return Action::Nothing;
                }
                self.auto_logins.retain(|t| now.duration_since(*t) < AUTO_LOGIN_WINDOW);
                if self.auto_logins.len() >= MAX_AUTO_LOGINS {
                    return Action::Nothing;
                }
                self.auto_logins.push(now);
                Action::ClickAnmelden
            }
            Page::Logout => {
                self.user_logged_out = true;
                Action::Nothing
            }
            Page::Portal => {
                // Angekommen: Login hat geklappt, Zähler zurück.
                self.autofill_attempts = 0;
                if self.user_logged_out {
                    Action::Nothing
                } else {
                    Action::CheckSession
                }
            }
            Page::External | Page::Internal => Action::Nothing,
        }
    }

    /// Navigation (auch Weiterleitungen) – nur fürs Erkennen von „Abmelden“.
    pub fn on_navigation(&mut self, page: Page) {
        if page == Page::Logout {
            self.user_logged_out = true;
        }
    }

    /// „Startseite“ / „Neu anmelden“ aus dem Menü: alles zurück auf Anfang.
    pub fn reset(&mut self) {
        *self = LoginState::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn erkennt_startseite() {
        assert_eq!(classify(&u(WELCOME_URL)), Page::Welcome);
        assert_eq!(classify(&u("https://webportal.ndu.ac.at/")), Page::Welcome);
        assert_eq!(
            classify(&u("https://WEBPORTAL.ndu.ac.at/scripts/mgrqispi.dll?appname=CampusNet&prgname=externalpages&arguments=-N000000000000001,-N000299,-AHomedeWelcome")),
            Page::Welcome
        );
    }

    #[test]
    fn angemeldete_startseite_ist_keine_anmeldeseite() {
        // Dieselbe Willkommensseite mit echter Sitzung: Du bist drin, nichts klicken.
        assert_eq!(
            classify(&u("https://webportal.ndu.ac.at/scripts/mgrqispi.dll?APPNAME=CampusNet&PRGNAME=EXTERNALPAGES&ARGUMENTS=-N599153518766254,-N000299,-AHomedeWelcome")),
            Page::Portal
        );
    }

    #[test]
    fn erkennt_login_aus_dem_screenshot() {
        let login = "https://dsf.ndu.ac.at/IdentityServer/Account/Login?ReturnUrl=%2FIdentityServer%2Fconnect%2Fauthorize%2Fcallback%3Fclient_id%3DClassicWeb%26scope%3Dopenid%2520DSF%2520email%26response_mode%3Dquery%26response_type%3Dcode%26ui_locales%3Dde%26redirect_uri%3Dhttps%253A%252F%252Fwebportal.ndu.ac.at%252Fscripts%252Fmgrqispi.dll%253FAPPNAME%253DCampusNet%2526PRGNAME%253DLOGINCHECK%2526ARGUMENTS%253D-N000000000000001,ids_mode%2526ids_mode%253DY";
        assert_eq!(classify(&u(login)), Page::Login);
    }

    #[test]
    fn authorize_url_entspricht_dem_echten_login() {
        // Der ReturnUrl aus dem Screenshot ist .../connect/authorize/callback?<dieselben Parameter>.
        let a = u(AUTHORIZE_URL);
        assert_eq!(a.host_str(), Some(LOGIN_HOST));
        assert_eq!(a.path(), "/IdentityServer/connect/authorize");
        let get = |k: &str| query_value(&a, k).unwrap();
        assert_eq!(get("client_id"), "ClassicWeb");
        assert_eq!(get("scope"), "openid DSF email");
        assert_eq!(get("response_type"), "code");
        assert_eq!(get("response_mode"), "query");
        assert_eq!(
            get("redirect_uri"),
            "https://webportal.ndu.ac.at/scripts/mgrqispi.dll?APPNAME=CampusNet&PRGNAME=LOGINCHECK&ARGUMENTS=-N000000000000001,ids_mode&ids_mode=Y"
        );
        assert_eq!(classify(&a), Page::Portal);
    }

    #[test]
    fn erkennt_abmelden() {
        assert_eq!(classify(&u("https://webportal.ndu.ac.at/scripts/mgrqispi.dll?APPNAME=CampusNet&PRGNAME=LOGOUT&ARGUMENTS=-N123,-N000000")), Page::Logout);
        assert_eq!(classify(&u("https://dsf.ndu.ac.at/IdentityServer/connect/endsession?id_token_hint=x")), Page::Logout);
        assert_eq!(classify(&u("https://dsf.ndu.ac.at/IdentityServer/Account/Logout?logoutId=x")), Page::Logout);
    }

    #[test]
    fn portal_seiten_und_fremde_seiten() {
        assert_eq!(classify(&u("https://webportal.ndu.ac.at/scripts/mgrqispi.dll?APPNAME=CampusNet&PRGNAME=MLSSTART&ARGUMENTS=-N599153518766254,-N000019,")), Page::Portal);
        assert_eq!(classify(&u("https://webportal.ndu.ac.at/scripts/mgrqispi.dll?APPNAME=CampusNet&PRGNAME=LOGINCHECK&ARGUMENTS=-N000000000000001,ids_mode&ids_mode=Y&code=abc")), Page::Portal);
        assert_eq!(classify(&u("https://www.ndu.ac.at/studium")), Page::Portal);
        assert_eq!(classify(&u("https://www.facebook.com/ndu.ac.at")), Page::External);
        assert_eq!(classify(&u("https://evil-ndu.ac.at.example.com/")), Page::External);
        assert_eq!(classify(&u("https://notndu.ac.at/")), Page::External);
        assert_eq!(classify(&u("about:blank")), Page::Internal);
        assert_eq!(classify(&u("blob:https://webportal.ndu.ac.at/1234")), Page::Internal);
    }

    #[test]
    fn login_nur_zweimal_automatisch() {
        let mut s = LoginState::default();
        let t = Instant::now();
        assert_eq!(s.on_page_loaded(Page::Login, true, t), Action::Login { autofill: true });
        assert_eq!(s.on_page_loaded(Page::Login, true, t), Action::Login { autofill: true });
        // Zweimal hintereinander wieder auf dem Login gelandet: Passwort stimmt wohl nicht mehr.
        assert_eq!(s.on_page_loaded(Page::Login, true, t), Action::Login { autofill: false });
        // Erfolgreich im Portal: Zähler zurück.
        assert_eq!(s.on_page_loaded(Page::Portal, true, t), Action::CheckSession);
        assert_eq!(s.on_page_loaded(Page::Login, true, t), Action::Login { autofill: true });
    }

    #[test]
    fn ohne_gespeicherte_daten_nur_merken() {
        let mut s = LoginState::default();
        assert_eq!(s.on_page_loaded(Page::Login, false, Instant::now()), Action::Login { autofill: false });
    }

    #[test]
    fn nach_abmelden_keine_automatische_anmeldung() {
        let mut s = LoginState::default();
        let t = Instant::now();
        s.on_navigation(classify(&u("https://webportal.ndu.ac.at/scripts/mgrqispi.dll?APPNAME=CampusNet&PRGNAME=LOGOUT&ARGUMENTS=-N1")));
        assert_eq!(s.on_page_loaded(Page::Welcome, true, t), Action::Nothing);
        assert_eq!(s.on_page_loaded(Page::Portal, true, t), Action::Nothing);
        // Selbst auf „Anmelden“ geklickt: dann wieder automatisch ausfüllen.
        assert_eq!(s.on_page_loaded(Page::Login, true, t), Action::Login { autofill: true });
        assert_eq!(s.on_page_loaded(Page::Welcome, true, t), Action::ClickAnmelden);
    }

    #[test]
    fn keine_endlosschleife_auf_der_startseite() {
        let mut s = LoginState::default();
        let t = Instant::now();
        for _ in 0..MAX_AUTO_LOGINS {
            assert_eq!(s.on_page_loaded(Page::Welcome, true, t), Action::ClickAnmelden);
        }
        assert_eq!(s.on_page_loaded(Page::Welcome, true, t), Action::Nothing);
        // Später darf es wieder.
        assert_eq!(s.on_page_loaded(Page::Welcome, true, t + AUTO_LOGIN_WINDOW + Duration::from_secs(1)), Action::ClickAnmelden);
    }

    #[test]
    fn skripte_maskieren_zugangsdaten() {
        let c = Credentials { username: "62600000".into(), password: "a\"b';</script>\\\n`${x}`".into() };
        let js = login_script(Some(&c), true);
        let first = js.lines().nth(1).unwrap();
        let json = first.trim_start_matches("const NDU_CREDS = ").trim_end_matches(';');
        let back: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(back["password"], c.password);
        assert_eq!(back["username"], c.username);
        assert!(js.contains("const NDU_HAVE_SAVED = true;"));
        assert!(login_script(None, false).starts_with("{\nconst NDU_CREDS = null;\nconst NDU_HAVE_SAVED = false;\n"));
        assert!(login_script(None, false).ends_with("\n}"));
        assert!(welcome_script().contains("connect/authorize"));
        assert!(session_script().contains("HomedeWelcome"));
    }
}
