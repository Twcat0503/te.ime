# te.ime 研究報告：M2 詞庫來源——字音、詞表、詞頻的授權查證與推薦

- 研究範圍：M2 需要的三層資料（字音、詞表、詞頻）有哪些來源、授權為何、哪些可以進 repo；不含英文詞表
- 研究日期：2026-12-06（所有來源的存取日皆為 2026-12-06；同日補充 CNS11643 注音欄與 Unicode 對照表的實際檢查）
- 研究性質：三個 Claude Haiku 子代理分別查「字音」「詞表」「詞頻語料」並讀原文；主代理親自核對兩項：以 `gh api` 讀小麥注音的授權檔與 `Source/Data/` 目錄，以 HTTP HEAD 取得 CNS11643 `Properties.zip` 的檔案大小。其餘項目由子代理讀取。初稿沒有下載任何資料檔；同日經維護者同意，主代理下載 `Properties.zip` 與 `MapingTables.zip` 到工作區外的暫存目錄檢查注音欄（見「CNS11643 注音欄檢查」）。沒有把任何資料放進 repo。
- 可信度：【已驗證】查證者實際讀到原文（網頁、檔案、`gh api` 回應或 HTTP 回應標頭）；【已驗證，社群】讀到第三方描述（本篇沒有用到）；【搜尋摘要】只讀到搜尋結果摘要，沒有讀到原文；【推論】由已驗證事實推出的判斷；【未查到】找不到、抓取失敗或沒有查
- 本研究不是法律意見；授權判斷以 [data-sources](../data-sources.md) 的審查為準。推薦的最終決定在 [ADR-0010](../adr/0010-m2-dictionary-sources.md)（維護者 2026-12-06 接受）。

## 結論

**M2 沒有授權乾淨、可直接使用的現成注音詞庫。推薦以小麥注音（MIT）的詞表、詞讀音與初始詞頻起步，字音用 CNS11643 全字庫（OGDL-Taiwan-1.0）校對補字，詞頻之後再以政府公開文字重算。** 小麥注音的授權本身是 MIT，剩下的是來源風險；ADR-0010 已解除 data-sources 的禁止。

### 推薦組合

| 層 | 推薦來源 | 授權（SPDX） | 狀態 |
| --- | --- | --- | --- |
| 詞表＋詞讀音＋初始詞頻 | 小麥注音（McBopomofo）`Source/Data` 的 `BPMFBase.txt`、`BPMFMappings.txt`、`phrase.occ`，固定在某個 commit | MIT | 推薦，但有來源風險（見「詞表來源」）；ADR-0010 已解除 data-sources 的禁止 |
| 字音校對、補字 | CNS11643 全字庫屬性資料 `Properties.zip`（注音欄） | OGDL-Taiwan-1.0 | 推薦，只當校對與補字：格式、Unicode 對照已驗證；讀音是聯集（台灣審音、又讀、變調都列，沒有標示哪個是主讀音），不能當主讀音來源 |
| 詞頻重算（之後，非 M2 首版必要） | 中華民國政府公開文字（法規、公文、新聞稿；著作權法第 9 條不得為著作權標的） | 不適用（不受著作權保護） | 推薦作為第一語料；注意各網站服務條款與抓取限制 |
| 詞頻重算（選項） | 中文維基百科 dump | CC-BY-SA-4.0 | 選項；採用時詞頻檔維持 CC BY-SA 4.0、另開 ADR（ADR-0004 的有意識決定） |
| 語料正規化工具（建置流程用，不打包） | OpenCC `TWPhrases.txt` 等台灣用語對照 | Apache-2.0 | 可用；沒有注音、沒有詞頻，只能當轉換與核對參考 |
| 字級拼音參考 | Unicode Unihan `kMandarin` | Unicode-3.0 | 可用，但只有漢語拼音、偏大陸審音，只當交叉比對 |

### 理由

- 沒有任何一份「帶注音、台灣詞彙、授權乾淨」的詞庫可以直接用；小麥注音是唯一同時有注音、詞頻、台灣用語、寬鬆授權的來源。全部自建要自己標十幾萬詞的注音，不切實際。【推論】
- 小麥注音的授權是 MIT：repo 根目錄只有一份 `LICENSE.txt`，`Source/Data/` 內沒有另外的授權檔或授權聲明。【已驗證】剩下的問題是來源：`phrase.occ` 的計次語料與 `Chang_CLSW6_2005.list` 的來源不明（見「詞表來源」）。
- 字音層另用 CNS11643 校對，因為它的授權條款清楚（OGDL-Taiwan-1.0：可商用、可改作、無 share-alike，只要依格式顯名）。【已驗證】注音欄與 Unicode 對照已檢查（見「CNS11643 注音欄檢查」）：台灣審音的讀音都在，但也列了其他讀音，所以只用來校對、補小麥注音沒有的字。
- 殘留的來源風險有兩個降低方法：向小麥注音維護者詢問語料來源（是否開 issue 由維護者決定，這是對外動作），以及之後用政府公開文字重算詞頻。【推論】

### 不採用的小麥注音檔案

- `bpmfvs-pua.txt`、`bpmfvs-variants.txt`：注音 IVS 字型的破音標記，輸入法用不到；且衍生自 bpmfvs 的讀音整理檔，該讀音表的來源含教育部《重編國語辭典》。
- `heterophony1.list`、`heterophony2.list`、`heterophony3.list`：來源未確認。

## 需求與限制

M2 需要三層資料：

1. **字音**：單字 → 注音（含多音字），台灣審音。
2. **詞表**：詞 → 注音，台灣用語。
3. **詞頻（單元語言模型）**：詞的出現次數，用來排序候選與選最佳路徑。

限制：

- 專案授權為 Apache-2.0（[ADR-0007](../adr/0007-project-license-apache-2.md)）。
- [ADR-0004](../adr/0004-license-clean-data.md) 禁止 ND、非商用、授權不明的資料；CC BY-SA 只能「有意識決定」，且衍生資料維持 CC BY-SA。
- 資料進 repo 前，要先在 [data-sources](../data-sources.md) 登記並審過。
- M2 首版只要有一份能用的詞表與詞頻；重算詞頻不是首版必要。

## 與先前紀錄的差異

本次補查推翻或更新了研究 [04](04-engine-and-dictionary.md) 與 data-sources 的幾處說法。04 已加補註；data-sources 已同步更正說明並新增候選與禁止來源，但小麥注音資料檔的禁止要等 ADR-0010 被維護者接受後才解除。

| 項目 | 先前紀錄 | 本次查到 | 影響 | 來源 |
| --- | --- | --- | --- | --- |
| 小麥注音資料檔 | 04 與 data-sources：授權未確認（程式碼 MIT，資料另計），列入禁止；04 以為資料在 `data/` | 主代理以 `gh api` 讀到 repo 根目錄只有一份 `LICENSE.txt`（MIT，著作權人 Mengjuei Hsieh et al.，2011–2026）；資料實際在 `Source/Data/`，該目錄內沒有另外的授權檔或授權聲明【已驗證】 | 授權本身是 MIT；剩下的問題是來源（見「詞表來源」）。依 data-sources 規則，解除禁止要另開 ADR（ADR-0010） | 1、2 |
| libchewing-data | data-sources：無授權聲明；04：未確認，README 未寫授權 | `dict/chewing/tsi.csv` 檔頭有 `# dc:license,LGPL-2.1-or-later`、`# dc:rights,Copyright (c) 2025 libchewing Core Team`、`# dc:identifier,2025.11.17`；repo 根目錄仍沒有 LICENSE 檔，已封存（最後 push 2026-03-22）【已驗證】 | 授權從「未確認」變成 LGPL-2.1-or-later；仍不可用：LGPL，且來源含《重編國語辭典修訂本》（CC BY-ND） | 8、9 |
| OpenCC 字典 | 04：字典授權未明；data-sources：先確認字典授權 | `data/dictionary/TWPhrases.txt` 檔頭寫 `License: Apache-2.0`，repo LICENSE 為 Apache-2.0【已驗證】 | 可當建置流程的正規化工具；但它是簡繁與台灣用語轉換對照，沒有注音與詞頻，每條內容的來源未逐條查證 | 13 |
| 教育部《國語辭典簡編本》 | 04 與 data-sources：授權未確認，比照修訂本處理 | 教育部頁面明載《國語小字典》《國語辭典簡編本》《重編國語辭典修訂本》《成語典》皆為 CC BY-ND 3.0 臺灣，不得修改【已驗證】；沒有找到任何教育部國語詞典改採 OGDL 或 CC BY【未查到】 | 簡編本從「未確認」變成確認為 ND；禁止的結論不變 | 12 |
| LibTaBE | data-sources 候選表：BSD-3-Clause，只取 BSD 部分 | Debian 封存的 COPYING 是 BSD 式三條款，但寫明只適用於主要部分；`tsi.src` 的詞表 95% 以上來自 Chih-Hao Tsai 詞表，另參考 IOME、Xcin（授權未查）；頻率來自 1999 年台灣網頁語料（中研院 CSLab，需許可）；注音有缺漏與錯誤【已驗證】 | 只當交叉比對，不當來源；data-sources 候選表的備註已同步更新 | 10 |

另外，04 與 data-sources 寫的「OGDv1」就是「政府資料開放授權條款－第 1 版」，SPDX 識別碼為 OGDL-Taiwan-1.0，本篇統一用後者。CNS11643 的授權，本次查到的寫法是「屬性資料與程式用 OGDL，字型用 OFL，兩者擇一」（見「字音來源」）。

## 詞表來源

### 小麥注音（openvanilla/McBopomofo）

- 授權：MIT，見上一節。最後 push 2026-12-05。【已驗證】
- `Source/Data/` 的檔案與大小（主代理以 `gh api` 列目錄）：【已驗證】

  | 檔案 | 大小（位元組） | 內容與格式 | 判定 |
  | --- | --- | --- | --- |
  | `BPMFBase.txt` | 720,858 | 字級讀音，含 big5 標記欄位；約 26,536 行（子代理量測） | 採用 |
  | `BPMFMappings.txt` | 5,079,997 | 「詞 注音…」，例：「一一 ㄧ ㄧ」 | 採用 |
  | `phrase.occ` | 1,787,685 | 「詞 出現次數」；約 163,295 行（子代理量測） | 採用 |
  | `bpmfvs-variants.txt` | 425,289 | 注音 IVS 字型的破音標記 | 不採用 |
  | `bpmfvs-pua.txt` | 18,750 | 同上 | 不採用 |
  | `heterophony1.list`、`heterophony2.list`、`heterophony3.list` | 7,009、880、225 | 來源未確認 | 不採用 |
  | `exclusion.txt` | 33,600 | 用途沒有查 | 未評估 |

  另有 `BPMFPunctuations.txt`、`Symbols.txt`、`Macros.txt`，以及 `curation/`（Python 整理工具）、`memo/`、`bin_legacy/` 目錄。
- 詞頻語料：`Source/Data/textpool.rc` 指向 `corpus_path = ~/textpool.11262021`（之前有 2013–2016 多個版本，已註解）；`curation` 的 `mcbpmf-count-occurrences` 依詞表在語料中計數。語料本身不在 repo。設定檔內容【已驗證】；語料的內容與授權【未查到】。
- 詞表來源：`Source/Data/bin_legacy/README`（舊工具說明，2024-10 起 `bin_legacy` 標為 DEPRECATED）記載早期詞表的做法：把 libtabe 的 `tsi.src` 去掉注音，與 `big5.list`、`Chang_CLSW6_2005.list` 合併、取 5 字以內，再用自己的語料重新計次。【已驗證】`Chang_CLSW6_2005.list` 的來源與授權【未查到】；現行資料與早期詞表的差異【未查到】，所以早期詞表的來源是否仍在現行資料裡也不知道。
- 新詞讀音：`Source/Data/README.md` 說新詞的讀音用 `reading_guesser` 先猜再人工確認；詞庫編輯規則在 wiki「詞庫開發說明」（沒有讀）。【已驗證】（README）
- 破音標記：`ACKNOWLEDGEMENTS.md` 寫明注音字型的破音字標記資料衍生自「注音 IVS 字型規格專案」的國字讀音整理檔，該專案作者為 But Ko，採 Apache License v2.0 發布。【已驗證】bpmfvs README 只寫「本規格內相關程式碼以 Apache 2.0 授權發行」；其 `phonetic/` 讀音表的收錄原則列出的來源含教育部國語一字多音審訂表、教育部《重編國語辭典》（9,955 字）、國家教育研究院化學名詞用字、全字庫與新酷音交集、輕聲與地名人工整理、1999 年版審訂表。【已驗證】（子代理讀取）讀音表本身的授權【未查到】。

殘留風險與判斷：【推論】

- 字詞讀音與出現次數接近事實資料，個別條目不易受著作權保護；但 ADR-0004 採保守標準，所以排除 bpmfvs 衍生檔，並把「詞頻語料不明」「`Chang_CLSW6_2005.list` 來源不明」列為殘留風險。
- 降低風險的方法：向小麥注音維護者詢問（是否開 issue 由維護者決定，這是對外動作）；之後用政府公開文字重算詞頻。

### 其他詞表來源（都不推薦）

| 來源 | 授權 | 判定 | 原因 | 可信度 |
| --- | --- | --- | --- | --- |
| libchewing-data `tsi.csv`（約 160,462 行，「詞,頻率,注音」）、`word.csv`（約 26,105 行，「字,0,注音」） | LGPL-2.1-or-later（檔頭） | 不可 | LGPL；來源含重編國語辭典（CC BY-ND）、NAER 詞頻等 | 【已驗證】 |
| libtabe `tsi.src`（138,614 詞，Big5） | BSD 式三條款（Debian 封存的 COPYING，只涵蓋主要部分） | 只當交叉比對 | 詞表 95% 以上來自 Chih-Hao Tsai 詞表，另參考 IOME、Xcin（授權未查）；頻率來自 1999 年台灣網頁語料（中研院 CSLab，需許可）；注音有缺漏與錯誤 | 【已驗證】（README、COPYING） |
| vChewing（唯音）先鋒語料庫 | 編譯成果 MulanPSL-2.0；詞頻的 NAER 授權僅限非商業 | 不可（已禁） | 來源含《重編國語辭典修訂本 2015》六字以內詞語（CC BY-ND 3.0）、NAER 非商用詞頻 | 【已驗證】（VanguardLexicon README） |
| 教育部《國語小字典》《國語辭典簡編本》《重編國語辭典修訂本》《成語典》 | CC BY-ND 3.0 臺灣（教育部頁面明載，不得修改） | 不可（已禁） | ND；沒有找到任何教育部國語詞典改採 OGDL 或 CC BY | 【已驗證】（授權）；【未查到】（改授權） |
| OpenCC `TWPhrases.txt`（約 889 行）、`TWPhrasesRev.txt`、`TWVariants.txt` | Apache-2.0 | 只當正規化工具 | 是簡繁與台灣用語轉換對照，不是詞表，沒有注音與詞頻；每條內容的來源未逐條查證 | 【已驗證】 |
| jieba `dict.txt.big`（約 8.58 MB） | 程式碼 MIT；詞典檔無授權聲明 | 不可 | 作者在 issue #2 自述來源含 1998 人民日報、MSR 語料、小說經 ICTCLAS 斷詞；偏簡體 | 【已驗證】 |
| CC-CEDICT（約 12 萬筆） | CC BY-SA 4.0（官網 wiki 現行聲明；維基百科記 2007 年採 BY-SA 3.0） | 不推薦 | 漢語拼音、非台灣讀音；share-alike | 【已驗證】 |
| 中文維基詞典 | GFDL 與 CC BY-SA 4.0 雙授權 | 不推薦打包 | share-alike；只能人工參考 | 【已驗證】 |
| mozillazg `phrase-pinyin-data`、`pinyin-data` | repo MIT | 不可 | 併入 CC-CEDICT（BY-SA）、漢典 zdic 等上游，MIT 管不到上游；拼音、偏簡體 | 【已驗證】 |
| Rime `rime-essay`（`essay.txt` 約 442,685 行，「詞 TAB 次數」） | LGPL-3.0 | 不可 | AUTHORS 寫參考了新酷音（LGPL）、萌典（源自教育部辭典，已禁） | 【已驗證】 |
| Rime `rime-terra-pinyin`、`rime-luna-pinyin` | LGPL-3.0 | 不可 | 拼音方案，非注音 | 【已驗證】 |
| bpmfvs `phonetic/` 讀音表 | 程式碼 Apache-2.0；讀音表授權未明 | 不可 | 來源含重編國語辭典 | 【已驗證】（子代理讀取） |
| 中研院 CKIP 平衡語料庫詞頻、中文詞彙網路（CWN）、廣義知網 | 計算語言學學會協議：僅限非營利學術研究，衍生詞頻不得用於商業產品；CWN 規範「僅供學術研究，不得有任何商業行為」 | 不可 | 非商用 | 【搜尋摘要】 |

## 字音來源

字級讀音的來源有兩個：小麥注音的 `BPMFBase.txt` 本身就是字級讀音（見上一節），所以字音層實際上也先由它提供；CNS11643 的角色是校對與補字。【推論】

| 來源 | 授權 | 判定 | 重點 | 可信度 |
| --- | --- | --- | --- | --- |
| CNS11643 全字庫屬性資料 `Properties.zip`（data.gov.tw 資料集 5961；官網 www.cns11643.gov.tw） | OGDL-Taiwan-1.0 或 OFL-1.1 擇一（屬性資料與程式用 OGDL，字型用 OFL） | 推薦（只當校對與補字） | 資料集列出 7 類屬性，含注音與拼音；格式、字數、多音表示、Unicode 對照已檢查（見「CNS11643 注音欄檢查」）；讀音是聯集，台灣審音都在但沒有主讀音標示。release 內容最後更新 2026-10-28、metadata 2026-11-16 | 授權【已驗證】；格式與對照【已驗證】；台灣審音的判斷【推論】 |
| 同上，檔案大小 | — | — | 主代理以 HTTP HEAD 查 `https://www.cns11643.gov.tw/opendata/Properties.zip`：200、`application/zip`、3,158,491 位元組、Last-Modified 2026-08-05 | 【已驗證】 |
| OGDL-Taiwan-1.0 條款 | — | — | 不限目的、時間、地域，免授權金，可商用；可改作、散布、再授權；須依附件格式顯名（提供機關、年份、資料集名稱與版本、授權連結），未顯名視為未取得授權；明定與 CC BY 4.0 相容；無 share-alike；不授予專利與商標 | 【已驗證】（data.gov.tw/license） |
| 官網署名字樣 | — | — | 要標示「數位發展部」、全字庫全名與官網網址 | 【搜尋摘要】 |
| Unicode Unihan `kMandarin`、`kHanyuPinyin` | Unicode-3.0（Unicode License v3；副本要保留版權與授權聲明） | 只當參考 | 只有漢語拼音；`kMandarin` 有兩個值時，第一個是 zh-Hans 偏好、第二個是 zh-Hant（台灣）偏好；`kHanyuPinyin` 來自《漢語大字典》，34,130 字 | 【已驗證】（TR38） |
| 教育部國語一字多音審訂表 | 未查到 | 暫不可 | 最權威的台灣多音字標準，但 data.gov.tw 找不到資料集，授權未知；要用需書面詢問教育部 | 【未查到】 |
| libchewing-data `word.csv` | LGPL-2.1-or-later | 不可 | 見「其他詞表來源」 | 【已驗證】 |

## CNS11643 注音欄檢查（2026-12-06）

經維護者同意，主代理下載 `https://www.cns11643.gov.tw/opendata/Properties.zip`（HTTP 200、`application/zip`、3,158,491 位元組，SHA-256 `3D56EF14CC8099893245DAC58FE4718D2FA64812B9159352A98A4588AD3EFA5C`），解壓到工作區外的暫存目錄，只讀取、不執行，以標準函式庫的 Python 腳本統計。檔案沒有進 repo。【已驗證】

- 壓縮檔有 14 個檔案：注音、倉頡、筆畫、部首、部件、筆順、字形來源、兩份拼音對照表，以及一份說明文件；全部是沒有 BOM 的 UTF-8。【已驗證】
- `CNS_phonetic.txt`：每行「CNS 字碼 TAB 注音」，字碼寫成「字面-編碼」（字面為十進位，編碼為四位十六進位，例如 `1-4421`）。117,249 行、96,845 個字碼，全部符合這個格式。【已驗證】
- 多音表示：一個讀音一行，同一字碼重複出現。15,527 個字碼有兩個以上讀音，最多 10 個；只有 1 個字碼有完全相同的重複行。【已驗證】
- 聲調：一聲不標（25,916 行），二到四聲標在最後（91,114 行），輕聲符號 `˙` 放在最前面（219 行）。只用標準注音符號 U+3105–U+3129，沒有台語、客語的擴充注音。【已驗證】
- 字面分布：第 1、2 字面（常用、次常用，相當於 Big5 範圍）共 13,054 個字碼，其餘在第 3–7、9–19、24 字面。【已驗證】
- **字碼不是 Unicode**：要用這份注音，必須另外取得同一資料集的 `MapingTables.zip`（CNS 對 Unicode 的對照表）。【已驗證】（說明文件與欄位內容）

### Unicode 對照與字音抽查

經維護者同意，主代理下載 `https://www.cns11643.gov.tw/opendata/MapingTables.zip`（HTTP 200、`application/zip`、809,868 位元組、Last-Modified 2026-08-05，SHA-256 `4502FCF7B433D679DEE51127298929543EC7F4AA99BE93CD219DF1552BC3D2BF`），同樣只在暫存目錄讀取。【已驗證】

- 內容：CNS 對 Unicode（BMP、第 2、3、15 字面四個檔）、CNS 對 Big5（含 Big5E、倚天外字、符號）、四種政府內碼與 25 個縣市地政對照表，以及說明文件。格式都是「CNS 字碼 TAB 十六進位碼位」，沒有 BOM 的 UTF-8。【已驗證】
- Unicode 對照共 104,680 個 CNS 字碼，一對一：沒有一個字碼對到兩個碼位，也沒有兩個字碼共用一個碼位。其中 20,659 個在第 15 字面，是 Unicode 私用區（PUA），輸入法不能輸出。【已驗證】
- 注音表的 117,249 行都對得到 Unicode；21,981 行落在私用區，要排除。其餘對到 76,872 個字（BMP 27,502、第 2 字面 48,722、第 3 字面 648），其中 13,897 字有兩個以上讀音。【已驗證】
- Big5 常用字 5,401 字、次常用字 7,650 字（對照表內的數量）全部有讀音。【已驗證】
- `1-4421` 對到 U+4E00「一」（Unicode 與 Big5 `A440` 兩份對照表一致），讀音是 ㄧ、ㄧˊ、ㄧˋ：變調讀音也收進來了。「不」同樣有 ㄅㄨˊ、ㄅㄨˋ，另有 ㄈㄡ、ㄈㄡˇ、ㄈㄨ 等古音。【已驗證】
- 抽查 18 個兩岸審音不同的字（垃圾微危企質擁癌液暫髮誼和帆蝸綜骰頸）：台灣審音的讀音全部都在。其中 6 字只有台灣讀音（垃 ㄌㄜˋ、危 ㄨㄟˊ、企 ㄑㄧˋ、髮 ㄈㄚˇ、蝸 ㄍㄨㄚ、綜 ㄗㄨㄥˋ），其餘同時列出別的讀音（例如 癌 ㄞˊ ㄧㄢˊ、液 ㄧˋ ㄧㄝˋ、暫 ㄓㄢˋ ㄗㄢˋ、擁 ㄩㄥ ㄩㄥˇ），而且沒有標示哪一個是主讀音、也不依常用程度排序。【已驗證】（讀音）；哪個讀音是台灣審音，是依主代理對教育部審訂結果的記憶判斷，沒有對照審訂表【推論】
- 常用多音字的讀音齊全，例如 行 ㄏㄤˊ ㄏㄤˋ ㄒㄧㄥˊ ㄒㄧㄥˋ、著 ˙ㄓㄜ ㄓㄠ ㄓㄠˊ ㄓㄨˋ ㄓㄨㄛˊ、樂 ㄌㄜˋ ㄌㄠˋ ㄧㄠˋ ㄩㄝˋ。【已驗證】

結論：CNS11643 的字音是「所有讀音的聯集」，涵蓋完整、授權乾淨，但沒有主讀音與常用度。所以它適合（1）檢查小麥注音的字音有沒有不存在的讀音、（2）替小麥注音沒有的字補讀音（以最低次數加入），不適合當主讀音來源；對小麥注音已有的字直接加入 CNS 的全部讀音，會讓大陸審音、古音、變調變成候選。字的讀音與排序以小麥注音為主。【推論】

說明文件的欄位說明與實際內容一致：注音表兩欄（字碼、注音），拼音表六欄（注音、漢語、注音第二式、耶魯、韋式、通用）。【已驗證】

## 詞頻語料

M2 首版直接用小麥注音的 `phrase.occ` 當初始詞頻；以下是「之後重算詞頻」的語料選擇，與其法律基礎。

> 2026-12-13 補充：[研究 15](15-bigram-corpus.md) 為前後文（bigram）重新查了語料。政府網站另有資料開放宣告（OGDL 第 1 版），依據要寫成「第 9 條＋OGDL」兩層；法規的「得」多讀 ㄉㄜˊ，不適合計數；立法院公報的開放資料平臺是 OGDL 第 1 版；libchewing-data 只有 GitHub 副本封存，Codeberg 上仍在維護。以下結論不改寫，差異見研究 15 的「與先前紀錄的差異」。

### 法律基礎

- CC 官方 wiki 與 FAQ：只是事實資訊匯編的資料庫不受著作權保護；歐盟的資料庫特別權（sui generis database right）獨立於著作權，只要有「實質投資」就保護，CC 4.0 以與著作權相同的條件授權該權利；「實質部分」沒有明確門檻。【已驗證】
- Wikimedia 的 Wikilegal：美國法下事實資料不受著作權保護，抽取資訊通常不侵權，整份複製資料庫可能侵權。【已驗證】
- 台灣著作權法第 9 條：憲法、法律、命令、公文（含公務員職務上製作的公告、講稿、新聞稿等）及其翻譯、編輯物，不得為著作權標的。【已驗證】（law.moj.gov.tw 英文版）私人翻譯的法規仍可能受保護【搜尋摘要】。網站服務條款與著作權是兩回事，要逐站確認。【推論】
- 只散布詞的出現次數（不含原文），大概率不構成改作；保守做法是照來源授權的義務走（署名、授權連結、標示處理方式）。【推論】
- 子代理之間的分歧與主代理的判斷：【推論】詞表子代理認為 CC BY-SA 資料「不能打包進 Apache-2.0 專案」（CC 相容清單只列 BY-SA 4.0、Free Art 1.3、GPLv3）。主代理的判斷是：相容清單指的是把 BY-SA 素材改作後以其他授權釋出；資料檔可以維持自己的授權（CC BY-SA 4.0），和 Apache-2.0 的程式碼分開散布、一起打包，這正是 ADR-0004 允許的「有意識決定、衍生資料維持 CC BY-SA」。代價是專案授權變成混合，散布時要附 CC BY-SA 的聲明。所以維基百科列為選項，不是首選。本研究不是法律意見。

### 語料清單

| 語料 | 授權 | 判定 | 台灣用語 | 可信度 |
| --- | --- | --- | --- | --- |
| 政府法規、公文、新聞稿（行政院、總統府等） | 著作權法第 9 條，不受保護 | 首選（之後重算詞頻用） | 是，偏正式、行政用語 | 【已驗證】（法條）；各站條款【未查到】 |
| 立法院公報 | 未查到 | 待查 | 是 | 【未查到】 |
| 中文維基百科 dump（最新目錄 20261201） | CC BY-SA 4.0 | 選項 | 混合：dump 內是編輯者原始用字，繁簡轉換是顯示時才做，要先用 OpenCC 轉成台灣用字再計數 | 授權【搜尋摘要】（Wikimedia 條款頁抓取 404）；目錄【已驗證】 |
| Google Books Ngram（中文） | CC BY 3.0，要求標示 Google | 只當參考 | 以簡體、舊書為主 | 【搜尋摘要】 |
| OpenSubtitles zh_TW（OPUS） | 不明（HF 卡片 license 為 unknown） | 不推薦 | 是 | 【搜尋摘要】 |
| PTT、Dcard | 無授權，平台條款限制抓取，有個資風險 | 不推薦 | 是 | 【推論】 |
| CulturaX（zh） | 依 mC4 與 OSCAR；zh 約 2.19 億文件 | 不推薦（授權鏈複雜、含個資） | 混合 | 【已驗證】（HF 頁面） |
| FineWeb-2、MADLAD-400、Leipzig 中文 | 未查到（抓取失敗或截斷） | 待查 | — | 【未查到】 |
| wordfreq 中文 | 程式碼 Apache-2.0；資料 CC BY-SA 4.0；中文詞表來自 Jieba | 不可 | 來源不可追溯 | 【已驗證】（LICENSE、NOTICE） |
| 中研院平衡語料庫詞頻 | 僅限非營利 | 不可 | 是 | 【搜尋摘要】 |

## 未驗證與下一步

1. ~~下載 `Properties.zip` 與 `MapingTables.zip`，檢查注音欄、對照 Unicode、抽查審音~~：2026-12-06 完成（見「CNS11643 注音欄檢查」）。剩下：取得小麥注音的資料後，統計兩者字音的差異（小麥注音有、CNS 沒有的讀音要人工看）。
2. 向小麥注音維護者詢問 `phrase.occ` 的語料（`textpool.11262021`）與 `Chang_CLSW6_2005.list` 的來源。是否開 issue 由維護者決定。
3. 讀小麥注音 wiki「詞庫開發說明」（未讀）。
4. 確認 `heterophony*.list` 的來源。
5. 確認政府公開文字的取得管道與各站條款；確認立法院公報的授權。
6. 採用前讀完並保存版本：Wikimedia 條款原文、OGDL 條款全文、Unicode License 全文。
7. ~~資料放進 repo 與 `NOTICE` 的標示~~：2026-12-06 隨匯入工具完成（`data/mcbopomofo/`，[ADR-0012](../adr/0012-mcbopomofo-import.md)）。

## 來源（存取日 2026-12-06）

「差異」一節的來源欄對應下列編號。

1. 小麥注音授權檔（主代理以 `gh api` 讀）：<https://github.com/openvanilla/McBopomofo/blob/master/LICENSE.txt>
2. 小麥注音 `Source/Data/` 目錄（主代理以 `gh api` 列目錄）：<https://github.com/openvanilla/McBopomofo/tree/master/Source/Data>
3. 小麥注音資料說明：<https://github.com/openvanilla/McBopomofo/blob/master/Source/Data/README.md>
4. 小麥注音語料設定：<https://github.com/openvanilla/McBopomofo/blob/master/Source/Data/textpool.rc>
5. 小麥注音舊工具說明：<https://github.com/openvanilla/McBopomofo/blob/master/Source/Data/bin_legacy/README>
6. 小麥注音致謝（破音標記來源）：<https://github.com/openvanilla/McBopomofo/blob/master/ACKNOWLEDGEMENTS.md>
7. bpmfvs：<https://github.com/ButTaiwan/bpmfvs>、<https://github.com/ButTaiwan/bpmfvs/tree/master/phonetic>
8. libchewing-data `tsi.csv`（檔頭授權）：<https://github.com/chewing/libchewing-data/blob/master/dict/chewing/tsi.csv>
9. libchewing：<https://github.com/chewing/libchewing>
10. libtabe（Debian sources）：<https://sources.debian.org/src/libtabe/0.2.6-1/COPYING/>、<https://sources.debian.org/src/libtabe/0.2.6-1.2/tsi-src/README>
11. vChewing：<https://github.com/vChewing/vChewing-VanguardLexicon/blob/main/README.MD>、<https://github.com/vChewing/vChewing-macOS>
12. 教育部國語辭典授權頁：<https://depart.moe.edu.tw/ED2400/cp.aspx?n=D509C3C9F6F496FD>
13. OpenCC：<https://github.com/BYVoid/OpenCC/blob/master/LICENSE>、<https://github.com/BYVoid/OpenCC/tree/master/data/dictionary>
14. jieba issue #2（詞典來源自述）：<https://github.com/fxsjy/jieba/issues/2>
15. CC-CEDICT 與 CC 相容授權清單：<https://cc-cedict.org/wiki/start>、<https://creativecommons.org/compatiblelicenses>
16. 中文維基詞典版權：<https://zh.wiktionary.org/wiki/Wiktionary:版權>
17. mozillazg：<https://github.com/mozillazg/phrase-pinyin-data>、<https://github.com/mozillazg/pinyin-data>
18. Rime `rime-essay` AUTHORS：<https://github.com/rime/rime-essay/blob/master/AUTHORS>
19. CNS11643 全字庫：<https://data.gov.tw/dataset/5961>、<https://data.gov.tw/license>、<https://www.cns11643.gov.tw/pageView.jsp?ID=59&la=1>
20. OGDL-Taiwan-1.0（SPDX）：<https://spdx.org/licenses/OGDL-Taiwan-1.0.html>
21. CNS11643 `Properties.zip`：初稿只取 HTTP HEAD；同日下載檢查：<https://www.cns11643.gov.tw/opendata/Properties.zip>；Unicode 對照表 `MapingTables.zip`：<https://www.cns11643.gov.tw/opendata/MapingTables.zip>
22. Unicode License 與 Unihan（TR38）：<https://www.unicode.org/license.txt>、<https://www.unicode.org/reports/tr38/>
23. CC 資料庫特別權與 FAQ：<https://wiki.creativecommons.org/4.0/Sui_generis_database_rights>、<https://creativecommons.org/faq/>
24. Wikilegal 資料庫權：<https://meta.wikimedia.org/wiki/Wikilegal/Database_Rights>
25. 著作權法（全國法規資料庫英文版）：<https://law.moj.gov.tw/ENG/LawClass/LawAll.aspx?pcode=J0070017>
26. 中文維基百科 dump 目錄：<https://dumps.wikimedia.org/zhwiki/>
27. CulturaX：<https://huggingface.co/datasets/uonlp/CulturaX>
28. wordfreq NOTICE：<https://github.com/rspeer/wordfreq/blob/master/NOTICE.md>
29. 計算語言學學會授權協議（搜尋摘要）：<https://www.aclclp.org.tw/doc/wlawf_agr_c.pdf>
30. 中文詞彙網路授權（搜尋摘要）：<https://lope.linguistics.ntu.edu.tw/cwn2/licence>
