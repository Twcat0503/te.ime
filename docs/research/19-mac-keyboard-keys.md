# te.ime 研究報告：Mac 鍵盤的按鍵與 macOS 注音輸入法的編輯鍵

- 研究範圍：維護者 2026-12-16 要求「針對在 Mac 上的鍵盤做特殊的鍵位映射（原生 MacBook 鍵盤的鍵位），Mac 預設為原生 Mac 鍵位，並且可選」。[ADR-0035](../adr/0035-keymap-actions-and-presets.md) 決策 9 要求新的按鍵風格先查證來源、不憑記憶定義，這份報告查：MacBook 鍵盤沒有的鍵怎麼按、macOS 文字欄位的編輯鍵、Apple 內建注音的候選窗按鍵、小麥注音與威注音在組字與候選窗用的鍵。
- 研究日期：2026-12-16（存取日皆為 2026-12-16）
- 研究性質：主代理直接讀 Apple 支援頁面的原文與兩個開源輸入法固定版本的原始碼。原本要交給第三方 agent 分片查，它沒有產出，改由主代理讀原文。
- 可信度：【已驗證】讀到原文或原始碼；【推論】由來源推出、沒有實機確認。

## 結論

1. **MacBook 鍵盤沒有 Home、End、PageUp、PageDown 與向右刪除鍵，Apple 以 Fn 組合鍵代替**：Fn＋↑／↓／←／→ 是 Page Up／Page Down／Home／End，Fn＋Delete 是沒有 Forward Delete 鍵的鍵盤上的向右刪除。【已驗證】這些組合送給 app 的是不是與 PC 鍵盤相同的鍵碼，Apple 的頁面沒有寫；te.ime 的 macOS 前端以鍵碼 `kVK_Home` 等判斷，要實機確認。【推論】
2. **macOS 的文字欄位有一組 Control 編輯鍵**：⌃A 行首、⌃E 行尾、⌃F／⌃B 前後一個字元、⌃N／⌃P 下／上一行、⌃D 向右刪除（等於 Fn-Delete）、⌃H 向左刪除（等於 Delete）。⌘←／⌘→ 是行首／行尾，⌥←／⌥→ 是前後一個詞。【已驗證】
3. **小麥注音與威注音在組字時都把 ⌃A、⌃E、⌃B、⌃F、⌃D 當成編輯鍵，候選窗都用 ⌃V 翻下一頁**；威注音另把 ⌃N／⌃P 當成 ↓／↑。沒有組字時兩者都把 Control 組合鍵交給 app。【已驗證】
4. **Apple 內建繁體中文輸入法**：候選窗用方向鍵移動、數字鍵選字（注音按 Return 選高亮的字）、`=` 與 `-` 或 `[` 與 `]` 換到下一列或上一列；Shift-Delete 是「復原上一次的替換」，Option-Shift-H 是「使用半形標點」。【已驗證】Apple 的頁面沒有寫組字中的 Fn 組合鍵與 Control 鍵。
5. **刪掉候選或使用者詞的鍵各家不同**：小麥注音在候選窗按 `-`（排除，會先問）與 `=`（提高），威注音用 ⌥⌘⌫／⌥⌘⌦（過濾）與 ⌥⌘-／⌥⌘=。【已驗證】te.ime 的 macOS 前端在 ⌘ 按下時就送出組字（[ISSUE-0008](../issues/0008-macos-keys-shortcuts-mode.md)），⌘ 開頭的組合到不了候選窗。

## 來源與細節

### Apple 支援〈Mac keyboard shortcuts〉

來源：<https://support.apple.com/en-us/102650>（存取日 2026-12-16）【已驗證】

「Document shortcuts」一節：

| 按鍵 | Apple 的說明（摘要） |
| --- | --- |
| Fn–↑、Fn–↓ | Page Up、Page Down：捲動一頁 |
| Fn–←、Fn–→ | Home、End：捲到文件開頭、結尾 |
| Fn–Delete | 沒有 Forward Delete 鍵的鍵盤上的向右刪除，也可以用 Control-D |
| Control-D | 刪除插入點右邊的字元，也可以用 Fn-Delete |
| Control-H | 刪除插入點左邊的字元，也可以用 Delete |
| Control-A、Control-E | 移到行或段落的開頭、結尾 |
| Control-F、Control-B | 往前、往後一個字元 |
| Control-P、Control-N | 往上、往下一行 |
| Command–←、Command–→ | 移到目前這一行的開頭、結尾 |
| Command–↑、Command–↓ | 移到文件的開頭、結尾 |
| Option–←、Option–→ | 移到前一個詞的開頭、下一個詞的結尾 |
| Option-Delete | 刪除插入點左邊的詞 |

同一頁的 Fn 組合還有 Fn-A（Dock）、Fn-C（控制中心）、Fn-D（聽寫）、Fn-N（通知中心）、Fn-Fn（字元檢視器）等系統功能，和輸入法的按鍵無關。這一頁沒有列 Control-V。

### Apple〈Chinese and Cantonese Input Method User Guide〉

版本選 macOS 27（存取日 2026-12-16）【已驗證】

- 〈Keyboard shortcuts for the Traditional Chinese input method on Mac〉<https://support.apple.com/guide/chinese-input-method/keyboard-shortcuts-cimkeyt36646/mac>：Control-Shift-Z（注音－繁體）、Control-Shift-E（注音倚天－繁體）等切換輸入來源的鍵；Shift-Space（結構候選）、Option-Shift-B（顏文字與標點視窗）、Shift-Delete（復原上一次的替換）、Option-Shift-L（查輸入碼）、Option-Shift-H（使用半形標點）、Option-Shift-E（輸入來源說明）、Control-Option-Shift-Command-C（轉成簡體）。
- 〈Use the candidate window to type Chinese or Cantonese on Mac〉<https://support.apple.com/guide/chinese-input-method/use-the-candidate-window-cim12992/104/mac/27>：打輸入碼時候選窗自動出現，或打完後按兩下 Space；方向鍵移到下一個或上一個候選；`=` 與 `-`，或 `[` 與 `]` 移到下一列或上一列；Tab 換排序方式；數字鍵選字，注音與注音倚天按 Return 選高亮的字。
- 這兩頁都沒有寫組字中的游標移動、向右刪除或 Control 鍵。

[研究 06](06-macos-keys-and-shortcuts.md) 把 Shift-Delete 記成「刪除選取字詞」、[研究 07](07-popular-ime-behaviors.md) 記成「移除最後一次輸入」；macOS 27 版的說明是「復原上一次的替換」。

### 小麥注音（openvanilla/McBopomofo，macOS）

原始碼 commit `77dd797f7b33fcc4ec5e2c0b007f1d200f5d51ba`（存取日 2026-12-16）【已驗證】

- `Source/KeyHandlerInput.swift:199-216`：`McBopomofoEmacsKey` 只在按著 Control 時成立，⌃F 往前、⌃B 往後、⌃A 開頭、⌃E 結尾、⌃D 刪除、⌃V 下一頁。
- `Source/KeyHandler.mm:376-379`：⌘、⌥、數字鍵盤與 Control＋字母只在沒有組字時交給 app；有組字時往下處理。
- `Source/KeyHandler.mm:652-685`：組字時 ←（或 ⌃B）、→（或 ⌃F）、Home（或 ⌃A）、End（或 ⌃E）、Forward Delete（鍵碼 117，或 ⌃D）。
- `Source/KeyHandler.mm:1704-1710`：候選窗的 Tab、Shift-Tab 移動；`1777-1778`：Space、Page Down、⌃V 下一頁，Page Up 上一頁；`1819-1840`：⌃B、⌃F 高亮上一個、下一個候選；`1856`、`1868`：Home（或 ⌃A）、End（或 ⌃E）到第一個、最後一個。
- `Source/KeyHandler.mm:1526-1528`：候選窗按 `=`／`+` 提高、`-`／`_` 排除高亮的詞。

### 威注音（vChewing/vChewing-macOS）

原始碼 commit `7ec5da49b03ddfb96989acd605b037d684e4b7f1`，路徑前綴 `Packages/`（存取日 2026-12-16）【已驗證】

- `vChewing_OSNeutral_LibVanguard/Sources/Shared/KBEvent.swift:496-517`：`EmacsKey` 把 Control 組合翻成方向與編輯鍵。橫排：⌃F →、⌃B ←、⌃A Home、⌃E End、⌃D Forward Delete、⌃V Page Down、⌃N ↓、⌃P ↑；直排時 ⌃F／⌃B 是 ↓／↑、⌃N／⌃P 是 ←／→。
- `vChewing_Shared_DarwinImpl/Sources/Shared_DarwinImpl/NSEventImpl.swift:100-103`：只有 Control 一個修飾鍵時才算。
- `vChewing_OSNeutral_LibVanguard/Sources/LibVanguard/Session/InputSession_HandleEvent.swift:170-175、261-275`：沒有設定開關，除了沒有組字的狀態（避免送出亂碼），組字與候選窗都翻譯。
- `vChewing_OSNeutral_LibVanguard/Sources/LibVanguard/InputHandler/InputHandler_HandleCandidate.swift:73-86`：⌥⌘⌫、⌥⌘⌦ 過濾高亮的詞，⌥⌘-、⌥⌘= 降低、提高；`102-108`：Backspace、Esc、Delete 或 Shift＋←／→ 關閉候選窗；`166-207`：Tab、Space、Page Down、Page Up；`257`、`262`：Home、End。

## 對 te.ime 的意義

- PC 鍵盤的 Home、End、PageUp、PageDown、⌦ 在 MacBook 上按 Fn 組合就有，不必換掉；Mac 原生的做法是另外加上 Control 編輯鍵，這是小麥注音、威注音與 Apple 文字欄位共同的慣例。
- ⌘ 與 ⌥⌘ 組合在 te.ime 的 macOS 前端到不了組字區與候選窗（⌘ 按下就送出組字），所以不能用 ⌘←／⌘→、⌥⌘⌫。
- Mac 鍵盤印 delete 的鍵是 te.ime 的 Backspace（⌫）；「Shift＋Delete 忘詞」在 Mac 上的直覺按法是 ⇧⌫。
- Apple 候選窗的 `-`、`[`、`]` 在大千配置分別是 ㄦ、「、」，用來翻頁會讓候選窗開著時打不出這些字。

決定見 [ADR-0040](../adr/0040-mac-keyboard-preset.md)。

## 尚待確認（需實機）

1. MacBook 的 Fn＋←→↑↓⌫ 在輸入法收到的是不是 `kVK_Home`、`kVK_End`、`kVK_PageUp`、`kVK_PageDown`、`kVK_ForwardDelete`。
2. 組字中的 ⌃A、⌃E、⌃B、⌃F、⌃D、⌃H、⌃N 在常見 app（文字編輯、Safari、終端機）是否都會先交給輸入法。
3. Apple 內建注音的 Option-Shift-H 是切換半形／全形，還是只切到半形。
