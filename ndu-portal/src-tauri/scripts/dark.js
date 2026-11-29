// Dunkelmodus für die NDU-Seiten (die selbst keinen haben). Läuft auf jeder Seite schon beim
// Laden. Greift nur, wenn das Fenster dunkel ist (prefers-color-scheme: dark) – das schaltet die
// App über Darstellung → Hell / Dunkel / Wie System, live und ohne Neuladen.
//
// Statt die Seite zu invertieren (verfälscht das NDU-Gelb), färbt das Skript gezielt um:
// helle Flächen → dunkel, dunkle Schrift und Rahmen → hell. Gelbe Flächen bleiben exakt gelb,
// Schrift darauf bleibt schwarz. Alles wird beim Zurückschalten auf hell wieder entfernt.
(() => {
  if (window.__nduPortalDark) return;
  window.__nduPortalDark = true;

  const BG = "#151515";
  const SURFACE = "#1d1d1d";
  const TEXT = "#ececec";
  const MUTED = "#a8a8a8";
  const LINE = "#5a5a5a";
  const MARK = "data-ndu-dark";
  const SKIP = "[data-ndu-dark-skip]";
  const media = window.matchMedia ? window.matchMedia("(prefers-color-scheme: dark)") : null;

  const parse = (c) => {
    const m = /rgba?\(([\d.]+),\s*([\d.]+),\s*([\d.]+)(?:,\s*([\d.]+))?/.exec(c || "");
    return m ? { r: +m[1], g: +m[2], b: +m[3], a: m[4] === undefined ? 1 : +m[4] } : null;
  };
  const lum = ({ r, g, b }) => (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
  const isYellow = (c) => !!c && c.a > 0.5 && c.r > 200 && c.g > 190 && c.b < 120;
  const isLight = (c) => !!c && c.a > 0.05 && lum(c) > 0.82 && !isYellow(c);
  const isGrey = (c) => !!c && Math.max(c.r, c.g, c.b) - Math.min(c.r, c.g, c.b) < 40;

  // Hintergrund, der hinter einem Element tatsächlich zu sehen ist (erster nicht durchsichtiger).
  const backdrop = (el) => {
    for (let n = el; n && n.nodeType === 1; n = n.parentElement) {
      const c = parse(getComputedStyle(n).backgroundColor);
      if (c && c.a > 0.5) return c;
    }
    return null;
  };

  const set = (el, prop, value) => {
    const prev = el.style.getPropertyValue(prop);
    const prevPrio = el.style.getPropertyPriority(prop);
    const saved = JSON.parse(el.getAttribute(MARK) || "{}");
    if (!(prop in saved)) saved[prop] = [prev, prevPrio];
    el.setAttribute(MARK, JSON.stringify(saved));
    el.style.setProperty(prop, value, "important");
  };

  // Farben, die in einem Farbverlauf (background-image) stecken.
  const gradientColors = (img) =>
    (img && img.includes("gradient") ? img.match(/rgba?\([^)]*\)/g) || [] : []).map(parse).filter(Boolean);
  const dist = (a, b) => Math.abs(a.r - b.r) + Math.abs(a.g - b.g) + Math.abs(a.b - b.b);

  // Erst alles so ansehen, wie die Seite es gemeint hat (vor jeder Änderung) …
  const look = (el) => {
    const cs = getComputedStyle(el);
    const bg = parse(cs.backgroundColor);
    const grad = gradientColors(cs.backgroundImage);
    const borders = ["top", "right", "bottom", "left"].map((side) => ({
      side,
      w: parseFloat(cs.getPropertyValue(`border-${side}-width`)),
      c: parse(cs.getPropertyValue(`border-${side}-color`)),
    }));
    return { el, tag: el.tagName, bg, grad, fg: parse(cs.color), borders, back: backdrop(el) };
  };

  // … dann umfärben.
  const darken = (info) => {
    const { el, tag, bg, grad, fg, borders, back } = info;
    if (el.closest(SKIP)) return;
    const field = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT";
    if (isLight(bg)) set(el, "background-color", field ? "#0e0e0e" : (tag === "HTML" || tag === "BODY") ? BG : SURFACE);
    // Heller Farbverlauf (z. B. CampusNet-Knöpfe „Anmelden“) → schlichte dunkle Fläche.
    const lightGradient = grad.length > 0 && grad.every((c) => c.a < 0.05 || lum(c) > 0.6) && !grad.some(isYellow);
    if (lightGradient) {
      set(el, "background-image", "none");
      set(el, "background-color", "#2a2a2a");
    }
    const onYellow = isYellow(bg) || grad.some(isYellow) || (!(bg && bg.a > 0.5) && !lightGradient && isYellow(back));
    // Absichtlich unsichtbare Schrift (gleiche Farbe wie der Grund) bleibt unsichtbar.
    const hidden = fg && back && dist(fg, back) < 24;
    if (hidden) {
      if (isLight(back)) set(el, "color", "transparent");
    } else if (!onYellow) {
      if (fg && lum(fg) < 0.45) set(el, "color", isGrey(fg) && lum(fg) > 0.3 ? MUTED : TEXT);
      for (const { side, w, c } of borders) {
        if (w > 0 && c && c.a > 0.1 && isGrey(c)) set(el, `border-${side}-color`, LINE);
      }
    } else if (isYellow(bg) || grad.some(isYellow)) {
      // Schrift auf Gelb bleibt schwarz, auch wenn ein Elternteil hell gesetzt wurde.
      set(el, "color", "#111");
    }
    if (tag === "INPUT" || tag === "TEXTAREA") set(el, "caret-color", TEXT);
  };

  const apply = (root) => {
    if (!root) return;
    const els = [root, ...root.querySelectorAll("*")].filter((el) => !el.hasAttribute(MARK) || el === root);
    const infos = els.map(look); // alles zuerst ansehen, dann ändern
    if (root === document.documentElement) {
      set(root, "background-color", BG);
      set(root, "color-scheme", "dark");
    }
    for (const info of infos) darken(info);
  };

  const revert = () => {
    for (const el of document.querySelectorAll(`[${MARK}]`)) {
      const saved = JSON.parse(el.getAttribute(MARK) || "{}");
      for (const [prop, [value, prio]] of Object.entries(saved)) {
        if (value) el.style.setProperty(prop, value, prio);
        else el.style.removeProperty(prop);
      }
      el.removeAttribute(MARK);
    }
  };

  const on = () => !!media && media.matches;

  let pending = new Set();
  let scheduled = false;
  const observer = new MutationObserver((records) => {
    if (!on()) return;
    for (const r of records) for (const n of r.addedNodes) if (n.nodeType === 1) pending.add(n);
    if (scheduled) return;
    scheduled = true;
    requestAnimationFrame(() => {
      scheduled = false;
      const nodes = pending;
      pending = new Set();
      for (const n of nodes) if (n.isConnected) apply(n);
    });
  });

  const sync = () => {
    if (on()) {
      apply(document.documentElement);
      observer.observe(document.documentElement, { childList: true, subtree: true });
    } else {
      observer.disconnect();
      revert();
    }
  };

  // Ganz früh schon den Grund dunkel machen, damit beim Laden nichts weiß aufblitzt.
  if (on() && document.documentElement) set(document.documentElement, "background-color", BG);
  if (media) {
    if (media.addEventListener) media.addEventListener("change", sync);
    else if (media.addListener) media.addListener(sync);
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", sync, { once: true });
  else sync();
  window.addEventListener("load", () => on() && apply(document.documentElement), { once: true });
})();
