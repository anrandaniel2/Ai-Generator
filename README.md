# Roblox Creator

Write a story on an Android phone or tablet and get a Roblox machinima: real avatars, real Roblox animations, sets, camera work, dialogue and sound, filmed in a Roblox-compatible engine. An NVIDIA NIM model directs it by calling tools, and every choice it makes can be changed by hand: on a timeline, or by taking hold of things in the *Rustudio* tab, which shows the film in the engine while it is being made.

Nothing is generated as video. The film is a Roblox place that runs, so it can also be saved as an `.rbxl` and opened in Rustudio or Roblox Studio.

## How it fits together

| Part | What it does |
|---|---|
| `android/` | The app: Kotlin and Jetpack Compose. Conversation, live view, film timeline, cast, animation library, settings, MP4 export with the device's codecs. It only draws and passes on touches; what happens is decided in Rust. |
| `rust/android` | The app's native library. One JSON call (`App::call`) for projects, library, director and engine, plus the picture. |
| `rust/director` | The film itself, without an engine: project format, animation library, sets, path finding, checks, the compiler from story to place, the agent, its helpers and tools, the live view's camera, picking and edits (`view.rs`), the MCP server. |
| `rust/stage` | Runs a film in Rustudio, for preview and export. Also the `reel` command line tool. |
| `third_party/rustudio` | [Rustudio](https://github.com/rustudio-org/rustudio), unmodified, as a submodule. It provides place files, avatars, R6 and R15 rigs, Luau, animation playback, lighting, particles, sound, sign-in and rendering. |
| `library/library.json` | 530 real Roblox animations with their IDs, creators, lengths and rigs. Details only; the keyframes come from Roblox when a film plays. |
| `library/demo.json` | *The Empty Seat*, the five-scene demo. It is in the app at the first start. |

## Animations

The library was collected by `rust/director/examples/harvest.rs` using signed-out requests to Roblox. It holds Roblox's default character animations, the animation packs, emotes, and Creator Store listings.

- 279 can be played by anyone. Their keyframes were read to get length, priority, looping, easing, joints, root motion and rig.
- 251, all from the Creator Store, are only given to accounts that may use them. The app keeps their details and offers Roblox's own Quick Sign-in. It doesn't work around Roblox's permissions, and a sign-in may still not unlock a given animation.
- *Search Roblox* in the app finds more, and animations in `.rbxm`, `.rbxmx`, `.rbxl` and `.rbxlx` files can be imported.

## The director

The model gets the story and a set of tools: search animations, look at sets, cast and dress characters, stage moves, put animations, lines, shots, sounds and effects on the timeline, look at rendered frames, and run Luau in the film. Each call is checked. An animation has to exist and fit the character's rig, two full-body animations can't overlap on one character, a walk has to end within its scene, and a character has to be in the scene. Mistakes go back to the model as text to correct.

The model also chooses the picture: aspect ratio, resolution and frame rate (`set_format`), which can be overruled in the Film tab.

For work that splits up, it can hand parts to helpers (`delegate`). They run side by side with the same checks and permissions, can't hand work on themselves, and can each be stopped. Their number and model are settings.

NVIDIA NIM and OpenRouter are built in, and any service with an OpenAI-style address can be added.

Each group of tools can be allowed, asked about, or refused in the settings. Running Luau asks by default.

The same tools are available over MCP:

    reel mcp project.json

Rustudio has its own MCP server for a place open in its editor. If its address and token are entered in the settings, the director can use those tools too.

## The Rustudio tab

The open film runs in Rustudio's engine while the director works, and each change goes into it without a restart where that is possible. Drag to look around, pinch to come closer, use the stick to walk. Tap a character or an object to move it, turn it, scale it, paint it or remove it. A hand edit and the director's work at the same moment are merged; the hand wins.

## Signing in

*Sign in with the Roblox app* asks Roblox for a Quick Log In code and opens the Roblox app at the page that confirms it. The link used (`roblox://navigation/crossdevice`) isn't documented by Roblox, so the code is also shown, to be typed under More, Settings, Quick Log In.

## Building

    git submodule update --init
    tools/build-native.sh            # needs Rust 1.95+, NDK 27
    cd android && gradle assembleDebug   # needs Gradle 9.7, JDK 17, SDK 37

CI does the same and uploads `roblox-creator-apk`. The first start of the app downloads about 60 MB of Roblox's default content from Roblox, as Rustudio does.

On Linux, with a Vulkan driver and ffmpeg:

    cd rust && cargo build --release -p reel-stage
    target/release/reel check  ../library/demo.json
    target/release/reel render ../library/demo.json film.mp4
    NVIDIA_API_KEY=... target/release/reel direct story.txt project.json

## Licence and credits

Roblox Creator is licensed under the GNU General Public License, version 3 only: see `LICENSE`. It links Rustudio, which is under the same licence, © its contributors. Rustudio's own credits are in `third_party/rustudio/CREDITS.md`; parts of it derive from r-engine (GPL-2.0-or-later, © its authors). The versions of third-party crates Rustudio patches are used from its `vendor/` folder.

The app's look, and the components in `android/app/src/main/java/io/github/anrandaniel2/robloxcreator/aether/`, come from [Aether](https://github.com/aether-aiagent/aether), Copyright (c) 2026 Sanuu7, under the MIT License. They were changed for this app; the notice, and the licences of the font and icons that came with them, are in `third_party/aether/`.

If you pass the app on, pass on its source too, including the submodule at the commit used.

Roblox's animations, avatar items, music and default content belong to Roblox and their creators. None are in this repository; they are downloaded from Roblox at run time. Sound effects are synthesised by `rust/director/src/sfx.rs`.

Roblox Creator isn't made or endorsed by Roblox or NVIDIA.
