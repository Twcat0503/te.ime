## 做了什麼

<!-- 改了什麼、為什麼；相關 issue 寫成 #123 -->

## 怎麼驗證

<!-- 實際跑過的指令與結果。驗證狀態只用：已驗證、未驗證、失敗、不適用 -->

| 項目 | 驗證狀態 | 方式 |
| --- | --- | --- |
|  |  |  |

## 未驗證的項目

<!-- 沒跑到的項目與原因，例如「macOS 前端：沒有 Mac，未實機打字」。沒有就寫「無」 -->

## 檢查清單

- [ ] `docker compose run --rm linux` 通過（改了 Rust 或 Linux 前端時）
- [ ] `uv run scripts/logtool.py check` 通過
- [ ] 改了 Windows 前端：在 Windows（MSVC）上 `cargo clippy`、`cargo test`、`build.ps1` 通過，`install.ps1` 安裝後實機打字；做不到就在 devlog 與 ISSUE-0010 標「未驗證」
- [ ] 輸入行為的改動先加了 golden 測試
- [ ] 改了 C ABI：已重新產生 `te_ime.h`，三個前端都已更新
- [ ] CHANGELOG、devlog、SITEMAP（新增檔案時）已更新
- [ ] 測試、log 與這份說明都沒有真實的輸入內容
