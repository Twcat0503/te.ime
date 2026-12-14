# ISSUE-0016: 核心缺少基礎編輯鍵（Delete、Home、End、PageUp、PageDown）與候選雙向翻頁

- 狀態：已解決
- 範圍：core, macos, ibus, fcitx5, windows
- 嚴重度：中
- 建立：2026-12-13
- 解決：2026-12-13

## 現象

目前 `core/te-core/src/key.rs` 的 `Key` 列舉僅定義 `Space`、`Enter`、`Backspace`、`Escape`、`Tab`、`Left`、`Right`、`Up`、`Down`、`Shift`、`Modifier`、`Other`，缺少 `Delete`（向後刪除游標後的單位）、`Home`、`End`、`PageUp`、`PageDown`。此外，`core/te-core/src/engine.rs` 的 `candidate_key` 只能以 `Space` 單向往後翻頁，無法往前翻頁或跳頁。

## 重現／驗證方式

1. 組字區輸入 `su3cl3`（你好）後按 `←` 將游標移到中間，按 `Delete`、`Home`、`End` 無法在組字區內作用（只會被 `dispatch` 最後的 `_ => composing` 吃掉或沒有對應鍵碼）。
2. 在組字區開起多頁候選清單（例如打 `su3` 後按 `↓`），按 `PageUp`／`PageDown` 無法翻頁，按 `Shift+Space` 亦無法往回翻頁。

## 分析

- 依據 [研究 17](../research/17-project-review-and-ime-landscape.md) 盤點：這五個編輯／導覽鍵是日常中文長句編輯與選字的基礎操作，在 [TODO](../../TODO.md) M2 已有「Delete／Home／End／PageUp／PageDown」與「Mac 筆電的翻頁鍵」記載，但尚未落進 `Key`、C ABI 與四個前端的鍵碼轉換。
- 實作需要跨 `te-core`、`te-capi`（重新產生 `te_ime.h`）以及 Windows、macOS（筆電另需支援 `Fn+↑↓` 送出的 PageUp／PageDown）、IBus、Fcitx5 四個前端補齊映射。
- 具體行為與完成條件已寫成提案：[ADR-0032](../adr/0032-editing-keys-and-candidate-navigation.md)（已接受，一併納入左文脈候選排序）。

## 處理紀錄

- 2026-12-13：依 [研究 17](../research/17-project-review-and-ime-landscape.md) 盤點結果建立，並開立 [ADR-0032](../adr/0032-editing-keys-and-candidate-navigation.md)。
- 2026-12-13：維護者接受 [ADR-0032](../adr/0032-editing-keys-and-candidate-navigation.md)。於 `te-core` 新增 `Delete`／`Home`／`End`／`PageUp`／`PageDown`、組字區 `Delete`／`Home`／`End`、候選窗雙向翻頁（`PageUp`／`PageDown`／`Shift+Space`／`Home`／`End`）與左文脈候選排序；更新 `te-capi`（`TE_KEY_DELETE`～`TE_KEY_PAGE_DOWN`）並以容器內 `cbindgen 0.29.4` 重新產生 `te_ime.h`；補齊 Windows（`keymap.rs` 含單元測試）、macOS（`KeyMapper.swift`）、IBus（`engine.c`）與 Fcitx5（`teime.cpp`）鍵碼對應。`cargo test --workspace`、`frontends/windows/build.ps1` 與 Linux 容器建置已驗證；macOS 編譯與四平台實機按鍵（含 Mac 筆電 `Fn` 組合鍵）待實機驗證。
- 2026-12-14：Mac 上 `build.sh` 編譯通過、`swift test` 通過（**已驗證**），在「文字編輯」實際按過組字中的 `Home`／`End`／`Delete` 與候選窗的 `PageDown`、`Shift+Space`（**已驗證**，細節在 [devlog](../devlog/2026-12-14.md)）。`PageUp`、候選窗的 `Home`／`End`／`Delete`、Mac 筆電的 `Fn+↑↓`，以及 Windows、IBus、Fcitx5 的實機按鍵**未驗證**，追蹤在 [TODO](../../TODO.md) M2。狀態維持「已解決」：缺的按鍵已經加上，剩下的是實機驗證。
