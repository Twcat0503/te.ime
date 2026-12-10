# SITEMAP

每個檔案或目錄的用途。新增、移動、刪除檔案時同步更新；`uv run scripts/logtool.py check` 會檢查每個受版控的檔案都有被涵蓋（結尾 `/` 的項目涵蓋整個目錄），也會檢查這裡列出的路徑是否存在。

不進 git 的本機檔案（`AGENTS.local.md`、`CLAUDE.local.md`、`.local/`）不列在這裡，說明見 [CONTRIBUTING.md](../CONTRIBUTING.md#本機筆記不進-git)。

## 根目錄

| 路徑 | 用途 |
| --- | --- |
| `AGENTS.md` | 專案規則的單一真相來源（人與 AI agent 共用） |
| `CLAUDE.md` | 只引用 `AGENTS.md` |
| `CONTRIBUTING.md` | 開發準則：各平台環境、指令、工作流程、本機筆記與 commit 規範 |
| `README.md` | 專案介紹、狀態、徽章與非官方聲明 |
| `CODE_OF_CONDUCT.md` | 行為準則（Contributor Covenant 2.1 正體中文版，未修改，只填入回報信箱） |
| `SECURITY.md` | 安全政策：支援版本、GitHub 私下回報、範圍 |
| `CHANGELOG.md` | 變更紀錄（Keep a Changelog） |
| `LICENSE` | Apache-2.0 原文（未修改） |
| `NOTICE` | 版權聲明與第三方資料的標示義務 |
| `TODO.md` | 依里程碑排列的待辦 |
| `Cargo.toml` | Rust workspace：成員、共用依賴、lint、release profile |
| `Cargo.lock` | Rust 依賴鎖定 |
| `rust-toolchain.toml` | 固定 Rust 版本與元件 |
| `CMakeLists.txt` | Linux 建置入口：從 `Cargo.toml` 讀版本，以 Corrosion 匯入 `te-capi`，加入 IBus／Fcitx5 前端（install 分成 `ibus`、`fcitx5` 兩個 component，授權檔裝到各自的 `share/doc/te-ime-<frontend>/`），CPack 產生兩個 `.deb`（ADR-0016） |
| `compose.yaml` | Linux 開發容器服務與 named volumes |
| `.editorconfig` | 編碼、換行、縮排 |
| `.gitattributes` | 統一 LF；二進位檔標記 |
| `.gitignore` | 建置產物、編輯器與系統檔、本機筆記（`*.local.md`） |
| `.dockerignore` | 不送進 Docker build context 的檔案 |
| `.clang-format` | C／C++ 格式（IBus、Fcitx5） |
| `.swift-format` | Swift 格式（macOS） |

## 核心（Rust）

| 路徑 | 用途 |
| --- | --- |
| `core/te-core/Cargo.toml` | 核心 crate 設定 |
| `core/te-core/src/lib.rs` | 模組宣告與公開型別 |
| `core/te-core/src/key.rs` | 平台中立按鍵：`Key`（含 `Shift`、`Modifier`）、`Modifiers`、`KeyEvent` |
| `core/te-core/src/engine.rs` | 輸入狀態機：模式、單按 Shift 判斷、CapsLock、組字單位與游標（原始按鍵＋讀音在游標處）、掛上詞庫時的轉換顯示、候選清單與固定選字（ADR-0014）、智慧模式的注音／英文判斷與英文後接注音的切分及讀音提示（ADR-0017、ADR-0019、ADR-0021）、中文標點（ADR-0020）、送出 |
| `core/te-core/src/zhuyin.rs` | 注音符號、聲調、標準（大千）鍵盤與其中文標點對照（ADR-0020）、音節組字、音節編碼（`u16`）與字串解析 |
| `core/te-core/src/dict.rs` | 唯讀二進位詞庫：載入時驗證、依讀音查詞、分數；`Builder` 把來源文字建成詞庫（ADR-0011） |
| `core/te-core/src/wordlist.rs` | 英文詞表 `WordList`：小寫、排序、每行一字的文字，原地二分搜尋、查詢不分大小寫；`from_text` 整理任意文字，`from_static` 驗證建置時產生的詞表（ADR-0019） |
| `core/te-core/src/convert.rs` | 音節 → 詞的最佳切分（unigram 動態規劃，查不到的音節保留注音；`convert_with` 保留使用者選定的詞） |
| `core/te-core/src/log_target.rs` | runtime log 分類名稱 |
| `core/te-core/tests/golden.rs` | 按鍵序列 → 文件內容與組字區的 golden 測試（含掛上測試詞庫的轉換、游標、候選與翻頁案例，以及掛上測試詞表的切分、切分後的 Backspace 與讀音提示案例、中文標點案例） |
| `core/te-core/tests/fixtures/mini-dict.tsv` | golden 測試用的手寫小型詞庫（自編次數，不取自任何詞典或語料；含同音字與超過一頁的候選） |
| `core/te-core/tests/fixtures/mini-words.txt` | golden 測試用的手寫英文詞表（9 個字，不取自任何詞表；ADR-0019 的切分案例） |
| `core/te-dict/Cargo.toml` | 詞庫工具 crate（lib＋bin，只依賴 `te-core`） |
| `core/te-dict/src/lib.rs` | library：公開匯入程式（供 `te-dict` 指令與 `te-data` 的 build script 共用）與評測模組 |
| `core/te-dict/src/main.rs` | `te-dict` 指令：`build`（來源文字 → 詞庫）、`lookup`、`convert`、`eval`（評測集的準確度與每鍵延遲）、`import-mcbopomofo` |
| `core/te-dict/src/mcbopomofo.rs` | 小麥注音資料檔 → 來源文字的匯入規則（`import`、讀目錄的 `import_dir`）與測試（ADR-0012） |
| `core/te-dict/src/eval.rs` | 轉換評測：解析評測集、檢查讀音是否列在詞庫、以大千鍵位逐鍵輸入 `Engine`、整句與字錯誤率、每鍵延遲的百分位數（ADR-0015）；中英混打評測集的解析（全形標點反查按鍵）與分類計分，可掛英文詞表（ADR-0017、ADR-0019、ADR-0020） |
| `core/te-data/Cargo.toml` | 內建詞庫 crate（建置依賴 `te-dict`、`te-core`；開發依賴 `te-dict`；`typing` bench；ADR-0013） |
| `core/te-data/build.rs` | 建置時把 `data/mcbopomofo/` 匯入並建成詞庫，寫到 `OUT_DIR` 前先載入驗證；把 `data/scowl/en_US-50.txt` 轉成小寫、排序的英文詞表（ADR-0019） |
| `core/te-data/src/lib.rs` | 嵌入詞庫與英文詞表；`dictionary()`、`word_list()` 第一次呼叫時驗證，同一行程共用；以真實資料抽查轉換、同音字選字、智慧模式判斷與切分、中文標點的測試 |
| `core/te-data/eval/sentences.tsv` | 轉換評測集：專案自寫的 140 行常用句與詞（`文字<TAB>讀音`，本調、一字一音節；ADR-0015） |
| `core/te-data/eval/mixed.tsv` | 中英混打評測集：專案自寫的英文、中英夾雜、數字、標點共 92 行（`類別<TAB>輸入`，中文寫成 `{文字\|讀音}`，標點以按鍵輸入；ADR-0017、ADR-0020） |
| `core/te-data/tests/eval.rs` | 兩個評測集對內建詞庫：讀音都列在詞庫裡、準確度不低於記錄的數字（中英混打依類別） |
| `core/te-data/benches/typing.rs` | `cargo bench -p te-data`：release 建置的準確度、轉錯的句子、中英混打各類別的結果、每鍵延遲（一般句子與 100 音節長組字），P99 超過 5 ms 就失敗 |
| `core/te-capi/Cargo.toml` | C ABI crate（staticlib `te_ime`） |
| `core/te-capi/cbindgen.toml` | header 產生設定 |
| `core/te-capi/src/lib.rs` | C ABI 實作：常數、`TeKeyEvent`、`TeEngine`（掛上內建詞庫與英文詞表；組字區、讀音、送出文字）、log callback |
| `core/te-capi/include/te_ime.h` | cbindgen 產生的 header（不可手改） |

## 前端

| 路徑 | 用途 |
| --- | --- |
| `frontends/ibus/CMakeLists.txt` | IBus engine 建置與安裝 |
| `frontends/ibus/data/teime.xml.in` | IBus component 描述（安裝到 `share/ibus/component`） |
| `frontends/ibus/src/main.c` | 程式進入點：`--ibus`、`--version`、註冊 factory |
| `frontends/ibus/src/engine.h` | `TeIbusEngine` GObject 宣告 |
| `frontends/ibus/src/engine.c` | IBus 按鍵轉換、組字顯示、讀音提示（auxiliary text）、送出、log 轉接 |
| `frontends/fcitx5/CMakeLists.txt` | Fcitx5 addon 建置與安裝（隱藏核心符號） |
| `frontends/fcitx5/teime-addon.conf.in` | addon 設定範本 |
| `frontends/fcitx5/teime.conf` | 輸入法項目設定 |
| `frontends/fcitx5/src/teime.h` | addon 類別宣告 |
| `frontends/fcitx5/src/teime.cpp` | Fcitx5 按鍵轉換、每個輸入情境的引擎、組字顯示、讀音提示（`setAuxUp`）、log 轉接 |
| `frontends/macos/Package.swift` | SwiftPM 設定（不使用 `.xcodeproj`）：`CTeIME`、`HintLayout`、`TeIME`、`HintLayoutTests` |
| `frontends/macos/build.sh` | 建置 Rust 核心與 Swift，組成 `.app`（含授權檔、在地化名稱、建置時畫的圖示）、ad-hoc 簽章、選用安裝 |
| `frontends/macos/make-icon.swift` | 建置時畫輸入方式的 template 圖示 `MenuIcon.pdf`（16 pt，和 Windows 圖示相同的「te」設計） |
| `frontends/macos/package.sh` | 把 `TeIME.app` 包成安裝到 `/Library/Input Methods` 的 `.pkg`（不可搬移、未簽章；檢查 `Info.plist` 版本與 `Cargo.toml` 一致；ADR-0016） |
| `frontends/macos/Resources/Info.plist` | IMK 輸入法 bundle 設定（含圖示標籤「te」與圖示檔名） |
| `frontends/macos/Resources/en.lproj/InfoPlist.strings`、`frontends/macos/Resources/zh-Hant.lproj/InfoPlist.strings` | 輸入方式的顯示名稱「te.ime 注音」（沒有時系統設定與選單列顯示 input mode ID） |
| `frontends/macos/Sources/CTeIME/module.modulemap` | 把 `te_ime.h` 匯入 Swift |
| `frontends/macos/Sources/TeIME/main.swift` | 啟動 `IMKServer` |
| `frontends/macos/Sources/HintLayout/HintLayout.swift` | 不依賴 AppKit 的彈出視窗幾何：候選頁的列標、UTF-8 游標換成 UTF-16、靠近文字的位置與螢幕夾限、候選清單的版面（列、強調色膠囊、分隔線、捲動指示）與點選列 |
| `frontends/macos/Sources/TeIME/InputController.swift` | IMK 控制器：按鍵處理、組字與游標、讀音提示框、候選窗與滑鼠點選、模式切換通知、送出 |
| `frontends/macos/Sources/TeIME/HintPanel.swift` | 讀音提示框、候選窗、模式切換徽章的浮動面板，樣式照 macOS 的注音輸入法（系統毛玻璃材質、淡入淡出；不搶焦點、系統動態色、限制在螢幕可見範圍） |
| `frontends/macos/Sources/TeIME/KeyMapper.swift` | `NSEvent` → `TeKeyEvent`（含所有修飾鍵的 `flagsChanged`） |
| `frontends/macos/Sources/TeIME/CoreEngine.swift` | 核心引擎的 Swift 包裝（組字與 UTF-16 游標、讀音、候選頁、模式） |
| `frontends/macos/Sources/TeIME/Log.swift` | os_log 轉接 |
| `frontends/macos/Tests/HintLayoutTests/HintLayoutTests.swift` | `HintLayout` 的 XCTest（`swift test`，CI 的 macOS job） |
| `frontends/windows/Cargo.toml` | Windows TSF 前端 crate（cdylib `teime.dll`；windows-rs 只在 Windows 啟用） |
| `frontends/windows/build.rs` | MSVC 連結時套用 `teime.def`，並把建置時畫出的 profile 圖示資源（`.res`）交給連結器內嵌進 DLL；非 MSVC 目標略過 |
| `frontends/windows/build/icon.rs` | 建置時以程式畫出 profile 圖示（不用字型的「te」、深色圓角方塊，9 個尺寸），產生 `.res`（內嵌）與 `.ico`（預覽）；只供 `build.rs` 使用，不進 DLL |
| `frontends/windows/teime.def` | DLL 匯出表（COM 進入點標為 PRIVATE） |
| `frontends/windows/build.ps1` | 建置 x64 與 x86 的 `teime.dll` 到 `dist/windows/<arch>/`，授權檔放進 `dist/windows/` |
| `frontends/windows/install.ps1` | 安裝到 Program Files（含授權檔，從 repo 的 `dist/windows/` 或發佈 zip 的同一個資料夾取檔）、以 regsvr32 註冊並加入使用者的鍵盤清單，結束時列出仍載入舊 DLL 的 app；或 `-Uninstall` 移除 |
| `frontends/windows/package.ps1` | 把 `build.ps1` 的產出、授權檔、`install.ps1` 與 `package/` 的檔案包成 `dist/te.ime-<版本>-windows.zip`（ADR-0016） |
| `frontends/windows/package/` | 發佈 zip 裡給使用者的檔案：`install.cmd`、`uninstall.cmd`（要求系統管理員權限後執行 `install.ps1`）、`README.txt`（安裝說明，打包時填入版本） |
| `frontends/windows/src/lib.rs` | 模組宣告；鍵位對應以外的模組只在 Windows 編譯 |
| `frontends/windows/src/keymap.rs` | virtual-key → `KeyEvent`（US 鍵位、左右 Shift、數字鍵盤）與測試 |
| `frontends/windows/src/com.rs` | DLL 進入點、class factory、panic 攔截（`guard`）、`Apartment` 包裝 |
| `frontends/windows/src/guids.rs` | CLSID、profile、模式 compartment、組字顯示屬性的 GUID 與語言代碼 |
| `frontends/windows/src/register.rs` | `regsvr32` 註冊：COM 伺服器、TSF profile、類別 |
| `frontends/windows/src/edit.rs` | edit session 與組字操作（送出、顯示、清除、結束、組字底線）、組字與游標的螢幕位置 |
| `frontends/windows/src/tip.rs` | TSF text service：引擎（掛上內建詞庫與英文詞表）、啟用、按鍵過濾與處理、焦點、組字終止、模式與開關 compartment、顯示屬性 provider |
| `frontends/windows/src/compartment.rs` | 整數 compartment 的讀寫（模式、鍵盤開關、停用旗標） |
| `frontends/windows/src/variant.rs` | `VT_I4` VARIANT 的建立與讀取 |
| `frontends/windows/src/display.rs` | 組字底線的顯示屬性（info、列舉、atom、套用與清除） |
| `frontends/windows/src/hint.rs` | 讀音提示框與模式切換通知的浮動視窗（不搶焦點、依主題配色、限制在螢幕工作區） |
| `frontends/windows/src/langbar.rs` | 工作列輸入指示器的中／英按鈕（`GUID_LBI_INPUTMODE`）：左鍵切換、右鍵選單、輸入法關閉時的顯示、焦點變動時重新同步 |
| `frontends/windows/src/icon.rs` | 執行時繪製的中／英圖示（依工作列深淺色與 DPI）、讀取主題設定與登錄值 |
| `frontends/windows/src/logger.rs` | runtime log：寫到 `OutputDebugString`，等級來自目前使用者登錄值 `LogLevel`，DLL 不寫檔 |

## 詞庫資料

| 路徑 | 用途 |
| --- | --- |
| `data/mcbopomofo/` | 小麥注音 `Source/Data` 的資料檔，原樣保存（MIT，commit `d2ab27f`；ADR-0010） |
| `data/mcbopomofo/README.md` | 來源、commit、取得日期、各檔 SHA-256、轉成詞庫的指令與更新步驟 |
| `data/mcbopomofo/LICENSE.txt` | 上游的 MIT 授權全文 |
| `data/mcbopomofo/BPMFBase.txt` | 字級讀音 |
| `data/mcbopomofo/BPMFMappings.txt` | 詞與注音 |
| `data/mcbopomofo/phrase.occ` | 詞的語料出現次數（子字串計數） |
| `data/scowl/` | SCOWLv2 以上游 `scowl` 工具產生的美式英文詞表，原樣保存（`LicenseRef-SCOWL`，tag `rel-2026.02.25`；size 50 由 `te-data` 轉成小寫後嵌入，供 ADR-0019 切分） |
| `data/scowl/README.md` | 來源、commit、產生指令與環境、各檔行數與 SHA-256、更新步驟 |
| `data/scowl/Copyright` | 上游的授權檔原文（主聲明與 UKACD、澳洲英文、WordNet 的聲明及適用範圍） |
| `data/scowl/en_US-35.txt` | size 35 的美式詞表（最常用，43,920 行） |
| `data/scowl/en_US-50.txt` | size 50 的美式詞表（含 size 35，88,952 行） |
| `data/scowl/en_US-60.txt` | size 60 的美式詞表（含 size 50，109,905 行） |

## 開發環境與腳本

| 路徑 | 用途 |
| --- | --- |
| `docker/linux-dev/Dockerfile` | Ubuntu 24.04 開發容器（Rust、cbindgen、IBus／Fcitx5 開發套件，非 root） |
| `scripts/linux-deps.sh` | Linux 建置依賴（容器與 CI 共用） |
| `scripts/linux-check.sh` | 一鍵驗證：fmt、clippy、test、header、建置、安裝（含授權檔）、煙霧測試 |
| `scripts/linux-package.sh` | 以 CPack 建出 `te-ime-ibus`、`te-ime-fcitx5` 兩個 `.deb` 到 `dist/linux/`，列出欄位與內容（ADR-0016） |
| `scripts/logtool.py` | 紀錄工具：新增 devlog／ADR／issue、重建索引、檢查 |
| `.githooks/pre-commit` | 選用的 commit 前檢查（`git config core.hooksPath .githooks`） |
| `.github/workflows/ci.yml` | CI：文件檢查、三平台核心測試、三平台 bench（不擋合併，結果在 job summary）、Linux 前端、macOS 前端、Windows 前端（建置與註冊） |
| `.github/workflows/release.yml` | 發佈：`v*` tag 時檢查版本、release notes 與 CHANGELOG，建置三平台安裝檔並各自安裝測試，再發佈 GitHub Release（附 `SHA256SUMS`）；手動執行時只建置與測試（ADR-0016） |
| `.github/ISSUE_TEMPLATE/` | GitHub issue 表單（問題回報、功能建議）與聯絡連結（安全漏洞、開發準則） |
| `.github/pull_request_template.md` | PR 範本：做了什麼、驗證狀態、未驗證項目、檢查清單 |
| `.vscode/extensions.json` | 建議的 VS Code 擴充套件 |
| `.vscode/settings.json` | 共用的 VS Code 設定 |

## 文件

| 路徑 | 用途 |
| --- | --- |
| `docs/README.md` | 文件索引與紀錄機制 |
| `docs/SITEMAP.md` | 本檔 |
| `docs/planning/requirements.md` | 需求規格：模式、功能清單、macOS 差異、非功能需求 |
| `docs/planning/roadmap.md` | 里程碑與完成條件 |
| `docs/architecture/overview.md` | 架構、資料流、C ABI 規則、建置與測試 |
| `docs/architecture/logging.md` | runtime log 規格與各平台查看方式 |
| `docs/data-sources.md` | 詞庫資料來源登記表 |
| `docs/adr/` | 架構決策紀錄（索引在 `docs/adr/README.md`） |
| `docs/adr/0010-m2-dictionary-sources.md` | ADR-0010：M2 詞庫來源，採小麥注音三個資料檔（MIT）與 CNS11643 屬性資料（OGDL），不採用的來源與殘留風險 |
| `docs/adr/0011-dictionary-format-and-conversion.md` | ADR-0011（提議中）：音節編碼、來源格式、唯讀二進位詞庫、unigram 最佳路徑、引擎整合、`te-dict` |
| `docs/adr/0012-mcbopomofo-import.md` | ADR-0012：小麥注音資料的匯入規則（讀音正規化、長度權重、多音字依詞分配次數） |
| `docs/adr/0013-builtin-dictionary.md` | ADR-0013（提議中）：內建詞庫在建置時轉換並嵌入二進位，`te_engine_new` 與 Windows 前端預設掛上 |
| `docs/adr/0014-candidates-and-correction.md` | ADR-0014（提議中）：組字游標、候選針對的字、候選清單的按鍵、固定選字、核心 API |
| `docs/adr/0015-conversion-evaluation-and-latency.md` | ADR-0015（提議中）：轉換評測集、每鍵延遲的量法與 P99 < 5 ms 目標、不用 criterion、基準數字與錯誤類型 |
| `docs/adr/0016-beta-release-packaging.md` | ADR-0016（提議中）：Beta 發佈的安裝檔格式、版本號來源、release workflow、未簽章與只由 CI 建置的理由 |
| `docs/adr/0017-smart-english-detection.md` | ADR-0017（已接受）：智慧注音／英文判斷的讀音前綴規則、英文段、智慧模式取消同格取代、碰撞時取注音、只有英文的組字在 Space 時送出 |
| `docs/adr/0018-space-after-chinese.md` | ADR-0018（已接受）：智慧模式組字中、沒有未完成的按鍵時，Space 在游標處加入空白到組字區 |
| `docs/adr/0019-split-english-before-zhuyin.md` | ADR-0019（已接受）：以 SCOWL size 50 詞表，在英文或數字後直接接注音時切開；排除只有數字鍵、裸聲母、Space 結束的單鍵音節；Backspace 還原（決策 4，已由 ADR-0021 取代） |
| `docs/adr/0021-zhuyin-after-english.md` | ADR-0021（已接受）：智慧模式的 Shift+字母一律加入組字區的英文段（大寫開頭的字後面可以接注音）、切分後的 Backspace 刪掉切下來的中文字、英文段結尾像音節時顯示讀音提示；部分取代 ADR-0003、ADR-0017、ADR-0019 |
| `docs/issues/` | 問題與待確認事項（索引在 `docs/issues/README.md`） |
| `docs/releases/` | 每個版本的 GitHub Release 說明（`v<版本>.md`，release workflow 以它當 release notes） |
| `docs/devlog/` | 開發日誌（索引在 `docs/devlog/README.md`） |
| `docs/research/` | 研究報告（索引在 `docs/research/README.md`） |
| `docs/research/11-dictionary-sources.md` | 研究 11：M2 詞庫來源查證（字音、詞表、詞頻語料的授權與推薦） |
| `docs/research/12-advanced-features-reference.md` | 研究 12：簡繁輸出、emoji、聯想詞、使用者詞庫、候選窗字型與 DPI、自動更新、當機處理在現有輸入法的做法 |
| `docs/research/13-english-wordlist-and-detection.md` | 研究 13：英文詞表 SCOWLv2 的授權與可用形式，英文字與數字在智慧模式的按鍵碰撞分析 |
| `docs/research/14-english-zhuyin-split.md` | 研究 14：英文後直接接注音的切分規則，各種規則的誤切與切對比例、單一字母碰撞與裸聲母 |
