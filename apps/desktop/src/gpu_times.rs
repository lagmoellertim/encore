//! Debug builds: `ENCORE_DEBUG_GPU_TIMES=1` draws every scene offscreen (or those named, separated by commas) and
//! prints what a frame costs, instead of opening the window. `ENCORE_DEBUG_GPU_SCALE` sets the pixels per point.

use crate::app::EncoreApp;
use rune::tooling::{HeadlessStepper, HeadlessStepperConfig};
use rune::{App, AppSpec};

pub fn run(spec: AppSpec<EncoreApp>, scenes: &[String]) {
    let scale = std::env::var("ENCORE_DEBUG_GPU_SCALE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2.0);
    let config = HeadlessStepperConfig::default()
        .size(1280.0, 720.0)
        .scale(scale)
        .fps(120.0);
    let mut app = match HeadlessStepper::new(App::new(spec), config) {
        Ok(app) => app,
        Err(e) => return eprintln!("no offscreen drawing: {e}"),
    };
    // The songs come in from another thread
    for _ in 0..60 {
        let _ = app.step_frame();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    println!(
        "{:22}{:>8}{:>8}{:>8}{:>8}{:>8}{:>9}",
        "scene", "cpu", "gpu", "gpu95", "passes", "layers", "drawn"
    );
    let all = crate::app::scenes();
    for name in scenes {
        if let Some(scene) = all.iter().find(|s| s.0 == name) {
            let set = scene.1;
            app.update(move |s, _| set(s));
        }
        let _ = app.step_frames(40);
        let Ok(times) = app.step_frames(60) else {
            continue;
        };
        let at = |mut v: Vec<f64>, p: f64| {
            v.sort_by(f64::total_cmp);
            v[((v.len() - 1) as f64 * p) as usize]
        };
        let gpu: Vec<f64> = times.iter().map(|t| t.gpu_ms.unwrap_or(f64::NAN)).collect();
        let last = &times[times.len() - 1];
        println!(
            "{name:22}{:8.2}{:8.2}{:8.2}{:8}{:8}{:9}",
            at(times.iter().map(|t| t.total_cpu_ms()).collect(), 0.5),
            at(gpu.clone(), 0.5),
            at(gpu, 0.95),
            last.extra_passes,
            last.layer_targets,
            last.instance_count
        );
    }
}
