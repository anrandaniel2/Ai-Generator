package io.github.anrandaniel2.robloxcreator

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject
import kotlin.math.max
import kotlin.math.roundToInt
import io.github.anrandaniel2.robloxcreator.aether.OutlinedButton
import io.github.anrandaniel2.robloxcreator.aether.TextButton
import io.github.anrandaniel2.robloxcreator.aether.IconButton
import io.github.anrandaniel2.robloxcreator.aether.FilledIconButton
import io.github.anrandaniel2.robloxcreator.aether.SettingsChoiceGroup

/** Something on the timeline: `list[index]` of the scene. */
data class Pick(val list: String, val index: Int?)

@Composable
fun Film(s: Studio) {
    var pick by remember { mutableStateOf<Pick?>(null) }
    var sceneSheet by remember { mutableStateOf(false) }
    var adding by remember { mutableStateOf(false) }
    val starts = remember(s.project) { s.scenes.runningFold(0f) { t, sc -> t + sc.number("duration") } }
    val showing = s.shown == "film"
    // The scene on screen is the one on the timeline while the film runs.
    LaunchedEffect(s.engine.text("scene"), s.engine.optBoolean("playing")) {
        if (showing && s.engine.optBoolean("playing")) s.scenes.indexOfFirst { it.text("id") == s.engine.text("scene") }.takeIf { it >= 0 }?.let { s.sceneIndex = it }
    }

    Column(Modifier.fillMaxSize().navigationBarsPadding()) {
        val (w, h) = s.frame.size(720)
        // An upright film leaves room for its timeline.
        BoxWithConstraints(Modifier.fillMaxWidth().background(Color.Black), Alignment.Center) {
        val high = minOf(maxWidth / s.frame.ratio, androidx.compose.ui.platform.LocalConfiguration.current.screenHeightDp.dp * 0.5f)
        EngineView(s, w, h, Modifier.size(high * s.frame.ratio, high)) {
            if (!showing) FilledIconButton({ s.play(true) }, Modifier.size(64.dp), enabled = s.scenes.isNotEmpty() && s.busy == null && s.phase in listOf("idle", "ready")) {
                Icon(Icons.Default.PlayArrow, "Play the film", Modifier.size(36.dp))
            }
        }
        }
        val time = if (showing) s.engine.number("time") else starts.getOrElse(s.sceneIndex) { 0f }
        Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            val playing = showing && s.engine.optBoolean("playing")
            IconButton({ if (playing) s.pause() else s.play(true, if (showing && time >= starts.last() - 0.05f) 0f else null) }, enabled = s.scenes.isNotEmpty() && s.busy == null) {
                Icon(if (playing) Icons.Default.Pause else Icons.Default.PlayArrow, if (playing) "Pause" else "Play")
            }
            Slider(time.coerceIn(0f, max(starts.last(), 0.1f)), { s.seek(it) }, Modifier.weight(1f), enabled = showing && !s.stale, valueRange = 0f..max(starts.last(), 0.1f))
            Text("${clock(time)} / ${clock(starts.last())}", Modifier.padding(horizontal = 8.dp), fontSize = 12.sp, color = Ink.quiet)
            IconButton({ s.exportOpen = true }, enabled = s.scenes.isNotEmpty() && !s.directing) { Icon(Icons.Default.IosShare, "Export") }
        }
        if (s.stale) Row(Modifier.fillMaxWidth().background(Ink.raised).padding(start = 16.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("The picture is from before your change.", Modifier.weight(1f), fontSize = 13.sp)
            TextButton({ s.play(false) }) { Text("Update") }
        }
        val missing = s.engine.text("missing")
        if (showing && missing.isNotEmpty()) Text("Not loaded without a Roblox sign-in: $missing", Modifier.padding(horizontal = 16.dp, vertical = 4.dp), color = MaterialTheme.colorScheme.error, fontSize = 13.sp)
        Problems(s)

        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            s.scenes.forEachIndexed { i, sc ->
                FilterChip(i == s.sceneIndex, {
                    if (i == s.sceneIndex) sceneSheet = true
                    else {
                        s.sceneIndex = i
                        // (its first moment may still be black, fading in)
                        if (showing && !s.stale) s.seek(starts[i] + if (s.engine.optBoolean("playing")) 0f else minOf(1f, sc.number("duration") / 4))
                    }
                }, { Text("${i + 1}. ${sc.text("title").ifEmpty { sc.text("id") }}") }, trailingIcon = if (i == s.sceneIndex) ({ Icon(Icons.Default.Tune, "Scene settings", Modifier.size(18.dp)) }) else null)
            }
            AssistChip({ newScene(s); sceneSheet = true }, { Text("Scene") }, leadingIcon = { Icon(Icons.Default.Add, null, Modifier.size(18.dp)) })
            AssistChip({ s.pictureOpen = true }, { Text("${s.frame}") }, leadingIcon = { Icon(Icons.Default.AspectRatio, null, Modifier.size(18.dp)) })
        }
        val scene = s.scene
        if (scene == null) {
            Quiet("Nothing filmed yet. Write a story, or add a scene here.", Modifier.padding(16.dp))
            return@Column
        }
        Box(Modifier.weight(1f)) {
            Timeline(s, scene, if (showing) time - starts[s.sceneIndex] else -1f, { s.play(s.engine.optBoolean("playing"), starts[s.sceneIndex] + it) }) { pick = it }
            SmallFloatingActionButton({ adding = true }, Modifier.align(Alignment.BottomEnd).padding(12.dp)) { Icon(Icons.Default.Add, "Add to this scene") }
        }
    }

    if (adding) Sheet({ adding = false }) {
        Heading("Add to this scene")
        for ((list, name, note) in listOf(
            Triple("animations", "Animation", "A character does something"),
            Triple("moves", "Walk or turn", "A character goes somewhere"),
            Triple("cameras", "Camera shot", "Until the next one"),
            Triple("dialogue", "Line", "Said or narrated"),
            Triple("sounds", "Sound", "Music, ambience or an effect"),
            Triple("effects", "Effect", "Weather, light, particles, shake"),
            Triple("cast", "Character", "Someone else in the scene"),
        )) ListItem({ Text(name) }, Modifier.clickable { adding = false; pick = Pick(list, null) }, supportingContent = { Text(note) }, colors = ListItemDefaults.colors(containerColor = Color.Transparent))
    }
    pick?.let { p -> EventSheet(s, p, max(0f, if (showing) s.engine.number("time") - starts[s.sceneIndex] else 0f)) { pick = null } }
    if (sceneSheet && s.scene != null) SceneSheet(s) { sceneSheet = false }
    if (s.exportOpen) ExportSheet(s) { s.exportOpen = false }
    if (s.pictureOpen) PictureSheet(s) { s.pictureOpen = false }
}

@Composable
private fun Problems(s: Studio) {
    val problems = s.timeline?.optJSONArray("problems").strings()
    if (problems.isEmpty() || s.directing) return
    var open by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth().clickable { open = !open }.background(MaterialTheme.colorScheme.primaryContainer).padding(horizontal = 16.dp, vertical = 8.dp)) {
        Text(if (problems.size == 1) "1 thing keeps the film from playing" else "${problems.size} things keep the film from playing", fontSize = 13.sp)
        if (open) problems.forEach { Text(it, fontSize = 13.sp, color = Ink.text) }
    }
}

private fun newScene(s: Studio) = s.edit { p ->
    val scenes = p.array("scenes")
    val taken = scenes.objects().map { it.text("id") }
    val id = (1..999).map { "scene$it" }.first { it !in taken }
    val first = p.list("characters").firstOrNull()?.text("id")
    scenes.put(
        obj(
            "id" to id, "title" to "Scene ${scenes.length() + 1}", "environment" to "classroom", "duration" to 10, "mood" to "neutral",
            "cast" to arr(listOfNotNull(first?.let { obj("character" to it, "at" to "front") })),
        ),
    )
    s.sceneIndex = scenes.length() - 1
}

private class Bar(val pick: Pick, val from: Float, val to: Float, val label: String, val color: Color)

/** Every track of a scene, with lengths as the compiler worked them out. */
private fun tracks(s: Studio, scene: JSONObject): List<Pair<String, List<Bar>>> {
    val end = scene.number("duration")
    val made = s.compiled
    fun name(id: String) = s.project.list("characters").firstOrNull { it.text("id") == id }?.text("name") ?: id
    val names = s.timeline?.optJSONObject("names")
    val out = ArrayList<Pair<String, List<Bar>>>()
    val cams = scene.list("cameras").mapIndexed { i, c -> i to c }.sortedBy { it.second.number("start") }
    out += "Camera" to cams.mapIndexed { n, (i, c) ->
        Bar(Pick("cameras", i), c.number("start"), cams.getOrNull(n + 1)?.second?.number("start") ?: end, c.text("kind").replace('_', ' ') + ", " + name(c.text("subject")), Ink.camera)
    }
    for (who in scene.list("cast").map { it.text("character") }) {
        val actor = made.list("actors").firstOrNull { it.text("id") == who }
        val clips = scene.list("animations").withIndex().filter { it.value.text("character") == who }.map { (i, a) ->
            val from = a.number("start")
            val id = a.optLong("animation_id")
            val done = actor.list("clips").firstOrNull { it.optLong("id") == id && kotlin.math.abs(it.number("t0") - from) < 0.02f }
            val to = done?.number("t1") ?: (from + max(a.number("duration"), 1f))
            Bar(Pick("animations", i), from, to, names?.text("$id")?.ifEmpty { null } ?: "$id", Ink.clip)
        }
        val segs = actor?.optJSONObject("motion").list("segs")
        val moves = scene.list("moves").withIndex().filter { it.value.text("character") == who }.map { (i, m) ->
            val from = m.number("start")
            val to = segs.firstOrNull { kotlin.math.abs(it.number("t0") - from) < 0.02f }?.number("t1") ?: (from + max(m.number("duration"), 0.6f))
            Bar(Pick("moves", i), from, to, if (m.isNull("to") || !m.has("to")) "turn" else "to ${m.opt("to")}", Ink.move)
        }
        if (moves.isNotEmpty()) out += "${name(who)}, moves" to moves
        out += name(who) to clips
    }
    out += "Lines" to scene.list("dialogue").mapIndexed { i, l ->
        Bar(Pick("dialogue", i), l.number("start"), l.number("start") + l.number("duration"), (if (l.text("character").isEmpty()) "" else name(l.text("character")) + ": ") + l.text("text"), Ink.line)
    }
    // Sounds overlap by nature: each gets the first free row.
    val rows = ArrayList<MutableList<Bar>>()
    scene.list("sounds").withIndex().sortedBy { it.value.number("start") }.forEach { (i, c) ->
        val from = c.number("start")
        val bar = Bar(Pick("sounds", i), from, if (c.number("duration") > 0) from + c.number("duration") else from + 2.5f, names?.text(c.text("sound"))?.ifEmpty { null } ?: c.text("sound").replace('_', ' '), Ink.sound)
        (rows.firstOrNull { it.last().to <= from } ?: ArrayList<Bar>().also { rows += it }).add(bar)
    }
    rows.forEachIndexed { n, r -> out += (if (n == 0) "Sound" else "") to r }
    val fx = scene.list("effects").mapIndexed { i, e -> Bar(Pick("effects", i), e.number("start"), e.number("start") + e.number("duration"), e.text("kind"), Ink.effect) }
    fx.forEachIndexed { n, b -> out += (if (n == 0) "Effects" else "") to listOf(b) }
    return out
}

@Composable
private fun Timeline(s: Studio, scene: JSONObject, playhead: Float, onSeek: (Float) -> Unit, onPick: (Pick) -> Unit) {
    val end = scene.number("duration")
    val tracks = remember(s.project, s.timeline, s.sceneIndex) { tracks(s, scene) }
    var zoom by remember { mutableFloatStateOf(34f) }
    val along = rememberScrollState()
    val density = LocalDensity.current
    val px = with(density) { zoom.dp.toPx() }
    val names = 86.dp
    LaunchedEffect(playhead) {
        if (s.engine.optBoolean("playing") && playhead > 0) {
            val at = (playhead * px).roundToInt()
            if (at < along.value || at > along.value + along.viewportSize * 0.8f) along.animateScrollTo((at - along.viewportSize / 4).coerceAtLeast(0))
        }
    }
    Column(Modifier.fillMaxSize().padding(top = 8.dp).verticalScroll(rememberScrollState())) {
        Row {
            Column(Modifier.width(names)) {
                Row(Modifier.height(26.dp).padding(start = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Icon(Icons.Default.ZoomOut, "Zoom out", Modifier.size(22.dp).clickable { zoom = max(12f, zoom / 1.4f) }, tint = Ink.quiet)
                    Spacer(Modifier.width(10.dp))
                    Icon(Icons.Default.ZoomIn, "Zoom in", Modifier.size(22.dp).clickable { zoom = (zoom * 1.4f).coerceAtMost(140f) }, tint = Ink.quiet)
                }
                tracks.forEach { (name, _) ->
                    Box(Modifier.height(34.dp).padding(start = 8.dp, end = 4.dp), Alignment.CenterStart) { Text(name, fontSize = 12.sp, lineHeight = 13.sp, maxLines = 2, overflow = TextOverflow.Ellipsis, color = Ink.quiet) }
                }
            }
            Box(Modifier.weight(1f).horizontalScroll(along)) {
                Column(Modifier.width((end * zoom).dp + 24.dp)) {
                    val quiet = Ink.quiet
                    Canvas(Modifier.fillMaxWidth().height(26.dp).pointerInput(px, end) { detectTapGestures { onSeek((it.x / px).coerceIn(0f, end - 0.05f)) } }) {
                        val step = if (zoom < 20f) 5 else 1
                        for (t in 0..end.toInt()) if (t % step == 0) {
                            val tall = t % 5 == 0
                            drawLine(quiet.copy(alpha = if (tall) 0.9f else 0.4f), androidx.compose.ui.geometry.Offset(t * px, size.height), androidx.compose.ui.geometry.Offset(t * px, size.height * if (tall) 0.45f else 0.7f), 2f)
                        }
                    }
                    tracks.forEach { (_, bars) ->
                        Box(Modifier.width((end * zoom).dp).height(34.dp).padding(vertical = 2.dp).background(Ink.panel)) {
                            bars.forEach { b -> key(b.pick) { TrackBar(s, b, zoom, px, onPick) } }
                        }
                    }
                }
                if (playhead in 0f..end) Box(Modifier.offset(x = (playhead * zoom).dp).width(2.dp).height((26 + 34 * tracks.size).dp).background(Ink.tally))
            }
        }
        Quiet("Tap a bar to change it. Hold and drag it to move it in time.", Modifier.padding(start = 16.dp, top = 8.dp, bottom = 80.dp))
    }
}

@Composable
private fun TrackBar(s: Studio, b: Bar, zoom: Float, px: Float, onPick: (Pick) -> Unit) {
    var drag by remember(b.from) { mutableFloatStateOf(0f) }
    val current by rememberUpdatedState(b)
    Box(
        Modifier
            .offset(x = ((b.from + drag / px).coerceAtLeast(0f) * zoom).dp)
            .width(((b.to - b.from) * zoom).coerceAtLeast(14f).dp)
            .fillMaxHeight()
            .padding(end = 1.dp)
            .clip(RoundedCornerShape(5.dp))
            .background(if (drag != 0f) b.color else b.color.copy(alpha = 0.8f))
            .clickable { onPick(b.pick) }
            .pointerInput(b.pick, px) {
                detectDragGesturesAfterLongPress(
                    onDragEnd = {
                        val to = ((current.from + drag / px).coerceAtLeast(0f) * 10).roundToInt() / 10f
                        if (to != current.from) s.editScene { it.list(current.pick.list)[current.pick.index!!].put("start", to.toString().toDouble()) } else drag = 0f
                    },
                    onDragCancel = { drag = 0f },
                ) { change, by -> change.consume(); drag += by.x }
            }
            .padding(horizontal = 6.dp),
        Alignment.CenterStart,
    ) { Text(b.label, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, color = Color.White) }
}

@Composable
private fun SceneSheet(s: Studio, onClose: () -> Unit) {
    val scene = s.scene ?: return
    var deleting by remember { mutableStateOf(false) }
    val transition = scene.optJSONObject("transition") ?: obj("enter" to "fade", "exit" to "fade", "seconds" to 0.6)
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { it?.let(s::importModel) }
    Sheet(onClose) {
        Heading("Scene ${s.sceneIndex + 1}")
        var title by remember { mutableStateOf(scene.text("title")) }
        OutlinedTextField(title, { title = it }, Modifier.fillMaxWidth().onFocusLost { if (title != scene.text("title")) s.editScene { it.put("title", title) } }, label = { Text("Title") }, singleLine = true)
        val sets = s.choices.list("environments").map { it.text("id") to it.text("name") } + s.project.list("models").filter { it.optBoolean("environment") }.map { it.text("id") to it.text("name") }
        Choice("Environment", scene.text("environment"), sets, { v -> s.editScene { it.put("environment", v) } }, Modifier.fillMaxWidth())
        s.choices.list("environments").firstOrNull { it.text("id") == scene.text("environment") }?.let { Quiet(it.text("about")) }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            NumberField("Length", scene.number("duration"), { v -> if (v >= 1) s.editScene { it.put("duration", v.toDouble()) } }, Modifier.weight(1f), "s")
            NumberField("Hour of the day", if (scene.isNull("clock")) 12f else scene.number("clock"), { v -> if (v in 0f..24f) s.editScene { it.put("clock", v.toDouble()) } }, Modifier.weight(1f))
        }
        Choice("Mood", scene.text("mood"), s.choices.optJSONArray("moods").strings().map { it to it }, { v -> s.editScene { it.put("mood", v) } }, Modifier.fillMaxWidth())
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            val ways = s.choices.optJSONArray("transitions").strings().map { it to it }
            Choice("Comes in with", transition.text("enter"), ways, { v -> s.editScene { it.put("transition", transition.copy().put("enter", v)) } }, Modifier.weight(1f))
            Choice("Goes out with", transition.text("exit"), ways, { v -> s.editScene { it.put("transition", transition.copy().put("exit", v)) } }, Modifier.weight(1f))
        }
        Heading("In the scene")
        val marks = s.choices.list("environments").firstOrNull { it.text("id") == scene.text("environment") }.list("marks")
        scene.list("cast").forEachIndexed { i, c ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(s.project.list("characters").firstOrNull { it.text("id") == c.text("character") }?.text("name") ?: c.text("character"), Modifier.width(90.dp), maxLines = 1, overflow = TextOverflow.Ellipsis)
                Choice("Starts at", c.text("at"), marks.map { it.text("name") to it.text("name").replace('_', ' ') }, { v -> s.editScene { it.list("cast")[i].put("at", v) } }, Modifier.weight(1f))
                Spacer(Modifier.width(6.dp))
                val faces = s.choices.list("wardrobe").filter { it.text("kind") == "face" }.map { "${it.optLong("id")}" to it.text("name") }
                Choice("Face", if (c.isNull("face")) "" else "${c.optLong("face")}", listOf("" to "Their own") + faces, { v -> s.editScene { it.list("cast")[i].apply { if (v.isEmpty()) remove("face") else put("face", v.toLong()) } } }, Modifier.weight(1f))
                IconButton({ s.editScene { it.array("cast").remove(i) } }) { Icon(Icons.Default.Close, "Remove from the scene") }
            }
        }
        val props = scene.list("props")
        val models = s.project.list("models").filter { !it.optBoolean("environment") }
        if (props.isNotEmpty()) Heading("Props")
        props.forEachIndexed { i, p ->
            val at = p.array("at")
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(models.firstOrNull { it.text("id") == p.text("model") }?.text("name") ?: p.text("model"), Modifier.width(80.dp), maxLines = 1, overflow = TextOverflow.Ellipsis)
                listOf("x", "y", "z").forEachIndexed { k, axis -> NumberField(axis, at.optDouble(k, 0.0).toFloat(), { v -> s.editScene { it.list("props")[i].array("at").put(k, v.toDouble()) } }, Modifier.weight(1f)) }
                IconButton({ s.editScene { it.array("props").remove(i) } }) { Icon(Icons.Default.Close, "Remove the prop") }
            }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
            models.forEach { m -> AssistChip({ s.editScene { it.array("props").put(obj("model" to m.text("id"), "at" to arr(listOf(0, 0, 0)), "yaw" to 0)) } }, { Text("Place ${m.text("name")}") }) }
            AssistChip({ picker.launch(arrayOf("*/*")) }, { Text("Import a place or model") }, leadingIcon = { Icon(Icons.Default.FileOpen, null, Modifier.size(18.dp)) })
        }
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
            val i = s.sceneIndex
            fun swap(to: Int) = s.edit { p ->
                val a = p.list("scenes").toMutableList()
                a.add(to, a.removeAt(i))
                p.put("scenes", arr(a))
                s.sceneIndex = to
            }
            OutlinedButton({ swap(i - 1) }, enabled = i > 0) { Text("Earlier") }
            OutlinedButton({ swap(i + 1) }, enabled = i < s.scenes.size - 1) { Text("Later") }
            Spacer(Modifier.weight(1f))
            TextButton({ deleting = true }) { Text("Delete scene") }
        }
    }
    if (deleting) AlertDialog(
        { deleting = false },
        title = { Text("Delete this scene?") },
        text = { Text("Undo brings it back.") },
        confirmButton = { TextButton({ deleting = false; onClose(); s.edit { it.array("scenes").remove(s.sceneIndex) } }) { Text("Delete") } },
        dismissButton = { TextButton({ deleting = false }) { Text("Cancel") } },
    )
}

/** The film's shape and size. The director chooses them; this is to disagree. */
@Composable
private fun PictureSheet(s: Studio, onClose: () -> Unit) = Sheet(onClose) {
    val f = s.frame
    fun set(aspect: String = f.aspect, resolution: Int = f.resolution, fps: Int = f.fps) = s.tool("set_format", obj("aspect" to aspect, "resolution" to resolution, "fps" to fps))
    Heading("Picture")
    Quiet("The director picks what suits the story. ${f.pixels(f.resolution)} pixels now.")
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), Arrangement.spacedBy(10.dp), Alignment.Bottom) {
        listOf("16:9", "9:16", "1:1", "4:5", "4:3", "21:9").forEach { a ->
            val r = a.split(":").map { it.toFloat() }.let { it[0] / it[1] }
            val on = a == f.aspect
            Column(Modifier.clip(RoundedCornerShape(16.dp)).clickable { set(aspect = a) }.background(if (on) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surfaceContainerHigh).padding(12.dp), Arrangement.spacedBy(8.dp), Alignment.CenterHorizontally) {
                Box(Modifier.size(56.dp), Alignment.Center) {
                    Box(Modifier.size(if (r >= 1) 52.dp else 52.dp * r, if (r >= 1) 52.dp / r else 52.dp).border(2.dp, if (on) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline, RoundedCornerShape(5.dp)))
                }
                Text(a, style = MaterialTheme.typography.labelLarge)
            }
        }
    }
    Text("Resolution", style = MaterialTheme.typography.labelLarge)
    SettingsChoiceGroup(listOf(720, 1080, 1440, 2160).map { it to "${it}p" }, { it == f.resolution }, { set(resolution = it) })
    Text("Frames a second", style = MaterialTheme.typography.labelLarge)
    SettingsChoiceGroup(listOf(24, 30, 60).map { it to "$it" }, { it == f.fps }, { set(fps = it) })
}
