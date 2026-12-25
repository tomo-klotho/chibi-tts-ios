//! Checks chibi-yomi's native layer 1 against chibi-runtime's test/layer1.json, and writes what this crate makes of
//! some texts (sentences, the layer 1 of every piece it read, utterances) as JSON for tools/compare.mjs, which runs
//! js/frontend.js on the same layer 1.
//!
//!   cargo run --release --example dump -- <models folder> <layer1.json> <texts.json> <out.json>
use std::collections::BTreeMap;

use chibi_ffi::Engine;
use chibi_ffi::frontend::{finished, js_trim, sentences, shorter};
use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

fn record(engine: &Engine, piece: &str, layers: &mut BTreeMap<String, Value>) {
    let normalized: String = piece.nfkc().collect();
    let key = js_trim(&normalized).to_string();
    let layer = engine.read_layer1(&key);
    layers.insert(key, json!({"symbols": layer.symbols, "pitch": layer.pitch, "error": layer.error, "too_long": layer.too_long}));
    let split = layer.too_long
        || !layer.symbols.is_empty()
            && engine.frontend.from_layer1(&layer.symbols, &layer.pitch, engine.pitch_values())
                .is_some_and(|input| input.ids.len() + 12 > engine.max_tokens());
    if split {
        for part in shorter(piece) {
            record(engine, &part, layers);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, models, reference, texts, out] = &args[..] else {
        panic!("usage: dump <models folder> <layer1.json> <texts.json> <out.json>");
    };
    let engine = Engine::from_paths(&format!("{models}/chibi-tts-int4.gguf"), &format!("{models}/chibi-yomi-int4.gguf"),
                                    Some(&format!("{models}/words.tsv"))).expect("load the models");

    let reference: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(reference).unwrap()).unwrap();
    let (mut same_tokens, mut same_layer) = (0, 0);
    for case in &reference {
        let text = case["text"].as_str().unwrap();
        let layer = engine.read_layer1(text);
        let tokens_ok = layer.tokens == case["tokens"].as_str().unwrap();
        let layer_ok = json!(layer.symbols) == case["symbols"] && json!(layer.pitch) == case["pitch"];
        same_tokens += tokens_ok as usize;
        same_layer += layer_ok as usize;
        if !tokens_ok || !layer_ok {
            println!("differs: {text}\n  tokens  {} / {}\n  symbols {:?}", layer.tokens, case["tokens"], layer.symbols);
        }
    }
    println!("layer1.json: tokens {same_tokens}/{n}, layer 1 {same_layer}/{n}", n = reference.len());

    let texts: Vec<String> = serde_json::from_str(&std::fs::read_to_string(texts).unwrap()).unwrap();
    let mut cases = Vec::new();
    for text in &texts {
        let split = sentences(&finished(text));
        let mut layers = BTreeMap::new();
        for s in &split {
            record(&engine, s, &mut layers);
        }
        let plan = match engine.plan(text) {
            Ok(p) => json!(p.iter().map(|u| json!({"sentence": u.sentence, "ids": u.ids, "stress": u.stress, "text": u.text})).collect::<Vec<_>>()),
            Err(e) => json!({"error": e}),
        };
        cases.push(json!({"text": text, "finished": finished(text), "sentences": split, "layers": layers, "plan": plan}));
    }
    let dump = json!({"symbols": engine.symbols(), "pitch_values": engine.pitch_values(), "max_tokens": engine.max_tokens(), "cases": cases});
    std::fs::write(out, serde_json::to_string_pretty(&dump).unwrap()).unwrap();
    println!("wrote {} cases to {out}", texts.len());
}
