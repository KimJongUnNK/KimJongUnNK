#!/usr/bin/env bash
# MathPad II auf dem Mac bauen und nach /Applications installieren (oder aktualisieren).
#
#   ./install-mac.sh                    nimmt src/MathPad-II.html
#   ./install-mac.sh ~/Downloads/MathPad-II.html
#
# Braucht: Xcode Command Line Tools und Rust. Fehlt etwas, sagt das Skript, wie du es holst.
set -euo pipefail
cd "$(dirname "$0")"
ROOT=$PWD
APP_NAME="MathPad II"

die() { printf '\n\033[31m%s\033[0m\n' "$*" >&2; exit 1; }
step() { printf '\n\033[1m▸ %s\033[0m\n' "$*"; }

[ "$(uname)" = Darwin ] || die "Dieses Skript ist für macOS. Unter Windows: update.ps1"

# 1. HTML holen
SRC="${1:-}"
if [ -z "$SRC" ] && [ -f "$HOME/Downloads/MathPad-II.html" ] && \
   { [ ! -f src/MathPad-II.html ] || [ "$HOME/Downloads/MathPad-II.html" -nt src/MathPad-II.html ]; }; then
  SRC="$HOME/Downloads/MathPad-II.html"
fi
if [ -n "$SRC" ]; then
  [ -f "$SRC" ] || die "Nicht gefunden: $SRC"
  mkdir -p src && cp "$SRC" src/MathPad-II.html
  echo "HTML übernommen: $SRC"
fi
[ -f src/MathPad-II.html ] || [ -f src/index.html ] || \
  die "MathPad-II.html fehlt. Leg sie nach $ROOT/src/ oder in ~/Downloads/ oder gib den Pfad mit."

# 2. Werkzeuge
step "Werkzeuge prüfen"
xcode-select -p >/dev/null 2>&1 || die "Xcode Command Line Tools fehlen: xcode-select --install"
if ! command -v cargo >/dev/null 2>&1; then
  [ -x "$HOME/.cargo/bin/cargo" ] || die "Rust fehlt: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
  export PATH="$HOME/.cargo/bin:$PATH"
fi
if ! cargo tauri --version >/dev/null 2>&1; then
  step "Tauri-CLI installieren (einmalig, dauert ein paar Minuten)"
  cargo install tauri-cli --version "^2" --locked
fi

# 3. Bauen (nur für die eigene Architektur, das geht am schnellsten)
step "Bauen"
cd src-tauri
MACOSX_DEPLOYMENT_TARGET=11.0 cargo tauri build --bundles app
BUNDLE="$ROOT/src-tauri/target/release/bundle/macos/$APP_NAME.app"
[ -d "$BUNDLE" ] || die "Build lief durch, aber $BUNDLE fehlt."

# 4. Installieren
step "Installieren"
DEST=/Applications
[ -w "$DEST" ] || DEST="$HOME/Applications"
mkdir -p "$DEST"
osascript -e "tell application \"$APP_NAME\" to quit" >/dev/null 2>&1 || true
sleep 0.5
rm -rf "$DEST/$APP_NAME.app"
ditto "$BUNDLE" "$DEST/$APP_NAME.app"
xattr -cr "$DEST/$APP_NAME.app"
open "$DEST/$APP_NAME.app"
printf '\n\033[32m%s ist installiert: %s\033[0m\n' "$APP_NAME" "$DEST/$APP_NAME.app"
