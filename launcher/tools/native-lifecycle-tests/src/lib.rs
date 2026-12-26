//! Runs the actual native activity/download code without linking the desktop UI.
//! Atomic storage is an I/O seam here, not a test of the production storage layer.
#![allow(dead_code)]
#[path = "../../../src-tauri/src/download/quiet.rs"]
pub mod quiet_source;
mod download {
    pub use crate::quiet_source as quiet;
}
#[path = "../../../src-tauri/src/skyline/client_package.rs"]
pub mod client_package;
#[path = "../../../src-tauri/src/skyline/activity.rs"]
mod native_activity;
#[path = "../../../src-tauri/src/skyline/sound_assets.rs"]
mod sound_assets;
mod storage {
    pub mod atomic {
        pub fn write(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
            std::fs::write(path, bytes)
        }
    }
}
