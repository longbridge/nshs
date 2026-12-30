//! Tells the interpreter (`src/interp/fast.rs`) whether the compiler makes
//! jumps of tail calls, and gives `src/jit/ready.rs` `CODE_HASH`.

use std::{fs, path::Path, process::Command};

/// The sources that say what machine code made by one build has to do with
/// the runtime of another.
const SOURCES: &[&str] = &["src/jit", "src/runtime", "src/gc"];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    tail_calls();
    if std::env::var_os("CARGO_FEATURE_JIT").is_some() {
        code_hash();
    }
}

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

/// Sets `tail_calls`: in optimized builds, on machines whose calling
/// convention passes the parameters in registers.
fn tail_calls() {
    println!("cargo::rustc-check-cfg=cfg(tail_calls)");
    let optimized = !matches!(var("OPT_LEVEL").as_str(), "0" | "1");
    let arch = var("CARGO_CFG_TARGET_ARCH");
    if optimized && matches!(arch.as_str(), "aarch64" | "x86_64") {
        println!("cargo::rustc-cfg=tail_calls");
    }
}

/// Sets `CODE_HASH`: a fingerprint of the code generator, the layout of what
/// the code reads and writes, the compiler that laid it out.
fn code_hash() {
    let mut h = 0xcbf2_9ce4_8422_2325;
    for dir in SOURCES {
        println!("cargo::rerun-if-changed={dir}");
        hash_dir(Path::new(dir), &mut h);
    }
    let rustc = std::env::var_os("RUSTC").expect("RUSTC");
    let version = Command::new(rustc).arg("-V").output().expect("rustc -V");
    hash(&version.stdout, &mut h);
    // (Some layouts have more to them in debug builds.)
    hash(var("DEBUG").as_bytes(), &mut h);
    println!("cargo::rustc-env=CODE_HASH={h}");
}

/// FNV-1a.
fn hash(bytes: &[u8], h: &mut u64) {
    for &b in bytes {
        *h = (*h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
}

fn hash_dir(dir: &Path, h: &mut u64) {
    let read = fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let mut paths: Vec<_> = read.map(|e| e.expect("an entry").path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            hash_dir(&path, h);
        } else if path.extension().is_some_and(|e| e == "rs") {
            hash(&fs::read(&path).expect("a source file"), h);
        }
    }
}
