# ISSUE-0002: macOS 前端未經實機驗證

- 狀態：處理中
- 範圍：macos
- 嚴重度：高
- 建立：2026-12-03
- 解決：—

## 現象

`frontends/macos/` 的 Swift 程式、`Package.swift`、`module.modulemap`、`Info.plist`、`build.sh` 撰寫時的開發環境沒有 Mac。2026-12-03 起在 CI（macos-15）編譯通過，但還沒有在 Mac 上安裝、註冊為輸入法並實際打字。

## 重現／驗證方式

1. 在 Mac 或 CI（xcode-27）執行 `sh frontends/macos/build.sh`，應產生 `dist/macos/TeIME.app` 並通過 `codesign --verify`。
2. 有 Mac 時：`sh frontends/macos/build.sh --install`，到「系統設定 → 鍵盤 → 輸入方式」加入 te.ime，在 TextEdit 以智慧注音打 `su3cl3` + Enter 應出現「你好」（內建詞庫，[ADR-0013](../adr/0013-builtin-dictionary.md)）；單按 Shift 切到英文後打 `abc` 應直接輸出英文。
3. `log stream --predicate 'subsystem == "io.github.twcat0503.inputmethod.TeIME"'` 應看到 `te.ime started`。
4. 有 Mac 時：輸入法選單的「設定…」應開啟設定視窗，分頁是「一般」「按鍵」「標點」「詞庫與英文」「外掛」；視窗只放標籤，每個標籤的說明在 [te.ime 設定](../settings.md)。

## 分析

高風險點（依研究 03）：

- ~~`module.modulemap` 用相對路徑引用 header，SwiftPM 是否接受~~（CI 編譯通過，已驗證）。
- ~~`Info.plist` 的 InputMethodKit 鍵值（`ComponentInputModeDict`、`tsInputModeListKey` 等）來自社群範例，未對照 Apple 官方文件~~（2026-12-10：實機可以註冊、加入與打字）。
- ~~ad-hoc 簽章的輸入法能否被系統註冊未知~~（2026-12-10：可以，不用登出，見處理紀錄）。
- 單按 Shift 只能靠 `flagsChanged`，在部分情境（NSMenu、開啟／儲存對話框）可能收不到。
- 骨架尚未處理：universal binary、~~輸入法圖示~~（2026-12-10 加上，見處理紀錄）、模式指示、Developer ID 簽章與公證。

## 處理紀錄

- 2026-12-03：建立。等待第一次 CI 執行或取得 Mac。
- 2026-12-03：同日修改 `KeyMapper.swift`（所有修飾鍵送進核心）與 `InputController.swift`（未組字時不碰標記文字），同樣未編譯。行為面的檢查清單在 [ISSUE-0008](0008-macos-keys-shortcuts-mode.md)。
- 2026-12-03：維護者有 Apple Silicon Mac（台灣注音鍵盤）可以實機測試；建置步驟寫在 [CONTRIBUTING.md](../../CONTRIBUTING.md#macos)，檢查清單在 ISSUE-0008。
- 2026-12-03：第一次 CI（run 47118407322）的 `macos / InputMethodKit bundle` job 通過：Rust 核心 → `swift build`（沒有警告）→ `.app` 組裝 → `plutil -lint` → ad-hoc 簽章與 `codesign --verify`。「編譯」已驗證；在 Mac 上註冊為輸入法、實際打字仍未驗證。
- 2026-12-06：`te_engine_new` 建立的引擎改為掛上內建詞庫，macOS 前端不用改程式，但 `libte_ime.a` 增加約 5.8 MB；驗證步驟 2 的預期結果改為「你好」。Mac 上的建置與打字仍**未驗證**。
- 2026-12-10：加上讀音提示框、候選窗、組字游標、模式切換通知（`HintPanel.swift`、`Sources/HintLayout/`），檢查項目在 ISSUE-0008。CI 的 macOS job 加上 `swift test`。`HintLayout` 的 12 個測試在 Linux 的 Swift 6.1 容器通過；AppKit 與 IMK 的程式只做了語法檢查，要等 CI 在 macOS 上編譯，實機**未驗證**。
- 2026-12-10：第一次 CI 因 `HintLayout` 沒 import CoreGraphics 而編譯失敗，修正後 CI（run 48437405408）的 macOS job 通過：`TeIME` 全部 Swift 檔編譯沒有警告、`codesign --verify` 通過、`swift test` 12 個通過。「編譯」已驗證；在 Mac 上註冊與打字仍**未驗證**。
- 2026-12-10：第一次在實體 Mac（Apple Silicon、macOS 27.2、Xcode 的 Swift 6.4.2）照 CONTRIBUTING 建置（`e0e8801`）。驗證方式 1 已驗證：`build.sh` 通過，清掉 `.build` 重建時 Swift 沒有警告，`codesign --verify` 通過，`swift test` 12 個通過。`build.sh --install` 後不用登出，Text Input Sources 就列出 `io.github.twcat0503.inputmethod.TeIME.Zhuyin`（還沒加入輸入方式），所以 ad-hoc 簽章的輸入法能被系統註冊；`spctl --assess` 判定 rejected（ad-hoc、沒有公證），安裝的副本沒有隔離屬性。驗證方式 3 已驗證：手動啟動 `TeIME`，log 出現 `te.ime started`、程序沒有結束。驗證方式 2（加入輸入方式、實際打字）等維護者實測。
- 2026-12-10：維護者在系統設定加入 te.ime：**不用登出**就出現在清單裡（截圖，驗證方式 2 的前半已驗證），但名稱顯示 input mode ID、圖示是預設圖示。加上 `InfoPlist.strings`（`en.lproj`、`zh-Hant.lproj`）後重新安裝，`TISCreateInputSourceList` 的在地化名稱為「te.ime 注音」（已驗證；系統設定與選單列的畫面等維護者確認）；另加 `TISIconLabels`、`TISIconIsTemplate` 與建置時畫的 `MenuIcon.pdf`（ISSUE-0008）。打字（驗證方式 2 的後半）仍等維護者實測。
- 2026-12-10：安裝含原生樣式的提示框與候選窗、組字中一按下 ⌘ 就送出組字的版本：`build.sh` 沒有警告，`swift test` 28 個通過，安裝的 `TeIME` 連結到新的 C ABI 函式。實機打字仍**未驗證**。
- 2026-12-10：維護者在 Mac 上用安裝的版本實際打字：組字、候選窗、⌘A、名稱與「te」徽章都正常（回報「都可使用並正常」）。驗證方式 2 的固定步驟（`su3cl3`、單按 Shift 後打英文）沒有另外回報，ISSUE-0008 的其他項目還沒跑。
- 2026-12-10：維護者在 Mac 的開發版上打英文後接注音時發現，刪回英文字再重打注音仍是英文；原因在核心的 Backspace 規則，不是前端，所以前端的程式沒有改（細節與檢查項目在 [ISSUE-0008](0008-macos-keys-shortcuts-mode.md)、[ADR-0021](../adr/0021-zhuyin-after-english.md)）。核心改了之後的 macOS 實機打字**未驗證**，要重新建置才會有新行為。
- 2026-12-10：重新建置含 ADR-0021 核心的版本並安裝。維護者實機發現 ⇧+字母打不出大寫，原因在 `KeyMapper.swift` 取字元的欄位：輸入法收到的事件裡，`charactersIgnoringModifiers` 連 Shift 也忽略。改用 `characters` 後重新安裝，維護者確認英文後接注音、⇧+字母的大寫、⇧+符號的中文標點都正常（細節在 ISSUE-0008）。驗證方式 2 的固定步驟（`su3cl3`、單按 Shift 後打英文）仍沒有另外回報。
- 2026-12-10：加上使用者設定（[ADR-0023](../adr/0023-user-settings.md)）：`CoreEngine.applySettings(app:)` 在建立時與 `activateServer` 重讀 `~/Library/Application Support/te.ime/settings.ini`，以 client 的 bundle ID 當「每個 app 各自」的身分；Caps Lock 的小寫改由設定的 macOS 預設值決定（原本在 `init` 直接設定）；提示框與候選窗的字級乘上 `font_scale`，字級變了就在下次使用時重建面板。容器裡 `swiftc -parse` 通過，AppKit 的編譯與實機都**未驗證**：要在 Mac 或 CI 上 `build.sh`，再確認沒有設定檔時 Caps Lock 仍是小寫、改設定檔後切回 app 生效。
- 2026-12-11：核心與 C ABI 加上使用者詞庫（[ADR-0025](../adr/0025-user-dictionary-and-learning.md)）：`te_engine_new` 自動掛上行程共用的使用者詞庫（`~/Library/Application Support/te.ime`），`te_settings_refresh`（`CoreEngine` 在建立與 `activateServer` 時已經呼叫）一併重讀，所以 macOS 前端的程式沒有改。實機**未驗證**：重新建置安裝後，在 TextEdit 打 `su3`、↓ 選「妳」、Enter，再打 `su3` 應是「妳」、`su3cl3` 仍是「你好」；結束 TeIME（或登出）後重打仍是「妳」；資料夾裡有 `learned/journal-<數字>.txt`；`user-phrases.txt` 寫入 `伊班<Tab>ㄧ ㄅㄢ`、切換 app 後 `u 10 ` 加 Space 是「伊班」；設定檔寫 `learning = off` 後選字不再被記住。
- 2026-12-11：加上設定視窗（[ADR-0029](../adr/0029-macos-settings-window.md)）：輸入法選單的「te.ime 設定…」開啟 SwiftUI 視窗，經新的 C ABI `te_settings_editor_*` 讀寫 `settings.ini`（保留使用者自己的行與註解）、清除記住的詞（`te_user_words_forget`）、列出與停用外掛；`Info.plist` 的 `LSBackgroundOnly` 改成 `LSUIElement`，視窗才能取得焦點；選項表放在新的 `SettingsModel` 模組（4 個 XCTest）。C ABI 的測試在 Windows 與容器通過；Swift 的部分在這台 Windows 沒辦法編譯，**未驗證**。在 Mac 上要確認：`build.sh` 沒有警告、`swift test --package-path frontends/macos -Xlinker -L"$PWD/target/release"` 含 `SettingsModelTests` 通過；重新安裝後選單列的輸入法選單有「te.ime 設定…」、按下後視窗出現在最前面且可以操作（macOS 14 起的協同啟用可能讓它留在後面）；改一個選項後 `settings.ini` 馬上改寫、原本手寫的註解還在、切回 app 生效；「清除記住的詞」確認後選過的詞不再優先；外掛清單的勾選框寫入 `disabled_plugins`；「用『文字編輯』打開設定檔」與「打開外掛資料夾」各自打開 TextEdit 與 Finder；改成 `LSUIElement` 後 Dock 不出現圖示、打字與提示框照舊。
- 2026-12-11（12-12 補記）：在 Mac 上照前兩筆的步驟建置與實測 `646e0d5`。`build.sh` 沒有警告、`swift test` 32 個通過（含 `SettingsModelTests` 4 個）、`cargo test --workspace` 通過；重新安裝後 `LSUIElement` 生效。維護者在「文字編輯」實測，**已驗證**：`su3cl3` 是「你好」、單按 Shift 後打英文、Caps Lock 打小寫、↓ 選「妳」後再打 `su3` 是「妳」而 `su3cl3` 仍是「你好」、自訂詞「伊班」生效、資料夾裡有 `learned/journal-<數字>.txt`；輸入法選單的「te.ime 設定…」打開的視窗在最前面、可以操作，Dock 沒有圖示。
- 2026-12-12：設定視窗的第二輪。**已驗證**（維護者回報、對照檔案）：在「文字編輯」手寫的註解和視窗寫的值並存、字級改成 125% 後提示框與候選窗變大。**未驗證**（檔案沒有痕跡）：「記住選過的詞」的勾選框、「清除記住的詞…」、外掛的勾選框與「打開外掛資料夾」；結束 TeIME 後重打 `su3` 仍是「妳」。維護者回報選單裡「te.ime 設定…」上方的標題顯示「CFBundleName」：選單以鍵名查 `InfoPlist.strings`，兩個 `.lproj` 都沒有這一項。加上 `CFBundleName`、`CFBundleDisplayName` 後同樣的查詢回傳「te.ime」（已驗證），重新啟動 `TextInputMenuAgent` 後的選單畫面等維護者確認。圖示的「te」外框完全置中、重心偏下，量測與預覽記在 [devlog](../devlog/2026-12-12.md)，版本等維護者選。
- 2026-12-12（之後）：維護者截圖確認選單標題是「te.ime」。「圖示對稱」是指外框要和原生輸入法的徽章一樣大、字不動：系統的「A」徽章是 22×16 pt、圓角約 5.1 pt，te.ime 原本是 16×16 pt 的方形。`make-icon.swift` 改成同樣的外框，字的大小與中心不變；重新安裝後截選單列，和「A」同大小、同位置（已驗證）。輸入法選單（下拉）與系統設定的清單等維護者看。
- 2026-12-12（晚上）：**已驗證**（維護者回報）：輸入法選單（下拉）與系統設定清單裡的新徽章；重新安裝後重開的 TeIME 打 `su3` 仍是「妳」；設定視窗的第 10–12 步，即「記住選過的詞」的勾選框、「清除記住的詞…」、外掛的勾選框與「打開外掛資料夾」。第 10–12 步做完後維護者自己刪掉了痕跡，所以沒有檔案可以對照。測試用的自訂詞「伊班」與範例資料包已從 te.ime 資料夾刪除。
- 2026-12-14：加上智慧模式標點的全形／半形、個別符號與切換快捷鍵（[ADR-0034](../adr/0034-punctuation-width.md)）：`CoreEngine.fullWidthPunctuation`（`te_engine_punctuation`／`te_engine_set_punctuation`）、按快捷鍵後在游標旁閃出「全形標點」／「半形標點」、輸入法選單加上可勾選的「全形標點」；設定視窗的「標點」區加上 14 個符號的勾選框（7 個一列）與快捷鍵選單（Control 的寫法），`SettingsModelTests` 加一個測試。C ABI 的測試在 Windows 與容器通過；Swift 的部分在這台 Windows 沒辦法編譯，**未驗證**。在 Mac 上要確認：`build.sh` 沒有警告、`swift test` 通過；設定視窗取消勾選（ ）後 Shift+`9` 打 `(`；快捷鍵選 Control＋. 後在「文字編輯」按 Control+`.` 閃出「半形標點」、Shift+`,` 打 `,`，再按一次回到全形；輸入法選單的「全形標點」勾選跟著變、點它也能切換；Control＋Shift＋. 也試一次（macOS 回報 `.`）。
- 2026-12-14：上午把這台 Mac 安裝的版本從 12-12 的 `fafd56b` 更新到 `05365fb`：`build.sh` 沒有警告、`cargo test --workspace` 236 個與 `swift test` 32 個通過，在「文字編輯」實際打字正常（細節在 [devlog](../devlog/2026-12-14.md)）。同日加上就地加詞標記段的顯示（[ADR-0033](../adr/0033-context-override-and-decay-learning.md) 決策 3）：`CoreEngine.Composition.phrase` 與粗底線。`build.sh` 沒有警告、`swift test` 32 個通過，`build.sh --install` 裝到這台 Mac（**已驗證**）；標記段的實機顯示**未驗證**，檢查項目在 [ISSUE-0008](0008-macos-keys-shortcuts-mode.md)。
- 2026-12-14（之後）：在 Windows 重新檢查 `17b698d` 的 macOS 部分：逐行對照 `te_ime.h` 的型別（`size_t` 是 `Int`、`#define` 是 `Int32`、`TePunctuationMark()` 和 `TePluginInfo()` 一樣以零初始化），設定視窗經 `te_settings_editor_*` 寫入，讀出的快捷鍵是正規化的文字（未設定是空字串），和選單的值一致；正在使用的 app 在切回時由 `activateServer` → `te_settings_refresh` 讀入，`te_engine_apply_settings` 不會把引擎自己的寬度寫回共用的寬度。`17b698d` 上午已在 Mac 上建置、`swift test` 33 個通過（沒有安裝，見 devlog）；實機**未驗證**。在 Mac 上的實測步驟，重點是設定視窗能不能真的切換：
  1. 切到 `feat/punctuation-width`，`build.sh` 沒有警告，`swift test --package-path frontends/macos -Xlinker -L"$PWD/target/release"` 通過（`SettingsModelTests` 5 個，含 `testToggleKeysStartWithNoneAndKeepATypedKey`），再 `build.sh --install`。
  2. 設定視窗的「標點」區：全形標點開關、說明文字、14 個符號的勾選框（7 個一列、預設全勾、滑鼠停在上面顯示按鍵）、快捷鍵選單（預設「不使用（預設）」）、Control 標點開關；截圖確認版面。
  3. 關掉全形標點：`settings.ini` 馬上寫入 `chinese_punctuation = off`；切回「文字編輯」，智慧模式 Shift+`,` `.` `'` 打 `,` `.` `;`、Shift+`9` 打 `(`，輸入法選單的「全形標點」沒有勾。再打開、切回，Shift+`,` 是 `，`、選單有勾。
  4. 取消勾選「（」：寫入 `half_width_punctuation = （`；切回後 Shift+`9` 打 `(`、Shift+`0` 仍是 `）`。勾回後變成 `half_width_punctuation = `（空白）。
  5. 快捷鍵選「Control＋.」：寫入 `punctuation_toggle_key = ctrl+.`；切回後按 Control+`.` 閃出「半形標點」、Shift+`,` 打 `,`，再按一次閃出「全形標點」；選單的勾選跟著變，點選單也能切換。「Control＋Shift＋.」與「Shift＋Space」各試一次。
  6. 選回「不使用（預設）」：變成 `punctuation_toggle_key = `（空白），切回後 Control+`.` 不再切換。
  7. 在檔案手寫 `punctuation_toggle_key = option+control+p`，重開設定視窗：選單最後一項「Control＋Option＋P」被選取；切回 app 後 Control+Option+`p` 能切換；之後設定視窗再寫入時，這一行存成 `ctrl+alt+p`。
  8. 預期行為，不是錯誤：用快捷鍵切成半形後打開設定視窗，全形標點開關仍顯示「開」，因為它是設定值、不是目前的寬度（[ADR-0034](../adr/0034-punctuation-width.md) 決策 5）；要回到全形就用快捷鍵或選單，或把開關關掉再打開（各切回 app 一次）。
  - Mac 回報（`00ca28b`）：`build.sh` 沒有警告、Swift 全量重編沒有警告、`swift test` 33 個（`SettingsModelTests` 5 個）與 `cargo test --workspace` 通過，`build.sh --install` 後執行檔含 `te_engine_punctuation`（**已驗證**）；步驟 2–8 等維護者操作。
- 2026-12-14（合併）：把 `main`（標記段的顯示）合併進 `feat/punctuation-width`。`CoreEngine.swift`、`InputController.swift` 自動合併：標記段只動 `composition` 與 `render`，全形標點只動選單、`handle` 與通知，互不重疊。Mac 在 `3e880fb` 的獨立 worktree（全新的 `.build`）建置：`build.sh` 沒有警告、`swift test` 33 個與 `cargo test --workspace` 通過（**已驗證**）；沒有安裝，安裝的仍是 `00ca28b`。標記段要等安裝後照 ISSUE-0008 確認。
- 2026-12-14（安裝與實測）：維護者要求先安裝合併後的版本，步驟 2–8 改在新版本上做。Mac 的 clone 更新到 `30e4f40`（程式和 `3e880fb` 相同），`build.sh --install` 沒有警告，安裝的副本與建置相同、`codesign --verify` 通過、執行檔有 `te_engine_punctuation`、`te_engine_set_punctuation`、`te_engine_selection`，新的 TeIME 啟動後讀入設定（**已驗證**）；`00ca28b` 的 `.app` 沒有另外備份（可以從 git 重建）。實測結果（維護者操作、對照 `settings.ini` 的變更）：
  - 步驟 2 **已驗證**（截圖）：開關、說明文字、14 個勾選框 7 個一列且預設全勾、快捷鍵選單「不使用（預設）」、Control 標點開關都在；滑鼠停在勾選框上的提示**未驗證**。
  - 步驟 3 **未驗證**：`chinese_punctuation` 一直沒有變過。
  - 步驟 4 **已驗證**：取消勾選「（」寫入 `half_width_punctuation = （`、勾回後變成空白，打字正常。
  - 步驟 5：寫入 `ctrl+.`，Control+`.` 能切換（截圖：半形 `,.(` → 全形 `，。（）`，**已驗證**）；通知「全形標點」在徽章裡左右被切掉（**失敗**）。原因是通知徽章固定為 `HintLayout.badgeSize`（30×23 pt），只放得下「中」「英」這樣一個字；維護者決定改成單字「全」「半」，Windows 一起改（ADR-0034 決策 7）。改過的 Mac 建置 `build.sh --install` 沒有警告、`swift test` 33 個通過，畫面等維護者再看。選單的勾選與點選單切換，維護者回報「測試皆可」但沒有逐項說明；Control＋Shift＋.、Shift＋Space **未驗證**。
  - 步驟 6 **已驗證**：選回「不使用（預設）」後寫入 `punctuation_toggle_key = `（原本那一行是註解），Control+`.` 不再切換。
  - 步驟 7 已在檔案手寫 `punctuation_toggle_key = option+control+p`，步驟 8 與標記段（ISSUE-0008）等維護者確認。
  - 維護者之後把「： （ ） ～」設成半形，是個人偏好，不是測試步驟。
- 2026-12-14（實測之後）：Mac 的 clone 撤掉本機的通知改動、pull 到 `ee7ebfc`（安裝的 TeIME 是 `30e4f40` 加上同一行改動建置的，macOS 程式和 `ee7ebfc` 相同，沒有重裝）。維護者回報「以上測試都過」，對照 `settings.ini` 的變更紀錄：
  - 「全」「半」通知**已驗證**（維護者回報）：Control+Option+`p` 顯示「半」、沒有被切掉，再按一次顯示「全」。
  - 步驟 5 的 Control＋Shift＋. 與 Shift＋Space **已驗證**（檔案紀錄與維護者回報）：11:37:45 寫入 `ctrl+shift+.`、11:37:58 寫入 `shift+space`、11:38:03 選回不使用後變成空白。選單的勾選與點選單切換只包含在「測試皆可」裡，沒有逐項回報。
  - 步驟 7 **已驗證**（維護者回報）：重開設定視窗後選單最後一項「Control＋Option＋P」被選取，Control+Option+`p` 能切換。「之後再寫入時存成 `ctrl+alt+p`」**未驗證**：下一次寫入就是改選 Control＋Shift＋.，整行被換掉。
  - 標記段**已驗證**（維護者回報，包含在「以上測試都過」裡；ISSUE-0008）。
  - 步驟 3 **未驗證**：從 11:11 開始記錄，`chinese_punctuation` 那一行一直是 `# chinese_punctuation = on`，截圖裡的半形 `,.(` 是用 Control+`.` 切出來的。
  - 步驟 8：維護者不接受，要求「快捷鍵切換 設定也變」，選了把快捷鍵與選單的切換寫進設定檔（[ADR-0034](../adr/0034-punctuation-width.md) 決策 5 改寫）。步驟 3 留到新版本一起測。
- 2026-12-14（快捷鍵寫入設定）：快捷鍵與選單切換全形／半形時由 C ABI 寫入 `chinese_punctuation`（`te_engine_process_key`、`te_engine_set_punctuation`），macOS 前端不用自己寫檔；設定視窗存檔只寫入改過的設定（`te_settings_editor_save`）；`SettingsWindowController` 成為視窗的 delegate，視窗取得焦點時重讀，快捷鍵或選單切換時若視窗開著也重讀。C ABI 的測試在 Windows 通過；Swift 的部分在這台 Windows 沒辦法編譯，**未驗證**。在 Mac 上的實測步驟（取代上面的步驟 3、8）：
  1. `build.sh` 沒有警告、`swift test --package-path frontends/macos -Xlinker -L"$PWD/target/release"` 通過，再 `build.sh --install`。
  2. 快捷鍵選「Control＋.」。設定視窗開著放在旁邊，在「文字編輯」按 Control+`.`：閃出「半」，`settings.ini` 寫入 `chinese_punctuation = off`，設定視窗的全形標點開關**不用點它**就變成關。再按一次：閃出「全」、寫入 `on`、開關變成開。手寫的註解與其他行都還在。
  3. 輸入法選單點「全形標點」：同樣寫入檔案、開關跟著變。
  4. 關掉設定視窗的全形標點開關：寫入 `chinese_punctuation = off`；切回「文字編輯」，Shift+`,` `.` `'` 打 `,` `.` `;`，輸入法選單的「全形標點」沒有勾。再打開、切回，Shift+`,` 是 `，`、選單有勾（原本的步驟 3）。
  5. 用快捷鍵切成半形後，在設定視窗改另一個選項（例如取消勾選「～」）：`chinese_punctuation = off` 沒有被改回 `on`。
  6. 在「文字編輯」手寫改 `chinese_punctuation`，存檔後點設定視窗：開關顯示檔案裡的值。
  7. 結束 TeIME 或登出再登入：寬度和設定檔一致（之前會回到設定的值，現在設定就是切換後的值）。
  - Mac 回報（`af6be71`）：clone 從 `ee7ebfc` 快轉；`build.sh` 沒有警告、另外全量重編 Swift 也沒有警告，`swift test` 33 個與 `cargo test --workspace` 通過；先把安裝的 `TeIME.app`（`ee7ebfc`）備份，再 `build.sh --install`，安裝的副本和建置以 `diff -r` 比對相同、`codesign --verify` 通過、舊的 TeIME 已結束（**已驗證**）。步驟 2–7 與選單的逐項切換等維護者實測。
  - 補充上一筆的步驟 3（`ee7ebfc` 版）：之後的檔案紀錄顯示，維護者 11:43:03 關掉設定視窗的全形標點開關時寫入 `chinese_punctuation = off`、11:43:04 打開時寫入 `on`，所以舊版的開關有寫檔（**已驗證**）；當時沒有打字確認（**未驗證**）。
- 2026-12-14（快捷鍵寫入設定的實測）：維護者在安裝的 `af6be71` 上照上面的 7 個步驟實測，全部通過；Mac 上的 session 同時盯著 `settings.ini` 的變更紀錄與 TeIME 的 log：
  - 步驟 2：14:15:41 寫入 `punctuation_toggle_key = ctrl+.`，之後每按一次 Control+`.`，`chinese_punctuation` 就在 `off`／`on` 之間寫一次（14:15:42–48 共 11 次），測試前後的檔案只差快捷鍵那一行，第 1 行的手寫註解還在（**已驗證**，檔案）；閃出「半」「全」、設定視窗的開關不用點就跟著變（**已驗證**，維護者回報）。
  - 步驟 3：點輸入法選單的「全形標點」會寫檔、開關跟著變（**已驗證**，維護者回報；14:16:02–42 檔案有 `on`／`off` 交替寫入，只看內容分不出是選單、快捷鍵還是開關寫的）。
  - 步驟 4（原本的步驟 3）：關掉開關寫入 `off`，Shift+`,` `.` `'` 打 `, . ;`、選單沒勾；打開後 Shift+`,` 是「，」、選單有勾（**已驗證**，維護者回報；檔案有對應的寫入，log 在 14:16:10、14:16:17 切換 app 時讀了設定）。
  - 步驟 5：14:16:42 寫入 `off`，14:16:51 在設定視窗勾回「～」後 `chinese_punctuation` 仍是 `off`（**已驗證**，檔案）。
  - 步驟 6：手寫改 `chinese_punctuation` 後點設定視窗，開關顯示檔案的值（**已驗證**，維護者回報；檔案 14:17:23 寫入 `off`、14:17:52 寫入 `on`，時間和手寫吻合）。
  - 步驟 7：先在檔案寫入 `chinese_punctuation = off`，結束 TeIME 後新的 TeIME 在 14:18:44 讀入設定，Shift+`,` 是半形、選單沒勾、開關是關；按 Control+`.` 閃出「全」、14:19:05 寫回 `on`（**已驗證**，檔案、log 與維護者回報）。登出再登入**未驗證**。
  - 選單的勾選與點選單切換包含在步驟 3、4、7 裡（**已驗證**，維護者回報）。
  - 測試後的 `settings.ini` 維持維護者設定的樣子：`chinese_punctuation = on`、`half_width_punctuation = ： （ ） ～`、`punctuation_toggle_key = ctrl+.`。
- 2026-12-14（自訂按鍵，[ADR-0035](../adr/0035-keymap-actions-and-presets.md)）：`KeyMapper` 送出左右 Control／Option／Command、Caps Lock、F1–F20（編號放在 `codepoint`），PC 鍵盤的 Insert（macOS 的 Help 鍵）當成 Insert；Fn 照舊是其他修飾鍵。這台 Windows 沒辦法編譯 Swift，**未驗證**。在 Mac 上：
  1. `build.sh` 沒有警告、`swift test` 通過，`build.sh --install`。
  2. 在 `settings.ini` 寫入 `key.comp.commit = enter, insert`、`key.cand.next = j, down, right`、`key.global.toggle_mode = tap:ctrl_l`、`key.global.toggle_punctuation = f6`，切到別的 app 再切回來。
  3. 「文字編輯」打 `su3cl3`，按 Insert（沒有 PC 鍵盤時略過）送出「你好」；`su3` ↓ 後按 `j` 高亮移到第二個、不打出 j。
  4. 單按左 Control 切換智慧／英文並顯示「中」／「英」；右 Control、單按 Shift、Control+C、按住左 Control 超過 250 ms 都不切換。
  5. 智慧模式按 F6（依「鍵盤」設定可能要按 fn＋F6）顯示「全」／「半」並切換寬度，選單的「全形標點」跟著變；英文模式的 F6 交給 app。
  6. 刪掉這幾行、切回 app 後回到原本的按鍵。
- 2026-12-14（候選窗與切換的選項，ADR-0035 決策 9）：`CandidatePage` 多了 `labels`（`te_engine_candidate_label`），候選列前改畫選字鍵；`switch_notice` 關掉時不顯示「中」「英」「全」「半」；放開按鍵而切換了模式時也 `render`。這台 Windows 沒辦法編譯 Swift，**未驗證**。在 Mac 上（接在上一項「自訂按鍵」之後）：
  1. `build.sh` 沒有警告、`swift test` 通過（`HintLayoutTests` 的 `testRowsStartWithTheirSelectKey`），`build.sh --install`。
  2. 在 `settings.ini` 寫入 `candidate_select_keys = asdf`、`cursor_after_choose = after_word`、`mode_switch_composition = commit`、`switch_notice = off`，切到別的 app 再切回來。
  3. 「文字編輯」打 `u4` ↓：候選窗每頁 4 列、列前是 a s d f，按 `s` 選第二個。
  4. `su3cl3` 按 Home、↓、Enter：游標在「你好」後面。
  5. `su3cl3` 後單按 Shift：「你好」送出、切到英文，游標旁沒有「英」，選單列的輸入法圖示照常變。
  6. 刪掉這幾行、切回 app 後回到原本的行為。
- 2026-12-15（`347a91b` 的編譯）：Mac 上的另一個 session 以乾淨的 worktree（macOS 27.2.1、Apple Silicon、Swift 6.4.2、rustc 1.100.1）跑 `cargo test --workspace`（312 個）、`sh frontends/macos/build.sh`（沒有警告，`plutil` 與 `codesign` 驗證通過，沒有安裝）、`swift test`（`SettingsModelTests` 5 個、`HintLayoutTests` 28 個，沒有警告），全部通過：上面「自訂按鍵」與「候選窗與切換的選項」的第 1 步編譯部分**已驗證**；安裝與實機打字**未驗證**。
- 2026-12-15（設定視窗的分頁，[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md) 第二期）：`SettingsView` 改成 `TabView` 的五個分頁，每頁是分組表單；加上候選窗與切換的 5 個選項、按鍵的風格；按鍵頁列出每個動作的鍵（`te_settings_editor_key_label`，macOS 的「⌃⇧.」寫法）與 `te_settings_editor_check_all` 的檢查結果，「只重設按鍵…」；一般頁的「全部重設…」；設定問題的提示列與「查看…」；標點快捷鍵的名稱改用核心的，拿掉 `SettingsModel` 的 `shortcutLabel`（`punctuationToggleKeys` 改成接收產生名稱的函式），檢查結果與設定問題的文字放在 `SettingsModel` 的 `SettingsText`，`SettingsModelTests` 由 5 個變成 9 個；視窗預設 620×700。這台 Windows 沒辦法編譯 Swift，**未驗證**。在 Mac 上：
  1. `build.sh` 沒有警告、`swift test` 通過，`build.sh --install`。
  2. 打開設定視窗：上方是「一般」「按鍵與快捷鍵」「標點」「詞庫與英文」「外掛」五個分頁，每頁的項目和 Windows 相同；下方是「改了之後…」與「用『文字編輯』打開設定檔」。截圖確認版面，特別是按鍵頁右側的鍵有沒有被截斷。
  3. 一般頁：「用按鍵切換時的組字」選「先送出」、關掉「切換時在游標旁顯示…」，`settings.ini` 寫入 `mode_switch_composition = commit`、`switch_notice = off`。
  4. 按鍵頁：四個選單（風格、選字鍵、↓ 列出的詞、選字後的游標）；三組動作的鍵是「↩」「⎋」這種寫法。在設定檔寫 `key.comp.cancel = enter`，切回視窗後「清除標記，沒有標記時清除組字」那一列下面出現「衝突　↩：…」且不是灰色（同樣用 Enter 的「送出組字」那一列也可能出現），提示列不出現。
  5. 標點頁的快捷鍵選單是核心的寫法（例如「⌃⇧.」）；在設定檔手寫 `punctuation_toggle_key = option+control+p` 後切回視窗，選單最後一項是同樣寫法的「⌃⌥P」。
  6. 在設定檔加一行 `foo = 1`，切回視窗：上方出現「設定檔有 1 處沒有使用，那些設定照預設值。」，「查看…」列出「第 N 行 foo：…」，「打開設定檔」打開「文字編輯」。
  7. 「只重設按鍵…」確認後 `key.comp.cancel` 那一行變成註解、選字鍵回到 `123456789`，其他行與註解不變；「全部重設…」確認後同一個資料夾有 `settings.ini.bak`、設定都是預設值、提示列消失（先自己備份 `settings.ini`：全部重設只留一份 `.bak`）。
  8. 切到其他 app 再切回設定視窗，停在原本的分頁；VoiceOver 讀按鍵列時動作、檢查結果與鍵一起讀。
- 2026-12-15（`e7046ee` 的編譯）：Mac 上的另一個 session 以 detached worktree（環境同上）跑 `cargo test --workspace`（312 個）、`build.sh`（增量與清掉 `.build` 的完整重建都沒有警告與錯誤，`codesign` 驗證通過）、`swift test`（`SettingsModelTests` 9 個、`HintLayoutTests` 28 個，沒有警告），全部通過：上一項的步驟 1 的編譯部分**已驗證**；步驟 2–8 與前兩項的實機步驟**未驗證**（維護者已同意安裝後一起做）。
- 2026-12-15（`e7046ee` 的「設定視窗的分頁」實測，Mac 上的另一個 session 與維護者；檔案證據是每 0.3 秒一次的 `settings.ini` 快照）：
  1. **已驗證**（指令）：`build.sh --install` 08:54 完成，安裝的執行檔和 `e7046ee` 建出的逐位元組相同，log 有「te.ime started」。
  2. **已驗證**（維護者回報、截圖）：上方五個分頁、下方的說明與「用『文字編輯』打開設定檔」；按鍵頁分三張截圖看完，右側的鍵沒有被截斷。其他分頁維護者回報沒問題，沒有逐項和 Windows 對照。
  3. **已驗證**（檔案）：寫入 `mode_switch_composition = commit`、`switch_notice = off`；第一次存檔時 6 個新設定的註解預設值加在檔尾，手寫的註解與其他行不變。
  4. **已驗證**（檔案、截圖）：四個選單都在，鍵是 ↩ ⎋ ⇧← 這種寫法；手寫 `key.comp.cancel = enter` 後，「清除標記，沒有標記時清除組字」下面出現「衝突　↩：「把標記的片段加入自訂詞」也用這個鍵」與「衝突　↩：「送出組字」也用這個鍵」，那兩列也各有對應的一條；字不是灰色，沒有提示列。
  5. 部分驗證：手寫 `option+control+p` 後，標點頁的選單選取「⌃⌥P」、按鍵頁全域那一列也是「⌃⌥P」（**已驗證**，截圖）；選單展開時其他項的寫法、⌃⌥P 是否在最後**未驗證**（沒有展開的截圖）。
  6. **已驗證**（檔案、截圖）：第 60 行加 `foo = 1` 後提示列是「設定檔有 1 處沒有使用，那些設定照預設值。」，「查看…」列出「第 60 行 foo：不認得的設定名稱，沒有使用」，「打開設定檔」以「文字編輯」開啟。
  7. **已驗證**（檔案、截圖）：選字鍵改成 `asdfghjkl` 後按「只重設按鍵」：`candidate_select_keys = 123456789`、`key.comp.cancel = enter` 變成 `# key.comp.cancel = escape`，其他行（含手寫註解、`option+control+p`、`foo`）不變；畫面的衝突消失、選字鍵顯示「1 2 3 4 5 6 7 8 9（預設）」、提示列還在。按「全部重設」：`settings.ini.bak` 和前一刻的檔案 md5 相同，`settings.ini` 是全部註解的預設檔，一般頁是預設值，提示列消失。
  8. **未驗證**：切回時是否停在原分頁、VoiceOver 的讀法，維護者沒有回報。
  - 觀察：只重設按鍵後選字鍵寫成明確的一行，按鍵卻變成註解。這是目前的設計：選字鍵是一般設定，預設值固定是 `123456789`，不跟著風格，所以和其他設定一樣還原後寫出預設值；`key.*` 跟著風格，才改成註解。之後如果有風格自帶選字鍵，要把選字鍵也改成「沒設定就跟著風格」。
  - 觀察：設定檔有 `foo` 時，log 在 3 分鐘內記了 19 次「settings line 60 skipped: UnknownKey」。核心以 warn 記錄，Swift 的 `Logger.warning` 在 unified log 是 error 等級。設定視窗每次取得焦點（含關掉確認框、alert 之後）都開新的設定編輯器重讀一次，每次都記；輸入的部分只在檔案改變時記。沒有其他錯誤。
  - 測完後維護者的 `settings.ini` 已用備份還原（SHA-256 相同），測試的 `settings.ini.bak` 移走；目前安裝的是 `e7046ee`。
- 2026-12-15（`e7046ee` 的「自訂按鍵」與「候選窗與切換的選項」實測，Mac 上的 session 與維護者）：安裝的仍是上一筆的 `e7046ee`（到 `5b2db4d` 沒有改 macOS 與核心的程式，沒有重裝）。打字由 session 在「文字編輯」送出模擬按鍵（CGEvent，和實體鍵盤一樣經過輸入法）；候選窗與通知是 TeIME 的視窗，自動化工具的截圖看不到，改用 `screencapture`，會消失的通知以每 0.12 秒的連拍確認。檔案證據是每 0.3 秒的 `settings.ini` 快照；每次改設定檔後切到「計算機」再切回，log 都有 `settings loaded`，沒有被略過的行。測試前備份 `settings.ini`，測完還原（SHA-256 相同）；選字的步驟暫時加上 `learning = off`，記住的詞的 journal 測試前後大小與修改時間相同。
  - 自訂按鍵：
    2. **已驗證**（檔案、log）：寫入四行，切回後重讀。
    3. Insert **未驗證**：沒有 PC 鍵盤，自動化工具也送不出 Help 鍵；改按 Enter 照常送出「你好」。`su3` ↓ 後按 `j`：高亮移到第二個「妳」，沒有打出 j（**已驗證**，截圖）。
    4. **已驗證**（截圖）：單按左 Control 切到英文並閃出「英」，再按一次切回。右 Control、左 Shift、右 Shift、Control+C、按住左 Control 0.6 秒都不切換（每次之後打 `u`，看是組字還是英文）；對照組按住 0.1 秒會切換。另外暫時改成 `tap:ctrl_r`：左 Control 不切換、右 Control 切換，確認模擬的右 Control 是右邊的鍵，左右分得開。
    5. **已驗證**（檔案、截圖）：智慧模式按 F6 閃出「半」、Shift+`,` 打 `,`，再按一次閃出「全」、Shift+`,` 打「，」；`chinese_punctuation` 在 10:57:38 寫入 `off`、10:57:40 寫入 `on`。英文模式的 F6 交給 app：沒有寫檔也沒有切換，Shift+`,` 打 `<`，切回智慧模式後仍是全形。輸入法選單的「全形標點」勾選**未驗證**：選單列被其他 app 的視窗擋住，自動化工具點不到。
    6. **已驗證**（截圖）：刪掉四行、切回後，候選窗裡的 `j` 變回注音 ㄨ（候選窗關掉）、左 Control 不切換、右 Shift 切換（維護者的 `shift_toggle = right`）、F6 沒有作用。原本的 Control+`.` **未驗證**：自動化工具把 `.`、`/` 送成數字鍵盤的鍵（單按時在智慧模式直接打出，不是 ㄡ、ㄥ），Control+`.` 不是輸入法收到的那個鍵；Control+`,`、Control+`;` 照常打出「，」「；」。
  - 候選窗與切換的選項（加上 `learning = off`）：
    2. **已驗證**（log）：寫入後切回，重讀。
    3. **已驗證**（截圖）：`u4` ↓ 每頁 4 列，列前是 a s d f（一、億、意、亦），按 `s` 選了「億」。
    4. **已驗證**（截圖）：`su3cl3` Home ↓ 的候選以「你好」開頭，Enter 後再打 `u4` 是「你好一」，游標在詞後。
    5. **已驗證**（截圖）：`su3cl3` 後單按右 Shift，「你好」直接送出、切到英文（接著打 `abc` 是英文），連拍裡沒有「英」。「選單列的輸入法圖示照常變」在 macOS **不適用**：macOS 前端只有一個輸入模式與固定的「te」圖示，不顯示中／英（分析裡的「模式指示」），前後截圖相同；這一句是照其他平台的工作列與狀態區寫的。
    6. **已驗證**（截圖）：刪掉四行、切回後，候選窗回到每頁 9 個、標 1–9；同樣的步驟打出「一你好」（游標留在原處）；單按右 Shift 時「你好」留在組字區並閃出「英」。
  - 設定視窗的分頁（補上一筆）：
    5. **已驗證**（維護者截圖）：手寫 `option+control+p` 後，展開的快捷鍵選單依序是「不使用（預設）」「⌃.」「⌃⇧.」「⌃⇧,」「⇧Space」「⌃⌥P」，⌃⌥P 在最後一項並打勾。
    8. 切到別的 app 再切回設定視窗，仍停在「標點」分頁（**已驗證**，維護者回報）；VoiceOver **未驗證**（沒有回報）。
  - 12-14 步驟 2 的勾選框提示**未驗證**（沒有回報）。維護者在 11:11 勾了「：」又取消，`half_width_punctuation` 先少了「：」再補回。
  - 觀察：`settings.ini` 沒有 6 個新設定（`preset` 等）的註解時，第一次由按鍵（F6）寫入 `chinese_punctuation`，也會把它們的註解加在檔尾，和設定視窗第一次存檔一樣。
  - 這次的自動化工具沒有 Insert／Help 的鍵名，`.`、`/` 會送成數字鍵盤的鍵；之後在 Mac 用它實測時，這類按鍵要維護者自己按。
- 2026-12-15（英文候選，ADR-0038 第一部分）：核心的英文段按 ↓ 列出英文單字、不再切斷英文；C ABI 的 `te_engine_new` 掛上內建的候選詞表，英文候選用原本的候選窗與 `te_engine_candidate*`，macOS 的 Swift 程式沒有改。這一版還沒在 Mac 上建置與安裝，**未驗證**。在 Mac 上（`build.sh --install` 會取代已安裝的 TeIME.app，要維護者同意），在「文字編輯」以智慧模式：
  1. `sh frontends/macos/build.sh` 與 `swift test` 通過。
  2. 打 `iphone` 按 ↓：候選窗只列「iPhone」；按 Enter 後組字是「iPhone」，再按 Space 送出 `iPhone` 與空白。
  3. 打 `app` 按 ↓：候選窗列出「app apple apply…」，`app` 反白；按 `2` 後組字是「apple」。
  4. 按住 Shift 打 `a`，放開再打 `pp`，按 ↓：列出「App Apple Apply…」。
  5. `dont` 按 ↓ 只列出「don't」；`cia` 按 ↓ 第一個是「CIA」（反白，後面接著 `ciabatta` 等比較長的字）。
  6. 打 `jpg` 按 ↓：沒有候選窗、組字仍是 `jpg`；再打 `g4`，組字是 `jpgg4`（之前會變成「jpg是」）。
  7. 打 `su3app`，按 ↓ 選「apple」，再打 `cl3`：組字是「你apple好」。
  8. 打 `su3app cl3`（`app` 後面有空白），按 ← 兩次再按 ↓：列出 `app` 的英文候選；按 `2` 後組字是「你apple 好」。
  9. `settings.ini` 寫 `english_candidates = off`，切到別的 app 再切回：`app` 按 ↓ 沒有候選窗、組字仍是 `app`。改成 `english_candidates = on` 並加上 `english_case_variants = all`：`hello` 按 ↓ 列出「hello hellos Hello HELLO」。測完刪掉這兩行。
- 2026-12-15（英文候選 patch v2 的編譯）：Mac 上的另一個 session 以 `8285935` 加上這台給的 patch（SHA-256 與套用後的 tree 都和這台相同）的 worktree（環境同上）跑 `cargo test --workspace`（321 個，基準 312）、`build.sh`（清掉 `.build` 後完整重建，沒有警告，`codesign` 驗證通過，沒有安裝）、`swift test`（`SettingsModelTests` 9 個、`HintLayoutTests` 28 個，沒有警告）、`cargo bench -p te-data`（↓ 的 p99 1.19 ms），全部通過：上一項的步驟 1 **已驗證**；步驟 2–9 **未驗證**。之後依它讀 diff 的觀察改正 `english_case_variants` 的 `off`（大小寫混合的輸入被改成小寫）與 `all`（列出 `IPhone`），只改核心的 `english.rs` 與 golden 測試。改正後的 patch v3（套用後的 tree 和這台相同）在 Mac 上 `cargo test --workspace`（321 個）、`build.sh`（增量，沒有警告）、`swift test`（37 個，沒有警告）通過，以內建詞表實測 `off` 的 `iPhone` 列出「iPhone」、`all` 的 `iphone` 列出「iPhone IPHONE」：步驟 1 **已驗證**；步驟 2–9 仍**未驗證**。
- 2026-12-15（英文候選的實測，Mac 上的 session 與維護者）：維護者同意後在 v3 的 worktree（程式和 commit `775bcd0` 相同，只差 devlog 的一句）跑 `build.sh --install`，安裝的執行檔和 `dist` 的 SHA-256 相同，log 有 `te.ime started` 與內建英文詞表載入（109,646 個詞）。打字由 session 在「文字編輯」送出模擬按鍵（CGEvent，一次一個鍵），候選窗用 `screencapture` 判讀，先打 `u` 確認是智慧模式。上面的步驟 2–9 全部**已驗證**：`iphone` 只列「iPhone」並反白，Enter、Space 送出「iPhone 」；`app` 列出「app（反白）apple apply appall appeal…」，按 `2` 是 apple；Shift＋`a`、`pp` 列出「App Apple Apply…」；`dont` 只列「don't」，`cia` 列出「CIA（反白）ciabatta ciabattas ciao」（步驟 5 原本寫「列出 CIA」，已改成「第一個是 CIA」，ISSUE-0010／0015 同步改正）；`jpg` 按 ↓ 沒有候選窗，再打 `g4` 是 `jpgg4`；「你apple好」；`su3app cl3` 按 ← 兩次再按 ↓ 選 apple 後是「你apple 好」，游標在 apple 後面；`english_candidates = off` 與 `english_case_variants = all` 在切回 app 後生效（log 的 `settings loaded`）。測完 `settings.ini` 以備份還原（SHA-256 相同），te.ime 資料夾每個檔案（含 `learned/`）的 SHA-256 都和測試前相同。現在安裝的仍是 v3 的建置，之前的 `e7046ee` 版本備份在 Mac 上。
- 2026-12-15（英文補全，ADR-0038 第二部分）：`CoreEngine.swift` 加上 `completion`（`te_engine_completion`），`InputController.swift` 在讀音是空的時候把它顯示在讀音提示框；Tab 照原本的 `KeyMapper` 送進核心。這台 Windows 沒辦法編譯 Swift，**未驗證**。在 Mac 上（安裝要維護者同意），在「文字編輯」以智慧模式：
  1. `sh frontends/macos/build.sh` 與 `swift test` 通過。
  2. 打 `appl`：讀音提示框顯示「apple」；按 Tab 後組字是 `apple`，提示框消失。
  3. `becau` 顯示「because」，`wedn` 顯示「Wednesday」，`githu` 顯示「GitHub」。
  4. 打 `hel` 顯示「held」，按 → 後組字是 `held`。
  5. 打 `app`：不顯示補全，按 Tab 組字不變。
  6. 打 `su3becau`，按 Tab，再打 `cl3`：組字是「你because好」。
  7. 打 `restau`：提示框是「ㄇㄧ」（讀音），不顯示補全。
  8. 沒有組字時，在有多個欄位的對話框按 Tab，照常移到下一欄。
  9. `settings.ini` 寫 `english_autocomplete = off`，切到別的 app 再切回：`appl` 不顯示補全、Tab 不做事。改成 `english_min_chars = 5`（拿掉前一行）：`appl` 不顯示、`becau` 顯示「because」。測完刪掉這兩行。
- 2026-12-16（Mac 鍵盤的風格，[ADR-0040](../adr/0040-mac-keyboard-preset.md)）：核心把 `default` 改名 `pc`、加上 `mac`（`pc` 的鍵再加 macOS 文字欄位的 Control 編輯鍵與 ⇧⌫），macOS 的預設風格是 `mac`；macOS 的 Swift 程式沒有改。實機**未驗證**。在 Mac 上（`build.sh --install` 會取代已安裝的 TeIME.app，要維護者同意；測試前備份 te.ime 資料夾）：
  1. `sh frontends/macos/build.sh` 與 `swift test` 通過，`build.sh --install`。
  2. 沒寫 `preset` 時，設定視窗「按鍵與快捷鍵」的「按鍵的風格」是「Mac 鍵盤」，選單有「PC 鍵盤」「Mac 鍵盤」；按鍵頁的組字與候選窗各列多了 ⌃ 的鍵，沒有檢查結果。
  3. 「文字編輯」智慧模式打 `su3cl3`：⌃A 游標到開頭、⌃E 到結尾、⌃B／⌃F 左移／右移、⌃H 刪除游標前的字、⌃D 刪除游標後的字，組字都不送出；Fn＋←／Fn＋→ 到開頭／結尾，Fn＋⌫ 刪除游標後的字。
  4. 打 `su3` 按 ⌃N 開候選窗：⌃N／⌃F 下一個、⌃P／⌃B 上一個、⌃A／⌃E 第一個／最後一個、⌃V 與 Fn＋↓ 下一頁、Fn＋↑ 上一頁、⌃H 關閉候選窗，組字還在。
  5. 高亮一個記住的詞時按 ⇧⌫，那個詞不再排在前面（會改動記住的詞，測完以備份還原）。
  6. 沒有組字時 ⌃A、⌃E 交給 app（游標到行首、行尾）；組字時按 ⌃K 照舊先送出組字，再由 app 刪到行尾。
  7. 「按鍵的風格」改成「PC 鍵盤」（設定檔寫入 `preset = pc`）後，組字時的 ⌃A 先送出組字再由 app 移到行首；刪掉那一行後回到「Mac 鍵盤」。
- 2026-12-16（Mac 鍵盤風格的實測，Mac 上的 session）：維護者同意後以這次的工作目錄（沒有 commit）跑 `build.sh --install`，安裝的執行檔和 `dist` 的 SHA-256 相同，log 有 `te.ime started` 與 `settings loaded`；`settings.ini` 沒有 `preset`，用的是 macOS 預設的 `mac`。打字由 session 在「文字編輯」送出模擬按鍵（CGEvent，一次一個鍵），候選窗用 `screencapture` 判讀，先打 `u` 確認是智慧模式。
  - 步驟 1 **已驗證**（`build.sh` 沒有警告、`swift test` 37 個通過）。步驟 2 **未驗證**：TeIME 的設定視窗只能由維護者操作，沒有回報。
  - 步驟 3：`su3cl3`（你好）之後 ⌃A ⌃D 是「好」、⌃A ⌃E ⌃H 是「你」、⌃B ⌃D 是「你」、⌃A ⌃F ⌃H 是「好」，組字都沒有送出；Home 加 ⌦ 是「好」、Home End 加 ⌫ 是「你」：**已驗證**。
  - 步驟 4：`su3` 按 ⌃N 開候選窗，「你」反白；⌃N、⌃F 往下，⌃P、⌃B 往上，⌃E 到最後一頁的最後一個，⌃A 回到「你」，⌃V 與 PageDown 到下一頁，PageUp 回上一頁，⌃H 與 ⌃D 關閉候選窗而組字「你」還在：**已驗證**。
  - 步驟 3、4 的 Home、End、PageUp、PageDown、⌦ 是工具以鍵名送出的鍵；實際按 MacBook 的 Fn 組合時送到輸入法的是不是這些鍵**未驗證**，要維護者自己按。
  - 步驟 5：`w8 ` 開候選窗選「她」送出後，再打 `w8 ` 時「她」排第一並反白；按 ⇧⌫ 後組字變「他」，候選窗是「他（反白）她 它…」，關掉重打 `w8 ` 仍是「他」：**已驗證**。
  - 步驟 6：沒有組字時 ⌃A、⌃E 由 app 把游標移到行首、行尾（接著打的組字出現在行首、行尾）；在「她他」兩字之間打 `su3` 按 ⌃K，「你」先送出，再由 app 刪掉後面的「他」，成為「她你」：**已驗證**。
  - 步驟 7：設定檔寫入 `preset = pc`，切到「計算機」再切回（log 的 `settings loaded`）後，組字「你好」時按 ⌃A，「你好」先送出、游標到行首；刪掉那一行再切一次 app，組字時 ⌃A ⌃D 又是「好」：**已驗證**。設定視窗的「按鍵的風格」選單**未驗證**。
  - 測完：文字編輯的文件沒有存；`settings.ini` 與 `learned/` 以測試前的快照還原，te.ime 資料夾每個檔案的 SHA-256 都和測試前相同；還原時結束 TeIME 行程一次，下次打字由系統重新啟動。現在安裝的是這一版，之前的版本備份在 Mac 上。
- 2026-12-16（MacBook 的注音鍵位，Mac 上的 session）：維護者要求確認 MacBook 鍵盤的注音鍵位。前端在 `activateServer` 對每個 client 呼叫 `overrideKeyboard(withKeyboardNamed: "com.apple.keylayout.US")`，`KeyMapper` 把 US 配置打出的字元交給核心的 `zhuyin::standard_layout`（大千；ADR-0037 的其他配置還沒做）。
  - 測試用 Mac 的內建鍵盤：IORegistry 的 `KeyboardLanguage` 是 `Zhuyin Bopomofo`（鍵帽印注音），`KBGetLayoutType` 是 ANSI：**已驗證**。ISO、JIS 的鍵盤沒有測。
  - 以這台的鍵盤類型呼叫 `UCKeyTranslate`：US 與 ABC 配置把 41 個鍵的實體位置（鍵帽上的 ㄅ…ㄦ 與 ˊˇˋ˙）都轉成大千表用的字元 `1qaz2wsxedcrfv5tgbyhnujm8ik,9ol.0p;/-6347`，沒有不符；Shift 不改字母的位置：**已驗證**。
  - 把這些字元與鍵碼做成 `NSEvent`，經前端的 `KeyMapper.swift` 與核心的靜態庫（`HOME` 指到暫存資料夾，不讀寫使用者的資料）：37 個符號鍵的讀音提示都是鍵帽上的符號；`a8` 加 6、3、4、7、Space 是「麻」「馬」「罵」「嗎」「媽」；照鍵帽打 `su3cl3ji3ap7w961o32u04sl3`、`zo ru dk394-6fu,3vm,6vul4`、`b41p3y4ru3h0 ru8 g;4j3n0 `、`tj fm4xk75k4eo3su3q84`、`q/6u.3`，組字是「你好我們台北電腦」「飛機可愛而且學校」「日本自己參加上午三」「出去了這給你怕」「朋友」：**已驗證**（不經過 InputMethodKit）。
  - 在「文字編輯」實際按這 41 個鍵**未驗證**：確認時螢幕鎖定，自動化工具不能操作；而且工具送出的 `.`、`/` 是數字鍵盤的鍵，ㄡ、ㄥ 要維護者自己按。步驟：智慧模式照鍵帽上的注音打上面 5 句，各按 Enter，送出的字應相同。
- 2026-12-17（ADR-0037 與 ADR-0041 注音配置、Mac 標點與非 ANSI 鍵碼）：
  - `frontends/macos/Sources/KeyMapping/AnsiKeyMap.swift` 改以 47 個 `kVK_ANSI_*` 實體鍵碼對照核心鍵名；`Tests/KeyMappingTests/AnsiKeyMapTests.swift` 以 `Carbon.HIToolbox` 驗證全部鍵碼對應（不依賴 ANSI/ISO/JIS 或目前系統鍵盤配置），`SettingsModelTests` 驗證 `punctuation_preset = mac` 等設定模型：**已驗證**（`swift test`）。
  - 實機在 macOS 安裝（`build.sh --install`）並驗證 Mac 標點預設（`\`→`、`、`'`/`"` 半形、`Option+-`→`—`、`Option+;`→`；`、`Option+Shift+,/.`→`《》`）、`Option+Shift+H` 切換半全形、41 鍵配置（標準／倚天 41／IBM／自訂 keymap）與設定視窗選單／開啟 `keymaps` 資料夾：**未驗證**（需使用者於 Mac 實機打字確認）。
  - ISO／JIS 外接鍵盤實機測試：**未驗證**（待實機確認）。
- 2026-12-17（英文補全合併後的編譯）：英文補全移到 `feat/zhuyin-layouts-and-punctuation` 之後，在 Mac 跑 `cargo test --workspace`（350 個）、`build.sh`（沒有 `--install`）、`swift test`（40 個）通過；「英文補全」的步驟 1 **已驗證**，步驟 2–9 **未驗證**。
- 2026-12-17（開發者 Code 模式，[ADR-0042](../adr/0042-code-mode.md)）：
  - 核心、C ABI、macOS 選單（「Code 模式」與就地鎖定／排除目前 App 子選單、「碼」／「常」通知）及設定視窗「Code 模式（開發者）」分頁（結構化規則清單與 `.smart`/`.english`、`.app` `NSOpenPanel` 選擇器與拖放、執行中與最近使用 App、可展開內建清單）已實作；實機**未驗證**。
  - 待實機驗證（在獲得同意執行 `build.sh --install` 後）：切進 VS Code／Terminal／Ghostty／Xcode 自動開啟 Code 模式、輸入 `user_id`／`std::vec`／`// 你好`／`("你好")` 標點與識別字行為、IDE 自動補全括號、`Esc`（Vim）自動切純英文、`ctrl+shift+enter`（`CommitRaw`）、輸入法子選單就地將目前 App 設為智慧／英文／永不開啟／還原預設、設定視窗選擇／拖放 `.app` 與展開內建清單、單一 App `:smart`/`:english` 與 `code_mode_entry = english` 離開 IDE 還原。
- 2026-12-17（macOS `AppIcon.icns` 與 ADR-0038 第四期英文學習／「詞庫與英文」設定分頁）：
  - `Info.plist` 新增 `CFBundleIconFile`（`AppIcon`），`make-icon.swift` 與 `build.sh` 建置時產出 10 種尺寸的 `AppIcon.icns`（393 KB）；設定視窗「詞庫與英文」分頁補齊全部 10 個英文與智慧判斷選項（含 `bare_initial`）。經維護者同意執行 `sh frontends/macos/build.sh --install`、`diff -rq`、`codesign --verify --deep --strict`、`lsregister -f`、`NSWorkspace.shared.icon(forFile:)` 解析驗證與 `swift test`（40 個，含 `SettingsModelTests` 10 個）通過（**已驗證**）。
  - 待實機驗證：Finder／Launchpad／系統設定裡的 `TeIME.app` 顯示深色圓角方塊「te」圖示（必要時重啟 Finder 或登出重登清除圖示快取）；英文選詞／補全送出後學習寫入 `learned/en-journal-*.txt`、`user-english.txt` 排第 1 層、`Shift+Delete`／`⇧⌫` 忘掉英文學習詞、「清除記住的詞…」一併清除英文學習詞、`english_popup_auto`（Space 不翻頁、字母選字鍵退回 1–9）、`english_select_append_space`（`smart`/`on`）、`english_in_english_mode`、`smart_english = off`、`bare_initial = zhuyin` 以及設定視窗「詞庫與英文」分頁操作均**未驗證**。
- 2026-12-17（外掛管理 Phase 0 與英文資料包，[ADR-0043](../adr/0043-plugin-distribution-and-management.md)）：
  - 設定視窗「外掛」分頁更新為顯示授權／作者／說明／首頁，新增「從資料夾安裝外掛…」（`NSOpenPanel`＋確認／覆蓋／獨立程式安全警語）、Finder 拖放資料夾、「重新整理」與「移除…」；`sh frontends/macos/build.sh --install`、`diff -rq`、`codesign --verify --deep --strict` 與 `swift test`（41 個，含 `SettingsModelTests` 11 個）通過，維護者於本機實機確認新版設定視窗外掛管理可用（**已驗證**）。
  - 英文詞表資料包（`english_phrases`）實機候選與 Tab 補全仍待專項確認（**未驗證**）。
- 2026-12-17（`te-sync` 跨裝置同步「設定同步…」Modal 與選擇性同步）：
  - 新增 `Sources/SettingsModel/SyncModel.swift`、`Tests/SettingsModelTests/SyncModelTests.swift`、`Sources/TeIME/{SyncClient,SyncSettingsView}.swift`，更新 `SettingsStore.swift` 與 `SettingsView.swift`（讀取 `te_settings_editor_plugin_program_path`、在「外掛」分頁 `sync` 列加上「設定同步…」開啟 SwiftUI sheet、關閉後重讀設定）；在 Windows 環境無法編譯 Swift，**未驗證**。
  - 待 Mac／CI 驗證：`sh frontends/macos/build.sh` 與 `swift test --package-path frontends/macos -Xlinker -L"$PWD/target/release"`（含 `SyncModelTests`）無警告通過；安裝後實機確認「設定同步…」安裝／加入群組、Keychain 保存、`local_settings` 保留 `font_scale`/`preset`/`punctuation_preset`、四項開關與 LaunchAgent 排程。
  - 補記：CI run `50043835108`（`5fa62d8`）的 macOS job 跑過 `build.sh` 與 `swift test`（含 `SyncModelTests`）並通過，建置與測試改為**已驗證**；安裝後的實機操作仍**未驗證**。
- 2026-12-17（外掛目錄與線上安裝，[ADR-0043](../adr/0043-plugin-distribution-and-management.md) Phase 2–3）：
  - 新增 `Sources/SettingsModel/CatalogModel.swift`、`Tests/SettingsModelTests/CatalogModelTests.swift`、`Sources/TeIME/{PluginCatalogClient,PluginCatalogView}.swift`，「外掛」分頁加上「瀏覽官方與已驗證外掛…」sheet；`build.sh` 把 `te-plugin` 放進 `Contents/Helpers/` 並簽章。之後依審查修正：release 建置不讀 `TE_PLUGIN_BIN`、第三方來源的確認文字改說 SHA-256 只確認下載完整。CI run `50074825522`（`0a578c7`）14 個 job 全部通過；macOS job：`build.sh`（`Contents/Helpers/te-plugin` 簽章、`codesign` 檢查通過）與 `swift test`（46 個，含 `CatalogModelTests` 3 個）（**已驗證**，CI）。
  - `frontends/macos/Sources/TeIME/SyncClient.swift:134` 在 async 環境呼叫 `DispatchGroup.wait()`，CI 的 macOS 建置有警告（Swift 6 語言模式會變成錯誤）；`5fa62d8` 起就有，不是外掛目錄的程式（已修正，見下一則）。
  - 待 Mac 實機驗證：`Contents/Helpers/te-plugin --version`；打開 sheet 時官方目錄列出 `te-sync` 與範例資料包（2026-12-17 登錄 v0.1.0-beta.7 的 `.zip`），從目錄安裝 `te-sync`（macos-arm64）後 `sync` 那一列可以按「設定同步…」；改用自訂目錄網址時的清單、安裝與更新確認、第三方 `github:` 來源的檢視與安裝，裝完外掛清單出現新外掛。
- 2026-12-17（`SyncClient.swift` 的 Swift 6 警告）：CI 的 macOS 建置警告 `SyncClient.swift:134` 在 async 環境呼叫 `DispatchGroup.wait()`；已改成在 Dispatch 執行緒上執行並等待 `te-sync`（`withCheckedThrowingContinuation`，同 `PluginCatalogClient.swift`），stdout／stderr 改在寫入 stdin 之前開始讀取。`e2e8721` 的 CI `50080423402`：macOS `build.sh` 沒有警告、`swift test` 46 個通過（**已驗證**）；「設定同步…」的實機操作照上面的步驟另外確認（**未驗證**）。
- 2026-12-18（介面文字精簡）：設定、同步與外掛目錄視窗與輸入法選單改成只放標籤（用語見 [ui-terms](../ui-terms.md)），上面「重現／驗證方式」已改用新的標籤。Mac 上 `build.sh` 與 `swift test`（56 個）通過（**已驗證**）；新文字的視窗、確認視窗與選單的實機操作**未驗證**。
- 2026-12-18（同步視窗的重試按鈕）：`SyncSettingsView.swift` 在讀不到同步狀態時顯示「重新整理」，不必關掉視窗再開。CI `50321219079` 的 macOS `build.sh` 沒有警告、`swift test` 56 個通過（**已驗證**）；畫面**未驗證**。
- 2026-12-20（實機打字：數字、詞對、英文候選、ADR-0046）：維護者打開 VS Code 的「輔助使用」權限後，用自己寫的測試 app（一個 `NSTextView`）以 CGEvent 逐鍵送出，經過已安裝的 TeIME（`f01b073`），記下送出的文字與組字區。預期值用 C ABI 在維護者資料的副本上模擬。測試前備份 te.ime 資料夾，測試後停掉 TeIME、放回備份，11 個檔案的 SHA-256 都和備份相同。
  - ADR-0044：`1945年`、`10:10`、`3:04`、`ok 10 cats `、`你 204 好`、`你 10 個`、`ok 194 cats`、Backspace 刪成 `ok 194`、↓ 選回 `194`、`你 知道`；先打「你好」再單獨打 `194` 是「拜」，接在送出的 `194` 後面打的 `194` 是數字（決策 2）（**已驗證**）。
  - ADR-0045：`總共 1999 元`、`總共1999元`、`win10 員`、`1999 元`；`第2名` 打成「第2明」，和用同一份資料模擬的結果相同（Windows 是「地2名」；差異見 ISSUE-0017）（**已驗證**）。
  - 英文候選：`S`、`Wi`、`TH`、`194` 按 ↓ 的候選窗以 `screencapture` 截圖，和模擬逐字相同，反白在目前打的字上；`app` 按 ↓ 選 2 是 `apple`（**已驗證**）。
  - ISSUE-0020（`english_popup_auto = on`）：`hello` 按兩次 Backspace 送出 `hel`、`hel` 按 Enter 送出 `hel`、`session1u/4` 是「session並」、`win10` 照原樣送出、`Str` 按 ↓ 再 Enter 選 `Strap`、`Struct` 按 Enter 送出 `Struct`（**已驗證**）。
  - ADR-0046：選字前 `excel 力`、`excel力`、句首「力」、「你力」；在 `excel` 後面按 ↓ 選「利」之後，`excel利`、`excel 利`、`win利`，句首仍是「力」、「你」後面仍是「力」，學習詞只多了 `<ENG>` 前後文的一行（**已驗證**）。
- 2026-12-22（確認已安裝的版本，由 Mac 端的 session 檢查並回報）：
  - 已安裝的 `TeIME` 是 2026-12-20 01:13 的建置，SHA-256 和 Mac 上的 `dist/macos` 相同，時間和當天紀錄的 `f01b073` 相符；沒有 ADR-0047、ADR-0048 與 ISSUE-0022 的修正。`codesign --verify --deep --strict` 通過，行程從 12-20 執行到現在、沒有當機報告，「te.ime 注音」已啟用而且是目前的輸入方式（**已驗證**）。
  - `d8605ab` 加上 ISSUE-0022 的修改：fmt、clippy、`cargo test`、`build.sh`、`swift test` 通過，沒有警告；以 `build.sh --install` 安裝，取代 12-20 的建置，安裝檔和建置的 SHA-256 相同，`codesign` 通過，行程已重新啟動（**已驗證**）。這個建置也有 ADR-0047 與 ADR-0048 的核心，macOS 前端還沒有接上遊戲模式。
  - 實機打字（**已驗證**）：測試 app（一個 `NSTextView`）以 CGEvent 逐鍵送出 31 個案例，經過已安裝的 `TeIME`，新舊版的文字都和模擬相同；新版把結尾的字元併進送出的文字（`hello `、`你好=`、`tp `、`su3`、`hel!`）。涵蓋智慧注音的混打、`=`、`\`、`` ` ``、`english_in_english_mode = on` 與沒有組字時的空白與數字。「你好」後按 `\` 是「、」，照 macOS 的標點對應。測完設定與使用者資料都和測試前相同。
  - **未驗證**：測試視窗以外的 app（文字編輯、瀏覽器、Office、終端機）、Code 模式的實機打字、實體鍵盤、自動更正與文字替代（測試視窗的新舊版都沒有觸發替代，看不出差別）。
- 2026-12-22（記住的詞看左右文與忘詞，[ADR-0049](../adr/0049-learned-words-in-context.md)、[ADR-0050](../adr/0050-learned-words-when-the-next-differs.md)、[ISSUE-0024](0024-one-choice-spoils-other-sentences.md)）：以 `build.sh --install` 安裝，安裝的檔案和建置相同；測試 app（一個 `NSTextView`）以 CGEvent 打 29 句，改過的字記得住、結束 `TeIME` 再開仍記得、其他句子沒有被帶壞、⇧⌫ 忘詞有作用（**已驗證**）。測試視窗以外的 app 與實體鍵盤**未驗證**。
- 2026-12-22（在設定視窗改按鍵，[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md) 決策 2～4）：以真的原始碼編成的測試 app 開設定視窗，設定用暫存資料夾，以輔助使用操作按鈕，並把 CGEvent 直接送給測試 app，共 37 項都符合預期（**已驗證**）。這一輪沒有安裝，已安裝的 `TeIME` 與維護者的設定沒有動到。
  - 錄製：F8、⌃⇧.、⌘W（先詢問，視窗沒有關閉）、Fn＋↑（記成 Page Up）、F9、單按左 Shift；Caps Lock 顯示「不能用這個鍵」並繼續錄；單獨按 Fn 不會顯示。
  - 拒絕與詢問：⎋ 是唯一的按鍵、組字用的 A 都說明原因；Tab 已用於「接受補全」，按「取消」不變、按「加入」改過去；錄 Return 時按住約 1.2 秒，跳出的詢問不會被按掉（這一項不正確，見下面「錄製時按住 Return」）。
  - 停止：按「取消」（輔助使用與滑鼠各一次，不會又重新開始）、點其他地方、換分頁、焦點換到另一個視窗、關閉視窗、改錄另一列。
  - 「其他…」與「還原」：移除一個鍵、全部清除、加入單按右 Control、必要的動作不能清空；「切換中英」與「切換全形／半形」有自己的按鍵時，被取代的選單不能選，還原後恢復。
  - 視窗寬度 560 時按鍵列沒有被截斷（看截圖）。
  - 同日以 `build.sh --install` 安裝，照下面的步驟 1～5 在 `TeIME` 自己的設定視窗操作，30 項都符合預期（**已驗證**）。設定用暫存資料夾，從輸入法選單的「設定…」開視窗，以輔助使用按按鈕，以 CGEvent 模擬鍵盤；打字在測試視窗（一個 `NSTextView`），不是「文字編輯」。
    - 錄 F8、A、單按左 Shift 時，都沒有出現組字區、候選窗或「中」「英」提示；同樣的左 Shift 在測試視窗會出現提示。錄 ⌘W 時先詢問，視窗沒有關閉。
    - 錄製中按 ⌘Tab 換到另一個 app，錄製停止，切回來也沒有繼續。⌘Tab 換到的是 Safari，沒有在裡面打字，接著改在測試視窗打字。
    - 「送出」加上 F8 後，F8 送出組字；「切換中英」改成單按左 Shift 後，左 Shift 切換、右 Shift 不切換；「還原」後兩行都回到註解，右 Shift 又能切換。
  - 同日改成拿走一邊的 Shift 時留下另一邊，在測試 app 裡的真設定視窗把單按左、右 Shift 各給「切換全形／半形」一次：「切換中英」分別留下單按右、左 Shift，「還原」後回到「單按 Shift」（**已驗證**）。
  - 含這個改動的版本以 `build.sh --install` 安裝後，同樣的方式重做步驟 1～6，54 項都符合預期（**已驗證**）：給了「切換全形／半形」的那個 Shift 讓 Shift＋`,` 從「，」變成「,」，不切換中英；另一個 Shift 仍然切換中英。
  - **未驗證**：實體鍵盤、VoiceOver 與完整鍵盤操作。
  - 步驟「在設定視窗改按鍵」（te.ime 是目前的輸入來源、智慧注音）：
    1. 開啟「設定…」的「按鍵」分頁，在「送出」按「錄製」，按 F8：列出「↩、F8」，沒有出現組字區或候選窗。
    2. 在「切換中英」按「其他…」→「全部清除」，再錄製單按左 Shift：錄製時沒有出現「中」「英」提示，中英模式沒有改變。
    3. 錄製中按 ⌘Tab 換到其他 app：可以照常打字；切回設定視窗時已經停止錄製。
    4. 在「文字編輯」打一句注音，按 F8 送出；單按左 Shift 切換中英，右 Shift 不切換。
    5. 兩個動作都按「還原」，設定檔的那兩行變成註解。
    6. 在「切換全形／半形」錄製單按左 Shift，詢問時按「加入」：「切換中英」變成「單按右 Shift」；打字時左 Shift 切換全形／半形，右 Shift 切換中英。「還原」後換成右 Shift 再做一次。
- 2026-12-22（錄製時按住 Return）：Windows 端修正同樣的問題後請 Mac 端確認。在安裝後的 `TeIME` 錄製 Return 並一直按住，詢問約 0.5 秒時出現，約 1.2 秒時被自動重複按下「加入」，按鍵就改掉了；重做 3 次（含數字鍵盤的 Enter）都一樣，只有說明的訊息也會被按掉。Esc、Space、Tab 沒有這個問題。先前寫的「不會被按掉」不正確。
  - 修正（`KeyRecorder.swift`）：錄到的鍵放開後才加入或詢問，和 Windows、Linux 相同；按住時失去焦點，就當成已經放開。
  - 以同一套步驟在測試 app 裡的真設定視窗比對：修正前「加入」被按下，修正後 23 項都符合預期（**已驗證**，CGEvent 模擬鍵盤）。包括按住 Return、數字鍵盤的 Enter、Esc、⌘W、F9，先放開 ⌘ 再放開字母，按住時又按另一個鍵、按「取消」、換到另一個視窗，以及單按左 Shift。
  - 同日以 `build.sh --install` 安裝（安裝的檔案和建置相同），在 `TeIME` 自己的設定視窗重做，28 項都符合預期；「在設定視窗改按鍵」的步驟 1～6 也重做一次，54 項都符合預期（**已驗證**）。按住組字用的 A 時沒有出現組字區或候選窗，錄到的 F9 可以送出組字；測完設定與使用者資料都和測試前相同。
  - 依 Windows 端列的情況在測試 app 補測 24 項，都符合預期（**已驗證**）：按住 Space、Tab、Esc、F8；Return 是唯一的按鍵時的說明；⌘ 一直按著、只放開字母（收得到放開，不會卡住）；錄製前就按著的鍵不算；單按左右 Shift、Control 照舊在放開時完成。
  - **未驗證**：實體鍵盤（包括按住 ⌘ 時放開字母）、按住 Fn＋↑ 時先放開 Fn。
- 2026-12-22（匯出與匯入設定，[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md) 決策 7）：以真的原始碼編成的測試 app 開設定視窗，設定用暫存資料夾，以輔助使用操作按鈕與檔案面板，共 27 項都符合預期（**已驗證**）。這一輪沒有安裝。
  - 匯出：全部設定、只有按鍵與標點、含外掛開關，檔案的 `# sections` 與內容都正確；按「Cancel」沒有存檔也沒有訊息；資料夾不能寫入時顯示「無法匯出設定」。
  - 不匯入：和目前的設定相同、不是設定檔、超過 64 KiB，都說明原因，設定檔不變。
  - 匯入：12 項變更、不認得的設定、⌘Space 與 Spotlight 衝突、從 Windows 匯出、較新的格式，詢問視窗都有列出，沒有被截斷（看截圖）。按「取消」不變；按「匯入」後寫入詢問當時的內容（之後改掉檔案也一樣），自己寫的註解與不認得的行都留著，`settings.ini.bak` 和原檔相同，視窗馬上顯示新的字級。
  - 視窗開著時手改的設定會保留；設定資料夾不能寫入時顯示「無法匯入設定」，設定檔不變。
  - 同日以 `build.sh --install` 安裝（安裝的檔案和建置相同），照下面的步驟在 `TeIME` 自己的設定視窗操作，20 項都符合預期（**已驗證**）。設定用暫存資料夾，以 CGEvent 模擬鍵盤，打字在測試視窗（一個 `NSTextView`），不是「文字編輯」；測完設定與使用者資料都和測試前相同。
    - 在存檔面板的檔名欄用注音打「備份」：有組字區，↓ 開啟候選窗，Esc 只關候選窗，第一次 Return 只送出文字，第二次才存檔；設定視窗沒有卡住。
    - 全部重設後匯入，字級與「送出」的 F8 都回來，不用重開就能以 F8 送出組字。
  - **未驗證**：實體鍵盤與 VoiceOver。
  - 步驟「匯出與匯入設定」（te.ime 是目前的輸入來源、智慧注音）：
    1. 開啟「設定…」的「一般」分頁，捲到最下面按「匯出…」，在檔名欄用注音打「備份」並送出：組字區與候選窗正常，設定視窗沒有卡住。
    2. 選「按鍵與標點」後存檔：顯示「已匯出」，檔案第三行是 `# sections: keys, punctuation`。
    3. 改「字級」與一個按鍵，再匯出全部設定，按「全部重設…」還原成預設。
    4. 按「匯入…」選剛才的檔案：列出會改變的設定，按「匯入」後字級與按鍵回到重設前的樣子，在其他 app 打字也用新的按鍵。
- 2026-12-22（以 v0.1.0-beta.11 的 `.pkg` 安裝並實測）：第一次在實體 Mac 上照發佈說明安裝。鍵盤以 CGEvent 模擬，設定與使用者資料用暫存資料夾，打字在自己的測試視窗（一個 `NSTextView`），不是「文字編輯」。
  - 安裝：檔案的 SHA-256 和 `SHA256SUMS` 相同，並加上和瀏覽器下載相同的 quarantine 標記。macOS 擋下後，維護者在「隱私權與安全性」允許，用安裝程式裝到 `/Library/Input Methods`。安裝的檔案和 `.pkg` 的內容相同、簽章驗證通過，沒有當機報告（**已驗證**）。
  - 原本的開發版在 `~/Library/Input Methods`，兩份的 bundle ID 相同，所以先移走。沒有登出就移走後，te.ime 從輸入法清單消失；重新註冊後可以打字，但選單列的輸入法選單沒有列出任何輸入法，也沒有「設定…」，重新啟動選單程式也一樣。登出再登入後恢復正常。從開發版換成 `.pkg` 時，移走舊的之後要登出再登入。
  - 英文補全：上面「英文補全」的步驟 2～7、9 都符合（**已驗證**；步驟 9 改設定後是重新啟動 te.ime，不是切換 app）；步驟 8（對話框裡按 Tab 移到下一欄）**未驗證**。
  - 注音鍵盤：大千打「MacBook 的注音鍵位」的 5 句（涵蓋 37 個符號與 4 個聲調鍵）、倚天 41 與 IBM 打「你好」、IBM 打 `smart`，都正確（**已驗證**）。自訂鍵盤**未驗證**。
  - Mac 標點：`\`、`'`、`"`、`?`、`!`、`[`、`]`、⌥`-`、⌥`;`、⌥⇧`,`、⌥⇧`.`，以及 ⌥⇧H 切換全形／半形再切回，都正確（**已驗證**）。
  - Code 模式：把測試視窗加進 `code_mode_apps`，`user_id`、`std::vec`、`src/main.rs`、`a->b`、`arr[10]`、`fn foo(x: i32)`、`getURL`、`// 你好`、`#你好`、`"你好"`、`284`（大）、⌥ 標點、沒有英文補全、沒有組字時按 Esc 切回英文，都符合（**已驗證**）。真的 IDE 與終端機、自動補全的括號、選單與設定視窗的應用程式清單**未驗證**。
  - 設定視窗（登出再登入後）：「在設定視窗改按鍵」54 項、錄製時按住按鍵 28 項、「匯出與匯入設定」20 項，都符合預期（**已驗證**）。
  - 測完後，使用者的設定檔與記住的詞和測試前相同。
  - **未驗證**：實體鍵盤、VoiceOver、沒裝過 te.ime 的帳號第一次安裝與加入輸入法。
- 2026-12-23（從 beta.11 更新到 v0.1.0-beta.12 的 `.pkg`，照發佈說明先移除再安裝）：
  - 安裝檔的 SHA-256 和 `SHA256SUMS` 相同，安裝的檔案和 `.pkg` 內容相同、簽章驗證通過，沒有當機報告（**已驗證**）。
  - 移除再安裝後，登出以前輸入法選單裡沒有 te.ime，執行中的仍是 beta.11；登出再登入後選得到，以新版執行（**已驗證**）。更新後一樣要登出再登入。
  - 使用者資料與偏好設定在更新前、登入後、測試後都相同；背景同步在登入後自動執行（**已驗證**）。
  - 測試視窗、模擬鍵盤：大千 5 句、英文補全與中英混打，以及錄製時按住按鍵 28 項都正確（**已驗證**）。其餘項目這一版沒有重跑。
- 2026-12-23（v0.1.0-beta.12 的打字測試，Mac 端回報）：安裝的 `.pkg` 版、CGEvent 模擬按鍵、設定與使用者資料用暫存資料夾。
  - 自製的測試視窗（**已驗證**）：基本輸入 19 項、組字區的標記 7 項、Shift 15 項；送出與快速鍵、候選窗、切換視窗與輸入方式、對話框與密碼欄、自訂與損壞的按鍵設定、標準標點、`dev-terms` 開與關、IBM 與倚天 41 鍵盤都符合預期。`TeIME` 結束再啟動一次後，已經開著的 app 不用切換焦點就能繼續打字。淺色外觀的切換通知有淡入淡出。
  - 真的 app：Chrome 11 項、Edge 11 項（無痕視窗）、新開的終端機 2 項（含 `echo "你好"`）都符合預期（**已驗證**）。
  - 「文字編輯」11 項中 9 項符合。另外 2 項是英文模式打 `su3` 變成 `Su3`；系統的自動大寫是開著的，推論是它造成，沒有用 ABC 對照（**未驗證**）。
  - VS Code 10 項中 9 項符合；Code 模式組字中打右引號或右括號會多出一個（**失敗**），另開 [ISSUE-0026](0026-code-mode-closing-pair.md)。
  - 無效的結果，不是 te.ime 的問題：終端機曾打出原始按鍵，Safari 的項目失敗。測試反覆強制結束 `TeIME`，macOS 當成輸入法當掉，在當時開著的 app 裡停用它（系統記錄有「will no longer be usable in the process」），在那些 app 裡打不出中文，維護者也回報設定打不開；從新開的 app 打字與開啟設定都正常，被停用的 app 要重新開啟，或登出再登入才恢復。測試前 3 天沒有這種訊息；前兩次停用分別在重新啟動 24 次，以及之後再 18 次時發生；同日維護者重新登入後，第 4 次結束 `TeIME` 時又在 Safari、VS Code 等 app 發生，所以沒有確定安全的次數。注意事項寫在 [CONTRIBUTING](../../CONTRIBUTING.md#macos)。
  - **未驗證**：Safari、在 Spotlight 打字、深色模式、提高對比、減少動態效果、Code 模式的應用程式清單與輸入法選單、其他 IDE 的選單、JIS／ISO 鍵盤、英文學習的設定、實體鍵盤、VoiceOver、沒裝過 te.ime 的帳號第一次安裝。
- 2026-12-23（檢查更新，[ADR-0051](../adr/0051-automatic-updates.md) 第 1 期，Mac 端回報，同日合併為 PR #3）：`build.sh`（沒有安裝）與 `codesign` 通過、沒有警告，Swift 測試 65 個通過。
  - `.app` 裡真的 `te-plugin`：`check-update --json` 回報「這個版本還不能檢查更新」。把真的設定畫面放在測試程式裡，按「檢查更新」後顯示「無法檢查更新：這個版本還不能檢查更新」，沒有「開啟下載頁」，可以再按一次（**已驗證**）。
  - 替身的 `te-plugin` 16 項都符合預期：有新版、沒有新版、單邊失敗、全部失敗、其他網站的下載頁不給按鈕等（**已驗證**）。
  - **未驗證**：有公鑰與真的更新資訊時的流程、VoiceOver、真的開啟瀏覽器、安裝後的 `TeIME`、較大的文字。
- 2026-12-23（設定視窗的版面，[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md) 決策 9）：在 Windows 上改的 Swift 程式。CI `51234585097` 的 `build.sh` 與 `swift test`（65 個）通過（**已驗證**）。同日 Mac 端以 `877cfd8` 檢查畫面與操作，沒有發現失敗：真的設定畫面放在測試 app 裡，設定、自訂詞與外掛用暫存資料，以輔助使用、模擬按鍵與截圖操作，沒有安裝。
  - 變灰（**已驗證**）：關掉「自動判斷英文」「按 ↓ 列候選」「顯示補全」「記住選過的詞」時，變灰的項目和[設定說明](../settings.md)相同，原本的值會留著。「切換中英」只有 F9 時，「單按 Shift」與「單按時限」變灰；另有動作使用單按時，「單按時限」仍可用。「切換全形／半形」改成 F8 時，標點頁的切換鍵變灰。「還原」後都恢復。
  - 用「錄製」按 F9 是加在單按 Shift 後面，所以只有「單按 Shift」變灰；再移除單按 Shift，「單按時限」才會變灰。
  - 「還原」（**已驗證**）：沒改過的動作看不到，輔助使用的元件樹裡也沒有；出現時「錄製」「其他…」不移動。
  - 自訂詞檔（**已驗證**）：沒有檔案時建立只有說明的 UTF-8 檔案；錯誤的行會列出，兩個檔案都錯時是兩行；切到另一個視窗再切回來就更新（這一項只測 `user-phrases.txt`）。開啟檔案的動作只攔下來核對路徑與「文字編輯」，內容相同的檔案另外用真的「文字編輯」開過，沒有亂碼。
  - 其他（**已驗證**）：視窗寬 560 時「設定檔」那一列沒有被壓縮；兩個「?」的網址正確而且連得到，沒有真的開啟瀏覽器；Bundle ID 填 `*` 時顯示「Bundle ID 不正確」，輸入的字還在。五個分頁在淺色與深色下，對齊、間距與變灰的文字都正常。
  - Tab 順序（**已驗證**）：維護者同意後暫時打開系統的「鍵盤導覽」（測完已關回），在「按鍵」分頁以模擬的 Tab 走 52 步。每一列依序是「錄製」「其他…」，改過的動作才停在「還原」，沒改過的直接到下一列；焦點框看得到，超出畫面時自動捲動。
  - **未驗證**：以鍵盤按「還原」、按鈕隱藏之後的焦點，VoiceOver 實際朗讀、系統的「增加對比」、安裝後從輸入法選單開啟的設定視窗、實體鍵盤錄製。
- 2026-12-23（`30ec7fa`，Mac 端回報，macOS 27.2，沒有安裝）：`cargo test --workspace` 508 個、`build.sh`（增量建置，沒有警告，`codesign` 通過）、Swift 測試 65 個通過（**已驗證**）。
  - 維護者同意後以模擬按鍵打字，設定與記住的詞用暫存資料夾：測試視窗的 ADR-0052 16 句、VS Code 的 Code 模式 31 項、Chrome 測試頁的符號 3 項，以及終端機的 `user_id 你好`、`echo "你好"`、`ls -la | grep x` 與讀音提示框，都通過（**已驗證**）。細節在 [ISSUE-0024](0024-one-choice-spoils-other-sentences.md)、[ISSUE-0026](0026-code-mode-closing-pair.md)、[ISSUE-0027](0027-code-mode-symbol-keys-as-zhuyin.md)。
  - 這次登入重新啟動 `TeIME` 兩次，沒有 app 被停用；測完換回安裝的 v0.1.0-beta.12，維護者的 25 個檔案雜湊不變。
  - 同日安裝到維護者的 Mac：以 `build.sh` 與 `package.sh` 在本機打包（沒有上傳），先移除 v0.1.0-beta.12，再以安裝程式裝到 `/Library/Input Methods` 並重新登入。13 個檔案和打字測試用的建置相同，`codesign --verify --deep --strict` 通過；執行的是新版，記住的詞與設定有載入，沒有當機報告，維護者的資料逐檔雜湊不變（**已驗證**）。不用 `build.sh --install`，因為 `.pkg` 裝在 `/Library`，那樣會在 `~/Library` 多一份 bundle ID 相同的副本。版本號仍是 0.1.0-beta.12，要用檔案雜湊分辨。
  - **未驗證**：安裝後的打字、實體鍵盤、Safari、Xcode、JetBrains、其他以 Electron 做的編輯器，以及設定視窗的 VoiceOver、增加對比、以鍵盤按「還原」後的焦點。
- 2026-12-23（從設定視窗更新，[ADR-0051](../adr/0051-automatic-updates.md) 第 2 期，Mac 端回報）：「更新來源」與「下載並安裝」。
  - 用公開的開發版 `0.1.0-beta.12.dev.2` 裡的 `te-plugin` 檢查、下載並驗證 `0.1.0-beta.12.dev.3`（**已驗證**）。CI 以 root 直接執行 `installer` 安裝 `.pkg` 兩次，並確認資料夾裡沒有 `update.ini` 時 `install-update.sh` 會拒絕（**已驗證**）；拒絕沒有簽章的更新在 2026-12-24 的 CI 驗證（見下方）；簽章正確時的安裝只在實機跑過，CI 沒有測。
  - **未驗證**：程式內部真的出錯後的畫面（ADR-0053；2026-12-24 以沒有安裝的建置驗證，見下方）。
- 2026-12-24（從設定視窗更新，[ADR-0051](../adr/0051-automatic-updates.md) 第 2 期，Mac 端回報）：Apple Silicon Mac 與公開的開發版。按鈕由輔助使用介面按下，密碼由維護者輸入。
  - 把 `0.1.0-beta.12.dev.2` 直接裝在舊版上面，沒有先移除：登出再登入之前執行的仍是舊版，之後是新版（**已驗證**）。
  - 「更新來源」是「發行版」時，「檢查更新」顯示「這個版本還不能檢查更新」，因為還沒有發行版的公鑰。改選「開發版」立即寫入 `updates.ini`，`settings.ini` 沒有變（**已驗證**）。
  - 從 `dev.2` 更新到 `dev.3`（**已驗證**）：「檢查更新」找到新版，按「下載並安裝」、輸入一次密碼，約 2 秒後顯示「已安裝 0.1.0-beta.12.dev.3，登出再登入後生效」。`install-update.sh` 完整跑過複製、核對簽章與 `installer`。app、`te-plugin` 與 `install-update.sh` 都屬於 root，`codesign` 驗證通過，使用者資料只多了 `updates.ini`。
  - 登出再登入後，以模擬按鍵打進測試視窗，設定與記住的詞用暫存資料夾：[ISSUE-0029](0029-code-mode-number-after-operator.md) 的 Code 模式 36 句與一般模式 8 句都正確，沒有當機紀錄（**已驗證**）。
  - CI run `51395422477`（`fca891d`）：以 root 執行 `install-update.sh`，資料夾裡是真的 `.pkg` 與沒有簽章的 `update.ini`，以「更新資訊的簽章不正確」拒絕；裝好的 app 之後仍通過 `codesign` 驗證（**已驗證**）。
  - 在密碼視窗按「取消」：顯示「已取消」，「下載並安裝」可以再按一次。`te-plugin` 仍是 `dev.3`，`codesign` 驗證通過，執行中的 te.ime 沒有中斷（**已驗證**）。
  - 接著再按一次，從 `dev.3` 直接更新到 `dev.5`，中間跳過 `dev.4`（**已驗證**）：沒有重新下載，輸入密碼後顯示「已安裝 0.1.0-beta.12.dev.5，登出再登入後生效」。`te-plugin` 與套件紀錄都是 `dev.5`，app、`te-plugin` 與 `install-update.sh` 都屬於 root，`codesign` 驗證通過；使用者資料只有 `updates.ini` 的索引序號變了。
  - 登出再登入後執行的是 `dev.5`，沒有當機紀錄。以同樣的方式打字，Code 模式 36 句與一般模式 8 句都正確；測試後維護者的設定與記住的詞沒有變（**已驗證**）。預期結果沿用 `dev.3` 那次的，兩版之間 `core/` 與 `frontends/macos/` 沒有改動。
  - **未驗證**：更新失敗的畫面、在 VS Code 與終端機打 ISSUE-0029 的例子、實體鍵盤。
- 2026-12-24（內部出錯後的畫面，[ADR-0053](../adr/0053-crash-policy.md)，**沒有安裝**）：以 `3b90d22` 加上故意出錯的開關，在測試程式裡直接呼叫真的 `InputController`，文字欄位是 `NSTextView`，設定與記住的詞用暫存資料夾。
  - 按下按鍵、放開 Option、以滑鼠事件點候選字、同一個引擎連續出錯三次、`te_engine_new` 回傳 NULL，15 項都正確：組字區、候選窗與讀音提示框消失，沒有殘字，先前送出的文字還在，之後照常打字（**已驗證**）。
  - 另外重新建置再跑一次，結果相同；多測的單按 Shift、標記詞、模式徽章顯示中、英文補全、沒有組字而有選取文字時也正確（**已驗證**）。
  - 對照組：拿掉 `a0a361e` 的重畫條件，放開按鍵與點候選字的案例都失敗，組字區與候選窗留在畫面上。
  - 從輸入法選單切換「全形標點」時出錯不會重畫（**失敗**），另開 [ISSUE-0031](0031-menu-action-after-panic.md)；2026-12-25 修正，同樣的測試程式 27 項都正確（**已驗證**，沒有安裝）。
  - **未驗證**：經過 InputMethodKit 的安裝版、真的應用程式、失焦或套用設定時出錯。
- 2026-12-25（更新的改動，[ADR-0051](../adr/0051-automatic-updates.md)，Mac 端回報）：安裝含這次改動的本機測試版（`0.1.0-beta.12`，內容和 `81e605e` 相同），登出再登入後，從設定視窗更新到公開的 `dev.10`。
  - 輸入一次密碼後安裝完成：`te-plugin` 與套件紀錄都是 `dev.10`，app、`te-plugin` 與 `install-update.sh` 都屬於 root，`codesign` 驗證通過，下載的 `.pkg` 的 SHA-256 和索引相同（**已驗證**）。
  - 安裝後建立了 `/Library/Application Support/te.ime`，屬於 root、權限 700（**已驗證**）。裡面序號檔的內容沒有讀過，實機上拒絕比較舊的更新資訊也**未驗證**。
  - 公開的 `dev.10` 不含這次改動，裝好後用的又是舊的 `install-update.sh`，要等下一個開發版。
- 2026-12-25（macOS 27 的 SDK，PR #17）：前端與安裝檔改在 `xcode-27` 建置。CI 的 `build.sh`、`swift test` 與安裝、升級的檢查通過，公開的 `dev.16` 的 `TeIME` 記錄最低版本 13.0、SDK 27.0（**已驗證**）。在 Mac 上比較過選字窗記錄 15.5 與 27.3 時的截圖，外觀相同（**已驗證**，Mac 端回報）。
  - **未驗證**：安裝 `dev.16` 之後設定視窗與對話框的外觀、實機打字，以及 macOS 13～15。
- 2026-12-25（設定視窗改成工具列的分頁，PR #19，[ADR-0054](../adr/0054-macos-settings-toolbar-and-sdk.md)）：在 Mac 上安裝本機建的版本（SDK 27.3，前端程式和 PR #19 相同）並重新登入後，打字、候選窗與設定視窗都沒問題（**已驗證**，維護者回報）。
  - **未驗證**：從輸入法選單逐項切換全形／半形與 Code 模式；公開的開發版（SDK 27.0）本身的安裝與打字；VoiceOver；只用鍵盤操作；macOS 13～15。
- 2026-12-25（設定視窗的三個 sheet，PR #21，ADR-0054 決策 8）：在測試視窗裡（macOS 27、SDK 27.3）確認「Code 模式 App」「外掛目錄」「跨裝置同步」的淺色與深色外觀、最小尺寸、加入與移除規則、Esc 先關小視窗，以及同步的成功、失敗與讀不到狀態（以回傳固定資料的替代程式）；`build.sh` 沒有警告，`swift test` 通過（**已驗證**，Mac 端回報）。
  - **未驗證**：安裝後的實機操作；拖放 App；「最近使用的 App」；真正的 `te-sync`；VoiceOver；只用鍵盤操作；macOS 13～15。
- 2026-12-25（設定視窗的輔助使用，PR #22，ADR-0054 決策 9）：維護者安裝 PR #21 的前端程式並試用三個 sheet，沒有回報問題，也沒有逐項回報。
  - 在測試視窗裡（macOS 27、SDK 27.3）模擬打開「鍵盤導覽」，用 Tab 走過五個分頁與三個 sheet，焦點都到得了，也會捲進畫面；以輔助使用 API 列出控制項的名稱，只有「內建清單」的展開三角形沒有自己的名稱，文字在它旁邊（**已驗證**，Mac 端回報）。
  - 維護者在 Mac 上安裝本機建的版本（`65d552b`）並重新登入，回報打字、規則選單、鍵盤導覽與 Tab、外掛目錄的 Tab 都可以，沒有逐項描述（**已驗證**）。
  - **未驗證**：VoiceOver 實際朗讀；減少透明度；把 App 拖進清單；macOS 13～15。
- 2026-12-25（「自動更新」，PR #26，[ADR-0051](../adr/0051-automatic-updates.md) 第 3 期）：先在測試視窗裡（macOS 27、SDK 27.3），設定用暫存資料夾，系統通知換成印出內容的替代程式，背景檢查由測試程式觸發。
  - 第一次打開時的詢問：Esc 與「關閉」存成 `off`，「通知」存成 `notify` 並要求通知權限，Return 沒有作用，回答後不再問（**已驗證**，Mac 端回報）。
  - 選了「通知」後，打開視窗就以公開的開發版索引檢查；背景檢查通知一次「有新版 X」，同一版不再通知；從通知開啟時，不論視窗原本開著、關著或還沒開過，都會捲到「更新」區塊（**已驗證**）。
  - 存不進選擇時顯示原因並維持原本的選項，再選一次成功後訊息消失；系統不允許通知時顯示「系統設定未允許通知」（**已驗證**）。
  - 「自動下載」把安裝檔下載到這個帳號的快取資料夾；「關閉」時背景檢查不做事；網路狀態還不明時先等，連上後才檢查（**已驗證**）。
  - `build.sh` 沒有警告，`swift test` 通過（**已驗證**）。
  - 維護者在 Mac 上安裝本機建的版本（`8fc4cb1`）並重新登入：第一次打開設定時選「通知」並允許系統的通知；登入 5 分鐘後輸入法自己檢查，以公開的開發版索引找到 `dev.28` 並送出系統通知，按下後開啟設定視窗並捲到「更新」區塊。打字正常，沒有當機紀錄，`settings.ini` 沒有變（**已驗證**，系統紀錄與維護者回報）。
  - **未驗證**：之後每 4 小時的定時檢查；「開啟系統設定」；剛喚醒還沒有網路時；計量付費的連線；從「自動下載」的檔案安裝；VoiceOver 實際朗讀；macOS 13～15。
- 2026-12-26（安裝公開的 v0.1.0-beta.13，Mac 端回報；macOS 27.2.1，Apple Silicon）：
  - 「更新來源」改成「發行版」，從設定視窗由本機建的測試版更新到 `0.1.0-beta.13`，這是第一次用發行版的金鑰更新。下載的 `.pkg` 和公開的 SHA-256 相同，`codesign` 驗證通過，安裝的檔案屬於 root，`te-plugin` 顯示 `0.1.0-beta.13`，執行檔記錄 SDK 27.0（**已驗證**）。
  - `settings.ini` 沒有變，沒有當機報告（**已驗證**）。
  - 登出再登入之後完全打不了字（**失敗**，[ISSUE-0035](0035-macos-login-no-keys.md)）；重新啟動 te.ime 之後打字正常（**已驗證**，維護者回報）。
  - **未驗證**：CI 建置的設定視窗逐項外觀、更新後再按「檢查更新」的結果、發行版的自動檢查。
- 2026-12-26（更新前的提醒，[ADR-0051](../adr/0051-automatic-updates.md)）：按「下載並安裝…」先問「安裝後要登出再登入，繼續？」。在測試視窗裡（macOS 27、SDK 27.3），下載與安裝換成印出訊息的替代程式：「取消」與 Esc 不會開始下載，「下載並安裝」與 Return 才會；看過淺色與深色的外觀，錯誤訊息的視窗沒有因此加上警告圖示。`build.sh` 沒有警告，`swift test` 通過（**已驗證**，Mac 端回報）。
  - **未驗證**：安裝後從提醒開始實際更新一次；VoiceOver 實際朗讀；macOS 13～26。
- 2026-12-26（「中英之間加空白」，[ADR-0057](../adr/0057-space-between-chinese-and-english.md)，**沒有安裝**，Mac 端回報；macOS 27.2.1、SDK 27.3）：把按鍵事件交給真的 `InputController`，由替代的文字 client 記下組字區、游標、標記段與送出的內容。
  - 設定視窗「智慧判斷」最後一列有這個選項，預設關閉；開關都會寫進設定檔，重新開啟視窗後不變（**已驗證**）。
  - 開啟時 `su3iphoneq9 ` 顯示並送出「你 iphone 拍」；游標不會多停一格；標記中文時不含空白；刪掉英文時空白一起消失；`su320` 顯示「你20」、送出「你 20」。關閉時和以前一樣（**已驗證**）。
  - 標記段延伸到英文時會包含中間的空白，此時按 Enter 不會存進自訂詞（**已驗證**）。
  - **未驗證**：安裝後在實際的 app 裡打字、候選窗的位置、深色外觀（檢查時螢幕鎖定，頁面由程式畫出）、VoiceOver、macOS 13～26。
- 2026-12-26（裝好的 v0.1.0-beta.13，Mac 端回報）：`updates.ini` 記錄發行版的更新檢查在 00:22 完成，沒有找到更新的版本；不確定是自動檢查還是手動按的。同步外掛是 `0.1.0-beta.13`（**已驗證**）。
- 2026-12-26（裝好的 `dev.45`，Mac 端回報；macOS 27.2.1）：`te-plugin --version` 是這一版，擁有者是 root，`codesign` 檢查通過，更新來源是「開發版」；重新登入後可以打字（**已驗證**，[ISSUE-0035](0035-macos-login-no-keys.md)）。
  - **未驗證**：逐項打字檢查；從 `dev.45` 再更新時會不會先提醒要登出再登入（beta.13 還沒有這個提醒）。
- 2026-12-26（「外掛」分頁的同步狀態，[ADR-0028](../adr/0028-sync-plugin.md)，**沒有安裝**，Mac 端回報；macOS 27.2.1、arm64）：
  - `build.sh` 沒有警告，`swift test` 通過（**已驗證**）。
  - 真的設定視窗程式碼放進測試程式，HOME 是暫存資料夾，`te-sync` 用會記錄呼叫的替身（**已驗證**）：「尚未設定」「上次同步：…」「無法讀取同步狀態」與停用後沒有這一行都正確。其他四個分頁不會執行它；開啟「外掛」分頁、回到視窗、重新整理、重新啟用各執行一次，關閉同步視窗時執行兩次，結果都正確。慢的舊結果不會蓋掉新的；多一行之後視窗會跟著長高。
  - 原本切回「外掛」分頁時，這一行會消失再出現，視窗高度跟著跳一次；改存在 `SettingsStore` 之後不會。第一次開啟這一頁時仍會長高一次。
  - **未驗證**：安裝後的畫面、設定視窗執行真的 `te-sync`（包括鑰匙圈會不會詢問）、VoiceOver、深色模式、macOS 13～15。
