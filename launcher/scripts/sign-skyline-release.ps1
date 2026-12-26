param(
  [ValidateSet('Initialize','Sign')][string]$Action = 'Sign',
  [Parameter(Mandatory=$true)][string]$Signer,
  [Parameter(Mandatory=$true)][string]$KeyStore,
  [string]$Artifact,
  [string]$Version = '1.0.0'
)
$ErrorActionPreference = 'Stop'
$publicFile = Join-Path $PSScriptRoot '..\build\skyline-update.pub'
$keyPath = [IO.Path]::GetFullPath($KeyStore)
if ($Action -eq 'Initialize') {
  if ((Test-Path -LiteralPath $keyPath) -or (Test-Path -LiteralPath $publicFile)) {
    throw 'An update key already exists. Refusing to rotate or overwrite it.'
  }
  $parent = Split-Path -Parent $keyPath
  [IO.Directory]::CreateDirectory($parent) | Out-Null
  $stage = Join-Path $parent ('update-key-' + [guid]::NewGuid().ToString('N'))
  [IO.Directory]::CreateDirectory($stage) | Out-Null
  $owner = [Security.Principal.WindowsIdentity]::GetCurrent().Name
  & icacls.exe $stage /inheritance:r /grant:r "${owner}:(OI)(CI)F" | Out-Null
  if ($LASTEXITCODE -ne 0) { throw 'Could not protect the key staging directory.' }
  $plain = Join-Path $stage 'private.key'
  try {
    & $Signer generate $plain $publicFile
    if ($LASTEXITCODE -ne 0) { throw 'Release key generation failed.' }
    $secret = ConvertTo-SecureString ([IO.File]::ReadAllText($plain)) -AsPlainText -Force
    [pscredential]::new('Skyline release update key', $secret) | Export-Clixml -LiteralPath $keyPath
    & icacls.exe $keyPath /inheritance:r /grant:r "${owner}:F" | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Could not protect the persisted key.' }
    Write-Output 'The release key is protected with Windows DPAPI for this Windows user. The public key is ready for builds.'
  } finally {
    if (Test-Path -LiteralPath $plain) { Remove-Item -LiteralPath $plain -Force }
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage }
    $secret = $null
  }
  return
}
if (!(Test-Path -LiteralPath $keyPath) -or !(Test-Path -LiteralPath $publicFile)) { throw 'Initialize the update key first.' }
$artifactPath = (Resolve-Path -LiteralPath $Artifact).Path
$signature = $artifactPath + '.sig'
if (Test-Path -LiteralPath $signature) { throw 'An artifact signature already exists. Verify it instead of replacing it.' }
$credential = Import-Clixml -LiteralPath $keyPath
$process = [Diagnostics.Process]::new()
$process.StartInfo = [Diagnostics.ProcessStartInfo]::new($Signer)
$process.StartInfo.UseShellExecute = $false
$process.StartInfo.CreateNoWindow = $true
$process.StartInfo.RedirectStandardInput = $true
foreach ($argument in @('sign',$artifactPath,$Version,'windows-x86_64',$signature)) { $process.StartInfo.ArgumentList.Add($argument) }
try {
  $process.Start() | Out-Null
  $process.StandardInput.Write($credential.GetNetworkCredential().Password)
  $process.StandardInput.Close()
  $process.WaitForExit()
  if ($process.ExitCode -ne 0) { throw 'Release signing failed.' }
  & $Signer verify $artifactPath $publicFile $signature $Version windows-x86_64
  if ($LASTEXITCODE -ne 0) { throw 'Release signature verification failed.' }
} finally { $process.Dispose(); $credential = $null }
