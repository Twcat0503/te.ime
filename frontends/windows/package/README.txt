te.ime @VERSION@（Windows 測試版）

中英智慧輸入法（注音＋英文）：預設的智慧注音不用切換就能中英混打，
單按 Shift 切換英文。跨裝置同步外掛不在這個安裝檔裡。
這是測試版，還不建議日常使用。已知限制見發佈頁面：
https://github.com/Twcat0503/te.ime/releases

安裝
1. 把整個 zip 解壓縮到一個資料夾，不要在 zip 裡直接執行。
2. 按兩下 install.cmd，在「使用者帳戶控制」按「是」。
   檔案沒有程式碼簽章，Windows 可能先顯示「Windows 已保護您的電腦」：
   按「其他資訊」→「仍要執行」。
3. 安裝的視窗會留著顯示結果，看完關掉即可。
4. 按 Win+Space 切到 te.ime。已經開著的應用程式要重新開啟才會用到 te.ime。
   清單裡沒有 te.ime 時：設定 → 時間與語言 → 語言與地區 → 中文（台灣）
   → 語言選項 → 新增鍵盤 → te.ime。

設定
在工作列的「中／英」按鈕上按右鍵 →「設定…」，或從開始功能表開啟「te.ime 設定」。
可以調整單按 Shift、Caps Lock、模式範圍、標點與字級。
按「確定」後切換到其他視窗再切回來就會生效。設定存在 %APPDATA%\te.ime\settings.ini，
也可以用記事本直接編輯（說明：https://github.com/Twcat0503/te.ime/blob/main/docs/settings.md）。

更新
在「te.ime 設定」的「更新」按「檢查更新」，有新版時按「下載並安裝」。
也可以下載新的 zip，再執行一次 install.cmd；設定不受影響。

解除安裝
在「設定 → 應用程式 → 已安裝的應用程式」找到 te.ime，按「解除安裝」，或按兩下 uninstall.cmd。
在「使用者帳戶控制」按「是」。設定檔會留著，不需要時可以自己刪除。

安裝位置：Program Files\te.ime（x64 與 x86 兩個 DLL，64 位元與 32 位元的應用程式都能用；
te-settings.exe 是設定視窗）
回報問題：https://github.com/Twcat0503/te.ime/issues
授權：Apache-2.0（LICENSE）。內建詞庫由小麥注音的資料轉成（MIT，見 NOTICE 與
data/mcbopomofo/LICENSE.txt），前後文詞對以 CC BY 4.0 釋出（見 NOTICE 與
data/bigram/LICENSE.txt），英文詞表取自 SCOWLv2（見 NOTICE 與
data/scowl/Copyright）。te.ime 是獨立的開源專案，
與其他輸入法的所有者沒有關係。
