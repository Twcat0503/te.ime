# te.ime 研究報告：MacBook 注音鍵位、Apple 標點與 41 鍵配置碰撞分析

- 研究範圍：對照 Apple 官方 MacBook／繁體注音鍵盤標準（`ZhuyinBopomofo`、`ZhuyinEten`、`TCIM` 與官方文件）與 `te.ime` 現行映射標準，實測 ANSI／ISO／JIS 在 macOS `UCKeyTranslate` 下的鍵碼差異，並依 [ADR-0037](../adr/0037-zhuyin-layouts-and-punctuation-maps.md) 決策 1、3 整理倚天 41 鍵（`eten41`）、IBM（`ibm`）對照表與重算智慧模式碰撞率及 IBM 字母聲調鍵保護效果。
- 研究日期：2026-12-17（存取與實測日皆為 2026-12-17）
- 研究性質：在本機 macOS（27.2，Apple Silicon）呼叫 Carbon API（`TISCreateInputSourceList`、`UCKeyTranslate`、`LMGetKbdType`）、查閱系統內建 `TCIM` 與 `ioreg`、讀 Apple 官方支援頁面與小麥注音／libchewing／威注音原始碼，並以 Python 腳本計算 SCOWLv2 與 `BPMFBase.txt`／`sentences.tsv` 碰撞與誤切數據。
- 可信度：【已驗證】直接讀到系統鍵盤表、API 回傳、官方原文或開源原始碼；【已驗證，本機計算】以上述資料在本機腳本算得；【搜尋摘要】由搜尋摘要取得（未單獨進入 TCIM 實機互動）；【推論】依已驗證事實推斷。

## 結論

1. **41 個大千注音與聲調鍵 100% 一致**【已驗證】：本機 `ioreg` 顯示台灣版 MacBook 內建鍵盤為 `KeyboardLanguage = "Zhuyin Bopomofo"`、`StandardType = 0`（ANSI）。透過 Carbon API 實測 Apple 內建 `com.apple.keylayout.ZhuyinBopomofo`，37 個注音符號鍵與 4 個聲調鍵（`6`=`ˊ`、`3`=`ˇ`、`4`=`ˋ`、`7`=`˙`、`Space`=一聲）與 `te.ime` 的 `zhuyin::standard_layout`（及 `overrideKeyboard("com.apple.keylayout.US")`）**41 鍵完全相同**。此外，Apple `ZhuyinBopomofo` 的 `alphaLock`（Caps Lock）層全面輸出半形小寫字母與半形符號，與 `te.ime` macOS 預設 `caps_lock = lower` 一致。
2. **台灣標準名稱釐清**【已驗證】：台灣通用大千式 41 鍵排列在 Apple 內建注音、微軟注音、小麥注音、威注音與新酷音皆一致；網路常誤傳的「CNS 13325」實為 ISO/IEC 8859-3（拉丁字母第 3 號）的國家標準，並非注音鍵盤標準（台灣相關標準為 CNS 11643／14754 字集音序與 CNS 14484 鍵盤配置系列）。
3. **Apple 官方標點與 `te.ime` 現行表有明確差異**【已驗證】：
   - `ZhuyinBopomofo` `uchr` 層把 `\`（Enter 上方）映射為頓號 `、`（U+3001）、`` ` `` 映射為中點 `·`（U+00B7）、`Option+-` 映射為破折號 `—`（U+2014）；`'` 與 `Shift+'` 維持半形引號（不映射為 `、`／`；`）；`[` `]` `{` `}` 映射為 `「」『』`、`Shift+,` `.` 映射為 `，。`、`Shift+` `` ` `` 在 ANSI 為 `~`（`ZhuyinEten` 為 `～`）。
   - Apple《中文與粵語輸入法使用手冊》另載 `Option+Shift+H`（使用半形標點）、`Option+Shift+B`（表情與標點視窗）、`Shift+Delete`（復原上一次替換）、`Control+Shift+Z/E`（切換注音／倚天）；一般說明指 `Option+;` 打 `；`、`Option+Shift+,/.` 打 `《》`【搜尋摘要】。
4. **JIS 非 ANSI 鍵盤即使呼叫 `overrideKeyboard("com.apple.keylayout.US")` 仍會標點錯位**【已驗證】：以 `UCKeyTranslate` 分別傳入 `kbdType = 40 (ANSI)`、`41 (ISO)`、`42 (JIS)` 實測 `com.apple.keylayout.US`，ANSI 與 ISO 在 41 個注音鍵及 14 個標點鍵一致（僅 ISO 會互換 `kVK_ANSI_Grave(50)` 與 `kVK_ISO_Section(10)`），但 JIS 會套用 US layout 內建的 JIS mapSet，導致 7 個符號鍵錯位（`LBrkt(33)`→`@`/`` ` ``、`RBrkt(30)`→`[`/`{`、`Bkslsh(42)`→`]`/`}`、`Quote(39)`→`:`/`*`、`Semi(41)+Shift`→`+`、`Minus(27)+Shift`→`=`、`Equal(24)`→`^`/`~`）。前端改以 `kVK_ANSI_*` 硬體鍵碼對應可根本避免。
5. **倚天 41 鍵（`eten41`）與 IBM（`ibm`）對照表多來源 100% 一致**【已驗證】：
   - `eten41` 經 Apple `com.apple.keylayout.ZhuyinEten`（及 `TCIM` 的 `ZhuyinEten.keylayout`）、`openvanilla/McBopomofo`、`chewing/libchewing` 三個獨立來源交叉核對完全一致。
   - `ibm` 經 `openvanilla/McBopomofo`、`chewing/libchewing` 兩個獨立來源交叉核對完全一致。
6. **碰撞率重算與 IBM 字母聲調鍵保護**【已驗證，本機計算】：
   - `eten41` 與 `ibm` 在智慧模式下的英文碰撞與誤切率顯著高於大千；尤其 `ibm` 把字母 `m` 當作二聲（`ˊ`），未保護時會把 `am`、`small`、`smart`、`optimism` 等 282 個常見英文字（size 35）誤判為注音。
   - 加入「字母聲調鍵延後完成（前瞻英文詞表）＋不從英文字切分字母聲調」保護後，`ibm` 的 size 35 碰撞由 **282 字（0.726%）降至 32 字（0.082%，降幅 88.7%）**，size 60−50 誤切由 **5.33% 降至 2.97%**，且對 `core/te-data/eval/sentences.tsv` 全部 140 句（含 128 個二聲 `m` 音節）**零誤判（0／128）**。

## 來源對照細節

### 1. Apple `com.apple.keylayout.ZhuyinBopomofo`（macOS 27.2，`kbdType=40` ANSI）

透過 Carbon `TISCreateInputSourceList` 取得 `com.apple.keylayout.ZhuyinBopomofo` 的 `uchr` 並呼叫 `UCKeyTranslate`（`kUCKeyActionDown`、`kUCKeyTranslateNoDeadKeysMask`）：

| 按鍵（ANSI） | None | Shift | Option | Option+Shift | Caps Lock |
| --- | --- | --- | --- | --- | --- |
| `Grave` | `·` (U+00B7) | `~` | `` ` `` | `~` | `` ` `` |
| `1`–`0` | `ㄅ ㄉ ˇ ˋ ㄓ ˊ ˙ ㄚ ㄞ ㄢ` | `! @ # $ % ^ & * ( )` | `1`–`0` | `! @ # $ % ^ & * ( )` | `1`–`0` |
| `Minus` (`-`) | `ㄦ` | `_` | `—` (U+2014) | `_` | `-` |
| `Equal` (`=`) | `=` | `+` | `=` | `+` | `=` |
| `LBrkt` / `RBrkt` | `「` / `」` | `『` / `』` | `[` / `]` | `{` / `}` | `[` / `]` |
| `Bkslsh` (`\`) | `、` (U+3001) | `\|` | `\` | `\|` | `\` |
| `Semi` (`;`) | `ㄤ` | `:` | `;` | `:` | `;` |
| `Quote` (`'`) | `'` | `"` | `'` | `"` | `'` |
| `Comma` / `Period` | `ㄝ` / `ㄡ` | `，` / `。` | `,` / `.` | `<` / `>` | `,` / `.` |
| `Slash` (`/`) | `ㄥ` | `?` | `/` | `?` | `/` |
| `A`–`Z`（其餘 26 字母） | 對應大千符號 | 大寫 `A`–`Z` | 小寫 `a`–`z` | 大寫 `A`–`Z` | 小寫 `a`–`z` |

- `com.apple.keylayout.ZhuyinEten` 在 `uchr` 層的 `Shift` 會直接送出全形標點（如 `Shift+1`→`！`、`Shift+/`→`？`、`Shift+Grave`→`～`）與全形小寫字母 `ａ`–`ｚ`，其中 `1 2 3 4` 為 `˙ ˊ ˇ ˋ`、`;` 為 `ㄗ`、`'` 為 `ㄘ`、`,` `.` `/` 為 `ㄓ ㄔ ㄕ`、`-` `=` 為 `ㄥ ㄦ`。

### 2. ANSI (`40`)／ISO (`41`)／JIS (`42`) 在 `com.apple.keylayout.US` 的實測差異

| 按鍵（keyCode） | ANSI (`40`) | ISO (`41`) | JIS (`42`) | 影響 |
| --- | --- | --- | --- | --- |
| `kVK_ANSI_Grave` (50) | `` ` `` / `~` | `` ` `` / `~`（實體左上角送 `ISO_Section(10)`） | `` ` `` / `~` | ISO 左上角鍵變成 `§` / `±` |
| `kVK_ISO_Section` (10) | `§` / `±` | `§` / `±` | `§` / `±` | ISO 多出的鍵 |
| `kVK_ANSI_LeftBracket` (33) | `[` / `{` | `[` / `{` | `@` / `` ` `` | JIS 標點錯位 |
| `kVK_ANSI_RightBracket` (30) | `]` / `}` | `]` / `}` | `[` / `{` | JIS 標點錯位 |
| `kVK_ANSI_Backslash` (42) | `\` / `\|` | `\` / `\|` | `]` / `}` | JIS 標點錯位 |
| `kVK_ANSI_Quote` (39) | `'` / `"` | `'` / `"` | `:` / `*` | JIS 標點錯位 |
| `kVK_ANSI_Semicolon` (41) | `;` / `:` | `;` / `:` | `;` / `+` | JIS Shift+`;` 錯位 |
| `kVK_ANSI_Minus` (27) | `-` / `_` | `-` / `_` | `-` / `=` | JIS Shift+`-` 錯位 |
| `kVK_ANSI_Equal` (24) | `=` / `+` | `=` / `+` | `^` / `~` | JIS 符號錯位 |

### 3. 倚天 41 鍵（`eten41`）與 IBM（`ibm`）41 鍵對照表

- **`eten41`**（來源：macOS `ZhuyinEten.keylayout`、McBopomofo `CreateETenLayout`、libchewing `et.rs`，三方完全一致）：
  - 聲母：`b`=ㄅ, `p`=ㄆ, `m`=ㄇ, `f`=ㄈ, `d`=ㄉ, `t`=ㄊ, `n`=ㄋ, `l`=ㄌ, `v`=ㄍ, `k`=ㄎ, `h`=ㄏ, `g`=ㄐ, `7`=ㄑ, `c`=ㄒ, `,`=ㄓ, `.`=ㄔ, `/`=ㄕ, `j`=ㄖ, `;`=ㄗ, `'`=ㄘ, `s`=ㄙ
  - 介音與韻母：`e`=ㄧ, `x`=ㄨ, `u`=ㄩ, `a`=ㄚ, `o`=ㄛ, `r`=ㄜ, `w`=ㄝ, `i`=ㄞ, `q`=ㄟ, `z`=ㄠ, `y`=ㄡ, `8`=ㄢ, `9`=ㄣ, `0`=ㄤ, `-`=ㄥ, `=`=ㄦ
  - 聲調：`2`=ˊ, `3`=ˇ, `4`=ˋ, `1`=˙（`Space`=一聲）
- **`ibm`**（來源：McBopomofo `CreateIBMLayout`、libchewing `ibm.rs`，兩方完全一致）：
  - 聲母：`1`=ㄅ, `2`=ㄆ, `3`=ㄇ, `4`=ㄈ, `5`=ㄉ, `6`=ㄊ, `7`=ㄋ, `8`=ㄌ, `9`=ㄍ, `0`=ㄎ, `-`=ㄏ, `q`=ㄐ, `w`=ㄑ, `e`=ㄒ, `r`=ㄓ, `t`=ㄔ, `y`=ㄕ, `u`=ㄖ, `i`=ㄗ, `o`=ㄘ, `p`=ㄙ
  - 介音與韻母：`a`=ㄧ, `s`=ㄨ, `d`=ㄩ, `f`=ㄚ, `g`=ㄛ, `h`=ㄜ, `j`=ㄝ, `k`=ㄞ, `l`=ㄟ, `;`=ㄠ, `z`=ㄡ, `x`=ㄢ, `c`=ㄣ, `v`=ㄤ, `b`=ㄥ, `n`=ㄦ
  - 聲調：`m`=ˊ, `,`=ˇ, `.`=ˋ, `/`=˙（`Space`=一聲）

### 4. 智慧模式碰撞率重算（`BareInitial::English`）

以 `data/mcbopomofo/BPMFBase.txt`（1,417 個已知音節）、`data/scowl/en_US-{35,50,60}.txt`（純小寫英文字母字數分別為 38,856 / 70,631 / 88,951）與 V8 切分規則（詞表 size 50，評測 `size 60 - size 50 = 18,320` 字的誤切）在本機重算：

| 配置 | size 35 碰撞 | size 50 碰撞 | size 60−50 V8 誤切 | 3／4 位數字碰撞 | 衝突與特性 |
| --- | --- | --- | --- | --- | --- |
| `standard`（大千） | 16 (0.041%) | 35 (0.050%) | 166 (0.91%) | 11.7% | 基準；`b co fm g h i k m n no o p t u up y` |
| `eten41`（倚天 41） | 26 (0.067%) | 58 (0.082%) | 928 (5.07%) | 6.7% | 新增 `a be dew e ha hi ma me mew new pa pea pew pi s va vi w x xi` 碰撞；`'` 為注音 `ㄘ` |
| `ibm`（未保護） | 282 (0.726%) | 519 (0.735%) | 976 (5.33%) | 0.0% | 字母 `m` 為二聲，導致 `am`, `small`, `smart`, `time`, `ism`, `optimism` 等大量誤轉 |
| `ibm`（字母聲調保護） | 32 (0.082%) | 66 (0.093%) | 545 (2.97%) | 0.0% | 延後完成＋不切分英文字母聲調；對 `sentences.tsv` 140 句（128 個二聲）0 誤判 |

#### IBM 保護機制的實證細節
- `BPMFBase.txt` 中所有以 `m` 結尾、且只含英文字母的合法二聲讀音中，在 SCOWL size 50 詞表內為某更長英文字前綴的共有 20 組（例如 `am`/`ㄧˊ`→`amazing`、`sm`/`ㄨˊ`→`small`、`om`/`ㄘˊ`→`omit`、`xm`/`ㄢˊ`→`xml`、`gm`/`ㄛˊ`→`gmo`、`ism`/`ㄗㄨˊ`→`isms`）。
- 若延後完成二聲（直到下一鍵不再延續 size 50 英文前綴才送出音節，或在 Space／Enter／標點／游標移動時完成音節），再搭配「不對英文字（非數字）觸發字母聲調鍵切分」，140 句中文評測（`sentences.tsv`）裡 128 個 `m` 音節與其下一音節均未撞成 size 50 英文前綴（0／128）。

## 參考來源（存取日 2026-12-17）

1. Apple Support HT102743：*How to identify your Apple keyboard layout by country or region*，<https://support.apple.com/en-us/102743>【搜尋摘要／本機 `ioreg` 驗證】
2. Apple〈Chinese and Cantonese Input Method User Guide〉：`cimkeyt36646`、`cim12992`（已在研究 19 讀取原文），搭配搜尋摘要〈在 Mac 上輸入中文標點符號和特殊字元〉【搜尋摘要】
3. 本機 macOS 27.2 `TISCreateInputSourceList`／`UCKeyTranslate` 實測：`com.apple.keylayout.ZhuyinBopomofo`、`com.apple.keylayout.ZhuyinEten`、`com.apple.keylayout.US` 及 `/System/Library/Input Methods/TCIM.app/Contents/PlugIns/TCIM_Extension.appex/Contents/Resources/ZhuyinEten.keylayout`【已驗證】
4. `openvanilla/McBopomofo`：`Source/Engine/Mandarin/Mandarin.cpp`（`CreateStandardLayout`、`CreateIBMLayout`、`CreateETenLayout`）、`Source/Data/BPMFPunctuations.txt`【已驗證】
5. `chewing/libchewing`：`src/editor/zhuyin_layout/{standard,et,ibm}.rs`、`src/conversion/symbol.rs`【已驗證】
6. `vChewing/vChewing-macOS`：`Packages/vChewing_OSNeutral_LibVanguard/Sources/Shared/Resources/data-punctuations.txt`、`LatinKeyboardMappings.swift`【已驗證】
7. 台灣國家標準澄清：CNS 13325 為 ISO/IEC 8859-3（拉丁字母第 3 號）；中文字碼與排序為 CNS 11643／CNS 14754、辦公鍵盤配置系列為 CNS 14484【搜尋摘要】

## 決策連結

依本研究實測與維護者 2026-12-17 選擇，開立 [ADR-0041](../adr/0041-mac-punctuation-preset-and-letter-tone-protection.md)，並接續實作 [ADR-0037](../adr/0037-zhuyin-layouts-and-punctuation-maps.md)。
