# ISSUE-0002: macOS 前端未經實機驗證

- 狀態：處理中
- 範圍：macos
- 嚴重度：高
- 建立：2026-12-03
- 解決：—

## 現象

`frontends/macos/` 的 Swift 程式、`Package.swift`、`module.modulemap`、`Info.plist`、`build.sh` 撰寫時的開發環境沒有 Mac。2026-12-03 起在 CI（macos-15）編譯通過，但還沒有在 Mac 上安裝、註冊為輸入法並實際打字。

## 重現／驗證方式

1. 在 Mac 或 CI（macos-15）執行 `sh frontends/macos/build.sh`，應產生 `dist/macos/TeIME.app` 並通過 `codesign --verify`。
2. 有 Mac 時：`sh frontends/macos/build.sh --install`，到「系統設定 → 鍵盤 → 輸入方式」加入 te.ime，在 TextEdit 打 `su3cl3` + Enter 應出現「你好」（內建詞庫，[ADR-0013](../adr/0013-builtin-dictionary.md)）；單按 Shift 後打 `abc` 應直接輸出英文。
3. `log stream --predicate 'subsystem == "io.github.twcat0503.inputmethod.TeIME"'` 應看到 `te.ime started`。

## 分析

高風險點（依研究 03）：

- ~~`module.modulemap` 用相對路徑引用 header，SwiftPM 是否接受~~（CI 編譯通過，已驗證）。
- `Info.plist` 的 InputMethodKit 鍵值（`ComponentInputModeDict`、`tsInputModeListKey` 等）來自社群範例，未對照 Apple 官方文件。
- ad-hoc 簽章的輸入法能否被系統註冊未知。
- 單按 Shift 只能靠 `flagsChanged`，在部分情境（NSMenu、開啟／儲存對話框）可能收不到。
- 骨架尚未處理：universal binary、輸入法圖示、模式指示、Developer ID 簽章與公證。

## 處理紀錄

- 2026-12-03：建立。等待第一次 CI 執行或取得 Mac。
- 2026-12-03：同日修改 `KeyMapper.swift`（所有修飾鍵送進核心）與 `InputController.swift`（未組字時不碰標記文字），同樣未編譯。行為面的檢查清單在 [ISSUE-0008](0008-macos-keys-shortcuts-mode.md)。
- 2026-12-03：維護者有 Apple Silicon Mac（台灣注音鍵盤）可以實機測試；建置步驟寫在 [CONTRIBUTING.md](../../CONTRIBUTING.md#macos)，檢查清單在 ISSUE-0008。
- 2026-12-03：第一次 CI（run 47118407322）的 `macos / InputMethodKit bundle` job 通過：Rust 核心 → `swift build`（沒有警告）→ `.app` 組裝 → `plutil -lint` → ad-hoc 簽章與 `codesign --verify`。「編譯」已驗證；在 Mac 上註冊為輸入法、實際打字仍未驗證。
- 2026-12-06：`te_engine_new` 建立的引擎改為掛上內建詞庫，macOS 前端不用改程式，但 `libte_ime.a` 增加約 5.8 MB；驗證步驟 2 的預期結果改為「你好」。Mac 上的建置與打字仍**未驗證**。
- 2026-12-10：加上讀音提示框、候選窗、組字游標、模式切換通知（`HintPanel.swift`、`Sources/HintLayout/`），檢查項目在 ISSUE-0008。CI 的 macOS job 加上 `swift test`。`HintLayout` 的 12 個測試在 Linux 的 Swift 6.1 容器通過；AppKit 與 IMK 的程式只做了語法檢查，要等 CI 在 macOS 上編譯，實機**未驗證**。
- 2026-12-10：第一次 CI 因 `HintLayout` 沒 import CoreGraphics 而編譯失敗，修正後 CI（run 48437405408）的 macOS job 通過：`TeIME` 全部 Swift 檔編譯沒有警告、`codesign --verify` 通過、`swift test` 12 個通過。「編譯」已驗證；在 Mac 上註冊與打字仍**未驗證**。
