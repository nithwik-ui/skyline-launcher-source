# Skyline Launcher

Skyline Launcher is a Windows desktop launcher for compatible native Rust Minecraft clients. Choose and install a supported version, prepare matching resources from your existing game installation, then play using your Skyline account.

- [Skyline website and downloads](https://skylinelauncher.xyz/downloads/)
- [Launcher help](https://skylinelauncher.xyz/help/)
- [Skyline privacy policy](https://skylinelauncher.xyz/privacy/)

Skyline is based on [Fenek Launcher](https://github.com/fenekdeploy/launcher) and uses the [Horizon distribution helper](https://github.com/horizon-rust/horizon). The launcher source snapshot, upstream revision, and build inputs are recorded in [SOURCE_SNAPSHOT.json](SOURCE_SNAPSHOT.json). License notices accompany the installer.

## Build the Windows launcher

Run the **Build Skyline for Windows** workflow in GitHub Actions to build the Windows x64 NSIS installer. The workflow uses a GitHub-hosted Windows runner and verifies the pinned Horizon helper before packaging it. Its output is an unsigned build artifact for testing and signing.

For a local build, see [Windows build instructions](launcher/SKYLINE_BUILD.md). The installer contains the launcher and its distribution helper. Players supply matching game resources from their authorized local installation.

## Code signing policy

Skyline is arranging Windows installer code signing. The verified publisher will be listed on the website when a signed release is available.

The maintainer account [nithwik-ui](https://github.com/nithwik-ui) owns this source repository and reviews launcher releases. This repository provides the GitHub-hosted build used to review the installer. Release downloads are published at the Skyline website.

The optional SignPath integration requires account approval. To configure it, create the [NSIS artifact configuration](build/signpath-nsis.xml) in SignPath. Set `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_SIGNING_POLICY_SLUG`, and `SIGNPATH_ARTIFACT_CONFIGURATION_SLUG` as GitHub repository variables. Store the SignPath submitter token as the repository secret `SIGNPATH_API_TOKEN`. Running the workflow from `main` with **Request signing** submits its installer artifact for manual release approval in SignPath.

Skyline is an independent project and is unaffiliated with Mojang or Microsoft.
