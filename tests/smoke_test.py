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
    defs = {t["name"]: t for t in c.send("tools/list")["result"]["tools"]}
    writers = {"request_licence", "register_composer", "add_tracks"}
    check("tools carry read-only / write hints", all(d.get("annotations", {}).get("readOnlyHint") == (n not in writers) for n, d in defs.items()))
    old = c.send("initialize", {"protocolVersion": "2024-11-05"})["result"]["protocolVersion"]
    unknown = c.send("initialize", {"protocolVersion": "1999-01-01"})["result"]["protocolVersion"]
    check("known older protocol version is echoed, unknown gets the newest", old == "2024-11-05" and unknown == "2025-06-18", (old, unknown))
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

    print("Safety fixes")
    # 1. A damaged data file is moved aside, never overwritten
    bad = os.path.join(tmp, "bad.json")
    with open(bad, "w") as f:
        f.write('{"composers": [ this is not json')
    cb = Client(bad)
    cb.send("initialize", {"protocolVersion": "2025-06-18"})
    aside = [n for n in os.listdir(tmp) if n.startswith("bad.json.corrupt-")]
    check("damaged data file is moved aside, not overwritten", len(aside) == 1 and "this is not json" in open(os.path.join(tmp, aside[0])).read(), aside)
    cb.close()

    # 2. A failed batch adds nothing
    sf = os.path.join(tmp, "batch.json")
    cc = Client(sf)
    cc.send("initialize", {"protocolVersion": "2025-06-18"})
    out, _ = cc.tool("register_composer", {"name": "Batch Artist", "contact_email": "b@artist.com", "rights_confirmation": True})
    bid = out["composer_id"]
    good = {"title": "GoodOne", "listen_url": "https://soundcloud.com/x/good", "prices": {"festival": 10, "indie": 20, "broadcast": 30}}
    badt = {"title": "BadOne", "listen_url": "https://soundcloud.com/x/bad", "prices": {"festival": 50, "indie": 20, "broadcast": 10}}
    out, err = cc.tool("add_tracks", {"composer_id": bid, "rights_confirmation": True, "tracks": [good, badt]})
    check("batch with one bad track is rejected", err)
    cc.tool("register_composer", {"name": "Another", "contact_email": "a@artist.com", "rights_confirmation": True})
    cc.close()
    cc2 = Client(sf)
    cc2.send("initialize", {"protocolVersion": "2025-06-18"})
    out, _ = cc2.tool("search_music", {"query": "goodone"})
    check("rejected batch left no track in memory or on disk", out["count"] == 0, out)

    # 3. Two processes on one file do not discard each other's changes
    ca = Client(sf)
    cb2 = Client(sf)
    ca.send("initialize", {"protocolVersion": "2025-06-18"})
    cb2.send("initialize", {"protocolVersion": "2025-06-18"})
    ca.tool("register_composer", {"name": "From A", "contact_email": "fa@x.com", "rights_confirmation": True})
    cb2.tool("register_composer", {"name": "From B", "contact_email": "fb@x.com", "rights_confirmation": True})
    ca.close(); cb2.close()
    cv = Client(sf)
    cv.send("initialize", {"protocolVersion": "2025-06-18"})
    names = []
    for i in range(1, 8):
        o, e = cv.tool("get_composer", {"composer_id": "cmp_%04d" % i})
        if not e:
            names.append(o["name"])
    check("both processes' composers survive", "From A" in names and "From B" in names, names)
    cv.close()

    # 4. A failed write is reported, not hidden
    ro = os.path.join(tmp, "ro")
    os.mkdir(ro)
    cr = Client(os.path.join(ro, "d.json"))
    cr.send("initialize", {"protocolVersion": "2025-06-18"})
    if hasattr(os, "geteuid") and os.geteuid() == 0:
        # root ignores read-only directories, so this check only means something as a normal user
        print("  SKIP  write failure is reported as an error (running as root)")
    else:
        os.chmod(ro, 0o500)
        out, err = cr.tool("request_licence", {"track_id": "trk_0004", "tier": "indie", "filmmaker_name": "Ana", "filmmaker_email": "a@f.co", "project_title": "P", "user_confirmed_terms": True})
        os.chmod(ro, 0o700)
        check("write failure is reported as an error", err and "could not save" in out.get("error", ""), out)
    cr.close()

    # 5. Licence text does not claim full rights on a non one-stop track
    cs = Client(os.path.join(tmp, "terms.json"))
    cs.send("initialize", {"protocolVersion": "2025-06-18"})
    out, _ = cs.tool("register_composer", {"name": "Split Artist", "contact_email": "s@x.com", "rights_confirmation": True})
    sid = out["composer_id"]
    out, _ = cs.tool("add_tracks", {"composer_id": sid, "rights_confirmation": True, "tracks": [dict(good, title="Shared", one_stop=False)]})
    tid = out["added"][0]["track_id"]
    out, err = cs.tool("request_licence", {"track_id": tid, "tier": "festival", "filmmaker_name": "Ana", "filmmaker_email": "a@f.co", "project_title": "P", "user_confirmed_terms": True})
    check("non one-stop terms do not claim 100%", not err and "100%" not in out["terms"] and "not one-stop" in out["terms"], out.get("terms"))
    out, _ = cs.tool("add_tracks", {"composer_id": sid, "rights_confirmation": True, "tracks": [dict(good, title="Whole")]})
    out, err = cs.tool("request_licence", {"track_id": out["added"][0]["track_id"], "tier": "festival", "filmmaker_name": "Ana", "filmmaker_email": "a@f.co", "project_title": "P", "user_confirmed_terms": True})
    check("one-stop terms still say 100%", "100%" in out["terms"])
    cs.close()

    print(f"\n{passed} passed, {failed} failed")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
