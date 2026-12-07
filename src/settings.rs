//! settings.json — same file and keys as the Python app, so existing settings carry over.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const TOOL_KINDS: [&str; 7] = ["pen", "line", "arrow", "rect", "oval", "marker", "text"];
pub const MIN_W: i32 = 1;
pub const MAX_W: i32 = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub vk: u32,
    pub mods: u32,
    pub key_name: String,
    pub color: String,
    pub stamp: bool,
    pub sizes: BTreeMap<String, i32>,
    pub caption_px: i32,
    pub caption_autofit: bool,
    pub save_dir: String,
    #[serde(default)]
    pub hindi_mode: bool,
    #[serde(default = "default_layout")]
    pub collage_layout: String,
    /// Keys this version doesn't know are kept as they are.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

fn default_layout() -> String {
    "stack".into()
}

pub fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\"))
}

pub fn default_sizes() -> BTreeMap<String, i32> {
    TOOL_KINDS.iter().map(|k| (k.to_string(), if *k == "text" { 5 } else { 3 })).collect()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            vk: 0x2C,
            mods: 0,
            key_name: "Print Screen".into(),
            color: "#e53935".into(),
            stamp: true,
            sizes: default_sizes(),
            caption_px: 20,
            caption_autofit: true,
            save_dir: home().join("Pictures").join("CaptionShot").display().to_string(),
            hindi_mode: false,
            collage_layout: "stack".into(),
            extra: BTreeMap::new(),
        }
    }
}

pub fn settings_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| home().join(".config"));
    let d = base.join("CaptionShot");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn settings_path() -> PathBuf {
    settings_dir().join("settings.json")
}

pub fn parse_color(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().strip_prefix('#')?;
    let v = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        6 => Some([v(0)?, v(2)?, v(4)?]),
        3 => {
            let c = |i: usize| u8::from_str_radix(&h[i..i + 1].repeat(2), 16).ok();
            Some([c(0)?, c(1)?, c(2)?])
        }
        _ => None,
    }
}

/// Load from JSON text, repairing anything out of range (same rules as the Python load_settings).
pub fn from_json(text: &str) -> Settings {
    let d = Settings::default();
    let mut v: serde_json::Map<String, serde_json::Value> = match serde_json::from_str(text) {
        Ok(serde_json::Value::Object(m)) => m,
        _ => serde_json::Map::new(),
    };
    v.remove("width");
    v.remove("bulk_mode");
    let get_u = |v: &serde_json::Map<_, serde_json::Value>, k: &str, def: u32| {
        v.get(k).and_then(|x| x.as_u64()).map(|x| x as u32).unwrap_or(def)
    };
    let mut s = Settings {
        vk: get_u(&v, "vk", d.vk),
        mods: get_u(&v, "mods", d.mods),
        key_name: v.get("key_name").and_then(|x| x.as_str()).filter(|x| !x.is_empty()).unwrap_or(&d.key_name).to_string(),
        color: v.get("color").and_then(|x| x.as_str()).filter(|c| parse_color(c).is_some()).unwrap_or(&d.color).to_string(),
        stamp: v.get("stamp").and_then(|x| x.as_bool()).unwrap_or(d.stamp),
        sizes: d.sizes.clone(),
        caption_px: v.get("caption_px").and_then(|x| x.as_f64()).map(|x| x as i32).unwrap_or(20).clamp(12, 64),
        caption_autofit: v.get("caption_autofit").and_then(|x| x.as_bool()).unwrap_or(true),
        save_dir: v.get("save_dir").and_then(|x| x.as_str()).filter(|x| !x.is_empty()).unwrap_or(&d.save_dir).to_string(),
        hindi_mode: v.get("hindi_mode").and_then(|x| x.as_bool()).unwrap_or(false),
        collage_layout: v.get("collage_layout").and_then(|x| x.as_str())
            .filter(|x| *x == "stack" || *x == "grid").unwrap_or("stack").to_string(),
        extra: BTreeMap::new(),
    };
    if let Some(serde_json::Value::Object(m)) = v.get("sizes") {
        for (k, x) in m {
            if let (Some(slot), Some(n)) = (s.sizes.get_mut(k), x.as_f64()) {
                *slot = (n as i32).clamp(MIN_W, MAX_W);
            }
        }
    }
    for k in ["vk", "mods", "key_name", "color", "stamp", "sizes", "caption_px", "caption_autofit", "save_dir",
              "hindi_mode", "collage_layout"] {
        v.remove(k);
    }
    s.extra = v.into_iter().collect();
    s
}

pub fn load() -> Settings {
    from_json(&std::fs::read_to_string(settings_path()).unwrap_or_default())
}

/// Settings are a convenience: a write failure never interrupts a capture.
pub fn save(s: &Settings) {
    if let Ok(t) = serde_json::to_string_pretty(s) {
        let _ = std::fs::write(settings_path(), t);
    }
}

impl Settings {
    pub fn size(&self, kind: &str) -> i32 {
        *self.sizes.get(kind).unwrap_or(&3)
    }

    pub fn rgb(&self) -> [u8; 3] {
        parse_color(&self.color).unwrap_or([0xe5, 0x39, 0x35])
    }
}

/// Caption font size. Auto-fit grows it with wide shots so it stays readable on phones.
pub fn caption_px(s: &Settings, sel_width: f32) -> f32 {
    let base = s.caption_px as f32;
    if s.caption_autofit { base.max((sel_width / 30.0).round()) } else { base }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repairs_and_keeps_unknown() {
        let s = from_json(r##"{"vk": 65, "mods": 6, "sizes": {"pen": 99, "bogus": 3}, "caption_px": 3,
                              "color": "nope", "future_key": [1,2], "width": 4}"##);
        assert_eq!(s.vk, 65);
        assert_eq!(s.size("pen"), 20);
        assert_eq!(s.caption_px, 12);
        assert_eq!(s.color, "#e53935");
        assert!(s.extra.contains_key("future_key"));
        assert!(!s.extra.contains_key("width"));
        let round = serde_json::to_string(&s).unwrap();
        assert!(round.contains("future_key"));
        let s2 = from_json("garbage");
        assert_eq!(s2.key_name, "Print Screen");
    }
}
