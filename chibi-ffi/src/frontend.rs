//! A port of chibi-runtime's js/frontend.js (fromLayer1, devoice, model input, sentences, finished, shorter): layer 1
//! of layout ja-l1-1 from chibi-yomi -> the ids and pitch marks chibi-tts reads, and text -> sentences. Keep it alike
//! with that file; tools/compare.mjs checks the two against each other.
use std::collections::{HashMap, HashSet};

use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

const PAD: &str = "<pad>";
const BOS: &str = "<bos>";
const EOS: &str = "<eos>";
const SP: &str = "<sp>";
const UNK: &str = "<unk>";
const PUNCTUATION: [&str; 3] = ["_", "?", "!"];

const HIGH: u8 = 2;
const FALL: u8 = 3;
const MORA_END: [&str; 12] = ["a", "i", "u", "e", "o", "A", "I", "U", "E", "O", "N", "cl"];
const VOICELESS_ONSETS: [&str; 15] = ["k", "s", "t", "h", "p", "f", "sh", "ch", "ts", "ky", "hy", "py", "fy", "ty", "kw"];
const FRICATIVES: [&str; 6] = ["s", "sh", "h", "f", "hy", "fy"];
const FINAL: [&str; 4] = ["_", "?", "!", EOS];

fn is_break(s: &str) -> bool {
    s == SP || s == EOS || PUNCTUATION.contains(&s)
}

/// What the model reads of one utterance.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelInput {
    pub symbols: Vec<String>,
    pub ids: Vec<usize>,
    pub stress: Vec<usize>,
    pub unknown: Vec<String>,
}

/// The model's inventory, as js/frontend.js's reader(symbols) holds it.
pub struct Frontend {
    id: HashMap<String, usize>,
    phones: HashSet<String>,
}

impl Frontend {
    pub fn new(symbols: &[String]) -> Self {
        let specials: HashSet<&str> = [PAD, BOS, EOS, SP, UNK, "_", "?", "!"].into_iter().collect();
        let mut id = HashMap::new();
        for (index, symbol) in symbols.iter().enumerate() {
            // A Map built from [symbol, index] pairs keeps the last index of a repeated symbol.
            id.insert(symbol.clone(), index);
        }
        let phones = symbols.iter().filter(|s| !specials.contains(s.as_str())).cloned().collect();
        Frontend { id, phones }
    }

    /// read.fromLayer1: symbol names the model does not have become <unk>; None when there is nothing to pronounce.
    pub fn from_layer1(&self, layer: &[String], pitch: &[u8], pitch_levels: usize) -> Option<ModelInput> {
        let mut unknown = Vec::new();
        let named: Vec<String> = layer
            .iter()
            .map(|s| {
                if self.id.contains_key(s) {
                    s.clone()
                } else {
                    unknown.push(s.clone());
                    UNK.to_string()
                }
            })
            .collect();
        if !named.iter().any(|s| self.phones.contains(s) || s == UNK) {
            return None;
        }
        Some(self.model_input(&named, pitch, pitch_levels, unknown))
    }

    /// chibi_tts.text.model_input: devoiced by rule, a fall read as high by a model with three pitch values.
    fn model_input(&self, layer: &[String], pitch: &[u8], pitch_levels: usize, unknown: Vec<String>) -> ModelInput {
        let stress: Vec<usize> = if pitch_levels == 4 {
            pitch.iter().map(|&p| p as usize).collect()
        } else {
            pitch.iter().map(|&p| if p == FALL { HIGH as usize } else { p as usize }).collect()
        };
        let symbols = self.devoice(layer, pitch);
        // Uint32Array.from turns the undefined of a missing symbol into 0.
        let ids = symbols.iter().map(|s| self.id.get(s).copied().unwrap_or(0)).collect();
        ModelInput { symbols, ids, stress, unknown }
    }

    /// Rule devoice-v2: chibi_tts.text.devoice.
    fn devoice(&self, symbols: &[String], stress: &[u8]) -> Vec<String> {
        struct Mora {
            onset: Vec<String>,
            end: usize,
            pitch: u8,
            after: String,
        }
        let mut morae: Vec<Mora> = Vec::new();
        let mut onset: Vec<String> = Vec::new();
        for (i, s) in symbols.iter().enumerate() {
            if is_break(s) {
                if let Some(last) = morae.last_mut() {
                    if last.after.is_empty() || last.after == SP {
                        last.after = s.clone();
                    }
                }
                continue;
            }
            if MORA_END.contains(&s.as_str()) {
                morae.push(Mora { onset: std::mem::take(&mut onset), end: i, pitch: stress[i], after: String::new() });
            } else if self.phones.contains(s) {
                onset.push(s.clone());
            }
        }
        let out = symbols;
        let voiceless = |s: Option<&String>| s.is_some_and(|s| VOICELESS_ONSETS.contains(&s.as_str()));
        let candidate = |m: &Mora| (out[m.end] == "i" || out[m.end] == "u") && voiceless(m.onset.last());
        let can_go = |k: usize| {
            let m = &morae[k];
            if FINAL.contains(&m.after.as_str()) || k + 1 == morae.len() {
                return m.onset.last().is_some_and(|s| s == "s") && out[m.end] == "u";
            }
            let next = &morae[k + 1];
            m.pitch != FALL && symbols[next.end] != "cl" && voiceless(next.onset.first())
        };
        let mut done = vec![false; morae.len()];
        let mut k = 0;
        while k < morae.len() {
            if !candidate(&morae[k]) || (k > 0 && done[k - 1]) || !can_go(k) {
                k += 1;
                continue;
            }
            if let Some(next) = morae.get(k + 1) {
                let fricative = next.onset.first().is_some_and(|s| FRICATIVES.contains(&s.as_str()));
                if !FINAL.contains(&morae[k].after.as_str()) && fricative && candidate(next) && can_go(k + 1) {
                    done[k + 1] = true;
                    k += 2;
                    continue;
                }
            }
            done[k] = true;
            k += 1;
        }
        let mut out = out.to_vec();
        for (j, m) in morae.iter().enumerate() {
            if done[j] {
                out[m.end] = out[m.end].to_uppercase();
            }
        }
        out
    }
}

const ENDS: &str = "。．！？!?…";
const OPENING: &str = "「『（(【〈《“‘";
const CLOSING: &str = "」』）)】〉》\"'”’";

/// JavaScript's \s, with U+FEFF as js/frontend.js's SPACE adds it (Rust's White_Space has U+0085 and not U+FEFF).
pub fn js_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// String.prototype.trim.
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(js_space)
}

fn letter_or_number(c: char) -> bool {
    matches!(c.general_category_group(), GeneralCategoryGroup::Letter | GeneralCategoryGroup::Number)
}

fn decimal_digit(c: char) -> bool {
    c.general_category() == GeneralCategory::DecimalNumber
}

/// A full-width ． between two digits (１．５) is a decimal point, not the end of a sentence.
fn decimal_point(chars: &[char], i: usize) -> bool {
    chars[i] == '．' && i > 0 && i + 1 < chars.len() && decimal_digit(chars[i - 1]) && decimal_digit(chars[i + 1])
}

/// Sentences end after 。！？ (or ． ! ? …) outside brackets, together with the closing brackets and marks right
/// after them; line breaks end one too.
pub fn sentences(text: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for line in text.split(['\r', '\n']) {
        // Runs of spaces become one, then the line is trimmed.
        let mut squeezed = String::new();
        let mut in_space = false;
        for c in line.chars() {
            if js_space(c) {
                if !in_space {
                    squeezed.push(' ');
                }
                in_space = true;
            } else {
                squeezed.push(c);
                in_space = false;
            }
        }
        let chars: Vec<char> = js_trim(&squeezed).chars().collect();
        let (mut current, mut depth, mut ended) = (String::new(), 0usize, false);
        for (i, &c) in chars.iter().enumerate() {
            if ended && (CLOSING.contains(c) || ENDS.contains(c)) {
                parts.last_mut().expect("a part ended").push(c);
                continue;
            }
            ended = false;
            current.push(c);
            if OPENING.contains(c) {
                depth += 1;
            } else if CLOSING.contains(c) && depth > 0 {
                depth -= 1;
            } else if ENDS.contains(c) && depth == 0 && !decimal_point(&chars, i) {
                parts.push(std::mem::take(&mut current));
                ended = true;
            }
        }
        if !js_trim(&current).is_empty() {
            parts.push(current);
        }
    }
    let mut merged: Vec<String> = Vec::new();
    for part in parts {
        match merged.last_mut() {
            Some(last) if !part.chars().any(letter_or_number) => last.push_str(&part),
            _ => merged.push(part),
        }
    }
    merged.into_iter().filter(|p| p.chars().any(letter_or_number)).map(|p| js_trim(&p).to_string()).collect()
}

/// 。 is added when the text ends without a final mark.
pub fn finished(text: &str) -> String {
    let body = text.trim_end_matches(js_space);
    if body.is_empty() {
        return text.to_string();
    }
    let mut end = body.len();
    while let Some(c) = body[..end].chars().next_back() {
        if !CLOSING.contains(c) {
            break;
        }
        end -= c.len_utf8();
    }
    match body[..end].chars().next_back() {
        Some(last) if ENDS.contains(last) || "、，,".contains(last) => text.to_string(),
        _ => format!("{body}。"),
    }
}

/// Smaller pieces: after 、 and the like, else two halves by characters.
pub fn shorter(text: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        current.push(c);
        if "、，,；;：:".contains(c) {
            pieces.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    if pieces.len() > 1 {
        return pieces;
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < 2 {
        return Vec::new();
    }
    let half = chars.len().div_ceil(2);
    vec![chars[..half].iter().collect(), chars[half..].iter().collect()]
}
