#!/usr/bin/env python3
"""Builds library/vfx.json, the catalogue of particle effects.

    make-vfx.py REPORT.json [--all]

REPORT.json is what `examples/vfx.rs` published: effects read out of openly
licensed Roblox models, and which of their pictures Roblox gives to anybody.
Those worth having are named in NAMED; what else a film needs is made here
from Kenney's public domain sprites. `--all` keeps every one that is mostly
there, to look at them before they are named."""
import json, re, sys

KANZERO = ("KanzeroG, roblox-vfx-animation", "https://github.com/KanzeroG/roblox-vfx-animation", "MIT")
COMBAT = ("imafreakandyalldontknowit67, steal-a-template", "https://github.com/imafreakandyalldontknowit67/steal-a-template", "MIT")
KENNEY = ("Roblox Creator, with sprites by Kenney", "https://kenney.nl/assets/particle-pack", "CC0")
SOURCES = [KENNEY, KANZERO, COMBAT]
PACKS = {"kanzero": 1, "combat": 2}

# pack, number there -> name, kind, tags, how high its middle belongs
NAMED = {
    ("kanzero", 0): ("Bright hit", "impact", "hit strike blow contact fight", 3),
    ("kanzero", 15): ("Sword hits", "impact", "blade slash cut sword fight", 3),
    ("kanzero", 19): ("White aura", "aura", "power energy glow charge", 0),
    ("kanzero", 20): ("Blazing golden aura", "aura", "power energy transformation hero yellow", 0),
    ("kanzero", 21): ("Golden aura with lightning", "aura", "power energy transformation electric yellow", 0),
    ("kanzero", 22): ("Pink aura", "aura", "power energy evil magic", 0),
    ("kanzero", 27): ("Orange aura", "aura", "power energy flame", 0),
    ("kanzero", 28): ("Purple aura", "aura", "power energy dark magic", 0),
    ("kanzero", 29): ("Red aura", "aura", "power energy rage anger", 0),
    ("kanzero", 32): ("Silver orbs", "magic", "orb sphere energy spell white", 3),
    ("kanzero", 33): ("Electrocuted", "electric", "lightning shock stun electricity body", 3),
    ("kanzero", 38): ("Healing ground", "magic", "heal area green ground spell", 0),
    ("kanzero", 40): ("Rage aura", "aura", "power energy rage red", 0),
    ("kanzero", 41): ("Giant blast", "impact", "explosion beam crush energy huge", 3),
    ("kanzero", 42): ("Golden lightning storm", "aura", "power energy transformation electric yellow", 0),
    ("kanzero", 44): ("Golden charge", "aura", "power up gather energy yellow", 0),
    ("kanzero", 45): ("Crimson charge", "aura", "power up gather energy red", 0),
    ("kanzero", 46): ("Omen aura", "aura", "power energy silver white calm", 0),
    ("kanzero", 47): ("Mystic aura", "aura", "power energy white transparent", 0),
    ("kanzero", 54): ("Slashes", "impact", "blade sword cut claw", 3),
    ("kanzero", 55): ("Heavy hit", "impact", "hit blow burst strong fight", 3),
    ("kanzero", 86): ("Light beam", "magic", "ray pillar holy heaven glow", 0),
    ("kanzero", 109): ("Guard shatters", "impact", "block break shield shards", 3),
    ("kanzero", 110): ("Guard break", "impact", "block shield crack", 3),
    ("kanzero", 111): ("Heavy punch", "impact", "fist hit strong blow fight", 3),
    ("kanzero", 112): ("Punch", "impact", "fist hit blow fight", 3),
    ("kanzero", 113): ("Slash", "impact", "blade sword cut fight", 3),
    ("kanzero", 114): ("Block", "impact", "guard shield defend", 3),
    ("kanzero", 115): ("Blocked hit", "impact", "guard shield defend sparks", 3),
    ("kanzero", 116): ("Parry", "impact", "deflect sword clash sparks", 3),
    ("kanzero", 142): ("Light slash", "impact", "blade sword cut white", 3),
    ("kanzero", 144): ("Fire bird punch", "fire", "fist flame hit bird", 3),
    ("kanzero", 149): ("Phoenix slash", "fire", "blade flame cut sword bird", 3),
    ("combat", 20): ("Combat burst 1", "impact", "hit blow fight burst", 3),
    ("combat", 23): ("Combat burst 2", "impact", "hit blow fight burst", 3),
    ("combat", 35): ("Combat burst 3", "impact", "hit blow fight burst", 3),
    ("combat", 42): ("Combat burst 4", "impact", "hit blow fight burst", 3),
    ("combat", 43): ("Combat burst 5", "impact", "hit blow fight burst", 3),
    ("combat", 64): ("Combat burst 6", "impact", "hit blow fight burst", 3),
}

DEFAULT = {
    "Acceleration": {"v3": [0, 0, 0]}, "Brightness": 1, "Drag": 0, "EmissionDirection": {"e": 1}, "FlipbookFramerate": {"nr": [1, 1]}, "FlipbookLayout": {"e": 0}, "FlipbookMode": {"e": 0},
    "FlipbookStartRandom": False, "LightEmission": 0, "LightInfluence": 0, "LockedToPart": False, "Orientation": {"e": 0}, "RotSpeed": {"nr": [0, 0]}, "Rotation": {"nr": [0, 0]},
    "Shape": {"e": 0}, "ShapeInOut": {"e": 0}, "ShapePartial": 1, "ShapeStyle": {"e": 0}, "SpreadAngle": {"v2": [0, 0]}, "Squash": {"ns": [[0, 0, 0], [1, 0, 0]]}, "VelocityInheritance": 0, "ZOffset": 0,
}
KEEP = {"LightInfluence"}  # (a new emitter is lit by the scene)


def short(x):
    if isinstance(x, float):
        return int(x) if x == int(x) else round(x, 3)
    if isinstance(x, list):
        return [short(v) for v in x]
    if isinstance(x, dict):
        return {k: short(v) for k, v in x.items()}
    return x


def slim(m):
    p = {k: v for k, v in m["p"].items() if k in KEEP or DEFAULT.get(k, "-") != v or m["c"] != "ParticleEmitter"}
    return short({**m, "p": p})


def usable(spec, refused):
    out, had, kept = [], 0, 0
    for h in spec:
        make = []
        for m in h["make"]:
            t = str(m["p"].get("Texture", ""))
            n = re.sub(r"\D", "", t)
            drawn = m["c"] in ("ParticleEmitter", "Beam")
            had += drawn
            if drawn and (not n or int(n) in refused or t.startswith("rbxasset://")):
                continue
            if n:
                m["p"]["Texture"] = "rbxassetid://" + n
            kept += drawn
            make.append(slim(m))
        if make:
            out.append({**h, "make": make})
    return short(out), kept, had


def length(spec):
    burst, end = True, 0
    for h in spec:
        for m in h["make"]:
            if m["c"] == "ParticleEmitter":
                burst &= "emit" in m
                end = max(end, m["p"].get("Lifetime", {"nr": [5, 5]})["nr"][1] + m.get("delay", 0))
    return burst and end > 0, round(min(20, max(0.2, end or 4)), 2)


# Our own ---------------------------------------------------------------------

def seq(v, name="ns"):
    """0.5 | [a, b, …] evenly | [(t, v), …]"""
    if not isinstance(v, list):
        v = [v, v]
    if not (isinstance(v[0], tuple) and len(v[0]) == 2):
        v = [(i / (len(v) - 1), x) for i, x in enumerate(v)]
    return {name: [[t, x, 0] if name == "ns" else [t, *(c / 255 for c in x)] for t, x in v]}


def pair(v):
    return {"nr": list(v) if isinstance(v, tuple) else [v, v]}


def P(tex, life, size, color, alpha=0, speed=0, rate=0, emit=None, spread=0, acc=(0, 0, 0), dir="up", glow=1, bright=1, rot=0, spin=0, drag=0, face=0, z=0, squash=0, shape=0, skin=0, inward=0, locked=False, delay=0):
    p = {
        "Texture": "kenney:" + tex, "Lifetime": pair(life), "Size": seq(size), "Transparency": seq(alpha), "Speed": pair(speed), "Rate": rate or 20,
        "Color": seq(color if isinstance(color, list) else [color, color], "cs"), "SpreadAngle": {"v2": [spread, spread] if not isinstance(spread, tuple) else list(spread)},
        "Acceleration": {"v3": list(acc)}, "EmissionDirection": {"e": {"right": 0, "up": 1, "back": 2, "left": 3, "down": 4, "front": 5}[dir]}, "LightEmission": glow, "LightInfluence": 0 if glow > 0.3 else 1,
        "Brightness": bright, "Rotation": pair(rot), "RotSpeed": pair(spin), "Drag": drag, "Orientation": {"e": face}, "ZOffset": z, "Squash": seq(squash), "Shape": {"e": shape}, "ShapeStyle": {"e": skin}, "ShapeInOut": {"e": inward}, "LockedToPart": locked,
    }
    m = {"c": "ParticleEmitter", "p": p}
    if emit is not None:
        m["emit"] = emit
    if delay:
        m["delay"] = delay
    return m


def L(color, range=16, bright=2):
    return {"c": "PointLight", "p": {"Color": {"rgb": [c / 255 for c in color]}, "Range": range, "Brightness": bright}}


def H(at, *make, size=None):
    h = {"at": list(at), "make": list(make)}
    if size:
        h["size"] = list(size)
    return h


ALL, TURN, W = 180, (0, 360), (255, 255, 255)
FLAT = dict(face=3, speed=0.02)  # lies on the ground


def fire(k=1.0, hot=(255, 236, 170), mid=(255, 146, 50), end=(170, 40, 16)):
    return [
        P("fire_01", (0.5, 0.9), [1.6 * k, 2.6 * k, 0.6 * k], [hot, mid, end], [0.5, 0.15, 0.4, 1], (3 * k, 5 * k), 26, spread=10, rot=TURN, spin=(-60, 60), acc=(0, 3, 0)),
        P("flame_0%d" % 5, (0.35, 0.7), [1.2 * k, 2.4 * k, 0.8 * k], [hot, mid], [0.3, 0.2, 1], (2.5 * k, 4 * k), 12, spread=8, rot=(-12, 12), z=0.4),
        P("light_01", 0.5, 5 * k, mid, 0.82, 0, 6, z=-0.5),
        P("spark_07", (0.8, 1.6), [0.25 * k, 0], [hot, mid], 0, (4 * k, 8 * k), 7, spread=30, acc=(0, 2, 0), drag=1),
    ]


def smoke(color, k=1.0, rate=9, life=(3, 5), speed=(3, 5), alpha=0.55):
    return P("smoke_04", life, [1.6 * k, 3.6 * k, 6.5 * k], color, [1, alpha, alpha + 0.12, 1], speed, rate, spread=9, rot=TURN, spin=(-18, 18), glow=0, drag=0.2)


def ring(color, to, life=0.5, tex="circle_02", delay=0, n=1, z=0):
    return P(tex, life, [0.5, to * 0.8, to], color, [0, 0.35, 1], 0.02, emit=n, face=3, delay=delay, z=z, rot=TURN)


def aura(a, b, k=1.0):
    return [
        H([0, 0.4, 0], P("circle_05", 1.4, [1, 6 * k], a, [1, 0.45, 1], 0.02, 2.5, face=3, rot=TURN), P("light_02", 1, 7 * k, a, 0.8, 0.02, 3, face=3), L(a, 14, 1.6)),
        H([0, 2.4, 0], P("trace_06", (0.4, 0.8), [2.2 * k, 3.4 * k, 1], [W, a, b], [1, 0.35, 1], (4, 8), 24, shape=2, skin=1, acc=(0, 6, 0), squash=1.2, face=1), P("flame_04", (0.5, 0.9), [2.4, 3.6, 1.6], [a, b], [1, 0.55, 1], (3, 6), 18, rot=(-20, 20), shape=2, skin=1, locked=True), size=[3.4, 4.6, 3.4]),
        H([0, 1.5, 0], P("star_08", (0.8, 1.5), [0, 0.5, 0], [W, a], 0, (3, 6), 12, spread=8, acc=(0, 2, 0), rot=TURN), size=[5, 1, 5]),
    ]


def orbit(tex, color, k, rate=10, **o):
    return P(tex, (1, 1.8), [0, k, 0], color, 0.1, (0.6, 1.6), rate, spread=ALL, rot=TURN, spin=(-90, 90), **o)


OURS = [
    ("campfire flames", "fire", "fire campfire burning camp warm flames embers", 0, [H([0, 0.8, 0], *fire(1.0), L((255, 150, 70), 22, 2.4), size=[1.4, 0.4, 1.4]), H([0, 4, 0], smoke((90, 86, 84), 0.7, 5, alpha=0.72))]),
    ("torch flame", "fire", "fire torch candle small flame", 0, [H([0, 0.2, 0], *fire(0.42), L((255, 160, 80), 14, 1.8))]),
    ("big blaze", "fire", "fire large inferno house burning wildfire disaster", 0, [H([0, 1.5, 0], *fire(2.4), L((255, 130, 60), 45, 3.5), size=[7, 1, 7]), H([0, 9, 0], smoke((46, 42, 42), 2.4, 12, alpha=0.45), size=[5, 1, 5])]),
    ("blue flames", "fire", "fire blue magic soul spirit ghost flames", 0, [H([0, 0.8, 0], *fire(1.1, (220, 245, 255), (70, 150, 255), (30, 40, 190)), L((90, 160, 255), 20, 2.4), size=[1.4, 0.4, 1.4])]),
    ("green cursed flames", "fire", "fire green witch cursed poison cauldron flames", 0, [H([0, 0.8, 0], *fire(1.1, (230, 255, 200), (90, 230, 90), (10, 110, 60)), L((110, 240, 120), 20, 2.2), size=[1.4, 0.4, 1.4])]),
    ("chimney smoke", "smoke", "smoke chimney grey rising house factory", 0, [H([0, 0.5, 0], smoke((150, 150, 154), 0.9, 7))]),
    ("black smoke column", "smoke", "smoke black thick wreck burning crash", 0, [H([0, 1, 0], smoke((38, 36, 38), 2, 14, (4, 6), (5, 8), 0.3), size=[2, 0.5, 2])]),
    ("steam", "smoke", "steam vapor hot tea kettle vent white", 0, [H([0, 0.2, 0], P("smoke_07", (1, 1.8), [0.5, 1.6, 2.6], (245, 248, 255), [1, 0.7, 1], (2, 3.4), 9, spread=9, rot=TURN, spin=(-30, 30), glow=0.2))]),
    ("ground fog", "smoke", "fog mist ground creepy graveyard swamp morning", 0, [H([0, 1, 0], P("smoke_05", (6, 9), [9, 13, 15], (214, 222, 236), [1, 0.8, 0.82, 1], (0.4, 1.2), 7, dir="right", spread=(6, 180), rot=TURN, spin=(-6, 6), glow=0), size=[34, 0.6, 34])]),
    ("puff of dust", "smoke", "dust puff landing poof footstep jump fall small", 0, [H([0, 0.4, 0], P("smoke_08", (0.5, 0.9), [0.8, 2.6, 3.2], (206, 190, 164), [0.25, 0.5, 1], (4, 8), emit=12, spread=(8, 180), dir="right", drag=4, rot=TURN, spin=(-60, 60), glow=0)) ]),
    ("vanish in smoke", "smoke", "poof smoke bomb ninja vanish appear teleport magic trick", 0, [H([0, 2.5, 0], P("smoke_09", (0.8, 1.6), [2.4, 5, 6.4], (236, 236, 242), [0, 0.25, 1], (4, 10), emit=26, spread=ALL, drag=4, rot=TURN, spin=(-70, 70), glow=0.1), P("star_06", (0.4, 0.8), [0.9, 0], (255, 244, 200), 0, (10, 18), emit=12, spread=ALL, drag=3, rot=TURN), size=[2, 4, 2])]),
    ("explosion", "impact", "explosion bomb boom blast fire big", 0, [
        H([0, 2, 0], P("light_03", 0.22, [6, 22], (255, 236, 190), [0, 1], 0, emit=2, bright=3, z=3), P("fire_01", (0.5, 1.0), [3, 9, 5], [(255, 246, 200), (255, 150, 50), (120, 40, 20)], [0, 0.1, 1], (10, 22), emit=26, spread=ALL, drag=4, rot=TURN, spin=(-90, 90), bright=2, z=1), P("smoke_10", (1.4, 2.6), [4, 10, 14], [(90, 74, 66), (40, 38, 40)], [1, 0.25, 0.45, 1], (6, 14), emit=22, spread=ALL, drag=3, rot=TURN, spin=(-30, 30), glow=0, acc=(0, 3, 0)),
          P("spark_07", (0.7, 1.5), [0.8, 0], [(255, 240, 180), (255, 120, 40)], 0, (24, 50), emit=36, spread=ALL, drag=1.5, acc=(0, -30, 0), face=2, squash=1.4, bright=2), P("dirt_02", (0.8, 1.6), [1.6, 1.2], (70, 58, 48), [0, 0.2, 1], (16, 34), emit=14, spread=(50, 180), acc=(0, -50, 0), rot=TURN, spin=(-200, 200), glow=0), L((255, 170, 80), 50, 8)),
        H([0, 0.3, 0], ring((255, 210, 150), 34, 0.45))]),
    ("small explosion", "impact", "explosion small pop blast firecracker", 0, [H([0, 1, 0], P("light_03", 0.15, [2, 8], (255, 236, 190), [0, 1], 0, emit=2, bright=3, z=2), P("fire_02", (0.3, 0.6), [1, 3.4, 2], [(255, 246, 200), (255, 140, 40), (110, 40, 20)], [0, 0.1, 1], (4, 10), emit=14, spread=ALL, drag=4, rot=TURN, bright=2), P("smoke_10", (0.8, 1.4), [1, 3.4, 5], (72, 66, 64), [1, 0.35, 1], (2, 6), emit=10, spread=ALL, drag=3, rot=TURN, glow=0, acc=(0, 3, 0)), P("spark_07", (0.3, 0.7), [0.4, 0], (255, 200, 110), 0, (12, 26), emit=16, spread=ALL, acc=(0, -30, 0), face=2, squash=1.4), L((255, 170, 80), 22, 5))]),
    ("ground slam", "impact", "slam stomp shockwave crack landing hero heavy ground", 0, [H([0, 0.25, 0], ring(W, 24, 0.4), ring((220, 210, 190), 18, 0.7, "circle_05", 0.05), P("scorch_02", 2.6, [8, 9], (30, 26, 24), [0.1, 0.25, 1], 0.02, emit=1, face=3, glow=0, rot=TURN), P("smoke_08", (0.7, 1.3), [1.6, 5, 6.5], (190, 174, 150), [0.2, 0.5, 1], (14, 26), emit=26, spread=(6, 180), dir="right", drag=4, rot=TURN, glow=0), P("dirt_03", (0.7, 1.3), [1.4, 1], (96, 80, 64), [0, 0.1, 1], (18, 34), emit=16, spread=(30, 180), acc=(0, -70, 0), rot=TURN, spin=(-200, 200), glow=0))]),
    ("shockwave", "impact", "shockwave ring pulse energy wave force", 0, [H([0, 1, 0], ring((190, 226, 255), 40, 0.6), ring(W, 28, 0.45, "circle_03", 0.06), P("light_01", 0.3, [3, 12], (190, 226, 255), [0.2, 1], 0, emit=1))]),
    ("hit spark", "impact", "hit punch impact comic pow spark fight", 3, [H([0, 0, 0], P("star_07", 0.18, [1, 5.5], (255, 250, 224), [0, 0.1, 1], 0, emit=1, rot=TURN, bright=2, z=2), P("muzzle_04", 0.16, [2, 6], (255, 214, 110), [0, 1], 0, emit=2, rot=TURN, z=1), P("spark_07", (0.2, 0.4), [0.6, 0], (255, 230, 150), 0, (16, 30), emit=14, spread=ALL, drag=3, face=2, squash=1.5))]),
    ("muzzle flash", "impact", "gun shot muzzle flash blaster cannon", 3, [H([0, 0, 0], P("muzzle_02", 0.09, [1.6, 2.6], (255, 226, 150), [0, 0.6], 0, emit=2, rot=(-10, 10), bright=3), P("smoke_07", (0.4, 0.8), [0.5, 1.8], (200, 200, 204), [0.6, 1], (4, 8), emit=5, dir="front", spread=14, drag=3, rot=TURN, glow=0), P("spark_07", (0.1, 0.25), [0.3, 0], (255, 210, 120), 0, (24, 40), emit=8, dir="front", spread=16, face=2, squash=1.6), L((255, 210, 130), 14, 5))]),
    ("lightning strike", "electric", "lightning strike thunder bolt storm sky", 0, [H([0, 12, 0], P("spark_05", 0.12, 24, (224, 236, 255), [0, 0.3], 0, emit=2, bright=4, z=2, face=1), P("spark_06", 0.16, 24, (170, 200, 255), [0, 0.6], 0, emit=1, bright=3, delay=0.12, face=1)), H([0, 0.4, 0], P("light_03", 0.25, [6, 20], (210, 226, 255), [0, 1], 0, emit=2, bright=3), ring((190, 214, 255), 22, 0.4), P("spark_07", (0.3, 0.8), [0.5, 0], (210, 230, 255), 0, (16, 34), emit=26, spread=(70, 180), acc=(0, -40, 0), face=2, squash=1.6), P("scorch_01", 3, 7, (18, 18, 24), [0.1, 0.3, 1], 0.02, emit=1, face=3, glow=0), P("smoke_07", (0.8, 1.6), [1, 4], (120, 120, 130), [0.5, 1], (2, 5), emit=8, spread=30, rot=TURN, glow=0), L((200, 220, 255), 60, 9))]),
    ("electric arcs", "electric", "electric electricity sparks shock energy zap power crackling", 3, [H([0, 0, 0], P("spark_01", (0.06, 0.14), (3), (190, 224, 255), [0, 0.2, 0.7], 0, 14, rot=TURN, bright=3, locked=True), P("spark_04", (0.06, 0.16), 3.6, (120, 180, 255), [0, 0.5], 0, 10, rot=TURN, bright=3, locked=True), P("spark_07", (0.2, 0.5), [0.35, 0], (210, 236, 255), 0, (6, 14), 16, spread=ALL, acc=(0, -20, 0), face=2, squash=1), L((140, 190, 255), 14, 2), size=[2.6, 4.4, 2]) ]),
    ("welding sparks", "electric", "sparks welding broken wire machine short circuit", 0, [H([0, 0.5, 0], P("spark_07", (0.4, 1), [0.3, 0], [(255, 246, 210), (255, 160, 60)], 0, (12, 24), 60, spread=34, acc=(0, -45, 0), face=2, squash=1.4, bright=2), P("star_08", 0.08, (2.4), (230, 240, 255), 0.1, 0, 18, rot=TURN, bright=2), L((255, 226, 170), 12, 2.4))]),
    ("magic sparkles", "magic", "magic sparkles fairy glitter twinkle enchanted wand", 2.5, [H([0, 0, 0], orbit("star_08", [W, (255, 226, 130)], 0.8, 18), orbit("star_06", [W, (255, 180, 226)], 0.5, 12), P("light_01", 1.4, [1, 2.4, 1], (255, 214, 240), [1, 0.85, 1], 0.3, 3, spread=ALL), size=[4, 5, 4])]),
    ("healing glow", "magic", "heal healing green recovery health potion nature", 0, [H([0, 0.3, 0], P("magic_01", 2, [7, 7.6], (120, 255, 150), [1, 0.35, 1], 0.02, 0.9, face=3, spin=(40, 40)), P("light_02", 1, 8, (90, 230, 130), 0.82, 0.02, 2, face=3), L((120, 255, 160), 16, 1.6)), H([0, 0.6, 0], P("star_04", (1, 1.8), [0, 0.6, 0], (190, 255, 200), 0, (2.5, 5), 16, spread=6, rot=TURN, acc=(0, 1, 0)), P("trace_01", (0.7, 1.2), [1.4, 2.6], (120, 255, 160), [1, 0.5, 1], (4, 7), 10, face=1), size=[6, 0.4, 6])]),
    ("level up", "magic", "level up win reward golden light pillar celebration unlock", 0, [H([0, 0.3, 0], ring((255, 226, 120), 16, 0.7), ring(W, 11, 0.5, "circle_03", 0.1), P("light_02", 1.2, [5, 13], (255, 214, 110), [0.2, 1], 0.02, emit=1, face=3), L((255, 220, 130), 24, 4)), H([0, 0.5, 0], P("trace_07", (0.6, 1.1), [2, 5, 6], [W, (255, 214, 100)], [0.2, 0.3, 1], (12, 20), emit=26, spread=2, drag=1.5, face=1, squash=1), P("star_06", (0.9, 1.7), [0.9, 0], [W, (255, 206, 90)], 0, (8, 18), emit=30, spread=12, drag=1.5, rot=TURN, spin=(-120, 120)), size=[5, 0.4, 5])]),
    ("summoning circle", "magic", "summon ritual circle rune spell magic ground purple portal demon", 0, [H([0, 0.25, 0], P("magic_01", 3, 13, (190, 110, 255), [1, 0.15, 0.15, 1], 0.02, 0.9, face=3, spin=(24, 24), bright=2), P("magic_02", 3, 9, (240, 190, 255), [1, 0.25, 0.25, 1], 0.02, 0.9, face=3, spin=(-36, -36)), P("light_02", 1, 15, (130, 60, 220), 0.8, 0.02, 3, face=3), L((180, 100, 255), 24, 2.4)), H([0, 0.6, 0], P("trace_03", (0.8, 1.5), [1, 2.4, 0.4], (200, 140, 255), [1, 0.4, 1], (3, 7), 18, face=1, acc=(0, 3, 0)), size=[10, 0.3, 10])]),
    ("portal", "magic", "portal gateway swirl vortex teleport door dimension", 4.5, [H([0, 0, 0], P("twirl_02", 1.6, [6, 8.4], (110, 90, 255), [1, 0.1, 1], 0, 4, rot=TURN, spin=(120, 200), locked=True, bright=2), P("twirl_01", 1.2, [8.6, 5], (90, 220, 255), [1, 0.3, 1], 0, 4, rot=TURN, spin=(160, 260), locked=True, bright=2, z=0.3), P("light_01", 0.8, 10, (100, 90, 255), 0.72, 0, 4, z=-0.5), P("star_08", (0.6, 1.1), [0.7, 0], W, 0, (3, 7), 16, spread=ALL, rot=TURN), L((120, 120, 255), 22, 2.6))]),
    ("love hearts", "emotion", "hearts love romance kiss crush cute", 5.4, [H([0, 0, 0], P("symbol_01", (1.2, 2), [0, 0.9, 0.7], [(255, 110, 150), (255, 60, 110)], [0, 0, 0.2, 1], (1.4, 2.6), 4, spread=26, rot=(-16, 16), glow=0.4), size=[2.4, 0.4, 2])]),
    ("dizzy stars", "emotion", "dizzy stars stunned knocked out confused head", 5.6, [H([0, 0, 0], P("symbol_02", (0.7, 1.1), [0, 0.7, 0], (255, 226, 90), 0, (0.4, 1), 9, spread=(4, 180), dir="right", rot=TURN, spin=(120, 220), glow=0.5, shape=2, skin=1), size=[3, 0.3, 3])]),
    ("angry burst", "emotion", "angry rage steam mad fury red", 5, [H([0, 0, 0], P("star_01", 0.7, [0.4, 2, 1.8], (255, 70, 60), [0, 0, 1], 0.4, 1.6, rot=TURN, glow=0.4, z=1), P("smoke_07", (0.5, 0.9), [0.4, 1.4], (255, 190, 180), [0.3, 1], (4, 7), 8, spread=(8, 60), rot=TURN, glow=0.2), size=[1.8, 0.4, 1.2])]),
    ("firework burst", "party", "firework fireworks celebration new year night sky party", 24, [H([0, 0, 0], P("light_03", 0.25, [5, 16], (255, 240, 210), [0, 1], 0, emit=1, bright=3), P("spark_07", (1.1, 1.8), [1.1, 0.8, 0], [(255, 246, 210), (255, 90, 130)], [0, 0, 1], (26, 30), emit=70, spread=ALL, drag=2, acc=(0, -7, 0), face=2, squash=1.2, bright=3), P("star_08", (0.9, 1.6), [1.3, 0], [W, (110, 200, 255)], 0, (12, 20), emit=36, spread=ALL, drag=2, acc=(0, -6, 0), rot=TURN, bright=2), P("star_08", (0.2, 0.4), [1, 0], (255, 230, 140), 0, (12, 22), emit=26, spread=ALL, delay=1.1, rot=TURN), L((255, 170, 190), 50, 6))]),
    ("fountain spray", "water", "water fountain spray jet", 0, [H([0, 0.4, 0], P("circle_05", (1.0, 1.5), [0.4, 0.9], (196, 226, 246), [0.3, 0.6, 1], (18, 22), 70, spread=7, acc=(0, -32, 0), glow=0.2), P("trace_02", (0.8, 1.2), [1.4, 2], (222, 240, 252), [0.5, 0.7, 1], (17, 21), 30, spread=5, acc=(0, -32, 0), face=2, glow=0.2), P("smoke_07", (0.7, 1.2), [1, 3], (232, 244, 252), [0.8, 1], (1, 3), 8, spread=40, rot=TURN, glow=0.1))]),
    ("water splash", "water", "splash water puddle jump dive", 0, [H([0, 0.2, 0], ring((206, 232, 250), 11, 0.8, "circle_02"), P("circle_05", (0.5, 0.9), [0.8, 0.4], (206, 232, 250), [0.1, 0.4, 1], (12, 22), emit=34, spread=(30, 180), acc=(0, -55, 0), glow=0.2), P("trace_07", (0.3, 0.6), [2, 4], (226, 242, 252), [0.35, 1], (8, 16), emit=12, spread=(24, 180), acc=(0, -40, 0), face=2, glow=0.2), P("smoke_07", (0.4, 0.8), [1.4, 4], (232, 244, 252), [0.65, 1], (4, 8), emit=8, spread=40, rot=TURN, glow=0.1))]),
    ("bubbles", "water", "bubbles underwater bath soap sea", 0, [H([0, 0.5, 0], P("circle_02", (1.8, 3.2), [0.2, 0.7, 0.8], (206, 238, 255), [0.4, 0.3, 0.3, 1], (2, 4), 10, spread=16, glow=0.4, acc=(0, 0.6, 0)), size=[5, 0.4, 5])]),
    ("waterfall mist", "water", "waterfall mist spray river foam", 0, [H([0, 1, 0], P("smoke_05", (1.4, 2.4), [3, 7, 9], (232, 242, 250), [1, 0.65, 1], (3, 7), 18, spread=60, rot=TURN, spin=(-20, 20), glow=0.1), P("circle_05", (0.5, 1), [0.4, 0.2], (220, 238, 250), 0.3, (8, 15), 40, spread=50, acc=(0, -40, 0), glow=0.2), size=[16, 0.5, 3])]),
    ("fireflies", "nature", "fireflies night forest glow garden summer", 3, [H([0, 0, 0], P("light_01", (2.4, 4.4), [0, 0.7, 0.2, 0.7, 0], (226, 255, 130), 0, (0.5, 1.8), 14, spread=ALL, bright=2), size=[24, 6, 24])]),
    ("falling petals", "nature", "petals cherry blossom sakura spring wind pink", 12, [H([0, 0, 0], P("flame_05", (5, 7), 0.55, [(255, 206, 222), (255, 170, 200)], [1, 0, 0, 1], (1.6, 2.8), 22, dir="down", spread=24, rot=TURN, spin=(-140, 140), acc=(0.7, -0.3, 0.2), glow=0.1), size=[30, 1, 30])]),
    ("floating embers", "nature", "embers ash floating fire war battlefield volcano", 0, [H([0, 1, 0], P("light_01", (3, 5), [0, 0.35, 0.3, 0], [(255, 210, 120), (255, 110, 40)], 0, (2, 4.5), 26, spread=22, acc=(0.5, 0.4, 0), bright=3), size=[24, 1, 24])]),
    ("dust in sunbeams", "nature", "dust motes sunbeam old attic library quiet dusty", 5, [H([0, 0, 0], P("light_01", (5, 8), [0, 0.16, 0.16, 0], (255, 238, 200), [1, 0.4, 0.4, 1], (0.2, 0.7), 26, spread=ALL, glow=0.7), size=[18, 9, 18])]),
    ("whirlwind", "nature", "tornado whirlwind wind storm swirl spinning", 0, [H([0, y, 0], P("twirl_03", (0.5, 0.8), [w, w * 1.15], (214, 214, 220), [1, 0.35, 1], 0.03, 7, face=3, spin=(500, 700), rot=TURN, glow=0.1), P("smoke_08", (0.4, 0.8), [1.4, 2.6], (196, 186, 170), [0.7, 1], (6, 12), 7, dir="right", spread=(8, 180), drag=2, rot=TURN, glow=0)) for y, w in ((0.5, 4), (3, 5), (6, 7), (9.5, 9.5), (13.5, 13))]),
    ("freezing burst", "ice", "ice frost freeze cold snow burst", 0, [H([0, 2, 0], P("smoke_07", (0.7, 1.4), [2, 6, 7.5], (206, 236, 255), [0.4, 0.6, 1], (6, 14), emit=20, spread=ALL, drag=4, rot=TURN, glow=0.3), P("star_04", (0.6, 1.2), [1.1, 0], (226, 246, 255), 0, (12, 24), emit=26, spread=ALL, drag=2.5, rot=TURN, spin=(-120, 120), bright=2), L((170, 220, 255), 20, 4)), H([0, 0.25, 0], ring((200, 236, 255), 20, 0.5))]),
    ("cold breath of frost", "ice", "ice frost cold mist freezer snowflakes chilly", 0, [H([0, 0.8, 0], P("smoke_07", (1.6, 2.6), [2, 4, 5], (210, 234, 255), [1, 0.72, 1], (0.6, 1.6), 9, spread=(20, 180), dir="right", rot=TURN, glow=0.2), P("star_04", (1.4, 2.4), [0, 0.4, 0], (232, 248, 255), 0, (0.5, 1.8), 12, spread=ALL, acc=(0, -1, 0), rot=TURN), size=[6, 0.6, 6])]),
    ("poison cloud", "magic", "poison toxic gas green cloud stink smell", 0, [H([0, 1.6, 0], P("smoke_05", (1.6, 2.8), [2, 4.6, 6], [(150, 220, 80), (90, 150, 50)], [1, 0.55, 1], (0.8, 2.4), 13, spread=ALL, rot=TURN, spin=(-30, 30), glow=0.1), P("circle_02", (0.8, 1.6), [0.2, 0.7], (190, 255, 110), [0.2, 0.2, 1], (1, 3), 8, spread=20, glow=0.4), size=[5, 1.6, 5])]),
    ("sword slash", "impact", "sword slash cut swing blade sweep", 3, [H([0, 0, 0], P("slash_02", 0.2, [5, 8.5], (226, 242, 255), [0, 0.1, 1], 0, emit=1, rot=(20, 20), spin=(-420, -420), bright=3), P("slash_01", 0.26, [5.4, 9], (130, 190, 255), [0.1, 1], 0, emit=1, rot=(30, 30), spin=(-420, -420), bright=2), P("spark_07", (0.15, 0.35), [0.5, 0], (230, 244, 255), 0, (18, 30), emit=10, spread=(30, 70), dir="right", face=2, squash=1.5))]),
    ("speed lines", "smoke", "speed fast dash run wind lines", 3, [H([0, 0, 0], P("trace_05", (0.15, 0.3), [2.4, 3.4], W, [1, 0.4, 1], (40, 60), 40, dir="back", spread=2, face=2, squash=1.8, glow=0.6), size=[5, 5, 1])]),
    ("golden aura", "aura", "aura power energy golden charge hero super", 0, aura((255, 214, 90), (255, 140, 40))),
    ("blue aura", "aura", "aura power energy blue charge calm water", 0, aura((110, 190, 255), (40, 90, 255))),
    ("crimson aura", "aura", "aura power energy red rage evil villain", 0, aura((255, 90, 80), (150, 10, 40))),
    ("shadow aura", "aura", "aura dark shadow evil villain curse purple", 0, aura((170, 90, 255), (60, 10, 110)) + [H([0, 1.6, 0], smoke((26, 18, 36), 0.8, 12, (0.8, 1.6), (2, 4), 0.4), size=[3, 2, 3])]),
    ("energy charging up", "magic", "charge energy gather beam power orb attack", 3, [H([0, 0, 0], P("trace_05", (0.35, 0.6), [2.6, 0.4], (150, 220, 255), [1, 0.1, 0], (9, 13), 36, shape=1, skin=1, inward=1, face=2, squash=1.2, bright=2), size=[10, 10, 10]), H([0, 0, 0], P("light_03", 0.4, [2.6, 3.4], W, 0.2, 0, 14, bright=3, locked=True), P("light_01", 0.6, [5, 8], (90, 170, 255), 0.6, 0, 8, locked=True), P("spark_02", 0.12, (4.4), (180, 224, 255), [0.1, 0.6], 0, 8, rot=TURN, bright=2, locked=True), L((130, 200, 255), 20, 3))]),
    ("spotlit rays of glory", "magic", "holy divine angel light rays heaven treasure glow", 3, [H([0, 0, 0], P("star_09", 2, [7, 9], (255, 240, 180), [1, 0.5, 1], 0, 1.6, rot=TURN, spin=(14, 26), z=-1), P("light_01", 1.2, 8, (255, 226, 140), 0.72, 0, 3, z=-1), orbit("star_08", (255, 244, 200), 0.6, 7), L((255, 230, 160), 18, 2), size=[3, 3, 3])]),
    ("ghost wisps", "nature", "ghost spirit wisps haunted spooky souls", 2, [H([0, 0, 0], P("flame_06", (1.6, 2.8), [0.4, 1.8, 0.4], (190, 240, 255), [1, 0.4, 1], (1.4, 3), 7, spread=30, rot=(-24, 24), glow=0.9), P("light_01", (1.6, 2.6), [0.6, 2, 0.4], (120, 200, 255), [1, 0.6, 1], (1, 2.4), 6, spread=40), size=[9, 3, 9])]),
]


def main():
    report = json.load(open(sys.argv[1]))
    refused = {int(re.sub(r"\D", "", str(i)) or 0) for i in report["refused"]}
    out = []
    for name, kind, tags, lift, spec in OURS:
        spec = [{**h, "make": [slim(m) for m in h["make"]]} for h in short(spec)]
        burst, seconds = length(spec)
        out.append({"name": name, "kind": kind, "tags": tags, "from": 0, "lift": lift, "burst": burst, "seconds": seconds, "spec": spec})
    for pack, src in PACKS.items():
        for i, (name, spec) in enumerate(report[pack]):
            named = NAMED.get((pack, i))
            if not named and "--all" not in sys.argv:
                continue
            spec, kept, had = usable(spec, refused)
            if not named:
                if kept < 2 and had > 1 or not kept or kept < had * 0.8:
                    continue
                named = (f"{pack} {i} {name.strip()}".strip(), "?", "", 3)
            burst, seconds = length(spec)
            name, kind, tags, lift = named
            out.append({"name": name, "kind": kind, "tags": tags, "from": src, "lift": lift, "burst": burst, "seconds": seconds, "spec": spec})
    for e in out:
        e["name"] = e["name"][:1].upper() + e["name"][1:]
        e["key"] = re.sub(r"[^a-z0-9]+", "-", e["name"].lower()).strip("-")
    twice = [e["key"] for e in out if sum(o["key"] == e["key"] for o in out) > 1]
    assert not twice, twice
    with open("library/vfx.json", "w") as f:
        f.write(json.dumps({"sources": [{"by": a, "url": u, "licence": l} for a, u, l in SOURCES]})[:-1] + ', "effects": [\n')
        f.write(",\n".join(json.dumps({"key": e.pop("key"), **e}, separators=(",", ":")) for e in out) + "\n]}\n")
    print(len(out), "effects")


main()
