// Läuft auf der NDU-Login-Seite (dsf.ndu.ac.at/IdentityServer/Account/Login).
// Die App lädt es auf JEDER Seite schon beim Laden (wie den Dunkelmodus); es prüft selbst,
// ob es auf der Login-Seite ist. Die gespeicherten Zugangsdaten holt es sich von der App
// (Befehl load_credentials, nur für die Login-Seite erlaubt).
//
// Das Skript setzt NICHTS ein und schickt NICHTS ab – automatische Logins haben das
// NDU-Konto sperren lassen. Stattdessen zeigt es rechts einen Kasten mit Benutzername und
// Passwort zum Kopieren. Du fügst links ein und klickst selbst auf „Login“.
//
// Zusätzlich: Tippst du selbst und der Login klappt, merkt sich die App die Daten
// (die App speichert erst, wenn das Webportal nach dem Login lädt).
(() => {
  const onLogin = location.hostname === "dsf.ndu.ac.at" && /\/account\/login\/?$/i.test(location.pathname);
  if (!onLogin || window.__nduPortalLogin) return;
  window.__nduPortalLogin = true;

  // Geht etwas schief, sichtbar melden statt still nichts zu zeigen.
  const showError = (err) => {
    try {
      const box = document.createElement("div");
      box.id = "ndu-portal-error";
      box.setAttribute("style", "position:fixed;left:16px;right:16px;bottom:16px;z-index:2147483647;padding:10px 14px;" +
        "background:#b00020;color:#fff;font:14px/1.4 -apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;");
      box.textContent = `NDU Portal: Kasten „Zugangsdaten“ konnte nicht angezeigt werden (${err && err.message ? err.message : err}). Bitte Screenshot an den Entwickler.`;
      (document.body || document.documentElement).appendChild(box);
    } catch (_) { /* nichts mehr zu retten */ }
  };

  const main = (creds) => {
    const invoke = window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke;

    const visible = (el) =>
      !!el && !el.disabled && el.type !== "hidden" && (el.offsetParent !== null || el.getClientRects().length > 0);

    // --- Merken, was du selbst eintippst (nur beim Absenden über „Login“) ----------------
    const pw = Array.from(document.querySelectorAll('input[type="password"]')).find(visible);
    const form = pw && (pw.form || pw.closest("form"));
    const user =
      pw &&
      Array.from(
        (form || document).querySelectorAll(
          'input[name$="username" i], input[id$="username" i], input[autocomplete="username"], input[type="email"], input[type="text"], input:not([type])'
        )
      ).filter(visible)[0];
    const isCancel = (el) => /cancel|abbrechen/i.test(`${el.value || ""} ${el.name || ""} ${el.textContent || ""}`);
    let remembered = false;
    const remember = () => {
      if (remembered || !invoke || !user || !pw) return;
      const username = (user.value || "").trim();
      const password = pw.value || "";
      if (!username || !password) return;
      remembered = true;
      Promise.resolve(invoke("save_credentials", { username, password })).catch(() => {});
    };
    if (form) {
      form.addEventListener("submit", (e) => {
        if (e.submitter && isCancel(e.submitter)) return;
        remember();
      }, true);
    }
    if (pw) {
      pw.addEventListener("keydown", (e) => {
        if (e.key === "Enter") remember();
      }, true);
    }

    // --- Kasten rechts: Zugangsdaten zum Kopieren -----------------------------------------
    const errorBox = document.querySelector(
      ".validation-summary-errors, .alert-danger, .field-validation-error, .danger li, .text-danger li"
    );
    const hasError = !!errorBox && (errorBox.textContent || "").trim().length > 0;

    const style = document.createElement("style");
    style.textContent = `
      #ndu-portal-panel { position: absolute; top: 0; left: 0; width: 300px; z-index: 2147483000;
        background: #fff; color: #111; border: 1px solid #111; padding: 0;
        font: 14px/1.4 -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; box-sizing: border-box; }
      #ndu-portal-panel * { box-sizing: border-box; font-family: inherit; }
      #ndu-portal-panel .head { margin: 0; padding: 12px 16px; font-size: 18px; font-weight: 500; background: #ffed00; color: #111; }
      #ndu-portal-panel .body { padding: 16px; }
      #ndu-portal-panel label { display: block; font-size: 13px; line-height: 1.3; font-weight: 600; margin: 10px 0 4px; color: #111; }
      #ndu-portal-panel p { margin: 0; }
      #ndu-portal-panel .row { display: flex; gap: 6px; }
      #ndu-portal-panel input { flex: 1; min-width: 0; height: 36px; padding: 0 10px; border: 1px solid #111;
        border-radius: 0; font-size: 15px; background: #fff; color: #111; }
      #ndu-portal-panel button { height: 36px; padding: 0 12px; border: 1px solid #111; border-radius: 0;
        background: #faf03c; color: #111; font-weight: 600; font-size: 14px; cursor: pointer; white-space: nowrap; }
      #ndu-portal-panel button.ghost { background: #fff; padding: 0 9px; }
      #ndu-portal-panel .save { width: 100%; margin-top: 14px; background: #111; color: #faf03c; }
      #ndu-portal-panel .note { margin: 10px 0 0; font-size: 12px; color: #444; }
      #ndu-portal-panel .warn { margin: 0 0 10px; padding: 8px 10px; background: #faf03c; font-size: 13px; }
      #ndu-portal-panel .status { min-height: 1.2em; margin-top: 8px; font-size: 13px; font-weight: 600; }
      @media (prefers-color-scheme: dark) {
        #ndu-portal-panel { background: #1d1d1d; color: #ececec; border-color: #ececec; }
        #ndu-portal-panel label { color: #ececec; }
        #ndu-portal-panel input { background: #0e0e0e; color: #ececec; border-color: #8a8a8a; }
        #ndu-portal-panel button.ghost { background: #0e0e0e; color: #ececec; border-color: #8a8a8a; }
        #ndu-portal-panel .save { background: #ececec; color: #111; border-color: #ececec; }
        #ndu-portal-panel .note { color: #a8a8a8; }
        #ndu-portal-panel .warn { color: #111; }
      }
      #ndu-portal-panel.below { position: static; width: auto; margin: 16px 0; }`;
    // Der Kasten lebt in einem abgeschotteten Bereich (Shadow DOM): Die NDU-Seite und ihre
    // Skripte sehen seine Felder nicht (z. B. beim Absenden nach Passwort-Feldern suchen),
    // und die Seiten-Styles wirken nicht hinein.
    const host = document.createElement("ndu-portal-kasten");
    host.id = "ndu-portal-host";
    host.setAttribute("data-ndu-dark-skip", "");
    const shadow = host.attachShadow({ mode: "open" });
    style.textContent = ":host { all: initial; display: block; }\n" + style.textContent;
    shadow.appendChild(style);

    const panel = document.createElement("section");
    panel.id = "ndu-portal-panel";
    shadow.appendChild(panel);
    panel.setAttribute("aria-label", "NDU Portal – Zugangsdaten");
    panel.innerHTML = `
      <div class="head">Zugangsdaten</div>
      <div class="body">
      <p class="warn" hidden></p>
      <label for="ndu-portal-user">Benutzername</label>
      <div class="row">
        <input id="ndu-portal-user" autocomplete="off" spellcheck="false">
        <button type="button" data-copy="user">Kopieren</button>
      </div>
      <label for="ndu-portal-pass">Passwort</label>
      <div class="row">
        <input id="ndu-portal-pass" type="password" autocomplete="off" spellcheck="false">
        <button type="button" class="ghost" data-toggle title="Passwort zeigen">👁</button>
        <button type="button" data-copy="pass">Kopieren</button>
      </div>
      <button type="button" class="save" data-save>Speichern</button>
      <div class="status" role="status"></div>
      <p class="note">Nichts wird automatisch eingesetzt oder abgeschickt. Kopieren, links einfügen (⌘V), selbst auf „Login“ klicken.</p>
      </div>`;

    const userField = panel.querySelector("#ndu-portal-user");
    const passField = panel.querySelector("#ndu-portal-pass");
    const status = panel.querySelector(".status");
    const warn = panel.querySelector(".warn");
    if (creds) {
      userField.value = creds.username || "";
      passField.value = creds.password || "";
    }
    if (hasError) {
      warn.hidden = false;
      warn.textContent = creds
        ? "Die NDU hat den Login abgelehnt. Stimmt das Passwort hier noch? Korrigieren und speichern."
        : "Die NDU hat den Login abgelehnt. Trag hier die richtigen Daten ein und speichere sie.";
    }

    // Kasten-Eingaben dürfen nicht im Login-Formular landen oder es abschicken.
    panel.addEventListener("keydown", (e) => e.stopPropagation(), true);

    const say = (text) => {
      status.textContent = text;
      clearTimeout(say.t);
      say.t = setTimeout(() => { status.textContent = ""; }, 2500);
    };

    const copy = async (text) => {
      if (!text) return false;
      try {
        if (navigator.clipboard && navigator.clipboard.writeText) {
          await navigator.clipboard.writeText(text);
          return true;
        }
      } catch (_) { /* weiter mit dem alten Weg */ }
      const ta = document.createElement("textarea");
      ta.value = text;
      ta.setAttribute("readonly", "");
      ta.style.cssText = "position:fixed;left:-9999px;top:0;opacity:0";
      document.body.appendChild(ta);
      ta.select();
      let ok = false;
      try { ok = document.execCommand("copy"); } catch (_) { ok = false; }
      ta.remove();
      return ok;
    };

    panel.addEventListener("click", async (e) => {
      const btn = e.target.closest("button");
      if (!btn) return;
      e.preventDefault();
      e.stopPropagation();
      if (btn.dataset.copy) {
        const field = btn.dataset.copy === "user" ? userField : passField;
        const ok = await copy(field.value);
        const label = btn.dataset.copy === "user" ? "Benutzername" : "Passwort";
        say(!field.value ? `${label} ist leer.` : ok ? `${label} kopiert ✓` : "Kopieren ging nicht – Text markieren und ⌘C drücken.");
      } else if (btn.hasAttribute("data-toggle")) {
        const show = passField.type === "password";
        passField.type = show ? "text" : "password";
        btn.title = show ? "Passwort verstecken" : "Passwort zeigen";
      } else if (btn.hasAttribute("data-save")) {
        const username = userField.value.trim();
        const password = passField.value;
        if (!username || !password) return say("Bitte beide Felder ausfüllen.");
        if (!invoke) return say("Speichern geht nur in der App.");
        try {
          await invoke("store_credentials", { username, password });
          say("Gespeichert ✓");
        } catch (err) {
          say(`Nicht gespeichert: ${err}`);
        }
      }
    });

    // Oben bündig mit der Login-Box („Lokaler Login“), rechts daneben. Zu wenig Platz → darunter.
    const GAP = 32;
    const WIDTH = 300;
    const anchorBox = () => {
      if (!form) return null;
      // Die umgebende Box: erstes Elternteil mit sichtbarem Rahmen, sonst das Formular selbst.
      for (let n = form; n && n !== document.body; n = n.parentElement) {
        if (parseFloat(getComputedStyle(n).borderTopWidth) > 0 && n.getBoundingClientRect().width < window.innerWidth * 0.9) return n;
      }
      return form;
    };
    // Gleicher Umriss wie die Login-Box: Rahmen, Ecken, Schrift, Titelleiste und Innenabstand
    // werden von der Seite übernommen (bleibt gleich, auch wenn die NDU ihr Design ändert).
    const head = panel.querySelector(".head");
    const inner = panel.querySelector(".body");
    const copyStyle = (from, to, props) => {
      const cs = getComputedStyle(from);
      for (const p of props) to.style.setProperty(p, cs.getPropertyValue(p), "important");
    };
    const BORDER = ["border-top-width", "border-right-width", "border-bottom-width", "border-left-width",
      "border-top-style", "border-right-style", "border-bottom-style", "border-left-style",
      "border-top-color", "border-right-color", "border-bottom-color", "border-left-color",
      "border-top-left-radius", "border-top-right-radius", "border-bottom-left-radius", "border-bottom-right-radius",
      "font-family"];
    const HEAD = ["background-color", "color", "font-family", "font-size", "font-weight", "line-height",
      "padding-top", "padding-right", "padding-bottom", "padding-left", "letter-spacing",
      "border-bottom-width", "border-bottom-style", "border-bottom-color"];
    const opaque = (el) => {
      // "rgb(r, g, b)" ist deckend, bei "rgba(r, g, b, a)" zählt a.
      const nums = (getComputedStyle(el).backgroundColor || "").match(/[\d.]+/g);
      return !!nums && nums.length >= 3 && (nums.length < 4 || +nums[3] > 0.5);
    };
    const lookLike = (box) => {
      copyStyle(box, panel, BORDER);
      // Titelleiste: erstes Kind der Box mit eigener Hintergrundfarbe (bei der NDU der gelbe Balken).
      const bar = Array.from(box.children).find((c) => c !== form && !c.contains(form) && opaque(c));
      if (bar) copyStyle(bar, head, HEAD);
      // Innenabstand: der Bereich, in dem das Formular steckt.
      const body = Array.from(box.children).find((c) => c.contains(form));
      if (body && body !== form) copyStyle(body, inner, ["padding-top", "padding-right", "padding-bottom", "padding-left"]);
    };

    const place = () => {
      const box = anchorBox();
      if (box && box !== form) lookLike(box);
      if (!box) {
        panel.classList.remove("below");
        panel.style.top = `${window.scrollY + 190}px`;
        panel.style.left = `${Math.max(16, document.documentElement.clientWidth - WIDTH - 24)}px`;
        if (!host.isConnected) document.body.appendChild(host);
        return;
      }
      const r = box.getBoundingClientRect();
      const room = document.documentElement.clientWidth - r.right - GAP - 16;
      if (room >= WIDTH) {
        panel.classList.remove("below");
        panel.style.minHeight = box !== form ? `${r.height}px` : "";
        panel.style.top = `${r.top + window.scrollY}px`;
        panel.style.left = `${r.right + window.scrollX + GAP}px`;
        if (host.parentElement !== document.body) document.body.appendChild(host);
      } else {
        panel.classList.add("below");
        panel.style.minHeight = "";
        panel.style.top = "";
        panel.style.left = "";
        if (host.previousElementSibling !== box) box.insertAdjacentElement("afterend", host);
      }
    };
    place();
    window.addEventListener("resize", place);
    // Hell/Dunkel gewechselt: Farben der Box neu übernehmen (nachdem dark.js umgefärbt hat).
    const scheme = window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)");
    if (scheme && scheme.addEventListener) scheme.addEventListener("change", () => requestAnimationFrame(place));
    window.addEventListener("load", place);
  };

  const start = () => {
    const invoke = window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke;
    const go = (c) => {
      try {
        main(c && c.username !== undefined ? c : null);
      } catch (err) {
        showError(err);
      }
    };
    if (!invoke) return go(null);
    Promise.resolve()
      .then(() => invoke("load_credentials"))
      .then(go, () => go(null));
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start, { once: true });
  else start();
})();
