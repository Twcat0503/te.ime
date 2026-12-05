# ISSUE-0004: Fcitx5 預設左 Shift 為暫時切換鍵，可能攔截單按 Shift

- 狀態：未處理
- 範圍：fcitx5
- 嚴重度：中
- 建立：2026-12-03
- 解決：—

## 現象

（推測，未驗證）Fcitx5 的全域設定「暫時在目前與第一個輸入法之間切換」（AltTriggerKeys）預設值為左 Shift。若框架在引擎之前處理這個熱鍵，單按左 Shift 會被 Fcitx5 拿去切換輸入法，te.ime 的模式切換就收不到。

## 重現／驗證方式

在 Ubuntu（KDE 或 GNOME + Fcitx5）安裝 te.ime 的 Fcitx5 addon，啟用後單按左 Shift：觀察是切到 te.ime 的純英文模式，還是被切回第一個輸入法（通常是英文鍵盤）。再以 `fcitx5 --verbose=teime=5` 確認 addon 是否收到 Shift 的按下／放開事件。

## 分析

其他自己處理 Shift 的引擎（例如 fcitx5-rime、fcitx5-chewing）如何處理這個衝突，需要讀原始碼確認。可能做法：文件請使用者清除 AltTriggerKeys、或在 addon 端改用 Fcitx5 提供的機制。IBus 沒有類似的預設熱鍵，但也需實機確認 Shift 放開事件確實送達引擎。

## 處理紀錄

- 2026-12-03：建立。
- 2026-12-04：[研究 08](../research/08-focus-out-commit.md) 讀原始碼確認：`AltTriggerKeys` 預設為 `Shift_L`；輸入法啟用而且群組有兩個以上輸入法時，左 Shift 的按下與放開都由框架攔截，不會送到引擎（Fcitx5 5.1.7 `instance.cpp:723-820`）。「現象」的推測成立，只差實機確認與決定處理方式。
