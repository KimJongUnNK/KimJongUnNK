// Prüft scripts/login.js: Kasten mit Zugangsdaten zum Kopieren, NIE automatisch einsetzen
// oder abschicken. Läuft mit dem vorinstallierten Playwright/Chromium:
//   node tests/login-script.test.mjs
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import path from "node:path";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");
const here = path.dirname(fileURLToPath(import.meta.url));
const LOGIN_JS = readFileSync(path.join(here, "../src-tauri/scripts/login.js"), "utf8");
// Genau so, wie die App das Skript einsetzt (src-tauri/src/portal.rs, login_script).
const script = (creds) => `{\nconst NDU_CREDS = ${JSON.stringify(creds)};\n${LOGIN_JS}\n}`;
const CREDS = { username: "62600000", password: "p'a\"ss</script>" };

// Fängt Formular-Absenden und Aufrufe an die App ab.
const harness = `<script>
  window.__sent = []; window.__calls = [];
  window.__TAURI_INTERNALS__ = { invoke: (cmd, args) => { window.__calls.push({ cmd, ...args }); return Promise.resolve(); } };
  document.addEventListener('submit', (e) => {
    e.preventDefault();
    const fd = new FormData(e.target);
    if (e.submitter && e.submitter.name) fd.append(e.submitter.name, e.submitter.value);
    window.__sent.push(Object.fromEntries(fd));
  });
</script>`;

const duende = `<form method="post"><input id="Input_Username" name="Input.Username"><input type="password" id="Input_Password" name="Input.Password">
  <input type="checkbox" name="Input.RememberLogin" value="true">
  <button name="Input.Button" value="login">Login</button><button name="Input.Button" value="cancel">Abbrechen</button></form>`;
const errorBox = `<div class="alert alert-danger"><div class="validation-summary-errors"><ul><li>Ungültiger Benutzername oder Passwort</li></ul></div></div>`;

let failed = 0;
const check = (ok, what) => {
  console.log(`  [${ok ? "ok " : "FEHLER"}] ${what}`);
  if (!ok) failed += 1;
};

const browser = await chromium.launch();
const context = await browser.newContext({ permissions: ["clipboard-read", "clipboard-write"] });
let page;
// Unter der echten Login-Adresse (HTTPS = sicherer Kontext, wie in der App), nur lokal ausgeliefert.
const LOGIN_URL = "https://dsf.ndu.ac.at/IdentityServer/Account/Login?ReturnUrl=%2Ftest";
let body = "";
await context.route("https://dsf.ndu.ac.at/**", (route) =>
  route.fulfill({ contentType: "text/html; charset=utf-8", body: `<!doctype html><html><head></head><body>${harness}${body}</body></html>` })
);
const fresh = async (html, creds) => {
  if (page) await page.close();
  body = html;
  page = await context.newPage();
  await page.goto(LOGIN_URL);
  await page.addScriptTag({ content: script(creds) });
};
const sent = () => page.evaluate(() => window.__sent.length);
const calls = () => page.evaluate(() => window.__calls);
const status = () => page.textContent("#ndu-portal-panel .status");

console.log("Gespeicherte Daten: Kasten zeigt sie, nichts wird eingesetzt oder abgeschickt");
await fresh(duende, CREDS);
await page.waitForTimeout(600);
check((await sent()) === 0, "schickt NICHTS ab");
check((await page.inputValue("#Input_Username")) === "" && (await page.inputValue("#Input_Password")) === "", "setzt NICHTS ins Login-Formular ein");
check(await page.isVisible("#ndu-portal-panel"), "Kasten ist sichtbar");
check((await page.inputValue("#ndu-portal-user")) === CREDS.username, "Benutzername im Kasten");
check((await page.inputValue("#ndu-portal-pass")) === CREDS.password, "Passwort im Kasten (mit Sonderzeichen)");
check((await page.getAttribute("#ndu-portal-pass", "type")) === "password", "Passwort ist verdeckt");
check(!(await page.isChecked('input[name="Input.RememberLogin"]')), "hakt nichts an");

console.log("Kopieren");
await page.click('#ndu-portal-panel [data-copy="user"]');
check((await page.evaluate(() => navigator.clipboard.readText())) === CREDS.username, "Benutzername in der Zwischenablage");
check(/Benutzername kopiert/.test(await status()), "meldet „Benutzername kopiert“");
await page.click('#ndu-portal-panel [data-copy="pass"]');
check((await page.evaluate(() => navigator.clipboard.readText())) === CREDS.password, "Passwort in der Zwischenablage");
await page.click("#ndu-portal-panel [data-toggle]");
check((await page.getAttribute("#ndu-portal-pass", "type")) === "text", "Auge zeigt das Passwort");
check((await sent()) === 0, "Knöpfe im Kasten schicken nichts ab");

console.log("Einfügen und selbst auf Login klicken");
await page.focus("#Input_Username");
await page.keyboard.press("ControlOrMeta+V");
await page.fill("#Input_Password", CREDS.password);
await page.click('button[value="login"]');
check((await sent()) === 1, "Login klappt erst nach deinem Klick");
const saved = (await calls()).filter((c) => c.cmd === "save_credentials");
check(saved.length === 1 && saved[0].password === CREDS.password, "merkt sich das selbst Abgeschickte (für nach dem Login)");

console.log("Kasten: selbst eintragen und speichern");
await fresh(duende, null);
check((await page.inputValue("#ndu-portal-user")) === "", "ohne gespeicherte Daten leer");
await page.fill("#ndu-portal-user", " 62600001 ");
await page.fill("#ndu-portal-pass", "neu!");
await page.press("#ndu-portal-pass", "Enter");
check((await sent()) === 0, "Enter im Kasten schickt das Login-Formular NICHT ab");
await page.click("#ndu-portal-panel [data-save]");
const stored = (await calls()).filter((c) => c.cmd === "store_credentials");
check(stored.length === 1 && stored[0].username === "62600001" && stored[0].password === "neu!", "Speichern übergibt die Daten an die App");
check(/Gespeichert/.test(await status()), "meldet „Gespeichert“");
await page.fill("#ndu-portal-pass", "");
await page.click("#ndu-portal-panel [data-save]");
check(/beide Felder/.test(await status()), "leeres Passwort wird nicht gespeichert");

console.log("Fehlermeldung der NDU");
await fresh(errorBox + duende, CREDS);
check(/abgelehnt/.test(await page.textContent("#ndu-portal-panel .warn")), "Kasten weist auf die Ablehnung hin");
await page.waitForTimeout(300);
check((await sent()) === 0, "versucht es NICHT nochmal");

console.log("Abbrechen gedrückt");
await fresh(duende, null);
await page.fill("#Input_Username", "x");
await page.fill("#Input_Password", "y");
await page.click('button[value="cancel"]');
check((await calls()).length === 0, "speichert bei „Abbrechen“ nichts");

console.log("Schmales Fenster");
await fresh(duende, CREDS);
await page.setViewportSize({ width: 900, height: 800 });
const pos = await page.evaluate(() => getComputedStyle(document.getElementById("ndu-portal-panel")).position);
check(pos === "static", `Kasten rutscht unter das Formular statt darüber (${pos})`);

await browser.close();
if (failed) {
  console.log(`\n${failed} Prüfung(en) rot.`);
  process.exit(1);
}
console.log("\nAlle Skript-Prüfungen grün.");
