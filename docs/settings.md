# te.ime 設定

te.ime 的設定存在一個純文字檔，四個平台共用同樣的格式（[ADR-0023](adr/0023-user-settings.md)）。改完存檔後，**切換到其他視窗再切回來**就會生效，不必重新開機或重新開 app。

## 怎麼開啟

| 平台 | 方式 |
| --- | --- |
| Windows | 在工作列的「中／英」按鈕上按右鍵 →「設定…」，或從開始功能表開「te.ime 設定」。視窗裡的「開啟設定檔」可以直接用記事本編輯 |
| macOS | te.ime 是目前的輸入方式時，按選單列的輸入法選單 →「te.ime 設定…」。改了就存，不用按確定；視窗下方的「用『文字編輯』打開設定檔」可以直接編輯（[ADR-0029](adr/0029-macos-settings-window.md)） |
| Ubuntu（IBus、Fcitx5） | IBus：te.ime 是目前的輸入來源時，GNOME 頂列的輸入來源選單 →「te.ime 設定…」，或從 GNOME「設定 → 鍵盤 → 輸入來源」打開 te.ime 注音的設定。Fcitx5：te.ime 作用中時，Fcitx5 選單 →「te.ime 設定…」，或在 Fcitx5 設定工具（KDE 是系統設定的 Fcitx 5）的輸入法清單選 te.ime 按「設定」（Ubuntu 24.04 的設定工具會先開一個對話框，再按裡面的按鈕）。改了就存，不用按確定；視窗下方的「用文字編輯器打開設定檔」可以直接編輯（[ADR-0030](adr/0030-linux-settings-window.md)）。也可以不開視窗，直接用文字編輯器開下表的檔案 |

Store app（例如 Microsoft Store 的搜尋框）用的 te.ime 只能讀到允許 app container 讀取的檔案。Windows 的設定視窗每次開啟與存檔時，會替整個 te.ime 資料夾加上這個權限（te.ime 第一次記住詞時也會），之後放進資料夾的檔案都讀得到。在那之前自己用記事本**新建**的設定檔、自訂詞或外掛，開一次設定視窗，Store app 裡就讀得到（[ADR-0026](adr/0026-forgetting-and-the-shared-folder.md)）。

## 檔案位置

| 平台 | 路徑 |
| --- | --- |
| Windows | `%APPDATA%\te.ime\settings.ini` |
| macOS | `~/Library/Application Support/te.ime/settings.ini` |
| Linux | `$XDG_CONFIG_HOME/te.ime/settings.ini`；沒設 `XDG_CONFIG_HOME` 時是 `~/.config/te.ime/settings.ini` |

解除安裝不會刪除設定檔，不需要時自己刪掉即可。

## 格式

- UTF-8 文字，一行一個 `名稱 = 值`，名稱不分大小寫。
- `#` 或 `;` 開頭的行是註解；值後面的 `# …` 也是註解。
- 沒寫的設定用預設值。不認得的名稱、不合法的值會被略過，其他行照常生效。
- 同一個名稱寫兩次，以後面的為準。
- 超過 64 KiB 的檔案整個不讀。

Windows、macOS、Linux 的設定視窗與全形／半形的快捷鍵存檔時，只改有變的設定那幾行（v0.1.0-beta.5 之後的版本；beta.5 的快捷鍵會把其他設定改寫成標準寫法）；你自己寫的註解、其他行與寫法（例如 `yes`）都會留著。同一個資料夾的 `settings.lock` 是空檔案，用來避免兩個程式同時存檔，刪掉也會再建立。

## 選項

| 名稱 | 值 | 預設 | 說明 |
| --- | --- | --- | --- |
| `shift_toggle` | `both`、`left`、`right`、`off` | `both` | 單按哪一個 Shift 切換智慧注音／英文。`off` 是不用 Shift 切換（Windows 還可以按工作列按鈕） |
| `shift_tap_timeout_ms` | 0–5000 | 250 | Shift 按住多久（毫秒）以內放開才算「單按」。0 是不限時間 |
| `caps_lock` | `upper`、`lower` | Windows、Linux `upper`；macOS `lower` | `upper`：只鎖定大寫，智慧模式照樣打注音（Windows、Linux 的預設）。`lower`：一律打英文，按住 Shift 打大寫（Mac 注音的慣例） |
| `mode_scope` | `global`、`app` | `global` | `global`：所有程式共用一個中英模式。`app`：每個程式各自記住（見下方） |
| `default_mode` | `smart`、`english` | `smart` | te.ime 啟動時的模式；`mode_scope = app` 時是每個程式第一次打字時的模式 |
| `chinese_punctuation` | `on`、`off` | `on` | 智慧注音模式下，Shift＋符號鍵與 `'` `[` `]` 打全形中文標點（，。？「」等）。`off` 時打半形（見下方「全形與半形標點」） |
| `half_width_punctuation` | 標點，以空白分隔 | （空白） | 全形標點開著時，仍然打半形的符號，例如 `（ ） ～`。寫全形、半形或按鍵的字元都可以（`（`、`(` 都是 Shift＋9）。空白是全部全形 |
| `punctuation_toggle_key` | 快捷鍵，例如 `ctrl+.`；空白是不使用 | （空白） | 智慧注音模式下切換全形／半形標點的快捷鍵。預設沒有，要自己設定 |
| `ctrl_punctuation` | `on`、`off` | `off` | 智慧注音模式下，Ctrl＋`,` `.` `'` `;` `/` 與 Ctrl＋Shift＋`1` 打「，。、；？！」。開啟後這幾個按鍵不會再交給 app 當快捷鍵（例如編輯器的 Ctrl＋/） |
| `font_scale` | 50–300 | 100 | 讀音提示框、候選窗與中／英切換通知的字級（百分比）。只用在 Windows 與 macOS；IBus、Fcitx5 的候選窗字型跟著框架的面板設定 |
| `learning` | `on`、`off` | `on` | 記住在候選窗選過的詞，下次同一個讀音優先用它（見下方「記住選過的詞」）。`off` 時不再記新的詞，已經記住的照樣使用 |
| `disabled_plugins` | 外掛 id，以逗號分隔 | （空白） | 關掉的外掛（見下方「外掛」）。外掛裝好就啟用 |

開關類的值也可以寫 `true`／`false`、`yes`／`no`、`1`／`0`。

### 全形與半形標點

智慧注音模式下，下面 14 個符號鍵打全形或半形標點（[ADR-0034](adr/0034-punctuation-width.md)）。半形是按鍵本身的字元，只有 Shift＋, Shift＋. Shift＋' 打 `,` `.` `;`（它們自己的鍵是注音鍵）：

| 按鍵 | 全形 | 半形 |
| --- | --- | --- |
| Shift＋, | ， | , |
| Shift＋. | 。 | . |
| ' | 、 | ' |
| Shift＋' | ； | ; |
| Shift＋; | ： | : |
| Shift＋/ | ？ | ? |
| Shift＋1 | ！ | ! |
| [ ] | 「 」 | [ ] |
| Shift＋[ Shift＋] | 『 』 | { } |
| Shift＋9 Shift＋0 | （ ） | ( ) |
| Shift＋` | ～ | ~ |

- `chinese_punctuation` 是整體的開關：`on` 時每個符號打全形，`half_width_punctuation` 列出的符號除外；`off` 時全部打半形。
- 設定視窗的「標點」區有 14 個核取方塊，勾選的符號打全形，沒勾的打半形。
- 英文模式照舊打按鍵本身的字元；接在英文字後面的 `'`（`don't`）也一樣。
- 半形是按鍵本身的字元時，沒有組字就交給程式，編輯器自動補括號等功能照常運作。

#### 切換的快捷鍵

`punctuation_toggle_key` 設定一個快捷鍵，在智慧注音模式下切換整體的全形／半形，切換後游標旁會顯示「全」或「半」，和切換中英的「中」「英」一樣（IBus、Fcitx5 在讀音提示的位置顯示「全形標點」或「半形標點」，到下一個按鍵為止）。預設沒有快捷鍵；設定視窗的下拉選單可以選 Ctrl＋.、Ctrl＋Shift＋.、Ctrl＋Shift＋,、Shift＋Space，也可以在設定檔寫其他組合：

- 修飾鍵 `ctrl`、`alt`（macOS 的 Option）、`shift`、`super`（Windows 鍵、macOS 的 Command），以 `+` 接一個按鍵：`space` 或一個英數符號，例如 `ctrl+alt+p`。至少要有一個修飾鍵。
- 要按 Shift 才打得出的符號會自動加上 Shift：`ctrl+>` 就是 `ctrl+shift+.`。`#` 是設定檔的註解，要寫成 `shift+3`。
- 只在智慧注音模式有作用；英文模式下照樣交給程式。和 `ctrl_punctuation` 用同一個鍵時，快捷鍵優先。
- 快捷鍵切換的狀態所有程式共用，並寫進設定檔的 `chinese_punctuation`：設定視窗的「全形標點」開關跟著變，重新開機後也保留。設定視窗開著時，切回它就會顯示新的狀態（macOS 立刻顯示）。
- Windows 的 Store app 與開始功能表的搜尋框不能寫設定檔：在那裡按快捷鍵只切換目前的狀態（所有程式照樣一起變），設定檔不變，重新開機後回到設定。
- 設定檔裡的 `chinese_punctuation` 改了之後，所有程式改用新的設定。
- 不設快捷鍵也能用選單切換：Windows 工作列「中／英」按鈕的右鍵選單、macOS 的輸入法選單、IBus 的輸入來源選單、Fcitx5 選單裡的「全形標點」。選單的切換和快捷鍵一樣寫進設定檔。

### 「每個程式各自記住」的「程式」

| 平台 | 以什麼區分 |
| --- | --- |
| Windows | 每個執行中的程式（行程）。同一個程式的多個視窗共用一個模式 |
| macOS | 每個 app（bundle ID） |
| Fcitx5 | 每個程式名稱；框架拿不到名稱時，每個輸入框各自 |
| IBus | IBus 不提供程式名稱，每個輸入框各自 |

## 記住選過的詞與自訂詞

te.ime 會記住你在候選窗選過的詞（[ADR-0025](adr/0025-user-dictionary-and-learning.md)、[ADR-0033](adr/0033-context-override-and-decay-learning.md)）：例如先在「過得」或句首選了「她／得」並送出以後，te.ime 會依目前的前一個詞（上下文）與該讀音一起記住偏好，讓不同語境下的改選（「她是」與「你他」）互不干擾；沒有見過的前詞則退回最近選過的一般學習詞。偶發選過一次且長期未再使用的學習詞，在約 173 次選字後權重會自然淡出自動轉換、退回候選窗前段；常用詞與 `user-phrases.txt` 自訂詞則不會衰減。組字區也支援常見編輯與快捷操作：

- `Delete`／`Home`／`End`：在組字區向後刪除游標後的單位，或跳至開頭／結尾（[ADR-0032](adr/0032-editing-keys-and-candidate-navigation.md)）。
- 候選窗 `PageDown`／`PageUp`／`Shift+Space`：雙向翻頁，`Home`／`End` 跳至第一項／最後一項，單純 `Delete` 關閉清單。
- 就地加詞：組字區以 `Shift+←`／`Shift+→` 標記一段已轉換的連續字詞後按 `Enter`，直接寫進 `user-phrases.txt` 並立即生效（`Esc` 只取消標記）。
- 就地刪詞：候選窗高亮某一已學習詞時按 `Shift+Delete`，立即遺忘該筆誤學詞（自訂詞不受影響），並同步到其他程式與 `te-sync`。

最多記 10,000 筆學習紀錄，超過時忘掉最久沒用的。

這些檔案和設定檔放在同一個資料夾（上表的 `te.ime` 資料夾）：

| 檔案 | 內容 |
| --- | --- |
| `user-phrases.txt` | **自訂詞**，自己用文字編輯器建立。一行一個 `詞<Tab>讀音`，讀音是以空白分隔的注音，例如 `妳好<Tab>ㄋㄧˇ ㄏㄠˇ`；`#` 開頭的是註解。一個詞最多 32 個字、16 個音節，檔案超過 1 MiB 整個不讀。存檔後切換視窗就會生效 |
| `learned` 資料夾 | **記住的詞**，由 te.ime 寫入：`words.txt` 是整理好的一份，`journal-<數字>.txt` 是每個執行中的 te.ime 各自新記的詞，累積到一定數量時合併進 `words.txt`；`journal-sync.txt` 是同步外掛從其他裝置帶來的詞。`lock` 用來避免同時寫入，`reset` 記錄最近一次清除 |

- 想全部忘掉：在設定視窗按「清除記住的詞…」，或刪除 `learned` 資料夾。正在打字的程式切換視窗之後就會忘掉，不必先關掉。自訂詞不受影響。有使用同步外掛時，其他裝置下次同步也會清除（[ADR-0026](adr/0026-forgetting-and-the-shared-folder.md)）。
- 自訂詞裡的音節即使內建詞庫沒有（例如「覅 ㄈㄧㄠˋ」），智慧注音模式也會把那串按鍵當成注音。
- Windows 的 Store app 讀得到其他程式記住的詞、自訂詞與資料包，但在 Store app 裡選的詞只記在那個 app 裡、關掉就忘記。

## 外掛

te.ime 本體只做基礎功能，其他功能可以自己選擇安裝外掛（[ADR-0024](adr/0024-extensions-and-sync.md)、[ADR-0027](adr/0027-plugin-descriptor-and-data-packs.md)）。外掛放在 te.ime 資料夾的 `plugins` 裡，一個外掛一個資料夾，資料夾名稱就是外掛的 id；Windows 的設定視窗有「開啟外掛資料夾」，macOS 與 Linux 的有「打開外掛資料夾」。

| 種類 | 內容 |
| --- | --- |
| 資料包 | 額外的詞，格式和 `user-phrases.txt` 相同。只補內建詞庫沒有的讀音，排在候選窗後面，不會改變內建詞庫與你記住的詞的結果。每個資料包最多 4 MiB，全部最多 100,000 個詞 |
| 獨立程式 | 另外執行的程式，例如跨裝置同步。te.ime 本身不會啟動它，它只讀寫 te.ime 資料夾裡的檔案 |

每個外掛資料夾裡有一個描述檔 `plugin.ini`，寫明 id、名稱、版本、種類與授權；格式見 [ADR-0027](adr/0027-plugin-descriptor-and-data-packs.md)，範例在原始碼的 `plugins/example-pack/`。描述檔有問題的外掛不會被使用，設定視窗會顯示原因。

關掉外掛：在設定視窗關掉它，或在設定檔寫 `disabled_plugins = <id>`（多個以逗號分隔）。切換視窗之後生效。

## 跨裝置同步

同步外掛 `te-sync` 在你的多台裝置之間同步設定、自訂詞與記住的詞（[ADR-0028](adr/0028-sync-plugin.md)）。資料經由你自己的雲端硬碟資料夾（OneDrive、iCloud Drive、Dropbox、Google Drive、Syncthing 等）或你自己架設的 hub 傳遞，上傳前以你設定的同步密碼加密；te.ime 沒有伺服器，也不需要帳號。輸入法本身不會連網。

目前是命令列程式，還沒有放進安裝檔，用法見原始碼的 [`plugins/sync/README.md`](../plugins/sync/README.md)。各裝置的 `disabled_plugins` 不會被同步。

## 範例

```ini
# 只用右邊的 Shift 切換，每個程式各自記住中英模式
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

# 關掉範例資料包與同步外掛
disabled_plugins = example-pack, sync
```

## 有問題時

- 改了沒生效：確認存檔了，再切換到其他視窗後切回來。路徑要和上表一樣（Windows 可以在設定視窗按「開啟設定檔」確認）。
- 想知道哪一行被略過：開啟 runtime log（[logging](architecture/logging.md)），會記下被略過的行號與名稱，不記其他內容。
