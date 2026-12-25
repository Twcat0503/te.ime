#!/bin/sh
# Builds TeIME.app: Rust static library → SwiftPM executable → .app bundle → ad-hoc signature.
# 用法：sh frontends/macos/build.sh            → dist/macos/TeIME.app
#       sh frontends/macos/build.sh --install  → 另外安裝到 ~/Library/Input Methods 並重啟輸入法程序
# 目前只建本機架構；universal binary 與 Developer ID 簽章／公證見 TODO.md。
set -eu

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
PKG="$ROOT/frontends/macos"
APP="$ROOT/dist/macos/TeIME.app"
TARGET_DIR=${CARGO_TARGET_DIR:-$ROOT/target}
MIN_MACOS=$(plutil -extract LSMinimumSystemVersion raw "$PKG/Resources/Info.plist")
SDK=$(xcrun --sdk macosx --show-sdk-version)

# macOS picks the look of the windows by the SDK recorded in the executable. Before 26 that is
# the old one on every system, so an older Xcode would silently change what users see.
if [ "${SDK%%.*}" -lt 26 ]; then
    echo "macOS SDK $SDK is too old; te.ime needs Xcode or the Command Line Tools 26 or later" >&2
    exit 1
fi

cargo build --manifest-path "$ROOT/Cargo.toml" -p te-capi --release
cargo build --manifest-path "$ROOT/Cargo.toml" -p te-plugin --release
# SwiftPM's Swift Build engine records the deployment target as the SDK; name both.
swift build --package-path "$PKG" -c release -Xlinker -L"$TARGET_DIR/release" \
    -Xlinker -platform_version -Xlinker macos -Xlinker "$MIN_MACOS" -Xlinker "$SDK"
BIN="$(swift build --package-path "$PKG" -c release --show-bin-path)/TeIME"
RECORDED=$(xcrun vtool -show-build "$BIN" | awk '$1 == "minos" || $1 == "sdk" { printf "%s ", $2 }')
if [ "$RECORDED" != "$MIN_MACOS $SDK " ]; then
    echo "$BIN records macOS and SDK '$RECORDED', expected '$MIN_MACOS $SDK '" >&2
    exit 1
fi

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Helpers" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/TeIME"
cp "$TARGET_DIR/release/te-plugin" "$APP/Contents/Helpers/te-plugin"
cp "$PKG/Resources/Info.plist" "$APP/Contents/Info.plist"
cp -R "$PKG/Resources/"*.lproj "$APP/Contents/Resources/"
# The settings window runs it as root to install an update (ADR-0051).
cp "$PKG/install-update.sh" "$APP/Contents/Resources/"
# Drawn at build time like the Windows icon, so the repo keeps no image file.
swift "$PKG/make-icon.swift" "$APP/Contents/Resources/MenuIcon.pdf" "$APP/Contents/Resources/AppIcon.icns"
# The binary embeds a dictionary derived from McBopomofo data (MIT) and a word list from
# SCOWLv2, so their notices and licenses go with it (ADR-0013, ADR-0019), at the paths NOTICE
# refers to.
mkdir -p "$APP/Contents/Resources/data/mcbopomofo" "$APP/Contents/Resources/data/scowl" "$APP/Contents/Resources/data/bigram"
cp "$ROOT/LICENSE" "$ROOT/NOTICE" "$APP/Contents/Resources/"
cp "$ROOT/data/mcbopomofo/LICENSE.txt" "$APP/Contents/Resources/data/mcbopomofo/"
cp "$ROOT/data/scowl/Copyright" "$APP/Contents/Resources/data/scowl/"
cp "$ROOT/data/bigram/LICENSE.txt" "$APP/Contents/Resources/data/bigram/"
plutil -lint "$APP/Contents/Info.plist" "$APP/Contents/Resources/"*.lproj/InfoPlist.strings
codesign --force --sign - --timestamp=none "$APP/Contents/Helpers/te-plugin"
codesign --force --sign - --timestamp=none "$APP"
codesign --verify --deep --verbose "$APP"
echo "built $APP"

if [ "${1:-}" = "--install" ]; then
    DEST="$HOME/Library/Input Methods"
    mkdir -p "$DEST"
    pkill -x TeIME || true
    rm -rf "$DEST/TeIME.app"
    cp -R "$APP" "$DEST/"
    echo "installed to $DEST/TeIME.app; add it in System Settings → Keyboard → Input Sources (log out/in if it is not listed)"
fi
