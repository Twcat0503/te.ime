# 資料來源登記表

依 [ADR-0004](adr/0004-license-clean-data.md)：任何詞庫、語言模型、字表、英文詞表在進入 `data/` 之前，必須先在這裡登記並審過。依據研究 [04](research/04-engine-and-dictionary.md)；M2 詞庫來源的查證見研究 [11](research/11-dictionary-sources.md)，採用方案見 [ADR-0010](adr/0010-m2-dictionary-sources.md)。本表不是法律意見。

## 已採用

| 來源 | 版本／取得日期 | 授權（SPDX） | 可再散布 | 可修改 | 可商用 | 標示義務 | 用途 | 處理方式 | 審查人／日期 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| McBopomofo `Source/Data/BPMFBase.txt`、`BPMFMappings.txt`、`phrase.occ` | commit `d2ab27f4cb637307ec19cb0ac0ec04c8869f5439`（2026-12-05）；檔案大小 720,858／5,079,997／1,787,685 位元組；2026-12-06 取得，原樣放在 `data/mcbopomofo/`（SHA-256 記在該目錄的 README） | MIT | 是 | 是 | 是 | 保留版權聲明（Copyright (c) 2011-2026 Mengjuei Hsieh et al.）與 MIT 全文 | 字級讀音、詞表、詞讀音、初始詞頻 | 以 `te-dict import-mcbopomofo` 轉成來源格式（規則見 [ADR-0012](adr/0012-mcbopomofo-import.md)），再建成唯讀二進位詞庫（[ADR-0011](adr/0011-dictionary-format-and-conversion.md)），建置時由 `te-data` 嵌入各平台的二進位（[ADR-0013](adr/0013-builtin-dictionary.md)，散布時要附 `NOTICE` 與 MIT 全文）；`NOTICE` 已標示；殘留風險見 ADR-0010 | 維護者／2026-12-06 |
| SCOWLv2（ESDB）英文詞表：以上游 `scowl` 工具產生的美式 size 35／50／60 詞表 | en-wl/wordlist tag `rel-2026.02.25`（commit `7e99edab8e32f9f9ea2b15f249ca8d4d67237410`）；2026-12-08 產生，原樣放在 `data/scowl/`（43,920／88,952／109,905 行，393,844／820,575／1,033,788 位元組；產生指令與 SHA-256 記在該目錄的 README） | `LicenseRef-SCOWL`（HPND 類） | 是 | 是 | 是 | 附主聲明（Copyright 2000-2026 by Kevin Atkinson 與許可聲明）；美式、size 80 以下的產生詞表只適用主聲明，UKACD、澳洲英文與 WordNet 的聲明不適用；不用 Hunspell 的 `.aff`，所以 BSD 聲明也不適用（[研究 13](research/13-english-wordlist-and-detection.md)） | 中英判斷的輔助（[ADR-0017](adr/0017-smart-english-detection.md) 第二版），三級當常用程度；size 50 已由 `te-data` 轉成小寫後嵌入二進位，用於英文後接注音的切分（[ADR-0019](adr/0019-split-english-before-zhuyin.md)）；三個 size 合成保留大小寫與撇號的英文候選詞表嵌入二進位，size 當常用程度（[ADR-0038](adr/0038-english-word-selection.md)，2026-12-15） | 上游工具 `word-list <size> A 1`（美式拼法、變體等級 1）的輸出原樣保存，上游的 `Copyright` 原檔放在同目錄；`NOTICE` 已加主聲明；安裝與發佈一併附上 `data/scowl/Copyright`（2026-12-08 起，同小麥注音授權檔的做法）。COCA 的 3-gram 資料在作者簽的 NDA 範圍內使用，詞表不含 COCA 文字 | 維護者／2026-12-08 |
| Tatoeba 中文句（`cmn` 分語言匯出：`cmn_sentences.tsv.bz2`、`cmn_transcriptions.tsv.bz2`） | 2026-12-12 的匯出，2026-12-13 下載（1,261,971／2,644,897 位元組，SHA-256 記在[研究 16](research/16-bigram-experiment.md)）；以 `data/bigram/README` 記錄的快照為準 | `LicenseRef-CC-BY-2.0-FR`（CC BY 2.0 FR；SPDX 清單只有 `CC-BY-2.0` 通用版，沒有法國版） | 是 | 是（第 4 條 a 款只要求原作照本授權散布，衍生作品不必沿用） | 是（只用文字句子；使用條款 6.5 提到部分語音有非商用條件，不用語音） | 第 4 條 b 款：以適合媒介的合理方式標示原作者、作品名稱與 URI，並說明衍生作品如何使用原作。寫「Tatoeba（<https://tatoeba.org>）的貢獻者」、授權連結，與「斷詞後統計詞對」。使用條款 6.2 要求引用句子的作者，數萬句不逐一列出作者，是殘留風險 | 前後文（詞 bigram）的詞對計數（[ADR-0031](adr/0031-word-bigram.md)）；轉寫檔只用來判斷原文的字體與推出簡體專用字表，不計數 | 原文不進 repo。`scripts/bigram-corpus.py` 取出繁體原文（含沒有轉寫、但不含簡體專用字的句子）的漢字段落，`te-dict count-pairs` 斷詞計數，衍生詞對檔放 `data/bigram/`（CC BY 4.0）。`NOTICE` 與 `data/bigram/README` 的標示已在資料進 repo 時加上（2026-12-13） | 維護者／2026-12-13（主代理 2026-12-13 讀完下載頁、使用條款第 6 節與 CC BY 2.0 FR 法文條文） |
| Common Voice zh-TW 句子：`server/data/zh-TW/sentence-collector.txt` | `common-voice/common-voice` 最後一次變更這個檔的 commit `eb757bc1ce32`（2022-07-20 自動匯出）；2026-12-13 取得，379,520 位元組，SHA-256 `c85d4b4cb9f20195c015d4c74c947c520e6bdc9e50c83d75d0eaa77c67cf2e7b` | `CC0-1.0` | 是 | 是 | 是 | 無；仍在 README 與 `NOTICE` 註明來源 | 同 Tatoeba | 同 Tatoeba；注音「ㄧ」正規化成「一」。repo README 寫 Sentence Collector 的句子以 CC0 釋出，Sentence Collector 只收公有領域的句子。同目錄另外四個 2018 年直接加入的檔（`chatlogs.txt`、`lms.txt`、`setences.txt`、`taipei_city_gov.txt`）沒有明確的授權聲明，不用 | 維護者／2026-12-13（主代理 2026-12-13 讀完 repo README 的「Licensing and content source」與 Sentence Collector 的 README） |
| 中文維基新聞：`zhwikinews-latest-pages-articles.xml.bz2` 的條目命名空間 | 2026-12-13 下載的 dump，33,815,454 位元組（SHA-256 記在研究 16）；以 `data/bigram/README` 記錄的快照為準 | `CC-BY-4.0`（2025-01-30 起）；之前發表的文字是 `CC-BY-2.5`，可自選版本再散布 | 是 | 是 | 是 | 署名「維基新聞」並附授權連結、註明經過改作；文章裡的圖像另有授權，不使用 | 同 Tatoeba | 只取條目的文字，去掉模板、參考文獻、表格、檔案與分類連結；`-{…}-` 取台灣、繁體、香港的寫法；以簡體為主的文章（簡體專用字 ≥ 0.2%）整篇排除。文章引用的第三方文字（合理使用）無法逐一分開，只出貨詞對統計。其餘同 Tatoeba | 維護者／2026-12-13（主代理 2026-12-13 讀完「Wikinews:版权信息」revid 262628 全文） |
| 行政院即時新聞（行政院開放資料 ID 154） | `https://www.ey.gov.tw/NewOpenData/json/154`，2026-12-13 下載：500 則，民國 115-03-09 至 115-12-12，2,081,841 位元組（SHA-256 記在研究 16）；資料集只保留最近約 9 個月 | `OGDL-Taiwan-1.0`；新聞稿另依著作權法第 9 條不得為著作權標的 | 是 | 是 | 是 | OGDL 附件的顯名聲明：「行政院 2026 行政院即時新聞（2026-12-13 取得）」，加上「此開放資料依政府資料開放授權條款 (Open Government Data License) 進行公眾釋出，使用者於遵守本條款各項規定之前提下，得利用之。」與 <https://data.gov.tw/license>；未依格式顯名視為自始未取得授權 | 同 Tatoeba | 只用標題與內容欄。網站資料開放宣告的例外（專利、商標、機關標誌、特別聲明的影音、圖像與專人專案撰文、第三人的著作人格權）不影響純文字計數；個資由使用者依個資法自行處理，只出貨兩個詞都在詞庫裡的詞對。其餘同 Tatoeba | 維護者／2026-12-13（主代理 2026-12-13 讀完行政院的政府網站資料開放宣告、資料集頁的授權欄，與 OGDL 全文含附件） |

`bpmfvs-*.txt`、`heterophony*.list` 等小麥注音的其他檔案不在本列，仍依下方禁止表或另外審查。前後文的四個來源只用來計數，原文不進 repo（ADR-0031 決策 5）。

專案程式碼為 Apache-2.0（[ADR-0007](adr/0007-project-license-apache-2.md)）；資料的標示義務寫進根目錄 `NOTICE`。

## 候選（使用前需讀完整授權原文）

| 來源 | 授權 | 備註 |
| --- | --- | --- |
| CNS11643 中文標準交換碼全字庫 | 政府資料開放授權條款第 1 版（OGDL-Taiwan-1.0）或 OFL-1.1 擇一 | 可商用、可改作；需依附件格式標示提供機關、年份、名稱、版本；ADR-0010 決策 3 採用 `Properties.zip` 的 `CNS_phonetic.txt` 與 `MapingTables.zip` 的 Unicode 對照（研究 11，2026-12-06 檢查）：讀音是聯集（台灣審音、又讀、變調都列，沒有主讀音），只用來校對與補小麥注音沒有的字；對到私用區（第 15 字面）的字碼排除；資料進 repo 時移到「已採用」 |
| LibTaBE | BSD-3-Clause | 保留版權聲明；只取 BSD 部分；詞表與頻率的上游來源授權未查，只當交叉比對（研究 11） |
| Google Books Ngram（英文） | CC BY 3.0 | 需標示；只用英文部分 |
| Wikipedia 語料 | CC BY-SA 4.0 | 衍生詞頻也必須 CC BY-SA，需有意識決定；列為詞頻重算的選項（ADR-0010） |
| wordfreq 資料 | CC BY-SA 4.0 | 同上 |
| OpenCC 字典 | Apache-2.0（字典檔頭標示） | 台灣用語轉換對照，沒有注音與詞頻；只當語料正規化工具（研究 11） |
| Unicode Unihan（`kMandarin`） | Unicode-3.0 | 只有漢語拼音、偏大陸審音，只當字音交叉比對 |
| 政府公開文字（法規、公文、新聞稿） | 不受著作權保護（著作權法第 9 條）；網站上其他內容依各站資料開放宣告（政府資料開放授權條款第 1 版，`OGDL-Taiwan-1.0`） | 詞頻重算與前後文（bigram）的首選語料：行政院即時新聞（開放資料 ID 154，已移到「已採用」）、總統府新聞稿、立法院公報（data.ly.gov.tw ID 41，委員發言另依第 62 條，未經主管機關確認）；OGDL 要依附件格式逐機關顯名；法規的「得」多讀 ㄉㄜˊ、裁判書有個資與刪除義務，都不適合（研究 15） |
| Common Voice zh-TW 句子（2022-07 以後的版本） | 未讀 | GitHub 上只匯出到 2022-07；之後的句子在 Mozilla Data Collective 的發行版，要登入，下載條款未讀（研究 15）。GitHub 上的 `sentence-collector.txt` 已移到「已採用」 |
| libchewing-data `dict/chewing_v4` 的 bigram 模型 | CC BY 4.0（README） | 以 CC-100 網路文字訓練，CC-100 本身沒有授權；同目錄的詞典仍是 LGPL-2.1（下方禁止表）；詞彙與讀音是否對得上小麥注音未查（研究 15） |
| 教育部國語一字多音審訂表 | 未查到 | 授權不明，需書面詢問教育部 |

## 禁止使用

| 來源 | 原因 |
| --- | --- |
| 教育部《重編國語辭典修訂本》及其衍生詞表 | CC BY-ND 3.0 TW（禁止改作） |
| 教育部《國語辭典簡編本》 | CC BY-ND 3.0 TW（教育部頁面明載，研究 11；《國語小字典》《成語典》亦同） |
| 萌典（moedict）資料 | 授權未確認，且源自教育部辭典 |
| vChewing 詞頻資料 | 經 NAER 授權僅限非商業用途 |
| libchewing-data（tsi／word） | 檔頭宣告 LGPL-2.1-or-later（研究 11），且含 ND 與未標授權來源；GitHub 副本已封存，Codeberg 上仍在維護（研究 15） |
| 中研院平衡語料庫詞頻、中文詞彙網路、廣義知網 | 限非營利學術研究，衍生詞頻不得用於商業產品 |
| bpmfvs `phonetic/` 讀音表、小麥注音的 `bpmfvs-*.txt` | 讀音表授權未明，來源含《重編國語辭典》 |
| 小麥注音的 `heterophony1/2/3.list` | 來源未確認（ADR-0010 決策 2） |
| Rime `rime-essay` | LGPL-3.0，且參考萌典與新酷音 |
| jieba 詞典檔 | 無資料授權，來源含未授權語料 |

解除禁止需取得權利人書面同意或可查證的授權變更，並另開 ADR。
