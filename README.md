# te.ime

[![CI](https://github.com/Twcat0503/te.ime/actions/workflows/ci.yml/badge.svg)](https://github.com/Twcat0503/te.ime/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

*Chinese/English smart input method (Zhuyin + English) for Windows, macOS and Linux: Smart mode types mixed Chinese and English without switching. Syncing learned words and dictionaries across devices is an optional plugin that is not in the installers yet, and deeper customization (key bindings, Zhuyin layouts, punctuation, English word selection) is decided but not implemented. In beta and not ready for daily use; documentation is in Traditional Chinese.*

在 Windows、macOS 與 Linux 上行為一致的中英智慧輸入法：預設的智慧模式不用切換就能中英混打，單按 Shift 切換純英文；記住的詞與詞典可以跨裝置同步，按鍵、注音鍵盤配置與標點可以照自己的習慣自訂。同步與進階的自訂還在進行中，現況見下方。

> **狀態：第五個測試版 [v0.1.0-beta.5](https://github.com/Twcat0503/te.ime/releases)，還不建議日常使用。** 內建小麥注音資料建成的詞庫，打完聲調連前後文轉成中文，可以選字與逐字修正；智慧模式會自己判斷注音或英文，也能打中文標點，標點可以切換全形或半形。會記住在候選窗選過的詞、可以在組字區直接加自訂詞，也能用資料包，三個平台都有設定畫面。Windows 已在記事本實機打字；macOS 用從原始碼建置的開發版在一台 Apple Silicon Mac 上打過字，但發佈的 `.pkg` 還沒在 Mac 上裝過；Linux 的 IBus 與 Fcitx5 還沒在桌面上實機打過字。跨裝置同步的 `te-sync` 外掛（[ADR-0028](docs/adr/0028-sync-plugin.md)，提議中）目前是命令列程式，還沒放進安裝檔；每個動作的按鍵、快捷鍵錄製、注音鍵盤配置、自訂標點與英文單字選詞（[ADR-0035](docs/adr/0035-keymap-actions-and-presets.md)～[ADR-0038](docs/adr/0038-english-word-selection.md)）已決定、尚未實作，現在能調整的是[設定說明](docs/settings.md)列的 12 個設定。

## 下載與平台

安裝檔在 [GitHub Releases](https://github.com/Twcat0503/te.ime/releases)，安裝步驟寫在每個版本的說明裡。安裝檔都沒有程式碼簽章，Windows 與 macOS 會跳出警告。

| 平台 | 前端 | 安裝檔 | 狀態 |
| --- | --- | --- | --- |
| Windows 10 22H2+／11（x64） | TSF 輸入法（Rust） | zip（`install.cmd`） | 記事本實機打字通過（含中英自動判斷、英文後接注音、中文標點、記住選過的詞、全形／半形標點與快捷鍵、標記片段）；其他應用程式與部分項目待測（[ISSUE-0010](docs/issues/0010-windows-frontend-hands-on.md)） |
| Ubuntu 24.04+（GNOME） | IBus engine | `te-ime-ibus` `.deb` | 建置、安裝與煙霧測試通過，設定視窗在虛擬螢幕上操作過；未實機打字 |
| KDE Plasma 等 | Fcitx5 addon | `te-ime-fcitx5` `.deb` | 建置、安裝與煙霧測試通過，設定視窗在虛擬螢幕上操作過；未實機打字 |
| macOS 13+（Apple Silicon） | InputMethodKit | `.pkg` | 開發版（`build.sh --install`）在一台 Mac 上實機打字：組字、候選窗、讀音提示框、組字中 ⌘A、英文後接注音、Shift+字母、Shift+`,` 與 Shift+`1` 的中文標點、記住選過的詞、自訂詞、設定視窗、全形／半形標點與快捷鍵、標記片段、前後文轉換正常，檢查清單的其餘項目未跑；`.pkg` 只在 CI 安裝測試過（[ISSUE-0002](docs/issues/0002-macos-frontend-unverified.md)、[ISSUE-0008](docs/issues/0008-macos-keys-shortcuts-mode.md)） |

## 設計

- **不用切換的中英混打**：智慧模式自己判斷注音或英文；未完成的讀音先顯示原始按鍵（`5k`），旁邊提示讀音（ㄓㄜ），加上聲調才轉成中文。Windows、Linux 預設 CapsLock 只讓英文變大寫、注音照樣可打，macOS 預設依 Mac 的慣例一律打英文（`caps_lock` 可以改）。
- **跨裝置同步**：同步外掛 `te-sync` 在多台裝置之間同步設定、自訂詞與記住的詞（包括清除），經由你自己的雲端硬碟資料夾或自架的 hub，上傳前加密，不需要帳號（[ADR-0028](docs/adr/0028-sync-plugin.md)，提議中；命令列程式，還沒放進安裝檔）。
- **可以自訂**：目前有 12 個設定（中英切換用哪個 Shift、CapsLock、全形／半形標點與切換快捷鍵、字級等）；每個動作的按鍵與快捷鍵錄製、注音鍵盤配置、自訂標點與英文單字選詞已決定、尚未實作（ADR-0035～0038）。預設行為不因此改變。
- **共用核心**：所有輸入行為寫在 Rust（`core/`），三個平台跑同一套 golden 測試。
- **原生薄殼**：各平台只用官方輸入法框架，不常駐額外 daemon。
- **輸入法本體不連網、log 不記錄輸入內容**；記住的詞存在本機的 te.ime 資料夾，只有自己裝了同步外掛時才會加密後傳到其他裝置；詞庫只用授權清楚的資料。
- **本體維持基礎**：額外的詞與功能做成使用者自己選擇安裝的外掛（資料包、獨立程式）。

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
- [cbindgen](https://github.com/mozilla/cbindgen)：產生 C header。[Corrosion](https://github.com/corrosion-rs/corrosion)：在 CMake 裡建置 Rust。
- 輸入法框架：Linux 的 [IBus](https://github.com/ibus/ibus) 與 [Fcitx5](https://github.com/fcitx/fcitx5)、macOS 的 InputMethodKit、Windows 的 Text Services Framework。
- 行為準則改編自[貢獻者公約（Contributor Covenant）](https://www.contributor-covenant.org) 2.1。

## 授權

[Apache License 2.0](LICENSE)。內建詞庫由小麥注音的資料轉成（MIT），前後文詞對檔以 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 釋出，內建英文詞表由 SCOWLv2 產生；三者的授權檔（`data/mcbopomofo/LICENSE.txt`、`data/bigram/LICENSE.txt`、`data/scowl/Copyright`）隨每個安裝檔附上，標示見 [NOTICE](NOTICE)（[ADR-0031](docs/adr/0031-word-bigram.md)）。資料的授權另行標示（[資料來源登記表](docs/data-sources.md)）。

## 聲明

te.ime 是獨立的開源專案。文件與研究紀錄提到的其他輸入法與商標屬於其所有者，te.ime 與它們沒有關係，也未獲授權或背書；除了上方「致謝」列出、依授權使用的資料，程式碼與資料不含它們的內容。
