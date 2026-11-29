#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! MathPad II: Desktop-Hülle für den CAS-Grafikrechner (macOS + Windows).
//!
//! Das Fenster sitzt standardmäßig am rechten Bildschirmrand über die volle Höhe des
//! Arbeitsbereichs (ohne Taskleiste bzw. Menüleiste/Dock) und merkt sich Position und Größe.

#[cfg(test)]
mod html_patch;

use std::{fs, path::PathBuf};
use tauri::{LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const TITLE: &str = "MathPad II";
const MIN_W: f64 = 260.0;
const MIN_H: f64 = 380.0;

// ---------------------------------------------------------------------------------------------
// Windows: nur eine Instanz. Ein zweiter Start (z. B. über die Rechner-Taste) holt das vorhandene
// Fenster nach vorne und beendet sich. Auf dem Mac erledigt das LaunchServices von selbst.
// ---------------------------------------------------------------------------------------------
#[cfg(windows)]
mod single_instance {
    use std::ptr::null_mut;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attrs: *mut core::ffi::c_void, initial_owner: i32, name: *const u16) -> isize;
        fn GetLastError() -> u32;
        fn GetCurrentThreadId() -> u32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
        fn IsIconic(hwnd: isize) -> i32;
        fn ShowWindow(hwnd: isize, cmd_show: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn BringWindowToTop(hwnd: isize) -> i32;
        fn AllowSetForegroundWindow(process_id: u32) -> i32;
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(hwnd: isize, process_id: *mut u32) -> u32;
        fn AttachThreadInput(id_attach: u32, id_attach_to: u32, attach: i32) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// `true`, wenn schon eine Instanz läuft (die dann nach vorne geholt wurde).
    pub fn focus_existing() -> bool {
        unsafe {
            let name = wide("Local\\MathPadII_SingleInstance");
            let handle = CreateMutexW(null_mut(), 0, name.as_ptr());
            if handle == 0 || GetLastError() != 183 {
                return false;
            }
            let title = wide(super::TITLE);
            let hwnd = FindWindowW(null_mut(), title.as_ptr());
            if hwnd != 0 {
                let _ = AllowSetForegroundWindow(0xFFFF_FFFF);
                let fg = GetForegroundWindow();
                let fg_tid = if fg != 0 { GetWindowThreadProcessId(fg, null_mut()) } else { 0 };
                let cur_tid = GetCurrentThreadId();
                let attached = fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, 1) != 0;
                let _ = ShowWindow(hwnd, if IsIconic(hwnd) != 0 { 9 } else { 5 });
                let _ = BringWindowToTop(hwnd);
                let _ = SetForegroundWindow(hwnd);
                if attached {
                    let _ = AttachThreadInput(cur_tid, fg_tid, 0);
                }
            }
            true
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Fenstergeometrie
// ---------------------------------------------------------------------------------------------

/// Logisches Rechteck (x, y, Breite, Höhe).
type Rect = (f64, f64, f64, f64);

/// Arbeitsbereich des Monitors, auf dem das Fenster liegt (sonst Hauptmonitor), in logischen
/// Pixeln. Windows: ohne Taskleiste. macOS: ohne Menüleiste und Dock.
fn work_area(m: Option<tauri::Monitor>) -> (Rect, f64) {
    if let Some(m) = m {
        let sf = m.scale_factor();
        let wa = m.work_area();
        if wa.size.width > 0 && wa.size.height > 0 {
            return (
                (
                    wa.position.x as f64 / sf,
                    wa.position.y as f64 / sf,
                    wa.size.width as f64 / sf,
                    wa.size.height as f64 / sf,
                ),
                sf,
            );
        }
        return ((0.0, 0.0, m.size().width as f64 / sf, m.size().height as f64 / sf), sf);
    }
    ((0.0, 0.0, 1920.0, 1032.0), 1.0)
}

/// Startgeometrie ohne gespeicherte Werte: rechter Rand, volle Höhe, ~21 % der Breite.
fn default_geometry((wx, wy, ww, wh): Rect) -> Rect {
    let w = (ww * 0.21).round().clamp(360.0, 460.0).min(ww);
    (wx + ww - w, wy, w, (wh - 7.0).max(420.0_f64.min(wh)))
}

/// Gespeicherte Geometrie nur übernehmen, wenn das Fenster noch sichtbar auf dem Arbeitsbereich
/// landet (Monitor abgesteckt, Auflösung geändert …).
fn sane_saved((x, y, w, h): Rect, (wx, wy, ww, wh): Rect) -> Option<Rect> {
    let w = w.clamp(MIN_W, ww.max(MIN_W));
    let h = h.clamp(MIN_H, wh.max(MIN_H));
    let visible_x = x + w > wx + 80.0 && x < wx + ww - 80.0;
    let visible_y = y >= wy - 50.0 && y < wy + wh - 60.0;
    (visible_x && visible_y).then_some((x, y, w, h))
}

/// Größe für `fit_edges`: das Gerät füllt die Höhe, die Breite folgt dem Seitenverhältnis.
fn fitted_size(dev_w: f64, dev_h: f64, title_h: f64, inner_h: f64, (_, _, ww, wh): Rect) -> (f64, f64) {
    let ih = inner_h.min(wh);
    let avail_h = (ih - title_h).max(280.0);
    let scale = (avail_h / dev_h).min((ww - 16.0) / dev_w).max(0.35);
    ((dev_w * scale).round(), (dev_h * scale + title_h).round())
}

// ---------------------------------------------------------------------------------------------
// Fensterposition speichern
// ---------------------------------------------------------------------------------------------

/// Windows: `%LOCALAPPDATA%\MathPadII\window.cfg` (wie bisher, damit nichts verloren geht).
/// macOS: `~/Library/Application Support/MathPadII/window.cfg`.
fn cfg_path() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"));
    #[cfg(not(any(windows, target_os = "macos")))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    base.map(|b| b.join("MathPadII").join("window.cfg"))
}

fn parse_cfg(txt: &str) -> Option<Rect> {
    let v: Vec<f64> = txt.trim().split(',').filter_map(|s| s.trim().parse().ok()).collect();
    (v.len() == 4 && v.iter().all(|n| n.is_finite()) && v[2] >= MIN_W && v[3] >= MIN_H).then(|| (v[0], v[1], v[2], v[3]))
}

fn load_win() -> Option<Rect> {
    parse_cfg(&fs::read_to_string(cfg_path()?).ok()?)
}

fn save_win(win: &tauri::Window) {
    if win.is_minimized().unwrap_or(false) || win.is_maximized().unwrap_or(false) || win.is_fullscreen().unwrap_or(false) {
        return;
    }
    let Ok(sf) = win.scale_factor() else { return };
    let (Ok(inner), Ok(pos)) = (win.inner_size(), win.outer_position()) else { return };
    let sz = inner.to_logical::<f64>(sf);
    let pt = pos.to_logical::<f64>(sf);
    if sz.width >= MIN_W && sz.height >= MIN_H {
        if let Some(p) = cfg_path() {
            if let Some(dir) = p.parent() {
                let _ = fs::create_dir_all(dir);
            }
            let _ = fs::write(p, format!("{:.1},{:.1},{:.1},{:.1}", pt.x, pt.y, sz.width, sz.height));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Befehl aus der Oberfläche: Fenster randbündig an das Gerät anpassen
// ---------------------------------------------------------------------------------------------

#[tauri::command]
fn fit_edges(app: tauri::AppHandle, dev_w: f64, dev_h: f64, title_h: f64, snap_right: bool) {
    let Some(win) = app.get_webview_window("main") else { return };
    if win.is_maximized().unwrap_or(false) || win.is_minimized().unwrap_or(false) || win.is_fullscreen().unwrap_or(false) {
        return;
    }
    if !(dev_w > 0.0 && dev_h > 0.0 && title_h >= 0.0) {
        return;
    }
    let monitor = win.current_monitor().ok().flatten().or_else(|| win.primary_monitor().ok().flatten());
    let (area, _) = work_area(monitor);
    let sf = win.scale_factor().unwrap_or(1.0);
    let Ok(inner) = win.inner_size() else { return };
    let (new_w, new_h) = fitted_size(dev_w, dev_h, title_h, inner.height as f64 / sf, area);

    let _ = win.set_size(LogicalSize::new(new_w, new_h));

    if let (Ok(in_sz), Ok(out_sz), Ok(pos)) = (win.inner_size(), win.outer_size(), win.outer_position()) {
        let (wx, _, ww, _) = area;
        let bx = ((out_sz.width as f64 - in_sz.width as f64) / sf / 2.0).max(0.0);
        let cur_x = pos.x as f64 / sf;
        let cur_right = cur_x + new_w + bx;
        if snap_right || (wx + ww - cur_right).abs() < 90.0 {
            let _ = win.set_position(LogicalPosition::new((wx + ww - new_w - bx).round(), (pos.y as f64 / sf).round()));
        }
    }
}

fn main() {
    let context = tauri::generate_context!();
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("{TITLE} {}", context.package_info().version);
        return;
    }

    #[cfg(windows)]
    {
        if single_instance::focus_existing() {
            return;
        }
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--disable-background-networking --disable-component-update --disable-default-apps --disable-sync --metrics-recording-only --no-first-run",
        );
    }

    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![fit_edges])
        .on_window_event(|win, ev| {
            if matches!(ev, WindowEvent::Resized(_) | WindowEvent::Moved(_)) {
                save_win(win);
            }
        })
        .setup(|app| {
            let (area, sf) = work_area(app.primary_monitor().ok().flatten());
            let saved = load_win().and_then(|r| sane_saved(r, area));
            let (init_x, init_y, init_w, init_h) = saved.unwrap_or_else(|| default_geometry(area));

            let win = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title(TITLE)
                .inner_size(init_w, init_h)
                .min_inner_size(MIN_W, MIN_H)
                .position(init_x, init_y)
                .resizable(true)
                .background_color(tauri::window::Color(17, 17, 17, 255))
                .on_navigation(|u| {
                    matches!(u.scheme(), "tauri" | "about" | "data" | "blob")
                        || matches!(u.host_str(), Some("tauri.localhost") | Some("localhost"))
                })
                .build()?;

            if saved.is_none() {
                // Fensterrahmen herausrechnen, damit das Fenster exakt am Rand und auf voller Höhe sitzt.
                if let (Ok(inner), Ok(outer)) = (win.inner_size(), win.outer_size()) {
                    let (wx, wy, ww, wh) = area;
                    let bx = ((outer.width as f64 - inner.width as f64) / sf / 2.0).max(0.0);
                    let by = ((outer.height as f64 - inner.height as f64) / sf).max(0.0);
                    let _ = win.set_size(LogicalSize::new(init_w, (wh - by).max(MIN_H)));
                    let _ = win.set_position(LogicalPosition::new(wx + ww - init_w - bx, wy));
                }
            }
            Ok(())
        })
        .build(context)
        .expect("Fehler beim Starten");

    app.run(|_app, _event| {
        // Mac: Klick aufs Dock-Symbol holt ein minimiertes Fenster zurück.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = _event {
            if let Some(w) = _app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULLHD: Rect = (0.0, 0.0, 1920.0, 1032.0);
    // MacBook Air 13": 1470×956 logisch, Menüleiste 37 px, Dock unten 68 px.
    const MAC: Rect = (0.0, 37.0, 1470.0, 851.0);

    #[test]
    fn startposition_rechter_rand_volle_hoehe() {
        let (x, y, w, h) = default_geometry(FULLHD);
        assert_eq!(w, 403.0);
        assert_eq!(x + w, 1920.0);
        assert_eq!(y, 0.0);
        assert_eq!(h, 1025.0);

        let (x, y, w, h) = default_geometry(MAC);
        assert_eq!(w, 360.0);
        assert_eq!(x + w, 1470.0);
        assert_eq!(y, 37.0, "unter der Menüleiste");
        assert!(y + h <= 37.0 + 851.0, "nicht hinter dem Dock");
    }

    #[test]
    fn kleiner_bildschirm() {
        let (x, _, w, h) = default_geometry((0.0, 0.0, 300.0, 400.0));
        assert!(w <= 300.0 && x >= 0.0);
        assert!(h <= 400.0);
    }

    #[test]
    fn gespeicherte_position() {
        assert_eq!(sane_saved((1500.0, 0.0, 400.0, 1000.0), FULLHD), Some((1500.0, 0.0, 400.0, 1000.0)));
        // Monitor weg: Fenster läge rechts außerhalb.
        assert_eq!(sane_saved((3500.0, 0.0, 400.0, 1000.0), FULLHD), None);
        assert_eq!(sane_saved((-1000.0, 0.0, 400.0, 1000.0), FULLHD), None);
        assert_eq!(sane_saved((100.0, 2000.0, 400.0, 1000.0), FULLHD), None);
        // Zu hoch für den Mac-Bildschirm: wird gekürzt.
        assert_eq!(sane_saved((1000.0, 37.0, 400.0, 1200.0), MAC), Some((1000.0, 37.0, 400.0, 851.0)));
    }

    #[test]
    fn cfg_lesen() {
        assert_eq!(parse_cfg("1517.0,0.0,403.0,1025.0\n"), Some((1517.0, 0.0, 403.0, 1025.0)));
        assert_eq!(parse_cfg("1,2,3"), None);
        assert_eq!(parse_cfg("1,2,100,1000"), None, "zu schmal");
        assert_eq!(parse_cfg("NaN,2,400,1000"), None);
        assert_eq!(parse_cfg(""), None);
    }

    #[test]
    fn cfg_pfad() {
        let p = cfg_path().expect("Pfad");
        assert!(p.ends_with("MathPadII/window.cfg") || p.ends_with("MathPadII\\window.cfg"));
        #[cfg(target_os = "macos")]
        assert!(p.to_string_lossy().contains("Library/Application Support"));
    }

    #[test]
    fn einpassen() {
        // Gerät 360×680, Titelleiste 38, Fenster innen 1000 hoch.
        let (w, h) = fitted_size(360.0, 680.0, 38.0, 1000.0, FULLHD);
        assert_eq!(h, 1000.0);
        assert_eq!(w, (360.0_f64 * (962.0 / 680.0)).round());
        // Nie größer als der Arbeitsbereich.
        let (_, h) = fitted_size(360.0, 680.0, 38.0, 5000.0, MAC);
        assert!(h <= 851.0 + 0.5);
        // Winziges Fenster: Mindestmaßstab greift.
        let (w, _) = fitted_size(360.0, 680.0, 38.0, 10.0, FULLHD);
        assert!(w >= 126.0);
    }
}
