# ADR-0016: Beta 發佈：安裝檔格式與發佈流程

- 狀態：已接受
- 日期：2026-12-08
- 範圍：infra
- 取代：—

## 背景

維護者決定發佈第一個測試版 v0.1.0-beta.1，三個平台都附安裝檔，直接公開為 GitHub pre-release。在這之前沒有任何打包流程：Windows 只有從 repo 執行的 `install.ps1`，Linux 只有 CMake install，macOS 只有 `build.sh` 產生的 `.app`。正式的安裝程式、程式碼簽章與套件庫是 M5 的事（[roadmap](../planning/roadmap.md)）。

驗證狀態：Windows 在記事本實機打字過（[ISSUE-0010](../issues/0010-windows-frontend-hands-on.md)）；IBus、Fcitx5 只在容器建置與做過煙霧測試；macOS 只在 CI 編譯過（[ISSUE-0002](../issues/0002-macos-frontend-unverified.md)）。沒有任何程式碼簽章憑證。

限制：新增依賴或工具要說明理由，能用平台內建的就不加；repo 是公開的，不可寫入個人資料；二進位內嵌小麥注音衍生的詞庫，授權檔要跟著每個安裝檔走（[ADR-0013](0013-builtin-dictionary.md)）。

## 決策

1. **版本號只寫在 `Cargo.toml`**（`[workspace.package] version`）。CMake 在 configure 時讀它，IBus 元件、Fcitx5 addon 與 `ibus-engine-teime --version` 都顯示同一個版本；`.deb` 的版本把 `-` 換成 `~`（`0.1.0~beta.1`，排在 `0.1.0` 之前），檔名保留 `-`，因為 GitHub 會改寫資產檔名裡的 `~`。macOS 的 `CFBundleShortVersionString` 只能是數字，`package.sh` 檢查它等於版本的數字部分。
2. **Windows：zip，不做安裝程式**（維護者選擇）。內容是 x64、x86 的 `teime.dll`、授權檔、`install.ps1`、`install.cmd`／`uninstall.cmd` 與 `README.txt`。`.cmd` 以 UAC 要求系統管理員權限後執行 `install.ps1`，新視窗會留著顯示結果。`install.ps1` 在同一個資料夾找到 DLL 時就用 zip 的檔案，否則照舊用 repo 的 `dist/windows/`；安裝後的檔案移除網路下載標記（mark of the web）。不需要新工具；代價是不會出現在「設定 → 應用程式」，要用 `uninstall.cmd` 移除。
3. **Linux：兩個 `.deb`**（`te-ime-ibus`、`te-ime-fcitx5`），以 CMake 內建的 CPack 產生。install 規則分成 `ibus`、`fcitx5` 兩個 component；授權檔裝到各自的 `/usr/share/doc/<套件>/`，兩個套件才能同時安裝。相依由 `dpkg-shlibdeps` 算出，加上 `ibus (>= 1.5.29)` 或 `fcitx5 (>= 5.1.7)`；`curl` 列為 `Recommends`（2026-12-22 補上：只有外掛目錄的下載與 `https://` 的同步 hub 要用，不裝也能打字）。維護者欄位寫專案的 issue 網址，不寫 email。
4. **macOS：`.pkg`**，以系統內建的 `pkgbuild` 產生，安裝到 `/Library/Input Methods`。關掉 bundle 的可搬移（`BundleIsRelocatable`），否則 Installer 會把更新裝到已經存在的同一個 bundle ID 的位置（例如開發用的副本）。用 pkg 而不是 zip，是因為解壓縮的 `.app` 會帶隔離屬性，輸入法可能被靜默擋下。只建置 CI 機器的架構（Apple Silicon）。
5. **發佈流程**（`.github/workflows/release.yml`）：推送 `v*` tag 時，先檢查 tag 等於 `v` 加上 `Cargo.toml` 的版本、`docs/releases/v<版本>.md` 存在、CHANGELOG 有該版本的段落；再在三個平台建置安裝檔，各自在 runner 上安裝、檢查、移除；最後以 `gh release create` 發佈，附上全部安裝檔與 `SHA256SUMS`。版本號有 `-` 後綴時標成 pre-release。手動執行（workflow_dispatch）時只建置與測試，產物留在 workflow artifacts，用來在打 tag 前檢查。推送到 `main` 時，`dev.yml` 也呼叫同一個 workflow 建置 Windows 與 macOS 的開發版，CI 通過後公開發佈到 pre-release `dev`（2026-12-23 由 [ADR-0051](0051-automatic-updates.md) 決策 14 加入）。
6. **安裝檔只由 CI 建置**。Rust 會把建置機器上的原始碼絕對路徑（含使用者目錄）寫進二進位的 panic 訊息；Cargo 的 `trim-paths` 在 1.100 還沒穩定。CI 的路徑只有 runner 的帳號，本機建出的檔案含有開發者的帳號名稱，不可散布。
7. **不簽章**：沒有憑證。Windows 的 SmartScreen、macOS 的 Gatekeeper 會警告，release notes 寫出繞過的步驟；開啟「智慧型應用程式控制」的 Windows 可能擋下 DLL。
8. **CI 的 bench job**：`ci.yml` 在三個平台跑 `cargo bench -p te-data --bench typing`，結果寫進 job summary；`continue-on-error`，P99 超標只會標示失敗，不擋合併（[ADR-0015](0015-conversion-evaluation-and-latency.md)）。

## 考慮過的選項

- **Windows 安裝程式（Inno Setup、WiX）**：有精靈也能從設定移除，但 CI 要另外安裝建置工具；維護者選 zip。WiX 新版另有維護費條款，要先查清楚。
- **一個 `.deb` 同時含 IBus 與 Fcitx5**：會把兩個框架都拉進相依。
- **macOS 發 zip 的 `.app`**：見決策 4。
- **在 CI 以 `RUSTFLAGS=--remap-path-prefix` 去掉路徑**：runner 的路徑不含個人資料，多一組旗標只換來較乾淨的字串；等 `trim-paths` 穩定再一起處理。
- **release notes 從 CHANGELOG 擷取**：CHANGELOG 寫給開發者，測試者需要的是安裝步驟與各平台的測試狀態，所以另寫一份。
- **先建草稿再手動公開**：維護者選直接公開。

## 後果

- 推一個 tag 就會在三個平台建置、安裝測試並發佈；發佈前可以手動執行同一個 workflow 檢查產物。推送到 `main` 也會公開發佈開發版（ADR-0051 決策 14）。
- 安裝檔沒有簽章，Windows 沒有出現在「應用程式」清單（後來由 [ADR-0056](0056-windows-installed-apps.md) 補上），macOS 只有 Apple Silicon；這些留給 M5（正式安裝程式、Developer ID 簽章與公證、universal binary、套件庫）。
- Windows 的程式把 C 執行階段一起編進去，不附也不要求 Visual C++ 可轉散發套件（2026-12-24 補上，維護者同意；[ISSUE-0030](../issues/0030-windows-visual-cpp-runtime.md)）。
- Linux 與 macOS 的安裝檔在實機打字前就發佈，release notes 必須逐平台寫清楚測試到哪裡。
- 每次發佈要更新 `Cargo.toml` 的版本、CHANGELOG 的版本段落與 `docs/releases/v<版本>.md`；macOS 的 `Info.plist` 在數字部分改變時也要改。

## 相關文件

- [ADR-0008：Windows TSF 前端](0008-windows-tsf-frontend.md)
- [ADR-0013：內建詞庫](0013-builtin-dictionary.md)
- [ADR-0015：轉換評測集與每鍵延遲量測](0015-conversion-evaluation-and-latency.md)
- [ADR-0051：更新 te.ime 與外掛](0051-automatic-updates.md)
- [發佈說明 v0.1.0-beta.1](../releases/v0.1.0-beta.1.md)
