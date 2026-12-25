# 架構總覽

決策背景見 [ADR-0001](../adr/0001-rust-core-c-abi.md)、[ADR-0002](../adr/0002-native-thin-frontends.md)、[ADR-0003](../adr/0003-smart-and-english-modes.md)、[ADR-0008](../adr/0008-windows-tsf-frontend.md)。

## 分層

```text
┌────────────── 原生前端（薄殼，只做轉接）──────────────┐
│ macOS: Swift + InputMethodKit   frontends/macos/      │
│ Linux: IBus engine (C)          frontends/ibus/       │   Windows: TSF 輸入法 (Rust)
│ Linux: Fcitx5 addon (C++)       frontends/fcitx5/     │   frontends/windows/
└──────────────┬─────────────────────────────────────────┘   行程內 DLL，windows-rs
               │ C ABI：te_ime.h（cbindgen 產生，進版控）           │
┌──────────────▼─────────────────────────────────────────┐          │ 直接呼叫
│ core/te-capi   staticlib libte_ime.a                   │          │ te-core
│   TeEngine 不透明指標、整數常數、UTF-8 字串、log callback │          │
├────────────────────────────────────────────────────────┤◀─────────┘
│ core/te-core   純 Rust、同步、無平台依賴                                  │
│   key         平台中立按鍵（US QWERTY 鍵位、左右 Shift）                  │
│   keymap      動作與按鍵的對應、錄製與檢查（ADR-0035、ADR-0036）          │
│   engine      狀態機：Mode（Smart／English）× 組字緩衝區                  │
│   zhuyin      注音符號、注音鍵盤、音節組字與編碼（ADR-0037）              │
│   punctuation 標點表、風格與逐鍵覆寫（ADR-0034、ADR-0037、ADR-0041）      │
│   dict        唯讀二進位詞庫第 3 版（含詞對）與建置（ADR-0011、ADR-0045） │
│   convert     音節 → 詞的最佳切分（unigram／詞 bigram，ADR-0031）         │
│   wordlist    英文詞表（SCOWLv2，ADR-0019）                               │
│   english     英文候選與補全用的詞、大小寫與詞頻（ADR-0038）              │
│   user_dict   使用者詞庫：學習詞、自訂詞與資料包（ADR-0025、ADR-0027）    │
│   user_files  跨行程紀錄鎖與重設標記（ADR-0025、ADR-0026）                │
│   code_mode   Code 模式的應用程式規則（ADR-0042）                         │
│   code_line   Code 模式看前面的程式碼判斷數字或注音（ISSUE-0029）         │
│   game_mode   遊戲模式的應用程式規則（ADR-0048）                          │
│   settings    四平台共用設定檔與編輯介面（ADR-0023、ADR-0029）            │
│   plugins     外掛描述檔與啟停狀態（ADR-0027）                            │
│   panics      出錯時紀錄只寫位置（ADR-0053）                              │
│   log_target  log 分類                                                    │
└───────────────────────────────────────────────────────────────────────────┘
```

### 內建詞庫

`core/te-data` 在建置時把 `data/mcbopomofo/` 與 `data/bigram/pairs.txt`（715,827 個詞對）轉成詞庫第 3 版（[ADR-0013](../adr/0013-builtin-dictionary.md)、[ADR-0031](../adr/0031-word-bigram.md)、[ADR-0045](../adr/0045-number-word-pairs.md)），並把 `data/scowl/en_US-50.txt` 轉成小寫詞表（[ADR-0019](../adr/0019-split-english-before-zhuyin.md)），兩者以 `include_bytes!` 嵌入二進位。`te_engine_new` 建立的引擎與 Windows 前端的引擎都掛上它們：同一行程第一次建立引擎時驗證一次（含詞對約 7.8 ms，在第 2 版量的），之後所有引擎共用；驗證失敗時記錯誤 log，引擎改為顯示注音。前端不用找檔案，也不用呼叫額外的函式。建置依賴是 `te-data` → `te-dict`（匯入規則）→ `te-core`。

### 使用者詞庫

`te-core` 的 `UserDictionary`（[ADR-0025](../adr/0025-user-dictionary-and-learning.md)、[ADR-0033](../adr/0033-context-override-and-decay-learning.md)、[ADR-0049](../adr/0049-learned-words-in-context.md)）以 `Engine::set_user_dictionary` 掛上，同一個行程的引擎共用一份（內部有讀寫鎖）。組字送出（`flush`）時，以同一邏輯時鐘同時記下組字裡每一個從候選窗選的詞、其左側脈絡 `(prev, reading) -> text` 與後面的第一個字（前一個詞的欄位寫 `<NEXT>` 加那個字）；改的是詞裡的一個字時記整個詞。轉換時左右脈絡吻合的優先，只有左邊吻合、右邊記過別的字時改用自己的分數競爭（[ADR-0050](../adr/0050-learned-words-when-the-next-differs.md)），不分前後文的單字和詞庫一起以詞對比較、兩個音節以上的詞照舊優先，並依二次邏輯時鐘衰減與最近選用順序競爭，自訂詞（`user-phrases.txt`）永不衰減、多音節片語以該左文脈詞對路徑比較；組字區支援 `Shift+←/→`＋`Enter` 就地新增至 `user-phrases.txt`，候選窗支援 `Shift+Delete` 就地寫入 `count = 0` 墓碑遺忘誤學詞，並對同長度內建詞依左文脈排序（[ADR-0032](../adr/0032-editing-keys-and-candidate-navigation.md)）。`wants_key` 的試算不學習亦不刪改詞庫，`learning = off` 時不學新詞。

存檔（ADR-0025 決策 8）：每個行程把學到的詞附加到 te.ime 資料夾的 `learned/journal-<行程 ID>.txt`，紀錄多了由其中一個行程合併成 `learned/words.txt`；附加與合併拿 `learned/lock` 的獨佔檔案鎖（被占用時最多等 100 ms，等不到就先留在記憶體），讀取不拿鎖。前端在取得焦點時呼叫 `refresh`，檔案的大小或修改時間變了才重讀。C ABI 的 `te_engine_new` 自動掛上行程共用的一份（從設定檔所在的資料夾開啟），`te_settings_refresh` 一併重讀，所以 macOS、IBus、Fcitx5 前端不用另外呼叫；Windows 前端直接用核心，在 app container 裡不存檔，並替整個 te.ime 資料夾加上 app container 的讀取權限。清除記住的詞由 `learned/reset` 標記傳到每個行程（[ADR-0026](../adr/0026-forgetting-and-the-shared-folder.md)）；資料包的詞只補內建詞庫沒有的讀音（[ADR-0027](../adr/0027-plugin-descriptor-and-data-packs.md)）；同步外掛 `te-sync` 只讀寫這些檔案（[ADR-0028](../adr/0028-sync-plugin.md)）。

## 擴充（外掛）

本體只維持基礎功能（[ADR-0024](../adr/0024-extensions-and-sync.md)）。外掛只有兩種：**資料包**（核心讀取、只接受核心定義的格式、不含程式）與**獨立程式**（在輸入法以外的行程執行，只透過 te.ime 資料夾裡的檔案往來，可以連網，例如跨裝置同步）。不載入第三方程式到輸入法的行程裡；改變按鍵行為的功能照舊寫在 `te-core`、以設定開關。輸入法本體的行程永遠不連網；設定視窗要連網的動作（外掛目錄、檢查與下載更新），以及使用者開啟「自動更新」後的背景檢查，由另外執行的 `te-plugin` 指令處理；背景檢查在 Windows 與 Linux 由系統的排程啟動，在 macOS 由輸入法的行程啟動（[ADR-0043](../adr/0043-plugin-distribution-and-management.md)、[ADR-0051](../adr/0051-automatic-updates.md)）。

```text
 te.ime 資料夾（%APPDATA%\te.ime、~/Library/Application Support/te.ime、~/.config/te.ime）
 ├─ settings.ini          本體讀；設定程式寫（ADR-0023）
 ├─ user-phrases.txt      自訂詞：使用者寫、本體讀（ADR-0025）
 ├─ learned/              學習詞：本體寫，各行程一份紀錄＋整理後的 words.txt（ADR-0025）
 └─ plugins/<id>/         外掛：plugin.ini 描述檔；資料包由本體讀，獨立程式自己執行（ADR-0024、ADR-0027）
            ▲
            │ 只透過檔案
  獨立程式外掛（同步、編輯器…）──網路──▶ 使用者自建的 hub ／ 使用者自己的雲端資料夾
```

## 按鍵資料流

1. 前端收到原生事件（`NSEvent`、IBus keyval、Fcitx5 `KeyEvent`），轉成 `TeKeyEvent`：
   - `kind`：`TE_KEY_CHAR` 加上 `codepoint`（US 鍵盤產生的字元），或具名鍵（Enter、Backspace、左右 Shift…）；單獨的 Ctrl／Alt／Super／Caps Lock／Fn 送 `TE_KEY_MODIFIER`
   - `modifiers`：`TE_MOD_*` 位元；`released`：是否為放開事件
   - `time_ms`：單調時鐘的毫秒數（可溢位繞回）。有事件時間就用事件時間（macOS `NSEvent.timestamp`），沒有就用收到的時間（IBus `g_get_monotonic_time`、Fcitx5 `steady_clock`）
2. `te_engine_process_key` 回傳是否攔截。Shift 與修飾鍵事件永遠不攔截，但核心用按下／放開配對判斷「單按 Shift」並切換模式：中間按過任何鍵（含修飾鍵）、兩端任一時刻按著 Ctrl／Alt／Super，或按住超過門檻（預設 250 ms），都不算單按。macOS 只能從 `flagsChanged` 得知修飾鍵變化，所以 `KeyMapper` 必須把所有修飾鍵都送進核心。
3. 前端依序：若 `te_engine_commit_text` 非 NULL 先送出 → 依 `te_engine_preedit` 更新組字區，游標放在 `te_engine_cursor`（UTF-8 位元組；IBus 換成字元、Fcitx5 直接用；Windows 用 `Engine::preedit_with_cursor` 換成 UTF-16；macOS 用 `HintLayout` 換成 UTF-16）；`te_engine_selection` 回報 `Shift+←`／`Shift+→` 標記的片段時，把它畫得和其餘組字不同（macOS 粗底線、Windows 第二個 display attribute、IBus 雙底線並在提示框顯示「標記：<詞>」、Fcitx5 `HighLight` 且游標放在標記段開頭；[ADR-0033](../adr/0033-context-override-and-decay-learning.md) 決策 3）→ 依 `te_engine_reading` 顯示或隱藏讀音提示框（IBus auxiliary text、Fcitx5 `setAuxUp`、macOS 與 Windows 自繪不搶焦點面板）→ `te_engine_candidates_open` 時依 `te_engine_candidate*` 顯示候選窗，只放目前這一頁、翻頁由核心處理（IBus lookup table、Fcitx5 `CommonCandidateList`、Windows 與 macOS 自繪彈窗，皆與讀音提示框共用視窗並支援滑鼠點選），滑鼠點選呼叫 `te_engine_choose_candidate` 後再照這一步處理 → 依 `te_engine_mode` 更新模式指示；放開按鍵後也要查，單按 Shift 是在放開時切換（IBus `InputMode` 屬性、Fcitx5 subMode 與狀態區按鈕、Windows 工作列按鈕、macOS 游標旁短暫「中／英」徽章；macOS 選單列動態模式圖示尚未製作）。
4. 回傳 false 時，按鍵交還給應用程式（例如閒置時的 Enter、Ctrl 快捷鍵）。

失焦、切換輸入法、滑鼠點擊時，組字要送出一次（[ADR-0003](../adr/0003-smart-and-english-modes.md)）。框架會自己送出顯示中的組字時，前端呼叫 `te_engine_reset`；不會時呼叫 `te_engine_flush`，再照第 3 步處理。IBus 一律 reset（組字以 `PREEDIT_COMMIT` 顯示）；Fcitx5 只在 `deactivate` 收到切換輸入法時 flush，其他 reset；macOS 在 `commitComposition` flush。依據見[研究 08](../research/08-focus-out-commit.md)。

前端必須讓按鍵以 US 鍵位解讀：macOS 用 `overrideKeyboard(withKeyboardNamed: "com.apple.keylayout.US")`，IBus component 與 Fcitx5 以 `us` layout 註冊，Windows 以 US 配置解讀 virtual-key（`frontends/windows/src/keymap.rs`）。

### Windows（TSF）

Windows 前端直接使用 `te-core` 的 `Engine`（每個 TSF 執行緒一個），流程對應上面的步驟，但有三點不同：

- TSF 先以 `OnTestKeyDown` 詢問會不會處理，只有回答「會」的按鍵才會再收到 `OnKeyDown`。前端用不改變狀態的 `Engine::wants_key` 回答；核心不要的按鍵當下就送進引擎（讓單按 Shift 的判斷看得到）。會先送出組字再放行的按鍵在 `OnKeyDown` 送出後回傳「未處理」，app 照樣收到。放開事件在 `OnTestKeyUp` 處理。
- 組字文字就在文件裡（edit session 寫入 composition range）。失焦（`ITfThreadMgrEventSink::OnSetFocus`）與停用時結束組字，文字留下；app 終止組字（`OnCompositionTerminated`）時只清空引擎。
- 模式以 TSF global compartment 跨 app 共用；`te-capi` 的程序內全域值只涵蓋單一行程。系統不提供 compartment 時，每個行程沿用最後知道的模式（[ISSUE-0032](../issues/0032-windows-shared-mode-refused.md)）。

DLL 跑在每個 app 的行程裡：COM 方法以 `com::guard` 攔下 panic。C ABI 的 `te_engine_*` 也會攔下（`with_engine`），所以每個平台的 release 建置都用 `panic = "unwind"`。攔下之後引擎丟掉組字、從乾淨的狀態開始，按鍵交給應用程式；同一個引擎攔下三次後只做直通（`Engine::recover`，[ADR-0053](../adr/0053-crash-policy.md)）。設定視窗用的 `te_settings_editor_*` 等函式沒有攔，出錯時照舊結束行程。

## 核心狀態機

```text
Mode:   Smart ──單按 Shift──▶ English ──單按 Shift──▶ Smart     （組字保留）

緩衝區: [Unit::Syllable(音節) | Unit::Char(英文字元)]* ，游標在單位之間；keys(未完成讀音的原始按鍵)在游標處
組字區: 連續的音節轉成中文（有詞庫時；使用者選過的詞固定），英文原樣，keys 原樣顯示（"5k"）；讀音提示: keys 的注音（"ㄓㄜ"）

Smart   ：注音鍵依聲母、介音、韻母的順序 → 加入 keys；聲調鍵（或 Space）→ 完成讀音，在游標處插入音節
          接不成詞庫讀音開頭的鍵 → 這段變成英文，keys 照字面，到 Space 為止；Backspace 後重新判斷（ADR-0017）
          Space：有未完成讀音 → 一聲；組字沒有中文 → 連同空白送出；否則 → 空白加入緩衝區（ADR-0018）
          Shift+字母 → 英文，一律加入組字區的英文段，沒有組字時由它開始組字（ADR-0021）；不在標點表的 Shift+符號有組字時加入緩衝區，否則交給應用程式；未完成的 keys 原樣併入英文
          標點（ADR-0020）：Shift+符號與 ' [ ] 查 standard_punctuation（，。、；：？！「」『』（）～）→ 有組字時
          keys 原樣留下、標點在游標處加入緩衝區，否則直接送出；' [ ] 接在未完成的 keys 後面時是英文（i'm）
English ：字元鍵 → 英文（有組字時加入緩衝區，否則交給應用程式）
CapsLock 開啟：預設只改大小寫，Smart 照樣組注音、keys 以大寫顯示（"5K"），Shift+字母為英文小寫；
          macOS 設成小寫時字元鍵一律英文，由核心自己送出小寫（CapsLock 都不影響單按 Shift）
數字鍵盤：不論模式，一律數字
Ctrl／Alt／Super 組合：交給應用程式，組字保留（Windows 前端設定成先送出組字，ISSUE-0012）
Enter → 送出看到的內容（或於 `Shift+←/→` 標記片段時將詞句就地寫入自訂詞並維持組字）；Backspace → 刪最後一個按鍵，沒有時刪游標前的單位；Delete → 刪游標處的單位；Home／End → 跳至開頭／結尾；Esc → 取消標記或清空
←→ → 移動游標（有未完成讀音時不動）；↓ → 打開候選清單（ADR-0014、ADR-0032）
候選清單：↓→／↑← 移動、Space／PageDown 往後翻頁、PageUp／Shift+Space 往前翻頁、Home／End 跳至首末項、1–9 選該頁、Enter 選標示的、Shift+Delete 就地遺忘學習詞、Esc／Backspace／Delete 關閉；其他按鍵先關閉再照常處理
          候選：游標後是音節時列從游標後開始的詞，否則列結束在游標前的詞，長的先列；同長度依上下文覆寫→學習／自訂詞→左文脈重排內建詞→資料包排列；選了的詞固定，其餘重新轉換
```

## C ABI 規則

- 只用 C 型別；列舉以 `#define` 整數常數表示，核心收到未知值一律當作 `TE_KEY_OTHER` 或回傳 false，不會 UB。
- 每個輸入情境一個 `TeEngine`；非執行緒安全，同一執行緒呼叫。組字緩衝區各自獨立，**模式預設由同一程序內的所有引擎共用**（`te-capi` 的全域值；`te_engine_set_mode` 可從外部切換）。設定 `mode_scope = app` 時，模式依前端以 `te_engine_set_app` 給的 app 身分分開記，沒給的引擎各自記（ADR-0023）。
- 數字鍵盤的按鍵要帶 `TE_MOD_KEYPAD`，核心一律當字元輸出，不當注音鍵。
- 每個按鍵事件都要填 `time_ms`；核心只比較兩個事件的時間差，不讀系統時鐘，所以測試可重現。
- 使用者設定存在四個平台共用的 `settings.ini`，由核心解析（[ADR-0023](../adr/0023-user-settings.md)、[設定說明](../settings.md)）。前端在輸入情境取得焦點時呼叫 `te_settings_refresh`（檔案沒變只是一次 `stat`）與 `te_engine_apply_settings`；`font_scale` 等由前端處理的值以 `te_settings_*` 讀取。各 `te_engine_set_*` 照舊可以直接設定單一引擎。
- 回傳的字串由引擎持有，有效到下一次傳入可變指標的呼叫。候選清單關閉或索引越界時回傳 NULL／0／false；文字位置（`te_engine_cursor`、`te_engine_selection`）以 UTF-8 位元組計。
- 修改 `core/te-capi/src/lib.rs` 的公開介面後要重新產生 header（指令見 [AGENTS.md](../../AGENTS.md)），CI 以 `cbindgen --verify` 檢查。
- Fcitx5 addon 以 `--exclude-libs,ALL` 隱藏 `te_*` 符號，`scripts/linux-check.sh` 會檢查。

## 建置矩陣

| 平台 | 建置方式 | 產物 | 本機驗證 |
| --- | --- | --- | --- |
| 核心（任何 OS） | `cargo test --workspace` | — | rustup（Windows 需要 MSVC）或 Docker 容器／Ubuntu |
| Linux | 根目錄 `CMakeLists.txt` + Corrosion v0.6.1 | `ibus-engine-teime`、`libteime.so`、GTK 4 設定程式、SVG 圖示、`.deb` | `docker compose run --rm linux`（桌面實機未驗證） |
| macOS | `frontends/macos/build.sh`（cargo → SwiftPM → .app → ad-hoc 簽章）、`package.sh` | `dist/macos/TeIME.app`、`.pkg` | `swift test` 與一台 Mac 部分實機；`.pkg` 在 CI 與一台 Mac（beta.11～beta.13，開發版 dev.2、dev.3、dev.5）安裝過 |
| Windows | `frontends/windows/build.ps1`（cargo，MSVC，x64 與 x86）、`package.ps1` | `dist/windows/<arch>/teime.dll`、`te-settings.exe`、發佈 zip | `cargo test` 與一台 Windows 部分實機；發佈 zip 在 CI 與一台 Windows（beta.11，開發版 dev.4、dev.5、dev.10、dev.11、dev.43）安裝過 |

版本固定：Rust 1.100.1（`rust-toolchain.toml`）、cbindgen 0.29.4、Corrosion v0.6.1、windows-rs 0.101.0、最低 Windows 10 22H2、Ubuntu 24.04、macOS 13。

## 測試策略

| 層級 | 工具 | 位置 |
| --- | --- | --- |
| 單元 | `cargo test` | 各 crate 的 `#[cfg(test)]` |
| Golden（主力） | 按鍵序列 → 文件內容＋組字區 | `core/te-core/tests/golden.rs` |
| C ABI | 透過 C 介面的往返（含內建詞庫的轉換）、候選清單與游標、NULL、非法值與越界索引 | `core/te-capi/src/lib.rs` 測試 |
| 內建詞庫與評測 | 抽查轉換、轉換評測集（`sentences.tsv`）與混打評測集（`mixed.tsv`）準確度下限 | `core/te-data/src/lib.rs`、`core/te-data/tests/eval.rs` |
| 隨機測試 | 隨機的按鍵與設定、隨機破壞的檔案（標準函式庫，沒有加 proptest 與 cargo-fuzz） | `core/te-data/tests/invariants.rs`、`core/te-core/tests/damaged.rs` |
| 延遲基準 | Release 建置 `cargo bench -p te-data --bench typing`（標準函式庫 `Instant`，P99 < 5 ms） | `core/te-data/benches/typing.rs` |
| 前端單元／設定測試 | `swift test`（macOS `HintLayout`、`SettingsModel`）、`ctest`（Linux 設定選項表與 Fcitx5 設定描述）、Windows `choices` 與 `keymap` | `frontends/*/Tests`、`frontends/linux/settings/`、`frontends/windows/` |
| 同步外掛 | Rust 單元測試＋ Cloudflare Worker `node --test` | `plugins/sync/` |
| 前端建置與煙霧 | 編譯、安裝檔案清單、執行 `--version`、設定描述與符號匯出檢查 | `scripts/linux-check.sh` |
| Windows 註冊 | 建置、安裝、`regsvr32` 註冊與移除 | CI 的 `windows / TSF DLL and settings` job |
| 實機 | 各平台手動檢查清單 | M1 建立（[ISSUE-0008](../issues/0008-macos-keys-shortcuts-mode.md)、[ISSUE-0010](../issues/0010-windows-frontend-hands-on.md)、[ISSUE-0015](../issues/0015-linux-frontends-hands-on.md)） |
