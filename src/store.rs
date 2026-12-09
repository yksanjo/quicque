//! The tiny index QuicQue keeps. No audio, just metadata, prices and licence requests.

use serde::{Deserialize, Serialize};
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Links {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spotify: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soundcloud: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instagram: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bandcamp: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Composer {
    pub id: String,
    pub name: String,
    pub contact_email: String,
    #[serde(default)]
    pub bio: String,
    #[serde(default)]
    pub links: Links,
    /// Open to writing custom music for a film, and from what fee.
    #[serde(default)]
    pub custom_scoring_from_usd: Option<u32>,
    pub rights_confirmed_at: u64,
    #[serde(default)]
    pub demo: bool,
}

/// Prices a composer sets per licence tier, in whole US dollars.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Prices {
    pub festival: u32,
    pub indie: u32,
    pub broadcast: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Track {
    pub id: String,
    pub composer_id: String,
    pub title: String,
    /// Where the audio lives (composer's own SoundCloud, Bandcamp, Dropbox...). Never hosted here.
    pub listen_url: String,
    #[serde(default)]
    pub moods: Vec<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub instruments: Vec<String>,
    #[serde(default)]
    pub bpm: Option<u32>,
    #[serde(default)]
    pub duration_seconds: Option<u32>,
    #[serde(default = "yes")]
    pub instrumental: bool,
    /// True if the composer made it with AI tools (disclosed to filmmakers).
    #[serde(default)]
    pub ai_assisted: bool,
    pub prices: Prices,
    /// Composer owns 100% of master and publishing, so one licence clears it.
    pub one_stop: bool,
    pub added_at: u64,
}

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LicenceRequest {
    pub id: String,
    pub track_id: String,
    pub composer_id: String,
    pub tier: String,
    pub price_usd: f64,
    pub platform_fee_usd: f64,
    pub composer_payout_usd: f64,
    pub filmmaker_name: String,
    pub filmmaker_email: String,
    pub project_title: String,
    #[serde(default)]
    pub scene_notes: String,
    pub status: String,
    pub terms: String,
    pub created_at: u64,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Data {
    pub composers: Vec<Composer>,
    pub tracks: Vec<Track>,
    pub licence_requests: Vec<LicenceRequest>,
}

pub struct Store {
    pub data: Data,
    path: String,
}

#[cfg(not(target_arch = "wasm32"))]
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// In the browser build the page supplies the clock (see `wasm.rs`).
#[cfg(target_arch = "wasm32")]
pub fn now() -> u64 {
    crate::wasm::NOW.load(std::sync::atomic::Ordering::Relaxed)
}

impl Store {
    /// Demo data only, nothing read from or written to disk (used by the browser build).
    pub fn in_memory() -> Self {
        Store { data: seed(), path: String::new() }
    }

    pub fn load_or_seed(path: &str) -> Self {
        let data = match fs::read_to_string(path) {
            Err(_) => seed(),
            Ok(s) => match serde_json::from_str(&s) {
                Ok(d) => d,
                Err(e) => {
                    // Never overwrite a file we cannot read: move it aside first.
                    let aside = format!("{path}.corrupt-{}", now());
                    match fs::rename(path, &aside) {
                        Ok(()) => eprintln!("quicque: {path} could not be parsed ({e}); moved to {aside}, starting with demo data"),
                        Err(re) => {
                            eprintln!("quicque: {path} could not be parsed ({e}) and could not be moved aside ({re}); refusing to start");
                            std::process::exit(1);
                        }
                    }
                    seed()
                }
            },
        };
        let store = Store { data, path: path.to_string() };
        if let Err(e) = store.save() {
            eprintln!("quicque: warning: {e}");
        }
        store
    }

    /// Pick up changes other quicque processes made to the shared file.
    pub fn refresh(&mut self) {
        if self.path.is_empty() {
            return;
        }
        if let Some(d) = fs::read_to_string(&self.path).ok().and_then(|s| serde_json::from_str(&s).ok()) {
            self.data = d;
        }
    }

    pub fn save(&self) -> Result<(), String> {
        if self.path.is_empty() {
            return Ok(());
        }
        let s = serde_json::to_string_pretty(&self.data).map_err(|e| format!("could not serialise data: {e}"))?;
        let tmp = format!("{}.{}.tmp", self.path, std::process::id());
        fs::write(&tmp, s).map_err(|e| format!("could not save data to {}: {e}", self.path))?;
        fs::rename(&tmp, &self.path).map_err(|e| format!("could not save data to {}: {e}", self.path))
    }

    pub fn next_id(&self, prefix: &str) -> String {
        let n = match prefix {
            "cmp" => self.data.composers.len(),
            "trk" => self.data.tracks.len(),
            _ => self.data.licence_requests.len(),
        };
        format!("{prefix}_{:04}", n + 1)
    }

    pub fn composer(&self, id: &str) -> Option<&Composer> {
        self.data.composers.iter().find(|c| c.id == id)
    }

    pub fn track(&self, id: &str) -> Option<&Track> {
        self.data.tracks.iter().find(|t| t.id == id)
    }
}

/// A few clearly-marked demo entries so the tools return something on day one.
fn seed() -> Data {
    let t = now();
    let c = |id: &str, name: &str, bio: &str, sc: &str, custom: Option<u32>| Composer {
        id: id.into(),
        name: name.into(),
        contact_email: format!("{}@example.com", id),
        bio: bio.into(),
        links: Links { soundcloud: Some(sc.into()), ..Default::default() },
        custom_scoring_from_usd: custom,
        rights_confirmed_at: t,
        demo: true,
    };
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let tr = |id: &str, cid: &str, title: &str, moods: &[&str], genres: &[&str], inst: &[&str], bpm: u32, p: (u32, u32, u32)| Track {
        id: id.into(),
        composer_id: cid.into(),
        title: title.into(),
        listen_url: format!("https://soundcloud.com/demo/{id}"),
        moods: s(moods),
        genres: s(genres),
        instruments: s(inst),
        bpm: Some(bpm),
        duration_seconds: Some(150),
        instrumental: true,
        ai_assisted: false,
        prices: Prices { festival: p.0, indie: p.1, broadcast: p.2 },
        one_stop: true,
        added_at: t,
    };
    Data {
        composers: vec![
            c("cmp_0001", "Demo Composer: Mara Vale", "Sparse piano and strings for intimate drama.", "https://soundcloud.com/demo/mara", Some(1500)),
            c("cmp_0002", "Demo Composer: Night Arcade", "Synth-driven tension and neon nights.", "https://soundcloud.com/demo/nightarcade", Some(2500)),
            c("cmp_0003", "Demo Composer: Dust & Reed", "Folk guitar, harmonica, open-road Americana.", "https://soundcloud.com/demo/dustreed", None),
        ],
        tracks: vec![
            tr("trk_0001", "cmp_0001", "Letters Never Sent", &["sad", "tender", "reflective"], &["cinematic", "neoclassical"], &["piano", "strings"], 68, (75, 250, 900)),
            tr("trk_0002", "cmp_0001", "First Light", &["hopeful", "uplifting", "warm"], &["cinematic", "ambient"], &["piano", "cello"], 82, (75, 250, 900)),
            tr("trk_0003", "cmp_0002", "Tail Lights", &["tense", "dark", "suspense"], &["synthwave", "electronic"], &["synth", "drums"], 110, (100, 300, 1200)),
            tr("trk_0004", "cmp_0002", "Rooftop Chase", &["energetic", "action", "tense"], &["electronic", "cinematic"], &["synth", "percussion"], 140, (100, 350, 1400)),
            tr("trk_0005", "cmp_0003", "Highway 9", &["nostalgic", "warm", "hopeful"], &["folk", "americana"], &["acoustic guitar", "harmonica"], 96, (50, 200, 700)),
            tr("trk_0006", "cmp_0003", "Porch at Dusk", &["calm", "nostalgic", "reflective"], &["folk", "acoustic"], &["acoustic guitar"], 72, (50, 200, 700)),
        ],
        licence_requests: vec![],
    }
}
