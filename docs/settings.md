# te.ime 設定

te.ime 的設定存在一個純文字檔，四個平台共用同樣的格式（[ADR-0023](adr/0023-user-settings.md)）。改完存檔後，**切換到其他視窗再切回來**就會生效，不必重新開機或重新開啟應用程式。設定視窗裡的設定也一樣：Windows 按「確定」或「套用」，macOS 與 Linux 改了就存，之後切換到其他視窗再切回來。

設定視窗只放標籤，這份文件是它的說明：Windows 按視窗下方的「設定說明」或 F1，Linux 按「一般」分頁最下面的「設定說明」，macOS 按「一般」分頁最下面的「?」，都會用瀏覽器開啟這一頁。

## 怎麼開啟

| 平台 | 方式 |
| --- | --- |
| Windows | 在工作列的「中／英」按鈕上按右鍵 →「設定…」，或從開始功能表開啟「te.ime 設定」。視窗下方的「開啟設定檔」可以直接用記事本編輯 |
| macOS | te.ime 是目前的輸入方式時，按選單列的輸入法選單 →「設定…」。改了就存，不用按確定；「一般」分頁最下面的「開啟設定檔」會用「文字編輯」開啟，可以直接編輯（[ADR-0029](adr/0029-macos-settings-window.md)）。要用 Tab 移到按鈕與選單，先在「系統設定 → 鍵盤」打開「鍵盤導覽」 |
| Ubuntu（IBus、Fcitx5） | IBus：te.ime 是目前的輸入來源時，GNOME 頂列的輸入來源選單 →「設定…」，或從 GNOME「設定 → 鍵盤 → 輸入來源」開啟 te.ime 注音的設定。Fcitx5：te.ime 作用中時，Fcitx5 選單 →「te.ime 設定…」，或在 Fcitx5 設定工具（KDE 是系統設定的 Fcitx 5）的輸入法清單選 te.ime 按「設定」（Ubuntu 24.04 的設定工具會先開一個對話框，再按裡面的按鈕）。改了就存，不用按確定；「一般」分頁最下面的「開啟設定檔」會用預設的應用程式開啟，可以直接編輯（[ADR-0030](adr/0030-linux-settings-window.md)）。也可以不開視窗，直接用文字編輯器開啟下表的檔案 |

Microsoft Store 應用程式（例如 Microsoft Store 的搜尋框）用的 te.ime 只能讀到允許 AppContainer 讀取的檔案。Windows 的設定視窗每次開啟與存檔時，會替整個 te.ime 資料夾加上這個權限（te.ime 第一次記住詞時也會），之後放進資料夾的檔案都讀得到。在那之前自己用記事本**新建**的設定檔、自訂詞或外掛，開啟一次設定視窗，Store 應用程式裡就讀得到（[ADR-0026](adr/0026-forgetting-and-the-shared-folder.md)）。

## 檔案位置

| 平台 | 路徑 |
| --- | --- |
| Windows | `%APPDATA%\te.ime\settings.ini` |
| macOS | `~/Library/Application Support/te.ime/settings.ini` |
| Linux | `$XDG_CONFIG_HOME/te.ime/settings.ini`；沒設 `XDG_CONFIG_HOME` 時是 `~/.config/te.ime/settings.ini` |

解除安裝不會刪除設定檔，不需要時自己刪掉即可。Windows 可以從「設定 → 應用程式 → 已安裝的應用程式」找到 te.ime，按「解除安裝」（[ADR-0056](adr/0056-windows-installed-apps.md)），結果和執行安裝檔裡的 `uninstall.cmd` 相同。

## 格式

- UTF-8 文字，一行一個 `名稱 = 值`，名稱不分大小寫。
- `#` 或 `;` 開頭的行是註解；值後面的 `# …` 也是註解。
- 沒寫的設定用預設值。不認得的名稱、不合法的值會被略過，其他行照常生效。
- 同一個名稱寫兩次，以後面的為準。
- 超過 64 KiB 的檔案整個不讀。

Windows、macOS、Linux 的設定視窗與全形／半形切換鍵存檔時，只改有變的設定那幾行（v0.1.0-beta.5 之後的版本；beta.5 的切換鍵會把其他設定改寫成標準寫法）；你自己寫的註解、其他行與寫法（例如 `yes`）都會留著。同一個資料夾的 `settings.lock` 是空檔案，用來避免兩個行程同時存檔，刪掉也會再建立。

## 選項

| 名稱 | 值 | 預設 | 說明 |
| --- | --- | --- | --- |
| `shift_toggle` | `both`、`left`、`right`、`off` | `both` | 單按哪一個 Shift 切換智慧注音／英文。`off` 是不用 Shift 切換（Windows 還可以按工作列按鈕） |
| `shift_tap_timeout_ms` | 0–5000 | 250 | Shift 按住多久（毫秒）以內放開才算「單按」。0 是不限時間 |
| `caps_lock` | `upper`、`lower` | Windows、Linux `upper`；macOS `lower` | `upper`：只鎖定大寫，智慧注音照樣打注音（Windows、Linux 的預設）。`lower`：一律打英文，按住 Shift 打大寫（Mac 注音的慣例） |
| `mode_scope` | `global`、`app` | `global` | `global`：所有應用程式共用一個中英模式（Windows 暫時不能提供共用的模式時，已經在用 te.ime 的應用程式先沿用最後的模式，新開的從 `default_mode` 開始）。`app`：每個應用程式分開記住（見下方「「每個應用程式分開」的「應用程式」」） |
| `default_mode` | `smart`、`english` | `smart` | te.ime 啟動時的模式；`mode_scope = app` 時是每個應用程式第一次打字時的模式 |
| `chinese_punctuation` | `on`、`off` | `on` | 智慧注音時，依目前標點風格與 `punct.*` 用符號鍵打全形中文標點。`off` 時打半形（見下方「全形與半形標點」） |
| `punctuation_preset` | `standard`、`mac` | Windows、Linux `standard`；macOS `mac` | 標點按鍵的內建風格：`standard`（小麥／新酷音）或 `mac`（Apple 內建注音：`\` 打 `、`、保留 `'`／`"`，附 Option 標點） |
| `half_width_punctuation` | 標點，以空白分隔 | （空白） | 全形標點開著時，仍然打半形的符號，例如 `（ ） ～`。寫全形、半形或按鍵的字元都可以（`（`、`(` 都是 Shift＋9）。空白是全部全形 |
| `punctuation_toggle_key` | 按鍵，例如 `ctrl+.`；空白是不使用 | （空白） | 智慧注音時切換全形／半形標點的按鍵（見下方「全形／半形切換鍵」）。預設沒有，下拉選單另含 `alt+shift+h` |
| `ctrl_punctuation` | `on`、`off` | `off` | 智慧注音時，Ctrl＋`,` `.` `'` `;` `/` 與 Ctrl＋Shift＋`1` 打「，。、；？！」。開啟後這幾個按鍵不會再交給應用程式當快捷鍵（例如編輯器的 Ctrl＋/） |
| `punct.<按鍵>` | `<全形>`、`<全形>\|<半形>`、`none` | 依 `punctuation_preset` | 自訂單一符號鍵標點，例如 `punct.shift+backslash = ｜`、`punct.quote = none`（被目前注音鍵盤使用的按鍵不生效） |
| `mod_punct.<組合>` | 文字、`none` | 依 `punctuation_preset` | 自訂修飾鍵標點（須含 `ctrl`／`alt`／`super`），例如 `mod_punct.alt+comma = ，`、`mod_punct.alt+minus = none` |
| `font_scale` | 50–300 | 100 | 讀音提示框、候選窗與中／英切換通知的字級（百分比）。只用在 Windows 與 macOS；IBus、Fcitx5 的候選窗字型跟著框架的面板設定 |
| `learning` | `on`、`off` | `on` | 記住在候選窗選過的詞，下次同一個讀音優先用它（見下方「記住選過的詞與自訂詞」）。`off` 時不再記新的詞，已經記住的照樣使用 |
| `disabled_plugins` | 外掛 id，以逗號分隔 | （空白） | 停用的外掛（見下方「外掛」）。外掛裝好就啟用 |
| `preset` | `pc`、`mac` | Windows、Linux `pc`；macOS `mac` | 按鍵風格（見下方「按鍵」）。`pc`（「PC」）是 te.ime 一直以來的按鍵；`mac`（「Mac」）是 `pc` 的鍵再加上 macOS 文字欄位的 Control 編輯鍵與 ⇧⌫ |
| `zhuyin_layout` | `standard`、`eten41`、`ibm`、`custom:<名稱>` | `standard` | 注音鍵盤，41 鍵（大千、倚天 41 鍵、IBM 或 `keymaps/<名稱>.ini` 自訂鍵位；切換注音鍵盤時清除組字，見下方「注音鍵盤」） |
| `key.<範圍>.<動作>` | 按鍵，以逗號分隔；`none` 是不用按鍵 | 依 `preset` | 改掉某個動作的按鍵，例如 `key.comp.commit = enter, ctrl+m`（見下方「按鍵」） |
| `candidate_select_keys` | 1–9 個不重複的字母或數字，連著寫 | `123456789` | 候選窗的選字鍵，例如 `asdfghjkl`；有幾個鍵，每頁就列幾個候選（見下方「候選窗與切換」） |
| `candidate_anchor` | `auto`、`after`、`before` | `auto` | ↓ 列出哪些詞：`auto` 是游標後是注音就從游標往後，否則到游標為止；`after` 一律從游標往後；`before` 一律到游標為止 |
| `cursor_after_choose` | `stay`、`after_word` | `stay` | 選字後游標留在原處，或移到選中的詞後面 |
| `mode_switch_composition` | `keep`、`commit`、`clear` | `keep` | 用按鍵切換中英時，組字保留、送出或清除（見下方「候選窗與切換」） |
| `switch_notice` | `on`、`off` | `on` | 切換中英、全形／半形或 Code 模式時，游標旁的「中」「英」「全」「半」「碼」「常」（IBus、Fcitx5 是讀音提示位置的文字與 Fcitx5 的輸入法名稱） |
| `code_mode_auto_ide` | `on`、`off` | `on` | 切換到內建常見 IDE、編輯器或終端機（含 IBus `IBUS_INPUT_PURPOSE_TERMINAL`）時自動開啟 Code 模式 |
| `code_mode_entry` | `smart`、`english` | `smart` | 自動開啟 Code 模式時的起始模式：`smart`（Code 模式的智慧注音）或 `english`（英文，離開後還原） |
| `code_vim_mode` | `on`、`off` | `on` | Code 模式的智慧注音沒有組字時按 `Esc`（或 `Ctrl+[`）透傳給編輯器並切回英文 |
| `code_mode_apps` | 逗號分隔（支援 `*` 與 `:smart`／`:english`） | 空白 | 額外自動開啟 Code 模式的應用程式（如 `com.example.Editor, *Code*:smart`） |
| `code_mode_exclude_apps` | 逗號分隔（支援 `*` 萬用字元） | 空白 | 不要自動開啟 Code 模式的應用程式例外清單 |
| `game_mode_auto` | `on`、`off` | `on` | 切換到內建清單的遊戲（Minecraft）時自動開啟遊戲模式（見下方「遊戲模式」；目前只有 Windows） |
| `game_mode_apps` | 逗號分隔（支援 `*` 萬用字元） | 空白 | 額外使用遊戲模式的應用程式 |
| `game_mode_exclude_apps` | 逗號分隔（支援 `*` 萬用字元） | 空白 | 不使用遊戲模式的應用程式，優先於內建清單與 `game_mode_apps` |
| `game_command_keys` | 按鍵，以逗號分隔；`none` 是沒有 | `slash` | 遊戲中按了哪些鍵打開的文字欄位用英文，其他用智慧注音 |
| `english_candidates` | `on`、`off` | `on` | 在組字中的英文按 ↓ 列出英文單字（見下方「英文候選」）。`off` 時不列出，英文照樣保留 |
| `english_autocomplete` | `on`、`off` | `on` | 打英文時在讀音提示的位置顯示一個補全，按 Tab 或在組字結尾按 → 接受（見下方「英文補全」） |
| `english_popup_auto` | `on`、`off` | `off` | 智慧注音打英文達 `english_min_chars` 個字母時自動跳出英文候選（Space 不翻頁，按 ↓ 後選字鍵與 Enter 才選字，Code 模式下停用） |
| `english_min_chars` | `1`–`5` | `2` | 英文打到幾個字母才顯示補全或自動跳出候選 |
| `english_case_variants` | `canonical`、`all`、`off` | `canonical` | 英文候選的大小寫：`canonical` 是詞表的寫法（`iphone` 列出 `iPhone`）；`all` 再加開頭大寫與全大寫（本來就有大寫的詞只加全大寫）；`off` 每個打過的字母照打的大小寫（`iPhone` 照樣是 `iPhone`） |
| `english_select_append_space` | `off`、`smart`、`on` | `off` | 選英文候選或接受補全後自動加空白：`off` 不加、`smart` 下一個鍵是英文字母時才補、`on` 一律加 |
| `english_learning` | `on`、`off` | `on` | 記住選過或補全送出的英文詞，存在 `learned/en-words.txt`（`learning = off` 時也不記） |
| `auto_space` | `on`、`off` | `off` | 組字時在中文與相鄰的英文字母、數字之間加一個半形空白（見下方「中英之間加空白」） |
| `english_in_english_mode` | `on`、`off` | `off` | 英文模式也組字並提供英文候選與補全（Code 模式下停用；終端機與密碼欄行為會不同） |
| `smart_english` | `on`、`off` | `on` | 智慧注音自動判斷英文與「英文接注音」切分；`off` 時只打注音（Shift＋字母仍可打大寫英文） |
| `bare_initial` | `english`、`zhuyin` | `english` | 智慧注音的單一裸聲母鍵（如 `a`、`s`）直接按 Space 時送出英文（`english`）或注音符號本身（`zhuyin`） |

開關類的值也可以寫 `true`／`false`、`yes`／`no`、`1`／`0`。

### 設定視窗的標籤

設定視窗只放標籤，說明都在這份文件裡。下表列出每個標籤對應的設定與下拉選單的選項，括號裡是設定值。Windows 的標籤另有底線快速鍵，這裡不列。

因為其他設定而沒有作用的項目會變灰，不能改，原本的值會留著：

| 變灰的項目 | 什麼時候 |
| --- | --- |
| 單按 Shift | 「按鍵」分頁改過「切換中英」的按鍵 |
| 單按時限 | 沒有任何動作使用單按 |
| 全形／半形切換鍵 | 「按鍵」分頁改過「切換全形／半形」的按鍵 |
| 記住英文詞 | 關掉「記住選過的詞」，或「按 ↓ 列候選」與「顯示補全」都關掉 |
| 單一聲母加 Space | 關掉「自動判斷英文」 |
| 自動跳出候選 | 關掉「按 ↓ 列候選」 |
| 最少字母數 | 關掉「顯示補全」，而且候選不會自動跳出 |
| 候選大小寫、選字後加空白 | 「按 ↓ 列候選」與「顯示補全」都關掉 |

| 分頁 | 標籤 | 設定與選項 |
| --- | --- | --- |
| 一般 | 單按 Shift | `shift_toggle`：左右皆可（`both`）、左 Shift（`left`）、右 Shift（`right`）、關閉（`off`） |
| 一般 | 單按時限 | `shift_tap_timeout_ms`：150 毫秒、250 毫秒（預設）、400 毫秒、600 毫秒、不限（`0`） |
| 一般 | Caps Lock | `caps_lock`：鎖定大寫（`upper`）、打英文（`lower`） |
| 一般 | 切換時的組字 | `mode_switch_composition`：保留（預設，`keep`）、送出（`commit`）、清除（`clear`） |
| 一般 | 切換提示 | `switch_notice` |
| 一般 | 模式範圍 | `mode_scope`：所有應用程式共用（`global`）、每個應用程式分開（`app`）；macOS 寫「所有 App 共用」「每個 App 分開」，IBus 的 `app` 寫「每個輸入框分開」 |
| 一般 | 預設模式 | `default_mode`：智慧注音（`smart`）、英文（`english`） |
| 一般 | 自動開啟 | `code_mode_auto_ide`（「Code 模式」區塊） |
| 一般 | 起始模式 | `code_mode_entry`：智慧注音（`smart`）、英文（`english`，離開後還原）（「Code 模式」區塊） |
| 一般 | Esc 切回英文 | `code_vim_mode`（「Code 模式」區塊） |
| 一般 | 應用程式清單… | `code_mode_apps`、`code_mode_exclude_apps`（「Code 模式」區塊；Windows 是按鈕；macOS 是「App 規則」那一列的「App 清單…」；Linux 的清單直接在分頁裡） |
| 一般 | 自動開啟 | `game_mode_auto`（「遊戲模式」區塊，只有 Windows） |
| 一般 | 應用程式清單… | `game_mode_apps`、`game_mode_exclude_apps`（「遊戲模式」區塊，只有 Windows） |
| 一般 | 字級 | `font_scale`：75%、90%、100%（預設）、125%、150%、175%、200%（「外觀」區塊，只有 Windows 與 macOS） |
| 一般 | 檢查更新、更新來源、自動更新 | 見下方「檢查更新」（「更新」區塊，也顯示目前的版本） |
| 一般 | 全部重設… | 見下方「重設、匯出與匯入」（「設定檔」區塊，還有「匯出…」「匯入…」；macOS 與 Linux 的「開啟設定檔」與「設定說明」也在這裡，macOS 的「設定說明」是「?」） |
| 按鍵 | 按鍵風格 | `preset`：PC（`pc`）、Mac（`mac`） |
| 按鍵 | 注音鍵盤 | `zhuyin_layout`：大千（預設，`standard`）、倚天 41 鍵（`eten41`）、IBM（`ibm`）、自訂：<名稱>（`custom:<名稱>`） |
| 按鍵 | 開啟鍵位資料夾 | 開啟存放自訂注音鍵位 `keymaps/<名稱>.ini` 的資料夾 |
| 按鍵 | 選字鍵 | `candidate_select_keys`：`1 2 3 4 5 6 7 8 9`（預設）、`a s d f g h j k l` |
| 按鍵 | 按 ↓ 列出 | `candidate_anchor`：自動（預設，`auto`）、游標之後（`after`）、游標之前（`before`） |
| 按鍵 | 選字後的游標 | `cursor_after_choose`：不動（預設，`stay`）、移到詞後（`after_word`） |
| 按鍵 | 全域、組字時、選字時 | `key.global.*`、`key.comp.*`、`key.cand.*`，每個動作一列（見下方「按鍵」） |
| 按鍵 | 重設按鍵… | 見下方「重設、匯出與匯入」（Windows 是「重設按鍵」，不會先問） |
| 標點 | 標點風格 | `punctuation_preset`：標準（`standard`）、Mac（`mac`） |
| 標點 | 全形標點 | `chinese_punctuation` |
| 標點 | 符號的核取方塊 | `half_width_punctuation`：勾選的符號打全形，沒勾的打半形；游標停在核取方塊上顯示對應的按鍵 |
| 標點 | 全形／半形切換鍵 | `punctuation_toggle_key`：「無（預設）」或下拉選單裡的按鍵 |
| 標點 | Ctrl＋符號鍵打全形標點 | `ctrl_punctuation`（macOS 寫「Control＋符號鍵打全形標點」） |
| 詞庫與英文 | 記住選過的詞 | `learning` |
| 詞庫與英文 | 記住英文詞 | `english_learning` |
| 詞庫與英文 | 清除記住的詞… | 見下方「記住選過的詞與自訂詞」 |
| 詞庫與英文 | 開啟自訂詞檔、開啟自訂英文詞檔 | `user-phrases.txt`、`user-english.txt`，見下方「記住選過的詞與自訂詞」（「自訂詞」區塊） |
| 詞庫與英文 | 自動判斷英文 | `smart_english` |
| 詞庫與英文 | 單一聲母加 Space | `bare_initial`：英文（預設，`english`）、注音符號（`zhuyin`） |
| 詞庫與英文 | 中英之間加空白 | `auto_space` |
| 詞庫與英文 | 按 ↓ 列候選 | `english_candidates` |
| 詞庫與英文 | 顯示補全 | `english_autocomplete` |
| 詞庫與英文 | 自動跳出候選 | `english_popup_auto` |
| 詞庫與英文 | 最少字母數 | `english_min_chars`：1、2（預設）、3、4、5 |
| 詞庫與英文 | 候選大小寫 | `english_case_variants`：詞表寫法（預設，`canonical`）、全部列出（`all`）、照輸入（`off`） |
| 詞庫與英文 | 選字後加空白 | `english_select_append_space`：不加（預設，`off`）、接英文時才加（`smart`）、一律加（`on`） |
| 詞庫與英文 | 英文模式也組字 | `english_in_english_mode` |
| 外掛 | 每個外掛的開關 | `disabled_plugins`：啟用或停用這個外掛（見下方「外掛」） |

### 全形與半形標點

智慧注音時，預設依 `punctuation_preset` 使用對應的符號鍵打全形或半形標點（[ADR-0034](adr/0034-punctuation-width.md)、[ADR-0041](adr/0041-mac-punctuation-preset-and-letter-tone-protection.md)）。若按鍵本身被目前的 `zhuyin_layout` 用作注音鍵（例如倚天 41 鍵的 `'` 是 `ㄘ`），會以注音優先：

| 按鍵 | `standard` 全形（半形） | `mac` 全形（半形） |
| --- | --- | --- |
| Shift＋`,` | `，` (`,`) | `，` (`,`) |
| Shift＋`.` | `。` (`.`) | `。` (`.`) |
| `'` | `、` (`'`) | （留給英文／應用程式） |
| Shift＋`'` | `；` (`;`) | （留給英文／應用程式） |
| `\` | （留給英文／應用程式） | `、` (`\`) |
| Shift＋`;` | `：` (`:`) | `：` (`:`) |
| Shift＋`/` | `？` (`?`) | `？` (`?`) |
| Shift＋`1` | `！` (`!`) | `！` (`!`) |
| `[` `]` | `「` `」` (`[` `]`) | `「` `」` (`[` `]`) |
| Shift＋`[` Shift＋`]` | `『` `』` (`{` `}`) | `『` `』` (`{` `}`) |
| Shift＋`9` Shift＋`0` | `（` `）` (`(` `)`) | `（` `）` (`(` `)`) |
| Shift＋`` ` `` | `～` (`~`) | `～` (`~`) |

`punctuation_preset = mac` 另在智慧注音提供 Apple 內建的 Option 標點：Option＋`;` → `；`、Option＋`-` → `—`、Option＋Shift＋`,` → `《`、Option＋Shift＋`.` → `》`（皆可用 `mod_punct.*` 覆蓋或設為 `none` 關閉）。`key.global.*` 的動作（含 `punctuation_toggle_key`）一律優先於 `mod_punct.*`。

- `chinese_punctuation` 是整體的開關：`on` 時每個符號打全形，`half_width_punctuation` 列出的符號除外；`off` 時全部打半形。
- 設定視窗的「標點」分頁會依目前的 `punctuation_preset`、`zhuyin_layout` 與 `punct.*` 動態列出對應符號的核取方塊，勾選的符號打全形，沒勾的打半形；半形是按鍵本身的字元，只有 Shift＋`,`、Shift＋`.`、Shift＋`'` 例外，半形分別是 `,`、`.`、`;`。游標停在核取方塊上會顯示對應的按鍵。
- 切到英文時照舊打按鍵本身的字元；接在英文字後面的 `'`（`don't`）也一樣。
- 半形是按鍵本身的字元時，沒有組字就交給應用程式，編輯器自動補括號等功能照常運作。
- 前一個字元是數字時，Shift＋`;` 一律打半形 `:`，時間與比例（`3:30`、`10:04`）才不會變成 `3：30`（[ADR-0044](adr/0044-numbers-in-smart-mode.md)）。

#### 自訂標點（`punct.*` 與 `mod_punct.*`）

設定檔裡可以用 `punct.<按鍵>` 與 `mod_punct.<組合>` 覆蓋個別標點（[ADR-0037](adr/0037-zhuyin-layouts-and-punctuation-maps.md)）：

- `punct.<按鍵> = <全形>` 或 `<全形>|<半形>` 或 `none`：省略 `|<半形>` 時半形為該按鍵本身字元；按鍵寫法同 `key.*` 的符號鍵名稱或 `shift+<鍵>`（如 `punct.shift+backslash = ｜`、`punct.shift+minus = ……|_`、`punct.quote = none`）。
- `mod_punct.<組合> = <文字>` 或 `none`：須含 `ctrl`、`alt`、`super` 至少一個修飾鍵。

#### 全形／半形切換鍵

`punctuation_toggle_key` 設定一個按鍵，在智慧注音時切換整體的全形／半形，切換後游標旁會顯示「全」或「半」，和切換中英的「中」「英」一樣（IBus、Fcitx5 在讀音提示的位置顯示「全形標點」或「半形標點」，到下一個按鍵為止）。預設沒有（設定視窗的「全形／半形切換鍵」顯示「無（預設）」）；下拉選單可以選 Ctrl＋.、Ctrl＋Shift＋.、Ctrl＋Shift＋,、Alt＋Shift＋H（macOS 顯示 ⌥⇧H）、Shift＋Space，也可以在設定檔寫其他組合：

- 修飾鍵 `ctrl`、`alt`（macOS 的 Option）、`shift`、`super`（Windows 鍵、macOS 的 Command），以 `+` 接一個按鍵：`space` 或一個英數符號，例如 `ctrl+alt+p`。至少要有一個修飾鍵。
- 要按 Shift 才打得出的符號會自動加上 Shift：`ctrl+>` 就是 `ctrl+shift+.`。`#` 是設定檔的註解，要寫成 `shift+3`。
- 只在智慧注音時有作用；英文時照樣交給應用程式。和 `ctrl_punctuation` 用同一個鍵時，切換鍵優先。
- 用切換鍵切換的狀態所有應用程式共用，並寫進設定檔的 `chinese_punctuation`：設定視窗的「全形標點」開關跟著變，重新開機後也保留。設定視窗開著時，切回它就會顯示新的狀態（macOS 立刻顯示）。
- Windows 的 Store 應用程式與開始功能表的搜尋框不能寫設定檔：在那裡按切換鍵只切換目前的狀態（所有應用程式照樣一起變），設定檔不變，重新開機後回到設定。
- 設定檔裡的 `chinese_punctuation` 改了之後，所有應用程式改用新的設定。
- 不設切換鍵也能用選單切換：Windows 工作列「中／英」按鈕的右鍵選單、macOS 的輸入法選單、IBus 的輸入來源選單、Fcitx5 選單裡的「全形標點」。選單的切換和切換鍵一樣寫進設定檔。

### 注音鍵盤

在設定視窗「按鍵」分頁的「注音鍵盤」或設定檔的 `zhuyin_layout` 選擇 41 鍵的注音鍵盤（[ADR-0037](adr/0037-zhuyin-layouts-and-punctuation-maps.md)、[ADR-0041](adr/0041-mac-punctuation-preset-and-letter-tone-protection.md)）：

- `standard`：大千（標準，預設）。
- `eten41`：倚天 41 鍵。
- `ibm`：IBM 排列（附字母聲調鍵保護：按 `m` 等字母聲調鍵時若可能是更長英文詞的前綴會暫緩完成音節，待下一鍵或 Space 消歧，確保常見英文如 `smart`、`am` 不誤轉注音）。
- `custom:<名稱>`：讀取 te.ime 資料夾下 `keymaps/<名稱>.ini`（可在設定視窗按「開啟鍵位資料夾」開啟資料夾，選單裡的名稱是「自訂：<名稱>」）。自訂檔上限 64 KiB，第一行須為 `# te.ime keymap 1`，其餘每行寫 `<按鍵> = <注音或聲調>` 並完整包含 41 個符號（按鍵與符號皆不可重複）；符號名稱 `comma`、`period`、`slash`、`semicolon`、`quote`、`lbracket`、`rbracket`、`backslash`、`grave`、`minus`、`equal` 可寫名稱或符號本身。若檔有缺漏或無法讀取，設定視窗會提示並暫時改回 `standard`。

### 按鍵

`key.` 開頭的設定改掉某個動作的按鍵（[ADR-0035](adr/0035-keymap-actions-and-presets.md)；Shift 的比對見 [ADR-0039](adr/0039-keymap-default-preset-and-shift.md)，`pc` 與 `mac` 兩個風格見 [ADR-0040](adr/0040-mac-keyboard-preset.md)）。沒寫的動作用 `preset` 的按鍵。Windows 的設定視窗在「按鍵」分頁設定（見下方「在設定視窗設定按鍵」）；macOS 與 Linux 的設定視窗在同一個分頁列出每個動作的鍵，但還不能改，要在設定檔裡寫。設定視窗存檔時只寫入改過的動作，不會替你加上沒寫的動作。

```ini
# Ctrl＋M 也能送出組字
key.comp.commit = enter, ctrl+m
# 單按左 Ctrl 切換智慧注音／英文
key.global.toggle_mode = tap:ctrl_l
```

| 名稱 | `pc` 的按鍵 | `mac` 另加 | 動作 | 說明 |
| --- | --- | --- | --- | --- |
| `key.global.toggle_mode` | 依 `shift_toggle`（`tap:shift`） | | 切換中英 | 切換智慧注音／英文 |
| `key.global.toggle_punctuation` | 依 `punctuation_toggle_key`（沒有） | | 切換全形／半形 | 切換全形／半形標點，只在智慧注音 |
| `key.global.toggle_code_mode` | `none` | | 切換 Code 模式 | 手動開／關開發者 Code 模式（僅在該應用程式的工作階段覆寫） |
| `key.global.toggle_game_mode` | `none` | | 切換遊戲模式 | 手動開／關遊戲模式（僅在該應用程式的工作階段覆寫；遊戲中沒有作用，在文字欄位裡按） |
| `key.comp.add_phrase` | `enter` | | 加入自訂詞 | 把標記的片段加入自訂詞（有標記時才有作用） |
| `key.comp.commit` ✱ | `enter` | | 送出 | 送出組字 |
| `key.comp.commit_raw` | `ctrl+shift+enter` | | 送出原始按鍵 | 依原始輸入按鍵送出整個組字，且不寫進記住的詞 |
| `key.comp.cancel` ✱ | `escape` | | 清除標記或組字 | 清除標記，沒有標記時清除組字 |
| `key.comp.backspace` ✱ | `backspace` | `ctrl+h` | 刪除前一個字 | 刪除游標前的字 |
| `key.comp.delete` | `delete` | `ctrl+d` | 刪除後一個字 | 刪除游標後的字 |
| `key.comp.home`、`key.comp.end` | `home`、`end` | `ctrl+a`、`ctrl+e` | 游標到開頭、游標到結尾 | 游標移到組字開頭、結尾 |
| `key.comp.left`、`key.comp.right` | `left`、`right` | `ctrl+b`、`ctrl+f` | 游標左移、游標右移 | |
| `key.comp.mark_left`、`key.comp.mark_right` | `shift+left`、`shift+right` | | 往左標記、往右標記 | 往左、往右標記片段 |
| `key.comp.open_candidates` | `down` | `ctrl+n` | 開啟候選窗 | |
| `key.comp.accept_completion` | `tab` | | 接受補全 | 接受英文補全（只在有補全時接下按鍵） |
| `key.cand.next` | `down, right` | `ctrl+n, ctrl+f` | 下一個候選 | |
| `key.cand.prev` | `up, left` | `ctrl+p, ctrl+b` | 上一個候選 | |
| `key.cand.first`、`key.cand.last` | `home`、`end` | `ctrl+a`、`ctrl+e` | 第一個候選、最後一個候選 | |
| `key.cand.page_next` | `space, pagedown` | `ctrl+v` | 下一頁 | 候選窗下一頁 |
| `key.cand.page_prev` | `shift+space, pageup` | | 上一頁 | 候選窗上一頁 |
| `key.cand.commit` ✱ | `enter` | | 選擇反白的候選 | |
| `key.cand.cancel` ✱ | `escape, backspace, delete` | `ctrl+h, ctrl+d` | 關閉候選窗 | |
| `key.cand.forget` | `shift+delete` | `shift+backspace` | 忘掉反白的詞 | 把反白的詞從記住的詞裡移除（自訂詞不受影響） |

✱ 必要的動作，至少要有一個鍵。

「動作」欄是設定視窗「按鍵」分頁顯示的動作名稱，「說明」欄補充這個動作做什麼。

兩個內建的按鍵風格：

- `pc`（「PC」）：te.ime 一直以來的按鍵，Windows 與 Linux 的預設。
- `mac`（「Mac」）：`pc` 的所有鍵，再加上表中「`mac` 另加」的鍵，macOS 的預設。這些是 macOS 文字欄位的 Control 編輯鍵：⌃A、⌃E 到開頭、結尾，⌃B、⌃F 左、右，⌃N、⌃P 下、上，⌃H 刪除前一個字（和 ⌫ 相同），⌃D 刪除後一個字（和 Fn＋⌫ 相同）；⌃V 是候選窗下一頁（小麥注音與威注音的做法）。Mac 鍵盤印 delete 的鍵是 ⌫，所以忘詞也可以按 ⇧⌫。組字時這些 Control 鍵編輯組字，不交給應用程式；沒有組字時照舊交給應用程式。
- 兩個風格在三個平台都能選：設定視窗的「按鍵風格」，或設定檔的 `preset`。沒寫 `preset` 時用平台的預設，所以同一份沒寫 `preset` 的設定檔同步到另一個平台時，用那個平台的預設風格。
- 在 Windows 或 Linux 選 `mac` 時，⌃A、⌃F、⌃N、⌃P、⌃V 在「按鍵」分頁標成「注意」：這些是常見的應用程式快捷鍵（全選、尋找、新增、列印、貼上），組字或候選窗開著時不會交給應用程式。

範圍決定動作什麼時候有作用，也決定能用哪些鍵：

- `global`（設定視窗的「全域」）：任何時候，沒有組字也有作用。只能用應用程式不會單獨需要的鍵：有 Ctrl、Alt 或 Super 的組合、`f1`–`f24`、Shift＋具名鍵（例如 `shift+space`）、單按修飾鍵（`tap:`）。
- `comp`（「組字時」）：組字時。不能用會打字的鍵（字母、數字、符號、Space），除非加上 Ctrl、Alt 或 Super。
- `cand`（「選字時」）：候選窗開著時，任何鍵都可以。設成字母或符號的鍵，候選窗開著時就不打字（例如 `key.cand.next = j`）；沒設成動作的 1–9 照舊選擇候選。

按鍵的寫法：

- 多個鍵以逗號分隔；`none` 或空白是不用按鍵。名稱不分大小寫。
- 一個鍵是修飾鍵 `ctrl`、`alt`（macOS 的 Option）、`shift`、`super`（Windows 鍵、macOS 的 Command）以 `+` 接一個按鍵，也可以沒有修飾鍵。
- 按鍵：`space`、`enter`、`tab`、`escape`（或 `esc`）、`backspace`、`delete`（或 `del`）、`insert`、`home`、`end`、`pageup`（或 `pgup`）、`pagedown`（或 `pgdn`）、`left`、`right`、`up`、`down`、`f1`–`f24`、一個字母或數字，或符號鍵的名稱 `comma` `period` `slash` `semicolon` `quote` `lbracket` `rbracket` `backslash` `grave` `minus` `equal`。符號也可以直接寫，但 `,` 是分隔、`#` 是註解，寫名稱比較不會出錯；要按 Shift 才打得出的符號會自動加上 Shift（`ctrl+>` 就是 `ctrl+shift+period`）。
- 單按修飾鍵：`tap:shift`（任一邊）、`tap:shift_l`、`tap:shift_r`、`tap:ctrl_l`、`tap:ctrl_r`，只能用在 `key.global.*`。和單按 Shift 一樣，按下到放開不超過 `shift_tap_timeout_ms`、中間沒有按其他鍵才算。
- 數字鍵盤的數字與符號一律照常打字，不會對到按鍵設定；數字鍵盤的 Enter 就是 `enter`。
- macOS 的鍵盤沒有 Insert：外接 PC 鍵盤的 Insert 在 macOS 是 Help 鍵，te.ime 當成 `insert`。macOS 只有 F1–F20。
- MacBook 的內建鍵盤沒有 Home、End、PageUp、PageDown 與 ⌦：按 Fn＋←、→、↑、↓、⌫ 就是 `home`、`end`、`pageup`、`pagedown`、`delete`。

規則：

- 設成動作的鍵在那個範圍裡不再交給應用程式。改掉一個動作的鍵後，原本的鍵沒有其他動作用時，和其他沒設定的鍵一樣：組字時不做事，沒有組字時交給應用程式。
- 同一個範圍裡一個鍵設給好幾個動作時，上表排在前面、當下能用的動作優先：例如 Enter 有標記時加入自訂詞，沒有標記時送出。
- 按 Shift＋具名鍵而這個範圍沒有設定這個組合、或設定的動作當下不能用時，當成沒按 Shift：例如把 `key.comp.mark_left` 改成 `f3` 之後，組字時的 Shift＋← 就是 ←；`key.comp.add_phrase = shift+enter` 時，沒有標記的 Shift＋Enter 送出組字。
- 一行裡有任何一個鍵讀不懂、或不能用在這個範圍，整行略過，這個動作照舊用 `preset` 的按鍵；必要的動作寫 `none` 也一樣。被略過的行會記在 runtime log。
- 寫了 `key.global.toggle_mode` 就取代 `shift_toggle`，寫了 `key.global.toggle_punctuation` 就取代 `punctuation_toggle_key`，和行的先後無關。這時三個設定視窗都把「單按 Shift」與「全形／半形切換鍵」的下拉選單變成不能選。
- 舊版 te.ime 不認得 `preset` 與 `key.*`，會略過這些行。

作業系統或輸入法框架通常會先拿走下面這些鍵，設給 te.ime 的動作多半沒有反應。設定視窗錄製這些鍵時會先確認，「按鍵」分頁也會標出來（[ADR-0036](adr/0036-settings-tabs-and-shortcut-recording.md)）。清單照各平台的預設快捷鍵（2026-12-14 查閱），系統設定改過時不一定準。

| 平台 | 鍵 | 系統拿來 |
| --- | --- | --- |
| Windows | `super+space`、`super+shift+space`、`ctrl+super+space` | 切換輸入法與鍵盤配置 |
| Windows | `ctrl+space` | 開關中文輸入法 |
| Windows | `super+period`、`super+semicolon` | 表情符號面板 |
| macOS | `ctrl+space`、`ctrl+alt+space` | 切換輸入來源 |
| macOS | `super+space` | Spotlight |
| macOS | `ctrl+super+space` | 表情與符號 |
| Linux | `super+space` | GNOME 與 IBus 切換輸入法，Fcitx5 切換輸入法群組 |
| Linux（Fcitx5） | `ctrl+space` | 開關輸入法 |
| Linux（Fcitx5） | `tap:shift_l`，`tap:shift` 的左 Shift | 有兩個以上的輸入法時暫時切換輸入法（見下方「Fcitx5 的左 Shift」） |

#### Fcitx5 的左 Shift

Fcitx5 的輸入法群組有兩個以上的輸入法時（例如英文鍵盤與 te.ime），單按左 Shift 會切到群組的第一個輸入法，再按一次切回來，不會切換 te.ime 的智慧注音／英文。這是 Fcitx5 的預設快捷鍵，te.ime 收不到這個鍵，也不會去改 Fcitx5 的設定（[ISSUE-0004](issues/0004-fcitx5-shift-trigger-conflict.md)）。可以選一種做法：

- 用右 Shift 切換，不用改設定（`shift_toggle` 是 `both` 或 `right` 時）。
- 讓左 Shift 也切換 te.ime：開啟「Fcitx 5 設定」（`fcitx5-configtool`），在「全域選項」清掉「臨時在第一個與當前輸入法中切換」的左 Shift，再套用。
- 改用別的鍵：在「按鍵」分頁設定「切換中英」，或寫 `key.global.toggle_mode`。

群組裡只有 te.ime 時沒有這個衝突。

#### 在設定視窗設定按鍵

三個設定視窗的「按鍵」分頁，每個動作一列，列出它的按鍵（[ADR-0036](adr/0036-settings-tabs-and-shortcut-recording.md)）。

- 「錄製」：按下後欄位顯示「按下按鍵…」，再按下要用的鍵，加在這個動作原有的鍵後面。記下的是第一個按下的組合鍵；只按一下左右 Shift 或 Ctrl 就放開，記成單按。Esc、Enter、Tab、Backspace 也會被記下，要停止就按「取消」或點其他地方。按到沒有名稱、無法寫進設定檔的鍵，會顯示「不能用這個鍵」。錄製時 te.ime 不會組字。
- 按了沒有反應的鍵，可能是作業系統或其他應用程式先拿走了（例如 Windows 鍵的組合、macOS 的 ⌘Space，或 Linux 桌面的 Super 組合）。
- Linux 記下的是目前鍵盤配置打出的字元。錄製時用的配置和打字時不同，記下的鍵可能不一樣。
- 「其他…」：移除其中一個鍵或全部清除；全域的動作還可以從這裡加入單按 Shift 或 Ctrl。
- 別的動作已經用了的鍵會先問要不要改過來。「單按 Shift」是左右都算：只把單按左 Shift 改給別的動作時，原來的動作留下單按右 Shift，反過來也一樣。
- 「還原」：回到 `preset` 的鍵，存檔時設定檔的那一行改成註解；改過的動作才有這個按鈕。「重設按鍵」還原所有動作與選字鍵。
- 不能用在這個範圍的鍵直接拒絕；別的動作已經用了的鍵，問要不要改給這個動作（必要的動作會因此沒有鍵時拒絕）；系統保留或會擋住其他用法的鍵，先確認。每一列下面列出檢查到的問題：「不能用」「衝突」「系統保留」「注意」。
- Windows 改完按「確定」或「套用」才寫入；macOS 與 Linux 改了就寫入。

### 候選窗與切換

三個設定視窗都在「一般」與「按鍵」分頁有這五個選項（「切換時的組字」與「切換提示」在「一般」，「選字鍵」「按 ↓ 列出」「選字後的游標」在「按鍵」）；選字鍵可以選 `123456789` 或 `asdfghjkl`，其他組合要在設定檔裡寫（[ADR-0035](adr/0035-keymap-actions-and-presets.md) 決策 9）。

- `candidate_select_keys`：候選窗每一列前面顯示選字鍵，按了就選那一列。寫 `asdf` 時每頁 4 個候選，標成 a s d f；字母大小寫都可以，Caps Lock 開著也能選。按著 Shift、或用數字鍵盤時照常打字，不選字；不是選字鍵的鍵會關掉候選窗、照常打字（例如選字鍵是字母時，數字鍵打注音）。選字鍵和 `key.cand.*` 用了同一個鍵時，`key.cand.*` 優先。
- `candidate_anchor`：例如打完「你好」後游標在最後，`auto` 與 `before` 按 ↓ 列出「你好」「好」（到游標為止的詞），`after` 列出「好」（最後一個字開始的詞）；游標在「你」前面時，`auto` 與 `after` 列出「你好」「你」，`before` 列出「你」（到第一個字為止的詞）。
- `cursor_after_choose = after_word`：從候選窗選了詞以後，游標移到那個詞後面，可以接著往後改下一個詞。
- `mode_switch_composition`：只管按鍵（單按 Shift、`key.global.toggle_mode`）切換的時候；Windows 工作列按鈕、選單切換時組字照舊保留。`keep`（保留）是組字留在組字區，之後的按鍵改用新的模式處理，所以中文與英文並排（[ADR-0003](adr/0003-smart-and-english-modes.md)）；`commit`（送出）送出的就是組字區看到的文字，未完成的按鍵照原樣送出；`clear`（清除）丟掉組字。
- `switch_notice = off`：不顯示游標旁的通知；工作列、選單列、輸入來源選單與 Fcitx5 狀態區的中／英與全形標點照常顯示。

只用數字鍵打出的字（`10` 加 Space 是「班」、`194` 是「敗」），在智慧注音裡緊鄰數字、或左右被空白與英文隔開而沒有和旁邊的字成詞時，會顯示成原本打的數字（[ADR-0044](adr/0044-numbers-in-smart-mode.md)）。按 ↓ 時這種字的候選最前面是原本打的數字，所以數字被轉成中文、或中文被當成數字時，都能在這裡改回來；選數字不會記住。

數字前後的中文會參考旁邊的數字選字，`總共 1999 元` 的「元」、`第2名` 的「第」（[ADR-0045](adr/0045-number-word-pairs.md)）；數字接在英文後面時（`win10`）不算。記住的詞仍然優先：選過「地」之後，`第2名` 會打成「地2名」，按 ↓ 改。

### 英文候選

智慧注音打英文時，按 ↓ 列出英文單字（[ADR-0038](adr/0038-english-word-selection.md)）。三個設定視窗的「詞庫與英文」分頁都提供以下所有英文與智慧判斷選項。

- 游標在正在打的英文後面，或在組字區裡的一段英文之中或後面時，↓ 列出英文單字；選中的詞取代整段英文。游標後面緊接著注音時，照舊列出中文（`candidate_anchor = before` 時先看游標前的英文）。
- 列出的順序：先列使用者記住的英文詞（`learned/en-words.txt`）與自訂英文詞（`user-english.txt`）中以輸入開頭的詞（最近選過的在前），再列詞表裡和打的字相同的寫法（`iphone` → `iPhone`、`cia` → `CIA`、`dont` → `don't`），接著是以它開頭、比較長的字，依常用程度、長短、字母排列，最多 45 個（5 頁）。比較長的字跟著打的大小寫：全小寫給詞表的寫法，開頭大寫給開頭大寫（`App` → `Apple`），兩個字以上全大寫給全大寫。所有格（`apple's`）只在打完整個字（`apples`）時列出。
- 選字鍵、翻頁、Enter、Esc 和中文的候選窗相同。沒有可以列出的字時，↓ 不做事，英文也不會被切斷。在英文候選上按 `Shift+Delete`（Mac 風格也支援 `⇧⌫`；動作「忘掉反白的詞」）會就地把反白的英文詞從記住的英文詞裡移除，並同步到其他應用程式與 `te-sync`（自訂英文詞不受影響）。
- 選了英文以後，那段英文就定案：後面接著打的注音從頭判斷；組字只有英文時按 Space，連同空白送出。若設定 `english_select_append_space`：`on` 選詞後一律補空白，`smart` 只在接著輸入英文字母時補空白。
- `english_popup_auto = on` 時，英文打滿 `english_min_chars` 個字母會自動跳出英文候選（Code 模式下不自動跳出）：此時 Space 照常加空白或送出而不翻頁（翻頁用 PageDown／PageUp），Backspace 直接刪掉一個字母，候選跟著更新；選字鍵照常打字（數字可以接著打注音或數字），Enter 送出打的字，這時候選沒有反白也不顯示選字鍵。按 ↓ 等方向鍵或翻頁鍵進入候選窗後，才有反白與選字鍵，並用選字鍵或 Enter 選字（第一次按 ↓ 反白目前的字）；滑鼠隨時可以點選。
- `english_in_english_mode = on`（設定視窗的「英文模式也組字」）時，英文模式也會組字並提供英文候選與補全（Code 模式下自動停用）。終端機與密碼欄等英文輸入的場合，行為會和原本不同。
- `smart_english = off` 時，智慧注音不再自動把按鍵轉成英文或切分英文接注音（同槽位注音取代、打不成有效音節時清掉未完成讀音；Shift＋字母仍可輸入大寫英文，單按 Shift 照舊切到英文）。`bare_initial = zhuyin` 時，單一裸聲母鍵（如 `a`、`s`）直接按 Space 會打出注音符號本身。
- 詞表是內建的 SCOWLv2 美式 size 35／50／60（[data-sources](data-sources.md)），size 越小越常用。

### 英文補全

智慧注音打英文時，讀音提示的位置會顯示一個以它開頭、比較長的英文字（[ADR-0038](adr/0038-english-word-selection.md) 決策 3），按 Tab，或在組字結尾按 →，就換成那個字。可在三個設定視窗的「詞庫與英文」分頁設定。

- 補全是 ↓ 列出的第一個英文候選（含記住的英文詞與自訂英文詞），而且要比打的字長：打 `appl` 顯示 `apple`，打 `app` 時第一個候選就是 `app`，不顯示補全；`dont` 顯示 `don't`。大小寫的規則和英文候選相同（`english_case_variants`）。
- 英文至少要有 `english_min_chars` 個字母（預設 2）；游標要在正在打的英文後面，或緊接在組字區裡的一段英文後面。候選窗開著、正在標記片段、讀音提示有注音或處於 Code 模式時不顯示。
- 接受以後和選了英文候選一樣定案（並依 `english_select_append_space` 處理空白，送出後寫進記住的英文詞）。不想要補全就繼續打字，補全會跟著更新或消失；沒有補全時 Tab 和以前一樣不做事。
- 接受補全的鍵可以在 `key.comp.accept_completion` 改，→ 一律只在組字結尾接受。

### 中英之間加空白

`auto_space = on` 時，組字區裡的中文與相鄰的半形英文字母、數字之間會多一個半形空白，送出的內容也有（[ADR-0057](adr/0057-space-between-chinese-and-english.md)）。預設關閉。

- 兩個方向都加：`你 iPhone 好`、`在 2026 年`。標點旁邊不加，已經打了空白的地方不會再加。
- 還可能變成注音的按鍵旁邊先不加，打完或送出時才加，畫面才不會一直晃動。
- 這個空白不能單獨刪除；刪掉旁邊的英文時會一起消失。
- 只看同一次組字：先送出中文、再打英文時不會加。Code 模式與「送出原始按鍵」也不加。
- 詞庫與自訂詞裡中英相連的詞（例如 `T恤`）照原本的寫法。

### Code 模式（開發者）

Code 模式是疊加在智慧注音與英文兩個模式之外的開發者模式（[ADR-0042](adr/0042-code-mode.md)）：

- **觸發方式**：`code_mode_auto_ide = on`（預設）時，切換到內建清單中的 IDE、程式編輯器或終端機（涵蓋 VS Code／VSCodium、Cursor、Windsurf、Zed、Xcode、Android Studio、Fleet、JetBrains `com.jetbrains.*`／`jetbrains-*`、Sublime Text、Helix、Kate、Geany、GNOME Text Editor、Emacs、Neovide、Vim／MacVim、Eclipse、Notepad++、Terminal、iTerm2、Ghostty、Alacritty、Kitty、WezTerm、Warp、Rio、Tabby、Hyper、GNOME Terminal／Console、Konsole、Xfce Terminal、Foot、Tilix、Terminator、Windows Terminal、PowerShell／pwsh、Command Prompt、IDLE 等，詳見設定視窗的「內建清單」）自動開啟；也可以用四個平台輸入法選單的「Code 模式」或 `key.global.toggle_code_mode`（動作「切換 Code 模式」）手動切換（記憶在該應用程式的工作階段內），或直接在輸入法選單為目前使用中的應用程式設定規則（見下一項）。
- **輸入法選單的規則**：macOS 的選單有子選單「X」的 Code 模式（X 是目前的應用程式），裡面是「一律開啟」、「一律開啟：智慧注音」、「一律開啟：英文」、「不開啟」、「清除規則」。Windows、IBus、Fcitx5 的選單一次只列一項，依這個應用程式現在的規則而定：沒有規則或已排除的是「在「X」一律開啟 Code 模式」，內建清單自動開啟的是「在「X」不開啟 Code 模式」，已經設成一律開啟的是「清除「X」的 Code 模式規則」。IBus 與 Fcitx5 取得的應用程式名稱，在 Flatpak 或 Wayland 的應用程式上可能和執行檔名稱不同，清單裡填的名稱就對不上；這時讓那個應用程式在最前面，用輸入法選單的「在這個應用程式一律開啟 Code 模式」（選單上寫成「在「X」一律開啟 Code 模式」，X 是 te.ime 取得的名稱），規則就會用 te.ime 取得的名稱記下來。
- **比對、萬用字元與單一應用程式的起始模式**：`code_mode_apps` 與 `code_mode_exclude_apps` 以逗號分隔（寫 `none` 或留空代表清空），支援一般 `*` 萬用字元（`*` 可放前、中、後，但單獨 `*` 會被忽略）且不分大小寫，並同時比對完整識別字（macOS bundle ID、Windows `.exe`、Linux 的執行檔名稱／IBus client）與路徑最後一段；`code_mode_exclude_apps` 優先於 `code_mode_apps` 與內建清單。`code_mode_apps` 項目可附帶 `:smart` 或 `:english` 後綴（如 `com.microsoft.VSCode:smart`）單獨覆寫進入該應用程式的起始模式，未指定時沿用 `code_mode_entry`。
- **設定視窗**：三個平台的設定視窗在「一般」分頁的「Code 模式」區塊提供應用程式清單；Windows 是按「應用程式清單…」開啟「Code 模式應用程式」對話框，macOS 是在「App 規則」按「App 清單…」開啟「Code 模式 App」視窗。輸入欄填識別字（macOS 是 Bundle ID，Windows 與 Linux 是執行檔名稱，都可以用 `*`），按「加入」或「排除」；在輸入欄按 Enter（macOS 是 Return）等於按「加入」。每個項目的規則是「預設」（照 `code_mode_entry`）、「智慧注音」（`:smart`）、「英文」（`:english`）或「排除」（放進 `code_mode_exclude_apps`），內建清單裡的項目標「內建」，可以展開「內建清單」查看。macOS 按「＋」選「選擇 App…」、「執行中的 App…」、「最近使用的 App」或「輸入 Bundle ID…」，也可以把 App 拖放到清單；選取規則後在下方的「規則」選單更改，按「－」或 Delete 鍵移除。「最近使用的 App」只暫存在記憶體，最多 10 筆；Linux 有「已安裝的應用程式…」與「瀏覽…」；Windows 有「瀏覽…」（選 `.exe` 或 `.lnk`）、「從視窗選擇…」與「內建清單…」。
- **Code 模式的智慧注音**：一般單鍵／Shift 標點維持半形且括號／引號等非識別字符號先送出英文組字再放行給編輯器（保留 IDE 自動配對括號）；組字有中文時，右邊的 `"`、`)`、`]`、`}` 也一樣，所以要先選好字再打右邊的符號，之後的 `Enter` 會直接交給應用程式；單獨一個 `,`、`;`、`-`、`.`、`/` 加空白就是符號本身，不是注音；運算子、左括號、逗號後面的數字一律是數字（`user_id = 284`、`f(a, -4)`），要在那裡打「大」「愛」等只用數字鍵的字，請先打引號，或改用一般的智慧注音，註解裡不受影響；單字母的變數也會保留英文（`x, y`、`for i in`、`n - 1`），有時要等打了後面的運算子才從中文變回字母，行首、註解與一般文字後面的「資料」「失敗」「一個」照常可以打，但「喔」等少用的一聲字要在註解裡、中文後面或一般的智慧注音才打得出來；修飾鍵標點（`mod_punct.*`、`ctrl_punctuation`）照常可用。打到識別字中間（如 `user_id`、`std::vec`、`src/main.rs`、`v1.2`、`gpt4`、`getURL`）會鎖定為英文、不誤切注音；在空白或 `//`、`#`、引號、括號後面照常打中文。`Tab`／`→` 英文自動補全在 Code 模式下停用，以免干擾編輯器補全。
- **Vim 友善切換與 `commit_raw`**：`code_vim_mode = on`（預設；設定視窗的「Esc 切回英文」）時，在 Code 模式的智慧注音沒有組字、沒有候選窗的情況下按 `Esc`（或未被佔用的 `Ctrl+[`）會切回英文並放行按鍵進編輯器；組字誤轉為中文時，可用 `key.comp.commit_raw`（動作「送出原始按鍵」，預設 `ctrl+shift+enter`）一鍵送出原始按鍵，且不寫進記住的詞。

### 遊戲模式

遊戲模式讓你用 te.ime 玩 Minecraft 等遊戲，不必切到其他輸入法或英文鍵盤（[ADR-0048](adr/0048-game-mode-minecraft.md)）。它和 Code 模式一樣疊加在智慧注音與英文之外，目前只有 Windows；macOS 與 Linux 的 Minecraft 在遊戲中不把按鍵交給輸入法，本來就沒有這個問題。

- **什麼時候開啟**：`game_mode_auto = on`（預設）時，切換到 Minecraft 基岩版（`Minecraft.Windows.exe`），或執行 Minecraft Java 版的 `javaw.exe`／`java.exe` 時自動開啟。Java 版是看命令列裡的固定字串認出來的；命令列含登入資料，te.ime 只在記憶體裡比對，不記錄也不存檔。也可以用輸入法選單的「遊戲模式」或 `key.global.toggle_game_mode`（動作「切換遊戲模式」）在目前的應用程式手動開關，到應用程式重新啟動或設定改變為止。
- **遊戲中**：遊戲表示現在沒有可以打字的文字欄位時（Windows 上是遊戲關閉輸入法、解除輸入法 context，或遊戲用的 SDL 3 回報沒有開著文字輸入），按鍵都交給遊戲：單按 Shift（蹲下）、Ctrl（衝刺）不切換中英、不顯示通知，也不會重新開啟輸入法。
- **打開文字欄位時**：由 `game_command_keys`（預設 `/`）打開的用英文，其他（`T` 開的聊天、滑鼠點開的告示牌與鐵砧）用智慧注音。按住 Shift（蹲下）時按 `/` 也算。te.ime 看的是遊戲中最後按的一個鍵；26.3 起的 Java 版使用 Vulkan 時在遊戲中不把按鍵交給輸入法，改看文字欄位打開後第一個放開的鍵與當時還按著的鍵（例如 `/` 還沒放開就打 `t`）。這些鍵只在記憶體裡。使用 Vulkan 時，進遊戲後第一次打開的文字欄位還不會這樣判斷，會沿用當時的中英，第二次起才正常。打字中照常運作，單按 Shift 照常切換。`game_command_keys` 的寫法同 `key.*`，不能用單按修飾鍵；`none` 是一律智慧注音。只能在設定檔改。
- **舊版 Minecraft**：Java 版 1.21.11 以前（含大部分模組包）在遊戲中不關輸入法，te.ime 分不出遊戲中與打字中，遊戲模式沒有效果，智慧注音會把 WASD 組成注音。安裝 mod IMBlocker（第三方，te.ime 不附）之後，行為和新版相同。26.1 起的 Java 版不需要。
- **和 Code 模式**：遊戲模式開著時 Code 模式關閉。同一個應用程式不能同時是兩邊的規則：在其中一邊加入時，從另一邊移除。
- **應用程式清單**：`game_mode_apps` 與 `game_mode_exclude_apps` 的寫法同 `code_mode_apps`（不能加 `:smart`／`:english`），排除優先。輸入法選單一次只列一項：沒有規則或已排除的是「在「X」使用遊戲模式」，內建清單認出的是「在「X」不使用遊戲模式」，已經加入的是「清除「X」的遊戲模式規則」。設定視窗在「一般」分頁的「遊戲模式」區塊按「應用程式清單…」開啟「遊戲模式應用程式」：每個項目是「使用」或「不使用」，也可以「移除」；「瀏覽…」「從視窗選擇…」「內建清單…」和 Code 模式相同。
- 把 `javaw.exe` 加進 `game_mode_apps`，所有 Java 程式都會用遊戲模式；被誤認的程式只是在沒有文字欄位時單按 Shift 不切換，打字照常。

### 「每個應用程式分開」的「應用程式」

`mode_scope = app` 在設定視窗的「模式範圍」選「每個應用程式分開」（macOS 是「每個 App 分開」，IBus 是「每個輸入框分開」），模式依下表的單位分開記住。IBus 的選項雖然叫「每個輸入框分開」，通常先看客戶端識別字，識別字泛用或沒有時才一個輸入框一個模式。

| 平台 | 以什麼區分 |
| --- | --- |
| Windows | 每個執行中的應用程式（行程）。同一個應用程式的多個視窗共用一個模式 |
| macOS | 每個 App（bundle ID） |
| Fcitx5 | 每個應用程式名稱；框架拿不到名稱時，每個輸入框分開 |
| IBus | 客戶端識別字（`focus_in_id`）；為泛用名稱（如 `xim`、`gtk-im`）或框架未提供時，每個輸入框分開 |

## 記住選過的詞與自訂詞

te.ime 會記住你在候選窗選過的詞，連同它前面的詞和後面的第一個字（[ADR-0025](adr/0025-user-dictionary-and-learning.md)、[ADR-0033](adr/0033-context-override-and-decay-learning.md)、[ADR-0049](adr/0049-learned-words-in-context.md)、[ADR-0050](adr/0050-learned-words-when-the-next-differs.md)）：

- 前後都一樣時，用你選過的字：把「我在看一次」改成「我再看一次」並送出，下次打同一句就是「再」，「我在家」不受影響。
- 前面相同、後面接的字不同時，記住的詞和詞庫一起比較，不一定勝出。
- 前後文沒見過時，兩個字以上的詞用最近選過的寫法（選過「計畫」，之後都是「計畫」）；單字則和詞庫一起比較，所以在「你說得對」選了「得」，「你的書」還是「的」。比較少見的字要多選幾次，才會在沒見過的前後文出現（[ADR-0052](adr/0052-learned-character-strength.md)）。
- 只改詞裡的一個字（把「計劃」的「劃」改成「畫」）時，記住的是整個詞「計畫」，用在同樣的前後文。

緊接在英文後面選的詞只記在英文後面：例如在 `commit` 後面選了「再」，之後英文後面打 ㄗㄞˋ 是「再」，句首照樣是「在」（[ADR-0046](adr/0046-learned-words-after-english.md)）。偶發選過一次且長期未再使用的詞，在約 173 次選字後權重會自然淡出自動轉換、退回候選窗前段；常用詞與 `user-phrases.txt` 自訂詞則不會衰減。組字區也支援常見編輯與快捷操作：

- `Delete`／`Home`／`End`：在組字區向後刪除游標後的單位，或跳至開頭／結尾（[ADR-0032](adr/0032-editing-keys-and-candidate-navigation.md)）。
- 候選窗 `PageDown`／`PageUp`／`Shift+Space`：雙向翻頁，`Home`／`End` 跳至第一項／最後一項，單純 `Delete` 關閉清單。
- 就地加詞：組字區以 `Shift+←`／`Shift+→` 標記一段已轉換的連續字詞後按 `Enter`，直接寫進 `user-phrases.txt` 並立即生效（`Esc` 只取消標記）。
- 就地刪詞：候選窗反白某一個記住的詞（含記住的英文詞）時按 `Shift+Delete`（動作「忘掉反白的詞」），立即忘掉這個誤記的詞（自訂詞不受影響）；反白的是改過的那個字（「計畫」的「畫」）時，因此記住的整個詞也一起忘掉；並同步到其他應用程式與 `te-sync`。

記住的中文詞與英文詞各自最多 10,000 筆（互不佔配額），超過時忘掉最久沒用的。

這些檔案和設定檔放在同一個資料夾（上表的 `te.ime` 資料夾）：

| 檔案 | 內容 |
| --- | --- |
| `user-phrases.txt` | **中文自訂詞**，在設定視窗按「開啟自訂詞檔」，或自己用文字編輯器建立。一行一個 `詞<Tab>讀音`，讀音是以空白分隔的注音，例如 `妳好<Tab>ㄋㄧˇ ㄏㄠˇ`；`#` 開頭的是註解。一個詞最多 32 個字、16 個音節，檔案超過 1 MiB 整個不讀。存檔後切換視窗就會生效 |
| `user-english.txt` | **英文自訂詞**，在設定視窗按「開啟自訂英文詞檔」，或自己用文字編輯器建立。一行一個詞：只由英文字母與撇號組成（例如 `OpenAI`、`Kubernetes`），或同時有英文字母與數字的縮寫（例如 `GPT4`、`k8s`，見下方）；`#` 開頭的是註解，每個詞最多 64 字元，檔案超過 1 MiB 整個不讀。存檔後切換視窗就會生效 |
| `learned` 資料夾 | **記住的詞**，由 te.ime 寫入：中文存在 `words.txt`、`journal-<數字>.txt` 與 `journal-sync.txt`，英文存在 `en-words.txt`、`en-journal-<數字>.txt` 與 `en-journal-sync.txt`，各自累積到一定數量時合併回基準檔；`lock` 用來避免同時寫入，`reset` 記錄最近一次清除 |

- 「詞庫與英文」分頁的「開啟自訂詞檔」「開啟自訂英文詞檔」用文字編輯器開啟檔案；還沒有檔案時先建立一份只有寫法說明的檔案（`#` 開頭，不會讀成詞）。有哪一行沒讀到時，按鈕下面會寫「user-phrases.txt 第 2、5 行格式不正確」；超過 5 行時只列前 5 行與總行數。整個檔案沒讀到時寫「超過 1 MiB，沒有讀取」或「不是 UTF-8 編碼，沒有讀取」。改完存檔，切回設定視窗就會重新檢查。
- 想全部忘掉：在設定視窗按「清除記住的詞…」，會問「清除所有記住的詞？」，確認後清除，無法復原，同步的其他裝置也會清除；也可以刪除 `learned` 資料夾（會一併清除記住的中文詞與英文詞）。正在打字的應用程式切換視窗之後就會忘掉，不必先關掉。自訂詞（`user-phrases.txt` 與 `user-english.txt`）不受影響。有使用同步外掛時，其他裝置下次同步也會清除（[ADR-0026](adr/0026-forgetting-and-the-shared-folder.md)）。
- 自訂詞裡的音節即使內建詞庫沒有（例如「覅 ㄈㄧㄠˋ」），智慧注音也會把那串按鍵當成注音。
- 只有字母的自訂英文詞（`user-english.txt` 或資料包裡的詞，不分大小寫）打完按 Space 不會被切成中文，後面直接打注音也會切在詞的後面。內建詞表沒有的字遇到這種情況時，把它加進自訂英文詞就能解決：例如 `standup` 原本會變成「stand因」，加進去之後就是 `standup`。只從候選選過、te.ime 自己記住的英文詞沒有這個效果。詞的前幾個鍵如果先組成完整的讀音，照舊是中文，例如 IBM 配置的 `tsmc`（M 是聲調鍵）。
- 含數字的縮寫（`user-english.txt` 或資料包裡同時有英文字母與數字的詞，不分大小寫）在智慧注音裡保持英文（[ADR-0047](adr/0047-developer-abbreviations-with-digits.md)）：打到的聲調鍵如果剛好接成這種詞或它的開頭，那個鍵就是英文（`gpt4` 不會變成「gp赤」）；整個詞打完按 Space 不會切開；詞後面直接打注音，注音會切成中文（`用gpt4寫`）。它也會出現在英文候選與補全裡，但選了不會被記住。Code 模式不受影響。
  - 詞本身或它的開頭如果是能打的讀音，那個讀音就打不出來：例如加了 `mp3`，ㄩㄣˇ「允」就不能用同樣的鍵打（「允許」）。倚天 41 與 IBM 配置的鍵位不同，例如倚天 41 的 `s3` 是「死」。
  - 第一個鍵是聲調鍵的詞（標準配置的 `4k`、`3g`）沒有效果：按下聲調鍵時還沒有組字，數字直接送出。
  - 「開發者縮寫」資料包（`dev-terms`，原始碼的 `plugins/dev-terms/`）收錄了一批在三種配置都檢查過、不會吃掉讀音的縮寫，可以從「外掛目錄…」安裝；v0.1.0-beta.10 起也附在 GitHub Release（`te-plugin-dev-terms-1.0.0.zip`）。
- Windows 的 Store 應用程式讀得到其他應用程式記住的詞、自訂詞與資料包，但在 Store 應用程式裡選的詞只記在那個應用程式裡、關掉就忘記。

## 外掛

te.ime 本體只做基礎功能，其他功能可以自己選擇安裝外掛（[ADR-0024](adr/0024-extensions-and-sync.md)、[ADR-0027](adr/0027-plugin-descriptor-and-data-packs.md)、[ADR-0043](adr/0043-plugin-distribution-and-management.md)）。外掛放在 te.ime 資料夾的 `plugins` 裡，一個外掛一個資料夾，資料夾名稱就是外掛的 id。三個平台的設定視窗「外掛」分頁都提供：

- **從資料夾安裝…**：選擇下載或解壓後的外掛資料夾（資料夾名稱不必先改成 id），安裝前先檢查 `plugin.ini`，再問「安裝「X」？」；已經裝過同一個外掛時是「覆蓋安裝「X」？」。確認視窗的第二行是「種類・授權」（例如「資料包・Apache-2.0」），是程式的話會多一行「這是程式外掛，會以你的權限執行。」；版本、作者與說明在裝好之後的外掛清單裡看。macOS 另支援從 Finder 直接拖放外掛資料夾到清單。
- **外掛清單**：每個外掛一列，標題是「名稱（資料包，1.0）」或「名稱（程式，0.1.0）」，下面是「授權・作者」（`license`、`author`），再來是說明（`description`）與首頁（`homepage`，macOS 可以點開）；描述檔有問題時顯示原因。沒有外掛時顯示「還沒有外掛」。
- **啟用、重新整理與移除…**：每個外掛可以即時啟用或停用；「重新整理」重新掃描外掛資料夾；「開啟資料夾」開啟 `plugins` 資料夾（macOS 的這兩個在「其他…」選單裡）；「移除…」問「移除「X」？」（會刪除外掛檔案），確認後刪除外掛資料夾，同時清理 `disabled_plugins`。
- **外掛目錄…**：開啟「外掛目錄」視窗，列出目錄裡的外掛。每一列是「名稱　版本　[來源] [種類]」，來源是「官方」、「已驗證」或「第三方」，種類是「資料包」或「程式」；後面的狀態是「已安裝」、「可更新」（目錄的版本較新）或「不支援」（這個平台或 te.ime 版本不能用），沒有狀態就是可以直接安裝（macOS 的列用標籤顯示來源、種類與「可更新」「已安裝」，第二行是「授權・作者・大小・已安裝 版本」）。Windows 與 Linux 選一個外掛會顯示說明、「授權・作者」、首頁與「已安裝 版本」；按鈕依狀態是「安裝」、「更新」或「重新安裝」，確認視窗是「安裝「X」？」（或「更新「X」？」、「重新安裝「X」？」），第二行是「種類・來源・授權」，是程式的話會多一行「這是程式外掛，會以你的權限執行。」。
- **目錄網址**：預設是官方目錄（[te.ime-plugins](https://github.com/Twcat0503/te.ime-plugins)，目前收錄跨裝置同步（`te-sync`）、開發者縮寫與範例資料包），可以填其他 HTTPS 目錄網址再按「載入」，「官方目錄」回到官方目錄。狀態列顯示「官方目錄・N 個外掛」；其他目錄顯示「非官方目錄・N 個外掛，未經 te.ime 審核」（macOS 在警告圖示旁顯示「非官方目錄，未經 te.ime 審核。」，狀態列只寫「N 個外掛」），裡面的外掛一律標成「第三方」，確認視窗多一行「未經 te.ime 審核，請確認你信任發布者。」；載入不了時是「無法載入目錄」。
- **從網址安裝**：在外掛目錄視窗下方填 `github:<owner>/<repo>[@tag]` 或 `https://….zip`，按「檢查並安裝…」安裝第三方外掛（macOS 分兩步：先「檢查」，再按「安裝…」，已經裝過同一個外掛時是「覆蓋安裝…」）。te.ime 先下載並檢查，再問「安裝第三方外掛「X」？」（已經裝過時是「覆蓋安裝第三方外掛「X」？」）；確認視窗列出「種類・授權」、網址與 `SHA-256：…`，是程式的話多一行「這是程式外掛，會以你的權限執行。」，最後一行是「未經 te.ime 審核，請確認你信任發布者。」，確認後才安裝。
- **SHA-256**：`https://….zip` 一律要填；`github:` 來源只有在 GitHub Release 既沒有 `SHA256SUMS`、檔案也沒有 digest 時才要填。Windows 與 Linux 的欄位標「SHA-256（.zip 網址必填）」，`github:` 來源不需要時可以留空；macOS 的欄位標「SHA-256」，一律要填。SHA-256 只確認檔案下載完整，不代表發布者可信。
- 下載由另外執行的 `te-plugin` 經系統的 `curl` 進行，解壓前先檢查 SHA-256，輸入法本身不連網。Linux 沒有 `curl` 時要先安裝（`sudo apt install curl`）；v0.1.0-beta.12 起的 `.deb` 預設會一起裝。

| 種類（`kind`） | 內容 |
| --- | --- |
| 資料包（`data`） | 額外的詞：中文詞（`phrases`，格式同 `user-phrases.txt`）與／或英文詞（`english_phrases`，格式同 `user-english.txt`，和自訂英文詞一樣保持英文）。只補內建詞庫、自訂詞與記住的詞都沒有的詞，排在候選窗後面，不蓋過內建詞庫與你記住的詞。每個資料檔最多 4 MiB，全部資料包合計最多 100,000 個詞 |
| 程式（`program`） | 另外執行的程式，例如跨裝置同步。te.ime 本身不會啟動它，也不連網；由你自行執行，它只讀寫 te.ime 資料夾裡的檔案 |

每個外掛資料夾裡有一個描述檔 `plugin.ini`，寫明 id、名稱、版本、種類（`data` 是資料包，`program` 是程式）與授權（選填 `author`、`homepage`、`description`、`min_te_ime`）；格式見 [ADR-0027](adr/0027-plugin-descriptor-and-data-packs.md) 與 [ADR-0043](adr/0043-plugin-distribution-and-management.md)，範例在原始碼的 `plugins/example-pack/`。描述檔有問題的外掛不會被使用，設定視窗會顯示原因。

停用外掛：在設定視窗停用它，或在設定檔寫 `disabled_plugins = <id>`（多個以逗號分隔）。切換視窗之後生效。

## 檢查更新

設定視窗「一般」分頁的「更新」區塊顯示目前的版本。按「檢查更新」時連網，查 te.ime 與已安裝的外掛有沒有新版（[ADR-0051](adr/0051-automatic-updates.md)）；除非開啟下面的「自動更新」，沒有按就不會連網。te.ime 不會自己安裝。

- **有新版 X**：
  - Windows 與 macOS 可以按「下載並安裝」。macOS 會先提醒你安裝後要登出再登入，按「取消」就不會下載。下載並核對簽章後，系統會請你確認：Windows 是「使用者帳戶控制」，macOS 要輸入系統管理員的密碼。不確認就不會安裝。設定與記住的詞不受影響。
  - 「開啟下載頁」以瀏覽器開啟那一版在 GitHub 的發佈頁，可以自己下載安裝。Linux 只有這個按鈕；Windows 的設定程式不在 `Program Files\te.ime`、macOS 的輸入法不是由安裝檔安裝時，也只有這個按鈕。
  - Windows 開著「智慧型應用程式控制」時，後面會加上「（智慧型應用程式控制可能會擋下）」：te.ime 沒有簽章，現在這一版能執行，不表示新版也能。可以照常按「下載並安裝」；新版被擋下時會換回原本的版本。
  - 使用測試版時也會列出更新的測試版；使用正式版時只列出正式版。更新來源選「開發版」時，不論目前是哪一種版本，都只列出更新的開發版。
- **已安裝 X**：Windows 上已經開著的應用程式，重新開啟後才會用到新版；macOS 要登出再登入。
- **無法更新：…**：冒號後面是原因。可以再按一次「下載並安裝」，或從下載頁自己安裝。Windows 上原因是「Windows does not run …」時，表示 Windows 不讓新版執行，後面是 Windows 自己的說明；從下載頁安裝同一版也一樣會被擋下。
- **外掛有新版：…**：按「外掛目錄…」更新。只檢查官方目錄裡的外掛；沒有裝外掛時不會連到外掛目錄。
- **無法檢查更新：…**：冒號後面是原因。te.ime 與外掛分開檢查，一邊失敗時另一邊照樣顯示結果。「這個版本還不能檢查更新」表示這一版還沒有放進用來核對更新資訊的公鑰，請直接到 [GitHub Releases](https://github.com/Twcat0503/te.ime/releases) 看有沒有新版。

**自動更新**（Windows 與 Linux 要是裝好的那一份；Linux 還要以 systemd 啟動，例如 Ubuntu）選了就立即生效，不必按「套用」。第一次打開設定視窗時會問一次「自動檢查更新？」，選「關閉」或直接關掉就不再問：

- **關閉（預設）**：只有按「檢查更新」時才連網。
- **通知**：每天檢查一次，有新版時以系統的通知告訴你，按通知就會開啟設定視窗。同一版只通知一次。
- **自動下載**（Windows 與 macOS）：另外先下載並核對 te.ime 的安裝檔，之後仍要自己按「下載並安裝」。來自官方目錄、沒有改過的外掛會直接更新；v0.1.0-beta.13 之前安裝的外掛，要從「外掛目錄…」更新過一次才會自動更新。計量付費的連線上不下載，只通知；macOS 的「低數據模式」也算。
- **通知並更新外掛**（Linux）：有新版時通知，並直接更新外掛，條件和上一項相同。te.ime 本身由系統的套件管理，不會下載，要從下載頁安裝新的 `.deb`。

沒有選「關閉」時，打開設定視窗也會檢查一次，所以錯過通知也看得到新版。開著「勿擾」時，Windows 與 Linux 的通知會留在通知中心最多 4 小時，macOS 的會留到你打開設定視窗。檢查由 Windows 的工作排程器，或 Linux 的 systemd 使用者 timer（`ibus-teime-update.timer`、`te-ime-fcitx5-update.timer`）啟動，做完就結束；選「關閉」會停用這個排程。macOS 由執行中的輸入法啟動 `te-plugin` 來檢查。移除 te.ime 後都不會再檢查。

macOS 第一次選「通知」或「自動下載」時，系統會問要不要允許 te.ime 的通知。不允許時，「自動更新」下面會顯示「系統設定未允許通知」，按「開啟系統設定」可以改；這時打開設定視窗仍會檢查。

**更新來源**（Windows 與 macOS）選了就立即生效，不必按「套用」：

- **發行版**（預設）：發佈頁上的版本，包含測試版。
- **開發版**：每次改動原始碼後自動建置的版本，通過自動測試就發佈，沒有人先看過，也不一定在實機測試過。想提早試用新功能，而且能自己處理問題時再選。

手動安裝開發版不會改變更新來源。從開發版改回發行版不會換回舊版，要等到更新的發行版才會列出。更新來源只存在這台裝置（te.ime 資料夾的 `updates.ini`），不會同步，「全部重設」也不會改它。

檢查與下載由另外執行的 `te-plugin` 經系統的 `curl` 進行，輸入法本身不連網。它只從 GitHub 下載更新資訊與安裝檔，不會送出版本、設定或任何打字內容，但 GitHub 看得到你的 IP 位址。更新資訊有簽章，簽章不符時不會使用；安裝檔和更新資訊裡的 SHA-256 不同時不會安裝。

`te-plugin` 不讀取你的 `.curlrc`。要經過 proxy 才能連到 GitHub 時，設定環境變數 `HTTPS_PROXY`，再重新開啟設定視窗。macOS 的設定視窗讀不到寫在 `.zprofile` 等 shell 設定檔裡的變數，要用 `launchctl setenv HTTPS_PROXY <網址>` 設定並重新啟動輸入法，重新開機後要再設定一次（還沒有在 Mac 上試過）。

## 跨裝置同步

同步外掛 `te-sync` 在你的多台裝置之間同步設定、自訂詞與記住的詞（[ADR-0028](adr/0028-sync-plugin.md)）。資料經由你自己的雲端硬碟資料夾（OneDrive、iCloud Drive、Dropbox、Google Drive、Syncthing 等）或你自己架設的 hub 傳遞，上傳前以你設定的同步密碼加密；te.ime 沒有伺服器，也不需要帳號。輸入法本身不會連網。

同步外掛沒有放進 te.ime 的安裝檔。從 v0.1.0-beta.7 起，GitHub Release 會附上各平台的 `te-plugin-sync-<版本>-<平台>.zip`，解壓後在「外掛」分頁用「從資料夾安裝…」安裝，或直接在「外掛目錄…」安裝；也可以從原始碼建置，命令列用法見 [`plugins/sync/README.md`](../plugins/sync/README.md)。

裝好之後，在三個平台設定視窗的「外掛」分頁，`sync` 那一列按「設定同步…」，開啟「跨裝置同步」視窗，可以建立或加入同步群組、立即同步、選擇同步的項目與只留在本機的設定，以及開關登入後的背景同步（Windows 工作排程器、macOS LaunchAgent、Linux systemd 的使用者 timer）。設定視窗另外執行 `te-sync` 來做這些事；同步金鑰與 hub 密鑰存在作業系統的憑證庫（Windows DPAPI、macOS 鑰匙圈、Linux Secret Service），密碼用標準輸入傳給 `te-sync`，不會出現在命令列。

不必開啟這個視窗，「外掛」分頁的 `sync` 那一列就看得到這台裝置有沒有在同步：

- 「尚未設定」：這台裝置沒有在同步，就算開著「自動同步」也一樣。
- 「上次同步：3 分鐘前」：開著「自動同步」時，如果停在很久以前，就是同步一直沒有成功；按「設定同步…」再按「立即同步」看原因。
- 「無法讀取同步狀態」：按「設定同步…」看原因。
- 沒有這一行：外掛停用了。

這一行在開啟「外掛」分頁、回到設定視窗或按「重新整理」時更新。它由設定視窗執行 `te-sync status` 讀取，不會連網；macOS 與 Linux 的鑰匙圈鎖住時，系統可能會要你解鎖。

「跨裝置同步」視窗最上面的狀態列顯示目前的狀態，下面的內容跟著變：

- 「讀取中…」是正在查詢；查不到時是「無法讀取同步狀態」，視窗最下面一行是原因，按「重新整理」重新讀取。
- 「已停用」：同步外掛被停用了。先到「外掛」分頁啟用它，再回來按「重新整理」。
- 「尚未設定」：選「同步方式」（共用資料夾或自架 hub），填「資料夾」（按「瀏覽…」選）或「hub 網址」、「hub 密鑰」（只有自架 hub 要填）、「同步密碼」與「確認密碼」，按「開始同步」。共用資料夾是雲端硬碟（OneDrive、iCloud Drive、Dropbox 等）或 SMB 網路磁碟上的資料夾；hub 網址用 `https://`，`http://` 只接受區網、VPN 等私有位址。「自架 hub」旁邊的「?」（macOS 在 hub 網址欄旁邊）用瀏覽器開啟[架設同步用的 hub](sync-hub.md)，裡面有架設步驟與連不上時的處理方式。「確認密碼」只有第一台裝置要填：第一台裝置會建立同步群組，所以要輸入兩次同一個密碼；之後的裝置只輸入同步密碼，就加入現有的群組。完成後顯示「已建立同步群組」或「已加入同步群組」，下一行是這次同步的結果。在欄位裡按 Enter（macOS 是 Return）等於按「開始同步」。
- 「共用資料夾：路徑」或「自架 hub：網址」：已經設定好。「上次同步：3 分鐘前」（不到一分鐘是「剛剛」，還沒同步過是「尚未同步」）；「立即同步」同步一次，「重新整理」重新讀取狀態，「停止同步…」會問「停止同步這台裝置？」，已同步的資料與本機的詞都會保留。
- 加入群組時，設定與自訂鍵位以群組的為準；自訂詞則兩邊合併，這台裝置才有的詞接在群組的檔案後面。無法合併時（檔案不是 UTF-8，或合起來超過 1 MiB）用群組的檔案，這台原本的檔案留在旁邊，檔名後面加 `.bak`（例如 `user-phrases.txt.bak`）。之後以最後改的那一份為準，刪掉的詞其他裝置也會刪掉。
- 停止同步後再加入同一個群組，也是第一次加入：停止期間其他裝置刪掉的自訂詞，如果這台還留著，會再加回群組。不想要的詞請在加入之後再刪一次。
- 同步的結果寫成「已同步（其他 2 台裝置）・新增 3 個詞・更新 settings.ini、user-phrases.txt」這樣：只有一台裝置時是「已同步」，後面依情況接「已清除記住的詞」、「已上傳」或「N 份無法讀取」，用「・」連起來。

設定好之後，視窗下半部有三個區塊：

- 「同步內容」：「設定」（`settings.ini`）、「自訂鍵位」（`keymaps/`）、「自訂詞」（`user-phrases.txt`、`user-english.txt`）、「記住的詞」（`learned`），可以分別關掉。關掉的項目不上傳也不下載，不會刪掉其他裝置上的資料。
- 「不同步」是只留在本機的設定（`local_settings`）：預設勾「字級」（`font_scale`）、「按鍵風格」（`preset`）與「標點風格」（`punctuation_preset`），另外可以勾「Caps Lock」（`caps_lock`）、「模式範圍」（`mode_scope`）與「Code 模式應用程式」（macOS 是「Code 模式 App」；`code_mode_apps` 與 `code_mode_exclude_apps`），或在「其他」填設定名稱（以逗號分隔，不認得的名稱會顯示「不認得的設定：名稱」），按「套用」。同步來的 `settings.ini` 不會蓋掉這些設定，改這些設定也不會上傳。`disabled_plugins` 一律只留在本機。
- 「自動同步」：選「啟用」與頻率（每 1 分鐘、每 5 分鐘（預設）、每 15 分鐘、每 30 分鐘、每 60 分鐘），按「套用」。

視窗不顯示裝置名稱、te.ime 資料夾和金鑰存在哪裡；要看這些，在命令列執行 `te-sync status`。

## 重設、匯出與匯入

三個平台的設定視窗都可以把設定還原成預設、匯出成檔案，或從檔案匯入（[ADR-0036](adr/0036-settings-tabs-and-shortcut-recording.md) 決策 6、7）。

- 「一般」分頁的「全部重設…」：會問「重設所有設定？」（會先備份成 settings.ini.bak），確認後先把設定檔複製成同一個資料夾的 `settings.ini.bak`，再換成所有設定都是預設值的檔案。自訂詞、記住的詞與外掛的檔案不受影響。
- 「按鍵」分頁的「重設按鍵…」：會問「重設所有按鍵？」（其他設定不變），確認後還原所有動作與選字鍵。Windows 的「重設按鍵」不會先問。
- 「匯出…」：開啟「匯出設定」，匯出視窗裡目前的設定（Windows 包括還沒套用的改動），可以選「全部設定」或「按鍵與標點」；macOS 在選擇存檔位置的面板裡選。「含外掛開關」預設不勾，因為外掛要在每台裝置各自安裝。自訂詞與記住的詞不在裡面。
- 「匯入…」：先問「匯入「檔名」？」，列出「會改變 N 項設定」、「略過 N 行」、「按鍵問題」，以及來自其他平台的按鍵（例如在 Windows 顯示「在 macOS 匯出：Super 鍵在 Windows 是 Windows 鍵。」）；由較新版本匯出的檔案還有「由較新版本匯出，不認得的設定會略過。」，同意後才寫入。寫入前先把設定檔複製成 `settings.ini.bak`（上一次的備份會被取代）；設定檔裡你自己寫的註解與匯入檔沒提到的設定都會留著。超過 64 KiB 或看不出是設定檔的檔案不匯入。Windows 的設定視窗裡還有沒套用的改動時，會先問「捨棄沒套用的改動並匯入？」；macOS 與 Linux 改了就存，不會問。

匯出的檔案和設定檔的格式相同，前幾行是註解：

```ini
# te.ime settings 1
# platform: windows
# sections: keys, punctuation
chinese_punctuation = on
...
preset = pc
candidate_select_keys = asdfghjkl
...
key.comp.commit = enter, ctrl+m
```

- 第一行標明格式的版本；版本比目前的 te.ime 新時，匯入前會提醒有些設定可能讀不懂。
- `platform` 是匯出的平台。按鍵的寫法各平台通用，但 `super` 在 Windows 是 Windows 鍵、在 macOS 是 Command、在 Linux 是 Windows 標誌鍵，從其他平台匯入有 `super` 的按鍵時會提醒；各平台先拿走的鍵也不同，匯入後新出現的問題會列出來。
- `sections` 是匯出了哪些部分：`general`（一般）、`keys`（按鍵）、`punctuation`（標點）、`dictionary`（詞庫與英文）、`plugins`（外掛的開關）。這些部分的設定都會寫出，預設值也寫；按鍵只寫你改過的動作。匯入時，包含 `keys` 的檔案沒寫的動作會回到 `preset` 的鍵，其他部分的設定不變。
- 沒有第一行的檔案（例如直接複製的 `settings.ini`）也可以匯入，只套用寫在裡面的設定。

## 範例

```ini
# 只用右邊的 Shift 切換，每個應用程式分開記住中英模式
shift_toggle = right
mode_scope = app

# Ctrl＋逗號打全形逗號
ctrl_punctuation = on

# 括號與波浪號打半形，Ctrl＋Shift＋. 切換全形／半形標點
half_width_punctuation = （ ） ～
punctuation_toggle_key = ctrl+shift+.

# 候選窗大一點
font_scale = 125

# 不再記住選過的詞
learning = off

# 停用範例資料包與同步外掛
disabled_plugins = example-pack, sync
```

## 有問題時

- 改了沒生效：確認存檔了，再切換到其他視窗後切回來。路徑要和上表一樣（三個設定視窗都可以按「開啟設定檔」開啟實際使用的檔案）。
- 想知道哪一行被略過：三個設定視窗的上方會顯示「設定檔有 N 處無效」，按「查看…」列出行號、設定名稱與原因（超過上限的部分是「還有 N 處」）；macOS 與 Linux 再按「開啟設定檔」直接修改，Windows 會問「開啟設定檔？」。也可以開啟 runtime log（[logging](architecture/logging.md)），會記下被略過的行號與名稱，不記其他內容。
- 打字打到一半，組字區的內容突然不見：te.ime 內部出錯時會丟掉組字中的內容，那個按鍵交給應用程式，之後可以繼續打（[ADR-0053](adr/0053-crash-policy.md)）。已經送出的文字與記住的詞不受影響。累計出錯三次後，te.ime 在那裡不再處理按鍵，打出來的都是英文；重新啟動那個應用程式就會恢復，還是一樣的話，登出再登入。Linux 的 IBus 是所有應用程式一起變成這樣，切換到別的輸入法再切回來就會恢復。回報問題時請附上 runtime log 裡 `panic at` 開頭的那一行，它只有程式的位置，沒有打過的內容（[logging](architecture/logging.md)）。
- macOS 登入後選了 te.ime，但在每個 App 都打不出字：先切到「ABC」就能打字。登出再登入，或在「終端機」執行 `pkill -x TeIME` 再切回 te.ime，讓它重新啟動。設定與記住的詞不受影響。v0.1.0-beta.13 與更早的版本在登入時系統太忙就可能遇到（[ISSUE-0035](issues/0035-macos-login-no-keys.md)）。
- 輸入法或應用程式整個當掉時，系統可能留下當機資訊。te.ime 不會上傳它，要自己找：
  - macOS：打開「主控台」，在左邊的「當機報告」找 `TeIME` 開頭的項目。
  - Linux：`coredumpctl list ibus-engine-teime`（IBus）或 `coredumpctl list fcitx5`（Fcitx5），`coredumpctl info` 看出錯的位置。系統沒有裝 `systemd-coredump` 時不會留下。
  - Windows：預設只在「事件檢視器」的「Windows 記錄 → 應用程式」留下出錯的模組與位置。要留下 dump 得由系統管理員開啟（[Microsoft 的說明](https://learn.microsoft.com/windows/win32/wer/collecting-user-mode-dumps)）。
  - **dump 檔是記憶體的內容，可能包含你打過的字**，不要貼到公開的 issue。回報時只寫出錯的模組與位置就夠了。
