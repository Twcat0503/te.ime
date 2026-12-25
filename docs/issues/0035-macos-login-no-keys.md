# ISSUE-0035: macOS 登入後 te.ime 沒有接上系統，完全打不了字

- 狀態：處理中
- 範圍：macos
- 嚴重度：高
- 建立：2026-12-26
- 解決：—

## 現象

登入後選了 te.ime，按鍵完全沒有反應。切到 ABC 可以打字。

2026-12-26 在 macOS 27.2.1（Apple Silicon）遇到一次：從設定視窗更新到公開的 v0.1.0-beta.13，登出再登入之後（Mac 端回報）。

暫時的處理：登出再登入，或在終端機執行 `pkill -x TeIME`，再切回 te.ime。

## 重現／驗證方式

這台 Mac 從 2026-12-25 16:58 起登入 7 次，只有這一次發生。

用測試程式可以重現（macOS 27.2.1）：把 `_IMKServerLegacy` 的 `registerIMKXPCEndpointWithLaunchAgent` 換成只計次的函式，不會真的登記到系統；然後同時啟動 40 個以上，數有幾個沒有走到登記。讓 `NSRunningApplication.isFinishedLaunching` 在啟動完成的通知之後仍回答「否」，就常常發生。結果見處理紀錄。

再遇到時，先留下這些再結束 `TeIME`（都不含輸入內容）：

- `sample TeIME` 的結果，以及行程的啟動時間和登入時間差多久。
- 系統紀錄裡 `TeIME`、InputMethodKit 與 `com.apple.inputmethodkit.setxpcendpoint` 的項目，和正常的登入比較。

## 分析

- `TeIME` 有在執行，主執行緒閒置，`IMKServer` 物件也存在。但系統紀錄裡沒有它連到 `com.apple.inputmethodkit.setxpcendpoint` 的那一步，所以沒有任何 app 連上：InputMethodKit 的紀錄是 0 筆，正常的登入在第一分鐘約 98 筆。其餘的啟動步驟和正常的登入相同。
- `main.swift` 只在 `IMKServer` 建立失敗時結束。這次建立成功、只是沒有登記到系統，所以程式不知道有問題，系統也沒有重新啟動它。
- 啟動的時間看不出差別：這次 `TeIME` 比 `imklaunchagent` 晚約 0.17 秒啟動，前一次正常的登入是約 0.1 秒（Mac 端回報）。
- 原因（2026-12-26，反組譯 macOS 27.2.1 的 InputMethodKit）：
  - `IMKServer` 建立後用一個 0.01 秒的單次計時器登記到系統。計時器觸發時先問 `NSRunningApplication.current.isFinishedLaunching`：是「是」就登記，是「否」就改等 `NSApplicationDidFinishLaunchingNotification`。
  - `main.swift` 建立 `IMKServer` 後馬上 `run`，計時器大多在那個通知送出後約 0.6 毫秒才觸發。
  - `isFinishedLaunching` 的值來自 Launch Services，系統忙的時候會晚一點才變成「是」。這時 `IMKServer` 會去等一個已經送過的通知，永遠不會登記，也沒有重試。
- 和 beta.13 的內容無關，之前的版本也有同樣的啟動順序。
- 00:04 那次登入是同一個原因，這一點是**推論**：系統紀錄在還原視窗之後不到 1 毫秒讀了 Launch Services 的快取，之後沒有登記，時間點相符；但紀錄的內容已經過期，看不到當時回答的值。
- 修正：`main.swift` 在 `run` 之前先跑 run loop 0.02 秒，讓計時器在啟動完成之前觸發，一定等得到通知。只用公開的 API，但依賴 InputMethodKit 沒有寫在文件裡的行為；系統改掉這個計時器時，這一段只會讓啟動慢 0.02 秒。

## 處理紀錄

- 2026-12-26：建立。結束 `TeIME` 再切到 te.ime，由 macOS 重新啟動後，0.1 秒內就登記成功並收到按鍵，之後打字正常（**已驗證**，Mac 端回報）。原因與修正都還沒有。
- 2026-12-26：找到原因並修正。登記改成只計次，用改過 bundle ID 的複本測試，沒有動到安裝的 te.ime（**已驗證**，macOS 27.2.1）：

  | 程式 | 情況 | 啟動次數 | 沒有登記 |
  | --- | --- | --- | --- |
  | 只有 `IMKServer` 的測試程式 | 同時啟動很多個 | 456 | 5 |
  | 同上 | 回答強制成「否」 | 30 | 28 |
  | 同上，加上修正 | 同時啟動很多個，其中 60 次強制成「否」 | 220 | 0 |
  | 公開的 v0.1.0-beta.13 | 大多同時啟動 40 個 | 87 | 2 |
  | 同上 | 回答強制成「否」 | 7 | 4 |
  | 修正後的 te.ime | 大多同時啟動 40 個，其中 47 次強制成「否」 | 134 | 0 |

- 2026-12-26（公開的 `dev.45`，Mac 端回報；macOS 27.2.1）：維護者安裝後登出再登入 1 次，可以打字（**已驗證**）。系統紀錄裡，還原視窗之後不到 1 毫秒就連到 `com.apple.inputmethodkit.setxpcendpoint`，0.03 秒內開始有 app 連上；沒有新的當機報告。
- 修正前 7 次登入才發生 1 次，所以 1 次正常還不能當成已解決。維持「處理中」，再多幾次登入都正常之後，由維護者決定是否關閉。
- **未驗證**：macOS 13～26。
