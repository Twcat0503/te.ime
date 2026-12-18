# ISSUE-0019: Windows 的背景同步排程建立失敗（Access is denied）

- 狀態：處理中
- 範圍：windows
- 嚴重度：中
- 建立：2026-12-18
- 解決：—

## 現象

在沒有提權的 Windows 帳號執行 `te-sync autostart enable`，回報「無法建立工作排程：ERROR: Access is denied.」，排程沒有建立。設定視窗「設定同步…」的「套用排程」呼叫同一個指令，所以一般使用者也會遇到同樣的錯誤。「立即同步」與命令列的 `te-sync now` 不受影響。

## 重現／驗證方式

1. 開一般（非系統管理員）的 PowerShell。
2. 執行 `te-sync autostart enable --every 300`，目前得到 Access is denied。
3. 修正後應該建立成功，`te-sync autostart status` 顯示已啟用；重新登入後確認背景同步有執行，再用 `te-sync autostart disable` 移除。

## 分析

- `plugins/sync/src/autostart.rs` 的 `render_windows_task_xml` 產生的 `<LogonTrigger>` 沒有 `<UserId>`，意思是「任何使用者登入時」觸發，建立這種排程需要系統管理員權限。檔頭註解寫的「no administrator privilege is required」因此不成立。
- 2026-12-18 在同一個沒有提權的 shell 比對兩份只差 `<UserId>` 的排程 XML：沒有的那份被拒絕，指定目前使用者的那份建立成功（探測用的排程已移除）。
- 修法：在 `<LogonTrigger>` 加上目前使用者的 `<UserId>`，並在 XML 的單元測試檢查它存在。單元測試只能檢查內容，能不能建立要在沒有提權的帳號實際執行。
- 另外要決定：排程只有登入觸發，啟用後要到下次登入才會開始同步；是否在啟用時立即執行一次。

## 處理紀錄

- 2026-12-18：驗證同步外掛時發現並確認原因。
- 2026-12-18（修正）：依維護者要求，`render_windows_task_xml` 的 `<LogonTrigger>` 加上 `<UserId>`，內容是從行程權杖取得的目前使用者 SID（`current_user_sid`；只多開 `windows` crate 的 `Win32_System_Threading` 功能，沒有新依賴）。用 SID 而不是帳號名稱，不必處理網域，帳號改名也不受影響。新增 2 個單元測試。用實際產生的 XML 在沒有提權的 shell 以工作排程器的 `TASK_VALIDATE_ONLY` 檢查（只驗證、不建立）：格式有效，`UserId` 是目前的使用者；故意寫錯使用者與欄位的兩份對照都被擋下（**已驗證**）。
- 2026-12-18（實際啟用）：經維護者同意，在沒有提權的 shell 用修正版的 `te-sync`（同步設定與資料指到暫存資料夾）建立排程：`autostart enable` 成功，`status` 顯示已啟用、每 300 秒；手動執行這個排程，結果碼 0，同步時間有更新；`autostart disable` 移除後沒有殘留（**已驗證**）。這次排程沒有需要上傳的變更，上傳只用同一份資料直接執行 `te-sync now` 確認。
- 還沒做：重新登入後由登入觸發自動執行（**未驗證**）。啟用後是否立即執行一次還沒決定。
- 2026-12-18（發佈）：修正隨 v0.1.0-beta.8 的同步外掛 `.zip` 發佈，官方外掛目錄的 `sync` 同日更新為 0.1.0-beta.8；以 `te-plugin` 從目錄安裝到暫存資料夾，`te-sync --version` 是 0.1.0-beta.8（**已驗證**）。已裝 beta.7 外掛的使用者要在「外掛目錄…」更新，發佈說明已寫明。
