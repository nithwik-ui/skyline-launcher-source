use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    path::PathBuf,
    process::{Command, ExitCode},
};

fn inspect_arguments(arguments: &[OsString]) -> std::io::Result<Vec<OsString>> {
    let mut expanded = Vec::new();
    for argument in arguments {
        if let Some(path) = argument.to_str().and_then(|value| value.strip_prefix('@')) {
            // Cargo uses rustc's line-based response files for long Windows commands.
            expanded.extend(fs::read_to_string(path)?.lines().map(OsString::from));
        } else {
            expanded.push(argument.clone());
        }
    }
    Ok(expanded)
}

fn main() -> ExitCode {
    let mut arguments = env::args_os().skip(1);
    let Some(compiler) = arguments.next() else {
        eprintln!("Missing the Rust compiler path supplied by Cargo.");
        return ExitCode::FAILURE;
    };
    let arguments: Vec<_> = arguments.collect();
    let inspected = match inspect_arguments(&arguments) {
        Ok(arguments) => arguments,
        Err(error) => {
            eprintln!("Could not inspect the Rust compiler arguments: {error}");
            return ExitCode::FAILURE;
        }
    };
    let skyline_release = inspected.windows(2).any(|pair| {
        pair[0] == OsStr::new("--crate-name")
            && (pair[1] == OsStr::new("launcher_lib") || pair[1] == OsStr::new("launcher"))
    }) && inspected.iter().any(|arg| arg == OsStr::new("panic=abort"));

    let mut command = Command::new(compiler);
    command.args(&arguments);
    if skyline_release {
        eprintln!("Skyline desktop release: fast code generation with production assertions and overflow settings.");
        command.args([
            "-C", "opt-level=0",
            "-C", "lto=off",
            "-C", "debug-assertions=off",
            "-C", "overflow-checks=off",
            "-C", "codegen-units=16",
        ]);
        if let Some(directory) = env::var_os("SKYLINE_WINDOWS_INCREMENTAL_DIR") {
            let crate_name = inspected.windows(2)
                .find(|pair| pair[0] == OsStr::new("--crate-name"))
                .map(|pair| pair[1].as_os_str())
                .unwrap_or_else(|| OsStr::new("launcher"));
            let cache = PathBuf::from(directory).join(crate_name);
            let mut option = OsString::from("incremental=");
            option.push(cache);
            command.arg("-C").arg(option);
        }
    }

    match command.status() {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("Could not start the Rust compiler: {error}");
            ExitCode::FAILURE
        }
    }
}
