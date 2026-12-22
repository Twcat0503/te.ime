# 文件索引

## 從哪裡開始

| 想知道 | 看這裡 |
| --- | --- |
| 專案規則、完成的定義 | [AGENTS.md](../AGENTS.md) |
| 開發環境、指令、工作流程 | [CONTRIBUTING.md](../CONTRIBUTING.md) |
| 社群規範、安全漏洞回報 | [行為準則](../CODE_OF_CONDUCT.md)、[SECURITY.md](../SECURITY.md) |
| 要做什麼、做到哪 | [需求規格](planning/requirements.md)、[里程碑](planning/roadmap.md)、[TODO](../TODO.md) |
| 系統怎麼組成 | [架構總覽](architecture/overview.md) |
| 為什麼這樣決定 | [ADR 索引](adr/README.md) |
| 已知問題與待確認事項 | [issue 索引](issues/README.md) |
| 每天做了什麼、驗證到哪 | [開發日誌索引](devlog/README.md) |
| 查證過的資料 | [研究報告索引](research/README.md) |
| 某個檔案是做什麼的 | [SITEMAP](SITEMAP.md) |
| 使用者設定的選項與設定檔位置 | [te.ime 設定](settings.md) |
| 怎麼架設同步用的 hub、連不上怎麼辦 | [架設同步用的 hub](sync-hub.md) |
| 介面文字的用語與寫法 | [介面用語](ui-terms.md) |
| runtime log 怎麼看 | [Runtime Log 規格](architecture/logging.md) |
| 詞庫資料能不能用 | [資料來源登記表](data-sources.md) |

## 紀錄機制

決策見 [ADR-0006](adr/0006-project-records.md)。開發紀錄分七類，各有固定位置與寫法：

| 類別 | 位置 | 內容 | 索引 |
| --- | --- | --- | --- |
| 變更紀錄 | [CHANGELOG.md](../CHANGELOG.md) | 使用者或前端開發者看得到的變更 | — |
| 開發日誌 | `devlog/YYYY-MM-DD.md` | 當天做了什麼、驗證狀態、遇到的問題 | logtool 自動產生 |
| 決策（ADR） | `adr/NNNN-slug.md` | 背景、選項、決定、後果 | logtool 自動產生 |
| 問題（issue） | `issues/NNNN-slug.md` | 現象、重現、分析、處理紀錄 | logtool 自動產生 |
| 研究 | `research/NN-slug.md` | 查證報告，附來源、存取日、可信度 | 手動維護 |
| 檔案地圖 | [SITEMAP.md](SITEMAP.md) | 每個檔案或目錄的用途 | logtool 檢查涵蓋率 |
| 待辦 | [TODO.md](../TODO.md) | 依里程碑排列的待辦 | — |

規則：

- 新增 devlog、ADR、issue 一律用 `uv run scripts/logtool.py new ...`：編號、檔名、欄位與索引由工具處理，不手動編號。
- 改了 ADR／issue 的狀態後，執行 `uv run scripts/logtool.py index`。
- commit 前執行 `uv run scripts/logtool.py check`（或啟用 `.githooks/pre-commit`）；CI 也會跑。
- 驗證狀態只能寫：**已驗證**、**未驗證**、**失敗**、**不適用**。
- issue scope：`core`、`dict`、`macos`、`ibus`、`fcitx5`、`windows`、`infra`、`docs`，可用「、」或逗號列多個。
- runtime log（程式執行時的 log）是另一回事，見 [logging.md](architecture/logging.md)。
