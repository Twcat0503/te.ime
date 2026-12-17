# te.ime 研究報告：開發者 Code 模式與跨平台 App 自動切換

- 研究範圍：調查主流中文輸入法與開發者社群在程式開發場景的痛點與實作策略（Rime、Fcitx5、vChewing／McBopomofo、`im-select`／`macism`），以及 `te.ime` 四個原生前端取得作用中應用程式識別與終端機語境的跨平台 API 能力，作為 [ADR-0042](../adr/0042-code-mode.md) 設計依據。
- 研究日期：2026-12-17（網路搜尋存取與本機程式碼／系統核對日皆為 2026-12-17）
- 研究性質：網路檢索開源專案文件與設定慣例，並核對 `te.ime` 現有前端程式碼（`InputController.swift`、`teime.cpp`、`engine.c`、`tip.rs`）與 IBus 1.5 文件。
- 可信度：【已驗證】直接讀到專案原始碼或官方文件／標準 API；【已驗證，社群】多個開源／社群配置一致呈現（`rime/squirrel`、`rime/weasel`、`fcitx/fcitx5-chinese-addons`、`ibus/ibus`）；【搜尋摘要】由搜尋摘要取得（未逐字拉取全部上游實作原始碼）；【推論】依已驗證事實推斷。

## 結論

1. **開發者使用中文輸入法的四大核心痛點**【已驗證，社群】：
   - **符號全形破壞語法**：寫程式與 Markdown 需要大量半形 ASCII 符號（`{ } [ ] ( ) < > : ; ' " \` / \ ? ! ~`），中文全形標點或 `ADR-0034` `<` → `,` 對應會直接導致語法錯誤；同時 IDE 與編輯器內建自動補全成對括號與引號（auto-closing brackets），輸入法若把括號／引號留在組字或自行補全右括號會與 IDE 衝突，必須盡量在非中文狀態下直接將原始按鍵交還編輯器。
   - **程式碼識別字與數字在智慧混打中被誤截成注音**：`user_id`、`foo.bar`、`std::vec`、`src/main.rs`、`--flag`、`a->b`、`v1.2`、`gpt4`、`k8s`、`getURL` 等包含注音或聲調鍵字元的識別字容易在半途被當成注音音節或由 `split_english` 拆開；`up`＋空白等短詞猜錯時亦缺乏一鍵以原始 ASCII 按鍵送出的反悔機制（對齊 [ISSUE-0017](../issues/0017-mixed-number-misconversion-and-escape.md)）。
   - **在 IDE 寫中文註解／AI prompt 的雙向摩擦**：單純將 IDE 強制鎖為純英文（如 Rime `ascii_mode`）雖避免誤打，卻讓開發者在註解或對話框中喪失智慧中英混打與修飾鍵全形標點；理想行為是在保留雙態切換（智慧 ↔ 純英文）的基礎上，於 Code 模式提供「半形標點＋識別字保護＋修飾鍵全形標點」。
   - **Vim／Modal 編輯器按 `Esc`（或 `Ctrl+[`）殘留中文**【已驗證，社群】：Insert 模式打完中文註解按 `Esc` 回 Normal 模式時，若輸入法仍在智慧／中文狀態，後續 `j/k/d/w` 會誤觸組字；社群依賴 `im-select`、`macism`、Hammerspoon 或 `fcitx.vim`，而 Rime 則提供內建 `vim_mode`。
2. **主流輸入法做法對照**【搜尋摘要／已驗證，社群】：

   | 輸入法／工具 | 指定 App 自動切換 | 英數／半形標點保護 | Vim `Esc` 自動切英 | 侷限或與 `te.ime` 差異 |
   | --- | --- | --- | --- | --- |
   | Rime（Squirrel／Weasel） | `app_options`（YAML 寫 bundle ID／exe） | `ascii_punct: true` | `vim_mode: true`（回應 `Esc`／`Ctrl+[`） | 需手改 YAML，`ascii_mode` 無法同時保留智慧中英混打 |
   | Fcitx5（`fcitx5-chinese-addons`） | 框架切換狀態或指令 `fcitx5-remote -c` | `HalfWidthPuncAfterLetterOrNumber`、`Ctrl+.` | 依賴外掛 `fcitx.vim` 或 `DeactivateKeys` | 僅限 Linux 生態；非全平台核心共用 |
   | vChewing／McBopomofo（macOS） | 無內建指定 App 自動切換 | 支援半形標點切換 | 無內建；社群搭 Hammerspoon／`macism` | 缺乏跨平台與 IDE 感知整合 |
   | 搜狗／微信輸入法 | 商業客戶端部分場景偵測；雲端專業詞庫 | 中寫英標設定 | 無原生 Vim `Esc` 聯動 | 違背「輕量、開源、本體不連網」原則 |

3. **跨平台 App 識別與終端機偵測可行性盤點**【已驗證】：

   | 前端 | 取得機制 | 典型識別字串 | 精準度與限制 |
   | --- | --- | --- | --- |
   | **macOS（IMK）** | [InputController.swift](../../frontends/macos/Sources/TeIME/InputController.swift) 已傳 `client?.bundleIdentifier()` 給 `te_engine_set_app` | `com.microsoft.VSCode`、`com.apple.dt.Xcode`、`com.jetbrains.*`、`com.apple.Terminal` | 精準可靠，無需額外權限 |
   | **Windows（TSF）** | [tip.rs](../../frontends/windows/src/tip.rs) 為行程內 COM DLL，透過 `GetModuleFileNameW(None, ...)`（同 [launch.rs](../../frontends/windows/src/launch.rs) 既有 Win32 API）取宿主 `.exe` 檔名 | `code.exe`、`cursor.exe`、`windowsterminal.exe`、`devenv.exe`、`idea64.exe` | 精準且初始化取一次即可，無每鍵開銷；注意 Store app／AppContainer 與多視窗共用行程特性 |
   | **Linux Fcitx5** | [teime.cpp](../../frontends/fcitx5/src/teime.cpp) 已傳 `ic_->program()` 給 `te_engine_set_app` | `code`、`cursor`、`kitty`、`alacritty`、`wezterm-gui`、`zed` | 由 Fcitx5 提供執行檔名稱；Wayland 下需視環境而定，但主流編輯器與終端機均能識別 |
   | **Linux IBus** | [engine.c](../../frontends/ibus/src/engine.c) 目前尚未取得 App；IBus 1.5.24+（Ubuntu 24.04 為 ≥ 1.5.29）支援引擎開啟 `has-focus-id = TRUE` 並實作 `focus_in_id(object_path, client)` 與 `set_content_type`／`ibus_engine_get_content_type` 檢查 `IBUS_INPUT_PURPOSE_TERMINAL` | `gtk3-im:gnome-terminal`、`gtk4-im:code` 或 `IBUS_INPUT_PURPOSE_TERMINAL` | 部分舊式 XIM 或 Qt client 僅回報 `xim`／`QIBusInputContext`【搜尋摘要】；須將泛用字串排除在「最近使用的 App」清單外，並允許手動切換補齊 |

4. **隱私與 UX 原則**【推論】：
   - 依 [ADR-0005](../adr/0005-runtime-logging.md) 與 [ADR-0023](../adr/0023-user-settings.md)，動態收集「最近看過的 App」只可存於記憶體（且過濾泛用 client 名稱、上限 10 筆），絕不寫入 log 或磁碟檔案，避免洩漏使用者操作應用程式紀錄；設定介面可讀取行程內的最近清單一鍵加入，免去使用者手動查詢 Bundle ID（如 Cursor 的 `com.todesktop.230313mzl4w4u92`）。

## 建議方案細節（供 ADR-0042 採納）

1. 以 **`code_mode: bool` 疊加層** 搭配現有 `Mode::{Smart, English}`，不改動單按 Shift 雙態切換邏輯。
2. 在 Code 智慧模式下實作：**半形標點覆寫＋保留修飾鍵全形標點**、**非連接字元 ASCII 符號透傳以配合 IDE 自動補括號**、**程式碼識別字 token 鎖定（僅在英數與 `_ $ @ . : / - -> =>` 之後延續英文；空格、`//`、`#`、引號、括號後恢復注音）**、**抑制 `split_english` 拆解含數字或中間大寫之識別字（保留註解中純數字注音如 `284` 大）**、**關閉英文 Tab 自動補全（避免與 Copilot／LSP 衝突）**。
3. 新增全域動作 `key.global.toggle_code_mode` 與組字動作 `key.comp.commit_raw`（預設 `ctrl+shift+enter`，一鍵以原始按鍵送出組字且不學習，同時推進 [ISSUE-0017](../issues/0017-mixed-number-misconversion-and-escape.md)），以及在 Code 模式下預設開啟的 `code_vim_mode`（無組字按 `Esc`／`Ctrl+[` 透傳並切回英文）。
