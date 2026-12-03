# te.ime macOS 研究報告：鍵位、修飾鍵與快捷鍵

- 研究範圍：macOS 注音輸入法的鍵位配置、修飾鍵行為、系統快捷鍵衝突、單按 Shift 切換模式、模式指示（對應 te.ime 的 IMK 前端）
- 研究日期：2026-12-03（存取日皆為 2026-12-03）
- 研究性質：僅研究，未撰寫程式碼

本報告的可信度標示：

- 【已驗證】：實際抓取到該頁面內容，並可對照引文。
- 【已驗證，社群】：來自第三方專案、論壇或部落格的內容，且實際讀到全文。
- 【搜尋摘要】：只看到搜尋引擎回傳的摘要，未讀全文（比【已驗證】弱，不可當成完整結論）。
- 【推論】：依來源或一般知識推斷，未有來源直接佐證。
- 【未查到】：本次研究找不到可用來源，或抓取失敗。

## 摘要

1. 華碩的單按 Shift 切換模式，在 macOS 上最可靠的做法是參考 vChewing 的設計：只靠 IMK 收到的 NSEvent 串流判斷，不監聽全域鍵盤，因此不需要輔助使用權限（README 已驗證）。
2. vChewing 的 README 明確要求 macOS 10.15 以上才支援 Shift 中英切換；te.ime 若支援 macOS 13 以上（McBopomofo 的需求）則不受此限制。
3. Apple 內建注音的快捷鍵是 Control-Shift-Z（注音）與 Control-Shift-E（倚天式 Eten），半形標點是 Option-Shift-H，全形標點不是用 Control 組合；te.ime 的 Ctrl+符號全形標點要避開 Control 系列的系統快捷鍵衝突，建議改用與 Apple 一致的 Option 系列或另行評估。
4. Apple 內建注音的快捷鍵表中沒有任何 Caps Lock 或 Shift 切換模式的項目。Caps Lock 與 Shift 在 Apple 內建注音中的實際行為仍未查到，需實機確認。
5. 「使用大寫鎖定鍵切換 ABC 輸入法」選項只有在輸入來源清單中加入非拉丁輸入法後才會出現；各 macOS 版本的預設值未查到。te.ime 的 Caps Lock 行為因此不能假設。
6. ISO 鍵盤上 ` 與 § 的 keycode 在 macOS 上有已知互換問題（WebKit、QEMU、Blender 都有相關紀錄），te.ime 在 ISO 硬體上若依 keyCode 判斷而非依字元判斷，會出錯；建議以 charactersIgnoringModifiers 為主，keyCode 為輔並且要實機測。
7. Apple 官方 Developer 文件（NSEvent.ModifierFlags.numericPad、overrideKeyboard）本次抓取均回 404，相關 API 細節未能直接驗證，只能依搜尋摘要與一般知識推論。
8. 數字鍵盤在注音模式下的行為（輸出數字或注音）、Globe 鍵設定的預設值、Mac 注音在 Shift 誤觸發上的時間門檻，本次皆未查到直接來源。

## A. 鍵位與鍵盤硬體

### 1. 實體鍵盤種類與台灣販售的 Mac 鍵盤

- 一般分為 ANSI（美式）、ISO（歐式）、JIS（日式）三類。【推論】ANSI 的 ` 鍵在左上角、Enter 為倒 L 形；ISO 多一個獨立的 § 鍵（即 kVK_ISO_Section）並且 Enter 為矩形；JIS 另有 ¥、_、英數、かな 鍵。
- 台灣販售的 Mac 是否為 ANSI、是否印注音或倉頡：【未查到】。需要 Apple 台灣官網的鍵盤規格頁或實機確認。
- 注音在 ` 1–0 - = [ ] \ ; ' , . / 這些位置的差異：本次未查到各鍵盤的具體映射表。【推論】ISO 與 JIS 的 ` 或 § 與 US 位置不同，JIS 的 ] 與 @ 等符號位置也不同，會影響以 US 位置為基準的注音映射。

### 2. kVK_* 虛擬鍵碼與 overrideKeyboard

- 【搜尋摘要】QEMU keycodemapdb 的修正紀錄指出：macOS 在辨識為 ISO 配置時，會互換 kVK_ANSI_Grave 與 kVK_ISO_Section 的 keycode（來源：<https://qemu.googlesource.com/keycodemapdb/+/0c3623cfd9ecbcfe60bb8584a0e4c10bd48a4378> ，搜尋摘要）。
- 【搜尋摘要】WebKit 的 bug 244202 與 Blender 的 issue 109630 也記錄了同類的 ` 鍵行為異常（來源：<https://bugs.webkit.org/show_bug.cgi?id=244202> 、<https://projects.blender.org/blender/blender/issues/109630> ，搜尋摘要）。
- 【搜尋摘要】Apple Developer Forums 的回覆建議：快捷鍵字元應以 charactersIgnoringModifiers 取得，而不是依 keyCode 推斷（<https://developer.apple.com/forums/thread/729242> ，搜尋摘要）。
- 【未查到】overrideKeyboard(withKeyboardNamed:) 在 ISO／JIS 硬體上指定 US 配置後，charactersIgnoringModifiers 的確切回傳值。Apple 官方文件頁面抓取回 404。
- 【推論】在 ISO 硬體上，即使指定 US 配置，§ 與 ` 的 keyCode 仍可能與 ANSI 不同，因此 te.ime 應以字元為主判斷，keyCode 只用於 ANSI 上的具名鍵（Shift、Return、Delete 等）。這一點必須實機測。
- 【推論】JIS 的 kVK_JIS_Yen、kVK_JIS_Underscore、kVK_JIS_Eisu、kVK_JIS_Kana 為 JIS 專用鍵，與注音無直接關係；te.ime 不應把它們映射為注音輸入，但需確認它們在輸入法中是否會被 IMK 送出。

### 3. 基礎鍵盤配置不是 US 時的其他注音輸入法做法

- 【已驗證】vChewing README 提到螢幕模擬鍵盤僅支援「傳統大千」與「傳統倚天」兩種佈局（<https://github.com/vChewing/vChewing-macOS> ，抓取）。
- 【未查到】vChewing 與 McBopomofo 是否有「基礎鍵盤配置」設定（例如 Dvorak、法文）：本次抓取的 README 未提及。McBopomofo 的 README 抓取結果只有系統需求與授權資訊（<https://github.com/openvanilla/McBopomofo> ，抓取但內容不足）。需直接查看兩者的偏好設定原始碼或 FAQ。

### 4. Apple 內建「注音－繁體」的鍵盤配置與 Shift、Caps Lock、全形標點

- 【已驗證】Apple 支援頁列出的注音相關快捷鍵：切換到注音－繁體為 Control-Shift-Z；切換到注音倚天－繁體（Zhuyin Eten）為 Control-Shift-E；半形標點為 Option-Shift-H；標點符號視窗為 Option-Shift-B；Facemarks 與標點視窗為 Shift-6；刪除選取字詞為 Shift-Delete（<https://support.apple.com/en-lb/guide/chinese-input-method/keyboard-shortcuts-for-traditional-chinese-cimkeyt36646/104/mac/12.0> ，抓取）。
- 【已驗證】同一頁沒有任何 Caps Lock、單獨 Shift 切換模式、或 Control 符號輸出全形標點的項目（同上來源）。
- 【搜尋摘要】Apple 支援文件中，注音的鍵盤配置有「注音」與「注音倚天」兩種；許氏、漢語拼音、Hsu 等在 macOS 內建注音中的可用性未查到（<https://support.apple.com/guide/chinese-input-method/cimzet40713/mac> ，搜尋摘要）。
- 【搜尋摘要】Apple 社群有使用者反映舊版 macOS 的 QWERTY 式注音配置找不到，回覆建議使用 Zhuyin Eten（<https://groups.google.com/g/chinesemac/c/gcxkMx1jHjc> ，搜尋摘要，屬社群意見）。
- 【未查到】內建注音的 Shift 與 Caps Lock 實際行為，以及全形標點的預設鍵。

### 5. 數字鍵盤（keypad）在注音模式下的行為

- 【未查到】Apple 內建、McBopomofo、vChewing、微軟注音在注音模式下按數字鍵盤的結果，本次未找到來源。
- 【推論】數字鍵盤的 keyCode 為 kVK_ANSI_Keypad0 至 kVK_ANSI_Keypad9 等，與主鍵盤數字鍵的 kVK_ANSI_1 等不同；te.ime 可依 keyCode 區分。
- 【推論】NSEvent.ModifierFlags.numericPad 會在數字鍵盤上設定，但方向鍵、Home、End、PageUp、PageDown 等導航鍵在 macOS 上也會設定此旗標（一般 AppKit 行為）。因此只用 numericPad 旗標判斷數字鍵盤是陷阱，應同時檢查 keyCode。此點因官方頁面 404 而僅為推論，需實機確認。

### 6. Mac 缺少的 Windows 鍵與華碩功能的對應

- 【推論】MacBook 內建鍵盤沒有獨立 PageUp、PageDown、Home、End、Insert、右 Ctrl、Menu 鍵；一般以 Fn＋方向鍵（上為 PageUp、下為 PageDown、左為 Home、右為 End）對應，Fn＋Delete 對應 Forward Delete。此為一般 macOS 慣例，未有單一來源。
- 【推論】華碩符號選單的「Tab／PageUp／PageDown 換分類」與候選窗翻頁，在 Mac 上可由 Tab、Fn＋上下、或 ] [ 、- = 等鍵承擔，但需與注音既有的選字鍵（數字鍵、空白、上下左右）不衝突。具體方案未查到來源。

## B. 修飾鍵與系統快捷鍵

### 7. Command、Option、Control、Fn／Globe 的角色；組字中收到修飾鍵組合的處理

- 【已驗證】Apple 內建注音用 Option-Shift 系列作為標點與半形相關快捷鍵，Control-Shift 系列作為切換注音方案（同 A.4 來源）。
- 【搜尋摘要】Option+字母在 US 配置下會產生特殊字元與 dead key（一般 macOS 行為，【推論】）。
- 【未查到】McBopomofo、vChewing、Squirrel、Apple 內建在組字中收到 Option、Command、Control 組合時，是先送出組字再放行、保留組字放行、還是吃掉。需讀各專案的 handle(event) 原始碼。
- 【已驗證】Squirrel 的 README 提到以 Ctrl+` 或 F4 呼出方案選單（<https://github.com/rime/squirrel> ，抓取）。這只說明它的呼叫鍵，不代表它對 Command、Option、Control 組合的處理方式。

### 8. 會影響輸入法的系統快捷鍵與設定

- 【未查到】Control+Space、Control+Option+Space、Globe 鍵「按下 🌐 鍵時」選項的預設值、Command+Space、Command+Control+Space（表情符號）、Command+Shift+3/4/5（截圖是否會送出按鍵事件給輸入法）、Control+數字（Mission Control）、Control+方向鍵的輸入法攔截行為。本次 Apple 相關頁面（Globe 鍵設定、輸入來源快捷鍵）抓取失敗或內容不足。
- 【搜尋摘要】Apple 支援頁說明「使用大寫鎖定鍵切換至／切回最近使用的拉丁輸入來源」的設定路徑為：系統設定 > 鍵盤 > 文字輸入 > 編輯。此選項只有在加入非拉丁輸入法後才會顯示（<https://support.apple.com/guide/mac-help/mchl84525d76> ，搜尋摘要，未讀全文）。
- 【搜尋摘要】Sonoma 與 Sequoia 的 Caps Lock 切換 ABC 預設值：未查到明確來源。社群回報（Apple 社群 2026 年的一則貼文）顯示此功能仍存在且需手動開啟，但屬個別案例，不可當作預設值依據（<https://discussions.apple.com/thread/255672750> ，搜尋摘要）。
- 【推論】Control+數字與 Control+方向鍵是 Mission Control 的預設快捷鍵，一般會先被系統處理，輸入法通常收不到。需實機確認。

### 9. ABC 輸入來源與 te.ime 純英文模式的重複

- 【未查到】macOS 是否允許移除 ABC 並保留其他輸入法：本次未直接驗證。
- 【推論】Apple 系統設定通常允許移除 ABC，但若移除後輸入來源清單只剩第三方輸入法，Caps Lock 切換 ABC 的選項將無意義。其他 Mac 注音輸入法的建議設定：本次未查到官方建議。
- 【推論】te.ime 的純英文模式若與系統 ABC 並存，使用者會有兩種「英文」入口，建議在說明文件中說明兩者的關係，並提供在 te.ime 內切換而不要求切換系統輸入來源。

### 10. Ctrl+符號全形標點與系統快捷鍵衝突

- 【已驗證】Apple 內建注音的半形標點用 Option-Shift-H，標點視窗用 Option-Shift-B，由此可推論 Apple 不用 Control 組合作為全形標點入口（同 A.4 來源）。
- 【推論】Control+Space、Control+數字、Control+方向鍵都是 macOS 常用系統快捷鍵，若 te.ime 使用 Control+符號鍵，部分組合可能被系統或 Terminal、編輯器先攔截，需實機確認。
- 【未查到】McBopomofo 與 vChewing 的全形標點實際按鍵。

## C. 單按 Shift 的陷阱

### 11. 誤觸發情境與避免做法

- 【已驗證，社群】vChewing README 表示 Shift 中英切換需要 macOS 10.15 以上，且只接觸 IMKServer 傳來的 NSEvent 串流，不需要監聽全域鍵盤事件、也不需要輔助使用權限（<https://github.com/vChewing/vChewing-macOS> ，抓取；內容為中文 README）。
- 【搜尋摘要】vChewing-macOS 的第三方鏡像 commit 顯示：Caps Lock 開啟時，Shift 切換功能會停用（<https://testgitea.trustie.net/floraachy/vChewing-macOS/commit/cbdc68e1802748c8d5f5d3cf56afa2924af4ca3c> ，搜尋摘要，第三方鏡像，需與 vChewing 官方版本對照）。
- 【搜尋摘要】ibus-cangjie 的 merge request 115 描述：Shift 切換只在 Shift 單獨按下並放開時觸發，忽略 Shift 組合（<https://gitlab.freedesktop.org/cangjie/ibus-cangjie/-/merge_requests/115> ，搜尋摘要）。
- 【搜尋摘要】Red Hat bug 169122 記錄：預設以 Shift 放開切換中英的熱鍵太容易誤觸發（<https://bugzilla.redhat.com/show_bug.cgi?id=169122> ，搜尋摘要）。
- 【搜尋摘要】fcitx5 在 Shift 相關的 ibus-table 問題上未受影響，但 fcitx5 自身的 Shift 切換源碼本次未查到（搜尋摘要，無來源可讀）。
- 【未查到】vChewing、McBopomofo、Squirrel 的時間門檻（毫秒數）、是否監聽滑鼠事件、是否檢查其他修飾鍵。本次未取得原始碼內容（vChewing 的 ShiftKeyHandling.swift 路徑抓取回 404）。
- 【搜尋摘要】Codeberg libchewing issue 619 為「Shift 切換中英」的功能需求紀錄（<https://codeberg.org/chewing/libchewing/issues/619> ，搜尋摘要）。
- 【搜尋摘要】社群討論指出：台灣與香港的輸入法傳統上沒有 Shift 熱鍵，使用者可能因 Shift 切換成英文而困惑（SourceForge 討論，搜尋摘要，來源未直接讀到全文）。這點與華碩「單按 Shift 切換」的使用者預期有關，需在 te.ime 的說明中提醒。

### 12. IMK recognizedEvents 與 flagsChanged 收不到的情境

- 【未查到】IMK 的 recognizedEvents 是否能加入滑鼠事件以偵測 Shift+點擊：Apple 官方 IMKInputController 文件頁面抓取回 404，本次未能直接驗證。
- 【推論】flagsChanged 在 NSMenu 開啟、開啟與儲存對話框、Secure Input 狀態下，輸入法是否收得到，需實機測試；一般認為在 Secure Input（例如密碼欄位）時輸入法不會收到按鍵事件。
- 【推論】若要偵測 Shift+點擊，較可能的做法是不靠 IMK 收滑鼠事件，而是以「Shift 放開時中間沒有任何鍵盤或滑鼠事件」作為判斷條件，但這需要 flagsChanged 之外的事件來源，仍需實機驗證。

## D. 模式指示

### 13. IMK 輸入法的模式指示做法

- 【未查到】McBopomofo、vChewing 在選單列或游標旁顯示模式的具體做法。本次未抓取到其原始碼或 FAQ。
- 【推論】IMK 常見做法是在 Info.plist 中設定多個 tsInputModeListKey 項目，每個項目使用不同的 TISIconLabels 或 tiff 圖示，並以 TISSelectInputSource 切換；但單一輸入法內部的「智慧／英文」模式切換，不一定會更新系統選單列的圖示，需實機確認。
- 【推論】若 te.ime 要顯示 Windows 工作列式的模式圖示，較穩定的做法是把「智慧注音」與「純英文」做成兩個 input mode，但這會讓系統輸入來源清單多出一項，需考慮使用者體驗。

### 14. macOS 14 Sonoma 起的游標旁指示器

- 【未查到】游標旁的輸入來源與大寫鎖定指示器是否反映 IMK 內部模式切換，以及能否關閉。
- 【推論】此指示器通常只反映系統層級的輸入來源與 Caps Lock 狀態，不會讀取 IMK 內部的自訂模式；但這是一般推斷，需在 Sonoma 與 Sequoia 實機確認。

## 對 te.ime 的建議

| 項目 | 建議做法 | 理由 | 需實機確認 |
| --- | --- | --- | --- |
| 單按 Shift 偵測 | 只依 flagsChanged 的按下與放開配對判斷，中間若有任何鍵盤或滑鼠事件即視為組合，不切換 | vChewing 與 ibus-cangjie 皆採此思路（搜尋摘要，vChewing README 已驗證） | Shift+點擊、Shift+觸控板捲動、Command+Shift+某鍵被系統攔截時的實際行為 |
| 時間門檻 | 先不設固定毫秒數，以「中間無其他事件」為主要條件；如需門檻，以實測值為準 | 本次查到的來源沒有明確毫秒數 | 按住 Shift 數秒後放開是否誤觸發 |
| Caps Lock 與 Shift 切換 | 參考 vChewing 的做法：Caps Lock 開啟時停用 Shift 切換（第三方鏡像，需確認） | 單一來源，未經官方文件確認 | Caps Lock 開啟時 Shift 的行為，以及 Caps Lock 是否會切換 ABC |
| 字元判斷 | 以 charactersIgnoringModifiers 為主，keyCode 為輔 | Apple 論壇建議；ISO 上 ` 與 § keyCode 有互換紀錄 | ISO、JIS、ANSI 實機上 ` 與 § 的字元與 keyCode |
| 數字鍵盤 | 以 keyCode（kVK_ANSI_Keypad*）區分，不單靠 numericPad 旗標 | 方向鍵也會設定 numericPad（推論） | 注音模式按數字鍵盤的輸出行為，與 Apple 內建注音比較 |
| 全形標點快捷鍵 | 避免 Control 系列，改採與 Apple 內建一致的 Option-Shift 系列（例如半形用 Option-Shift-H），或另行評估 | Apple 內建注音未用 Control 作全形標點入口（已驗證） | Ctrl+符號在 macOS 上是否被系統或終端機攔截 |
| 華碩 Ctrl+符號 | 以 Option 系列取代，並在設定中說明與系統快捷鍵的關係 | 同上 | 同上 |
| 模式指示 | 先在選單列用單一圖示，內部模式以游標旁提示或候選窗標示；若要系統層級圖示，評估兩個 input mode | 未有 McBopomofo／vChewing 的確切做法 | 選單列圖示是否隨模式更新；Sonoma 游標指示器是否反映內部模式 |
| ABC 與純英文模式 | 在說明文件中說明兩者差異，建議使用者以 te.ime 內部切換為主，ABC 作為備用 | 本次未查到官方建議（推論） | 使用者移除 ABC 後的行為；Caps Lock 切換 ABC 的實際預設值 |
| 鍵盤硬體支援範圍 | 先以 ANSI 為主要目標，ISO、JIS 另列測試項目 | 台灣 Mac 鍵盤規格未查到 | 台灣販售的 Mac 鍵盤是哪一種配置 |

## 尚待確認（需實機）

1. 台灣販售的 Mac 鍵盤是 ANSI、ISO 或 JIS，且是否印注音字樣。
2. 在 ISO 與 JIS 硬體上，指定 US 配置後，` 與 § 的 charactersIgnoringModifiers 與 keyCode 實際回傳值。
3. 注音模式下按數字鍵盤，Apple 內建、McBopomofo、vChewing 的輸出結果。
4. 方向鍵、Home、End、PageUp、PageDown 是否設定 numericPad 旗標。
5. Shift 單按切換的時間門檻，以及 Shift+點擊、Shift+觸控板捲動、Command+Shift 組合的誤觸發情況。
6. Caps Lock 開啟時，Shift 切換與 Caps Lock 本身的行為；Caps Lock 是否會切換 ABC（Sonoma、Sequoia、macOS 26 各版本的預設值）。
7. Control+Space、Control+Option+Space、Globe 鍵的預設值，以及輸入法能否攔截這些鍵。
8. Command+Shift+3/4/5、Control+數字、Control+方向鍵是否會送到 IMK 輸入法。
9. 組字中按 Option、Command、Control 組合時，McBopomofo、vChewing、Squirrel、Apple 內建的處理方式。
10. IMK recognizedEvents 是否能加入滑鼠事件；flagsChanged 在 NSMenu、對話框、Secure Input 下是否收得到。
11. 選單列模式圖示能否隨 IMK 內部模式切換更新；vChewing 的游標旁提示做法。
12. macOS 14 Sonoma 以後的游標旁指示器是否反映 IMK 內部模式，以及能否關閉。
13. vChewing、McBopomofo 的 Shift 切換原始碼位置與時間門檻（建議直接閱讀原始碼，本次取得失敗）。
14. Apple 內建注音的 Shift、Caps Lock、全形標點實際行為（Apple 支援表未列出）。
15. 移除 ABC 輸入來源後的系統行為，以及 te.ime 純英文模式與 ABC 並存時的使用者體驗。

## 參考來源

1. Apple 支援：注音輸入法的鍵盤快捷鍵（繁體中文）。<https://support.apple.com/en-lb/guide/chinese-input-method/keyboard-shortcuts-for-traditional-chinese-cimkeyt36646/104/mac/12.0> （存取日 2026-12-03；抓取，已讀全文表格）
2. Apple 支援：變更輸入來源設定（Mac 說明）。<https://support.apple.com/guide/mac-help/mchl84525d76> （存取日 2026-12-03；搜尋摘要，未讀全文）
3. vChewing-macOS 專案 README。<https://github.com/vChewing/vChewing-macOS> （存取日 2026-12-03；抓取，中文 README 節錄）
4. McBopomofo（小麥注音）專案 README。<https://github.com/openvanilla/McBopomofo> （存取日 2026-12-03；抓取，僅取得系統需求與建置資訊）
5. Squirrel（鼠鬚管）專案 README。<https://github.com/rime/squirrel> （存取日 2026-12-03；抓取，僅取得方案選單快捷鍵）
6. vChewing-macOS 第三方鏡像 commit（Caps Lock 與 Shift 切換）。<https://testgitea.trustie.net/floraachy/vChewing-macOS/commit/cbdc68e1802748c8d5f5d3cf56afa2924af4ca3c> （存取日 2026-12-03；搜尋摘要）
7. ibus-cangjie merge request 115（Shift 切換）。<https://gitlab.freedesktop.org/cangjie/ibus-cangjie/-/merge_requests/115> （存取日 2026-12-03；搜尋摘要）
8. Red Hat Bugzilla 169122（預設 Shift 熱鍵易誤觸發）。<https://bugzilla.redhat.com/show_bug.cgi?id=169122> （存取日 2026-12-03；搜尋摘要）
9. libchewing issue 619（Shift 切換中英功能需求）。<https://codeberg.org/chewing/libchewing/issues/619> （存取日 2026-12-03；搜尋摘要）
10. QEMU keycodemapdb 修正紀錄（macOS ISO keycode 互換）。<https://qemu.googlesource.com/keycodemapdb/+/0c3623cfd9ecbcfe60bb8584a0e4c10bd48a4378> （存取日 2026-12-03；搜尋摘要）
11. WebKit Bugzilla 244202（ISO ` 與 § 問題）。<https://bugs.webkit.org/show_bug.cgi?id=244202> （存取日 2026-12-03；搜尋摘要）
12. Blender issue 109630（Grave 鍵在 macOS 上的問題）。<https://projects.blender.org/blender/blender/issues/109630> （存取日 2026-12-03；搜尋摘要）
13. Apple Developer Forums 729242（key equivalent 與 charactersIgnoringModifiers）。<https://developer.apple.com/forums/thread/729242> （存取日 2026-12-03；搜尋摘要）
14. Apple 社群：Caps Lock 切換輸入來源（Sonoma 相關貼文）。<https://discussions.apple.com/thread/255672750> （存取日 2026-12-03；搜尋摘要，個別案例）
15. Apple Developer 文件 NSEvent.ModifierFlags.numericPad。<https://developer.apple.com/documentation/appkit/nseventmodifierflags/numericpad> （存取日 2026-12-03；抓取失敗，回 404）
16. Apple Developer 文件 IMKInputController.overrideKeyboard(withKeyboardNamed:)。<https://developer.apple.com/documentation/inputmethodkit/imkinputcontroller/overridekeyboard(withkeyboardnamed:)> （存取日 2026-12-03；抓取失敗，回 404）
17. vChewing ShiftKeyHandling.swift（嘗試讀取原始碼）。<https://github.com/vChewing/vChewing-macOS/blob/main/Sources/Dependencies/Shared/IME/Shared%20Sources/Shared/ShiftKeyHandling.swift> （存取日 2026-12-03；抓取失敗，回 404，路徑未確認）
18. Apple 支援：Globe 鍵設定。<https://support.apple.com/guide/mac-help/change-the-globe-key-setting-mh15207/mac> （存取日 2026-12-03；抓取，內容不含 Globe 設定，未取得有效資訊）
