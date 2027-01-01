# Test the published file layout without using a real profile or sending real keystrokes.
param([Parameter(Mandatory)][string]$Zip, [string]$Smooth)
$ErrorActionPreference = 'Stop'
$root = Join-Path $PSScriptRoot "out\test-$([Guid]::NewGuid())"
$env:SMOOTH_HOME = $root
$env:SMOOTH_TEST = '1'
$utf = [Text.UTF8Encoding]::new($false)
function Assert-Checksum([string]$Path) {
    if ((Get-FileHash -LiteralPath $Path).Hash -ne (Get-Content -LiteralPath "$Path.sha256" -Raw).Trim()) { throw "Checksum mismatch for $Path" }
}
function Invoke-Demo([string]$Mode) {
    $process = Start-Process -FilePath $exe -ArgumentList '--demo',$Mode -WindowStyle Hidden -PassThru
    if (!$process.WaitForExit(6000)) { throw "$Mode timed out" }
    return $process.ExitCode
}
function Write-Preferences {
    [IO.File]::WriteAllText("$root\addons.json", ($prefs | ConvertTo-Json -Compress -Depth 6), $utf)
}
function Wait-Until([scriptblock]$Condition) {
    foreach ($attempt in 1..80) {
        if (& $Condition) { return }
        Start-Sleep -Milliseconds 125
    }
    throw "Timeout waiting for $Condition"
}
Assert-Checksum $Zip
Expand-Archive -LiteralPath $Zip -DestinationPath "$root\addons"
$addon = "$root\addons\keyboard"
$exe = "$addon\bin\SmoothKeyboard.exe"
$card = "$addon\data\keyboard.json"
Assert-Checksum $exe
Assert-Checksum "$addon\manifest.toml"
if (Test-Path $card) { throw 'Unexpected snapshot in release' }
$prefs = @{ items = @{ keyboard = @{ enabled = $true; options = @{ placement = 1; layout = 1; appearance = 0 } } } }
Write-Preferences
if ($Smooth) {
    $Smooth = (Resolve-Path $Smooth).Path
    function Render-View($view) {
        $p = Start-Process -FilePath $Smooth -ArgumentList "--render $view $view.png en addon=keyboard expanded scale=1" -WorkingDirectory $root -WindowStyle Hidden -PassThru
        if (!$p.WaitForExit(10000)) { throw 'Render timed out' }
        return $p.ExitCode -eq 0 -and (Test-Path "$root\$view.png")
    }
    if (!(Render-View 'settings-addons')) { throw 'Settings render failed' }
    foreach ($view in 'pill-addon','addon-window') {
        if (Render-View $view) { throw "Unexpected host card in $view" }
    }
}
foreach ($mode in 'compact','fr','de','floating','numbers','accents') {
    $env:SMOOTH_KEYBOARD_SCREENSHOT = "$root\$mode.png"
    if ((Invoke-Demo "--$mode") -ne 0 -or !(Test-Path $env:SMOOTH_KEYBOARD_SCREENSHOT)) { throw "Failed to render $mode" }
}
if ((Get-FileHash "$root\fr.png").Hash -eq (Get-FileHash "$root\de.png").Hash) { throw 'Identical panels' }
Remove-Item Env:\SMOOTH_KEYBOARD_SCREENSHOT
if (!('KeyboardTestWindow' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class KeyboardTestWindow {
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr prev,string cls,string title);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint id);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll",SetLastError=true)] public static extern bool PostMessage(IntPtr h,int msg,IntPtr wp,IntPtr lp);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,[Out] int[] r);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr GetProp(IntPtr h,string name);
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
    public static int[] Bounds(IntPtr h) {
        int[] box=new int[4];
        if(!GetWindowRect(h,box)) throw new Exception("Missing window");
        return box;
    }
    public static IntPtr Find(uint pid,string title,string cls="SmoothKeyboardAddon"){
        IntPtr h=IntPtr.Zero;
        while ((h=FindWindowEx(IntPtr.Zero,h,cls,title))!=IntPtr.Zero){
            uint id;
            GetWindowThreadProcessId(h,out id);
            if(id==pid) return h;
        }
        return IntPtr.Zero;
    }
}
"@
}
$listener = Start-Process -FilePath $exe -ArgumentList '--listen','--demo' -WindowStyle Hidden -PassThru
try {
    Wait-Until { [KeyboardTestWindow]::IsWindowVisible([KeyboardTestWindow]::Find($listener.Id,'Smooth Keyboard Island')) }
    $report = "$addon\data\keyboard.status.json"
    Wait-Until { Test-Path -LiteralPath "$report.sha256" }
    Assert-Checksum $report
    $heartbeat = Get-Content -LiteralPath $report -Raw | ConvertFrom-Json
    if ($heartbeat.pid -ne $listener.Id -or $heartbeat.state -ne 'connecting') { throw 'Incorrect listener report' }
    $icon = [KeyboardTestWindow]::Find($listener.Id,'Smooth Keyboard Island')
    $panel = [KeyboardTestWindow]::Find($listener.Id,'Smooth Keyboard')
    if ([KeyboardTestWindow]::IsWindowVisible($panel)) { throw 'The panel should start closed' }
    if ((Invoke-Demo '--listen') -eq 0) { throw 'Duplicate listener accepted' }
    $before = [KeyboardTestWindow]::Bounds($icon)
    $dx = if ($before[0] -lt [KeyboardTestWindow]::GetSystemMetrics(0)/2) { -110 } else { 110 }
    $point = [IntPtr]((10 -shl 16) + 10)
    [void][KeyboardTestWindow]::PostMessage($icon,0x201,[IntPtr]1,$point)
    [void][KeyboardTestWindow]::PostMessage($icon,0x200,[IntPtr]1,[IntPtr]($point.ToInt32()+$dx))
    [void][KeyboardTestWindow]::PostMessage($icon,0x202,[IntPtr]::Zero,$point)
    Wait-Until { Test-Path "$addon\data\position" }
    Start-Sleep -Milliseconds 400
    $after = [KeyboardTestWindow]::Bounds($icon)
    if ($after[1] -ne $before[1] -or $before[0] -eq $after[0] -or [KeyboardTestWindow]::IsWindowVisible($panel)) { throw 'Drag failed or opened the keyboard' }
    if ((Invoke-Demo '--stop') -ne 0 -or !$listener.WaitForExit(7000)) { throw 'Listener did not stop after drag' }
    $listener = Start-Process -FilePath $exe -ArgumentList '--listen','--demo' -WindowStyle Hidden -PassThru
    Wait-Until { [KeyboardTestWindow]::IsWindowVisible([KeyboardTestWindow]::Find($listener.Id,'Smooth Keyboard Island')) }
    $icon = [KeyboardTestWindow]::Find($listener.Id,'Smooth Keyboard Island')
    $panel = [KeyboardTestWindow]::Find($listener.Id,'Smooth Keyboard')
    if ([KeyboardTestWindow]::Bounds($icon)[0] -ne $after[0]) { throw 'Position not restored' }
    "Drag and restart passed at $($after[0]),$($after[1])"
    [void][KeyboardTestWindow]::PostMessage($icon,0x201,[IntPtr]1,$point)
    [void][KeyboardTestWindow]::PostMessage($icon,0x202,[IntPtr]::Zero,$point)
    Wait-Until { [KeyboardTestWindow]::IsWindowVisible($panel) }
    [void][KeyboardTestWindow]::PostMessage($icon,0x201,[IntPtr]1,$point)
    [void][KeyboardTestWindow]::PostMessage($icon,0x202,[IntPtr]::Zero,$point)
    Wait-Until { ![KeyboardTestWindow]::IsWindowVisible($panel) }
    $prefs.items.keyboard.enabled = $false
    Write-Preferences
    Wait-Until { ![KeyboardTestWindow]::IsWindowVisible($icon) }
    $prefs.items.keyboard.enabled = $true
    $prefs.items.keyboard.options.appearance = 1
    Write-Preferences
    Wait-Until { [KeyboardTestWindow]::IsWindowVisible($icon) }
    if ($Smooth) {
        # Put the status island last so its rightmost button has a known hit target.
        [IO.File]::WriteAllText("$root\config.toml","[bar]`norder = ['apps', 'pill', 'status']`n",$utf)
        # The listener started before this isolated profile's bar.
        $bar = Start-Process -FilePath $Smooth -ArgumentList '--try' -WorkingDirectory $root -PassThru
        try {
            Wait-Until { $bar.Refresh(); $bar.MainWindowHandle -ne [IntPtr]::Zero }
            Start-Sleep -Milliseconds 1900
            $surface = [KeyboardTestWindow]::Find($bar.Id,'Smooth','SmoothShell')
            $visual = [KeyboardTestWindow]::Find($bar.Id,'','SmoothShell')
            $base = [KeyboardTestWindow]::Bounds($surface)
            $bounds = [KeyboardTestWindow]::Bounds($icon)
            $was = [KeyboardTestWindow]::GetForegroundWindow()
            function Send-Point($h,$msg,$x,$y) {
                $packed = ([int]$y -shl 16) -bor ([int]$x -band 65535)
                if (![KeyboardTestWindow]::PostMessage($h,$msg,[IntPtr]::Zero,[IntPtr]$packed)) { throw 'Message failed' }
            }
            Send-Point $icon 0x201 10 10
            Send-Point $icon 0x202 10 10
            Wait-Until { [KeyboardTestWindow]::IsWindowVisible($panel) -and [KeyboardTestWindow]::GetProp($panel,'SmoothDockHost') -ne [IntPtr]::Zero }
            Wait-Until { [KeyboardTestWindow]::Bounds($icon)[1] -lt ($bounds[1]-100) }
            Wait-Until { [KeyboardTestWindow]::Bounds($surface)[1] -lt ($base[1]-100) }
            Start-Sleep -Milliseconds 850
            $visualBounds=[KeyboardTestWindow]::Bounds($visual)
            $inputBounds=[KeyboardTestWindow]::Bounds($surface)
            if ($visualBounds[1] -gt $inputBounds[1]) {throw "The raised bar was clipped at $($visualBounds[1]) instead of $($inputBounds[1])"}
            "Visible window includes raised bar at $($inputBounds[1])"
            $rect = [KeyboardTestWindow]::Bounds($panel)
            $width = $rect[2]-$rect[0]
            $height = $rect[3]-$rect[1]
            $mid = [int]($width/2)
            $handle = [int]($height * 22/297)
            if ([KeyboardTestWindow]::GetForegroundWindow() -eq $panel -or [KeyboardTestWindow]::GetForegroundWindow() -eq $icon) {throw 'Keyboard took focus'}
            Send-Point $panel 0x201 $mid $handle
            Send-Point $panel 0x200 $mid (-[int]($height/2))
            Wait-Until { [KeyboardTestWindow]::GetProp($panel,'SmoothDockHost') -eq [IntPtr]::Zero }
            $small = [KeyboardTestWindow]::Bounds($panel)
            if (($small[2]-$small[0]) -ge $width) {throw 'Not floating'}
            Send-Point $panel 0x202 ([int](($small[2]-$small[0])/2)) $handle
            Wait-Until { [KeyboardTestWindow]::Bounds($icon)[1] -eq $bounds[1] }
            Wait-Until { [Math]::Abs([KeyboardTestWindow]::Bounds($surface)[1] - $base[1]) -lt 6 }
            "Dock and detach passed, panel $width x $height"
            if ($was -ne [KeyboardTestWindow]::GetForegroundWindow()) { Write-Warning 'Foreground app changed during test' }
            Send-Point $icon 0x201 10 10
            Send-Point $icon 0x202 10 10
            Wait-Until { ![KeyboardTestWindow]::IsWindowVisible($panel) }
            Send-Point $icon 0x201 10 10
            Send-Point $icon 0x202 10 10
            Wait-Until { [KeyboardTestWindow]::IsWindowVisible($panel) }
            $prefs.items.keyboard.options.placement = 0
            Write-Preferences
            Wait-Until { ![KeyboardTestWindow]::IsWindowVisible($icon) }
            $hostWindow=[KeyboardTestWindow]::GetProp($icon,'SmoothStatusHost')
            if ($hostWindow -eq [IntPtr]::Zero) {throw 'Button did not attach'}
            Start-Sleep -Milliseconds 650
            $row = [KeyboardTestWindow]::Bounds($surface)
            $scale=($bounds[3]-$bounds[1])/40
            $statusX=[int]($row[2]-$row[0]-23*$scale)
            $statusY=[int](($row[3]-$row[1])/2)
            Send-Point $surface 0x201 $statusX $statusY
            Send-Point $surface 0x202 $statusX $statusY
            Wait-Until { ![KeyboardTestWindow]::IsWindowVisible($panel) }
            $prefs.items.keyboard.options.placement = 1
            Write-Preferences
            Wait-Until { [KeyboardTestWindow]::IsWindowVisible($icon) }
            "Clock button registration, toggle and fallback passed"
            if ($listener.HasExited) { throw 'Listener exited before Quit' }
        } finally {
            if (!$bar.HasExited) {
                Start-Process -FilePath $Smooth -ArgumentList '--quit' -WindowStyle Hidden -Wait
            }
        }
        if (!$bar.WaitForExit(6000) -or !$listener.WaitForExit(6000)) { throw 'Quit left the bar or listener running' }
        'Quit stopped the attached keyboard listener'
    }
} finally {
    if (!$listener.HasExited) {
        if ((Invoke-Demo '--stop') -ne 0 -or !$listener.WaitForExit(7000)) { throw 'Listener did not stop' }
    }
}
Assert-Checksum $report
$heartbeat = Get-Content -LiteralPath $report -Raw | ConvertFrom-Json
if ($heartbeat.pid -or $heartbeat.state -ne 'offline') { throw 'Listener did not retire the heartbeat' }
if ($listener.ExitCode -ne 0 -or (Test-Path $card)) { throw 'Unexpected listener exit or host snapshot' }
$original = [IO.File]::ReadAllText("$exe.sha256")
[IO.File]::WriteAllText("$exe.sha256",("0"*64),$utf)
if ((Invoke-Demo '--listen') -eq 0) { throw 'Accepted modified EXE checksum' }
[IO.File]::WriteAllText("$exe.sha256",$original,$utf)
[IO.File]::AppendAllText("$addon\manifest.toml",' ',$utf)
if ((Invoke-Demo '--listen') -eq 0) { throw 'Accepted modified manifest' }
"Passed. Demo artifacts in $root"
