# ISSUE-0002: macOS 前端未經編譯與實機驗證

- 狀態：未處理
- 範圍：macos
- 嚴重度：高
- 建立：2026-12-03
- 解決：—

## 現象

`frontends/macos/` 的 Swift 程式、`Package.swift`、`module.modulemap`、`Info.plist`、`build.sh` 都只寫了、沒有編譯過：撰寫時的開發環境沒有 Mac，CI 的 `macos-frontend` job 也還沒在 GitHub 上跑過（尚未 push）。

## 重現／驗證方式

1. 在 Mac 或 CI（macos-15）執行 `sh frontends/macos/build.sh`，應產生 `dist/macos/TeIME.app` 並通過 `codesign --verify`。
2. 有 Mac 時：`sh frontends/macos/build.sh --install`，到「系統設定 → 鍵盤 → 輸入方式」加入 te.ime，在 TextEdit 打 `su3cl3` + Enter 應出現 `ㄋㄧˇㄏㄠˇ`；單按 Shift 後打 `abc` 應直接輸出英文。
3. `log stream --predicate 'subsystem == "io.github.twcat0503.inputmethod.TeIME"'` 應看到 `te.ime started`。

## 分析

高風險點（依研究 03）：

- `module.modulemap` 用相對路徑 `../../../../core/te-capi/include/te_ime.h` 引用 header，SwiftPM 是否接受需驗證；不行就改由 `build.sh` 複製 header。
- `Info.plist` 的 InputMethodKit 鍵值（`ComponentInputModeDict`、`tsInputModeListKey` 等）來自社群範例，未對照 Apple 官方文件。
- ad-hoc 簽章的輸入法能否被系統註冊未知。
- 單按 Shift 只能靠 `flagsChanged`，在部分情境（NSMenu、開啟／儲存對話框）可能收不到。
- 骨架尚未處理：universal binary、輸入法圖示、模式指示、Developer ID 簽章與公證。

## 處理紀錄

- 2026-12-03：建立。等待第一次 CI 執行或取得 Mac。
- 2026-12-03：同日修改 `KeyMapper.swift`（所有修飾鍵送進核心）與 `InputController.swift`（未組字時不碰標記文字），同樣未編譯。行為面的檢查清單在 [ISSUE-0008](0008-macos-keys-shortcuts-mode.md)。
- 2026-12-03：維護者有 Apple Silicon Mac（台灣注音鍵盤）可以實機測試；建置步驟寫在 [CONTRIBUTING.md](../../CONTRIBUTING.md#macos)，檢查清單在 ISSUE-0008。
