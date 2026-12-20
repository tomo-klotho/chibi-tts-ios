//! Writes the float32 samples of each voice speaking a text, to compare two builds bit for bit.
//!
//!   cargo run --release --example raw -- <models folder> <out prefix> "<text>"
use chibi_ffi::Engine;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, models, prefix, text] = &args[..] else {
        panic!("usage: raw <models folder> <out prefix> <text>");
    };
    let engine = Engine::from_paths(&format!("{models}/chibi-tts-int4.gguf"), &format!("{models}/chibi-yomi-int4.gguf"),
                                    Some(&format!("{models}/words.tsv"))).expect("load the models");
    for voice in 0..engine.voices().len() {
        let audio = engine.speak(text, voice, 1.0).expect("speak");
        let bytes: Vec<u8> = audio.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(format!("{prefix}-{voice}.f32"), bytes).expect("write");
        println!("voice {voice}: {} samples", audio.len());
    }
}
