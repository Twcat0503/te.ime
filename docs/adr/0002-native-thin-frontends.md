# ADR-0002: 各平台原生薄殼前端：macOS SwiftPM + InputMethodKit、Linux IBus 優先 + Fcitx5

- 狀態：已接受
- 日期：2026-12-03
- 範圍：macos, ibus, fcitx5, infra
- 取代：—

## 背景

目標是「輕量、好維護、原生相容」。輸入法必須用各平台原生的輸入法框架才能在所有應用程式裡正常運作；Flatpak／Snap 不適用於輸入法本體。Ubuntu 26.04 預設是 IBus（GNOME Wayland 內建整合），KDE 與非 GNOME 桌面上 Fcitx5 整合較好。研究見 [02](../research/02-linux-ime-frameworks.md)、[03](../research/03-macos-ime.md)。

## 決策

- 前端只做三件事：原生按鍵事件 → `TeKeyEvent`、呈現 preedit／候選、送出 commit 文字。不放任何輸入邏輯。
- macOS：Swift + InputMethodKit，用 SwiftPM 建置，`frontends/macos/build.sh` 組 `.app` bundle 並 ad-hoc 簽章；**不使用 `.xcodeproj`**（純文字、可 diff、可在 CI 以命令列建置）。最低 macOS 13。
- Linux：一個根目錄 `CMakeLists.txt`，用 Corrosion v0.6.1 匯入 Rust staticlib，同時建 IBus（C，`ibus-engine-teime`）與 Fcitx5（C++ addon，`libteime.so`）。最低基準 Ubuntu 24.04（IBus 1.5.29、Fcitx5 5.1.7、CMake 3.28）。
- 優先順序：IBus（Ubuntu 預設）＞ Fcitx5 ＞ macOS 實機（取決於取得 Mac）。

## 考慮過的選項

- Xcode 專案：Apple 的標準做法，但 `.pbxproj` 難以人工維護與 review，也無法在 Windows 上編輯驗證。若日後需要 Xcode 才能做的功能（如設定 App、entitlements），再評估 XcodeGen。
- 只做 Fcitx5 或只做 IBus：會讓 Ubuntu 預設環境或 KDE 使用者需要切換框架。兩者都是薄殼，維護成本低。
- IBus 用 Python 寫：原型快，但多一個執行期依賴，且與「輕量」衝突。

## 後果

- 三個前端都要正確回報左右 Shift 的按下與放開（單按 Shift 切換模式，見 ADR-0003）。
- 沒有 Mac 時 macOS 前端只能寫、不能驗證（ISSUE-0002）；CI 的 macos-15 job 是第一道驗證。
- 失焦時的組字處理依框架而異：IBus 用 `PREEDIT_COMMIT` 模式、Fcitx5 由框架提交 client preedit、macOS 走 `commitComposition`（ISSUE-0005 待實機確認）。
