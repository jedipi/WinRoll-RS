use super::Language;

pub(super) const LANGUAGE: Language = Language {
    id: 3,
    name: "繁體中文",
    windows_ids: &[0x0404, 0x0c04, 0x1404, 0x7c04],
    messages: &[
        (
            "The update package does not match this installation.",
            "更新套件與此安裝不符。",
        ),
        ("Update installation failed.", "更新安裝失敗。"),
        (
            "The previous installation is saved at:",
            "先前的安裝已儲存於：",
        ),
        (
            "The installed staging directory must be an update directory beside the target.",
            "安裝版暫存目錄必須是目標旁的更新目錄。",
        ),
        (
            "The installer failed. The previous installation was restored.",
            "安裝程式失敗。已還原先前的安裝。",
        ),
        (
            "Cannot back up uninstall registration.",
            "無法備份解除安裝登錄資訊。",
        ),
        (
            "Cannot restore uninstall registration.",
            "無法還原解除安裝登錄資訊。",
        ),
        ("Update preparation timed out.", "更新準備逾時。"),
        ("Update helper stopped unexpectedly.", "更新助手意外停止。"),
        (
            "Cannot locate Windows PowerShell.",
            "找不到 Windows PowerShell。",
        ),
        (
            "Cannot locate the executable directory.",
            "找不到程式目錄。",
        ),
        (
            "The portable staging directory must be an update directory beside the target.",
            "可攜版暫存目錄必須位於目標程式旁的更新目錄中。",
        ),
        (
            "The portable package must contain exactly one root winroll.exe.",
            "可攜版更新套件的根目錄必須包含且僅包含一個 winroll.exe。",
        ),
        (
            "The portable package does not contain a Windows executable.",
            "可攜版更新套件不包含 Windows 執行檔。",
        ),
        (
            "The portable package does not contain an AMD64 PE32+ executable.",
            "可攜版更新套件不包含 AMD64 PE32+ 執行檔。",
        ),
        (
            "The updated executable exited before startup completed.",
            "更新後的程式在啟動完成前結束。",
        ),
        (
            "The updated executable did not confirm startup.",
            "更新後的程式未確認啟動成功。",
        ),
        (
            "Recovering windows before updating...\nRetry recovery or cancel to keep WinRoll running.",
            "正在還原視窗以便更新...\n請重試還原，或取消以保持 WinRoll 執行。",
        ),
        (
            "Installing update and restarting WinRoll...",
            "正在安裝更新並重新啟動 WinRoll...",
        ),
        (
            "Could not install the update.\n\n{error}",
            "無法安裝更新。\n\n{error}",
        ),
        (
            "Update installation stopped unexpectedly.",
            "更新安裝意外停止。",
        ),
        ("Portable update failed.", "可攜版更新失敗。"),
        (
            "The previous version was restored. Please try the update again.",
            "已還原先前的版本。請重試更新。",
        ),
        (
            "The previous executable is saved at:",
            "先前的執行檔儲存在：",
        ),
        ("&Update now", "立即更新(&U)"),
        (
            "Could not download the update.\n\n{error}",
            "無法下載更新。\n\n{error}",
        ),
        (
            "Downloading update: {percent}% ({bytes} bytes)",
            "正在下載更新：{percent}%（{bytes} 位元組）",
        ),
        (
            "Downloading update... ({bytes} bytes)",
            "正在下載更新...（{bytes} 位元組）",
        ),
        ("Verifying update package...", "正在驗證更新套件..."),
        (
            "Update {version} verified and staged.\nYour installation has not changed.\nClosing this window discards the package.\n\n{path}",
            "更新 {version} 已驗證並暫存。\n目前安裝未變更。\n關閉此視窗將捨棄更新套件。\n\n{path}",
        ),
        (
            "Update package has no SHA-256 digest.",
            "更新套件沒有 SHA-256 摘要。",
        ),
        (
            "Update package has an invalid SHA-256 digest.",
            "更新套件的 SHA-256 摘要無效。",
        ),
        (
            "Update package SHA-256 does not match.",
            "更新套件的 SHA-256 摘要不符。",
        ),
        (
            "No matching update package was found.",
            "找不到相符的更新套件。",
        ),
        (
            "Update download stopped unexpectedly.",
            "更新下載意外停止。",
        ),
        ("Update check stopped unexpectedly.", "更新檢查意外停止。"),
        ("Update canceled.", "更新已取消。"),
        ("Close", "關閉"),
        ("Version {version}", "版本 {version}"),
        ("Created by Kin Tam", "作者：Kin Tam"),
        ("About WinRoll RS", "關於 WinRoll RS"),
        ("&Check for update...", "檢查更新(&C)..."),
        ("&Update available...", "有可用更新(&U)..."),
        ("WinRoll RS - Updates", "WinRoll RS - 更新"),
        ("Checking for updates...", "正在檢查更新..."),
        ("You're up to date.", "已是最新版本。"),
        ("Update available: {version}", "有可用更新：{version}"),
        (
            "Could not check for updates.\n\n{error}",
            "無法檢查更新。\n\n{error}",
        ),
        ("&Retry", "重試(&R)"),
        ("Cancel", "取消"),
        ("Cannot open the update window", "無法開啟更新視窗"),
        ("WinRoll RS - Options", "WinRoll RS - 選項"),
        ("WinRoll RS Options", "WinRoll RS 選項"),
        (
            "&Automatically start with Windows",
            "隨 Windows 自動啟動(&A)",
        ),
        ("&Ignore middle mouse button", "忽略滑鼠中鍵(&I)"),
        ("&Sound effects", "音效(&S)"),
        ("As &icon", "顯示為圖示(&I)"),
        ("As &menu", "顯示為選單項目(&M)"),
        ("Minimize to tray", "最小化至通知區域"),
        ("&Transparency", "透明度(&T)"),
        ("Transparency", "透明度"),
        (
            "{percent}% (0% opaque, 100% invisible)",
            "{percent}%（0% 不透明，100% 不可見）",
        ),
        (
            "Invisible windows: choose Exit in the tray to restore.",
            "視窗不可見時，請在通知區域選單中選擇「結束」以還原。",
        ),
        ("&Language", "語言(&L)"),
        ("System default", "跟隨系統"),
        ("(none)", "（無）"),
        ("(untitled)", "（無標題）"),
        ("&Minimized", "已最小化(&M)"),
        ("&Enable", "啟用(&E)"),
        ("&Retry unroll all", "重試展開所有視窗(&R)"),
        ("&Unroll all", "展開所有視窗(&U)"),
        ("&Options...", "選項(&O)..."),
        ("&About...", "關於(&A)..."),
        ("E&xit", "結束(&X)"),
        ("Recovery needed: {name}", "需要還原：{name}"),
        (
            "WinRoll RS - unroll pending; retry Unroll all or Exit",
            "WinRoll RS - 等待展開；請重試「展開所有視窗」或「結束」",
        ),
        ("WinRoll RS - paused", "WinRoll RS - 已暫停"),
        ("WinRoll RS - enabled", "WinRoll RS - 已啟用"),
        (
            "Cannot access the Windows setting.\n\n{error}",
            "無法存取 Windows 設定。\n\n{error}",
        ),
        (
            "Cannot read own integrity level",
            "無法讀取程式的完整性層級",
        ),
        (
            "Run WinRoll RS without administrator privileges",
            "請勿以系統管理員身分執行 WinRoll RS",
        ),
        (
            "Cannot enable per-monitor DPI awareness",
            "無法啟用每個螢幕的 DPI 感知",
        ),
        (
            "Cannot create WinRoll RS mutex",
            "無法建立 WinRoll RS 互斥鎖",
        ),
        (
            "Another WinRoll RS controller is already running",
            "另一個 WinRoll RS 執行個體正在執行",
        ),
        ("Already initialized", "已初始化"),
        (
            "Cannot create the WinRoll RS tray icon",
            "無法建立 WinRoll RS 通知區域圖示",
        ),
        ("Cannot install mouse hook", "無法安裝滑鼠攔截程序"),
        ("Window worker panicked", "視窗工作執行緒異常終止"),
        (
            "Saved minimize as menu setting must be 0 or 1.",
            "儲存的最小化選單設定必須為 0 或 1。",
        ),
        (
            "Saved ignore middle mouse button setting must be 0 or 1.",
            "儲存的忽略滑鼠中鍵設定必須為 0 或 1。",
        ),
        (
            "Saved transparency must be between 0 and 100 in steps of 10.",
            "儲存的透明度必須介於 0 到 100，且為 10 的倍數。",
        ),
        (
            "Transparency must be between 0 and 100 in steps of 10.",
            "透明度必須介於 0 到 100，且為 10 的倍數。",
        ),
        (
            "The executable path is too long for Windows startup. Move WinRoll RS to a shorter path.",
            "程式路徑太長，無法隨 Windows 啟動。請將 WinRoll RS 移至較短的路徑。",
        ),
    ],
};
