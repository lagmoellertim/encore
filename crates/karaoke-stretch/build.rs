//! Compiles the vendored, header-only Signalsmith Stretch library behind a small C ABI.
//! Only a C++14 compiler is needed (no libclang/bindgen), on macOS, Windows and Linux alike.
fn main() {
    println!("cargo::rerun-if-changed=cpp/wrapper.cpp");
    println!("cargo::rerun-if-changed=vendor");
    cc::Build::new()
        .cpp(true)
        .std("c++14")
        .file("cpp/wrapper.cpp")
        .include("vendor")
        // DSP-heavy templates: unoptimised they run many times slower than real time,
        // so debug builds get full optimisation too (like karaoke-audio in the workspace profile).
        .opt_level(3)
        .debug(false)
        .warnings(false)
        .compile("signalsmith-stretch");
}
