# te.ime

[![CI](https://github.com/Twcat0503/te.ime/actions/workflows/ci.yml/badge.svg)](https://github.com/Twcat0503/te.ime/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

*Chinese/English smart input method (Zhuyin + English) for Windows, macOS and Linux: Smart Zhuyin types mixed Chinese and English without switching, with developer Code mode for IDEs and terminals, customizable key bindings, 41-key Zhuyin layouts, punctuation presets, and English word candidates/completion. Plugins (data packs and the cross-device sync plugin `te-sync`) are installed separately from the settings window; each release attaches their `.zip` files. In beta and not ready for daily use; documentation is in Traditional Chinese.*

在 Windows、macOS 與 Linux 上行為一致的中英智慧輸入法：預設的智慧注音不用切換就能中英混打，單按 Shift 切換英文；內建開發者 Code 模式（依前景 IDE／終端機與自訂清單自動切換），並可自訂按鍵、41 鍵注音鍵盤、標點風格與英文單字選詞。外掛（資料包、跨裝置同步 `te-sync`）不放進安裝檔，在設定視窗另外安裝，每個版本另附外掛的 `.zip`。

> **狀態：第十三個測試版 [v0.1.0-beta.13](https://github.com/Twcat0503/te.ime/releases)，還不建議日常使用。** 三個平台都可以中英混打、選字並記住選過的字，在設定視窗改按鍵、匯出與匯入設定、安裝外掛與檢查更新（Windows 與 macOS 可以直接下載並安裝）。Windows 與 macOS 已在實機打過字；Linux 的 IBus 與 Fcitx5 只在虛擬螢幕上打過，還沒在真的桌面測試；Windows 的遊戲模式修正了在 Minecraft 26.3 遊玩中跳出候選窗的問題，還沒在遊戲裡確認。各平台測到哪裡見下表，所有設定項目見[設定說明](docs/settings.md)。
>
> **已知問題**：macOS 登入時系統太忙的話，te.ime 可能完全打不了字，登出再登入就會恢復（[處理方式](docs/settings.md#有問題時)）。修正會放進下一個測試版。

## 下載與平台

安裝檔在 [GitHub Releases](https://github.com/Twcat0503/te.ime/releases)，安裝步驟寫在每個版本的說明裡。「te.ime 開發版」是每次改動原始碼後自動建置的版本，可能排在最上面；它沒有經過實機測試，說明裡也沒有安裝步驟，一般請選標題是「te.ime」加版本號的版本。安裝檔都沒有程式碼簽章，Windows 與 macOS 會跳出警告。

下一個測試版會加上這些，現在只有開發版有：可選的「中英之間加空白」（`你 iPhone 好`，預設關閉）、Windows 的「已安裝的應用程式」裡可以移除 te.ime、Windows 擋下新版時自動換回原本的版本，以及 macOS 更新前提醒要登出再登入（[變更紀錄](CHANGELOG.md)）。

| 平台 | 前端 | 安裝檔 | 狀態 |
| --- | --- | --- | --- |
| Windows 10 22H2+／11（x64） | TSF 輸入法（Rust） | zip（`install.cmd`） | 實機打過：中英混打、標點與全半形、選字與記住的詞、英文候選與補全、數字、含數字的縮寫、倚天 41 與 IBM 鍵盤，以及 32 位元與不支援 TSF 的應用程式；設定視窗與同步也操作過，也從設定視窗更新過。遊戲模式的修正只在模擬遊戲的測試視窗確認過，還沒在 Minecraft 裡確認（[ISSUE-0021](docs/issues/0021-minecraft-shift-toggles-mode.md)）；自訂按鍵與 Code 模式只測過一部分（[ISSUE-0010](docs/issues/0010-windows-frontend-hands-on.md)） |
| Ubuntu 24.04+（GNOME） | IBus engine | `te-ime-ibus` `.deb` | 容器與 CI 的建置、安裝與測試通過；在容器的虛擬螢幕（X11）以真的 IBus 打過 93 個案例，設定視窗也操作過。還沒測：真的 GNOME 桌面、Wayland 與實體鍵盤（[ISSUE-0015](docs/issues/0015-linux-frontends-hands-on.md)） |
| KDE Plasma 等 | Fcitx5 addon | `te-ime-fcitx5` `.deb` | 容器與 CI 的建置、安裝與測試通過；在容器的虛擬螢幕（X11）以真的 Fcitx5 打過 93 個案例，設定視窗也操作過。還沒測：真的 KDE 桌面、Wayland 與實體鍵盤（[ISSUE-0015](docs/issues/0015-linux-frontends-hands-on.md)） |
| macOS 13+（Apple Silicon） | InputMethodKit | `.pkg` | 實機打過：中英混打、候選窗、標點與全半形（含 Mac 標點）、選字與記住的詞、英文候選與補全、數字與自訂按鍵、大千／倚天 41／IBM 鍵盤；設定視窗的錄製按鍵、匯出與匯入、外掛目錄與同步也操作過。beta.13 從設定視窗更新過，登入後遇到一次打不了字（[ISSUE-0035](docs/issues/0035-macos-login-no-keys.md)），重新啟動後正常。beta.12 的 `.pkg` 已實際安裝，並重測中英混打、英文補全、倚天 41、IBM 與自訂的注音鍵盤，以及一部分的錄製按鍵；Mac 標點、匯出與匯入在 beta.11 測過。Code 模式在 VS Code 與終端機打過：beta.12 在 VS Code 組字中打右引號或右括號會多出一個，beta.13 已修正（[ISSUE-0026](docs/issues/0026-code-mode-closing-pair.md)）。還沒測：Xcode、JetBrains 等其他 IDE 的 Code 模式、實體鍵盤的錄製（[ISSUE-0002](docs/issues/0002-macos-frontend-unverified.md)、[ISSUE-0008](docs/issues/0008-macos-keys-shortcuts-mode.md)） |

## 設計

- **不用切換的中英混打**：智慧注音自己判斷注音或英文（含單一裸聲母加 Space 自動當英文），支援英文段按 `↓` 選英文單字與 `Tab`/`→` 自動補全；未完成的讀音先顯示原始按鍵（`5k`），旁邊提示讀音（ㄓㄜ），加上聲調才轉成中文；數字鍵打的數字緊鄰數字、或被空白與英文隔開時維持數字（`1945`、`I have 10 cats`），猜錯時按 ↓ 可以在數字與中文之間改；數字前後的中文參考旁邊的數字選字（`總共 1999 元`、`第2名`）；含數字的縮寫（`GPT4`、`k8s`）加進自訂詞或安裝「開發者縮寫」資料包後保持英文。Windows、Linux 預設 CapsLock 只讓英文變大寫、注音照樣可打，macOS 預設依 Mac 慣例一律打英文（`caps_lock` 可改）。
- **開發者 Code 模式**：獨立於智慧注音／英文雙態切換的疊加層，切入內建 IDE／終端機或自訂應用程式（支援 `*` 萬用字元與單一應用程式的 `:smart`/`:english`）自動開啟，停用自動成對括號攔截、保護識別字 token（`user_id`、`std::`、`a->`）、支援無組字時按 `Esc` 退回英文，並可於選單就地釘選或透過三個平台原生的應用程式選擇器管理清單。
- **遊戲模式**（Windows）：在 Minecraft 裡蹲下（Shift）不會切換中英，按 `/` 打開的聊天是英文，其他文字欄位是智慧注音，不必切到其他輸入法（[設定說明](docs/settings.md)）。
- **跨裝置同步**：同步外掛 `te-sync` 在多台裝置之間同步設定、自訂詞與記住的詞（包括清除），經由你自己的雲端硬碟資料夾或自架 hub（支援 Cloudflare Worker），上傳前加密，不需要帳號（[hub 架設說明](docs/sync-hub.md)、[ADR-0028](docs/adr/0028-sync-plugin.md)；選用外掛，不放進安裝檔，裝好後在設定視窗設定）。
- **完整客製化**：三個平台皆有五分頁設定介面，可自訂動作按鍵（都可以錄製，設定可以匯出與匯入）、選字鍵與候選窗行為、41 鍵注音鍵盤（大千、倚天 41、IBM 與自訂鍵位）與標點風格（含 macOS 預設 `mac` 風格與單鍵覆寫），同時保留原本的預設行為。
- **共用核心與原生薄殼**：所有輸入行為寫在 Rust（`core/`）並跑同一套 golden 測試；各平台只用官方輸入法框架，不常駐額外 daemon。
- **隱私與乾淨資料**：輸入法本體不連網、log 不記錄輸入內容；詞庫只用授權清楚的資料。
- **本體維持基礎**：額外的詞與功能做成使用者自己選擇安裝的外掛（資料包、程式）。

細節見 [架構總覽](docs/architecture/overview.md)、[需求規格](docs/planning/requirements.md)、[里程碑](docs/planning/roadmap.md)。

## 參與開發

- [CONTRIBUTING.md](CONTRIBUTING.md)：開發準則，包含各平台的環境、常用指令與工作流程。
- [AGENTS.md](AGENTS.md)：專案規則與完成的定義，人與 AI agent 共用。
- [行為準則](CODE_OF_CONDUCT.md)：參與社群的規範（Contributor Covenant 2.1）。
- 回報問題或建議功能請用 [GitHub Issues](https://github.com/Twcat0503/te.ime/issues/new/choose)；安全漏洞依 [SECURITY.md](SECURITY.md) 私下回報。

最快的驗證方式（需要 Docker）：

```sh
docker compose build linux
docker compose run --rm linux
```

文件與紀錄的索引在 [docs/README.md](docs/README.md)；待辦清單在 [TODO.md](TODO.md)；變更紀錄在 [CHANGELOG.md](CHANGELOG.md)。

## 致謝

te.ime 用到、也參考了許多專案與社群的成果，謝謝這些作者與維護者。列出專案不代表它們認可 te.ime。

**靈感**：感謝[華碩智慧輸入法（ASUS Smart Input）](https://www.asus.com/tw/content/smartinput/)。它讓人不必按 Shift 切換，就能把注音和英文打在一起，te.ime 就是從這個想法開始的，也希望在 Windows、macOS 與 Linux 上都能這樣打字。te.ime 是獨立開發的，沒有使用華碩的程式碼或資料，和華碩也沒有合作關係。

**資料**：隨安裝檔散布，授權全文一併附上。

- [小麥注音（McBopomofo）](https://github.com/openvanilla/McBopomofo)：內建詞庫由它的 `BPMFBase.txt`、`BPMFMappings.txt`、`phrase.occ` 轉成（MIT，Mengjuei Hsieh 等貢獻者）。
- [SCOWLv2](https://github.com/en-wl/wordlist)（Kevin Atkinson）：內建英文詞表由它產生的美式詞表轉成。SCOWL 自己的資料來源見 `data/scowl/Copyright`。

**前後文的語料**：內建詞庫的前後文選詞（詞 bigram，[ADR-0031](docs/adr/0031-word-bigram.md)）由下列來源斷詞後統計詞對，原文不放進 repo，詞對檔以 CC BY 4.0 釋出並隨安裝檔附上授權檔；登記與審查見[資料來源登記表](docs/data-sources.md)，本機實驗的結果見[研究 16](docs/research/16-bigram-experiment.md)。

- [Tatoeba](https://tatoeba.org) 的貢獻者：中文句子（[CC BY 2.0 FR](https://creativecommons.org/licenses/by/2.0/fr/)），斷詞後統計詞對。
- [Mozilla Common Voice](https://commonvoice.mozilla.org)：zh-TW 的 Sentence Collector 句子（CC0）。
- [維基新聞](https://zh.wikinews.org)：中文維基新聞的文章（[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)；2025-01-30 以前的文字為 CC BY 2.5），斷詞後統計詞對。
- 行政院 2026 行政院即時新聞：此開放資料依政府資料開放授權條款 (Open Government Data License) 進行公眾釋出，使用者於遵守本條款各項規定之前提下，得利用之。政府資料開放授權條款：<https://data.gov.tw/license>

**設計參考**：以下專案 te.ime 只參考設計與行為，沒有複製程式碼（專案規則：開源專案只參考設計，見 [AGENTS.md](AGENTS.md)）。除了上面列出的資料，也沒有使用它們的詞庫或詞頻；[資料來源登記表](docs/data-sources.md)把 vChewing 的詞頻資料與 libchewing-data 列為禁用。

- 小麥注音：詞圖加語言模型的轉換思路、詞頻的長度加權、標準鍵盤的中文標點、macOS 的 CapsLock 慣例、macOS 提示框與游標位置的做法。
- [vChewing（威注音）](https://github.com/vChewing/vChewing-macOS)：macOS 輸入法的做法，例如 CapsLock 慣例與輸入方式的圖示。
- [新酷音（libchewing）](https://codeberg.org/chewing/libchewing)與它的 Windows 版 windows-chewing-tsf：標準鍵盤的中文標點、候選清單針對哪些字、Windows 輸入法的按鍵過濾與單按 Shift；前後文（bigram）模型的內插、剪枝與成效（[研究 15](docs/research/15-bigram-corpus.md)）。
- Microsoft 的 TSF 範例 SampleIME（[Windows-classic-samples](https://github.com/microsoft/Windows-classic-samples)）與 PIME：Windows 輸入法的元件組成與做法。
- ibus-chewing、fcitx5-chewing、Rime（librime、Squirrel）、Fcitx5、IBus：熱門輸入法的行為對照，例如單按 Shift 的時間門檻與失焦時送出組字（[研究 07](docs/research/07-popular-ime-behaviors.md)、[研究 08](docs/research/08-focus-out-commit.md)）。
- 微軟注音、Apple 內建注音：微軟注音的候選窗按鍵、Apple 內建注音的 macOS 候選窗外觀與輸入方式圖示。
- Rime 的 plum（東風破）與 Token Monitor：外掛的安裝方式、跨裝置同步的後端（自架 hub、Cloudflare Worker、雲端資料夾）與在本機合併的做法。

**工具與框架**：

- Rust 的 `log` 與 [windows-rs](https://github.com/microsoft/windows-rs)（Windows 前端，Microsoft 維護；含它依賴的 `syn`、`quote`、`proc-macro2`、`unicode-ident`）。
- [RustCrypto](https://github.com/RustCrypto) 的 `argon2` 與 `chacha20poly1305`（含它們依賴的 crate）：同步外掛 `te-sync` 在上傳前加密。[miniz_oxide](https://github.com/Frommi/miniz_oxide)（含 `adler2`）：`te-plugin` 解壓外掛的 `.zip`。
- [cbindgen](https://github.com/mozilla/cbindgen)：產生 C header。[Corrosion](https://github.com/corrosion-rs/corrosion)：在 CMake 裡建置 Rust。
- 輸入法框架：Linux 的 [IBus](https://github.com/ibus/ibus) 與 [Fcitx5](https://github.com/fcitx/fcitx5)、macOS 的 InputMethodKit、Windows 的 Text Services Framework。
- 行為準則改編自[貢獻者公約（Contributor Covenant）](https://www.contributor-covenant.org) 2.1。

## 授權

[Apache License 2.0](LICENSE)。內建詞庫由小麥注音的資料轉成（MIT），前後文詞對檔以 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 釋出，內建英文詞表由 SCOWLv2 產生；三者的授權檔（`data/mcbopomofo/LICENSE.txt`、`data/bigram/LICENSE.txt`、`data/scowl/Copyright`）隨每個安裝檔附上，標示見 [NOTICE](NOTICE)（[ADR-0031](docs/adr/0031-word-bigram.md)）。資料的授權另行標示（[資料來源登記表](docs/data-sources.md)）。

## 聲明

te.ime 是獨立的開源專案。文件與研究紀錄提到的其他輸入法與商標屬於其所有者，te.ime 與它們沒有關係，也未獲授權或背書；除了上方「致謝」列出、依授權使用的資料，程式碼與資料不含它們的內容。
