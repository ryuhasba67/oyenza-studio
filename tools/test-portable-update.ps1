# Run the embedded updater against a temporary install. Never launch a binary.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = Join-Path ([IO.Path]::GetTempPath()) ('oyenza-update-test-' + [guid]::NewGuid())
$sample = if ($PSVersionTable.PSEdition -eq 'Desktop') { Join-Path $PSHOME 'powershell.exe' } else { Join-Path $PSHOME 'Microsoft.PowerShell.Commands.Utility.dll' }
$env:PONI_PID = "$PID"
$env:PONI_ZIP = Join-Path $root 'release.zip'
$env:PONI_EXE = Join-Path $root 'poni.exe'
$inputStream = [Console]::In
function Get-Process([int]$Id) {
    $p = [pscustomobject]@{}
    Add-Member -InputObject $p -MemberType ScriptMethod -Name WaitForExit -Value { $true }
    $p
}
function Start-Process($FilePath, $WorkingDirectory) {
    if ($FilePath -ne $env:PONI_EXE -or $WorkingDirectory -ne $root) { throw 'Unexpected restart' }
    $tracker.restarted = $true
}
try {
    [void][IO.Directory]::CreateDirectory($root)
    # Windows may read a different localized version beside the system binary.
    # Match the standalone copy that the updater actually extracts.
    $fixture = Join-Path $root 'fixture.exe'
    [IO.File]::Copy($sample, $fixture)
    $version = [Diagnostics.FileVersionInfo]::GetVersionInfo($fixture).ProductVersion
    if (!$version) { throw 'Missing fixture version' }
    $notes = Join-Path $root 'THIRD-PARTY-NOTICES.txt'
    $data = Join-Path $root 'settings.json'
    [IO.File]::WriteAllText($data, 'untouched')
    foreach ($case in 'hash','version','cancel','traversal','rollback','success') {
        $tracker = @{ restarted = $false }
        [IO.File]::WriteAllText($env:PONI_EXE, 'old')
        [IO.File]::WriteAllText($notes, 'old')
        [IO.File]::Delete($env:PONI_ZIP)
        $archive = [IO.Compression.ZipFile]::Open($env:PONI_ZIP,'Create')
        try {
            foreach ($name in 'poni.exe','THIRD-PARTY-NOTICES.txt') {
                [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,$sample,$name)
            }
            if ($case -eq 'traversal') { [void]$archive.CreateEntry('../settings.json') }
            if ($case -eq 'rollback') {
                [void]$archive.CreateEntry('OFL.txt')
                [void][IO.Directory]::CreateDirectory((Join-Path $root 'OFL.txt'))
            }
        } finally { $archive.Dispose() }
        $env:PONI_SHA256 = if ($case -eq 'hash') { 'bad' } else { (Get-FileHash $env:PONI_ZIP).Hash }
        $env:PONI_VERSION = if ($case -eq 'version') { '0.0.0' } else { $version }
        $reply = if ($case -eq 'cancel') { 'cancel' } else { 'install' }
        [Console]::SetIn([IO.StringReader]::new($reply))
        $ok = $true
        try { & "$PSScriptRoot/update-portable.ps1" } catch {
            $ok = $false
            $expected = @{ hash='Hash mismatch'; version='Version mismatch'; cancel='Cancelled'; traversal='Invalid archive' }
            if ($expected.ContainsKey($case) -and $_.Exception.Message -ne $expected[$case]) { throw }
            if ($case -eq 'success') { throw }
        }
        if ($ok -ne ($case -eq 'success') -or $tracker.restarted -ne ($case -in 'success','rollback')) { throw "Unexpected result for $case" }
        foreach ($file in $env:PONI_EXE,$notes) {
            if ($ok) {
                if ((Get-FileHash $file).Hash -ne (Get-FileHash $sample).Hash) { throw 'Wrong file' }
            } elseif ([IO.File]::ReadAllText($file) -ne 'old') { throw 'Rollback failed' }
        }
        if ([IO.File]::ReadAllText($data) -ne 'untouched') { throw 'Unexpected settings change' }
        Write-Host "PASS $case"
    }
} finally {
    [Console]::SetIn($inputStream)
    Remove-Item -LiteralPath $root -Recurse -Force
}
