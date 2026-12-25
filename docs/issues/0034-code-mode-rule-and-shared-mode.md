# ISSUE-0034: 從選單改 Code 模式的規則後，中英模式可能和共用的不同

- 狀態：處理中
- 範圍：windows
- 嚴重度：低
- 建立：2026-12-25
- 解決：—

## 現象

`mode_scope = global` 且 `code_mode_entry = english` 時，在 VS Code 這類應用程式裡從選單改它的 Code 模式規則，這個應用程式的中英模式可能和其他應用程式共用的不同：

- **離開 Code 模式**（「在「X」不開啟 Code 模式」）：按鈕與打字變成進入 Code 模式之前的模式，不是目前共用的。換一次輸入框就回到共用的。
- **「清除「X」的 Code 模式規則」，但內建清單仍讓它進入 Code 模式**：先單按 Shift 切成「中」，再清除規則，會變成「英」，共用的還是「中」，之後換輸入框也不會改變。

同樣的原因還有這幾種情況（2026-12-25 修正時由程式找到）：

- 從設定視窗改規則，再回到這個應用程式：和從選單改相同。
- 用快捷鍵或選單關掉 Code 模式，再換一次輸入框：模式變成進入 Code 模式之前的，不是目前共用的。
- 從選單選「在「X」使用遊戲模式」：離開 Code 模式後仍是「英」。
- 從遊戲模式回到 Code 模式後換輸入框：從共用的模式開始，不是「英」。
- 不在清單裡的應用程式，用快捷鍵或選單開啟 Code 模式：第一次換輸入框變成「英」，第二次又回到共用的模式。

由程式審查發現，沒有使用者回報。

## 重現／驗證方式

單元測試在修正前會失敗，重現了原因（見處理紀錄）。實機的步驟沒有執行過（**未驗證**）：

1. 設定 `code_mode_entry = english`，共用的模式是「中」。在 VS Code 取得焦點，變成「英」。
2. 單按 Shift 兩次，共用的模式變成「英」。
3. 從選單選「在「Code.exe」不開啟 Code 模式」：按鈕變成「中」。換輸入框再回來，又變成「英」。

## 分析

- `CodeModeTracker` 進入時記下當時的模式，離開時還原。中間單按 Shift 改了共用的模式，記下的不會更新。
- `follow_app_rule` 呼叫 `apply_code_focus_decision` 時不帶目前的模式，所以仍在 Code 模式時一律設成「英」。
- `mode_scope = global` 時，這兩種改變都只留在這個行程，不寫入共用的模式。

- 只有 Windows 有這個問題：macOS、IBus 與 Fcitx5 把 Code 模式的「英」也存成共用的模式，不會各自不同。

做法：`mode_scope = global` 時，只有從「英文」開始的 Code 模式有自己的模式。留在 Code 模式就沿用引擎目前的，重新進入從「英」開始；其他情況一律用共用的模式（`stored_mode`），讀不到也沒有最後的值時才用 `CodeModeTracker` 記下的。`mode_scope = app` 不變。

## 處理紀錄

- 2026-12-25：合併前的程式審查發現。ISSUE-0031～0033 的修正之前就是這樣，所以另外記錄，還沒有修。
- 2026-12-25：修正 `frontends/windows/src/tip.rs` 的 `apply_code_focus_decision`，從選單改規則與取得焦點都經過它。
  - 五個單元測試，用替身的 compartment 執行真正的 `follow_app_rule`（**已驗證**）。前三個在修正前會失敗；把六種錯誤逐一放回去，每一種都有測試失敗：
    - `the_host_shares_the_mode_again_once_a_rule_ends_code_mode`
    - `the_last_known_mode_is_used_when_code_mode_ends_while_tsf_is_silent`
    - `a_rule_that_changes_nothing_keeps_the_mode_chosen_in_code_mode`
    - `code_mode_starts_in_english_again_after_a_break`
    - `code_mode_turned_on_by_hand_keeps_its_mode_like_one_from_a_rule`
  - 換輸入框的路徑（`sync_on_focus`）呼叫同一個函式，但沒有自己的單元測試，要替身的 TSF 才測得到。
  - **未驗證**：安裝後在 VS Code 從選單與設定視窗改規則（[ISSUE-0010](0010-windows-frontend-hands-on.md) 的最後一項）。
- 2026-12-25：合併到 `main`（PR #15，`2fea9c4`），隨開發版 `0.1.0-beta.12.dev.13` 發佈。安裝後還沒有確認（**未驗證**）。
