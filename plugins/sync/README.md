# te-sync：te.ime 的跨裝置同步外掛

在你的多台裝置之間同步 te.ime 的設定（`settings.ini`）、自訂鍵位（`keymaps/*.ini`）、自訂詞（`user-phrases.txt`、`user-english.txt`）與記住的詞（中文與英文的詞、就地遺忘墓碑，以及「清除記住的詞」）。設計見 [ADR-0028](../../docs/adr/0028-sync-plugin.md)。

- **端對端加密**：資料離開裝置前，以你設定的同步密碼（Argon2id 導出金鑰、XChaCha20-Poly1305）加密。雲端硬碟或 hub 只看得到密文與隨機的裝置 ID。
- **OS 安全憑證庫保護**：導出的群組金鑰與 hub 密鑰優先存入作業系統憑證機制（Windows DPAPI、macOS Keychain、Linux Secret Service）；無桌面鑰匙圈的環境自動退回僅限本人可讀（`0600`）的 `sync.ini`，舊版明文 `sync.ini` 在下次同步或存檔時自動升級。
- **不需要 te.ime 的伺服器或帳號**：經由你自己的雲端硬碟資料夾，或你自己架設的 hub。
- **輸入法本身不連網**：te-sync 是另外執行的程式，只讀寫 te.ime 資料夾裡的檔案；Windows 寫入檔案後會補上 AppContainer 讀取權限，確保 Store 應用程式也能讀取。
- 每台裝置的 `disabled_plugins` 不會被同步（外掛是每台各自安裝的）。
- 預設亦保留各自裝置的顯示與按鍵風格欄位（`font_scale`、`preset`、`punctuation_preset`），並可在設定視窗或 `te-sync config set` 選擇同步內容與不同步的設定欄位。

> 狀態：命令列版已透過標準外掛 `.zip` 封裝腳本納入發佈流程（與主程式安裝檔分離，[ADR-0043](../../docs/adr/0043-plugin-distribution-and-management.md) Phase 1），並已在 Windows Win32、Linux GTK 4 與 macOS SwiftUI 設定視窗「外掛」分頁整合「設定同步…」對話框。已在 Windows／Linux 容器通過單元／整合測試與解壓 CLI 端對端驗證；2026-12-22 在 Windows 與 macOS 的設定視窗實際操作過，兩台裝置經自架 hub（VPN 連線）互傳過自訂詞，兩邊的背景同步都自動執行。Linux Secret Service 與 Linux 桌面的操作、重新登入後的背景同步、實際雲端硬碟、部署後的 Cloudflare Worker 仍待實機驗證。

## 安裝

### 方式一：從 Release 下載標準外掛 `.zip`（建議）

從 GitHub Release 下載對應平台的 `te-plugin-sync-<版本>-<平台>.zip`（`windows-x64`、`linux-x64`、`macos-arm64`），解壓後在 te.ime 設定視窗的「外掛」分頁點擊「從資料夾安裝…」，選擇解壓後的 `sync/` 資料夾即可完成安裝（Windows 封裝已預先寫入 `program = te-sync.exe`）。

### 方式二：從原始碼建置

需要 Rust（見 [CONTRIBUTING](../../CONTRIBUTING.md)）：

```sh
cargo build --release -p te-sync
```

或使用外掛封裝腳本建出可分發的 `.zip`：

```sh
uv run scripts/package-plugins.py sync --target windows-x64
```

把 `target/release/te-sync`（Windows 是 `te-sync.exe`）放在任何地方都能用。想讓 te.ime 的設定視窗列出它、可以啟用或停用，就把這個資料夾的 `plugin.ini` 和執行檔一起放進 te.ime 資料夾的 `plugins/sync/`（Windows 版要把 `plugin.ini` 的 `program` 改成 `te-sync.exe`）。

### 在 te.ime 設定視窗管理（推薦）

安裝 `sync` 外掛後，開啟 te.ime 設定視窗切到「外掛」分頁，在「跨裝置同步」那一列按**「設定同步…」**即可使用圖形介面完成建立／加入群組、立即同步、選擇同步內容、選擇不同步的設定欄位與啟用自動同步（Windows、macOS 與 Linux 皆由各自的設定視窗透過子行程呼叫 `te-sync --json` 與 `--stdin-secrets`，輸入法本體維持零連網）。

### 選擇性同步與只保留本機的設定欄位

透過 `te-sync config show` / `te-sync config set`（或設定視窗的核取方塊）可細部控制：

- **四大同步項目開關**（設定視窗的「同步內容」）：`--settings`（`settings.ini`）、`--keymaps`（自訂鍵位）、`--custom-words`（自訂詞）、`--learned`（記住的詞）。關閉某類別時會跳過拉取且不上傳，**不會刪除遠端他裝置已有的資料**。
- **本機保留欄位（`--local-settings`，設定視窗的「不同步」）**：預設為 `font_scale,preset,punctuation_preset`（另外 `disabled_plugins` 永遠只保留在本機）。拉取遠端 `settings.ini` 時會保留這些欄位在本機的設定值，修改這些欄位也不會觸發版本遞增或上傳。可用逗號分隔鍵名設定或傳 `--local-settings none` 全數同步：

```sh
te-sync config show [--json]
te-sync config set --settings on --keymaps on --custom-words on --learned on --local-settings font_scale,preset,punctuation_preset [--json]
```

## 用雲端硬碟資料夾同步

在每台裝置上，對同一個會自動同步的資料夾（OneDrive、iCloud Drive、Dropbox、Google Drive、Syncthing、NAS 分享）執行：

```sh
te-sync setup folder "<雲端硬碟裡的一個空資料夾>" [--stdin-secrets] [--json]
te-sync group-exists folder "<資料夾>" [--json]
```

第一台裝置會建立同步群組，要你輸入兩次同步密碼；之後的裝置輸入同一個密碼加入。加入的裝置以群組裡的設定與自訂鍵位為準；自訂詞與記住的詞則兩邊合併（自訂詞無法合併時，這台原本的檔案留成 `user-phrases.txt.bak` 或 `user-english.txt.bak`）。

這台裝置已經設定過同步時，`setup`（資料夾與 hub 都一樣）不會做任何變更，只會顯示目前同步到哪裡。要換成新的資料夾、hub 或密碼，加上 `--replace`：原本的設定與金鑰會被取代、無法復原，裝置 ID 與選擇的同步項目會保留（原本的設定讀不出來時，會換新的裝置 ID，同步項目回到預設）。

之後：

```sh
te-sync now [--json]            # 同步一次
te-sync watch                   # 前景持續同步（預設每 300 秒，--every 秒數，最少 30）
te-sync status [--json]         # 看這台裝置的同步設定、項目開關、金鑰保存方式與排程狀態
te-sync --version               # 顯示版本號
```

自動化腳本或 GUI 呼叫可使用 `--stdin-secrets`（`folder` 讀 1 行端對端密碼；`hub setup` 讀 2 行 `<hub 密鑰>\n<端對端密碼>`；`group-exists hub` 讀 1 行 `<hub 密鑰>`）搭配 `--json`。

### 登入後背景自動同步（`autostart`）

可由 `te-sync` 直接設定作業系統原生排程（Windows 工作排程以 `conhost.exe --headless` 靜默執行、macOS LaunchAgent、Linux systemd `--user` timer）。啟用時先同步一次，之後每隔設定的間隔同步，重新登入後照樣執行：

```sh
te-sync autostart enable [--every 300]
te-sync autostart status [--json]
te-sync autostart disable
```

## 用自己架設的 hub 同步

一步一步的說明（防火牆、開機自動啟動、Docker、從外面連線、連不上時）見[架設同步用的 hub](../../docs/sync-hub.md)；這裡只列指令。

**在一台常開的電腦或 NAS 上**：

```sh
te-sync hub serve --listen 0.0.0.0:7651
```

第一次執行會產生 hub 密鑰並顯示一次（之後用 `te-sync hub secret` 查看）。預設只聽 `127.0.0.1`；要讓其他裝置連進來就指定 `--listen`。`http://` 只接受私有位址（區網、Tailscale 等 VPN 的 100.64.0.0/10、loopback），公開網路上請放在 HTTPS 的反向代理後面，或改用 Cloudflare Worker。

**在每台裝置上**：

```sh
te-sync setup hub http://192.168.1.10:7651
```

先輸入 hub 密鑰，再輸入同步密碼。`https://` 的 hub 經由系統的 `curl` 連線（Windows 10 以後與 macOS 內建；Ubuntu 請安裝 `curl`），密鑰從 stdin 交給 curl，不會出現在命令列。

**部署到自己的 Cloudflare 帳號**：見 [`worker/README.md`](worker/README.md)。

## 停止同步

- 暫時停止：在 te.ime 設定視窗的「外掛」分頁停用「跨裝置同步」，或在設定檔寫 `disabled_plugins = sync`。`now` 會拒絕執行，`watch` 會暫停。
- 停用背景排程：`te-sync autostart disable`。
- 這台裝置退出：在設定視窗按「停止同步…」，或執行 `te-sync forget`，刪除這台裝置的同步設定並清理作業系統憑證庫中的金鑰。te.ime 資料夾裡的資料不受影響。這台裝置上傳過的檔案會留在共用資料夾或 hub 上，重新設定時會換新的裝置 ID，舊檔案的清法見[清掉不用的裝置](../../docs/sync-hub.md#清掉不用的裝置)。
- 忘了同步密碼：無法找回。在每台裝置執行 `te-sync forget`，刪除同步資料夾或 hub 上的資料，再重新 `setup`。

## 檔案

| 位置 | 內容 |
| --- | --- |
| 同步資料夾或 hub 的 `group.txt` | 金鑰的鹽與成本（不是祕密） |
| 同步資料夾或 hub 的 `<裝置 ID>.tesync` | 每台裝置加密後的快照 |
| 這台裝置的 `sync.ini` | 裝置 ID、後端、檔案版本與雜湊（金鑰優先改由 OS 憑證庫或 DPAPI 保護）；在 Windows 的 `%LOCALAPPDATA%\te.ime\sync`、macOS 的 `~/Library/Application Support/te.ime-sync`、Linux 的 `~/.local/state/te.ime/sync`。不要分享或放進同步資料夾 |
| hub 資料夾的 `secret.txt` | hub 密鑰 |
