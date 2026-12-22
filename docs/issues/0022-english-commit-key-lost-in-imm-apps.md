# ISSUE-0022: 英文組字送出後交還的鍵，在 IMM32 應用程式裡不見

- 狀態：處理中
- 範圍：windows, core
- 嚴重度：中
- 建立：2026-12-20
- 解決：—

## 現象

`english_in_english_mode = on` 時，英文模式組字中按數字、空白或標點，那個鍵不見了：

- `su3cl3` 打出 `sucl`。
- 遊戲模式按 `/` 打開的英文聊天裡，`tp 100 64 100` 打出 `tp100 64 100`（`tp` 後面的空白不見，後面沒有組字的空白都在）。

2026-12-20 在 ADR-0048 的替身程式（WinForms 的 `TextBox`，不支援 TSF，經 Windows 的 IMM32 相容層）看到，維護者的設定另外開了 `english_popup_auto`。Minecraft 的聊天（GLFW、SDL3）也是 IMM32 應用程式，所以開了 `english_in_english_mode` 的人，在遊戲模式打指令時也會少字（推論，遊戲內未驗證）。`english_in_english_mode = off` 時英文模式不組字，不受影響；但智慧注音打英文後按 Space（`hello` 加 Space）走同一條路徑，預設設定也會遇到，`hello world` 打出 `helloworld`；組字有中文時按 `=`、`\`、`` ` `` 也一樣，`你好=` 少掉 `=`（2026-12-22 更正，在 WinForms 文字框實測）。

## 重現／驗證方式

1. `settings.ini` 寫 `english_in_english_mode = on`，切到英文模式。
2. 在 IMM32 應用程式（WinForms 的文字框、Minecraft 的聊天）打 `su3cl3`、`tp 100`。
3. 對照：記事本（支援 TSF）打同樣的鍵。
4. 智慧注音、預設設定，在同樣的地方打 `hello world` 加 Space。

預期：`su3cl3`、`tp 100`、`hello world `。

## 分析

- 核心照 ADR-0038 的設計，英文模式組字中按下字母以外的鍵時，先送出組字，再把那個鍵交還給應用程式（`golden_english_in_english_mode` 的 `hel!` → `hel!`，`process_key` 回報沒有處理）。核心單獨測試時沒有少字：`su3cl3` → `su3cl3`，`tp 100 64 100` → `tp 100 64 100`。
- Windows 前端在 `OnTestKeyDown` 問 `wants_key`，組字中的鍵一律回答要；到了 `OnKeyDown` 才送出組字並回報沒有處理。推論：IMM32 相容層在測試階段聽到「要」，就已經把那個鍵換成 `VK_PROCESSKEY`，之後回報沒有處理也不會把原本的鍵還給應用程式，所以鍵不見了。te.ime 的紀錄在那個數字上是 `flush units=0`（送出組字），之後沒有任何字送進文字框。
- 同樣是「先送出、再交還」的還有組字中的 Ctrl+C 等快捷鍵（ISSUE-0010 的「組字中的常見快捷鍵」），在 IMM32 應用程式也會不見（2026-12-22 以 Ctrl+A 實測）。
- 修法的方向（2026-12-22 選 1）：
  1. 核心在字母以外的可見字元結束英文組字時，把那個字元接在送出的文字後面、回報已處理，不交還。各平台看到的結果相同，不必區分應用程式；只對可見字元有用，快捷鍵仍要交還。
  2. Windows 前端在 `OnTestKeyDown` 先試算，會被交還的鍵回答不要，組字改由別的時機送出。TSF 不允許在測試階段改文件，送出的時機難以保證在那個鍵之前。

## 處理紀錄

- 2026-12-20：ADR-0048 的替身程式實測時發現（設定 `english_in_english_mode = on`、`english_popup_auto = on`）。以暫時的 golden 測試在核心重現不出來（跑完已還原），判斷是 Windows 前端與 IMM32 相容層之間的問題。記事本的對照、Ctrl+C 的情況都未驗證。
- 2026-12-22：維護者選方向 1，之後同意把智慧注音的 `=`、`\`、`` ` `` 一起改。核心新增 `commit_with`：結束組字的可見字元接在送出的文字最後面、回報已處理；沒有組字時照舊交還。涵蓋英文模式的組字、只有英文的組字按 Space，以及組字有中文或未完成的讀音時按 `=`、`\`、`` ` ``（`chinese_punctuation = off` 時還有 `'`、`[`、`]`）。各平台打出的文字不變，C ABI 不變。
  - golden 測試 `golden_key_ending_a_composition_is_committed_with_it` 改核心前失敗、改後通過。第一版在沒有組字時會清掉前文紀錄（英文模式打 `win10` 再切智慧注音，後面的字被當成接在數字後面），加了測試後修正。Windows 的 fmt、clippy、`cargo test --workspace`（487 個）、`build.ps1` 與 Linux 容器的完整驗證通過（**已驗證**）。
  - Windows 實機（**已驗證**）：以 `SendInput` 逐鍵打進 WinForms 的 `TextBox`（IMM32）。舊版（`ae1382d`）12 個案例有 11 個少字，例如 `helloworld`、`sucl `、`tp100 64 100`、`/gamemodecreative`、`foobar = 1;`；安裝新版後 12 個都正確。記事本（TSF）打 12 個案例，也都正確。維護者的設定是 `english_in_english_mode = on`、`english_popup_auto = on`。
  - Mac 端的 session 以相同的兩個檔案驗證（**已驗證**，由 Mac 端回報）：真實詞庫隨機比對 60,000 組按鍵、英文模式切回智慧注音 87,552 組，修改前後的文字與組字區都相同；安裝後在實機打 31 個案例，都和預期相同。macOS 前端不用改。
  - 剩下的已知限制，原因相同：
    - 組字中的 Ctrl+C 等快捷鍵：不是文字，不能接在送出的文字後面。WinForms 的 `TextBox` 在組字中收不到第一次的 Ctrl+A（新舊版都一樣，**已驗證**）；要在 Windows 前端另外處理。
    - Code 模式的括號、中括號與 `//` 的第二個 `/`：刻意交還，讓 IDE 自己補成對的括號（[ADR-0042](../adr/0042-code-mode.md)）。在 IMM32 應用程式會不見是推論（**未驗證**）。
  - **未驗證**：Minecraft 的聊天；靠 Space 鍵觸發的功能（例如 Word 的自動更正、自動清單）在英文後面是否還會觸發，因為應用程式現在收到的是一段文字，不是 Space 鍵；IBus、Fcitx5 實機。
