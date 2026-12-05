# te.ime 研究報告：Windows Text Services Framework（TSF）輸入法

- 研究範圍：Windows 8 以後的第三方輸入法規範、TSF 註冊與按鍵、組字、compartment 的 API 文件；windows-rs 0.101.0；維護者 Windows 11 開發機上的工具鏈與註冊實測
- 研究日期：2026-12-05（存取日皆為 2026-12-05）
- 研究性質：Microsoft Learn 文件由一個子代理抓取並整理，主代理核對頁面清單；工具鏈與註冊為主代理在本機實際執行。Microsoft 的 IME 範例只看授權與資料夾名稱，沒有參考或複製程式碼
- 可信度：【已驗證】讀到文件全文；【已驗證，實測】在本機執行過；【推論】由文件或實測推得；【未確認】文件沒有寫

## 摘要

1. Windows 8 以後第三方輸入法必須用 TSF，IMM32 輸入法會被系統擋下。TSF 輸入法是 COM 行程內 DLL，每個需要文字輸入的 app 各自載入一份。【已驗證】
2. 註冊要用 `ITfInputProcessorProfileMgr::RegisterProfile`，文件要求不要直接寫 TSF 的登錄機碼；要在 Store app 裡運作，需登記 `GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT`。【已驗證】
3. 模式指示透過 `GUID_LBI_INPUTMODE` 交給系統的輸入指示器（工作列），系統匣 16×16、UAC 安全桌面 20×20；Store app 裡沒有語言列。【已驗證】
4. Global compartment 可跨行程共用資料，適合做「模式全域共用」；thread manager 的 compartment 只在單一執行緒內。【已驗證】
5. 文件沒有寫明 `OnTestKeyDown` 與 `OnKeyDown` 的呼叫關係，也沒寫按鍵 sink 會不會收到 Shift 等修飾鍵；te.ime 依常見做法設計，要實機確認。【未確認】
6. 工具鏈：rustup 的 GNU 工具鏈編不出 windows-rs 0.101.0，因為 raw-dylib 會呼叫內附的 `dlltool.exe`，而它需要 rustup 沒附的 GNU `as`。改用 Visual Studio Build Tools 2026（MSVC 14.52、Windows SDK 10.0.26100）後，x64 與 x86 都能建置。【已驗證，實測】
7. windows-rs 0.101 要求 `#[implement]` 的型別是 `Send + Sync`，並預設實作 `IAgileObject`；TSF 物件是 apartment-threaded，要宣告 `Agile = false`。【已驗證，實測】

## Windows 8 以後的第三方輸入法規範

來源：[Third-party input method editors](https://learn.microsoft.com/en-us/windows/apps/develop/input/input-method-editor-requirements)（頁面更新日 2026-10-02）。

| 項目 | 發現 | 可信度 |
| --- | --- | --- |
| 框架 | 必須用 TSF；IMM32 輸入法會被系統擋下；Windows app 不支援 Table Text Service 輸入法 | 【已驗證】 |
| Store app 相容 | 以 `ITfCategoryMgr::RegisterCategory` 登記 `GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT`。這是頁面唯一點名的類別 GUID，沒有提到 `GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT` 或 UI-less 類別 | 【已驗證】 |
| 偵測 Store app | `ITfThreadMgrEx::GetActiveFlags` 檢查 `TF_TMF_IMMERSIVEMODE` | 【已驗證】 |
| 檔案存取 | 詞庫檔放在 Program Files 或 Windows 底下（app container 預設可讀），否則輸入法要自己改 ACL；連網更新要在獨立的桌面行程做 | 【已驗證】 |
| 模式圖示 | 以 `GUID_LBI_INPUTMODE` 交給輸入指示器；系統匣 16×16、UAC 安全桌面 20×20；圖示放在 DLL 或 EXE 的資源，ICO 格式、黑白 | 【已驗證】 |
| 候選窗等 UI | 擁有者視窗用 `ITfContextView::GetWnd`（取不到再用 `GetFocus`）；要發出 `EVENT_OBJECT_IME_SHOW`／`_HIDE`／`_CHANGE`；輸入法不可宣告 DPI awareness | 【已驗證】 |
| 觸控鍵盤 | 實作 `ITfFnGetPreferredTouchKeyboardLayout`（經 `ITfFunctionProvider`）；繁中有注音、倉頡、大易三種傳統配置；翻頁鍵以 `SendInput` 送私用字元 0xF003／0xF004，按鍵 sink 收到 `VK_PACKET`，要用 `ToUnicode` 取字元 | 【已驗證】 |
| 搜尋整合 | 選用；需要 UI-less 模式與 `ITfFnSearchCandidateProvider` | 【已驗證】 |
| 安裝 | 用 `RegisterProfile` 註冊，不要直接寫登錄；可選擇呼叫 `InstallLayoutOrTip` 立即啟用 | 【已驗證】 |
| 32／64 位元、簽章、鎖定畫面 | 頁面都沒有寫 | 【未確認】 |

## API

| API | 發現 | 出處 | 可信度 |
| --- | --- | --- | --- |
| `ITfInputProcessorProfileMgr::RegisterProfile` | 參數依序為 CLSID、langid、profile GUID、描述、圖示檔完整路徑、圖示索引、替代 HKL、`dwPreferredLayout`（必須為 0）、預設啟用、旗標（`TF_RP_HIDDENINSETTINGUI`、`TF_RP_LOCALPROCESS`、`TF_RP_LOCALTHREAD`）；最低 Windows Vista | [RegisterProfile](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfinputprocessorprofilemgr-registerprofile) | 【已驗證】 |
| Global compartment | Compartments 概觀說 global compartment 讓 client 跨行程共用資料；thread manager 的 compartment 在單一執行緒內，document manager 與 context 的 compartment 屬於各自的物件。`GetGlobalCompartment` 頁面本身沒寫範圍 | [Compartments](https://learn.microsoft.com/en-us/windows/win32/tsf/compartments)、[GetGlobalCompartment](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfthreadmgr-getglobalcompartment) | 【已驗證】 |
| `ITfKeyEventSink` | `OnTestKeyDown` 回傳「會不會處理」，`OnKeyDown` 回傳「有沒有處理」。文件沒寫 `OnKeyDown` 是否只在測試回答 TRUE 時才呼叫，也沒寫修飾鍵是否會送進來 | [ITfKeyEventSink](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nn-msctf-itfkeyeventsink)、[OnTestKeyDown](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfkeyeventsink-ontestkeydown)、[OnKeyDown](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfkeyeventsink-onkeydown) | 【已驗證】（關係本身【未確認】） |
| `ITfCompositionSink::OnCompositionTerminated` | 組字被終止時呼叫；輸入法不必做任何事，可以把未完成的文字改回可讀的文字或清掉；TSF 會清除該段文字的 `GUID_PROP_COMPOSING`。沒有列出觸發情境 | [OnCompositionTerminated](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfcompositionsink-oncompositionterminated) | 【已驗證】 |
| 組字文字的位置 | TSF 的組字文字就在文件裡；結束組字（`EndComposition`）文字會留在原處 | 由上列文件與 edit session 的設計推得 | 【推論】 |

Microsoft 的 TSF 範例在 [Windows-classic-samples](https://github.com/microsoft/Windows-classic-samples) 的 `Samples/IME`；repo 根目錄是 MIT 授權，但說明部分範例有自己的授權檔。te.ime 沒有讀或複製範例程式碼。【已驗證】（授權檔）

## 本機實測（Windows 11，2026-12-05）

| 項目 | 結果 | 可信度 |
| --- | --- | --- |
| GNU 工具鏈 + windows 0.101.0 | 失敗：rustc 為 raw-dylib 呼叫 `self-contained/dlltool.exe`，dlltool 再呼叫 `as`（GNU assembler），rustup 的 GNU 工具鏈沒有附 | 【已驗證，實測】 |
| MSVC 工具鏈 | 安裝 Visual Studio Build Tools 2026（18.12.1，VCTools workload），`rustup set default-host x86_64-pc-windows-msvc` 後，`x86_64-pc-windows-msvc` 與 `i686-pc-windows-msvc` 都能建置 | 【已驗證，實測】 |
| windows-rs 0.101 的限制 | `#[implement]` 展開成 `windows_core` 路徑，要直接依賴 `windows-core`；實作型別必須 `Send + Sync`；`RegCreateKeyExW` 需要 `Win32_Security` feature | 【已驗證，實測】 |
| 匯出函式 | Rust 的 `#[no_mangle]` 匯出 `DllGetClassObject` 等時，連結器警告 LNK4104（應為 PRIVATE）；加上 `.def` 檔標 PRIVATE 後消失 | 【已驗證，實測】 |
| regsvr32 註冊 | 以系統管理員安裝到 Program Files 後，x64 與 x86 的 `InprocServer32`（含 `ThreadingModel=Apartment`）、`HKLM\SOFTWARE\Microsoft\CTF\TIP\{CLSID}` 的 0x0404 profile 與三個類別都寫入 | 【已驗證，實測】 |
| 加入使用者語言清單 | `RegisterProfile` 預設啟用後，使用者的語言清單不會自動加入，要在設定裡新增鍵盤 | 【已驗證，實測】 |

## 對 te.ime 的影響

- 前端是行程內 DLL：核心的 panic 會直接打掛使用者的 app，release 建置要能 unwind 並在 COM 邊界攔下（[ADR-0008](../adr/0008-windows-tsf-frontend.md)）。
- 「模式全域共用」要用 global compartment；`te-capi` 的程序內全域值在 Windows 只涵蓋單一 app。
- 32 位元 app 會載入 32 位元 DLL，安裝要同時提供 x64 與 x86。【推論】（文件沒寫，依 COM 行程內伺服器的規則）
- 讀音提示框、候選窗要自繪視窗，並遵守上表的 UI 規範；模式指示走 `GUID_LBI_INPUTMODE`。
- 尚未解決的項目記在 [ISSUE-0010](../issues/0010-windows-frontend-hands-on.md)。
