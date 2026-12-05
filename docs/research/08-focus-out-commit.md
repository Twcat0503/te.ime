# te.ime 研究報告：失焦、切換輸入法、滑鼠點擊時的組字送出

- 研究範圍：IBus 1.5.29（對照 main）、GNOME Shell 46 與 mutter 46、GTK 4.14、Qt 6.4.2 的 IBus 外掛；Fcitx5 5.1.7（對照 5.1.25）、fcitx5-gtk、fcitx5-qt、fcitx5-chinese-addons、fcitx5-chewing、fcitx5-mcbopomofo
- 研究日期：2026-12-04（存取日皆為 2026-12-04）
- 研究性質：兩個 Sonnet 子代理讀上游原始碼，主代理抽查標記的段落；未建置、未實機執行。上游多為 LGPL，只參考設計，未複製程式碼
- 可信度：【已驗證，原始碼】讀過原始碼；【推論】由原始碼推得；【未確認】沒有查到

## 摘要

1. te.ime 的規格：失焦、切換輸入法、滑鼠點擊時，組字區看到的內容送出一次，不遺失、不重複（[ISSUE-0005](../issues/0005-focus-out-commit-policy.md)）。核心的 `te_engine_flush` 送出的一定是 `te_engine_preedit` 顯示的內容（golden 測試 `focus_out_commits_what_is_shown`），所以框架送出還是引擎送出，結果都一樣。前端只要避免兩邊都送。
2. IBus：組字以 `IBUS_ENGINE_PREEDIT_COMMIT` 顯示時，失焦、點擊、切換引擎都由 IBus 那一側先送出（GTK client、mutter 或 daemon），之後才呼叫引擎的 `focus_out`、`reset`、`disable`。引擎在這三個回呼只能丟棄：在 `focus_out`、`disable` 送出的文字會被丟掉，在 `reset` 送出會重複。te.ime 的 IBus 前端原本就是這樣，不需要修改。
3. Fcitx5：失焦時由框架（`ReservedFirst` 階段）或 client（GTK、Qt 設了 `ClientUnfocusCommit`）送出 client preedit；點擊時由 GTK、Qt client 在要求 reset 前送出。**切換輸入法時沒有人送出**，而預設的 `deactivate` 會呼叫 `reset`，組字因此遺失。te.ime 改成在 `deactivate` 收到 `InputContextSwitchInputMethod` 時自己送出，與 Fcitx5 內建的 keyboard、pinyin、chewing 引擎相同。
4. 剩下的缺口都在框架或 app 端，要實機確認（見「尚未解決」）。
5. 副發現：Fcitx5 的 `AltTriggerKeys` 預設為 `Shift_L`。輸入法啟用、而且群組有兩個以上輸入法時，單按左 Shift 的按下與放開都會被框架攔截，引擎收不到（[ISSUE-0004](../issues/0004-fcitx5-shift-trigger-conflict.md)）。

## IBus

行號以 IBus 1.5.29（`0ad8e77b`）為準。這些函式在 main（`c8ea86d8`）的邏輯相同，只有 main 多了 `ignore_focus_out`（見「尚未解決」）。

| 情境 | 發現 | 出處 | 可信度 |
| --- | --- | --- | --- |
| 失焦（GTK 2／3／4，ibus 模組） | client 先呼叫 `ibus_im_context_clear_preedit_text` 送出組字，再呼叫 `ibus_input_context_focus_out`。GTK 模組設定了 `client_commit_preedit`，所以 daemon 只靜默清掉自己的那份，再通知引擎 | `client/gtk2/ibusimcontext.c:1398-1425`；`bus/inputcontext.c:1855-1884` | 【已驗證，原始碼】（client 端已抽查） |
| 失焦（GNOME Shell、Wayland 原生 app） | mutter 的 `clutter_input_focus_reset` 在 mode 為 COMMIT 時送出組字，之後才轉成 IBus 的 reset 與 focus_out | mutter 46.0 `clutter/clutter/clutter-input-focus.c:102-123`、`src/wayland/meta-wayland-text-input.c:401-403`；gnome-shell 46.0 `js/misc/inputMethod.js:81, 200-230` | 【已驗證，原始碼】 |
| 點擊（GTK3） | 預設是非同步模式，`ibus_im_context_reset` 不送出。改由 button-press 回呼處理：**只有左鍵**會先送出再 reset | `client/gtk2/ibusimcontext.c:1431-1451, 1495-1540` | 【已驗證，原始碼】 |
| 點擊（GTK4） | 預設是同步模式，`ibus_im_context_reset` 先送出再 reset。GtkText 只要按下主鍵就會 reset | `client/gtk2/ibusimcontext.c:115, 977, 1446-1447`（gtk4 目錄是指向同一檔案的 symlink）；gtk 4.14.4 `gtk/gtktext.c:2795-2823` | 【已驗證，原始碼】 |
| 點擊（GNOME Shell、Wayland） | 在同一個 surface 按下任何滑鼠鍵或觸控，mutter 都會先送出再 reset | `src/wayland/meta-wayland-text-input.c:906-932` | 【已驗證，原始碼】 |
| 切換引擎、輸入來源（含 GNOME 的 Super+Space） | daemon 的 `bus_input_context_disable`、`unset_engine` 無條件呼叫 `clear_preedit_text(TRUE)`：先清空組字，再送出原本的組字，最後才送引擎 `focus_out`、`disable` | `bus/inputcontext.c:1813-1853, 2793-2811, 2851-2879`；gnome-shell 46.0 `js/ui/status/keyboard.js:500-529` | 【已驗證，原始碼】（daemon 端已抽查） |
| 引擎在 `focus_out` 或 `disable` 內送出 | 文字被丟掉：daemon 已經把引擎改掛到沒有連線的 fake context，或已斷開訊號處理 | `bus/ibusimpl.c:842-935`；`bus/inputcontext.c:782-792, 2867-2876` | 【推論】 |
| 引擎在 `reset` 內送出 | 重複：引擎仍掛在同一個 context，client 已經送過一次 | 上列各行 | 【推論】 |
| 失焦時連續兩次 reset | GNOME Shell 失焦時，引擎會先收到兩次 `reset` 才收到 `focus_out`，所以 reset 必須可重複呼叫 | gnome-shell 46.0 `js/misc/inputMethod.js:203-204, 220-224` | 【已驗證，原始碼】 |
| 引擎的顯示方式 | 一律要用 `update_preedit_text_with_mode(..., COMMIT)`。不帶 mode 的版本會把 mode 改成 CLEAR，之後就不會被送出 | `src/ibusengine.c:1892-1916`；`bus/inputcontext.c:3282-3289` | 【已驗證，原始碼】 |

## Fcitx5

行號以 Fcitx5 5.1.7（`8274ece8`）為準。失焦、reset、切換輸入法、預設 `deactivate` 這幾段在 5.1.25（`373a3ad4`）的邏輯相同，實質差異只有 Wayland 前端。

| 情境 | 發現 | 出處 | 可信度 |
| --- | --- | --- | --- |
| 失焦 | 框架在 `ReservedFirst` 階段處理：client 沒有 `ClientUnfocusCommit` 時，由框架送出 `clientPreedit().toStringForCommit()`；之後才在 `InputMethod` 階段呼叫引擎的 `deactivate` | `src/lib/fcitx/instance.cpp:1036-1062` | 【已驗證，原始碼】（已抽查） |
| 失焦（GTK、Qt） | fcitx5-gtk、fcitx5-qt 設了 `ClientUnfocusCommit`，會在通知 server 之前自己送出 | fcitx5-gtk 5.1.7 `gtk3/fcitximcontext.cpp:890-925, 1150`；fcitx5-qt 5.1.17 `qfcitxplatforminputcontext.cpp:346-362, 672` | 【已驗證，原始碼】 |
| 切換輸入法 | 框架只依序呼叫 `deactivateInputMethod`、`activateInputMethod`，沒有人送出組字。預設的 `deactivate` 會呼叫 `reset` | `instance.cpp:1088-1099`；`inputmethodengine.h:50-60` | 【已驗證，原始碼】（已抽查） |
| 成熟引擎的做法 | 內建 keyboard 引擎只要不是 FocusOut，就在 `deactivate` 送出；pinyin、chewing 在 `InputContextSwitchInputMethod` 時送出；三者的 `reset` 都只清除 | `src/im/keyboard/keyboard.cpp:550-573`；fcitx5-chinese-addons 5.1.16 `im/pinyin/pinyin.cpp:1347-1383`；fcitx5-chewing 5.1.13 `src/eim.cpp:344-355, 377-384` | 【已驗證，原始碼】（keyboard 已抽查） |
| 點擊（reset） | GTK、Qt 的 reset 先送出 client preedit 再通知 server。Qt 點在組字上時改送 `InvokeAction`，非 V3 引擎由框架送出後呼叫 `reset`。client 要求的 reset 只在有焦點時才會呼叫引擎 | fcitx5-gtk `gtk3/fcitximcontext.cpp:1187-1203`；fcitx5-qt `qfcitxplatforminputcontext.cpp:368-377, 323-343`；`inputmethodengine.cpp:46-63`；`instance.cpp:1074-1087` | 【已驗證，原始碼】 |
| app 不支援 client preedit | 框架只送出 client preedit。組字顯示在面板上的 app（預設名單 `gvim.*,wps.*,wpp.*,et.*`，或使用者關掉 preedit），失焦與點擊時都沒有人送出 | `instance.cpp:1047`；`inputcontext.cpp:20-47` | 【已驗證，原始碼】 |
| Wayland（KDE Plasma 用 `zwp_input_method_v1`） | 5.1.7 的 Wayland 前端沒有設 `ClientUnfocusCommit`。框架送出的文字在 v1 會被丟掉，在 v2 會送到新取得焦點的輸入框（fcitx5#953）。5.1.8 起修正（commit `a79020fd`） | `src/frontend/waylandim/waylandimserver.cpp:188-199`；`waylandimserverv2.cpp:137-168` | 程式碼與 issue【已驗證】；v1 會丟掉為【推論】 |
| 單按左 Shift | `AltTriggerKeys` 預設為 `Shift_L`。輸入法啟用而且群組有兩個以上輸入法時，按下與放開都由框架攔截（`filter()`），不會送到引擎 | `src/lib/fcitx/globalconfig.cpp:41-46`；`instance.cpp:723-820` | 【已驗證，原始碼】 |

## macOS

這次沒有研究。前端在 `commitComposition` 呼叫 `te_engine_flush` 後以 `insertText` 送出，`deactivateServer` 也會呼叫 `commitComposition`；`flush` 重複呼叫不會重複送出。實際由誰、在什麼時機呼叫，要在 Mac 上確認（[ISSUE-0002](../issues/0002-macos-frontend-unverified.md)、[ISSUE-0008](../issues/0008-macos-keys-shortcuts-mode.md)）。

## 尚未解決（需實機）

| 平台 | 缺口 | 可信度 |
| --- | --- | --- |
| IBus、GTK3 | 非左鍵點擊或 app 自己呼叫 reset 時，client 不送出、daemon 也不送出，組字會遺失 | 【推論】 |
| IBus | client 沒有 `IBUS_CAP_PREEDIT_TEXT`（組字顯示在面板）時，失焦與點擊會遺失 | 【推論】 |
| IBus、Qt 6.4.2 | Qt 外掛沒有設 `ClientCommitPreedit`：失焦時 daemon 送出的文字可能因為 Qt 已經沒有焦點物件而被丟掉；點在組字上時可能重複 | 【推論】 |
| IBus ≥ 1.5.32 | `ignore_focus_out`：非 GNOME 的 Wayland 桌面搭配 ibus panel 時，引擎可能收不到 `focus_out` 與 `reset`。Ubuntu 24.04 的 1.5.29 沒有這段 | 【推論】 |
| Fcitx5 | app 不支援 client preedit 時，失焦與點擊會遺失。te.ime 暫時維持丟棄，因為送出的目的地不可靠：Qt 會送到「當下」的焦點物件，Wayland 可能送錯輸入框 | 【推論】 |
| Fcitx5 5.1.7、KDE Wayland | 失焦時的送出由框架負責，但 v1 前端會丟掉。這是框架問題，5.1.8 起修正；Ubuntu 24.04 的套件是否帶修正【未確認】 | 【推論】 |
| Fcitx5、XIM | reset 時 client 有沒有先送出 | 【未確認】 |

建議的實機步驟：在 GTK3、GTK4、Qt6、Firefox、Chromium 各打一段未送出的組字，依序測試 Alt-Tab、左鍵點別處、右鍵點擊、切換輸入法，記錄每次送出的次數。前端可以暫時把 `focus_out`、`reset`、`disable`、`deactivate` 的呼叫順序寫進 log，但不可以記錄組字內容（[logging](../architecture/logging.md)）。

## 來源（存取日 2026-12-04）

- IBus：<https://github.com/ibus/ibus>，tag `1.5.29`（`0ad8e77bd36545974ad8acd0a5283cf72bc7c8ad`）、main（`c8ea86d8120a7c33f53f2f5e90390fedac0db41f`）；`ignore_focus_out` 以各 tag 搜尋確認：1.5.31 沒有，1.5.32 起有
- GNOME Shell：<https://gitlab.gnome.org/GNOME/gnome-shell>，tag `46.0`（`0463511457612ca87f7426b3b01356d1d85bee9b`）、`46.10`
- mutter：<https://gitlab.gnome.org/GNOME/mutter>，tag `46.0`（`c4753689e3413cd9332d885dd0297b3b7d9ba9ca`）
- GTK：<https://gitlab.gnome.org/GNOME/gtk>，tag `4.14.4`
- Qt：<https://github.com/qt/qtbase>、<https://github.com/qt/qtdeclarative>，tag `v6.4.2`
- Fcitx5：<https://github.com/fcitx/fcitx5>，tag `5.1.7`（`8274ece8224c78d338b5773f8a035b2b8eeb80a3`）、`5.1.8`（`d1e40864efe3407610a1c5dcdc859dd4d870d75f`）、`5.1.25`（`373a3ad4983ac07054d6ce3967a59c356af942ec`）；commit `a79020fdd7ba7bd10e43ac036bdd0e5d37d009ed` 與 issue <https://github.com/fcitx/fcitx5/issues/953>
- fcitx5-gtk：<https://github.com/fcitx/fcitx5-gtk>，tag `5.1.7`、`5.1.8`
- fcitx5-qt：<https://github.com/fcitx/fcitx5-qt>，tag `5.1.17`
- fcitx5-chinese-addons：<https://github.com/fcitx/fcitx5-chinese-addons>，tag `5.1.16`
- fcitx5-chewing：<https://github.com/fcitx/fcitx5-chewing>，tag `5.1.13`（`60096e8ef49df21de6c155d7a0785a58fcccb955`）
- fcitx5-mcbopomofo：<https://github.com/openvanilla/fcitx5-mcbopomofo>，`aa6cee5a158c7d46ce28508572a4be19d34ab6e7`
- wayland-protocols：<https://gitlab.freedesktop.org/wayland/wayland-protocols>，tag `1.50`
- Fcitx5 wiki：<https://fcitx-im.org/wiki/Using_Fcitx_5_on_Wayland>（官方 wiki，可信度中高）
