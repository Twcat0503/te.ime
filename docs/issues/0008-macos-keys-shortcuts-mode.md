# ISSUE-0008: macOS 鍵位、快捷鍵與模式行為待確認

- 狀態：處理中
- 範圍：macos
- 嚴重度：高
- 建立：2026-12-03
- 解決：—

## 現象

華碩智慧輸入法的規格是以 Windows 鍵盤設計的（[ADR-0003](../adr/0003-smart-and-english-modes.md)、[需求規格](../planning/requirements.md)）。Mac 的情況不同：修飾鍵是 ⌘／⌥／⌃／Fn（🌐），筆電沒有 PageUp／PageDown／Home／End，系統本身也有切換輸入來源的快捷鍵與 Caps Lock 設定。照搬 Windows 行為會誤觸或衝突。研究見 [06](../research/06-macos-keys-and-shortcuts.md)，舊研究見 [03](../research/03-macos-ime.md)。

## 重現／驗證方式

測試機：Apple Silicon Mac、台灣注音鍵盤（實體配置推測為 ANSI，待確認）。結果記錄時寫上 macOS 版本與鍵盤配置，不寫個人裝置資訊。

建置與安裝步驟見 [CONTRIBUTING.md](../../CONTRIBUTING.md#macos)（指令未在 Mac 上驗證過）；查看 log：

```sh
log stream --level debug --predicate 'subsystem == "io.github.twcat0503.inputmethod.TeIME"'
```

安裝後到「系統設定 → 鍵盤 → 輸入方式 → 編輯 → ＋」加入 te.ime（可能需要先登出再登入）。逐項操作以下清單，結果寫回本檔與需求規格：

- [ ] 鍵盤硬體：台灣販售的 Mac 鍵盤是哪種配置（ANSI／ISO／JIS）；ISO／JIS 硬體在 `overrideKeyboard` 指定 US 後，`` ` `` 與 `§` 的字元與 keyCode
- [ ] 大千鍵位：37 個注音符號與 4 個聲調鍵逐一打出，確認與 golden 測試一致
- [ ] 單按 Shift：左、右各自切換；⌘⇧3／4／5 截圖、⌘⇧Z、⇧+滑鼠點擊延伸選取、⇧+觸控板捲動、按住 ⇧ 數秒再放開，是否誤切
- [ ] 左右 Shift 同時按住再依序放開
- [ ] Caps Lock：「使用大寫鎖定鍵切換 ABC」關閉時，開啟 Caps Lock 後打字是否一律英文、小寫，⇧+字母為大寫；與 Apple 內建注音比對；開啟該設定時短按是否直接切到 ABC（te.ime 收不到）
- [ ] 按住 ⇧ 超過 250 ms 再放開、⇧+滑鼠點擊：不應切換模式
- [ ] 組字區顯示原始按鍵（`5k`）、聲調後顯示注音；Enter 送出看到的內容
- [ ] 讀音提示框：打 `5k` 時組字區下方出現「ㄓㄜ」，打完聲調後消失；不搶焦點（打字照常進 app）；深色模式、增加對比時看得清楚；TextEdit、Safari、Chrome、終端機、Spotlight 裡的位置
- [ ] 組字游標：←→ 移動時組字區的游標跟著移動，含 emoji 等兩個 UTF-16 單位的字
- [ ] 候選窗：↓ 打開，1–9 選字、Space 翻頁（頁碼）、↑↓←→ 移動、Enter 選、Esc 關閉；滑鼠點一列會選字、拖到別列放開不選，點完 app 沒有失焦；靠近螢幕下緣時改到文字上方
- [ ] 單按 Shift：游標上方出現「中」或「英」約 1.2 秒後消失
- [ ] 切到別的 app 或輸入法時，提示框與候選窗會收起來
- [ ] 組字中按 ⌘C／⌘V／⌘Z／⌘S、⌥+字母、⌃+字母：組字區與 app 的反應
- [ ] 選取文字後按 ⌘C（確認不會刪掉選取內容）
- [ ] ⌃Space／⌃⌥Space／🌐 切換輸入來源時，組字是否送出、有沒有重複
- [ ] 數字鍵盤（需外接）：組字中、未組字時按 keypad 數字，應只輸出數字
- [ ] 在 A app 單按 Shift 切到英文，切到 B app 後應同樣是英文（模式全域共用）
- [ ] 密碼欄位（Secure Input）、Spotlight、開啟／儲存對話框、選單開啟時的行為
- [ ] 選單列圖示與 Sonoma 起的游標旁指示器，是否反映 te.ime 的內部模式
- [ ] 同時加入 ABC 與 te.ime，或移除 ABC 時的體驗
- [ ] Apple 內建注音的全形標點怎麼打（Shift+符號？⌥⇧H 切換半形？⌥⇧B 標點視窗？），記錄下來作為 te.ime 的 Mac 規格
- [ ] 參考比較：Apple 內建注音、McBopomofo、vChewing 對上述項目的行為

## 分析

### 已處理（2026-12-03 程式碼檢查）

| 問題 | 處理 | 驗證 |
| --- | --- | --- |
| ⌘⇧4 等快捷鍵的中間鍵被系統攔截時，輸入法只看到 Shift 按下又放開，會誤切模式 | 核心：Shift 按下或放開時若同時按著 Ctrl／Alt／Super（⌘），不切換 | 已驗證（Linux 單元測試） |
| ⌘／⌥／⌃／Caps Lock／Fn 的 `flagsChanged` 沒傳給核心，「先按 ⇧ 再按 ⌘」會誤切 | 新增 `TE_KEY_MODIFIER`：取消待定的 Shift，且永不攔截。macOS、IBus、Fcitx5 都改成送出修飾鍵事件 | 核心與 Linux 前端已驗證；macOS 未驗證 |
| Linux 前端在組字中會吃掉單獨的 Ctrl／Alt／Super 按下事件 | 同上，修飾鍵一律交還應用程式 | 已驗證（Linux 建置） |
| macOS 每個按鍵都呼叫 `setMarkedText`，未組字時設定空字串可能把 app 的選取內容取代掉（例如選取後按 ⌘C） | 只在組字中或需要清除組字區時才更新 | 未驗證（無 Mac） |

### 已決定（使用者，2026-12-03）

| 項目 | 決定 | 實作狀態 |
| --- | --- | --- |
| 全形標點 | 不沿用 Windows 的 ⌃+符號，改依 Apple 內建注音的按鍵 | 待在維護者的 Mac 上記錄 Apple 的實際按鍵（M4 實作） |
| 組字中的 ⌘／⌥／⌃ 組合 | 交給 app，組字保留 | 核心已是此行為（golden 測試） |
| Caps Lock | 開啟時一律英文，單按 Shift 照樣切換。Mac 特製：沒按 Shift 的字母為小寫（vChewing、McBopomofo 的慣例），由核心自己送出，因為 app 會把它轉成大寫。華碩規格更正為「只鎖定大寫、照樣組注音」後，維護者確認 Mac 仍維持此慣例 | 核心已實作（`TE_CAPS_LOCK_LOWERCASE`，golden 測試涵蓋）；`CoreEngine` 已設定，未在 Mac 驗證。建議關閉系統的「大寫鎖定鍵切換 ABC」，否則短按會切走 te.ime（待實機確認） |
| 數字鍵盤 | 只輸出數字 | 核心與三個前端已實作（macOS 以 `kVK_ANSI_Keypad*` 判斷，未驗證）；需外接數字鍵盤測 |
| 模式範圍 | 全域共用 | `te-capi` 已實作；IMK 每個 app 一個 controller，但都在同一個程序內，應為全域（待實機確認） |

### 待決定

| 項目 | Windows／華碩 | Mac 上的問題 | 提案 |
| --- | --- | --- | --- |
| 讀音提示框 | 組字區下方藍框顯示讀音（`ㄓㄜ`） | IMK 沒有現成的提示框 API；IBus／Fcitx5 已用 auxiliary text 顯示 | 自繪不搶焦點的浮動視窗，位置取自 `IMKTextInput` 的游標座標，與候選窗（M2）共用。**2026-12-10 照提案實作**（`HintPanel`，未驗證） |
| 符號選單換分類、候選翻頁 | Tab／PageUp／PageDown | 筆電沒有 PageUp／PageDown（Fn+↑↓） | 同時接受 Fn+↑↓（系統送出的仍是 PageUp／PageDown）與替代鍵，M2 設計候選窗時定案 |
| 模式指示 | 工作列圖示隨模式切換 | 單一 input mode 的選單列圖示能否動態更換未知 | 方案 A：智慧／英文做成兩個 input mode；方案 B：切換時在游標旁短暫提示。實機確認後開 ADR。**2026-12-10**：方案 B 先實作成基本的指示（和 Windows 的切換通知相同，未驗證）；選單列圖示（方案 A）仍待實機確認 |
| ABC 與純英文模式 | — | 使用者可能同時有系統 ABC 與 te.ime 純英文模式，兩個英文入口 | 說明文件建議以 te.ime 內部切換為主 |
| ⇧+滑鼠點擊 | 待確認 | IMK 能否收到滑鼠事件未知；不處理會誤切 | 核心已加按住時間門檻 250 ms（[ISSUE-0009](0009-lone-shift-hold-threshold.md)），快速的 ⇧+點擊仍可能誤切；實機確認後決定是否另外監聽滑鼠事件 |
| 左右 Shift 同按 | — | 目前以 `.shift` 旗標判斷放開，同時按住時放開其中一個不會被視為放開 | 改用裝置相依旗標（`NX_DEVICELSHIFTKEYMASK`／`NX_DEVICERSHIFTKEYMASK`），實機驗證 |

## 處理紀錄

- 2026-12-03：使用者提出 Mac 模式、鍵位與快捷鍵需要另外確認。建立本 issue；Haiku 完成研究 06（多數項目需實機）；程式碼檢查後修正上表「已處理」四項。
- 2026-12-03：維護者提供測試機（Apple Silicon Mac、台灣注音鍵盤），並決定全形標點依 Apple、快捷鍵交給 app、Caps Lock 一律英文。
- 2026-12-03：維護者更正華碩的 Caps Lock 行為（只鎖定大寫、照樣組注音，ISSUE-0003）。核心預設改照華碩；維護者確認 macOS 維持一律英文、小寫（Mac 慣例），程式不變。
- 2026-12-10：macOS 前端補上讀音提示框、候選窗（可滑鼠點選）、組字游標與模式切換通知，檢查清單加上對應項目。提示框與候選窗共用自繪的 `NSPanel`，不用 `IMKCandidates`：它自己處理選字鍵與翻頁，和「輸入行為只寫在核心」衝突；小麥注音也是自繪（研究 03 的補註）。面板位置、UTF-16 游標換算、候選列版面放在不依賴 AppKit 的 `HintLayout`，測試在 Linux 的 Swift 容器跑過；AppKit 與 IMK 的部分同日在 CI（run 48437405408）的 macOS job 編譯通過，實機未驗證。
