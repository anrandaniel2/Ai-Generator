// From Aether (https://github.com/aether-aiagent/aether), Copyright (c) 2026 Sanuu7, MIT License: see third_party/aether.
// Changed for Roblox Creator: package, resources, and what tied it to Aether's own data.
package io.github.anrandaniel2.robloxcreator.aether

enum class ThemePalette {
    BLUE, OCEAN, INDIGO, LAVENDER, ORCHID, ROSE, CORAL, AMBER, LIME, FOREST, TEAL, SLATE, STUDIO;

    companion object {
        fun fromStored(value: String?): ThemePalette = entries.firstOrNull { it.name == value } ?: BLUE
    }
}
