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
- 另外要決定：排程只有登入觸發，啟用後要到下次登入才會開始同步；是否在啟用時立即執行一次。2026-12-20 維護者決定立即同步（見處理紀錄）。

## 處理紀錄

- 2026-12-18：驗證同步外掛時發現並確認原因。
- 2026-12-18（修正）：依維護者要求，`render_windows_task_xml` 的 `<LogonTrigger>` 加上 `<UserId>`，內容是從行程權杖取得的目前使用者 SID（`current_user_sid`；只多開 `windows` crate 的 `Win32_System_Threading` 功能，沒有新依賴）。用 SID 而不是帳號名稱，不必處理網域，帳號改名也不受影響。新增 2 個單元測試。用實際產生的 XML 在沒有提權的 shell 以工作排程器的 `TASK_VALIDATE_ONLY` 檢查（只驗證、不建立）：格式有效，`UserId` 是目前的使用者；故意寫錯使用者與欄位的兩份對照都被擋下（**已驗證**）。
- 2026-12-18（實際啟用）：經維護者同意，在沒有提權的 shell 用修正版的 `te-sync`（同步設定與資料指到暫存資料夾）建立排程：`autostart enable` 成功，`status` 顯示已啟用、每 300 秒；手動執行這個排程，結果碼 0，同步時間有更新；`autostart disable` 移除後沒有殘留（**已驗證**）。這次排程沒有需要上傳的變更，上傳只用同一份資料直接執行 `te-sync now` 確認。
- 還沒做：重新登入後由登入觸發自動執行（**未驗證**）。啟用後是否立即執行一次，當時還沒決定（2026-12-20 決定立即同步，見下方）。
- 2026-12-18（發佈）：修正隨 v0.1.0-beta.8 的同步外掛 `.zip` 發佈，官方外掛目錄的 `sync` 同日更新為 0.1.0-beta.8；以 `te-plugin` 從目錄安裝到暫存資料夾，`te-sync --version` 是 0.1.0-beta.8（**已驗證**）。已裝 beta.7 外掛的使用者要在「外掛目錄…」更新，發佈說明已寫明。
- 2026-12-20（啟用時立即同步）：維護者從選項中選定「立刻同步一次」，理由是 macOS（LaunchAgent 的 `RunAtLoad`）與 Linux（timer 啟用時 `OnBootSec=60s` 早已過去）啟用當下就會同步。只在建立後執行一次（`schtasks /Run`）的話，之後的定期同步仍要等到下次登入，所以改成在排程加一個同樣重複的 `RegistrationTrigger`：建立（含改間隔時重建）就執行，之後照間隔重複；`LogonTrigger` 照舊負責重新登入之後。新增單元測試 `windows_task_starts_repeating_when_registered`。
  - 先用暫時的排程探測（從 Mac 經 SSH，以 `RunLevel` 為 `LeastPrivilege` 的工作取得沒有提權的權杖，`whoami /groups` 是 Medium Mandatory Level）：同時有 `RegistrationTrigger`（每 60 秒）與指定使用者的 `LogonTrigger` 的排程建立成功，建立後 0.09 秒執行第一次、60 秒後第二次（**已驗證**；探測的排程與檔案已移除）。
  - Windows（MSVC）上 `cargo fmt --all --check`、`cargo clippy -p te-sync --all-targets --locked -- -D warnings`、`cargo test -p te-sync --locked`（43 個）、`cargo build --release -p te-sync --locked` 通過（**已驗證**）。
  - 實際啟用：同樣以沒有提權的權杖，用新建的 `te-sync.exe`（設定、資料與共用資料夾都指到暫存資料夾）`setup folder` 後等 3 秒再 `autostart enable --every 300`：結束碼 0，7 秒後 `status` 的 `last_sync` 從建立群組時的值前進 4 秒（排程在啟用當下執行了 `te-sync now`），排程裡有兩個觸發、間隔都是 `PT5M`；`autostart disable` 後沒有殘留（**已驗證**；暫存資料夾已刪除）。
  - 還沒做：重新登入後由登入觸發自動執行（**未驗證**）；`RegistrationTrigger` 的重複在重新開機後是否停止（若沒有停止，重新登入之後兩個觸發各自重複，同步次數變成約兩倍，`IgnoreNew` 只擋同時執行）（**未驗證**）。
