# ADR-0008: Windows 前端：Rust + windows-rs 的 TSF 輸入法（行程內 DLL）

- 狀態：已接受
- 日期：2026-12-05
- 範圍：windows, core, infra
- 取代：—

## 背景

維護者 2026-12-05 決定 te.ime 也要有 Windows 版。華碩智慧輸入法在 Windows 上已可從 Microsoft Store 免費安裝（[研究 01](../research/01-asus-ime-ux.md)），所以 Windows 版的價值是：三個平台行為一致、開源、不連網，並避開華碩已知的問題（數字誤轉、全形空白、候選窗故障）。另一個好處是維護者的主力機就是 Windows，這是唯一能每天實機測試的平台，也能和已安裝的華碩輸入法並排比對（[ISSUE-0003](../issues/0003-asus-ux-hands-on-check.md)）。

Windows 8 以後第三方輸入法必須是 TSF text input processor：COM 行程內 DLL，每個需要文字輸入的 app 各自載入一份（[研究 09](../research/09-windows-tsf.md)）。這和其他平台不同：IBus engine、Fcitx5、macOS IMK 都在單一行程裡。

本 ADR 補充 [ADR-0002](0002-native-thin-frontends.md)（原生薄殼前端）與 [ADR-0001](0001-rust-core-c-abi.md)（Rust 核心 + C ABI）。

## 決策

- **前端**：`frontends/windows/`，crate `te-windows`，產物 `teime.dll`，以 Rust 撰寫，透過 [windows-rs](https://github.com/microsoft/windows-rs)（`windows`、`windows-core` 0.101.0，Microsoft 維護，MIT／Apache-2.0）實作 COM 介面：`ITfTextInputProcessorEx`、`ITfKeyEventSink`、`ITfThreadMgrEventSink`、`ITfCompositionSink`、`ITfCompartmentEventSink`。
- **直接依賴 `te-core`**，不經 C ABI：前端與核心同為 Rust，C ABI 只會多一層 `unsafe`。輸入行為仍只寫在 `te-core`，前端規則不變。
- **按鍵**：`OnTestKeyDown` 以 `Engine::wants_key`（不改變狀態的預測）回答；核心不要的按鍵當下就送進引擎（追蹤單按 Shift），要的按鍵在 `OnKeyDown` 處理。會先送出再放行的按鍵（例如組字中按 `[`）在 `OnKeyDown` 送出組字後回傳「未處理」，app 照樣收到。放開事件在 `OnTestKeyUp` 處理，一律不攔截。
- **鍵位**：virtual-key 一律以 US 配置解讀（profile 為 0x0404，系統配置就是 US）；左右 Shift 以掃描碼區分；時間用 `GetTickCount64` 截成 32 位元（核心比較可溢位的毫秒數）。
- **組字**：TSF 的組字文字就在文件裡。失焦（`OnSetFocus`）、停用（`Deactivate`）時結束組字、文字留在原處；app 終止組字（`OnCompositionTerminated`）時只清空引擎。這就是 ADR-0003 的「看到什麼送什麼、送一次」。
- **模式全域共用**：用 TSF global compartment（跨行程），值與 `TE_MODE_*` 相同（0 智慧、1 英文）。`te-capi` 的程序內全域值在 Windows 只涵蓋單一 app，不使用。（2026-12-24：系統不提供 global compartment 時照常啟動，每個行程沿用最後知道的模式，見 [ISSUE-0032](../issues/0032-windows-shared-mode-refused.md)。）
- **panic**：DLL 跑在別人的 app 裡。新增 `release-windows` profile（`panic = "unwind"`），每個 COM 方法以 `catch_unwind` 包住，panic 轉成 `E_UNEXPECTED`。其他平台維持 `panic = "abort"`。（2026-12-23：[ADR-0053](0053-crash-policy.md) 讓所有平台的 `release` 都用 unwind，`release-windows` 因此移除。）
- **執行緒**：註冊為 `ThreadingModel=Apartment`，COM 物件宣告 `Agile = false`（不實作 `IAgileObject`），apartment 內的狀態以註明理由的 `Apartment<T>` 包裝滿足 windows-rs 的 `Send + Sync` 要求。
- **架構與安裝**：同時建置 x64 與 x86 DLL（32 位元 app 載入 x86 版），安裝到 `Program Files\te.ime\<arch>\`（app container 預設可讀），以 `regsvr32` 註冊 COM 伺服器、`RegisterProfile` 與類別（`GUID_TFCAT_TIP_KEYBOARD`、`GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT`、`GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT`）。ARM64 之後再加。
- **工具鏈**：Windows 開發改用 MSVC（Visual Studio Build Tools，與 CI 的 windows-2025 相同）。GNU 工具鏈編不出 windows-rs 0.101（[研究 09](../research/09-windows-tsf.md)）。
- **最低版本**：Windows 10 22H2 與 Windows 11（x64），x64 與 x86 app。
- **里程碑**：Windows 加入 M1，作為第四個平台；安裝程式與程式碼簽章放 M5。

## 考慮過的選項

- **C++ + MSVC**：TSF 範例與多數開源 TSF 輸入法都是 C++，Microsoft 的範例（`Samples/IME`）可參考。但這個 DLL 會載入每個 app，記憶體錯誤會讓使用者的 app 當掉；Rust 的安全性在這裡最有價值，也和核心同一種語言。兩者都需要 MSVC。
- **行程外伺服器**（DLL 只轉送按鍵，核心跑在獨立行程，類似 PIME）：當掉不影響 app、模式與使用者詞庫天然共用。但每個按鍵都要 IPC，app container 連 named pipe 需要額外 ACL，還要管伺服器的生命週期。M4 做使用者詞庫寫入時再評估。
- **透過 `te-capi`（C ABI）呼叫核心**：與其他前端一致，但 Rust 呼叫 Rust 經過 C ABI 只增加 `unsafe`，而且 C ABI 的程序內全域模式在 Windows 用不到。
- **GNU 工具鏈 + 舊版 windows-rs**（仍附 import library 的版本）：不用裝 Build Tools，但會卡在舊 API，與 CI 的 MSVC 不同。

## 後果

- `te-core` 新增 `Engine::wants_key`，`Engine` 改為可 `Clone`。
- workspace 多一個成員 `frontends/windows`。windows-rs 依賴只在 `cfg(windows)` 啟用；其他平台只編譯鍵位對應與它的測試，所以 Linux 容器與 macOS CI 也會測到鍵位。
- 在 GNU 工具鏈上 `cargo test --workspace` 會失敗，Windows 開發者要改用 MSVC（[ISSUE-0007](../issues/0007-no-local-rust-toolchain.md)）。
- 需求的目標平台從「macOS 與 Linux」改為「Windows、macOS、Linux」；`logtool` 新增 scope `windows`。
- 骨架尚缺：讀音提示框、模式指示（`GUID_LBI_INPUTMODE`）、組字底線（display attribute）、圖示、觸控鍵盤、UI-less 模式、安全桌面，記在 [ISSUE-0010](../issues/0010-windows-frontend-hands-on.md)。
