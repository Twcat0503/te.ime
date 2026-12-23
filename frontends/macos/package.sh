#!/bin/sh
# Packs dist/macos/TeIME.app (from build.sh) into dist/te.ime-<version>-macos.pkg, which installs
# it into /Library/Input Methods (docs/adr/0016-beta-release-packaging.md). Unsigned.
# 用法：sh frontends/macos/build.sh && sh frontends/macos/package.sh
set -eu

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
APP="$ROOT/dist/macos/TeIME.app"
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$ROOT/Cargo.toml" | head -n 1)
PKG="$ROOT/dist/te.ime-$VERSION-macos.pkg"

if [ ! -d "$APP" ]; then
    echo "missing $APP; run frontends/macos/build.sh first" >&2
    exit 1
fi
SHORT=$(plutil -extract CFBundleShortVersionString raw "$APP/Contents/Info.plist")
if [ "$SHORT" != "${VERSION%%-*}" ]; then
    echo "Info.plist CFBundleShortVersionString $SHORT does not match Cargo.toml $VERSION" >&2
    exit 1
fi
IDENTIFIER=$(plutil -extract CFBundleIdentifier raw "$APP/Contents/Info.plist")

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
mkdir "$WORK/root"
ditto "$APP" "$WORK/root/TeIME.app"
# Installer would otherwise move the update to wherever a bundle with the same identifier
# already is (for example a development copy), instead of /Library/Input Methods.
pkgbuild --analyze --root "$WORK/root" "$WORK/components.plist"
plutil -replace 0.BundleIsRelocatable -bool NO "$WORK/components.plist"
# An older build installed on purpose must not be skipped silently.
plutil -replace 0.BundleIsVersionChecked -bool NO "$WORK/components.plist"

rm -f "$PKG"
pkgbuild --root "$WORK/root" --component-plist "$WORK/components.plist" \
    --install-location "/Library/Input Methods" \
    --identifier "$IDENTIFIER.pkg" --version "$VERSION" "$PKG"
pkgutil --payload-files "$PKG"
echo "built $PKG"
