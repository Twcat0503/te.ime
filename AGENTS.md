# te.ime 專案規則

本檔是專案規則的單一真相來源（人與 AI agent 共用）；`CLAUDE.md` 只引用本檔。環境準備、指令與工作流程在 [CONTRIBUTING.md](CONTRIBUTING.md)。與個人全域設定衝突時，以本檔為準。

## 專案概要

在 Windows、macOS 與 Linux（Ubuntu 等）提供行為一致的中英智慧輸入法：智慧模式不用切換就能中英混打；記住的詞與詞典可經外掛跨裝置同步（`te-sync`，[ADR-0028](docs/adr/0028-sync-plugin.md)，未放進安裝檔）；按鍵、注音鍵盤配置、標點、英文選詞與開發者 Code 模式可自訂（[ADR-0035](docs/adr/0035-keymap-actions-and-presets.md)～[ADR-0042](docs/adr/0042-code-mode.md) 已接受並完成核心／主要介面，其餘進階項目與實機驗證持續進行中）。

- 目前階段：已發佈測試版 v0.1.0-beta.13；M1 實機打字（Windows、Linux、macOS）尚未全部完成，客製化的功能都已實作，剩實機驗證（[roadmap](docs/planning/roadmap.md)）
- 需求：[docs/planning/requirements.md](docs/planning/requirements.md)；模式規格：[ADR-0003](docs/adr/0003-smart-and-english-modes.md)
- 目標：輕量、維護性佳、原生相容；使用者的詞可以跨裝置同步，行為可以自訂，預設行為不因此改變
- 授權：Apache-2.0（[LICENSE](LICENSE)、[NOTICE](NOTICE)、[ADR-0007](docs/adr/0007-project-license-apache-2.md)）

## 架構與目錄

Rust 共用核心 + C ABI + 各平台原生薄殼前端；Windows 前端是 Rust，直接使用核心（[架構總覽](docs/architecture/overview.md)）。

| 路徑 | 內容 |
| --- | --- |
| `core/te-core/` | 純 Rust 輸入核心：按鍵、模式、注音組字、詞庫格式與轉換（[ADR-0011](docs/adr/0011-dictionary-format-and-conversion.md)） |
| `core/te-dict/` | 詞庫工具 `te-dict`：來源文字與詞對建成唯讀詞庫、查詢、匯入小麥注音資料、計數詞對、轉換評測 |
| `core/te-data/` | 內建詞庫：建置時把 `data/mcbopomofo/` 轉成詞庫並嵌入，各前端預設掛上（[ADR-0013](docs/adr/0013-builtin-dictionary.md)）；評測集與 `cargo bench`（[ADR-0015](docs/adr/0015-conversion-evaluation-and-latency.md)） |
| `data/` | 第三方詞庫資料，原樣保存並附授權（[data-sources](docs/data-sources.md)） |
| `core/te-plugin/` | `te-plugin` 指令：外掛目錄與安裝、檢查與下載更新、驗證更新索引的簽章。由設定視窗與背景的更新檢查執行，輸入法本體不連網（[ADR-0043](docs/adr/0043-plugin-distribution-and-management.md)、[ADR-0051](docs/adr/0051-automatic-updates.md)） |
| `core/te-capi/` | C ABI（staticlib `libte_ime.a`）；`include/te_ime.h` 由 cbindgen 產生 |
| `frontends/macos/` | Swift + InputMethodKit（SwiftPM，`build.sh` 組成 `.app`） |
| `frontends/ibus/` | IBus engine（C／GObject） |
| `frontends/fcitx5/` | Fcitx5 addon（C++17） |
| `frontends/linux/` | IBus 與 Fcitx5 共用：輸入法圖示、按鍵轉換（`keys/`）、GTK 4 設定程式（`settings/`，[ADR-0030](docs/adr/0030-linux-settings-window.md)） |
| `frontends/windows/` | Windows TSF 輸入法（Rust + windows-rs 的行程內 DLL；`build.ps1`、`install.ps1`）與設定程式 `te-settings.exe`（`settings/`，[ADR-0023](docs/adr/0023-user-settings.md)） |
| `plugins/` | 外掛：資料包範例 `example-pack/`（[ADR-0027](docs/adr/0027-plugin-descriptor-and-data-packs.md)）、開發者縮寫資料包 `dev-terms/`（[ADR-0047](docs/adr/0047-developer-abbreviations-with-digits.md)）、跨裝置同步的 `sync/`（`te-sync`，[ADR-0028](docs/adr/0028-sync-plugin.md)，未放進安裝檔） |
| `CMakeLists.txt` | Linux 前端建置入口（Corrosion 匯入 Rust） |
| `docker/`、`compose.yaml` | Linux 開發容器（Ubuntu 24.04） |
| `scripts/` | `linux-check.sh`（一鍵驗證）、`linux-deps.sh`（apt 依賴）、`linux-package.sh`（`.deb`）、`logtool.py`（Log 工具）、`bigram-corpus.py`（詞對語料的前處理）、`package-plugins.py`（外掛的 `.zip`）、`build-catalog.py`（外掛目錄）、`update-index.py`（更新索引的產生與簽章）、`apt-repository.py`（Linux 的 apt 套件庫） |
| `.github/workflows/` | `ci.yml`（推送到 `main` 與每個 PR）、`release.yml`（`v*` tag 發佈安裝檔，[ADR-0016](docs/adr/0016-beta-release-packaging.md)）、`dev.yml`（推送到 `main` 後發佈開發版）、`update-index.yml`（簽章更新索引；後兩個見 [ADR-0051](docs/adr/0051-automatic-updates.md)） |
| `docs/` | 規劃、架構、ADR、issue、devlog、研究、各版本的發佈說明（`docs/releases/`）；索引見 [docs/README.md](docs/README.md) |

每個檔案的用途見 [docs/SITEMAP.md](docs/SITEMAP.md)。

## 固定版本

| 工具 | 版本 | 設定位置 |
| --- | --- | --- |
| Rust | 1.100.1，edition 2024 | `rust-toolchain.toml`、`Cargo.toml` |
| cbindgen | 0.29.4 | Dockerfile、CI |
| cargo-deny | 0.22.3 | CI、CONTRIBUTING |
| reuse | 6.3.0（`reuse[charset-normalizer]`） | CI、CONTRIBUTING |
| Corrosion | v0.6.1 | `CMakeLists.txt` |
| windows-rs | `windows`、`windows-core` 0.101.0 | `frontends/windows/Cargo.toml` |
| Windows 建置工具 | Visual Studio Build Tools 2026（MSVC 與 Windows SDK） | CONTRIBUTING、CI 的 `windows-2025` |
| 容器／CI 基底 | `ubuntu:24.04`、`ubuntu-24.04`、`macos-15`（核心）、`xcode-27`（macOS 前端與安裝檔；macOS 27、Xcode 27.1、SDK 27.0）、`windows-2025` | Dockerfile、`.github/workflows/ci.yml`、`.github/workflows/release.yml` |
| 最低執行環境 | Windows 10 22H2／Windows 11（x64，含 x86 app）；macOS 13；Ubuntu 24.04（IBus ≥ 1.5.29、Fcitx5 ≥ 5.1.7、GTK ≥ 4.10） | ADR-0008、`Package.swift`、`frontends/*/CMakeLists.txt`、`frontends/linux/settings/CMakeLists.txt` |
| Python（工具） | ≥ 3.11，以 `uv run` 執行，只用標準函式庫 | `scripts/logtool.py` |

升級任一版本：同一個 commit 內更新上表、相關設定與 CHANGELOG。

## 指令

各平台的環境與完整指令見 [CONTRIBUTING.md](CONTRIBUTING.md)。驗證只需要這幾個：

```sh
cargo test --workspace                 # 核心（需要 rustup）
docker compose run --rm linux          # 完整驗證：fmt、clippy、test、header、IBus／Fcitx5 建置、安裝、煙霧測試
uv run scripts/logtool.py check        # 紀錄索引、欄位、SITEMAP 涵蓋
cargo deny check                       # 依賴的授權、重複版本、來源、安全公告（改依賴時；CI 也會跑）
uvx --from 'reuse[charset-normalizer]==6.3.0' reuse lint   # 逐檔授權標示（加入檔案或授權時；CI 也會跑）
sh frontends/macos/build.sh            # macOS 前端（只能在 Mac 上）
swift test --package-path frontends/macos -Xlinker -L"$PWD/target/release"   # macOS 前端的測試（build.sh 之後）
frontends/windows/build.ps1            # Windows 前端 x64＋x86（只能在 Windows 上，需要 MSVC）
```

新增 devlog、ADR、issue 一律用 `uv run scripts/logtool.py new ...`，不要手動編號；scope 只能是 `core`、`dict`、`macos`、`ibus`、`fcitx5`、`windows`、`infra`、`docs`。

## 程式規則

- **所有輸入行為只寫在 `te-core`**。前端只做事件轉換、顯示組字與送出，不判斷注音或英文。Windows 前端直接呼叫 `te-core`，其他前端經 C ABI。
- 行為改動先加 golden 測試（`core/te-core/tests/golden.rs`），再改核心。
- C ABI：只用 C 型別；列舉用整數常數；收到未知值不可 UB；字串由引擎持有、有效到下一次可變呼叫。
- 改了 `core/te-capi/src/lib.rs` 的公開介面，就重新產生 `te_ime.h` 並一起提交；**不可手改 header**（CI 會 `--verify`）。
- 前端必須把左右 Shift 與其他修飾鍵的按下／放開都送進核心，並在 `TeKeyEvent.time_ms` 填單調時鐘毫秒，單按 Shift 的判斷才不會誤切。
- 每次處理按鍵後，前端依序：送出 `te_engine_commit_text` → 顯示 `te_engine_preedit`（組字區；`te_engine_selection` 回報的標記段要畫得和其他部分不同）→ 顯示 `te_engine_reading`（讀音提示框；它是空字串時改顯示 `te_engine_completion` 的英文補全，兩者都空時隱藏）。沒有組字、組字區也沒顯示時，不要送出空的組字區更新（macOS 會因此取代 app 的選取內容）。
- 介面文字的用語與寫法依 [docs/ui-terms.md](docs/ui-terms.md)：視窗只放標籤，說明寫在 [docs/settings.md](docs/settings.md)。
- 每個 `unsafe` 區塊上方要有 `// SAFETY:` 說明；clippy 以 `-D warnings` 執行。
- Windows 前端跑在每個 app 的行程裡：COM 方法的內容都用 `com::guard` 包住（panic 轉成錯誤，不可打掛 app）；持有 `RefCell` 借用時不可呼叫 TSF（edit session 與 compartment 會同步回呼）。
- 隱私：log 與測試不可含使用者輸入內容（[logging](docs/architecture/logging.md)）。
- 註解只寫「為什麼」；檔案用途記在 SITEMAP，變更記在 CHANGELOG／devlog，不寫在程式註解裡。
- 新增依賴前先說明理由（Rust crate、apt 套件、Swift package 都算）；能用標準函式庫或平台原生 API 就不加。
- 在 Linux／容器內執行的腳本必須是 LF（`.gitattributes` 已設定）。

## 資料與授權

- 不複製 LGPL／GPL 程式碼；開源專案只參考設計。
- 詞庫與語言資料進入 repo 前，先在 [data-sources.md](docs/data-sources.md) 登記並審過（[ADR-0004](docs/adr/0004-license-clean-data.md)）。
- 第三方檔案進 repo 時，同一個 commit 在 `REUSE.toml` 加上它的授權、在 `LICENSES/` 放授權全文；`reuse lint` 抓不到漏標（[ADR-0022](docs/adr/0022-license-compliance-checks.md)）。Rust 依賴的授權由 `deny.toml` 的允許清單檢查。
- 禁用：教育部辭典（CC BY-ND）、vChewing 詞頻（非商用）等，清單見 data-sources。

## 紀錄機制（[ADR-0006](docs/adr/0006-project-records.md)）

| 類別 | 位置 | 何時寫 |
| --- | --- | --- |
| 變更紀錄 | `CHANGELOG.md` | 使用者看得到的變更，寫在 Unreleased |
| 開發日誌 | `docs/devlog/YYYY-MM-DD.md` | 每個工作日；完成事項要標驗證狀態 |
| 決策 | `docs/adr/` | 架構、依賴、行為規格的決定 |
| 問題 | `docs/issues/` | bug、風險、待確認事項 |
| 研究 | `docs/research/` | 查證報告（存取日、來源、可信度） |
| 檔案地圖 | `docs/SITEMAP.md` | 新增、移動、刪除檔案時 |
| 待辦 | `TODO.md` | 依里程碑排列的待辦清單 |

驗證狀態只能用：**已驗證**（實際跑過且通過）、**未驗證**（寫了但沒跑）、**失敗**、**不適用**。沒跑過的不能寫成完成。

外部的回報走 GitHub Issues（有範本），`docs/issues/` 是維護者的內部紀錄；安全漏洞依 [SECURITY.md](SECURITY.md) 私下處理，修正公開前不寫進 repo。

## Git

- Commit message 用英文 Conventional Commits：`feat:`、`fix:`、`docs:`、`refactor:`、`chore:`、`ci:`，可加 scope（例如 `fix(macos): ...`）。
- 新增的腳本以 `git add --chmod=+x` 記錄執行權限，Linux／macOS 的 clone 才能直接執行。
- 只有在被要求時才 commit、push 或開 PR。推 `v*` tag 會公開發佈 GitHub Release，也要被要求才做。
- **推送或合併到 `main` 也會公開發佈**：`dev.yml` 自動建置 Windows 與 macOS 的開發版，同一個 commit 的 CI 通過後就簽章並發佈，沒有人工核准，選了「開發版」的裝置就會收到（[ADR-0051](docs/adr/0051-automatic-updates.md) 決策 14）。推送前要讓維護者知道這次會發佈並取得同意；從上一個開發版（不是上一次推送）以來只改了 `docs/` 或 `*.md` 時不會發佈，`Cargo.toml` 的版本還沒有對應的 `v*` tag 時也不會。還不能給人用的改動先放在分支。
- `reset --hard`、`push --force`、刪分支、改寫歷史、刪除非本次建立的檔案，一律先詢問。
- 安裝檔只由 release workflow 在 CI 建置（開發版也是由 `dev.yml` 呼叫它）；本機建出的二進位含有本機路徑與帳號名稱，不可上傳或散布（[ADR-0016](docs/adr/0016-beta-release-packaging.md)）。

## 本機環境與個人資料

- repo 是公開的。受版控的檔案只寫對所有開發者都成立的內容。
- 機器專屬的內容寫在 `AGENTS.local.md`（`.gitignore` 已排除 `*.local.md`），例如 shell 差異、安裝路徑、硬體、個人測試裝置。Claude Code 用 `CLAUDE.local.md` 引用它。
- AI agent 開工前若看到 `AGENTS.local.md`，先讀它，再依裡面的環境說明執行指令。
- 不寫入帳號、email、token、本機絕對路徑；做決定的人在紀錄裡寫「維護者」。例外只有 repo 網址，以及維護者指定公開的聯絡方式（`CODE_OF_CONDUCT.md` 的回報信箱）。
- push 前用 `git status --ignored` 確認本機檔案沒有被加入。

## 完成的定義

1. `docker compose run --rm linux` 全部通過（Rust 或 Linux 前端有改動時）
2. `uv run scripts/logtool.py check` 通過
3. macOS 前端有改動：在 Mac 上 `build.sh` 成功並實機打字；做不到就在 devlog 與 [ISSUE-0002](docs/issues/0002-macos-frontend-unverified.md) 標「未驗證」
4. Windows 前端有改動：在 Windows（MSVC）上 `cargo clippy`、`cargo test`、`build.ps1` 通過，`install.ps1` 安裝後實機打字；做不到就在 devlog 與 [ISSUE-0010](docs/issues/0010-windows-frontend-hands-on.md) 標「未驗證」
5. 輸入行為改動：在實機（Windows／IBus／Fcitx5／macOS）打過；做不到就標「未驗證」
6. CHANGELOG、devlog、SITEMAP（有新增檔案時）已更新
