# ISSUE-0011: 記事本開新分頁時 te.ime 變成關閉（看起來像第一次單按 Shift 不切換）

- 狀態：已解決
- 範圍：windows
- 嚴重度：中
- 建立：2026-12-07
- 解決：2026-12-07

## 現象

2026-12-07 在 Windows 11 的記事本（分頁版）實測時發現（[ISSUE-0010](0010-windows-frontend-hands-on.md) 第三輪）：用 Ctrl+N 開新分頁後，第一次單按 Shift 好像不切換，第二次才切換。

同一天用 debug log 查清楚：新分頁一開，te.ime 就是**關閉**狀態（工作列的關閉圖示和「英」很像），直接打字送出的是英文字母（`j4` 出來是「j4」不是「物」）。第一次單按 Shift 是把關閉的鍵盤重新打開並回到中文，所以從「中」看過去像是沒切換。用滑鼠點「+」開分頁也一樣；先前以為「+」不會重現，是因為關閉圖示看起來像「英」，按 Shift 變成「中」就像正常切換。原本以為的 Ctrl 與 Shift 問題都不是原因。

## 重現／驗證方式

1. 在一般終端機設定 `HKCU\Software\te.ime` 的 `LogLevel`＝4（[logging.md](../architecture/logging.md)），關掉所有記事本視窗再開，切到 te.ime。
2. 單按 Shift 切到「中」，按 Ctrl+N（或點「+」）開新分頁。
3. 工作列顯示關閉圖示；打 `j4` 送出「j4」。log 依序出現新執行緒的 `activated ... open=true`、約 20 ms 後 `keyboard open=false`、`indicator Closed`，接著才是 `document focus document=true`。
4. 單按 Shift：log 是 `gate=Closed`、`closed keyboard reopened by a Shift tap`，回到「中」。

對照（2026-12-07，`SendInput` 注入的按鍵）：

| 情況 | 新分頁的狀態 |
| --- | --- |
| te.ime，Ctrl+N（2 次）或點「+」（1 次） | 關閉，打 `j4` 送出英文 |
| te.ime，先用 Ctrl+Space 關閉再開啟，再 Ctrl+N | 仍是關閉 |
| 微軟注音，Ctrl+N | 中文，`j4` 組成「物」 |
| 華碩智慧輸入法，Ctrl+N | 中文，`j4` 組成「物」 |
| te.ime，在既有的執行緒以 Win+Space 切換過來 | 開啟（沒有 `keyboard open=false`） |

## 分析

記事本每個分頁的編輯區（`NotepadTextBox` → `RichEditD2DPT`）各在一條新執行緒，頂層視窗與 XAML 分頁列在另一條。TSF 在新執行緒啟動一個新的 te.ime 實例；`activate` 照 SampleIME 與 chewing 的做法把 `GUID_COMPARTMENT_KEYBOARD_OPENCLOSE` 設為 1（`open_keyboard`），但在這條執行緒第一次取得文件焦點之前，有別人把它改成 0。compartment 的通知不帶寫入者，從 log 看不出是誰；推測是新執行緒第一次設定焦點時，IMM32 相容層把新輸入內容預設的關閉狀態同步進 TSF。在已經有焦點的執行緒切換過來（Win+Space）不會發生。

先前排除的推測：修飾鍵狀態過時（log 裡沒有 `shortcut=true`）、Shift 沒送到（按下與放開都有紀錄）、按下與放開分到兩個實例（兩者的 `tid=` 相同）。

修正方向（維護者 2026-12-07 選甲）：

- 甲（已實作，見處理紀錄）：每次啟動後，這條執行緒**第一次**取得文件焦點時，若鍵盤是關閉的就重新打開。啟動時就已經有焦點的執行緒（Win+Space 切換）不做，以免蓋掉使用者之後用 Ctrl+Space 關閉的狀態。改動小，符合「啟動時打開鍵盤」的現有設計；缺點是 app 若刻意在第一次焦點時關閉輸入法，會被蓋掉一次。
- 乙：像模式一樣，把開關狀態放進全域 compartment，讓所有執行緒跟隨。但 compartment 的通知分不出是使用者按 Ctrl+Space 還是系統寫入，要另外設計，可能需要 ADR。

## 處理紀錄

- 2026-12-07：建立。記事本實測重現 2 次，Ctrl+A 與滑鼠開分頁不重現；原因未確認。
- 2026-12-07：查到記事本的編輯區和分頁列在不同執行緒，多了一種可能原因。開了 debug log，並以 PowerShell 的 `Add-Type` 寫了讀 `DBWIN_BUFFER` 的擷取程式代替 DebugView（自己行程送的測試字串收得到）。在記事本切換輸入法的途中桌面被鎖定，還沒重現到；記事本裡 te.ime 也還沒有任何紀錄，尚未確認當時 te.ime 是不是作用中的輸入法。
- 2026-12-07：查出上一筆沒有紀錄的原因：`LogLevel` 是從 AI agent 的 shell 寫的，只有從那個 shell 啟動的行程讀得到（宿主 app 是封裝的桌面 app，HKCU 寫入被重導）；在 shell 的行程樹之外 `reg query` 找不到機碼，記事本仍是預設的 warn。從 shell 啟動的 app 裡 te.ime 的 debug log 完整（含 `tid=` 與 Shift 的按下、放開），擷取程式可以用。
- 2026-12-07：維護者在一般終端機設定 `LogLevel` 後以 debug log 重現（見「重現／驗證方式」），確認原因是新分頁的執行緒啟動後鍵盤被關閉；標題改成實際的問題，嚴重度由低改為中（每個新分頁都要先按一次 Shift 才能打中文）。微軟注音與華碩智慧輸入法在新分頁都維持中文。程式沒有改動，修正方向待維護者決定。
- 2026-12-07：維護者選甲。`activate` 一開始以 `ITfThreadMgr::GetFocus` 記下這條執行緒有沒有文件焦點；沒有的話，第一次 `OnSetFocus` 帶著文件時（`reopen_after_start`，在 `sync_on_focus` 之前）若鍵盤是關閉的就寫回 1，log 為 `keyboard reopened on the first focus`；之後的關閉都不再處理。fmt、clippy（x64、x86）、`cargo test --workspace`、`build.ps1` **已驗證**。安裝的 UAC 提示回傳取消，還沒安裝，實機**未驗證**。
- 2026-12-07：重試後安裝完成（`install.ps1` 結束碼 0），重開記事本實測（`SendInput` 注入的按鍵），**已驗證**：Ctrl+N 與點「+」開的新分頁都維持「中」，打 `j4` 組成「物」；log 是 `keyboard open=false` → `document focus document=true` → `keyboard reopened on the first focus`，記事本啟動時的第一個分頁也走同樣的路徑。在新分頁按 Ctrl+Space 關閉後切到別的分頁再切回來，仍是關閉（`j4` 送出英文，log 沒有重新打開），另一個分頁維持自己的「中」。實體鍵盤、記事本以外有多執行緒的 app 未測。
