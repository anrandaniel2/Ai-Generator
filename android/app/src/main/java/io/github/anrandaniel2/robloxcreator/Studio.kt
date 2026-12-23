package io.github.anrandaniel2.robloxcreator

import android.app.Activity
import android.app.Application
import android.net.Uri
import android.provider.OpenableColumns
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

enum class Page { Home, Story, Film, Cast, Animations, Settings }

/** What the screens show and do. The truth is on the Rust side. */
class Studio(app: Application) : AndroidViewModel(app) {
    val keys = Keys(app)

    var started by mutableStateOf(false)
        private set
    var fatal by mutableStateOf<String?>(null)
        private set
    var page by mutableStateOf(Page.Home)
    var message by mutableStateOf<String?>(null)
    var busy by mutableStateOf<String?>(null)
        private set

    var projects by mutableStateOf<List<JSONObject>>(emptyList())
        private set
    var project by mutableStateOf<JSONObject?>(null)
        private set
    var timeline by mutableStateOf<JSONObject?>(null)
        private set
    var sceneIndex by mutableIntStateOf(0)
    var choices by mutableStateOf(JSONObject())
        private set
    var settings by mutableStateOf(JSONObject())
        private set

    var engine by mutableStateOf(JSONObject())
        private set
    var directing by mutableStateOf(false)
        private set
    var ask by mutableStateOf<JSONObject?>(null)
        private set
    val log = mutableStateListOf<JSONObject>()

    /** What the engine has open: "film", an animation's key, or nothing. */
    var shown by mutableStateOf("")
        private set
    private var revision = 0
    private var shownRevision = -1
    private val past = ArrayDeque<String>()
    var canUndo by mutableStateOf(false)
        private set
    var pickFor by mutableStateOf<String?>(null)

    val scenes get() = project.list("scenes")
    val scene get() = scenes.getOrNull(sceneIndex)
    val compiled get() = timeline.list("scenes").firstOrNull { it.text("id") == scene?.text("id") }
    val stale get() = shown == "film" && shownRevision != revision
    val phase get() = engine.text("phase")
    val account: JSONObject get() = engine.optJSONObject("account") ?: JSONObject()

    fun start(activity: Activity) {
        viewModelScope.launch {
            try {
                withContext(Dispatchers.IO) { Native.begin(activity) }
                if (started) return@launch
                projects = (api("projects") as JSONArray).objects()
                choices = api("choices") as JSONObject
                settings = api("settings") as JSONObject
                started = true
                watch()
            } catch (e: Exception) {
                fatal = e.message ?: e.toString()
            }
        }
    }

    private suspend fun watch() {
        var wasDirecting = false
        while (viewModelScope.isActive) {
            val s = runCatching { api("state", obj("from" to log.size)) as JSONObject }.getOrNull()
            if (s != null) {
                engine = s.optJSONObject("engine") ?: JSONObject()
                log.addAll(s.list("log"))
                ask = s.optJSONObject("ask")
                directing = s.optBoolean("directing")
                // Scenes appear as the director writes them.
                if (directing && s.list("log").isNotEmpty() || wasDirecting && !directing) runCatching { take(api("project") as JSONObject) }
                wasDirecting = directing
            }
            delay(if (page == Page.Film && phase == "ready") 60 else 300)
        }
    }

    /** Runs something slow, showing `what` meanwhile and what went wrong after. */
    fun work(what: String? = null, body: suspend () -> Unit): Job = viewModelScope.launch {
        if (what != null) busy = what
        try {
            body()
        } catch (e: Refused) {
            message = e.message
        } finally {
            if (what != null) busy = null
        }
    }

    private fun take(p: JSONObject) {
        project = p.getJSONObject("project")
        timeline = p.getJSONObject("timeline")
        sceneIndex = sceneIndex.coerceIn(0, (scenes.size - 1).coerceAtLeast(0))
        revision++
    }

    suspend fun refreshProjects() {
        projects = (api("projects") as JSONArray).objects()
    }

    fun openProject(id: String) = work {
        val p = api("project.open", obj("id" to id)) as JSONObject
        past.clear()
        canUndo = false
        log.clear()
        sceneIndex = 0
        take(p)
        leaveFilm()
        page = if (scenes.isEmpty()) Page.Story else Page.Film
    }

    fun newProject(title: String) = work {
        val id = (api("project.new", obj("title" to title)) as JSONObject).getString("id")
        refreshProjects()
        openProject(id)
    }

    fun deleteProject(id: String) = work {
        api("project.delete", obj("id" to id))
        refreshProjects()
    }

    fun home() {
        leaveFilm()
        page = Page.Home
        work { refreshProjects() }
    }

    fun leaveFilm() {
        if (shown.isNotEmpty()) work { api("engine.close") }
        shown = ""
    }

    // Editing ---------------------------------------------------------------

    fun edit(change: (JSONObject) -> Unit) {
        val before = project ?: return
        val next = before.copy().also(change)
        past.addLast(before.toString())
        if (past.size > 50) past.removeFirst()
        put(next)
    }

    fun editScene(change: (JSONObject) -> Unit) = edit { p -> p.list("scenes").getOrNull(sceneIndex)?.let(change) }

    fun undo() {
        put(JSONObject(past.removeLastOrNull() ?: return))
    }

    private fun put(next: JSONObject) {
        canUndo = past.isNotEmpty()
        project = next
        work { take(api("project.put", obj("project" to next)) as JSONObject) }
    }

    // The engine ------------------------------------------------------------

    /** Opens the film if it isn't, or has changed; then goes on at `at`. */
    fun play(on: Boolean, at: Float? = null) = work {
        if (shown != "film" || stale) {
            val was = at ?: if (shown == "film") engine.number("time") else scenes.take(sceneIndex).sumOf { it.optDouble("duration") }.toFloat()
            busy = "Building the set"
            shown = "film"
            val r = revision
            try {
                api("film.open")
                shownRevision = r
            } catch (e: Refused) {
                shown = ""
                throw e
            } finally {
                busy = null
            }
            api("play", obj("on" to false))
            api("seek", obj("time" to was))
        } else if (at != null) {
            api("seek", obj("time" to at))
        }
        api("play", obj("on" to on))
    }

    fun pause() = work { api("play", obj("on" to false)) }

    fun seek(t: Float) = work { if (shown == "film") api("seek", obj("time" to t)) }

    fun preview(id: Long, rig: String, speed: Float, loop: Boolean) = work("Loading the animation") {
        shown = "$id $rig $loop"
        api("clip.open", obj("id" to id, "rig" to rig, "speed" to speed, "loop" to loop))
        api("play", obj("on" to true))
    }

    /** Shows a character on their own, standing. */
    fun look(idle: Long, rig: String, avatar: JSONObject) = work("Dressing") {
        shown = "look $rig $avatar"
        api("clip.open", obj("id" to idle, "rig" to rig, "speed" to 1, "loop" to true, "avatar" to avatar))
        api("play", obj("on" to true))
    }

    // Director --------------------------------------------------------------

    fun direct(story: String) = work {
        val key = keys["nim"]
        if (key.isEmpty()) {
            message = "Add your NVIDIA API key first."
            page = Page.Settings
            return@work
        }
        past.addLast(project.toString())
        canUndo = true
        leaveFilm()
        api("direct", obj("story" to story, "key" to key, "mcp_token" to keys["mcp"]))
        log.clear()
        directing = true
    }

    fun stopDirecting() = work { api("direct.stop") }
    fun answer(allow: Boolean) = work { ask = null; api("direct.answer", obj("allow" to allow)) }

    fun saveSettings(s: JSONObject) = work {
        api("settings.put", obj("settings" to s))
        settings = s
    }

    // Files -----------------------------------------------------------------

    /** Copies a picked file where Rust can read it. */
    suspend fun fetch(uri: Uri): Pair<File, String> = withContext(Dispatchers.IO) {
        val r = getApplication<Application>().contentResolver
        val name = r.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "file.rbxm"
        val to = File(getApplication<Application>().cacheDir, "picked")
        (r.openInputStream(uri) ?: throw Refused("That file can't be opened.")).use { from -> to.outputStream().use { from.copyTo(it) } }
        to to name
    }

    fun importModel(uri: Uri) = work("Importing") {
        val (file, name) = fetch(uri)
        val m = api("project.import", obj("path" to file.path, "name" to name)) as JSONObject
        take(api("project") as JSONObject)
        message = if (m.optBoolean("environment")) "${m.text("name")} can now be a scene's environment." else "${m.text("name")} can now be placed as a prop."
    }

    var exporting by mutableStateOf<Float?>(null)
        private set
    var exported by mutableStateOf<File?>(null)
        private set
    private var exportJob: Job? = null

    fun export(width: Int, height: Int, fps: Int, title: String) {
        exported = null
        exporting = 0f
        shown = ""
        exportJob = work {
            try {
                val f = export(getApplication(), width, height, fps) { exporting = it }
                keepFilm(getApplication(), f, title)
                exported = f
            } catch (e: IllegalStateException) {
                // (what a codec throws, a CancellationException aside)
                if (e is kotlinx.coroutines.CancellationException) throw e
                message = "This phone's encoder stopped: ${e.message}. A smaller picture may work."
            } finally {
                exporting = null
            }
        }
    }

    fun stopExport() = exportJob?.cancel()

    fun savePlace(uri: Uri) = work("Saving the place") {
        val f = File(getApplication<Application>().cacheDir, "film.rbxl")
        api("project.place", obj("path" to f.path))
        withContext(Dispatchers.IO) { getApplication<Application>().contentResolver.openOutputStream(uri)!!.use { to -> f.inputStream().use { it.copyTo(to) } } }
        message = "Place saved. It opens in Rustudio or Roblox Studio."
    }
}
