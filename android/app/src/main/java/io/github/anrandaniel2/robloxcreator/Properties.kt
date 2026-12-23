package io.github.anrandaniel2.robloxcreator

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.DirectionsWalk
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveDropdownMenu
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveDropdownMenuItem
import org.json.JSONArray
import org.json.JSONObject
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

internal fun plain(v: Float): String = String.format(Locale.US, "%.2f", v).trimEnd('0').trimEnd('.').let { if (it == "-0") "0" else it }

internal fun rgb(c: JSONArray?): Color = if (c == null) Rs.text else Color(c.optInt(0), c.optInt(1), c.optInt(2))

/** Roblox's materials, then the textures this film has downloaded. */
internal fun materials(s: Studio): List<Pair<String, String>> =
    s.project.list("textures").filterNot(::sky).map { "texture:${it.text("id")}" to it.text("name") } + s.choices.optJSONArray("materials").strings().map { it to it }

/** Skies are kept with the textures; they have six faces. */
internal fun sky(t: JSONObject) = t.optJSONObject("maps")?.has("Bk") == true

/** Where a scene can play: the sets, the film's own maps, and imported places. */
internal fun places(s: Studio): List<Pair<String, String>> =
    s.choices.list("environments").sortedByDescending { it.optBoolean("own") }.map { it.text("id") to it.text("name") } + s.project.list("models").filter { it.optBoolean("environment") }.map { it.text("id") to it.text("name") }

/** What was taken hold of, or the scene when nothing is. */
@Composable
internal fun Properties(e: Editor) {
    val t = e.chosen
    val lineup = e.live.text("scene").isNotEmpty() && e.scene == null
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 12.dp)) {
        when {
            lineup -> Note("This is the line-up of the cast. The director is about to write the scenes; what stands in them can be changed here.")
            t != null -> key(t.text("id")) { Thing(e, t) }
            e.scene != null -> key(e.live.text("scene")) { Stage(e) }
            else -> Note("Nothing here yet.")
        }
    }
}

@Composable
private fun Thing(e: Editor, t: JSONObject) {
    val id = t.text("id")
    val kind = t.text("kind")
    fun edit(vararg c: Pair<String, Any?>) = e.s.work { api("live.edit", obj("id" to id, "edit" to obj(*c))) }
    val at = t.optJSONArray("at")
    val yaw = t.number("yaw")

    Section("Data") {
        val (icon, ink) = symbol(t)
        Line("Kind") {
            Icon(icon, null, Modifier.size(15.dp), tint = ink)
            Text(
                when (kind) { "part" -> "Part of the set"; "brick" -> "Part"; "object" -> if (t.optInt("parts") == 1) "Part" else "Object of ${t.optInt("parts")} parts"; else -> kind.replaceFirstChar { it.uppercase() } },
                Modifier.padding(start = 7.dp), fontSize = 12.5.sp,
            )
        }
        if (kind in listOf("object", "brick", "character")) Line("Name") { Field(t.text("name"), "Name", Modifier.weight(1f)) { if (it.isNotBlank()) edit("name" to it.trim()) } }
        else Line("Name") { Text(t.text("name"), fontSize = 12.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis) }
        if (t.has("text")) Line("Text") { Field(t.text("text"), "Text", Modifier.weight(1f)) { edit("text" to it) } }
        if (kind == "brick") Line("Belongs to") {
            Text(e.things.firstOrNull { it.text("id") == t.text("parent") }?.text("name") ?: "", Modifier.clip(RoundedCornerShape(4.dp)).clickable { e.select(t.text("parent")) }.padding(vertical = 6.dp), color = Rs.pick, fontSize = 12.5.sp)
        }
        if (kind == "object" && t.optInt("parts") > 1) Note("Touch it once more to take hold of a single part.")
    }
    Section("Transform") {
        if (at != null) Three("Position", at) { k, v -> edit("by" to arr(List(3) { if (it == k) v - at.optDouble(k) else 0.0 })) }
        val turn = t.optJSONArray("turn")
        val sole = kind == "object" && t.optInt("parts") == 1
        if (turn != null && !sole) Three("Rotation", turn) { k, v -> edit("angles" to arr(List(3) { if (it == k) v.toDouble() else turn.optDouble(it) })) }
        else Line("Turned") { Number(yaw, "Turned", Modifier.weight(1f), unit = "°") { edit("turn" to (it - yaw).toDouble()) } }
        val size = t.optJSONArray("size")
        if (size != null && (kind == "part" || kind == "brick" || sole)) Three("Size", size) { k, v -> if (v > 0) edit("size" to arr(List(3) { if (it == k) v.toDouble() else size.optDouble(it) })) }
        val scale = t.number("scale")
        if (t.has("scale") && scale > 0) Line("Scale") { Number(scale, "Scale", Modifier.weight(1f)) { if (it > 0) edit("scale" to (it / scale).toDouble()) } }
        t.optJSONArray("stretch")?.let { v -> if (!sole) Three("Stretch", v) { k, n -> if (n > 0) edit("stretch" to arr(List(3) { if (it == k) n.toDouble() else v.optDouble(it) })) } }
        t.optJSONArray("tilt")?.let { v ->
            Line("Leans") {
                Number(v.optDouble(0).toFloat(), "Leans around X", Modifier.weight(1f), "X" to Rs.axes[0], "°") { edit("tilt" to arr(listOf(it.toDouble(), v.optDouble(1)))) }
                Spacer(Modifier.width(6.dp))
                Number(v.optDouble(1).toFloat(), "Leans around Z", Modifier.weight(1f), "Z" to Rs.axes[2], "°") { edit("tilt" to arr(listOf(v.optDouble(0), it.toDouble()))) }
            }
        }
    }
    if (t.has("on")) Section("Held or worn", t.text("on").isNotEmpty()) {
        val cast = e.scene.list("cast").map { it.text("character") }
        val people = e.s.project.list("characters").filter { it.text("id") in cast }.map { it.text("id") to it.text("name") }
        Line("By") { Drop(t.text("on"), "Held by", listOf("" to "Nobody") + people, Modifier.weight(1f)) { edit("on" to it) } }
        if (t.text("on").isNotEmpty()) Line("Where") { Drop(t.text("hold"), "Where", e.s.choices.optJSONArray("holds").strings().map { it to it.replace('_', ' ') }, Modifier.weight(1f)) { edit("hold" to it) } }
    }
    if (t.has("color") || t.has("material") || t.has("transparency")) Section("Appearance") {
        val color = t.optJSONArray("color")
        if (color != null) {
            var open by remember { mutableStateOf(false) }
            Line("Color", { open = !open }) {
                Box(Modifier.size(20.dp).background(rgb(color), RoundedCornerShape(4.dp)).border(1.dp, Rs.line, RoundedCornerShape(4.dp)))
                Text("${color.optInt(0)}, ${color.optInt(1)}, ${color.optInt(2)}", Modifier.padding(start = 8.dp), fontSize = 12.5.sp)
            }
            AnimatedVisibility(open) { Box(Modifier.padding(horizontal = 12.dp, vertical = 6.dp)) { Swatches(color) { edit("color" to it) } } }
        }
        if (t.has("material")) Line("Material") {
            Drop(t.text("material"), "Material", materials(e.s), Modifier.weight(1f)) { edit("material" to it) }
            Tiny(Icons.Outlined.Texture, "More textures", Rs.dim) { e.find(Shelf.Textures) }
        }
        if (t.has("transparency")) Glide("Transparency", t.number("transparency"), 0f..1f) { edit("transparency" to it.toDouble()) }
        if (t.has("light")) Glide("Light", t.number("light"), 0f..60f) { edit("light" to it.toDouble()) }
        if (kind == "brick" || kind == "object" && t.optInt("parts") == 1) Line("Shape") { Drop(t.text("form"), "Shape", Shapes.map { it.first to it.second }, Modifier.weight(1f)) { edit("shape" to it) } }
    }
    if (t.has("solid") || t.has("anchored")) Section("Behavior") {
        if (t.has("solid")) Check("CanCollide", t.optBoolean("solid")) { edit("solid" to it) }
        if (t.has("anchored")) Check("Anchored", t.optBoolean("anchored")) { edit("anchored" to it) }
    }
    if (kind == "effect") Section("Timing") {
        Line("Starts") { Number(t.number("start"), "Starts", Modifier.weight(1f), unit = " s") { edit("start" to it.toDouble()) } }
        Line("Lasts") { Number(t.number("duration"), "Lasts", Modifier.weight(1f), unit = " s") { edit("duration" to it.toDouble()) } }
        if (t.has("every")) Line("Again after") { Number(t.number("every"), "Again after", Modifier.weight(1f), unit = " s") { edit("every" to it.toDouble()) } }
        if (t.text("on").isNotEmpty()) Note("Goes along with ${e.s.project.list("characters").firstOrNull { it.text("id") == t.text("on") }?.text("name") ?: t.text("on")}.")
    }
    if (kind == "character") {
        val who = id.removePrefix("character:")
        Events(e, "Animations", "animations", Icons.Outlined.Gesture, who)
        Events(e, "Walks and turns", "moves", Icons.AutoMirrored.Outlined.DirectionsWalk, who)
        Events(e, "Lines", "dialogue", Icons.Outlined.ChatBubbleOutline, who)
        Row(Modifier.padding(12.dp)) { Slab("Clothes and voice", Rs.tab) { e.s.page = Page.Cast } }
    }
    if (t.optBoolean("changed")) Row(Modifier.padding(12.dp)) { Slab("As the set has it", Rs.tab) { edit("reset" to true) } }
}

private data class Light(val name: String, val label: String, val usual: Float, val range: ClosedFloatingPointRange<Float>)

/** What `light.rs` can set, and how it is without. */
private val Lights = listOf(
    Light("brightness", "Sun", 2.4f, 0f..10f), Light("exposure", "Exposure", 0f, -3f..3f), Light("fog", "Fog", 0.28f, 0f..1f), Light("haze", "Haze", 1f, 0f..10f),
    Light("clouds", "Clouds", 0f, 0f..1f), Light("stars", "Stars", 3000f, 0f..5000f), Light("rays", "Sun rays", 0f, 0f..1f), Light("bloom", "Bloom", 0.35f, 0f..4f),
    Light("blur_far", "Far blur", 0f, 0f..1f), Light("contrast", "Contrast", 0f, -1f..2f), Light("saturation", "Saturation", 0f, -1f..2f),
)

/** The scene itself. */
@Composable
private fun Stage(e: Editor) {
    val stage = e.live.optJSONObject("stage") ?: return
    Section("Scene") {
        Line("Title") { Field(stage.text("title"), "Title", Modifier.weight(1f)) { e.stage("title" to it.trim()) } }
        Line("Place") { Drop(e.live.text("set"), "Place", places(e.s), Modifier.weight(1f)) { e.stage("environment" to it) } }
    }
    Section("Lighting") {
        Hour(e)
        Line("Mood") { Drop(stage.text("mood"), "Mood", e.s.choices.optJSONArray("moods").strings().map { it to it }, Modifier.weight(1f)) { e.stage("mood" to it) } }
    }
    val light = stage.optJSONObject("light") ?: JSONObject()
    fun set(name: String, v: Any?) = e.stage("light" to obj(name to v))
    Section("Sky and effects", light.length() > 0) {
        val skies = e.s.project.list("textures").filter(::sky).map { it.text("id") to it.text("name") }
        if (skies.isNotEmpty()) Line("Sky") { Drop(light.text("sky").ifEmpty { "default" }, "Sky", listOf("default" to "Roblox's own") + skies, Modifier.weight(1f)) { set("sky", it) } }
        Check("Shadows", light.optBoolean("shadows", true)) { set("shadows", it) }
        Lights.forEach { (name, label, usual, range) -> Glide(label, if (light.has(name)) light.number(name) else usual, range) { set(name, it.toDouble()) } }
        if (light.length() > 0) Row(Modifier.padding(12.dp)) { Slab("As the hour and mood have it", Rs.tab) { e.stage("light" to JSONObject().also { all -> light.keys().forEach { k -> all.put(k, JSONObject.NULL) } }) } }
    }
    Events(e, "Shots", "cameras", Icons.Outlined.Videocam)
    Events(e, "Lines", "dialogue", Icons.Outlined.ChatBubbleOutline)
    Events(e, "Sounds", "sounds", Icons.Outlined.MusicNote)
    Note("Touch something in the picture to change it.")
}

/** The hour of the day, seen in the picture as it is moved. */
@Composable
internal fun Hour(e: Editor) {
    val now = e.live.optJSONObject("stage")?.number("clock") ?: 12f
    Glide("Hour", now, 0f..24f, { "%d:%02d".format(it.toInt() % 24, ((it % 1) * 60).roundToInt().coerceAtMost(59)) }) { e.stage("clock" to it.toDouble()) }
}

/** What happens in the scene, one list of it; for one character, or everyone. */
@Composable
private fun Events(e: Editor, title: String, list: String, icon: ImageVector, who: String? = null) {
    val names = e.s.project.list("characters").associate { it.text("id") to it.text("name") }
    val all = e.scene.list(list).withIndex().filter { who == null || it.value.text("character") == who }.sortedBy { it.value.number("start") }
    Section(title, all.isNotEmpty(), { e.open(list, null) }) {
        all.forEach { (i, v) ->
            val what = when (list) {
                "animations" -> e.s.timeline?.optJSONObject("names")?.text("${v.optLong("animation_id")}")?.ifEmpty { null } ?: "Animation ${v.optLong("animation_id")}"
                "moves" -> if (v.has("to") && !v.isNull("to")) "Walks to ${v.text("to").replace('_', ' ')}" else "Turns"
                "dialogue" -> "“${v.text("text")}”"
                "sounds" -> v.text("sound").substringAfter('/').replace('_', ' ')
                else -> v.text("kind").replace('_', ' ') + if (v.text("subject").isNotEmpty()) ", ${names[v.text("subject")] ?: v.text("subject")}" else ""
            }
            Row(Modifier.fillMaxWidth().clickable { e.open(list, i) }.heightIn(min = 34.dp).padding(horizontal = 12.dp, vertical = 4.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                Icon(icon, null, Modifier.size(14.dp), tint = Rs.dim)
                Text(what, Modifier.weight(1f), fontSize = 12.5.sp, lineHeight = 16.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(secs(v.number("start")), color = Rs.dim, fontSize = 11.sp)
            }
        }
        if (all.isEmpty()) Note("None in this scene.")
    }
}

// The rows ---------------------------------------------------------------------

@Composable
private fun Section(title: String, unfolded: Boolean = true, onAdd: (() -> Unit)? = null, content: @Composable ColumnScope.() -> Unit) {
    var open by remember { mutableStateOf(unfolded) }
    Row(Modifier.fillMaxWidth().padding(top = 1.dp).background(Rs.dark).clickable { open = !open }.height(32.dp).padding(start = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(Icons.AutoMirrored.Outlined.KeyboardArrowRight, null, Modifier.size(16.dp).rotate(if (open) 90f else 0f), tint = Rs.dim)
        Text(title, Modifier.weight(1f).padding(start = 5.dp), fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
        if (onAdd != null) Box(Modifier.size(36.dp, 32.dp).clickable(onClick = onAdd), Alignment.Center) { Icon(Icons.Outlined.Add, "Add to ${title.lowercase()}", Modifier.size(16.dp), tint = Rs.dim) }
    }
    AnimatedVisibility(open) { Column(Modifier.fillMaxWidth().padding(vertical = 3.dp), content = content) }
}

@Composable
private fun Line(name: String, onClick: (() -> Unit)? = null, content: @Composable RowScope.() -> Unit) {
    Row(Modifier.fillMaxWidth().then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier).heightIn(min = 36.dp).padding(start = 12.dp, end = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(name, Modifier.width(84.dp), color = Rs.dim, fontSize = 12.5.sp, maxLines = 1)
        content()
    }
}

@Composable
internal fun Note(text: String) = Text(text, Modifier.padding(horizontal = 12.dp, vertical = 8.dp), color = Rs.dim, fontSize = 12.sp, lineHeight = 16.sp)

/** X, Y and Z in the colours of their arrows. */
@Composable
private fun Three(name: String, v: JSONArray, onChange: (Int, Float) -> Unit) {
    Column(Modifier.fillMaxWidth().padding(start = 12.dp, end = 10.dp, bottom = 4.dp)) {
        Text(name, Modifier.padding(vertical = 3.dp), color = Rs.dim, fontSize = 12.5.sp)
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf("X", "Y", "Z").forEachIndexed { k, axis -> Number(v.optDouble(k, 0.0).toFloat(), "$name $axis", Modifier.weight(1f), axis to Rs.axes[k]) { onChange(k, it) } }
        }
    }
}

@Composable
private fun Number(value: Float, what: String, modifier: Modifier = Modifier, mark: Pair<String, Color>? = null, unit: String = "", onChange: (Float) -> Unit) =
    Field(plain(value), what, modifier, mark, unit, true) { it.replace(',', '.').toFloatOrNull()?.let { v -> if (abs(v - value) > 0.004f) onChange(v) } }

/** A field that says what it has when it is left. */
@Composable
private fun Field(value: String, what: String, modifier: Modifier = Modifier, mark: Pair<String, Color>? = null, unit: String = "", number: Boolean = false, onDone: (String) -> Unit) {
    val focus = LocalFocusManager.current
    var text by remember(value) { mutableStateOf(value) }
    BasicTextField(
        text, { text = it }, modifier.onFocusLost { if (text != value) { onDone(text); if (number) text = value } }.semantics { contentDescription = what },
        singleLine = true, textStyle = TextStyle(Rs.text, 12.5.sp), cursorBrush = SolidColor(Rs.pick),
        keyboardOptions = KeyboardOptions(keyboardType = if (number) KeyboardType.Decimal else KeyboardType.Text, imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { focus.clearFocus() }),
        decorationBox = { field ->
            Row(Modifier.fillMaxWidth().height(30.dp).background(Rs.bar, RoundedCornerShape(5.dp)).border(1.dp, Rs.line, RoundedCornerShape(5.dp)).padding(horizontal = 7.dp), Arrangement.spacedBy(5.dp), Alignment.CenterVertically) {
                if (mark != null) Text(mark.first, color = mark.second, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                Box(Modifier.weight(1f)) { field() }
                if (unit.isNotEmpty()) Text(unit.trim(), color = Rs.dim, fontSize = 11.sp)
            }
        },
    )
}

@Composable
private fun Drop(value: String, what: String, options: List<Pair<String, String>>, modifier: Modifier = Modifier, onChange: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box(modifier) {
        Row(Modifier.fillMaxWidth().height(30.dp).clip(RoundedCornerShape(5.dp)).background(Rs.bar).border(1.dp, Rs.line, RoundedCornerShape(5.dp)).clickable(onClickLabel = what) { open = true }.padding(start = 8.dp, end = 3.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(options.firstOrNull { it.first == value }?.second ?: value, Modifier.weight(1f), fontSize = 12.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Icon(Icons.Outlined.ArrowDropDown, null, Modifier.size(18.dp), tint = Rs.dim)
        }
        ExpressiveDropdownMenu(open, { open = false }) {
            options.forEach { (v, name) -> ExpressiveDropdownMenuItem({ Text(name) }, { open = false; if (v != value) onChange(v) }, trailingIcon = if (v == value) ({ Icon(Icons.Outlined.Check, null) }) else null) }
        }
    }
}

@Composable
private fun Check(name: String, on: Boolean, onChange: (Boolean) -> Unit) = Line(name, { onChange(!on) }) {
    Spacer(Modifier.weight(1f))
    Switch(on, onChange, Modifier.scale(0.7f).height(30.dp).semantics { contentDescription = name })
}

/** A slider that tells its value when it is let go. */
@Composable
private fun Glide(name: String, value: Float, range: ClosedFloatingPointRange<Float>, show: (Float) -> String = ::plain, onChange: (Float) -> Unit) {
    var held by remember { mutableStateOf<Float?>(null) }
    LaunchedEffect(value) { held = null }
    Row(Modifier.fillMaxWidth().height(36.dp).padding(start = 12.dp, end = 10.dp), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
        Text(name, Modifier.width(78.dp), color = Rs.dim, fontSize = 12.5.sp, maxLines = 1)
        Slim(held ?: value, range, name, Modifier.weight(1f), onDone = { held?.let { onChange((it * 100).roundToInt() / 100f) } }) { held = it }
        Text(show(held ?: value), Modifier.width(36.dp), fontSize = 12.sp, maxLines = 1)
    }
}

private val Paints = listOf(
    0xF2F3F3, 0xA3A2A5, 0x636466, 0x1B2A35, 0x111111, 0x694028, 0xA0703C, 0xD7C59A,
    0xC4281C, 0xE8683D, 0xE8A33D, 0xF5CD30, 0xF7E98A, 0xFF98DC, 0xD6457F, 0x923978,
    0x6B3FA0, 0x4354C4, 0x0D69AC, 0x6E99CA, 0x9FD7F0, 0x12A5A5, 0x4B974B, 0x27462D,
)

/** Colours to tap, and one's own as six digits. */
@Composable
internal fun Swatches(now: JSONArray?, onPick: (JSONArray) -> Unit) {
    fun parts(k: Int) = arr(listOf(k shr 16 and 255, k shr 8 and 255, k and 255))
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Paints.chunked(8).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                row.forEach { k ->
                    val on = now != null && parts(k).toString() == now.toString()
                    Box(Modifier.weight(1f).aspectRatio(1f).clip(RoundedCornerShape(5.dp)).background(Color(0xFF000000L or k.toLong())).border(if (on) 2.dp else 1.dp, if (on) Rs.pick else Rs.line, RoundedCornerShape(5.dp)).clickable(onClickLabel = "Paint it") { onPick(parts(k)) })
                }
            }
        }
        val hex = if (now == null) "" else "%02X%02X%02X".format(now.optInt(0), now.optInt(1), now.optInt(2))
        Field(hex, "Color as six digits", Modifier.fillMaxWidth(), "#" to Rs.dim) { it.trim().removePrefix("#").takeIf { h -> h.length == 6 }?.toIntOrNull(16)?.let { k -> onPick(parts(k)) } }
    }
}
