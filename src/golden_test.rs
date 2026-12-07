//! Compares the Rust ports with outputs generated from the Python functions (tests/golden.json).
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!("../tests/golden.json")).unwrap()
}

#[test]
fn arrows_match_python() {
    for (i, case) in golden()["arrows"].as_array().unwrap().iter().enumerate() {
        let pts: Vec<(f64, f64)> = case["in"].as_array().unwrap().iter()
            .map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect();
        let want: Vec<(f64, f64)> = case["out"].as_array().unwrap().iter()
            .map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect();
        let got = crate::arrow::arrow_polyline(&pts);
        assert_eq!(got.len(), want.len(), "case {i}: point count");
        for (g, w) in got.iter().zip(&want) {
            assert!((g.0 - w.0).abs() < 1e-6 && (g.1 - w.1).abs() < 1e-6, "case {i}: {g:?} vs {w:?}");
        }
    }
}

#[test]
fn hindi_matches_python() {
    for (w, h) in golden()["hindi"].as_object().unwrap() {
        assert_eq!(crate::hindi::to_hindi(w), h.as_str().unwrap(), "word {w}");
    }
}

#[test]
fn keywords_match_python() {
    for (t, k) in golden()["keywords"].as_object().unwrap() {
        let want: Vec<String> = k.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
        assert_eq!(crate::names::caption_keywords(t, 3), want, "text {t}");
    }
}
