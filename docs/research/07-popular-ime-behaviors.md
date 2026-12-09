# te.ime 研究報告：熱門輸入法行為對照

- 研究範圍：微軟注音、自然輸入法（僅搜尋摘要）、Apple 內建注音（僅官方文件）、McBopomofo（macOS 與 fcitx5 兩版）、vChewing（macOS）、Squirrel 與 librime（Rime）、libchewing、ibus-chewing、fcitx5-chewing、Fcitx5 全域設定
- 研究日期：2026-12-03（存取日皆為 2026-12-03）
- 研究性質：僅研究，未撰寫程式碼；原始碼只做淺層複製與閱讀，未建置、未執行任何 repo 內的程式或腳本

## 摘要

1. D1（小鍵盤在中文模式輸出數字）一致。讀過的開源實作都讓小鍵盤輸出數字，沒有見到把小鍵盤當注音鍵的做法。差異在「組字中按小鍵盤」：libchewing 與 ibus-chewing 會插入組字區，McBopomofo macOS 直接送出數字並清除組字，vChewing 預設先清空狀態再送出半形數字。
2. D2（中英模式全域）有差異。熱門實作的預設多為「每個輸入上下文或每個 app 各自」：Fcitx5 的 ShareInputState 預設為 No；ibus-chewing 每個 engine 實例各自建立 chewing context；vChewing 預設依 client bundle ID 分開，要開啟選項才會全域共用。te.ime 的全域設計不是慣例預設，需要在文件中說明為刻意選擇並提供設定。
3. D3（CapsLock）有兩派，且與 te.ime 的決定不完全一致。一派把 CapsLock 本身當中英切換鍵（libchewing、ibus-chewing 預設、Rime 預設設定）；另一派在 CapsLock 亮燈時直接輸出英文、模式不變（vChewing、McBopomofo macOS）。特別要注意：vChewing 與 McBopomofo macOS 在 CapsLock 亮燈且未按 Shift 時輸出「小寫」，te.ime 的決定是「大寫」，這是主要差異。
4. D4（單按 Shift 切換）大致一致，但細節各家不同。vChewing（預設開，200 ms）、Rime（500 ms）、Fcitx5（Shift_L 預設為 alt trigger，250 ms）都有單擊 Shift；ibus-chewing 為選項且預設關閉。Rime 可以用 inline_ascii 保留組字、用 commit_text 送出組字；ibus-chewing 只清除未完成的注音。Ctrl、Alt、Cmd 同按的排除規則各家不一：ibus-chewing 排除 Ctrl 與 Alt、不排除 Super；vChewing 與 Rime 沒有明確的排除邏輯。
5. D5（組合鍵交給應用程式）大致一致。fcitx5-chewing、ibus-chewing、vChewing、Rime 與 McBopomofo（fcitx5）的 Alt／Super 組合都是放行給應用程式。但 Ctrl＋符號在 McBopomofo 與 Windows（D7）被拿來輸入全形符號，Ctrl＋數字在 libchewing 被拿來加詞，te.ime 需要先定義 D5 與 D7 的優先順序。
6. D6（組字區顯示原始按鍵）有差異。讀過的開源實作都沒有「顯示原始按鍵加讀音提示」的做法；libchewing 系列把注音符號放在獨立的注音區，組字區則顯示轉換後的文字。te.ime 的 D6 是仿照華碩的設計，屬於刻意偏離主流，需要在文件說明。
7. D7（全形標點）在 Windows 一致。微軟官方文件寫明 Ctrl＋符號輸入全形符號，Backquote＋符號在中文模式也可輸入全形，Shift＋Space 切換全半形。macOS 的部分無法驗證：Apple 官方頁面未說明符號鍵規則，因此「照 Apple 內建注音」的實際按鍵仍需實機確認。McBopomofo 與 vChewing 的預設都是全形標點。
8. 未查到的項目：微軟注音與 Apple 內建注音的數字鍵盤、CapsLock 與 Shift 單擊細節（官方文件未載）；自然輸入法只有第三方搜尋摘要；華碩智慧輸入法不在本次研究範圍內。所有「已驗證，原始碼」的結論都是「讀過程式碼」，並非實機測試，實際按鍵結果仍需驗證。

## 決定對照

| 決定 | 熱門輸入法的主流做法 | 是否一致 | 需注意 |
| --- | --- | --- | --- |
| D1 小鍵盤在中文模式輸出數字 | libchewing、ibus-chewing、McBopomofo（兩版）、vChewing、Rime 都讓小鍵盤輸出數字；沒有見到把小鍵盤當注音鍵的實作 | 一致 | 組字中按小鍵盤的處理各家不同：插入組字（libchewing、ibus-chewing）、清除組字後送出（McBopomofo macOS）、先清空狀態再送出（vChewing）。te.ime 需要定義 |
| D2 中英模式全域 | 預設多為每個輸入上下文或每個 app 各自。Fcitx5 ShareInputState 預設 No；ibus-chewing 每個 engine 一個 context；vChewing 預設依 bundle ID 分開，可選擇全域共用 | 有差異 | 全域不是慣例預設。若採全域，需提供設定並說明理由 |
| D3 CapsLock 亮燈時輸入英文、模式不變 | 有兩派：CapsLock 本身切換中英（libchewing、ibus-chewing 預設、Rime 預設設定）；或亮燈時輸出英文且不切模式（vChewing、McBopomofo macOS）。McBopomofo（fcitx5）預設亮燈時停用中文，另有選項允許中文 | 部分一致 | 主流的 macOS 實作在未按 Shift 時輸出小寫，te.ime 定為大寫，需確認。Shift 單擊在亮燈時仍可用的是 vChewing 與 Rime；ibus-chewing 預設關閉 Shift 單擊，因此不適用 |
| D4 單按 Shift 切換中英，組字保留，Ctrl／Alt／Cmd 同按不算 | vChewing（預設開，200 ms）、Rime（500 ms）、Fcitx5（Shift_L 預設 alt trigger，250 ms）有單擊 Shift；ibus-chewing 為選項、預設關 | 大致一致 | 組字保留或送出各家不同（Rime 可選 inline_ascii 或 commit_text）。排除規則不同：ibus-chewing 排除 Ctrl 與 Alt、不排除 Super；vChewing 與 Rime 沒有完整排除。te.ime 的規則比多數實作嚴格 |
| D5 組字中按 Ctrl／Cmd／Alt 組合鍵，組字保留、交給應用程式 | fcitx5-chewing、ibus-chewing、vChewing、Rime 與 McBopomofo（fcitx5）的 Alt／Super 都放行給應用程式 | 大致一致 | Ctrl＋符號（McBopomofo、Windows D7）與 Ctrl＋數字（libchewing 加詞）會被輸入法攔截。組字在應用程式收到組合鍵後是否保留，未逐一實機確認 |
| D6 組字區顯示原始按鍵（如 5k），讀音另外顯示 | 讀過的開源實作都顯示轉換後的文字，注音符號在獨立區域（libchewing 系列）；未見顯示原始按鍵的做法 | 有差異 | 與華碩的顯示方式不同，屬於刻意偏離主流，需在文件說明理由 |
| D7 全形標點（Windows 用 Ctrl＋符號；macOS 照 Apple 內建注音） | Windows：微軟文件寫明 Ctrl＋符號輸入全形。macOS：McBopomofo、vChewing 預設全形標點；Apple 官方頁面未說明符號鍵 | Windows 一致；macOS 未查到 | 需實機比對 Apple 內建注音的符號鍵。Ctrl＋符號與 D5 衝突，需定義優先順序。libchewing 與 fcitx5-chewing 的 easy symbol 預設關閉，ibus-chewing 預設開啟 |

## 逐題比較

可信度標示說明：【已驗證，原始碼】表示讀到實際程式碼；【已驗證，文件】表示讀到官方文件的抓取內容（經 WebFetch 摘要擷取，未逐字核對原文）；【已驗證，社群】本次未使用；【搜尋摘要】只看到搜尋結果摘要；【推論】由程式碼推得、未實機驗證；【未查到】本次資料來源沒有答案。

原始碼路徑以各 repo 根目錄起算，vChewing 路徑以 `Packages/vChewing_OSNeutral_LibVanguard/Sources/` 為前綴時會簡寫為 `…/`。

### 1. 數字鍵盤

| 輸入法 | 行為 | 證據 | 可信度 |
| --- | --- | --- | --- |
| libchewing（函式庫） | NumLock 開啟時，小鍵盤數字在組字為空時直接送出；組字中則插入組字區 | libchewing src/editor/mod.rs:1490-1499；src/input/keymap.rs:55-71 | 【已驗證，原始碼】 |
| ibus-chewing | 組字為空且為英文子模式或非全形時，小鍵盤交給應用程式；其餘情況暫時切到英文模式後輸出數字 | ibus-chewing src/ibus-chewing-preedit.c:303-335 | 【已驗證，原始碼】 |
| fcitx5-chewing | 小鍵盤鍵不屬於 isSimple 範圍，chewing 不處理，交給應用程式；數字由應用程式輸出 | fcitx5-chewing src/eim.cpp:479, 549-552；fcitx/fcitx5 src/lib/fcitx-utils/key.cpp:456-458 | 【已驗證，原始碼】（應用程式端輸出為【推論】） |
| McBopomofo（macOS） | 小鍵盤可印字元時，清除組字並直接送出數字；若開啟「用小鍵盤選字」則不攔截 | McBopomofo Source/KeyHandler.mm:407-417；Source/KeyHandlerInput.swift:122-124 | 【已驗證，原始碼】（組字如何處理需實機確認） |
| McBopomofo（fcitx5，fcitx5-mcbopomofo） | 小鍵盤映射為 ASCII 數字並標記 isFromNumberPad，走 `_NumPad_` 路徑輸出數字 | fcitx5-mcbopomofo src/McBopomofo.cpp:160-190；src/KeyHandler.cpp:489, 557-563 | 【已驗證，原始碼】 |
| vChewing | 預設 NumPadCharInputBehavior 為 0：先切到空狀態，再送出半形數字；1 為全形；2 至 5 以 `_NumPad_` 叫出候選 | vChewing `…/InputHandler_HandleStates.swift:2113-2143`；`…/Shared/UserDef/UserDef.swift:793` | 【已驗證，原始碼】（先切空狀態是否丟失組字需確認） |
| Rime（librime／Squirrel） | ascii_composer 只在 inline_keypad 開啟時攔截小鍵盤（預設關閉）；其餘未綁定，交給應用程式 | librime src/rime/gear/ascii_composer.cc:201-205；rime/squirrel sources/MacOSKeyCodes.swift:146-160 | 【推論】 |
| 微軟注音 | 官方說明未提及小鍵盤 | support.microsoft.com 抓取摘要 | 【未查到】 |
| Apple 內建注音 | 官方頁面未提及小鍵盤 | support.apple.com 注音頁抓取摘要 | 【未查到】 |
| 自然輸入法 | 搜尋摘要中沒有相關資料 | 搜尋摘要 | 【未查到】 |

### 2. 中英模式的範圍（全域、每個 app、每個視窗）

| 輸入法 | 行為 | 證據 | 可信度 |
| --- | --- | --- | --- |
| libchewing（函式庫） | 中英狀態存在 context 的 options 中，範圍由前端決定 | libchewing src/editor/mod.rs:980-988 | 【已驗證，原始碼】 |
| ibus-chewing | 每個 IBusEngine 建立一個 chewing_new()，中英狀態屬於該 context，即每個輸入上下文；預設 default-use-english-mode 為 FALSE，可設定 | ibus-chewing src/ibus-chewing-preedit.c:31；src/ibus-chewing-engine.c:383, 751-753 | 【已驗證，原始碼】 |
| fcitx5-chewing | 單一 ChewingEngine 持有一個 chewing context；切換輸入上下文時會 reset。IM 啟用狀態屬於每個 InputContext；Fcitx5 預設 ActiveByDefault 未開啟 | fcitx5-chewing src/eim.cpp:305, 344-375；fcitx/fcitx5 src/lib/fcitx/globalconfig.cpp:192-193 | 【已驗證，原始碼】 |
| Fcitx5 全域設定（ShareInputState） | 預設 No（Android 除外）；可選 All（所有輸入上下文共用）、Program（同一程式共用）、No | fcitx/fcitx5 src/lib/fcitx/globalconfig.cpp:36-37, 199-202；src/lib/fcitx/inputcontextmanager.cpp:214-245 | 【已驗證，原始碼】 |
| McBopomofo（fcitx5） | 中英狀態即 fcitx5 IM 啟用狀態，範圍依 ShareInputState | 同上 | 【推論】（未讀 fcitx5-mcbopomofo 的狀態儲存） |
| McBopomofo（macOS） | 未查到 | — | 【未查到】 |
| vChewing | 預設依 client bundle identifier 分開（每個 app 一份）；設定 ShareAlphanumericalModeStatusAcrossClients 為真時全域共用，預設為假 | vChewing `…/Session/SessionProtocol.swift:102-124`；`…/Session/InputSession.swift:53-55`；`…/Shared/UserDef/UserDef.swift:805` | 【已驗證，原始碼】 |
| Rime（librime） | ascii_mode 是 Context 的 option，範圍取決於前端的 session；Squirrel 與 ibus-rime 通常每個輸入上下文一個 session | librime src/rime/gear/ascii_composer.cc:393-410 | 【推論】 |
| 微軟注音 | 未查到 | — | 【未查到】 |
| Apple 內建注音 | 未查到（官方頁面未描述範圍） | — | 【未查到】 |
| 自然輸入法 | 未查到 | — | 【未查到】 |

### 3. CapsLock（中文模式下的行為）

| 輸入法 | 行為 | 證據 | 可信度 |
| --- | --- | --- | --- |
| libchewing（函式庫） | CapsLock 鍵呼叫 switch_language_mode，在中文與英文之間切換，與字母大小寫無關 | libchewing src/editor/mod.rs:1382-1385, 980-988 | 【已驗證，原始碼】 |
| ibus-chewing（預設） | 預設 chi-eng-mode-toggle 為 caps_lock，CapsLock 切換中英；中文模式不受 CapsLock 大小寫影響；英文模式的大小寫依 default-english-case；可改為 disable、shift、shift_l、shift_r（此時 CapsLock 不切換） | ibus-chewing src/ibus-chewing-preedit.c:200-238, 337-356；src/setup/org.freedesktop.IBus.Chewing.gschema.xml:117-129 | 【已驗證，原始碼】 |
| fcitx5-chewing | chewing 不處理 Caps_Lock 鍵（不屬於 isSimple）；大小寫依系統與 fcitx 傳入的按鍵決定 | fcitx5-chewing src/eim.cpp:479, 549-552；fcitx/fcitx5 src/lib/fcitx-utils/key.cpp:456-458 | 【推論】 |
| fcitx5-mcbopomofo | CapsLock 亮燈時（預設）重設狀態，字母直接以英文送出，模式不變。選項 capsLockAllowChineseInput 預設為 false，說明寫明「像 MS IME 一樣」；開啟後允許中文，並反轉字母大小寫 | fcitx5-mcbopomofo src/McBopomofo.cpp:65-86, 784-791；src/McBopomofo.h:162-165 | 【已驗證，原始碼】 |
| McBopomofo（macOS） | CapsLock 亮燈時清除組字，英文字母以小寫送出（按 Shift 則交給系統），模式不變 | McBopomofo Source/KeyHandler.mm:384-403；Source/KeyHandlerInput.swift:118-119 | 【已驗證，原始碼】（清除組字是否先送出需實機確認） |
| vChewing | 預設 BypassNonAppleCapsLockHandling 為 false：CapsLock 亮燈時字母以小寫送出（Shift＋字母交給系統），模式不變；CapsLock 熄滅時若在英數模式會切回中文（ShiftEisuToggleOffTogetherWithCapsLock 預設 true）；Shift 單擊仍可作用 | vChewing `…/InputHandler/InputHandler_HandleStates.swift:1941-1964`；`…/Session/InputSession_HandleEvent.swift:30, 40, 45-49`；`…/Shared/UserDef/UserDef.swift:788-789` | 【已驗證，原始碼】 |
| Rime（prelude 預設：good_old_caps_lock: true，Caps_Lock: clear） | CapsLock 開啟即切為英文模式，關閉則切回中文；字母大小寫交給系統 | rime-prelude default.yaml:66-74；librime src/rime/gear/ascii_composer.cc:281-306 | 【已驗證，原始碼】 |
| Rime（librime 的 minimal 預設） | 無 Caps_Lock 綁定，CapsLock 不切換模式；good_old_caps_lock 關閉時亮燈字母大小寫反轉 | librime data/minimal/default.yaml:137-142；src/rime/gear/ascii_composer.cc:309-318 | 【已驗證，原始碼】 |
| 微軟注音 | 官方文件未提及 CapsLock | support.microsoft.com 抓取摘要 | 【未查到】 |
| Apple 內建注音 | 官方文件說明可在「鍵盤 > 文字輸入」設定「使用大寫鎖定鍵來切換」，此為可選項；預設狀態與亮燈時的字母行為未載明 | support.apple.com 切換頁抓取摘要 | 【已驗證，文件】（部分；預設關閉為【推論】） |
| 自然輸入法 | 第三方文章指出安裝時預設以 Caps Lock 切換中英，使用者可改為 Shift | <https://koc.com.tw/archives/399323>（搜尋摘要） | 【搜尋摘要】 |

### 4. 單按 Shift 切換（判定方式與組字處理）

| 輸入法 | 行為 | 證據 | 可信度 |
| --- | --- | --- | --- |
| libchewing（函式庫） | 未見單擊 Shift 切換的邏輯，只有 Shift＋方向鍵等組合 | libchewing src/editor/mod.rs:1447-1464 | 【已驗證，原始碼】 |
| ibus-chewing | 為選項（shift、shift_l、shift_r），預設不啟用。判定：Shift 釋放、上一個按鍵是 Shift（中間沒有其他鍵）、按住 200 ms 以內；filter_modifiers 排除 Ctrl 與 Alt。未見處理滑鼠點擊。Chinese 切到 English 時會清除未完成的注音，已轉換文字未見清除 | ibus-chewing src/ibus-chewing-preedit.c:358-390；src/ibus-chewing-preedit-private.h:44-60；src/ibus-chewing-preedit.c:180-186 | 【已驗證，原始碼】（滑鼠點擊未確認） |
| Fcitx5 全域（fcitx5-chewing、fcitx5-mcbopomofo 共用） | 預設 AltTriggerKeys 為 Shift_L（Temporarily Toggle Input Method）。判定：只有 Shift 釋放、且 Shift 是最後按下的修飾鍵、距按下在 ModifierOnlyKeyTimeout（預設 250 ms）以內。動作是切換 IM 啟用狀態（英文即 IM 停用） | fcitx/fcitx5 src/lib/fcitx/globalconfig.cpp:87-100, 177-182, 468-476；src/lib/fcitx/instance.cpp:839-870, 2266-2276, 2338-2345 | 【已驗證，原始碼】（組字是否保留為【推論】；fcitx5-chewing 的 deactivate 若走 reset 路徑會清除組字，src/eim.cpp:377-384） |
| Rime（rime-prelude） | Shift_L 為 inline_ascii（組字轉為行內英文，保留）；Shift_R 為 commit_text（送出組字）。500 ms 內只按 Shift，其他鍵會立即取消；Ctrl、Alt、Super 也可綁定為單擊切換（預設 noop）。同按 Ctrl 等修飾鍵的排除不完整：只武裝最先按下的修飾鍵 | librime src/rime/gear/ascii_composer.cc:130-187, 393-410；rime-prelude default.yaml:66-74；librime data/minimal/default.yaml:137-142 | 【已驗證，原始碼】 |
| vChewing | 預設 L 與 R Shift 都啟用。判定：Shift 按下後釋放、按住 200 ms 以內、中間任何 keyDown 會取消、觸發後 50 ms 冷卻。ShiftKeyUpChecker 只追蹤 Shift 狀態，未檢查 Ctrl、Option、Command 是否同按。切換的是半形英數模式，預設顯示通知。切換時呼叫 resetInputHandler()，組字是否送出或清除需確認 | vChewing `…/ModifierKeyHitChecker/Sources/ModifierKeyHitChecker/ShiftKeyUpChecker.swift:31-120`；`…/Session/InputSession_HandleEvent.swift:30-37`；`…/Session/SessionProtocol.swift:112-124`；`…/Shared/UserDef/UserDef.swift:790-791` | 【已驗證，原始碼】（組字處理為待確認） |
| McBopomofo（macOS） | 沒有單擊 Shift 切換。Shift＋大寫字母可切換到指定輸入來源，預設關閉，預設來源為 com.apple.keylayout.ABC | McBopomofo Source/KeyHandler.mm:802-805；Source/Preferences.swift:509-512 | 【已驗證，原始碼】 |
| McBopomofo（fcitx5） | 無自身的單擊 Shift 邏輯，依賴 Fcitx5 全域設定 | fcitx5-mcbopomofo src/McBopomofo.cpp（未見 Shift 單擊程式碼） | 【推論】 |
| 微軟注音 | 官方快捷鍵表列出 Shift＝「Switches between English and Chinese mode」；未說明判定細節與組字處理 | support.microsoft.com 抓取摘要 | 【已驗證，文件】（細節未查到） |
| Apple 內建注音 | 官方注音頁說明 Shift＋Delete 可移除最後一次輸入；官方切換頁未說明以 Shift 切換中英 | support.apple.com 注音頁與切換頁抓取摘要 | 【已驗證，文件】（否定句：文件未提及） |
| 自然輸入法 | 第三方文章提到有人改用 Shift 切換；判定與組字細節未查到 | <https://koc.com.tw/archives/399323>（搜尋摘要） | 【搜尋摘要】 |

### 5. 組字中按 Ctrl／Cmd／Alt 組合鍵

| 輸入法 | 行為 | 證據 | 可信度 |
| --- | --- | --- | --- |
| libchewing（函式庫） | Ctrl＋數字用於加詞；其他 Ctrl 組合在組字中的處理交給前端 | libchewing src/editor/mod.rs:1386-1410 | 【已驗證，原始碼】 |
| ibus-chewing | 在 filter_modifiers 階段回傳 IGNORE，交給應用程式；未見清除組字 | ibus-chewing src/ibus-chewing-preedit.c:240-242, 286-287, 305；src/ibus-chewing-preedit-private.h:56-60 | 【已驗證，原始碼】（組字保留為【推論】） |
| fcitx5-chewing | Ctrl＋數字為 CtrlNum；其他帶修飾鍵的按鍵不是 isSimple，直接 return，交給應用程式，組字未被修改 | fcitx5-chewing src/eim.cpp:479, 546-552 | 【已驗證，原始碼】 |
| fcitx5-mcbopomofo | Alt、Super 組合直接 return 交給應用程式；Ctrl＋符號轉為全形標點（_ctrl_punctuation_）；Ctrl＋字母未見處理 | fcitx5-mcbopomofo src/McBopomofo.cpp:779-781, 91-106 | 【已驗證，原始碼】 |
| McBopomofo（macOS） | 組字為空時，Command、Option、小鍵盤與 Control＋字母視為功能鍵並放行；Control＋符號走全形標點。組字中 Command、Option 的處理未逐行確認 | McBopomofo Source/KeyHandler.mm:376-378, 781-783 | 【已驗證，原始碼】（組字中行為【未查到】） |
| vChewing | 多數判斷分支排除 Control、Option、Command 組合，不由輸入法處理；組字是否保留未確認 | vChewing `…/InputHandler/InputHandler_TriageInput.swift:60, 165, 198, 450` | 【推論】（分支條件已驗證，後續行為未驗證） |
| Rime（librime） | ascii_composer 對未綁定的 Ctrl、Alt、Super 組合回傳 kNoop；editor 不把 Ctrl、Alt、Super 組合當成字元。交給應用程式；組字未被清除 | librime src/rime/gear/ascii_composer.cc:196-198；src/rime/gear/editor.cc:58-59 | 【已驗證，原始碼】（組字保留為【推論】） |
| 微軟注音 | 官方文件：Ctrl＋符號輸入全形符號，因此 Ctrl 組合會被輸入法攔截 | support.microsoft.com 抓取摘要 | 【已驗證，文件】（與 D5 衝突） |
| Apple 內建注音 | 未查到 | — | 【未查到】 |
| 自然輸入法 | 未查到 | — | 【未查到】 |

### 6. 注音未完成時的組字區顯示

| 輸入法 | 行為 | 證據 | 可信度 |
| --- | --- | --- | --- |
| libchewing（函式庫） | 組字區顯示已轉換的中文；未完成的注音由 chewing_bopomofo_String 另外取得，不顯示原始按鍵 | ibus-chewing src/ibus-chewing-preedit.c:50-51（注音）、75（組字區） | 【已驗證，原始碼】 |
| ibus-chewing | 同 libchewing：注音區顯示注音符號，組字區顯示中文 | ibus-chewing src/ibus-chewing-preedit.c:50-51, 75 | 【已驗證，原始碼】 |
| fcitx5-chewing | 未逐行讀取顯示層程式碼 | — | 【未查到】 |
| McBopomofo（macOS 與 fcitx5） | 未讀取顯示層程式碼 | — | 【未查到】 |
| vChewing | 未讀取顯示層程式碼 | — | 【未查到】 |
| Rime（librime） | preedit 顯示的是 ctx 的輸入字串；注音顯示取決於 schema 設定 | librime src/rime/gear/ascii_composer.cc（EnterInlineAsciiWithChar 函式，ctx->set_input） | 【推論】 |
| 微軟注音 | 官方文件未描述注音未完成時的顯示 | support.microsoft.com 抓取摘要 | 【未查到】 |
| Apple 內建注音 | 官方頁面的「56j4vm,6」是注音鍵碼的示例，未描述組字區顯示格式 | support.apple.com 注音頁抓取摘要 | 【未查到】 |
| 自然輸入法 | 未查到 | — | 【未查到】 |

整體結論：本次讀過的開源實作中，沒有任何一個會在組字區顯示原始按鍵加讀音提示的做法，因此無法證明「熱門輸入法都不這樣做」，只能說讀到的程式碼與文件中沒有此做法。閉源輸入法（微軟注音、自然輸入法）無法由原始碼確認。

### 7. 全形標點

| 輸入法 | 行為 | 證據 | 可信度 |
| --- | --- | --- | --- |
| libchewing（函式庫） | Shift＋符號為全形符號，需 easy_symbol_input 開啟（預設關閉）；中文模式下的 ` 鍵進入符號表。**2026-12-09 更正**：easy symbol 是 Shift＋字母的縮寫；注音沒有吃掉的符號鍵在中文模式預設就查 `SPECIAL_SYMBOLS`（`src/conversion/symbol.rs`）並放進組字區，不需要開設定（[ADR-0020](../adr/0020-chinese-punctuation.md)） | libchewing src/editor/mod.rs:103, 1505-1506, 1534-1537 | 【已驗證，原始碼】 |
| ibus-chewing | easy-symbol-input 預設為 true，Shift＋符號輸入全形符號；Shift＋Space 切換全形半形（enable-fullwidth-toggle-key） | ibus-chewing src/setup/org.freedesktop.IBus.Chewing.gschema.xml:81-99；USER-GUIDE 第 46-48 行 | 【已驗證，原始碼】 |
| fcitx5-chewing | EasySymbolInput 預設為 false；Shift＋按鍵不屬於 isSimple，chewing 不處理 | fcitx5-chewing src/eim.h:173-174；src/eim.cpp:479-482 | 【已驗證，原始碼】（應用程式收到的字元為【推論】） |
| McBopomofo（macOS） | 符號鍵走 `_punctuation_`（全形），除非 halfWidthPunctuationEnabled 為真（預設 false）；Control＋符號走 `_ctrl_punctuation_` | McBopomofo Source/KeyHandler.mm:781-787；Source/Preferences.swift:330 | 【已驗證，原始碼】（實際字元對照表在資料檔中，未讀取；2026-12-09 已讀 `BPMFPunctuations.txt`，標準鍵盤的對照見 ADR-0020） |
| McBopomofo（fcitx5） | Ctrl＋(,./!;'\) 轉為 Ctrl 標點；HalfWidthPunctuationEnable 預設 false | fcitx5-mcbopomofo src/McBopomofo.cpp:91-106；src/McBopomofo.h:210-212 | 【已驗證，原始碼】 |
| vChewing | 半形標點設定預設為 false，即預設全形標點 | vChewing `…/Shared/UserDef/UserDef.swift:762` | 【已驗證，原始碼】（實際按鍵對應未讀取） |
| Rime（librime） | punctuator 具有 full_shape 對照表（例如逗號對應全形逗號）；預設啟用哪一表未查到 | librime data/minimal/default.yaml:28-31；rime-prelude default.yaml:35-37 | 【已驗證，原始碼】（預設狀態【未查到】） |
| 微軟注音 | Ctrl＋符號輸入全形符號（例：Ctrl＋逗號）；Ctrl＋Shift＋符號也可（例：Ctrl＋Shift＋?）；Backquote＋符號在中文模式輸入全形；Shift＋Space 切換全形半形 | support.microsoft.com 抓取摘要 | 【已驗證，文件】 |
| Apple 內建注音 | 官方頁面未說明符號鍵規則，連結到另一篇「在 Mac 上輸入中文標點符號和特殊字元」，本次未取得 | support.apple.com 注音頁抓取摘要 | 【未查到】 |
| 自然輸入法 | 未查到 | — | 【未查到】 |

## 尚待確認

1. Apple 內建注音的數字鍵盤、CapsLock、符號鍵與 Ctrl／Cmd 組合鍵的實際行為。需要在 macOS 實機測試，或找到 Apple 的技術文件。
2. 微軟注音的 CapsLock、數字鍵盤與 Shift 單擊判定與組字處理。官方文件沒有載明，需要實機測試。
3. 自然輸入法的整體行為。目前只有第三方文章的搜尋摘要，需要官方文件或實機測試。
4. vChewing 與 McBopomofo（macOS）在切換模式或 CapsLock 狀態變化時，組字是送出還是被丟棄（resetInputHandler、switchState(State.ofEmpty()) 的語意）。
5. fcitx5-chewing 在 Shift_L 單擊切換 IM 時，deactivate 路徑是否會清除組字（src/eim.cpp:377-384 的 reset 分支）。
6. Rime 在 Shift 單擊（inline_ascii）與 CapsLock 切換時，組字的實際效果。建議參考 rime/home wiki 或實機測試。
7. Rime 在中文模式下，小鍵盤數字最終由應用程式輸出的結果。
8. libchewing 在 CapsLock 切換模式時，組字區是否被清除（需讀完 editor 的狀態切換流程）。
9. 單按 Shift 時若有滑鼠點擊，ibus-chewing 與 vChewing 的處理方式未確認。
10. 是否有熱門輸入法在組字區顯示原始按鍵（如 5k）加讀音提示。閉源輸入法無法由原始碼確認。
11. 華碩智慧輸入法的實際行為。本次不在研究範圍內，但它是 te.ime 的基準，建議另案研究。
12. Ctrl＋符號同時屬於 D5（交給應用程式）與 D7（全形標點）時的優先順序，需要 te.ime 內部決定。
13. libchewing 在組字中按 Ctrl 組合鍵的完整處理。本次只讀到 Entering 狀態的部分分支。
14. 微軟注音的 Ctrl＋符號在組字中是否會先送出組字，官方文件未載明。
15. fcitx5-chewing 的 fcitx5 倉庫路徑與 te.ime 研究清單不同：清單寫的是 chewing/fcitx5-chewing，實際可用的是 fcitx/fcitx5-chewing，本報告採用後者（commit 60096e8）。

## 參考來源

1. 原始碼：openvanilla/McBopomofo（macOS），commit b948757。主要檔案：Source/KeyHandler.mm、Source/KeyHandlerInput.swift、Source/Preferences.swift、Source/InputMethodController.swift。
2. 原始碼：openvanilla/fcitx5-mcbopomofo，commit aa6cee5。主要檔案：src/McBopomofo.cpp、src/McBopomofo.h、src/KeyHandler.cpp。
3. 原始碼：vChewing/vChewing-macOS，commit 0d0b283。主要檔案：Packages/vChewing_ModifierKeyHitChecker/Sources/ModifierKeyHitChecker/ShiftKeyUpChecker.swift；Packages/vChewing_OSNeutral_LibVanguard/Sources/LibVanguard/InputHandler/InputHandler_HandleStates.swift、InputHandler_TriageInput.swift；Packages/vChewing_OSNeutral_LibVanguard/Sources/LibVanguard/Session/InputSession_HandleEvent.swift、SessionProtocol.swift、InputSession.swift；Packages/vChewing_OSNeutral_LibVanguard/Sources/Shared/UserDef/UserDef.swift。
4. 原始碼：chewing/libchewing，commit 3ac468e。主要檔案：src/editor/mod.rs、src/editor/keybind.rs、src/input/keymap.rs。
5. 原始碼：chewing/ibus-chewing，commit 42689dc。主要檔案：src/ibus-chewing-preedit.c、src/ibus-chewing-preedit-private.h、src/ibus-chewing-engine.c、src/setup/org.freedesktop.IBus.Chewing.gschema.xml、USER-GUIDE。
6. 原始碼：fcitx/fcitx5-chewing，commit 60096e8。主要檔案：src/eim.cpp、src/eim.h。
7. 原始碼：fcitx/fcitx5，commit 373a3ad（只查全域設定相關檔案）。主要檔案：src/lib/fcitx/globalconfig.cpp、src/lib/fcitx/inputcontextmanager.cpp、src/lib/fcitx/instance.cpp、src/lib/fcitx-utils/key.cpp。
8. 原始碼：rime/librime，commit 492eec0。主要檔案：src/rime/gear/ascii_composer.cc、src/rime/gear/editor.cc、data/minimal/default.yaml。
9. 原始碼：rime/rime-prelude，commit 082425e。主要檔案：default.yaml。
10. 原始碼：rime/squirrel，commit 5304e30。主要檔案：sources/MacOSKeyCodes.swift。
11. 網頁：Microsoft Traditional Chinese IME（微軟繁體中文輸入法）支援頁，<https://support.microsoft.com/en-us/Windows/Hardware/Input-Devices/microsoft-traditional-chinese-ime>（存取日 2026-12-03；抓取摘要）
12. 網頁：Apple 中文輸入法使用手冊「繁體注音」，<https://support.apple.com/zh-hk/guide/chinese-input-method/zhuyin-traditional-cimzt15531/104/mac/15.0>（存取日 2026-12-03；抓取摘要）
13. 網頁：Apple 中文輸入方式切換說明，<https://support.apple.com/zh-mo/guide/chinese-input-method/switch-to-a-chinese-or-cantonese-input-source-cim119a8d473/104/mac/14.0>（存取日 2026-12-03；抓取摘要）
14. 網頁：自然輸入法相關安裝心得（koc.com.tw），<https://koc.com.tw/archives/399323>（存取日 2026-12-03；搜尋摘要，第三方來源，僅供參考）
