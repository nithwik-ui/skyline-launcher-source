[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Installer,
    [Parameter(Mandatory)][string]$MakeAppx,
    [Parameter(Mandatory)][string]$SevenZip,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][ValidatePattern('^[A-Za-z0-9.-]{3,50}$')][string]$IdentityName,
    [Parameter(Mandatory)][string]$Publisher,
    [Parameter(Mandatory)][string]$PublisherDisplayName
)

$ErrorActionPreference = 'Stop'
$installerPath = (Resolve-Path -LiteralPath $Installer).Path
$makeAppxPath = (Resolve-Path -LiteralPath $MakeAppx).Path
$sevenZipPath = (Resolve-Path -LiteralPath $SevenZip).Path
$signature = Get-AuthenticodeSignature -LiteralPath $makeAppxPath
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') {
    throw 'Use MakeAppx from the Microsoft Windows SDK with a valid Microsoft signature.'
}

$launcher = Split-Path -Parent $PSScriptRoot
$version = (Get-Content -LiteralPath (Join-Path $launcher 'package.json') -Raw | ConvertFrom-Json).version
if ($version -notmatch '^\d+\.\d+\.\d+$') {
    throw 'The launcher version needs three numeric parts for Store packaging.'
}
$out = [IO.Path]::GetFullPath($OutputDirectory)
$package = Join-Path $out "Skyline-Launcher-$version-x64.msix"
if (Test-Path -LiteralPath $package) {
    throw "The package already exists at $package."
}
[IO.Directory]::CreateDirectory($out) | Out-Null
$staging = Join-Path $out ('store-layout-' + [guid]::NewGuid().ToString('N'))

$payload = @(
    'launcher.exe',
    'WebView2Loader.dll',
    'tools\horizon-launcher.exe',
    'licenses\Fenek-AGPL-3.0.txt',
    'licenses\Horizon-LGPL-3.0.txt',
    'licenses\NOTICE.txt'
)
& $sevenZipPath x '-bso0' '-bsp0' "-o$staging" $installerPath @payload
if ($LASTEXITCODE -ne 0) { throw 'Could not extract the approved Windows launcher files.' }
foreach ($file in $payload) {
    $item = Get-Item -LiteralPath (Join-Path $staging $file)
    if ($item.PSIsContainer -or $item.Length -eq 0) {
        throw "Unexpected launcher payload file: $file"
    }
}
$program = Get-Item -LiteralPath (Join-Path $staging 'launcher.exe')
if ($program.VersionInfo.ProductVersion -ne $version) {
    throw "The launcher reports version $($program.VersionInfo.ProductVersion) instead of $version."
}
[IO.File]::WriteAllText((Join-Path $staging 'skyline-microsoft-store.txt'), "Microsoft Store`n")

Add-Type -AssemblyName System.Drawing
$artwork = Join-Path $staging 'Assets'
[IO.Directory]::CreateDirectory($artwork) | Out-Null
$icon = [System.Drawing.Image]::FromFile((Join-Path $launcher 'src-tauri/icons/icon.png'))
try {
    foreach ($size in @(44, 50, 150)) {
        $bitmap = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        try {
            $canvas = [System.Drawing.Graphics]::FromImage($bitmap)
            try {
                $canvas.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                $canvas.DrawImage($icon, 0, 0, $size, $size)
            } finally {
                $canvas.Dispose()
            }
            $bitmap.Save((Join-Path $artwork "Skyline-$size.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        } finally {
            $bitmap.Dispose()
        }
    }
} finally {
    $icon.Dispose()
}

[xml]$manifest = @'
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
         xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
         xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
         IgnorableNamespaces="uap rescap">
  <Identity Name="" Publisher="" Version="" ProcessorArchitecture="x64"/>
  <Properties>
    <DisplayName>Skyline Launcher</DisplayName>
    <PublisherDisplayName></PublisherDisplayName>
    <Logo>Assets\Skyline-50.png</Logo>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0"/>
  </Dependencies>
  <Resources>
    <Resource Language="en"/>
  </Resources>
  <Applications>
    <Application Id="Skyline" Executable="launcher.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="Skyline Launcher"
                          Description="Manage compatible native Rust game clients, installations and local worlds."
                          Square44x44Logo="Assets\Skyline-44.png" Square150x150Logo="Assets\Skyline-150.png"
                          BackgroundColor="transparent"/>
      <Extensions>
        <uap:Extension Category="windows.protocol">
          <uap:Protocol Name="skyline"/>
        </uap:Extension>
      </Extensions>
    </Application>
  </Applications>
  <Capabilities>
    <rescap:Capability Name="runFullTrust"/>
  </Capabilities>
</Package>
'@
$manifest.Package.Identity.SetAttribute('Name', $IdentityName)
$manifest.Package.Identity.SetAttribute('Publisher', $Publisher)
$manifest.Package.Identity.SetAttribute('Version', "$version.0")
$manifest.Package.Properties.SelectSingleNode("*[local-name()='PublisherDisplayName']").InnerText = $PublisherDisplayName
$manifest.Save((Join-Path $staging 'AppxManifest.xml'))

& $makeAppxPath pack /d $staging /p $package
if ($LASTEXITCODE -ne 0) { throw 'MakeAppx rejected the package layout.' }
Get-FileHash -LiteralPath $package -Algorithm SHA256
