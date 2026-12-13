# ISSUE-0009: 單按 Shift 缺少按住時間門檻

- 狀態：處理中
- 範圍：core
- 嚴重度：中
- 建立：2026-12-03
- 解決：—

## 現象

核心判斷「單按 Shift」只看事件順序（Shift 按下 → 中間沒有其他按鍵 → 同側 Shift 放開），不看按住多久。按住 Shift 猶豫幾秒後放開、或按著 Shift 點滑鼠（輸入法收不到滑鼠事件）都會切換模式。

## 重現／驗證方式

- 實機：按住 Shift 約 2 秒後放開，目前會切換模式。
- 實機：按住 Shift 點滑鼠選取文字後放開，目前會切換模式（[ISSUE-0008](0008-macos-keys-shortcuts-mode.md) 的「⇧+滑鼠點擊」）。
- 加門檻後，golden 測試要能指定按下與放開的時間。

## 分析

熱門輸入法都有時間門檻（[研究 07](../research/07-popular-ime-behaviors.md) 第 4 節，原始碼已核對）：

| 輸入法 | 門檻 | 其他 |
| --- | --- | --- |
| vChewing | 200 ms | 觸發後 50 ms 內不再觸發 |
| ibus-chewing | 200 ms | 選項，預設關閉 |
| Fcitx5（`ModifierOnlyKeyTimeout`） | 250 ms | 全域設定 |
| Rime（ascii_composer） | 500 ms | — |

現況是核心沒有時間概念，`TeKeyEvent` 也沒有時間欄位。可能的做法：

1. `TeKeyEvent` 加上單調遞增的毫秒時間戳記，由前端填入（macOS `NSEvent.timestamp`、Fcitx5 `KeyEvent::time()`、IBus 由前端呼叫 `g_get_monotonic_time()`）。核心只比較兩個事件的時間差，不讀系統時鐘，測試仍可重現。
2. 前端自己計時，超過門檻時送一個取消事件。三個平台要各寫一次，不採用。

採用做法 1。Linux 前端用收到事件的時間：IBus 的 `process_key_event` 沒有事件時間，Fcitx5 判斷自己的單按修飾鍵熱鍵時也是用收到的時間（`instance.cpp` 的 `now(CLOCK_MONOTONIC)`）。macOS 用 `NSEvent.timestamp`。

鍵盤自動重複會再送一次 Shift 按下，核心保留第一次按下的時間，不然長按會被誤判成短按。

## 處理紀錄

- 2026-12-03：建立。研究 07 讀過的實作中，有單按 Shift 切換的都有時間門檻，te.ime 沒有。
- 2026-12-03：維護者決定加門檻、預設 250 ms、可設定。`TeKeyEvent` 加 `time_ms`，新增 `te_engine_set_shift_tap_timeout`（0 為不限），三個前端都會填入時間。核心單元測試、golden 測試 `{shift:N}` 與容器建置已驗證；實機（IBus、Fcitx5、macOS）未驗證，macOS 也還沒編譯過。
- 2026-12-03：第一次 CI 通過，macOS 前端（含 `time_ms` 與小寫 CapsLock 設定）在 macos-15 編譯成功；實機仍未驗證。
- 2026-12-10：門檻可以在設定檔改（`shift_tap_timeout_ms`，0–5000，0 為不限；[ADR-0023](../adr/0023-user-settings.md)），四個前端在取得焦點時讀取，Windows 的設定視窗有下拉選單。核心與 C ABI 的測試已驗證；各平台實機仍未驗證。
- 2026-12-13：補記：macOS（[ADR-0029](../adr/0029-macos-settings-window.md)）與 Linux GTK 4（[ADR-0030](../adr/0030-linux-settings-window.md)）設定視窗皆已提供 `shift_tap_timeout_ms` 調整選項；各平台實機長按超過門檻與 Shift+點擊仍待驗證（[ISSUE-0008](0008-macos-keys-shortcuts-mode.md)、[ISSUE-0010](0010-windows-frontend-hands-on.md)、[ISSUE-0015](0015-linux-frontends-hands-on.md)）。
