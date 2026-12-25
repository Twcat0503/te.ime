# ADR-0056: Windows 的「已安裝的應用程式」

- 狀態：已接受
- 日期：2026-12-26
- 範圍：windows
- 取代：—

## 背景

[ADR-0016](0016-beta-release-packaging.md) 決定 Windows 只發佈 zip，不做安裝程式，所以 te.ime 沒有出現在「設定 → 應用程式 → 已安裝的應用程式」，要用 zip 裡的 `uninstall.cmd` 移除。

有了「下載並安裝」（[ADR-0051](0051-automatic-updates.md)）之後，這樣不夠：更新完不會留下新版的 zip，使用者手上只有第一次安裝時的那一份，或是已經刪掉了。想移除的人要先再下載一次。

## 決策

維護者 2026-12-26 同意以下做法。

1. **`install.ps1` 登記一筆「已安裝的應用程式」**，不另外做安裝程式。登錄機碼是 `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\te.ime`，內容是名稱、版本、圖示、網址、位置、大小與移除的指令。沒有「修改」與「修復」。
2. **移除用的是現有的 `uninstall.cmd` 與 `install.ps1 -Uninstall`**。兩個檔案和其他檔案一起裝進 `Program Files\te.ime`，一起換成新版，也一起恢復原狀。移除的行為不變：要求系統管理員權限，視窗留著顯示結果，設定與記住的詞不刪除。
3. **安裝與更新都會寫入**，所以從設定視窗更新的人，更新到有這項改動的版本後就會出現。版本取自 `te-plugin.exe --version`，也就是安裝時本來就會執行的檢查。
4. **寫入失敗不算安裝失敗**：te.ime 照常能用，只顯示一行訊息。移除時一定刪除這筆登記。

## 考慮過的選項

- **安裝程式（Inno Setup、WiX、MSI）**：介面較好，也會自己登記，但 CI 要多一套工具，更新的流程也要重寫。沒有程式碼簽章時，一樣會有 SmartScreen 的警告。之後要做時，沿用同一個機碼就能接手。
- **移除的指令直接執行 PowerShell**：少裝一個檔案，但要求權限的寫法會有兩份。
- **由 `te-settings.exe` 顯示移除的視窗**：可以用中文說明，但正在執行的程式刪不掉自己，每次都會留下檔案。
- **維持現狀**：只在發佈說明寫「移除時再下載一次」。

## 後果

- 安裝資料夾多兩個小檔案，發佈 zip 的內容不變。
- 從「已安裝的應用程式」移除時，會看到和 `uninstall.cmd` 相同的英文主控台視窗。
- 還在使用中的 DLL 刪不掉，照舊顯示要登出後自己刪除的資料夾。
- winget 以這筆登記辨認已安裝的版本，之後要上架時用得到。
- 需要的登錄值與執行方式，微軟只對 MSI 有說明（[Uninstall Registry Key](https://learn.microsoft.com/en-us/windows/win32/msi/uninstall-registry-key)）；其他依常見的作法（[NSIS 的說明](https://nsis.sourceforge.io/Add_uninstall_information_to_Add/Remove_Programs)）。「設定」會不會自己提高權限沒有文件，所以由 `uninstall.cmd` 自己要求。
- CI 以登記的指令實際移除一次；從「設定」按「解除安裝」要在實機確認。
