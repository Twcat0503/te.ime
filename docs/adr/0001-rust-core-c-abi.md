# ADR-0001: 共用核心採 Rust，經 C ABI 提供給各平台

- 狀態：已接受
- 日期：2026-12-03
- 範圍：core
- 取代：—

## 背景

要在 macOS 與 Linux（IBus、Fcitx5）提供「完全相同」的輸入行為。若每個平台各寫一份邏輯，行為一定會漂移。各平台的外殼語言不同：macOS 是 Swift，Fcitx5 是 C++，IBus 是 C／GObject。決定當時的開發環境是 Windows，沒有 Mac。研究見 [04](../research/04-engine-and-dictionary.md)、[05](../research/05-dev-tooling-ci.md)。

## 決策

- 所有輸入行為（按鍵狀態機、模式、組字、之後的詞庫轉換與學習）只寫在 Rust 的 `core/te-core`，不依賴任何平台 API。
- `core/te-capi` 編成 staticlib，對外只有 C ABI；header `te_ime.h` 由 cbindgen 產生並進版控，CI 以 `cbindgen --verify` 確保與原始碼一致。
- 邊界只傳 C 型別：整數常數（不用 C enum，避免越界值造成 UB）、UTF-8 字串、不透明指標。字串由引擎持有，有效到下一次可變呼叫。
- 核心保持同步、無全域 runtime、不連網，避免與 GLib／Fcitx5 event loop 或 AppKit run loop 衝突。
- 演算法參考 McBopomofo（MIT）的詞圖＋語言模型思路，但自寫程式，不複製 LGPL／GPL 程式碼。

## 考慮過的選項

- 直接使用 libchewing：成熟，但 LGPL-2.1、0.x API 仍有破壞性變更，且沒有 ASUS 式的中英自動判斷，要改的地方太深。
- C++ 核心（類 McBopomofo）：與 Fcitx5 同語言，但當時的 Windows 開發環境沒有 C++ 工具鏈，記憶體安全要靠紀律；Rust 可在三平台直接 `cargo test`。
- UniFFI：Swift 整合方便，但 C／C++ 需第三方 bindgen，而兩個 Linux 前端都需要 C。

## 後果

- 每個平台的建置都需要 Rust toolchain（版本由 `rust-toolchain.toml` 固定為 1.100.1）。
- 引擎 99% 的行為可以用 golden 測試在任何 OS 驗證，不需要 IME 實機。
- Fcitx5 addon 靜態連結 Rust 後需以 `--exclude-libs,ALL` 隱藏 `te_*` 符號（已加入，並由 `linux-check.sh` 檢查）。
