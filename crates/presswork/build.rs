//! The main thread of a Windows program has 1 MB of stack. The window works in this
//! thread, so it gets the 8 MB that it has on Linux and macOS.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let is = |name, value| std::env::var(name).is_ok_and(|found| found == value);
    if is("CARGO_CFG_TARGET_OS", "windows") && is("CARGO_CFG_TARGET_ENV", "msvc") {
        println!("cargo::rustc-link-arg-bins=/STACK:8388608");
    }
}
