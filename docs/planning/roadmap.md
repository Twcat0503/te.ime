# 里程碑

每個里程碑都有「完成條件」，達成且驗證過才算完成。細項待辦在根目錄 [TODO.md](../../TODO.md)。

## M0 規劃與骨架（2026-12-03，已完成）

- 研究七份（ASUS UX、Linux 框架、macOS、引擎與詞庫授權、工具鏈、macOS 鍵位與快捷鍵、熱門輸入法行為對照）
- Rust 核心骨架：注音組字、Smart／English 模式與單按 Shift 切換、C ABI、log 橋接
- 三個原生前端骨架：IBus、Fcitx5、macOS
- 開發環境：Docker Linux 容器、CI、編輯器設定、Log 機制與 logtool、開發準則（CONTRIBUTING.md）

完成條件：Linux 端 fmt／clippy／test／header 一致性／兩個前端建置與煙霧測試全部通過（已驗證）；macOS 前端至少在 CI 編譯通過（已驗證：第一次 CI 全部通過；實機見 [ISSUE-0002](../issues/0002-macos-frontend-unverified.md)）。

## M1 實機打字（Windows、Linux、macOS）

- Windows TSF 實機（2026-12-05 加入，[ADR-0008](../adr/0008-windows-tsf-frontend.md)）：能打注音、Enter 送出、單按 Shift 切英文，x64 與 x86 app 都能用，並跑完 [ISSUE-0010](../issues/0010-windows-frontend-hands-on.md) 的檢查清單；同一台電腦和華碩智慧輸入法並排比對（[ISSUE-0003](../issues/0003-asus-ux-hands-on-check.md)）
- Ubuntu（GNOME Wayland）IBus 實機：能打注音、Enter 送出、單按 Shift 切英文
- KDE Plasma + Fcitx5 實機：同上，並處理 [ISSUE-0004](../issues/0004-fcitx5-shift-trigger-conflict.md)
- macOS 實機：同上，並跑完 [ISSUE-0008](../issues/0008-macos-keys-shortcuts-mode.md) 的鍵位與快捷鍵檢查清單（需取得 Mac 或可用的遠端 Mac）
- 模式全域共用、數字鍵盤只輸出數字：骨架已實作，實機確認
- 模式指示：每個前端都能看到目前模式
- 讀音提示框：Windows 與 macOS 自繪浮動視窗
- 確認失焦／切換輸入法時不遺失、不重複（[ISSUE-0005](../issues/0005-focus-out-commit-policy.md)）

完成條件：四個前端（Windows、IBus、Fcitx5、macOS）各有一份實機驗證紀錄（devlog），golden 測試對應的行為在實機上一致。

## M2 詞庫與轉換引擎

- 詞庫資料管線：只用 [data-sources](../data-sources.md) 審過的來源；建置期轉成唯讀二進位格式（mmap）
- 轉換：音節 → 詞圖（DAG）→ 最佳路徑（unigram／bigram）；逐字修正
- C ABI 與 `te-core` API 擴充：候選清單、游標、選字
- 四個前端的候選窗
- criterion benchmark，校正延遲目標

完成條件：常用句子轉換正確率有可重現的評測集與數字；P99 延遲達標。

## M3 智慧注音／英文判斷（核心差異）

- 按鍵序列同時以注音與英文解析並評分（注音音節合法性、英文詞表頻率、上下文）
- 英文詞表（SCOWL／ESDB 等授權清楚的來源）
- 自動完成（→／Tab 接受）
- 避開華碩已知問題：數字誤轉、全形空白

完成條件：中英混打評測集達到設定的準確率；混打 golden 測試覆蓋主要情境。

## M4 使用者詞庫與符號

- 自動學習、自訂詞（[ADR-0025](../adr/0025-user-dictionary-and-learning.md)，本體內建、預設開啟）：2026-12-11 做完核心、存檔、`learning` 設定與四個前端（測試涵蓋）；同日加上清除記住的詞、整個 te.ime 資料夾共用給 Store app、讀音判斷看使用者詞庫（[ADR-0026](../adr/0026-forgetting-and-the-shared-folder.md)），待實機確認
- 匯入微軟注音使用者片語、詞庫編輯器：做成獨立程式外掛（ADR-0024）
- ` 符號選單、Ctrl+符號全形標點、快捷文字
- 設定機制（核心設定 API + 各平台設定介面）：共用設定檔、核心與 C ABI、Windows 設定視窗已完成（2026-12-10，[ADR-0023](../adr/0023-user-settings.md)）；macOS 設定視窗（2026-12-11，[ADR-0029](../adr/0029-macos-settings-window.md)，實機確認）；Linux 的 GTK 4 設定程式（2026-12-12，[ADR-0030](../adr/0030-linux-settings-window.md)，容器建置與虛擬螢幕上操作過，桌面未確認）

## M5 發佈

- Linux：.deb（PPA）、AUR；macOS：Developer ID 簽章 + 公證的 .pkg、Homebrew cask；Windows：程式碼簽章的安裝程式（x64、x86，之後 ARM64）、winget
- 使用者詞庫跨 app 寫入時，評估 Windows 改為行程外伺服器（ADR-0008 的考慮選項）
- 授權與 REUSE 檢查、cargo-deny：2026-12-10 提前加入 CI（[ADR-0022](../adr/0022-license-compliance-checks.md)）；發佈時以 `reuse spdx` 產生安裝檔與發行版套件的授權清單

## 外掛與同步（[ADR-0024](../adr/0024-extensions-and-sync.md)，2026-12-11 加入）

本體只維持基礎功能；額外功能由使用者自行選擇安裝外掛。外掛只有兩種：資料包（不含程式）與獨立程式（在輸入法以外的行程執行），不做行程內的程式外掛。不綁定在某個里程碑後面，依下面的順序做：

1. 使用者詞庫能存檔（M4，ADR-0025）：同步與編輯器都要先有固定的檔案格式。2026-12-11 完成（測試涵蓋）
2. 資料包的描述檔、資料夾與載入：原本等第一個需要資料包的功能（M4），維護者 2026-12-11 要求實作 ADR-0024 時一起做（[ADR-0027](../adr/0027-plugin-descriptor-and-data-packs.md)，測試涵蓋、實機未確認）
3. 跨裝置同步外掛：同步設定與使用者詞庫；後端是使用者自建的 hub（在一台常開的電腦上代管、獨立執行、或部署到使用者自己的 Cloudflare Worker，參考 Token Monitor）與使用者自己的雲端資料夾（OneDrive、iCloud Drive、Dropbox、Google Drive、Syncthing）；使用者詞庫上傳前在裝置上加密。2026-12-11 做了命令列的 `te-sync`（[ADR-0028](../adr/0028-sync-plugin.md)，測試涵蓋、Windows 上手動跑過資料夾與 hub）；還沒放進安裝檔、沒有圖形介面
4. 詞庫編輯器、匯入微軟注音使用者片語、更新提醒（研究 12）等獨立程式外掛
5. 設定程式裡的外掛管理（列出、啟用、移除，顯示授權）：Windows 的清單、開關與開啟外掛資料夾 2026-12-11 已寫；移除與顯示授權未做

完成條件：每種外掛至少一個在三個平台實際安裝、移除後本體行為不變；同步外掛在兩台不同平台的裝置之間，經由兩類後端各同步過一次設定與使用者詞庫。

## M6 打磨

- 自動刪除贅字、修正替換選單
- 隱私與效能審查、無障礙與多螢幕、Electron／Chromium／終端機相容性清單
- Windows：觸控鍵盤、全螢幕遊戲的 UI-less 模式、UAC 安全桌面
