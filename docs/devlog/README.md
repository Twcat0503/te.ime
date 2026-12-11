# 開發日誌（Devlog）

每個工作日一個檔案，記錄做了什麼、**怎麼驗證的**、發現什麼、下一步。給下一次接手的人（包括未來的自己與 AI 代理）快速恢復脈絡。

- 新增：`uv run scripts/logtool.py new devlog`（同一天重複執行會回傳既有檔案）
- 「驗證狀態」只能填：已驗證、未驗證、失敗、不適用。只寫了沒跑過的一律是「未驗證」
- 「範圍」欄使用 scope：core、dict、macos、ibus、fcitx5、infra、docs
- 對外可見的變更另外寫進根目錄 `CHANGELOG.md`；不易回頭的決定另開 ADR；問題另開 issue
- 下表由 `logtool.py index` 自動產生，請勿手改

<!-- logtool:index:start -->
| 日期 | 摘要 |
| --- | --- |
| [2026-12-11](2026-12-11.md) | 依維護者要求確認進度、相關功能與未來規劃。工作樹仍是 12-10 第九到十二段（授權檢查、設定）沒有 commit 的狀態，`cargo test --workspace` 與 `logtool check` 通過。維護者提出未來方向：本體維持基礎，額外功能讓使用者自行選擇外掛安裝，例如跨裝置同步外掛同步設定與記憶詞典；並要求確認記憶詞典的現況。以暫存程式實測：te.ime 沒有任何記憶功能。維護者決定使用者詞庫放在本體、預設開啟；外掛只有資料包與獨立程式；同步走使用者自建的 hub（參考 Token Monitor）與使用者自己的雲端；規劃完開始做使用者詞庫。寫了 ADR-0024（擴充架構與同步方向）與 ADR-0025（使用者詞庫與自動學習），先加 golden 測試再做核心的 `UserDictionary`。維護者接著決定 ADR-0025 決策 8 用 A（每個行程各寫一份紀錄、讀的時候合併；Store app 只留在記憶體），於是做了存檔、`learning` 設定、C ABI 自動掛上、Windows DLL 與設定程式的勾選框；用多個真正的行程同時寫入的測試抓到鎖的設計會掉詞，改成讀取不拿鎖、寫入最多等 100 ms。測試、clippy、`build.ps1`、容器驗證通過；四個平台都還沒有安裝實機打字。之後依維護者要求確認 Mac 版的記憶與選字（程式碼已接上，實機未打）、補上 Mac 的設定視窗（ADR-0029，Swift 在這台不能編譯，未驗證），並修正容器裡 te-sync 測試偶發失敗的核心排序問題 |
| [2026-12-10](2026-12-10.md) | 依維護者要求檢查進度並繼續推進。工作樹只有 12-09 第六段的 devlog 沒 commit，`main` 與 `origin/main` 同步。12-09 下一步的第一項（Docker Desktop 無法啟動容器）今天已恢復，原因沒查。其餘下一步都要實機，所以改做不需要實機的 macOS 前端：補上讀音提示框、候選窗（可滑鼠點選）、組字游標、模式切換通知。之前 macOS 按 ↓ 會打開看不見的候選清單，ADR-0014 要求實機測試前先補齊，補完後維護者的 Mac 才能跑 ISSUE-0008 的檢查清單。面板位置的計算抽成不依賴 AppKit 的 `HintLayout`，測試在 Linux 的 Swift 容器跑過；AppKit 與 IMK 的程式還沒在 macOS 上編譯 |
| [2026-12-09](2026-12-09.md) | 依維護者要求確認目前狀態與中文標點的打法。工作樹乾淨，`main` 比 `origin/main` 多 9 個 commit（`7d672ad` 之後的 ISSUE-0012 第二版、ADR-0017～0019 的核心與紀錄、SCOWL 詞表），都還沒 push，CI 沒有跑過。Docker Desktop 已恢復，補跑 12-08 第十一段沒跑成的 `docker compose run --rm linux`，通過。中文標點：智慧模式沒有任何按鍵能打出中文標點，Shift+符號是半形，開 [ISSUE-0014](../issues/0014-chinese-punctuation.md) 請維護者決定，華碩與微軟注音的實測項目加在 ISSUE-0003 第 10 項。沒有改程式 |
| [2026-12-08](2026-12-08.md) | 依維護者要求在 CI 加上 bench job，並發佈第一個測試版 v0.1.0-beta.1（三個平台都附安裝檔，直接公開為 pre-release；Windows 用 zip 加一鍵安裝）。新增 release workflow、Windows zip、兩個 `.deb`、macOS `.pkg` 的打包腳本（[ADR-0016](../adr/0016-beta-release-packaging.md)）；版本號改為只寫在 `Cargo.toml`。發佈前檢查敏感資料 |
| [2026-12-07](2026-12-07.md) | 依維護者要求重新安裝 Windows 前端（含 12-06 第十二段的候選窗滑鼠點選與授權檔），由 AI agent 以電腦操作工具在記事本跑 [ISSUE-0010](../issues/0010-windows-frontend-hands-on.md) 的檢查清單。前兩輪失效的單按 Shift、工作列左鍵、圖示留存這次都正常；注音組字、詞庫轉換、候選窗（鍵盤與滑鼠）、組字游標、失焦送出也正常。找到一個新問題：Ctrl+N 開新分頁後第一次單按 Shift 不切換（[ISSUE-0011](../issues/0011-shift-tap-lost-after-ctrl-n.md)）。右鍵選單、輸入法關閉、32 位元 app、第二個 app、縮放與高對比未測；程式沒有改動 |
| [2026-12-06](2026-12-06.md) | 維護者第二輪實機回報（Windows 11、記事本）單按 Shift、工作列按鈕左鍵、右鍵選單、圖示都仍然失效，也沒有收集到 debug log；依程式碼與文件閱讀找出可能原因並修正（輸入法關閉時的行為、放開事件、工作列按鈕的焦點同步、多個 sink、右鍵選單擁有者）；profile 圖示改為建置時內嵌；`install.ps1` 列出仍載入舊 DLL 的 app。建置、lint、單元測試與 Linux 容器驗證通過；原因與修正都還沒有在實機確認；推薦 M2 詞庫來源（[研究 11](../research/11-dictionary-sources.md)、[ADR-0010](../adr/0010-m2-dictionary-sources.md) 提議中）；維護者要求的重新安裝第一次因 UAC 視窗被取消而沒有執行。 |
| [2026-12-05](2026-12-05.md) | Docker 恢復，補完 ISSUE-0005 變更的容器驗證；維護者決定加入 Windows 版，完成 TSF 前端骨架（ADR-0008、研究 09、ISSUE-0010），建置、單元測試與 regsvr32 註冊在本機通過；維護者實機測試失敗，對照開源輸入法整理原因與基礎功能清單（研究 10）；依維護者決定先補 Windows 前端的顯示與互動元件 |
| [2026-12-04](2026-12-04.md) | 補完 CapsLock 更正的驗證：重新產生 `te_ime.h`，容器完整驗證通過；以 API 確認 GitHub 社群檔案；ISSUE-0005 失焦規格：golden 測試、`flush` 取消單按 Shift、研究 08、Fcitx5 切換輸入法時送出組字（容器驗證待 Docker 恢復） |
| [2026-12-03](2026-12-03.md) | 專案初始化：研究 01–06、需求與里程碑、Rust 核心與三平台前端骨架、Docker／CI、紀錄機制；依維護者確認的華碩規格重寫核心（模式、Shift、CapsLock、原始按鍵＋讀音提示）；檢查 macOS 鍵位與快捷鍵；授權定為 Apache-2.0；Shift 門檻與 CapsLock 大小寫；開發準則與本機筆記分離；第一次 commit、push，CI 全部通過（M0 完成）；社群文件與 GitHub repo 設定；CapsLock 更正為只鎖定大寫、照樣組注音 |
<!-- logtool:index:end -->
