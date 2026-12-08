//! Simple, explainable matching: turn a scene description into mood/genre/tempo hints,
//! then score tracks against them. Deliberately rule-based so it's cheap and transparent;
//! the calling AI assistant does the heavy "watching the footage" and passes its read here.

use crate::store::Track;

/// Words in a scene description -> moods they suggest.
const MOOD_HINTS: &[(&str, &[&str])] = &[
    ("funeral", &["sad", "reflective"]),
    ("grief", &["sad", "tender"]),
    ("cry", &["sad", "tender"]),
    ("goodbye", &["sad", "nostalgic"]),
    ("breakup", &["sad", "reflective"]),
    ("lonely", &["sad", "reflective"]),
    ("love", &["tender", "warm"]),
    ("kiss", &["tender", "warm"]),
    ("romance", &["tender", "warm"]),
    ("sunrise", &["hopeful", "uplifting"]),
    ("morning", &["hopeful", "calm"]),
    ("victory", &["uplifting", "energetic"]),
    ("reunion", &["warm", "hopeful"]),
    ("chase", &["energetic", "action", "tense"]),
    ("fight", &["action", "tense"]),
    ("run", &["energetic", "action"]),
    ("escape", &["tense", "energetic"]),
    ("night", &["dark", "tense"]),
    ("city", &["dark", "energetic"]),
    ("suspense", &["tense", "suspense"]),
    ("stalk", &["tense", "dark", "suspense"]),
    ("horror", &["dark", "suspense"]),
    ("road", &["nostalgic", "hopeful"]),
    ("drive", &["nostalgic", "energetic"]),
    ("childhood", &["nostalgic", "warm"]),
    ("memory", &["nostalgic", "reflective"]),
    ("flashback", &["nostalgic", "reflective"]),
    ("sunset", &["calm", "nostalgic"]),
    ("dusk", &["calm", "reflective"]),
    ("quiet", &["calm", "reflective"]),
    ("peaceful", &["calm"]),
    ("countryside", &["calm", "warm"]),
];

pub struct Hints {
    pub moods: Vec<String>,
    pub keywords: Vec<String>,
    pub bpm_range: Option<(u32, u32)>,
}

pub fn hints_from_scene(description: &str) -> Hints {
    let text = description.to_lowercase();
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2)
        .map(String::from)
        .collect();

    let mut moods: Vec<String> = Vec::new();
    for (trigger, ms) in MOOD_HINTS {
        if words.iter().any(|w| w.starts_with(trigger)) {
            for m in *ms {
                if !moods.iter().any(|x| x == m) {
                    moods.push(m.to_string());
                }
            }
        }
    }
    let energetic = moods.iter().any(|m| m == "energetic" || m == "action");
    let slow = moods.iter().any(|m| m == "sad" || m == "calm" || m == "tender");
    let bpm_range = match (energetic, slow) {
        (true, false) => Some((110, 180)),
        (false, true) => Some((50, 90)),
        _ => None,
    };
    Hints { moods, keywords: words, bpm_range }
}

/// Score a track. Returns (score, reasons).
pub fn score(track: &Track, moods: &[String], keywords: &[String], bpm_range: Option<(u32, u32)>) -> (f64, Vec<String>) {
    let mut score = 0.0;
    let mut reasons = Vec::new();

    let hits: Vec<&String> = track.moods.iter().filter(|m| moods.iter().any(|w| w.eq_ignore_ascii_case(m))).collect();
    if !hits.is_empty() {
        score += 3.0 * hits.len() as f64;
        reasons.push(format!("mood match: {}", hits.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
    }

    let haystack: Vec<String> = track
        .genres
        .iter()
        .chain(track.instruments.iter())
        .chain(std::iter::once(&track.title))
        .map(|s| s.to_lowercase())
        .collect();
    let kw_hits: Vec<&String> = keywords.iter().filter(|k| haystack.iter().any(|h| h.contains(k.as_str()))).collect();
    if !kw_hits.is_empty() {
        score += 1.5 * kw_hits.len() as f64;
        reasons.push(format!("matches: {}", kw_hits.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
    }

    if let (Some((lo, hi)), Some(bpm)) = (bpm_range, track.bpm) {
        if bpm >= lo && bpm <= hi {
            score += 1.0;
            reasons.push(format!("tempo {bpm} BPM fits the pace"));
        }
    }
    if track.one_stop {
        score += 0.5;
        reasons.push("one-stop: a single licence clears it".into());
    }
    (score, reasons)
}
