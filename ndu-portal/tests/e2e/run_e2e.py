#!/usr/bin/env python3
"""End-to-End-Test: startet die echte App (Debug-Build, Linux/WebKitGTK unter Xvfb) gegen einen
Nachbau des NDU-Portals und prüft den kompletten Login-Ablauf.

Braucht root (Zertifikat ins System, /etc/hosts) und: xvfb-run, openssl, WebKitGTK 4.1.
Aufruf (aus ndu-portal/):  sudo python3 tests/e2e/run_e2e.py
Die App vorher bauen:      cargo build --manifest-path src-tauri/Cargo.toml
"""
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "src-tauri" / "target" / "debug" / "ndu-portal"
MOCK = Path(__file__).with_name("mock_ndu.py")
USER, PASS = "62600000", 'pa$$ "wört"'
HOSTS = ("webportal.ndu.ac.at", "dsf.ndu.ac.at")

WORK = Path(tempfile.mkdtemp(prefix="ndu-e2e-"))
failures = []


def sh(*cmd, **kw):
    return subprocess.run(cmd, check=True, capture_output=True, text=True, **kw)


def setup_tls_and_hosts():
    ca_key, ca_crt = WORK / "ca.key", WORK / "ca.crt"
    sh("openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=NDU E2E Test CA",
       "-keyout", ca_key, "-out", ca_crt)
    key, csr, crt = WORK / "srv.key", WORK / "srv.csr", WORK / "srv.crt"
    sh("openssl", "req", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=webportal.ndu.ac.at", "-keyout", key, "-out", csr)
    ext = WORK / "ext.cnf"
    ext.write_text("subjectAltName=" + ",".join(f"DNS:{h}" for h in HOSTS) + "\nextendedKeyUsage=serverAuth\n")
    sh("openssl", "x509", "-req", "-in", csr, "-CA", ca_crt, "-CAkey", ca_key, "-CAcreateserial", "-days", "2",
       "-extfile", ext, "-out", crt)
    shutil.copy(ca_crt, "/usr/local/share/ca-certificates/ndu-e2e-test.crt")
    sh("update-ca-certificates")
    hosts = Path("/etc/hosts").read_text()
    if "# ndu-e2e" not in hosts:
        with open("/etc/hosts", "a") as f:
            f.write("".join(f"127.0.0.1 {h} # ndu-e2e\n" for h in HOSTS))
    return crt, key


def teardown():
    Path("/usr/local/share/ca-certificates/ndu-e2e-test.crt").unlink(missing_ok=True)
    subprocess.run(["update-ca-certificates", "--fresh"], capture_output=True)
    lines = [l for l in Path("/etc/hosts").read_text().splitlines(keepends=True) if "# ndu-e2e" not in l]
    Path("/etc/hosts").write_text("".join(lines))


def events(log):
    if not log.exists():
        return []
    return [json.loads(l) for l in log.read_text().splitlines() if l.strip()]


def names(log):
    return [e["event"] for e in events(log) if e["event"] != "GET"]


def wait_for(log, pred, timeout=40):
    end = time.time() + timeout
    while time.time() < end:
        if pred(names(log)):
            return True
        time.sleep(0.25)
    return False


class Run:
    """Ein Szenario: eigener Server, eigene App mit frischem Profil."""

    def __init__(self, name, crt, key, creds=None, mock_env=None, profile=None, settings=None):
        self.name = name
        self.dir = WORK / name
        self.dir.mkdir()
        self.log = self.dir / "server.log"
        self.creds = self.dir / "credentials.json"
        if creds:
            self.creds.write_text(json.dumps({"username": creds[0], "password": creds[1]}))
        self.profile = profile or (self.dir / "profile")
        self.profile.mkdir(exist_ok=True)
        if settings is not None:
            conf = self.profile / "config" / "dev.kimjongunnk.nduportal"
            conf.mkdir(parents=True, exist_ok=True)
            (conf / "settings.json").write_text(json.dumps(settings))
        env = {**os.environ, **(mock_env or {}), "MOCK_USER": USER, "MOCK_PASS": PASS}
        self.server = subprocess.Popen([sys.executable, "-I", str(MOCK), str(crt), str(key), str(self.log)], env=env)
        if not wait_for(self.log, lambda n: "server_started" in n, 10):
            raise RuntimeError("Mock-Server startet nicht")
        app_env = {k: v for k, v in os.environ.items() if "proxy" not in k.lower()}
        app_env.update({
            "NDU_PORTAL_CREDENTIALS_FILE": str(self.creds),
            "HOME": str(self.profile),
            "XDG_DATA_HOME": str(self.profile / "data"),
            "XDG_CONFIG_HOME": str(self.profile / "config"),
            "XDG_CACHE_HOME": str(self.profile / "cache"),
            "XDG_RUNTIME_DIR": str(self.profile / "run"),
            "WEBKIT_DISABLE_COMPOSITING_MODE": "1",
            "WEBKIT_DISABLE_DMABUF_RENDERER": "1",
            "LIBGL_ALWAYS_SOFTWARE": "1",
            "NO_AT_BRIDGE": "1",
        })
        (self.profile / "run").mkdir(mode=0o700, exist_ok=True)
        self.app_out = open(self.dir / "app.log", "w")
        self.app = subprocess.Popen(
            ["xvfb-run", "-a", "-s", "-screen 0 1400x1000x24", "dbus-run-session", "--", str(APP)],
            env=app_env, stdout=self.app_out, stderr=subprocess.STDOUT, start_new_session=True)

    def stop(self):
        for p in (self.app,):
            try:
                os.killpg(p.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
        try:
            self.app.wait(10)
        except subprocess.TimeoutExpired:
            os.killpg(self.app.pid, signal.SIGKILL)
        self.server.terminate()
        self.server.wait(5)
        self.app_out.close()

    def check(self, ok, what):
        status = "ok " if ok else "FEHLER"
        print(f"  [{status}] {what}")
        if not ok:
            failures.append(f"{self.name}: {what}")
            print("    Server-Ereignisse:", names(self.log))
            tail = (self.dir / "app.log").read_text()[-1500:]
            print("    App-Ausgabe (Ende):\n      " + tail.replace("\n", "\n      "))


def login_posts(log):
    return [e for e in events(log) if e["event"] == "login_post"]


def main():
    if os.geteuid() != 0:
        sys.exit("Bitte als root ausführen (Zertifikat und /etc/hosts).")
    if not APP.exists():
        sys.exit(f"App fehlt: {APP} – erst `cargo build` in src-tauri.")
    crt, key = setup_tls_and_hosts()
    try:
        print("0) Start: App bleibt auf der Startseite, bis du „Anmelden“ klickst")
        r = Run("start_startseite", crt, key, creds=(USER, PASS), mock_env={"MOCK_USER_CLICKS": "0"})
        try:
            r.check(wait_for(r.log, lambda n: "welcome" in n, 30), "öffnet die Startseite")
            time.sleep(6)
            n = names(r.log)
            r.check(n == ["server_started", "welcome"], f"klickt nicht selbst „Anmelden“ ({n})")
        finally:
            r.stop()

        print("1) Erster Start: du tippst selbst, die App merkt sich die Daten")
        r = Run("erster_start", crt, key, creds=None, mock_env={"MOCK_SIMULATE_USER": "1"})
        try:
            r.check(wait_for(r.log, lambda n: "portal_home" in n), "landet nach dem Login im Portal")
            n = names(r.log)
            r.check(n[:3] == ["server_started", "welcome", "login_page"], f"Startseite -> du klickst „Anmelden“ -> Login ({n[:4]})")
            posts = login_posts(r.log)
            r.check(len(posts) == 1 and posts[0]["ok"], "genau ein Login, von dir getippt")
            time.sleep(1)
            saved = json.loads(r.creds.read_text()) if r.creds.exists() else {}
            r.check(saved == {"username": USER, "password": PASS}, "Zugangsdaten wurden gespeichert (auch mit Sonderzeichen)")
        finally:
            r.stop()

        print("1b) Erst vertippt, dann richtig: nur das richtige Passwort wird gemerkt")
        r = Run("vertippt", crt, key, creds=None, mock_env={"MOCK_SIMULATE_USER": "wrong-then-right"})
        try:
            r.check(wait_for(r.log, lambda n: "login_post" in n, 30), "erster (falscher) Versuch abgeschickt")
            time.sleep(0.8)
            r.check(not r.creds.exists(), "falsches Passwort wurde NICHT gespeichert")
            r.check(wait_for(r.log, lambda n: "portal_home" in n, 30), "zweiter Versuch landet im Portal")
            posts = login_posts(r.log)
            r.check([p["ok"] for p in posts] == [False, True], f"genau zwei Versuche: falsch, richtig ({[p['ok'] for p in posts]})")
            time.sleep(1)
            saved = json.loads(r.creds.read_text()) if r.creds.exists() else {}
            r.check(saved == {"username": USER, "password": PASS}, "gespeichert ist das richtige Passwort")
        finally:
            r.stop()

        print("2) Gespeicherte Daten: Login-Seite zeigt sie zum Kopieren, NICHTS wird abgeschickt")
        r = Run("nichts_automatisch", crt, key, creds=(USER, PASS))
        try:
            r.check(wait_for(r.log, lambda n: "login_page" in n, 30), "Login-Seite nach deinem Klick auf „Anmelden“")
            time.sleep(6)
            r.check(login_posts(r.log) == [], f"kein automatischer Login ({len(login_posts(r.log))} Versuche)")
        finally:
            r.stop()

        print("2a) Kasten: selbst eintragen und speichern merkt sich die App")
        r = Run("kasten_speichern", crt, key, creds=None, mock_env={"MOCK_PANEL_SAVE": "1"})
        try:
            r.check(wait_for(r.log, lambda n: "login_page" in n, 30), "Login-Seite")
            end = time.time() + 15
            while time.time() < end and not r.creds.exists():
                time.sleep(0.25)
            saved = json.loads(r.creds.read_text()) if r.creds.exists() else {}
            r.check(saved == {"username": USER, "password": PASS}, "„Speichern“ im Kasten speichert (App-Rechte für die Login-Seite passen)")
            r.check(login_posts(r.log) == [], "und schickt dabei nichts ab")
        finally:
            r.stop()

        print("2b) Nach dem Login wieder die Willkommensseite (mit Sitzung): App bleibt ruhig")
        r = Run("startseite_mit_sitzung", crt, key, creds=None, mock_env={"MOCK_HOME_IS_WELCOME": "1", "MOCK_SIMULATE_USER": "1"})
        try:
            r.check(wait_for(r.log, lambda n: "portal_home" in n, 30), "landet im Portal")
            time.sleep(6)
            n = names(r.log)
            r.check(n.count("portal_home") == 1 and n.count("welcome") == 1 and n.count("authorize_silent") == 0,
                    f"keine Schleife: klickt nicht erneut „Anmelden“ ({n})")
        finally:
            r.stop()

        print("3) „Ohne App-Zusätze“: Login klappt ohne jedes App-Skript")
        r = Run("ohne_zusaetze", crt, key, creds=None, mock_env={"MOCK_SIMULATE_USER": "1"}, settings={"plain": True})
        try:
            r.check(wait_for(r.log, lambda n: "portal_home" in n, 30), "selbst getippter Login landet im Portal")
            time.sleep(1)
            r.check(not r.creds.exists(), "keine App-Skripte aktiv (nichts gemerkt)")
        finally:
            r.stop()

        print("4) Sitzung abgelaufen: App geht zur Startseite, ein Klick auf „Anmelden“ reicht")
        r = Run("sitzung_abgelaufen", crt, key, creds=None,
                mock_env={"MOCK_EXPIRE_ONCE": "1", "MOCK_USER_CLICKS": "2", "MOCK_SIMULATE_USER": "1"})
        try:
            r.check(wait_for(r.log, lambda n: "portal_home" in n, 40), "landet nach „Sitzung abgelaufen“ wieder im Portal")
            n = names(r.log)
            r.check("portal_expired_shown" in n and n.count("welcome") >= 2, "über die Startseite neu angemeldet")
        finally:
            r.stop()

        print("5) Selbst abgemeldet: App meldet dich NICHT gleich wieder an")
        r = Run("abmelden", crt, key, creds=None, mock_env={"MOCK_LOGOUT_AFTER_HOME": "1", "MOCK_SIMULATE_USER": "1"})
        try:
            r.check(wait_for(r.log, lambda n: "idp_logout" in n and n.count("welcome") >= 2, 40), "Abmelden führt zur Startseite")
            time.sleep(5)
            n = names(r.log)
            r.check(n.count("login_page") == 1 and n.count("portal_home") == 1, f"bleibt abgemeldet ({n})")
        finally:
            r.stop()
    finally:
        teardown()

    if failures:
        print(f"\n{len(failures)} Prüfung(en) rot. Logs: {WORK}")
        sys.exit(1)
    print("\nAlle End-to-End-Prüfungen grün.")
    shutil.rmtree(WORK, ignore_errors=True)


if __name__ == "__main__":
    main()
