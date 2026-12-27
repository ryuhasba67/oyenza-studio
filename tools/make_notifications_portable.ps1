# Build from the same prepared Windows layout as the notifications Setup.
# The caller owns the temporary signing key and deletes it in a finally block.
param(
    [Parameter(Mandatory)][string]$Layout,
    [Parameter(Mandatory)][string]$OutDir,
    [Parameter(Mandatory)][string]$Sdk,
    [Parameter(Mandatory)][System.Security.Cryptography.X509Certificates.X509Certificate2]$Cert
)
$ErrorActionPreference = 'Stop'
$root = Join-Path $OutDir 'Oyenza-Studio-Portable'
$sparse = Join-Path $OutDir 'identity-layout'
New-Item -ItemType Directory -Force $root, $sparse, "$root\Assets" | Out-Null
Copy-Item "$Layout\Assets\*.png" "$root\Assets" -Force
Copy-Item "$Layout\THIRD-PARTY-NOTICES.txt", "$Layout\poni.exe" $root -Force
Copy-Item "$PSScriptRoot\portable\*.cmd" $root -Force

# A separate package family avoids replacing an installed copy or creating
# a duplicate Start shortcut. Do not enable sign-in launch for a portable app.
$manifest = [IO.File]::ReadAllText("$Layout\AppxManifest.xml")
$manifest = $manifest -replace '<Package\s+', '<Package xmlns:uap10="http://schemas.microsoft.com/appx/manifest/uap/windows10/10" '
$manifest = $manifest.Replace('IgnorableNamespaces="uap ', 'IgnorableNamespaces="uap10 uap ')
$manifest = $manifest.Replace('Name="JatevoLabs.OyenzaStudio"', 'Name="JatevoLabs.OyenzaStudio.Portable"')
$manifest = $manifest.Replace('ProcessorArchitecture="x64"', 'ProcessorArchitecture="neutral"')
$manifest = $manifest.Replace('>Oyenza Studio<', '>Oyenza Studio Portable<')
$manifest = $manifest.Replace('</Properties>', '<uap10:AllowExternalContent>true</uap10:AllowExternalContent></Properties>')
$manifest = $manifest.Replace('Category="windows.startupTask" Executable="poni.exe" EntryPoint="Windows.FullTrustApplication"', 'Category="windows.startupTask"')
$manifest = $manifest.Replace('EntryPoint="Windows.FullTrustApplication"', 'uap10:TrustLevel="mediumIL" uap10:RuntimeBehavior="win32App"')
$manifest = $manifest.Replace('<uap:VisualElements', '<uap:VisualElements AppListEntry="none"')
$manifest = $manifest.Replace('Enabled="true"', 'Enabled="false"')
$manifest = $manifest.Replace('<rescap:Capability Name="runFullTrust" />', '<rescap:Capability Name="runFullTrust"/><rescap:Capability Name="unvirtualizedResources"/>')
$doc = [xml]$manifest
if ($doc.Package.Identity.Name -ne 'JatevoLabs.OyenzaStudio.Portable' -or
    $doc.Package.Identity.Publisher -ne $Cert.Subject -or
    $doc.Package.Capabilities.Capability.Name -notcontains 'userNotificationListener') { throw 'Unexpected identity or missing notification capability' }
[IO.File]::WriteAllText("$sparse\AppxManifest.xml", $manifest)
$identity = "$root\Oyenza.identity.msix"
& "$Sdk\makeappx.exe" pack /d $sparse /p $identity /nv /o
if ($LASTEXITCODE) { throw 'Identity packaging failed' }

# Keep the existing DPI, compatibility and execution-level entries in the binary.
$exe = "$root\poni.exe"
$sidecar = "$OutDir\portable.manifest"
& "$Sdk\mt.exe" -nologo "-inputresource:$exe;#1" "-out:$sidecar"
if ($LASTEXITCODE) { throw 'Cannot read Win32 manifest' }
$xml = [IO.File]::ReadAllText($sidecar)
$tag = '<msix xmlns="urn:schemas-microsoft-com:msix.v1" publisher="CN=Jatevo Labs" packageName="JatevoLabs.OyenzaStudio.Portable" applicationId="Poni"/>'
[IO.File]::WriteAllText($sidecar, $xml.Replace('</assembly>', $tag + '</assembly>'))
& "$Sdk\mt.exe" -nologo -manifest $sidecar "-outputresource:$exe;#1"
if ($LASTEXITCODE) { throw 'Cannot embed the portable identity' }
& "$Sdk\mt.exe" -nologo "-inputresource:$exe;#1" "-out:$sidecar"
if ($LASTEXITCODE -or ([xml][IO.File]::ReadAllText($sidecar)).assembly.msix.packageName -ne $doc.Package.Identity.Name) { throw 'Embedded identity mismatch' }
& "$Sdk\signtool.exe" sign /fd SHA256 /sha1 $Cert.Thumbprint $identity $exe
if ($LASTEXITCODE) { throw 'Portable signing failed' }
Export-Certificate -Cert $Cert -FilePath "$root\Oyenza.cer" | Out-Null
$launcher = [IO.File]::ReadAllText("$PSScriptRoot\portable\Notifications.ps1")
$launcher = $launcher.Replace('CERT_THUMBPRINT', $Cert.Thumbprint).Replace('IDENTITY_HASH', (Get-FileHash $identity).Hash).Replace('PORTABLE_HASH', (Get-FileHash $exe).Hash)
[IO.File]::WriteAllText("$root\Notifications.ps1", $launcher)
$guide = [IO.File]::ReadAllText("$PSScriptRoot\portable\README.txt")
[IO.File]::WriteAllText("$root\README.txt", $guide.Replace('PACKAGE_VERSION', $doc.Package.Identity.Version))
Compress-Archive -Path $root -DestinationPath "$OutDir\Oyenza-Studio-Portable.zip" -CompressionLevel Optimal -Force
