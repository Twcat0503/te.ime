# ADR-0023: 使用者設定：共用的純文字設定檔

- 狀態：已接受
- 日期：2026-12-10
- 範圍：core
- 取代：—

## 背景

核心已經有幾個設定（左右 Shift、單按 Shift 的按住門檻、Caps Lock 的大小寫），但沒有地方存：前端在程式裡寫死預設值，使用者改不了（需求的「左右 Shift」寫著「C ABI 已開放，尚無設定介面」）。需求 F-10（Ctrl＋符號全形標點，預設關閉）、F-15（設定介面）、「模式範圍」的「每個 app 各自」、研究 12 的候選窗字型大小也都在等設定機制。

其他輸入法的做法：新酷音（Windows）有獨立的設定程式，設定存在登錄，app 取得焦點時重新載入，並替 app container 開放讀取權限（[研究 10](../research/10-windows-ime-baseline.md)）；Fcitx5、vChewing 各用自己平台的設定系統（[研究 07](../research/07-popular-ime-behaviors.md)）。

維護者 2026-12-10 決定：

- 設定存在**四個平台共用的純文字設定檔**，由核心解析（不用各平台的原生儲存）。
- 第一批開放四組：Shift 與 Caps Lock、模式範圍與預設模式、標點、候選窗外觀。
- 介面先做 **Windows 的設定視窗**；macOS、IBus、Fcitx5 先讀設定檔，介面之後做。
- 這次不做使用者詞庫（需求 F-11）。

## 決策

1. **一個 UTF-8 文字檔 `settings.ini`**，放在使用者的設定資料夾：
   - Windows：`%APPDATA%\te.ime\settings.ini`（`FOLDERID_RoamingAppData`）
   - macOS：`~/Library/Application Support/te.ime/settings.ini`
   - Linux：`$XDG_CONFIG_HOME/te.ime/settings.ini`（沒設時 `~/.config/te.ime/settings.ini`）

   之後的使用者詞庫也放在同一個資料夾。

2. **格式**：一行一個 `key = value`；`#` 或 `;` 開頭的行與行尾 `#` 之後是註解；空白行忽略；可以有 BOM、CRLF。沒寫的 key 用預設值；不認得的 key 與不合法的值都忽略並記一筆警告（只記行號與 key，不記整行內容），其他設定照常生效；同一個 key 寫兩次以後面的為準；超過 64 KiB 的檔案整個不讀。這個格式只用標準函式庫就能解析，不加依賴。

3. **第一批的設定**（值與預設）：

   | key | 值 | 預設 | 誰處理 |
   | --- | --- | --- | --- |
   | `shift_toggle` | `both`、`left`、`right`、`off` | `both` | 核心 |
   | `shift_tap_timeout_ms` | 0–5000，0 是不限 | 250 | 核心 |
   | `caps_lock` | `upper`（只鎖大寫，照樣打注音）、`lower`（一律英文小寫） | Windows、Linux `upper`；macOS `lower`（需求的平台差異） | 核心 |
   | `mode_scope` | `global`（所有 app 共用）、`app`（每個 app 各自） | `global` | 前端（決策 6） |
   | `default_mode` | `smart`、`english` | `smart` | 前端（決策 6） |
   | `chinese_punctuation` | `on`、`off` | `on` | 核心（決策 5） |
   | `ctrl_punctuation` | `on`、`off` | `off` | 核心（決策 5） |
   | `font_scale` | 50–300（百分比） | 100 | 前端（決策 7） |

   布林值也接受 `true`／`false`、`yes`／`no`、`1`／`0`。

4. **分工**：`te-core` 的 `settings` 模組定義設定、各平台預設值、解析、寫回（只改有變的值，保留使用者的註解與不認得的行），以及「檔案的修改時間或大小變了才重讀」的 `SettingsFile`；`Engine::apply_settings` 套用核心處理的設定。`te-capi` 提供 `te_settings_refresh`（重新讀取）、`te_engine_apply_settings`（套用到引擎）、`te_settings_mode_scope`／`te_settings_default_mode`／`te_settings_font_scale`（前端處理的值）、`te_settings_path` 與 `te_engine_set_app`（決策 6）；Windows 前端與設定程式直接用 `te-core`。**前端只負責「何時重讀」**：取得焦點（Windows 的焦點變更與啟用、macOS 的 `activateServer`、IBus 的 `focus_in`、Fcitx5 的 `activate`）時呼叫，檔案沒變就只是一次 `stat`。不開監看檔案的執行緒；改完設定切回 app 就生效。

5. **標點設定**：
   - `chinese_punctuation = off`：智慧模式的 Shift＋符號照 ADR-0020 之前的方式處理（半形；有組字時加入組字區，沒有就交給 app），`'` `[` `]` 先送出組字再交給 app。接在未完成按鍵後面的 `'` `[` `]` 照舊屬於英文字（`don't`、`I'm`）。英文模式本來就是半形，不受影響。（2026-12-14 起 Shift＋, Shift＋. Shift＋' 的半形是 `,` `.` `;`，並可逐一設定與用快捷鍵切換，見 [ADR-0034](0034-punctuation-width.md)。）
   - `ctrl_punctuation = on`（需求 F-10）：智慧模式的 Ctrl＋`,` `.` `'` `;` `/` 與 Ctrl＋Shift＋`1` 打出「，。、；？！」，按鍵照小麥注音 `BPMFPunctuations.txt` 的 `_ctrl_punctuation_`（MIT；只參考對照）。和其他中文標點一樣：有組字時加入組字區、切開轉換，沒有組字時直接送出；候選窗開著時先關掉。其他 Ctrl 組合、英文模式照舊交給 app。微軟注音與華碩的實際對照還沒實測（[ISSUE-0003](../issues/0003-asus-ux-hands-on-check.md) 第 10 項），不同時再改。macOS 送 Ctrl＋Shift＋`1` 時字元是 `1`（輸入法收到的事件不套用 Shift），所以 `1` 加 Shift 也算。

6. **模式範圍與預設模式**：`global` 是目前的行為（所有 app 共用一個模式）。`app` 時每個 app 有自己的模式，「app」以各平台能取得的身分為準：Windows 是行程（DLL 在每個 app 的行程裡）；macOS 是 client 的 bundle ID；Fcitx5 是 `InputContext::program()`；IBus 拿不到 app 身分，是每個輸入框（input context）各自。`te-capi` 以前端給的 app 身分（`te_engine_set_app`）記各 app 的模式，沒給就是每個引擎各自。Windows 前端在 `global` 時照舊用 TSF 的 global compartment，`app` 時改用 DLL 在該行程裡的模式，同一行程的其他執行緒在取得焦點時跟上。（2026-12-24：`global` 時系統不提供 compartment，每個行程就沿用最後知道的模式，見 [ISSUE-0032](../issues/0032-windows-shared-mode-refused.md)。）`default_mode` 是 te.ime 啟動時（`global`；Windows 是 compartment 還沒有值的時候）或某個 app 第一次取得焦點時（`app`）的模式；之後重讀設定不改目前的模式。

7. **`font_scale`**：Windows 與 macOS 自己畫的讀音提示框、候選窗、切換通知的字級，以百分比乘上原本的大小。IBus、Fcitx5 的候選窗由框架的面板畫，字型跟著面板設定，不套用。

8. **Windows 設定程式 `te-settings.exe`**（`frontends/windows/settings/`，x64）：
   - Win32 原生視窗與標準控制項（下拉選單、核取方塊、按鈕），用系統的訊息字型，per-monitor DPI；不用 `.rc`，common controls 6 的 manifest 由連結器嵌入。鍵盤可以操作（Tab、方向鍵、Enter、Esc、助記鍵）。
   - 從工作列輸入指示器的選單「設定…」與開始功能表的「te.ime 設定」捷徑（`install.ps1` 建立）開啟；已經開著時帶到前景。選單由 DLL 交給 shell（`explorer.exe`）啟動設定程式，不由所在的 app 啟動：MSIX 封裝的 app 的子行程寫入 `%APPDATA%` 會被重導到封裝的私有位置，以系統管理員身分執行的 app 的子行程也會是系統管理員。
   - 存檔時只改有變的值，先寫暫存檔再取代，保留註解與不認得的行；有「開啟設定檔」按鈕，用預設的文字編輯器開啟。
   - 存檔時替設定檔加上 `ALL APPLICATION PACKAGES` 與 `ALL RESTRICTED APPLICATION PACKAGES` 的讀取權限（加在暫存檔上，改名取代後保留），Store app 等 app container 裡的 DLL 才讀得到設定；加權限失敗不影響存檔。使用者自己新建的檔案沒有這個權限，在設定視窗存一次就會補上（[設定說明](../settings.md)）。
   - DLL 以 `SHGetKnownFolderPath(FOLDERID_RoamingAppData, KF_FLAG_NO_PACKAGE_REDIRECTION)` 找設定檔：在 app container 裡不加這個旗標，拿到的是封裝自己的資料夾。
   - 在 app container 裡的 app（Store app 等）不能啟動一般行程，選單的「設定…」在那裡停用；DLL 上一層資料夾沒有 `te-settings.exe`（例如從建置資料夾註冊的 DLL）時也停用。
   - DLL 實作 `ITfFnConfigure`（2026-12-10 補上），讓控制台類的程式能開啟同一個設定程式：class factory 收到 `IID_ITfFnConfigure` 或 `IID_ITfFunction` 時給一個只有這個介面的小物件，不建立輸入引擎；text service 本身也實作它，給先建立物件再查詢介面的呼叫端。`Show` 照選單的方式交給 `explorer.exe` 啟動、不等設定程式關閉就回傳，設定程式不可用（app container、找不到 `te-settings.exe`）時回 `E_FAIL`。2026-12-10 在 Windows 11（組建 26300）實機看過：「設定」app 的鍵盤清單裡 te.ime 的「⋯」只有「移除」，沒有微軟注音那樣的「鍵盤選項」，而且「設定」顯示這個選單時沒有載入 te.ime 的 DLL，所以它不是靠建立 `ITfFnConfigure` 判斷；舊的「文字服務和輸入語言」對話方塊在 Windows 11 會直接轉到「設定」。設定說明因此不寫這條路徑，條件另外查（[ISSUE-0010](../issues/0010-windows-frontend-hands-on.md)）。
   - DLL 照舊不寫設定檔，只讀。（2026-12-11 起 DLL 會寫使用者詞庫的學習紀錄，見 [ADR-0025](0025-user-dictionary-and-learning.md) 決策 8。2026-12-14 起全形／半形的快捷鍵與選單會寫入設定檔的 `chinese_punctuation`，app container 裡不寫；設定程式只寫入視窗裡改過的設定，見 [ADR-0034](0034-punctuation-width.md) 決策 5。）

## 考慮過的選項

- **各平台的原生儲存**（登錄、UserDefaults、GSettings、Fcitx5 設定）：Fcitx5 可以直接用 fcitx5-configtool 的介面，但四個平台格式不同、不能互相複製，每個前端都要寫讀寫程式。維護者選了共用檔案。
- **TOML、JSON**：要加解析的 crate；設定只有十來個鍵值，`key = value` 夠用，使用者也看得懂。
- **監看檔案變更**（ReadDirectoryChangesW、FSEvents、inotify）：每個 app 的行程裡多一個執行緒或回呼；取得焦點時比對修改時間已經夠快，設定程式關掉後使用者一定會切回 app。
- **Ctrl＋符號用 Shift＋符號的整張表**（Ctrl＋`[` 打「」」等）：會搶走更多 app 快捷鍵（Ctrl＋`[` 在編輯器是縮排），先照小麥注音的六個。
- **`font_scale` 用點數**：各平台原本的字級不同（Windows 12／14／16 pt、macOS 16 pt），同一個點數在兩邊大小不同；百分比在每個平台都是「比原本大多少」。

## 後果

- 使用者能改左右 Shift、按住門檻、Caps Lock、模式範圍、預設模式、兩種標點與字級；Windows 有設定視窗，其他平台要用文字編輯器改設定檔（路徑與選項寫在 [設定說明](../settings.md)，設定檔開頭也有連結）。
- 新的設定都加在 `te-core` 的 `settings` 模組：一個 key、預設值、解析與寫回的測試；需要前端處理的才另外加 C ABI 的讀取函式。
- 設定檔不是使用者輸入的內容，但仍然只記行號與 key，不記值以外的內容（[logging](../architecture/logging.md)）。
- 未驗證、要實機確認的：app container 裡的 DLL 能不能讀到 `%APPDATA%` 裡加了權限的檔案（新酷音用登錄做到同樣的事）；交給 `explorer.exe` 啟動的設定程式是否真的脫離 MSIX 封裝與系統管理員權限；Windows「設定」app 依什麼條件替第三方輸入法顯示「鍵盤選項」（2026-12-10 實機確認 te.ime 目前沒有）；macOS 以 bundle ID 分開模式；IBus、Fcitx5 的焦點事件時機。
- 在 MSIX 封裝的終端機或開發工具裡直接執行 `te-settings.exe` 時，Windows 可能把它的寫入重導到那個封裝的私有位置，其他 app 讀不到；從開始功能表或輸入指示器開啟才可靠。
