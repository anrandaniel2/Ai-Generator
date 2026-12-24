#!/bin/bash
# Uses the app on a running emulator: opens a test film, plays it, looks at
# every screen, and exports a short film. Pictures and logs go to emu/. The
# release build is put over it at the end, and must start with the same films.
#   ci-emulator.sh DEBUG_APK RELEASE_APK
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
adb shell pm grant $app android.permission.POST_NOTIFICATIONS
adb push tools/test-film.json /data/local/tmp/film.json
adb shell "run-as $app sh -c 'mkdir -p files/projects/test-film; cat /data/local/tmp/film.json > files/projects/test-film/project.json'"
adb shell input keyevent 3; sleep 2; adb shell input swipe 500 1700 500 500 300; sleep 3; shot launcher; adb shell input keyevent 3
adb shell am start -W -n $app/.MainActivity
sleep 12; shot start; alive start
gone "Downloading Roblox" 200; sleep 5; shot home; alive setup
tap "Something in the forest" 2; shot starter
tap "Open the sidebar" 2; shot sidebar
tap "Test film" 4; shot story; alive story
tap "Rustudio" 4; gone "Setting up the film" 40; sleep 25; shot live; alive live
size=$(adb shell wm size | grep -o '[0-9]*x[0-9]*' | tail -1); w=${size%x*}; h=${size#*x}
adb shell input swipe $((w * 7 / 10)) $((h / 2)) $((w * 4 / 10)) $((h / 2)) 600; sleep 4; shot live-turned
# The editor: what is in the scene, one thing of it, an effect before it is imported, textures and a new part.
tap "Explorer" 3; shot live-explorer; tap "Leo" 5; shot live-chosen
tap "Properties" 3; shot live-properties
tap "Toolbox" 3; shot live-toolbox; tap "Effects" 4; shot live-effects
tap "Search fire" 2; adb shell input text explosion; sleep 1; adb shell input keyevent 4; sleep 2; shot live-search; tap "Explosion" 1; gone "Loading Explosion" 20; sleep 1; for i in 1 2 3; do shot vfx-preview; done; alive vfx-preview
sleep 8; shot vfx-preview-later; tap "Place" 6; gone "Importing" 20; sleep 4; shot vfx-placed; alive vfx-placed
tap "Textures" 12; shot live-textures; alive textures
tap "Part" 2; tap "Block" 5; shot live-part; tap "Properties" 3; shot live-part-properties
tap "Textures" 6 || { tap "Toolbox" 2; tap "Textures" 6; }; tap "Plywood" 2; tap "Put on Part" 15; shot live-textured; tap "Undo" 3
tap "Model" 2; shot live-model; tap "Scene" 2; shot live-scene; tap "Hour" 2; shot live-hour; adb shell input keyevent 4; sleep 1
tap "View" 2; shot live-view; tap "Output" 2; shot live-output; tap "Home" 1; alive live-edit
tap "Film" 5; shot film; alive film
tap "Play the film" 5; gone "Building the set" 60; sleep 10; shot playing
sleep 15; shot playing2; alive playing
tap "Pause" 2
tap "2. The classroom" 8; shot scene2; tap "crowd laugh" 3 && { shot sound-sheet; tap "Change" 4; shot sound-search; adb shell input keyevent 4; sleep 2; }; tap "static, door" 2; shot shot-sheet; adb shell input keyevent 4; sleep 2
tap "More" 2; shot more; tap "Cast" 3; shot cast; tap "Leo" 12; gone "Dressing" 30; sleep 8; shot character; alive character; adb shell input keyevent 4; sleep 2
tap "More" 2; tap "Animations" 3; shot animations; tap "dancing" 2; tap "Air Dance" 15; gone "Loading the animation" 30; sleep 6; shot preview; alive preview; adb shell input keyevent 4; sleep 2
adb shell input keyevent 4; sleep 2
tap "Open the sidebar" 2; tap "Settings" 3; shot settings
for part in "Model and provider" Helpers Permissions "Web search" "This phone" "Roblox account" "In the background" Appearance; do [ "$part" = "In the background" ] && { adb shell input swipe 500 1600 500 600 400; sleep 1; }; tap "$part" 3; shot "settings-${part// /-}"; adb shell input keyevent 4; sleep 2; done
alive settings
# Shizuku itself, started as a computer would, and allowed by hand.
curl -sSLo shizuku.apk https://github.com/RikkaApps/Shizuku/releases/download/v13.6.0/shizuku-v13.6.0.r1086.2650830c-release.apk && adb install -r shizuku.apk && {
  adb shell am start -W -n moe.shizuku.privileged.api/moe.shizuku.manager.MainActivity >/dev/null; sleep 5
  lib=$(adb shell pm path moe.shizuku.privileged.api | sed 's/package://; s,/base.apk,,' | tr -d '\r')/lib/x86_64/libshizuku.so
  adb shell "$lib" | tail -3; sleep 3
  adb shell am start -W -n $app/.MainActivity; sleep 4; tap "This phone" 3; shot shizuku; tap "Allow in Shizuku" 3; shot shizuku-asks; tap "Allow all the time" 4; shot shizuku-connected; alive shizuku
  adb shell input keyevent 4; sleep 2
}

# The same on a tablet.
adb shell wm size 2560x1600; adb shell wm density 280; sleep 8; shot tablet-settings; alive tablet
adb shell input keyevent 4; sleep 2; shot tablet-story
tap "Rustudio" 4; gone "Setting up the film" 40; sleep 25; shot tablet-live; tap "Leo" 6; shot tablet-live-chosen; alive tablet-live
tap "Whole window" 6; shot tablet-whole; tap "Toolbox" 4; tap "Effects" 4; shot tablet-toolbox; tap "Blue flames" 4; shot tablet-vfx; tap "Back to the scene" 6
tap "Textures" 10; shot tablet-textures; tap "View" 1; tap "Output" 3; shot tablet-output; alive tablet-editor; tap "Beside the story" 4
tap "Film" 8; shot tablet-film
adb shell wm size reset; adb shell wm density reset; sleep 4
adb shell am force-stop $app; sleep 2

# A three second film, exported for real.
python3 - > short.json <<'P'
import json
d = json.load(open("tools/test-film.json"))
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
tap "Open the sidebar" 2; tap "Short" 4; shot short
tap "More" 2; tap "Export" 3; tap "1920" 2; shot sizes; tap "× 480" 2; tap "Make the video" 10; shot exporting
gone "Long films take a while" 200; sleep 3; shot exported; alive export
adb exec-out run-as $app cat cache/exports/film.mp4 > emu/film.mp4
ffprobe -v error -show_entries stream=codec_name,width,height,nb_frames,duration,sample_rate -of compact emu/film.mp4
ffmpeg -v error -y -ss 1.5 -i emu/film.mp4 -frames:v 1 emu/99-exported-frame.png

# A film directed by a model that always says the same, first on a phone and
# then on a tablet in the light theme.
python3 tools/stand-in-model.py 8099 6 > stand-in.txt 2>&1 &
adb reverse tcp:8099 tcp:8099
direct() {
  adb shell am force-stop $app; sleep 2
  printf '{"provider":"stand-in","model":"stand-in/one","providers":[{"id":"stand-in","name":"Stand-in","url":"http://127.0.0.1:8099/v1"}],"look":{"theme":"%s","palette":"%s","wavy":true}}' $1 $2 > s.json
  adb push s.json /data/local/tmp/s.json; adb shell "run-as $app sh -c 'cat /data/local/tmp/s.json > files/settings.json'"
  adb shell am start -W -n $app/.MainActivity; sleep 20
  tap "Something in the forest" 2; tap "Make the film" 1
}
direct black BLUE
for i in 1 2 3; do shot directing; sleep 4; done
tap "Rustudio" 1; for i in 1 2 3 4 5; do shot directing-live; sleep 4; done
tap "Story" 1; shot directing-story
# It goes on without its window, and asks in a notification.
adb shell input keyevent 3; sleep 4; adb shell cmd statusbar expand-notifications; sleep 3; shot background
adb shell dumpsys activity services $app | grep -E "ServiceRecord|isForeground|types="
for i in $(seq 60); do [ -n "$(where "The director asks")" ] && break; sleep 3; done; shot background-asks
[ -n "$(where "Allow")" ] || tap "The director asks" 1; tap "Allow" 4; shot background-answered
for i in $(seq 30); do [ -n "$(where "is ready to watch")" ] && break; sleep 3; done; shot background-done
adb shell cmd statusbar collapse; adb shell am start -W -n $app/.MainActivity; sleep 5
for i in 1 2; do shot directing-end; sleep 5; done; alive directing
tap "one" 4; shot models; adb shell input keyevent 4; sleep 2

adb shell wm size 2560x1600; adb shell wm density 280; sleep 6
direct light ROSE
tap "Rustudio" 1; for i in $(seq 45); do [ $((i % 5)) = 1 ] && shot tablet-directing; [ -n "$(where "Allow")" ] && break; sleep 3; done; shot tablet-approval
tap "Allow" 3; for i in 1 2 3; do shot tablet-end; sleep 7; done; alive tablet-directing
tap "Film" 12; shot tablet-upright; alive upright
adb shell wm size reset; adb shell wm density reset; sleep 5
cat stand-in.txt

# With animations on, which the runner turns off: is anything moving?
for k in window_animation transition_animation animator_duration; do adb shell settings put global ${k}_scale 1; done
adb shell am force-stop $app; sleep 1; adb shell am start -W -n $app/.MainActivity; sleep 20
at=$(where "Open the sidebar"); (sleep 2; adb shell input tap $at; sleep 3; adb shell input keyevent 4) &
adb shell screenrecord --time-limit 8 /sdcard/m.mp4; adb exec-out cat /sdcard/m.mp4 > emu/moving.mp4

# What people get: the release build, over the other one.
adb install -r "$2" && { adb shell am start -W -n $app/.MainActivity; sleep 25; shot release; alive release; tap "Open the sidebar" 2; tap "Test film" 4; tap "Rustudio" 4; gone "Setting up the film" 40; for i in 1 2 3; do sleep 20; shot release-live; done; alive release-live; adb shell run-as $app true 2>&1 | head -1; }
echo "--- log"
adb logcat -d | grep -iE "rustudio|reel|panick|FATAL|AndroidRuntime|DEBUG  *:" | grep -vE "legacy textures|WindowManager|ImeTracker|ziparchive|Downlevel" | tail -40 | cut -c1-260
