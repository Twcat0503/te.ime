# Runtime Log 規格

決策見 [ADR-0005](../adr/0005-runtime-logging.md)。本文是實作與查看方式的參考。開發過程的紀錄（devlog、ADR…）是另一回事，見 [docs/README.md](../README.md)。

## 隱私規則（強制）

1. 任何等級都**不記錄**：按鍵字元、注音、候選字、送出文字、剪貼簿、視窗內容。
2. 只記錄：計數、長度、耗時、狀態或模式名稱、錯誤碼、版本。
3. golden 測試與 issue 回報只用合成字串；回報問題時不貼含輸入內容的 log。
4. panic 只記位置（`panic at 檔案:行號`），不記訊息：字串切割的訊息會引用切到的字。`te_core::log_panics` 在前端啟動時取代 Rust 預設的輸出，debug 建置另外照舊印出訊息。當機報告與 dump 不是 te.ime 寫的，dump 有記憶體的內容，不要求也不接受使用者附上（[ADR-0053](../adr/0053-crash-policy.md)，去哪裡找見[設定說明](../settings.md#有問題時)）。
5. 若日後需要「輸入除錯模式」，必須使用者明確開啟、有明顯提示、自動逾時，並另開 ADR。

## 分類（log target）

定義在 `core/te-core/src/log_target.rs`，三個平台共用同一組名稱：

| target | 內容 |
| --- | --- |
| `te::engine` | 狀態機：模式切換、flush、reset；panic 的位置、同一個引擎出錯三次後只做直通 |
| `te::input` | 按鍵處理結果（是否攔截、是否組字中），trace 等級 |
| `te::dict` | 詞庫載入、版本、查詢統計（M2 起） |
| `te::config` | 設定讀取與變更（M4 起） |
| `te::ffi` | C ABI 邊界的異常（例如字串含 NUL 被丟棄） |
| `app` | 前端自身事件（macOS 啟動、IMKServer 失敗…） |

## 等級

| 等級 | 用途 |
| --- | --- |
| error | 無法恢復、功能失效 |
| warn | 可恢復的異常（詞庫缺檔、設定錯誤） |
| info | 啟動、版本、詞庫載入 |
| debug | 狀態轉換（模式、flush） |
| trace | 每個按鍵（只有計數與布林值） |

## 各平台的輸出與查看

| 平台 | 輸出 | 預設等級 | 查看／調整 |
| --- | --- | --- | --- |
| macOS | Unified Logging：subsystem `io.github.twcat0503.inputmethod.TeIME`，category = target | Release: info、Debug: debug | `log stream --level debug --predicate 'subsystem == "io.github.twcat0503.inputmethod.TeIME"'` 或 Console.app |
| IBus | `g_log_structured`，log domain `teime`，journald 欄位 `TEIME_CATEGORY` | info | 環境變數 `TEIME_LOG=off\|error\|warn\|info\|debug\|trace`；GLib 的 debug／info 需另設 `G_MESSAGES_DEBUG=teime`；`journalctl --user -f TEIME_CATEGORY=te::engine` |
| Fcitx5 | log category `teime`，訊息前綴 `[target]` | info | `fcitx5 -r --verbose=teime=5` |
| Windows | `OutputDebugString`，每行 `te.ime tid=<執行緒> <等級> <target>: <訊息>`；DLL 不寫檔 | warn（只寫警告與錯誤） | 以 DebugView 或偵錯器查看。等級由目前使用者的 `HKCU\Software\te.ime` 值 `LogLevel`（DWORD）設定：0 off、1 error、2 warn、3 info、4 debug、5 trace；沒有這個值時為 2。等級在 app 第一次載入 DLL 時讀取，修改後要重開 app 才會生效。隱私規則照樣適用，除錯時也只能記計數、狀態與錯誤碼 |

核心的等級上限在前端啟動時以 `te_log_set_callback(callback, user_data, max_level)` 設定；callback 為 NULL 或 `TE_LOG_OFF` 時完全關閉。log 檔的保存與輪替交給 os_log／journald，不自行寫檔。Windows 前端與核心同為 Rust，直接以 `log` 輸出到 `OutputDebugString`，不經 C ABI 的 callback；DLL 跑在別人的 app 裡，所以不寫檔、也不讀 app 的環境變數。
