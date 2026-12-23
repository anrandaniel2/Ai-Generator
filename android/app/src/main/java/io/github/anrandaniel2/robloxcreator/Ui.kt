package io.github.anrandaniel2.robloxcreator

import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.net.URL
import java.util.Locale
import io.github.anrandaniel2.robloxcreator.aether.Switch
import io.github.anrandaniel2.robloxcreator.aether.AetherTheme
import io.github.anrandaniel2.robloxcreator.aether.ProgressBarStyle
import io.github.anrandaniel2.robloxcreator.aether.ThemeMode
import io.github.anrandaniel2.robloxcreator.aether.ThemePalette

/** The theme's colours by what they are for here, and one colour a track. */
object Ink {
    val back @Composable get() = MaterialTheme.colorScheme.surface
    val panel @Composable get() = MaterialTheme.colorScheme.surfaceContainerLow
    val raised @Composable get() = MaterialTheme.colorScheme.surfaceContainerHigh
    val text @Composable get() = MaterialTheme.colorScheme.onSurface
    val quiet @Composable get() = MaterialTheme.colorScheme.onSurfaceVariant
    val tally @Composable get() = MaterialTheme.colorScheme.primary

    // The same everywhere, and dark enough for white words.
    val camera = Color(0xFF6474C9)
    val move = Color(0xFF3E8757)
    val clip = Color(0xFF2F7CB0)
    val line = Color(0xFF9A7120)
    val sound = Color(0xFF8856A3)
    val effect = Color(0xFFA54C5D)
}

@Composable
fun CreatorTheme(look: JSONObject?, content: @Composable () -> Unit) {
    val mode = when (look?.text("theme")) {
        "light" -> ThemeMode.LIGHT
        "dark" -> ThemeMode.DARK
        "system" -> ThemeMode.SYSTEM
        else -> ThemeMode.AMOLED
    }
    val palette = look?.text("palette") ?: "FOREST"
    AetherTheme(
        themeMode = mode,
        dynamicColor = palette == "wallpaper",
        progressBarStyle = if (look?.optBoolean("wavy", true) != false) ProgressBarStyle.SQUIGGLY else ProgressBarStyle.FLAT,
        colorPalette = ThemePalette.entries.firstOrNull { it.name == palette } ?: ThemePalette.FOREST,
        content = content,
    )
}

fun clock(t: Float): String = String.format(Locale.US, "%d:%04.1f", (t / 60).toInt(), t % 60)
fun secs(t: Float): String = String.format(Locale.US, "%.1f s", t)

@Composable
fun Quiet(text: String, modifier: Modifier = Modifier) =
    Text(text, modifier, color = Ink.quiet, style = MaterialTheme.typography.bodyMedium)

@Composable
fun Heading(text: String, modifier: Modifier = Modifier) =
    Text(text, modifier, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)

/** A bottom sheet. Its content scrolls, unless a list in it does. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Sheet(onClose: () -> Unit, scrolls: Boolean = true, content: @Composable ColumnScope.() -> Unit) {
    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), containerColor = Ink.panel, sheetMaxWidth = 640.dp) {
        Column(
            Modifier.fillMaxWidth().then(if (scrolls) Modifier.verticalScroll(rememberScrollState()) else Modifier).padding(horizontal = 20.dp).padding(bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
            content = content,
        )
    }
}

/** A number typed in. Told when the field is left, or with every digit if `live`. */
@Composable
fun NumberField(label: String, value: Float, onChange: (Float) -> Unit, modifier: Modifier = Modifier, unit: String? = null, live: Boolean = false) {
    fun show(v: Float) = String.format(Locale.US, "%.2f", v).trimEnd('0').trimEnd('.')
    var text by remember { mutableStateOf(show(value)) }
    LaunchedEffect(value) { if (text.toFloatOrNull() != value) text = show(value) }
    OutlinedTextField(
        text,
        { text = it.replace(',', '.'); if (live) text.toFloatOrNull()?.let(onChange) },
        if (live) modifier else modifier.onFocusLost { text.toFloatOrNull()?.let { if (it != value) onChange(it) } },
        label = { Text(label) },
        suffix = unit?.let { { Text(it) } },
        singleLine = true,
        isError = text.toFloatOrNull() == null,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
    )
}

/** One of a list of (value, name). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Choice(label: String, value: String, options: List<Pair<String, String>>, onChange: (String) -> Unit, modifier: Modifier = Modifier) {
    var open by remember { mutableStateOf(false) }
    ExposedDropdownMenuBox(open, { open = it }, modifier) {
        OutlinedTextField(
            options.firstOrNull { it.first == value }?.second ?: value,
            {},
            Modifier.menuAnchor(ExposedDropdownMenuAnchorType.PrimaryNotEditable).fillMaxWidth(),
            readOnly = true,
            singleLine = true,
            label = { Text(label) },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(open) },
        )
        ExposedDropdownMenu(open, { open = false }) {
            options.forEach { (v, name) ->
                DropdownMenuItem({ Text(name) }, { onChange(v); open = false })
            }
        }
    }
}

@Composable
fun Chips(options: List<Pair<String, String>>, chosen: (String) -> Boolean, onPick: (String) -> Unit, modifier: Modifier = Modifier) {
    LazyRow(modifier, horizontalArrangement = Arrangement.spacedBy(8.dp), contentPadding = PaddingValues(horizontal = 16.dp)) {
        items(options) { (v, name) -> FilterChip(chosen(v), { onPick(v) }, { Text(name) }) }
    }
}

@Composable
fun Toggle(label: String, on: Boolean, onChange: (Boolean) -> Unit, note: String? = null) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(label)
            if (note != null) Text(note, color = Ink.quiet, fontSize = 13.sp)
        }
        Spacer(Modifier.width(12.dp))
        Switch(on, onChange)
    }
}

@Composable
fun Tag(text: String, color: Color = Ink.raised) =
    Text(text, Modifier.clip(RoundedCornerShape(6.dp)).background(color).padding(horizontal = 7.dp, vertical = 2.dp), fontSize = 12.sp, color = Ink.text, maxLines = 1)

/** Roblox's own pictures of assets, by ID. Asked for together: a list that
 *  asks one by one is soon refused. */
object Thumbnails {
    private val pictures = LruCache<Long, ImageBitmap>(300)
    private val waiting = LinkedHashMap<Long, CompletableDeferred<String?>>()
    private val scope = MainScope()
    private var asking = false

    suspend fun of(id: Long): ImageBitmap? {
        if (id == 0L) return null
        pictures[id]?.let { return it }
        val answer = waiting.getOrPut(id) { CompletableDeferred() }
        ask()
        val url = answer.await() ?: return null
        return runCatching { withContext(Dispatchers.IO) { URL(url).openStream().use { BitmapFactory.decodeStream(it) } }.asImageBitmap() }
            .getOrNull()?.also { pictures.put(id, it) }
    }

    private fun ask() {
        if (asking) return
        asking = true
        scope.launch {
            delay(60)
            var tries = 0
            while (waiting.isNotEmpty()) {
                val ids = waiting.keys.take(50)
                val found = runCatching { (api("thumbnails", obj("ids" to arr(ids))) as JSONArray).objects().associate { it.optLong("id") to it.text("url") } }
                    .onFailure { if (it is CancellationException) throw it }.getOrNull()
                // A picture Roblox is still making has no address yet.
                val given = if (found == null) emptyList() else ids.filter { !found[it].isNullOrEmpty() }
                val last = ++tries >= 6
                for (id in if (last) ids else given) waiting.remove(id)?.complete(found?.get(id)?.ifEmpty { null })
                if (last) tries = 0
                if (waiting.isNotEmpty()) delay(if (given.isEmpty()) 2000 else 200)
            }
            asking = false
        }
    }
}

@Composable
fun Thumbnail(id: Long, modifier: Modifier = Modifier) {
    val picture by produceState<ImageBitmap?>(null, id) { value = Thumbnails.of(id) }
    Box(modifier.clip(RoundedCornerShape(8.dp)).background(Ink.raised)) {
        picture?.let { Image(it, null, Modifier.fillMaxSize()) }
    }
}

/** Text fields save when they are left, not on every letter. */
fun Modifier.onFocusLost(save: () -> Unit): Modifier = composed {
    var had by remember { mutableStateOf(false) }
    val now by rememberUpdatedState(save)
    DisposableEffect(Unit) { onDispose { if (had) now() } }
    onFocusChanged {
        if (had && !it.isFocused) now()
        had = it.isFocused
    }
}
