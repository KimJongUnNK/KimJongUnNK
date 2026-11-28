// Läuft auf jeder Seite des Webportals. Meldet CampusNet „Sitzung abgelaufen“,
// geht es zurück zur Startseite, und die App meldet dich neu an.
// Die App setzt davor `const NDU_WELCOME_URL = "...";` ein.
(() => {
  if (window.__nduPortalSession) return;
  window.__nduPortalSession = true;
  const text = ((document.body && document.body.innerText) || "").toLowerCase();
  if (text.length > 4000) return;
  const expired =
    /(sitzung|session)[^.]{0,80}(abgelaufen|ungültig|nicht mehr gültig|zeitüberschreitung|expired|timed out|timeout|invalid)/.test(text) ||
    /(zeitüberschreitung|timeout)[^.]{0,80}(sitzung|session)/.test(text);
  if (expired && typeof NDU_WELCOME_URL === "string") window.location.href = NDU_WELCOME_URL;
})();
