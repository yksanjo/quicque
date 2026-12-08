//! Licence tiers, pricing and the plain-English terms summary.
//! DRAFT ONLY: have an entertainment/IP lawyer review before real use.

use crate::store::{Prices, Track};

pub const TIERS: &[&str] = &["festival", "indie", "broadcast"];

pub fn fee_rate() -> f64 {
    std::env::var("QUICQUE_FEE_RATE")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|r| (0.0..=0.5).contains(r))
        .unwrap_or(0.075)
}

pub fn price_for(prices: &Prices, tier: &str) -> Option<u32> {
    match tier {
        "festival" => Some(prices.festival),
        "indie" => Some(prices.indie),
        "broadcast" => Some(prices.broadcast),
        _ => None,
    }
}

pub fn tier_description(tier: &str) -> &'static str {
    match tier {
        "festival" => "Festival screenings, awards submissions and private screeners, worldwide, 2 years. Upgradable to Indie or Broadcast later by paying the difference.",
        "indie" => "Everything in Festival plus streaming/VOD, online platforms (YouTube, Vimeo), limited theatrical and trailers for the film, worldwide, perpetual.",
        "broadcast" => "Everything in Indie plus TV broadcast, major streaming distribution and in-context advertising for the film, worldwide, perpetual.",
        _ => "Unknown tier",
    }
}

pub struct Quote {
    pub price: f64,
    pub fee: f64,
    pub payout: f64,
}

/// Filmmaker pays the composer's price; QuicQue's fee comes out of it.
pub fn quote(base: u32) -> Quote {
    let price = base as f64;
    let fee = (price * fee_rate() * 100.0).round() / 100.0;
    Quote { price, fee, payout: ((price - fee) * 100.0).round() / 100.0 }
}

pub fn terms(track: &Track, composer_name: &str, tier: &str, project: &str) -> String {
    format!(
        "DRAFT SYNC + MASTER LICENCE (non-exclusive). Licensor: {composer_name}. Track: \"{}\". \
Project: \"{project}\". Scope: {} Licensor {}. Licensee may edit the track for timing but not remix it or use it outside this project. \
Credit: \"{}\" by {composer_name}, via QuicQue. Becomes effective once the licensor approves and \
payment clears. This summary is a draft and is not legal advice.",
        track.title,
        tier_description(tier),
        format!(
            "{}{}",
            if track.one_stop {
                "confirms they control 100% of the composition and recording"
            } else {
                "confirms they control only their own share of the composition and recording; this track is not one-stop, so other rights holders may need to clear their share separately"
            },
            if track.ai_assisted { " (composer disclosed AI-assisted production)" } else { "" }
        ),
        track.title,
    )
}
