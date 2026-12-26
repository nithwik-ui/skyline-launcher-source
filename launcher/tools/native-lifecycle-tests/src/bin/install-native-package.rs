use skyline_native_lifecycle_tests::client_package::{
    ClientPackage, install_archive, verify_installed,
};
use std::path::Path;

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        return Err(
            "Usage: install-native-package METADATA_JSON ARCHIVE_ZIP EMPTY_TEST_LIBRARY".into(),
        );
    }
    let package: ClientPackage =
        serde_json::from_slice(&std::fs::read(&args[1]).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let folder = install_archive(
        Path::new(&args[2]),
        Path::new(&args[3]),
        &package,
        || Ok(()),
    )?;
    verify_installed(&folder, &package)?;
    println!(
        "{}",
        serde_json::json!({"version":package.id,"installed":folder,"programFilesVerified":true,"gameAssetsCopied":false,"nativeCodeRun":false})
    );
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
