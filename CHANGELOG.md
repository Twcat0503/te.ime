# Changelog

格式依 [Keep a Changelog 1.1.0](https://keepachangelog.com/zh-TW/1.1.0/)；版本號依 [Semantic Versioning](https://semver.org/lang/zh-TW/)（1.0 之前 API 可能變動）。只記錄使用者或前端開發者看得到的變更；過程細節寫在 [docs/devlog](docs/devlog/README.md)。

## [Unreleased]

### Added

- 新設定「中英之間加空白」（`auto_space`，預設關閉）：組字時在中文與相鄰的英文、數字之間加一個半形空白，組字區看到的就是送出的內容（[ADR-0057](docs/adr/0057-space-between-chinese-and-english.md)）。
- Windows：te.ime 出現在「設定 → 應用程式 → 已安裝的應用程式」，可以從那裡移除，不必留著安裝用的 zip。從設定視窗更新後也會出現（[ADR-0056](docs/adr/0056-windows-installed-apps.md)）。
- 設定視窗「外掛」分頁的「跨裝置同步」多一行狀態：「尚未設定」或「上次同步：3 分鐘前」。以前沒有設定同步時，背景排程照樣執行，不按「設定同步…」看不出來沒有在同步（[設定說明](docs/settings.md#跨裝置同步)）。

### Changed

- Windows：安裝或更新時，先確認 Windows 願意執行新版的設定程式與 `te-plugin`，再註冊輸入法。被「智慧型應用程式控制」等功能擋下時，會換回原本的版本並顯示 Windows 給的原因；以前設定程式被擋下時仍會顯示已安裝。開著「智慧型應用程式控制」時，「有新版 X」後面也會先提醒（[設定說明](docs/settings.md)）。
- macOS 從設定視窗更新前，會先跳出提醒：安裝後要登出再登入才會生效，請先儲存其他 App 的工作（[設定說明](docs/settings.md)）。

### Fixed

- macOS：登入時系統太忙的話，te.ime 可能沒有接上系統，選了它卻完全打不了字，要重新啟動才會恢復（[ISSUE-0035](docs/issues/0035-macos-login-no-keys.md)）。

## [0.1.0-beta.13] - 2026-12-25

第十三個測試版，還不建議日常使用（[發佈說明](docs/releases/v0.1.0-beta.13.md)）。

### Added

- 設定視窗「一般」分頁加上「更新」區塊：顯示目前的版本，按「檢查更新」時才連到 GitHub，查 te.ime 與已安裝的外掛有沒有新版。有新版時可以開啟下載頁或外掛目錄。更新資訊有簽章，簽章不符時不會使用（[設定說明](docs/settings.md)、[ADR-0051](docs/adr/0051-automatic-updates.md)）。
- Windows 與 macOS 可以直接從設定視窗更新：有新版時按「下載並安裝」，核對簽章後，在 Windows 確認「使用者帳戶控制」、在 macOS 輸入密碼，就會裝好。Windows 重新開啟應用程式後生效，macOS 要登出再登入。te.ime 不會自己安裝（[設定說明](docs/settings.md)、[ADR-0051](docs/adr/0051-automatic-updates.md)）。
- 「更新來源」（Windows 與 macOS）：預設是「發行版」；選「開發版」會收到每次改動後自動建置的版本，還沒有經過實機測試。
- `te-plugin check-update`、`update-channel`、`download-update`、`verify-update`：在命令列檢查、選擇更新來源、下載與核對。
- `te-plugin auto-update`、`background-update`：選擇要不要在背景檢查更新，以及給系統排程執行的檢查。選「自動下載」時，也會更新來自官方目錄、沒有改過的外掛。預設關閉；三個平台都已接上設定視窗與排程。
- Windows 的「自動更新」：第一次打開設定視窗時詢問一次，之後在「一般」分頁的「更新」區塊選「關閉（預設）」「通知」或「自動下載」。開啟後每天檢查一次，有新版時通知；沒有開啟就不會在背景連網（[設定說明](docs/settings.md)、[ADR-0051](docs/adr/0051-automatic-updates.md)）。
- Linux 的「自動更新」：詢問與檢查的方式和 Windows 相同，選項是「關閉（預設）」「通知」「通知並更新外掛」。te.ime 本身仍由系統的套件管理，只通知、不下載。排程是套件附的 systemd 使用者 timer，沒有開啟就不會執行。
- macOS 的「自動更新」：詢問、選項與檢查的方式和 Windows 相同，通知要先在系統的詢問視窗允許。檢查由執行中的輸入法另外執行 `te-plugin`，不加登入項目；沒有開啟就不會在背景連網。
- `install.ps1 -Update`：只換檔案與註冊，不動鍵盤清單與開始功能表。
- `te-plugin verify-update --serials <檔案>`：同時拒絕比上次安裝時舊的更新資訊。
- 設定視窗「詞庫與英文」分頁加上「自訂詞」區塊：可以直接開啟自訂詞檔與自訂英文詞檔，還沒有檔案時會先建立一份附寫法說明的檔案。有格式不正確的行時會列出行號（[設定說明](docs/settings.md)）。
- 設定視窗加上「設定說明」，以瀏覽器開啟[說明文件](docs/settings.md)；Windows 也可以按 F1。
- C ABI：`te_settings_editor_applies`、`te_settings_editor_custom_words_file`、`te_settings_editor_custom_words_problems`。`te_engine_new` 在內部出錯時可能回傳 NULL。

### Changed

- macOS 版改用 macOS 27 的 SDK 建置：在 macOS 26 以上，設定視窗與對話框改成新系統的外觀（Liquid Glass）。最低需求不變，仍是 macOS 13。自己建置時需要 Xcode 或 Command Line Tools 26 以上。
- macOS 的設定視窗：分頁改成工具列的按鈕，視窗高度跟著分頁的內容，並記住上次的分頁、位置與高度。按 ⌘W 可以關閉（[ADR-0054](docs/adr/0054-macos-settings-toolbar-and-sdk.md)）。
- macOS 設定視窗的「按鍵」分頁：每一列的「錄製」「其他…」對齊右緣，「還原」移到「錄製」左邊；「開啟鍵位資料夾」移到「注音鍵盤」那一列。
- macOS 設定視窗的「標點」分頁：符號放大，點符號也能勾選，VoiceOver 會讀出符號的名稱。
- macOS 設定視窗的「外掛」分頁：外掛的首頁可以直接點開；「重新整理」「開啟資料夾」移到「其他…」選單。
- macOS 設定視窗的 Code 模式：App 規則移到按「App 清單…」開啟的視窗，「一般」分頁只顯示規則的數量。按「＋」加入 App；選取規則後在下方的「規則」選單更改，按「－」或 Delete 鍵移除。
- macOS 的「Code 模式 App」「外掛目錄」「跨裝置同步」視窗：標題與「關閉」的位置一致，可以調整大小。跨裝置同步的結果與錯誤原因顯示在「關閉」左邊。
- macOS 的設定視窗：在「系統設定 → 鍵盤」打開「鍵盤導覽」後，可以只用鍵盤操作。按 Tab 移到畫面外的項目時會跟著捲動，「外掛目錄」的「安裝」按鈕也選得到。
- macOS 的設定視窗：按鍵符號與外掛的按鈕有給 VoiceOver 的名稱，例如 ⌃⇧↩ 是「Control Shift Return」。
- `te-plugin` 下載時不再讀取使用者的 `.curlrc`。要經過 proxy 時，請設定環境變數 `HTTPS_PROXY`（[設定說明](docs/settings.md)）。
- 安裝外掛時，拒絕含有「只有大小寫不同的檔名」或 Windows 保留檔名（例如 `CON`、`nul.txt`）的壓縮檔。
- macOS 與 Linux 的設定視窗：「開啟設定檔」從視窗底部移到「一般」分頁的「設定檔」區塊，和匯出、匯入、重設放在一起。Windows 照舊在底部。
- macOS 與 Linux 的「外掛」分頁：每一列的開關對齊成一欄，「設定同步…」改放在開關左邊。Windows 的外掛清單和上面的按鈕之間多留一段空白。
- 設定視窗：因為其他設定而沒有作用的項目會變灰，例如關掉「按 ↓ 列候選」後的「自動跳出候選」。原本的值會留著。
- 設定視窗的「按鍵」分頁：「還原」只在改過按鍵的動作顯示。
- Windows 設定視窗：標籤與選單對齊成兩欄，相關的按鈕排在同一列，需要捲動的內容變少。Linux 的按鈕也排在同一列。
- Windows 的「應用程式清單」「外掛目錄」「跨裝置同步」視窗：對齊欄位與邊界，每個欄位都有底線快速鍵。在輸入框按 Enter 會加入、載入或檢查，不會關掉視窗；在外掛清單上按兩下等於按「安裝」。
- 應用程式清單：填的名稱不能用時會說明原因，以前按「加入」沒有反應。
- Code 模式：組字有中文時打 `"`、`)`、`]`、`}`，會先送出組字，再把按鍵交給應用程式。編輯器才能跳過自動補上的右邊符號，不會變成 `"你好""`。要改字請在打右邊的符號之前按 ↓；打完後的 Enter 會直接換行（終端機會執行）。macOS 的 VS Code 等 Chromium 系的編輯器另外修正了一個原因：送出的文字和右邊的符號不再合併成一次輸入（[ISSUE-0026](docs/issues/0026-code-mode-closing-pair.md)、[ADR-0042](docs/adr/0042-code-mode.md)）。

### Fixed

- Windows：更新正在執行的外掛（例如同步）後，舊版的檔案不再一直留在 `plugins` 資料夾；等它結束後，下次安裝、移除外掛或檢查更新時就會刪除。
- Windows：安裝或更新中途失敗時，所有檔案與註冊都會恢復成原本的版本，不會新舊混在一起。檔案被其他程式短暫占用時會再試幾次。
- Windows：te.ime 與同步外掛不再需要 Visual C++ 可轉散發套件。以前缺少它的 `VCRUNTIME140.dll` 就無法執行，安裝時也沒有說明（[ISSUE-0030](docs/issues/0030-windows-visual-cpp-runtime.md)）。
- 跨裝置同步：裝置加入群組時，原本自己寫的自訂詞不會再被群組的檔案蓋掉，改成兩邊合併；無法合併時，原本的檔案留成 `.bak`（[ADR-0028](docs/adr/0028-sync-plugin.md)）。要更新同步外掛才有效。
- Windows 設定視窗：關掉對話框或從其他視窗切回來後，鍵盤焦點會回到原來的位置，以前要用滑鼠點一下才能繼續用鍵盤操作。
- Windows 設定程式的對話框：使用高對比佈景主題時，文字後面不再有白底。
- Code 模式：單獨打 `,`、`;`、`-`、`.`、`/` 再按空白，會打出符號本身。以前在括號或引號後面會變成注音，例如 `c[0], x` 打成 `c[0]ㄝx`、`f(); ` 打成 `f()骯`（[ISSUE-0027](docs/issues/0027-code-mode-symbol-keys-as-zhuyin.md)）。加聲調的字不受影響；`. ` 不再是「區」，要在一般的智慧注音打。
- Code 模式：單字母的變數不會再變成中文，例如 `x, y` 打成 `x, 資`、`for i in` 打成 `for 喔in`、`n - 1` 打成 `斯- 1`（ISSUE-0027）。有些寫法會先顯示中文，打了後面的運算子才變回字母。行首、註解與一般文字後面的「資料」「失敗」「一個」照常可以打；行首的「喔」與「污染」要在一般的智慧注音打，`x, 資料` 這種單字母後面接中文的也是（[ADR-0042](docs/adr/0042-code-mode.md)）。
- Code 模式：運算子、左括號、逗號後面的數字不會再變成中文，例如 `user_id = 284` 打成 `user_id = 大`、`x = -4` 打成 `x = 二`、`count = 5; ` 打成 `count = 張`（[ISSUE-0029](docs/issues/0029-code-mode-number-after-operator.md)）。註解、引號與中文後面照舊。要在這些符號後面直接打「大」「愛」等只用數字鍵的字，請先打引號，或改用一般的智慧注音。
- Code 模式：單引號字串右邊的 `'` 會交給編輯器，不會變成 `'abc''`；`don't` 等英文字不受影響（[ISSUE-0026](docs/issues/0026-code-mode-closing-pair.md)）。
- 記住選過的字：改對一次少見的字，不會再把其他句子的常用字換掉。以前改一次「藥」，「蛋糕要放進冰箱」就會變成「蛋糕藥放進冰箱」。少見的字要多選幾次才會到處出現；同一句再打一次照舊記得（[ISSUE-0024](docs/issues/0024-one-choice-spoils-other-sentences.md)）。
- 記住的詞檔裡有損壞的時間時，之後選的詞不會再全部失效；損壞的那一行會略過。
- `te-plugin`：收到異常的回應時顯示錯誤，不會直接結束。
- 跨裝置同步：以 `http://` 連到 hub 時，連線被重設會自動再試一次，不會讓整次同步失敗。Linux 6.19 以前的核心偶爾會重設剛建立的連線。要更新同步外掛才有效。
- 跨裝置同步：hub 網址的 IPv6 位址後面漏打冒號時會說網址不正確，以前會連到預設的埠。要更新同步外掛才有效。
- 英文後面不加空白直接打注音時，更常切在對的地方，例如 `Mac工作` 以前會變成「Mace翁作」。後面接很少見的音節時可能反而切錯，例如 `thing物`；打完英文先按空白、再按 Backspace，就能接著打注音（[ISSUE-0028](docs/issues/0028-english-split-takes-a-longer-word.md)、[ADR-0019](docs/adr/0019-split-english-before-zhuyin.md)）。
- 自訂英文詞與資料包的英文詞：智慧注音不會再把它們切成中文。例如把 `standup` 加進自訂英文詞之後，打 `standup` 加空白就是 `standup`，以前仍會變成「stand因」（[ISSUE-0028](docs/issues/0028-english-split-takes-a-longer-word.md)、[ADR-0047](docs/adr/0047-developer-abbreviations-with-digits.md)）。
- 程式內部出錯時，輸入法不會整個停掉：組字中的內容會不見，那個按鍵交給應用程式，之後可以繼續打。以前在 macOS 與 Linux 會結束輸入法（Fcitx5 連其他輸入法一起停），在 Windows 可能每個按鍵都再出錯一次。同一個引擎出錯三次後不再處理按鍵，直到應用程式或輸入法重新啟動（[ADR-0053](docs/adr/0053-crash-policy.md)、[設定說明](docs/settings.md)）。
- 紀錄：程式出錯時只寫發生的位置，不寫可能帶有輸入內容的訊息。
- Windows：組字中從輸入法選單設定這個應用程式的 Code 模式或遊戲模式時，組字不會再消失或留下殘字，送出的字也和畫面相同。以前在注音鍵盤的設定或自訂詞剛被同步或其他程式改過時會發生（[ISSUE-0031](docs/issues/0031-menu-action-after-panic.md)）。
- Windows：剛切換到 te.ime、還沒換過視窗時，輸入法選單的「遊戲模式」會照實際狀態打勾，也看得到「在「X」使用遊戲模式」。以前遊戲模式開著卻沒有打勾，選了反而會關掉（[ISSUE-0033](docs/issues/0033-windows-menu-stale-after-activation.md)）。
- Windows：系統暫時不能提供共用的中英模式時，照樣可以打字，也會保留目前的模式。以前 te.ime 會完全沒有作用，或跳回預設的模式（[ISSUE-0032](docs/issues/0032-windows-shared-mode-refused.md)）。
- Windows：「起始模式」設成英文時，把應用程式從 Code 模式的清單移除、改成遊戲模式，或關掉 Code 模式之後，中英模式會和其他應用程式一致，以前可能回到更早的模式。改了規則但仍在 Code 模式時，會保留剛切換的「中」（[ISSUE-0034](docs/issues/0034-code-mode-rule-and-shared-mode.md)）。
- macOS 與 Linux：設定剛被同步或其他程式改過時，組字中從輸入法選單設定這個應用程式的 Code 模式，畫面會跟著更新。以前改過注音鍵盤會留下殘字，關掉「自動判斷英文」後送出的字會和畫面上的不同（[ISSUE-0031](docs/issues/0031-menu-action-after-panic.md)）。
- macOS 與 Linux：打英文時從輸入法選單切換 Code 模式或中英（中英只有 Linux 的選單有），已經不能用 Tab 接受的補全提示會消失（ISSUE-0031）。
- C ABI：組字中呼叫 `te_engine_apply_settings`、`te_engine_pin_code_app`、`te_engine_set_mode` 或 `te_engine_set_code_mode` 之後，`te_engine_preedit` 等函式會回傳更新過的內容，前端要再畫一次（ISSUE-0031）。

## [0.1.0-beta.12] - 2026-12-23

第十二個測試版，還不建議日常使用（[發佈說明](docs/releases/v0.1.0-beta.12.md)）。

### Fixed

- 同步外掛：這台裝置已經設定過同步時，`te-sync setup` 不再直接取代原本的設定，會先停下來並說明目前同步到哪裡；確定要換時加上 `--replace`（[同步外掛的說明](plugins/sync/README.md)）。設定視窗的操作不變。
- Windows 的遊戲模式：在 Minecraft Java 26.3 起、使用 OpenGL 時（例如裝了 Iris），遊玩中不會再組字或突然跳出候選窗。以前角色照常走動，te.ime 卻同時把 WASD 等按鍵組成字（[ISSUE-0021](docs/issues/0021-minecraft-shift-toggles-mode.md)）。
- Linux 的兩個 `.deb` 把 `curl` 列為建議安裝的套件，`apt` 預設會一起裝；以前系統沒有 `curl` 時，「外掛目錄…」只會顯示「找不到 curl，無法下載」。不想留著的話可以移除 `curl`，te.ime 不會跟著被移除，打字也用不到它。

## [0.1.0-beta.11] - 2026-12-22

第十一個測試版，還不建議日常使用（[發佈說明](docs/releases/v0.1.0-beta.11.md)）。

### Added

- macOS 的設定視窗可以直接改按鍵：「按鍵」分頁的每個動作可以錄製新的鍵、移除其中一個或全部清除、還原成按鍵風格的鍵，全域的動作還可以加入單按 Shift 或 Control。別的動作已經用了的鍵會先問，不能用的鍵會說明原因。改過「切換中英」或「切換全形／半形」的按鍵後，被取代的「單按 Shift」與「全形／半形切換鍵」選單變成不能選（[設定說明](docs/settings.md)、[ADR-0036](docs/adr/0036-settings-tabs-and-shortcut-recording.md)）。
- Linux 的設定視窗（IBus、Fcitx5）也可以直接改按鍵，操作和 macOS 相同：錄製、移除、還原，以及全域動作加入單按 Shift 或 Ctrl（[設定說明](docs/settings.md)、[ADR-0036](docs/adr/0036-settings-tabs-and-shortcut-recording.md)）。
- macOS 的設定視窗可以匯出與匯入設定：「一般」分頁的「匯出…」可以選全部設定或只有按鍵與標點，要不要含外掛開關；「匯入…」先列出會改變的設定、略過的行與按鍵問題，同意後備份成 `settings.ini.bak` 再寫入。Windows 匯出的檔案也可以匯入，反過來也一樣（[設定說明](docs/settings.md)、[ADR-0036](docs/adr/0036-settings-tabs-and-shortcut-recording.md)）。
- Linux 的設定視窗（IBus、Fcitx5）也可以匯出與匯入設定，選項和匯入前的詢問與 macOS 相同；三個平台匯出的檔案可以互相匯入（[設定說明](docs/settings.md)、[ADR-0036](docs/adr/0036-settings-tabs-and-shortcut-recording.md)）。
- C ABI 加上匯出與匯入設定的函式：`te_settings_editor_export`、`te_settings_editor_preview_import`、`te_settings_editor_import`。
- C ABI 加上錄製、加入與移除按鍵的函式（`te_settings_editor_record_key`、`te_settings_editor_adding_key`、`te_settings_editor_add_key`、`te_settings_editor_remove_key` 等）。

### Changed

- 在設定視窗把單按左 Shift（或右 Shift）改給別的動作時，原來用「單按 Shift」的動作留下另一邊。例如把單按左 Shift 給「切換全形／半形」，單按右 Shift 仍然切換中英；以前兩邊都會被拿走。
- 記住選過的字時，除了前面的詞，也記後面接的第一個字，兩邊都相同時最優先，後面接的字不同時和詞庫一起比較（改過「我再看一次」，「我在家」不受影響）；改詞裡的一個字（把「計劃」的「劃」改成「畫」）會記住整個詞，用在同樣的前後文；從候選窗選整個「計畫」則照舊到處都用。在候選窗對那個字（「畫」）按忘掉反白的詞，也會忘掉因此記住的整個詞。以前記住的詞照樣能用（[ADR-0049](docs/adr/0049-learned-words-in-context.md)、[ADR-0050](docs/adr/0050-learned-words-when-the-next-differs.md)）。

### Fixed

- 選過一次的單字不再帶壞其他句子：在「你說得對」選了「得」之後，「謝謝你的幫忙」不再變成「謝謝你得幫忙」。「計畫」「台北」這類兩個字以上的詞與自訂詞照舊優先（[ISSUE-0024](docs/issues/0024-one-choice-spoils-other-sentences.md)）。
- 改過的字更容易記住：「我再看一次」「以前住在這裡」改好送出後，再打一次不會又變回「我在看一次」「這裏」（[ISSUE-0024](docs/issues/0024-one-choice-spoils-other-sentences.md)）。
- Fcitx5 上 Shift＋字母打得出大寫：智慧注音按 Shift＋`h` 再打 `i` 是 `Hi`，不再是 `hi`；Caps Lock 開著時按 Shift＋字母，後面的字母也照大寫顯示。以前 Fcitx5 上 Caps Lock 的狀態沒有交給 te.ime（[ISSUE-0025](docs/issues/0025-fcitx5-normalized-keys.md)）。
- IBus 上 te.ime 認得 Shift＋Tab，可以設給動作使用。
- Windows 的設定視窗錄製按鍵時按住 Enter，不再錄完就連續按到視窗的按鈕，把設定視窗關掉。
- Linux 上打字到一半按 Ctrl+A 會全選，接著按 Backspace 就刪掉：按 Ctrl、Alt 或 Super 的快捷鍵時，文字先送出，快捷鍵接著生效，和 Windows、macOS 相同（IBus、Fcitx5，[ISSUE-0015](docs/issues/0015-linux-frontends-hands-on.md)）。

## [0.1.0-beta.10] - 2026-12-22

第十個測試版，還不建議日常使用（[發佈說明](docs/releases/v0.1.0-beta.10.md)）。

### Added

- 含數字的開發者縮寫在智慧注音裡保持英文：`user-english.txt` 或資料包的英文詞可以同時有字母與數字（`GPT4`、`k8s`），列了的詞打 `gpt4` 不再變成「gp赤」，按 Space 也不會切開，後面直接打注音會切成中文（`用gpt4寫`）。這些詞也會出現在英文候選與補全裡，但不會被記住；Code 模式不受影響（[ADR-0047](docs/adr/0047-developer-abbreviations-with-digits.md)）。
- 「開發者縮寫」資料包 `dev-terms`（原始碼的 `plugins/dev-terms/`，36 個詞），Release 附上 `te-plugin-dev-terms-1.0.0.zip`。收錄的詞在標準、倚天 41 與 IBM 配置都不會吃掉能打的讀音。
- Windows 的遊戲模式：在 Minecraft 裡不必切到其他輸入法。遊戲中單按 Shift（蹲下）、Ctrl 不再切換中英或重新開啟輸入法；按 `/` 打開的聊天是英文（蹲下時、`/` 還沒放開就打下一個字也一樣，26.1 起的 Java 版都適用），其他文字欄位是智慧注音。自動認出基岩版與 Java 版，也可以在輸入法選單、設定視窗的「遊戲模式」與設定檔（`game_mode_auto`、`game_mode_apps`、`game_mode_exclude_apps`、`game_command_keys`、`key.global.toggle_game_mode`）加入或排除應用程式。Java 版 1.21.11 以前要另外安裝 IMBlocker 才有效果（[ADR-0048](docs/adr/0048-game-mode-minecraft.md)）。
- hub 的架設說明 [docs/sync-hub.md](docs/sync-hub.md)：Windows、macOS、Linux 與 Docker 的啟動方式、密鑰、防火牆、開機自動啟動與連不上時的處理。「跨裝置同步」視窗在自架 hub 旁邊加上「?」，用瀏覽器開啟這一頁（[ISSUE-0023](docs/issues/0023-sync-connection-and-window.md)）。

### Changed

- 數字前後的中文會參考旁邊的數字選字：`總共 1999 元` 不再打成「員」，`第2名` 不再打成「的2名」（[ADR-0045](docs/adr/0045-number-word-pairs.md)）。數字的另一邊接英文時（`win10`）不算。
- `te-dict build` 產生的詞庫改成格式 3，多存數字前後的詞對；格式 1、2 的詞庫照樣能讀。
- 緊接在英文後面選的字只記在英文後面：在 `commit` 後面選了「再」，之後英文後面打 ㄗㄞˋ 是「再」，句首照樣是「在」。以前在英文後面選一次，句首也會跟著變（[ADR-0046](docs/adr/0046-learned-words-after-english.md)）。
- 組字很長時打字更快：以前每打一個鍵都從頭轉換整段，改成接著上一次的結果，只算新打的音節。100 個音節的組字每鍵最慢的 1% 從約 0.7 ms 降到 0.02 ms，轉換結果不變（[ISSUE-0018](docs/issues/0018-per-key-double-render-and-wants-key-clone.md)）。
- 英文按 ↓ 開候選更快：只打一、兩個字母時，以前把上萬個以它開頭的字全部排序，改成只挑出要列出的那幾個。最慢的 1% 從約 1.6 ms 降到 0.3 ms，列出的字與順序不變（[ADR-0038](docs/adr/0038-english-word-selection.md)）。

### Fixed

- 同步外掛在 Windows 上啟用背景同步後，要到下次登入才開始同步：改成啟用時就同步一次，之後每隔設定的間隔同步，和 macOS、Linux 一致（[ISSUE-0019](docs/issues/0019-windows-background-sync-schedule-denied.md)）。
- Windows 上不支援 TSF 的應用程式會少字：智慧注音打 `hello world` 變成 `helloworld`，`你好=` 少掉 `=`；`english_in_english_mode = on` 時 `tp 100` 變成 `tp100`。結束組字的空白、數字與符號改成和前面的文字一起送出，不再交還給應用程式；其他應用程式打出的文字不變（[ISSUE-0022](docs/issues/0022-english-commit-key-lost-in-imm-apps.md)）。
- Windows 上不支援 TSF 的應用程式裡，打字到一半按 Ctrl+A、Ctrl+C 等快捷鍵沒有反應，Code 模式的括號也會不見。現在文字先送出，快捷鍵或括號接著生效（[ISSUE-0022](docs/issues/0022-english-commit-key-lost-in-imm-apps.md)）。
- 同步外掛連不上 hub 時說明要檢查什麼（hub 有沒有啟動、網址、埠號、防火牆、HTTPS 憑證），不再顯示系統的原文；網址不是 hub 時馬上指出來，也不會把密鑰送出去。`http://localhost` 可以用了，連不到的位址 10 秒就放棄；密鑰前後的空白會略過，重新設定時保留原本選的同步內容。`te-sync hub serve` 啟動時顯示其他裝置要填的網址（[ISSUE-0023](docs/issues/0023-sync-connection-and-window.md)）。
- 「跨裝置同步」視窗：按「立即同步」不再還原還沒套用的勾選；只有第一次同步失敗時，會顯示這台裝置已經設定好。Windows 與 Linux 上可以在欄位按 Enter 送出；Windows 上做完一個動作後鍵盤操作不會中斷（[ISSUE-0023](docs/issues/0023-sync-connection-and-window.md)）。
- 外掛目錄的「安裝」一律從清單的來源安裝。以前改了目錄網址但沒有按「載入」、或新網址載入失敗時，會改從欄位裡的網址安裝，確認視窗卻仍寫「官方」（Windows、macOS、Linux）。
- macOS 設定視窗的「執行中的 App…」第一次開啟時是空的，顯示「沒有其他執行中的 App」。
- macOS 設定視窗的輸入欄位可以用 Cmd+V 貼上，Cmd+C、Cmd+X、Cmd+A、Cmd+Z 也有作用；以前只能按右鍵貼上。

## [0.1.0-beta.9] - 2026-12-19

第九個測試版，還不建議日常使用（[發佈說明](docs/releases/v0.1.0-beta.9.md)）。

### Added

- 智慧注音裡只用數字鍵打出的字（`10` 加 Space 是「班」、`194` 是「敗」），按 ↓ 時候選最前面是原本打的數字，數字和中文可以互相改回來；選數字不會記住（[ADR-0044](docs/adr/0044-numbers-in-smart-mode.md)）。

### Changed

- 智慧注音裡只用數字鍵打出的字，緊鄰數字、或左右被空白與英文隔開時維持數字：`1945` 不再變成「敗5」，`I have 10 cats` 不再變成「I have 班cats」，`我買了 5 個` 不再變成「我買了 之個」。和旁邊的字成詞時照舊是中文（`OK 知道了`）；單獨一個字夾在空白中間時會變成數字（`好 但 我覺得` 變成 `好 204 我覺得`），按 ↓ 選回中文。顯示成數字後，Backspace 一次刪一個數字。
- 智慧注音在數字後面按 Shift＋`;` 打半形 `:`，`3:30` 不再變成 `3：30`。

### Fixed

- 三平台的「跨裝置同步」視窗讀不到同步狀態時，只能關掉視窗再開：改成在視窗裡顯示「重新整理」，按了就重新讀取。

## [0.1.0-beta.8] - 2026-12-18

第八個測試版，還不建議日常使用（[發佈說明](docs/releases/v0.1.0-beta.8.md)）。

### Fixed

- Windows 設定視窗的「外掛」分頁：「設定同步…」按了沒反應、字型和其他按鈕不同，按「重新整理」後下方的說明文字消失。
- Windows「設定同步…」、「瀏覽官方與已驗證外掛…」與「管理 App 清單…」的對話框原本開在主螢幕左上角，改成疊在設定視窗中央，並留在同一個螢幕的工作區內。
- Windows「設定同步…」選「共用資料夾」時中間有一塊空白：hub 密鑰欄改成一直顯示，用不到時變灰。
- 同步外掛在 Windows 上啟用背景同步時，沒有系統管理員權限會出現「Access is denied」而無法建立排程：登入觸發改成只針對目前的使用者（[ISSUE-0019](docs/issues/0019-windows-background-sync-schedule-denied.md)）。
- `english_popup_auto = on` 時，刪英文的每個字母要按兩次 Backspace（第一次只關掉自動跳出的候選窗）：改成按一次就刪一個字母，候選跟著更新。按 ↓ 打開的候選窗不變。
- `english_popup_auto = on` 時，英文後面直接接 ㄅ、ㄉ 等數字鍵的注音會被當成選字，`session1u/4` 變成「session應」：自動跳出的候選不再接走選字鍵，現在是「session並」，`win10` 這類英文加數字也能直接打。要用選字鍵時先按 ↓，候選前面這時才顯示編號。
- `english_popup_auto = on` 時，打到一半的英文按 Enter 會變成第一個候選（`hel` 變成 `hello`）：改成送出打的字。先按 ↓ 才會反白候選，這時 Enter 選反白的候選。

### Changed

- 三平台「設定同步…」的用詞和文件一致：「Self-hosted te-hub」改成「自架 hub」，「Server Secret」改成「hub 密鑰」。
- 三平台的設定、同步與外掛目錄視窗，以及輸入法選單的文字全面精簡：視窗只留標籤、安全提醒與「無法復原」的提示，說明移到 [docs/settings.md](docs/settings.md)。設定的名稱、預設值與行為不變。
- 用語統一（[docs/ui-terms.md](docs/ui-terms.md)）：「智慧模式」改成「智慧注音」，「英文模式」「純英文」改成「英文」，「學習詞」「個人詞頻」改成「記住的詞」，外掛的種類只有「資料包」與「程式」，「打開」改成「開啟」，沒有按鍵寫「無」。
- 確認視窗改成一句問句加一行後果。安裝程式外掛時提醒它會以你的權限執行，安裝第三方來源時另外列出網址與 SHA-256。Windows 與 Linux 外掛目錄的 SHA-256 欄位從「選填」改標「SHA-256（.zip 網址必填）」，和實際的規則一致。
- 同步視窗：「端對端加密密碼」改成「同步密碼」，「連線並設定同步」改成「開始同步」，「清除設定並忘記金鑰」改成「停止同步」；不再顯示裝置名稱、金鑰保存方式與 te.ime 資料夾的路徑（`te-sync status` 仍會列出）；「上次同步」寫成「3 分鐘前」，不到一分鐘是「剛剛」，不再帶 epoch。
- `te-sync` 與 `te-plugin` 的訊息改用同一套用語；同步結果寫成「已同步（其他 2 台裝置）・新增 12 個詞・更新 settings.ini」。

## [0.1.0-beta.7] - 2026-12-17

第七個測試版，還不建議日常使用（[發佈說明](docs/releases/v0.1.0-beta.7.md)）。

### Added

- Online plugin catalog and installer (ADR-0043 Phase 2–3):
  - Add the `te-plugin` command (`catalog`, `install`, `inspect-source`, `install-source`, `list`, `validate-catalog`, `--json`). It downloads with the system `curl` over HTTPS only, checks SHA-256 before extracting, extracts `.zip` packages with path, CRC32, size and expansion-ratio limits into a fresh private temporary folder, and refuses a package whose `id`, `kind` or `version` differs from the catalog. It ships next to the settings program on every platform (`te-plugin.exe`, `TeIME.app/Contents/Helpers/te-plugin`, `libexec/ibus-teime-plugin`, `libexec/te-ime-fcitx5-plugin`). New dependency: `miniz_oxide` (with `adler2`), used only by `te-plugin`.
  - Add `scripts/build-catalog.py` to build and validate `catalog.ini`, with a `self-test` in CI.
  - Add a **「瀏覽官方與已驗證外掛…」** dialog to the 「外掛」 tab on Windows, Linux GTK 4 and macOS. It lists the official or a custom catalog, asks before installing or updating, and installs a third-party `github:owner/repo[@tag]` or `https://...zip` source only after showing what it contains, using the same SHA-256. "Update available" now means the catalog version is newer by SemVer order, not just different.
  - The official catalog ([Twcat0503/te.ime-plugins](https://github.com/Twcat0503/te.ime-plugins)) is published with no plugins yet; `te-sync` and the example data pack will be listed after this release attaches their `.zip` files. If the official catalog cannot be reached (HTTP 404), `te-plugin` says so and suggests installing from a folder or another catalog. Windows build and unit tests, the Linux container build and tests, and the macOS build and tests in CI verified; the dialogs on real desktops not yet verified.
- Plugin standard `.zip` packaging (ADR-0043 Phase 1):
  - Add `scripts/package-plugins.py` (stdlib-only) to build and strictly verify standard `.zip` archives (`te-plugin-sync-<version>-<target>.zip` for `windows-x64`, `linux-x64`, `macos-arm64` with automatic `program = te-sync.exe` on Windows and `0755` executable mode on Unix, plus data-pack `.zip`s such as `te-plugin-example-pack-1.0.0.zip`).
  - Integrate `scripts/package-plugins.py self-test` into `ci.yml` and build/verify/attach platform `te-sync` plugin `.zip`s and `example-pack` `.zip` into `release.yml` (`SHA256SUMS` and GitHub Releases).
  - Add `author` and `homepage` metadata to `plugins/sync/plugin.ini` and `plugins/example-pack/plugin.ini`.
- Sync plugin (`te-sync`) follow-up enhancements & three-platform GUI integration (ADR-0028):
  - Sync custom Zhuyin keymap files (`keymaps/<name>.ini`, create/edit/delete, up to 64 files × 64 KiB) alongside `settings.ini`, `user-phrases.txt`, and `user-english.txt`.
  - Add selective sync toggles (`settings`, `keymaps`, `custom_words`, `learned`), local-only key preservation (`local_settings`, defaulting to `font_scale`, `preset`, `punctuation_preset` alongside immutable local `disabled_plugins`), `te-core::settings` local-key merge & normalized-hash helpers (editing local-only keys never bumps snapshot versions or triggers uploads), `config show|set`, `group-exists folder|hub`, `--stdin-secrets`, and complete `--json` output across `te-sync` commands; switch snapshot tracking to two-phase change detection so remote files win cleanly when re-enabling categories or joining.
  - Export `te_settings_editor_plugin_program_path` in C ABI (`te-capi` + regenerated `te_ime.h`) and add a **「設定同步…」** modal dialog/sheet inside the **「外掛」** tab on Windows Win32 (`sync_client.rs` + `sync_dialog.rs`), Linux GTK 4 (`sync_model.{h,c}` + `sync_dialog.{h,c}`), and macOS SwiftUI (`SyncModel.swift` + `SyncClient.swift` + `SyncSettingsView.swift`), calling `te-sync` out-of-process with `--json` and `--stdin-secrets`. Windows/Linux builds, the macOS build and tests in CI, unit/integration tests, and unpacked CLI E2E verified; macOS Keychain, Linux Secret Service, live autostart schedules, actual cloud/Worker sync, and live GUI hands-on remain unverified on target desktops.
  - Protect group keys and hub secrets with OS-native credential storage without adding dependencies: Windows DPAPI (`CryptProtectData`), macOS Keychain (`/usr/bin/security`), and Linux Secret Service (`secret-tool`), with automatic upgrade from legacy plaintext `sync.ini` and `0600` file fallback on headless systems (`TE_SYNC_KEYRING=file`); `te-sync forget` clears keyring entries.
  - Grant Windows AppContainer read ACL on the `te.ime` folder after `te-sync` writes synced files so Store apps can read settings and dictionaries on newly initialized devices.
  - Add `--version` (`-V`), `--json` output across subcommands, and `te-sync autostart enable|disable|status` (Windows Task Scheduler via `conhost --headless`, macOS LaunchAgent, Linux systemd user timer). Windows DPAPI/ACL and Linux container builds verified; macOS Keychain, Linux Secret Service, and live autostart execution remain unverified on target desktops.
- Plugin management Phase 0 & English data packs (ADR-0043):
  - Extend `plugin.ini` (still `format = 1`) with optional `author`, `homepage` (validated `http(s)://`), and data-pack `english_phrases` (same format as `user-english.txt`, up to 4 MiB; data packs may declare `phrases`, `english_phrases`, or both). Data-pack English words fill candidates and Tab completion after user words and the built-in SCOWLv2 list without overriding either, and hot-reload on refresh.
  - Add zero-dependency offline plugin inspection, whitelisted atomic folder install, and safe removal in `te-core::plugins` (`inspect_folder`, `install_from_folder`, `remove`).
  - Extend C ABI `TePluginInfo` with `license`, `author`, `homepage`, and `description`, and add `te_settings_editor_reload_plugins`, `te_settings_editor_inspect_plugin_folder`, `te_settings_editor_install_plugin_folder`, `te_settings_editor_remove_plugin`, and `te_settings_editor_plugin_error` (`TE_PLUGIN_INSTALL_*`).
  - Update macOS SwiftUI, Linux GTK 4, and Windows Win32 settings windows' "外掛" tab to display each plugin's license, author, description, and homepage, support "從資料夾安裝外掛…" (with confirmation and security warnings for `program` plugins; macOS also supports folder drag-and-drop), "重新整理", and "移除…", and lift the Windows 12-plugin display cap. Four-platform hands-on GUI/typing and Windows MSVC build not yet verified on target hardware.
- Complete English word selection & learning (ADR-0038 Phase 4):
  - Learn chosen/completed English words on commit into `learned/en-words.txt` and `learned/en-journal-<PID>.txt` (separate 10,000-word quota, logical-clock decay & `Shift+Delete` tombstones), support custom English words in `user-english.txt` (up to 1 MiB) as Layer 1 candidates, and include English learned words in "Forget learned words" (`te_user_words_forget`).
  - Sync `user-english.txt` and learned English words (including tombstones and global resets) in `te-sync` using a backward-compatible optional snapshot section (`learned_en`).
  - Add remaining ADR-0038 & ADR-0019 settings: `english_popup_auto` (auto-open English candidates without Space paging, digit `1–9` fallback when select keys are letters, suppressed in Code mode), `english_select_append_space` (`off`/`smart`/`on`), `english_learning`, `english_in_english_mode` (suppressed in Code mode), `smart_english` (`off` disables Smart English detection/splitting with same-slot Zhuyin replacement and clears invalid completed syllables), and `bare_initial` (`english`/`zhuyin`).
  - Add all 10 English & Smart-mode controls to the "詞庫與英文" tab across macOS SwiftUI, Linux GTK 4, and Windows Win32 settings windows. Four-platform hands-on typing/GUI and Windows MSVC build of the updated settings window not yet verified on target hardware.

### Fixed

- macOS: add `CFBundleIconFile` (`AppIcon`) to `Info.plist` and generate a full 10-size `AppIcon.icns` during `frontends/macos/build.sh` so `TeIME.app` displays the dark rounded "te" icon in Finder, Launchpad, and System Settings instead of the generic placeholder grid icon (installed bundle & `NSWorkspace` resolution verified; Finder/System Settings visual confirmation pending).

## [0.1.0-beta.6] - 2026-12-17

第六個測試版，還不建議日常使用（[發佈說明](docs/releases/v0.1.0-beta.6.md)）。

### Added

- Support developer **Code mode** as an overlay above Smart/English modes with automatic switching on built-in IDEs/editors/terminals (`code_mode_auto_ide`), entry mode choice (`code_mode_entry = smart | english` with per-app `:smart`/`:english` suffixes and leave-restore), Vim-friendly `Esc` / `Ctrl+[` switch to English (`code_vim_mode`), and custom include/exclude wildcard app lists (`code_mode_apps`, `code_mode_exclude_apps` supporting general `*` wildcards) (ADR-0042).
- Add `key.global.toggle_code_mode` (default unbound) and `key.comp.commit_raw` (default `ctrl+shift+enter`) to commit the exact typed keys of a composition without learning (ADR-0042).
- Export Code mode, app pinning, and built-in IDE list APIs in the C ABI (`te_engine_code_mode`, `te_engine_set_code_mode`, `te_engine_set_terminal`, `te_engine_app_id`, `te_engine_code_app_rule`, `te_engine_code_app_entry`, `te_engine_pin_code_app`, `te_builtin_ide_app*`, `te_code_app_is_builtin`, `te_settings_editor_recent_app*`, `te_settings_editor_code_app*`), plus in-menu per-app pin/exclude actions and native app pickers across macOS (`.app` picker, drag-and-drop, running/recent apps), IBus (`has-focus-id` + `IBUS_INPUT_PURPOSE_TERMINAL`), Fcitx5, Linux GTK 4 settings (`GAppInfo` & file picker), and Windows TSF/settings (modal manager with running windows & `.exe`/`.lnk` picker). Windows MSVC build (`#[cfg(windows)]`) and 4-platform hands-on typing not yet verified on target hardware.
- Support 41-key Zhuyin layouts (`standard`, `eten41`, `ibm`, and `custom:<name>` under `<dir>/keymaps/<name>.ini`) via `zhuyin_layout` and Smart-mode letter-tone key deferral/protection (e.g. IBM `m`) against `word_list` collisions (ADR-0037, ADR-0041).
- Support `punctuation_preset` (`standard` and `mac`, with `mac` as the macOS default: `\`→`、`, `'`/`"` ASCII, `Option+;`→`；`, `Option+-`→`—`, `Option+Shift+,/.`→`《》`) plus `punct.<key>` and `mod_punct.<combo>` custom punctuation overrides (ADR-0037, ADR-0041).
- Add `Option+Shift+H` (`alt+shift+h`) to the punctuation width toggle dropdown in the macOS, Linux GTK 4, and Windows settings windows (default remains off).
- Add Zhuyin layout picker, Keymaps folder button, punctuation preset picker, and dynamic punctuation mark checkboxes to all three platform settings windows.
- Export `TeZhuyinLayout`, `TePunctuationPreset`, `te_zhuyin_layout*`, `te_punctuation_preset*`, `te_settings_editor_punctuation_mark*`, `te_settings_editor_custom_layout*`, and `TE_PROBLEM_INVALID_KEYMAP` / `TE_PROBLEM_PUNCTUATION_ON_ZHUYIN_KEY` in the C ABI.
- 英文補全（ADR-0038 第二部分）：智慧模式打英文時，讀音提示的位置顯示一個以它開頭、比較長的英文字（↓ 列出的第一個英文候選，例如打 `appl` 顯示 `apple`），按 Tab，或在組字結尾按 →，就換成那個字並定案。設定檔新增 `english_autocomplete`（預設 `on`）與 `english_min_chars`（1–5，預設 2），按鍵表新增 `key.comp.accept_completion`（預設 `tab`）；設定視窗還沒有這兩個選項。C ABI 新增 `te_engine_completion`，四個前端都改成讀音是空的時候顯示它；`te-core` 新增 `Engine::completion`、`set_english_autocomplete`、`set_english_min_chars` 與 `EnglishWords::first`。各平台實機未確認。
- 英文候選（ADR-0038 第一部分）：智慧模式打英文時按 ↓ 列出英文單字，選中的詞取代那段英文。先列詞表裡同一個字的正確寫法（`iphone` → `iPhone`、`cia` → `CIA`、`dont` → `don't`），再列以它開頭、比較長的字，跟著打的大小寫（`App` → `Apple`、`APP` → `APPLE`），依常用程度排序，最多 45 個。游標在組字區裡的一段英文之中或後面時也可以按 ↓。詞表是內建 SCOWLv2 的 size 35／50／60，安裝檔約大 1.1 MB。設定檔新增 `english_candidates`（預設 `on`）與 `english_case_variants`（`canonical`、`all`、`off`；預設 `canonical`），設定視窗還沒有這兩個選項。英文候選用現有的候選窗與 `te_engine_candidate*`，C ABI 介面不變；`te-core` 新增 `english` 模組（`EnglishWords`、`CaseVariants`）與 `Engine::set_english_words`、`set_english_candidates`、`set_english_case_variants`，`te-data` 新增 `english_words`。還沒有補全（Tab）、記住選過的英文詞與自訂英文詞。macOS 已在實機確認，Windows 與 Linux 實機未確認。
- 自訂按鍵（ADR-0035 第一期；Shift 的比對見 ADR-0039）：設定檔新增 `preset`（按鍵的內建風格：`pc` 是之前的按鍵，`mac` 見下一項）與 23 個 `key.<範圍>.<動作>`，例如 `key.comp.commit = enter, ctrl+m`、`key.cand.next = j`、`key.global.toggle_mode = tap:ctrl_l`，可以改組字時的送出、清除、刪除、游標移動、標記、加入自訂詞、開候選窗，候選窗的移動、翻頁、選擇、關閉、遺忘，以及切換中英、切換全形／半形標點的按鍵。按鍵可以用 F1–F24、Insert、單按左右 Ctrl；寫了 `key.global.*` 就取代 `shift_toggle`、`punctuation_toggle_key`。沒寫的動作照舊，設定檔只記你自己設的 `key.*`，設定視窗存檔時不會加上。送出、清除、刪除、候選窗的選擇與關閉至少要留一個鍵，否則那一行略過、照舊用預設的鍵並記在 runtime log。Windows 的設定視窗可以設定（見下方「Windows 設定視窗」）；macOS 與 Linux 的設定視窗列出每個動作的鍵，還不能改。寫法見 `docs/settings.md` 的「按鍵」。各平台實機未確認。
- Mac 鍵盤的按鍵風格（ADR-0040）：`preset = mac`（設定視窗的「按鍵的風格」顯示「Mac 鍵盤」）是 `pc`（「PC 鍵盤」）的所有鍵，再加上 macOS 文字欄位的 Control 編輯鍵：組字時 ⌃A、⌃E 到開頭、結尾，⌃B、⌃F 左移、右移，⌃H、⌃D 刪除游標前、後的字，⌃N 開候選窗；候選窗 ⌃N、⌃F 下一個，⌃P、⌃B 上一個，⌃A、⌃E 第一個、最後一個，⌃V 下一頁，⌃H、⌃D 關閉，⇧⌫ 忘掉學習詞。macOS 預設 `mac`，Windows 與 Linux 預設 `pc`，三個平台都能選另一個。在 Windows、Linux 選 `mac` 時，⌃A、⌃F、⌃N、⌃P、⌃V 在按鍵分頁標成「注意」（常見的 app 快捷鍵）。`te-core` 的 `Preset::Default` 改成 `Preset::Pc` 與 `Preset::Mac`，`Settings::defaults` 依平台選風格；C ABI 的 `te_preset_count` 是 2，依序是 `pc`、`mac`。macOS 已在實機確認（MacBook 的 Fn 組合與設定視窗的選單未確認），Windows 與 Linux 實機未確認。
- 候選窗與切換的選項（ADR-0035 決策 9）：設定檔新增 `candidate_select_keys`（選字鍵，例如 `asdfghjkl`，個數就是每頁的候選數；預設 `123456789`）、`candidate_anchor`（↓ 列出游標後或到游標為止的詞；預設 `auto` 照舊）、`cursor_after_choose`（選字後游標移到詞後面；預設 `stay` 照舊）、`mode_switch_composition`（用按鍵切換中英時組字保留、先送出或清除；預設 `keep` 照舊）、`switch_notice`（游標旁的中／英、全／半通知；預設 `on`）。四個前端的候選窗改顯示核心給的選字鍵，放開單按的 Shift 或 Ctrl 而切換了模式時也重畫組字。C ABI 新增 `te_engine_candidate_label`（第 i 個候選的選字鍵）與 `te_engine_switch_notice`；`te-core` 新增 `keymap::SelectKeys`、`CandidateAnchor`、`CursorAfterChoose`、`ModeSwitchComposition`，`CandidatePage` 多了 `labels`。三個設定視窗都有這些項目；各平台實機未確認。
- Windows 設定視窗（ADR-0036 第二期）：
  - 分成「一般」「按鍵與快捷鍵」「標點」「詞庫與英文」「外掛」五個分頁，Ctrl＋Tab、Ctrl＋Shift＋Tab（或 Ctrl＋PgDn、Ctrl＋PgUp）換頁。多了按鍵的風格、選字鍵（`123456789` 或 `asdfghjkl`）、↓ 列出的詞、選字後的游標、用按鍵切換時的組字與切換通知的選項。
  - 「按鍵與快捷鍵」分頁每個動作一列：按「錄製」再按下要用的鍵（只按一下左右 Shift 或 Ctrl 也可以，錄製時 te.ime 不會組字），「其他…」移除鍵、全部清除或加入單按的修飾鍵，「還原」回到風格的鍵，「只重設按鍵」全部還原。不能用的鍵直接拒絕，和其他動作衝突時問要不要改給這個動作，系統保留或會擋住其他用法的鍵先確認；每一列下面列出檢查到的問題。寫了 `key.global.*` 時，「單按 Shift 切換中英」與標點的快捷鍵選單不能選。
  - 設定檔有讀不懂或沒有用到的行時，視窗上方顯示「設定檔有 N 處沒有使用」，「查看」列出行號與原因，可以接著開啟設定檔。
  - 「全部重設…」先備份成 `settings.ini.bak` 再還原成預設。「匯出設定…」匯出全部或只有按鍵與標點（外掛的開關預設不匯出）；「匯入設定…」先列出會改變的設定、略過的行與新的按鍵問題，同意後備份再寫入。格式見 `docs/settings.md` 的「重設、匯出與匯入」。
  - 錄製時 te.ime 開著的情況、檔案對話框與螢幕報讀還沒有實機確認。
- macOS 與 IBus／Fcitx5 的設定視窗（ADR-0036 第二期）：
  - 和 Windows 一樣分成五個分頁（macOS 是視窗上方的分頁，Linux 是左側的清單），多了按鍵的風格、選字鍵、↓ 列出的詞、選字後的游標、用按鍵切換時的組字與切換通知的選項。
  - 「按鍵與快捷鍵」分頁列出每個動作的鍵與檢查到的問題（不能用、衝突、系統保留、注意），還不能錄製；要改按鍵請用文字編輯器打開設定檔。「只重設按鍵…」把所有動作與選字鍵還原成風格的鍵。
  - 「一般」分頁的「全部重設…」先備份成 `settings.ini.bak` 再還原成預設。設定檔有沒有使用的行時，視窗上方顯示「設定檔有 N 處沒有使用」，「查看…」列出行號與原因，可以接著打開設定檔。
  - 標點快捷鍵的名稱改由核心產生：macOS 是「⌃⇧.」這種寫法，Linux 是「Ctrl＋Shift＋.」。
  - Linux 的視窗已在容器的虛擬畫面看過，macOS 的已在 Mac 上建置；兩者都還沒在桌面上實機確認。
- `te-core`：`keymap::Recorder`（錄製按鍵：第一個組合鍵，或單獨按下放開的修飾鍵）、`settings::Section`（設定所在的分頁，也是匯出的部分）、`Platform::ALL`／`name`／`label`；匯出與匯入的 `Settings::export`、`settings::read_import`、`preview_import`（`ImportPreview`）、`import`、`ImportError`、`EXPORT_MAGIC`、`EXPORT_SECTIONS`。
- 給設定視窗用的按鍵檢查、重設與設定問題（ADR-0035 決策 6、8、10；三個設定視窗都用到）：
  - `te-core` 新增 `keycheck` 模組：按鍵設定分成禁止（情境不能用的鍵、必要動作沒有鍵）、衝突（同一情境的兩個動作用同一個鍵、候選窗的鍵和選字鍵重複）、系統保留（Windows、macOS、GNOME／IBus、Fcitx5 預設會先拿走的鍵，清單見 `docs/settings.md` 的「按鍵」）與遮蔽（全域的鍵擋住其他情境、候選窗的鍵不再打字、常見的 app 快捷鍵）四級；`KeyTrigger::label` 產生各平台的顯示文字（Windows「Ctrl＋Shift＋.」、macOS「⌃⇧.」）。
  - 重設：`Settings::reset_value`（單一設定還原成預設，按鍵還原成風格的鍵後存檔時那一行改成註解）、`reset_keys`（所有 `key.*` 與 `candidate_select_keys`）、`settings::reset_all`（先在 `settings.lock` 內把原檔複製成 te.ime 資料夾裡的 `settings.ini.bak`，自訂詞與記住的詞不動）。
  - `SettingsFile::problems` 保留上次讀檔沒有用到的行（行號、截斷的設定名稱、種類與說明，不含值）；多了「檔案超過 64 KiB」與「讀不到檔案」兩種。
  - C ABI 新增 `te_action_count`／`te_action`、`te_preset_count`／`te_preset`、`te_settings_editor_check_all`／`check_keys`／`finding`（`TE_FINDING_*`）、`te_settings_editor_key_label`、`te_settings_editor_problem_count`／`problem`（`TE_PROBLEM_*`）、`te_settings_editor_reset`／`reset_keys`／`reset_all`，以及 `TE_CONTEXT_*`。
- `te-core` 新增 `keymap` 模組（`Action`、`KeyTrigger`、`Keymap`、`Preset`）與 `Engine::set_keymap`；`Key` 新增 `Insert`、`Function`、`Control`、`Alt`、`Super`、`CapsLock`。C ABI 新增 `TE_KEY_INSERT`、`TE_KEY_FUNCTION`（`codepoint` 是 1–24 的編號）、`TE_KEY_CONTROL_LEFT`／`_RIGHT`、`TE_KEY_ALT_LEFT`／`_RIGHT`、`TE_KEY_SUPER_LEFT`／`_RIGHT`、`TE_KEY_CAPS_LOCK`，`TE_KEY_MODIFIER` 只剩其他修飾鍵（Fn、Meta、Hyper 等）。Windows、macOS、IBus、Fcitx5 四個前端送出這些按鍵（Windows 以延伸鍵旗標分辨左右 Ctrl、Alt；macOS 是 F1–F20，PC 鍵盤的 Insert 在 macOS 是 Help 鍵，當成 Insert），單按 Ctrl 放開時切換的模式或標點寬度和單按 Shift 一樣顯示。

### Changed

- 智慧模式：只有一個裸聲母（`a`、`c`、`s` 等單獨不成音節的聲母鍵，以及 `1`、`2`）就按 Space 時是英文，不再打出注音符號本身：`this is a book` 不會變成 `this is ㄇbook`（ADR-0019 決策 8，維護者決定）。`t`、`g` 這類本身是音節的鍵（吃、詩）與聲母後面還有韻母的讀音照舊；「ㄏㄏ」這類用法暫時打不出來。打出注音符號的做法留在 `te-core` 的 `BareInitial::Zhuyin`（`Engine::set_bare_initial`），還沒有設定可以選。各平台實機未確認。
- macOS：組字或候選窗開著時，⌃A、⌃E、⌃B、⌃F、⌃N、⌃P、⌃H、⌃D、⌃V 與 ⇧⌫ 改做 Mac 鍵盤風格的動作（見上面的「Mac 鍵盤的按鍵風格」），不再先照原樣送出組字再交給 app；其他 ⌃／⌥ 組合鍵照舊。要原本的行為，把「按鍵的風格」改成「PC 鍵盤」（`preset = pc`）。已在實機確認（改成 `pc` 以設定檔確認，設定視窗的選單未確認）。
- `te-core` 的 `ShiftSide` 改名 `Side`（左右 Ctrl、Alt、Super 共用）；`Engine::set_shift_toggle`、`Engine::set_punctuation_toggle_key` 改成設定 `key.global.toggle_mode`、`key.global.toggle_punctuation` 這兩個動作的按鍵。

### Fixed

- Map all 47 physical `kVK_ANSI_*` virtual key codes directly in the macOS frontend so non-ANSI (e.g. JIS) keyboards do not misplace symbol keys under `overrideKeyboard` (ADR-0041).
- 智慧模式正在打的英文按 ↓ 時，畫面沒有變化，英文卻被切斷：後面接著打的字母變成新的一段，注音也會分開判斷。現在 ↓ 列出英文候選；沒有候選時不做事，英文保持原樣（ADR-0038 決策 1）。
- `te-sync` 把其他裝置的設定整份取代 `settings.ini` 時沒有拿 `settings.lock`，可能和同時存檔的設定視窗或快捷鍵互相蓋掉。現在在鎖內讀本機的外掛開關、寫入並改名；te.ime 正在存檔時這一輪同步回報錯誤，下一輪再同步設定檔。`te-core` 新增 `settings::hold_lock`。
- 用快捷鍵或選單切換全形／半形標點時，設定檔裡其他設定的行會被改寫成標準寫法（`yes` 變成 `on`，不合法的值變成預設值）。現在快捷鍵、選單與三個設定視窗存檔時只改有變的設定那幾行（ADR-0034 決策 5）。
- 兩個程式幾乎同時存檔時（例如設定視窗與另一個 app 的快捷鍵），可能共用同一個暫存檔，或把對方剛寫的值蓋回去。現在存檔前先拿 te.ime 資料夾裡 `settings.lock` 的鎖，輪流寫入；`te-core` 新增 `SettingsFile::reload`。
- Windows 設定視窗：
  - 用滑鼠點只露出一半的項目時，頁面先捲動，這次點擊可能沒作用。現在只有用 Tab 或快速鍵移動時才自動捲動。
  - 精確式觸控板與無段滾輪的小幅捲動會被忽略，現在累積起來捲動。
  - 拖到 DPI 不同的螢幕時，視窗高度依新螢幕的工作區計算，不會超出畫面；底部按鈕區重畫。
  - 按「套用」後顯示重新讀到的設定檔內容，下一次套用以它為準。
- IBus／Fcitx5 的設定視窗：切回視窗時，選項沒變的下拉選單不再重建，切回視窗的那一下點擊不會被打斷。

## [0.1.0-beta.5] - 2026-12-14

第五個測試版，還不建議日常使用（[發佈說明](docs/releases/v0.1.0-beta.5.md)）。

### Added

- Fcitx5：在 Fcitx5 設定工具（`fcitx5-configtool`、KDE 系統設定的 Fcitx 5）的輸入法清單選 te.ime 按「設定」，會打開 te.ime 的設定視窗（ADR-0030 決策 4）。設定工具 5.1.6 起直接打開；Ubuntu 24.04 的 5.1.4 先開一個只有「te.ime 設定」一列的對話框，按那一列的按鈕才打開。te.ime 不在 Fcitx5 裡另存任何設定。桌面上實機未確認。
- 內建詞 bigram 資料與轉換（ADR-0031）：`data/bigram/` 收錄由 Tatoeba（CC BY 2.0 FR）、Common Voice zh-TW（CC0）、中文維基新聞（CC BY 4.0／2.5）與行政院即時新聞（OGDL 第 1 版＋第 9 條）統計出的 713,123 個衍生詞對（以 CC BY 4.0 釋出，全文見 `LICENSES/CC-BY-4.0.txt`，各平台安裝檔隨附 `data/bigram/LICENSE.txt` 與 `NOTICE` 署名）。`te-data` 建置時直接嵌入內建詞庫，轉換連前一個詞一起比較（每段讀音取最常見的 16 個詞，組字開頭當作句首，含「她」「妳」「它」的詞照「他」「你」計算），選定的詞、學到的詞與資料包的片語也當作後面的前一個詞（多音節使用者詞與資料包片語連詞對路徑一起比較）；評測集由 119／140（2.6%）提升至 127／140（1.6%）。
- 基礎編輯鍵、候選雙向翻頁與左文脈候選排序（ADR-0032、ISSUE-0016）：組字區支援 `Delete`（向後刪除游標處單位並釋放重疊固定選字）、`Home`／`End`（跳至組字開頭／結尾）；候選窗支援 `PageDown`／`PageUp` 與 `Shift+Space` 雙向翻頁（不觸發單按 Shift 切換中英）、`Home`／`End` 跳至首末項，以及單純 `Delete` 關閉清單。詞庫有詞對時，開啟候選窗對同長度的內建詞依左側前一個詞的詞對分數重排（使用者詞仍排最前）。`Key` 與 C ABI 新增 `Delete`（`TE_KEY_DELETE`）、`Home`（`TE_KEY_HOME`）、`End`（`TE_KEY_END`）、`PageUp`（`TE_KEY_PAGE_UP`）、`PageDown`（`TE_KEY_PAGE_DOWN`），Windows／macOS／IBus／Fcitx5 四個前端同步映射按鍵。
- 上下文改選記憶、邏輯時鐘衰減與就地加刪詞（ADR-0033）：
  - 選字送出時以同一邏輯時鐘同時記錄一般學習詞與 `(前詞, 讀音) → 詞` 上下文覆寫，讓不同語境下的同音改選互不覆蓋（並可自行覆寫多音字句首轉換）。
  - 學習詞改依邏輯間隔 `age` 與次數 `count` 套用二次衰減（僅選過 1 次的誤選約 173 次選字後不再蓋過內建轉換，仍留在候選窗前段）；`user-phrases.txt` 自訂詞永不衰減。
  - 組字區 `Shift+←`／`Shift+→` 標記片段＋`Enter` 直接將已轉換詞句加入 `user-phrases.txt` 並立即生效（`Esc` 只清除標記），`Engine::selection()` 回傳標記字元範圍；候選窗對高亮學習詞按 `Shift+Delete` 可就地遺忘並寫入 `count = 0` 墓碑，保留 `# te.ime user dictionary 1` 格式向下相容，並可透過 `te-sync` 跨裝置同步。
  - 四個前端把 `Shift+←`／`Shift+→` 標記的片段畫出來，不再只看得到游標移動：macOS 粗底線、Windows 粗實線底線、IBus 雙底線並在提示框顯示「標記：<詞>」（GNOME 的 Wayland 工作階段不畫組字的底線）、Fcitx5 反白。C ABI 新增 `te_engine_selection`（標記段在 `te_engine_preedit` 裡的 UTF-8 位元組範圍）。macOS 與 Windows 的記事本已實機確認，IBus、Fcitx5 還沒在桌面上確認。
- 智慧模式標點的全形／半形、個別符號與切換快捷鍵（ADR-0034）：
  - 設定檔新增 `half_width_punctuation`（全形標點開著時仍打半形的符號，例如 `（ ） ～`）與 `punctuation_toggle_key`（切換全形／半形的快捷鍵，例如 `ctrl+.`、`shift+space`；**預設沒有**）。快捷鍵只在智慧模式作用，切換的狀態所有程式共用，並寫進設定檔的 `chinese_punctuation`（選單切換也一樣），設定視窗的「全形標點」開關因此顯示目前的狀態、重新開機後保留；Windows 的 Store app 等 app container 寫不了設定檔，在那裡切換只改目前的狀態。
  - 三個設定視窗存檔時只寫入在視窗裡改過的設定，開著的視窗不會把快捷鍵剛寫的值蓋回去；視窗取得焦點時重讀設定檔（Windows 只在沒有未套用的改動時），macOS 在快捷鍵或選單切換時就更新。`te-core` 新增 `settings::save_value`、`settings::save_changes`；C ABI 的 `te_settings_editor_save` 改成只寫入改過的設定，存檔後編輯器的內容就是設定檔的內容。
  - Windows、macOS、IBus／Fcitx5 的設定視窗在「標點」區加上 14 個符號的核取方塊（勾選是全形）與快捷鍵下拉選單（不使用、Ctrl＋.、Ctrl＋Shift＋.、Ctrl＋Shift＋,、Shift＋Space，設定檔手寫的其他組合也會列出）。
  - 按快捷鍵後游標旁顯示「全」或「半」（Windows、macOS，和切換中英的「中」「英」一樣）；IBus、Fcitx5 在讀音提示的位置顯示「全形標點」或「半形標點」到下一個按鍵；Windows 工作列按鈕的右鍵選單、macOS 輸入法選單、IBus 輸入來源選單、Fcitx5 選單多了可勾選的「全形標點」。
  - C ABI 新增 `TE_PUNCTUATION_FULL_WIDTH`／`TE_PUNCTUATION_HALF_WIDTH`、`te_engine_punctuation`、`te_engine_set_punctuation`、`TePunctuationMark`、`te_punctuation_mark_count`、`te_punctuation_mark`、`te_settings_editor_punctuation_half_width`、`te_settings_editor_set_punctuation_half_width`；`te-core` 新增 `punctuation` 模組（`MARKS`、`MarkSet`）與 `Hotkey`。
  - IBus 與 Fcitx5 的「全形標點」／「半形標點」只在提示框空著時顯示，不蓋掉讀音（IBus 還有「標記：<詞>」）。
  - Windows（記事本、Microsoft Store）與 macOS 已實機確認，含快捷鍵與選單寫入設定檔；IBus、Fcitx5 還沒在桌面上確認。
- 核心效能改善（ISSUE-0018）：`Engine::preedit_with_cursor()` 單次轉換同時回傳組字字串與游標位置，`te-capi`、Windows 前端與評測工具改用此介面減少每鍵重複轉換。

### Changed

- 詞庫格式第 2 版（ADR-0031）：相同文字共用一個詞編號，加上詞對區段。`te-dict build` 一律寫第 2 版；之前建的第 1 版檔案照樣可以讀，當成沒有詞對。
- `chinese_punctuation = off`（半形）時，Shift＋, Shift＋. Shift＋' 打 `,` `.` `;`，不再是 `<` `>` `"`（ADR-0034）：智慧模式要打 `< > "` 請切到英文模式。其他符號鍵照舊是按鍵本身的字元。
- `UserDictionary` 學習紀錄檔案在沿用 `# te.ime user dictionary 1` 標頭下擴充選用第 5 欄（前詞上下文）與 `count = 0` 單詞刪除墓碑；`te_user_words_forget` 回傳的清除數含上下文覆寫與一般學習紀錄。

### Fixed

- Windows：設定視窗比螢幕的工作區高時（加上「標點」區後 100% 縮放是 902 px；1080p 配 125% 以上縮放、或裝了外掛時更容易發生），底部的「確定」「取消」「套用」會被工作列蓋住。現在視窗最高到工作區，設定可以用捲軸、滑鼠滾輪捲動，按 Tab 移到看不到的項目時自動捲過去，底部的按鈕固定在下方；滾輪經過下拉選單時捲動頁面，不會改到選項。
- `scripts/linux-deps.sh` 加上 `file`：CPack 打包 `.deb` 時算共用函式庫依賴要用，之前只裝了這些依賴的環境（例如開發容器）執行 `scripts/linux-package.sh` 會失敗。

## [0.1.0-beta.4] - 2026-12-12

第四個測試版，還不建議日常使用（[發佈說明](docs/releases/v0.1.0-beta.4.md)）。

### Added

- Linux：設定視窗（ADR-0030），IBus 與 Fcitx5 共用。IBus 從 GNOME 頂列輸入來源選單的「te.ime 設定…」或 GNOME「設定 → 鍵盤 → 輸入來源」打開，Fcitx5 從 te.ime 作用中時 Fcitx5 選單的「te.ime 設定…」打開；項目同 Windows 與 macOS（中英切換、模式、標點、記住選過的詞與清除、外掛的開關與「打開外掛資料夾」、用文字編輯器打開設定檔），沒有字級。改了就存，各程式切換視窗後生效。IBus 的「每個程式各自記住」在視窗裡寫成「每個輸入框各自記住」（IBus 不提供程式名稱）。兩個 `.deb` 各裝一份（`/usr/libexec/ibus-setup-teime`、`/usr/libexec/te-ime-fcitx5-settings`），新增依賴 GTK 4（≥ 4.10）。桌面上實機未確認。
- IBus、Fcitx5：輸入法圖示，和 Windows、macOS 相同的深色圓角方塊上的白色「te」（beta.3 之前沒有圖示）。兩個套件各以自己的檔名安裝到圖示主題（`ibus-teime.svg`、`fcitx-teime.svg`），可以同時安裝；IBus 元件描述以完整路徑指向它，Fcitx5 以圖示名稱 `fcitx-teime`。容器裡確認安裝位置與描述檔，桌面上的顯示未確認。

## [0.1.0-beta.3] - 2026-12-12

第三個測試版，還不建議日常使用（[發佈說明](docs/releases/v0.1.0-beta.3.md)）。

### Added

- 授權合規檢查（ADR-0022）：`REUSE.toml` 標示每個檔案的授權（本專案的檔案是 Apache-2.0，小麥注音的資料檔是 MIT，SCOWL 的詞表是 SCOWL 自己的授權），`LICENSES/` 放授權全文，`reuse spdx` 可以產生整個 repo 的 SPDX 清單；`deny.toml` 規定 Rust 依賴只能是 Apache-2.0、MIT、Unicode-3.0 授權，同一個 crate 不能有兩個版本，只能來自 crates.io。CI 每次 push／PR 執行 `reuse lint` 與 `cargo deny check`（RustSec 安全公告的檢查失敗時不擋合併）。安裝檔與執行時的行為不變。
- 使用者設定（ADR-0023）：四個平台共用的設定檔 `settings.ini`（Windows 在 `%APPDATA%\te.ime\`、macOS 在 `~/Library/Application Support/te.ime/`、Linux 在 `~/.config/te.ime/`）。可以設定單按哪一個 Shift 切換（`shift_toggle`）、Shift 按住多久以內算單按（`shift_tap_timeout_ms`）、Caps Lock 是只鎖大寫還是一律英文小寫（`caps_lock`）、中英模式所有 app 共用還是每個 app 各自（`mode_scope`）、啟動時的模式（`default_mode`）、中文標點（`chinese_punctuation`）、Ctrl＋符號全形標點（`ctrl_punctuation`）、提示框與候選窗的字級（`font_scale`，Windows 與 macOS）。改完切回 app 就生效；沒有設定檔時行為和之前相同。說明在 [docs/settings.md](docs/settings.md)。各平台實機未確認。
- 智慧模式的 Ctrl＋`,` `.` `'` `;` `/` 與 Ctrl＋Shift＋`1` 打「，。、；？！」（需求 F-10），在設定裡開啟（預設關閉：會搶走 app 的快捷鍵，例如編輯器的 Ctrl＋/）。中文標點也可以關掉，關掉時智慧模式的符號鍵打半形。`te-core`：`Engine::set_ctrl_punctuation`、`Engine::set_chinese_punctuation`、`zhuyin::ctrl_punctuation`。
- `te-core`：`settings` 模組（`Settings`、`SettingsFile`、`Platform`、`ModeScope`）與 `Engine::apply_settings`。C ABI：`te_settings_refresh`、`te_engine_apply_settings`、`te_engine_set_app`、`te_settings_mode_scope`、`te_settings_default_mode`、`te_settings_font_scale`、`te_settings_path`、`TE_MODE_SCOPE_GLOBAL`／`TE_MODE_SCOPE_APP`；`mode_scope = app` 時 `te_engine_mode`／`te_engine_set_mode` 讀寫該 app 的模式，預設的 `global` 行為不變。
- Windows：設定程式 `te-settings.exe`（原生視窗），從工作列「中／英」按鈕右鍵選單的「設定…」（原本是灰色的「設定」）或開始功能表的「te.ime 設定」開啟。`install.ps1` 一併安裝並建立捷徑，`-Uninstall` 移除捷徑、保留使用者的設定檔；發佈 zip 也包含它。Store app 裡選單的「設定…」是灰色的。安裝後的實機未確認。
- macOS、IBus、Fcitx5：取得焦點時讀設定檔（還沒有設定介面）。macOS 以 app 的 bundle ID、Fcitx5 以程式名稱區分「每個 app 各自」的模式，IBus 是每個輸入框各自。
- 記住選過的詞（四個平台，預設開啟；ADR-0025）：組字送出時記住在候選窗選過的詞，下次同一個讀音優先用最近選的那個，候選窗也把它排在第一個；只在同一個讀音生效，學了「妳」以後「你好」照舊。記住的詞存在 te.ime 資料夾的 `learned` 資料夾（最多 10,000 個），同一台電腦上所有用 te.ime 的程式共用，切換視窗時讀入別的程式剛記住的詞。Windows 的 Store app 讀得到其他程式記住的詞，但在 Store app 裡選的只記在那個 app 裡。說明見 [docs/settings.md](docs/settings.md)。已在 Mac 實機確認選過的詞下次優先、結束程式再開之後仍記得，Windows 記事本確認選過的詞下次優先，其他平台未確認。
- 自訂詞：te.ime 資料夾的 `user-phrases.txt`，每行 `詞<Tab>讀音`，存檔後切換視窗就生效。已在 Mac 實機確認。
- 設定 `learning`（`on`／`off`）與 Windows 設定程式的「記住在候選窗選過的詞」勾選框：關掉後不再記新的詞，已記住的照樣使用。
- `te-core`：`UserDictionary`（`open`、`refresh`、`learn`、`load_custom`、`load_learned`、`learned_text`）、`Engine::set_user_dictionary`、`Engine::set_learning`、`Settings::learning`、`convert::convert_with_user`。C ABI 沒有新函式：`te_engine_new` 自動掛上行程共用的使用者詞庫，`te_settings_refresh` 一併重讀。
- 清除記住的詞（ADR-0026）：Windows 設定程式的「清除記住的詞…」（先確認），或刪除 `learned` 資料夾；正在打字的程式切換視窗後就忘掉，不必先關掉，自訂詞不受影響。`te-core`：`user_dict::forget_learned`。
- 外掛（ADR-0024、ADR-0027）：te.ime 資料夾的 `plugins/<id>/`，每個外掛一個描述檔 `plugin.ini`。**資料包**提供額外的詞（格式同 `user-phrases.txt`），只補內建詞庫沒有的讀音、排在候選窗後面；**獨立程式**外掛由使用者自己執行，te.ime 不會啟動它。設定 `disabled_plugins` 關掉外掛；Windows 設定程式列出外掛的勾選框與「開啟外掛資料夾」按鈕。範例資料包在原始碼的 `plugins/example-pack/`。`te-core`：`plugins` 模組、`Settings::disabled_plugins`、`UserDictionary::open_with_disabled`、`set_disabled_plugins`、`load_pack`。
- 跨裝置同步外掛 `te-sync`（ADR-0028，命令列，還沒有放進安裝檔）：經由自己的雲端硬碟資料夾或自己架設的 hub（`te-sync hub serve`，或部署到自己 Cloudflare 帳號的 Worker）同步設定、自訂詞、記住的詞與清除紀錄；上傳前以同步密碼加密（Argon2id、XChaCha20-Poly1305），`https://` 經由系統的 `curl`。每台裝置的 `disabled_plugins` 不同步。用法見 [plugins/sync/README.md](plugins/sync/README.md)。
- macOS：設定視窗（ADR-0029）。te.ime 是目前的輸入方式時，從選單列的輸入法選單 →「te.ime 設定…」打開；項目同 Windows 設定程式（中英切換、模式、標點、記住選過的詞與清除、字級、外掛的開關與「打開外掛資料夾」、用「文字編輯」打開設定檔），改了就存，各 app 切換視窗後生效。已在 Mac 實機確認視窗開在最前面、改了就存、字級生效、「記住選過的詞」的勾選框、清除記住的詞、外掛的勾選框與「打開外掛資料夾」。
- `te-core`：`Settings::value`、`Settings::set_value`、`Settings::set_plugin_enabled`、`settings::save`、`SettingsFile::platform`。C ABI：設定編輯器 `te_settings_editor_new`／`_free`／`_get`／`_set`／`_save`／`_plugin_count`／`_plugin`／`_set_plugin_enabled`、`TePluginInfo`、`TE_PLUGIN_DATA`／`TE_PLUGIN_PROGRAM`，以及清除記住的詞 `te_user_words_forget`。

### Changed

- macOS：輸入法 bundle 由 `LSBackgroundOnly` 改成 `LSUIElement`（仍沒有 Dock 圖示），才能顯示設定視窗。
- macOS：選單列與輸入方式選單的「te」徽章改成和系統的「A」等輸入方式徽章一樣大（22×16 pt、圓角相同，原本是 16×16 pt 的方形），字的大小與位置不變。已在 Mac 的選單列確認和「A」同大小，輸入方式選單與系統設定裡也確認過。
- Windows 設定程式的存檔與外掛開關改用 `te-core` 的同一份程式（行為不變）。

- 自訂詞、記住的詞與資料包裡的音節，即使內建詞庫沒有，智慧注音模式也會把按鍵當成注音（ADR-0026）。
- Windows：te.ime 第一次記住詞時與設定程式每次開啟、存檔時，整個 te.ime 資料夾都允許 Store app 讀取，Store app 也讀得到自訂詞與資料包（之前只有 `learned` 資料夾）。
- `te_settings_refresh` 一併套用 `disabled_plugins` 並重讀使用者詞庫與資料包。

### Fixed

- 記住的詞的檔案內容在幾個詞的「最近使用」相同時（例如兩台裝置各自學的第一個詞）順序不固定，同步外掛因此以為有變動而每次都上傳；現在同樣的詞一定寫出同樣的內容，超過上限時丟掉哪個詞也固定（Linux 容器裡 `te-sync` 的測試約一半機率失敗）。

## [0.1.0-beta.2] - 2026-12-10

第二個測試版，還不建議日常使用（[發佈說明](docs/releases/v0.1.0-beta.2.md)）。

### Added

- `te-core`：`Engine::set_commit_on_shortcut`（預設關閉）。開啟時組字中按 Ctrl／Alt／Super 組合鍵會先照原樣送出組字，再交給應用程式；單按修飾鍵不送出。`Engine::set_commit_on_super_press`（預設關閉）開啟時，組字中一按下 Super（⌘）就照原樣送出組字。C ABI 是 `te_engine_set_commit_on_shortcut` 與 `te_engine_set_commit_on_super_press`（預設關閉，只有 macOS 前端開啟）。
- 智慧模式自動判斷注音或英文（ADR-0017）：按鍵要依聲母、介音、韻母的順序，而且是詞庫裡某個讀音的開頭；第一個做不到的按鍵讓這段變成英文（例如 `hello` 打到 `e` 就是英文），之後的按鍵照字面加入，到 Space 為止。組字只有英文時，Space 連同空白送出；有中文時英文與空白留在組字區。Backspace 後依剩下的按鍵重新判斷。Shift+字母也是英文，一律加入組字區的英文段，沒有組字時也是（ADR-0021）：`Hi` 加 Space 送出 `Hi` 與空白，加 Enter 只送出組字、Enter 不交給 app；大寫開頭的字後面可以直接接注音（見下面英文後接注音的一項）。合法讀音同時也是英文或數字時取注音（`up` 是「因」）。所有前端都適用，C ABI 不變。已在 Windows 記事本實機確認（Shift+字母加入組字區的部分除外）；macOS 實機確認了 `hello` 加 Space 與 `Hi` 加 Enter，IBus、Fcitx5 未確認。
- `te-core`：`Dictionary::knows_syllable`，查詢詞庫是否有用到某個音節。
- 英文詞表資料：SCOWLv2 的美式 size 35／50／60 詞表（以上游工具產生、原樣放在 `data/scowl/`，`NOTICE` 已加授權聲明）。size 50 的詞表轉成小寫後嵌入二進位（下一項）。
- 智慧模式在英文或數字後直接接注音時切開（ADR-0019）：英文段按聲調鍵或 Space 時，如果按鍵是「英文詞表裡的字（或數字）」加「詞庫認得的音節」，前面照字面留在組字區、後面成為注音，例如 `iphoneq9 5l4` 打出「iphone拍照」、`2026su06` 打出「2026年」。整段是詞表裡的字時不切（`normal`），只有數字鍵或單一注音鍵加 Space 的不切（`win10`、`jpg`）。大寫開頭的字也能接（`Session1u/4` 打出「Session並」，ADR-0021）。切開後按 Backspace 刪掉切下來的中文字，前面的英文留著，之後再打的注音照常判斷、照常切開（「session並」按 Backspace 變回 `session`）；誤切（例如 `gpt4` 變成 `gp` 加「赤」）在 Backspace 後改在英文模式（單按 Shift）或用 Shift+字母打剩下的字，尾巴裡有 Shift 打的字母就不會切。所有前端都適用，C ABI 不變。已在 macOS 實機確認（`Session1u/4`、`session1u/4` 與 Backspace 後重打），其他平台未確認。
- 智慧模式在英文段結尾像音節時顯示讀音提示（ADR-0021）：英文字或數字後面的按鍵（至少 2 個）如果正是按聲調鍵時會被切下來的音節，提示框先顯示它的讀音（不含聲調），例如 `session1u` 顯示「ㄅㄧ」、`session1u/` 顯示「ㄅㄧㄥ」；條件和 ADR-0019 的切分相同，只是聲調還沒打；代價是約每 16 個英文字會在打到一半閃出一次提示。`Engine::reading()` 與 C ABI 的 `te_engine_reading` 都回傳這個讀音。所有前端都適用，C ABI 不變。已在 macOS 實機確認（`session1u/` 顯示「ㄅㄧㄥ」），其他平台未確認。
- 智慧模式打中文標點（ADR-0020）：Shift+`,` `.` 是「，。」、Shift+`;` `'` `/` `1` 是「：；？！」、`'` 是「、」、`[` `]` 是「」、Shift+`[` `]` 是『』、Shift+`9` `0` 是（）、Shift+`` ` `` 是「～」，按鍵和小麥注音、新酷音的標準鍵盤相同。有組字時標點留在組字區、切開轉換，沒有組字時直接送出；接在英文後面也是中文標點（`OK，`）。`'` `[` `]` 接在未完成的按鍵後面時照字面當成英文（`i'm`、`don't`）。`@ # $ % & * + =` 等照舊半形；英文模式照舊。所有前端都適用，C ABI 不變。已在 Windows 記事本實機確認；macOS 確認了 Shift+`,` 與 Shift+`1`，其他平台未確認。
- `te-core`：`zhuyin::standard_punctuation`，標準鍵盤的中文標點對照。
- macOS：讀音提示框（組字區下方顯示「ㄓㄜ」）、候選窗（↓ 打開，可滑鼠點選）、組字區的游標跟著 ←→ 移動、單按 Shift 切換時在游標下方短暫顯示強調色的「中／英」徽章（提示框或候選窗在下方時改到上方）。樣式照 macOS 的注音輸入法：系統毛玻璃材質的圓角面板，候選窗是直式清單，每列小字數字與候選字，選中的候選以強調色膠囊標示，多頁時右側有捲動指示；淡入淡出，開啟「減少動態效果」時不播放動畫。面板不搶焦點，跟著系統的深色模式與增加對比設定。在這之前 macOS 按 ↓ 會打開看不見的候選清單。已在 Mac 實機確認候選窗與讀音提示框。
- macOS：輸入方式的圖示。選單列、輸入方式選單顯示「te」徽章（和系統的「注」「A」同一種樣式，跟著深色模式），系統設定的清單顯示同一個「te」圖示（建置時畫成 `MenuIcon.pdf`，和 Windows 圖示相同的設計）。已在 Mac 實機確認選單列與系統設定。
- `te-core`：英文詞表 `WordList`（嵌入時不複製）與 `Engine::set_word_list`；`te-data`：`word_list()` 提供內建詞表（SCOWLv2 size 50，70,631 個字），`te_engine_new` 與 Windows 前端預設掛上。每個 DLL／二進位增加約 0.6 MB。安裝時一併附上 SCOWLv2 的授權檔 `data/scowl/Copyright`（Windows 的 `build.ps1`、`package.ps1`、`install.ps1`，CMake install，macOS 的 `build.sh`），路徑和 `NOTICE` 所寫的相同。

### Changed

- 智慧模式按 `[` `]` `'` 不再先送出組字、輸入半形符號，改成中文標點（見上）；要半形請切到英文模式。時間的 `3:30` 在智慧模式會打成「3：30」。
- 智慧模式不再做同格取代（需求 F-02，ADR-0017）：打錯注音時（例如 `1` 後按 `q`）這段會變成英文，要先 Backspace 再打正確的鍵。英文模式不受影響。
- 智慧模式組字中、沒有未完成的注音、候選窗沒開時，Space 在游標處加入空白，留在組字區（原本沒有作用；ADR-0018、ISSUE-0013），所以 `你 ok` 這類中英夾雜可以直接打出空白。組字只有英文時照舊連同空白送出。所有前端都適用，C ABI 不變。已在 Windows 記事本實機確認，其他平台未確認。

### Fixed

- macOS：智慧模式組字區裡的 Shift+字母變成小寫、Shift+符號打不出中文標點：前端從按鍵事件取字元時沒有套用 Shift（Shift+`s` 送出 `s`）。改為沒按 ⌃⌥⌘ 時送出套用 Shift 後的字元。已在 Mac 實機確認。
- macOS：系統設定與輸入方式選單裡的名稱顯示成 `io.github.twcat0503.inputmethod.TeIME.Zhuyin`，改為「te.ime 注音」（所有系統語言都一樣，和 IBus、Fcitx5 相同）。已在 Mac 實機確認。
- macOS：組字中（有虛線時）按 ⌘A 不會全選。組字中一按下 ⌘ 就照原樣送出組字，⌘A 送到 app 時已沒有組字；⌃／⌥ 組合鍵也先照原樣送出組字再交給 app（和 Windows 相同），單按 ⌃／⌥ 不送出。IBus、Fcitx5 不變。已在 Mac 實機確認。
- Windows：組字或選字時按 Ctrl+A 要按兩次才全選，接著的 Backspace 因此刪不掉選取的文字（ISSUE-0012）。記事本等 app 收到快捷鍵時會自己結束組字並吃掉那次按鍵；Windows 前端改為在快捷鍵交給 app 前先照原樣送出組字（例如 Ctrl+C 也會先送出組字），一次 Ctrl+A 就全選。另外 app 不經按鍵選了文字或把游標移出組字時（例如滑鼠拖曳），組字也照原樣送出。已在記事本實機確認（滑鼠拖曳的情況未確認）。

## [0.1.0-beta.1] - 2026-12-08

第一個測試版，還不建議日常使用（[發佈說明](docs/releases/v0.1.0-beta.1.md)）。

### Added

- 安裝檔（ADR-0016）：Windows 的 zip（x64 與 x86 的 DLL、授權檔、`install.cmd`／`uninstall.cmd` 會要求系統管理員權限後執行 `install.ps1`）、Ubuntu 的 `te-ime-ibus` 與 `te-ime-fcitx5` 兩個 `.deb`（CPack）、macOS 的 `.pkg`（安裝到 `/Library/Input Methods`，只有 Apple Silicon）。都沒有程式碼簽章。推送 `v*` tag 時由 release workflow 建置、在各平台安裝測試，再發佈到 GitHub Releases 並附上 `SHA256SUMS`。版本號只寫在 `Cargo.toml`，CMake 與各前端都從那裡讀。
- CI 的 bench job：在 Ubuntu、macOS、Windows 跑 `cargo bench -p te-data --bench typing`，結果寫在 job summary，失敗不擋合併。
- Rust 核心 `te-core`：標準（大千）注音鍵盤、注音組字、智慧／純英文兩種模式與單按 Shift 切換（左右可設定，切換時保留組字）、按鍵處理的 golden 測試。
- 華碩式組字顯示：未完成的讀音在組字區顯示原始按鍵（`5k`），讀音（`ㄓㄜ`）經 `te_engine_reading` 提供；IBus、Fcitx5 以提示框顯示。
- CapsLock 只鎖定大寫（照華碩）：智慧模式照樣組注音，未完成讀音的原始按鍵以大寫顯示（`5K`），英文為大寫，Shift+字母為英文小寫；單按 Shift 照樣切換。組字中的 Ctrl／Alt／⌘ 組合交給應用程式並保留組字。
- 模式在同一程序內的所有視窗共用；新增 `te_engine_set_mode`。
- 數字鍵盤只輸出數字：新增 `TE_MOD_KEYPAD`，三個前端標記數字鍵盤按鍵。
- 單按 Shift 防誤切：按著 Ctrl／Alt／Super（⌘）時不切換；單獨的修飾鍵（`TE_KEY_MODIFIER`）會取消待定的 Shift，且永不攔截。
- 單按 Shift 的按住時間門檻：超過 250 ms 不切換，可經 `te_engine_set_shift_tap_timeout` 設定（0 為不限）。`TeKeyEvent` 新增 `time_ms`，前端必須填入。
- CapsLock 行為可設定（`te_engine_set_caps_lock_case`）：預設 `TE_CAPS_LOCK_UPPERCASE`（照華碩）；`TE_CAPS_LOCK_LOWERCASE` 依 Mac 輸入法慣例一律英文、字母小寫，由 macOS 前端使用。
- 失焦、切換輸入法、滑鼠點擊時，組字區看到的內容送出一次：IBus 由框架送出；Fcitx5 切換輸入法時由前端送出（原本會遺失）；macOS 在 `commitComposition` 送出。`te_engine_flush` 送出的內容一定等於組字區，並會取消待定的單按 Shift。
- C ABI `te-capi`（`te_ime.h`）：引擎生命週期、按鍵處理、組字與送出文字、模式查詢、Shift 設定、log callback。
- IBus engine、Fcitx5 addon、macOS InputMethodKit 前端骨架。
- Windows TSF 輸入法前端骨架（`frontends/windows`，Rust + windows-rs）：x64 與 x86 的 `teime.dll`、`build.ps1`、`install.ps1`（安裝到 Program Files、以 regsvr32 註冊，並加入使用者的鍵盤清單）；注音組字、單按 Shift、模式以 TSF global compartment 跨 app 共用。
- Windows 前端的顯示與互動：讀音提示框（藍框，跟著組字位置）、組字的點狀底線、工作列輸入指示器的中／英圖示（左鍵切換、右鍵選單；依工作列深淺色與 DPI 繪製；文件或 app 取得焦點時重新與共用的模式同步）、切換模式時在游標旁短暫顯示「中」／「英」。輸入法關閉（`GUID_COMPARTMENT_KEYBOARD_OPENCLOSE`，例如 Ctrl+Space 或其他輸入法造成）時按鍵全部交給應用程式，但仍追蹤 Shift：單按 Shift 或點工作列按鈕會以智慧注音重新開啟，按鈕顯示「英文（已關閉）」；在還沒有焦點的執行緒啟動時（例如記事本的每個新分頁），輸入法會在第一次取得焦點前被關閉，te.ime 會在那次焦點重新開啟，新分頁可以直接打中文，之後用 Ctrl+Space 關閉則照樣保留（ISSUE-0011，已在記事本實機確認）；唯讀文件、停用鍵盤的欄位（例如密碼框）、空 context 不攔截按鍵，只保留單按 Shift 切換。
- Windows 前端的 profile 圖示：`teime.dll` 內嵌 9 個尺寸（16–128 px）的圖示資源，由 `build.rs` 在建置時畫出，不需要 `rc.exe`，也不加新的 crate。
- `install.ps1` 安裝結束時列出仍載入舊 `teime.dll` 的應用程式，提示重新開啟或登出。
- `te-core`：`Engine::wants_key`，不改變狀態地預測按鍵會不會被處理（Windows TSF 用）；`Engine` 可 `Clone`。
- `te-core` 詞庫與轉換（ADR-0011）：唯讀二進位詞庫 `Dictionary`（載入時整份驗證，壞檔回傳錯誤、不會 panic）、`dict::Builder`、unigram 最佳切分 `convert`；`Engine::set_dictionary` 掛上詞庫後，組字區連續的注音轉成中文並照樣送出，查不到的音節保留注音，英文片段切斷轉換。沒有掛詞庫時行為不變；還沒有候選與選字。
- 詞庫工具 `te-dict`（`core/te-dict`）：`build` 把「詞 TAB 讀音 TAB 次數」的來源文字建成詞庫（同樣的來源在任何平台建出相同的位元組），`lookup`、`convert` 用來查詢；`import-mcbopomofo` 把小麥注音的資料檔轉成來源文字（ADR-0012：多音字依詞裡的讀法分配次數，長詞依長度加權）。
- 詞庫資料：小麥注音的 `BPMFBase.txt`、`BPMFMappings.txt`、`phrase.occ`（MIT，原樣放在 `data/mcbopomofo/`，`NOTICE` 已標示），建成約 17 萬筆詞條的詞庫。
- 候選清單與逐字修正（`te-core`，ADR-0014）：←→ 在組字區移動游標，新字插在游標處、Backspace 刪游標前的字；↓ 列出游標後開始（或在最後時結束在游標前）的詞，長的先列；每頁 9 個，1–9 選字、Space 翻頁、↑↓←→ 移動、Enter 選定、Esc 關閉。選了的詞固定，其餘部分照常重新轉換。新增 `Engine::cursor`、`Engine::candidates`、`Engine::choose_candidate`、`convert::convert_with`。前端的候選窗還沒做。
- C ABI 候選清單與組字游標（ADR-0014）：`te_engine_cursor`（游標在組字區裡的 UTF-8 位元組位置）、`te_engine_candidates_open`、`te_engine_candidate_count`、`te_engine_candidate`、`te_engine_candidate_highlighted`、`te_engine_candidate_page`、`te_engine_candidate_page_count`、`te_engine_choose_candidate`（給滑鼠點選，與數字鍵選字相同）、`TE_CANDIDATES_PER_PAGE`。
- IBus 與 Fcitx5 前端顯示候選窗與組字游標：候選窗由框架的面板畫（IBus lookup table、Fcitx5 candidate list），只放目前這一頁，標號 1–9、標示高亮的候選，滑鼠點選經 `te_engine_choose_candidate`；組字區的游標跟著 ←→ 移動。實機打字尚未確認。
- Windows 前端顯示候選窗與組字游標：讀音提示框的視窗改為也能列出候選（每列「n. 詞」、高亮的候選以藍框色填滿、多頁時顯示頁碼，14 pt，依 DPI 與深淺色、高對比配色），文件裡的游標放在核心的游標位置。可以用鍵盤或滑鼠選字：在同一列按下並放開滑鼠左鍵即選字，點擊不會讓 app 失去焦點；已在記事本實機確認（翻頁、縮放、高對比還沒測）。macOS 還沒有候選窗。
- IBus 與 Fcitx5 前端的模式指示：IBus 註冊 `InputMode` 屬性（符號「中」／「英」，GNOME 頂列的輸入來源指示器會顯示；點選即切換模式）；Fcitx5 提供 subMode（智慧模式／英文模式）與 subModeLabel（中／英），狀態區加上切換按鈕，模式改變時顯示輸入法資訊。實機尚未確認；macOS 還沒有模式指示。
- 安裝時附上 `LICENSE`、`NOTICE` 與小麥注音的 MIT 授權全文（二進位內嵌衍生自小麥注音的詞庫，ADR-0013）：Windows 的 `build.ps1` 放進 `dist/windows/`，`install.ps1` 複製到安裝目錄；CMake install 裝到各套件的 `share/doc/te-ime-ibus/`、`share/doc/te-ime-fcitx5/`；macOS 放進 `TeIME.app/Contents/Resources/`。三處都保留 `NOTICE` 所寫的相對路徑（`data/mcbopomofo/LICENSE.txt`）。
- 內建詞庫（`core/te-data`，ADR-0013）：建置時把小麥注音資料轉成詞庫並嵌入二進位；`te_engine_new` 建立的引擎（macOS、IBus、Fcitx5）與 Windows 前端都預設掛上，打完聲調的注音轉成中文並照樣送出。每個行程第一次建立引擎時驗證一次（release 約 3.5 ms），之後共用；`teime.dll` 因此增加約 5.8 MB。C ABI 與 `te_ime.h` 不變。
- 轉換評測集與每鍵延遲量測（ADR-0015）：`core/te-data/eval/sentences.tsv`（專案自寫的 140 行常用句與詞）；`te-dict eval <詞庫> <評測集>` 印出整句準確度、字錯誤率、轉錯的句子與每鍵延遲；`cargo bench -p te-data` 以 release 建置量內建詞庫，每鍵 P99 超過 5 ms 就失敗；`cargo test` 檢查評測集的讀音與準確度不退步。目前內建詞庫整句 85.0%、字錯誤率 2.6%，每鍵 P99 約 25 µs。
- 跨平台 runtime log：macOS os_log、IBus GLib structured log、Fcitx5 log category、Windows `OutputDebugString`（等級由登錄值 `LogLevel` 設定），皆不記錄輸入內容。
- 開發環境：Ubuntu 24.04 Docker 容器、一鍵驗證腳本、GitHub Actions CI、編輯器設定。
- 紀錄機制：ADR、issue、devlog、研究報告、SITEMAP、TODO，以及 `scripts/logtool.py`。
- 開發準則 `CONTRIBUTING.md`：各平台的開發環境、指令、工作流程與 commit 規範；機器專屬的筆記放在不進 git 的 `AGENTS.local.md`。
- 專案授權：Apache-2.0（`LICENSE`、`NOTICE`）。
- 社群文件：行為準則（Contributor Covenant 2.1 正體中文版）、安全政策（GitHub 私下回報）、issue 表單與 PR 範本；README 加上 CI 與授權徽章、英文簡介，以及與華碩無關的聲明。

[Unreleased]: https://github.com/Twcat0503/te.ime/compare/v0.1.0-beta.13...HEAD
[0.1.0-beta.13]: https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.13
[0.1.0-beta.12]: https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.12
[0.1.0-beta.11]: https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.11
[0.1.0-beta.10]: https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.10
[0.1.0-beta.9]: https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.9
[0.1.0-beta.8]: https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.8
[0.1.0-beta.7]: https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.7
[0.1.0-beta.6]: https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.6
[0.1.0-beta.5]: https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.5
[0.1.0-beta.4]: https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.4
[0.1.0-beta.3]: https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.3
[0.1.0-beta.2]: https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.2
[0.1.0-beta.1]: https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.1
