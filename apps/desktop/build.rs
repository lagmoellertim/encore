fn main() {
    embed_emojis();
    #[cfg(windows)]
    windows_resources();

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
        println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN:$ORIGIN/..");
    }
}

/// Writes the table of the emoji pictures (assets/emoji/<code>.webp), sorted by code, that
/// design/assets.rs includes: the program carries them itself.
fn embed_emojis() {
    let dir =
        std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets/emoji");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed=build.rs");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("assets/emoji")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "webp"))
        .collect();
    files.sort();
    let mut table = String::from("&[\n");
    for f in files {
        let code = f.file_stem().unwrap().to_str().unwrap();
        table.push_str(&format!(
            "    ({code:?}, include_bytes!({:?}) as &[u8]),\n",
            f.to_str().unwrap()
        ));
    }
    table.push(']');
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("emojis.rs");
    std::fs::write(out, table).unwrap();
}

/// The icon and the version Explorer shows for encore.exe.
#[cfg(windows)]
fn windows_resources() {
    let icon = "icons/icon.ico";
    println!("cargo:rerun-if-changed={icon}");
    winresource::WindowsResource::new()
        .set_icon(icon)
        .set("ProductName", "Encore")
        .set("FileDescription", "Encore")
        .set("CompanyName", "Tim-Luca Lagmöller")
        .set("LegalCopyright", "Copyright © 2026 Tim-Luca Lagmöller")
        .compile()
        .expect("encore.exe's icon and version");
}
