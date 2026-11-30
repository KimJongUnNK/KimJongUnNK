//! Macht aus der rohen `MathPad-II.html` die Desktop-Version.
//!
//! Früher lief das als PowerShell (`apply-all-patches.ps1`) und damit nur auf Windows. Jetzt
//! erledigt es `build.rs` bei jedem `cargo build`, auf Mac und Windows gleich. Jeder Patch ist
//! idempotent: Eine schon gepatchte Datei geht unverändert durch, der Desktop-Block am Ende wird
//! jedes Mal frisch ersetzt.
//!
//! Die Datei wird sowohl von `build.rs` (per `#[path]`) als auch von den Tests der App eingebunden.

use regex::Regex;

/// Block, der vor `</body>` landet: randbündiges Fenster + deutsches `^` (Dead-Key).
pub const DESKTOP_FIX: &str = include_str!("../inject/desktop-fix.html");

/// Marker alter und aktueller Desktop-Blöcke; alles dazwischen wird vor dem Einfügen entfernt.
const MARKERS: [&str; 3] = ["MP-DESKTOP-FIX", "MP-EDGE-FIT", "MP-CARET-FIX"];

fn contains_ci(hay: &str, pattern: &str) -> bool {
    Regex::new(&format!("(?i){pattern}")).expect("Regex").is_match(hay)
}

fn re_replace(h: &str, pattern: &str, rep: &str) -> String {
    Regex::new(pattern).expect("Regex").replace_all(h, rep).into_owned()
}

/// 1a: `ans` (letztes Ergebnis) wird vor dem Rechnen eingesetzt; `+ − × ÷ ^` in leerer Zeile
/// beginnt mit `ans`, und `ans` steht auch im Grafikmodus als Zahl bereit.
fn patch_ans(h: String) -> String {
    if contains_ci(&h, "function resolveAns") {
        return h;
    }
    h.replace(
        "  function evalFull(n, ctx) { return simp(red(n, ctx), ctx); }",
        "  function resolveAns(ast, env) {\n    let used = false;\n    C.walk(ast, x => { if (x.type === 'sym' && x.name === 'ans') used = true; });\n    if (!used) return ast;\n    if (!env || !env.ans) throw ME('Undefined Ans');\n    return C.substitute(ast, 'ans', env.ans);\n  }\n  function evalFull(n, ctx) { return simp(red(resolveAns(n, ctx && ctx.env), ctx), ctx); }",
    )
    .replace(
        "  function evaluate(input, env) {\n    if (input.type === 'store') {",
        "  function evaluate(input, env) {\n    input = resolveAns(input, env);\n    if (input.type === 'store') {",
    )
    .replace(
        "      if (k === 'ESC') return true;\n      return false;\n    },",
        "      if (k === 'ESC') return true;\n      if (this.ed.isEmpty() && this.editIdx === this.entries.length && App.env.ans && ['+', '−', '×', '÷', '^'].indexOf(k) >= 0) {\n        this.ed.nm('ans');\n      }\n      return false;\n    },\n    insert(act) {\n      if (act.t === 'ch' && this.ed.isEmpty() && this.editIdx === this.entries.length && App.env.ans && ['+', '*', '×', '/', '÷', '^'].indexOf(act.v) >= 0) {\n        this.ed.nm('ans');\n      }\n      return false;\n    },",
    )
    .replace(
        "    return out;\n  }\n  MP.numericVars = numericVars;",
        "    if (App.env.ans) {\n      try {\n        const v = NUM.compile(App.env.ans, [], { angle: 'rad', values: {} })();\n        if (isFinite(v)) out.ans = v;\n      } catch (e) { /* nicht numerisch */ }\n    }\n    return out;\n  }\n  MP.numericVars = numericVars;",
    )
}

/// 1b: Zoom, Einstellungen und Tastatur sofort speichern, auch beim Schließen.
fn patch_save(h: String) -> String {
    if contains_ci(&h, "beforeunload") {
        return h;
    }
    h.replace("setTimeout(saveNow, 300);", "saveNow();")
        .replace("zoom: App.zoom, kbTab: App.kbTab,", "zoom: App.zoom, kb: App.kb, kbTab: App.kbTab,")
        .replace("App.zoom = +saved.zoom || 0;", "App.zoom = +saved.zoom || 0; App.kb = !!saved.kb;")
        .replace(
            "window.addEventListener('pagehide', saveNow);",
            "window.addEventListener('pagehide', saveNow); window.addEventListener('beforeunload', saveNow); document.addEventListener('visibilitychange', () => { if (document.hidden) saveNow(); });",
        )
}

/// 1c: Verlauf scrollt automatisch nach unten, ohne beim Neuzeichnen zu springen.
fn patch_scroll(h: String) -> String {
    if contains_ci(&h, r"const prevTop = sc\.scrollTop") {
        return h;
    }
    let h = re_replace(
        &h,
        r"(work\.appendChild\(this\.win\);\s*)this\.renderAll\(true\);",
        "${1}this.editIdx = this.entries.length; this.renderAll(true); setTimeout(() => this.scrollToEdit(), 80);",
    );
    let h = re_replace(
        &h,
        r"(const sc = this\.scroll;\s*if \(!sc\) return;\s*)sc\.textContent = '';",
        "${1}const prevTop = sc.scrollTop; sc.textContent = '';",
    );
    let h = h.replace(
        "if (scroll !== false) this.scrollToEdit();",
        "if (scroll !== false) { this.scrollToEdit(); requestAnimationFrame(() => this.scrollToEdit()); } else { sc.scrollTop = prevTop; }",
    );
    let h = re_replace(
        &h,
        r"scrollToEdit\(\)\s*\{\s*if \(!this\.edEl \|\| !this\.scroll\) return;",
        "scrollToEdit() { if (!this.scroll) return; if (this.editIdx >= this.entries.length) { this.scroll.scrollTop = this.scroll.scrollHeight; return; } if (!this.edEl) return;",
    );
    h.replace(
        "if (App.cur && App.cur.onScale) App.cur.onScale();",
        "if (App.cur && App.cur.layout) App.cur.layout(); if (App.cur && App.cur.onScale) App.cur.onScale();",
    )
}

/// 1d: Alte Desktop-Blöcke raus, aktuellen Block vor `</body>` einsetzen.
fn patch_desktop_block(h: String) -> String {
    let mut h = h;
    for m in MARKERS {
        h = re_replace(&h, &format!(r"(?s)<!-- {m}-START -->.*?<!-- {m}-END -->\r?\n?"), "");
    }
    let h = re_replace(&h, r"(?i)(</body>|</html>|\s)+$", "");
    format!("{h}\n{}\n</body>\n</html>\n", DESKTOP_FIX.trim_end())
}

/// Wendet alle Patches an. Zeilenenden werden auf LF vereinheitlicht, damit die Patches auch
/// greifen, wenn die HTML unter Windows mit CRLF gespeichert wurde.
pub fn apply(html: &str) -> String {
    let h = html.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let h = patch_ans(h);
    let h = patch_save(h);
    let h = patch_scroll(h);
    patch_desktop_block(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../tests/fixtures/mini.html");

    #[test]
    fn alle_patches_greifen() {
        let out = apply(FIXTURE);
        for needle in [
            "function resolveAns(ast, env)",
            "input = resolveAns(input, env);",
            "insert(act) {",
            "if (isFinite(v)) out.ans = v;",
            "window.addEventListener('beforeunload', saveNow)",
            "kb: App.kb, kbTab",
            "App.kb = !!saved.kb;",
            "this.editIdx = this.entries.length; this.renderAll(true);",
            "const prevTop = sc.scrollTop; sc.textContent = '';",
            "else { sc.scrollTop = prevTop; }",
            "if (this.editIdx >= this.entries.length) { this.scroll.scrollTop",
            "if (App.cur && App.cur.layout) App.cur.layout();",
            "<!-- MP-EDGE-FIT-START -->",
            "<!-- MP-CARET-FIX-END -->",
            "e.code === 'IntlBackslash'",
        ] {
            assert!(out.contains(needle), "fehlt: {needle}");
        }
        assert!(!out.contains("setTimeout(saveNow, 300);"));
        assert!(out.ends_with("<!-- MP-CARET-FIX-END -->\n</body>\n</html>\n"));
    }

    #[test]
    fn idempotent() {
        let once = apply(FIXTURE);
        let twice = apply(&once);
        assert_eq!(once, twice);
        assert_eq!(once.matches("function resolveAns").count(), 1);
        assert_eq!(once.matches("<!-- MP-EDGE-FIT-START -->").count(), 1);
        assert_eq!(once.matches("insert(act) {").count(), 1);
    }

    #[test]
    fn crlf_und_bom() {
        let crlf = format!("\u{feff}{}", FIXTURE.replace('\n', "\r\n"));
        assert_eq!(apply(&crlf), apply(FIXTURE));
    }

    #[test]
    fn alte_desktop_bloecke_werden_ersetzt() {
        let alt = FIXTURE.replace(
            "</body>",
            "<!-- MP-DESKTOP-FIX-START -->\n<script>alt()</script>\n<!-- MP-DESKTOP-FIX-END -->\n</body>",
        );
        let out = apply(&alt);
        assert!(!out.contains("alt()"));
        assert!(!out.contains("MP-DESKTOP-FIX"));
    }

    #[test]
    fn unbekannte_html_bleibt_heil() {
        let out = apply("<html><body><p>x</p></body></html>");
        assert!(out.starts_with("<html><body><p>x</p>\n<!-- MP-EDGE-FIT-START -->"));
    }
}
