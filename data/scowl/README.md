# SCOWLv2 英文詞表

te.ime 中英判斷、英文接注音切分與英文候選用的英文詞表（[ADR-0017](../../docs/adr/0017-smart-english-detection.md) 的第二版、[ADR-0038](../../docs/adr/0038-english-word-selection.md)）。三個檔案是上游 `scowl` 工具的輸出，原樣保存，沒有修改；授權與適用範圍見 [研究 13](../../docs/research/13-english-wordlist-and-detection.md) 與 [data-sources](../../docs/data-sources.md)。`core/te-data/build.rs` 在建置時把 `en_US-50.txt` 轉成小寫、排序的詞表（中英判斷與切分，[ADR-0019](../../docs/adr/0019-split-english-before-zhuyin.md)），並把三個檔案合成保留大小寫與撇號、以 size 當常用程度的候選詞表（英文候選，ADR-0038），兩者都嵌入二進位。

- 來源：<https://github.com/en-wl/wordlist>（SCOWLv2，English Speller Database）
- tag：`rel-2026.02.25`，commit `7e99edab8e32f9f9ea2b15f249ca8d4d67237410`（2026-02-25）
- 產生日期：2026-12-08

| 檔案 | 內容 | 行數 | 大小（位元組） | SHA-256 |
| --- | --- | --- | --- | --- |
| `en_US-35.txt` | size 35（最常用） | 43,920 | 393,844 | `12bd603e4f3996ce327b4b09d4a59783675c6b724817c2c8809fc4d583532407` |
| `en_US-50.txt` | size 50 | 88,952 | 820,575 | `869b596bb2dc4279950dc3b2da5b15ace878251db094b93f20a0c89045156d5c` |
| `en_US-60.txt` | size 60（一般美式拼字字典的大小） | 109,905 | 1,033,788 | `7f8d65241786316947327dcd6d7c462364b66f0307650188faf412f381c4aad8` |
| `Copyright` | 上游 repo 根目錄的授權檔 | — | 4,863 | `090575a131b4260926c7a6b30a90aca0f5db5fbb5c46778e0c5855227bf6ebc3` |

## 內容

- 美式拼法（`A`）、變體等級 1；size 越大收的字越多，後者包含前者（35 ⊂ 50 ⊂ 60），size 當常用程度用。
- 每行一個詞，UTF-8、LF，依位元組排序。含專有名詞（大寫開頭）、所有格（`'s`）、縮寫（`OK`），少數字有重音符號（`café`）。
- 授權：美式、size 80 以下的產生詞表只適用 `Copyright` 檔 `===` 之前的主聲明（Kevin Atkinson）。主聲明已寫進根目錄的 `NOTICE`；安裝檔與安裝目錄一併附上這個 `Copyright` 檔（Windows、CMake install、macOS 的打包腳本）。
- 沒有放進來：`scowl.db`（約 136 MB，產生用的中間檔）、Hunspell 字典（`.aff` 另有 BSD 授權）、其他 size 與英式拼法。

## 產生方式

上游要求 Python 3.7 以上、SQLite 3.33 以上與類 Unix 環境。這次在 te.ime 的 Linux 開發容器（Ubuntu 24.04、Python 3.12.3、SQLite 3.45.1）以 `--network none` 執行，跑兩次的 SHA-256 相同。

```sh
git clone --depth 1 --branch rel-2026.02.25 https://github.com/en-wl/wordlist.git
cd wordlist
make                     # 從 data/scowl-pre.txt 建 scowl.db
for size in 35 50 60; do
  ./scowl --db scowl.db word-list "$size" A 1 > "en_US-$size.txt"
done
```

在 Windows 上 clone 再掛進容器時，加 `-c core.autocrlf=false`，避免上游腳本變成 CRLF。

更新到新的上游 tag 時，重新產生三個檔案、更新 `Copyright`、這份表格與 data-sources；`Copyright` 的條件有變時重新審查。
