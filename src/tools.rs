//! The MCP tools QuicQue exposes, split by who uses them.

use serde_json::{json, Value};

use crate::licence::{self, TIERS};
use crate::matching;
use crate::store::{now, Composer, LicenceRequest, Links, Prices, Store, Track};

fn definitions_raw() -> Value {
    json!([
        // ---------- Filmmaker side ----------
        {
            "name": "suggest_for_scene",
            "title": "Suggest music for a scene",
            "description": "Describe a scene (what happens, the feeling, pacing, length) and get ranked human-made tracks with reasons, plus the AI-music option and composers open to custom scoring. If you can watch the footage, describe what you see in scene_description.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scene_description": { "type": "string", "description": "What happens in the scene and how it should feel." },
                    "tier": { "type": "string", "enum": TIERS, "description": "Licence tier needed. Default: festival." },
                    "budget_usd": { "type": "number", "description": "Max the filmmaker wants to pay for this cue." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 20 }
                },
                "required": ["scene_description"]
            }
        },
        {
            "name": "search_music",
            "title": "Search the catalogue",
            "description": "Search human-made tracks by moods, genres, instruments, tempo and price.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Free-text words to match against titles, genres and instruments." },
                    "moods": { "type": "array", "items": { "type": "string" } },
                    "genres": { "type": "array", "items": { "type": "string" } },
                    "min_bpm": { "type": "integer" },
                    "max_bpm": { "type": "integer" },
                    "tier": { "type": "string", "enum": TIERS },
                    "max_price_usd": { "type": "number" },
                    "exclude_ai_assisted": { "type": "boolean" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50 }
                }
            }
        },
        {
            "name": "get_composer",
            "title": "Composer profile",
            "description": "A composer's profile, links (Spotify, SoundCloud, Instagram...), custom-scoring rate and tracks.",
            "inputSchema": {
                "type": "object",
                "properties": { "composer_id": { "type": "string" } },
                "required": ["composer_id"]
            }
        },
        {
            "name": "quote_licence",
            "title": "Quote a licence",
            "description": "Exact price for a track at each tier (or one tier), what each tier covers, and how much goes to the composer.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "track_id": { "type": "string" },
                    "tier": { "type": "string", "enum": TIERS }
                },
                "required": ["track_id"]
            }
        },
        {
            "name": "request_licence",
            "title": "Request a licence",
            "description": "Create a licence request for a track. Only call after the user has seen the price and terms and said yes. The composer approves it, then payment is taken.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "track_id": { "type": "string" },
                    "tier": { "type": "string", "enum": TIERS },
                    "filmmaker_name": { "type": "string" },
                    "filmmaker_email": { "type": "string" },
                    "project_title": { "type": "string" },
                    "scene_notes": { "type": "string" },
                    "user_confirmed_terms": { "type": "boolean", "description": "Must be true: the user has seen the price and terms and agreed." }
                },
                "required": ["track_id", "tier", "filmmaker_name", "filmmaker_email", "project_title", "user_confirmed_terms"]
            }
        },
        {
            "name": "licence_status",
            "title": "Licence status",
            "description": "Look up a licence request by id.",
            "inputSchema": {
                "type": "object",
                "properties": { "licence_id": { "type": "string" } },
                "required": ["licence_id"]
            }
        },
        {
            "name": "generate_ai_music",
            "title": "AI music option",
            "description": "The budget option: build a generation brief for a commercially licensed AI music provider. Returns the brief and, once a provider is configured, the job.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scene_description": { "type": "string" },
                    "duration_seconds": { "type": "integer", "minimum": 5, "maximum": 600 }
                },
                "required": ["scene_description"]
            }
        },
        // ---------- Composer side ----------
        {
            "name": "register_composer",
            "title": "Register as a composer",
            "description": "Create a composer profile. Links (Spotify, SoundCloud, Instagram, Bandcamp, website) act as the portfolio. The composer must personally confirm they own or control the rights to what they will list.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "contact_email": { "type": "string" },
                    "bio": { "type": "string" },
                    "links": {
                        "type": "object",
                        "properties": {
                            "spotify": { "type": "string" }, "soundcloud": { "type": "string" },
                            "instagram": { "type": "string" }, "bandcamp": { "type": "string" },
                            "website": { "type": "string" }
                        }
                    },
                    "custom_scoring_from_usd": { "type": "integer", "description": "Starting fee for writing custom music, if open to it." },
                    "rights_confirmation": { "type": "boolean", "description": "True only if the composer themselves said they own or control the music they will list." }
                },
                "required": ["name", "contact_email", "rights_confirmation"]
            }
        },
        {
            "name": "add_tracks",
            "title": "Add tracks",
            "description": "Add one or more tracks for a registered composer. The assistant writes the metadata (moods, genres, instruments, BPM) from the composer's description or links. Audio stays at listen_url; QuicQue never hosts files.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "composer_id": { "type": "string" },
                    "rights_confirmation": { "type": "boolean", "description": "True only if the composer confirms they own 100% of these tracks or have the right to license them." },
                    "tracks": {
                        "type": "array",
                        "minItems": 1,
                        "items": {
                            "type": "object",
                            "properties": {
                                "title": { "type": "string" },
                                "listen_url": { "type": "string" },
                                "moods": { "type": "array", "items": { "type": "string" } },
                                "genres": { "type": "array", "items": { "type": "string" } },
                                "instruments": { "type": "array", "items": { "type": "string" } },
                                "bpm": { "type": "integer" },
                                "duration_seconds": { "type": "integer" },
                                "instrumental": { "type": "boolean" },
                                "ai_assisted": { "type": "boolean" },
                                "one_stop": { "type": "boolean", "description": "Composer owns both the composition and the recording outright." },
                                "prices": {
                                    "type": "object",
                                    "properties": {
                                        "festival": { "type": "integer" }, "indie": { "type": "integer" }, "broadcast": { "type": "integer" }
                                    },
                                    "required": ["festival", "indie", "broadcast"]
                                }
                            },
                            "required": ["title", "listen_url", "prices"]
                        }
                    }
                },
                "required": ["composer_id", "rights_confirmation", "tracks"]
            }
        }
    ])
}

/// Tool definitions with MCP behaviour hints, so clients know which tools only read
/// and which create records (and so need the user's confirmation).
pub fn definitions() -> Value {
    const WRITES: [&str; 3] = ["request_licence", "register_composer", "add_tracks"];
    let mut defs = definitions_raw();
    if let Some(list) = defs.as_array_mut() {
        for d in list.iter_mut() {
            let name = d.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            let writes = WRITES.contains(&name.as_str());
            d["annotations"] = json!({
                "readOnlyHint": !writes,
                "destructiveHint": false,
                "idempotentHint": !writes && name != "generate_ai_music",
                "openWorldHint": false
            });
        }
    }
    defs
}

pub fn call(name: &str, args: &Value, store: &mut Store) -> Result<Value, String> {
    match name {
        "suggest_for_scene" => suggest_for_scene(args, store),
        "search_music" => search_music(args, store),
        "get_composer" => get_composer(args, store),
        "quote_licence" => quote_licence(args, store),
        "request_licence" => request_licence(args, store),
        "licence_status" => licence_status(args, store),
        "generate_ai_music" => generate_ai_music(args),
        "register_composer" => register_composer(args, store),
        "add_tracks" => add_tracks(args, store),
        _ => Err(format!("Unknown tool: {name}")),
    }
}

// ---------- helpers ----------

fn s<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty())
}
fn req<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    s(args, key).ok_or_else(|| format!("Missing required field: {key}"))
}
fn strings(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect())
        .unwrap_or_default()
}
fn tier(args: &Value) -> Result<String, String> {
    let t = s(args, "tier").unwrap_or("festival").to_lowercase();
    if TIERS.contains(&t.as_str()) { Ok(t) } else { Err(format!("tier must be one of {TIERS:?}")) }
}
fn valid_email(e: &str) -> bool {
    let parts: Vec<&str> = e.split('@').collect();
    parts.len() == 2 && !parts[0].is_empty() && parts[1].contains('.')
}
fn valid_url(u: &str) -> bool {
    u.starts_with("https://") || u.starts_with("http://")
}

fn track_card(t: &Track, store: &Store, tier: &str) -> Value {
    let composer = store.composer(&t.composer_id);
    json!({
        "track_id": t.id,
        "title": t.title,
        "composer": composer.map(|c| c.name.clone()),
        "composer_id": t.composer_id,
        "listen_url": t.listen_url,
        "moods": t.moods,
        "genres": t.genres,
        "instruments": t.instruments,
        "bpm": t.bpm,
        "ai_assisted": t.ai_assisted,
        "one_stop": t.one_stop,
        "tier": tier,
        "price_usd": licence::price_for(&t.prices, tier),
    })
}

// ---------- filmmaker tools ----------

fn suggest_for_scene(args: &Value, store: &mut Store) -> Result<Value, String> {
    let scene = req(args, "scene_description")?;
    let tier = tier(args)?;
    let budget = args.get("budget_usd").and_then(Value::as_f64);
    let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(5).clamp(1, 20) as usize;

    let hints = matching::hints_from_scene(scene);
    let mut ranked: Vec<(f64, Vec<String>, &Track)> = store
        .data
        .tracks
        .iter()
        .filter(|t| budget.map_or(true, |b| licence::price_for(&t.prices, &tier).unwrap_or(u32::MAX) as f64 <= b))
        .map(|t| {
            let (sc, why) = matching::score(t, &hints.moods, &hints.keywords, hints.bpm_range);
            (sc, why, t)
        })
        .filter(|(sc, _, _)| *sc > 0.5)
        .collect();
    ranked.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let suggestions: Vec<Value> = ranked
        .iter()
        .take(limit)
        .map(|(sc, why, t)| {
            let mut card = track_card(t, store, &tier);
            card["match_score"] = json!((sc * 10.0).round() / 10.0);
            card["why"] = json!(why);
            card
        })
        .collect();

    let custom: Vec<Value> = store
        .data
        .composers
        .iter()
        .filter_map(|c| c.custom_scoring_from_usd.map(|f| (c, f)))
        .filter(|(_, f)| budget.map_or(true, |b| (*f as f64) <= b * 10.0))
        .map(|(c, f)| json!({ "composer_id": c.id, "name": c.name, "custom_scoring_from_usd": f, "bio": c.bio }))
        .collect();

    Ok(json!({
        "read_of_scene": { "moods": hints.moods, "tempo_bpm": hints.bpm_range },
        "tier": tier,
        "tier_covers": licence::tier_description(&tier),
        "human_made_suggestions": suggestions,
        "custom_scoring_composers": custom,
        "ai_music_option": "Cheapest route: call generate_ai_music with this scene for an original AI track.",
        "next_step": "Listen via listen_url, then quote_licence on the favourite."
    }))
}

fn search_music(args: &Value, store: &mut Store) -> Result<Value, String> {
    let tier = tier(args)?;
    let moods = strings(args, "moods");
    let genres = strings(args, "genres");
    let query: Vec<String> = s(args, "query")
        .map(|q| q.to_lowercase().split_whitespace().filter(|w| w.len() > 2).map(String::from).collect())
        .unwrap_or_default();
    let min_bpm = args.get("min_bpm").and_then(Value::as_u64).map(|v| v as u32);
    let max_bpm = args.get("max_bpm").and_then(Value::as_u64).map(|v| v as u32);
    let max_price = args.get("max_price_usd").and_then(Value::as_f64);
    let no_ai = args.get("exclude_ai_assisted").and_then(Value::as_bool).unwrap_or(false);
    let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(10).clamp(1, 50) as usize;

    let results: Vec<Value> = store
        .data
        .tracks
        .iter()
        .filter(|t| moods.is_empty() || t.moods.iter().any(|m| moods.contains(&m.to_lowercase())))
        .filter(|t| genres.is_empty() || t.genres.iter().any(|g| genres.contains(&g.to_lowercase())))
        .filter(|t| min_bpm.map_or(true, |lo| t.bpm.map_or(false, |b| b >= lo)))
        .filter(|t| max_bpm.map_or(true, |hi| t.bpm.map_or(false, |b| b <= hi)))
        .filter(|t| max_price.map_or(true, |p| licence::price_for(&t.prices, &tier).unwrap_or(u32::MAX) as f64 <= p))
        .filter(|t| !(no_ai && t.ai_assisted))
        .filter(|t| {
            if query.is_empty() {
                return true;
            }
            let hay = format!("{} {} {} {}", t.title, t.genres.join(" "), t.instruments.join(" "), t.moods.join(" ")).to_lowercase();
            query.iter().any(|w| hay.contains(w.as_str()))
        })
        .take(limit)
        .map(|t| track_card(t, store, &tier))
        .collect();

    Ok(json!({ "count": results.len(), "tier": tier, "results": results }))
}

fn get_composer(args: &Value, store: &mut Store) -> Result<Value, String> {
    let id = req(args, "composer_id")?;
    let c = store.composer(id).ok_or_else(|| format!("No composer with id {id}"))?;
    let tracks: Vec<Value> = store
        .data
        .tracks
        .iter()
        .filter(|t| t.composer_id == c.id)
        .map(|t| json!({ "track_id": t.id, "title": t.title, "moods": t.moods, "listen_url": t.listen_url, "prices_usd": t.prices }))
        .collect();
    Ok(json!({
        "composer_id": c.id, "name": c.name, "bio": c.bio, "links": c.links,
        "custom_scoring_from_usd": c.custom_scoring_from_usd, "demo_profile": c.demo, "tracks": tracks
    }))
}

fn quote_licence(args: &Value, store: &mut Store) -> Result<Value, String> {
    let id = req(args, "track_id")?;
    let t = store.track(id).ok_or_else(|| format!("No track with id {id}"))?;
    let tiers: Vec<String> = match s(args, "tier") {
        Some(_) => vec![tier(args)?],
        None => TIERS.iter().map(|x| x.to_string()).collect(),
    };
    let quotes: Vec<Value> = tiers
        .iter()
        .map(|tr| {
            let q = licence::quote(licence::price_for(&t.prices, tr).unwrap_or(0));
            json!({
                "tier": tr, "covers": licence::tier_description(tr),
                "price_usd": q.price, "quicque_fee_usd": q.fee, "composer_receives_usd": q.payout
            })
        })
        .collect();
    Ok(json!({
        "track_id": t.id, "title": t.title,
        "composer": store.composer(&t.composer_id).map(|c| c.name.clone()),
        "one_stop": t.one_stop, "ai_assisted": t.ai_assisted,
        "fee_rate": licence::fee_rate(), "quotes": quotes
    }))
}

fn request_licence(args: &Value, store: &mut Store) -> Result<Value, String> {
    if args.get("user_confirmed_terms").and_then(Value::as_bool) != Some(true) {
        return Err("Show the user the price and terms (quote_licence) and get their yes before requesting a licence.".into());
    }
    let id = req(args, "track_id")?;
    let tier = tier(args)?;
    let name = req(args, "filmmaker_name")?.to_string();
    let email = req(args, "filmmaker_email")?.to_string();
    if !valid_email(&email) {
        return Err("filmmaker_email doesn't look like an email address".into());
    }
    let project = req(args, "project_title")?.to_string();
    let t = store.track(id).ok_or_else(|| format!("No track with id {id}"))?.clone();
    let composer = store.composer(&t.composer_id).cloned().ok_or("Track has no composer")?;
    let q = licence::quote(licence::price_for(&t.prices, &tier).unwrap_or(0));

    let req = LicenceRequest {
        id: store.next_id("lic"),
        track_id: t.id.clone(),
        composer_id: composer.id.clone(),
        tier: tier.clone(),
        price_usd: q.price,
        platform_fee_usd: q.fee,
        composer_payout_usd: q.payout,
        filmmaker_name: name,
        filmmaker_email: email,
        project_title: project.clone(),
        scene_notes: s(args, "scene_notes").unwrap_or("").to_string(),
        status: "awaiting_composer_approval".into(),
        terms: licence::terms(&t, &composer.name, &tier, &project),
        created_at: now(),
    };
    store.data.licence_requests.push(req.clone());
    store.save()?;

    Ok(json!({
        "licence_id": req.id,
        "status": req.status,
        "price_usd": req.price_usd,
        "terms": req.terms,
        "what_happens_next": format!(
            "{} is notified to approve. Once approved, the filmmaker gets a payment link; the licence is active when payment clears.",
            composer.name
        ),
        "note": "Payments and composer notifications are not wired up in this starter build."
    }))
}

fn licence_status(args: &Value, store: &mut Store) -> Result<Value, String> {
    let id = req(args, "licence_id")?;
    let l = store.data.licence_requests.iter().find(|l| l.id == id).ok_or_else(|| format!("No licence with id {id}"))?;
    serde_json::to_value(l).map_err(|e| e.to_string())
}

fn generate_ai_music(args: &Value) -> Result<Value, String> {
    let scene = req(args, "scene_description")?;
    let secs = args.get("duration_seconds").and_then(Value::as_u64).unwrap_or(60).clamp(5, 600);
    let hints = matching::hints_from_scene(scene);
    let brief = format!(
        "Instrumental film cue, {secs} seconds. Mood: {}. Tempo: {}. Scene: {scene}",
        if hints.moods.is_empty() { "match the scene".into() } else { hints.moods.join(", ") },
        hints.bpm_range.map(|(a, b)| format!("{a}-{b} BPM")).unwrap_or_else(|| "moderate".into()),
    );
    let provider = std::env::var("QUICQUE_AI_PROVIDER").ok();
    Ok(json!({
        "brief": brief,
        "duration_seconds": secs,
        "provider": provider,
        "status": if provider.is_some() { "provider_configured_but_not_implemented" } else { "no_provider_configured" },
        "note": "Connect a music-generation API whose terms grant commercial sync rights, then this tool submits the brief and returns the track and its licence."
    }))
}

// ---------- composer tools ----------

fn register_composer(args: &Value, store: &mut Store) -> Result<Value, String> {
    if args.get("rights_confirmation").and_then(Value::as_bool) != Some(true) {
        return Err("The composer must confirm, in their own words, that they own or control the rights to the music they will list.".into());
    }
    let name = req(args, "name")?.to_string();
    let email = req(args, "contact_email")?.to_string();
    if !valid_email(&email) {
        return Err("contact_email doesn't look like an email address".into());
    }
    if store.data.composers.iter().any(|c| c.contact_email.eq_ignore_ascii_case(&email)) {
        return Err("A composer with that email is already registered.".into());
    }
    let mut links: Links = args.get("links").cloned().map(serde_json::from_value).transpose().map_err(|e| e.to_string())?.unwrap_or_default();
    for l in [&mut links.spotify, &mut links.soundcloud, &mut links.instagram, &mut links.bandcamp, &mut links.website] {
        if let Some(u) = l.as_ref() {
            if !valid_url(u) {
                return Err(format!("Links must be full URLs starting with https:// ({u})"));
            }
        }
    }
    let c = Composer {
        id: store.next_id("cmp"),
        name,
        contact_email: email,
        bio: s(args, "bio").unwrap_or("").to_string(),
        links,
        custom_scoring_from_usd: args.get("custom_scoring_from_usd").and_then(Value::as_u64).map(|v| v as u32),
        rights_confirmed_at: now(),
        demo: false,
    };
    let out = json!({ "composer_id": c.id, "name": c.name, "next_step": "Call add_tracks with this composer_id." });
    store.data.composers.push(c);
    store.save()?;
    Ok(out)
}

fn add_tracks(args: &Value, store: &mut Store) -> Result<Value, String> {
    if args.get("rights_confirmation").and_then(Value::as_bool) != Some(true) {
        return Err("The composer must confirm they own or control the rights to these tracks.".into());
    }
    let cid = req(args, "composer_id")?.to_string();
    if store.composer(&cid).is_none() {
        return Err(format!("No composer with id {cid}. Call register_composer first."));
    }
    let items = args.get("tracks").and_then(Value::as_array).filter(|a| !a.is_empty()).ok_or("tracks must be a non-empty list")?;

    let mut added = Vec::new();
    let mut new_tracks: Vec<Track> = Vec::new();
    let base = store.data.tracks.len();
    for (i, item) in items.iter().enumerate() {
        let title = req(item, "title").map_err(|e| format!("track {}: {e}", i + 1))?.to_string();
        let url = req(item, "listen_url").map_err(|e| format!("track {}: {e}", i + 1))?.to_string();
        if !valid_url(&url) {
            return Err(format!("track {}: listen_url must start with https://", i + 1));
        }
        let prices: Prices = item
            .get("prices")
            .cloned()
            .ok_or(format!("track {}: prices are required", i + 1))
            .and_then(|p| serde_json::from_value(p).map_err(|e| format!("track {}: prices need festival, indie and broadcast as whole dollars ({e})", i + 1)))?;
        if !(prices.festival <= prices.indie && prices.indie <= prices.broadcast) {
            return Err(format!("track {}: prices should rise from festival to indie to broadcast", i + 1));
        }
        let t = Track {
            id: format!("trk_{:04}", base + new_tracks.len() + 1),
            composer_id: cid.clone(),
            title,
            listen_url: url,
            moods: strings(item, "moods"),
            genres: strings(item, "genres"),
            instruments: strings(item, "instruments"),
            bpm: item.get("bpm").and_then(Value::as_u64).map(|v| v as u32),
            duration_seconds: item.get("duration_seconds").and_then(Value::as_u64).map(|v| v as u32),
            instrumental: item.get("instrumental").and_then(Value::as_bool).unwrap_or(true),
            ai_assisted: item.get("ai_assisted").and_then(Value::as_bool).unwrap_or(false),
            prices,
            one_stop: item.get("one_stop").and_then(Value::as_bool).unwrap_or(true),
            added_at: now(),
        };
        added.push(json!({ "track_id": t.id, "title": t.title }));
        new_tracks.push(t);
    }
    // Only reached when every track passed its checks.
    store.data.tracks.extend(new_tracks);
    store.save()?;
    Ok(json!({ "added": added, "count": added.len() }))
}
