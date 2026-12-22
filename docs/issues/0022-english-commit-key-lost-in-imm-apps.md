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
  - **未驗證**：Minecraft 的聊天；靠 Space 鍵觸發的功能（例如 Word 的自動更正、自動清單）在英文後面是否還會觸發，因為應用程式現在收到的是一段文字，不是 Space 鍵；IBus、Fcitx5 實機。
- 2026-12-22（組字中的快捷鍵）：維護者要求接著修。改在 Windows 前端，新增 `replay.rs`：IMM32 應用程式裡，組字送出後要交還的鍵由前端以 `PostMessage` 補送給有焦點的視窗，排在送出的文字後面；其他應用程式照舊。Ctrl 等快捷鍵與 Code 模式的括號走同一條路徑，一起修好。核心與 C ABI 沒有改，沒有新增依賴。
  - 訊息順序（**已驗證**，以原生視窗與 WinForms 文字框量測）：IMM32 應用程式先收到按鍵，送出的文字之後才以訊息送達。所以在 `OnTestKeyDown` 就送出、把原本的鍵交還的做法不能用：文字框原本有 `XY`、組字是「你好」時按 Ctrl+A，會先全選 `XY`，接著被「你好」蓋掉。補送的鍵經過前端自己的隱藏視窗轉兩次再送出，排在文字後面；Ctrl、Shift 的放開是輸入訊息，要等這些訊息處理完，所以補送時仍算按著。
  - 判斷 IMM32：上下文的靜態旗標只有 `TF_SS_TRANSITORY`。WPF 是 `TS_SS_REGIONS`；Chromium 的原始碼另外有 `TS_SS_NOHIDDENTEXT`，Firefox 只有後者。`ImmGetVirtualKey` 在 `OnKeyDown` 裡還沒有答案，不能用。判斷錯也不會按兩次，因為前端會回報已處理。
  - SDL 的視窗（類別 `SDL_app`）不補送，理由是 SDL 不看 `VK_PROCESSKEY`、補送會貼上兩次。這個判斷是錯的，見下一則。
  - 建置後以測試程式自己的 manifest 載入開發版 DLL 實測，沒有安裝（**已驗證**）：WinForms 文字框 x64 與 x86，以及自己處理訊息的原生視窗 x64，「你好」與 `hello` 組字中按 Ctrl+A、Ctrl+Home、Ctrl+Shift+K、Ctrl+Backspace，快捷鍵都在文字之後到、只到一次；整串按鍵一次送出、按完馬上接著打字、按住重複也正確。以 `idea64.exe` 的檔名開啟 Code 模式，`foo(a)`、`a[0]` 都正確。WPF（TSF）與 `SDL_app` 類別的視窗沒有補送。Alt 組合鍵不經過輸入法，照 ADR-0003 保留組字。
  - fmt、clippy、`cargo test --workspace`（489 個）、`build.ps1`、Linux 容器的完整驗證通過（**已驗證**）。
  - 維護者同意安裝後，以安裝的 DLL 實測（**已驗證**）：記事本、Edge 的文字欄位與開啟 TSF 的 RichEdit 各 7 個案例（組字中按 Ctrl+A、Ctrl+Home、Ctrl+Backspace，按完馬上接著打字，結尾的空白與 `=`），WinForms 文字框、原生視窗與 WPF 重跑一次，都正確。
- 2026-12-22（SDL、GLFW、Java 與 Word）：維護者要求測 Word 的自動更正並繼續處理。
  - 更正 SDL 的判斷：以遊戲附的 SDL 3.4.14（LWJGL 3.4.3）開視窗實測，`4067d37` 在組字中按 Ctrl+A、Ctrl+V 等 10 個案例都沒有作用。原始碼核對：SDL 3（3.2.0 到 3.4.22）與 SDL 2 從 2.0.22 起，輸入法處理訊息時就丟掉 `VK_PROCESSKEY`。拿掉 `SDL_app` 的排除後，同樣的 14 個案例都正確，貼上只作用一次，也包括從 `/` 打開的 `tp 100 64 100` 與 `gamemode` 打到一半按 Ctrl+A（**已驗證**，以 manifest 載入建置的 DLL）。
  - 剩下的限制：SDL 2 的 2.0.20 以前沒有這個檢查，會直接讀掃描碼，補送會讓組字中的快捷鍵作用兩次（由原始碼推論，**未驗證**）。
  - 遊戲附的 GLFW（LWJGL 3.3.1，Minecraft 1.20.1 用的）：安裝的 `4067d37` 與這次的建置各 11 個案例都正確，含 Ctrl+V（測試視窗只插入固定文字，沒有碰剪貼簿）（**已驗證**）。
  - Java 的 `JTextArea`（Java 21 用安裝的版本，Java 17 用這次的建置）各 7 個案例都正確；檔名取成 `idea64.exe` 開啟 Code 模式，`foo(a)`、`a[0]` 與 `foo` 加 Ctrl+A 都正確（**已驗證**）。
  - Word 16.0（**已驗證**，安裝的 `4067d37`）：`teh`、`adn` 自動更正、`www.example.com` 變成連結、句首大寫、`a.` 加空白變成自動清單，空白和文字一起送出時都照樣觸發，結果和先按 Enter 送出、再單獨按 Space 相同。句首大寫在同一份文件反覆清空時結果不固定，改成每次開新文件後，兩種送法各 3 次都一樣。
  - fmt、clippy、`cargo test --workspace`（489 個）、`build.ps1`、Linux 容器的完整驗證通過（**已驗證**）。
  - 維護者同意安裝後（四個檔案和建置的 SHA-256 相同），以安裝的 DLL 再測一次：SDL 14 個、GLFW 11 個、Java 21 的 `JTextArea` 7 個、Code 模式 3 個案例與 WinForms 文字框都正確（**已驗證**）。
  - **未驗證**：真的 Minecraft 與 IntelliJ；IBus、Fcitx5 實機。
