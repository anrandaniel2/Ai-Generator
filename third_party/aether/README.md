# Aether

The app's look, and the components in
`android/app/src/main/java/io/github/anrandaniel2/robloxcreator/aether`, come from
[Aether](https://github.com/aether-aiagent/aether) at commit
`6f3d555285d3a64557ae51185fa0c31ae6d242fd`, Copyright (c) 2026 Sanuu7, under the MIT
License in this folder. They were changed: the package, the resources, and whatever tied
them to Aether's own data. `Support.kt` stands in for the parts that aren't here.
`rust/director/src/agent.rs` was written for this project; its helpers and plan follow the
idea of Aether's subagents and task list, not its code.

`rust/director/src/web.rs` (web search and reading pages) and the sorting of shell commands by
risk in `rust/director/src/phone.rs` were rewritten in Rust after Aether's Kotlin, and
`Phone.kt` and `PhoneService.kt` connect to Shizuku the way Aether does.

The fonts in `android/app/src/main/res/font` came with Aether. Google Sans Flex and Noto
Sans Mono are by Google and licensed under the SIL Open Font License 1.1.

The `ic_chat_*` drawables came with it too. They are from Lucide, ISC License: `lucide.txt`.
