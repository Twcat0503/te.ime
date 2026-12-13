# ADR-0013: 內建詞庫：建置時轉換並嵌入二進位

- 狀態：已接受
- 日期：2026-12-06
- 範圍：dict
- 取代：—

## 背景

[ADR-0011](0011-dictionary-format-and-conversion.md) 決定了詞庫格式，引擎可以掛一份共用的詞庫；[ADR-0012](0012-mcbopomofo-import.md) 把 `data/mcbopomofo/` 的小麥注音資料轉成詞庫（約 5.8 MB）。ADR-0011 留下「詞庫怎麼交給前端」：檔案放哪裡、C ABI 怎麼傳、各平台怎麼打包。

限制：

- Windows 前端是行程內 DLL，每個打字的 app 各載入一份（[ADR-0008](0008-windows-tsf-frontend.md)）。每個 app 都把 5.8 MB 讀進自己的記憶體會浪費很多；ADR-0011 也還沒有記憶體對映（mmap 要 `unsafe` 與各平台的 API）。
- 所有輸入行為只寫在 `te-core`，前端只做事件轉換與顯示（AGENTS.md）。
- 產生的來源文字與二進位詞庫不進 repo（ADR-0012 決策 6）。
- 不新增外部依賴。

## 決策

1. **建置時轉換**：新增 workspace crate `core/te-data`。它的 `build.rs` 用 `te-dict` 的匯入程式（ADR-0012）讀 `data/mcbopomofo/` 的三個檔案，再用 `te-core` 的 `Builder` 建成詞庫，寫到 `OUT_DIR`，然後載入驗證一次：建出壞的詞庫時建置失敗，不會帶著引擎拒收的詞庫出貨。只有資料檔或匯入程式改變時才重跑。
2. **嵌入二進位**：`te-data` 以 `include_bytes!` 把詞庫放進唯讀資料，`te_data::dictionary()` 在第一次呼叫時以 `Dictionary::from_static` 驗證（不複製），之後同一個行程的所有引擎共用同一份 `Arc<Dictionary>`。驗證失敗時記一筆錯誤 log，回傳 `None`，引擎照常運作、顯示注音。
3. **`te-dict` 拆成 lib＋bin**：匯入程式維持在 `core/te-dict/src/mcbopomofo.rs`，由 `te-dict` 的 library 公開（新增 `import_dir` 讀目錄裡的三個檔案），`te-dict` 指令與 `te-data` 共用同一份規則。
4. **C ABI**：`te_engine_new` 建立的引擎一律掛上內建詞庫，不新增函式，`te_ime.h` 不變；macOS、IBus、Fcitx5 前端不用改程式。
5. **Windows 前端**：直接依賴 `te-data`，建立引擎時掛上同一份詞庫。
6. **測試**：用真實資料抽查轉換的測試從 `te-dict` 移到 `te-data`（直接查嵌入的詞庫，不在測試裡重新匯入）；`te-capi` 的往返測試改成檢查 ㄋㄧˇ 轉成「你」，確認 C ABI 的引擎有掛上詞庫。golden 測試照舊用手寫的測試詞庫。
7. **這次不做**：外部詞庫檔與安裝位置、執行時切換或關閉詞庫的設定、使用者詞庫、mmap。這些需要時（例如使用者詞庫）再另外決定，屆時才擴充 C ABI。

## 考慮過的選項

- **獨立的詞庫檔，C ABI 傳路徑**：每個平台要決定安裝位置（Windows 的 Program Files、Linux 的 `/usr/share`、macOS 的 `.app/Contents/Resources`），三個前端都要找檔案、處理找不到，C ABI 要加函式（header 也要跟著改）。讀檔時每個行程各有一份 5.8 MB 的私有記憶體，Windows 前端在每個 app 都付一次；要避免就得先做 mmap。好處是可以單獨更新詞庫、二進位較小，但目前不需要單獨更新。
- **C ABI 提供開關，由前端決定掛不掛**（例如 `te_engine_use_builtin_dictionary`）：每個前端都要記得呼叫，忘了就只顯示注音；而且是否轉換屬於輸入行為，不該由前端決定。等真的有設定需求時再加。
- **把產生的詞庫提交進 repo**：每次匯入規則或資料改變都要記得重建，二進位差異難以審查，也違反 ADR-0012 決策 6。
- **匯入程式搬進 `te-core`**：`te-core` 是執行時的核心，不需要只在建置時用到的匯入規則；而且 ADR-0012 已接受程式放在 `te-dict`。`te-core` 也不能反過來以 `te-dict` 為建置依賴（會循環依賴），所以另開 `te-data`。

## 後果

- 每個二進位多約 5.8 MB：Windows 的 `teime.dll` 從 418,304 位元組增加到 6,192,640 位元組（x64），x86 從 370,688 增加到 6,146,048；詞庫在 `.rdata`（唯讀、沒有需要重定位的指標），各 app 共用同一份實體記憶體分頁。`te_ime.lib`（release）約 9.9 MB。IBus engine、Fcitx5 addon、macOS app 也會變大（未量測）。
- 每個行程第一次建立引擎時驗證整份詞庫：release 約 3.5 ms（第一次 6 ms），debug 約 150 ms（2026-12-06 在維護者的 Windows 開發機上量測）。
- 建置：`te-data` 的 build script 以未最佳化的方式執行，匯入加建置在 debug 建置裡約 3 秒，只有資料或匯入程式改變時才重跑。build script 建出的詞庫與 `te-dict import-mcbopomofo` 加 `te-dict build` 建出的檔案位元組相同（SHA-256 `a9d5cb40…04ae`）。
- 所有前端從顯示注音改成顯示轉換結果並送出中文；還沒有候選窗，同音字選錯時只能刪掉重打，所以 M2 接下來要做候選與選字。
- 二進位現在含有小麥注音衍生的資料，散布時要附上 `NOTICE` 與 `data/mcbopomofo/LICENSE.txt`（MIT 的標示義務）。目前沒有正式發行的二進位，三個平台的安裝流程也還沒有附上這兩個檔案，列入打包的待辦。
- 換掉資料（例如新的上游 commit）只要替換 `data/mcbopomofo/` 的檔案後重新建置；`cargo test -p te-data` 會抽查轉換。
- 2026-12-13：詞庫格式升到第 2 版（[ADR-0031](0031-word-bigram.md)），內建詞庫變成 5,652,196 位元組，build script 與 `te-dict` 建出的檔案仍位元組相同（SHA-256 `3f52bf11…92a9`）。載入驗證在 release 約 6.7 ms（第 1 版同一台機器量 4.9 ms）。

## 相關文件

- [ADR-0008：Windows TSF 前端](0008-windows-tsf-frontend.md)
- [ADR-0011：詞庫格式與轉換](0011-dictionary-format-and-conversion.md)
- [ADR-0012：小麥注音資料的匯入規則](0012-mcbopomofo-import.md)
