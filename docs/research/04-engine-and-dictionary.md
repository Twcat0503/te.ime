# 04 - 共用轉換引擎、詞庫資料與授權研究

- 研究日期：2026-12-03（以此日期的狀態為準）
- 範圍：共用轉換核心（engine）、詞庫／語言模型資料、授權風險、英文輸入功能。不含 macOS / Linux 前端。
- 標示原則：【已驗證】代表我實際讀到來源頁面或搜尋摘要中的原文；【推論】代表由已驗證事實推出的判斷；【未確認】代表找不到可靠來源。
- 注意：本報告為工程研究，不是法律意見。所有授權結論在正式發布前應由法律人員確認。

---

## 摘要

**結論**

1. **引擎**：建議自寫一個 Rust 轉換核心（以自有程式碼、採寬鬆授權 MIT 或 Apache-2.0 發布），演算法參考 McBopomofo / Gramambular2 的「DAG 切詞 + 單元／雙元語言模型 + 使用者詞學習」思路，但不直接複製 LGPL 或 ND 資料的程式碼與詞表。理由：libchewing 是 LGPL-2.1+，Megrez / LibVanguard 是 LGPL-3.0+，McBopomofo 程式碼是 MIT 但其資料授權未確認。
2. **對外介面**：以 **C ABI**（cbindgen 產生 header）作為唯一邊界。Swift（macOS）透過 module map 直接呼叫；C/C++（fcitx5 / ibus）直接 include header。不建議以 UniFFI 作為主要介面，因為它內建支援 Swift / Kotlin / Python / Ruby，C / C++ 只能靠第三方 bindgen。
3. **詞庫**：詞庫是本專案最大的授權風險。
   - 教育部《重編國語辭典修訂本》在 libchewing 與 moedict 的說明中被標為 **CC BY-ND 3.0 TW（禁止改作）**。ND 條款與「衍生詞表」直接衝突，不應進入發布的詞庫，除非取得 MOE 書面同意或法律意見支持。
   - vChewing 的詞頻資料經 NAER 授權 **僅限非商業用途**，不可使用。
   - libchewing-data、McBopomofo 的資料檔目前**找不到明確授權聲明**，不可直接複製。
   - 較可用的基礎：CNS11643 全字庫（data.gov.tw 上可擇一選 OGDv1 或 OFL-1.1）、OpenCC（Apache-2.0，但字典資料授權未明）、英文詞表（SCOWL / ESDB 宣稱 MIT-like，需看 Copyright 檔）。

> 補註（2026-12-06）：[研究 11](11-dictionary-sources.md) 補查後，本點三項授權的說法已更新：小麥注音的資料檔授權是 MIT（`Source/Data/` 沒有另外的授權聲明），剩下的是詞頻語料與部分詞表的來源風險；libchewing-data 的 `tsi.csv` 檔頭寫 LGPL-2.1-or-later，仍不可用；OpenCC 的 `TWPhrases.txt` 檔頭寫 Apache-2.0。原文不改，決定見 [ADR-0010](../adr/0010-m2-dictionary-sources.md)。
4. **建議的詞庫策略**：自建詞庫與詞頻，來源以授權清楚者為主（例如全字庫屬性、自行標註或取得明確授權的語料），並在發布前逐項留下來源與授權紀錄（建議放在 `docs/` 下的資料來源清單）。

**建議的核心技術路線**：Rust core + 內部狀態機（composition buffer / candidate list / commit）+ C ABI，Swift 與 C/C++ 皆為薄包裝層。

---

## 一、可重用引擎比較表

| name | repo | 語言 | 授權 | 演算法 | 使用者詞學習 | 優缺點 |
| --- | --- | --- | --- | --- | --- | --- |
| libchewing（C → Rust 重寫中） | https://codeberg.org/chewing/libchewing（已自 GitHub 遷移） | C 為主，Rust 重寫進行中；master 於 2026-12 版本為 0.14.0-rc.3 | LGPL-2.1（部分例外：SQLite 為 public domain；FindCurses.cmake 為 BSD-3） 【已驗證】 | 詞庫（tsi）+ 字庫（word）+ 優先值；依句子切詞與 Viterbi 型路徑搜尋【推論，未逐行驗證】 | 有，預設自動學習新詞（docs.rs 摘要） 【已驗證】 | 優：成熟、Taiwan 注音使用者最多、已有 fcitx5-chewing / ibus-chewing 與 Swift package（C-based API）。缺：LGPL；API 在 0.x 階段仍有破壞性變更（0.12 將 UserDictionaryLoader 改名為 UserDictionaryManager）；Rust 最低版本需 1.95（Codeberg 頁面）；資料授權不明。 |
| McBopomofo 引擎（Gramambular2 + McBopomofoLM 等） | https://github.com/openvanilla/McBopomofo （`Source/Engine/`） | C++ | 程式碼 MIT 【已驗證】；Gramambular2 原作為 MIT【已驗證，經 MegrezNT README 間接描述】 | Gramambular2：以詞圖 (DAG / lattice) 做最佳路徑搜尋（具體為 unigram + 簡化語言模型）【推論，本次未讀原始碼】 | 有：`UserPhrasesLM`、`UserOverrideModel`，另有 `ParselessLM`、`ParselessPhraseDB` 等模組 【已驗證檔名】 | 優：MIT、C++ 易嵌入、模組化（LM、覆寫、關聯詞、變體標註分開）。缺：資料檔（BPMFBase / BPMFMappings / 詞頻）在本次抓取中未找到授權；repo 內 `data/` 未確認；`Gramambular2` 位於 `Source/Engine/gramambular2/`。 |
| vChewing Megrez（Swift） | https://gitee.com/vChewing/Megrez/ ；MegrezNT（C#）https://github.com/vChewing/MegrezNT | Swift（Megrez）/ C#（MegrezNT） | LGPL-3.0（Gitee 鏡像）；MegrezNT 為 LGPL-3.0-or-later 【已驗證，搜尋摘要】。作者表示可為商業使用洽談其他授權【已驗證，搜尋摘要】 | 以 Gramambular2 為基礎的詞圖（lattice）與語言模型組合器 | 有（與 vChewing 輸入法整合） | 優：Swift 原生、與 Tekkon 配套完整。缺：LGPL-3.0；只能在 Swift 生態系使用，不適合 fcitx5 / ibus；需依賴 vChewing 的語言模型資料。 |
| vChewing Tekkon（注音解析） | 同上（vChewing 組織） | Swift | **未確認**（搜尋未回傳授權） | 注音鍵盤輸入 → 注音符號解析 | 不適用 | 只負責「按鍵 → 注音」，對應我們的前段「輸入法狀態機」有參考價值，授權需再查。 |
| vChewing LibVanguard / 先鋒語料庫 | https://github.com/vChewing/vChewing-LibVanguard ；https://github.com/vChewing/vChewing-macOS | Swift | LibVanguard：LGPL-3.0-or-later（有例外，見 COPYING）【已驗證，搜尋摘要】；vChewing-macOS：MulanPSL-2.0 【已驗證】；Homa 引擎為 LGPL-3.0+ 附 Swift App 例外 【已驗證】 | 詞庫編譯與查詢 | 有 | 優：詞庫工程完整。缺：**詞頻資料經 NAER 授權僅限非商業用途**（見第二節）。不可用於商業發布。 |
| librime（Rime 核心，C++） | https://github.com/rime/librime | C++ | BSD-3-Clause 【已驗證】 | 表驅動 + 音節切分 + 語言模型（Rime 的 Lua / 字典系統） | 有（使用者詞典 userdb） | 優：授權寬鬆、跨平台成熟、Linux（ibus-rime / fcitx5-rime）與 macOS（Squirrel）皆有前端。缺：注音（bopomofo）方案非本次驗證重點，`rime-bopomofo` 授權與成熟度【未確認】；注音的「整句智慧轉換」需自行實作。 |
| Rust 注音引擎：`chewing` crate（libchewing 的 Rust 版本） | https://docs.rs/crate/chewing/latest | Rust | LGPL-2.1-or-later（docs.rs 版本 0.12.0）【已驗證，搜尋摘要】 | 同 libchewing | 有（editor 模組，預設自動學習） | 優：純 Rust，可直接作為 crate 依賴。缺：LGPL；與 libchewing C 版本的 repo 關係需在 docs.rs 的 `repository` 欄位確認【未確認】。 |
| `bpmf_py` | https://docs.rs/crate/bpmf_py/latest | Rust | 未確認 | 注音與漢語拼音轉換，非 IME 引擎 | 無 | 只可作為工具函式，不是引擎。 |

**各引擎的 IME 相容性補充**

- **libchewing**：fcitx5-chewing 與 ibus-chewing 皆為現行整合（Codeberg 頁面列出）【已驗證】。兩者的呼叫細節（是否直接連 C API、`chewing.h`）【未確認，推論為是】。libchewing 的 `capi/` 目錄與「use generated chewing.h header」commit 顯示 C header 已自動產生【已驗證，依 Codeberg 頁面摘要】。
- **Swift 套件**：libchewing 0.11.0 release note 提到以 Swift package 提供（僅 C-based API）【已驗證，搜尋摘要】。

**版本與時間線（State as of 2026-12）**

- libchewing 0.11.0：2026-01-09 / 10 公告【已驗證】
- libchewing 0.12.0：2026-04-06 公告【已驗證】
- Codeberg 頁面（抓取時）顯示 master 版本為 0.14.0-rc.3，Rust ≥ 1.95，CMake ≥ 3.27【已驗證】。
- 搜尋摘要另提到 release/0.13.x 分支與 0.13.1 文件更新（2026-07-15）【未完全確認，來源為鏡像頁面】。
- **結論**：目前穩定版請以 Codeberg Releases 為準，本報告不敢斷言最新 stable 版號。

---

## 二、詞庫 / 語言模型資料來源與授權表

| 來源 | 授權 | 可再散布 | 可修改 | 可商用 | 備註 |
| --- | --- | --- | --- | --- | --- |
| 教育部《重編國語辭典修訂本》（libchewing-data、moedict-data 引用） | **CC BY-ND 3.0 TW（禁止改作）**【已驗證，g0v/moedict-data README 與 libchewing README 皆引用】；著作權屬教育部【已驗證】 | 有條件（需標示；moedict README 引 MOE 解釋：改作限制僅指「文字資料本身」，「不限制格式轉換及後續應用」）【已驗證，MOE 解釋經由 moedict-data 轉述】 | **否（ND）**。MOE 解釋的寬鬆範圍是否涵蓋「派生詞頻／詞表」**未確認** | **未確認**（CC BY-ND 3.0 TW 本身允許商業使用，但需保留 ND 限制）【推論】 | 高風險。libchewing 的 6 字以內詞彙來源即為此辭典。建議：不把其詞目、釋義、詞頻派生表放入發布產物，除非取得 MOE 書面同意。MOE 官網 footer 寫「中華民國教育部版權所有」【已驗證】；未能抓到辭典公眾授權網的條款原文【未確認】。 |
| 國語辭典簡編本 | **未確認** | 未確認 | 未確認 | 未確認 | 本次未查到授權。視為與修訂本同等風險，需另行確認。 |
| 萌典 moedict（g0v/moedict-data、moedict-webkit） | **未確認**。搜尋摘要未證實「CC BY-SA」說法；moedict-data repo 無獨立 LICENSE 檔【已驗證，抓取結果】；ecosyste.ms 顯示 moedict-webkit 授權為空【已驗證，搜尋摘要】。資料本身來源為教育部辭典，因此至少繼承 MOE 的 ND 限制【推論】 | 未確認 | 未確認 | 未確認 | 不要以「CC BY-SA」描述萌典，除非找到 repo 的授權文字。 |
| CNS11643 中文標準交換碼全字庫（data.gov.tw/dataset/5961） | **政府資料開放授權條款－第1版（OGDv1）或 OFL-1.1，二擇一**【已驗證】 | 是（OGDv1 允許再轉授權）【已驗證】 | 是（OGDv1 允許改作、衍生產品）【已驗證】 | 是（OGDv1：不限目的、時間、地域、免授權金）【已驗證】 | 須標示出處（OGDv1 附件格式）【已驗證】。**注意**：若選 OFL-1.1，字型嵌入與再散布需依 OFL 條款。CNS11643 的字碼與屬性資料可用，但需保留來源標示。 |
| 政府資料開放授權條款－第1版（OGDv1） | 本身為授權條款 | — | — | — | 與 CC BY 4.0 相容（第4條第2款）【已驗證】；需依附件格式標示提供機關、年份、資料名稱與版本【已驗證】；違反標示義務視為「自始未取得授權」【已驗證】。 |
| libchewing-data（tsi.csv、word.csv） | **未確認**。repo 已於 2026-03-24 封存（archived），README 未寫授權【已驗證】 | 未確認 | 未確認 | 未確認 | 數據來源列在 libchewing Codeberg 頁面：重編國語辭典修訂本（CC BY-ND 3.0）、CNS11643（OGDv1）、LibTaBE（BSD-3-Clause）、新加坡華語資料庫（未標授權）、NAER 詞頻（轉換後，未標授權）、通用規範漢字表讀音（未標授權）【已驗證】。結論：整包 tsi.csv 無法直接使用。 |
| LibTaBE | BSD-3-Clause（Pai-Hsiang Hsiao）【已驗證，Codeberg 頁面】 | 是（需保留版權聲明） | 是 | 是 | libchewing 中的 LibTaBE 來源僅取其 BSD 部分；Sinica corpus 詞頻被排除【已驗證】。 |
| McBopomofo 資料檔（BPMFBase、BPMFMappings、詞頻） | **未確認**。repo 授權為 MIT（程式碼）【已驗證】，但 `data/` 目錄與資料檔未在本次抓取中出現 | 未確認 | 未確認 | 未確認 | vChewing 的 repo 註明「不負責 McBopomofo 原專案所含詞庫的合規性」【已驗證，搜尋摘要】。結論：McBopomofo 資料不可直接使用，需向原作者查詢。 |
| vChewing 唯音詞庫／先鋒語料庫（vChewing-VanguardLexicon） | 維護者自有內容：MulanPSL-2.0【已驗證】；**詞頻資料：NAER 授權，僅限非商業用途**【已驗證】；先鋒語料庫收錄前的原始資料，不屬於維護者的合規責任範圍【已驗證】 | 不可（詞頻） | 不可（詞頻） | **不可（詞頻）** | 高風險。不要使用任何 vChewing 詞頻或詞典資料於商業產品。 |
| OpenCC（簡繁轉換） | Apache-2.0【已驗證】；最新版 1.4.2【已驗證】（抓取頁面未標日期） | 是 | 是 | 是 | **字典資料授權未在頁面說明**，使用前需看 `data/` 內的 LICENSE 或原始來源。程式碼部分可安全使用。 |
| Wikipedia 中文（zh.wikipedia dump）作為語料 | CC BY-SA 4.0（維基百科一般條款，依 WMF 政策，未在本次抓取原文）【推論】 | 是（需 SA） | 是（需 SA） | 是（需 SA） | 需 share-alike：衍生資料需以相同條件釋出。若用於詞頻，產物本身可能需要 CC BY-SA。 |
| wordfreq（Python 套件，Chinese 資料來自 Jieba 詞頻字典） | 程式碼 Apache；資料檔 CC BY-SA 4.0【已驗證，搜尋摘要】。中文詞頻不含 Google Books【已驗證，搜尋摘要】 | 是（需 SA） | 是（需 SA） | 是（需 SA） | 注意：Jieba 詞典授權需另確認（MIT 為推論，未驗證）。 |
| Google Books Ngram | CC BY 3.0 Unported（AWS Open Data registry、MIT Libraries 記錄）【已驗證】；Google 另有 "acknowledgement appreciated" 說明【已驗證】 | 是 | 是 | 通常可（CC BY 3.0 允許商用，須標示）【推論】 | 以英文為主；中文資料不在 wordfreq 的 Google Books 部分（見上）。 |
| SCOWL（en-wl/wordlist；已更名為 ESDB） | 宣稱「源自多來源的 BSD 相容授權，整體為 MIT-like」【已驗證，抓取摘要】；Copyright 檔未抓到 | 需看 Copyright 檔 | 需看 Copyright 檔 | 「MIT-like」通常可 | 英文詞表首選候選；發布前需讀 Copyright 檔確認各子來源。 |
| 通用規範漢字表（教育部） | 政府公告；授權未確認 | 未確認 | 未確認 | 未確認 | 字表本身多為事實性資料，但讀音與排序的派生需再查。 |

> 補註（2026-12-06）：[研究 11](11-dictionary-sources.md) 對本表三列的更新如下。（1）libchewing-data 列：`dict/chewing/tsi.csv` 檔頭有 `dc:license` 寫 LGPL-2.1-or-later，repo 根目錄仍沒有 LICENSE 檔、已封存；授權不再是「未確認」，但仍不可用。（2）McBopomofo 資料檔列：repo 根目錄只有一份 MIT 的 `LICENSE.txt`，資料實際在 `Source/Data/`、沒有另外的授權聲明，授權本身是 MIT；剩下的是詞頻語料與部分詞表的來源風險。（3）OpenCC 列：`data/dictionary/TWPhrases.txt` 檔頭寫 `License: Apache-2.0`，字典授權不再是「未明」；但它是用語轉換對照，沒有注音與詞頻。表格原文不改，決定見 [ADR-0010](../adr/0010-m2-dictionary-sources.md)。

> 補註（2026-12-08）：SCOWL 列的 Copyright 檔已由[研究 13](13-english-wordlist-and-detection.md) 讀完：主聲明是 HPND 類的許可，美式、size 80 以下的詞表只適用主聲明；Hunspell 的 `.aff` 另為 BSD 授權；COCA 資料在作者的 NDA 範圍內使用。是否採用由維護者在 [data-sources](../data-sources.md) 核准。

---

## 三、共用核心架構建議

### 3.1 引擎選擇

| 方案 | 優 | 缺 | 授權影響 | 建議 |
| --- | --- | --- | --- | --- |
| A. 自寫 Rust 核心，參考 McBopomofo / Gramambular2 演算法 | 授權可自選（MIT/Apache-2.0）；C ABI 單一；記憶體安全；跨平台 | 工作量大；需自建詞庫 | 程式碼自有；演算法不受著作權保護，但**不可複製 LGPL 程式碼** | **建議** |
| B. 直接連結 libchewing（C API）| 成熟、中文輸入體驗已驗證 | LGPL-2.1；C 版 → Rust 版遷移中，API 不穩；需提供可替換的 LGPL 連結方式 | 整包須 LGPL 合規（動態連結為主；靜態連結需提供目標檔） | 可作為對照或 fallback，不作為主引擎 |
| C. Fork McBopomofo 引擎（C++） | MIT，易商用；模組化良好 | 資料未確認；C++ 與 Rust 核心需二選一 | MIT 程式碼可用 | 可作為 C++ 參考實作，不建議作為 Rust 核心的依賴 |
| D. 用 vChewing Megrez / LibVanguard | 功能完整 | LGPL-3.0 + Swift 專屬；詞頻資料非商業限制 | 不適合商用 | 不建議 |

### 3.2 狀態機分層（建議）

```
+-------------------------------------------------------------+
|  Frontend (Swift / fcitx5 / ibus)                           |
|  - 取得按鍵事件、畫候選窗、commit 文字                       |
+------------------------------|------------------------------+
                               | C ABI (cbindgen → te_ime.h)
+------------------------------v------------------------------+
|  te-core (Rust)                                             |
|                                                             |
|  [1] Input State Machine                                    |
|      Idle -> Composing(buffer) -> Candidate(list, index)    |
|           -> Commit(text) -> Idle                           |
|      Mode: Zhuyin | English (Shift toggle)                  |
|                                                             |
|  [2] Conversion (pure, no UI)                               |
|      syllable buffer -> DAG lattice -> Viterbi-like search  |
|      uses: Unigram / Bigram LM + user LM                    |
|                                                             |
|  [3] Dictionary & LM                                        |
|      system dict (mmap, read-only)                          |
|      user dict (read/write, sqlite or append log)           |
|                                                             |
|  [4] English                                                |
|      word list (prefix trie), suggestion ranking            |
+-------------------------------------------------------------+
```

**理由**

- 狀態機（按鍵 → 狀態）與轉換（音節 → 詞圖 → 最佳路徑）分開，便於單元測試，也能讓 macOS 與 Linux 前端共享同一套狀態行為。
- libchewing、McBopomofo 都有類似分層：libchewing 以 editor 模組處理輸入邏輯與轉換；McBopomofo 將 Gramambular2（詞圖）、LM（語言模型）、Parseless（無詞典模式）與 UserPhrases 拆成獨立檔案【已驗證檔名】。
- C ABI 只傳字串、整數與列舉，避免 Swift 與 C++ 的 ABI 耦合。

### 3.3 介面工具比較

| 工具 | 授權 | 支援語言 | 適用性 |
| --- | --- | --- | --- |
| cbindgen | MPL-2.0【已驗證】 | 產生 C / C++11 header（預設 C++，`--lang c` 產生 C）【已驗證】 | **建議**。Swift 直接透過 module map 讀 C header，fcitx5 / ibus 直接 include |
| UniFFI | MPL-2.0【已驗證】 | 內建 Kotlin、Swift、Python、Ruby；C# 與 Go 為第三方；C / C++ 為第三方【已驗證】 | Swift 整合最省事，但 C/C++ 需第三方 bindgen，不建議作為主要介面 |
| C++ 核心 | — | — | 若放棄 Rust，McBopomofo 的 C++ 引擎可作為替代；但需重新處理授權與資料 |

**版本**：cbindgen 與 UniFFI 的最新版號未在本次抓取中確認【未確認】，實作前請查 crates.io。

---

## 四、英文輸入功能

### 4.1 Shift 切換英文

- **Microsoft Traditional Chinese IME**：Shift 鍵可在英文與中文之間切換【已驗證，Microsoft 支援頁面】。
- 切換鍵可設定為 Shift / Ctrl / None（Pinyin Joe 說明 Microsoft Pinyin 的選項）【已驗證，搜尋摘要；此為 Microsoft Pinyin，非注音】。
- 左右 Shift 可分別設定（Microsoft IME 進階設定頁面）【已驗證，搜尋摘要；非新注音，僅供參考】。
- 模式按鈕與 Shift+Space 切換全形／半形【已驗證，Microsoft 支援頁面】。
- **【未確認】** Microsoft New Bopomofo 專屬的 Shift 切換行為與 ASUS 注音的對應設定，本次未查到原文。建議由前端研究員以實機確認。

**建議（推論）**：

- 把「英文模式」做成狀態機的一個模式，不由前端自行判斷。
- Shift 單擊切換；Shift 與其他鍵組合（例如 Shift+字母大寫）在中文模式下的行為需定義（建議：中文模式輸入大寫字母，直接以英文 commit）。
- 英文模式的候選來自同一個詞典結構，不另開一套資料。

### 4.2 英文詞建議與 mixed input

- 英文單字建議需要「英文詞表 + 詞頻」。候選來源：SCOWL / ESDB（MIT-like，需確認 Copyright 檔）、wordfreq（CC BY-SA 4.0 的資料，衍生產品需 SA）、Google Books Ngram（CC BY 3.0，但僅有英文，且不適合中文混排）。
- **建議**：英文詞表優先用 SCOWL / ESDB（需讀 Copyright 檔）；不要直接使用 wordfreq 的資料檔，除非接受 CC BY-SA 4.0 的 share-alike 義務。
- **mixed input**（中英混打）：本次未查到 ASUS 或 Microsoft 的具體行為；建議規則為「英文 token 以空白或標點結束，即 commit 為英文；中文 buffer 在遇到英文字母時先 commit 再進英文模式」。此為推論，需實測。

### 4.3 授權結論（英文部分）

| 來源 | 授權 | 商用 | 備註 |
| --- | --- | --- | --- |
| SCOWL / ESDB | 「MIT-like」【已驗證，抓取摘要】；Copyright 檔未讀 | 通常可【推論】 | 首選，但需讀完整 Copyright 檔 |
| wordfreq 資料 | CC BY-SA 4.0【已驗證，搜尋摘要】 | 可，但需 SA | 不建議直接放入發布產物 |
| Google Books Ngram | CC BY 3.0【已驗證】 | 通常可【推論】 | 只取英文，需標示來源 |

---

## 五、授權風險

| 風險 | 等級 | 說明 | 建議 |
| --- | --- | --- | --- |
| 《重編國語辭典修訂本》CC BY-ND 3.0 TW（禁止改作） | **高** | 詞目、釋義、詞頻衍生表屬於改作的可能性高。MOE 的解釋只寬鬆解讀為「不限制格式轉換及後續應用」【已驗證，經 moedict-data 轉述】，但這不是正式授權條款的修改，且該解釋的適用範圍不明【推論】。 | 不納入發布詞庫，或取得 MOE 書面同意。 |
| 萌典授權未確認 | **高** | 資料來源繼承 MOE 的 ND 限制（推論），且 repo 無獨立 LICENSE。 | 不使用，直到找到授權文字。 |
| vChewing 詞頻 NAER 非商業限制 | **高** | 明確禁止商用【已驗證】。 | 不使用 vChewing 詞頻。 |
| libchewing（LGPL-2.1+） | 中 | 若動態連結可符合 LGPL；靜態連結、iOS / Mac App Store 發布需額外評估。 | 採自寫核心，libchewing 僅作參考或可替換選項。 |
| LibVanguard / Megrez（LGPL-3.0+） | 中 | 同上，且含例外條款（LibVanguard COPYING 未讀）。 | 不直接引用。 |
| McBopomofo 資料檔授權未確認 | 中 | 程式碼 MIT，資料未知。 | 只參考程式碼思路，資料需向原作者查詢。 |
| libchewing-data 授權未確認 | 中 | 其來源組合中含 ND 與未標授權的資料。 | 不整包使用。 |
| CNS11643 全字庫 | 低 | OGDv1 或 OFL-1.1 二擇一，商用可；需標示來源。 | 採 OGDv1，附標示。 |
| OpenCC 字典 | 低至中 | 程式碼 Apache-2.0；字典授權未明。 | 若用，需先讀字典 LICENSE。 |
| wordfreq 資料（CC BY-SA 4.0） | 中 | Share-alike 義務會傳染到派生資料。 | 不直接使用。 |
| Wikipedia 語料（CC BY-SA 4.0） | 中 | Share-alike。 | 若用於詞頻，產物需標示 CC BY-SA 4.0。 |
| 本報告 | — | 非法律意見。 | 發布前請法律人員審核。 |

---

## 六、尚待確認

1. **McBopomofo 資料檔**（BPMFBase、BPMFMappings、詞頻）的授權：需讀 `openvanilla/McBopomofo` 的 `data/` 目錄或向作者查詢。
2. **libchewing-data** 的授權：repo 已封存；需向 chewing 專案詢問（Codeberg issue）。
3. **《重編國語辭典修訂本》** 與 **《國語辭典簡編本》** 的正式授權文字：需讀 `dict.revised.moe.edu.tw` 的「辭典公眾授權網」頁面或 MOE 官網版權聲明；確認 ND 是否涵蓋派生詞表。
4. **萌典** 的授權：需讀 `g0v/moedict-data` 的 LICENSE 或 moedict.tw 的授權聲明。本報告無法確認「CC BY-SA」說法。
5. **Megrez / Tekkon / VanguardLexicon / LibVanguard COPYING** 的完整授權與例外條款。
6. **Gramambular2** 的授權檔與原始碼（本次抓取 `lukhnos/gramambular2` 為 404，需改找 `openvanilla/McBopomofo/Source/Engine/gramambular2/`）。
7. **OpenCC 字典資料** 的授權。
8. **SCOWL / ESDB Copyright 檔** 的完整條款。
9. **rime-bopomofo** 的授權與成熟度（本次未查）。
10. **libchewing 穩定版本號**與 0.x API 穩定性承諾：需看 Codeberg Releases 與 CHANGELOG。
11. **效能與 typo / 模糊音**：本次未取得 benchmark 數據，也未確認 libchewing 或 McBopomofo 是否支援容錯與模糊音（例如注音鍵盤錯位容錯）。需實測。
12. **ASUS 注音與 Microsoft New Bopomofo 的實際 UX**（整句智慧轉換行為、Shift 切換、候選排序）：不在本研究範圍，需由前端或 UX 研究員以實機或說明文件確認。
13. **通用規範漢字表** 讀音與字表的授權。
14. **Jieba 詞典授權**（用於 wordfreq 的中文詞頻）：MIT 為推論，未驗證。
15. **Rust crate 版本號**：cbindgen、UniFFI、chewing crate 的最新版號需查 crates.io。

---

## 七、參考來源（存取日期 2026-12-03）

- libchewing Codeberg 主頁：https://codeberg.org/chewing/libchewing
- libchewing 0.11.0 公告：https://chewing.im/posts/2026-01-10-libchewing-0_11_0.html
- libchewing 0.12.0 公告：https://chewing.im/posts/2026-04-06-libchewing-0_12_0.html
- libchewing 0.11.0 NEWS（Debian sources）：https://sources.debian.org/src/libchewing/0.11.0-1/NEWS
- libchewing-data（GitHub，已封存）：https://github.com/chewing/libchewing-data
- chewing crate（docs.rs）：https://docs.rs/crate/chewing/latest
- McBopomofo（GitHub）：https://github.com/openvanilla/McBopomofo
- McBopomofo Source/Engine 目錄：https://github.com/openvanilla/McBopomofo/tree/master/Source/Engine
- MegrezNT（GitHub）：https://github.com/vChewing/MegrezNT
- Megrez（Gitee 鏡像）：https://gitee.com/vChewing/Megrez/
- vChewing-macOS（GitHub）：https://github.com/vChewing/vChewing-macOS
- vChewing-LibVanguard：https://github.com/vChewing/vChewing-LibVanguard
- vChewing-VanguardLexicon（GitHub）：https://github.com/vChewing/vChewing-VanguardLexicon
- librime：https://github.com/rime/librime
- OpenCC：https://github.com/BYVoid/OpenCC
- 教育部重編國語辭典修訂本：https://dict.revised.moe.edu.tw/page.jsp?ID=38
- g0v moedict-data README：https://github.com/g0v/moedict-data
- moedict-webkit（GitHub）：https://github.com/g0v/moedict-webkit
- CNS11643 全字庫（data.gov.tw）：https://data.gov.tw/dataset/5961
- 政府資料開放授權條款－第1版：https://data.gov.tw/license
- Taiwan Open Government Data License 1.0（SPDX）：https://spdx.org/licenses/OGDL-Taiwan-1.0
- fcitx5-chewing（GitHub，未成功抓取）：https://github.com/fcitx-contrib/fcitx5-chewing
- wordfreq（PyPI）：https://pypi.org/project/wordfreq/
- Google Books Ngram（AWS Open Data）：https://registry.opendata.aws/google-ngrams/
- SCOWL / ESDB（GitHub）：https://github.com/en-wl/wordlist
- cbindgen（GitHub）：https://github.com/mozilla/cbindgen
- UniFFI（GitHub）：https://github.com/mozilla/uniffi-rs
- Microsoft Traditional Chinese IME 支援頁面：https://support.microsoft.com/en-us/Windows/Hardware/Input-Devices/microsoft-traditional-chinese-ime
- Pinyin Joe（Microsoft IME 熱鍵說明）：https://pinyinjoe.com/windows-10/windows-10-chinese-advanced-language-bar-ime-pad-hotkeys.htm

**未成功取得原文的來源**（已列為待確認）：
- https://github.com/lukhnos/gramambular2（HTTP 404）
- https://github.com/McBopomofo/McBopomofo（HTTP 404，改用 openvanilla 路徑）
- https://github.com/g0v/moedict-webkit（未抓到 LICENSE 原文）
