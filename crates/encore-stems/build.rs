// Encore links its own ONNX Runtime build (ORT_LIB_PATH, from .cargo/config.toml or CI; unpacked by
// scripts/onnxruntime.ts). It's a static library, with WebGPU through Dawn, which stays a shared
// library: `libwebgpu_dawn.dylib`/`.so`, `webgpu_dawn.dll` on Windows, where Dawn also loads DXC's
// `dxcompiler.dll` from its own folder. ort links ONNX Runtime but not Dawn, so this links it, and
// copies these shared libraries next to the binaries in target/<profile>/ (and deps/, for tests), so
// `cargo run`, tests and the dev harness find them. Packages take them from ORT_LIB_PATH.
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=ORT_LIB_PATH");
    println!("cargo:rerun-if-env-changed=CARGO_TARGET_DIR");
    let Some(lib_dir) = std::env::var_os("ORT_LIB_PATH").map(PathBuf::from) else {
        panic!("ORT_LIB_PATH is not set; .cargo/config.toml sets it. Run `just onnxruntime`.");
    };
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let (dawn, runtime_libs): (&str, &[&str]) = match os.as_str() {
        "macos" => ("libwebgpu_dawn.dylib", &["libwebgpu_dawn.dylib"]),
        "windows" => ("webgpu_dawn.lib", &["webgpu_dawn.dll", "dxcompiler.dll"]),
        _ => ("libwebgpu_dawn.so", &["libwebgpu_dawn.so"]),
    };
    if !lib_dir.join(dawn).is_file() {
        panic!(
            "{} has no {dawn}: ONNX Runtime isn't unpacked there. Run `just onnxruntime` \
             (or `node scripts/onnxruntime.ts --target <triple>` and set ORT_LIB_PATH).",
            lib_dir.display()
        );
    }
    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    println!("cargo:rustc-link-lib=dylib=webgpu_dawn");

    for dir in output_dirs() {
        for lib in runtime_libs {
            let src = lib_dir.join(lib);
            println!("cargo:rerun-if-changed={}", src.display());
            copy_if_changed(&src, &dir.join(lib));
        }
    }

    // This crate's own tests and examples: Dawn next to them, or one folder up (deps/).
    if os == "macos" {
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path");
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/..");
    } else if os == "linux" {
        println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN:$ORIGIN/..");
    }
}

/// target/<profile>/ and its deps/ (target/<triple>/<profile>/ with `--target`). Cargo tells build
/// scripts neither, so they come from CARGO_TARGET_DIR or the workspace's target/, the profile, and
/// whether OUT_DIR, which may be in a separate build-dir, has the target triple in its path.
fn output_dirs() -> Vec<PathBuf> {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        // The workspace root, without `..`: crates/encore-stems/../..
        .unwrap_or_else(|| manifest.ancestors().nth(2).unwrap().join("target"));
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let triple = std::env::var("TARGET").unwrap();
    // OUT_DIR is <build-dir>[/<triple>]/<profile>/build/<pkg>[/<hash>]/out.
    let Some(profile) = out_dir
        .ancestors()
        .find(|p| p.file_name().is_some_and(|n| n == "build"))
        .and_then(Path::parent)
    else {
        return Vec::new();
    };
    let Some(profile_name) = profile.file_name() else {
        return Vec::new();
    };
    let cross = profile
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|n| n == triple.as_str());
    let base = if cross {
        target_dir.join(&triple)
    } else {
        target_dir
    };
    let dir = base.join(profile_name);
    vec![dir.join("deps"), dir]
}

fn copy_if_changed(src: &Path, dest: &Path) {
    // ort's own `copy-dylibs` left symlinks here into its download cache, which a restored CI cache
    // has without their targets; copying onto one would follow it into a missing folder.
    if std::fs::symlink_metadata(dest).is_ok_and(|m| m.file_type().is_symlink()) {
        let _ = std::fs::remove_file(dest);
    }
    let same = match (std::fs::metadata(src), std::fs::metadata(dest)) {
        (Ok(a), Ok(b)) => a.len() == b.len() && a.modified().ok() <= b.modified().ok(),
        _ => false,
    };
    if same {
        return;
    }
    // With --target and a separate build-dir, Cargo creates target/<triple>/<profile> only at the end.
    if let Some(parent) = dest.parent() {
        if let Err(err) = std::fs::create_dir_all(parent) {
            println!("cargo:warning=could not create {}: {err}", parent.display());
        }
    }
    // A running app keeps its copy open on Windows; the build still links, and the next one copies.
    if let Err(err) = std::fs::copy(src, dest) {
        println!(
            "cargo:warning=could not copy {} to {}: {err}",
            src.display(),
            dest.display()
        );
    }
}
