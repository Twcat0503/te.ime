# 小麥注音（McBopomofo）資料檔

te.ime 詞庫的字音、詞表、詞讀音與初始詞頻（[ADR-0010](../../docs/adr/0010-m2-dictionary-sources.md)）。檔案原樣保存，沒有修改；授權是 MIT，全文在 [LICENSE.txt](LICENSE.txt)（Copyright (c) 2011-2026 Mengjuei Hsieh et al.）。

- 來源：<https://github.com/openvanilla/McBopomofo> 的 `Source/Data/`
- commit：`d2ab27f4cb637307ec19cb0ac0ec04c8869f5439`（2026-12-05）
- 取得日期：2026-12-06

| 檔案 | 內容 | 大小（位元組） | SHA-256 |
| --- | --- | --- | --- |
| `BPMFBase.txt` | 字級讀音：字 注音 拼音 鍵位 類別 | 720,858 | `0acea11158afb2d4bf6e81729b427c3807c377c9656f6438221ac510ccae29bd` |
| `BPMFMappings.txt` | 詞與注音：詞 音節… | 5,079,997 | `0972cc95cce2fe50fb933a304305203def87e09361f0f7b9b23195cda7801a78` |
| `phrase.occ` | 詞與語料中的出現次數 | 1,787,685 | `a58542861974bb1284988e989c1ef3cf28a358a5461ebf57e1b21db916fd3f47` |
| `LICENSE.txt` | 上游 repo 根目錄的 MIT 授權 | 1,083 | `72ed32193b0c629def66df63791b2fb125946b593a3251380e6b949488f47b72` |

`Source/Data` 的其他檔案（`heterophony*.list`、`bpmfvs-*.txt`、`exclusion.txt` 等）沒有放進來，理由見 ADR-0010 與 [data-sources](../../docs/data-sources.md)。

## 轉成詞庫

匯入規則見 [ADR-0012](../../docs/adr/0012-mcbopomofo-import.md)。建置 `te-data` 時會自動轉換並嵌入二進位，各前端預設使用（[ADR-0013](../../docs/adr/0013-builtin-dictionary.md)）；要單獨產生詞庫檔時：

```sh
cargo run --release -p te-dict -- import-mcbopomofo -o target/mcbopomofo.tsv data/mcbopomofo
cargo run --release -p te-dict -- build -o target/mcbopomofo.dict target/mcbopomofo.tsv
```

更新到新的上游 commit 時，替換三個檔案、更新這份表格與 [data-sources](../../docs/data-sources.md)，再跑 `cargo test -p te-data`（會用這些檔案建詞庫並抽查轉換）。
