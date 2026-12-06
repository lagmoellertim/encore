fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path");
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/..");
        // Dawn (libwebgpu_dawn.dylib) is in Encore.app/Contents/Frameworks.
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Frameworks");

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

    // When cargo uses a shared build-dir (.cargo/config.toml), copy any dylibs (like Dawn for WebGPU)
    // from the build profile dir into the local target/<profile>/ next to the binary.
    if let Ok(out_dir) = std::env::var("OUT_DIR") {
        let out_path = std::path::Path::new(&out_dir);
        if let Some(profile_dir) = out_path.ancestors().nth(3) {
            let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
            let profile_name = profile_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("debug");
            let local_target_profile = std::path::Path::new(&manifest_dir)
                .join("../../target")
                .join(profile_name);
            if let Ok(entries) = std::fs::read_dir(profile_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = entry.file_name();
                    let name_str = name.to_string_lossy();
                    if name_str.ends_with(".dylib")
                        || name_str.ends_with(".so")
                        || name_str.ends_with(".dll")
                    {
                        let _ = std::fs::create_dir_all(&local_target_profile);
                        let dest = local_target_profile.join(&name);
                        let _ = std::fs::copy(&path, &dest);
                    }
                }
            }
        }
    }

    tauri_build::build();
}
