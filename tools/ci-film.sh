#!/bin/bash
# Builds the engine host, tests it, and films the test film.
set -e
(cd rust && cargo test --release -p reel-stage -p reel-android 2>&1 && cargo build --release -p reel-stage 2>&1)
reel=$PWD/rust/target/release/reel
mkdir -p film
$reel check tools/test-film.json
export RUSTUDIO_AUTO_QUALITY_LEVEL=10
$reel live tools/test-film.json film --size 640x360
$reel shots tools/test-film.json film ${SHOTS:-1,3,5,9,11,15,18,21} --size 640x360
python3 tools/ci-tools.py $reel film | tee film/tools.txt
if [ -n "$EFFECTS" ] || git log -1 --format=%B | grep -q '\[effects\]'; then
  $reel vfx film/fx || true
  python3 -m pip install -q --break-system-packages pillow || true
  python3 tools/sheet.py film/effects film/fx/fx-*.png || true
  rm -rf film/fx
fi
$reel render film/tools.json film/tools.mp4 --size 640x360 --fps 15 || true
