# 里程碑

每個里程碑都有「完成條件」，達成且驗證過才算完成。細項待辦在根目錄 [TODO.md](../../TODO.md)。

## M0 規劃與骨架（2026-12-03，已完成）

- 研究七份（ASUS UX、Linux 框架、macOS、引擎與詞庫授權、工具鏈、macOS 鍵位與快捷鍵、熱門輸入法行為對照）
- Rust 核心骨架：注音組字、Smart／English 模式與單按 Shift 切換、C ABI、log 橋接
- 三個原生前端骨架：IBus、Fcitx5、macOS
- 開發環境：Docker Linux 容器、CI、編輯器設定、Log 機制與 logtool、開發準則（CONTRIBUTING.md）

完成條件：Linux 端 fmt／clippy／test／header 一致性／兩個前端建置與煙霧測試全部通過（已驗證）；macOS 前端至少在 CI 編譯通過（已驗證：第一次 CI 全部通過；實機見 [ISSUE-0002](../issues/0002-macos-frontend-unverified.md)）。

## M1 實機打字（Windows、Linux、macOS）

- Windows TSF 實機（2026-12-05 加入，[ADR-0008](../adr/0008-windows-tsf-frontend.md)）：能打注音、Enter 送出、單按 Shift 切英文，x64 與 x86 app 都能用，並跑完 [ISSUE-0010](../issues/0010-windows-frontend-hands-on.md) 的檢查清單（和其他注音輸入法並排對照是選用的參考，[ISSUE-0003](../issues/0003-asus-ux-hands-on-check.md)，不是完成條件）
- Ubuntu（GNOME Wayland）IBus 實機：能打注音、Enter 送出、單按 Shift 切英文
- KDE Plasma + Fcitx5 實機：同上，並處理 [ISSUE-0004](../issues/0004-fcitx5-shift-trigger-conflict.md)
- macOS 實機：同上，並跑完 [ISSUE-0008](../issues/0008-macos-keys-shortcuts-mode.md) 的鍵位與快捷鍵檢查清單（需取得 Mac 或可用的遠端 Mac）
- 模式全域共用、數字鍵盤只輸出數字：骨架已實作，實機確認
- 模式指示：每個前端都能看到目前模式
- 讀音提示框：Windows 與 macOS 自繪浮動視窗
- 確認失焦／切換輸入法時不遺失、不重複（[ISSUE-0005](../issues/0005-focus-out-commit-policy.md)）
- 清償各測試版的實機下載安裝檢查（Windows 的 zip（beta.11）與 macOS 的 `.pkg`（beta.12）實際下載安裝過，兩者也都從設定視窗更新過，Ubuntu 的 `.deb` 還沒有），並將主流應用程式（Electron／VS Code、Chrome／Edge、Office、終端機）的基礎組字與送出相容性驗證前移至 M1 收斂

完成條件：四個前端（Windows、IBus、Fcitx5、macOS）各有一份完整實機驗證紀錄（devlog），golden 測試對應的行為在實機上一致。

## M2 詞庫與轉換引擎

- 詞庫資料管線：只用 [data-sources](../data-sources.md) 審過的來源；建置期轉成唯讀二進位格式（mmap）與 CNS11643 字音校對補字
- 轉換：音節 → 詞圖（DAG）→ 最佳路徑（unigram／詞 bigram，[ADR-0031](../adr/0031-word-bigram.md) 程式與 `data/bigram/` 已完成、評測 346／420）；逐字修正
- 基礎編輯鍵（`Delete`／`Home`／`End`）、候選雙向翻頁（`PageUp`／`PageDown`／`Shift+Space`）與左文脈候選排序（[ADR-0032](../adr/0032-editing-keys-and-candidate-navigation.md) 已接受與實作、[ISSUE-0016](../issues/0016-editing-keys-and-candidate-paging.md) 已解決；macOS 2026-12-14 已編譯並實測部分按鍵，其他按鍵與 Windows、Linux 的實機待測）
- C ABI 與 `te-core` API 擴充：候選清單、游標、選字
- 四個前端的候選窗（四個前端都已實作；Windows、macOS 已實機確認，IBus／Fcitx5 待實機確認）
- 以標準函式庫實作 `cargo bench -p te-data` 校正延遲目標（[ADR-0015](../adr/0015-conversion-evaluation-and-latency.md)，不加 criterion）；每鍵效能優化（[ISSUE-0018](../issues/0018-per-key-double-render-and-wants-key-clone.md) 已解決：`preedit_with_cursor`、轉換接著上一次算；`wants_key` 的拷貝量過不是瓶頸，不改）
- 擴充轉換與混打評測集至 500+ 句，並加入隨機測試（2026-12-23 完成：轉換 420 句、混打 213 句；隨機測試用標準函式庫自己寫，沒有加 `proptest` 與 `cargo-fuzz`）

完成條件：常用句子轉換正確率有可重現的評測集與數字（含 bigram 入庫門檻 ≥ 127／140）；P99 延遲 < 5 ms 達標。

## M3 智慧注音／英文判斷（核心差異）

- 按鍵序列同時以注音與英文解析並評分（讀音前綴判斷、中文後空白、英文／數字接注音切分、英文段提示已實作，[ADR-0017](../adr/0017-smart-english-detection.md)、[ADR-0018](../adr/0018-space-after-chinese.md)、[ADR-0019](../adr/0019-split-english-before-zhuyin.md)、[ADR-0021](../adr/0021-zhuyin-after-english.md)）
- 英文詞表（SCOWLv2 size 50 已內嵌）
- 英文單字選詞與自動完成（[ADR-0038](../adr/0038-english-word-selection.md) 已接受）：英文段按 ↓ 開英文候選，補全先顯示在讀音提示框、Tab 或組字結尾的 → 接受，詞頻先用 SCOWLv2 分級；之後與中文的下一字建議、聯想詞統一介面（F-06）
- 避開智慧輸入法常見的問題：數字／時間／版號誤轉保護（`1945`、`3:30`、`v1.2`）、bigram `<NUM>`／`<ENG>` 虛擬前詞，以及智慧猜錯時的一鍵反悔轉英機制（[ISSUE-0017](../issues/0017-mixed-number-misconversion-and-escape.md)；`Action::CommitRaw` 已隨 [ADR-0042](../adr/0042-code-mode.md) 實作，數字保護與 ↓ 候選裡的原本數字已隨 [ADR-0044](../adr/0044-numbers-in-smart-mode.md) 實作，`<NUM>` 詞對已隨 [ADR-0045](../adr/0045-number-word-pairs.md) 實作，英文後面選的詞已隨 [ADR-0046](../adr/0046-learned-words-after-english.md) 記在 `<ENG>`，詞庫的 `<ENG>` 詞對等合適的語料）
- 開發者 Code 模式（[ADR-0042](../adr/0042-code-mode.md) 已接受）：作為疊加層支援 IDE／終端機／自訂 App 自動開啟（`code_mode_*` 與 `*` 萬用字元、`:smart`/`:english`）、識別字鎖定與半形標點保護、不阻塞 IDE 成對括號、Vim 友善 `Esc`／`Ctrl+[` 切英，以及跨平台選單就地釘選與三平台設定介面 App 選擇器（核心、C ABI、macOS／Linux／Windows 程式碼與自動化測試已完成；Windows 與 macOS 的 VS Code、macOS 的終端機以模擬按鍵打過（2026-12-23）；其他 IDE、選單就地釘選、安裝後的 App 選擇器與 Linux 桌面的實機未驗證）
- 可選「中英之間加空白」設定（盤古之白，預設關閉，F-22；[ADR-0057](../adr/0057-space-between-chinese-and-english.md) 已接受，核心與三個設定視窗已實作）

完成條件：中英混打評測集達到設定的準確率（包含顯著提升 `number` 類別準確度）；混打 golden 測試覆蓋主要情境。

## M4 使用者詞庫與符號

- 自動學習、自訂詞（[ADR-0025](../adr/0025-user-dictionary-and-learning.md)，本體內建、預設開啟）：2026-12-11 做完核心、存檔、`learning` 設定與四個前端（測試涵蓋）；同日加上清除記住的詞、整個 te.ime 資料夾共用給 Store app、讀音判斷看使用者詞庫（[ADR-0026](../adr/0026-forgetting-and-the-shared-folder.md)），待完整實機確認
- 上下文改選記憶、邏輯時鐘衰減權重（參考 UOM／POM）與 `Shift+←/→`＋`Enter` 就地加詞、`Shift+Delete` 候選窗刪詞鍵（[ADR-0033](../adr/0033-context-override-and-decay-learning.md) 已接受並完成核心／同步實作與測試；上下文記憶、忘詞與就地加詞已在測試視窗或虛擬螢幕驗證，範圍見[需求](requirements.md) F-20，時間衰減與 Linux 桌面未驗證）
- 匯入微軟注音／小麥注音／新酷音使用者詞庫、詞庫編輯器：做成獨立程式外掛（ADR-0024）
- `` ` `` 符號選單、Emoji 候選、Ctrl+符號全形標點（已完成）、快捷文字與日期／數字金額巨集
- 其他注音鍵盤配置：倚天 41、IBM 與自訂鍵盤檔照 [ADR-0037](../adr/0037-zhuyin-layouts-and-punctuation-maps.md)（客製化第三期），倚天 26、許氏、漢語拼音延後另開 ADR；全形／半形切換已實作（[ADR-0034](../adr/0034-punctuation-width.md)，beta.5）；簡繁輸出切換
- 設定機制（核心設定 API + 各平台設定介面）：共用設定檔、核心與 C ABI、Windows 設定視窗已完成（2026-12-10，[ADR-0023](../adr/0023-user-settings.md)）；macOS 設定視窗（2026-12-11，[ADR-0029](../adr/0029-macos-settings-window.md)，實機確認）；Linux 的 GTK 4 設定程式（2026-12-12，[ADR-0030](../adr/0030-linux-settings-window.md)，容器建置、虛擬螢幕操作與 Fcitx5 設定工具入口通過，桌面未確認）

## M5 發佈

- Linux：.deb（PPA）、AUR；macOS：Developer ID 簽章 + 公證的 .pkg、Universal Binary、Homebrew cask；Windows：程式碼簽章（評估 SignPath.io 等開源方案）的安裝程式（x64、x86 與 Windows on Arm ARM64）、winget
- 當機處理政策（[ADR-0053](../adr/0053-crash-policy.md) 已接受，2026-12-23 實作，四個前端出錯後的畫面 2026-12-24 在測試程式與虛擬螢幕確認；從輸入法選單操作時的問題在 2026-12-25 修正（[ISSUE-0031](../issues/0031-menu-action-after-panic.md)）；剩安裝後的版本、真的應用程式與 Linux 桌面的實機確認）
- 更新 te.ime 與外掛：在設定視窗檢查與安裝（Windows 與 macOS 已完成，2026-12-24 在實機更新過）、開發版、背景下載、外掛自動更新，分三期；夜間安裝等 Windows 有程式碼簽章或 macOS 改變安裝位置（[ADR-0051](../adr/0051-automatic-updates.md) 已接受）
- `te-core` 編譯為 WebAssembly 提供 GitHub Pages 線上試打 Demo 與重現沙盒
- 使用者詞庫跨 app 寫入時，評估 Windows 改為行程外伺服器（ADR-0008 的考慮選項）
- 授權與 REUSE 檢查、cargo-deny：2026-12-10 提前加入 CI（[ADR-0022](../adr/0022-license-compliance-checks.md)）；發佈時以 `reuse spdx` 產生安裝檔與發行版套件的授權清單

## 外掛與同步（[ADR-0024](../adr/0024-extensions-and-sync.md)，2026-12-11 加入）

本體只維持基礎功能；額外功能由使用者自行選擇安裝外掛。外掛只有兩種：資料包（不含程式）與獨立程式（在輸入法以外的行程執行），不做行程內的程式外掛。不綁定在某個里程碑後面，依下面的順序做：

1. 使用者詞庫能存檔（M4，ADR-0025）：同步與編輯器都要先有固定的檔案格式。2026-12-11 完成（測試涵蓋）
2. 資料包的描述檔、資料夾與載入：原本等第一個需要資料包的功能（M4），維護者 2026-12-11 要求實作 ADR-0024 時一起做（[ADR-0027](../adr/0027-plugin-descriptor-and-data-packs.md)，測試涵蓋、macOS 設定開關已確認）；2026-12-17 資料包也能加英文詞（`english_phrases`，[ADR-0043](../adr/0043-plugin-distribution-and-management.md)，測試涵蓋、實機打字未驗證）
3. 跨裝置同步外掛：同步設定與使用者詞庫；後端是使用者自建的 hub（在一台常開的電腦上代管、獨立執行、或部署到使用者自己的 Cloudflare Worker，參考 Token Monitor）與使用者自己的雲端資料夾（OneDrive、iCloud Drive、Dropbox、Google Drive、Syncthing）；使用者詞庫上傳前在裝置上加密。2026-12-11 做了命令列的 `te-sync`（[ADR-0028](../adr/0028-sync-plugin.md) 已接受，測試涵蓋、Windows 上手動跑過資料夾與 hub）。2026-12-17 加上：作業系統憑證庫（Windows DPAPI／macOS Keychain／Linux Secret Service）保存金鑰、選擇性同步與只留在本機的設定（`local_settings`）、登入後背景同步（`autostart`）、三平台設定視窗「外掛」分頁的「設定同步…」對話框，以及隨 release 發佈的外掛 `.zip`（不放進本體安裝檔）。已驗證：單元測試、Windows DPAPI、三平台建置；2026-12-18 在 Windows 安裝版以兩組暫存資料夾模擬兩台裝置，跑過資料夾與自架 hub 的同步與設定視窗的同步流程，並修正一般使用者無法建立背景排程的問題（[ISSUE-0019](../issues/0019-windows-background-sync-schedule-denied.md)）；2026-12-22 Windows 與 Mac 兩台實際裝置經自架 hub（VPN 連線）互傳自訂詞，macOS 的對話框、鑰匙圈與背景同步也一併確認（[ISSUE-0023](../issues/0023-sync-connection-and-window.md)）；未驗證：Linux Secret Service、重新登入後的背景同步、直接連區網位址、雲端硬碟、部署後的 Worker，以及真的 Linux 桌面上的對話框操作
4. 獨立程式外掛與官方資料包：詞庫編輯器、匯入微軟注音／小麥注音／新酷音使用者片語、更新提醒（研究 12）；官方科技開發者詞表資料包、簡繁對照資料包、評估破音字注音變體（IVS）資料包
5. 設定程式裡的外掛管理（列出、啟用、移除，顯示授權；[ADR-0043](../adr/0043-plugin-distribution-and-management.md)）：三平台已有清單、開關、開啟外掛資料夾、顯示授權與說明、從資料夾安裝與移除（Phase 0，macOS 實機確認）；外掛的標準 `.zip` 隨 release 發佈（Phase 1，v0.1.0-beta.7 第一次隨 release 發佈）；`te-plugin` 指令與設定視窗的「瀏覽官方與已驗證外掛…」（Phase 2–3，三平台建置與測試通過；macOS 2026-12-22 實機操作過，Windows 與 Linux 的桌面操作未驗證）。官方目錄 repo `Twcat0503/te.ime-plugins` 2026-12-17 已建立（目錄與 CI 驗證通過），v0.1.0-beta.7 發佈後已登錄 `te-sync`（三平台）與範例資料包，v0.1.0-beta.10 發佈後加上開發者縮寫 `dev-terms`

完成條件：每種外掛至少一個在三個平台實際安裝、移除後本體行為不變；同步外掛在兩台不同平台的裝置之間，經由兩類後端各同步過一次設定與使用者詞庫。

## 客製化（[ADR-0035](../adr/0035-keymap-actions-and-presets.md)～[ADR-0038](../adr/0038-english-word-selection.md)，2026-12-14 加入）

維護者 2026-12-14 決定：所有功能都要有進階選項，讓使用者自訂輸入方式與按鍵對應、自行錄製快捷鍵，並加入英文單字選詞（[研究 18](../research/18-customization-and-english-word-selection.md)）。預設行為不變。分四期，第四期可以和第二、三期平行：

1. 按鍵動作對照、內建風格、衝突與系統保留鍵的檢查、防呆與重設、選字鍵與候選窗選項、新按鍵的 C ABI 與四個前端（ADR-0035）。
2. 三個設定視窗改成分頁、Windows 的快捷鍵錄製、設定問題的提示列、匯出匯入（[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md)）。
3. macOS 在設定視窗改按鍵與錄製快捷鍵（維護者 2026-12-22 要求列入，同日已實作並在 Mac 安裝後以模擬鍵盤確認，實體鍵盤未驗證，見 [TODO](../../TODO.md)）、macOS 的匯出匯入（同日已實作）、Linux 的快捷鍵錄製與匯出匯入（2026-12-22 已實作並在容器的虛擬螢幕確認，桌面實機未驗證）；倚天 41、IBM 與自訂鍵盤檔；自訂標點與修飾鍵標點（ADR-0036、ADR-0037）。
4. 英文單字選詞、自動完成、英文學習詞、關閉智慧轉英（ADR-0038）。

完成條件：預設設定下所有 golden 測試與評測結果不變；每一期的設定能在設定視窗與設定檔改，改了之後在 Windows 實機打字確認；macOS、Linux 的錄製與按鍵在實機確認，做不到的標「未驗證」。

## M6 打磨

- 自動刪除贅字、修正替換選單
- 隱私與效能審查、無障礙（Windows UIA／macOS VoiceOver 自繪候選窗報讀）與混合多螢幕、Electron／Chromium／終端機深度相容性清單
- Windows：觸控鍵盤、`ITfTextLayoutSink` 版面追蹤、`VK_PACKET`、全螢幕遊戲的 UI-less 模式（`ITfCandidateListUIElement`）、UAC 安全桌面，以及調查 Win11「設定 → 鍵盤選項」顯示條件
- 遠期探索：外掛式可替換進階 N-gram 語法資料包（類似 Rime Octagram）與選配本機輕量 AI（SLM／ONNX）獨立校對行程（維持本體不連網與 P99 < 5 ms）
