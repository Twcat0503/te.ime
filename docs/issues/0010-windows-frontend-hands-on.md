# ISSUE-0010: Windows 前端的實機檢查與待補功能

- 狀態：處理中
- 範圍：windows
- 嚴重度：中
- 建立：2026-12-05
- 解決：—

## 現象

Windows TSF 前端骨架（[ADR-0008](../adr/0008-windows-tsf-frontend.md)）已能建置、註冊，但還沒實機打字，也缺幾個 M1 需要的功能。

## 重現／驗證方式

1. `frontends/windows/build.ps1`，再以系統管理員執行 `frontends/windows/install.ps1`。
2. 設定 → 時間與語言 → 語言與地區 → 中文（台灣）→ 語言選項 → 新增鍵盤 → te.ime。
3. 用 Win+Space 切到 te.ime，在記事本、Word、瀏覽器、Windows Terminal、Store app（例如設定的搜尋框）逐項測試：

| 項目 | 預期 |
| --- | --- |
| 注音組字 | `5k` 顯示原始按鍵，加聲調（例如 `5k4`）轉成注音，Enter 送出 |
| 單按 Shift | 左右 Shift 單按切換智慧／英文，組字保留；Shift+字母不切換；按住超過 250 ms 不切換 |
| 模式全域共用 | 在記事本切到英文，切到另一個 app 也是英文 |
| 數字鍵盤 | 一律輸出數字 |
| 組字中的快捷鍵 | Ctrl+C 等交給 app，組字保留 |
| 組字中按 `[` | 先送出組字，再輸入 `[` |
| 失焦、點擊、切換輸入法 | 組字看到什麼送什麼、只送一次（[ISSUE-0005](0005-focus-out-commit-policy.md)） |
| 32 位元 app | 在 32 位元程式中能打字（x86 DLL） |
| 華碩對照 | 同一台電腦的華碩智慧輸入法逐項比對（[ISSUE-0003](0003-asus-ux-hands-on-check.md)） |

## 分析

骨架尚未實作、會影響 M1 的項目：

- 讀音提示框：需求要求讀音（ㄓㄜ）顯示在浮動提示框；要用 `ITfContextView::GetTextExt` 取得位置並自繪視窗。
- 模式指示：以 `GUID_LBI_INPUTMODE` 提供工作列的模式圖示（[研究 09](../research/09-windows-tsf.md)）。
- 組字底線：沒有 display attribute provider，部分 app 的組字文字沒有底線。
- 圖示：DLL 沒有圖示資源，設定與工作列顯示預設圖示。

之後的項目：觸控鍵盤（`VK_PACKET`、`ITfFnGetPreferredTouchKeyboardLayout`）、UI-less 模式（全螢幕遊戲，對應華碩「遊戲中彈出候選窗」的問題）、UAC 安全桌面與鎖定畫面、ARM64、安裝程式與程式碼簽章（M5）。

需要實機確認的假設：

- TSF 只在 `OnTestKeyDown` 回答 TRUE 時才呼叫 `OnKeyDown`，且 `OnKeyDown` 回傳 FALSE 時按鍵會交給 app。
- 按鍵 sink 會收到 Shift 等修飾鍵的按下與放開。
- `OnTestKeyDown` 對同一個按鍵被呼叫多次時，對不要的按鍵重複處理沒有副作用（只會取消待定的單按 Shift）。

## 處理紀錄

- 2026-12-05：建立。骨架建置、單元測試、`regsvr32` 註冊已驗證；實機打字未驗證。
