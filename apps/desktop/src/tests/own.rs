//! Runs with the real backend: the store, the library on disk, fake mics, plugins, downloads. Much of the backend
//! belongs to the whole process, so each run is a process of its own, on folders of its own, one at a time.

use super::{Screen, FULL_HD};
use crate::app::EncoreApp;
use crate::state::AppState;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const RUN: &str = "ENCORE_TEST_RUN";
/// The runs listen to the clock: next to each other they would starve.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// The run this process was started for, `None` in the test that starts it.
pub fn run() -> Option<String> {
    std::env::var(RUN).ok()
}

/// The folders of a test's runs: what one run saves is there in the next.
pub struct Home {
    dir: tempfile::TempDir,
    test: String,
}

impl Home {
    /// `test`: the test's path without the crate, `module_path!()` and its name.
    pub fn of(module: &str, test: &str) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        std::fs::create_dir_all(dir.path().join("songs")).unwrap();
        let module = module.split_once("::").map_or(module, |m| m.1);
        Self {
            dir,
            test: format!("{module}::{test}"),
        }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// A folder in the library with `chart` and the sound of [`sound`] as `audio.wav`.
    pub fn song(&self, name: &str, chart: &str) {
        let dir = self.path("songs").join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{name}.txt")), chart).unwrap();
        std::fs::copy(sound(), dir.join("audio.wav")).unwrap();
    }

    /// Runs the same test again as `run`, in a process of its own.
    #[track_caller]
    pub fn run(&self, run: &str, env: &[(&str, &str)]) {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let out = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &self.test, "--nocapture"])
            .env(RUN, run)
            .env("ENCORE_DATA_DIR", self.path("data"))
            .env("ENCORE_LIBRARY_DIR", self.path("songs"))
            .env("ENCORE_MUTE", "1")
            .env("ENCORE_HEADLESS", "1")
            .envs(env.iter().copied())
            .output()
            .expect("the test starts itself");
        let said = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        let (stdout, stderr) = (said(&out.stdout), said(&out.stderr));
        assert!(
            out.status.success() && stdout.contains("1 passed"),
            "{} as {run:?}: {}\n{stdout}\n{stderr}",
            self.test,
            out.status
        );
    }
}

/// 0.5 s of silence, a second each of A4 and C4, then a glide, vibrato and silence: 7.5 s.
pub fn sound() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/encore-audio/tests/fixtures/synthesized_test.wav")
}

/// One channel of 16-bit samples, 48 kHz.
pub fn write_wav(path: &Path, samples: &[i16]) {
    let bytes = samples.len() as u32 * 2;
    let mut wav = Vec::with_capacity(44 + bytes as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    for word in [16u32, 1 | 1 << 16, 48_000, 96_000, 2 | 16 << 16] {
        wav.extend(word.to_le_bytes());
    }
    wav.extend(b"data");
    wav.extend(bytes.to_le_bytes());
    wav.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    std::fs::write(path, wav).unwrap();
}

/// A plugin of the tests, built when it isn't there yet: how the host is told where it is.
pub fn plugin(name: &str) -> (String, String) {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .args(["build", "-q", "-p", name, "--message-format=json"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo runs");
    let made = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .find_map(|m| m["executable"].as_str().map(String::from));
    let made = made.unwrap_or_else(|| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    (format!("CARGO_BIN_EXE_{name}"), made)
}

impl Screen {
    /// The app as it starts for a player, on this run's folders.
    pub fn real() -> Self {
        Self::of(EncoreApp::new(true), FULL_HD)
    }

    pub fn state(&self) -> AppState {
        let state = &self.seen_app().backend.app_state;
        state.clone().expect("the real backend")
    }

    /// Waits for a command of the backend.
    pub fn wait<T>(&self, work: impl std::future::Future<Output = T>) -> T {
        let rt = self.seen_app().backend.runtime.clone();
        rt.expect("the real backend").block_on(work)
    }

    /// Lets real time pass until `is` holds.
    #[track_caller]
    pub fn until(&mut self, what: &str, seconds: u64, mut is: impl FnMut(&mut Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(seconds);
        let mut last = Instant::now();
        while !is(self) {
            let text = self.text();
            assert!(
                Instant::now() < end,
                "no {what} after {seconds} s on {}:\n{text}",
                self.name()
            );
            std::thread::sleep(Duration::from_millis(10));
            let now = Instant::now();
            self.frame((now - last).as_secs_f64());
            last = now;
        }
    }

    #[track_caller]
    pub fn until_said(&mut self, what: &str) {
        self.until(&format!("{what:?}"), 15, |s| s.text().contains(what));
    }
}
