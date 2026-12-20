# ISSUE-0022: 英文組字送出後交還的鍵，在 IMM32 應用程式裡不見

- 狀態：未處理
- 範圍：windows
- 嚴重度：中
- 建立：2026-12-20
- 解決：—

## 現象

`english_in_english_mode = on` 時，英文模式組字中按數字、空白或標點，那個鍵不見了：

- `su3cl3` 打出 `sucl`。
- 遊戲模式按 `/` 打開的英文聊天裡，`tp 100 64 100` 打出 `tp100 64 100`（`tp` 後面的空白不見，後面沒有組字的空白都在）。

2026-12-20 在 ADR-0048 的替身程式（WinForms 的 `TextBox`，不支援 TSF，經 Windows 的 IMM32 相容層）看到，維護者的設定另外開了 `english_popup_auto`。Minecraft 的聊天（GLFW、SDL3）也是 IMM32 應用程式，所以開了 `english_in_english_mode` 的人，在遊戲模式打指令時也會少字（推論，遊戲內未驗證）。預設的 `english_in_english_mode = off` 不組字，不受影響。

## 重現／驗證方式

1. `settings.ini` 寫 `english_in_english_mode = on`，切到英文模式。
2. 在 IMM32 應用程式（WinForms 的文字框、Minecraft 的聊天）打 `su3cl3`、`tp 100`。
3. 對照：記事本（支援 TSF）打同樣的鍵。

預期：`su3cl3`、`tp 100`。

## 分析

- 核心照 ADR-0038 的設計，英文模式組字中按下字母以外的鍵時，先送出組字，再把那個鍵交還給應用程式（`golden_english_in_english_mode` 的 `hel!` → `hel!`，`process_key` 回報沒有處理）。核心單獨測試時沒有少字：`su3cl3` → `su3cl3`，`tp 100 64 100` → `tp 100 64 100`。
- Windows 前端在 `OnTestKeyDown` 問 `wants_key`，組字中的鍵一律回答要；到了 `OnKeyDown` 才送出組字並回報沒有處理。推論：IMM32 相容層在測試階段聽到「要」，就已經把那個鍵換成 `VK_PROCESSKEY`，之後回報沒有處理也不會把原本的鍵還給應用程式，所以鍵不見了。te.ime 的紀錄在那個數字上是 `flush units=0`（送出組字），之後沒有任何字送進文字框。
- 同樣是「先送出、再交還」的還有組字中的 Ctrl+C 等快捷鍵（ISSUE-0010 的「組字中的常見快捷鍵」），在 IMM32 應用程式是否也會不見未驗證。
- 修法的方向（未決定）：
  1. 核心在字母以外的可見字元結束英文組字時，把那個字元接在送出的文字後面、回報已處理，不交還。各平台看到的結果相同，不必區分應用程式；只對可見字元有用，快捷鍵仍要交還。
  2. Windows 前端在 `OnTestKeyDown` 先試算，會被交還的鍵回答不要，組字改由別的時機送出。TSF 不允許在測試階段改文件，送出的時機難以保證在那個鍵之前。

## 處理紀錄

- 2026-12-20：ADR-0048 的替身程式實測時發現（設定 `english_in_english_mode = on`、`english_popup_auto = on`）。以暫時的 golden 測試在核心重現不出來（跑完已還原），判斷是 Windows 前端與 IMM32 相容層之間的問題。記事本的對照、Ctrl+C 的情況都未驗證。
