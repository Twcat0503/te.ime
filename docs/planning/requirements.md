# 需求規格

目標：在 Windows、macOS 與 Linux 提供行為一致的中英智慧輸入法：智慧模式不用切換就能中英混打（F-03）；使用者的詞與詞典可以跨裝置同步（F-18）；按鍵、注音鍵盤配置與標點可以自訂（F-05、F-13、F-15）。預設行為以維護者的決定與 ADR 為準，決定前參考使用者熟悉的注音輸入法（微軟注音、小麥注音、新酷音；研究 01、07）。

Windows 版的定位：三個平台行為一致、開源、輸入法本體不連網，並避開下方「要避免的已知問題」（[ADR-0008](../adr/0008-windows-tsf-frontend.md)，維護者 2026-12-05 決定）。

- 依據：[研究 01](../research/01-asus-ime-ux.md)（智慧輸入法的使用者體驗）、[研究 07](../research/07-popular-ime-behaviors.md)（熱門輸入法行為對照）、維護者實機經驗（2026-12-03）、[ADR-0003](../adr/0003-smart-and-english-modes.md)
- 可信度：**確認**＝維護者實機確認或官方多來源一致；**來源**＝單一媒體／官方宣傳；**待確認**＝需要實機觀察或維護者決定
- 實作狀態：骨架＝已有最小實作；—＝尚未實作；「虛擬螢幕」是容器裡的 X11，真的 GNOME、KDE 桌面與 Wayland 都還沒驗證（[ISSUE-0015](../issues/0015-linux-frontends-hands-on.md)）

## 輸入模式（確認）

| 項目 | 規格 | 實作狀態 |
| --- | --- | --- |
| 模式 | 智慧注音／英文（預設）、純英文。**沒有純注音模式**（智慧模式的自動轉英可以用 `smart_english = off` 關閉，[ADR-0038](../adr/0038-english-word-selection.md) 決策 8，2026-12-17 已實作） | 核心實作（含智慧注音／英文判斷、英文接注音切分、中文標點、內建詞庫與詞對程式；Windows 記事本與 macOS 部分驗證，IBus／Fcitx5 只在容器的虛擬螢幕驗證過（2026-12-22）） |
| 切換 | 單按 Shift；Shift 當修飾鍵用時不切換；按住超過 250 ms 不算單按（可設定，0 為不限） | 骨架（核心判定，golden 測試涵蓋） |
| 切換時的組字 | 保留在組字區，不送出、不丟棄；後續按鍵用新模式處理 | 骨架 |
| 左右 Shift | 使用者設定：兩側／只左／只右／關閉（設定檔的 `shift_toggle`，[設定說明](../settings.md)） | 三平台設定介面均已實作（Windows `te-settings.exe`、macOS SwiftUI [ADR-0029](../adr/0029-macos-settings-window.md)、Linux GTK 4 [ADR-0030](../adr/0030-linux-settings-window.md)）；Windows 記事本已驗證改為右 Shift（2026-12-10），macOS 實機確認設定視窗，Linux 桌面實機未驗證 |
| 智慧模式 Shift+字母 | 輸出大寫英文，一律加入組字區的英文段：沒有組字時也是，由它開始一段組字，Enter 只送出組字、不交給 app；所以大寫開頭的字後面可以直接接注音（`Session1u/4` 打出「Session並」）。維護者 2026-12-10 決定，[ADR-0021](../adr/0021-zhuyin-after-english.md)；原為沒有組字時直接交給 app | 骨架；ADR-0021 的改動已在 macOS 與 Windows 記事本實機驗證（2026-12-10），IBus／Fcitx5 只在容器的虛擬螢幕打過 Shift+字母（2026-12-22） |
| CapsLock | 只鎖定大寫，模式不變：智慧模式照樣組注音，未完成讀音的原始按鍵顯示為大寫（`5K`＋讀音「ㄓㄜ」，維護者截圖），英文為大寫，Shift+字母為英文小寫；單按 Shift 照樣切換。macOS 依 Mac 慣例改為一律英文、小寫（見下方平台差異） | 骨架（golden 測試涵蓋兩種） |
| 模式範圍 | 預設全域共用：一個視窗切換，所有視窗一起變；組字區各視窗獨立。設定 `mode_scope = app` 時每個 app 各自（主流輸入法的預設）：Windows 以行程、macOS 以 bundle ID、Fcitx5 以程式名稱區分，IBus 是每個輸入框（[ADR-0023](../adr/0023-user-settings.md)） | 骨架（C ABI 測試涵蓋）；「每個 app 各自」已實作（2026-12-10），實機未驗證 |
| 數字鍵盤 | 只輸出數字，不當注音鍵（維護者決定）；組字中按下時加入組字區（與 libchewing 相同） | 骨架（golden 測試涵蓋；前端以 keypad 旗標標記） |
| 組字中的快捷鍵 | Ctrl／Alt／⌘ 組合交給 app，組字保留 | 骨架（golden 測試涵蓋） |
| 組字區顯示 | 未完成的讀音顯示原始按鍵（`5k`），讀音（`ㄓㄜ`）顯示在浮動提示框；聲調鍵完成後轉成中文；Enter 送出看到的內容 | 四平台均已實作並掛上內建詞庫（[ADR-0013](../adr/0013-builtin-dictionary.md)）；Windows 記事本（2026-12-07）與 macOS（2026-12-10）已實機驗證，IBus／Fcitx5 實機未驗證 |
| 下一字建議 | 轉成中文後以灰框建議下一字（例：「這」→「是」） | —（M3，F-06） |
| 模式指示 | 各平台顯示目前模式：Windows 工作列的輸入指示器（`GUID_LBI_INPUTMODE`）、macOS 選單列、IBus 引擎屬性、Fcitx5 subMode | Windows 工作列中／英圖示、左鍵切換與切換通知已在記事本驗證（2026-12-07），右鍵選單內容已確認（2026-12-10）；IBus（`InputMode` 屬性）、Fcitx5（subMode、狀態區按鈕）已實作未實機確認；macOS 切換徽章的出現與消失已實機確認（2026-12-23）、選單列即時模式圖示未做 |
| 不誤切 | Shift 按下或放開時同時按著 Ctrl／Alt／Super（⌘），或中間按過任何鍵（含單獨的修飾鍵），都不切換 | 骨架（核心單元測試涵蓋） |

## 平台差異：Windows（[ISSUE-0010](../issues/0010-windows-frontend-hands-on.md)）

Windows 的鍵位與快捷鍵預設照微軟注音等常見的注音輸入法，使用者可以改（[ADR-0035](../adr/0035-keymap-actions-and-presets.md)，2026-12-14 已實作）。實作方式的差異（[ADR-0008](../adr/0008-windows-tsf-frontend.md)、[研究 09](../research/09-windows-tsf.md)）：

| 項目 | 規格／目前做法 | 待確認 |
| --- | --- | --- |
| 鍵位 | virtual-key 以 US 配置解讀（profile 為中文（台灣）0x0404）；左右 Shift 以掃描碼區分 | 非 US 硬體配置 |
| 模式範圍 | `global`：TSF global compartment 讓所有 app 共用模式；`app`：DLL 在每個行程裡記自己的模式（ADR-0023） | 實機確認 |
| 失焦、切換輸入法 | 組字文字本來就在文件裡：結束組字、文字留下 | 各類 app 是否遺失或重複（[ISSUE-0005](../issues/0005-focus-out-commit-policy.md)） |
| 讀音提示框、模式圖示、組字底線 | 自繪浮動視窗（位置取自 `ITfContextView::GetTextExt`，owner 為該 view 的視窗）；`GUID_LBI_INPUTMODE` 按鈕，執行時繪製中／英圖示；點狀底線的顯示屬性 | 各類 app（含 Store app、Windows Terminal、瀏覽器）的位置與底線；右鍵選單點外面能否關閉 |
| 按鍵過濾 | 輸入法關閉時全部放行；唯讀、停用鍵盤、空 context 只追蹤 Shift（照 SampleIME、新酷音） | 密碼框、網頁非輸入區實測 |
| 觸控鍵盤、全螢幕遊戲（UI-less）、安全桌面、其他補強 | 尚未實作（含 Windows on Arm ARM64、`ITfTextLayoutSink`、`VK_PACKET`、UIA 無障礙） | Win11「設定 → 鍵盤選項」入口待查（[ISSUE-0010](../issues/0010-windows-frontend-hands-on.md)） |
| 32 位元 app | 同時安裝 x64 與 x86 DLL | 實機確認 |

## 平台差異：macOS（[ISSUE-0008](../issues/0008-macos-keys-shortcuts-mode.md)）

規格以 Windows 鍵盤設計，Mac 上的對應如下（研究 [06](../research/06-macos-keys-and-shortcuts.md)）。實機測試用 Apple Silicon Mac、台灣注音鍵盤。

| 項目 | 規格／目前做法 | 待確認 |
| --- | --- | --- |
| 鍵位 | 強制 US 配置（`com.apple.keylayout.US`），以字元判斷注音鍵 | ISO／JIS 硬體上 `` ` `` 與 `§` 的實際字元 |
| 修飾鍵 | ⌘ 對應 Super、⌥ 對應 Alt；⌘／⌥／⌃ 組合交給 app（維護者決定）。組字中一按下 ⌘ 就照原樣送出組字，⌥／⌃ 在組合鍵送出（2026-12-10，[ISSUE-0008](../issues/0008-macos-keys-shortcuts-mode.md)：有組字時 ⌘A 不會全選） | 實機確認 ⌘A 一次就全選 |
| 全形標點 | **依 Apple 內建注音的按鍵**，不沿用 Windows 的 Ctrl+符號（維護者決定）；在記錄之前，智慧模式的中文標點照 F-16（ADR-0020，四個前端共用） | Apple 內建注音的實際按鍵（在測試機上記錄），不同時加平台設定 |
| PageUp／PageDown、基礎編輯鍵 | 核心、C ABI 與四個前端已補齊 `Delete`／`Home`／`End`／`PageUp`／`PageDown`（[ADR-0032](../adr/0032-editing-keys-and-candidate-navigation.md) 已接受），macOS 鍵碼接上 `KeyMapper.swift`；macOS 已在 Mac 編譯並實測部分按鍵（2026-12-14），`Fn+↑↓` 尚待測試 | 筆電以 Fn+↑↓ 代替，候選翻頁與符號選單的替代鍵 |
| Caps Lock | 一律英文；沒按 Shift 的字母為**小寫**，⇧+字母為大寫（維護者決定 Mac 特製，依 vChewing、McBopomofo 的慣例） | 與 Windows、Linux 的預設不同（那裡照樣組注音），維護者確認 Mac 維持此慣例（2026-12-11「文字編輯」確認）；與 Apple 內建注音比對；系統的「大寫鎖定鍵切換 ABC」開啟時，短按會切到 ABC、te.ime 收不到；建議關閉 |
| 讀音提示框、候選窗 | 自繪不搶焦點的 `NSPanel`（`.nonactivatingPanel`、層級在選單之上），位置取自 `IMKTextInput` 的 `attributes(forCharacterIndex:lineHeightRectangle:)`；系統動態色（深色模式、增加對比）；候選窗可滑鼠點選。樣式照 macOS 注音輸入法的候選窗（2026-12-10）：系統毛玻璃材質（`NSVisualEffectView` 的 `.popover`）的圓角面板、直式清單、選中的候選以強調色膠囊標示、多頁時右側捲動指示，淡入淡出（「減少動態效果」時不播放）。IMK 沒有現成的提示框；`IMKCandidates` 自己處理按鍵與翻頁，和「行為只在核心」衝突，所以兩者共用自繪面板 | TextEdit 已實機確認（2026-12-10）；Safari、Chrome／Electron、終端機、Spotlight 的位置與多螢幕、全螢幕 app、Universal Binary、VoiceOver 無障礙待處理與實測 |
| 數字鍵盤 | 以 `kVK_ANSI_Keypad*` 鍵碼標記為 keypad，只輸出數字（不看 `.numericPad`，方向鍵也帶這個旗標） | 外接數字鍵盤實測 |
| 模式指示 | 切換時在游標下方短暫顯示強調色的「中／英」徽章 1.2 秒，提示框或候選窗在下方時改到上方（ISSUE-0008 的方案 B；外形照系統游標旁的輸入來源指示器） | 選單列圖示能否隨內部模式更換（方案 A） |
| 系統切換輸入來源 | ⌃Space／🌐 由系統處理，切走時送出組字 | 是否遺失或重複（[ISSUE-0005](../issues/0005-focus-out-commit-policy.md)） |

## 功能清單

| ID | 功能 | 行為 | 優先 | 可信度 | 狀態 |
| --- | --- | --- | --- | --- | --- |
| F-01 | 標準（大千）注音鍵盤 | US 鍵位對應 37 個注音符號與 4 個聲調鍵 | P0 | 確認 | 核心與四個前端已實作（golden 測試涵蓋）；Windows 與 macOS 實機已驗證，IBus／Fcitx5 只在容器的虛擬螢幕打過（2026-12-22） |
| F-02 | 注音組字 | 聲母／介音／韻母／聲調各佔一格，依序填入；Space 為一聲。智慧模式不做同格取代：讓按鍵不再是合法讀音開頭的那一鍵，使整段變成英文，Backspace 後重新判斷（維護者 2026-12-08 決定，[ADR-0017](../adr/0017-smart-english-detection.md)；原為「同格新鍵取代舊鍵」） | P0 | 確認 | 核心：依序填入、不做同格取代（golden 測試涵蓋）；Windows 記事本實機已驗證（2026-12-08），macOS 實機已驗證（2026-12-22），IBus／Fcitx5 只在容器的虛擬螢幕打過（2026-12-22）；Backspace 後重新判斷在 Windows 以外未驗證 |
| F-03 | 智慧注音／英文判斷 | 不切換模式即可中英混打，自動判斷每段按鍵是注音或英文；判斷前顯示原始按鍵與讀音提示。規則見 [ADR-0017](../adr/0017-smart-english-detection.md)：讀音前綴判斷、碰撞時取注音、只有英文的組字在 Space 時送出；中文後的 Space 是組字區裡的空白（[ADR-0018](../adr/0018-space-after-chinese.md)）；英文或數字後直接接注音時切開（[ADR-0019](../adr/0019-split-english-before-zhuyin.md)）；Shift 開頭的字也能接注音、切開後 Backspace 刪掉切下來的中文字、英文段結尾像音節時提示框顯示讀音（[ADR-0021](../adr/0021-zhuyin-after-english.md)，維護者 2026-12-10 決定） | P0 | 確認 | 核心：讀音前綴判斷（golden 測試與內建詞庫測試涵蓋）；Windows 記事本實機已驗證（2026-12-08，含 ADR-0018 的空白），macOS 實機已驗證（2026-12-20，含空白），IBus／Fcitx5 只在容器的虛擬螢幕打過（2026-12-22）；ADR-0019 的切分以英文詞表（SCOWLv2 size 50）完成核心與 golden 測試；ADR-0021（2026-12-10）改了 Shift+字母、切分後的 Backspace 與英文段的讀音提示；ADR-0019、ADR-0021 已在 macOS 與 Windows 記事本實機驗證（2026-12-10），IBus／Fcitx5 只在容器的虛擬螢幕驗證了切分（2026-12-22）；英文補全見 F-06 |
| F-04 | 整句選字 | 依詞庫與語言模型自動選出最可能的字詞，可逐字修正 | P0 | 待確認（微軟有） | 核心：unigram 轉換（ADR-0011）、組字游標與固定選字（[ADR-0014](../adr/0014-candidates-and-correction.md)，golden 測試涵蓋）、詞 bigram 程式與內建詞對（`data/bigram/`，[ADR-0031](../adr/0031-word-bigram.md)，評測 346／420，2026-12-23 擴充前是 127／140）已完成；Windows 記事本（2026-12-07）與 macOS（2026-12-10）已實機驗證（詞對的前後文轉換在 macOS 已實機驗證（2026-12-14），Windows 記事本只驗證了數字前後的詞對（2026-12-19））；IBus／Fcitx5 只在容器的虛擬螢幕驗證了選字與數字前後的詞對（2026-12-22） |
| F-05 | 候選窗 | ↓ 叫出候選、選字鍵、雙向翻頁；按鍵、選字鍵與每頁的數量可以改（[ADR-0035](../adr/0035-keymap-actions-and-presets.md)） | P0 | 待確認 | 核心：↓ 打開、1–9 選字、`Space`／`PageDown`／`PageUp`／`Shift+Space` 雙向翻頁（每頁 9 個）、`Home`／`End`、Enter／Esc／Delete 與左文脈候選排序（ADR-0014、[ADR-0032](../adr/0032-editing-keys-and-candidate-navigation.md)）；C ABI 與四個前端均已支援；Windows 記事本（2026-12-07）與 macOS（2026-12-10／12-11）已實機驗證基本候選窗與點選，macOS 的 PageDown 與 Shift+Space 翻頁已實機驗證（2026-12-14），PageUp 也已驗證（2026-12-16）；IBus／Fcitx5 只在容器的虛擬螢幕驗證了開候選窗與選字（2026-12-22）；左文脈排序、Windows 的往回翻頁與 IBus／Fcitx5 的翻頁未驗證。按鍵（`key.*`）、選字鍵（`candidate_select_keys`，鍵數就是每頁的數量）、`candidate_anchor`、`cursor_after_choose` 可以改（ADR-0035，2026-12-14 已實作）：選字鍵在 macOS（2026-12-15）與 Windows（2026-12-22）實機確認，IBus／Fcitx5 只在容器的虛擬螢幕確認（2026-12-22）；選字後的游標只在 macOS 確認（2026-12-15），`candidate_anchor` 未驗證 |
| F-06 | 自動完成 | 建議以虛線底線顯示，→ 或 Tab 接受，不阻擋繼續輸入 | P1 | 來源（官方） | 部分（[ADR-0038](../adr/0038-english-word-selection.md)：英文段的補全先顯示在讀音提示框，Tab 或組字結尾的 → 接受，↓ 開英文候選，詞頻用 SCOWLv2 分級；2026-12-15 核心與四個前端已實作，macOS 與 Windows 實機已驗證（2026-12-22），IBus／Fcitx5 只在容器的虛擬螢幕驗證過（2026-12-22），表單裡的 Tab 未驗證。中文的下一字建議與聯想詞仍是 M3） |
| F-07 | 自動刪除贅字 | 偵測多餘按鍵自動修正，可 undo；規則**待確認** | P1 | 來源（說法矛盾） | — |
| F-08 | 修正替換選單 | 游標移到字前按 ↑ 叫出替換清單，←→ 選、Enter 確認 | P1 | 來源 | 部分：組字中游標移到字前按 ↓ 列出從那裡開始的詞（ADR-0014）；↑ 與送出後的修正待決定 |
| F-09 | 符號選單 | 按 `（重音鍵）開啟；Tab／PageUp／PageDown 換分類 | P1 | 來源（官方） | — |
| F-10 | 全形標點 | Ctrl + 符號鍵直接輸出全形標點（與微軟注音相同）。會搶走 app 快捷鍵（例如 VS Code 的 Ctrl+/），因此做成設定、**預設關閉**，Ctrl+符號預設交給 app（維護者決定）；macOS 依 Apple 內建注音 | P1 | 來源（官方） | 核心：設定檔的 `ctrl_punctuation`（[ADR-0023](../adr/0023-user-settings.md)，golden 測試涵蓋），六個標點照小麥注音；Windows 記事本已實機驗證 Ctrl+`,`（2026-12-10），macOS 已實機驗證 Ctrl+`,` 與 Ctrl+`;`（2026-12-15），IBus／Fcitx5 只在容器的虛擬螢幕打過（2026-12-22） |
| F-11 | 使用者詞庫 | 自動學習常用詞與人名；自訂詞（一個詞最多 32 個字、16 個音節）；可匯入微軟注音使用者片語。放在本體、預設開啟（維護者 2026-12-11 決定）：只學候選窗選過的詞、最近選的勝出、只在自己的讀音勝出；自訂詞是使用者的文字檔（[ADR-0025](../adr/0025-user-dictionary-and-learning.md)）。匯入微軟注音與圖形編輯器做成獨立程式外掛（ADR-0024） | P1 | 來源（官方 FAQ） | 學習詞與自訂詞、存檔（各行程各寫一份紀錄）、`learning` 設定、四個前端、清除記住的詞（[ADR-0026](../adr/0026-forgetting-and-the-shared-folder.md)）（2026-12-11，測試涵蓋）；macOS（2026-12-11、12-12）已確認學習、重開留存、自訂詞、開關與清除；Windows 記事本（2026-12-12）已確認初次學詞，換一個行程仍記得與忘詞已在測試視窗確認，自訂詞在和 Mac 互傳時打得出來（2026-12-22，[ISSUE-0023](../issues/0023-sync-connection-and-window.md)）；IBus／Fcitx5 只在容器的虛擬螢幕確認學習、重新啟動後仍記得、忘詞、自訂詞與關閉學習（2026-12-22）；同時開著的兩個 app 互相讀到、Windows 的開關與清除未驗證；匯入微軟注音未做 |
| F-12 | 快捷文字 | ` + Space 叫出縮寫展開清單（含日期／數字金額等巨集擴充方向） | P2 | 來源（官方） | — |
| F-13 | 其他注音鍵盤配置 | 倚天（41／26 鍵）、許氏、漢語拼音等 | P2 | 待確認 | 倚天 41、IBM（字母聲調鍵保護）與 `keymaps/` 自訂鍵盤檔（`zhuyin_layout`，[ADR-0037](../adr/0037-zhuyin-layouts-and-punctuation-maps.md)、[ADR-0041](../adr/0041-mac-punctuation-preset-and-letter-tone-protection.md)）2026-12-17 已實作：核心、C ABI、三個設定視窗、golden 測試與 Windows 建置通過；倚天 41 與 IBM 在 Windows 與 macOS 實機已驗證（2026-12-22），自訂鍵盤檔只在 macOS 打過（2026-12-23），IBus／Fcitx5 只在容器的虛擬螢幕打過倚天 41（2026-12-22）；26 鍵與拼音延後 |
| F-14 | 全形／半形切換 | 智慧模式標點的全形／半形：整體開關（`chinese_punctuation`）、個別符號固定半形（`half_width_punctuation`）、切換快捷鍵 `punctuation_toggle_key` **預設沒有**，由使用者在設定視窗選或在設定檔寫（維護者 2026-12-14 決定，[ADR-0034](../adr/0034-punctuation-width.md)）。微軟注音為 Shift+Space（清單裡可選） | P2 | 確認（維護者決定） | 核心、C ABI、四個前端與三個設定視窗已實作（golden 測試涵蓋）；Windows（記事本、Microsoft Store）與 macOS 已實機驗證（2026-12-14），IBus／Fcitx5 只在容器的虛擬螢幕試過切換鍵（2026-12-22） |
| F-15 | 設定介面 | 各平台原生設定（左右 Shift、鍵盤配置、自動完成開關…）；分頁、快捷鍵錄製、匯出匯入照 [ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md) | P1 | — | 四個平台共用的設定檔 `settings.ini`（選項見[設定說明](../settings.md)）；三個設定視窗都是五個分頁，有設定問題的提示列、只重設按鍵與全部重設（ADR-0036，2026-12-15）；三個視窗都能錄製快捷鍵（Windows 2026-12-15，macOS 與 Linux 2026-12-22）；也都能匯出匯入（Windows 2026-12-15，macOS 與 Linux 2026-12-22）；Windows `te-settings.exe`（安裝後看過五個分頁（2026-12-18），以模擬操作驗證過錄製與匯出匯入（2026-12-22）；2026-12-23 改版面後，安裝的版本只操作過更新）、macOS SwiftUI 設定視窗（[ADR-0029](../adr/0029-macos-settings-window.md)，實機驗證）、Linux 共用 GTK 4 設定程式（[ADR-0030](../adr/0030-linux-settings-window.md)，容器與虛擬螢幕驗證，桌面實機未驗證） |
| F-16 | 中文標點 | 智慧模式的 Shift＋符號與 `'` `[` `]` 直接打中文標點（，。、；：？！「」『』（）～），對照同小麥注音、新酷音的標準鍵盤；英文模式照舊半形；英文段之後也是中文標點（維護者 2026-12-09 決定，[ADR-0020](../adr/0020-chinese-punctuation.md)，[ISSUE-0014](../issues/0014-chinese-punctuation.md)） | P0 | 確認（維護者決定） | 核心：已實作（golden 測試、內建詞庫測試、評測集 `punctuation` 類別涵蓋）；Windows 記事本實機已驗證（2026-12-09），macOS 的 Mac 標點（[ADR-0041](../adr/0041-mac-punctuation-preset-and-letter-tone-protection.md)，2026-12-22）與標準標點（2026-12-23）實機已驗證，IBus／Fcitx5 只在容器的虛擬螢幕打過（2026-12-22） |
| F-17 | 外掛 | 本體只維持基礎功能，使用者自行選擇安裝外掛：資料包（額外詞庫、符號、emoji、簡繁對照表，不含程式）與獨立程式（在輸入法以外的行程執行，只透過 te.ime 資料夾的檔案往來）；不做行程內的程式外掛（維護者 2026-12-11 決定，[ADR-0024](../adr/0024-extensions-and-sync.md)） | P2 | — | 描述檔、`disabled_plugins`、資料包、三平台設定介面的外掛清單與開關（[ADR-0027](../adr/0027-plugin-descriptor-and-data-packs.md)）；macOS 實機已確認開關（2026-12-12），Windows／Linux 的開關實機未確認；`dev-terms` 資料包在 Windows、macOS 與容器虛擬螢幕的 IBus／Fcitx5 打得出來（2026-12-22、12-23）。2026-12-17（[ADR-0043](../adr/0043-plugin-distribution-and-management.md)）：三平台設定視窗顯示授權、作者、說明與首頁，可從資料夾安裝、重新整理與移除（macOS 實機確認）；資料包可加英文詞（`english_phrases`）；外掛的標準 `.zip` 隨 release 發佈；`te-plugin` 指令與「瀏覽官方與已驗證外掛…」三平台建置與測試通過，桌面操作未驗證；官方目錄 repo `Twcat0503/te.ime-plugins` 已建立，2026-12-17 登錄 v0.1.0-beta.7 的 `te-sync`（三平台）與範例資料包 |
| F-18 | 跨裝置同步 | 獨立程式外掛，同步設定與使用者詞庫；後端是使用者自建的 hub（代管、獨立執行或使用者自己的 Cloudflare Worker）或使用者自己的雲端資料夾（OneDrive、iCloud Drive 等），te.ime 不經營伺服器；使用者詞庫上傳前在裝置上加密（ADR-0024） | P2 | — | 命令列 `te-sync`：雲端資料夾、自建 hub、Cloudflare Worker，同步密碼＋Argon2id、XChaCha20-Poly1305（[ADR-0028](../adr/0028-sync-plugin.md) 已接受，測試涵蓋、Windows 上手動跑過資料夾與 hub）。2026-12-17 加上系統憑證庫（Windows DPAPI、macOS Keychain 實測過，Linux Secret Service 未驗證）、選擇性同步與 `local_settings`、`autostart` 背景同步、三平台設定視窗的「設定同步…」對話框（Windows 與 macOS 實機操作過，兩台裝置經自架 hub 同步過；Linux 桌面未驗證），並以外掛 `.zip` 隨 release 發佈（不放進本體安裝檔）；實際的雲端硬碟與部署後的 Worker 未驗證 |
| F-19 | 基礎編輯鍵與左文脈候選排序 | 組字區 `Delete`／`Home`／`End`、候選窗 `PageUp`／`PageDown`／`Shift+Space` 雙向翻頁，以及開啟候選窗時對同長度內建詞依左文脈 bigram 排序 | P1 | —（社群標配，[研究 17](../research/17-project-review-and-ime-landscape.md)） | 核心、C ABI（`TE_KEY_DELETE`～`TE_KEY_PAGE_DOWN`）與四前端鍵碼對應均已實作（[ADR-0032](../adr/0032-editing-keys-and-candidate-navigation.md) 已接受、[ISSUE-0016](../issues/0016-editing-keys-and-candidate-paging.md) 已解決），golden 與單元測試通過；macOS 已在 Mac 編譯並在「文字編輯」實測組字中的 Home／End／Delete 與候選窗的 PageDown、Shift+Space（2026-12-14），PageUp 也已驗證（2026-12-16）；MacBook 的 Fn 組合與 Windows、IBus、Fcitx5 未驗證 |
| F-20 | 上下文改選記憶、時間衰減與就地加刪詞 | 以 `(前詞, 讀音)` 記住上下文改選、對低次數學習詞加入邏輯時鐘衰減權重避免誤選汙染，並提供 `Shift+←/→`＋`Enter` 就地加詞與 `Shift+Delete` 候選窗刪詞鍵 | P1 | —（社群標配，UOM／POM） | 核心、`UserDictionary`、轉換與 `te-sync` 已實作（[ADR-0033](../adr/0033-context-override-and-decay-learning.md) 已接受），golden、單元與同步測試通過；標記段的顯示在 macOS 與 Windows 記事本已實機驗證（2026-12-14），上下文記憶與忘詞在 Windows 與 macOS 的測試視窗已驗證（2026-12-22，[ISSUE-0024](../issues/0024-one-choice-spoils-other-sentences.md)），就地加詞在 Windows 的測試視窗已驗證，IBus／Fcitx5 只在容器的虛擬螢幕驗證過這三項（2026-12-22）；時間衰減未實機驗證 |
| F-21 | 數字／時間保護與猜錯一鍵反悔 | 保護連續數字／時間／版號（`1945`、`3:30`、`v1.2`）不被誤轉成注音、bigram 納入 `<NUM>`／`<ENG>` 虛擬前詞，並提供智慧猜錯時一鍵還原強制轉英 | P1 | — | 部份實作：一鍵原始按鍵送出 `Action::CommitRaw`（`key.comp.commit_raw`，預設 `ctrl+shift+enter`）已隨 [ADR-0042](../adr/0042-code-mode.md) 完成；數字保護（緊鄰數字、被空白或英文隔開）、數字後的半形冒號與 ↓ 候選裡的原本數字依 [ADR-0044](../adr/0044-numbers-in-smart-mode.md) 完成核心與 golden 測試（2026-12-18）；`<NUM>` 詞對依 [ADR-0045](../adr/0045-number-word-pairs.md) 完成核心、詞對重算與評測（2026-12-19）；兩者都已在 Windows 記事本（2026-12-19）與 macOS（2026-12-20）實機驗證，IBus／Fcitx5 只在容器的虛擬螢幕驗證過（2026-12-22）；英文後面選的詞依 [ADR-0046](../adr/0046-learned-words-after-english.md) 記在 `<ENG>`（2026-12-19；Windows 與 macOS 實機已驗證，IBus／Fcitx5 未驗證），詞庫的 `<ENG>` 詞對因現有語料做不出效果暫緩（[ISSUE-0017](../issues/0017-mixed-number-misconversion-and-escape.md)） |
| F-22 | 中英自動加空格（盤古之白） | 可選設定，預設關閉；開啟時自動在中文與相鄰英數之間補半形空白 | P2 | — | [ADR-0057](../adr/0057-space-between-chinese-and-english.md) 已接受；核心、golden 測試與三個設定視窗已實作（2026-12-26），macOS 以測試程式驗證過；安裝後的實機打字未驗證 |
| F-23 | Code 模式（開發者友善輸入與 App 自動切換） | 疊加於智慧／英文雙態之上的開發者模式：自動偵測常見 IDE／編輯器／終端機與自訂 `code_mode_apps`（支援例外排除與進入模式選擇）、Code 智慧模式保留半形標點與識別字鎖定並放行 IDE 自動補全括號、停用英文 Tab 補全、內建 Vim `Esc`／`Ctrl+[` 切回純英文，以及全模式通用的一鍵 `CommitRaw`（[ADR-0042](../adr/0042-code-mode.md)） | P1 | 確認（維護者決定） | 核心、C ABI、四平台前端選單／偵測與三平台設定視窗已實作（單元與 golden 測試通過）；Windows MSVC 建置與註冊在 CI 通過（2026-12-17）；以模擬按鍵在 VS Code（Windows 與 macOS）和 macOS 的終端機已驗證（2026-12-23），IBus／Fcitx5 只在容器的虛擬螢幕驗證過（2026-12-22）；其他 IDE 與安裝後從選單釘選應用程式未驗證 |
| X-01 | 框選查詢／翻譯（Ctrl 連按兩次） | 需要線上服務與辭典授權，與「不連網、授權乾淨」衝突 | 不做（初版） | 來源（官方） | — |

## 要避免的已知問題（智慧輸入法使用者常見的回報，來源見研究 01）

- 中英混打時數字被誤轉成注音（例：`i374` → 「嚄74」）
- 混合模式下 Space 輸出全形空白
- 候選窗偶發故障、需按 Enter 重打
- 遊戲中彈出候選視窗
- 滑鼠點擊時未按 Enter 的文字消失（見 [ISSUE-0005](../issues/0005-focus-out-commit-policy.md)）

## 非功能需求

| 類別 | 需求 |
| --- | --- |
| 輕量 | 每個按鍵在核心內處理時間 P99 < 5 ms（release 建置，含前端每鍵對核心的全部呼叫；`cargo bench -p te-data` 檢查，加入詞對後在 Windows release 建置實測 P99：一般句子 168.5 µs、100 音節長組字 688.4 µs、再加 10,000 學習詞與 10,000 資料包片語 1.49 ms，[ADR-0015](../adr/0015-conversion-evaluation-and-latency.md)）；不常駐額外 daemon；前端只做轉接 |
| 原生相容 | Windows 10 22H2／Windows 11（TSF，x64 與 x86 app，M5 規劃擴展至 ARM64）；macOS 13+（M5 規劃 Universal Binary）；Ubuntu 24.04+（IBus ≥ 1.5.29、Fcitx5 ≥ 5.1.7），GNOME Wayland 與 KDE Plasma；主流 app（Electron／瀏覽器／Office／終端機）相容性與無障礙支援（UIA／VoiceOver）；不以 Flatpak／Snap 發佈輸入法本體 |
| 隱私 | 輸入法本體永遠不連網（[ADR-0024](../adr/0024-extensions-and-sync.md)，原本是「初版完全不連網」）；只有獨立的程式可以連網：使用者自行安裝的程式外掛（例如同步），以及使用者開啟外掛目錄、按「檢查更新」或「下載並安裝」，或開啟「自動更新」（預設關閉）時執行的 `te-plugin`，後者預設只從 GitHub 下載（使用者改用其他外掛目錄，或自己填外掛的網址時，會連到那個網址與目錄列出的下載網址）、不送出使用者資料（[ADR-0043](../adr/0043-plugin-distribution-and-management.md)、[ADR-0051](../adr/0051-automatic-updates.md)）；使用者的資料離開裝置前先加密（[ADR-0028](../adr/0028-sync-plugin.md)）；log 不記錄任何輸入內容（[ADR-0005](../adr/0005-runtime-logging.md)） |
| 授權 | 專案 Apache-2.0（[ADR-0007](../adr/0007-project-license-apache-2.md)）；程式自寫；詞庫來源逐項登記（[ADR-0004](../adr/0004-license-clean-data.md)、[data-sources](../data-sources.md)） |
| 一致性 | 所有輸入行為只在核心實作，所有平台跑同一套 golden 測試 |
| 可維護 | 純文字建置設定（無 `.xcodeproj`）、版本全部固定、CI 涵蓋三平台 |
