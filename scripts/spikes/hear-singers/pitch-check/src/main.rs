//! Spike bd-p2.36.1 helper: feeds a WAV through `MicProcessor` (the app's mic pitch path, gain 1.0)
//! in 10 ms chunks, as a mic callback would, and prints one CSV line per hop:
//! `t_ms,midi,clarity,rms` (midi empty when the hop is unvoiced).

use encore_audio::{read_audio_file, MicProcessor};

fn main() {
    let path = std::env::args().nth(1).expect("usage: pitch-check <file.wav>");
    let (samples, rate, channels) = read_audio_file(&path).expect("read audio");
    let channels = channels.max(1);
    let mut proc = MicProcessor::new(rate, channels, 0, 1.0, None);
    let chunk = ((rate as usize) / 100).max(1) * channels;
    let hop_ms = MicProcessor::HOP_SIZE as f64 * 1000.0 / rate as f64;
    let mut hop = 0usize;
    println!("t_ms,midi,clarity,rms");
    for block in samples.chunks(chunk) {
        for r in proc.process_samples_detailed(block) {
            // Time of the hop's window centre, so it lines up with the signal it heard.
            let t = hop as f64 * hop_ms + (MicProcessor::WINDOW_SIZE as f64 / 2.0) * 1000.0 / rate as f64;
            match r {
                Some(p) => println!("{:.2},{:.3},{:.3},{:.5}", t, p.midi_note, p.clarity, p.rms),
                None => println!("{:.2},,,", t),
            }
            hop += 1;
        }
    }
}
