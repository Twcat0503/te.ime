# SITEMAP

每個檔案或目錄的用途。新增、移動、刪除檔案時同步更新；`uv run scripts/logtool.py check` 會檢查每個受版控的檔案都有被涵蓋（結尾 `/` 的項目涵蓋整個目錄），也會檢查這裡列出的路徑是否存在。

不進 git 的本機檔案（`AGENTS.local.md`、`CLAUDE.local.md`、`.local/`）不列在這裡，說明見 [CONTRIBUTING.md](../CONTRIBUTING.md#本機筆記不進-git)。

## 根目錄

| 路徑 | 用途 |
| --- | --- |
| `AGENTS.md` | 專案規則的單一真相來源（人與 AI agent 共用） |
| `CLAUDE.md` | 只引用 `AGENTS.md` |
| `CONTRIBUTING.md` | 開發準則：各平台環境、指令、工作流程、本機筆記與 commit 規範 |
| `README.md` | 專案介紹、狀態、徽章與非官方聲明 |
| `CODE_OF_CONDUCT.md` | 行為準則（Contributor Covenant 2.1 正體中文版，未修改，只填入回報信箱） |
| `SECURITY.md` | 安全政策：支援版本、GitHub 私下回報、範圍 |
| `CHANGELOG.md` | 變更紀錄（Keep a Changelog） |
| `LICENSE` | Apache-2.0 原文（未修改） |
| `NOTICE` | 版權聲明與第三方資料的標示義務 |
| `REUSE.toml` | 逐檔授權標示（REUSE）：預設 Apache-2.0，小麥注音、SCOWL 的資料檔與詞對檔 `data/bigram/pairs.txt`（CC BY 4.0）各自的授權（ADR-0022、ADR-0031） |
| `LICENSES/` | REUSE 用的授權全文：`Apache-2.0.txt`（同 `LICENSE`）、`CC-BY-4.0.txt`、`MIT.txt`、`LicenseRef-SCOWL.txt`（ADR-0022、ADR-0031） |
| `deny.toml` | cargo-deny 的依賴政策：允許的授權、重複版本、來源（ADR-0022） |
| `TODO.md` | 依里程碑排列的待辦 |
| `Cargo.toml` | Rust workspace：成員（含外掛管理指令 `core/te-plugin` 與同步外掛 `plugins/sync`）、共用依賴、lint、release profile |
| `Cargo.lock` | Rust 依賴鎖定 |
| `rust-toolchain.toml` | 固定 Rust 版本與元件 |
| `.cargo/config.toml` | Windows（MSVC）的程式連同 C 執行階段一起編譯，不需要 Visual C++ 可轉散發套件（ISSUE-0030） |
| `CMakeLists.txt` | Linux 建置入口：從 `Cargo.toml` 讀版本，以 Corrosion 匯入 `te-capi` 與 `te-plugin`（bin），加入 IBus／Fcitx5 前端與共用的設定程式（`enable_testing`；install 分成 `ibus`、`fcitx5` 兩個 component，授權檔裝到各自的 `share/doc/te-ime-<frontend>/`），CPack 產生兩個 `.deb`（ADR-0016） |
| `compose.yaml` | Linux 開發容器服務與 named volumes |
| `.editorconfig` | 編碼、換行、縮排 |
| `.gitattributes` | 統一 LF；二進位檔標記 |
| `.gitignore` | 建置產物、編輯器與系統檔、本機筆記（`*.local.md`） |
| `.dockerignore` | 不送進 Docker build context 的檔案 |
| `.clang-format` | C／C++ 格式（IBus、Fcitx5） |
| `.swift-format` | Swift 格式（macOS） |

## 核心（Rust）

| 路徑 | 用途 |
| --- | --- |
| `core/te-core/Cargo.toml` | 核心 crate 設定 |
| `core/te-core/src/lib.rs` | 模組宣告與公開型別 |
| `core/te-core/src/key.rs` | 平台中立按鍵：`Key`（含 `Delete`、`Home`、`End`、`PageUp`、`PageDown`（ADR-0032）、`Insert`、`Function`、左右 `Shift`／`Control`／`Alt`／`Super`、`CapsLock`、`Modifier`（ADR-0035））、`Modifiers`、`KeyEvent`；使用者設定的按鍵 `Hotkey`（解析、寫回、不分平台回報字元的比對；ADR-0034） |
| `core/te-core/src/keymap.rs` | 按鍵動作對照（ADR-0035、ADR-0039、ADR-0040）：`KeyTrigger`（按鍵寫法的解析、寫回與比對，含 F 鍵、具名鍵與 `tap:`）、各情境能用的鍵、`Action` 的表格與預設按鍵、`Keymap`（內建風格 `Preset::Pc`、`Preset::Mac` 加上設定的按鍵；`mac` 另加的 Control 鍵與 ⇧⌫）、`find`（具名鍵加 Shift 的退回與動作的順序）與 `find_tap`、設定檔一行按鍵的讀寫（`parse_list`、`list_to_text`）、設定視窗顯示的標籤（`KeyTrigger::label`、`list_label`，Windows「Ctrl＋Shift＋.」、macOS「⌃⇧.」；`Preset::label`）、候選窗的選字鍵 `SelectKeys`（ADR-0035 決策 9）、設定視窗錄製按鍵的 `Recorder`（第一個組合鍵，或單獨按下放開的修飾鍵；ADR-0036 決策 3） |
| `core/te-core/src/keyedit.rs` | 設定視窗替動作加入與移除按鍵的判斷（ADR-0036 決策 3）：`Settings::adding_key`（已有、拒絕、要先詢問的警告與問句、從哪些動作改過來）、`add_key`（只拿走一邊的單按 Shift 時留下另一邊）、`remove_key`（必要動作至少留一個按鍵） |
| `core/te-core/src/keycheck.rs` | 按鍵設定的檢查（ADR-0035 決策 6、ADR-0041），給設定視窗與錄製用、不阻擋設定檔：四個等級（禁止、衝突、系統保留、遮蔽，含全域動作遮蔽 `mod_punct` 的提示）、各平台的系統保留鍵清單與來源、常見的應用程式快捷鍵、`Settings::key_findings`（全部動作）與 `check_keys`（換掉一個動作的按鍵後的結果）、說明文字與單獨一行的 `Finding::summary` |
| `core/te-core/src/punctuation.rs` | 智慧注音的標點表與覆蓋（ADR-0034、ADR-0037、ADR-0041）：`PunctuationPreset`（`standard`、`mac`）、`PunctOverride`／`ModPunctOverride`、`PunctuationMap`（依 `ZhuyinLayout` 保護注音鍵與解析自訂標點）、設定檔用的符號集合 `MarkSet`（含擴充至 32 個 ASCII 標點按鍵位元） |
| `core/te-core/src/engine.rs` | 輸入狀態機：模式、Code 模式疊加層與識別字／Vim `Esc`／`CommitRaw` 規則（ADR-0042）、單按 Shift 與 Ctrl 判斷、依 `Keymap` 分派按鍵（全域、候選窗、組字；ADR-0035）、CapsLock、組字單位與游標／編輯（ADR-0014、ADR-0032）、固定選字與就地加刪詞（`selection`、`Shift+←/→+Enter`、`Shift+Delete`；ADR-0033）、左文脈候選重排、掛上詞庫時的轉換顯示、`preedit_with_cursor`（ISSUE-0018）、智慧注音的注音／英文判斷與切分（ADR-0017、ADR-0019、ADR-0021；IBM 等字母聲調鍵的前瞻暫存保護，ADR-0041）、中文標點與動態標點表（ADR-0020、ADR-0023、ADR-0037、ADR-0041）、掛上使用者詞庫的轉換與學習（ADR-0025、ADR-0026、ADR-0027、ADR-0033；英文後面選的詞記在 `<ENG>`，ADR-0046；後面的字記在 `<NEXT>`、改詞裡的字時記整個詞，ADR-0049） |
| `core/te-core/src/code_line.rs` | Code 模式判斷接下來的數字鍵是數字還是注音（ISSUE-0029）：`CodeLine` 記住這一行的引號、註解、標籤與粗體有沒有關，`number_after` 認出前面的運算子、左括號或逗號 |
| `core/te-core/src/code_mode.rs` | 開發者 Code 模式（ADR-0042）：內建常見 IDE／編輯器／終端機清單 `BUILTIN_IDE_APPS`、`CodeModeEntry`、ID 正規化與字尾 `*` 比對、`CodeModeTracker`（工作階段手動覆寫、`code_mode_entry = english` 離場還原，以及純記憶體最多 10 筆最近使用過的 App） |
| `core/te-core/src/game_mode.rs` | 遊戲模式（ADR-0048）：內建遊戲清單 `BUILTIN_GAME_APPS`、Java 版命令列的比對、使用者規則（`game_mode_apps`／`game_mode_exclude_apps`，排除優先；加入時從 `code_mode_apps` 移除）與 `GameModeTracker`（工作階段的手動切換）；遊戲中按鍵的處理在 `engine.rs` |
| `core/te-core/src/zhuyin.rs` | 注音符號、聲調、三套內建 41 鍵注音鍵盤（`standard`、`eten41`、`ibm`）與 `keymaps/<名稱>.ini` 自訂鍵位檔解析／驗證／列舉（ADR-0037）、標準中文標點對照（ADR-0020）與半形對照（ADR-0034）、Ctrl＋符號的全形標點（ADR-0023）、音節組字、音節編碼（`u16`）與字串解析 |
| `core/te-core/src/dict.rs` | 唯讀二進位詞庫：載入時驗證、依讀音查詞、分數；`Builder` 把來源文字與詞對建成詞庫（ADR-0011）。格式第 3 版（相同文字共用詞編號、詞對區段、代名詞併計、數字 `<NUM>` 當前後的詞；格式說明在檔頭）與詞對分數，第 2 版當成沒有數字、第 1 版當成沒有詞對（ADR-0031、ADR-0045） |
| `core/te-core/src/english.rs` | 英文候選的詞表 `EnglishWords`（ADR-0038）：一行一個「層級數字＋詞」，依比對鍵（小寫、去掉撇號）、層級、詞排序，原地二分搜尋前綴範圍；`from_tiers` 從常用到少用的詞表建立，`from_stored` 驗證建置時產生的詞表；`candidates` 依決策 2 合併同一個字的寫法、比較長的字與大小寫變化（`CaseVariants`），最多 `MAX_ENGLISH_CANDIDATES` 個；`first` 只找第一個候選，給英文補全用 |
| `core/te-core/src/wordlist.rs` | 英文詞表 `WordList`：小寫、排序、每行一字的文字，原地二分搜尋、查詢不分大小寫；`from_text` 整理任意文字，`from_static` 驗證建置時產生的詞表（ADR-0019） |
| `core/te-core/src/convert.rs` | 音節 → 詞的最佳切分（unigram 動態規劃，查不到的音節保留注音；`convert_with` 保留使用者選定的詞；`convert_with_user` 結合使用者詞庫衰減權重與上下文覆寫，ADR-0025、ADR-0033；多音節使用者詞／資料包片語以左文脈詞對路徑比較，資料包只補內建詞庫沒有的讀音，ADR-0027）；詞庫有詞對或使用者有上下文覆寫時走每段前 16 個詞的詞圖（ADR-0031）；`convert_with_neighbours` 把前後的數字當成第一個詞之前、最後一個詞之後的詞（ADR-0045），英文後面比對 `<ENG>` 記住的詞（ADR-0046）；記住的單字和詞庫一起比較、後面的字吻合時加分（ADR-0049）；`Lattice` 與 `Conversions` 讓引擎的轉換接著上一次的結果算（ISSUE-0018） |
| `core/te-core/src/user_dict.rs` | 使用者詞庫 `UserDictionary`（ADR-0025）：一般記住的詞與上下文覆寫 `(prev, reading)`（合計上限 10,000 筆；英文後面的 `<ENG>` 只記上下文，ADR-0046；後面的字 `<NEXT>`，ADR-0049）、二次邏輯時鐘衰減權重、`add_custom`（就地加自訂詞）與 `forget_word`（`count = 0` 墓碑；ADR-0033）、兩階段無關順序合併、自訂詞檔與記住的詞檔格式（向下相容 `# te.ime user dictionary 1`）、`open`／`refresh`／`compact`；資料包載入與開關（ADR-0027）；給設定程式與同步外掛的 `forget_learned`、`read_learned_state`、`import_learned`（ADR-0026、ADR-0028）；設定視窗開啟的自訂詞檔 `CustomWordsFile`（建立附說明的檔案、列出沒讀到的行號） |
| `core/te-core/src/user_files.rs` | 使用者詞庫在 te.ime 資料夾裡的檔案（ADR-0025 決策 8）：各行程紀錄 `learned/journal-<行程 ID>.txt` 的附加、`append_custom` 附加 `user-phrases.txt`（ADR-0033）、`learned/lock` 檔案鎖（`hold` 也給設定檔的鎖用）、變更偵測、`words.txt` 取代與 `learned/reset` 讀寫（ADR-0026） |
| `core/te-core/src/settings.rs` | 使用者設定（ADR-0023）：`Settings`（含 `disabled_plugins`、`half_width_punctuation`、`punctuation_toggle_key`、`preset`、`key.*`、候選窗與切換選項、`zhuyin_layout`／`punctuation_preset`／`punct.*`／`mod_punct.*`（ADR-0037、ADR-0041）與開發者 Code 模式的五個 `code_*` 設定（ADR-0042）；各平台預設值）、`settings.ini` 的解析與保留註解的寫回、`SettingsFile`、`reset_*`、`Section`、`Engine::apply_settings`、設定在目前的其他設定下有沒有作用 `Settings::applies`（ADR-0036 決策 9）、供 `te-sync` 使用的本機欄位驗證／保留合併／正規化雜湊輔助函式（`is_valid_key`、`merge_local_keys`、`normalize_for_sync_hash`） |
| `core/te-core/src/settings/transfer.rs` | 設定的匯出與匯入（ADR-0036 決策 7）：`Settings::export`（`# te.ime settings 1`、平台與部分的註解行，所選部分的每一個設定）、`preview_import`（會改變的設定、略過的行、新出現的按鍵問題、其他平台的 `super`、較新的格式）、在鎖內備份後只寫入有變設定的 `import`；設定視窗共用的匯出部分 `export_sections` 與匯入前詢問的文字（`import_question`、`ImportPreview::summary`） |
| `core/te-core/src/plugins.rs` | 外掛（ADR-0027）：列出 te.ime 資料夾 `plugins/` 裡的外掛、解析描述檔 `plugin.ini`（id、種類、檔名與最低版本的檢查）、不能用的原因；測試也讀 repo 裡 `plugins/` 的範例 |
| `core/te-core/src/log_target.rs` | runtime log 分類名稱 |
| `core/te-core/src/panics.rs` | `log_panics`：panic 只把位置寫進紀錄，不寫可能引用輸入內容的訊息（ADR-0053） |
| `core/te-core/tests/golden.rs` | 按鍵序列 → 文件內容與組字區的 golden 測試（含轉換、游標、編輯鍵 `Delete`／`Home`／`End`、`PageUp`／`PageDown`／`Shift+Space` 雙向翻頁、左文脈候選排序、智慧英語切分與讀音提示、裸聲母加 Space（多列注音符號的測試詞庫）、中文標點與開關、使用者詞庫學習／衰減／上下文覆寫／就地加刪詞、資料包、詞 bigram 前後文與數字前後的詞對、英文後面記住的詞、記住的詞看左右文、按鍵設定與候選窗／切換的選項、Mac 鍵盤的風格；ADR-0014～0035、ADR-0039、ADR-0040、ADR-0044～0046、ADR-0049） |
| `core/te-core/tests/damaged.rs` | 以隨機破壞的內容讀設定、匯入檔、按鍵、鍵盤配置、詞檔與整個 te.ime 資料夾：不當機，讀到的東西前後一致 |
| `core/te-core/tests/damage/mod.rs` | 破壞樣本的共用工具；`te-plugin`、`te-sync` 與 Windows 設定程式的測試也引用。`TE_INVARIANT_ROUNDS`、`TE_INVARIANT_SEED` 設定回合數與種子 |
| `core/te-core/tests/panics.rs` | panic 的紀錄有位置、沒有輸入內容 |
| `core/te-core/tests/fixtures/mini-dict.tsv` | golden 測試用的手寫小型詞庫（自編次數，不取自任何詞典或語料；含同音字與超過一頁的候選） |
| `core/te-core/tests/fixtures/mini-context-words.tsv` | golden 測試前後文案例的手寫補充詞（過、的／得、代／帶、散／傘、再／在等，自編次數，不取自任何詞典或語料） |
| `core/te-core/tests/fixtures/mini-pairs.txt` | golden 測試用的手寫詞對，含數字 `<NUM>` 前後的詞（自編次數，不取自任何語料；ADR-0031、ADR-0045） |
| `core/te-core/tests/fixtures/mini-words.txt` | golden 測試用的手寫英文詞表（9 個字，不取自任何詞表；ADR-0019 的切分案例） |
| `core/te-dict/Cargo.toml` | 詞庫工具 crate（lib＋bin，只依賴 `te-core`） |
| `core/te-dict/src/lib.rs` | library：公開匯入程式（供 `te-dict` 指令與 `te-data` 的 build script 共用）、詞對計數與評測模組 |
| `core/te-dict/src/main.rs` | `te-dict` 指令：`build`（來源文字與詞對 → 詞庫）、`lookup`、`convert`、`eval`（評測集的準確度與每鍵延遲）、`import-mcbopomofo`、`count-pairs`（文字 → 詞對檔） |
| `core/te-dict/src/pairs.rs` | 詞對計數：以來源文字的詞與次數做最大機率斷詞、每行開頭當句首、行首行尾的 `<NUM>` 當數字、代名詞併計、加權差剪枝，輸出 `Builder::add_pairs` 讀的詞對檔（ADR-0031、ADR-0045） |
| `core/te-dict/src/mcbopomofo.rs` | 小麥注音資料檔 → 來源文字的匯入規則（`import`、讀目錄的 `import_dir`）與測試（ADR-0012） |
| `core/te-dict/src/eval.rs` | 轉換評測：解析評測集、檢查讀音是否列在詞庫、以大千鍵位逐鍵輸入 `Engine`、整句與字錯誤率、每鍵延遲的百分位數（ADR-0015；可掛使用者詞庫，ADR-0026）；中英混打評測集的解析（全形標點反查按鍵）與分類計分，可掛英文詞表（ADR-0017、ADR-0019、ADR-0020）；兩種評測都可掛使用者詞庫與資料包（`run_with_user`、`run_mixed_with_user`，不記住詞；ADR-0047）；英文段按 ↓ 的延遲、打英文連同補全與 Tab 的延遲（ADR-0038）；學習評測：照使用者的方式修正轉錯的句子，看記不記得住、有沒有帶壞其他句子（ADR-0049） |
| `core/te-data/Cargo.toml` | 內建詞庫 crate（建置依賴 `te-dict`、`te-core`；開發依賴 `te-dict`；`typing` bench；ADR-0013） |
| `core/te-data/build.rs` | 建置時把 `data/mcbopomofo/` 與 `data/bigram/pairs.txt` 匯入並建成內建詞庫第 3 版（寫到 `OUT_DIR` 前先載入驗證）；把 `data/scowl/en_US-50.txt` 轉成小寫、排序的英文詞表；把 size 35／50／60 合成保留大小寫與撇號、以 size 當層級的英文候選詞表 `english.txt`（ADR-0013、ADR-0019、ADR-0031、ADR-0038） |
| `core/te-data/src/lib.rs` | 嵌入詞庫、英文詞表與英文候選詞表；`dictionary()`、`word_list()`、`english_words()` 第一次呼叫時驗證，同一行程共用；以真實資料抽查轉換、同音字選字、智慧注音判斷與切分、中文標點、英文候選的測試 |
| `core/te-data/eval/sentences.tsv` | 轉換評測集：專案自寫的 420 行常用句與詞（`文字<TAB>讀音`，本調、一字一音節；ADR-0015） |
| `core/te-data/eval/learning.tsv` | 學習評測用的句子：專案自寫的常用句，多半是「在／再」「的／得／地」「做／作」這類要靠前後文的字，以及左邊相同、右邊不同的句子（格式同 `sentences.tsv`；ADR-0049、ADR-0050） |
| `core/te-data/eval/mixed.tsv` | 中英混打評測集：專案自寫的英文、中英夾雜、數字、標點共 213 行（`類別<TAB>輸入`，中文寫成 `{文字\|讀音}`，標點以按鍵輸入；ADR-0017、ADR-0020） |
| `core/te-data/tests/eval.rs` | 兩個評測集對內建詞庫：讀音都列在詞庫裡、準確度不低於記錄的數字（中英混打依類別）；英文後面有多種切法時取最常見的音節（ISSUE-0028） |
| `core/te-data/tests/learning.rs` | 學習評測：修正過的句子再打一次、其他句子、連續使用三輪的錯句數不比記錄的數字差，選最長的候選與只改一個字各跑一次（ADR-0049、ADR-0050） |
| `core/te-data/tests/user_words.rs` | 以內建詞庫檢查自訂英文詞（只有字母）：打完按 Space 不切開、混打評測集沒有變差（ISSUE-0028） |
| `core/te-data/tests/invariants.rs` | 以隨機按鍵、設定與切換打內建詞庫，檢查顯示、游標、候選與送出的文字前後一致，沒有吃字或當機；回合數與種子同 `damage/mod.rs` |
| `core/te-data/tests/dev_terms.rs` | `plugins/dev-terms` 資料包對內建資料的檢查：每個字單獨打與夾在中文之間都保持英文；標準、倚天 41、IBM 配置裡沒有字或開頭吃掉讀音；裝了之後兩個評測集不變差（ADR-0047） |
| `core/te-data/tests/applies.rs` | `Settings::applies` 對照引擎：以固定順序的隨機設定與按鍵，確認視窗變灰的設定改了也不影響打字（ADR-0036 決策 9） |
| `core/te-data/benches/typing.rs` | `cargo bench -p te-data`：release 建置的準確度、轉錯的句子、中英混打各類別的結果、每鍵延遲（一般句子、100 音節長組字、掛 10,000 個記住的詞與 10,000 個資料包詞的長組字、所有 1～2 個字母的英文段按 ↓，以及逐鍵打這些英文連同補全再按 Tab），P99 超過 5 ms 就失敗 |
| `core/te-capi/Cargo.toml` | C ABI crate（staticlib `te_ime`） |
| `core/te-capi/cbindgen.toml` | header 產生設定 |
| `core/te-capi/src/lib.rs` | C ABI 實作：常數（含 `TE_KEY_DELETE`～`TE_KEY_PAGE_DOWN`、ADR-0035 的 `TE_KEY_INSERT`～`TE_KEY_CAPS_LOCK`）、`TeKeyEvent`、`TeEngine`（掛上內建詞庫、英文詞表與共用使用者詞庫，ADR-0025；組字區、讀音、英文補全、送出文字、候選與選字鍵標籤、切換通知的開關）、使用者設定（重讀並套用 `disabled_plugins`、套用到引擎、應用程式身分與模式範圍、前端處理的值；ADR-0023、ADR-0027）、設定視窗用的設定編輯器 `TeSettingsEditor` 與外掛清單 `TePluginInfo`（含 `te_settings_editor_plugin_program_path`）、設定編輯器的按鍵（ADR-0035 決策 6、8、10：動作與風格清單 `te_action`、`te_preset`，按鍵檢查 `te_settings_editor_check_all`／`check_keys`／`finding`，顯示標籤 `te_settings_editor_key_label`，設定問題 `te_settings_editor_problem`，重設 `te_settings_editor_reset`／`reset_keys`／`reset_all`）、匯出與匯入（決策 7：`te_settings_editor_export`／`preview_import`／`import`）、清除記住的詞（ADR-0029）、log callback |
| `core/te-capi/include/te_ime.h` | cbindgen 產生的 header（不可手改） |
| `core/te-plugin/Cargo.toml` | 外掛管理指令 crate `te-plugin`（bin；依賴 `te-core`、解 deflate 的 `miniz_oxide`、驗證更新索引簽章的 `ed25519-compact`，Windows 上 windows-rs；ADR-0043 Phase 2–3、ADR-0051） |
| `core/te-plugin/src/main.rs` | `te-plugin` 指令：`catalog`、`install`、`inspect-source`、`install-source`、`list`、`validate-catalog`、`update-channel`、`check-update`、`download-update`、`verify-update`、`verify-update-index`、`--version`，旗標 `--ime-dir`／`--catalog`／`--overwrite`／`--sha256`／`--channel`／`--serials`／`--json`；安裝前比對目錄宣告的 id、種類與版本，裝完替 te.ime 資料夾加上 AppContainer 讀取權限（Windows 以 `#[path]` 共用 `frontends/windows/src/acl.rs`）；官方目錄 404 的說明；含本機 HTTP 的端對端測試 |
| `core/te-plugin/src/catalog.rs` | `catalog.ini` 的解析（`format = 1`、`[plugin.<id>]`、各平台的 `url.*`／`sha256.*`／`size.*`，程式外掛不可用 `url.any`）、非官方目錄的信任降級、目前平台、`min_te_version` 與 SemVer 順序的版本比較（`is_newer`） |
| `core/te-plugin/src/fetch.rs` | 以系統 `curl`（`-q --config -`、`--proto =https`、大小上限）下載到私有暫存資料夾並驗證 SHA-256；`github:owner/repo[@tag]` 與 `https://...zip` 來源的解析（release asset 的 `digest` 或同一個 release 的 `SHA256SUMS`）；測試用的環境變數只在 debug 建置讀取 |
| `core/te-plugin/src/zip.rs` | 不信任內容的 zip 解壓：路徑檢查（Zip Slip、絕對路徑、反斜線、層數、只有大小寫不同的名稱、Windows 保留的檔名）、CRC32、項目數、單檔與總大小、壓縮比上限，解到私有暫存資料夾後檢查描述檔 |
| `core/te-plugin/src/sha256.rs` | SHA-256（只用標準函式庫，含 NIST 測試向量） |
| `core/te-plugin/src/temp.rs` | 私有暫存資料夾：每次建新的（名稱已存在就換一個）、Unix 上權限 0700、drop 時刪除，讓其他帳號無法在 SHA-256 檢查後換掉檔案 |
| `core/te-plugin/src/update.rs` | 更新索引 `update.ini`：先驗 Ed25519 簽章再解析，選出這個平台可以更新的版本，檢查下載頁的網址；測試用的網址與公鑰只在 debug 建置讀取（ADR-0051） |
| `core/te-plugin/src/installer.rs` | 下載 te.ime 的安裝檔到只有自己能讀寫的資料夾、核對大小與 SHA-256；`verify-update` 不連網重新驗證一個下載資料夾，給提升權限的安裝步驟用；`--serials` 時核對並準備安裝後要存的索引序號（ADR-0051） |
| `core/te-plugin/src/background.rs` | `background-update`：給系統排程執行的檢查，每天最多一次、同一版只通知一次，選「自動下載」時先下載安裝檔（ADR-0051 第 3 期） |
| `core/te-plugin/src/plugin_update.rs` | 背景更新外掛：記下從官方目錄安裝的內容，只換來自官方目錄、沒有改過、種類相同而且沒有在執行的外掛（ADR-0051 第 3 期） |
| `core/te-plugin/src/state.rs` | 這台裝置的更新來源、「自動更新」的選擇、上次背景檢查與通知過的版本、從官方目錄安裝的外掛、讀過的索引序號，存在 te.ime 資料夾的 `updates.ini`，以 `updates.lock` 排隊寫入；安裝步驟另有自己的序號檔；拒絕比上次舊的索引（ADR-0051） |
| `core/te-plugin/update-keys.txt` | 可以簽更新索引的公鑰，編進 `te-plugin`，`scripts/update-index.py` 也讀它 |
| `core/te-plugin/update-keys-dev.txt` | 可以簽開發版索引的公鑰，用法同上；不可和 `update-keys.txt` 重複 |

## 前端

| 路徑 | 用途 |
| --- | --- |
| `frontends/ibus/CMakeLists.txt` | IBus engine 建置與安裝（含圖示 `ibus-teime.svg`） |
| `frontends/ibus/data/teime.xml.in` | IBus component 描述（安裝到 `share/ibus/component`；含圖示與設定程式 `<setup>` 的路徑） |
| `frontends/ibus/src/main.c` | 程式進入點：`--ibus`、`--version`、註冊 factory |
| `frontends/ibus/src/engine.h` | `TeIbusEngine` GObject 宣告 |
| `frontends/ibus/src/engine.c` | IBus 的按鍵送進核心（轉換在 `frontends/linux/keys/`）、組字顯示、讀音提示與英文補全（auxiliary text）、送出、取得焦點時讀設定、屬性選單（中英模式、「設定…」啟動設定程式）、log 轉接 |
| `frontends/fcitx5/CMakeLists.txt` | Fcitx5 addon 建置與安裝（隱藏核心符號；含圖示 `fcitx-teime.svg`）、設定描述與按鍵轉換的測試（`add_test`） |
| `frontends/fcitx5/teime-addon.conf.in` | addon 設定範本（`Configurable=True`） |
| `frontends/fcitx5/teime.conf` | 輸入法項目設定（`Configurable=True`） |
| `frontends/fcitx5/src/teime.h` | addon 類別宣告；`getConfig` 回傳 `config.h` 的設定 |
| `frontends/fcitx5/src/config.h` | 給 Fcitx5 設定工具的設定：只有一個 `ExternalOption`，按「設定」執行 te.ime 的設定程式（ADR-0030 決策 4） |
| `frontends/fcitx5/src/config_test.cpp` | 檢查設定工具經 D-Bus 讀到的描述：只有一個 External 選項、指向設定程式 |
| `frontends/fcitx5/src/fcitx_key.h` | `fcitx::KeyEvent` 轉成核心的按鍵：用沒有正規化的 `rawKey()`（ISSUE-0025），對照表在 `frontends/linux/keys/` |
| `frontends/fcitx5/src/key_event_test.cpp` | 以真的 `fcitx::KeyEvent` 經過核心，檢查 Shift＋字母、Caps Lock 與 Shift＋Tab 等的結果 |
| `frontends/fcitx5/src/teime.cpp` | Fcitx5 每個輸入情境的引擎、組字顯示、讀音提示與英文補全（`setAuxUp`）、啟用時讀設定（以應用程式名稱辨識應用程式）、狀態區的中英模式與「te.ime 設定…」（`fcitx::startProcess` 啟動設定程式）、log 轉接 |
| `frontends/linux/te-ime.svg` | IBus 與 Fcitx5 的輸入法圖示（深色圓角方塊上的白色「te」，幾何同 Windows 的 `build/icon.rs`）；兩個套件各以不同檔名安裝到 `share/icons/hicolor/scalable/apps` |
| `frontends/linux/keys/CMakeLists.txt` | 按鍵轉換的靜態函式庫 `teime_key_event` 與測試（`add_test`）；只用 xkbcommon 的標頭檔，不連結它 |
| `frontends/linux/keys/key_event.h` | `te_linux_key_event`：X keysym、字元與修飾鍵轉成核心的 `TeKeyEvent`，IBus、Fcitx5 與設定視窗共用 |
| `frontends/linux/keys/key_event.c` | X keysym 對照表（具名鍵、F 鍵、數字鍵盤、左右修飾鍵、`ISO_Left_Tab`） |
| `frontends/linux/keys/key_event_test.c` | 對照表的測試 |
| `frontends/linux/settings/CMakeLists.txt` | Linux 設定程式（GTK ≥ 4.10）、選項、同步與外掛目錄模型的靜態函式庫（含 `sync_model.c`、`catalog_model.c`）與測試（`add_test`）；IBus 套件裝成 `libexec/ibus-setup-teime` 加上 `ibus-setup-teime.desktop` 與 `libexec/ibus-teime-plugin`，Fcitx5 套件裝成 `libexec/te-ime-fcitx5-settings` 與 `libexec/te-ime-fcitx5-plugin`（`te-plugin` 改名；ADR-0030、ADR-0043） |
| `frontends/linux/settings/choices.h` | 選項表的介面：列的種類（分頁、標題、清單、按鍵列、匯出與匯入、重設、更新等）、選項、`te_settings_rows`、`te_row_entries`、`te_finding_text`、`te_problem_line`、`te_plugin_title` |
| `frontends/linux/settings/choices.c` | 五個分頁的選項表（同 Windows、macOS，沒有字級；IBus 的「每個輸入框分開」）、自訂的毫秒數插在正確位置、核心產生的按鍵名稱、按鍵風格與選字鍵、檢查結果與設定問題的文字、外掛標題；不依賴 GTK 與 GLib（ADR-0036） |
| `frontends/linux/settings/choices_test.c` | 選項表、`sync_model` 與 `catalog_model` 的測試：每個值核心都接受、核心列出的按鍵風格（`pc`、`mac`）、自訂數字與選字鍵的位置、按鍵名稱、分頁對應核心的部分、「設定檔」四個按鈕的順序、「更新」的位置、IBus 的說法、檢查結果與設定問題的文字、外掛標題、`te_sync_parse_*_json` 與 `local_settings` 拆分／合併檢查、`te_catalog_parse_*_json` 與過長文字在字元邊界截斷（暫存的 `XDG_CONFIG_HOME`） |
| `frontends/linux/settings/sync_model.h` | Linux 設定程式的 `te-sync` JSON 資料結構、本機欄位快速清單／排程選項與純 C 解析介面（不依賴 GTK／GLib） |
| `frontends/linux/settings/sync_model.c` | `te-sync --json` 各回應的純 C JSON 解析、`local_settings` 拆分／驗證合併與摘要文字格式化（零第三方依賴） |
| `frontends/linux/settings/sync_dialog.h` | Linux 設定視窗「設定同步…」Modal 對話框進入點（`te_sync_dialog_show`） |
| `frontends/linux/settings/sync_dialog.c` | GTK 4「設定同步…」Modal 對話框：非同步 `GSubprocess`＋`GCancellable`、停用提示、共用資料夾／自架 hub 設定精靈、同步開關、6 項快速與進階 `local_settings` 勾選及開關、`autostart` 排程與停止同步的確認 |
| `frontends/linux/settings/catalog_model.h` | Linux 設定程式的 `te-plugin --json` 資料結構（目錄、安裝結果、第三方來源的檢視、更新檢查）、官方目錄網址與純 C 解析介面（不依賴 GTK／GLib） |
| `frontends/linux/settings/catalog_model.c` | `te-plugin --json` 回應的純 C JSON 解析（固定長度欄位只在字元邊界截斷）、來源／種類／狀態標籤、目錄列與詳細資料的文字、更新檢查結果的文字 |
| `frontends/linux/settings/catalog_dialog.h` | Linux 設定視窗「外掛目錄…」Modal 對話框進入點（`te_catalog_dialog_show`），以及要執行的 `te-plugin`（`te_plugin_program`） |
| `frontends/linux/settings/catalog_dialog.c` | GTK 4 外掛目錄對話框：非同步 `GSubprocess`＋`GCancellable` 呼叫 `te-plugin`、官方與自訂目錄、安裝與更新前的確認、第三方來源先檢視再以同一個 SHA-256 安裝；release 建置只執行和設定程式裝在一起的 `te-plugin`（ADR-0043） |
| `frontends/linux/settings/key_rows.h` | 「按鍵」分頁每個動作一列的介面：建立、掛上視窗、停止錄製、更新顯示 |
| `frontends/linux/settings/key_rows.c` | 按鍵列（ADR-0036 決策 2～4）：核心的標籤與檢查結果、錄製（視窗 capture 階段的按鍵、按住的鍵等放開才結束）、「其他…」選單、改過才顯示的還原、加入前的詢問 |
| `frontends/linux/settings/transfer.h` | 「匯出…」與「匯入…」的進入點（`te_export_settings`、`te_import_settings`） |
| `frontends/linux/settings/transfer.c` | 匯出與匯入設定（ADR-0036 決策 7）：選擇匯出內容的視窗、非同步的 `GtkFileDialog`、匯入前的詢問（內容可以捲動，由檢查過檔案的那個編輯器匯入） |
| `frontends/linux/settings/update_rows.h` | 「更新」區塊的介面：版本列、檢查結果、「自動更新」選單、打開視窗後的詢問與檢查、外掛更新後重新整理 |
| `frontends/linux/settings/update_rows.c` | 「更新」區塊：按下（或開啟「自動更新」後打開視窗時）非同步執行 `te-plugin check-update`、結果列與「開啟下載頁」「外掛目錄…」、檢查後把焦點還給按鈕、GTK 4.14 起通知螢幕報讀；「自動更新」的詢問、選單與先後順序：先啟用 timer 才記下選擇，關閉時相反（ADR-0051） |
| `frontends/linux/settings/schedule.h` | 檢查更新的 systemd 使用者 timer 的介面：能不能用、啟用與停用的指令 |
| `frontends/linux/settings/schedule.c` | 只有裝好的那一份、系統由 systemd 啟動時才能用；IBus 與 Fcitx5 各自的 timer 名稱（ADR-0051） |
| `frontends/linux/settings/background.h` | timer 執行的背景檢查的介面（`te_background_run`） |
| `frontends/linux/settings/background.c` | 執行 `te-plugin background-update`（計量付費的連線加 `--metered`），有新版時以 `org.freedesktop.Notifications` 通知，等到按下去或 4 小時，按下後換成設定視窗（ADR-0051） |
| `frontends/linux/settings/update.service.in` | 檢查更新的 systemd 使用者 service 範本；IBus 與 Fcitx5 套件各裝一份 |
| `frontends/linux/settings/update.timer.in` | 每 4 小時執行一次的 timer 範本；套件不啟用它，由設定視窗啟用 |
| `frontends/linux/settings/window.h` | 設定視窗的介面：`te_settings_window_present` |
| `frontends/linux/settings/window_internal.h` | `window.c`、`key_rows.c` 與 `transfer.c` 共用的視窗狀態、存檔、重讀、訊息與詢問對話框 |
| `frontends/linux/settings/window.c` | GTK 4 設定視窗：`GtkStack` 與側欄的五個分頁、分組的列、下拉選單與開關（改了就經 `te_settings_editor_*` 存檔）、設定問題的提示列、「匯出…」「匯入…」（`transfer.c`）、重設按鍵與全部重設的確認、清除記住的詞的確認、外掛開關與 `sync` 外掛「設定同步…」按鈕、「外掛目錄…」按鈕（兩者關閉後都重讀設定檔）、以預設的應用程式開啟設定檔與外掛資料夾；視窗變成作用中時重讀設定檔、就地更新控制項（ADR-0034、ADR-0036、ADR-0043） |
| `frontends/linux/settings/main.c` | 進入點：`--version` 與 `--background-update`（不需要畫面）、核心 log 轉到 GLib、單一執行個體的 `GtkApplication`、依程式名稱分辨 IBus 或 Fcitx5 |
| `frontends/linux/settings/ibus-setup-teime.desktop.in` | GNOME 設定開啟 IBus 輸入來源設定時找的 desktop 檔（`NoDisplay`） |
| `frontends/macos/Package.swift` | SwiftPM 設定（不使用 `.xcodeproj`）：`CTeIME`、`HintLayout`、`KeyMapping`、`SettingsModel`、`TeIME`、`HintLayoutTests`、`KeyMappingTests`、`SettingsModelTests` |
| `frontends/macos/build.sh` | 建置 Rust 核心、`te-plugin` 與 Swift，組成 `.app`（含授權檔、在地化名稱、建置時畫的圖示，`te-plugin` 放在 `Contents/Helpers/`）、ad-hoc 簽章（helper 先簽、再以 `--deep` 檢查）、選用安裝 |
| `frontends/macos/make-icon.swift` | 建置時畫輸入方式的 template 圖示 `MenuIcon.pdf`（22×16 pt，和系統的輸入方式徽章同大小）與 `.app` 的圖示 `AppIcon.icns`（10 種尺寸，配 `CFBundleIconFile`） |
| `frontends/macos/package.sh` | 把 `TeIME.app` 包成安裝到 `/Library/Input Methods` 的 `.pkg`（不可搬移、未簽章；檢查 `Info.plist` 版本與 `Cargo.toml` 一致；ADR-0016） |
| `frontends/macos/install-update.sh` | 以系統管理員身分安裝下載好的新版：複製到只有 root 能讀寫的資料夾、以 `te-plugin verify-update` 重新驗證，再執行 `installer`，成功後記下索引的序號；放在 `.app` 的 `Contents/Resources/`，由設定視窗呼叫（ADR-0051） |
| `frontends/macos/Resources/Info.plist` | IMK 輸入法 bundle 設定（含圖示標籤「te」與圖示檔名；`LSUIElement`，才能顯示設定視窗，ADR-0029） |
| `frontends/macos/Resources/en.lproj/InfoPlist.strings`、`frontends/macos/Resources/zh-Hant.lproj/InfoPlist.strings` | 輸入方式的顯示名稱「te.ime 注音」（沒有時系統設定與選單列顯示 input mode ID） |
| `frontends/macos/Sources/CTeIME/module.modulemap` | 把 `te_ime.h` 匯入 Swift |
| `frontends/macos/Sources/TeIME/main.swift` | 啟動 `IMKServer` 與背景的更新檢查 |
| `frontends/macos/Sources/HintLayout/HintLayout.swift` | 不依賴 AppKit 的彈出視窗幾何：候選頁的列標（核心給的選字鍵）、UTF-8 游標換成 UTF-16、靠近文字的位置與螢幕夾限、候選清單的版面（列、強調色膠囊、分隔線、捲動指示）與點選列 |
| `frontends/macos/Sources/TeIME/InputController.swift` | IMK 控制器：按鍵處理、組字與游標、讀音提示框（沒有讀音時顯示英文補全）、候選窗與滑鼠點選、模式切換通知、送出、啟用時讀設定（以 bundle ID 當 App 身分，字級乘上 `font_scale`）、輸入法選單的「設定…」 |
| `frontends/macos/Sources/TeIME/HintPanel.swift` | 讀音提示框、候選窗、模式切換徽章的浮動面板，樣式照 macOS 的注音輸入法（系統毛玻璃材質、淡入淡出；不搶焦點、系統動態色、限制在螢幕可見範圍） |
| `frontends/macos/Sources/KeyMapping/AnsiKeyMap.swift` | 47 個 `kVK_ANSI_*` 實體鍵碼對 US ANSI 字元的直接對照，修正非 ANSI（如 JIS）Mac 鍵盤上的符號錯位（ADR-0041） |
| `frontends/macos/Tests/KeyMappingTests/AnsiKeyMapTests.swift` | `AnsiKeyMap` 與 `Carbon.HIToolbox` 常數的 XCTest（`swift test`） |
| `frontends/macos/Sources/TeIME/KeyRecorder.swift` | 設定視窗的錄製框（ADR-0036 決策 4）：不是文字欄位的 `NSView` 與「取消」、錄製期間的本機事件監聽（按鍵放開後才算錄完）、`InputController` 用來停止處理按鍵的狀態 |
| `frontends/macos/Sources/TeIME/KeyMapper.swift` | `NSEvent` → `TeKeyEvent`（經 `AnsiKeyMap` 對齊實體鍵位、含所有修飾鍵與左右邊的 `flagsChanged`、F1–F20、Help 鍵當 Insert） |
| `frontends/macos/Sources/TeIME/CoreEngine.swift` | 核心引擎的 Swift 包裝（組字與 UTF-16 游標、讀音、英文補全、候選頁、模式、讀設定） |
| `frontends/macos/Sources/TeIME/Log.swift` | os_log 轉接 |
| `frontends/macos/Tests/HintLayoutTests/HintLayoutTests.swift` | `HintLayout` 的 XCTest（`swift test`，CI 的 macOS job） |
| `frontends/macos/Sources/SettingsModel/SettingsChoices.swift` | 不依賴 AppKit 的設定視窗選項：設定檔的名稱、五個分頁與其工具列圖示、還原上次的分頁、視窗高度的計算、每個清單的文字與值、設定檔寫了不在清單裡的數字或選字鍵時插入清單、檢查結果與設定問題的文字、標點的 VoiceOver 名稱、外掛首頁網址的檢查（ADR-0029、ADR-0036） |
| `frontends/macos/Sources/SettingsModel/SyncModel.swift` | 不依賴 AppKit 的 `te-sync --json` `Codable` 模型、快速本機欄位／排程選項清單與 `local_settings` 拆分／驗證合併及摘要文字 |
| `frontends/macos/Sources/SettingsModel/CatalogModel.swift` | 不依賴 AppKit 的 `te-plugin --json` `Codable` 模型、來源／種類／狀態標籤、大小文字與安裝確認文字 |
| `frontends/macos/Sources/SettingsModel/UpdateModel.swift` | 不依賴 AppKit 的更新檢查、更新來源、「自動更新」與下載結果的解析、顯示文字與通知的內容、執行安裝步驟的指令、安裝錯誤的判讀，以及下載頁網址的檢查（ADR-0051） |
| `frontends/macos/Sources/TeIME/SettingsFilePanels.swift` | 匯出與匯入設定的檔案面板（ADR-0036 決策 7）：`NSSavePanel` 與選擇匯出內容的 accessory view、`NSOpenPanel`，都以 sheet 開啟 |
| `frontends/macos/Sources/TeIME/SettingsStore.swift` | 設定視窗的資料：經 C ABI 的 `te_settings_editor_*` 讀寫設定（改了就存）、各動作的鍵（核心的標籤）與檢查結果、錄製與加入、移除、還原按鍵、設定問題、重設按鍵與全部重設、匯出與匯入、外掛清單／執行檔路徑與開關、清除記住的詞、用「文字編輯」開啟設定檔、開啟外掛資料夾 |
| `frontends/macos/Sources/TeIME/SyncClient.swift` | 以背景 `Task.detached` 與 `Process` 非同步呼叫 `te-sync`（經 stdin 傳遞秘密、同時抽空 stdout/stderr 避免 deadlock） |
| `frontends/macos/Sources/TeIME/SyncSettingsView.swift` | SwiftUI「設定同步…」sheet：停用提示、共用資料夾（`NSOpenPanel`）／自架 hub 設定精靈、同步開關、6 項快速與進階 `local_settings` 開關、`autostart` 排程與停止同步的確認；讀不到狀態只寫在視窗裡，按下的操作失敗才跳提示 |
| `frontends/macos/Sources/TeIME/PluginCatalogClient.swift` | 在背景以 `Process` 呼叫 `.app` 內的 `Contents/Helpers/te-plugin`（同時抽空 stdout／stderr；release 建置不讀 `TE_PLUGIN_BIN`） |
| `frontends/macos/Sources/TeIME/UpdateChecker.swift` | 設定視窗「更新」區塊的狀態；按下（或開啟「自動更新」後打開視窗時）才檢查，結果送給 VoiceOver；「自動更新」的選擇與通知權限的狀態 |
| `frontends/macos/Sources/TeIME/UpdateNotifier.swift` | 輸入法行程裡的背景更新檢查：每 4 小時執行 `te-plugin background-update`（沒有網路時等連上，計量付費的連線加 `--metered`），有新版時送系統通知，按下後開啟設定視窗（ADR-0051） |
| `frontends/macos/Sources/TeIME/Announcement.swift` | 把文字交給 VoiceOver 念出 |
| `frontends/macos/Sources/TeIME/FocusScroller.swift` | 用 Tab 移動焦點時，把頁面捲到有焦點的控制項；設定視窗與三個 sheet 都用 |
| `frontends/macos/Sources/TeIME/PluginCatalogView.swift` | SwiftUI「外掛目錄…」sheet：官方與自訂目錄、外掛清單與詳細資料、安裝與更新前的確認、第三方來源先檢視再以同一個 SHA-256 安裝（ADR-0043） |
| `frontends/macos/Sources/TeIME/AppPickerSupport.swift` | macOS Code 模式 `.app` 選擇器與執行中 App 讀取工具（ADR-0042） |
| `frontends/macos/Sources/TeIME/SettingsView.swift` | SwiftUI 的設定畫面外框：放目前分頁的捲動區並回報高度、清除記住的詞、兩種重設、外掛安裝／移除與匯入的確認、沒有 sheet 時的錯誤訊息、「App 清單…」「設定同步…」「外掛目錄…」的 `.sheet` 與重載（ADR-0036、ADR-0043） |
| `frontends/macos/Sources/TeIME/SettingsCodeApps.swift` | Code 模式 App 規則的 sheet：規則清單與內建清單；「＋」選單（選擇 App、執行中與最近使用的 App、輸入 Bundle ID）、「－」與 Delete 鍵移除、下方的「規則」選單、拖放 App |
| `frontends/macos/Sources/TeIME/SettingsDictionaryPage.swift` | 設定視窗的詞庫分頁：記住的詞、自訂詞檔、智慧判斷、英文候選 |
| `frontends/macos/Sources/TeIME/SettingsGeneralPage.swift` | 設定視窗的「一般」分頁：中英切換、模式、Code 模式（含開啟 App 清單）、外觀、更新、設定檔的匯出匯入與重設 |
| `frontends/macos/Sources/TeIME/SettingsKeysPage.swift` | 設定視窗的按鍵分頁：按鍵風格與鍵盤配置、按鍵列（還原、錄製、「其他…」）與加入前的詢問、重設按鍵 |
| `frontends/macos/Sources/TeIME/SettingsPluginsPage.swift` | 設定視窗的外掛分頁：外掛清單與開關、從資料夾安裝（含拖放）、移除、「外掛目錄…」與「設定同步…」按鈕 |
| `frontends/macos/Sources/TeIME/SettingsProblems.swift` | 設定視窗每個分頁最上方的設定問題區段：摘要、「查看…」與開啟設定檔的提示 |
| `frontends/macos/Sources/TeIME/SettingsPunctuationPage.swift` | 設定視窗的標點分頁 |
| `frontends/macos/Sources/TeIME/SettingsRows.swift` | 設定視窗各分頁共用的選單、開關、按鈕與名稱旁的標記、外掛首頁連結（後兩個外掛目錄也用），以及顯示錯誤訊息的 modifier |
| `frontends/macos/Sources/TeIME/SettingsSheetFrame.swift` | 設定視窗三個 sheet 共用的外框：標題、內容，以及下方的「關閉」列（含進行中指示），可調整大小 |
| `frontends/macos/Sources/TeIME/SettingsWindowController.swift` | 輸入法行程裡唯一的設定視窗：工具列切換分頁（記住上次的分頁）、視窗高度跟著分頁（記住使用者拉的高度與位置）；每次開啟、取得焦點時，以及按鍵或選單切換全形／半形時重讀設定檔，移到最前面；第一次開啟時問「自動檢查更新？」，從通知開啟時捲到「更新」區塊；建立「檔案」（⌘W 關閉）與「編輯」選單，欄位才能用 Cmd+V 等快捷鍵 |
| `frontends/macos/Tests/SettingsModelTests/SettingsChoicesTests.swift` | `SettingsModel` 的 XCTest（`swift test`） |
| `frontends/macos/Tests/SettingsModelTests/SyncModelTests.swift` | `SyncModel` 的 JSON 解析與 `local_settings` helpers XCTest（`swift test`） |
| `frontends/macos/Tests/SettingsModelTests/CatalogModelTests.swift` | `CatalogModel` 的 JSON 解析、標籤與確認文字 XCTest（`swift test`） |
| `frontends/macos/Tests/SettingsModelTests/UpdateModelTests.swift` | `UpdateModel` 的 JSON 解析、顯示文字、通知的內容、下載頁網址與安裝指令的環境 XCTest（`swift test`） |
| `frontends/macos/Tests/InstallUpdateTests/InstallUpdateTests.swift` | 以替身的 `te-plugin` 與 `installer` 測試 `install-update.sh`（`swift test`） |
| `frontends/windows/Cargo.toml` | Windows TSF 前端 crate（cdylib `teime.dll`；windows-rs 只在 Windows 啟用） |
| `frontends/windows/build.rs` | MSVC 連結時套用 `teime.def`，並把建置時畫出的 profile 圖示資源（`.res`）交給連結器內嵌進 DLL；非 MSVC 目標略過 |
| `frontends/windows/build/icon.rs` | 建置時以程式畫出 profile 圖示（不用字型的「te」、深色圓角方塊，9 個尺寸），產生 `.res`（內嵌）與 `.ico`（預覽）；只供 `build.rs` 使用，不進 DLL |
| `frontends/windows/teime.def` | DLL 匯出表（COM 進入點標為 PRIVATE） |
| `frontends/windows/build.ps1` | 建置 x64 與 x86 的 `teime.dll` 到 `dist/windows/<arch>/`、x64 的設定程式 `te-settings.exe` 與外掛管理指令 `te-plugin.exe` 到 `dist/windows/`，授權檔放進 `dist/windows/` |
| `frontends/windows/install.ps1` | 安裝到 Program Files（含授權檔，從 repo 的 `dist/windows/` 或發佈 zip 的同一個資料夾取檔）、安裝設定程式、`te-plugin.exe` 與開始功能表的「te.ime 設定」捷徑、以 regsvr32 註冊並加入使用者的鍵盤清單、登記到「已安裝的應用程式」（ADR-0056），任何一步失敗就恢復原本的檔案與註冊，結束時列出仍載入舊 DLL 的應用程式；`-Uninstall` 移除；`-Update` 給設定視窗的更新用，只換檔案與註冊（ADR-0051） |
| `frontends/windows/package.ps1` | 把 `build.ps1` 的產出（含 `te-plugin.exe`）、授權檔、`install.ps1` 與 `package/` 的檔案包成 `dist/te.ime-<版本>-windows.zip`（ADR-0016）；執行檔需要 C 執行階段的 DLL 時停止（ISSUE-0030） |
| `frontends/windows/package/` | 發佈 zip 裡給使用者的檔案：`install.cmd`、`uninstall.cmd`（要求系統管理員權限後執行 `install.ps1`；`uninstall.cmd` 也會安裝，ADR-0056）、`README.txt`（安裝說明，打包時填入版本） |
| `frontends/windows/src/lib.rs` | 模組宣告；鍵位對應以外的模組只在 Windows 編譯 |
| `frontends/windows/src/keymap.rs` | virtual-key → `KeyEvent`（US 鍵位、左右 Shift／Ctrl／Alt／Windows 鍵、F1–F24、Insert、數字鍵盤）與測試 |
| `frontends/windows/src/com.rs` | DLL 進入點、class factory、panic 攔截（`guard`）、`Apartment` 包裝 |
| `frontends/windows/src/guids.rs` | CLSID、profile、模式 compartment、組字顯示屬性的 GUID 與語言代碼 |
| `frontends/windows/src/register.rs` | `regsvr32` 註冊：COM 伺服器、TSF profile、類別 |
| `frontends/windows/src/replay.rs` | IMM32 應用程式裡結束組字的快捷鍵與括號：排在送出的文字後面補送給應用程式（ISSUE-0022） |
| `frontends/windows/src/sdl.rs` | 問 SDL 3 應用程式現在有沒有開著文字輸入，遊戲模式用它判斷是不是在遊戲中（ISSUE-0021） |
| `frontends/windows/src/edit.rs` | edit session 與組字操作（送出、顯示、清除、結束、組字底線）、組字與游標的螢幕位置 |
| `frontends/windows/src/tip.rs` | TSF text service：引擎（掛上內建詞庫與英文詞表）、取得焦點時套用設定（模式範圍、預設模式、字級）、啟用、按鍵過濾與處理、讀音提示（沒有讀音時顯示英文補全）、焦點、組字終止、模式與開關 compartment（系統不提供共用的模式時沿用最後的，ISSUE-0032）、選單的動作、顯示屬性 provider、`ITfFnConfigure`（交給 `launch.rs`） |
| `frontends/windows/src/compartment.rs` | 整數 compartment 的讀寫（模式、鍵盤開關、停用旗標） |
| `frontends/windows/src/variant.rs` | `VT_I4` VARIANT 的建立與讀取 |
| `frontends/windows/src/display.rs` | 組字底線的顯示屬性（info、列舉、atom、套用與清除） |
| `frontends/windows/src/hint.rs` | 讀音提示框、候選窗（列前是核心給的選字鍵）與模式切換通知的浮動視窗（字級可調、不搶焦點、依主題配色、限制在螢幕工作區） |
| `frontends/windows/src/langbar.rs` | 工作列輸入指示器的中／英按鈕（`GUID_LBI_INPUTMODE`）：左鍵切換、右鍵選單（含開啟設定程式）、輸入法關閉時的顯示、焦點變動時重新同步 |
| `frontends/windows/src/icon.rs` | 執行時繪製的中／英圖示（依工作列深淺色與 DPI）、讀取主題設定與登錄值 |
| `frontends/windows/src/logger.rs` | runtime log：寫到 `OutputDebugString`，等級來自目前使用者登錄值 `LogLevel`，DLL 不寫檔 |
| `frontends/windows/src/settings.rs` | 行程共用的 `SettingsFile` 與使用者詞庫：以 `KF_FLAG_NO_PACKAGE_REDIRECTION` 找 `%APPDATA%\te.ime\settings.ini`（AppContainer 裡也是使用者的資料夾）；使用者詞庫從同一個資料夾開啟（AppContainer 裡不存檔、套用 `disabled_plugins`），第一次建立 `learned` 資料夾時替整個 te.ime 資料夾加上可繼承的 AppContainer 讀取權限（ADR-0026），取得焦點時一併重讀（ADR-0025）；按鍵與選單切換全形／半形時寫入 `chinese_punctuation`（AppContainer 裡不寫，ADR-0034） |
| `frontends/windows/src/acl.rs` | 替檔案或資料夾加上 ALL APPLICATION PACKAGES／ALL RESTRICTED APPLICATION PACKAGES 的讀取權限（資料夾可設為繼承）；DLL、設定程式與 `te-plugin` 共用（後兩者以 `#[path]` 引用） |
| `frontends/windows/src/launch.rs` | 開啟設定程式：DLL 上一層資料夾有 `te-settings.exe`、不在 AppContainer 裡才可用；交給 `explorer.exe` 啟動，不繼承所在應用程式的 MSIX 封裝與權限；`ITfFnConfigure` 的實作與 class factory 用的小物件 `Configure`（ADR-0023） |
| `frontends/windows/settings/Cargo.toml` | 設定程式 crate `te-windows-settings`（bin `te-settings`；只用 windows-rs，ADR-0023） |
| `frontends/windows/settings/build.rs` | MSVC 連結時嵌入 manifest，並共用 `../build/icon.rs` 畫出的圖示資源 |
| `frontends/windows/settings/te-settings.manifest` | common controls 6、Windows 10 相容性、per-monitor DPI v2 |
| `frontends/windows/settings/src/main.rs` | 程式進入點（不開主控台視窗）；以 `#[path]` 共用 DLL 的 `src/keymap.rs`（錄製按鍵和打字時的轉換相同）；`--apply-update` 時不開視窗，只執行 `update_install.rs` 的安裝步驟 |
| `frontends/windows/settings/src/choices.rs` | 設定視窗的文字、五個分頁與每一列（ADR-0036 決策 1）、選項和 `Settings` 的對應、按鍵列的標籤與檢查結果的文字、加入按鍵前詢問的文字（判斷在核心的 `keyedit.rs`）、設定問題的文字（匯入摘要的文字在核心的 `transfer.rs`）、按鈕的命令、外掛勾選框／執行檔驗證與 `disabled_plugins` 的對應與測試（不依賴 Win32） |
| `frontends/windows/settings/src/controls.rs` | 設定視窗與對話框共用的控制項操作：縮放、讀寫文字、勾選、顯示與啟用 |
| `frontends/windows/settings/src/modal.rs` | 自製對話框共用的部分（ADR-0036 決策 9）：建立視窗與控制項、字型與縮放、邊界與間距、輔助使用名稱、訊息迴圈、高對比佈景的文字色與底色、訊息框與詢問 |
| `frontends/windows/settings/src/focus.rs` | 記住視窗裡最後的鍵盤焦點，切回來、關掉對話框或控制項不能用時還原，更新進行中先留在視窗（ADR-0036 決策 9） |
| `frontends/windows/settings/src/schedule.rs` | 「自動更新」的工作排程：以 `schtasks` 建立、核對與刪除這個帳號自己的 `te.ime\update-<SID>`，每 4 小時執行 `te-settings.exe --background-update`（ADR-0051 第 3 期） |
| `frontends/windows/settings/src/notice.rs` | 排程執行的部分：判斷計量付費的連線、執行 `te-plugin background-update`，有新的版本時以 `Shell_NotifyIcon` 通知，按下後開啟設定視窗（ADR-0051 第 3 期） |
| `frontends/windows/settings/src/update_row.rs` | 「更新」區塊的狀態：檢查、下載、安裝、更新來源與自動更新各階段顯示的文字與按鈕，和測試（不依賴 Win32，ADR-0051） |
| `frontends/windows/settings/src/update_install.rs` | 安裝下載好的新版：設定視窗以 UAC 啟動的那一端，以及具有系統管理員權限的步驟（複製到只有系統管理員能開啟的資料夾、以 `te-plugin` 重新驗證、執行新套件的 `install.ps1 -Update`、記下索引的序號），和測試（ADR-0051） |
| `frontends/windows/settings/src/dialogs.rs` | 自製對話框的位置（疊在設定視窗中央、不超出工作區）；用預設的應用程式開啟檔案、資料夾與網頁；系統對話框：選擇匯出內容的 task dialog、`IFileSaveDialog`／`IFileOpenDialog`（設定檔、外掛／同步資料夾與 `.exe`/`.lnk` 選擇）、按鍵列「其他…」的選單（ADR-0036 決策 3、7） |
| `frontends/windows/settings/src/code_apps.rs` | Windows 設定程式「應用程式清單…」Modal 對話框，Code 模式與遊戲模式共用：結構化規則清單、執行中視窗清單、`.exe`/`.lnk` 選擇、名稱的檢查與內建清單檢視（ADR-0042、ADR-0048） |
| `frontends/windows/settings/src/sync_client.rs` | `te-sync --json` 平台中立 JSON 解析、快速／進階 `local_settings` 拆分與驗證合併、單元測試及 Windows `CREATE_NO_WINDOW` 子行程呼叫器 |
| `frontends/windows/settings/src/sync_dialog.rs` | Windows 設定程式「設定同步…」Modal 對話框：背景執行緒＋`WM_APP + 1`、遮罩密碼輸入、資料夾／自架 hub 精靈、4 項同步開關、6 項快速與進階 `local_settings`、排程設定與停止同步的確認 |
| `frontends/windows/settings/src/catalog_client.rs` | `te-plugin --json` 的平台中立 JSON 解析、目錄列與安裝確認文字、更新來源、更新檢查與下載結果的解析與文字、單元測試，以及 Windows 上以 `CREATE_NO_WINDOW` 呼叫和設定程式放在一起的 `te-plugin.exe`（release 建置不讀 `TE_PLUGIN_BIN`） |
| `frontends/windows/settings/src/catalog_dialog.rs` | Windows 設定程式「外掛目錄…」Modal 對話框：背景執行緒＋`WM_APP` 訊息（訊息框開著時收到的結果改由計時器稍後處理，不丟掉）、官方與自訂目錄、安裝與更新前的確認、第三方來源先檢視再以同一個 SHA-256 安裝（ADR-0043） |
| `frontends/windows/settings/src/record.rs` | 錄製按鍵的子視窗（ADR-0036 決策 4）：自己的視窗類別、`WM_GETDLGCODE` 要所有按鍵、沒有輸入內容（te.ime 不組字）、把按鍵交給核心的 `Recorder`、錄到的鍵等放開才交出 |
| `frontends/windows/settings/src/file.rs` | 存檔：用核心的 `settings::save` 與只寫改過設定的 `settings::save_changes`（保留註解、先寫暫存檔再取代），全部重設與匯入，取代前替設定檔加上 AppContainer 的讀取權限（`src/acl.rs`） |
| `frontends/windows/settings/src/window.rs` | Win32 設定視窗：標準控制項、系統訊息字型與 DPI、單一執行個體、套用／確定／取消、開啟設定檔、切回視窗時重新載入；tab control 的五個分頁（Ctrl＋Tab 換頁），每頁放在可捲動的子視窗，按鍵列的錄製、「其他…」與還原，設定問題的提示列，全部重設、匯出與匯入，視窗最高到螢幕的工作區，底部按鈕固定、Tab 到的控制項自動捲進畫面；清除記住的詞（先確認）、外掛清單／`sync`「設定同步…」與「外掛目錄…」Modal 入口／開啟外掛資料夾、開啟與存檔時替 te.ime 資料夾加上 AppContainer 的讀取權限（ADR-0026、ADR-0027）；「更新」區塊在另一個執行緒跑 `te-plugin check-update`，以計時器取結果（ADR-0051） |
| `frontends/windows/settings/tests/install_script.rs` | 以替身的安裝資料夾與 `regsvr32` 執行 `install.ps1 -Update`，讓每個檔案與每次註冊各失敗一次，確認結果是完整的新版或完整的舊版（ADR-0051） |

## 外掛

| 路徑 | 用途 |
| --- | --- |
| `plugins/dev-terms/plugin.ini` | 「開發者縮寫」資料包的描述檔（id `dev-terms`，只有 `english_phrases`；ADR-0047） |
| `plugins/dev-terms/english.txt` | 「開發者縮寫」資料包的詞：專案自己整理的含數字縮寫（`GPT4`、`k8s`…）與收錄規則（Apache-2.0） |
| `plugins/example-pack/plugin.ini` | 資料包範例的描述檔（含 `author`、`homepage`；ADR-0027、ADR-0043） |
| `plugins/example-pack/phrases.txt` | 資料包範例的詞：專案自寫的幾個 te.ime 用語（Apache-2.0，不取自任何詞典） |
| `plugins/sync/plugin.ini` | 同步外掛的描述檔（種類為程式，id `sync`，含 `author`、`homepage`） |
| `plugins/sync/README.md` | 同步外掛給使用者的說明：安裝、標準 `.zip` 發佈、雲端硬碟資料夾與自建 hub 設定、OS 憑證庫、登入自動排程、停止同步、檔案位置 |
| `plugins/sync/Cargo.toml` | 同步外掛 crate `te-sync`（bin；`argon2`、`chacha20poly1305`，Windows 上 windows-rs；ADR-0028） |
| `plugins/sync/src/main.rs` | `te-sync` 指令：`setup`、`now`、`watch`、`status`、`config`（`show`／`set`）、`group-exists`、`autostart`、`forget`、`hub serve`／`hub secret`、`--stdin-secrets`、`--json`、`--version`，`disabled_plugins` 有 `sync` 時停止 |
| `plugins/sync/src/sync.rs` | 加入或建立同步群組（`group.txt`、檢查密碼）與一輪同步：兩階段偵測本機修改（`note_tracked_local_changes`／`note_untracked_local_files`，含 `keymaps/*.ini`）、依 `SyncOptions` 選擇性同步與不刪除遠端停用類別、讀其他裝置快照、清除、匯入記住的中英文詞、檔案合併（永遠保留本機 `disabled_plugins` 與 `local_settings`；取代 `settings.ini` 時拿 `settings.lock`；Windows 上更新後補上 AppContainer 讀取權限）、以正規化雜湊決定是否上傳 |
| `plugins/sync/src/acl.rs` | Windows 上為 `%APPDATA%\te.ime` 補上 AppContainer 讀取權限，讓新裝置同步後 Store App 可讀取設定與詞庫（非 Windows 為 no-op） |
| `plugins/sync/src/autostart.rs` | 跨平台登入定期同步排程：`enable`、`disable`、`status`（Windows 工作排程 `conhost --headless`，登入觸發指定目前使用者的 SID；macOS LaunchAgent、Linux systemd user timer） |
| `plugins/sync/src/secret.rs` | 作業系統安全憑證庫（Windows DPAPI、macOS Keychain、Linux Secret Service）與無桌面環境的 `0600` 檔案退回保護 |
| `plugins/sync/src/crypto.rs` | Argon2id 導出群組金鑰、XChaCha20-Poly1305 加解密與容器格式、作業系統的隨機數、十六進位 |
| `plugins/sync/src/snapshot.rs` | 快照的文字格式（裝置、時間、清除紀錄、同步檔案與版本（含 `keymaps/*.ini`）、記住的中英文詞）與大小上限、最後寫入者勝出的比較 |
| `plugins/sync/src/state.rs` | 這台裝置的同步設定 `sync.ini`（裝置 ID、後端、OS 憑證庫或相容舊版金鑰欄位、`SyncOptions` 同步項目開關與預設 `local_settings` 清單、檔案版本、上次上傳的雜湊）、只有使用者能讀的寫入、各平台的預設資料夾 |
| `plugins/sync/src/store.rs` | 存放快照的兩種後端：資料夾（先寫暫存檔再改名、略過不認得的檔案）與 hub，項目名稱的檢查 |
| `plugins/sync/src/http.rs` | hub 的用戶端：網址解析、私有位址的判斷、`https://` 交給系統 curl（設定從 stdin 傳入）、`http://` 以標準函式庫連線、回應解析 |
| `plugins/sync/src/hub.rs` | `te-sync hub serve`：HTTP hub（Bearer 密鑰逐 byte 比較、連線與項目數上限、先寫暫存檔再改名）與密鑰的產生 |
| `plugins/sync/src/prompt.rs` | 不回顯地讀密碼與 hub 密鑰（Windows 主控台模式、Unix `stty`），從管線讀時直接讀一行（含 `--stdin-secrets` 使用的 `stdin_line`） |
| `plugins/sync/worker/index.mjs` | 同一套 API 的 Cloudflare Worker hub（KV 存項目與索引、`HUB_SECRET`） |
| `plugins/sync/worker/index.test.mjs` | Worker 的測試（`node --test`、記憶體裡的假 KV；CI 的 `sync-worker` job） |
| `plugins/sync/worker/wrangler.toml` | Worker 的部署設定範本（KV namespace id 由使用者填入） |
| `plugins/sync/worker/README.md` | Worker 的部署步驟、測試與免費方案的限制 |

## 詞庫資料

| 路徑 | 用途 |
| --- | --- |
| `data/bigram/` | 由四個核准語料來源統計出的衍生詞對資料，以 CC BY 4.0 釋出（ADR-0031） |
| `data/bigram/README.md` | 來源快照網址、雜湊、署名格式、計數數字與重建指令 |
| `data/bigram/LICENSE.txt` | CC BY 4.0 授權全文（隨安裝檔複製散布） |
| `data/bigram/pairs.txt` | 剪枝後的詞對檔（44,447 個前詞、715,827 個詞對，含數字 `<NUM>` 前後的詞），建置時由 `te-data` 嵌入內建詞庫 |
| `data/mcbopomofo/` | 小麥注音 `Source/Data` 的資料檔，原樣保存（MIT，commit `d2ab27f`；ADR-0010） |
| `data/mcbopomofo/README.md` | 來源、commit、取得日期、各檔 SHA-256、轉成詞庫的指令與更新步驟 |
| `data/mcbopomofo/LICENSE.txt` | 上游的 MIT 授權全文 |
| `data/mcbopomofo/BPMFBase.txt` | 字級讀音 |
| `data/mcbopomofo/BPMFMappings.txt` | 詞與注音 |
| `data/mcbopomofo/phrase.occ` | 詞的語料出現次數（子字串計數） |
| `data/scowl/` | SCOWLv2 以上游 `scowl` 工具產生的美式英文詞表，原樣保存（`LicenseRef-SCOWL`，tag `rel-2026.02.25`；size 50 由 `te-data` 轉成小寫後嵌入，供 ADR-0019 切分） |
| `data/scowl/README.md` | 來源、commit、產生指令與環境、各檔行數與 SHA-256、更新步驟 |
| `data/scowl/Copyright` | 上游的授權檔原文（主聲明與 UKACD、澳洲英文、WordNet 的聲明及適用範圍） |
| `data/scowl/en_US-35.txt` | size 35 的美式詞表（最常用，43,920 行） |
| `data/scowl/en_US-50.txt` | size 50 的美式詞表（含 size 35，88,952 行） |
| `data/scowl/en_US-60.txt` | size 60 的美式詞表（含 size 50，109,905 行） |

## 開發環境與腳本

| 路徑 | 用途 |
| --- | --- |
| `docker/linux-dev/Dockerfile` | Ubuntu 24.04 開發容器（Rust、cbindgen、IBus／Fcitx5 開發套件，非 root） |
| `scripts/linux-deps.sh` | Linux 建置與打包依賴（容器與 CI 共用；含 GTK 4、CPack 用的 `file`） |
| `scripts/linux-check.sh` | 一鍵驗證：fmt、clippy、test、header、建置、ctest、安裝（含授權檔）、煙霧測試（圖示、設定程式與 Fcitx5 的 `Configurable`、檢查更新的 timer 沒有啟用、前端） |
| `scripts/linux-package.sh` | 以 CPack 建出 `te-ime-ibus`、`te-ime-fcitx5` 兩個 `.deb` 到 `dist/linux/`，列出欄位與內容（ADR-0016） |
| `scripts/bigram-corpus.py` | 詞對語料的前處理（只用標準函式庫、不連網）：從維護者下載的四個來源快照取出漢字段落、排除簡體為主的文章與含評測句的段落，在緊鄰數字的一端標 `<NUM>`，寫到 repo 外給 `te-dict count-pairs`（ADR-0031、ADR-0045） |
| `scripts/package-plugins.py` | 建置並驗證標準外掛 `.zip` 封裝（ADR-0043 Phase 1：`te-sync` 三平台版與資料包；只用標準函式庫，含 Zip Slip／權限／描述檔檢查與 `self-test`） |
| `scripts/build-catalog.py` | 從各外掛的描述檔產生外掛目錄 `catalog.ini` 並檢查（ADR-0043 Phase 2：`build`、`validate`、`self-test`；只用標準函式庫） |
| `scripts/logtool.py` | 紀錄工具：新增 devlog／ADR／issue、重建索引、檢查 |
| `scripts/update-index.py` | 更新索引 `update.ini`（發行版與開發版）的產生、暫停、恢復與簽章（呼叫 `openssl`），印出公鑰與開發版的版本號，自我測試（可以用 debug 建置的 `te-plugin` 讀回） |
| `scripts/apt-repository.py` | Linux 的 apt 套件庫（ADR-0055）：從簽過的更新索引建出 `Packages` 與 `Release`、以 `gpg` 簽章、產生金鑰與 `te-ime.sources`，自我測試以真的 `apt` 讀取；只用標準函式庫 |
| `.githooks/pre-commit` | 選用的 commit 前檢查（`git config core.hooksPath .githooks`） |
| `.github/workflows/ci.yml` | CI：文件檢查、外掛封裝與更新索引自我測試、授權檢查（`reuse lint`、`cargo deny`，advisories 不擋合併）、三平台核心測試、同步外掛的 Worker 測試、三平台 bench（不擋合併，結果在 job summary）、Linux 前端、macOS 前端、Windows 前端（建置與註冊） |
| `.github/workflows/release.yml` | 發佈：`v*` tag 時檢查版本、release notes 與 CHANGELOG，建置三平台安裝檔與標準外掛 `.zip` 並各自測試，再發佈 GitHub Release（附 `SHA256SUMS`）；手動執行時只建置與測試（ADR-0016、ADR-0043）；設定 `UPDATE_SIGNING` 變數後，最後呼叫 `update-index.yml`；`dev.yml` 呼叫時只建置 Windows 與 macOS 的開發版 |
| `.github/workflows/update-index.yml` | 更新索引：簽章（發行版用受保護的 environment `update-signing`，開發版用 `update-signing-dev`）、以 `te-plugin` 驗證後推到 `updates` 或 `updates-dev` 分支；手動執行可以暫停或恢復某一版（ADR-0051） |
| `.github/workflows/dev.yml` | 開發版：push 到 `main` 時建置 Windows 與 macOS 安裝檔（從上一個開發版以來只改了 `docs/` 或 `*.md`，或版本還沒有 `v*` tag 時略過），等同一個 commit 的 `ci.yml` 通過後，發佈到 `dev` pre-release 並更新 `updates-dev` 分支的索引；設定 `UPDATE_SIGNING_DEV` 變數後才執行（ADR-0051） |
| `.github/ISSUE_TEMPLATE/` | GitHub issue 表單（問題回報、功能建議）與聯絡連結（安全漏洞、開發準則） |
| `.github/pull_request_template.md` | PR 範本：做了什麼、驗證狀態、未驗證項目、檢查清單 |
| `.vscode/extensions.json` | 建議的 VS Code 擴充套件 |
| `.vscode/settings.json` | 共用的 VS Code 設定 |

## 文件

| 路徑 | 用途 |
| --- | --- |
| `docs/README.md` | 文件索引與紀錄機制 |
| `docs/SITEMAP.md` | 本檔 |
| `docs/planning/requirements.md` | 需求規格：模式、功能清單、macOS 差異、非功能需求 |
| `docs/planning/roadmap.md` | 里程碑與完成條件 |
| `docs/architecture/overview.md` | 架構、資料流、C ABI 規則、建置與測試 |
| `docs/architecture/logging.md` | runtime log 規格與各平台查看方式 |
| `docs/data-sources.md` | 詞庫資料來源登記表 |
| `docs/settings.md` | 給使用者的設定說明：開啟方式、設定檔位置、格式、每個選項的值與預設（設定檔開頭連到這裡）、設定視窗每個標籤對應的設定、按鍵的 `key.*` 寫法與規則、記住選過的詞與自訂詞的檔案、清除、外掛、跨裝置同步、重設與匯出匯入 |
| `docs/sync-hub.md` | 給使用者的 hub 架設說明：選哪一種、在三個平台與 Docker 啟動、密鑰、防火牆、清掉不用的裝置、開機自動啟動、從外面連線、錯誤訊息對照、測試到哪裡；Windows 與 macOS 同步視窗的「?」連到這裡 |
| `docs/ui-terms.md` | 介面用語：視窗只放標籤的原則、用與不用的詞、標點與各平台的寫法；視窗的說明寫在 `docs/settings.md` |
| `docs/adr/` | 架構決策紀錄（索引在 `docs/adr/README.md`） |
| `docs/adr/0010-m2-dictionary-sources.md` | ADR-0010：M2 詞庫來源，採小麥注音三個資料檔（MIT）與 CNS11643 屬性資料（OGDL），不採用的來源與殘留風險 |
| `docs/adr/0011-dictionary-format-and-conversion.md` | ADR-0011（已接受）：音節編碼、來源格式、唯讀二進位詞庫、unigram 最佳路徑、引擎整合、`te-dict` |
| `docs/adr/0012-mcbopomofo-import.md` | ADR-0012：小麥注音資料的匯入規則（讀音正規化、長度權重、多音字依詞分配次數） |
| `docs/adr/0013-builtin-dictionary.md` | ADR-0013（已接受）：內建詞庫在建置時轉換並嵌入二進位，`te_engine_new` 與 Windows 前端預設掛上 |
| `docs/adr/0014-candidates-and-correction.md` | ADR-0014（已接受）：組字游標、候選針對的字、候選清單的按鍵、固定選字、核心 API |
| `docs/adr/0015-conversion-evaluation-and-latency.md` | ADR-0015（已接受）：轉換評測集、每鍵延遲的量法與 P99 < 5 ms 目標、不用 criterion、基準數字與錯誤類型 |
| `docs/adr/0016-beta-release-packaging.md` | ADR-0016（已接受）：Beta 發佈的安裝檔格式、版本號來源、release workflow、未簽章與只由 CI 建置的理由 |
| `docs/adr/0017-smart-english-detection.md` | ADR-0017（已接受）：智慧注音／英文判斷的讀音前綴規則、英文段、智慧模式取消同格取代、碰撞時取注音、只有英文的組字在 Space 時送出 |
| `docs/adr/0018-space-after-chinese.md` | ADR-0018（已接受）：智慧模式組字中、沒有未完成的按鍵時，Space 在游標處加入空白到組字區 |
| `docs/adr/0019-split-english-before-zhuyin.md` | ADR-0019（已接受）：以 SCOWL size 50 詞表，在英文或數字後直接接注音時切開；排除只有數字鍵、裸聲母、Space 結束的單鍵音節；Backspace 還原（決策 4，已由 ADR-0021 取代） |
| `docs/adr/0020-chinese-punctuation.md` | ADR-0020（已接受）：智慧模式的 Shift＋符號與 `'` `[` `]` 打中文標點，對照同小麥注音、新酷音的標準鍵盤；英文模式照舊半形（全形／半形的設定由 ADR-0034 補上） |
| `docs/adr/0021-zhuyin-after-english.md` | ADR-0021（已接受）：智慧模式的 Shift+字母一律加入組字區的英文段（大寫開頭的字後面可以接注音）、切分後的 Backspace 刪掉切下來的中文字、英文段結尾像音節時顯示讀音提示；部分取代 ADR-0003、ADR-0017、ADR-0019 |
| `docs/adr/0022-license-compliance-checks.md` | ADR-0022（已接受）：以 `REUSE.toml` 標示逐檔授權（不加檔頭）、cargo-deny 的允許授權與重複版本政策、CI 的兩個授權 job（advisories 不擋合併） |
| `docs/adr/0023-user-settings.md` | ADR-0023（已接受）：四個平台共用的 `settings.ini`、第一批 8 個選項、取得焦點時重讀、模式範圍與標點的規格、Windows 設定程式（啟動方式、app container 的讀取權限） |
| `docs/adr/0024-extensions-and-sync.md` | ADR-0024（已接受）：本體維持基礎，外掛只有資料包與獨立程式兩種（不做行程內外掛）、本體不連網、跨裝置同步外掛的兩類後端（自建 hub、使用者自己的雲端資料夾）與端對端加密 |
| `docs/adr/0025-user-dictionary-and-learning.md` | ADR-0025（已接受）：使用者詞庫放在本體、預設開啟；只學候選窗選過的詞、最近選的勝出、只在自己的讀音勝出；自訂詞與學習詞的檔案格式；各行程各寫一份紀錄、檔案鎖、整理與 Store app 只留在記憶體（決策 8，維護者選 A） |
| `docs/adr/0026-forgetting-and-the-shared-folder.md` | ADR-0026（已接受）：清除記住的詞的重設標記與其他行程的偵測、設定程式的按鈕、整個 te.ime 資料夾共用給 Store app、讀音判斷看使用者詞庫、bench 掛使用者詞庫 |
| `docs/adr/0027-plugin-descriptor-and-data-packs.md` | ADR-0027（已接受）：外掛描述檔 `plugin.ini` 的欄位、`disabled_plugins`、資料包的詞的優先順序與上限、安裝方式、repo 裡的範例 |
| `docs/adr/0028-sync-plugin.md` | ADR-0028（已接受）：同步外掛 `te-sync` 的指令、同步的內容、群組與快照、Argon2id＋XChaCha20-Poly1305、合併規則（最後寫入者勝出、清除、學習詞與邏輯時鐘）、hub API 與 curl、依賴 |
| `docs/adr/0029-macos-settings-window.md` | ADR-0029（已接受）：設定檔的編輯放在核心、經 C ABI `te_settings_editor_*` 給前端；macOS 的設定視窗在輸入法行程裡（SwiftUI 分組表單），從輸入法選單開啟、改了就存，項目同 Windows |
| `docs/adr/0030-linux-settings-window.md` | ADR-0030（已接受）：IBus 與 Fcitx5 共用一個 GTK 4 設定程式（經 `te_settings_editor_*`）、各套件以不同檔名安裝、GNOME 設定以 `ibus-setup-teime.desktop` 開啟、Fcitx5 從狀態區選單與設定工具（`ExternalOption`）開啟 |
| `docs/adr/0031-word-bigram.md` | ADR-0031（已接受）：詞 bigram（內插 λ 0.4、句首、代名詞併計、以文字為準）、四個語料來源與衍生詞對檔（CC BY 4.0）、授權標示、`te-dict count-pairs`、加權差剪枝、詞庫格式第 2 版、完成的條件 |
| `docs/adr/0032-editing-keys-and-candidate-navigation.md` | ADR-0032（已接受）：基礎編輯鍵（`Delete`／`Home`／`End`／`PageUp`／`PageDown`）、候選雙向翻頁（`Shift+Space`）與左文脈候選排序 |
| `docs/adr/0033-context-override-and-decay-learning.md` | ADR-0033（已接受）：上下文改選記憶（UOM）、邏輯時鐘時間衰減權重（POM）與就地加刪詞快捷鍵（`Shift+←/→+Enter`、`Shift+Delete`） |
| `docs/adr/0034-punctuation-width.md` | ADR-0034（已接受）：智慧模式標點的全形／半形、個別符號固定半形、切換快捷鍵（預設沒有）、所有程式共用的目前寬度與各前端的通知、選單與設定視窗 |
| `docs/adr/0035-keymap-actions-and-presets.md` | ADR-0035（已接受）：按鍵動作對照（全域、組字區、候選窗）、`KeyTrigger` 的寫法、內建風格與 `settings.ini` 只記差異、衝突與系統保留鍵的檢查、防呆與重設、選字鍵與候選窗選項、新增的 C ABI 按鍵 |
| `docs/adr/0036-settings-tabs-and-shortcut-recording.md` | ADR-0036（已接受）：三個設定視窗改成五個分頁、各平台的快捷鍵錄製（不用文字輸入框）、設定問題的提示列、重設、匯出匯入 |
| `docs/adr/0037-zhuyin-layouts-and-punctuation-maps.md` | ADR-0037（已接受）：注音鍵盤配置（大千、倚天 41、IBM、`keymaps/` 自訂表與完整性檢查）、自訂標點 `punct.*` 與修飾鍵標點 `mod_punct.*` |
| `docs/adr/0038-english-word-selection.md` | ADR-0038（已接受）：英文段按 ↓ 的英文候選、Tab／→ 接受的自動完成、SCOWLv2 分級詞頻、英文學習詞與 `user-english.txt`、關閉智慧轉英 `smart_english` |
| `docs/adr/0039-keymap-default-preset-and-shift.md` | ADR-0039（已接受）：補充 ADR-0035：預設風格改名為 `default`（ADR-0040 再改成 `pc`）、具名鍵只多按 Shift 時沒有 Shift 版本的綁定就當成沒按、同一個鍵對到多個動作時依表格順序（`add_phrase` 先於 `commit`） |
| `docs/adr/0040-mac-keyboard-preset.md` | ADR-0040（已接受）：兩個內建風格 `pc`（PC 鍵盤，原本的 `default`）與 `mac`（Mac 鍵盤：再加上 macOS 文字欄位的 Control 編輯鍵與 ⇧⌫），macOS 預設 `mac`、其他平台預設 `pc`，三個平台都能選 |
| `docs/adr/0041-mac-punctuation-preset-and-letter-tone-protection.md` | ADR-0041（已接受）：Mac 標點風格（`punctuation_preset = mac` 為 macOS 預設）、`alt+shift+h` 列入切換快捷鍵選單、IBM 字母聲調鍵保護（前瞻暫存與不切英文詞），以及 macOS 47 個 `kVK_ANSI_*` 硬體鍵碼對應 |
| `docs/adr/0042-code-mode.md` | ADR-0042（已接受）：開發者 Code 模式（疊加於智慧／英文雙態之外）、IDE／編輯器／終端機與自訂 App 自動開啟、`code_mode_entry`、Vim `Esc`／`Ctrl+[` 切換、識別字與標點保護，以及 `Action::CommitRaw`（`ctrl+shift+enter`） |
| `docs/adr/0043-plugin-distribution-and-management.md` | ADR-0043（已接受）：外掛分發、離線安裝與移除、三平台設定視窗授權與說明顯示、資料包英文詞表（`english_phrases`），以及後續獨立官方外掛目錄 Git repo 與 `te-plugin` CLI 分期規劃 |
| `docs/adr/0044-numbers-in-smart-mode.md` | ADR-0044（已接受）：智慧注音裡只用數字鍵打出的音節，緊鄰數字或被空白、英文隔開（且沒有成詞）時是數字；數字後的冒號半形、↓ 候選有原本打的數字、Backspace 把數字當文字刪（部分取代 ADR-0017 決策 7） |
| `docs/adr/0045-number-word-pairs.md` | ADR-0045（已接受）：詞對加上數字 `<NUM>`：語料標記、計數、詞庫格式 3，數字前後的中文以數字為鄰轉換（部分取代 ADR-0031 決策 11、ADR-0044 決策 4 與 8） |
| `docs/adr/0046-learned-words-after-english.md` | ADR-0046（已接受）：緊接在英文後面選的詞，前一個詞記成 `<ENG>` 而且只記上下文，句首不受影響；詞庫的 `<ENG>` 詞對因語料做不出效果暫緩（部分取代 ADR-0033 決策 1） |
| `docs/adr/0047-developer-abbreviations-with-digits.md` | ADR-0047（已接受）：含數字的開發者縮寫（`gpt4`）在智慧注音保持英文：使用者自己加的與資料包的字當保護詞、保護詞後面的注音切成中文、官方縮寫資料包 `dev-terms`；原型與實作後的評測 |
| `docs/adr/0048-game-mode-minecraft.md` | ADR-0048（已接受）：遊戲模式：在 Minecraft 等遊戲裡沒有文字欄位時不切換、不重新開啟，文字欄位打開時的模式、舊版遊戲、怎麼認出遊戲、使用者自己加入的應用程式與設定 |
| `docs/adr/0049-learned-words-in-context.md` | ADR-0049：記住的詞也看後面的字，單字和詞庫競爭，改詞裡的一個字時記整個詞 |
| `docs/adr/0050-learned-words-when-the-next-differs.md` | ADR-0050：記住的詞在右邊不同時，用自己的分數競爭；學習評測加上只改一個字 |
| `docs/adr/0051-automatic-updates.md` | ADR-0051：在設定視窗更新 te.ime 與外掛、背景下載、夜間安裝，以及更新索引的簽章與分期 |
| `docs/adr/0052-learned-character-strength.md` | ADR-0052：記住的單字依選過的次數靠近最常用的字，選過一次不帶壞其他句子 |
| `docs/adr/0053-crash-policy.md` | ADR-0053：內部出錯時丟掉組字、把按鍵交給應用程式，同一個引擎出錯三次後只直通；紀錄只寫出錯的位置 |
| `docs/adr/0054-macos-settings-toolbar-and-sdk.md` | ADR-0054：macOS 用 27 的 SDK 建置，設定視窗改成工具列的分頁，視窗高度跟著內容並記住上次的狀態 |
| `docs/adr/0055-linux-apt-repository.md` | ADR-0055：Linux 的 apt 套件庫放在 GitHub Releases，使用者自己加入，另外用一組 OpenPGP 金鑰簽章 |
| `docs/adr/0056-windows-installed-apps.md` | ADR-0056：`install.ps1` 把 te.ime 登記到 Windows 的「已安裝的應用程式」，移除用一起安裝的 `uninstall.cmd` |
| `docs/issues/` | 問題與待確認事項（索引在 `docs/issues/README.md`） |
| `docs/releases/` | 每個版本的 GitHub Release 說明（`v<版本>.md`，release workflow 以它當 release notes） |
| `docs/devlog/` | 開發日誌（索引在 `docs/devlog/README.md`） |
| `docs/research/` | 研究報告（索引在 `docs/research/README.md`） |
| `docs/research/11-dictionary-sources.md` | 研究 11：M2 詞庫來源查證（字音、詞表、詞頻語料的授權與推薦） |
| `docs/research/12-advanced-features-reference.md` | 研究 12：簡繁輸出、emoji、聯想詞、使用者詞庫、候選窗字型與 DPI、自動更新、當機處理在現有輸入法的做法 |
| `docs/research/13-english-wordlist-and-detection.md` | 研究 13：英文詞表 SCOWLv2 的授權與可用形式，英文字與數字在智慧模式的按鍵碰撞分析 |
| `docs/research/14-english-zhuyin-split.md` | 研究 14：英文後直接接注音的切分規則，各種規則的誤切與切對比例、單一字母碰撞與裸聲母 |
| `docs/research/15-bigram-corpus.md` | 研究 15：前後文（詞 bigram）用的台灣華語語料：政府公開文字與開放授權語料的授權與取得、評測錯誤分組、其他開源輸入法的語言模型、n-gram 統計的法律依據 |
| `docs/research/16-bigram-experiment.md` | 研究 16：詞 bigram 的本機實驗：資料快照與雜湊、斷詞計數與解碼方法、參數與來源消融、評測集的變化、大小與解碼時間 |
| `docs/research/17-project-review-and-ime-landscape.md` | 研究 17：專案現況盤點、計畫缺口與 2025–2026 社群／官方輸入法對照，以及分階段修正案路線 |
| `docs/research/18-customization-and-english-word-selection.md` | 研究 18：極致客製化、快捷鍵錄製與英文單字選詞的設計評估（agy 唯讀建議、主代理核對、維護者的決定） |
| `docs/research/19-mac-keyboard-keys.md` | 研究 19：MacBook 鍵盤沒有的鍵（Fn 組合）、macOS 文字欄位的 Control 編輯鍵、Apple 內建注音的候選窗按鍵、小麥注音與威注音在組字與候選窗用的鍵（ADR-0040 的來源） |
| `docs/research/20-macbook-zhuyin-layouts-and-punctuation.md` | 研究 20：本機實測 Apple 內建注音與 MacBook JIS 錯位、41 鍵配置與 IBM 字母聲調鍵 SCOWLv2 碰撞率重算（ADR-0041 的來源） |
| `docs/research/21-developer-code-mode-and-app-detection.md` | 研究 21：開發者 Code 模式需求整理、Rime／Fcitx5／小麥／Hammerspoon 與四平台前景 App／Terminal 偵測能力調查（ADR-0042 的來源） |
| `docs/research/22-minecraft-and-input-methods.md` | 研究 22：Minecraft Java 版與基岩版怎麼開關輸入法、GLFW／LWJGL／SDL3 在各平台的做法、修正用的 mod、其他輸入法的遊戲做法、怎麼認出遊戲視窗，以及 te.ime 在遊戲裡的現況（ADR-0048 的來源） |
| `docs/research/23-learning-in-other-imes.md` | 研究 23：小麥注音、Mozc、libime、Rime 怎麼記住選過的字，te.ime 的記憶帶壞其他句子與記不住的量測、試過的做法 |
