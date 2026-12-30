# Compare the signed Setup payload and the compressed Portable payload to the build.
param(
    [Parameter(Mandatory)][string]$Msix,
    [Parameter(Mandatory)][string]$Portable,
    [Parameter(Mandatory)][version]$Version,
    [Parameter(Mandatory)][string]$Exe
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$expected = (Get-FileHash -LiteralPath $Exe).Hash
foreach ($path in @($Msix, $Portable)) {
    $archive = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $path).Path)
    try {
        if ($path -eq $Msix) {
            $reader = New-Object IO.StreamReader($archive.GetEntry('AppxManifest.xml').Open())
            try { $package = ([xml]$reader.ReadToEnd()).Package } finally { $reader.Dispose() }
            if ($package.Identity.Name -ne 'JatevoLabs.OyenzaStudio' -or $package.Identity.Publisher -ne 'CN=Jatevo Labs' -or
                $package.Identity.ProcessorArchitecture -ne 'x64' -or $package.Applications.Application.Id -ne 'Poni' -or
                [version]$package.Identity.Version -ne $Version -or
                $package.Capabilities.Capability.Name -notcontains 'userNotificationListener' -or !$archive.GetEntry('AppxSignature.p7x')) {
                throw "Unexpected MSIX metadata for $Version"
            }
        }
        if (!$archive.GetEntry('THIRD-PARTY-NOTICES.txt')) { throw "Missing notices in $path" }
        $stream = $archive.GetEntry('poni.exe').Open()
        try { $actual = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash } finally { $stream.Dispose() }
        if ($actual -ne $expected) { throw "poni.exe mismatch in $path" }
    } finally { $archive.Dispose() }
}
Write-Host "Windows $Version - identical poni.exe SHA-256 $expected"
