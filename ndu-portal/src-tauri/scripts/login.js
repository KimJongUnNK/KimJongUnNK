// Läuft auf der NDU-Login-Seite (dsf.ndu.ac.at/IdentityServer/Account/Login).
// Die App setzt davor `const NDU_CREDS = {...} | null;` ein.
//
// 1. Merken: Tippst du deine Daten selbst ein, schickt das Skript sie beim Absenden an die App,
//    die sie im Schlüsselbund des Systems ablegt (macOS-Schlüsselbund / Windows-Anmeldeinformationen).
// 2. Ausfüllen: Sind Daten gespeichert und zeigt die Seite keinen Fehler, füllt das Skript
//    Benutzername und Passwort aus und klickt auf „Login“.
(() => {
  if (window.__nduPortalLogin) return;
  window.__nduPortalLogin = true;

  const creds = typeof NDU_CREDS === "undefined" ? null : NDU_CREDS;

  const visible = (el) =>
    !!el && !el.disabled && el.type !== "hidden" && (el.offsetParent !== null || el.getClientRects().length > 0);

  const pw = Array.from(document.querySelectorAll('input[type="password"]')).find(visible);
  if (!pw) return;
  const form = pw.form || pw.closest("form");
  const scope = form || document;

  const userCandidates = Array.from(
    scope.querySelectorAll(
      'input[name$="username" i], input[id$="username" i], input[autocomplete="username"], input[type="email"], input[type="text"], input:not([type])'
    )
  ).filter(visible);
  const user = userCandidates[0];
  if (!user) return;

  const invoke = window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke;
  let autofilling = false;
  let saved = false;
  const save = () => {
    if (autofilling || saved || !invoke) return;
    const username = (user.value || "").trim();
    const password = pw.value || "";
    if (!username || !password) return;
    saved = true;
    Promise.resolve(invoke("save_credentials", { username, password })).catch(() => {});
  };

  const isCancel = (el) => /cancel|abbrechen/i.test(`${el.value || ""} ${el.name || ""} ${el.textContent || ""}`);
  const submitButtons = Array.from(
    scope.querySelectorAll('button:not([type]), button[type="submit"], input[type="submit"]')
  ).filter((b) => visible(b) && !isCancel(b));
  const loginButton =
    submitButtons.find((b) => /^login$/i.test(b.value || "")) ||
    submitButtons.find((b) => /log\s*in|anmelden/i.test(`${b.value || ""} ${b.textContent || ""}`)) ||
    submitButtons[0];

  if (form) {
    form.addEventListener("submit", (e) => {
      if (e.submitter && isCancel(e.submitter)) return;
      save();
    }, true);
  }
  if (loginButton) loginButton.addEventListener("click", save, true);
  pw.addEventListener("keydown", (e) => {
    if (e.key === "Enter") save();
  }, true);

  const errorBox = document.querySelector(
    ".validation-summary-errors, .alert-danger, .field-validation-error, .danger li, .text-danger li"
  );
  const hasError = !!errorBox && (errorBox.textContent || "").trim().length > 0;

  const haveSaved = typeof NDU_HAVE_SAVED !== "undefined" && NDU_HAVE_SAVED === true;
  const hint = (text) => {
    const box = document.createElement("div");
    box.id = "ndu-portal-hint";
    box.setAttribute(
      "style",
      "margin:0 0 16px;padding:12px 14px;border:2px solid #111;background:#faf03c;color:#111;" +
        "font:500 15px/1.4 -apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;"
    );
    box.textContent = text;
    const anchor = form || pw;
    anchor.parentNode.insertBefore(box, anchor);
  };

  if (!creds || !creds.username || !creds.password || hasError) {
    if (hasError && haveSaved) {
      hint("NDU Portal: Die NDU hat das gespeicherte Passwort abgelehnt. Gib dein aktuelles Passwort ein. Die App merkt es sich, sobald der Login klappt.");
    } else if (hasError) {
      hint("NDU Portal: Benutzername oder Passwort stimmt nicht. Gespeichert wird erst nach einem erfolgreichen Login.");
    } else if (!haveSaved) {
      hint("NDU Portal: Melde dich einmal an. Ab dann loggt dich die App automatisch ein.");
    }
    (user.value ? pw : user).focus();
    return;
  }

  const setValue = (el, value) => {
    const proto = Object.getPrototypeOf(el);
    const desc = Object.getOwnPropertyDescriptor(proto, "value") ||
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
    desc.set.call(el, value);
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  };

  autofilling = true;
  setValue(user, creds.username);
  setValue(pw, creds.password);

  const remember = scope.querySelector('input[type="checkbox"][name*="remember" i], input[type="checkbox"][id*="remember" i]');
  if (remember && !remember.checked) remember.click();

  const overlay = document.createElement("div");
  overlay.id = "ndu-portal-overlay";
  overlay.setAttribute(
    "style",
    "position:fixed;inset:0;z-index:2147483647;display:flex;align-items:center;justify-content:center;" +
      "background:#faf03c;color:#111;font:600 20px/1.3 -apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;"
  );
  overlay.textContent = "Anmeldung läuft …";
  (document.body || document.documentElement).appendChild(overlay);

  setTimeout(() => {
    if (loginButton) loginButton.click();
    else if (form && form.requestSubmit) form.requestSubmit();
    else if (form) form.submit();
  }, 50);

  // Hängt der Login (z. B. weil die Seite anders aussieht), Overlay nach 8 s wieder weg.
  setTimeout(() => overlay.remove(), 8000);
})();
