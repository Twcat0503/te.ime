# ISSUE-0004: Fcitx5 預設左 Shift 為暫時切換鍵，可能攔截單按 Shift

- 狀態：已解決
- 範圍：fcitx5
- 嚴重度：中
- 建立：2026-12-03
- 解決：2026-12-22

## 現象

（推測，未驗證）Fcitx5 的全域設定「暫時在目前與第一個輸入法之間切換」（AltTriggerKeys）預設值為左 Shift。若框架在引擎之前處理這個熱鍵，單按左 Shift 會被 Fcitx5 拿去切換輸入法，te.ime 的模式切換就收不到。

## 重現／驗證方式

在 Ubuntu（KDE 或 GNOME + Fcitx5）安裝 te.ime 的 Fcitx5 addon，啟用後單按左 Shift：觀察是切到 te.ime 的純英文模式，還是被切回第一個輸入法（通常是英文鍵盤）。再以 `fcitx5 --verbose=teime=5` 確認 addon 是否收到 Shift 的按下／放開事件。

## 分析

其他自己處理 Shift 的引擎（例如 fcitx5-rime、fcitx5-chewing）如何處理這個衝突，需要讀原始碼確認。可能做法：文件請使用者清除 AltTriggerKeys、或在 addon 端改用 Fcitx5 提供的機制。IBus 沒有類似的預設熱鍵，但也需實機確認 Shift 放開事件確實送達引擎。

## 處理紀錄

- 2026-12-03：建立。
- 2026-12-04：[研究 08](../research/08-focus-out-commit.md) 讀原始碼確認：`AltTriggerKeys` 預設為 `Shift_L`；輸入法啟用而且群組有兩個以上輸入法時，左 Shift 的按下與放開都由框架攔截，不會送到引擎（Fcitx5 5.1.7 `instance.cpp:723-820`）。「現象」的推測成立，只差實機確認與決定處理方式。
- 2026-12-22：在容器的虛擬螢幕（Xvfb、X11、GTK 4 文字欄位、模擬按鍵）以真的 Fcitx5 5.1.7 實測（**已驗證**，桌面實機未驗證），群組裡有 `keyboard-us` 與 te.ime：
  - 預設設定下，單按左 Shift 三次，輸入法依序變成 `keyboard-us`、te.ime、`keyboard-us`，te.ime 的模式沒有改變；單按右 Shift 三次，輸入法一直是 te.ime，智慧注音／英文每次都切換。
  - 在 Fcitx5 的全域設定清掉這個鍵（`~/.config/fcitx5/config` 的 `[Hotkey]` 寫 `AltTriggerKeys=`，再執行 `fcitx5-remote -r`）後，左、右 Shift 都切換 te.ime 的模式。
  - 群組裡只有 te.ime 時，左 Shift 不受影響。
  - 各版本的發佈說明已寫這兩個做法（改用右 Shift，或清掉這個鍵），[設定說明](../settings.md)只列出衝突。
- 2026-12-22：維護者決定只用文件說明，te.ime 不改使用者的 Fcitx5 設定：[設定說明](../settings.md)新增「Fcitx5 的左 Shift」，列出改用右 Shift、清掉 Fcitx5 的快捷鍵、改用別的鍵三種做法。選項名稱照 Fcitx5 5.1.7 與 `fcitx5-config-qt` 5.1.4 的正體中文翻譯；在設定程式裡操作的步驟與桌面實機**未驗證**，留在 [ISSUE-0015](0015-linux-frontends-hands-on.md) 的「單按 Shift」。
