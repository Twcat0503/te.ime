# ADR-0041: Mac 標點風格（macOS 預設）、字母聲調鍵保護與非 ANSI 鍵碼對應

- 狀態：已接受
- 日期：2026-12-17
- 範圍：core, macos
- 取代：ADR-0037「考慮過的選項」裡「不依平台自動換標點預設值」的結論
- 依據：[研究 20](../research/20-macbook-zhuyin-layouts-and-punctuation.md)、[ADR-0037](0037-zhuyin-layouts-and-punctuation-maps.md)、[ADR-0020](0020-chinese-punctuation.md)

## 背景

1. **MacBook 與 Apple 內建注音的差異**：研究 20 實測本機 macOS 27.2 `com.apple.keylayout.ZhuyinBopomofo` 與 Apple 官方文件後確認：41 個大千注音與聲調鍵與 `te.ime` 100% 一致，但中文標點不同——Apple 以 `\`（反斜線鍵）打頓號 `、`、保留 `'`／`"`、`Option+-` 打破折號 `—`、`Option+;` 打 `；`、`Option+Shift+,/.` 打 `《》`，並以 `Option+Shift+H` 切換半形標點。維護者 2026-12-17 決定比照 [ADR-0040](0040-mac-keyboard-preset.md) 新增 `mac` 標點風格並設為 macOS 預設，同時保留 `standard`（現行小麥／新酷音表）可切換；`Option+Shift+H` 不設為預設快捷鍵，改放進設定視窗的快捷鍵選單供選用。
2. **41 鍵注音配置與 IBM 字母聲調鍵保護**：ADR-0037 決策 3 要求在實作倚天 41 鍵（`eten41`）與 IBM（`ibm`）前重算智慧模式碰撞率。研究 20 重算發現 `ibm` 把英文字母 `m` 當作二聲（`ˊ`），導致 `am`、`small`、`smart`、`optimism` 等 282 個常見英文詞幹（SCOWL size 35）在未保護時被誤轉成注音。維護者 2026-12-17 決定在實作 `eten41` 與 `ibm` 時一併加入字母聲調鍵保護。
3. **macOS 非 ANSI 鍵盤的標點錯位**：研究 20 以 `UCKeyTranslate` 實測發現，JIS 鍵盤即使呼叫 `overrideKeyboard("com.apple.keylayout.US")`，仍會套用 US layout 內的 JIS mapSet 使 `[ ] \ ' ; - =` 等 7 個符號鍵錯位。

## 決策

### 1. 標點風格 `punctuation_preset`（取代 ADR-0037 不依平台換預設的結論）

| `punctuation_preset` | 設定視窗顯示 | 預設平台 | 說明 |
| --- | --- | --- | --- |
| `standard` | 標準（小麥／新酷音） | Windows、Linux | 沿用 ADR-0020／ADR-0034 的 14 個符號鍵（`'`→`、`、Shift+`'`→`；`） |
| `mac` | Mac 鍵盤（Apple 內建） | macOS | 貼合 Apple 繁體注音：`\`→`、`、保留 `'` 與 `"`，並附 `Option` 標點預設 |

- 引擎未套用設定時預設 `standard`（不影響既有預設與無設定測試）。三個平台都能選擇這兩種風格；未寫 `punctuation_preset` 的設定檔經 `te-sync` 同步時，各平台用自己的預設。
- **`mac` 風格的符號鍵（13 個，皆可受 `chinese_punctuation` 與 `half_width_punctuation` 控制，亦可被 `punct.*` 覆蓋或設為 `none`）**：

  | 按鍵 | 全形 | 半形 | 說明 |
  | --- | --- | --- | --- |
  | Shift＋`,` (`<`) | `，` | `,` | 同 `standard` |
  | Shift＋`.` (`>`) | `。` | `.` | 同 `standard` |
  | `\` | `、` | `\` | Apple 內建注音頓號鍵 |
  | Shift＋`;` (`:`) | `：` | `:` | 同 `standard` |
  | Shift＋`/` (`?`) | `？` | `?` | 同 `standard` |
  | Shift＋`1` (`!`) | `！` | `!` | 同 `standard` |
  | `[` / `]` | `「` / `」` | `[` / `]` | 同 `standard` |
  | Shift＋`[` / `]` (`{` / `}`) | `『` / `』` | `{` / `}` | 同 `standard` |
  | Shift＋`9` / `0` (`(` / `)`) | `（` / `）` | `(` / `)` | 同 `standard` |
  | Shift＋`` ` `` (`~`) | `～` | `~` | 同 `standard` |

  `'`、`"` 不列入 `mac` 符號鍵，交由英文／應用程式照常輸出（`` ` `` 仍預留給 M4 符號選單）。
- **`mac` 風格的修飾鍵標點預設（智慧模式；皆可被 `mod_punct.*` 覆蓋或以 `none` 關閉）**：
  - `alt+semicolon`（Option＋`;`）→ `；`
  - `alt+minus`（Option＋`-`）→ `—`
  - `alt+shift+comma`（Option＋Shift＋`,`）→ `《`
  - `alt+shift+period`（Option＋Shift＋`.`）→ `》`
- **`ctrl_punctuation = on`**：無論 `punctuation_preset` 為何，照舊補上 6 個 `Ctrl+符號` 標點（可再由 `mod_punct.*` 覆蓋）；且所有 `key.global.*` 動作（含 `shift_toggle`、`punctuation_toggle_key`）一律優先於 `mod_punct`。

### 2. `Option+Shift+H`（`alt+shift+h`）不設為預設，納入快捷鍵選單

- 維持 ADR-0034「`punctuation_toggle_key` 預設空白（關閉）」的決定；在 Windows、macOS、Linux 三個設定視窗的「切換全形／半形標點的快捷鍵」下拉選單加入 `alt+shift+h`（macOS 顯示 `⌥⇧H`、Windows／Linux 顯示 `Alt＋Shift＋H`）供使用者選用。

### 3. 41 鍵注音配置（ADR-0037）與智慧模式字母聲調鍵保護

- 依 ADR-0037 實作 `zhuyin_layout`：`standard`（預設，大千）、`eten41`（倚天 41 鍵）、`ibm`（IBM）、`custom:<名稱>`（`<te.ime 資料夾>/keymaps/<名稱>.ini`）。切換配置時清除當前組字。
- **字母聲調鍵保護**（適用於任何把 ASCII 字母當聲調鍵的配置，例如 `ibm` 的 `m`=`ˊ`，且引擎已掛上 `word_list`）：
  1. **直接完成音節時的前瞻延後**：組字中已有注音按鍵、尚未轉成英文，此時收到 ASCII 字母聲調鍵且可組成合法音節時，若 `keys + 該字母` 是 `word_list` 中**某個更長英文字的前綴**（`WordList::has_longer_prefix`），不立即完成音節，先把該字母記進 `keys` 並暫存待定聲調（讀音提示框照常顯示含該聲調的完整讀音，如 `ㄧˊ`）。
     - 若下一個未按 Shift 的智慧模式字元 `nx` 使 `keys + nx` 仍符合 `word_list` 任何字的前綴（`WordList::has_prefix`，例如 `am`→`ama`、`sm`→`sma`），取消待定聲調並轉為英文段。
     - 若 `nx` 不再符合英文前綴（例如接下一個注音按鍵或數字），先依待定聲調完成音節，再以新狀態處理 `nx`。
     - 若按下 `Backspace`，退回該聲調字元並重算讀音。
     - 若按下 `Space`、`Enter`、標點、方向鍵、開啟候選窗、Shift＋字母、或其他非單純打字的按鍵／送出組字，先依待定聲調完成音節再執行原動作。
  2. **不從英文字切分字母聲調鍵**：在 `split_english` 中，若觸發的聲調鍵是 ASCII 字母，只允許數字串切分，不允許英文字母詞切分，避免 `-ism`、`-om`、`-hm` 結尾的冷門英文單字（如 `optimism`、`tourism`、`random`、`algorithm`）被誤切出 `m` 二聲。

### 4. macOS 非 ANSI 鍵盤的硬體鍵碼對應

- 在 `frontends/macos/` 將 47 個 `kVK_ANSI_*` 實體鍵碼直接對應為 US ANSI 字元（當無 `Ctrl`/`Alt`/`Cmd` 快捷鍵修飾時依 `Shift` 狀態取未按或按 `Shift` 的字元；有快捷鍵修飾時取未按 `Shift` 的基準鍵，使 `Option+-`、`Option+;`、`Option+Shift+,`、`Option+Shift+H` 在任何實體鍵盤與 `overrideKeyboard` 下回報一致的 US 按鍵）。
- 數字鍵盤（`keypadKeyCodes`）與非 ANSI 鍵碼（例如 ISO `kVK_ISO_Section`、JIS `kVK_JIS_Yen`／`kVK_JIS_Underscore`）仍回退使用 `NSEvent.characters`／`charactersIgnoringModifiers`。

## 考慮過的選項

- **維持 `standard` 作為 macOS 標點預設**：macOS 使用者按習慣的 `\` 打不出頓號、按 `'` 反而不小心打出頓號、也無法用 `Option+-` 打破折號。做成可切換的 `mac` 預設較符合 macOS 慣例（與 ADR-0040 一致）。
- **直接停用 IBM 的智慧英文轉換**：完全放棄 `ibm` 下的中英混打；加入字母聲調鍵保護後 `ibm` 仍能流暢混打常見英文，同時對 140 句中文評測集維持 0 誤判。
- **在 `ibm` 保護裡把精確符合短詞（如 `am`、`rm`）在 Space 時也強迫轉成英文**：會讓單字「移」（`am`＋Space）永遠打不出來；因此只針對有「更長英文字前綴」的情況延後並在後續鍵消歧，Space 照常完成「移」，保留使用者控制權。

## 後果

- macOS 使用者在未寫 `punctuation_preset` 時改為使用 Apple 內建注音的標點按鍵（`\`→`、`、`'` 留給英文、`Option+-`→`—`、`Option+;`→`；`）；習慣小麥／新酷音標點者可在設定視窗「標點 → 標點風格」或 `settings.ini` 設回 `punctuation_preset = standard`。
- 實作 [ADR-0037](0037-zhuyin-layouts-and-punctuation-maps.md) 的 `zhuyin_layout`（`standard`、`eten41`、`ibm`、`custom:<名稱>`）、`punct.*` 與 `mod_punct.*`（設定視窗 GUI 逐條編輯器另保留至後續介面擴充，三平台設定視窗先提供配置選擇、`keymaps` 資料夾按鈕、標點風格選擇與動態符號表）。
- 尚未在實機驗證的項目：Windows／Linux 選擇 `mac` 標點與各配置打字、macOS JIS／ISO 硬體實機、三平台設定視窗的新選項實機操作。
