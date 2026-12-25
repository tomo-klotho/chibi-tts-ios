//! chibi-tts with chibi-yomi as one engine: Japanese text -> 24 kHz audio, as chibi-runtime's js/tts.mjs Speaker
//! speaks it, and a C ABI over it (include/chibi.h). One static library holds both models, since each Rust static
//! library carries its own copy of the standard library and of chibi-core's allocator.
pub mod frontend;

use std::ffi::{CStr, CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};

use chibi_tts::model::{Model as Voice, Options};
use chibi_yomi::layer1::layer1;
use chibi_yomi::model::Model as Yomi;
use chibi_yomi::words::Words;
use frontend::{Frontend, finished, js_trim, sentences, shorter};
use unicode_normalization::UnicodeNormalization;

/// The model sometimes peaks above 1.0, which would clip in a 16-bit file; the whole clip is then scaled down.
const PEAK: f32 = 0.99;
const PITCH: [&str; 4] = ["", "L", "H", "F"];

/// Layer 1 of layout ja-l1-1 that chibi-yomi gives a sentence.
#[derive(Debug, Clone)]
pub struct Layer {
    pub tokens: String,
    pub symbols: Vec<String>,
    pub pitch: Vec<u8>,
    pub error: Option<String>,
    /// The sentence is longer than chibi-yomi reads; shorter pieces of it can be read.
    pub too_long: bool,
}

/// One call of the voice model: a sentence, or a piece of one too long for the model.
#[derive(Debug, Clone)]
pub struct Utterance {
    /// The text it was read from, before NFKC.
    pub sentence: String,
    pub ids: Vec<usize>,
    pub stress: Vec<usize>,
    /// The symbols with their pitch marks, as js/tts.mjs shows them.
    pub text: String,
}

pub struct Engine {
    voice: Voice<'static>,
    yomi: Yomi<'static>,
    words: Words,
    pub frontend: Frontend,
}

/// A copy of a model file that lives as long as the process: the models read their weights in place.
fn leak(bytes: &[u8]) -> &'static [u8] {
    chibi_core::memory::leak_aligned(bytes)
}

impl Engine {
    /// The two GGUF files' bytes, and optionally chibi-yomi's English dictionary (words.tsv).
    pub fn new(tts: &[u8], yomi: &[u8], words: Option<&str>) -> Result<Engine, String> {
        let tts_file = chibi_core::gguf::read(leak(tts)).map_err(|e| format!("chibi-tts: {e}"))?;
        let voice = Voice::new(&tts_file).map_err(|e| format!("chibi-tts: {e}"))?;
        let yomi_file = chibi_core::gguf::read(leak(yomi)).map_err(|e| format!("chibi-yomi: {e}"))?;
        let yomi = Yomi::new(&yomi_file).map_err(|e| format!("chibi-yomi: {e}"))?;
        let dictionary = match words {
            Some(tsv) => Words::parse(&tsv.nfkc().collect::<String>()).map_err(|e| format!("words.tsv: {e}"))?,
            None => Words::default(),
        };
        let frontend = Frontend::new(&voice.config.symbols);
        Ok(Engine { voice, yomi, words: dictionary, frontend })
    }

    pub fn from_paths(tts: &str, yomi: &str, words: Option<&str>) -> Result<Engine, String> {
        let read = |p: &str| std::fs::read(p).map_err(|e| format!("{p}: {e}"));
        let words = words.map(|p| std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))).transpose()?;
        Engine::new(&read(tts)?, &read(yomi)?, words.as_deref())
    }

    pub fn sample_rate(&self) -> u32 {
        self.voice.config.sample_rate as u32
    }

    pub fn voices(&self) -> &[String] {
        &self.voice.config.voices
    }

    pub fn symbols(&self) -> &[String] {
        &self.voice.config.symbols
    }

    pub fn pitch_values(&self) -> usize {
        self.voice.config.pitch_values
    }

    pub fn max_tokens(&self) -> usize {
        self.voice.config.max_tokens
    }

    /// chibi-yomi's Reader.read_layer1 of a sentence in NFKC.
    pub fn read_layer1(&self, text: &str) -> Layer {
        let (text, spans) = self.words.find(text, &Words::default());
        match self.yomi.read(&text, &spans) {
            Ok(out) => match layer1(&text, &out.tokens, &out.long) {
                Ok(l) => Layer { tokens: out.tokens, symbols: l.symbols, pitch: l.pitch, error: None, too_long: false },
                Err(e) => Layer { tokens: out.tokens, symbols: vec![], pitch: vec![], error: Some(e), too_long: false },
            },
            Err(e) => Layer { tokens: String::new(), symbols: vec![], pitch: vec![], error: Some(e), too_long: true },
        }
    }

    /// js/tts.mjs Speaker.utterances: one, or more where the sentence is longer than the reader or the
    /// voice model takes.
    pub fn utterances(&self, sentence: &str) -> Result<Vec<Utterance>, String> {
        let normalized: String = sentence.nfkc().collect();
        let layer = self.read_layer1(js_trim(&normalized));
        if layer.too_long {
            return self.pieces(sentence);
        }
        if layer.symbols.is_empty() {
            return Ok(vec![]);
        }
        checked(&layer)?;
        let Some(result) = self.frontend.from_layer1(&layer.symbols, &layer.pitch, self.pitch_values()) else {
            return Ok(vec![]);
        };
        if result.ids.len() + 12 <= self.max_tokens() {
            let text = result.symbols.iter().zip(&result.stress).map(|(s, &p)| format!("{s}{}", PITCH[p])).collect::<Vec<_>>().join(" ");
            return Ok(vec![Utterance { sentence: sentence.to_string(), ids: result.ids, stress: result.stress, text }]);
        }
        self.pieces(sentence)
    }

    /// The utterances of a sentence that is too long as it is, in smaller pieces.
    fn pieces(&self, sentence: &str) -> Result<Vec<Utterance>, String> {
        let parts = shorter(sentence);
        if parts.is_empty() {
            return Err(format!("too long to speak, and too short to split: {sentence}"));
        }
        let mut out = Vec::new();
        for part in parts {
            out.extend(self.utterances(&part)?);
        }
        Ok(out)
    }

    /// Every utterance of a text, sentence by sentence, as Speaker.speak splits it.
    pub fn plan(&self, text: &str) -> Result<Vec<Utterance>, String> {
        let mut out = Vec::new();
        for sentence in sentences(&finished(text)) {
            out.extend(self.utterances(&sentence)?);
        }
        Ok(out)
    }

    /// The samples of one utterance.
    pub fn synthesize(&self, utterance: &Utterance, voice: usize, speed: f32) -> Result<Vec<f32>, String> {
        let count = self.voices().len();
        if voice >= count {
            return Err(format!("no voice {voice}; there are {count}"));
        }
        let options = Options { voice, speed, pitch_shift: 0.0, pitch_range: 1.0, seed: 0 };
        Ok(self.voice.synthesize(&utterance.ids, &utterance.stress, &options, None, None, Ok::<_, String>)?.audio)
    }

    /// js/tts.mjs Speaker.speak: text -> audio at `sample_rate`, its peak kept under 0.99.
    pub fn speak(&self, text: &str, voice: usize, speed: f32) -> Result<Vec<f32>, String> {
        let plan = self.plan(text)?;
        if plan.is_empty() {
            return Err("chibi-tts reads Japanese sentences only.".into());
        }
        let mut audio = Vec::new();
        for utterance in &plan {
            audio.extend(self.synthesize(utterance, voice, speed)?);
        }
        limit_peak(&mut audio);
        Ok(audio)
    }
}

/// A reader's layer 1 that is not of the layout would be spoken all the same, as other sounds than the text's.
fn checked(layer: &Layer) -> Result<(), String> {
    let (symbols, pitch) = (&layer.symbols, &layer.pitch);
    if symbols.len() != pitch.len() {
        return Err(format!("the reader's layer 1 needs as many pitch values as symbols; it has {} symbols and {} pitch values",
                           symbols.len(), pitch.len()));
    }
    if symbols.first().map(String::as_str) != Some("<bos>") || symbols.last().map(String::as_str) != Some("<eos>") {
        return Err("the reader's layer 1 starts with <bos> and ends with <eos>".into());
    }
    if let Some(wrong) = pitch.iter().find(|&&p| p as usize >= PITCH.len()) {
        return Err(format!("the reader's layer 1 has the pitch value {wrong}; a pitch value is 0, 1, 2 or 3"));
    }
    Ok(())
}

/// Scales the whole clip down where it peaks above PEAK.
pub fn limit_peak(audio: &mut [f32]) {
    let loudest = audio.iter().fold(0f32, |m, v| m.max(v.abs()));
    if loudest > PEAK {
        for v in audio.iter_mut() {
            *v *= PEAK / loudest;
        }
    }
}

// ---- C ABI (include/chibi.h) ----

/// Opaque to C.
pub struct ChibiEngine(Engine);

fn set_error(error: *mut *mut c_char, message: &str) {
    if !error.is_null() {
        let text = CString::new(message.replace('\0', " ")).unwrap_or_default();
        unsafe { *error = text.into_raw() };
    }
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic".into())
}

/// A C string argument; None for a null pointer.
unsafe fn text<'a>(p: *const c_char) -> Result<Option<&'a str>, String> {
    if p.is_null() {
        return Ok(None);
    }
    unsafe { CStr::from_ptr(p) }.to_str().map(Some).map_err(|_| "a string argument is not UTF-8".to_string())
}

/// Loads the models. `words_path` may be NULL. On failure returns NULL and, when `error` is not NULL, a message there
/// to free with chibi_string_free.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn chibi_engine_new(tts_path: *const c_char, yomi_path: *const c_char, words_path: *const c_char,
                                          error: *mut *mut c_char) -> *mut ChibiEngine {
    let result = catch_unwind(|| -> Result<Engine, String> {
        let tts = unsafe { text(tts_path) }?.ok_or("tts_path is NULL")?;
        let yomi = unsafe { text(yomi_path) }?.ok_or("yomi_path is NULL")?;
        let words = unsafe { text(words_path) }?;
        Engine::from_paths(tts, yomi, words)
    });
    match result {
        Ok(Ok(engine)) => Box::into_raw(Box::new(ChibiEngine(engine))),
        Ok(Err(e)) => {
            set_error(error, &e);
            std::ptr::null_mut()
        }
        Err(p) => {
            set_error(error, &panic_message(p));
            std::ptr::null_mut()
        }
    }
}

/// Frees the engine. The model files' bytes stay in memory until the process ends.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn chibi_engine_free(engine: *mut ChibiEngine) {
    if !engine.is_null() {
        drop(unsafe { Box::from_raw(engine) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn chibi_engine_sample_rate(engine: *const ChibiEngine) -> u32 {
    if engine.is_null() { 0 } else { unsafe { &*engine }.0.sample_rate() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn chibi_engine_voice_count(engine: *const ChibiEngine) -> u32 {
    if engine.is_null() { 0 } else { unsafe { &*engine }.0.voices().len() as u32 }
}

/// The name of a voice, to free with chibi_string_free; NULL past the last.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn chibi_engine_voice_name(engine: *const ChibiEngine, index: u32) -> *mut c_char {
    if engine.is_null() {
        return std::ptr::null_mut();
    }
    match unsafe { &*engine }.0.voices().get(index as usize) {
        Some(name) => CString::new(name.as_str()).map(CString::into_raw).unwrap_or(std::ptr::null_mut()),
        None => std::ptr::null_mut(),
    }
}

/// Speaks UTF-8 text. On success returns 0 and the samples (mono float, at chibi_engine_sample_rate) in `audio` and
/// `length`, to free with chibi_audio_free. On failure returns -1 and a message in `error`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn chibi_engine_speak(engine: *const ChibiEngine, text_utf8: *const c_char, voice: u32, speed: f32,
                                            audio: *mut *mut f32, length: *mut usize, error: *mut *mut c_char) -> i32 {
    if engine.is_null() || audio.is_null() || length.is_null() {
        set_error(error, "engine, audio and length must not be NULL");
        return -1;
    }
    let engine = unsafe { &*engine };
    let result = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<f32>, String> {
        let input = unsafe { text(text_utf8) }?.ok_or("text is NULL")?;
        engine.0.speak(input, voice as usize, speed)
    }));
    match result {
        Ok(Ok(samples)) => {
            let boxed = samples.into_boxed_slice();
            unsafe {
                *length = boxed.len();
                *audio = Box::into_raw(boxed).cast::<f32>();
            }
            0
        }
        Ok(Err(e)) => {
            set_error(error, &e);
            -1
        }
        Err(p) => {
            set_error(error, &panic_message(p));
            -1
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn chibi_audio_free(audio: *mut f32, length: usize) {
    if !audio.is_null() {
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(audio, length)) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn chibi_string_free(s: *mut c_char) {
    if !s.is_null() {
        drop(unsafe { CString::from_raw(s) });
    }
}
