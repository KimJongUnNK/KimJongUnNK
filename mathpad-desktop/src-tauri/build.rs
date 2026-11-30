//! Baut vor dem Kompilieren `../dist/index.html` aus der rohen `MathPad-II.html`.
//!
//! Quelle (erste, die existiert):
//!   1. Umgebungsvariable `MATHPAD_HTML` (Pfad zu einer HTML-Datei)
//!   2. `../src/MathPad-II.html`  (die Datei, so wie sie aus dem Download kommt)
//!   3. `../src/index.html`       (alte, schon per PowerShell gepatchte Version)

#[path = "src/html_patch.rs"]
mod html_patch;

use std::{env, fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    println!("cargo:rerun-if-env-changed=MATHPAD_HTML");
    println!("cargo:rerun-if-changed=src/html_patch.rs");
    println!("cargo:rerun-if-changed=inject/desktop-fix.html");

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(p) = env::var_os("MATHPAD_HTML") {
        let p = PathBuf::from(p);
        candidates.push(if p.is_absolute() { p } else { env::current_dir().unwrap().join(p) });
    }
    candidates.push(root.join("src/MathPad-II.html"));
    candidates.push(root.join("src/index.html"));
    for c in &candidates {
        println!("cargo:rerun-if-changed={}", c.display());
    }

    let Some(src) = candidates.iter().find(|p| p.is_file()) else {
        panic!(
            "\n\nMathPad-II.html fehlt.\nLeg die Datei nach mathpad-desktop/src/MathPad-II.html \
             (oder setz MATHPAD_HTML=/pfad/zur/datei.html) und bau nochmal.\n\n"
        );
    };
    let raw = fs::read_to_string(src).unwrap_or_else(|e| panic!("{} nicht lesbar: {e}", src.display()));
    let out = html_patch::apply(&raw);

    let dist = root.join("dist");
    fs::create_dir_all(&dist).unwrap();
    let target = dist.join("index.html");
    // Nur schreiben, wenn sich etwas ändert, damit Cargo nicht ständig neu baut.
    if fs::read_to_string(&target).ok().as_deref() != Some(out.as_str()) {
        fs::write(&target, out).unwrap();
    }

    tauri_build::build()
}
