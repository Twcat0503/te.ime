# ADR-0014: 候選清單與逐字修正：組字游標、候選範圍、選字鍵、固定選字

- 狀態：已接受
- 日期：2026-12-06
- 範圍：core
- 取代：—

## 背景

[ADR-0011](0011-dictionary-format-and-conversion.md) 的 unigram 轉換會選錯同音字（叫／教、她／他），[ADR-0013](0013-builtin-dictionary.md) 之後前端已經送出轉換結果，所以使用者要能在組字區裡移動、換字。需求：F-04 整句選字「可逐字修正」、F-05 候選窗「↓ 叫出候選、選字鍵、翻頁」、F-08 修正替換選單「游標移到字前按 ↑ 叫出替換清單」（[requirements](../planning/requirements.md)）；研究 10 的 B-05（候選窗）、B-06（組字區編輯）。

華碩的候選窗細節（每頁幾個、選字鍵、翻頁、方向鍵的作用）沒有資料，要實機確認（[ISSUE-0003](../issues/0003-asus-ux-hands-on-check.md) 第 6 項）。需求規格的原則是華碩行為未知時以微軟注音為準；微軟注音的說明頁寫的是「↓ 進入候選窗、方向鍵移動、Space 翻頁、數字鍵選字、Enter 確認」（[研究 01](../research/01-asus-ime-ux.md)）。各輸入法對「候選針對哪些字」的做法不同：新酷音預設是游標後開始的詞（游標在最後時是最後一個字），小麥注音預設是結束在游標前的詞。

限制：所有輸入行為只寫在 `te-core`；前端只顯示候選與游標（候選窗是下一步）；沒有詞庫時行為不變。

## 決策

1. **組字游標**：組字區由「單位」組成，一個完成的注音音節或一個英文字元是一個單位，游標在單位之間。
   - ←→ 移動游標一個單位，到兩端時不動；有組字時都會攔截，沒有組字時照舊交給 app。
   - 新的音節與英文插在游標處，游標跟著往後；Backspace 刪游標前的單位。
   - 未完成的讀音（原始按鍵）顯示在游標處；有未完成的讀音時 ←→ ↓ 都不動作（仍攔截），先打完或刪掉。
   - Enter、失焦照舊送出整個組字區，Esc 照舊清除整個組字區，與游標位置無關。
2. **候選針對的字**：游標後是注音音節時，列出從游標後開始的詞；否則（游標在最後，或游標後是英文）列出結束在游標前的詞。只在同一段連續的注音裡找，長的詞先列，同樣長度依詞頻（詞庫的候選順序）。打開時先標示目前轉換結果用的那個詞。這樣「游標移到字前」照 F-08，剛打完的詞在最後直接按 ↓ 就能換，不用先往回移。
3. **候選清單的按鍵**：↓ 打開（沒有詞庫或沒有候選時不動作）。打開後：
   - ↓／→ 下一個、↑／← 上一個，可跨頁，到頭尾時不動。
   - Space 下一頁，最後一頁之後回到第一頁；每頁 9 個，1–9 選該頁的第幾個，超過該頁數量的數字不動作。
   - Enter 選目前標示的；Esc、Backspace 關閉清單，不改字。
   - Ctrl／Alt／⌘ 組合交給 app，清單保留；單按 Shift 照樣切換模式，清單保留。
   - 其他按鍵（包含數字鍵盤的數字，它們一律輸出數字）先關閉清單、不改字，再照一般規則處理。
4. **固定選字**：選了的詞固定在那幾個音節上，其餘部分照常重新轉換（之後打的字不會把它換掉，最佳切分也不會跨過它）。新選的詞蓋掉與它重疊的固定詞；在固定詞中間插字或刪掉它的音節時，固定取消。選完游標不動。
5. **API**：`Engine::cursor()`（游標在 `preedit()` 裡的位置，以字元計，在未完成讀音之後）、`Engine::candidates()`（目前頁的候選、標示位置、頁碼與頁數）、`Engine::choose_candidate(i)`（給滑鼠點選）、`CANDIDATES_PER_PAGE`；`convert::convert_with` 接受固定的詞（`convert::Fixed`），`convert` 等於沒有固定詞。
   - C ABI（2026-12-06 補上）：`te_engine_cursor`（游標在 `te_engine_preedit` 裡的 UTF-8 位元組位置，一定落在字元邊界）、`te_engine_candidates_open`、`te_engine_candidate_count`、`te_engine_candidate(index)`、`te_engine_candidate_highlighted`、`te_engine_candidate_page`、`te_engine_candidate_page_count`、`te_engine_choose_candidate(index)`（呼叫 `Engine::choose_candidate`）、`TE_CANDIDATES_PER_PAGE`。清單關閉、索引越界或 NULL 時回傳 0／NULL／false；字串照 `te_engine_preedit` 的規則，有效到下一次可變呼叫。游標用位元組而不是字元，是因為 C ABI 的字串都是 UTF-8，各前端再換成自己的單位（Fcitx5 位元組、IBus 字元、macOS UTF-16）。Windows 前端直接用核心的 API。
6. **這次不做**：四個前端的候選窗、游標顯示（下一步）；Space 打開候選；Delete、Home、End、PageUp／PageDown（要先擴充 `Key` 與 C ABI）；每頁數量與選字鍵的設定（M4）；選完自動移動游標；bigram 與記住使用者的選擇。

（2026-12-15 維護者決定：不再等華碩或其他輸入法的實測，以上決策就是 te.ime 的規格，行為不變。之後的 ADR 補上或讓它們可以自訂：

- 決策 2 的取詞位置是 `candidate_anchor = auto`，另可選 `after`、`before`（[ADR-0035](0035-keymap-actions-and-presets.md) 決策 9）。
- 決策 3 的按鍵是 `key.cand.*` 的預設（ADR-0035 決策 3），每頁數量與選字鍵是 `candidate_select_keys`（決策 9）。
- 決策 4 的「選完游標不動」是 `cursor_after_choose = stay`，另可選 `after_word`（決策 9）。
- 決策 6：Delete、Home、End、PageUp／PageDown 由 [ADR-0032](0032-editing-keys-and-candidate-navigation.md) 補上；bigram 是 [ADR-0031](0031-word-bigram.md)，記住使用者的選擇是 [ADR-0025](0025-user-dictionary-and-learning.md)、[ADR-0033](0033-context-override-and-decay-learning.md)；四個前端的候選窗與游標已完成。Space 打開候選不做：組字中的 Space 照 [ADR-0018](0018-space-after-chinese.md) 是空白，ADR-0035 決策 5 也不讓組字區的動作用單獨的 Space 或 Shift＋Space；`key.comp.open_candidates` 可以改成 Tab 或含 Ctrl、Alt 的組合鍵。）

## 考慮過的選項

- **永遠列從游標後開始的詞**（新酷音預設、F-08 的描述）：游標在最後時只能換最後一個字，要換剛打完的兩字詞得先按兩次 ←。
- **永遠列結束在游標前的詞**（小麥注音預設）：和 F-08「游標移到字前」相反。
- **每按一次 ↓ 換一種長度**（新酷音）：清單短，但要記得長度在循環；一份從長到短的清單加翻頁，四個前端都好顯示。
- **選字只換掉文字、不固定**：下一個音節一打，重新轉換就會把使用者選的字換回去。
- **候選清單打開時在組字區預覽標示的詞**：前端的候選窗已經顯示，組字區再變動容易看錯；需要時再加。
- **有未完成讀音時，←→ 把原始按鍵當英文收起來再移動**：使用者可能只是想移動，卻多出英文字母；先不動作比較安全。

## 後果

- 核心可以換字與在中間插字，golden 測試涵蓋游標、候選、翻頁與固定選字；行為規格寫進 requirements 的 F-04、F-05 與 B-06。
- 前端還不會顯示候選窗與游標：各前端（含 Windows）更新之前，按 ↓ 會打開看不見的清單（之後的數字鍵會選字，Esc 關閉），←→ 移動了游標但組字區的游標看起來還在最後。C ABI 已經提供候選與游標（決策 5），下一步是各前端的候選窗，實機測試前要先完成。
- 華碩實測（ISSUE-0003）若和這裡不同，以新的 ADR 取代對應的決策。（2026-12-15 起不再等實測，見決策 6 之後的註記。）
- 固定選字的詞庫查詢只在打開清單時做一次，轉換每次都重算整段，組字長度在十幾個音節內，不影響延遲（benchmark 仍是 M2 的待辦）。

## 相關文件

- [ADR-0003：智慧與英文模式](0003-smart-and-english-modes.md)
- [ADR-0011：詞庫格式與轉換](0011-dictionary-format-and-conversion.md)
- [ADR-0013：內建詞庫](0013-builtin-dictionary.md)
- [研究 01：華碩智慧輸入法 UX](../research/01-asus-ime-ux.md)
- [研究 10：Windows 輸入法基準](../research/10-windows-ime-baseline.md)
