# Installs the built Leftover-Setup.exe as a user would, opens the app and photographs the desktop,
# then uninstalls it. Fails if any of that does. Run by .github/workflows/windows.yml.
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Dpi { [DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); }
'@
[void][Dpi]::SetProcessDPIAware()

function Save-Screen($name) {
    $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $bitmap = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bitmap)
    $g.CopyFromScreen($b.X, $b.Y, 0, 0, $bitmap.Size)
    $bitmap.Save((Join-Path (Resolve-Path $Out) "$name.png"))
    $g.Dispose(); $bitmap.Dispose()
}

function Start-App($why, [string[]]$arguments = @()) {
    $p = if ($arguments) { Start-Process $exe $arguments -PassThru } else { Start-Process $exe -PassThru }
    Start-Sleep 8
    if ($p.HasExited) { throw "Leftover exited ($($p.ExitCode)): $why" }
    $p
}

function Stop-App($p) {
    Stop-Process -Id $p.Id -Force
    $p.WaitForExit()
    Start-Sleep 1
}

$install = Start-Process $Setup '/S' -PassThru -Wait
if ($install.ExitCode) { throw "installer: $($install.ExitCode)" }
$dir = Join-Path $env:LOCALAPPDATA 'Leftover'
$exe = Join-Path $dir 'leftover.exe'
if (!(Test-Path $exe)) { throw "not installed at $exe" }

# As a user first opens it, with none of the tools signed in
$app = Start-App 'first run'
Save-Screen 'first-run'
Stop-App $app

foreach ($look in @(@('en', 'light'), @('tr', 'dark'))) {
    $env:LEFTOVER_DEMO = '1'; $env:LEFTOVER_LANG = $look[0]; $env:LEFTOVER_THEME = $look[1]
    $app = Start-App "demo $look"
    Save-Screen "panel-$($look -join '-')"
    # A second start hands over to the first one and leaves
    $second = Start-Process $exe '--settings' -PassThru
    if (!$second.WaitForExit(10000)) { throw 'a second copy kept running' }
    Start-Sleep 4
    Save-Screen "settings-$($look -join '-')"
    Stop-App $app
}
$env:LEFTOVER_DEMO = $null

$data = Join-Path $env:APPDATA 'leftover'
$doctor = Start-Process $exe 'doctor' -PassThru -Wait
if ($doctor.ExitCode -or !(Test-Path "$data/doctor.log")) { throw 'doctor left no report' }
Get-ChildItem $data | Format-Table Name, Length
Get-ChildItem $data -Filter *.log | ForEach-Object { "== $($_.Name)"; Get-Content $_ }
if (Select-String -Path "$data/*.log" -Pattern 'PANIC' -Quiet) { throw 'the app panicked' }

$remove = Start-Process (Join-Path $dir 'uninstall.exe') '/S' -PassThru -Wait
Start-Sleep 5
if (Test-Path $exe) { throw "still installed after uninstall ($($remove.ExitCode))" }
