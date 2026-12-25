# 決策紀錄（ADR）

記錄「不容易回頭」的技術或產品決策：為什麼這樣選、考慮過什麼、代價是什麼。

- 新增：`uv run scripts/logtool.py new adr <slug> --title "標題" --scope core`（沒有 uv 時改用 `python3`）
- 狀態流程：提議中 → 已接受；被新決策取代時改為「已取代」，並在「取代」欄填新 ADR 編號；不再適用改為「已棄用」
- 已接受的 ADR 不改寫內容，要變更就開新的 ADR 取代它
- 範圍（scope）：core、dict、macos、ibus、fcitx5、windows、infra、docs
- 下表由 `logtool.py index` 自動產生，請勿手改

<!-- logtool:index:start -->
| 編號 | 標題 | 狀態 | 日期 |
| --- | --- | --- | --- |
| [ADR-0001](0001-rust-core-c-abi.md) | 共用核心採 Rust，經 C ABI 提供給各平台 | 已接受 | 2026-12-03 |
| [ADR-0002](0002-native-thin-frontends.md) | 各平台原生薄殼前端：macOS SwiftPM + InputMethodKit、Linux IBus 優先 + Fcitx5 | 已接受 | 2026-12-03 |
| [ADR-0003](0003-smart-and-english-modes.md) | 輸入模式：智慧注音／英文 + 純英文，單按 Shift 切換 | 已接受 | 2026-12-03 |
| [ADR-0004](0004-license-clean-data.md) | 授權乾淨策略：自寫引擎、不用 ND／非商用資料、詞庫來源逐項登記 | 已接受 | 2026-12-03 |
| [ADR-0005](0005-runtime-logging.md) | Runtime log：log facade + C callback 橋接各平台原生 log，預設不記錄輸入內容 | 已接受 | 2026-12-03 |
| [ADR-0006](0006-project-records.md) | 開發紀錄分類與 logtool 自動檢查 | 已接受 | 2026-12-03 |
| [ADR-0007](0007-project-license-apache-2.md) | 專案授權採用 Apache-2.0 | 已接受 | 2026-12-03 |
| [ADR-0008](0008-windows-tsf-frontend.md) | Windows 前端：Rust + windows-rs 的 TSF 輸入法（行程內 DLL） | 已接受 | 2026-12-05 |
| [ADR-0009](0009-windows-closed-keyboard.md) | Windows 前端：輸入法關閉時的切換行為 | 已接受 | 2026-12-06 |
| [ADR-0010](0010-m2-dictionary-sources.md) | M2 詞庫來源 | 已接受 | 2026-12-06 |
| [ADR-0011](0011-dictionary-format-and-conversion.md) | 詞庫格式與轉換：音節編碼、唯讀二進位詞庫、unigram 最佳路徑 | 已接受 | 2026-12-06 |
| [ADR-0012](0012-mcbopomofo-import.md) | 小麥注音資料的匯入規則 | 已接受 | 2026-12-06 |
| [ADR-0013](0013-builtin-dictionary.md) | 內建詞庫：建置時轉換並嵌入二進位 | 已接受 | 2026-12-06 |
| [ADR-0014](0014-candidates-and-correction.md) | 候選清單與逐字修正：組字游標、候選範圍、選字鍵、固定選字 | 已接受 | 2026-12-06 |
| [ADR-0015](0015-conversion-evaluation-and-latency.md) | 轉換評測集與每鍵延遲量測 | 已接受 | 2026-12-07 |
| [ADR-0016](0016-beta-release-packaging.md) | Beta 發佈：安裝檔格式與發佈流程 | 已接受 | 2026-12-08 |
| [ADR-0017](0017-smart-english-detection.md) | 智慧注音／英文判斷：讀音前綴規則 | 已接受 | 2026-12-08 |
| [ADR-0018](0018-space-after-chinese.md) | 智慧模式中文後的 Space：加入空白到組字區 | 已接受 | 2026-12-08 |
| [ADR-0019](0019-split-english-before-zhuyin.md) | 英文後直接接注音時切開 | 已接受 | 2026-12-08 |
| [ADR-0020](0020-chinese-punctuation.md) | 智慧模式的中文標點 | 已接受 | 2026-12-09 |
| [ADR-0021](0021-zhuyin-after-english.md) | 英文後接注音：Shift 開頭的字、Backspace 與讀音提示 | 已接受 | 2026-12-10 |
| [ADR-0022](0022-license-compliance-checks.md) | 授權合規檢查：REUSE 與 cargo-deny | 已接受 | 2026-12-10 |
| [ADR-0023](0023-user-settings.md) | 使用者設定：共用的純文字設定檔 | 已接受 | 2026-12-10 |
| [ADR-0024](0024-extensions-and-sync.md) | 擴充架構：本體維持基礎，以資料包與獨立程式外掛擴充 | 已接受 | 2026-12-11 |
| [ADR-0025](0025-user-dictionary-and-learning.md) | 使用者詞庫與自動學習 | 已接受 | 2026-12-11 |
| [ADR-0026](0026-forgetting-and-the-shared-folder.md) | 清除記住的詞、te.ime 資料夾共用給 Store app、讀音判斷看使用者詞庫 | 已接受 | 2026-12-11 |
| [ADR-0027](0027-plugin-descriptor-and-data-packs.md) | 外掛描述檔與資料包 | 已接受 | 2026-12-11 |
| [ADR-0028](0028-sync-plugin.md) | 跨裝置同步外掛 te-sync：快照、合併、加密與傳輸 | 已接受 | 2026-12-11 |
| [ADR-0029](0029-macos-settings-window.md) | macOS 設定視窗與共用的設定編輯介面 | 已接受 | 2026-12-11 |
| [ADR-0030](0030-linux-settings-window.md) | Linux 設定程式：IBus 與 Fcitx5 共用一個 GTK 4 視窗 | 已接受 | 2026-12-12 |
| [ADR-0031](0031-word-bigram.md) | 詞 bigram：以前後文選詞、內建詞對資料與來源 | 已接受 | 2026-12-13 |
| [ADR-0032](0032-editing-keys-and-candidate-navigation.md) | 基礎編輯鍵、候選雙向翻頁與左文脈候選排序 | 已接受 | 2026-12-13 |
| [ADR-0033](0033-context-override-and-decay-learning.md) | 上下文改選記憶、時間衰減權重與就地加刪詞 | 已接受 | 2026-12-13 |
| [ADR-0034](0034-punctuation-width.md) | 智慧模式標點的全形／半形、個別符號與切換快捷鍵 | 已接受 | 2026-12-14 |
| [ADR-0035](0035-keymap-actions-and-presets.md) | 按鍵動作對照、內建風格與防呆 | 已接受 | 2026-12-14 |
| [ADR-0036](0036-settings-tabs-and-shortcut-recording.md) | 設定視窗分頁、快捷鍵錄製與設定的匯出匯入 | 已接受 | 2026-12-14 |
| [ADR-0037](0037-zhuyin-layouts-and-punctuation-maps.md) | 注音鍵盤配置與自訂標點對照 | 已接受 | 2026-12-14 |
| [ADR-0038](0038-english-word-selection.md) | 英文單字選詞與自動完成 | 已接受 | 2026-12-14 |
| [ADR-0039](0039-keymap-default-preset-and-shift.md) | 按鍵對照的補充：預設風格的名稱、Shift 的比對與動作的順序 | 已接受 | 2026-12-14 |
| [ADR-0040](0040-mac-keyboard-preset.md) | Mac 鍵盤的按鍵風格與 macOS 的預設風格 | 已接受 | 2026-12-16 |
| [ADR-0041](0041-mac-punctuation-preset-and-letter-tone-protection.md) | Mac 標點風格（macOS 預設）、字母聲調鍵保護與非 ANSI 鍵碼對應 | 已接受 | 2026-12-17 |
| [ADR-0042](0042-code-mode.md) | Code 模式（開發者友善輸入與 App 自動切換） | 已接受 | 2026-12-17 |
| [ADR-0043](0043-plugin-distribution-and-management.md) | 外掛分發、安裝、移除與資料包擴充 | 已接受 | 2026-12-17 |
| [ADR-0044](0044-numbers-in-smart-mode.md) | 智慧模式的數字：數字鍵音節還原成數字 | 已接受 | 2026-12-18 |
| [ADR-0045](0045-number-word-pairs.md) | 數字前後的詞對 | 已接受 | 2026-12-19 |
| [ADR-0046](0046-learned-words-after-english.md) | 英文後面記住的詞 | 已接受 | 2026-12-19 |
| [ADR-0047](0047-developer-abbreviations-with-digits.md) | 智慧注音裡含數字的英文縮寫 | 已接受 | 2026-12-20 |
| [ADR-0048](0048-game-mode-minecraft.md) | 遊戲模式：在 Minecraft 等遊戲裡不切換輸入法 | 已接受 | 2026-12-20 |
| [ADR-0049](0049-learned-words-in-context.md) | 記住的詞看左右文，單字和詞庫競爭 | 已接受 | 2026-12-22 |
| [ADR-0050](0050-learned-words-when-the-next-differs.md) | 記住的詞在右邊不同時，用自己的分數競爭 | 已接受 | 2026-12-22 |
| [ADR-0051](0051-automatic-updates.md) | 更新 te.ime 與外掛：設定視窗、背景下載與夜間安裝 | 已接受 | 2026-12-23 |
| [ADR-0052](0052-learned-character-strength.md) | 記住的單字依選過的次數靠近最常用的字 | 已接受 | 2026-12-23 |
| [ADR-0053](0053-crash-policy.md) | 當機處理：不讓 panic 穿過邊界、資訊只留本機 | 已接受 | 2026-12-23 |
| [ADR-0054](0054-macos-settings-toolbar-and-sdk.md) | macOS 設定視窗的工具列分頁與建置用的 SDK | 已接受 | 2026-12-25 |
| [ADR-0055](0055-linux-apt-repository.md) | Linux 的 apt 套件庫 | 已接受 | 2026-12-25 |
| [ADR-0056](0056-windows-installed-apps.md) | Windows 的「已安裝的應用程式」 | 已接受 | 2026-12-26 |
| [ADR-0057](0057-space-between-chinese-and-english.md) | 中文與英文之間自動加空白 | 已接受 | 2026-12-26 |
<!-- logtool:index:end -->
