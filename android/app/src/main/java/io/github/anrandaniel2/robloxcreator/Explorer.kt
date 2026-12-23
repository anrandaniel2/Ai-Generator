package io.github.anrandaniel2.robloxcreator

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject

/** A thing's picture, in the colour of its kind. */
internal fun symbol(t: JSONObject): Pair<ImageVector, Color> = when (t.text("kind")) {
    "character" -> Icons.Outlined.Person to Rs.person
    "model" -> Icons.Outlined.Category to Rs.model
    "effect" -> Icons.Outlined.AutoAwesome to Rs.effect
    "object" -> Icons.Outlined.ViewInAr to Rs.part
    else -> (Shapes.firstOrNull { it.first == t.text("form") }?.third ?: Icons.Outlined.CropSquare) to if (t.text("kind") == "brick") Rs.part else Rs.dim
}

/** One line of the tree. A folder has no thing. */
private class Leaf(val key: String, val name: String, val depth: Int, val thing: JSONObject?, val opens: Boolean, val icon: ImageVector? = null, val ink: Color = Rs.dim, val count: Int = 0)

/** A folder for each kind; the set by the names of its parts; objects with theirs. */
private fun tree(things: List<JSONObject>, open: Set<String>, find: String, set: String): List<Leaf> {
    if (find.isNotBlank()) return things.filter { it.text("name").contains(find.trim(), true) }.map { Leaf(it.text("id"), it.text("name"), 0, it, false) }
    val out = ArrayList<Leaf>()
    val bricks = things.filter { it.text("kind") == "brick" }.groupBy { it.text("parent") }
    fun folder(key: String, name: String, icon: ImageVector, ink: Color, inside: List<JSONObject>, each: (JSONObject) -> Unit) {
        if (inside.isEmpty()) return
        out += Leaf(key, name, 0, null, true, icon, ink, inside.size)
        if (key in open) inside.forEach(each)
    }
    fun of(kind: String) = things.filter { it.text("kind") == kind }
    folder("/cast", "Characters", Icons.Outlined.Groups, Rs.person, of("character")) { out += Leaf(it.text("id"), it.text("name"), 1, it, false) }
    folder("/objects", "Objects", Icons.Outlined.ViewInAr, Rs.part, of("object")) { o ->
        val id = o.text("id")
        // An object of one part is that part.
        val parts = bricks[id].orEmpty().takeIf { it.size > 1 }.orEmpty()
        out += Leaf(id, o.text("name"), 1, o, parts.isNotEmpty())
        if (id in open) parts.forEach { out += Leaf(it.text("id"), it.text("name"), 2, it, false) }
    }
    folder("/models", "Models", Icons.Outlined.Category, Rs.model, of("model")) { out += Leaf(it.text("id"), it.text("name"), 1, it, false) }
    folder("/effects", "Effects", Icons.Outlined.AutoAwesome, Rs.effect, of("effect")) { out += Leaf(it.text("id"), it.text("name"), 1, it, false) }
    val pieces = of("part")
    if (pieces.isNotEmpty()) {
        out += Leaf("/set", set, 0, null, true, Icons.Outlined.Landscape, Rs.nature, pieces.size)
        if ("/set" in open) pieces.groupBy { group(it) }.forEach { (name, list) ->
            if (list.size == 1) out += Leaf(list[0].text("id"), list[0].text("name"), 1, list[0], false)
            else {
                val key = "/set/$name"
                out += Leaf(key, name, 1, null, true, Icons.Outlined.FolderOpen, Color(0xFFD9B36A), list.size)
                if (key in open) list.forEach { out += Leaf(it.text("id"), it.text("name"), 2, it, false) }
            }
        }
    }
    return out
}

private fun group(t: JSONObject) = t.text("name").replace(Regex("[ _]?\\d+$"), "").ifEmpty { t.text("name") }

/** Everybody and everything in the scene, as a tree. */
@Composable
internal fun Explorer(e: Editor) {
    var find by remember { mutableStateOf("") }
    var open by remember { mutableStateOf(setOf("/cast", "/objects", "/models", "/effects")) }
    val chosen = e.chosen?.text("id") ?: ""
    val set = places(e.s).firstOrNull { it.first == e.live.text("set") }?.second ?: "Set"
    val rows = remember(e.things, open, find, set) { tree(e.things, open, find, set) }
    val list = rememberLazyListState()
    // What is taken hold of in the picture is found here too.
    LaunchedEffect(chosen, e.things) {
        val t = e.things.firstOrNull { it.text("id") == chosen } ?: return@LaunchedEffect
        val way = when (t.text("kind")) {
            "character" -> listOf("/cast")
            "object" -> listOf("/objects")
            "brick" -> listOf("/objects", t.text("parent"))
            "model" -> listOf("/models")
            "effect" -> listOf("/effects")
            else -> listOf("/set", "/set/${group(t)}")
        }
        open = open + way
    }
    LaunchedEffect(chosen, rows.size) {
        val i = rows.indexOfFirst { it.key == chosen }
        val seen = list.layoutInfo.visibleItemsInfo
        if (i >= 0 && seen.none { it.index == i } && !list.isScrollInProgress) list.scrollToItem((i - 2).coerceAtLeast(0))
    }
    Column(Modifier.fillMaxSize()) {
        Filter(find, { find = it }, "Search the scene")
        LazyColumn(Modifier.weight(1f), list) {
            items(rows.size, key = { rows[it].key }) { i ->
                val r = rows[i]
                val on = r.thing != null && r.key == chosen
                val (icon, ink) = r.thing?.let(::symbol) ?: (r.icon!! to r.ink)
                fun fold() { open = if (r.key in open) open - r.key else open + r.key }
                Row(
                    Modifier.fillMaxWidth().height(32.dp).padding(horizontal = 4.dp).background(if (on) Rs.picked else Color.Transparent, RoundedCornerShape(4.dp))
                        .clickable { if (r.thing == null) fold() else e.select(r.key, true) }.padding(start = (r.depth * 14).dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (r.opens) {
                        val turn by animateFloatAsState(if (r.key in open) 90f else 0f, label = "fold")
                        Box(Modifier.size(26.dp, 32.dp).clickable { fold() }, Alignment.Center) { Icon(Icons.AutoMirrored.Outlined.KeyboardArrowRight, if (r.key in open) "Fold ${r.name}" else "Unfold ${r.name}", Modifier.size(16.dp).rotate(turn), tint = Rs.dim) }
                    } else Spacer(Modifier.width(26.dp))
                    Icon(icon, null, Modifier.size(16.dp), tint = ink)
                    Text(r.name, Modifier.weight(1f).padding(horizontal = 7.dp), fontSize = 12.5.sp, lineHeight = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    if (r.count > 0) Text("${r.count}", Modifier.padding(end = 10.dp), color = Rs.dim, fontSize = 11.sp)
                }
            }
            if (rows.isEmpty()) item { Text(if (e.things.isEmpty()) "Nothing here yet." else "Nothing by that name.", Modifier.padding(14.dp), color = Rs.dim, fontSize = 12.5.sp) }
        }
    }
}

/** A narrow search field, as above Rustudio's lists. */
@Composable
internal fun Filter(value: String, onChange: (String) -> Unit, hint: String, onSearch: (() -> Unit)? = null) {
    val focus = androidx.compose.ui.platform.LocalFocusManager.current
    BasicTextField(
        value, onChange, Modifier.fillMaxWidth().padding(8.dp).semantics { contentDescription = hint }, singleLine = true, textStyle = TextStyle(Rs.text, 13.sp), cursorBrush = SolidColor(Rs.pick),
        keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(imeAction = androidx.compose.ui.text.input.ImeAction.Search),
        keyboardActions = androidx.compose.foundation.text.KeyboardActions(onSearch = { focus.clearFocus(); onSearch?.invoke() }),
        decorationBox = { field ->
            Row(Modifier.fillMaxWidth().height(34.dp).background(Rs.bar, RoundedCornerShape(6.dp)).padding(start = 9.dp), Arrangement.spacedBy(7.dp), Alignment.CenterVertically) {
                Icon(Icons.Outlined.Search, null, Modifier.size(15.dp), tint = Rs.dim)
                Box(Modifier.weight(1f)) {
                    if (value.isEmpty()) Text(hint, color = Rs.dim, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    field()
                }
                if (value.isNotEmpty()) Box(Modifier.size(34.dp).clickable { onChange("") }, Alignment.Center) { Icon(Icons.Outlined.Close, "Clear the search", Modifier.size(14.dp), tint = Rs.dim) }
            }
        },
    )
}
