//! Speaks a text into a 16-bit WAV file and prints how fast and whether the audio looks sound.
//!
//!   cargo run --release --example speak -- <models folder> <out.wav> <voice index> "<text>"
use std::time::Instant;

use chibi_ffi::Engine;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, models, out, voice, text] = &args[..] else {
        panic!("usage: speak <models folder> <out.wav> <voice index> <text>");
    };
    let engine = Engine::from_paths(&format!("{models}/chibi-tts-int4.gguf"), &format!("{models}/chibi-yomi-int4.gguf"),
                                    Some(&format!("{models}/words.tsv"))).expect("load the models");
    let voice: usize = voice.parse().expect("voice index");
    for u in engine.plan(text).expect("plan") {
        println!("[{}] {}", u.sentence, u.text);
    }
    let start = Instant::now();
    let audio = engine.speak(text, voice, 1.0).expect("speak");
    let secs = start.elapsed().as_secs_f64();
    let rate = engine.sample_rate();
    let length = audio.len() as f64 / rate as f64;
    let nan = audio.iter().filter(|v| !v.is_finite()).count();
    let peak = audio.iter().fold(0f32, |m, v| m.max(v.abs()));
    let rms = (audio.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / audio.len().max(1) as f64).sqrt();
    println!("voice {} ({}): {length:.2} s of audio in {secs:.3} s = {:.1}x realtime; non-finite {nan}, peak {peak:.3}, rms {rms:.4}",
             voice, engine.voices()[voice], length / secs);
    write_wav(out, &audio, rate);
}

fn write_wav(path: &str, audio: &[f32], rate: u32) {
    let data = (audio.len() * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + data as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for v in audio {
        bytes.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    std::fs::write(path, bytes).expect("write the WAV");
}
