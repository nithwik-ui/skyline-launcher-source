$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
Set-Location (Join-Path $repo 'launcher')

$env:RUSTUP_TOOLCHAIN = '1.101.0-x86_64-pc-windows-gnu'
$env:CARGO_TARGET_DIR = Join-Path $env:RUNNER_TEMP 'skyline-cargo'
$env:CARGO_BUILD_JOBS = '2'
$env:SKYLINE_API_URL = 'https://skylinelauncher.xyz'
$env:VITE_SKYLINE_API_URL = $env:SKYLINE_API_URL
$env:LAUNCHER_UPDATE_URL = "$env:SKYLINE_API_URL/updates"
$env:LAUNCHER_UPDATE_PUBKEY = (Get-Content -LiteralPath 'build/skyline-update.pub' -Raw).Trim()

$archive = Join-Path $env:RUNNER_TEMP 'horizon-launcher-windows-x64.zip'
$url = 'https://github.com/horizon-rust/horizon/releases/download/launcher%400.2.128/horizon-launcher-windows-x64.zip'
Invoke-WebRequest -Uri $url -OutFile $archive -TimeoutSec 180
if ((Get-FileHash -LiteralPath $archive).Hash -ne '68f8043bf690b48fdb133629ba9236da230bf85ffe2bb305a7c448d41cc110bb') {
    throw 'The Horizon release archive failed verification.'
}
$helperFolder = Join-Path $env:RUNNER_TEMP 'skyline-horizon-helper'
Expand-Archive -LiteralPath $archive -DestinationPath $helperFolder
$helpers = @(Get-ChildItem -LiteralPath $helperFolder -Recurse -File -Filter 'horizon-launcher.exe')
if ($helpers.Count -ne 1) { throw 'The Horizon archive did not contain exactly one launcher helper.' }
$env:SKYLINE_RELEASE_HELPER = $helpers[0].FullName
node scripts/prepare-native-package.mjs
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

python scripts/build-java-helpers.py --javac (Join-Path $env:JAVA_HOME 'bin/javac.exe')
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
npm ci --no-audit --no-fund
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$wrapper = Join-Path $env:RUNNER_TEMP 'skyline-rustc.exe'
rustc --edition 2024 -C opt-level=1 scripts/skyline-windows-rustc.rs -o $wrapper
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$env:RUSTC_WRAPPER = $wrapper
npm run tauri -- build --config src-tauri/tauri.production.conf.json --bundles nsis --ci -- --locked
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$version = (Get-Content -LiteralPath 'package.json' -Raw | ConvertFrom-Json).version
$package = Join-Path $env:CARGO_TARGET_DIR "release/bundle/nsis/Skyline Launcher_$($version)_x64-setup.exe"
$artifact = Join-Path $env:RUNNER_TEMP 'skyline-installer'
New-Item -ItemType Directory -Path $artifact | Out-Null
Copy-Item -LiteralPath $package -Destination (Join-Path $artifact "Skyline-Launcher-Setup-$version.exe")
Get-FileHash -LiteralPath $package -Algorithm SHA256
