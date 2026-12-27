# Windows PowerShell 5.1. Register only the identity. The app runs from this folder.
param([switch]$Remove)
$ErrorActionPreference = 'Stop'
$name = 'JatevoLabs.OyenzaStudio.Portable'
$package = Get-AppxPackage -Name $name
if ($Remove) {
    if ($package) {
        if ((Read-Host 'Unregister Oyenza Studio Portable for this user? Type YES') -ne 'YES') { exit 0 }
        Remove-AppxPackage -Package $package.PackageFullName
    }
    Write-Host 'Portable identity removed. Files and the Setup version were left alone.'
    exit 0
}

if (Get-Process -Name poni -ErrorAction SilentlyContinue) {
    throw 'Quit Oyenza Studio from its tray menu first, then run Enable Notifications.cmd again.'
}
if ($package) {
    throw 'Portable is already registered. Open poni.exe. If you moved the folder, run Unregister.cmd first, then enable notifications again.'
}

$identity = Join-Path $PSScriptRoot 'Oyenza.identity.msix'
$exe = Join-Path $PSScriptRoot 'poni.exe'
$cer = Join-Path $PSScriptRoot 'Oyenza.cer'
$thumb = 'CERT_THUMBPRINT'
if ((Get-FileHash -LiteralPath $identity).Hash -ne 'IDENTITY_HASH' -or
    (Get-FileHash -LiteralPath $exe).Hash -ne 'PORTABLE_HASH' -or
    [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($cer).Thumbprint -ne $thumb) {
    throw 'The portable files do not match this build. Extract the original ZIP into a new folder.'
}

if (-not (Test-Path "Cert:\LocalMachine\TrustedPeople\$thumb")) {
    Write-Host 'This local build uses a self-signed certificate. Windows will ask to trust it on this PC.'
    Write-Host "Certificate thumbprint $thumb"
    $process = Start-Process -FilePath "$env:SystemRoot\System32\certutil.exe" -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList ('-addstore TrustedPeople "' + $cer + '"')
    if ($process.ExitCode -ne 0 -or -not (Test-Path "Cert:\LocalMachine\TrustedPeople\$thumb")) {
        throw 'Certificate trust was not granted. Windows cannot register notifications.'
    }
}
Add-AppxPackage -Path $identity -ExternalLocation $PSScriptRoot
if (-not (Get-AppxPackage -Name $name)) { throw 'Windows did not register the portable identity.' }
Write-Host 'Allow access to notifications when Windows asks. Next time, open poni.exe directly.'
Start-Process -FilePath $exe -WorkingDirectory $PSScriptRoot
