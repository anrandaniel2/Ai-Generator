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


# A character out of the catalogue, one shaped by hand, and what they do.
tool("create_character", id="leo", name="Leo", shirt=607785314, pants=398633812)
tool("create_character", id="gor", name="Gor", shirt=607785314, skin=[96, 150, 90])
tool("preview_character", character="leo")
hats = tool("search_catalog", query="knight helmet", kind="hat", limit=6)
capes = tool("search_catalog", query="red cape", kind="back", limit=6)
bodies = tool("search_catalog", query="knight", kind="body", limit=4)
wear = [dict(id=1365767)] + [dict(id=c["id"]) for c in capes.get("results", [])[:1]]
tool("preview_character", character="leo", **{"try": dict(wear=wear, make=[dict(ready="wings"), dict(ready="halo")])})
if (bodies.get("results") or [{}])[0].get("bundle"):
    tool("preview_character", character="leo", **{"try": dict(bundles=[bodies["results"][0]["id"]])})
tool("dress_character", character="leo", wear=[dict(id=1365767)], make=[dict(ready="cape", color=[176, 24, 36]), dict(ready="belt"), dict(ready="sword"), dict(ready="shield")])
tool("preview_character", character="leo", animation_id=507777826)
tool("shape_character", character="gor", scale=2.6, shape=dict(arms=[1.7, 1.15, 1.7], hands=1.5, torso=[1.35, 1.1, 1.3], legs=[1.2, .8, 1.2], head=.8), colors=dict(torso=[92, 64, 40], legs=[70, 50, 34]), materials=dict(arms="Slate", head="Slate"))
tool("dress_character", character="gor", make=[dict(ready="horns"), dict(id="club", hold="right_hand", tilt=[90, 0], parts=[dict(shape="cylinder", at=[0, 1.4, 0], size=[.5, 4, .5], color=[92, 64, 40], material="Wood"), dict(shape="ball", at=[0, 3.4, 0], size=[1.3, 1.6, 1.3], color=[92, 64, 40], material="Wood")])])
tool("preview_character", character="gor")
tool("shape_character", character="gor", glow=[80, 160, 255], transparency=.5)
tool("preview_character", character="gor")
tool("shape_character", character="gor", glow=None, transparency=0)
tool("preview_object", ready="well")
skies = tool("search_skies", query="sunset clouds", limit=4)
sky = (skies.get("results") or [{}])[0].get("sky", "?")
tool("create_map", id="moor", name="Moor", size=[160, 160], clock=17.5, ground=dict(color=[96, 124, 74], material="Grass"),
     scenery=[dict(kind="tower", at=[-26, -46]), dict(kind="tower", at=[26, -46]), dict(kind="pine", count=30, area=[-110, -90, -50, 90]), dict(kind="pine", count=30, area=[50, -90, 110, 90]), dict(kind="grass_tuft", count=60, area=[-50, -30, 50, 60])],
     marks=[dict(name="gate", at=[0, -30], yaw=180), dict(name="field", at=[0, 14], yaw=0)])
tool("write_scene", id="duel", title="The duel", environment="moor", duration=12, cast=[dict(character="leo", at="field", facing="gor"), dict(character="gor", at="gate", facing="leo")],
     moves=[dict(character="gor", start=0, duration=6, to=[0, -8]), dict(character="leo", start=7, to=[-10, 18])],
     cameras=[dict(start=0, duration=4, kind="path", subject="gor", path=[dict(time=0, at=[-34, 5, 30], fov=60), dict(time=2, at=[-20, 12, 18], fov=50, roll=6), dict(time=4, at=[-9, 5, 22], fov=42)]),
              dict(start=4, duration=4, kind="static", subject="leo", size="full", angle=150, zoom=30), dict(start=8, duration=4, kind="follow", subject="leo", size="full", angle=60)])
tool("import_sky", sky=sky, scene="duel")
tool("set_light", scene="duel", clock=17.6, settings=dict(fog=.42, fog_color=[214, 160, 120], rays=.15, contrast=.12, blur_far=.35))
tool("build_object", scene="duel", id="gem", at=[8, 5, 4], scale=1.5, solid=False, parts=[dict(shape="ball", at=[0, 0, 0], size=[1.4, 2.4, 1.4], color=[80, 220, 255], material="Neon", light=20), dict(at=[0, 0, 0], size=[3.4, .15, 3.4], color=[240, 240, 255], material="Glass", transparency=.4)])
tool("build_object", scene="duel", id="tree", ready="tree", at=[20, 0, 6], stretch=[.8, 1.8, .8])
tool("edit_object", scene="duel", id="tree", scale=.7, tilt=[0, 8])
tool("animate", scene="duel", id="object:gem", repeat="loop", keys=[dict(time=0, by=[0, 0, 0], turn=[0, 0, 0]), dict(time=2, by=[0, 2, 0], turn=[0, 180, 0]), dict(time=4, by=[0, 0, 0], turn=[0, 360, 0])])
tool("animate", scene="duel", id="object:tree", keys=[dict(time=6, scale=.05), dict(time=8, scale=1.3, ease="elastic")])
tool("animate", scene="duel", id="light", keys=[dict(time=6, light=dict(fog=.42)), dict(time=12, light=dict(clock=20, fog=.6, fog_color=[60, 60, 110]))])
tool("animate", scene="duel", id="character:gor", keys=[dict(time=8, scale=1), dict(time=11, scale=.4, by=[0, 0, 2])])
tool("capture_preview", scene="duel", times=[.3, 2, 3.8, 5, 7, 7.6, 9, 10.5, 11.8])
tool("capture_preview", scene="duel", time=9.5)
tool("inspect_scene", scene="duel")
tool("check")

song = tool("search_sounds", query="sad piano", kind="music", limit=5)
door = tool("search_sounds", query="door creak", kind="effect", limit=5)
rain = tool("search_sounds", query="rain", kind="ambience", limit=3)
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
tool("write_scene", id="hello", title="Hello", environment="classroom", duration=9, cast=[dict(character="leo", at="front"), dict(character="mia", at="door")],
     animations=[dict(character="leo", animation_id=wave.get("animation_id", 0), start=.5, duration=5)],
     cameras=[dict(start=0, duration=3, kind="static", subject="leo", size="full", angle=20), dict(start=3, duration=3, kind="push_in", subject="mia", size="medium"), dict(start=6, duration=3, kind="orbit", subject="leo", size="wide")],
     dialogue=[dict(character="leo", start=1, duration=2, text="Over here!")], sounds=sounds)
tool("capture_preview", scene="hello")
tool("capture_preview", scene="hello", times=[.5, 1, 1.5, 2])
tool("capture_preview", scene="hello", time=2)
tool("web_search", query="how to stage a school play", count=4)
tool("web_fetch", url="https://en.wikipedia.org/wiki/Machinima", characters=800)
tool("list_voices")
# effects and textures: found, looked at, brought in
fire = tool("search_vfx", query="explosion fire", limit=4)
tool("preview_vfx", vfx="explosion", on_character=False)
tool("import_vfx", vfx="explosion", id="boom")
tool("import_vfx", vfx="campfire-flames", id="flames")
tool("find_vfx_online", query="magic aura")
stone = tool("search_textures", query="cobblestone", limit=4)
wood = tool("search_textures", query="old planks", limit=4)
wall = tool("search_textures", query="plaster wall", limit=4)
names = [tool("import_texture", texture=(r.get("results") or [{}])[0].get("texture", "?")).get("material", "Slate") for r in (stone, wood, wall)]
tool("create_map", id="cove", name="Village by the hills", size=[120, 120], clock=17.5, ground=dict(color=[104, 148, 78], material="Grass"),
     scenery=[dict(kind="house", at=[-26, -34], yaw=180), dict(kind="house", at=[8, -40], yaw=180, color=[196, 168, 140]), dict(kind="tower", at=[44, -30]), dict(kind="well", at=[14, -6]), dict(kind="campfire", at=[-8, 4]),
              dict(kind="tree", count=36, area=[-90, 40, 90, 90]), dict(kind="pine", count=30, area=[-100, -100, -50, 40]), dict(kind="mountain", at=[-60, -220]), dict(kind="mountain", at=[90, -240], scale=1.3), dict(kind="fence", at=[-40, 24], count=5, step=[10, 0]), dict(kind="grass_tuft", count=60, area=[-55, -20, 55, 38])],
     parts=[dict(name="Square", at=[0, .06, -2], size=[44, .12, 34], color=[255, 255, 255], material=names[0]), dict(name="Stage", at=[24, .6, 12], size=[12, 1.2, 8], color=[255, 255, 255], material=names[1]), dict(name="Wall", at=[-34, 4, 6], size=[1, 8, 16], color=[255, 255, 255], material=names[2])],
     marks=[dict(name="square", at=[0, -8], yaw=180), dict(name="by_the_fire", at=[-8, 11], yaw=0), dict(name="gate", at=[20, 30], yaw=0)])
tool("create_map", id="library", name="Old library", size=[36, 28], clock=20, ground=dict(color=[255, 255, 255], material=names[1]),
     room=dict(height=14, walls=dict(color=[255, 255, 255], material=names[2]), light=.6, openings=[dict(wall="south", kind="door", at=0), dict(wall="east", kind="window", at=0, width=8)]),
     scenery=[dict(kind="bookshelf", at=[-14 + 7 * i, -13], yaw=180) for i in range(5)] + [dict(kind="table", at=[6, 2]), dict(kind="chair", at=[6, 6]), dict(kind="rug", at=[-6, 2])], marks=[dict(name="door", at=[0, 10], yaw=0), dict(name="shelves", at=[-6, -6], yaw=0)])
tool("inspect_map", id="library")
for m in ("cove", "library"):
    tool("preview_map", id=m)
tool("write_scene", id="blast", title="Blast", environment="cove", duration=6, cast=[dict(character="leo", at="square"), dict(character="mia", at="by_the_fire")],
     effects=[dict(kind="vfx", vfx="flames", start=0, duration=6, at=[-8, 4]), dict(kind="vfx", vfx="boom", start=2, at=[14, -6], scale=1.5), dict(kind="vfx", vfx="boom", start=4, on="leo", height=3, scale=.4, color=[90, 160, 255])],
     cameras=[dict(start=0, duration=6, kind="static", subject="leo", size="wide", angle=30, distance=30)])
tool("capture_preview", scene="blast", times=[1, 2.1, 2.4, 4.15])
server.stdin.close()
server.wait(60)
