# 安全政策

> To report a vulnerability, use GitHub private vulnerability reporting: **Security → Report a vulnerability**. Please do not open a public issue.

## 支援的版本

te.ime 還在開發中，尚未發佈正式版本。安全修正只會進到 `main` 分支的最新版本。

## 回報漏洞

請**不要**在公開的 issue、PR 或討論區回報安全漏洞。

請改用 GitHub 的私下回報：到 repo 的 **Security** 分頁按 **Report a vulnerability**，或直接開啟[回報表單](https://github.com/Twcat0503/te.ime/security/advisories/new)。只有維護者看得到回報內容。

回報時請附上：

- 受影響的平台與前端（Windows TSF、macOS InputMethodKit、IBus、Fcitx5、核心／C ABI、設定程式、詞庫工具、同步外掛 `te-sync` 與它的 hub、Cloudflare Worker），以及版本或 commit
- 問題說明與可能的影響
- 重現步驟：用合成的按鍵（例如 `su3`、`5k4`），**不要**附上真實打過的內容，也不要附上含輸入內容的 log 或螢幕截圖

維護者確認問題後，會在私下的 advisory 裡和回報者討論修正方式；修正後在 [CHANGELOG](CHANGELOG.md) 與 GitHub Security Advisory 公開說明，並在回報者同意時致謝。

## 範圍

輸入法看得到使用者打的每一個字，以下問題都請私下回報：

- 輸入內容外洩：寫進 log 或檔案、傳到程序外。輸入法本體不連網，也不記錄輸入內容（[logging.md](docs/architecture/logging.md)）；同步外掛只傳送在裝置上加密後的資料，加密或金鑰的問題也請私下回報。
- 在密碼等安全輸入欄位中的異常行為。
- C ABI 或前端的記憶體安全問題：越界、use-after-free、可被觸發的崩潰。
- 安裝流程或套件的權限問題，以及詞庫等資料檔被竄改後可執行任意程式碼。
