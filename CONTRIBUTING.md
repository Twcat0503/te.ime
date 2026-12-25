# 開發準則

給要修改 te.ime 的人與 AI agent。這份文件說明怎麼準備環境、日常指令與工作流程；**規則本身**（程式規則、授權、紀錄、Git、完成的定義）以 [AGENTS.md](AGENTS.md) 為準，兩者衝突時以 AGENTS.md 為準。

參與前請先讀[行為準則](CODE_OF_CONDUCT.md)。回報問題或建議功能請用 GitHub Issues 的範本；安全漏洞依 [SECURITY.md](SECURITY.md) 私下回報，不要開公開的 issue。

## 需要的工具

| 工具 | 用途 | 何時需要 |
| --- | --- | --- |
| Git | 版本控制 | 一定 |
| Docker（含 Compose v2） | Linux 開發容器：完整驗證、header 產生、IBus／Fcitx5 建置 | 改 Rust 或 Linux 前端時 |
| [rustup](https://rustup.rs/) | 核心開發；版本由 `rust-toolchain.toml` 自動安裝 | 想在容器外跑 `cargo`、或要編輯器即時檢查時 |
| [uv](https://docs.astral.sh/uv/)（或 Python ≥ 3.11） | `scripts/logtool.py`（只用標準函式庫）；以 `uvx` 執行 `reuse lint` | 改文件或紀錄時；加入檔案或授權時 |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) 0.22.3 | 依賴的授權、重複版本、來源與安全公告（`cargo install cargo-deny --locked --version 0.22.3`） | 改 Rust 依賴時（CI 一定會跑） |
| Xcode 或 Command Line Tools 26 以上（macOS SDK 26 以上） | macOS 前端（Swift、InputMethodKit） | 改 macOS 前端時，只能在 Mac 上 |
| Visual Studio Build Tools（C++ 建置工具，含 Windows SDK） | Windows 前端（MSVC 連結器）；Windows 上跑 `cargo` 也需要 | 在 Windows 上開發時 |

編輯器設定已放在 repo：`.editorconfig`、`.clang-format`（C／C++）、`.swift-format`、`.vscode/`（建議的擴充套件與共用設定）。

## 第一次設定

```sh
git clone https://github.com/Twcat0503/te.ime.git
cd te.ime
git config core.hooksPath .githooks   # commit 前自動跑 logtool check
docker compose build linux            # 第一次，或 Dockerfile、scripts/linux-deps.sh 變更後
docker compose run --rm linux         # 完整驗證，應以 ==> OK 結束
```

## 各平台的開發方式

### Linux

最完整的驗證是 `docker compose run --rm linux`（Ubuntu 24.04 容器）：fmt、clippy、測試、header 一致性、IBus／Fcitx5 建置、安裝與煙霧測試。

在 Ubuntu 24.04 實機上不用容器也可以：

```sh
sudo sh scripts/linux-deps.sh                      # apt 依賴
cargo install cbindgen --locked --version 0.29.4
sh scripts/linux-check.sh                          # 與容器相同的驗證，輸出在 build/linux
```

實機打字測試要把前端安裝到系統（IBus component、Fcitx5 addon）：用 `sh scripts/linux-package.sh` 建出 `.deb` 再以 `sudo apt install ./dist/linux/<檔名>.deb` 安裝；實測的檢查清單在 [ISSUE-0015](docs/issues/0015-linux-frontends-hands-on.md)。

### macOS

```sh
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain none
rustup toolchain install                # 依 rust-toolchain.toml
sh frontends/macos/build.sh             # cargo → swift build → dist/macos/TeIME.app
sh frontends/macos/build.sh --install   # 安裝到 ~/Library/Input Methods
swift test --package-path frontends/macos -Xlinker -L"$PWD/target/release"   # HintLayout 與 SettingsModel 的測試（先跑過 build.sh）
```

已經用 Homebrew 裝了 `rust` 的話，`/opt/homebrew/bin/cargo` 通常排在 rustup 的 `~/.cargo/bin` 前面，不會讀 `rust-toolchain.toml`，版本不夠時被 `rust-version` 擋下；先 `brew uninstall rust`，或把 `~/.cargo/bin` 排到前面（`which cargo` 確認）。

安裝後到「系統設定 → 鍵盤 → 輸入方式」加入 te.ime（可能需要登出再登入）。查看 log 的方式見 [logging.md](docs/architecture/logging.md)，實機檢查清單見 [ISSUE-0008](docs/issues/0008-macos-keys-shortcuts-mode.md)。

測試時不要反覆強制結束 `TeIME`（例如 `pkill TeIME`）：macOS 會當成輸入法當掉，在當時開著的 app 裡停用它。症狀是在那些 app 裡打不出中文、只出現原始按鍵，也可能打不開設定，而新開的 app 正常。重新開啟那些 app，或登出再登入就會恢復。沒有確定安全的次數，曾經在登入後第 4 次結束 `TeIME` 時就發生；每次登入最多測一輪（開始與結束各結束一次），之後在系統記錄找 `will no longer be usable in the process`，有的話就是被停用了。換成新建置的版本時，先切到 ABC，結束舊的、啟動新的，再切回來；這只能避免 macOS 搶先啟動舊版，不能避免停用。

### Windows

Windows 前端是 TSF 輸入法（`frontends/windows/`，[ADR-0008](docs/adr/0008-windows-tsf-frontend.md)），Linux 前端照樣交給 Docker。

```powershell
winget install --id Microsoft.VisualStudio.BuildTools --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
rustup set default-host x86_64-pc-windows-msvc   # 已用 GNU host 安裝過 rustup 時
rustup toolchain install                          # 依 rust-toolchain.toml
frontends/windows/build.ps1                       # x64 與 x86 的 teime.dll → dist/windows/<arch>/，te-settings.exe → dist/windows/
frontends/windows/install.ps1                     # 系統管理員權限：複製到 Program Files、以 regsvr32 註冊、加入鍵盤清單、登記到「已安裝的應用程式」
frontends/windows/install.ps1 -Uninstall          # 移除（含鍵盤清單）
```

- 一定要用 MSVC 工具鏈：rustup 的 GNU 工具鏈編不出 windows-rs（[ISSUE-0007](docs/issues/0007-no-local-rust-toolchain.md)），`cargo test --workspace` 會失敗；只改核心時可以用 `cargo test -p te-core -p te-capi` 暫代。
- `.cargo/config.toml` 把 C 執行階段編進 Windows 的程式，使用者不必另外安裝 Visual C++ 可轉散發套件（[ISSUE-0030](docs/issues/0030-windows-visual-cpp-runtime.md)）。設定環境變數 `RUSTFLAGS` 會蓋掉它，這時 `package.ps1` 會拒絕打包。
- `install.ps1` 以 `InstallLayoutOrTip` 把 te.ime 加入**執行腳本的帳號**的鍵盤清單（以另一個系統管理員帳號提升權限時，加到的是那個帳號）；用 Win+Space 切換。沒有加入時，到「設定 → 時間與語言 → 語言與地區 → 中文（台灣）→ 語言選項 → 新增鍵盤」手動加入。實機檢查清單見 [ISSUE-0010](docs/issues/0010-windows-frontend-hands-on.md)。
- 重新安裝時，已載入舊 DLL 的 app 會繼續用舊版，要重開那個 app 才會載入新版。`install.ps1` 結束時會列出仍載入舊 DLL 的 app（盡力而為：受保護的行程無法檢查），重開那些 app，或登出再登入。
- `build.rs` 在建置時把 profile 圖示畫成資源並內嵌進 `teime.dll`（`frontends/windows/build/icon.rs`），不需要 `rc.exe`、也沒有圖示的二進位檔放在 repo；非 MSVC 目標會略過。
- 設定程式 `te-settings.exe`（`frontends/windows/settings/`）由 `install.ps1` 裝到 `Program Files\te.ime` 並建立開始功能表捷徑；工作列輸入指示器的「設定…」只在 DLL 上一層資料夾有 `te-settings.exe` 時可用。設定檔在 `%APPDATA%\te.ime\settings.ini`，選項見 [設定說明](docs/settings.md)。測試時可以把 `APPDATA` 指到暫存資料夾再執行 `cargo run -p te-windows-settings`，不動到自己的設定。從 MSIX 封裝的終端機執行時，寫入會被重導到封裝的私有位置（[ADR-0023](docs/adr/0023-user-settings.md)）。
- Windows 前端的 runtime log 寫到 `OutputDebugString`，用 DebugView 或偵錯器查看，等級設定見 [logging.md](docs/architecture/logging.md)。
- `install.ps1 -Update` 給設定視窗的「下載並安裝」用：只換檔案與註冊，不動鍵盤清單與開始功能表。**這個參數不能移除或改變意思**，因為已經安裝的舊版會用它執行新套件裡的 `install.ps1`；套件最上層的資料夾名稱 `te.ime-<版本>-windows` 也一樣（[ADR-0051](docs/adr/0051-automatic-updates.md)）。
- `build.ps1`、`install.ps1` 要能在 Windows PowerShell 5.1 執行，內容只用 ASCII（5.1 會用系統字碼頁讀沒有 BOM 的檔案）。
- Windows PowerShell 5.1 沒有 `&&`，指令要分開執行；傳給 `sh -c` 的參數用單引號包住，裡面不要再用雙引號（會被吃掉）。
- 不需要改 `core.autocrlf`：`.gitattributes` 會讓 repo 內的文字檔一律是 LF。

## 常用指令

核心（任何平台，需要 rustup）：

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

內建詞庫在建置 `te-data` 時自動從 `data/mcbopomofo/`、前後文詞對 `data/bigram/pairs.txt` 與英文詞表 `data/scowl/en_US-50.txt` 產生並嵌入，不用另外準備檔案（[ADR-0013](docs/adr/0013-builtin-dictionary.md)）。要單獨檢查詞庫時用詞庫工具（來源格式見 [ADR-0011](docs/adr/0011-dictionary-format-and-conversion.md)）：

```sh
cargo run -p te-dict -- build -o target/mini.dict core/te-core/tests/fixtures/mini-dict.tsv
cargo run -p te-dict -- convert target/mini.dict 'ㄕㄨ ㄖㄨˋ ㄈㄚˇ'
cargo run --release -p te-dict -- import-mcbopomofo -o target/mcbopomofo.tsv data/mcbopomofo
cargo run --release -p te-dict -- build -o target/mcbopomofo.dict target/mcbopomofo.tsv
```

改了轉換或詞庫，就量轉換準確度與每鍵延遲（[ADR-0015](docs/adr/0015-conversion-evaluation-and-latency.md)）；準確度改善時提高 `core/te-data/tests/eval.rs` 的門檻並更新 ADR 的數字：

```sh
cargo test -p te-data       # 評測集的讀音檢查與準確度門檻（cargo test --workspace 也會跑）
TE_INVARIANT_ROUNDS=30000 cargo test --release -p te-data --test invariants   # 隨機按鍵多跑幾回合（PowerShell 先設 $env:TE_INVARIANT_ROUNDS）；te-core 的 damaged 相同，失敗時會印出重現用的 TE_INVARIANT_SEED
cargo bench -p te-data      # release：準確度、轉錯的句子、每鍵 P50／P99，P99 超過 5 ms 就失敗
cargo run --release -p te-dict -- eval target/mcbopomofo.dict core/te-data/eval/sentences.tsv
```

授權檢查（[ADR-0022](docs/adr/0022-license-compliance-checks.md)；CI 每次都跑，本機在改依賴或加入檔案時跑）：

```sh
cargo deny check                                           # deny.toml：允許的授權、重複版本、來源、RustSec 公告
uvx --from 'reuse[charset-normalizer]==6.3.0' reuse lint   # REUSE.toml：每個檔案都有授權標示、LICENSES/ 有全文
```

容器：

```sh
docker compose run --rm linux                 # 完整驗證
docker compose run --rm linux cargo fmt --all # 在容器內格式化
docker compose run --rm linux sh -c 'cbindgen --config core/te-capi/cbindgen.toml --crate te-capi --output core/te-capi/include/te_ime.h'
```

紀錄工具（scope 只能是 `core`、`dict`、`macos`、`ibus`、`fcitx5`、`windows`、`infra`、`docs`）：

```sh
uv run scripts/logtool.py new devlog                                 # 今天的開發日誌
uv run scripts/logtool.py new adr <slug> --title "標題" --scope core  # 新 ADR
uv run scripts/logtool.py new issue <slug> --title "標題" --scope macos
uv run scripts/logtool.py index                                      # 重建索引
uv run scripts/logtool.py check                                      # 檢查索引、欄位、SITEMAP 涵蓋
```

沒有 uv 時把 `uv run` 換成 `python3`。

## 工作流程

### 改輸入行為

1. 先在 `core/te-core/tests/golden.rs` 加案例（按鍵記號說明在檔案開頭），確認它會失敗。
2. 改 `core/te-core`，前端不放任何輸入判斷。
3. `cargo test --workspace` 通過。
4. 行為跟需求或 ADR 不同時，同步更新 [需求規格](docs/planning/requirements.md) 或對應的 ADR。

### 改 C ABI（`core/te-capi/src/lib.rs`）

1. 只用 C 型別；未知的整數值要回傳 false 或當作 `TE_KEY_OTHER`。
2. 重新產生 `core/te-capi/include/te_ime.h`（上面的 cbindgen 指令），跟程式一起提交；不要手改 header。
3. 使用 C ABI 的前端都要跟著改（`frontends/ibus`、`frontends/fcitx5`、`frontends/macos`，以及 Linux 的設定程式 `frontends/linux/settings`），再跑完整驗證。Windows 前端直接使用 `te-core`，`te-core` 的公開 API 改了才需要跟著改。

### 改前端

- 前端只做事件轉換、顯示組字與送出，規則見 AGENTS.md 的「程式規則」。
- macOS 前端只能在 Mac 上或 CI 編譯；沒辦法驗證時，在 devlog 與 [ISSUE-0002](docs/issues/0002-macos-frontend-unverified.md) 標「未驗證」。
- Windows 前端只能在 Windows 上或 CI 編譯；鍵位對應（`frontends/windows/src/keymap.rs`）不依賴 Windows，任何平台的 `cargo test` 都會測到。沒辦法實機打字時，在 devlog 與 [ISSUE-0010](docs/issues/0010-windows-frontend-hands-on.md) 標「未驗證」。

### 新增依賴或資料

- 依賴（Rust crate、apt 套件、Swift package）：先說明為什麼標準函式庫或平台 API 不夠。Rust crate 的授權不在 `deny.toml` 的允許清單、或造成同一個 crate 有兩個版本時，`cargo deny check` 會失敗；要放寬就更新 ADR-0022 或寫新的 ADR。
- 詞庫與語言資料：先在 [data-sources.md](docs/data-sources.md) 登記並審過授權。
- 任何第三方檔案（資料或程式碼）：同一個 commit 在 `REUSE.toml` 加上它的路徑、版權與 SPDX 授權（排在 `**` 之後），授權全文放進 `LICENSES/`（`uvx --from 'reuse[charset-normalizer]==6.3.0' reuse download <SPDX>`）。漏加時檔案會被當成 Apache-2.0，`reuse lint` 照樣通過，所以要靠審查。本專案自己寫的檔案不用標示。

### 寫紀錄

- 使用者或前端開發者看得到的變更寫進 `CHANGELOG.md` 的 Unreleased。
- 每個工作日一份 devlog，完成事項標驗證狀態：**已驗證**、**未驗證**、**失敗**、**不適用**。
- 決定寫 ADR，問題與待確認事項寫 issue，新增或移動檔案時更新 `docs/SITEMAP.md`。

### 發佈

安裝檔只由 release workflow（`.github/workflows/release.yml`）在 CI 建置（[ADR-0016](docs/adr/0016-beta-release-packaging.md)）。本機建出的 DLL、`.deb`、`.app` 會含有建置機器的路徑與帳號名稱，不要散布。

1. 改 `Cargo.toml` 的 `[workspace.package] version`；數字部分改變時，也改 `frontends/macos/Resources/Info.plist` 的 `CFBundleShortVersionString`。
2. CHANGELOG 的 Unreleased 內容移到 `## [<版本>] - <日期>`，底部加上連結；寫 `docs/releases/v<版本>.md`（給使用者的說明：各平台的安裝步驟與測試到哪裡）。
3. 檢查敏感資料：受版控的檔案與 release notes 沒有 email（行為準則的回報信箱除外）、token、本機路徑。
4. 合併到 `main` 後手動執行 release workflow（`gh workflow run release.yml`），下載 artifacts 確認內容。
5. 推 tag：`git tag v<版本>`、`git push origin v<版本>`。workflow 會再建置、安裝測試一次，然後發佈 GitHub Release（版本有 `-` 後綴時是 pre-release）。
6. 設定過發行版的金鑰時（見下方「更新索引的金鑰」），workflow 最後會停在 `update-signing`，核准後才把這一版簽進更新索引，「檢查更新」才看得到它。先確認 Release 的檔案沒有問題再核准。

發佈後發現問題時，暫停那一版：`gh workflow run update-index.yml -f action=pause -f version=<版本>`，同樣要核准；恢復用 `action=resume`。暫停只影響還沒安裝的裝置，已經安裝的要靠下一版修正。

各平台的打包指令（CI 也是用這些）：

```sh
frontends/windows/build.ps1; frontends/windows/package.ps1   # dist/te.ime-<版本>-windows.zip
sh scripts/linux-package.sh                                  # dist/linux/*.deb（需要 linux-deps.sh 的依賴）
sh frontends/macos/build.sh && sh frontends/macos/package.sh # dist/te.ime-<版本>-macos.pkg
```

### 開發版

推送到 `main` 就會公開發佈，不必打 tag，也沒有人工核准（[ADR-0051](docs/adr/0051-automatic-updates.md) 決策 14）：

- `dev.yml` 呼叫 `release.yml` 建置並安裝測試 Windows 與 macOS 的安裝檔，等同一個 commit 的 `ci.yml` 通過後，發佈到固定的 pre-release `dev`，再把版本簽進 `updates-dev` 分支的索引。版本號是 `<Cargo.toml 的版本>.dev.<執行編號>`，保留最新 5 版。
- 從上一個開發版以來只改了 `docs/` 或 `*.md` 時不發佈；`Cargo.toml` 的版本還沒有對應的 `v*` tag 時也不發佈，因為那一版正在發佈。CI 沒過或被較新的推送取消時，那個 commit 也不發佈，它的改動會跟著下一個開發版發佈。發佈新版本（`v*` tag）後的第一次推送，即使只改文件也會發佈。
- 所以推送前要讓維護者知道並同意。還不能給人用的改動先放在分支，用 `gh workflow run release.yml --ref <分支>` 建置與測試，不會發佈。
- 發現問題時暫停那一版：`gh workflow run update-index.yml -f action=pause -f channel=dev -f version=<版本>`。
- 暫時關掉整個機制：把 repo 變數 `UPDATE_SIGNING_DEV` 改成 `on` 以外的值。

### 更新索引的金鑰

以下是發行版的金鑰；開發版的在最後。「檢查更新」只相信以維護者的 Ed25519 私鑰簽過的索引（[ADR-0051](docs/adr/0051-automatic-updates.md)）。能用這把私鑰的人，等於能讓使用者以系統管理員權限安裝假的更新，所以私鑰不可以進 repo、issue 或 log。第一次設定的步驟（只有維護者需要做；步驟 1 到 4 已在 2026-12-24 完成，5 與 6 的進度在 [TODO](TODO.md)）：

1. 在自己的電腦產生主要與備用兩把金鑰，放在 repo 以外的地方（需要 OpenSSL 3.0 以上；Windows 可以用 Git Bash 內附的）：

   ```sh
   openssl genpkey -algorithm ed25519 -out te-ime-update-main.pem
   openssl genpkey -algorithm ed25519 -out te-ime-update-backup.pem
   ```

2. 取得兩把的公鑰，各佔一行加進 `core/te-plugin/update-keys.txt` 並提交。公鑰是編進程式的，所以從下一版起的安裝檔才能檢查更新。

   ```sh
   uv run scripts/update-index.py public-key --key te-ime-update-main.pem
   uv run scripts/update-index.py public-key --key te-ime-update-backup.pem
   ```

3. 在 GitHub 的 Settings → Environments 建立 `update-signing`：Required reviewers 加入維護者，Deployment branches and tags 只允許 `main` 與 `v*` tag。
4. 在這個 environment 加入 secret `UPDATE_SIGNING_KEY`，內容是 `te-ime-update-main.pem` 的全文。不要放在 repository secrets，否則其他 workflow 不必核准就能讀到。
5. 備用金鑰離線保存（例如放在保險箱的隨身碟），確認讀得出來後，刪除電腦上的兩個 `.pem`。
6. 在 Settings → Secrets and variables → Actions → Variables 加入 `UPDATE_SIGNING`，值是 `on`。沒有這個變數時，發佈照常進行，只是不更新索引。

主要金鑰外洩或遺失時，照這個順序做，因為每次簽章都會先用 `update-keys.txt` 的公鑰檢查原本的索引：

1. 把 secret 換成備用金鑰。
2. 舊的公鑰還在 `main` 的 `update-keys.txt` 時，用備用金鑰重簽一次索引並核准：`gh workflow run update-index.yml -f action=resume -f version=<索引裡沒有暫停的一版>`。
3. 在下一版從 `update-keys.txt` 移除舊的公鑰、加入新的備用公鑰。

兩把都遺失時，已經安裝的版本不能再檢查更新，要手動安裝一次；發佈下一版前先刪除 `updates` 分支，否則簽章會失敗。

開發版另用一把金鑰（2026-12-23 已設定）。它不必核准就能簽章，所以不可以和發行版共用，兩個公鑰檔案也不能有相同的公鑰：

- 公鑰在 `core/te-plugin/update-keys-dev.txt`。私鑰只放在 environment `update-signing-dev` 的 secret `UPDATE_SIGNING_KEY`：Deployment branches and tags 只允許 `main`，不設 Required reviewers。沒有備用金鑰，因為換一把的代價只是開發版的使用者要手動更新一次。
- 外洩或遺失時：
  1. 把 `UPDATE_SIGNING_DEV` 改成 `off`，停止發佈。
  2. 照上面的方式產生一把新的金鑰，換掉 secret 與 `update-keys-dev.txt` 裡的公鑰。
  3. 刪除 `updates-dev` 分支。下一次簽章會先用公鑰檢查原本的索引，留著舊的會失敗；所以這個分支不要設成禁止刪除。
  4. 把變數改回 `on`，再推送到 `main`。
  5. 已經安裝的開發版只認得舊的公鑰，會一直無法檢查更新。請使用者手動安裝一次新的開發版；安裝的版本已編入發行版的公鑰時（`update-keys.txt` 加入公鑰之後建置的），也可以把更新來源改成「發行版」，等下一個發行版。

### apt 套件庫的金鑰

Linux 的 apt 套件庫（[ADR-0055](docs/adr/0055-linux-apt-repository.md)）在每次更新發行版的索引時一起重建與簽章，同一次核准就包含它。`apt` 只接受 OpenPGP 簽章，所以另外用一組金鑰。能用這把私鑰的人，等於能讓加入套件庫的使用者以 root 權限安裝假的套件，保管方式和更新索引的金鑰相同。`frontends/linux/te-ime.sources` 不存在時，workflow 會略過 apt 的步驟。

第一次設定（只有維護者需要做，還沒有完成）：

1. 在自己的電腦產生主要與備用兩把金鑰。需要 `gpg`，Windows 在 Git Bash 裡執行；資料夾要在 repo 以外，而且還不存在：

   ```sh
   uv run scripts/apt-repository.py new-keys --out <資料夾>
   ```

2. 把資料夾裡的 `te-ime.sources` 複製成 `frontends/linux/te-ime.sources` 並提交，裡面只有兩把公鑰。
3. 在 environment `update-signing` 加入 secret `APT_SIGNING_KEY`，內容是 `te-ime-apt-main.asc` 的全文。
4. `te-ime-apt-backup.asc` 離線保存，確認讀得出來後，刪除電腦上的兩個 `.asc`。
5. 合併後建立套件庫並核准，不必等下一版：`gh workflow run update-index.yml -f action=resume -f version=<最新的發行版>`。

主要金鑰外洩或遺失時，把 secret 換成備用金鑰，再執行一次步驟 5，更新就不會中斷。外洩時還要換掉 `te-ime.sources` 裡的公鑰，並請使用者重新下載它：已經加入的裝置會一直信任舊的公鑰。

## 本機筆記不進 git

每台機器不一樣的東西（shell 的差異、安裝路徑、硬體、個人測試裝置、帳號）不要寫進受版控的檔案。寫在 repo 根目錄的 `AGENTS.local.md`；Claude Code 使用者另建 `CLAUDE.local.md`，內容只有一行 `@AGENTS.local.md`。`.gitignore` 已排除 `*.local.md`、`/.local/` 與 `.claude/settings.local.json`。

push 前用 `git status --ignored` 確認這些檔案沒有被加入。

## Commit 與 Pull Request

- Commit message 用英文 [Conventional Commits](https://www.conventionalcommits.org/)：`feat:`、`fix:`、`docs:`、`refactor:`、`chore:`、`ci:`，可加 scope（例如 `fix(macos): ...`）。
- 一個 commit 做一件事；升級工具版本時，AGENTS.md 的版本表、設定檔與 CHANGELOG 在同一個 commit 更新。
- 新增的腳本要記錄執行權限：`git add --chmod=+x <file>`（Windows 上 git 不會自動記錄）。
- PR 說明列出做了什麼、怎麼驗證，以及哪些項目未驗證、原因是什麼；開 PR 時會自動帶入範本（`.github/pull_request_template.md`）。完成的定義見 AGENTS.md。
- `main` 禁止 force push 與刪除；合併後 GitHub 會自動刪掉 PR 的分支。
- 測試、log、issue 與 PR 都不可以貼上真實的輸入內容（[logging.md](docs/architecture/logging.md)）。
