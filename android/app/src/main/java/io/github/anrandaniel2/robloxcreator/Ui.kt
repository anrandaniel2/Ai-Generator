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
import java.net.URL
import java.util.Locale

object Ink {
    val back = Color(0xFF15171C)
    val panel = Color(0xFF1E2128)
    val raised = Color(0xFF2A2E37)
    val text = Color(0xFFE9ECF2)
    val quiet = Color(0xFF9AA1AF)
    val tally = Color(0xFFF0604D)

    // One colour a track, the same everywhere.
    val camera = Color(0xFF7C8BD9)
    val move = Color(0xFF4F9E6A)
    val clip = Color(0xFF3F8FC4)
    val line = Color(0xFFB98A2E)
    val sound = Color(0xFF9A66B5)
    val effect = Color(0xFFB5596B)
}

@Composable
fun CreatorTheme(content: @Composable () -> Unit) {
    val colors = darkColorScheme(
        primary = Ink.tally, onPrimary = Color(0xFF2A0B06),
        primaryContainer = Color(0xFF5A2A22), onPrimaryContainer = Color(0xFFFFDAD3),
        secondary = Color(0xFFF4C95D), onSecondary = Color(0xFF2B2000),
        secondaryContainer = Ink.raised, onSecondaryContainer = Ink.text,
        background = Ink.back, onBackground = Ink.text,
        surface = Ink.back, onSurface = Ink.text,
        surfaceVariant = Ink.raised, onSurfaceVariant = Ink.quiet,
        surfaceContainerLowest = Ink.back, surfaceContainerLow = Ink.panel, surfaceContainer = Ink.panel,
        surfaceContainerHigh = Ink.raised, surfaceContainerHighest = Ink.raised,
        outline = Color(0xFF596070), outlineVariant = Color(0xFF343944),
        error = Color(0xFFFF8A78),
    )
    MaterialTheme(colorScheme = colors, content = content)
}

fun clock(t: Float): String = String.format(Locale.US, "%d:%04.1f", (t / 60).toInt(), t % 60)
fun secs(t: Float): String = String.format(Locale.US, "%.1f s", t)

@Composable
fun Quiet(text: String, modifier: Modifier = Modifier) =
    Text(text, modifier, color = Ink.quiet, style = MaterialTheme.typography.bodyMedium)

@Composable
fun Heading(text: String, modifier: Modifier = Modifier) =
    Text(text, modifier, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)

/** A bottom sheet whose content scrolls. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Sheet(onClose: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), containerColor = Ink.panel) {
        Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 32.dp),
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
            Modifier.menuAnchor(MenuAnchorType.PrimaryNotEditable).fillMaxWidth(),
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
    Text(text, Modifier.clip(RoundedCornerShape(4.dp)).background(color).padding(horizontal = 6.dp, vertical = 2.dp), fontSize = 12.sp, color = Ink.text, maxLines = 1)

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
