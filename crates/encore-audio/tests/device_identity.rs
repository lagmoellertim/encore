use crossbeam_channel::unbounded;
use encore_audio::{list_input_devices, start_mic_pitch_tracking_full};

#[test]
fn test_device_identity_and_duplicate_names() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/synthesized_test.wav");
    assert!(fixture.exists(), "Test fixture must exist");

    // Configure two fake mics with identical base names
    let fixture_str = fixture.to_str().unwrap();
    let env_val = format!(
        "USB Audio Device={},USB Audio Device={}",
        fixture_str, fixture_str
    );
    std::env::set_var("ENCORE_FAKE_MICS", &env_val);

    let devices = list_input_devices().expect("list_input_devices should succeed");

    // Find the two fake devices
    let dev1 = devices
        .iter()
        .find(|d| d.id == "fake:1")
        .expect("fake:1 should exist");
    let dev2 = devices
        .iter()
        .find(|d| d.id == "fake:2")
        .expect("fake:2 should exist");

    assert_eq!(dev1.name, "USB Audio Device");
    assert_eq!(dev2.name, "USB Audio Device");

    // Display names must have stable suffixes numbered by sorted ID
    assert_eq!(dev1.display_name, "USB Audio Device");
    assert_eq!(dev2.display_name, "USB Audio Device (2)");

    // Test 1: Opening by exact ID works for both devices
    let (tx1, rx1) = unbounded::<encore_audio::PitchHop>();
    let stream1 = start_mic_pitch_tracking_full(Some("fake:1"), None, Some(1.0), tx1)
        .expect("Opening fake:1 by ID should succeed");
    assert!(stream1.is_running());

    let (tx2, rx2) = unbounded::<encore_audio::PitchHop>();
    let stream2 = start_mic_pitch_tracking_full(Some("fake:2"), None, Some(1.0), tx2)
        .expect("Opening fake:2 by ID should succeed");
    assert!(stream2.is_running());

    // Both should receive pitch packets independently
    let pitch1 = rx1.recv_timeout(std::time::Duration::from_secs(2));
    let pitch2 = rx2.recv_timeout(std::time::Duration::from_secs(2));
    assert!(pitch1.is_ok(), "Stream 1 should receive pitch events");
    assert!(pitch2.is_ok(), "Stream 2 should receive pitch events");

    drop(stream1);
    drop(stream2);

    // Test 2: Strictly verify that no code path opens a device by name
    let (tx_fail, _) = unbounded::<encore_audio::PitchHop>();
    let res_by_name =
        start_mic_pitch_tracking_full(Some("USB Audio Device"), None, Some(1.0), tx_fail);
    assert!(res_by_name.is_err(), "Opening by device name must fail");
    let err_msg = res_by_name.err().unwrap().to_string();
    assert!(
        err_msg.contains("Invalid audio device id") || err_msg.contains("not found"),
        "Error message should indicate invalid device id format or not found, got: {}",
        err_msg
    );

    // Also verify non-existent fake ID fails
    let (tx_fail2, _) = unbounded::<encore_audio::PitchHop>();
    let res_bad_fake = start_mic_pitch_tracking_full(Some("fake:99"), None, Some(1.0), tx_fail2);
    assert!(
        res_bad_fake.is_err(),
        "Opening nonexistent fake ID must fail"
    );
}
