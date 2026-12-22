# te.ime 研究報告：進階功能的現有做法——簡繁輸出、emoji、聯想詞、使用者詞庫、候選窗字型與 DPI、自動更新、當機處理

- 研究範圍：維護者在 2026-12-06 進度檢查後列入待辦的七項功能，現有輸入法（小麥注音、威注音、新酷音／libchewing、Rime 的鼠鬚管與小狼毫、PIME、Fcitx5、IBus、微軟注音、Gboard）怎麼做、用什麼資料、授權為何；對照 te.ime 的架構提出建議
- 研究日期：2026-12-06（所有來源的存取日皆為 2026-12-06）
- 研究性質：三個 Claude Haiku 子代理分別查「簡繁、emoji、聯想詞」「使用者詞庫、候選窗字型與 DPI」「自動更新、當機處理」並讀原文；主代理以 `gh api` 唯讀核對小麥注音的資料目錄與聯想詞推導程式（MIT），並讀 te.ime 自己的程式確認現況。只看設計，沒有複製程式碼；新酷音、Fcitx5 中文附加元件、威注音部分引擎是 GPL／LGPL，只能參考設計。
- 可信度：【已驗證】查證者實際讀到原文（網頁、README、原始碼或 `gh api` 回應）；【已驗證，社群】讀到第三方的 issue、bug 或論壇描述，沒有自行重現；【搜尋摘要】只讀到搜尋結果摘要或二手鏡像；【推論】由已驗證事實推出的判斷；【未查到】找不到、抓取失敗或沒有查
- 本研究不是法律意見；資料授權以 [data-sources](../data-sources.md) 的審查為準。這裡的建議都還不是決定，實作前各自開 ADR。

## 結論

1. **七項都能照 te.ime 現有的分工做**：簡繁輸出、emoji、聯想詞、使用者詞庫是輸入行為，放在 `te-core`；候選窗字型與 DPI 是畫面，放在各前端；自動更新與當機處理是發佈與執行期政策，要先寫成 ADR。【推論】
2. **聯想詞不需要新的資料來源**：小麥注音的聯想詞是從它自己的詞庫推導（取詞的前綴，排除標點、emoji 與非文字字元，每個前綴最多 60 筆）。te.ime 已經嵌入同一份資料（[ADR-0013](../adr/0013-builtin-dictionary.md)），可以用同樣的方式從內建詞庫推導。【已驗證】（推導方式）／【推論】（te.ime 可沿用）
3. **簡繁輸出與 emoji 的資料授權還沒確認**：OpenCC 的程式是 Apache-2.0，但台灣用語對照（TWPhrases）等字典檔的來源沒查到；emoji 的關鍵字可用 Unicode CLDR（Unicode License v3），要另寫 ADR 確認與 Apache-2.0 一起散布的方式。兩者進 repo 前都要在 data-sources 登記。【已驗證】（授權條文）／【未查到】（OpenCC 字典來源）
4. **使用者詞庫最大的風險在 Windows**：Windows 前端是載入到每個 app 的 DLL，會有很多行程同時想寫同一份使用者詞庫；macOS、IBus、Fcitx5 都只有一個行程。Rime 的「每台機器一份快照、同步時合併」和小麥注音的「純文字、用編輯器改、重新載入」是兩個可以參考的設計。【已驗證】（兩者的做法）／【推論】（te.ime 的風險）
5. **自動更新和「初版完全不連網」衝突**（[需求](../planning/requirements.md)「隱私」列）。建議初版不做更新檢查，交給 winget、Homebrew cask 與發行版套件；之後若要提醒更新，只能是預設關閉、在 IME 以外的獨立行程、只問版本號。微軟的 IME 需求頁也要求需要連網的工作由另一個桌面行程做。【已驗證】（微軟需求）／【推論】（建議）
6. **當機處理的現況不錯，缺的是政策**：Windows 前端的 release 設定是 `panic = "unwind"`，COM 方法由 `com::guard` 以 `catch_unwind` 轉成錯誤（`Cargo.toml`、`frontends/windows/src/com.rs`）。但存取違規等硬體例外不會被 `catch_unwind` 攔下，會讓宿主 app 當掉；Fcitx5 addon 在 daemon 行程裡，當掉會拖垮整個 Fcitx5。崩潰紀錄只留本機、使用者資料原子寫入與壞檔備份、連續失敗後停用，都還沒有設計。【已驗證】（te.ime 現況）／【推論】（風險與建議）

## 一、簡繁輸出切換

| 輸入法 | 做法 | 可信度 |
| --- | --- | --- |
| Fcitx5（`fcitx5-module-chttrans`，屬 fcitx5-chinese-addons） | 輸出端過濾，不改詞庫；Debian 套件依賴 `libopencc`。Fcitx 4 的舊說明寫有內建字對字表與 OpenCC 兩種，切換熱鍵 Ctrl+Shift+F；Fcitx5 目前的熱鍵沒查 | 【已驗證】（套件依賴、舊說明）／【未查到】（Fcitx5 熱鍵） |
| Rime（librime，BSD-3-Clause） | README 列出「經由 OpenCC 轉換」；轉換是輸出階段的濾鏡 | 【已驗證】（README）／【推論】（濾鏡位置） |
| OpenCC（程式 Apache-2.0） | 查表轉換，詞組表先於單字表比對；設定檔有 `s2t`、`t2s`、`s2tw`、`tw2s`、`s2twp`、`tw2sp` 等，`tw*p` 會加入台灣用語與異體字表 | 【已驗證】（程式授權與設定）／【未查到】（TWPhrases 等字典檔的原始來源） |
| 威注音（程式與詞庫 MulanPSL-2.0，部分引擎 LGPL-3.0+） | 簡體與繁體詞庫分開維護，不用 OpenCC 轉換；字頻資料註明為 NAER 非商業授權（data-sources 已列為禁止） | 【已驗證】（README） |
| 新酷音（LGPL-2.1+） | 定位為繁體輸入法，README 沒有簡繁輸出 | 【已驗證】（README） |
| 小麥注音、微軟注音、Gboard、macOS 內建注音 | 沒查到簡繁輸出的說明 | 【未查到】 |

te.ime 的建議：

- 放在 `te-core` 的送出端：送出文字與候選顯示都經過同一個轉換，切換由核心處理（之後的設定或快捷鍵），前端不判斷。【推論】
- 預設只輸出繁體；簡體輸出是 P2 等級的選項。【推論】
- 資料二選一，都要先在 data-sources 登記：OpenCC 字典（先查清 TWPhrases 等檔的來源）；或只做字對字、以 Unicode Unihan 的 `kSimplifiedVariant`／`kTraditionalVariant` 自建（Unicode-3.0，data-sources 已有 Unihan 的候選登記，但目前只當交叉核對）。【推論】
- 不參考 Fcitx5 chttrans 的程式（LGPL）。

## 二、emoji 輸入

| 輸入法 | 做法 | 可信度 |
| --- | --- | --- |
| 小麥注音（Fcitx5 版使用手冊） | 沒有獨立的 emoji 面板；某些讀音的候選裡直接出現 emoji；另有 `` ` `` 叫出的符號表 | 【已驗證】 |
| 小麥注音的資料 | 聯想詞推導程式把分數不高於 −8 的項目當成「emoji 或其他符號」排除，表示 emoji 以低分混在詞庫的同一個格式裡；`Source/Data/` 另有 `Symbols.txt`、`BPMFPunctuations.txt`、`Macros.txt` 等檔（ADR-0010 決策 2 留待之後審查，還沒進 repo）。te.ime 目前的 `data/mcbopomofo/` 三個檔沒有 emoji | 【已驗證】（程式、目錄、本機掃描）／【推論】（emoji 來自哪個檔沒查） |
| Fcitx5 拼音 | `emoji.txt` 標示衍生自 Unicode CLDR 並經修改；外層專案是 LGPL-2.1+，但資料仍受 Unicode 授權約束 | 【已驗證】（README） |
| Unicode CLDR | 有 `zh_Hant` 的 emoji 註解；Unicode 的資料檔適用 Unicode License v3：可自由使用、修改、散布，須保留版權與授權聲明，不得用版權人名稱宣傳 | 【已驗證】（授權條文）／【推論】（與 Apache-2.0 一起散布沒有衝突，需 ADR 確認） |
| Windows（Win+.）、macOS 表情符號面板、Gboard | 作業系統本身就有 emoji 面板；Gboard 注音的 emoji 候選沒查 | 【推論】（系統面板存在）／【未查到】（細節） |

te.ime 的建議：

- 以候選的方式提供（打「笑」的讀音，候選裡有 😀），和小麥注音一致；查表與排序在核心，前端只顯示候選。系統已經有 emoji 面板，te.ime 不必再做獨立面板。【推論】
- 資料：先審小麥注音 `Symbols.txt` 等檔（同一個 MIT repo），或以 CLDR `zh_Hant` 註解自建「關鍵字 → emoji」表；後者要在 `NOTICE` 加 Unicode License v3 聲明並寫 ADR。【推論】
- 和 F-09 符號選單一起設計（M4）。

## 三、聯想詞

| 輸入法 | 做法 | 可信度 |
| --- | --- | --- |
| 小麥注音（Fcitx5 版使用手冊） | 選單裡可開關。傳統注音模式：打完一個字後，在選字窗按 Shift＋數字選聯想詞；自動選字模式：Shift＋Enter 叫出聯想詞，Enter 放進組字區 | 【已驗證】 |
| 小麥注音的資料 | `Source/Data/bin_legacy/derive_associated_phrases.py`（MIT）從排序後的詞庫推導：每個詞拆成「字-讀音」序列，只收兩字以上、全部是 Unicode `Lo` 類字元的詞，排除標點與分數不高於 −8 的 emoji／符號，每個前綴最多 60 筆；引擎是 `AssociatedPhrasesV2`。目前的建置流程是否仍用這支 legacy 程式沒查 | 【已驗證】（程式內容）／【未查到】（目前流程） |
| 威注音 | 有「關聯詞語」，可自訂；觸發鍵沒查到 | 【已驗證】（README）／【未查到】（按鍵） |
| 新酷音 | 沒有預測式聯想詞；有存詞（Ctrl+2／3／4）與長詞優先的候選 | 【已驗證】（README） |
| 微軟注音 | 聯想詞以 Shift＋數字選擇 | 【搜尋摘要】 |

te.ime 的建議：

- 從內建詞庫推導，不需要新的資料來源：送出後，以剛送出的字（或詞的最後一字）為前綴，列出內建詞庫裡以它開頭的詞，依 unigram 分數排序。推導可以在 `te-data` 的 build script 做，或在執行時查詞庫。【推論】
- 預設關閉、可在設定開啟；和需求的「下一字建議」（灰框，M3）一起設計，避免兩種預測同時出現。【推論】
- 觸發鍵：Shift＋Enter、Shift＋數字不會誤觸單按 Shift，因為核心規則是「Shift 按著時按過任何鍵就不算單按」（[ADR-0003](../adr/0003-smart-and-english-modes.md)）；仍要先寫 golden 測試。【推論】

## 四、使用者詞庫的編輯與匯出

| 輸入法 | 儲存 | 編輯與匯出 | 可信度 |
| --- | --- | --- | --- |
| 小麥注音（Fcitx5 版） | 純文字 UTF-8，每行「詞 讀音」，讀音以連字號分隔；另有排除詞檔，用來關掉內建詞 | 選單「編輯使用者詞彙」以文字編輯器開啟（可指定程式），改完選「重新載入」；匯出就是複製檔案 | 【已驗證】 |
| Rime | 文字格式的 userdb（tab 分隔，每列有次數與邏輯時鐘），檔頭記資料庫類型、使用者 ID、版本 | 同步目錄裡每台機器寫自己的快照，同步時合併所有快照（時鐘較舊的衰減、負數次數代表已刪除）；`rime_dict_manager` 匯出與還原，官方要求操作前先關閉輸入法，因為字典檔是獨占開啟 | 【已驗證】（原始碼與官方說明） |
| 新酷音 | SQLite | 另有 chewing-editor（GPL-2.0+，只能參考設計）；匯入匯出格式沒查 | 【搜尋摘要】 |
| 威注音 | 有使用者片語編輯器與自訂資料路徑 | 格式與同步沒查到 | 【搜尋摘要】 |
| 微軟新注音（舊版） | — | 可匯出匯入學習紀錄，使用者自訂詞可從文字檔匯入 | 【搜尋摘要】（舊版文件的二手鏡像） |
| Gboard | — | 個人字典可匯出成 zip | 【搜尋摘要】 |

te.ime 的建議：

- 格式與學習邏輯在 `te-core`：純文字、每行一筆、有檔頭（格式版本），壞的列略過並記錄行號（不記內容），一列壞掉不讓整份失效。【推論】
- Windows 的多行程寫入要先在 ADR 決定：每個行程各寫自己的 append-only 紀錄、載入時合併，整理（compaction）只在持有具名 mutex 時做；或指定單一寫入者。寫檔一律「寫暫存檔再改名」，保留 `.bak`。【推論】
- 編輯與匯出的最小版本照小麥注音：用編輯器開啟文字檔，偵測檔案時間自動重新載入；匯出就是同一個格式。圖形編輯器與匯入微軟注音（F-11）之後再做。【推論】
- 跨機器同步照 Rime 的「同步目錄＋每機一份＋合併」，不做雲端服務（初版不連網）。【推論】

## 五、候選窗字型大小與高 DPI

| 平台 | 誰決定字型與 DPI | 可信度 |
| --- | --- | --- |
| Windows | 畫候選窗的一方。Microsoft 的高 DPI 文件：per-monitor v2 的視窗收到 `WM_DPICHANGED`、要用 `GetDpiForWindow` 重算字型與尺寸、用訊息提供的建議矩形；行程的 DPI 感知在初始化後不能改，跨行程把視窗掛到 DPI 感知不同的父視窗會出問題 | 【已驗證】 |
| 小狼毫（Rime Windows） | `weasel.yaml` 的 `style` 設定字型與字級（可用逗號列出備用字型）、行距、邊距、圓角、深色配色（Windows 10 1809 起） | 【已驗證】（官方 wiki） |
| 小狼毫的 DPI 問題 | 有 issue 回報調整 DPI 後部分軟體的候選窗變空白 | 【搜尋摘要】 |
| IBus（GNOME） | 候選窗由 gnome-shell 畫，`ibus-setup` 的自訂字型在 GNOME 不生效；引擎只能提供文字與標號 | 【已驗證，社群】（gnome-shell issue） |
| Fcitx5 | classic UI 的主題與字型設定 | 【未查到】（說明頁抓取失敗） |
| macOS | `IMKCandidates` 或自繪 `NSPanel`；小麥注音、威注音的做法沒查。**2026-12-10 補註**：小麥注音的候選窗是自繪 `NSPanel`（`Packages/CandidateKit`，commit `34fad82`）；威注音仍沒查 | 【未查到】；小麥注音【已驗證，原始碼】 |
| te.ime 現況 | Windows 讀音提示框已用 `GetDpiForWindow`（`frontends/windows/src/hint.rs`）；四個前端都還沒有候選窗 | 【已驗證】 |

te.ime 的建議：

- 字型、字級、主題是前端設定，不放核心；核心只提供候選文字、標號、高亮與頁碼（C ABI 已有）。【推論】
- Windows：沿用讀音提示框的做法，候選窗是自己的頂層 popup、不掛在宿主視窗下；字級以 pt 存，依 `GetDpiForWindow` 換算，`WM_DPICHANGED` 時重建字型與版面。宿主行程的 DPI 感知各不相同，要在 100%、150%、混合 DPI 的多螢幕上實機確認。【推論】
- 系統的「文字大小」無障礙設定與深色模式要另外讀取並套用（沒查到官方做法）。【未查到】
- IBus、Fcitx5：字型以桌面或面板設定為準，引擎不寫死字型，文件說明「字型由面板決定」。【推論】
- macOS：自繪候選窗時字型與 Retina 由 AppKit 處理，要在 Mac 實機確認（ISSUE-0008 的 Mac）。【推論】

## 六、自動更新政策

| 輸入法 | 做法 | 可信度 |
| --- | --- | --- |
| 小麥注音 | README 只寫重新執行安裝流程，沒有更新檢查或網路存取的說明 | 【已驗證】（README）／【未查到】（程式裡是否有檢查） |
| 威注音 | repo 有獨立的自動更新模組 | 【搜尋摘要】（鏡像） |
| 鼠鬚管（Rime macOS） | README 致謝 Sparkle | 【已驗證】 |
| 小狼毫（Rime Windows） | 使用 WinSparkle | 【搜尋摘要】 |
| Sparkle | 更新以 EdDSA（ed25519）簽章，公鑰放在 `Info.plist`；建議 Developer ID 簽章與公證；可要求 feed 也簽章 | 【已驗證】 |
| PIME | 以安裝程式安裝，沒有自動更新 | 【已驗證】（README） |
| 新酷音 Windows 版 | 從原始碼建安裝程式；隱私說明寫除非使用者或安裝程式明確要求，不傳資料到網路 | 【已驗證】（README） |
| Fcitx5、IBus 引擎 | 由發行版套件管理員更新 | 【推論】 |
| Microsoft 的 IME 需求 | 每個 app 啟動時載入 IME DLL；在 app container 裡的 IME 受該 app 權限限制，需要連網（例如更新詞庫）的工作應由另一個桌面行程做；IME DLL 要有數位簽章 | 【已驗證】 |
| 取代載入中的 DLL | `MoveFileEx` 加 `MOVEFILE_DELAY_UNTIL_REBOOT` 在開機時取代，需要系統管理員權限。te.ime 的 `install.ps1` 目前是先複製成 `.new` 再換名，並列出仍載入舊 DLL 的 app | 【已驗證】（文件、te.ime 程式） |

te.ime 的建議：

- 初版不做任何更新檢查，IME 本身永遠不連網；更新管道是 winget、Homebrew cask、`.deb`／AUR／PPA，以及手動下載簽章過的安裝程式。【推論】
- 之後若要提醒更新，寫 ADR 修改需求的隱私條文：預設關閉、使用者明確開啟、在設定程式等獨立行程裡做、只取版本號、不送任何識別資料；macOS 若用 Sparkle，自動檢查預設關閉、驗 EdDSA 簽章。【推論】
- 安裝與更新由安裝程式（系統管理員）做，IME 不覆寫自己；Windows 換不掉時以延遲取代並提示登出或重開機。【推論】

### 補充：自動安裝的限制（2026-12-23，主代理查證，供 [ADR-0051](../adr/0051-automatic-updates.md) 使用）

| 項目 | 查到的事實 | 可信度 |
| --- | --- | --- |
| Sparkle 更新 `.pkg` | 每次都要輸入系統管理員密碼，不能無人值守安裝；套件必須以 EdDSA 簽章，並建議 feed 也簽章以防降版（<https://sparkle-project.org/documentation/package-updates/>） | 【已驗證】 |
| 鼠鬚管 | `Info.plist` 開啟 `SUEnableAutomaticChecks`，並有 `SUFeedURL` 與 `SUPublicEDKey`（<https://github.com/rime/squirrel/blob/master/resources/Info.plist>） | 【已驗證】 |
| 小麥注音 | `AppDelegate.swift` 有自動檢查更新的設定與下次檢查的時間，找到新版時提供網站連結（<https://github.com/openvanilla/McBopomofo/blob/master/Source/AppDelegate.swift>）；更正上表的「未查到」 | 【已驗證】 |
| 威注音 | 自己的更新模組 `UpdateSputnik`（<https://github.com/vChewing/vChewing-macOS/tree/main/Packages/vChewing_UpdateSputnik>） | 【已驗證】 |
| SignPath Foundation | 開源專案免費簽章，憑證上的發行者是 SignPath Foundation。條件：OSI 認可的授權、沒有專有元件、持續維護、已經發佈過、成員使用多重驗證、每次簽章由指定的人核准、首頁寫出簽章政策（<https://signpath.org/terms>） | 【已驗證】（條件）／【搜尋摘要】（發行者名稱） |
| Microsoft Artifact Signing | 公開信任的憑證，個人開發者只限美國與加拿大；組織的適用國家清單沒有台灣（<https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart>） | 【已驗證】 |
| 華碩智慧輸入法（Store 版 1.1.13） | 套件的 manifest 沒有輸入法用的 extension，文字服務的 DLL 在 `Program Files`、登錄在 HKLM | 【已驗證】（本機） |
| Ubuntu 的 `unattended-upgrades` | 預設只處理 Ubuntu 自己的套件庫，第三方來源要另外加進允許清單（<https://documentation.ubuntu.com/server/how-to/software/automatic-updates>） | 【搜尋摘要】 |
| macOS 的「App 管理」權限 | 背景程式替換 `~/Library/Input Methods` 裡的輸入法時會不會跳出提示 | 【未查到】 |

## 七、當機處理政策

| 平台 | 已知行為 | 可信度 |
| --- | --- | --- |
| Windows TSF | IME DLL 在每個 app 的行程裡，IME 當掉就是 app 當掉；社群有多筆 Firefox 因 TSF 相關當機的回報。Windows 是否會停用反覆當機的 TIP 沒查到 | 【已驗證】（行程內載入）／【已驗證，社群】（案例）／【未查到】（自動停用） |
| macOS IMK | 輸入法是獨立行程；當掉後是否自動重啟沒查到 | 【推論】／【未查到】 |
| IBus | 引擎是獨立行程；ibus 的 client 端會在與 daemon 斷線後重連；引擎當掉後 daemon 是否重啟它沒查到 | 【已驗證】（client 重連的原始碼）／【未查到】（引擎重啟） |
| Fcitx5 | addon 以 plugin 載入 daemon 行程，當掉會拖垮整個 Fcitx5 | 【推論】 |
| PIME | 後端在另一個行程，由啟動程式管理，有記錄檔選項 | 【已驗證】（README）／【推論】（隔離效果） |
| te.ime 現況 | release 的 Windows 設定 `panic = "unwind"`，COM 方法以 `com::guard`（`catch_unwind`）把 panic 轉成錯誤；詞庫壞掉時記錯誤並改為顯示注音（ADR-0013）；log 只寫本機且不含輸入內容（ADR-0005） | 【已驗證】 |

te.ime 的建議：

- 寫一份 ADR 把現有做法列成政策：所有 COM 與 C ABI 進入點不讓 panic 穿過邊界；`unsafe` 與 Win32 呼叫維持最小範圍（硬體例外無法以 `catch_unwind` 攔下，只能靠不出錯）。【推論】
- 崩潰資訊只留本機：Windows Error Reporting 的本機 dump、macOS 的 DiagnosticReports、各平台 log；不做線上上傳（要做就另開 ADR，且必須選擇加入）。WER 本機 dump 的設定方式沒查到官方頁面。【推論】／【未查到】
- 使用者資料（使用者詞庫、學習紀錄、設定）一律原子寫入；載入失敗時把壞檔改名成 `.bak`、以空資料啟動並記 log（不含內容）。【推論】
- 連續失敗後的安全模式（例如短時間內初始化失敗多次就只做直通、顯示提示），計數只存次數與時間；要不要做等使用者詞庫出現後再評估。【推論】

## 尚待確認

- OpenCC 字典檔（TWPhrases、TWVariants）的原始來源與授權。
- 小麥注音的 emoji 來自 `Symbols.txt` 或其他檔；`Symbols.txt`、`BPMFPunctuations.txt` 的內容與能否沿用（ADR-0010 決策 2 的後續審查）。
- 小麥注音目前的聯想詞建置流程是否仍是 `bin_legacy` 的推導程式。
- CLDR 註解與 Apache-2.0 一起散布的方式（ADR）。
- 微軟注音、Gboard、macOS 內建注音的簡繁、emoji、聯想詞行為（華碩比對時可一併看，ISSUE-0003）。
- 新酷音、威注音的使用者詞庫格式與並行寫入做法。
- TSF 的 UI-less 模式與 `ITfCandidateListUIElement` 對候選窗繪製責任的影響；Fcitx5 classic UI 的字型設定；macOS 候選窗的實作。
- Windows 是否停用反覆當機的 TIP；IMK、IBus 對引擎當掉的處理；WER 本機 dump 的官方說明。

## 來源

存取日皆為 2026-12-06。

- 小麥注音：<https://github.com/openvanilla/McBopomofo>（README、LICENSE、`Source/Data/` 目錄與 `bin_legacy/derive_associated_phrases.py`，以 `gh api` 讀取）；Fcitx5 版使用手冊 <https://github.com/openvanilla/fcitx5-mcbopomofo/wiki/%E4%BD%BF%E7%94%A8%E6%89%8B%E5%86%8A>
- 威注音：<https://github.com/vChewing/vChewing-macOS>；<https://gitee.com/vChewing/vChewing-macOS/releases>
- 新酷音：<https://github.com/chewing/libchewing>；<https://github.com/chewing/windows-chewing-tsf>；<https://github.com/chewing/chewing-editor>
- Rime：<https://github.com/rime/librime>（含 `src/rime/dict/user_db.cc`）；<https://github.com/rime/home/wiki/UserGuide>；<https://github.com/rime/squirrel>；<https://github.com/rime/weasel>；小狼毫定製說明 <https://github.com/rime/weasel/wiki/Weasel-%E5%AE%9A%E5%88%B6%E5%8C%96>
- OpenCC：<https://github.com/BYVoid/OpenCC>；<https://github.com/nk2028/opencc-data>
- Fcitx：<https://packages-picconi.debian.org/forky/fcitx5-module-chttrans>；<https://fcitx-im.org/wiki/Chttrans>；<https://github.com/fcitx/fcitx5-chinese-addons>
- IBus：<https://github.com/ibus/ibus>（`src/ibusbus.c`）；<https://gitlab.gnome.org/GNOME/gnome-shell/-/issues/7230>
- PIME：<https://github.com/EasyIME/PIME>
- Unicode：<https://www.unicode.org/terms_of_use.html>；<https://www.unicode.org/license.txt>；<https://www.unicode.org/cldr/charts/48/annotations/>
- Microsoft：IME 需求 <https://learn.microsoft.com/en-us/windows/apps/develop/input/input-method-editor-requirements>；TSF 安全性 <https://learn.microsoft.com/en-us/windows/win32/tsf/tsf-security-information>；`MoveFileEx` <https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexa>；高 DPI <https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows>
- Sparkle：<https://sparkle-project.org/documentation/>
- Firefox TSF 當機回報（社群）：<https://bugzilla.mozilla.org/show_bug.cgi?id=1892600>
