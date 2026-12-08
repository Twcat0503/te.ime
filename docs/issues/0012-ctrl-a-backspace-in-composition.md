# ISSUE-0012: 組字中按 Ctrl+A 再按 Backspace 刪不掉選取的文字

- 狀態：已解決
- 範圍：windows
- 嚴重度：中
- 建立：2026-12-08
- 解決：2026-12-08

## 現象

維護者回報（2026-12-08）：在智慧模式組字或選字時，按 Ctrl+A 全選後再按 Backspace，選取的文字沒有被刪掉。

## 重現／驗證方式

1. 安裝修正後的 `teime.dll`（`frontends/windows/install.ps1`），關掉所有記事本視窗再開，切到 te.ime 的智慧模式。
2. 文件裡先有一些文字，再打 `hello` 或 `su3cl3`（不按 Enter），按**一次** Ctrl+A：組字的虛線消失，整份文件反白。
3. 按 Backspace：整份文件刪掉。
4. 打 `su3cl3` 後按 ↓ 打開候選窗，再按 Ctrl+A、Backspace：同上。
5. 組字中只按 Ctrl 再放開：組字與虛線都保留。

要看 log 時把 `HKCU\Software\te.ime` 的 `LogLevel` 設為 4 以上（[logging.md](../architecture/logging.md)）：第 2 步會出現 `flush units=N`；設為 5 時接著是 `selection moved without a composition`（記事本在沒有組字的狀態下全選）。

## 分析

- 核心照 [ADR-0003](../adr/0003-smart-and-english-modes.md)「組字中的 Ctrl／Alt／Super 組合交給 app、保留組字」：Ctrl+A 交給 app，組字仍在。
- 記事本（RichEdit）收到這個 Ctrl+A 時，自己結束組字（`OnCompositionTerminated`），但**那次 Ctrl+A 不全選**；要再按一次 Ctrl+A 才全選。維護者看到的是「第一次 Ctrl+A 只拿掉虛線」。修正前接著按的 Backspace 只刪一個字，看起來就是刪不掉選取的文字。trace log（2026-12-08 20:20）的順序：Ctrl+A 的 `down`、te.ime 自己的組字更新、兩次沒有選取變動的編輯（app 結束組字）、`selection moved without a composition`；第二次 Ctrl+A 才是全選。
- 第一版修正（監聽選取變更，`ITfTextEditSink`）假設 app 全選後仍保留組字，在記事本沒有作用：組字在選取變動前就被 app 結束了，log 沒有出現 `selection left the composition`。
- 修正前 VS Code、Claude 桌面版、Edge 等在第一次安裝前就開著的 app，一直載入舊的 DLL，在那些 app 測到的都是修正前的行為；判斷要看 log 的 `pid=` 是哪個行程。

## 處理紀錄

- 2026-12-08：第一版：Windows 前端照 Microsoft SampleIME 的做法，在焦點文件的最上層 context 註冊 `ITfTextEditSink`。`OnEndEdit` 在選取變動、且不再是「組字範圍內的空游標」時（app 選了文字，或游標移出組字），把組字照原樣結束（`finish_composition`）。比 SampleIME 多判斷「選取不是空的」，因為空白文件裡 Ctrl+A 選到的範圍剛好等於組字。fmt、clippy（x64、x86）、測試、`build.ps1` **已驗證**。
- 2026-12-08：安裝第一版後，維護者在記事本實測：中文與英文都能刪，但要按兩次 Ctrl+A。trace log 確認是記事本在 Ctrl+A 時自己結束組字並吃掉那次按鍵（見「分析」）；te.ime 每次更新組字後的選取都是組字內的空游標（`empty=Some(true) start=Some(1) end=Some(0)`），監聽本身沒有誤判。
- 2026-12-08：第二版：核心加上 `Engine::set_commit_on_shortcut`（預設關閉），開啟時組字中按 Ctrl／Alt／Super 組合鍵（不含單按修飾鍵）會先照原樣送出組字，再交給 app；Windows 前端開啟，Linux、macOS 不變。golden 測試 `COMMIT_ON_SHORTCUT_CASES`（含候選窗開著、單按 Ctrl、沒有組字時）。選取監聽保留，處理不經按鍵的選取（例如滑鼠拖曳），這部分實機**未驗證**。fmt、clippy（x64、x86）、`cargo test --workspace`、`build.ps1` **已驗證**；重新安裝後維護者在記事本實測：一次 Ctrl+A 就全選、Backspace 刪除，英文與中文、候選窗開著時都正常（**已驗證**）。debug log 顯示 Ctrl+A 時先 `flush`，再由記事本在沒有組字的狀態下全選。
