# ADR-0035: 按鍵動作對照、內建風格與防呆

- 狀態：已接受
- 日期：2026-12-14
- 範圍：core, windows, macos, ibus, fcitx5
- 取代：—

## 背景

維護者 2026-12-14 要求：「為追求極致的客製化，所有功能都應要設立進階選項，讓使用者可以自定義如何輸入以及映射，並且可以自行錄製快捷鍵。」盤點與設計評估在 [研究 18](../research/18-customization-and-english-word-selection.md)，維護者同日全部採納其中的建議，分成四份 ADR：

| ADR | 內容 | 分期 |
| --- | --- | --- |
| 本 ADR | 按鍵動作對照的資料模型、按鍵寫法、內建風格、衝突檢查、防呆、候選窗與切換的選項 | 第一期 |
| [ADR-0036](0036-settings-tabs-and-shortcut-recording.md) | 設定視窗分頁、快捷鍵錄製、設定的匯出匯入與錯誤顯示 | 第二期（Windows）、第三期（macOS、Linux） |
| [ADR-0037](0037-zhuyin-layouts-and-punctuation-maps.md) | 注音鍵盤配置與自訂標點對照 | 第三期 |
| [ADR-0038](0038-english-word-selection.md) | 英文單字選詞與自動完成、關閉智慧轉英 | 第四期（可與二、三平行） |

現況（研究 18 已核對）：設定檔只有 12 個設定；組字區與候選窗的按鍵寫在 `engine.rs` 的 `dispatch` 與 `candidate_key`，每頁 9 個候選（`CANDIDATES_PER_PAGE`）與 1–9 的標籤寫在核心與四個前端；快捷鍵型別 `Hotkey` 只能是「修飾鍵＋`space` 或一個可見 ASCII 字元」；`Key` 沒有 F 鍵與 Insert，Ctrl、Alt、Super、Caps Lock 都是 `Key::Modifier`；設定檔的錯誤沒有交給設定視窗。

和舊決定的關係：[需求規格](../planning/requirements.md) 寫 Windows「鍵位與快捷鍵照華碩與微軟注音，不另做對應」；[ADR-0034](0034-punctuation-width.md) 的快捷鍵是單一 `Hotkey`。本 ADR 改成「預設照舊，使用者可以改」。不做行程內腳本（[ADR-0024](0024-extensions-and-sync.md) 決策 3）不變。

## 決策

1. **原則**
   - 宣告式：設定只描述「哪個按鍵做哪個動作」與少數有明確意義的選項，不做腳本或巨集。
   - 判斷都在 `te-core`：按鍵比對、衝突與系統保留鍵的檢查、防呆。前端只把按鍵轉成 `KeyEvent`、顯示核心給的標籤與錯誤。
   - 預設不變：內建風格 `asus` 就是目前的行為。實作前先以 golden 測試固定目前每個按鍵的行為，沒有改設定的人感覺不到差別。

2. **三層設定**，後面的蓋過前面的：
   1. 內建風格（`preset`，預設 `asus`）。
   2. `keymaps/<名稱>.ini`：大型對照表，放在 te.ime 資料夾的 `keymaps/`；目前只有自訂注音鍵盤用到（ADR-0037）。
   3. `settings.ini` 裡的個別設定。
   - `settings.ini` 只寫和風格不同的設定；設定視窗存檔照 [ADR-0034](0034-punctuation-width.md) 決策 5 只改有變的行、拿 `settings.lock`。
   - 不加 `[section]`：現有解析器把沒有 `=` 的行當成格式錯誤，不同區段的同名 key 也會互相蓋掉。新設定的名稱以點分隔（`key.cand.page_next`），舊版會當成不認得的 key 略過。
   - 換風格不刪除個別設定；設定視窗另有「只重設按鍵」（決策 8）。

3. **動作與情境**：按鍵依情境比對，順序是「全域 → 候選窗（開著時）→ 組字區 → 打字」，沒有對到任何動作的鍵照目前的方式處理（候選窗開著時，沒對到的鍵關閉候選窗再照一般處理）。

   | 設定名稱 | 情境 | `asus` 的按鍵（目前的行為） | 動作 |
   | --- | --- | --- | --- |
   | `key.global.toggle_mode` | 全域 | 依 `shift_toggle`：`tap:shift`、`tap:shift_l`、`tap:shift_r` 或沒有 | 切換智慧注音／英文 |
   | `key.global.toggle_punctuation` | 全域（只在智慧模式） | 依 `punctuation_toggle_key`，預設沒有 | 切換全形／半形標點 |
   | `key.comp.commit` | 組字區 | `enter` | 送出組字（有標記時是加詞，見 `add_phrase`） |
   | `key.comp.cancel` | 組字區 | `escape` | 有標記時只清除標記，否則清除組字 |
   | `key.comp.backspace` | 組字區 | `backspace` | 刪除游標前的單位 |
   | `key.comp.delete` | 組字區 | `delete` | 刪除游標後的單位 |
   | `key.comp.home`、`key.comp.end` | 組字區 | `home`、`end` | 游標到開頭、結尾 |
   | `key.comp.left`、`key.comp.right` | 組字區 | `left`、`right` | 移動游標 |
   | `key.comp.mark_left`、`key.comp.mark_right` | 組字區 | `shift+left`、`shift+right` | 標記片段（ADR-0033 決策 3） |
   | `key.comp.add_phrase` | 組字區（有標記時） | `enter` | 把標記的片段加入自訂詞 |
   | `key.comp.open_candidates` | 組字區 | `down` | 開候選窗 |
   | `key.cand.next`、`key.cand.prev` | 候選窗 | `down, right`、`up, left` | 移動高亮 |
   | `key.cand.first`、`key.cand.last` | 候選窗 | `home`、`end` | 第一個、最後一個 |
   | `key.cand.page_next` | 候選窗 | `space, pagedown` | 下一頁（最後一頁回到第一頁） |
   | `key.cand.page_prev` | 候選窗 | `shift+space, pageup` | 上一頁（第一頁到最後一頁） |
   | `key.cand.commit` | 候選窗 | `enter` | 選高亮的候選 |
   | `key.cand.cancel` | 候選窗 | `escape, backspace, delete` | 關閉候選窗 |
   | `key.cand.forget` | 候選窗 | `shift+delete` | 忘掉高亮的學習詞（ADR-0033） |

   - 值是以逗號分隔的按鍵；`none` 或空白是不用按鍵（必要動作除外，決策 7）。
   - 智慧模式組字中的 Space（一聲與送出）、注音鍵、符號鍵、數字鍵屬於鍵盤配置與標點對照（ADR-0037），不是這裡的動作。
   - `shift_toggle` 與 `punctuation_toggle_key` 照舊可用：沒有寫 `key.global.*` 時由它們決定；兩者都寫時以 `key.global.*` 為準。設定視窗寫入時，`punctuation_toggle_key` 照舊寫成 ADR-0034 的寫法（`ctrl+.`），讓舊版也讀得懂。

4. **按鍵的寫法**（核心型別 `KeyTrigger`，取代 `Hotkey`）
   - 按下：零到多個修飾鍵 `ctrl`、`alt`、`shift`、`super`（ADR-0034 的別名照收）以 `+` 接一個鍵：
     - 字母、數字。
     - 不按 Shift 的符號鍵用名稱：`comma` `period` `slash` `semicolon` `quote` `lbracket` `rbracket` `backslash` `grave` `minus` `equal`。按 Shift 的符號寫成 `shift+` 加基本鍵（`>` 是 `shift+period`）。讀檔時仍接受單一符號字元（`ctrl+.`、`ctrl+>`），寫入 `key.*` 時一律用名稱，避免 `,` 和分隔、`#` 和註解衝突。
     - 具名鍵：`space` `enter` `tab` `escape` `backspace` `delete` `insert` `home` `end` `pageup` `pagedown` `left` `right` `up` `down` `f1`–`f24`。
   - 單按：`tap:shift`（任一側）、`tap:shift_l`、`tap:shift_r`、`tap:ctrl_l`、`tap:ctrl_r`。判斷照目前的單按 Shift（`shift_tap_timeout_ms`、中間按過其他鍵或同時按著其他修飾鍵就不算）。單按 Alt 與 Caps Lock 第一期不開放：Windows 放開 Alt 會讓 app 進入選單列、Caps Lock 會同時改變系統的大小寫鎖定，要先在三個平台實機確認輸入法能不能完全攔下，另外決定。
   - 比對：字元換回美式鍵盤不按 Shift 的鍵再比修飾鍵（沿用 ADR-0034 決策 4）；Caps Lock 不影響；數字鍵盤的鍵不算。
   - 寫回檔案時修飾鍵依 `ctrl`、`alt`、`shift`、`super` 排序，全部小寫。（2026-12-14 起，具名鍵只多按了 Shift 時，同一情境沒有綁定 Shift 版本就當成沒按 Shift；同一個鍵對到多個動作時依決策 3 表格的順序，見 [ADR-0039](0039-keymap-default-preset-and-shift.md) 決策 2、3。）

5. **各情境能用的按鍵**
   - 全域：要有 `ctrl`、`alt` 或 `super`，或是 `shift+` 具名鍵（例如 `shift+space`），或 F 鍵，或單按；不能是單獨的字母、數字、符號、方向鍵或 Enter 這類 app 要用的鍵（全域動作在沒有組字時也會攔下按鍵）。
   - 組字區：不能是單獨或只加 Shift 的字母、數字、符號與 Space（它們要拿來打字；Shift＋字母是大寫英文，ADR-0021）。
   - 候選窗：可以用單獨的符號或字母（例如 `minus`、`equal` 翻頁），但不能和選字鍵重複；這些鍵在候選窗開著時就不再打字，設定視窗會提示。
   - 同一情境裡同一個鍵只能對一個動作；全域動作會蓋過候選窗與組字區的同一個鍵，設定視窗提示（例如全域用 `shift+space` 時候選窗的上一頁要靠 PageUp，ADR-0034 決策 4）。

6. **衝突與系統保留鍵的檢查**在核心，給設定視窗與錄製（ADR-0036）用，分四級：

   | 等級 | 意思 | 例子 | 設定視窗 |
   | --- | --- | --- | --- |
   | 禁止 | 違反決策 5 或 7 | 全域用 `a`；必要動作清空 | 不能存 |
   | 衝突 | 同一情境已有其他動作用這個鍵 | 候選窗 `space` 同時是翻頁與關閉；翻頁鍵和選字鍵重複 | 讓使用者選「改給這個動作」或取消 |
   | 系統保留 | 作業系統或輸入法框架通常先攔走 | Windows `super+space`、`ctrl+space`；macOS `ctrl+space`、`ctrl+alt+space`、`super+space`；GNOME `super+space`；Fcitx5 的 `ctrl+space` 與單按左 Shift（ISSUE-0004） | 警告，使用者確認後可以存 |
   | 遮蔽 | 擋住其他情境或常見的 app 快捷鍵 | 全域用 `shift+space`；用 `ctrl+c`、`ctrl+v`、`ctrl+z` | 提示，可以存 |

   保留鍵清單依 `Platform` 與 Linux 的框架（IBus 或 Fcitx5）分開，寫在核心，標明來源；清單是提示用的，不阻擋使用者。

   （2026-12-14 實作時補充，`core/te-core/src/keycheck.rs`：Linux 的設定程式不知道正在用哪個框架，所以 Linux 列出所有框架的鍵，說明文字寫出是哪個框架。2026-12-14 讀過來源後多列了 Windows 的 `super+shift+space`、`ctrl+super+space`（切換輸入法）與 `super+period`、`super+semicolon`（表情符號面板），macOS 的 `ctrl+super+space`（表情與符號），Linux 的 `super+space` 也是 Fcitx5 切換輸入法群組的鍵。來源：Microsoft Support〈Keyboard shortcuts in Windows〉、Apple Support〈Mac keyboard shortcuts〉（102650）、fcitx5 `src/lib/fcitx/globalconfig.cpp` 的 `TriggerKeys` 與 `AltTriggerKeys`。GNOME 的 `switch-input-source` 預設值沒有抓到原始檔，沿用[研究 02](../research/02-linux-ime-frameworks.md)。「遮蔽」包含：全域的鍵擋住其他情境的同一個鍵（含 ADR-0039 決策 2 的 Shift 退回）、候選窗的字母、數字、符號鍵不再打字，以及常見的 app 快捷鍵（Ctrl，macOS 是 ⌘，加 A C F N O P S T V W X Z，Windows 與 Linux 另加 Y，以及加 Shift＋Z）。）

7. **防呆**
   - 必要動作：`key.comp.commit`、`key.comp.cancel`、`key.comp.backspace`、`key.cand.commit`、`key.cand.cancel` 至少要有一個按鍵。設定檔把它們清空或寫成不能用的值時，核心改用目前風格的按鍵，並記成設定問題（行號、key、種類「改用預設」）。
   - 單一設定寫錯時只略過那一行（照 [ADR-0023](0023-user-settings.md) 決策 2），其他設定照常生效。
   - 滑鼠的入口照舊不受按鍵設定影響：Windows 工作列的中／英按鈕與右鍵選單、macOS 輸入法選單、IBus 輸入來源選單、Fcitx5 選單都能切換模式與打開設定。

8. **重設與錯誤回報**（設定視窗的介面在 ADR-0036）
   - 核心提供：單一設定還原成風格的值、只重設按鍵（所有 `key.*` 與 `candidate_select_keys`）、全部重設（先在 `settings.lock` 內把原檔複製成 `settings.ini.bak`，`user-phrases.txt` 與 `learned/` 不動）。
   - 設定問題交給設定視窗：行號、截斷的 key、種類與說明文字，不含整行內容（照 [logging](../architecture/logging.md) 的隱私規則）。

   （2026-12-14 實作時補充：按鍵還原成風格的值後，存檔把那一行改成註解，不留下和風格相同的按鍵；其他設定還原後照舊寫成預設值。設定問題另外加上「檔案超過 64 KiB」與「讀不到檔案」兩種，行號是 0。）

9. **候選窗與切換的選項**

   | 設定 | 值 | 預設 | 說明 |
   | --- | --- | --- | --- |
   | `preset` | `asus` | `asus` | （2026-12-14 起預設風格改名為 `default`，見 [ADR-0039](0039-keymap-default-preset-and-shift.md) 決策 1；2026-12-16 起是 `pc` 與 `mac` 兩個風格，macOS 預設 `mac`，見 [ADR-0040](0040-mac-keyboard-preset.md)。）內建風格。第一期只有 `asus`；微軟注音、小麥注音、Mac 筆電等風格要先查證按鍵的來源（研究 07、10，[ISSUE-0003](../issues/0003-asus-ux-hands-on-check.md)）再逐一加入，不憑記憶定義 |
   | `candidate_select_keys` | 1–9 個不重複的字母或數字，例如 `asdfghjkl` | `123456789` | 選字鍵，個數就是每頁的候選數；按 Shift 時照舊不選字 |
   | `candidate_anchor` | `auto`、`after`、`before` | `auto` | 候選從哪裡取詞：`auto` 是目前的做法（游標後是音節就從游標往後，否則取游標前的詞）；`after` 只取游標後、`before` 只取游標前 |
   | `cursor_after_choose` | `stay`、`after_word` | `stay` | 選字後游標留在原處（目前的做法）或移到選中的詞後面 |
   | `mode_switch_composition` | `keep`、`commit`、`clear` | `keep` | 切換中英時組字保留（目前的做法，ADR-0003）、先送出或清除 |
   | `switch_notice` | `on`、`off` | `on` | 切換中英與全形／半形時游標旁的通知（工作列、選單照常顯示） |

   （2026-12-14 實作時補充：`after` 在游標後沒有音節時（例如游標在最後）列出最後一個音節開始的詞，`before` 在游標前沒有音節時列出到第一個音節為止的詞，和 [ADR-0014](0014-candidates-and-correction.md)「考慮過的選項」裡新酷音、小麥注音的做法一致；`mode_switch_composition` 只用在按鍵切換，選單與工作列按鈕切換照舊保留組字；`switch_notice` 也管 Fcitx5 切換模式時顯示的輸入法名稱。）

10. **C ABI 與前端**
    - 按鍵：新增 `TE_KEY_INSERT`、`TE_KEY_FUNCTION`（`codepoint` 是 1–24）、`TE_KEY_CONTROL_LEFT`／`RIGHT`、`TE_KEY_ALT_LEFT`／`RIGHT`、`TE_KEY_SUPER_LEFT`／`RIGHT`、`TE_KEY_CAPS_LOCK`。`TE_KEY_MODIFIER` 保留給 Fn 等其他修飾鍵，舊前端照送也照常運作；未知的值照舊當成 `TE_KEY_OTHER`。四個前端改成送出這些鍵（Windows `keymap.rs`、macOS `KeyMapper.swift`、IBus `engine.c`、Fcitx5 `teime.cpp`）。
    - 候選窗：`te_engine_candidate_label`（第 i 個候選的標籤），每頁的候選數改由核心決定，前端不再假設 9 個與 1–9。
    - 設定編輯器（`TeSettingsEditor`）：列出動作與風格（名稱、情境、說明）、以 `KeyTrigger` 的文字讀寫按鍵、檢查一個按鍵（決策 6 的結果與說明）、產生顯示用的標籤（取代三個設定視窗各自的 `hotkey_label`、`shortcutLabel`、`te_shortcut_label`）、設定問題清單、決策 8 的重設。
    - 確切的函式簽名在實作時定，照 AGENTS.md 的 C ABI 規則（只用 C 型別、未知值不可 UB、字串由引擎持有），`te_ime.h` 以 cbindgen 產生。

11. **效能**：設定在 `Engine::apply_settings` 時編譯成不可變的對照表，`Engine` 只持有 `Arc`；每鍵比對是幾個列舉比較，`wants_key` 複製引擎時也只多一次參考計數。實作後以 `cargo bench -p te-data` 確認仍在 [ADR-0015](0015-conversion-evaluation-and-latency.md) 的延遲預算內。

12. **實作順序與驗證**
    1. golden 測試固定目前所有組字區與候選窗按鍵的行為（不改程式就應該全部通過）。
    2. `KeyTrigger` 的解析、寫回、正規化與決策 5、6、7 的單元測試；再加上改按鍵後行為的 golden 測試（先失敗再改核心）。
    3. 核心改成查對照表；C ABI 與 `te_ime.h`；四個前端送出新按鍵與候選標籤。
    4. 驗證：`cargo test --workspace`、`cargo bench -p te-data`、`docker compose run --rm linux`、Windows `build.ps1` 加上手改 `settings.ini` 的實機打字；macOS 看 CI 的建置與 `swift test`，實機在 Mac 上補，做不到就在 ISSUE-0002 與 ISSUE-0008 標「未驗證」。

## 考慮過的選項

- **全部寫進 `settings.ini`、包括預設值**：舊版相容、同步最簡單，但自訂注音表與所有預設會讓檔案變大（上限 64 KiB），使用者也看不出自己改了什麼。
- **另開 `keymap.ini` 放所有按鍵**：職責分離，但舊版與 `te-sync` 都不知道新檔，兩個檔要一起保持一致，鎖也要兩把。
- **`settings.ini` 加 `[section]`**：好讀，但舊版解析器會把區段標題當成錯誤、同名 key 互相蓋掉。
- **腳本或巨集（Lua、WASM）**：彈性最大，但違反 ADR-0024 決策 3（在每個 app 的行程裡多一份執行環境與攻擊面），每鍵延遲也難保證。
- **全域動作允許單獨的鍵**：例如用 F 鍵以外的單鍵切換模式；全域動作在沒有組字時也攔下按鍵，單獨的方向鍵或 Enter 會讓 app 失去這些鍵，所以只開放 F 鍵與單按。
- **依平台自動選風格**（macOS 預設 Mac 筆電風格）：預設行為會在平台之間分歧，違反「三個平台一致」；使用者自己選。（2026-12-16 維護者改為 macOS 預設 Mac 鍵盤的風格 `mac`，三個平台都能選，見 [ADR-0040](0040-mac-keyboard-preset.md)。）

## 後果

- 需求規格 Windows 段的「不另做對應」改成「預設照華碩與微軟注音，使用者可以改」；F-15（設定介面）與 F-05（候選窗）的狀態在實作後更新。
- ADR-0034 的 `punctuation_toggle_key` 成為 `key.global.toggle_punctuation` 的舊寫法，行為不變；ADR-0034 決策 4 的比對規則沿用到所有按鍵。
- `Key`、C ABI 與四個前端都要加新按鍵；Linux 設定程式的 `TE_ENTRIES_MAX = 8` 與 `TeEntry.value` 32 位元組的限制要放寬。
- 設定視窗要能顯示與編輯幾十個按鍵，單頁放不下，所以和 ADR-0036 的分頁一起做；第一期完成前，使用者只能手改 `settings.ini`。
- 同步外掛 `te-sync` 同步 `settings.ini`，按鍵設定跟著同步；`keymaps/` 的同步與 `settings.lock` 的補強在 ADR-0028 定案前處理（ADR-0034「後果」）。
- 未驗證、要實機確認的：四個前端送出新按鍵（左右 Ctrl、F 鍵）、單按左右 Ctrl 在各平台能不能不干擾 app、系統保留鍵清單是否準確、改按鍵後的實機打字。
