package io.github.anrandaniel2.robloxcreator

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.DirectionsWalk
import androidx.compose.material.icons.automirrored.outlined.Redo
import androidx.compose.material.icons.automirrored.outlined.RotateRight
import androidx.compose.material.icons.automirrored.outlined.Undo
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveDropdownMenu
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveDropdownMenuItem
import io.github.anrandaniel2.robloxcreator.aether.SpinningCookie
import io.github.anrandaniel2.robloxcreator.aether.expressiveSpatialSpec
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.hypot
import kotlin.math.roundToInt

/** Rustudio's own colours (its `theme.rs`), whatever the rest of the app wears. */
internal object Rs {
    val bar = Color(0xFF121215)
    val panel = Color(0xFF191A1F)
    val dark = Color(0xFF202227)
    val alt = Color(0xFF2C2D33)
    val tab = Color(0xFF33343A)
    val line = Color(0xFF353741)
    val text = Color(0xFFF7F7F8)
    val dim = Color(0xFFA5A7AE)
    val accent = Color(0xFF335FFF)
    val pick = Color(0xFF1999FF)
    val picked = Color(0xFF263E78)

    // What a thing is, as Rustudio colours its classes.
    val part = Color(0xFFB18CFF)
    val person = Color(0xFFFFA04D)
    val light = Color(0xFFFFD75E)
    val nature = Color(0xFF58D38C)
    val effect = Color(0xFFFF7FA8)
    val model = Color(0xFF5CB8FF)
    val scene = Color(0xFF6BE0D6)
    val axes = listOf(Color(0xFFF2555A), Color(0xFF63C74D), Color(0xFF4C8DFF))

    val scheme = darkColorScheme(
        primary = pick, onPrimary = Color.White, primaryContainer = picked, onPrimaryContainer = text,
        secondary = accent, onSecondary = Color.White, secondaryContainer = picked, onSecondaryContainer = text,
        background = panel, onBackground = text, surface = panel, onSurface = text, surfaceVariant = alt, onSurfaceVariant = dim,
        surfaceContainerLowest = bar, surfaceContainerLow = panel, surfaceContainer = dark, surfaceContainerHigh = dark, surfaceContainerHighest = alt,
        outline = dim, outlineVariant = line,
    )
}

internal enum class Dock(val title: String, val icon: ImageVector) {
    Explorer("Explorer", Icons.Outlined.AccountTree),
    Properties("Properties", Icons.Outlined.Tune),
    Toolbox("Toolbox", Icons.Outlined.HomeRepairService),
    Output("Output", Icons.Outlined.Terminal),
}

/** What the editor's parts share. */
internal class Editor(val s: Studio, val to: Fingers) {
    /** The live view's last word; it falls silent while an effect is tried. */
    var live by mutableStateOf(JSONObject())
    var things by mutableStateOf<List<JSONObject>>(emptyList())
    var docks by mutableStateOf(emptySet<Dock>())

    /** Whether there is room for one dock at a time only. */
    var narrow by mutableStateOf(true)
    var shelf by mutableStateOf(Shelf.Scenery)
    var sheet by mutableStateOf<Pick?>(null)

    /** An effect going off by itself, before it is imported: how it was found, and what it is. */
    var trying by mutableStateOf<JSONObject?>(null)
    var tried by mutableStateOf<JSONObject?>(null)

    val chosen: JSONObject? get() = live.optJSONObject("selected")
    val scene: JSONObject? get() = s.scenes.firstOrNull { it.text("id") == live.text("scene") }

    fun set(vararg e: Pair<String, Any?>) = to.tell("live.set", obj(*e))
    fun edit(vararg e: Pair<String, Any?>) = s.work { api("live.edit", obj("edit" to obj(*e))) }
    fun stage(vararg e: Pair<String, Any?>) = s.work { api("live.stage", obj(*e)) }
    fun select(id: String, go: Boolean = false) = to.tell("live.select", obj("id" to id, "go" to go))
    fun insert(what: String) = s.work { back(); api("live.insert", obj("what" to what)) }

    fun toggle(d: Dock) {
        docks = when {
            d in docks -> docks - d
            narrow -> setOf(d)
            else -> docks + d
        }
    }

    fun show(d: Dock) {
        if (d !in docks) toggle(d)
    }

    fun find(on: Shelf) {
        shelf = on
        show(Dock.Toolbox)
    }

    /** Opens the sheet of an animation, a line or a shot in this scene. */
    fun open(list: String, index: Int?) {
        val i = s.scenes.indexOfFirst { it.text("id") == live.text("scene") }
        if (i < 0) return
        s.sceneIndex = i
        sheet = Pick(list, index)
    }

    fun tryOut(which: JSONObject, name: String) {
        trying = which
        tried = obj("name" to name)
        s.work("Loading $name") {
            runCatching { s.tryVfx(which) }
                .onSuccess { if (trying === which) tried = it.put("name", it.text("name").ifEmpty { name }) }
                .onFailure { back(); throw it }
        }
    }

    /** From the tried effect to the film. */
    suspend fun back() {
        if (trying == null) return
        trying = null
        tried = null
        s.watchLive(true)
    }
}

/**
 * What the fingers do, in order, as calls to the Rust side. When they are
 * faster than it, movements still waiting become one.
 */
internal class Fingers(private val s: Studio) {
    private val calls = Channel<Pair<String, JSONObject>>(Channel.UNLIMITED)

    fun tell(op: String, args: JSONObject) {
        calls.trySend(op to args)
    }

    suspend fun run() {
        var now = calls.receive()
        while (true) {
            val next = calls.tryReceive().getOrNull()
            val both = next?.let { join(now, it) }
            if (both != null) {
                now = both
                continue
            }
            runCatching { api(now.first, now.second) }.onFailure { if (it is Refused) s.message = it.message else throw it }
            now = next ?: calls.receive()
        }
    }

    private fun join(a: Pair<String, JSONObject>, b: Pair<String, JSONObject>): Pair<String, JSONObject>? = when {
        a.first != b.first -> null
        a.first == "live.touch" && a.second.text("phase") == "move" && b.second.text("phase") == "move" -> b
        a.first == "live.walk" -> b
        a.first == "live.seek" -> b
        a.first == "live.pan" -> {
            val (p, q) = a.second.getJSONArray("by") to b.second.getJSONArray("by")
            b.first to b.second.put("by", arr(listOf(p.getDouble(0) + q.getDouble(0), p.getDouble(1) + q.getDouble(1)))).put("zoom", a.second.getDouble("zoom") * b.second.getDouble("zoom"))
        }
        else -> null
    }
}

/**
 * Rustudio, for the film that is being made: its bar, ribbon, Explorer,
 * Properties, Toolbox and Output around its engine's picture. What the director
 * builds can be taken hold of and changed, also while it is at work. All of
 * that is worked out in Rust (`director/src/view.rs`); this only passes on what
 * the fingers do and shows what comes back.
 */
@Composable
fun LiveView(s: Studio, wide: Boolean) {
    val e = remember { Editor(s, Fingers(s)) }
    LaunchedEffect(Unit) { e.to.run() }
    val ready = s.phase !in listOf("", "starting", "installing", "failed")
    DisposableEffect(ready) {
        if (ready) s.work { s.watchLive(true) }
        onDispose { if (ready) s.work { s.watchLive(false) } }
    }
    LaunchedEffect(s.live) { s.live?.let { e.live = it } }
    LaunchedEffect(e.live.optInt("revision"), e.live.text("scene"), s.live != null) {
        if (s.live != null) runCatching { (api("live.list") as JSONArray).objects() }.onSuccess { e.things = it }
    }
    // The film's timeline is at the same scene when it is opened.
    LaunchedEffect(e.live.text("scene")) { s.scenes.indexOfFirst { it.text("id") == e.live.text("scene") }.let { if (it >= 0) s.sceneIndex = it } }

    MaterialTheme(Rs.scheme) {
        CompositionLocalProvider(LocalContentColor provides Rs.text) {
            BoxWithConstraints(
                Modifier.fillMaxSize().padding(if (wide && !s.whole) 8.dp else 0.dp).clip(RoundedCornerShape(if (wide && !s.whole) 16.dp else 0.dp)).background(Rs.panel).navigationBarsPadding().imePadding(),
            ) {
                val beside = maxWidth >= 560.dp
                val both = maxWidth >= 860.dp
                val low = maxHeight < 420.dp
                LaunchedEffect(beside, both) {
                    e.narrow = !both
                    e.docks = if (both) setOf(Dock.Explorer, Dock.Properties) else if (beside && !low) setOf(Dock.Explorer) else emptySet()
                }
                Column(Modifier.fillMaxSize()) {
                    var tab by remember { mutableIntStateOf(0) }
                    Bar(e, tab, { tab = it }, beside, wide)
                    Ribbon(e, tab, low)
                    HorizontalDivider(color = Rs.line)
                    if (beside) Row(Modifier.weight(1f)) {
                        if (both && Dock.Toolbox in e.docks) {
                            Panel(Dock.Toolbox, e, Modifier.width(276.dp).fillMaxHeight())
                            VerticalDivider(color = Rs.line)
                        }
                        Column(Modifier.weight(1f).fillMaxHeight()) {
                            Viewport(e, ready, true, Modifier.weight(1f).fillMaxWidth())
                            if (e.trying != null) Trying(e) else Clock(e)
                            if (both && Dock.Output in e.docks) {
                                HorizontalDivider(color = Rs.line)
                                Panel(Dock.Output, e, Modifier.fillMaxWidth().height(170.dp))
                            }
                        }
                        val right = Dock.entries.filter { it in e.docks && (!both || it == Dock.Explorer || it == Dock.Properties) }
                        if (right.isNotEmpty()) {
                            VerticalDivider(color = Rs.line)
                            Column(Modifier.width(if (both) 288.dp else 264.dp).fillMaxHeight()) {
                                if (!both) Tabs(e)
                                right.forEachIndexed { i, d ->
                                    if (i > 0) HorizontalDivider(color = Rs.line)
                                    Panel(d, e, Modifier.weight(if (d == Dock.Properties) 1.2f else 1f).fillMaxWidth(), title = both)
                                }
                            }
                        }
                    } else {
                        // One dock under the picture; its tabs pull it up and down.
                        val all = this@BoxWithConstraints.maxHeight
                        var share by remember { mutableFloatStateOf(0.44f) }
                        val px = with(LocalDensity.current) { all.toPx() }
                        Viewport(e, ready, false, Modifier.weight(1f).fillMaxWidth())
                        if (e.trying != null) Trying(e) else Clock(e)
                        HorizontalDivider(color = Rs.line)
                        Tabs(e, Modifier.draggable(rememberDraggableState { d -> share = (share - d / px).coerceIn(0.2f, 0.66f) }, Orientation.Vertical))
                        val open = e.docks.firstOrNull()
                        if (open != null) Panel(open, e, Modifier.fillMaxWidth().height(all * share), title = false)
                    }
                }
            }
        }
    }
    e.sheet?.let { p -> EventSheet(s, p, e.live.number("time")) { e.sheet = null } }
}

/** A dock: its name, if there are no tabs saying it, and what is in it. */
@Composable
private fun Panel(d: Dock, e: Editor, modifier: Modifier, title: Boolean = true) {
    Column(modifier.background(Rs.panel)) {
        if (title) Row(Modifier.fillMaxWidth().height(34.dp).background(Rs.dark).padding(start = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(if (d == Dock.Properties && e.chosen != null) "Properties – ${e.chosen?.text("name")}" else d.title, Modifier.weight(1f), fontSize = 12.5.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Box(Modifier.size(34.dp).clickable { e.toggle(d) }, Alignment.Center) { Icon(Icons.Outlined.Close, "Close ${d.title}", Modifier.size(15.dp), tint = Rs.dim) }
        }
        when (d) {
            Dock.Explorer -> Explorer(e)
            Dock.Properties -> Properties(e)
            Dock.Toolbox -> Toolbox(e)
            Dock.Output -> Output(e)
        }
    }
}

@Composable
private fun Tabs(e: Editor, modifier: Modifier = Modifier) {
    Row(modifier.fillMaxWidth().height(42.dp).background(Rs.dark)) {
        Dock.entries.forEach { d ->
            val on = d in e.docks
            val ink by animateColorAsState(if (on) Rs.text else Rs.dim, label = "dock")
            Column(Modifier.weight(1f).fillMaxHeight().background(if (on) Rs.panel else Color.Transparent).clickable { e.toggle(d) }.semantics { stateDescription = if (on) "open" else "closed" }, Arrangement.SpaceBetween, Alignment.CenterHorizontally) {
                Box(Modifier.fillMaxWidth().height(2.dp).background(if (on) Rs.pick else Color.Transparent))
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Icon(d.icon, null, Modifier.size(17.dp), tint = ink)
                    Text(d.title, color = ink, fontSize = 10.5.sp, lineHeight = 13.sp, maxLines = 1)
                }
                Spacer(Modifier.height(2.dp))
            }
        }
    }
}

private val Pages = listOf("Home", "Model", "Scene", "View")

/** Playing on the left, the ribbon's pages in the middle, the window on the right. */
@Composable
private fun Bar(e: Editor, tab: Int, onTab: (Int) -> Unit, beside: Boolean, wide: Boolean) {
    val s = e.s
    val playing = s.engine.optBoolean("playing")
    Row(Modifier.fillMaxWidth().height(42.dp).background(Rs.bar).padding(horizontal = 6.dp), Arrangement.spacedBy(2.dp), Alignment.CenterVertically) {
        Tiny(if (playing) Icons.Outlined.Pause else Icons.Outlined.PlayArrow, if (playing) "Hold still" else "Go on", if (playing) Rs.dim else Rs.pick) { if (playing) s.pause() else s.resume() }
        if (beside) ScenePicker(e, Modifier.widthIn(max = 190.dp))
        Spacer(Modifier.weight(1f))
        Pages.forEachIndexed { i, name ->
            val fill by animateColorAsState(if (i == tab) Rs.tab else Color.Transparent, label = "page")
            Box(Modifier.clip(RoundedCornerShape(6.dp)).background(fill).clickable { onTab(i) }.height(32.dp).padding(horizontal = if (beside) 16.dp else 14.dp).semantics { stateDescription = if (i == tab) "open" else "" }, Alignment.Center) {
                Text(name, color = if (i == tab) Rs.text else Rs.dim, fontSize = 13.sp, fontWeight = if (i == tab) FontWeight.Medium else FontWeight.Normal)
            }
        }
        Spacer(Modifier.weight(1f))
        if (beside) {
            Tiny(Icons.AutoMirrored.Outlined.Undo, "Undo the last change", if (s.canUndo) Rs.text else Rs.line) { if (s.canUndo) s.undo() }
            Tiny(Icons.AutoMirrored.Outlined.Redo, "Redo the last change", if (s.canRedo) Rs.text else Rs.line) { if (s.canRedo) s.redo() }
        }
        if (wide) Tiny(if (s.whole) Icons.Outlined.FullscreenExit else Icons.Outlined.Fullscreen, if (s.whole) "Beside the story" else "Whole window", Rs.text) { s.whole = !s.whole }
    }
}

@Composable
internal fun Tiny(icon: ImageVector, what: String, ink: Color = Rs.text, onClick: () -> Unit) {
    Box(Modifier.size(38.dp).clip(RoundedCornerShape(6.dp)).clickable(onClick = onClick), Alignment.Center) { Icon(icon, what, Modifier.size(19.dp), tint = ink) }
}

@Composable
private fun ScenePicker(e: Editor, modifier: Modifier = Modifier) {
    var open by remember { mutableStateOf(false) }
    val scenes = e.live.list("scenes")
    if (scenes.isEmpty()) return
    val now = scenes.indexOfFirst { it.text("id") == e.live.text("scene") }
    Box(modifier) {
        Row(Modifier.clip(RoundedCornerShape(6.dp)).background(Rs.alt).clickable { open = true }.height(32.dp).padding(start = 9.dp, end = 5.dp), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
            Icon(Icons.Outlined.Movie, "Scene", Modifier.size(15.dp), tint = Rs.scene)
            Text(scenes.getOrNull(now)?.text("title") ?: "Scene", Modifier.weight(1f, false), fontSize = 12.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Icon(Icons.Outlined.ArrowDropDown, null, Modifier.size(18.dp), tint = Rs.dim)
        }
        ExpressiveDropdownMenu(open, { open = false }) {
            scenes.forEachIndexed { i, sc ->
                ExpressiveDropdownMenuItem({ Text(sc.text("title")) }, { open = false; e.s.work { e.back(); api("live.scene", obj("id" to sc.text("id"))) } }, trailingIcon = if (i == now) ({ Icon(Icons.Outlined.Check, null) }) else null)
            }
        }
    }
}

// The ribbon -----------------------------------------------------------------

private val Tools = listOf(
    Triple("select", "Select", Icons.Outlined.NearMe), Triple("move", "Move", Icons.Outlined.OpenWith), Triple("scale", "Scale", Icons.Outlined.AspectRatio),
    Triple("rotate", "Rotate", Icons.AutoMirrored.Outlined.RotateRight), Triple("transform", "Transform", Icons.Outlined.Transform),
)

@Composable
private fun Ribbon(e: Editor, tab: Int, low: Boolean) {
    val s = e.s
    val t = e.chosen
    val id = t?.text("id") ?: ""
    Row(Modifier.fillMaxWidth().background(Rs.dark).horizontalScroll(rememberScrollState()).height(if (low) 44.dp else 62.dp).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        @Composable
        fun key(icon: ImageVector, name: String, ink: Color = Rs.text, on: Boolean = false, can: Boolean = true, onClick: () -> Unit) = Key(icon, name, ink, on, can, low, onClick)

        @Composable
        fun changes() {
            Menu(e, Icons.Outlined.Texture, "Material", low, t?.has("material") == true) { close ->
                materials(s).forEach { (v, name) -> ExpressiveDropdownMenuItem({ Text(name) }, { close(); e.edit("material" to v) }, trailingIcon = if (v == t?.text("material")) ({ Icon(Icons.Outlined.Check, null) }) else null) }
                ExpressiveDropdownMenuItem({ Text("More textures…") }, { close(); e.find(Shelf.Textures) }, leadingIcon = { Icon(Icons.Outlined.TravelExplore, null) })
            }
            val now = t?.optJSONArray("color")
            Menu(e, Icons.Outlined.Palette, "Color", low, now != null, rgb(now)) { close -> Box(Modifier.padding(12.dp).width(236.dp)) { Swatches(now) { close(); e.edit("color" to it) } } }
        }
        when (tab) {
            0 -> {
                Tools.forEach { (v, name, icon) -> key(icon, name, on = e.live.text("tool") == v) { e.set("tool" to v) } }
                Gap()
                Menu(e, Icons.Outlined.ViewInAr, "Part", low, true, Rs.part) { close ->
                    Shapes.forEach { (v, name, icon) -> ExpressiveDropdownMenuItem({ Text(name) }, { close(); e.insert("part:$v") }, leadingIcon = { Icon(icon, null, tint = Rs.part) }) }
                }
                key(Icons.Outlined.Lightbulb, "Light", Rs.light) { e.insert("light:") }
                key(Icons.Outlined.Park, "Scenery", Rs.nature) { e.find(Shelf.Scenery) }
                key(Icons.Outlined.AutoAwesome, "Effects", Rs.effect) { e.find(Shelf.Effects) }
                People(e, low)
                Gap()
                Snap(e, low)
                Gap()
                changes()
                key(Icons.Outlined.ContentCopy, "Duplicate", can = t != null && !id.startsWith("character")) { e.edit("duplicate" to true) }
                key(Icons.Outlined.DeleteOutline, "Delete", can = t != null) { e.edit("delete" to true) }
            }
            1 -> {
                Shapes.forEach { (v, name, icon) -> key(icon, name, Rs.part) { e.insert("part:$v") } }
                key(Icons.Outlined.Lightbulb, "Light", Rs.light) { e.insert("light:") }
                Gap()
                key(Icons.Outlined.Park, "Scenery", Rs.nature) { e.find(Shelf.Scenery) }
                key(Icons.Outlined.Category, "Models", Rs.model) { e.find(Shelf.Models) }
                key(Icons.Outlined.Texture, "Textures") { e.find(Shelf.Textures) }
                Gap()
                changes()
                key(Icons.Outlined.DoNotTouch, "Solid", on = t?.optBoolean("solid") == true, can = t?.has("solid") == true) { e.edit("solid" to (t?.optBoolean("solid") != true)) }
                key(Icons.Outlined.Anchor, "Anchor", on = t?.optBoolean("anchored") == true, can = t?.has("anchored") == true) { e.edit("anchored" to (t?.optBoolean("anchored") != true)) }
                key(Icons.Outlined.RestartAlt, "Reset", can = t?.optBoolean("changed") == true) { e.edit("reset" to true) }
            }
            2 -> {
                val stage = e.live.optJSONObject("stage")
                val here = stage != null
                Menu(e, Icons.Outlined.Landscape, "Place", low, here, Rs.nature) { close ->
                    places(s).forEach { (v, name) -> ExpressiveDropdownMenuItem({ Text(name) }, { close(); e.stage("environment" to v) }, trailingIcon = if (v == e.live.text("set")) ({ Icon(Icons.Outlined.Check, null) }) else null) }
                }
                Menu(e, Icons.Outlined.WbTwilight, "Hour", low, here, Rs.light) { Box(Modifier.width(280.dp)) { Hour(e) } }
                Menu(e, Icons.Outlined.Mood, "Mood", low, here) { close ->
                    s.choices.optJSONArray("moods").strings().forEach { m -> ExpressiveDropdownMenuItem({ Text(m) }, { close(); e.stage("mood" to m) }, trailingIcon = if (m == stage?.text("mood")) ({ Icon(Icons.Outlined.Check, null) }) else null) }
                }
                Gap()
                key(Icons.Outlined.Videocam, "Shot", Rs.model, can = here) { e.open("cameras", null) }
                key(Icons.Outlined.Gesture, "Animation", Rs.person, can = here) { e.open("animations", null) }
                key(Icons.AutoMirrored.Outlined.DirectionsWalk, "Walk", Rs.person, can = here) { e.open("moves", null) }
                key(Icons.Outlined.ChatBubbleOutline, "Line", Rs.light, can = here) { e.open("dialogue", null) }
                key(Icons.Outlined.MusicNote, "Sound", Rs.part, can = here) { e.open("sounds", null) }
                People(e, low)
            }
            else -> {
                val film = e.live.optBoolean("film")
                key(Icons.Outlined.Videocam, "Film camera", on = film) { e.set("film" to !film) }
                key(Icons.Outlined.TrackChanges, "Follow", on = e.live.optBoolean("follow")) { e.set("follow" to !e.live.optBoolean("follow")) }
                key(Icons.Outlined.CenterFocusStrong, "Focus", can = t != null) { e.select(id, true) }
                Gap()
                Dock.entries.forEach { d -> key(d.icon, d.title, on = d in e.docks) { e.toggle(d) } }
            }
        }
        if (tab == 0) {
            Gap()
            key(Icons.AutoMirrored.Outlined.Undo, "Undo", can = s.canUndo) { s.undo() }
            key(Icons.AutoMirrored.Outlined.Redo, "Redo", can = s.canRedo) { s.redo() }
            key(Dock.Toolbox.icon, "Toolbox", on = Dock.Toolbox in e.docks) { e.toggle(Dock.Toolbox) }
        }
    }
}

internal val Shapes = listOf(
    Triple("block", "Block", Icons.Outlined.CropSquare), Triple("ball", "Ball", Icons.Outlined.Circle),
    Triple("cylinder", "Cylinder", Icons.Outlined.PanoramaVertical), Triple("wedge", "Wedge", Icons.Outlined.ChangeHistory),
)

/** A button of the ribbon: its picture over its name. */
@Composable
private fun Key(icon: ImageVector, name: String, ink: Color, on: Boolean, can: Boolean, low: Boolean, onClick: () -> Unit) {
    val fill by animateColorAsState(if (on) Rs.tab else Color.Transparent, label = "key")
    val k = if (can) 1f else 0.35f
    Column(
        Modifier.clip(RoundedCornerShape(6.dp)).background(fill).clickable(can, onClick = onClick).widthIn(min = if (low) 42.dp else 54.dp).height(if (low) 40.dp else 54.dp).padding(horizontal = 6.dp)
            .semantics { stateDescription = if (on) "on" else "off"; if (low) contentDescription = name },
        Arrangement.spacedBy(3.dp, Alignment.CenterVertically), Alignment.CenterHorizontally,
    ) {
        Icon(icon, null, Modifier.size(21.dp), tint = (if (on && ink == Rs.text) Rs.pick else ink).copy(alpha = k))
        if (!low) Text(name, color = Rs.text.copy(alpha = k), fontSize = 11.sp, lineHeight = 13.sp, maxLines = 1)
    }
}

/** A button that opens something under it. */
@Composable
private fun Menu(e: Editor, icon: ImageVector, name: String, low: Boolean, can: Boolean, ink: Color = Rs.text, content: @Composable ColumnScope.(close: () -> Unit) -> Unit) {
    var open by remember { mutableStateOf(false) }
    LaunchedEffect(e.live.text("scene")) { open = false }
    Box {
        Key(icon, name, ink, open, can, low) { open = true }
        ExpressiveDropdownMenu(open, { open = false }) { content { open = false } }
    }
}

/** Whoever isn't in the scene yet. */
@Composable
private fun People(e: Editor, low: Boolean) {
    val here = e.scene.list("cast").map { it.text("character") }
    val away = e.s.project.list("characters").filter { it.text("id") !in here }
    Menu(e, Icons.Outlined.PersonAdd, "Character", low, true, Rs.person) { close ->
        away.forEach { c -> ExpressiveDropdownMenuItem({ Text(c.text("name")) }, { close(); e.insert("character:${c.text("id")}") }, leadingIcon = { Icon(Icons.Outlined.Person, null, tint = Rs.person) }) }
        ExpressiveDropdownMenuItem({ Text(if (away.isEmpty()) "Everybody is here. Open the cast" else "Open the cast") }, { close(); e.s.page = Page.Cast }, leadingIcon = { Icon(Icons.Outlined.Groups, null) })
    }
}

@Composable
private fun Gap() = Box(Modifier.padding(horizontal = 6.dp).width(1.dp).fillMaxHeight(0.62f).background(Rs.line))

/** How far a thing moves and turns at once, as beside Rustudio's tools. */
@Composable
private fun Snap(e: Editor, low: Boolean) {
    val on = e.live.optBoolean("snap")
    Key(Icons.Outlined.GridOn, "Snap", Rs.text, on, true, low) { e.set("snap" to !on) }
    @Composable
    fun step(icon: ImageVector, what: String, unit: String, now: Float, steps: List<Float>, key: String) {
        var open by remember { mutableStateOf(false) }
        Box {
            Row(Modifier.clip(RoundedCornerShape(4.dp)).clickable { open = true }.background(Rs.alt).height(if (low) 18.dp else 24.dp).width(82.dp).padding(horizontal = 6.dp), Arrangement.spacedBy(5.dp), Alignment.CenterVertically) {
                Icon(icon, what, Modifier.size(12.dp), tint = Rs.dim)
                Text("${plain(now)}$unit", color = if (on) Rs.text else Rs.dim, fontSize = 11.sp, lineHeight = 13.sp, maxLines = 1)
            }
            ExpressiveDropdownMenu(open, { open = false }) {
                steps.forEach { v -> ExpressiveDropdownMenuItem({ Text("${plain(v)}$unit") }, { open = false; e.set(key to v.toDouble(), "snap" to true) }) }
            }
        }
    }
    Column(Modifier.padding(start = 4.dp), Arrangement.spacedBy(3.dp)) {
        step(Icons.Outlined.OpenWith, "Move by", " studs", e.live.number("grid"), listOf(0.1f, 0.25f, 0.5f, 1f, 2f, 4f), "grid")
        step(Icons.AutoMirrored.Outlined.RotateRight, "Turn by", "°", e.live.number("angle"), listOf(1f, 5f, 15f, 30f, 45f, 90f), "angle")
    }
}

// The picture ----------------------------------------------------------------

@Composable
private fun Viewport(e: Editor, ready: Boolean, beside: Boolean, modifier: Modifier) {
    val s = e.s
    val live = e.live
    val film = live.optBoolean("film")
    val trying = e.trying != null
    BoxWithConstraints(modifier.background(Color.Black)) {
        // The picture is drawn anew for a new size once the size has settled,
        // and not for a keyboard that comes and goes.
        val shape = maxWidth.value / maxHeight.value.coerceAtLeast(1f)
        val typing = WindowInsets.ime.getBottom(LocalDensity.current) > 0
        var size by remember { mutableStateOf(pictureSize(shape)) }
        LaunchedEffect(shape, typing) {
            delay(250)
            if (!typing) size = pictureSize(shape)
        }
        EngineView(s, size.width, size.height, Modifier.fillMaxSize().semantics { contentDescription = "The film being made" }.then(if (trying) Modifier else Modifier.camera(e.to)))
        if (!trying && (s.live == null || live.list("scenes").isEmpty())) Waiting(s, ready)

        else if (s.phase == "loading") Row(Modifier.align(Alignment.Center).clip(RoundedCornerShape(8.dp)).background(Rs.panel.copy(alpha = 0.88f)).padding(horizontal = 14.dp, vertical = 10.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
            SpinningCookie(Rs.pick, size = 16.dp)
            Text(if (trying) "Loading the effect" else "Loading the scene", fontSize = 13.sp)
        }

        Column(Modifier.align(Alignment.TopStart).fillMaxWidth().padding(8.dp), Arrangement.spacedBy(6.dp)) {
            if (!trying) {
                if (!beside) ScenePicker(e, Modifier.widthIn(max = 220.dp))
                Doing(s, live)
            }
        }
        if (!trying) {
            if (!film && live.text("scene").isNotEmpty() && maxHeight > 150.dp) Box(Modifier.align(Alignment.BottomStart).padding(10.dp)) { Stick(e.to) }
            // What was taken hold of, with what is done most.
            var last by remember { mutableStateOf<JSONObject?>(null) }
            e.chosen?.let { last = it }
            AnimatedVisibility(
                e.chosen != null, Modifier.align(Alignment.BottomEnd).padding(start = 140.dp, end = 10.dp, bottom = 10.dp),
                enter = slideInVertically(expressiveSpatialSpec()) { it / 2 } + fadeIn(), exit = slideOutVertically { it / 2 } + fadeOut(),
            ) { last?.let { InHand(e, it) } }
        }
    }
}

@Composable
private fun InHand(e: Editor, t: JSONObject) {
    val id = t.text("id")
    Column(Modifier.clip(RoundedCornerShape(10.dp)).background(Rs.panel.copy(alpha = 0.92f)).border(1.dp, Rs.line, RoundedCornerShape(10.dp)).padding(2.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.padding(start = 8.dp, end = 8.dp, top = 6.dp), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
            val (icon, ink) = symbol(t)
            Icon(icon, null, Modifier.size(14.dp), tint = ink)
            Text(t.text("name"), Modifier.widthIn(max = 150.dp), fontSize = 12.sp, lineHeight = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Row {
            Tiny(Icons.Outlined.CenterFocusStrong, "Look at it") { e.select(id, true) }
            Tiny(Icons.Outlined.Tune, "Its properties") { e.show(Dock.Properties) }
            if (!id.startsWith("character")) Tiny(Icons.Outlined.ContentCopy, "Copy it") { e.edit("duplicate" to true) }
            Tiny(Icons.Outlined.DeleteOutline, "Remove it") { e.edit("delete" to true) }
            Tiny(Icons.Outlined.Close, "Let go", Rs.dim) { e.select("") }
        }
    }
}

/** An effect that is only being looked at, and what to do with it. */
@Composable
private fun Trying(e: Editor) {
    val v = e.tried ?: return
    val lost = v.optJSONArray("lost").strings()
    fun take(place: Boolean) {
        val which = e.trying ?: return
        e.s.work("Importing ${v.text("name")}") {
            val got = e.s.use("import_vfx", which)
            e.back()
            if (place) api("live.insert", obj("what" to "vfx:${got.text("vfx")}")) else e.s.message = "${got.text("name")} is in this film now."
        }
    }
    // (under the picture, so that it covers nothing of the effect)
    BoxWithConstraints(Modifier.fillMaxWidth().background(Rs.dark)) {
        val roomy = maxWidth > 480.dp
        Column(Modifier.padding(start = 12.dp, end = 4.dp, top = 7.dp, bottom = 7.dp), Arrangement.spacedBy(5.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Outlined.AutoAwesome, null, Modifier.size(18.dp), tint = Rs.effect)
                Column(Modifier.weight(1f)) {
                    Text(v.text("name"), fontSize = 13.5.sp, lineHeight = 17.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    val how = if (!v.has("seconds")) "Loading" else if (v.optBoolean("once")) "Once, ${secs(v.number("seconds"))}" else "Goes on"
                    Text(listOf(how, v.text("by")).filter { it.isNotEmpty() }.joinToString(" · "), color = Rs.dim, fontSize = 11.sp, lineHeight = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                Slab("Import", Rs.tab, enabled = v.has("seconds")) { take(false) }
                Slab(if (roomy) "Import and place" else "Place", Rs.accent, enabled = v.has("seconds") && e.scene != null) { take(true) }
                Tiny(Icons.Outlined.Close, "Back to the scene", Rs.dim) { e.s.work { e.back() } }
            }
            if (lost.isNotEmpty()) Text("${lost.size} of its pictures can't be loaded" + if (!e.s.account.optBoolean("signed_in")) ". Signing in to Roblox may help." else ".", color = Rs.light, fontSize = 11.5.sp, lineHeight = 14.sp)
        }
    }
}

@Composable
internal fun Slab(text: String, fill: Color, modifier: Modifier = Modifier, enabled: Boolean = true, onClick: () -> Unit) {
    val k = if (enabled) 1f else 0.5f
    Box(modifier.height(36.dp).background(fill.copy(alpha = k), RoundedCornerShape(6.dp)).clip(RoundedCornerShape(6.dp)).clickable(enabled, onClick = onClick).padding(horizontal = 14.dp), Alignment.Center) { Text(text, color = Rs.text.copy(alpha = k), fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 1) }
}

/** A thin slider with a round knob. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun Slim(value: Float, range: ClosedFloatingPointRange<Float>, what: String, modifier: Modifier = Modifier, enabled: Boolean = true, onDone: (() -> Unit)? = null, onChange: (Float) -> Unit) {
    val part = ((value - range.start) / (range.endInclusive - range.start)).coerceIn(0f, 1f)
    Slider(
        value.coerceIn(range), onChange, modifier.semantics { contentDescription = what }, enabled = enabled, valueRange = range, onValueChangeFinished = onDone,
        thumb = { Box(Modifier.size(16.dp).background(if (enabled) Rs.text else Rs.dim, CircleShape)) },
        track = {
            Box(Modifier.fillMaxWidth().height(4.dp).background(Rs.tab, CircleShape)) {
                Box(Modifier.fillMaxWidth(part).fillMaxHeight().background(if (enabled) Rs.pick else Rs.dim, CircleShape))
            }
        },
    )
}

/** The shorter side stays near 720, so a tablet's picture isn't more work than a phone's. */
private fun pictureSize(ratio: Float): IntSize {
    val r = ratio.coerceIn(0.35f, 3f)
    fun even(v: Float) = (v / 16).roundToInt() * 16
    return if (r >= 1) IntSize(even(720 * r), 720) else IntSize(720, even(720 / r).coerceAtMost(1520))
}

/** One finger looks around, or takes hold of a thing; two slide and come closer. */
private fun Modifier.camera(to: Fingers) = pointerInput(to) {
    awaitEachGesture {
        fun at(o: Offset) = arr(listOf(o.x / size.width, o.y / size.height))
        val ratio = size.width.toFloat() / size.height.coerceAtLeast(1)
        fun touch(phase: String, o: Offset) = to.tell("live.touch", obj("phase" to phase, "at" to at(o), "aspect" to ratio))
        val first = awaitFirstDown()
        first.consume()
        touch("down", first.position)
        var last = first.position
        var two = false
        while (true) {
            val e = awaitPointerEvent()
            val down = e.changes.filter { it.pressed }
            if (down.isEmpty()) break
            if (down.size > 1) {
                if (!two) touch("cancel", last)
                two = true
                val pan = e.calculatePan()
                val zoom = e.calculateZoom()
                if (e.calculateCentroid() != Offset.Unspecified && (pan != Offset.Zero || zoom != 1f)) {
                    to.tell("live.pan", obj("by" to arr(listOf(pan.x / size.width, pan.y / size.height)), "zoom" to zoom, "aspect" to ratio))
                }
            } else if (!two && down[0].positionChanged()) {
                last = down[0].position
                touch("move", last)
            }
            e.changes.forEach { it.consume() }
        }
        if (!two) touch("up", last)
    }
}

@Composable
private fun BoxScope.Waiting(s: Studio, ready: Boolean) {
    Column(Modifier.align(Alignment.Center).padding(32.dp).widthIn(max = 360.dp), Arrangement.spacedBy(14.dp), Alignment.CenterHorizontally) {
        SpinningCookie(MaterialTheme.colorScheme.primary, size = 34.dp)
        Text(
            when {
                !ready -> "Rustudio is getting ready"
                s.live?.optBoolean("busy") == true || s.live == null -> "Setting up the film"
                s.directing -> "The director is still reading the story. The set appears here as it is made."
                else -> "Nothing here yet. Ask the director for a film, and watch it being made here."
            },
            color = Color.White, style = MaterialTheme.typography.bodyLarge, textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
    }
}

/** Walks the camera: a stick for along the ground, and up and down beside it. */
@Composable
private fun Stick(to: Fingers) {
    val far = 30.dp
    val x = remember { Animatable(0f) }
    val y = remember { Animatable(0f) }
    var lift by remember { mutableFloatStateOf(0f) }
    var stick by remember { mutableStateOf(Offset.Zero) }
    var held by remember { mutableStateOf(false) }
    fun tell() = to.tell("live.walk", obj("to" to arr(listOf(stick.x, lift, -stick.y))))
    LaunchedEffect(held) { if (!held) { x.animateTo(0f, spring(0.5f, 500f)) } }
    LaunchedEffect(held) { if (!held) { y.animateTo(0f, spring(0.5f, 500f)) } }
    DisposableEffect(Unit) { onDispose { to.tell("live.walk", obj("to" to arr(listOf(0, 0, 0)))) } }
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.Bottom) {
        Box(
            Modifier.size(92.dp).clip(CircleShape).background(Rs.panel.copy(alpha = 0.5f)).border(1.dp, Rs.text.copy(alpha = 0.2f), CircleShape)
                .semantics { contentDescription = "Walk" }
                .pointerInput(Unit) {
                    detectDragGestures(
                        onDragStart = { held = true },
                        onDragEnd = { held = false; stick = Offset.Zero; tell() },
                        onDragCancel = { held = false; stick = Offset.Zero; tell() },
                    ) { change, _ ->
                        change.consume()
                        val d = Offset(change.position.x - size.width / 2f, change.position.y - size.height / 2f) / far.toPx()
                        val n = hypot(d.x, d.y).coerceAtLeast(1f)
                        stick = d / n
                        tell()
                    }
                },
            Alignment.Center,
        ) {
            Box(
                Modifier.graphicsLayer {
                    translationX = (if (held) stick.x else x.value) * far.toPx()
                    translationY = (if (held) stick.y else y.value) * far.toPx()
                }.size(36.dp).background(if (held) MaterialTheme.colorScheme.primary else Color.White.copy(alpha = 0.7f), CircleShape),
            )
            // (let go, the knob springs back from where it was)
            LaunchedEffect(stick) { if (held) { x.snapTo(stick.x); y.snapTo(stick.y) } }
        }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Hold(Icons.Outlined.KeyboardArrowUp, "Up") { lift = if (it) 1f else 0f; tell() }
            Hold(Icons.Outlined.KeyboardArrowDown, "Down") { lift = if (it) -1f else 0f; tell() }
        }
    }
}

@Composable
private fun Hold(icon: ImageVector, what: String, onHold: (Boolean) -> Unit) {
    var down by remember { mutableStateOf(false) }
    val tell by rememberUpdatedState(onHold)
    Box(
        Modifier.size(40.dp).clip(CircleShape).background(if (down) MaterialTheme.colorScheme.primary else Rs.panel.copy(alpha = 0.5f)).border(1.dp, Rs.text.copy(alpha = 0.2f), CircleShape)
            .semantics { contentDescription = what }
            .pointerInput(Unit) {
                awaitEachGesture {
                    awaitFirstDown().consume()
                    down = true
                    tell(true)
                    while (awaitPointerEvent().changes.any { it.pressed }) Unit
                    down = false
                    tell(false)
                }
            },
        Alignment.Center,
    ) { Icon(icon, null, tint = Color.White) }
}

/** The director's last step, and what couldn't be shown. */
@Composable
private fun Doing(s: Studio, live: JSONObject) {
    val step = if (s.directing) s.log.lastOrNull { it.text("event") == "calls" }?.let { doing(it.text("tool"), it.optJSONObject("args")) } else null
    AnimatedVisibility(step != null, enter = fadeIn() + expandVertically(), exit = fadeOut() + shrinkVertically()) {
        Row(Modifier.clip(RoundedCornerShape(6.dp)).background(Rs.panel.copy(alpha = 0.88f)).padding(horizontal = 10.dp, vertical = 7.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            SpinningCookie(Rs.pick, size = 13.dp)
            Text(step?.second ?: "", Modifier.widthIn(max = 320.dp), fontSize = 12.sp, lineHeight = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
    val note = live.text("note")
    if (note.isNotEmpty()) Text(note, Modifier.clip(RoundedCornerShape(6.dp)).background(Color(0xE65A1F24)).padding(horizontal = 10.dp, vertical = 7.dp), fontSize = 12.sp, lineHeight = 15.sp, maxLines = 3, overflow = TextOverflow.Ellipsis)
}

/** This scene's moment, played over and over or held still. */
@Composable
private fun Clock(e: Editor) {
    if (e.live.list("scenes").isEmpty()) return
    val length = e.live.number("length").coerceAtLeast(0.1f)
    Row(Modifier.fillMaxWidth().height(36.dp).background(Rs.panel).padding(horizontal = 12.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
        Text(secs(e.live.number("time")), Modifier.widthIn(min = 38.dp), fontSize = 11.5.sp)
        Slim(e.live.number("time"), 0f..length, "The moment of the scene", Modifier.weight(1f), e.trying == null) { e.to.tell("live.seek", obj("time" to it)) }
        Text(secs(length), color = Rs.dim, fontSize = 11.5.sp)
    }
}

/** What the director has done, as Rustudio writes what happens. */
@Composable
private fun Output(e: Editor) {
    val lines = remember(e.s.log.size) {
        e.s.log.mapNotNull { l ->
            when (l.text("event")) {
                "calls" -> doing(l.text("tool"), l.optJSONObject("args")).second to Color(0xFF8FB4FF)
                "answered" -> if (l.optBoolean("ok")) null else l.text("text") to Color(0xFFFF8A8A)
                "says" -> l.text("text").trim().takeIf { it.isNotEmpty() }?.let { it to Rs.text }
                "failed" -> l.text("why") to Color(0xFFFF8A8A)
                "done" -> "The film is ready" to Color(0xFF7BD88F)
                else -> null
            }
        }
    }
    val scroll = rememberScrollState()
    LaunchedEffect(lines.size) { scroll.scrollTo(scroll.maxValue) }
    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(horizontal = 12.dp, vertical = 8.dp), Arrangement.spacedBy(3.dp)) {
        if (lines.isEmpty()) Text("What the director does is written here.", color = Rs.dim, fontSize = 12.sp)
        lines.takeLast(300).forEach { (text, ink) -> Text(text, color = ink, fontSize = 11.5.sp, lineHeight = 15.sp, fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace, maxLines = 4, overflow = TextOverflow.Ellipsis) }
    }
}
