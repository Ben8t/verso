fn main() {
    // Strip debug information in the Apple linker, avoiding an extra full binary copy.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-S");
    }
}
