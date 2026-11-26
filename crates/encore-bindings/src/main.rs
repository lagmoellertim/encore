fn main() {
    let output_dir =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src/ipc");
    encore::ipc::export_ts_bindings(&output_dir).expect("failed to export TS bindings");
    println!("Exported bindings to {}", output_dir.display());
}
