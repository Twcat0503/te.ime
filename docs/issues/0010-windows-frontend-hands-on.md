# ISSUE-0010: Windows 前端的實機檢查與待補功能

- 狀態：處理中
- 範圍：windows
- 嚴重度：高
- 建立：2026-12-05
- 解決：—

## 現象

Windows TSF 前端骨架（[ADR-0008](../adr/0008-windows-tsf-frontend.md)）已能建置、註冊，但缺少 M1 需要的 UI 元件。

2026-12-05 維護者實測（**失敗**，評估為完全無法日常使用）：

- 打字時看不到注音，只看到英文字母；要按 Enter 才出現注音，沒有繁體中文字，也沒有自動選字或候選窗。
- 看不到智慧／英文模式，無法確定單按 Shift 是否切換。
- 點托盤圖示沒有反應、沒有選單，也沒有常見的中／英圖示；無法設定任何東西。

逐項原因、參考實作（SampleIME、新酷音、PIME）的做法，以及好用的注音輸入法需要的基礎功能，見[研究 10](../research/10-windows-ime-baseline.md)。

## 重現／驗證方式

1. `frontends/windows/build.ps1`，再以系統管理員執行 `frontends/windows/install.ps1`（會把 te.ime 加入執行者的鍵盤清單）。已開著的應用程式仍載入舊 DLL：`install.ps1` 結束時會列出仍載入舊 DLL 的應用程式，重開那些應用程式，或登出再登入，之後才開始測。
2. 沒有自動加入時：設定 → 時間與語言 → 語言與地區 → 中文（台灣）→ 語言選項 → 新增鍵盤 → te.ime。
3. 用 Win+Space 切到 te.ime，在記事本、Word、瀏覽器、Windows Terminal、Microsoft Store 應用程式（例如 Microsoft Store 的搜尋框）逐項測試：

| 項目 | 預期 |
| --- | --- |
| 注音組字 | `5k` 顯示原始按鍵（點狀底線），讀音提示框在組字下方顯示「ㄓㄜ」；加聲調（例如 `5k4`）轉成中文（「這」）、提示框消失，Enter 送出 |
| 詞庫轉換 | `su3cl3` 顯示「你好」、`5k4ek7` 顯示「這個」，Enter 送出的就是看到的文字；每個應用程式第一次打字時沒有明顯停頓（內建詞庫，[ADR-0013](../adr/0013-builtin-dictionary.md)） |
| 候選窗 | `su3cl3` 後按 ↓，組字下方列出候選（每列「n. 詞」、反白的一列以藍色填滿，多頁時右下角有頁碼）；↑↓←→ 移動反白、Space 翻頁、1–9 選字、Enter 選反白的、Esc 關閉；深淺色主題、高對比、125%／150% 縮放都看得清楚，清單不超出螢幕；滑鼠在同一列按下並放開即選字，按下後拖到別列或清單外放開則不選，點選時應用程式不失去焦點、組字不中斷 |
| 組字游標 | `su3cl3` 後按 ←，文件裡的游標移到「你」與「好」之間，再打 `ji3` 插在中間；按 ← 到最前面時游標在組字開頭、組字不中斷 |
| 就地加詞的標記段（[ADR-0033](../adr/0033-context-override-and-decay-learning.md) 決策 3） | `su3cl3` 後按 Shift+←，「好」的底線換成粗實線、「你」仍是點狀；再按 Shift+← 擴大到「你好」，Shift+→ 縮回「好」；Esc 只清除標記、組字還在；記事本、Word、瀏覽器、Windows Terminal 各看一次。標記時按 Enter 會把詞寫進 `user-phrases.txt` |
| 單按 Shift | 左右 Shift 單按切換智慧注音／英文，組字保留，游標上方短暫顯示「中」／「英」；Shift+字母不切換；按住超過 250 ms 不切換；在記事本與第二個應用程式都各測左、右 Shift |
| 工作列圖示 | 輸入指示器的圖示是「中」／「英」，提示是「te.ime：智慧注音（按一下切換）」／「te.ime：英文（按一下切換）」，跟著切換；深色／淺色工作列都看得清楚 |
| 工作列左鍵 | 左鍵點圖示切換智慧注音／英文，圖示跟著變 |
| 工作列右鍵 | 右鍵出現選單（智慧注音、英文、全形標點、Code 模式、設定…），可選模式；點選單外面會關閉 |
| 設定（[ADR-0023](../adr/0023-user-settings.md)） | 選單的「設定…」與開始功能表的「te.ime 設定」都開啟同一個設定視窗（已開著時帶到前景），125%／150% 縮放與高對比下看得清楚（視窗用系統色，不跟深色模式）、Tab 與助記鍵可以操作；螢幕放不下整個視窗時（例如 1080p 配 125%、150%）視窗最高到工作區，設定可以捲動、Tab 到的項目自動捲進畫面，「確定／取消／套用」固定在下方看得到；「單按 Shift」改成「右 Shift」、按「確定」後切回記事本，左 Shift 不再切換；開 Ctrl＋符號全形標點後 Ctrl+`,` 打出「，」；字級 150% 時提示框、候選窗與切換通知變大；「模式範圍」改成「每個應用程式分開」後，記事本切到英文、另一個應用程式仍是智慧注音；在 Store 應用程式（例如 Microsoft Store 的搜尋框）裡選單的「設定…」是灰色，改過的設定照樣生效；「開啟設定檔」用記事本開啟 `%APPDATA%\te.ime\settings.ini`；`install.ps1 -Uninstall` 移除開始功能表捷徑 |
| 圖示留存 | 切到檔案總管、Edge 再切回記事本，te.ime 圖示都還在工作列，左鍵與右鍵仍可用 |
| 輸入法關閉 | 在記事本按 Ctrl+Space 關閉後，按鍵直接進應用程式，圖示為「英」、提示為「te.ime：已關閉（按一下開啟）」；單按 Shift 或左鍵點圖示重新開啟並回到「中」（智慧注音，[ADR-0009](../adr/0009-windows-closed-keyboard.md)） |
| 不攔截的欄位 | 密碼框、網頁非輸入區、唯讀文件：按鍵照常交給應用程式，單按 Shift 仍切換 |
| 模式全域共用 | 在記事本切到英文，切到另一個應用程式也是英文 |
| 數字鍵盤 | 一律輸出數字 |
| 組字中的常見快捷鍵 | Ctrl+C 等先照原樣送出組字，再交給應用程式；單按 Ctrl 不送出（ADR-0003 的 Windows 例外）；IMM32 應用程式（WinForms 的文字框）也一樣，Ctrl+A 會選到原本的內容和剛送出的字（[ISSUE-0022](0022-english-commit-key-lost-in-imm-apps.md)；beta.9 沒有） |
| 組字中全選後刪除 | 組字或候選窗開著時按一次 Ctrl+A 就全選，再按 Backspace 刪掉整份選取（[ISSUE-0012](0012-ctrl-a-backspace-in-composition.md)） |
| 中英混打（[ADR-0017](../adr/0017-smart-english-detection.md)） | 智慧注音打 `hello` 加 Space：打到 `e` 時提示框消失，Space 後送出 `hello` 與空白；`su3cl3ok` 加 Space 後組字是「你好ok 」；`1q` 是英文，Backspace 一次後回到「ㄅ」；`Hi` 加 Space 送出 `Hi`；`up` 加 Space 是「因」；`su3` 加 Space 再打 `ok` 加 Space，組字是「你 ok 」（[ADR-0018](../adr/0018-space-after-chinese.md)）；`iphoneq9 5l4` 的組字是「iphone拍照」、`2026su06` 是「2026年」，`iphoneq9` 加 Space 後按 Backspace 刪掉「拍」、剩下 `iphone`，再打 `q9` 加 Space 又是「拍」（[ADR-0021](../adr/0021-zhuyin-after-english.md) 決策 2；原為還原成 `iphoneq9`、再按 Space 送出英文）；`jpg`、`win10`、`normal` 加 Space 照舊送出英文（[ADR-0019](../adr/0019-split-english-before-zhuyin.md)）；`a` 加 Space 送出 `a` 與空白、`this is a book` 照樣打出來，`t` 加 Space 仍是「吃」（[ADR-0019](../adr/0019-split-english-before-zhuyin.md) 決策 8，2026-12-15） |
| 英文後接注音（[ADR-0021](../adr/0021-zhuyin-after-english.md)） | 智慧注音打以 Shift+`s` 開頭的 `Session1u/4`，組字是「Session並」；打 `session1u/4` 是「session並」，Backspace 刪掉「並」、剩下 `session`，再打 `1u/4` 又是「session並」；打 `session1u` 時提示框顯示「ㄅㄧ」、再打 `/` 顯示「ㄅㄧㄥ」、打 `4` 後提示框消失；`Hi`（Shift+`h` 開頭）加 Enter 送出 `Hi`、沒有換行（再按一次 Enter 才換行），加 Space 照舊送出 `Hi` 與空白；`Hi` 後單按 Shift 切換模式，組字區的 `Hi` 保持原樣；小寫 `gpt4` 切成 `gp` 加「赤」，Backspace 刪掉「赤」，單按 Shift 切到英文再打 `t4` 得到 `gpt4` |
| 含數字的縮寫（[ADR-0047](../adr/0047-developer-abbreviations-with-digits.md)） | 沒裝資料包時，智慧注音的 `gpt4` 照舊是「gp赤」。在「外掛」分頁用「從資料夾安裝…」裝原始碼的 `plugins/dev-terms`，切換視窗後：`gpt4`、`gpt4o` 保持英文、沒有讀音提示，加 Space 送出英文與空白；`su3gpt4cl3` 是「你gpt4好」；`gpt` 按 ↓ 的候選有 `GPT4` 等縮寫，選了不會被記住（`learned` 資料夾的 `en-journal-<數字>.txt` 沒有多出這個字）；`su3cl3` 仍是「你好」、`jpg4` 和沒裝時相同（內建資料是「jp是」，學過的詞可能讓它變成別的字）；Code 模式下的結果和沒裝時相同；停用資料包、切換視窗後 `gpt4` 回到「gp赤」。在 `user-english.txt` 加一行 `GPT4`（不裝資料包）結果相同 |
| 組字中按 `=` | 先送出組字，再輸入 `=`（`[` 改成中文標點，見下一列） |
| 結束組字的空白、數字、符號（[ISSUE-0022](0022-english-commit-key-lost-in-imm-apps.md)；beta.9 沒有） | 記事本和 IMM32 應用程式（WinForms 的文字框、Minecraft 的聊天）各打一次，都不少字：智慧注音 `hello world` 加 Space、`su3cl3` 加 `=`、`\`、`` ` ``；`english_in_english_mode = on` 的英文模式 `su3cl3`、`tp 100 64 100`、`hel!`，`english_popup_auto` 開與關各一次 |
| 全形／半形標點（[ADR-0034](../adr/0034-punctuation-width.md)） | 設定視窗的「標點」分頁有 14 個符號的核取方塊與「全形／半形切換鍵」（清單第一項是「無（預設）」）。取消勾選（ ）後按「確定」、切回記事本：Shift+`9` `0` 打 `()`，Shift+`,` 仍是「，」。切換鍵選 Ctrl＋. 後：智慧注音按 Ctrl+`.`，游標上方閃出「半」，Shift+`,` `.` `'` 打 `, . ;`，`[` 是 `[`；再按一次閃出「全」。組字中按切換鍵組字保留；英文時 Ctrl+`.` 交給應用程式。在一個應用程式切成半形，另一個應用程式（含切換後才開的）也是半形；工作列按鈕右鍵選單的「全形標點」勾選跟著變，點它也能切換。取消「全形標點」後，Shift+`,` 是 `,`。切換鍵改成 Shift＋Space、Ctrl＋Shift＋. 各試一次。寫入設定：在記事本按切換鍵或點選單後，`settings.ini` 的 `chinese_punctuation` 跟著變成 `off`／`on`、其他行不變；設定視窗開著時切回它，「全形標點」的勾選跟著變；設定視窗有沒按「套用」的改動時用切換鍵切換，再按「套用」，`chinese_punctuation` 不被改回；在 Store 應用程式（例如 Microsoft Store 的搜尋框）裡按切換鍵，所有應用程式一起切換但 `settings.ini` 不變；重新開機後寬度和設定檔一致 |
| 自訂按鍵（[ADR-0035](../adr/0035-keymap-actions-and-presets.md)；beta.6 起納入） | 在 `settings.ini` 寫入 `key.comp.commit = enter, insert`、`key.cand.next = j, down, right`、`key.global.toggle_mode = tap:ctrl_l`、`key.global.toggle_punctuation = f6`，切到別的視窗再切回來：`su3cl3` 按 Insert 送出「你好」；`su3` ↓ 後按 `j` 反白移到第二個、不打出 j；單按左 Ctrl 切換智慧注音／英文並顯示「中」／「英」，右 Ctrl、單按 Shift、Ctrl+C、按住左 Ctrl 超過 250 ms 都不切換；智慧注音按 F6 顯示「全」／「半」並切換寬度，英文時的 F6 交給應用程式。在 32 位元應用程式也測單按左 Ctrl。刪掉這幾行後回到原本的按鍵 |
| 候選窗與切換的選項（[ADR-0035](../adr/0035-keymap-actions-and-presets.md) 決策 9；beta.6 起納入） | 在 `settings.ini` 寫入 `candidate_select_keys = asdf`、`cursor_after_choose = after_word`、`mode_switch_composition = commit`、`switch_notice = off`，切到別的視窗再切回來：`u4` ↓ 的候選窗每頁 4 列、標成 a s d f，按 `s` 選第二個；`su3cl3` 按 Home、↓、Enter 後游標在「你好」後面；`su3cl3` 後單按 Shift，「你好」送出、切到英文；切換時游標旁沒有「中」「英」，工作列按鈕照常變。刪掉這幾行後回到原本的行為 |
| 英文候選（[ADR-0038](../adr/0038-english-word-selection.md) 第一部分；beta.6 起納入） | 智慧注音：`iphone` 按 ↓ 只列「iPhone」，Enter 後組字是「iPhone」，再按 Space 送出 `iPhone` 與空白；`app` 按 ↓ 列出「app apple apply…」（`app` 反白），按 `2` 選「apple」；Shift＋`a` 再打 `pp` 按 ↓ 列出「App Apple Apply…」；`dont` 按 ↓ 只列「don't」；`cia` 按 ↓ 第一個是「CIA」（反白，後面接著 `ciabatta` 等比較長的字）；`jpg` 按 ↓ 沒有候選窗、組字不變，再打 `g4` 組字是 `jpgg4`（↓ 沒有切斷英文）；`su3app` ↓ 選「apple」再打 `cl3`，組字是「你apple好」；`su3app cl3` 按 ← 兩次再按 ↓ 列出 `app` 的英文候選，按 `2` 後是「你apple 好」。`settings.ini` 寫 `english_candidates = off` 時 `app` 按 ↓ 沒有候選窗、組字仍是 `app`；寫 `english_case_variants = all` 時 `hello` 按 ↓ 列出「hello hellos Hello HELLO」 |
| 英文補全（[ADR-0038](../adr/0038-english-word-selection.md) 第二部分；beta.6 起納入） | 智慧注音：打 `appl`，讀音提示的位置顯示「apple」，按 Tab 後組字是 `apple`、提示消失；打 `becau` 顯示「because」；`wedn` 顯示「Wednesday」；`githu` 顯示「GitHub」；打 `hel` 顯示「held」，按 → 後組字是 `held`；打 `app` 不顯示補全，按 Tab 組字不變；打 `su3becau` 按 Tab 再打 `cl3`，組字是「你because好」；打 `restau` 時讀音提示是「ㄇㄧ」，不顯示補全（有讀音時不顯示）；沒有組字時，表單裡的 Tab 照常移到下一欄。`settings.ini` 寫 `english_autocomplete = off` 時 `appl` 不顯示補全、Tab 不做事；寫 `english_min_chars = 5` 時 `appl` 不顯示、`becau` 顯示「because」 |
| 設定視窗的分頁、錄製與匯出匯入（[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md)；beta.6 起納入） | 分頁：五個分頁，Ctrl＋Tab、Ctrl＋Shift＋Tab 換頁，每頁的助記鍵可用、太高時捲動，125%／150% 與高對比下看得清楚；朗讀程式讀得出分頁名稱、按鍵列與錄製框的「按下按鍵…」。錄製（記事本在智慧注音時開設定視窗）：「送出」按「錄製」再按 Ctrl＋M，列上多了「Ctrl＋M」，錄製時沒有組字與提示框；「切換中英」錄單按右 Shift，列上是「單按右 Shift」，**錄製時 te.ime 有沒有同時切換中英**（工作列按鈕變不變）；F5、Alt＋F、Esc、Enter、Tab、Backspace 都錄得到（Alt 不開啟視窗選單、Tab 不移動焦點）；按「取消」或點其他地方停止錄製；Win＋Space 沒反應或要確認；全域的動作錄 `a` 被拒絕；把 Esc 錄給「送出」時問要不要改給它；「其他…」可以移除一個鍵、全部清除（必要的動作會拒絕）、加入單按左 Ctrl；「還原」與「重設按鍵」回到預設；按「確定」後 `settings.ini` 只多了改過的 `key.*`，切回記事本新的鍵有作用；寫了 `key.global.toggle_mode` 時「單按 Shift」不能選。提示列：`settings.ini` 加上 `foo = 1` 與 `font_scale = 999` 後開視窗，上方顯示「設定檔有 2 處無效」，「查看…」列出行號與原因，回答「是」用記事本開啟；改好存檔後切回視窗，提示列消失。全部重設：確認後 `settings.ini.bak` 是原檔、`settings.ini` 是預設值，自訂詞與記住的詞還在。匯出匯入：選「按鍵與標點」存檔，檔案第一行是 `# te.ime settings 1`；改幾個設定後匯入剛才的檔案，摘要列出會改變的設定，按「是」後回到匯出時的設定、`settings.ini.bak` 是匯入前的檔案、自己寫的註解還在；匯入不相干的文字檔時說明不是設定檔；在 Store 應用程式裡改用匯入的設定也生效 |
| 中文標點（[ADR-0020](../adr/0020-chinese-punctuation.md)） | 智慧注音打 `su3cl3`、Shift+`,`、`g4ru,4`、Shift+`.`，Enter 後是「你好，世界。」；沒有組字時 Shift+`/` 直接送出「？」；`[` `]` 是「」，Shift+`[` `]` 是『』，`'` 在字後是「、」；`ok` 後按 Shift+`,` 是「ok，」；`i'm` 加 Space 照舊是英文；`@` 照舊半形；切到英文後 Shift+`,` 是 `<` |
| 失焦、點擊、切換輸入法 | 組字看到什麼送什麼、只送一次（[ISSUE-0005](0005-focus-out-commit-policy.md)） |
| 32 位元應用程式 | 在 32 位元應用程式中能打字（x86 DLL）；單按 Shift 與工作列按鈕也正常 |
| profile 圖示 | 設定 → 時間與語言 → 語言與地區、語言選項的鍵盤清單裡，te.ime 顯示深色圓角方塊的「te」圖示（不是預設圖示） |
| 記住選過的詞（[ADR-0025](../adr/0025-user-dictionary-and-learning.md)） | 記事本打 `su3`、↓ 選「妳」、Enter；再打 `su3` 是「妳」，候選窗第一個是「妳」，`su3cl3` 仍是「你好」；關掉記事本重開，`su3` 仍是「妳」；先在記事本選字，再切到另一個安裝後開啟的應用程式打 `su3` 也是「妳」；`%APPDATA%\te.ime\learned` 有 `journal-<數字>.txt`；`%APPDATA%\te.ime\user-phrases.txt` 寫入 `伊班<Tab>ㄧ ㄅㄢ` 存檔、切換視窗後 `u 10 ` 加 Space 是「伊班」；設定視窗取消「記住選過的詞」後選字不再被記住、已記住的照樣用；Store 應用程式（例如 Microsoft Store 的搜尋框）打 `su3` 也是「妳」，在那裡選的字關掉後就忘記 |
| 華碩對照 | 同一台電腦的華碩智慧輸入法逐項比對（[ISSUE-0003](0003-asus-ux-hands-on-check.md)） |

## 分析

實測的症狀分三層（[研究 10](../research/10-windows-ime-baseline.md)）：

1. Windows 前端缺 UI 元件（本 issue 處理）。
2. 核心沒有詞庫轉換與候選，所以沒有中文字也沒有選字（M2，與平台無關）。
3. 沒有設定的儲存與介面（M4、F-15）；2026-12-10 加上設定檔與設定程式（ADR-0023），實機未驗證。

前端缺的 M1 元件，2026-12-05 第二輪已補上（建置與單元測試通過，**實機未驗證**）：

- 讀音提示框：`render` 依序送出、顯示組字、顯示 `Engine::reading()`；位置取自組字範圍的 `ITfContextView::GetTextExt`，取不到時用系統游標。自繪 GDI 視窗，不搶焦點；只有候選清單接受滑鼠點選，讀音框與模式通知讓點擊穿透，依 app 深淺色主題或高對比配色，藍框照華碩。
- 組字底線：`ITfDisplayAttributeProvider` 與點狀底線屬性；送出或 app 終止組字前清除，送出的字不留底線。
- 模式指示：`GUID_LBI_INPUTMODE` 按鈕，左鍵切換、右鍵選單（智慧注音、英文、設定〔開發中，灰色〕）；單按 Shift 切換時在游標上方顯示「中」／「英」約 1.2 秒。
- 圖示：執行時以 GDI 畫「中」／「英」，依工作列深淺色與系統 DPI；設定裡的 profile 圖示當時仍是預設圖示（2026-12-06 已改為建置時內嵌，見下一節）。
- 按鍵過濾：輸入法關閉時全部放行；鍵盤停用、空 context、唯讀文件只追蹤 Shift。啟用時把 `GUID_COMPARTMENT_KEYBOARD_OPENCLOSE` 設為開啟（照 SampleIME）。
- 註冊：新增 `GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER`、`GUID_TFCAT_TIPCAP_COMLESS`；`install.ps1` 以 `InstallLayoutOrTip` 加入（`-Uninstall` 時移除）執行者的鍵盤清單。

刻意先不做：`GUID_TFCAT_TIPCAP_UIELEMENTENABLED`（宣告後所有 UI 都要經 `ITfUIElementMgr`，屬 UI-less 模式）、`GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT`（效果未查證）。

之後的項目：觸控鍵盤（`VK_PACKET`、`ITfFnGetPreferredTouchKeyboardLayout`）、UI-less 模式（全螢幕遊戲，對應華碩「遊戲中彈出候選窗」的問題）、版面變動時重新定位提示框（`ITfTextLayoutSink`）、UAC 安全桌面與鎖定畫面、ARM64、安裝程式與程式碼簽章（M5）。

需要實機確認的假設：

- TSF 只在 `OnTestKeyDown` 回答 TRUE 時才呼叫 `OnKeyDown`，且 `OnKeyDown` 回傳 FALSE 時按鍵會交給 app。
- 按鍵 sink 會收到 Shift 等修飾鍵的按下與放開。
- `OnTestKeyDown` 對同一個按鍵被呼叫多次時，對不要的按鍵重複處理沒有副作用（只會取消待定的單按 Shift）。
- `OnTestKeyUp` 內可以取得同步的唯讀 edit session（切換通知的位置）；取不到時退回系統游標。
- 工作列的右鍵選單：TSF 從工作列呼叫 `OnClick` 時 app 不是前景，選單可能點外面不會關閉（新酷音的做法相同）。2026-12-06 的修正改變了選單的擁有者，要重新確認。
- 輸入法關閉、唯讀等情況下，TSF 仍會把 Shift 送進按鍵 sink。

## 2026-12-06：第二輪實測後仍失效

維護者在 Windows 11 的記事本實測第二輪（含 debug log 的版本），以下四項**全部仍然失效**（**失敗**）：

1. 單按左或右 Shift 都不切換模式。
2. 左鍵點工作列中／英圖示沒有反應。
3. 右鍵沒有選單。
4. 焦點離開記事本後，te.ime 圖示從工作列消失。

這一輪沒有收集 log，所以下面的診斷來自讀程式碼與文件，**根因沒有在實機確認**，也可能不只一個原因。

診斷：

- 輸入法關閉（`GUID_COMPARTMENT_KEYBOARD_OPENCLOSE` 為 0）時，te.ime 把所有按鍵交給 app、完全忽略 Shift，圖示畫的「英」與英文模式相同，點圖示又以先前的模式重新開啟。外部（Ctrl+Space、系統、同一個執行緒上的其他輸入法）都能把這個值設成 0，所以使用者看到的是「英文模式，Shift 和點擊都沒反應」。這是目前最可能的原因（[ADR-0009](../adr/0009-windows-closed-keyboard.md)）。
- 放開事件：`OnKeyUp` 什麼都不處理，`OnKeyDown` 在開關不是開啟時不追蹤 Shift；不先呼叫 `Test` 版本、直接呼叫 `ITfKeystrokeMgr::KeyDown`／`KeyUp` 的 host，送不出能用的 Shift 放開。
- 工作列按鈕只在 `Activate` 設定一次，焦點換到別的 app 或回來時不會重新同步；而且只接受一個 `ITfLangBarItemSink`，第二次 `AdviseSink` 會回 `CONNECT_E_ADVISELIMIT`。
- 右鍵選單的擁有者是通知視窗（`WS_EX_NOACTIVATE`，不會成為前景），選單可能出不來或點外面不關閉。
- 文件（[研究 10](../research/10-windows-ime-baseline.md) 的 2026-12-06 補充）：`TF_LBI_STYLE_BTN_BUTTON` 只呼叫 `OnClick`，`OnClick` 的參數說明是哪個滑鼠鍵；右鍵選單要自己在 `OnClick` 裡做。沒有找到 Windows 在點擊時自己切換 `OPENCLOSE` 的說明，也沒有找到 Windows 11 改變點擊行為的說明（缺口）。

修正（`frontends/windows`，`te-core` 今天沒有改）：

- 輸入法關閉時仍追蹤 Shift；單按 Shift 或點按鈕以智慧注音重新開啟；選單、提示與文字顯示「英文（已關閉）」（ADR-0009）。
- `OnTestKeyUp`、`OnKeyUp` 共用依開關狀態處理的放開邏輯（永不攔截），`OnKeyDown` 在任何狀態都追蹤 Shift；重複送達無害，因為核心第一次放開就取走待定的 Shift。
- 文件取得焦點與按鍵 sink 取得前景時，重讀共用的模式 compartment、重送按鈕（圖示、提示、文字、狀態），加入失敗過就重新加入；`Activate` 還沒做完時不提前加入。
- 按鈕接受任意數量的 sink，以 cookie 移除。
- 右鍵選單的擁有者改為該執行緒的焦點視窗（`GetFocus`），沒有焦點視窗才用暫時的隱形擁有者視窗加 `SetForegroundWindow`；另實作 `InitMenu`／`OnMenuSelect` 作為備援（樣式維持 `BTN_BUTTON`，不加 `BTN_MENU`）。
- 按鈕的 COM 方法都用 `com::guard` 包住；`icon.rs` 失敗路徑不再洩漏 GDI 物件。
- profile 圖示：`teime.dll` 內嵌 `RT_GROUP_ICON` #1（9 個尺寸，16–128 px），建置時由 `build.rs` 畫出，不加 crate、不需要 `rc.exe`；微軟的 IME 需求頁要求 IME 圖示放在 DLL 或 EXE 的資源裡。
- `install.ps1` 結束時列出仍載入舊 DLL 的 app，建議重開或登出（盡力而為，不會讓安裝失敗）。

驗證狀態：`cargo fmt --check`、`cargo clippy -D warnings`、`cargo test --workspace`（te-windows 11 個，其中 6 個是新的 langbar 測試）、`build.ps1`（x64、x86）與 `docker compose run --rm linux` **已驗證**；DLL 內有圖示資源（`ExtractIconExW`、`FindResource`、`PrivateExtractIcons`）**已驗證**；`install.ps1` 的舊 DLL 報告只以模擬情境驗證，完整安裝**未驗證**。所有行為修正（Shift、左鍵、右鍵、圖示留存、輸入法關閉）、Windows 設定裡的 profile 圖示都**未驗證**，維護者表示這一輪先不實測。

待實機確認的假設：

- 外部關閉輸入法確實是 Shift 與點擊失效的原因；若檢查清單的「輸入法關閉」項目通過、其餘項目仍失效，原因在別處，要用 `LogLevel` 收 log（[logging.md](../architecture/logging.md)）。
- Windows 11 工作列上 `GUID_LBI_INPUTMODE` 按鈕的點擊何時送到 `OnClick`。第三方 PR（可信度中）描述：`msctf` 在該執行緒建立 message-only 視窗，點擊在執行緒重新取得焦點或約 500 ms 後才送到 `OnClick`；沒有重現。
- 焦點離開後圖示消失是按鈕被移除，還是只是 Windows 11 工作列的顯示；重新同步是否足以讓它回來。

## 2026-12-07：第三輪實測

依維護者要求重新安裝（UAC 提權執行 `install.ps1`，含 12-06 加上的滑鼠點選與授權檔），由 AI agent 以電腦操作工具在記事本（Windows 11 的分頁版）測試。按鍵與滑鼠都是 `SendInput` 注入的；要逐鍵送出才會經過 TSF，直接送 Unicode 字元會以 `VK_PACKET` 繞過輸入法（te.ime 還沒處理 `VK_PACKET`，見「分析」的之後項目）。

| 項目 | 結果 | 觀察 |
| --- | --- | --- |
| 安裝 | 已驗證 | 結束碼 0；x64、x86 註冊並加入鍵盤清單；`LICENSE`、`NOTICE`、`data/mcbopomofo/LICENSE.txt` 複製到安裝目錄 |
| 注音組字 | 已驗證 | 組字區顯示原始按鍵，藍框的讀音提示框在組字下方顯示讀音（`su` 顯示「ㄋㄧ」）；加聲調後轉成中文 |
| 詞庫轉換 | 已驗證 | `su3cl3` 轉成「你好」、`j4` 轉成「物」；Enter 送出的就是看到的文字 |
| 候選窗（鍵盤） | 已驗證（觀察欄寫「未測」的未驗證） | ↓ 在組字下方列出候選（「1. 你好」高亮、「2. 妳好」、「3. 好」、「4. 郝」…）；數字鍵選字、Esc 關閉、Enter 送出正常。↑↓←→ 移動高亮、Space 翻頁、深色主題、高對比、縮放未測 |
| 候選窗（滑鼠） | 已驗證 | 點「2. 妳好」：組字換成「妳好」、清單關閉、記事本保持焦點、組字不中斷；再打開清單時高亮在「妳好」（固定選字）。在一列按下、拖到清單外放開：不選字，清單仍開著 |
| 組字游標 | 已驗證（觀察欄寫「未測」的未驗證） | `su3cl3` 後按 ← 再打 `j4`，「物」插在「你」與「好」之間；接著按 ↓ 列出「好」的候選。游標移到組字最前面的情況未測 |
| 單按 Shift | 已驗證（觀察欄寫「未測」的未驗證） | 右 Shift：游標上方閃出「英」、工作列「中」變「英」，英文模式直接輸出 `abc`；再按一次切回「中」。左 Shift：連續切換正常。例外：Ctrl+N 開新分頁後第一次單按不切換，實際是新分頁的 te.ime 變成關閉（[ISSUE-0011](0011-shift-tap-lost-after-ctrl-n.md)）。Shift+字母、按住超過 250 ms、第二個 app 未測 |
| 工作列圖示 | 已驗證（觀察欄寫「未測」的未驗證） | 淺色工作列上顯示「中」／「英」並跟著切換；滑鼠移上去顯示「te.ime：智慧注音（按一下或單按 Shift 切換為英文）」。深色工作列未測 |
| 工作列左鍵 | 已驗證 | 點按鈕「中」變「英」，回記事本打 `d` 輸出英文；再點「英」變「中」，`j4` 轉成「物」 |
| 工作列右鍵 | 未驗證 | 電腦操作工具對工作列只允許左鍵 |
| 圖示留存 | 已驗證（觀察欄寫「未測」的未驗證） | 點桌面讓記事本失焦再點回來，按鈕仍在、顯示「中」；切到檔案總管、Edge 未測 |
| 失焦 | 已驗證 | 組字中（「物」）點桌面：送出一次，字元數與預期相同，沒有重複 |
| profile 圖示 | 已驗證（觀察欄寫「未測」的未驗證） | 工作列的鍵盤清單（點「繁體」指示器打開）裡，te.ime 顯示內嵌的「te」圖示；設定畫面未看 |
| 其餘項目 | 未驗證 | 輸入法關閉（Ctrl+Space）、不攔截的欄位、模式全域共用、數字鍵盤、組字中的快捷鍵、組字中按 `[`、32 位元 app、125%／150% 縮放、高對比、華碩對照 |

前兩輪失效的四項中，單按 Shift、左鍵、圖示留存這次都正常，右鍵沒有測。12-06 的假設中，「按鍵 sink 會收到 Shift 的按下與放開」在記事本成立；「外部關閉輸入法是原因」仍無法確認，因為這次沒有出現輸入法被關閉的狀態，也沒有測 Ctrl+Space。

## 處理紀錄

- 2026-12-05：建立。骨架建置、單元測試、`regsvr32` 註冊已驗證；實機打字未驗證。
- 2026-12-05：維護者實測失敗（見「現象」）。對照 SampleIME、新酷音、PIME 後整理原因與基礎功能清單（研究 10）；修正計畫待維護者確認後再動程式。
- 2026-12-05：維護者決定先補 Windows 前端。補上讀音提示框、組字底線、工作列中／英按鈕、切換通知、按鍵過濾、註冊類別與自動加入鍵盤清單（見「分析」）。clippy、單元測試、`build.ps1` 已驗證；重新安裝與實機打字未驗證。中文字與選字仍要等 M2。
- 2026-12-06：維護者第二輪實測（記事本）四項全部仍失效，沒有收集 log。依程式碼與文件修正輸入法關閉時的行為（[ADR-0009](../adr/0009-windows-closed-keyboard.md)）、放開事件、工作列按鈕的焦點同步與 sink、右鍵選單擁有者，並內嵌 profile 圖示、`install.ps1` 列出舊 DLL 的 app（見上一節）。建置、lint、單元測試與容器驗證已驗證；根因與行為修正未在實機確認，檢查清單已擴充。
- 2026-12-06：依維護者要求重新安裝（UAC 提權執行 `install.ps1`）：x64、x86 註冊成功並加入鍵盤清單，安裝後的 DLL 與 `build.ps1` 的產出雜湊相同（**已驗證**）。安裝程式列出幾個仍載入舊 DLL 的 app，要重開或登出後才會載入新版。檢查清單還沒重跑（**未驗證**）。同日之後的 `te-core` 改動（詞庫與轉換）不影響 Windows 前端的行為（前端沒有掛詞庫），所以沒有再安裝一次。
- 2026-12-06：Windows 前端掛上內建詞庫（[ADR-0013](../adr/0013-builtin-dictionary.md)），檢查清單加上「詞庫轉換」，「注音組字」改為預期轉成中文。clippy、測試、`build.ps1` 已驗證；`teime.dll` 增加約 5.8 MB。系統上安裝的仍是沒有詞庫的版本，要重新安裝才會看到轉換（**未驗證**）。
- 2026-12-06：核心加入組字游標與候選清單（[ADR-0014](../adr/0014-candidates-and-correction.md)），Windows 前端還不會顯示候選窗與組字游標：按 ↓ 會打開看不見的清單（之後數字鍵會選字，Esc 關閉）。實機測試詞庫轉換前，先完成 C ABI 與前端的候選窗。
- 2026-12-06：Windows 前端顯示候選窗與組字游標（讀音提示框的視窗也用來列候選，只能用鍵盤選字），檢查清單加上「候選窗」「組字游標」。fmt、clippy（x64、x86）、測試、`build.ps1` **已驗證**；沒有重新安裝，實機**未驗證**。
- 2026-12-06：候選窗加上滑鼠點選：在同一列按下並放開左鍵才選字（按下時擷取滑鼠），彈窗不會被啟用（`MA_NOACTIVATE`），選字後照鍵盤選字的路徑更新組字；點擊不在按鍵事件裡，應用程式多半不給同步 edit session，會改走非同步。`install.ps1` 也開始複製 `LICENSE`、`NOTICE` 與小麥注音授權。fmt、clippy（x64、x86）、測試、`build.ps1` **已驗證**；沒有重新安裝，滑鼠點選與 `install.ps1` 的新步驟**未驗證**（CI 的 Windows job 已加上檢查授權檔，尚未執行）。
- 2026-12-07：依維護者要求重新安裝，AI agent 以電腦操作工具在記事本跑檢查清單（見上一節）。注音組字、詞庫轉換、候選窗的滑鼠點選、工作列左鍵、失焦送出**已驗證**；候選窗的鍵盤操作、組字游標、左右 Shift、圖示留存、profile 圖示部分驗證。Ctrl+N 開新分頁後第一次單按 Shift 不切換，另開 [ISSUE-0011](0011-shift-tap-lost-after-ctrl-n.md)。右鍵選單、輸入法關閉、32 位元 app、第二個 app、縮放與高對比**未驗證**。push 後 CI（run 47672303127）的 Windows job 也確認安裝目錄有三個授權檔（**已驗證**）。
- 2026-12-07：ISSUE-0011 查明是記事本新分頁的執行緒啟動後鍵盤被關閉，前端改為在那條執行緒第一次取得文件焦點時重新開啟。fmt、clippy（x64、x86）、測試、`build.ps1` **已驗證**；還沒重新安裝，實機**未驗證**。重新安裝後要在記事本確認：新分頁直接打中文、Ctrl+Space 關閉後切換分頁不會被重新打開。
- 2026-12-07：重新安裝（UAC 由維護者同意）後在記事本實測，上一筆的兩項都**已驗證**（細節見 ISSUE-0011）。
- 2026-12-08：維護者回報組字中 Ctrl+A 後 Backspace 刪不掉（[ISSUE-0012](0012-ctrl-a-backspace-in-composition.md)）。前端加上 `ITfTextEditSink`：app 選了文字或游標移出組字時，組字照原樣結束。檢查清單加上「組字中全選後刪除」。實測要按兩次 Ctrl+A（記事本自己結束組字並吃掉按鍵），改為快捷鍵前先送出組字，「組字中的快捷鍵」一項跟著改。重新安裝後維護者在記事本確認一次 Ctrl+A 全選、Backspace 刪除（**已驗證**）；其他 app、滑鼠拖曳選取**未驗證**。
- 2026-12-08：核心加上中英判斷（[ADR-0017](../adr/0017-smart-english-detection.md)），檢查清單加上「中英混打」。重新安裝（UAC 由維護者同意，安裝的 DLL 與建置的雜湊相同）後維護者在新開的記事本照該項逐一打字，全部符合預期（**已驗證**）：`hello` 加 Space 送出英文、`su3cl3ok` 加 Space 是「你好ok 」、`1q` 是英文且 Backspace 回到「ㄅ」、`Hi`、`up` 是「因」、`don't`，一般中文照舊。其他 app 未驗證。
- 2026-12-08：核心改成中文後的 Space 留在組字區（[ADR-0018](../adr/0018-space-after-chinese.md)），「中英混打」一項加上 `su3` 加 Space 再打 `ok`。重新安裝（UAC 由維護者同意，安裝的 DLL 與建置的雜湊相同）後維護者在新開的記事本測試，全部符合預期（**已驗證**）：「你 ok 」、「你 好」、連續空白、游標在中間時插入、Backspace 刪空白，只有英文時照舊送出、候選窗的 Space 照舊翻頁、`su` 加 Space 照舊是一聲（細節見 [ISSUE-0013](0013-space-after-chinese.md)）。其他 app 未驗證。
- 2026-12-09：核心加上中文標點（[ADR-0020](../adr/0020-chinese-punctuation.md)），「組字中按 `[`」改成 `=`，檢查清單加上「中文標點」。重新安裝（UAC 由維護者同意，安裝的 x64、x86 DLL 與建置的雜湊相同）後維護者在新開的記事本逐項打字，全部符合預期（**已驗證**）：「你好，世界。」、沒有組字時直接送出「？！：」、「」『』（）～、字後的 `'` 是「、」、`ok` 後是「ok，」、`i'm` 與 `don't` 照舊是英文、`@` 照舊半形、Backspace 刪標點與游標處插入、英文模式是半形 `<[`、`3:30` 打成「3：30」（維護者可以接受）。ADR-0019 的切分沒有另外記錄結果；其他 app 未驗證。
- 2026-12-10：核心改了英文後接注音的三個行為（[ADR-0021](../adr/0021-zhuyin-after-english.md)）：智慧模式的 Shift+字母一律加入組字區（`Session1u/4` 打出「Session並」，`Hi` 加 Enter 只送出組字、不換行）、切分後的 Backspace 刪掉切下來的中文字（取代 ADR-0019 決策 4 的還原）、英文段結尾像音節時提示框顯示讀音。Windows 前端的程式沒有改：`Engine::wants_key` 跟著 `process_key`，所以會收下 Shift+字母。檢查清單加上「英文後接注音」一項，「中英混打」裡 Backspace 的預期改成刪掉中文字。Windows 實機打字**未驗證**：要重新建置、安裝後在記事本逐項打；ADR-0019 的切分本身也還沒有實機紀錄。
- 2026-12-10：同步 `origin/main`（`27dc61a`，含 beta.2）後重新建置安裝：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、`build.ps1`（x64、x86）通過，`install.ps1`（UAC 由維護者同意）安裝的 x64、x86 DLL 與建置的雜湊相同（**已驗證**）。維護者在新開的記事本照「英文後接注音」逐項打字，並補上 ADR-0019 的切分（「中英混打」裡的 `iphoneq9 5l4`、`2026su06`、`iphoneq9` 加 Space 後按 Backspace、`jpg`／`win10`／`normal`），全部符合預期（**已驗證**）：「Session並」、「session並」與 Backspace 後重打、提示框「ㄅㄧ」→「ㄅㄧㄥ」→消失、`Hi` 加 Enter 不換行與加 Space、`Hi` 後單按 Shift 組字保留、`gpt4` 誤切後的改法、「iphone拍照」、「2026年」。檔案總管、搜尋框、瀏覽器等仍載入舊 DLL，其他 app 未驗證。
- 2026-12-10：加上使用者設定（[ADR-0023](../adr/0023-user-settings.md)）：DLL 在取得焦點與啟用時重讀 `%APPDATA%\te.ime\settings.ini`，套用左右 Shift、按住門檻、Caps Lock、兩種標點、模式範圍（`app` 時用行程內的模式）、預設模式與字級；輸入指示器選單的「設定…」交給 `explorer.exe` 開啟新的設定程式 `te-settings.exe`（app container 裡停用）；`install.ps1` 安裝設定程式與開始功能表捷徑。檢查清單加上「設定」一項，「工作列右鍵」的選單改成「設定…」。`cargo clippy`、`cargo test`（DLL 30 個、設定程式 5 個）、`build.ps1`（x64、x86 與 `te-settings.exe`）、`package.ps1` 通過；設定程式把 `APPDATA` 指到暫存資料夾實際執行過（存檔、保留註解、app container 的讀取權限、重新載入、單一執行個體，**已驗證**）。`install.ps1` 要系統管理員權限，這次沒有安裝，安裝後的「設定」一項**未驗證**。
- 2026-12-10：DLL 加上 `ITfFnConfigure`（給 Windows「設定」app 輸入法的「選項」用）。直接載入 x64、x86 DLL，不論直接要 `ITfFnConfigure` 或先建立物件再查詢，`Show` 都由 `explorer.exe` 開啟設定程式（**已驗證**，見 devlog 2026-12-10 第十一、十二段）。以系統管理員執行 `install.ps1` 重新安裝兩次（UAC 由維護者同意），安裝的 DLL 與建置結果的雜湊相同，開始功能表捷徑「te.ime 設定」指向安裝的設定程式。實機（Windows 11 組建 26300）：設定 → 時間與語言 → 語言與地區 → 繁體中文（台灣）→ 語言選項 的鍵盤清單裡，te.ime 的「⋯」只有「移除」，微軟注音有「鍵盤選項」與「移除」（**失敗**）；關掉「設定」讓它載入新版 DLL 後重看，結果相同，而且「設定」與其他行程都沒有載入 te.ime 的 DLL，所以「設定」不是靠建立 `ITfFnConfigure` 決定。華碩注音、微軟注音與 PIME、Seto 都多註冊了 `GUID_TFCAT_TIPCAP_SECUREMODE`、`UIELEMENTENABLED`、`INPUTMODECOMPARTMENT`，te.ime 沒有；這是推測的差異，沒有實測，而且這三個類別分別宣告安全桌面、UI-less、輸入模式 compartment 的支援，不能只為了按鈕而註冊。檢查清單「設定」一項不列這條路徑。同一個畫面的鍵盤清單對微軟注音與 te.ime 都顯示同一個通用鍵盤圖示，不是各自的 profile 圖示。
- 2026-12-10：維護者實測工作列右鍵。第一次看到舊版的「設定（開發中）」：焦點在安裝前開啟的 app，那個行程載入的是舊版 DLL（explorer、Claude 桌面版等都是）。點進安裝後開啟的記事本再右鍵，選單是「智慧注音（勾選）、英文、設定…」（**已驗證**，選單內容）。選單由焦點所在 app 的 te.ime 提供，升級後要重開 app 才會換新版。在記事本點「設定…」開出設定視窗（**已驗證**）。「單按 Shift 切換中英」改成「只有右邊的 Shift」並按「確定」後，維護者第一次回報設定沒有生效；debug log 顯示記事本的 te.ime 直到下一次在那個執行緒啟用時才讀到新的設定檔，所以那次測試時 te.ime 不在記事本作用中，或是在安裝前開啟、仍是舊版 DLL 的 app 裡測（沒有查到 DLL 的錯誤）。之後在記事本單按左 Shift 不再切換、右 Shift 照常切換（**已驗證**，維護者實測；log 裡左 Shift 單按是 `kept the mode armed=true`，右 Shift 是 `mode changed by a key`）。開啟「Ctrl＋符號全形標點」後，記事本裡 Ctrl+`,` 打出「，」（**已驗證**，維護者實測；debug 等級不記一般按鍵，log 無法佐證）。字級：第一次回報正常時設定檔沒有存到 `font_scale`；重新在設定程式改成 150% 按「確定」後，設定檔是 `font_scale = 150`，記事本在存檔後一秒內記下 `settings loaded`，提示框、候選窗與切換通知變大（**已驗證**，維護者實測）。選擇模式、點選單外關閉，以及「設定」一項的其他內容還沒回報。
- 2026-12-11：加上使用者詞庫（[ADR-0025](../adr/0025-user-dictionary-and-learning.md)）：DLL 在每個行程第一次建立 text service 時從 `%APPDATA%\te.ime` 開啟使用者詞庫（app container 裡不存檔），選過的詞寫進 `learned\journal-<行程 ID>.txt`，取得焦點時重讀別的程式記的詞；第一次建立 `learned` 資料夾時替 app container 加上可繼承的讀取權限（權限程式碼移到 `src/acl.rs`，設定程式共用）。設定程式加上「記住在候選窗選過的詞」勾選框。檢查清單加上「記住選過的詞」一項。`cargo clippy`、`cargo test`（DLL 30 個、設定程式 5 個）、`build.ps1`（x64、x86 與 `te-settings.exe`）通過，新建的設定程式開啟後截圖確認新的一列排版正常（**已驗證**）；沒有重新安裝，實機打字**未驗證**。
- 2026-12-12：這台安裝的仍是 12-10 的建置（沒有使用者詞庫）。以 `c21e2d2` 跑 fmt、clippy、`cargo test --workspace`、`build.ps1` 後重新安裝（UAC 由維護者同意）：x64、x86 DLL 與 `te-settings.exe` 的雜湊和建置的相同，開始功能表的「te.ime 設定」捷徑以先存 ASCII 檔名再改名的方式建立（**已驗證**，這台是 code page 950）。explorer、瀏覽器、VS Code 等安裝前開啟的程式仍載入舊 DLL。「記住選過的詞」「設定」兩項的實機打字**未驗證**，等維護者在新開的記事本照檢查清單打。
- 2026-12-12（之後）：維護者在安裝後新開的記事本照「記住選過的詞」打字，回報「都ok」。對照 te.ime 資料夾：21:04:23 第一次學詞時建立 `learned`（`lock`、`reset` 的 `through` 是 0），`journal-<記事本的行程 ID>.txt` 依序是「妳」「你」「妳」（次數 1、1、2），所以選字後記得**已驗證**。檔案對照不到的部分**未驗證**：記事本仍是 21:04:14 啟動的同一個行程（沒有重開過），`settings.ini` 在 20:56 之後沒有存檔（沒有 `learning` 這一行），也沒有清除的紀錄；兩個 app、自訂詞、Store app 沒有痕跡。
- 2026-12-14：加上智慧模式標點的全形／半形、個別符號與切換快捷鍵（[ADR-0034](../adr/0034-punctuation-width.md)）：DLL 以新的全域 compartment 讓所有 app 共用目前的寬度，快捷鍵切換時在游標上方閃出「全形標點」／「半形標點」，工作列按鈕的選單加上「全形標點」；設定程式加上 14 個符號的核取方塊與快捷鍵下拉選單。檢查清單加上「全形／半形標點」一項。`cargo clippy`、`cargo test`（DLL 32 個、設定程式 8 個）、`build.ps1`（x64、x86 與 `te-settings.exe`）通過；設定程式把 `APPDATA` 指到暫存資料夾實際開啟並截圖，核取方塊與手寫的快捷鍵顯示正確（**已驗證**）。沒有重新安裝（`install.ps1` 要系統管理員權限），實機打字**未驗證**。
- 2026-12-14：加上就地加詞標記段的顯示（[ADR-0033](../adr/0033-context-override-and-decay-learning.md) 決策 3）：第二個 display attribute `GUID_DISPLAY_ATTRIBUTE_MARKED`（粗實線、`TF_ATTR_TARGET_CONVERTED`），`edit::show` 的參數收進 `edit::Preedit`；檢查清單加上「就地加詞的標記段」。Windows（MSVC）上的 `cargo fmt`、`clippy`、`cargo test --workspace`（te-windows 40 個）與 `build.ps1`（x64、x86 的 `teime.dll` 與 `te-settings.exe`）在 repo 外的暫存副本通過（**已驗證**）；`install.ps1` 後的實機打字**未驗證**。
- 2026-12-14（合併）：把 `main` 合併進 `feat/punctuation-width`：`tip.rs`、`guids.rs` 自動合併（兩個 display attribute 與全形標點的 compartment 互不重疊）。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（te-windows 41 個、te-capi 25 個）、`build.ps1`（x64、x86 的 `teime.dll` 與 `te-settings.exe`）通過（**已驗證**）；沒有重新安裝，實機打字**未驗證**。
- 2026-12-14（通知改單字）：macOS 實測時「全形標點」的通知被徽章切掉，維護者決定 Windows、macOS 的全形／半形通知都改成和「中」「英」一樣的單字「全」「半」（ADR-0034 決策 7），檢查清單同步改。Windows 的通知本來就依文字調整大小，改的是一致性。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、`build.ps1` 通過（**已驗證**）；沒有重新安裝，畫面**未驗證**。
- 2026-12-14（快捷鍵寫入設定）：維護者決定快捷鍵與選單切換全形／半形時也寫入設定檔（ADR-0034 決策 5 改寫）。DLL 不在 app container 裡時以核心的 `settings::save_value` 只寫 `chinese_punctuation` 一行（暫存檔先加上 app container 的讀取權限），寫成功後 compartment 的「設定」位元就是新值；設定程式按「套用」／「確定」時只寫入改過的設定（`settings::save_changes`），存檔後顯示檔案的內容。檢查清單的「全形／半形標點」加上寫入設定的項目。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（te-windows 41 個、設定程式 8 個、te-capi 26 個）、`build.ps1`（x64、x86 的 `teime.dll` 與 `te-settings.exe`）通過（**已驗證**）；沒有重新安裝，實機**未驗證**。
- 2026-12-14（全形／半形與標記段實測）：維護者安裝 `af6be71` 的建置後，由 AI agent 以電腦操作工具在新開的記事本照「全形／半形標點」與「就地加詞的標記段」測試，右鍵選單由維護者操作；每一步都對照 `settings.ini`。**已驗證**：快捷鍵選 Ctrl＋. 按「確定」只多一行 `punctuation_toggle_key = ctrl+.`；Ctrl+`.` 在游標上方閃出「半」「全」，半形時 Shift+`,` `.` `'` 是 `, . ;`，全形時 Shift+`,` 是「，」，`chinese_punctuation` 跟著變成 `off`／`on`、其他行不變；右 Shift 的組合鍵不會誤切中英；組字中按快捷鍵組字與讀音提示都保留；英文模式下不切換、不寫檔；右鍵選單的「全形標點」勾選跟著變，點它也能切換（維護者回報）；設定視窗開著時切回它，勾選跟著變；設定視窗有沒套用的「～」改動時用快捷鍵切換，再按「套用」，兩個改動都留著（全形、半形兩個方向各一次）；Microsoft Store 的搜尋框（`IsAppContainer` 是 1）按 Ctrl+`.` 閃出「半」、打 `,`，記事本跟著是半形，`settings.ini` 沒有變；`su3cl3` 後按 Shift+←，「好」是粗實線、「你」仍是點狀，再按擴大到「你好」，Shift+→ 縮回，Esc 只清除標記、組字還在，沒有產生 `user-phrases.txt`。檢查清單原本拿「設定」的搜尋框當 Store app 的例子是錯的：`SystemSettings.exe` 的 token 不是 app container（中完整性），在那裡按快捷鍵會寫入 `settings.ini`，符合 ADR-0034 決策 5；例子改成 Microsoft Store。另外發現設定視窗太高：96 dpi 下是 902 px，工作區 875 px 的螢幕上，底部的「確定」「取消」「套用」被工作列蓋住一半；視窗不能調整大小，也沒有捲軸，1080p 配 125% 縮放（工作區約 816 px）時估計整排都看不到（**未驗證**，沒有在那個設定下開過）。**未驗證**：Ctrl＋Shift＋. 與 Shift＋Space、重新開機後的寬度、Word／瀏覽器／Windows Terminal 的標記段、32 位元 app。
- 2026-12-14（設定視窗可捲動）：依維護者選擇修正設定視窗太高：設定放進可捲動的子視窗（`WS_EX_CONTROLPARENT`，Tab 與助記鍵照舊），視窗最高到所在螢幕的工作區（至少留 4 列），超出時出現捲軸、寬度加上捲軸寬；底部的「開啟設定檔／確定／取消／套用」固定在下方；Tab 或助記鍵移到看不到的控制項時自動捲過去；滾輪在內容、底部與關著的下拉選單上都捲動頁面（下拉選單不會因此換選項）。`cargo fmt`、`clippy -D warnings`、設定程式 9 個測試（新增視窗高度的計算）、`build.ps1` 通過；在這台 200% 縮放、工作區 1750 px（實體）的螢幕上以暫存的 `APPDATA`（另放 8 個測試資料包）開啟 `dist` 的 `te-settings.exe`：視窗高 1750 px 等於工作區，內容 2068 px、可視 1575 px；Tab 走到「開啟外掛資料夾」時捲到 421 並完整露出；捲到底是 493；滾輪送到內容、下拉選單、主視窗各捲 192 px，下拉選單的選取不變；三張截圖確認版面（**已驗證**）。沒有重新安裝；工作區夠高時不出現捲軸只由單元測試確認（**未驗證**畫面）。
- 2026-12-14（agy 評估後）：設定視窗只在 Tab、助記鍵等鍵盤操作改變焦點時自動捲動（滑鼠點只露出一半的項目時，原本頁面先捲走、這次點擊可能沒作用）；滾輪累積不到一格的轉動（精確式觸控板、無段滾輪）；拖到不同 DPI 的螢幕時以新螢幕的工作區算高度並重畫；按「套用」後重讀設定檔再顯示。DLL 的 `EnumDisplayAttributeInfo` 包進 `com::guard`。核心存檔只改有變的設定行，並以 `settings.lock` 讓同時存檔的程式輪流寫入（[ADR-0034](../adr/0034-punctuation-width.md) 決策 5）。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（設定程式 11 個、te-windows 41 個）、`build.ps1` 通過（**已驗證**）；沒有重新安裝，實機的點擊、觸控板、換螢幕**未驗證**。
- 2026-12-14（自訂按鍵）：`keymap.rs` 以延伸鍵旗標分辨左右 Ctrl、Alt，送出 F1–F24、Insert、Windows 鍵與 Caps Lock；`tip.rs` 讓 Ctrl 的按下與放開也進核心（單按左右 Ctrl 可以設成切換），放開時改變的標點寬度也通知。`cargo test`、`cargo clippy -D warnings`、`build.ps1`（x64、x86）通過（**已驗證**）；沒有安裝，檢查清單的「自訂按鍵」**未驗證**。
- 2026-12-14（候選窗與切換的選項）：候選窗的列前改用核心給的選字鍵（`CandidatePage::labels`）；`switch_notice = off` 時不閃「中」「英」「全」「半」；放開單按的 Shift 或 Ctrl 而切換了模式時也重畫組字（`mode_switch_composition = commit`、`clear` 會改組字）。`cargo test`、`cargo clippy -D warnings`、`build.ps1` 通過（**已驗證**）；檢查清單的「候選窗與切換的選項」**未驗證**。
- 2026-12-15（裸聲母加 Space）：核心改成讀音只有一個裸聲母就按 Space 時是英文（ADR-0019 決策 8，維護者決定），「中英混打」加上 `a` 加 Space；這一版還沒安裝，實機未驗證。
- 2026-12-15（設定視窗的分頁與錄製，ADR-0036 第二期）：設定程式改成五個分頁，加上按鍵列與錄製、提示列、重設、匯出匯入，檢查清單加上一列。單元測試、clippy、`build.ps1` 通過；以 PrintWindow 截圖確認 200% 縮放下五個分頁、提示列與按鍵列的檢查結果的版面（截圖時發現提示列在第一次排版時沒算進高度，已修正）。這一版還沒安裝，錄製、對話框與朗讀程式都是實機未驗證。
- 2026-12-15（英文候選，ADR-0038 第一部分）：核心的英文段按 ↓ 列出英文單字、不再切斷英文，前端只多掛上內建的候選詞表（`frontends/windows/src/tip.rs`），英文候選用原本的候選窗。檢查清單加上「英文候選」。`cargo test --workspace`、`cargo clippy -D warnings`、`build.ps1` 通過（**已驗證**）；這一版還沒安裝，實機**未驗證**。
- 2026-12-15（英文補全，ADR-0038 第二部分）：讀音提示框在讀音是空的時候顯示核心的補全（`frontends/windows/src/tip.rs`），Tab 照原本的按鍵轉換送進核心。檢查清單加上「英文補全」。`cargo test --workspace`、`cargo clippy -D warnings`、`build.ps1` 通過（**已驗證**）；還沒安裝，實機**未驗證**。
- 2026-12-17（注音鍵盤配置與標點風格，ADR-0037、ADR-0041）：`te-core` 實作 `zhuyin_layout`（`standard`、`eten41`、`ibm` 附字母聲調鍵保護、`custom:<名稱>`）、`punctuation_preset`（Windows 預設 `standard`、可選 `mac`）與 `punct.*`／`mod_punct.*`；設定視窗 `choices.rs` 加上 `ZhuyinLayout`、`PunctuationPreset`、「開啟鍵位資料夾(&J)」與 `alt+shift+h`，`window.rs` 動態重建標點核取方塊與 `open_subfolder`。`cargo clippy --workspace --all-targets -- -D warnings` 與 `te-windows-settings` 17 個單元測試（在 macOS）通過（**已驗證**）；Windows 實機建置（`build.ps1`、`#[cfg(windows)]` `window.rs`）與實機打字／操作**未驗證**。
- 2026-12-17（在 Windows 編譯）：`76a455f` 的設定視窗不能編譯（`KEYMAPS_DIR` 的匯入、只剩測試在用的 `List::entries`），已修正；`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（392 個）、`build.ps1` 通過（**已驗證**）。還沒安裝，注音配置、標點風格的實機打字與設定視窗操作**未驗證**。
- 2026-12-17（英文補全合併後的編譯）：英文補全移到 `feat/zhuyin-layouts-and-punctuation` 之後，`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（396 個）、`build.ps1` 通過（**已驗證**）；還沒安裝，實機打字**未驗證**。
- 2026-12-17（開發者 Code 模式與 App 清單管理，[ADR-0042](../adr/0042-code-mode.md)）：
  - `frontends/windows/src/langbar.rs`（`ID_CODE_MODE`、「Code 模式」與就地釘選／排除目前程式 `ID_CODE_APP_PIN`）、`tip.rs`（`GetModuleFileNameW(None, ...)` 取得宿主 `.exe` 名、`CODE_TRACKER`、`Command::ToggleCodeMode`/`PinCodeApp`、per-app `:smart`/`:english` 判斷、`code_mode_changed` 與「碼」／「常」通知）、`settings.rs`（AppContainer 外經 `save_code_app_rule` 更新規則並設權限）與 `settings/src/{choices.rs,dialogs.rs,code_apps.rs,window.rs}`（「管理 App 清單(&G)…」Modal 對話框：結構化清單、執行中視窗、`IFileOpenDialog` 選 `.exe`/`.lnk`、可展開內建清單檢視）已實作；`te-windows-settings` 單元測試在 macOS 通過（**已驗證**）。
  - Windows（MSVC）的 `cargo clippy`、`cargo test`、`build.ps1` 與註冊移除已由 CI `49990939782`（`core / windows-2025` 與 `windows / TSF DLL and settings`）與 `v0.1.0-beta.6` release workflow 通過（**已驗證**）；分行程架構下 `code_mode_entry = english` 與 per-app `:smart`/`:english` 在編輯器與非編輯器視窗間切換、工作列「Code 模式」與就地鎖定選單項目、「管理 App 清單…」對話框、Vim `Esc` 與 `CommitRaw`（`ctrl+shift+enter`）等實機打字與視窗操作仍**未驗證**。
- 2026-12-17（ADR-0038 第四期英文學習與設定視窗「詞庫與英文」分頁）：
  - `frontends/windows/settings/src/choices.rs` 於「詞庫與英文」分頁補齊全部 10 個英文與智慧判斷選項（含 `bare_initial`，助記鍵全頁不重複）；`te-windows-settings` 18 個單元測試與 `cargo clippy` 在 macOS 與 Linux 容器通過（**已驗證**）。
  - 本次改動後的 Windows MSVC 建置（`build.ps1`），以及英文學習詞／`user-english.txt`／`Shift+Delete` 忘詞／自動跳出候選／`english_select_append_space`／`english_in_english_mode`／`smart_english = off`／`bare_initial = zhuyin` 與設定視窗「詞庫與英文」操作皆**未驗證**。
- 2026-12-17（外掛管理 Phase 0 與英文資料包，[ADR-0043](../adr/0043-plugin-distribution-and-management.md)）：
  - `frontends/windows/settings/src/{choices.rs,dialogs.rs,window.rs}` 解除 `MAX_PLUGINS_SHOWN = 12` 硬上限，改為動態重建外掛列並顯示授權／作者／說明／首頁與每列「移除…」按鈕，外掛分頁新增「從資料夾安裝外掛(&I)…」（`IFileOpenDialog`＋`FOS_PICKFOLDERS`）與「重新整理(&R)」；`te-windows-settings` 單元測試、`cargo clippy`、`build.ps1` 與本機 `install.ps1`（`aba47a6`）通過（**已驗證**）。
  - 實機操作（資料夾選擇器、安裝／覆蓋／移除確認、超過 12 個外掛捲動、英文資料包實機打字）皆**未驗證**。
- 2026-12-17（`te-sync` Windows「設定同步…」Modal 對話框與選擇性同步）：
  - `frontends/windows/settings/src/{main.rs,choices.rs,window.rs,sync_client.rs,sync_dialog.rs}` 實作「外掛 → 設定同步…」Modal 對話框（背景執行緒＋`WM_APP + 1`、`ES_PASSWORD`、`dialogs::open_folder`、同步開關、6 項快速與進階 `local_settings`、排程開關／間隔與關閉後重讀設定）；`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（含 `te-windows-settings` 31 個）、`frontends/windows/build.ps1` 與暫存目錄解壓 `te-sync.exe` CLI E2E 通過（**已驗證**）。
  - 尚未重新安裝新版 `te-settings.exe`，Windows 桌面下實際點擊「設定同步…」對話框（資料夾與 `te-hub` 設定精靈、DPAPI 加密、`autostart` 工作排程、跨裝置同步與 Store App ACL 效果）皆**未驗證**。
- 2026-12-17（外掛目錄與線上安裝，[ADR-0043](../adr/0043-plugin-distribution-and-management.md) Phase 2–3）：
  - `te-plugin.exe`（`core/te-plugin`）隨 `build.ps1`、`install.ps1`、`package.ps1` 放在 `te-settings.exe` 旁；設定程式新增 `catalog_client.rs`、`catalog_dialog.rs` 與「瀏覽官方與已驗證外掛(&B)…」按鈕。依審查修正：訊息框開著時收到的背景結果改由計時器稍後處理，不再丟掉（丟掉會讓對話框一直忙碌、關不掉）、release 建置不讀 `TE_PLUGIN_BIN` 與 `TE_PLUGIN_*` 測試變數、第三方確認文字、下載與解壓改用私有暫存資料夾、安裝時比對版本、`te-plugin` 改用共用的 `src/acl.rs`。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（445 個，`te-plugin` 11 個）、`build.ps1` 通過；release 版 `te-plugin.exe` 設了 `TE_PLUGIN_ALLOW_HTTP_LOOPBACK=1` 仍拒絕 `http://`、忽略 `TE_PLUGIN_CATALOG_URL`、官方目錄回 404 時顯示說明（**已驗證**）。
  - 尚未重新安裝（本機安裝的仍是 `aba47a6`，沒有 `te-plugin.exe`）；對話框的實際操作、從目錄安裝後 Store App 讀得到外掛（ACL）皆**未驗證**。
- 2026-12-18（設定視窗的對話框，本機建置的 `te-settings.exe`，200% 縮放、單一螢幕）：
  - 以視窗訊息操作並截圖：「設定同步…」、「瀏覽官方與已驗證外掛…」、「管理 App 清單…」都開在設定視窗中央；「設定同步…」切換「共用資料夾」／「自架 hub」時，hub 密鑰欄與「瀏覽資料夾…」跟著變灰或啟用；外掛目錄讀到官方目錄的 2 個外掛（**已驗證**）。
  - 多螢幕、設定視窗靠近螢幕邊緣時的位置只有單元測試（**未驗證**畫面）。同日以 `install.ps1` 把 `b554c9c` 安裝到本機，安裝後的設定視窗再確認過「設定同步…」。
- 2026-12-18（同步與實機打字，安裝版 `b554c9c`，`te-sync` 是 beta.7 的發佈檔）：
  - 同步：同一台電腦上以兩組暫存資料夾模擬兩台裝置，資料夾與本機 `te-hub` 兩種方式都能建立與加入群組、合併設定與記住的詞、拒絕錯的密碼與 hub 密鑰；金鑰以 DPAPI 保存，狀態檔沒有密碼明文，遠端只有密文（32 項檢查，**已驗證**）。安裝版設定視窗的「設定同步…」從建立群組、立即同步、改同步項目到清除設定都正常（15 項檢查，**已驗證**）。
  - beta.7 的背景排程建立**失敗**；同日修正後已能建立，重新登入後的自動觸發**未驗證**，見 [ISSUE-0019](0019-windows-background-sync-schedule-denied.md)。兩台實際的裝置之間同步**未驗證**。
  - 小問題（未處理）：已設定的同步畫面裡，回報文字超過兩行時最後一行被切掉；「上次同步」帶著原始的 epoch 時間；「目前排程」把「未啟用」寫了兩次。
  - 記事本打字，以桌面自動操作逐鍵送出：注音組字與讀音提示、「你好」「這個」、候選窗打開與 Esc 關閉、`hello` 加 Space、「你好ok 」、「你好，世界。」、單按右 Shift 切換（`shift_toggle = right`，左 Shift 不切換）、組字中 Ctrl+A 後 Backspace、`appl` 的補全顯示、英文候選自動跳出，都符合預期（**已驗證**）。`english_popup_auto = on` 時的 Backspace 與英文後接注音不符預期，見 [ISSUE-0020](0020-english-popup-auto-backspace-and-digits.md)；Backspace、數字鍵與 Enter 都在同日修正，重新安裝後在記事本確認（**已驗證**）。
  - 檢查清單其餘項目（其他 app、32 位元 app、縮放、自訂按鍵、Code 模式、華碩對照等）這次沒有測。
- 2026-12-18（介面文字精簡）：設定程式、同步與外掛目錄對話框、工作列選單改成只放標籤（用語見 [ui-terms](../ui-terms.md)），上面「重現／驗證方式」已改用新的標籤。在 Windows 主機上 `cargo clippy`、`cargo test --workspace`（457 個）與 `build.ps1` 通過，設定資料夾指到暫存資料夾時截圖看過各分頁與對話框（**已驗證**）；安裝後的實機操作**未驗證**。上一則的同步畫面小問題：「上次同步」不再帶 epoch、「目前排程」那一行已刪除（**已驗證**，截圖）；回報文字變短，但一次更新很多檔案時仍可能超過兩行（**未處理**）。
- 2026-12-18（同步視窗的重試按鈕）：讀不到同步狀態時顯示「重新整理」，不必關掉視窗再開。以視窗訊息操作本機建置的 `te-settings.exe`（100% 縮放，設定與狀態指到暫存資料夾）：`sync.ini` 壞掉時顯示按鈕，再按仍失敗時按鈕還在，修好後進入設定畫面；已設定時讀取失敗保留原畫面（12 項檢查，**已驗證**）。同日安裝後對安裝版重跑，12 項全部通過（**已驗證**）。
- 2026-12-18（安裝版實測：介面文字精簡與重試按鈕，100% 縮放，`shift_toggle = right`、`english_popup_auto = on`）：
  - 設定視窗五個分頁的新文字沒有被切掉（**已驗證**）；確認視窗沒有逐一看。
  - 記事本，以桌面自動操作逐鍵送出：注音組字與讀音提示、「這個」「你好，世界。」、候選窗開啟與 Esc 關閉；英文候選自動跳出時 Backspace 一次刪一個字母、`hel` 加 Enter 送出 `hel`、`session1u/4` 是「session並」，按 ↓ 後才有編號與反白；`su3cl3ok` 加 Space；單按右 Shift 切換並顯示「英」「中」、左 Shift 不切換；Shift+← 的標記段與 Esc；← 後插字；Ctrl+Shift+Enter 送出 `su3`；組字中 Ctrl+A 後 Backspace；工作列圖示的提示文字與左鍵切換，都符合預期（**已驗證**）。
  - `1945` 加 Space 是「敗之」，是已知問題（[ISSUE-0017](0017-mixed-number-misconversion-and-escape.md)）。
  - 工作列右鍵選單的新文字、其他 app 與檢查清單其餘項目**未驗證**。
- 2026-12-19（安裝版 `bdae672`：轉換沿用上一次的結果與 ADR-0046，記事本，`shift_toggle = right`、`english_popup_auto = on`）：以 `SendInput` 逐鍵送出，打完存檔讀回。預期結果由暫時的模擬程式產生（內建詞庫、維護者的設定與學習詞，學習詞以唯讀開啟）。
  - 長組字 3 段（40 音節、40 音節加 ← 8 次後插字與 End 後 Backspace 3 次再打、100 音節）：安裝前的 `13cb709` 和安裝後的 `bdae672` 打出的文字逐字相同，也和預期相同（**已驗證**）。
  - [ADR-0046](../adr/0046-learned-words-after-english.md)：`excel` 後面選「做」之前，英文後、句首、中文後的 ㄗㄨㄛˋ 都是「作」；選了之後 `excel`、`win` 後面是「做」，句首與 `你` 後面仍是「作」；學習詞只多了 `做 ㄗㄨㄛˋ … <ENG>` 一行（**已驗證**）。
- 2026-12-20（安裝版 `338018b`：英文候選只挑出要列出的字，記事本，`english_popup_auto = on`）：以 `SendInput` 逐鍵送出（Shift 加第一個字母，讓它成為英文），打完存檔讀回；候選窗的標題就是當頁的候選，以它讀出每一頁。測試都沒有選字，學習紀錄沒有新增或變更。
  - `S`、`C`、`Wi`、`TH` 按 ↓ 後再按 ↓ 走過五頁：讀出的 45 個候選和預期逐字相同。預期是改之前的程式列出的清單（和新版逐行相同），維護者記住的英文詞（`session`、`commit`）依 ADR-0038 排在最前面。`Wi` 的前 45 個裡，`will`／`Will`、`wise`／`Wise` 都顯示成同一個寫法，所以有走到再挑一頁的分支（**已驗證**）。
  - 自動跳出的候選：`Str`、`Struct` 的第一頁和預期相同，Enter 送出打的 `Struct`（**已驗證**）。
  - 開候選、移動標記跨頁、Esc 關掉後 Enter；`Windows` 加 Backspace 3 次；`你App 好`：共 8 個案例，安裝前的 `bdae672` 和安裝後的 `338018b` 打出的文字逐字相同（**已驗證**）。
- 2026-12-20（安裝版：含數字的縮寫，[ADR-0047](../adr/0047-developer-abbreviations-with-digits.md)，程式和 `c3f947a` 相同，記事本）：以系統管理員執行 `install.ps1`（結束碼 0），安裝的 x64、x86 `teime.dll`、`te-settings.exe`、`te-plugin.exe` 和建置的雜湊相同（**已驗證**）。以 `SendInput` 逐鍵送出，打完存檔讀回；預期由暫時的模擬程式產生（內建詞庫、維護者的設定與資料的複本）。五個階段打出的文字都和預期逐字相同（**已驗證**）：
  - 沒裝資料包：`gpt4` 是「gp赤」，`su3gpt4cl3` 是「你gp赤好」，`su3cl3` 是「你好」，`jpg4` 是「jp事」（維護者學過的詞讓它不是內建資料的「jp是」）。
  - 裝了 `dev-terms`：`gpt4`、`gpt4o` 加 Space 送出英文與空白，`su3gpt4cl3` 是「你gpt4好」，`su3cl3`、`jpg4` 和沒裝時相同。`gpt` 按 ↓ 的第一頁是 `GPT`、`GPTs`、`GPT3`、`GPT4`、`GPT5`、`GPT4o`（讀候選窗的標題），按 4 送出 `GPT4`；測試期間 `learned` 資料夾沒有多出記事本的紀錄，選的縮寫沒有被記住。
  - `disabled_plugins = dev-terms`：`gpt4` 回到「gp赤」，`su3gpt4cl3` 是「你gp赤好」。
  - 不裝資料包、`user-english.txt` 只有一行 `GPT4`：`gpt4` 加 Space 送出 `gpt4` 與空白，`su3gpt4cl3` 是「你gpt4好」。
  - 裝了資料包、`code_mode_apps = notepad.exe`：`gpt4` 加 Space 送出 `gpt4` 與空白，`su3gpt4cl3` 是「你gpt4cl3」（Code 模式把含數字的識別字整段留成英文）。沒裝資料包的 Code 模式沒有實測。
  - 資料包是把 `plugins/dev-terms` 直接複製到 `%APPDATA%\te.ime\plugins`、停用與 Code 模式是直接改 `settings.ini`，設定視窗的「從資料夾安裝…」與停用的勾選**未驗證**。第一次送鍵時打出的是原始字母：這個登入工作階段作用中的輸入法是英文（美國），記事本沒有載入 te.ime；以 TSF 的 `ActivateProfile`（`TF_IPPMF_FORSESSION`）把工作階段切到 te.ime 後重跑，測完切回英文（美國）。測完 `%APPDATA%\te.ime` 的 28 個檔案和測前的雜湊清單完全相同。其他 app **未驗證**。
- 2026-12-20（遊戲模式的 Windows 階段，[ADR-0048](../adr/0048-game-mode-minecraft.md)，未安裝）：`tip.rs` 每個按鍵先把 `Gate` 是否 `Open` 交給引擎（`follow_text_field`），遊戲中所有按鍵交給引擎、第一次取得焦點不重新開啟輸入法；Java 版以 `std::env::args_os()` 在行程內比對；`langbar.rs` 加「遊戲模式」與就地加入／排除（`ID_GAME_MODE`、`ID_GAME_APP_PIN`）；設定程式「一般」分頁加「遊戲模式」區塊，應用程式清單沿用 `code_apps.rs`。
  - Windows（MSVC）的 `cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、`build.ps1`（x64、x86、設定程式）通過（**已驗證**）；新的單元測試 `grayed_pins_run_nothing`、`game_app_rows_and_rules_exclude_code_rules`。
  - 以建置的 `te-settings.exe` 截圖：「一般」分頁的「遊戲模式」區塊、「遊戲模式應用程式」對話框（使用、不使用、移除）、「內建清單…」的訊息框都正確顯示（**已驗證**）；沒有按確定或套用，設定檔沒有變。
  - 沒有安裝：維護者的 Minecraft（`javaw.exe`）正在執行並載入 te.ime。待測（**未驗證**）：記事本裡用選單或 `key.global.toggle_game_mode` 手動開遊戲模式後，切到沒有 context 的地方單按 Shift 不切換；選單的「在「X」使用遊戲模式」等三項寫進 `settings.ini`，並把同一個應用程式從 `code_mode_apps` 移除；設定視窗加入與存檔；遊戲內的部分在 [ISSUE-0021](0021-minecraft-shift-toggles-mode.md)。
- 2026-12-20（遊戲模式安裝後，`8beaee7`）：維護者關閉 Minecraft 後以提權的 `install.ps1` 安裝，兩個 DLL、`te-settings.exe`、`te-plugin.exe` 和 `dist/windows` 的 SHA-256 相同（**已驗證**）。測前備份 `%APPDATA%\te.ime` 並記下 28 個檔案的雜湊。
  - 設定視窗：「應用程式清單…」→ 輸入 `te-gametest.exe` → 加入 → 確定 → 主視窗確定，`settings.ini` 多了 `game_mode_apps = te-gametest.exe`（**已驗證**）。
  - 替身程式（WinForms 文字框）裡在打字時按 `key.global.toggle_game_mode`（Ctrl+Shift+F11）開、關遊戲模式，紀錄是 `game mode changed by a key -> true／false`，開著時遊戲中單按右 Shift 不切換、不重新開啟（**已驗證**）。先試的 Ctrl+Alt+G 被 Google 雲端硬碟的全域快捷鍵拿走，te.ime 收不到。遊戲內的其他結果記在 ISSUE-0021 與 ADR-0048。
  - 找到 [ISSUE-0022](0022-english-commit-key-lost-in-imm-apps.md)：`english_in_english_mode = on` 時，英文組字中按數字或空白，那個鍵在 IMM32 應用程式裡不見。
  - 測完把模式切回智慧注音、還原 `settings.ini`（雜湊和測前相同）；另一個不同的檔案是 Edge 在測試期間寫的學習紀錄，沒有動。作用中的輸入法仍是 te.ime。
  - 輸入法選單的「遊戲模式」與就地加入／排除、記事本裡手動開遊戲模式後切到沒有 context 的地方單按 Shift，仍**未驗證**。
- 2026-12-20（ADR-0048 的 26.3 路徑修改）：`tip.rs` 在文字欄位打開時讀執行緒的鍵盤狀態（`GetKeyboardState`），把觸發的放開與還按著的鍵交給核心；`ITfThreadMgrEventSink::OnSetFocus` 沒有焦點文件、`ITfKeyEventSink::OnSetFocus` 回到前景時沒有焦點文件、啟用時沒有焦點文件，三處在遊戲模式而且前景視窗屬於同一條執行緒時回報沒有文字欄位。
  - Windows（MSVC）的 clippy、`cargo test --workspace`（486 個）、`build.ps1`（x64、x86、設定程式、`te-plugin.exe`）通過；以提權的 `install.ps1` 安裝，四個檔案和 `dist/windows` 的 SHA-256 相同（**已驗證**）。
  - 替身程式兩條路徑的結果記在 ADR-0048 的「修改後的實測」（**已驗證**）。測完還原 `settings.ini`（雜湊和測前相同）與這個 shell 的 `LogLevel`；模式停在智慧注音，作用中的輸入法仍是 te.ime。
  - 記事本等一般應用程式不受影響（遊戲模式關閉時不讀鍵盤狀態、不看焦點文件），沒有另外實測。
- 2026-12-22（結束組字的空白、數字、符號，ISSUE-0022）：核心改成和前面的文字一起送出，Windows 前端沒有改，檢查清單加上一列。
  - clippy、`cargo test --workspace`（487 個）、`build.ps1` 通過；以 `install.ps1` 安裝（UAC 由維護者同意），四個檔案和 `dist/windows` 的 SHA-256 相同（**已驗證**）。
  - WinForms 文字框（IMM32）與記事本（TSF）各打 12 個案例，都沒有少字；安裝前的舊版在 WinForms 文字框 12 個案例有 11 個少字（**已驗證**）。`english_popup_auto = off`、Minecraft 的聊天、32 位元應用程式**未驗證**。
- 2026-12-22（組字中的快捷鍵，ISSUE-0022）：新增 `replay.rs`，IMM32 應用程式裡結束組字的快捷鍵與 Code 模式的括號排在文字後面補送。以測試程式載入開發版 DLL 實測，x64 與 x86 的 WinForms 文字框都正確，WPF 不受影響；以 `install.ps1` 安裝後（UAC 由維護者同意，四個檔案和建置的 SHA-256 相同），記事本、Edge、RichEdit 與 WinForms 文字框的組字中快捷鍵都正確（**已驗證**）。之後以遊戲附的 GLFW 與 Java 的 `JTextArea` 測過也正確，Word 的自動更正照樣觸發（**已驗證**）；SDL 3 的視窗原本誤排除，修正並安裝後也正確（**已驗證**）。真的 Minecraft 與 IntelliJ **未驗證**。
- 2026-12-22（v0.1.0-beta.10 的 Release 安裝檔）：下載 `.zip`、核對 `SHA256SUMS` 後以 `install.cmd` 安裝（UAC 由維護者同意），四個檔案和 `.zip` 裡的 SHA-256 相同（**已驗證**）。
  - 以測試程式送真的按鍵：WinForms 文字框 6 個、SDL 3.4.14 14 個、GLFW 3.4 11 個、Java 21 7 個、Code 模式 3 個案例都符合預期，測試前後的模式也正確（**已驗證**）。
  - 以暫存資料夾的設定操作同步視窗 14 項都通過（**已驗證**，同步外掛是同一份原始碼建置的 beta.9）。
  - 外掛目錄視窗改網址後不按「載入」直接安裝、真的 Minecraft 與 IntelliJ **未驗證**。瀏覽器下載時的 SmartScreen 警告沒有測到，這次是用 `gh` 下載。
- 2026-12-22（安裝版：記住的詞看左右文，[ADR-0049](../adr/0049-learned-words-in-context.md)）：以 `install.ps1` 安裝（四個檔案和建置的 SHA-256 相同），在 WinForms 文字框以 `SendInput` 打 14 句，改過的字都記得住、其他句子沒有被帶壞（**已驗證**，細節在 [ISSUE-0024](0024-one-choice-spoils-other-sentences.md)）。32 位元與 TSF 應用程式**未驗證**。
- 2026-12-22（忘詞與右邊不同的句子，[ADR-0050](../adr/0050-learned-words-when-the-next-differs.md)）：以 manifest 載入開發版 DLL，在 WinForms 文字框（x64）以 `SendInput` 打 18 句，全部和核心模擬相同；之後以 `install.ps1` 安裝 `50d7647`，四個檔案和建置的 SHA-256 相同（**已驗證**，細節在 [ISSUE-0024](0024-one-choice-spoils-other-sentences.md)）。安裝後的 DLL 沒有再打一次；32 位元與 TSF 應用程式**未驗證**。
- 2026-12-22（單按左、右 Shift 改給別的動作，[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md)）：以 `install.ps1` 安裝 `a759a9c`（UAC 由維護者同意），四個檔案和建置的 SHA-256 相同。以暫存資料夾的設定、`SendInput` 操作安裝後的設定視窗，再到 WinForms 的 `TextBox` 與 `RichTextBox`（x64）打字，都符合預期（**已驗證**）。
  - 預設時左、右 Shift 都切換中英。te.ime 是作用中的輸入法時，在設定視窗錄製單按左、右 Shift 都不會切換中英。
  - 把單按左 Shift 給「切換全形／半形」後，「切換中英」留下單按右 Shift：左 Shift 只切換全形／半形（Shift＋`,` 從「，」變成「,」），右 Shift 只切換中英，注音照常打字。兩列都按「還原」後回到「單按 Shift」與「無」，換成右 Shift 再做一次，結果相同。
  - 測試時要注意：DLL 以 `SHGetKnownFolderPath` 找設定資料夾，改測試行程的 `APPDATA` 只影響設定視窗，要連 `USERPROFILE` 一起改；測試視窗不要跑在 `powershell.exe` 裡，它在 Code 模式的內建清單，標點會照原樣輸入。
  - 實體鍵盤與 32 位元應用程式**未驗證**。
- 2026-12-22（錄製時按住按鍵）：在設定視窗錄製時按住 Enter，第一次自動重複就結束錄製，接著的重複按到訊息框或視窗的按鈕，會把整個設定視窗關掉（以隔離的桌面與模擬的按鍵訊息重現）。改成忽略按住時的重複訊號，錄到的鍵等放開才加入；錄製前就按著的鍵不算。
  - 同一套步驟比對修改前後的 `te-settings.exe`：按住 Enter、Esc、F9 與被拒絕或要確認的鍵都不再關掉視窗或按掉訊息框；按住 F9 時點「取消」不會加入，點別列的「錄製」照樣加入原本那一列（**已驗證**）。
  - fmt、clippy、`cargo test --workspace`（514 個）、`build.ps1`（x64、x86）通過（**已驗證**）。
  - 實體鍵盤、錄 Ctrl／Alt 組合鍵時的按住、等待放開時切到別的應用程式**未驗證**。
  - 以 `install.ps1` 安裝 `4329866`（UAC 由維護者同意），四個檔案和建置的 SHA-256 相同；安裝後的設定程式再跑一次按住 Enter 與按 Space 開始錄製的步驟，都正確（**已驗證**）。
- 2026-12-22（匯出匯入的文字移到核心，[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md) 決策 7）：設定程式的匯出範圍與匯入前的詢問改用核心的函式（`b056e2b`）。fmt、clippy、`cargo test --workspace`（517 個）、`build.ps1`（x64、x86）通過。
  - 修改前（`1d36b7f`）與修改後各建一份 `te-settings.exe`，在隔離的桌面與暫存設定資料夾以視窗訊息跑同一套 19 個操作，顯示的文字與寫入的檔案逐字相同（**已驗證**）。包括四種匯出範圍與取消、會改變的設定、略過的行、按鍵問題（系統保留、注意）、較新的格式、從 macOS 匯出的檔案、和目前相同、不是設定檔、超過 64 KiB。
  - 實體鍵盤滑鼠、匯入詢問裡的「衝突」與「不能用」兩種等級（只有單元測試）、有沒套用的改動時的匯出與匯入**未驗證**。沒有安裝。
- 2026-12-22（v0.1.0-beta.11 的 Release 安裝檔）：下載 `.zip`、核對 `SHA256SUMS` 後以 `install.cmd` 安裝（UAC 由維護者同意），四個檔案和 `.zip` 裡的 SHA-256 相同（**已驗證**）。以 `SendInput` 在自己的測試視窗打字，設定與記住的詞用暫存資料夾，維護者的資料沒有變：
  - `TextBox`（IMM32，x64）打 90 個案例，都正確（**已驗證**）：中英混打、標點、數字、中英切換、換欄位時送出、英文候選；ISSUE-0024 的句子（改一次、再打一次、換一個行程再打、忘詞、不該被影響的句子）；組字區加詞；自訂按鍵、Code 模式、選字鍵、倚天 41 等設定；從外掛目錄安裝的開發者縮寫。
  - 英文補全第一次在 Windows 實機打（**已驗證**）：`appl`、`becau`、`wedn`、`githu` 按 Tab，`hel` 按 →，`app` 沒有補全，「你because好」，關閉後 Tab 不做事。沒有核對提示框顯示的文字；`restau`、`english_min_chars` 與表單裡的 Tab **未驗證**。
  - 32 位元的 `TextBox` 與走 TSF 的 `RichTextBox`（x64）各打 57 個案例，包括倚天 41 與 IBM 的「你好」和 `smart`，都正確（**已驗證**）。`RichTextBox` 的「數字鍵盤 123、Enter」多一個換行，是多行文字框自己處理沒有組字時的 Enter，單行的案例不適用。
  - 安裝後的設定視窗（隔離的桌面、視窗訊息）：匯出與匯入 19 個操作和 `b056e2b` 的結果逐字相同；錄製按鍵 13 種情況（按住 Enter、空白鍵、F9、字母，以及取消、換列等）都符合預期（**已驗證**）。`te-plugin` 從官方目錄把 `dev-terms` 與 `sync` 裝到暫存資料夾也成功。
  - **未驗證**：實體鍵盤、真的應用程式（記事本、瀏覽器、Word、VS Code）、Minecraft、自訂注音鍵盤、從舊版的 `sync` 外掛更新。
- 2026-12-23（檢查更新，[ADR-0051](../adr/0051-automatic-updates.md) 第 1 期）：設定視窗的「一般」加上「更新」區塊。本機建置在隔離的桌面用替身的 `te-plugin` 看過檢查中、最新、有新版與失敗的畫面，Tab 走得到新出現的按鈕（**已驗證**）。安裝後的操作、NVDA／朗讀程式會不會唸出結果、按「開啟下載頁」開啟瀏覽器，以及 100%、125%、150% 縮放**未驗證**。
- 2026-12-23（設定視窗的版面與對話框，[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md) 決策 9）：本機建置在隔離的桌面，以暫存的設定資料夾與替身的 `te-sync`、`te-plugin` 操作並截圖（**已驗證**）：
  - 五個分頁的對齊、變灰的項目、「還原」的顯示與隱藏、自訂詞的錯誤行號；應用程式清單、外掛目錄、同步（尚未設定、已設定）三個對話框在 200% 的畫面，以及模擬 100%、150% 的畫面。
  - 只用鍵盤操作：底線快速鍵、輸入框的 Enter、Esc、移除最後一列後的焦點、關閉對話框與切回視窗後的焦點、執行中的焦點。
  - 同日以 `install.ps1` 安裝 `98a26e5` 的程式，裝好的設定視窗開得起來（**已驗證**）。
  - **未驗證**：安裝後的操作、按「開啟自訂詞檔」真的開啟記事本、按「設定說明」與 F1 真的開啟瀏覽器、高對比佈景主題的實際畫面、NVDA／朗讀程式、真的 100% 與 150% 縮放的螢幕。
- 2026-12-23（安裝後的 `30ec7fa`）：以 `SendInput` 在自己的測試視窗與另外開的 VS Code 打字，設定與記住的詞用暫存資料夾。
  - `TextBox`（IMM32）與 `RichEdit`（TSF）：x64 與 32 位元各 101 個案例都正確（**已驗證**），包括中英混打、標點、Code 模式，以及 [ISSUE-0024](0024-one-choice-spoils-other-sentences.md)、[ISSUE-0026](0026-code-mode-closing-pair.md)、[ISSUE-0027](0027-code-mode-symbol-keys-as-zhuyin.md) 的例子。其中 46 個在 `387b78c` 會得到不同的結果，用來確認測到的是新版。
  - VS Code 1.151.1：`editor.editContext` 開與關各 43 個案例都正確（**已驗證**）。
  - **未驗證**：實體鍵盤、記事本、瀏覽器、Word。
- 2026-12-23（ADR-0053 與 ISSUE-0028 的修改，**沒有安裝**）：測試視窗以隔離的方式直接載入 `dist/windows` 的 DLL（資訊清單裡的 COM 註冊），設定與記住的詞用暫存資料夾。
  - 上一項的 101 個案例在 x64 與 32 位元都再跑一次，全部正確（**已驗證**）。
  - 自訂英文詞 `standup` 的案例記在 [ISSUE-0028](0028-english-split-takes-a-longer-word.md)，故意出錯的案例記在 [ADR-0053](../adr/0053-crash-policy.md)（**已驗證**）。
  - **未驗證**：安裝後的版本、VS Code 與其他真的應用程式、實體鍵盤。
- 2026-12-23（ISSUE-0029 的修改）：和上一項相同的方式，先在測試視窗載入，再以 `install.ps1` 安裝。
  - Code 模式數字的 44 個案例與原本的 101 個案例，在 x64 與 32 位元都正確（**已驗證**）。
  - 安裝後四個檔案和測試過的建置 SHA-256 相同，x64 與 x86 的註冊指向新檔案，使用者資料沒有變；數字的 44 個案例以安裝後的版本再打一次，在 x64 與 32 位元都正確（**已驗證**）。
  - **未驗證**：VS Code 與其他真的應用程式、實體鍵盤。
- 2026-12-24（從設定視窗更新，[ADR-0051](../adr/0051-automatic-updates.md) 第 2 期）：先裝一份測試版，它只有版本（`0.1.0-beta.11`）、一次性的測試公鑰與本機的索引位址和這次的程式不同，再從裝好的設定視窗更新到這次的建置。按鈕以視窗訊息按下，兩次 UAC 由維護者同意。
  - 「檢查更新」顯示「有新版 0.1.0-beta.12」；按「下載並安裝」並同意 UAC，約 7 秒後顯示「已安裝 0.1.0-beta.12，重新開啟應用程式後生效」（**已驗證**）。
  - 更新後 9 個檔案都和建置的 SHA-256 相同，檔案權限沿用安裝資料夾，x64 與 x86 的註冊、鍵盤清單與開始功能表沒有變；使用者資料只多了 `updates.ini`，測試後已移除。安裝中的暫存資料夾沒有系統管理員權限時打不開，裝完後它與 `update.lock` 都不在（**已驗證**）。
  - 重新開啟的設定視窗是新的版本，切回前景時焦點在「檢查更新」。「發行版」顯示「這個版本還不能檢查更新」，因為還沒有發行版的公鑰（**已驗證**）。
  - 更新後以 `SendInput` 在測試視窗打字，設定用暫存資料夾：x64 與 32 位元的 `TextBox` 各 22 個案例、`RichEdit` 各 1 個都正確，載入的是新的 DLL（**已驗證**）。
  - 裝好的 `te-plugin` 從公開的開發版索引下載並驗證 `0.1.0-beta.12.dev.3`，沒有安裝（**已驗證**）。
  - 以系統管理員權限跑安裝步驟的 8 個測試；用替身的檔案確認新的 DLL 無法註冊時會換回原本的 DLL（**已驗證**）。
  - 設定視窗在隔離的桌面以替身操作（**已驗證**）：檢查、下載、安裝、安裝失敗與重試；關閉「更新來源」清單的 24 種操作，只有真的選了才改；進行中按 Enter 或底線快速鍵、切換分頁、錄製按鍵、縮小再還原，焦點與版面都正確。
  - CI run `51395422477`（`fca891d`）：在裝好的版本上以設定視窗給的環境變數執行 `install.ps1 -Update`，註冊還在，也沒有加回刪掉的捷徑。`te-settings.exe --apply-update` 遇到沒有簽章的 `update.ini` 時以結束碼 3 拒絕，裝好的檔案雜湊不變，暫存資料夾已清掉（**已驗證**）。
  - **未驗證**：從公開的索引實際更新（要等含有 `-Update` 的版本發佈之後）、在 UAC 按「否」、實機上安裝失敗的畫面、由另一個系統管理員帳號同意 UAC、開著智慧型應用程式控制、螢幕報讀、實體鍵盤。
- 2026-12-24（開發版 `0.1.0-beta.12.dev.4`）：從 GitHub 下載公開的 `.zip`，以 `install.ps1` 手動安裝在前一次的建置上面（UAC 由維護者同意）。
  - 安裝前，以裝好的 `te-plugin verify-update` 核對索引的簽章、大小與 SHA-256；安裝後 9 個檔案和 `.zip` 裡的相同，註冊、鍵盤清單、開始功能表捷徑與維護者的資料沒有變（**已驗證**）。
  - 以模擬按鍵在自己的測試視窗打字，設定用暫存資料夾：x64 與 32 位元的 `TextBox`、`RichTextBox` 共 46 個案例正確，載入的是 `Program Files` 裡的 DLL（**已驗證**）。
  - `te-plugin check-update` 讀得到公開的開發版索引，回報沒有更新的版本（**已驗證**）。從設定視窗更新到下一個開發版、實體鍵盤**未驗證**。
- 2026-12-24（開發版 `0.1.0-beta.12.dev.4` → `dev.5`）：從裝好的設定視窗、以公開的開發版索引更新。「更新來源」存在暫存資料夾，沒有動到維護者的設定。
  - 第一次 UAC 約兩分鐘沒有得到同意，視窗顯示「已取消」。裝好的檔案、註冊與資料都沒有變，沒有留下暫存資料夾，按鈕可以再按（**已驗證**）。
  - 第二次由維護者同意 UAC，約 8 秒後顯示「已安裝 0.1.0-beta.12.dev.5，重新開啟應用程式後生效」；重新開啟的設定視窗是 `dev.5`，再檢查顯示「已是最新版本」（**已驗證**）。
  - 更新後 9 個檔案和公開的 `.zip` 相同，檔案權限沿用安裝資料夾，註冊、鍵盤清單、開始功能表捷徑與維護者的資料沒有變，沒有留下暫存資料夾（**已驗證**）。
  - 以模擬按鍵在自己的測試視窗打字：x64 與 32 位元的 `TextBox`、`RichTextBox` 共 46 個案例正確，載入的是 `Program Files` 裡的 DLL（**已驗證**）。
  - **未驗證**：在 UAC 按「否」（這次是沒有回應）、實機上安裝失敗的畫面、由另一個系統管理員帳號同意 UAC、開著智慧型應用程式控制、螢幕報讀、實體鍵盤。
- 2026-12-24（內部出錯後的畫面，[ADR-0053](../adr/0053-crash-policy.md)，**沒有安裝**）：以 `3b90d22` 建置故意出錯的 DLL，在隔離的桌面由測試視窗直接載入，設定與記住的詞用暫存資料夾。Windows 11 26H2，x64 與 x86 的 `TextBox`（IMM32）、`RichEdit`（TSF）各 13 個案例，共 52 項都正確：44 項出錯，8 項是不出錯的基準（**已驗證**）。
  - 放開按鍵時出錯（6 種案例）：組字中、讀音提示框開著、候選窗開著、在已送出的文字中間組字、放開 Shift 切換模式之後，以及同一個引擎連續三次。點候選字時出錯（5 種案例）：選字之前、選好之後、在已送出的文字中間點選、選字成功後產生畫面時，以及同一個引擎連續三次。放開按鍵的 24 項裡，只有放開 Shift 的 4 項是核心真的有工作的情況，其他 20 項是在核心不做事的地方注入。
  - 出錯的每一項都核對：組字區消失、沒有殘字，先前送出的文字還在，之後照常打出「你好」。組字區是出錯後約 0.3 秒看一次的結果，放開 Shift 的約 1.6 秒。候選窗與讀音提示框已隱藏的有 28 項，其他 16 項出錯前就沒有開視窗。同一個引擎出錯三次後，按鍵直接輸入。紀錄只有 `panic at 檔案:行號`，沒有輸入內容。
  - 對照組：拿掉 `with_engine` 出錯後的重畫，放開按鍵與點候選字的 9 種案例共 36 項都失敗，留下殘字。另外兩種不靠這個重畫：選字成功後產生畫面時才出錯的，由 `render` 自己清掉，拿掉那一段後 4 項都失敗；放開 Shift 切換模式之後才出錯的，切換模式本來就會重畫，這 4 項在兩個對照組都通過。合計 44 項裡有 40 項會在對照組失敗。
  - 隔離的桌面收不到 TSF 的焦點事件，也不能訂閱全域的模式 compartment；所以測試程式自己通知 TSF 視窗有焦點，測試 DLL 忽略訂閱失敗的錯誤，設定用 `mode_scope = app`。這三點和一般使用不同，出錯處理的程式沒有因此改動。
  - 觀察到：`activate` 訂閱模式 compartment 失敗時，輸入法完全不啟動；訂閱標點 compartment 失敗只記警告。只在隔離的桌面看過。另開 [ISSUE-0032](0032-windows-shared-mode-refused.md)，同日修正。
  - **未驗證**：
    - 安裝後的版本、真的應用程式、實體鍵盤與滑鼠、輸入法關閉或唯讀欄位時放開按鍵出錯。
    - 應用程式拒絕同步編輯、更新改成排隊時，點候選字出錯（這次兩種文字框都接受同步編輯）。
    - 預設的 `mode_scope = global` 下，放開 Shift 切換模式時出錯。
    - 出錯後記住的詞不受影響，以及第三次之後重新啟動應用程式會恢復（ADR-0053 決策 2、6）。
    - 前端自己的程式出錯（這次只在核心注入）。
  - 不在這 52 項裡的另一個測試：從選單設定這個應用程式的 Code 模式或遊戲模式，套用設定那一步出錯時會留下殘字（**失敗**），見 [ISSUE-0031](0031-menu-action-after-panic.md)。
- 2026-12-24（選單與共用模式的修正：[ISSUE-0031](0031-menu-action-after-panic.md)、[ISSUE-0032](0032-windows-shared-mode-refused.md)、[ISSUE-0033](0033-windows-menu-stale-after-activation.md)，**沒有安裝**）：在隔離的桌面由測試視窗載入修正前後的 DLL，以模擬按鍵與選單操作，三項都符合預期（**已驗證**）。測過的案例與範圍寫在各個 issue。
  - 安裝後要測（**未驗證**）：
    - 組字中從工作列的選單選「在「X」一律開啟 Code 模式」與「在「X」使用遊戲模式」：沒有殘字，之後照常打字。
    - 切到遊戲模式清單裡的應用程式，不換視窗就打開選單：「遊戲模式」有打勾。
    - 在兩個應用程式之間單按 Shift 切換中英，模式照舊共用。
    - 實體鍵盤。
- 2026-12-25（選單的動作不再重讀使用者的詞，[ISSUE-0031](0031-menu-action-after-panic.md)，**沒有安裝**）：在隔離的桌面以模擬按鍵與選單操作，x64 與 x86 都符合預期（**已驗證**）。安裝後要測的項目和上一項相同，另加一項：組字中加入自訂詞或同步，再從工作列的選單設定規則，送出的字和畫面相同（**未驗證**）。
- 2026-12-25（安裝與更新的改動，[ADR-0051](../adr/0051-automatic-updates.md)；`dev.5` → 本機建置的 `81e605e` → 公開的 `dev.10`）：兩次 UAC 都由維護者同意。
  - 以新的 `install.ps1` 把 `dev.5` 換成本機的建置：9 個檔案都和建置的相同，x64 與 x86 的註冊正確。還在使用中的舊檔留在 `previous-*`，沒有系統管理員權限時打不開（**已驗證**）。
  - 維護者從設定視窗把「更新來源」改成「開發版」，再更新到 `dev.10`：9 個檔案都和公開的 `.zip` 相同，x64 與 x86 的註冊正確，沒有留下安裝用的暫存資料夾與 `update-error.txt`（**已驗證**）。
  - 更新後多了 `update-serials.ini` 與 `update.lock`，沒有系統管理員權限時讀不到內容；`update-serials.ini` 的大小和這次索引的序號相符（**已驗證**）。
  - 這次更新執行的是 `dev.10` 裡舊的 `install.ps1`。新的 `install.ps1 -Update` 這時只以替身測過，同日更新到 `dev.11` 時已驗證（見下一項）。
  - **未驗證**：實機上安裝失敗後恢復、拒絕比較舊的更新資訊，以及更新後打字。
- 2026-12-25（公開的 `dev.10` → `dev.11`，`c2d303a`）：維護者從設定視窗更新，這是新的 `install.ps1 -Update` 第一次用在真正的更新。
  - 9 個檔案都和公開的 `.zip` 相同，`.zip` 裡的 `install.ps1` 就是 `c2d303a` 的；檔案權限沿用安裝資料夾，x64 與 x86 的註冊正確，開始功能表捷徑沒有變（**已驗證**）。
  - 還在使用中的舊檔留在新的 `previous-*`，前一次更新留下的 `te-settings.exe.*.old` 已經清掉，沒有留下 `.new` 與安裝用的暫存資料夾（**已驗證**）。
  - 這次具有系統管理員權限的步驟是 `dev.10` 的舊程式，不會記下序號，所以 `update-serials.ini` 沒有變。新的步驟和新的指令稿一起執行，要從 `dev.11` 更新到下一版才測得到（**未驗證**）。
- 2026-12-25（Code 模式的規則與共用的模式，[ISSUE-0034](0034-code-mode-rule-and-shared-mode.md)，**沒有安裝**）：單元測試通過（**已驗證**）。安裝後要測（**未驗證**），先把「模式範圍」設成所有應用程式共用、Code 模式的「起始模式」設成英文：
  - 在 VS Code 單按 Shift 兩次，再從選單選「在「Code.exe」不開啟 Code 模式」：按鈕是「英」，和其他應用程式相同。
  - 接著選「在「Code.exe」一律開啟 Code 模式」，單按 Shift 變成「中」，再選「清除「Code.exe」的 Code 模式規則」：仍是「中」。
  - 從設定視窗改規則，回到 VS Code：結果和從選單改相同。
- 2026-12-25（「自動更新」，[ADR-0051](../adr/0051-automatic-updates.md) 第 3 期，**沒有安裝**）：
  - 測試版在看不見的桌面上：第一次打開時詢問一次；選「通知」後建立排程，重開時不再問並直接檢查一次；改成「自動下載」與「關閉」即時生效，「關閉」會刪除排程；直接關掉詢問的視窗視為「關閉」（**已驗證**）。
  - `te-settings.exe --background-update`：沒選過時不連網、不寫檔；選「通知」後以公開的開發版索引檢查一次，同一天不再連網（**已驗證**）。
  - 通知：開著勿擾時，系統立刻回報「逾時」，程式原本會跟著結束，已改成等到按下去或 4 小時後（**已驗證**：之後程式會等著）。
  - 安裝後要測（**未驗證**）：從裝好的設定視窗選「通知」，等排程自己執行；按下通知會開啟設定視窗；按通知中心裡的通知；計量付費的連線不下載；移除 te.ime 後，工作排程器的 `te.ime` 資料夾裡沒有 `update-*`（指令以測試用的排程確認過）。
- 2026-12-26（新版的程式被 Windows 擋下，[ADR-0051](../adr/0051-automatic-updates.md)，**沒有安裝**）：
  - 替身的安裝資料夾：新的 `te-settings.exe` 或 `te-plugin.exe` 不能執行時，舊檔回到原位，並傳回原因（**已驗證**）。
  - 在開著智慧型應用程式控制的電腦上要看（**未驗證**）：「有新版 X」後面有提醒；新版被擋下時顯示「無法更新：Windows does not run …」與 Windows 的說明，原本的版本照常能打字、能開設定視窗；沒有被擋時更新成功。
- 2026-12-26（「已安裝的應用程式」，[ADR-0056](../adr/0056-windows-installed-apps.md)，**沒有安裝**）：
  - 替身的安裝資料夾與登錄：更新後有名稱、版本、大小與移除的指令；安裝失敗時不寫入（**已驗證**）。
  - CI（`windows-2025`，不會出現「使用者帳戶控制」）：安裝後以登記的指令移除，登記、捷徑與輸入法的註冊都消失（**已驗證**）。
  - 安裝後要看（**未驗證**）：「設定 → 應用程式 → 已安裝的應用程式」有 te.ime，圖示、版本與大小正確；按「解除安裝」會出現「使用者帳戶控制」，同意後移除，清單裡不再有 te.ime，設定與記住的詞還在；在「使用者帳戶控制」按「否」時什麼都沒變。
- 2026-12-26（「中英之間加空白」，[ADR-0057](../adr/0057-space-between-chinese-and-english.md)，**沒有安裝**）：
  - 設定視窗的畫面（**已驗證**）：在「詞庫與英文」分頁的「智慧判斷」，可以勾選。
  - 安裝後要測（**未驗證**）：開啟後打 `su3iphoneq9 `，組字區顯示「你 iphone 拍」，Enter 送出相同的內容；游標移到英文前後時位置正確；用 Shift＋← 標記中文時，標記段不含空白；Backspace 刪掉英文時空白一起消失；關閉後和以前一樣。
- 2026-12-26（公開的 `dev.11` → `dev.43`，`828f0a2`）：維護者從設定視窗更新。
  - 11 個檔案（包含新的 `install.ps1` 與 `uninstall.cmd`）都和公開的 `.zip` 相同，x64 與 x86 的註冊正確，沒有留下 `update-error.txt`（**已驗證**）。
  - 「已安裝的應用程式」有這一版的登記，移除的指令指向安裝資料夾的 `uninstall.cmd`（**已驗證**，讀登錄）；在「設定」裡的外觀與實際移除**未驗證**。
  - 這次具有系統管理員權限的步驟是 `dev.11` 的程式，會記下序號：`update-serials.ini` 在這次更新時重寫，大小和這次索引的序號相符（**已驗證**）；內容沒有系統管理員權限時讀不到。
  - **未驗證**：更新後打字、「中英之間加空白」。
- 2026-12-26（「外掛」分頁的同步狀態，[ADR-0028](../adr/0028-sync-plugin.md)，**沒有安裝**）：
  - 在另一個桌面開啟本機建置的設定程式，設定與同步狀態在暫存資料夾，外掛是已安裝的 beta.13 的複本（**已驗證**）：沒有設定而排程開著時是「尚未設定」；設定後回到視窗變成「上次同步：剛剛」；4 天前、停用（沒有這一行）、重新啟用、同步設定檔損壞（「無法讀取同步狀態」）都符合預期。
  - **未驗證**：安裝後的畫面、開著視窗操作「設定同步…」之後這一行跟著變。
