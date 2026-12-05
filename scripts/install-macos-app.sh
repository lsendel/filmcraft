#!/usr/bin/env bash
# Assemble, ad-hoc sign, and install /Applications/FilmCraft.app from target/release/filmcraft.
# Registers `.fcproj` document associations with macOS Launch Services.
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CRAFT_FONTS_DIR="${CRAFT_FONTS_DIR:-${HOME}/projects/craft-fonts}"
INSTALL_APP="${INSTALL_APP:-/Applications/FilmCraft.app}"
BIN="$REPO_DIR/target/release/filmcraft"

if [ ! -x "$BIN" ]; then
  echo "error: release binary not found at $BIN (build first)" >&2
  exit 1
fi

VERSION="$(awk '
  /^\[/ { in_pkg = ($0 == "[workspace.package]"); next }
  in_pkg && $1 == "version" { gsub(/[" ]/, "", $3); print $3; exit }
' "$REPO_DIR/Cargo.toml")"
if [ -z "$VERSION" ]; then
  echo "error: could not parse [workspace.package] version from Cargo.toml" >&2
  exit 1
fi
SHORT_VERSION="${VERSION%%-*}"
BUILD_SHA="$(git -C "$REPO_DIR" rev-parse --short=12 HEAD 2>/dev/null || echo unknown)"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
APP="$STAGE/FilmCraft.app"

mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/FilmCraft"
chmod 755 "$APP/Contents/MacOS/FilmCraft"
cp "$REPO_DIR/assets/app-icon/filmcraft.icns" "$APP/Contents/Resources/FilmCraft.icns"
if [ -f "$REPO_DIR/NOTICE" ]; then
  cp "$REPO_DIR/NOTICE" "$APP/Contents/Resources/"
fi
if [ -d "$CRAFT_FONTS_DIR/fonts" ]; then
  for lic in "$CRAFT_FONTS_DIR"/fonts/*/OFL.txt; do
    [ -f "$lic" ] || continue
    family="$(basename "$(dirname "$lic")")"
    cp "$lic" "$APP/Contents/Resources/OFL-${family}.txt"
  done
fi

sed -e "s/@VERSION@/${VERSION}/g" \
    -e "s/@SHORT_VERSION@/${SHORT_VERSION}/g" \
    -e "s/@BUILD_SHA@/${BUILD_SHA}/g" \
    "$REPO_DIR/packaging/macos/Info.plist.in" > "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist" >/dev/null
printf 'APPL????' > "$APP/Contents/PkgInfo"

# Sign inside-out (ad-hoc local signature with microphone entitlement)
ENTITLEMENTS="$REPO_DIR/packaging/macos/entitlements.plist"
codesign --force --sign - --timestamp=none --entitlements "$ENTITLEMENTS" "$APP/Contents/MacOS/FilmCraft"
codesign --force --sign - --timestamp=none --entitlements "$ENTITLEMENTS" "$APP"
codesign --verify --strict --deep --verbose=2 "$APP"

# Install into /Applications cleanly
APP_PARENT="$(dirname "$INSTALL_APP")"
TMP_DEST="$APP_PARENT/.FilmCraft.app.new.$$"
rm -rf "$TMP_DEST"
ditto "$APP" "$TMP_DEST"
rm -rf "$INSTALL_APP"
mv "$TMP_DEST" "$INSTALL_APP"

LSREGISTER="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
if [ -x "$LSREGISTER" ]; then
  "$LSREGISTER" -f "$INSTALL_APP" || true
fi

echo "==> Installed $INSTALL_APP (version $VERSION, commit $BUILD_SHA)"
