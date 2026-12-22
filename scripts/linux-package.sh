#!/bin/sh
# Builds the Debian packages te-ime-ibus and te-ime-fcitx5 with CPack into dist/linux/, then
# shows what each one installs and depends on (docs/adr/0016-beta-release-packaging.md).
# 用法：sh scripts/linux-package.sh（需要 scripts/linux-deps.sh 的依賴與 rustup）
set -eu
cd "$(dirname "$0")/.."

BUILD_DIR=${BUILD_DIR:-build/package}
OUT=dist/linux

cmake -S . -B "$BUILD_DIR" -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build "$BUILD_DIR"

rm -rf "$OUT"
mkdir -p "$OUT"
cpack --config "$BUILD_DIR/CPackConfig.cmake" -G DEB -B "$PWD/$OUT"
rm -rf "$OUT/_CPack_Packages"

for deb in "$OUT"/*.deb; do
    printf '\n==> %s\n' "$deb"
    dpkg-deb --field "$deb" Package Version Architecture Depends Recommends
    dpkg-deb --contents "$deb"
done
