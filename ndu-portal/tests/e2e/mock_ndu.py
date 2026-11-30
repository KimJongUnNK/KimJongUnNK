#!/usr/bin/env python3
"""Nachbau von webportal.ndu.ac.at (CampusNet) und dsf.ndu.ac.at (IdentityServer) für den
End-to-End-Test. Läuft per HTTPS auf 127.0.0.1:443; /etc/hosts zeigt beide Namen dorthin.

Ablauf wie beim echten Portal:
  Startseite --"Anmelden"--> /IdentityServer/connect/authorize --(kein Login-Cookie)--> Account/Login
  Account/Login (POST, richtig) --> authorize/callback --> CampusNet LOGINCHECK?code=… --> MLSSTART

Jedes Ereignis landet als JSON-Zeile in der Log-Datei (argv[3]); der Test liest sie.
Einstellungen per Umgebung:
  MOCK_USER / MOCK_PASS    richtige Zugangsdaten
  MOCK_SIMULATE_USER=1     die Login-Seite tippt selbst (wie ein Mensch) und schickt ab
  MOCK_EXPIRE_ONCE=1       erste Portal-Seite meldet „Sitzung abgelaufen“
"""
import html
import json
import os
import ssl
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, quote, urlencode, urlparse

CERT, KEY, LOG = sys.argv[1], sys.argv[2], sys.argv[3]
USER = os.environ.get("MOCK_USER", "62600000")
PASS = os.environ.get("MOCK_PASS", 'pa$$ "wört"')
# "1": tippt richtig. "wrong-then-right": vertippt sich erst, auf der Fehlerseite dann richtig.
SIMULATE_USER = os.environ.get("MOCK_SIMULATE_USER", "")
EXPIRE_ONCE = {"left": os.environ.get("MOCK_EXPIRE_ONCE") == "1"}
LOGOUT_AFTER_HOME = os.environ.get("MOCK_LOGOUT_AFTER_HOME") == "1"
# Nach dem Login auf die Willkommensseite MIT Sitzung (statt MLSSTART), wie manche CampusNet-Installationen.
HOME_IS_WELCOME = os.environ.get("MOCK_HOME_IS_WELCOME") == "1"
# So oft klickt ein simulierter Mensch auf der Startseite selbst „Anmelden“ (die App tut das nicht).
USER_CLICKS = {"left": int(os.environ.get("MOCK_USER_CLICKS", "1"))}
# Der simulierte Mensch trägt die Daten in den Kasten der App ein und klickt „Speichern“.
PANEL_SAVE = os.environ.get("MOCK_PANEL_SAVE") == "1"

PORTAL = "https://webportal.ndu.ac.at"
IDP = "https://dsf.ndu.ac.at"
WELCOME_PATH = "/scripts/mgrqispi.dll?APPNAME=CampusNet&PRGNAME=EXTERNALPAGES&ARGUMENTS=-N000000000000001,-N000299,-AHomedeWelcome"
REDIRECT_URI = PORTAL + "/scripts/mgrqispi.dll?APPNAME=CampusNet&PRGNAME=LOGINCHECK&ARGUMENTS=-N000000000000001,ids_mode&ids_mode=Y"
AUTHORIZE_QS = urlencode({
    "client_id": "ClassicWeb", "scope": "openid DSF email", "response_mode": "query",
    "response_type": "code", "ui_locales": "de", "redirect_uri": REDIRECT_URI,
}, quote_via=quote)


def log(event, **kw):
    with open(LOG, "a") as f:
        f.write(json.dumps({"t": time.time(), "event": event, **kw}) + "\n")


WELCOME = f"""<!doctype html><html><head><meta charset="utf-8"><title>NDU Webportal</title></head><body>
<div id="header"><a href="#">Home</a> <a href="#">Infomaterial</a> <a href="#">Bewerbung</a></div>
<div style="text-align:right"><a class="link_button" href="{IDP}/IdentityServer/connect/authorize?{AUTHORIZE_QS}">Anmelden</a>
<a class="link_button" href="#">Passwort vergessen</a></div>
<h1>Willkommen im Webportal der NEW DESIGN UNIVERSITY</h1>
<p>Bitte melden Sie sich oben rechts auf dieser Seite mit Ihrem Account an.</p>
<p><a id="fb" href="https://www.facebook.com/ndu.ac.at" target="_blank">Facebook</a></p>
</body></html>"""


def login_page(return_url, error=False, username=""):
    err = ""
    if error:
        err = ('<div class="alert alert-danger"><strong>Error</strong><div class="danger validation-summary-errors">'
               "<ul><li>Ungültiger Benutzername oder Passwort</li></ul></div></div>")
    simulate = ""
    typed = None
    if SIMULATE_USER == "1" and not error:
        typed = PASS
    elif SIMULATE_USER == "wrong-then-right":
        typed = PASS if error else PASS + "x"
    if typed is not None:
        # Simuliert einen Menschen: tippt nach kurzer Zeit und schickt das Formular ab.
        simulate = f"""<script>setTimeout(() => {{
  const set = (el, v) => {{ el.value = v; el.dispatchEvent(new Event('input', {{bubbles:true}})); }};
  set(document.getElementById('Input_Username'), {json.dumps(USER)});
  set(document.getElementById('Input_Password'), {json.dumps(typed)});
  document.querySelector('button[value=login]').click();
}}, 1500);</script>"""
    if PANEL_SAVE:
        simulate += f"""<script>(function wait() {{
  const h = document.getElementById('ndu-portal-host');
  const p = h && h.shadowRoot && h.shadowRoot.getElementById('ndu-portal-panel');
  if (!p) return setTimeout(wait, 200);
  p.querySelector('#ndu-portal-user').value = {json.dumps(USER)};
  p.querySelector('#ndu-portal-pass').value = {json.dumps(PASS)};
  p.querySelector('[data-save]').click();
}})();</script>"""
    return f"""<!doctype html><html><head><meta charset="utf-8"><title>Login</title></head><body>
<h1>Login</h1>{err}
<div class="card"><div class="card-header"><h2>Lokaler Login</h2></div><div class="card-body">
<form method="post" action="/IdentityServer/Account/Login">
  <input type="hidden" id="Input_ReturnUrl" name="Input.ReturnUrl" value="{html.escape(return_url)}">
  <div class="form-group"><label for="Input_Username">Benutzername</label>
    <input class="form-control" placeholder="Benutzername" id="Input_Username" name="Input.Username" value="{html.escape(username)}" autofocus></div>
  <div class="form-group"><label for="Input_Password">Passwort</label>
    <input type="password" class="form-control" placeholder="Passwort" id="Input_Password" name="Input.Password" autocomplete="off"></div>
  <div class="form-group"><div class="form-check">
    <input class="form-check-input" type="checkbox" id="Input_RememberLogin" name="Input.RememberLogin" value="true">
    <label class="form-check-label" for="Input_RememberLogin">Angemeldet bleiben</label></div></div>
  <button class="btn btn-secondary" name="Input.Button" value="cancel">Abbrechen</button>
  <button class="btn btn-primary" name="Input.Button" value="login">Login</button>
  <input name="__RequestVerificationToken" type="hidden" value="tok123">
</form></div></div>{simulate}</body></html>"""


def portal_page(title, body):
    return (f'<!doctype html><html><head><meta charset="utf-8"><title>{title}</title></head><body>'
            f'<div id="logoutButton"><a href="{PORTAL}/scripts/mgrqispi.dll?APPNAME=CampusNet&PRGNAME=LOGOUT&ARGUMENTS=-N424242,-N000000">Abmelden</a></div>'
            f"{body}</body></html>")


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def host(self):
        return (self.headers.get("Host") or "").split(":")[0].lower()

    def cookies(self):
        out = {}
        for part in (self.headers.get("Cookie") or "").split(";"):
            if "=" in part:
                k, v = part.strip().split("=", 1)
                out[k] = v
        return out

    def send(self, code=200, body="", headers=()):
        data = body.encode()
        self.send_response(code)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        for k, v in headers:
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(data)

    def redirect(self, location, headers=()):
        self.send(302, "", [("Location", location), *headers])

    def do_GET(self):
        u = urlparse(self.path)
        q = {k: v[0] for k, v in parse_qs(u.query).items()}
        h = self.host()
        log("GET", host=h, path=u.path, prg=q.get("PRGNAME"), ua=self.headers.get("User-Agent", ""))

        if h == "webportal.ndu.ac.at":
            prg = q.get("PRGNAME", "")
            if prg == "EXTERNALPAGES" and q.get("ARGUMENTS", "").startswith("-N424242"):
                if self.cookies().get("cnsc") != "sess424242":
                    return self.send(200, portal_page("Fehler", "<p>Keine Berechtigung</p>"))
                log("portal_home")
                return self.send(200, portal_page("Willkommen", "<h1>Willkommen im Webportal, Test Student!</h1>"))
            if u.path == "/" or prg == "EXTERNALPAGES":
                log("welcome")
                page = WELCOME
                if USER_CLICKS["left"] > 0:
                    USER_CLICKS["left"] -= 1
                    page = page.replace("</body>", "<script>setTimeout(() => document.querySelector('a.link_button').click(), 1000);</script></body>")
                return self.send(200, page)
            if prg == "LOGINCHECK":
                if q.get("code") != "code-ok":
                    return self.send(400, "kein code")
                log("portal_login_ok")
                home = ("/scripts/mgrqispi.dll?APPNAME=CampusNet&PRGNAME=EXTERNALPAGES&ARGUMENTS=-N424242,-N000299,-AHomedeWelcome"
                        if HOME_IS_WELCOME else "/scripts/mgrqispi.dll?APPNAME=CampusNet&PRGNAME=MLSSTART&ARGUMENTS=-N424242,-N000019,")
                return self.redirect(PORTAL + home,
                                     [("Set-Cookie", "cnsc=sess424242; Path=/; Secure; HttpOnly")])
            if prg == "MLSSTART":
                if self.cookies().get("cnsc") != "sess424242":
                    return self.send(200, portal_page("Fehler", "<p>Keine Berechtigung</p>"))
                if EXPIRE_ONCE["left"]:
                    EXPIRE_ONCE["left"] = False
                    log("portal_expired_shown")
                    return self.send(200, portal_page("Timeout", "<h1>Ihre Sitzung ist abgelaufen.</h1><p>Bitte melden Sie sich erneut an.</p>"))
                log("portal_home")
                click = ""
                if LOGOUT_AFTER_HOME:
                    click = "<script>setTimeout(() => document.querySelector('#logoutButton a').click(), 1000);</script>"
                return self.send(200, portal_page("Startseite", "<h1>Herzlich willkommen, Test Student!</h1>" + "<p>Lehrveranstaltungen</p>" * 20 + click))
            if prg == "LOGOUT":
                log("portal_logout")
                return self.redirect(IDP + "/IdentityServer/connect/endsession",
                                     [("Set-Cookie", "cnsc=; Path=/; Max-Age=0")])
            return self.send(404, "nicht gefunden")

        if h == "dsf.ndu.ac.at":
            if u.path == "/IdentityServer/connect/authorize":
                if q.get("client_id") != "ClassicWeb" or q.get("redirect_uri") != REDIRECT_URI:
                    log("authorize_bad_params", q=q)
                    return self.send(400, "falsche Parameter")
                if self.cookies().get("idsrv") == "ok":
                    log("authorize_silent")
                    return self.redirect(REDIRECT_URI + "&code=code-ok")
                ret = "/IdentityServer/connect/authorize/callback?" + u.query
                return self.redirect("/IdentityServer/Account/Login?ReturnUrl=" + quote(ret, safe=""))
            if u.path == "/IdentityServer/connect/authorize/callback":
                if self.cookies().get("idsrv") != "ok":
                    return self.send(401, "nicht angemeldet")
                return self.redirect(REDIRECT_URI + "&code=code-ok")
            if u.path == "/IdentityServer/Account/Login":
                log("login_page")
                return self.send(200, login_page(q.get("ReturnUrl", "")))
            if u.path == "/IdentityServer/connect/endsession":
                log("idp_logout")
                return self.redirect(PORTAL + WELCOME_PATH, [("Set-Cookie", "idsrv=; Path=/; Max-Age=0")])
        return self.send(404, "nicht gefunden")

    def do_POST(self):
        u = urlparse(self.path)
        n = int(self.headers.get("Content-Length") or 0)
        form = {k: v[0] for k, v in parse_qs(self.rfile.read(n).decode(), keep_blank_values=True).items()}
        if self.host() == "dsf.ndu.ac.at" and u.path == "/IdentityServer/Account/Login":
            ok = (form.get("Input.Button") == "login" and form.get("Input.Username") == USER
                  and form.get("Input.Password") == PASS and form.get("__RequestVerificationToken") == "tok123")
            log("login_post", ok=ok, button=form.get("Input.Button"), username=form.get("Input.Username"),
                remember=form.get("Input.RememberLogin"))
            if not ok:
                return self.send(200, login_page(form.get("Input.ReturnUrl", ""), error=True,
                                                 username=form.get("Input.Username", "")))
            # Session-Cookie (ohne Ablauf): nach einem Neustart der App ist es weg, wie beim echten Portal.
            return self.redirect(form["Input.ReturnUrl"], [("Set-Cookie", "idsrv=ok; Path=/IdentityServer; Secure; HttpOnly")])
        return self.send(404, "nicht gefunden")


if __name__ == "__main__":
    srv = ThreadingHTTPServer(("127.0.0.1", 443), H)
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(CERT, KEY)
    srv.socket = ctx.wrap_socket(srv.socket, server_side=True)
    log("server_started")
    srv.serve_forever()
