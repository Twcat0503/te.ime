# 研究報告

2026-12-03 由 Claude Haiku 子代理上網查證後撰寫，再由主代理審閱，並依維護者實機經驗修正。使用時注意：

- 每個結論都有可信度標示（【已驗證】、【已驗證，社群】、【搜尋摘要】、【推論】、【未查到】），只有【已驗證】有實際讀到全文。
- 多數 Apple 官方開發文件抓取失敗，macOS 的 API 細節多半是推論，以實機為準。
- 報告寫成後不再改寫結論；之後被推翻的，在原報告加註並連到新的 ADR、issue 或需求規格（例如 01 的 Shift 規格已由維護者更正）。
- 這些報告不是法律意見；授權判斷以 [data-sources](../data-sources.md) 的審查為準。

| 編號 | 主題 | 主要結論 | 後續 |
| --- | --- | --- | --- |
| [01](01-asus-ime-ux.md) | 華碩智慧輸入法 UX | 功能清單與已知問題；Shift 規格已由維護者更正 | [ADR-0003](../adr/0003-smart-and-english-modes.md)、[ISSUE-0003](../issues/0003-asus-ux-hands-on-check.md) |
| [02](02-linux-ime-frameworks.md) | Linux 輸入法框架 | 同時支援 IBus 與 Fcitx5，以原生套件發佈 | [ADR-0002](../adr/0002-native-thin-frontends.md)、[ISSUE-0004](../issues/0004-fcitx5-shift-trigger-conflict.md) |
| [03](03-macos-ime.md) | macOS InputMethodKit | IMK + Swift；單按 Shift 無官方 API；Developer ID 公證發佈 | [ADR-0002](../adr/0002-native-thin-frontends.md)、[ISSUE-0002](../issues/0002-macos-frontend-unverified.md) |
| [04](04-engine-and-dictionary.md) | 轉換引擎與詞庫授權 | 自寫核心；教育部辭典與 vChewing 詞頻不可用 | [ADR-0004](../adr/0004-license-clean-data.md)、[data-sources](../data-sources.md) |
| [05](05-dev-tooling-ci.md) | 開發工具鏈與 CI | Rust 核心 + C ABI、cbindgen、Corrosion、GitHub Actions | [ADR-0001](../adr/0001-rust-core-c-abi.md) |
| [06](06-macos-keys-and-shortcuts.md) | macOS 鍵位、修飾鍵與快捷鍵 | Apple 內建注音用 ⌥⇧ 系列；ISO 鍵盤 `` ` `` 與 `§` 互換；多數項目需實機 | [ISSUE-0008](../issues/0008-macos-keys-shortcuts-mode.md) |
| [07](07-popular-ime-behaviors.md) | 熱門輸入法行為對照 | 數字鍵盤、快捷鍵一致；模式範圍、CapsLock 大小寫、Shift 門檻、原始按鍵顯示與主流不同 | [ADR-0003](../adr/0003-smart-and-english-modes.md)、[ISSUE-0009](../issues/0009-lone-shift-hold-threshold.md) |
| [08](08-focus-out-commit.md) | 失焦、切換輸入法、滑鼠點擊時的組字送出（2026-12-04，Sonnet） | IBus 由框架送出，引擎只能丟棄；Fcitx5 切換輸入法時沒人送出，引擎要自己送 | [ADR-0003](../adr/0003-smart-and-english-modes.md)、[ISSUE-0005](../issues/0005-focus-out-commit-policy.md)、[ISSUE-0004](../issues/0004-fcitx5-shift-trigger-conflict.md) |
| [09](09-windows-tsf.md) | Windows TSF 輸入法（2026-12-05，子代理讀 Microsoft Learn＋本機實測） | 必須用 TSF；`RegisterProfile` 與 immersive 類別；global compartment 跨行程；GNU 工具鏈編不出 windows-rs，改用 MSVC | [ADR-0008](../adr/0008-windows-tsf-frontend.md)、[ISSUE-0010](../issues/0010-windows-frontend-hands-on.md) |
