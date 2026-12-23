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
| `library/sounds.tsv` | 12,665 songs, ambient recordings and sound effects in the public domain: where each is, its length, loudness and what it is about. A film downloads the ones it uses. Collected by `tools/harvest-sounds.py`. |
| `library/vfx.json` | 84 particle effects: fire, smoke, explosions, auras, hits, magic, weather, feelings. Settings only; `tools/make-vfx.py` writes it. |

## Animations

The library was collected by `rust/director/examples/harvest.rs` using signed-out requests to Roblox. It holds Roblox's default character animations, the animation packs, emotes, and Creator Store listings.

- 279 can be played by anyone. Their keyframes were read to get length, priority, looping, easing, joints, root motion and rig.
- 251, all from the Creator Store, are only given to accounts that may use them. The app keeps their details and offers Roblox's own Quick Sign-in. It doesn't work around Roblox's permissions, and a sign-in may still not unlock a given animation.
- *Search Roblox* in the app finds more, and animations in `.rbxm`, `.rbxmx`, `.rbxl` and `.rbxlx` files can be imported.

## The director

The model gets the story and a set of tools: search animations, look at sets, cast and dress characters, stage moves, put animations, lines, shots, sounds and effects on the timeline, look at rendered frames, and run Luau in the film. Its instructions (`BRIEF` and `CRAFT` in `agent.rs`) say when to use which, and only name tools it really has.

- **Seeing**: `capture_preview` answers with a storyboard, one frame for each shot of a scene, or with any moments asked for. `preview_animation` shows an animation in six steps.
- **Looks**: `search_catalog` looks through Roblox's avatar catalogue, paid items and bundles too (nothing is bought; Roblox gives most of them only to a signed-in account). `dress_character` puts items and self-made things such as capes, wings and swords on somebody, `shape_character` changes their size, single limbs, colours, materials, transparency and glow. `preview_character` shows them from all sides, also with changes that aren't kept.
- **Objects**: `build_object` adds ready-made things or builds them from parts, `edit_object` moves, scales, stretches and leans them, and a character can hold or wear them. `preview_object` shows one from four sides, a Creator Store model also before it is imported.
- **Movement**: `animate` puts keyframes on an object, one part of it, a model, a part of the set, a whole character or the light.
- **Light and sky**: `set_light` has some forty settings of Roblox's Lighting, atmosphere, clouds and picture effects. `search_skies` and `import_sky` turn a [Poly Haven](https://polyhaven.com) panorama into a skybox.
- **Maps**: `create_map` makes a set of the model's own, outdoors or a room, out of ground, walls, over 40 kinds of ready-made scenery and its own parts, with named marks to act on. `preview_map` shows it from above and from its marks; `extend_map` changes it.
- **Textures**: `search_textures` and `import_texture` bring photographed surfaces from [Poly Haven](https://polyhaven.com) into the film, for the maps and anything else made of parts.
- **Effects**: `search_vfx` looks through the library, `find_vfx_online` through the Creator Store. `preview_vfx` shows several moments of an effect before `import_vfx` brings it into the film.
- **Animating**: `create_animation` makes a new animation out of keyframes with joint angles, for what the library doesn't have. It becomes a Roblox `KeyframeSequence`, is kept in the library under *Custom*, and is saved with the place.
- **Voices**: with an NVIDIA API key, lines are spoken by [Magpie TTS](https://build.nvidia.com/nvidia/magpie-tts-multilingual). The director casts a voice for each character and a tone for each line; both can be heard and changed under *Cast* and on the timeline.
- **Sounds**: `search_sounds` looks through the catalogue by mood, instrument or what makes the sound.
- **The web**: `web_search` and `web_fetch`. Without a key it asks free search engines; Brave, Tavily, Serper and Exa can be used with one.
- **The phone**: `shell` runs a command through [Shizuku](https://shizuku.rikka.app), if it is installed and allowed. Commands that only read run by themselves, others ask, and those that delete or change things for good ask every time.
Each call is checked. An animation has to exist and fit the character's rig, two full-body animations can't overlap on one character, a walk has to end within its scene, and a character has to be in the scene. Mistakes go back to the model as text to correct.

The model also chooses the picture: aspect ratio, resolution and frame rate (`set_format`), which can be overruled in the Film tab.

For work that splits up, it can hand parts to helpers (`delegate`). They run side by side with the same checks and permissions, can't hand work on themselves, and can each be stopped. Their number and model are settings.

NVIDIA NIM and OpenRouter are built in, and any service with an OpenAI-style address can be added.

Each group of tools can be allowed, asked about, or refused in the settings. Running Luau and commands on the phone ask by default.

Directing, exporting and signing in go on when the app is left or the screen is off. A notification shows how far it is, asks the director's questions, and can stop it.

The same tools are available over MCP:

    reel mcp project.json

Rustudio has its own MCP server for a place open in its editor. If its address and token are entered in the settings, the director can use those tools too.

## The Rustudio tab

The open film runs in Rustudio's engine while the director works, and each change goes into it without a restart where that is possible. Around the picture is an editor laid out like Rustudio's own:

- the **ribbon**: select, move, scale, rotate and transform with a grid and an angle to snap to; new parts, lights, scenery, characters; material and colour; the scene's place, hour and mood; new shots, lines, sounds and animations.
- the **Explorer**: everything in the scene as a tree, down to single parts.
- **Properties**: place, rotation, size, stretch, colour, material, transparency, light, collision, timing, who holds it. With nothing selected: the scene's hour, mood, sky, fog, clouds and picture effects. A character's animations, walks and lines, and the scene's shots, open from here.
- the **Toolbox**: scenery, effects, textures and models. An effect plays in the picture by itself first, and is imported only when that is asked for.
- the **Output**: what the director does.

Drag to look around, pinch to come closer, use the stick to walk. On a tablet the docks stand beside the picture and the editor can take the whole window; on a phone one dock at a time opens under it. A hand edit and the director's work at the same moment are merged; the hand wins.

## Signing in

*Sign in with the Roblox app* asks Roblox for a Quick Log In code and opens the Roblox app at the page that confirms it. The link used (`roblox://navigation/crossdevice`) isn't documented by Roblox, so the code is also shown, to be typed under More, Settings, Quick Log In. The app keeps the code it is waiting for in a file until it is confirmed or runs out, so a sign-in survives the app being closed meanwhile.

## Building

    git submodule update --init
    tools/build-native.sh            # needs Rust 1.95+, NDK 27
    cd android && gradle assembleRelease   # needs Gradle 9.7, JDK 17, SDK 37

CI does the same and uploads `roblox-creator-apk`. The release build is signed with `~/.android/debug.keystore` unless `RELEASE_KEYSTORE`, `RELEASE_KEYSTORE_PASSWORD`, `RELEASE_KEY_ALIAS` and `RELEASE_KEY_PASSWORD` say otherwise. The first start of the app downloads about 60 MB of Roblox's default content from Roblox, as Rustudio does.

On Linux, with a Vulkan driver and ffmpeg:

    cd rust && cargo build --release -p reel-stage
    target/release/reel check  ../tools/test-film.json
    target/release/reel render ../tools/test-film.json film.mp4
    NVIDIA_API_KEY=... target/release/reel direct story.txt project.json

## Licence and credits

Roblox Creator is licensed under the GNU General Public License, version 3 only: see `LICENSE`. It links Rustudio, which is under the same licence, © its contributors. Rustudio's own credits are in `third_party/rustudio/CREDITS.md`; parts of it derive from r-engine (GPL-2.0-or-later, © its authors). The versions of third-party crates Rustudio patches are used from its `vendor/` folder.

The app's look, and the components in `android/app/src/main/java/io/github/anrandaniel2/robloxcreator/aether/`, come from [Aether](https://github.com/aether-aiagent/aether), Copyright (c) 2026 Sanuu7, under the MIT License. They were changed for this app; the notice, and the licences of the font and icons that came with them, are in `third_party/aether/`.

If you pass the app on, pass on its source too, including the submodule at the commit used.

Roblox's animations, avatar items, music and default content belong to Roblox and their creators. None are in this repository; they are downloaded from Roblox at run time. Fourteen sound effects are synthesised by `rust/director/src/sfx.rs`.

The songs and sounds of `library/sounds.tsv` were given to the public domain (CC0 1.0) by their authors, whose names are in the file. Most are from [OpenGameArt](https://opengameart.org), through the copies at [zuujis-cc0](https://github.com/zuujis-cc0) and [open-game-sfx-index](https://github.com/Mcamento8/open-game-sfx-index), and from [FreePD](https://github.com/0lhi/FreePD). None are in this repository.

Textures and skies are by the artists of [Poly Haven](https://polyhaven.com), CC0. Ready-made effects are by [KanzeroG](https://github.com/KanzeroG/roblox-vfx-animation) and from [steal-a-template](https://github.com/imafreakandyalldontknowit67/steal-a-template), both MIT; the others use sprites by [Kenney](https://kenney.nl), CC0. See `third_party/vfx/`.

Web search, the sorting of commands by risk, and the connection to Shizuku follow Aether's. Shizuku's API is under the Apache License 2.0 (© RikkaApps).

Roblox Creator isn't made or endorsed by Roblox or NVIDIA.
