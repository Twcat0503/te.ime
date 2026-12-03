# ISSUE-0006: Corrosion v0.6.1 在根目錄下一層的 workspace 算錯 target-dir

- 狀態：已解決
- 範圍：infra
- 嚴重度：低
- 建立：2026-12-03
- 解決：2026-12-03

## 現象

在容器內把 repo 掛在 `/work` 時，CMake 建置失敗：`error: Permission denied (os error 13) at path "/work_0603dILZJr5"`。Corrosion 傳給 cargo 的 `--target-dir` 是 `/work_0603d`。

## 重現／驗證方式

把 repo 放在 `/<name>`（檔案系統根目錄下一層）後執行 `cmake -S . -B build && cmake --build build`。

## 分析

Corrosion `cmake/Corrosion.cmake`（v0.6.1，約第 779–785 行）以「上上層路徑 + `/`」去除前綴求資料夾名稱；當上上層是 `/` 時要去除的是 `//`，比對失敗，資料夾名稱變成絕對路徑 `/work`，`cmake_path(APPEND ...)` 遇到絕對路徑會整個取代，target-dir 因此變成 `/work_<hash>`。GitHub Actions（`/home/runner/work/te.ime/te.ime`）與一般開發路徑不受影響。

## 處理紀錄

- 2026-12-03：開發容器改把 repo 掛在 `/src/te.ime`（`compose.yaml`、`docker/linux-dev/Dockerfile`），並在 compose 註明原因。驗證：`docker compose run --rm linux sh scripts/linux-check.sh` 全部通過（已驗證）。尚未回報上游。
