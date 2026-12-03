# ADR-0006: 開發紀錄分類與 logtool 自動檢查

- 狀態：已接受
- 日期：2026-12-03
- 範圍：docs
- 取代：—

## 背景

專案橫跨 Rust、Swift、C、C++ 與三個平台，且會由人與 AI 代理交替開發。需要一套分類清楚、能自動檢查、不會隨時間失真的開發紀錄，並滿足「每個檔案的功能要有地圖、每次變更要有紀錄」的要求。

## 決策

紀錄分為七類，各有固定位置與用途（總覽見 [docs/README.md](../README.md)）：

| 類別 | 位置 | 用途 |
| --- | --- | --- |
| 變更紀錄 | `CHANGELOG.md` | 對外可見的變更，依版本整理 |
| 開發日誌 | `docs/devlog/YYYY-MM-DD.md` | 每日做了什麼、怎麼驗證、下一步 |
| 決策紀錄 | `docs/adr/NNNN-*.md` | 不易回頭的決定與理由 |
| 問題紀錄 | `docs/issues/NNNN-*.md` | bug、阻塞、未驗證風險 |
| 研究紀錄 | `docs/research/NN-*.md` | 外部查詢結果與來源 |
| 檔案地圖 | `docs/SITEMAP.md` | 每個檔案／目錄的功能 |
| 待辦 | `TODO.md` | 依里程碑的待辦清單 |

- 驗證狀態用固定詞彙：已驗證、未驗證、失敗、不適用。
- scope 詞彙統一：core、dict、macos、ibus、fcitx5、infra、docs（commit scope、devlog、ADR、issue 共用）。
- `scripts/logtool.py`（只用 Python 標準庫）負責建立紀錄、重建索引、檢查格式與 SITEMAP 覆蓋率；CI 的 docs job 與選用的 `.githooks/pre-commit` 會執行 `logtool.py check`。

## 考慮過的選項

- 只用 GitHub Issues／Wiki：離線無法查，AI 代理讀取不便，也無法在 CI 裡檢查一致性。
- 單一 LOG.md：很快就無法查找，也混淆了「決策」與「流水帳」。

## 後果

- 新增或刪除檔案必須同步更新 `docs/SITEMAP.md`，否則 CI 失敗（目錄條目以 `/` 結尾可涵蓋整個目錄）。
- 索引表由工具產生，不可手改。
