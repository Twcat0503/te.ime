# ADR-0037: 注音鍵盤配置與自訂標點對照

- 狀態：已接受
- 日期：2026-12-14
- 範圍：core
- 取代：—

## 背景

注音鍵盤只有大千（`zhuyin::standard_layout`），需求 F-13「其他注音鍵盤配置（倚天 41／26 鍵、許氏、漢語拼音）」是 P2。智慧模式的標點寫死在 `zhuyin::standard_punctuation`、`half_width_punctuation`（14 個符號鍵，[ADR-0020](0020-chinese-punctuation.md)、[ADR-0034](0034-punctuation-width.md)）與 `ctrl_punctuation`（Ctrl＋符號的 6 個標點，[ADR-0023](0023-user-settings.md) 決策 5）。

維護者 2026-12-14 要求所有輸入與對應都能自訂，並決定注音鍵盤先做一鍵一個符號的 41 鍵配置（倚天 41、IBM），26 鍵與拼音延後（[研究 18](../research/18-customization-and-english-word-selection.md)）。設定的分層與按鍵寫法照 [ADR-0035](0035-keymap-actions-and-presets.md)。

## 決策

1. **鍵盤配置的設定** `zhuyin_layout`：

   | 值 | 意思 |
   | --- | --- |
   | `standard` | 大千（預設，目前的行為） |
   | `eten41` | 倚天 41 鍵 |
   | `ibm` | IBM |
   | `custom:<名稱>` | te.ime 資料夾 `keymaps/<名稱>.ini` 的自訂表 |

   - 只做一鍵一個符號的配置：每個鍵最多對一個注音符號或聲調，讀音的組法（`Syllable`）與智慧模式的讀音前綴判斷不必改，只換查表。
   - 倚天 41 與 IBM 的對照表在實作前從公開資料整理，至少兩個獨立來源一致才採用，記成研究報告（存取日、來源、可信度）；不從 LGPL／GPL 的程式碼複製（AGENTS.md「資料與授權」）。
   - Space 照舊是一聲與送出，不屬於配置。

2. **自訂鍵盤檔** `keymaps/<名稱>.ini`：
   - 第一行 `# te.ime keymap 1`，之後一行一個 `<鍵> = <注音符號或聲調>`；鍵用 ADR-0035 決策 4 的基本鍵寫法（字母、數字、`comma` 等符號名稱，不加修飾鍵），聲調寫 `ˊ` `ˇ` `ˋ` `˙`。
   - 載入時檢查：37 個注音符號與 4 個聲調鍵都要有、每個只對一個鍵、一個鍵不能對兩個符號。任何一項不符就整份不用、改用大千，並記成設定問題（ADR-0035 決策 7、8），不會讓使用者少打得出某些音。
   - 檔案上限 64 KiB，和設定檔相同；名稱只能是英數與 `-`、`_`。
   - 不做圖形化的編輯器；需要時做成獨立程式外掛（[ADR-0024](0024-extensions-and-sync.md)）。

3. **配置和其他功能的關係**
   - 智慧模式的中英判斷與「英文接注音」的切分（[ADR-0017](0017-smart-english-detection.md)、[ADR-0019](0019-split-english-before-zhuyin.md)）依目前配置的注音鍵判斷。研究 13、14 的碰撞率是以大千計算的，每個內建配置上線前都要用同樣的方式重算碰撞率與誤切率，記在研究報告；明顯變差時先在 ADR 記下再決定。（2026-12-17 補充：已於 [研究 20](../research/20-macbook-zhuyin-layouts-and-punctuation.md) 重算 `eten41` 與 `ibm`，並於 [ADR-0041](0041-mac-punctuation-preset-and-letter-tone-protection.md) 加入 IBM 字母聲調鍵保護。）
   - 標點只能放在目前配置沒用到的鍵上：換配置後和注音鍵重疊的標點不作用，記成設定問題。
   - 接在未完成按鍵後面的 `'` 照舊屬於英文字（`don't`，ADR-0034 決策 2）；英文模式照舊是按鍵本身的字元。

4. **自訂標點** `punct.<鍵> = <全形>|<半形>`：
   - `<鍵>` 是 ADR-0035 決策 4 的寫法，只允許不加修飾鍵或只加 Shift 的符號鍵（例如 `punct.lbracket`、`punct.shift+comma`）。
   - `<全形>` 是 1–4 個字（例如 `【`、`……`）；`|<半形>` 可以省略，省略時半形是按鍵本身的字元（ADR-0034 決策 1、2）。
   - 改的是 14 個符號鍵的輸出，也可以在配置沒用到的其他符號鍵加上新的標點（例如 `punct.shift+backslash = ｜`）；新加的標點和原本的 14 個一樣跟著全形／半形開關，也能列進 `half_width_punctuation`。
   - 設定成目前配置的注音鍵時那一行不用（決策 3）。
   - 送出的方式照 ADR-0034 決策 2：全形與自訂的半形由輸入法送出；半形是按鍵本身的字元時，沒有組字就交給 app。

5. **修飾鍵＋符號的標點** `mod_punct.<按鍵> = <字>`：
   - 延伸 `ctrl_punctuation`：`ctrl_punctuation = on` 時照舊有 6 個預設的 Ctrl＋符號標點，`mod_punct.*` 可以改掉或新增。
   - `<按鍵>` 要有 `ctrl`、`alt` 或 `super`（例如 `mod_punct.alt+shift+comma = ，`）；和 ADR-0035 的全域動作用同一個鍵時，全域動作優先，設定視窗提示。
   - macOS 依 Apple 內建注音的按鍵（[研究 06](../research/06-macos-keys-and-shortcuts.md)：⌥⇧ 系列）做成一組可選的預設值；實際按鍵要先在 Mac 上記錄（需求規格 macOS 段的待確認），記錄前不加。（2026-12-17 補充：已於 [研究 20](../research/20-macbook-zhuyin-layouts-and-punctuation.md) 實測，並依 [ADR-0041](0041-mac-punctuation-preset-and-letter-tone-protection.md) 設 `punctuation_preset = mac` 為 macOS 預設。）

6. **設定視窗**：鍵盤配置在「詞庫與英文」頁、自訂標點在「標點」頁（[ADR-0036](0036-settings-tabs-and-shortcut-recording.md)）。自訂標點以表格列出 14 個符號鍵與新增的鍵，可以改全形、半形；自訂鍵盤檔只顯示名稱、檢查結果與「打開 keymaps 資料夾」。

7. **驗證**：每個內建配置有 golden 測試（以那個配置打出幾個代表的詞），自訂鍵盤檔與標點的檢查有單元測試；碰撞率重算見決策 3；評測集（[ADR-0015](0015-conversion-evaluation-and-latency.md)）在大千下的結果不能變。

## 考慮過的選項

- **26 鍵（許氏、倚天 26）與漢語拼音一起做**：多個符號共用一個鍵，要在組字時消歧，會改 `Syllable` 的組法與智慧模式的判斷，碰撞率也要全部重測；延後另開 ADR。
- **在設定視窗逐鍵編輯 42 個鍵**：介面複雜、容易漏鍵打不出字，先只支援文字檔並嚴格檢查。
- **標點蓋過注音鍵**：讓使用者完全自由，但會讓某些音打不出來，違反防呆（ADR-0035 決策 7）。
- **依平台自動換標點預設值**（macOS 用 ⌥⇧）：三個平台的預設行為會分歧；做成可選的預設值，由使用者選。（2026-12-17 補充：已由 [ADR-0041](0041-mac-punctuation-preset-and-letter-tone-protection.md) 取代，比照 ADR-0040 讓 macOS 預設 `mac` 標點風格、Windows／Linux 預設 `standard`。）

## 後果

- 需求 F-13 的 41 鍵配置有了做法；26 鍵、拼音仍是 P2，另開 ADR。
- `standard_punctuation`、`half_width_punctuation`、`ctrl_punctuation` 從固定的函式改成「預設表＋設定」，`MARKS` 與 `MarkSet`（目前固定 14 個）要能容納新增的鍵；三個設定視窗的「標點」區要能顯示新增的鍵。
- 中英判斷、切分、標點都要依目前的配置判斷，配置成為 `Engine` 的設定之一，換配置時清除組字。
- `te-sync` 同步 `settings.ini` 時 `zhuyin_layout` 跟著同步；`keymaps/` 的同步在 ADR-0028 定案前處理，沒有同步到的裝置找不到自訂檔時改用大千並記成問題。
- 未驗證、要實機確認的：各配置在四個平台的實機打字、非 US 實體鍵盤（ISO、JIS）上的鍵位。
