# 問題紀錄（Issues）

維護者的內部紀錄：bug、阻塞、未驗證的風險與待決事項，保留離線可查的完整處理脈絡。外部的回報走 GitHub Issues；需要長期追蹤的 GitHub issue，在這裡開一份並互相連結。安全漏洞依 [SECURITY.md](../../SECURITY.md) 私下處理，修正公開前不寫在這裡。

- 新增：`uv run scripts/logtool.py new issue <slug> --title "標題" --scope macos`（沒有 uv 時改用 `python3`）
- 狀態：未處理、處理中、已解決、不處理
- 嚴重度：高（阻擋里程碑或有隱私／授權風險）、中（影響功能）、低（不便或技術債）
- 解決時填「解決」日期並在「處理紀錄」寫明怎麼驗證的
- 下表由 `logtool.py index` 自動產生，請勿手改

<!-- logtool:index:start -->
| 編號 | 標題 | 狀態 | 範圍 | 嚴重度 | 建立 |
| --- | --- | --- | --- | --- | --- |
| [ISSUE-0001](0001-project-license-undecided.md) | 專案授權尚未決定 | 已解決 | infra | 高 | 2026-12-03 |
| [ISSUE-0002](0002-macos-frontend-unverified.md) | macOS 前端未經實機驗證 | 處理中 | macos | 高 | 2026-12-03 |
| [ISSUE-0003](0003-asus-ux-hands-on-check.md) | ASUS 智慧輸入法多項行為待實機確認（CapsLock 等） | 處理中 | core | 中 | 2026-12-03 |
| [ISSUE-0004](0004-fcitx5-shift-trigger-conflict.md) | Fcitx5 預設左 Shift 為暫時切換鍵，可能攔截單按 Shift | 已解決 | fcitx5 | 中 | 2026-12-03 |
| [ISSUE-0005](0005-focus-out-commit-policy.md) | 失焦／切換輸入法時的組字處理需實機確認 | 處理中 | ibus, fcitx5, macos, windows | 中 | 2026-12-03 |
| [ISSUE-0006](0006-corrosion-root-workspace.md) | Corrosion v0.6.1 在根目錄下一層的 workspace 算錯 target-dir | 已解決 | infra | 低 | 2026-12-03 |
| [ISSUE-0007](0007-no-local-rust-toolchain.md) | Windows 上沒有 MSVC Build Tools 時無法在本機建置核心 | 已解決 | infra | 中 | 2026-12-03 |
| [ISSUE-0008](0008-macos-keys-shortcuts-mode.md) | macOS 鍵位、快捷鍵與模式行為待確認 | 處理中 | macos | 高 | 2026-12-03 |
| [ISSUE-0009](0009-lone-shift-hold-threshold.md) | 單按 Shift 缺少按住時間門檻 | 處理中 | core | 中 | 2026-12-03 |
| [ISSUE-0010](0010-windows-frontend-hands-on.md) | Windows 前端的實機檢查與待補功能 | 處理中 | windows | 高 | 2026-12-05 |
| [ISSUE-0011](0011-shift-tap-lost-after-ctrl-n.md) | 記事本開新分頁時 te.ime 變成關閉（看起來像第一次單按 Shift 不切換） | 已解決 | windows | 中 | 2026-12-07 |
| [ISSUE-0012](0012-ctrl-a-backspace-in-composition.md) | 組字中按 Ctrl+A 再按 Backspace 刪不掉選取的文字 | 已解決 | windows | 中 | 2026-12-08 |
| [ISSUE-0013](0013-space-after-chinese.md) | 中文後按 Space 被吃掉，中英夾雜少了空白 | 已解決 | core | 中 | 2026-12-08 |
| [ISSUE-0014](0014-chinese-punctuation.md) | 智慧模式打不出中文標點 | 已解決 | core | 高 | 2026-12-09 |
| [ISSUE-0015](0015-linux-frontends-hands-on.md) | IBus、Fcitx5 前端的實機檢查 | 處理中 | ibus, fcitx5 | 高 | 2026-12-13 |
| [ISSUE-0016](0016-editing-keys-and-candidate-paging.md) | 核心缺少基礎編輯鍵（Delete、Home、End、PageUp、PageDown）與候選雙向翻頁 | 已解決 | core, macos, ibus, fcitx5, windows | 中 | 2026-12-13 |
| [ISSUE-0017](0017-mixed-number-misconversion-and-escape.md) | 智慧模式數字混打誤轉率偏高且缺少猜錯一鍵反悔機制 | 處理中 | core | 中 | 2026-12-13 |
| [ISSUE-0018](0018-per-key-double-render-and-wants-key-clone.md) | 每鍵重複轉換兩次（preedit 與 cursor）與 wants_key 整顆引擎拷貝 | 已解決 | core | 低 | 2026-12-13 |
| [ISSUE-0019](0019-windows-background-sync-schedule-denied.md) | Windows 的背景同步排程建立失敗（Access is denied） | 處理中 | windows | 中 | 2026-12-18 |
| [ISSUE-0020](0020-english-popup-auto-backspace-and-digits.md) | 自動跳出英文候選時，Backspace、數字鍵與 Enter 被候選窗接走 | 處理中 | core | 中 | 2026-12-18 |
| [ISSUE-0021](0021-minecraft-shift-toggles-mode.md) | 在 Minecraft 遊戲中單按 Shift（蹲下）會切換或重新開啟 te.ime | 處理中 | windows, core | 中 | 2026-12-20 |
| [ISSUE-0022](0022-english-commit-key-lost-in-imm-apps.md) | 英文組字送出後交還的鍵，在 IMM32 應用程式裡不見 | 處理中 | windows, core | 中 | 2026-12-20 |
| [ISSUE-0023](0023-sync-connection-and-window.md) | 同步的連線錯誤看不出怎麼修，同步視窗的鍵盤操作會卡住 | 處理中 | windows、macos、ibus、fcitx5 | 中 | 2026-12-22 |
| [ISSUE-0024](0024-one-choice-spoils-other-sentences.md) | 選過一次的字帶壞其他句子，改過的又記不住 | 處理中 | core | 高 | 2026-12-22 |
| [ISSUE-0025](0025-fcitx5-normalized-keys.md) | Fcitx5 上 Shift 加字母打不出大寫，Caps Lock 的設定沒有作用 | 已解決 | fcitx5 | 中 | 2026-12-22 |
| [ISSUE-0026](0026-code-mode-closing-pair.md) | Code 模式組字中打右引號或右括號，編輯器多出一個配對的符號 | 處理中 | macos, core | 中 | 2026-12-23 |
| [ISSUE-0027](0027-code-mode-symbol-keys-as-zhuyin.md) | Code 模式單獨打逗號、分號、減號再按空白，會變成注音 | 處理中 | core | 高 | 2026-12-23 |
| [ISSUE-0028](0028-english-split-takes-a-longer-word.md) | 智慧模式把英文切在錯的地方：standup 加空白、Mac工作 | 處理中 | core | 中 | 2026-12-23 |
| [ISSUE-0029](0029-code-mode-number-after-operator.md) | Code 模式在運算子後面打數字，可能變成中文 | 已解決 | core | 中 | 2026-12-23 |
| [ISSUE-0030](0030-windows-visual-cpp-runtime.md) | 沒有 Visual C++ 可轉散發套件的 Windows 不能安裝 te.ime | 處理中 | windows | 高 | 2026-12-24 |
| [ISSUE-0031](0031-menu-action-after-panic.md) | 從輸入法選單操作時內部出錯，組字區的殘字不會消失 | 處理中 | infra | 低 | 2026-12-24 |
| [ISSUE-0032](0032-windows-shared-mode-refused.md) | 系統不提供共用的中英模式時，Windows 前端完全不能打字 | 處理中 | windows | 中 | 2026-12-24 |
| [ISSUE-0033](0033-windows-menu-stale-after-activation.md) | 剛啟動時，Windows 選單的遊戲模式沒有打勾，選了反而關掉 | 處理中 | windows | 低 | 2026-12-24 |
| [ISSUE-0034](0034-code-mode-rule-and-shared-mode.md) | 從選單改 Code 模式的規則後，中英模式可能和共用的不同 | 處理中 | windows | 低 | 2026-12-25 |
| [ISSUE-0035](0035-macos-login-no-keys.md) | macOS 登入後 te.ime 沒有接上系統，完全打不了字 | 處理中 | macos | 高 | 2026-12-26 |
<!-- logtool:index:end -->
