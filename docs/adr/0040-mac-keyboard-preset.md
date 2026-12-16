# ADR-0040: Mac 鍵盤的按鍵風格與 macOS 的預設風格

- 狀態：已接受
- 日期：2026-12-16
- 範圍：core, macos
- 取代：ADR-0039 決策 1 的預設風格名稱 `default`；ADR-0035「考慮過的選項」裡「不依平台選風格」的結論

## 背景

維護者 2026-12-16 要求：「針對在 Mac 上的鍵盤做特殊的鍵位映射（原生 MacBook 鍵盤的鍵位），以及 Mac 中預設為原生 Mac 鍵位，並且可選。」

- 目前只有一個內建風格 `default`（[ADR-0039](0039-keymap-default-preset-and-shift.md) 決策 1），用的是 PC 鍵盤的 Home、End、PageUp、PageDown 與 Delete（⌦）。MacBook 的內建鍵盤沒有這些鍵，要按 Fn＋←→↑↓⌫；macOS 的文字欄位另有一組 Control 編輯鍵，小麥注音與威注音在組字時也用它們（[研究 19](../research/19-mac-keyboard-keys.md)）。
- [ADR-0035](0035-keymap-actions-and-presets.md) 的「考慮過的選項」否決了「依平台自動選風格（macOS 預設 Mac 筆電風格）」，理由是預設行為會在平台之間分歧；決策 9 要求新風格先查證按鍵的來源。這份 ADR 依維護者的要求改變前者，來源在研究 19。
- macOS 改用 Mac 的風格後，`default` 在 Mac 上就不是預設，名稱會誤導。維護者同日決定改名為 `pc`。`preset` 還沒發布過（CHANGELOG 的 Unreleased），改名不影響使用者。

## 決策

1. **兩個內建風格**

   | `preset` | 設定視窗顯示 | 內容 | 預設的平台 |
   | --- | --- | --- | --- |
   | `pc` | PC 鍵盤 | ADR-0035 決策 3 表格裡「目前的行為」那一欄，也就是原本的 `default` | Windows、Linux |
   | `mac` | Mac 鍵盤 | `pc` 的所有鍵，再加上決策 2 的鍵 | macOS |

   - 名稱說的是照哪一種鍵盤的按鍵（PC 鍵盤、Mac 鍵盤），不是照哪一個輸入法或公司，符合 ADR-0039 決策 1「以描述行為的名稱命名」的用意；維護者 2026-12-16 選定。
   - 不收 `default` 這個別名（ADR-0039 決策 1 對 `asus` 也是這樣）：設定檔寫 `preset = default` 會記成設定問題（值不能用），照平台的預設風格。
   - 引擎還沒套用設定時（測試、還沒讀到設定檔）用 `pc`，和以前相同。

2. **`mac` 多出的鍵**：每個用到 ←、→、↓、↑、Home、End、⌫、⌦、PageDown 的動作，加上 macOS 文字欄位裡等效的 Control 鍵；⇧⌦ 加上 ⇧⌫。

   | 動作 | `pc` | `mac` 另加 |
   | --- | --- | --- |
   | `key.comp.backspace` | `backspace` | `ctrl+h` |
   | `key.comp.delete` | `delete` | `ctrl+d` |
   | `key.comp.home` | `home` | `ctrl+a` |
   | `key.comp.end` | `end` | `ctrl+e` |
   | `key.comp.left` | `left` | `ctrl+b` |
   | `key.comp.right` | `right` | `ctrl+f` |
   | `key.comp.open_candidates` | `down` | `ctrl+n` |
   | `key.cand.next` | `down, right` | `ctrl+n, ctrl+f` |
   | `key.cand.prev` | `up, left` | `ctrl+p, ctrl+b` |
   | `key.cand.first` | `home` | `ctrl+a` |
   | `key.cand.last` | `end` | `ctrl+e` |
   | `key.cand.page_next` | `space, pagedown` | `ctrl+v` |
   | `key.cand.cancel` | `escape, backspace, delete` | `ctrl+h, ctrl+d` |
   | `key.cand.forget` | `shift+delete` | `shift+backspace` |

   - 等效關係照 Apple〈Mac keyboard shortcuts〉：⌃A、⌃E 是行首、行尾，⌃F、⌃B 是前後一個字元，⌃N、⌃P 是下、上一行，⌃D 等於 Fn-Delete（向右刪除），⌃H 等於 Delete（⌫）。⌃V 下一頁是小麥注音與威注音的做法（Apple 的頁面沒有列）。候選窗的 ⌃F、⌃B 照小麥注音移動高亮；te.ime 的 →、← 本來就是下一個、上一個候選，和 ⌃F、⌃B 一致。
   - 小麥注音與威注音在組字時都把這些 Control 鍵當成編輯鍵，所以 `mac` 讓它們在組字時編輯組字，不照 [ISSUE-0008](../issues/0008-macos-keys-shortcuts-mode.md) 的做法先送出組字再交給 app。其他 Control 組合照舊；沒有組字時所有 Control 組合都交給 app。
   - ⇧⌫：Mac 鍵盤印 delete 的鍵是 ⌫，「Shift＋Delete 忘詞」在 Mac 上會按成 ⇧⌫；Apple 繁體中文輸入法的 Shift-Delete 也是復原上一次的替換。⇧⌦（MacBook 是 ⇧Fn⌫）照樣能用。
   - Home、End、PageUp、PageDown、⌦ 照樣保留：MacBook 的 Fn＋←→↑↓⌫ 就是這些鍵（Apple 文件），外接的 PC 鍵盤也有。
   - 全域動作（切換中英、切換全形／半形標點）照舊由 `shift_toggle`、`punctuation_toggle_key` 或 `key.global.*` 決定，兩個風格相同。

3. **macOS 預設 `mac`**：`preset` 的預設值依平台決定，和 `caps_lock` 一樣（[ADR-0023](0023-user-settings.md)）。三個平台都能選這兩個風格：設定視窗的「按鍵的風格」或設定檔的 `preset`。沒寫 `preset` 的設定檔經 te-sync 同步到其他平台時，各平台用自己的預設；寫了的照寫的。

4. **檢查**（ADR-0035 決策 6）：macOS 的 `mac` 沒有任何檢查結果，因為 macOS 常見的 app 快捷鍵是 ⌘ 而不是 ⌃。在 Windows、Linux 選 `mac` 時，⌃A、⌃F、⌃N、⌃P、⌃V 會列成「遮蔽」（常見的 app 快捷鍵），只是提示，可以存。

## 考慮過的選項

- **⌘←、⌘→ 到開頭、結尾**：這是 Apple 文件的文字欄位用法，但 macOS 前端在 ⌘ 按下時就送出組字（ISSUE-0008 在 2026-12-10 的修正，否則 app 不執行 ⌘A 這類快捷鍵），⌘ 的組合到不了組字區與候選窗。威注音忘詞的 ⌥⌘⌫ 也因此不能用。
- **Apple 候選窗換列的 `=` 與 `-`、`[` 與 `]`**：大千配置的 `-` 是 ㄦ，`[`、`]` 是「」，拿來翻頁會讓候選窗開著時打不出這些字；Space、⇧Space 已經能翻頁，不用按 Fn。
- **⌥⇧H 切換半形標點**（Apple 繁體中文輸入法的「使用半形標點」）：是全域動作，會牽動 `punctuation_toggle_key` 的預設與三個設定視窗的選單，Apple 的實際行為（切換，或只切到半形）也還沒實機確認；留在 ISSUE-0008 的「全形標點」另外決定。
- **只改 macOS 的預設按鍵、不加風格**：使用者就不能選回 PC 鍵盤的按鍵，其他平台也不能用 Mac 鍵盤的按鍵（例如在 MacBook 上跑 Linux）。
- **保留 `default` 這個值、只改顯示名稱**：設定檔的 `preset = default` 在 Mac 上會是「不用預設」的意思，名稱和實際的預設不一致。

## 後果

- ADR-0035「考慮過的選項」的平台一致性、ADR-0039 決策 1 的名稱 `default` 以本 ADR 為準，兩份加註。
- 核心：`Preset::Pc`、`Preset::Mac`，`Settings::defaults` 依平台選風格。C ABI 的 `te_preset_count` 是 2，`te_preset` 依序是 `pc`、`mac`。三個設定視窗的「按鍵的風格」從核心取得清單，前端不用改。
- 在 macOS 沒改過按鍵的使用者，決策 2 表格裡的 Control 鍵與 ⇧⌫ 改做表格的動作；要原本的行為就選 `pc`。
- 未驗證：Mac 實機打字，以及 MacBook 的 Fn＋方向鍵在輸入法收到的是否就是 Home、End、PageUp、PageDown（研究 19 的「尚待確認」）。
