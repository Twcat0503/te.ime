# te.ime 研究報告：前後文（詞 bigram）的語料——台灣華語文字的授權、取得與同業做法

- 研究範圍：哪些台灣華語（繁體）文字可以授權乾淨地拿來統計詞對（word bigram），修正轉換評測裡要靠前後文的錯誤（的／得／地、他／她、在／再、程式／城市這類同音詞）；各來源的法律依據、取得管道與使用條件；其他開源輸入法的語言模型從哪裡來、多大、怎麼精簡；te.ime 下一步該做什麼。不含實作，沒有跑任何 bigram 實驗
- 研究日期：2026-12-13（所有來源的存取日皆為 2026-12-13）
- 研究性質：三個 Claude 子代理平行查證「政府公開文字」「非政府的開放語料」「同業做法與法律」，各自寫成筆記；第四個子代理讀三份筆記寫成本報告，另外讀了 repo 內的 `data/mcbopomofo/`（`phrase.occ`、`BPMFMappings.txt`、`BPMFBase.txt`）查詞與次數，以及 2026-12-13 的 `cargo bench -p te-data` 輸出（沒有重跑）。只有筆記標為讀過全文的才算【已驗證】：以 `gh api`、Codeberg API 或 `curl` 讀到的原始檔與 API 回應、研究者自己抽出文字的 PDF（司法院 API 規格、FOCI 論文、美國判決）、下載小型檔案自行計數的結果。WebFetch 回傳的是模型摘要加短引文，一律標【搜尋摘要】。研究者把 Tatoeba 的 cmn 匯出清單檔（每個小於 3 MB）與 Common Voice 的 zh-TW 句子文字檔下載到 repo 外的暫存目錄計數；沒有下載任何大型資料集，也沒有把任何資料放進 repo。主代理抽查了幾項：「評測的錯誤」一節引用的 `phrase.occ` 次數、libchewing `NEWS` 的 0.14.0（unreleased）與 `static_lm`、Codeberg 上 `dict/chewing_v4/README.md` 寫的 CC-100 與 CC BY 4.0、小麥注音 commit `fd9d81a2`（2022-05-16「Removes dead code.」），都和報告一致
- 可信度：【已驗證】讀到一手原文全文，或以上述小型檔案、repo 內的檔案實際計數；【已驗證，社群】讀完第三方或社群文章全文；【搜尋摘要】只讀到搜尋結果摘要或抓取工具的摘要；【推論】由已驗證事實推出的判斷；【未查到】找不到、讀不到或沒有查
- 本研究不是法律意見；授權判斷以 [data-sources](../data-sources.md) 的審查為準。這裡的建議都還不是決定：下載資料集、登記來源、對外聯絡（例如寫信給 Leipzig 或 libchewing），都由維護者決定，採用前另開 ADR。

## 結論

**沒有一份授權乾淨、又大到能單獨撐起詞 bigram 的台灣華語語料。建議先在本機做一個實驗：把 CC0／CC BY 的小型語料（Common Voice zh-TW、Tatoeba 繁體句、中文維基新聞）和「政府資料開放授權條款」（OGDL）下的政府文字（行政院與總統府新聞稿、立法院公報的發言段落）合起來，用 te.ime 自己的詞庫連讀音斷詞、計數詞對，在評測集上量過有效，再登記來源、開 ADR。** 法規與裁判書不適合；網路爬取資料集不建議；中文維基百科（CC BY-SA）要另開 ADR；libchewing 2026 年以 CC BY 4.0 釋出的 bigram 模型可以當設計與成效的參考，直接採用前還有幾個未解的問題。【推論】

### 選項與順位

| 順位 | 選項 | 法律依據 | 主要成本 | 預期效果（都是【推論】） |
| --- | --- | --- | --- | --- |
| 1 | (a) 本機實驗：CC0／CC BY 小型語料＋OGDL 政府文字，先量再登記 | CC0、CC BY、OGDL 第 1 版、著作權法第 9 條；立法院委員發言另靠第 62 條（未經主管機關確認） | 下載與清理（立法院公報每筆是 `.doc`；行政院開放資料只有約 9 個月，更早的要爬網頁）；每個提供機關依 OGDL 附件格式顯名；寫斷詞計數工具 | 規模小，虛詞與常見搭配（的／得／地、公園＋裡）應該修得到；同音名詞（程式／城市）不一定，政府文字還可能把它們推錯 |
| 2 | (b) 中文維基百科 | CC BY-SA 4.0＋GFDL | 依 ADR-0004 另開 ADR，衍生資料維持 CC BY-SA，專案變成混合授權；dump 3.47 GB，繁簡混存要轉換 | 名詞覆蓋最好的乾淨來源；百科語體，對口語搭配幫助有限 |
| 3 | (c) 採用 libchewing 的 `static_lm`（CC BY 4.0） | CC BY 4.0；上游 CC-100 本身沒有授權 | 要先查詞彙是否就是 LGPL-2.1 詞典的詞表、有沒有讀音、和小麥注音詞表怎麼對齊；上游風險只是轉嫁、沒有消除 | 對方實測有大幅改善，但詞表不同，效果不能直接套用 |
| 4 | (d) 網路爬取資料集（HPLT、FineWeb-2、CC-100 等） | 資料集授權只涵蓋整理與包裝，底層網頁沒有授權，只能靠合理使用 | 法律不確定；色情、垃圾內容、個資要過濾 | 不建議 |

另外兩件事不需要語料，可以和 (a) 並行：一是參考 libchewing 的儲存、剪枝與內插設計（程式是 LGPL-2.1，只參考設計）；二是 (e) 記住使用者在前後文裡的改選（類似小麥注音的 User Override Model），不需要語料，也是最直接能慢慢修好 他／她 的方法。【推論】

### 理由

- 評測集轉錯的 21 句裡，約 17 句的錯誤只要看相鄰的詞就能判斷（例如 公園＋裡、颱風＋假、唱得＋很）；句首的 她／他 沒有線索，詞 bigram 修不了（見「評測的錯誤」）。【推論】
- 規模差很多：已計數的寬鬆授權語料只有約 64 萬字（Common Voice zh-TW 的 GitHub 句子檔 151,078 字、Tatoeba 繁體原文 487,139 字）【已驗證】；libchewing 用約 16 GiB 的 CC-100 網路文字訓練【已驗證】。加上維基新聞與政府文字也差兩到三個數量級，所以要先量，不能預設有效。【推論】
- 政府文字的法律依據最清楚（公文不受著作權保護，網站上其他可受保護的部分以 OGDL 開放），但語體偏行政與法律：法條的「得」多是「可以」（ㄉㄜˊ），判決裡「案件」極多，會把 的／得／地 與同音名詞推向錯的方向。所以要連讀音計數，法規與判決不收或降權。【推論】
- 同業先例：libchewing 加入 bigram 後，正確率從 unigram-only 的 92.52% 提升到 96.96–97.35%，模型 4.9–28 MB【已驗證】。小麥注音至今只有 unigram 加使用者改選記錄【已驗證】，te.ime 沒有上游的 bigram 資料可沿用。
- 只散布詞對統計、不散布原文，在已知的判決與授權說明下風險低；風險在「為了計數而複製語料」這一步，所以優先選授權明確的來源。台灣沒有資料探勘的明文例外。【推論】

## 需求與限制

- 現況（2026-12-13 的 `cargo bench -p te-data`，數字和 [ADR-0015](../adr/0015-conversion-evaluation-and-latency.md) 相同）：評測集 140 行中 119 行完全正確（85.0%），996 字中 26 個編輯（字錯誤率 2.6%）；中英混打評測的四類是 英文 24／28、中英夾雜 23／27、數字 11／17、標點 14／14。【已驗證】
- 延遲：一般句子每鍵 P99 25.1 µs；100 音節長組字 P99 202.1 µs，加上 1 萬個學習詞與 1 萬個資料包片語時 P99 582.9 µs；目標是每鍵 P99 < 5 ms。【已驗證】
- 轉換現在是純 unigram（[ADR-0011](../adr/0011-dictionary-format-and-conversion.md)）。詞頻是小麥注音的 `phrase.occ`：次數是語料中的子字串出現次數、只依文字不分讀音，多音字的次數由匯入工具依詞的讀音分配（[ADR-0012](../adr/0012-mcbopomofo-import.md)）；完整詞庫二進位約 5.8 MB。【已驗證】
- 授權限制（[ADR-0004](../adr/0004-license-clean-data.md)、[data-sources](../data-sources.md)、[ADR-0010](../adr/0010-m2-dictionary-sources.md)）：不用 CC BY-ND、非商用、授權不明的資料；CC BY-SA 要另開 ADR 有意識地決定，衍生資料維持 CC BY-SA；任何來源進 `data/` 前先登記並審過；不複製 LGPL／GPL 程式碼，只參考設計；專案授權 Apache-2.0。【已驗證】
- 本報告只評估「出貨詞對統計、不出貨原文」的做法；原始語料一律只放在 repo 外。

## 與先前紀錄的差異

[研究 11](11-dictionary-sources.md)（2026-12-06）的「詞頻語料」一節與 data-sources 的候選表，本次有以下補充或修正。依研究報告的慣例，研究 11 不改寫，是否加註連到本篇由維護者決定。

| 項目 | 先前紀錄 | 本次查到 | 影響 | 來源 |
| --- | --- | --- | --- | --- |
| 政府公開文字的依據 | 研究 11、data-sources、ADR-0010：「法規、公文、新聞稿」列為首選，依據著作權法第 9 條；各站條款【未查到】 | 行政院、總統府、立法院網站都有「資料開放宣告」：可受著作權保護的內容無償、不可撤回地開放，要求註明出處；行政院與總統府明文指向 OGDL 第 1 版，立法院開放資料平臺的授權條款就是 OGDL 第 1 版全文【搜尋摘要】 | 依據要寫成兩層：第 9 條（公文）加 OGDL（網站上其他內容）。OGDL 規定沒有依附件格式顯名「視為自始未取得開放資料之授權」【已驗證】（研究 11 讀過條款全文，本次抓取摘要一致），所以每個提供機關都要顯名 | 1–4 |
| 法規 | 首選語料之一 | 法規文字最公文化，「得」大多是助動詞「可以」（ㄉㄜˊ），會扭曲 的／得／地 的統計；法條幾乎不用 他／她【推論】 | 做 bigram 時不收或給極低權重；之後重算 unigram 詞頻也有同樣的偏差【推論】 | 7 |
| 立法院公報 | 研究 11：授權【未查到】、待查 | 開放資料平臺的「公報原始檔案」：第 8 屆第 1 會期起、20,877 筆、每日更新、每筆附 `.doc`；平臺授權條款是 OGDL 第 1 版【搜尋摘要】 | 是政府文字裡最口語的來源；委員發言除了 OGDL，還可依第 62 條，但沒有找到主管機關函釋，標為「合理但未經確認」【推論】 | 4、8、9 |
| libchewing-data | 研究 11、data-sources：已封存、LGPL-2.1-or-later，禁止使用 | 研究 11 查的是 GitHub 上已封存的副本；Codeberg 上的 libchewing-data 2026-12-10 仍有 commit。`dict/chewing_v4` 新增以 CC-100 訓練的 bigram 模型，授權 CC BY 4.0；同目錄的詞典仍是 LGPL-2.1；同一個 repo 另有 CC BY-ND 的 `dict/moe/`【已驗證】 | 禁止表的理由（LGPL、含 ND 來源）不變，「已封存」只適用 GitHub 副本；CC BY 4.0 的模型是新的評估對象（選項 c） | 36 |
| FineWeb-2、MADLAD-400、Leipzig | 研究 11：授權【未查到】 | FineWeb-2（ODC-By）、HPLT（CC0）、CC-100（不主張權利）、MADLAD-400（ODC-By）的授權只涵蓋資料集的整理與包裝，明文不處理底層網頁的權利【已驗證】；Leipzig 條款同時寫 CC BY 與 CC BY-NC，網站有機器人防護讀不到原文【搜尋摘要】 | 都不建議（選項 d） | 25–29 |
| Google Books Ngram（中文） | 研究 11：CC BY 3.0、以簡體與舊書為主【搜尋摘要】 | 資料集頁的中文只有「Chinese (simplified)」一節（2009、2012、2020 三版）【已驗證】 | 價值低；data-sources 候選表只列英文部分，不受影響 | 23 |

## 評測的錯誤：詞 bigram 修得到哪些

2026-12-13 的評測輸出列出轉錯的 21 句（`line …`）與混打評測的錯誤（`mixed line …`）。下表依「需要什麼前後文」分組。哪些修得到是判斷，沒有實際算過【推論】；「詞頻現況」欄是撰寫者在 repo 的 `phrase.occ` 查到的次數【已驗證】。

| 類型 | 評測行：預期 → 轉換 | 需要的前後文 | 詞頻現況 | 詞 bigram |
| --- | --- | --- | --- | --- |
| 的／得／地（4 句） | 31「最近過得怎麼樣」→ 過的；111「時間過得真快」→ 過的；118「她唱歌唱得很好聽」→ 他…唱的；104「慢慢地走回家」→ 慢慢的 | 前面的動詞或副詞、後面的「很」「怎麼樣」：過得＋怎麼樣、唱得＋很、慢慢地＋走 | 兩種寫法都是詞，unigram 都偏「的」：過得 95／過的 794、唱得 19／唱的 91、慢慢地 40／慢慢的 84 | 可能；要連讀音計數（見下一節）。「慢慢地」取決於語料的用字習慣 |
| 同音單字，相鄰的詞就能決定（9 句） | 27「你住在哪裡」→ 助；16「記得帶傘」→ 代散；36「忘記帶鑰匙」→ 代；53「這份資料」→ 這分；82「沒有紙了」→ 只；108「公園裡」→ 理；116「很滑」→ 很華；10「我遲到了」→ 持到；143「颱風假」→ 颱風價 | 住＋在哪裡、記得＋帶、帶＋傘、帶＋鑰匙、份＋資料、沒有＋紙、公園＋裡、很＋滑、我＋遲到、颱風＋假 | 住 9,443／助 9,462 幾乎相同；遲到 只有 61；帶傘、公園裡、颱風假 不是詞 | 可能性高 |
| 同音詞，要看語域（4 句） | 74「這支程式跑得很慢」→ 這隻城市；81「幾個按鍵壞了」→ 案件；32「這個主意不錯」→ 主義；65「五門課」→ 五門客 | 這支＋程式、程式＋跑、按鍵＋壞了、這個＋主意、主意＋不錯、門＋課 | 程式 1,551／城市 1,902；按鍵 87／案件 688；主意 171／主義 3,670；門客 是詞（5） | 可能，但語料要有科技與日常文字；政府文字偏 城市、案件、主義，可能反而變差 |
| 詞界（1 句） | 124「那家店的老闆」→ 那家電的 | 那＋家＋店 要贏過 那＋家電 | 家電 是詞（146），那家、那家店 不是 | 不確定：正確的路徑多一個詞對 |
| 在／再（1 句） | 102「我再看一次」→ 我在看一次 | 線索在後面的「一次」：再看＋一次 | 我在 1,037／我再 195；在看 415／再看 101 | 不確定：要斷成「再看」一個詞，再看＋一次 才用得上 |
| 他／她（1 句，另 118 的「她」） | 101「她是我的妹妹」→ 他是 | 句首沒有前文；性別線索「妹妹」在四個詞之後 | 她是 173／他是 804 | 不能；要更長的前後文或使用者的改選記錄（選項 e） |
| 兩種寫法都常見（1 句） | 63「會議紀錄」→ 會議記錄 | 會議＋紀錄 要贏過四字詞「會議記錄」 | 會議記錄 是詞（11），會議紀錄 不是 | 不確定，看語料用字（行政院有資料集叫「…會議紀錄」【搜尋摘要】）；也可以直接補詞 |
| 混打：兩邊是中文（2 句） | 混打 53「用 Excel 做報表」→ 作報表；55「這週的 sprint」→ 這洲的 | 做＋報表、這＋週、週＋的 | — | 可能 |
| 混打：旁邊是英文或數字（4 句） | 混打 46「先 commit 再 push」→ 在；71、77「總共 1999 元」→ 員；73「第2名」→ 地2明 | 「再」兩邊都是英文；「元」「名」旁邊是數字 | — | 不能：詞 bigram 只看詞庫裡的詞；要把英文、數字當成一個詞類（例如 `<數字>`＋元、第＋`<數字>`），是 bigram ADR 要決定的設計 |

21 句中，前三類 17 句可能修得到（118 句的「她」仍會錯，所以整句最多多對 16 句），詞界、在／再、兩種寫法 3 句不確定，他／她 1 句修不了。就算前三類全部修好，整句正確也只到約 135／140，這是上限、不是預測；政府文字的語域偏差也可能讓現在正確的句子變錯，實驗要同時看退步。混打評測其餘的錯誤（`a` → ㄇ、`10` → 般、`gpt4`、`1945`、`18`、`demo一下`、`3:30`）是 [ADR-0017](../adr/0017-smart-english-detection.md)、[ADR-0019](../adr/0019-split-english-before-zhuyin.md)、[ADR-0020](../adr/0020-chinese-punctuation.md) 的碰撞與切分規則，和前後文無關。【推論】

## 為什麼要用自己的詞庫、連讀音一起計數

- 轉換時的詞圖只有詞庫裡的詞，節點是「詞＋讀音」。用別的詞表斷詞算出的詞對，詞庫沒有的詞用不上，詞庫有的詞又可能沒有統計（這也是直接採用 libchewing 模型的問題）。【推論】
- 詞庫裡「得」有 ㄉㄜˊ、ㄉㄜ˙、ㄉㄟˇ 三個讀音，「地」有 ㄉㄧˋ、ㄉㄜ˙、ㄉㄧ˙，「的」有 ㄉㄜ˙、ㄉㄧˋ、ㄉㄧˊ；「覺得」「記得」的 ㄉㄜˊ 與 ㄉㄜ˙ 兩種讀音都列了，「慢慢地」也列了 ㄉㄜ˙ 與 ㄉㄧˋ。【已驗證】（`BPMFBase.txt`、`BPMFMappings.txt`）
- 法規與判決裡的「得」大多是「可以」（「不得」「得以」「得依…」，讀 ㄉㄜˊ）。只依文字計數時，這些用法會灌進「得」的次數與它前後的詞對，使用者打 ㄉㄜ˙ 時反而偏向「得」。新聞稿與質詢裡結構助詞的分布比較接近一般書寫。【推論】
- 現在的 unigram 已經有類似的問題：`phrase.occ` 只依文字計數，而且是子字串次數，匯入工具只能用詞的讀音推估多音字怎麼分配【已驗證】（ADR-0012）。「過的」的次數也包含「經過的」「通過的」裡的出現，可能是「過得 → 過的」的成因之一【推論】。
- libchewing 的處理：2026-11-09 的 commit「add 地,ㄉㄜ˙ to rare_dict.csv」、2026-12-10 的「delete words that contain 他/她」【已驗證】（只讀了 commit 標題，沒有讀改了什麼）。看起來是把「地」（ㄉㄜ˙）移到罕用字表、刪掉含 他／她 的詞，用詞庫壓掉模型處理不好的選字【推論】。te.ime 的評測期待「慢慢地」，不宜照抄。

建議的計數方式【推論】：

1. 用 te.ime 自己的詞庫（小麥注音詞表與讀音）斷詞，和執行時同一套詞；詞對的鍵是「（詞, 讀音）→（詞, 讀音）」。
2. 讀音判斷不了的單字（例如單獨的「得」）用規則判斷，例如後面接「很」或形容詞多是 ㄉㄜ˙、前面是「不」或後面接動詞多是 ㄉㄜˊ；判斷不了就不計。
3. 只計兩個詞都在詞庫裡的詞對：詞庫外的人名與字串不會變成詞對，統計也還原不出原文。
4. 的／得／地、他／她、在／再、紀錄／記錄 兩邊都留在詞庫裡，由詞對、使用者記錄與候選窗決定，不刪詞、不降成罕用。
5. 依來源加權：法規、判決不收或極低權重；計數前排除評測句，避免拿評測集考自己。

## 候選語料

### 政府公開文字

| 來源 | 法律依據 | 取得 | 語體與用處 | 判定 | 來源 |
| --- | --- | --- | --- | --- | --- |
| 行政院即時新聞、總統府新聞稿與講稿 | 著作權法第 9 條：公文包括公務員職務上草擬的講稿、新聞稿【已驗證】（研究 11 讀過條文）；網站其餘內容依各站資料開放宣告（OGDL 第 1 版）【搜尋摘要】 | 行政院開放資料 ID 154「行政院即時新聞」：標題、內容、上版日期，XML／CSV／JSON，期間民國 115 年 3 月 9 日至 12 月 12 日（約 9 個月）【搜尋摘要】；「內容」是否為全文【未查到】；更早的要爬網頁，行政院 robots.txt 只擋 `/Upload` 與一支程式【搜尋摘要】；總統府只有 RSS 與新聞頁，沒有資料集【搜尋摘要】 | 現代書面白話、台灣用字，會出現「她表示」；偏政治與行政詞彙【推論】 | 首選 | 1、2、5 |
| 立法院公報（院會、委員會、質詢） | OGDL 第 1 版（平臺授權條款）【搜尋摘要】；院方的議事錄、決議是公文，委員發言另依第 62 條「中央或地方機關之公開陳述」「政治…上之公開演說」「任何人得利用之」【搜尋摘要】；委員發言是否算公文、第 62 條是否涵蓋質詢，沒有找到函釋【未查到】 | data.ly.gov.tw「公報原始檔案」ID 41：第 8 屆第 1 會期起、20,877 筆、每日 01:00 更新；`agendaType` 可篩出院會、委員會、質詢事項；每筆有 `.doc` 下載位置，API 可回 json、xml、csv、txt、xls【搜尋摘要】；`.doc` 的實際格式與總字數【未查到】 | 政府文字裡最口語（對話式的質詢與答詢），但經速記整理；沒有讀樣本【推論】 | 首選；依據標「合理但未經確認」 | 3、4、8、9 |
| 其他部會新聞稿（消保會、各區聯合服務中心焦點新聞等） | 同上 | data.gov.tw 上有 XML、CSV、JSON 資料集【搜尋摘要】 | 同新聞稿 | 可補充 | 6 |
| 全國法規資料庫（法律、命令資料檔） | 第 9 條；資料集另標 OGDL 第 1 版【搜尋摘要】 | data.gov.tw 資料集 18289 等，ZIP／XML、每月更新【搜尋摘要】 | 最公文化；「得」多讀 ㄉㄜˊ；沒有 他／她【推論】 | 不收或極低權重 | 7 |
| 司法院裁判書 | 一般認為是公文【推論】；第 62 條含「裁判程序」【搜尋摘要】 | 要申請帳號；API 只在每日 00:00–06:00 服務、只給 7 日前的異動清單；被移除的裁判，規格要求使用者刪除先前取得的內容【已驗證】（API 規格 PDF）；社群說 10 年約 32 GB、擋境外 IP【搜尋摘要】 | 法律文體；供述段落有口語但夾雜個資。依法院組織法第 83 條自然人姓名可以保留【搜尋摘要】，API 規格的範例就有真名【已驗證】 | 暫不採用 | 10–12 |

使用條件：

- OGDL 第 1 版：不限目的、可商用、可改作與再授權、不可撤回；沒有 share-alike；明定與 CC BY 4.0 相容；要依附件格式顯名（提供機關、年份、資料名稱與版本，加一句授權聲明與 data.gov.tw/license 連結）。【已驗證】（研究 11 讀過全文；本次抓取摘要一致）
- 各站宣告的例外：專利、商標、機關標誌；個資由使用者自行依個資法處理；機關特別聲明的影音、圖像、樂譜、「專人專案撰文」；第三人的著作人格權【搜尋摘要】。新聞頁上的圖說、轉載的媒體報導、委託撰文要排除，因為機關不一定有權再授權【推論】。
- 宣告與 OGDL 都沒有關於爬取或頻率的條文【搜尋摘要】；總統府、立法院的 robots.txt【未查到】。爬網頁時自訂低頻率並表明身分【推論】。
- 中央社、公視都是財團法人，不是政府機關，不適用第 9 條，也沒有 OGDL 宣告【搜尋摘要】；政府網站上的「媒體報導」「新聞剪輯」要排除【推論】。

### 非政府的開放授權語料

| 來源 | 授權 | 規模 | 語體與紅旗 | 判定 | 來源 |
| --- | --- | --- | --- | --- | --- |
| Common Voice zh-TW 句子 | CC0：README 寫句子以 CC0 釋出【已驗證】 | v28.0（2026-12-04）已驗證 21,079 句、未驗證 1,702 句【已驗證】；GitHub `server/data/zh-TW/` 5 個檔共 19,330 句、151,078 字，平均每句 7.8 字，最後一次自動匯出 2022-07-20【已驗證】 | 短句、口語、標語、新聞標題，台灣用語；有用注音「ㄧ」代替「一」的句子；含臺北市政府新聞稿標題與捐贈的聊天紀錄【已驗證】 | 可用；2022-07 以後的句子在 Mozilla Data Collective 的發行版，頁面要 JavaScript 與登入，下載條款【未查到】 | 15–17 |
| Tatoeba 繁體句 | 下載頁寫 CC BY 2.0 FR【搜尋摘要】；cmn 的 CC0 子集解壓後只有 1 行【已驗證】 | cmn 89,397 句；以轉寫檔反推繁體原文 39,813 句、487,139 字【已驗證】 | 日常會話短句，正好是輸入法的用途；多為英文例句的翻譯，貢獻者不一定是台灣人，沒有地區欄位【推論】 | 可用；署名 Tatoeba 與貢獻者 | 18 |
| 中文維基新聞 | 版權頁寫 CC BY 4.0（2025-01-30 起；之前是 CC BY 2.5，可自選版本），原創內容另以 GFDL 釋出【搜尋摘要】 | 18,686 篇；dump 33,815,454 位元組（bz2）【已驗證】；字數【未查到】 | 新聞；繁簡混存、作者地區混合【推論】 | 可用；署名「中文維基新聞貢獻者」並附連結 | 19 |
| 全球之聲繁中版 | 頁尾寫 CC BY 3.0【搜尋摘要】 | 總篇數【未查到】；近年每月 1–4 篇【搜尋摘要】 | 以翻譯稿為主；沒有 dump，要自己爬【推論】 | 可用但成本高、價值低 | 22 |
| 中文維基百科 | 使用條款寫 CC BY-SA 4.0＋GFDL【搜尋摘要】 | 1,570,366 條目；dump 3,473,127,205 位元組（2026-12-02）【已驗證】 | 原始碼保留編者用字，繁簡轉換在顯示時才做【搜尋摘要】；繁體編者是簡體編者的 1.2–1.8 倍、台灣占瀏覽量 31.6%【已驗證】（FOCI 2026 論文）；轉換會引入一簡對多繁與地區詞錯誤【推論】 | 選項 b，要另開 ADR | 20、21 |
| Google Books Ngram 中文 | CC BY 3.0【已驗證】 | 只有簡體【已驗證】 | 簡轉繁一對多、大陸用詞，同音詞的語境會教錯【推論】 | 價值低 | 23 |
| UD 中文樹庫（GSD、HK、PUD） | CC BY-SA【已驗證】 | GSD 4,997 句、HK 1,004 句、PUD 1,000 句【已驗證】 | 有人工斷詞；PUD 是繁體字形配大陸詞彙、HK 是香港用語【已驗證】 | 只在本機當斷詞評測，不進 repo | 24 |

加上維基新聞與全球之聲，寬鬆授權的非政府語料估計約 100–300 萬字，只夠估計高頻的虛詞與代名詞搭配，不夠涵蓋同音名詞的語境。【推論】

### 不採用的來源

| 來源 | 原因 | 來源 |
| --- | --- | --- |
| 網路爬取資料集：HPLT 3.0 `cmn_Hant`（約 1.95×10^11 字元）、FineWeb-2 `cmn_Hani`（繁簡不分）、CC-100 zh-Hant（5.3 GB）、MADLAD-400、CulturaX、OSCAR、mC4 | 授權只涵蓋包裝：HPLT 寫「We do not own any of the text」；ODC-By 第 2.4 條不涵蓋個別內容的權利；Common Crawl 條款要使用者尊重第三方著作權並自負風險【已驗證】。MADLAD-400 的稽核註記說 zh「very noisy」、很多色情內容【已驗證】 | 26–29 |
| Leipzig cmn-tw web 2020（10K–1M 句） | 條款同時寫 CC BY 與 CC BY-NC，自評「poorly balanced」，網站有機器人防護讀不到原文【搜尋摘要】；底層是網頁句子，Leipzig 只能授權自己的編排【推論】 | 25 |
| Taiwan-Text-Excellence-2B、TAIDE 的資料集 | CC BY-NC-SA 4.0、CC BY-NC 4.0【已驗證】 | 30 |
| `zh_TW_c4` 鏡像 | YAML 寫 ODC-By、卡片徽章寫 CC BY-NC 4.0，原 repo 已無法存取【已驗證】 | 30 |
| `twllm-data` | 標 Apache-2.0，但回答是 LLM 生成、提示是使用者輸入【已驗證】；來源與隱私不清【推論】 | 30 |
| COCT 衍生的平行語料（光華雜誌） | 沒有授權標籤【已驗證】 | 30 |
| 報導者、環境資訊中心 | CC BY-NC-ND【搜尋摘要】 | 31 |
| OpenSubtitles zh_TW（OPUS） | 1,639,907 行【已驗證】；授權說明讀不到【未查到】；字幕的著作權屬片商或譯者【推論】 | 32 |
| 中央社、公視 | 財團法人，不是政府【搜尋摘要】；中央社 2025 年 7 月對公開含其新聞的繁中網路語料提刑事告訴，後來和解【已驗證，社群】 | 13、14、47 |
| 臺灣主權 AI 訓練語料庫 | 使用條款【未查到】；內容含《重編國語辭典》【已驗證，社群】，該辭典是 CC BY-ND（研究 11） | 14 |

## 法律依據與散布條件

- **台灣**：第 9 條第 1 款（法律、命令、公文不得為著作權標的）、第 10-1 條（只保護表達，不及於思想、概念、發現）、第 7 條（編輯著作只保護資料的選擇及編排）、第 65 條（合理使用四要素）【已驗證】。第 62 條【搜尋摘要】見上表。截至 2026 年沒有資料探勘的明文例外【已驗證，社群】（NBR 2026-03 簡報）。智慧局 2025-08-29 的電子郵件函釋說 AI 訓練的資料收集、前處理等「均可能涉及『重製』」，除合理使用外應取得授權【搜尋摘要】。（來源 9、46、47）
- **美國**：Authors Guild v. Google（第二巡迴法院，2015）點名 ngrams 工具，認定「提供關於書的資訊」是轉化性利用，作者的衍生權不包含提供關於其作品之資訊的專屬權利【已驗證】。判決處理的是整體複製行為的合理使用，不是直接判定 n-gram 表不受保護【推論】。（來源 42）
- **CC 授權**：條件只在需要著作權許可時才觸發，屬於例外或公有領域的元素不受拘束（CC FAQ）；CC 的資料探勘說明同時寫「挖出來的資料集可能是改作物」【已驗證】。所以 ADR-0004「CC BY-SA 衍生資料維持 CC BY-SA」的保守做法仍然合理【推論】。（來源 43）
- **歐盟**：DSM 指令第 4 條允許為資料探勘重製合法取得的內容，但權利人可以用機器可讀方式保留【已驗證】；資料庫特別權禁止「repeated and systematic extraction」【已驗證，社群】（Wikilegal）。在台灣計數時不直接適用，但若有歐盟境內的貢獻者重跑，要遵守 robots.txt 或 TDM 保留【推論】。（來源 44、45）
- **本地案例**：FineWeb 的繁中子集（`voidful/fineweb-zhtw`）含約 14 萬則中央社新聞，中央社 2025 年 7 月提刑事告訴、7 月 11 日宣布和解【已驗證，社群】。爭點是公開含全文、可查詢的資料集；te.ime 只散布統計，性質不同，但原始語料仍只放本機【推論】。（來源 14、47）

散布條件的建議（都是【推論】，參考同業與上面的說明）：

1. 只做詞級 bigram，兩個詞都在詞庫裡。
2. 設計數門檻再依判別力剪枝：libchewing 的訓練工具預設 `min_count: 10`【已驗證】，Google Books Ngram 只收全語料出現超過 40 次的 n-gram【已驗證】。稀有詞對最可能帶出特定文章或人名。
3. 出貨量化後的分數，不出貨原始計數與語料。
4. 在 data-sources 登記每個來源的名稱、版本或快照、存取日、授權、前處理、門檻與 SHA-256；`NOTICE` 與 `REUSE.toml` 依 OGDL 附件格式逐機關顯名（SPDX `OGDL-Taiwan-1.0`），CC BY 來源署名並註明經過改作。Tatoeba 的 CC BY 2.0 FR 要用哪個 SPDX 識別碼【未查到】。
5. 衍生統計檔用什麼授權（例如同 libchewing 的 CC BY 4.0，或 Apache-2.0 加 `NOTICE` 署名），由維護者在 ADR 決定；CC BY 與 OGDL 的署名義務都會跟著。
6. 計數在台灣進行；爬網頁遵守 robots.txt、低頻率。

## 其他開源輸入法的語言模型

| 專案 | 出貨的前後文模型 | 語料 | 授權 | 大小與精簡 | 結合方式 | 來源 |
| --- | --- | --- | --- | --- | --- | --- |
| 小麥注音（Gramambular 2） | 沒有；只有 unigram。舊版的 bigram API 在小麥注音裡一直回傳空集合，2022-05-16 當 dead code 刪除 | `phrase.occ` 的語料未公開 | MIT | — | 使用者改選記錄（UOM）：以前兩個節點的「讀音＋字」當鍵、半衰期衰減、LRU 上限 | 34 |
| libchewing 0.14.0（NEWS 標 unreleased） | unigram＋bigram 的 `static_lm`，另有使用者歷史 bigram | CC-100 約 16 GiB 網路文字，711,645 句保留集驗證 | 模型 CC BY 4.0；詞典與程式 LGPL-2.1 | keep 0.1／0.3／1.0 為 4.9／12／28 MB，正確率 96.96%／97.18%／97.35%（unigram-only 92.52%）；CSR＋LEB128 delta、u8 codebook；`min_count` 10、依「次數 × ln（條件機率 ÷ 後一詞的機率）」保留前 30% | log10 空間線性內插，λ＝0.8（keep 0.3 時 λ 0.1／0.4／0.8／0.99 為 95.63%／96.77%／97.18%／96.81%） | 35、36 |
| vChewing（Homa，2026-04 下旬起） | 資料結構支援 bigram／trigram，但來源是使用者的漸退記憶（容量 500、預設壽命約 8 天） | 詞頻經 NAER 授權僅限非商用 | MulanPSL-2.0、LGPL-3.0 | — | bigram 權重高於 unigram 基線時才取代 | 37 |
| Fcitx5 libime | KenLM n-gram `lm_sc.arpa`（簡體） | 未公開【未查到】 | LGPL-2.1-or-later | trie、4-bit 量化（2026-06-30 起，之前 8-bit） | ARPA backoff | 38 |
| RIME 八股文 | 搭配（collocation）權重 | 「以開放的互聯網語料精煉而成」 | 外掛 BSD-3-Clause；資料 LGPL-3.0 | 繁體詞級 41.4 MB、字級 10.3 MB | 命中用權重，沒命中扣固定分 | 39 |
| Google Mozc（日文） | 2672×2672 的詞性連接成本（類別 bigram） | Google 私有語料 | BSD-3-Clause＋IPAdic | 連接矩陣文字檔 36.4 MB | 同詞性的同音詞分不出【推論】 | 40 |
| SunPinyin／open-gram、libpinyin、Android PinyinIME | 3-gram／內插 bigram／只有 unigram | 未公開或只寫「超大規模語料庫」 | CC BY-SA 3.0／GPL-3+／Apache-2.0 | PinyinIME 用 256 級 codebook | absolute discounting／線性內插／— | 41 |

表內事實都是【已驗證】，另有標示的除外。

- 公開寫出語料的只有 libchewing；其他專案不是不公開，就是只籠統描述，而且多數以 copyleft 授權釋出統計結果。libchewing 是最接近 te.ime 的先例：注音、台灣、2026 年、CC BY 4.0、有前後對照的數字。【推論】
- libchewing 的正確率和 te.ime 的「整句完全相同」不是同一個指標、也不是同一個評測集，不能直接比較；但 unigram 到 bigram 約 4.4–4.8 個百分點的提升，可當預期收益的量級參考。指標的定義本次沒有讀到【未查到】。【推論】
- 語料很小時，Homa「有證據才覆蓋 unigram」與 RIME「沒命中退回」的保守結合方式，比全面內插更不容易把現在正確的句子改壞；libchewing 的 λ 掃描也顯示 λ 太高（0.99）會變差。【推論】
- 小麥注音的 UOM（MIT）可以當選項 (e) 的設計參考：鍵含讀音、會衰減、有上限。學到的詞對是使用者輸入的內容，只能和 [ADR-0025](../adr/0025-user-dictionary-and-learning.md) 的學習詞一樣存在本機，log 不可記錄。【推論】

## 建議

### 第一個實驗（選項 a）怎麼做

1. **下載**（要維護者同意）：Tatoeba 的 cmn 句子與轉寫匯出（約 1.3 MB 與 2.6 MB 的 bz2）、Common Voice zh-TW 句子檔（GitHub 上到 2022-07；較新的要從 Mozilla Data Collective 登入下載）、中文維基新聞 dump（33.8 MB bz2）、行政院開放資料 ID 154、立法院公報先抓幾期 `.doc` 看格式。全部放 repo 外，記錄網址、日期、SHA-256。行政院、總統府更早的新聞稿要爬網頁，是對外的自動存取，另外請維護者決定。
2. **清理**：只取正文；排除圖說、轉載的媒體報導、委託撰文；公報依 `agendaType` 先篩出院會、委員會、質詢；Common Voice 的「ㄧ」正規化為「一」；維基新聞只留繁體，或以 OpenCC（Apache-2.0，只當工具）轉台灣用字並記錄轉換錯誤。
3. **斷詞與計數**：依上一節的方式做成 `te-dict` 的子命令；新增依賴前先說明理由（Python 標準函式庫有 `bz2`，`.doc` 可能要用外部工具轉檔，只在 repo 外使用）。
4. **量測**：評測集、混打評測、`cargo bench -p te-data` 的延遲與詞庫體積；記下修好幾句、變錯幾句；另從語料保留一部分句子當第二個評測集，避免只對 140 行調參數。
5. **有效才往下**：開 bigram 的 ADR（格式、分數結合方式、英文與數字的詞類、來源與授權）；依 ADR-0004 在 data-sources 登記並審過；依專案規則先加 golden 測試再改核心；最後才把衍生統計放進 `data/`。衍生檔無法只靠 repo 重現，要記錄來源快照與雜湊。【推論】

### 要維護者同意或決定的事

- 下載任何資料集，包括只在本機做實驗的。
- 爬政府網站的歷史新聞稿。
- 在 data-sources 登記來源（每一筆都要審查），以及開 ADR：bigram 設計、中文維基百科的 CC BY-SA、是否採用 libchewing 的模型、衍生統計檔的授權。
- 任何對外聯絡：寫信問 Leipzig 的授權、問 libchewing 維護者模型的詞彙與斷詞用的詞典、向立法院或智慧局詢問公報與第 62 條。

### 延遲與體積

- 目標是每鍵 P99 < 5 ms；現在一般句子 P99 25.1 µs，長組字加學習詞 P99 582.9 µs【已驗證】。bigram 查詢的成本沒有量過【未查到】。
- bigram 讓最佳路徑要記住前一個詞：每個位置從「一個最佳值」變成「每個可能的前一個詞各一個」，每條邊多一次詞對查表。長組字每鍵整段重算、每鍵轉換兩次（ADR-0015），是最可能逼近預算的地方，實驗時一定要跑 `cargo bench`。【推論】libchewing 的解碼用 k-best DP，文件寫複雜度 O(L·E·K)【已驗證】。
- 體積：te.ime 的完整詞庫二進位約 5.8 MB【已驗證】；libchewing keep 0.1 的模型 4.9 MB【已驗證】。te.ime 的語料小很多，模型應該更小，但要實測【推論】。

## 未驗證與下一步

1. 本報告沒有跑任何 bigram 實驗；「評測的錯誤」一節哪些修得到都是推論。由維護者決定是否做選項 (a) 的本機實驗，並同意需要的下載。
2. 登記前要讀完並保存版本：Tatoeba 下載頁與 CC BY 2.0 FR 法律條文、中文維基新聞版權頁、Mozilla Data Collective 的下載條款（要登入）、行政院、總統府、立法院的資料開放宣告（本次只有抓取摘要）、立法院公報本身是否另有著作權聲明（【未查到】）、總統府與 data.ly.gov.tw 的 robots.txt（【未查到】）。
3. 抓幾期立法院公報 `.doc`，確認格式與發言段落怎麼標示；確認行政院即時新聞的「內容」是不是全文。
4. 立法委員發言、質詢與第 9 條、第 62 條的關係：沒有找到智慧局函釋。需要時請維護者決定是否詢問或請法律意見。
5. bigram ADR 要回答：分數結合方式（內插或「有證據才覆蓋」）、英文與數字的詞類、讀音判斷不了的單字怎麼處理、衍生檔的授權與格式。
6. 選項 (e)：記住使用者在前後文裡的改選，另開 ADR（和 ADR-0025 的學習詞同一套存檔與隱私規則）。
7. libchewing：讀 `static_lm.arpa`（Git LFS，約 31.9 MB，下載要維護者同意）的詞彙、有沒有讀音、斷詞用哪份詞典、是否用到 `dict/moe` 或 LGPL 詞典；CC-100 用的是哪個子集。這些都【未查到】。
8. 選項 (a) 不夠時，由維護者決定是否開中文維基百科（CC BY-SA）的 ADR。
9. 裁判書暫不採用；若日後要用，只在本機、先處理個資與刪除義務。
10. 採用任何來源後，更新 data-sources 的「政府公開文字」候選列（OGDL 顯名、第 62 條、法規不收），並在研究 11 加註連到本篇。

## 來源（存取日 2026-12-13）

「來源」欄對應下列編號。

1. 行政院 政府網站資料開放宣告：<https://www.ey.gov.tw/Page/2EADDBFEDDB6357E>
2. 總統府 政府網站資料開放宣告、網站政策及聲明：<https://www.president.gov.tw/Page/18>、<https://www.president.gov.tw/Page/744>
3. 立法院網站資料開放宣告：<https://www.ly.gov.tw/Pages/List.aspx?nodeid=10772>
4. 政府資料開放授權條款第 1 版、立法院開放資料平臺授權條款：<https://data.gov.tw/license>、<https://data.ly.gov.tw/principle.action>
5. 行政院開放資料、行政院即時新聞資料集、robots.txt：<https://www.ey.gov.tw/opendata/>、<https://www.ey.gov.tw/opendata/BF42D887A7B414E2/154>、<https://www.ey.gov.tw/robots.txt>
6. data.gov.tw 部會新聞稿資料集（搜尋摘要）：<https://data.gov.tw/dataset/6421>、<https://data.gov.tw/dataset/48485>
7. 中文法規_法律資料檔下載：<https://data.gov.tw/dataset/18289>
8. 立法院開放資料平臺、原始檔類、公報原始檔案：<https://data.ly.gov.tw/>、<https://data.ly.gov.tw/listcatelog.action?catCd=161>、<https://data.ly.gov.tw/getds.action?id=41>
9. 著作權法全文、第 62 條：<https://law.moj.gov.tw/LawClass/LawAll.aspx?pcode=J0070017>、<https://law.moj.gov.tw/LawClass/LawSingle.aspx?pcode=J0070017&flno=62>
10. 司法院裁判書開放 API 規格說明（PDF）、司法院網站資料開放宣告（搜尋摘要）：<https://opendata.judicial.gov.tw/api/Newses/42/file>、<https://www2.judicial.gov.tw/司法院政府網站資料開放宣告.pdf>
11. 法院組織法第 83 條：<https://law.moj.gov.tw/LawClass/LawSingle.aspx?pcode=A0010053&flno=83>
12. 社群的裁判書爬取專案（搜尋摘要）：<https://github.com/yuzuEN/JudgementDigest/pull/13>、<https://github.com/luckstar77/crawl-judicial-cases>
13. 中央通訊社設置條例（搜尋摘要）：<https://6laws.net/6law/laws/中央通訊社設置條例.html>
14. 報導者〈主權 AI 與著作權〉：<https://www.twreporter.org/a/taiwan-sovereign-ai-zhtw-llm-copyright-conflict>
15. Common Voice README、zh-TW 句子目錄：<https://github.com/common-voice/common-voice/blob/main/README.md>、<https://github.com/common-voice/common-voice/tree/main/server/data/zh-TW>
16. Common Voice v28.0 統計：<https://github.com/common-voice/cv-dataset/blob/main/datasets/scripted-speech/cv-corpus-28.0-2026-12-04.json>
17. Common Voice Community Playbook、Mozilla Data Collective：<https://common-voice.github.io/community-playbook/sub_pages/text.html>、<https://mozilladatacollective.com/datasets/cmn2g7eaj01fio10769r1m96n>
18. Tatoeba 下載頁與分語言匯出：<https://tatoeba.org/en/downloads>、<https://downloads.tatoeba.org/exports/per_language/cmn/>
19. 中文維基新聞版權資訊、dump：<https://zh.wikinews.org/wiki/Wikinews:版权信息>、<https://dumps.wikimedia.org/zhwikinews/latest/>
20. Wikimedia 使用條款、中文維基百科 dump 與統計：<https://foundation.wikimedia.org/wiki/Policy:Terms_of_Use>、<https://dumps.wikimedia.org/zhwiki/latest/>、<https://zh.wikipedia.org/w/api.php?action=query&meta=siteinfo&siprop=statistics&format=json>
21. 中文維基百科繁簡處理說明、FOCI 2026 論文：<https://zh.wikipedia.org/wiki/Help:中文维基百科的繁简、地区词处理>、<https://www.petsymposium.org/foci/2026/foci-2026-0017.pdf>
22. 全球之聲繁中版：<https://zht.globalvoices.org/?m=202410>
23. Google Books Ngram datasets v3 與說明：<https://storage.googleapis.com/books/ngrams/books/datasetsv3.html>、<https://books.google.com/ngrams/info>
24. UD 中文樹庫：<https://github.com/UniversalDependencies/UD_Chinese-GSD>、<https://github.com/UniversalDependencies/UD_Chinese-HK>、<https://github.com/UniversalDependencies/UD_Chinese-PUD>
25. Leipzig 使用條款與下載頁（搜尋摘要）：<https://wortschatz.uni-leipzig.de/en/usage>、<https://wortschatz.uni-leipzig.de/en/download/Mandarin%20Chinese>
26. HPLT 3.0：<https://huggingface.co/datasets/HPLT/HPLT3.0/blob/main/README.md>
27. FineWeb-2、ODC-By 1.0：<https://huggingface.co/datasets/HuggingFaceFW/fineweb-2/blob/main/README.md>、<https://opendatacommons.org/licenses/by/1-0/>
28. CC-100、Common Crawl 使用條款：<https://data.statmt.org/cc-100/>、<https://commoncrawl.org/terms-of-use>
29. MADLAD-400、CulturaX：<https://huggingface.co/datasets/allenai/MADLAD-400/blob/main/README.md>、<https://huggingface.co/datasets/uonlp/CulturaX>
30. 台灣向的 Hugging Face 資料集：<https://huggingface.co/datasets/liswei/Taiwan-Text-Excellence-2B>、<https://huggingface.co/datasets/botp/yentinglin-zh_TW_c4>、<https://huggingface.co/datasets/yentinglin/twllm-data>、<https://huggingface.co/datasets/taide/TAIDE-14-tasks>、<https://huggingface.co/datasets/zetavg/coct-en-zh-tw-translations-twp-300k>
31. 報導者、環境資訊中心授權頁：<https://www.twreporter.org/a/license-footer>、<https://e-info.org.tw/copyright>
32. OPUS OpenSubtitles zh_TW：<https://opus.nlpl.eu/opusapi/?corpus=OpenSubtitles&source=zh_TW&preprocessing=mono&version=latest>
33. OpenCC：<https://github.com/BYVoid/OpenCC>
34. 小麥注音 Gramambular 2、移除 bigram 的 commit、UOM：<https://github.com/openvanilla/McBopomofo/blob/master/Source/Engine/gramambular2/README.md>、<https://github.com/openvanilla/McBopomofo/commit/fd9d81a2>、<https://github.com/openvanilla/McBopomofo/blob/master/Source/Engine/UserOverrideModel.cpp>
35. libchewing 解碼器、模型格式、訓練工具、NEWS：<https://github.com/chewing/libchewing/blob/master/src/conversion/decoder.rs>、<https://github.com/chewing/libchewing/blob/master/src/lm/static_lm.rs>、<https://github.com/chewing/libchewing/blob/master/tools/src/lm/learn.rs>、<https://github.com/chewing/libchewing/blob/master/NEWS>
36. libchewing-data `dict/chewing_v4`（README、`tuning.dat`、詞典 metadata、commit 紀錄、加入 CC BY 4.0 的 commit）與 `dict/moe`：<https://codeberg.org/chewing/libchewing-data/src/branch/master/dict/chewing_v4/README.md>、<https://codeberg.org/chewing/libchewing-data/src/branch/master/dict/chewing_v4/tuning.dat>、<https://codeberg.org/chewing/libchewing-data/src/branch/master/dict/chewing_v4/dictionary/_lexicon.rec>、<https://codeberg.org/chewing/libchewing-data/commits/branch/master/dict/chewing_v4>、<https://codeberg.org/chewing/libchewing-data/commit/56dd4414>、<https://codeberg.org/chewing/libchewing-data/src/branch/master/dict/moe/ATTRIBUTE.md>
37. vChewing、Megrez：<https://github.com/vChewing/vChewing-macOS/blob/main/README.md>、<https://github.com/vChewing/vChewing-macOS/blob/main/algorithm.md>、<https://github.com/vChewing/Megrez>
38. Fcitx5 libime：<https://github.com/fcitx/libime/blob/master/data/CMakeLists.txt>、<https://github.com/fcitx/libime/blob/master/REUSE.toml>
39. RIME 八股文：<https://github.com/lotem/librime-octagram>、<https://github.com/lotem/rime-octagram-data>
40. Mozc：<https://github.com/google/mozc/blob/master/src/data/dictionary_oss/README.txt>、<https://github.com/google/mozc/blob/master/VOCABULARY_POLICY.md>
41. SunPinyin、open-gram、libpinyin、Android PinyinIME：<https://github.com/sunpinyin/sunpinyin/blob/master/doc/SLM-train.mk>、<https://metadata.ftp-master.debian.org/changelogs//main/o/open-gram/unstable_copyright>、<https://github.com/libpinyin/libpinyin/blob/main/data/CMakeLists.txt>、<https://android.googlesource.com/platform/packages/inputmethods/PinyinIME/+/refs/heads/main/jni/include/ngram.h>
42. Authors Guild v. Google（2d Cir. 2015）：<https://www.govinfo.gov/content/pkg/USCOURTS-ca2-13-04829/pdf/USCOURTS-ca2-13-04829-0.pdf>
43. CC FAQ、CC wiki 資料探勘：<https://creativecommons.org/faq/>、<https://wiki.creativecommons.org/TDM>
44. Wikilegal/Database Rights：<https://meta.wikimedia.org/wiki/Wikilegal/Database_Rights>
45. 歐盟 DSM 指令第 4 條：<https://www.legislation.gov.uk/eudr/2019/790/article/4>
46. 智慧局 2025-08-29 電子郵件函釋：<https://www.tipo.gov.tw/tw/copyright/692-57511.html>
47. NBR 簡報（2026-03-09）、fineweb-zhtw 資料集頁：<https://www.nbr.org/publication/taiwans-emerging-ai-governance-building-from-the-basic-act-to-the-hard-questions-of-data-and-copyright/>、<https://huggingface.co/datasets/voidful/fineweb-zhtw>
