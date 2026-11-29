// Läuft auf der NDU-Login-Seite (dsf.ndu.ac.at/IdentityServer/Account/Login).
// Die App setzt davor `const NDU_CREDS = {...} | null;` ein (gespeicherte Zugangsdaten).
//
// Das Skript setzt NICHTS ein und schickt NICHTS ab – automatische Logins haben das
// NDU-Konto sperren lassen. Stattdessen zeigt es rechts einen Kasten mit Benutzername und
// Passwort zum Kopieren. Du fügst links ein und klickst selbst auf „Login“.
//
// Zusätzlich: Tippst du selbst und der Login klappt, merkt sich die App die Daten
// (die App speichert erst, wenn das Webportal nach dem Login lädt).
(() => {
  if (window.__nduPortalLogin) return;
  window.__nduPortalLogin = true;

  const creds = typeof NDU_CREDS === "undefined" ? null : NDU_CREDS;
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
    #ndu-portal-panel { position: fixed; top: 190px; right: 24px; width: 300px; z-index: 2147483000;
      background: #fff; color: #111; border: 2px solid #111; padding: 16px 16px 14px;
      font: 14px/1.4 -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; box-sizing: border-box; }
    #ndu-portal-panel * { box-sizing: border-box; font-family: inherit; }
    #ndu-portal-panel h2 { margin: 0 0 12px; padding: 0; font-size: 15px; font-weight: 700; background: none; }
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
    @media (max-width: 1180px) {
      #ndu-portal-panel { position: static; width: auto; max-width: 780px; margin: 16px auto; }
    }`;
  (document.head || document.documentElement).appendChild(style);

  const panel = document.createElement("section");
  panel.id = "ndu-portal-panel";
  panel.setAttribute("aria-label", "NDU Portal – Zugangsdaten");
  panel.innerHTML = `
    <h2>NDU Portal · Zugangsdaten</h2>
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
    <p class="note">Nichts wird automatisch eingesetzt oder abgeschickt. Kopieren, links einfügen (⌘V), selbst auf „Login“ klicken.</p>`;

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

  (document.body || document.documentElement).appendChild(panel);
})();
