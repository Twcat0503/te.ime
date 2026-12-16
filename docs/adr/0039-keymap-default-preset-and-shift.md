# ADR-0039: 按鍵對照的補充：預設風格的名稱、Shift 的比對與動作的順序

- 狀態：已接受
- 日期：2026-12-14
- 範圍：core
- 取代：ADR-0035 決策 9 的預設風格名稱 `asus`

## 背景

[ADR-0035](0035-keymap-actions-and-presets.md)（2026-12-14 接受）定了按鍵動作對照的模型。同一天有兩件事讓它需要補充：

- 維護者決定把 te.ime 的定位改成「中英智慧輸入法，可跨裝置同步記憶／詞典，以及可自訂的客製化體驗」，並移除「以華碩輸入法為藍本」的說明。ADR-0035 把預設風格命名為 `asus`，這個值會寫進使用者的 `settings.ini`，也會顯示在設定視窗（[ADR-0036](0036-settings-tabs-and-shortcut-recording.md)）。
- 實作第一期時，以 golden 測試固定目前的按鍵行為後發現：目前的引擎比對組字區與候選窗的按鍵時，大多不看 Shift（Shift＋Enter 照樣送出、候選窗裡 Shift＋PageDown 照樣翻頁），只有 Shift＋←→（標記）、Shift＋Space（上一頁）、Shift＋Delete（忘詞）另有動作。ADR-0035 決策 4 的比對要求修飾鍵完全相同，照字面實作會改變這些行為。另外 Enter 同時是 `key.comp.commit` 與 `key.comp.add_phrase` 的預設按鍵，ADR-0035 沒有寫兩者的先後。

ADR-0035 的其他內容不變；這些實作還沒發布，現在改不影響任何使用者。

維護者 2026-12-15 接受，包括決策 2 實作時補上的「綁定的動作現在不能用時也退回」。

## 決策

1. **預設風格叫 `default`**：`preset` 的預設值是 `default`，內容就是 ADR-0035 決策 3 表格裡「目前的行為」那一欄。之後加入的其他風格以描述行為的名稱命名（例如 `laptop`），不用其他輸入法或公司的名稱。設定檔裡寫 `preset = asus` 的情況不會發生（第一期之前沒有這個設定），所以不收這個別名。（2026-12-16 起改名為 `pc`，另加 Mac 鍵盤的 `mac`，macOS 預設 `mac`，見 [ADR-0040](0040-mac-keyboard-preset.md)。）

2. **Shift 與具名鍵**：按下的是具名鍵（Enter、方向鍵、Space、PageUp 等，不含字母、數字與符號鍵），而且只多按了 Shift 時：
   - 先找同一情境裡有沒有現在能用的動作綁定「Shift＋這個鍵」，有就用它（例如 Shift＋← 是 `mark_left`、候選窗的 Shift＋Space 是 `page_prev`）。
   - 沒有的話，當成沒按 Shift 的這個鍵（例如 Shift＋Enter 是 `commit`、候選窗的 Shift＋PageDown 是 `page_next`）。綁定的動作現在不能用時也一樣：`key.comp.add_phrase = shift+enter` 時，沒有標記的 Shift＋Enter 送出組字，不會沒有反應。
   - 字母、數字與符號鍵按 Shift 會變成另一個字元，不套用這條；Ctrl、Alt、Super 也不套用。
   - 這樣預設按鍵不必列出每個鍵的 Shift 版本，設定檔與設定視窗也比較好讀。使用者綁定了「Shift＋某鍵」時，那個組合在動作能用時只做綁定的動作。

3. **同一個鍵對到多個動作**：同一情境裡依 ADR-0035 決策 3 表格的順序取第一個「現在能用」的動作。`key.comp.add_phrase` 只在有標記時能用，排在 `key.comp.commit` 前面，所以預設的 Enter 有標記時加詞、沒有時送出。ADR-0035 決策 6 的衝突檢查把這一對當成允許的組合；其他動作之間的重複仍算衝突。

## 考慮過的選項

- **保留 `asus` 這個名稱**：和 ADR-0035 一致，但和新的定位衝突，而且使用者會在自己的設定檔裡看到另一家公司的名稱。
- **預設按鍵列出 Shift 版本**（`key.comp.commit = enter, shift+enter`）：不必另訂比對規則，但十幾個動作都要列兩次，使用者改按鍵時也容易漏掉 Shift 版本，造成和現在不同的行為。
- **Shift 一律不看**：最簡單，但 Shift＋← 標記、Shift＋Space 上一頁、Shift＋Delete 忘詞就不能和沒有 Shift 的鍵分開。
- **`add_phrase` 用不同的預設鍵**：避開重複，但改變了現在「標記後按 Enter 加詞」的操作（ADR-0033 決策 3）。

## 後果

- ADR-0035 決策 4 的比對規則、決策 9 的 `preset` 預設值以本 ADR 為準；ADR-0035 加註指向本 ADR。研究 18 的「維護者的決定」加註。
- `core/te-core/src/keymap.rs` 的 `Keymap::find` 依決策 2、3 實作，單元測試涵蓋；組字區與候選窗目前每個按鍵的行為由 golden 測試固定。
- 未驗證：四個前端的實機按鍵（第一期接上引擎與前端之後）。
