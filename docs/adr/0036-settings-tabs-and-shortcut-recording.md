# ADR-0036: 設定視窗分頁、快捷鍵錄製與設定的匯出匯入

- 狀態：已接受
- 日期：2026-12-14
- 範圍：windows, macos, ibus, fcitx5, core
- 取代：—

## 背景

[ADR-0035](0035-keymap-actions-and-presets.md) 讓組字區、候選窗與全域動作的按鍵都能改，按鍵設定有幾十項。三個設定視窗目前都是單頁：Windows `te-settings.exe`（[ADR-0023](0023-user-settings.md) 決策 8，內容太高時捲動）、macOS 的 SwiftUI 視窗（[ADR-0029](0029-macos-settings-window.md)）、IBus／Fcitx5 共用的 GTK 4 視窗（[ADR-0030](0030-linux-settings-window.md)）。快捷鍵只能從清單選或在設定檔手寫；[ADR-0034](0034-punctuation-width.md) 考慮過錄製元件但沒做，理由是三個平台各要寫一個，macOS、Linux 在 Windows 開發機上無法實際操作。

維護者 2026-12-14 決定要能自行錄製快捷鍵，設定視窗改成分頁，錄製 Windows 先做並實測，macOS、Linux 接著做（[研究 18](../research/18-customization-and-english-word-selection.md)）。

## 決策

1. **分頁**：三個設定視窗都分成五頁，每頁內容太高時各自捲動。

   | 分頁 | 內容 |
   | --- | --- |
   | 一般 | 中英切換（Shift）、Caps Lock、模式範圍與預設模式、字級、切換通知 |
   | 按鍵與快捷鍵 | 風格、每個動作的按鍵（ADR-0035 決策 3）、選字鍵與候選窗選項、只重設按鍵 |
   | 標點 | 全形標點與個別符號、切換快捷鍵、Ctrl＋符號、自訂標點（[ADR-0037](0037-zhuyin-layouts-and-punctuation-maps.md)） |
   | 詞庫與英文 | 注音鍵盤配置（ADR-0037）、記住選過的詞、清除記住的詞、英文單字選詞（[ADR-0038](0038-english-word-selection.md)） |
   | 外掛 | 外掛清單與開關、打開外掛資料夾 |

   各平台用原生元件：Windows 的 tab control（common controls 的 `ICC_TAB_CLASSES`，不加依賴）、macOS SwiftUI 的 `TabView`、GTK 4 的 `GtkStack` 加 `GtkStackSidebar`。Windows 的「開啟設定檔／確定／取消／套用」照舊固定在底部；macOS 與 Linux 改了就存、底部只有「開啟設定檔」一個按鈕，2026-12-23 起移到「一般」分頁的「設定檔」區塊。（2026-12-25 起，macOS 的 `TabView` 換成工具列的分頁，見 [ADR-0054](0054-macos-settings-toolbar-and-sdk.md)。）

2. **按鍵的列**：每個動作一列，顯示核心給的動作名稱、目前的按鍵（核心產生的標籤，例如 Windows 的「Ctrl＋Shift＋.」、macOS 的「⌃⇧.」）、「錄製」「清除」「還原」按鈕，以及核心檢查的結果（ADR-0035 決策 6 的禁止、衝突、系統保留、遮蔽）。一個動作可以有多個按鍵，每個按鍵可以個別移除。

   （2026-12-15 Windows 實作時補充：「清除」、移除個別按鍵與決策 3 的清單合成一個「其他…」選單。寫了 `key.global.*` 時，被它取代的「單按 Shift 切換中英」與標點快捷鍵的下拉選單變成不能選。）

3. **錄製的流程**（三個平台相同）
   - 按「錄製」後，錄製框進入錄製狀態並顯示「請按下按鍵」。下一個按下的組合就是錄到的鍵；只按下再放開一個修飾鍵、中間沒有其他鍵，錄成單按（`tap:shift_l` 等）。
   - Esc、Enter、Tab、Backspace 也是可以錄的鍵；取消錄製改按旁邊的「取消」，或點視窗其他地方。
   - 錄到的鍵交給核心檢查並轉成 `KeyTrigger` 的文字與顯示標籤；禁止的不能加，衝突的讓使用者選「改給這個動作」或取消，系統保留與遮蔽顯示警告後由使用者確認。
   - 錄不到的鍵（作業系統或輸入法框架先攔走的，例如 Fcitx5 設成觸發鍵的左 Shift）可以從錄製框旁的清單直接選；錄製框旁固定提示「按了沒有反應，可能是作業系統保留的鍵」。
   - （2026-12-15 Windows 實作時補充，`core/te-core/src/keymap.rs` 的 `Recorder`：清單只有單按 Shift 與左右 Shift、Ctrl，只給全域的動作；其他錄不到的組合多半是系統保留鍵，可以寫在設定檔。固定提示放在按鍵頁上方，不在每一列旁邊。單按 Alt、Windows 鍵與數字鍵盤的字元沒有對應的寫法，錄到時顯示「這個鍵不能用」。）
   - （2026-12-22 維護者決定：「單按 Shift」左右都算，只有一邊改給別的動作時，原來的動作留下另一邊，`KeyTrigger::without`。之前會整個拿走，詢問時也沒有說明。）

4. **錄製框不是文字輸入框**，按鍵也不經過 te.ime：
   - 不用 Win32 `EDIT`、`NSTextField`／`TextField`、`GtkEntry`，所以 te.ime 不會在錄製框裡組字。
   - 錄到的按鍵用各平台打字時同一套轉換（Windows `keymap.rs`、macOS `KeyMapper.swift`、Linux 抽出 IBus `engine.c` 的 keyval 轉換給設定程式共用），轉成 `TeKeyEvent` 交給核心，錄到的鍵和打字時收到的一致。
   - **Windows**（`te-settings.exe`，獨立行程）：錄製框是自訂的子視窗類別，回應 `WM_GETDLGCODE` 要所有按鍵；錄製時訊息迴圈不經過 `IsDialogMessageW` 與 `TranslateMessage`（否則 Tab、Enter、Esc、方向鍵與 Alt＋助記鍵會先被對話框處理），`WM_SYSKEYDOWN`／`WM_SYSKEYUP` 也自己處理，Alt 組合與 F10 不會打開系統選單。設定程式以 `#[path]` 共用 DLL 的 `keymap.rs`（照現在共用 `acl.rs` 的方式）。錄製框不是文字欄位時 te.ime 只追蹤 Shift，但錄「單按 Shift」時 te.ime 可能同時切換中英；實作時先實機確認，會切換的話再決定由設定程式暫時停用這個執行緒的文字服務，或讓 DLL 辨認錄製中的視窗。（2026-12-15 實作時補充，`frontends/windows/settings/src/record.rs`：錄製框以 `ImmAssociateContextEx` 拿掉輸入內容；單按 Shift 時 te.ime 是否仍切換中英，還要實機確認。）
   - **macOS**（設定視窗和輸入法同一個行程）：錄製框是包在 `NSViewRepresentable` 裡的自訂 `NSView`（可以成為 first responder，不實作 `NSTextInputClient`）。錄製時以 `NSEvent.addLocalMonitorForEvents` 取得 `keyDown`、`keyUp`、`flagsChanged`，錄完、失去焦點或關閉視窗就移除；同時設一個「錄製中」的旗標，`InputController` 收到按鍵時看到旗標就不處理。設定視窗沒有強制 US 配置，字元鍵以鍵碼對照 US 配置取得，不看 `event.characters`。
   - **Linux**（GTK 4，獨立行程）：錄製框是可取得焦點的按鈕，掛 `GtkEventControllerKey` 並設成 capture 階段，在 Tab、Enter、助記鍵之前拿到按鍵；不建立 `GtkIMContext`，按鍵不會交給輸入法。Fcitx5 的觸發鍵、compositor 攔走的鍵錄不到，用決策 3 的清單。

5. **設定問題的顯示**：開啟或重讀設定時，核心回報的問題（ADR-0035 決策 8）在視窗頂端以提示列顯示「設定檔有 N 處沒有使用」，可以展開看行號、設定名稱與原因，並有「用文字編輯器打開設定檔」。（2026-12-15 Windows 實作時補充：提示列的「查看」以訊息框列出前 15 處，再問要不要打開設定檔。）

6. **重設**：每一列的「還原」、按鍵頁的「只重設按鍵」、一般頁的「全部重設…」（先確認，說明 `settings.ini.bak` 備份與詞庫不受影響）；都呼叫核心（ADR-0035 決策 8）。

7. **匯出與匯入**
   - 匯出：核心產生完整的設定文字（第一行是 `# te.ime settings 1`），可以選「只匯出按鍵與標點」或「全部」；預設不含 `disabled_plugins`（外掛依裝置安裝）。不含詞庫與記住的詞。
   - 匯入：核心先檢查（大小上限、每一行能不能用、按鍵衝突、跨平台的按鍵差異，例如 macOS 的 `super` 在 Windows 是 Windows 鍵），設定視窗顯示摘要（會改幾項、略過幾行、有哪些警告），確認後在 `settings.lock` 內先把原檔複製成 `settings.ini.bak` 再取代。Windows 照舊替新檔加上 app container 的讀取權限。
   - 檔案的選擇用各平台原生的對話框（Windows `IFileOpenDialog`／`IFileSaveDialog`、macOS `NSOpenPanel`／`NSSavePanel`、GTK 4.10 的 `GtkFileDialog`）。
   - （2026-12-15 實作時補充，`core/te-core/src/settings/transfer.rs`）：
     - 第二、三行是 `# platform: <平台>` 與 `# sections: <部分>`。匯出寫出所選部分的每一個設定，預設值也寫；按鍵只寫使用者自己設的動作，所以匯入含 `keys` 的檔案時，檔案沒寫的動作回到風格的鍵。
     - 匯入不是整份取代：在鎖內備份後，只把有變的設定寫進目前的設定檔，其他行與註解保留（和 ADR-0034 決策 5 的存檔一樣）。
     - 跨平台的提醒只在匯入的按鍵有 `super` 時出現；其他差異由匯入後新出現的檢查結果列出。
     - Windows 匯出的是視窗裡目前的設定，包括還沒套用的改動；匯入會捨棄還沒套用的改動，所以先確認。

8. **分期與驗證**
   - 第二期（Windows）：分頁、按鍵列、錄製、問題提示列、重設、匯出匯入。核心的檢查與轉換以單元測試涵蓋；Windows 實機驗證：te.ime 開著智慧模式時錄製組合鍵、F 鍵、Alt 組合、Esc、單按左右 Shift 與 Ctrl，匯出後匯入，故意寫錯設定檔看提示列。
   - 第三期（macOS、Linux）：同樣的介面與錄製。macOS 以 CI 的建置與 `swift test` 驗證、Mac 上實機操作；Linux 以容器建置、ctest 與 Xvfb 截圖驗證、桌面實機在 Ubuntu 上做。做不到的在 ISSUE-0002、ISSUE-0008、ISSUE-0015 標「未驗證」。
   - 第三期完成前，macOS 與 Linux 的設定視窗照舊用清單與設定檔；第二期先把它們改成分頁，按鍵頁先顯示核心給的標籤與「用文字編輯器打開設定檔」。
   - （2026-12-15 macOS、Linux 第二期實作時補充：按鍵頁也列出每個動作的檢查結果，並加上決策 5 的提示列、決策 6 的「只重設按鍵…」與「全部重設…」，因為這些只是呼叫核心、不需要錄製；每一列的「還原」、錄製與匯出匯入留在第三期。寫了 `key.global.*` 時，兩個視窗還不會把被取代的選單變成不能選。GTK 的「查看…」和 Windows 一樣列出前 15 處；macOS 以 alert 列出。）
   - （2026-12-22 macOS 第三期實作時補充，`KeyRecorder.swift`：加入與移除按鍵的判斷從 Windows 的 `choices.rs` 移到核心的 `keyedit.rs`，兩個平台共用。「錄製中」不是另外存的旗標，而是由事件監聽還在、設定視窗是 key window、app 在作用中推算，避免旗標沒清掉時所有應用程式都打不了字。單獨按 Fn 不算按鍵，錄 Fn＋↑ 時才不會先顯示「不能用這個鍵」。錄製框和「取消」在同一個 view，按這個 view 以外的地方就停止。匯出匯入見下面的補充。同日安裝後以模擬鍵盤確認：錄製時不會組字，也不會切換中英。）
   - （2026-12-22 Linux 第三期實作時補充，`key_rows.c`：按鍵在設定視窗的 capture 階段先收下，錄製框是按鈕，不是文字欄位，輸入法不會組字。按鍵轉換和 IBus、Fcitx5 前端共用（`frontends/linux/keys/`），錄到的鍵和打字時一致。只攔送到視窗的鍵，不用 `gdk_toplevel_inhibit_system_shortcuts` 擋下桌面的快捷鍵：那些鍵打字時也到不了 te.ime。匯出匯入見下面的補充。在容器的虛擬螢幕（X11）與真的 IBus、Fcitx5 下確認，桌面實機未驗證。）
   - （同日補充，按住的鍵：Windows 錄製時按住 Enter，自動重複會按到接著出現的訊息框或視窗按鈕，把設定視窗關掉；macOS 按住 Return 時，自動重複會按下詢問的「加入」，等於替使用者同意。三個平台都改成錄到的鍵等放開才加入或詢問，錄製前就按著的鍵到放開前都不算；等待時失去鍵盤焦點就當成放開。）
   - （2026-12-22 macOS 匯出匯入實作時補充，`SettingsFilePanels.swift`：匯出的部分（`export_sections`）與匯入前詢問的文字（`import_question`、`ImportPreview::summary`）從 Windows 的設定程式移到核心，兩個平台共用。匯出的內容與「含外掛開關」放在 `NSSavePanel` 的 accessory view，不另開對話框。檔案面板以 sheet 開啟，不用 `runModal()`：設定視窗在輸入法的行程裡，使用者可能正用 te.ime 打檔名，不能停在巢狀的 modal loop。匯入的是詢問當時讀到的內容，之後檔案再變也不影響；macOS 改了就存，不需要「捨棄沒套用的改動」。Linux 見下一則。）
   - （2026-12-22 Linux 匯出匯入實作時補充，`transfer.c`：`GtkFileDialog` 不能加選項，所以先開「匯出設定」視窗選內容，再選位置。匯入前的詢問用自己的視窗，內容可以捲動、需要捲動時一直顯示捲軸，不用 `GtkAlertDialog`：摘要最多約 40 行，GTK 4.14 的 `GtkAlertDialog` 會高到 921 px，按鈕落在 800 px 高的螢幕外。視窗每次變成作用中就換掉編輯器，所以檢查過檔案的編輯器跟著詢問視窗另外留著。改了就存，也不需要「捨棄沒套用的改動」。在容器的虛擬螢幕（X11）確認，桌面實機未驗證。）

9. **版面、變灰與鍵盤操作**（2026-12-23 補充，三個平台）
   - **沒有作用的項目變灰**：判斷在核心（`Settings::applies`、C ABI `te_settings_editor_applies`），三個視窗不各寫一份，取代決策 2 原本只處理「單按 Shift」與標點切換鍵的做法。變灰時保留原本的值。隨機的設定與按鍵對照引擎，確認變灰的設定改了也不影響打字（`core/te-data/tests/applies.rs`）。
   - **「還原」只在改過的動作顯示**，位置留著，其他按鈕不會移動。沒改過時按了也沒有作用，幾十列的「還原」只會讓改過的那幾列難找。（2026-12-25 起，macOS 的「還原」在「錄製」左邊，位置一樣留著。）
   - **自訂詞檔**：「詞庫與英文」分頁可以開啟兩個自訂詞檔，沒有時先建立只有寫法說明的檔案；沒讀到的行只列行號，不顯示內容。不在視窗裡做詞的編輯器。
   - **「設定說明」**開啟 `docs/settings.md` 的網頁（Windows 另有 F1，macOS 是「?」），因為視窗只放標籤。
   - **Windows 的對話框**：應用程式清單、外掛目錄與同步共用 `modal.rs`（建立、訊息迴圈、字型、縮放、邊界）與 `controls.rs`；每個欄位有底線快速鍵與輔助使用名稱。在輸入框按 Enter 執行那一格的動作（加入、載入、檢查並安裝），不會關掉對話框。
   - **Windows 的焦點**：視窗切回來、關掉對話框，或原本的控制項變灰或隱藏時，焦點回到原來或最接近的控制項（`focus.rs`），不會落在視窗本身而讓鍵盤沒有反應。

## 考慮過的選項

- **維持單頁**：Windows 的單頁加上捲動已經很長，再加幾十個按鍵與英文選項就找不到東西。
- **錄製框用文字輸入框**：最容易做，但 te.ime 會在裡面組字，macOS 的設定視窗和輸入法在同一個行程，還會自己攔自己的按鍵。
- **只用清單（ADR-0034 的做法）**：不必處理各平台的按鍵攔截，但清單列不出所有組合，維護者要求能自行錄製。
- **三個平台一起完成才合併**：介面一致，但錄製的陷阱多半要實機才看得到，macOS、Linux 在 Windows 上無法實測，會累積大量未驗證的程式；先在 Windows 走完流程再照做比較穩。
- **跨平台的介面工具**（例如共用一個網頁或 Qt 介面）：三個視窗只寫一次，但要加大型依賴、不是原生外觀，違反 ADR-0002 的原生薄殼。

## 後果

- ADR-0034「考慮過的選項」裡「快捷鍵錄製元件」的結論改變；ADR-0023 決策 8、ADR-0029、ADR-0030 的視窗版面改成分頁（設定的讀寫照舊經 `te_settings_editor_*`）。
- 三個平台的錄製各有平台專屬的程式（Windows 訊息迴圈、macOS 事件監聽與同行程旗標、GTK capture 階段），但判斷都在核心；顯示標籤也改由核心產生，三個視窗不再各自維護。
- Windows 設定程式要初始化 COM 才能用原生檔案對話框；GTK 的 `GtkFileDialog` 需要 4.10，符合目前的最低版本。
- 未驗證、要實機確認的：Windows 錄單按 Shift 時 te.ime 是否同時切換中英、macOS 的事件監聽與旗標、Wayland 上哪些鍵錄不到、三個平台的分頁版面與無障礙（鍵盤操作、螢幕報讀）。
