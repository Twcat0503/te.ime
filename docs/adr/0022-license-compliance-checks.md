# ADR-0022: 授權合規檢查：REUSE 與 cargo-deny

- 狀態：已接受
- 日期：2026-12-10
- 範圍：infra
- 取代：—

## 背景

[ADR-0004](0004-license-clean-data.md) 與 [ADR-0007](0007-project-license-apache-2.md) 決定：授權確定後加入 `cargo-deny`（依賴授權）與 REUSE（逐檔 SPDX）檢查。[研究 05](../research/05-dev-tooling-ci.md) 把兩者列為 P0；TODO 放在 M1，roadmap 放在 M5（2026-12-06 devlog 記下的不一致）。到 beta.2 為止兩者都還沒做，授權只靠 [data-sources](../data-sources.md) 的人工審查與 `NOTICE`。

現況：

- Rust 依賴 23 個 crate：工作區 5 個，crates.io 18 個（`log`、windows-rs 的 13 個 crate，以及 windows-rs 的 proc macro 用到的 `proc-macro2`、`quote`、`syn`、`unicode-ident`）。授權都是 `MIT OR Apache-2.0`，`unicode-ident` 另加 `Unicode-3.0`。
- 第三方資料只有兩份：`data/mcbopomofo/` 的三個資料檔（MIT）與 `data/scowl/` 的三個詞表（SCOWL 的授權，SPDX 沒有相同條文，[研究 13](../research/13-english-wordlist-and-detection.md) 登記為 `LicenseRef-SCOWL`）。
- 程式檔沒有 SPDX 標頭。專案規則是註解只寫「為什麼」。

## 決策

1. **REUSE 以根目錄的 `REUSE.toml` 標示，不在檔案裡加 SPDX 標頭**（REUSE 規範 3.3）。
   - `**`：`2026 The te.ime Authors`、`Apache-2.0`（和 `NOTICE` 相同）。ADR-0007 決定程式碼與文件都是 Apache-2.0，所以文件、設定、評測集、測試資料都在這一條裡。
   - 第三方資料逐檔列出、排在後面，覆蓋 `**`（REUSE.toml 裡後面的條目優先）：小麥注音的 `BPMFBase.txt`、`BPMFMappings.txt`、`phrase.occ` 是 MIT（`2011-2026 Mengjuei Hsieh et al.`）；SCOWL 的 `en_US-*.txt` 與 `Copyright` 是 `LicenseRef-SCOWL`（`2000-2026 Kevin Atkinson`）。兩個 `README.md` 是本專案寫的，留在 `**`。
   - 每一條都用 `precedence = "override"`：reuse 不讀檔案內容裡的標籤。文件與資料會引用別的專案的版權聲明，研究也會寫到 SPDX 標籤，讓工具從內容抓會標錯。
   - `LICENSES/` 放每個用到的授權全文：`Apache-2.0.txt` 複製根目錄的 `LICENSE`（取自 apache.org 的原文）、`MIT.txt` 是 `reuse download MIT` 取得的 SPDX 原文、`LicenseRef-SCOWL.txt` 是上游 `Copyright` 第一個 `===` 之前的內容，沒有修改（研究 13：美式、size 80 以下的詞表只適用這段主聲明）。根目錄的 `LICENSE`、`NOTICE` 與 `data/` 裡上游的授權檔照舊保留，安裝與發佈照舊附上它們（ADR-0013、ADR-0016）。
2. **cargo-deny 0.22.3，設定在根目錄的 `deny.toml`**：
   - licenses：只允許現在出現的 `Apache-2.0`、`MIT`、`Unicode-3.0`。工作區的 crate 也檢查（都宣告 Apache-2.0）。要多允許一種授權，先確認能和 Apache-2.0 一起散布，並記在本 ADR 或新的 ADR；GPL／LGPL 這類 copyleft 授權不加入（ADR-0007）。
   - bans：同一個 crate 有多個版本就失敗（目標是輕量，目前沒有重複）；不允許萬用版本，工作區內的 path 依賴除外（`allow-wildcard-paths`，crate 都是 `publish = false`）。
   - sources：只允許 crates.io，未知的 registry 與 git 來源都失敗。
   - advisories：RustSec 資料庫，用 cargo-deny 的預設設定。
3. **CI 加兩個 job，都在 `ubuntu-24.04`**：
   - `license / reuse lint`：`pipx run --spec 'reuse[charset-normalizer]==6.3.0' reuse lint`。reuse 6 需要偵測檔案編碼的模組，`charset-normalizer` 是純 Python，不依賴系統的 libmagic。
   - `license / cargo deny`：`cargo install cargo-deny --locked --version 0.22.3` 後執行，分成兩個 matrix：`bans licenses sources` 擋 PR；`advisories` 失敗時 job 標紅但不擋（`continue-on-error`，和 bench 相同）。新的 RustSec 公告可能在這個 repo 沒有任何改動時出現，不應該擋住無關的工作；看到紅色就開 issue 處理。
   - 安裝方式和 cbindgen 相同（`cargo install --locked` 固定版本），不加第三方 action。兩個版本記在 AGENTS.md 的「固定版本」。
4. **不放進 `scripts/linux-check.sh`、開發容器與 pre-commit**。兩項檢查和平台無關，CI 跑一次就夠；advisories 要連網，pre-commit 維持離線、快速。改依賴或加入第三方檔案時，本機可以自己跑（指令見 CONTRIBUTING）。

## 考慮過的選項

- 每個檔案加 SPDX 標頭（`reuse annotate`）：要改將近 200 個檔案；TSV、詞表、`InfoPlist.strings` 這類檔案放不了標頭，要另外加 `.license` 檔；和「註解只寫為什麼」的規則衝突。
- `.reuse/dep5`：REUSE 3.2 起改用 `REUSE.toml`，dep5 已不建議。
- `fsfe/reuse-action`、`EmbarkStudios/cargo-deny-action`：多兩個第三方 action，版本要在 action 與文件兩處維護；cargo-deny 的 action 在自己的容器裡跑 cargo，不一定符合 `rust-toolchain.toml` 的版本。
- `cargo-audit`：只查 advisories，cargo-deny 一併涵蓋授權、重複版本與來源。
- advisories 也擋 PR：見決策 3 的理由。
- 文件改用 CC BY 4.0：ADR-0007 已決定文件也是 Apache-2.0，分開授權只會讓標示變複雜。

## 後果

- 新增 crate 時，授權不在允許清單或造成重複版本，CI 會失敗，要在那時決定（同時照 AGENTS.md 說明為什麼需要這個依賴）。
- **reuse lint 抓不到標錯授權的第三方檔案**：新檔案落在 `**` 就會被當成 Apache-2.0，lint 照樣通過。第三方資料或程式碼進 repo 時，除了 data-sources 的審查，還要在同一個 commit 加上 `REUSE.toml` 的條目與 `LICENSES/` 的全文；這一步靠審查，不靠工具。lint 能抓到的是：用到的授權沒有全文、`LICENSES/` 有沒用到的授權、SPDX 運算式寫錯、檔案沒有任何標示。
- `reuse spdx` 可以產生整個 repo 的 SPDX 文件，日後做發行版套件（Debian 的 `copyright`）或安裝程式的授權清單時可以從這裡取。
- 版權年份沿用 `NOTICE` 的 2026；REUSE 不要求每年更新。
- CI 第一次要編譯 cargo-deny（之後由 rust-cache 快取 `~/.cargo/bin`）。
