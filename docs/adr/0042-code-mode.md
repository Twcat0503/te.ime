# ADR-0042: Code 模式（開發者友善輸入與 App 自動切換）

- 狀態：已接受
- 日期：2026-12-17
- 範圍：core, macos, windows, ibus, fcitx5
- 取代：—
- 依據：[研究 21](../research/21-developer-code-mode-and-app-detection.md)、[ADR-0003](0003-smart-and-english-modes.md)、[ADR-0020](0020-chinese-punctuation.md)、[ADR-0034](0034-punctuation-width.md)、[ADR-0038](0038-english-word-selection.md)、[ISSUE-0017](../issues/0017-mixed-number-misconversion-and-escape.md)

## 背景

開發者在 IDE、程式編輯器或終端機（含 Python IDLE 等工具）同時撰寫程式碼、指令、Markdown 文件與中文註解／AI prompt 時，常遭遇四類輸入摩擦：

1. 一般輸入法輸出全形標點或 `<` → `，` 等對應會直接破壞程式碼語法；
2. 智慧混打容易把包含注音／聲調鍵字元的識別字（`user_id`、`std::vec`、`src/main.rs`、`v1.2`、`gpt4`、`k8s`）或短識別字（`up`、`1945`）誤轉成注音或自中間切開；
3. Vim／Modal 編輯使用者打完中文註解按 `Esc` 回 Normal 模式時，若未自動切回英文會誤把 `hjkl` 打成注音；
4. 手動反覆切換輸入法或靠外部工具寫 YAML／Hammerspoon 規則在跨平台間行為不一致。

維護者於 2026-12-17 確認 Code 模式的設計定位：作為疊加層與現有雙態模式協同運作、進入 IDE／自訂 App 預設切入「Code 智慧模式」（可設定改為進 IDE 先切純英文）、內建 Vim 友善 `Esc` 切換且於 Code 模式下預設開啟。

## 決策

### 1. 疊加狀態層（不改變單按 Shift 雙態循環）

- `code_mode: bool` 作為**環境疊加層**獨立存在於 `Mode::{Smart, English}` 之外：
  - 單按 Shift（`Action::ToggleMode`）仍只在「智慧 ↔ 純英文」之間切換，完全保留 [ADR-0003](0003-smart-and-english-modes.md) 的肌肉記憶，不增加第三種模式循環。
  - Code 模式僅在 `Mode::Smart` 下啟用開發者輔助規則（半形標點、識別字鎖定、關閉英文 Tab 自動補全、Vim `Esc` 自動切英）；處於 `Mode::English` 時維持純英文透傳，但仍記住 `code_mode = true`，單按 Shift 切回智慧時即為 Code 智慧模式。
  - 新增全域可綁定動作 `key.global.toggle_code_mode`（`Action::ToggleCodeMode`，預設無快捷鍵，可於設定檔自訂）與四平台選單切換項目；切換通知啟用時（`switch_notice = on`）顯示單字徽章「碼」（開啟）／「常」（關閉）（IBus、Fcitx5 沒有徽章：IBus 在讀音提示的位置顯示「Code 模式」或「一般模式」，Fcitx5 在輸入法名稱後面加上「[Code]」）。

### 2. 進入 IDE 或自訂 App 自動開啟與還原

- 設定檔新增 5 個 `[general]` 選項：

  | 設定鍵 | 值 | 預設 | 說明 |
  | --- | --- | --- | --- |
  | `code_mode_auto_ide` | `on`、`off` | `on` | 切換至內建常見 IDE／編輯器／終端機（或 IBus 偵測到 Terminal）時自動開啟 Code 模式 |
  | `code_mode_entry` | `smart`、`english` | `smart` | 自動進入 Code App 時的起始模式：`smart`（Code 智慧模式）或 `english`（切至純英文，離開時還原先前模式） |
  | `code_vim_mode` | `on`、`off` | `on` | 在 Code 智慧模式且無組字／無候選窗時，按 `Esc`（或 `Ctrl+[`）透傳給編輯器並切為純英文 |
  | `code_mode_apps` | 逗號分隔清單（支援 `*` 萬用字元與 `:smart`／`:english` 後綴） | 空白 | 額外自動開啟 Code 模式的 App 清單（bundle ID、`.exe` 名或程式名，不分大小寫） |
  | `code_mode_exclude_apps` | 逗號分隔清單（支援 `*` 萬用字元） | 空白 | 不自動開啟 Code 模式的例外 App 清單（優先於 `code_mode_apps` 與 `code_mode_auto_ide`） |

- **比對規則（`te_core::code_mode::matches_app` 與 `match_app_entry`）**：先正規化（去掉 `gtk3-im:`／`gtk4-im:`／`gtk-im:` 前綴），再進行一般 `*` 萬用字元比對（`wildcard_match`，可出現於前、中、後任一位置，但拒絕孤立的 `*`）；同時比對完整識別字與路徑最後一段（basename）。`code_mode_exclude_apps` 優先；未排除時若符合 `code_mode_apps`，或 `code_mode_auto_ide = on` 且符合 `is_terminal` 或內建 `BUILTIN_IDE_APPS` 清單（涵蓋 VS Code／VSCodium、Cursor、Windsurf、Zed、Xcode、Android Studio、Fleet、JetBrains 全系列 `com.jetbrains.*`/`jetbrains-*`、Sublime Text、Helix、Kate、Geany、Gedit、GNOME Text Editor、Emacs、Neovide、Vim/MacVim、Eclipse、Notepad++、Terminal、iTerm2、Ghostty、Alacritty、Kitty、WezTerm、Warp、Rio、Tabby、Hyper、GNOME Terminal/Console、Konsole、Xfce Terminal、Foot、Tilix、Terminator、Windows Terminal、PowerShell/pwsh、Command Prompt、IDLE 等），即判定為 Code App。
- **單一 App 起始模式覆寫（`:smart` / `:english`）**：`code_mode_apps` 項目可選填 `:smart` 或 `:english` 後綴（例：`com.microsoft.VSCode:smart, ghostty:english`），覆寫該 App 進入時的起始模式，未指定時沿用全域 `code_mode_entry`。
- **選單就地鎖定／排除目前 App**：四平台輸入法選單於前景識別字有效時，動態提供就地設定項目（經 `te_engine_app_id`、`te_engine_code_app_rule`、`te_engine_code_app_entry`、`te_engine_pin_code_app` 寫入 `settings.ini` 並清除工作階段暫存覆寫），可將目前 App 設為自動 Code 模式（支援預設／智慧／英文）、永不開啟或還原預設。
- **結構化 App 管理介面與內建清單檢視**：三平台設定視窗透過 C ABI（`te_settings_editor_code_app*`、`te_settings_editor_set_code_app_rule`、`te_builtin_ide_app*`、`te_code_app_is_builtin`）提供結構化規則列（每列切換預設／智慧／英文／永不開啟或移除）、原生選擇器（macOS `.app` 選擇器／拖放／執行中 App 清單、Linux GTK 4 已安裝 `GAppInfo` 與檔案選擇器、Windows 視窗選擇 Modal 配執行中視窗清單與 `.exe`/`.lnk` 選擇器）及可展開的內建 IDE／終端機參考清單，不再要求使用者手寫逗號分隔識別字。
- **手動覆寫與離場還原**：在某個 App 中透過選單或快捷鍵手動開／關 Code 模式，會暫存為該 App 的工作階段覆寫，切換視窗再回來不會被覆寫回去（直到重新設定相關選項、經選單就地鎖定或重啟程序）；當有效起始模式（單一 App 覆寫或全域 `code_mode_entry`）為 `english` 時，首次自動進入 Code App 記住離開前的非 Code 模式並切到英文，離開切回非 Code App 時還原該模式（`mode_scope = app` 下以該 App 各自紀錄為準）。
- **最近使用過的 App（記憶體限定）**：C ABI 的 `CodeModeTracker` 僅於記憶體中保存最多 10 個最近聚焦的非泛用 App ID（過濾 `xim`、`qibusinputcontext` 等泛用字元，絕不寫入 log 或磁碟），供同行程設定介面（如 macOS 設定視窗）提供一鍵加入 `code_mode_apps`。

### 3. Code 智慧模式輸入與編輯器協作規則

1. **一般標點全半形保護**：`code_mode = true` 時，`Engine::punctuation` 一律不對一般單鍵／Shift 符號套用中文全形標點或 `ADR-0034` 轉碼，輸出原始 ASCII 標點；但顯式修飾鍵標點（`mod_punct.*`、`ctrl_punctuation`、Mac `Option+-`／`Option+;` 等）不受影響，方便在註解內隨時打出 `，。、「」—；`。
2. **不阻塞 IDE 自動補全括號／引號**：在 Code 智慧模式下，未含已定案中文音節時按下 `(` `)` `[` `]` `{` `}` `<` `>` `"` `?` `!` `+` `*` `|` `&` `^` `%` `#` `~` `=` `;` `,` `` ` `` 等非識別字連接符號，會先就地送出當前純英文組字並直接**放行原鍵**給編輯器，確保 VS Code／JetBrains／Xcode 原生的成對括號補全與快捷觸發正常運作（IME 不主動產生配對右括號）。
   - **有中文時的右邊符號（2026-12-23 維護者同意修改，[ISSUE-0026](../issues/0026-code-mode-closing-pair.md)）**：組字有中文時，`"` `)` `]` `}` 也先送出組字再放行原鍵。編輯器要收到按鍵本身，才會跳過它自動補上的右邊符號；原本收進組字區，`"你好"` 會變成 `"你好""`。其他符號（`(`、`!`、`?` 等）照舊留在組字區，前面的中文還可以改字。
   - 代價：打了右邊的符號後，前面的中文已經送出，不能再按 ↓ 改字；接著按 `Enter` 會直接交給應用程式（編輯器換行、終端機執行），不再是送出組字。和原本只有英文時、以及 `你好]` 的行為一致。
   - **右單引號（2026-12-23 維護者同意，ISSUE-0026）**：前面有還沒關的 `'` 時，英文後面的 `'` 當成右引號，先送出組字再放行原鍵；其他情況照舊是英文字的一部分（`don't`）。引號裡的撇號（`'don't'`）也會先送出，緊接在後面的英數字維持英文，所以打出的文字一般不變（少數例外見 ISSUE-0026）。引號的狀態只看 te.ime 送出或放行過的字，移動游標、換行或失焦後重新開始。
   - **單獨的符號鍵加 `Space`（2026-12-23 維護者同意，[ISSUE-0027](../issues/0027-code-mode-symbol-keys-as-zhuyin.md)）**：讀音只有一個由符號鍵打出的注音時（大千的 `,` `;` `-` `.` `/`），按 `Space` 就是符號本身加空白，不是注音（`c[0], x`、`f(); `）。加聲調鍵照舊是注音（`-3` 是 ㄦˇ），運算子、左括號、逗號後面的負數除外（見下面「運算子後面的數字」）。例外是倚天 41 等配置放在符號鍵上的 ㄓㄔㄕㄗㄘ，它們本身是音節，前面有中文時仍是注音（「你好之」）。代價是 Code 模式不能用 `. ` 打「區」這類一聲字。
   - **單字母變數（2026-12-23 維護者同意，ISSUE-0027）**：一個字母加 `Space` 在大千常是一聲字（`y ` 是「資」、`i ` 是「喔」），程式碼裡則常是變數。不能一律當成字母，否則行首、註解、`fix: ` 後面的「資料」「失敗」「一個」會打不出來，所以依讀音與前後文判斷：
     1. 很少用來開頭的讀音一律是字母，大千是 `i` `j` `k` `b` `o` `l` `p` `m` `h`（`for i in`、`i, j, k`）。例外：前面是 `//`、`#` 註解或中文時照舊是注音。
     2. 常用來開頭的讀音（ㄓㄔㄕㄗㄙ、ㄧ、ㄢ；大千是 `t` `g` `y` `n` `u`），只有緊接在「小寫單字母＋逗號」（`x, y`），或「小寫單字母、`)`、`]`＋前後有空白的運算子」（`x + y`、`a[0] = n`）後面才是字母。同樣位置的「英數字＋`,` `;`」也是（`i < n; `，否則是「桑」）。較長的名稱不算，因為 `title = 資料`、`OK, 資料` 也很常見；`|` 不算，因為它也是 Markdown 表格的分隔。
     3. 已經變成中文，但接下來的鍵證明它是變數時，整段改以原始按鍵送出：後面是運算子（`y = `、`n - 1`、`n != 0`）、`in` `of` `if` `else` `and` `or` `is` `not` 加 `Space`（`for n in`），或一串單字母的結尾（`m, n = `、`(u, v)`；`m, ` 是「約」、`u, ` 是「耶」）。選過字、移動過游標，或字的兩邊是成對的符號（`**一**`、`|一|`、`<b>一</b>`）時不改。
   - **運算子後面的數字（2026-12-23 維護者決定，[ISSUE-0029](../issues/0029-code-mode-number-after-operator.md)）**：運算子、左括號 `(` `[` `{`、逗號後面的數字一律是數字，不組成注音（`user_id = 284`，原本是「大」）。
     - 算數字的按鍵：整數、小數、前面有 `-` `+` `&` 的數字；運算子與左括號後面還有分數（`5/4`），運算子與陣列的 `[` 後面還有接著分號的（`x = 5; `、`vec![1; 5]`）。有字母鍵的照舊是中文（`title = 的`）。純數字加 `Space` 照 [ADR-0044](0044-numbers-in-smart-mode.md)，所以 `title = 知道` 不變。
     - 算運算子的符號：等號類與 `&&`、`||` 不管空白；其他的（`+` `-` `*` `/` `%` `<` `>` 等）兩邊要都有空白或都沒有，否則是文字（`100% 正確`、`**API** 正常`）。`|` 不算，和單字母變數相同。
     - 照舊是中文的地方：註解與引號裡、同一行前面已經有中文、標籤的 `>` 後面，以及行首的清單與引言（`- 大`、`> 大`）。引號、註解與標籤的狀態只看 te.ime 送出或放行過的字；按方向鍵、滑鼠點到別處或失焦後可能判斷錯，結果和沒有這條規則時一樣，或少數中文變成數字。
     - 代價：`title = 大`、`OK, 大家`、`foo (大小)`、`[只要](a.md)` 這種寫法，以及 `title = 當前`（`2; ` 是「當」），要先打引號或改用一般的智慧注音。
   - 單字母變數的代價：Code 模式的行首不能用 `i ` 打「喔」、`j ` 打「污染」的「污」；`x, 資料` 這種單字母後面接中文的，第一個字會變成字母。需要時改在一般的智慧注音打。
3. **識別字 token 鎖定（`in_code_token`）**：若正在輸入的英文段屬於程式碼 token 語境——結尾或段內剛打過英數字母、或緊接在識別字連接符號（`_`、`$`、`@`、`.`、`:`、`/`、單個 `-`、`->`、`=>`）之後且其前為英數或對應前綴（例如 `std::`、`foo.`、`src/`、`--flag`、`a->`）——後續英數字與 `_` 直接維持英文段、不啟動注音；反之在空白、`//`、`#`、引號或括號之後（如 `// 你好`、`//你好`、`#你好`、`print("你好")`），照常啟動智慧注音。
4. **抑制程式碼識別字與數字誤切（`find_split`）**：Code 模式下若當前 `keys` 含有任何非英文字母（如 `gpt4`、`k8s`、`v1.2`、`user_id`）或在第一個字元之後曾用 Shift（如 `getURL`、`camelCase`），禁止 `split_english` 切出注音；註解中以純數字與聲調打中文（如 `284` 大、`204` 但、`94` 愛）因仍屬合法讀音前綴路徑，照常成詞（運算子、左括號、逗號後面除外，見第 2 點）。
5. **關閉英文 Tab 自動補全**：Code 模式下 `Engine::completion_target()` 回傳 `None`，避免 `Tab` 與行尾 `→` 干擾 IDE 的 LSP／Copilot／Snippet；手動按 `↓` 仍可開啟英文單字候選清單。

### 4. 一鍵原始按鍵送出（`Action::CommitRaw`）

- 新增 `Context::Composing` 動作 `key.comp.commit_raw`（`Action::CommitRaw`，預設 `ctrl+shift+enter`，可於按鍵檢查與設定檔自訂），並讓 `Unit::Syllable` 保存該音節原本按下的鍵盤字元序列。
- 在任何智慧組字（一般智慧模式或 Code 智慧模式）中觸發 `CommitRaw`，立即把所有單位與未完成讀音依原始輸入按鍵串接送出（例：`up `「因」→ `"up "`、`1945`「敗5」→ `"1945"`、`su3cl3` → `"su3cl3"`），且**不寫入學習詞庫**，同時推進 [ISSUE-0017](../issues/0017-mixed-number-misconversion-and-escape.md) 的一鍵反悔機制。

### 5. Vim 友善 `Esc` 切換（`code_vim_mode`）

- 當 `code_mode = true` 且 `code_vim_mode = true`（預設開啟）：
  - 若 `mode == Mode::Smart` 且**沒有組字也沒有開著候選窗**，按下無修飾鍵的 `Esc`（或未被全域快捷鍵／`mod_punct` 佔用的 `Ctrl+[`）時，核心將 `mode` 設為 `Mode::English` 並回傳 `false`（讓 `Esc` / `Ctrl+[` 照常送進編輯器退回 Normal 模式）。
  - 若正在組字中或候選窗開啟時按 `Esc`，仍執行原本的 `Action::Cancel` 或 `Action::CandidateClose`，維持在 `Mode::Smart`。

### 6. 四平台前端 App 與 Terminal 來源

- **macOS**：沿用 [InputController.swift](../../frontends/macos/Sources/TeIME/InputController.swift) 傳遞 `client?.bundleIdentifier()`。
- **Fcitx5**：沿用 [teime.cpp](../../frontends/fcitx5/src/teime.cpp) 傳遞 `ic_->program()`。
- **Windows**：[tip.rs](../../frontends/windows/src/tip.rs) 以既有的 `GetModuleFileNameW(None, ...)` 取得宿主執行檔路徑。
- **IBus**：[engine.c](../../frontends/ibus/src/engine.c) 啟用 `has-focus-id = TRUE`，由 `focus_in_id` 取得 client 名稱，並由 `set_content_type`／`ibus_engine_get_content_type` 偵測 `IBUS_INPUT_PURPOSE_TERMINAL` 呼叫新 C ABI `te_engine_set_terminal`。

## 考慮過的選項

- **新增 `Mode::Code` 作為第三種主模式**：單按 Shift 會變成「智慧 → Code → 英文」三態循環，違反 ADR-0003 且打斷一般文書切換習慣；因此採用獨立的環境疊加層。
- **進 IDE 時一律強制切換系統輸入法（如呼叫外部 `macism`）或自動補右括號**：前者破壞核心統一管理且在沙盒／AppContainer 不可靠；後者會與所有現代 IDE 的自動成對括號雙重輸入。
- **由前端各自實作 Vim `Esc` 與 App 清單比對**：違反「所有輸入行為只在核心」原則；前端只負責回報 App／Terminal 識別資訊與顯示選單／設定介面。

## 後果

- 使用者在一般文件（瀏覽器、通訊軟體）的預設輸入行為完全不變；`Engine::default()` 預設 `code_mode = false`。
- C ABI（[core/te-capi/src/lib.rs](../../core/te-capi/src/lib.rs) 與 [te_ime.h](../../core/te-capi/include/te_ime.h)）新增 `te_engine_code_mode`、`te_engine_set_code_mode`、`te_engine_set_terminal`、`te_engine_app_id`、`te_engine_code_app_rule`、`te_engine_code_app_entry`、`te_engine_pin_code_app`、`te_builtin_ide_app_count`、`te_builtin_ide_app`、`te_code_app_is_builtin`、`te_settings_editor_recent_app_count`、`te_settings_editor_recent_app`、`te_settings_editor_code_app_count`、`te_settings_editor_code_app`、`te_settings_editor_set_code_app_rule`（含 `TE_CODE_APP_RULE_*`／`TE_CODE_APP_PIN_*` 與 `TeCodeAppEntry`）；設定檔新增 5 個 `[general]` 鍵與 2 個 `key.*` 動作。
- [ISSUE-0017](../issues/0017-mixed-number-misconversion-and-escape.md) 的「一鍵強制轉英反悔機制」由此 ADR 提供核心實作基礎；數字／時間／版號在一般智慧模式中的誤轉與 `<NUM>`／`<ENG>` bigram 仍留待後續專題處理。
