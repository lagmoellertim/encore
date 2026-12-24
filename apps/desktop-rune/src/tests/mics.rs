//! Mics that come, go and come back, and measuring their delay, with fake ones.

use super::{own, Home, Screen};
use crate::commands::mics as cmd;
use crate::mics::{
    FreeInputTarget, Mic, MicColor, MicListenMode, MicListenRequest, MicListenTarget,
};
use crate::screens::settings;
use crate::shell::TabRoute;

fn mic(s: &Screen, number: u32) -> Mic {
    let all = cmd::mics_list(&s.state()).unwrap();
    let found = all.iter().find(|m| m.number == number).cloned();
    found.unwrap_or_else(|| panic!("no mic {number} in {all:?}"))
}

fn open_mics(s: &Screen) -> Vec<String> {
    s.state().mic_registry.active_mic_numbers()
}

fn listen(s: &Screen, mics: MicListenTarget, mode: MicListenMode) -> String {
    let voice = false;
    let req = MicListenRequest { mics, mode, voice };
    s.wait(cmd::mics_listen(&s.state(), req)).unwrap()
}

#[test]
fn mics_keep_their_number_colour_and_delay_and_come_back() {
    let Some(run) = own::run() else {
        let home = Home::of(
            module_path!(),
            "mics_keep_their_number_colour_and_delay_and_come_back",
        );
        let wav = |n: u32| home.path(&format!("mic-{n}.wav"));
        for n in 1..=5 {
            std::fs::copy(own::sound(), wav(n)).unwrap();
        }
        let mics = |ns: &[u32]| {
            let all: Vec<_> = ns
                .iter()
                .map(|n| wav(*n).to_string_lossy().into_owned())
                .collect();
            all.join(",")
        };
        home.run("add", &[("ENCORE_FAKE_MICS", &mics(&[1, 2]))]);
        let second = wav(2);
        home.run(
            "unplug",
            &[
                ("ENCORE_FAKE_MICS", &mics(&[1, 2])),
                ("ENCORE_TEST_UNPLUG", second.to_str().unwrap()),
            ],
        );
        home.run("free", &[("ENCORE_FAKE_MICS", &mics(&[1, 2, 3, 4, 5]))]);
        return;
    };
    let mut s = Screen::real();
    let st = s.state();
    assert!(open_mics(&s).is_empty());
    match run.as_str() {
        "add" => {
            for (id, color) in [("fake:1", "cyan"), ("fake:2", "pink")] {
                let color: MicColor = serde_json::from_value(color.into()).unwrap();
                cmd::mic_add(&st, id.into(), 1, Some(color)).unwrap();
            }
            cmd::device_set_latency(&st, "fake:1".into(), 45, None).unwrap();
            s.app().switch_tab(TabRoute::Settings);
            s.app().settings_ui.section = settings::MICS;
            s.until_said("Mic 2");
        }
        "unplug" => {
            let color = |s: &Screen, n| serde_json::to_value(mic(s, n).color).unwrap();
            assert_eq!((color(&s, 1), color(&s, 2)), ("cyan".into(), "pink".into()));
            assert_eq!(mic(&s, 1).latency_ms, 45);
            assert!(mic(&s, 1).connected && mic(&s, 2).connected);
            let file = std::env::var("ENCORE_TEST_UNPLUG").unwrap();
            let kept = std::fs::read(&file).unwrap();
            std::fs::remove_file(&file).unwrap();
            s.until_said("Pink mic disconnected");
            assert!(mic(&s, 1).connected && !mic(&s, 2).connected);
            std::fs::write(&file, kept).unwrap();
            s.until_said("Pink mic is back");
            assert!(mic(&s, 2).connected);
            let lease = listen(
                &s,
                MicListenTarget::Numbers(vec![1, 2]),
                MicListenMode::Pitch,
            );
            assert_eq!(open_mics(&s), ["1", "2"]);
            s.wait(cmd::mics_release(&st, lease)).unwrap();
            assert!(open_mics(&s).is_empty());
        }
        _ => {
            let input = |n: u32| FreeInputTarget {
                device_id: format!("fake:{n}"),
                channel: 1,
            };
            let free = MicListenTarget::FreeInputs(vec![input(3), input(4), input(5)]);
            let lease = listen(&s, free, MicListenMode::Level);
            assert_eq!(open_mics(&s), ["fake:3:1", "fake:4:1", "fake:5:1"]);
            s.wait(cmd::mics_release(&st, lease)).unwrap();
            assert!(open_mics(&s).is_empty());
            let one = MicListenTarget::FreeInputs(vec![input(3)]);
            let lease = listen(&s, one, MicListenMode::Level);
            let heard = s.wait(cmd::mic_first_voice(&st, lease.clone(), 5000, vec![]));
            let heard = heard.unwrap();
            assert_eq!(
                (heard.device_id.as_str(), heard.mic_number),
                ("fake:3", None)
            );
            s.wait(cmd::mics_release(&st, lease)).unwrap();
        }
    }
}

#[test]
fn the_delay_of_each_mic_is_measured_with_clicks() {
    let Some(run) = own::run() else {
        let home = Home::of(
            module_path!(),
            "the_delay_of_each_mic_is_measured_with_clicks",
        );
        home.run("good", &[("ENCORE_FAKE_MICS", "a=replay:40,b=replay:80")]);
        home.run("deaf", &[("ENCORE_FAKE_MICS", "a=replay:50:4")]);
        return;
    };
    let mut s = Screen::real();
    let st = s.state();
    let events = s.app().backend.events.clone();
    // The results land in the mic setup's card only when it is open: listen in on the measuring itself
    let measured = |s: &Screen, ids: &[&str]| {
        let own = crate::backend::events::AppEvents::new();
        own.attach_state(s.state());
        let ids = ids.iter().map(|i| i.to_string()).collect();
        crate::commands::calibration::latency_calibrate_start(&st, own.clone(), ids).unwrap();
        own
    };
    let results = |own: &crate::backend::events::AppEvents, seconds: u64| {
        use crate::backend::events::AppEvent as E;
        let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
        let (mut played, mut heard) = (0, 0);
        while std::time::Instant::now() < end {
            for ev in own.drain() {
                match ev {
                    E::LatencyCalibrationClickPlayed(c) => {
                        assert_eq!(c.click_index, played, "each click is announced as it plays");
                        played += 1;
                    }
                    E::LatencyCalibrationClick(c) => {
                        assert!(c.click_index < played, "heard before it was played");
                        heard += 1;
                    }
                    E::LatencyCalibrationResult(r) => return (heard, Some(r.results)),
                    _ => {}
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        (heard, None)
    };
    if run == "good" {
        cmd::mic_add(&st, "fake:1".into(), 1, None).unwrap();
        cmd::mic_add(&st, "fake:2".into(), 1, None).unwrap();
        let (heard, found) = results(&measured(&s, &["fake:1", "fake:2"]), 15);
        assert_eq!(heard, 8);
        for r in found.expect("results") {
            let want = if r.device_id == "fake:1" { 40 } else { 80 };
            assert!(r.good && r.clicks_heard >= 6, "{r:?}");
            assert!((r.median_ms.unwrap() - want).abs() <= 5, "{r:?}");
        }
        assert!(
            !mic(&s, 1).calibrated,
            "it is kept only once the player says so"
        );
    } else {
        // Its number was kept from the run before
        if cmd::mics_list(&st).unwrap().is_empty() {
            cmd::mic_add(&st, "fake:1".into(), 1, None).unwrap();
        }
        let (_, found) = results(&measured(&s, &["fake:1"]), 15);
        let r = found.expect("results").remove(0);
        assert!(
            !r.good && r.clicks_heard == 4 && r.reason.is_some(),
            "{r:?}"
        );
        let again = measured(&s, &["fake:1"]);
        std::thread::sleep(std::time::Duration::from_secs(1));
        crate::commands::calibration::latency_calibrate_cancel(&st).unwrap();
        let (heard, found) = results(&again, 3);
        assert!(heard < 8 && found.is_none(), "cancelling stops the clicks");
    }
    drop(events);
}
