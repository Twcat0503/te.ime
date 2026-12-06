# te.ime 研究報告：Windows 注音輸入法的基礎功能與開源參考實作

- 研究範圍：維護者在 Windows 實機測試 te.ime 的結果；三個開源 Windows 輸入法（Microsoft SampleIME、新酷音 windows-chewing-tsf、PIME）的元件與做法；微軟注音、新酷音、小麥注音公開的功能說明；Microsoft Learn 的 TSF 文件；2026-12-06 補充：語言列按鈕的樣式與點擊行為、Microsoft 的 IME 需求頁、一則第三方 PR
- 研究日期：2026-12-05（原有各節的存取日皆為 2026-12-05）；2026-12-06 在「尚待確認」之後補充一節，該節來源的存取日為 2026-12-06
- 研究性質：原始碼由主代理以 `gh` 唯讀下載到暫存目錄閱讀，只看設計，沒有複製程式碼（新酷音為 GPL-3.0、PIME 前端為 LGPL，只能參考設計）；Microsoft Learn 與三個輸入法的功能說明頁由子代理抓取摘要，主代理核對
- 可信度：【已驗證，原始碼】讀到程式碼；【已驗證，文件】讀到官方頁面（抓取摘要）；【已驗證，實測】維護者或主代理實際執行；【推論】由程式碼或文件推得；【未確認】沒有找到資料；【已驗證，社群】讀到第三方的 issue 或 PR 描述，沒有自行重現（2026-12-06 補充使用）

## 摘要

1. 維護者實測的結論是「完全無法日常使用」。原因有三層：Windows 前端缺 UI 元件（讀音提示框、組字底線、模式圖示與托盤選單、切換通知、圖示）；核心沒有詞庫轉換與候選（M2），所以不會出現中文字也沒有選字；沒有設定機制（M4）。第二、三層與平台無關，其他平台實測時也會一樣。【已驗證，實測】（症狀）／【已驗證，原始碼】（原因）／【推論】（其他平台）
2. 三個參考實作的元件組成幾乎相同：按鍵過濾、顯示屬性 provider、自繪候選窗（同時是 TSF UI element）、通知窗、語言列按鈕（含 `GUID_LBI_INPUTMODE` 工作列模式圖示）、DLL 資源裡的圖示、輸入法開關 compartment、獨立的設定介面。te.ime 的 Windows 前端目前一個都沒有。【已驗證，原始碼】
3. 註冊的類別不足：SampleIME 登記 8 個、新酷音 7 個，te.ime 只有 3 個。缺 `GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER`、`GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT`、`GUID_TFCAT_TIPCAP_UIELEMENTENABLED`、`GUID_TFCAT_TIPCAP_COMLESS`。新酷音安裝時呼叫 `InstallLayoutOrTip` 直接加入使用者的鍵盤清單，te.ime 要使用者自己新增。【已驗證，原始碼】
4. 按鍵過濾不足：兩個參考實作在輸入法關閉（`GUID_COMPARTMENT_KEYBOARD_OPENCLOSE`）、鍵盤停用（`GUID_COMPARTMENT_KEYBOARD_DISABLED`）、空 context（`GUID_COMPARTMENT_EMPTYCONTEXT`）、唯讀文件時都不攔截按鍵；te.ime 全部攔截。【已驗證，原始碼】
5. 單按 Shift 的做法和新酷音相同：在 `OnTestKeyDown` 記下 Shift 按下，在 `OnTestKeyUp` 判斷並切換，放開事件一律回答「不處理」。這支持 ISSUE-0010 的假設「按鍵 sink 會收到修飾鍵」。SampleIME 則是用 preserved key 註冊 Shift。實機上有沒有真的切換，因為沒有模式指示，維護者無法判斷。【已驗證，原始碼】／【未確認】（實機）
6. 「好用的注音／英文輸入法」的基礎功能整理在下方清單。日常使用最少需要：看得到注音、組字有底線、自動選字、候選窗、組字區游標編輯、中英切換與模式顯示、中文標點。te.ime 在 Windows 上只有鍵位與組字骨架。【已驗證，文件】／【已驗證，原始碼】
7. 自動選字需要詞庫，但 [data-sources](../data-sources.md) 的「已採用」目前是空的；常見的開源注音詞庫（libchewing-data、McBopomofo、vChewing）都已列為禁止或授權未確認。M2 的第一步是決定授權乾淨的詞庫來源。【已驗證，文件】

## 實測症狀與原因

維護者 2026-12-05 在 Windows 11 安裝後實測（[ISSUE-0010](../issues/0010-windows-frontend-hands-on.md)）。原因欄由主代理對照 te.ime 原始碼判斷。

| 症狀 | 原因 | 層級 | 證據 |
| --- | --- | --- | --- |
| 打字時看不到注音，只看到英文字母 | 照華碩的規格，未完成的讀音在組字區顯示原始按鍵（`su`），注音（`ㄋㄧ`）由 `Engine::reading()` 提供給讀音提示框；Windows 前端的 `render` 只處理送出文字與組字區，沒有讀取 `reading()`，也沒有提示框 | Windows 前端 | `frontends/windows/src/tip.rs` 的 `render`；`core/te-core/src/engine.rs` 的 `preedit`／`reading`；[需求](../planning/requirements.md)「組字區顯示」列 |
| 沒有繁體中文字、沒有選字，Enter 送出的是注音 | 核心還是骨架：聲調鍵完成的讀音以注音留在組字區，Enter 照原樣送出；沒有詞庫、轉換與候選 | 核心（M2） | `engine.rs` 的 `Engine` 文件註解（Skeleton stage）；[roadmap](../planning/roadmap.md) M2 |
| 組字和一般文字看起來一樣，沒有互動感 | 沒有顯示屬性 provider，很多 app 不會替組字加底線；也沒有提示框與候選窗 | Windows 前端 | `register.rs` 只登記 3 個類別；`tip.rs` 沒有實作 `ITfDisplayAttributeProvider` |
| 看不到目前是中文還是英文，無法確定有沒有切換 | 核心會切換模式（有單元與 golden 測試），但前端沒有工作列模式圖示（`GUID_LBI_INPUTMODE`），也沒有切換時的通知 | Windows 前端 | `tip.rs` 沒有語言列按鈕 |
| 點托盤圖示沒有反應、沒有選單 | 托盤上的模式圖示與右鍵選單都來自輸入法自己提供的語言列按鈕；te.ime 沒有提供 | Windows 前端 | 同上；新酷音的右鍵選單由按鈕的 `OnClick` 呼叫 `TrackPopupMenu` |
| 沒有中／英圖示 | DLL 沒有圖示資源，`RegisterProfile` 的圖示索引指向不存在的資源 | Windows 前端 | `register.rs`；`frontends/windows` 沒有 `.rc` |
| 無法設定任何東西 | 沒有設定的儲存與介面（F-15，M4）；核心有設定 API（左右 Shift、Shift 門檻、Caps Lock），前端沒有接 | 前端與核心（M4） | `engine.rs` 的 `set_*`；[需求](../planning/requirements.md) F-15 |

「要按 Enter 才出現注音」與程式碼的預期有一點出入：照程式碼，按下聲調鍵（例如 `su3`）時組字區就會從 `su` 變成 `ㄋㄧˇ`，不需要 Enter。可能是測試時沒有按聲調鍵（`su` 加 Enter 會送出 `su`），也可能是某些 app 沒有顯示組字更新。補上顯示屬性與提示框後要重測。【未確認】

## 參考實作

| 實作 | 授權 | 語言與架構 | 版本 | 可參考的部分 |
| --- | --- | --- | --- | --- |
| Microsoft SampleIME（Windows-classic-samples `Samples/IME/cpp/SampleIME`） | MIT（repo 根目錄；該目錄沒有另外的授權檔） | C++，行程內 DLL，詞庫為表格檔 | `434f600`（2026-09-03） | 官方範例：註冊類別、按鍵過濾、preserved key、compartment、語言列、顯示屬性、候選窗與 UI element |
| 新酷音 windows-chewing-tsf | GPL-3.0-or-later（只參考設計） | Rust + windows-rs，行程內 DLL，引擎為 libchewing；開發已移到 Codeberg，GitHub 為鏡像 | `e7b2e8e`（2026-12-04） | 與 te.ime 同語言同框架的注音輸入法：Shift 切換、語言列四個按鈕、通知窗、候選窗（Direct2D／DirectWrite）、設定程式、圖示資源 |
| PIME | 前端 LGPL-2.0，其他部分各自授權（只參考設計） | C++ TSF 前端 + 啟動器 + Python／Node／Go 後端；小麥注音的 Windows 版跑在 PIME 上 | `cb496f0`（2026-11-29） | 行程外引擎的架構；前端共用庫 libIME 的元件組成（候選窗、顯示屬性、語言列按鈕、訊息窗、設定對話框） |

小狼毫（Weasel，GPL-3.0）沒有讀。

## 元件對照

| 元件 | SampleIME | 新酷音 | te.ime 現況 |
| --- | --- | --- | --- |
| 註冊類別 | 8 個：TIP_KEYBOARD、DISPLAYATTRIBUTEPROVIDER、UIELEMENTENABLED、SECUREMODE、COMLESS、INPUTMODECOMPARTMENT、IMMERSIVESUPPORT、SYSTRAYSUPPORT（`Register.cpp`） | 7 個：同左但沒有 SECUREMODE（`crates/tsfreg/src/main.rs`） | 3 個：TIP_KEYBOARD、IMMERSIVESUPPORT、SYSTRAYSUPPORT |
| 加入鍵盤清單 | 沒有 | 安裝時呼叫 `InstallLayoutOrTip`（`tsfreg`） | 沒有，要使用者到設定新增 |
| 按鍵過濾 | 輸入法關閉、鍵盤停用、空 context 時不處理（`KeyEventSink.cpp`） | 唯讀文件、空 context、鍵盤停用、輸入法關閉時不處理；Alt／Ctrl 組合放行（`chewing.rs` 的 `is_context_mutable`、`on_test_keydown`） | 只有核心的修飾鍵判斷；不看 compartment 與唯讀 |
| 單按 Shift | preserved key 註冊 Shift（`CompositionProcessorEngine.cpp` 的 `SetupPreserved`） | `OnTestKeyDown` 記下按下時間，`OnTestKeyUp` 在門檻內就切換，放開一律回 FALSE（`chewing.rs` 的 `on_keyup`） | 與新酷音相同，判斷在核心 |
| 輸入法開關 | `GUID_COMPARTMENT_KEYBOARD_OPENCLOSE` 與 `GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION`，模式按鈕綁在 OPENCLOSE | 同步 OPENCLOSE（例如 Ctrl+Space） | 沒有；模式用自訂的 global compartment 跨 app 共用 |
| 顯示屬性 | `DisplayAttributeProvider` | `ITfDisplayAttributeProvider`，輸入中為點線、另一種為實線；組字被終止時清除屬性 | 沒有 |
| 組字區內容 | 轉換後的文字 | 轉換後的中文，注音插在游標位置 | 原始按鍵（照華碩）；讀音沒有顯示 |
| 候選窗 | 自繪視窗 + `ITfCandidateListUIElement` | 自繪 popup（Direct2D／DirectWrite），同時是 `ITfCandidateListUIElement`；位置用 `ITfContextView::GetTextExt`，擁有者視窗用 `GetWnd` | 沒有（核心沒有候選） |
| 通知 | 沒有 | 切換中英時顯示短暫通知（約 0.5 秒），也是 TSF UI element | 沒有 |
| 語言列與工作列模式圖示 | `GUID_LBI_INPUTMODE` 按鈕，開／關兩個圖示 | 四個按鈕：中英切換、全半形、設定選單、`GUID_LBI_INPUTMODE`；左鍵切換中英，右鍵以 `TrackPopupMenu` 叫出選單 | 沒有 |
| 圖示 | `.rc` 的 ICO（模式開關、全半形、標點） | `.rc` 的 ICO，含深色版本與「有通知」版本 | 沒有資源 |
| 設定 | 沒有設定介面 | 獨立的設定程式與詞庫編輯器；設定存在登錄，app 取得焦點時重新載入；替 app container 開放讀取權限 | 沒有 |
| UI-less（遊戲、全螢幕） | 有 | 有 | 沒有 |

Microsoft Learn 對這些類別只有一行說明（例如 INPUTMODECOMPARTMENT 是「TIP supports input mode compartment」），沒有寫何時必須登記；UI-less 頁面寫明「支援 UI element 的 TIP 必須登記 `GUID_TFCAT_TIPCAP_UIELEMENTENABLED`」，顯示任何 UI 前要先呼叫 `ITfUIElementMgr::BeginUIElement`。`GUID_LBI_INPUTMODE` 的專頁已不存在（404），語言列頁面沒有提到工作列指示器，所以工作列模式圖示的行為以兩個參考實作的程式碼為準。【已驗證，文件】／【已驗證，原始碼】

## 好用的注音／英文輸入法的基礎功能

依據：微軟注音的官方支援頁、新酷音功能頁、小麥注音使用手冊（子代理抓取摘要），以及上面三個參考實作的原始碼。「基礎」是沒有就無法日常使用的項目；「進階」是常見但可以晚一點做的項目。

### 基礎

| # | 功能 | 行為 | 誰有 | te.ime（Windows） | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| B-01 | 標準注音鍵盤 | US 鍵位對應注音與聲調 | 微軟、新酷音、小麥 | 有（核心骨架） | — |
| B-02 | 輸入中看得到注音 | 注音在組字區（新酷音、小麥、微軟）或提示框（華碩） | 全部 | 沒有：提示框未做 | M1 |
| B-03 | 組字有底線 | 顯示屬性區分「組字中」與一般文字 | 全部參考實作 | 沒有 | M1 |
| B-04 | 自動選字 | 每個音節完成後，自動換成最可能的字詞，整句持續修正 | 微軟、新酷音、小麥（智慧模式） | 沒有：核心無詞庫 | M2 |
| B-05 | 候選窗 | ↓（或 Space）叫出；數字鍵選字；翻頁；Esc 取消；Enter 選目前項目 | 全部 | 沒有 | M2 |
| B-06 | 組字區編輯 | ←→ 移動游標、在游標處換字、Backspace／Delete、Esc 清除 | 全部 | 只有 Backspace／Esc，沒有游標 | M2 |
| B-07 | 中英切換 | Shift 切換；Shift+字母輸入英文 | 微軟（Shift）、新酷音（Shift 選項）、華碩 | 核心有；Windows 上看不到結果 | M1 |
| B-08 | 模式顯示 | 工作列中／英圖示；切換時有提示；左鍵切換、右鍵選單 | 微軟、新酷音、SampleIME | 沒有 | M1 |
| B-09 | 中文標點 | 中文模式能方便輸入全形標點（Shift+符號、Ctrl+符號或 `+符號） | 微軟、新酷音、小麥 | 沒有：Shift+符號是半形英文，F-10 預設關閉 | M2 前需決定 |
| B-10 | 輸入法關閉與停用時放行 | 輸入法關閉、鍵盤停用、唯讀欄位時不攔截按鍵 | SampleIME、新酷音 | 沒有 | M1 |
| B-11 | 各類 app 都能用 | 傳統 app、Store app、瀏覽器、Office、終端機、32 位元 app | 全部 | 未驗證 | M1 |
| B-12 | 安裝即可用 | 安裝程式加入鍵盤清單、移除乾淨 | 新酷音 | 要手動新增鍵盤 | M1 |

### 進階

| # | 功能 | 誰有 | te.ime | 里程碑 |
| --- | --- | --- | --- | --- |
| A-01 | 設定介面（鍵盤配置、選字鍵、候選窗字型大小、Shift 行為、Caps Lock） | 全部 | 沒有 | M4 |
| A-02 | 使用者詞（加詞、刪詞、自動學習、詞庫編輯） | 新酷音（Ctrl+數字）、小麥（Shift+方向鍵選取後 Enter）、華碩 | 沒有 | M4 |
| A-03 | 符號表（` 鍵）、表情符號 | 全部 | 沒有 | M4 |
| A-04 | 其他鍵盤配置（倚天、許氏、IBM、漢語拼音） | 全部 | 沒有 | M4 |
| A-05 | 全形／半形英數切換（Shift+Space） | 微軟、新酷音 | 沒有 | M4 |
| A-06 | 聯想詞 | 微軟、小麥 | 沒有 | M3 之後 |
| A-07 | Big5／Unicode 碼輸入 | 微軟、小麥 | 沒有 | M6 |
| A-08 | 智慧中英判斷、自動完成、贅字刪除（華碩的特色） | 華碩 | 沒有 | M3、M6 |
| A-09 | UI-less 模式、觸控鍵盤、安全桌面、深色模式圖示、高 DPI | 參考實作部分有 | 沒有 | M6 |

## 詞庫與轉換的前置條件

- [data-sources](../data-sources.md) 的「已採用」是空的。候選有 CNS11643 全字庫（字的讀音）、LibTaBE（BSD-3-Clause 部分）、英文詞表等，都還要讀完授權原文才能用。【已驗證，文件】
- 開源注音輸入法常用的詞庫都不能直接用：libchewing-data 已封存且無授權聲明，McBopomofo 資料檔授權未確認，vChewing 詞頻僅限非商業用途（同上）。
- 自動選字（B-04）至少需要：有讀音的詞表與詞頻（unigram），再做逐字修正（B-06）與候選（B-05）。這些都在核心與 C ABI，四個前端共用。【推論】

## 對 te.ime 的影響

- M1 的完成條件（能打注音、Enter 送出、單按 Shift）在 Windows 上即使達成，也不是「可以用」的輸入法；基礎清單的 B-04、B-05、B-06、B-09 都在 M2。roadmap 要說清楚 M1 是「骨架實機驗證」，不是可用版本。
- Windows 前端要補的元件（B-02、B-03、B-08、B-10、B-12，以及註冊類別）都不需要詞庫，可以先做，做完後實機測試才看得到核心的行為。
- 圖示需要 DLL 資源，建置時要編譯 `.rc`。Windows SDK 已附 `rc.exe`；用 crate（例如 embed-resource）或在 `build.rs` 直接呼叫都要先決定（新增依賴前先說明）。【推論】
- 模式共用目前用自訂的 global compartment；參考實作用的是標準的 OPENCLOSE／INPUTMODE_CONVERSION。智慧／英文要怎麼對應到標準 compartment，要在實作模式圖示時一起設計。【推論】
- 候選窗、提示框、通知窗都是自繪視窗，依研究 09 的規範（擁有者視窗、`EVENT_OBJECT_IME_*`、不宣告 DPI awareness），並經 `ITfUIElementMgr` 才能支援 UI-less。

## 尚待確認

1. `GUID_LBI_INPUTMODE` 按鈕在 Windows 11 工作列上的實際行為（左鍵、右鍵、圖示大小與深色模式）：官方專頁 404，只有程式碼證據，要實機確認。（2026-12-06 補充了 `TF_LBI_STYLE_BTN_BUTTON` 的文件說明，見下一節；工作列上的實際行為仍待確認。）
2. 登記 `GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT` 後，系統是否改用 INPUTMODE_CONVERSION 顯示模式。
3. te.ime 的單按 Shift 在實機上是否真的切換：補上模式圖示後重測。
4. 「要按 Enter 才出現注音」的確切重現步驟（見上方）。
5. LibTaBE、CNS11643 的授權細節與資料內容是否足以做詞頻轉換。

## 2026-12-06 補充：語言列按鈕的點擊行為與 IME 需求

背景：維護者第二輪實測（[ISSUE-0010](../issues/0010-windows-frontend-hands-on.md)）左鍵點工作列圖示沒有反應、右鍵沒有選單、焦點離開後圖示消失，也沒有 log。回頭查官方文件與兩個參考實作對按鈕點擊的處理。存取日 2026-12-06。

| 項目 | 內容 | 來源 | 可信度 |
| --- | --- | --- | --- |
| `TF_LBI_STYLE_*` 常數 | `BTN_BUTTON`：按下時呼叫 `OnClick`；`BTN_MENU`：呼叫 `InitMenu`；兩者同時設定是分割按鈕；`SHOWNINTRAY` 頁面寫「目前不支援」 | 12 | 【已驗證，文件】 |
| `ITfLangBarItemButton::OnClick` | `click` 參數指出按下的是哪個滑鼠鍵 | 13 | 【已驗證，文件】 |
| IME 需求頁 | 要與 Windows 11 相容必須登記 `TIPCAP_IMMERSIVESUPPORT`；模式圖示經 `GUID_LBI_INPUTMODE`，16×16 並依 DPI 縮放；IME 圖示必須放在 DLL 或 EXE 的資源裡；IME 圖示為黑白 | 14 | 【已驗證，文件】 |
| SampleIME | 模式按鈕樣式 `BTN_BUTTON \| SHOWNINTRAY`；`OnClick` 不分滑鼠鍵都切換自己的 compartment；`InitMenu` 是空的；只接受一個 sink；登記 `TIP_KEYBOARD`、`DISPLAYATTRIBUTEPROVIDER`、`UIELEMENTENABLED`、`SECUREMODE`、`COMLESS`、`INPUTMODECOMPARTMENT`、`IMMERSIVESUPPORT`、`SYSTRAYSUPPORT` | 15 | 【已驗證，原始碼】 |
| 新酷音 | `GUID_LBI_INPUTMODE` 按鈕樣式 `BTN_BUTTON`；sink 以 cookie 存在 map；`OnClick` 分左右鍵；右鍵以 `GetFocus()` 為擁有者呼叫 `TrackPopupMenu`，不呼叫 `SetForegroundWindow`；Shift 在測試按下時記錄、放開時切換，放開事件不攔截 | 16 | 【已驗證，原始碼】（GPL-3.0-or-later，只參考設計，沒有複製程式碼） |
| LiberNT PR #121 | 第三方描述：Windows 11 24H2 上，Google 日文輸入法的 `BTN` 模式圖示左鍵切換、右鍵顯示選單；`msctf` 在該執行緒建立 message-only 視窗，點擊在執行緒重新取得焦點或約 500 ms 後才送到 `OnClick` | 17 | 【已驗證，社群】可信度中：第三方 PR 的描述，沒有自行重現 |

沒有找到：任何資料說明 Windows 會在點擊時自己切換 `GUID_COMPARTMENT_KEYBOARD_OPENCLOSE`，或 Windows 11 改變了語言列按鈕的點擊行為。這兩點是缺口，不能當成已知事實。【未確認】

對 te.ime 的影響：

- `BTN_BUTTON` 只會呼叫 `OnClick`，左鍵切換與右鍵選單都要在 `OnClick` 裡依滑鼠鍵自己處理；`InitMenu` 只在 `BTN_MENU` 時才會被呼叫。
- 右鍵選單的擁有者要是 app 的視窗：照新酷音以 `GetFocus()` 為擁有者，沒有焦點視窗時才用暫時視窗加 `SetForegroundWindow`。te.ime 原本的擁有者是從不成為前景的通知視窗。
- 多個 sink：SampleIME 只接受一個，新酷音用 map；te.ime 原本和 SampleIME 一樣只接受一個，後來的 `AdviseSink` 會失敗。
- 圖示要放在 DLL 資源裡，上方「對 te.ime 的影響」推測要編譯 `.rc`；實際做法是 `build.rs` 在建置時直接寫出 `.res` 交給連結器，不需要 `rc.exe`（[devlog 2026-12-06](../devlog/2026-12-06.md)）。te.ime 的 profile 圖示是深色方塊加白字，是否符合「黑白」的要求、是否需要深淺兩版，要看實機的設定畫面。【推論】
- 「尚待確認」第 1 項與第 3 項仍然開著：工作列上的實際行為與單按 Shift 是否真的切換，都要實機確認。

## 參考來源

1. 原始碼：microsoft/Windows-classic-samples，commit `434f600`。讀過：`Samples/IME/cpp/SampleIME/Register.cpp`、`KeyEventSink.cpp`、`CompositionProcessorEngine.cpp`（preserved key、語言列、compartment 部分）、`Define.h`、`Globals.cpp`、`README.md`。
2. 原始碼：chewing/windows-chewing-tsf（GitHub 鏡像），commit `e7b2e8e`。讀過：`tip/src/text_service/chewing.rs`（按鍵、Shift、語言列、選單、組字、通知、候選）、`lang_bar.rs`、`key_event.rs`、`crates/tsfreg/src/main.rs`、`tip/rc/ChewingTextService.rc`（圖示與選單清單）；其餘檔案只看結構。
3. 原始碼：EasyIME/PIME，commit `cb496f0`，只看目錄結構與授權說明；EasyIME/libIME，commit `d347cb6`（2020，PIME 現在改用 libIME2），只看檔案清單。
4. 網頁：Microsoft Learn「Predefined category values」，<https://learn.microsoft.com/en-us/windows/win32/tsf/predefined-category-values>（頁面更新 2025-07-02）。
5. 網頁：Microsoft Learn「Predefined compartments」，<https://learn.microsoft.com/en-us/windows/win32/tsf/predefined-compartments>（2020-12-11）；「Compartments」，<https://learn.microsoft.com/en-us/windows/win32/tsf/compartments>（2025-03-11）。
6. 網頁：Microsoft Learn「InstallLayoutOrTip」，<https://learn.microsoft.com/en-us/windows/win32/tsf/installlayoutortip>（2022-03-18）。
7. 網頁：Microsoft Learn「UILess Mode Overview」，<https://learn.microsoft.com/en-us/windows/win32/tsf/uiless-mode-overview>（2025-03-11）。
8. 網頁：Microsoft Learn「Language Bar」，<https://learn.microsoft.com/en-us/windows/win32/tsf/language-bar>（2025-03-11）；`GUID_LBI_INPUTMODE` 專頁 404。
9. 網頁：Microsoft 支援「Microsoft Traditional Chinese IME」，<https://support.microsoft.com/en-us/windows/microsoft-traditional-chinese-ime-ef596ca5-aff7-4272-b34b-0ac7c2631a38>。
10. 網頁：新酷音功能說明，<https://chewing.im/features.html>。
11. 網頁：小麥注音首頁 <https://mcbopomofo.openvanilla.org/> 與使用手冊 <https://github.com/openvanilla/McBopomofo/wiki/使用手冊>（手冊以 macOS 版為準）。
12. 網頁（2026-12-06 存取）：Microsoft Learn「TF_LBI_STYLE constants」，<https://learn.microsoft.com/en-us/windows/win32/tsf/tf-lbi-style--constants>。
13. 網頁（2026-12-06 存取）：Microsoft Learn「ITfLangBarItemButton::OnClick」，<https://learn.microsoft.com/en-us/windows/win32/api/ctfutb/nf-ctfutb-itflangbaritembutton-onclick>。
14. 網頁（2026-12-06 存取）：Microsoft Learn「Input Method Editor requirements」，<https://learn.microsoft.com/en-us/windows/apps/develop/input/input-method-editor-requirements>。
15. 原始碼（2026-12-06 存取，commit 未記錄）：microsoft/Windows-classic-samples 的 `Samples/IME/cpp/SampleIME`（與來源 1 相同的範例），讀語言列模式按鈕、`OnClick`、`InitMenu`、sink 與註冊類別的部分。
16. 原始碼（2026-12-06 存取，commit 未記錄）：chewing/windows-chewing-tsf（GitHub 鏡像，<https://github.com/chewing/windows-chewing-tsf>），讀語言列按鈕、sink 管理、`OnClick`、右鍵選單與 Shift 處理的部分；GPL-3.0-or-later，只參考設計。
17. 第三方 PR（2026-12-06 存取）：LiberNT 的 pull request #121，<https://github.com/LiberNT/LiberNT/pull/121>；內容為第三方描述，可信度中。
