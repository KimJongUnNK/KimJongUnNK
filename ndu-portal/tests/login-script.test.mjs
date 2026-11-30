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
// Wie in der App: Das Skript startet selbst und holt die Daten per load_credentials
// (hier liefert der Test-Ersatz für die App window.__creds).
const script = (creds) => `window.__creds = ${JSON.stringify(creds)};\n${LOGIN_JS}`;
const CREDS = { username: "62600000", password: "p'a\"ss</script>" };

// Fängt Formular-Absenden und Aufrufe an die App ab.
const harness = `<script>
  window.__sent = []; window.__calls = [];
  window.__TAURI_INTERNALS__ = { invoke: (cmd, args) => {
    if (cmd === "load_credentials") return Promise.resolve(window.__creds || null);
    window.__calls.push({ cmd, ...args });
    return Promise.resolve();
  } };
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
  await page.waitForSelector("#ndu-portal-panel", { state: "attached", timeout: 3000 });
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

console.log("Position");
const boxed = `<div style="margin:200px 0 0 200px;width:600px;height:460px;border:1px solid rgb(0, 0, 0)"><h2 style="margin:0;background:#ffed00;padding:10px 20px">Lokaler Login</h2><div style="padding:20px">${duende}</div></div>`;
await fresh(boxed, CREDS);
await page.setViewportSize({ width: 1400, height: 900 });
await page.evaluate(() => window.dispatchEvent(new Event("resize")));
const [box, pnl] = await page.evaluate(() => [
  document.querySelector("div[style]").getBoundingClientRect().toJSON(),
  document.getElementById("ndu-portal-host").shadowRoot.getElementById("ndu-portal-panel").getBoundingClientRect().toJSON(),
]);
check(Math.abs(box.top - pnl.top) < 1, `Kasten oben bündig mit der Login-Box (${box.top} / ${pnl.top})`);
check(pnl.left >= box.right + 16 && pnl.left - box.right <= 48, "rechts daneben, mit Abstand");
check(Math.abs(box.height - pnl.height) < 1, `gleich hoch wie die Login-Box (${box.height} / ${pnl.height})`);
const looks = await page.evaluate(() => {
  const cs = (el) => getComputedStyle(el);
  const b = document.querySelector("div[style]"), p = document.getElementById("ndu-portal-host").shadowRoot.getElementById("ndu-portal-panel");
  return [cs(b).borderTopWidth, cs(p).borderTopWidth, cs(b).borderTopColor, cs(p).borderTopColor];
});
check(looks[0] === looks[1] && looks[2] === looks[3], `gleicher Rahmen wie die Login-Box (${looks.join(" / ")})`);
const bars = await page.evaluate(() => {
  const g = (el) => { const c = getComputedStyle(el); return [el.getBoundingClientRect().height, c.backgroundColor, c.fontSize]; };
  return [g(document.querySelector("div[style] h2")), g(document.getElementById("ndu-portal-host").shadowRoot.querySelector("#ndu-portal-panel .head"))];
});
check(JSON.stringify(bars[0]) === JSON.stringify(bars[1]), `gleiche Titelleiste wie „Lokaler Login“ (${JSON.stringify(bars)})`);
await page.setViewportSize({ width: 900, height: 800 });
await page.evaluate(() => window.dispatchEvent(new Event("resize")));
const [box2, pnl2] = await page.evaluate(() => [
  document.querySelector("div[style]").getBoundingClientRect().toJSON(),
  document.getElementById("ndu-portal-host").shadowRoot.getElementById("ndu-portal-panel").getBoundingClientRect().toJSON(),
]);
check(pnl2.top >= box2.bottom, "schmales Fenster: Kasten rutscht unter die Login-Box");

console.log("Abgeschottet von der NDU-Seite");
await fresh(duende, CREDS);
const seen = await page.evaluate(() => ({
  pw: document.querySelectorAll('input[type="password"]').length,
  inputs: document.querySelectorAll("input").length,
  ids: !!document.getElementById("ndu-portal-pass"),
}));
check(seen.pw === 1 && !seen.ids, `Seite sieht nur ihr eigenes Passwort-Feld (${JSON.stringify(seen)})`);

console.log("Nur auf der Login-Seite");
{
  const other = await context.newPage();
  await other.route("https://webportal.ndu.ac.at/**", (r) => r.fulfill({ contentType: "text/html", body: `<!doctype html><body>${harness}${duende}</body>` }));
  await other.goto("https://webportal.ndu.ac.at/scripts/mgrqispi.dll?APPNAME=CampusNet");
  await other.addScriptTag({ content: script(CREDS) });
  await other.waitForTimeout(300);
  check((await other.$("#ndu-portal-panel")) === null, "kein Kasten auf anderen Seiten");
  await other.close();
}

console.log("Ohne App (Aufruf schlägt fehl)");
await fresh(duende, CREDS);
{
  const p2 = await context.newPage();
  await p2.goto(LOGIN_URL);
  await p2.evaluate(() => { window.__TAURI_INTERNALS__ = { invoke: () => Promise.reject(new Error("nicht erlaubt")) }; });
  await p2.addScriptTag({ content: LOGIN_JS });
  await p2.waitForSelector("#ndu-portal-panel", { timeout: 3000 }).catch(() => {});
  check((await p2.$("#ndu-portal-panel")) !== null, "Kasten erscheint trotzdem (leer zum Eintragen)");
  await p2.close();
}

await browser.close();
if (failed) {
  console.log(`\n${failed} Prüfung(en) rot.`);
  process.exit(1);
}
console.log("\nAlle Skript-Prüfungen grün.");
