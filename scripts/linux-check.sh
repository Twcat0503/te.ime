#!/bin/sh
# Linux 一鍵驗證：core 格式／lint／測試 → C header 與原始碼一致 → IBus / Fcitx5 frontend 建置與安裝。
# 用法：sh scripts/linux-check.sh            （完整）
#       SKIP_CORE=1 sh scripts/linux-check.sh （只驗證 header 與 frontends，CI 用）
set -eu
cd "$(dirname "$0")/.."

BUILD_DIR=${BUILD_DIR:-build/linux}

step() { printf '\n==> %s\n' "$*"; }

if [ "${SKIP_CORE:-0}" != 1 ]; then
    step "cargo fmt --check"
    cargo fmt --all --check
    step "cargo clippy"
    cargo clippy --workspace --all-targets -- -D warnings
    step "cargo test"
    cargo test --workspace
fi

step "cbindgen --verify (core/te-capi/include/te_ime.h)"
cbindgen --config core/te-capi/cbindgen.toml --crate te-capi \
    --output core/te-capi/include/te_ime.h --verify

step "cmake configure + build ($BUILD_DIR)"
cmake -S . -B "$BUILD_DIR" -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build "$BUILD_DIR"

step "ctest (settings window choices, Fcitx5 settings entry)"
ctest --test-dir "$BUILD_DIR" --output-on-failure

step "cmake install (staged)"
STAGE="$BUILD_DIR/stage"
rm -rf "$STAGE"
DESTDIR="$STAGE" cmake --install "$BUILD_DIR"
find "$STAGE" -type f | sed "s|$STAGE||" | sort

step "smoke: license files are installed with the frontends"
for package in te-ime-ibus te-ime-fcitx5; do
    for file in LICENSE NOTICE data/mcbopomofo/LICENSE.txt data/scowl/Copyright data/bigram/LICENSE.txt; do
        if [ ! -s "$STAGE/usr/share/doc/$package/$file" ]; then
            echo "missing /usr/share/doc/$package/$file" >&2
            exit 1
        fi
    done
done

step "smoke: input method icons are installed where IBus and Fcitx5 look"
ICONS="$STAGE/usr/share/icons/hicolor/scalable/apps"
for icon in ibus-teime fcitx-teime; do
    if [ ! -s "$ICONS/$icon.svg" ]; then
        echo "missing $ICONS/$icon.svg" >&2
        exit 1
    fi
done
grep -q "<icon>/usr/share/icons/hicolor/scalable/apps/ibus-teime.svg</icon>" \
    "$STAGE/usr/share/ibus/component/teime.xml"
grep -qx "Icon=fcitx-teime" "$STAGE/usr/share/fcitx5/inputmethod/teime.conf"

step "smoke: settings window is installed for both frameworks"
for program in ibus-setup-teime te-ime-fcitx5-settings; do
    "$STAGE/usr/libexec/$program" --version
done
for helper in ibus-teime-plugin te-ime-fcitx5-plugin; do
    "$STAGE/usr/libexec/$helper" --version
done
grep -qx "Exec=/usr/libexec/ibus-setup-teime" "$STAGE/usr/share/applications/ibus-setup-teime.desktop"
grep -q "<setup>/usr/libexec/ibus-setup-teime</setup>" "$STAGE/usr/share/ibus/component/teime.xml"
for conf in addon inputmethod; do
    grep -qx "Configurable=True" "$STAGE/usr/share/fcitx5/$conf/teime.conf"
done

step "smoke: the update timers run the settings programs and are not enabled"
UNITS="$STAGE/usr/lib/systemd/user"
grep -qx 'ExecStart="/usr/libexec/ibus-setup-teime" --background-update' \
    "$UNITS/ibus-teime-update.service"
grep -qx 'ExecStart="/usr/libexec/te-ime-fcitx5-settings" --background-update' \
    "$UNITS/te-ime-fcitx5-update.service"
for unit in ibus-teime-update te-ime-fcitx5-update; do
    grep -qx "OnCalendar=.*" "$UNITS/$unit.timer"
done
if [ -n "$(find "$UNITS" -type l)" ] || [ -d "$UNITS/timers.target.wants" ]; then
    echo "a package must not enable its update timer" >&2
    exit 1
fi

step "smoke: IBus engine runs and links the core"
"$STAGE/usr/libexec/ibus-engine-teime" --version

step "smoke: Fcitx5 addon exports its factory and hides the core C ABI"
ADDON="$STAGE/usr/lib/$(gcc -print-multiarch)/fcitx5/libteime.so"
nm -D --defined-only "$ADDON" | grep -q fcitx_addon_factory_instance
if nm -D --defined-only "$ADDON" | grep -q ' te_'; then
    echo "core C ABI symbols leak from the Fcitx5 addon" >&2
    exit 1
fi
echo "exported: $(nm -D --defined-only "$ADDON" | awk '{print $3}' | tr '\n' ' ')"

step "OK"
