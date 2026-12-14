# 研究報告

2026-12-03 由 Claude Haiku 子代理上網查證後撰寫，再由主代理審閱，並依維護者實機經驗修正。使用時注意：

- 每個結論都有可信度標示（【已驗證】、【已驗證，社群】、【搜尋摘要】、【推論】、【未查到】），只有【已驗證】有實際讀到全文。
- 多數 Apple 官方開發文件抓取失敗，macOS 的 API 細節多半是推論，以實機為準。
- 報告寫成後不再改寫結論；之後被推翻的，在原報告加註並連到新的 ADR、issue 或需求規格（例如 01 的 Shift 規格已由維護者更正）。
- 這些報告不是法律意見；授權判斷以 [data-sources](../data-sources.md) 的審查為準。

| 編號 | 主題 | 主要結論 | 後續 |
| --- | --- | --- | --- |
| [01](01-asus-ime-ux.md) | 華碩智慧輸入法 UX | 功能清單與已知問題；Shift 規格已由維護者更正 | [ADR-0003](../adr/0003-smart-and-english-modes.md)、[ISSUE-0003](../issues/0003-asus-ux-hands-on-check.md) |
| [02](02-linux-ime-frameworks.md) | Linux 輸入法框架 | 同時支援 IBus 與 Fcitx5，以原生套件發佈 | [ADR-0002](../adr/0002-native-thin-frontends.md)、[ISSUE-0004](../issues/0004-fcitx5-shift-trigger-conflict.md) |
| [03](03-macos-ime.md) | macOS InputMethodKit | IMK + Swift；單按 Shift 無官方 API；Developer ID 公證發佈 | [ADR-0002](../adr/0002-native-thin-frontends.md)、[ISSUE-0002](../issues/0002-macos-frontend-unverified.md) |
| [04](04-engine-and-dictionary.md) | 轉換引擎與詞庫授權 | 自寫核心；教育部辭典與 vChewing 詞頻不可用 | [ADR-0004](../adr/0004-license-clean-data.md)、[data-sources](../data-sources.md) |
| [05](05-dev-tooling-ci.md) | 開發工具鏈與 CI | Rust 核心 + C ABI、cbindgen、Corrosion、GitHub Actions | [ADR-0001](../adr/0001-rust-core-c-abi.md) |
| [06](06-macos-keys-and-shortcuts.md) | macOS 鍵位、修飾鍵與快捷鍵 | Apple 內建注音用 ⌥⇧ 系列；ISO 鍵盤 `` ` `` 與 `§` 互換；多數項目需實機 | [ISSUE-0008](../issues/0008-macos-keys-shortcuts-mode.md) |
| [07](07-popular-ime-behaviors.md) | 熱門輸入法行為對照 | 數字鍵盤、快捷鍵一致；模式範圍、CapsLock 大小寫、Shift 門檻、原始按鍵顯示與主流不同 | [ADR-0003](../adr/0003-smart-and-english-modes.md)、[ISSUE-0009](../issues/0009-lone-shift-hold-threshold.md) |
| [08](08-focus-out-commit.md) | 失焦、切換輸入法、滑鼠點擊時的組字送出（2026-12-04，Sonnet） | IBus 由框架送出，引擎只能丟棄；Fcitx5 切換輸入法時沒人送出，引擎要自己送 | [ADR-0003](../adr/0003-smart-and-english-modes.md)、[ISSUE-0005](../issues/0005-focus-out-commit-policy.md)、[ISSUE-0004](../issues/0004-fcitx5-shift-trigger-conflict.md) |
| [09](09-windows-tsf.md) | Windows TSF 輸入法（2026-12-05，子代理讀 Microsoft Learn＋本機實測） | 必須用 TSF；`RegisterProfile` 與 immersive 類別；global compartment 跨行程；GNU 工具鏈編不出 windows-rs，改用 MSVC | [ADR-0008](../adr/0008-windows-tsf-frontend.md)、[ISSUE-0010](../issues/0010-windows-frontend-hands-on.md) |
| [10](10-windows-ime-baseline.md) | Windows 注音輸入法的基礎功能與開源參考實作（2026-12-05，主代理讀 SampleIME、新酷音、PIME 原始碼＋子代理讀官方說明） | 實測無法使用的原因分三層：前端缺 UI 元件、核心無詞庫轉換（M2）、無設定（M4）；整理基礎功能清單與參考實作的元件對照；2026-12-06 補充語言列按鈕（`BTN_BUTTON`）的點擊行為與 IME 圖示需求 | [ISSUE-0010](../issues/0010-windows-frontend-hands-on.md)、[roadmap](../planning/roadmap.md) |
| [11](11-dictionary-sources.md) | M2 詞庫來源：字音、詞表、詞頻（2026-12-06，Haiku 子代理查證＋主代理核對） | 沒有授權乾淨的現成注音詞庫；推薦小麥注音（MIT）的詞表與初始詞頻、CNS11643 校對字音，詞頻之後以政府公開文字重算；小麥注音的語料來源仍有風險；04 對小麥注音、libchewing-data、OpenCC 的授權描述已更新 | [ADR-0010](../adr/0010-m2-dictionary-sources.md)、[data-sources](../data-sources.md) |
| [12](12-advanced-features-reference.md) | 進階功能的現有做法：簡繁輸出、emoji、聯想詞、使用者詞庫、候選窗字型與 DPI、自動更新、當機處理（2026-12-06，Haiku 子代理查證＋主代理核對） | 聯想詞可從內建詞庫推導；簡繁與 emoji 的資料授權待查；使用者詞庫的風險在 Windows 多行程寫入；自動更新與「初版不連網」衝突，建議交給套件管理員；當機處理要寫成政策 | [TODO](../../TODO.md) 的 M3–M5 |
| [13](13-english-wordlist-and-detection.md) | 英文詞表 SCOWLv2 的授權，與智慧注音／英文判斷的按鍵碰撞（2026-12-08，主代理讀 `Copyright` 原文＋本機計算） | SCOWLv2 授權寬鬆，美式 size ≤ 60 只需主聲明；同格取代會讓 29.6% 的英文字變成中文，改用讀音前綴後只剩 34 個碰撞，99.4% 在第 3 鍵（含）以前確定是英文；數字有約 11.7% 會轉成中文 | [ADR-0017](../adr/0017-smart-english-detection.md)、[data-sources](../data-sources.md)、[ISSUE-0003](../issues/0003-asus-ux-hands-on-check.md) |
| [14](14-english-zhuyin-split.md) | 英文後直接接注音的切分規則（2026-12-08，主代理以 SCOWL 詞表與小麥注音模擬） | 「詞表裡的字＋音節」就切會誤切 6.5–7.8% 的詞表外的字；排除只有數字鍵、裸聲母、Space 結束的單鍵音節後降到 0.7%，刻意連打仍有 94.5%（英文字）、81.9%（數字）切對；整段是詞表裡的字時不切（否則 1.07% 的字會被切開）；單一字母的碰撞多半來自小麥注音把注音符號列成字 | [ADR-0019](../adr/0019-split-english-before-zhuyin.md)、[ISSUE-0003](../issues/0003-asus-ux-hands-on-check.md) |
| [15](15-bigram-corpus.md) | 前後文（詞 bigram）的語料：台灣華語文字的授權、取得與同業做法（2026-12-13，三個子代理分頭查證、第四個整合，主代理抽查） | 沒有一份授權乾淨、又大到能單獨撐起 bigram 的台灣華語語料；建議先在本機用 CC0／CC BY 小型語料（Common Voice zh-TW、Tatoeba、中文維基新聞）加 OGDL 政府文字（新聞稿、立法院公報）做實驗，以自己的詞庫連讀音計數，量過有效再登記與開 ADR；法規與裁判書不適合；轉錯的 21 句約 17 句看相鄰的詞就能判斷；libchewing 2026 年的 CC BY 4.0 bigram 模型是最接近的先例 | [TODO](../../TODO.md) 的前後文（bigram）、[data-sources](../data-sources.md)、[ADR-0015](../adr/0015-conversion-evaluation-and-latency.md) |
| [16](16-bigram-experiment.md) | 詞 bigram 的本機實驗（2026-12-13，主代理在 repo 外寫實驗程式，以 Tatoeba、Common Voice zh-TW、中文維基新聞、行政院即時新聞約 323 萬字計數） | 內插 λ 0.4、代名詞併計時評測 119 → 129／140、字錯誤率 2.6% → 1.5%，保留句 63.2% → 81.6%；日常語料決定日常句子的效果，新聞與政府文字單獨用時評測退步；74 萬個詞對，照次數剪枝很快變差；實驗程式解 100 音節 p99 1.78 ms；立法院公報自動下載被擋；補充：Witten-Bell、絕對折扣不比固定 λ 好，句首要保留，加權差 < 2 的詞對可以去掉 | [ADR-0031](../adr/0031-word-bigram.md)、[研究 15](15-bigram-corpus.md) |
| [17](17-project-review-and-ime-landscape.md) | 專案現況盤點、計畫缺口與 2025–2026 社群／官方輸入法對照（2026-12-13，主代理讀碼盤點＋網路查證） | `te.ime` 定位精準、核心精實但實機驗證債偏高且部分文件已漂移；缺基礎編輯鍵與雙向翻頁、上下文與衰減學習、左文脈候選排序、數字保護與猜錯反悔、每鍵雙次渲染最佳化與多項跨平台能力；整理 P0–P2 分階段修正案 | [TODO](../../TODO.md)、[roadmap](../planning/roadmap.md)、[ADR-0032](../adr/0032-editing-keys-and-candidate-navigation.md)、[ADR-0033](../adr/0033-context-override-and-decay-learning.md)、[ISSUE-0016](../issues/0016-editing-keys-and-candidate-paging.md)、[ISSUE-0017](../issues/0017-mixed-number-misconversion-and-escape.md)、[ISSUE-0018](../issues/0018-per-key-double-render-and-wants-key-clone.md) |
| [18](18-customization-and-english-word-selection.md) | 極致客製化、快捷鍵錄製與英文單字選詞（2026-12-14，agy 以唯讀權限讀 repo 提出建議，主代理對照原始碼核對） | 設定只有 12 項、按鍵與對照表多半寫死；建議宣告式客製（內建風格＋`settings.ini` 只記差異＋`keymaps/`）、核心負責衝突與防呆、三個平台各自的錄製做法、英文段的候選與灰字補全（SCOWLv2 分級）；英文段按 ↓ 現在會被切斷；維護者全部採納 | [ADR-0035](../adr/0035-keymap-actions-and-presets.md)、[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md)、[ADR-0037](../adr/0037-zhuyin-layouts-and-punctuation-maps.md)、[ADR-0038](../adr/0038-english-word-selection.md) |
