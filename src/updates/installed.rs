pub(super) const HELPER_ERRORS: &[&str] = &[
    "The installed staging directory must be an update directory beside the target.",
    "The installer failed. The previous installation was restored.",
    "The updated executable exited before startup completed.",
    "The updated executable did not confirm startup.",
    "The update package does not match this installation.",
    "Cannot back up uninstall registration.",
    "Cannot restore uninstall registration.",
    "Another WinRoll RS controller is already running",
];

pub(super) const HELPER: &str = r#"param($Target, $Archive, $Stage, [int]$ParentId, $ErrorTitle, $Restored, $SavedAt, $LanguageName, $ProgressText)
$ErrorActionPreference = 'Stop'
$ready = $false
$success = $false
$changed = $false
$next = $null
$form = $null
$backup = Join-Path $Stage 'previous'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{4A9106DA-A87A-4CD2-8BD8-2177786DA580}_is1'
$nativeKey = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{4A9106DA-A87A-4CD2-8BD8-2177786DA580}_is1'
$menu = Join-Path ([Environment]::GetFolderPath('StartMenu')) 'Programs\WinRoll RS'
$shortcuts = @('WinRoll RS.lnk', 'Uninstall WinRoll RS.lnk')
$messages = @{}
$catalog = Join-Path $Stage 'messages.txt'
if ([IO.File]::Exists($catalog)) {
    foreach ($line in [IO.File]::ReadAllLines($catalog)) {
        $pair = $line.Split([char]9, 2)
        if ($pair.Count -eq 2) { $messages[$pair[0]] = $pair[1] }
    }
}
function Error-Text($message) {
    if ($messages.ContainsKey($message)) { return $messages[$message] }
    return $message
}
function Restore-Installation {
    # A user may relaunch during setup; reserve the app mutex before touching its files.
    $created = $false
    $guard = [Threading.Mutex]::new($false, 'Local\WinRoll-RS.Experiment', [ref]$created)
    try {
        if (!$created) { throw 'Another WinRoll RS controller is already running' }
        # The registered target and stage were checked before handoff; never remove the backup.
        foreach ($file in Get-ChildItem -LiteralPath $directory -Force) {
            if ($file.FullName -ne $Stage) { Remove-Item -LiteralPath $file.FullName -Recurse -Force }
        }
        foreach ($file in Get-ChildItem -LiteralPath $backup -Force) {
            Copy-Item -LiteralPath $file.FullName -Destination $directory -Recurse -Force
        }
        if (Test-Path -LiteralPath $key) { Remove-Item -LiteralPath $key -Recurse -Force }
        $registry = Start-Process -FilePath "$env:SystemRoot\System32\reg.exe" -ArgumentList @('import',('"' + (Join-Path $Stage 'uninstall.reg') + '"')) -WindowStyle Hidden -Wait -PassThru
        if ($registry.ExitCode -ne 0) { throw 'Cannot restore uninstall registration.' }
        foreach ($name in $shortcuts) {
            $saved = Join-Path (Join-Path $Stage 'shortcuts') $name
            $targetLink = Join-Path $menu $name
            if (Test-Path -LiteralPath $saved) {
                Copy-Item -LiteralPath $saved -Destination $targetLink -Force
            } elseif (Test-Path -LiteralPath $targetLink) {
                Remove-Item -LiteralPath $targetLink -Force
            }
        }
    } finally { $guard.Dispose() }
}
try {
    $Stage = [IO.Path]::GetFullPath($Stage)
    $Target = [IO.Path]::GetFullPath($Target)
    $directory = [IO.Path]::GetDirectoryName($Target)
    if ([IO.Path]::GetDirectoryName($Stage) -ne $directory -or
        ![IO.Path]::GetFileName($Stage).StartsWith('.winroll-update-', [StringComparison]::Ordinal)) {
        throw 'The installed staging directory must be an update directory beside the target.'
    }
    $registered = (Get-ItemProperty -LiteralPath $key).InstallLocation.TrimEnd('\')
    if ([IO.Path]::GetFullPath($registered) -ne $directory) { throw 'The update package does not match this installation.' }
    Get-Item -LiteralPath $Archive -ErrorAction Stop | Out-Null
    $parent = [Diagnostics.Process]::GetProcessById($ParentId)
    $null = $parent.Handle
    Add-Type -AssemblyName System.Windows.Forms
    $form = New-Object Windows.Forms.Form
    $form.Text = 'WinRoll RS'
    $form.Width = 520
    $form.Height = 140
    $form.ControlBox = $false
    $form.StartPosition = 'CenterScreen'
    $label = New-Object Windows.Forms.Label
    $label.Text = $ProgressText
    $label.Dock = 'Fill'
    $label.TextAlign = 'MiddleCenter'
    $form.Controls.Add($label)
    $form.Add_FormClosing({ param($sender, $event) $event.Cancel = $true })
    # Capture a process handle before readiness, so Exit cannot race PID reuse.
    [IO.File]::WriteAllText((Join-Path $Stage 'ready'), 'ready')
    $ready = $true
    $form.Show()
    while (!$parent.WaitForExit(50)) { [Windows.Forms.Application]::DoEvents() }
    $parent.Dispose()
    New-Item -ItemType Directory -Path $backup | Out-Null
    foreach ($file in Get-ChildItem -LiteralPath $directory -Force) {
        if ($file.FullName -ne $Stage) { Copy-Item -LiteralPath $file.FullName -Destination $backup -Recurse -Force }
    }
    $registry = Start-Process -FilePath "$env:SystemRoot\System32\reg.exe" -ArgumentList @('export',$nativeKey,('"' + (Join-Path $Stage 'uninstall.reg') + '"'),'/y') -WindowStyle Hidden -Wait -PassThru
    if ($registry.ExitCode -ne 0) { throw 'Cannot back up uninstall registration.' }
    New-Item -ItemType Directory -Path (Join-Path $Stage 'shortcuts') | Out-Null
    foreach ($name in $shortcuts) {
        $link = Join-Path $menu $name
        if (Test-Path -LiteralPath $link) { Copy-Item -LiteralPath $link -Destination (Join-Path $Stage 'shortcuts') }
    }
    $changed = $true
    $setup = Start-Process -FilePath $Archive -ArgumentList @('/WINROLLUPDATE','/SILENT','/NOCANCEL','/SP-','/NORESTART','/SUPPRESSMSGBOXES','/RESTARTEXITCODE=3010',('/DIR="' + $directory + '"'),('/LANG=' + $LanguageName)) -PassThru
    while (!$setup.WaitForExit(50)) { [Windows.Forms.Application]::DoEvents() }
    if ($setup.ExitCode -ne 0) {
        Restore-Installation
        $changed = $false
        throw 'The installer failed. The previous installation was restored.'
    }
    $status = Join-Path $Stage 'startup'
    $env:WINROLL_UPDATE_STATUS = $status
    try {
        $next = Start-Process -FilePath $Target -WorkingDirectory $directory -WindowStyle Hidden -PassThru
    } finally { Remove-Item Env:\WINROLL_UPDATE_STATUS }
    $deadline = [DateTime]::UtcNow.AddSeconds(30)
    while ($true) {
        [Windows.Forms.Application]::DoEvents()
        if ([IO.File]::Exists($status)) {
            $result = [IO.File]::ReadAllText($status)
            if ($result -eq 'ready') { break }
            if ($result -eq 'failed') {
                if (!$next.HasExited) { $next.Kill(); $next.WaitForExit() }
                throw 'The updated executable exited before startup completed.'
            }
        }
        if ($next.WaitForExit(50)) { throw 'The updated executable exited before startup completed.' }
        if ([DateTime]::UtcNow -ge $deadline) { throw 'The updated executable did not confirm startup.' }
    }
    $success = $true
} catch {
    $message = Error-Text $_.Exception.Message
    if ($changed -and (!$next -or $next.HasExited)) {
        try { Restore-Installation; $message = "$Restored`n$message" }
        catch { $message += "`n$(Error-Text $_.Exception.Message)" }
    }
    if ($ready) {
        $message += "`n$SavedAt $backup"
        [IO.File]::WriteAllText((Join-Path $Stage 'error'), $message)
        if ($form) { $form.Hide() }
        [Windows.Forms.MessageBox]::Show($message, $ErrorTitle, 'OK', 'Error') | Out-Null
    } else {
        [IO.File]::WriteAllText((Join-Path $Stage 'error'), $message)
    }
} finally {
    if ($form) { $form.Dispose() }
    if ($success) { Remove-Item -LiteralPath $Stage -Recurse -Force -ErrorAction SilentlyContinue }
}
"#;
