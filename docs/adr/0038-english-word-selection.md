# ADR-0038: 英文單字選詞與自動完成

- 狀態：已接受
- 日期：2026-12-14
- 範圍：core, dict
- 取代：—

## 背景

維護者 2026-12-14 要求加入英文單字選詞的處理（[研究 18](../research/18-customization-and-english-word-selection.md)）。現況（研究 18 已核對）：

- 內建英文詞表是 SCOWLv2 size 50，`WordList::from_text` 只留純英文字母並轉成小寫（`iPhone` 變 `iphone`，`don't` 被丟掉），只用在智慧模式的中英判斷與「英文接注音」的切分（[ADR-0017](0017-smart-english-detection.md)、[ADR-0019](0019-split-english-before-zhuyin.md)、[ADR-0021](0021-zhuyin-after-english.md)）。`data/scowl/` 另有 size 35、60 沒有用到。
- 英文段沒有候選：`open_candidates` 只處理注音音節。正在打的英文段按 ↓ 時，核心先以 `close_reading` 結束英文段，再因為不是音節而不開候選，↓ 照樣被吃掉；畫面沒有變化，英文段卻已經被切斷。
- 組字中的 Tab 沒有任何作用（被吃掉），組字結尾的 → 也不會移動。
- 需求 F-06（自動完成）是「建議以虛線底線顯示，→ 或 Tab 接受，不阻擋繼續輸入」，排在 M3。

維護者同日決定：預設是灰字補全加上按 ↓ 開英文候選，打英文就自動跳出候選是進階選項；詞頻先用 SCOWLv2 分級；英文學習詞存成獨立的檔案；加上「關閉智慧轉英」的進階開關（預設開），不新增第三種模式。

## 決策

1. **英文段按 ↓**：不再先結束英文段。游標在英文段裡或緊接在英文段後面時，↓ 開英文候選；沒有候選（或 `english_candidates = off`）時 ↓ 不做事，也不切斷英文段。游標旁是中文音節時照舊開中文候選。
   - 英文段是游標所在或緊接在游標前、連續的英文字母（含撇號）：正在打、還沒結束的英文按鍵，或已經在組字區裡的英文片段。選中的候選取代整段。
   （2026-12-15 實作時補充，`core/te-core/src/engine.rs`：正在打的英文按鍵只取這些按鍵本身，不和前面已在組字區的字母合併；還沒判斷成英文的按鍵（例如 `up` 仍可能是注音）按 ↓ 照舊不做事。游標前是英文、游標後是音節時，照 `candidate_anchor` 決定：`auto`、`after` 先列游標後的中文，`before` 先列游標前的英文，和中文的方向規則一致。英文段選詞後游標照 `cursor_after_choose`：`stay` 時游標在段中就留在同一個位置（超出新詞長度時放在詞尾），在段尾就放在新詞後面。）

2. **英文候選的內容**，依序合併、去掉重複，最多 45 個（5 頁）：
   1. 使用者選過的英文詞（決策 6）與自訂的英文詞（`user-english.txt`）中，開頭和輸入相同的，最近選過的在前。
   2. 詞表裡正確的大小寫與撇號：`iphone` 給 `iPhone`、`cia` 給 `CIA`、`dont` 給 `don't`。
   3. 前綴補完，跟著使用者打的大小寫：全小寫給詞表的寫法（`app` → `apple`、`apply`）；開頭大寫給開頭大寫（`App` → `Apple`）；兩個字以上全大寫給全大寫（`APP` → `APPLE`）。
   4. 大小寫變化：輸入本身是詞表裡的字時，加上開頭大寫與全大寫（`english_case_variants`）。
   - 排序：同一層裡依詞表的常用程度（決策 5），再依長度、字母順序。
   - 拼字更正（`teh` → `the`）延到之後：只在沒有任何前綴匹配、輸入至少 3 個字、主動按 ↓ 時才找差一個字的詞，另寫 ADR。
   （2026-12-15 實作時補充，`core/te-core/src/english.rs`：第 1 層等決策 6 實作後加入。同一個寫法的詞以「比對鍵」比較：小寫、去掉撇號。第 2 層的大小寫照第 3 層的規則：開頭大寫的輸入只把全小寫的詞改成開頭大寫，`iPhone`、`CIA` 這類本來有大寫的詞照詞表；同一層裡和輸入完全相同的寫法排在前面（`its` 列出 `its`、`it's`）。結尾是 `'s` 的詞（所有格與 `it's` 一類的縮寫，詞表分不出來）只出現在第 2 層，不當作較短輸入的補完，`app` 不會列出 `apple's`。第 3 層同一個比對鍵有大小寫不同的詞時，全小寫的排前面。第 4 層排在最後，但先保留位置，第 3 層把 45 個塞滿時也看得到；開頭大寫與全大寫和第 2 層重複的（`CIA`）不重複列出；第 2 層第一個寫法本來就有大寫時（`iPhone`），只加全大寫，不加沒有人會用的 `IPhone`。`english_case_variants = off` 時，每個打過的字母照打的大小寫，後面補上的字母在全大寫的輸入時大寫、其他小寫（`iPhone` 列出 `iPhone`，`aPP` 列出 `aPPle`）。輸入裡有字母與撇號以外的字元（`win10`）時沒有候選。重音字（`café`）打不出來，這一期不收。）

3. **自動完成**（F-06）：
   - 英文段至少 `english_min_chars`（預設 2）個字、而且第一個候選比輸入長時，核心提供一個補全（`Engine::completion`，C ABI `te_engine_completion`，UTF-8，有效到下一次可變呼叫）。
   - 按 Tab，或游標在組字結尾時按 →，接受補全並取代英文段；繼續打字時補全跟著更新或消失，不攔其他按鍵。
   - 顯示：第一版放在讀音提示框（Windows、macOS 自己畫的提示框，IBus 的 auxiliary text、Fcitx5 的 `auxUp`），只在提示框沒有讀音、拆字提示或「標記」時顯示。直接畫在游標後的灰字要寫進組字區，Windows TSF 的組字文字在文件裡，失焦時會留下，所以等各平台查證過再做。
   - `english_autocomplete = off` 時不提供補全，Tab 照舊。
   （2026-12-15 實作時補充，`core/te-core/src/engine.rs`：英文段是正在打、已判斷成英文的按鍵，或游標緊接在後面的組字區英文（游標在英文中間時沒有補全，免得接受後留下後半段）；只在智慧模式、候選窗沒開、沒有標記片段、讀音提示是空的時候提供。「比輸入長」以字元數比較，所以 `dont` 的補全是 `don't`。補全是 `EnglishWords::first`，只找第一個候選、不排序整份清單。Tab 做成按鍵表的動作 `key.comp.accept_completion`（預設 `tab`，可以改鍵），只在有補全時接下按鍵，沒有補全時 Tab 照舊被組字吃掉；組字結尾的 → 由「游標右移」在已經沒有地方可移時接受。接受補全和選英文候選一樣定案，後面接著打的注音從頭判斷。四個前端都在讀音提示的位置顯示補全的整個詞，沒有另外標示 Tab。延遲：`cargo bench -p te-data` 以所有 1～2 個字母的輸入（第一個字母按 Shift）逐鍵打字再按 Tab，每鍵連同讀回補全，Windows release 的 p50 0.9 µs、p99 22.1 µs、最大 167 µs。）

4. **自動跳出候選**（`english_popup_auto = on`，預設關）：英文段達到 `english_min_chars` 時自動開英文候選。
   - 這時 Space 不翻頁：照 ADR-0017 決策 4、8 加入空白或連同空白送出；翻頁用 PageDown、PageUp。
   - 選字鍵是字母時（ADR-0035 的 `candidate_select_keys`），自動跳出的英文候選改用數字 1–9 選字，字母照常打字；按 ↓ 主動打開的候選照用設定的選字鍵。（2026-12-18 由下面的補充取代）
   - （2026-12-18 維護者決定，[ISSUE-0020](../issues/0020-english-popup-auto-backspace-and-digits.md)）自動跳出的候選不接走選字鍵：數字與字母都照常打字，`session1u/4` 才會是「session並」（[ADR-0021](0021-zhuyin-after-english.md)），這時候選前面不顯示選字鍵。用 ↑↓←→、Home、End 或翻頁鍵移動反白後，才顯示設定的選字鍵並用它選字；再打字就回到打字的狀態。Space 仍然不翻頁。數字排同時是注音鍵，自動跳出又不是使用者要求的，所以打字優先。
   - （2026-12-18 維護者決定，同一個 issue）Enter 也一樣：進入候選窗之前送出打的字，`hel` 按 Enter 是 `hel` 而不是 `hello`。這時候選窗沒有反白，忘掉學習詞的按鍵也不作用；第一次按 ↓ 只顯示反白，停在原本會反白的候選（和按 ↓ 主動打開時相同），再按才往下移。滑鼠點選不變。
   - （2026-12-18 補充，[ISSUE-0020](../issues/0020-english-popup-auto-backspace-and-digits.md)）Backspace 也不先關候選窗，直接刪掉一個字母，剩下的字母夠長時候選跟著更新；按 ↓ 主動打開的候選照舊先關閉。

5. **詞表與詞頻**
   - 第一期用 `data/scowl/` 已有的 size 35、50、60（同一個來源，已在 [data-sources](../data-sources.md) 登記並審過；美式 size ≤ 60 只需主聲明，研究 13）：建置時產生保留大小寫與撇號的候選詞表，size 越小排越前面。中英判斷用的 size 50 小寫詞表不變，判斷結果不受影響。
   - 要更細的分級時，可以用同一個上游工具與版本產生 size 10、20，把產生指令與 SHA-256 記在 `data/scowl/README.md` 與 data-sources 後加入。
   - Google Books Ngram（CC BY 3.0，data-sources 的候選表）另外研究：讀完授權原文、量過體積與排序的改善再登記，另寫 ADR。`wordfreq`、維基百科詞頻（CC BY-SA）不用。
   - 安裝檔增加的大小在實作後量測，記在本 ADR。
   （2026-12-15 實作時補充：`core/te-data/build.rs` 產生的候選詞表 `english.txt` 是一行一個「層級數字＋詞」，依比對鍵、層級、詞排序，二分搜尋找前綴範圍；109,646 個詞、1,140,832 位元組（約 1.09 MiB）嵌入每個前端的二進位。只收 ASCII 字母與撇號組成的詞，size 60 有 259 個重音字沒有收。中英判斷用的 `words.txt` 不變。）

6. **學習英文詞**
   - 從英文候選選詞或接受補全、並且送出後才學（`wants_key` 試算時不學）：記「小寫的詞 → 選的寫法、次數、最近使用」，沿用學習詞的邏輯時鐘衰減與墓碑（[ADR-0025](0025-user-dictionary-and-learning.md)、[ADR-0033](0033-context-override-and-decay-learning.md)）。
   - 存在 `learned/en-words.txt`（整理好的一份）與 `learned/en-journal-<行程 ID>.txt`（各行程的紀錄），用同一把 `learned/lock`，合併規則相同；最多 10,000 筆，不佔中文學習詞的配額。
   - 候選窗裡按 Shift＋Delete 忘掉英文學習詞；「清除記住的詞」一併清除英文學習詞。
   - 自訂英文詞放在 te.ime 資料夾的 `user-english.txt`，一行一個詞（`#` 開頭是註解），上限 1 MiB；不改 `user-phrases.txt` 的格式。
   - `learning = off` 或 `english_learning = off` 時不記新的英文詞。
   - log 與測試照舊不含詞的內容。

7. **和智慧模式的互動**
   - 選了英文候選或接受補全後，那段英文就定案：下一個鍵從新的一段開始判斷，不再和前面的英文合起來猜切點，所以 `iPhone` 後面直接打注音（含單鍵的一聲）都不會被併進英文。
   - 定案後按 Backspace 照 ADR-0021 刪掉最後一個字元，剩下的回到英文段。
   - 組字只有英文時按 Space，照 ADR-0017 決策 8 連同空白送出，並學習選過的詞。
   - `english_select_append_space`：選詞後自動加空白。`off`（預設）不加；`on` 一律加；`smart` 在下一個鍵是英文字母時才補。
   - 英文模式預設照舊直接交給 app、不組字；`english_in_english_mode = on` 時英文模式也組字並提供候選與補全（終端機、密碼欄等場合會變得不同，設定視窗提示）。結束組字的空白、數字與標點接在英文後面一起送出（2026-12-22 補充，原本送出英文後把鍵交還給應用程式，見 [ISSUE-0022](../issues/0022-english-commit-key-lost-in-imm-apps.md)）。

8. **關閉智慧轉英**（`smart_english`，預設 `on`）：
   - `off` 時智慧模式不再自動把按鍵判斷成英文（ADR-0017 決策 3 不作用），也不做「英文接注音」的切分；Shift＋字母照舊是大寫英文（ADR-0021），單按 Shift 照舊切到英文模式。模式仍只有智慧注音與英文兩種（[ADR-0003](0003-smart-and-english-modes.md)）。
   - 打不成讀音的鍵怎麼處理（開始新的讀音或忽略），實作前查證小麥注音與新酷音的做法（[研究 07](../research/07-popular-ime-behaviors.md)）後補進本 ADR，再寫 golden 測試。
   （2026-12-17 查證上游原始碼與實作補充：小麥注音 `openvanilla/McBopomofo` `Source/Engine/Mandarin/Mandarin.h` 與 `Source/KeyHandler.mm` 以槽位 bitmask 直接取代同槽位注音，送出無效完整音節時預設清掉讀音緩衝區；新酷音 `codeberg.org/chewing/libchewing` `src/zhuyin/syllable.rs` 與 `src/editor/mod.rs` 同樣採同槽位取代、無效完整音節預設清空緩衝區，並在未完成讀音期間吸收非注音鍵不中斷讀音。`te-core` 在 `smart_english = off` 時比照實作：同槽位取代（`replace_slot_key`）、聲調送出無效音節時清掉未完成讀音、未完成讀音期間忽略非注音按鍵，並停用自動轉英與英文接注音切分。）

9. **選項**

   | 設定 | 值 | 預設 | 說明 |
   | --- | --- | --- | --- |
   | `english_candidates` | `on`、`off` | `on` | 英文段按 ↓ 開英文候選 |
   | `english_autocomplete` | `on`、`off` | `on` | 顯示一個補全，Tab 或組字結尾的 → 接受 |
   | `english_popup_auto` | `on`、`off` | `off` | 打英文時自動開候選（決策 4） |
   | `english_min_chars` | 1–5 | 2 | 補全與自動開候選要打幾個字 |
   | `english_case_variants` | `canonical`、`all`、`off` | `canonical` | `canonical` 給詞表的寫法；`all` 再加開頭大寫與全大寫；`off` 只照輸入的大小寫 |
   | `english_select_append_space` | `off`、`smart`、`on` | `off` | 選詞後是否加空白 |
   | `english_learning` | `on`、`off` | `on` | 學習選過的英文詞（`learning = off` 時也不學） |
   | `english_in_english_mode` | `on`、`off` | `off` | 英文模式也組字並選詞 |
   | `smart_english` | `on`、`off` | `on` | 智慧模式自動判斷英文（決策 8） |

   設定視窗放在「詞庫與英文」頁（[ADR-0036](0036-settings-tabs-and-shortcut-recording.md)）。

10. **C ABI 與前端**：英文候選共用現有的候選窗與 `te_engine_candidate*`（標籤照 ADR-0035 決策 10）；新增 `te_engine_completion`；`te_user_words_forget` 的清除數含英文學習詞。前端要顯示補全（決策 3）並送出 Tab。

11. **效能與驗證**
    - 前綴查找用排序好的詞表二分搜尋，每鍵只算第一個補全；開候選時才算到 45 個。實作後以 `cargo bench -p te-data` 確認在 [ADR-0015](0015-conversion-evaluation-and-latency.md) 的延遲預算內。
    （2026-12-15 量測，Windows release：`cargo bench -p te-data` 加上「所有 1～2 個字母的輸入按 ↓」，702 個輸入 × 20 輪，含 `wants_key` 試算的那一次：p50 2.2 µs、p99 1.39 ms、最大 3.3 ms，在 5 ms 內；前綴越短要排序的詞越多，單一字母最慢。轉換 127／140、混打英文 26／28 不變。Mac（Apple Silicon）同一個量測：p50 1.6 µs、p99 1.19 ms、最大 2.35 ms。）
    - golden 測試：↓ 不再切斷英文段、候選的內容與順序、大小寫跟隨、Tab 與 → 接受、自動跳出時 Space 的行為、選詞後接注音、Backspace、學習與忘詞、`smart_english = off`。
    - 中英混打評測集與轉換評測的結果不能變差（英文詞表的判斷沒有改）。
    - 四個前端的補全顯示與英文候選要實機確認；做不到的在 ISSUE-0002、0008、0010、0015 標「未驗證」。

## 考慮過的選項

- **打英文就自動跳出候選當預設**：選字最直接，但打一般英文句子時候選窗一直出現，Space 也不能翻頁；做成進階選項。
- **灰字直接畫在組字區**：最接近 F-06 的描述，但 Windows 的組字文字在文件裡，失焦時會留下補全的文字；先放在提示框。
- **英文學習詞寫進 `learned/words.txt`**：少一組檔案，但中文學習詞的格式有讀音欄，英文沒有讀音，也會佔掉中文的 10,000 筆。
- **英文自訂詞寫進 `user-phrases.txt`**（沒有讀音的行）：只有一個自訂檔，但改了既有的格式，舊版會把這些行當成錯誤。
- **先引進 Google Books Ngram**：同一層內的排序比較準，但要新的授權審查與署名，第一期用已審過的 SCOWLv2 就能把流程做完。
- **新增「純注音」第三種模式**：單按 Shift 的循環會變成三種，和華碩的操作不同；改成智慧模式的開關。

## 後果

- 需求 F-06 有了做法（第一版顯示在提示框）；需求規格「沒有純注音模式」加註 `smart_english = off`。
- `te-data` 多一份保留大小寫的候選詞表，安裝檔變大（實作後量測）；中英判斷用的詞表不變。
- 使用者資料夾多了 `user-english.txt` 與 `learned/en-*.txt`；`docs/settings.md` 的檔案表、「清除記住的詞」的說明、`te-sync` 的同步清單（ADR-0028）都要更新。
- 修掉英文段按 ↓ 會被切斷的現有問題；在本 ADR 實作前，這個問題照舊存在。
- 2026-12-15 實作第二部分（決策 3，決策 9 的 `english_autocomplete`、`english_min_chars`）：C ABI 新增 `te_engine_completion`，四個前端在讀音提示的位置顯示補全；按鍵表多了 `key.comp.accept_completion`。設定視窗還沒有這兩個選項。
- 2026-12-15 實作第一部分（決策 1、2、5，決策 7 的選詞後定案，決策 9 的 `english_candidates`、`english_case_variants`）：英文候選沿用 `te_engine_candidate*`，C ABI 介面與 `te_ime.h` 不變；C ABI 的 `te_engine_new` 與 Windows 前端掛上內建的候選詞表。設定視窗還沒有這兩個選項。還沒做的（第二部分完成決策 3 之後）：決策 4、6（含第 2 層之前的英文學習詞與 `user-english.txt`）、7 的其他部分、8，以及決策 9 其他的設定。
- 2026-12-17 實作第三部分（完成本 ADR 剩餘決策 4、6、7、8、9，另補上 ADR-0019 決策 8 預留的 `bare_initial` 設定）：
  - `te-core`：`user_files.rs` 與 `user_dict.rs` 支援 `user-english.txt`（1 MiB 上限）與 `learned/en-words.txt`／`en-journal-*.txt`／`en-journal-sync.txt`（`# te.ime user english 1`，共用 `learned/lock` 與邏輯時鐘、獨立 10,000 筆配額），`english.rs` 合併第 1 層使用者英文詞，`engine.rs` 實作英文學習與 `Shift+Delete` 遺忘、`english_popup_auto`（Code 模式停用、Space 不翻頁、字母選字鍵退回 `1–9`）、`english_select_append_space`（`off`/`smart`/`on`）、`english_in_english_mode`（Code 模式停用）與 `smart_english = off`；`settings.rs` 新增 6 個設定（`LISTED = 35`），C ABI 無需改動 `te_ime.h`（`te_user_words_forget` 與 `te_settings_editor_*` 自動涵蓋）。
  - `te-sync`：同步清單新增 `user-english.txt`，快照以向下相容的選用區段 `learned_en` 同步英文學習詞、墓碑與全域清除。
  - 三平台設定視窗（macOS SwiftUI、Linux GTK 4、Windows Win32）的「詞庫與英文」分頁補齊全部 10 個英文與智慧判斷選項（含 `bare_initial`）。
  - 效能與評測（Apple Silicon release，`cargo bench -p te-data`）：轉換 127／140（90.7%）、混打英文 26／28、100 音節含 10k 學習詞＋10k 資料包 p99 654.3 µs、英文 ↓ p50 1.75 µs／p99 1.21 ms、補全連同 Tab 每鍵 p50 0.79 µs／p99 20.8 µs，全數在 5 ms 目標內。
- 未驗證、要實機確認的：四個前端的補全顯示位置、Tab 在各 app 裡是否被 app 先拿走（例如表單的 Tab 換欄位：只有組字中才攔）、自動跳出候選時的打字手感、`english_in_english_mode` 與 `smart_english = off` 實機打字，以及三平台「詞庫與英文」設定視窗（Windows MSVC 建置另待 CI／Windows 主機驗證）。
