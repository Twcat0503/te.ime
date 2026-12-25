# ADR-0029: macOS 設定視窗與共用的設定編輯介面

- 狀態：已接受
- 日期：2026-12-11
- 範圍：macos
- 取代：—

## 背景

[ADR-0023](0023-user-settings.md) 先做了 Windows 的設定視窗，macOS、IBus、Fcitx5 只讀設定檔，介面之後做。維護者 2026-12-11 要求確認 Mac 版的基礎功能（記憶、選字等）與「自定義設定功能」。確認結果：記憶與選字由共用核心經 C ABI 提供，Mac 前端不用另外寫（`te_engine_new` 自動掛上使用者詞庫、`activateServer` 時 `te_settings_refresh` 重讀，候選窗的 ↓、數字、方向鍵、Space 翻頁、滑鼠點選都在核心或已有的 `HintPanel`）；但 Mac 沒有設定介面，使用者只能自己用文字編輯器寫 `settings.ini`，也沒有清除記住的詞、開關外掛的按鈕。

Windows 設定程式是 Rust，直接用 `te-core` 讀寫設定檔（保留使用者的註解與不認得的行）。Mac 前端是 Swift，只能經 C ABI 使用核心。

## 決策

1. **設定檔的編輯放在核心，經 C ABI 給前端**（`te_settings_editor_*`）：開啟時讀一次設定檔與外掛清單；以設定檔的名稱與值（`"shift_toggle"`、`"right"`）讀寫單一設定，值由核心檢查，不合法時回傳 false、不改變；存檔用 `te_core::settings::save`（與 Windows 設定程式同一個函式：保留使用者的行、先寫 `.ini.new` 再改名）；`TePluginInfo` 列出外掛的 ID、名稱、版本、種類、無法使用的原因與是否啟用；`te_settings_editor_set_plugin_enabled` 改 `disabled_plugins`（不在清單上的 ID 保留原位，同 Windows）。清除記住的詞是 `te_user_words_forget`（[ADR-0026](0026-forgetting-and-the-shared-folder.md) 的 `forget_learned`，並立刻重讀這個行程的使用者詞庫）。之後 Linux 的設定介面可以沿用。

2. **設定視窗在輸入法行程裡**，用 SwiftUI 的分組表單（`Form` + `.formStyle(.grouped)`，macOS 13 起），外觀接近「系統設定」。macOS 上一個輸入法行程服務所有 app，所以設定存檔後，各 app 下次取得焦點（`activateServer`）時就會讀到；不另外做一個設定 app，安裝與簽章都不用改。（2026-12-25 起，表單放在工具列的分頁裡，見 [ADR-0054](0054-macos-settings-toolbar-and-sdk.md)。）

3. **從輸入法選單開啟**：te.ime 是目前的輸入方式時，選單列的輸入法選單有「te.ime 設定…」（`IMKInputController.menu()`）；系統呼叫 `showPreferences:` 時也打開同一個視窗。Info.plist 的 `LSBackgroundOnly` 改成 `LSUIElement`：純背景的 app 不適合顯示可操作的視窗，`LSUIElement` 一樣沒有 Dock 圖示（小麥注音也是這樣做）。

4. **改了就存**，不做「確定／取消／套用」：Mac 的設定視窗慣例是即時生效。每次打開視窗都重新讀設定檔，手動編輯過的內容不會被舊的畫面蓋掉。

5. **項目與 Windows 相同**，只改 Mac 的說法：單按 Shift（「不用 Shift 切換」，Mac 沒有工作列按鈕）、按住門檻、Caps Lock（Mac 預設「打英文」排第一）、中英模式（每個 app 各自記住，以 bundle ID 區分）、開始時的模式、中文標點、Control＋符號、記住選過的詞、清除記住的詞（先確認、取消是預設）、字級、外掛的開關與「打開外掛資料夾」、「用『文字編輯』打開設定檔」（沒有檔案時先寫一份列出所有選項的檔案）。選單沒有文字輸入框，不會遇到在自己的視窗裡用自己打字的問題。

6. **選項清單放在不依賴 AppKit 的 `SettingsModel` 模組**，和 `HintLayout` 一樣可以用 `swift test` 測試（數字清單在設定檔寫了不在清單裡的值時，把它插入正確的位置，同 Windows）。

## 考慮過的選項

- **在 Swift 裡自己解析與寫入 `settings.ini`**：同一個格式兩份程式，保留註解、預設值註解化等規則容易不一致；核心已經有完整的寫入規則與測試。
- **只提供 `te_settings_set_string` 一類寫完就存的函式**：每改一項就讀寫一次檔案，也沒辦法列出外掛；編輯器物件可以一次讀、多次改。
- **獨立的設定 app**（另一個 `.app`，像 Windows 的 `te-settings.exe`）：要另外打包、簽章、從輸入法啟動另一個程式；Windows 這樣做是因為 DLL 跑在別人的行程裡，Mac 的輸入法本來就是自己的行程。
- **用 `InputMethodServerPreferencesWindowControllerClass` 讓 IMK 建立視窗**：要一個 `NSWindowController` 子類別與 nib，自己建立視窗比較直接；仍然覆寫 `showPreferences:` 開同一個視窗。
- **AppKit 手刻版面**：程式較長、要自己處理對齊與深色模式；SwiftUI 的分組表單在 macOS 13 就有。

## 後果

- 核心：`Settings::value`、`Settings::set_value`、`Settings::set_plugin_enabled`、`settings::save`；Windows 設定程式改用後兩者，不再自己寫一份。C ABI 多了 `TeSettingsEditor`、`TePluginInfo`、`TE_PLUGIN_*` 與 8 個函式，`te_ime.h` 以 cbindgen 重新產生。
- 以單元測試（`te-core` settings）與 C ABI 測試涵蓋：讀寫單一設定、外掛開關、存檔保留使用者的行與 CRLF、清除記住的詞立刻生效、NULL 與沒有設定資料夾。
- Swift 的部分（`SettingsModel` 與測試、`SettingsStore`、`SettingsView`、`SettingsWindowController`、輸入法選單、`LSUIElement`）在 Windows 上無法編譯，要在 Mac 上 `build.sh`、`swift test` 與實機確認（[ISSUE-0002](../issues/0002-macos-frontend-unverified.md)）：選單出現「te.ime 設定…」、視窗會跑到最前面、改設定後切回 app 生效、清除記住的詞、外掛開關、`LSUIElement` 沒有改變輸入法的其他行為。
- macOS 14 起 app 的啟用是「合作式」的，從輸入法選單開啟時視窗可能不會成為作用中的視窗；程式另外用 `orderFrontRegardless` 讓它至少出現在最前面，實機再確認。
