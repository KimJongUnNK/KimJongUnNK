// Prüft scripts/login.js gegen verschiedene Varianten des IdentityServer-Login-Formulars.
// Läuft mit dem vorinstallierten Playwright/Chromium:  node tests/login-script.test.mjs
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import path from "node:path";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");
const here = path.dirname(fileURLToPath(import.meta.url));
const LOGIN_JS = readFileSync(path.join(here, "../src-tauri/scripts/login.js"), "utf8");
// Genau so, wie die App das Skript einsetzt (src-tauri/src/portal.rs, login_script).
const script = (creds, haveSaved = !!creds) =>
  `{\nconst NDU_CREDS = ${JSON.stringify(creds)};\nconst NDU_HAVE_SAVED = ${haveSaved};\n${LOGIN_JS}\n}`;
const hintText = () => page.evaluate(() => (document.getElementById("ndu-portal-hint") || {}).textContent || "");
const CREDS = { username: "62600000", password: "p'a\"ss</script>" };

// Fängt Formular-Absenden und den Aufruf an die App ab.
const harness = `<script>
  window.__sent = []; window.__saved = [];
  window.__TAURI_INTERNALS__ = { invoke: (cmd, args) => { window.__saved.push({ cmd, ...args }); return Promise.resolve(); } };
  document.addEventListener('submit', (e) => {
    e.preventDefault();
    const fd = new FormData(e.target);
    if (e.submitter && e.submitter.name) fd.append(e.submitter.name, e.submitter.value);
    window.__sent.push(Object.fromEntries(fd));
  });
</script>`;

const variants = {
  // Duende/IdentityServer (Razor Pages) – wie dsf.ndu.ac.at
  duende: `<form method="post"><input id="Input_Username" name="Input.Username"><input type="password" name="Input.Password">
    <input type="checkbox" name="Input.RememberLogin" value="true">
    <button name="Input.Button" value="login">Login</button><button name="Input.Button" value="cancel">Abbrechen</button></form>`,
  // IdentityServer4 (MVC) – Abbrechen steht vor Login
  is4: `<form method="post"><input name="Username"><input type="password" name="Password">
    <input type="checkbox" name="RememberLogin" value="true">
    <button class="btn" name="button" value="cancel">Cancel</button><button class="btn btn-primary" name="button" value="login">Login</button></form>`,
  // Schlichtes Formular ohne Merken-Häkchen, Submit als <input>
  plain: `<form method="post"><input type="text" name="user"><input type="password" name="pw"><input type="submit" value="Anmelden"></form>`,
  // Mit verstecktem Feld vor dem Benutzernamen
  hidden: `<form method="post"><input type="hidden" name="ReturnUrl" value="/x"><input type="text" style="display:none" name="honeypot">
    <input name="Input.Username"><input type="password" name="Input.Password"><button value="login">Login</button></form>`,
};

let failed = 0;
const check = (ok, what) => {
  console.log(`  [${ok ? "ok " : "FEHLER"}] ${what}`);
  if (!ok) failed += 1;
};

const browser = await chromium.launch();
let page;
// Jede Prüfung auf einer frischen Seite, wie in der App nach jedem Seitenwechsel.
const fresh = async (body) => {
  if (page) await page.close();
  page = await browser.newPage();
  await page.setContent(`<!doctype html><body>${harness}${body}</body>`);
};

for (const [name, form] of Object.entries(variants)) {
  console.log(`Formular „${name}“`);
  await fresh(form);
  await page.addScriptTag({ content: script(CREDS) });
  await page.waitForFunction(() => window.__sent.length > 0, null, { timeout: 3000 }).catch(() => {});
  const sent = await page.evaluate(() => window.__sent);
  check(sent.length === 1, "schickt genau einmal ab");
  const values = Object.values(sent[0] || {});
  check(values.includes(CREDS.username) && values.includes(CREDS.password), "Benutzername und Passwort (mit Sonderzeichen) drin");
  const button = (sent[0] || {})["Input.Button"] ?? (sent[0] || {})["button"];
  if (button !== undefined) check(button === "login", `klickt Login, nicht Abbrechen (${button})`);
  if (/Remember/.test(form)) check(Object.values(sent[0] || {}).includes("true"), "„Angemeldet bleiben“ angehakt");
  check((await page.evaluate(() => window.__saved.length)) === 0, "speichert beim Auto-Login nichts doppelt");
  check(await page.evaluate(() => !!document.getElementById("ndu-portal-overlay")), "zeigt „Anmeldung läuft …“");
  check((await hintText()) === "", "kein Hinweis beim Auto-Login");
}

console.log("Fehlermeldung auf der Seite (falsches Passwort)");
await fresh(`<div class="alert alert-danger"><div class="validation-summary-errors"><ul><li>Ungültig</li></ul></div></div>${variants.duende}`);
await page.addScriptTag({ content: script(CREDS) });
await page.waitForTimeout(300);
check((await page.evaluate(() => window.__sent.length)) === 0, "schickt NICHT ab");
check(/abgelehnt/.test(await hintText()), "erklärt: gespeichertes Passwort abgelehnt, neu eingeben");

console.log("Fehlermeldung nach deiner eigenen Eingabe (nichts gespeichert)");
await fresh(`<div class="alert alert-danger"><div class="validation-summary-errors"><ul><li>Ungültig</li></ul></div></div>${variants.duende}`);
await page.addScriptTag({ content: script(null, false) });
check(/erst nach einem erfolgreichen Login/.test(await hintText()), "erklärt: wird erst nach erfolgreichem Login gespeichert");

console.log("Ohne gespeicherte Daten: merkt sich, was du tippst");
await fresh(variants.duende);
await page.addScriptTag({ content: script(null) });
await page.waitForTimeout(100);
check((await page.evaluate(() => window.__sent.length)) === 0, "füllt nichts aus");
check(/einmal an/.test(await hintText()), "Hinweis beim ersten Start");
await page.fill('input[name="Input.Username"]', " 62600000 ");
await page.fill('input[name="Input.Password"]', "neu!");
await page.click('button[value="login"]');
const saved = await page.evaluate(() => window.__saved);
check(saved.length === 1 && saved[0].cmd === "save_credentials" && saved[0].username === "62600000" && saved[0].password === "neu!",
  `übergibt die Daten an die App (${JSON.stringify(saved.map((s) => s.username))})`);

console.log("Abbrechen gedrückt: nichts speichern");
await fresh(variants.duende);
await page.addScriptTag({ content: script(null) });
await page.fill('input[name="Input.Username"]', "x");
await page.fill('input[name="Input.Password"]', "y");
await page.click('button[value="cancel"]');
await page.waitForTimeout(100);
// Ein Abbrechen-Submit löst zwar „submit“ aus; gespeichert werden darf aber nur ein echter Login.
const afterCancel = await page.evaluate(() => window.__saved.length);
check(afterCancel === 0, `speichert bei „Abbrechen“ nichts (${afterCancel})`);

await browser.close();
if (failed) {
  console.log(`\n${failed} Prüfung(en) rot.`);
  process.exit(1);
}
console.log("\nAlle Skript-Prüfungen grün.");
