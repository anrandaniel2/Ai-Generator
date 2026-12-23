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
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.RotateRight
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
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveDropdownMenu
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveDropdownMenuItem
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveIconButton
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveListRow
import io.github.anrandaniel2.robloxcreator.aether.SpinningCookie
import io.github.anrandaniel2.robloxcreator.aether.TextButton
import io.github.anrandaniel2.robloxcreator.aether.expressiveSpatialSpec
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.hypot
import kotlin.math.roundToInt

/**
 * What the fingers do, in order, as calls to the Rust side. When they are
 * faster than it, movements still waiting become one.
 */
private class Fingers(private val s: Studio) {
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
 * The film in Rustudio's engine while it is being made. A camera of one's own
 * goes anywhere in it, and whatever stands there can be taken hold of. All of
 * that is worked out in Rust (`director/src/view.rs`); this only passes on
 * what the fingers do and shows what comes back.
 */
@Composable
fun LiveView(s: Studio, wide: Boolean) {
    val fingers = remember { Fingers(s) }
    LaunchedEffect(Unit) { fingers.run() }
    val ready = s.phase !in listOf("", "starting", "installing", "failed")
    DisposableEffect(ready) {
        if (ready) s.work { s.watchLive(true) }
        onDispose { if (ready) s.work { s.watchLive(false) } }
    }
    val live = s.live ?: JSONObject()
    val chosen = live.optJSONObject("selected")
    var things by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    LaunchedEffect(live.optInt("revision"), live.text("scene"), s.live != null) {
        if (s.live != null) things = runCatching { (api("live.list") as JSONArray).objects() }.getOrDefault(emptyList())
    }
    val film = live.optBoolean("film")
    BoxWithConstraints(Modifier.fillMaxSize().padding(if (wide) 8.dp else 0.dp).navigationBarsPadding().clip(RoundedCornerShape(if (wide) 20.dp else 0.dp)).background(Color.Black)) {
        val side = wide && maxWidth > 480.dp
        val roomy = maxWidth > 760.dp
        var listing by remember(roomy) { mutableStateOf(roomy) }
        // The picture is drawn anew for a new size once the size has settled.
        val shape = maxWidth.value / maxHeight.value.coerceAtLeast(1f)
        var size by remember { mutableStateOf(pictureSize(shape)) }
        LaunchedEffect(shape) {
            delay(250)
            size = pictureSize(shape)
        }
        EngineView(s, size.width, size.height, Modifier.fillMaxSize().semantics { contentDescription = "The film being made" }.camera(fingers))
        if (s.live == null || live.list("scenes").isEmpty()) Waiting(s, ready)

        // What is on show, along the top
        Row(Modifier.align(Alignment.TopStart).fillMaxWidth().padding(10.dp), Arrangement.spacedBy(8.dp), Alignment.Top) {
            Column(Modifier.weight(1f), Arrangement.spacedBy(8.dp)) {
                Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
                    ScenePill(s, live)
                    Pill(if (film) "Film's camera" else "Free camera", if (film) Icons.Outlined.Videocam else Icons.Outlined.ControlCamera, film) { fingers.tell("live.set", obj("film" to !film)) }
                    if (s.directing) Pill("Follow the director", Icons.Outlined.TrackChanges, live.optBoolean("follow")) { fingers.tell("live.set", obj("follow" to !live.optBoolean("follow"))) }
                }
                Doing(s, live)
            }
            Round(Icons.Outlined.ViewList, "What is in the scene", listing) { listing = !listing }
            Round(Icons.Outlined.GridOn, if (live.optBoolean("snap")) "Move freely" else "Move in steps", live.optBoolean("snap")) { fingers.tell("live.set", obj("snap" to !live.optBoolean("snap"))) }
        }

        val panel: @Composable (Modifier) -> Unit = { m ->
            var last by remember { mutableStateOf<JSONObject?>(null) }
            if (chosen != null) last = chosen
            AnimatedVisibility(
                chosen != null && (side || !listing), m,
                enter = slideInVertically(expressiveSpatialSpec()) { it / 2 } + fadeIn(), exit = slideOutVertically { it / 2 } + fadeOut(),
            ) { last?.let { Chosen(s, it, live) } }
        }
        Column(Modifier.align(Alignment.BottomStart).fillMaxWidth().padding(10.dp), Arrangement.spacedBy(8.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Bottom) {
                if (!film && live.text("scene").isNotEmpty()) Stick(fingers)
                Spacer(Modifier.weight(1f))
                if (side) Column(Modifier.width(300.dp), Arrangement.spacedBy(8.dp)) {
                    AnimatedVisibility(listing && (roomy || chosen == null), enter = fadeIn() + expandVertically(expressiveSpatialSpec()), exit = fadeOut() + shrinkVertically()) {
                        Things(s, things, chosen, fingers, Modifier.heightIn(max = 260.dp))
                    }
                    panel(Modifier)
                }
            }
            if (!side) {
                AnimatedVisibility(listing, enter = expandVertically(expressiveSpatialSpec()) + fadeIn(), exit = shrinkVertically() + fadeOut()) {
                    Things(s, things, chosen, fingers, Modifier.heightIn(max = 300.dp))
                }
                panel(Modifier)
            }
            Clock(s, live, fingers)
        }
    }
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

private val Smoke = Color(0xCC101312)

@Composable
private fun Pill(text: String, icon: ImageVector, on: Boolean, onClick: () -> Unit) {
    val fill by animateColorAsState(if (on) MaterialTheme.colorScheme.primary else Smoke, label = "pill")
    val ink = if (on) MaterialTheme.colorScheme.onPrimary else Color.White
    Row(
        Modifier.clip(CircleShape).background(fill).clickable(onClick = onClick).semantics { stateDescription = if (on) "on" else "off" }.heightIn(min = 40.dp).padding(start = 12.dp, end = 15.dp),
        Arrangement.spacedBy(7.dp), Alignment.CenterVertically,
    ) {
        Icon(icon, null, Modifier.size(17.dp), tint = ink)
        Text(text, style = MaterialTheme.typography.labelLarge, color = ink, maxLines = 1)
    }
}

@Composable
private fun Round(icon: ImageVector, what: String, on: Boolean, size: Dp = 40.dp, onClick: () -> Unit) {
    val fill by animateColorAsState(if (on) MaterialTheme.colorScheme.primary else Smoke, label = "round")
    ExpressiveIconButton(onClick, Modifier.size(size), colors = IconButtonDefaults.iconButtonColors(fill, if (on) MaterialTheme.colorScheme.onPrimary else Color.White), preserveFill = true) {
        Icon(icon, what, Modifier.size(19.dp))
    }
}

@Composable
private fun ScenePill(s: Studio, live: JSONObject) {
    var open by remember { mutableStateOf(false) }
    val scenes = live.list("scenes")
    if (scenes.isEmpty()) return
    val now = scenes.indexOfFirst { it.text("id") == live.text("scene") }
    Box {
        Pill(scenes.getOrNull(now)?.text("title") ?: "Scene", Icons.Outlined.Movie, false) { open = true }
        ExpressiveDropdownMenu(open, { open = false }) {
            scenes.forEachIndexed { i, sc ->
                ExpressiveDropdownMenuItem({ Text(sc.text("title")) }, { open = false; s.work { api("live.scene", obj("id" to sc.text("id"))) } }, trailingIcon = if (i == now) ({ Icon(Icons.Outlined.Check, null) }) else null)
            }
        }
    }
}

/** The director's last step, and what couldn't be shown. */
@Composable
private fun Doing(s: Studio, live: JSONObject) {
    val step = if (s.directing) s.log.lastOrNull { it.text("event") == "calls" }?.let { doing(it.text("tool"), it.optJSONObject("args")) } else null
    AnimatedVisibility(step != null, enter = fadeIn() + expandVertically(), exit = fadeOut() + shrinkVertically()) {
        Row(Modifier.clip(CircleShape).background(Smoke).padding(horizontal = 12.dp, vertical = 8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            SpinningCookie(MaterialTheme.colorScheme.primary, size = 13.dp)
            Text(step?.second ?: "", Modifier.widthIn(max = 320.dp), color = Color.White, style = MaterialTheme.typography.labelMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
    val note = live.text("note")
    if (note.isNotEmpty()) Text(note, Modifier.clip(RoundedCornerShape(14.dp)).background(MaterialTheme.colorScheme.errorContainer).padding(horizontal = 12.dp, vertical = 8.dp), MaterialTheme.colorScheme.onErrorContainer, style = MaterialTheme.typography.labelMedium, maxLines = 3, overflow = TextOverflow.Ellipsis)
}

/** Walks the camera: a stick for along the ground, and up and down beside it. */
@Composable
private fun Stick(to: Fingers) {
    val far = 38.dp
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
            Modifier.size(108.dp).clip(CircleShape).background(Smoke.copy(alpha = 0.55f)).border(1.dp, Color.White.copy(alpha = 0.25f), CircleShape)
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
                }.size(44.dp).background(if (held) MaterialTheme.colorScheme.primary else Color.White.copy(alpha = 0.7f), CircleShape),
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
        Modifier.size(44.dp).clip(CircleShape).background(if (down) MaterialTheme.colorScheme.primary else Smoke.copy(alpha = 0.55f)).border(1.dp, Color.White.copy(alpha = 0.25f), CircleShape)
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

/** This scene's moment, played over and over or held still. */
@Composable
private fun Clock(s: Studio, live: JSONObject, to: Fingers) {
    if (live.list("scenes").isEmpty()) return
    val length = live.number("length").coerceAtLeast(0.1f)
    val playing = s.engine.optBoolean("playing")
    Row(Modifier.fillMaxWidth().clip(CircleShape).background(Smoke).padding(end = 14.dp), verticalAlignment = Alignment.CenterVertically) {
        ExpressiveIconButton({ if (playing) s.pause() else s.resume() }) { Icon(if (playing) Icons.Outlined.Pause else Icons.Outlined.PlayArrow, if (playing) "Hold still" else "Go on", tint = Color.White) }
        Slider(live.number("time").coerceIn(0f, length), { to.tell("live.seek", obj("time" to it)) }, Modifier.weight(1f), valueRange = 0f..length)
        Text("${secs(live.number("time"))} / ${secs(length)}", Modifier.padding(start = 10.dp), color = Color.White, style = MaterialTheme.typography.labelMedium)
    }
}

private fun symbol(kind: String) = when (kind) {
    "character" -> Icons.Outlined.Person
    "object" -> Icons.Outlined.ViewInAr
    "model" -> Icons.Outlined.Category
    else -> Icons.Outlined.Weekend
}

/** Everybody and everything in the scene. */
@Composable
private fun Things(s: Studio, things: List<JSONObject>, chosen: JSONObject?, to: Fingers, modifier: Modifier) {
    val scheme = MaterialTheme.colorScheme
    var find by remember { mutableStateOf("") }
    Surface(modifier, RoundedCornerShape(24.dp), scheme.surfaceContainerLow.copy(alpha = 0.96f), scheme.onSurface) {
        Column(Modifier.padding(10.dp), Arrangement.spacedBy(8.dp)) {
            Search(find, { find = it }, "Find in this scene")
            val found = things.filter { find.isBlank() || it.text("name").contains(find.trim(), true) }
            val list = rememberLazyListState()
            // Who joins goes to the top, and is seen.
            LaunchedEffect(things.size) { if (!list.isScrollInProgress) list.scrollToItem(0) }
            LazyColumn(Modifier.weight(1f, false), list, verticalArrangement = Arrangement.spacedBy(2.dp)) {
                items(found.size, key = { found[it].text("id") }) { i ->
                    val t = found[i]
                    ExpressiveListRow(
                        i, found.size, t.text("name"), Modifier.animateItem(), selected = t.text("id") == chosen?.text("id"), dense = true,
                        onClick = { to.tell("live.select", obj("id" to t.text("id"), "go" to true)) },
                        leading = { Icon(symbol(t.text("kind")), null, Modifier.size(18.dp), tint = scheme.onSurfaceVariant) },
                    )
                }
                if (found.isEmpty()) item { Quiet(if (things.isEmpty()) "Nothing here yet." else "Nothing by that name.", Modifier.padding(12.dp)) }
            }
        }
    }
}

private val Paints = listOf(0xF2F3F3, 0x1B2A35, 0xC4281C, 0xE8A33D, 0xF5CD30, 0x4B974B, 0x0D69AC, 0x6E99CA, 0x923978, 0x694028, 0xA3A2A5, 0xFF98DC)

/** What was taken hold of, and all that can be changed about it. */
@Composable
private fun Chosen(s: Studio, t: JSONObject, live: JSONObject) {
    val scheme = MaterialTheme.colorScheme
    val id = t.text("id")
    var more by remember(id) { mutableStateOf(false) }
    fun edit(vararg e: Pair<String, Any?>) = s.work { api("live.edit", obj("edit" to obj(*e))) }
    val lineup = live.text("scene").isNotEmpty() && s.scenes.none { it.text("id") == live.text("scene") }
    Surface(Modifier.fillMaxWidth(), RoundedCornerShape(24.dp), scheme.surfaceContainerLow.copy(alpha = 0.96f), scheme.onSurface) {
        Column(Modifier.heightIn(max = 380.dp).verticalScroll(rememberScrollState()).padding(12.dp), Arrangement.spacedBy(10.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Box(Modifier.size(36.dp).background(scheme.primaryContainer, RoundedCornerShape(12.dp)), Alignment.Center) { Icon(symbol(t.text("kind")), null, Modifier.size(19.dp), tint = scheme.onPrimaryContainer) }
                Column(Modifier.weight(1f)) {
                    Text(t.text("name"), style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(if (lineup) "In the line-up; not placed yet" else "Drag it, or pull its arrows and ring", style = MaterialTheme.typography.labelSmall, color = scheme.onSurfaceVariant, maxLines = 2)
                }
                ExpressiveIconButton({ s.work { api("live.select", obj("id" to id, "go" to true)) } }) { Icon(Icons.Outlined.CenterFocusStrong, "Look at it", Modifier.size(19.dp)) }
                ExpressiveIconButton({ s.work { api("live.select", obj("id" to "")) } }) { Icon(Icons.Outlined.Close, "Let go", Modifier.size(19.dp)) }
            }
            if (lineup) return@Column
            Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(6.dp)) {
                Act(Icons.Outlined.RotateLeft, "Turn left") { edit("turn" to -15) }
                Act(Icons.AutoMirrored.Outlined.RotateRight, "Turn right") { edit("turn" to 15) }
                if (!id.startsWith("model")) {
                    Act(Icons.Outlined.ZoomOutMap, "Bigger") { edit("scale" to 1.1) }
                    Act(Icons.Outlined.ZoomInMap, "Smaller") { edit("scale" to 1 / 1.1) }
                }
                if (id.startsWith("object") || id.startsWith("model")) Act(Icons.Outlined.ContentCopy, "Copy") { edit("duplicate" to true) }
                if (t.optBoolean("changed")) Act(Icons.Outlined.RestartAlt, "As it was") { edit("reset" to true) }
                Act(Icons.Outlined.DeleteOutline, "Remove") { edit("delete" to true) }
            }
            val color = t.optJSONArray("color")
            if (color != null) Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
                Paints.forEach { k ->
                    val rgb = listOf(k shr 16 and 255, k shr 8 and 255, k and 255)
                    val on = rgb.withIndex().all { (i, v) -> color.optInt(i) == v }
                    Box(
                        Modifier.size(34.dp).clip(CircleShape).background(Color(0xFF000000L or k.toLong())).border(if (on) 3.dp else 1.dp, if (on) scheme.primary else scheme.outlineVariant, CircleShape)
                            .clickable(onClickLabel = "Paint it") { edit("color" to arr(rgb)) },
                    )
                }
            }
            TextButton({ more = !more }) {
                Text(if (more) "Less" else "Exact values")
                Icon(if (more) Icons.Outlined.KeyboardArrowUp else Icons.Outlined.KeyboardArrowDown, null, Modifier.size(18.dp))
            }
            AnimatedVisibility(more, enter = expandVertically(expressiveSpatialSpec()) + fadeIn(), exit = shrinkVertically() + fadeOut()) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    val at = t.optJSONArray("at")
                    if (at != null) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf("Across", "Up", "Along").forEachIndexed { k, name ->
                            val was = at.optDouble(k, 0.0)
                            NumberField(name, was.toFloat(), { v -> edit("by" to arr(List(3) { if (it == k) v - was else 0.0 })) }, Modifier.weight(1f))
                        }
                    }
                    NumberField("Turned", t.number("yaw"), { v -> edit("turn" to v - t.number("yaw")) }, Modifier.fillMaxWidth(), "°")
                    if (t.has("material")) Choice("Material", t.text("material"), s.choices.optJSONArray("materials").strings().map { it to it }, { edit("material" to it) }, Modifier.fillMaxWidth())
                    if (t.has("text")) {
                        var words by remember(id, t.text("text")) { mutableStateOf(t.text("text")) }
                        OutlinedTextField(words, { words = it }, Modifier.fillMaxWidth().onFocusLost { if (words != t.text("text")) edit("text" to words) }, label = { Text("What it says") })
                    }
                    if (!id.startsWith("part") && !id.startsWith("model")) {
                        var name by remember(id, t.text("name")) { mutableStateOf(t.text("name")) }
                        OutlinedTextField(name, { name = it }, Modifier.fillMaxWidth().onFocusLost { if (name.isNotBlank() && name != t.text("name")) edit("name" to name.trim()) }, label = { Text("Name") }, singleLine = true)
                    }
                }
            }
        }
    }
}

@Composable
private fun Act(icon: ImageVector, text: String, onClick: () -> Unit) {
    Column(
        Modifier.clip(RoundedCornerShape(16.dp)).background(MaterialTheme.colorScheme.surfaceContainerHigh).clickable(onClick = onClick).widthIn(min = 68.dp).padding(horizontal = 10.dp, vertical = 8.dp),
        Arrangement.spacedBy(3.dp), Alignment.CenterHorizontally,
    ) {
        Icon(icon, null, Modifier.size(19.dp))
        Text(text, style = MaterialTheme.typography.labelSmall, maxLines = 1)
    }
}
