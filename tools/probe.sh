#!/bin/bash
# Temporary: why the release build shows no picture. probe.sh DEBUG RELEASE
app=io.github.anrandaniel2.robloxcreator
source <(sed -n '/^n=0/,/^alive()/p' tools/ci-emulator.sh)
mkdir -p emu; exec > >(tee emu.txt) 2>&1
adb root; sleep 4; adb wait-for-device
anim() { for k in window_animation transition_animation animator_duration; do adb shell settings put global ${k}_scale $1; done; }
go() { # name
  adb shell am force-stop $app; sleep 1; adb logcat -c
  adb shell am start -W -n $app/.MainActivity >/dev/null; sleep 15; gone "Downloading Roblox" 200; sleep 5
  tap "Open the sidebar" 2; tap "Test film" 4; tap "Rustudio" 3
  for i in 1 2 3 4; do sleep 12; shot $1; done
  p=$(adb shell pidof $app); echo "=== $1 pid $p"
  adb shell top -b -n 1 -H -p $p | head -20
  adb shell debuggerd -b $p > emu/$1-stacks.txt 2>&1
  adb logcat -d --pid=$p | cut -c1-250 > emu/$1-log.txt; tail -25 emu/$1-log.txt
}
adb install -r $1
adb push tools/test-film.json /data/local/tmp/film.json
adb shell "run-as $app sh -c 'mkdir -p files/projects/test-film; cat /data/local/tmp/film.json > files/projects/test-film/project.json'"
anim 0; go debug-still
anim 1; go debug-moving
adb install -r $2
anim 1; go release-moving
anim 0; go release-still
