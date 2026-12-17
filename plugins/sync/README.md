# te-sync：te.ime 的跨裝置同步外掛

在你的多台裝置之間同步 te.ime 的設定（`settings.ini`）、自訂詞（`user-phrases.txt`、`user-english.txt`）與記住的詞（中文與英文學習詞、就地遺忘墓碑，以及「清除記住的詞」）。設計見 [ADR-0028](../../docs/adr/0028-sync-plugin.md)。

- **端對端加密**：資料離開裝置前，以你設定的同步密碼（Argon2id 導出金鑰、XChaCha20-Poly1305）加密。雲端硬碟或 hub 只看得到密文與隨機的裝置 ID。
- **不需要 te.ime 的伺服器或帳號**：經由你自己的雲端硬碟資料夾，或你自己架設的 hub。
- **輸入法本身不連網**：te-sync 是另外執行的程式，只讀寫 te.ime 資料夾裡的檔案。
- 每台裝置的 `disabled_plugins` 不會被同步（外掛是每台各自安裝的）。

> 狀態：命令列版，還沒有放進安裝檔。已在 Windows 與 macOS 以本機資料夾及自建 hub（含系統 `curl` 路徑）跑過命令列端對端測試；實際的雲端硬碟同步、部署後的 Cloudflare Worker、Linux 命令列與執行中 te.ime 即時套用仍未驗證。自訂注音鍵位檔（`keymaps/`）目前不在同步範圍內。

## 安裝

從原始碼建置（需要 Rust，見 [CONTRIBUTING](../../CONTRIBUTING.md)）：

```sh
cargo build --release -p te-sync
```

把 `target/release/te-sync`（Windows 是 `te-sync.exe`）放在任何地方都能用。想讓 te.ime 的設定視窗列出它、可以開關，就把這個資料夾的 `plugin.ini` 和執行檔一起放進 te.ime 資料夾的 `plugins/sync/`（Windows 版要把 `plugin.ini` 的 `program` 改成 `te-sync.exe`）。

## 用雲端硬碟資料夾同步

在每台裝置上，對同一個會自動同步的資料夾（OneDrive、iCloud Drive、Dropbox、Google Drive、Syncthing、NAS 分享）執行：

```sh
te-sync setup folder "<雲端硬碟裡的一個空資料夾>"
```

第一台裝置會建立同步群組，要你輸入兩次同步密碼（至少 8 個字）；之後的裝置輸入同一個密碼加入。加入的裝置會先採用群組裡的設定與自訂詞，記住的詞則兩邊合併。

之後：

```sh
te-sync now            # 同步一次
te-sync watch          # 每 5 分鐘同步一次（--every 秒數，最少 30）
te-sync status         # 看這台裝置的同步設定
```

想開機就同步，可以把 `te-sync watch` 加進登入時執行的項目（Windows 的工作排程器、macOS 的登入項目、Linux 的 systemd user service）。

## 用自己架設的 hub 同步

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

- 暫時停止：在 te.ime 的設定視窗取消勾選「跨裝置同步」，或在設定檔寫 `disabled_plugins = sync`。`now` 會拒絕執行，`watch` 會暫停。
- 這台裝置退出：`te-sync forget` 刪除這台裝置的同步設定（含金鑰）。te.ime 資料夾裡的資料不受影響。
- 忘了同步密碼：無法找回。在每台裝置執行 `te-sync forget`，刪除同步資料夾或 hub 上的資料，再重新 `setup`。

## 檔案

| 位置 | 內容 |
| --- | --- |
| 同步資料夾或 hub 的 `group.txt` | 金鑰的鹽與成本（不是祕密） |
| 同步資料夾或 hub 的 `<裝置 ID>.tesync` | 每台裝置加密後的快照 |
| 這台裝置的 `sync.ini` | 裝置 ID、後端、**同步金鑰**；在 Windows 的 `%LOCALAPPDATA%\te.ime\sync`、macOS 的 `~/Library/Application Support/te.ime-sync`、Linux 的 `~/.local/state/te.ime/sync`。不要分享或放進同步資料夾 |
| hub 資料夾的 `secret.txt` | hub 密鑰 |
