//! Tells the linker that the program calls its own start functions. `bevy_reflect` does this one
//! time. Without this line, a build with `lto` calls them again each time the browser calls the
//! program, and that needs 6 ms in each frame.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ARCH").is_ok_and(|arch| arch == "wasm32") {
        println!("cargo:rustc-link-arg-bins=--export=__wasm_call_ctors");
    }
}
