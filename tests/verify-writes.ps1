param([Parameter(Mandatory)][string]$Executable)
$ErrorActionPreference = 'Stop'
$instance = 'qa-' + [guid]::NewGuid().ToString('N').Substring(0,12)
$dir = Join-Path $PSScriptRoot "../target/$instance"
$data = Join-Path $dir "RustFrames-Pro.data/instance-$instance"
New-Item -ItemType Directory -Path $data -Force | Out-Null
$exe = Join-Path $dir 'Pro.exe'
Copy-Item -LiteralPath $Executable -Destination $exe
@{
    setup_done = $true
    hotkeys = $false
    watch = $false
    layout = @{pin_desktop=$false; frames=@(@{title='A';tabs=@('B','C')})}
} | ConvertTo-Json -Depth 6 | Set-Content "$data/settings.json" -Encoding utf8NoBOM
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class FrameProbe {
    [DllImport("user32.dll",CharSet=CharSet.Unicode)]
    public static extern IntPtr FindWindow(string cls,string title);
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
    [DllImport("user32.dll")]
    public static extern bool PostMessageW(IntPtr h,uint message,IntPtr w,IntPtr l);
}
'@
function Invoke-FrameCommand([string]$Command,[int]$Expected=0) {
    $cli = Start-Process -FilePath $exe -ArgumentList "--instance $instance $Command" -WorkingDirectory $dir -RedirectStandardOutput "$dir/response.json" -WindowStyle Hidden -PassThru
    if (!$cli.WaitForExit(10000) -or $cli.ExitCode -ne $Expected) {
        throw "Command failed $Command $(Get-Content "$dir/response.json" -Raw)"
    }
    Get-Content "$dir/response.json" -Raw | ConvertFrom-Json
}
function Write-FrameChange([string]$Command,[hashtable]$Fields) {
    $state = (Invoke-FrameCommand 'status').data
    $Fields.profile = $state.profile
    $Fields.revision = $state.revision
    $Fields | ConvertTo-Json -Depth 8 | Set-Content "$dir/request.json" -Encoding utf8NoBOM
    if (!(Invoke-FrameCommand "$Command --input request.json").ok) { throw "Write failed $Command" }
}
$app = Start-Process -FilePath $exe -ArgumentList "--instance $instance" -WindowStyle Hidden -PassThru
$hw = [IntPtr]::Zero
try {
    foreach ($attempt in 1..80) {
        Start-Sleep -Milliseconds 125
        $window = [FrameProbe]::FindWindow('RustFrames.Controller',"RustFrames Pro · $instance")
        [uint32]$owner = 0
        [FrameProbe]::GetWindowThreadProcessId($window,[ref]$owner) | Out-Null
        if ($owner -eq $app.Id) { $hw = $window; break }
    }
    if ($hw -eq [IntPtr]::Zero) { throw 'Missing controller' }
    Write-FrameChange 'frame create' @{type='Note';title='便签';text='第一行'}
    Write-FrameChange 'note append 2' @{text='ABC'}
    $retry = Invoke-FrameCommand 'note append 2 --input request.json' 3
    if ($retry.ok -or $retry.error -notmatch '版本冲突') { throw 'Stale write accepted' }
    if ((Invoke-FrameCommand 'note read 2').data.text -ne '第一行ABC') { throw 'Unexpected text' }
    Write-FrameChange 'settings set' @{values=@{SingleClickToLaunch=$true;AutoRollTime=7}}
    Write-FrameChange 'frame appearance set 1' @{values=@{BoldTitleText=$true;IconSize='Huge'}}
    Write-FrameChange 'tab add 1' @{name='D'}
    Write-FrameChange 'tab move 1' @{index=3;to=1}
    Write-FrameChange 'layout save' @{name='qa'}
    Write-FrameChange 'tab select 1' @{index=0}
    Write-FrameChange 'layout apply qa' @{}
    $settings = (Invoke-FrameCommand 'settings get').data
    $frame = $settings.layout.frames[0]
    if ($frame.tabs[0] -ne 'D' -or $frame.active -ne 1 -or $settings.roll_delay -ne 7000 -or $frame.style.icon -ne 96) { throw 'Layout mismatch' }
} finally {
    if ($hw -ne [IntPtr]::Zero) {
        [FrameProbe]::PostMessageW($hw,16,[IntPtr]::Zero,[IntPtr]::Zero) | Out-Null
    }
    if (!$app.WaitForExit(5000)) { $app.Kill(); throw 'Fixture shutdown failed' }
}
