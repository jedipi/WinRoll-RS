param([string]$SetupPath, [string]$UpdateSetupPath)

$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
if (!$SetupPath) {
    $version = (Select-String -LiteralPath (Join-Path $repo 'Cargo.toml') -Pattern '^version = "([^"]+)"$').Matches.Groups[1].Value
    $SetupPath = Join-Path $repo "target\public-release\winroll-$version-x64-setup.exe"
}
$SetupPath = (Resolve-Path -LiteralPath $SetupPath).Path
if (!$UpdateSetupPath) { $UpdateSetupPath = $SetupPath }
$UpdateSetupPath = (Resolve-Path -LiteralPath $UpdateSetupPath).Path
$installDir = Join-Path $repo ("target\installer-smoke-" + [guid]::NewGuid().ToString('N'))
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{4A9106DA-A87A-4CD2-8BD8-2177786DA580}_is1'
$menuDir = Join-Path ([Environment]::GetFolderPath('StartMenu')) 'Programs\WinRoll RS'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$settingsKey = 'HKCU:\Software\WinRoll RS'
function Read-Preferences {
    if (!(Test-Path -LiteralPath $settingsKey)) { return '' }
    $key = Get-Item -LiteralPath $settingsKey
    return ConvertTo-Json -Compress -InputObject @($key.GetValueNames() | Sort-Object | ForEach-Object {
        @{ Name = $_; Kind = [string]$key.GetValueKind($_); Value = $key.GetValue($_) }
    })
}
$preferences = Read-Preferences
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run this test without administrator privileges.'
}
if ((Test-Path -LiteralPath $uninstallKey) -or (Test-Path -LiteralPath $menuDir)) {
    throw 'An existing WinRoll RS installation or Start menu folder must not be changed by this test.'
}
if ($null -ne (Get-ItemProperty -LiteralPath $runKey -Name 'WinRoll RS' -ErrorAction SilentlyContinue)) {
    throw 'An existing WinRoll RS startup preference must not be changed by this test.'
}
$running = $null
if ([Threading.Mutex]::TryOpenExisting('Local\WinRoll-RS.Experiment', [ref]$running)) {
    $running.Dispose()
    throw 'Exit WinRoll RS through its tray before testing the installer.'
}
function Invoke-Installer([string]$Path, [string[]]$Arguments) {
    $process = Start-Process -FilePath $Path -ArgumentList $Arguments -WindowStyle Hidden -Wait -PassThru
    return $process.ExitCode
}
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class InstalledSmokeWindows {
    public delegate bool Callback(IntPtr h, IntPtr p);
    [DllImport("user32.dll")] static extern bool EnumWindows(Callback cb, IntPtr p);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    public static Dictionary<int, IntPtr> Trays() {
        var windows = new Dictionary<int, IntPtr>();
        EnumWindows((h,p) => { var s = new StringBuilder(256); GetClassName(h,s,256);
            if (s.ToString() == "WinRollTray") { uint pid; GetWindowThreadProcessId(h,out pid); windows[(int)pid] = h; }
            return true; }, IntPtr.Zero);
        return windows;
    }
}
'@
function Wait-Until($Test, $Description) {
    $deadline = [DateTime]::UtcNow.AddSeconds(60)
    while (!(& $Test)) {
        if ([DateTime]::UtcNow -ge $deadline) { throw "Timed out: $Description" }
        Start-Sleep -Milliseconds 50
    }
}
$quiet = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')
$setupArgs = $quiet + @('/SP-', "/DIR=`"$installDir`"")
$uninstaller = Join-Path $installDir 'unins000.exe'
$target = Join-Path $installDir 'winroll.exe'
$worker = $null
try {
    $mutex = [Threading.Mutex]::new($false, 'Local\WinRoll-RS.Experiment')
    try {
        if ((Invoke-Installer $SetupPath $setupArgs) -eq 0 -or (Test-Path -LiteralPath $uninstallKey)) {
            throw 'Setup did not reject the running-app mutex.'
        }
    } finally { $mutex.Dispose() }
    if ((Invoke-Installer $SetupPath $setupArgs) -ne 0) { throw 'Installation failed.' }
    $entry = Get-ItemProperty -LiteralPath $uninstallKey
    if ($entry.DisplayName -notlike 'WinRoll RS*' -or $entry.InstallLocation.TrimEnd('\') -ne $installDir) {
        throw 'Per-user uninstall registration is incorrect.'
    }
    foreach ($name in @('WinRoll RS.lnk', 'Uninstall WinRoll RS.lnk')) {
        if (!(Test-Path -LiteralPath (Join-Path $menuDir $name))) { throw "Missing shortcut: $name" }
    }
    foreach ($line in Get-Content -LiteralPath (Join-Path $installDir 'SHA256SUMS.txt')) {
        $expected, $name = $line -split '  ', 2
        if ((Get-FileHash -LiteralPath (Join-Path $installDir $name)).Hash.ToLowerInvariant() -ne $expected) {
            throw "Installed file hash mismatch: $name"
        }
    }
    $selfTest = Start-Process -FilePath (Join-Path $installDir 'winroll.exe') -ArgumentList '--self-test' -WindowStyle Hidden -Wait -PassThru -RedirectStandardOutput "$installDir-self-test.log" -RedirectStandardError "$installDir-self-test-error.log"
    if ($selfTest.ExitCode -ne 0) { throw 'Installed executable native self-test failed.' }
    if ((Invoke-Installer $SetupPath $setupArgs) -ne 0) { throw 'Reinstallation failed.' }
    $updateArgs = $quiet + @('/SP-', '/WINROLLUPDATE', '/NOCANCEL', '/RESTARTEXITCODE=3010', "/DIR=`"$installDir`"")
    $priorHash = (Get-FileHash -LiteralPath (Join-Path $installDir 'winroll.exe')).Hash
    $wrongDir = "$installDir-wrong"
    if ((Invoke-Installer $UpdateSetupPath ($quiet + @('/SP-', '/WINROLLUPDATE', "/DIR=`"$wrongDir`""))) -eq 0 -or
        (Test-Path -LiteralPath $wrongDir) -or
        (Get-FileHash -LiteralPath (Join-Path $installDir 'winroll.exe')).Hash -ne $priorHash) {
        throw 'Update accepted a directory other than the registered installation.'
    }
    $mutex = [Threading.Mutex]::new($false, 'Local\WinRoll-RS.Experiment')
    try {
        if ((Invoke-Installer $UpdateSetupPath $updateArgs) -eq 0 -or
            (Get-FileHash -LiteralPath (Join-Path $installDir 'winroll.exe')).Hash -ne $priorHash) {
            throw 'Update did not preserve the prior installation while the app mutex exists.'
        }
    } finally { $mutex.Dispose() }
    $startup = '"' + (Join-Path $installDir 'winroll.exe') + '"'
    New-Item -Path $runKey -Force | Out-Null
    New-ItemProperty -LiteralPath $runKey -Name 'WinRoll RS' -Value $startup -PropertyType String -Force | Out-Null
    $stage = Join-Path $installDir '.winroll-update-smoke'
    New-Item -ItemType Directory -Path $stage | Out-Null
    $archive = Join-Path $stage 'setup.exe'
    Copy-Item -LiteralPath $UpdateSetupPath -Destination $archive
    $source = Get-Content -LiteralPath (Join-Path $repo 'src\updates\installed.rs') -Raw
    $helper = [regex]::Match($source, '(?s)const HELPER: &str = r#"(.*?)"#;').Groups[1].Value
    if (!$helper) { throw 'Cannot find the production installed helper.' }
    $script = Join-Path $stage 'install.ps1'
    Set-Content -LiteralPath $script -Value $helper -Encoding UTF8
    $old = Start-Process -FilePath $target -WindowStyle Hidden -PassThru
    Wait-Until { [InstalledSmokeWindows]::Trays().ContainsKey($old.Id) } 'old installed tray startup'
    $start = [Diagnostics.ProcessStartInfo]::new('powershell.exe')
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    foreach ($arg in @('-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-File',$script,$target,$archive,$stage,[string]$old.Id,'Installed smoke error','Previous installation restored.','Backup saved at:','english','Installing WinRoll RS update...')) {
        $start.ArgumentList.Add($arg)
    }
    $worker = [Diagnostics.Process]::Start($start)
    Wait-Until { Test-Path -LiteralPath (Join-Path $stage 'ready') } 'installed helper readiness'
    if ($old.HasExited -or (Get-FileHash -LiteralPath $target).Hash -ne $priorHash) {
        throw 'Installed update changed the old image before normal Exit.'
    }
    [InstalledSmokeWindows]::PostMessage([InstalledSmokeWindows]::Trays()[$old.Id], 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
    Wait-Until { $old.HasExited } 'old normal Exit and mutex release'
    $script:replacement = $null
    Wait-Until {
        if (Test-Path -LiteralPath (Join-Path $stage 'error')) { throw (Get-Content -LiteralPath (Join-Path $stage 'error') -Raw) }
        foreach ($entry in [InstalledSmokeWindows]::Trays().GetEnumerator()) {
            $candidate = Get-Process -Id $entry.Key -ErrorAction SilentlyContinue
            if ($entry.Key -ne $old.Id -and $candidate -and $candidate.Path -eq $target) {
                $script:replacement = $candidate
                return $true
            }
        }
        $false
    } 'updated installed tray startup'
    Wait-Until { $worker.HasExited } 'installed helper successful cleanup'
    if (Test-Path -LiteralPath $stage) { throw 'Successful installed handoff left staging behind.' }
    [InstalledSmokeWindows]::PostMessage([InstalledSmokeWindows]::Trays()[$replacement.Id], 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
    Wait-Until { $replacement.HasExited } 'replacement normal Exit'
    foreach ($language in @('english', 'chinesesimplified', 'chinesetraditional')) {
        if ((Invoke-Installer $UpdateSetupPath ($updateArgs + "/LANG=$language")) -ne 0) { throw "Update failed: $language" }
        $entry = Get-ItemProperty -LiteralPath $uninstallKey
        $expectedVersion = (Get-Item -LiteralPath $UpdateSetupPath).VersionInfo.ProductVersion.Trim()
        if ($entry.InstallLocation.TrimEnd('\') -ne $installDir -or $entry.DisplayVersion -ne $expectedVersion) {
            throw 'Update changed the installation directory or failed to update uninstall version.'
        }
        if ((Get-ItemPropertyValue -LiteralPath $runKey -Name 'WinRoll RS') -ne $startup -or
            (Read-Preferences) -ne $preferences) { throw 'Update changed preferences or startup registration.' }
        foreach ($line in Get-Content -LiteralPath (Join-Path $installDir 'SHA256SUMS.txt')) {
            $expected, $name = $line -split '  ', 2
            if ((Get-FileHash -LiteralPath (Join-Path $installDir $name)).Hash.ToLowerInvariant() -ne $expected) {
                throw "Updated file hash mismatch: $name"
            }
        }
        foreach ($name in @('WinRoll RS.lnk', 'Uninstall WinRoll RS.lnk')) {
            if (!(Test-Path -LiteralPath (Join-Path $menuDir $name))) { throw "Updated shortcut missing: $name" }
        }
    }
    $mutex = [Threading.Mutex]::new($false, 'Local\WinRoll-RS.Experiment')
    try {
        if ((Invoke-Installer $uninstaller $quiet) -eq 0 -or !(Test-Path -LiteralPath (Join-Path $installDir 'winroll.exe'))) {
            throw 'Uninstall did not preserve files while the running-app mutex exists.'
        }
    } finally { $mutex.Dispose() }
    if ((Invoke-Installer $uninstaller $quiet) -ne 0) { throw 'Uninstall failed.' }
    if ((Test-Path -LiteralPath $uninstallKey) -or (Test-Path -LiteralPath $menuDir) -or
        (Test-Path -LiteralPath (Join-Path $installDir 'winroll.exe'))) {
        throw 'Uninstall left application files, shortcuts or registration behind.'
    }
    Write-Output 'PASS: per-user install, file hashes, native self-test, shortcuts, reinstall, actual installed helper/Inno/normal Exit/automatic tray restart, update in three languages, version/preferences/startup, running-app guards and uninstall cleanup.'
} finally {
    # Only request normal Exit from this disposable installation.
    foreach ($entry in [InstalledSmokeWindows]::Trays().GetEnumerator()) {
        $candidate = Get-Process -Id $entry.Key -ErrorAction SilentlyContinue
        if ($candidate -and $candidate.Path -eq $target) {
            [InstalledSmokeWindows]::PostMessage($entry.Value, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
            if (!$candidate.WaitForExit(5000)) { throw "Disposable WinRoll still needs recovery; preserved $installDir" }
        }
    }
    if ($worker -and !$worker.HasExited) { $worker.Kill(); $worker.WaitForExit() }
    if (Test-Path -LiteralPath $uninstaller) {
        Invoke-Installer $uninstaller $quiet | Out-Null
    }
}
