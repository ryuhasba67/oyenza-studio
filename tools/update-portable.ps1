# Embedded in poni.exe. Only replace the application and its bundled notices.
$ErrorActionPreference = 'Stop'
$exe = [IO.Path]::GetFullPath($env:PONI_EXE)
$root = [IO.Path]::GetDirectoryName($exe)
if ([IO.Path]::GetFileName($exe) -ne 'poni.exe' -or ![IO.File]::Exists($exe)) { throw 'Unexpected executable' }
$stage = Join-Path $root ('.oyenza-' + [guid]::NewGuid())
$backup = Join-Path $stage 'backup'
$changed = [Collections.Generic.List[string]]::new()
$held = [Collections.Generic.List[IO.FileStream]]::new()
$restart = $false
$keep = $false
try {
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $stream = [IO.File]::OpenRead($env:PONI_ZIP)
    try {
        if ((Get-FileHash -InputStream $stream -Algorithm SHA256).Hash -ne $env:PONI_SHA256) { throw 'Hash mismatch' }
        $stream.Position = 0
        $archive = [IO.Compression.ZipArchive]::new($stream, 'Read')
        try {
            [void][IO.Directory]::CreateDirectory($backup)
            $total = 0L
            $files = @()
            foreach ($entry in $archive.Entries) {
                $name = $entry.FullName
                $total += $entry.Length
                if ($name -cnotmatch '\A(poni\.exe|THIRD-PARTY-NOTICES\.txt|OFL(-[a-z]+)?\.txt)\z' -or
                    $name -in $files -or $total -gt 64MB) { throw 'Invalid archive' }
                $files += $name
                $out = Join-Path $stage $name
                [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $out, $false)
                $held.Add([IO.File]::OpenRead($out))
            }
            if ('poni.exe' -notin $files -or 'THIRD-PARTY-NOTICES.txt' -notin $files) { throw 'Incomplete package' }
        } finally { $archive.Dispose() }
    } finally { $stream.Dispose() }
    $incoming = Join-Path $stage 'poni.exe'
    if ([Diagnostics.FileVersionInfo]::GetVersionInfo($incoming).ProductVersion -ne $env:PONI_VERSION) { throw 'Version mismatch' }
    $parent = Get-Process -Id ([int]$env:PONI_PID)
    [Console]::WriteLine('READY')
    if ([Console]::ReadLine() -ne 'install') { throw 'Cancelled' }
    if (!$parent.WaitForExit(60000)) { throw 'App is still running' }
    $restart = $true
    foreach ($handle in $held) { $handle.Dispose() }
    foreach ($name in $files) {
        $dest = Join-Path $root $name
        $src = Join-Path $stage $name
        if ([IO.File]::Exists($dest)) {
            if ([IO.File]::GetAttributes($dest) -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected link' }
            [IO.File]::Replace($src, $dest, (Join-Path $backup $name))
        } else { [IO.File]::Move($src, $dest) }
        $changed.Add($name)
    }
} catch {
    $keep = $true
    for ($i = $changed.Count - 1; $i -ge 0; $i--) {
        $name = $changed[$i]
        $old = Join-Path $backup $name
        $dest = Join-Path $root $name
        if ([IO.File]::Exists($old)) { [IO.File]::Replace($old, $dest, (Join-Path $stage $name)) }
        else { [IO.File]::Move($dest, (Join-Path $stage $name)) }
    }
    $keep = $false
    throw
} finally {
    foreach ($handle in $held) { $handle.Dispose() }
    if (!$keep) { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }
    if ($restart -and !$keep) { Start-Process -FilePath $exe -WorkingDirectory $root }
}
