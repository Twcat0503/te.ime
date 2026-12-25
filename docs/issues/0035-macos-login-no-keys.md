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

還沒有辦法重現。這台 Mac 從 2026-12-25 16:58 起登入 7 次，只有這一次發生。CI 建置的版本在這台只啟動過兩次，一次失敗、一次正常，所以不能排除和 beta.13 有關。

再遇到時，先留下這些再結束 `TeIME`（都不含輸入內容）：

- `sample TeIME` 的結果，以及行程的啟動時間和登入時間差多久。
- 系統紀錄裡 `TeIME`、InputMethodKit 與 `com.apple.inputmethodkit.setxpcendpoint` 的項目，和正常的登入比較。

## 分析

- `TeIME` 有在執行，主執行緒閒置，`IMKServer` 物件也存在。但系統紀錄裡沒有它連到 `com.apple.inputmethodkit.setxpcendpoint` 的那一步，所以沒有任何 app 連上：InputMethodKit 的紀錄是 0 筆，正常的登入在第一分鐘約 98 筆。其餘的啟動步驟和正常的登入相同。
- `main.swift` 只在 `IMKServer` 建立失敗時結束。這次建立成功、只是沒有登記到系統，所以程式不知道有問題，系統也沒有重新啟動它。
- 啟動的時間看不出差別：這次 `TeIME` 比 `imklaunchagent` 晚約 0.17 秒啟動，前一次正常的登入是約 0.1 秒（Mac 端回報）。
- 為什麼沒有登記還不知道。

## 處理紀錄

- 2026-12-26：建立。結束 `TeIME` 再切到 te.ime，由 macOS 重新啟動後，0.1 秒內就登記成功並收到按鍵，之後打字正常（**已驗證**，Mac 端回報）。原因與修正都還沒有。
