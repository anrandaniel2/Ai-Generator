package io.github.anrandaniel2.robloxcreator

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject
import io.github.anrandaniel2.robloxcreator.aether.TextButton

private val Skins = listOf(0xFFF5CDAA, 0xFFEAB892, 0xFFD1976B, 0xFFB4805A, 0xFFA06E4B, 0xFF7C5C46, 0xFF5A4030, 0xFFF2F3F3, 0xFFF5CD30)
private fun rgb(c: Long) = arr(listOf((c shr 16) and 255, (c shr 8) and 255, c and 255))

@Composable
fun Cast(s: Studio) {
    var open by remember { mutableStateOf<String?>(null) }
    var narrator by remember { mutableStateOf(false) }
    val people = s.project.list("characters")
    Box(Modifier.fillMaxSize()) {
        LazyColumn(contentPadding = PaddingValues(16.dp, 8.dp, 16.dp, 96.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            if (people.isEmpty()) item { Quiet("Nobody yet. The director casts the story, or add someone here.") }
            items(people, key = { it.text("id") }) { c ->
                val a = c.optJSONObject("avatar") ?: JSONObject()
                Surface(Modifier.fillMaxWidth().clickable { open = c.text("id") }, shape = RoundedCornerShape(20.dp), color = Ink.panel) {
                    Row(Modifier.padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
                        if (a.text("kind") == "outfit") Thumbnail(listOf(a.optLong("shirt"), a.optLong("face")).firstOrNull { it != 0L } ?: 0L, Modifier.size(48.dp))
                        else Tag("Roblox user")
                        Spacer(Modifier.width(14.dp))
                        Column(Modifier.weight(1f)) {
                            Heading(c.text("name"))
                            val inScenes = s.scenes.withIndex().filter { (_, sc) -> sc.list("cast").any { it.text("character") == c.text("id") } }.map { it.index + 1 }
                            Quiet(c.text("rig") + (c.text("voice").ifEmpty { null }?.let { ", spoken by ${it.substringAfter('.')}" } ?: "") + if (inScenes.isEmpty()) ", in no scene" else ", in scene ${inScenes.joinToString()}")
                        }
                    }
                }
            }
            if (s.project != null) item {
                Surface(Modifier.fillMaxWidth().clickable { narrator = true }, shape = RoundedCornerShape(20.dp), color = Ink.panel) {
                    Column(Modifier.padding(14.dp)) {
                        Heading("Narrator")
                        Quiet(s.project?.text("narrator")?.ifEmpty { null }?.let { "Spoken by ${it.substringAfter('.')}" } ?: "Shown as text, without a voice")
                    }
                }
            }
        }
        ExtendedFloatingActionButton({
            val taken = people.map { it.text("id") }
            val id = (1..999).map { "person$it" }.first { it !in taken }
            s.edit { it.array("characters").put(obj("id" to id, "name" to "New person", "rig" to "R15", "scale" to 1, "avatar" to obj("kind" to "outfit"))) }
            open = id
        }, Modifier.align(Alignment.BottomEnd).padding(16.dp)) {
            Icon(Icons.Default.Add, null)
            Spacer(Modifier.width(8.dp))
            Text("Character")
        }
    }
    if (narrator) Sheet({ narrator = false }) {
        Heading("Narrator")
        Quiet("Speaks the lines that belong to nobody in the scene.")
        VoicePicker(s, "narrator", "the narrator", s.project?.text("narrator") ?: "", 1f)
    }
    val index = people.indexOfFirst { it.text("id") == open }
    if (index >= 0) Person(s, index) { s.leaveFilm(); open = null }
}

@Composable
private fun Person(s: Studio, index: Int, onClose: () -> Unit) {
    val c = s.project.list("characters").getOrNull(index) ?: return
    val a = c.optJSONObject("avatar") ?: JSONObject()
    fun change(f: (JSONObject) -> Unit) = s.edit { f(it.list("characters")[index]) }
    fun wear(f: (JSONObject) -> Unit) = change { f(it.getJSONObject("avatar")) }
    val ready = s.phase in listOf("idle", "ready")
    val look = c.optJSONObject("look")
    LaunchedEffect(a.toString(), look?.toString(), c.text("rig"), ready) {
        // (stands in Roblox's own idle, as it would in a game)
        // (opening one makes the engine busy for a while: not again for that)
        if (ready && s.shown != "look ${c.text("rig")} $a $look") s.look(if (c.text("rig") == "R6") 180435571 else 507766388, c.text("rig"), a, look)
    }
    Sheet(onClose) {
        EngineView(s, 720, 720, Modifier.fillMaxWidth().aspectRatio(1.25f))
        var name by remember { mutableStateOf(c.text("name")) }
        OutlinedTextField(name, { name = it }, Modifier.fillMaxWidth().onFocusLost { if (name.isNotBlank() && name != c.text("name")) change { it.put("name", name.trim()) } }, label = { Text("Name") }, singleLine = true)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("Body", Modifier.width(60.dp))
            listOf("R15", "R6").forEach { r -> FilterChip(c.text("rig") == r, { change { it.put("rig", r) } }, { Text(r) }) }
        }
        var tall by remember { mutableFloatStateOf(if (c.has("scale")) c.number("scale") else 1f) }
        Text("Height ${(tall * 100).toInt()}%")
        Slider(tall, { tall = it }, valueRange = 0.4f..3f, onValueChangeFinished = { change { it.put("scale", (tall * 100).toInt() / 100.0) } })

        Heading("Voice")
        VoicePicker(s, c.text("id"), c.text("name"), c.text("voice"), if (c.has("pitch")) c.number("pitch") else 1f)

        // What the director put on them besides the avatar, and how it shaped them.
        if (look != null) {
            Heading("Look")
            fun drop(list: String, i: Int) = change { it.optJSONObject("look")?.optJSONArray(list)?.remove(i) }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                look.list("items").forEachIndexed { i, w -> InputChip(true, { drop("items", i) }, { Text(w.text("name").ifEmpty { w.text("slot").replace('_', ' ') }) }, trailingIcon = { Icon(Icons.Outlined.Close, "Take off", Modifier.size(18.dp)) }) }
                look.list("made").forEachIndexed { i, w -> InputChip(true, { drop("made", i) }, { Text(w.text("name").ifEmpty { w.text("id") }.replace('_', ' ')) }, trailingIcon = { Icon(Icons.Outlined.Close, "Take off", Modifier.size(18.dp)) }) }
                AssistChip({ change { it.remove("look") } }, { Text("Only the avatar") })
            }
        }

        Heading("Avatar")
        val user = a.text("kind") == "user"
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(!user, { if (user) change { it.put("avatar", obj("kind" to "outfit")) } }, { Text("Dressed here") })
            FilterChip(user, { if (!user) change { it.put("avatar", obj("kind" to "user", "user_id" to 1)) } }, { Text("A Roblox user's avatar") })
        }
        if (user) {
            var id by remember { mutableStateOf(a.optLong("user_id").toString()) }
            OutlinedTextField(id, { id = it.filter(Char::isDigit) }, Modifier.fillMaxWidth().onFocusLost { id.toLongOrNull()?.takeIf { it > 0 && it != a.optLong("user_id") }?.let { n -> wear { it.put("user_id", n) } } },
                label = { Text("User ID") }, singleLine = true, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number))
            Quiet("The number in the address of their Roblox profile. Items Roblox doesn't share without a sign-in may be missing.")
        } else {
            Text("Skin")
            Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(10.dp)) {
                Skins.forEach { k ->
                    val on = a.optJSONArray("skin")?.toString() == rgb(k).toString()
                    Box(Modifier.size(40.dp).clip(CircleShape).background(Color(k)).border(if (on) 3.dp else 0.dp, if (on) Ink.tally else Color.Transparent, CircleShape).clickable(onClickLabel = "Skin colour") { wear { it.put("skin", rgb(k)) } })
                }
            }
            val wardrobe = s.choices.list("wardrobe")
            for ((kind, label, many) in listOf(Triple("face", "Face", null), Triple("hair", "Hair", "hair"), Triple("shirt", "Shirt", null), Triple("pants", "Pants", null), Triple("hat", "Hat", "hats"))) {
                val worn = if (many != null) (0 until (a.optJSONArray(many)?.length() ?: 0)).map { a.getJSONArray(many).getLong(it) } else listOf(a.optLong(kind))
                fun put(id: Long) = wear { if (many != null) it.put(many, arr(if (id == 0L || id in worn) emptyList<Long>() else listOf(id))) else it.put(kind, if (id in worn) 0L else id) }
                Text(label)
                Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
                    wardrobe.filter { it.text("kind") == kind }.forEach { w ->
                        val on = w.optLong("id") in worn
                        Column(Modifier.width(76.dp).clip(RoundedCornerShape(10.dp)).background(if (on) MaterialTheme.colorScheme.primaryContainer else Color.Transparent).clickable { put(w.optLong("id")) }.padding(6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                            Thumbnail(w.optLong("id"), Modifier.size(64.dp))
                            Text(w.text("name"), fontSize = 11.sp, lineHeight = 13.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        }
                    }
                    var typing by remember { mutableStateOf(false) }
                    AssistChip({ typing = true }, { Text("By ID") })
                    if (typing) {
                        var id by remember { mutableStateOf("") }
                        AlertDialog({ typing = false }, title = { Text("$label from the catalog") },
                            text = { OutlinedTextField(id, { id = it.filter(Char::isDigit) }, label = { Text("Asset ID") }, singleLine = true, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number)) },
                            confirmButton = { TextButton({ typing = false; id.toLongOrNull()?.let(::put) }, enabled = id.isNotEmpty()) { Text("Wear it") } },
                            dismissButton = { TextButton({ typing = false }) { Text("Cancel") } })
                    }
                }
            }
        }
        val used = s.scenes.any { sc -> sc.list("cast").any { it.text("character") == c.text("id") } }
        TextButton({ onClose(); s.edit { it.array("characters").remove(index) } }, enabled = !used) { Text("Remove from the film") }
        if (used) Quiet("Take ${c.text("name")} out of the scenes first to remove them.")
    }
}
