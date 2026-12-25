# ADR-0055: Linux 的 apt 套件庫

- 狀態：已接受
- 日期：2026-12-25
- 範圍：infra
- 取代：—

## 背景

[ADR-0051](0051-automatic-updates.md) 決策 12 決定為 Linux 建立簽章過的 apt 套件庫，但沒有決定放在哪裡、用什麼金鑰。現況：

- 更新 te.ime 要自己下載 `.deb`，再以 `sudo apt install ./…` 安裝。設定視窗只能通知有新版，按下去是下載頁。
- `.deb` 的版本號已經把 `-` 換成 `~`（`0.1.0~beta.12`），`apt` 會把之後的正式版當成比測試版新，不用再改。
- 只有 amd64，兩個套件：`te-ime-ibus` 與 `te-ime-fcitx5`，各約 7 MB。
- `apt` 只接受 OpenPGP 簽章，更新索引用的 Ed25519 金鑰不能直接拿來用。

## 決策

維護者 2026-12-25 同意以下做法。

1. **放在 GitHub Releases，不另外架站**。索引放在固定的 pre-release `apt`，做法和開發版的 `dev` 相同。`.deb` 不複製，索引直接指向各版本原本的檔案：

   ```text
   releases/download/apt/InRelease                         簽章過的索引
   releases/download/apt/Packages、Packages.gz             套件清單
   releases/download/apt/te-ime.sources                    使用者下載的設定檔
   releases/download/v0.1.0-beta.13/te-ime-ibus_….deb      原本就有的安裝檔
   ```

2. **使用者自己加入套件庫**，`.deb` 不會自動加。設定檔裡已經有公鑰，只要一個檔案：

   ```sh
   sudo wget -O /etc/apt/sources.list.d/te-ime.sources https://github.com/Twcat0503/te.ime/releases/download/apt/te-ime.sources
   sudo apt update
   sudo apt install te-ime-ibus      # 或 te-ime-fcitx5
   ```

   用 `wget` 是因為 Ubuntu 預設就有，`curl` 要另外安裝。之後由系統的「軟體更新」升級。不想用的人照舊下載 `.deb`。
3. **另外產生一組 OpenPGP 金鑰（Ed25519），主要與備用各一把**，由維護者產生。私鑰放在現有的 environment `update-signing`，和更新索引在同一個 job 簽章，所以每次發佈仍然只要核准一次。設定檔同時放兩把公鑰：主要金鑰外洩時改用備用金鑰簽章，更新不會中斷。已經加入的裝置要重新下載設定檔，才會停止信任外洩的金鑰。
4. **只有發行版**，沒有開發版。索引保留最新 5 版，和更新索引一致。暫停某一版時，更新索引把它標成暫停，套件庫的索引則拿掉它再重新簽章；已經安裝的不會自動降版。
5. **設定視窗照舊只通知**。通知和下載頁的文字不變，設定說明加上套件庫的用法，以及想在夜間自動安裝的人要加的一行 `unattended-upgrades` 設定：

   ```text
   Unattended-Upgrade::Allowed-Origins { "te.ime:apt"; };
   ```

## 考慮過的選項

| 選項 | 優點 | 缺點 |
| --- | --- | --- |
| **GitHub Releases（採用）** | 不用新的服務或 repo；`.deb` 只有一份 | 換索引的幾秒鐘內，`apt update` 可能顯示 `Hash Sum mismatch`，再執行一次就好 |
| GitHub Pages | 一次換掉整個套件庫，沒有上面的空窗 | `.deb` 要另外複製一份，每版約 15 MB；網站的上限是 1 GB；要多維護一個 repo 或分支 |
| Launchpad PPA | Ubuntu 使用者熟悉，加入只要一行指令 | 要在 Launchpad 上從原始碼建置，沒有專案固定的 Rust 版本，也不能連網下載 crate |
| 維持現狀 | 不用做事，也沒有新的金鑰 | 每次更新都要自己下載 |

`.deb` 自動加入套件庫（Chrome、VS Code 的做法）沒有採用：使用者只是安裝輸入法，不該順便替系統多信任一把金鑰。

## 後果

- **多一把重要的私鑰**：能用它的人可以讓使用者以 root 權限安裝假的套件，保管方式要和更新索引的金鑰相同。
- 第一次加入時靠 HTTPS 信任 GitHub 上的設定檔，和現在下載 `.deb` 相同；之後的更新由簽章保護，比現在好。
- 固定的 `apt` release 會出現在發佈頁，要標成 pre-release 並寫明用途。
- 維護者要做的：產生兩把金鑰、離線保存備用金鑰、把主要金鑰存成 `update-signing` 的 secret。

## 查證（2026-12-25）

在容器裡（Ubuntu 24.04、apt 2.8.4），以一次性的測試金鑰、本機的網頁伺服器與公開的 beta.11、beta.12 `.deb` 試過：

| 項目 | 結果 |
| --- | --- |
| 從套件庫安裝 beta.11，加入 beta.12 後升級 | 成功（**已驗證**，兩個套件） |
| `unattended-upgrades` 自動升級 | 加上決策 5 的設定後會升級，沒有加就不會（**已驗證**） |
| 索引在簽章後被改過 | 拒絕，`Hash Sum mismatch`（**已驗證**） |
| 用不在設定檔裡的金鑰簽章 | 拒絕（**已驗證**） |
| 一個設定檔放兩把公鑰，分別用主要與備用金鑰簽章 | 都接受（**已驗證**） |
| `apt` 請求的路徑（`apt/InRelease`）符合 GitHub Releases 的網址，也會跟著轉址 | 相符（**已驗證**）；真的放上去之後的下載**未驗證** |
| Ubuntu 桌面的「軟體更新」視窗 | **未驗證** |
