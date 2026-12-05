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

- 自動學習、自訂詞、匯入微軟注音使用者片語
- ` 符號選單、Ctrl+符號全形標點、快捷文字
- 設定機制（核心設定 API + 各平台設定介面）

## M5 發佈

- Linux：.deb（PPA）、AUR；macOS：Developer ID 簽章 + 公證的 .pkg、Homebrew cask；Windows：程式碼簽章的安裝程式（x64、x86，之後 ARM64）、winget
- 使用者詞庫跨 app 寫入時，評估 Windows 改為行程外伺服器（ADR-0008 的考慮選項）
- 授權與 REUSE 檢查、cargo-deny

## M6 打磨

- 自動刪除贅字、修正替換選單
- 隱私與效能審查、無障礙與多螢幕、Electron／Chromium／終端機相容性清單
- Windows：觸控鍵盤、全螢幕遊戲的 UI-less 模式、UAC 安全桌面
