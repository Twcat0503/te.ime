# 華碩智慧輸入法 (ASUS Smart Input) UX 研究

研究日期：2026-12-03（以下所有來源之存取日期皆為 2026-12-03）
研究範圍：只做資料蒐集，未寫任何程式碼。

## 摘要

1. **產品本體**：華碩智慧輸入法（ASUS Smart Input）是注音（Zhuyin / Bopomofo）輸入法，主打「注音 / 英文混合模式」，不需按 Shift 切換中英文。華碩官網與多篇媒體都這樣描述。
2. **開發商**：媒體（電腦王 KOC）稱為華碩「自行開發」，屬中等可信度。搜尋中找不到自然輸入法、漢音、微軟等授權關係的資料，但也找不到明確的授權條款。
3. **版本與平台**：原本只給華碩電腦；1.1.0.0 版起開放一般 Windows PC / NB；需 Windows 10/11 64 位元 20H2 以上，不支援 S 模式；透過 Microsoft Store 免費下載。已見到 1.1.3.0（2024-09 的使用者回報）。沒有找到完整版本歷史，也沒有確認 1.1.0.0 的正式發布日期。
4. **最核心的差異**：與微軟新注音相比，它允許「打錯、混打」，系統自動判斷中文或英文並顯示所有按鍵，再靠「自動刪除贅字」修正。代價是對打字準確度要求較高，數字與符號輸入容易被誤判（已有社群回報）。
5. **使用者評價**：能找到的評價（媒體、Apple 生態部落格、華碩社群）集中於「中英混打省去 Shift」、「自動完成」、「框選查詢」，抱怨集中於「數字被轉成中文」、「候選窗偶發故障」、「注音顏文字難觸發」、「只支援 Windows」。PTT、Dcard、Mobile01 的討論串在本次搜尋中都找不到，這是本報告最大的資料缺口。
6. **2026-12-03 更正（維護者實機確認）**：模式只有「智慧注音／英文」（預設）與「純英文」，沒有純注音；單按 Shift 切換，切換時組字保留不送出，左右 Shift 可自訂，智慧模式 Shift+字母輸出大寫，狀態列有模式圖示。同日補充：CapsLock 只鎖定大寫、智慧模式照樣組注音（同日以截圖更正，原記為「一律英文」）；組字中的快捷鍵交給 app；智慧模式組字區顯示原始按鍵（`5k`），讀音（ㄓㄜ）顯示在浮動框，聲調後轉成中文並建議下一字。設計決定見 [ADR-0003](../adr/0003-smart-and-english-modes.md)。
7. **最大未知數**：
   - ~~中英切換的實際按鍵~~（已由維護者確認，見上一點）；
   - 「智慧選字」（句子層級轉換）是否存在；
   - 大小寫鎖定（CapsLock）行為；
   - 設定面板的完整選項；
   - 各候選字頁數與選字鍵；
   - 這些都必須在真機上操作確認。

---

## 產品背景

### 1. 開發商與授權

| 項目 | 結論 | 來源 | 可信度 |
| --- | --- | --- | --- |
| 開發商 | 華碩「自行開發」（ASUS in-house） | [電腦王 KOC](https://www.kocpc.com.tw/archives/524453) 原文「他們自行開發的『華碩智慧輸入法（ASUS Smart Input）』」 | 中（單一媒體陳述，華碩官方頁面未明寫） |
| 是否由自然輸入法 / 漢音 / 微軟授權 | **無法確認**。搜尋結果未提到任何此類關係；華碩 FAQ 也沒有開發商或授權資訊 | 搜尋結果與 [華碩 FAQ 1048621](https://www.asus.com/hk/support/FAQ/1048621) | 無資料 |
| 授權條款 | **無法確認**。華碩 FAQ 有一句免責聲明「不對上述產品供應商提供的內容或服務負責」，暗示有第三方供應商，但未具名 | [華碩 FAQ 1048621](https://www.asus.com/hk/support/FAQ/1048621) | 低（只是推論） |
| 是否免費 | 免費，可從 Microsoft Store 下載 | [華碩官網 FAQ](https://www.asus.com/hk/support/FAQ/1048621)、[techbang 2024-02-22 評測](https://www.techbang.com/posts/112374-asus-smart-input-method-hands-on-play) | 高 |

### 2. 支援的 Windows 與機型

| 項目 | 結論 | 來源 | 可信度 |
| --- | --- | --- | --- |
| 作業系統 | Windows 10/11 64 位元，版本 20H2 以上；不支援 S 模式 | [華碩官網](https://www.asus.com/tw/content/smartinput/)、[華碩 FAQ 1053534](https://www.asus.com/tw/support/faq/1053534/) | 高 |
| 機型 | 原本只給華碩機器（預裝）；1.1.0.0 版之後開放非華碩 PC / NB | [電腦王 KOC](https://www.kocpc.com.tw/archives/524453)、[techbang](https://www.techbang.com/posts/112374-asus-smart-input-method-hands-on-play) | 高（版本號），中（具體日期） |
| 不支援 | macOS、Windows 7、Cangjie / Simplex（僅注音） | [UpToGo 2026-06-08 實測](https://uptogo.com.tw/科技/華碩智慧輸入法好用嗎？/) | 中（單一評測） |
| 取得方式 | 預裝機器可在 Windows 輸入法設定中加入；非預裝機器請到 Microsoft Store 安裝 | [華碩 FAQ 1053534](https://www.asus.com/tw/support/faq/1053534/) | 高 |
| 公司 IT 限制 | 企業電腦可能無法安裝；Store 搜尋失敗時需暫時把 English (United States) 設為主要語言 | [UpToGo](https://uptogo.com.tw/科技/華碩智慧輸入法好用嗎？/) | 中（單一評測，屬於非官方做法，未驗證） |

### 3. 版本歷史

| 版本 / 時間 | 內容 | 來源 | 可信度 |
| --- | --- | --- | --- |
| 約 2023-12 上市（KOC 文章 2023-12-13，提到「聖誕前夕」在 Microsoft Store 開放） | 初期（推測為首發，無版本號） | [電腦王 KOC](https://www.kocpc.com.tw/archives/524453) | 低（日期由文章推得） |
| 1.1.0.0 | 開放非華碩 PC / NB | [華碩官網](https://www.asus.com/tw/content/smartinput/)、[techbang](https://www.techbang.com/posts/112374-asus-smart-input-method-hands-on-play) | 高（版號）；日期未確認 |
| 1.1.3.0 | 使用者回報「所」打成「n我」的問題（2024-09-03） | [華碩社群 zentalk](https://zentalk.asus.com/t5/user/viewprofilepage/user-id/328) | 中 |
| 最新版 | **無法確認** | — | — |

華碩 FAQ 頁面標示更新日期分別為 2024-06-20、2024-06-21、2024-06-26，但這些是 FAQ 的更新日，不是軟體版本日期。

---

## 功能與行為清單

信心度說明：「高」＝官方頁面明寫且多來源一致；「中」＝單一來源或媒體評測；「低」＝推論或來源互相矛盾。

| 功能 | 行為描述 | 來源 | 可信度 |
| --- | --- | --- | --- |
| 注音鍵盤配置 | 官方頁面與 FAQ 都只說「注音」，**沒有列出**標準 / 倚天 / 許氏 / 漢語拼音等配置。UpToGo 只說「只支援注音」 | [華碩官網](https://www.asus.com/tw/content/smartinput/)、[UpToGo](https://uptogo.com.tw/科技/華碩智慧輸入法好用嗎？/) | 低（配置清單無資料） |
| 注音 / 英文混合模式（預設） | 不需按 Shift 切換中英文；輸入法依打的內容自動判斷顯示中文還是英文，英文與數字可直接混打 | [華碩官網](https://www.asus.com/tw/content/smartinput/)、[techbang](https://www.techbang.com/posts/112374-asus-smart-input-method-hands-on-play) | 高 |
| 英文模式 | 獨立的純英文模式，可在遊戲等場景使用 | [華碩官網](https://www.asus.com/tw/content/smartinput/)、[UpToGo](https://uptogo.com.tw/科技/華碩智慧輸入法好用嗎？/) | 高（存在）；切換方式未確認 |
| 中英切換按鍵 | **【2026-12-03 維護者實機確認】** 只有兩種模式：智慧注音／英文（預設）與純英文，**沒有純注音模式**。單按 Shift 在兩者間切換；切換時組字保留、不送出；左右 Shift 可在設定中自訂；智慧模式下 Shift+字母輸出大寫英文；狀態列圖示隨模式切換；CapsLock 只鎖定大寫、智慧模式照樣組注音（同日補充，並以截圖更正）。（另：Win+Space、Alt+Shift 是系統切換「輸入法」的按鍵） | 維護者實機經驗；[techbang](https://www.techbang.com/posts/112374-asus-smart-input-method-hands-on-play)、[UpToGo](https://uptogo.com.tw/科技/華碩智慧輸入法好用嗎？/) | 高（維護者確認） |
| 已輸入文字切換時的行為 | 混合模式下「幾乎所有按鍵都會顯示」，錯誤字母保留；偵測到多餘字母時可用「自動刪除贅字」修正，並有 undo 選項。切換中英時的處理方式**無資料** | [techbang](https://www.techbang.com/posts/112374-asus-smart-input-method-hands-on-play)（有 undo 描述） | 中 |
| 自動刪除贅字（智慧修正） | 官方：「輸入錯誤的多餘英文字母會自動移除」。KOC：「自動修正」多餘英文字母。UpToGo：移除的是多餘的「注音符號」（自動刪除冗餘拼音）。**三者描述不一致**，實際行為需實測 | [華碩官網](https://www.asus.com/tw/content/smartinput/)、[KOC](https://www.kocpc.com.tw/archives/524453)、[UpToGo](https://uptogo.com.tw/科技/華碩智慧輸入法好用嗎？/) | 中（存在）；低（具體規則） |
| 修正替換選單 | 游標移到字前，按 ↑ 叫出替換清單，左右鍵選字，Enter 確認 | [techbang](https://www.techbang.com/posts/112374-asus-smart-input-method-hands-on-play)、[搜尋摘要](https://www.asus.com/tw/content/smartinput/) | 中 |
| 智慧選字（句子層級轉換） | **無資料**。官方與評測都沒提到整句轉換；UpToGo 提到「AI 判斷中英混打」，但無技術細節 | [UpToGo](https://uptogo.com.tw/科技/華碩智慧輸入法好用嗎？/) | 低 |
| 模糊輸入 / 注音容錯 | 無直接資料。KOC / UpToGo 描述「容錯率小，需要打字準確」 | [techbang](https://www.techbang.com/posts/112374-asus-smart-input-method-hands-on-play) | 低 |
| 英文單字偵測 | 中英混打時自動判定英文，英文字可直接保留；單一注音符號可能被當成英文字母 | [UpToGo](https://uptogo.com.tw/科技/華碩智慧輸入法好用嗎？/) | 中 |
| 自動完成（聯想） | 依輸入習慣與常用詞彙建議；按 **→** 或 **Tab** 接受；建議文字以虛線底線標示，可繼續編輯、可換其他候選；不阻擋輸入 | [華碩官網](https://www.asus.com/tw/content/smartinput/)、[techbang](https://www.techbang.com/posts/112374-asus-smart-input-method-hands-on-play) | 高 |
| 學習使用者習慣 | 會記住常打的人名與詞彙，之後會優先建議 | [techbang](https://www.techbang.com/posts/112374-asus-smart-input-method-hands-on-play)、[UpToGo](https://uptogo.com.tw/科技/華碩智慧輸入法好用嗎？/) | 中 |
| 雲端候選字 | **無資料**，未在任何來源提到雲端功能 | — | 無資料 |
| 候選字窗 | 「經過優化的選詞演算法」（官方宣傳語，無細節）；↓ 叫出候選字；候選窗偶發故障，按 Enter 重打可修復 | [華碩官網](https://www.asus.com/tw/content/smartinput/)、[techbang](https://www.techbang.com/posts/112374-asus-smart-input-method-hands-on-play) | 中 |
| 候選字數量、選字鍵 1–9、翻頁鍵 | **無資料**。官方與評測都沒寫 | — | 無資料 |
| 標點符號 | 按「重音」鍵（~ / `，同一鍵）開啟符號選單；Tab / PageUp / PageDown 切換分類；方向鍵 + Enter 選符號 | [華碩官網](https://www.asus.com/tw/content/smartinput/)、[UpToGo](https://uptogo.com.tw/科技/華碩智慧輸入法好用嗎？/)（UpToGo 寫的是反引號） | 高 |
| 全形標點 | 按 **Ctrl + 符號鍵** 直接輸入全形標點，例如 Ctrl + 逗號 | [華碩官網](https://www.asus.com/tw/content/smartinput/)、[KOC](https://www.kocpc.com.tw/archives/524453) | 高 |
| 全形 / 半形空白 | 混合模式下 Space 可能輸出**全形空白**（UpToGo 作者指出的缺點） | [UpToGo](https://uptogo.com.tw/科技/華碩智慧輸入法好用嗎？/) | 中 |
| 符號 / Emoji 輸入 | 符號選單（重音鍵）內含符號分類；Emoji 無資料。注音顏文字需要按 Space 再按 ↑ 選候選，且作者認為難觸發 | [華碩官網](https://www.asus.com/tw/content/smartinput/)、[UpToGo](https://uptogo.com.tw/科技/華碩智慧輸入法好用嗎？/) | 中（符號）；低（Emoji） |
| 框選查詢 / 翻譯 | 選取文字後連按 **Ctrl 兩次** 開啟翻譯與讀音（喇叭圖示播放），可加入自訂詞彙或快捷文字 | [華碩官網](https://www.asus.com/tw/content/smartinput/)、[KOC](https://www.kocpc.com.tw/archives/524453)、[applealmond](https://applealmond.com/posts/223408) | 高 |
| 快捷文字（縮寫展開） | 重音鍵 + Space 觸發快捷文字，再按 Enter 選取 | [華碩官網](https://www.asus.com/tw/content/smartinput/)、[UpToGo](https://uptogo.com.tw/科技/華碩智慧輸入法好用嗎？/) | 高（存在）；細節中 |
| 自訂詞彙 / 個人詞庫 | 上限 **2,500 個**；僅支援繁體中文詞彙，不支援注音或英文；單詞超過 9 字無法匯入；可匯出入（檔案格式與副檔名未確認）；可匯入微軟注音的「使用者片語」或「使用者造詞工具」檔案 | [華碩 FAQ 1048635](https://www.asus.com/hk/support/FAQ/1048635) | 高 |
| 設定 / 教學入口 | 工作列圖示按右鍵 →「教學與設定」；FAQ 指出版本號也在此處顯示 | [搜尋摘要](https://www.asus.com/tw/content/smartinput/)、[華碩 FAQ 1053534](https://www.asus.com/tw/support/faq/1053534/) | 中（入口）；設定項目**無資料** |
| 大小寫鎖定 (CapsLock) | **【2026-12-03 維護者實機確認，同日更正】** 只鎖定大寫：智慧模式照樣組注音，`5k` 顯示為 `5K`＋讀音「ㄓㄜ」；Shift+字母為純英文小寫 | 維護者實機經驗與截圖 | 高（維護者確認） |
| 防毒相容性問題 | 防毒的「銀行與付款防護」或「保護所有瀏覽器」可能導致瀏覽器內無法使用，需關閉該選項 | [華碩 FAQ 1053534](https://www.asus.com/tw/support/faq/1053534/) | 高 |
| 效能 / 延遲 | 媒體評價「判斷即時」、比 iPhone 的英文預測更快出現（單一作者感受） | [applealmond](https://applealmond.com/posts/223408) | 低 |

---

## 與微軟注音的差異

微軟注音的依據：[Microsoft Traditional Chinese IME 支援頁（support.microsoft.com/help/5001290）](https://support.microsoft.com/help/5001290)。注意：該頁標題為 Microsoft Bopomofo / Traditional Chinese IME，內文**未使用「新注音」或 New Phonetic 名稱**，把它對應到 Win10/11 內建新注音是推論。

| 項目 | 微軟注音（官方頁面） | 華碩智慧輸入法 | 差異 / 備註 | 可信度 |
| --- | --- | --- | --- | --- |
| 中英切換 | **Shift** 切換中文 / 英文模式 | 混合模式不需切換，自動判斷 | 核心差異 | 高（兩邊都有來源） |
| 全形 / 半形 | **Shift + Space** | 按 Ctrl + 符號鍵輸入全形標點；Space 行為見上表 | 按鍵不同 | 高（微軟）；中（華碩） |
| 全形符號 | Ctrl + 符號（例：Ctrl + 逗號）；中文模式有效 | Ctrl + 符號鍵 | 相同 | 高 |
| 符號鍵盤 | **Ctrl + Alt + 逗號**，連續按鍵可選 | 重音鍵（~ / `）開符號選單 | 不同；UpToGo 指出華碩重音鍵與 Ctrl 全形習慣衝突 | 高（微軟）；中（華碩） |
| 反引號前綴 | 反引號 + 符號鍵、反引號 + U + Unicode + Space、反引號 + B + Big5 碼 | 反引號 + Space 觸發快捷文字 | 華碩未提碼位輸入 | 高（微軟）；中（華碩） |
| 候選字選擇 | ↓ 進入候選窗、方向鍵移動、Space 翻頁、Tab / → 展開表格、數字鍵選字、Enter 確認 | 候選字用方向鍵；選字鍵與翻頁**無資料** | 華碩選字細節需實測 | 高（微軟）；低（華碩） |
| 聯想詞選字 | 聯想詞視窗中 Shift + 數字選字（需開啟「提示詞句」） | 自動完成：→ / Tab 接受 | 機制不同（逐字聯想 vs 接受單一建議） | 高（微軟）；高（華碩） |
| 注音容錯 | 打錯就無法輸入該字（UpToGo 引述） | 顯示按鍵、事後修正 | 華碩刻意容錯 | 中 |
| 自動把不合法注音轉英數 | 微軟有「自動將不合注音的按鍵序列轉為英數」選項 | 混合模式的核心機制 | 同一概念的不同實作 | 高（微軟選項）；中（華碩） |
| 注音配置 | 微軟頁面列出 標準 / 漢語拼音 / 倚天 / 台灣拼音 | 無資料 | 差異待實測 | 高（微軟）；低（華碩） |
| 智慧選字 / 句子轉換 | 微軟頁面**未提及** | 無資料 | 兩者都無法確認 | — |
| CapsLock | 微軟頁面**未提及** | 無資料 | 兩者都無法確認 | — |
| 個人詞庫 | 可匯出的使用者片語 / 造詞工具 | 可匯入微軟格式 | 華碩向微軟注音看齊的遷移路徑 | 高 |

---

## 使用者評價

在 PTT、Dcard、Mobile01 找不到直接相關的討論串（搜尋結果中只有無關的舊文或其他輸入法的 Dcard 貼文）。以下評價來源僅限媒體、部落格與華碩社群。

### 正面

- **中英混打省去 Shift**：最常被提到的優點。techbang 作者稱「真的可以減少很多時間」；UpToGo 作者稱「你完全不需要按下 Shift 鍵」；applealmond 稱「超級方便」。
- **自動完成速度**：applealmond 作者稱比 iPhone 的英文預測更即時。
- **框選查詢**：連按 Ctrl 兩次查詢翻譯與讀音，多篇提及。
- **記住人名與詞彙**：UpToGo 作者稱比微軟注音少打錯字。
- **Microsoft Store 評分**：KOC 報導時為 4.7 分（2023 年底，之後的評分**無法確認**）。
- UpToGo 引述的用戶說法「混合模式準確率 90% 以上」，但文章未提供測試來源，只能當作單一說法。

### 負面

- **數字被轉成中文**：華碩社群 zentalk 的使用者（2024-07-31）回報，用 TKL 鍵盤在中英模式打數字會被轉成中文字（例：`i374` 變成「嚄74」），並要求純數字或純注音的輸入模式。
- **注音輸入異常**：同一使用者（2024-09-03）回報在 1.1.3.0 版打「所」會變成「n我」，且在另一主機板上也重現，華碩客服有回覆。
- **候選窗偶發故障**：techbang 作者指出，需按 Enter 重打才能修復。
- **必須打字精準**：UpToGo 與 techbang 都指出，多餘字母仍會顯示，容錯有限。
- **注音顏文字難觸發**：UpToGo 作者列為缺點。
- **遊戲相容性**：UpToGo 作者指出部分射擊遊戲（APEX）仍有彈出視窗問題，建議切換為英文模式。
- **符號鍵衝突**：UpToGo 指出反引號預設值與習慣用 Ctrl 全形標點的用戶衝突。
- **未輸入文字遺失**：UpToGo 指出滑鼠點擊未按 Enter 的文字可能消失；Excel / Word 重度使用時偶爾重複字元。
- **平台限制**：只支援 Windows，無 Mac 版（applealmond、UpToGo 都提到）。

---

## 尚待確認的問題（需在真機 ASUS Windows 上實測）

1. ~~**中英切換鍵**~~：已確認（單按 Shift 切純英文、組字保留，見摘要第 6 點）。CapsLock 也已確認（只鎖定大寫、照樣組注音）；剩下模式是全域還是逐視窗。
2. **智慧選字（句子層級轉換）**：是否存在？若存在，觸發鍵與候選列表行為為何？
3. **候選字**：每頁幾個候選字、選字鍵是 1–9 還是 A–Z 或其他、翻頁鍵、↑↓ 與 ←→ 的實際作用。
4. **注音鍵盤配置**：是否支援標準 / 倚天 / 許氏 / 漢語拼音 / 台灣拼音；若有，數字鍵聲調行為為何。
5. ~~**CapsLock 行為**~~：已確認，只鎖定大寫、智慧模式照樣組注音（見摘要第 6 點）。
6. **注音容錯規則**：「自動刪除贅字」到底刪除英文字母還是注音符號（官方 / KOC / UpToGo 說法不一致）；其判斷門檻與 undo 機制。
7. **數字與符號在混合模式的處理**：數字是否會被誤轉中文（使用者回報的問題是否仍存在於最新版）。
8. **全形 / 半形切換**：是否有 Shift + Space 或其他切換，以及混合模式下空白輸出全形還是半形。
9. **Emoji 與顏文字**：是否有 Emoji 面板；注音顏文字的觸發條件。
10. **設定面板完整選項**：「教學與設定」中所有可調項目（自動完成開關、自動刪除贅字開關、快捷鍵自訂、外觀等）。
11. **快捷鍵是否可自訂**：例如 Ctrl 連按是否可改。
12. **個人詞庫檔案格式**：匯出的檔案格式與副檔名、與微軟注音匯入的相容性是否實測通過。
13. **最新版本號與更新紀錄**：本次只找到 1.1.0.0 與 1.1.3.0 的證據。
14. **開發商與授權**：確認 Microsoft Store 上的 publisher 與授權條款（本次搜尋無法取得 Store 頁面的 publisher 欄位，WebFetch 只抓到標題）。
15. **與其他系統的互動**：與 Win+Space、Alt+Shift 切換的交互、與 Windows 內建 IME 的切換順序、多螢幕或遠端桌面環境。
16. **防毒軟體相容性**：瀏覽器中是否可正常使用（華碩 FAQ 指出的「銀行與付款防護」選項）。
17. **在非 ASUS 硬體上的表現**：是否與預裝版一致；是否有機型差異。
18. **PTT / Dcard / Mobile01 的真實使用者評價**：需人工在站內搜尋「華碩智慧輸入法」「華碩輸入法」補充。

---

## 參考來源（存取日期：2026-12-03）

官方與技術來源：
- 華碩官網產品頁：https://www.asus.com/tw/content/smartinput/ （WebFetch 驗證）
- 華碩 FAQ「華碩智慧輸入法 相關介紹」：https://www.asus.com/tw/support/faq/1053534/ （WebFetch 驗證）
- 華碩 FAQ 1048621（香港站）：https://www.asus.com/hk/support/FAQ/1048621 （WebFetch 驗證）
- 華碩 FAQ 1048635「個人詞庫常見問題」：https://www.asus.com/hk/support/FAQ/1048635 （WebFetch 驗證）
- 微軟注音（Microsoft Traditional Chinese IME）支援頁：https://support.microsoft.com/help/5001290 （WebFetch 驗證）
- Microsoft Store（ASUS Smart Input）：https://apps.microsoft.com/detail/9mt4l79z1g0n?hl=en-US （僅抓到頁面標題，publisher / 評分 / 版本**未取得**）

媒體與評測：
- techbang（2024-02-22，作者 ycr，版本 1.1.0.0）：https://www.techbang.com/posts/112374-asus-smart-input-method-hands-on-play （WebFetch 驗證）
- UpToGo（2026-06-08）：https://uptogo.com.tw/科技/華碩智慧輸入法好用嗎？/ （WebFetch 驗證）
- 電腦王 KOC（2023-12-13，更新 2026-08-04）：https://www.kocpc.com.tw/archives/524453 （原網址 koc.com.tw/archives/524453 會 301 轉址，WebFetch 驗證）
- 電腦王 KOC About 頁（僅用於確認出版方）：https://en.kocpc.com.tw/?p=13076 （WebFetch 驗證）
- applealmond（最後更新 2024-03-04）：https://applealmond.com/posts/223408 （WebFetch 驗證）

社群：
- 華碩 Zentalk 使用者 fq33578 的三則貼文（2024-07-31、2024-09-03、2024-09-05）：https://zentalk.asus.com/t5/user/viewprofilepage/user-id/328 （WebFetch 驗證，個別貼文頁未逐一開啟）

未找到來源（搜尋過但無結果）：
- PTT Windows 板、Dcard、Mobile01 上關於華碩智慧輸入法的討論串。
- 自然輸入法、漢音、微軟與本輸入法的授權關係。
- 微軟注音的智慧選字、CapsLock 行為的官方說明（支援頁未提及）。

## 方法與可信度說明

- 搜尋工具回傳的摘要有時會把不同來源混在一起，本報告的每一條事實都以 WebFetch 直接開啟來源頁後核對；無法核對的項目已標為「無資料」或「低」。
- 「可信度」欄位：高 = 官方頁面或多來源一致；中 = 單一媒體評測或社群回報；低 = 推論、來源互相矛盾，或只有間接證據。
- 本報告所有 UX 行為都未在真機操作驗證，是否與實際版本一致需在「尚待確認的問題」中逐項實測。
