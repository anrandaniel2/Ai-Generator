package io.github.anrandaniel2.robloxcreator

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.Redo
import androidx.compose.material.icons.automirrored.outlined.Undo
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.anrandaniel2.robloxcreator.aether.AppLinearProgressIndicator
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveDropdownMenu
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveDropdownMenuItem
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveIconButton
import io.github.anrandaniel2.robloxcreator.aether.SegmentOption
import io.github.anrandaniel2.robloxcreator.aether.SlidingSegmentedControl
import io.github.anrandaniel2.robloxcreator.aether.SpinningCookie
import io.github.anrandaniel2.robloxcreator.aether.WorkspaceSplitLayout
import io.github.anrandaniel2.robloxcreator.aether.expressiveSpatialSpec
import kotlinx.coroutines.launch

/** The three views of a film, in the order they are used. */
private val Views = listOf(Page.Story, Page.Live, Page.Film)
private val ViewNames = listOf(
    SegmentOption("Story", Icons.Outlined.EditNote),
    SegmentOption("Rustudio", Icons.Outlined.ViewInAr),
    SegmentOption("Film", Icons.Outlined.Movie),
)

/**
 * The app around the screens. As in Aether, there is room beside the work for
 * the sidebar on a tablet and it slides over the work on a phone; what belongs
 * to a film opens beside its conversation, or instead of it where it is narrow.
 */
@Composable
fun App(s: Studio) {
    val snack = remember { SnackbarHostState() }
    LaunchedEffect(s.message) {
        s.message?.let {
            snack.showSnackbar(it, withDismissAction = true, duration = SnackbarDuration.Long)
            s.message = null
        }
    }
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) {
        BoxWithConstraints {
            val text = LocalDensity.current.fontScale.coerceAtLeast(1f)
            val wide = maxWidth >= 840.dp * text
            var beside by rememberSaveable { mutableStateOf(true) }
            val drawer = rememberDrawerState(DrawerValue.Closed)
            val scope = rememberCoroutineScope()
            LaunchedEffect(wide) { if (wide) drawer.close() }
            BackHandler(!drawer.isOpen && s.page != Page.Home) { if (s.page == Page.Story) s.home() else s.back() }
            BackHandler(drawer.isOpen) { scope.launch { drawer.close() } }
            ModalNavigationDrawer(
                drawerState = drawer,
                // (a finger on the live view turns its camera)
                gesturesEnabled = !wide && (drawer.isOpen || s.page !in listOf(Page.Live, Page.Film)),
                drawerContent = {
                    if (!wide) ModalDrawerSheet(drawer, drawerContainerColor = MaterialTheme.colorScheme.surface, windowInsets = WindowInsets(0, 0, 0, 0)) {
                        Sidebar(s, false, drawer.targetValue == DrawerValue.Open) { scope.launch { drawer.close() } }
                    }
                },
            ) {
                Row(Modifier.fillMaxSize()) {
                    AnimatedVisibility(wide && beside && !(s.whole && s.page == Page.Live), enter = expandHorizontally(expressiveSpatialSpec()) + fadeIn(), exit = shrinkHorizontally() + fadeOut()) {
                        Row {
                            Box(Modifier.width(280.dp).fillMaxHeight()) { Sidebar(s, true, beside) { beside = false } }
                            VerticalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.6f))
                        }
                    }
                    Box(Modifier.weight(1f).fillMaxHeight()) {
                        val menu: (() -> Unit)? = if (!wide) ({ scope.launch { drawer.open() }; Unit }) else if (!beside || s.whole && s.page == Page.Live) ({ beside = true; s.whole = false }) else null
                        when {
                            s.fatal != null -> Notice("Roblox Creator couldn't start", s.fatal!!)
                            !s.started -> Box(Modifier.fillMaxSize(), Alignment.Center) { Mark(64.dp) }
                            s.phase == "failed" -> Notice("The engine couldn't start", s.engine.text("error"))
                            else -> AnimatedContent(
                                s.page == Page.Settings,
                                transitionSpec = {
                                    val d = if (targetState) 1 else -1
                                    (fadeIn(tween(240)) + slideInHorizontally(tween(240)) { d * it / 14 }) togetherWith (fadeOut(tween(160)) + slideOutHorizontally(tween(220)) { -d * it / 28 })
                                },
                                label = "page",
                            ) { settings -> if (settings) SettingsPage(s, menu) else Workspace(s, menu) }
                        }
                        Working(s, Modifier.align(Alignment.TopCenter))
                        SnackbarHost(snack, Modifier.align(Alignment.BottomCenter).windowInsetsPadding(WindowInsets.safeDrawing).padding(bottom = 76.dp).widthIn(max = 560.dp))
                    }
                }
            }
        }
    }
}

/** A film: its conversation, and one of its other views beside it or in its place. */
@Composable
private fun Workspace(s: Studio, menu: (() -> Unit)?) {
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val split = maxWidth >= 720.dp * LocalDensity.current.fontScale.coerceAtLeast(1f)
        var fraction by rememberSaveable { mutableFloatStateOf(0.4f) }
        val panel = s.page !in listOf(Page.Home, Page.Story)
        Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.End))) {
            Header(s, menu, split)
            AnimatedVisibility(s.phase == "installing" || s.phase == "starting", enter = expandVertically() + fadeIn(), exit = shrinkVertically() + fadeOut()) { Setup(s) }
            WorkspaceSplitLayout(
                split && !(s.whole && s.page == Page.Live), panel, fraction, { fraction = it },
                chat = { Story(s) },
                panel = {
                    when (s.page) {
                        Page.Live -> LiveView(s, split)
                        Page.Film -> Film(s)
                        Page.Cast -> Side(s, "Cast", split) { Cast(s) }
                        Page.Animations -> Side(s, "Animations", split) { Animations(s) }
                        else -> {}
                    }
                },
            )
        }
        // A question is asked where the user is looking.
        if (!split && panel) s.ask?.let { Box(Modifier.align(Alignment.BottomCenter).padding(12.dp).navigationBarsPadding()) { Approval(s, it) } }
    }
}

/** What isn't one of a film's three views has a title and a way back. */
@Composable
private fun Side(s: Studio, title: String, split: Boolean, content: @Composable () -> Unit) {
    var shown by remember(title) { mutableStateOf(false) }
    LaunchedEffect(title) { shown = true }
    AnimatedVisibility(shown, enter = fadeIn(tween(240)) + slideInHorizontally(tween(240)) { it / 14 }) {
        Column(Modifier.fillMaxSize().navigationBarsPadding()) {
            Row(Modifier.padding(start = 4.dp, end = 16.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                ExpressiveIconButton({ s.back() }) { Icon(if (split) Icons.Outlined.Close else Icons.AutoMirrored.Outlined.ArrowBack, if (split) "Close" else "Back", Modifier.size(20.dp)) }
                Text(title, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.SemiBold)
            }
            content()
        }
    }
}

@Composable
private fun Header(s: Studio, menu: (() -> Unit)?, split: Boolean) {
    var more by remember { mutableStateOf(false) }
    val film = s.project != null
    val views: @Composable (Modifier) -> Unit = { m -> SlidingSegmentedControl(ViewNames, Views.indexOf(s.page).coerceAtLeast(0), { s.page = Views[it] }, m, height = 44.dp) }
    Column {
        Row(Modifier.fillMaxWidth().heightIn(min = 52.dp).padding(horizontal = 8.dp), Arrangement.spacedBy(2.dp), Alignment.CenterVertically) {
            if (menu != null) ExpressiveIconButton(menu) { Icon(painterResource(R.drawable.ic_chat_menu), "Open the sidebar", Modifier.size(18.dp)) }
            Text(
                s.project?.text("title") ?: "New film", Modifier.weight(1f).padding(horizontal = 8.dp),
                style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = if (split) TextAlign.Start else TextAlign.Center,
            )
            if (film && split) views(Modifier.width(360.dp))
            if (film && split) Spacer(Modifier.weight(1f))
            if (film) {
                ExpressiveIconButton({ s.undo() }, enabled = s.canUndo) { Icon(Icons.AutoMirrored.Outlined.Undo, "Undo", Modifier.size(19.dp)) }
                if (split) ExpressiveIconButton({ s.redo() }, enabled = s.canRedo) { Icon(Icons.AutoMirrored.Outlined.Redo, "Redo", Modifier.size(19.dp)) }
                Box {
                    ExpressiveIconButton({ more = true }) { Icon(painterResource(R.drawable.ic_chat_ellipsis_vertical), "More", Modifier.size(18.dp)) }
                    val close = { f: () -> Unit -> { more = false; f() } }
                    ExpressiveDropdownMenu(more, { more = false }) {
                        ExpressiveDropdownMenuItem({ Text("Redo") }, close { s.redo() }, leadingIcon = { Icon(Icons.AutoMirrored.Outlined.Redo, null) }, enabled = s.canRedo)
                        ExpressiveDropdownMenuItem({ Text("Cast") }, close { s.page = Page.Cast }, leadingIcon = { Icon(Icons.Outlined.Groups, null) })
                        ExpressiveDropdownMenuItem({ Text("Animations") }, close { s.page = Page.Animations }, leadingIcon = { Icon(Icons.Outlined.DirectionsRun, null) })
                        ExpressiveDropdownMenuItem({ Text("${s.frame}") }, close { s.page = Page.Film; s.pictureOpen = true }, leadingIcon = { Icon(Icons.Outlined.AspectRatio, null) })
                        ExpressiveDropdownMenuItem({ Text("Export") }, close { s.page = Page.Film; s.exportOpen = true }, leadingIcon = { Icon(Icons.Outlined.IosShare, null) }, enabled = s.scenes.isNotEmpty() && !s.directing)
                    }
                }
            } else if (menu != null) Spacer(Modifier.width(48.dp))
        }
        if (film && !split && s.page in Views) views(Modifier.padding(start = 12.dp, end = 12.dp, bottom = 6.dp))
    }
}

/** What the app is busy with, in a pill that drops in. */
@Composable
private fun Working(s: Studio, modifier: Modifier) {
    var last by remember { mutableStateOf("") }
    s.busy?.let { last = it }
    AnimatedVisibility(s.busy != null, modifier.windowInsetsPadding(WindowInsets.safeDrawing).padding(top = 60.dp), enter = slideInVertically(expressiveSpatialSpec()) { -it } + fadeIn(), exit = slideOutVertically { -it } + fadeOut()) {
        Surface(shape = MaterialTheme.shapes.extraLarge, color = MaterialTheme.colorScheme.surfaceContainerHighest, shadowElevation = 6.dp) {
            Row(Modifier.padding(horizontal = 18.dp, vertical = 11.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                SpinningCookie(MaterialTheme.colorScheme.primary, size = 16.dp)
                Text(last, style = MaterialTheme.typography.labelLarge)
            }
        }
    }
}

/** The first start: Roblox's default content comes down once. */
@Composable
private fun Setup(s: Studio) {
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp), Arrangement.spacedBy(8.dp)) {
        Text("Downloading Roblox's default content", style = MaterialTheme.typography.titleSmall)
        Quiet(s.engine.text("note").ifEmpty { "About 60 MB, once. Pictures work when it's done." })
        AppLinearProgressIndicator(Modifier.fillMaxWidth())
    }
}

@Composable
private fun Notice(title: String, text: String) {
    Column(Modifier.fillMaxSize().padding(32.dp), Arrangement.Center) {
        Heading(title)
        Spacer(Modifier.height(8.dp))
        Quiet(text)
    }
}
