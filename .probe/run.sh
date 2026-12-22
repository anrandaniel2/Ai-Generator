python3 .probe/probe2.py
curl -sL https://github.com/rustudio-org/rustudio/releases/download/v0.11.4/rustudio-linux-x86_64.tar.gz | tar xz -C /tmp; B=/tmp/rustudio-linux-x86_64/rustudio
$B --install-studio-content | tail -2
cd ~/.local/share/rustudio/studio; ls content/sounds | tr '\n' ' '; ls content/textures/particles content/sky; ls ExtraContent; ls
