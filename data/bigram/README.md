# 前後文詞對（Word Bigram）資料

te.ime 轉換引擎使用的詞對統計資料（[ADR-0031](../../docs/adr/0031-word-bigram.md)）。由四個已審查之公開語料快照（原文不放進 repo）以小麥注音詞表斷詞計數與剪枝後產生，建置 `te-data` 時自動嵌入內建詞庫（第 3 版）。`<s>` 是句首，`<NUM>` 是緊鄰漢字段的數字（[ADR-0045](../../docs/adr/0045-number-word-pairs.md)）。

- **授權**：`pairs.txt` 以 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 釋出，授權全文見 [LICENSE.txt](LICENSE.txt)（與根目錄 `LICENSES/CC-BY-4.0.txt` 相同）。
- **產生日期**：2026-12-13；2026-12-19 用同一份快照加上 `<NUM>` 重算

## 產物

| 檔案 | 內容 | 大小（位元組） | SHA-256 |
| --- | --- | ---: | --- |
| `pairs.txt` | 詞對文字檔（44,447 個前詞、715,827 個詞對，加權差 ≥ 2；任何詞後面接數字 47,282 次） | 11,440,695 | `d54e53402727b076fa555468aec2bfce7c02c2caa20b8e01646424a578c18e3f` |
| `LICENSE.txt` | Creative Commons Attribution 4.0 International 全文 | 18,657 | `9ba9550ad48438d0836ddab3da480b3b69ffa0aac7b7878b5a0039e7ab429411` |

內建詞庫建置結果（`te-dict build --pairs`）：135,231 筆讀音、173,673 個詞條、163,291 個詞，總大小 8,871,656 位元組（詞對區段 3,219,460 位元組），評測集 `core/te-data/eval/sentences.tsv` 整句 **127／140（90.7%）**、字錯誤率 **1.6%（16／996）**；中英混打評測 `core/te-data/eval/mixed.tsv` 的數字類 **21／22**。

## 語料來源與快照（2026-12-13 取得）

共計處理 402,353 段漢字段落、3,291,433 字（斷詞 1,883,152 詞；原始詞對 750,778 個、剪枝後保留 715,827 個，其中 `<NUM>` 當後一個詞的 1,964 個、當前一個詞的 1,113 個）。和只取兩字以上漢字段的 2026-12-13 版本相比，多出的是緊鄰數字的單字段（26,166 段）；拿掉 `<NUM>` 標記與這些單字段後，其他段落逐行相同：

| 來源 | 授權 | 快照檔名與網址 | 大小（位元組） | SHA-256 |
| --- | --- | --- | ---: | --- |
| Tatoeba（cmn） | CC BY 2.0 FR | `cmn_sentences.tsv.bz2`、<br>`cmn_transcriptions.tsv.bz2`<br>（<https://downloads.tatoeba.org/exports/per_language/cmn/>） | 1,261,971<br>2,644,897 | `1cd5a2b08087461ca741ebc99241356d48991a667c73f67333e988426245ed7a`<br>`522ce8fc6d580450f17b5c40af2e61a1224dce4708be9b77ecf66ac1f7932ebc` |
| Common Voice zh-TW | CC0 1.0 | `server/data/zh-TW/sentence-collector.txt`（commit `eb757bc1ce32`）<br>（<https://github.com/common-voice/common-voice/tree/main/server/data/zh-TW>） | 379,520 | `c85d4b4cb9f20195c015d4c74c947c520e6bdc9e50c83d75d0eaa77c67cf2e7b` |
| 中文維基新聞 | CC BY 4.0（2025-01-30 前 CC BY 2.5） | `zhwikinews-latest-pages-articles.xml.bz2`<br>（<https://dumps.wikimedia.org/zhwikinews/latest/>） | 33,815,454 | `70ce7a0b130f78fa81ce996c7189b6a3a923d4c7977a2cee24e565239468ba59` |
| 行政院即時新聞 | 著作權法第 9 條＋OGDL 第 1 版 | 開放資料 ID 154（<https://www.ey.gov.tw/NewOpenData/json/154>） | 2,081,841 | `0572d01be497975191d6f537fcbc7755b3a294bd234997398815e57c3e5ef776` |

## 署名聲明

- **Tatoeba**（<https://tatoeba.org>）的貢獻者：中文句子（CC BY 2.0 FR），經過過濾、斷詞後統計詞對。
- **Mozilla Common Voice**（<https://commonvoice.mozilla.org>）：zh-TW Sentence Collector 句子（CC0）。
- **維基新聞**（<https://zh.wikinews.org>）的貢獻者：中文維基新聞文章（CC BY 4.0／2.5），經過濾、繁體正規化與斷詞後統計詞對。
- **行政院 2026 行政院即時新聞（2026-12-13 取得）**：此開放資料依政府資料開放授權條款 (Open Government Data License) 進行公眾釋出，使用者於遵守本條款各項規定之前提下，得利用之。政府資料開放授權條款：<https://data.gov.tw/license>

## 重算指令

下載上述四個來源到暫存目錄 `$TMP` 後執行：

```sh
uv run scripts/bigram-corpus.py -o "$TMP/runs" \
    --tatoeba "$TMP/tatoeba" \
    --common-voice "$TMP/sentence-collector.txt" \
    --wikinews "$TMP/zhwikinews-latest-pages-articles.xml.bz2" \
    --ey "$TMP/ey-154.json"

cargo run --release -p te-dict -- import-mcbopomofo -o "$TMP/mcbopomofo.tsv" data/mcbopomofo

cargo run --release -p te-dict -- count-pairs -o data/bigram/pairs.txt "$TMP/mcbopomofo.tsv" \
    "$TMP/runs/tatoeba.txt" "$TMP/runs/commonvoice.txt" "$TMP/runs/wikinews.txt" "$TMP/runs/ey.txt"
```
