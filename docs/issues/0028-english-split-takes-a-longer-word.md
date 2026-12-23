# ISSUE-0028: 智慧模式把英文切在錯的地方：standup 加空白、Mac工作

- 狀態：未處理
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
