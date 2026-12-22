# ISSUE-0025: Fcitx5 上 Shift 加字母打不出大寫，Caps Lock 的設定沒有作用

- 狀態：已解決
- 範圍：fcitx5
- 嚴重度：中
- 建立：2026-12-22
- 解決：2026-12-22

## 現象

Fcitx5 前端（beta.10 以前都是）：

1. 智慧注音裡按 Shift＋H 再打 `i`，組字是 `hi`，不是 `Hi`。
2. Caps Lock 開著時按 Shift＋字母，後面用 Caps Lock 打的字母不會照大寫顯示：應該是 `hELLO`，實際是 `hello`。
3. 核心收不到 Caps Lock 的狀態與字母的 Shift，所以 `caps_lock` 的設定與 `shift+a` 這類按鍵不會有作用（從程式推論，沒有逐項實測）。

IBus 不受影響。注音、中文標點與數字在兩種鍵下的結果相同。

## 重現／驗證方式

在開發容器裡把同一串按鍵分別以 `fcitx::KeyEvent` 的 `key()` 與未正規化的鍵轉成 `TeKeyEvent`，交給 `te_engine_process_key`，比較送出的文字與組字區。11 組按鍵裡，上面的 1、2 不同，其他 9 組相同。

真的 Fcitx5 桌面上的檢查見 [ISSUE-0015](0015-linux-frontends-hands-on.md)。

## 分析

- `frontends/fcitx5/src/teime.cpp` 以 `event.key()` 轉換按鍵。Fcitx5 的 `key()` 是正規化過的鍵，用來比對快捷鍵：拿掉 Caps Lock 與 Num Lock 的狀態、拿掉字母與符號的 Shift，並把 Ctrl＋小寫字母改成大寫。
- `fcitx/event.h` 寫明 `rawKey()` 是「套用鍵盤配置後、沒有正規化」的鍵，和 IBus 交給引擎的鍵相同；`origKey()` 是套用鍵盤配置前的鍵。
- Shift＋Tab 在 X11 與 Wayland 是 `ISO_Left_Tab`。Fcitx5 的正規化會改回 Tab；IBus 前端沒有處理，核心收到的是未知的鍵。改用 `rawKey()` 之後，兩個前端都要自己對應。
- 兩個前端各有一份相同的對照表，都沒有測試，所以容器驗證沒有發現。
- 修正後兩個前端的差異：Fcitx5 保留 Shift、Caps Lock 與字母原本的大小寫；IBus 只有 Shift＋Tab 改變（以前是未知的鍵）。

## 處理紀錄

- 2026-12-22：準備讓 Linux 的設定視窗錄製按鍵（[ADR-0036](../adr/0036-settings-tabs-and-shortcut-recording.md)）、比對兩個前端的按鍵轉換時發現，以容器裡的 Fcitx5 5.1.7 與真的核心確認（**已驗證**）。
- 2026-12-22：修正。按鍵轉換移到兩個前端與設定視窗共用的 `frontends/linux/keys/key_event.c`，Fcitx5 改用 `rawKey()`（`frontends/fcitx5/src/fcitx_key.h`），`ISO_Left_Tab` 對應成 Tab。新增 ctest `key-event`（對照表）與 `fcitx5-key-event`（以真的 `fcitx::KeyEvent` 經過核心，比對送出的文字）；暫時改回 `key()` 時後者失敗，改回來後通過（**已驗證**，容器）。
- 2026-12-22：在容器的虛擬螢幕上，以真的 Fcitx5 5.1.7 與 IBus、GTK 4 的文字欄位和模擬按鍵打字，各 14 個案例。只換掉 addon 的對照：修正前 Fcitx5 打出 `hi`、`hello`，修正後是 `Hi`、`hELLO`；IBus 的結果不變，注音、標點、Caps Lock 下的注音、單按 Shift、數字與選字都正確（**已驗證**，虛擬螢幕）。真的桌面與實體鍵盤**未驗證**，在 [ISSUE-0015](0015-linux-frontends-hands-on.md) 的清單裡。
