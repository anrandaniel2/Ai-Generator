#!/usr/bin/env python3
"""Plays an OpenAI-style model for the emulator test: always the same film, by
calls to the director's real tools, with a wait before each answer so that the
work can be watched.   stand-in-model.py PORT SECONDS"""
import json, sys, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

port, wait = int(sys.argv[1]), float(sys.argv[2])


def scene(id, title, seconds, who, lines, **more):
    cast = [dict(character=c, at=at) for c, at in who]
    n = seconds / 2
    return ("write_scene", dict(dict(
        id=id, title=title, environment="forest", duration=seconds, mood="night", clock=22, cast=cast,
        cameras=[dict(start=0, duration=n, kind="push_in", subject=who[0][0], size="full", angle=25),
                 dict(start=n, duration=n, kind="static", subject=who[-1][0], size="medium", angle=-20)],
        dialogue=[dict(character=c, start=1 + 3 * i, duration=2.4, text=t) for i, (c, t) in enumerate(lines)],
        sounds=[dict(sound="wind", start=0, volume=.4)]), **more))


def plan(done):
    steps = ["Cast the two friends", "The camp fire", "The noise and the ending", "Watch it through"]
    return ("plan", dict(steps=[dict(text=t, state="done" if i < done else "doing" if i == done else "todo") for i, t in enumerate(steps)]))


director = [
    ("I'll tell this as an upright film, close to the faces. First the two friends.", [
        plan(0), ("set_title", dict(title="Behind you")), ("set_format", dict(aspect="4:5", resolution=1080, fps=30)),
        ("create_character", dict(id="ana", name="Ana", shirt=607785314)), ("create_character", dict(id="noah", name="Noah"))]),
    ("", [("search_animations", dict(query="look around", rig="R15")), ("search_animations", dict(query="walk", rig="R15"))]),
    ("Noah gets a cape and is a head taller.", [("dress_character", dict(character="noah", make=[dict(ready="cape", color=[40, 70, 170])])), ("shape_character", dict(character="noah", scale=1.15, shape=dict(legs=1.15)))]),
    ("", [("preview_character", dict(character="noah"))]),
    ("They sit by the fire, and Noah hears something.", [
        scene("camp", "The camp fire", 9, [("noah", [3, 3]), ("ana", [-3, 3])], [("noah", "Did you hear that?"), ("ana", "It's only the wind.")],
              animations=[dict(character="noah", animation_id=507766951, start=.5, duration=6)]), plan(1)]),
    ("Nothing in the library cowers the way I want, so I'll animate it myself.", [("create_animation", dict(name="Cowers from the noise", duration=2, keyframes=[
        dict(time=0, pose=dict(waist=[0, 0, 0], head=[0, 0, 0], left_arm=[0, 6, 0], right_arm=[0, 6, 0], left_elbow=[5, 0, 0], right_elbow=[5, 0, 0])),
        dict(time=.4, pose=dict(waist=[25, 0, 0], head=[15, 0, -20], left_arm=[95, 10, 20], right_arm=[95, 10, 20], left_elbow=[110, 0, 0], right_elbow=[110, 0, 0])),
        dict(time=2, pose=dict(waist=[30, 0, 0], head=[10, 0, 20], left_arm=[100, 10, 20], right_arm=[100, 10, 20], left_elbow=[115, 0, 0], right_elbow=[115, 0, 0]))]))]),
    ("", [("search_sounds", dict(query="scary night forest", kind="music")), ("web_search", dict(query="how to film a scary scene at a camp fire", count=3))]),
    ("", [("capture_preview", dict(scene="camp"))]),
    ("", [("shell", dict(command="id"))]),
    ("", [("build_object", dict(scene="camp", id="tent", name="Tent", at=[-9, 0, 6], parts=[
        dict(shape="wedge", at=[0, 2.5, -2], size=[7, 5, 4], color=[196, 90, 40]), dict(shape="wedge", at=[0, 2.5, 2], size=[7, 5, 4], turn=[0, 180, 0], color=[196, 90, 40])])),
          ("set_light", dict(scene="camp", settings=dict(fog=.45, stars=5000))), ("animate", dict(scene="camp", id="object:tent", repeat="swing", keys=[dict(time=0, turn=[0, 0, -2]), dict(time=1.5, turn=[0, 0, 2])]))]),
    ("", [("delegate", dict(title="The noise", task="NOISE: write the scene in which Noah walks off with a torch.")),
          ("delegate", dict(title="The ending", task="ENDING: write the scene in which Ana turns round."))]),
    ("", [("run_luau", dict(code="return #workspace:GetDescendants()")), plan(3)]),
    ("", [("check", {})]),
    ("Three scenes, about half a minute. The last shot holds on Ana's face.", [("finish", {})]),
]
helpers = dict(
    NOISE=[("", [("search_animations", dict(query="walk", rig="R15"))]),
           ("", [scene("noise", "The noise", 10, [("noah", "clearing")], [("noah", "Hello?")], moves=[dict(character="noah", start=1, to="trail_end")])]),
           ("Noah walks down the trail with nobody behind him. The scene is 'noise'.", [])],
    ENDING=[("", [("search_animations", dict(query="surprised", rig="R15"))]),
            ("", [("search_animations", dict(query="idle", rig="R15"))]),
            ("", [scene("ending", "Behind you", 9, [("ana", [0, 2]), ("noah", [0, 7])], [("ana", "Noah? Where are you?"), ("noah", "Here. The whole time.")])]),
            ("Ana turns and Noah is there. The scene is 'ending'.", [])],
)


class Model(BaseHTTPRequestHandler):
    def reply(self, v):
        b = json.dumps(v).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def do_GET(self):
        self.reply(dict(data=[dict(id="stand-in/one"), dict(id="stand-in/two")]))

    def do_POST(self):
        said = json.loads(self.rfile.read(int(self.headers["Content-Length"])))["messages"]
        task = json.dumps(said[1])
        part = next((p for k, p in helpers.items() if k + ":" in task), director)
        turn = sum(m["role"] == "assistant" for m in said)
        for m in said[-6:]:
            if m["role"] == "tool":
                print("  answer", str(m["content"])[:200].replace("\n", " "), flush=True)
        text, calls = part[turn] if turn < len(part) else ("That is all.", [])
        print("turn", turn, [c[0] for c in calls], flush=True)
        time.sleep(wait)
        m = dict(role="assistant", content=text or None)
        if calls:
            m["tool_calls"] = [dict(id=f"c{turn}_{i}", type="function", function=dict(name=n, arguments=json.dumps(a))) for i, (n, a) in enumerate(calls)]
        self.reply(dict(choices=[dict(message=m)]))

    def log_message(self, *_):
        pass


ThreadingHTTPServer(("127.0.0.1", port), Model).serve_forever()
