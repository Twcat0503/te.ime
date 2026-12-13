# te.ime 研究報告：專案現況盤點、計畫缺口與 2025–2026 社群／官方輸入法對照

- 研究範圍：截至 `v0.1.0-beta.4`（commit `88b249c`）之 `te.ime` 程式碼規模、各里程碑實機驗證狀態、現有計畫與架構缺口；對照 2025–2026 年社群與官方注音／中文輸入法（小麥注音、唯音輸入法 vChewing、新酷音 libchewing／`windows-chewing-tsf`、Rime 中州韻、晶晶輸入法 ZingIME、華碩智慧輸入法、微軟注音、macOS 內建注音、自然輸入法）的關鍵機制與趨勢，提出分階段修正案。
- 研究日期：2026-12-13（專案與網路來源存取日皆為 2026-12-13）
- 研究性質：主代理直接盤點本 repo 原始碼、測試、評測基準、ADR、issue 與 devlog，並搭配網路檢索對照 2025–2026 年各輸入法專案之公開文件與版本更新。
- 可信度：【已驗證】主代理直接讀本 repo 原始碼、文件、benchmark 與 `logtool` 輸出；【搜尋摘要】網路檢索結果摘要與官方簡介頁整理；【推論】由已驗證事實與架構約束推出的判斷與路線建議。
- 本報告提出的修正案除 [ADR-0032](../adr/0032-editing-keys-and-candidate-navigation.md) 與 [ADR-0033](../adr/0033-context-override-and-decay-learning.md) 已開立為「提議中」外，其餘項目實作前仍應依既有原則開立 ADR 或登記 [data-sources](../data-sources.md)。

## 結論

1. **產品定位精準，正好卡中市場空白**：目前沒有任何一款同時具備「開源免費（Apache-2.0）＋ 授權完全乾淨 ＋ Windows／macOS／Linux 三平台行為一致 ＋ 華碩式免切換中英混打 ＋ 本體永遠不連網 ＋ 端對端加密跨裝置同步」的注音輸入法。【搜尋摘要】【推論】
2. **核心極為精實，但實機驗證債已超前**：`te.ime` 累計約 2.5 萬行程式碼（[te-core](../../core/te-core/Cargo.toml) 僅依賴 `log`），已發出四個 beta，但 **Linux（IBus／Fcitx5）桌面實機驗證仍為 0%**，Windows 僅在記事本驗證核心項目、beta 安裝檔亦未在實機走完安裝，ADR-0031 的詞對資料也尚未進 repo。【已驗證】
3. **計畫與實作文件已出現漂移**：[需求規格](../planning/requirements.md)、[架構總覽](../architecture/overview.md) 與 [TODO](../../TODO.md) 仍有數處停留在 M1/M2 早期描述（例如仍寫 macOS 無候選窗、Linux 沒做設定視窗、Smart 只組注音）。【已驗證】
4. **演算法與體驗有明確追趕空間**：社群主力已推進至上下文改選記憶＋時間衰減（vChewing POM／小麥注音 UOM）、Rust＋bigram＋左文脈候選排序＋Windows on Arm＋UI-less 遊戲模式（libchewing 0.14／`windows-chewing-tsf` 26.x）、外掛語法模型（Rime Octagram）與離線混打補全／錯字修正（ZingIME 2.x）。`te.ime` 應在不破壞「核心僅限純統計與極低延遲、本體永不連網」的原則下分階段補齊。【搜尋摘要】【推論】

## 一、專案現況盤點（截至 `v0.1.0-beta.4` / `88b249c`）

### 1.1 程式碼規模與相依盤點

| 模組 | 檔案數 | 程式碼行數 | 說明 | 可信度 |
| --- | ---: | ---: | --- | --- |
| `core/te-core`（含 `tests/golden.rs`） | 13 | 8,546 | 狀態機、大千鍵盤、詞庫 v2＋bigram、中英判斷／切分、使用者詞庫、設定、外掛；外部依賴只有 `log` | 【已驗證】 |
| `core/te-capi` | 2 | 2,189 | 靜態庫 C ABI 與 cbindgen 產生的 `te_ime.h` | 【已驗證】 |
| `core/te-dict`＋`core/te-data` | 9 | 1,936 | 建庫／匯入／詞對計數／評測；內建詞庫 v2（5.65 MB，暫無詞對）＋SCOWLv2 size 50（70,631 字，0.6 MB） | 【已驗證】 |
| `frontends/windows`（含 `settings`） | 27 | 6,467 | Rust + `windows-rs` 0.101.0 TSF DLL（x64/x86）＋ Win32 `te-settings.exe` | 【已驗證】 |
| `frontends/macos` | 17 | 1,836 | SwiftPM + InputMethodKit + 原生毛玻璃 `HintPanel` + SwiftUI 設定視窗 | 【已驗證】 |
| `frontends/ibus`／`fcitx5`／`linux/settings` | 13 | 1,471 | C IBus engine、C++17 Fcitx5 addon（含 `ExternalOption`）、共用 GTK 4 設定視窗 | 【已驗證】 |
| `plugins/sync`（含 Cloudflare Worker） | 11 | 2,667 | 獨立程式 `te-sync`（`argon2`、`chacha20poly1305`），資料夾／自建 Hub／Worker 三種後端 | 【已驗證】 |

### 1.2 里程碑真實完成度（區分「已驗證」與「未驗證」）

| 里程碑 | 目前狀態 | 已驗證項目 | 已實作但未驗證／未收尾 | 尚未實作 |
| --- | --- | --- | --- | --- |
| M0 規劃與骨架 | 已完成 | 研究 01–07、核心與前端骨架、Docker/CI、logtool、Apache-2.0 | — | — |
| M1 實機打字 | 未收斂 | Windows 記事本基本組字／轉換／候選／單按 Shift／Ctrl+A；macOS 原生候選窗／徽章／⌘A／Shift 大小寫；REUSE 與 `cargo-deny` | Linux（IBus／Fcitx5）實機 0%（[ISSUE-0015](../issues/0015-linux-frontends-hands-on.md)）；Windows 非記事本 app、32 位元、混合 DPI、右鍵選單完整項、Ctrl+Space（[ISSUE-0010](../issues/0010-windows-frontend-hands-on.md)）；macOS 完整檢查清單（[ISSUE-0008](../issues/0008-macos-keys-shortcuts-mode.md)）；beta.1–4 實機下載安裝 | [ISSUE-0003](../issues/0003-asus-ux-hands-on-check.md) 華碩並排實測；[ISSUE-0004](../issues/0004-fcitx5-shift-trigger-conflict.md) Fcitx5 左 Shift 衝突定案；macOS 選單列即時模式圖示 |
| M2 詞庫與轉換 | 差最後一哩 | unigram 評測 119/140（85.0%，WER 2.6%，一般句 P99 11–29 µs）；ADR-0031 bigram v2 程式與單元／golden 測試（本機實測 127/140，WER 1.6%，100 音節 P99 1.36 ms） | `data/bigram/` 詞對入庫、CC BY 4.0 授權檔與打包、`te-data` 嵌入詞對；最新核心改動之容器驗證（Docker 卡在 Created） | CNS11643 字音校對補字；使用者上下文改選記憶 |
| M3 智慧混打 | 核心完成一半 | 讀音前綴判斷、中文後空白、SCOWLv2 英文／數字接注音切分、Shift 開頭與英文段提示（記事本／macOS 實測；混打評測 72/86） | Linux 實機打字；單字母＋Space 規格定案 | 下一字建議與灰框自動完成（F-06）、聯想詞、數字保護、一鍵反悔轉英 |
| M4 學習／設定／符號 | 基礎超前、符號空白 | 使用者詞庫＋自動學習核心、三平台設定介面、資料包外掛；macOS 設定與學習實機確認；Windows 記事本初次學詞確認 | Windows 跨 app／重開／Store app 讀取／清除按鈕實機；Linux 設定視窗桌面實機；`te-sync`（[ADR-0028](../adr/0028-sync-plugin.md) 仍提議中，未跑真實雲端與 Worker） | `` ` `` 符號選單（F-09）、快捷文字（F-12）、簡繁切換、Emoji 候選、其他注音鍵盤（F-13）、全半形（F-14）、片語匯入與編輯器、外掛授權顯示與安裝移除 |
| M5 發佈 / M6 打磨 | 初期 | 未簽章三平台 beta 自動發佈管線 | — | 程式碼簽章／公證、正式安裝程式與套件庫、當機與更新政策 ADR、UI-less 遊戲模式、觸控鍵盤、安全桌面、ARM64、無障礙 |

## 二、現有計畫與架構的具體缺口

1. **實機驗證債與相容性風險後置**：四個 beta 都未經過主流桌面完整驗收，且「Electron／Chromium／終端機／遊戲相容性」被排在 M6。這類底層 TSF／IMK／Wayland 限制一旦觸發，常會回頭牽動核心介面與 C ABI，建議前移至 M1 收斂與 M2/M3 平行驗證。【已驗證】【推論】
2. **文件狀態漂移**：[requirements.md](../planning/requirements.md)、[overview.md](../architecture/overview.md) 與 [TODO.md](../../TODO.md) 部分條目仍停留在早期階段描述。【已驗證】
3. **基礎編輯鍵與雙向翻頁缺漏（[ISSUE-0016](../issues/0016-editing-keys-and-candidate-paging.md)）**：[key.rs](../../core/te-core/src/key.rs) 的 `Key` 缺乏 `Delete`、`Home`、`End`、`PageUp`、`PageDown`，[engine.rs](../../core/te-core/src/engine.rs) 候選窗只能以 `Space` 單向翻頁，且開啟候選窗時尚未結合 bigram 做左文脈排序。【已驗證】
4. **學習詞缺乏上下文與時間衰減**：[user_dict.rs](../../core/te-core/src/user_dict.rs) 與 [convert.rs](../../core/te-core/src/convert.rs) 目前對最近選過的詞永久加 `0.5` 勝出且只認讀音本身：偶然選錯會長期汙染第一順位，也無法表達「某詞之後偏好哪個字」。【已驗證】
5. **數字混打誤轉與無反悔路徑（[ISSUE-0017](../issues/0017-mixed-number-misconversion-and-escape.md)）**：`eval/mixed.tsv` 的 `number` 類僅 11/17（64.7%），`1945`、`18 `、`10 ` 碰撞成中文、`3:30` 變 `3：30`、`1999元`/`第2名` 因數字切斷上下文錯字；且猜錯（如 `up`、`gpt4`）沒有一鍵轉英功能。此外，140 句／86 句評測集規模仍偏小，單句變動即影響 0.7%，容易過度擬合。【已驗證】【推論】
6. **每鍵重複轉換與拷貝成本（[ISSUE-0018](../issues/0018-per-key-double-render-and-wants-key-clone.md)）**：`te-capi`、`frontends/windows/src/tip.rs` 與 `te-dict/src/eval.rs` 分別呼叫 `preedit()` 與 `cursor()`，使每鍵重跑兩次完整 Viterbi；Windows 的 `wants_key()` 則每鍵深拷貝整顆 `Engine`。【已驗證】
7. **跨平台硬體、遊戲模式與無障礙缺口**：缺 Windows on Arm（ARM64）與 macOS Universal Binary；Windows 缺 `ITfTextLayoutSink`、`VK_PACKET`、UI-less 遊戲模式與 Win11 鍵盤選項入口；自繪候選窗缺 UIA／VoiceOver 無障礙支援；`te-sync` 金鑰明文存於 `sync.ini` 且無 GUI／未納入安裝檔。【已驗證】【推論】

## 三、2025–2026 社群與官方輸入法橫向比較

| 輸入法 | 平台與授權 | 語言模型與學習機制 | 指標性功能（值得借鏡） | 對 `te.ime` 的啟示 | 可信度 |
| --- | --- | --- | --- | --- | --- |
| 小麥注音 McBopomofo（v3.0–3.1） | macOS／Linux（Fcitx5）／ChromeOS／Web；MIT | Unigram＋UOM（使用者覆寫模型，帶上下文記憶） | v3.0 破音字注音變體（IVS）、v3.1 多語拼音（日韓）、`Shift+左右` 就地加詞、日期／羅馬數字巨集、`h/j/k/l` 選字、VoiceOver、內建詞庫推導聯想詞 | UOM 上下文覆寫、就地加詞、聯想詞推導與 VoiceOver 相容性最容易融入 `te.ime` 架構 | 【搜尋摘要】 |
| 唯音輸入法 vChewing（v4.x，原威注音） | macOS 專屬；MulanPSL-2.0（部分 LGPL） | Homa DAG 引擎＋POM（洞察覆寫模型：偽二次多項式時間衰減記憶） | POM 漸退機制防短期誤選汙染、就地加詞／刪詞（`Shift+←/→+Enter/BkSp`）、混打回退、原生感候選窗、App Sandbox、CIN 磁帶模式、繁簡分庫 | 時間衰減記憶與就地加刪詞可直接補齊 `ADR-0025` 的空白 | 【搜尋摘要】 |
| 新酷音 libchewing 0.14＋`windows-chewing-tsf` 26.x | Windows／Linux；LGPL-2.1+ | Rust 重寫＋CC BY 4.0 bigram＋左文脈候選排序＋使用者 boosting（-100~100） | Windows on Arm、強化 UI-less 全螢幕遊戲相容（如 Minecraft）、空白鍵快選前 5 詞、短打縮寫、Slint UI 詞庫編輯器 | 左文脈候選排序、ARM64、UI-less 遊戲模式是 Windows 端重要對標項 | 【搜尋摘要】 |
| Rime 中州韻（霧凇＋萬象 Octagram） | Win／Mac／Linux／行動端；BSD-3-Clause | Octagram 外掛語法模型（`.gram`） | 外掛式語言模型資料包、Lua 擴充（日期／計算機／Emoji）、東風破配方、每機快照合併同步 | 「外掛可替換進階語法模型資料包」高度契合 `ADR-0024` | 【搜尋摘要】 |
| 晶晶輸入法 ZingIME 2.x／融鍵 BlendKey | macOS 專屬；ZingIME 為商業付費 | 本機離線小型 AI 模型（送出／標點時整句修正同音錯字） | 免切換混打（同時顯示英文 `Tab` 補全＋注音）、中英自動加空格、`~~` 快捷文字、完全不連網 | 證明「離線＋混打＋英文補全＋自動修錯」是 2026 台灣用戶最強剛需 | 【搜尋摘要】 |
| 華碩智慧輸入法 | Windows Store 免費閉源 | 閉源混合模型 | 華碩式免切換混打、灰框自動完成（→/Tab）、快捷文字本、冗餘按鍵刪除 | 原生體驗標竿，需透過 [ISSUE-0003](../issues/0003-asus-ux-hands-on-check.md) 實測對齊細節並避開數字誤轉與遊戲彈窗 | 【已驗證】【搜尋摘要】 |
| 微軟注音／macOS 內建注音 | 系統內建 | 雲端候選（Win）／本機 inline 預測（Mac） | 零安裝、系統整合與游標徽章外觀 | Windows／macOS 樣式與基礎鍵位基準 | 【已驗證】【搜尋摘要】 |
| 自然輸入法 V13 | Win／macOS；商業訂閱／買斷 | AI 長句聯想 | 7 字以上長句記憶、成語快打（`,,`）、文字範本（`` ` ``）、數字大寫、CSV 匯入 | 匯入工具與文字範本可作為獨立程式／資料包外掛參考 | 【搜尋摘要】 |

## 四、建議修正案與分階段優化路線

以下全部守住 `te.ime` 原則（輸入行為只在 `te-core`、Apache-2.0 與授權乾淨、本體永不連網、每鍵 P99 < 5 ms、資料包＋獨立程式外掛）：

### P0（立即收斂基本盤）
1. **完成 ADR-0031 收尾入庫**：將 `data/bigram/`、`LICENSES/CC-BY-4.0.txt`、`REUSE.toml`、`NOTICE` 與三平台打包授權檢查落地，`te-data` 啟用詞對並將門檻提升至 `127/140`，補跑容器驗證。
2. **清償 M1 實機驗證債與漂移校正**：跑完 Ubuntu（[ISSUE-0015](../issues/0015-linux-frontends-hands-on.md)）、Windows 多 app（含 Electron／瀏覽器／Office／終端機，[ISSUE-0010](../issues/0010-windows-frontend-hands-on.md)）、華碩對照（[ISSUE-0003](../issues/0003-asus-ux-hands-on-check.md)）與 beta 安裝檔實裝；解決 Fcitx5 左 Shift 衝突（[ISSUE-0004](../issues/0004-fcitx5-shift-trigger-conflict.md)）。
3. **補齊基礎編輯鍵與消除重複轉換**：開立 [ADR-0032](../adr/0032-editing-keys-and-candidate-navigation.md)（`Delete`/`Home`/`End`/`PageUp`/`PageDown`＋雙向翻頁＋左文脈候選排序），並在核心先實作 `preedit_with_cursor()`（[ISSUE-0018](../issues/0018-per-key-double-render-and-wants-key-clone.md)）。

### P1（核心手感超越競品）
1. **上下文改選記憶、時間衰減與就地加刪詞**（[ADR-0033](../adr/0033-context-override-and-decay-learning.md)）：融合 UOM＋POM，避免單次誤選永久汙染並提供 `Shift+←/→`＋`Enter` 就地加詞與刪詞鍵；搭配 CNS11643 校對補字。
2. **數字／時間／版號保護、一鍵反悔與英文灰框補全**（[ISSUE-0017](../issues/0017-mixed-number-misconversion-and-escape.md)）：保護 `1945`/`3:30`/`v1.2`，加入 `<NUM>`/`<ENG>` 虛擬前詞，提供猜錯強制轉英鍵，並以既有 SCOWLv2 做英文灰框自動補全（與中文下一字／聯想詞統一設計，F-06）；另評估「中英自動加空格」選項（預設關閉）。
3. **擴充評測與不變式防護**：轉換與混打評測集擴編至 500+ 句，加入 `proptest` 與 `cargo-fuzz`；並優化 `wants_key` 免掉整顆 `Engine` 深拷貝。
4. **日常功能與遷移工具**：`` ` `` 符號選單（F-09）＋ Emoji 候選＋快捷文字／日期金額巨集（F-12）、其他注音鍵盤（倚天 41/26、許氏、漢語拼音，F-13）、微軟／小麥／新酷音詞庫遷移匯入工具（獨立程式外掛）。

### P2 與遠期探索（生態與 Trust）
1. **外掛與同步產品化**：`te-sync` 納入安裝檔、金鑰改存系統憑證庫（DPAPI／Keychain／Secret Service）、三平台設定視窗加同步分頁與背景排程；推出官方科技開發者詞表資料包與評估破音字注音變體（IVS）資料包；設定視窗補齊外掛授權與安裝移除。
2. **現代硬體、相容性與發佈**：Windows on Arm（ARM64）、macOS Universal Binary、自繪候選窗 UIA／VoiceOver 無障礙、Windows `ITfTextLayoutSink`／`VK_PACKET`／UI-less 遊戲模式、開源 Windows 程式碼簽章（SignPath.io 等）＋ macOS 公證、winget／Homebrew Cask／PPA／AUR、當機處理與自動更新政策 ADR、WASM 線上試打 Demo。
3. **可選外掛式進階模型探索**：在遵守本體 0 連網與 P99 < 5 ms 的前提下，長期可評估外掛式進階 N-gram 語法包（類似 Rime Octagram），或獨立行程的選配本機 SLM／ONNX 整句校對輔助。

## 來源

存取日皆為 2026-12-13：

- McBopomofo：<https://github.com/openvanilla/McBopomofo>、<https://mcbopomofo.openvanilla.org/>
- vChewing（唯音輸入法）：<https://github.com/vChewing/vChewing-macOS>、<https://vchewing.github.io/>
- libchewing 與 `windows-chewing-tsf`：<https://codeberg.org/chewing/libchewing>、<https://chewing.im/>、<https://github.com/chewing/windows-chewing-tsf>
- Rime 中州韻：<https://github.com/rime/librime>、<https://rime.im/>
- ZingIME 晶晶輸入法：<https://zingime.com/>
- 華碩智慧輸入法與微軟／Apple 內建注音、自然輸入法公開功能頁（搜尋摘要整理）。
