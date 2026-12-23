#!/bin/bash
# Uses the app on a running emulator: opens the demo, plays it, looks at every
# screen, and exports a short film. Pictures and logs go to emu/.
#   ci-emulator.sh APK
app=io.github.anrandaniel2.robloxcreator
mkdir -p emu; exec > >(tee emu.txt) 2>&1
n=0
shot() { n=$((n + 1)); adb exec-out screencap -p > "emu/$(printf %02d $n)-$1.png"; echo "shot $n $1"; }
ui() { adb shell uiautomator dump /sdcard/ui.xml >/dev/null 2>&1 && adb shell cat /sdcard/ui.xml; }
# where TEXT: the middle of what shows or is described by TEXT
where() { ui | python3 -c '
import re, sys
want = sys.argv[1]
nodes = re.findall(r"<node [^>]*>", sys.stdin.read())
for exact in (True, False):
    for n in nodes:
        for k in ("text", "content-desc"):
            v = re.search(k + "=\"([^\"]*)\"", n).group(1)
            if v and (v == want if exact else want in v):
                a, b, c, d = map(int, re.search(r"bounds=\"\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]", n).groups())
                print((a + c) // 2, (b + d) // 2); sys.exit()
' "$1"; }
tap() { for _ in 1 2 3 4 5 6 7 8; do at=$(where "$1"); [ -n "$at" ] && { adb shell input tap $at; echo "tap $1"; sleep "${2:-2}"; return 0; }; sleep 2; done; echo "NOT FOUND: $1"; ui | grep -o 'text="[^"]\+"' | head -40; shot "missing"; return 1; }
gone() { for _ in $(seq "$2"); do [ -z "$(where "$1")" ] && return 0; sleep 3; done; echo "STILL THERE: $1"; }
alive() { adb shell pidof $app >/dev/null && echo "alive after $1" || { echo "CRASHED at $1"; adb logcat -d -b crash | tail -60; }; }

adb logcat -c
adb install -r "$1" || exit 1
adb shell am start -W -n $app/.MainActivity
sleep 12; shot start; alive start
gone "Downloading Roblox" 200; sleep 5; shot home; alive setup
tap "The Empty Seat" 4; shot film; alive film
tap "Play the film" 5; gone "Building the set" 60; sleep 10; shot playing
sleep 15; shot playing2; alive playing
tap "Pause" 2
tap "2. The empty seat" 8; shot scene2; tap "crane down, Leo" 2 || tap "static" 2; shot shot-sheet; adb shell input keyevent 4; sleep 2
tap "Cast" 3; shot cast; tap "Leo" 12; gone "Dressing" 30; sleep 8; shot character; alive character; adb shell input keyevent 4; sleep 2
tap "Animations" 3; shot animations; tap "dancing" 2; tap "Air Dance" 15; gone "Loading the animation" 30; sleep 6; shot preview; alive preview; adb shell input keyevent 4; sleep 2
tap "Story" 2; shot story
tap "Settings" 2; shot settings
adb shell am force-stop $app; sleep 2

# A three second film, exported for real.
python3 - > short.json <<'P'
import json
d = json.load(open("library/demo.json"))
leo = [c for c in d["characters"] if c["id"] == "leo"]
json.dump(dict(title="Short", story="", characters=leo, scenes=[dict(
    id="one", title="One", environment="studio", duration=3, mood="neutral",
    cast=[dict(character="leo", at="center")],
    animations=[dict(character="leo", animation_id=507771019, start=0, duration=3)],
    cameras=[dict(start=0, duration=3, kind="push_in", subject="leo", size="full", angle=20)],
    dialogue=[dict(character="leo", start=.5, duration=2, text="It works.")],
    sounds=[dict(sound="chime", start=.2, duration=0, volume=.6)])]), open("/dev/stdout", "w"))
P
adb push short.json /data/local/tmp/short.json
adb shell "run-as $app sh -c 'mkdir -p files/projects/short; cat /data/local/tmp/short.json > files/projects/short/project.json'"
adb shell am start -W -n $app/.MainActivity; sleep 20
gone "Downloading Roblox" 30
tap "Short" 4; shot short
tap "Export" 3; tap "720p" 2; tap "480p" 2; tap "Make the video" 10; shot exporting
gone "Keep Roblox Creator open" 200; sleep 3; shot exported; alive export
adb exec-out run-as $app cat cache/exports/film.mp4 > emu/film.mp4
ffprobe -v error -show_entries stream=codec_name,width,height,nb_frames,duration,sample_rate -of compact emu/film.mp4
ffmpeg -v error -y -ss 1.5 -i emu/film.mp4 -frames:v 1 emu/99-exported-frame.png
echo "--- log"
adb logcat -d | grep -iE "robloxcreator|rustudio|reel|wgpu|panick|FATAL|AndroidRuntime|DEBUG  *:" | grep -v "legacy textures" | tail -90 | cut -c1-260
