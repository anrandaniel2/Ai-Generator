package io.github.anrandaniel2.robloxcreator

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import org.json.JSONObject
import io.github.anrandaniel2.robloxcreator.aether.Button
import io.github.anrandaniel2.robloxcreator.aether.TextButton

private val Titles = mapOf(
    "animations" to "Animation", "moves" to "Walk or turn", "cameras" to "Camera shot", "dialogue" to "Line",
    "sounds" to "Sound", "effects" to "Effect", "cast" to "Character",
)

private fun fresh(s: Studio, list: String, at: Float): JSONObject {
    val start = (at * 10).toInt() / 10.0
    val who = s.scene.list("cast").firstOrNull()?.text("character") ?: ""
    return when (list) {
        "animations" -> obj("character" to who, "animation_id" to 0L, "start" to start, "duration" to 0, "speed" to 1)
        "moves" -> obj("character" to who, "start" to start, "duration" to 0)
        "cameras" -> obj("start" to start, "duration" to 3, "kind" to "push_in", "subject" to who, "size" to "medium", "angle" to 20, "height" to 0, "fov" to 50)
        "dialogue" -> obj("character" to who, "start" to start, "duration" to 2, "text" to "")
        "sounds" -> obj("sound" to "chime", "start" to start, "duration" to 0, "volume" to 0.5, "looped" to false)
        "effects" -> obj("kind" to "dust", "start" to start, "duration" to 3, "strength" to 1)
        else -> obj("character" to (s.project.list("characters").map { it.text("id") }.firstOrNull { c -> s.scene.list("cast").none { it.text("character") == c } } ?: ""), "at" to "")
    }
}

/** Changes one thing on the timeline, or adds it when it has no index. */
@Composable
fun EventSheet(s: Studio, pick: Pick, at: Float, onClose: () -> Unit) {
    val scene = s.scene ?: return
    var draft by remember { mutableStateOf(pick.index?.let { scene.list(pick.list).getOrNull(it)?.copy() } ?: fresh(s, pick.list, at)) }
    fun set(key: String, v: Any?) {
        draft = draft.copy().apply { if (v == null) remove(key) else put(key, v) }
    }

    val cast = scene.list("cast").map { it.text("character") }.map { id -> id to (s.project.list("characters").firstOrNull { it.text("id") == id }?.text("name") ?: id) }
    val marks = s.choices.list("environments").firstOrNull { it.text("id") == scene.text("environment") }.list("marks").map { it.text("name") to it.text("name").replace('_', ' ') }
    val wide = Modifier.fillMaxWidth()

    @Composable
    fun choice(label: String, key: String, options: List<Pair<String, String>>, modifier: Modifier = wide) =
        Choice(label, draft.text(key), options, { set(key, it.ifEmpty { null }) }, modifier)

    @Composable
    fun RowScope.number(label: String, key: String, unit: String? = null) =
        NumberField(label, draft.number(key), { set(key, it.toString().toDouble()) }, Modifier.weight(1f), unit, live = true)

    Sheet(onClose) {
        Heading(Titles[pick.list] ?: "")
        when (pick.list) {
            "animations" -> {
                choice("Character", "character", cast)
                val rig = s.project.list("characters").firstOrNull { it.text("id") == draft.text("character") }?.text("rig")
                ClipPicker(s, rig, draft.optLong("animation_id")) { set("animation_id", it) }
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    number("Starts", "start", "s")
                    number("Length, 0 for once", "duration", "s")
                }
                val speed = if (draft.has("speed")) draft.number("speed") else 1f
                Text("Speed ${"%.2f".format(speed)}×")
                Slider(speed, { set("speed", (it * 20).toInt() / 20.0) }, valueRange = 0.25f..2.5f)
                Choice("Repeats", if (draft.isNull("loop")) "auto" else draft.optBoolean("loop").toString(), listOf("auto" to "As the animation says", "true" to "Yes", "false" to "No"), { set("loop", if (it == "auto") null else it == "true") }, wide)
                Choice("Body", draft.text("layer").ifEmpty { "full" }, listOf("full" to "Whole body", "upper" to "Upper body, over a walk or a seat"), { set("layer", it) }, wide)
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    NumberField("Blend in", if (draft.has("fade_in")) draft.number("fade_in") else 0.25f, { set("fade_in", it.toString().toDouble()) }, Modifier.weight(1f), "s", true)
                    NumberField("Blend out", if (draft.has("fade_out")) draft.number("fade_out") else 0.25f, { set("fade_out", it.toString().toDouble()) }, Modifier.weight(1f), "s", true)
                }
            }
            "moves" -> {
                choice("Character", "character", cast)
                Choice("Goes to", if (draft.has("to")) draft.text("to") else "", listOf("" to "Stays, only turns") + marks, { set("to", it.ifEmpty { null }) }, wide)
                Choice("Then faces", if (draft.has("facing")) draft.text("facing") else "", listOf("" to "As the place suggests") + cast.filter { it.first != draft.text("character") } + marks, { set("facing", it.ifEmpty { null }) }, wide)
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    number("Starts", "start", "s")
                    number("Takes, 0 for a normal pace", "duration", "s")
                }
            }
            "cameras" -> {
                choice("Movement", "kind", listOf("static", "push_in", "pull_out", "pan", "orbit", "follow", "crane_up", "crane_down", "track", "over_shoulder").map { it to it.replace('_', ' ') })
                choice("Looks at", "subject", cast + marks)
                Choice("Second person", draft.text("subject2"), listOf("" to "None") + cast + marks, { set("subject2", it.ifEmpty { null }) }, wide)
                choice("Size", "size", listOf("extreme_close", "close", "medium", "full", "wide", "establishing").map { it to it.replace('_', ' ') })
                Text("Angle ${draft.number("angle").toInt()}°")
                Slider(draft.number("angle"), { set("angle", it.toInt()) }, valueRange = -180f..180f)
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    number("Starts", "start", "s")
                    number("Height", "height", "studs")
                    number("Lens", "fov", "°")
                }
                Toggle("Handheld", draft.optBoolean("handheld"), { set("handheld", it) })
            }
            "dialogue" -> {
                Choice("Who", draft.text("character"), listOf("" to "Narration") + cast, { set("character", it) }, wide)
                OutlinedTextField(draft.text("text"), { set("text", it) }, wide, label = { Text("Text") })
                val who = s.project.list("characters").firstOrNull { it.text("id") == draft.text("character") }
                if ((if (who == null) s.project?.text("narrator") else who.text("voice")).orEmpty().isNotEmpty())
                    Choice("Tone", draft.text("tone"), listOf("" to "As it is") + s.choices.optJSONArray("tones").strings().map { it to it }, { set("tone", it.ifEmpty { null }) }, wide)
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    number("Starts", "start", "s")
                    number("Length", "duration", "s")
                }
            }
            "sounds" -> {
                SoundPicker(s, draft.text("sound")) { set("sound", it) }
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    number("Starts", "start", "s")
                    number("Length, 0 to its end", "duration", "s")
                }
                Text("Volume")
                Slider(draft.number("volume"), { set("volume", (it * 20).toInt() / 20.0) }, valueRange = 0f..1.5f)
                Toggle("Repeats", draft.optBoolean("looped"), { set("looped", it) })
            }
            "effects" -> {
                // The film's own effects stand beside the built-in ones.
                val own = s.project.list("vfx")
                Choice(
                    "Effect", if (draft.text("kind") == "vfx") "vfx:${draft.text("vfx")}" else draft.text("kind"),
                    own.map { "vfx:${it.text("id")}" to it.text("name") } + s.choices.optJSONArray("effects").strings().filter { it != "vfx" }.map { it to it },
                    { v ->
                        val vfx = v.removePrefix("vfx:").takeIf { it != v }
                        draft = draft.copy().put("kind", if (vfx != null) "vfx" else v).apply {
                            if (vfx == null) listOf("vfx", "on", "height", "scale", "every", "color").forEach(::remove)
                            else {
                                put("vfx", vfx)
                                if (own.firstOrNull { it.text("id") == vfx }?.optBoolean("burst") == true) put("duration", 0)
                            }
                        }
                    }, wide,
                )
                Choice("Where", if (draft.has("at")) draft.text("at") else "", listOf("" to "Middle of the set") + cast + marks, { set("at", it.ifEmpty { null }) }, wide)
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    number("Starts", "start", "s")
                    number("Length", "duration", "s")
                    number("Strength", "strength")
                }
            }
            "cast" -> {
                choice("Character", "character", s.project.list("characters").map { it.text("id") to it.text("name") })
                choice("Starts at", "at", marks)
            }
        }
        val whole = when (pick.list) {
            "animations" -> draft.optLong("animation_id") != 0L && draft.text("character").isNotEmpty()
            "dialogue" -> draft.text("text").isNotBlank()
            "cast" -> draft.text("character").isNotEmpty() && draft.text("at").isNotEmpty()
            else -> true
        }
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
            Button({
                s.editScene { sc -> sc.array(pick.list).let { if (pick.index == null) it.put(draft) else it.put(pick.index, draft) } }
                if (pick.list == "dialogue") s.speak(scene.text("id"))
                onClose()
            }, enabled = whole) { Text(if (pick.index == null) "Add" else "Save") }
            Spacer(Modifier.weight(1f))
            if (pick.index != null) TextButton({ s.editScene { it.array(pick.list).remove(pick.index) }; onClose() }) { Text("Remove") }
        }
    }
}

/** The chosen animation, and a search to change it. */
@Composable
private fun ClipPicker(s: Studio, rig: String?, id: Long, onPick: (Long) -> Unit) {
    var text by remember { mutableStateOf("") }
    var searching by remember { mutableStateOf(id == 0L) }
    var found by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var chosen by remember { mutableStateOf<JSONObject?>(null) }
    LaunchedEffect(id) {
        if (id != 0L) chosen = runCatching { (api("library.search", obj("query" to obj("text" to "$id", "limit" to 1))) as JSONObject).list("results").firstOrNull() }.getOrNull()
    }
    LaunchedEffect(text, rig, searching) {
        if (!searching) return@LaunchedEffect
        delay(200)
        found = runCatching { (api("library.search", obj("query" to obj("text" to text, "rig" to rig, "available" to true, "limit" to 8))) as JSONObject).list("results") }.getOrDefault(emptyList())
    }
    if (!searching) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(chosen?.text("name") ?: "$id")
                chosen?.let { Quiet("${it.text("creator").ifEmpty { it.text("source") }}, ${secs(it.optJSONObject("info")?.number("duration") ?: 0f)}, ID $id") }
            }
            TextButton({ searching = true }) { Text("Change") }
        }
        return
    }
    OutlinedTextField(text, { text = it }, Modifier.fillMaxWidth(), label = { Text("Search animations for ${rig ?: "any rig"}") }, leadingIcon = { Icon(Icons.Default.Search, null) }, singleLine = true)
    Column {
        if (found.isEmpty()) Quiet("Nothing found. The Animations tab can search Roblox itself.")
        found.forEach { e ->
            Row(Modifier.fillMaxWidth().clickable { onPick(e.optLong("id")); searching = false }.padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                Thumbnail(e.optLong("thumbnail_id"), Modifier.size(40.dp))
                Spacer(Modifier.width(12.dp))
                Column {
                    Text(e.text("name"))
                    Quiet("${e.optJSONArray("categories").strings().joinToString()}, ${secs(e.optJSONObject("info")?.number("duration") ?: 0f)}")
                }
            }
        }
    }
}
