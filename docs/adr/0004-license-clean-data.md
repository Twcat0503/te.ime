# ADR-0004: 授權乾淨策略：自寫引擎、不用 ND／非商用資料、詞庫來源逐項登記

- 狀態：已接受
- 日期：2026-12-03
- 範圍：dict
- 取代：—

## 背景

研究 [04](../research/04-engine-and-dictionary.md) 指出詞庫是本專案最大的授權風險：《重編國語辭典修訂本》為 CC BY-ND 3.0 TW（禁止改作），vChewing 詞頻經 NAER 授權僅限非商用，libchewing-data（已封存）與 McBopomofo 資料檔找不到明確授權，萌典授權未確認。專案本身的授權尚未決定（ISSUE-0001）。

## 決策

- 引擎程式碼自寫；可參考演算法與公開文件，不複製 LGPL／GPL／MulanPSL 程式碼。
- 發佈產物中不放入：CC BY-ND 資料或其衍生詞表、非商用授權資料、授權不明的資料。
- 每一個進入 `data/` 的來源都先登記在 [docs/data-sources.md](../data-sources.md)（來源、版本、授權、是否可再散布／修改／商用、處理方式），登記並審過才能使用。
- 候選來源：CNS11643 全字庫（政府資料開放授權第 1 版，需標示）、LibTaBE（BSD-3-Clause）、英文詞表 SCOWL／ESDB（需讀完整 Copyright）、CC BY 類語料。CC BY-SA 資料會讓衍生詞庫也必須 CC BY-SA，使用前要有意識地決定。
- 專案授權決定後，加入 `cargo-deny`（依賴授權）與 REUSE（逐檔 SPDX）檢查。

## 考慮過的選項

- 直接使用 libchewing 詞庫：最快，但其來源組合含 ND 與未標授權資料。
- 使用 vChewing 詞庫：品質好，但詞頻限非商用。

## 後果

- 詞庫品質一開始會不如成熟專案，需要自建詞頻（M2 的主要風險）。
- 專案授權已定為 Apache-2.0（[ADR-0007](0007-project-license-apache-2.md)），本 ADR 於 2026-12-03 改為已接受。資料的標示義務寫進根目錄 `NOTICE`。
- 本文件不是法律意見，發佈前需人工審查。
