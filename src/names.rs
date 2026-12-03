//! Save file names: 0007_booking-submitted-confirmation.CS.png (number = highest in folder + 1).
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use unicode_normalization::char::is_combining_mark;

const STOPWORDS: &str = "a an the and or but if of to in on at by for with from as is are was were be been
being it its this that these those i me my we our you your he she they them his her their there here
then than so not no yes do does did done have has had will would can could should may might must just
also very into out up down over under again about after before while when where why how what which who
whom all any each few more most other some such only own same too don now ok okay please pls via per am
pm get got let lets see shown shows show screenshot image pic photo
है हैं था थी थे हो हुआ हुई हुए गया गई गए रहा रही रहे का की के को में से पर ने भी तो ही और या कि
यह वह ये वे इस उस एक लिए नहीं जो अब तक साथ बाद पहले कर करें किया दिया";

/// Split into words; vowel signs (matras) and virama count as part of a word.
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in text.to_lowercase().chars() {
        if ch.is_alphanumeric() || is_combining_mark(ch) || ch == '\u{200c}' || ch == '\u{200d}' {
            cur.push(ch);
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Pick n memorable words: most frequent, then longest, kept in reading order.
pub fn caption_keywords(text: &str, n: usize) -> Vec<String> {
    let stop: std::collections::HashSet<&str> = STOPWORDS.split_whitespace().collect();
    let ws: Vec<String> = words(text)
        .into_iter()
        .filter(|w| !stop.contains(w.as_str()) && !w.chars().all(|c| c.is_numeric()) && w.chars().count() > 1)
        .collect();
    let mut freq: HashMap<&str, usize> = HashMap::new();
    let mut first: HashMap<&str, usize> = HashMap::new();
    for (i, w) in ws.iter().enumerate() {
        *freq.entry(w).or_default() += 1;
        first.entry(w).or_insert(i);
    }
    let mut uniq: Vec<&str> = freq.keys().cloned().collect();
    uniq.sort_by_key(|w| (std::cmp::Reverse(freq[w]), std::cmp::Reverse(w.chars().count()), first[w]));
    uniq.truncate(n);
    uniq.sort_by_key(|w| first[w]);
    uniq.into_iter().map(|w| w.chars().take(20).collect()).collect()
}

fn number_of(name: &str) -> Option<u64> {
    let lower = name.to_lowercase();
    let stem = lower.strip_suffix(".cs.png")?;
    let digits: String = stem.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let rest = &stem[digits.len()..];
    if rest.is_empty() || rest.starts_with('_') { digits.parse().ok() } else { None }
}

/// File name for shot number `n`: 0042_payment-done.CS.png (keywords from the caption).
pub fn suggest_name(n: u64, caption: &str) -> String {
    let kw = caption_keywords(caption, 3).join("-");
    if kw.is_empty() { format!("{n:04}.CS.png") } else { format!("{n:04}_{kw}.CS.png") }
}

pub fn next_save_path(folder: &Path, caption: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let mut n = std::fs::read_dir(folder)?
        .filter_map(|e| e.ok())
        .filter_map(|e| number_of(&e.file_name().to_string_lossy()))
        .max()
        .unwrap_or(0)
        + 1;
    loop {
        let p = folder.join(suggest_name(n as u64, caption));
        if !p.exists() {
            return Ok(p);
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keywords() {
        assert_eq!(caption_keywords("Booking submitted: the booking confirmation page", 3),
                   vec!["booking", "submitted", "confirmation"]);
        assert_eq!(caption_keywords("भुगतान सफल रहा", 3), vec!["भुगतान", "सफल"]);
        assert!(caption_keywords("the 2024 a", 3).is_empty());
    }

    #[test]
    fn numbering() {
        assert_eq!(number_of("0007_x-y.CS.png"), Some(7));
        assert_eq!(number_of("0012.cs.PNG"), Some(12));
        assert_eq!(number_of("0012abc.CS.png"), None);
        let d = std::env::temp_dir().join(format!("cs_names_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("0041_old.CS.png"), b"").unwrap();
        let p = next_save_path(&d, "payment done").unwrap();
        assert_eq!(p.file_name().unwrap().to_string_lossy(), "0042_payment.CS.png");
        let _ = std::fs::remove_dir_all(&d);
    }
}
