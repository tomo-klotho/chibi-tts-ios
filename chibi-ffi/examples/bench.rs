//! Speed of the native (scalar) build: cargo run --release --example bench -- ../models/chibi-tts-int4.gguf
use chibi_tts::model::{Model, Options};
use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).expect("usage: bench <model.gguf>");
    let bytes = chibi_core::memory::leak_aligned(&std::fs::read(&path).expect("read the GGUF"));
    let file = chibi_core::gguf::read(bytes).expect("parse the GGUF");
    let model = Model::new(&file).expect("load the model");
    let symbols = &model.config.symbols;
    let find = |name: &str| symbols.iter().position(|s| s == name).unwrap_or_else(|| panic!("no symbol {name}"));
    let (bos, eos) = (find("<bos>"), find("<eos>"));
    let phones: Vec<usize> = symbols.iter().enumerate().filter(|(_, s)| !s.starts_with('<')).map(|(i, _)| i).collect();
    let mut ids = vec![bos];
    ids.extend((0..40).map(|k| phones[(k * 7) % phones.len()]));
    ids.push(eos);
    let stress = vec![0usize; ids.len()];
    let options = Options { voice: 0, speed: 1.0, pitch_shift: 0.0, pitch_range: 1.0, seed: 0 };
    let rate = model.config.sample_rate;
    let mut best = f64::MAX;
    for run in 0..5 {
        let t = Instant::now();
        let out = model.synthesize(&ids, &stress, &options, None, None, Ok::<_, String>).expect("synthesize");
        let secs = t.elapsed().as_secs_f64();
        let audio = out.audio.len() as f64 / rate as f64;
        println!("run {run}: {audio:.2} s of audio in {secs:.3} s = {:.1}x realtime", audio / secs);
        best = best.min(secs);
    }
    println!("voices: {:?}, best run {best:.3} s", model.config.voices);
}
