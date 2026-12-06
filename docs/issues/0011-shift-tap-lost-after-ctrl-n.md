# ISSUE-0011: 記事本以 Ctrl+N 開新分頁後，第一次單按 Shift 不切換

- 狀態：未處理
- 範圍：windows
- 嚴重度：低
- 建立：2026-12-07
- 解決：—

## 現象

2026-12-07 在 Windows 11 的記事本（分頁版）實測時發現（[ISSUE-0010](0010-windows-frontend-hands-on.md) 第三輪）：用 Ctrl+N 開新分頁後，第一次單按 Shift（左右都一樣）不切換模式，工作列按鈕也不變；第二次單按才切換，之後都正常。

## 重現／驗證方式

1. 安裝 te.ime，在記事本切到 te.ime。
2. 按 Ctrl+N 開新分頁，等約 1 秒，單按右 Shift：模式不變。
3. 再單按一次：切換。

對照（同一次測試）：

| 操作 | 之後第一次單按 Shift |
| --- | --- |
| Ctrl+N 開新分頁（重現 2 次，左右 Shift 各一次） | 不切換 |
| 在同一個分頁按 Ctrl+A | 切換 |
| 用滑鼠點分頁列的「+」開新分頁 | 切換 |

輸入是電腦操作工具以 `SendInput` 注入的按鍵，還沒有用實體鍵盤重現。

## 分析

問題出在 Ctrl 和新分頁同時出現時：只有 Ctrl 或只有新分頁都正常。

核心在 Shift 按下或放開時，只要 Ctrl、Alt 或 Win 是按著的就當成快捷鍵，不切換（`track_shift`）。Windows 前端以 `GetKeyState` 讀修飾鍵，讀到的是這個執行緒訊息佇列的鍵盤狀態。推測：Ctrl+N 讓焦點在 Ctrl 還按著的時候換到新分頁的文件，Ctrl 的放開沒有更新到 te.ime 讀到的狀態，所以第一次 Shift 仍看到 Ctrl。另一個可能是第一次 Shift 根本沒有送到按鍵 sink。兩者都**未確認**。

確認方式：把登錄值 `LogLevel` 設為 debug（[logging.md](../architecture/logging.md)），用 DebugView 看第一次放開 Shift 時的紀錄。若出現 `shift release kept the mode armed=false shortcut=true`，就是修飾鍵狀態過時；若完全沒有 Shift 的紀錄，就是按鍵沒有送到。

可能的修正方向（確認原因後再決定）：修飾鍵改用 `GetAsyncKeyState`，或在文件焦點改變（`OnSetFocus`）時重新判斷。不論哪一種，都要先在 `golden.rs` 或前端測試加上對應的情境。

## 處理紀錄

- 2026-12-07：建立。記事本實測重現 2 次，Ctrl+A 與滑鼠開分頁不重現；原因未確認。
