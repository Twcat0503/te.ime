# te.ime

[![CI](https://github.com/Twcat0503/te.ime/actions/workflows/ci.yml/badge.svg)](https://github.com/Twcat0503/te.ime/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

*Zhuyin + English smart input method for Windows, macOS and Linux, modeled on the typing experience of ASUS Smart Input on Windows. Work in progress; documentation is in Traditional Chinese.*

在 Windows、macOS 與 Linux 上提供一致的「華碩智慧輸入法」式注音＋英文體驗：預設的智慧模式不用切換就能中英混打，單按 Shift 切換純英文。

> **狀態：第一個測試版 [v0.1.0-beta.1](https://github.com/Twcat0503/te.ime/releases)，還不建議日常使用。** 內建小麥注音資料建成的詞庫，打完聲調轉成中文，可以選字與逐字修正；Windows 已在記事本實機打字，Linux 與 macOS 還沒在實機打過字；macOS 還沒有候選窗；還沒有中英自動判斷。

## 下載與平台

安裝檔在 [GitHub Releases](https://github.com/Twcat0503/te.ime/releases)，安裝步驟寫在每個版本的說明裡。安裝檔都沒有程式碼簽章，Windows 與 macOS 會跳出警告。

| 平台 | 前端 | 安裝檔 | 狀態 |
| --- | --- | --- | --- |
| Windows 10 22H2+／11（x64） | TSF 輸入法（Rust） | zip（`install.cmd`） | 記事本實機打字通過；其他應用程式與部分項目待測（[ISSUE-0010](docs/issues/0010-windows-frontend-hands-on.md)） |
| Ubuntu 24.04+（GNOME） | IBus engine | `te-ime-ibus` `.deb` | 建置、安裝與煙霧測試通過，未實機打字 |
| KDE Plasma 等 | Fcitx5 addon | `te-ime-fcitx5` `.deb` | 建置、安裝與煙霧測試通過，未實機打字 |
| macOS 13+（Apple Silicon） | InputMethodKit | `.pkg` | CI 建置與安裝通過，未實機打字（[ISSUE-0002](docs/issues/0002-macos-frontend-unverified.md)） |

## 設計

- **和華碩相同的打字方式**：未完成的讀音先顯示原始按鍵（`5k`），旁邊提示讀音（ㄓㄜ），加上聲調才轉成中文；CapsLock 只讓英文變大寫，注音照樣可打。
- **共用核心**：所有輸入行為寫在 Rust（`core/`），三個平台跑同一套 golden 測試。
- **原生薄殼**：各平台只用官方輸入法框架，不常駐額外 daemon。
- **不連網、不記錄輸入內容**；詞庫只用授權清楚的資料。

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

## 授權

[Apache License 2.0](LICENSE)。詞庫等資料的授權另行標示（[資料來源登記表](docs/data-sources.md)）。

## 聲明

te.ime 是獨立的開源專案，與華碩電腦（ASUS）無關，也未獲其授權或背書。「華碩」與「ASUS」是其所有者的商標，本專案提及只為說明想重現的打字體驗；程式碼與資料不含華碩的任何內容。
