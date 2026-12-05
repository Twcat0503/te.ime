# 架構總覽

決策背景見 [ADR-0001](../adr/0001-rust-core-c-abi.md)、[ADR-0002](../adr/0002-native-thin-frontends.md)、[ADR-0003](../adr/0003-smart-and-english-modes.md)。

## 分層

```text
┌────────────── 原生前端（薄殼，只做轉接）──────────────┐
│ macOS: Swift + InputMethodKit   frontends/macos/      │
│ Linux: IBus engine (C)          frontends/ibus/       │
│ Linux: Fcitx5 addon (C++)       frontends/fcitx5/     │
└──────────────┬─────────────────────────────────────────┘
               │ C ABI：te_ime.h（cbindgen 產生，進版控）
┌──────────────▼─────────────────────────────────────────┐
│ core/te-capi   staticlib libte_ime.a                   │
│   TeEngine 不透明指標、整數常數、UTF-8 字串、log callback │
├────────────────────────────────────────────────────────┤
│ core/te-core   純 Rust、同步、無平台依賴                 │
│   key       平台中立按鍵（US QWERTY 鍵位、左右 Shift）   │
│   engine    狀態機：Mode（Smart／English）× 組字緩衝區    │
│   zhuyin    注音符號、大千鍵盤、音節組字                  │
│   log_target  log 分類                                  │
│   （M2 起）dict／conversion／english                     │
└────────────────────────────────────────────────────────┘
```

## 按鍵資料流

1. 前端收到原生事件（`NSEvent`、IBus keyval、Fcitx5 `KeyEvent`），轉成 `TeKeyEvent`：
   - `kind`：`TE_KEY_CHAR` 加上 `codepoint`（US 鍵盤產生的字元），或具名鍵（Enter、Backspace、左右 Shift…）；單獨的 Ctrl／Alt／Super／Caps Lock／Fn 送 `TE_KEY_MODIFIER`
   - `modifiers`：`TE_MOD_*` 位元；`released`：是否為放開事件
   - `time_ms`：單調時鐘的毫秒數（可溢位繞回）。有事件時間就用事件時間（macOS `NSEvent.timestamp`），沒有就用收到的時間（IBus `g_get_monotonic_time`、Fcitx5 `steady_clock`）
2. `te_engine_process_key` 回傳是否攔截。Shift 與修飾鍵事件永遠不攔截，但核心用按下／放開配對判斷「單按 Shift」並切換模式：中間按過任何鍵（含修飾鍵）、兩端任一時刻按著 Ctrl／Alt／Super，或按住超過門檻（預設 250 ms），都不算單按。macOS 只能從 `flagsChanged` 得知修飾鍵變化，所以 `KeyMapper` 必須把所有修飾鍵都送進核心。
3. 前端依序：若 `te_engine_commit_text` 非 NULL 先送出 → 依 `te_engine_preedit` 更新組字區 → 依 `te_engine_reading` 顯示或隱藏讀音提示框（IBus auxiliary text、Fcitx5 `setAuxUp`、macOS 尚未實作）→ （之後）依 `te_engine_mode` 更新模式指示。
4. 回傳 false 時，按鍵交還給應用程式（例如閒置時的 Enter、Ctrl 快捷鍵）。

失焦、切換輸入法、滑鼠點擊時，組字要送出一次（[ADR-0003](../adr/0003-smart-and-english-modes.md)）。框架會自己送出顯示中的組字時，前端呼叫 `te_engine_reset`；不會時呼叫 `te_engine_flush`，再照第 3 步處理。IBus 一律 reset（組字以 `PREEDIT_COMMIT` 顯示）；Fcitx5 只在 `deactivate` 收到切換輸入法時 flush，其他 reset；macOS 在 `commitComposition` flush。依據見[研究 08](../research/08-focus-out-commit.md)。

前端必須讓按鍵以 US 鍵位解讀：macOS 用 `overrideKeyboard(withKeyboardNamed: "com.apple.keylayout.US")`，IBus component 與 Fcitx5 以 `us` layout 註冊。

## 核心狀態機

```text
Mode:   Smart ──單按 Shift──▶ English ──單按 Shift──▶ Smart     （組字保留）

緩衝區: [Segment::Zhuyin(音節) | Segment::Latin(英文)]* + keys(未完成讀音的原始按鍵)
組字區: 各片段 + keys 原樣顯示（"5k"）；讀音提示: keys 的注音（"ㄓㄜ"）

Smart   ：注音鍵 → 加入 keys；聲調鍵（或 Space）→ 完成讀音，成為注音片段（M2 起轉中文）
          Shift+字元 → 英文（有組字時加入緩衝區，否則交給應用程式）；未完成的 keys 原樣併入英文
English ：字元鍵 → 英文（有組字時加入緩衝區，否則交給應用程式）
CapsLock 開啟：預設只改大小寫，Smart 照樣組注音、keys 以大寫顯示（"5K"），Shift+字母為英文小寫；
          macOS 設成小寫時字元鍵一律英文，由核心自己送出小寫（CapsLock 都不影響單按 Shift）
數字鍵盤：不論模式，一律數字
Ctrl／Alt／Super 組合：交給應用程式，組字保留
Enter → 送出看到的內容；Backspace → 刪最後一個按鍵／字；Esc → 清空
```

## C ABI 規則

- 只用 C 型別；列舉以 `#define` 整數常數表示，核心收到未知值一律當作 `TE_KEY_OTHER` 或回傳 false，不會 UB。
- 每個輸入情境一個 `TeEngine`；非執行緒安全，同一執行緒呼叫。組字緩衝區各自獨立，**模式由同一程序內的所有引擎共用**（`te-capi` 的全域值；`te_engine_set_mode` 可從外部切換）。
- 數字鍵盤的按鍵要帶 `TE_MOD_KEYPAD`，核心一律當字元輸出，不當注音鍵。
- 每個按鍵事件都要填 `time_ms`；核心只比較兩個事件的時間差，不讀系統時鐘，所以測試可重現。
- 使用者設定（左右 Shift、Shift 門檻、CapsLock 大小寫）是每個引擎各自的值，由前端在建立引擎後設定。
- 回傳的字串由引擎持有，有效到下一次傳入可變指標的呼叫。
- 修改 `core/te-capi/src/lib.rs` 的公開介面後要重新產生 header（指令見 [AGENTS.md](../../AGENTS.md)），CI 以 `cbindgen --verify` 檢查。
- Fcitx5 addon 以 `--exclude-libs,ALL` 隱藏 `te_*` 符號，`scripts/linux-check.sh` 會檢查。

## 建置矩陣

| 平台 | 建置方式 | 產物 | 本機驗證 |
| --- | --- | --- | --- |
| 核心（任何 OS） | `cargo test --workspace` | — | Docker 容器（Windows）／Ubuntu |
| Linux | 根目錄 `CMakeLists.txt` + Corrosion v0.6.1 | `ibus-engine-teime`、`libteime.so`、設定檔 | `docker compose run --rm linux` |
| macOS | `frontends/macos/build.sh`（cargo → SwiftPM → .app → ad-hoc 簽章） | `dist/macos/TeIME.app` | 需 Mac 或 CI |

版本固定：Rust 1.100.1（`rust-toolchain.toml`）、cbindgen 0.29.4、Corrosion v0.6.1、最低 Ubuntu 24.04、macOS 13。

## 測試策略

| 層級 | 工具 | 位置 |
| --- | --- | --- |
| 單元 | `cargo test` | 各 crate 的 `#[cfg(test)]` |
| Golden（主力） | 按鍵序列 → 文件內容＋組字區 | `core/te-core/tests/golden.rs` |
| C ABI | 透過 C 介面的往返、NULL 與非法值 | `core/te-capi/src/lib.rs` 測試 |
| 前端建置與煙霧 | 編譯、安裝檔案清單、執行 `--version`、符號匯出檢查 | `scripts/linux-check.sh` |
| 實機 | 各平台手動檢查清單 | M1 建立 |

之後加入：proptest（不變式）、cargo-fuzz（Linux）、criterion（延遲）。
