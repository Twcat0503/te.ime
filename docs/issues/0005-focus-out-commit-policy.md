# ISSUE-0005: 失焦／切換輸入法時的組字處理需實機確認

- 狀態：未處理
- 範圍：ibus, fcitx5, macos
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

組字中按快捷鍵（Ctrl／⌘ 組合）已決定：組字保留、按鍵交給 app（[ADR-0003](../adr/0003-smart-and-english-modes.md)，golden 測試 `su{C-c}`）。失焦與切換輸入法仍待實機。

## 處理紀錄

- 2026-12-03：建立。
- 2026-12-03：維護者決定組字中的快捷鍵交給 app、保留組字；核心原本就是這個行為，補上 golden 測試。
