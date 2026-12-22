# ISSUE-0005: 失焦／切換輸入法時的組字處理需實機確認

- 狀態：處理中
- 範圍：ibus, fcitx5, macos, windows
- 嚴重度：中
- 建立：2026-12-03
- 解決：—

## 現象

組字中切換視窗或切換輸入法時，各框架的行為不同。骨架目前的做法（未在實機驗證）：

| 平台 | 做法 | 風險 |
| --- | --- | --- |
| IBus | preedit 以 `IBUS_ENGINE_PREEDIT_COMMIT` 模式顯示，由 IBus 在失焦時送出；`focus_out`／`reset`／`disable` 只清空核心 | 切換引擎（disable）時是否也會送出 |
| Fcitx5 | 由 Fcitx5 在失焦時提交 client preedit；`reset` 只清空核心 | 不支援 client preedit 的程式，組字會遺失 |
| macOS | `commitComposition` 與 `deactivateServer` 呼叫核心 `flush` 後送出 | 重複呼叫是否重複上字（核心已保證 flush 冪等） |

## 重現／驗證方式

在各平台打出未送出的注音，然後 (a) 點到別的視窗、(b) 切換輸入法、(c) 在同一視窗點滑鼠移動游標。確認文字不會遺失、也不會重複出現。

## 分析

也要對照華碩智慧輸入法：社群回報「滑鼠點擊未按 Enter 的文字可能消失」，需決定 te.ime 是否刻意改善這點。

組字中按快捷鍵（Ctrl／⌘ 組合）已決定：組字保留、按鍵交給 app（[ADR-0003](../adr/0003-smart-and-english-modes.md)，golden 測試 `su{C-c}`）。

2026-12-04 依需求「要避免的已知問題」定案：三種情況都把組字區看到的內容送出一次（ADR-0003）。[研究 08](../research/08-focus-out-commit.md) 讀了框架原始碼後的結論：

| 平台 | 誰送出 | 前端做法 | 剩下的風險（需實機） |
| --- | --- | --- | --- |
| IBus | 失焦、點擊、切換引擎都由 IBus 先送出（GTK client、mutter、daemon） | 維持原本做法，三個回呼都只清空核心 | GTK3 非左鍵點擊、Qt、組字顯示在面板的 app 可能遺失或重複 |
| Fcitx5 | 失焦由框架或 client 送出；點擊由 GTK、Qt client 送出；**切換輸入法沒有人送出** | `deactivate` 收到切換輸入法時 `te_engine_flush`，其他情況清空 | 組字顯示在面板的 app（gvim、wps 等）失焦或點擊時遺失；5.1.7 在 KDE Wayland 可能遺失 |
| macOS | 未研究 | `commitComposition` 時 flush | 全部待實機 |
| Windows（TSF） | 組字文字本來就在文件裡（[研究 09](../research/09-windows-tsf.md)） | 失焦、停用時結束組字並留下文字；app 終止組字時只清空引擎（[ADR-0008](../adr/0008-windows-tsf-frontend.md)） | 全部待實機，含 app 終止組字時是否清掉文字 |

## 處理紀錄

- 2026-12-03：建立。
- 2026-12-03：維護者決定組字中的快捷鍵交給 app、保留組字；核心原本就是這個行為，補上 golden 測試。
- 2026-12-04：定案為「看到什麼送什麼、送一次」。golden 測試新增 `{blur}`（失焦）案例，以及「送出內容等於組字區」的不變式；修正 `flush` 沒有取消待定的單按 Shift（按著 Shift 失焦再放開會切換模式）。研究 08 確認 IBus 前端不用改；Fcitx5 切換輸入法時原本會遺失組字，改為在 `deactivate` 送出。實機仍待驗證，維持處理中。
- 2026-12-05：Linux 容器驗證通過（`te_ime.h` 已重新產生）。加入 Windows TSF 前端的做法（ADR-0008）；實機仍待驗證。
- 2026-12-13：補記：Windows 記事本失焦送出已於 2026-12-07 實機驗證一次（點桌面送出且無重複，見 [ISSUE-0010](0010-windows-frontend-hands-on.md)）；Windows 其他 app、切換輸入法，以及 macOS／IBus／Fcitx5 實機仍待驗證。
- 2026-12-22：在容器的虛擬螢幕（Xvfb、X11、GTK 4 文字欄位、模擬按鍵）以真的 IBus 1.5.29 與 Fcitx5 5.1.7 在組字中切到另一個視窗，文字送出一次、沒有重複（**已驗證**）。切換輸入法、點擊其他位置、其他工具包與桌面實機**未驗證**。
