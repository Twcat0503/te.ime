# ISSUE-0018: 每鍵重複轉換兩次（preedit 與 cursor）與 wants_key 整顆引擎拷貝

- 狀態：處理中
- 範圍：core
- 嚴重度：低
- 建立：2026-12-13
- 解決：—

## 現象

1. `Engine::preedit()` 與 `Engine::cursor()` 在 `core/te-core/src/engine.rs` 內皆呼叫 `self.render()`，而 `render()` 會執行完整詞圖轉換（含 bigram Viterbi）。`core/te-capi/src/lib.rs`（`TeEngine::sync`）、`frontends/windows/src/tip.rs`（`TextService_Impl::render`）與 `core/te-dict/src/eval.rs`（`Typist::press`）每處理一個按鍵都連續呼叫 `preedit()` 與 `cursor()`，導致每次按鍵多跑一倍轉換計算。
2. `Engine::wants_key()`（`engine.rs`）以 `let mut probe = self.clone();` 整顆複製 `Engine` 後模擬 `process_key`；在組字較長（`units`、`choices`、`keys`）時，每次按鍵前的詢問都伴隨堆記憶體配置與釋放。

## 重現／驗證方式

執行 `cargo bench -p te-data --bench typing` 量測每鍵延遲（一般句、100 音節長組字、掛 10,000 個學習詞與 10,000 個資料包詞）。

## 分析

- 短期可先在 `Engine` 新增 `pub fn preedit_with_cursor(&self) -> (String, usize)` 一次回傳組字字串與游標位置，並讓 `te-capi`、Windows 前端與 `eval.rs` 改用該方法（零行為變更、不改 C ABI `te_ime.h`）。
- 中長期可進一步：
  1. 在 `Engine` 內部加渲染結果髒標記快取，使重複讀取 `preedit()`／`cursor()` 也不重複換算；
  2. 讓 `wants_key()` 依當前 `mode`／`keys`／`candidates`／`modifiers` 做唯讀快判或只複製必要欄位，避開 `self.clone()` 的堆配置。

## 處理紀錄

- 2026-12-13：依 [研究 17](../research/17-project-review-and-ime-landscape.md) 盤點結果建立；同日實作 `Engine::preedit_with_cursor()` 並在 `te-capi`、`frontends/windows/src/tip.rs`、`core/te-dict/src/eval.rs` 採用（補上單元測試 `preedit_with_cursor_matches_separate_calls`）。
- 2026-12-13（驗證）：Windows MSVC `cargo test --workspace`、`cargo clippy`、`frontends/windows/build.ps1` 與 `docker compose run --rm linux` 全部通過；`cargo bench -p te-data --bench typing` 實測：一般句子 P99 **26.5 µs**（P50 1.9 µs）、100 音節長組字 P99 **110.9 µs**（原本約 284 µs）、100 音節含 10,000 個學習詞與 10,000 個資料包詞 P99 **318.8 µs**（原本 582.9 µs，降幅約 45%）。`wants_key()` 免拷貝與內部渲染快取留待後續處理。
