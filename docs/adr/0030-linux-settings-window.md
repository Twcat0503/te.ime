# ADR-0030: Linux 設定程式：IBus 與 Fcitx5 共用一個 GTK 4 視窗

- 狀態：已接受
- 日期：2026-12-12
- 範圍：ibus, fcitx5
- 取代：—

## 背景

[ADR-0023](0023-user-settings.md) 定了四個平台共用的 `settings.ini`，Windows 有設定程式，macOS 有設定視窗（[ADR-0029](0029-macos-settings-window.md)）。Linux 的 IBus 與 Fcitx5 只在取得焦點時讀設定檔，沒有任何介面：改設定要自己編輯 `~/.config/te.ime/settings.ini`，清除記住的詞要刪掉 `learned` 資料夾，外掛的開關要寫 `disabled_plugins`（[docs/settings.md](../settings.md)）。2026-12-12 的三平台對照裡，這是 Linux 和另外兩個平台最大的差距。

已經有的部分：設定檔的讀寫、選項的檢查、保留使用者自己寫的行、外掛清單與開關、清除記住的詞都在核心，經 C ABI 提供（`te_settings_editor_*`、`te_user_words_forget`，ADR-0029 決策 1）。macOS 的視窗只做畫面，Linux 也可以這樣。

兩個框架怎麼打開輸入法的設定（2026-12-12 查證）：

- **GNOME 設定（IBus）**：「鍵盤 → 輸入來源」裡 IBus 輸入來源的設定動作由 `cc_input_source_ibus_get_app_info` 處理，以引擎名稱冒號前的部分組成 `ibus-setup-<名稱>.desktop`，再用 `g_desktop_app_info_new` 找這個 desktop 檔。來源：gnome-control-center `main` 的 `panels/keyboard/cc-input-source-ibus.c`（GitHub 鏡像，2026-12-12 存取），可信度高。同一個檔案沒有用到引擎的 `setup` 屬性；別的檔案有沒有退回 `setup` 沒有查到，所以 te.ime 要放 `ibus-setup-teime.desktop`（引擎名稱是 `teime`）。
- **Fcitx5**：輸入法或 addon 的描述檔寫 `Configurable=True` 時，框架呼叫 addon 的 `getConfig`／`setConfig`（另有 `getConfigForInputMethod`、`setConfigForInputMethod`），「Configtool 會依它產生介面」。來源：fcitx-im.org 的 [Develop an simple input method](https://www.fcitx-im.org/wiki/Develop_an_simple_input_method)（2025-01-11 修訂，2026-12-12 存取），可信度高；KDE 系統設定的 Fcitx5 模組怎麼顯示，頁面沒有寫。Fcitx5 設定裡有沒有「按了就執行外部程式」的選項型別（推測有 `ExternalOption`），**未查證**，實作前要讀 Fcitx5 的原始碼確認。

## 決策

1. **一個 GTK 4 設定程式，兩個前端共用**：C 寫的小程式，畫面只呼叫 `te_settings_editor_*` 與 `te_user_words_forget`，項目與 Windows、macOS 相同：中英切換（左右 Shift、按住門檻、Caps Lock）、模式（所有程式共用或每個程式各自）、開始時的模式、中文標點、Ctrl＋符號全形標點、記住選過的詞與「清除記住的詞…」、外掛的勾選框與「打開外掛資料夾」、「用文字編輯器打開設定檔」。沒有字級（候選窗由框架畫，ADR-0023）。改了就存（同 macOS，ADR-0029 決策 4），各程式切換視窗後生效。
2. **依賴**：建置要 `libgtk-4-dev`，執行要 `libgtk-4-1`（Ubuntu 24.04 的 GNOME 已經裝了；KDE 要另外裝，`.deb` 會自動拉進來）。不用 libadwaita，畫面用 GTK 4 本身的元件，KDE 上不會差太多。維護者 2026-12-12 接受這份 ADR 時同意加入 GTK 4（AGENTS.md：新增依賴先說明理由）。
3. **每個套件各裝一份，檔名不同**：`te-ime-ibus` 裝 `/usr/libexec/ibus-setup-teime`，`te-ime-fcitx5` 裝 `/usr/libexec/te-ime-fcitx5-settings`，內容是同一個建置；兩個套件可以同時安裝，不會擁有同一個路徑（同 Linux 圖示的做法）。
4. **入口**：
   - IBus：`/usr/share/applications/ibus-setup-teime.desktop`（`NoDisplay=true`，不出現在應用程式清單）讓 GNOME 設定的輸入來源能打開；IBus 元件描述加上 `<setup>`；IBus 的屬性選單（GNOME 頂列的輸入來源選單）加一項「te.ime 設定…」。
   - Fcitx5：狀態區的選單加一項「te.ime 設定…」（現在已經有切換中英的按鈕）。`Configurable=True` 讓 Fcitx5 設定工具顯示 te.ime 的設定，等確認 Fcitx5 有沒有啟動外部程式的選項型別後再決定（有的話只放一個按鈕打開這個程式，不在 Fcitx5 裡重做一份選項）。
5. **單一執行個體**：GTK 的 `GApplication` 以應用程式 ID 保證只有一個視窗，第二次打開時帶到前面（同 Windows 設定程式）。

## 考慮過的選項

- **Fcitx5 用原生設定，IBus 另做 GTK 程式**：Fcitx5 不用新依賴，但兩套介面要維護兩次；Fcitx5 的設定格式要在 addon 裡把每個選項對應一次，外掛清單是動態的、「清除記住的詞」是一個動作，放進設定格式都很勉強。
- **不做圖形介面，只用文字編輯器打開 `settings.ini`**（`xdg-open`）：沒有新依賴、最快，但清除與外掛仍要照文件手動，和 Windows、macOS 的差距還在。可以當成決策 1 之前的過渡。
- **Qt 6 程式**：KDE 上比較原生，但 GNOME 是 Ubuntu 預設桌面，Qt 的依賴也比較大。
- **Python＋PyGObject**：寫起來快，但要拉進 Python 與 GObject Introspection 的執行環境，專案的 Python 只用在開發工具（AGENTS.md）。
- **做成第三個套件 `te-ime-settings`，兩個前端都依賴它**：只裝一份，但多一個套件要建置、發佈與安裝測試。各裝一份比較簡單；代價是設定程式連結核心的靜態函式庫，兩個套件都裝時佔兩份空間（大小還沒量，內建詞庫會不會被連結器丟掉要實作時確認）。

## 後果

- Linux 補上設定介面、清除記住的詞與外掛的開關，三個平台的設定項目一致（字級除外）。
- 容器（Dockerfile、`scripts/linux-deps.sh`）、CI 與 release workflow 的依賴要加上 GTK 4；`linux-check.sh` 的煙霧測試加上設定程式能啟動（`--version`）與 desktop 檔的檢查。容器記憶體只有約 2 GB 時，GTK 的開發套件會讓映像變大，但不影響建置記憶體。
- 實機要在 GNOME（IBus）與 KDE（Fcitx5）各確認一次：GNOME 設定的輸入來源能打開、選單項目、改設定後切換視窗生效、清除與外掛開關。
- 決策 4 的 Fcitx5 設定工具入口等查證後決定；要改動已接受的決策時另開新的 ADR。
- 實作（2026-12-12）：設定程式 2.2 MB，連結器丟掉了內建詞庫（IBus engine 是 8.7 MB）。GTK 4.14 在對話框裡換行「中文夾著長的英文字」時會記一筆 critical，所以 Linux 的清除確認說明不寫檔名。
- 決策 4 的 Fcitx5 設定工具入口（2026-12-13 查證後實作，照決策只放一個按鈕）：Fcitx5 5.1.7 有 `ExternalOption`，描述裡帶 `External=<URI>`（`src/lib/fcitx-config/option.cpp`）；輸入法描述檔 `Configurable=True` 時，D-Bus 的 `GetConfig` 經 `getConfigForInputMethod` 取 addon 的 `getConfig()`（`src/modules/dbus/dbusmodule.cpp`）。fcitx5-configtool 把不是 `fcitx://` 開頭的 URI 當成程式執行（`src/lib/configlib/addonmodel.cpp` 的 `launchExternalConfig`）；設定只有一個 External 選項時，5.1.6 起的 `fcitx5-config-qt` 與 KDE 模組按「設定」就直接執行，5.1.4（Ubuntu 24.04，Launchpad noble 的發佈版本）先開對話框、按裡面的按鈕才執行。fcitx5-keyman 也是只有一個 `ExternalOption` 的做法。以上都在 GitHub 讀對應 tag 的原始碼（fcitx5 `5.1.7`、fcitx5-configtool `5.1.4`、`5.1.6` 與 `master`），2026-12-13 存取，可信度高。te.ime 的設定只有一個指向 `/usr/libexec/te-ime-fcitx5-settings` 的 `ExternalOption`，addon 與輸入法描述檔改成 `Configurable=True`；ctest 檢查描述的內容。桌面上的設定工具實機未驗證（[ISSUE-0015](../issues/0015-linux-frontends-hands-on.md)）。
