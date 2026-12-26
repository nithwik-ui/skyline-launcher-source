# Skyline desktop preview

Based on Fenek Launcher 1.2.8, upstream commit `89896fb`. The original LICENSE and NOTICE remain in place. This preview preserves Fenek's actual React interface and Rust backend. Local changes apply Skyline's English product name, existing Skyline icon, window title and application identifier, and use a separate SkylineData default folder.

This first desktop preview does not integrate Skyline's local account service or native Rust game clients yet. Fenek's original Java launch path and external services remain upstream implementations. Existing Java versions in the interface are not evidence of native Rust version support. Do not enter credentials or claim game integration based only on opening this preview.

The build uses Node 24.21.0 and Rust 1.101.0 GNU Windows, which differs from upstream's pinned Rust 1.100.1/MSVC release environment. Local build logs and reproducible environment settings are in `D:\launcher-work\fenek-build`.

Runtime testing uses an isolated portable directory under `D:\launcher-work\fenek-build\skyline-preview`, preserving the previous Skyline launcher and all game saves. Local preview screenshots must come from this compiled executable; the official website demo is not verification of this build.
