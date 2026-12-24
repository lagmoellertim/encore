//! Measures what a split costs in memory: `memory <models folder> <plain|no-pattern|no-arena|neither>`.
//! Downloads the model when it isn't there, splits 20 s of made-up music twice on the processor and prints the
//! memory after each step. The peak is the caller's to measure (`/usr/bin/time`).
use encore_stems::separate::separate_samples_with_session;
use encore_stems::{Catalog, ModelStore, SpeedTest};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

fn now_mb() -> u64 {
    let pid = std::process::id().to_string();
    let out = std::process::Command::new("ps").args(["-o", "rss=", "-p", &pid]).output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().parse::<u64>().unwrap_or(0) / 1024
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (root, how) = (std::path::PathBuf::from(&args[1]), args[2].as_str());
    let catalog = Catalog::embedded().unwrap();
    let model = catalog.get("duality-kara2-student").unwrap().clone();
    let store = ModelStore::new(root, catalog);
    if !store.is_downloaded(&model.id) {
        store.download(&model.id, |_| {}).await.unwrap();
    }
    let mut builder = ort::session::Session::builder(&ort::init().build().unwrap())
        .unwrap()
        .with_intra_threads(std::thread::available_parallelism().unwrap().get())
        .unwrap();
    if matches!(how, "no-pattern" | "neither") {
        builder = builder.with_memory_pattern(false).unwrap();
    }
    if matches!(how, "no-arena" | "neither") {
        builder = builder
            .with_execution_providers([ort::ep::CPU::default().with_arena_allocator(false).build()])
            .unwrap();
    }
    let mut session = builder.commit_from_file(store.model_dir(&model.id).join(model.graph().unwrap())).unwrap();
    println!("{how}: opened {} MB", now_mb());
    let mix = SpeedTest::generate_test_audio(20);
    for round in 1..=2 {
        let t = Instant::now();
        separate_samples_with_session(&mut session, &mix, &model, None, &AtomicBool::new(false), |_, _, _| {}).unwrap();
        println!("{how}: split {round} at {:.2}x, now {} MB", 20.0 / t.elapsed().as_secs_f64(), now_mb());
    }
    drop(session);
    println!("{how}: closed {} MB", now_mb());
}
