//! Tells the interpreter (`src/fast.rs`) whether the compiler makes jumps of
//! tail calls: in optimized builds, on machines whose calling convention
//! passes the parameters in registers.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(tail_calls)");
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let optimized = !matches!(var("OPT_LEVEL").as_str(), "0" | "1");
    let arch = var("CARGO_CFG_TARGET_ARCH");
    if optimized && matches!(arch.as_str(), "aarch64" | "x86_64") {
        println!("cargo::rustc-cfg=tail_calls");
    }
}
