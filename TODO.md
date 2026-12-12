# TODO

依[里程碑](docs/planning/roadmap.md)排列。勾選代表「已驗證」；寫了但沒驗證的不勾，並在括號註明。較大的項目開 issue 追蹤。

## M0 規劃與骨架

- [x] 研究 01–06（ASUS UX、Linux 框架、macOS、引擎與詞庫授權、工具鏈、macOS 鍵位與快捷鍵）
- [x] 需求規格、里程碑、ADR-0001～0006
- [x] Rust 核心骨架：注音組字、模式與單按 Shift、C ABI、log 橋接（Linux 容器內測試通過）
- [x] IBus、Fcitx5 前端骨架：容器內建置、安裝、煙霧測試通過
- [x] macOS 前端骨架編譯通過（CI macos-15；實機未驗證：[ISSUE-0002](docs/issues/0002-macos-frontend-unverified.md)）
- [x] Docker 開發容器、`scripts/linux-check.sh`
- [x] GitHub Actions CI 第一次執行（6 個 job 全部通過）
- [x] 紀錄機制與 `scripts/logtool.py`（`new`、`index`、`check`）
- [x] 專案授權 Apache-2.0（[ADR-0007](docs/adr/0007-project-license-apache-2.md)）
- [x] Windows 上以 GNU 工具鏈跑核心測試（[ISSUE-0007](docs/issues/0007-no-local-rust-toolchain.md)）
- [x] `.githooks/pre-commit`（以 `sh` 執行通過）
- [x] 開發準則 `CONTRIBUTING.md`、通用的 `AGENTS.md`；本機筆記改放不進 git 的 `AGENTS.local.md`
- [x] 第一次 commit 與 push（腳本以 100755 記錄）
- [x] 華碩式組字顯示（原始按鍵＋讀音提示）、CapsLock 只鎖定大寫且照樣組注音、快捷鍵交給 app（核心與 Linux 前端）
- [x] 模式全域共用（`te-capi`）、數字鍵盤只輸出數字（核心與 Linux 前端；macOS 已寫未驗證）
- [x] 研究 07：熱門輸入法行為對照（差異見 ADR-0003 對照表）
- [x] 決定研究 07 的待定項目（ADR-0003 對照表）
- [x] 單按 Shift 按住門檻、CapsLock 大小寫設定（核心與 Linux 前端；macOS 已寫未驗證）
- [x] 社群文件（行為準則、安全政策、issue／PR 範本）與 GitHub repo 設定（About、topics、`main` 保護、私下漏洞回報）

## M1 實機打字（Windows、Linux、macOS）

- [ ] Windows TSF 前端骨架：x64＋x86 建置、鍵位對應測試、`regsvr32` 註冊（[ADR-0008](docs/adr/0008-windows-tsf-frontend.md)；實機打字未驗證）
- [ ] Windows 實機打字與檢查清單（[ISSUE-0010](docs/issues/0010-windows-frontend-hands-on.md)），含 32 位元 app（2026-12-07 記事本：組字、轉換、候選窗、單按 Shift、工作列左鍵、失焦送出通過；右鍵選單、輸入法關閉、32 位元、第二個 app、縮放與高對比未測）
- [x] 記事本開新分頁時 te.ime 變成關閉（[ISSUE-0011](docs/issues/0011-shift-tap-lost-after-ctrl-n.md)；新執行緒啟動後鍵盤被關閉，改為第一次取得焦點時重新開啟，2026-12-07 記事本實機確認）
- [x] 組字中 Ctrl+A 後 Backspace 刪不掉選取的文字（[ISSUE-0012](docs/issues/0012-ctrl-a-backspace-in-composition.md)；Windows 在快捷鍵前先送出組字，2026-12-08 記事本實機確認）
- [ ] Windows 讀音提示框、模式指示（`GUID_LBI_INPUTMODE`）、組字底線、圖示、按鍵過濾、自動加入鍵盤清單、輸入法關閉時的切換（[ADR-0009](docs/adr/0009-windows-closed-keyboard.md)）（2026-12-05、12-06 實測失敗；12-07 記事本重測：讀音提示框、模式指示的左鍵與單按 Shift、中／英圖示通過；右鍵選單、輸入法關閉、按鍵過濾未測）
- [ ] Windows 設定裡的 profile 圖示（建置時內嵌的圖示資源，不用 `.rc`）（程式已完成；2026-12-07 工作列的鍵盤清單顯示內嵌圖示，設定畫面未看）
- [x] CI 的 Windows 前端 job 第一次執行（2026-12-06，run 47665499756，7 個 job 全部通過）
- [ ] 華碩實機確認：智慧判斷規則、候選窗細節（[ISSUE-0003](docs/issues/0003-asus-ux-hands-on-check.md)），可在 Windows 上與 te.ime 並排比對
- [ ] macOS 鍵位、快捷鍵與模式檢查清單，在 Apple Silicon Mac（台灣注音鍵盤）上執行（[ISSUE-0008](docs/issues/0008-macos-keys-shortcuts-mode.md)）
- [ ] 記錄 Apple 內建注音的全形標點按鍵，作為 Mac 規格
- [x] macOS 讀音提示框（自繪浮動視窗）（2026-12-10：`HintPanel`，同日改成原生樣式；版面計算的 28 個測試通過；維護者實機確認）
- [x] macOS 輸入方式的名稱與圖示（2026-12-10：「te.ime 注音」與「te」徽章，維護者確認選單列與系統設定）
  - [x] 輸入法選單裡 te.ime 自己的項目上方的標題（2026-12-12 維護者回報顯示「CFBundleName」；`InfoPlist.strings` 補上 `CFBundleName` 後，維護者截圖確認是「te.ime」）
  - [x] 「te」徽章和系統的輸入方式徽章一樣大（2026-12-12 維護者要求外框和原生的「A」同大小、字不動：改成 22×16 pt、圓角 5.1 pt，選單列實測和「A」同大小，輸入法選單（下拉）與系統設定維護者也看過）
- [x] macOS 組字中按 ⌘A 不會全選（2026-12-10 維護者回報；改成一按下 ⌘ 就送出組字，維護者實機確認）
- [x] macOS 提示框、候選窗、切換通知改成原生輸入法的樣式與動畫（維護者 2026-12-10 要求，只改 Mac 版；同日照 Apple 內建注音的截圖重做，維護者實機確認）
- [ ] 失焦、切換輸入法時的送出規則實機確認（[ISSUE-0005](docs/issues/0005-focus-out-commit-policy.md)；核心與 Linux 前端已在容器驗證）
- [x] 加入 cargo-deny（依賴授權）與 REUSE（逐檔 SPDX）檢查（[ADR-0022](docs/adr/0022-license-compliance-checks.md) 已接受；2026-12-10 加上 `REUSE.toml`、`LICENSES/`、`deny.toml` 與 CI 的兩個 job，本機 `reuse lint` 與 `cargo deny check` 通過；CI 的兩個 job 從 2026-12-11 起都通過）
- [ ] 單按 Shift 門檻與 Mac CapsLock 實機確認（[ISSUE-0009](docs/issues/0009-lone-shift-hold-threshold.md)、[ISSUE-0008](docs/issues/0008-macos-keys-shortcuts-mode.md)）
- [ ] Fcitx5 預設 Shift 熱鍵衝突（[ISSUE-0004](docs/issues/0004-fcitx5-shift-trigger-conflict.md)）
- [ ] 模式指示：macOS 選單列或游標旁提示、IBus 屬性、Fcitx5 subMode（IBus `InputMode` 屬性、Fcitx5 subMode 與狀態區按鈕已寫，容器建置通過，實機未驗證；macOS 2026-12-10 寫了切換時的「中／英」徽章（游標下方，照系統的輸入來源指示器），實機未驗證，選單列圖示未做）
- [ ] Ubuntu GNOME Wayland + IBus 實機打字
- [ ] IBus、Fcitx5 的輸入法圖示（2026-12-12：`frontends/linux/te-ime.svg`，容器的安裝與描述檔檢查通過；桌面上的顯示未確認）
- [ ] KDE Plasma + Fcitx5 實機打字
- [ ] macOS 實機打字
- [ ] 各平台的實機檢查清單（devlog 紀錄）

## M2 詞庫與轉換引擎

- [x] 選定並登記詞庫來源（[data-sources](docs/data-sources.md)、[研究 11](docs/research/11-dictionary-sources.md)、[ADR-0010](docs/adr/0010-m2-dictionary-sources.md) 已接受）
  - [x] 下載 CNS11643 `Properties.zip`，驗證注音欄格式與多音表示
  - [x] 下載 `MapingTables.zip`（CNS 對 Unicode），抽查台灣審音與變調讀音（讀音是聯集，只當校對與補字）
  - [ ] 決定是否向小麥注音詢問 `phrase.occ` 語料與 `Chang_CLSW6_2005.list` 的來源
- [x] 建置期詞庫轉換工具 `te-dict` 與唯讀二進位格式（[ADR-0011](docs/adr/0011-dictionary-format-and-conversion.md) 已接受；測試詞庫）
- [x] 小麥注音資料的匯入工具（`te-dict import-mcbopomofo`，[ADR-0012](docs/adr/0012-mcbopomofo-import.md) 已接受），資料與 `NOTICE` 一起進 repo
- [ ] 以 CNS11643 校對小麥注音的字音、補沒有讀音的字
- [x] 音節 → 最佳切分（unigram）、`Engine::set_dictionary`（golden 測試）
- [x] 逐字修正、候選清單（核心；[ADR-0014](docs/adr/0014-candidates-and-correction.md) 已接受，golden 測試）
- [x] 前端載入詞庫：建置時嵌入二進位，`te_engine_new` 與 Windows 前端預設掛上（[ADR-0013](docs/adr/0013-builtin-dictionary.md) 已接受）
  - [ ] 實機打字確認轉換：Windows 已確認（2026-12-07 記事本，[ISSUE-0010](docs/issues/0010-windows-frontend-hands-on.md)）；剩 IBus、Fcitx5、macOS（[ISSUE-0002](docs/issues/0002-macos-frontend-unverified.md)）
  - [x] Docker 恢復後跑 `docker compose run --rm linux`（含 `cbindgen --verify` 與 IBus／Fcitx5 建置；2026-12-06 通過，詞庫在 Windows 與 Linux 的 SHA-256 相同）
- [x] C ABI 候選清單與游標位置（`te_engine_candidate*`、`te_engine_cursor`，ADR-0014 決策 5）
- [ ] 四個前端的候選窗與組字游標（含 Mac 筆電的翻頁鍵）；完成前前端按 ↓ 會打開看不見的清單（IBus、Fcitx5 已寫，容器建置與煙霧測試通過；Windows 已在記事本實機確認（2026-12-07；翻頁、縮放、高對比未測）；IBus、Fcitx5 還沒在實機確認；macOS 2026-12-10 已寫（含游標與滑鼠點選），CI 編譯通過，實機未驗證）
  - [x] Windows 候選窗的滑鼠點選（同一列按下並放開才選字；2026-12-07 記事本實機確認）
- [ ] 華碩候選窗實測後確認或修改 ADR-0014（[ISSUE-0003](docs/issues/0003-asus-ux-hands-on-check.md) 第 6 項）；Space 打開候選、Delete／Home／End／PageUp／PageDown
- [x] 轉換評測集與每鍵延遲量測（[ADR-0015](docs/adr/0015-conversion-evaluation-and-latency.md) 已接受；改用標準函式庫、不加 criterion）：140 行評測集整句 85.0%、字錯誤率 2.6%；每鍵 P99 一般句子約 25 µs、100 音節長組字約 0.3 ms（Windows 與 Linux 容器，P99 < 5 ms 達標）
  - [x] CI 加上 `cargo bench -p te-data`（獨立 job、不擋 PR；研究 05；[ADR-0016](docs/adr/0016-beta-release-packaging.md) 決策 8）：三個 runner 一般句子 P99 約 27–29 µs、100 音節長組字 P99 0.18–0.54 ms（2026-12-08，數字記在 ADR-0015）
  - [x] 在實體 Mac（Apple Silicon）跑 `cargo bench -p te-data`，記下數字（2026-12-10：一般句子 P99 11.3 µs、100 音節長組字 P99 79 µs，記在 ADR-0015）
- [ ] 中文標點（研究 10 的 B-09；[ISSUE-0014](docs/issues/0014-chinese-punctuation.md)、[ADR-0020](docs/adr/0020-chinese-punctuation.md)）
  - [x] 維護者選擇選項 1：智慧模式的 Shift＋符號與 `'` `[` `]` 打中文標點（2026-12-09）
  - [x] ADR-0020 與 golden 測試（2026-12-09）
  - [x] 維護者確認 ADR-0020 決策 3（英文段之後也是中文標點，2026-12-09）
  - [x] 核心實作、中英混打評測集加上 `punctuation` 類別（2026-12-09，14／14）
  - [x] 實機打字：Windows 記事本（2026-12-09，ISSUE-0010 的「中文標點」；`3:30` 打成「3：30」維護者可以接受）
  - [ ] 實機打字：IBus、Fcitx5、macOS（macOS 2026-12-10 確認了 Shift+`,` 與 Shift+`1`，ISSUE-0008）
  - [ ] 華碩與微軟注音實測（ISSUE-0003 第 10 項），不同時以新 ADR 取代
- [ ] 前後文（bigram）：評測集轉錯的 21 句多半要靠前後文（的／得／地、他／她、同音詞）；需要授權清楚的語料，先登記 data-sources，再以評測集比較

## M3 以後

- [ ] 智慧注音／英文判斷、英文詞表、自動完成（M3）
  - [x] 英文詞表 SCOWLv2 的授權查證、碰撞分析（2026-12-08，[研究 13](docs/research/13-english-wordlist-and-detection.md)）
  - [x] 維護者決定：ADR-0017 的三個待決定項照提議、SCOWL 核准並採用形式 B（2026-12-08）
  - [x] 以上游 `scowl` 工具產生 size 35／50／60 的美式詞表放進 `data/scowl/`，data-sources 移到「已採用」、`NOTICE` 加主聲明（2026-12-08）
  - [x] 英文詞表嵌入二進位時，安裝與發佈一併附上 `data/scowl/Copyright`（同 `data/mcbopomofo/LICENSE.txt` 的做法；2026-12-08，`build.ps1`、`package.ps1`、CMake install 本機已驗證，`install.ps1`、`build.sh` 2026-12-09 CI 通過，release workflow 的檢查 2026-12-10 在 `v0.1.0-beta.2` 通過）
  - [ ] 華碩實測 ISSUE-0003 第 4 項的按鍵
  - [x] golden 測試與核心實作（讀音前綴判斷、英文段、Backspace 重新判斷；2026-12-08，實機未驗證）
  - [x] 實機打字：Windows 記事本（ISSUE-0010 的「中英混打」，2026-12-08）
  - [ ] 實機打字：IBus、Fcitx5、macOS（macOS 2026-12-10 確認了 `hello` 加 Space 與 `Hi` 加 Enter，ISSUE-0008）
  - [x] 中英混打評測集（英文句子、中英夾雜、數字與年份），併入 ADR-0015 的評測（2026-12-08，`eval/mixed.tsv`）
  - [x] 中文後按 Space 被吃掉（[ISSUE-0013](docs/issues/0013-space-after-chinese.md)）：維護者選選項 1（[ADR-0018](docs/adr/0018-space-after-chinese.md)），golden 測試、核心、評測門檻（2026-12-08）
  - [x] 實機打字：中文後的 Space（Windows 記事本，ISSUE-0010 的「中英混打」，2026-12-08）
  - [x] 英文或數字後面沒有空白就接注音時切開（`iPhone拍照`、`2026年`；[ADR-0019](docs/adr/0019-split-english-before-zhuyin.md)，[研究 14](docs/research/14-english-zhuyin-split.md)）：golden 測試、嵌入詞表、改核心、評測集加上沒有空白的句子與容易誤切的字（2026-12-08，實機未驗證）
  - [ ] 實機打字：ADR-0019 的切分，以及 ADR-0021（2026-12-10）的 Shift 開頭的字接注音、切分後 Backspace 刪掉中文字、英文段的讀音提示（IBus、Fcitx5 未驗證。macOS 已確認：2026-12-10，ISSUE-0008；Windows 記事本已確認：2026-12-10，ISSUE-0010 的「中英混打」與「英文後接注音」）
  - [x] 維護者決定：ADR-0019 決策 7 採 V7、決策 8 等華碩實測（2026-12-08）
  - [ ] 單一字母加 Space 是英文還是注音符號（ADR-0019 決策 8）：華碩實測後決定
- [ ] 下一字建議（灰框，→／Tab 接受）、自動完成（M3）
- [ ] 聯想詞：送出後列出以該字開頭的詞，從內建詞庫推導（不需新資料來源）、預設關閉，與下一字建議一起設計（M3；[研究 12](docs/research/12-advanced-features-reference.md)）
- [ ] 使用者詞庫與自動學習（M4；[ADR-0025](docs/adr/0025-user-dictionary-and-learning.md) 已接受，維護者 2026-12-11 決定放在本體、預設開啟）
  - [x] 確認現況：沒有任何記憶功能（2026-12-11 以暫存程式實測，選「妳」送出後再打 `su3` 仍是「你」；核心四個平台共用，macOS 沒有在實機打過）
  - [x] 核心：`UserDictionary`、轉換與候選的優先順序、送出時學習（`wants_key` 不學）、自訂詞與學習詞的文字格式（2026-12-11，golden 與單元測試）
  - [x] 維護者決定決策 8：各行程各寫一份紀錄（A）、Store app 只留在記憶體（2026-12-11）
  - [x] 存檔（紀錄、檔案鎖、整理）、`learning` 設定與 Windows 設定程式的勾選框、C ABI（`te_engine_new` 自動掛上、`te_settings_refresh` 重讀）、Windows 前端（2026-12-11，單元測試與 C ABI 測試；`build.ps1` 通過）
  - [x] 維護者接受 ADR-0025（2026-12-11）
  - [ ] 實機：Windows、macOS、IBus、Fcitx5 選字後重開 app 仍記得、兩個 app 之間互相讀到、自訂詞生效、`learning = off`（ISSUE-0010、ISSUE-0002；macOS 2026-12-11 確認選字後記得與自訂詞，2026-12-12 確認結束 TeIME 再開後仍記得、在設定視窗關掉「記住選過的詞」後選字不再被記住（維護者回報），兩個 app 未測；Windows 2026-12-12 在記事本確認選字後記得（`learned\journal-<PID>.txt` 對得上），重開記事本、兩個 app、自訂詞、`learning = off` 未測）
  - [x] 讀音前綴判斷也看使用者詞庫、`cargo bench` 掛 10,000 個學習詞與 10,000 個資料包詞（[ADR-0026](docs/adr/0026-forgetting-and-the-shared-folder.md) 2026-12-12 已接受；2026-12-11，golden 測試、bench P99 561.8 µs）
  - [ ] 清除記住的詞（核心的重設標記、Windows 設定程式的按鈕）與整個 te.ime 資料夾共用給 Store app（ADR-0026；2026-12-11 單元測試通過、`build.ps1` 通過；設定程式的按鈕與 Store app 讀自訂詞實機未驗證，ISSUE-0010；macOS 設定視窗的按鈕經 `te_user_words_forget`，2026-12-11 C ABI 測試通過、Swift 在 Mac 上編譯通過，2026-12-12 維護者實機確認按鈕，ISSUE-0002）
  - [x] 學習詞的文字依固定順序排列（2026-12-11：原本只依最後使用時間排序，同時間的詞順序隨機，te-sync 偶爾誤判資料變了而重新上傳，容器約一半失敗；改成完整排序、加回歸測試，容器連跑 15 次通過）
  - [x] 實機：macOS 選字後記得、候選窗選字（2026-12-10 維護者回報候選窗可用；2026-12-11 維護者在「文字編輯」實測：選「妳」後再打 `su3` 是「妳」、`su3cl3` 仍是「你好」、自訂詞生效；2026-12-12 維護者確認結束 TeIME 再開後仍記得，ISSUE-0002）
- [ ] 外掛架構（[ADR-0024](docs/adr/0024-extensions-and-sync.md) 已接受，維護者 2026-12-11 決定方向：本體維持基礎，外掛只有資料包與獨立程式）
  - [x] 維護者接受 ADR-0024（2026-12-11）
  - [x] 描述檔 `plugin.ini`、`disabled_plugins`、資料包的載入與優先順序、範例資料包（[ADR-0027](docs/adr/0027-plugin-descriptor-and-data-packs.md) 2026-12-12 已接受；2026-12-11 單元、golden、C ABI 測試；實機未驗證）
  - [x] 跨裝置同步外掛的 ADR 與命令列 `te-sync`：雲端資料夾、自建 hub（`te-sync hub serve`）、Cloudflare Worker，Argon2id＋XChaCha20-Poly1305，`https://` 經系統 curl（[ADR-0028](docs/adr/0028-sync-plugin.md) 提議中；2026-12-11 單元測試 26 個、Worker 測試 3 個，Windows 上以執行檔手動跑過資料夾與 hub）
  - [ ] te-sync 在實際的雲端資料夾（OneDrive、iCloud Drive、Google Drive 等）、部署後的 Cloudflare Worker、macOS 與 Linux 上執行，以及同步來的詞在執行中的 te.ime 生效
  - [ ] te-sync 放進 release：Ubuntu `.deb` 依賴 `curl`、Windows 版 `plugin.ini` 的 `program` 改成 `te-sync.exe`、安裝到 te.ime 資料夾的 `plugins/sync/` 的方式
  - [ ] 同步的圖形介面（設定程式裡的同步設定、登入時背景同步）
  - [ ] 詞庫編輯器、匯入微軟注音使用者片語（獨立程式外掛）
  - [ ] 設定程式的外掛管理：清單、開關、開啟外掛資料夾已寫（Windows 2026-12-11，單元測試，實機未驗證；macOS 同日寫在設定視窗，Swift 在 Mac 上編譯通過，2026-12-12 維護者實機確認開關與「打開外掛資料夾」）；顯示授權與說明（ADR-0024 的後果）、安裝與移除還沒做
  - [x] 維護者接受 ADR-0026、ADR-0027、ADR-0029（2026-12-12；三份都已實作，macOS 實機確認了清除、外掛開關與設定視窗）
  - [ ] 維護者接受 ADR-0028（te-sync 先在實際的雲端資料夾跑過一次再決定）
- [ ] 符號選單、全形標點（Mac 依 Apple 內建注音）、設定介面（M4）
- [x] 設定：Ctrl＋符號全形標點（預設關閉）、模式「每個 app 各自」、Shift 門檻、左右 Shift、Caps Lock、預設模式、中文標點開關、字級；四個平台共用的設定檔與 Windows 設定視窗（2026-12-10，[ADR-0023](docs/adr/0023-user-settings.md) 已接受）
  - [x] 維護者接受 ADR-0023（2026-12-11）
  - [ ] 實機：Windows 安裝後的「設定…」選單與開始功能表捷徑、改設定後切回 app 生效、`mode_scope = app`、Ctrl＋符號、字級、Store app 讀得到設定（ISSUE-0010 的「設定」；開始功能表捷徑在英文系統存不了，2026-12-12 改成先存 ASCII 檔名再改名，CI 的安裝測試通過）
  - [ ] 實機：macOS、IBus、Fcitx5 改設定檔後生效（`mode_scope = app`、字級只有 macOS；macOS 2026-12-12 從設定視窗改字級後提示框與候選窗變大）
  - [ ] macOS、Linux 的設定介面（macOS 2026-12-11 已寫：輸入法選單的「te.ime 設定…」開啟 SwiftUI 視窗，經 C ABI `te_settings_editor_*` 讀寫，[ADR-0029](docs/adr/0029-macos-settings-window.md) 2026-12-12 已接受；C ABI 測試通過。2026-12-11 在 Mac 上 `build.sh`、`swift test` 通過，視窗開在最前面、改了就存；2026-12-12 字級生效，「記住選過的詞」的勾選框、清除記住的詞、外掛的勾選框與「打開外掛資料夾」維護者實機確認，ISSUE-0002；Linux 還沒做，[ADR-0030](docs/adr/0030-linux-settings-window.md) 維護者 2026-12-12 接受：IBus 與 Fcitx5 共用一個 GTK 4 設定程式，同意新增 GTK 4 依賴；同日寫了 `frontends/linux/settings/`、IBus 的「te.ime 設定…」屬性與 `ibus-setup-teime.desktop`、Fcitx5 狀態區的「te.ime 設定…」，容器建置、ctest、煙霧測試與 `.deb` 通過，虛擬螢幕上實際操作過視窗；桌面上實機未驗證）
  - [ ] Windows「設定」app 的輸入法「鍵盤選項」：DLL 已實作 `ITfFnConfigure`（2026-12-10，直接呼叫已驗證），但 Windows 11 的「設定」沒有替 te.ime 顯示「鍵盤選項」，也沒有載入 DLL 判斷；條件未知，其他第三方輸入法多註冊的三個能力類別是推測（ISSUE-0010 2026-12-10）
- [ ] 簡繁輸出切換：核心在送出端轉換，預設繁體；資料（OpenCC 字典或 Unihan）先登記 data-sources（M4；研究 12）
- [ ] emoji：以候選提供，與符號選單一起設計；資料（小麥注音 `Symbols.txt` 或 Unicode CLDR）先登記 data-sources（M4；研究 12）
- [ ] 使用者詞庫的編輯與匯出：純文字格式、以編輯器開啟並自動重新載入、匯出同一格式（格式與 Windows 多行程寫入見 ADR-0025；圖形編輯器做成獨立程式外掛，ADR-0024）（M4；研究 12）
- [x] 候選窗字型大小設定（`font_scale`，Windows 與 macOS；2026-12-10，ADR-0023）
- [ ] 高 DPI 與混合 DPI 多螢幕隨各前端的候選窗一起做（研究 12）
- [x] 測試版 v0.1.0-beta.1：Windows zip（一鍵安裝）、兩個 `.deb`、macOS `.pkg`，由 release workflow 在 CI 建置並公開為 pre-release（2026-12-08，[ADR-0016](docs/adr/0016-beta-release-packaging.md) 已接受）
  - [ ] 維護者實際下載安裝：Windows `install.cmd`（UAC、SmartScreen）、Ubuntu 兩個 `.deb`、Mac `.pkg`，並在實機打字
- [x] 測試版 v0.1.0-beta.2：智慧模式的中英判斷與切分、中文標點、macOS 的提示框與候選窗、名稱與圖示等，由 release workflow 在 CI 建置、安裝測試後公開為 pre-release（2026-12-10，[發佈說明](docs/releases/v0.1.0-beta.2.md)）
  - [ ] 維護者實際下載安裝 beta.2 的安裝檔，並在實機打字（macOS 目前只用開發版打過字）
- [x] 測試版 v0.1.0-beta.3：記住選過的詞、自訂詞、資料包外掛、設定檔與 Windows 設定程式、macOS 設定視窗、清除記住的詞、Ctrl＋符號全形標點，由 release workflow 在 CI 建置、安裝測試後公開為 pre-release（2026-12-12，[發佈說明](docs/releases/v0.1.0-beta.3.md)；發佈前先以 `workflow_dispatch` 試跑）
  - [ ] 維護者實際下載安裝 beta.3 的安裝檔，並在實機打字（Windows 與 macOS 目前只用開發版打過字）
- [ ] 發佈：AUR、Windows 安裝程式（出現在「應用程式」清單）、Developer ID 簽章與公證、Windows 程式碼簽章（M5）
- [ ] 自動更新政策 ADR：初版不連網，更新交給 winget／Homebrew／發行版套件；之後的更新提醒只能預設關閉、在獨立行程（M5；研究 12）
- [ ] 當機處理政策 ADR：panic 不穿過 COM 與 C ABI 邊界、崩潰資訊只留本機、使用者資料原子寫入與 `.bak`、連續失敗時的安全模式（M5；研究 12）
- [ ] 安裝與發佈時附上 `LICENSE`、`NOTICE`、`data/mcbopomofo/LICENSE.txt`：二進位內嵌小麥注音衍生的詞庫（MIT 標示義務，ADR-0013）；`install.ps1`、CMake install、`build.sh` 已附上（CMake install 容器驗證通過、`build.ps1` 放進 `dist/windows/` 已驗證；`install.ps1` 2026-12-07 本機安裝與 CI 都已驗證；`build.sh` 在 CI 建置通過）；v0.1.0-beta.1 的 Windows zip、兩個 `.deb`（`/usr/share/doc/<套件>/`）、macOS `.pkg` 都附上，release workflow 安裝後檢查通過（Windows 與 `.deb` 檢查三個檔，macOS 只檢查 `data/mcbopomofo/LICENSE.txt`；2026-12-08）；Windows 安裝程式、簽章的 `.app` 出現時再確認
