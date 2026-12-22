# te.ime 研究報告：Minecraft 與輸入法

- 研究範圍：Minecraft Java 版與基岩版（Bedrock）怎麼處理輸入法、遊戲用的視窗函式庫（GLFW、LWJGL、SDL3）在各平台開關輸入法的方式、修正這個問題的 mod、其他輸入法的「遊戲」做法、怎麼認出遊戲視窗，以及 te.ime 現在在遊戲裡的行為。作為 [ADR-0048](../adr/0048-game-mode-minecraft.md) 與 [ISSUE-0021](../issues/0021-minecraft-shift-toggles-mode.md) 的依據。
- 研究日期：2026-12-20（網路來源的存取日都是 2026-12-20）
- 研究性質：子代理上網查證（Mojang 的版本清單與更新說明、Mojira 回報、GLFW／LWJGL／SDL 原始碼、mod 的 repo 與原始碼、Rime 的設定與原始碼），主代理在本機核對 Minecraft `client.jar` 的字串與 SDL 原始碼，並讀 te.ime 自己的程式碼。
  - bugs.mojang.com 要執行 JavaScript，回報內容是從鏡像 mojira.dev 讀的。minecraft.net 連線逾時，改讀 feedback.minecraft.net 與 minecraft.wiki。
  - Minecraft 本體：子代理照官方版本清單下載 26.2 與 26.4.1 的 `client.jar`（SHA-1 與清單相同），只讀 class 檔的常數字串，沒有反編譯；檔案放在暫存資料夾，不進 repo。
  - mod 與 Rime 的程式碼只讀來了解做法，不複製（IMBlocker 等是 GPL-3.0，見 AGENTS.md「資料與授權」）。
  - 這台 Windows 沒有安裝 Minecraft，這份報告裡沒有任何一項在遊戲裡實測過。
- 可信度：【已驗證】讀到原文、原始碼或 jar 內容；【已驗證，鏡像】從 mojira.dev 讀到的 Mojira 回報；【搜尋摘要】只看到搜尋摘要，原頁抓取失敗；【推論】從已驗證的事實推斷；【未查到】查不到可靠來源。

## 結論

1. **Minecraft Java 26.1 起自己開關輸入法，「WASD 被吃掉」在新版已經不會發生**【已驗證】。26.1 Snapshot 10 的更新說明：「文字欄位取得焦點時開啟輸入法，失去焦點時關閉」「沒有開著畫面時取消輸入法的輸入」，同時修正 MC-91132（2015 年回報的「沒有跨平台的中日韓輸入法支援」）。26.3 Snapshot 4 起 Java 版不再用 GLFW，改用 SDL3。
2. **剩下的問題是 Shift**【已驗證，鏡像】＋【推論】。遊戲關掉的是應用程式這一層的輸入法，Windows 的 TSF 輸入法在遊戲中仍收得到按鍵事件：MC-312123（26.3）回報微軟拼音在遊戲中仍把右 Shift 當成中英切換；有人另外寫了 mod（IMELangRestorer）專門還原「關掉聊天、按 Shift（蹲下）、再開聊天就變成另一種語言」。te.ime 的 Windows 前端在沒有可輸入的文字欄位時只把 Shift 與 Ctrl 交給核心，**單按 Shift 仍會切換智慧注音／英文並顯示切換通知**；輸入法被關閉時，單按 Shift 還會把它**重新開啟**成智慧注音（[ADR-0009](../adr/0009-windows-closed-keyboard.md)）。Minecraft 的蹲下就是左 Shift，所以玩家每輕按一次蹲下，te.ime 就切換一次，打開聊天時是哪一種模式變成碰運氣。
3. **各版本的機制不同，te.ime 收到的訊號也不同**（下表）。最新版（26.3 起）在 Windows 是解除視窗的輸入法 context，te.ime 看到的應該是「沒有可輸入的文字欄位」；26.1–26.2 是每個 tick 把輸入法關閉，te.ime 的「單按 Shift 重新開啟」會和遊戲拉鋸。1.21.11 以前的原版完全不關，智慧注音會吃掉 WASD，要靠 mod。
4. **只有 Windows 一定要處理**【推論】。SDL3 在 macOS 只有開始文字輸入時才把按鍵交給輸入法、在 Linux 只有那時才把按鍵交給 XIM 或啟用 Wayland 的 text-input，所以 26.3 起的 macOS 與 Linux 在遊戲中收不到按鍵，連 Shift 也收不到。
5. **沒有找到任何輸入法用「按 T 進入打字、按 Enter 離開」這類按鍵推測**【未查到】。Rime（小狼毫、鼠鬚管）用 `app_options` 為個別程式設定起始的英文狀態（`ascii_mode`），那只是起始狀態，Shift 仍會切換。搜狗、QQ、微信、微軟輸入法的「遊戲模式」查不到一手說明。
6. **認出 Minecraft Java 不容易**【已驗證】＋【推論】。Windows 上它是 `javaw.exe`（所有 Java 程式都是，HMCL 啟動器自己也是），視窗類別是 GLFW 或 SDL 的預設值（`GLFW30`、`SDL_app`，所有用這兩個函式庫的程式都一樣），標題的後半段會翻譯、mod 可以改。最可靠的線索可能是行程的命令列（Minecraft 的主類別與遊戲參數），但命令列也含登入權杖，只能在記憶體裡比對固定字串。基岩版是 `Minecraft.Windows.exe`。

## 各版本與 te.ime 收到的訊號

| Minecraft | 視窗函式庫 | 遊戲中怎麼處理輸入法（Windows） | te.ime 預期看到的【推論】 | 遊戲中單按 Shift 的結果【推論】 |
| --- | --- | --- | --- | --- |
| Java 1.21.11 以前（原版） | GLFW 3.3／3.4（LWJGL 3.3.3） | 不處理 | 一般的文字欄位（`Gate::Open`） | 智慧注音時 WASD 等字母與數字被組字吃掉；單按 Shift 切換 |
| Java 1.21.11 以前＋IMBlocker | 同上 | mod 以 `ImmAssociateContext(hwnd, NULL)` 解除 | 沒有文字欄位（`Gate::ShiftOnly`） | 切換智慧注音／英文並顯示通知 |
| Java 26.1、26.2 | LWJGL 3.4.1 修改過的 GLFW | 每個 tick 以 `ImmSetOpenStatus(FALSE)` 關閉 | 輸入法關閉（`Gate::Closed`） | 重新開啟成智慧注音，下一個 tick 又被遊戲關閉 |
| Java 26.3 起（最新 26.4.1） | SDL3（LWJGL 3.4.3，SDL 3.4.14） | `SDL_StopTextInput` → `ImmAssociateContext(hwnd, 0)` | 沒有文字欄位（`Gate::ShiftOnly`） | 切換智慧注音／英文並顯示通知 |
| 基岩版（GDK，1.21.124 起） | 自有引擎 | 只在文字欄位啟用輸入法（做法沒有公開） | 未知 | 未知；回報者說修正後「包括 Shift 在內所有按鍵都由遊戲接收」 |

`Gate` 是 te.ime Windows 前端判斷按鍵要不要經過核心的結果（[tip.rs](../../frontends/windows/src/tip.rs) 的 `gate`）。TSF 在 `ImmAssociateContext(NULL)` 與 `ImmSetOpenStatus(FALSE)` 之後實際回報什麼，要在遊戲裡打一次才知道（ISSUE-0021 的檢查清單）。

## 細節與來源

### 1. Minecraft Java 版

- 版本【已驗證】：官方版本清單的最新正式版是 26.4.1（2026-12-17），之前是 26.4（12-08）、26.3（09-15）、26.2（06-16）、26.1（03-24）；2026 年起改用年份編號。
- 26.1 的開發過程【已驗證】：
  - Snapshot 8（2026-02-17）：輸入法的候選會顯示在遊戲裡、正在編輯的文字欄位上方（目前支援 Windows 與 macOS）；全螢幕不再使用獨佔模式。
  - Snapshot 10：文字欄位取得焦點時開啟輸入法、失去焦點時關閉；沒有開著畫面時取消輸入法的輸入。修正 MC-91132、MC-306468、MC-306486（「用輸入法時有些按鍵沒有作用」）。MC-91132 的留言提到 Fedora KDE 上 Fcitx5＋Prism 啟動器在 Snapshot 10 仍有問題，官方啟動器正常，建議檢查 `XMODIFIERS`【已驗證，鏡像】。
  - Pre-Release 2 修正 MC-306741（打開聊天時強制切成中日韓模式，改成記住上一次的模式）、MC-306812（沒有文字欄位的物品欄裡，Shift 仍會切換微軟拼音，E、Q、F、1–9 壞掉）、MC-306601【已驗證，鏡像】。同一版的說明提醒獨佔全螢幕可能無法使用輸入法，新的「獨佔全螢幕」選項預設關閉【搜尋摘要】。
- 26.2 的 jar【已驗證，主代理本機核對】：`com/mojang/blaze3d/platform/TextInputManager` 有 `glfwSetInputMode`、`tickOutsideTextInput`、`glfwSetPreeditCursorRectangle`；mod「Input Method Restore」的說明寫 `tickOutsideTextInput()` 在沒有文字欄位時每個 tick 停用輸入法。
- 26.3 Snapshot 4（2026-07-16）【已驗證】：改用 SDL3；按鍵綁定改用實體位置（scancode）；macOS 打字時顯示系統的重音與候選視窗；Linux 優先使用原生 Wayland；預設無邊框全螢幕。修正 MC-122477（Linux 上打開聊天的那個鍵有時會被打進聊天框）、MC-306619（搜狗拼音時蹲下＋跳躍失效：搜狗把 Shift＋Space 當成自己的按鍵）、MC-308804。
- 26.4.1 的 jar【已驗證，主代理本機核對】：`TextInputManager` 呼叫 `SDL_StartTextInput`、`SDL_StopTextInput`、`SDL_ClearComposition`，有 `onTextInputFocusChange`；`RenderSystem` 設定 `SDL_IME_IMPLEMENTED_UI`，旁邊的字串是 `composition`（【推論】組字由遊戲自己畫，候選窗由輸入法畫），也有 `com.mojang.minecraft`。26.2 的 GLFW 字串在 26.4.1 都沒有了。
- 26.x 的 Shift 問題【已驗證，鏡像】：MC-311424（26.4 Snapshot 2 修正）微軟日文輸入法下右 Shift 變成 `key.keyboard.unknown`，是 SDL 的問題；MC-312123（MC-311424 的重複）26.3 的微軟拼音在**遊戲中**把右 Shift 當成中英切換，遊戲收到 scancode 0 的按鍵，所有沒有綁定的動作都被觸發。
- 預設按鍵【已驗證】：聊天 `T`、指令 `/`、蹲下左 Shift、衝刺左 Ctrl、物品欄 `E`、丟棄 `Q`、玩家列表 Tab、快捷欄 1–9、跳躍 Space，另有 F3 組合鍵；蹲下與衝刺預設是按住（`toggleCrouch=false`）。按 `/` 打開的聊天框已經填好 `/`。Enter 送出並關閉聊天，Esc 關閉；1.21.9 起只有被迫關閉時保留草稿（可設定 Esc 也保留）。
- 打開聊天的那個鍵【已驗證】＋【推論】：GLFW 時代按鍵在下一個 tick 處理、字元立刻處理，Windows 上兩者同一次輪詢到，所以 `T` 不會打進聊天框；SDL 時代只有開始文字輸入後才有文字事件，`T` 也不會打進去。

### 2. 視窗函式庫

- GLFW 官方版【已驗證】：最新 3.5.1（2026-07-31，跳過 3.5），沒有輸入法 API；PR #2130「各平台的輸入法支援」從 2022 年開到現在，排在 3.6。GLFW 3.4 的 `win32_window.c` 沒有呼叫任何 IMM 函式；macOS 的 `GLFWContentView` 實作 `NSTextInputClient`，`keyDown:` 一律呼叫 `interpretKeyEvents:`，所以輸入法看得到遊戲中的按鍵——這就是 26.1 以前 WASD 被吃掉的原因。
- LWJGL 修改過的 GLFW【已驗證】（LWJGL 3.3.4 起，26.1、26.2 用 3.4.1）：`GLFW_IME` 輸入模式。Windows 只呼叫 `ImmSetOpenStatus(hIMC, active)`；macOS 關閉時以 `TISSelectInputSource` **把系統輸入方式切到 ASCII 鍵盤**，開啟時選「偏好語言」的輸入方式（不一定是 te.ime）；X11 用 `XSetICFocus`／`XUnsetICFocus`；Wayland 沒有作用。
- SDL 3.4.14【已驗證，主代理核對子代理下載的原始碼】：Windows 的 `WIN_StopTextInput` → `IME_Disable` → `ImmAssociateContext(hwnd, (HIMC)0)`，`WIN_StartTextInput` → `IME_Enable` → `ImmAssociateContextEx(hwnd, NULL, IACE_DEFAULT)`。（2026-12-22 更正：這是主線的寫法。3.4.14 到 3.4.22 的 `IME_Enable`、`IME_Disable` 只處理程式建立的第一個視窗，以 `ImmAssociateContext` 接回原本的 context；主線在 2026-11-17 的 `3f7a3edb8` 改成每個視窗各自處理。26.3 使用 OpenGL 時第一個視窗是隱藏的，遊戲視窗的輸入法因此一直開著，見 [ISSUE-0021](../issues/0021-minecraft-shift-toggles-mode.md)。）macOS 只有開始文字輸入時才讓 `NSTextInputClient` 成為 first responder、`keyDown` 才經過 `interpretKeyEvents`；X11 只有那時才把按鍵交給 `XFilterEvent`；Wayland 以 text-input-v3 的 enable／disable 開關，合成器沒有 text-input-v3 時直接經 D-Bus 找 IBus 或 Fcitx（`SDL_IM_MODULE=fcitx` 或 `XMODIFIERS` 含 `@im=fcitx` 時選 Fcitx）。

### 3. 基岩版

- 2025 年的 1.21.120 起 Windows 版從 UWP 改成 GDK，執行檔是 `Minecraft.Windows.exe`，不再是沙箱 app【搜尋摘要／社群 wiki】。
- GDK 版剛推出時輸入法壞掉：中文模式下不能移動（MCPE-227859、MCPE-230162，1.21.130 修正）、用 Esc 關掉物品欄後 WASD 會打開輸入法（MCPE-229246，1.21.121 修正）、從啟動到第一次聚焦文字框之前輸入法沒有被擋（MCPE-230785，1.21.124 修正；回報者測過微信、微軟拼音、微軟注音、微軟日文）【已驗證，鏡像】。修正後的機制沒有公開，26.x 的基岩版沒有找到資料。

### 4. mod

| mod | 授權 | 支援 | 做法（只讀來了解，不複製） |
| --- | --- | --- | --- |
| IMBlocker（reserveword） | GPL-3.0 | Fabric／Forge／NeoForge，Minecraft 1.16.5–26.4.x，Windows、macOS、X11、Wayland；2026-12-13 仍有更新 | Windows：關閉時 `ImmAssociateContext(hwnd, NULL)`，開啟時接回 `ImmCreateContext()` 建立的 context，以 `ImmSetConversionStatus` 設定中英；macOS：攔截 `GLFWContentView` 的按鍵方法；Linux：`XSetICFocus`／`XUnsetICFocus`，退而求其次時執行 `ibus engine <名稱>` 或 `fcitx5-remote -o／-c`；聊天內容看起來是指令時暫時切英文；有 Rime 的專用處理 |
| Input Method Restore（InputFix） | GPL-3.0 | 26.2，Fabric／NeoForge／Quilt | 取消 26.2 每個 tick 的停用 |
| IMELangRestorer | GPL-3.0 | 26.2，Fabric，只有 Windows | 以 `ImmGetConversionStatus`／`ImmSetConversionStatus` 還原中英狀態；說明裡寫的問題：「關掉聊天、按 Shift、再開聊天就變成中日韓」 |
| CocoaInput | Minecraft Mod Public License | Forge／Fabric，最後更新 2023-06 | 各平台的原生函式庫，26.x 等於沒有維護 |
| IngameIME 系列、InlineIME | LGPL、MIT | 舊版到 26.3 | 在遊戲裡畫候選窗或行內組字 |

### 5. 其他輸入法

- 小狼毫（Rime，Windows）【已驗證】：`weasel.yaml` 預設有 `app_options: cmd.exe: ascii_mode: true`，使用者以 `weasel.custom.yaml` 的 `patch: app_options/javaw.exe: ascii_mode: true` 加上 Minecraft。程式名轉小寫後完全比對；工作階段開始時套用，所以只是起始狀態，Shift 仍會切換。
- 鼠鬚管（Rime，macOS）【已驗證】：`app_options` 以 bundle ID 為鍵，例如 `com.apple.Terminal`。
- 搜狗、QQ、微信、微軟輸入法的「遊戲模式」【未查到】一手說明。微軟有文件的只有「使用舊版」的相容選項與 Windows 11「讓我為每個應用程式視窗使用不同的輸入法」（以視窗為單位，不是以程式為規則）。
- macOS「自動切換到文件的輸入方式」以文件為單位，不是以 App【已驗證】。Fcitx5 有 `ShareInputState=No|All|Program`；IBus 預設所有應用程式共用一個輸入法【搜尋摘要】。
- 按鍵推測（按 T 開始打字、Enter／Esc 結束）【未查到】任何輸入法這樣做；最接近的是遊戲裡的 mod（IMBlocker 偵測指令語法）。

### 6. 怎麼認出遊戲視窗

- Windows 行程【已驗證】＋【推論】：遊戲是 `javaw.exe`；HMCL 預設把 `java.exe` 換成 `javaw.exe`，HMCL 本身也是 Java 程式，所以光看 `javaw.exe` 分不出遊戲與啟動器。官方啟動器是 `MinecraftLauncher.exe`。Prism、MultiMC、PCL2、CurseForge 的行程名沒有查證。
- 視窗類別【已驗證】＋【推論】：GLFW 時代是 `GLFW30`；SDL 時代是 `SDL_app`（jar 裡沒有 `SDL_RegisterApp`，所以用預設值）。所有 GLFW、SDL 程式都一樣。
- 標題【已驗證】：`Minecraft`，改過的版本加 `*`，再加版本號，可能再接「 - 單人遊戲」等；後綴會翻譯，mod 可以改。
- 命令列【推論】：te.ime 的 DLL 在遊戲行程裡，`GetCommandLineW()` 看得到主類別（`net.minecraft.client.main.Main`，或 Fabric、Forge 等載入器的入口）與 `--version`、`--assetIndex` 等遊戲參數。**命令列也有 `--accessToken`（登入權杖）與帳號名稱**：只能在記憶體裡找固定的字串，不能記到 log、檔案或最近使用的清單。沒有實測。
- macOS【搜尋摘要】＋【未查到】：遊戲是沒有 bundle 的 `java` 行程；OpenJDK 的啟動程式內嵌 `CFBundleIdentifier`，預設 `net.java.openjdk.java`，各發行商可以改。官方啟動器是 `com.mojang.minecraftlauncher`。IMK 的 `client.bundleIdentifier()` 對遊戲回報什麼沒有查到，要在實機上記錄。
- Linux【推論】：SDL 時代遊戲設定的 app ID 很可能是 `com.mojang.minecraft`（jar 裡有這個字串；SDL 拿它當 Wayland 的 `app_id` 與 X11 `WM_CLASS` 的 class）。IBus、Fcitx5 經 XIM 時只拿得到泛用的 client 名稱（研究 21）。

## te.ime 現在在遊戲裡的行為（讀程式碼）【已驗證】

- 智慧注音裡字母與數字會組字（`Engine::process_key` 回報已處理），TSF 吃掉按鍵，應用程式收到的是 `VK_PROCESSKEY`；GLFW 與 SDL 都會略過它，所以遊戲收不到 W。英文模式（`english_in_english_mode` 預設關閉）的字母直接交給應用程式。
- te.ime 從不吃掉 Shift（`Engine::track_taps`），所以不會發生 MC-312123 那種「遊戲收到 scancode 0」的問題。
- 沒有可輸入的文字欄位（沒有 context、`GUID_COMPARTMENT_KEYBOARD_DISABLED`、`GUID_COMPARTMENT_EMPTYCONTEXT`、唯讀）時是 `Gate::ShiftOnly`：只有 Shift 與 Ctrl 進核心，其他按鍵只用來取消「單按」；單按 Shift 仍切換模式，`switch_notice = on`（預設）時在游標旁顯示「中」「英」，沒有游標時顯示在滑鼠指標的位置（[hint.rs](../../frontends/windows/src/hint.rs) 的 `Anchor::caret`）。
- 輸入法關閉（`GUID_COMPARTMENT_KEYBOARD_OPENCLOSE = 0`）時是 `Gate::Closed`：單按 Shift 會寫回開啟並切到智慧注音（`reopen_keyboard`，ADR-0009）。
- 組字被應用程式結束時（例如遊戲在沒有畫面時取消組字）會清掉核心的組字（`OnCompositionTerminated`）。
- 單按 Ctrl 預設沒有綁定動作；使用者綁了 `tap:ctrl_l` 時，左 Ctrl（衝刺）也會觸發。
- 現有設定能做到的：`code_mode_apps = javaw.exe:english` 讓進入 `javaw.exe` 時切成英文（[ADR-0042](../adr/0042-code-mode.md)），`shift_toggle = right` 讓左 Shift 不切換。但這會影響所有 Java 程式，也不會在聊天時自動回到智慧注音。

## 對設計的意義

- 新版 Minecraft 已經告訴輸入法「現在有沒有文字欄位」，te.ime 只要在**遊戲裡沒有文字欄位時不切換、不顯示通知、不重新開啟**，就能直接玩；打開聊天時再依規則決定是智慧注音還是英文。這不需要猜按鍵。
- 1.21.11 以前的原版不告訴輸入法，te.ime 只能猜（按鍵推測）或請玩家裝 IMBlocker；後者讓 te.ime 收到和新版相同的訊號。
- 以「行程＋沒有文字欄位」判斷就夠，不必精準到「這是 Minecraft」：同樣用 SDL3 的遊戲都會在遊戲中解除輸入法 context，所以這個機制可以做成一般的「遊戲模式」，內建認得 Minecraft。
- 要實測的：TSF 在兩種停用方式下實際回報什麼、候選窗位置（26.1 起遊戲以 `SDL_SetTextInputArea` 告訴輸入法文字欄位的位置）、無邊框全螢幕下 te.ime 的視窗會不會被蓋住、基岩版的行為、macOS 的 bundle ID。

## 來源（存取日 2026-12-20）

- [Mojang 版本清單](https://piston-meta.mojang.com/mc/game/version_manifest_v2.json)
- 更新說明：[26.1 Snapshot 8](https://minecraft.wiki/w/Java_Edition_26.1_Snapshot_8)、[26.1 Snapshot 10](https://feedback.minecraft.net/hc/en-us/articles/43969369435917-Minecraft-Java-Edition-26-1-Snapshot-10)、[26.1 Pre-Release 2](https://www.minecraft.net/en-us/article/minecraft-26-1-pre-release-2)（抓取逾時，只看到搜尋摘要）、[26.3 Snapshot 4](https://minecraft.wiki/w/Java_Edition_26.3_Snapshot_4)、[25w33a](https://www.minecraft.net/en-us/article/minecraft-snapshot-25w33a)
- Mojira（經鏡像）：[MC-91132](https://mojira.dev/MC-91132)、[MC-306741](https://mojira.dev/MC-306741)、[MC-306812](https://mojira.dev/MC-306812)、[MC-306619](https://mojira.dev/MC-306619)、[MC-311424](https://mojira.dev/MC-311424)、[MC-312123](https://mojira.dev/MC-312123)、[MC-122477](https://mojira.dev/MC-122477)、[MCPE-230162](https://mojira.dev/MCPE-230162)、[MCPE-229246](https://mojira.dev/MCPE-229246)、[MCPE-230785](https://mojira.dev/MCPE-230785)
- 按鍵與選項：[Options.txt](https://minecraft.wiki/w/Options.txt_(Java_Edition))、[Controls](https://minecraft.wiki/w/Controls)
- 視窗函式庫：[GLFW PR #2130](https://github.com/glfw/glfw/pull/2130)、[LWJGL 3.3.4](https://github.com/LWJGL/lwjgl3/releases/tag/3.3.4)、[LWJGL 3.4.3](https://github.com/LWJGL/lwjgl3/releases/tag/3.4.3)、[SDL 3.4.14 `SDL_windowskeyboard.c`](https://github.com/libsdl-org/SDL/blob/release-3.4.14/src/video/windows/SDL_windowskeyboard.c)（及同版本 `cocoa`、`x11`、`wayland` 的對應檔案與 `src/core/linux/SDL_ime.c`）、[`SDL_StartTextInput`](https://wiki.libsdl.org/SDL3/SDL_StartTextInput)
- 基岩版：[GDK 平台說明（社群 wiki）](https://bedrock-native-modding.github.io/wiki/platforms/gdk.html)
- mod：[IMBlocker](https://github.com/reserveword/imblocker)（[Modrinth](https://modrinth.com/mod/imblocker-original)）、[InputFix](https://github.com/diaoyugan/InputFix)（[Modrinth](https://modrinth.com/project/7DfKtkgx)）、[IMELangRestorer](https://github.com/Lumine1909/IMELangRestorer)、[CocoaInput](https://github.com/Axeryok/CocoaInput)
- Rime：[`weasel.yaml`](https://github.com/rime/weasel/blob/master/output/data/weasel.yaml)、[`squirrel.yaml`](https://github.com/rime/squirrel/blob/master/data/squirrel.yaml)
- 其他：[macOS 自動切換輸入方式](https://support.apple.com/guide/mac-help/mchl84525d76)、[Fcitx5 與 Wayland](https://fcitx-im.org/wiki/Using_Fcitx_5_on_Wayland)、[OpenJDK `branding.conf`](https://github.com/openjdk/jdk/blob/master/make/conf/branding.conf)、[Apple 開發者論壇 787702](https://developer.apple.com/forums/thread/787702)
