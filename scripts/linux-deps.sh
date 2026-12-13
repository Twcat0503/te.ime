#!/bin/sh
# Ubuntu / Debian 建置依賴（Dockerfile 與 CI 共用；需 root）。Rust 由 rustup + rust-toolchain.toml 管理。
# file：CPack 打包 .deb 時算共用函式庫依賴要用（scripts/linux-package.sh）。
set -eu
export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y --no-install-recommends \
    build-essential ca-certificates cmake curl file git ninja-build pkg-config \
    libglib2.0-dev libibus-1.0-dev libgtk-4-dev \
    extra-cmake-modules fcitx5-modules-dev libfcitx5config-dev libfcitx5core-dev libfcitx5utils-dev
