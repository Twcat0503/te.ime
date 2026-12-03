# 02 Linux IME 框架研究（te.ime，Linux 側）

- 研究日期：2026-12-03
- 範圍：Linux（Ubuntu 優先，兼顧其他發行版）的 IME 框架、引擎開發方式、既有注音引擎、打包與測試。macOS 與轉換引擎核心由另一位研究者負責，本文不涉及。
- 標示規則：**[已驗證]** 表示已開啟來源頁面或搜尋摘要確認，並附 URL；**[推論]** 表示由前述事實推得，尚未直接驗證；**[未確認]** 表示查無可靠來源。
- 注意：多數 WebFetch 結果來自 AI 摘要，版本號與日期應在動工前對照原始 release 頁面再確認。部分 GitHub 頁面回傳 404 或 403，相關項目已標示。

---

## 摘要

**結論**

1. **Ubuntu 26.04 LTS 預設 IBus**，Fcitx5 為可選替代。[已驗證] 來源：https://ubuntu.fan/docs/desktop-use/basics/input-method （內容明示「Ubuntu 26.04 支持兩種主流中文輸入法框架：IBus（默認）和 Fcitx5」）。Ubuntu 26.04 的桌面 session 僅跑 Wayland。[已驗證] https://documentation.ubuntu.com/release-notes/26.04/summary-for-lts-users/
2. **Fcitx5 的 Wayland 與 KDE 支援較成熟**，有 zwp_input_method_v2 frontend、popup candidate window，也有現成的 Zhuyin 引擎（fcitx5-chewing、fcitx5-mcbopomofo）。[已驗證] https://fcitx-im.org/wiki/Using_Fcitx_5_on_Wayland
3. **GNOME 上 Fcitx5 需要額外處理**：GNOME 的 input method 側走 IBus D-Bus 協定，需要替換 ibus-daemon 或安裝 Kimpanel extension，且 popup candidate window 無法顯示在 gnome-shell UI 之上。[已驗證] 同上來源。
4. **IBus 在 GNOME 是內建整合路徑**（GNOME 3.6 起即有 input indicator 與 IBus 設定整合）。[已驗證，較舊來源] https://help.gnome.org/misc/release-notes/3.6/i18n-ibus.html

**建議（推論）**

- **第一優先：IBus frontend**。理由：Ubuntu 預設即 IBus，GNOME Wayland（Ubuntu 預設 session）開箱即用，使用者不需切換框架；GNOME 上不需要 Kimpanel 之類 workaround。
- **第二優先：Fcitx5 frontend**。理由：KDE Plasma 與多數非 GNOME Wayland 合成器上的候選窗與 Fcitx5 整合較好；C++ addon API 完整（含 InputMethodEngineV2/V3/V4）；生態上已有兩個 Zhuyin 參考實作。
- **共用核心**：建議把注音轉換與按鍵狀態機寫成與框架無關的核心函式庫（以 C ABI 暴露，語言可用 C/C++/Rust），兩個 frontend 只做 key event 與 candidate/preedit 的轉接。Rust 可行，但 IBus 與 Fcitx5 目前都沒有成熟的 Rust engine binding（見第 3 節），因此 frontend 層仍需 C/C++（或 IBus 的 Python/GObject）。
- 若必須只選一個先做：Ubuntu 優先的專案目標下，**先做 IBus**；若主要使用者是 KDE / Fedora KDE / 非 GNOME 桌面，則先做 Fcitx5。

**主要風險**

- Wayland 候選窗定位：Wayland 原生 client 無法任意定位 popup，GNOME 上 Fcitx5 popup 無法覆蓋 shell UI。[已驗證]
- KWin 對 input-method-v2 的支援狀態來源互相矛盾（見第 2 節），需實機驗證。[未確認]
- Flatpak 應用程式的 IBus 支援有限（portal 只允許 CreateInputContext 等少數方法）。[已驗證，論壇與 Bug 來源]
- Electron / Chromium 需要特定旗標（`--enable-wayland-ime`、`--wayland-text-input-version`），且 text-input-v1 不穩定。[已驗證]
- 既有 Zhuyin 引擎（ibus-chewing、fcitx5-chewing、fcitx5-mcbopomofo）已覆蓋部分市場，需要明確定義 te.ime 的差異化（例如 ASUS 式 UX 與 Microsoft Bopomofo 行為相容）。[推論]

---

## IBus vs Fcitx5 比較表

| 面向 | IBus | Fcitx5 | 來源 / 狀態 |
| --- | --- | --- | --- |
| Ubuntu 26.04 預設 | 是（預設） | 否（可選，`im-config -n fcitx5`） | [已驗證] ubuntu.fan |
| Fedora | GNOME 版預設已配置；KDE 版使用者常需手動設定 | 社群認為 KDE 上整合較好，但未見官方預設變更 | [已驗證，社群來源] discussion.fedoraproject.org；[未確認] Fedora 官方是否變更 |
| Fedora 44 版本 | IBus 1.5.34 | — | [已驗證] Fedora 44 release notes（搜尋摘要） |
| KDE Plasma | 可用，但有 Ctrl+Space、Backspace repeat、Shift stuck 等 Bug | 建議搭配 KWin 直接啟動（virtual keyboard KCM） | [已驗證] bugs.kde.org 多個 bug；[已驗證] fcitx wiki |
| GNOME Wayland | 內建整合（shell input indicator） | 需替換 ibus-daemon 或裝 Kimpanel；popup 無法覆蓋 shell UI | [已驗證] fcitx wiki |
| 版本（最新見到的） | 1.5.35（Debian tracker 顯示 2026-11-09 進入 unstable）；1.5.34 於 2026 年 5 月進入 testing | 5.1.23（Debian tracker 2026-09-30 進入 testing）；5.1.20 起有 KWin crash 相容性警告 | [已驗證，套件追蹤站] — 上游 release 頁面需再確認 |
| Ubuntu resolute 套件版本 | ibus 1.5.34~rc2-1（搜尋摘要）| fcitx5 5.1.19-1 於 2026-03 進入 resolute-proposed | [已驗證] packages.ubuntu.com、lists.snapcraft.io |
| 引擎 API | C/GObject，`IBusEngine` virtual methods；另有 Python（PyGObject）路徑 | C++，`InputMethodEngine` 系列（V2/V3/V4） | 見第 4 節 |
| 設定 / UI | IBus preferences；candidate window 依 GNOME 內建或 IBus panel | Fcitx5 configtool、Classic UI 或 Wayland 原生候選窗 | [推論] |
| 快捷鍵預設 | Super+Space | Ctrl+Space；左 Shift 切換中英 | [已驗證] ubuntu.fan |
| Flatpak 相容 | 透過 `org.freedesktop.portal.IBus`，只允許有限方法 | Flatpak 版 Fcitx5 可運作，但需系統層框架整合 | [已驗證] 論壇來源，見第 2 節 |
| 社群 Zhuyin 引擎 | ibus-chewing（Ubuntu 26.04 套件 2.1.7-1） | fcitx5-chewing（Ubuntu 26.04 套件 5.1.10-1）、fcitx5-mcbopomofo | [已驗證] packages.ubuntu.com |
| 維護狀態 | 活躍（1.5.x 系列每年多次釋出） | 活躍（5.1.x 系列，2026 年有多次釋出） | [已驗證] |

Arch wiki 的 Fcitx 頁面據搜尋摘要稱「Fcitx 進入 maintenance mode，建議改用 Fcitx5」。[已驗證，但只來自搜尋摘要，WebFetch 遭 Anubis 阻擋，未能讀取原文]

---

## Wayland / X11 現況

### 協定層

| 協定 | 狀態 | 支援情況 | 來源 |
| --- | --- | --- | --- |
| `zwp_input_method_v2`（input-method-unstable-v2） | 屬 wayland-protocols 的 unstable / external 類別；介面版本 1；文件註明「實驗性，可能不向後相容」 | 列為支援：COSMIC、Hyprland 0.57.2、Labwc 0.20.2、niri 26.04、phoc、river、Sway 1.11 等。列為不支援：Mutter 51、Weston、Wayfire、Muffin 6.7.4。**KWin 6.7 在此表標為不支援** | [已驗證] https://wayland.app/protocols/input-method-unstable-v2 |
| `text-input-v3` | 由 GTK 3/4、Mutter、Qt 6.7+ 使用；多數合成器支援，Weston 不支援 | Qt 需 6.8.2 以上才順暢 | [已驗證] fcitx wiki；[已驗證] wayland-protocols hub（搜尋摘要） |
| `text-input-v2` | 僅 KWin 與 Qt 6.7 前使用，未進入 wayland-protocols | — | [已驗證] fcitx wiki |
| `text-input-v1` | KWin 5.27 與 Weston 支援；Chromium 以 `--enable-wayland-ime` 使用，不穩定 | — | [已驗證] fcitx wiki |

**矛盾點（需實機確認）**：wayland.app 把 KWin 6.7 列為不支援 input-method-v2；但 KDE 2025 規劃紀錄稱 KWin「已有 v2 實作」，fcitx wiki 也說 KWin 使用 zwp_input_method_v1/v2 相關路徑。[未確認] 本研究無法判定 Plasma 6.x 的確切行為，建議以 KDE bug tracker 與實機測試為準。

### KDE / KWin

- KWin 負責啟動與管理 input method（稱為 virtual keyboard）。Fcitx5 需由 KWin 啟動，從 tray 的 restart 會失效。[已驗證] fcitx wiki
- 2026 年仍有 KDE bug：IBus Wayland 下 Ctrl+Space 無法切換（2026-01）、Backspace repeat 失效（Bug 514476）、Shift 卡住（Bug 511639）、Fcitx5 修飾鍵問題。[已驗證] bugs.kde.org 與 discuss.kde.org 搜尋摘要
- KWin 不實作 `zwp_virtual_keyboard_manager_v1`，阻擋 Wayland 原生螢幕鍵盤（Bug 512996，2025-12 回報，狀態 REPORTED）。[已驗證] bugs.kde.org
- Fcitx5 5.1.20 release 公告提及新版 KWin 可能導致 fcitx5 在 Wayland 下 crash，建議升級。[已驗證，搜尋摘要]

### GNOME / Mutter

- Ubuntu 26.04 的 GNOME 50 只跑 Wayland，不再提供 X11 session。[已驗證] documentation.ubuntu.com
- GNOME 內建 IBus 整合，Fcitx5 需要替換 ibus-daemon 或使用 Kimpanel。[已驗證] fcitx wiki
- IBus 1.5.34 加入 input-method protocol 的 delete surrounding text 支援，並改善 GNOME Shell 的 pre-edit 與密碼欄位處理。[已驗證，搜尋摘要] Fedora 與 Debian 追蹤站
- GTK 4.20 之後，若未安裝 IBus，GTK4 應用程式在 Wayland 下無法處理 dead key 與 compose sequence（於 GNOME Shell 49 回報）。[已驗證，Arch GitLab 搜尋摘要]
- Mutter 只支援 text-input-v3（論壇說明，Mutter 不支援 text-input-v2）。[已驗證，論壇來源]

### X11

- Ubuntu 26.04 的 GNOME Shell 不再能以 Xorg session 執行；KDE、Xfce、MATE、i3 等仍可用 Xorg session。[已驗證] documentation.ubuntu.com
- X11 上 IBus 與 Fcitx5 皆以 XIM / GTK/Qt im module 運作，候選窗定位較單純。[推論]
- Fcitx5 的 XIM 客戶端 mouse click 問題於 5.1.11 修正。[已驗證] fcitx5 releases

### 已知痛點（彙整）

- **候選窗定位**：Wayland native popup 無法任意定位；Fcitx5 在 GNOME 需 Kimpanel；Chromium 的 popup 位置在 GTK4 im module 下錯誤，需 GNOME + Kimpanel。[已驗證] fcitx wiki
- **Electron / Chromium**：需 `--enable-wayland-ime`；text-input-v3 在 KWin 上有問題，建議改用 `--wayland-text-input-version=1`；Electron（如 VS Code）只支援 `--enable-wayland-ime`。[已驗證] fcitx wiki（頁面最後編修 2025-09-20）
- **Flatpak / Snap**：IBus 客戶端在 Flatpak 內走 `org.freedesktop.portal.IBus`，只允許 `CreateInputContext` 等少數方法；Brave、Joplin 等應用程式可能無法輸入中文。[已驗證，Fedora 論壇與 portal 原始碼註解引用] IME 本身無法以 Flatpak / Snap 形式發佈，需系統層安裝（[推論] 與 IME 必須以 daemon 或 frontend 方式註冊到 session bus 的設計一致）。
- **Qt / GTK**：Qt 6.8.2 前的 text-input 支援不完整；GTK 3/4 原生支援 text-input-v3。[已驗證] fcitx wiki
- **Weston**：不支援 text-input-v3，需 im module。[已驗證]

---

## Engine 開發方式

### Fcitx5（C++ addon）

**發佈與設定**
- Addon 以 `.conf` 檔描述（欄位包含 Type、Name、Library、Category、Configurable 等；細節未能從官方 wiki 直接讀取，因 wiki 頁面回傳 404）。[未確認細節] 需參考 `src/lib/fcitx` 與既有 addon 範例（如 fcitx5-chinese-addons、fcitx5-chewing）。
- Addon 以 C++ 實作，透過 `FCITX_ADDON_FACTORY` 註冊。[推論，來自 Fcitx5 慣例；建議實作前以原始碼為準]

**InputMethodEngine 介面（已驗證）**，來源：https://github.com/fcitx/fcitx5/blob/master/src/lib/fcitx/inputmethodengine.h
- `InputMethodEngine`（基底類別，繼承 AddonInstance）：
  - `keyEvent(entry, KeyEvent&)`：純虛擬函式，必須實作。
  - `activate` / `deactivate` / `reset`：可覆寫，`deactivate` 預設呼叫 `reset`。
  - `filterKey`：接收未被其他 handler 消化的按鍵。
  - `listInputMethods`、`subMode`、`overrideIcon`、per-entry 設定 `get/setConfigForInputMethod`。
- `InputMethodEngineV2`：新增 `subModeIconImpl`、`subModeLabelImpl`（建議覆寫，取代 `overrideIcon`）。
- `InputMethodEngineV3`：新增 `invokeActionImpl`。
- `InputMethodEngineV4`：新增純虛擬 `virtualKeyboardEventImpl`。
- 候選字與 preedit 透過 `InputContext` 與 `InputPanel`、`CandidateList` 操作（名稱來自 Fcitx5 API 慣例，[推論]，未逐一驗證簽章）。

**測試**
- `test/addon` 目錄含約 90 個 `test*.cpp`，並有 `dbus_wrapper.sh`、`xvfb_wrapper.sh`、`testinstance.cpp`。[已驗證] https://github.com/fcitx/fcitx5/tree/master/test
- **未找到名為 `testfrontend` 的目錄或檔案**。[已驗證] 搜尋結果與目錄列表中皆未出現。使用者提到的 `testfrontend` 需要再確認（可能為舊版名稱或其他專案）。[未確認]

**語言綁定**
- 搜尋未找到可靠的 Fcitx5 Python / Rust engine binding。Rust 方面只找到 `fcitx5-dbus`（lib.rs），它是 D-Bus client，不是 addon，最後版本 0.1.4（2024-12）。[已驗證] https://lib.rs/crates/fcitx5-dbus

### IBus（GObject / C，可用 Python）

**已驗證的 API 要點**，來源：https://ibus.github.io/docs/ibus-1.5/IBusEngine.html
- `IBusEngine` 是 input method engine 的抽象基底類別。
- 主要 virtual methods：`process_key_event`（回傳 TRUE 代表已處理）、`focus_in`、`focus_out`、`reset`、`enable`、`disable`、`set_cursor_location`、`set_surrounding_text`、`candidate_clicked`、`page_up`、`page_down`、`cursor_up`、`cursor_down`、`property_activate` 等。
- 輸出函式：`ibus_engine_commit_text`、`update_preedit_text`（含 `_with_mode`）、`update_lookup_table`（含 `_fast` 版本供大表格使用）、show/hide 系列、`register_properties`、`forward_key_event`。
- 相關類別：`IBusEngineDesc`、`IBusComponent`（component XML 描述）、`IBusFactory`、`IBusLookupTable`、`IBusPanelService`、`IBusProperty`。[已驗證，類別清單來自 reference index]
- 註冊流程（component XML + factory + `ibus_main`）在 ibus 原始碼 `src/` 中（含 `ibusengine.c`、`ibusenginesimple.c`、`ibusfactory.c`、`ibuscomponent.c`、`ibusenginedesc.c`）。[已驗證 src 列表：https://github.com/ibus/ibus/tree/master/src] 細節需實際讀取原始碼確認。
- **Python**：`src/python` 目錄存在，PyGObject 路徑可用於快速原型。[推論，未確認 Python engine 範例的完整性]
- **Rust**：未找到 IBus engine 的 Rust binding crate。[已驗證，搜尋無結果]；若要 Rust 核心，需自行以 C ABI 介接 GObject，或以 Python/C 作為 frontend。

### 共用核心的可行性（推論）

- 可行做法：核心（注音音節解析、按鍵狀態機、候選查詢、使用者詞典）寫成無 UI 依賴的函式庫，以 C ABI 暴露。兩個 frontend 各自把 key event / preedit / candidate 轉接到框架 API。
- libchewing 已示範這種架構：同一 C 核心被 ibus-chewing、fcitx5-chewing、Windows TSF、macOS Fcitx5 等多個 frontend 使用。[已驗證] https://github.com/chewing/libchewing
- Rust 核心 + C ABI 可行，但需注意：IBus frontend 須以 C/GObject 或 Python 實作；Fcitx5 frontend 須以 C++ 實作。Rust 只負責核心。
- 注意：Rust 核心若使用 async runtime，需避免與 GLib main loop / Fcitx5 event loop 衝突，建議核心保持同步、無全域 runtime。[推論]

---

## 既有注音引擎比較表

| 名稱 | 倉庫 | 語言 | 授權 | 活躍度 | 架構 | 可借鏡之處 |
| --- | --- | --- | --- | --- | --- | --- |
| libchewing | https://github.com/chewing/libchewing （已遷至 Codeberg） | C 為主，另有 Rust 實作（CMake preset `rust-release`） | LGPL-2.1+（SQLite 為 public domain） | 2,984 commits；頁面 2026 年版權；Codeberg 遷移 [已驗證] | 核心函式庫 + 多個 thin frontend（ibus、fcitx5、Windows TSF、PIME、macOS Fcitx5 等） | 核心與 frontend 分離的典範；C API（`chewing_handle_*` 系列）；`contrib/simple-select.c` 為範例 |
| ibus-chewing | https://github.com/chewing/ibus-chewing （已遷至 Codeberg） | C（[推論]，頁面未標示） | GPL-2.0 | 883 commits；有 CI 與 codecov badge [已驗證] | Meson / CMake；IBus frontend for libchewing | 建置系統與 CI 結構；IBus 端 Zhuyin UX 實作 |
| fcitx5-chewing | 原 URL https://github.com/fcitx-contrib/fcitx5-chewing 回傳 404，[未確認] 目前位置 | C++（[推論]） | GPL-2.0+（搜尋摘要） | Ubuntu resolute 套件 5.1.10-1 [已驗證]；上游近期活動未能確認 | Fcitx5 addon，包 libchewing | Fcitx5 addon 寫法範例；與 libchewing 的綁定方式 |
| fcitx5-mcbopomofo | https://github.com/openvanilla/fcitx5-mcbopomofo | C++ | MIT | 最近 commit 2026-11-16、2026-11-06 [已驗證]；780 commits | CMake；Linux port of McBopomofo，引擎與資料由 macOS 版複製（非共用函式庫） | 最接近 Microsoft Bopomofo 風格的選字行為（Microsoft New Phonetic 風格選字）；已有 Ubuntu 24.04 安裝說明；可參考選字與鍵位（標準、倚天、許氏、倚天 26）設計 |
| ibus-rime / fcitx5-rime（librime） | https://github.com/rime/ibus-rime；https://github.com/fcitx/fcitx5-rime | C（ibus-rime）；fcitx5-rime 語言未標示 | ibus-rime：GPL-3.0+；fcitx5-rime：未標示（有 LICENSES 目錄） | 最近 commit 日期未能取得；ibus-rime 162 commits | librime 核心 + IBus / Fcitx5 frontend；ibus-rime 以 git submodule 固定 librime 與 plum | 透過 Rime schema 支援注音（需確認 schema 名稱與完整度）；schema 分發機制（plum） |
| Rust 相關 | lib.rs `fcitx5-dbus`；`librime-sys`、`rime_api-sys`（FFI） | Rust | — | 最後 release 2024-12（fcitx5-dbus） | D-Bus client / FFI | 可參考 FFI 寫法；無 IBus engine 或 Fcitx5 addon 的 Rust 框架 |

**與 Microsoft Bopomofo 的體驗差距（推論，需實機驗證）**
- 選字鍵與翻頁行為、候選字排序（一般用字 vs 使用者詞頻）、注音鍵盤布局切換（標準、倚天、許氏）、英數切換與 Shift 行為。
- ASUS IME 為 Windows 元件，Linux 上無對應實作，搜尋未找到 Linux 版 ASUS IME 的評價資料。[未確認]

---

## 打包與發佈

### Ubuntu

- Ubuntu 26.04 LTS（resolute）已有 `ibus-chewing 2.1.7-1`、`fcitx5-chewing 5.1.10-1`、`libchewing3 0.11.0-1`。[已驗證] https://packages.ubuntu.com （resolute 搜尋結果）
- Ubuntu 上 IBus 預設套件（`ibus`、`ibus-gtk`、`ibus-gtk3`、`ibus-gtk4`、`ibus-wayland` 等）已存在。[已驗證] packages.ubuntu.com ibus 條目
- **Ubuntu 26.04 的 ibus 版本**：搜尋摘要顯示 `ibus 1.5.34~rc2-1`。[已驗證，套件列表]
- **`im-config`**：切換預設框架的工具，`im-config -n fcitx5` 可切換。[已驗證] ubuntu.fan
- 若要以 .deb 發佈 te.ime，建議先取得 Ubuntu / Debian 的 `debian/` 打包慣例（`dh` 或 meson/cmake 整合），並評估 PPA 的可行性。[推論]
- PPA：Launchpad PPA 可用於 Ubuntu 測試版；正式進入 Ubuntu 需要 Debian 的 sponsorship 流程。[推論，未驗證流程細節]

### Debian / 其他

- Debian 的 fcitx5 套件由 input-method-team 維護；tracker 可看到 5.1.x 的更新。[已驗證] tracker.debian.org
- Fedora 有 `ibus-chewing`、`fcitx5-chinese-addons`；COPR 可用於測試版。[已驗證] packages.fedoraproject.org（搜尋摘要）

### Arch

- AUR 有 `fcitx5-mcbopomofo-git`。[已驗證，Arch wiki 搜尋摘要] 
- Arch wiki 的 Input method 頁面列出 IBus 與 Fcitx5 的建議設定；細節未能讀取。[未確認]

### Flatpak / Snap（IME 限制）

- IME 需在系統 session 層運作（daemon 與 portal），Flatpak 內的 IME 客戶端只能透過 portal 取得有限功能。Flatpak 版 Fcitx5 雖存在（KDE 文件推薦），但仍需系統層框架。[已驗證] KDE 文件與 fcitx 論壇來源
- **結論（推論）**：te.ime 本身不應以 Flatpak 或 Snap 形式發佈；應以 .deb、RPM、AUR 等系統套件安裝。
- Snap 對 IME 的限制：[未確認] 本研究未查到 Snap 的官方 IME 文件，建議不列為目標。

### 相依套件（推論，需實作時驗證）

- IBus frontend：`ibus`、`libibus-1.0-dev`、`libglib2.0-dev`（或 Python `gi` 與 `python3-gi`）
- Fcitx5 frontend：`libfcitx5core-dev`、`libfcitx5config-dev`、`libfcitx5utils-dev`、`fcitx5-modules-dev`（具體套件名需以 Ubuntu 套件庫確認）
- 核心：C 編譯器與 CMake 或 Meson；若使用 Rust 核心，需 cargo 與 cbindgen（或手寫 header）

---

## 測試與 CI

### 已驗證的測試資源

- **Fcitx5**：`test/addon` 目錄含約 90 個測試，並以 `dbus_wrapper.sh`、`xvfb_wrapper.sh` 提供 D-Bus 與 X 的 wrapper；`testinstance.cpp` 存在，但未確認其內容。[已驗證] https://github.com/fcitx/fcitx5/tree/master/test。`.github/workflows/` 只有一個 `check.yml`，內容未能讀取。[已驗證] https://github.com/fcitx/fcitx5/tree/master/.github/workflows
- **IBus**：`tests/` 目錄存在，但 WebFetch 讀取時回傳 404，無法確認測試框架細節。[未確認]
- **libchewing / ibus-chewing**：ibus-chewing 有 CI 與 codecov badge，具體 workflow 未能讀取。[已驗證 badge 存在，細節未確認]

### 無頭（headless）測試方式（推論）

- **Fcitx5**：以 `xvfb-run` 與 `dbus-run-session` 包裝測試，直接呼叫 `InputMethodEngine` 的 `keyEvent`，斷言 commit string 與 candidate list。這與 `test/addon` 的 wrapper 結構一致。
- **IBus**：以 `dbus-run-session` 啟動 `ibus-daemon --daemonize --xim` 或直接以 GDBus 呼叫 engine；也可用 Python `gi` 寫測試，對 `IBusEngine` 注入 key event。
- **核心**：Zhuyin 轉換邏輯應盡量與框架無關，以純單元測試驗證（最便宜、最穩定）。
- **端到端**：在 Xvfb 或 `weston --backend=headless`（Wayland）中啟動框架與 client，用 `xdotool`（X11）或 `wtype`（Wayland，若可用）送出鍵盤事件。[推論，工具可用性未驗證]

### GitHub Actions（ubuntu-latest）

- 可在 `ubuntu-24.04` 或 `ubuntu-latest` runner 安裝 `ibus`、`fcitx5` 與 `xvfb`，執行 headless 測試。[推論]
- Wayland 端到端測試在 CI 中較難，建議以 `weston --backend=headless` 或 `sway` headless 模式評估。[推論，未驗證]
- 建議 CI 分為三層：核心單元測試（無 daemon）、IBus frontend（dbus + ibus-daemon）、Fcitx5 frontend（dbus + xvfb）。[推論]

---

## 風險與尚待確認

| # | 項目 | 嚴重度 | 說明 / 下一步 |
| --- | --- | --- | --- |
| 1 | KWin input-method-v2 支援狀態矛盾 | 高 | wayland.app 標示 KWin 6.7 不支援，KDE 文件與 fcitx wiki 稱 KWin 已有實作。需在 Plasma 6.x 實機測試，並查 KDE bug tracker。 |
| 2 | GNOME 上候選窗定位 | 高 | IBus 內建 GNOME 整合；Fcitx5 popup 無法覆蓋 gnome-shell UI。IBus frontend 的候選窗需確認是否能用 GNOME 內建 UI 或需自繪。 |
| 3 | Flatpak / Chromium 相容性 | 中 | 需列出 Chrome、Electron、Flatpak 應用的測試清單。 |
| 4 | IBus / Fcitx5 版本快速變動 | 中 | IBus 1.5.35 與 Fcitx5 5.1.23 的 release notes 未能直接讀取；開發前需以上游 GitHub Releases 確認 API 是否有破壞性變更。 |
| 5 | Ubuntu 24.04 預設框架 | 低 | 本研究未能確認 24.04 預設（ubuntu.fan 頁面未提及）。[未確認] |
| 6 | Rust binding 缺口 | 中 | 無成熟 IBus / Fcitx5 Rust binding；frontend 需 C/C++/Python，核心可用 Rust 但需 C ABI 包裝。 |
| 7 | `testfrontend` 名稱 | 低 | 研究中找不到 Fcitx5 的 `testfrontend`；實作測試時應改用 `test/addon` 的 wrapper 或自行建立。 |
| 8 | 既有引擎授權 | 中 | libchewing 為 LGPL-2.1+，ibus-chewing 與 fcitx5-chewing 為 GPL。若要重用程式碼，需評估授權相容性；fcitx5-mcbopomofo 為 MIT。 |
| 9 | fcitx5-chewing 與 fcitx5-rime 上游位置 | 低 | fcitx-contrib 下的 URL 回傳 404，需確認目前上游位置。 |
| 10 | Microsoft Bopomofo 行為相容 | 中 | 本研究未找到 Linux 下的 Microsoft Bopomofo 行為對照資料；需要實機對照。 |
| 11 | IBus 的 Python engine 穩定性 | 中 | 未驗證 Python engine 在 IBus 1.5.35 下的 API 穩定性與效能。 |
| 12 | Fcitx 維護模式說法 | 低 | Arch wiki 說法來自搜尋摘要，未能讀取原文。 |

---

## 參考來源（存取日期均為 2026-12-03）

### 已開啟並讀取的頁面（WebFetch）

- https://github.com/fcitx/fcitx5/releases
- https://github.com/fcitx/fcitx5/blob/master/src/lib/fcitx/inputmethodengine.h
- https://github.com/fcitx/fcitx5/tree/master/test
- https://github.com/fcitx/fcitx5/tree/master/.github/workflows
- https://fcitx-im.org/wiki/Using_Fcitx_5_on_Wayland
- https://wayland.app/protocols/input-method-unstable-v2
- https://ubuntu.fan/docs/desktop-use/basics/input-method
- https://documentation.ubuntu.com/release-notes/26.04/summary-for-lts-users/
- https://packages.ubuntu.com/search?keywords=chewing&searchon=names&suite=resolute&section=all
- https://github.com/chewing/ibus-chewing
- https://github.com/chewing/libchewing
- https://github.com/openvanilla/fcitx5-mcbopomofo
- https://github.com/openvanilla/fcitx5-mcbopomofo/wiki/ （搜尋結果）
- https://github.com/fcitx/fcitx5-rime
- https://github.com/rime/ibus-rime
- https://ibus.github.io/docs/ibus-1.5/IBusEngine.html
- https://ibus.github.io/docs/ibus-1.5/ （目錄頁）
- https://github.com/ibus/ibus/tree/master/src
- https://lib.rs/crates/fcitx5-dbus （搜尋結果）

### 搜尋摘要來源（未直接讀取原文）

- https://ubuntu.fan/docs/desktop-use/basics/input-method
- https://lists.snapcraft.io/archives/resolute-changes/2026-March/024280.html （fcitx5 5.1.19 進入 Ubuntu resolute-proposed）
- https://www.theregister.com/2026/04/24/ubuntu_resolute_raccoon/ （Ubuntu 26.04 發佈，依 URL 日期 2026-04-24 推定）
- https://fedoraproject.org/wiki/Changes/IBus_1.5.35
- https://tracker.debian.org/pkg/fcitx5 （fcitx5 5.1.21 / 5.1.23 追蹤）
- https://tracker.debian.org/ibus
- https://groups.google.com/g/ibus-user/c/CcZjW9WwjNg （IBus 1.5.35 RC1）
- https://discussion.fedoraproject.org/t/f44-change-proposal-ibus-1-5-34-selfcontained/179456
- https://discussion.fedoraproject.org/t/input-methods-are-not-handled-by-kde-initial-setup/183548
- https://discussion.fedoraproject.org/t/the-ibus-input-method-cannot-be-used-in-some-flatpak-applications-kinoite/101919
- https://help.gnome.org/misc/release-notes/3.6/i18n-ibus.html
- https://bugs.kde.org/show_bug.cgi?id=512996 （zwp_virtual_keyboard_manager_v1）
- https://bugs.kde.org/show_bug.cgi?id=514476 （Backspace repeat）
- https://bugs.kde.org/show_bug.cgi?id=511639 （Shift stuck）
- https://linux.kde.org/docs/cjkv-input/
- https://wiki.archlinux.org/title/Fcitx5 （搜尋摘要，WebFetch 遭 Anubis 阻擋）
- https://wiki.archlinux.org/title/Input_method （搜尋摘要）
- https://packages.fedoraproject.org/pkgs/ibus-chewing/ibus-chewing （搜尋摘要）

### 讀取失敗（僅作線索，未作為事實依據）

- https://github.com/fcitx-contrib/fcitx5-chewing （404）
- https://github.com/fcitx-contrib/fcitx5-rime （404）
- https://github.com/fcitx-contrib/fcitx5-mcbopomofo （404，改用 openvanilla 倉庫）
- https://github.com/ibus/ibus/tree/main/tests （404）
- https://fcitx-im.org/wiki/Develop_an_input_method_engine_in_fcitx5 （404）
- https://fcitx-im.org/wiki/Fcitx_5_addon_development （404）
- https://wiki.archlinux.org/title/Fcitx （Anubis 阻擋）
- https://wiki.gnome.org/Projects/IBus （403）
- https://wiki.ubuntu.com/Releases （連線逾時）
- https://github.com/fcitx/fcitx5/releases 僅顯示 4 筆（5.1.9 至 5.1.12），較新版本以套件追蹤站為準。
