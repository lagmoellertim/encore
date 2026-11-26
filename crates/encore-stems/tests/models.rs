use encore_stems::catalog::{
    Catalog, Family, FileEntry, LicenseStatus, ModelEntry, Needs, Quality,
};
use encore_stems::models::{DownloadProgress, ModelStore, SpeedTest};
use encore_stems::providers::{Provider, Speed};
use encore_stems::separate::SAMPLE_RATE;
use encore_stems::Error;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Notify;

fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

struct Route {
    body: Vec<u8>,
    chunk_size: usize,
    /// Optional barrier after the first chunk: notifies `first_chunk_sent`, then waits on `release`.
    pause_after_first: Option<(Arc<Notify>, Arc<Notify>)>,
}

async fn spawn_http_server(
    routes: HashMap<String, Route>,
) -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind local test HTTP server");
    let addr = listener.local_addr().unwrap();
    let routes = Arc::new(routes);

    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let routes = Arc::clone(&routes);
            tokio::spawn(async move {
                let mut req_buf = [0u8; 4096];
                let Ok(n) = socket.read(&mut req_buf).await else {
                    return;
                };
                if n == 0 {
                    return;
                }
                let req_text = String::from_utf8_lossy(&req_buf[..n]);
                let path = req_text
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/");

                let Some(route) = routes.get(path) else {
                    let _ = socket
                        .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                        .await;
                    return;
                };

                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                    route.body.len()
                );
                if socket.write_all(header.as_bytes()).await.is_err() {
                    return;
                }
                let _ = socket.flush().await;

                let chunk_size = route.chunk_size.max(1);
                for (idx, chunk) in route.body.chunks(chunk_size).enumerate() {
                    if socket.write_all(chunk).await.is_err() {
                        return;
                    }
                    if socket.flush().await.is_err() {
                        return;
                    }
                    if idx == 0 {
                        if let Some((sent, release)) = &route.pause_after_first {
                            sent.notify_waiters();
                            release.notified().await;
                        }
                    }
                }
            });
        }
    });

    (format!("http://{addr}"), handle)
}

fn make_entry(id: &str, files: Vec<FileEntry>) -> ModelEntry {
    ModelEntry {
        id: id.to_string(),
        name: format!("Test {id}"),
        family: Family::Scnet,
        quality: Quality::Good,
        needs: Needs::Any,
        files,
        license: "MIT".to_string(),
        license_status: LicenseStatus::Clean,
        runs_on: vec![Provider::Cpu],
        sdr_vocals: None,
        notes: None,
    }
}

fn dir_entry_names(dir: &std::path::Path) -> Vec<String> {
    if !dir.exists() {
        return Vec::new();
    }
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn download_reports_progress_lands_in_models_dir_and_rejects_bad_sha256() {
    let file_a: Vec<u8> = (0..131_072usize).map(|i| (i % 251) as u8).collect();
    let file_b: Vec<u8> = (0..196_608usize).map(|i| ((i * 7) % 251) as u8).collect();

    let mut routes = HashMap::new();
    routes.insert(
        "/good/model.onnx".to_string(),
        Route {
            body: file_a.clone(),
            chunk_size: 16_384,
            pause_after_first: None,
        },
    );
    routes.insert(
        "/good/model.onnx.data".to_string(),
        Route {
            body: file_b.clone(),
            chunk_size: 16_384,
            pause_after_first: None,
        },
    );
    routes.insert(
        "/bad-sha/model.onnx".to_string(),
        Route {
            body: file_a.clone(),
            chunk_size: 16_384,
            pause_after_first: None,
        },
    );
    let mut corrupted_b = file_b.clone();
    corrupted_b[100] ^= 0xFF;
    routes.insert(
        "/bad-sha/model.onnx.data".to_string(),
        Route {
            body: corrupted_b,
            chunk_size: 16_384,
            pause_after_first: None,
        },
    );
    routes.insert(
        "/short/model.onnx".to_string(),
        Route {
            body: file_a[..1024].to_vec(),
            chunk_size: 512,
            pause_after_first: None,
        },
    );

    let (base_url, server) = spawn_http_server(routes).await;

    let good_model = make_entry(
        "test-good",
        vec![
            FileEntry {
                name: "model.onnx".to_string(),
                url: format!("{base_url}/good/model.onnx"),
                sha256: sha256_hex(&file_a),
                size: file_a.len() as u64,
            },
            FileEntry {
                name: "model.onnx.data".to_string(),
                url: format!("{base_url}/good/model.onnx.data"),
                sha256: sha256_hex(&file_b),
                size: file_b.len() as u64,
            },
        ],
    );

    let bad_sha_model = make_entry(
        "test-bad-sha",
        vec![
            FileEntry {
                name: "model.onnx".to_string(),
                url: format!("{base_url}/bad-sha/model.onnx"),
                sha256: sha256_hex(&file_a),
                size: file_a.len() as u64,
            },
            FileEntry {
                name: "model.onnx.data".to_string(),
                url: format!("{base_url}/bad-sha/model.onnx.data"),
                sha256: sha256_hex(&file_b), // mismatches corrupted_b
                size: file_b.len() as u64,
            },
        ],
    );

    let bad_size_model = make_entry(
        "test-bad-size",
        vec![FileEntry {
            name: "model.onnx".to_string(),
            url: format!("{base_url}/short/model.onnx"),
            sha256: sha256_hex(&file_a),
            size: file_a.len() as u64,
        }],
    );

    let catalog = Catalog {
        models: vec![good_model.clone(), bad_sha_model, bad_size_model],
    };

    let tmp = tempfile::tempdir().unwrap();
    let models_root = tmp.path().join("models");
    let store = ModelStore::new(models_root.clone(), catalog);

    assert!(!store.is_downloaded("test-good"));

    // 1. Bad SHA-256 fails with HashMismatch and leaves no partial files in models/.
    let err = store.download("test-bad-sha", |_| {}).await.unwrap_err();
    assert!(
        matches!(err, Error::HashMismatch { ref file, .. } if file == "model.onnx.data"),
        "expected HashMismatch for model.onnx.data, got {err:?}"
    );
    assert!(!store.is_downloaded("test-bad-sha"));
    assert!(
        dir_entry_names(&models_root).is_empty(),
        "bad SHA-256 must leave no partial files in models/, found {:?}",
        dir_entry_names(&models_root)
    );

    // 2. Wrong byte size fails with SizeMismatch and leaves no partial files in models/.
    let err = store.download("test-bad-size", |_| {}).await.unwrap_err();
    assert!(
        matches!(err, Error::SizeMismatch { ref file, .. } if file == "model.onnx"),
        "expected SizeMismatch for model.onnx, got {err:?}"
    );
    assert!(
        dir_entry_names(&models_root).is_empty(),
        "bad size must leave no partial files in models/, found {:?}",
        dir_entry_names(&models_root)
    );

    // 3. Good multi-file download reports progress from 0 to 1 and lands in models/<id>/.
    let progress_log = Arc::new(parking_lot::Mutex::new(Vec::<DownloadProgress>::new()));
    let progress_sink = Arc::clone(&progress_log);
    let dest = store
        .download("test-good", move |p| {
            progress_sink.lock().push(p);
        })
        .await
        .expect("good download should succeed");

    assert_eq!(dest, models_root.join("test-good"));
    assert!(store.is_downloaded("test-good"));
    good_model
        .verify(&dest)
        .expect("downloaded files must pass catalog SHA-256 verify");
    assert_eq!(dir_entry_names(&models_root), vec!["test-good".to_string()]);

    let events = progress_log.lock().clone();
    assert!(
        events.len() >= 3,
        "expected multiple streamed progress updates, got {}",
        events.len()
    );
    assert_eq!(events.first().unwrap().fraction, 0.0);
    assert_eq!(events.first().unwrap().bytes_downloaded, 0);
    assert_eq!(events.last().unwrap().fraction, 1.0);
    assert_eq!(
        events.last().unwrap().bytes_downloaded,
        (file_a.len() + file_b.len()) as u64
    );
    for pair in events.windows(2) {
        assert!(
            pair[1].fraction >= pair[0].fraction,
            "progress moved backwards: {:?} -> {:?}",
            pair[0],
            pair[1]
        );
        assert!(pair[1].bytes_downloaded >= pair[0].bytes_downloaded);
    }

    // 4. Truncating a file causes is_downloaded to return false.
    std::fs::write(dest.join("model.onnx"), b"short").unwrap();
    assert!(!store.is_downloaded("test-good"));

    // 5. remove() deletes models/<id>/ and is idempotent.
    store.remove("test-good").unwrap();
    assert!(!dest.exists());
    assert!(dir_entry_names(&models_root).is_empty());
    store.remove("test-good").unwrap();
    assert!(matches!(
        store.remove("does-not-exist"),
        Err(Error::UnknownModel(_))
    ));

    server.abort();
}

#[tokio::test]
async fn cancelling_halfway_leaves_nothing_and_retry_succeeds() {
    let payload: Vec<u8> = (0..131_072usize).map(|i| ((i * 13) % 251) as u8).collect();
    let first_chunk_sent = Arc::new(Notify::new());
    let release_server = Arc::new(Notify::new());

    let mut routes = HashMap::new();
    routes.insert(
        "/slow/model.onnx".to_string(),
        Route {
            body: payload.clone(),
            chunk_size: 32_768,
            pause_after_first: Some((Arc::clone(&first_chunk_sent), Arc::clone(&release_server))),
        },
    );

    let (base_url, server) = spawn_http_server(routes).await;

    let entry = make_entry(
        "cancel-test",
        vec![FileEntry {
            name: "model.onnx".to_string(),
            url: format!("{base_url}/slow/model.onnx"),
            sha256: sha256_hex(&payload),
            size: payload.len() as u64,
        }],
    );

    let tmp = tempfile::tempdir().unwrap();
    let models_root = tmp.path().join("models");
    let store = Arc::new(ModelStore::new(
        models_root.clone(),
        Catalog {
            models: vec![entry.clone()],
        },
    ));

    // Wait until the client has actually received and written bytes before cancelling.
    let client_received_chunk = Arc::new(Notify::new());
    let client_received_tx = Arc::clone(&client_received_chunk);

    let store_task = Arc::clone(&store);
    let download_handle = tokio::spawn(async move {
        store_task
            .download("cancel-test", move |p| {
                if p.bytes_downloaded > 0 {
                    client_received_tx.notify_waiters();
                }
            })
            .await
    });

    client_received_chunk.notified().await;

    // Cancelling another model id returns false and does not disturb the active download.
    assert!(!store.cancel("other-model"));
    assert!(store.cancel("cancel-test"));

    let res = download_handle.await.unwrap();
    assert!(
        matches!(res, Err(Error::Cancelled)),
        "expected Error::Cancelled, got {res:?}"
    );
    assert!(!store.is_downloaded("cancel-test"));
    assert!(
        dir_entry_names(&models_root).is_empty(),
        "cancelling halfway must leave nothing in models/, found {:?}",
        dir_entry_names(&models_root)
    );

    // Unblock any stale server handler and allow the retry download to stream straight through.
    release_server.notify_waiters();

    // Re-download the same model cleanly (unblock after chunk 0 immediately).
    let retry_release = Arc::clone(&release_server);
    let retry_sent = Arc::clone(&first_chunk_sent);
    let unblocker = tokio::spawn(async move {
        retry_sent.notified().await;
        retry_release.notify_waiters();
    });

    let dest = store
        .download("cancel-test", |_| {})
        .await
        .expect("new download after cancel must succeed");
    unblocker.await.unwrap();

    assert_eq!(dest, models_root.join("cancel-test"));
    assert!(store.is_downloaded("cancel-test"));
    entry.verify(&dest).unwrap();

    server.abort();
}

#[tokio::test]
async fn second_concurrent_download_is_refused() {
    let payload: Vec<u8> = (0..65_536usize).map(|i| (i % 251) as u8).collect();
    let first_chunk_sent = Arc::new(Notify::new());
    let release_server = Arc::new(Notify::new());

    let mut routes = HashMap::new();
    routes.insert(
        "/m1/model.onnx".to_string(),
        Route {
            body: payload.clone(),
            chunk_size: 16_384,
            pause_after_first: Some((Arc::clone(&first_chunk_sent), Arc::clone(&release_server))),
        },
    );
    routes.insert(
        "/m2/model.onnx".to_string(),
        Route {
            body: payload.clone(),
            chunk_size: 16_384,
            pause_after_first: None,
        },
    );

    let (base_url, server) = spawn_http_server(routes).await;

    let m1 = make_entry(
        "model-one",
        vec![FileEntry {
            name: "model.onnx".to_string(),
            url: format!("{base_url}/m1/model.onnx"),
            sha256: sha256_hex(&payload),
            size: payload.len() as u64,
        }],
    );
    let m2 = make_entry(
        "model-two",
        vec![FileEntry {
            name: "model.onnx".to_string(),
            url: format!("{base_url}/m2/model.onnx"),
            sha256: sha256_hex(&payload),
            size: payload.len() as u64,
        }],
    );

    let tmp = tempfile::tempdir().unwrap();
    let store = Arc::new(ModelStore::new(
        tmp.path().join("models"),
        Catalog {
            models: vec![m1, m2],
        },
    ));

    let started = Arc::new(Notify::new());
    let started_tx = Arc::clone(&started);
    let store_task = Arc::clone(&store);
    let first_handle = tokio::spawn(async move {
        store_task
            .download("model-one", move |p| {
                if p.bytes_downloaded > 0 {
                    started_tx.notify_waiters();
                }
            })
            .await
    });

    started.notified().await;

    // Starting a second download (for another model OR the same model) must be refused.
    let second_other = store.download("model-two", |_| {}).await.unwrap_err();
    assert!(
        matches!(second_other, Error::DownloadInProgress),
        "expected DownloadInProgress for model-two, got {second_other:?}"
    );
    let second_same = store.download("model-one", |_| {}).await.unwrap_err();
    assert!(
        matches!(second_same, Error::DownloadInProgress),
        "expected DownloadInProgress for model-one, got {second_same:?}"
    );

    // Release the first download and verify it completes cleanly, then model-two can download.
    release_server.notify_waiters();
    first_handle
        .await
        .unwrap()
        .expect("first download should finish");
    assert!(store.is_downloaded("model-one"));

    store
        .download("model-two", |_| {})
        .await
        .expect("second download should succeed after first finishes");
    assert!(store.is_downloaded("model-two"));

    server.abort();
}

#[test]
fn generated_speed_test_audio_is_deterministic_stereo_and_non_silent() {
    let a = SpeedTest::generate_test_audio(SpeedTest::CLIP_SECONDS);
    let b = SpeedTest::generate_test_audio(SpeedTest::CLIP_SECONDS);
    assert_eq!(
        a, b,
        "generated test audio must use a fixed deterministic seed"
    );
    assert_eq!(a[0].len(), SpeedTest::CLIP_SECONDS * SAMPLE_RATE as usize);
    assert_eq!(a[1].len(), SpeedTest::CLIP_SECONDS * SAMPLE_RATE as usize);
    assert_ne!(a[0], a[1], "stereo channels should differ");

    for ch in &a {
        assert!(ch.iter().all(|s| s.is_finite() && *s >= -1.0 && *s <= 1.0));
        let rms =
            (ch.iter().map(|s| (*s as f64) * (*s as f64)).sum::<f64>() / ch.len() as f64).sqrt();
        assert!(
            rms > 0.1,
            "generated audio should have audible energy, rms={rms}"
        );
    }
}

#[cfg(feature = "fake-model")]
#[test]
fn fake_model_speed_test_returns_positive_speed_under_5s_and_supports_cancel() {
    let tmp = tempfile::tempdir().unwrap();
    let model = ModelEntry::fake();

    let started = Instant::now();
    let result = SpeedTest::run_all(
        &model,
        tmp.path(),
        &[Provider::Cpu],
        Speed::Balanced,
        Arc::new(AtomicBool::new(false)),
    )
    .expect("fake speed test should succeed");
    let elapsed = started.elapsed();

    assert!(
        elapsed.as_secs_f64() < 5.0,
        "fake speed test took {:.2} s (>= 5 s)",
        elapsed.as_secs_f64()
    );
    assert!(
        result.speed_x.is_finite() && result.speed_x > 0.0,
        "expected positive finite speed_x, got {}",
        result.speed_x
    );
    assert_eq!(result.provider, Provider::Cpu);
    assert_eq!(
        result.provider_speeds,
        vec![(Provider::Cpu, result.speed_x)]
    );

    // Pre-cancelled flag stops immediately with Error::Cancelled.
    let cancelled = Arc::new(AtomicBool::new(true));
    let err = SpeedTest::run_all(
        &model,
        tmp.path(),
        &[Provider::Cpu],
        Speed::Balanced,
        cancelled,
    )
    .unwrap_err();
    assert!(
        matches!(err, Error::Cancelled),
        "expected Error::Cancelled, got {err:?}"
    );

    // No provider to test (none works with this model) fails cleanly with ProviderUnavailable.
    let err = SpeedTest::run_all(
        &model,
        tmp.path(),
        &[],
        Speed::Balanced,
        Arc::new(AtomicBool::new(false)),
    )
    .unwrap_err();
    assert!(
        matches!(err, Error::ProviderUnavailable(_)),
        "expected Error::ProviderUnavailable, got {err:?}"
    );
}

#[test]
#[ignore = "requires locally downloaded scnet.int8.onnx (set ENCORE_TEST_SCNET_DIR or place in models/scnet-base)"]
fn scnet_cpu_speed_test_returns_realistic_speed() {
    let catalog = Catalog::embedded().unwrap();
    let scnet = catalog.get("scnet-base").unwrap();
    let graph_name = scnet.graph().unwrap();

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(env_dir) = std::env::var("ENCORE_TEST_SCNET_DIR") {
        candidates.push(PathBuf::from(env_dir));
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    candidates.push(manifest_dir.join("bench-data").join("models"));
    candidates.push(manifest_dir.join("models").join("scnet-base"));
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        candidates.push(
            home.join("Library")
                .join("Application Support")
                .join("de.lagmoellertim.encore")
                .join("models")
                .join("scnet-base"),
        );
        candidates.push(
            home.join(".local")
                .join("share")
                .join("de.lagmoellertim.encore")
                .join("models")
                .join("scnet-base"),
        );
    }
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(
            PathBuf::from(local_app_data)
                .join("de.lagmoellertim.encore")
                .join("models")
                .join("scnet-base"),
        );
    }

    let model_dir = candidates
        .iter()
        .find(|d| d.join(graph_name).exists())
        .cloned()
        .unwrap_or_else(|| {
            panic!(
                "Could not find `{graph_name}` in any of {candidates:?}. \
                 Download SCNet or set ENCORE_TEST_SCNET_DIR to the folder containing {graph_name}."
            )
        });

    scnet
        .verify(&model_dir)
        .expect("SCNet file must match catalog SHA-256");

    let started = Instant::now();
    let result = SpeedTest::run_all(
        scnet,
        &model_dir,
        &[Provider::Cpu],
        Speed::Balanced,
        Arc::new(AtomicBool::new(false)),
    )
    .expect("SCNet CPU speed test should succeed");
    let wall_secs = started.elapsed().as_secs_f64();

    eprintln!(
        "SCNet CPU speed test: speed_x={:.2}x provider={} wall={:.2}s",
        result.speed_x,
        result.provider.as_str(),
        wall_secs
    );

    assert_eq!(result.provider, Provider::Cpu);
    assert!(
        (0.5..=10.0).contains(&result.speed_x),
        "expected SCNet CPU speed_x in 0.5..=10.0, got {:.2}x (wall {:.2}s)",
        result.speed_x,
        wall_secs
    );
}
