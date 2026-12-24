# ISSUE-0030: 沒有 Visual C++ 可轉散發套件的 Windows 不能安裝 te.ime

- 狀態：處理中
- 範圍：windows
- 嚴重度：高
- 建立：2026-12-24
- 解決：—

## 現象

`teime.dll`（x64、x86）、`te-settings.exe`、`te-plugin.exe` 與 `te-sync.exe` 都需要 `VCRUNTIME140.dll`。Windows 本身沒有附這個檔案，是其他軟體安裝 Visual C++ 可轉散發套件時帶進來的。沒有它的電腦：

- `install.ps1` 以 `regsvr32` 註冊 DLL 時會失敗，te.ime 裝不起來。
- 設定視窗與外掛管理程式打不開。
- 之後移除可轉散發套件的電腦，已經裝好的 te.ime 也會不能用。

以上由檔案的匯入表推論，**沒有在缺這個檔案的 Windows 上重現**。開發用的電腦與 CI 的 `windows-2025` 都有這個檔案，所以安裝測試一直都會通過。微軟問答上有[重設 Windows 後缺這個檔案](https://learn.microsoft.com/en-us/answers/a/6708529)的回報。

## 重現／驗證方式

- 看匯入表：`dumpbin /dependents dist\windows\x64\teime.dll`（Visual Studio 的命令提示字元）。修正前有 `VCRUNTIME140.dll` 與幾個 `api-ms-win-crt-*.dll`。
- 在行程裡載入 DLL，再看行程的模組清單有沒有 `VCRUNTIME140.dll`。

## 分析

Rust 的 MSVC 目標預設動態連結 C 執行階段。可以：

1. **以 `+crt-static` 把執行階段編進每個檔案**（採用）：使用者不必多裝東西，每個檔案大約多 0.1 MB。執行階段的修正要跟著 te.ime 的新版才會更新。
2. 安裝檔附上可轉散發套件：zip 變大，x64 與 x86 各要裝一次；從設定視窗更新的路徑也要處理。
3. 只在說明寫出要先安裝：使用者多一個步驟，失敗時的訊息也看不出原因。

## 處理紀錄

- 2026-12-24：審查更新的安裝步驟時發現，不是更新功能造成的，之前的版本也一樣。
- 2026-12-24：採用做法 1，寫在 `.cargo/config.toml`，workspace 的所有 Windows 程式都適用。`package.ps1` 在執行檔又需要 C 執行階段的 DLL 時停止打包。
  - **已驗證**：四個檔案與 `te-sync.exe` 的匯入表都沒有 C 執行階段的 DLL；`package.ps1` 會拒絕修正前的建置；在 64 與 32 位元的 PowerShell 載入新的 `teime.dll`，匯出的四個函式都在，行程沒有載入 `VCRUNTIME140.dll`（同樣的方法載入修正前的 DLL 就會）；`cargo clippy`、`cargo test --workspace`、`build.ps1`、`package.ps1` 通過；Linux 容器的完整驗證通過。
  - **未驗證**：安裝後註冊與實機打字；在沒有可轉散發套件的 Windows 上安裝。
- 2026-12-24：修正隨開發版 `0.1.0-beta.12.dev.5` 發佈（PR #8），並從 `dev.4` 更新到維護者的 Windows。
  - **已驗證**：公開的 `.zip` 裡四個檔案的匯入表都沒有 C 執行階段的 DLL；安裝後註冊正常，x64 與 32 位元共 46 個模擬按鍵的案例正確；在 64 與 32 位元的行程載入裝好的 `teime.dll`，沒有載入 `VCRUNTIME140.dll`（[ISSUE-0010](0010-windows-frontend-hands-on.md) 的 2026-12-24）。
  - **未驗證**：在沒有可轉散發套件的 Windows 上安裝。維護者的電腦有這個套件。
