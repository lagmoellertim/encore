use encore_stems::providers::{
    accelerator_duty_cycle, available_options, build_session_builder, chunk_sleep_duration,
    intra_op_threads, options_for, options_for_with_available, pace_chunk, resolve_run_on,
    session_config_for_cores, Provider, ResolvedRunOn, RunOn, Speed,
};
use encore_stems::{Catalog, Error};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

#[test]
fn duality_with_saved_ai_accelerator_falls_back_to_best_and_scnet_processor_stays_processor() {
    let catalog = Catalog::embedded().expect("embedded catalog");
    let duality = catalog.get("duality").expect("duality model");
    let scnet = catalog.get("scnet-base").expect("scnet-base model");

    // Simulate a macOS host with every execution provider available.
    let all_available = [
        RunOn::Best,
        RunOn::Processor,
        RunOn::GraphicsCard,
        RunOn::AiAccelerator,
    ];

    // Duality's catalog `runs_on` is ["cpu", "webgpu"], so AI accelerator is unsupported
    // and must fall back to Best (reporting the fallback for the Performance notice).
    let duality_before_test = resolve_run_on(RunOn::AiAccelerator, duality, &all_available, None);
    assert_eq!(
        duality_before_test,
        ResolvedRunOn {
            requested: RunOn::AiAccelerator,
            effective: RunOn::Best,
            provider: Provider::Cpu,
            fell_back: true,
        }
    );

    // Once a speed test shows WebGPU is fastest for Duality, Best resolves to WebGPU.
    let duality_after_test = resolve_run_on(
        RunOn::AiAccelerator,
        duality,
        &all_available,
        Some(Provider::WebGpu),
    );
    assert_eq!(
        duality_after_test,
        ResolvedRunOn {
            requested: RunOn::AiAccelerator,
            effective: RunOn::Best,
            provider: Provider::WebGpu,
            fell_back: true,
        }
    );

    // SCNet with Processor stays Processor with no fallback.
    let scnet_cpu = resolve_run_on(
        RunOn::Processor,
        scnet,
        &all_available,
        Some(Provider::WebGpu),
    );
    assert_eq!(
        scnet_cpu,
        ResolvedRunOn {
            requested: RunOn::Processor,
            effective: RunOn::Processor,
            provider: Provider::Cpu,
            fell_back: false,
        }
    );
}

#[test]
fn options_for_filters_by_model_runs_on_and_always_keeps_best() {
    let catalog = Catalog::embedded().expect("embedded catalog");
    let duality = catalog.get("duality").expect("duality model");
    let scnet = catalog.get("scnet-base").expect("scnet-base model");

    let all_available = [
        RunOn::Best,
        RunOn::Processor,
        RunOn::GraphicsCard,
        RunOn::AiAccelerator,
    ];
    assert_eq!(
        options_for_with_available(duality, &all_available),
        vec![RunOn::Best, RunOn::Processor, RunOn::GraphicsCard]
    );
    assert_eq!(
        options_for_with_available(scnet, &all_available),
        vec![RunOn::Best, RunOn::Processor, RunOn::GraphicsCard]
    );

    // On a CPU-only machine, GraphicsCard is not offered and a saved GraphicsCard falls back.
    let cpu_only = [RunOn::Best, RunOn::Processor];
    assert_eq!(
        options_for_with_available(duality, &cpu_only),
        vec![RunOn::Best, RunOn::Processor]
    );
    let resolved = resolve_run_on(
        RunOn::GraphicsCard,
        duality,
        &cpu_only,
        Some(Provider::WebGpu),
    );
    assert_eq!(
        resolved,
        ResolvedRunOn {
            requested: RunOn::GraphicsCard,
            effective: RunOn::Best,
            provider: Provider::Cpu,
            fell_back: true,
        }
    );

    // Best with no speed test defaults to CPU; with a valid fastest_tested it picks it.
    let best_untested = resolve_run_on(RunOn::Best, duality, &all_available, None);
    assert_eq!(best_untested.provider, Provider::Cpu);
    assert!(!best_untested.fell_back);

    let best_tested = resolve_run_on(RunOn::Best, duality, &all_available, Some(Provider::WebGpu));
    assert_eq!(best_tested.provider, Provider::WebGpu);
    assert!(!best_tested.fell_back);
}

#[test]
fn available_options_always_starts_with_best_and_processor() {
    let opts = available_options();
    eprintln!("detected available_options={opts:?}");
    assert!(opts.len() >= 2);
    assert_eq!(opts[0], RunOn::Best);
    assert_eq!(opts[1], RunOn::Processor);

    #[cfg(not(target_os = "macos"))]
    assert!(
        !opts.contains(&RunOn::AiAccelerator),
        "AI accelerator must only be available on macOS"
    );

    let catalog = Catalog::embedded().expect("embedded catalog");
    let scnet = catalog.get("scnet-base").expect("scnet-base");
    let model_opts = options_for(scnet);
    assert!(model_opts.contains(&RunOn::Best));
    assert!(model_opts.contains(&RunOn::Processor));
    assert!(
        !model_opts.contains(&RunOn::AiAccelerator),
        "SCNet catalog does not enable CoreML"
    );

    // If WebGPU is reported available, building a WebGPU SessionBuilder must succeed.
    let cache_dir = tempfile::tempdir().expect("temp cache dir");
    if opts.contains(&RunOn::GraphicsCard) {
        let cfg = session_config_for_cores(Provider::WebGpu, Speed::Balanced, 8);
        let builder = build_session_builder(&cfg, cache_dir.path())
            .expect("WebGPU SessionBuilder should succeed when GraphicsCard is available");
        drop(builder);
    }

    // On macOS, if CoreML is reported available, building a CoreML SessionBuilder must succeed.
    #[cfg(target_os = "macos")]
    if opts.contains(&RunOn::AiAccelerator) {
        let cfg = session_config_for_cores(Provider::CoreMl, Speed::Balanced, 8);
        let builder = build_session_builder(&cfg, cache_dir.path())
            .expect("CoreML SessionBuilder should succeed when AiAccelerator is available");
        drop(builder);
    }
}

#[test]
fn eight_core_machine_builds_sessions_with_2_4_and_8_intra_op_threads() {
    assert_eq!(intra_op_threads(Speed::Slow, 8), 2);
    assert_eq!(intra_op_threads(Speed::Balanced, 8), 4);
    assert_eq!(intra_op_threads(Speed::Fast, 8), 8);

    // Small core counts always clamp to at least 1 thread.
    for cores in [0, 1, 2, 3] {
        assert_eq!(intra_op_threads(Speed::Slow, cores), 1);
    }
    assert_eq!(intra_op_threads(Speed::Balanced, 1), 1);
    assert_eq!(intra_op_threads(Speed::Fast, 0), 1);

    let cache_dir = tempfile::tempdir().expect("temp cache dir");

    for (speed, expected_threads) in [
        (Speed::Slow, 2usize),
        (Speed::Balanced, 4usize),
        (Speed::Fast, 8usize),
    ] {
        let cfg = session_config_for_cores(Provider::Cpu, speed, 8);
        assert_eq!(cfg.provider, Provider::Cpu);
        assert_eq!(cfg.intra_threads, expected_threads);
        assert_eq!(cfg.duty_cycle, None);

        // Verify the config produces a valid ONNX Runtime SessionBuilder without error.
        let builder = build_session_builder(&cfg, cache_dir.path())
            .expect("CPU SessionBuilder should build cleanly");
        drop(builder);
    }
}

#[test]
fn accelerator_duty_cycle_and_chunk_pacing_match_25_50_100_percent() {
    assert_eq!(accelerator_duty_cycle(Speed::Slow), Some(0.25));
    assert_eq!(accelerator_duty_cycle(Speed::Balanced), Some(0.50));
    assert_eq!(accelerator_duty_cycle(Speed::Fast), None);

    let gpu_slow = session_config_for_cores(Provider::WebGpu, Speed::Slow, 8);
    assert_eq!(gpu_slow.duty_cycle, Some(0.25));
    assert_eq!(gpu_slow.intra_threads, 2);

    let gpu_balanced = session_config_for_cores(Provider::WebGpu, Speed::Balanced, 8);
    assert_eq!(gpu_balanced.duty_cycle, Some(0.50));
    assert_eq!(gpu_balanced.intra_threads, 4);

    let gpu_fast = session_config_for_cores(Provider::WebGpu, Speed::Fast, 8);
    assert_eq!(gpu_fast.duty_cycle, None);
    assert_eq!(gpu_fast.intra_threads, 8);

    let coreml_slow = session_config_for_cores(Provider::CoreMl, Speed::Slow, 8);
    assert_eq!(coreml_slow.duty_cycle, Some(0.25));

    // 25% busy => sleep 3x busy time (100 ms busy -> 300 ms sleep; 100 / 400 = 25%).
    assert_eq!(
        chunk_sleep_duration(Duration::from_millis(100), Some(0.25)),
        Some(Duration::from_millis(300))
    );
    // 50% busy => sleep 1x busy time (100 ms busy -> 100 ms sleep; 100 / 200 = 50%).
    assert_eq!(
        chunk_sleep_duration(Duration::from_millis(100), Some(0.50)),
        Some(Duration::from_millis(100))
    );
    // Fast / CPU => no sleep.
    assert_eq!(chunk_sleep_duration(Duration::from_millis(100), None), None);

    // Cancelled pace_chunk returns Cancelled immediately without sleeping the full duration.
    let cancel = AtomicBool::new(true);
    let t0 = Instant::now();
    let err = pace_chunk(Duration::from_secs(10), Some(0.25), &cancel).unwrap_err();
    assert!(matches!(err, Error::Cancelled));
    assert!(t0.elapsed() < Duration::from_millis(100));

    // Uncancelled pace_chunk sleeps roughly the expected short duration.
    let uncancelled = AtomicBool::new(false);
    let t1 = Instant::now();
    pace_chunk(Duration::from_millis(30), Some(0.50), &uncancelled).unwrap();
    assert!(t1.elapsed() >= Duration::from_millis(20));
}

#[cfg(not(target_os = "macos"))]
#[test]
fn coreml_session_builder_is_unavailable_off_macos() {
    let cache_dir = tempfile::tempdir().expect("temp cache dir");
    let cfg = session_config_for_cores(Provider::CoreMl, Speed::Balanced, 8);
    // SessionBuilder has no Debug, so no unwrap_err.
    let Err(err) = build_session_builder(&cfg, cache_dir.path()) else {
        panic!("CoreML must be unavailable off macOS");
    };
    assert!(matches!(err, Error::ProviderUnavailable(_)));
}

#[test]
#[ignore = "requires locally downloaded scnet.int8.onnx (set ENCORE_TEST_SCNET_DIR or place in models/scnet-base)"]
fn scnet_speed_test_processor_and_graphics_card() {
    use encore_stems::separate::{open_model_session, separate_samples_with_session, SAMPLE_RATE};
    use encore_stems::{null_db, SeparateOptions};
    use std::path::PathBuf;

    let catalog = Catalog::embedded().expect("embedded catalog");
    let scnet = catalog.get("scnet-base").expect("scnet-base model");
    let graph_name = scnet.graph().expect("scnet graph");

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

    // 10 s of deterministic generated stereo audio (44.1 kHz).
    let clip_secs = 10usize;
    let frames = SAMPLE_RATE as usize * clip_secs;
    let left: Vec<f32> = (0..frames)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            (2.0 * std::f32::consts::PI * 220.0 * t).sin() * 0.35
                + (2.0 * std::f32::consts::PI * 554.37 * t).sin() * 0.2
                + (((i * 7919) % 1000) as f32 / 1000.0 - 0.5) * 0.15
        })
        .collect();
    let right: Vec<f32> = (0..frames)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            (2.0 * std::f32::consts::PI * 330.0 * t).sin() * 0.35
                + (2.0 * std::f32::consts::PI * 659.25 * t).sin() * 0.2
                + (((i * 6271) % 1000) as f32 / 1000.0 - 0.5) * 0.15
        })
        .collect();
    let mix = [left, right];

    let available = available_options();
    eprintln!("available_options={available:?}");

    let run_provider = |provider: Provider| -> f64 {
        let opts = SeparateOptions::new(model_dir.clone())
            .with_provider(provider)
            .with_speed(Speed::Fast);
        let t_load = Instant::now();
        let (mut session, config) = open_model_session(scnet, &opts).expect("open SCNet session");
        let load_s = t_load.elapsed().as_secs_f64();

        let t_sep = Instant::now();
        let cancel = AtomicBool::new(false);
        let sep = separate_samples_with_session(
            &mut session,
            &mix,
            scnet,
            config.duty_cycle,
            &cancel,
            |_, _, _| {},
        )
        .expect("SCNet separation succeeded");
        let sep_s = t_sep.elapsed().as_secs_f64();
        let speed_x = clip_secs as f64 / sep_s;

        for (c, mix_ch) in mix.iter().enumerate() {
            let sum: Vec<f32> = sep.vocals[c]
                .iter()
                .zip(&sep.instrumental[c])
                .map(|(v, i)| v + i)
                .collect();
            let residual = null_db(mix_ch, &sum);
            assert!(
                residual < -120.0,
                "provider={} channel {c} null residual {residual:.2} dB >= -120 dB",
                provider.as_str()
            );
        }

        eprintln!(
            "SCNet speed test provider={} intra_threads={} load_s={load_s:.2} separate_s={sep_s:.2} speed_x={speed_x:.2}x",
            provider.as_str(),
            config.intra_threads
        );
        assert!(speed_x.is_finite() && speed_x > 0.0);
        speed_x
    };

    let cpu_speed = run_provider(Provider::Cpu);
    eprintln!("Processor (CPU) speed: {cpu_speed:.2}x real time");

    if available.contains(&RunOn::GraphicsCard) {
        let gpu_speed = run_provider(Provider::WebGpu);
        eprintln!("Graphics card (WebGPU) speed: {gpu_speed:.2}x real time");
    } else {
        eprintln!("Graphics card (WebGPU) not available on this host; skipped");
    }
}
