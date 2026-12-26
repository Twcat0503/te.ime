# 架設同步用的 hub

hub 是一個小程式，替你的裝置轉交 te.ime 的同步資料。資料離開裝置前已經用同步密碼加密，hub 看不到內容，也不需要帳號。這一頁說明怎麼選、怎麼架設，以及連不上時怎麼辦；同步視窗的每個欄位見 [te.ime 設定](settings.md#跨裝置同步)。

## 先選一種

| 方式 | 適合 | 需要 |
| --- | --- | --- |
| 共用資料夾 | 已經在用 OneDrive、iCloud Drive、Dropbox、Syncthing 或 NAS 分享 | 每台裝置都有同一個會自動同步的資料夾。**不用架 hub**，在同步視窗選「共用資料夾」就好 |
| 自己的電腦或 NAS | 裝置都在同一個區網，或都裝了 Tailscale 之類的 VPN | 一台常開的電腦或 NAS |
| Cloudflare Worker | 裝置在不同的網路，又沒有常開的電腦 | Cloudflare 帳號與 Node.js，做法見 [Worker 的說明](../plugins/sync/worker/README.md) |

不確定時選共用資料夾，步驟最少。下面從「自己的電腦或 NAS」開始。

會用到兩組不同的密碼，不要混在一起：

- **hub 密鑰**：hub 第一次啟動時自動產生，用來證明裝置可以使用這個 hub。
- **同步密碼**：你自己訂，至少 8 個字，用來加密資料。忘了無法找回，也不要存在 hub 上。

## 1. 準備 te-sync

hub 和同步外掛是同一個程式 `te-sync`。在要當 hub 的電腦上：

- 那台電腦有裝 te.ime：在設定視窗的「外掛」分頁安裝「跨裝置同步」，程式就在下表的位置。
- 沒有裝 te.ime：從 [Releases](https://github.com/Twcat0503/te.ime/releases) 下載 `te-plugin-sync-<版本>-<平台>.zip` 解壓縮，用裡面的 `sync` 資料夾。

| 平台 | 外掛安裝後的位置 |
| --- | --- |
| Windows | `%APPDATA%\te.ime\plugins\sync\te-sync.exe` |
| macOS | `~/Library/Application Support/te.ime/plugins/sync/te-sync` |
| Linux | `~/.config/te.ime/plugins/sync/te-sync` |

發佈檔只有 Windows x64、macOS arm64（Apple 晶片）與 Linux x64；其他平台要[從原始碼建置](../plugins/sync/README.md#方式二從原始碼建置)。

## 2. 啟動 hub

**Windows**（PowerShell）：

```powershell
& "$env:APPDATA\te.ime\plugins\sync\te-sync.exe" hub serve --listen 0.0.0.0:7651
```

**macOS**（終端機）：

```sh
"$HOME/Library/Application Support/te.ime/plugins/sync/te-sync" hub serve --listen 0.0.0.0:7651
```

**Linux**：

```sh
~/.config/te.ime/plugins/sync/te-sync hub serve --listen 0.0.0.0:7651
```

`--listen 0.0.0.0:7651` 讓其他裝置連得到；不加的話只有這台電腦自己連得到。啟動後會看到：

```text
hub 在 0.0.0.0:7651 等待連線，資料在 …
其他裝置的 hub 網址：http://192.168.1.10:7651
已建立 hub 密鑰（只顯示這一次，之後用 te-sync hub secret 查看）：
（48 個字的密鑰）
```

第二行是其他裝置要填的網址，依你的網路而不同；電腦同時有 VPN 或多張網路卡時，選其他裝置連得到的那個位址（Windows 用 `ipconfig` 查，macOS 與 Linux 用 `ifconfig` 或 `ip addr`）。v0.1.0-beta.9 與更早的版本沒有第二行，要自己查位址。

裝置都用 VPN 連線時，可以把 `0.0.0.0` 換成這台電腦的 VPN 位址（例如 `--listen 100.101.102.103:7651`），這樣只有 VPN 裡的裝置連得到，區網連不到。

先保持這個視窗開著，按 Ctrl＋C 會停止 hub。建議在路由器把這台電腦的 IP 位址固定，位址變了，其他裝置就連不上。

### 用 Docker（NAS 或 Linux 伺服器）

Linux 版在 Ubuntu 24.04 上建置，較舊的系統（包括多數 NAS）可能無法直接執行，用容器比較省事。只有 x64 的機器可以用。把 `te-sync` 放在目前的資料夾，然後：

```sh
chmod +x te-sync
docker run -d --init --name te-sync-hub --restart unless-stopped \
  -p 7651:7651 -v te-sync-hub:/data \
  -v "$PWD/te-sync:/usr/local/bin/te-sync:ro" \
  ubuntu:24.04 te-sync hub serve --listen 0.0.0.0:7651 --data /data
docker exec te-sync-hub te-sync hub secret --data /data
```

最後一行顯示 hub 密鑰。`docker logs` 顯示的網址是容器內部的位址，其他裝置要填 NAS 自己的 IP 位址。用這個方式就不必做下面的「開機自動啟動」。

## 3. 取得 hub 密鑰

忘了抄下來時，在 hub 那台用同一個帳號再查一次：

```powershell
& "$env:APPDATA\te.ime\plugins\sync\te-sync.exe" hub secret
```

macOS 與 Linux 是同一個程式路徑加上 `hub secret`。啟動時用過 `--data <資料夾>` 的話，這裡也要加。

想換密鑰：停止 hub，刪除 hub 資料夾裡的 `secret.txt`，再啟動就會產生新的。每台裝置都要先「停止同步…」，再用新密鑰重新設定。hub 資料夾的位置在啟動時顯示的第一行。

## 4. 開防火牆

**Windows**：第一次啟動時會跳出「Windows 安全性」視窗，勾選「私人網路」再按允許。沒有跳出，或之前按了取消，就用系統管理員身分開 PowerShell 執行：

```powershell
New-NetFirewallRule -DisplayName "te-sync hub" -Direction Inbound -Protocol TCP -LocalPort 7651 -RemoteAddress LocalSubnet -Profile Private -Action Allow
```

這條規則只允許同一個區網的裝置，而且這個網路要設成「私人網路」。之前按過取消的話，Windows 會留下封鎖 `te-sync.exe` 的規則，而封鎖優先於允許：到「具有進階安全性的 Windows Defender 防火牆 → 輸入規則」刪掉它。經 Tailscale 連線時，把 `LocalSubnet` 換成 `100.64.0.0/10`，並拿掉 `-Profile Private`。

**macOS**：防火牆開啟時會問是否允許 `te-sync` 接受連線，選「允許」。

**Linux**：有開 ufw 時，把網段換成你自己的：

```sh
sudo ufw allow from 192.168.1.0/24 to any port 7651 proto tcp
```

不要在路由器把 7651 轉送到網際網路。hub 本身沒有 HTTPS，要從外面連請看[從外面連線](#從外面連線)。

## 5. 確認連得到

在**另一台**裝置的瀏覽器開啟 `http://<hub 的 IP 位址>:7651/v1/health`，看到 `ok`（或下載到內容是 `ok` 的檔案）就通了。這一步過不了，先看[連不上時](#連不上時)，不用急著填同步視窗。

## 6. 在每台裝置設定同步

1. 開啟 te.ime 設定視窗的「外掛」分頁，在「跨裝置同步」按「設定同步…」。
2. 「同步方式」選「自架 hub」。
3. 「hub 網址」填啟動時顯示的網址，例如 `http://192.168.1.10:7651`，要包含 `http://` 與埠號，後面不要加 `/v1`。
4. 「hub 密鑰」貼上步驟 3 的密鑰。
5. 「同步密碼」自己訂一組。**第一台**裝置要在「確認密碼」再輸入一次；之後的裝置填同一組同步密碼，「確認密碼」留空。
6. 按「開始同步」，再到「自動同步」勾「啟用」並按「套用」。

當 hub 的那台電腦也要同步的話，照同樣的步驟做，網址可以填 `http://127.0.0.1:7651`。hub 只聽 VPN 位址時，這台也要填 VPN 位址。

第二台裝置加入後，結果會寫「已同步（其他 1 台裝置）」。之後的變更不會馬上出現在另一台：這台先在自己的「自動同步」時間上傳，另一台再在它的時間下載。急著看結果時，先在改過的那台按「立即同步」，再到另一台按一次。

### 清掉不用的裝置

按「停止同步…」再重新設定，這台裝置會換一個新的裝置 ID，舊的檔案仍留在 hub 上，「其他 N 台裝置」會多算一台；不再使用的裝置也一樣。要清掉的話：

1. 在每台還在用的裝置執行 `te-sync status`（程式位置見[步驟 1](#1-準備-te-sync)），記下「裝置：」後面的 ID。
2. 在 hub 資料夾的 `items` 裡，把檔名不在這些 ID 裡的 `<裝置 ID>.tesync` 移到別的地方。不要動 `group.txt`，它是整個同步群組的設定。
3. 每台裝置各同步一次，確認都正常再刪掉移走的檔案。

## 開機自動啟動

先確認前面的步驟都能用，再設定自動啟動，然後關掉手動執行的那個 hub。同一個埠只能有一個 hub。

更新或移除同步外掛之前要先停止 hub，否則 Windows 不能取代正在執行的 `te-sync.exe`。

### Windows

用一般的 PowerShell（不需要系統管理員）建立一個登入時執行的排程：

```powershell
$exe = "$env:APPDATA\te.ime\plugins\sync\te-sync.exe"
$action = New-ScheduledTaskAction -Execute "conhost.exe" -Argument "--headless `"$exe`" hub serve --listen 0.0.0.0:7651"
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit 0
Register-ScheduledTask -TaskName "te-sync hub" -Action $action -Trigger $trigger -Settings $settings
Start-ScheduledTask -TaskName "te-sync hub"
```

登入之後才會啟動，電腦睡眠時其他裝置連不到。要移除：

```powershell
Stop-ScheduledTask -TaskName "te-sync hub"
Unregister-ScheduledTask -TaskName "te-sync hub"
```

### macOS

把下面的內容存成 `~/Library/LaunchAgents/te-sync-hub.plist`，兩個 `你的帳號` 換成實際的名稱：

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>te-sync-hub</string>
  <key>ProgramArguments</key>
  <array>
    <string>/Users/你的帳號/Library/Application Support/te.ime/plugins/sync/te-sync</string>
    <string>hub</string><string>serve</string>
    <string>--listen</string><string>0.0.0.0:7651</string>
  </array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
</dict>
</plist>
```

```sh
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/te-sync-hub.plist
```

要移除：`launchctl bootout gui/$(id -u)/te-sync-hub`，再刪掉這個檔案。

### Linux

把下面的內容存成 `~/.config/systemd/user/te-sync-hub.service`：

```ini
[Unit]
Description=te-sync hub

[Service]
ExecStart=%h/.config/te.ime/plugins/sync/te-sync hub serve --listen 0.0.0.0:7651
Restart=on-failure

[Install]
WantedBy=default.target
```

```sh
systemctl --user daemon-reload
systemctl --user enable --now te-sync-hub
loginctl enable-linger "$USER"    # 不登入也執行
```

hub 第一次啟動時會把新的密鑰顯示在輸出，用 systemd 執行就會留在系統紀錄（journal）裡。還沒手動啟動過 hub 的話，先執行下面這行建立密鑰，再啟用服務：

```sh
~/.config/te.ime/plugins/sync/te-sync hub secret > /dev/null
```

`--listen` 填 VPN 位址時，開機後 VPN 還沒連上，hub 會因為位址不存在而結束，連續失敗幾次之後 systemd 就不再重試。在 `[Unit]` 加上 `StartLimitIntervalSec=0`，在 `[Service]` 加上 `RestartSec=10`，它就會每 10 秒再試一次。用 `0.0.0.0` 不需要加。

要移除：`systemctl --user disable --now te-sync-hub`，再刪掉這個檔案。

## 從外面連線

`http://` 只接受自己網路裡的位址：區網（`10.x`、`172.16`–`172.31`、`192.168.x`）、Tailscale 等 VPN 的 `100.64`–`100.127`、IPv6 的本地位址，以及這台電腦自己。其他位址一律要用 `https://`，否則密鑰會在網路上明文傳送。

- **Tailscale**（最簡單）：hub 與每台裝置都加入同一個 Tailscale 網路，網址填 hub 的 Tailscale 位址，例如 `http://100.101.102.103:7651`。連線由 Tailscale 加密。
- **HTTPS 反向代理**：你有網域時，讓 hub 只聽本機（啟動時不加 `--listen`），前面放一個處理 HTTPS 的代理。以 [Caddy](https://caddyserver.com/docs/quick-starts/reverse-proxy) 為例，`Caddyfile` 是：

  ```text
  hub.example.com {
      reverse_proxy 127.0.0.1:7651
  }
  ```

  網址填 `https://hub.example.com`。憑證要是系統信任的，自簽憑證不行。用 nginx 時把 `client_max_body_size` 設成 `16m`，預設的 1 MB 可能不夠。
- **Cloudflare Worker**：不用自己的電腦，見 [Worker 的說明](../plugins/sync/worker/README.md)。

`https://` 連線由系統的 `curl` 處理。Windows 與 macOS 內建；Ubuntu 沒有的話執行 `sudo apt install curl`。

## 連不上時

| 訊息 | 怎麼辦 |
| --- | --- |
| 網址要以 https:// 或 http:// 開頭 | 網址補上 `http://`，例如 `http://192.168.1.10:7651` |
| 0.0.0.0 不是可以連線的位址 | `0.0.0.0` 是 hub 的監聽設定。改填 hub 那台的 IP 位址 |
| 找不到「…」：請檢查 hub 網址 | 名稱打錯，或這個網路查不到那個名稱。改填 IP 位址試試 |
| 無法連線到 hub：請確認 hub 已啟動… | 那台電腦連得到，但那個埠沒有 hub。確認 hub 正在執行、啟動時有加 `--listen 0.0.0.0:7651`，網址有寫 `:7651` |
| 無法連線到 hub：對方沒有回應… | 多半是防火牆（[步驟 4](#4-開防火牆)）、IP 位址變了、電腦在睡眠，或兩台不在同一個網路。訪客 Wi-Fi 常會擋住裝置互連 |
| 無法連線到 hub：…區域網路（macOS） | 到「系統設定 → 隱私權與安全性 → 區域網路」允許 te.ime 與 te-sync |
| http:// 只能連到自己網路裡的 hub | 網址是公開位址。改用 Tailscale 或 `https://`（[從外面連線](#從外面連線)） |
| 無法建立 HTTPS 連線 | hub 本身只有 `http://`。在區網裡把 `https://` 改成 `http://`，或架設反向代理 |
| hub 的 HTTPS 憑證無法驗證 | 憑證過期、名稱和網址不同，或是自簽憑證 |
| 這個網址不是 te-sync hub | 連到了別的服務，例如路由器或 NAS 的管理頁面。檢查埠號，網址後面不要加 `/v1` |
| hub 密鑰格式不正確 | 沒有複製完整，或中間有空白。重新複製步驟 3 的密鑰 |
| hub 拒絕了密鑰 | 密鑰和 hub 上的不同。在 hub 那台重新查一次；同一台電腦換了帳號或 `--data`，密鑰也不同 |
| hub 回應 502、503、504 | 反向代理找不到 hub。確認 hub 正在執行，代理指到正確的埠 |
| 同步密碼不正確 | 群組已經存在，密碼和第一台裝置設定的不同 |
| 同步群組不見了或已重新建立 | hub 的資料被刪除或換了資料夾。每台裝置按「停止同步…」，再重新設定 |
| 沒有錯誤，但其他裝置一直沒有更新 | 在每台裝置執行 `te-sync status`（程式位置見[步驟 1](#1-準備-te-sync)）。顯示「這台裝置還沒設定同步」就照[步驟 6](#6-在每台裝置設定同步) 重新設定。v0.1.0-beta.13 之後的版本，在設定視窗的「外掛」分頁也看得到（「尚未設定」）；「自動同步」顯示已啟用、排程顯示執行成功，都不代表有設定同步 |
| …已經有程式在用：hub 可能已經在執行 | hub 已經在背景執行，或別的程式用了 7651。改用 `--listen 0.0.0.0:7652` 之類的埠，網址也要跟著改 |

v0.1.0-beta.9 與更早的同步外掛，訊息的文字不同，原因一樣。

忘了同步密碼、想完全重來：每台裝置按「停止同步…」，停止 hub，刪除 hub 資料夾裡的 `items`，再啟動 hub 並重新設定。te.ime 裡的設定和詞不受影響。

## 測試到哪裡

| 項目 | 狀態 |
| --- | --- |
| Windows 上啟動 hub、查密鑰、`/v1/health`、在背景執行（`conhost --headless`） | 已驗證（2026-12-22） |
| 用 Docker 啟動、查密鑰，從另一個容器連線 | 已驗證（2026-12-22，Windows 上的 Docker）；NAS 未驗證 |
| 上面的錯誤訊息 | 已驗證（2026-12-22，Windows），macOS 的區域網路權限除外 |
| Windows 與 Mac 兩台實際的裝置經 VPN 連到 Linux 上的 hub：加入群組、自動同步、新增與刪除自訂詞 | 已驗證（2026-12-22） |
| Linux 以 systemd 使用者服務執行、被強制結束後自動重新啟動、只聽 VPN 的位址 | 已驗證（2026-12-22，服務檔的內容和上面的範例不完全相同） |
| Linux 的 systemd 服務連續執行 3 天多，經 VPN 仍連得到 | 已驗證（2026-12-26） |
| 經區網位址連線、macOS 的區域網路權限、Windows 與 Linux 的防火牆規則 | 未驗證 |
| 三個平台在電腦重新開機後自動啟動 hub，以及上面的範例原文 | 未驗證 |
| Tailscale、反向代理、部署後的 Cloudflare Worker | 未驗證 |

照著做卻不行的話，請到 [GitHub Issues](https://github.com/Twcat0503/te.ime/issues) 回報，不要貼上密鑰或同步密碼。
