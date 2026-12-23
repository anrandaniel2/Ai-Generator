package io.github.anrandaniel2.robloxcreator

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import org.json.JSONObject
import io.github.anrandaniel2.robloxcreator.aether.Button
import io.github.anrandaniel2.robloxcreator.aether.OutlinedButton
import io.github.anrandaniel2.robloxcreator.aether.TextButton
import io.github.anrandaniel2.robloxcreator.aether.IconButton
import io.github.anrandaniel2.robloxcreator.aether.Switch

@Composable
fun Animations(s: Studio) {
    var text by remember { mutableStateOf("") }
    var creator by remember { mutableStateOf("") }
    var category by remember { mutableStateOf("") }
    var rig by remember { mutableStateOf("") }
    var favorites by remember { mutableStateOf(false) }
    var playable by remember { mutableStateOf(true) }
    var collection by remember { mutableStateOf("") }
    var filters by remember { mutableStateOf(false) }
    var again by remember { mutableIntStateOf(0) }
    var answer by remember { mutableStateOf(JSONObject()) }
    var open by remember { mutableStateOf<JSONObject?>(null) }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) s.work("Reading the file") {
            val (file, name) = s.fetch(uri)
            val r = api("library.import", obj("path" to file.path, "name" to name)) as JSONObject
            s.message = "Added ${r.optJSONArray("ids")?.length()} animations. They are under Custom."
            category = "custom"
            again++
        }
    }
    LaunchedEffect(text, creator, category, rig, favorites, playable, collection, again) {
        delay(150)
        val q = obj("text" to text, "creator" to creator, "category" to category, "rig" to rig.ifEmpty { null }, "available" to playable, "favorites" to favorites, "collection" to collection, "limit" to 200)
        runCatching { api("library.search", obj("query" to q)) as JSONObject }.onSuccess { answer = it }.onFailure { s.message = it.message }
    }
    fun online() = s.work("Searching Roblox") {
        val n = (api("library.discover", obj("text" to text)) as JSONObject).optJSONArray("ids")?.length() ?: 0
        if (n == 0) s.message = "Roblox has no public animation for \"$text\"."
        else playable = false
        again++
    }

    Column(Modifier.fillMaxSize()) {
        Row(Modifier.padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            OutlinedTextField(
                text, { text = it }, Modifier.weight(1f), singleLine = true,
                placeholder = { Text("Name, feeling or ID") },
                leadingIcon = { Icon(Icons.Default.Search, null) },
                trailingIcon = if (text.isNotEmpty()) ({ IconButton({ text = "" }) { Icon(Icons.Default.Close, "Clear") } }) else null,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { if (answer.list("results").isEmpty() && text.isNotBlank()) online() }),
            )
            IconButton({ filters = true }) { Icon(Icons.Default.Tune, "Filters", tint = if (creator.isNotEmpty() || collection.isNotEmpty() || !playable) Ink.tally else Ink.text) }
        }
        Spacer(Modifier.height(4.dp))
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp), Arrangement.spacedBy(8.dp)) {
            FilterChip(favorites, { favorites = !favorites }, { Icon(Icons.Default.Star, "Favorites", Modifier.size(18.dp)) })
            listOf("R15", "R6").forEach { r -> FilterChip(rig == r, { rig = if (rig == r) "" else r }, { Text(r) }) }
            s.choices.optJSONArray("categories").strings().forEach { c -> FilterChip(category == c, { category = if (category == c) "" else c }, { Text(c) }) }
        }
        val found = answer.list("results")
        LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(16.dp, 8.dp)) {
            items(found, key = { it.optLong("id") }) { e -> Entry(s, e, { again++ }) { open = e } }
            item {
                Column(Modifier.padding(vertical = 12.dp), Arrangement.spacedBy(8.dp)) {
                    if (found.isEmpty()) Quiet(if (text.isEmpty()) "Nothing here with these filters." else "Nothing in your library for \"$text\"." + if (playable) " Animations that need a sign-in are hidden; see Filters." else "")
                    if (text.isNotBlank()) OutlinedButton({ online() }, enabled = s.busy == null) { Text("Search Roblox for \"$text\"") }
                    OutlinedButton({ picker.launch(arrayOf("*/*")) }) { Text("Import from a Roblox file") }
                }
            }
        }
    }
    if (filters) Sheet({ filters = false; again++ }) {
        Heading("Filters")
        OutlinedTextField(creator, { creator = it }, Modifier.fillMaxWidth(), label = { Text("Creator") }, singleLine = true)
        Choice("Collection", collection, listOf("" to "All") + answer.optJSONArray("collections").strings().map { it to it }, { collection = it }, Modifier.fillMaxWidth())
        Toggle("Only what plays now", playable, { playable = it }, "The rest needs a Roblox account that may use it.")
        Quiet("${answer.optInt("total")} animations in your library.")
    }
    open?.let { e -> Detail(s, e, answer.optJSONArray("collections").strings()) { s.leaveFilm(); open = null; again++ } }
}

@Composable
private fun Entry(s: Studio, e: JSONObject, changed: () -> Unit, onOpen: () -> Unit) {
    val info = e.optJSONObject("info") ?: JSONObject()
    Row(Modifier.fillMaxWidth().clickable(onClick = onOpen).padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Thumbnail(e.optLong("thumbnail_id"), Modifier.size(52.dp))
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(e.text("name"), maxLines = 1, overflow = TextOverflow.Ellipsis)
            Quiet(e.text("creator").ifEmpty { "Roblox" } + if (info.number("duration") > 0) ", " + secs(info.number("duration")) else "")
            Row(Modifier.padding(top = 3.dp), Arrangement.spacedBy(4.dp)) {
                info.optJSONArray("rigs").strings().forEach { Tag(it) }
                if (e.text("access") != "available") Tag("needs sign-in", MaterialTheme.colorScheme.primaryContainer)
                e.optJSONArray("categories").strings().take(2).forEach { Tag(it) }
            }
        }
        val on = e.optBoolean("favorite")
        IconButton({ s.work { api("library.favorite", obj("id" to e.optLong("id"), "on" to !on)); changed() } }) {
            Icon(if (on) Icons.Default.Star else Icons.Default.StarBorder, if (on) "Remove from favorites" else "Add to favorites", tint = if (on) MaterialTheme.colorScheme.secondary else Ink.quiet)
        }
    }
}

/** Plays an animation on a figure, and puts it in the film. */
@Composable
private fun Detail(s: Studio, e: JSONObject, collections: List<String>, onClose: () -> Unit) {
    val id = e.optLong("id")
    val info = e.optJSONObject("info") ?: JSONObject()
    val rigs = info.optJSONArray("rigs").strings().ifEmpty { listOf("R15", "R6") }
    var usable by remember { mutableStateOf(e.text("access") == "available") }
    var rig by remember { mutableStateOf(rigs.first()) }
    var speed by remember { mutableFloatStateOf(1f) }
    var loop by remember { mutableStateOf(true) }
    var turn by remember { mutableFloatStateOf(24f) }
    var naming by remember { mutableStateOf(false) }
    var mine by remember { mutableStateOf(e.optJSONArray("collections").strings()) }
    LaunchedEffect(rig, loop, usable, s.phase in listOf("idle", "ready")) {
        if (usable && s.phase in listOf("idle", "ready") && s.shown != "$id $rig $loop") s.preview(id, rig, speed, loop)
    }
    Sheet(onClose) {
        Heading(e.text("name"))
        if (usable) {
            EngineView(s, 720, 720, Modifier.fillMaxWidth().aspectRatio(1.25f).pointerInput(Unit) {
                detectHorizontalDragGestures { c, dx -> c.consume(); turn -= dx * 0.4f; s.work { api("orbit", obj("degrees" to turn)) } }
            })
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                listOf("R15", "R6").forEach { r -> FilterChip(rig == r, { rig = r }, { Text(r) }, enabled = r in rigs) }
                Spacer(Modifier.weight(1f))
                Text("Loop")
                Switch(loop, { loop = it })
            }
            Text("Speed ${"%.2f".format(speed)}×")
            Slider(speed, { speed = it }, valueRange = 0.25f..2.5f, onValueChangeFinished = { s.preview(id, rig, speed, loop) })
        } else {
            Quiet("Roblox only gives this animation's file to accounts that may use it. Roblox Creator keeps its details. Sign in to try with your own account.")
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button({ onClose(); s.settings("account") }) { Text(if (s.account.optBoolean("signed_in")) "Account" else "Sign in to Roblox") }
                OutlinedButton({
                    s.work("Asking Roblox") {
                        usable = (api("library.recheck", obj("id" to id)) as JSONObject).optBoolean("available")
                        if (!usable) s.message = "Roblox still doesn't allow it."
                    }
                }) { Text("Try again") }
            }
        }
        if (s.project != null && s.scene != null) AddToScene(s, id, rigs, speed, onClose)
        Heading("Collections")
        Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
            fun put(name: String, on: Boolean) = s.work { api("library.collect", obj("id" to id, "name" to name, "on" to on)); mine = if (on) mine + name else mine - name }
            (collections + mine).distinct().forEach { c -> FilterChip(c in mine, { put(c, c !in mine) }, { Text(c) }) }
            AssistChip({ naming = true }, { Text("New") }, leadingIcon = { Icon(Icons.Default.Add, null, Modifier.size(18.dp)) })
            if (naming) {
                var name by remember { mutableStateOf("") }
                AlertDialog({ naming = false }, title = { Text("New collection") }, text = { OutlinedTextField(name, { name = it }, label = { Text("Name") }, singleLine = true) },
                    confirmButton = { TextButton({ naming = false; put(name.trim(), true) }, enabled = name.isNotBlank()) { Text("Add") } })
            }
        }
        Heading("Details")
        val root = info.optJSONArray("root_motion")
        val moved = if (root != null && root.length() == 3) kotlin.math.hypot(root.optDouble(0), root.optDouble(2)) else 0.0
        listOf(
            "ID" to "$id", "Creator" to e.text("creator").ifEmpty { "Roblox" }, "Found in" to e.text("source"),
            "Length" to if (info.number("duration") > 0) secs(info.number("duration")) else "",
            "Priority" to info.text("priority"), "Loops" to if (usable) (if (info.optBoolean("looped")) "yes" else "no") else "",
            "Keyframes" to if (info.optInt("keyframes") > 0) "${info.optInt("keyframes")}, ${info.optJSONArray("joints").strings().size} joints" else "",
            "Easing" to info.optJSONArray("easing").strings().joinToString(),
            "Moves the body" to if (moved > 0.5) "%.1f studs".format(moved) else "",
            "Markers" to info.optJSONArray("markers").strings().joinToString(),
        ).filter { it.second.isNotEmpty() }.forEach { (k, v) ->
            Row { Quiet(k, Modifier.width(130.dp)); Text(v, Modifier.weight(1f)) }
        }
    }
}

@Composable
private fun AddToScene(s: Studio, id: Long, rigs: List<String>, speed: Float, onClose: () -> Unit) {
    val people = s.scene.list("cast").map { it.text("character") }.mapNotNull { c -> s.project.list("characters").firstOrNull { it.text("id") == c } }
    var who by remember { mutableStateOf(people.firstOrNull { it.text("rig") in rigs }?.text("id") ?: "") }
    var start by remember { mutableFloatStateOf(0f) }
    Heading("Add to scene ${s.sceneIndex + 1}, ${s.scene?.text("title")}")
    if (who.isEmpty()) return Quiet("Nobody in this scene has a ${rigs.joinToString(" or ")} body.")
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Choice("Character", who, people.filter { it.text("rig") in rigs }.map { it.text("id") to it.text("name") }, { who = it }, Modifier.weight(1.3f))
        NumberField("At", start, { start = it }, Modifier.weight(1f), "s", live = true)
        Button({
            s.editScene { it.array("animations").put(obj("character" to who, "animation_id" to id, "start" to start.toString().toDouble(), "duration" to 0, "speed" to speed.toString().toDouble())) }
            onClose()
            s.page = Page.Film
        }) { Text("Add") }
    }
}
