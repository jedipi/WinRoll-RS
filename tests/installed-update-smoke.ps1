param()
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{4A9106DA-A87A-4CD2-8BD8-2177786DA580}_is1'
$menuDir = Join-Path ([Environment]::GetFolderPath('StartMenu')) 'Programs\WinRoll RS'
if ((Test-Path -LiteralPath $uninstallKey) -or (Test-Path -LiteralPath $menuDir)) {
    throw 'An existing WinRoll RS installation or Start menu folder must not be changed by this test.'
}
$root = Join-Path $repo ('target\installed smoke '' ' + [Guid]::NewGuid().ToString('N'))
$source = Get-Content -LiteralPath (Join-Path $repo 'src\updates\installed.rs') -Raw
$helper = [regex]::Match($source, '(?s)const HELPER: &str = r#"(.*?)"#;').Groups[1].Value
if (!$helper) { throw 'Cannot find the production installed helper.' }
$compiler = Join-Path $env:SystemRoot 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$processes = @()
$ownsMetadata = $false
$ownsMenu = $false
function Wait-Until($Test, $Description, $Seconds = 20) {
    $deadline = [DateTime]::UtcNow.AddSeconds($Seconds)
    while (!(& $Test)) {
        if ([DateTime]::UtcNow -ge $deadline) { throw "Timed out: $Description" }
        Start-Sleep -Milliseconds 50
    }
}
function Remove-FixtureMenu {
    # Explorer can briefly lock shortcuts while inspecting new Start menu entries.
    Wait-Until {
        try {
            if (Test-Path -LiteralPath $menuDir) { Remove-Item -LiteralPath $menuDir -Recurse -Force }
            return $true
        } catch { return $false }
    } 'fixture shortcut cleanup'
}
function Registry-State([string]$Path) {
    if (!(Test-Path -LiteralPath $Path)) { return 'absent' }
    $keys = @((Get-Item -LiteralPath $Path)) + @(Get-ChildItem -LiteralPath $Path -Recurse)
    return (@(foreach ($key in $keys) {
        foreach ($name in ($key.GetValueNames() | Sort-Object)) {
            @($key.Name, $name, [string]$key.GetValueKind($name), $key.GetValue($name)) | ConvertTo-Json -Compress
        }
    }) -join "`n")
}
$settingsBefore = Registry-State 'HKCU:\Software\WinRoll RS'
$startupBefore = Registry-State 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class InstalledSmokeWindow {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
}
'@
try {
    foreach ($mode in @('success', 'nonzero', 'reboot', 'startup', 'unconfirmed', 'running-refusal', 'invalid-stage')) {
        $case = Join-Path $root $mode
        $install = Join-Path $case 'installation'
        $stage = Join-Path $install '.winroll-update-smoke'
        New-Item -ItemType Directory -Path $stage -Force | Out-Null
        $target = Join-Path $install 'winroll.exe'
        $archive = Join-Path $stage 'setup.exe'
        $originalMarker = Join-Path $case 'original-started.txt'
        $updatedMarker = Join-Path $case 'updated-started.txt'
        $setupMarker = Join-Path $case 'setup-started.txt'
        foreach ($kind in @('original', 'updated')) {
            $output = if ($kind -eq 'original') { $target } else { Join-Path $case 'updated.exe' }
            $marker = if ($kind -eq 'original') { $originalMarker } else { $updatedMarker }
            $signal = if ($kind -eq 'updated' -and $mode -eq 'success') { 'File.WriteAllText(Environment.GetEnvironmentVariable("WINROLL_UPDATE_STATUS"), "ready");' } else { '' }
            $sleep = if ($kind -eq 'updated' -and $mode -eq 'startup') { '' } else { 'System.Threading.Thread.Sleep(60000);' }
            $mutex = if ($kind -eq 'original' -and $mode -eq 'running-refusal') { 'var guard = new System.Threading.Mutex(false, @"Local\WinRoll-RS.Experiment");' } else { '' }
            $keepMutex = if ($mutex) { 'GC.KeepAlive(guard);' } else { '' }
            $cs = Join-Path $case "$kind.cs"
            Set-Content -LiteralPath $cs -Value @"
using System;
using System.IO;
class Program { static void Main() { $mutex File.AppendAllText(@"$marker", "started\n"); $signal $sleep $keepMutex } }
"@
            & $compiler /nologo /platform:x64 /target:winexe "/out:$output" $cs
            if ($LASTEXITCODE -ne 0) { throw 'Smoke application compilation failed.' }
        }
        $oldHash = (Get-FileHash -LiteralPath $target).Hash
        $newHash = (Get-FileHash -LiteralPath (Join-Path $case 'updated.exe')).Hash
        New-Item -ItemType Directory -Path (Join-Path $install 'nested') | Out-Null
        Set-Content -LiteralPath (Join-Path $install 'README.md') -Value 'old documentation'
        Set-Content -LiteralPath (Join-Path $install 'nested\notice.txt') -Value 'old nested notice'
        Set-Content -LiteralPath (Join-Path $install 'unins000.dat') -Value 'old uninstall data'
        New-Item -Path $uninstallKey -Force | Out-Null
        $ownsMetadata = $true
        New-ItemProperty -LiteralPath $uninstallKey -Name DisplayVersion -Value 'old' -PropertyType String | Out-Null
        New-ItemProperty -LiteralPath $uninstallKey -Name InstallLocation -Value $install -PropertyType String | Out-Null
        New-Item -ItemType Directory -Path $menuDir -Force | Out-Null
        $ownsMenu = $true
        foreach ($name in @('WinRoll RS.lnk', 'Uninstall WinRoll RS.lnk')) { Set-Content -LiteralPath (Join-Path $menuDir $name) -Value 'old shortcut' }
        $registryBefore = Registry-State $uninstallKey
        $exitCode = if ($mode -in @('nonzero', 'running-refusal')) { 42 } elseif ($mode -eq 'reboot') { 3010 } else { 0 }
        $refusal = if ($mode -eq 'running-refusal') { @"
        if (args.Length > 0) {
            System.Diagnostics.Process.Start(@"$target");
            while (File.ReadAllLines(@"$originalMarker").Length < 2) { System.Threading.Thread.Sleep(50); }
            return 42;
        }
"@ } else { '' }
        $setupCs = Join-Path $case 'setup.cs'
        Set-Content -LiteralPath $setupCs -Value @"
using System;
using System.IO;
using Microsoft.Win32;
class Program {
    static int Main(string[] args) {
        File.WriteAllText(@"$setupMarker", String.Join("\n", args));
        $refusal
        File.Copy(@"$(Join-Path $case 'updated.exe')", @"$target", true);
        File.WriteAllText(@"$(Join-Path $install 'README.md')", "new documentation");
        File.Delete(@"$(Join-Path $install 'nested\notice.txt')");
        File.WriteAllText(@"$(Join-Path $install 'added.txt')", "new file");
        File.WriteAllText(@"$(Join-Path $install 'unins000.dat')", "new uninstall data");
        using (var key = Registry.CurrentUser.CreateSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\{4A9106DA-A87A-4CD2-8BD8-2177786DA580}_is1")) {
            key.SetValue("DisplayVersion", "new"); key.SetValue("AddedValue", 1);
        }
        File.WriteAllText(@"$(Join-Path $menuDir 'WinRoll RS.lnk')", "new shortcut");
        File.Delete(@"$(Join-Path $menuDir 'Uninstall WinRoll RS.lnk')");
        return $exitCode;
    }
}
"@
        & $compiler /nologo /platform:x64 /target:winexe "/out:$archive" $setupCs
        if ($LASTEXITCODE -ne 0) { throw 'Smoke setup compilation failed.' }
        $script = Join-Path $stage 'install.ps1'
        Set-Content -LiteralPath $script -Value $helper -Encoding UTF8
        [IO.File]::WriteAllText((Join-Path $stage 'messages.txt'), "The updated executable did not confirm startup.`t更新后的程序未确认启动。`nAnother WinRoll RS controller is already running`t另一个 WinRoll RS 控制程序已在运行`n")
        $old = Start-Process -FilePath $target -PassThru -WindowStyle Hidden
        $processes += $old
        Wait-Until { Test-Path -LiteralPath $originalMarker } 'old fixture startup'
        $suppliedStage = if ($mode -eq 'invalid-stage') { $case } else { $stage }
        $start = [Diagnostics.ProcessStartInfo]::new('powershell.exe')
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.RedirectStandardError = $true
        foreach ($arg in @('-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-File',$script,$target,$archive,$suppliedStage,[string]$old.Id,'installed smoke failure','Previous version restored.','Previous installation saved at:','english','Installing smoke update...')) { $start.ArgumentList.Add($arg) }
        $worker = [Diagnostics.Process]::Start($start)
        $processes += $worker
        $errorFile = Join-Path $suppliedStage 'error'
        if ($mode -eq 'invalid-stage') {
            Wait-Until { (Test-Path -LiteralPath $errorFile) -or $worker.HasExited } 'invalid stage rejection'
            if (!(Test-Path -LiteralPath $errorFile) -or
                (Get-Content -LiteralPath $errorFile -Raw) -notlike '*staging directory*' -or
                (Test-Path -LiteralPath (Join-Path $suppliedStage 'ready'))) { throw 'Invalid staging was not rejected before handoff.' }
            if ($old.HasExited -or (Test-Path -LiteralPath $setupMarker) -or (Get-FileHash -LiteralPath $target).Hash -ne $oldHash) { throw 'Invalid staging affected the old installation.' }
            $old.Kill(); $old.WaitForExit()
        } else {
            Wait-Until { Test-Path -LiteralPath (Join-Path $stage 'ready') } 'helper readiness'
            Start-Sleep -Milliseconds 300
            if ((Test-Path -LiteralPath $setupMarker) -or (Get-FileHash -LiteralPath $target).Hash -ne $oldHash) { throw 'Setup began before its predecessor exited.' }
            $old.Kill(); $old.WaitForExit()
            Wait-Until { Test-Path -LiteralPath $setupMarker } 'setup invocation'
            $setupArguments = Get-Content -LiteralPath $setupMarker
            foreach ($arg in @('/WINROLLUPDATE','/SILENT','/NOCANCEL','/NORESTART','/SP-','/SUPPRESSMSGBOXES','/RESTARTEXITCODE=3010',"/DIR=$install",'/LANG=english')) {
                if ($setupArguments -notcontains $arg) { throw "Missing setup argument: $arg" }
            }
            if ($mode -eq 'success') {
                Wait-Until { $worker.HasExited } 'successful helper exit'
                if (!(Test-Path -LiteralPath $updatedMarker) -or (Get-FileHash -LiteralPath $target).Hash -ne $newHash -or (Test-Path -LiteralPath $stage)) { throw 'Success did not restart and clean staging.' }
            } elseif ($mode -eq 'unconfirmed') {
                Wait-Until { Test-Path -LiteralPath $errorFile } 'unconfirmed startup timeout' 45
                $backup = Join-Path $stage 'previous'
                if ((Get-FileHash -LiteralPath (Join-Path $backup 'winroll.exe')).Hash -ne $oldHash -or
                    !(Test-Path -LiteralPath (Join-Path $backup 'nested\notice.txt')) -or
                    (Get-Content -LiteralPath (Join-Path $backup 'README.md') -Raw).Trim() -ne 'old documentation' -or
                    (Get-Content -LiteralPath (Join-Path $backup 'unins000.dat') -Raw).Trim() -ne 'old uninstall data' -or
                    (Get-Content -LiteralPath (Join-Path $stage 'uninstall.reg') -Raw) -notlike '*"DisplayVersion"="old"*' -or
                    (Get-Content -LiteralPath (Join-Path $stage 'shortcuts\WinRoll RS.lnk') -Raw).Trim() -ne 'old shortcut' -or
                    (Get-Content -LiteralPath (Join-Path $stage 'shortcuts\Uninstall WinRoll RS.lnk') -Raw).Trim() -ne 'old shortcut' -or
                    (Get-FileHash -LiteralPath $target).Hash -ne $newHash -or
                    !(Get-Process -Name winroll -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $target })) { throw 'Unconfirmed startup lost its backup or terminated the live replacement.' }
                $reported = Get-Content -LiteralPath $errorFile -Raw -Encoding UTF8
                if ($reported -notlike '*更新后的程序未确认启动。*' -or $reported -notlike "*Previous installation saved at: $backup*") { throw 'Unconfirmed startup did not report the localized error and preserved backup.' }
                if ((Get-Content -LiteralPath $originalMarker).Count -ne 1) { throw 'Unconfirmed startup restarted the predecessor.' }
            } else {
                Wait-Until { Test-Path -LiteralPath $errorFile } 'failed update reporting' 45
                if ((Get-FileHash -LiteralPath $target).Hash -ne $oldHash -or
                    (Get-Content -LiteralPath (Join-Path $install 'README.md') -Raw).Trim() -ne 'old documentation' -or
                    !(Test-Path -LiteralPath (Join-Path $install 'nested\notice.txt')) -or
                    (Test-Path -LiteralPath (Join-Path $install 'added.txt')) -or
                    (Get-Content -LiteralPath (Join-Path $install 'unins000.dat') -Raw).Trim() -ne 'old uninstall data' -or
                    (Registry-State $uninstallKey) -ne $registryBefore) { throw 'Failed update did not restore the complete installation and registry.' }
                foreach ($name in @('WinRoll RS.lnk', 'Uninstall WinRoll RS.lnk')) {
                    $shortcutContent = (Get-Content -LiteralPath (Join-Path $menuDir $name) -Raw).Trim()
                    if ($shortcutContent -ne 'old shortcut') { throw "Rollback did not restore $name ($mode): $shortcutContent. $(Get-Content -LiteralPath $errorFile -Raw)" }
                }
                if ($mode -eq 'running-refusal') {
                    if ((Get-Content -LiteralPath $originalMarker).Count -ne 2 -or
                        !(Get-Process -Name winroll -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $target }) -or
                        (Get-Content -LiteralPath $errorFile -Raw -Encoding UTF8) -notlike '*另一个 WinRoll RS 控制程序已在运行*') { throw 'Running-app refusal deleted files, killed the relaunched controller or missed its localized error.' }
                } elseif ((Get-Content -LiteralPath $originalMarker).Count -ne 1) { throw 'Failed installed update automatically restarted the predecessor.' }
                if ($mode -in @('nonzero', 'reboot', 'running-refusal') -and (Test-Path -LiteralPath $updatedMarker)) { throw 'Failed setup launched the partly updated application.' }
            }
        }
        [InstalledSmokeWindow]::PostMessage([InstalledSmokeWindow]::FindWindow($null, 'installed smoke failure'), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
        if (!$worker.WaitForExit(1000)) { $worker.Kill(); $worker.WaitForExit() }
        Get-Process -Name winroll -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $target } | Stop-Process -Force
        Remove-Item -LiteralPath $uninstallKey -Recurse -Force
        Remove-FixtureMenu
        $ownsMetadata = $false
        $ownsMenu = $false
    }
    if ((Registry-State 'HKCU:\Software\WinRoll RS') -ne $settingsBefore -or
        (Registry-State 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run') -ne $startupBefore) { throw 'Update smoke changed user settings or startup registration.' }
    'PASS: installed update waits for its predecessor, forwards setup flags and language, restarts only confirmed successful setup, restores files/uninstall metadata/shortcuts on failure, preserves an unconfirmed live replacement and its complete backup, protects a relaunched controller during refused setup, reports localized errors, rejects invalid staging, and preserves settings/startup.'
} finally {
    foreach ($process in $processes) { if (!$process.HasExited) { $process.Kill(); $process.WaitForExit() } }
    Get-Process -Name winroll -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($root + '\', [StringComparison]::OrdinalIgnoreCase) } | Stop-Process -Force
    if ($ownsMetadata -and (Test-Path -LiteralPath $uninstallKey)) { Remove-Item -LiteralPath $uninstallKey -Recurse -Force }
    if ($ownsMenu) { Remove-FixtureMenu }
    $resolved = [IO.Path]::GetFullPath($root)
    if (!$resolved.StartsWith([IO.Path]::GetFullPath((Join-Path $repo 'target')) + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'Unsafe smoke cleanup path.' }
    if (Test-Path -LiteralPath $resolved) { Remove-Item -LiteralPath $resolved -Recurse -Force }
}
