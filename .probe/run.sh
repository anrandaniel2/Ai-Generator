set -x
python3 .probe/probe.py
sudo apt-get update -qq >/dev/null; sudo apt-get install -y -qq mesa-vulkan-drivers libasound2t64 libudev1 vulkan-tools ffmpeg >/dev/null
curl -sL https://github.com/rustudio-org/rustudio/releases/download/v0.11.4/rustudio-linux-x86_64.tar.gz | tar xz -C /tmp; ls /tmp /tmp/rustudio*; B=$(find /tmp -name rustudio -type f | head -1)
vulkaninfo --summary | tail -15
time $B --install-studio-content | tail -5
cd .probe; python3 place.py
time timeout 400 $B probe.rbxlx --headless --play-only --window 1280x720 --fixed-dt 30hz --from-play --shots 4,20,21 --screenshot shot.png --log out.txt --seconds 22; ls -la; cat out.txt
