# ISSUE-0018: 每鍵重複轉換兩次（preedit 與 cursor）與 wants_key 整顆引擎拷貝

- 狀態：已解決
- 範圍：core
- 嚴重度：低
- 建立：2026-12-13
- 解決：2026-12-19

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
- 2026-12-19（量測）：12-13 之後嵌入了詞對（ADR-0031），每鍵延遲又變長（100 音節 P99 729.3 µs、加學習詞與資料包 1.77 ms）。動手前先把每鍵的呼叫分開計時（release，100 音節組字、5 輪，暫時的程式，沒有留在 repo）：`wants_key` 的整顆拷貝連同試跑 P99 13.3 µs、`process_key` 不到 1 µs，時間有 99% 花在 `preedit_with_cursor` 的轉換（P50 601.7 µs、P99 1.5 ms、最慢 12.9 ms）。所以「`wants_key` 免拷貝」與「重複讀取 `preedit()`／`cursor()` 的快取」都省不到多少；真正的成本是每鍵從頭重跑整段的詞對 Viterbi。決定不改 `wants_key`，改成讓轉換接著上一次算。
- 2026-12-19（實作）：前向 Viterbi 在某個音節結束的節點只取決於它之前的音節，所以讀音開頭相同時，前面的節點可以沿用。`convert.rs` 的 `Lattice` 留下上一次的節點，比對讀音、固定詞、句首的前文（數字、英文）與最長詞長後，只從不同的地方開始算；詞庫的詞以文字在詞庫裡的位置（`dict::TextRef`）記住，不借用詞庫。`Engine` 以 `Conversions` 保留最近 4 份，詞庫換了（`Arc` 不同）或使用者詞庫寫入過（新的 `UserDictionary::generation`，在寫入鎖內加一）就不沿用；`wants_key` 的試跑共用同一份。候選窗的左文脈（`left_context_word`）也改走這份快取，轉換時不再持有使用者詞庫的讀取鎖。
- 2026-12-19（驗證）：Windows MSVC 的 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（468 個，含新的 `going_on_agrees_with_starting_over`：隨機的 3,000 步編輯（結尾打字、刪除、改中間的音節、固定詞、前後的數字與英文，有沒有使用者詞庫）每一步都和從頭算相同，另外逐一單獨改變句首的前文；`kept_conversions_follow_the_dictionaries`：學習詞改了、換詞庫都不沿用）。故意拿掉固定詞或句首前文的比對，測試都會失敗。`docker compose run --rm linux` 通過（416 個測試）。評測完全相同：轉換 127／140（16／996），混打英文 27／28、中英夾雜 27／30、數字 21／22、標點 14／14。`cargo bench -p te-data --bench typing`：一般句子（含按 ↓ 開候選）P99 170.8 → **84.9 µs**、100 音節 P99 729.3 → **20.5 µs**、加學習詞與資料包 P99 1.77 ms → **35.3 µs**（最慢的一鍵 0.57 ms）。現在最慢的是英文段按 ↓（P99 1.98 ms，ADR-0038 的候選排序，和轉換無關）。在組字中間改字時，仍從改的地方重算到結尾。
- 2026-12-19（實機）：commit `bdae672`，CI `50503069917` 14 個 job 通過。安裝到 Windows，在記事本以 `SendInput` 打 3 段長組字（40 音節、40 音節加中間插字與結尾 Backspace、100 音節）：安裝前的 `13cb709` 與安裝後的 `bdae672` 打出的文字逐字相同（見 ISSUE-0010）。macOS、IBus、Fcitx5 未在實機打過。
