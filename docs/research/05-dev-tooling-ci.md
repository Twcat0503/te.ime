# te.ime 研究報告 05：開發環境、工具鏈、CI 與 Logging

- 研究日期：2026-12-03（資料存取日期皆為 2026-12-03）
- 範圍：多語言（Rust core + C ABI + Swift/macOS + C++/Linux）IME 專案的開發環境、建置、品質工具、CI、測試與 logging。本文件只做研究，未寫任何程式碼。
- 標示方式：【已驗證】代表有官方頁面或 repo 頁面可對照（附 URL）；【推論】代表根據已驗證事實的合理推斷；【未驗證】代表搜尋結果不足或只來自記憶，需實作前再確認。

---

## 摘要

**結論**

1. **單一 monorepo，core 與 frontend 分目錄**：`core/`（Rust workspace）、`capi/` 或 `include/`（C header，由 cbindgen 產生）、`frontends/fcitx5/`（C++ + CMake）、`frontends/macos/`（Swift Package 或 Xcode project）、`data/`（詞典與資料，獨立授權）、`docs/`。libchewing 的目錄結構（`src/`、`capi/`、`swift/`、`data/` submodule、`CMakePresets.json`）是可直接參考的現成範例【已驗證】。
2. **建置分三層**：Rust 用 `cargo`；Linux 前端用 CMake，並以 Corrosion 把 Rust crate 匯入 CMake；macOS 前端用 SwiftPM 或 Xcode，引用由 Rust 產出的 static library（XCFramework 或直接連結）。Corrosion 與 cbindgen 的整合細節需要 PoC 驗證【部分已驗證】。
3. **品質工具全部可以不依賴全域 Python**：`rustfmt` / `clippy`、`clang-format`、`SwiftFormat` 或 `swift-format`、`SwiftLint`、EditorConfig；git hook 用 `lefthook`（Go 單一執行檔，`lefthook.yml`）【已驗證 lefthook 為 Go 實作、以 `lefthook.yml` 設定】。
4. **授權合規是最大風險點之一**：用 `cargo-deny`（licenses / bans / advisories / sources）擋依賴授權；詞典與資料另外用 REUSE（SPDX）逐檔標示；changelog 以 `git-cliff`（`cliff.toml`）從 Conventional Commits 產生。
5. **CI**：GitHub Actions 使用 `ubuntu-latest`（目前指向 Ubuntu 26.04）、`macos-latest`（目前為 Apple Silicon macOS 26）、`windows-latest`（目前為 Windows Server 2025）【已驗證，2026-12 時點】。建議 pin 版本標籤（例如 `ubuntu-24.04`、`macos-15`），避免 `-latest` 漂移。
6. **Windows 開發環境**：Rust core 可直接在 Windows MSVC 上 build 與測試；Linux fcitx5 前端建議在 Ubuntu 實機上做真正的 IME 整合測試，記憶體受限的 Docker Desktop VM（例如 2 GB）只適合「編譯與 headless 單元測試」，不適合跑完整 fcitx5 daemon + GUI 流程。macOS 前端在沒有 Mac 的情況下，只能靠 GitHub macOS runner 做編譯、單元測試與 ad-hoc 簽章；**無法在 CI 中可靠地做 IME 實機切換與輸入測試【推論】**。
7. **Logging**：core 用 `tracing`（0.1.44，MSRV 1.65）並透過 `tracing-log` / `log` 相容層；前端各自橋接（macOS 用 `os_log` / `Logger`；Linux 用 stderr 或 journald，fcitx5 自身有自己的 log 機制但本研究未驗證細節）。**預設不記錄任何使用者輸入的文字**，只記錄事件類型、耗時與錯誤代碼。

**建議（按優先順序）**

| 優先 | 建議 | 理由 |
| --- | --- | --- |
| P0 | 採 monorepo：`core/`（workspace）、`capi/`（cbindgen）、`frontends/fcitx5`、`frontends/macos`、`data/`（獨立 LICENSE 與 REUSE 標示） | 與 libchewing 等專案一致，便於一次 PR 同步 ABI 與前端 |
| P0 | 第一週就建立 `cargo-deny`、`rustfmt`、`clippy`、`lefthook`、REUSE lint 的 CI | 詞典授權問題越晚處理越難 |
| P0 | ABI 只暴露 C 型別，header 由 cbindgen 產生並 CI 檢查 diff | 避免 Swift/C++ 端與 Rust 端簽章漂移 |
| P1 | 核心測試採 golden key-sequence 測試（JSON/TOML fixture）+ `proptest` 或 `cargo-fuzz`（僅 Linux/macOS runner） | 引擎行為可回歸，且不依賴 IME 實機 |
| P1 | 前端 CI：ubuntu-24.04（fcitx5 build）、macos-15 或 macos-latest（xcodebuild / swift build、ad-hoc 簽章） | 固定 OS 版本降低 flaky |
| P1 | Logging：`tracing` + 預設關閉輸入內容，debug 模式需使用者明確開啟且有紅字警告 | 避免 keystroke logging 外洩隱私 |
| P2 | `criterion` 做轉換延遲 benchmark，獨立 job，不擋 PR | 效能回歸監測 |

---

## 參考專案的 repo 結構

### 已驗證的事實

- **libchewing**（Codeberg 為主、GitHub 為 mirror）【已驗證】
  - 目錄：`src/`（核心）、`capi/`（C API）、`swift/`（含 `Package.swift` 的 Swift package）、`tests/`、`benches/`、`fuzzer/`、`tools/`、`scripts/`、`contrib/`、`cmake/`、`.cargo/`，以及 `data/` 為 git submodule（`libchewing-data`）。
  - 建置入口為 `CMakeLists.txt` + `CMakePresets.json`；要求 CMake ≥ 3.27.0；`default` preset 建 C 實作，`rust-release` preset 建 Rust 實作；Rust 版本要求 ≥ 1.95。
  - 授權：LGPL-2.1-or-later；SQLite amalgamation 為 public domain，`FindCurses.cmake` 為 BSD-3-Clause（需在 REUSE/授權清單中列出）。
  - CI 可見 Codeberg Actions（`ci.yml`）與 `.forgejo/` 目錄；GitHub 頁面未列出各 OS 的 CI 細節。
  - 來源：https://github.com/chewing/libchewing 、 https://codeberg.org/chewing/libchewing
- **fcitx5-chewing** 與 **libchewing** 為**獨立 repo**，前者透過套件相依使用後者【已驗證，來源為 Debian/Arch 套件頁與搜尋結果摘要】。
  - Arch 套件頁列出 fcitx5-chewing 相依 libchewing、fcitx5、extra-cmake-modules、ninja 等。
  - 來源：https://packages.debian.org/source/sid/fcitx5-chewing 、 https://www.archlinux.org/packages/extra/x86_64/fcitx5-chewing
- **Debian libchewing 套件**將 `corrosion` 列為 build dependency【已驗證，來源為 Debian 套件頁摘要】，表示 libchewing 的 Rust 建置路徑與 Corrosion 有關。
- **fcitx5 核心**：建置用 CMake + make，相依包含 ECM、xcb-imdkit、Expat、pkg-config、nlohmann-json、dbus、fmt 等；前端模組（fcitx5-qt、fcitx5-gtk、input method addons）與核心安裝到同一 prefix【已驗證】。
  - 來源：https://fcitx-im.org/wiki/Compiling_fcitx5 、 https://github.com/fcitx/fcitx5

### 未驗證

- McBopomofo、vChewing、librime / squirrel / weasel / fcitx5-rime 的 repo 目錄結構：本次搜尋與抓取未取得可用頁面，**未驗證**。實作前建議直接 clone 這些 repo 閱讀 `CMakeLists.txt`、`Package.swift` / Xcode 專案與 CI 設定。
- vChewing 的 Swift 相關套件（`IMKSwift`）存在於 gitee 鏡像，搜尋摘要顯示其為 Swift package 形式的 IMK 輔助庫【部分已驗證，僅來自搜尋摘要】：https://gitee.com/vChewing/IMKSwift

### 推論：建議的目錄結構

```
te.ime/
  core/                 Rust workspace（engine、dict 讀取、ime 狀態機）
    Cargo.toml
    crates/te-engine/
    crates/te-capi/     extern "C" 介面，cdylib + staticlib
  include/              由 cbindgen 產出的 te_ime.h（可 commit 並以 CI 檢查 diff）
  frontends/
    fcitx5/             C++ + CMakeLists.txt，用 Corrosion 匯入 core/crates/te-capi
    macos/              Swift Package（或 xcodeproj），連結 XCFramework
    ibus/               （若要做，後期再說）
  data/                 詞典來源與 License（另有 REUSE 標示，與程式碼授權分離）
  tests/golden/         key sequence → 候選字的 fixture
  docs/research/        研究報告（本檔所在）
  .github/workflows/
  lefthook.yml
  deny.toml             cargo-deny 設定
  cliff.toml            git-cliff 設定
  REUSE.toml 或 .reuse/ REUSE 設定
  .editorconfig
```

> 注意：專案規則要求 `AGENTS.md` 與 `CLAUDE.md` 關聯（`CLAUDE.md` 以 `@AGENTS.md` 引用）。

---

## 建置系統選項

### Rust core

- `cargo` workspace；`Cargo.lock` 必須 commit（產生的是函式庫與應用程式混合產物時）。
- crate type 設定：`crate-type = ["staticlib", "cdylib", "rlib"]`，staticlib 供 macOS / Linux 靜態連結，cdylib 供 fcitx5 動態載入或測試。【推論，屬常見作法，未逐一驗證】

### cbindgen（C header 產生）

- 兩種路線：(a) 在 `build.rs` 中呼叫 cbindgen（需要 build-dependency）；(b) 以獨立 CI 步驟執行 `cbindgen` CLI 並 diff 檢查。
- 建議 (b)：header 進 repo，CI 驗證「產生結果與 commit 內容一致」，避免 build 時相依 cbindgen 版本漂移。【推論】

### Corrosion（Rust in CMake）

- 官方 README 範例：`FetchContent` 後呼叫 `corrosion_import_crate(MANIFEST_PATH core/Cargo.toml)`；匯入後 crate 的 library 會成為 CMake target【已驗證】。
- 版本需求：v0.6 要求 CMake ≥ 3.22；v0.5 要求 CMake ≥ 3.15（僅接受關鍵修補）【已驗證，來源：https://github.com/corrosion-rs/corrosion】。
- 支援「簡易交叉編譯」【已驗證，細節未展開】。
- Corrosion 的 cbindgen 整合相關功能，搜尋摘要標示為 EXPERIMENTAL【未驗證，來自搜尋摘要】。**建議用 CI 中的獨立步驟跑 cbindgen，不依賴 Corrosion 的實驗功能。**【推論】
- 版本釘選：建議在 CMake 中固定 Corrosion 的 git tag（例如 v0.6.x），不用 `main`。

### macOS 前端

- 方案 A：Swift Package（`Package.swift`）引用 `core` 產出的 XCFramework（`binaryTarget`）。
- 方案 B：Xcode project，用 Run Script build phase 呼叫 `cargo build --target aarch64-apple-darwin`，並以 `lipo` / `xcodebuild -create-xcframework` 合併。
- InputMethodKit 相關（搜尋摘要，**未完整驗證**）：
  - Info.plist 需有 `InputMethodConnectionName`，常見值為 `$(PRODUCT_BUNDLE_IDENTIFIER)_Connection`；bundle identifier 常包含 `.inputmethod.`。來源多為 2021 年以後的社群範例，需對照 Apple 官方文件確認。
  - 參考範例：https://github.com/ensan-hcl/macOS_IMKitSample_2021（搜尋摘要，未逐行驗證）。
  - 搜尋摘要建議把「引擎」與「IMK 薄殼」拆成 Swift Package，核心邏輯可用單元測試，不需實機。【搜尋摘要，屬一般經驗，未由 Apple 文件直接證實】

### fcitx5 前端

- CMake + ECM；建議用 Corrosion 匯入 Rust crate；安裝到與 fcitx5 相同的 prefix。
- 建置依賴的 Ubuntu 套件名稱本次未取得完整清單；實作時以 fcitx5 wiki 的依賴列表（ECM、xcb-imdkit、Expat、nlohmann-json、dbus、fmt 等）配合 `apt-cache search` 逐一確認。【未驗證套件名稱】

### 交叉編譯可行性

- Windows 主機產 Linux 或 macOS 二進位：**Rust 本身可交叉，但 C++ 前端與 Swift 前端不行**【推論】。
- macOS target 的 Rust static library 只能在 macOS 上做 `xcodebuild` / 連結；Linux 的 fcitx5 addon 必須在 Linux 上連結 fcitx5 headers 與 libs。
- 因此：Rust core 可在 Windows / Linux / macOS 任一平台 build；前端各自在對應 OS 上 build，CI 做 matrix。

---

## 程式碼品質工具

| 工具 | 用途 | 安裝方式 | 狀態 |
| --- | --- | --- | --- |
| rustfmt | Rust 格式化 | `rustup component add rustfmt` | 【推論，標準做法】 |
| clippy | Rust lint | `rustup component add clippy` | 【推論，標準做法】 |
| clang-format | C / C++ 格式化 | LLVM 發行版、或 npm `clang-format` 套件、或 VS Code 擴充 | 【未驗證 npm 套件細節】 |
| SwiftFormat | Swift 格式化與 lint，支援 macOS、Linux、Windows，150+ 規則，可作 git pre-commit hook 或 SwiftPM plugin | SwiftPM plugin 或 brew；Windows 可跑 CLI | 【已驗證】https://github.com/nicklockwood/SwiftFormat |
| SwiftLint | Swift 風格檢查（SwiftFormat 頁面提及為獨立工具） | brew / SwiftPM plugin | 【部分已驗證，來自 SwiftFormat 頁面的引述】 |
| swift-format（Apple） | Apple 官方 Swift 格式化 | Xcode toolchain 內含 | 【未驗證】本次未抓取 Apple 官方頁面，不確定版本狀態 |
| EditorConfig | 跨編輯器縮排、換行（尤其 CRLF / LF） | `.editorconfig` 檔案，無需安裝 | 【推論】 |
| lefthook | Git hooks 管理 | Go 單一執行檔；可經 npm、brew、winget、scoop 安裝；設定檔 `lefthook.yml`；支援 parallel 與 glob 篩選 | 【已驗證】https://lefthook.dev/ |
| cargo-deny | 依賴的 licenses / bans / advisories / sources 檢查；設定檔 `deny.toml` | `cargo install cargo-deny` 或 binary | 【已驗證功能，版本未取得】https://github.com/EmbarkStudios/cargo-deny |
| REUSE | 授權合規：`reuse lint`、`reuse annotate`、`reuse download`；SPDX header；REUSE 規範版本 3.2 | pip / uvx（注意：REUSE 工具本身是 Python，需用 `uvx reuse` 避免全域 Python） | 【已驗證】https://reuse.software/tutorial/ |
| git-cliff | 從 Conventional Commits 產生 changelog；設定檔 `cliff.toml` | 單一執行檔 | 【已驗證功能】https://github.com/orhun/git-cliff |

### 授權與資料（重點）

- **程式碼授權**：建議與 libchewing 相同採 LGPL 或 GPL，但若要做 macOS 與 Linux 的靜態連結，需注意 LGPL 的連結條件【推論，法律判斷請諮詢】。
- **詞典與資料授權**：詞典來源通常有獨立授權（例如 CC、非商用、或署名要求）。建議 `data/` 自成一個目錄，附 `LICENSE-DATA` 與逐檔 SPDX header；`cargo-deny` 只管 crate，**不管詞典**，所以詞典授權必須另外以 REUSE 與人工清單管理。【推論，基於 cargo-deny 與 REUSE 的功能範圍】
- **Rust 依賴**：`deny.toml` 的 `[licenses] allow` 列表要明確，並把 `unlicensed` 設為拒絕。

### Commit 與 changelog

- 使用英文 Conventional Commits：`feat:`、`fix:`、`docs:`、`refactor:`、`chore:`、`ci:`（與專案規則一致）。
- `git-cliff` 讀 `cliff.toml`，支援 Conventional Commits 與 regex 自訂解析【已驗證】。

---

## CI 設計

### GitHub-hosted runner 標籤（2026-12-03 時點）【已驗證】

| 作業系統 | 標籤（建議 pin） | 目前 latest 指向 | 架構 |
| --- | --- | --- | --- |
| Ubuntu | `ubuntu-24.04`、`ubuntu-26.04`、`ubuntu-latest` | `ubuntu-latest` = 26.04 | x64；另有 arm64 標籤 |
| macOS | `macos-15`（arm64）、`macos-15-intel`（x64）、`macos-26`（arm64）、`macos-latest` | `macos-latest` = macOS 26 arm64 | arm64 與 Intel 皆有 |
| Windows | `windows-2022`、`windows-2025`、`windows-latest` | `windows-latest` = Windows Server 2025 | x64 |

- 注意：GitHub 會逐步淘汰舊映像，對 `-latest` 的變更採漸進式 rollout；建議 pin 具體版本。【已驗證】
- 本次頁面未列出 macOS 14 標籤；若需要 macOS 14，**未驗證是否仍可用**。

### 建議 workflow 矩陣

| Job | Runner | 內容 | 是否擋 PR |
| --- | --- | --- | --- |
| `core-test` | ubuntu-24.04 / macos-15 / windows-2025 | `cargo fmt --check`、`cargo clippy -D warnings`、`cargo test`（golden tests） | 是 |
| `core-deny` | ubuntu-24.04 | `cargo deny check` | 是 |
| `license` | ubuntu-24.04 | `reuse lint`（以 `uvx reuse` 執行） | 是 |
| `cbindgen-check` | ubuntu-24.04 | 產生 header 並 `git diff --exit-code` | 是 |
| `fcitx5-build` | ubuntu-24.04 | 安裝 fcitx5 開發套件 → CMake build → 安裝到 staging → 跑 addon 載入測試（見下） | 是 |
| `macos-build` | macos-15 | `cargo build --target aarch64-apple-darwin` → `swift build` / `xcodebuild` → 組 `.app` bundle → ad-hoc 簽章 → `swift test` | 是 |
| `fuzz` | ubuntu-24.04 | `cargo fuzz run` 短時間（例如 60 秒）；定期跑長時間 | 否（nightly 排程） |
| `bench` | ubuntu-24.04 | `cargo bench`（criterion）；只記錄，不擋 | 否 |
| `release` | 依標籤觸發 | 產出 tarball、XCFramework、`.pkg`（未簽章需標明） | 否 |

### fcitx5 addon 在 ubuntu-latest 建置的依賴（推論）

- 套件名稱（需實作時確認）：`build-essential`、`cmake`、`ninja-build`、`extra-cmake-modules`、`pkg-config`、`libfcitx5-dev`（或改為原始碼編譯 fcitx5 core）、`libfcitx5-utils-dev`、`libfcitx5-config-dev`、`nlohmann-json3-dev`、`libdbus-1-dev`、`libxcb-*`、`libexpat1-dev`、`fmt`；另外需要 Rust toolchain 與 `corrosion`。
- 注意：Ubuntu 上 fcitx5 套件版本會落後上游（搜尋結果顯示 Ubuntu noble 與 resolute 有不同版本）。CI 若依賴 apt 版本，應固定 Ubuntu 版本，並在文件中標示最低 fcitx5 版本。【推論】
- 上游 fcitx5 repo 含 `test/`、`testing/` 目錄，但本次抓取未看到 `testfrontend` 條目，**testfrontend 是否存在與用法未驗證**。

### macOS 簽章與打包（推論）

- CI 中可做 ad-hoc 簽章：`codesign --force --sign - <bundle>`。ad-hoc 簽章的 bundle 在本機可能可以被系統載入，但**無法發佈給一般使用者**（Gatekeeper 與 notarization 需要 Developer ID，未驗證細節）。
- 未簽章或 ad-hoc 簽章的產物，只能用於 CI 驗證與開發者自測。
- 若將來要發佈，需 Apple Developer Program（付費）與 notarization；此為成本與流程風險。

### 快取

- Rust：`Swatinem/rust-cache` 或 `actions/cache` 快取 `~/.cargo` 與 `target/`。【推論，常見做法，未逐一驗證 action 版本】
- CMake / ccache：Linux 可用 `ccache`，但需注意 Corrosion 與 cargo 的增量快取交互。【推論】
- Swift：快取 `.build/` 或 SwiftPM cache；Xcode 可用 DerivedData 快取但較易不穩定。【推論】

### 交叉編譯與 CI 可行性

- Linux runner 可交叉編譯 Rust 到 `aarch64-unknown-linux-gnu`，但需要對應的 linker 與 sysroot；對 fcitx5 addon 來說**不建議**，應在對應架構 runner 上直接編譯（`ubuntu-24.04-arm` 標籤存在，已驗證）。
- macOS 的 `x86_64-apple-darwin` 與 `aarch64-apple-darwin` 可在 Apple Silicon runner 上互相交叉（rustup target），再用 `lipo` 合併；**但 Intel 目標可能需要 Rosetta 或 macos-15-intel 標籤**【推論】。

---

## 在 Windows 開發環境上的限制與對策

### 前提（研究當時的開發環境）

- Windows、不使用 WSL；Docker Desktop 的 Linux 容器 VM 記憶體上限約 2 GB。
- 另有 Ubuntu 實機（例如雙系統），但不能和 Windows 同時使用。

### 分項判斷

| 工作 | Windows 直接做 | Docker（2 GB） | Ubuntu 實機 | macOS（無 Mac） |
| --- | --- | --- | --- | --- |
| Rust core 編譯與單元測試（MSVC） | 可以 | 可以（但 Rust 編譯吃記憶體，大型依賴可能 OOM，建議 `CARGO_BUILD_JOBS=2`） | 可以 | 不適用 |
| cargo-fuzz | 不支援（官方文件排除 Windows） | 可以（Linux 容器，但 nightly 與 libFuzzer 需要 x86-64 / aarch64） | 可以 | 可（需要 macOS 主機） |
| fcitx5 addon 編譯 | 不適用（fcitx5 為 Linux 桌面） | 可編譯（ubuntu 映像 + apt 套件），但 2 GB 對 C++ 連結與 Rust 同時編譯可能不足 | 可以，最適合 | 不適用 |
| fcitx5 實機輸入測試 | 不可 | 不建議（需要 D-Bus、X11/Wayland 會話、fcitx5 daemon） | 可以 | 不適用 |
| IBus 測試 | 不可 | 不建議 | 可以 | 不適用 |
| macOS Swift 前端編譯 | 不可 | 不可（Docker Linux 無 Xcode） | 不可 | 只能靠 CI |
| macOS 實機輸入測試 | 不可 | 不可 | 不可 | 只能靠有 Mac 的人或雲端 Mac |

### 對策

1. **Docker 容器只用來做可重現的 Linux 編譯與 headless 測試**，建議：
   - 限制 `--memory` 與 Rust 編譯並行度（`CARGO_BUILD_JOBS=2`），不要同時編譯 fcitx5 與 Rust release。
   - 容器內避免 `cargo test --release` 與大型 bench。
   - Dockerfile 與 compose 可以在本機 build 與驗證。
2. **Linux 前端的實機驗證**：以 Ubuntu 實機為主。Fcitx5 可用 `fcitx5 -D` 在 Xvfb 或真實桌面上前景執行，搭配測試前端（若 testfrontend 存在，待確認）。
3. **Windows 上只做**：Rust core 編譯、clippy、單元與 golden 測試、cbindgen header 產生、文件與 SPDX 標示。
4. **macOS**：
   - 初期完全依賴 GitHub macOS runner：`swift build`、`swift test`、`xcodebuild`、ad-hoc `codesign`。
   - 單元測試可以把 IMK 相關邏輯抽成純 Swift 模組，避免需要 IMK 實體。搜尋摘要提到「IMK 不易 debug，建議以 mock client 做單元測試」【搜尋摘要，未由 Apple 官方證實】。
   - 測試 bundle 若因 entitlement 失敗，搜尋摘要提到可讓 test target 以 app 為 host【搜尋摘要，來自 Apple Developer Forums，未逐篇驗證】。
   - **限制**：GitHub macOS runner 是 VM，無法確定 `TISRegisterInputSource` / 輸入法註冊是否可用；這點**未驗證**，需實測一次確認。
5. **取得 Mac 的選項**（未確認，需維護者決定）：借用、雲端 Mac 租用，或社群 contributor 協助測試。

---

## 測試策略

### 核心引擎（Rust）

- **單元測試**：`cargo test`，放在各 crate 內。
- **Golden 測試**（建議主力）：fixture 為 `(keys: [...], expected_candidates / committed_text)`，格式用 TOML 或 JSON；每個詞典版本綁定 fixture，改詞典時要更新 golden 並在 PR 說明。
  - libchewing 的 `tests/` 與 `contrib/` 可以參考其測試組織方式【推論，未逐檔閱讀】。
- **Property-based 測試**：`proptest`（Rust 生態常用）檢查不變式，例如「任一輸入序列不 panic」、「Backspace 後狀態可回復」。【推論，屬常見作法】
- **Fuzz**：`cargo-fuzz`（libFuzzer）
  - 需要 nightly toolchain，只支援 x86-64 與 aarch64，且**只在 Unix-like 系統**（官方文件明確排除 Windows）【已驗證】。
  - 建議在 Ubuntu CI nightly 跑，或在 Docker Linux 容器中跑。
- **Benchmark**：`criterion`，測量「單鍵處理延遲」與「候選字查詢延遲」；設定 SLO（例如 P99 < 5 ms，為建議值，需以實際需求定）。【推論】
- **C ABI 測試**：用 C 或 C++ 寫最小測試程式，呼叫 `te_ime.h`，在 CI 中以 ASan / UBSan 執行（Linux）。【推論】

### fcitx5 前端

- 單元測試：對 C++ 包裝層做 GoogleTest 或 Catch2（未驗證 fcitx5 專案慣用哪一個）。
- 整合測試：`fcitx5` 本身的 testfrontend（**存在與用法未驗證**，需讀 fcitx5 原始碼 `test/` 目錄確認）。
- 替代方案：在 Xvfb + 實機 fcitx5 daemon 上以 `fcitx5-remote` 或 D-Bus 注入鍵盤事件【推論，未驗證指令細節】。

### IBus（若日後做）

- IBus 的 headless 測試方式本次**未驗證**，需讀 `ibus` 官方文件與 `ibus-chewing` 原始碼。

### macOS 前端

- Swift 單元測試：`swift test` 或 XCTest，以 mock client（`IMKTextInput`-like protocol）測試 `handle(event:)` 的行為。
- 實機測試：本機無 Mac 時無法做；有 Mac 後建議用 `TextEdit` / 測試 app 手動切換輸入法的檢查清單。
- Apple 官方是否有 IMK 自動化測試框架：**未驗證**。

### 效能與回歸

- 每個 PR 跑 golden；每日排程跑 fuzz 與 bench。
- bench 數據要記錄硬體（Windows 本機與 CI runner 數值不可直接比較）。【推論】

---

## Runtime Logging 設計建議

### Core（Rust）

- 用 `tracing`（tracing 0.1.44，MSRV 1.65）【已驗證】：
  - 事件（event）與 span 模型適合記錄「一次按鍵處理」的生命週期。
  - `tracing` 不內建 subscriber，需由前端或 host 程式設定（例如 `tracing-subscriber`）。【已驗證】
  - `log` 相容：`log` feature 會在無 subscriber 時輸出 `log` 記錄；`tracing-log` 可反向接收 `log` 記錄【已驗證】。
- **C ABI 的 log 回呼**：建議 core 提供 `te_set_log_callback(fn(level, target, msg))`，讓前端決定輸出位置（os_log 或 stderr）。這是推論設計，未有參考實作驗證。
- Level 建議：`error`（不可恢復）、`warn`（詞典缺失、設定錯誤）、`info`（啟動、詞典版本）、`debug`（狀態機轉換，**不含字元內容**）、`trace`（僅開發用，編譯期關閉於 release）。

### macOS 前端（Swift）

- 使用 `os.Logger`（`Logger(subsystem:category:)`），subsystem 建議為 bundle id，category 依模組區分（input、engine、ipc）。
- 隱私等級：字串預設為 `private`，`public` 需明確標示。【已驗證的概念，但 Apple 官方頁面本次只抓到標題，細節來自一般知識，**需以官方文件再確認**】
- debug 等級訊息預設不持久化，只在啟用 logging profile 或 `log config` 時保留【未完整驗證，來自一般知識】。
- 查看方式：`log stream --predicate 'subsystem == "..."'`（一般知識，未驗證）。

### Linux 前端（fcitx5 / IBus）

- fcitx5 有自己的 logging 機制（常見為 `FCITX_LOG` 相關設定），本次**未取得官方文件**，需讀 fcitx5 原始碼確認。
- 建議：前端 C++ 層使用 fcitx5 提供的 log 介面，Rust core 的 log 透過 C ABI callback 轉入；若 fcitx5 不便，直接寫到 stderr，由 systemd-journald 收集（`journalctl --user`）。【推論，journald 收集 stderr 為 systemd 一般行為】
- 不要自行寫 log 檔於家目錄，除非有檔案輪替與權限設定。

### 隱私規則（最重要）

IME 天生會接觸使用者輸入，屬於 keystroke logging 的高風險情境，建議**強制**以下規則：

1. **預設不記錄任何使用者輸入內容**：包括按鍵字元、拼音／注音序列、候選字、上屏字串、剪貼簿內容。
2. **禁止在 `info` 以上等級記錄輸入內容**；`debug` 也不記錄，只記錄長度、詞典命中數、耗時。
3. **若為除錯需要**，需使用者在設定中明確開啟「輸入除錯模式」，開啟時 UI 顯示紅色提示，並自動於 N 分鐘後關閉。
4. **除錯模式下的內容**只寫入使用者可控的暫存檔，不進入系統 journal 或 os_log 的持久化區域。
5. **CI 測試不應使用真實使用者資料**；golden fixture 只用合成或授權明確的字串。
6. 錯誤回報（issue template）要提醒使用者「不要貼上 log 中的輸入內容」；提供 `te-ime --diagnose` 只輸出版本、設定與計數，不含輸入。
7. 日誌檔案：若有，使用大小上限與日期輪替（例如 5 MB × 3 份），權限設為使用者私有（Linux 0600、Windows 使用者目錄）。

### 既有 IME 如何處理（搜尋不足，未驗證）

- 本次未取得 libchewing、fcitx5、McBopomofo、vChewing 的 logging 規範文件，**無法引用其做法**。建議實作前直接閱讀其 `src/` 中 log 呼叫點與隱私相關 issue。

### 日誌輪替

- Rust：`tracing-appender`（非阻塞寫檔與日期輪替）【未驗證版本，屬常見做法】。
- macOS：交由 os_log 管理，不自行輪替。
- Linux：交由 journald 管理。

---

## 風險與尚待確認

| # | 風險 | 影響 | 建議處理 |
| --- | --- | --- | --- |
| R1 | 詞典授權不清楚或不相容 | 整個發佈被迫改寫 | 第一週就建立 `data/` 授權清單與 REUSE 標示 |
| R2 | Corrosion 與 cbindgen 整合可能有問題（Corrosion 的 cbindgen 功能為實驗性） | 建置不穩定 | 先做最小 PoC（Linux + macOS + Windows）；header 由獨立步驟產生 |
| R3 | macOS 前端無法實機測試 | 輸入法行為可能與預期不同，發佈風險高 | 先用 mock 測試；儘早找到可用 Mac；考慮 Beta 測試者 |
| R4 | GitHub macOS runner 是否能註冊輸入法未知 | CI 無法做端到端測試 | 做一次實測 PoC，不通過則 CI 只做編譯與單元測試 |
| R5 | 2 GB Docker VM 不足以編譯大型 C++ + Rust | 本機容器 build 失敗 | 限制並行度；以 CI 為主要 build 來源；必要時分階段 |
| R6 | Ubuntu apt 的 fcitx5 版本落後，與上游 API 不一致 | 前端 build 失敗 | 固定 Ubuntu 版本；CI 同時測試 apt 版本與上游版本（可選） |
| R7 | macOS 簽章與 notarization 需付費帳號，且 ad-hoc 不能發佈 | 發佈受阻 | 先確認是否有 Apple Developer 帳號預算 |
| R8 | GitHub `-latest` 映像變動 | CI 突然失敗 | pin 具體映像標籤 |
| R9 | libchewing 的 Rust 版本要求（≥ 1.95）較新 | 若要參考其實作，需同步 toolchain | 在 `rust-toolchain.toml` 固定版本 |
| R10 | Logging 誤記錄輸入內容 | 隱私事故 | 程式碼審查規則 + 單元測試檢查 log 輸出不含 fixture 字串 |
| R11 | 本研究中多項來源為搜尋摘要而非原文 | 細節可能有誤 | 實作前逐項確認（見下方「未驗證」清單） |

### 未驗證清單（需實作前確認）

- McBopomofo、vChewing、librime 等的 repo 結構與 CI 設定
- fcitx5 的 `testfrontend` 是否存在、用法與版本
- fcitx5 的 log 機制（`FCITX_LOG` 等）細節
- Ubuntu fcitx5 開發套件的確切套件名稱
- Apple OSLog 隱私與持久化的官方細節（本次 Apple 頁面只抓到標題）
- GitHub macOS runner 上輸入法註冊是否可行
- IMK 相關 Info.plist 鍵值與 entitlement 的官方規範
- Swift 格式化工具（Apple swift-format）目前版本與狀態
- criterion、proptest、tracing-appender、Swatinem/rust-cache 的最新版本號（本次未逐一抓取）
- Docker Desktop 2 GB 設定對 Rust/C++ 編譯的實際影響（需實測）
- cargo-deny 與 git-cliff 最新版本號（頁面未顯示 release）

---

## 參考來源

（存取日期均為 2026-12-03）

1. Corrosion（CMake 整合 Rust）— https://github.com/corrosion-rs/corrosion （已抓取：版本需求、corrosion_import_crate 範例、簡易交叉編譯）
2. libchewing — https://github.com/chewing/libchewing （已抓取：目錄結構、CMake 3.27+、Rust 1.95+、LGPL-2.1+）
3. libchewing（Codeberg 主站）— https://codeberg.org/chewing/libchewing （搜尋結果列出，未抓取內容）
4. fcitx5-chewing（Debian 套件頁）— https://packages.debian.org/source/sid/fcitx5-chewing （搜尋摘要）
5. fcitx5-chewing（Arch 套件頁）— https://www.archlinux.org/packages/extra/x86_64/fcitx5-chewing （搜尋摘要）
6. libchewing（Debian sources）— https://sources.debian.org/src/libchewing/0.10.3-1/README.md （搜尋結果列出，未抓取）
7. fcitx5 — https://github.com/fcitx/fcitx5 （已抓取：無版本資訊，有 test 與 testing 目錄）
8. Compiling fcitx5 wiki — https://fcitx-im.org/wiki/Compiling_fcitx5 （已抓取：依賴列表與 CMake 步驟）
9. Apple Logging 文件 — https://developer.apple.com/documentation/os/logging （抓取只得標題，內容採一般知識，未驗證）
10. Apple InputMethodKit（開發者論壇標籤）— https://developer.apple.com/forums/tags/inputmethodkit （搜尋結果列出）
11. Apple DevForums：xctest entitlement — https://developer.apple.com/forums/thread/745042 （搜尋摘要）
12. macOS IMKitSample 2021 — https://github.com/ensan-hcl/macOS_IMKitSample_2021 （搜尋結果列出，未抓取）
13. vChewing IMKSwift — https://gitee.com/vChewing/IMKSwift （搜尋結果列出，未抓取）
14. lefthook — https://lefthook.dev/ （已抓取：lefthook.yml、安裝方式）
15. cargo-deny — https://github.com/EmbarkStudios/cargo-deny （已抓取：四項檢查）
16. git-cliff — https://github.com/orhun/git-cliff （已抓取：cliff.toml、Conventional Commits）
17. REUSE tutorial — https://reuse.software/tutorial/ （已抓取：reuse lint/annotate/download，REUSE 3.2）
18. cargo-fuzz — https://github.com/rust-fuzz/cargo-fuzz （已抓取：nightly、x86-64/aarch64、不支援 Windows）
19. SwiftFormat — https://github.com/nicklockwood/SwiftFormat （已抓取：跨平台、150+ 規則）
20. tracing（docs.rs）— https://docs.rs/tracing/latest/tracing/ （已抓取：0.1.44、MSRV 1.65、log 相容）
21. GitHub-hosted runners（runner-images）— https://github.com/actions/runner-images （已抓取：標籤與 latest 指向）
22. Ubuntu fcitx5 套件頁（搜尋摘要）— https://packages.ubuntu.com/noble/fcitx5 、 https://packages.ubuntu.com/resolute/fcitx5
23. 社群 IMK 範例 — https://github.com/ensan-hcl/macOS_IMKitSample_2021 （同上）

---

*本報告為研究文件，未包含任何實作程式碼。所有「推論」與「未驗證」項目於實作前需逐一確認。*
