# Fork preview on a Windows desktop. Fixtures and settings live under Out;
# the actual user's Windows taskbar pins and Oyenza data are untouched.
# Screenshots cover the resting dock, hover, and open island.
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [string]$Out = "fork-preview"
)

$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $Out | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Cur {
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string name);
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

# Local shortcut fixtures, imported through the dock's own configuration.
$Out = (Resolve-Path $Out).Path
$pins = Join-Path $Out "pins"
New-Item -ItemType Directory -Force -Path $pins | Out-Null
$shell = New-Object -ComObject WScript.Shell
foreach ($app in @(@("Notepad", "$env:WINDIR\System32\notepad.exe"), @("Calculator", "$env:WINDIR\System32\calc.exe"), @("Paint", "$env:WINDIR\System32\mspaint.exe"), @("Explorer", "$env:WINDIR\explorer.exe"), @("Command Prompt", "$env:WINDIR\System32\cmd.exe"))) {
    $lnk = $shell.CreateShortcut((Join-Path $pins "$($app[0]).lnk"))
    $lnk.TargetPath = $app[1]
    $lnk.Save()
}

# The fork's features on, in the settings file the app reads.
$data = Join-Path $Out "profile"
New-Item -ItemType Directory -Force -Path $data | Out-Null
$settings = @{
    dock = $true; theme = "sakura"; glow = "chase"; glow_color = "pink"; game_stats = $true
    dock_options = @{ pins = @(Get-ChildItem $pins -Filter *.lnk | ForEach-Object FullName); replace_windows = $false; monitors = "primary"; sync_windows_pins = $false }
}
[IO.File]::WriteAllText((Join-Path $data "settings.json"), ($settings | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding($false)))
if (Get-Process -Name poni -ErrorAction SilentlyContinue) { throw "Close the existing Oyenza Studio before running this preview." }
$oldHome = $env:PONI_HOME
$env:PONI_HOME = $data
try { $p = Start-Process -FilePath $Exe -PassThru } finally { $env:PONI_HOME = $oldHome }
try {
Start-Sleep -Seconds 20
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
Shot "1-resting"
if ($p.HasExited -or [Cur]::FindWindow("Studio.Dock", $null) -eq [IntPtr]::Zero) { throw "The enabled dock window was not created." }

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

} finally {
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
}
foreach ($dir in @($data)) {
    Get-ChildItem $dir -Recurse -Include *.log, settings.json -ErrorAction SilentlyContinue | ForEach-Object { Copy-Item $_.FullName (Join-Path $Out ("data-" + $_.Name)) -ErrorAction SilentlyContinue }
}
"screen: $($b.Width)x$($b.Height)" | Set-Content (Join-Path $Out "info.txt")
