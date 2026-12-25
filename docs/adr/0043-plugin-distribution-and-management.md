# ADR-0043: 外掛分發、安裝、移除與資料包擴充

- 狀態：已接受
- 日期：2026-12-17
- 範圍：core
- 取代：—

## 背景

[ADR-0024](0024-extensions-and-sync.md) 確立了外掛只有「資料包（`data`）」與「獨立程式（`program`）」兩種，且輸入法本體行程永遠不連網；[ADR-0027](0027-plugin-descriptor-and-data-packs.md) 定義了 `plugins/<id>/plugin.ini` 與資料包載入；[ADR-0028](0028-sync-plugin.md) 完成了第一個官方獨立程式外掛 `te-sync`。

截至 `v0.1.0-beta.6`，外掛管理仍有四個缺口：

1. 三平台設定視窗只顯示名稱、種類、版本與開關，尚未顯示授權（`license`，ADR-0024「後果」明確要求）與說明（`description`），也沒有本機安裝、重新整理與移除介面；Windows 設定視窗另受 `MAX_PLUGINS_SHOWN = 12` 限制。
2. 資料包目前只支援中文詞表（`phrases`），無法提供英文詞表（例如科技與開發者名詞資料包）。
3. 尚未定義外掛的標準封裝格式、線上目錄與下載安裝架構，使用者目前只能自行編譯或手動複製資料夾。
4. 特別注意：macOS 的設定視窗（[ADR-0029](0029-macos-settings-window.md)）執行於 `TeIME.app` 的輸入法行程內，因此線上連網下載不可直接寫在設定視窗行程裡，否則會違反 ADR-0024 決策 5（本體行程不連網）。

維護者 2026-12-17 確認以下設計方向並指示先實作 Phase 0：

- 建立獨立的新公開 Git repo 專門存放官方外掛與目錄索引。
- 線上外掛管理採獨立命令列工具 `te-plugin`，沿用 `te-sync` 呼叫系統 `curl` 走 HTTPS 下載並驗證 SHA-256 的 `.zip` 封裝，使用者端不需安裝 `git`。
- 允許使用者安裝第三方來源（例如 `github:<owner>/<repo>` 或自訂目錄 URL），介面須提供明確安全警語。
- 分期落地，優先完成純離線、零新增依賴的 Phase 0。

## 決策

### 一、Phase 0：純離線外掛管理與資料包擴充（本次實作）

1. **`plugin.ini` 選填欄位擴充**（維持 `format = 1`，舊版自動忽略不認得的欄位）：

   | 欄位 | 適用種類 | 內容 |
   | --- | --- | --- |
   | `author` | 全部 | 作者或維護者名稱（選填） |
   | `homepage` | 全部 | 專案首頁或來源網址（選填；只接受 `https://` 或 `http://` 開頭，否則忽略不顯示） |
   | `english_phrases` | `data` | 英文詞表檔名（選填；純檔名規則同 `phrases`，不可含路徑分隔字元、`..` 或 `:`） |

   `kind = data` 的資料包須至少提供 `phrases` 或 `english_phrases` 其中之一（原本只認 `phrases`）。

2. **資料包英文詞表（`english_phrases`）的讀取與候選優先順序**：
   - 檔案格式同 `user-english.txt`（[ADR-0038](0038-english-word-selection.md) 決策 6：每行一個僅含 ASCII 字母與 `'` 的英文詞、`#` 開頭為註解），單檔上限同中文資料包為 4 MiB；所有資料包的中英文詞合計沿用 `MAX_PACK_WORDS = 100_000` 上限。
   - `UserDictionary::refresh` 原本即掃描 `plugins/<id>/` 底下所有檔案的修改時間與大小，因此增刪或啟停含 `english_phrases` 的資料包同樣自動熱重載。
   - 英文候選清單（`EnglishWords::candidates_with_user_and_pack`）優先順序與中文資料包完全對稱，**不蓋掉使用者詞與內建詞表**：
     1. 使用者學習詞與 `user-english.txt` 自訂英文詞（最高優先）
     2. 內建英文詞表（SCOWLv2）完全匹配的拼法
     3. 資料包英文詞完全匹配的拼法（依外掛與檔案順序，不重複）
     4. 內建英文詞表的前綴較長詞
     5. 資料包英文詞的前綴較長詞（依鍵長度由短而長，再依外掛與檔案順序）
     6. `english_case_variants = all` 附加的大小寫變體（維持最後）
   - 英文補全（`first_with_user_and_pack`）與候選清單第 1 項保持一致：使用者詞與內建詞都沒有結果時，退回提供資料包英文詞。

3. **核心離線安裝與移除 API（`te-core::plugins`，零新增依賴）**：
   - **檢視（`inspect_folder`）**：讀取來源資料夾的 `plugin.ini`（允許來源資料夾名稱與 `id` 不同，例如下載解壓後的 `my-pack-v1.0/`），驗證格式、版本相容性、檔案存在性與上限，讓設定介面在安裝前先向使用者展示外掛名稱、種類、版本、授權、說明與是否會覆蓋已安裝外掛。
   - **安全安裝（`install_from_folder`）**：
     - 檢查來源不可與目標 `plugins/<id>` 指向同一路徑，避免原地刪除來源。
     - 拒絕 symlink 與超出大小的檔案；`kind = data` 驗證宣告的 `phrases`／`english_phrases` 存在且為一般檔案（≤ 4 MiB），`kind = program` 驗證 `program` 存在且為一般檔案（≤ 64 MiB）。
     - **只複製白名單檔案**：`plugin.ini`、宣告的資料檔／執行檔，以及來源根目錄下選填的純文字授權與說明檔（`LICENSE`、`LICENSE.txt`、`LICENSE.md`、`NOTICE`、`NOTICE.txt`、`README.md`、`README.txt`、`COPYING`），不複製子目錄或未宣告的可執行檔／隱藏檔（即使使用者直接指向一個 git clone 目錄也不會帶入 `.git/` 或腳本）。
     - Unix 權限：`kind = data` 複製後的檔案不帶執行位元（`0644`）；`kind = program` 保留宣告執行檔的可執行位元。
     - **原子替換**：先寫入 `plugins/.staging-<id>-<pid>-<seq>/` 並以 `plugins::read` 再次驗證；目標已存在且允許覆蓋時，先改名為 `.backup-...`，將 staging 改名為 `<id>` 後刪除備份，任一步驟失敗則還原備份。舊版的程式還在執行時，Windows 刪不掉它的備份，之後安裝、移除外掛或檢查更新時再刪（2026-12-25）。
   - **安全移除（`remove`）**：只接受通過 `valid_id` 驗證的 `id`，以 `symlink_metadata` 確認目標為真實目錄而非 symlink 後刪除整個 `plugins/<id>/`，並同步從 `disabled_plugins` 清理殘留項目。

4. **C ABI 與三平台設定視窗（Windows／macOS／Linux GTK 4）**：
   - `TePluginInfo` 補齊 `license`、`description`、`author`、`homepage`；新增 `te_settings_editor_reload_plugins`、`te_settings_editor_inspect_plugin_folder`、`te_settings_editor_install_plugin_folder`、`te_settings_editor_remove_plugin` 與 `te_settings_editor_plugin_error`。
   - 三平台設定視窗外掛分頁統一具備：
     - 顯示每個外掛的名稱、種類、版本、**授權（`license`）**、作者與說明（或錯誤原因）。
     - 每列提供「移除…」按鈕（移除前彈出確認對話框；若為 `program` 外掛提醒不會刪除其獨立設定檔）。
     - 提供「從資料夾安裝外掛…」（各平台原生資料夾選擇器；macOS 另支援拖放資料夾）、「重新整理」、「打開外掛資料夾」；安裝前顯示外掛資訊與授權確認，若為 `program` 外掛加註安全警語、若已存在則確認覆蓋。
     - Windows 設定視窗解除原本 `MAX_PLUGINS_SHOWN = 12` 上限，透過動態重建與既有捲動面板支援任意數量外掛。

### 二、Phase 1–3：標準封裝、官方目錄 Repo 與獨立下載工具（後續規劃）

5. **標準外掛封裝格式（Phase 1）**：
   - 外掛發佈檔採 `.zip`（內含單一層 `<id>/` 或根目錄直接放 `plugin.ini` 與檔案）。資料包跨平台共用一份（`te-plugin-<id>-<version>.zip`）；程式外掛依平台建置（`te-plugin-<id>-<version>-<os>-<arch>.zip`，例如 `te-sync` 的 Windows 封裝自動設定 `program = te-sync.exe`），由 `release.yml` 隨版本產出並附 `SHA256SUMS`。

6. **獨立官方外掛與目錄 Git Repo（Phase 2）**：
   - 建立獨立公開 repo（`Twcat0503/te.ime-plugins`）存放官方資料包與外掛目錄索引，與主 repo `te.ime` 的版號、`REUSE.toml` 及 CI 解耦；與 `te-core` 內部格式緊密耦合的官方程式外掛（如 `te-sync`）則維持在主 repo workspace，由主 repo CI 建置後將發佈網址與 SHA-256 登錄至目錄。
   - 每個外掛在目錄 repo 中佔一支獨立描述檔（`plugins/<id>.ini`）以減少 PR 衝突；目錄 repo 的 CI 自動驗證格式、SPDX 授權、SHA-256、Zip Slip、資料包語法與無夾帶執行檔，並產出靜態索引 `catalog.ini`（零自建伺服器成本）。

7. **獨立下載與管理工具 `te-plugin` 與第三方來源（Phase 2–3）**：
   - 所有連網行為收斂在獨立命令列工具 `te-plugin`（不進入 `te-core`、不進入任何輸入法行程，包含 macOS `TeIME.app`）。比照 [ADR-0028](0028-sync-plugin.md) 呼叫系統 `curl` 走 HTTPS，不加入 TLS crate。
   - 所有下載強制驗證 SHA-256，解壓前檢查壓縮檔目錄（防 Zip Slip、symlink 與 Zip Bomb），並只在使用者主動操作時連網，不背景自動檢查或靜默更新（2026-12-23 由 [ADR-0051](0051-automatic-updates.md) 決策 4 修改：使用者開啟自動更新後才可以在背景檢查；第 1 期還沒有背景檢查）。
   - 支援從官方目錄、第三方目錄 URL 或直接指定 GitHub repo Release（`github:<owner>/<repo>[@tag]`）安裝；非官方目錄或 `kind = program` 外掛須顯示明確來源與安全警語並要求二次確認。
   - Phase 3 在三平台設定視窗外掛分頁整合呼叫子行程 `te-plugin`（JSON 輸出），提供瀏覽目錄、一鍵安裝與檢查更新介面。

## 考慮過的選項

- **使用者端直接用 `git clone` 安裝外掛**：Windows 預設無 `git`、macOS 呼叫 `git` 會觸發 Xcode Command Line Tools 安裝對話框，且編譯好的跨平台執行檔（`te-sync`）不適合放進 git tree；改為 Git Repo 管原始碼與目錄、使用者端下載驗證過 SHA-256 的 `.zip` 壓縮檔，體驗與安全性都更佳。
- **把外掛目錄與官方資料包直接塞在主 repo `te.ime`**：會讓主 repo 的授權追蹤、體積與發佈節奏被詞庫和社群外掛拖累；獨立 repo 可以解耦更新頻率並降低社群 PR 門檻。
- **在設定視窗直接寫 HTTP 下載**：macOS 的設定視窗跑在 `TeIME.app` 輸入法行程內，直接連網會違反 ADR-0024 決策 5，且需在 Swift、Win32 Rust、GTK C 重複寫三份下載與安全驗證；抽成獨立工具 `te-plugin` 可一次兼顧隱私邊界與維護性。
- **Phase 0 直接內嵌 `.zip` 解壓 crate 進 `te-core`**：`te-core` 會被編進每個 app 的 Windows TSF DLL 與所有前端，為設定視窗的匯入功能在 `te-core` 加壓縮函式庫違反輕量與零不必要依賴原則；Phase 0 先以零依賴的「資料夾安裝與移除」落地，`.zip` 解壓留給 Phase 2 的獨立 `te-plugin` 工具。

## 後果

- Phase 0 完全不新增任何 Rust crate、Swift package 或系統套件依賴，`te-core` 仍只依賴 `log`。
- 三平台設定視窗補齊 ADR-0024 要求的授權與說明顯示，並提供無需手動複製檔案的離線安裝、重新整理與移除流程；Windows 同步解除 12 個外掛的顯示上限。
- 資料包支援 `english_phrases` 後，官方科技與開發者英文詞表即可在不修改內建 SCOWLv2 詞表與不影響既有評測基準的前提下作為資料包發佈。
- `TePluginInfo` 結構擴增欄位屬於 C ABI 介面變更，須在容器內以 `cbindgen` 重新產生 `core/te-capi/include/te_ime.h` 並通過 `--verify`。
- Phase 1（2026-12-17 實作）：`scripts/package-plugins.py` 以 Python 標準函式庫實作 `te-sync` 三平台與資料包標準 `.zip` 打包及安全驗證（`self-test` 納入 `ci.yml`），`release.yml` 同步產出並驗證 `te-plugin-sync-<version>-<target>.zip` 與 `te-plugin-example-pack-<version>.zip` 納入 `SHA256SUMS`。
- Phase 2–3 的具體索引欄位與 CLI 旗標若在實作時有微調，於本 ADR 補記或另開 ADR 說明。

## 補記：Phase 2–3 的實作（2026-12-17）

主 repo 這一側已實作，隨 `v0.1.0-beta.7` 發佈。官方目錄 repo [`Twcat0503/te.ime-plugins`](https://github.com/Twcat0503/te.ime-plugins) 由維護者 2026-12-17 決定建立（公開），先發佈沒有外掛的 `catalog.ini`；`v0.1.0-beta.7` 發佈後同日登錄 `te-sync`（三平台）與範例資料包，網址與 SHA-256 取自該 release 的 `SHA256SUMS`；`v0.1.0-beta.10` 發佈後收錄開發者縮寫 `dev-terms`（[ADR-0047](0047-developer-abbreviations-with-digits.md)）。目錄 repo 不另外複製驗證規則：它的 `scripts/catalog.py` 載入本 repo `main` 的 `scripts/build-catalog.py` 與 `scripts/package-plugins.py`，檢查描述檔、`catalog.ini` 與每個 `.zip`，CI 另外建出 `te-plugin` 跑 `validate-catalog`。官方目錄網址回 404 時，`te-plugin` 會說明官方目錄還沒發布或已搬移，請改用從資料夾安裝或其他目錄。

1. **`te-plugin` 指令**（`core/te-plugin`，bin）：`catalog`、`install <id>`、`inspect-source <github:owner/repo[@tag]|https://...zip>`、`install-source`、`list`、`validate-catalog`、`--version`；旗標 `--ime-dir`、`--catalog`、`--overwrite`、`--sha256`、`--json`。安裝位置：Windows 是 `te-settings.exe` 旁的 `te-plugin.exe`；macOS 是 `TeIME.app/Contents/Helpers/te-plugin`；Linux 改名為 `libexec/ibus-teime-plugin` 與 `libexec/te-ime-fcitx5-plugin`，隨各自的套件安裝。
2. **目錄格式 `catalog.ini`**：`format = 1`、選填 `updated`，每個外掛一節 `[plugin.<id>]`，必填 `name`、`version`、`kind`、`trust`（`official` 或 `verified`）、`license`，選填 `author`、`homepage`、`description`、`min_te_version`，每個平台 `url.<target>`、`sha256.<target>`、選填 `size.<target>`。`target` 是 `any`、`windows-x64`、`windows-arm64`、`linux-x64`、`linux-arm64`、`macos-arm64`、`macos-x64`；程式外掛不可用 `url.any`。不是官方網址的目錄，所有項目一律降為第三方來源。`scripts/build-catalog.py` 從各外掛的描述檔產生並檢查 `catalog.ini`。
3. **安裝時的檢查**：下載完先比對 SHA-256，解壓時檢查路徑（Zip Slip、絕對路徑、反斜線、層數）、CRC32、項目數、大小與壓縮比，解壓後外掛的 `id`、`kind`、`version` 必須和目錄宣告的相同。下載與解壓都放在每次新建的私有暫存資料夾（Unix 上權限 0700，名稱已存在就換一個），讓其他帳號無法在檢查後換掉檔案。Windows 上裝完替 te.ime 資料夾加上 app container 的讀取權限（共用 `frontends/windows/src/acl.rs`）。
4. **第三方來源**：設定視窗先執行 `inspect-source` 顯示內容，使用者確認後以同一個 SHA-256 執行 `install-source --sha256`，避免確認後下載到不同的檔案。這個雜湊通常和檔案來自同一個 release（asset 的 `digest` 或 `SHA256SUMS`），只能確認下載完整，不代表發布者可信；確認文字照這個意思寫。
5. **可更新的判斷**：已安裝的版本比目錄舊才算可更新，依 SemVer 的順序比較（預先發佈版排在正式版之前）；不是版本號的文字只要不同就算可更新，讓使用者仍可重新安裝。不在背景檢查更新（ADR-0051 第 3 期起，使用者開啟「自動更新」後才會）。
6. **測試用的掛鉤**：`TE_PLUGIN_TRUST_TEST_CATALOG`、`TE_PLUGIN_ALLOW_HTTP_LOOPBACK`、`TE_PLUGIN_GITHUB_API_BASE`、`TE_PLUGIN_CATALOG_URL` 只在 debug 建置讀取；設定視窗只在 debug 建置讀 `TE_PLUGIN_BIN`（Linux 另有 PATH 搜尋），release 建置只執行和設定程式裝在一起的 `te-plugin`。
7. **依賴**：新增 `miniz_oxide` 0.8（MIT OR Zlib OR Apache-2.0）與它的依賴 `adler2` 2（0BSD OR MIT OR Apache-2.0），只給 `te-plugin` 解 deflate 用，不進 `te-core` 與任何輸入法行程。兩者都是純 Rust 且 `#![forbid(unsafe_code)]`。維護者 2026-12-17 同意。考慮過的其他做法：
   - 呼叫系統的解壓工具：Windows 的 `tar`、macOS 的 `ditto`、Linux 不一定有 `unzip`，三平台行為不同，也無法在寫入磁碟前檢查每個路徑與大小。
   - `zip` crate：依賴多很多，用不到的格式（加密、bzip2、zstd 等）也要審。
   - 自己寫 inflate：解壓器是處理不可信輸入的地方，自己寫的風險比用廣泛使用、禁止 unsafe 的實作高。
