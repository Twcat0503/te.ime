# 資料來源登記表

依 [ADR-0004](adr/0004-license-clean-data.md)：任何詞庫、語言模型、字表、英文詞表在進入 `data/` 之前，必須先在這裡登記並審過。依據研究 [04](research/04-engine-and-dictionary.md)；本表不是法律意見。

## 已採用

尚無（M2 開始建立詞庫時填寫）。

欄位：來源｜版本／取得日期｜授權（SPDX）｜可再散布｜可修改｜可商用｜標示義務｜用途｜處理方式｜審查人／日期

專案程式碼為 Apache-2.0（[ADR-0007](adr/0007-project-license-apache-2.md)）；資料的標示義務寫進根目錄 `NOTICE`。

## 候選（使用前需讀完整授權原文）

| 來源 | 授權 | 備註 |
| --- | --- | --- |
| CNS11643 中文標準交換碼全字庫 | 政府資料開放授權條款第 1 版（OGDL-Taiwan-1.0）或 OFL-1.1 擇一 | 可商用、可改作；需依附件格式標示提供機關、年份、名稱、版本 |
| LibTaBE | BSD-3-Clause | 保留版權聲明；只取 BSD 部分 |
| SCOWL／ESDB 英文詞表 | 宣稱 MIT-like | 需讀完整 Copyright 檔，逐一確認子來源 |
| Google Books Ngram（英文） | CC BY 3.0 | 需標示；只用英文部分 |
| Wikipedia 語料 | CC BY-SA 4.0 | 衍生詞頻也必須 CC BY-SA，需有意識決定 |
| wordfreq 資料 | CC BY-SA 4.0 | 同上 |
| OpenCC 字典 | 程式碼 Apache-2.0；字典授權未明 | 先確認字典授權 |

## 禁止使用

| 來源 | 原因 |
| --- | --- |
| 教育部《重編國語辭典修訂本》及其衍生詞表 | CC BY-ND 3.0 TW（禁止改作） |
| 教育部《國語辭典簡編本》 | 授權未確認，比照修訂本處理 |
| 萌典（moedict）資料 | 授權未確認，且源自教育部辭典 |
| vChewing 詞頻資料 | 經 NAER 授權僅限非商業用途 |
| libchewing-data（tsi／word） | 已封存、無授權聲明，且含 ND 與未標授權來源 |
| McBopomofo 資料檔 | 授權未確認（程式碼為 MIT，資料另計） |

解除禁止需取得權利人書面同意或可查證的授權變更，並另開 ADR。
