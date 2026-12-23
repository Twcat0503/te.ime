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

建置與安裝步驟見 [CONTRIBUTING.md](../../CONTRIBUTING.md#macos)（2026-12-10 在 Mac 上照做，建置、`swift test`、安裝通過，見 [ISSUE-0002](0002-macos-frontend-unverified.md)）；查看 log：

```sh
log stream --level debug --predicate 'subsystem == "io.github.twcat0503.inputmethod.TeIME"'
```

安裝後到「系統設定 → 鍵盤 → 輸入方式 → 編輯 → ＋」加入 te.ime（可能需要先登出再登入）。逐項操作以下清單，結果寫回本檔與需求規格：

- [ ] 鍵盤硬體：台灣販售的 Mac 鍵盤是哪種配置（ANSI／ISO／JIS）；ISO／JIS 硬體在 `overrideKeyboard` 指定 US 後，`` ` `` 與 `§` 的字元與 keyCode
- [x] 大千鍵位：37 個注音符號與 4 個聲調鍵逐一打出，確認與 golden 測試一致（2026-12-22 在 beta.11 的 `.pkg` 以模擬按鍵打 5 個句子，涵蓋全部的鍵；實體鍵盤未驗證）
- [ ] 單按 Shift：左、右各自切換；⌘⇧3／4／5 截圖、⌘⇧Z、⇧+滑鼠點擊延伸選取、⇧+觸控板捲動、按住 ⇧ 數秒再放開，是否誤切
- [x] 左右 Shift 同時按住再依序放開（2026-12-23 在 beta.12 以模擬按鍵確認：先放左、先放右都沒有切換；實體鍵盤未驗證）
- [ ] Caps Lock：「使用大寫鎖定鍵切換 ABC」關閉時，開啟 Caps Lock 後打字是否一律英文、小寫，⇧+字母為大寫；與 Apple 內建注音比對；開啟該設定時短按是否直接切到 ABC（te.ime 收不到）
- [x] 按住 ⇧ 超過 250 ms 再放開、⇧+滑鼠點擊：不應切換模式（2026-12-23 在 beta.12 以模擬按鍵確認：0.3、1、3 秒與點擊延伸選取都沒有切換；實體鍵盤未驗證）
- [ ] 組字區顯示原始按鍵（`5k`）、聲調後顯示注音；Enter 送出看到的內容
- [ ] 讀音提示框：打 `5k` 時組字區下方出現「ㄓㄜ」，打完聲調後消失；不搶焦點（打字照常進 app）；深色模式、增加對比時看得清楚；TextEdit、Safari、Chrome、終端機、Spotlight 裡的位置
- [ ] 組字游標：←→ 移動時組字區的游標跟著移動，含 emoji 等兩個 UTF-16 單位的字
- [ ] 就地加詞的標記段（[ADR-0033](../adr/0033-context-override-and-decay-learning.md) 決策 3）：`su3cl3` 後按 ⇧←，「好」換成粗底線、「你」變淡；再按一次 ⇧← 擴大到「你好」，⇧→ 縮回「好」；Esc 只清除標記，組字還在。TextEdit、Safari、Chrome 各看一次。標記時按 Enter 會把詞寫進 `user-phrases.txt`，只看顯示時不要按
- [ ] 候選窗：↓ 打開，1–9 選字、Space 翻頁（右側的捲動指示跟著移動）、↑↓←→ 移動、Enter 選、Esc 關閉；滑鼠點一列會選字、拖到別列放開不選，點完 app 沒有失焦；靠近螢幕下緣時改到文字上方
- [x] 英文後接注音（[ADR-0021](../adr/0021-zhuyin-after-english.md)）：打以 ⇧+`s` 開頭的 `Session1u/4`，組字是「Session並」；打 `session1u/4` 是「session並」，Backspace 刪掉「並」、剩下 `session`，再打 `1u/4` 又是「session並」（2026-12-10 維護者在開發版上回報刪回 `session` 重打仍是英文，原因是 Backspace 還原後這一段不再切；改版後維護者確認）
- [x] 英文段的讀音提示：打 `session1u` 時提示框顯示「ㄅㄧ」，再打 `/` 顯示「ㄅㄧㄥ」，打 `4` 後提示框消失；一般英文字（`hello`）打到一半偶爾閃出提示是預期的，約每 16 個字 1 個（2026-12-10 維護者確認打到 `/` 時顯示「ㄅㄧㄥ」；「ㄅㄧ」與打 `4` 後消失沒有另外回報）（2026-12-23 在 beta.12 以模擬按鍵確認「ㄅㄧ」「ㄅㄧㄥ」與打 `4` 後消失）
- [x] 大寫開頭的字與 Enter：`Hi`（⇧+`h` 開頭）加 Enter 只送出 `Hi`、不換行（再按一次 Enter 才換行），加 Space 送出 `Hi` 與空白；`gpt4` 切成 `gp` 加「赤」時，Backspace 刪掉「赤」，單按 Shift 切到英文模式再打 `t4` 得到 `gpt4`（2026-12-10 維護者確認 `Hi` 加 Enter 只送出 `Hi`、不換行；再按 Enter、加 Space 與 `gpt4` 沒有另外回報）（2026-12-23 在 beta.12 以模擬按鍵確認全部的情況）
- [ ] 含數字的縮寫（[ADR-0047](../adr/0047-developer-abbreviations-with-digits.md)；beta.9 沒有）：沒裝資料包時 `gpt4` 是「gp赤」；在設定視窗「外掛」分頁用「從資料夾安裝…」裝原始碼的 `plugins/dev-terms`，切換 app 後 `gpt4`、`gpt4o` 保持英文、加 Space 送出英文與空白，`su3gpt4cl3` 是「你gpt4好」，`su3cl3` 仍是「你好」；停用資料包後 `gpt4` 回到「gp赤」
- [x] 裸聲母加 Space（[ADR-0019](../adr/0019-split-english-before-zhuyin.md) 決策 8，2026-12-15）：`a` 加 Space 送出 `a` 與空白、`this is a book` 照樣打出來；`t` 加 Space 仍是「吃」（2026-12-23 在 beta.12 以模擬按鍵確認）
- [x] ⇧+字母與 ⇧+符號：⇧+`s` 開頭打 `ession` 是 `Session`（大寫），⇧+`,` 是「，」、⇧+`1` 是「！」（2026-12-10 `KeyMapper` 修正後維護者確認）
- [ ] 單按 Shift：游標下方出現強調色的「中」或「英」徽章，約 1.2 秒後淡出；讀音提示框或候選窗在下方時改到游標上方
- [ ] 原生樣式：候選窗、讀音提示框和 Apple 內建注音並排比較（毛玻璃、圓角、陰影、字級、膠囊與分隔線、捲動指示）；淡入淡出；開啟「減少動態效果」時直接出現與消失（2026-12-10 維護者確認候選窗與提示框正常；減少動態效果沒有回報）
- [ ] 切到別的 app 或輸入法時，提示框與候選窗會收起來
- [x] 組字中按 ⌘A 一次：按下 ⌘ 時組字就照原樣送出、虛線消失，按 A 後整份文件反白；接著 Backspace 刪掉（2026-12-10 的第二次修正，維護者確認）
- [x] 組字中單按 ⌘ 再放開：組字照原樣送出（一按下 ⌘ 就送出的代價）；單按 ⌃、⌥ 不送出（2026-12-23 在 beta.12 以模擬按鍵確認；實體鍵盤未驗證）
- [x] 組字中按 ⌘C／⌘V／⌘Z／⌘S、⌥+字母、⌃+字母（Mac 鍵盤風格的 ⌃ 編輯鍵除外，見下一項）：組字先照原樣送出，再由 app 處理快捷鍵（2026-12-23 在 beta.12 以模擬按鍵確認四個 ⌘ 鍵、⌥G、⌃K；實體鍵盤未驗證）
- [ ] Mac 鍵盤的風格（[ADR-0040](../adr/0040-mac-keyboard-preset.md)，macOS 的預設）：組字時 ⌃A／⌃E 到開頭／結尾、⌃B／⌃F 左右移、⌃H／⌃D 刪除游標前／後的字、⌃N 開候選窗，組字不送出；候選窗 ⌃N／⌃F 下一個、⌃P／⌃B 上一個、⌃A／⌃E 第一個／最後一個、⌃V 下一頁、⌃H／⌃D 關閉、⇧⌫ 忘詞；MacBook 的 Fn＋←→↑↓ 是 Home／End／PageUp／PageDown、Fn＋⌫ 是 ⌦（[研究 19](../research/19-mac-keyboard-keys.md)：鍵碼要實機確認）；設定視窗選回「PC 鍵盤」後，⌃A 等照舊先送出組字再交給 app（2026-12-16 Mac 上的 session 以模擬按鍵實測：⌃ 鍵、⇧⌫、Home／End／PageUp／PageDown／⌦ 的鍵、設定檔寫 `preset = pc` 後的 ⌃A 都通過；實際按 Fn 組合與設定視窗的選單未驗證，見 [ISSUE-0002](0002-macos-frontend-unverified.md)）
- [x] 選取文字後按 ⌘C（確認不會刪掉選取內容）（2026-12-23 在 beta.12 以模擬按鍵確認：選取範圍與文字都沒有改變）
- [ ] ⌃Space／⌃⌥Space／🌐 切換輸入來源時，組字是否送出、有沒有重複
- [ ] 數字鍵盤（需外接）：組字中、未組字時按 keypad 數字，應只輸出數字（2026-12-23 在 beta.12 以模擬按鍵確認數字鍵盤的鍵碼，組字中與未組字都只輸出數字；外接鍵盤未驗證）
- [ ] 在 A app 單按 Shift 切到英文，切到 B app 後應同樣是英文（模式全域共用）
- [ ] 密碼欄位（Secure Input）、Spotlight、開啟／儲存對話框、選單開啟時的行為
- [ ] 輸入方式的名稱與圖示：系統設定的清單、選單列、輸入方式選單、⌃Space 切換浮層都是「te.ime 注音」與「te」徽章，深色模式也看得清楚（2026-12-10 維護者確認選單列與系統設定；⌃Space 浮層與深色模式沒有回報）
- [ ] 選單列圖示與 Sonoma 起的游標旁指示器，是否反映 te.ime 的內部模式
- [ ] 同時加入 ABC 與 te.ime，或移除 ABC 時的體驗
- [ ] Apple 內建注音的全形標點與切換（[ADR-0041](../adr/0041-mac-punctuation-preset-and-letter-tone-protection.md)，`macOS` 預設 `punctuation_preset = mac`）：`\` 打 `、`、`'` 與 `"` 保留給英文／app、`⌥;` 打 `；`、`⌥-` 打 `—`、`⌥⇧,`／`⌥⇧.` 打 `《》`；在 JIS／ISO 實體鍵盤上確認 `[ ] \ ' ; - =` 與上述標點不因 `overrideKeyboard` 錯位；設定視窗切換 `zhuyin_layout`、`punctuation_preset` 與 `alt+shift+h` 快捷鍵；切回 `punctuation_preset = standard` 時恢復 `'`→`、`、`"`→`；`（2026-12-22 在 beta.11 的 `.pkg` 以模擬按鍵確認 `\`、`'`、`"`、四個 ⌥ 標點與 `alt+shift+h`；JIS／ISO 鍵盤、設定視窗的切換與切回 `standard` 未驗證）
- [ ] 41 鍵注音配置與 IBM 字母聲調鍵保護（[ADR-0037](../adr/0037-zhuyin-layouts-and-punctuation-maps.md)、[ADR-0041](../adr/0041-mac-punctuation-preset-and-letter-tone-protection.md)）：倚天 41 鍵（`ne3hz3`→「你好」、`'`→`ㄘ`）、IBM（`small`/`smart`/`optimism` 維持英文、`am` 接著打英文字母時維持英文而 `am`＋Space 是「一」加空白（ㄧˊ 在內建詞庫的第一個字）、`usm` 先顯 `ㄖㄨˊ` 再於 Space/Enter 成「如」）與 `custom:<名稱>`（`keymaps/` 資料夾按鈕與載入）（2026-12-22 在 beta.11 的 `.pkg` 以模擬按鍵確認倚天 41 與 IBM 的「你好」、IBM 的 `smart`；其他未驗證）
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
| 全形標點 | 不沿用 Windows 的 ⌃+符號，改依 Apple 內建注音的按鍵 | 待在維護者的 Mac 上記錄 Apple 的實際按鍵（M4 實作）。2026-12-16 [研究 19](../research/19-mac-keyboard-keys.md)：Apple 文件寫 ⌥⇧H 是「使用半形標點」，是切換還是只切到半形要實機確認（ADR-0040 沒有加進 Mac 鍵盤風格） |
| 組字中的 ⌘／⌥／⌃ 組合 | 交給 app，組字保留。**2026-12-10 改為**先照原樣送出組字再交給 app（和 Windows 的 ISSUE-0012 相同）：維護者回報有組字（虛線）時按 ⌘A 不會全選。同日再改：⌘ 一按下就送出（只在 ⌘A 送出時，第一次 ⌘A 只讓虛線消失）；⌃／⌥ 在組合鍵送出，單按不送出。**2026-12-16**：macOS 預設的 Mac 鍵盤風格把 ⌃A、⌃E、⌃B、⌃F、⌃N、⌃D、⌃H（候選窗另有 ⌃P、⌃V）當成組字與候選窗的按鍵，不送出組字（[ADR-0040](../adr/0040-mac-keyboard-preset.md)，照小麥注音與威注音） | 核心的 `set_commit_on_shortcut`、`set_commit_on_super_press`（golden 測試）經 C ABI 的 `te_engine_set_commit_on_shortcut`、`te_engine_set_commit_on_super_press` 開啟（te-capi 測試）；⌘A 已實機確認（2026-12-10 維護者） |
| Caps Lock | 開啟時一律英文，單按 Shift 照樣切換。Mac 特製：沒按 Shift 的字母為小寫（vChewing、McBopomofo 的慣例），由核心自己送出，因為 app 會把它轉成大寫。華碩規格更正為「只鎖定大寫、照樣組注音」後，維護者確認 Mac 仍維持此慣例 | 核心已實作（`TE_CAPS_LOCK_LOWERCASE`，golden 測試涵蓋）；`CoreEngine` 已設定，未在 Mac 驗證。建議關閉系統的「大寫鎖定鍵切換 ABC」，否則短按會切走 te.ime（待實機確認） |
| 數字鍵盤 | 只輸出數字 | 核心與三個前端已實作（macOS 以 `kVK_ANSI_Keypad*` 判斷，未驗證）；需外接數字鍵盤測 |
| 模式範圍 | 全域共用 | `te-capi` 已實作；IMK 每個 app 一個 controller，但都在同一個程序內，應為全域（待實機確認） |

### 待決定

| 項目 | Windows／華碩 | Mac 上的問題 | 提案 |
| --- | --- | --- | --- |
| 讀音提示框 | 組字區下方藍框顯示讀音（`ㄓㄜ`） | IMK 沒有現成的提示框 API；IBus／Fcitx5 已用 auxiliary text 顯示 | 自繪不搶焦點的浮動視窗，位置取自 `IMKTextInput` 的游標座標，與候選窗（M2）共用。**2026-12-10 照提案實作**（`HintPanel`），同日改成 macOS 注音輸入法候選窗的樣式，維護者實機確認 |
| 符號選單換分類、候選翻頁 | Tab／PageUp／PageDown | 筆電沒有 PageUp／PageDown（Fn+↑↓） | 同時接受 Fn+↑↓（系統送出的仍是 PageUp／PageDown）與替代鍵，M2 設計候選窗時定案。**2026-12-16**：候選窗的 Space／⇧Space 本來就能翻頁；Mac 鍵盤風格另加 ⌃V 下一頁（[ADR-0040](../adr/0040-mac-keyboard-preset.md)）。Fn+↑↓ 送給輸入法的是不是 PageUp／PageDown 的鍵碼，Apple 文件沒寫，要實機確認 |
| 模式指示 | 工作列圖示隨模式切換 | 單一 input mode 的選單列圖示能否動態更換未知 | 方案 A：智慧／英文做成兩個 input mode；方案 B：切換時在游標旁短暫提示。實機確認後開 ADR。**2026-12-10**：方案 B 先實作成基本的指示（和 Windows 的切換通知相同，未驗證）；選單列圖示（方案 A）仍待實機確認 |
| ABC 與純英文模式 | — | 使用者可能同時有系統 ABC 與 te.ime 純英文模式，兩個英文入口 | 說明文件建議以 te.ime 內部切換為主 |
| ⇧+滑鼠點擊 | 待確認 | IMK 能否收到滑鼠事件未知；不處理會誤切 | 核心已加按住時間門檻 250 ms（[ISSUE-0009](0009-lone-shift-hold-threshold.md)），快速的 ⇧+點擊仍可能誤切；實機確認後決定是否另外監聽滑鼠事件 |
| 左右 Shift 同按 | — | 目前以 `.shift` 旗標判斷放開，同時按住時放開其中一個不會被視為放開 | 改用裝置相依旗標（`NX_DEVICELSHIFTKEYMASK`／`NX_DEVICERSHIFTKEYMASK`），實機驗證 |

## 處理紀錄

- 2026-12-03：使用者提出 Mac 模式、鍵位與快捷鍵需要另外確認。建立本 issue；Haiku 完成研究 06（多數項目需實機）；程式碼檢查後修正上表「已處理」四項。
- 2026-12-03：維護者提供測試機（Apple Silicon Mac、台灣注音鍵盤），並決定全形標點依 Apple、快捷鍵交給 app、Caps Lock 一律英文。
- 2026-12-03：維護者更正華碩的 Caps Lock 行為（只鎖定大寫、照樣組注音，ISSUE-0003）。核心預設改照華碩；維護者確認 macOS 維持一律英文、小寫（Mac 慣例），程式不變。
- 2026-12-10：macOS 前端補上讀音提示框、候選窗（可滑鼠點選）、組字游標與模式切換通知，檢查清單加上對應項目。提示框與候選窗共用自繪的 `NSPanel`，不用 `IMKCandidates`：它自己處理選字鍵與翻頁，和「輸入行為只寫在核心」衝突；小麥注音也是自繪（研究 03 的補註）。面板位置、UTF-16 游標換算、候選列版面放在不依賴 AppKit 的 `HintLayout`，測試在 Linux 的 Swift 容器跑過；AppKit 與 IMK 的部分同日在 CI（run 48437405408）的 macOS job 編譯通過，實機未驗證。
- 2026-12-10：第一次在維護者的 Mac 上安裝（ISSUE-0002）。加入輸入方式不用登出，但清單與選單列顯示 input mode ID `io.github.twcat0503.inputmethod.TeIME.Zhuyin`、圖示是系統的預設圖示（維護者截圖）。名稱：bundle 沒有在地化字串時系統顯示 ID，加上 `en.lproj`、`zh-Hant.lproj` 的 `InfoPlist.strings`（「te.ime 注音」，和 IBus、Fcitx5 相同），重新安裝後 TIS 的名稱即為「te.ime 注音」。圖示：照 Apple 內建注音（`TISIconLabels` 的「注音」、`TISIconIsTemplate`、16 pt 的備用圖）與 vChewing 的做法，加上標籤「te」與建置時畫的 template 圖 `MenuIcon.pdf`（Windows 圖示的「te」）。
- 2026-12-10：維護者回報組字中按 ⌘A 不會反白全選（有虛線時），和 Windows 的 ISSUE-0012 相同；其他快捷鍵的回報是誤報。C ABI 加上 `te_engine_set_commit_on_shortcut`，macOS 前端開啟，IBus、Fcitx5 不變（ADR-0003 補充）。
- 2026-12-10：維護者實機回報第一次 ⌘A 只讓虛線消失、沒有反白，第二次才反白並可刪除：看來有組字時 app 把 ⌘ 快捷鍵交給輸入法，輸入法送出組字後就不再執行它。核心加上 `set_commit_on_super_press`（先加 golden 測試），C ABI 加上 `te_engine_set_commit_on_super_press`，macOS 前端開啟：組字中一按下 ⌘ 就送出，⌘A 送到時已沒有組字（ADR-0003 補充）。
- 2026-12-10：提示框、候選窗、切換通知照維護者提供的 Apple 內建注音截圖改成原生樣式與動畫（只改 Mac 版）：系統毛玻璃材質的圓角面板、直式候選清單（小字數字、強調色膠囊、分隔線、捲動指示取代頁碼），切換通知改成游標下方的強調色膠囊徽章（和系統游標旁的輸入來源指示器同形），淡入淡出並尊重「減少動態效果」。幾何在 `HintLayout`（Mac 上 `swift test` 28 個通過），實機未驗證。
- 2026-12-10：維護者在 Mac 上確認：組字中 ⌘A 一次就全選、原生樣式的候選窗與讀音提示框、選單列與系統設定的「te.ime 注音」與「te」徽章都正常（回報「都可使用並正常」）。檢查清單的其他項目還沒跑。
- 2026-12-10：維護者在 Mac 的開發版上回報英文字後面打不出中文（`session` 後接 `1u/4`）。查證：核心與 C ABI 對 `session1u/4` 的切分是對的，維護者重打一次也成功了；失敗出在 Backspace：[ADR-0019](../adr/0019-split-english-before-zhuyin.md) 決策 4 在切開後按 Backspace 會還原成英文按鍵並鎖住這一段，所以刪回 `session` 再打 `1u/4` 仍是英文，當時的 macOS 輸入法 log 有一長串沒有讀音的按鍵，和 Backspace 後重打相符。另外維護者回報英文字後面的注音沒有讀音提示，大寫開頭的字（`Session1u/4`）也接不了注音。維護者決定改核心（[ADR-0021](../adr/0021-zhuyin-after-english.md)）：切分後的 Backspace 刪掉中文字、英文段結尾像音節時顯示讀音、Shift+字母一律先進組字區。macOS 前端的程式沒有改，但核心靜態連結在 `libte_ime.a` 裡，要重新建置（`build.sh`）才有新行為。檢查清單加上三項（未勾）；macOS 實機**未驗證**，維護者之後在 Mac 上測。
- 2026-12-10：重新建置含 ADR-0021 的版本後，維護者回報 ⇧+字母打不出大寫（只有 Mac）。原因在 macOS 前端：`KeyMapper` 用 `charactersIgnoringModifiers` 取字元，在輸入法收到的事件裡它連 Shift 也忽略（⇧+`s` 是 `s`），核心照收到的字元放進組字區；C ABI 約定的是按鍵打出的字元（Windows 前端送 `J`）。在一般程序裡用 `CGEvent` 造的事件，`charactersIgnoringModifiers` 有套用 Shift，所以這是輸入法環境才有的差異。以前沒有組字時 ⇧+字母交給 app，看不出來；ADR-0021 讓它一律進組字區才浮現。修正前沒有測 ⇧+符號，但同一個欄位應該也讓它送出 `,`、`1`，打不出中文標點（ADR-0020）。改成沒按 ⌃⌥⌘ 時用 `characters`（已套用 Shift），快捷鍵照舊用 `charactersIgnoringModifiers`。重新安裝後維護者確認：⇧+`s` 開頭的 `Session` 接 `1u/4` 是「Session並」、`Hi` 加 Enter 只送出 `Hi`、⇧+`,` 是「，」、⇧+`1` 是「！」、`session1u/4` 與 Backspace 後重打、`session1u/` 的讀音提示「ㄅㄧㄥ」、`hello` 加 Space 都正常，檢查清單勾選兩項。
- 2026-12-14：維護者在 Mac 上用安裝的 `30e4f40`（含標記段的顯示）實測後回報「以上測試都過」，包含 ⇧← 的標記段（**已驗證**，維護者回報，經 Mac 上的 session 轉述；沒有逐項說明在哪些 app 看過）。檢查清單的標記段一項要求 TextEdit、Safari、Chrome 各看一次，所以先不勾。
- 2026-12-15（裸聲母加 Space）：核心改成讀音只有一個裸聲母就按 Space 時是英文（ADR-0019 決策 8，維護者決定），「中英混打」加上 `a` 加 Space；這一版還沒安裝，實機未驗證。
- 2026-12-16：維護者要求 Mac 鍵盤的按鍵對照，macOS 預設、可以選。[研究 19](../research/19-mac-keyboard-keys.md) 查證 Apple 支援文件、小麥注音與威注音的按鍵；[ADR-0040](../adr/0040-mac-keyboard-preset.md) 把 `default` 改名 `pc`，加上 `mac`（`pc` 的鍵再加 macOS 文字欄位的 Control 編輯鍵與 ⇧⌫），macOS 預設 `mac`。檢查清單加上一項；組字中的 ⌃ 編輯鍵不再先送出組字（上面「組字中的 ⌘／⌥／⌃ 組合」）。實機未驗證。
- 2026-12-16（實測）：Mac 上的 session 安裝這一版，在「文字編輯」以模擬按鍵照 ISSUE-0002 的「Mac 鍵盤的風格」實測：組字與候選窗的 ⌃ 鍵、⇧⌫ 忘詞、沒有組字時 ⌃A／⌃E 交給 app、⌃K 先送出組字、`preset = pc` 後 ⌃A 先送出組字都**已驗證**。實際按 MacBook 的 Fn 組合送到輸入法的鍵碼、設定視窗的「按鍵的風格」選單**未驗證**。
- 2026-12-23（v0.1.0-beta.12，Mac 端回報，模擬按鍵）：單按 Shift、快速鍵、候選窗、切換視窗與輸入方式、對話框與密碼欄、IBM 與倚天 41 鍵盤在測試視窗都符合預期，Chrome、Edge 與終端機也正常；結果在 [ISSUE-0002](0002-macos-frontend-unverified.md) 的同一天。Mac 端逐項對照後，每個條件都測到的 8 項打勾。只測到一部分、沒有打勾的：
  - 單按 Shift：左右切換、⌘⇧Z、點擊、久按正常；⌘⇧3／4／5 截圖與觸控板捲動未測。徽章的出現、消失與淡入淡出正常；約 1.2 秒與改到游標上方沒有量。
  - 組字區顯示原始按鍵：`5k`、`5k4` 成「這」正常；Enter 是用「你好」測的。
  - 讀音提示框：「文字編輯」、Chrome、Edge、終端機正常；Safari、Spotlight、深色模式、增加對比未測。
  - 就地加詞的標記段：測試視窗、「文字編輯」、Chrome 正常；Safari 未測。
  - 候選窗：↓、Esc、方向鍵加 Enter、點選、拖曳、焦點、靠近下緣正常；捲動指示沒有檢查。
  - 切到別的 app 或輸入法：切到同一個程式的另一個視窗與 ABC 正常；切到別的 app 未測。
  - 含數字的縮寫：結果都符合，但資料包是直接複製進資料夾，沒有用「從資料夾安裝…」。
  - 密碼欄位、Spotlight、對話框、選單：只測了密碼欄與對話框裡的文字欄。
  - 全形標點：設定檔寫 `standard` 時 `'` 是「、」、`"` 是「；」；JIS／ISO 鍵盤與設定視窗的切換未測。
  - 41 鍵與 IBM：倚天 41、`small`／`smart`／`optimism`、`usm`、自訂鍵盤正常；資料夾按鈕未測。`am`＋Space 得到「一」加空白，清單原本寫的「移」不正確，以核心實跑確認後更正。
