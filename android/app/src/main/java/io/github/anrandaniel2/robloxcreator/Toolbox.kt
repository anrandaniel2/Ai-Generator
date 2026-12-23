package io.github.anrandaniel2.robloxcreator

import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.painter.BitmapPainter
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.imageResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.anrandaniel2.robloxcreator.aether.SpinningCookie
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

internal enum class Shelf(val title: String) { Scenery("Scenery"), Effects("Effects"), Textures("Textures"), Models("Models") }

/** Pictures by address; what was seen lately stays. */
private object Pictures {
    private val kept = LruCache<String, ImageBitmap>(160)

    suspend fun of(url: String): ImageBitmap? = kept[url] ?: runCatching {
        withContext(Dispatchers.IO) {
            val c = URL(url).openConnection() as HttpURLConnection
            c.setRequestProperty("User-Agent", "RobloxCreator/0.4")
            c.connectTimeout = 15000
            c.readTimeout = 20000
            c.inputStream.use { BitmapFactory.decodeStream(it) }.asImageBitmap()
        }
    }.getOrNull()?.also { kept.put(url, it) }
}

@Composable
private fun Picture(url: String, modifier: Modifier) {
    val picture by produceState<ImageBitmap?>(null, url) { value = if (url.startsWith("https://")) Pictures.of(url) else null }
    Box(modifier.background(Rs.alt)) { picture?.let { Image(it, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop) } }
}

/** Everything that can be put into the scene: scenery, effects, textures and models. */
@Composable
internal fun Toolbox(e: Editor) {
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().height(36.dp).padding(horizontal = 6.dp)) {
            Shelf.entries.forEach { d ->
                val on = d == e.shelf
                Column(Modifier.weight(1f).fillMaxHeight().clickable { e.shelf = d }.semantics { stateDescription = if (on) "open" else "" }, Arrangement.SpaceBetween, Alignment.CenterHorizontally) {
                    Spacer(Modifier.height(2.dp))
                    Text(d.title, color = if (on) Rs.text else Rs.dim, fontSize = 12.5.sp, fontWeight = if (on) FontWeight.Medium else FontWeight.Normal, maxLines = 1)
                    Box(Modifier.fillMaxWidth(0.7f).height(2.dp).background(if (on) Rs.pick else Color.Transparent))
                }
            }
        }
        when (e.shelf) {
            Shelf.Scenery -> Sceneries(e)
            Shelf.Effects -> Effects(e)
            Shelf.Textures -> Textures(e)
            Shelf.Models -> Models(e)
        }
    }
}

@Composable
private fun ColumnScope.Grid(least: Int, content: LazyGridScope.() -> Unit) =
    LazyVerticalGrid(GridCells.Adaptive(least.dp), Modifier.weight(1f).fillMaxWidth(), contentPadding = PaddingValues(start = 8.dp, end = 8.dp, bottom = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp), content = content)

private fun LazyGridScope.across(content: @Composable () -> Unit) = item(span = { GridItemSpan(maxLineSpan) }) { content() }

@Composable
private fun Head(text: String) = Text(text, Modifier.padding(top = 6.dp, bottom = 2.dp), color = Rs.dim, fontSize = 11.5.sp, fontWeight = FontWeight.Medium)

/** Small choices in one line. */
@Composable
private fun Row1(options: List<Pair<String, String>>, chosen: String, onPick: (String) -> Unit) {
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(start = 8.dp, end = 8.dp, bottom = 8.dp), Arrangement.spacedBy(5.dp)) {
        options.forEach { (v, name) ->
            Box(Modifier.clip(RoundedCornerShape(6.dp)).background(if (v == chosen) Rs.picked else Rs.alt).clickable { onPick(v) }.height(28.dp).padding(horizontal = 10.dp).semantics { stateDescription = if (v == chosen) "on" else "off" }, Alignment.Center) {
                Text(name, color = if (v == chosen) Rs.text else Rs.dim, fontSize = 12.sp, maxLines = 1)
            }
        }
    }
}

@Composable
private fun Busy(text: String) = Row(Modifier.padding(vertical = 12.dp, horizontal = 4.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
    SpinningCookie(Rs.pick, size = 15.dp)
    Text(text, color = Rs.dim, fontSize = 12.5.sp)
}

private fun name(id: String) = id.replace('_', ' ').replaceFirstChar { it.uppercase() }

private fun sceneryIcon(id: String): ImageVector = when (id) {
    "tree", "pine", "palm", "dead_tree", "bush", "cactus" -> Icons.Outlined.Park
    "flowers", "grass_tuft", "mushroom" -> Icons.Outlined.Grass
    "hill", "mountain", "rock" -> Icons.Outlined.Landscape
    "cloud" -> Icons.Outlined.Cloud
    "bench", "chair", "sofa" -> Icons.Outlined.Chair
    "table" -> Icons.Outlined.TableBar
    "bed" -> Icons.Outlined.Bed
    "street_lamp", "lantern" -> Icons.Outlined.Light
    "campfire" -> Icons.Outlined.LocalFireDepartment
    "fence", "stone_wall" -> Icons.Outlined.Fence
    "pillar", "arch", "ruin" -> Icons.Outlined.AccountBalance
    "house", "tent" -> Icons.Outlined.Cottage
    "tower" -> Icons.Outlined.Castle
    "shop" -> Icons.Outlined.Storefront
    "skyscraper" -> Icons.Outlined.Apartment
    "car" -> Icons.Outlined.DirectionsCar
    "boat" -> Icons.Outlined.Sailing
    "water", "well" -> Icons.Outlined.WaterDrop
    "sign_post" -> Icons.Outlined.Signpost
    else -> Icons.Outlined.ViewInAr
}

@Composable
private fun ColumnScope.Sceneries(e: Editor) {
    var find by remember { mutableStateOf("") }
    Filter(find, { find = it }, "Search trees, furniture, houses…")
    val all = e.s.choices.list("scenery").filter { find.isBlank() || "${name(it.text("id"))} ${it.text("about")}".contains(find.trim(), true) }
    Grid(84) {
        items(all.size, key = { all[it].text("id") }) { i ->
            val id = all[i].text("id")
            Column(Modifier.clip(RoundedCornerShape(8.dp)).background(Rs.dark).clickable(onClickLabel = all[i].text("about")) { e.insert("scenery:$id") }.padding(vertical = 10.dp, horizontal = 4.dp), Arrangement.spacedBy(6.dp), Alignment.CenterHorizontally) {
                Icon(sceneryIcon(id), null, Modifier.size(26.dp), tint = Rs.nature)
                Text(name(id), fontSize = 11.5.sp, lineHeight = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center)
            }
        }
        if (all.isEmpty()) across { Note("Nothing by that name. The Models page searches Roblox.") }
    }
}

private fun kindIcon(kind: String): ImageVector = when (kind) {
    "fire" -> Icons.Outlined.LocalFireDepartment
    "smoke" -> Icons.Outlined.Cloud
    "impact" -> Icons.Outlined.Flare
    "electric" -> Icons.Outlined.Bolt
    "aura" -> Icons.Outlined.BlurOn
    "ice" -> Icons.Outlined.AcUnit
    "water" -> Icons.Outlined.WaterDrop
    "nature" -> Icons.Outlined.Park
    "party" -> Icons.Outlined.Celebration
    "emotion" -> Icons.Outlined.FavoriteBorder
    else -> Icons.Outlined.AutoAwesome
}

/** Particle effects. A tap plays one in the picture; only then is it imported. */
@Composable
private fun ColumnScope.Effects(e: Editor) {
    val s = e.s
    var find by remember { mutableStateOf("") }
    var kind by remember { mutableStateOf("") }
    var found by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var online by remember { mutableStateOf<List<JSONObject>?>(null) }
    var refused by remember { mutableIntStateOf(0) }
    var looking by remember { mutableStateOf(false) }
    LaunchedEffect(find, kind) {
        delay(120)
        runCatching { (api("vfx.search", obj("text" to find, "kind" to kind)) as JSONArray).objects() }.onSuccess { found = it }
    }
    LaunchedEffect(find) { online = null }
    fun roblox() = s.work {
        looking = true
        try {
            val r = s.use("find_vfx_online", obj("query" to find.trim()))
            online = r.list("results")
            refused = r.optInt("refused")
        } finally {
            looking = false
        }
    }
    val own = s.project.list("vfx").filter { find.isBlank() || it.text("name").contains(find.trim(), true) }
    Filter(find, { find = it }, "Search fire, magic, explosion…")
    Row1(listOf("" to "All") + s.choices.optJSONArray("vfx_kinds").strings().map { it to name(it) }, kind) { kind = it }
    Grid(150) {
        if (own.isNotEmpty() && kind.isEmpty()) {
            across { Head("IN THIS FILM") }
            items(own.size, key = { "own ${own[it].text("id")}" }) { i ->
                val v = own[i]
                Effect(e, v, Icons.Outlined.AutoAwesome, obj("vfx" to v.text("id")), v.optBoolean("burst")) { e.insert("vfx:${v.text("id")}") }
            }
        }
        if (found.isNotEmpty()) {
            across { Head("LIBRARY · TAP TO PREVIEW") }
            items(found.size, key = { "lib ${found[it].text("vfx")}" }) { i -> Effect(e, found[i], kindIcon(found[i].text("kind")), obj("vfx" to found[i].text("vfx")), found[i].optBoolean("once")) }
        }
        val there = online
        if (there != null) {
            across { Head("ROBLOX CREATOR STORE") }
            items(there.size, key = { "web ${there[it].optLong("asset_id")} ${there[it].optInt("effect")}" }) { i ->
                val v = there[i]
                Effect(e, v, Icons.Outlined.Public, obj("asset_id" to v.optLong("asset_id"), "effect" to v.optInt("effect")), v.optBoolean("once"))
            }
            if (refused > 0) across { Note("$refused more can't be downloaded" + if (s.account.optBoolean("signed_in")) " with your account." else " without signing in to Roblox.") }
            else if (there.isEmpty()) across { Note("No effects there for “${find.trim()}”.") }
        }
        if (looking) across { Busy("Searching Roblox") }
        else if (find.isNotBlank() && there == null) across { Slab("Search Roblox for “${find.trim()}”", Rs.tab, Modifier.fillMaxWidth()) { roblox() } }
    }
}

@Composable
private fun Effect(e: Editor, v: JSONObject, icon: ImageVector, which: JSONObject, once: Boolean, onPlace: (() -> Unit)? = null) {
    val on = e.trying?.toString() == which.toString()
    Row(
        Modifier.clip(RoundedCornerShape(8.dp)).background(if (on) Rs.picked else Rs.dark).clickable(onClickLabel = "Preview") { e.tryOut(which, v.text("name")) }.height(50.dp).padding(start = 6.dp, end = 4.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
    ) {
        val n = remember(e.s.choices, which) { e.s.choices.optJSONArray("vfx_order").strings().indexOf(which.text("vfx")) }
        if (n >= 0) Moment(n, Modifier.size(38.dp).clip(RoundedCornerShape(6.dp))) else Box(Modifier.size(38.dp), Alignment.Center) { Icon(icon, null, Modifier.size(19.dp), tint = Rs.effect) }
        Column(Modifier.weight(1f)) {
            Text(v.text("name"), fontSize = 12.sp, lineHeight = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(if (once) "Once, ${secs(v.number("seconds"))}" else "Goes on", color = Rs.dim, fontSize = 10.5.sp, lineHeight = 13.sp, maxLines = 1)
        }
        if (onPlace != null) Box(Modifier.size(36.dp).clip(RoundedCornerShape(6.dp)).clickable(onClick = onPlace), Alignment.Center) { Icon(Icons.Outlined.AddCircleOutline, "Place ${v.text("name")}", Modifier.size(18.dp), tint = Rs.pick) }
        else Icon(Icons.Outlined.PlayArrow, null, Modifier.padding(end = 6.dp).size(16.dp), tint = Rs.dim)
    }
}

/** The picture of a library effect; `tools/sheet.py` puts ten in a row. */
@Composable
private fun Moment(n: Int, modifier: Modifier) {
    val sheet = ImageBitmap.imageResource(R.drawable.vfx_sheet)
    Image(remember(sheet, n) { BitmapPainter(sheet, IntOffset(n % 10 * 96, n / 10 * 96), IntSize(96, 96)) }, null, modifier)
}

/** Photographed surfaces from Poly Haven; first looked at, then downloaded. */
@Composable
private fun ColumnScope.Textures(e: Editor) {
    val s = e.s
    var find by remember { mutableStateOf("") }
    var found by remember { mutableStateOf<List<JSONObject>?>(null) }
    var why by remember { mutableStateOf<String?>(null) }
    var picked by remember { mutableStateOf<JSONObject?>(null) }
    LaunchedEffect(find) {
        delay(if (found == null) 0 else 350)
        runCatching { (api("textures.search", obj("text" to find)) as JSONArray).objects() }.onSuccess { found = it; why = null }.onFailure { if (it is Refused) why = it.message else throw it }
    }
    val own = s.project.list("textures").filterNot(::sky)
    val t = e.chosen
    val wears = t?.has("material") == true
    fun wear(id: String) {
        if (wears) e.edit("material" to "texture:$id")
    }
    Filter(find, { find = it }, "Search brick, moss, planks…")
    Grid(84) {
        if (own.isNotEmpty() && find.isBlank()) {
            across { Head(if (wears) "IN THIS FILM · TAP TO PUT ON ${t?.text("name")?.uppercase()}" else "IN THIS FILM") }
            items(own.size, key = { "own ${own[it].text("id")}" }) { i ->
                val v = own[i]
                Swatch(v.text("name"), "https://cdn.polyhaven.com/asset_img/thumbs/${v.text("id")}.png?width=256&height=256", t?.text("material") == "texture:${v.text("id")}") { wear(v.text("id")) }
            }
        }
        across { Head("POLY HAVEN · FREE, CC0") }
        val there = found
        if (there == null) across { if (why == null) Busy("Loading") else Note(why!!) }
        else {
            items(there.size, key = { there[it].text("texture") }) { i -> Swatch(there[i].text("name"), there[i].text("picture"), picked?.text("texture") == there[i].text("texture")) { picked = there[i] } }
            if (there.isEmpty()) across { Note("No surface for “${find.trim()}”.") }
        }
    }
    picked?.let { p ->
        Row(Modifier.fillMaxWidth().background(Rs.dark).padding(8.dp), Arrangement.spacedBy(10.dp)) {
            Picture(p.text("picture"), Modifier.size(84.dp).clip(RoundedCornerShape(8.dp)))
            Column(Modifier.weight(1f), Arrangement.spacedBy(6.dp)) {
                Row {
                    Column(Modifier.weight(1f)) {
                        Text(p.text("name"), fontSize = 13.sp, lineHeight = 16.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text("${p.text("by")} · ${plain(p.number("studs"))} studs a tile", color = Rs.dim, fontSize = 11.sp, lineHeight = 14.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    }
                    Tiny(Icons.Outlined.Close, "Close the texture", Rs.dim) { picked = null }
                }
                Slab(if (wears) "Put on ${t?.text("name")}" else "Download", Rs.accent, Modifier.fillMaxWidth()) {
                    s.work("Downloading ${p.text("name")}") {
                        val got = s.use("import_texture", obj("texture" to p.text("texture")))
                        if (wears) api("live.edit", obj("id" to t?.text("id"), "edit" to obj("material" to got.text("material"))))
                        else s.message = "${got.text("name")} is among the materials now."
                        picked = null
                    }
                }
            }
        }
    }
}

@Composable
private fun Swatch(name: String, url: String, on: Boolean, onClick: () -> Unit) {
    Column(Modifier.clip(RoundedCornerShape(8.dp)).background(if (on) Rs.picked else Rs.dark).border(if (on) 2.dp else 0.dp, if (on) Rs.pick else Color.Transparent, RoundedCornerShape(8.dp)).clickable(onClick = onClick)) {
        Picture(url, Modifier.fillMaxWidth().aspectRatio(1f))
        Text(name, Modifier.padding(horizontal = 6.dp, vertical = 4.dp), fontSize = 10.5.sp, lineHeight = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** Models from a file or from Roblox. */
@Composable
private fun ColumnScope.Models(e: Editor) {
    val s = e.s
    var find by remember { mutableStateOf("") }
    var found by remember { mutableStateOf<List<JSONObject>?>(null) }
    var looking by remember { mutableStateOf(false) }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { it?.let(s::importModel) }
    fun roblox() = s.work {
        looking = true
        try {
            found = s.use("search_assets", obj("query" to find.trim())).list("models")
        } finally {
            looking = false
        }
    }
    fun bring(v: JSONObject) = s.work("Importing ${v.text("name")}") {
        val taken = s.project.list("models").map { it.text("id") }
        val stem = v.text("name").lowercase().replace(Regex("[^a-z0-9]+"), "_").trim('_').take(24).ifEmpty { "model" }
        val id = generateSequence(1) { it + 1 }.map { if (it == 1) stem else "${stem}_$it" }.first { it !in taken }
        s.use("import_model", obj("asset_id" to v.optLong("id"), "id" to id))
        if (e.scene != null) api("live.insert", obj("what" to "model:$id"))
    }
    val own = s.project.list("models").filter { !it.optBoolean("environment") && (find.isBlank() || it.text("name").contains(find.trim(), true)) }
    Filter(find, { find = it }, "Search Roblox models") { if (find.isNotBlank()) roblox() }
    Grid(96) {
        across { Slab("Import a file (.rbxm, .rbxl…)", Rs.tab, Modifier.fillMaxWidth()) { picker.launch(arrayOf("*/*")) } }
        if (own.isNotEmpty()) {
            across { Head("IN THIS FILM") }
            items(own.size, key = { "own ${own[it].text("id")}" }) { i -> Model(own[i].text("name"), own[i].optLong("asset_id")) { e.insert("model:${own[i].text("id")}") } }
        }
        val there = found
        if (there != null) {
            across { Head("ROBLOX CREATOR STORE") }
            items(there.size, key = { "web ${there[it].optLong("id")}" }) { i -> Model(there[i].text("name"), there[i].optLong("id")) { bring(there[i]) } }
            if (there.isEmpty()) across { Note("Roblox has no free model for that.") }
        }
        if (looking) across { Busy("Searching Roblox") }
        else if (find.isNotBlank()) across { Slab("Search Roblox for “${find.trim()}”", Rs.tab, Modifier.fillMaxWidth()) { roblox() } }
        else if (own.isEmpty()) across { Note("Free models from Roblox, or files of your own. Many of Roblox's need you to be signed in.") }
    }
}

@Composable
private fun Model(name: String, id: Long, onClick: () -> Unit) {
    Column(Modifier.clip(RoundedCornerShape(8.dp)).background(Rs.dark).clickable(onClick = onClick)) {
        Box(Modifier.fillMaxWidth().aspectRatio(1f).background(Rs.alt), Alignment.Center) {
            Icon(Icons.Outlined.Category, null, Modifier.size(26.dp), tint = Rs.model)
            if (id != 0L) Thumbnail(id, Modifier.fillMaxSize())
        }
        Text(name, Modifier.padding(horizontal = 6.dp, vertical = 5.dp), fontSize = 11.sp, lineHeight = 13.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}
