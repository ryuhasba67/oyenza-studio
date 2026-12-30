# Local Windows x64 builds use the same three-part version as the workspace.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    $sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" |
        Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1
    $iscc = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") |
        Where-Object { Test-Path $_ } | Select-Object -First 1
    if (!$sdk -or !$iscc) { throw 'Install the Windows SDK and Inno Setup 6.' }
    cargo build -p poni --release --locked
    if ($LASTEXITCODE) { throw 'Build failed' }
    python tools/make_notices.py --check
    if ($LASTEXITCODE) { throw 'Update the third-party notices first.' }
    $exe = Get-Item 'target\release\poni.exe'
    $version = $exe.VersionInfo.ProductVersion
    if ($version -notmatch '^0\.\d+\.\d+$') { throw "Unexpected release version: $version" }
    $packageVersion = [version]"$version.0"
    $dir = Join-Path $root "dist\$version"
    $base = "Oyenza-Studio-$version"
    $work = Join-Path $root "target\fork-$version"
    & "$PSScriptRoot\make_msix.ps1" -Exe $exe.FullName -Version "$version" -OutDir $work
    $msix = Join-Path $work 'Oyenza-Studio-notifications-test.msix'
    Move-Item "$work\Oyenza-Studio-$version.msix" $msix -Force
    $manifest = [xml](Get-Content "$work\msix-layout\AppxManifest.xml" -Raw)
    if ($manifest.Package.Identity.Version -ne "$packageVersion") { throw 'MSIX version mismatch' }
    $cert = New-SelfSignedCertificate -Type Custom -Subject $manifest.Package.Identity.Publisher -KeyUsage DigitalSignature `
        -CertStoreLocation 'Cert:\CurrentUser\My' -KeyExportPolicy NonExportable `
        -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
    try {
        & $sdk.FullName sign /fd SHA256 /sha1 $cert.Thumbprint $msix
        if ($LASTEXITCODE) { throw 'MSIX signing failed' }
        Export-Certificate -Cert $cert -FilePath "$work\oyenza-studio-test.cer" -Force | Out-Null
    } finally {
        Remove-Item "Cert:\CurrentUser\My\$($cert.Thumbprint)" -DeleteKey
    }
    Copy-Item "$PSScriptRoot\store-test-copy\Install-Test-Copy.ps1" $work -Force
    New-Item -ItemType Directory -Path $dir -Force | Out-Null
    $hash = (Get-FileHash $msix).Hash
    & $iscc "/DPackageDir=$work" "/DAppVersion=$version" "/DPackageHash=$hash" "/O$dir" "/F$base-Setup" installer\notification-setup.iss
    if ($LASTEXITCODE) { throw 'Inno Setup failed' }
    $setup = Get-Item "$dir\$base-Setup.exe"
    # Compare numeric Windows resource fields. Text fields may include padding.
    foreach ($file in $exe, $setup) {
        $info = [Diagnostics.FileVersionInfo]::GetVersionInfo($file.FullName)
        $fv = [version]::new($info.FileMajorPart, $info.FileMinorPart, $info.FileBuildPart, $info.FilePrivatePart)
        $pv = [version]::new($info.ProductMajorPart, $info.ProductMinorPart, $info.ProductBuildPart, $info.ProductPrivatePart)
        Write-Host "$($file.Name) file $fv '$($info.FileVersion)' product $pv '$($info.ProductVersion)'"
        if ($fv -ne $packageVersion -or $pv -ne $packageVersion) { throw "Expected Windows version $packageVersion" }
    }

    # R30 portable layout. Do not patch the binary after packing the MSIX.
    $zip = "$dir\$base-Portable.zip"
    Compress-Archive -Path $exe.FullName, 'THIRD-PARTY-NOTICES.txt', 'crates\poni\res\fonts\OFL*.txt' -DestinationPath $zip -Force
    & "$PSScriptRoot\check_fork.ps1" -Msix $msix -Portable $zip -Version $packageVersion -Exe $exe.FullName
    $sums = foreach ($file in @($setup.FullName, $zip)) {
        "$((Get-FileHash $file).Hash.ToLowerInvariant())  $(Split-Path $file -Leaf)"
    }
    Set-Content "$dir\SHA256SUMS.txt" $sums -Encoding Ascii
} finally {
    Pop-Location
}
