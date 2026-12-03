# ADR-0007: 專案授權採用 Apache-2.0

- 狀態：已接受
- 日期：2026-12-03
- 範圍：infra
- 取代：—

## 背景

[ISSUE-0001](../issues/0001-project-license-undecided.md)：授權會影響可參考哪些專案、詞庫來源能否混用、依賴的允許清單與日後的發佈管道。研究 [04](../research/04-engine-and-dictionary.md) 建議程式碼採寬鬆授權，資料另行標示。

## 決策

- 專案程式碼與文件採用 **Apache-2.0**（專案擁有者 2026-12-03 決定）。
- 根目錄放 Apache-2.0 原文 `LICENSE`（取自 apache.org，未修改）與 `NOTICE`。
- 標示位置：`Cargo.toml` 的 `license`、`CMakeLists.txt` 的 `TEIME_LICENSE`（IBus component 會顯示）。
- 第三方資料或程式碼要求的標示（例如 CNS11643 的來源標示）寫進 `NOTICE`，並在 [data-sources](../data-sources.md) 登記。

## 考慮過的選項

- MIT：更短，但沒有明確的專利授權條款。
- MIT／Apache-2.0 雙授權（Rust 生態慣例）：彈性最大，但本專案不發佈到 crates.io，單一授權較單純。
- GPL／LGPL：可直接參考更多既有輸入法程式碼，但限制下游使用；與「授權乾淨」的方向不符。

## 後果

- 仍然不可複製 GPL／LGPL／MulanPSL 程式碼（Apache-2.0 專案不能納入 GPL 程式碼）；MIT、BSD、Apache-2.0 程式碼可引用，但要保留其版權聲明。
- 動態連結 IBus、Fcitx5（LGPL）與 Apple 系統框架不受影響。
- CC BY-SA 資料若要放進發佈產物，衍生詞庫須維持 CC BY-SA，與程式碼授權分開標示（[ADR-0004](0004-license-clean-data.md)）。
- 之後加入 `cargo-deny`（依賴授權允許清單）與 REUSE（逐檔 SPDX）檢查。
