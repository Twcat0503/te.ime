# ISSUE-0031: 從輸入法選單操作時內部出錯，組字區的殘字不會消失

- 狀態：處理中
- 範圍：infra
- 嚴重度：低
- 建立：2026-12-24
- 解決：—

## 現象

組字中從輸入法選單切換中英、全形標點、Code 模式，或設定這個應用程式的 Code 模式時，如果核心剛好出錯，組字已經丟掉（[ADR-0053](../adr/0053-crash-policy.md) 決策 2），畫面卻沒有重畫：組字區與候選窗留著舊的內容，下一次按鍵才會消失。Windows 只有「設定這個應用程式的 Code 模式／遊戲模式」兩項會這樣，而且按 Enter 或換焦點會把殘字留成文字；這兩項已在 2026-12-24 修正。

修正之前，Windows 的這兩項不必出錯也會這樣：上次取得焦點之後，`zhuyin_layout` 被別的程式（例如 `te-sync`）改過，組字中再選這兩項，引擎會清掉組字，畫面卻沒有更新；下一個按鍵會讓那段文字消失，或變成殘字。改過的是 `chinese_punctuation` 時，打出的標點寬度會和選單的打勾不同；改過的是使用者的詞（自訂詞、記住的詞、資料包或停用的外掛）時，組字區顯示的字沒有變，按 Enter 卻送出新的詞。

這些函式很短，實際出錯的機會很低，沒有使用者遇過。隨機測試在組字中套用設定 269,038 次，沒有一次 panic。

## 重現／驗證方式

在測試用的 C ABI 裡，讓 `te_engine_set_punctuation` 或 `te_engine_set_mode` 固定出錯一次，組字中從選單呼叫：

- macOS：直接呼叫 `InputController` 的 `togglePunctuation`，「你」與候選窗都留著，按 Option 之後才消失（**已重現**，2026-12-24，測試程式）。
- Fcitx5：從模式選單切換，「你」留著，下一個按鍵才取代它（**已重現**，2026-12-24，容器的虛擬螢幕）。
- IBus：模式選單的測試沒有結論，測試的做法本身就會送出組字。
- Windows：組字中執行 `PinCodeApp` 或 `PinGameApp`，在套用設定那一步注入 panic（**已重現**，2026-12-24，沒有安裝的 DLL、隱藏的桌面、`TextBox` 與 `RichEdit`）。
  - x64 52 次、x86 6 次，組字區每次都還在；原本開著的候選窗或讀音提示框 32 次也都還在。
  - 放著不動不會消失，打字母會蓋掉它，Enter 或換焦點會把它留成文字；設定 Code 模式後按 Esc 會切到英文。
  - 不注入錯誤，改成先由別的程式改掉 `zhuyin_layout`，x64 與 x86 也都留下殘字（**已重現**，同樣的環境）。
  - 前提是點選單時焦點沒有離開應用程式。真的從 Windows 11 工作列點選時是不是這樣，**未驗證**；如果焦點會先離開，組字在指令執行前就變成一般文字，不會有殘字。

## 分析

放開按鍵與點候選字的路徑會檢查「組字區顯示著，核心卻沒有組字」再重畫，選單的路徑沒有：

- macOS：`InputController.swift` 的 `togglePunctuation`、`toggleCodeMode`、`pinCodeApp*`。
- Fcitx5：`teime.cpp` 的 `toggleMode`、`togglePunctuation`、`toggleCodeMode`、`pinCodeApp`。
- IBus：`engine.c` 的 `te_ibus_engine_property_activate`。
- Windows：`tip.rs` 的 `run_command`。
  - 設定這個應用程式的 Code 模式或遊戲模式（`PinCodeApp`、`PinGameApp`）時，套用設定那一步經過 `on_engine`，出錯時會重設引擎但不會重畫。
  - 切換中英、標點、Code 模式與遊戲模式直接呼叫引擎，不經 `on_engine`。它們只指定引擎的欄位，實際上不會 panic；就算出錯，引擎的組字還在，和畫面一致，不會有殘字。

`zhuyin_layout` 改過的情況，macOS、IBus 與 Fcitx5 應該也會留下殘字：`te_engine_pin_code_app` 同樣會重新套用設定，但沒有更新 `te_engine_preedit` 等函式回傳的內容，仍是舊的組字；IBus 與 Fcitx5 之後只更新模式與選單，macOS 只更新開著的設定視窗，都沒有重畫組字（**未驗證**）。

除了上面標「已重現」的項目，都只是讀程式的推論。

做法：

- macOS、IBus、Fcitx5：在這些動作之後套用同樣的檢查，`te_engine_pin_code_app` 回傳 false 時也要檢查（出錯時就是回傳 false）。這只處理出錯的情況；`zhuyin_layout` 改過的情況，還要讓 C ABI 在套用設定後更新 `te_engine_preedit` 等函式回傳的內容，否則檢查不會成立，重畫也是畫出舊的組字。不能直接刪掉 `te_engine_pin_code_app` 裡的套用設定，因為它也負責套用 Code 模式。
- Windows（已修正）：這兩項存下規則後，不再重新套用設定，所以不必補重畫，也不會走到出錯的那一步。`Engine::apply_settings` 不讀應用程式規則，規則由 `follow_app_rule` 生效，其他設定照舊在下次取得焦點時套用。選單的動作也只重讀設定檔（`settings::without_words`），使用者的詞等下次取得焦點再讀。C ABI 的 `te_engine_pin_code_app` 原本就只重讀設定檔，照程式看沒有這個問題（**未驗證**）。

## 處理紀錄

- 2026-12-24：驗證 ADR-0053 出錯後的畫面時發現。
- 2026-12-24（Windows 端回報）：在 Windows 重現，並找到不必出錯也會留下殘字的情況。維護者同意修 Windows；macOS、IBus、Fcitx5 與 C ABI 要不要修還沒決定。
- 2026-12-24（Windows 的修正）：照上面的做法改在 `tip.rs`。
  - **已驗證**（隔離的桌面、沒有安裝的 DLL、x64 與 x86、`TextBox` 與 `RichEdit`，和修正前的程式比較）：組字中 `zhuyin_layout` 被改過，再從彈出的選單或系統的選單回呼（`OnMenuSelect`）選這兩項，組字還在，按 ↓ 打得開候選窗，Enter 送出「你好」；修正前 `TextBox` 丟掉那段文字，`RichEdit` 留下殘字。新的注音鍵盤在下次取得焦點後生效。`chinese_punctuation` 被改過時，標點的寬度和選單的打勾一致。設定沒有變時，結果和修正前相同。
  - 另有單元測試 `a_rule_from_the_menu_keeps_the_composition`。
  - **未驗證**：安裝後真的從工作列點選、實體鍵盤。
- 2026-12-25（Windows，程式審查後補上）：上一項的修正還會在組字中重讀使用者的詞，改成只重讀設定檔。
  - **已驗證**（同樣的隔離桌面，x64 與 x86、`TextBox` 與 `RichEdit`）：組字「你好」時加入自訂詞「妳好」，再選「在「X」一律開啟 Code 模式」。修正前與 2026-12-24 的版本顯示「你好」、按 Enter 送出「妳好」；現在送出「你好」，下次取得焦點後才打出「妳好」。選單的 5 種案例重跑，結果和 2026-12-24 的版本相同。
  - 單元測試改成執行真正的選單動作（`run_command`），設定用暫存資料夾。把修正拿掉或把錯誤放回去的 7 種寫法，測試都會失敗；2026-12-24 的測試抓不到其中的「在 `run_command` 重新套用設定」。
