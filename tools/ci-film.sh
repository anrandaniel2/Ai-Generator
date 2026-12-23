#!/bin/bash
# Builds the engine host, tests it, and films the demo.
set -e
(cd rust && cargo test --release -p reel-stage -p reel-android 2>&1 && cargo build --release -p reel-stage 2>&1)
reel=$PWD/rust/target/release/reel
mkdir -p film
$reel check library/demo.json
export RUSTUDIO_AUTO_QUALITY_LEVEL=10
$reel live library/demo.json film --size 640x360
$reel shots library/demo.json film ${SHOTS:-1,3,5,9,11.5,17,20.5,25,28,33,38,43,46,48,49.5,51,55,61,66,72,75,80,84,88,94,98,102} --size 640x360
python3 tools/ci-tools.py $reel film
if [ -n "$EFFECTS" ] || git log -1 --format=%B | grep -q '\[effects\]'; then
  $reel vfx film/fx || true
  python3 -m pip install -q --break-system-packages pillow || true
  python3 tools/sheet.py film/effects film/fx/fx-*.png || true
  rm -rf film/fx
fi
$reel render film/tools.json film/tools.mp4 --size 640x360 --fps 15 || true
