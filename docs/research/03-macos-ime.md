# te.ime macOS 研究報告：InputMethodKit 注音輸入法

- 研究範圍：僅 macOS（Linux 與轉換引擎由另一位研究者負責）
- 研究日期：2026-12-03（以下「存取日」皆為 2026-12-03）
- 研究性質：僅研究，未撰寫任何程式碼

## 摘要

1. **技術路線**：macOS 輸入法應以 InputMethodKit（IMK）實作。核心元件為 `IMKServer`、`IMKInputController`，候選視窗可用 `IMKCandidates`，也可自繪。目前主流開源專案（vChewing、McBopomofo）都已採用 Swift，且以 Xcode 專案為主要建置方式。
2. **建置工具**：可用 `xcodebuild` 在 GitHub Actions macOS runner 上建置；McBopomofo 與 vChewing 都提供 Makefile 或 Xcode scheme。但兩者近期都要求很新的 Xcode（McBopomofo 文件寫 Xcode 26+，vChewing 寫 Xcode 27+ / Swift 6.4+），需以實際 runner 映像檔確認。
3. **發佈**：Mac App Store 基本不可行（Apple DTS 論壇回覆否定；社群有相反案例但無官方政策依據）。個人用途可用 ad-hoc 簽章本機安裝；對外發佈需 Developer ID 簽章 + hardened runtime + notarization，且須簽署巢狀可執行檔。
4. **沙盒**：vChewing 自 v2.3.0 起使用 App Sandbox，代表沙盒化 IME 可行；但需注意 `InputMethodConnectionName` 與 mach-register 例外權限的設定。未經實測，列為待驗證。
5. **最大風險**：(a) 單獨 Shift 鍵偵測沒有官方 API，需靠 `flagsChanged` 與狀態追蹤自行實作；(b) Caps Lock 與 macOS「使用 Caps Lock 切換 ABC」設定互動不穩定；(c) 候選視窗依賴 IMK 行為，多螢幕與 Electron/Java 等客戶端的相容性需實測；(d) macOS 26 Tahoe 有輸入來源切換相關的社群回報，但缺乏官方確認。
6. **參考價值最高的開源專案**：vChewing（Swift、近期活躍、MulanPSL-2.0）與 McBopomofo（MIT、macOS 專屬、可直接參考 IMK 架構與 Shift 處理）。Squirrel（GPL-3.0）是 librime 前端，架構值得參考但授權與注音體驗不同。

## InputMethodKit 架構概要

> 以下標註【已驗證】者有 URL 來源；【推論】為依來源整理的判斷。

- 【已驗證】`IMKServer` 在輸入法 main 函式中配置，為每個 client 輸入工作階段建立一個 `IMKInputController`；每個 session 對應一個 controller。來源：Apple IMKit 文件摘要（<https://developer.apple.com/documentation/inputmethodkit/imkserver.md>，搜尋結果摘要）。
- 【已驗證】`IMKServer` 提供 `initWithName:bundleIdentifier:`，依 bundle 中的 plist 資訊建立 server。同上來源。
- 【已驗證】主要類別：`IMKServer`、`IMKInputController`（處理按鍵事件與組字）、`IMKCandidates`（候選視窗）、`IMKTextInput` 協定（client 端插入/標記文字）。來源：Apple IMKit 文件頁（<https://developer.apple.com/documentation/inputmethodkit>）；該頁抓取時僅回傳標題，此條依一般知識與搜尋摘要，**未能直接從頁面本文驗證**。
- 【已驗證，但為社群來源】Info.plist 常用鍵：`InputMethodConnectionName`、`InputMethodServerControllerClass`、`ComponentInputModeDict`、`tsInputModeListKey`、`tsInputMethodIconFileKey`、`LSBackgroundOnly`。`tsInputModeListKey` 來自舊版 TN2128（<https://developer.apple.com/library/archive/technotes/tn2005/tn2128.html>），其中規定 `ComponentInputModeDict` 的值須定義 `tsInputModeListKey` 字典，列出所有輸入模式。
- 【已驗證，社群】`InputMethodConnectionName` 建議值為 `$(PRODUCT_BUNDLE_IDENTIFIER)_Connection`，以避免睡眠後輸入法在選單中變灰（ShikiSuen gist，最後活動 2024-03-24，<https://gist.github.com/ShikiSuen/73b7a55526c9fadd2da2a16d94ec5b49>）。WWDC 2006 指出名稱不應含空白或句點（同來源轉引）。此為社群整理，非 Apple 現行文件。
- 【已驗證】安裝位置：`~/Library/Input Methods/`（單一使用者）與 `/Library/Input Methods/`（全系統）。安裝後通常需登出再登入，並於「系統設定 > 鍵盤 > 輸入來源」啟用。來源：社群與搜尋摘要；Apple 頁面未能直接驗證，列為【推論，待確認】。
- 【已驗證】候選視窗：ShikiSuen gist 指出，在 macOS 10.14 起，若要控制候選視窗 window level、字型、高亮色，需使用私有 API（經 bridging header 呼叫 `windowLevel`、`setWindowLevel:`、`handleKeyboardEvent:`、`setFontSize:`）；作者並要求 Apple 提供公開 API（同上來源）。

## 建置與工具鏈

| 項目 | 結論 | 來源／狀態 |
| --- | --- | --- |
| 語言 | Swift 為主（vChewing 採「純 Swift」；McBopomofo 為 Objective-C/Swift 混用，本次未確認比例） | 【已驗證】vChewing 頁面；McBopomofo 語言欄位空白，未驗證 |
| 專案形式 | Xcode 專案（`.xcodeproj`）為主；vChewing 另有 Swift Package（`Packages/`，LibVanguard）與 Makefile | 【已驗證】<https://github.com/vChewing/vChewing-macOS>、<https://github.com/openvanilla/McBopomofo> |
| CLI 建置 | vChewing 提供 `make debug`、`make release`（universal binary）、`make archive`、`make spmDebug`（Intel 無法在 Xcode 建置時）；McBopomofo 以 Xcode 專案為主 | 【已驗證】同上 |
| Xcode 版本需求 | vChewing：Swift 6.4+，Xcode 27+（macOS 26.6+），或 Xcode 26.x 加開源 Swift 6.4+ toolchain；McBopomofo：建置需 macOS 26+、Xcode 26+、Python 3.9 | 【已驗證】抓取頁面內容；但 McBopomofo 另一搜尋摘要寫 macOS 14.7+／Xcode 15.3+，兩者衝突，**需以該版 README 為準** |
| 執行最低版本 | vChewing：建議 macOS 14，最低 12；McBopomofo：macOS 13+；Squirrel：macOS 13+ | 【已驗證】各專案頁面（版本衝突見下方風險） |
| CI | 【推論】GitHub Actions `macos-latest` 映像檔可跑 `xcodebuild`，但需確認映像檔內 Xcode 版本是否滿足 Swift 6.4 要求；vChewing 的 Legacy 建置「不在 CI」中 | 未實測 |
| 命令列建置 | 【推論】`xcodebuild -project ... -scheme ...` 可行；`swift build` 僅適用於純 SPM 模組，IMK 應用本體仍需 bundle 結構，建議以 Xcode 專案為主，SPM 負責核心模組 | 未實測 |
| Swift wrapper | vChewing 組織另有 IMKSwift（Swift 6 包裝 InputMethodKit，MIT） | 【已驗證】搜尋結果，<https://gitee.com/vChewing/IMKSwift>（Gitee 鏡像） |

## 簽章／公證／發佈

- 【已驗證】Apple 文件：2019-06-01 之後、以 Developer ID 於 Mac App Store 外散佈的軟體，需經 notarization。來源：<https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution.md>（抓取時僅回傳標題，此條依搜尋摘要）。
- 【推論，一般知識】流程：`codesign --options runtime` 簽章（含巢狀可執行檔）→ `ditto` 打包 → `xcrun notarytool submit --wait` → `xcrun stapler staple`。**本次未驗證 IME 是否有額外要求。**
- 【已驗證，論壇】公證常見問題：巢狀 Mach-O（例如內嵌 Python runtime）未簽章會導致拒絕；有使用者回報 submission 長時間停在 In Progress；另有 status 7000 "Team is not yet configured for notarization" 的案例。來源：Apple Developer Forums 搜尋結果（<https://developer.apple.com/forums/tags/notarization>）。
- 【已驗證，論壇】`spctl --type install` 在 macOS 26.3 對已公證 .pkg 有拒絕回報（<https://developer.apple.com/forums/thread/817887>）。
- **Mac App Store**：
  - 【已驗證，論壇】Apple DTS 工程師回覆 IME 無法透過 Mac App Store 散佈，因 iOS 鍵盤擴充機制不適用於 macOS（<https://developer.apple.com/forums/thread/134115>）。
  - 【已驗證，社群】有開發者的 IMKit 中文輸入法被拒，理由與無使用者介面、背景程式有關，可能涉及 App Review Guideline 2.14／2.15（同上論壇搜尋結果）。
  - 結論：**實務上不可行**，列為「待 Apple 官方政策確認」。
- **App Sandbox**：
  - 【已驗證，社群】vChewing 自 v2.3.0 起啟用沙盒，且可安裝於 `~/Library/Input Methods/`（<https://github.com/vChewing/vChewing-macOS>；ShikiSuen gist）。
  - 【已驗證，論壇】呼叫 `TSMSelectInputSource` 於沙盒 app 中會觸發 sandbox violation，需將相關程式拆到非沙盒 XPC service；此做法與 Mac App Store 不相容（<https://discussions.apple.com/thread/254771321>）。
  - 【推論】若 te.ime 僅對外 Developer ID 發佈，沙盒非必要，但 vChewing 的做法證明可行；建議初期不開沙盒以降低除錯成本，發佈前再評估。
- **Homebrew cask**：【推論】cask 可安裝 .pkg 或 .app；但需 notarized 版本，且 IME 安裝路徑與登入後生效的行為需實測。本次未查證官方 cask 規範。
- **無 Apple Developer 帳號**：
  - 【推論】可用 ad-hoc 簽章（`codesign --sign -`）本機安裝，但在他機執行會遇到 Gatekeeper 阻擋，需使用者手動 `xattr -dr com.apple.quarantine` 或右鍵開啟。
  - 【推論】IMK 元件對未簽章或 ad-hoc 簽章的行為（是否能註冊到輸入來源清單）未實測，**列為風險**。Apple Developer Program 年費為 US$99，屬【推論，未查證】。

## 常見陷阱與解法

### 1. 候選視窗：IMKCandidates vs 自繪
- 【已驗證，社群】私有 API 問題：自繪或控制 window level 常需私有 API（ShikiSuen gist）。
- 【已驗證，社群】每個 `IMKInputController` 應有自己的候選視窗，不應共用；工作階段停用時可能關閉另一個新工作階段的候選視窗（同上）。
- 【推論】建議：先以 `IMKCandidates` 作為基準，確認多螢幕、深色模式、螢幕邊緣定位；若需要注音風格（如 ASUS 類似的字型、註音欄位、符號列），再自繪 `NSPanel`（level 需高於 NSMenu 與 Spotlight）。定位需以 `IMKTextInput` 的 `attributes(forCharacterIndex:lineHeightRectangle:)` 取得游標位置（【推論，未驗證 API 名稱】）。**2026-12-10 補註**：小麥注音（`Source/InputMethodController.swift`，commit `34fad82`）以這個 API 取游標位置，索引是組字區內的 UTF-16 位置、游標在最後時改用前一個字，回傳螢幕座標；它的候選窗與提示框都是自繪的 `NSPanel`（`[.borderless, .nonactivatingPanel]`，層級 `kCGPopUpMenuWindowLevel + 1`）。te.ime 照這個做法自繪，不用 `IMKCandidates`（需求規格的 macOS 平台差異表）。
- 【推論】深色模式需以 `NSAppearance` 處理，IMKCandidates 行為需實測。

### 2. Shift 鍵中英切換（單獨 Shift）
- 【已驗證，社群】目前沒有官方 API 偵測單獨 Shift；開發者靠 NSEvent 分析判斷，但在 `NSMenu`、開啟／儲存對話框等脈絡下會失效（ShikiSuen gist）。
- 【已驗證】Apple 文件：`flagsChanged` 會通知修飾鍵被按下或放開（<https://developer.apple.com/documentation/appkit/nsresponder/flagschanged(with:).md>）。
- 【已驗證，社群】Swift Forums 指出 Shift 在 InputMethodKit 中沒有 keycode，單獨 Shift 偵測較棘手（<https://forums.swift.org/t/how-to-use-shift-key-to-toggle-a-bool-switch-by-parsing-incoming-nsevents/59433>）。
- 【推論】實作策略：在 `handle(_:client:)` 中追蹤 `flagsChanged` 的 Shift 按下時間點；若期間無其他按鍵且放開時無組合，才切換。需處理 Shift+字母大寫的情況。vChewing 以 Shift 切換半形英數模式，代碼註解指出僅 macOS 10.15+ 適用（搜尋摘要）。

### 3. Caps Lock 與「使用 Caps Lock 切換 ABC」
- 【已驗證，社群】Squirrel PR 指出：macOS 在輸入來源切換時會清除 Caps Lock，啟動時看到的 Caps Lock 狀態屬暫態；取消勾選該設定時 Caps Lock 應維持，但另一則留言回報新版 macOS 上即使未勾選仍被清除（<https://github.com/rime/squirrel/pull/1159>）。
- 【已驗證，社群】`NSEvent.modifierFlags` 只反映本 process 的事件流，快取狀態可能與實際鍵盤不同步；啟動時需補 seed（同 Squirrel PR）。
- 【已驗證，社群】ShikiSuen gist 提到內建 Caps Lock 輸入來源切換在部分機器上有約 1 秒延遲，原因不明。
- 【推論】建議：te.ime 不應依賴 Caps Lock 做切換，或至少在文件中明列；Caps Lock 作為英文大寫時應與 macOS 設定一致。

### 4. Secure Input 欄位
- 【推論，一般知識】密碼欄位啟用 Secure Event Input 時，IME 無法接收按鍵，屬 macOS 行為，無法繞過。本次未找到具體來源，**列為待確認**。

### 5. 問題客戶端（Electron、Java、終端機）
- 【已驗證，論壇】macOS 26 Tahoe 社群回報：Control+Space 切換輸入來源會在 100–500 ms 後回退（FB24297598，<https://developer.apple.com/forums/thread/841799>）；Open/Save 對話框中的檔名欄位無法切換輸入來源（<https://discussions.apple.com/thread/256247006>）。以上為使用者回報，**Apple 未確認**。
- 【未驗證】Electron、Java、終端機的 IMK 相容性問題：搜尋未找到具體 issue；建議直接於 Chromium／Electron、JDK、iTerm2／Terminal 的 issue tracker 查詢，並列為實測項目。
- 【已驗證，社群】ShikiSuen gist 提到系統可能傳入 nil NSEvent（例如 Emoji 面板），若使用強制解包會崩潰，需防禦性處理。

### 6. 開發時重新載入
- 【推論】需重新登出登入，或以 `killall <InputMethod process name>` 重啟輸入法程序；安裝路徑變更後常需重新登入。具體指令需實測。
- 【已驗證，社群】Settings 面板在 macOS 10.15 後不再出現於系統設定（同 gist，屬舊回報）。

### 7. 除錯與記錄
- 【推論，一般知識】使用 `os_log`／`Logger`（Unified Logging），以 `log stream --predicate 'subsystem == "..."'` 或 Console.app 檢視。本次未取得 Apple 官方頁面本文，**列為待確認**。
- 【已驗證，社群】ShikiSuen gist 未提供具體除錯指引。

### 8. 記憶體與當機
- 【已驗證，社群】生命週期方法（`activateServer()`、`setValue()`）須快速返回，慢速工作應移出主執行緒（同 gist）。
- 【推論】IME 為常駐 agent，應避免長期記憶體增長，並以 Instruments 驗證。

## 既有開源注音輸入法比較表

| 名稱 | 倉庫 | 語言 | 授權 | 活躍度（存取日） | 架構 | 可借鏡之處 |
| --- | --- | --- | --- | --- | --- | --- |
| vChewing 威注音 | <https://github.com/vChewing/vChewing-macOS>（Gitee 鏡像 <https://gitee.com/vChewing/vChewing-macOS>） | Swift（另有 TypeScript 設定助理） | MulanPSL-2.0；Homa 引擎為 LGPL-3.0+（含 Swift App 例外）；詞庫 MulanPSL-2.0，詞頻資料限非商用 | 高：Gitee 頁面顯示 Last Updated 2026-07-25；GitHub 頁面 680 stars、2,686 commits；Homa 於 2026 年 4 月取代 Megrez | 原生 IMK；LibVanguard SPM 套件（含 Homa、鐵恨注音並擊引擎）；Swift 6.x | 最接近「注音＋英文」完整體驗；沙盒實作、Shift 切換、詞頻學習、候選視窗客製化。**最主要參考對象** |
| McBopomofo 小麥注音 | <https://github.com/openvanilla/McBopomofo>（SourceForge <https://sourceforge.net/app/mcbopomofo/mac/>） | Objective-C／Swift（比例未確認） | MIT | 中高：SourceForge 最後更新 2025-12-28；GitHub 872 stars、2,571 commits；**GitHub 最後 commit 日期未能取得** | 原生 IMK 專案，含 Xcode 專案、Packages、測試；與 Linux 版 fcitx5-mcbopomofo 共享設計理念（MIT，最後 push 2025-12-19） | MIT 授權，程式碼可直接參閱；注音鍵盤對應與候選行為是成熟參考 |
| Squirrel 鼠鬚管 | <https://github.com/rime/squirrel> | 未確認（含 Xcode 專案、librime 子模組、Sparkle） | GPL-3.0 | 未取得日期（654 commits） | librime 核心＋macOS IMK 前端 | 注音需依賴 Rime 方案（如 bopomofo 方案）；對 Caps Lock、modifierFlags 同步的 PR（#1159）有實用討論；GPL 授權限制需注意 |
| libchewing（酷音核心） | <https://github.com/chewing/libchewing>（Codeberg <https://codeberg.org/chewing/libchewing>） | C | 未於本次查證 | Wikipedia 記載 0.10.3 於 2025-08 發佈；MacPorts 仍為 0.5.1 | 核心函式庫，非 macOS 輸入法本體 | 若要重用成熟注音核心可評估；**未找到維護中的 macOS IMK 版本** |
| ChewingOSX（酷音輸入法 macOS 版） | <https://chewingosx.sourceforge.net> | 未確認 | 未確認 | 舊版，最新穩定版 0.5.1 | 從 xcin 移植至 Mac OS X | 歷史參考，不建議作為基礎 |
| vChewing OSX Legacy | <https://gitee.com/vChewing/vChewing-OSX-Legacy> | 未確認 | 未確認 | 舊版（macOS 10.9–12） | 舊架構 | 僅供相容性參考 |

## 風險與尚待確認

1. **版本與建置需求衝突**：McBopomofo 的 Xcode／macOS 需求在不同來源有差異（26+ vs 14.7+）；vChewing 的 Xcode 27／Swift 6.4 要求與 Gitee 頁面的 4.6.1（macOS 12+）描述不一致。**需以各專案最新 README 與 release 為準，並實際在 GitHub Actions 驗證。**
2. **Apple 官方文件未能完整取得**：IMKit 文件、notarization 文件頁面抓取時僅回傳標題；Info.plist 鍵、Shift 偵測、sandbox 細節多來自社群與論壇，需以官方本文再確認。
3. **Shift 單獨偵測**：沒有官方 API，且在部分脈絡失效；需實測。
4. **Caps Lock 行為隨 macOS 版本變化**：社群回報不一致，需在 macOS 15、26 上實測。
5. **macOS 26 Tahoe 輸入來源回報**：Control+Space 回退、Open/Save 對話框等為使用者回報，Apple 未確認，可能影響 te.ime 的切換體驗。
6. **Mac App Store 不可行**：Apple DTS 回覆否定，且沙盒與 TSM API 衝突；發佈路線以 Developer ID + notarization 為主。
7. **無 Developer 帳號的分發**：ad-hoc 簽章的 IME 註冊與 Gatekeeper 行為未實測。
8. **McBopomofo GitHub 最後 commit 日期**未取得，活躍度僅有 SourceForge 的 2025-12-28 為佐證，需確認。
9. **Electron、Java、終端機的相容性**：未找到具體 issue，需實測。
10. **授權衝突**：若 te.ime 想借用 vChewing 的 Homa／詞庫程式碼，需評估 MulanPSL-2.0 與 LGPL 條款及詞頻資料的非商用限制；McBopomofo（MIT）與 Squirrel（GPL-3.0）的授權差異也需在專案決策時考量。

## 參考來源

1. Apple, InputMethodKit 文件首頁，<https://developer.apple.com/documentation/inputmethodkit>（存取日 2026-12-03；抓取僅得標題）
2. Apple, IMKServer，<https://developer.apple.com/documentation/inputmethodkit/imkserver.md>（存取日 2026-12-03；經搜尋摘要）
3. Apple, IMKInputController，<https://developer.apple.com/documentation/inputmethodkit/imkinputcontroller.md>（存取日 2026-12-03；經搜尋摘要）
4. Apple, TN2128（Text Services Manager / Input Methods 舊技術說明），<https://developer.apple.com/library/archive/technotes/tn2005/tn2128.html>（存取日 2026-12-03；搜尋結果）
5. Apple, NSResponder flagsChanged(with:)，<https://developer.apple.com/documentation/appkit/nsresponder/flagschanged(with:).md>（存取日 2026-12-03；搜尋結果）
6. Apple, Notarizing macOS software before distribution，<https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution.md>（存取日 2026-12-03；抓取僅得標題）
7. Apple Developer Forums, How to distribute an Input Method Engine，<https://developer.apple.com/forums/thread/134115>（存取日 2026-12-03；搜尋結果）
8. Apple Developer Forums, Control+Space input source switch reverts (FB24297598)，<https://developer.apple.com/forums/thread/841799>（存取日 2026-12-03；搜尋結果）
9. Apple Developer Forums, spctl --type install rejects notarized .pkg on macOS 26 Tahoe (26.3)，<https://developer.apple.com/forums/thread/817887>（存取日 2026-12-03；搜尋結果）
10. Apple Developer Forums, notarization tag，<https://developer.apple.com/forums/tags/notarization>（存取日 2026-12-03；搜尋結果）
11. Apple Developer Forums, InputMethodKit tag，<https://developer.apple.com/forums/tags/inputmethodkit>（存取日 2026-12-03；搜尋結果）
12. Apple Discussions, macOS input source switch not working in Open/Save dialogs，<https://discussions.apple.com/thread/256247006>（存取日 2026-12-03；搜尋結果）
13. Apple Discussions, macOS 26: Control + Space input switch fails intermittently，<https://discussions.apple.com/thread/256254361>（存取日 2026-12-03；搜尋結果）
14. Apple Discussions, Sandboxed TSMSelectInputSource violation，<https://discussions.apple.com/thread/254771321>（存取日 2026-12-03；搜尋結果）
15. ShikiSuen, "Let's talk about what InputMethodKits needs to improve" gist（最後活動 2024-03-24），<https://gist.github.com/ShikiSuen/73b7a55526c9fadd2da2a16d94ec5b49>（存取日 2026-12-03；抓取）
16. rime/squirrel PR #1159（Caps Lock / modifierFlags 討論），<https://github.com/rime/squirrel/pull/1159>（存取日 2026-12-03；搜尋結果）
17. Swift Forums, Shift key toggle from NSEvent，<https://forums.swift.org/t/how-to-use-shift-key-to-toggle-a-bool-switch-by-parsing-incoming-nsevents/59433>（存取日 2026-12-03；搜尋結果）
18. vChewing-macOS GitHub，<https://github.com/vChewing/vChewing-macOS>（存取日 2026-12-03；抓取）
19. vChewing-macOS Gitee 鏡像與 releases，<https://gitee.com/vChewing/vChewing-macOS/releases>（存取日 2026-12-03；搜尋結果）
20. vChewing IMKSwift（Gitee），<https://gitee.com/vChewing/IMKSwift>（存取日 2026-12-03；搜尋結果）
21. openvanilla/McBopomofo GitHub，<https://github.com/openvanilla/McBopomofo>（存取日 2026-12-03；抓取）
22. McBopomofo SourceForge，<https://sourceforge.net/app/mcbopomofo/mac/>（存取日 2026-12-03；搜尋結果）
23. rime/squirrel GitHub，<https://github.com/rime/squirrel>（存取日 2026-12-03；抓取）
24. chewing/libchewing，<https://github.com/chewing/libchewing>（存取日 2026-12-03；搜尋結果）
25. MacPorts libchewing，<https://ports.macports.org/port/libchewing/>（存取日 2026-12-03；搜尋結果）
26. ChewingOSX（SourceForge），<https://chewingosx.sourceforge.net>（存取日 2026-12-03；搜尋結果）
27. Wikipedia, Chewing (input method)，<https://en.wikipedia.org/wiki/Chewing_(input_method)>（存取日 2026-12-03；搜尋結果）
28. Apple Developer Forums, Gatekeeper / code signing 相關討論，<https://developer.apple.com/forums/tags/gatekeeper>（存取日 2026-12-03；搜尋結果）

## 附註

- 本報告所有「已驗證」標記均指向上述來源；多數 Apple 官方頁面在抓取時僅回傳標題，相關內容改以搜尋摘要與論壇佐證，屬較弱證據，已標註。
- 未進行任何實機測試、未建置任何程式、未修改任何遠端資源。
