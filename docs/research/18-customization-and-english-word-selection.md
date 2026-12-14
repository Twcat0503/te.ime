# te.ime 研究報告：極致客製化、快捷鍵錄製與英文單字選詞的設計評估

- 研究範圍：維護者 2026-12-14 的要求「為追求極致的客製化，所有功能都應要設立進階選項，讓使用者可以自定義如何輸入以及映射，並且可以自行錄製快捷鍵」與「加入對於英文單字選詞的處理」。盤點 `main`（`55dedbd`）寫死的按鍵與對照表、比較設定的資料模型、三個平台的快捷鍵錄製、防呆、英文單字選詞與分期。
- 研究日期：2026-12-14（只讀本 repo，沒有網路來源）
- 研究性質：主代理先盤點現況，交給 `agy`（Gemini 4 Neon XHigh）以唯讀權限讀 repo 提出建議（只允許讀 repo 的檔案，不能寫檔或執行指令，讀不到本機筆記；讀了 75 個檔案），主代理再對照原始碼核對它的事實說法。建議全文沒有放進 repo，這份報告是整理後的版本。
- 可信度：【已驗證】主代理讀原始碼或資料檔確認；【推論】agy 或主代理由程式結構推出、沒有實際執行或實機確認的判斷。
- 維護者 2026-12-14 全部採納下面「建議」的做法，分成 [ADR-0035](../adr/0035-keymap-actions-and-presets.md)～[ADR-0038](../adr/0038-english-word-selection.md)，四份同日接受。

## 結論

1. **能設定的很少，寫死的很多**：設定檔只有 12 個設定（[settings](../settings.md)）；組字區與候選窗的按鍵、每頁 9 個候選與 1–9 的標籤、大千鍵盤、14 個符號鍵的全形對照、Ctrl＋符號的標點、中英判斷都寫在核心或前端。【已驗證】
2. **客製化要做成宣告式**：內建幾套按鍵風格（預設是華碩），設定檔只記使用者改過的鍵，大的對照表（自訂注音鍵盤）另放檔案；不做腳本外掛（[ADR-0024](../adr/0024-extensions-and-sync.md) 決策 3）。判斷、衝突檢查與防呆都在 `te-core`，前端只轉送按鍵與顯示。【推論】
3. **快捷鍵錄製可行，但三個平台各有陷阱**：錄製框不能是文字輸入框，否則 te.ime 自己會組字；Windows 的 `IsDialogMessageW` 會先吃掉 Tab、Enter、Esc；macOS 的設定視窗和輸入法在同一個行程；Wayland 上部分按鍵可能在框架層就被攔走。Windows 先做並實測，macOS、Linux 接著做。【推論】
4. **英文段現在沒有候選，按 ↓ 還有副作用**：正在打的英文段按 ↓ 時，核心先把英文段結束（`close_reading`），再因為游標旁不是注音音節而不開候選，↓ 照樣被吃掉。【已驗證】英文單字選詞建議用「灰字補全（Tab／→ 接受）＋按 ↓ 開英文候選」，詞頻先用 repo 裡已審過的 SCOWLv2 分級。【推論】
5. **分四期**：一、核心的按鍵對照與防呆；二、設定視窗分頁、Windows 錄製、匯出匯入；三、macOS／Linux 錄製、41 鍵注音配置與自訂標點；四、英文單字選詞（可以和二、三平行）。【推論】

## 現況（主代理核對）

| 項目 | 現況 | 位置 | 可信度 |
| --- | --- | --- | --- |
| 設定 | 12 個；快捷鍵只有 `punctuation_toggle_key`，型別 `Hotkey` 只能是「至少一個修飾鍵＋`space` 或一個可見 ASCII 字元」 | `core/te-core/src/settings.rs`、`core/te-core/src/key.rs` | 【已驗證】 |
| 設定檔的 `#` | 值裡的 `#` 之後都當成註解，所以快捷鍵 `shift+#` 要寫成 `shift+3` | `settings.rs` 的 `entry` | 【已驗證】 |
| 組字區按鍵 | Space、Enter、Backspace、Delete、Esc、Home、End、←→、↓ 開候選、Shift＋←→ 標記、標記時 Enter 加詞 | `engine.rs` 的 `dispatch` | 【已驗證】 |
| 候選窗按鍵 | ↓→ 與 ↑← 移動、Home／End、PageUp／Shift＋Space 上一頁、Space／PageDown 下一頁、Enter 選、Esc／Backspace／Delete 關閉、Shift＋Delete 忘詞、1–9 選字 | `engine.rs` 的 `candidate_key` | 【已驗證】 |
| 每頁候選 | `CANDIDATES_PER_PAGE = 9`，1–9 的標籤寫在四個前端的候選窗 | `engine.rs`、`te-capi`、各前端 | 【已驗證】核心與 C ABI；前端位置照 agy 的引用，沒有逐一開檔 |
| 注音鍵盤 | 只有大千（`zhuyin::standard_layout`） | `core/te-core/src/zhuyin.rs` | 【已驗證】 |
| 標點對照 | `standard_punctuation`、`half_width_punctuation`、`ctrl_punctuation` 三個函式；`punctuation.rs` 的 `MARKS` 引用前兩個 | `zhuyin.rs`、`punctuation.rs` | 【已驗證】 |
| 按鍵型別 | `Key` 沒有 F 鍵與 Insert；Ctrl、Alt、Super、Caps Lock、Fn 都是同一個 `Key::Modifier`，分不出單按左 Ctrl 之類的鍵 | `key.rs` | 【已驗證】 |
| 設定錯誤 | 核心解析時收集 `Problem`（行號、key、種類），但 C ABI 的設定編輯器沒有交給設定視窗，手改寫錯時使用者看不到 | `settings.rs`、`core/te-capi/src/lib.rs` | 【已驗證】 |
| 英文詞表 | 內建只用 SCOWLv2 size 50，`WordList::from_text` 只留純英文字母並轉小寫（`iPhone` 變 `iphone`，`don't` 被丟掉）；repo 另有 size 35、60 沒有用到；只用在中英判斷與「英文接注音」的切分 | `core/te-data/build.rs`、`core/te-core/src/wordlist.rs`、`data/scowl/` | 【已驗證】 |
| 英文段按 ↓ | 正在打的英文段先被 `close_reading` 結束，`open_candidates` 只處理注音音節，碰到英文就返回，↓ 被吃掉 | `engine.rs` 的 `dispatch`、`open_candidates` | 【已驗證】程式路徑；之後的字會不會因此切錯【推論】 |
| 舊的決定 | 需求規格寫 Windows「鍵位與快捷鍵照華碩與微軟注音，不另做對應」；ADR-0034 沒做錄製元件；ADR-0003 沒有純注音模式；ADR-0024 不做行程內腳本 | [需求規格](../planning/requirements.md)、[ADR-0003](../adr/0003-smart-and-english-modes.md)、[ADR-0024](../adr/0024-extensions-and-sync.md)、[ADR-0034](../adr/0034-punctuation-width.md) | 【已驗證】 |

## 建議

### 可以開放的項目

| 類別 | 項目 | 開放程度 |
| --- | --- | --- |
| 模式切換 | 切換中英的按鍵（含單按左右 Ctrl、Alt、Caps Lock 與組合鍵）、切換時組字的去留、切換通知的開關 | 進階 |
| 鍵盤配置 | 內建注音鍵盤（大千、倚天 41、IBM）；逐鍵自訂的注音表只放在獨立檔案，載入時檢查完整 | 內建配置直接開放；自訂表進階 |
| 標點 | 符號鍵的全形／半形對照、修飾鍵＋符號的標點（不能蓋掉目前鍵盤的注音鍵） | 進階 |
| 組字區 | 每個動作的按鍵（送出、取消、退格、移動、開候選、標記、加詞） | 進階，送出、取消、退格不能全部清空 |
| 候選窗 | 每個動作的按鍵、選字鍵（例如 `asdfghjkl`，數量就是每頁的數量）、從游標後或前取詞、選字後游標前進 | 選字鍵直接開放，其餘進階 |
| 英文 | 英文候選、自動補全、自動跳出、補空白、學習英文詞、英文模式是否選詞、關閉智慧轉英 | 見 ADR-0038 |

不開放：轉換演算法的參數（詞對權重、學習衰減、切分規則細節），開了會讓轉換品質與評測失準；平台相容用的開關（`commit_on_shortcut` 等），關掉會重現已修好的問題（ISSUE-0008、0012）。延後：26 鍵注音（許氏、倚天 26）與漢語拼音（要改組字狀態機）、自訂注音表的圖形編輯器、Dvorak／Colemak／ISO 等非 QWERTY 硬體配置。【推論】

### 設定的資料模型

| | A：全部寫進 `settings.ini` | B：另開 `keymap.ini` | C：內建風格＋`settings.ini` 只記差異＋`keymaps/` 檔案 |
| --- | --- | --- | --- |
| 舊版相容 | 舊版略過不認得的 key | 舊版不知道新檔 | 舊版略過不認得的 key |
| 同步（`te-sync`） | 已同步 `settings.ini` | 要加新檔與新的鎖 | 差異跟著 `settings.ini` 同步，`keymaps/` 之後再加 |
| 檔案大小 | 42 鍵注音表與所有預設會讓檔案變大，接近 64 KiB 上限 | 分離、好分享 | 只記差異，檔案小 |
| 同時存檔 | 沿用 `settings.lock` | 兩個檔要一起一致 | 沿用 `settings.lock` |

建議 C。`settings.ini` 不加 `[section]`：現有解析器把沒有 `=` 的行當成格式錯誤，不同區段的同名 key 會互相蓋掉；改用 `key.<情境>.<動作>`、`punct.<鍵>` 這類以點分隔的名稱，舊版照樣略過，存檔「只改有變的行」也照舊（ADR-0034 決策 5）。【推論】

按鍵的寫法要能表示 Enter、方向鍵、F 鍵與「單按某個修飾鍵」，並給 `,` `#` `+` 等符號名稱（`comma`、`hash`、`plus`），避免和逗號分隔、註解衝突。比對時把設定編譯成不可變的表，`Engine` 只持有 `Arc`，每鍵的成本是幾個列舉比較；`wants_key` 複製引擎時也只多一次參考計數。【推論】

### 快捷鍵錄製

- 共同：錄製框不用文字輸入框（Win32 `EDIT`、`NSTextField`、`GtkEntry`），按鍵沿用各前端打字時的轉換程式交給核心，錄到的鍵和打字時收到的一致；衝突與系統保留鍵的檢查在核心。
- Windows（獨立的 `te-settings.exe`）：錄製時繞過 `IsDialogMessageW` 與 `TranslateMessage`，控制項回應 `WM_GETDLGCODE` 要所有按鍵，`WM_SYSKEYDOWN` 也要處理（Alt 組合、F10）。不是文字欄位時 te.ime 只追蹤 Shift，但錄「單按 Shift」時 te.ime 可能同時切換中英，要實機確認後擇一處理。【推論】
- macOS（設定視窗和輸入法同一個行程）：自訂的 `NSView`（不實作 `NSTextInputClient`）、錄製時以 `NSEvent.addLocalMonitorForEvents` 取得按鍵；輸入法收到按鍵時若正在錄製就不處理。設定視窗沒有強制 US 配置，字元鍵要以鍵碼對照 US 配置取得。【推論】
- Linux（GTK 4，獨立行程）：可取得焦點的按鈕掛 `GtkEventControllerKey`、capture 階段，在 Tab、Enter 之前拿到按鍵；不建立 `GtkIMContext`，按鍵不會進輸入法。Fcitx5 的觸發鍵或 compositor 攔走的鍵錄不到。【推論】
- 錄製時 Esc、Enter、Tab 也算要錄的鍵，取消與清除改用旁邊的按鈕；系統攔走、錄不到的鍵，從旁邊的清單選。

### 防呆

- 送出、取消、退格（組字區與候選窗）不能全部清空：設定檔寫成空的或寫錯時，核心改用預設風格的按鍵，並記成問題。
- 自訂注音表必須涵蓋 37 個符號與聲調鍵、沒有一鍵兩用，否則整份改用大千。
- 滑鼠切換的入口（Windows 工作列、macOS 選單列、IBus／Fcitx5 選單）一直可用。
- 單項還原、只重設按鍵、全部重設（先在鎖內備份成 `settings.ini.bak`）；匯出匯入時先檢查、顯示摘要、備份再取代。
- 設定檔的錯誤交給設定視窗顯示（只有行號、截斷的 key 與種類，不含整行內容）。

### 英文單字選詞

- 現有的 ↓ 副作用要修：英文段按 ↓ 不先結束英文段。
- 候選內容依序：使用者選過的英文詞、詞表的正確大小寫（`iphone` → `iPhone`）與撇號（`dont` → `don't`）、前綴補完（跟著使用者的大小寫：`App` 給 `Apple`）、大小寫變化；拼字更正延到第二期，只在沒有前綴匹配、至少 3 個字、主動按 ↓ 時才找。
- 兩種呈現共用一套建議：灰字單筆補全（Tab、組字結尾的 → 接受，F-06）與按 ↓ 的多筆候選（共用現有候選窗與 C ABI）。打英文就自動跳出候選做成進階選項，這時 Space 要先送出、不翻頁。
- 詞頻：第一期用 repo 裡已審過的 SCOWLv2 分級（size 越小越常用）；第二期再評估 Google Books Ngram（CC BY 3.0，在 [data-sources](../data-sources.md) 的候選表，用之前要讀完授權原文）；`wordfreq`、維基百科詞頻（CC BY-SA）不用。
- 學習選過的英文詞，沿用學習詞的時鐘衰減、墓碑與各行程紀錄，存成獨立的檔案，不佔中文的 10,000 筆。
- 選了英文詞就定案，後面的鍵從新的一段開始，不必再猜英文和注音的切點。英文模式預設不選詞。

## 主代理核對 agy 的說法

- 屬實：上表標【已驗證】的各項；`te-capi` 的 `problem` 只用在外掛清單；`ADR-0024` 決策 3 不做行程內腳本；Google Books Ngram 在 data-sources 的候選表。
- 更正主代理的提示：注音鍵盤的函式是 `zhuyin::standard_layout`，`engine.rs` 的 `layout` 只是轉呼叫。
- 沒有核對（推論）：Windows 錄製時讓 te.ime 不作用的做法、macOS 鍵碼對照、Wayland 攔截、詞頻檔的體積（agy 估計 Ngram 權重約 70 KB、排序後的英文詞表約 0.7–0.9 MB）、每鍵效能。這些在對應的 ADR 實作時實測。

## 維護者的決定（2026-12-14）

全部採納 agy 的建議：

1. 宣告式客製，不做腳本外掛。
2. 加上「關閉智慧轉英」的進階開關（預設開），不新增第三種模式。
3. 資料模型用 C：內建風格＋`settings.ini` 只記差異＋`keymaps/` 檔案。
4. 三個設定視窗改成分頁。
5. 快捷鍵錄製 Windows 先做並實測，macOS、Linux 接著做。
6. 英文詞頻先用 SCOWLv2 分級，Ngram 另外評估。
7. 英文選詞預設是灰字補全＋按 ↓ 開候選，自動跳出是進階選項。
8. 英文學習詞存成獨立的檔案。
9. 注音鍵盤先做一鍵一個符號的 41 鍵配置（倚天 41、IBM），26 鍵與拼音延後。

需求規格裡 Windows「不另做對應」與 ADR-0034「不做錄製元件」因此改變；預設行為仍照華碩。（2026-12-14 加註：同日維護者把定位改成「中英智慧輸入法，可跨裝置同步記憶／詞典，以及可自訂的客製化體驗」並移除以華碩為藍本的說明；預設風格因此由 `asus` 改名為 `default`，見 [ADR-0039](../adr/0039-keymap-default-preset-and-shift.md)。）
