# ADR-0005: Runtime log：log facade + C callback 橋接各平台原生 log，預設不記錄輸入內容

- 狀態：已接受
- 日期：2026-12-03
- 範圍：core
- 取代：—

## 背景

輸入法會接觸使用者打的每一個字，log 一旦記錄輸入內容就等於鍵盤側錄。三個平台各有原生 log 系統：macOS Unified Logging（os_log）、Linux 的 GLib structured logging（journald）與 Fcitx5 log category。核心要「輕量」，不想引入大型 logging 框架。

## 決策

- 核心使用 `log` crate（零依賴的 facade），以 target 作為分類：`te::engine`、`te::input`、`te::dict`、`te::config`、`te::ffi`（定義在 `te_core::log_target`）。
- `te-capi` 實作 `log::Log`，經 `te_log_set_callback(callback, user_data, max_level)` 把紀錄交給前端；前端轉進原生系統：
  - macOS：`Logger(subsystem: bundle id, category: target)`
  - IBus：`g_log_structured`，journald 欄位 `TEIME_CATEGORY=<target>`，等級由環境變數 `TEIME_LOG` 控制
  - Fcitx5：log category `teime`，等級用 `fcitx5 --verbose=teime=5`
- 隱私規則（強制）：任何等級都不記錄按鍵字元、注音、候選、送出文字；只記錄計數、長度、耗時、狀態名稱。
- 細節與檢視方式見 [docs/architecture/logging.md](../architecture/logging.md)。

## 考慮過的選項

- `tracing`：功能更完整（span、結構化欄位），但依賴較多；目前用不到 span。日後若需要效能追蹤可再評估。
- 核心自己寫檔：要處理輪替、權限與路徑，且繞過平台既有的檢視工具。

## 後果

- 前端在啟動時呼叫一次 `te_log_set_callback`（三個前端已實作）。
- 日後若要「輸入除錯模式」，必須由使用者明確開啟、有明顯提示且自動逾時，並另開 ADR。
