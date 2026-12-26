# ADR-0028: 跨裝置同步外掛 te-sync：快照、合併、加密與傳輸

- 狀態：已接受
- 日期：2026-12-11
- 範圍：core
- 取代：—

## 背景

[ADR-0024](0024-extensions-and-sync.md) 決策 6 定了同步外掛的方向：獨立程式、兩類後端（使用者自建的 hub、使用者自己的雲端資料夾）、每台裝置寫一份快照、在本機合併、上傳前以使用者設定的同步密碼加密；「通訊協定、合併規則、加密演算法與依賴，在實作同步外掛時另寫 ADR」。[ADR-0025](0025-user-dictionary-and-learning.md) 決策 6 也把「學習詞的順序跨裝置要不要改成時間」留給這份 ADR。

維護者 2026-12-11 的選擇：

- 加密：使用者自訂的同步密碼，以 Argon2id 導出金鑰。
- HTTPS：交給系統的 `curl`，不在程式裡加 TLS 的依賴；密鑰只從 stdin 交給 curl，不出現在命令列；Ubuntu 的套件要依賴 curl。
- 介面：先做命令列 `te-sync`；這一輪 Windows 設定程式只列出外掛（開關、開啟資料夾，[ADR-0027](0027-plugin-descriptor-and-data-packs.md)）。

維護者 2026-12-15 接受。原本打算先在實際的雲端資料夾跑過一次再決定，接受時還沒跑（見「後果」）；te-sync 也還沒放進安裝檔。

## 決策

1. **程式**：`plugins/sync/` 的 Rust crate，產生 `te-sync` 執行檔，外掛 id 是 `sync`（`plugins/sync/plugin.ini`）。te.ime 本體從不啟動它。指令：
   - `te-sync setup folder <資料夾>`、`te-sync setup hub <網址>`：加入或建立同步群組，之後立即同步一次。這台裝置已經設定過時拒絕執行，加上 `--replace` 才取代（2026-12-22 補上，見「後果」）。
   - `te-sync now`：同步一次；`te-sync watch [--every 秒]`：每 300 秒同步一次（最少 30 秒）。
   - `te-sync status`、`te-sync forget`（刪除這台裝置的同步設定）。
   - `te-sync hub serve [--listen 位址:埠] [--data 資料夾]`、`te-sync hub secret`：自建 hub。
   - `--ime-dir`、`--state-dir` 改變 te.ime 資料夾與同步設定資料夾（測試與特殊安裝用）。

2. **同步的內容**：`settings.ini`、`user-phrases.txt`、學習詞與清除紀錄（[ADR-0026](0026-forgetting-and-the-shared-folder.md)）。不同步：外掛本身（每台裝置自己安裝）、`settings.ini` 裡的 `disabled_plugins`（每台裝置自己的，套用別台的設定時保留本機的值；否則在一台關掉同步，其他裝置就再也收不到打開的設定）、同步設定本身。

3. **群組與快照的存放**：同步資料夾或 hub 裡有：
   - `group.txt`：格式版本、Argon2id 的鹽（16 bytes）與成本、一段以群組金鑰加密的固定字串。都不是祕密，用來讓加入的裝置先知道密碼對不對；群組被刪掉或重新建立（鹽不同）時，舊的裝置停止同步、要求重新 setup。
   - `<裝置 ID>.tesync`：每台裝置只寫自己的那一份。裝置 ID 是隨機 8 bytes 的十六進位，不用電腦名稱。內容（不含時間）和上次上傳的相同、而且那份還在時不再上傳，雲端硬碟不必每一輪都同步一次沒變的檔案，hub 也省下寫入次數。
   - 資料夾後端先寫暫存檔再改名；不認得的檔案（雲端軟體的 `desktop.ini`、暫存檔）略過。讀不了的快照（密碼不同、格式較新、壞掉）略過、不清掉任何東西。

4. **加密**：
   - 同步密碼至少 8 個字，以 Argon2id（v1.3，預設 64 MiB、3 次、1 lane）導出 32 bytes 的金鑰；讀 `group.txt` 時成本有上限（1 GiB、16 次、8 lanes），群組檔不能讓裝置耗盡記憶體。
   - 每份資料以 XChaCha20-Poly1305 加密，nonce 是隨機 24 bytes。格式：`TESYNC1\0`、鹽、三個成本（u32 little-endian）、nonce、密文；標頭本身是 associated data，改動任何一個 byte 都會解不開。
   - 金鑰存在這台裝置的同步設定 `sync.ini`（Windows `%LOCALAPPDATA%\te.ime\sync`、macOS `~/Library/Application Support/te.ime-sync`、Linux `$XDG_STATE_HOME/te.ime/sync`；Unix 上權限 0600），所以 `now` 與 `watch` 不必再問密碼；它不在 te.ime 資料夾裡，不會被同步或被 Store app 讀到。
   - 隨機數取自作業系統（Windows `BCryptGenRandom`、其他平台 `/dev/urandom`），不加 `getrandom` 依賴。
   - hub 與雲端只看得到密文、裝置 ID、檔案大小與修改時間。

5. **快照內容**（加密前，UTF-8）：`te-sync snapshot 1`、裝置 ID、時間、清除紀錄（`cleared`，這台裝置清除到的順序），然後每個同步的檔案一段 `file <名稱> <版本> <作者> <長度或 ->` 加內容（`-` 表示刪除），學習詞一段（ADR-0025 的學習詞格式），最後是 `end`。大小上限照 te.ime 本體讀取的上限：`settings.ini` 64 KiB、`user-phrases.txt` 1 MiB、學習詞 8 MiB。不認得的檔案名稱略過，之後的版本可以加同步的檔案。

6. **合併**：
   - **檔案**：最後寫入者勝出，以（版本，作者的裝置 ID）比較。每一輪先比對內容的雜湊：上一輪之後在本機改過（包括刪除）就版本加一、作者是自己。建立群組的裝置，檔案從版本 1 開始；加入的裝置從 0 開始，所以加入時先拿群組的檔案，不會用新裝置的預設設定蓋掉別台的設定。寫入 te.ime 資料夾時先寫暫存檔再改名，te.ime 不會讀到一半的檔案。
     - （2026-12-23 補充）**自訂詞檔第一次遇到群組的檔案時合併**：`user-phrases.txt` 與 `user-english.txt` 原本也直接換成群組的，加入的裝置自己寫的詞會不見，而且沒有備份。改成把群組沒有的行接在後面，版本加一、作者是自己；兩台同時第一次寫入（版本相同）時也一樣。設定可以重設，自己寫的詞不行，所以只有這兩個檔案合併。無法合併時（不是 UTF-8，或合起來超過上限）用群組的，本機的先複製成 `.bak`；備份失敗就不寫入，這次同步回報錯誤。之後照舊最後寫入者勝出，詞才刪得掉。
     - 限制：停止同步後再加入同一個群組，也算第一次遇到，停止期間別台刪掉而這台還有的詞會加回群組。分辨不出是刪掉的還是新寫的，選擇不遺失資料。
   - **清除**：其他裝置的 `cleared` 比本機清除過的大時，先以那個值呼叫 `forget_learned`，再合併學習詞，已清除的詞不會從別台拿回來。
   - **學習詞**：比本機新（次數較大或順序較晚）而且順序大於本機清除紀錄的詞，由 `te_core::user_dict::import_learned` 附加到 `learned/journal-sync.txt`，就是一般的行程紀錄，執行中的 app 在下一次取得焦點時讀到。
   - **順序不改成時間**（回答 ADR-0025 決策 6）：沿用邏輯時鐘。讀到別台的詞時，本機的時鐘會跳到看過的最大值（Lamport 時鐘），定期同步的裝置時鐘會一起前進；核心照舊不讀系統時鐘。限制見「後果」。

7. **傳輸**：
   - **hub 的 API**：`GET /v1/health`（不需要密鑰）、`GET /v1/items`（一行一個名稱）、`GET` 與 `PUT /v1/items/<名稱>`；以 `Authorization: Bearer <密鑰>` 驗證，逐 byte 比較完整個密鑰（不因第一個不同就提早結束）。每個項目最多 16 MiB，最多 256 個項目。
   - **自建 hub**：`te-sync hub serve` 預設只聽 `127.0.0.1:7651`，第一次執行時產生 24 bytes 隨機密鑰（十六進位）存在資料資料夾的 `secret.txt`；最多同時 32 個連線，項目先寫暫存檔再改名。
   - **Cloudflare Worker**：`plugins/sync/worker/`，同一套 API，項目存在 KV（binding `HUB`），密鑰是 Worker 的 secret `HUB_SECRET`；部署到使用者自己的帳號。項目名稱另存在 `index` 這個 key，平常不呼叫 KV 的 list：免費方案每天只能 list 與寫入各 1,000 次（2026-12-11 查 Cloudflare 文件），讀取則有 100,000 次。兩台裝置同時寫索引而漏掉的名稱，由那台裝置下一次上傳補回。
   - **用戶端**：`https://` 一律交給系統的 `curl`：網址、含密鑰的 header 都寫成設定從 stdin 傳入（`curl --config -`），只允許 https；請求與回應的內容放在同步設定資料夾的暫存檔，用完刪除。`http://` 只能連到私有位址（loopback、10/8、172.16/12、192.168/16、100.64/10（Tailscale 等）、169.254/16、IPv6 的 loopback、fc00::/7、fe80::/10），以標準函式庫直接連線。網址不能帶帳號密碼或查詢字串，密鑰不放在網址裡。

8. **開關**：`settings.ini` 的 `disabled_plugins` 有 `sync` 時，`now` 拒絕執行，`watch` 暫停同步（ADR-0027 決策 2）。

9. **依賴**（只加在 te-sync，不進 `te-core` 與前端）：`argon2` 0.6.0 與 `chacha20poly1305` 0.11.0（RustCrypto，MIT OR Apache-2.0，關掉預設功能、只開 `alloc`），以及 Windows 上的 `windows` 0.101（已在 workspace 裡，用 `BCryptGenRandom` 與主控台的回顯開關）。不加 TLS、HTTP、`getrandom`、`rand` 的 crate。`cargo deny check` 通過（2026-12-11）。

## 考慮過的選項

- **程式裡做 TLS**（rustls 等）：依賴多、Windows 上要處理憑證存放區；Windows 10 1803 以後與 macOS 都內建 curl，Ubuntu 也幾乎都有。維護者選 curl。
- **hub 產生隨機金鑰、使用者複製到每台裝置**：不必記密碼，但要把一長串金鑰搬到每台裝置；維護者選自訂密碼加 Argon2id。
- **AES-256-GCM**：96-bit 的隨機 nonce 在大量加密時有碰撞風險，沒有硬體加速的 CPU 上也要小心實作；XChaCha20-Poly1305 的 192-bit nonce 可以放心隨機產生。
- **libsodium、age**：要 C 程式庫或更多依賴。
- **直接同步 `learned` 資料夾的檔案**：每個行程的紀錄檔名不同、各裝置整理的時間不同，雲端軟體會產生衝突副本；快照裡放合併後的學習詞，本機用一般的紀錄檔匯入。
- **學習詞的順序改成時間**：核心要開始讀系統時鐘，時鐘不準或被調過時，最近選的詞反而輸；邏輯時鐘在定期同步時夠用。
- **在輸入法行程裡同步**：ADR-0024 已排除（每個 app 都會連網、Store app 不允許）。

## 後果

- 測試（2026-12-11，Windows）：te-sync 26 個單元測試，包括兩台裝置經資料夾同步檔案與學習詞、刪除也會同步、加入的裝置先拿群組的檔案、一台清除後傳到其他裝置、每台保留自己的 `disabled_plugins`、經 loopback 上的 hub 同步且 hub 只存密文、經系統 curl 走一遍請求（沒有 curl 時略過）、錯誤的密碼與重新建立的群組被拒絕。Worker 以 `node --test` 與記憶體裡的假 KV 測試（3 個，包括只 list 一次、漏掉的名稱會補回）。手動以執行檔跑過：兩台裝置經資料夾 setup、`now`、`status`、錯誤密碼、`disabled_plugins` 停止同步；兩台裝置經 `te-sync hub serve` setup、錯誤的 hub 密鑰被拒絕。
- 沒做到的：實際的雲端資料夾（OneDrive、iCloud Drive、Google Drive 等）、部署到 Cloudflare 的 Worker、macOS 與 Linux 上執行 te-sync（CI 會在三個平台跑單元測試）、te.ime 執行中時同步的學習詞在實機上生效，都還沒試過。
- 設定檔的鎖（2026-12-15，接受時補上，[ADR-0034](0034-punctuation-width.md) 決策 5）：取代 `settings.ini` 時拿 te.ime 存檔用的 `settings.lock`，在鎖內讀本機的 `disabled_plugins`、寫暫存檔並改名。te.ime 正在存檔、等了約 100 ms 還拿不到鎖時，這一輪同步回報錯誤：設定檔不動、不上傳快照（其他裝置記住的詞在這之前已經匯入，重複匯入不會多出來），下一輪再取。
- 發佈：這一輪 te-sync 不放進 release 的安裝檔；要放時，Ubuntu 的 `.deb` 要依賴 `curl`（維護者 2026-12-11 的要求），Windows 版的 `plugin.ini` 要把 `program` 改成 `te-sync.exe`。圖形介面（設定程式裡的同步設定）之後再做。
- 邏輯時鐘的限制：兩次同步之間，兩台裝置各自前進。同一段讀音在兩台選了不同的詞時，勝出的是時鐘較大的那台，不一定是實際上較晚選的；在一台清除時，`through` 是那台的時鐘，另一台在清除之後才學、但時鐘較小的詞也會被清除，清除前學、時鐘較大的詞則會留下。一個人一次只在一台裝置上打字、`watch` 每 5 分鐘同步一次，這種情況很少；真的發生時，再選一次詞就會修正。
- 經區網的 `http://` hub，密鑰在區網上是明文：拿到密鑰的人可以覆寫或塞滿 hub 上的項目（讓同步失敗），但讀不到內容，也偽造不了能通過驗證的快照。公開位址一律 HTTPS。
- 同步密碼忘了無法找回：在每台裝置執行 `te-sync forget`、刪掉同步資料夾或 hub 上的資料，重新建立群組；te.ime 資料夾裡的資料不受影響。
- 連線的調整（2026-12-22，[ISSUE-0023](../issues/0023-sync-connection-and-window.md)）：檢查群組與設定時先不帶密鑰問 `/v1/health`，不是 hub 就不送密鑰；`http://` 的名稱有多個位址時只嘗試其中的私有位址。協定不變，舊的 hub 與 Worker 照樣能用。
- 連線被重設時再試一次（2026-12-25）：Linux 6.19 以前的核心，連線剛建立時的第一個資料封包可能找不到對應的 socket，核心就重設連線，和 hub 的程式無關（修正是 6.19 的 `inet: Avoid ehash lookup race in inet_ehash_insert()`）。每個請求都是讀取，或把整個檔案寫成相同的內容，重送沒有副作用。只用在 `http://`；`https://` 由 `curl` 連線，照舊不重試。
- 重新設定（2026-12-22）：原本 `setup` 會直接取代這台裝置的同步設定，金鑰與 hub 密鑰沒有備份，誤執行一次就要重新加入群組。改成先拒絕，讀不出來的設定（例如鑰匙圈鎖住）也不取代；`--replace` 照舊保留裝置 ID 與同步選項。設定視窗只在「尚未設定」時才執行 `setup`，不受影響，舊的設定視窗搭配新的外掛也一樣。
- 設定視窗顯示同步狀態（2026-12-26，維護者同意）：Windows 的排程執行的是 `conhost`，結束碼不是 `te-sync` 的，所以沒有設定同步時排程仍顯示成功，維護者的裝置因此停了 4 天沒有人發現。三個平台的「外掛」分頁改成固定顯示一行「尚未設定」或「上次同步：…」，不訂「多久算異常」的門檻。設定視窗為此會自己執行 `te-sync status`，以前只在使用者按「設定同步…」之後才執行；限制是只在顯示「外掛」分頁而且外掛啟用時執行，並且只用不連網的 `status`。`status` 會讀鑰匙圈，鎖住時系統可能會詢問，所以不在開啟視窗時就讀。輸入法本體照舊不執行它。
