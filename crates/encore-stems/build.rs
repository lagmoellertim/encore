// The WebGPU build of ONNX Runtime loads Dawn (`libwebgpu_dawn`) as a shared library. `ort`'s
// `copy-dylibs` places it in `target/<profile>/`; these rpaths let binaries and tests in that
// profile folder find it on macOS and Linux.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path");
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/..");
    } else if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN:$ORIGIN/..");
    }
}
