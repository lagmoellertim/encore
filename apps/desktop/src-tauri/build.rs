fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        // Dawn (libwebgpu_dawn.dylib) sits in Contents/Frameworks in the .app, and next to the
        // binary in target/<profile>/.
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Frameworks");
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path");
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/..");

        if let Ok(output) = std::process::Command::new("clang")
            .arg("--print-resource-dir")
            .output()
        {
            if output.status.success() {
                let resource_dir = String::from_utf8_lossy(&output.stdout).trim().to_string();
                let darwin_lib = std::path::Path::new(&resource_dir)
                    .join("lib")
                    .join("darwin");
                if darwin_lib.join("libclang_rt.osx.a").is_file() {
                    println!("cargo:rustc-link-search=native={}", darwin_lib.display());
                    println!("cargo:rustc-link-lib=static=clang_rt.osx");
                }
            }
        }
    } else if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        // Dawn (libwebgpu_dawn.so) sits next to the binary (tarball, Arch, target/<profile>), or in
        // /usr/lib/encore when the binary is /usr/bin/encore (deb, rpm).
        println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN:$ORIGIN/..:$ORIGIN/../lib/encore");
    }

    // Dawn and the other shared libraries the binary needs are copied next to it by
    // encore-stems' build script.

    // tauri-build copies the sidecars and resources into target/[<triple>/]<profile>/, which with
    // --target and a separate build-dir Cargo creates only at the end, so create it first.
    if let Some(dir) = output_dir() {
        let _ = std::fs::create_dir_all(dir);
    }

    tauri_build::build();
}

/// target/<profile>/, or target/<triple>/<profile>/ with --target (see encore-stems' build.rs).
fn output_dir() -> Option<std::path::PathBuf> {
    use std::path::{Path, PathBuf};
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").ok()?);
    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        // The workspace root, without `..`: apps/desktop/src-tauri/../../..
        .unwrap_or_else(|| manifest.ancestors().nth(3).unwrap().join("target"));
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").ok()?);
    let triple = std::env::var("TARGET").ok()?;
    let profile = out_dir
        .ancestors()
        .find(|p| p.file_name().is_some_and(|n| n == "build"))
        .and_then(Path::parent)?;
    let cross = profile
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|n| n == triple.as_str());
    let base = if cross {
        target_dir.join(&triple)
    } else {
        target_dir
    };
    Some(base.join(profile.file_name()?))
}
