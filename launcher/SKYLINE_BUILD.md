# Building Skyline Launcher 1.0.0

This is the Skyline fork of the Fenek launcher. It launches supported native Rust
clients and uses Skyline's shared account service. It does not compile arbitrary
Minecraft Java releases into Rust. See the included licenses and `engine/PORTING.md`.

## Windows prerequisites

Use Node 24.15 or newer within Node 24, Rust 1.97 with the Windows GNU toolchain,
MinGW GCC, CMake, Python 3 and a JDK with `javac` (JDK 17 was used for the source
compatibility helpers). Keep the archive's directory structure: launcher catalog
code imports `website/site/data/native-content.json` and
`website/site/data/skyline-clients.json` beside the launcher folder. Include both
files in the corresponding launcher source archive; they contain public catalog
metadata and pinned native package hashes, not game assets or credentials.
The helpers are launcher utilities; the launched game client remains native Rust.

The source archive excludes private keys, `.env` files, accounts, worlds, game
resources and the private website/account backend. It includes the public update
verification key, which cannot sign releases or access accounts.

The publisher exports the committed release snapshot with
`python website/tools/export-launcher-source.py --revision COMMIT --out SOURCE.zip`
from the full repository. This includes both public catalog inputs and records
the exact commit and file hashes. Commit the reviewed release changes before
exporting; uncommitted edits are deliberately excluded.

## Build from the source archive

From the `launcher` directory in PowerShell:

```powershell
npm ci --no-audit --no-fund
python scripts/build-java-helpers.py --javac C:\path\to\jdk\bin\javac.exe

# Use the exact verified distribution helper supplied with this release.
# prepare-native-package.mjs rejects a helper that does not match its pinned hash.
$env:SKYLINE_RELEASE_HELPER = 'C:\path\to\installed\tools\horizon-launcher.exe'
node scripts/prepare-native-package.mjs

$env:SKYLINE_API_URL = 'https://skylinelauncher.xyz'
$env:VITE_SKYLINE_API_URL = $env:SKYLINE_API_URL
$env:LAUNCHER_UPDATE_URL = 'https://skylinelauncher.xyz/updates'
$env:LAUNCHER_UPDATE_PUBKEY = (Get-Content -Raw build\skyline-update.pub).Trim()
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
$env:CARGO_BUILD_JOBS = '2'
npm run tauri -- build --config src-tauri/tauri.production.conf.json --bundles nsis
```

Supply your own JDK/helper locations. Never add the Skyline account server's
secret, a database password or a private update key to this build environment.
The HTTPS API URL and update public key are public configuration. A source build
still needs the deployed account service, CAPTCHA and real verified account.

The NSIS output is under Cargo's `release/bundle/nsis` directory (or under the
explicit `CARGO_TARGET_DIR`). Builds use the committed npm/Cargo lockfiles. The
installer has per-user state outside the installed program directory. It does
not include prepared Minecraft assets; prepare compatible files from your own
authorized local installation through the launcher.

The official installer writes the existing `install-choices.json` contract with
statistics disabled before the program starts. When reviewing an unpackaged
production EXE directly, preserve that choice in the current Windows user's
`%LOCALAPPDATA%\SkylineData\install-choices.json` before starting it (the
`location::app_folders` override owns this path, rather than the Tauri identifier):
`{"schemaVersion":1,"stats":false}`. The program consumes and persists the choice.
An unpackaged EXE is not the published Windows installer.

Keep the compiled executable and its DLLs closed until bundling finishes. If only
packaging fails, `tauri bundle --config src-tauri/tauri.production.conf.json
--bundles nsis --no-binary-patching` reuses the already built, NSIS-patched binary;
it does not recompile Rust. Use the same build environment and target directory.

## Microsoft Store MSIX

Build the production Windows x64 installer from the same source revision, then
run the Store packaging script with 7-Zip and the Windows SDK's MakeAppx:

```powershell
./scripts/package-skyline-store.ps1 -Installer $installer -MakeAppx $makeAppx `
  -SevenZip $sevenZip -OutputDirectory $storeOutput -IdentityName $identityName `
  -Publisher $publisher -PublisherDisplayName $publisherDisplayName
```

Take the three identity values from **Product identity** in Partner Center.
The script packages the launcher, the WebView2 loader, the bundled Horizon helper
and their notices. The launcher detects the Store package and uses the Store
for launcher updates. Microsoft signs the submitted package after certification.

For certification, disclose the Skyline account requirement and give reviewers
steps for preparing matching resources from an authorized Minecraft installation.
Describe the game-version and add-on downloads in the certification notes so
Microsoft can assess the distribution flow. The public website can link to the
Store listing after approval.

## Focused checks

```powershell
npm run typecheck
npm test -- --maxWorkers=1
cargo test --manifest-path tools/native-lifecycle-tests/Cargo.toml --locked
```

The focused lifecycle suite imports the production activity/download/sound-file
checks without linking the entire desktop UI. It does not prove game FPS, audio
quality, a real server connection, email delivery or clean-machine installation.

`tools/release-sign` and `scripts/sign-skyline-release.ps1` are release-authoring
tools. The private signing key is held separately by the publisher. Build your
own identity and signing key if distributing another fork; do not imply that
an independently modified binary was signed or verified by Skyline.
