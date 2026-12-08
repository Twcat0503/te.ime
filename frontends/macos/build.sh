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

cargo build --manifest-path "$ROOT/Cargo.toml" -p te-capi --release
swift build --package-path "$PKG" -c release -Xlinker -L"$TARGET_DIR/release"
BIN="$(swift build --package-path "$PKG" -c release --show-bin-path)/TeIME"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/TeIME"
cp "$PKG/Resources/Info.plist" "$APP/Contents/Info.plist"
# The binary embeds a dictionary derived from McBopomofo data (MIT) and a word list from
# SCOWLv2, so their notices and licenses go with it (ADR-0013, ADR-0019), at the paths NOTICE
# refers to.
mkdir -p "$APP/Contents/Resources/data/mcbopomofo" "$APP/Contents/Resources/data/scowl"
cp "$ROOT/LICENSE" "$ROOT/NOTICE" "$APP/Contents/Resources/"
cp "$ROOT/data/mcbopomofo/LICENSE.txt" "$APP/Contents/Resources/data/mcbopomofo/"
cp "$ROOT/data/scowl/Copyright" "$APP/Contents/Resources/data/scowl/"
plutil -lint "$APP/Contents/Info.plist"
codesign --force --sign - --timestamp=none "$APP"
codesign --verify --verbose "$APP"
echo "built $APP"

if [ "${1:-}" = "--install" ]; then
    DEST="$HOME/Library/Input Methods"
    mkdir -p "$DEST"
    pkill -x TeIME || true
    rm -rf "$DEST/TeIME.app"
    cp -R "$APP" "$DEST/"
    echo "installed to $DEST/TeIME.app; add it in System Settings → Keyboard → Input Sources (log out/in if it is not listed)"
fi
