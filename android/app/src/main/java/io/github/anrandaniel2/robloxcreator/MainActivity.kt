package io.github.anrandaniel2.robloxcreator

import android.app.ActivityManager
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.launch
import java.io.File

class MainActivity : ComponentActivity() {
    private val studio: Studio by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val bars = SystemBarStyle.dark(Color.TRANSPARENT)
        enableEdgeToEdge(bars, bars)
        studio.start(this)
        setContent {
            // The screen stays on while something is being made or shown.
            val on = studio.exporting != null || studio.directing || studio.engine.optBoolean("playing")
            LaunchedEffect(on) { if (on) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) }
            CreatorTheme { App(studio) }
        }
    }

    override fun onStop() {
        super.onStop()
        if (studio.shown == "film") studio.pause()
    }

    // Rustudio's engine asks its activity these by name (android_ffi.rs).
    // The answers that belong to its own editor are empty here.

    private val memory get() = ActivityManager.MemoryInfo().also { getSystemService(ActivityManager::class.java).getMemoryInfo(it) }

    fun getAvailableMemoryMb(): Int = (memory.availMem shr 20).toInt()
    fun isLowMemory(): Boolean = memory.lowMemory
    fun getSmallestScreenWidthDp(): Float = resources.configuration.smallestScreenWidthDp.toFloat()
    fun getPrimaryAbi(): String = Build.SUPPORTED_ABIS.first()
    fun getDeviceModelTag(): String = Build.MODEL
    fun getDeviceInfo(): String = "${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE}"
    fun isChromeOs(): Boolean = packageManager.hasSystemFeature("org.chromium.arc")
    fun getThermalHeadroom(seconds: Int): Float = if (Build.VERSION.SDK_INT >= 30) getSystemService(PowerManager::class.java).getThermalHeadroom(seconds) else Float.NaN
    fun getAppVersionCode(): Long = packageManager.getPackageInfo(packageName, 0).longVersionCode
    fun getExternalLogsDir(): String = File(filesDir, "logs").apply { mkdirs() }.path
    fun openUrl(url: String) {
        if (url.startsWith("https://")) runOnUiThread { runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) } }
    }

    fun getSafeInsetsDp(): FloatArray = FloatArray(4)
    fun getImeHeightDp(): Float = 0f
    fun hasHardwareKeyboard(): Boolean = false
    fun showKeyboard() = Unit
    fun hideKeyboard() = Unit
    fun resetImeComposition() = Unit
    fun setKeyboardAutocorrect(on: Boolean) = Unit
    fun takeImeEvents(): String? = null
    fun setPointerCapture(on: Boolean) = Unit
    fun setOrientationMode(mode: Int) = Unit
    fun performHaptic(kind: Int) = Unit
    fun clipboardSet(text: String) = Unit
    fun clipboardGet(): String? = null
    fun shareText(title: String, text: String): Boolean = false
    fun runFileDialog(kind: Int, title: String?, name: String?, filter: String?): String? = null
    fun showAlert(title: String?, text: String?) {
        studio.viewModelScope.launch { studio.message = text ?: title }
    }
    fun takePendingOpenPath(): String? = null
    fun isTestLoop(): Boolean = false
    fun getTestLoopScenario(): Int = 0
    fun finishCleanly() = Unit
    fun canInstallPackages(): Boolean = false
    fun installApk(path: String): String? = "not in this app"
    fun openLocalPath(path: String): String? = "not in this app"
    fun saveScreenshotToGallery(path: String): String? = "not in this app"
}

private val Tabs: List<Triple<Page, String, ImageVector>> = listOf(
    Triple(Page.Story, "Story", Icons.Default.EditNote),
    Triple(Page.Film, "Film", Icons.Default.Movie),
    Triple(Page.Cast, "Cast", Icons.Default.Groups),
    Triple(Page.Animations, "Animations", Icons.Default.DirectionsRun),
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun App(s: Studio) {
    val snack = remember { SnackbarHostState() }
    LaunchedEffect(s.message) {
        s.message?.let {
            snack.showSnackbar(it, withDismissAction = true, duration = SnackbarDuration.Long)
            s.message = null
        }
    }
    BackHandler(s.page != Page.Home) {
        if (s.page == Page.Settings && s.project != null) s.page = Page.Story else s.home()
    }
    Scaffold(
        snackbarHost = { SnackbarHost(snack) },
        topBar = {
            TopAppBar(
                title = { Text(if (s.page == Page.Home) "Roblox Creator" else if (s.page == Page.Settings) "Settings" else s.project?.text("title") ?: "", maxLines = 1, overflow = TextOverflow.Ellipsis) },
                navigationIcon = {
                    if (s.page != Page.Home) IconButton({ if (s.page == Page.Settings && s.project != null) s.page = Page.Story else s.home() }) { Icon(Icons.AutoMirrored.Default.ArrowBack, "Back") }
                },
                actions = {
                    if (s.page in listOf(Page.Film, Page.Cast)) IconButton({ s.undo() }, enabled = s.canUndo && !s.directing) { Icon(Icons.AutoMirrored.Default.Undo, "Undo") }
                    if (s.page != Page.Settings) IconButton({ s.leaveFilm(); s.page = Page.Settings }) { Icon(Icons.Default.Settings, "Settings") }
                },
            )
        },
        bottomBar = {
            if (s.page != Page.Home && s.page != Page.Settings) NavigationBar(containerColor = Ink.panel) {
                Tabs.forEach { (page, name, icon) ->
                    NavigationBarItem(s.page == page, { if (s.page != page) { s.leaveFilm(); s.page = page } }, { Icon(icon, null) }, label = { Text(name) })
                }
            }
        },
    ) { pad ->
        Box(Modifier.padding(pad).consumeWindowInsets(pad).fillMaxSize()) {
            when {
                s.fatal != null -> Notice("Roblox Creator couldn't start", s.fatal!!)
                !s.started -> Box(Modifier.fillMaxSize(), Alignment.Center) { CircularProgressIndicator() }
                s.phase == "failed" -> Notice("The engine couldn't start", s.engine.text("error"))
                else -> Column {
                    if (s.phase == "installing" || s.phase == "starting") Setup(s)
                    when (s.page) {
                        Page.Home -> Home(s)
                        Page.Story -> Story(s)
                        Page.Film -> Film(s)
                        Page.Cast -> Cast(s)
                        Page.Animations -> Animations(s)
                        Page.Settings -> SettingsPage(s)
                    }
                }
            }
            s.busy?.let {
                Surface(Modifier.align(Alignment.TopCenter).padding(12.dp), shape = MaterialTheme.shapes.medium, color = Ink.raised, shadowElevation = 6.dp) {
                    Row(Modifier.padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                        CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp)
                        Spacer(Modifier.width(12.dp))
                        Text(it)
                    }
                }
            }
        }
    }
    s.ask?.let { Approve(s, it) }
}

/** The first start: Roblox's default content comes down once. */
@Composable
private fun Setup(s: Studio) {
    Column(Modifier.fillMaxWidth().padding(16.dp)) {
        Text("Downloading Roblox's default content")
        Quiet(s.engine.text("note").ifEmpty { "About 60 MB, once. Previews work when it's done." })
        Spacer(Modifier.height(8.dp))
        LinearProgressIndicator(Modifier.fillMaxWidth())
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

/** The director wants to use a tool the user keeps under "ask". */
@Composable
private fun Approve(s: Studio, ask: org.json.JSONObject) {
    val args = ask.optJSONObject("args")
    AlertDialog(
        onDismissRequest = {},
        title = { Text(if (ask.text("tool") == "run_luau") "Run this script in the film?" else "Allow ${ask.text("tool")}?") },
        text = { Text(args?.text("code")?.ifEmpty { null } ?: args?.toString(2) ?: "", fontFamily = FontFamily.Monospace, fontSize = 13.sp, maxLines = 20, overflow = TextOverflow.Ellipsis) },
        confirmButton = { TextButton({ s.answer(true) }) { Text("Allow") } },
        dismissButton = { TextButton({ s.answer(false) }) { Text("Don't allow") } },
    )
}
