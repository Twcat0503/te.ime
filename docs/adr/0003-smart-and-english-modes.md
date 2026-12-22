# ADR-0003: 輸入模式：智慧注音／英文 + 純英文，單按 Shift 切換

- 狀態：已接受
- 日期：2026-12-03
- 範圍：core
- 取代：—

## 背景

一般注音輸入法（含微軟注音）是「中文 ↔ 英文」兩種模式。華碩智慧輸入法的核心差異是預設模式會自動判斷注音或英文、可中英混打。維護者以實機經驗確認（2026-12-03）：

| 項目 | 行為 |
| --- | --- |
| 模式 | 只有「智慧注音／英文」（預設）與「純英文」；**沒有純注音模式** |
| 切換鍵 | 單按 Shift |
| 切換時的組字 | 保留在組字區，不送出、不丟棄；之後的按鍵以新模式處理 |
| 左右 Shift | 使用者可在設定中自訂 |
| 智慧模式下 Shift+字母 | 輸出大寫英文 |
| CapsLock | 只鎖定大寫：智慧模式照樣組注音，英文變大寫；Shift+字母為純英文小寫；單按 Shift 照樣切換模式（同日以截圖更正，原記為「一律英文」） |
| 模式範圍 | 全域共用，與一般輸入法相同 |
| 數字鍵盤 | 只輸出數字（維護者預期；維護者用 TKL 鍵盤，華碩未實測） |
| 組字中的快捷鍵（Ctrl／⌘ 組合） | 交給應用程式（同日補充確認） |
| 模式指示 | Windows 狀態列圖示隨模式切換 |

同日維護者提供的截圖顯示智慧模式的組字畫面：

| 按鍵 | 文件中的組字區 | 浮動框 |
| --- | --- | --- |
| `5k` | `5k`（原始按鍵） | 藍框顯示讀音「ㄓㄜ」 |
| `5k4` | 「這」（底線，仍在組字中） | 灰框顯示下一字建議「是」 |
| CapsLock 開啟時 `5k` | `5K`（原始按鍵，大寫） | 藍框顯示讀音「ㄓㄜ」 |

## 決策

- 核心的模式是 `Mode::{Smart, English}`，預設 Smart；不提供純注音模式。（2026-12-17 [ADR-0042](0042-code-mode.md) 另於此雙態模型之上加入開發者環境疊加層 `code_mode: bool`，不改變單按 Shift 的雙態切換循環。）
- 「模式」與「組字緩衝區」分開管理：緩衝區由片段組成（注音音節、英文文字），切換模式不影響既有片段。
- 單按 Shift 的判定在核心：Shift 按下時記錄、期間有其他按鍵按下則取消、同側 Shift 在時間門檻內放開才切換。門檻預設 250 ms（同 Fcitx5），經 `te_engine_set_shift_tap_timeout` 設定，0 為不限（[ISSUE-0009](../issues/0009-lone-shift-hold-threshold.md)）。前端只負責送出左右 Shift 的按下與放開事件（`TE_KEY_SHIFT_LEFT`／`TE_KEY_SHIFT_RIGHT`）及時間 `time_ms`，Shift 事件一律不攔截。
- 使用者設定 `ShiftToggle::{Both, Left, Right, Off}`（預設 Both），經 `te_engine_set_shift_toggle` 開放給前端。
- 模式經 `te_engine_mode` 查詢，供各平台顯示模式指示：macOS 選單列輸入來源圖示、IBus 引擎屬性／符號、Fcitx5 `subModeLabel`／`subModeIcon`（2026-12-22 核對：Fcitx5 只做了 `subModeLabel`，沒有 `subModeIcon`；macOS 選單列圖示不會跟著模式改變，見 [ISSUE-0008](../issues/0008-macos-keys-shortcuts-mode.md)）。
- Shift+字母：沒有組字時直接交給應用程式（大寫英文）；有組字時加入組字區的英文片段。（2026-12-10 由 [ADR-0021](0021-zhuyin-after-english.md) 取代：智慧模式的 Shift+字母一律加入組字區的英文段，沒有組字時也是，由它開始組字；大小寫規則不變，Enter 只送出組字。這樣大寫開頭的字後面才能直接接注音。）
- CapsLock 的行為由 `te_engine_set_caps_lock_case` 設定，模式本身都不變，也不影響單按 Shift 的判斷：
  - `TE_CAPS_LOCK_UPPERCASE`（預設，照華碩；Linux）：只改變大小寫。智慧模式照樣組注音，未完成讀音的原始按鍵以大寫顯示（`5K`，因為當英文送出時就是大寫），讀音提示不變；Shift+字母為英文小寫（兩種模式皆同），由核心決定大小寫，因為 macOS 的 app 在 CapsLock 下按 Shift 仍打大寫，不能交給 app。注音鍵不分大小寫查表，因為 Linux 前端在 CapsLock 下收到的是大寫字元。
  - `TE_CAPS_LOCK_LOWERCASE`（macOS 前端，依 vChewing、McBopomofo 的慣例，維護者決定 Mac 特製）：字元鍵一律當英文，沒按 Shift 的字母為小寫，由核心自己送出，因為交給 app 會變成大寫。華碩規格更正為「只鎖定大寫、照樣組注音」後，維護者確認 Mac 仍維持這個慣例（[ISSUE-0008](../issues/0008-macos-keys-shortcuts-mode.md)）。
- 模式由同一個程序內的所有引擎共用：`te-capi` 以一個全域值保存，每次處理按鍵前套用、處理後寫回；`te_engine_set_mode` 供選單等介面切換。三個平台的前端都是一個程序服務所有視窗，因此等於全域。核心 `Engine` 本身不含全域狀態（`set_mode` 由外部設定），測試不受影響。
- 數字鍵盤的按鍵帶 `TE_MOD_KEYPAD`，一律當英文字元處理（有組字時加入組字區，否則交給應用程式），不會被當成注音鍵。
- 組字中按 Ctrl／Alt／Super（⌘）組合：組字保留不送出，按鍵交給應用程式。Windows 例外（2026-12-08 補充，[ISSUE-0012](../issues/0012-ctrl-a-backspace-in-composition.md)）：記事本等 app 在組字中收到快捷鍵時會自己結束組字並吃掉那次按鍵（Ctrl+A 要按兩次才全選），所以 Windows 前端以 `Engine::set_commit_on_shortcut` 先照原樣送出組字再交給 app；單按修飾鍵不算。macOS 也是（2026-12-10 補充，[ISSUE-0008](../issues/0008-macos-keys-shortcuts-mode.md)）：維護者回報有組字（虛線）時按 ⌘A 不會全選，macOS 前端以 C ABI 的 `te_engine_set_commit_on_shortcut` 開啟同一個設定。只在 ⌘A 那一鍵送出還不夠：維護者實機回報第一次 ⌘A 只讓虛線消失、第二次才全選，看來有組字時 app 把 ⌘ 快捷鍵交給輸入法，輸入法送出組字後就不再執行它。所以 macOS 另外開啟 `Engine::set_commit_on_super_press`（C ABI `te_engine_set_commit_on_super_press`）：組字中一按下 ⌘ 就照原樣送出，快捷鍵送到時已沒有組字；⌃／⌥ 仍在組合鍵送出，單按不送出。Linux 也是（2026-12-22 維護者決定，[ISSUE-0015](../issues/0015-linux-frontends-hands-on.md)；在那之前維持保留）：組字中按 Ctrl+A 時 GTK 自己結束組字、什麼都沒選到，所以 IBus 與 Fcitx5 前端開啟 `te_engine_set_commit_on_shortcut`；單按修飾鍵不算，按下 Super 也不先送出。
- 組字區的顯示：未完成的讀音在組字區顯示原始按鍵（`5k`），因為它可能是英文；讀音另由 `te_engine_reading` 提供（`ㄓㄜ`），前端顯示在浮動提示框（IBus auxiliary text、Fcitx5 `setAuxUp`、macOS 需自繪）。聲調鍵完成讀音後才轉成中文（骨架階段先顯示注音）。在未完成讀音時打英文，讀音以原始按鍵併入英文片段。
- 下一字建議（灰框）屬於自動完成（需求 F-06），M3 實作。
- 失焦、切換輸入法、滑鼠點擊（2026-12-04 補充）：組字區看到的內容送出一次，不遺失、不重複，避開華碩使用者回報的「點擊後未按 Enter 的文字消失」（[ISSUE-0005](../issues/0005-focus-out-commit-policy.md)）。`te_engine_flush` 送出的一定等於 `te_engine_preedit`，並取消待定的單按 Shift（例如按著 Shift 點滑鼠）。框架已經自己送出組字時，前端改用 `te_engine_reset` 丟棄。app 不經按鍵選了文字或把游標移出組字（例如滑鼠拖曳；2026-12-08 補充）也照這條處理：Windows 由前端監聽選取變更，其他平台由文字元件自己重設或送出。依[研究 08](../research/08-focus-out-commit.md)：IBus 三種情況都由框架送出，引擎一律丟棄；Fcitx5 失焦與點擊由框架或 client 送出，切換輸入法時由前端 `flush`；macOS 在 `commitComposition` 時 `flush`。

## 考慮過的選項

- 傳統「中文／英文」模式加上可選的自動判斷：與使用者要重現的體驗不同，且多一個使用者用不到的模式。
- 由前端偵測單按 Shift：三個平台要各寫一次、行為容易不一致；集中在核心可用 golden 測試覆蓋。

## 後果

- 骨架階段的 Smart 模式只會組注音；注音／英文自動判斷（分類器）是 M3 的主要工作。
- 「所見即所得」：Enter 送出的就是組字區看到的內容，未完成的讀音送出原始按鍵（`5k`）。
- 每個前端都要能區分左右 Shift。macOS 沒有官方的「單按 Shift」API，只能靠 `flagsChanged`，Fcitx5 預設把左 Shift 當暫時切換鍵（ISSUE-0004），都需要實機驗證。
- 模式是全域的：在一個視窗按 Shift，其他視窗也一起切換；模式指示也只需要一個（選單列、系統匣）。組字緩衝區仍是每個視窗各自一份。
- 設定機制需要提早建立（左右 Shift 是第一個使用者設定）。

## 與熱門輸入法的對照

[研究 07](../research/07-popular-ime-behaviors.md)（2026-12-03，原始碼已抽查）比對了 vChewing、McBopomofo、libchewing 系列、Rime、Fcitx5 與微軟注音。與主流不同之處，使用者同日逐項決定：

| 項目 | 主流做法 | te.ime | 決定 |
| --- | --- | --- | --- |
| 模式範圍 | 預設每個視窗或每個 app 各自（Fcitx5 `ShareInputState` 預設 No、vChewing 預設依 bundle ID），全域是選項 | 全域共用 | 維持全域；M4 加「每個 app 各自」設定 |
| CapsLock 下沒按 Shift 的字母 | vChewing、McBopomofo（macOS）送出**小寫** | Linux 大寫、macOS 小寫 | Mac 特製，已實作；華碩規格更正後，維護者確認 Mac 維持一律英文、小寫 |
| CapsLock 下的注音 | McBopomofo（Fcitx5）預設停用中文，選項 `capsLockAllowChineseInput` 可開；vChewing、McBopomofo（macOS）直接送英文 | 照樣組注音（華碩截圖） | 照華碩，已實作 |
| 單按 Shift 的按住門檻 | 200–500 ms | 250 ms，可設定 | 已實作（[ISSUE-0009](../issues/0009-lone-shift-hold-threshold.md)） |
| 單按 Shift 時同按 Ctrl／Alt／⌘ | 多數不排除或只排除一部分 | 全部排除 | 刻意（避免 macOS 截圖快捷鍵誤切） |
| 組字區顯示 | 顯示轉換後的文字，注音放在獨立區域 | 顯示原始按鍵，讀音放提示框 | 刻意，照華碩（截圖） |
| 組字中按數字鍵盤 | 插入組字（libchewing 系列）或清除組字後送出（McBopomofo、vChewing） | 插入組字 | 維持（與 libchewing 相同，Enter 送出看到的內容） |
| Ctrl＋符號 | 微軟注音與 McBopomofo 用來打全形標點 | 交給 app | 全形標點（F-10）做成設定、預設關閉，M4 實作；macOS 依 Apple 內建注音。智慧模式的 Shift＋符號與 `'` `[` `]` 打中文標點，見 [ADR-0020](0020-chinese-punctuation.md) |
