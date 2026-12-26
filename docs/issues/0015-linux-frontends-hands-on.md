# ISSUE-0015: IBus、Fcitx5 前端的實機檢查

- 狀態：處理中
- 範圍：ibus, fcitx5
- 嚴重度：高
- 建立：2026-12-13
- 解決：—

## 現象

IBus 與 Fcitx5 前端從 M0 起只在容器與 CI 裡建置、安裝、跑煙霧測試（`scripts/linux-check.sh`），打字（2026-12-22 起）與設定視窗只在虛擬螢幕上操作過。已經發佈十個測試版（beta.1–beta.10），還沒有在任何 Linux 桌面上打過字。M1 的完成條件（[roadmap](../planning/roadmap.md)）要 Ubuntu GNOME Wayland＋IBus 與 KDE Plasma＋Fcitx5 實機打字。Windows 的同類檢查在 [ISSUE-0010](0010-windows-frontend-hands-on.md)，macOS 在 [ISSUE-0002](0002-macos-frontend-unverified.md) 與 [ISSUE-0008](0008-macos-keys-shortcuts-mode.md)。

## 重現／驗證方式

1. 安裝。
   - 發佈的套件（同時驗證安裝檔）：GitHub Release 的 `.deb`。IBus 是 `sudo apt install ./te-ime-ibus_<版本>_amd64.deb` 再 `ibus restart`；Fcitx5 是 `sudo apt install ./te-ime-fcitx5_<版本>_amd64.deb` 再 `fcitx5 -r -d`。
   - 從原始碼：`sudo sh scripts/linux-deps.sh`、`sh scripts/linux-package.sh`，再安裝 `dist/linux/` 的 `.deb`（[CONTRIBUTING](../../CONTRIBUTING.md)）。標「beta.4 沒有」的項目 beta.5 起都有；beta.5 之後才加的修正要用這個方式，或等下一個測試版。
2. 加入輸入法。
   - GNOME＋IBus：設定 → 鍵盤 → 輸入來源，加入中文（台灣）底下的「te.ime 注音」。用 Wayland 工作階段（`echo $XDG_SESSION_TYPE` 是 `wayland`）。
   - KDE＋Fcitx5：安裝 Fcitx5 與設定工具，以 `im-config -n fcitx5` 設為輸入法框架後登出再登入，在 Fcitx5 設定工具加入 te.ime。Wayland 上的設定見 Fcitx5 wiki 的 [Using Fcitx 5 on Wayland](https://fcitx-im.org/wiki/Using_Fcitx_5_on_Wayland)。
3. 出問題時照 [logging](../architecture/logging.md) 收 log：IBus 用 `journalctl --user -f TEIME_CATEGORY=te::engine`，Fcitx5 用 `fcitx5 -r --verbose=teime=5`。log 不含輸入的內容。
4. 每一項先在 GNOME 的「文字編輯器」（KDE 用 Kate）測；標 ★ 的再到 Firefox、終端機、LibreOffice Writer 各測一次。兩個框架的結果分開記。

| 項目 | 預期 |
| --- | --- |
| 安裝與圖示 | `apt` 自動裝上依賴（`ibus` 或 `fcitx5`、`libgtk-4-1`），沒有錯誤；輸入來源清單、Fcitx5 設定工具與面板上，有圖示的地方都是深色圓角方塊上的白色「te」 |
| 注音組字 ★ | `5k` 在組字區顯示原始按鍵（有底線），讀音提示顯示「ㄓㄜ」；`5k4` 轉成「這」、提示消失，Enter 送出 |
| 詞庫轉換 ★ | `su3cl3` 是「你好」、`5k4ek7` 是「這個」，Enter 送出的就是看到的文字；第一次打字沒有明顯停頓 |
| 候選窗 ★ | `su3cl3` 後按 ↓ 列出候選（1–9 編號）；↑↓←→ 移動反白、Space 翻頁、1–9 選字、Enter 選反白的、Esc 關閉；滑鼠點一列就選字。候選窗出現在文字旁邊，深色主題下看得清楚 |
| 組字游標 | `su3cl3` 後按 ←，游標移到「你」與「好」之間，再打 `ji3` 插在中間 |
| 就地加詞的標記段（[ADR-0033](../adr/0033-context-override-and-decay-learning.md) 決策 3；beta.4 沒有） | `su3cl3` 後按 Shift+←。IBus：提示框顯示「標記：好」；GNOME 的 Wayland 工作階段裡組字區照常是一條底線（GNOME Shell 不轉送組字的屬性），其他環境「好」是雙底線。Fcitx5：「好」反白、游標在「好」前面。再按 Shift+← 擴大到「你好」，Shift+→ 縮回；Esc 只清除標記、組字還在。標記時按 Enter 會把詞寫進 `user-phrases.txt` |
| 單按 Shift ★ | IBus：左右 Shift 單按都切換智慧注音／英文，組字保留；Shift＋字母不切換；按住超過 250 ms 不切換。Fcitx5：右 Shift 同上；左 Shift 照 Fcitx5 的預設測一次，記下是切換 te.ime 的模式，還是被 Fcitx5 拿去切換輸入法（[ISSUE-0004](0004-fcitx5-shift-trigger-conflict.md)），群組只有 te.ime 一個輸入法時再測一次 |
| 模式指示 | IBus：GNOME 頂列的輸入來源指示器顯示「中」／「英」並跟著切換，選單有「智慧注音」或「英文」（目前的模式）、「全形標點」、「Code 模式」與「設定…」，點模式那一項會切換。Fcitx5：托盤或面板顯示「中」／「英」，切換時文字旁短暫顯示新模式，Fcitx5 選單有模式（「智慧注音」或「英文」）、「全形標點」、「Code 模式」與「te.ime 設定…」，點模式那一項會切換 |
| 設定視窗（[ADR-0030](../adr/0030-linux-settings-window.md)） | 能開啟：IBus 從頂列選單的「設定…」，以及 GNOME「設定 → 鍵盤 → 輸入來源」裡 te.ime 注音那一列的選單；Fcitx5 從 Fcitx5 選單的「te.ime 設定…」，以及 Fcitx5 設定工具與 KDE 系統設定裡 te.ime 的「設定」按鈕（beta.4 沒有；Ubuntu 24.04 的設定工具是 5.1.4，會先開一個只有「te.ime 設定」一列的對話框，按那一列的按鈕才開；5.1.6 以後直接開）。視窗出現在最前面，再開啟一次只是把它帶到前面。「單按 Shift」改成「右 Shift」後切換視窗，左 Shift 不再切換；開 Ctrl＋符號全形標點後 Ctrl+`,` 打出「，」；「外掛」分頁的「開啟資料夾」用檔案管理員開啟 `plugins` 資料夾，「開啟設定檔」開啟 `~/.config/te.ime/settings.ini` |
| 記住選過的詞（[ADR-0025](../adr/0025-user-dictionary-and-learning.md)） | 打 `su3`、↓ 選「妳」、Enter；再打 `su3` 是「妳」，候選窗第一個是「妳」，`su3cl3` 仍是「你好」；切到另一個應用程式也是「妳」；`ibus restart` 或 `fcitx5 -r -d` 之後仍是「妳」；`~/.config/te.ime/learned` 有 `journal-<數字>.txt`。`user-phrases.txt` 寫入 `伊班<Tab>ㄧ ㄅㄢ` 存檔、切換視窗後，依序按 `u`、Space、`1`、`0`、Space 是「伊班」。設定視窗取消「記住選過的詞」後選字不再被記住；「清除記住的詞…」並切換視窗後，`su3` 回到「你」 |
| 模式範圍 | 預設（「所有應用程式共用」）：在文字編輯器切到英文，切到另一個應用程式也是英文。設定成「每個應用程式分開」後：Fcitx5 是每個應用程式分開，IBus 的選項寫成「每個輸入框分開」，是每個輸入框分開（IBus 不提供應用程式名稱） |
| Caps Lock | 預設（`upper`）：開著 Caps Lock，智慧注音照樣組注音、原始按鍵以大寫顯示（`5K`），英文打大寫；單按 Shift 照樣切換 |
| 數字鍵盤 | 一律輸出數字 |
| 組字中的常見快捷鍵 | Ctrl+C、Ctrl+Z 等先照原樣送出組字，再交給應用程式（和 Windows、macOS 相同，[ISSUE-0012](0012-ctrl-a-backspace-in-composition.md)；beta.10 以前是保留組字）；單按 Ctrl 不送出。組字或候選窗開著時按一次 Ctrl+A 就全選，再按 Backspace 全部刪掉 |
| 中英混打（[ADR-0017](../adr/0017-smart-english-detection.md)） ★ | `hello` 加 Space 送出 `hello` 與空白；`su3cl3ok` 加 Space 後組字是「你好ok 」；`iphoneq9 5l4` 是「iphone拍照」、`2026su06` 是「2026年」；Shift 開頭的 `Session1u/4` 是「Session並」，Backspace 刪掉「並」；`a` 加 Space 送出 `a` 與空白、`this is a book` 照樣打出來，`t` 加 Space 仍是「吃」（[ADR-0019](../adr/0019-split-english-before-zhuyin.md) 決策 8，2026-12-15） |
| 含數字的縮寫（[ADR-0047](../adr/0047-developer-abbreviations-with-digits.md)；beta.9 沒有） ★ | 沒裝資料包時 `gpt4` 是「gp赤」。設定視窗「外掛」分頁用「從資料夾安裝…」裝原始碼的 `plugins/dev-terms`，切換視窗後：`gpt4`、`gpt4o` 保持英文，加 Space 送出英文與空白；`su3gpt4cl3` 是「你gpt4好」；`su3cl3` 仍是「你好」；停用資料包、切換視窗後 `gpt4` 回到「gp赤」 |
| 中文標點（[ADR-0020](../adr/0020-chinese-punctuation.md)） | `su3cl3`、Shift+`,`、`g4ru,4`、Shift+`.`，Enter 後是「你好，世界。」；`[` `]` 是「」；英文的 Shift+`,` 是 `<` |
| 全形／半形標點（[ADR-0034](../adr/0034-punctuation-width.md)） | 設定視窗的「標點」分頁有 14 個符號的核取方塊與「全形／半形切換鍵」下拉選單（清單第一項是「無（預設）」）；取消勾選（ ）後 Shift+`9` `0` 打 `()`。切換鍵選 Ctrl＋. 後，智慧注音按 Ctrl+`.`：讀音提示的位置顯示「半形標點」到下一個按鍵為止，Shift+`,` `.` `'` 打 `, . ;`；再按一次是「全形標點」。英文時 Ctrl+`.` 交給應用程式；另一個應用程式也是同一個寬度。IBus 輸入來源選單、Fcitx5 選單的「全形標點」勾選跟著變，點它也能切換。切換鍵與選單切換後 `~/.config/te.ime/settings.ini` 的 `chinese_punctuation` 跟著變成 `off`／`on`；設定視窗開著時切回它，全形標點開關跟著變、捲動位置不變；用切換鍵切成半形後在設定視窗改另一個選項，`chinese_punctuation` 不被改回；登出再登入後寬度和設定檔一致 |
| 自訂按鍵（[ADR-0035](../adr/0035-keymap-actions-and-presets.md)；beta.6 起納入） | 在 `settings.ini` 寫入 `key.comp.commit = enter, insert`、`key.cand.next = j, down, right`、`key.global.toggle_mode = tap:ctrl_l`、`key.global.toggle_punctuation = f6`，切到別的視窗再切回來：`su3cl3` 按 Insert 送出「你好」；`su3` ↓ 後按 `j` 反白移到第二個、不打出 j；單按左 Ctrl 切換智慧注音／英文，右 Ctrl、單按 Shift、Ctrl+C、按住左 Ctrl 超過 250 ms 都不切換；智慧注音按 F6 切換寬度並在讀音提示的位置顯示「全形標點」／「半形標點」，英文時的 F6 交給應用程式。記下 GNOME、KDE 是否先把單按 Ctrl 或 F6 拿去用。刪掉這幾行後回到原本的按鍵 |
| 候選窗與切換的選項（[ADR-0035](../adr/0035-keymap-actions-and-presets.md) 決策 9；beta.6 起納入） | 在 `settings.ini` 寫入 `candidate_select_keys = asdf`、`cursor_after_choose = after_word`、`mode_switch_composition = commit`、`switch_notice = off`，切到別的視窗再切回來：`u4` ↓ 的候選窗每頁 4 列、標成 a s d f，按 `s` 選第二個；`su3cl3` 按 Home、↓、Enter 後游標在「你好」後面；`su3cl3` 後單按 Shift，「你好」送出、切到英文；Fcitx5 切換時不顯示輸入法名稱，切換全形／半形時讀音提示的位置沒有「全形標點」，頂列與狀態區照常變。刪掉這幾行後回到原本的行為 |
| 英文候選（[ADR-0038](../adr/0038-english-word-selection.md) 第一部分；beta.6 起納入） | 智慧注音：`iphone` 按 ↓ 只列「iPhone」，Enter 後組字是「iPhone」，再按 Space 送出 `iPhone` 與空白；`app` 按 ↓ 列出「app apple apply…」（`app` 反白），按 `2` 選「apple」；Shift＋`a` 再打 `pp` 按 ↓ 列出「App Apple Apply…」；`dont` 按 ↓ 只列「don't」；`cia` 按 ↓ 第一個是「CIA」（反白，後面接著 `ciabatta` 等比較長的字）；`jpg` 按 ↓ 沒有候選窗、組字不變，再打 `g4` 組字是 `jpgg4`（↓ 沒有切斷英文）；`su3app` ↓ 選「apple」再打 `cl3`，組字是「你apple好」；`su3app cl3` 按 ← 兩次再按 ↓ 列出 `app` 的英文候選，按 `2` 後是「你apple 好」。`settings.ini` 寫 `english_candidates = off` 時 `app` 按 ↓ 沒有候選窗、組字仍是 `app`；寫 `english_case_variants = all` 時 `hello` 按 ↓ 列出「hello hellos Hello HELLO」 |
| 英文補全（[ADR-0038](../adr/0038-english-word-selection.md) 第二部分；beta.6 起納入） | 智慧注音：打 `appl`，讀音提示的位置顯示「apple」，按 Tab 後組字是 `apple`、提示消失；打 `becau` 顯示「because」；`wedn` 顯示「Wednesday」；`githu` 顯示「GitHub」；打 `hel` 顯示「held」，按 → 後組字是 `held`；打 `app` 不顯示補全，按 Tab 組字不變；打 `su3becau` 按 Tab 再打 `cl3`，組字是「你because好」；打 `restau` 時讀音提示是「ㄇㄧ」，不顯示補全（有讀音時不顯示）；沒有組字時，表單裡的 Tab 照常移到下一欄。`settings.ini` 寫 `english_autocomplete = off` 時 `appl` 不顯示補全、Tab 不做事；寫 `english_min_chars = 5` 時 `appl` 不顯示、`becau` 顯示「because」 |
| 設定視窗的分頁（[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md) 第二期；beta.6 起納入） | 左側清單有「一般」「按鍵」「標點」「詞庫與英文」「外掛」，點了換頁，鍵盤也能在清單與頁面之間移動；切回視窗時停在原本的分頁。「按鍵」列出每個動作的鍵（「Shift＋Space」這種寫法），全域的「切換中英」標出 Fcitx5 左 Shift 的「系統保留」（設定視窗分不出框架，IBus 下也列）；在設定檔寫 `key.comp.cancel = enter` 後切回視窗，那一列下面出現「衝突　Enter：…」。「全形／半形切換鍵」的選單是「Ctrl＋.」這種寫法。在設定檔加一行 `foo = 1`，切回視窗後上方出現「設定檔有 1 處無效」，「查看…」列出行號，「開啟設定檔」開啟它。「重設按鍵…」確認後 `key.` 開頭的行變成註解、其他行不變；「全部重設…」確認後同一個資料夾有 `settings.ini.bak`、設定都是預設值。Orca 讀得出分頁名稱與按鍵列 |
| 在設定視窗改按鍵（[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md) 第三期；beta.10 沒有） | te.ime 是目前的輸入法時開設定視窗的「按鍵」：「送出」錄 F8、「切換中英」錄單按右 Ctrl，錄製時沒有組字、中／英不變；切到文字編輯器，`su3` 按 F8 送出「你」，單按右 Ctrl 切換中英。「切換全形／半形」錄單按左 Shift 會先問，加入後「切換中英」留下單按右 Shift。按住 Enter 錄製，放開後才出現詢問，不會自己按掉。「取消」、點別處、換頁、切到別的視窗都停止錄製。「其他…」移除一個鍵、「還原」回到預設的鍵。改過「切換中英」後，「一般」的「單按 Shift」不能選。記下桌面先拿走、錄不到的鍵（例如 Super 的組合），以及 Orca 讀不讀得出「按下按鍵…」與「其他…」的項目 |
| 匯出與匯入設定（[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md) 決策 7；beta.10 沒有） | te.ime 是目前的輸入法時開設定視窗的「一般」，捲到最下面按「匯出…」，選「按鍵與標點」後在檔名欄用注音打「備份」：組字區與候選窗正常，存檔後顯示「已匯出」，檔案第三行是 `# sections: keys, punctuation`。改「預設模式」與一個按鍵，匯出全部設定，按「全部重設…」還原，再按「匯入…」選剛才的檔案：列出會改變的設定，按「匯入」後設定視窗與打字都回到重設前的樣子。桌面的檔案視窗（GNOME 與 KDE 的 portal）標題、「匯出」與「開啟」按鈕、檔名與篩選正常，取消時沒有訊息。只用鍵盤也能做完，Orca 讀得出「匯出設定」的選項與匯入前的詢問 |
| 檢查更新（[ADR-0051](../adr/0051-automatic-updates.md) 第 1 期；beta.12 沒有） | 設定視窗「一般」的「更新」顯示目前的版本；按「檢查更新」後出現「檢查中…」與結果，斷線時說明原因。有新版時「開啟下載頁」以預設的瀏覽器開啟 GitHub 的發佈頁。只用鍵盤也能操作，檢查後焦點回到按鈕，Orca 會唸出結果。「開啟設定檔」在同一頁最下面，仍然能開啟檔案 |
| 失焦、點擊、切換輸入法 ★ | 組字中點別的視窗、點文字的別處、切換輸入法：看到什麼送什麼、只送一次（[ISSUE-0005](0005-focus-out-commit-policy.md)） |
| 密碼框 | 記下實際行為：瀏覽器與 GTK 的密碼框裡按鍵是否直接進應用程式、單按 Shift 是否仍切換 |

## 分析

- 容器只能驗證建置、安裝的檔案與設定視窗本身；按鍵怎麼送到引擎、面板畫在哪裡、Wayland 與各工具包的行為，都只有在桌面上才看得到。
- 已知的風險：Fcitx5 預設把左 Shift 當成暫時切換輸入法的熱鍵（ISSUE-0004，已讀原始碼確認）；IBus 沒有按鍵時間，單按 Shift 的時間在收到時才記（`frontends/ibus/src/engine.c`）。
- 這份清單的結果也用來確認 TODO 的 M1 項目：Ubuntu GNOME Wayland＋IBus、KDE Plasma＋Fcitx5 實機打字，以及各測試版的「在 Ubuntu 上安裝」。

## 處理紀錄

- 2026-12-13：建立。以 ISSUE-0010 的檢查清單為底，換成 IBus、Fcitx5 的入口與行為；Fcitx5 設定工具的「設定」按鈕同日加上（ADR-0030 決策 4），beta.4 沒有。
- 2026-12-14：檢查清單加上「全形／半形標點」（[ADR-0034](../adr/0034-punctuation-width.md)）。容器裡建置、ctest（`settings-choices` 含快捷鍵清單與符號）、安裝與煙霧測試通過，設定視窗在 Xvfb 下截圖確認「標點」區的版面（**已驗證**）；桌面上的按鍵與選單**未驗證**。
- 2026-12-14：檢查清單加上「就地加詞的標記段」（[ADR-0033](../adr/0033-context-override-and-decay-learning.md) 決策 3）。容器裡建置、ctest、安裝與煙霧測試通過（**已驗證**）；桌面上的顯示**未驗證**。
- 2026-12-14（合併）：把 `main` 合併進 `feat/punctuation-width` 後，IBus 的標點通知改用 `hint_shown`（原本的 `reading_shown` 已被改名），提示框正在顯示讀音或「標記：<詞>」時不顯示通知。Windows 的 Docker 起不來，改在 Mac 的 `3e880fb` worktree 跑 `docker compose run --rm linux`：`==> OK`，`engine.c`、`teime.cpp` 等重新編譯沒有警告，`cbindgen --verify`、ctest 2 個、煙霧測試 5 個通過（**已驗證**）；桌面上的顯示**未驗證**。
- 2026-12-14（快捷鍵寫入設定）：快捷鍵與選單切換全形／半形時由 C ABI 寫入設定檔的 `chinese_punctuation`，IBus、Fcitx5 的程式沒有改；GTK 設定視窗在視窗變成作用中時重讀設定檔，就地更新開關、下拉選單與勾選框（不重建頁面，捲動位置不變），更新時不再存檔。檢查清單的「全形／半形標點」加上寫入設定的項目。這台 Windows 的 Docker 無法啟動新容器，容器裡的建置與測試**未驗證**（交給 Mac 的容器）；桌面上**未驗證**。
- 2026-12-14（容器驗證）：Mac 的容器在 `af6be71` 跑 `docker compose run --rm linux`：`==> OK`，`window.c`、`engine.c`、`main.c`、`teime.cpp` 重新編譯沒有警告，ctest 2 個、staged install 與煙霧測試 5 個通過（**已驗證**）；GTK 設定視窗的重讀在桌面上**未驗證**。
- 2026-12-14（agy 評估後）：GTK 設定視窗變成作用中時，選項沒變的下拉選單不再換掉 model，只在選取不同時改選取，避免點非作用中視窗的下拉選單時那一下被打斷（評估指出的風險，實際會不會打斷**未驗證**）。存檔只改有變的設定行、`settings.lock` 讓同時存檔的程式輪流寫入（核心，[ADR-0034](../adr/0034-punctuation-width.md) 決策 5），Rust 測試在 Windows 通過，`docker compose run --rm linux` 的 `==> OK`（`window.c` 重新編譯沒有警告、ctest 2 個、煙霧測試 5 個）（**已驗證**）；桌面上**未驗證**。
- 2026-12-14（自訂按鍵）：IBus、Fcitx5 送出 Insert、F1–F24、左右 Ctrl／Alt／Super 與 Caps Lock（Meta、Hyper、ISO Level 3／5 等照舊是其他修飾鍵）；放開修飾鍵時本來就會更新模式與標點寬度。`docker compose run --rm linux` 最後是 `==> OK`、log 沒有警告（**已驗證**）；檢查清單的「自訂按鍵」在桌面上**未驗證**。
- 2026-12-14（候選窗與切換的選項）：IBus 的候選標籤、Fcitx5 的 selection key 改用 `te_engine_candidate_label`；`te_engine_switch_notice` 關掉時不顯示「全形標點」／「半形標點」與 Fcitx5 的輸入法名稱；放開按鍵而切換了模式時也同步組字。`docker compose run --rm linux` 最後是 `==> OK`、`engine.c` 與 `teime.cpp` 重新編譯沒有警告（**已驗證**）；檢查清單的「候選窗與切換的選項」在桌面上**未驗證**。
- 2026-12-15（裸聲母加 Space）：核心改成讀音只有一個裸聲母就按 Space 時是英文（ADR-0019 決策 8，維護者決定），「中英混打」加上 `a` 加 Space；這一版還沒安裝，實機未驗證。
- 2026-12-15（設定視窗的分頁，ADR-0036 第二期）：GTK 設定視窗改成 `GtkStack` 加側欄的五個分頁；加上候選窗與切換的 5 個選項、按鍵的風格；按鍵頁列出每個動作的鍵（核心的 `te_settings_editor_key_label`）與檢查結果；設定問題的提示列與「查看…」、「只重設按鍵…」「全部重設…」的確認；標點快捷鍵的名稱改用核心的。`docker compose run --rm linux` 最後是 `==> OK`、ctest 通過、沒有編譯警告；在容器的 Xvfb 下截圖看過五個分頁、提示列與「查看…」的對話框、按鍵列的衝突與系統保留；「只重設按鍵…」之後 `key.comp.cancel` 變成註解、手寫的註解與 `font_scale = 999` 還在，「全部重設…」之後有 `settings.ini.bak`、提示列消失（**已驗證**，容器）。桌面上（IBus、Fcitx5、鍵盤操作、Orca）**未驗證**，項目加在上表的「設定視窗的分頁」。
- 2026-12-15（英文候選，ADR-0038 第一部分）：核心的英文段按 ↓ 列出英文單字、不再切斷英文，前端只多掛上內建的候選詞表（C ABI 的 `te_engine_new`，IBus、Fcitx5 的程式沒有改），英文候選用原本的候選窗。檢查清單加上「英文候選」。這一版還沒安裝，實機**未驗證**。
- 2026-12-15（英文補全，ADR-0038 第二部分）：IBus 的 auxiliary text、Fcitx5 的 `setAuxUp` 在讀音是空的時候顯示 `te_engine_completion`（`frontends/ibus/src/engine.c`、`frontends/fcitx5/src/teime.cpp`），Tab 照原本的按鍵轉換送進核心。檢查清單加上「英文補全」。這台 Windows 的 Docker 卡住，IBus／Fcitx5 還沒編譯，**未驗證**；實機**未驗證**。
- 2026-12-17（注音鍵盤配置與標點風格，ADR-0037、ADR-0041）：核心實作 `zhuyin_layout`（`standard`、`eten41`、`ibm` 附字母聲調鍵保護、`custom:<名稱>`）、`punctuation_preset`（Linux 預設 `standard`、可選 `mac`）與 `punct.*`／`mod_punct.*`；GTK 設定視窗於「按鍵與快捷鍵」新增注音配置與「打開鍵位資料夾」、「標點」新增標點風格、動態重建符號核取方塊與 `alt+shift+h` 下拉選項。容器建置與 `choices_test` 驗證狀態見今日 devlog；桌面與 IBus／Fcitx5 實機打字與設定視窗操作**未驗證**。
- 2026-12-17（英文補全合併後的容器驗證）：`docker compose run --rm linux` 最後是 `==> OK`，包括 `cbindgen --verify`、IBus 與 Fcitx5 的編譯、ctest 2/2（**已驗證**，容器）；桌面與實機打字**未驗證**。
- 2026-12-17（開發者 Code 模式與 App 清單管理，[ADR-0042](../adr/0042-code-mode.md)）：
  - IBus（`te_ibus_engine_constructor` 強制設定 `has-focus-id = TRUE` 並經 `focus_in_id`、`IBUS_INPUT_PURPOSE_TERMINAL` 回報，`code-mode` 與就地鎖定／排除目前程式 `code-app-pin` 屬性）、Fcitx5（`ic_->program()`、`codeModeAction_`、就地鎖定 `codeAppPinAction_`、`[Code]` 狀態與通知）與 Linux GTK 4 設定視窗「Code 模式（開發者）」分頁（結構化規則清單、已安裝 `GAppInfo` 與 `GtkFileDialog` 選擇器、手動規則框、可展開內建 IDE 清單及 Flatpak／Wayland 提示）已實作。
  - 桌面環境下實機驗證：`focus_in_id` 在 Wayland／X11（VS Code、GNOME Terminal／Console、Kate）能否取得正確 client 名或 Terminal content type、選單「Code 模式」與就地鎖定／排除項目、Vim `Esc` 與 `CommitRaw`（`ctrl+shift+enter`）、GTK 設定視窗規則切換與 `GAppInfo`／`GtkFileDialog` 操作均**未驗證**。
- 2026-12-17（ADR-0038 第四期英文學習與 GTK 4「詞庫與英文」分頁）：
  - `frontends/linux/settings/choices.c` 於「詞庫與英文」分頁補齊全部 10 個英文與智慧判斷選項（含 `bare_initial`）。`docker compose run --rm linux`（含 `cbindgen --verify`、IBus／Fcitx5／GTK 4 建置、`ctest` 2/2 含 `settings-choices` 驗證新選項列、安裝與煙霧測試 `==> OK`）通過（**已驗證**，容器）。
  - 桌面環境下的英文學習詞／`user-english.txt`／`Shift+Delete` 忘詞／自動跳出候選／`english_select_append_space`／`english_in_english_mode`／`smart_english = off`／`bare_initial = zhuyin` 與 GTK 4 設定視窗「詞庫與英文」操作皆**未驗證**。
- 2026-12-17（外掛管理 Phase 0 與英文資料包，[ADR-0043](../adr/0043-plugin-distribution-and-management.md)）：
  - `frontends/linux/settings/{choices.h,choices.c,choices_test.c,window.c}` 改為動態重建外掛清單，顯示授權／作者／說明／首頁，新增「從資料夾安裝外掛…」（`gtk_file_dialog_select_folder`）、「重新整理」與「移除…」。`docker compose run --rm linux`（含 `cbindgen --verify`、GTK 4／IBus／Fcitx5 零警告編譯、`ctest` 2/2 含 `te_plugin_subtitle` 測試、`==> OK`）通過（**已驗證**，容器）。
  - 桌面環境下的外掛安裝／覆蓋／移除對話框與英文詞表資料包實機打字皆**未驗證**。
- 2026-12-17（`te-sync` Linux GTK 4「設定同步…」Modal 對話框與選擇性同步）：
  - 新增 `frontends/linux/settings/{sync_model.h,sync_model.c,sync_dialog.h,sync_dialog.c}` 並整合至 `CMakeLists.txt`、`window.c`（`sync` 外掛列「設定同步…」按鈕與關閉重讀設定）與 `choices_test.c`；`docker compose run --rm linux`（GTK 4／IBus／Fcitx5 零警告編譯、`ctest` 2/2 含 `sync_model_parses_json_and_local_settings`、`==> OK`）通過（**已驗證**，容器）。
  - Ubuntu 桌面環境下實機點擊「設定同步…」操作（`GtkFileDialog`、`GSubprocess` 呼叫解壓版 `te-sync`、Secret Service／systemd user timer 與跨裝置同步即時套用）皆**未驗證**。
- 2026-12-17（外掛目錄與線上安裝，[ADR-0043](../adr/0043-plugin-distribution-and-management.md) Phase 2–3）：
  - 新增 `frontends/linux/settings/{catalog_model.h,catalog_model.c,catalog_dialog.h,catalog_dialog.c}` 與「瀏覽官方與已驗證外掛…」按鈕；`te-plugin` 改名裝成 `libexec/ibus-teime-plugin`、`libexec/te-ime-fcitx5-plugin`，`linux-check.sh` 的煙霧測試執行兩者的 `--version`。這一版 `docker compose run --rm linux` 通過（`==> OK`，**已驗證**，容器）。
  - 之後依審查修正：`catalog_model.c` 的字串欄位只在 UTF-8 字元邊界截斷（原本會留下半個中文字；`choices_test.c` 加上測試）、release（`NDEBUG`）建置不讀 `TE_PLUGIN_BIN` 也不搜尋 PATH、第三方確認文字。修正後 `docker compose run --rm linux` 通過（`==> OK`、三個 C 檔重新編譯沒有警告、ctest 2/2 含新的截斷測試、release 的設定程式不含 `TE_PLUGIN_BIN`；**已驗證**，容器）。
  - 桌面環境下的對話框操作、`GSubprocess` 呼叫 `ibus-teime-plugin`／`te-ime-fcitx5-plugin`、從目錄安裝後外掛清單更新皆**未驗證**。
- 2026-12-18（介面文字精簡）：設定、同步與外掛目錄視窗與 IBus、Fcitx5 的選單改成只放標籤（用語見 [ui-terms](../ui-terms.md)），上面「重現／驗證方式」已改用新的標籤。`docker compose run --rm linux` 通過（`==> OK`，**已驗證**，容器）；amd64 容器以 GTK 4.14.5 開啟每個確認與訊息視窗都沒有 GTK critical（**已驗證**，容器）；桌面環境的操作**未驗證**。
- 2026-12-18（同步視窗的重試按鈕）：讀不到同步狀態時顯示「重新整理」，不必關掉視窗再開。`docker compose run --rm linux` 通過（`==> OK`）；容器裡以 Xvfb 執行實際的 `sync_dialog.c`，失敗、重試、恢復與 `te-sync` 不存在共 15 項檢查通過（**已驗證**，容器）；桌面環境的操作**未驗證**。
- 2026-12-22（虛擬螢幕上的打字，[ISSUE-0025](0025-fcitx5-normalized-keys.md)）：在容器的 Xvfb 上以真的 IBus 與 Fcitx5 5.1.7、GTK 4 的文字欄位和模擬按鍵，各打 14 個案例（注音、選字、標點、`hello` 加 Space、Shift＋字母、Caps Lock、單按 Shift、數字）。除了下一項的 Ctrl+A，修正後都正確（**已驗證**，虛擬螢幕、X11）。Wayland、GNOME 與 KDE 的面板、其他工具包與實體鍵盤**未驗證**。
- 2026-12-22（組字中的 Ctrl+A）：同一個環境裡，組字中按一次 Ctrl+A 會送出組字，但沒有選取，再按 Backspace 刪不掉，接著打字也不會取代；IBus 與 Fcitx5 相同，和 [ISSUE-0012](0012-ctrl-a-backspace-in-composition.md) 是同一種問題（**已驗證**）。GTK 先收到 Ctrl+A，全選時才結束組字，看來是以組字送出前的長度（0）設定選取，所以什麼都沒選到（從事件順序推論）。試作：兩個前端開啟核心現有的 `te_engine_set_commit_on_shortcut` 後，9 個快捷鍵案例（Ctrl+A、Ctrl+C、Ctrl+V、Ctrl+Z、候選窗開著時、英文段、單按 Ctrl）從 2 個正確變成全部正確，上一項的 14 個案例也都正確。[ADR-0003](../adr/0003-smart-and-english-modes.md) 寫明 Linux 維持保留組字，所以先請維護者決定。
- 2026-12-22（在設定視窗改按鍵，[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md) 第三期）：GTK 設定視窗可以錄製、移除與還原每個動作的按鍵。`docker compose run --rm linux` 最後是 `==> OK`、ctest 4 個通過（**已驗證**）。
  - 虛擬螢幕（Xvfb、openbox、模擬按鍵）上操作真的設定程式：具名鍵、F10、Alt＋F、Ctrl＋Space、Shift＋Tab、Esc、Enter、單按左右 Shift 與 Ctrl、按住 1 秒以上的鍵、詢問與拒絕、五種停止錄製的方式、移除、還原、選單變灰與恢復都符合預期；沒有 GTK 的警告，ASan 與 UBSan 沒有回報錯誤（**已驗證**）。
  - te.ime 是作用中的輸入法時，在 IBus 與 Fcitx5 各錄了送出、切換中英、切換全形／半形與移到開頭，再到文字欄位打字：錄製時沒有組字或切換中英，錄到的鍵都有效；按住已錄到的鍵時切到別的視窗，那個鍵照樣加入（**已驗證**，虛擬螢幕）。
  - GTK 4.14 的 `GMenu` 選單項目在 AT-SPI 沒有名稱，只有一個選單按鈕的小程式也一樣，所以螢幕報讀可能讀不出「其他…」裡的項目；要在桌面以 Orca 確認。
  - Wayland、GNOME 與 KDE 的桌面、實體鍵盤、Orca、GTK 4.10–4.13 的建置**未驗證**。
- 2026-12-22（組字中的快捷鍵）：維護者決定 Linux 和 Windows、macOS 一樣，組字中按快捷鍵時先送出組字。IBus 與 Fcitx5 前端都開啟 `te_engine_set_commit_on_shortcut`，ADR-0003 已更新。`docker compose run --rm linux` 通過；在虛擬螢幕上兩個框架的 9 個快捷鍵案例與 14 個打字案例都正確（**已驗證**）。桌面實機與其他工具包（Qt、Firefox、LibreOffice、終端機）**未驗證**。
- 2026-12-22（匯出與匯入設定，[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md) 決策 7）：GTK 設定視窗的「一般」分頁可以匯出與匯入設定。`docker compose run --rm linux` 最後是 `==> OK`、ctest 4 個通過、沒有編譯警告（**已驗證**）。
  - 虛擬螢幕（Xvfb、openbox、模擬滑鼠與鍵盤）上操作真的設定程式，檔案視窗是 GTK 內建的（**已驗證**）：匯出的四種內容、覆寫前的詢問、不能寫入的資料夾；匯入相同的檔案、不是設定檔的檔案、超過 64 KiB 與不能讀取的檔案；匯入有 4 行問題的檔案時「取消」、Esc 與 Enter（預設按鈕是「取消」）都不改設定，「匯入」寫入詢問當時的內容（之後改掉檔案也一樣），`settings.ini.bak` 和原檔相同，自己寫的註解與不認得的行都留著；設定資料夾不能寫入時顯示「無法匯入設定」。
  - 只用鍵盤可以做完匯出；約 40 行的摘要在 1100×800 的螢幕上放得下，可以用 Page Down 捲動；檔名很長時視窗不會變寬。詢問開著時再開一次設定視窗，詢問還在，也照樣能匯入（**已驗證**）。
  - ASan 與 UBSan 的建置跑同一套步驟沒有回報錯誤；洩漏檢查沒有來自設定程式的項目（**已驗證**）。
  - GTK 4.14 把成組的 `GtkCheckButton` 報成核取方塊，「全部設定」「按鍵與標點」另外指定成選項按鈕；AT-SPI 讀到的角色正確（**已驗證**），Orca 實際怎麼讀**未驗證**。
  - Wayland、GNOME 與 KDE 的桌面和它們的檔案視窗（portal）、用 te.ime 打檔名、實體鍵盤、Orca、GTK 4.10–4.13 的建置**未驗證**。
- 2026-12-22（虛擬螢幕上的打字，第二批）：在容器的虛擬螢幕（Xvfb、X11、GTK 4 文字欄位、模擬按鍵）以真的 IBus 1.5.29 與 Fcitx5 5.1.7（`c01220c` 的程式）各打 93 個案例，全部正確（**已驗證**）：
  - 中英混打與切分、標點、數字與數字前後的選字、`Ctrl+Shift+Enter`、單按左右 Shift、按住 400 ms 不切換、組字中切換後組字保留、切到另一個視窗時只送出一次。
  - 英文候選與補全（↓、選字鍵、Enter、Tab、→）、`english_popup_auto`。
  - 記住的詞（ISSUE-0024 的句子）、重新啟動框架後仍記得、忘詞、自訂詞、就地加詞、`learning = off`。
  - 自訂按鍵、Code 模式、`candidate_select_keys`、`mode_switch_composition`、`smart_english`、`bare_initial`、倚天 41、`ctrl_punctuation`、`preset = mac`、`caps_lock`，以及 `dev-terms` 資料包（以複製安裝）；改設定檔後重新取得焦點就生效。
  - Fcitx5 有兩個輸入法時的左 Shift 見 [ISSUE-0004](0004-fcitx5-shift-trigger-conflict.md)。
  - 讀音提示、候選窗與標記段的畫面沒有看。Wayland、GNOME 與 KDE 的桌面、其他工具包與實體鍵盤**未驗證**。
- 2026-12-23（檢查更新，[ADR-0051](../adr/0051-automatic-updates.md) 第 1 期）：GTK 設定視窗的「一般」加上「更新」區塊，「開啟設定檔」從視窗底部移到「設定檔」區塊，外掛的開關對齊成一欄。`docker compose run --rm linux` 通過；在容器的虛擬螢幕用替身的 `te-plugin` 看過檢查中、最新、有新版與失敗的畫面，鍵盤焦點會回到按鈕（**已驗證**）。真的桌面、Orca 與開啟瀏覽器**未驗證**。
- 2026-12-23（設定視窗的版面，[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md) 決策 9）：Linux 的完整驗證（`scripts/linux-check.sh`）通過。在容器的虛擬螢幕看過五個分頁、變灰的項目、「還原」的顯示與隱藏、自訂詞的錯誤行號、名稱不正確的訊息、外掛目錄與同步視窗，另看過深色、高對比、200% 與窄視窗（**已驗證**）。真的桌面、Orca，以及按「開啟自訂詞檔」「設定說明」開啟編輯器與瀏覽器**未驗證**。
- 2026-12-24（內部出錯後的畫面，[ADR-0053](../adr/0053-crash-policy.md)）：以 `3b90d22` 加上故意出錯的開關，在容器的虛擬螢幕（Ubuntu 24.04 arm64、Xvfb、X11、GTK 4 文字欄位、模擬按鍵與滑鼠）操作真的 IBus（GTK 3 面板）與 Fcitx5（classicui）。
  - 按下按鍵、放開按鍵、點候選字、同一個引擎連續出錯三次、`te_engine_new` 回傳 NULL，兩個框架各 14 項都正確，並看過截圖：組字區、候選窗與讀音提示框消失，沒有殘字，之後照常打字（**已驗證**，虛擬螢幕）。重跑一次結果相同；單按 Shift、標記詞、英文補全、出錯後切換視窗也正確。
  - 紀錄每次出錯只有一行 `panic at 檔案:行號`，第三次多一行說明之後只做直通，沒有輸入內容（**已驗證**）。
  - 對照組：拿掉重畫的條件，兩個框架的放開按鍵與點候選字都失敗，殘字與候選窗留在畫面上。
  - 出錯三次後：Fcitx5 的另一個視窗照常打中文；IBus 的視窗共用一個引擎，所有視窗都直接輸入，切換到別的輸入法再切回來才恢復。[設定說明](../settings.md#有問題時)已補上。
  - 從 Fcitx5 的模式選單切換時出錯不會重畫（**失敗**），另開 [ISSUE-0031](0031-menu-action-after-panic.md)；IBus 的選單測試沒有結論。2026-12-25 修正，IBus 26 項、Fcitx5 21 項都正確（**已驗證**，虛擬螢幕）。
  - **未驗證**：Wayland、GNOME 與 KDE 的桌面、其他工具包、x86_64、失焦與套用設定時出錯。
- 2026-12-25（IBus 的應用程式名稱，IBus 1.5.29，容器的虛擬螢幕）：ibus-daemon 啟動後第一次切換到 te.ime 時只送 `FocusIn`，沒有應用程式名稱；換過一次焦點之後，以及之後再切換到 te.ime，都會送帶名稱的 `FocusInId`（**已驗證**，三次結果相同）。
  - 所以第一次切換後、還沒換過視窗時，從選單設定這個應用程式的 Code 模式沒有作用（**已驗證**）。照程式看，選單也不會顯示那一項，這個應用程式的 Code 模式規則也還不會套用（**未驗證**）。
  - 原因（讀 IBus 的原始碼，沒有在新版實跑）：ibus-daemon 第一次建立某個引擎時才問它要不要應用程式名稱，不等回答就先送出焦點事件；答案記下後才會帶名稱。上游在 1.5.32 修正，收到回答後再送一次帶名稱的 `FocusInId`（[提交 0c086223](https://github.com/ibus/ibus/commit/0c086223)）。引擎這邊沒有取得名稱的其他方法，所以 te.ime 不另外處理：Ubuntu 24.04 的 1.5.29 在 ibus-daemon 啟動後的第一個輸入框受影響，換一次焦點就正常。
  - 有名稱時，以 Python 寫的 GTK 4 視窗回報的是 `python3`，不是 application ID。
- 2026-12-25（「自動更新」，[ADR-0051](../adr/0051-automatic-updates.md) 第 3 期）：在容器的虛擬螢幕（Ubuntu 24.04、Xvfb、X11）把建好的檔案裝到 `/usr`，操作真的設定程式；`systemctl` 與通知服務是替身，外掛目錄是公開的：
  - 第一次打開時詢問一次；選「通知」會啟用這個套件的 timer，重開時不再問並直接檢查一次；按 Esc 視為「關閉」；三個選項改了就生效（**已驗證**）。
  - 啟用 timer 失敗時顯示原因、不記下選擇，下次再問；回答後馬上關視窗，選擇仍會存好；沒有安裝的那一份不詢問，也沒有選單（**已驗證**）。
  - 背景檢查：沒選過或沒有通知服務時不檢查；有新版的外掛時通知一次，按下後同一個行程換成設定視窗；別的程式的通知、泡泡過期都不會結束它；關掉通知或通知服務消失時結束；選「通知並更新外掛」時換成新版外掛（**已驗證**）。
  - 兩個套件各帶自己的 service 與 timer，都沒有啟用，`systemd-analyze verify` 沒有錯誤（**已驗證**）。
  - 安裝後要在桌面測（**未驗證**）：選「通知」後 `systemctl --user list-timers` 看得到 timer，並由它自己執行；GNOME 與 KDE 的通知，按下後設定視窗到最前面，泡泡消失後從通知清單按；選「關閉」與移除套件後不再執行；計量付費的連線不更新外掛；Orca。
- 2026-12-26（「外掛」分頁的同步狀態，[ADR-0028](../adr/0028-sync-plugin.md)）：在容器的虛擬螢幕（Xvfb、openbox、模擬滑鼠）操作真的設定程式，`te-sync` 用會記錄呼叫的替身（**已驗證**）：停在「一般」分頁時不執行，開啟「外掛」分頁才執行一次；「尚未設定」「上次同步：4 天前」「無法讀取同步狀態」與停用後沒有這一行都符合預期，停用時按「重新整理」也不執行；替身還沒回應就關掉視窗，程式正常結束。真的 `te-sync`、鑰匙圈鎖住時的詢問、Ubuntu 桌面**未驗證**。
