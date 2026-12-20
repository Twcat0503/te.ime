# ADR-0048: 遊戲模式：在 Minecraft 等遊戲裡不切換輸入法

- 狀態：已接受
- 日期：2026-12-20
- 範圍：core, windows, macos, ibus, fcitx5
- 取代：—
- 依據：[研究 22](../research/22-minecraft-and-input-methods.md)、[ISSUE-0021](../issues/0021-minecraft-shift-toggles-mode.md)、[ADR-0003](0003-smart-and-english-modes.md)、[ADR-0009](0009-windows-closed-keyboard.md)、[ADR-0042](0042-code-mode.md)

## 背景

維護者 2026-12-20 要求構思「Minecraft 模式」：用 te.ime 玩 Minecraft，不必切到其他輸入法或英文鍵盤。

研究 22 查到的現況：

- **Minecraft Java 26.1 起自己開關輸入法**：文字欄位取得焦點時開啟、失去焦點時關閉。26.3 起改用 SDL3，Windows 上遊戲中是 `ImmAssociateContext(hwnd, 0)`；26.1–26.2 是每個 tick `ImmSetOpenStatus(FALSE)`。新版不會再吃掉 WASD。
- **Windows 的 TSF 輸入法在遊戲中仍收到 Shift**（MC-312123、mod IMELangRestorer）。te.ime 在沒有可輸入的文字欄位時（`Gate::ShiftOnly`）單按 Shift 仍切換智慧注音／英文並顯示「中」「英」；輸入法被關閉時（`Gate::Closed`）單按 Shift 會重新開啟成智慧注音（ADR-0009），和 26.1–26.2 每個 tick 的關閉拉鋸。Minecraft 的蹲下是左 Shift，所以每輕按一次蹲下，te.ime 就切換一次，打開聊天時是哪一種模式要碰運氣。
- **1.21.11 以前的原版不關輸入法**：智慧注音把 WASD 組成注音。mod IMBlocker（GPL-3.0，1.16.5–26.4.x，仍在維護）會在遊戲中解除輸入法 context，效果和 26.3 起相同。
- **macOS、Linux**：26.3 起只有文字欄位開著時才把按鍵交給輸入法，遊戲中連 Shift 都收不到。
- 沒有找到任何輸入法用按鍵推測（按 T 開始打字）；小狼毫的 `app_options` 只設定起始的英文狀態，Shift 仍會切換。
- 指令在智慧注音裡多半保持英文（以內建資料實打：`gamemode creative`、`give steve diamond 64`、`time set day`、`sethome base` 都正確），但最常用的 `tp` 加空白是「琛」，`tp 100 64 100` 是「琛100 64 100」。

這台 Windows 沒有安裝 Minecraft，以上關於 te.ime 在遊戲裡的結果都是從程式碼推斷的，還沒有在遊戲裡打過（ISSUE-0021 的檢查清單）。

## 決策

維護者 2026-12-20 接受，五項都選建議的選項（1A、2A、3A、4A、5A），並要求使用者可以自己加入要用遊戲模式的應用程式（第 6 項）。各項保留當時列出的選項，供日後參考。

整體做法（各項共用）：新增和 Code 模式一樣的疊加層 `game_mode`。它不是第三種模式，單按 Shift 仍只在智慧注音與英文之間切換（ADR-0003）。開著遊戲模式時有兩種狀態：

- **遊戲中**：應用程式說現在沒有可輸入的文字欄位（Windows 的 `Gate::ShiftOnly` 與 `Gate::Closed`；其他平台是失去焦點）。所有按鍵交給遊戲，te.ime 不組字。
- **打字中**：文字欄位取得焦點。te.ime 照常運作，單按 Shift 照常切換；進入時的模式依第 3 項。

判斷寫在 `te-core`：引擎知道 `game_mode` 與「現在有沒有文字欄位」，前端只回報應用程式與文字欄位的狀態，Windows 前端不再自己決定要不要重新開啟。

### 1. 名稱與範圍

- **1A（採用）**：叫「遊戲模式」，內建認得 Minecraft（Java 版與基岩版），使用者可以加其他遊戲。用 SDL3 的遊戲在遊戲中都會解除輸入法 context，同一套規則就適用；名字叫「Minecraft 模式」的話，加了別的遊戲就名不符實。
- 1B：叫「Minecraft 模式」，只認 Minecraft。

### 2. 遊戲中的單按 Shift 與 Ctrl

- **2A（採用）**：什麼都不做：不切換、不顯示通知、不重新開啟輸入法。要切換就在打字中切。
- 2B：照常切換，只是不顯示通知、不重新開啟。打開聊天時的模式仍要碰運氣，除非第 3 項強制設定。
- 2C：只忽略左 Shift，右 Shift 照常。Minecraft 的按鍵可以改，左右之分不可靠。

### 3. 文字欄位打開時的模式

- **3A（採用）**：由指令鍵打開的用英文，其他用智慧注音。te.ime 記住遊戲中最後按下的鍵（只記在記憶體，不寫 log），文字欄位打開時，如果那個鍵是指令鍵，就切到英文。指令鍵可以設定（`game_command_keys`，預設 `/`）。用滑鼠打開的告示牌、鐵砧是智慧注音。
- 3B：一律智慧注音，打指令要自己單按 Shift 切英文。
- 3C：不改，沿用上一次離開文字欄位時的模式（MC-306741 裡日文玩家要的行為）。打完指令後的下一次聊天會是英文。

### 4. 遊戲不關輸入法時（1.21.11 以前的原版）

- **4A（採用）**：te.ime 不猜。這種遊戲裡遊戲模式沒有效果；文件請玩家安裝 IMBlocker（te.ime 不附、不改它，只寫在 `docs/settings.md`），裝了之後行為和新版相同。
- 4B：按鍵推測：一個行程從沒有在遊戲中解除過輸入法時，預設遊戲中；按聊天鍵（`T`、`/`）或手動鍵進入打字中，打字中沒有組字時按 Enter 或 Esc 回到遊戲中。告示牌、書與鐵砧要按手動鍵。猜錯時（打字中死掉、改過聊天鍵）WASD 會被組字，要按 Esc 才能回到遊戲中。
- 4C：進入遊戲時切成英文、單按左 Shift 不切換（等於小狼毫的 `app_options` 加 `shift_toggle = right`），聊天要自己切、送出後要自己切回。

### 5. 怎麼認出遊戲（Windows）

- **5A（採用）**：內建兩條：`Minecraft.Windows.exe`（基岩版），以及命令列含 Minecraft 主類別或遊戲參數（`net.minecraft.client.main.Main`、`--assetIndex`）的 `javaw.exe`／`java.exe`。命令列裡有登入權杖與帳號名稱，所以只在記憶體裡找這幾個固定字串，命令列本身不記錄、不放進最近使用的應用程式清單。使用者自己加的應用程式見第 6 項。
- 5B：只看視窗類別與標題（`GLFW30`／`SDL_app`，加上標題以 `Minecraft` 開頭）。標題會被 mod 和整合包改掉，類別是所有 GLFW、SDL 程式共用。
- 5C：不內建，只靠使用者清單。加 `javaw.exe` 會連帶影響所有 Java 程式。

認錯的代價不大：遊戲模式只在「沒有可輸入的文字欄位」時改變行為，所以被誤認的 Java 程式只是少了「在非文字區域單按 Shift 先切好模式」。

### 6. 使用者自己加入的應用程式

維護者 2026-12-20 要求：內建清單以外的遊戲（或任何應用程式），使用者可以自己加入遊戲模式，也可以把內建清單認到的應用程式排除。做法照 [ADR-0042](0042-code-mode.md) 的 Code 模式規則，三個地方都能改，寫進同一份 `settings.ini`：

- **設定檔**：`game_mode_apps` 加入、`game_mode_exclude_apps` 排除（排除優先），寫法同 `code_mode_apps`：Windows 寫 `.exe` 名、macOS 寫 bundle ID、Linux 寫程式名，不分大小寫，可用 `*` 萬用字元，同時比對完整識別字與路徑的最後一段。
- **輸入法選單**：在目前的應用程式就地加入或排除：「在「X」使用遊戲模式」「在「X」不使用遊戲模式」「清除「X」的遊戲模式規則」（文字定案前先加進 [ui-terms](../ui-terms.md)）。
- **設定視窗**：遊戲模式的應用程式清單，每列可切換「使用」「不使用」或移除；以各平台原生的選擇器加入（Windows 的執行中視窗清單與 `.exe`／`.lnk` 選擇器、macOS 的 `.app` 選擇器與執行中 App 清單、Linux 的已安裝應用程式），並列出內建清單供參考。沿用 Code 模式的元件與 C ABI 的寫法。
- 同一個應用程式不能同時是 Code 模式與遊戲模式的規則：在其中一邊加入時，從另一邊移除。內建清單仍是遊戲模式優先（見下方設定表之後的說明）。
- 最近使用過的應用程式清單照 Code 模式只放在記憶體，不寫進 log 或檔案。

### 設定

| 設定鍵 | 值 | 預設 | 說明 |
| --- | --- | --- | --- |
| `game_mode_auto` | `on`、`off` | `on` | 進入內建清單的遊戲時自動開啟遊戲模式 |
| `game_mode_apps` | 逗號分隔清單 | 空白 | 使用者加入的應用程式，寫法同 `code_mode_apps`（不含 `:smart`／`:english`）；輸入法選單與設定視窗也寫這一項（第 6 項） |
| `game_mode_exclude_apps` | 逗號分隔清單 | 空白 | 使用者排除的應用程式，優先於前兩項（第 6 項） |
| `game_command_keys` | 按鍵清單 | `/` | 第 3 項 3A 的指令鍵 |
| `key.global.toggle_game_mode` | 按鍵 | 無 | 在目前的應用程式手動開關遊戲模式（只到切換視窗或重新啟動為止，同 Code 模式的手動切換） |

遊戲模式優先於 Code 模式：同一個應用程式兩邊都符合時用遊戲模式。

## 考慮過的選項

- **te.ime 自己做一個 Minecraft mod**：超出輸入法的範圍（[ADR-0024](0024-extensions-and-sync.md) 的外掛只有資料包與程式），IMBlocker 已經有人維護，26.1 起原版也有支援。
- **以全螢幕判斷遊戲**：26.1 起預設不用獨佔全螢幕，很多人用視窗模式玩；全螢幕的影片與簡報也會被誤認。
- **所有應用程式在沒有文字欄位時都不切換**：改變 ADR-0003 與 ADR-0009 的行為，使用者在桌面上按 Shift 先切好模式的習慣會失效。
- **跟著 `GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION` 切換中英**：IMBlocker、IMELangRestorer 用 `ImmSetConversionStatus` 設定中英，te.ime 現在不讀這個 compartment。這是 Windows 輸入法的一般相容性，不限遊戲，另外處理（記在 ISSUE-0021）。

## 後果

- 預設行為只在認得的遊戲裡改變；其他應用程式完全不變。
- 實作順序：先做 Windows（核心、前端、設定檔、設定視窗與選單），因為 Shift 的問題只在 Windows；macOS 與 Linux 在遊戲中本來就收不到按鍵，等實機記下遊戲的 bundle ID（推測 `net.java.openjdk.java`）與 app ID（推測 `com.mojang.minecraft`）之後，再接上第 3 項的起始模式。
- 動到的地方（Windows 階段）：`te-core` 的遊戲模式狀態、單按的處理與設定；Windows 前端認出遊戲、把文字欄位的狀態交給核心、遊戲模式下不重新開啟；設定視窗的遊戲模式選項與應用程式清單、輸入法選單的就地加入與排除（第 6 項）；`docs/settings.md`、`docs/ui-terms.md` 加上「遊戲模式」。C ABI 與 macOS、Linux 設定視窗的應用程式清單在第二階段一起做。
- 先寫 golden 測試（遊戲中的單按 Shift／Ctrl 不切換、指令鍵打開時是英文、其他是智慧注音、打字中照常、使用者加入與排除的應用程式、Code 模式與遊戲模式同時符合時用遊戲模式），再改核心。
- TSF 在 `ImmAssociateContext(NULL)` 與 `ImmSetOpenStatus(FALSE)` 之後實際回報什麼、候選窗的位置、無邊框全螢幕下 te.ime 的視窗，都要在有 Minecraft 的 Windows 上實測（26.4.1、26.2、1.21.11＋IMBlocker、基岩版），檢查清單在 ISSUE-0021。實測結果和推論不同時，先改這份 ADR 再實作。

## 放在本體還是外掛（2026-12-20 評估）

維護者 2026-12-20 要求評估遊戲模式是否應該做成外掛。結論：機制與內建的 Minecraft 規則放在本體；以後若要讓別人提供遊戲清單，再考慮由資料包提供清單。

- **外掛做不了這個機制**：[ADR-0024](0024-extensions-and-sync.md) 決策 3 不做行程內的程式外掛，決策 4 規定改變按鍵行為的功能寫在 `te-core`、以設定開關，外掛只提供資料。遊戲模式改的是單按 Shift／Ctrl 與文字欄位打開時的模式，正是按鍵行為。獨立程式外掛只透過 te.ime 資料夾裡的檔案往來，不知道現在的焦點與文字欄位狀態，所以就算要做成外掛，也只能提供設定或清單，機制還是得在本體。
- **預設就該修好的是錯誤**：ISSUE-0021（蹲下就切換或重新開啟 te.ime）是 te.ime 自己的規則在遊戲裡造成的。做成外掛的話，沒有安裝的人仍然會遇到；官方外掛（例如同步）也沒有放進安裝檔。
- **成本**：核心是新的 `game_mode.rs`（311 行，含測試）與 `engine.rs` 約 80 行；不在內建清單、使用者也沒有加入的應用程式，行為完全不變，`game_mode_auto = off` 就回到原本的行為。把外掛全部移除仍是本體的行為（ADR-0024 決策 1）。
- **清單是資料**：內建清單現在只有基岩版的執行檔名與 Java 版的命令列字串，和 Code 模式內建的 IDE 清單一樣寫在核心。只有一筆不值得為它新增資料包格式；使用者自己的清單已經在 `settings.ini`，同步外掛也會帶著走。以後內建的遊戲多了，或社群想維護清單，可以在 [ADR-0027](0027-plugin-descriptor-and-data-packs.md) 的資料包加一個遊戲清單欄位，到時另寫 ADR。

## 實作（2026-12-20，Windows 階段）

- **核心**：`game_mode.rs` 放內建清單、Java 版命令列的比對、使用者規則（排除優先，其次是使用者加入的，最後是 `game_mode_auto` 的內建清單）與手動切換的記錄（設定改變時清掉，同 Code 模式）。引擎多了 `set_game_mode`、`set_text_field`、`in_game`：遊戲中 `process_key` 一開始就交還按鍵，不處理單按、不處理全域按鍵（所以 `key.global.toggle_game_mode` 只在打字中有作用）；遊戲中最後按的鍵只存在引擎的欄位，不寫 log。文字欄位消失時丟掉組字（遊戲已經關掉文字欄位，沒有地方可以送出）。`Settings::apply_code_app_rule`、`apply_game_app_rule` 負責「一個應用程式不能同時是兩邊的規則」，設定檔、輸入法選單、設定視窗與 C ABI 都走這兩個函式。
- **Windows 前端**：每個按鍵先把「`Gate` 是不是 `Open`」交給引擎，文字欄位打開而模式改變時，公布模式並更新工作列按鈕，不顯示切換提示。遊戲中所有按鍵都交給引擎（引擎只記最後一個鍵），不再改成 `Key::Modifier`。遊戲模式開著時，第一次取得焦點不重新開啟被關閉的輸入法（ISSUE-0011 的修正不適用於遊戲）。Java 版在行程內以 `std::env::args_os()` 比對兩個字串，結果只留一個布林值。輸入法選單加「遊戲模式」與就地加入／排除的項目。
- **設定視窗**：「一般」分頁的「遊戲模式」區塊有「自動開啟」與「應用程式清單…」。清單沿用 Code 模式的對話框，按鈕改成「使用」「不使用」「移除」。`game_command_keys` 只能在設定檔改。跨裝置同步的「不同步」沒有加遊戲模式清單的勾選（三個平台共用同一組勾選），要只留在本機時在「其他」填 `game_mode_apps, game_mode_exclude_apps`。
- **和推論不同的地方**：背景說「這台 Windows 沒有安裝 Minecraft」，後來發現維護者的 Windows 有 Java 1.20.1 的模組包，它的命令列沒有 `net.minecraft.client.main.Main`、有 `--assetIndex`（ISSUE-0021），兩個字串都要比對，決策 5 不用改。
- **還沒做**：遊戲內實測（ISSUE-0021 的檢查清單）；26.3 起的路徑（見下一節）；C ABI、macOS、IBus、Fcitx5（第二階段）。

## 替身程式實測（2026-12-20）

安裝 `8beaee7` 的建置後，維護者的 Minecraft 已關閉，但這台的模組包是 1.20.1（決策 4，遊戲模式沒有效果），所以先用自己寫的替身程式測 26.x 的兩條路徑。替身程式是一個 WinForms 視窗加一個文字框：遊戲中的按鍵記錄後丟掉，`T` 打開聊天、`/` 打開以 `/` 開頭的聊天，Enter 送出、Esc 關閉。它不支援 TSF，和 GLFW、SDL3 一樣經過 Windows 的 IMM32 相容層。設定檔加入它（`game_mode_apps`），以 `SendInput` 送鍵，`OutputDebugString` 擷取 te.ime 的紀錄。

- **26.1–26.2（遊戲中每 50 ms `ImmSetOpenStatus(FALSE)`）**：和設計相同。遊戲中的 Shift、Ctrl 是 `Gate::Closed`，不切換、不重新開啟、不顯示提示；`T` 打開的是智慧注音（`你好`），`/` 打開的是英文（`/tp100 64 100`，少的空白是 [ISSUE-0022](../issues/0022-english-commit-key-lost-in-imm-apps.md)，和遊戲模式無關），接著的 `T` 回到智慧注音。在聊天裡按 `key.global.toggle_game_mode` 可以開關遊戲模式；關掉之後，遊戲中單按 Shift 又會重新開啟並切換（ISSUE-0021 原本的現象）。
- **26.3 起（SDL3：遊戲中 `ImmAssociateContextEx(hwnd, NULL, 0)`，打字時 `IACE_DEFAULT`）：和推論不同。** 遊戲中 te.ime 完全收不到按鍵，連 Shift、Ctrl 都沒有（這兩個鍵在 debug 紀錄裡一定會出現）。結果：
  - 蹲下不會切換 te.ime，ISSUE-0021 在這條路徑上沒有出現。背景裡「TSF 輸入法在遊戲中仍收到 Shift」是 MC-312123 對微軟拼音的回報，te.ime 在替身程式裡不是這樣；真的遊戲是否相同未驗證。
  - 但 te.ime 也不知道「現在沒有文字欄位」，更收不到 `/`，所以決策 3A 沒有作用：聊天沿用上一次的模式，智慧注音時 `/tp 100 64 100` 打出 `/琛100 64 100`。
  - te.ime 收得到的訊號是 TSF 的焦點：遊戲中 `ITfThreadMgrEventSink::OnSetFocus` 的文件是空的，打開聊天時換成文字框的文件（紀錄的 `document focus document=false／true`）。

**提議的修改（待維護者決定，決定後先改決策 3 與實作段落，再寫 golden 測試）**：

1. Windows 前端在遊戲模式的應用程式裡，焦點文件消失時也把「沒有文字欄位」交給核心，焦點文件回來時交「有」；按鍵時的 `Gate` 照舊。
2. 指令鍵改由放開判斷：遊戲在按下 `/` 時就打開聊天，所以 te.ime 收到的第一個事件是 `/` 的放開。文字欄位打開後、還沒打字前，第一個「沒看到按下」的放開就當成打開欄位的鍵。替身程式的 debug 紀錄不記錄字母與符號鍵，`/` 的放開是否真的送到 te.ime 還沒確認，要用 trace 等級再測一次。
3. 焦點與放開的先後不固定，核心要在兩者都到之前不打出字，或者在第一個字之前改好模式。

另外：`key.global.toggle_game_mode` 實測時先用 Ctrl+Alt+G，被 Google 雲端硬碟的全域快捷鍵拿走，te.ime 收不到；改用 Ctrl+Shift+F11 後正常。預設沒有綁按鍵，所以不影響預設行為。
