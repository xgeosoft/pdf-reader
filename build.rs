//! Build script for HopeDF.
//!
//! Emits `HOPEDF_VENDOR_PDFIUM` — the absolute path to the vendored
//! `libpdfium.so` shipped in `vendor/<triple>/`. This lets dev runs
//! (`cargo run`) find the PDF engine without any system install; the .deb
//! packaging installs the same library to `/usr/lib/hopedf/` and the runtime
//! search order in `infrastructure::pdfium` falls back to that path.

use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=vendor");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let target = env::var("TARGET").unwrap_or_else(|_| "unknown".into());

    // Map cargo TARGET triples to our vendor directory layout.
    let vendor_dir = match target.as_str() {
        "x86_64-unknown-linux-gnu" | "x86_64-unknown-linux-musl" => "linux-x86_64",
        "aarch64-unknown-linux-gnu" => "linux-aarch64",
        _ => {
            println!("cargo:warning=unsupported target {target}; PDFium will be resolved at runtime");
            return;
        }
    };

    let lib = manifest_dir.join("vendor").join(vendor_dir).join("libpdfium.so");
    if lib.exists() {
        println!(
            "cargo:rustc-env=HOPEDF_VENDOR_PDFIUM={}",
            lib.display()
        );
    } else {
        println!("cargo:warning=vendored PDFium not found at {}", lib.display());
    }
}