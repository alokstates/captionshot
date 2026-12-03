//! Hindi typing (Hinglish -> हिंदी). Offline rules + common words (port of captionshot.py 1024-1105),
//! Google Input Tools lookups and the learned-word store.
use std::collections::HashMap;
use unicode_normalization::UnicodeNormalization;

const VOWELS: &[(&str, &str, &str)] = &[
    ("aa", "आ", "ा"), ("ai", "ऐ", "ै"), ("au", "औ", "ौ"), ("ou", "औ", "ौ"),
    ("ee", "ई", "ी"), ("ii", "ई", "ी"), ("oo", "ऊ", "ू"), ("uu", "ऊ", "ू"),
    ("a", "अ", ""), ("i", "इ", "ि"), ("u", "उ", "ु"), ("e", "ए", "े"), ("o", "ओ", "ो"),
];
const CONS: &[(&str, &str)] = &[
    ("ksh", "क्ष"), ("chh", "छ"), ("shr", "श्र"), ("gya", "ज्ञ"), ("gy", "ज्ञ"), ("tr", "त्र"),
    ("kh", "ख"), ("gh", "घ"), ("ch", "च"), ("jh", "झ"), ("th", "थ"), ("dh", "ध"), ("ph", "फ"),
    ("cch", "च्छ"), ("cc", "च्छ"), ("bh", "भ"), ("sh", "श"),
    ("k", "क"), ("g", "ग"), ("c", "क"), ("j", "ज"), ("t", "त"), ("d", "द"), ("n", "न"),
    ("p", "प"), ("f", "फ़"), ("b", "ब"), ("m", "म"), ("y", "य"), ("r", "र"), ("l", "ल"),
    ("v", "व"), ("w", "व"), ("s", "स"), ("h", "ह"), ("z", "ज़"), ("q", "क़"), ("x", "क्स"),
];
const VIRAMA: &str = "्";

pub const COMMON: &[(&str, &str)] = &[
    ("main", "मैं"), ("mein", "में"), ("hain", "हैं"), ("hoon", "हूँ"), ("hun", "हूँ"), ("nahi", "नहीं"),
    ("nahin", "नहीं"), ("haan", "हाँ"), ("han", "हाँ"), ("kyun", "क्यों"), ("kyon", "क्यों"), ("yahan", "यहाँ"),
    ("wahan", "वहाँ"), ("kahan", "कहाँ"), ("unhe", "उन्हें"), ("inhe", "इन्हें"), ("hum", "हम"), ("tum", "तुम"),
    ("aap", "आप"), ("ji", "जी"), ("bada", "बड़ा"), ("badi", "बड़ी"), ("bade", "बड़े"), ("sadak", "सड़क"),
    ("padh", "पढ़"), ("padha", "पढ़ा"), ("ladka", "लड़का"), ("ladki", "लड़की"), ("khana", "खाना"),
    ("kitab", "किताब"), ("accha", "अच्छा"), ("achha", "अच्छा"), ("thik", "ठीक"), ("theek", "ठीक"),
    ("order", "ऑर्डर"), ("payment", "पेमेंट"), ("office", "ऑफिस"), ("ticket", "टिकट"), ("train", "ट्रेन"),
    ("station", "स्टेशन"), ("number", "नंबर"), ("bank", "बैंक"), ("online", "ऑनलाइन"), ("phone", "फ़ोन"),
    ("mobile", "मोबाइल"), ("email", "ईमेल"), ("status", "स्टेटस"), ("done", "डन"), ("ok", "ओके"),
    ("dhanyavaad", "धन्यवाद"), ("dhanyawad", "धन्यवाद"), ("shukriya", "शुक्रिया"), ("purana", "पुराना"),
];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    V,
    C,
    X,
}

fn match_token(w: &str) -> Option<(&'static str, Kind)> {
    for len in [3, 2, 1] {
        if w.len() < len || !w.is_char_boundary(len) {
            continue;
        }
        let t = &w[..len];
        if let Some(v) = VOWELS.iter().find(|v| v.0 == t) {
            return Some((v.0, Kind::V));
        }
        if let Some(c) = CONS.iter().find(|c| c.0 == t) {
            return Some((c.0, Kind::C));
        }
    }
    None
}

/// 'mera' -> 'मेरा', 'hindi' -> 'हिंदी', 'namaste' -> 'नमस्ते'. Non-letters pass through.
pub fn to_hindi(word: &str) -> String {
    let w = word.to_lowercase();
    if let Some((_, h)) = COMMON.iter().find(|(k, _)| *k == w) {
        return h.to_string();
    }
    let mut toks: Vec<(Kind, String)> = Vec::new();
    let mut i = 0;
    while i < w.len() {
        match match_token(&w[i..]) {
            Some((t, k)) => {
                toks.push((k, t.to_string()));
                i += t.len();
            }
            None => {
                let ch = w[i..].chars().next().unwrap();
                toks.push((Kind::X, ch.to_string()));
                i += ch.len_utf8();
            }
        }
    }
    let n = toks.len();
    let mut out = String::new();
    for j in 0..n {
        let (kind, t) = (&toks[j].0, toks[j].1.as_str());
        let prev = if j > 0 { Some(&toks[j - 1]) } else { None };
        let nxt = toks.get(j + 1);
        let last = j == n - 1;
        match kind {
            Kind::X => out.push_str(t),
            Kind::V => {
                let v = VOWELS.iter().find(|v| v.0 == t).unwrap();
                let after_cons = matches!(prev, Some((Kind::C, _)));
                if !after_cons {
                    out.push_str(v.1);
                } else if t == "a" && last && n > 2 {
                    out.push('ा'); // Hinglish: final 'a' is long (mera, accha)
                } else if t == "i" && last {
                    out.push('ी'); // final 'i' is long (hindi, nahi)
                } else {
                    out.push_str(v.2);
                }
            }
            Kind::C => {
                if (t == "n" || t == "m")
                    && matches!(nxt, Some((Kind::C, nt)) if !"hyrlvw".contains(nt.chars().next().unwrap()))
                    && matches!(prev, Some((Kind::V, _)))
                {
                    out.push('ं');
                    continue;
                }
                out.push_str(CONS.iter().find(|c| c.0 == t).unwrap().1);
                if matches!(nxt, Some((Kind::C, _))) {
                    out.push_str(VIRAMA);
                }
            }
        }
    }
    out.nfc().collect()
}

pub fn nfc(s: &str) -> String {
    s.nfc().collect()
}

// ---------------------------------------------------------------- learned words + Google cache
pub fn learned_path() -> std::path::PathBuf {
    crate::settings::settings_dir().join("hindi_words.json")
}

pub fn load_learned() -> HashMap<String, String> {
    std::fs::read_to_string(learned_path())
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .map(|o| {
            o.into_iter()
                .map(|(k, v)| (k, v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

pub fn save_learned(m: &HashMap<String, String>) {
    if let Ok(s) = serde_json::to_string_pretty(m) {
        let _ = std::fs::write(learned_path(), s);
    }
}

/// Shared state for every Hindi-typing editor: learned picks and Google answers.
#[derive(Default)]
pub struct Lexicon {
    pub learned: HashMap<String, String>,
    pub cache: HashMap<String, Vec<String>>,
    pub pending: std::collections::HashSet<String>,
}

impl Lexicon {
    pub fn load() -> Self {
        Self { learned: load_learned(), ..Default::default() }
    }

    pub fn candidates(&self, word: &str) -> Vec<String> {
        let w = word.to_lowercase();
        let mut out: Vec<String> = Vec::new();
        let learned = self.learned.get(&w).cloned().into_iter();
        let cached = self.cache.get(&w).cloned().unwrap_or_default();
        for c in learned.chain(cached.iter().cloned()) {
            if !out.contains(&c) {
                out.push(c);
            }
        }
        if cached.is_empty() {
            let off = to_hindi(&w);
            if !out.contains(&off) {
                out.push(off);
            }
        }
        out.truncate(5);
        out
    }

    pub fn learn(&mut self, w: &str, choice: &str) {
        if self.learned.get(w).map(String::as_str) == Some(choice) {
            return;
        }
        self.learned.insert(w.to_string(), choice.to_string());
        save_learned(&self.learned);
    }

    /// Ask Google once per word; the answer comes back through `done(word, candidates)`.
    pub fn fetch(&mut self, word: &str, done: impl FnOnce(String, Vec<String>) + Send + 'static) {
        let w = word.to_lowercase();
        if self.cache.contains_key(&w) || self.pending.contains(&w) {
            return;
        }
        self.pending.insert(w.clone());
        std::thread::spawn(move || {
            let got = google(&w).unwrap_or_default();
            done(w, got);
        });
    }
}

const GOOGLE_XLIT: &str = "https://inputtools.google.com/request";

fn google(w: &str) -> Option<Vec<String>> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(3)))
        .build()
        .new_agent();
    let body = agent
        .get(GOOGLE_XLIT)
        .query("text", w)
        .query("itc", "hi-t-i0-und")
        .query("num", "5")
        .query("cp", "0")
        .query("cs", "1")
        .query("ie", "utf-8")
        .query("oe", "utf-8")
        .call()
        .ok()?
        .body_mut()
        .read_to_string()
        .ok()?;
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    if v.get(0)?.as_str()? != "SUCCESS" {
        return None;
    }
    let list = v.get(1)?.get(0)?.get(1)?.as_array()?;
    let out: Vec<String> = list.iter().filter_map(|x| x.as_str()).map(nfc).collect();
    (!out.is_empty()).then_some(out)
}

/// The Latin word that ends right before the caret, as (word, char_start).
pub fn word_before(line: &str, caret_char: usize) -> Option<(String, usize)> {
    let before: Vec<char> = line.chars().take(caret_char).collect();
    let mut i = before.len();
    while i > 0 && before[i - 1].is_ascii_alphabetic() {
        i -= 1;
    }
    (i < before.len()).then(|| (before[i..].iter().collect(), i))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules() {
        assert_eq!(to_hindi("mera"), "मेरा");
        assert_eq!(to_hindi("hindi"), "हिंदी");
        assert_eq!(to_hindi("namaste"), "नमस्ते");
        assert_eq!(to_hindi("main"), "मैं");
    }
}
