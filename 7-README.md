# QuicQue

**An open music-licensing layer for independent film, built for AI assistants.**

Filmmakers ask their own AI assistant (Claude, ChatGPT, Cursor, ...) *"find music for this scene"*.
QuicQue suggests tracks from independent human composers, offers a cheap AI-music option, quotes
clear licence prices, and creates the licence request. Composers join the same way: they tell their
assistant *"add my tracks to QuicQue"*, and it writes the metadata for them.

- **Free to use.** QuicQue takes a small fee (default 7.5%) only when a licence is paid. The fee comes out of the composer's price: the filmmaker pays the listed price, the composer receives it minus the fee.
- **Tiny.** It stores only an index (composers, track tags, prices, licences). Audio stays on the
  composer's own SoundCloud, Bandcamp or file links, so nothing heavy is ever hosted.
- **No pay-to-pitch.** Composers never pay to be listed.

## Tools

| Who | Tool | What it does |
|---|---|---|
| Filmmaker | `suggest_for_scene` | Reads a scene description, ranks tracks with reasons, lists composers open to custom scoring |
| Filmmaker | `search_music` | Filter by mood, genre, tempo, price, AI or not |
| Filmmaker | `get_composer` | Profile, links (Spotify, Instagram...), custom-scoring rate |
| Filmmaker | `quote_licence` | Price per tier, what it covers, what the composer receives |
| Filmmaker | `request_licence` | Creates the request (only after the user agrees to price and terms) |
| Filmmaker | `licence_status` | Look up a request |
| Filmmaker | `generate_ai_music` | Builds a brief for a commercially licensed AI-music provider |
| Composer | `register_composer` | Profile + links; requires the composer's own rights confirmation |
| Composer | `add_tracks` | Adds tracks with metadata and prices; requires rights confirmation |

### Licence tiers

| Tier | Covers |
|---|---|
| `festival` | Festivals, awards, screeners, 2 years. Upgrade later by paying the difference. |
| `indie` | + streaming/VOD, online, limited theatrical, trailers. Perpetual. |
| `broadcast` | + TV, major streaming, in-context ads. Perpetual. |

## Run it

```bash
cargo build --release
python3 tests/smoke_test.py      # 36 end-to-end checks
```

### Add to Claude Desktop (or any MCP client)

```json
{
  "mcpServers": {
    "quicque": {
      "command": "/path/to/quicque/target/release/quicque",
      "env": { "QUICQUE_DATA": "/path/to/quicque-data.json" }
    }
  }
}
```

| Setting | Default | |
|---|---|---|
| `QUICQUE_DATA` | `quicque-data.json` | Where the index lives |
| `QUICQUE_FEE_RATE` | `0.075` | Platform fee (0 to 0.5) |
| `QUICQUE_AI_PROVIDER` | unset | Name of the AI-music provider once connected |

On first run it creates six clearly labelled **demo** tracks so the tools return something.

## Status: starter build

Working: MCP protocol (stdio), all nine tools, matching, pricing, rights checks, persistence.

Not yet built:
- **Shared catalogue.** Today each install has its own index file. Next step is a small hosted
  API (e.g. Cloudflare Workers + D1) so every assistant sees the same composers, and a remote
  (HTTP) MCP endpoint.
- **Payments** (e.g. Stripe Connect, so composers are paid directly) and composer notifications.
- **AI-music provider** integration. Pick one whose terms grant commercial sync rights.
- **Identity checks** for composers and duplicate/stolen-track detection.

## Legal

The licence text in `src/licence.rs` is a **draft** for illustration. Have an entertainment / IP
lawyer review the licence agreement, tiers and brand name before taking real money.
QuicQue is independent and not affiliated with any music library.
