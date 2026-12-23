package io.github.anrandaniel2.robloxcreator

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.anrandaniel2.robloxcreator.aether.Button
import io.github.anrandaniel2.robloxcreator.aether.ChatShimmerText
import io.github.anrandaniel2.robloxcreator.aether.CodeCard
import io.github.anrandaniel2.robloxcreator.aether.CodePanel
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveDropdownMenu
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveDropdownMenuItem
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveIconButton
import io.github.anrandaniel2.robloxcreator.aether.FilledTonalButton
import io.github.anrandaniel2.robloxcreator.aether.FloatingSubagentDock
import io.github.anrandaniel2.robloxcreator.aether.FloatingTaskDock
import io.github.anrandaniel2.robloxcreator.aether.InlineActivityRow
import io.github.anrandaniel2.robloxcreator.aether.LocalWorkspacePaneActive
import io.github.anrandaniel2.robloxcreator.aether.MorphingStatusBadge
import io.github.anrandaniel2.robloxcreator.aether.SpinningCookie
import io.github.anrandaniel2.robloxcreator.aether.SubagentRun
import io.github.anrandaniel2.robloxcreator.aether.SubagentStatus
import io.github.anrandaniel2.robloxcreator.aether.TextButton
import io.github.anrandaniel2.robloxcreator.aether.TodoItem
import io.github.anrandaniel2.robloxcreator.aether.WorkState
import io.github.anrandaniel2.robloxcreator.aether.expressiveEffectsSpec
import io.github.anrandaniel2.robloxcreator.aether.expressiveSpatialSpec
import org.json.JSONObject

/** What a tool does, in the director's voice. */
fun doing(tool: String, a: JSONObject?): Pair<ImageVector, String> {
    fun of(key: String) = a?.text(key) ?: ""
    return when (tool) {
        "list_environments" -> Icons.Outlined.Landscape to "Looks at the sets"
        "search_sounds" -> Icons.Outlined.LibraryMusic to "Listens for “${of("query")}”"
        "find_sounds_online" -> Icons.Outlined.TravelExplore to "Searches Roblox audio for “${of("query")}”"
        "list_voices" -> Icons.Outlined.RecordVoiceOver to "Hears the voice actors"
        "cast_voice" -> Icons.Outlined.RecordVoiceOver to "Gives ${of("character")} the voice of ${of("voice").substringAfter('.').ifEmpty { "nobody" }}"
        "record_voices" -> Icons.Outlined.Mic to "Records the lines"
        "create_animation" -> Icons.Outlined.Gesture to "Animates “${of("name")}” by hand"
        "preview_animation" -> Icons.Outlined.PlayCircleOutline to "Tries an animation"
        "web_search" -> Icons.Outlined.Language to "Searches the web for “${of("query")}”"
        "web_fetch" -> Icons.Outlined.Language to "Reads ${android.net.Uri.parse(of("url")).host ?: "a page"}"
        "shell" -> Icons.Outlined.PhoneAndroid to "Runs a command on this phone"
        "list_wardrobe" -> Icons.Outlined.Checkroom to "Goes through the wardrobe"
        "search_animations" -> Icons.Outlined.Search to "Searches animations for “${of("query")}”"
        "find_animations_online" -> Icons.Outlined.TravelExplore to "Searches Roblox for “${of("query")}”"
        "search_assets" -> Icons.Outlined.TravelExplore to "Searches Roblox models for “${of("query")}”"
        "import_model" -> Icons.Outlined.Download to "Imports model ${of("asset_id")}"
        "create_character" -> Icons.Outlined.PersonAdd to "Casts ${of("name")}"
        "search_catalog" -> Icons.Outlined.Checkroom to "Searches the catalogue for “${of("query")}”"
        "dress_character" -> Icons.Outlined.Checkroom to "Dresses ${of("character")}"
        "shape_character" -> Icons.Outlined.AccessibilityNew to "Shapes ${of("character")}'s body"
        "preview_character" -> Icons.Outlined.Person to if (a?.has("try") == true) "Tries something on ${of("character")}" else "Looks at ${of("character")}"
        "preview_object" -> Icons.Outlined.ViewInAr to "Looks at ${of("object").ifEmpty { of("model") }.ifEmpty { of("ready") }.ifEmpty { of("asset_id") }.replace('_', ' ')}"
        "animate" -> Icons.Outlined.Animation to if (of("id") == "light") "Changes the light over time" else "Sets ${of("id").substringAfter(':').replace('_', ' ')} in motion"
        "set_light" -> Icons.Outlined.WbSunny to "Sets the light of ${of("scene")}"
        "search_skies" -> Icons.Outlined.Cloud to "Searches skies for “${of("query")}”"
        "import_sky" -> Icons.Outlined.Cloud to "Downloads the sky ${of("sky").replace('_', ' ')}"
        "write_scene" -> Icons.Outlined.Movie to "Writes the scene ${of("title").ifEmpty { of("id") }}"
        "build_object" -> Icons.Outlined.ViewInAr to "Builds ${of("name").ifEmpty { of("id") }.replace('_', ' ')}"
        "edit_object" -> Icons.Outlined.ViewInAr to "Changes ${of("id").replace('_', ' ')}"
        "create_map" -> Icons.Outlined.Map to "Builds the map ${of("name").ifEmpty { of("id") }}"
        "extend_map" -> Icons.Outlined.Map to "Changes the map ${of("id").replace('_', ' ')}"
        "preview_map" -> Icons.Outlined.Map to "Looks around ${of("id").replace('_', ' ')}"
        "inspect_map", "inspect_set" -> Icons.Outlined.Map to "Goes over the set ${of("id").ifEmpty { of("environment") }.replace('_', ' ')}"
        "search_textures" -> Icons.Outlined.Texture to "Searches textures for “${of("query")}”"
        "import_texture" -> Icons.Outlined.Texture to "Downloads the texture ${of("texture").replace('_', ' ')}"
        "search_vfx" -> Icons.Outlined.AutoAwesome to "Searches effects for “${of("query")}”"
        "find_vfx_online" -> Icons.Outlined.TravelExplore to "Searches Roblox effects for “${of("query")}”"
        "preview_vfx" -> Icons.Outlined.AutoAwesome to "Tries the effect ${of("vfx").ifEmpty { of("asset_id") }.replace('_', ' ')}"
        "import_vfx" -> Icons.Outlined.Download to "Downloads the effect ${of("vfx").ifEmpty { of("asset_id") }.replace('_', ' ')}"
        "edit_place" -> Icons.Outlined.ViewInAr to "Puts ${of("id").ifEmpty { of("model") }.replace('_', ' ')} into the scene"
        "place_character" -> Icons.Outlined.PersonPinCircle to "Places ${of("character")}"
        "apply_animation" -> Icons.Outlined.DirectionsRun to "Animates ${of("character")}"
        "move_character" -> Icons.Outlined.DirectionsWalk to "Moves ${of("character")}"
        "add_camera" -> Icons.Outlined.Videocam to "Sets up a shot"
        "add_line" -> Icons.Outlined.ChatBubbleOutline to "Adds a line"
        "add_sound" -> Icons.Outlined.MusicNote to "Adds a sound"
        "add_effect" -> Icons.Outlined.AutoAwesome to "Adds ${of("kind").ifEmpty { "an effect" }}"
        "capture_preview" -> Icons.Outlined.PhotoCamera to if ((a?.optJSONArray("times")?.length() ?: 0) > 1 || a?.has("time") != true) "Looks through ${of("scene")}" else "Looks at a frame of ${of("scene")}"
        "set_format" -> Icons.Outlined.AspectRatio to "Chooses the picture: ${of("aspect")}${of("resolution").let { if (it.isEmpty()) "" else ", ${it}p" }}"
        "set_title" -> Icons.Outlined.Title to "Calls it “${of("title")}”"
        "run_luau" -> Icons.Outlined.Terminal to "Runs a script in the film"
        "delegate" -> Icons.Outlined.Groups to "Hands over: ${of("title")}"
        "plan" -> Icons.Outlined.Checklist to "Plans the work"
        "check" -> Icons.Outlined.FactCheck to "Checks the film"
        "finish" -> Icons.Outlined.DoneAll to "Hands the film over"
        else -> Icons.Outlined.Build to tool.removePrefix("rustudio_").replace('_', ' ').replaceFirstChar { it.uppercase() }
    }
}

/** The conversation as it is drawn. */
private sealed interface Item {
    class Asked(val text: String) : Item
    class Says(val text: String) : Item
    class Work(val steps: MutableList<Step>) : Item
    class Helper(val id: Int, val title: String) : Item
    class Done(val problems: List<String>, val notes: List<String>) : Item
    class Failed(val why: String) : Item
}

private class Step(val icon: ImageVector, val title: String, var state: WorkState, var note: String = "")

/** Steps between two things the director says are one row, as in Aether. */
private fun items(log: List<JSONObject>): List<Item> {
    val out = ArrayList<Item>()
    for (e in log) {
        val kind = e.text("event")
        if (kind == "began") out += Item.Helper(e.optInt("agent"), e.text("title"))
        // (what a helper does is in the helpers' own panel)
        if (e.optInt("agent") != 0) continue
        when (kind) {
            "asked" -> out += Item.Asked(e.text("text"))
            "says" -> if (e.text("text").isNotBlank()) out += Item.Says(e.text("text").trim())
            "calls" -> if (e.text("tool") != "delegate") {
                val (icon, title) = doing(e.text("tool"), e.optJSONObject("args"))
                val group = out.lastOrNull() as? Item.Work ?: Item.Work(ArrayList()).also { out += it }
                group.steps += Step(icon, title, WorkState.Running)
            }
            "answered" -> if (e.text("tool") != "delegate") (out.lastOrNull { it is Item.Work } as? Item.Work)?.steps?.lastOrNull { it.state == WorkState.Running }?.let {
                it.state = if (e.optBoolean("ok")) WorkState.Done else WorkState.Failed
                if (!e.optBoolean("ok")) it.note = e.text("text")
            }
            "done" -> out += Item.Done(e.optJSONArray("problems").strings(), e.optJSONArray("notes").strings())
            "failed" -> out += Item.Failed(e.text("why"))
        }
    }
    return out
}

@Composable
fun Story(s: Studio) {
    val list = rememberLazyListState()
    val rows = remember(s.log.size, s.openId) { items(s.log) }
    // Follows what is new, unless the reader has gone up to read.
    val atEnd by remember { derivedStateOf { !list.canScrollForward } }
    var follow by remember { mutableStateOf(true) }
    LaunchedEffect(list.isScrollInProgress) { if (!list.isScrollInProgress) follow = atEnd }
    LaunchedEffect(rows.size, s.log.size, s.ask) { if (rows.isNotEmpty() && follow) list.animateScrollToItem(list.layoutInfo.totalItemsCount.coerceAtLeast(1) - 1) }
    var about by remember { mutableStateOf<String?>(null) }

    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().imePadding(), horizontalAlignment = Alignment.CenterHorizontally) {
            if (rows.isEmpty()) Empty(s, Modifier.weight(1f)) else LazyColumn(
                Modifier.weight(1f).widthIn(max = 760.dp).fillMaxWidth(), list,
                PaddingValues(16.dp, 10.dp, 16.dp, 18.dp), verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                itemsIndexed(rows, key = { i, _ -> i }) { i, r -> Arrive(i >= rows.size - 2) { Line(s, r, s.directing && i == rows.lastIndex) { about = it } } }
                s.ask?.let { item(key = "ask") { Arrive(true) { Approval(s, it) } } }
                if (s.directing && s.ask == null) item(key = "busy") {
                    Row(Modifier.padding(horizontal = 6.dp, vertical = 4.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
                        SpinningCookie(MaterialTheme.colorScheme.primary, size = 16.dp)
                        val waiting = s.log.lastOrNull()?.takeIf { it.text("event") == "waiting" }?.text("why")
                        val helping = s.helpers.count { it.status.active }
                        ChatShimmerText(waiting ?: if (helping == 0) "Directing" else if (helping == 1) "Directing with a helper" else "Directing with $helping helpers", true)
                    }
                }
            }
            // Both float above the composer, where they can be dragged about,
            // and only while the conversation is on screen.
            if (LocalWorkspacePaneActive.current) {
                FloatingSubagentDock(s.openId, s.helpers, { about = it }, { s.stopHelper(it) }, s.draft)
                if (s.ask == null) FloatingTaskDock(s.openId, if (s.directing || s.plan.all { it.status == TodoItem.Status.COMPLETED }) s.plan else emptyList())
            }
            Composer(s, Modifier.widthIn(max = 760.dp))
        }
    }
    s.helpers.firstOrNull { it.id == about }?.let { h -> HelperSheet(h) { about = null } }
}

/** New rows rise into place. */
@Composable
private fun Arrive(moving: Boolean, content: @Composable () -> Unit) {
    val at = remember { Animatable(if (moving) 0f else 1f) }
    LaunchedEffect(Unit) { at.animateTo(1f, tween(320)) }
    Box(Modifier.graphicsLayer { alpha = at.value; translationY = (1 - at.value) * 22.dp.toPx() }) { content() }
}

@Composable
private fun Line(s: Studio, r: Item, last: Boolean, onHelper: (String) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    when (r) {
        is Item.Asked -> BoxWithConstraints(Modifier.fillMaxWidth(), Alignment.CenterEnd) {
            Surface(Modifier.widthIn(max = minOf(560.dp, maxWidth * 0.88f)), RoundedCornerShape(18.dp, 18.dp, 5.dp, 18.dp), scheme.surfaceContainerHigh, scheme.onSurface) {
                SelectionContainer { Text(r.text, Modifier.padding(horizontal = 15.dp, vertical = 10.dp), style = MaterialTheme.typography.bodyLarge) }
            }
        }
        is Item.Says -> SelectionContainer { Text(r.text.replace("**", ""), Modifier.padding(horizontal = 6.dp), style = MaterialTheme.typography.bodyLarge) }
        is Item.Work -> {
            var open by rememberSaveable { mutableStateOf(false) }
            val now = r.steps.last()
            val live = last && now.state == WorkState.Running
            InlineActivityRow(
                now.icon, now.title, if (live) WorkState.Running else if (now.state == WorkState.Failed && r.steps.size == 1) WorkState.Failed else WorkState.Done,
                open, { open = !open }, count = r.steps.size, animateTitle = true,
            ) {
                r.steps.forEach { st ->
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Icon(st.icon, null, Modifier.padding(top = 2.dp).size(15.dp), tint = if (st.state == WorkState.Failed) scheme.error else scheme.onSurfaceVariant)
                        Column {
                            Text(st.title, style = MaterialTheme.typography.bodySmall, color = scheme.onSurfaceVariant)
                            if (st.note.isNotEmpty()) Text(st.note, style = MaterialTheme.typography.bodySmall, color = scheme.error, maxLines = 6, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
            }
        }
        is Item.Helper -> {
            val h = s.helpers.firstOrNull { it.id == "${r.id}" }
            val state = when (h?.status) {
                SubagentStatus.RUNNING, SubagentStatus.QUEUED -> WorkState.Running
                SubagentStatus.FAILED -> WorkState.Failed
                else -> WorkState.Done
            }
            InlineActivityRow(Icons.Outlined.Groups, r.title, state, false, { onHelper("${r.id}") }, detail = h?.preview?.ifEmpty { null }, content = if (h == null) null else ({}))
        }
        is Item.Done -> CodeCard(accent = if (r.problems.isEmpty()) WorkState.Done else WorkState.Failed) {
            Column(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    MorphingStatusBadge(if (r.problems.isEmpty()) WorkState.Done else WorkState.Failed, Icons.Outlined.Movie)
                    Column {
                        Text(if (r.problems.isEmpty()) "The film is ready to watch" else "Some things are still to fix", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                        if (last || r.problems.isEmpty()) Quiet("${s.scenes.size} ${if (s.scenes.size == 1) "scene" else "scenes"} · ${s.frame}")
                    }
                }
                r.problems.forEach { Text(it, style = MaterialTheme.typography.bodySmall, color = scheme.error) }
                r.notes.take(4).forEach { Quiet(it) }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button({ s.page = Page.Film }) { Text("Watch") }
                    FilledTonalButton({ s.page = Page.Live }) { Text("Adjust in Rustudio") }
                }
            }
        }
        is Item.Failed -> CodeCard(accent = WorkState.Failed) {
            Column(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    MorphingStatusBadge(WorkState.Failed, Icons.Outlined.ErrorOutline)
                    Text("The director stopped", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                }
                Text(r.why, style = MaterialTheme.typography.bodyMedium, color = scheme.onSurfaceVariant)
                if (!s.directing) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilledTonalButton({ s.direct("Go on from where you stopped.") }) { Text("Go on") }
                    TextButton({ s.settings("ai") }) { Text("Model and key") }
                }
            }
        }
    }
}

/** The director wants to use a tool the user keeps under "ask". */
@Composable
fun Approval(s: Studio, ask: JSONObject) {
    val args = ask.optJSONObject("args")
    val asks = when (ask.text("tool")) {
        "run_luau" -> "Run this script in the film?"
        "shell" -> "Run this on your phone?"
        "web_search", "web_fetch" -> "Look this up on the web?"
        else -> "Allow this?"
    }
    val who = s.helpers.firstOrNull { it.id == ask.text("agent") }?.name
    CodeCard(accent = WorkState.Waiting, collapsedRadius = 28.dp) {
        Column(Modifier.padding(start = 16.dp, end = 16.dp, top = 14.dp, bottom = 16.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                MorphingStatusBadge(WorkState.Waiting, Icons.Outlined.Shield, size = 40.dp, showOutcome = false)
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(asks, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                    Quiet(doing(ask.text("tool"), args).second + if (who != null) ", asks the helper $who" else "")
                }
            }
            Spacer(Modifier.height(12.dp))
            CodePanel(args?.text("code")?.ifEmpty { null } ?: args?.text("command")?.ifEmpty { null } ?: args?.toString(2) ?: "", label = ask.text("tool"))
            if (ask.text("tool") == "shell") Quiet("Allowing it also allows the harmless ones that follow in this run. Whatever deletes or changes things for good is asked each time.", Modifier.padding(top = 10.dp))
            Spacer(Modifier.height(16.dp))
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp, Alignment.End)) {
                TextButton({ s.answer(false) }) { Text("Don't allow") }
                Button({ s.answer(true) }) { Text("Allow") }
            }
        }
    }
}

@Composable
private fun HelperSheet(h: SubagentRun, onClose: () -> Unit) = Sheet(onClose) {
    Heading(h.name)
    Quiet(h.prompt)
    if (h.steps.isNotEmpty()) Text("What it did", style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.primary)
    h.steps.forEach { Text(it, style = MaterialTheme.typography.bodyMedium) }
    if (h.output.isNotEmpty()) {
        Text("What it handed back", style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.primary)
        SelectionContainer { Text(h.output) }
    }
}

// The composer -------------------------------------------------------------

@Composable
private fun Composer(s: Studio, modifier: Modifier) {
    val scheme = MaterialTheme.colorScheme
    val focus = LocalFocusManager.current
    var focused by remember { mutableStateOf(false) }
    var plus by remember { mutableStateOf(false) }
    var models by remember { mutableStateOf(false) }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { it?.let(s::importModel) }
    val can = s.draft.isNotBlank() && !s.directing
    val outline by animateColorAsState(if (focused) scheme.primary.copy(alpha = 0.55f) else scheme.outlineVariant.copy(alpha = 0.55f), expressiveEffectsSpec(), label = "composer outline")
    val lift by animateDpAsState(if (focused) 2.dp else 0.dp, expressiveSpatialSpec(), label = "composer lift")
    val shape = RoundedCornerShape(24.dp)
    Surface(modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp).navigationBarsPadding().border(1.dp, outline, shape), shape, scheme.surfaceContainer, shadowElevation = lift.coerceAtLeast(0.dp)) {
        Column {
            BasicTextField(
                s.draft, { s.draft = it },
                Modifier.fillMaxWidth().padding(horizontal = 18.dp).semantics { contentDescription = "Your story" }.onFocusChanged { focused = it.isFocused },
                textStyle = MaterialTheme.typography.bodyLarge.copy(color = scheme.onSurface), cursorBrush = SolidColor(scheme.primary), maxLines = 7,
                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                decorationBox = { field ->
                    Box(Modifier.heightIn(min = 46.dp).padding(top = 13.dp, bottom = 4.dp)) {
                        if (s.draft.isEmpty()) Text(if (s.log.isEmpty() && s.scenes.isEmpty()) "What happens in your film?" else "What should be different?", style = MaterialTheme.typography.bodyLarge, color = scheme.onSurfaceVariant)
                        field()
                    }
                },
            )
            Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Box {
                    ExpressiveIconButton({ plus = true }) { Icon(painterResource(R.drawable.ic_chat_plus), "Add something", Modifier.size(19.dp), tint = scheme.onSurfaceVariant) }
                    ExpressiveDropdownMenu(plus, { plus = false }) {
                        ExpressiveDropdownMenuItem({ Text("Import a place or model") }, { plus = false; picker.launch(arrayOf("*/*")) }, leadingIcon = { Icon(Icons.Outlined.FileOpen, null) }, enabled = s.project != null)
                        ExpressiveDropdownMenuItem({ Text("Look through the animations") }, { plus = false; s.page = Page.Animations }, leadingIcon = { Icon(Icons.Outlined.DirectionsRun, null) })
                        ExpressiveDropdownMenuItem({ Text("Helpers") }, { plus = false; s.settings("helpers") }, leadingIcon = { Icon(Icons.Outlined.Groups, null) })
                        ExpressiveDropdownMenuItem({ Text("What the director may do") }, { plus = false; s.settings("permissions") }, leadingIcon = { Icon(Icons.Outlined.Shield, null) })
                    }
                }
                Box(Modifier.weight(1f)) { Row(
                    Modifier.clip(CircleShape).clickable(role = Role.Button) { models = true }.heightIn(min = 40.dp).padding(horizontal = 12.dp),
                    Arrangement.spacedBy(4.dp), Alignment.CenterVertically,
                ) {
                    Text(s.settings.text("model").substringAfterLast('/').ifEmpty { "Choose a model" }, Modifier.weight(1f, false), style = MaterialTheme.typography.labelLarge, color = scheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Icon(Icons.Outlined.KeyboardArrowDown, "Choose the model", Modifier.size(16.dp), tint = scheme.onSurfaceVariant)
                } }
                SendButton(can, s.directing) {
                    if (s.directing) s.stopDirecting() else {
                        focus.clearFocus()
                        s.direct(s.draft.trim())
                    }
                }
            }
        }
    }
    if (models) ModelSheet(s, s.settings.text("provider"), s.settings.text("model"), { p, m -> s.change { it.put("provider", p).put("model", m) } }) { models = false }
}

/** Square while there is nothing to send, round and bright when there is; red to stop. */
@Composable
private fun SendButton(can: Boolean, stop: Boolean, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val fill by animateColorAsState(if (stop) scheme.error else if (can) scheme.primary else scheme.surfaceContainerHighest, expressiveEffectsSpec(), label = "send")
    val ink by animateColorAsState(if (stop) scheme.onError else if (can) scheme.onPrimary else scheme.onSurfaceVariant, expressiveEffectsSpec(), label = "send ink")
    val corner by animateDpAsState(if (can || stop) 22.dp else 15.dp, expressiveSpatialSpec(), label = "send shape")
    ExpressiveIconButton(
        onClick, Modifier.size(44.dp), can || stop, RoundedCornerShape(corner.coerceAtLeast(0.dp)),
        IconButtonDefaults.iconButtonColors(fill, ink, fill, ink), preserveFill = true,
    ) {
        if (stop) Box(Modifier.size(15.dp).background(ink, RoundedCornerShape(4.dp)).semantics { contentDescription = "Stop" })
        else Icon(painterResource(R.drawable.ic_chat_arrow_up), "Make the film", Modifier.size(20.dp))
    }
}

// Before the first word -----------------------------------------------------

private class Starter(val icon: ImageVector, val label: String, val story: String)

private val Starters = listOf(
    Starter(Icons.Outlined.Shield, "The knight and the giant", "At dawn a small knight in a red cape waits before a castle. A giant as tall as the towers walks out of the fog. The knight lifts a glowing sword, and the giant kneels down and asks for a friend."),
    Starter(Icons.Outlined.NightsStay, "Something in the forest", "Two friends camp in a dark forest. One hears a noise and goes to look with a torch. The other turns around and realises that the friend is standing right behind her, and has been the whole time."),
    Starter(Icons.Outlined.EmojiEvents, "The last race", "A girl nobody believes in enters the city race. She falls, gets up while the crowd goes silent, and wins by a step. Her rival is the first to clap."),
    Starter(Icons.Outlined.SentimentVerySatisfied, "The worst waiter", "It is a waiter's first day. He drops every plate, dances to hide it, and the guests think it is the show. The boss gives him a stage."),
)

@Composable
private fun Empty(s: Studio, modifier: Modifier) {
    val scheme = MaterialTheme.colorScheme
    val typing = WindowInsets.ime.getBottom(androidx.compose.ui.platform.LocalDensity.current) > 0
    Box(modifier.fillMaxWidth(), if (typing) Alignment.BottomCenter else Alignment.Center) {
        if (s.scenes.isNotEmpty()) Column(Modifier.widthIn(max = 480.dp).padding(24.dp), Arrangement.spacedBy(14.dp), Alignment.CenterHorizontally) {
            // A film that came without a conversation.
            Mark(52.dp)
            Text(s.project?.text("title") ?: "", style = MaterialTheme.typography.headlineSmall, textAlign = TextAlign.Center)
            Text(s.project?.text("story") ?: "", style = MaterialTheme.typography.bodyMedium, color = scheme.onSurfaceVariant, textAlign = TextAlign.Center, maxLines = 6, overflow = TextOverflow.Ellipsis)
            Quiet("${s.scenes.size} ${if (s.scenes.size == 1) "scene" else "scenes"} · ${s.frame}")
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button({ s.page = Page.Film }) { Text("Watch") }
                FilledTonalButton({ s.page = Page.Live }) { Text("Adjust in Rustudio") }
            }
        } else if (typing) Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 14.dp), Arrangement.spacedBy(8.dp)) {
            Starters.forEach { st ->
                Row(Modifier.clip(CircleShape).background(scheme.surfaceContainerHigh).clickable { s.draft = st.story }.heightIn(min = 44.dp).padding(start = 14.dp, end = 16.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                    Icon(st.icon, null, Modifier.size(17.dp), tint = scheme.primary)
                    Text(st.label, style = MaterialTheme.typography.labelLarge)
                }
            }
        } else Column(Modifier.widthIn(max = 520.dp).fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp), Arrangement.spacedBy(16.dp), Alignment.CenterHorizontally) {
            Mark(56.dp)
            Text("What happens in your film?", style = MaterialTheme.typography.headlineSmall, textAlign = TextAlign.Center)
            Text("Write the story. The director casts it, builds the scenes, picks the animations and films it, while you watch in Rustudio.", style = MaterialTheme.typography.bodyMedium, color = scheme.onSurfaceVariant, textAlign = TextAlign.Center)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Starters.chunked(2).forEachIndexed { row, pair ->
                    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), Arrangement.spacedBy(8.dp)) {
                        pair.forEachIndexed { i, st -> StarterCard(st, row * 2 + i, Modifier.weight(1f).fillMaxHeight()) { s.draft = st.story } }
                    }
                }
            }
        }
    }
}

/** Comes in after the one before it, and gives under the finger. */
@Composable
private fun StarterCard(st: Starter, n: Int, modifier: Modifier, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val press = remember { MutableInteractionSource() }
    val down by press.collectIsPressedAsState()
    val scale by animateFloatAsState(if (down) 0.95f else 1f, expressiveSpatialSpec(), label = "starter")
    val corner by animateDpAsState(if (down) 12.dp else 18.dp, expressiveSpatialSpec(), label = "starter shape")
    val come = remember { Animatable(0f) }
    LaunchedEffect(Unit) { come.animateTo(1f, tween(380, 90 * n)) }
    val shape = RoundedCornerShape(corner.coerceAtLeast(0.dp))
    val (box, ink) = when (n % 3) { 0 -> scheme.primaryContainer to scheme.onPrimaryContainer; 1 -> scheme.tertiaryContainer to scheme.onTertiaryContainer; else -> scheme.secondaryContainer to scheme.onSecondaryContainer }
    Column(
        modifier.graphicsLayer { scaleX = scale; scaleY = scale; alpha = come.value; translationY = (1 - come.value) * 24.dp.toPx() }
            .clip(shape).background(scheme.surfaceContainerLow).border(1.dp, scheme.outlineVariant, shape)
            .clickable(press, ripple(), role = Role.Button, onClick = onClick).heightIn(min = 92.dp).padding(14.dp),
        Arrangement.spacedBy(10.dp),
    ) {
        Box(Modifier.size(32.dp).background(box, RoundedCornerShape(10.dp)), Alignment.Center) { Icon(st.icon, null, Modifier.size(19.dp), tint = ink) }
        Text(st.label, style = MaterialTheme.typography.titleSmall)
    }
}
