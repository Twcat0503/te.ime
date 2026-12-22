# ADR-0033: 上下文改選記憶、時間衰減權重與就地加刪詞

- 狀態：已接受
- 日期：2026-12-13
- 範圍：core
- 取代：—

## 背景

[ADR-0025](0025-user-dictionary-and-learning.md) 已讓 `te.ime` 具備「記住候選窗選過的詞」與 `user-phrases.txt` 自訂詞功能，實作精簡且在跨行程與跨裝置同步（[ADR-0028](0028-sync-plugin.md)）上運作穩定。但與 2025–2026 年成熟開源輸入法（小麥注音 UOM、唯音輸入法 vChewing POM、[研究 17](../research/17-project-review-and-ime-landscape.md)）比較，仍有三個明顯限制：

1. **缺乏上下文改選記憶（[研究 15](../research/15-bigram-corpus.md) 選項 e）**：使用者在「她唱歌唱得很好聽」選了「她」或在「再看一次」選了「再」之後，目前的 unigram 學習只能讓所有句首或單字 `ㄊㄚ` 都變成「她」，無法針對「前一個詞 → 這個詞」的特定語境記憶（或針對句首單獨記憶）。
2. **無時間衰減、單次誤選永久勝出**：目前只要從候選窗選過一次某字，即使只選 1 次且事後極少用，它在該讀音永遠以 `+0.5` 勝出，容易造成偶發手滑後的長期選字汙染。
3. **缺少就地加詞／刪詞互動**：使用者目前只能手寫 `user-phrases.txt` 來加詞，也無法針對單一誤學詞直接移除（只能透過「清除記住的詞」全數忘掉，[ADR-0026](0026-forgetting-and-the-shared-folder.md)）。

## 決策

維護者 2026-12-13 接受。

1. **上下文改選鍵值（Context Override）**：
   - 除了既有的無上下文學習鍵 `reading → text` 外，在 `UserDictionary` 新增可選前詞的覆寫鍵 `(prev_word, reading) → text`。`prev_word` 為連續注音片段開頭的 `"<s>"`，或左側緊鄰已轉換詞的實際文字（使用者上下文覆寫不做 [ADR-0031](0031-word-bigram.md) 決策 3 的代名詞併計，讓「她」「他」的前後文區分得以保留）。
   - 當送出（`flush`）包含從候選窗選定的詞時，以同一個邏輯時鐘遞增值同時記錄無上下文 `reading → text` 與確定脈絡 `(prev_word, reading) → text`。（[ADR-0046](0046-learned-words-after-english.md) 起，緊接在英文後面選的詞，前一個詞是 `<ENG>`，而且只記確定脈絡。[ADR-0049](0049-learned-words-in-context.md) 起，另外記右邊的第一個字；只改詞裡的一個字時，記的是整個詞。）
   - 轉換與候選清單查詢時優先比對 `(prev_word, reading)` 的覆寫紀錄（計為該右文脈範圍在該 `prev_word` 下的詞對最佳分數加上衰減後的 `+0.5`），其次退回純 `reading` 的學習詞；藉此保護如「你好／妳」或不同語境搭配（「過得／過的」「我是她／我他」），亦能由使用者透過 `(<s>, 讀音)` 覆寫句首單字轉換。（ADR-0049 起，右邊也吻合時加分更高，記住的字不再擋掉詞庫的字。）
2. **時間衰減權重（參考 POM 漸退概念）**：
   - 利用既有 `UserWord` 的 `count` 與邏輯時鐘 `last_used`（不讀系統牆上時鐘，維持確定性與跨裝置 Lamport 時鐘相容）。
   - 對非自訂學習詞計算邏輯間隔 `age = clock - last_used`、`horizon = min(100 * count^2, 50_000)` 與衰減係數 `factor = 1 / (1 + (age / horizon)^2)`：
     - `factor >= 0.25` 時（如 `count == 1` 約 173 次選字內、`count == 2` 約 692 次選字內），學習詞在轉換時以 `USER_WORD_BONUS * factor`（基準 `+0.5 * factor`）參與競爭並勝出。
     - `factor < 0.25` 後不再於自動轉換蓋過內建詞庫，但仍保留於候選窗前段；若再次被使用者選出，即以新的 `last_used` 與遞增的 `count` 重新激活。
   - **自訂詞（`user-phrases.txt`）不衰減**（`factor = 1.0`），永遠保持使用者明確指定的優先權。
3. **就地加詞與刪詞快捷鍵**：
   - **就地加詞**：組字區處於可編輯狀態時，支援 `Shift+←`／`Shift+→` 標記一段連續音節（經 `Engine::selection()` 回傳目前 `preedit` 字元範圍），按 `Enter` 直接將該已轉換文字與讀音寫入 `user-phrases.txt`（格式 `詞<Tab>讀音`）並立即在記憶體中作為自訂詞生效、清除標記並維持組字區開啟；按 `Esc` 只清除標記，其他移動或輸入鍵亦先清除標記。依既有核心規則，按住 Shift 期間按方向鍵不會觸發單按 Shift 切換中英。
   - **標記段的顯示**（2026-12-14 補上）：C ABI `te_engine_selection(engine, &start, &end)` 以 UTF-8 位元組回傳標記段在 `te_engine_preedit` 裡的範圍（字元邊界、`start < end`，游標在其中一端），沒有標記或 NULL 時回傳 false、不動輸出；Windows 前端直接用 `Engine::selection()`。四個前端把標記段畫得和其餘組字不同，游標照舊不選取：macOS 在單底線上把標記段改成粗底線（系統當成作用中的子句，標記段變深、其餘變淡）；Windows 給標記段第二個 display attribute（粗實線、`TF_ATTR_TARGET_CONVERTED`），TSF 的選取維持游標，因為非空的選取會結束組字；IBus 標記段雙底線、其餘單底線，並在提示框顯示「標記：<詞>」（優先於讀音），因為 GNOME Shell 46 只把組字的文字與游標交給程式、不畫屬性（`js/misc/inputMethod.js` 的 `_onUpdatePreeditText`）；Fcitx5 標記段加 `HighLight`，並把游標放在標記段開頭，因為 Fcitx5 5.1.7 的 Wayland 前端（`waylandimserverv2.cpp` 的 `updatePreeditImpl`）與 KWin 5.27／6.0（`src/inputmethod.cpp`）只在游標位於唯一一段 highlight 的開頭時，才把它變成 text-input-v3 的範圍（以上原始碼 2026-12-14 讀取）。
   - **就地刪詞**：候選窗開啟且高亮到某一「已學習詞」時，按 `Shift+Delete` 將該筆高亮詞在目前脈絡與單純讀音下的學習紀錄標記遺忘（計數歸零／寫入墓碑以供多行程與 `te-sync` 同步）、同步移除組字區對應的固定選字並立即重開候選清單。`user-phrases.txt` 自訂詞不被此操作刪除；`wants_key` 探索永不修改詞庫或寫檔。
4. **檔案格式向下相容**：
   - `learned` 資料夾與快照繼續沿用 `# te.ime user dictionary 1` 標頭，並以 4／5 欄與 `count == 0` 墓碑擴充純文字行格式：
     - 4 欄且 `count > 0`：`text\treading\tcount\tlast_used`（一般學習詞）
     - 4 欄且 `count == 0`：`text\treading\t0\tdeleted_at`（一般學習詞刪除墓碑）
     - 5 欄且 `count > 0`：`text\treading\tcount\tlast_used\tprev_word`（上下文覆寫學習詞）
     - 5 欄且 `count == 0`：`text\treading\t0\tdeleted_at\tprev_word`（上下文覆寫刪除墓碑）
   - 舊版本會安全略過 5 欄與 `count == 0` 的行（遵守 [ADR-0024](0024-extensions-and-sync.md) 後果規範），`te-sync`（[ADR-0028](0028-sync-plugin.md)）無須變更快照格式即可跨裝置合併上下文覆寫與單詞刪除墓碑。

## 考慮過的選項

- **只靠擴大語料做 bigram／trigram，不做上下文改選記憶**：特定人名、專有名詞或個人慣用搭配（如「她」「妳」「計畫／計劃」）語料永遠無法覆蓋每個人的習慣。
- **使用獨立的 SQLite 二進位資料庫（如新酷音）**：Windows DLL 跑在多行程與 Store app container 內，SQLite 的跨行程鎖與同步衝突比目前純文字 append-only journal 複雜許多，且不利 `te-sync` 純文字合併。
- **直接依賴系統牆上時間計算衰減**：違背 `te-core` 不讀系統時鐘（測試不可重現、跨裝置時鐘偏差）之原則，故沿用既有邏輯時鐘。

## 後果

- 不需任何外部語料或新依賴即可顯著改善同音詞與個人慣用語的長期打字體感。
- 需小心設計就地加詞 `Shift+←/→` 與「單按 Shift 切換模式」的互動：依既有核心規則「按住 Shift 期間按過方向鍵就不算單按」，不會誤切中英，但仍須以 golden 測試嚴格鎖定。
- 完成條件：補齊 `golden.rs` 與 `user_dict.rs` 單元測試（含上下文覆寫、邏輯衰減、就地加刪詞與多行程讀取／`te-sync` 快照往返），確認每鍵 P99 仍遠低於 5 ms（含 10,000 個學習詞的 bench）。
