# Fork preview on the runner's real desktop: pins a few apps to the Windows
# taskbar, switches the fork's features on in the settings file, starts the
# app and photographs the screen (resting, with the pointer over the dock,
# with the pointer over the island), then keeps the app's log. Only for
# looking at what the fork draws; it asserts nothing.
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [string]$Out = "fork-preview"
)

$ErrorActionPreference = "Continue"
New-Item -ItemType Directory -Force -Path $Out | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System.Runtime.InteropServices;
public static class Cur {
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
[Cur]::SetProcessDPIAware() | Out-Null

function Shot($name) {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $bmp.Save((Join-Path $Out "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
}

# Apps pinned to the taskbar, as Windows keeps them.
$pins = Join-Path $env:APPDATA "Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"
New-Item -ItemType Directory -Force -Path $pins | Out-Null
$shell = New-Object -ComObject WScript.Shell
foreach ($app in @(@("Notepad", "$env:WINDIR\System32\notepad.exe"), @("Calculator", "$env:WINDIR\System32\calc.exe"), @("Paint", "$env:WINDIR\System32\mspaint.exe"), @("Explorer", "$env:WINDIR\explorer.exe"), @("Command Prompt", "$env:WINDIR\System32\cmd.exe"))) {
    $lnk = $shell.CreateShortcut((Join-Path $pins "$($app[0]).lnk"))
    $lnk.TargetPath = $app[1]
    $lnk.Save()
}

# The fork's features on, in the settings file the app reads.
$data = Join-Path $env:APPDATA "Poni"
New-Item -ItemType Directory -Force -Path $data | Out-Null
'{"dock":true,"mascot":true,"theme":"sakura","glow":"chase","glow_color":"pink","game_stats":true}' | Set-Content -Path (Join-Path $data "settings.json") -Encoding UTF8

$p = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds 20
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
Shot "1-resting"

# Over the dock: the middle of the bottom edge, a little above it.
[Cur]::SetCursorPos([int]($b.Width / 2), [int]($b.Height - 50)) | Out-Null
Start-Sleep -Seconds 2
Shot "2-over-the-dock"

# Over the island: the top edge, in the middle.
[Cur]::SetCursorPos([int]($b.Width / 2), 6) | Out-Null
Start-Sleep -Seconds 3
Shot "3-over-the-island"

# Leave, and wait for a weather answer to arrive.
[Cur]::SetCursorPos([int]($b.Width / 2), [int]($b.Height / 2)) | Out-Null
Start-Sleep -Seconds 20
Shot "4-resting-again"

if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
foreach ($dir in @($data, (Join-Path $env:LOCALAPPDATA "Poni"))) {
    Get-ChildItem $dir -Recurse -Include *.log, settings.json -ErrorAction SilentlyContinue | ForEach-Object { Copy-Item $_.FullName (Join-Path $Out ("data-" + $_.Name)) -ErrorAction SilentlyContinue }
}
"screen: $($b.Width)x$($b.Height)" | Set-Content (Join-Path $Out "info.txt")
