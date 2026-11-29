// Prüft scripts/dark.js: Dunkelmodus für die NDU-Seiten.
//   node tests/dark.test.mjs
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import path from "node:path";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");
const here = path.dirname(fileURLToPath(import.meta.url));
const DARK_JS = readFileSync(path.join(here, "../src-tauri/scripts/dark.js"), "utf8");
const LOGIN_JS = readFileSync(path.join(here, "../src-tauri/scripts/login.js"), "utf8");

// Nachbau der NDU-Login-Seite in ihren echten Farben.
const html = `<!doctype html><html><head><meta charset="utf-8"><style>
  body { margin: 0; background: #fff; color: #212529; font-family: sans-serif; }
  header { background: #ffed00; height: 120px; }
  header .brand { color: #000; }
  .card { border: 1px solid #000; width: 500px; margin: 20px; }
  .card h2 { background: #ffed00; margin: 0; padding: 10px; color: #000; }
  .card .body { padding: 10px; background: #fff; }
  input { border: 1px solid #000; background: #fff; color: #212529; }
  .btn { background: #ffed00; color: #000; border: 0; }
  .alert { background: #f8d7da; color: #721c24; border: 1px solid #f5c6cb; }
  a { color: #0056b3; }
</style></head><body>
<header><span class="brand" id="brand">NEW DESIGN UNIVERSITY</span></header>
<div id="bar" style="background:#fff"><a id="anmelden" href="#" style="background-image:linear-gradient(#ffffff,#d8d8d8);color:#000;border:1px solid #aaa">Anmelden</a>
<span id="hidden" style="color:#ffffff">Home</span></div>
<div class="alert" id="alert">Fehler</div>
<div class="card"><h2 id="h2">Lokaler Login</h2><div class="body" id="cardbody">
<form><label id="label">Benutzername</label><input id="user" name="Input.Username"><input type="password" name="Input.Password">
<button class="btn" id="btn" name="Input.Button" value="login">Login</button></form><a id="link" href="#">Passwort vergessen</a></div></div>
</body></html>`;

let failed = 0;
const check = (ok, what) => {
  console.log(`  [${ok ? "ok " : "FEHLER"}] ${what}`);
  if (!ok) failed += 1;
};
const lum = (rgb) => {
  const [r, g, b] = rgb.match(/\d+/g).map(Number);
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
};

const browser = await chromium.launch();
const ctx = await browser.newContext({ colorScheme: "dark" });
await ctx.route("https://dsf.ndu.ac.at/**", (r) => r.fulfill({ contentType: "text/html; charset=utf-8", body: html }));
// Wie in der App: Dunkel-Skript schon beim Laden (initialization_script).
await ctx.addInitScript({ content: DARK_JS });
const page = await ctx.newPage();
await page.goto("https://dsf.ndu.ac.at/IdentityServer/Account/Login");
await page.addScriptTag({ content: `{\nconst NDU_CREDS = null;\n${LOGIN_JS}\n}` });
await page.waitForTimeout(200);

const css = (sel, prop) => page.$eval(sel, (el, p) => getComputedStyle(el)[p], prop);

console.log("Dunkel");
check((await css("body", "backgroundColor")) !== "rgb(255, 255, 255)" && lum(await css("body", "backgroundColor")) < 0.15, "weißer Grund wird dunkel");
check(lum(await css("#label", "color")) > 0.8, "dunkle Schrift wird hell");
check((await css("header", "backgroundColor")) === "rgb(255, 237, 0)", "Kopfzeile bleibt exakt NDU-Gelb");
check((await css("#h2", "backgroundColor")) === "rgb(255, 237, 0)", "„Lokaler Login“-Balken bleibt gelb");
check(lum(await css("#h2", "color")) < 0.2, "Schrift auf Gelb bleibt dunkel");
check((await css("#btn", "backgroundColor")) === "rgb(255, 237, 0)" && lum(await css("#btn", "color")) < 0.2, "Login-Knopf gelb mit dunkler Schrift");
check(lum(await css("#brand", "color")) < 0.2, "Logo-Schrift in der gelben Kopfzeile bleibt dunkel");
check(lum(await css("#user", "backgroundColor")) < 0.15 && lum(await css("#user", "color")) > 0.8, "Eingabefelder dunkel mit heller Schrift");
check(lum(await css("#cardbody", "backgroundColor")) < 0.2, "weiße Karte wird dunkel");
check(lum(await css("#ndu-portal-panel", "backgroundColor")) < 0.2, "Kasten „Zugangsdaten“ ist dunkel");
check((await css('#ndu-portal-panel [data-copy="user"]', "backgroundColor")) === "rgb(250, 240, 60)", "Kopieren-Knöpfe bleiben gelb");

check(lum(await css("#anmelden", "backgroundColor")) < 0.25 && (await css("#anmelden", "backgroundImage")) === "none", "heller Verlaufs-Knopf („Anmelden“) wird dunkel");
check(lum(await css("#anmelden", "color")) > 0.8, "Schrift auf dem Knopf hell und lesbar");
check(["rgba(0, 0, 0, 0)", "transparent"].includes(await css("#hidden", "color")), "versteckter Text (weiß auf weiß) bleibt versteckt");

console.log("Neu dazukommende Elemente");
await page.evaluate(() => {
  const d = document.createElement("div");
  d.id = "late";
  d.style.background = "#ffffff";
  d.style.color = "#000000";
  d.textContent = "später geladen";
  document.body.appendChild(d);
});
await page.waitForTimeout(150);
check(lum(await css("#late", "backgroundColor")) < 0.2 && lum(await css("#late", "color")) > 0.8, "werden auch dunkel");

console.log("Zurück auf Hell (live, ohne Neuladen)");
await page.emulateMedia({ colorScheme: "light" });
await page.waitForTimeout(100);
check((await css("body", "backgroundColor")) === "rgb(255, 255, 255)", "Grund wieder weiß");
check((await css("#label", "color")) === "rgb(33, 37, 41)", "Schrift wieder original");
check((await css("#anmelden", "backgroundImage")).includes("gradient"), "Verlauf wieder da");
check((await css("#hidden", "color")) === "rgb(255, 255, 255)", "versteckter Text wieder original");
check((await css("#late", "backgroundColor")) === "rgb(255, 255, 255)" && (await css("#late", "color")) === "rgb(0, 0, 0)", "eigene Inline-Farben der Seite wiederhergestellt");
check((await page.$$eval("[data-ndu-dark]", (els) => els.length)) === 0, "keine Spuren übrig");

console.log("Wieder Dunkel");
await page.emulateMedia({ colorScheme: "dark" });
await page.waitForTimeout(100);
check(lum(await css("body", "backgroundColor")) < 0.15, "schaltet wieder um");

await browser.close();
if (failed) {
  console.log(`\n${failed} Prüfung(en) rot.`);
  process.exit(1);
}
console.log("\nAlle Dunkelmodus-Prüfungen grün.");
