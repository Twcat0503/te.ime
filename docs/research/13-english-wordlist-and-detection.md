# te.ime 研究報告：英文詞表 SCOWLv2 的授權，與智慧注音／英文判斷的按鍵碰撞

- 研究範圍：(1) M3 英文詞表的候選 SCOWLv2（ESDB）的授權、子來源與可用形式；(2) 英文單字與數字在智慧模式下會被當成注音的比例，作為判斷規則 [ADR-0017](../adr/0017-smart-english-detection.md) 的依據
- 研究日期：2026-12-08（所有來源的存取日皆為 2026-12-08）
- 研究性質：主代理以 `gh api` 與 `gh release view` 讀 [en-wl/wordlist](https://github.com/en-wl/wordlist) 在 tag `rel-2026.02.25` 的 `Copyright`、`README.md`、`data/` 目錄與 release 資產清單；把 release 資產 `hunspell-en_US-2026.02.25.zip` 下載到工作區外的暫存目錄分析。碰撞分析是一次性的 Python 腳本（只用標準函式庫），讀該 zip 的 `en_US.dic`、`en_US.aff` 與 repo 內的 `data/mcbopomofo/BPMFBase.txt`。腳本與英文詞表都沒有放進 repo
- 可信度：【已驗證】實際讀到原文（檔案、`gh api` 回應）；【已驗證，本機計算】以上述資料實際計算；【推論】由已驗證事實推出的判斷；【未查到】找不到或沒有查
- 本研究不是法律意見；授權判斷以 [data-sources](../data-sources.md) 的審查為準。英文詞表要等維護者核准才能放進 `data/`。

## 結論

1. **SCOWLv2 的授權寬鬆，可以用。** 主聲明是 HPND 類的許可（可使用、複製、修改、散布、販售，只要附上版權聲明與許可聲明），沒有 share-alike，也沒有非商用限制。【已驗證】美式英文、size 80 以下的詞表只適用這份主聲明；Hunspell 字典的 `.aff` 另有 Geoff Kuenning 的 BSD 授權。【已驗證】建議登記為候選，等維護者核准。
2. **判斷注音或英文，大部分情況不需要英文詞表。** 照注音的格位順序嚴格解析，並要求打到目前的按鍵必須是某個合法讀音的開頭（以下稱「讀音前綴」），36,391 個英文詞幹中有 84.5% 在第 2 鍵、99.4% 在第 3 鍵（含）以前就確定不是注音。只有 41 個字要等到 Space 才能決定，其中 34 個同時是合法的一聲讀音。【已驗證，本機計算】
3. **現行的同格取代（F-02）和自動判斷互相衝突。** 保留取代時，打完英文字再按 Space，有 10,773 個（29.6%）會變成中文。【已驗證，本機計算】
4. **數字也會撞到注音。** 數字鍵 `1 2 5 8 9 0` 是注音鍵、`3 4 6 7` 是聲調鍵，三位數與四位數各有約 11.7% 含有會轉成中文的片段（例如 `1945` 的 `194` 是「拜」）。【已驗證，本機計算】這和社群回報的華碩「數字被轉成注音」應該是同一類問題。【推論】
5. **英文詞表真正派上用場的地方**是：自動完成、碰撞時依上下文決定（前一段是英文時 `up` 取英文）、英文後面沒有空白就接注音時切開。【推論】

## SCOWLv2 的授權

### 來源

- repo：en-wl/wordlist，GitHub 上的說明是「English Speller Database (ESDB)」；README 標題是「Spell Checking Oriented Word Lists Version 2 (SCOWLv2)」。研究 04 記的「SCOWL／ESDB」是同一個專案。【已驗證】
- 版本：tag `rel-2026.02.25`（release 發佈於 2026-02-25）。release 資產只有 Hunspell 與 Aspell 字典（`hunspell-en_US-2026.02.25.zip` 等 10 個），沒有純文字詞表。【已驗證】
- 純文字詞表要用 repo 裡的 `scowl` 工具從資料庫產生，例如 `./scowl --db scowl.db word-list 60 A 1`（size 60、美式拼法、變體等級 1）；資料庫由 `data/scowl-pre.txt`（15,613,777 位元組）建成。README 寫的需求是 Python 3.7、SQLite 3.33 與類 Unix 環境。【已驗證】
- size 的意義（README）：35 小、50 中、60 中大（預設拼字檢查字典）、70 大、80 是「目前用法中有效的字」。README 建議拼字檢查用 60。【已驗證】
- `hunspell-en_US` 是 size 60，`hunspell-en_US-large` 是 size 70。【已驗證】

### 條款（`Copyright` 檔，全文已讀）

主聲明的許可段落：

> Copyright 2000-2026 by Kevin Atkinson
>
> Permission to use, copy, modify, distribute, and sell any part of SCOWLv2, or word lists created from it, is hereby granted without fee, provided that the above copyright notice appears in all copies and that both the above copyright notice and this notice appear in supporting documentation. Kevin Atkinson makes no representations about the suitability of this database for any purpose. It is provided "as is" without express or implied warranty.

哪些聲明適用，`Copyright` 檔自己寫明：【已驗證】

| 使用方式 | 適用的聲明 |
| --- | --- |
| SCOWL 產生的官方拼字字典（澳洲英文以外） | 只有主聲明 |
| 澳洲英文字典，或使用 `D` 拼法、`AU` 地區代碼的詞表 | 主聲明＋Benjamin Titze 的聲明 |
| 產生的詞表 size 大於 80 | 主聲明＋UK Advanced Cryptics Dictionary 的聲明（要求聲明「顯著顯示」且全文照登） |
| 散布 SCOWLv2 資料庫本身，或不是拼字字典、也不是產生的詞表的結果 | 上述聲明可能都適用，WordNet 的聲明「可能」也適用 |

其他事項：

- 子來源：主要字來源是 12dicts 與 ENABLE2K，兩者都是公有領域；整體「大多數來源是公有領域」。【已驗證】
- COCA：「也使用了 COCA 的資料，全部來自不公開的 3-gram 資料，使用範圍在購買時簽的 NDA 內」。【已驗證】散布的字典與詞表只有字、詞性與 size，不含 COCA 的文字或計次。【推論】殘留風險和小麥注音的語料來源類似：我們無法自己確認 NDA 的範圍，只能依作者的聲明。
- repo 的 `data/coca_llm` 是加到 size 60 的字與詞性（例如 `absorber <n>`）；檔名看起來和 COCA、LLM 有關，但 README 沒有說明產生方式。【已驗證】（檔案內容）／【未查到】（產生方式）
- Hunspell 字典的 `README_en_US.txt`：字典本身和 SCOWL 同授權；`.aff` 改自 Geoff Kuenning 的 Ispell `english.aff`，以 BSD 授權釋出（保留版權聲明、二進位散布要在文件附上聲明、修改要清楚標示、不可用其名義背書；第 4 條經授權移除）。【已驗證】
- 髒話：Hunspell 字典以 `NOSUGGEST`（`!`）標記「最強烈的」禁忌字，但作者聲明不保證標完。【已驗證】自動完成不能只靠這個標記過濾。【推論】
- SPDX：沒有條文完全相同的識別碼；性質屬 HPND 一類。登記時寫 `LicenseRef-SCOWL`。【已驗證】

### 可放進 repo 的形式

| 形式 | 內容 | 適用聲明 | 優點 | 缺點 |
| --- | --- | --- | --- | --- |
| A. Hunspell `en_US` zip 原樣保存 | `en_US.dic`（508,614 位元組，47,551 個詞幹＋字尾旗標）、`en_US.aff`、`README_en_US.txt` | 主聲明＋Kuenning BSD | 和 `data/mcbopomofo/` 一樣原樣保存；官方發佈檔，可用 SHA-256 核對 | 只有 size 60 一級，沒有常用程度；建置時要自己展開字尾規則（只需 `SFX`／`PFX`，展開後約 79,343 個小寫字） |
| B. 用 `scowl` 工具產生 size 35／50／60 的美式詞表 | 三個純文字檔 | 只有主聲明 | 三級常用程度可以當自動完成的排序；沒有 `.aff` | 要執行上游的 Python 工具（記錄指令與 commit 才能重現）；不是上游發佈的檔案 |

兩種都不需要新的 Rust crate。【推論】

## 按鍵碰撞分析

### 方法

- 合法讀音：`BPMFBase.txt` 第 4 欄（標準注音鍵盤的按鍵序列，一聲沒有聲調鍵），共 1,416 種。【已驗證，本機計算】
- 英文字：`en_US.dic` 中只含小寫 ASCII 字母的詞幹 36,391 個；另以 `.aff` 的 `SFX`／`PFX` 規則展開出 79,343 個（含複數、過去式等）。`COMPOUNDRULE`（序數 `1st` 之類）不展開。【已驗證，本機計算】
- 情境：在智慧模式打一個小寫英文字，再按 Space。字母裡沒有聲調鍵，所以整個字都落在同一個音節裡。大寫字母（Shift+字母）本來就是英文（ADR-0003），不在分析範圍。

### 四種解析規則

| 規則 | 說明 | 打完按 Space 會變成注音的英文詞幹 |
| --- | --- | --- |
| 同格取代（現行，F-02） | 新鍵取代同一格的舊鍵 | 10,773（29.6%） |
| 只取代單獨的聲母 | 只有聲母、還沒有其他格時可以換聲母；其他情況照順序 | 2,836（7.8%） |
| 嚴格順序 | 聲母、介音、韻母依序，每格只能填一次 | 34（0.09%） |
| 讀音前綴 | 嚴格順序，而且目前的按鍵必須是某個合法讀音的開頭 | 34（0.09%） |

嚴格順序與讀音前綴在 Space 時的結果相同，差別在**何時**能確定是英文：讀音前綴在不合法的那一鍵就確定，嚴格順序要等格位衝突或 Space。

### 讀音前綴：確定是英文的時機

| 確定的時機 | 詞幹（36,391） | 展開後（79,343） |
| --- | --- | --- |
| 第 1 鍵 | 0（每個字母都是某個讀音的開頭） | 0 |
| 第 2 鍵 | 30,740（84.5%） | 67,564（85.2%） |
| 第 3 鍵 | 5,433（14.9%） | 11,372（14.3%） |
| 第 4 鍵 | 177（0.5%） | 366（0.5%） |
| 到 Space 才確定是英文（是讀音的開頭，但不是完整讀音） | 7：`bk bl go so sup wk yo` | 同左 |
| 同時是合法的一聲讀音 | 34 | 同左（字尾變化沒有增加碰撞） |

### 34 個碰撞

| 類別 | 按鍵 | 一聲的字（`BPMFBase.txt` 前幾個） |
| --- | --- | --- |
| 只有注音符號本身 | `a b c d e f o q r s v w x z`（14 個單字母，例如 `a` 只有「ㄇ」） | 注音符號 |
| 單字母，有常用字 | `g h i j k l m n p t u y`（12 個） | `g` 失施師詩、`t` 吃、`u` 一衣依醫、`n` 司思斯絲、`y` 資茲滋 |
| 兩個字母 | `ck cl co hp mp rm up` | 喝、蒿、黑、參、暈、居、因音陰 |
| 兩個字母，只有罕用字 | `no` | 㩙 |

`up`、`co`、`ck`、`rm`、`t`、`u` 對應的都是常用字，單靠「是不是英文字」無法決定。【推論】

### 數字

數字串打完按 Space（遇到聲調鍵就在那裡結束音節），含有會轉成中文的片段的比例：【已驗證，本機計算】

| 位數 | 會轉成中文 | 例子 |
| --- | --- | --- |
| 1 | 6／10 | `5` 知、`8` 阿、`0` 安 |
| 2 | 17／90 | `10` 班、`18` 八、`20` 丹、`53` 只、`84`（ㄚˋ） |
| 3 | 105／900（11.7%） | `104` 辦、`194` 拜、`204` 但、`283` 打、`284` 大、`504` 站 |
| 4 | 1,050／9,000（11.7%） | `1945`（`194` 拜）、`2834`（`283` 打） |

`284`（大）、`204`（但）、`294`（代、帶）、`504`（站、戰）都是常用字，所以「只有數字鍵的音節一律當數字」也不成立；`大致` 的按鍵 `28454` 和 `1945` 一樣是「數字音節後面接數字鍵」，只看按鍵分不出來。【推論】

## 未驗證與下一步

- 華碩實際怎麼判斷仍未知（[ISSUE-0003](../issues/0003-asus-ux-hands-on-check.md) 第 4、7 項）。要在華碩上實測的按鍵已列在 ISSUE-0003。
- 分析只用 size 60 的美式詞幹與 `SFX`／`PFX` 展開；size 70、英式拼法、含撇號或連字號的字沒有分析。
- 碰撞與數字的取捨要靠中英混打評測集（ADR-0017）量化，本篇只算出了上限。

## 來源（存取日 2026-12-08）

- en-wl/wordlist，tag `rel-2026.02.25`：`Copyright`、`README.md`、`data/` 目錄、`data/coca_llm`：https://github.com/en-wl/wordlist/tree/rel-2026.02.25
- release `rel-2026.02.25` 的資產清單與 `hunspell-en_US-2026.02.25.zip`（內含 `README_en_US.txt`、`en_US.dic`、`en_US.aff`）：https://github.com/en-wl/wordlist/releases/tag/rel-2026.02.25
- SCOWL 網站：https://wordlist.aspell.net
- 小麥注音 `BPMFBase.txt`：repo 內 `data/mcbopomofo/`（版本見 data-sources）
