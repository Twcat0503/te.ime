# ISSUE-0007: Windows 上沒有 MSVC Build Tools 時無法在本機建置核心

- 狀態：已解決
- 範圍：infra
- 嚴重度：中
- 建立：2026-12-03
- 解決：2026-12-03

## 現象

在沒有 Visual Studio Build Tools（MSVC linker）的 Windows 上，rustup 預設的 MSVC 工具鏈無法連結，`cargo` 建置失敗。這時 Rust 只能在 Docker（`compose.yaml` 的 `linux` service）裡跑，VS Code 的 rust-analyzer 無法運作，修改核心時沒有即時錯誤提示。

## 重現／驗證方式

在沒有 VS Build Tools 的 Windows 上以 rustup 預設值安裝後執行 `cargo test --workspace`：連結階段找不到 `link.exe`。

## 分析

可選方案：

1. 安裝 Visual Studio Build Tools（約數 GB），使用 MSVC 工具鏈，與 CI 的 windows-2025 相同。
2. 以 GNU host 安裝 rustup（`x86_64-pc-windows-gnu`）：不需 VS Build Tools，純 Rust 的核心可以編譯與測試；之後若要連結 C 函式庫可能不夠。
3. 只用 Docker 或 Linux 實機開發核心；VS Code 可改用 Dev Containers 擴充在容器內執行 rust-analyzer。

`rust-toolchain.toml` 會讓 rustup 自動安裝固定版本 1.100.1，任何方案都不需手動選版本。

## 處理紀錄

- 2026-12-03：建立。
- 2026-12-03：維護者的 Windows 環境採方案 2：從 static.rust-lang.org 下載 GNU 版 `rustup-init.exe`（核對官方 SHA-256），以 `--default-host x86_64-pc-windows-gnu --default-toolchain none` 安裝，再由 `rust-toolchain.toml` 安裝 1.100.1。`cargo fmt`、`cargo clippy -D warnings`、`cargo test --workspace` 全部通過。CI 的 windows-2025 仍用預設的 MSVC，兩者都會被測到。做法寫進 [CONTRIBUTING.md](../../CONTRIBUTING.md#windows)。
