#!/usr/bin/env python3
"""End-to-end test: drives the QuicQue binary over stdio exactly as an MCP client would.

Usage: cargo build --release && python3 tests/smoke_test.py
"""
import json
import os
import subprocess
import sys
import tempfile

BIN = os.environ.get("QUICQUE_BIN", "target/release/quicque")
passed = failed = 0


def check(label, cond, detail=""):
    global passed, failed
    if cond:
        passed += 1
        print(f"  PASS  {label}")
    else:
        failed += 1
        print(f"  FAIL  {label} {detail}")


class Client:
    def __init__(self, data_path):
        env = dict(os.environ, QUICQUE_DATA=data_path)
        self.p = subprocess.Popen([BIN], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=env)
        self.n = 0

    def send(self, method, params=None, notify=False):
        msg = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            msg["params"] = params
        if not notify:
            self.n += 1
            msg["id"] = self.n
        self.p.stdin.write(json.dumps(msg) + "\n")
        self.p.stdin.flush()
        if notify:
            return None
        return json.loads(self.p.stdout.readline())

    def tool(self, name, args):
        r = self.send("tools/call", {"name": name, "arguments": args})["result"]
        return r["structuredContent"], r["isError"]

    def close(self):
        self.p.stdin.close()
        self.p.wait(timeout=5)


def main():
    tmp = tempfile.mkdtemp()
    data = os.path.join(tmp, "data.json")
    c = Client(data)

    print("Protocol")
    r = c.send("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}})
    check("initialize returns server info", r["result"]["serverInfo"]["name"] == "quicque")
    check("initialize advertises tools", "tools" in r["result"]["capabilities"])
    check("initialized notification gets no reply", c.send("notifications/initialized", notify=True) is None)
    tools = [t["name"] for t in c.send("tools/list")["result"]["tools"]]
    check("9 tools listed", len(tools) == 9, tools)
    check("ping works", c.send("ping")["result"] == {})
    check("unknown method -> -32601", c.send("nope")["error"]["code"] == -32601)

    print("Filmmaker flow")
    out, err = c.tool("suggest_for_scene", {"scene_description": "Night chase through the city, she is running from the police", "tier": "indie"})
    titles = [s["title"] for s in out["human_made_suggestions"]]
    check("scene read picks tense/energetic moods", "tense" in out["read_of_scene"]["moods"], out["read_of_scene"])
    check("chase scene ranks synth action tracks first", titles[:2] and set(titles[:2]) <= {"Rooftop Chase", "Tail Lights"}, titles)
    check("each suggestion explains why", all(s["why"] for s in out["human_made_suggestions"]))

    out, _ = c.tool("suggest_for_scene", {"scene_description": "Quiet funeral, grief, she reads his old letters", "budget_usd": 100})
    titles = [s["title"] for s in out["human_made_suggestions"]]
    check("sad scene suggests 'Letters Never Sent'", titles and titles[0] == "Letters Never Sent", titles)
    check("budget filter respected", all(s["price_usd"] <= 100 for s in out["human_made_suggestions"]))

    out, _ = c.tool("search_music", {"genres": ["folk"], "max_bpm": 80})
    check("search by genre + tempo", [r["title"] for r in out["results"]] == ["Porch at Dusk"], out)

    out, err = c.tool("quote_licence", {"track_id": "trk_0004"})
    q = {x["tier"]: x for x in out["quotes"]}
    check("quote has all 3 tiers", set(q) == {"festival", "indie", "broadcast"})
    check("7.5% fee on $350 indie = $26.25", q["indie"]["quicque_fee_usd"] == 26.25 and q["indie"]["composer_receives_usd"] == 323.75, q["indie"])

    out, err = c.tool("request_licence", {"track_id": "trk_0004", "tier": "indie", "filmmaker_name": "Ana", "filmmaker_email": "ana@film.co", "project_title": "Red Line", "user_confirmed_terms": False})
    check("licence refused without user's yes", err)
    out, err = c.tool("request_licence", {"track_id": "trk_0004", "tier": "indie", "filmmaker_name": "Ana", "filmmaker_email": "ana@film.co", "project_title": "Red Line", "user_confirmed_terms": True})
    check("licence request created", not err and out["status"] == "awaiting_composer_approval", out)
    lic = out.get("licence_id")
    check("terms mention project and track", "Red Line" in out["terms"] and "Rooftop Chase" in out["terms"])
    out, err = c.tool("licence_status", {"licence_id": lic})
    check("licence status lookup", out["price_usd"] == 350.0)

    out, err = c.tool("generate_ai_music", {"scene_description": "sunrise over the countryside, hopeful", "duration_seconds": 45})
    check("AI brief built from scene", "hopeful" in out["brief"] and "45 seconds" in out["brief"], out)

    print("Composer flow")
    out, err = c.tool("register_composer", {"name": "Test Artist", "contact_email": "t@artist.com", "rights_confirmation": False})
    check("registration refused without rights confirmation", err)
    out, err = c.tool("register_composer", {"name": "Test Artist", "contact_email": "t@artist.com", "links": {"spotify": "spotify.com/x"}, "rights_confirmation": True})
    check("bad link rejected", err)
    out, err = c.tool("register_composer", {"name": "Test Artist", "contact_email": "t@artist.com", "links": {"spotify": "https://open.spotify.com/artist/x", "instagram": "https://instagram.com/x"}, "custom_scoring_from_usd": 800, "rights_confirmation": True})
    check("composer registered", not err, out)
    cid = out["composer_id"]
    out, err = c.tool("register_composer", {"name": "Dup", "contact_email": "T@artist.com", "rights_confirmation": True})
    check("duplicate email rejected", err)

    track = {"title": "Tidewater", "listen_url": "https://soundcloud.com/x/tidewater", "moods": ["Calm", "reflective"], "genres": ["ambient"], "bpm": 70, "prices": {"festival": 40, "indie": 150, "broadcast": 600}}
    out, err = c.tool("add_tracks", {"composer_id": cid, "rights_confirmation": True, "tracks": [dict(track, prices={"festival": 500, "indie": 100, "broadcast": 50})]})
    check("backwards prices rejected", err)
    out, err = c.tool("add_tracks", {"composer_id": cid, "rights_confirmation": True, "tracks": [track]})
    check("track added", not err and out["count"] == 1, out)
    out, _ = c.tool("search_music", {"query": "tidewater"})
    check("new track is searchable", out["count"] == 1 and out["results"][0]["composer"] == "Test Artist")
    out, _ = c.tool("get_composer", {"composer_id": cid})
    check("profile shows links and track", out["links"]["spotify"].startswith("https://") and len(out["tracks"]) == 1)
    c.close()

    print("Persistence")
    c2 = Client(data)
    c2.send("initialize", {"protocolVersion": "2025-06-18"})
    out, _ = c2.tool("search_music", {"query": "tidewater"})
    check("data survives restart", out["count"] == 1)
    out, err = c2.tool("licence_status", {"licence_id": lic})
    check("licence survives restart", not err)
    c2.close()

    print(f"\n{passed} passed, {failed} failed")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
