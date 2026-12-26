//! Release-only tool. Private key material is read from stdin, never arguments.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use minisign::{KeyPair, SecretKeyBox};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};
use zeroize::Zeroizing;

fn create(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("generate") if args.len() == 3 => {
            if Path::new(&args[1]).exists() || Path::new(&args[2]).exists() {
                return Err("Refusing to replace an existing release key.".into());
            }
            // This API also initializes the serialized key's integrity checksum.
            // DPAPI protects the persisted file; no interactive library password.
            let pair = KeyPair::generate_encrypted_keypair(Some(String::new()))?;
            let secret = Zeroizing::new(pair.sk.to_box(None)?.to_string());
            let public = STANDARD.encode(pair.pk.to_box()?.to_string());
            create(Path::new(&args[1]), secret.as_bytes())?;
            create(Path::new(&args[2]), public.as_bytes())?;
            println!("Release key files created. Protect the private file before use.");
        }
        Some("sign") if args.len() == 5 => {
            let version = semver::Version::parse(&args[2])?;
            if version.to_string() != args[2] || args[3] != "windows-x86_64" {
                return Err("Use a canonical release version and the supported Windows x64 target.".into());
            }
            let mut secret = Zeroizing::new(String::new());
            io::stdin().take(16_384).read_to_string(&mut secret)?;
            let key = SecretKeyBox::from_string(secret.trim())?.into_secret_key(Some(String::new()))?;
            let file = fs::File::open(&args[1])?;
            let comment = format!("version:{}\ttarget:{}", version, args[3]);
            let signature = minisign::sign(None, &key, file, Some(&comment), Some("Skyline release"))?;
            create(Path::new(&args[4]), STANDARD.encode(signature.to_string()).as_bytes())?;
            println!("Release signature written with version and platform binding.");
        }
        Some("verify") if args.len() == 6 => {
            let public = fs::read_to_string(&args[2])?;
            let public = String::from_utf8(STANDARD.decode(public.trim())?)?;
            let public = minisign_verify::PublicKey::decode(&public)?;
            let signature = fs::read_to_string(&args[3])?;
            let signature = String::from_utf8(STANDARD.decode(signature.trim())?)?;
            let signature = minisign_verify::Signature::decode(&signature)?;
            if signature.trusted_comment() != format!("version:{}\ttarget:{}", args[4], args[5]) {
                return Err("Release signature names another version or target.".into());
            }
            public.verify(&fs::read(&args[1])?, &signature, false)?;
            println!("Release signature, version and target verified.");
        }
        _ => return Err("Usage: generate PRIVATE PUBLIC | sign FILE VERSION windows-x86_64 SIG < PRIVATE | verify FILE PUBLIC SIG VERSION TARGET".into()),
    }
    Ok(())
}

fn main() {
    if run().is_err() {
        // Library errors may include key parsing details. Keep them out of build logs.
        eprintln!(
            "Release signing failed. Check arguments, protected key and artifact; no key details were logged."
        );
        std::process::exit(1);
    }
}
