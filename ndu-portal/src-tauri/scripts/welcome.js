// Läuft auf der Startseite des Webportals (nicht angemeldet) und klickt „Anmelden“.
// Die App setzt davor `const NDU_AUTHORIZE_URL = "...";` ein: Findet das Skript den
// Knopf nicht, geht es direkt zum Login der NDU.
(() => {
  if (window.__nduPortalWelcome) return;
  window.__nduPortalWelcome = true;

  const find = () =>
    Array.from(document.querySelectorAll('a, button, input[type="submit"], input[type="button"]')).find((el) =>
      /^\s*anmelden\s*$/i.test(el.value || el.textContent || "")
    );

  const go = () => {
    const el = find();
    if (el) {
      el.click();
      return true;
    }
    return false;
  };

  if (go()) return;
  let tries = 0;
  const timer = setInterval(() => {
    tries += 1;
    if (go()) clearInterval(timer);
    else if (tries >= 10) {
      clearInterval(timer);
      if (typeof NDU_AUTHORIZE_URL === "string") window.location.href = NDU_AUTHORIZE_URL;
    }
  }, 200);
})();
