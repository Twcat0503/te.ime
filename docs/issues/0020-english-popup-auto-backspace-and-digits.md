# ISSUE-0020: 自動跳出英文候選時，Backspace、數字鍵與 Enter 被候選窗接走

- 狀態：處理中
- 範圍：core
- 嚴重度：中
- 建立：2026-12-18
- 解決：—

## 現象

只在 `english_popup_auto = on`（預設 `off`）時發生：

1. 打英文打錯要刪，第一次 Backspace 只關掉自動跳出的候選窗，第二次才刪掉一個字母；剩下的字母仍達到 `english_min_chars` 時候選窗又跳出來，所以每刪一個字母都要按兩次。
2. 英文後面直接接注音時，開頭的數字鍵（ㄅ、ㄉ、ㄓ、ㄚ、ㄞ 等）被當成選字：`session1u/4` 應該是「session並」，實際是「session應」。先按 Esc 關掉候選窗再打 `1u/4`，結果正確。
3. 打到一半的英文按 Enter 會選反白的候選：`hel` 變成 `hello`（`off` 時送出 `hel`）。Space 不受影響。

## 重現／驗證方式

- 記事本（安裝版 `b554c9c`）：智慧模式打 `session1u/4`，再比對 `session`、Esc、`1u/4`。
- 核心：golden 測試的 `english_engine()` 加上 `english_popup_auto = on`，`hello` 按一次 Backspace 後組字仍是 `hello`，按兩次是 `hell`（候選窗又開著），按三次還是 `hell`；`off` 時按一次就是 `hell`。

## 分析

- `Engine::candidate_key`（`core/te-core/src/engine.rs`）只為自動跳出的清單排除了 Space，其他按鍵照主動打開的候選窗處理。Backspace、Delete 預設綁在「關閉候選窗」（`key.cand.cancel`），所以先被清單用掉。
- Backspace：自動跳出的清單應該關閉後繼續刪字，和 Space 的處理相同；按 ↓ 主動打開的清單維持現在的行為。
- 數字鍵：照 [ADR-0038](../adr/0038-english-word-selection.md) 決策 4，自動跳出時以 1–9 選字是刻意的設計，但和 [ADR-0021](../adr/0021-zhuyin-after-english.md) 的「英文後接注音」衝突，需要維護者決定。可以考慮的做法：反白在清單上移動過才接受數字選字、數字改配合修飾鍵，或維持現狀並在設定說明寫明要先按 Esc。

## 處理紀錄

- 2026-12-18：在安裝版實機打字時發現，並在核心重現 Backspace 的行為。
- 2026-12-18（Backspace）：依維護者要求修正。`candidate_key` 遇到自動跳出的清單時，組字中綁在「刪除游標前的字」的按鍵（預設 Backspace，Mac 風格另有 ⌃H）關掉清單後繼續刪字，剩下的字母夠長就重新列出；`Shift+Delete`、⇧⌫（忘掉學習詞）與按 ↓ 打開的清單不變。`golden_english_popup_auto` 先加案例再修正。
- 2026-12-18（實機）：把含這項修正的建置安裝到本機，在記事本以桌面自動操作逐鍵確認：`hello` 按一次 Backspace 是 `hell`、再按一次是 `hel`，候選每次都跟著更新；`app` 按 ↓ 打開候選後按 Backspace 只關閉候選窗；「你好」按一次剩「你」（**已驗證**）。macOS、Linux 實機**未驗證**。
- 2026-12-18（數字鍵）：維護者決定自動跳出時數字鍵當注音。核心的清單多記一個狀態：自動跳出時選字鍵照常打字、不回報編號（`CandidatePage::labels` 是空的、`te_engine_candidate_label` 是 0），移動反白後才選字；原本「選字鍵是字母時改用數字」的特例不再需要。四個前端在沒有編號時只顯示候選文字（IBus 以空白代替，因為面板會把空的標籤換成自己的編號）。ADR-0038 決策 4 已補充，`golden_english_popup_auto` 先改再修正。核心、C ABI、Windows 建置與 Linux 容器驗證通過，容器裡另外確認 Fcitx5 沒有選字鍵時不顯示編號（**已驗證**）；四個前端的實機畫面與打字**未驗證**，macOS 的改動還沒編譯。
- 2026-12-18（Enter）：維護者決定比照數字鍵。進入候選窗（方向鍵、Home、End、翻頁鍵）之前，Enter 關掉清單後照常送出打的字，候選窗沒有反白（`CandidatePage::highlighted` 是 `None`、`te_engine_candidate_highlighted` 等於候選數）；第一次按 ↓ 只顯示反白。`golden_english_popup_auto` 與 C ABI 測試先加案例再修正。核心、C ABI、Windows 建置與 Linux 容器驗證通過，容器裡另外確認 Fcitx5 的候選清單可以沒有反白（**已驗證**）；四個前端的實機畫面與打字**未驗證**，macOS 的改動還沒編譯。
- 2026-12-18（實機，數字鍵與 Enter）：把含這兩項修正的建置安裝到本機（檔案雜湊與建置相同），在記事本以桌面自動操作逐鍵確認：`session1u/4` 是「session並」；`hel` 按 Enter 送出 `hel`；`win10` 加空白照原樣送出；自動跳出時沒有編號與反白，第一次按 ↓ 反白第一個候選並顯示編號，再按 ↓ 往下移，Enter 與數字鍵選字；進入前滑鼠可以點選、`Shift+Delete` 不作用，進入後忘詞正常；Backspace 按一次刪一個字母；中文候選窗不變（**已驗證**）。macOS、Linux 實機**未驗證**，macOS 的改動還沒編譯，所以先維持「處理中」。
- 2026-12-18（macOS 建置）：CI `50224741117`（`1074dab`）的 14 個 job 通過，Mac 上的 `build.sh` 與 `swift test` 也通過，前面幾則的「還沒編譯」已補上（**已驗證**）。macOS、Linux 實機打字仍**未驗證**，維持「處理中」。
- 2026-12-20（macOS 實機）：`f01b073` 安裝到 Mac，`english_popup_auto = on`，以送鍵程式逐鍵確認：`hello` 按兩次 Backspace 送出 `hel`；`hel` 按 Enter 送出 `hel`；`session1u/4` 是「session並」；`win10` 照原樣送出；`Str` 按 ↓ 再按 Enter 選到第一個候選 `Strap`；`Struct` 按 Enter 送出 `Struct`（**已驗證**，見 ISSUE-0002）。自動跳出時有沒有編號與反白沒有截圖確認；Linux 實機**未驗證**。
- 2026-12-22：在容器的虛擬螢幕（Xvfb、X11、GTK 4 文字欄位、模擬按鍵）以真的 IBus 1.5.29 與 Fcitx5 5.1.7，`english_popup_auto = on` 時打 `hello` 加 Backspace、`hel` 加 Enter、`session1u/4`、`win10` 加空白、`app` 按兩次 ↓ 再按 Enter，都正確（**已驗證**）。候選窗的畫面與桌面實機**未驗證**。
