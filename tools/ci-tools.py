#!/usr/bin/env python3
"""Uses the director's own tools through its MCP server, on a real engine and
the real web, and keeps the pictures they answer with.   ci-tools.py REEL OUT"""
import base64, json, os, subprocess, sys

reel, out = sys.argv[1:3]
os.makedirs(out, exist_ok=True)
film = f"{out}/tools.json"
server = subprocess.Popen([reel, "mcp", film], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
n = 0


def tool(tool_name, **args):
    global n
    n += 1
    server.stdin.write(json.dumps(dict(jsonrpc="2.0", id=n, method="tools/call", params=dict(name=tool_name, arguments=args))) + "\n")
    server.stdin.flush()
    r = json.loads(server.stdout.readline())
    text = ""
    for c in r.get("result", {}).get("content", []):
        if c["type"] == "image":
            open(f"{out}/tool-{n:02}-{tool_name}.png", "wb").write(base64.b64decode(c["data"]))
        else:
            text += c["text"]
    print(f"--- {tool_name} {'FAILED' if r.get('error') or r['result'].get('isError') else 'ok'}\n{(text or json.dumps(r.get('error')))[:1500]}", flush=True)
    return json.loads(text) if text.startswith("{") else {}


song = tool("search_sounds", query="sad piano", kind="music", limit=5)
door = tool("search_sounds", query="door creak", kind="effect", limit=5)
rain = tool("search_sounds", query="rain", kind="ambience", limit=3)
tool("create_character", id="leo", name="Leo", shirt=607785314, pants=398633812)
tool("create_character", id="mia", name="Mia", shirt=607785314)
still = {"left_arm": [0, 8, 0], "right_arm": [165, 15, 0]}
wave = tool("create_animation", name="Big wave", about="greeting", loop=True, duration=1.6, keyframes=[
    dict(time=0, pose=dict(waist=[0, 0, 0], head=[0, 8, 0], right_elbow=[25, 0, 0], right_hand=[0, 0, 0], **still)),
    dict(time=.4, pose=dict(waist=[0, 6, 0], right_elbow=[60, 0, 0], **still)),
    dict(time=.8, pose=dict(waist=[0, 0, 0], head=[-6, -4, 0], right_elbow=[25, 0, 0], **still)),
    dict(time=1.2, pose=dict(waist=[0, -6, 0], right_elbow=[60, 0, 0], **still))])
squat = tool("create_animation", name="Tired squat", duration=2, keyframes=[
    dict(time=0, pose=dict(waist=[0, 0, 0], left_leg=[0, 0, 0], right_leg=[0, 0, 0], left_knee=[0, 0, 0], right_knee=[0, 0, 0], left_arm=[0, 5, 0], right_arm=[0, 5, 0])),
    dict(time=1, move=[0, -1.1, 0], ease="smooth", pose=dict(waist=[30, 0, 0], head=[-20, 0, 0], left_leg=[80, 10, 0], right_leg=[80, 10, 0], left_knee=[110, 0, 0], right_knee=[110, 0, 0], left_foot=[30, 0, 0], right_foot=[30, 0, 0], left_arm=[70, 0, 0], right_arm=[70, 0, 0])),
    dict(time=2, move=[0, 0, 0], pose=dict(waist=[0, 0, 0], left_leg=[0, 0, 0], right_leg=[0, 0, 0], left_knee=[0, 0, 0], right_knee=[0, 0, 0], left_foot=[0, 0, 0], right_foot=[0, 0, 0], left_arm=[0, 5, 0], right_arm=[0, 5, 0]))])
for a in (wave, squat):
    tool("preview_animation", animation_id=a.get("animation_id", 0))
sounds = [dict(sound=r["results"][0]["key" if "key" in r["results"][0] else "sound"], start=s, volume=v) for r, s, v in ((song, 0, .4), (door, 1, .8), (rain, 0, .3)) if r.get("results")]
tool("write_scene", id="hello", title="Hello", environment="classroom", duration=9, cast=[dict(character="leo", at="center"), dict(character="mia", at="door")],
     animations=[dict(character="leo", animation_id=wave.get("animation_id", 0), start=.5, duration=5)],
     cameras=[dict(start=0, duration=3, kind="static", subject="leo", size="full", angle=20), dict(start=3, duration=3, kind="push_in", subject="mia", size="medium"), dict(start=6, duration=3, kind="orbit", subject="leo", size="wide")],
     dialogue=[dict(character="leo", start=1, duration=2, text="Over here!")], sounds=sounds)
tool("capture_preview", scene="hello")
tool("capture_preview", scene="hello", times=[.5, 1, 1.5, 2])
tool("capture_preview", scene="hello", time=2)
tool("web_search", query="how to stage a school play", count=4)
tool("web_fetch", url="https://en.wikipedia.org/wiki/Machinima", characters=800)
tool("list_voices")
server.stdin.close()
server.wait(60)
