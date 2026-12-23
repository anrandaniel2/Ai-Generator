package io.github.anrandaniel2.robloxcreator

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.HelpOutline
import androidx.compose.material.icons.automirrored.outlined.MenuOpen
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.anrandaniel2.robloxcreator.aether.Button
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveDropdownMenu
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveDropdownMenuItem
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveIconButton
import io.github.anrandaniel2.robloxcreator.aether.LocalStatusColors
import io.github.anrandaniel2.robloxcreator.aether.SidebarBrandName
import io.github.anrandaniel2.robloxcreator.aether.SidebarFooterPill
import io.github.anrandaniel2.robloxcreator.aether.SidebarToolTile
import io.github.anrandaniel2.robloxcreator.aether.SpinningCookie
import io.github.anrandaniel2.robloxcreator.aether.TextButton
import io.github.anrandaniel2.robloxcreator.aether.expressiveEffectsSpec
import io.github.anrandaniel2.robloxcreator.aether.expressivePressFeedback
import io.github.anrandaniel2.robloxcreator.aether.expressiveSpatialSpec
import org.json.JSONObject

private val Halves = listOf(
    "M0,56 V16 A16,16 0 0 1 16,0 H84 A16,16 0 0 1 100,16 V34 H76 V30 A6,6 0 0 0 70,24 H30 A6,6 0 0 0 24,30 V56 Z",
    "M100,44 V84 A16,16 0 0 1 84,100 H16 A16,16 0 0 1 0,84 V66 H24 V70 A6,6 0 0 0 30,76 H70 A6,6 0 0 0 76,70 V44 Z",
    "M42,38 L62,50 L42,62 Z",
).map { PathParser().parsePathString(it).toPath() }

/** The app's mark: a tilted block in two halves around a play button, as on its icon. It turns in when it appears. */
@Composable
fun Mark(size: Dp, modifier: Modifier = Modifier, replay: Any = 0) {
    val turn = remember { Animatable(0f) }
    LaunchedEffect(replay) {
        turn.snapTo(0f)
        turn.animateTo(1f, spring(dampingRatio = 0.55f, stiffness = 170f))
    }
    val colour = MaterialTheme.colorScheme.primary
    val ink = MaterialTheme.colorScheme.onSurface
    Canvas(modifier.size(size).graphicsLayer { rotationZ = 15f - 120f * (1 - turn.value); scaleX = 0.4f + 0.6f * turn.value; scaleY = scaleX }) {
        // (the paths are 100 across; turned, they need a little more)
        val k = this.size.width / 114
        withTransform({ translate(7 * k, 7 * k); scale(k, k, Offset.Zero) }) {
            drawPath(Halves[0], colour)
            drawPath(Halves[1], colour.copy(alpha = 0.62f))
            drawPath(Halves[2], ink)
            drawPath(Halves[2], ink, style = Stroke(6f, join = StrokeJoin.Round))
        }
    }
}

/** Every film, and the way to the rest. Beside the work on a tablet, over it on a phone. */
@Composable
fun Sidebar(s: Studio, wide: Boolean, opened: Boolean, onClose: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    var find by remember { mutableStateOf("") }
    var renaming by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf<JSONObject?>(null) }
    fun go(f: () -> Unit) {
        f()
        if (!wide) onClose()
    }
    Surface(Modifier.fillMaxSize(), color = if (wide) scheme.surfaceContainerLowest else scheme.surface) {
        Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Vertical + WindowInsetsSides.Start))) {
            // An opening drawer gives its first item the focus; without this that is the search, and the keyboard comes up.
            if (!wide) Box(Modifier.size(1.dp).focusable())
            var replay by remember { mutableIntStateOf(0) }
            Row(Modifier.fillMaxWidth().heightIn(min = 60.dp).padding(start = 18.dp, end = 8.dp, top = 4.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
                Row(
                    Modifier.weight(1f).clickable(remember { MutableInteractionSource() }, null) { replay++ },
                    Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
                ) {
                    Mark(28.dp, replay = replay to opened)
                    SidebarBrandName("Roblox Creator", opened, MaterialTheme.typography.titleMedium, Modifier.weight(1f), replay = replay)
                }
                ExpressiveIconButton(onClose) { Icon(Icons.AutoMirrored.Outlined.MenuOpen, "Close the sidebar", Modifier.size(19.dp)) }
            }
            Button(
                { go { s.home() } },
                Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 4.dp).heightIn(min = 56.dp),
                colors = ButtonDefaults.buttonColors(scheme.primaryContainer, scheme.onPrimaryContainer),
                shape = RoundedCornerShape(20.dp),
            ) {
                Icon(Icons.Outlined.EditNote, null, Modifier.size(21.dp))
                Spacer(Modifier.width(10.dp))
                Text("New film", style = MaterialTheme.typography.titleSmall)
            }
            if (s.projects.size > 3) Search(find, { find = it }, "Search your films", Modifier.padding(horizontal = 14.dp, vertical = 6.dp))
            val films = s.projects.filter { find.isBlank() || it.text("title").contains(find.trim(), true) || it.text("story").contains(find.trim(), true) }
            LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(vertical = 6.dp)) {
                items(films, key = { it.text("id") }) { p ->
                    val id = p.text("id")
                    val mine = id == s.openId
                    FilmRow(
                        p, mine && s.page != Page.Settings, s.atWork == id, s.atWork == id && s.ask != null,
                        // Motion here is what the list itself does when a film comes, goes or moves up.
                        Modifier.animateItem(expressiveEffectsSpec(), expressiveSpatialSpec(), expressiveEffectsSpec()),
                        { go { s.openProject(id) } }, if (mine) ({ renaming = true }) else null, { deleting = p },
                    )
                }
                if (films.isEmpty()) item { Quiet(if (s.projects.isEmpty()) "Your films will be here." else "No film like that.", Modifier.padding(20.dp)) }
            }
            Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 10.dp), Arrangement.spacedBy(8.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    SidebarToolTile("Animations", Icons.Outlined.DirectionsRun, Modifier.weight(1.5f), s.page == Page.Animations) { go { s.page = Page.Animations } }
                    if (s.project != null) SidebarToolTile("Cast", Icons.Outlined.Groups, Modifier.weight(1f), s.page == Page.Cast) { go { s.page = Page.Cast } }
                }
                SidebarFooterPill("Settings", Icons.Outlined.Settings, s.page == Page.Settings, Modifier.fillMaxWidth()) { go { s.settings() } }
            }
        }
    }
    if (renaming) {
        var title by remember { mutableStateOf(s.project?.text("title") ?: "") }
        AlertDialog(
            { renaming = false },
            title = { Text("Name of the film") },
            text = { OutlinedTextField(title, { title = it }, label = { Text("Title") }, singleLine = true) },
            confirmButton = { TextButton({ renaming = false; s.edit { it.put("title", title.trim()) }; s.work { s.refreshProjects() } }, enabled = title.isNotBlank()) { Text("Save") } },
            dismissButton = { TextButton({ renaming = false }) { Text("Cancel") } },
        )
    }
    deleting?.let { p ->
        AlertDialog(
            { deleting = null },
            title = { Text("Delete ${p.text("title")}?") },
            text = { Text("The film, its conversation and the files imported into it are removed from this device.") },
            confirmButton = { TextButton({ deleting = null; s.deleteProject(p.text("id")) }) { Text("Delete") } },
            dismissButton = { TextButton({ deleting = null }) { Text("Cancel") } },
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun FilmRow(
    p: JSONObject, open: Boolean, working: Boolean, asking: Boolean, modifier: Modifier,
    onOpen: () -> Unit, onRename: (() -> Unit)?, onDelete: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val status = LocalStatusColors.current
    val press = remember { MutableInteractionSource() }
    var menu by remember { mutableStateOf(false) }
    val fill by animateColorAsState(if (open) scheme.secondaryContainer else Color.Transparent, expressiveEffectsSpec(), label = "film row")
    val corner by animateDpAsState(if (open) 28.dp else 16.dp, spring(0.65f, 500f), label = "film row shape")
    val shape = RoundedCornerShape(corner.coerceAtLeast(0.dp))
    Row(modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 2.dp).background(fill, shape), verticalAlignment = Alignment.CenterVertically) {
        Column(
            Modifier.weight(1f).expressivePressFeedback(press).clip(shape)
                .combinedClickable(interactionSource = press, indication = ripple(color = scheme.primary), onClick = onOpen, onLongClick = { menu = true })
                .semantics { selected = open }
                .heightIn(min = 56.dp).padding(start = 16.dp, end = 2.dp, top = 8.dp, bottom = 8.dp),
            Arrangement.Center,
        ) {
            Text(p.text("title"), style = MaterialTheme.typography.bodyLarge, fontWeight = if (open) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1, overflow = TextOverflow.Ellipsis, color = if (open) scheme.onSecondaryContainer else scheme.onSurface)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                val color = if (asking) status.warning else if (working) status.success else scheme.onSurfaceVariant
                if (asking) Icon(Icons.AutoMirrored.Outlined.HelpOutline, null, Modifier.size(13.dp), tint = color)
                else if (working) SpinningCookie(color, size = 11.dp)
                val n = p.optInt("scenes")
                Text(
                    if (asking) "Needs you" else if (working) "Directing" else if (n == 0) "No scenes yet" else "$n ${if (n == 1) "scene" else "scenes"} · ${clock(p.number("seconds")).substringBefore('.')}",
                    style = MaterialTheme.typography.labelSmall, color = color, maxLines = 1,
                )
            }
        }
        Box {
            ExpressiveIconButton({ menu = true }) { Icon(Icons.Outlined.MoreHoriz, "What to do with ${p.text("title")}", Modifier.size(18.dp), tint = scheme.onSurfaceVariant) }
            ExpressiveDropdownMenu(menu, { menu = false }) {
                if (onRename != null) ExpressiveDropdownMenuItem({ Text("Rename") }, { menu = false; onRename() }, leadingIcon = { Icon(Icons.Outlined.Edit, null) })
                ExpressiveDropdownMenuItem({ Text("Delete", color = scheme.error) }, { menu = false; onDelete() }, leadingIcon = { Icon(Icons.Outlined.DeleteOutline, null, tint = scheme.error) }, enabled = !working)
            }
        }
    }
}

/** A round search field, as in the sidebar. */
@Composable
fun Search(value: String, onChange: (String) -> Unit, hint: String, modifier: Modifier = Modifier) {
    val scheme = MaterialTheme.colorScheme
    BasicTextField(
        value, onChange, modifier.fillMaxWidth().semantics { contentDescription = hint }, singleLine = true,
        textStyle = MaterialTheme.typography.bodyMedium.copy(color = scheme.onSurface), cursorBrush = SolidColor(scheme.primary),
        decorationBox = { field ->
            Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).background(scheme.surfaceContainerHigh, CircleShape).padding(start = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Outlined.Search, null, Modifier.size(18.dp), tint = scheme.onSurfaceVariant)
                Spacer(Modifier.width(8.dp))
                Box(Modifier.weight(1f)) {
                    if (value.isEmpty()) Text(hint, style = MaterialTheme.typography.bodyMedium, color = scheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    field()
                }
                if (value.isNotEmpty()) ExpressiveIconButton({ onChange("") }) { Icon(Icons.Outlined.Close, "Clear the search", Modifier.size(17.dp)) }
            }
        },
    )
}
