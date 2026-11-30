//! NDU Portal – das Webportal der New Design University als eigene App, mit automatischem Login.

mod credentials;
mod portal;
mod settings;
mod updater;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

use tauri::menu::{CheckMenuItemBuilder, MenuBuilder, MenuEvent, MenuItemBuilder, SubmenuBuilder};
use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Manager, Runtime, Url, Webview, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;

use credentials::Credentials;
use portal::{Action, LoginState, Page};

const MAIN: &str = "main";
const ZOOM_STEPS: [f64; 9] = [0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75];

#[derive(Default)]
struct AppState {
    login: Mutex<LoginState>,
    zoom: Mutex<f64>,
    /// macOS meldet am Ende eines Downloads keinen Pfad: hier steht, wohin er ging.
    downloads: Mutex<HashMap<String, PathBuf>>,
    popups: AtomicU32,
    /// Gerade eingetippte Zugangsdaten. Landen erst in der App-Datei, wenn der Login geklappt hat
    /// (Portal-Seite geladen), damit ein vertipptes Passwort nie gespeichert wird.
    pending: Mutex<Option<Credentials>>,
}

fn state<R: Runtime>(app: &AppHandle<R>) -> tauri::State<'_, AppState> {
    app.state::<AppState>()
}

fn welcome_url() -> Url {
    Url::parse(portal::WELCOME_URL).expect("WELCOME_URL ist gültig")
}

/// Vom Login-Skript aufgerufen, wenn du deine Daten selbst eingibst und absendest.
/// Nur die NDU-Login-Seite darf das (siehe capabilities/ndu-login.json), und hier wird es
/// noch einmal geprüft. Gespeichert wird erst, wenn der Login geklappt hat.
#[tauri::command]
async fn save_credentials(webview: Webview, username: String, password: String) -> Result<(), String> {
    let url = webview.url().map_err(|e| e.to_string())?;
    if portal::classify(&url) != Page::Login {
        return Err("Zugangsdaten werden nur von der NDU-Login-Seite angenommen.".into());
    }
    let creds = Credentials { username: username.trim().to_string(), password };
    if creds.username.is_empty() || creds.password.is_empty() {
        return Err("leere Zugangsdaten".into());
    }
    *state(webview.app_handle()).pending.lock().unwrap() = Some(creds);
    Ok(())
}

/// Der Kasten auf der Login-Seite holt sich damit die gespeicherten Daten.
/// Nur die NDU-Login-Seite bekommt sie.
#[tauri::command]
async fn load_credentials(webview: Webview) -> Result<Option<Credentials>, String> {
    let url = webview.url().map_err(|e| e.to_string())?;
    if portal::classify(&url) != Page::Login {
        return Err("Zugangsdaten gibt es nur für die NDU-Login-Seite.".into());
    }
    Ok(credentials::load())
}

/// „Speichern“ im Kasten auf der Login-Seite: Daten sofort in der App speichern.
/// Auch das nimmt die App nur von der NDU-Login-Seite an.
#[tauri::command]
async fn store_credentials(webview: Webview, username: String, password: String) -> Result<(), String> {
    let url = webview.url().map_err(|e| e.to_string())?;
    if portal::classify(&url) != Page::Login {
        return Err("Zugangsdaten werden nur von der NDU-Login-Seite angenommen.".into());
    }
    credentials::save(&Credentials { username: username.trim().to_string(), password })
}

fn open_in_browser<R: Runtime>(app: &AppHandle<R>, url: &Url) {
    if let Err(e) = app.opener().open_url(url.as_str(), None::<&str>) {
        eprintln!("Konnte {url} nicht im Browser öffnen: {e}");
    }
}

fn eval<R: Runtime>(window: &WebviewWindow<R>, js: String) {
    if let Err(e) = window.eval(js) {
        eprintln!("Skript ließ sich nicht ausführen: {e}");
    }
}

fn on_page_loaded<R: Runtime>(window: &WebviewWindow<R>, url: &Url) {
    let page = portal::classify(url);
    let app = window.app_handle();
    match page {
        // Wieder auf dem Login gelandet: Das Eingetippte war falsch, also nicht merken.
        Page::Login => {
            state(app).pending.lock().unwrap().take();
        }
        // Im Webportal angekommen: Login hat geklappt, jetzt erst speichern.
        Page::Portal if url.host_str() == Some(portal::PORTAL_HOST) => {
            if let Some(creds) = state(app).pending.lock().unwrap().take() {
                if let Err(e) = credentials::save(&creds) {
                    eprintln!("Zugangsdaten ließen sich nicht speichern: {e}");
                }
            }
        }
        _ => {}
    }
    let action = {
        let app = window.app_handle();
        let st = state(app);
        let mut login = st.login.lock().unwrap();
        login.on_page_loaded(page)
    };
    match action {
        // Der Kasten kommt per initialization_script (scripts/login.js) und holt sich die Daten selbst.
        Action::ShowCredentials => {}
        Action::CheckSession => eval(window, portal::session_script()),
        Action::Nothing => {}
    }
}

fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let p = Path::new(name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Download");
    let ext = p.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    (1..1000)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|c| !c.exists())
        .unwrap_or(candidate)
}

fn on_download<R: Runtime>(webview: Webview<R>, event: DownloadEvent<'_>) -> bool {
    let app = webview.app_handle();
    match event {
        DownloadEvent::Requested { url, destination } => {
            let dir = dirs::download_dir().unwrap_or_else(std::env::temp_dir);
            let name = destination
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|n| !n.is_empty())
                .map(str::to_string)
                .or_else(|| url.path_segments().and_then(|mut s| s.next_back()).filter(|s| !s.is_empty()).map(str::to_string))
                .unwrap_or_else(|| "NDU-Download".into());
            *destination = unique_path(&dir, &name);
            state(app).downloads.lock().unwrap().insert(url.to_string(), destination.clone());
            true
        }
        DownloadEvent::Finished { url, path, success } => {
            let remembered = state(app).downloads.lock().unwrap().remove(url.as_str());
            if success {
                if let Some(p) = path.or(remembered) {
                    let _ = app.opener().open_path(p.to_string_lossy(), None::<&str>);
                }
            }
            true
        }
        _ => true,
    }
}

fn build_window<R: Runtime>(app: &AppHandle<R>, label: &str, url: Url) -> tauri::Result<WebviewWindow<R>> {
    let is_main = label == MAIN;
    let nav_app = app.clone();
    let popup_app = app.clone();

    let mut builder = WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
        .title(format!(
            "NDU Portal {}{}",
            app.package_info().version,
            if settings::load(&settings_path(app)).plain { " – ohne App-Zusätze" } else { "" }
        ))
        .inner_size(1280.0, 860.0)
        .min_inner_size(760.0, 520.0)
        // Sonst fängt Tauri Drag & Drop ab, und Datei-Uploads per Ziehen gehen nicht.
        .disable_drag_drop_handler()
        .on_navigation(move |url| match portal::classify(url) {
            Page::External => {
                open_in_browser(&nav_app, url);
                false
            }
            page => {
                if is_main {
                    state(&nav_app).login.lock().unwrap().on_navigation(page);
                }
                true
            }
        })
        .on_new_window(move |url, _features| match portal::classify(&url) {
            Page::External => {
                open_in_browser(&popup_app, &url);
                NewWindowResponse::Deny
            }
            Page::Internal => NewWindowResponse::Allow,
            _ => {
                let n = state(&popup_app).popups.fetch_add(1, Ordering::Relaxed) + 1;
                if let Err(e) = build_window(&popup_app, &format!("popup-{n}"), url) {
                    eprintln!("Fenster ließ sich nicht öffnen: {e}");
                }
                NewWindowResponse::Deny
            }
        })
        .on_download(on_download);

    // „Ohne App-Zusätze“ (Portal-Menü): keine eigenen Skripte in den NDU-Seiten – wie ein Browser.
    let plain = settings::load(&settings_path(app)).plain;
    if !plain {
        builder = builder.initialization_script(portal::DARK_JS).initialization_script(portal::LOGIN_JS);
    }

    if is_main {
        builder = builder.on_page_load(|window, payload| {
            if payload.event() == PageLoadEvent::Finished {
                on_page_loaded(&window, payload.url());
            }
        });
    } else {
        builder = builder.inner_size(1100.0, 800.0);
    }

    // WKWebView meldet sich ohne „Safari“ – manche Seiten mögen das nicht.
    #[cfg(target_os = "macos")]
    {
        builder = builder.user_agent(
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Safari/605.1.15",
        );
    }

    builder.build()
}

fn focused_window<R: Runtime>(app: &AppHandle<R>) -> Option<WebviewWindow<R>> {
    app.webview_windows()
        .into_values()
        .find(|w| w.is_focused().unwrap_or(false))
        .or_else(|| app.get_webview_window(MAIN))
}

fn go_home<R: Runtime>(app: &AppHandle<R>) {
    state(app).login.lock().unwrap().reset();
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.navigate(welcome_url());
        let _ = w.set_focus();
    }
}

fn forget_login<R: Runtime>(app: &AppHandle<R>) {
    if let Err(e) = credentials::delete() {
        eprintln!("Zugangsdaten ließen sich nicht löschen: {e}");
    }
    {
        let st = state(app);
        let mut login = st.login.lock().unwrap();
        login.reset();
        login.user_logged_out = true;
    }
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.clear_all_browsing_data();
        let _ = w.navigate(welcome_url());
    }
}

fn set_zoom<R: Runtime>(app: &AppHandle<R>, step: i32) {
    let st = state(app);
    let mut zoom = st.zoom.lock().unwrap();
    let current = if *zoom == 0.0 { 1.0 } else { *zoom };
    let idx = ZOOM_STEPS.iter().position(|z| (*z - current).abs() < 0.001).unwrap_or(4) as i32;
    let next = if step == 0 { 1.0 } else { ZOOM_STEPS[(idx + step).clamp(0, ZOOM_STEPS.len() as i32 - 1) as usize] };
    *zoom = next;
    for w in app.webview_windows().values() {
        let _ = w.set_zoom(next);
    }
}

fn info<R: Runtime>(app: &AppHandle<R>, text: impl Into<String>, kind: MessageDialogKind) {
    app.dialog().message(text).title("NDU Portal").kind(kind).show(|_| {});
}

/// Sucht nach einer neuen Version. `interactive`: aus dem Menü (sagt auch „schon aktuell“ und
/// Fehler); beim Start still, außer es gibt wirklich ein Update.
fn check_for_updates<R: Runtime>(app: &AppHandle<R>, interactive: bool) {
    let app = app.clone();
    std::thread::spawn(move || {
        let current = app.package_info().version.to_string();
        let manifest = match updater::fetch_manifest(updater::MANIFEST_URL) {
            Ok(m) => m,
            Err(e) => {
                if interactive {
                    info(&app, format!("Update-Prüfung fehlgeschlagen: {e}"), MessageDialogKind::Warning);
                }
                return;
            }
        };
        if !updater::is_newer(&manifest.version, &current) {
            if interactive {
                info(&app, format!("Du hast die neueste Version ({current})."), MessageDialogKind::Info);
            }
            return;
        }
        let Some(asset) = updater::platform_asset(&manifest).cloned() else {
            // Kein Paket für dieses System: Release-Seite öffnen.
            if interactive {
                if let Ok(url) = Url::parse(updater::RELEASE_PAGE) {
                    open_in_browser(&app, &url);
                }
            }
            return;
        };
        let new_version = manifest.version.clone();
        let app2 = app.clone();
        app.dialog()
            .message(format!(
                "Version {new_version} ist da (du hast {current}).\n\nDie App lädt das Update, installiert es und startet neu. Dauert ein paar Sekunden."
            ))
            .title("Update verfügbar")
            .kind(MessageDialogKind::Info)
            .buttons(MessageDialogButtons::OkCancelCustom("Jetzt aktualisieren".into(), "Später".into()))
            .show(move |ok| {
                if ok {
                    std::thread::spawn(move || install_update(&app2, &asset));
                }
            });
    });
}

fn install_update<R: Runtime>(app: &AppHandle<R>, asset: &updater::Asset) {
    let result = updater::download_verified(asset, &updater::work_dir()).and_then(|file| updater::install(&file));
    match result {
        Ok(()) => app.exit(0),
        Err(e) => info(
            app,
            format!("Update fehlgeschlagen: {e}\n\nDu kannst die neue Version auch selbst laden: {}", updater::RELEASE_PAGE),
            MessageDialogKind::Error,
        ),
    }
}

fn on_menu<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    let window = focused_window(app);
    match event.id().as_ref() {
        "home" => go_home(app),
        "reload" => {
            if let Some(w) = window {
                eval(&w, "location.reload()".into());
            }
        }
        "back" => {
            if let Some(w) = window {
                eval(&w, "history.back()".into());
            }
        }
        "forward" => {
            if let Some(w) = window {
                eval(&w, "history.forward()".into());
            }
        }
        "browser" => {
            if let Some(url) = window.and_then(|w| w.url().ok()) {
                open_in_browser(app, &url);
            }
        }
        "forget" => forget_login(app),
        "plain" => {
            let path = settings_path(app);
            let mut s = settings::load(&path);
            s.plain = !s.plain;
            if let Err(e) = settings::save(&path, &s) {
                eprintln!("Einstellung ließ sich nicht speichern: {e}");
                return;
            }
            // Skripte hängen am Fenster: Neustart, damit es sofort gilt.
            app.restart();
        }
        "update" => check_for_updates(app, true),
        "zoom_in" => set_zoom(app, 1),
        "zoom_out" => set_zoom(app, -1),
        "zoom_reset" => set_zoom(app, 0),
        id => {
            if let Some(appearance) = settings::Appearance::from_menu_id(id) {
                set_appearance(app, appearance);
            }
        }
    }
}

fn settings_path<R: Runtime>(app: &AppHandle<R>) -> PathBuf {
    app.path()
        .app_config_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("ndu-portal"))
        .join("settings.json")
}

/// Hell / Dunkel / Wie System: gilt sofort für Fenster und Seiten (die NDU-Seiten folgen über
/// prefers-color-scheme, siehe scripts/dark.js) und wird gespeichert.
fn set_appearance<R: Runtime>(app: &AppHandle<R>, appearance: settings::Appearance) {
    app.set_theme(appearance.theme());
    let path = settings_path(app);
    let mut s = settings::load(&path);
    s.appearance = appearance;
    if let Err(e) = settings::save(&path, &s) {
        eprintln!("Einstellung ließ sich nicht speichern: {e}");
    }
    // Häkchen im Menü: genau eins.
    if let Some(view) = app.menu().and_then(|m| m.get("view")).and_then(|k| k.as_submenu().cloned()) {
        for a in [settings::Appearance::System, settings::Appearance::Light, settings::Appearance::Dark] {
            if let Some(item) = view.get(a.menu_id()).and_then(|k| k.as_check_menuitem().cloned()) {
                let _ = item.set_checked(a == appearance);
            }
        }
    }
}

fn build_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<tauri::menu::Menu<R>> {
    let item = |id: &str, text: &str, accel: &str| MenuItemBuilder::with_id(id, text).accelerator(accel).build(app);

    let portal_menu = SubmenuBuilder::new(app, "Portal")
        .item(&item("home", "Startseite", "CmdOrCtrl+Shift+H")?)
        .item(&item("reload", "Neu laden", "CmdOrCtrl+R")?)
        .item(&item("back", "Zurück", "CmdOrCtrl+[")?)
        .item(&item("forward", "Vorwärts", "CmdOrCtrl+]")?)
        .separator()
        .item(&item("browser", "Im Browser öffnen", "CmdOrCtrl+Shift+O")?)
        .separator()
        .item(&MenuItemBuilder::with_id("update", "Nach Updates suchen …").build(app)?)
        .item(
            &CheckMenuItemBuilder::with_id("plain", "Ohne App-Zusätze (zum Testen, startet neu)")
                .checked(settings::load(&settings_path(app)).plain)
                .build(app)?,
        )
        .separator()
        .item(&MenuItemBuilder::with_id("forget", "Abmelden und Zugangsdaten vergessen").build(app)?)
        .build()?;

    let edit_menu = SubmenuBuilder::new(app, "Bearbeiten")
        .undo_with_text("Widerrufen")
        .redo_with_text("Wiederholen")
        .separator()
        .cut_with_text("Ausschneiden")
        .copy_with_text("Kopieren")
        .paste_with_text("Einsetzen")
        .select_all_with_text("Alles auswählen")
        .build()?;

    let current = settings::load(&settings_path(app)).appearance;
    let appearance = |a: settings::Appearance, text: &str| {
        CheckMenuItemBuilder::with_id(a.menu_id(), text).checked(a == current).build(app)
    };
    let view_menu = SubmenuBuilder::with_id(app, "view", "Darstellung")
        .item(&appearance(settings::Appearance::System, "Wie System")?)
        .item(&appearance(settings::Appearance::Light, "Hell")?)
        .item(&appearance(settings::Appearance::Dark, "Dunkel")?)
        .separator()
        .item(&item("zoom_in", "Vergrößern", "CmdOrCtrl+=")?)
        .item(&item("zoom_out", "Verkleinern", "CmdOrCtrl+-")?)
        .item(&item("zoom_reset", "Originalgröße", "CmdOrCtrl+0")?)
        .separator()
        .fullscreen_with_text("Vollbild")
        .build()?;

    let window_menu = SubmenuBuilder::new(app, "Fenster")
        .minimize_with_text("Im Dock ablegen")
        .maximize_with_text("Zoomen")
        .separator()
        .close_window_with_text("Fenster schließen")
        .build()?;

    #[allow(unused_mut)]
    let mut menu = MenuBuilder::new(app);

    #[cfg(target_os = "macos")]
    {
        let app_menu = SubmenuBuilder::new(app, "NDU Portal")
            .about_with_text("Über NDU Portal", None)
            .separator()
            .services_with_text("Dienste")
            .separator()
            .hide_with_text("NDU Portal ausblenden")
            .hide_others_with_text("Andere ausblenden")
            .show_all_with_text("Alle einblenden")
            .separator()
            .quit_with_text("NDU Portal beenden")
            .build()?;
        menu = menu.item(&app_menu);
    }

    menu.item(&portal_menu).item(&edit_menu).item(&view_menu).item(&window_menu).build()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    if std::env::args().any(|a| a == "--version") {
        println!("NDU Portal {}", context.package_info().version);
        return;
    }
    tauri::Builder::default()
        // Muss als erstes Plugin kommen: zweiter Start holt nur das offene Fenster nach vorn.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window(MAIN) {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_filter(|label| label == MAIN)
                .build(),
        )
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![save_credentials, store_credentials, load_credentials])
        .menu(|app| build_menu(app))
        .on_menu_event(on_menu)
        .setup(|app| {
            updater::cleanup();
            app.handle().set_theme(settings::load(&settings_path(app.handle())).appearance.theme());
            build_window(app.handle(), MAIN, welcome_url())?;
            // Kurz nach dem Start still nach Updates schauen.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(4));
                check_for_updates(&handle, false);
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            // Mac: Fenster schließen blendet nur aus (wie bei Mail & Co.). Ein Klick aufs Dock-Icon
            // holt es zurück, angemeldet. Beenden mit ⌘Q.
            if cfg!(target_os = "macos") && window.label() == MAIN {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(context)
        .expect("NDU Portal ließ sich nicht starten")
        .run(|_app, _event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                if let Some(w) = _app.get_webview_window(MAIN) {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
        });
}
