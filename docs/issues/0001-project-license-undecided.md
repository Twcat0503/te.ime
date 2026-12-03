# ISSUE-0001: 專案授權尚未決定

- 狀態：已解決
- 範圍：infra
- 嚴重度：高
- 建立：2026-12-03
- 解決：2026-12-03

## 現象

repo 沒有 `LICENSE`。目前以 `TBD` 佔位的地方：`CMakeLists.txt` 的 `TEIME_LICENSE`（寫進 IBus component XML）、`Cargo.toml` 未設定 `license` 欄位。

## 重現／驗證方式

`grep -rn TBD CMakeLists.txt`；檢查根目錄是否有 `LICENSE`。

## 分析

授權會影響：可參考／引用哪些既有專案（LGPL、GPL、MIT）、詞庫來源能否混用（CC BY-SA 的傳染性）、`cargo-deny` 的允許清單、日後發佈到 Homebrew／Debian 的條件。研究 04 建議程式碼採寬鬆授權（MIT 或 Apache-2.0 雙授權，Rust 生態慣例），資料另行標示。決定權在專案擁有者。

## 處理紀錄

- 2026-12-03：建立。等待專案擁有者決定。決定後需更新 `LICENSE`、`Cargo.toml`（`license`）、`CMakeLists.txt`（`TEIME_LICENSE` 預設值）、ADR-0004 狀態，並加入 cargo-deny／REUSE 檢查。
- 2026-12-03：專案擁有者決定採用 Apache-2.0（[ADR-0007](../adr/0007-project-license-apache-2.md)）。已加入 `LICENSE`、`NOTICE`，更新 `Cargo.toml`、`CMakeLists.txt`，ADR-0004 改為已接受。cargo-deny／REUSE 列入 TODO。
