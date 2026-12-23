#!/usr/bin/env python3
"""Builds library/sounds.tsv: a catalogue of public domain (CC0) music and
sound effects kept in public GitHub repositories. Every file is downloaded
once, decoded and measured (length, loudness, tempo, key, energy) and then
thrown away: the catalogue only says where to find it, at a fixed commit.

    harvest-sounds.py OUT.tsv        (needs ffmpeg and numpy, and gh)

Lines: `@ n repo commit licence` for a source, then one line a sound:
key, kind, seconds, gain in dB, bytes, source, path, title, author, words."""
import collections, concurrent.futures as cf, json, os, re, subprocess, sys, time, urllib.parse, urllib.request
import numpy as np

RATE = 11025
MIRROR = "zuujis-cc0/cc0-mirror"
AUDIO = {".ogg": 0, ".mp3": 1, ".flac": 2, ".wav": 3}
FREEPD = "0lhi/FreePD"
KENNEY = "Mcamento8/open-game-sfx-index"
HOLIZNA = "Gedion-hub/briefroute-free-audio"
MOODS = {"Comedy": "comedy funny silly", "Epic": "epic dramatic heroic trailer", "Horror": "horror scary creepy dark", "Romance": "romantic sentimental tender love",
         "Scoring": "underscore background film", "Upbeat": "upbeat happy positive uplifting", "World": "world ethnic folk", "Electronic": "electronic synth", "Miscellaneous": ""}
# Roblox films are watched by children.
RUDE = re.compile(r"vulgar|expletive|sex|porn|fuck|shit|bitch|nsfw|orgasm|moan(?!s? *(zombie|ghost))|drug|cocaine|nazi|rape|slut|whore|penis|fart porn|hentai|suicid", re.I)


def gh(path, raw=False):
    a = ["gh", "api", path] + (["-H", "Accept: application/vnd.github.raw"] if raw else [])
    for wait in (3, 20, 60, 0):
        r = subprocess.run(a, capture_output=True)
        if r.returncode == 0:
            return r.stdout if raw else json.loads(r.stdout)
        if b"404" in r.stderr or b"409" in r.stderr:
            return None
        time.sleep(wait)
    print("gone:", path, r.stderr[:200], flush=True)
    return None


def tree(repo):
    c = gh(f"repos/{repo}/commits/HEAD")
    if not c:
        return None, []
    t = gh(f"repos/{repo}/git/trees/{c['sha']}?recursive=1")
    return c["sha"], [(f["path"], f.get("size", 0)) for f in (t or {}).get("tree", []) if f["type"] == "blob"]


def nice(stem):
    s = re.sub(r"(?<=[a-z])(?=[A-Z])", " ", urllib.parse.unquote(stem))
    s = re.sub(r"[_\-+.]+", " ", s)
    return re.sub(r"\s+", " ", s).strip()


def slug(s):
    return re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")[:48].strip("-")


def one_format(files):
    """The best of each sound that comes in several formats."""
    best = {}
    for path, size in files:
        stem, ext = os.path.splitext(path)
        if ext.lower() not in AUDIO or "__MACOSX" in path:
            continue
        name = re.sub(r"[_ -]*(ogg|mp3|wav|flac)$", "", os.path.basename(stem).lower())
        name = re.sub(r"_\d$", "", name)
        rank = (AUDIO[ext.lower()], size)
        if name not in best or rank < best[name][0]:
            best[name] = (rank, path, size)
    return [(p, s) for _, p, s in best.values()]


def wanted():
    out = []
    plan = json.loads(gh(f"repos/{MIRROR}/contents/plan/opengameart.json", raw=True))["assets"]
    repos = collections.defaultdict(dict)
    for aid, a in plan.items():
        m = a["meta"]
        if m["kind"] in ("music", "sound-effect") and m["group"] != "kenney-sound-effect":
            repos[a["repo"]][urllib.parse.unquote(aid)] = m
    for repo, items in sorted(repos.items()):
        sha, files = tree("zuujis-cc0/" + repo)
        by = collections.defaultdict(list)
        for path, size in files:
            by[urllib.parse.unquote(path.split("/")[0])].append((path, size))
        n = 0
        for aid, m in items.items():
            music = m["kind"] == "music"
            title = m["name"].strip()
            got = [f for f in one_format(by.get(aid, [])) if 1500 < f[1] < (12e6 if music else 4e6)]
            got.sort(key=lambda f: f[0])
            for path, size in got[: 10 if music else 40]:
                stem = nice(os.path.splitext(os.path.basename(path))[0])
                same = slug(stem) in slug(title) or slug(title) in slug(stem) or len(got) == 1
                out.append(dict(kind="music" if music else "effect", repo="zuujis-cc0/" + repo, sha=sha, path=path, size=size, title=title if same and len(got) == 1 else (stem if same else f"{title}: {stem}"),
                                author=", ".join(m["authors"]), words="", base=f"{title} {stem}"))
                n += 1
        print(repo, sha and sha[:8], len(files), "files,", n, "taken", flush=True)
    sha, files = tree(FREEPD)
    seen = set()
    for path, size in sorted(files, key=lambda f: f[0].startswith("Zoned")):
        folder, name = path.split("/")[0], os.path.splitext(os.path.basename(path))[0]
        if not path.endswith(".mp3") or size > 12e6 or slug(name) in seen:
            continue
        seen.add(slug(name))
        out.append(dict(kind="music", repo=FREEPD, sha=sha, path=path, size=size, title=name.replace("⧸", "/"), author="FreePD", words=MOODS.get(folder, ""), base=name))
    print("FreePD", len(seen), flush=True)
    sha, _ = tree(KENNEY)
    index = json.loads(gh(f"repos/{KENNEY}/contents/index.json", raw=True))
    for s in index["sounds"]:
        if s["pack"].startswith("oga-"):
            continue
        path = s["file_ogg"] or s["file_wav"]
        out.append(dict(kind="music" if s["pack"] == "music-jingles" else "effect", repo=KENNEY, sha=sha, path=path, size=s["size_ogg"] or s["size_wav"] or 0, title=nice(s["title"]), author="Kenney",
                        words=s["pack"].replace("-", " ") + " " + " ".join(k for k in s["keywords_en"] if not k.isdigit()), base=""))
    sha, _ = tree(HOLIZNA)
    index = json.loads(gh(f"repos/{HOLIZNA}/contents/catalog.json", raw=True))
    rows = index if isinstance(index, list) else next(v for v in index.values() if isinstance(v, list))
    print(json.dumps(rows[0])[:600], flush=True)
    for r in rows:
        path = r.get("file") or r.get("path") or ""
        if path.startswith("music/holizna"):
            tags = r.get("tags") or r.get("genres") or r.get("genre") or ""
            out.append(dict(kind="music", repo=HOLIZNA, sha=sha, path=path, size=r.get("bytes") or r.get("size") or 0, title=r.get("title") or nice(os.path.basename(path)), author="HoliznaCC0",
                            words=" ".join(tags) if isinstance(tags, list) else str(tags), base=""))
    return [o for o in out if o["sha"] and not RUDE.search(o["title"] + " " + o["path"])]


MAJOR = np.array([6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88])
MINOR = np.array([6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17])


def listen(x):
    """Words for how a piece of music feels, from what can be measured."""
    n, hop = 4096, 1024
    if len(x) < n * 4:
        return []
    f = np.lib.stride_tricks.sliding_window_view(x, n)[::hop] * np.hanning(n)
    s = np.abs(np.fft.rfft(f, axis=1)).astype(np.float32)
    hz = np.fft.rfftfreq(n, 1 / RATE)
    power = s.sum(1) + 1e-6
    bright = float(np.median((s * hz).sum(1) / power))
    use = (hz > 60) & (hz < 2000)
    pitch = np.round(12 * np.log2(hz[use] / 440) + 69).astype(int) % 12
    chroma = np.zeros(12)
    np.add.at(chroma, pitch, (s[:, use] ** 2).mean(0) ** 0.5)
    fit = [(np.corrcoef(np.roll(p, k), chroma)[0, 1], mode) for k in range(12) for p, mode in ((MAJOR, "major"), (MINOR, "minor"))]
    mode = max(fit)[1]
    log = np.log1p(s)
    flux = np.maximum(np.diff(log, axis=0), 0).mean(1)
    busy = float(flux.mean())
    f2 = flux - flux.mean()
    ac = np.correlate(f2, f2, "full")[len(f2) - 1:]
    lags = np.arange(1, len(ac))
    bpm = 60 * RATE / hop / lags
    ok = (bpm > 55) & (bpm < 190)
    tempo = float(bpm[ok][np.argmax(ac[1:][ok] * np.exp(-0.5 * (np.log2(bpm[ok] / 110) / 0.9) ** 2))]) if ok.any() else 0
    beat = float(ac[1:][ok].max() / (ac[0] + 1e-9)) if ok.any() else 0
    return [mode, bright, busy, tempo, beat]


def measure(o):
    url = f"https://raw.githubusercontent.com/{o['repo']}/{o['sha']}/" + urllib.parse.quote(o["path"])
    data = None
    for wait in (1, 5, 20, 0):
        try:
            data = urllib.request.urlopen(url, timeout=60).read()
            break
        except Exception as e:
            why = e
            time.sleep(wait)
    if data is None:
        print("no file:", url, why, flush=True)
        return None
    o["size"] = len(data)
    pipe = lambda *a: subprocess.run(["ffmpeg", "-v", "error", "-i", "-", *a], input=data, capture_output=True, timeout=120)
    try:
        r = pipe("-map", "0:a:0", "-ac", "1", "-ar", str(RATE), "-f", "s16le", "-")
    except subprocess.TimeoutExpired:
        return None
    x = np.frombuffer(r.stdout[: len(r.stdout) // 2 * 2], np.int16).astype(np.float32) / 32768
    if len(x) < RATE * 0.03 or np.abs(x).max() < 0.002:
        return None
    o["seconds"] = len(x) / RATE
    # Loudness of the parts that sound, in blocks of 0.4 s.
    b = min(len(x), int(RATE * 0.4))
    rms = np.sqrt((x[: len(x) // b * b].reshape(-1, b) ** 2).mean(1)) + 1e-9
    loud = 20 * np.log10(np.sqrt((rms[rms > rms.max() * 0.1] ** 2).mean()))
    peak = 20 * np.log10(np.abs(x).max())
    o["gain"] = float(np.clip(min((-19 if o["kind"] == "music" else -17) - loud, -0.5 - peak + 6), -30, 24))
    if o["kind"] == "music":
        mid = x[len(x) // 5:][: RATE * 60]
        o["feel"] = listen(mid if len(mid) > RATE * 8 else x)
    return o


def main():
    todo = wanted()
    print(len(todo), "to listen to,", sum(o["size"] for o in todo) / 1e9, "GB", flush=True)
    done, began = [], time.time()
    with cf.ThreadPoolExecutor(12) as pool:
        for i, o in enumerate(pool.map(measure, todo)):
            if i % 500 == 0:
                print(i, len(done), f"{time.time() - began:.0f}s", flush=True)
            if o:
                done.append(o)
    # Calm or lively, dark or bright: against everything else here.
    feel = np.array([o["feel"][1:4] for o in done if o.get("feel")])
    q = np.quantile(feel, [0.3, 0.7], axis=0)
    for o in done:
        f = o.get("feel")
        if not f:
            continue
        mode, bright, busy, tempo, beat = f
        w = [mode]
        w += ["dark" if bright < q[0][0] else "bright" if bright > q[1][0] else ""]
        calm, lively = busy < q[0][1] and tempo < 125, busy > q[1][1] and beat > 0.15
        w += ["calm" if calm else "energetic" if lively else ""]
        w += [("sad melancholy" if calm else "tense intense" if lively else "serious") if mode == "minor" else ("peaceful gentle" if calm else "happy cheerful" if lively else "warm")]
        w += [f"{tempo:.0f}bpm" if beat > 0.15 else "ambient"]
        o["words"] += " " + " ".join(w)
    # Effects as long as this are places rather than events.
    place = re.compile(r"ambien|atmos|wind|rain|forest|crowd|loop|ocean|waves|river|water ?flow|crickets|birds|traffic|engine|fire|storm|noise|hum\b|room", re.I)
    for o in done:
        if o["kind"] == "effect" and o["seconds"] > 9 and place.search(o["title"] + o["path"]):
            o["kind"] = "ambience"
    sources, keys, lines = {}, set(), []
    done.sort(key=lambda o: (o["kind"], slug(o["title"]), o["path"]))
    for o in done:
        src = sources.setdefault((o["repo"], o["sha"]), len(sources))
        first = slug(o["title"]) or "sound"
        key = next(k for n in range(1, 9999) for k in [first if n == 1 else f"{first}-{n}"] if k not in keys)
        keys.add(key)
        clean = lambda s: re.sub(r"\s+", " ", s).strip()
        words = " ".join(dict.fromkeys(clean(o["words"]).lower().split()))
        lines.append("\t".join([key, o["kind"], f"{o['seconds']:.2f}", f"{o['gain']:.1f}", str(o["size"]), str(src), o["path"], clean(o["title"])[:90], clean(o["author"])[:40], words]))
    with open(sys.argv[1], "w") as f:
        for (repo, sha), n in sources.items():
            f.write(f"@\t{n}\t{repo}\t{sha}\tCC0-1.0\n")
        f.write("\n".join(lines) + "\n")
    print("## result", collections.Counter(o["kind"] for o in done), len(todo) - len(done), "lost,", os.path.getsize(sys.argv[1]), "bytes", flush=True)


main()
