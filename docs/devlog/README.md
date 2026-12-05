# 開發日誌（Devlog）

每個工作日一個檔案，記錄做了什麼、**怎麼驗證的**、發現什麼、下一步。給下一次接手的人（包括未來的自己與 AI 代理）快速恢復脈絡。

- 新增：`uv run scripts/logtool.py new devlog`（同一天重複執行會回傳既有檔案）
- 「驗證狀態」只能填：已驗證、未驗證、失敗、不適用。只寫了沒跑過的一律是「未驗證」
- 「範圍」欄使用 scope：core、dict、macos、ibus、fcitx5、infra、docs
- 對外可見的變更另外寫進根目錄 `CHANGELOG.md`；不易回頭的決定另開 ADR；問題另開 issue
- 下表由 `logtool.py index` 自動產生，請勿手改

<!-- logtool:index:start -->
| 日期 | 摘要 |
| --- | --- |
| [2026-12-05](2026-12-05.md) | Docker 恢復，補完 ISSUE-0005 變更的容器驗證；維護者決定加入 Windows 版，完成 TSF 前端骨架（ADR-0008、研究 09、ISSUE-0010），建置、單元測試與 regsvr32 註冊在本機通過 |
| [2026-12-04](2026-12-04.md) | 補完 CapsLock 更正的驗證：重新產生 `te_ime.h`，容器完整驗證通過；以 API 確認 GitHub 社群檔案；ISSUE-0005 失焦規格：golden 測試、`flush` 取消單按 Shift、研究 08、Fcitx5 切換輸入法時送出組字（容器驗證待 Docker 恢復） |
| [2026-12-03](2026-12-03.md) | 專案初始化：研究 01–06、需求與里程碑、Rust 核心與三平台前端骨架、Docker／CI、紀錄機制；依維護者確認的華碩規格重寫核心（模式、Shift、CapsLock、原始按鍵＋讀音提示）；檢查 macOS 鍵位與快捷鍵；授權定為 Apache-2.0；Shift 門檻與 CapsLock 大小寫；開發準則與本機筆記分離；第一次 commit、push，CI 全部通過（M0 完成）；社群文件與 GitHub repo 設定；CapsLock 更正為只鎖定大寫、照樣組注音 |
<!-- logtool:index:end -->
