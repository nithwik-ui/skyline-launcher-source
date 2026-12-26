# Maintaining native Rust game versions in Skyline

A Java release does not become a native Rust game by changing its version string, renaming a JAR or compiling the launcher. Each offered Rust client must implement the matching behavior and use compatible protocol, resources, world data and native mod interfaces.

The current local 26.4 experiment is an adaptation of Horizon commit `9c2963791b28af4d43dc9c9400453ef35aec960c`. Its patch retargets version/protocol metadata and the native window title. That is not evidence that every difference between game versions has been implemented. The engine and its tests remain an independent release responsibility.

## Per-version workflow

1. Pin a source commit and create an isolated engine branch. Record the Minecraft version, protocol/data/resource versions, supported platform, engine feature flags and native SDK revision.
2. Inspect the permitted local game material for that exact version. Generate or adapt tables through the project's preparation/research tools and review the resulting changes. Keep protected game JARs, assets, sound files, worlds and credentials out of Git and distributed software packages.
3. Implement changed behavior: packets and state IDs, world serialization, blocks/items/entities, world generation, UI/control behavior, rendering, sound and resource loading. A compatible protocol number alone does not establish compatibility.
4. Build an optimized client with the intended audio/renderer features. Preserve an immutable candidate and its source/build metadata. Keep previous programs and user worlds intact.
5. Prepare resources from the user's authorized local library, including the pinned sound objects. The local sound-copy tool verifies files and does not download them. The 26.3 incident was missing prepared sounds even though the audio device opened; preparation must check both program support and resources.
6. Exercise startup, singleplayer create/save/reopen, copied-world inventory/entities, settings persistence, skin support, input, sound categories and the multiplayer menus. Test an explicitly selected real remote server with the matching protocol; do not substitute a LAN server under the current user instruction.
7. Test each native mod/pack against the exact SDK/build. Fabric, Forge, OptiFine and Java-only mods need independent native implementations or explicitly supported compatibility; labels and file copies are not ports. Never promise that all upstream content works.
8. Measure frame times with matched physical render resolution, chunk distance, simulation, frame cap/VSync and equivalent scenarios. Stop compilers and local development watchers. Record warm-up, duration, repeats, mean FPS, low-percentile frame times and remaining spikes. Separate user observations from controlled measurements.
9. Retain an experimental label until the relevant compatibility matrix passes. Publish the exact native artifact, matching SDK, checksums/signatures, license notices, corresponding source/build instructions, known limits and rollback guidance. A Java release can be announced before its Rust port is available; do not add a playable entry prematurely.

## Planning estimates

These are engineering planning ranges, not a promise for an uninspected release:

| Change | Typical planning allowance |
| --- | --- |
| Compatible metadata/data-only adjustment | 1–3 engineering days, plus 1–2 days of compatibility checks |
| Minor gameplay or protocol changes | 1–3 weeks |
| Substantial world/protocol/renderer changes | 1–3 months or more |
| Native port of a Java mod/modpack | Separate estimate after inspecting its dependencies and scope |

Compilation time is additional machine time, not evidence of implementation completeness. The audio-enabled local 26.4 candidate took about 86 minutes to compile on this PC. Cached rebuilds vary. The older 26.3 release and the newer experimental engine need equivalent measurements before attributing performance differences to a particular source change.

## Delivery and updates

Launcher updates and game builds are separate channels. A launcher update replaces Skyline's program through its verified updater; a game update adds a versioned client and retains previous installations. Keep old worlds and mods separate until compatibility is verified, and import copies instead of opening an original save in an older engine.

The deployed launcher, website and game must work without an AI assistant running. Future engine maintenance is an engineering/release process; it is not an automatic online AI conversion service. CI can build and test approved source changes, but release metadata must reflect the actual checks and artifacts.

Before enabling Skyline automatic updates, configure its own signing identity/feed and confirm that updates cannot install while a Skyline-native game is starting or running. Never reuse another product's update identity or disable verification to make an update succeed.
