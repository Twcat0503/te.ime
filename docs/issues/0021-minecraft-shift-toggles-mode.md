# ISSUE-0021: 在 Minecraft 遊戲中單按 Shift（蹲下）會切換或重新開啟 te.ime

- 狀態：處理中
- 範圍：windows, core
- 嚴重度：中
- 建立：2026-12-20
- 解決：—

## 現象

從程式碼與 [研究 22](../research/22-minecraft-and-input-methods.md) 推斷，還沒有在遊戲裡實測：

- Minecraft Java 26.3 起（最新 26.4.1）：遊戲中解除輸入法 context，te.ime 的 Windows 前端是 `Gate::ShiftOnly`。玩家輕按左 Shift 蹲下時，te.ime 切換智慧注音／英文，並在滑鼠指標的位置閃出「中」「英」。按鍵仍然交給遊戲，所以不影響移動，但打開聊天時是哪一種模式要碰運氣。
- Minecraft Java 26.1、26.2：遊戲每個 tick 關閉輸入法，te.ime 是 `Gate::Closed`。輕按 Shift 會把輸入法重新開啟成智慧注音（[ADR-0009](../adr/0009-windows-closed-keyboard.md)），到下一個 tick 被遊戲關掉之前，按下的字母可能被組字。
- Minecraft Java 1.21.11 以前（原版、沒裝 mod）：遊戲不關輸入法，智慧注音把 WASD 等字母與數字組成注音，遊戲收不到。
- 基岩版：未知。

使用者綁了 `tap:ctrl_l` 時，左 Ctrl（衝刺）也一樣。macOS 與 Linux 在 26.3 起的遊戲中收不到按鍵，推測沒有這個問題。

## 重現／驗證方式

在 Windows 上安裝 te.ime 與 Minecraft，`LogLevel` 設成 debug，用 `OutputDebugString` 擷取 te.ime 的紀錄（AGENTS.local.md 的做法）；紀錄不含輸入內容。每個版本都做：

1. 進入單人世界，按住 W 前進：遊戲收到按鍵（角色移動）。紀錄裡的 `Gate` 是哪一種、有沒有 context。
2. 遊戲中輕按左 Shift 數次（短於 `shift_tap_timeout_ms`）：te.ime 有沒有切換、有沒有顯示「中」「英」、有沒有重新開啟輸入法。
3. 按 `T` 打開聊天：`T` 沒有打進聊天框；te.ime 的模式；打 `su3cl3` 與 Space，候選窗與讀音提示的位置（26.1 起遊戲以 `SDL_SetTextInputArea` 告訴輸入法文字欄位的位置），組字是否顯示在聊天框裡；Enter 選字後再按 Enter 送出。
4. 按 `/` 打開聊天：打 `tp` 與 Space 的結果（智慧注音是「琛」）。
5. 打字中按 Esc：有組字時只取消組字、聊天框不關；沒有組字時關閉聊天。
6. 組字到一半時死掉或被傳送（遊戲在沒有畫面時取消組字）：te.ime 的組字與提示框有沒有清掉。
7. 告示牌、鐵砧、創造模式的搜尋框各打一次中文。
8. 無邊框全螢幕與視窗模式下，提示框、候選窗與通知是否看得到。

要測的版本：26.4.1、26.2、1.21.11 以前（原版或沒有 IMBlocker 的模組包，與加裝 IMBlocker）、基岩版（`Minecraft.Windows.exe`）。macOS 與 Linux 只確認遊戲中 te.ime 收不到按鍵，並記下 IMK 的 `client.bundleIdentifier()`、IBus／Fcitx5 的 client 名稱。

## 分析

- 遊戲中仍收到 Shift 是 TSF 的行為，不是 te.ime 的錯：遊戲只解除了應用程式的輸入法 context，TSF 仍把按鍵事件交給輸入法（MC-312123 的微軟拼音也一樣）。te.ime 從不吃掉 Shift，所以遊戲照樣收到蹲下。
- 問題在 te.ime 的規則：沒有文字欄位時仍讓單按 Shift 切換（ADR-0003），輸入法關閉時單按 Shift 重新開啟（ADR-0009）。這兩條在一般應用程式是刻意的，所以處理方式是只在遊戲裡改，提議在 [ADR-0048](../adr/0048-game-mode-minecraft.md)（遊戲模式）。
- IMBlocker、IMELangRestorer 用 `ImmSetConversionStatus` 設定中英，在 TSF 是 `GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION`；te.ime 的 Windows 前端沒有讀這個 compartment，所以這兩個 mod 的中英設定對 te.ime 沒有作用。這是一般的相容性，ADR-0048 之外另行處理。

## 處理紀錄

- 2026-12-20：維護者要求構思「Minecraft 模式」。子代理查證 Minecraft 各版本、GLFW／LWJGL／SDL3、mod 與其他輸入法的做法，主代理在本機核對 Minecraft 26.2、26.4.1 `client.jar` 的字串與 SDL 3.4.14 的原始碼（研究 22）；以內建資料打常見指令，只有 `tp` 加空白變成「琛」。提議 ADR-0048，五個決定點等維護者選。這台 Windows 沒有安裝 Minecraft，以上都還沒有在遊戲裡驗證。
- 2026-12-20：維護者接受 ADR-0048，五項都選建議的選項：叫「遊戲模式」、遊戲中的單按 Shift／Ctrl 不做事、指令鍵打開的文字欄位用英文、舊版請玩家裝 IMBlocker、以命令列與 `Minecraft.Windows.exe` 認出遊戲；另外要求使用者可以自己加入要用遊戲模式的應用程式（ADR-0048 第 6 項：設定檔、輸入法選單、設定視窗的清單與選擇器）。程式還沒寫。
- 2026-12-20（更正）：上面「這台 Windows 沒有安裝 Minecraft」是只看了 `%APPDATA%\.minecraft`。維護者的 Windows 有一個由啟動器開啟的 Minecraft Java 1.20.1 模組包（60 個 mod，沒有 IMBlocker），遊戲行程（`javaw.exe`，用 GLFW／LWJGL）載入了 te.ime 的 `teime.dll`，`MainWindowTitle` 有 `Minecraft 1.20.1`；只唯讀查看，沒有對遊戲送按鍵。1.20.1 是 ADR-0048 決策 4 的情況（遊戲不關輸入法，遊戲模式沒有效果），可以拿來測「1.21.11 以前、沒有 IMBlocker」與「加裝 IMBlocker」兩列（IMBlocker 支援 1.16.5 起）。在記憶體裡比對 ADR-0048 決策 5 的字串（命令列沒有印出或存檔）：這個行程的命令列沒有 `net.minecraft.client.main.Main`（模組載入器換了主類別），有 `--assetIndex`。只比對主類別會認不出模組包，兩個字串都要留著。
- 2026-12-20：依維護者要求實作 ADR-0048 的 Windows 階段（核心、Windows 前端、選單、設定檔、設定視窗），並評估做成外掛（結論：留在本體，寫在 ADR-0048）。golden 測試 `golden_game_mode`（遊戲中的單按 Shift／Ctrl、WASD、指令鍵打開的是英文、其他是智慧注音、滑鼠打開的欄位、最後一個鍵決定、自訂與 `none` 的指令鍵、打字中照常、欄位消失時丟掉組字、遊戲不關輸入法時沒有效果、遊戲模式關閉、手動切換鍵）在改核心前執行而失敗（遊戲中單按 Shift 切到英文），改核心後通過；`golden_game_apps` 測規則的比對與 Code 模式的關係。核心與 Windows 的建置、測試都通過，設定視窗截圖確認；沒有安裝，遊戲內的檢查清單仍未驗證。
- 2026-12-20：commit `8beaee7` 後安裝（維護者已關閉 Minecraft）。這台的模組包是 1.20.1，遊戲模式沒有效果，所以用自己寫的替身程式（WinForms 文字框，經 IMM32 相容層）模擬 26.x 的兩條路徑，細節在 [ADR-0048](../adr/0048-game-mode-minecraft.md) 的「替身程式實測」：
  - 26.1–26.2 的路徑（每 50 ms 關閉輸入法）：遊戲中的 Shift、Ctrl 是 `Gate::Closed`，不切換、不重新開啟、不顯示提示；`T` 是智慧注音、`/` 是英文；手動切換鍵可以開關遊戲模式，關掉後重新出現這份 issue 的現象（單按 Shift 重新開啟並切換）。**已驗證（替身程式）**。
  - 26.3 起的路徑（解除輸入法 context）：te.ime 在遊戲中收不到任何按鍵，連 Shift 都沒有，所以蹲下不會切換；但也收不到 `/`，聊天沿用上一次的模式，`/tp 100 64 100` 在智慧注音是 `/琛100 64 100`。和「現象」第一點的推論不同；真的遊戲（SDL3）是否相同**未驗證**。修改的提議寫在 ADR-0048，待維護者決定。
  - 英文組字送出後交還的鍵在 IMM32 應用程式裡不見（`english_in_english_mode = on` 時 `tp` 後面的空白），另開 [ISSUE-0022](0022-english-commit-key-lost-in-imm-apps.md)。
  - 遊戲內的檢查清單（真的 26.4.1、26.2、1.20.1＋IMBlocker、基岩版）仍**未驗證**。
- 2026-12-20：維護者接受 ADR-0048 的修改提議。先以 trace 等級在替身程式確認：`/` 的放開是聊天打開後的第一個事件；`/` 還沒放開就按 `t` 時，`t` 的按下先到。據此定案（ADR-0048 決策 3A 的補充）：
  - 文字欄位打開時，前端把觸發回報的放開與當時還按著的鍵交給核心，核心和遊戲中最後按的鍵一起比對指令鍵，比對時不看 Shift（蹲下時按 `/` 也是英文）。
  - 焦點文件消失、而且遊戲視窗仍在前景時，回報沒有文字欄位。
  - golden 測試 `golden_game_mode_unseen_keys` 在改核心前失敗，改核心後通過；三處變異（不看回報的鍵、不去掉 Shift、不比對原樣的鍵）都讓它失敗。
  - 安裝後在替身程式的 26.3 路徑：`T` 智慧注音、`/` 英文、`/` 沒放開就打字英文、按住 Shift 按 `/` 英文、聊天自己關掉時丟掉組字。26.1–26.2 路徑不變。**已驗證（替身程式）**；切到別的視窗再切回來、真的遊戲**未驗證**。
- 2026-12-21：維護者要求檢查並確認遊戲模式。程式碼與 golden 測試對照 ADR-0048 沒有要改的地方；Windows 與 Linux 容器的建置、測試都通過，已安裝的是 `ae1382d` 的建置。維護者的 Windows 正在執行原版 Minecraft Java 26.3（多人遊戲），`javaw.exe` 載入了 te.ime，命令列（只在記憶體裡比對）有 `net.minecraft.client.main.Main` 與 `--assetIndex`，內建規則認得它。維護者可能正在玩，沒有對遊戲送鍵；真的 26.3 的檢查清單仍**未驗證**。
- 2026-12-22：維護者在真的遊戲（Java 26.3，Fabric，11 個 mod，沒有 IMBlocker，OpenGL）遊玩時，候選窗會突然跳出來。遊戲當時已經關閉，沒有對遊戲送按鍵；讀 `client.jar` 的呼叫、遊戲記錄裡的繪圖後端與 SDL 的原始碼，原因是 SDL 3.4.14 只對第一個視窗開關輸入法，而 OpenGL 時第一個視窗是隱藏的（[ADR-0048](../adr/0048-game-mode-minecraft.md) 的「26.3 使用 OpenGL 時輸入法沒有關掉」）。安裝的 mod 都沒有碰文字輸入。
  - 重現（**已驗證**，替身程式）：以遊戲附的同一份 `SDL3.dll`、相同的提示與視窗旗標、相同的建立順序，安裝 v0.1.0-beta.11。有隱藏視窗時，「遊戲」收到 `wasdww`，te.ime 同時組出 `wasdww` 並跳出候選窗；單按右 Shift（維護者的設定）也會切換中英。沒有隱藏視窗時（Vulkan 的順序）遊戲中沒有輸入法 context，一切正常。
  - 修正：Windows 前端在遊戲模式裡改問 SDL 3 有沒有開著文字輸入（`frontends/windows/src/sdl.rs`）。
  - 修正後（**已驗證**，替身程式，只讓測試行程載入新建置的 x64 DLL）：有隱藏視窗與沒有隱藏視窗的順序各 24 個步驟都正確。遊戲中走路、選快捷欄、跳躍、丟東西、衝刺與單按右 Shift 都不組字、不跳候選窗、不切換；`T` 打開的聊天是智慧注音（`你好`），`/` 與按住 Shift 的 `/` 是英文（`/tp 1 2`）；聊天自己關掉或按 Esc 之後沒有留下組字與候選窗；打開物品欄時按數字也不組字。
  - fmt、clippy、`cargo test --workspace`（523 個）、`build.ps1`（x64、x86）通過。Linux 的完整驗證由 CI 執行並通過（`51105076966`）；本機的 Docker Desktop 當時無法啟動任何新容器。
  - 另外發現（沒有處理）：Vulkan 時 te.ime 要到第一個文字欄位打開才在遊戲裡啟動，所以進遊戲後第一次打開的欄位沿用當時的模式，不看是不是 `/` 打開的；第二次起正常。
  - 修正版以 `install.ps1` 安裝到維護者的 Windows，四個檔案和建置的 SHA-256 相同（**已驗證**）；真的遊戲裡**未驗證**，等維護者在遊戲中確認。
