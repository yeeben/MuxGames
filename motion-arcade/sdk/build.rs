//! Works out this SDK's fingerprint: its version, the compiler that built
//! it, and a hash of its source. The host only loads a game whose
//! fingerprint matches its own exactly, because host and game pass Rust
//! types straight across the library boundary, and those only line up when
//! both were built from the same SDK source by the same compiler.

use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=build.rs");

    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let compiler = Command::new(rustc)
        .arg("--version")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map_or("rustc unknown".to_string(), |text| text.trim().to_string());

    // FNV-1a over every source file, in name order.
    let mut files: Vec<_> = std::fs::read_dir(Path::new("src")).expect("the SDK's src folder").flatten().map(|entry| entry.path()).collect();
    files.sort();
    let mut hash: u64 = 0xcbf29ce484222325;
    for file in files {
        for byte in std::fs::read(&file).expect("an SDK source file") {
            hash = (hash ^ byte as u64).wrapping_mul(0x100000001b3);
        }
    }
    println!("cargo:rustc-env=ARCADE_SDK_COMPILER={compiler}");
    println!("cargo:rustc-env=ARCADE_SDK_SOURCE={hash:016x}");
}
