# ADR-0032: 基礎編輯鍵、候選雙向翻頁與左文脈候選排序

- 狀態：已接受
- 日期：2026-12-13
- 範圍：core, macos, ibus, fcitx5, windows
- 取代：—

## 背景

`te.ime` 目前的組字編輯與候選窗導覽僅涵蓋最基本的方向鍵、`Backspace` 與 `Space` 單向翻頁（[ADR-0014](0014-candidates-and-correction.md)）：

1. [core/te-core/src/key.rs](../../core/te-core/src/key.rs) 的 `Key` 缺少 `Delete`、`Home`、`End`、`PageUp`、`PageDown`（[ISSUE-0016](../issues/0016-editing-keys-and-candidate-paging.md)），無法向後刪除游標右側的字元或音節，也無法一鍵跳至組字開頭或結尾。
2. 候選清單開啟後只能按 `Space` 往下一頁循環，無法按 `PageUp`／`PageDown` 或 `Shift+Space` 往回翻頁。
3. [ADR-0031](0031-word-bigram.md) 決策 11 暫時略過「候選清單依前後文排序」；對照 2026 年 `libchewing 0.14` 導入的左文脈候選排序（[研究 17](../research/17-project-review-and-ime-landscape.md)），開啟候選窗時若能參考游標左側前一個詞的詞對機率重排同長度的內建詞候選，可大幅減少翻頁次數。

## 決策

維護者 2026-12-13 接受。本 ADR 調整 [ADR-0031](0031-word-bigram.md) 決策 11 中暫時略過的「候選清單依前後文排序」。

1. **新增五個平台中立按鍵**：
   - `Key` 與 C ABI（`core/te-capi/src/lib.rs`、`te_ime.h`）新增 `Delete`（`TE_KEY_DELETE = 13`）、`Home`（`TE_KEY_HOME = 14`）、`End`（`TE_KEY_END = 15`）、`PageUp`（`TE_KEY_PAGE_UP = 16`）、`PageDown`（`TE_KEY_PAGE_DOWN = 17`）。
   - 四個前端各自對應：Windows virtual-key（`VK_DELETE`、`VK_HOME`、`VK_END`、`VK_PRIOR`、`VK_NEXT`）、macOS KeyMapper（`kVK_ForwardDelete`、`kVK_Home`、`kVK_End`、`kVK_PageUp`、`kVK_PageDown`；Mac 筆電以 `Fn+Delete`/`Fn+←`/`Fn+→`/`Fn+↑`/`Fn+↓` 由系統產生對應鍵碼）、IBus keyval 與 Fcitx5 keysym。
2. **組字區編輯行為**：
   - 閒置（沒有組字）時，這五個鍵一律回傳 `false` 交還給應用程式。
   - 若正在輸入中的字鍵已判定為英文（`english == true`），`Delete`、`Home`、`End` 比照 `Left`/`Right`/`Down` 先結算該英文串再作用。
   - 有未完成的注音字鍵（`!keys.is_empty()`）時，照現有方向鍵規則消耗按鍵但不移動游標或刪除。
   - 可編輯狀態下：`Delete` 刪除 `cursor` 處的一個 `Unit`（同時釋放涵蓋該位置的固定選字，並將其後的固定選字起始位置左移一格；游標已在末尾時為無動作）；`Home` 將 `cursor` 移至 `0`；`End` 將 `cursor` 移至 `units.len()`。
3. **候選清單雙向翻頁與跳轉**：
   - `PageDown` 與 `Space`：跳至下一頁第一項；若已在最後一頁則循環回到第 0 頁第一項。
   - `PageUp` 與 `Shift+Space`：跳至上一頁第一項；若已在第 0 頁則循環回到最後一頁第一項（按 `Shift+Space` 不會觸發單按 Shift 切換中英模式）。
   - `Home`／`End`（候選窗開啟時）：分別高亮清單第一項（`0`）與最後一項。
   - 單純 `Delete`（未按 `Shift`）在候選窗開啟時關閉候選清單但不刪除組字（同 `Backspace`、`Escape`）；`Shift+Delete` 交由 [ADR-0033](0033-context-override-and-decay-learning.md) 遺忘高亮學習詞。
4. **左文脈候選排序（詞庫有詞對時）**：
   - 開啟候選清單（`open_candidates`）時，候選生成順序維持「使用者詞（最新優先）→ 內建詞 → 資料包詞」與「長詞優先於短詞」（ADR-0014、ADR-0025、ADR-0027 不變）。
   - 對於**同讀音長度的內建詞**，若詞庫具備詞對（`dict.has_pairs()`）且能取得該詞左側的前一個詞 `u`（組字開頭為 `<s>`、英文／空白後為 `<s>`、其餘取左側轉換片語或固定選字的最後一個詞，含 ADR-0031 代名詞併計），依詞對綜合分數（內插 λ=0.4）由高到低排列；沒有 `u` 的詞對計數時退回詞庫原詞頻順序。
   - 嚴格保證：使用者曾選過的詞與自訂詞仍然永遠排在最前面，不會被詞對排序蓋過。

## 考慮過的選項

- **只在前端處理 `PageUp`／`PageDown`**：違反「所有輸入行為只寫在 `te-core`」，且四個前端都要重寫分頁邏輯。
- **候選排序直接混排不同詞長或把內建詞排到使用者詞前面**：會破壞 ADR-0014「長詞先列」與 ADR-0025「使用者詞最優先」的直覺預期，故維持群組與長度分層，只在「同長度的內建詞區間內」依左文脈排序。

## 後果

- 需要更新 `core/te-capi/src/lib.rs` 並以 `cbindgen` 重新產生 `core/te-capi/include/te_ime.h`，四個前端需同步補上按鍵映射。
- `Engine::open_candidates` 的效能影響極小（僅在使用者按 `↓` 開候選窗時對單一讀音片段排序一次），不影響一般打字 P99 延遲。
- 完成條件：先補齊 `core/te-core/tests/golden.rs` 案例（包含左文脈排序、雙向翻頁、組字 `Delete`/`Home`/`End`），核心與四前端編譯通過，Linux 容器驗證與實機檢查清單（ISSUE-0008、ISSUE-0010、ISSUE-0015）更新。
