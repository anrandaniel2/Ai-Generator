// From Aether (https://github.com/aether-aiagent/aether), Copyright (c) 2026 Sanuu7, MIT License: see third_party/aether.
// Changed for Roblox Creator: package, resources, and what tied it to Aether's own data.
package io.github.anrandaniel2.robloxcreator.aether

import android.content.Context

/** Device-wide placement shared by every Code chat, independent of chat lifetime. */
internal class SubagentBubblePositionStore(
    context: Context,
    name: String = "subagent-bubble-position",
    private val default: SubagentBubblePosition = SubagentBubblePosition(),
) {
    private val preferences = context.applicationContext.getSharedPreferences(name, Context.MODE_PRIVATE)
    fun read() = SubagentBubblePosition(preferences.getFloat("x", default.x), preferences.getFloat("y", default.y)).normalized()
    fun save(position: SubagentBubblePosition) {
        val safe = position.normalized()
        preferences.edit().putFloat("x", safe.x).putFloat("y", safe.y).apply()
    }
}
