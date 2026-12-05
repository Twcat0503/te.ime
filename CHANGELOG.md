# Changelog

格式依 [Keep a Changelog 1.1.0](https://keepachangelog.com/zh-TW/1.1.0/)；版本號依 [Semantic Versioning](https://semver.org/lang/zh-TW/)（1.0 之前 API 可能變動）。只記錄使用者或前端開發者看得到的變更；過程細節寫在 [docs/devlog](docs/devlog/README.md)。

## [Unreleased]

### Added

- Rust 核心 `te-core`：標準（大千）注音鍵盤、注音組字、智慧／純英文兩種模式與單按 Shift 切換（左右可設定，切換時保留組字）、按鍵處理的 golden 測試。
- 華碩式組字顯示：未完成的讀音在組字區顯示原始按鍵（`5k`），讀音（`ㄓㄜ`）經 `te_engine_reading` 提供；IBus、Fcitx5 以提示框顯示。
- CapsLock 只鎖定大寫（照華碩）：智慧模式照樣組注音，未完成讀音的原始按鍵以大寫顯示（`5K`），英文為大寫，Shift+字母為英文小寫；單按 Shift 照樣切換。組字中的 Ctrl／Alt／⌘ 組合交給應用程式並保留組字。
- 模式在同一程序內的所有視窗共用；新增 `te_engine_set_mode`。
- 數字鍵盤只輸出數字：新增 `TE_MOD_KEYPAD`，三個前端標記數字鍵盤按鍵。
- 單按 Shift 防誤切：按著 Ctrl／Alt／Super（⌘）時不切換；單獨的修飾鍵（`TE_KEY_MODIFIER`）會取消待定的 Shift，且永不攔截。
- 單按 Shift 的按住時間門檻：超過 250 ms 不切換，可經 `te_engine_set_shift_tap_timeout` 設定（0 為不限）。`TeKeyEvent` 新增 `time_ms`，前端必須填入。
- CapsLock 行為可設定（`te_engine_set_caps_lock_case`）：預設 `TE_CAPS_LOCK_UPPERCASE`（照華碩）；`TE_CAPS_LOCK_LOWERCASE` 依 Mac 輸入法慣例一律英文、字母小寫，由 macOS 前端使用。
- 失焦、切換輸入法、滑鼠點擊時，組字區看到的內容送出一次：IBus 由框架送出；Fcitx5 切換輸入法時由前端送出（原本會遺失）；macOS 在 `commitComposition` 送出。`te_engine_flush` 送出的內容一定等於組字區，並會取消待定的單按 Shift。
- C ABI `te-capi`（`te_ime.h`）：引擎生命週期、按鍵處理、組字與送出文字、模式查詢、Shift 設定、log callback。
- IBus engine、Fcitx5 addon、macOS InputMethodKit 前端骨架。
- Windows TSF 輸入法前端骨架（`frontends/windows`，Rust + windows-rs）：x64 與 x86 的 `teime.dll`、`build.ps1`、`install.ps1`（安裝到 Program Files 並以 regsvr32 註冊）；注音組字、單按 Shift、模式以 TSF global compartment 跨 app 共用。讀音提示框、模式圖示尚未實作。
- `te-core`：`Engine::wants_key`，不改變狀態地預測按鍵會不會被處理（Windows TSF 用）；`Engine` 可 `Clone`。
- 跨平台 runtime log：macOS os_log、IBus GLib structured log、Fcitx5 log category，皆不記錄輸入內容。
- 開發環境：Ubuntu 24.04 Docker 容器、一鍵驗證腳本、GitHub Actions CI、編輯器設定。
- 紀錄機制：ADR、issue、devlog、研究報告、SITEMAP、TODO，以及 `scripts/logtool.py`。
- 開發準則 `CONTRIBUTING.md`：各平台的開發環境、指令、工作流程與 commit 規範；機器專屬的筆記放在不進 git 的 `AGENTS.local.md`。
- 專案授權：Apache-2.0（`LICENSE`、`NOTICE`）。
- 社群文件：行為準則（Contributor Covenant 2.1 正體中文版）、安全政策（GitHub 私下回報）、issue 表單與 PR 範本；README 加上 CI 與授權徽章、英文簡介，以及與華碩無關的聲明。
