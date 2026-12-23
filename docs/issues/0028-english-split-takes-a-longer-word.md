# ISSUE-0028: 智慧模式把英文切在錯的地方：standup 加空白、Mac工作

- 狀態：處理中
- 範圍：core
- 嚴重度：中
- 建立：2026-12-23
- 解決：—

## 現象

擴充混打評測集時發現（智慧注音、標準鍵盤，`_` 是 Space）：

| 按鍵 | 應該是 | 結果 |
| --- | --- | --- |
| `standup_fm3vul_`（前面是「今天的」） | standup 取消 | stand因取消 |
| `Macej/_yji4`（前面是「他用」） | Mac工作 | Mace翁作 |

按 Backspace 刪掉切下來的字再重打，還是一樣；把 `standup` 加進自訂英文詞（`user-english.txt`）也一樣。目前只能切到英文模式打。

## 重現／驗證方式

`cargo test -p te-data --test eval`：`core/te-data/eval/mixed.tsv` 的「今天的 standup 取消」與「他用Mac工作」。

## 分析

兩個都是 [ADR-0019](../adr/0019-split-english-before-zhuyin.md) 的規則造成的，不是程式寫錯：

- **`standup`**：詞表（SCOWL 50）沒有這個字，但有 `stand`，剩下的 `up` 加 Space 是「ㄧㄣ」，符合決策 2 的條件。`up`、`in` 結尾、詞表沒有的複合字都可能遇到。
- **`Mac工作`**：`Mac` 加「ㄍㄨㄥ」與 `Mace` 加「ㄨㄥ」都成立，決策 3 取最長的英文字。

自訂英文詞擋不住，是因為 [ADR-0047](../adr/0047-developer-abbreviations-with-digits.md) 決策 1 只保護含數字的字；只有字母的自訂英文詞只用在候選與補全，切分時不查。

可以試的做法（都還沒有量）：

1. `standup`：整段剛好是使用者自己加的英文字（自訂英文詞、資料包）時，按 Space 不切，和詞表裡的字相同。使用者因此有辦法自己解決，建議先做；要修改 ADR-0047 決策 1。另外可以在 `plugins/dev-terms` 補上常用的複合字。
2. `Mac工作`：有多種切法時，比較音節在詞庫的頻率（「ㄍㄨㄥ」遠比「ㄨㄥ」常見）與英文字的常見程度，不只看長度。決策 3 的理由是 `blanched` 加「我」這類例子，要用[研究 14](../research/14-english-zhuyin-split.md) 的方法重新量切對與誤切的比例。

## 處理紀錄

- 2026-12-23：建立。評測集保留這兩句，門檻照實記錄。以內建詞庫實跑確認：加不加自訂英文詞、刪掉重打，結果都相同。
- 2026-12-23：維護者同意做法 1，修改 [ADR-0047](../adr/0047-developer-abbreviations-with-digits.md) 決策 1。先加 golden 測試 `golden_listed_words_of_letters_are_not_split`，改核心前失敗、改後通過。
  - 自訂英文詞或資料包裡只有字母的詞，切分時和詞表裡的字一樣：整段剛好是這個詞時按 Space 不切，後面直接打注音時切成中文。Code 模式也一樣。記住的英文詞不算，選過一次候選不會改變切分。
  - 只在已經是英文的段落裡查，所以不會吃掉任何讀音：加了 `up`，`up` 加 Space 照舊是「ㄧㄣ」的字。
  - `core/te-data/tests/user_words.rs` 以內建詞庫檢查（**已驗證**）：把 `standup`、`kubernetes`、`webhook` 等 32 個字加進自訂英文詞，標準、倚天 41、IBM 三種配置打完按 Space 都不會切開，標準配置夾在注音中間（`su3standupcl3`）也正確；混打評測集的「今天的 standup 取消」變成正確，沒有任何一句變差。
  - 限制：詞的前幾個鍵先組成完整的讀音時，照舊是中文。實跑 `tsmc`、`smtp`、`hmac`、`dmz`、`npm`、`wasm`、`llm`、`gmail`，標準與倚天 41 都是英文，IBM 的前四個會變成中文（`m` 是聲調鍵），加不加自訂英文詞都一樣。要改就得放棄用同樣的鍵打那些讀音，所以沒有動。
  - 沒有把 `standup` 加進內建的詞表，不加自訂英文詞的人結果和以前相同。
  - 做法 2（`Mac工作`）沒有動，要另外量過再決定。
  - Windows 實機（**已驗證**，2026-12-23，模擬按鍵、沒有安裝的建置，x64 與 32 位元，`TextBox` 與 `RichEdit`）：自訂英文詞有 `standup` 時，`standup` 加空白、夾在「你」「好」中間都正確；沒有加時照舊是「stand因」。
  - **未驗證**：macOS、IBus、Fcitx5 的實機打字，以及資料包裡的詞在實機的結果。
