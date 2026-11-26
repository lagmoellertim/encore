use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // Crate is in crates/encore-plugins/, so repo root is manifest_dir/../..
    let output_path = manifest_dir.join("../../protocol/plugin-protocol.openrpc.json");
    encore_plugins::protocol::export_openrpc_document(&output_path)
        .expect("failed to export plugin protocol OpenRPC document");
    println!("Exported OpenRPC document to {}", output_path.display());
}
