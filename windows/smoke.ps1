# Installs the built Leftover-Setup.exe as a user would, opens the app and photographs the desktop,
# then uninstalls it. Fails if any of that does. Run by .github/workflows/windows.yml.
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Win {
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint x, uint y, uint data, UIntPtr extra);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
}
'@
[void][Win]::SetProcessDPIAware()

function Click($x, $y) {
    [void][Win]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 300
    [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep 2
}

function Assert-Panel([bool]$open, $when) {
    # WebView2's very first start on a machine takes a while
    $tries = if ($open) { 60 } else { 5 }
    while ($tries-- -and [Win]::IsWindowVisible([Win]::FindWindow([NullString]::Value, 'Leftover')) -ne $open) { Start-Sleep 1 }
    if ([Win]::IsWindowVisible([Win]::FindWindow([NullString]::Value, 'Leftover')) -ne $open) {
        Save-Screen 'failed'
        throw "$when, the panel should be $(if ($open) { 'open' } else { 'closed' })"
    }
}

# Clicks the first button on the screen whose name matches
function Click-Named($pattern) {
    $button = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
    $top = [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition)
    $names = foreach ($w in $top) {
        if ($w.Current.ClassName -notin 'Shell_TrayWnd', 'TopLevelWindowForOverflowXamlIsland', 'NotifyIconOverflowWindow') { continue }
        foreach ($b in $w.FindAll('Descendants', $button)) {
            if ($b.Current.Name -match $pattern -and !$b.Current.BoundingRectangle.IsEmpty) {
                $r = $b.Current.BoundingRectangle
                Click ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2))
                return
            }
            $b.Current.Name
        }
    }
    Save-Screen 'failed'
    throw "no button like '$pattern' among: $($names -join ' | ')"
}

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
Assert-Panel $true 'After the first start'
Start-Sleep 1
Save-Screen 'first-run'
$b = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
Click ($b.Right - 100) ($b.Bottom - 60)
Assert-Panel $true 'After a click inside it'
Click 8 8
Assert-Panel $false 'After a click elsewhere'
Click-Named 'Show Hidden Icons'
Save-Screen 'tray'
Click-Named '^Leftover'
Assert-Panel $true 'After a click on the tray icon'
Save-Screen 'from-tray'

# A tool that starts being used while the panel is open. WorkBuddy's database needs no account.
$db = Join-Path $env:USERPROFILE '.workbuddy/workbuddy.db'
New-Item -ItemType Directory -Force (Split-Path $db) | Out-Null
@'
import sqlite3, sys, time
c = sqlite3.connect(sys.argv[1])
c.execute("CREATE TABLE session_usage(session_id TEXT, used INTEGER, size INTEGER, updated_at INTEGER, credit_json TEXT)")
c.execute("INSERT INTO session_usage VALUES ('s1', 84000, 200000, ?, '{\"t1\": 1.5}')", (int(time.time() * 1000),))
c.commit()
'@ | python - $db
if ($LASTEXITCODE) { throw 'no sample database' }
$r = New-Object Win+Rect
[void][Win]::GetWindowRect([Win]::FindWindow([NullString]::Value, 'Leftover'), [ref]$r)
Click ([int](($r.Left + $r.Right) / 2)) ($r.Bottom - 22)   # Refresh
Start-Sleep 3
Save-Screen 'reading'
$reading = Get-Content (Join-Path $env:APPDATA 'leftover/workbuddy-usage.json') -Raw | ConvertFrom-Json
if ($reading.status -ne 'ok' -or [math]::Abs($reading.windows[0].used - 0.42) -gt 0.001) { throw "WorkBuddy was not read: $($reading | ConvertTo-Json -Depth 5)" }

Click 8 8
Assert-Panel $false 'After a second click elsewhere'
Stop-App $app

foreach ($look in @(@('en', 'light'), @('tr', 'dark'))) {
    $env:LEFTOVER_DEMO = '1'; $env:LEFTOVER_LANG = $look[0]; $env:LEFTOVER_THEME = $look[1]
    $app = Start-App "demo $look"
    Assert-Panel $true "In demo $look"
    Start-Sleep 1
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
